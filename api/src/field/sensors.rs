//! Environmental data only. Never accept coordinates, person IDs or an operation
//! from a device. A key identifies one assignment and is never returned by a read.
use super::*;
use laravel::db::Transaction;
use serde_json::{Value, json};
use time::OffsetDateTime;

pub(super) fn register(r: &mut Router) {
    r.post("/aidflow/sensors/list", list);
    r.post("/aidflow/sensors/bind", bind);
    r.post("/aidflow/sensors/rotate", rotate);
    r.post("/aidflow/sensors/stop", stop);
    r.post("/aidflow/sensors/reading", reading);
}
fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}
fn secret() -> String {
    format!("afs-{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    op: Uuid,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Select {
    op: Uuid,
    id: Uuid,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    low: i16,
    high: i16,
    rh_low: i16,
    rh_high: i16,
    interval: i16,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bind {
    op: Uuid,
    serial: String,
    kind: String,
    target: Uuid,
    hours: i32,
    settings: Settings,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    serial: String,
    at: i64,
    celsius: f64,
    humidity: f64,
    mv: Option<i32>,
}

async fn manage(
    r: &Request,
    op: &str,
    tx: &mut Transaction<'_>,
) -> laravel::Result<(String, Board)> {
    let u = auth::require(r).await?;
    fail(manager(&u.role), 403)?;
    let admin = u.role == "admin";
    let who = u.id;
    let row=db::query!(tx,"SELECT snapshot::text AS data FROM aidflow_ops WHERE id::text={op} AND enabled AND ({admin} OR jsonb_exists(snapshot->'members',{who})) FOR UPDATE").select_one().await?.or_abort(403)?;
    let data: String = row.try_get("data")?;
    Ok((who, serde_json::from_str(&data)?))
}
async fn bind(r: Request) -> laravel::Result<Json<Value>> {
    let input: Bind = read(&r)?;
    let op = input.op.to_string();
    let serial = input.serial;
    let kind = input.kind;
    let target = input.target.to_string();
    let s = input.settings;
    check(
        (1..=36).contains(&serial.len())
            && serial
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
            && (1..=720).contains(&input.hours)
            && s.low >= -1000
            && s.high <= 800
            && s.low < s.high
            && s.rh_low >= 0
            && s.rh_low < s.rh_high
            && s.rh_high <= 100
            && (1..=1440).contains(&s.interval),
    )?;
    let mut tx = db::begin().await?;
    let (who, b) = manage(&r, &op, &mut tx).await?;
    check(match kind.as_str() {
        "chamber" => b
            .facilities
            .iter()
            .any(|f| f.point == input.target && f.enabled && f.cold_kg > 0),
        "vehicle" => b.vehicles.iter().any(|v| v.id == input.target),
        "container" => b.deliveries.iter().any(|j| {
            j.id == input.target
                && matches!(j.status.as_str(), "reserved" | "en_route")
                && j.control.as_ref().is_some_and(|c| c.spec.is_some())
        }),
        _ => false,
    })?;
    let started = now();
    let expires = started + i64::from(input.hours) * 3600;
    let settings = serde_json::to_string(&s)?;
    let key = secret();
    db::query!(tx,"UPDATE aidflow_sensors SET stopped=expires, secret=NULL WHERE op::text={op} AND stopped IS NULL AND expires<={started}").update().await?;
    let row=db::query!(tx,"INSERT INTO aidflow_sensors(op,sponsor,serial,kind,target,settings,started,expires,secret)
 SELECT {op}::text::uuid,{who}::text::uuid,{serial},{kind},{target}::text::uuid,{settings}::text::jsonb,{started},{expires},sha256(convert_to({key},'UTF8'))
 WHERE (SELECT count(*) FROM aidflow_sensors WHERE op::text={op} AND stopped IS NULL)<64 ON CONFLICT DO NOTHING RETURNING id::text AS id").select_one().await?.or_abort(409)?;
    let id: String = row.try_get("id")?;
    if let Some(d) = b.deliveries.iter().find(|d| {
        d.status == "en_route"
            && ((kind == "vehicle" && d.vehicle == input.target)
                || (kind == "container" && d.id == input.target))
    }) {
        let trip = d.id.to_string();
        db::query!(
            tx,
            "UPDATE aidflow_sensors SET trip={trip}::text::uuid WHERE id={id}::text::uuid"
        )
        .update()
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({"id":id,"key":key})))
}
async fn rotate(r: Request) -> laravel::Result<Json<Value>> {
    let e: Select = read(&r)?;
    let op = e.op.to_string();
    let id = e.id.to_string();
    let key = secret();
    let mut tx = db::begin().await?;
    let (who, _) = manage(&r, &op, &mut tx).await?;
    let at = now();
    let n=db::query!(tx,"UPDATE aidflow_sensors SET secret=sha256(convert_to({key},'UTF8')),rotated={at},sponsor={who}::text::uuid
 WHERE id::text={id} AND op::text={op} AND stopped IS NULL AND expires>{at}").update().await?;
    fail(n == 1, 409)?;
    tx.commit().await?;
    Ok(Json(json!({"id":id,"key":key})))
}
async fn stop(r: Request) -> laravel::Result<Json<bool>> {
    let e: Select = read(&r)?;
    let op = e.op.to_string();
    let id = e.id.to_string();
    let at = now();
    let mut tx = db::begin().await?;
    let (who, _) = manage(&r, &op, &mut tx).await?;
    let n=db::query!(tx,"UPDATE aidflow_sensors SET secret=NULL,stopped=LEAST(expires,{at}),stopped_by={who}::text::uuid WHERE id::text={id} AND op::text={op} AND stopped IS NULL").update().await?;
    fail(n == 1, 409)?;
    tx.commit().await?;
    Ok(Json(true))
}

async fn reading(r: Request) -> laravel::Result<Json<bool>> {
    let key = r.bearer_token().or_abort(401)?;
    fail(key.len() == 68 && key.starts_with("afs-"), 401)?;
    let p: Sample = read(&r)?;
    let at = p.at;
    let time = now();
    let serial = p.serial;
    check(
        (time - 120..=time).contains(&at)
            && (-100.0..=80.0).contains(&p.celsius)
            && (0.0..=100.0).contains(&p.humidity)
            && p.mv.is_none_or(|m| (1000..=6000).contains(&m)),
    )?;
    let temp = (p.celsius * 1000.0).round() as i32;
    let rh = (p.humidity * 1000.0).round() as i32;
    let mv = p.mv.unwrap_or(0);
    let mut tx = db::begin().await?;
    // Serialize receipt/departure and data intake on the same operation.
    let row=db::query!(tx,"SELECT s.id::text AS id FROM aidflow_ops o JOIN aidflow_sensors_allowed s ON s.op=o.id WHERE s.serial={serial} AND s.secret=sha256(convert_to({key},'UTF8')) FOR UPDATE OF o").select_one().await?.or_abort(401)?;
    let id: String = row.try_get("id")?;
    let n=db::query!(tx,"WITH granted AS (UPDATE aidflow_sensors s SET latest={at}
 WHERE s.id={id}::text::uuid AND s.secret=sha256(convert_to({key},'UTF8')) AND s.serial={serial}
 AND EXISTS(SELECT 1 FROM aidflow_sensors_allowed a WHERE a.id=s.id)
 AND {at}>=COALESCE(s.rotated,s.started) AND (s.latest IS NULL OR {at}>=s.latest+10) RETURNING id)
 INSERT INTO aidflow_samples(binding,at,temp,rh,mv) SELECT id,{at},{temp},{rh},NULLIF({mv},0) FROM granted").update().await?;
    fail(n == 1, 409)?;
    tx.commit().await?;
    Ok(Json(true))
}
async fn list(r: Request) -> laravel::Result<Json<Value>> {
    let input: Scope = read(&r)?;
    let op = input.op.to_string();
    let u = auth::require(&r).await?;
    let team = matches!(
        u.role.as_str(),
        "admin" | "manager" | "dispatcher" | "warehouse" | "auditor"
    );
    fail(team || field_role(&u.role), 403)?;
    access(&op, &u).await?;
    let who = u.id;
    let time = now();
    let row=db::query!("SELECT COALESCE(jsonb_agg(res ORDER BY started DESC),'[]')::text AS data FROM (
 SELECT s.started,jsonb_build_object('id',s.id,'serial',s.serial,'kind',s.kind,'target',s.target,'settings',s.settings,'started',s.started,'expires',s.expires,
 'stopped',s.stopped,'enabled',EXISTS(SELECT 1 FROM aidflow_sensors_allowed a WHERE a.id=s.id),
 'samples',COALESCE((SELECT jsonb_agg(x ORDER BY x.at) FROM (SELECT at,temp,rh,mv FROM aidflow_samples WHERE binding=s.id ORDER BY at DESC LIMIT 60) x),'[]')) AS res
 FROM aidflow_sensors s JOIN aidflow_ops o ON o.id=s.op AND o.enabled
 WHERE s.op={op}::text::uuid AND ({team} OR (s.stopped IS NULL AND EXISTS(SELECT 1 FROM jsonb_array_elements(o.snapshot->'deliveries') d
 WHERE d->>'operator'={who} AND d->>'status' IN ('reserved','en_route','arrived') AND
 ((s.kind='vehicle' AND d->>'vehicle'=s.target::text) OR (s.kind='container' AND d->>'id'=s.target::text)))))
 ORDER BY (s.stopped IS NULL) DESC,s.started DESC LIMIT 80) result").select_one().await?.or_abort(500)?;
    let data: String = row.try_get("data")?;
    Ok(Json(
        json!({"now":time,"bindings":serde_json::from_str::<Value>(&data)?}),
    ))
}

pub(crate) async fn cleanup() -> laravel::Result<()> {
    db::query!("UPDATE aidflow_sensors SET stopped=LEAST(expires,extract(epoch from now())::bigint),secret=NULL WHERE stopped IS NULL AND expires<=extract(epoch FROM now())").update().await?;
    db::query!("DELETE FROM aidflow_samples x WHERE x.at<extract(epoch from now()-interval '30 days')
 AND NOT EXISTS(SELECT 1 FROM aidflow_sensors s JOIN aidflow_ops o ON o.id=s.op WHERE s.id=x.binding AND o.enabled AND EXISTS(SELECT 1 FROM jsonb_array_elements(o.snapshot->'deliveries') d WHERE d->>'status'='en_route' AND d->>'id'=s.trip::text))").delete().await?;
    Ok(())
}

// A summary is kept with the shipment even after retention expires for individual samples.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(super) struct Evidence {
    serial: String,
    kind: String,
    count: i64,
    min_temp: Option<i32>,
    max_temp: Option<i32>,
    min_rh: Option<i32>,
    max_rh: Option<i32>,
    gap: bool,
    temperature: bool,
    humidity: bool,
}
async fn evidence(
    tx: &mut Transaction<'_>,
    op: &str,
    d: &Delivery,
    site: Uuid,
    at: i64,
    departing: bool,
) -> laravel::Result<Vec<Evidence>> {
    let c = d.control.as_ref().or_abort(422)?;
    let spec = c.spec.as_ref().or_abort(422)?;
    let low = i32::from(spec.low) * 100;
    let high = i32::from(spec.high) * 100;
    let max_interval = i32::from(spec.interval) * 60;
    let start = if departing {
        at
    } else {
        c.departed.or_abort(422)?
    };
    let trip = d.id.to_string();
    let vehicle = d.vehicle.to_string();
    let point = site.to_string();
    if departing {
        db::query!(tx,"UPDATE aidflow_sensors SET trip={trip}::text::uuid WHERE op={op}::text::uuid AND stopped IS NULL AND ((kind='vehicle' AND target::text={vehicle}) OR (kind='container' AND target::text={trip}))").update().await?;
    }
    let row=db::query!(tx,"WITH selected AS (
 SELECT s.*, greatest((s.settings->>'low')::int*100,{low}) AS lo,least((s.settings->>'high')::int*100,{high}) AS hi,
 (s.settings->>'rh_low')::int*1000 AS dry,(s.settings->>'rh_high')::int*1000 AS wet,
 least((s.settings->>'interval')::int*60,{max_interval}) AS span,
 CASE WHEN s.kind='chamber' THEN {at}::bigint ELSE greatest({start}::bigint,s.started) END AS begin_at
 FROM aidflow_sensors s WHERE s.op={op}::text::uuid AND s.started<={at} AND
 (s.trip::text={trip} OR
 (s.kind='chamber' AND s.target::text={point} AND s.stopped IS NULL))
 ), bounds AS (
 SELECT s.*,coalesce((SELECT max(at) FROM aidflow_samples WHERE binding=s.id AND at<=s.begin_at),s.begin_at) AS since FROM selected s
 ), summary AS (
 SELECT s.serial,s.kind, m.n AS count,m.min_temp,m.max_temp,m.min_rh,m.max_rh,
 (m.n=0 OR {at}::bigint-m.last_at>s.span OR m.max_gap>s.span OR m.first_at-s.begin_at>s.span OR
 (s.stopped IS NOT NULL OR NOT EXISTS(SELECT 1 FROM aidflow_sensors_allowed a WHERE a.id=s.id))) AS gap,
 coalesce(m.min_temp<s.lo OR m.max_temp>s.hi,false) AS temperature,
 coalesce(m.min_rh<s.dry OR m.max_rh>s.wet,false) AS humidity
 FROM bounds s CROSS JOIN LATERAL (
 SELECT count(*) AS n,min(at) AS first_at,max(at) AS last_at,min(temp) AS min_temp,max(temp) AS max_temp,
 min(rh) AS min_rh,max(rh) AS max_rh,coalesce(max(delta),0) AS max_gap FROM (
 SELECT x.*,x.at-lag(x.at) OVER(ORDER BY x.at) AS delta FROM aidflow_samples x
 WHERE x.binding=s.id AND x.at>=s.since AND x.at<={at}) z
 ) m)
 SELECT coalesce(jsonb_agg(summary),'[]')::text AS result FROM summary").select_one().await?.or_abort(500)?;
    let raw: String = row.try_get("result")?;
    Ok(serde_json::from_str(&raw)?)
}
pub(super) async fn enforce(
    tx: &mut Transaction<'_>,
    op: &str,
    b: &mut Board,
    a: &Action,
    user: &str,
) -> laravel::Result<()> {
    let at = now();
    match a {
        Action::Move { id, status, .. } => {
            let d = b
                .deliveries
                .iter_mut()
                .find(|j| j.id == *id)
                .or_abort(422)?;
            if d.control.as_ref().is_some_and(|c| c.spec.is_some()) && status != "cancelled" {
                let departing = status == "en_route";
                let rows = evidence(
                    tx,
                    op,
                    d,
                    if departing { d.from } else { d.to },
                    at,
                    departing,
                )
                .await?;
                let c = d.control.as_mut().or_abort(422)?;
                for e in &rows {
                    if departing {
                        check(!e.gap && !e.temperature && !e.humidity)?;
                    }
                    if e.temperature {
                        c.alert("sensor_temp")
                    }
                    if e.humidity {
                        c.alert("sensor_rh")
                    }
                    if e.gap {
                        c.alert("sensor_gap")
                    }
                }
                if !departing {
                    c.evidence.retain(|e| e.kind == "chamber");
                } else {
                    c.evidence.clear();
                }
                c.evidence.extend(rows);
            }
            if matches!(status.as_str(), "arrived" | "cancelled") {
                let id = id.to_string();
                db::query!(tx,"UPDATE aidflow_sensors SET stopped=LEAST(expires,{at}),stopped_by={user}::text::uuid,secret=NULL WHERE op::text={op} AND kind='container' AND target::text={id} AND stopped IS NULL").update().await?;
            }
        }
        Action::Archive => {
            db::query!(tx,"UPDATE aidflow_sensors SET stopped=LEAST(expires,{at}),stopped_by={user}::text::uuid,secret=NULL WHERE op::text={op} AND stopped IS NULL").update().await?;
        }
        Action::Receive { id, received, .. } if *received > 0 => {
            let j = b.deliveries.iter().find(|d| d.id == *id).or_abort(422)?;
            if b.node(j.to)?.hub {
                chamber(tx, op, b, j.to, j.item, at).await?
            }
        }
        Action::Stock { hub, item, .. } => chamber(tx, op, b, *hub, *item, at).await?,
        Action::Intake { receipt } => {
            let o = &b
                .donations
                .iter()
                .find(|d| d.id == receipt.id)
                .or_abort(422)?
                .offer;
            chamber(tx, op, b, o.hub, o.item, at).await?
        }
        _ => (),
    }
    Ok(())
}
async fn chamber(
    tx: &mut Transaction<'_>,
    op: &str,
    b: &Board,
    hub: Uuid,
    item: Uuid,
    at: i64,
) -> laravel::Result<()> {
    if !b.item(item)?.cold {
        return Ok(());
    }
    let s = b.specs.iter().find(|s| s.item == item).or_abort(422)?;
    let low = i32::from(s.low) * 100;
    let high = i32::from(s.high) * 100;
    let id = hub.to_string();
    let span = i32::from(s.interval) * 60;
    let bad=db::query!(tx,"SELECT 1 FROM aidflow_sensors s LEFT JOIN aidflow_samples x ON x.binding=s.id AND x.at=s.latest
 WHERE s.op::text={op} AND s.target::text={id} AND s.kind='chamber' AND s.stopped IS NULL AND (
 NOT EXISTS(SELECT 1 FROM aidflow_sensors_allowed a WHERE a.id=s.id) OR x.at IS NULL OR
 {at}::bigint-x.at>least((settings->>'interval')::int*60,{span}) OR
 x.temp NOT BETWEEN greatest((settings->>'low')::int*100,{low}) AND least((settings->>'high')::int*100,{high}) OR
 x.rh NOT BETWEEN (settings->>'rh_low')::int*1000 AND (settings->>'rh_high')::int*1000)").select_one().await?;
    check(bad.is_none())
}
