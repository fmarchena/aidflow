//! Location sharing for open field operations. A write credential never grants reads.
//! Coordinates never enter a simulation, an operation snapshot or an audit entry.
use crate::{auth, field};
use laravel::{db, prelude::*};
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

pub fn register(router: &mut Router) {
    router.post("/aidflow/gps/list", list);
    router.post("/aidflow/gps/assign", assign);
    router.post("/aidflow/gps/start", start);
    router.post("/aidflow/gps/rotate", rotate);
    router.post("/aidflow/gps/stop", stop);
    router.post("/aidflow/gps/phone", phone);
    router.post("/aidflow/gps/fix", external);
    router.post("/aidflow/gps/traccar", traccar);
}

pub async fn cleanup() -> laravel::Result<()> {
    db::query!(
        "DELETE FROM aidflow_gps g WHERE NOT EXISTS
        (SELECT 1 FROM aidflow_gps_allowed a WHERE a.id=g.id)"
    )
    .delete()
    .await?;
    db::query!(
        "DELETE FROM aidflow_fixes WHERE at_ms < extract(epoch FROM now()-interval '2 hours')*1000"
    )
    .delete()
    .await?;
    Ok(())
}

fn read<T: serde::de::DeserializeOwned>(r: &Request, limit: usize) -> laravel::Result<T> {
    let bytes = r.content().or_abort(400)?;
    if bytes.len() > limit {
        return Err(laravel::abort(413));
    }
    serde_json::from_slice(bytes.as_ref()).map_err(|_| laravel::abort(422))
}

fn now() -> i64 {
    (OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}
fn coordinator(user: &auth::User) -> bool {
    matches!(user.role.as_str(), "admin" | "manager" | "dispatcher")
}
fn field_role(user: &auth::User) -> bool {
    matches!(user.role.as_str(), "driver" | "volunteer" | "responder")
}
fn ensure(ok: bool, status: u16) -> laravel::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(laravel::abort(status))
    }
}
async fn operator(r: &Request, op: &str) -> laravel::Result<auth::User> {
    let actor = auth::require(r).await?;
    ensure(coordinator(&actor) || field_role(&actor), 403)?;
    field::access(op, &actor).await?;
    Ok(actor)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    op: Uuid,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    op: Uuid,
    vehicle: Uuid,
    actor: Uuid,
    source: String,
    device: Option<i64>,
    hours: i32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    op: Uuid,
    id: Uuid,
}
#[derive(Serialize)]
struct Track {
    id: String,
    vehicle: String,
    actor: String,
    source: String,
    device: i64,
    expires: i64,
    accepted: bool,
    enabled: bool,
    points: Vec<Point>,
}
#[derive(Serialize)]
struct Feed {
    now: i64,
    tracks: Vec<Track>,
}
#[derive(Serialize)]
struct Reply {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
}

async fn list(r: Request) -> laravel::Result<Json<Feed>> {
    let op = read::<Scope>(&r, 512)?.op.to_string();
    let user = operator(&r, &op).await?;
    let team = coordinator(&user);
    let me = user.id;
    // The projection omits all secret material and returns only recent samples.
    let rows=db::query!("SELECT g.id::text AS id,g.vehicle::text AS vehicle,g.actor::text AS actor,
        g.source,g.device,(extract(epoch FROM g.expires_at)*1000)::bigint AS expires,
        g.accepted_at IS NOT NULL AS accepted,g.secret IS NOT NULL AS enabled,
        COALESCE((SELECT json_agg(json_build_object('at',f.at_ms,'lat',f.lat,'lon',f.lon,
        'accuracy',f.accuracy) ORDER BY f.at_ms)::text FROM aidflow_fixes f
        WHERE f.track=g.id AND f.at_ms>=extract(epoch FROM now()-interval '2 hours')*1000),'[]') AS points
        FROM aidflow_gps_allowed g WHERE g.op={op}::text::uuid AND ({team} OR g.actor={me}::text::uuid)
        ORDER BY g.expires_at,g.id").select().await?;
    let mut tracks = Vec::new();
    for row in rows {
        let json: String = row.try_get("points")?;
        tracks.push(Track {
            id: row.try_get("id")?,
            vehicle: row.try_get("vehicle")?,
            actor: row.try_get("actor")?,
            source: row.try_get("source")?,
            device: row.try_get("device")?,
            expires: row.try_get("expires")?,
            accepted: row.try_get("accepted")?,
            enabled: row.try_get("enabled")?,
            points: serde_json::from_str(&json)?,
        });
    }
    Ok(Json(Feed { now: now(), tracks }))
}

async fn assign(r: Request) -> laravel::Result<Json<Reply>> {
    let input = read::<Assignment>(&r, 1024)?;
    let op = input.op.to_string();
    let user = operator(&r, &op).await?;
    ensure(coordinator(&user), 403)?;
    let sponsor = user.id;
    let actor = input.actor.to_string();
    let vehicle = input.vehicle.to_string();
    let hours = input.hours;
    let source = input.source;
    let device = input.device.unwrap_or(0);
    ensure(
        (1..=12).contains(&hours)
            && match source.as_str() {
                "phone" | "external" => device == 0,
                "traccar" => (1..=9_007_199_254_740_991).contains(&device),
                _ => false,
            },
        422,
    )?;
    ensure(
        actor != sponsor
            && field::vehicle(&op, &vehicle).await?
            && field::member(&op, &actor).await?
            && auth::active_field_user(&actor).await?,
        422,
    )?;
    cleanup().await?;
    let row = db::query!(
        "INSERT INTO aidflow_gps(op,vehicle,actor,sponsor,source,device,expires_at)
        VALUES ({op}::text::uuid,{vehicle}::text::uuid,{actor}::text::uuid,
        {sponsor}::text::uuid,{source},{device},now()+{hours}::integer*interval '1 hour')
        ON CONFLICT DO NOTHING RETURNING id::text AS id"
    )
    .select_one()
    .await?
    .or_abort(409)?;
    Ok(Json(Reply {
        id: row.try_get("id")?,
        key: None,
    }))
}

fn secret() -> String {
    format!("afg-{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

// Only the assigned person may consent. External tracking additionally needs a
// separate operator to provision the device after the person's acceptance.
async fn start(r: Request) -> laravel::Result<Json<Reply>> {
    let input = read::<Target>(&r, 512)?;
    let op = input.op.to_string();
    let id = input.id.to_string();
    let user = operator(&r, &op).await?;
    ensure(field_role(&user), 403)?;
    let me = user.id;
    let key = secret();
    let row = db::query!(
        "UPDATE aidflow_gps g SET accepted_at=now(),
        issued_at=CASE WHEN source='phone' THEN now() END,
        secret=CASE WHEN source='phone' THEN sha256(convert_to({key},'UTF8')) END
        WHERE id={id}::text::uuid AND op={op}::text::uuid AND actor={me}::text::uuid
        AND accepted_at IS NULL AND EXISTS(SELECT 1 FROM aidflow_gps_allowed a WHERE a.id=g.id)
        RETURNING source"
    )
    .select_one()
    .await?
    .or_abort(409)?;
    let source: String = row.try_get("source")?;
    Ok(Json(Reply {
        id,
        key: (source == "phone").then_some(key),
    }))
}

async fn rotate(r: Request) -> laravel::Result<Json<Reply>> {
    let input = read::<Target>(&r, 512)?;
    let op = input.op.to_string();
    let id = input.id.to_string();
    let user = operator(&r, &op).await?;
    ensure(coordinator(&user), 403)?;
    let key = secret();
    let written = db::query!(
        "UPDATE aidflow_gps g SET issued_at=now(),
        secret=sha256(convert_to({key},'UTF8')) WHERE id={id}::text::uuid AND op={op}::text::uuid
        AND source<>'phone' AND accepted_at IS NOT NULL
        AND EXISTS(SELECT 1 FROM aidflow_gps_allowed a WHERE a.id=g.id)"
    )
    .update()
    .await?;
    ensure(written == 1, 409)?;
    Ok(Json(Reply { id, key: Some(key) }))
}

async fn stop(r: Request) -> laravel::Result<Json<bool>> {
    let input = read::<Target>(&r, 512)?;
    let op = input.op.to_string();
    let id = input.id.to_string();
    let user = operator(&r, &op).await?;
    let team = coordinator(&user);
    let me = user.id;
    // Revocation and deletion of every position share the same transaction.
    let deleted = db::query!(
        "DELETE FROM aidflow_gps WHERE id={id}::text::uuid AND op={op}::text::uuid
        AND ({team} OR actor={me}::text::uuid)"
    )
    .delete()
    .await?;
    ensure(deleted == 1, 404)?;
    Ok(Json(true))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    at: i64,
    lat: f64,
    lon: f64,
    accuracy: Option<f64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhonePoint {
    key: String,
    point: Point,
}
#[derive(Serialize)]
struct Receipt {
    stored: bool,
}

impl Point {
    fn valid(&self, now: i64) -> bool {
        (now - 120_000..=now + 10_000).contains(&self.at)
            && (-90.0..=90.0).contains(&self.lat)
            && (-180.0..=180.0).contains(&self.lon)
            && self.accuracy.is_none_or(|a| a > 0.0 && a <= 10_000.0)
    }
}

async fn receive(
    key: &str,
    source: &str,
    device: i64,
    user: Option<&str>,
    point: Point,
) -> laravel::Result<Json<Receipt>> {
    // A stale phone lease does not invalidate an otherwise valid user session.
    let rejected: u16 = if user.is_some() { 403 } else { 401 };
    ensure(
        key.len() == 68
            && key.starts_with("afg-")
            && key.as_bytes()[4..].iter().all(u8::is_ascii_hexdigit),
        rejected,
    )?;
    ensure(point.valid(now()), 422)?;
    let row = db::query!(
        "SELECT id::text AS id,op::text AS op,actor::text AS actor,vehicle::text AS vehicle
        FROM aidflow_gps_allowed WHERE secret=sha256(convert_to({key},'UTF8')) AND source={source}
        AND device={device}"
    )
    .select_one()
    .await?
    .or_abort(rejected)?;
    let actor: String = row.try_get("actor")?;
    let op: String = row.try_get("op")?;
    let vehicle: String = row.try_get("vehicle")?;
    let id: String = row.try_get("id")?;
    ensure(
        user.is_none_or(|u| u == actor)
            && auth::active_field_user(&actor).await?
            && field::member(&op, &actor).await?
            && field::vehicle(&op, &vehicle).await?,
        403,
    )?;
    let Point {
        at,
        lat,
        lon,
        accuracy,
    } = point;
    let accuracy = accuracy.unwrap_or(0.0);
    // Compare-and-set the current credential and time in the same statement as
    // the insert. Racing retries, rotation or revocation cannot add a second fix.
    let written = db::query!(
        "WITH granted AS (
        UPDATE aidflow_gps g SET latest={at} WHERE g.id={id}::text::uuid
        AND g.secret=sha256(convert_to({key},'UTF8')) AND g.expires_at>now()
        AND (g.latest IS NULL OR g.latest+10000<={at})
        AND {at}>=floor(extract(epoch FROM g.issued_at))*1000
        AND EXISTS(SELECT 1 FROM aidflow_gps_allowed a WHERE a.id=g.id) RETURNING g.id)
        INSERT INTO aidflow_fixes(track,at_ms,lat,lon,accuracy)
        SELECT id,{at},{lat},{lon},NULLIF({accuracy}::double precision,0) FROM granted"
    )
    .update()
    .await?;
    Ok(Json(Receipt {
        stored: written == 1,
    }))
}

async fn phone(r: Request) -> laravel::Result<Json<Receipt>> {
    let user = auth::require(&r).await?;
    ensure(field_role(&user), 403)?;
    let packet = read::<PhonePoint>(&r, 1024)?;
    ensure(packet.point.accuracy.is_some(), 422)?;
    receive(&packet.key, "phone", 0, Some(&user.id), packet.point).await
}
async fn external(r: Request) -> laravel::Result<Json<Receipt>> {
    receive(
        r.bearer_token().or_abort(401)?,
        "external",
        0,
        None,
        read(&r, 1024)?,
    )
    .await
}

// Accept Traccar's position JSON forwarding envelope. Never persist raw
// attributes, the device's uniqueId, the user's address or event metadata.
#[derive(Deserialize)]
struct Forward {
    position: Position,
    device: Device,
}
#[derive(Deserialize)]
struct Device {
    id: i64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Position {
    device_id: i64,
    valid: bool,
    fix_time: String,
    latitude: f64,
    longitude: f64,
    accuracy: Option<f64>,
    #[serde(default)]
    outdated: bool,
}
impl Forward {
    fn convert(self) -> laravel::Result<(i64, Point)> {
        let p = self.position;
        ensure(
            p.valid && !p.outdated && p.device_id > 0 && p.device_id == self.device.id,
            422,
        )?;
        let at = OffsetDateTime::parse(&p.fix_time, &Rfc3339).map_err(|_| laravel::abort(422))?;
        Ok((
            p.device_id,
            Point {
                lat: p.latitude,
                lon: p.longitude,
                at: (at.unix_timestamp_nanos() / 1_000_000) as i64,
                accuracy: p.accuracy.filter(|a| *a != 0.0),
            },
        ))
    }
}
async fn traccar(r: Request) -> laravel::Result<Json<Receipt>> {
    let key = r.bearer_token().or_abort(401)?;
    let (device, point) = read::<Forward>(&r, 32768)?.convert()?;
    receive(key, "traccar", device, None, point).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valid_bounds_and_age() {
        let mut p = Point {
            lat: 8.98,
            lon: -79.5,
            accuracy: Some(10.),
            at: 1_000_000,
        };
        assert!(p.valid(1_005_000));
        assert!(!p.valid(1_121_000));
        assert!(!p.valid(989_000));
        p.lat = 91.;
        assert!(!p.valid(p.at));
    }
    #[test]
    fn discards_extra_attributes_and_binds_device() {
        let json = r#"{"device":{"id":23,"uniqueId":"ignored"},"position":{"deviceId":23,"fixTime":"2026-12-14T00:00:00.000Z","valid":true,"latitude":9.2,"longitude":-79.8,"accuracy":0,"attributes":{"test":"unused"}}}"#;
        let packet = |s: &str| serde_json::from_str::<Forward>(s).unwrap().convert();
        let (_, point) = packet(json).unwrap();
        assert!(point.accuracy.is_none());
        assert!(packet(&json.replace("23,\"uniqueId", "24,\"uniqueId")).is_err());
        assert!(packet(&json.replace("true", "false")).is_err());
    }
}
