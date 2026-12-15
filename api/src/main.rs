mod availability;
mod logistics;
use availability::Availability;
mod auth;
mod field;
mod gps;
mod operation;
mod road;
mod scenario;
mod signals;
mod strategy;
use scenario::{Capacity, Policy, Scenario};

use laravel::prelude::*;
use laravel::{Application, db};
use operation::{Event, Operation};
use serde::Serialize;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

laravel::db::migrations!(fn migrations = "database/migrations");

fn main() -> ExitCode {
    Application::configure()
        .with_migrations(migrations())
        .with_routing(|routes, _| {
            routes.api(routes_api).health("/up");
        })
        .run()
}

fn routes_api(route: &mut Router) {
    strategy::register(route);
    field::register(route);
    signals::register(route);
    road::register(route);
    auth::register(route);
    gps::register(route);
    route.get("/aidflow/ready", ready);
    route.post("/aidflow/operations", create);
    route.get("/aidflow/operation", show);
    route.post("/aidflow/events", store);
    route.get("/aidflow/templates", templates);
    route.post("/aidflow/preview", preview);
    route.post("/aidflow/simulations", simulate);
}

#[derive(Serialize)]
struct Snapshot {
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<Uuid>,
    plans: Vec<Vec<u32>>,
    equal: Vec<Vec<u32>>,
    capacity: Capacity,
    quotes: Vec<Vec<logistics::Quote>>,
    manifests: Vec<Vec<logistics::Leg>>,
    availability: Vec<Availability>,
    #[serde(flatten)]
    operation: Operation,
}

fn view(operation: Operation, token: Option<Uuid>) -> Json<Snapshot> {
    let count = operation.resources.len();
    let plans = (0..count)
        .map(|i| operation.plan(i, operation.config.policy))
        .collect::<Vec<_>>();
    let availability = (0..count)
        .map(|i| operation.availability(i))
        .collect::<Vec<_>>();
    let mut quotes = vec![vec![]; count];
    let mut manifests = vec![vec![]; count];
    if let Some(net) = &operation.config.network {
        for i in 0..count {
            if operation.config.supplies[i].role.goods() {
                quotes[i] = net.quotes(&operation.config, i);
                manifests[i] =
                    net.manifest(&operation.config, i, &plans[i], &availability[i].picks);
            }
        }
    }
    Json(Snapshot {
        quotes,
        manifests,
        plans,
        equal: (0..operation.resources.len())
            .map(|i| operation.plan(i, Policy::Equal))
            .collect(),
        capacity: operation.config.capacity(),
        availability,
        operation,
        token,
    })
}

async fn ready() -> laravel::Result<Json<bool>> {
    db::query!("SELECT revision FROM operations LIMIT 1")
        .select_one()
        .await?;
    Ok(Json(true))
}

#[laravel::input]
#[validate(anyone)]
struct Start {
    scenario: u8,
}

async fn create(Valid(input): Valid<Start>) -> laravel::Result<Json<Snapshot>> {
    let op = Operation::start(input.scenario).map_err(laravel::abort)?;
    save(op).await
}

async fn templates() -> laravel::Result<Json<Vec<Scenario>>> {
    Ok(Json(
        (0..3)
            .map(Scenario::preset)
            .chain([Ok(Scenario::shelter()), Scenario::preset(4)])
            .collect::<Result<Vec<_>, _>>()
            .map_err(laravel::abort)?,
    ))
}

fn read_scenario(request: &Request) -> laravel::Result<Operation> {
    let bytes = request.content().or_abort(400)?;
    if bytes.len() > 32768 {
        return Err(laravel::abort(413));
    }
    let config: Scenario =
        serde_json::from_slice(bytes.as_ref()).map_err(|_| laravel::abort(422))?;
    Operation::configured(3, config).map_err(laravel::abort)
}
async fn preview(request: Request) -> laravel::Result<Json<Snapshot>> {
    Ok(view(read_scenario(&request)?, None))
}
async fn simulate(request: Request) -> laravel::Result<Json<Snapshot>> {
    save(read_scenario(&request)?).await
}
async fn save(op: Operation) -> laravel::Result<Json<Snapshot>> {
    let token = Uuid::new_v4();
    let key = token.to_string();
    let data = serde_json::to_string(&op)?;
    db::query!("DELETE FROM operations WHERE expires_at <= now()")
        .delete()
        .await?;
    let inserted=db::query!("INSERT INTO operations(token_hash,snapshot)
        SELECT sha256(convert_to({key},'UTF8')),{data} WHERE (SELECT COUNT(*) FROM operations)<5000")
        .update().await?;
    if inserted == 0 {
        return Err(laravel::abort(429));
    }
    Ok(view(op, Some(token)))
}

fn identity(request: &Request) -> laravel::Result<String> {
    request
        .bearer_token()
        .and_then(|t| Uuid::parse_str(t).ok())
        .map(|s| s.to_string())
        .or_abort(401)
}

async fn load(key: &str) -> laravel::Result<Operation> {
    let row=db::query!("SELECT snapshot FROM operations WHERE token_hash=sha256(convert_to({key},'UTF8')) AND expires_at>now()")
        .select_one().await?.or_abort(401)?;
    let data: String = row.try_get("snapshot")?;
    let mut op: Operation = serde_json::from_str(&data)?;
    if op.scenario < 3 {
        let date = op.config.date;
        op.config = Scenario::preset(op.scenario).map_err(laravel::abort)?;
        op.config.date = date;
    }
    Ok(op)
}

async fn show(request: Request) -> laravel::Result<Json<Snapshot>> {
    Ok(view(load(&identity(&request)?).await?, None))
}

async fn store(request: Request) -> laravel::Result<Json<Snapshot>> {
    let key = identity(&request)?;
    let event: Event = serde_json::from_slice(request.content().or_abort(400)?.as_ref())
        .map_err(|_| laravel::abort(422))?;
    let mut op = load(&key).await?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if op.apply(event, now).map_err(laravel::abort)? {
        let data = serde_json::to_string(&op)?;
        let expected = event.revision as i32;
        let count=db::query!("UPDATE operations SET snapshot={data},revision=revision+1
            WHERE token_hash=sha256(convert_to({key},'UTF8')) AND revision={expected} AND expires_at>now()")
            .update().await?;
        if count != 1 {
            op = load(&key).await?;
            if !op.history.iter().any(|r| r.event == event) {
                return Err(laravel::abort(409));
            }
        }
    }
    Ok(view(op, None))
}
