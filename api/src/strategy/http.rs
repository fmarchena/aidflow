use super::{Command, Live, Mission, Trip};
use crate::{identity, load};
use laravel::{db, prelude::*};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub fn register(router: &mut Router) {
    router.get("/aidflow/strategy", show);
    router.post("/aidflow/strategy/quote", quote);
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
}
#[derive(Serialize)]
struct Estimate {
    quote: Option<Trip>,
    problem: Option<&'static str>,
}
#[derive(Serialize)]
struct ResultView {
    live: Live,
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
// Separate key space and revision from the turn-based exercise. Both expire together.
async fn board(key: &str) -> laravel::Result<Board> {
    let scoped = format!("strategy:{key}");
    let row=db::query!("SELECT snapshot FROM operations WHERE token_hash=sha256(convert_to({scoped},'UTF8')) AND expires_at>now()").select_one().await?;
    if let Some(row) = row {
        let json: String = row.try_get("snapshot")?;
        let mut state: Board = serde_json::from_str(&json)?;
        state.live.tick(now());
        return Ok(state);
    }
    let op = load(key).await?;
    Ok(Board {
        live: Live::seed(&op, now()),
        events: vec![],
    })
}
async fn show(request: Request) -> laravel::Result<Json<Live>> {
    Ok(Json(board(&identity(&request)?).await?.live))
}
async fn quote(request: Request) -> laravel::Result<Json<Estimate>> {
    let key = identity(&request)?;
    let mission: Mission = read(&request)?;
    let live = board(&key).await?.live;
    Ok(Json(match live.quote(&mission) {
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
async fn change(request: Request) -> laravel::Result<Json<ResultView>> {
    let key = identity(&request)?;
    let event: Event = read(&request)?;
    let mut state = board(&key).await?;
    if let Some(prior) = state.events.iter().find(|x| x.id == event.id) {
        if *prior != event {
            return Err(laravel::abort(409));
        }
        return Ok(Json(ResultView {
            live: state.live,
            problem: None,
        }));
    }
    if event.revision != state.live.revision {
        return Err(laravel::abort(409));
    }
    if state.events.len() >= 500 {
        return Err(laravel::abort(429));
    }
    if let Err(reason) = state.live.apply(&event.action) {
        return Ok(Json(ResultView {
            live: state.live,
            problem: Some(reason),
        }));
    }
    let prior = event.revision as i32;
    state.events.push(event);
    let data = serde_json::to_string(&state)?;
    let scoped = format!("strategy:{key}");
    let written = if prior == 0 {
        db::query!(
            "INSERT INTO operations(token_hash,snapshot,revision,expires_at)
 SELECT sha256(convert_to({scoped},'UTF8')),{data},1,expires_at FROM operations
 WHERE token_hash=sha256(convert_to({key},'UTF8')) AND expires_at>now()
 ON CONFLICT DO NOTHING"
        )
        .update()
        .await?
    } else {
        db::query!(
            "UPDATE operations SET snapshot={data},revision=revision+1
 WHERE token_hash=sha256(convert_to({scoped},'UTF8')) AND expires_at>now() AND revision={prior}"
        )
        .update()
        .await?
    };
    if written != 1 {
        return Err(laravel::abort(409));
    }
    Ok(Json(ResultView {
        live: state.live,
        problem: None,
    }))
}
