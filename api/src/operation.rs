use crate::availability::{Availability, Batch, Day};
use crate::scenario::{Policy, Scenario};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Resource {
    pub need: Vec<u32>,
    pub received: Vec<u32>,
    pub stock: u32,
    pub transit: Vec<u32>,
    #[serde(default)]
    pub batches: Vec<Batch>,
    #[serde(default)]
    pub used_hours: u32,
}

#[derive(Serialize, Deserialize)]
pub struct Operation {
    pub scenario: u8,
    #[serde(default = "Day::today")]
    pub day: Day,
    pub resources: Vec<Resource>,
    #[serde(default = "legacy")]
    pub config: Scenario,
    pub history: Vec<Record>,
    #[serde(default)]
    pub chain: crate::logistics::Chain,
}

#[derive(Serialize, Deserialize)]
pub struct Record {
    pub event: Event,
    pub at: u64,
    pub amounts: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<Day>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<Batch>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub id: Uuid,
    pub revision: u32,
    pub resource: usize,
    pub action: Action,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case", tag = "type", deny_unknown_fields)]
pub enum Action {
    Donate {
        amount: u32,
    },
    DatedDonation {
        amount: u32,
        expires: Day,
    },
    DiscardExpired,
    Advance,
    Need {
        site: usize,
        amount: u32,
    },
    Dispatch,
    Order {
        vendor: usize,
        amount: u32,
    },
    Restock {
        order: usize,
        expires: Option<Day>,
    },
    CancelOrder {
        order: usize,
    },
    Depart,
    Delay {
        site: usize,
        minutes: u32,
    },
    Settle {
        site: usize,
        delivered: u32,
        lost: u32,
    },
    Receive {
        site: usize,
    },
}

fn legacy() -> Scenario {
    Scenario::preset(0).expect("flood preset")
}

impl Resource {
    fn apply(&mut self, action: Action) -> Result<Vec<u32>, u16> {
        let mut units = vec![0; self.need.len()];
        match action {
            Action::Donate { amount } if amount > 0 && amount <= 10000 - self.stock => {
                self.stock += amount
            }
            Action::Need { site, amount }
                if site < self.need.len() && amount > 0 && amount <= 10000 - self.need[site] =>
            {
                self.need[site] += amount;
                units[site] = amount;
            }
            Action::Receive { site } if site < self.need.len() && self.transit[site] > 0 => {
                units[site] = self.transit[site];
                self.received[site] += units[site];
                self.transit[site] = 0;
            }
            _ => return Err(422),
        }
        Ok(units)
    }
}

impl Operation {
    pub fn start(scenario: u8) -> Result<Self, u16> {
        Self::configured(scenario, Scenario::preset(scenario)?)
    }
    pub fn configured(scenario: u8, mut config: Scenario) -> Result<Self, u16> {
        config.validate()?;
        for s in &mut config.supplies {
            s.batches.sort_by_key(|b| b.expires);
        }
        let resources = config
            .supplies
            .iter()
            .map(|s| Resource {
                stock: s.stock,
                batches: s.batches.clone(),
                used_hours: s.used_hours,
                need: s.need.clone(),
                received: s.received.clone(),
                transit: vec![0; s.need.len()],
            })
            .collect();
        Ok(Self {
            scenario,
            chain: crate::logistics::Chain {
                spent: config.network.as_ref().map_or(0, |n| n.opening_cents),
                ..Default::default()
            },
            day: config.date,
            config,
            resources,
            history: Vec::new(),
        })
    }
    pub fn route_busy(&self) -> bool {
        self.resources
            .iter()
            .any(|r| r.transit.iter().any(|&n| n > 0))
    }
    pub fn plan(&self, i: usize, policy: Policy) -> Vec<u32> {
        let goods = self.config.supplies[i].role.goods();
        if self.resources.iter().enumerate().any(|(j, r)| {
            (i == j || (goods && self.config.supplies[j].role.goods()))
                && r.transit.iter().any(|&n| n != 0)
        }) {
            return vec![0; self.config.communities.len()];
        }
        self.config
            .plan(&self.resources[i], i, policy, self.day, self.chain.spent)
    }
    pub fn availability(&self, i: usize) -> Availability {
        let r = &self.resources[i];
        let mut out = self.config.available(r, i, self.day);
        if !r.batches.is_empty() {
            out.picks = r.pick(
                self.day,
                self.config.margin(i),
                self.plan(i, self.config.policy).iter().sum(),
            );
        }
        out
    }
    pub fn apply(&mut self, event: Event, at: u64) -> Result<bool, u16> {
        if let Some(prior) = self.history.iter().find(|r| r.event.id == event.id) {
            return if prior.event == event {
                Ok(false)
            } else {
                Err(409)
            };
        }
        if self.history.len() != event.revision as usize {
            return Err(409);
        }
        if self.history.len() >= 150 {
            return Err(429);
        }
        if event.resource >= self.resources.len() {
            return Err(422);
        }
        let i = event.resource;
        let goods = self.config.supplies[i].role.goods();
        let mut picks = Vec::new();
        let mut amounts = vec![0; self.config.communities.len()];
        if let Action::Donate { amount } | Action::DatedDonation { amount, .. } = event.action
            && self.config.network.is_some()
            && (self.has_load(i) || amount > 10000 - self.resources[i].stock - self.inbound(i))
        {
            return Err(422);
        }
        match event.action {
            Action::Order { .. }
            | Action::Restock { .. }
            | Action::CancelOrder { .. }
            | Action::Depart
            | Action::Delay { .. }
            | Action::Settle { .. } => self.move_goods(i, event.action, &mut amounts)?,
            Action::Receive { .. } if goods && self.config.network.is_some() => {
                self.move_goods(i, event.action, &mut amounts)?
            }
            Action::Advance => {
                if self.route_busy() {
                    return Err(422);
                }
                self.day = self.day.offset(1).ok_or(422u16)?;
                for r in &mut self.resources {
                    r.used_hours = 0;
                }
            }
            Action::DiscardExpired if goods => {
                let r = &mut self.resources[i];
                picks = r
                    .batches
                    .iter()
                    .copied()
                    .filter(|b| b.expires < self.day)
                    .collect();
                if picks.is_empty() {
                    return Err(422);
                }
                r.stock -= picks.iter().map(|b| b.amount).sum::<u32>();
                r.consume(&picks);
            }
            Action::DatedDonation { amount, expires } if goods => {
                self.resources[i].add_batch(self.day, Batch { expires, amount })?;
            }
            Action::Dispatch => {
                let plan = self.plan(i, self.config.policy);
                let total = plan.iter().sum::<u32>();
                if total == 0 {
                    return Err(422);
                }
                let r = &mut self.resources[i];
                if goods {
                    picks = r.pick(self.day, self.config.margin(i), total);
                    r.consume(&picks);
                    r.stock -= total;
                } else {
                    r.used_hours += total;
                }
                r.transit.clone_from(&plan);
                if goods {
                    self.pack(i, &plan, &picks);
                }
                amounts = plan;
            }
            Action::Donate { .. } if !goods => return Err(422),
            act => amounts = self.resources[i].apply(act)?,
        }
        self.history.push(Record {
            event,
            at,
            amounts,
            day: Some(self.day),
            picks,
        });
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(op: &mut Operation, resource: usize, action: Action) -> Result<bool, u16> {
        op.apply(
            Event {
                id: Uuid::new_v4(),
                revision: op.history.len() as u32,
                resource,
                action,
            },
            0,
        )
    }
    #[test]
    fn equalizes_coverage_and_separates_shipping_from_receipts() {
        let mut op = Operation::start(0).unwrap();
        assert_eq!(op.plan(0, Policy::Equal), [150, 100, 150]);
        send(&mut op, 0, Action::Dispatch).unwrap();
        let r = &op.resources[0];
        assert_eq!(r.transit, [250, 10, 140]);
        assert_eq!(r.stock, 0);
        assert_eq!(r.received, [100, 200, 0]);
        for i in 0..3 {
            assert_eq!(send(&mut op, i, Action::Dispatch), Err(422))
        }
        for site in 0..3 {
            send(&mut op, 0, Action::Receive { site }).unwrap();
            assert_eq!(send(&mut op, 0, Action::Receive { site }), Err(422));
        }
        assert_eq!(op.resources[0].received, [350, 210, 140]);
        assert!(send(&mut op, 1, Action::Dispatch).is_ok());
    }
    #[test]
    fn preserves_supply_under_shortage_and_surplus() {
        let mut op = Operation::start(0).unwrap();
        for stock in [0, 1, 23, 395, 400, 699, 700, 701, 10000] {
            op.resources[0].stock = stock;
            for policy in [
                Policy::Coverage,
                Policy::Equal,
                Policy::Priority,
                Policy::PerCapita,
            ] {
                let plan = op.plan(0, policy);
                let r = &op.resources[0];
                assert_eq!(plan.iter().sum::<u32>(), stock.min(700));
                assert!((0..3).all(|i| plan[i] + r.received[i] <= r.need[i]));
            }
        }
    }
    #[test]
    fn logistics_reserve_closed_roads_and_whole_units() {
        let mut op = Operation::start(0).unwrap();
        let total = |op: &Operation| op.plan(0, Policy::Coverage).iter().sum::<u32>();
        op.config.reserve = 25;
        assert_eq!(total(&op), 300);
        op.config.hubs[0].kg = 280;
        assert_eq!(total(&op), 280);
        op.config.teams[0].active = false;
        op.config.teams[1].people = 2;
        assert_eq!(total(&op), 250);
        op.config.vehicles[0].active = false;
        op.config.vehicles[1].kg = 99;
        op.config.supplies[0].grams = 2000;
        assert_eq!(total(&op), 98);
        op.config.communities[2].accessible = false;
        assert_eq!(op.plan(0, Policy::Priority)[2], 0);
        op.config.vehicles.clear();
        assert_eq!(total(&op), 0);
        assert_eq!(send(&mut op, 0, Action::Dispatch), Err(422));
    }
    #[test]
    fn validates_catalog_references_and_priorities() {
        let mut config = Scenario::preset(0).unwrap();
        config.communities[0].population = 500;
        let op = Operation::configured(3, config.clone()).unwrap();
        let fair = op.plan(0, Policy::Coverage);
        assert!(op.plan(0, Policy::Priority)[2] > fair[2]);
        assert!(op.plan(0, Policy::PerCapita)[0] > fair[0]);
        config.supplies[1].received[0] = 10001;
        assert_eq!(config.validate(), Err(422));
        config.supplies[1].received[0] = 0;
        config.communities.pop();
        assert_eq!(config.validate(), Err(422));
    }
    #[test]
    fn empty_demand_closed_routes_and_full_reserve_block_dispatch() {
        let mut op = Operation::start(0).unwrap();
        for c in &mut op.config.communities {
            c.accessible = false;
        }
        assert_eq!(op.plan(0, Policy::Equal), [0, 0, 0]);
        op.config.communities[0].accessible = true;
        op.config.reserve = 100;
        assert_eq!(send(&mut op, 0, Action::Dispatch), Err(422));
        op.config.reserve = 0;
        op.resources[0].need[0] = 0;
        op.resources[0].received[0] = 0;
        assert_eq!(op.plan(0, Policy::Coverage), [0, 0, 0]);
        assert_eq!(op.resources[0].stock, 400);
        assert!(op.history.is_empty());
    }
    #[test]
    fn catalog_bounds_and_maximum_priority_keep_ratios_in_range() {
        let mut c = Scenario::preset(0).unwrap();
        let mut site = c.communities[0].clone();
        site.priority = 5;
        site.wait_hours = 720;
        site.population = 100000;
        c.communities = (0..8)
            .map(|i| {
                site.name = format!("Site {i}");
                site.clone()
            })
            .collect();
        let mut s = c.supplies[0].clone();
        s.need = vec![10000; 8];
        s.received = vec![9000; 8];
        s.stock = 10000;
        s.grams = 1;
        c.supplies = (0..10)
            .map(|i| {
                s.name = format!("Supply {i}");
                s.clone()
            })
            .collect();
        let op = Operation::configured(3, c.clone()).unwrap();
        assert_eq!(op.plan(9, Policy::Priority), [1000; 8]);
        site.name = "Extra".into();
        c.communities.push(site);
        for supply in &mut c.supplies {
            supply.need.push(0);
            supply.received.push(0);
        }
        assert_eq!(c.validate(), Err(422));
    }
    #[test]
    fn duplicate_ids_stale_writes_and_invalid_amounts() {
        let mut op = Operation::start(0).unwrap();
        let e = Event {
            id: Uuid::new_v4(),
            revision: 0,
            resource: 0,
            action: Action::Donate { amount: 10 },
        };
        assert_eq!(op.apply(e, 0), Ok(true));
        assert_eq!(op.apply(e, 0), Ok(false));
        assert_eq!(
            op.apply(
                Event {
                    id: Uuid::new_v4(),
                    ..e
                },
                0
            ),
            Err(409)
        );
        assert_eq!(
            op.apply(
                Event {
                    action: Action::Dispatch,
                    ..e
                },
                0
            ),
            Err(409)
        );
        assert_eq!(op.resources[0].stock, 410);
        assert!(
            op.resources[0]
                .apply(Action::Donate { amount: u32::MAX })
                .is_err()
        );
        assert!(
            op.resources[0]
                .apply(Action::Need { site: 3, amount: 1 })
                .is_err()
        );
    }
    #[test]
    fn expiry_boundary_and_fefo_preserve_every_unit() {
        let mut c = Scenario::shelter();
        let day = c.date;
        c.supplies[0].batches.reverse();
        c.reserve = 50;
        let mut op = Operation::configured(3, c).unwrap();
        let a = op.availability(0);
        assert_eq!(
            (a.usable, a.expired, a.short_dated, a.soon, a.undated),
            (65, 10, 15, 35, 10)
        );
        assert_eq!(
            a.picks,
            vec![Batch {
                expires: day.offset(3).unwrap(),
                amount: 32
            }]
        );
        send(&mut op, 0, Action::Dispatch).unwrap();
        assert_eq!(op.history[0].picks, a.picks);
        assert_eq!(op.resources[0].stock, 58);
        assert_eq!(op.resources[0].batches[2].amount, 3);
        assert_eq!(send(&mut op, 0, Action::Advance), Err(422));
        for i in 0..3 {
            if op.resources[0].transit[i] > 0 {
                send(&mut op, 0, Action::Receive { site: i }).unwrap();
            }
        }
        send(&mut op, 0, Action::DiscardExpired).unwrap();
        assert_eq!(op.resources[0].stock, 48);
        assert_eq!(send(&mut op, 0, Action::DiscardExpired), Err(422));
        send(&mut op, 0, Action::Advance).unwrap();
        let a = op.availability(0);
        assert_eq!((a.usable, a.short_dated, a.expired), (33, 15, 0));
        send(&mut op, 0, Action::Advance).unwrap();
        let a = op.availability(0);
        assert_eq!((a.usable, a.short_dated, a.expired), (30, 3, 15));
    }
    #[test]
    fn invalid_dates_and_duplicate_batches_are_rejected() {
        assert!(serde_json::from_str::<Day>(r#""2028-02-29""#).is_ok());
        assert!(serde_json::from_str::<Day>(r#""2027-02-29""#).is_err());
        let mut c = Scenario::shelter();
        c.shelf_days = 0;
        let mut op = Operation::configured(3, c.clone()).unwrap();
        let day = op.day;
        let donate = |expires| Action::DatedDonation { expires, amount: 3 };
        assert_eq!(send(&mut op, 0, donate(day.offset(-1).unwrap())), Err(422));
        send(&mut op, 0, donate(day)).unwrap();
        send(&mut op, 0, donate(day)).unwrap();
        assert_eq!(
            op.availability(0).picks[0],
            Batch {
                expires: day,
                amount: 6
            }
        );
        let extra = c.supplies[0].batches[0];
        c.supplies[0].batches.push(extra);
        assert_eq!(c.validate(), Err(422));
        c.supplies[0].batches.pop();
        c.supplies[0].stock = 10;
        assert_eq!(c.validate(), Err(422));
    }
    #[test]
    fn support_shifts_are_separate_from_freight_and_renew_once_per_day() {
        let mut op = Operation::configured(3, Scenario::shelter()).unwrap();
        let initial = op.config.capacity().teams;
        send(&mut op, 0, Action::Dispatch).unwrap();
        let a = op.availability(1);
        assert_eq!((a.usable, a.people, a.hours), (12, 4, 12));
        assert_eq!(send(&mut op, 1, Action::Donate { amount: 50 }), Err(422));
        send(&mut op, 1, Action::Dispatch).unwrap();
        for i in 0..3 {
            if op.resources[0].transit[i] > 0 {
                send(&mut op, 0, Action::Receive { site: i }).unwrap();
            }
        }
        assert_eq!(send(&mut op, 0, Action::Advance), Err(422));
        for i in 0..3 {
            if op.resources[1].transit[i] > 0 {
                send(&mut op, 1, Action::Receive { site: i }).unwrap();
            }
        }
        assert_eq!(op.availability(1).usable, 0);
        assert_eq!(send(&mut op, 1, Action::Dispatch), Err(422));
        send(&mut op, 1, Action::Advance).unwrap();
        assert_eq!(op.availability(1).usable, 12);
        op.config.teams.last_mut().unwrap().active = false;
        assert_eq!(op.config.capacity().teams, initial);
        assert_eq!(op.availability(1).usable, 0);
        op.config.teams.last_mut().unwrap().active = true;
        op.config.teams.last_mut().unwrap().role = crate::availability::Role::Tutoring;
        assert_eq!(op.availability(1).usable, 0);
        op.config.teams.last_mut().unwrap().role = crate::availability::Role::Companionship;
        op.config.hubs.clear();
        op.config.vehicles.clear();
        op.config.reserve = 100;
        assert_eq!(op.plan(1, Policy::Coverage).iter().sum::<u32>(), 12);
    }
    #[test]
    fn cargo_conserves_batches_after_partial_delivery_and_damage() {
        let mut c = Scenario::preset(4).unwrap();
        let date = c.date.offset(4).unwrap();
        c.supplies[0].batches = vec![Batch {
            expires: date,
            amount: 350,
        }];
        let mut op = Operation::configured(3, c).unwrap();
        assert_eq!(op.plan(0, Policy::Coverage), [250, 10, 140]);
        send(&mut op, 0, Action::Dispatch).unwrap();
        assert_eq!(send(&mut op, 0, Action::Receive { site: 0 }), Err(422));
        assert_eq!(send(&mut op, 0, Action::Donate { amount: 1 }), Err(422));
        send(&mut op, 0, Action::Depart).unwrap();
        assert_eq!(send(&mut op, 0, Action::Depart), Err(422));
        send(
            &mut op,
            0,
            Action::Delay {
                site: 0,
                minutes: 80,
            },
        )
        .unwrap();
        assert_eq!(
            send(
                &mut op,
                0,
                Action::Settle {
                    site: 0,
                    delivered: 250,
                    lost: 1
                }
            ),
            Err(422)
        );
        send(
            &mut op,
            0,
            Action::Settle {
                site: 0,
                delivered: 200,
                lost: 5,
            },
        )
        .unwrap();
        assert_eq!(op.resources[0].stock, 45);
        assert_eq!(
            op.resources[0].batches,
            vec![Batch {
                expires: date,
                amount: 45
            }]
        );
        assert_eq!(op.resources[0].received[0], 300);
        assert_eq!(send(&mut op, 0, Action::Receive { site: 0 }), Err(422));
        for site in [1, 2] {
            send(&mut op, 0, Action::Receive { site }).unwrap();
        }
        assert!(!op.route_busy());
        assert_eq!(
            op.chain.spent,
            op.chain.runs[0].legs.iter().map(|l| l.cents).sum::<u64>()
        );
    }
    #[test]
    fn trip_and_cost_limits_keep_inactive_or_unsuitable_vehicles_out() {
        let mut c = Scenario::preset(4).unwrap();
        c.network.as_mut().unwrap().cold[0] = true;
        let mut op = Operation::configured(3, c).unwrap();
        assert_eq!(op.plan(0, Policy::Coverage)[1], 0);
        for r in &mut op.config.network.as_mut().unwrap().routes {
            r.vehicle = Some(0)
        }
        op.config.vehicles[0].trips = 1;
        assert_eq!(
            op.plan(0, Policy::Coverage)
                .iter()
                .filter(|n| **n > 0)
                .count(),
            1
        );
        op.config.network.as_mut().unwrap().budget_usd = 0;
        assert_eq!(send(&mut op, 0, Action::Dispatch), Err(422));
        assert_eq!(op.resources[0].stock, 400);
    }
    #[test]
    fn procurement_reserves_money_and_space_and_requires_due_date() {
        let mut op = Operation::start(4).unwrap();
        send(
            &mut op,
            0,
            Action::Order {
                vendor: 0,
                amount: 50,
            },
        )
        .unwrap();
        assert_eq!((op.chain.spent, op.inbound(0)), (2250, 50));
        let receive = Action::Restock {
            order: 0,
            expires: None,
        };
        assert_eq!(send(&mut op, 0, receive), Err(422));
        assert_eq!(send(&mut op, 0, Action::Donate { amount: 9600 }), Err(422));
        send(&mut op, 0, Action::Advance).unwrap();
        send(&mut op, 0, receive).unwrap();
        assert_eq!(op.resources[0].stock, 450);
        assert_eq!(send(&mut op, 0, receive), Err(422));
        send(
            &mut op,
            0,
            Action::Order {
                vendor: 0,
                amount: 10,
            },
        )
        .unwrap();
        send(&mut op, 0, Action::CancelOrder { order: 1 }).unwrap();
        assert_eq!((op.chain.spent, op.inbound(0)), (2250, 0));
    }
    #[test]
    fn expired_in_transit_is_not_deliverable() {
        let mut c = Scenario::preset(4).unwrap();
        c.supplies[0].batches = vec![Batch {
            expires: c.date,
            amount: 400,
        }];
        let mut op = Operation::configured(3, c).unwrap();
        send(&mut op, 0, Action::Dispatch).unwrap();
        send(&mut op, 0, Action::Depart).unwrap();
        send(
            &mut op,
            0,
            Action::Delay {
                site: 0,
                minutes: 1440,
            },
        )
        .unwrap();
        assert_eq!(send(&mut op, 0, Action::Receive { site: 0 }), Err(422));
        send(
            &mut op,
            0,
            Action::Settle {
                site: 0,
                delivered: 0,
                lost: 250,
            },
        )
        .unwrap();
        assert_eq!(op.resources[0].stock, 0);
    }
}
