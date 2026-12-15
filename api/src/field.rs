//! Durable field operations. A separate namespace from expiring simulation capabilities.
//! Explicit events, single-writer compare-and-swap and an append-only action log.
use crate::{
    auth::{self, User},
    availability::Day,
    logistics::known,
    scenario::label,
};
use laravel::{db, prelude::*};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod community;
mod donations;
mod handling;
mod provenance;
mod sensors;
pub(crate) async fn cleanup() -> laravel::Result<()> {
    community::cleanup().await?;
    sensors::cleanup().await
}
use donations::{Donation, Offer, Policy, Reason, Receipt, Review};

pub fn register(r: &mut Router) {
    community::register(r);
    sensors::register(r);
    r.get("/aidflow/field/list", list);
    r.post("/aidflow/field/create", create);
    r.post("/aidflow/field/show", show);
    r.post("/aidflow/field/change", change);
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Node {
    id: Uuid,
    name: String,
    place: u32,
    hub: bool,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Vehicle {
    id: Uuid,
    name: String,
    kind: String,
    capacity: u32,
    cold: bool,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
struct Item {
    id: Uuid,
    name: String,
    unit: String,
    grams: u32,
    cold: bool,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
struct Lot {
    hub: Uuid,
    item: Uuid,
    code: String,
    expires: Option<Day>,
    qty: u32,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
struct Need {
    site: Uuid,
    item: Uuid,
    qty: u32,
    served: u32,
    #[serde(default)]
    urgent: bool,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
struct Delivery {
    #[serde(default)]
    control: Option<handling::Control>,
    id: Uuid,
    from: Uuid,
    to: Uuid,
    operator: Uuid,
    vehicle: Uuid,
    item: Uuid,
    qty: u32,
    manifest: Vec<Lot>,
    status: String,
    received: u32,
    loss: u32,
    note: String,
}
#[derive(Default, Deserialize, Serialize, Clone, Debug)]
struct Board {
    #[serde(default)]
    facilities: Vec<handling::Facility>,
    #[serde(default)]
    specs: Vec<handling::Spec>,
    title: String,
    members: Vec<String>,
    nodes: Vec<Node>,
    vehicles: Vec<Vehicle>,
    items: Vec<Item>,
    lots: Vec<Lot>,
    needs: Vec<Need>,
    deliveries: Vec<Delivery>,
    #[serde(default)]
    policy: Policy,
    #[serde(default)]
    donations: Vec<Donation>,
    #[serde(default, skip_serializing_if = "provenance::Ledger::is_empty")]
    provenance: provenance::Ledger,
    #[serde(default)]
    calls: Vec<community::Call>,
    #[serde(default)]
    rides: Vec<community::Reservation>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    op: Uuid,
    title: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    op: Uuid,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    op: Uuid,
    nonce: Uuid,
    revision: i32,
    action: Action,
}
#[derive(Deserialize, Serialize, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Publish {
        hub: Uuid,
        site: Uuid,
        item: Option<Uuid>,
        skill: Option<community::Skill>,
        seats: u16,
        until: Day,
    },
    Unpublish {
        id: Uuid,
    },
    Community {
        decision: community::Decision,
    },
    Member {
        id: Uuid,
        add: bool,
    },
    Point {
        node: Node,
    },
    Vehicle {
        vehicle: Vehicle,
    },
    Product {
        name: String,
        unit: String,
        grams: u32,
        cold: bool,
    },
    Facility {
        facility: handling::Facility,
    },
    Spec {
        spec: handling::Spec,
    },
    Sample {
        id: Uuid,
        sample: handling::Sample,
    },
    Disposition {
        id: Uuid,
        release: bool,
        reference: String,
    },
    Stock {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        inspection: Option<handling::Inspection>,
        hub: Uuid,
        item: Uuid,
        code: String,
        expires: Option<Day>,
        qty: u32,
    },
    Policy {
        policy: Policy,
    },
    Offer {
        offer: Offer,
    },
    Approve {
        review: Review,
    },
    Intake {
        receipt: Receipt,
    },
    Reject {
        id: Uuid,
        reason: Reason,
    },
    Need {
        site: Uuid,
        item: Uuid,
        qty: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        urgent: Option<bool>,
    },
    Dispatch {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plan: Option<handling::Plan>,
        from: Uuid,
        to: Uuid,
        operator: Uuid,
        vehicle: Uuid,
        item: Uuid,
        qty: u32,
    },
    Move {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sample: Option<handling::Sample>,
        id: Uuid,
        status: String,
    },
    Receive {
        id: Uuid,
        received: u32,
        note: String,
    },
    Archive,
}
fn manager(r: &str) -> bool {
    matches!(r, "admin" | "manager")
}
fn can(role: &str, a: &Action) -> bool {
    if manager(role) {
        return true;
    }
    match a {
        Action::Facility { .. }
        | Action::Spec { .. }
        | Action::Disposition { .. }
        | Action::Publish { .. }
        | Action::Unpublish { .. }
        | Action::Community { .. }
        | Action::Policy { .. }
        | Action::Approve { .. }
        | Action::Member { .. }
        | Action::Archive
        | Action::Point { .. } => false,
        Action::Vehicle { .. } | Action::Dispatch { .. } => role == "dispatcher",
        Action::Offer { .. }
        | Action::Reject { .. }
        | Action::Intake { .. }
        | Action::Product { .. }
        | Action::Stock { .. }
        | Action::Receive { .. } => role == "warehouse",
        Action::Need { .. } => matches!(role, "warehouse" | "dispatcher" | "responder"),
        Action::Sample { .. } | Action::Move { .. } => {
            matches!(role, "dispatcher" | "driver" | "volunteer" | "responder")
        }
    }
}
fn fail(ok: bool, code: u16) -> laravel::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(laravel::abort(code))
    }
}
pub(crate) fn read<T: serde::de::DeserializeOwned>(r: &Request) -> laravel::Result<T> {
    let bytes = r.content().or_abort(400)?;
    fail(bytes.len() <= 4096, 413)?;
    serde_json::from_slice(bytes.as_ref()).map_err(|_| laravel::abort(422))
}
fn check(b: bool) -> laravel::Result<()> {
    fail(b, 422)
}
fn count(q: u32) -> bool {
    (1..=1_000_000).contains(&q)
}
fn field_role(role: &str) -> bool {
    matches!(role, "driver" | "volunteer" | "responder")
}
impl Board {
    fn node(&self, id: Uuid) -> laravel::Result<&Node> {
        self.nodes.iter().find(|n| n.id == id).or_abort(422)
    }
    fn item(&self, id: Uuid) -> laravel::Result<&Item> {
        self.items.iter().find(|n| n.id == id).or_abort(422)
    }
    fn credit(&mut self, l: Lot) -> laravel::Result<()> {
        if let Some(x) = self.lots.iter_mut().find(|x| {
            x.hub == l.hub && x.item == l.item && x.code == l.code && x.expires == l.expires
        }) {
            x.qty = x.qty.checked_add(l.qty).or_abort(422)?;
        } else {
            check(self.lots.len() < 5000)?;
            self.lots.push(l)
        }
        Ok(())
    }
    fn reserved(&self, to: Uuid, item: Uuid) -> u64 {
        self.deliveries
            .iter()
            .filter(|d| d.to == to && d.item == item && d.active())
            .map(|d| u64::from(d.qty))
            .sum()
    }
    fn apply(&mut self, a: &Action, id: Uuid, user: &User) -> laravel::Result<()> {
        fail(can(&user.role, a), 403)?;
        let today = Day::today();
        match a {
            Action::Publish { .. } | Action::Unpublish { .. } => self.publish(a, id)?,
            // These decisions also touch the private inbox in the same transaction.
            Action::Community { .. } => return Err(laravel::abort(422)),
            Action::Member { id, add } => {
                let who = id.to_string();
                if *add {
                    check(!self.members.contains(&who) && self.members.len() < 300)?;
                    self.members.push(who)
                } else {
                    check(
                        user.id != who
                            && !self.rides.iter().any(|r| r.driver == Some(*id))
                            && self.members.contains(&who)
                            && !self
                                .deliveries
                                .iter()
                                .any(|d| d.operator == *id && d.active()),
                    )?;
                    self.members.retain(|u| u != &who)
                }
            }
            Action::Point { node } => {
                check(
                    self.nodes.len() < 200
                        && known(node.place)
                        && label(&node.name, 60)
                        && !self
                            .nodes
                            .iter()
                            .any(|n| n.id == node.id || n.name.eq_ignore_ascii_case(&node.name)),
                )?;
                self.nodes.push(node.clone())
            }
            Action::Vehicle { vehicle: v } => {
                check(
                    self.vehicles.len() < 500
                        && label(&v.name, 42)
                        && count(v.capacity)
                        && matches!(
                            v.kind.as_str(),
                            "truck"
                                | "car"
                                | "bike"
                                | "boat"
                                | "plane"
                                | "small_plane"
                                | "helicopter"
                                | "ambulance"
                        )
                        && !self
                            .vehicles
                            .iter()
                            .any(|x| x.id == v.id || x.name.eq_ignore_ascii_case(&v.name)),
                )?;
                self.vehicles.push(v.clone())
            }
            Action::Product {
                name,
                unit,
                grams,
                cold,
            } => {
                check(
                    self.items.len() < 500
                        && label(name, 46)
                        && label(unit, 16)
                        && count(*grams)
                        && !self.items.iter().any(|x| x.name.eq_ignore_ascii_case(name)),
                )?;
                self.items.push(Item {
                    id,
                    name: name.clone(),
                    unit: unit.clone(),
                    grams: *grams,
                    cold: *cold,
                })
            }
            Action::Policy { policy } => self.configure_donations(policy)?,
            Action::Offer { offer } => self.offer(offer, id, user)?,
            Action::Approve { review } => self.approve(review, user)?,
            Action::Reject { id, reason } => self.reject(*id, *reason, user)?,
            Action::Intake { receipt } => self.intake(receipt, user)?,
            Action::Facility { facility } => self.configure_facility(facility)?,
            Action::Spec { spec } => self.configure_spec(spec)?,
            Action::Sample { id, sample } => self.sample(*id, sample, user)?,
            Action::Disposition {
                id,
                release,
                reference,
            } => self.disposition(*id, *release, reference, user)?,
            Action::Stock {
                inspection,
                hub,
                item,
                code,
                expires,
                qty,
            } => {
                self.item(*item)?;
                check(!self.policy.tracked)?;
                check(
                    self.node(*hub)?.hub
                        && label(code, 36)
                        && count(*qty)
                        && expires.is_none_or(|d| d >= today)
                        && self.valid_lot(*item, code, *expires),
                )?;
                let lot = Lot {
                    hub: *hub,
                    item: *item,
                    code: code.clone(),
                    expires: *expires,
                    qty: *qty,
                };
                self.storage(&lot, inspection.as_ref())?;
                self.credit(lot)?
            }
            Action::Need {
                site,
                item,
                qty,
                urgent,
            } => {
                self.item(*item)?;
                check(!self.node(*site)?.hub && *qty <= 1_000_000)?;
                let reserved = self.reserved(*site, *item);
                if let Some(n) = self
                    .needs
                    .iter_mut()
                    .find(|n| n.site == *site && n.item == *item)
                {
                    check(u64::from(*qty) >= u64::from(n.served) + reserved)?;
                    n.qty = *qty;
                    n.urgent = *qty > n.served && urgent.unwrap_or(n.urgent);
                } else {
                    check(*qty > 0)?;
                    self.needs.push(Need {
                        site: *site,
                        item: *item,
                        qty: *qty,
                        served: 0,
                        urgent: urgent.unwrap_or(false),
                    })
                }
            }
            Action::Dispatch {
                plan: _,
                from,
                to,
                operator,
                vehicle,
                item,
                qty,
            } => {
                let product = self.item(*item)?;
                let v = self
                    .vehicles
                    .iter()
                    .find(|x| x.id == *vehicle)
                    .or_abort(422)?;
                check(
                    from != to
                        && !self
                            .rides
                            .iter()
                            .any(|r| r.driver == Some(*operator) || r.vehicle == Some(*vehicle))
                        && self.node(*from)?.hub
                        && count(*qty)
                        && self.members.contains(&operator.to_string())
                        && u64::from(*qty) * u64::from(product.grams)
                            <= u64::from(v.capacity) * 1000,
                )?;
                check(
                    !self
                        .deliveries
                        .iter()
                        .any(|d| d.active() && (d.vehicle == *vehicle || d.operator == *operator)),
                )?;
                if !self.node(*to)?.hub {
                    let n = self
                        .needs
                        .iter()
                        .find(|n| n.site == *to && n.item == *item)
                        .or_abort(422)?;
                    check(
                        self.reserved(*to, *item) + u64::from(*qty) <= u64::from(n.qty - n.served),
                    )?
                }
                let control = self.shipment_plan(a, v)?;
                let mut manifest = vec![];
                let mut remaining = *qty;
                self.lots.sort_by_key(|l| (l.expires.is_none(), l.expires));
                for l in self.lots.iter_mut().filter(|l| {
                    l.hub == *from
                        && l.item == *item
                        && l.expires.is_none_or(|d| d >= today)
                        && control.as_ref().is_none_or(|c| c.eligible(l))
                }) {
                    if remaining == 0 {
                        break;
                    }
                    let take = remaining.min(l.qty);
                    manifest.push(Lot {
                        qty: take,
                        ..l.clone()
                    });
                    l.qty -= take;
                    remaining -= take
                }
                check(remaining == 0 && self.deliveries.len() < 5000)?;
                self.lots.retain(|l| l.qty > 0);
                self.deliveries.push(Delivery {
                    control,
                    id,
                    from: *from,
                    to: *to,
                    operator: *operator,
                    vehicle: *vehicle,
                    item: *item,
                    qty: *qty,
                    manifest,
                    status: "reserved".into(),
                    received: 0,
                    loss: 0,
                    note: String::new(),
                });
            }
            Action::Move { id, status, sample } => {
                if status == "en_route" {
                    self.departure(*id)?;
                }
                let j = self
                    .deliveries
                    .iter_mut()
                    .find(|d| d.id == *id)
                    .or_abort(422)?;
                if field_role(&user.role) {
                    fail(
                        j.operator.to_string() == user.id && status != "cancelled",
                        403,
                    )?
                }
                check(matches!(
                    (j.status.as_str(), status.as_str()),
                    ("reserved", "en_route" | "cancelled") | ("en_route", "arrived")
                ))?;
                if status == "en_route" {
                    check(
                        j.manifest
                            .iter()
                            .all(|l| l.expires.is_none_or(|d| d >= today)),
                    )?
                }
                if let Some(log) = &mut j.control {
                    log.transition(status, sample.as_ref(), user)?;
                    log.arrival_checks(&self.facilities, j.to, &j.manifest)?;
                } else {
                    check(sample.is_none())?;
                }
                j.status = status.clone();
                if status == "cancelled" {
                    for l in j.manifest.clone() {
                        self.credit(l)?
                    }
                }
            }
            Action::Receive { id, received, note } => {
                let j = self
                    .deliveries
                    .iter_mut()
                    .find(|d| d.id == *id)
                    .or_abort(422)?;
                check(
                    j.status == "arrived"
                        && *received <= j.qty
                        && (*received == j.qty || !note.is_empty())
                        && (note.is_empty() || label(note, 120)),
                )?;
                if let Some(log) = &j.control {
                    log.allow_receipt(*received)?;
                } else {
                    check(*received == 0 || !self.items.iter().any(|p| p.id == j.item && p.cold))?;
                }
                j.status = "received".into();
                j.received = *received;
                j.loss = j.qty - *received;
                j.note = note.clone();
                let d = j.clone();
                let hub = self.node(d.to)?.hub;
                let mut total = *received;
                for lot in &d.manifest {
                    if lot.expires.is_some_and(|e| e < today) {
                        continue;
                    }
                    let qty = total.min(lot.qty);
                    if qty > 0 && hub {
                        self.credit(Lot {
                            hub: d.to,
                            qty,
                            ..lot.clone()
                        })?
                    }
                    total -= qty;
                }
                check(total == 0)?;
                if !hub {
                    let need = self
                        .needs
                        .iter_mut()
                        .find(|n| n.site == d.to && n.item == d.item)
                        .or_abort(422)?;
                    need.served += *received;
                    if need.served == need.qty {
                        need.urgent = false;
                    }
                }
            }
            Action::Archive => check(
                self.rides.is_empty()
                    && !self.deliveries.iter().any(Delivery::active)
                    && !self.donations.iter().any(Donation::pending),
            )?,
        }
        self.trace_event(a, id, today)
    }
}
impl Delivery {
    fn active(&self) -> bool {
        !matches!(self.status.as_str(), "cancelled" | "received")
    }
}

pub(crate) async fn access(op: &str, user: &User) -> laravel::Result<()> {
    let admin = user.role == "admin";
    let uid = &user.id;
    db::query!("SELECT 1 FROM aidflow_ops WHERE id::text={op} AND enabled AND ({admin} OR jsonb_exists(snapshot->'members',{uid}))").select_one().await?.or_abort(403)?;
    Ok(())
}
pub(crate) async fn member(op: &str, id: &str) -> laravel::Result<bool> {
    Ok(db::query!("SELECT 1 FROM aidflow_ops WHERE id::text={op} AND enabled AND jsonb_exists(snapshot->'members',{id})").select_one().await?.is_some())
}
pub(crate) async fn vehicle(op: &str, id: &str) -> laravel::Result<bool> {
    Ok(db::query!("SELECT 1 FROM aidflow_ops o, jsonb_array_elements(o.snapshot->'vehicles') v WHERE o.id::text={op} AND enabled AND v->>'id'={id}").select_one().await?.is_some())
}
async fn list(r: Request) -> laravel::Result<Json<serde_json::Value>> {
    let u = auth::require(&r).await?;
    let admin = u.role == "admin";
    let uid = u.id;
    let row=db::query!("SELECT COALESCE(jsonb_agg(jsonb_build_object('id',id,'title',snapshot->>'title','enabled',enabled,'revision',revision) ORDER BY enabled DESC,updated DESC),'[]')::text AS result FROM aidflow_ops WHERE {admin} OR jsonb_exists(snapshot->'members',{uid})").select_one().await?.or_abort(500)?;
    let raw: String = row.try_get("result")?;
    Ok(Json(serde_json::from_str(&raw)?))
}
#[derive(Serialize)]
struct Detail {
    id: String,
    enabled: bool,
    revision: i32,
    board: Board,
    crew: serde_json::Value,
    directory: serde_json::Value,
    history: serde_json::Value,
}
async fn load(op: &str, u: &User) -> laravel::Result<(Board, bool, i32)> {
    let admin = u.role == "admin";
    let uid = &u.id;
    let row=db::query!("SELECT snapshot::text AS raw,enabled,revision FROM aidflow_ops WHERE id::text={op} AND ({admin} OR jsonb_exists(snapshot->'members',{uid}))").select_one().await?.or_abort(404)?;
    let raw: String = row.try_get("raw")?;
    Ok((
        serde_json::from_str(&raw)?,
        row.try_get("enabled")?,
        row.try_get("revision")?,
    ))
}
async fn detail(op: String, u: &User) -> laravel::Result<Json<Detail>> {
    let (mut board, enabled, revision) = load(&op, u).await?;
    board.provenance = Default::default();
    let mine = matches!(u.role.as_str(), "driver" | "volunteer");
    if mine {
        board.rides.clear();
        board.calls.clear();
        board.members.retain(|id| *id == u.id);
        board.deliveries.retain(|d| d.operator.to_string() == u.id);
        board.facilities.retain(|f| {
            board
                .deliveries
                .iter()
                .any(|d| d.from == f.point || d.to == f.point)
        });
        board.lots.clear();
        board.needs.clear();
        board.donations.clear();
    }
    let people = serde_json::to_string(&board.members)?;
    let all = manager(&u.role);
    let row=db::query!("WITH people AS (SELECT id,username,role,active,approved,(approved AND NOT force_change) AS ready,jsonb_exists(CAST({people} AS text)::jsonb,id::text) AS assigned FROM aidflow_users)
 SELECT COALESCE(jsonb_agg(jsonb_build_object('id',id,'username',username,'role',role,'active',active,'approved',approved,'ready',ready) ORDER BY username) FILTER(WHERE assigned),'[]')::text AS crew,
 COALESCE(jsonb_agg(jsonb_build_object('id',id,'username',username,'role',role) ORDER BY username) FILTER(WHERE NOT assigned AND active AND approved AND {all} AND role!='admin'),'[]')::text AS directory FROM people").select_one().await?.or_abort(500)?;
    let crew: String = row.try_get("crew")?;
    let directory: String = row.try_get("directory")?;
    let history = if mine {
        "[]".to_owned()
    } else {
        db::query!("SELECT COALESCE(jsonb_agg(t ORDER BY revision DESC),'[]')::text AS history FROM (SELECT a.revision,a.at,u.username,a.action FROM aidflow_actions a JOIN aidflow_users u ON u.id=a.actor WHERE op::text={op} ORDER BY revision DESC LIMIT 100)t").select_one().await?.or_abort(500)?.try_get("history")?
    };
    Ok(Json(Detail {
        id: op,
        enabled,
        revision,
        board,
        crew: serde_json::from_str(&crew)?,
        directory: serde_json::from_str(&directory)?,
        history: serde_json::from_str(&history)?,
    }))
}
async fn show(r: Request) -> laravel::Result<Json<Detail>> {
    let user = auth::require(&r).await?;
    let arg: Read = read(&r)?;
    detail(arg.op.to_string(), &user).await
}
async fn create(r: Request) -> laravel::Result<Json<Detail>> {
    let u = auth::require(&r).await?;
    fail(manager(&u.role), 403)?;
    let arg: Create = read(&r)?;
    check(label(&arg.title, 64) && !arg.op.is_nil())?;
    let uid = &u.id;
    let op = arg.op.to_string();
    let board = Board {
        title: arg.title,
        members: vec![uid.clone()],
        ..Board::default()
    };
    let raw = serde_json::to_string(&board)?;
    let n=db::query!("WITH ins AS (INSERT INTO aidflow_ops(id,snapshot) VALUES(CAST({op} AS text)::uuid,CAST({raw} AS text)::jsonb) ON CONFLICT DO NOTHING RETURNING id) INSERT INTO aidflow_actions(op,actor,nonce,revision,action) SELECT id,CAST({uid} AS text)::uuid,id,1,jsonb_build_object('type','create') FROM ins").update().await?;
    fail(n == 1, 409)?;
    detail(op, &u).await
}
// The same operator can be assigned to several operations. Lock the person
// before checking other boards so concurrent reservations cannot overlap.
async fn reserve_operator(
    tx: &mut db::Transaction<'_>,
    op: &str,
    operator: Uuid,
) -> laravel::Result<()> {
    let who = operator.to_string();
    db::query!(tx,"SELECT id FROM aidflow_users WHERE id::text={who} AND active AND approved AND NOT force_change AND role IN ('driver','volunteer','responder') FOR UPDATE").select_one().await?.or_abort(422)?;
    let busy=db::query!(tx,"SELECT 1 FROM aidflow_ops o WHERE enabled AND id::text<>{op} AND (
        EXISTS (SELECT 1 FROM jsonb_array_elements(o.snapshot->'rides') r WHERE r->>'driver'={who}) OR
        EXISTS (SELECT 1 FROM jsonb_array_elements(o.snapshot->'deliveries') d WHERE d->>'operator'={who} AND d->>'status' NOT IN ('received','cancelled'))) LIMIT 1").select_one().await?.is_some();
    check(!busy)
}
async fn change(r: Request) -> laravel::Result<Json<Detail>> {
    let u = auth::require(&r).await?;
    let e: Event = read(&r)?;
    let op = e.op.to_string();
    let nonce = e.nonce.to_string();
    let uid = &u.id;
    let (mut b, enabled, rev) = load(&op, &u).await?;
    let action = serde_json::to_string(&e.action)?;
    if let Some(row)=db::query!("SELECT (actor::text={uid} AND action=CAST({action} AS text)::jsonb) AS same FROM aidflow_actions WHERE op::text={op} AND nonce::text={nonce}").select_one().await?{
 fail(row.try_get("same")?,409)?;
 return detail(op,&u).await
 }
    fail(enabled && e.revision == rev, 409)?;
    fail(can(&u.role, &e.action), 403)?;
    if let Action::Member { id, add: true } = &e.action {
        let key = id.to_string();
        db::query!("SELECT 1 FROM aidflow_users WHERE active AND approved AND id::text={key} AND role!='admin'")
            .select_one()
            .await?
            .or_abort(422)?;
    }
    let mut tx = db::begin().await?;
    db::query!(
        tx,
        "SELECT 1 FROM aidflow_ops WHERE id::text={op} AND revision={rev} AND enabled FOR UPDATE"
    )
    .select_one()
    .await?
    .or_abort(409)?;
    if let Action::Community { decision } = &e.action {
        b.decide(&mut tx, &op, decision, e.nonce, &u).await?;
    } else {
        if let Action::Dispatch { operator, .. } = &e.action {
            check(b.members.contains(&operator.to_string()))?;
            reserve_operator(&mut tx, &op, *operator).await?;
        }
        if let Action::Publish { .. } = &e.action {
            db::query!(tx, "SELECT pg_advisory_xact_lock(77012487)")
                .select_one()
                .await?;
            let selector = serde_json::json!([{"id":nonce}]).to_string();
            fail(db::query!(tx,"SELECT 1 FROM aidflow_ops WHERE enabled AND (snapshot->'calls') @> CAST({selector} AS text)::jsonb LIMIT 1").select_one().await?.is_none(),409)?;
        }
        if matches!(e.action, Action::Archive) {
            community::ensure_resolved(&mut tx, &op).await?;
        }
        b.apply(&e.action, e.nonce, &u)?;
        sensors::enforce(&mut tx, &op, &mut b, &e.action, &u.id).await?;
    }
    let active = !matches!(e.action, Action::Archive);
    let data = serde_json::to_string(&b)?;
    let wrote=db::query!(tx,"WITH changed AS (
 UPDATE aidflow_ops SET snapshot=CAST({data} AS text)::jsonb,revision=revision+1,updated=now(),enabled={active}
 WHERE id::text={op} AND revision={rev} AND enabled RETURNING id,revision)
 INSERT INTO aidflow_actions(op,actor,nonce,revision,action)
 SELECT id,CAST({uid} AS text)::uuid,CAST({nonce} AS text)::uuid,revision,CAST({action} AS text)::jsonb FROM changed").update().await?;
    fail(wrote == 1, 409)?;
    tx.commit().await?;
    if !active || matches!(e.action, Action::Member { add: false, .. }) {
        crate::gps::cleanup().await?;
    }
    detail(op, &u).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn field_permissions_distinguish_stock_and_disbursement() {
        let a = Action::Stock {
            inspection: None,
            hub: Uuid::nil(),
            item: Uuid::nil(),
            qty: 4,
            code: "W1".into(),
            expires: None,
        };
        for role in [
            "driver",
            "observer",
            "responder",
            "auditor",
            "volunteer",
            "dispatcher",
        ] {
            assert!(!can(role, &a))
        }
        for role in ["manager", "admin", "warehouse"] {
            assert!(can(role, &a))
        }
        assert!(!can("dispatcher", &Action::Archive));
        assert!(can(
            "responder",
            &Action::Need {
                site: Uuid::nil(),
                item: Uuid::nil(),
                qty: 40,
                urgent: None,
            }
        ));
    }
}
