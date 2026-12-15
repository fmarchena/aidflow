use super::{Command, Live, Mission, Trip};
use crate::{identity, load, scenario::label};
use laravel::{db, prelude::*};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub fn register(router: &mut Router) {
    router.get("/aidflow/strategy", show);
    router.get("/aidflow/strategy/session", session);
    router.post("/aidflow/strategy/invite", invite);
    router.post("/aidflow/strategy/revoke", revoke);
    router.post("/aidflow/strategy/quote", quote);
    router.post("/aidflow/strategy/advise", advise);
    router.post("/aidflow/strategy/events", change);
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Event {
    id: Uuid,
    revision: u32,
    action: Command,
}
#[derive(Serialize, Deserialize)]
struct Board {
    live: Live,
    events: Vec<Event>,
    #[serde(default)]
    room: Room,
}
#[derive(Serialize, Deserialize, Default)]
struct Room {
    name: String,
    region: String,
    grants: Vec<Grant>,
    receipts: Vec<Stamp>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Stamp {
    trip: usize,
    alias: String,
    confirmed: u64,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Role {
    Owner,
    Coordinator,
    Observer,
}
#[derive(Serialize, Deserialize, Clone)]
struct Member {
    id: Uuid,
    role: Role,
    alias: String,
}
#[derive(Serialize, Deserialize)]
struct Grant {
    member: Member,
    proof: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Invitation {
    name: String,
    region: String,
    alias: String,
    role: Role,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Revoke {
    member: Uuid,
}

// Return a separate projection. Never send grant digests, event logs or host keys.
#[derive(Serialize)]
struct RoomView {
    role: Role,
    alias: String,
    name: String,
    region: String,
    members: Vec<Member>,
    receipts: Vec<Stamp>,
    expires: i64,
}
#[derive(Serialize)]
struct Session {
    live: Live,
    room: RoomView,
}
#[derive(Serialize)]
struct Issued {
    code: String,
    room: RoomView,
}
#[derive(Serialize)]
struct Estimate {
    quote: Option<Trip>,
    problem: Option<&'static str>,
}
#[derive(Serialize)]
struct ResultView {
    #[serde(flatten)]
    session: Session,
    problem: Option<&'static str>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn read<T: serde::de::DeserializeOwned>(request: &Request) -> laravel::Result<T> {
    let bytes = request.content().or_abort(400)?;
    if bytes.len() > 4096 {
        return Err(laravel::abort(413));
    }
    serde_json::from_slice(bytes.as_ref()).map_err(|_| laravel::abort(422))
}

// Every write, including revocation, competes on the same database revision.
// Invitation management never changes the simulated clock's event revision.
struct Access {
    data: Board,
    address: String,
    version: i32,
    expires: i64,
    member: Option<Member>,
    create_for: Option<String>,
}
impl Access {
    fn role(&self) -> Role {
        self.member.as_ref().map_or(Role::Owner, |m| m.role)
    }
    fn alias(&self) -> String {
        self.member
            .as_ref()
            .map_or_else(|| "Central".into(), |m| m.alias.clone())
    }
    fn room(&self) -> RoomView {
        let room = &self.data.room;
        RoomView {
            role: self.role(),
            alias: self.alias(),
            name: room.name.clone(),
            region: room.region.clone(),
            members: if self.member.is_none() {
                room.grants.iter().map(|g| g.member.clone()).collect()
            } else {
                vec![]
            },
            receipts: room.receipts.clone(),
            expires: self.expires,
        }
    }
    fn session(self) -> Session {
        Session {
            room: self.room(),
            live: self.data.live,
        }
    }
    fn owner(&self) -> laravel::Result<()> {
        if self.member.is_some() {
            return Err(laravel::abort(403));
        }
        Ok(())
    }
    async fn save(&self) -> laravel::Result<()> {
        let snapshot = serde_json::to_string(&self.data)?;
        let address = &self.address;
        let version = self.version;
        let written = if let Some(key) = &self.create_for {
            db::query!(
                "INSERT INTO operations(token_hash,snapshot,revision,expires_at)
                 SELECT decode({address},'hex'),{snapshot},1,expires_at FROM operations
                 WHERE token_hash=sha256(convert_to({key},'UTF8')) AND expires_at>now()
                 ON CONFLICT DO NOTHING"
            )
            .update()
            .await?
        } else {
            db::query!(
                "UPDATE operations SET snapshot={snapshot},revision=revision+1
                 WHERE token_hash=decode({address},'hex') AND expires_at>now() AND revision={version}"
            ).update().await?
        };
        if written != 1 {
            return Err(laravel::abort(409));
        }
        Ok(())
    }
}

fn grant_address(code: &str) -> Option<&str> {
    let (address, secret) = code.strip_prefix("af1-")?.split_once('-')?;
    (address.len() == 64
        && secret.len() == 32
        && address
            .bytes()
            .chain(secret.bytes())
            .all(|b| b.is_ascii_hexdigit()))
    .then_some(address)
}

// A guest credential deliberately cannot parse as a classic UUID. The public
// locator identifies an isolated strategy row, never the classic capability.
async fn board(request: &Request) -> laravel::Result<Access> {
    let bearer = request.bearer_token().or_abort(401)?;
    let (row, owner) = if let Some(address) = grant_address(bearer) {
        let row = db::query!(
            "SELECT encode(token_hash,'hex') AS address,snapshot,revision,
                    (extract(epoch FROM expires_at)*1000)::bigint AS deadline,
                    encode(sha256(convert_to({bearer},'UTF8')),'hex') AS proof
             FROM operations WHERE token_hash=decode({address},'hex') AND expires_at>now()
             AND jsonb_typeof(snapshot::jsonb -> 'live')='object'"
        )
        .select_one()
        .await?
        .or_abort(401)?;
        (row, None)
    } else {
        let key = identity(request)?;
        let scoped = format!("strategy:{key}");
        let row = db::query!(
            "SELECT encode(b.addr,'hex') AS address, coalesce(s.snapshot,'') AS snapshot,
                    coalesce(s.revision,0) AS revision, (extract(epoch FROM o.expires_at)*1000)::bigint AS deadline
             FROM operations o CROSS JOIN (SELECT sha256(convert_to({scoped},'UTF8')) AS addr) b
             LEFT JOIN operations s ON s.token_hash=b.addr AND s.expires_at>now()
             WHERE o.token_hash=sha256(convert_to({key},'UTF8')) AND o.expires_at>now()"
        ).select_one().await?.or_abort(401)?;
        (row, Some(key))
    };
    let json: String = row.try_get("snapshot")?;
    let mut data: Board = if json.is_empty() {
        let op = load(owner.as_deref().or_abort(401)?).await?;
        Board {
            live: Live::seed(&op, now()),
            events: vec![],
            room: Room::default(),
        }
    } else {
        serde_json::from_str(&json)?
    };
    let member = if owner.is_none() {
        let proof: String = row.try_get("proof")?;
        Some(
            data.room
                .grants
                .iter()
                .find(|g| g.proof == proof)
                .map(|g| g.member.clone())
                .or_abort(401)?,
        )
    } else {
        None
    };
    data.live.tick(now());
    let mut access = Access {
        data,
        member,
        address: row.try_get("address")?,
        version: row.try_get("revision")?,
        expires: row.try_get("deadline")?,
        create_for: if json.is_empty() { owner } else { None },
    };
    // Opt-in only. Persist imported observations independently from command revisions.
    let current = crate::signals::now();
    let radar = &access.data.live.radar;
    if radar.enabled && current.saturating_sub(radar.checked) >= 120 {
        let readings = crate::signals::readings(true).await?;
        access.data.live.refresh(&readings, current);
        access.save().await?;
        access.version += 1;
    }
    Ok(access)
}

async fn session(request: Request) -> laravel::Result<Json<Session>> {
    Ok(Json(board(&request).await?.session()))
}
async fn show(request: Request) -> laravel::Result<Json<Live>> {
    Ok(Json(board(&request).await?.data.live))
}
async fn quote(request: Request) -> laravel::Result<Json<Estimate>> {
    let access = board(&request).await?;
    let mission: Mission = read(&request)?;
    Ok(Json(match access.data.live.quote(&mission) {
        Ok(trip) => Estimate {
            quote: Some(trip),
            problem: None,
        },
        Err(reason) => Estimate {
            quote: None,
            problem: Some(reason),
        },
    }))
}
async fn advise(request: Request) -> laravel::Result<Json<super::advice::Advice>> {
    let access = board(&request).await?;
    let mission: Mission = read(&request)?;
    Ok(Json(access.data.live.advise(&mission)))
}
async fn invite(request: Request) -> laravel::Result<Json<Issued>> {
    let mut access = board(&request).await?;
    access.owner()?;
    let input: Invitation = read(&request)?;
    let room = &mut access.data.room;
    if input.role == Role::Owner
        || !label(&input.name, 36)
        || !label(&input.region, 32)
        || !label(&input.alias, 24)
        || input.alias.eq_ignore_ascii_case("Central")
        || room
            .grants
            .iter()
            .any(|g| g.member.alias.to_lowercase() == input.alias.to_lowercase())
        || (!room.grants.is_empty() && (input.name != room.name || input.region != room.region))
    {
        return Err(laravel::abort(422));
    }
    if room.grants.len() >= 12 {
        return Err(laravel::abort(429));
    }
    let code = format!("af1-{}-{}", access.address, Uuid::new_v4().simple());
    let proof: String =
        db::query!("SELECT encode(sha256(convert_to({code},'UTF8')),'hex') AS digest")
            .select_one()
            .await?
            .or_abort(500)?
            .try_get("digest")?;
    room.name = input.name;
    room.region = input.region;
    room.grants.push(Grant {
        member: Member {
            id: Uuid::new_v4(),
            role: input.role,
            alias: input.alias,
        },
        proof,
    });
    access.save().await?;
    Ok(Json(Issued {
        code,
        room: access.room(),
    }))
}
async fn revoke(request: Request) -> laravel::Result<Json<RoomView>> {
    let mut access = board(&request).await?;
    access.owner()?;
    let input: Revoke = read(&request)?;
    let grants = &mut access.data.room.grants;
    let index = grants
        .iter()
        .position(|g| g.member.id == input.member)
        .or_abort(404)?;
    grants.remove(index);
    access.save().await?;
    Ok(Json(access.room()))
}
async fn change(request: Request) -> laravel::Result<Json<ResultView>> {
    let mut access = board(&request).await?;
    if access.role() == Role::Observer {
        return Err(laravel::abort(403));
    }
    let event: Event = read(&request)?;
    if let Some(prior) = access.data.events.iter().find(|x| x.id == event.id) {
        if *prior != event {
            return Err(laravel::abort(409));
        }
        return Ok(Json(ResultView {
            session: access.session(),
            problem: None,
        }));
    }
    if event.revision != access.data.live.revision {
        return Err(laravel::abort(409));
    }
    if access.data.events.len() >= 500 {
        return Err(laravel::abort(429));
    }
    if let Err(reason) = access.data.live.apply(&event.action) {
        return Ok(Json(ResultView {
            session: access.session(),
            problem: Some(reason),
        }));
    }
    if matches!(event.action, Command::Monitor { enabled: true, .. }) {
        let readings = crate::signals::readings(true).await?;
        access.data.live.refresh(&readings, crate::signals::now());
    }
    if let Command::Receipt { trip, .. } = &event.action {
        access.data.room.receipts.push(Stamp {
            trip: *trip,
            alias: access.alias(),
            confirmed: now(),
        });
    }
    access.data.events.push(event);
    access.save().await?;
    Ok(Json(ResultView {
        session: access.session(),
        problem: None,
    }))
}
