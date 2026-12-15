//! Optional bilateral exercise. These are teaching assumptions, not customs approvals.
//! Only the scenario's new destination is gated. Existing sessions and trips are untouched.
use super::*;
use crate::logistics::in_panama;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Checks {
    accepted: bool,
    manifest: bool,
    entry: bool,
    health: bool,
    minutes: u32,
    fee: u32, // Whole simulated USD per dispatch.
}

#[derive(Clone, Serialize, Deserialize)]
struct Offer {
    base: usize,
    lot: Lot,
    ready: u64,
    unit_cents: u32, // zero = donated goods, positive = donor-funded local procurement
    received: Option<u32>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Corridor {
    site: usize,
    item: usize,
    update_at: u64,
    extra: u32,
    updated: bool,
    deadline: u64,
    result: Option<[u32; 4]>,
    checks: Checks,
    offers: Vec<Offer>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Open {
        place: u32,
        item: usize,
        qty: u32,
        kits: u32,
        aid: u32,
        extra: u32,
        after: u32,
        hours: u32,
    },
    Clearance {
        checks: Checks,
    },
    Offer {
        base: usize,
        lot: Lot,
        after: u32,
        unit_cents: u32,
    },
    Receive {
        id: usize,
        qty: u32,
        inspected: bool,
        cold: bool,
    },
}

impl Live {
    fn committed(&self, base: usize, item: usize) -> (u32, u32) {
        let b = &self.bases[base];
        self.trips
            .iter()
            .filter(|t| !t.done && t.order.to == base)
            .fold((b.served[item], b.treated), |(stock, aid), t| {
                (
                    stock + if t.order.item == item { t.order.qty } else { 0 },
                    aid + u32::from(t.order.medic.is_some()),
                )
            })
    }
    // Received donations can be part of a shipment. Apply both ceilings
    // independently so the same units never consume the target twice.
    fn pledge_remaining(&self, c: &Corridor, item: usize) -> u32 {
        let credited: u32 = c
            .offers
            .iter()
            .filter(|o| o.lot.item == item)
            .filter_map(|o| o.received)
            .sum();
        let committed = self.committed(c.site, item).0;
        self.bases[c.site].need[item].saturating_sub(credited.max(committed))
    }
    pub(super) fn set_need(&mut self, base: usize, item: usize, qty: u32, aid: u32) -> Check<()> {
        self.base(base, Node::Site)?;
        ensure(
            item < self.items.len() && qty <= MAX && aid <= MAX,
            "amount",
        )?;
        let (stock, people) = self.committed(base, item);
        ensure(qty >= stock && aid >= people, "committed")?;
        let b = &mut self.bases[base];
        b.need[item] = qty;
        b.aid = aid;
        Ok(())
    }

    pub(super) fn entry_requirements(&self, m: &Mission) -> Check<(u64, u64)> {
        let Some(c) = self.corridor.as_ref().filter(|c| c.site == m.to) else {
            return Ok((0, 0));
        };
        let k = &c.checks;
        ensure(in_panama(self.bases[m.from].place), "origin_pa")?;
        ensure(k.accepted && k.manifest && k.entry, "clearance")?;
        let item = &self.items[m.item];
        ensure(
            m.qty == 0 || !(item.cold || item.name == "Botiquines") || k.health,
            "sanitary",
        )?;
        Ok((u64::from(k.minutes) * 60, u64::from(k.fee) * 100))
    }

    pub(super) fn international(&mut self, action: &Action) -> Check<()> {
        match action {
            Action::Open {
                place,
                item,
                qty,
                kits,
                aid,
                extra,
                after,
                hours,
            } => {
                let (name, strip, dock) = match place {
                    1159150849 => ("San José", true, false),
                    1159140045 => ("Ciudad Cortés", false, false),
                    1159140037 => ("Sixaola", false, false),
                    1159129869 => ("Golfito", true, true),
                    _ => return Err("base"),
                };
                ensure(
                    self.bases
                        .iter()
                        .any(|b| b.kind == Node::Hub && in_panama(b.place)),
                    "origin_pa",
                )?;
                ensure(
                    self.corridor.is_none()
                        && self.bases.len() < 24
                        && !self.bases.iter().any(|b| {
                            b.place == *place || b.name.to_lowercase() == name.to_lowercase()
                        }),
                    "duplicate",
                )?;
                let kit = self
                    .items
                    .iter()
                    .position(|i| i.name == "Botiquines")
                    .ok_or("item")?;
                ensure(
                    *item < self.items.len()
                        && *item != kit
                        && (1..=10000).contains(qty)
                        && *kits <= 1000
                        && *aid <= 100
                        && *extra <= 10000
                        && (2..=168).contains(hours)
                        && *after > 0
                        && *after < *hours,
                    "amount",
                )?;
                let mut base = Base::new(name, *place, Node::Site, self.items.len());
                base.strip = strip;
                base.dock = dock;
                base.need[*item] = *qty;
                base.need[kit] = *kits;
                base.aid = *aid;
                self.corridor = Some(Corridor {
                    site: self.bases.len(),
                    item: *item,
                    extra: *extra,
                    updated: *extra == 0,
                    update_at: self.elapsed + 3600 * u64::from(*after),
                    deadline: self.elapsed + 3600 * u64::from(*hours),
                    result: None,
                    offers: Vec::new(),
                    checks: Checks {
                        minutes: 45,
                        fee: 50,
                        ..Default::default()
                    },
                });
                self.bases.push(base);
            }
            Action::Clearance { checks } => {
                ensure(checks.minutes <= 720 && checks.fee <= 10000, "amount")?;
                self.corridor.as_mut().ok_or("base")?.checks = checks.clone()
            }
            Action::Offer {
                base,
                lot,
                after,
                unit_cents,
            } => {
                ensure(in_panama(self.base(*base, Node::Hub)?.place), "origin_pa")?;
                let c = self.corridor.as_ref().ok_or("base")?;
                ensure(
                    c.offers.len() < 50
                        && *after <= 72
                        && *unit_cents <= 1000000
                        && lot.item < self.items.len()
                        && (1..=10000).contains(&lot.qty),
                    "amount",
                )?;
                let pending: u32 = c
                    .offers
                    .iter()
                    .filter(|o| o.lot.item == lot.item && o.received.is_none())
                    .map(|o| o.lot.qty)
                    .sum();
                ensure(
                    pending + lot.qty <= self.pledge_remaining(c, lot.item),
                    "offer_limit",
                )?;
                let ready = self.elapsed + u64::from(*after) * 3600;
                ensure(
                    lot.expires
                        .is_none_or(|d| d.distance(self.day_at(ready)) >= i64::from(self.margin)),
                    "expired",
                )?;
                self.corridor.as_mut().ok_or("base")?.offers.push(Offer {
                    base: *base,
                    lot: lot.clone(),
                    ready,
                    unit_cents: *unit_cents,
                    received: None,
                });
            }
            Action::Receive {
                id,
                qty,
                inspected,
                cold,
            } => {
                let c = self.corridor.as_ref().ok_or("base")?;
                let o = c.offers.get(*id).ok_or("amount")?;
                ensure(o.received.is_none() && *qty <= o.lot.qty, "receipt")?;
                if *qty > 0 {
                    ensure(*inspected && self.elapsed >= o.ready, "await_inspection")?;
                    let mut lot = o.lot.clone();
                    lot.qty = *qty;
                    ensure(!self.items[lot.item].cold || *cold, "cold")?;
                    ensure(
                        lot.expires.is_none_or(|d| {
                            d.distance(self.day_at(self.elapsed)) >= i64::from(self.margin)
                        }),
                        "expired",
                    )?;
                    ensure(*qty <= self.pledge_remaining(c, lot.item), "offer_limit")?;
                    self.donation(o.base, &lot)?;
                }
                self.corridor.as_mut().ok_or("base")?.offers[*id].received = Some(*qty);
            }
        }
        Ok(())
    }

    pub(super) fn relief_next(&self) -> Option<u64> {
        let c = self.corridor.as_ref()?;
        c.offers
            .iter()
            .filter(|o| o.received.is_none())
            .map(|o| o.ready)
            .chain((!c.updated).then_some(c.update_at))
            .chain(c.result.is_none().then_some(c.deadline))
            .filter(|at| *at > self.elapsed)
            .min()
    }
    pub(super) fn relief_tick(&mut self) {
        let Some(c) = self.corridor.as_mut() else {
            return;
        };
        let b = &mut self.bases[c.site];
        if !c.updated && c.update_at <= self.elapsed {
            b.need[c.item] = (b.need[c.item] + c.extra).min(MAX);
            c.updated = true;
        }
        // Freeze the score after accounting for arrivals at the exact deadline.
        if c.result.is_none() && c.deadline <= self.elapsed {
            c.result = Some([b.served[c.item], b.need[c.item], b.treated, b.aid]);
        }
    }
}
