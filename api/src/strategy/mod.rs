//! Independent real-time exercise, seeded from a session's initial catalog.
mod advice;
mod bay;
mod care;
mod events;
mod http;
mod motion;
mod radar;
mod relief;
mod thermal;
use crate::{
    availability::Day,
    logistics::{distance, known},
    operation::Operation,
    scenario::label,
};
use events::{Bulletin, Hazard, KindOfEvent};
pub use http::register;
use motion::{Duty, Link, Machine, Motion, Service};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::OnceLock};

type Check<T> = Result<T, &'static str>;
fn ensure(ok: bool, reason: &'static str) -> Check<()> {
    if ok { Ok(()) } else { Err(reason) }
}
const DAY: u64 = 86400;
const MAX: u32 = 100000;
const PAN: u32 = 1159150667;
const SANTIAGO: u32 = 1159136879;
const DAVID: u32 = 1159149505;
const COLON: u32 = 1159146487;
const CHITRE: u32 = 1159128433;
const PALMA: u32 = 1159136885;
fn road_km(a: u32, b: u32) -> Option<u32> {
    static ROADS: OnceLock<HashMap<String, u32>> = OnceLock::new();
    ROADS
        .get_or_init(|| {
            serde_json::from_str(include_str!("../distances.json")).expect("road lengths")
        })
        .get(&format!("{a}-{b}"))
        .copied()
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Truck,
    Car,
    Ambulance,
    Plane,
    SmallPlane,
    Boat,
    Helicopter,
}
impl Kind {
    fn skill(self) -> Skill {
        match self {
            Self::Plane | Self::SmallPlane | Self::Helicopter => Skill::Pilot,
            Self::Boat => Skill::Captain,
            _ => Skill::Driver,
        }
    }
    fn road(self) -> bool {
        self.skill() == Skill::Driver
    }
    fn route(self, from: u32, to: u32) -> (u32, bool) {
        if self.road()
            && let Some(n) = road_km(from, to)
        {
            return (n, true);
        }
        let factor = match self.skill() {
            Skill::Driver => 1.30,
            Skill::Captain => 1.15,
            _ => 1.0,
        };
        (((distance(from, to) * factor).ceil() as u32).max(1), false)
    }
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
enum Skill {
    Driver,
    Pilot,
    Captain,
    Responder,
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
enum Node {
    Hub,
    Site,
}

#[derive(Serialize, Deserialize, Clone)]
struct Item {
    name: String,
    unit: String,
    grams: u32,
    cold: bool,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Lot {
    item: usize,
    qty: u32,
    expires: Option<Day>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Base {
    #[serde(default)]
    window: Option<thermal::Window>,
    #[serde(default)]
    bay: bay::Bay,
    name: String,
    place: u32,
    kind: Node,
    kg: u32,
    strip: bool,
    dock: bool,
    blocked: bool,
    lots: Vec<Lot>,
    need: Vec<u32>,
    served: Vec<u32>,
    aid: u32,
    treated: u32,
}
impl Base {
    fn new(name: &str, place: u32, kind: Node, count: usize) -> Self {
        Self {
            window: None,
            bay: Default::default(),
            name: name.into(),
            place,
            kind,
            kg: 10000,
            strip: true,
            dock: false,
            blocked: false,
            lots: vec![],
            need: vec![0; count],
            served: vec![0; count],
            aid: u32::from(kind == Node::Site),
            treated: 0,
        }
    }
    fn credit(&mut self, lot: Lot) {
        if let Some(row) = self
            .lots
            .iter_mut()
            .find(|b| b.item == lot.item && b.expires == lot.expires)
        {
            row.qty += lot.qty
        } else {
            self.lots.push(lot);
            self.lots.sort_by_key(|b| (b.expires.is_none(), b.expires))
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Vehicle {
    name: String,
    base: usize,
    kind: Kind,
    kg: u32,
    speed: u32,
    cents: u32,
    cold: bool,
    #[serde(default)]
    owner: Option<usize>,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Person {
    name: String,
    base: usize,
    skill: Skill,
    hours: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct Mission {
    from: usize,
    to: usize,
    vehicle: usize,
    driver: usize,
    medic: Option<usize>,
    item: usize,
    qty: u32,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
struct Trip {
    #[serde(default)]
    thermal: Option<thermal::Thermal>,
    #[serde(default)]
    clearance: u64,
    #[serde(default)]
    border_cost: u64,
    #[serde(default)]
    queue: u64,
    order: Mission,
    km: u32,
    return_km: u32,
    road: bool,
    return_road: bool,
    cost: u64,
    start: u64,
    depart: u64,
    arrive: u64,
    back: u64,
    hold: u64,
    delay: u64,
    lots: Vec<Lot>,
    done: bool,
    lost: u32,
    #[serde(default)]
    receipt: Option<u32>,
    #[serde(default)]
    motion: Motion,
}
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Probe {
        trip: usize,
        reading: thermal::Condition,
    },
    Window {
        base: usize,
        window: thermal::Window,
    },
    Protection {
        setup: thermal::Protection,
    },
    International {
        action: relief::Action,
    },
    SetNeed {
        base: usize,
        item: usize,
        qty: u32,
        aid: u32,
    },
    Monitor {
        enabled: bool,
        crossing: Option<String>,
    },
    Bay {
        base: usize,
        minutes: u32,
        slots: u32,
    },
    Inspect {
        base: usize,
        item: usize,
        expires: Option<Day>,
        qty: u32,
    },
    Director {
        seed: u32,
        count: u32,
    },
    Hazard {
        kind: KindOfEvent,
        base: usize,
        severity: u32,
        after: u32,
        hours: u32,
        via: Option<usize>,
    },
    Exercise {
        base: usize,
        after: u32,
    },
    Advance {
        minutes: u32,
    },
    Receipt {
        trip: usize,
        received: u32,
    },
    Service {
        vehicle: usize,
        mode: Service,
    },
    Duty {
        person: usize,
        available: bool,
    },
    Relief {
        vehicle: usize,
        person: Option<usize>,
    },
    Relay {
        first: Mission,
        second: Mission,
    },
    Care {
        action: care::Action,
    },
    Speed {
        rate: u32,
    },
    Next,
    Dispatch {
        order: Mission,
    },
    Delay {
        trip: usize,
        minutes: u32,
    },
    Access {
        base: usize,
        blocked: bool,
        strip: bool,
        dock: bool,
    },
    AddBase {
        name: String,
        place: u32,
        kind: Node,
        kg: u32,
        strip: bool,
        dock: bool,
    },
    Donate {
        base: usize,
        lot: Lot,
    },
    Need {
        base: usize,
        item: usize,
        qty: u32,
        aid: u32,
    },
    Fleet {
        vehicle: Vehicle,
    },
    Join {
        person: Person,
        vehicle: Option<Vehicle>,
        cargo: Option<Lot>,
    },
}
#[derive(Serialize, Deserialize, Clone)]
struct Live {
    #[serde(default)]
    protections: Vec<thermal::Protection>,
    #[serde(default)]
    corridor: Option<relief::Corridor>,
    #[serde(default)]
    radar: radar::Radar,
    #[serde(default)]
    director: Option<events::Director>,
    #[serde(default)]
    care: care::Care,
    #[serde(default)]
    machines: Vec<Machine>,
    #[serde(default)]
    duty: Vec<Duty>,
    #[serde(default)]
    links: Vec<Link>,
    #[serde(default)]
    hazards: Vec<Hazard>,
    #[serde(default)]
    bulletins: Vec<Bulletin>,
    #[serde(default)]
    next_event: Option<u64>,
    revision: u32,
    epoch: u64,
    elapsed: u64,
    rate: u32,
    date: Day,
    budget: u64,
    spent: u64,
    margin: u32,
    items: Vec<Item>,
    bases: Vec<Base>,
    fleet: Vec<Vehicle>,
    people: Vec<Person>,
    trips: Vec<Trip>,
}
impl Live {
    fn seed(op: &Operation, now: u64) -> Self {
        let s = &op.config;
        let demo = op.scenario == 4 || s.network.is_none();
        let net = s.network.as_ref();
        let indices = s
            .supplies
            .iter()
            .enumerate()
            .filter(|(_, p)| p.role.goods())
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let mut items = indices
            .iter()
            .map(|&i| Item {
                name: s.supplies[i].name.clone(),
                unit: s.supplies[i].unit.clone(),
                grams: s.supplies[i].grams,
                cold: net.is_some_and(|n| n.cold[i]),
            })
            .collect::<Vec<_>>();
        items.push(Item {
            name: "Botiquines".into(),
            unit: "kits".into(),
            grams: 2000,
            cold: false,
        });
        let count = items.len();
        let mut bases = if demo {
            [
                (PAN, "Ciudad de Panamá"),
                (SANTIAGO, "Santiago"),
                (DAVID, "David"),
                (COLON, "Colón"),
                (CHITRE, "Chitré"),
                (PALMA, "La Palma"),
            ]
            .iter()
            .enumerate()
            .map(|(i, &(place, name))| {
                let mut b = Base::new(
                    name,
                    place,
                    if i < 3 { Node::Hub } else { Node::Site },
                    count,
                );
                b.dock = matches!(place, PAN | COLON | PALMA);
                b.blocked = place == PALMA;
                b
            })
            .collect::<Vec<_>>()
        } else {
            let network = net.expect("configured origin");
            let mut list = vec![Base::new(
                s.hubs.first().map_or("Acopio", |h| &h.name),
                network.origin,
                Node::Hub,
                count,
            )];
            for (c, r) in s.communities.iter().zip(&network.routes) {
                let mut b = Base::new(&c.name, r.place, Node::Site, count);
                b.blocked = !c.accessible;
                list.push(b);
            }
            list
        };
        let hubs = if demo { 3 } else { 1 };
        for (j, &i) in indices.iter().enumerate() {
            let p = &s.supplies[i];
            for (k, site) in bases.iter_mut().skip(hubs).enumerate() {
                if !p.need.is_empty() {
                    let z = k % p.need.len();
                    site.need[j] = p.need[z] - p.received[z];
                }
            }
            let mut undated = p.stock;
            for b in &p.batches {
                bases[0].credit(Lot {
                    item: j,
                    qty: b.amount,
                    expires: Some(b.expires),
                });
                undated -= b.amount;
            }
            for k in (0..hubs).rev() {
                let qty = if k == 0 { undated } else { undated / 4 };
                if qty > 0 {
                    bases[k].credit(Lot {
                        item: j,
                        qty,
                        expires: None,
                    });
                    undated -= qty;
                }
            }
        }
        for (i, b) in bases.iter_mut().enumerate() {
            if i < hubs {
                b.credit(Lot {
                    item: count - 1,
                    qty: if i == 0 { 24 } else { 8 },
                    expires: s.date.offset(30),
                });
                let grams: u64 = b
                    .lots
                    .iter()
                    .map(|l| u64::from(items[l.item].grams) * u64::from(l.qty))
                    .sum();
                b.kg = b.kg.max(grams.div_ceil(1000) as u32);
            } else {
                b.need[count - 1] = 6;
            }
        }
        let mut live = Self {
            corridor: None,
            care: Default::default(),
            protections: vec![],
            machines: Default::default(),
            duty: Default::default(),
            links: Default::default(),
            hazards: Default::default(),
            bulletins: Default::default(),
            radar: Default::default(),
            director: None,
            next_event: Default::default(),
            revision: 0,
            epoch: now,
            elapsed: 8 * 3600,
            rate: 0,
            date: s.date,
            budget: if demo {
                2500000
            } else {
                net.map_or(0, |n| n.budget())
            },
            spent: if demo {
                0
            } else {
                net.map_or(0, |n| n.opening_cents)
            },
            margin: s.shelf_days,
            items,
            bases,
            fleet: vec![],
            people: vec![],
            trips: vec![],
        };
        for (base, kind, name, kg, speed, cents, cold) in [
            (0, Kind::Truck, "Camión 01", 900, 65, 65, true),
            (0, Kind::Car, "Auto solidario", 180, 70, 25, false),
            (0, Kind::SmallPlane, "Avioneta 01", 420, 240, 320, false),
            (0, Kind::Plane, "Avión de carga", 3200, 500, 700, true),
            (0, Kind::Boat, "Lancha 01", 400, 42, 100, false),
            (0, Kind::Ambulance, "Ambulancia 01", 200, 65, 90, false),
            (0, Kind::Helicopter, "Helicóptero 01", 450, 210, 550, false),
            (1, Kind::Truck, "Camión 02", 750, 60, 60, true),
            (2, Kind::Car, "Auto 03", 220, 70, 28, false),
        ] {
            if base >= hubs {
                continue;
            }
            let owner = if kind == Kind::Car && base == 0 {
                Some(live.people.len())
            } else {
                None
            };
            live.fleet.push(Vehicle {
                name: name.into(),
                base,
                kind,
                kg,
                speed,
                cents,
                cold,
                owner,
            });
            live.people.push(Person {
                name: format!("Equipo {:02}", live.people.len() + 1),
                base,
                skill: kind.skill(),
                hours: 12,
            });
        }
        for base in 0..hubs {
            live.people.push(Person {
                name: format!("Socorrista {}", base + 1),
                base,
                skill: Skill::Responder,
                hours: 12,
            });
        }
        live.prepare();
        live.next_event = live.milestone();
        live
    }
    fn day_at(&self, t: u64) -> Day {
        self.date.offset((t / DAY) as i64).unwrap_or(self.date)
    }
    fn tick(&mut self, now: u64) {
        self.prepare();
        let delta = now.saturating_sub(self.epoch) * u64::from(self.rate) / 1000;
        self.epoch = now;
        self.advance(self.elapsed + delta);
    }
    fn deliver(&mut self) {
        let time = self.elapsed;
        for j in 0..self.trips.len() {
            if self.trips[j].done || self.trips[j].arrive > time {
                continue;
            }
            let day = self.day_at(self.trips[j].arrive);
            let heat_loss = self.thermal_hold(j)
                || self.care_reject(self.trips[j].order.to, self.trips[j].order.item);
            let t = &mut self.trips[j];
            let b = &mut self.bases[t.order.to];
            for l in &t.lots {
                if heat_loss || l.expires.is_some_and(|d| d < day) {
                    t.lost += l.qty;
                } else if b.kind == Node::Hub {
                    b.credit(l.clone());
                } else {
                    b.served[l.item] += l.qty;
                }
            }
            if t.order.medic.is_some() {
                b.treated += 1;
            }
            t.done = true;
            let code = if b.kind == Node::Hub {
                "transfer"
            } else {
                "arrived"
            };
            let base = t.order.to;
            self.log(code, base, Some(j), 0, 0);
            self.check_return(j);
        }
    }
    fn base(&self, k: usize, kind: Node) -> Check<&Base> {
        self.bases.get(k).filter(|b| b.kind == kind).ok_or("base")
    }
    fn grams(&self, item: usize, qty: u32) -> u64 {
        u64::from(self.items[item].grams) * u64::from(qty)
    }
    fn space(&self, base: usize, l: &Lot) -> Check<()> {
        let b = self.base(base, Node::Hub)?;
        let mut weight = self.grams(l.item, l.qty);
        let mut balance = l.qty;
        for lot in &b.lots {
            weight += self.grams(lot.item, lot.qty);
            if lot.item == l.item {
                balance += lot.qty;
            }
        }
        for t in self.trips.iter().filter(|t| !t.done && t.order.to == base) {
            weight += self.grams(t.order.item, t.order.qty);
            if t.order.item == l.item {
                balance += t.order.qty;
            }
        }
        ensure(balance <= MAX && weight <= u64::from(b.kg) * 1000, "space")
    }
    fn person(
        &self,
        id: usize,
        skill: Skill,
        base: usize,
        vehicle: usize,
        seconds: u64,
    ) -> Check<()> {
        let p = self.people.get(id).ok_or("crew")?;
        ensure(p.base == base && p.skill == skill, "crew")?;
        ensure(
            !self
                .fleet
                .iter()
                .enumerate()
                .any(|(i, v)| v.owner == Some(id) && i != vehicle),
            "owner",
        )?;
        ensure(self.duty[id].available, "unavailable")?;

        let mut used = 0;
        for t in self.trips.iter().filter(|t| {
            t.order.driver == id || t.order.medic == Some(id) || t.motion.relief == Some(id)
        }) {
            ensure(t.back <= self.elapsed, "busy")?;
            if t.start / DAY == self.elapsed / DAY {
                used += (t.back - t.start).div_ceil(
                    if t.motion.relief.is_some() && t.order.medic != Some(id) {
                        2
                    } else {
                        1
                    },
                );
            }
        }
        ensure(used + seconds <= u64::from(p.hours) * 3600, "hours")?;
        ensure(self.duty[id].until <= self.elapsed, "fatigue")
    }

    fn quote(&self, m: &Mission) -> Check<Trip> {
        let mut trip = self.basic_quote(m)?;
        self.equip(&mut trip)?;
        self.thermal_plan(&mut trip)?;
        Ok(trip)
    }
    fn basic_quote(&self, m: &Mission) -> Check<Trip> {
        let a = self.base(m.from, Node::Hub)?;
        let b = self.bases.get(m.to).ok_or("base")?;
        ensure(m.from != m.to, "same")?;
        let vehicle = self.fleet.get(m.vehicle).ok_or("vehicle")?;
        ensure(vehicle.base == m.from, "vehicle")?;
        ensure(
            !self
                .trips
                .iter()
                .any(|t| t.order.vehicle == m.vehicle && t.back > self.elapsed),
            "busy",
        )?;
        ensure(vehicle.owner.is_none_or(|i| i == m.driver), "owner")?;
        let kind = vehicle.kind;
        ensure(!kind.road() || !(a.blocked || b.blocked), "access")?;
        ensure(
            !matches!(kind, Kind::SmallPlane | Kind::Plane) || (a.strip && b.strip),
            "strip",
        )?;
        ensure(kind != Kind::Boat || (a.dock && b.dock), "dock")?;
        let supply = self.items.get(m.item).ok_or("item")?;
        ensure(m.qty <= MAX && (m.qty > 0 || m.medic.is_some()), "amount")?;
        ensure(
            m.qty == 0 || !supply.cold || vehicle.cold || self.passive(m.vehicle),
            "cold",
        )?;
        ensure(
            self.grams(m.item, m.qty) <= u64::from(vehicle.kg) * 1000,
            "weight",
        )?;
        let (km, road) = kind.route(a.place, b.place);
        let (return_km, return_road) = kind.route(b.place, a.place);
        self.care_check(m.from, m.item, m.qty)?;
        if b.kind == Node::Hub {
            self.care_check(m.to, m.item, m.qty)?;
        }
        let (clearance, border_cost) = self.entry_requirements(m)?;
        let cost = u64::from(km + return_km) * u64::from(vehicle.cents) + border_cost;
        ensure(cost <= self.budget - self.spent, "budget")?;
        let travel =
            |distance: u32| (u64::from(distance) * 3600).div_ceil(u64::from(vehicle.speed));
        let (loaded, queue) = self.loading(m.from);
        let depart = loaded + clearance;
        let arrive = depart + travel(km);
        let back = arrive + if m.medic.is_some() { 1800 } else { 600 } + travel(return_km);
        self.person(
            m.driver,
            kind.skill(),
            m.from,
            m.vehicle,
            (back - self.elapsed).div_ceil(if self.machines[m.vehicle].relief.is_some() {
                2
            } else {
                1
            }),
        )?;
        if let Some(id) = m.medic {
            self.person(id, Skill::Responder, m.from, m.vehicle, back - self.elapsed)?;
            let coming = self
                .trips
                .iter()
                .filter(|t| !t.done && t.order.to == m.to && t.order.medic.is_some())
                .count() as u32;
            ensure(b.kind == Node::Site && b.treated + coming < b.aid, "aid")?;
        }
        if b.kind == Node::Hub {
            self.space(
                m.to,
                &Lot {
                    item: m.item,
                    qty: m.qty,
                    expires: None,
                },
            )?;
        } else {
            let reserved: u32 = self
                .trips
                .iter()
                .filter(|t| !t.done && t.order.to == m.to && t.order.item == m.item)
                .map(|t| t.order.qty)
                .sum();
            ensure(
                b.served[m.item] + reserved + m.qty <= b.need[m.item],
                "need",
            )?;
        }
        let mut left = m.qty;
        let mut lots = vec![];
        let day = self.day_at(arrive);
        for lot in &a.lots {
            if left == 0 {
                break;
            }
            if lot.item != m.item
                || lot
                    .expires
                    .is_some_and(|d| d.distance(day) < i64::from(self.margin))
            {
                continue;
            }
            let qty = left.min(lot.qty.saturating_sub(a.bay.held(lot)));
            if qty == 0 {
                continue;
            }
            left -= qty;
            lots.push(Lot {
                item: m.item,
                qty,
                expires: lot.expires,
            });
        }
        ensure(left == 0, "stock")?;
        Ok(Trip {
            thermal: None,
            clearance,
            border_cost,
            queue,
            order: m.clone(),
            km,
            return_km,
            road,
            return_road,
            cost,
            start: self.elapsed,
            depart,
            arrive,
            back,
            hold: 0,
            delay: 0,
            lots,
            done: false,
            lost: 0,
            receipt: None,
            motion: Motion::default(),
        })
    }
    fn donation(&mut self, base: usize, lot: &Lot) -> Check<()> {
        ensure(
            lot.item < self.items.len() && (1..=10000).contains(&lot.qty),
            "amount",
        )?;
        ensure(
            lot.expires.is_none_or(|d| d >= self.day_at(self.elapsed)),
            "expired",
        )?;
        self.space(base, lot)?;
        self.care_check(base, lot.item, lot.qty)?;
        self.check_chamber(base, lot.item, lot.qty)?;
        self.bases[base].credit(lot.clone());
        Ok(())
    }
    fn validate_vehicle(&self, v: &Vehicle) -> Check<()> {
        self.base(v.base, Node::Hub)?;
        ensure(
            self.fleet.len() < 48
                && label(&v.name, 32)
                && v.owner.is_none()
                && (1..=50000).contains(&v.kg)
                && (1..=1000).contains(&v.speed)
                && v.cents <= 100000,
            "vehicle",
        )?;
        ensure(
            !self
                .fleet
                .iter()
                .any(|x| x.name.to_lowercase() == v.name.to_lowercase()),
            "duplicate",
        )
    }
    fn apply(&mut self, action: &Command) -> Check<()> {
        self.prepare();
        match action {
            Command::Probe { trip, reading } => self.probe(*trip, *reading)?,
            Command::Window { base, window } => self.set_window(*base, window)?,
            Command::Protection { setup } => self.protect(setup)?,
            Command::International { action } => self.international(action)?,
            Command::SetNeed {
                base,
                item,
                qty,
                aid,
            } => self.set_need(*base, *item, *qty, *aid)?,
            Command::Hazard {
                kind,
                base,
                severity,
                after,
                hours,
                via,
            } => self.schedule(*kind, *base, *severity, *after, *hours, *via)?,
            Command::Monitor { enabled, crossing } => self.radar.toggle(*enabled, crossing)?,
            Command::Exercise { base, after } => self.exercise(*base, *after)?,
            Command::Advance { minutes } => {
                ensure((1..=10080).contains(minutes), "amount")?;
                self.advance(self.elapsed + u64::from(*minutes) * 60);
                self.rate = 0;
            }
            Command::Care { action } => self.care_action(action)?,
            Command::Receipt { trip, received } => self.receive(*trip, *received)?,
            Command::Bay {
                base,
                minutes,
                slots,
            } => self.configure(*base, *minutes, *slots)?,
            Command::Inspect {
                base,
                item,
                expires,
                qty,
            } => self.inspect(
                *base,
                Lot {
                    item: *item,
                    expires: *expires,
                    qty: *qty,
                },
            )?,
            Command::Director { seed, count } => self.direct(*seed, *count)?,
            Command::Service { vehicle, mode } => self.service(*vehicle, *mode)?,
            Command::Duty { person, available } => {
                ensure(self.people.get(*person).is_some(), "crew")?;
                ensure(!self.in_use(*person), "busy")?;
                self.duty[*person].available = *available;
            }
            Command::Relief { vehicle, person } => self.relief(*vehicle, *person)?,
            Command::Relay { first, second } => self.relay(first, second)?,
            Command::Speed { rate } => {
                ensure([0, 1, 60, 300, 900].contains(rate), "speed")?;
                self.rate = *rate;
            }
            Command::Next => {
                let next = self
                    .milestone()
                    .unwrap_or((self.elapsed / DAY + 1) * DAY + 8 * 3600);
                self.advance(next);
                self.rate = 0;
            }
            Command::Dispatch { order } => {
                let trip = self.quote(order)?;
                self.launch_trip(trip);
            }
            Command::Delay { trip, minutes } => {
                let t = self.trips.get_mut(*trip).ok_or("trip")?;
                ensure(
                    !t.done
                        && (1..=1440).contains(minutes)
                        && t.delay + u64::from(*minutes) * 60 <= 604800,
                    "trip",
                )?;
                let amount = u64::from(*minutes) * 60;
                t.stop(self.elapsed, amount);
            }
            Command::Access {
                base,
                blocked,
                strip,
                dock,
            } => {
                let b = self.bases.get_mut(*base).ok_or("base")?;
                b.blocked = *blocked;
                b.strip = *strip;
                b.dock = *dock;
                self.access_changed(*base);
            }
            Command::AddBase {
                name,
                place,
                kind,
                kg,
                strip,
                dock,
            } => {
                ensure(
                    self.bases.len() < 24
                        && label(name, 32)
                        && known(*place)
                        && (1..=1000000).contains(kg),
                    "base",
                )?;
                ensure(
                    !self
                        .bases
                        .iter()
                        .any(|b| b.place == *place || b.name.to_lowercase() == name.to_lowercase()),
                    "duplicate",
                )?;
                let mut b = Base::new(name, *place, *kind, self.items.len());
                b.kg = *kg;
                b.strip = *strip;
                b.dock = *dock;
                b.aid = 0;
                self.bases.push(b);
            }
            Command::Donate { base, lot } => self.donation(*base, lot)?,
            Command::Need {
                base,
                item,
                qty,
                aid,
            } => {
                self.base(*base, Node::Site)?;
                let b = &mut self.bases[*base];
                ensure(
                    *item < self.items.len()
                        && *qty <= 10000
                        && *aid <= 100
                        && *qty + *aid > 0
                        && b.need[*item] + *qty <= MAX,
                    "amount",
                )?;
                b.need[*item] += qty;
                b.aid += aid;
            }
            Command::Fleet { vehicle } => {
                self.validate_vehicle(vehicle)?;
                self.fleet.push(vehicle.clone());
            }
            Command::Join {
                person,
                vehicle,
                cargo,
            } => {
                self.base(person.base, Node::Hub)?;
                ensure(
                    self.people.len() < 80
                        && label(&person.name, 32)
                        && (1..=24).contains(&person.hours),
                    "crew",
                )?;
                ensure(
                    !self
                        .people
                        .iter()
                        .any(|p| p.name.to_lowercase() == person.name.to_lowercase()),
                    "duplicate",
                )?;
                if let Some(v) = vehicle {
                    self.validate_vehicle(v)?;
                    ensure(
                        person.skill == Skill::Driver
                            && v.base == person.base
                            && v.kind == Kind::Car,
                        "owner",
                    )?;
                    if let Some(lot) = cargo {
                        ensure(
                            lot.item < self.items.len()
                                && self.grams(lot.item, lot.qty) <= u64::from(v.kg) * 1000,
                            "weight",
                        )?;
                        ensure(!self.items[lot.item].cold || v.cold, "cold")?;
                        self.donation(person.base, lot)?;
                    }
                    self.fleet.push(Vehicle {
                        owner: Some(self.people.len()),
                        ..v.clone()
                    });
                } else {
                    ensure(cargo.is_none(), "owner")?;
                }
                self.people.push(person.clone());
            }
        }
        self.prepare();
        self.next_event = self.milestone();
        self.revision += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
