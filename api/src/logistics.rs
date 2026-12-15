use crate::availability::{Batch, Day};
use crate::operation::{Action, Operation, Resource};
use crate::scenario::{Scenario, label};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::OnceLock};

#[derive(Deserialize)]
struct Place {
    #[serde(default)]
    country: String,
    lat: f64,
    lon: f64,
}
fn place(id: u32) -> Option<&'static Place> {
    static PLACES: OnceLock<HashMap<u32, Place>> = OnceLock::new();
    PLACES
        .get_or_init(|| {
            serde_json::from_str(include_str!("places.json")).expect("bundled gazetteer")
        })
        .get(&id)
}
pub fn known(id: u32) -> bool {
    place(id).is_some()
}
pub fn in_panama(id: u32) -> bool {
    place(id).is_some_and(|p| p.country == "PAN")
}
pub fn distance(from: u32, to: u32) -> f64 {
    let b = place(to).unwrap();
    range_km(from, b.lat, b.lon)
}
pub fn range_km(from: u32, lat: f64, lon: f64) -> f64 {
    let a = place(from).unwrap();
    let h = ((a.lat - lat).to_radians() / 2.).sin().powi(2)
        + a.lat.to_radians().cos()
            * lat.to_radians().cos()
            * ((a.lon - lon).to_radians() / 2.).sin().powi(2);
    12742. * h.sqrt().min(1.).asin()
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Network {
    pub origin: u32,
    pub budget_usd: u32,
    pub handling: u32,
    pub routes: Vec<Route>,
    pub fleet: Vec<Carrier>,
    pub cold: Vec<bool>,
    pub vendors: Vec<Vendor>,
    #[serde(default)]
    pub opening_cents: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub place: u32,
    pub vehicle: Option<usize>,
    pub km: u32,
    pub extra: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Road,
    Sea,
    River,
    Air,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carrier {
    pub mode: Mode,
    pub speed: u32,
    pub cents_km: u32,
    pub fixed_usd: u32,
    pub cold: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vendor {
    pub name: String,
    pub resource: usize,
    pub lead: u32,
    pub cents: u32,
    pub limit: u32,
    pub active: bool,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Chain {
    pub spent: u64,
    pub orders: Vec<Order>,
    pub runs: Vec<Run>,
}
#[derive(Serialize, Deserialize)]
pub struct Order {
    pub vendor: usize,
    pub amount: u32,
    pub due: Day,
    pub cents: u64,
    pub received: bool,
    pub canceled: bool,
}
#[derive(Serialize, Deserialize)]
pub struct Run {
    pub resource: usize,
    pub departed: bool,
    pub legs: Vec<Leg>,
    pub date: Day,
}
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Leg {
    pub site: usize,
    pub km: u32,
    pub minutes: u32,
    pub trips: u32,
    pub cents: u64,
    pub amount: u32,
    pub delayed: u32,
    pub done: bool,
    pub delivered: u32,
    pub lost: u32,
    pub returned: u32,
    pub batches: Vec<Batch>,
    #[serde(default)]
    pub spoiled: u32,
}
#[derive(Serialize, Clone, Default)]
pub struct Quote {
    pub km: u32,
    pub minutes: u32,
    pub per_trip: u32,
    pub trip_cents: u64,
    pub blocked: Option<&'static str>,
}
impl Network {
    pub fn validate(&self, s: &Scenario) -> bool {
        place(self.origin).is_some()
            && self.budget_usd <= 10_000_000
            && self.handling <= 720
            && self.opening_cents <= self.budget()
            && self.routes.len() == s.communities.len()
            && self.fleet.len() == s.vehicles.len()
            && self.cold.len() == s.supplies.len()
            && self.routes.iter().all(|r| {
                place(r.place).is_some()
                    && r.vehicle.is_none_or(|i| i < self.fleet.len())
                    && r.km <= 30000
                    && r.extra <= 1440
            })
            && self.fleet.iter().all(|v| {
                (1..=1000).contains(&v.speed) && v.cents_km <= 100000 && v.fixed_usd <= 100000
            })
            && self.vendors.len() <= 12
            && self.vendors.iter().all(|v| {
                label(&v.name, 32)
                    && v.resource < s.supplies.len()
                    && s.supplies[v.resource].role.goods()
                    && v.lead <= 90
                    && v.cents <= 10000000
                    && (1..=10000).contains(&v.limit)
            })
    }
    pub fn budget(&self) -> u64 {
        u64::from(self.budget_usd) * 100
    }
    pub fn quotes(&self, s: &Scenario, i: usize) -> Vec<Quote> {
        if !s.supplies[i].role.goods() {
            return vec![];
        }
        self.routes
            .iter()
            .enumerate()
            .map(|(j, r)| {
                let Some(v) = r.vehicle else {
                    return Quote {
                        blocked: Some("unassigned"),
                        ..Default::default()
                    };
                };
                let vehicle = &s.vehicles[v];
                let carrier = &self.fleet[v];
                let factor = match carrier.mode {
                    Mode::Road => 1.3,
                    Mode::Sea => 1.15,
                    Mode::Air => 1.,
                    Mode::River => 1.5,
                };
                let km = if r.km > 0 {
                    r.km
                } else {
                    ((distance(self.origin, r.place) * factor).ceil() as u32).max(1)
                };
                let minutes = self.handling + r.extra + (km * 60).div_ceil(carrier.speed);
                let trip_cents = 100u64 * u64::from(carrier.fixed_usd)
                    + 2 * u64::from(km) * u64::from(carrier.cents_km);
                let per_trip = vehicle.kg * 1000 / s.supplies[i].grams;
                let blocked = if !s.communities[j].accessible {
                    Some("closed")
                } else if !vehicle.active {
                    Some("inactive")
                } else if self.cold[i] && !carrier.cold {
                    Some("cold")
                } else if per_trip == 0 {
                    Some("weight")
                } else {
                    None
                };
                Quote {
                    km,
                    minutes,
                    trip_cents,
                    per_trip,
                    blocked,
                }
            })
            .collect()
    }
    // Trips return to the origin. Multiple destinations compete for the same vehicle's trip count.
    pub fn manifest(&self, s: &Scenario, i: usize, plan: &[u32], batches: &[Batch]) -> Vec<Leg> {
        let quotes = self.quotes(s, i);
        let mut elapsed = vec![0; self.fleet.len()];
        let mut remaining = batches.to_vec();
        plan.iter()
            .enumerate()
            .filter(|(_, n)| **n > 0)
            .map(|(site, &amount)| {
                let v = self.routes[site].vehicle.unwrap();
                let q = &quotes[site];
                let trips = amount.div_ceil(q.per_trip);
                let round = q.minutes + (q.km * 60).div_ceil(self.fleet[v].speed);
                let minutes = elapsed[v] + (trips - 1) * round + q.minutes;
                elapsed[v] += trips * round;
                let mut left = amount;
                let mut picks = vec![];
                for b in &mut remaining {
                    let take = left.min(b.amount);
                    if take > 0 {
                        picks.push(Batch { amount: take, ..*b });
                        b.amount -= take;
                        left -= take;
                    }
                }
                Leg {
                    site,
                    amount,
                    minutes,
                    trips,
                    cents: q.trip_cents * u64::from(trips),
                    km: q.km,
                    batches: picks,
                    ..Default::default()
                }
            })
            .collect()
    }
}
pub struct Slots<'a> {
    network: &'a Network,
    quotes: Vec<Quote>,
    trips: Vec<u32>,
    balance: u64,
}
impl<'a> Slots<'a> {
    pub fn new(s: &'a Scenario, i: usize, spent: u64) -> Option<Self> {
        let network = s.network.as_ref()?;
        if !s.supplies[i].role.goods() {
            return None;
        }
        Some(Self {
            network,
            quotes: network.quotes(s, i),
            trips: s.vehicles.iter().map(|v| v.trips).collect(),
            balance: network.budget().saturating_sub(spent),
        })
    }
    pub fn allows(&self, site: usize, assigned: u32) -> bool {
        let q = &self.quotes[site];
        q.blocked.is_none()
            && (!assigned.is_multiple_of(q.per_trip)
                || (self.trips[self.network.routes[site].vehicle.unwrap()] > 0
                    && self.balance >= q.trip_cents))
    }
    pub fn reserve(&mut self, site: usize, assigned: u32) {
        let q = &self.quotes[site];
        if assigned.is_multiple_of(q.per_trip) {
            self.trips[self.network.routes[site].vehicle.unwrap()] -= 1;
            self.balance -= q.trip_cents;
        }
    }
}
impl Operation {
    pub fn pack(&mut self, i: usize, plan: &[u32], picks: &[Batch]) {
        if let Some(net) = &self.config.network {
            let legs = net.manifest(&self.config, i, plan, picks);
            self.chain.spent += legs.iter().map(|l| l.cents).sum::<u64>();
            self.chain.runs.push(Run {
                resource: i,
                legs,
                departed: false,
                date: self.day,
            })
        }
    }
    pub fn inbound(&self, i: usize) -> u32 {
        let Some(net) = &self.config.network else {
            return 0;
        };
        self.chain
            .orders
            .iter()
            .filter(|o| !o.canceled && !o.received && net.vendors[o.vendor].resource == i)
            .map(|o| o.amount)
            .sum()
    }
    pub fn has_load(&self, i: usize) -> bool {
        self.config.network.is_some()
            && self.config.supplies[i].role.goods()
            && self.resources[i].transit.iter().any(|&n| n > 0)
    }
    pub fn move_goods(&mut self, i: usize, action: Action, amounts: &mut [u32]) -> Result<(), u16> {
        let net = self.config.network.as_ref().ok_or(422u16)?;
        let r = &self.resources[i];
        match action {
            Action::Order { vendor, amount } => {
                let v = net.vendors.get(vendor).ok_or(422u16)?;
                let cost = u64::from(v.cents) * u64::from(amount);
                if !v.active
                    || v.resource != i
                    || amount == 0
                    || amount > v.limit
                    || amount > 10000 - r.stock - r.transit.iter().sum::<u32>() - self.inbound(i)
                    || cost > net.budget() - self.chain.spent
                {
                    return Err(422);
                }
                let due = self.day.offset(i64::from(v.lead)).ok_or(422u16)?;
                self.chain.orders.push(Order {
                    vendor,
                    amount,
                    due,
                    cents: cost,
                    received: false,
                    canceled: false,
                });
                self.chain.spent += cost;
            }
            Action::Restock { order, .. } | Action::CancelOrder { order } => {
                let occupied = self.has_load(i);
                let o = self.chain.orders.get_mut(order).ok_or(422u16)?;
                if o.canceled || o.received || net.vendors[o.vendor].resource != i {
                    return Err(422);
                }
                if let Action::Restock { expires, .. } = action {
                    if self.day < o.due || occupied {
                        return Err(422);
                    }
                    if let Some(expires) = expires {
                        self.resources[i].add_batch(
                            self.day,
                            Batch {
                                expires,
                                amount: o.amount,
                            },
                        )?;
                    } else {
                        self.resources[i].stock += o.amount;
                    }
                    o.received = true;
                } else {
                    o.canceled = true;
                    self.chain.spent -= o.cents;
                }
            }
            _ => {
                if !self.has_load(i) {
                    return Err(422);
                }
                let run = self
                    .chain
                    .runs
                    .last_mut()
                    .filter(|x| x.resource == i)
                    .ok_or(422u16)?;
                if action == Action::Depart && !run.departed {
                    run.departed = true;
                    return Ok(());
                }
                if !run.departed {
                    return Err(422);
                }
                let site = match action {
                    Action::Delay { site, .. }
                    | Action::Settle { site, .. }
                    | Action::Receive { site } => site,
                    _ => return Err(422),
                };
                let leg = run
                    .legs
                    .iter_mut()
                    .find(|l| l.site == site && !l.done)
                    .ok_or(422u16)?;
                if let Action::Delay { minutes, .. } = action {
                    if !(1..=1440).contains(&minutes) || leg.delayed + minutes > 10080 {
                        return Err(422);
                    }
                    leg.delayed += minutes;
                    let days = (leg.minutes + leg.delayed) / 1440;
                    leg.spoiled = leg
                        .batches
                        .iter()
                        .filter(|b| b.expires.distance(run.date) < i64::from(days))
                        .map(|b| b.amount)
                        .sum();
                    return Ok(());
                }
                let (delivered, lost) = if let Action::Settle {
                    delivered, lost, ..
                } = action
                {
                    (delivered, lost)
                } else {
                    (leg.amount, 0)
                };
                if lost < leg.spoiled || delivered > leg.amount || lost > leg.amount - delivered {
                    return Err(422);
                }
                let returned = leg.amount - delivered - lost;
                let mut updated = r.clone();
                updated.return_goods(&leg.batches, delivered + lost, returned, self.day)?;
                updated.received[site] += delivered;
                updated.transit[site] = 0;
                self.resources[i] = updated;
                amounts[site] = delivered;
                leg.delivered = delivered;
                leg.lost = lost;
                leg.returned = returned;
                leg.done = true;
            }
        }
        Ok(())
    }
}
impl Resource {
    fn return_goods(
        &mut self,
        batches: &[Batch],
        mut taken: u32,
        mut back: u32,
        day: Day,
    ) -> Result<(), u16> {
        for b in batches {
            let amount = b.amount.saturating_sub(taken);
            taken = taken.saturating_sub(b.amount);
            if amount > 0 {
                self.add_batch(day, Batch { amount, ..*b })?;
                back -= amount;
            }
        }
        self.stock += back;
        Ok(())
    }
}

impl Scenario {
    // Keep a conservative shelf-life window for every feasible round trip on the assigned fleet.
    pub fn margin(&self, i: usize) -> u32 {
        let Some(net) = &self.network else {
            return self.shelf_days;
        };
        let days = net
            .quotes(self, i)
            .iter()
            .enumerate()
            .filter(|(_, q)| q.blocked.is_none())
            .map(|(site, q)| {
                let v = net.routes[site].vehicle.unwrap();
                let back = (q.km * 60).div_ceil(net.fleet[v].speed);
                (q.minutes + (self.vehicles[v].trips - 1) * (q.minutes + back)) / 1440
            })
            .max()
            .unwrap_or(0);
        self.shelf_days.max(days)
    }
}
