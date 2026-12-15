//! Public calls are opt-in. Contacts never enter operational snapshots, manifests or event logs.
use super::*;
use donations::Source;
use laravel::db::Transaction;
use ring::{aead, hmac};
use serde_json::{Value, json};
use time::OffsetDateTime;
mod decisions;
pub(super) use decisions::{Decision, Reservation};

pub(super) fn register(r: &mut Router) {
    r.get("/aidflow/community/map", map);
    r.post("/aidflow/community/apply", apply);
    r.post("/aidflow/community/track", track);
    r.post("/aidflow/community/withdraw", withdraw);
    r.post("/aidflow/community/inbox", inbox);
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Skill {
    Driver,
    Warehouse,
    FirstAid,
    Logistics,
    Translation,
    Other,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Call {
    id: Uuid,
    hub: Uuid,
    site: Uuid,
    item: Option<Uuid>,
    skill: Option<Skill>,
    seats: u16,
    until: Day,
    open: bool,
    #[serde(default)]
    assigned: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Own,
    Ride,
    #[serde(rename = "self")]
    SelfManaged,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Help {
    Gift {
        source: Source,
        origin: String,
        qty: u32,
        food: bool,
        expires: Option<Day>,
    },
    Volunteer {
        skill: Skill,
        place: u32,
        mode: Mode,
        seats: u8,
        kg: u32,
        hours: u8,
        date: Day,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Application {
    call: Option<Uuid>,
    alias: String,
    email: String,
    consent: bool,
    help: Help,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ticket {
    code: String,
}
#[derive(Serialize, Deserialize, Copy, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Stage {
    Pending,
    Declined,
    Withdrawn,
    Adopted,
    Approved,
    Planned,
    Outbound,
    Serving,
    Returning,
    Completed,
    Cancelled,
}
#[derive(Serialize, Deserialize)]
struct Update {
    at: String,
    stage: Stage,
}
#[derive(Serialize, Deserialize)]
struct Entry {
    id: Uuid,
    call: Option<Uuid>,
    help: Help,
    stage: Stage,
    created: String,
    ride: Option<decisions::Ride>,
    donation: Option<Uuid>,
    history: Vec<Update>,
}
fn timestamp() -> String {
    let d = OffsetDateTime::now_utc();
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        d.date(),
        d.hour(),
        d.minute(),
        d.second()
    )
}
impl Entry {
    fn set(&mut self, stage: Stage) {
        self.stage = stage;
        self.history.push(Update {
            at: timestamp(),
            stage,
        });
    }
}
impl Board {
    pub(super) fn publish(&mut self, a: &Action, id: Uuid) -> laravel::Result<()> {
        match a {
            Action::Publish {
                hub,
                site,
                item,
                skill,
                seats,
                until,
            } => {
                let today = Day::today();
                check(
                    !id.is_nil()
                        && self.calls.len() < 500
                        && self.node(*hub)?.hub
                        && !self.node(*site)?.hub
                        && (item.is_some() || skill.is_some())
                        && (if skill.is_some() {
                            (1..=100).contains(seats)
                        } else {
                            *seats == 0
                        })
                        && (0..=90).contains(&until.distance(today)),
                )?;
                check(!self.calls.iter().any(|c| {
                    c.id == id
                        || (c.open
                            && c.until >= today
                            && c.site == *site
                            && ((item.is_some() && c.item == *item)
                                || (skill.is_some() && c.skill == *skill)))
                }))?;
                if let Some(i) = item {
                    check(self.public_gap(*site, *i) > 0)?;
                }
                self.calls.push(Call {
                    id,
                    hub: *hub,
                    site: *site,
                    item: *item,
                    skill: *skill,
                    seats: *seats,
                    until: *until,
                    open: true,
                    assigned: 0,
                });
            }
            Action::Unpublish { id } => {
                let c = self
                    .calls
                    .iter_mut()
                    .find(|c| c.id == *id && c.open)
                    .or_abort(422)?;
                c.open = false;
            }
            _ => return Err(laravel::abort(422)),
        }
        Ok(())
    }
    fn public_gap(&self, site: Uuid, item: Uuid) -> u64 {
        let n = self.needs.iter().find(|n| n.item == item && n.site == site);
        let remaining = n
            .map_or(0, |n| u64::from(n.qty - n.served))
            .saturating_sub(self.reserved(site, item));
        remaining.min(self.shortage(item, Uuid::nil()))
    }
    fn listing(&self, c: &Call) -> laravel::Result<Option<Value>> {
        if !c.open || c.until < Day::today() {
            return Ok(None);
        }
        let seats = c.seats.saturating_sub(c.assigned);
        let mut goods = Value::Null;
        let mut urgent = false;
        if let Some(i) = c.item {
            let qty = self.public_gap(c.site, i);
            if qty > 0 {
                let item = self.item(i)?;
                urgent = self
                    .needs
                    .iter()
                    .any(|n| n.site == c.site && n.item == i && n.urgent);
                goods = json!({"name":item.name,"unit":item.unit,"qty":qty,"cold":item.cold,
 "dated":self.policy.expiry||item.cold,"min_days":self.policy.min_days,"local_only":self.policy.local_only});
            }
        }
        if seats == 0 && goods.is_null() {
            return Ok(None);
        }
        Ok(Some(
            json!({"id":c.id,"place":self.node(c.site)?.place,"origin":self.node(c.hub)?.place,
 "urgent":urgent,"until":c.until,"goods":goods,"skill":c.skill.filter(|_|seats>0),"seats":seats}),
        ))
    }
    fn opportunity(&self, id: Uuid) -> laravel::Result<&Call> {
        self.calls
            .iter()
            .find(|c| c.id == id && c.open && c.until >= Day::today())
            .or_abort(409)
    }
    fn gift(&self, c: &Call, help: &Help, entry: Uuid, code: String) -> laravel::Result<Offer> {
        let Help::Gift {
            source,
            origin,
            qty,
            food,
            expires,
        } = help
        else {
            return Err(laravel::abort(422));
        };
        let item = c.item.or_abort(422)?;
        check(
            matches!(source, Source::Company | Source::Community)
                && u64::from(*qty) <= self.public_gap(c.site, item),
        )?;
        let o = Offer {
            hub: c.hub,
            item,
            qty: *qty,
            code,
            expires: *expires,
            food: *food,
            source: source.clone(),
            origin: origin.clone(),
            reference: format!("WEB-{}", entry.simple()),
        };
        self.validate_offer(&o)?;
        Ok(o)
    }
}

async fn map(_: Request) -> laravel::Result<Json<Vec<Value>>> {
    let rows=db::query!("SELECT snapshot::text AS raw FROM aidflow_ops WHERE enabled AND (snapshot->'calls') @> '[{{\"open\":true}}]'::jsonb ORDER BY updated DESC").select().await?;
    let mut calls = Vec::new();
    for row in rows {
        let raw: String = row.try_get("raw")?;
        let b: Board = serde_json::from_str(&raw)?;
        for c in &b.calls {
            if let Some(v) = b.listing(c)? {
                calls.push(v)
            }
        }
    }
    Ok(Json(calls))
}

fn email_ok(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    (5..=120).contains(&s.len())
        && (1..=64).contains(&local.len())
        && local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_{}|~".contains(&b))
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && domain.contains('.')
        && domain.split('.').all(|part| {
            !part.is_empty()
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}
fn key(label: &[u8]) -> laravel::Result<hmac::Tag> {
    let input = std::env::var("APP_KEY")
        .ok()
        .filter(|s| s.trim().len() >= 32)
        .or_abort(503)?;
    Ok(hmac::sign(
        &hmac::Key::new(hmac::HMAC_SHA256, input.as_bytes()),
        label,
    ))
}
fn cipher() -> laravel::Result<aead::LessSafeKey> {
    let material = key(b"AidFlow / community contacts / AES-256-GCM / v1")?;
    Ok(aead::LessSafeKey::new(
        aead::UnboundKey::new(&aead::AES_256_GCM, material.as_ref())
            .map_err(|_| laravel::abort(503))?,
    ))
}
fn seal(id: Uuid, alias: &str, email: &str) -> laravel::Result<Vec<u8>> {
    let mut packet = auth::random(12)?;
    let nonce = aead::Nonce::try_assume_unique_for_key(&packet).map_err(|_| laravel::abort(500))?;
    let mut data = serde_json::to_vec(&(alias, email))?;
    cipher()?
        .seal_in_place_append_tag(nonce, aead::Aad::from(id.as_bytes()), &mut data)
        .map_err(|_| laravel::abort(500))?;
    packet.extend(data);
    Ok(packet)
}
fn contact(id: Uuid, packet: Vec<u8>) -> laravel::Result<(String, String)> {
    if packet.is_empty() {
        return Ok(Default::default());
    }
    let (iv, mut data) = packet
        .split_at_checked(12)
        .map(|(iv, rest)| (iv, rest.to_vec()))
        .or_abort(503)?;
    let nonce = aead::Nonce::try_assume_unique_for_key(iv).map_err(|_| laravel::abort(503))?;
    let raw = cipher()?
        .open_in_place(nonce, aead::Aad::from(id.as_bytes()), &mut data)
        .map_err(|_| laravel::abort(503))?;
    Ok(serde_json::from_slice(raw)?)
}

async fn apply(r: Request) -> laravel::Result<Json<Value>> {
    let a: Application = read(&r)?;
    check(
        a.consent
            && (2..=48).contains(&a.alias.chars().count())
            && a.alias.trim() == a.alias
            && a.alias.chars().any(char::is_alphanumeric)
            && a.alias
                .chars()
                .all(|ch| ch.is_alphanumeric() || " ._-".contains(ch))
            && email_ok(&a.email),
    )?;
    if let Help::Volunteer {
        date,
        hours,
        seats,
        kg,
        mode,
        place,
        ..
    } = &a.help
    {
        check(
            known(*place)
                && (0..=90).contains(&date.distance(Day::today()))
                && (1..=16).contains(hours)
                && *seats <= 8
                && *kg <= 3500
                && (*mode == Mode::Own || (*seats == 0 && *kg == 0)),
        )?;
    } else {
        check(a.call.is_some())?
    }
    let id = Uuid::new_v4();
    let mut tx = db::begin().await?;
    let op = if let Some(call) = a.call {
        let selector = json!([{"id":call}]).to_string();
        let row=db::query!(tx,"SELECT id::text AS op,snapshot::text AS raw FROM aidflow_ops WHERE enabled AND (snapshot->'calls') @> CAST({selector} AS text)::jsonb FOR SHARE").select_one().await?.or_abort(409)?;
        let raw: String = row.try_get("raw")?;
        let b: Board = serde_json::from_str(&raw)?;
        let c = b.opportunity(call)?;
        match &a.help {
            Help::Gift { .. } => {
                b.gift(c, &a.help, id, id.to_string())?;
            }
            Help::Volunteer { skill, date, .. } => {
                check(Some(*skill) == c.skill && c.assigned < c.seats && *date <= c.until)?
            }
        }
        row.try_get("op")?
    } else {
        String::new()
    };
    let sealed = seal(id, &a.alias, &a.email)?;
    let emailkey = hmac::Key::new(
        hmac::HMAC_SHA256,
        key(b"AidFlow / community quotas / v1")?.as_ref(),
    );
    let tag = hmac::sign(&emailkey, a.email.to_ascii_lowercase().as_bytes())
        .as_ref()
        .to_vec();
    // Serialize the quota check across all replicas. No client-supplied IP is trusted.
    db::query!(tx, "SELECT pg_advisory_xact_lock(77012486)")
        .select_one()
        .await?;
    let ok:bool=db::query!(tx,"SELECT (SELECT count(*) FROM aidflow_community WHERE created>now()-interval '1 hour')<300
 AND (SELECT count(*) FROM aidflow_community WHERE contact_key={tag} AND created>now()-interval '1 hour')<12 AS ok").select_one().await?.or_abort(500)?.try_get("ok")?;
    fail(ok, 429)?;
    let code = auth::secret(24)?;
    let digest = auth::fingerprint(&code);
    let mut entry = Entry {
        id,
        call: a.call,
        help: a.help,
        stage: Stage::Pending,
        created: timestamp(),
        ride: None,
        donation: None,
        history: vec![],
    };
    entry.set(Stage::Pending);
    let data = serde_json::to_string(&entry)?;
    let uid = id.to_string();
    db::query!(tx,"INSERT INTO aidflow_community(id,op,data,capability,contact,contact_key)
 VALUES(CAST({uid} AS text)::uuid,NULLIF(CAST({op} AS text),'')::uuid,CAST({data} AS text)::jsonb,{digest},{sealed},{tag})").update().await?;
    tx.commit().await?;
    Ok(Json(json!({"code":code})))
}

async fn inbox(r: Request) -> laravel::Result<Json<Vec<Value>>> {
    let user = auth::require(&r).await?;
    fail(manager(&user.role), 403)?;
    let arg: Read = read(&r)?;
    let op = arg.op.to_string();
    let admin = user.role == "admin";
    let uid = &user.id;
    let rows=db::query!("SELECT c.data::text AS payload,COALESCE(c.contact,''::bytea) AS sealed
 FROM aidflow_community c JOIN aidflow_ops o ON o.id::text={op} AND o.enabled AND ({admin} OR jsonb_exists(o.snapshot->'members',{uid}))
 WHERE c.op=o.id OR ({admin} AND c.op IS NULL AND c.data->>'stage'='pending')
 ORDER BY c.created DESC").select().await?;
    let mut result = Vec::new();
    for row in rows {
        let raw: String = row.try_get("payload")?;
        let e: Entry = serde_json::from_str(&raw)?;
        let (alias, email) = contact(e.id, row.try_get("sealed")?)?;
        let mut doc = serde_json::to_value(e)?;
        doc["alias"] = json!(alias);
        doc["email"] = json!(email);
        doc["consent"] = json!(true);
        result.push(doc)
    }
    Ok(Json(result))
}
fn projection(e: &Entry, board: Option<&Board>) -> laravel::Result<Value> {
    let call = board.and_then(|b| b.calls.iter().find(|c| Some(c.id) == e.call));
    let (mut place, mut origin, mut item) = (None, None, None);
    if let (Some(b), Some(c)) = (board, call) {
        place = Some(b.node(c.site)?.place);
        origin = Some(b.node(c.hub)?.place);
        item = c.item.and_then(|i| b.item(i).ok());
    }
    let trace = board.and_then(|b| e.donation.and_then(|d| b.trace(d)));
    Ok(
        json!({"stage":e.stage,"history":e.history,"created":e.created,"help":e.help,
 "place":place,"origin":origin,"goods":item.map(|i|&i.name),"unit":item.map(|i|&i.unit),"trace":trace,
 "ride":e.ride.as_ref().map(|v|json!({"at":v.at,"minutes":v.minutes}))}),
    )
}
fn ticket(r: &Request) -> laravel::Result<Vec<u8>> {
    let t: Ticket = read(r)?;
    fail(
        t.code.len() == 48 && t.code.as_bytes().iter().all(u8::is_ascii_hexdigit),
        404,
    )?;
    Ok(auth::fingerprint(&t.code.to_ascii_lowercase()))
}
async fn track(r: Request) -> laravel::Result<Json<Value>> {
    let hash = ticket(&r)?;
    let row=db::query!("SELECT c.data::text AS payload,COALESCE(o.snapshot::text,'null') AS snapshot FROM aidflow_community c LEFT JOIN aidflow_ops o ON c.op=o.id WHERE c.capability={hash}").select_one().await?.or_abort(404)?;
    let raw: String = row.try_get("payload")?;
    let snapshot: String = row.try_get("snapshot")?;
    let b: Option<Board> = serde_json::from_str(&snapshot)?;
    Ok(Json(projection(&serde_json::from_str(&raw)?, b.as_ref())?))
}
async fn withdraw(r: Request) -> laravel::Result<Json<Value>> {
    let hash = ticket(&r)?;
    let mut tx = db::begin().await?;
    let row = db::query!(
        tx,
        "SELECT data::text AS payload FROM aidflow_community WHERE capability={hash} FOR UPDATE"
    )
    .select_one()
    .await?
    .or_abort(404)?;
    let raw: String = row.try_get("payload")?;
    let mut e: Entry = serde_json::from_str(&raw)?;
    fail(e.stage == Stage::Pending, 409)?;
    e.set(Stage::Withdrawn);
    let data = serde_json::to_string(&e)?;
    db::query!(tx,"UPDATE aidflow_community SET data=CAST({data} AS text)::jsonb,contact=NULL,contact_key=NULL,updated=now() WHERE capability={hash}").update().await?;
    tx.commit().await?;
    Ok(Json(projection(&e, None)?))
}
pub(super) async fn ensure_resolved(tx: &mut Transaction<'_>, op: &str) -> laravel::Result<()> {
    let busy=db::query!(tx,"SELECT 1 FROM aidflow_community WHERE op::text={op} AND data->>'stage' IN ('pending','approved','planned','outbound','serving','returning') LIMIT 1").select_one().await?.is_some();
    check(!busy)
}
pub(crate) async fn cleanup() -> laravel::Result<()> {
    db::query!("UPDATE aidflow_community SET contact=NULL,contact_key=NULL WHERE contact IS NOT NULL AND (created<now()-interval '90 days' OR (updated<now()-interval '7 days' AND data->>'stage' IN ('completed','cancelled','declined')))").update().await?;
    db::query!("DELETE FROM aidflow_community WHERE created<now()-interval '180 days' AND data->>'stage' NOT IN ('approved','planned','outbound','serving','returning')").delete().await?;
    Ok(())
}
