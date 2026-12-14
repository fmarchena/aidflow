use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Resource {
    pub need: [u32; 3],
    pub received: [u32; 3],
    pub stock: u32,
    pub transit: [u32; 3],
}

#[derive(Serialize, Deserialize)]
pub struct Operation {
    pub scenario: u8,
    pub resources: [Resource; 3],
    pub history: Vec<Record>,
}

#[derive(Serialize, Deserialize)]
pub struct Record {
    pub event: Event,
    pub at: u64,
    pub amounts: [u32; 3],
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
    Donate { amount: u32 },
    Need { site: usize, amount: u32 },
    Dispatch,
    Receive { site: usize },
}

impl Resource {
    fn new(need: [u32; 3], received: [u32; 3], stock: u32) -> Self {
        Self {
            need,
            received,
            stock,
            transit: [0; 3],
        }
    }

    // Allocate one indivisible unit at a time to the lowest covered site.
    // Cross multiplication avoids floating point comparisons. Ties follow site order.
    pub fn plan(&self) -> [u32; 3] {
        let mut units = [0; 3];
        for _ in 0..self.stock {
            let covered = |i: usize| self.received[i] + self.transit[i] + units[i];
            let site = (0..3)
                .filter(|&i| covered(i) < self.need[i])
                .min_by(|&a, &b| (covered(a) * self.need[b]).cmp(&(covered(b) * self.need[a])));
            let Some(i) = site else { break };
            units[i] += 1;
        }
        units
    }

    fn apply(&mut self, action: Action) -> Result<[u32; 3], u16> {
        let mut units = [0; 3];
        match action {
            Action::Donate { amount } if amount > 0 && amount <= 10000 - self.stock => {
                self.stock += amount
            }
            Action::Need { site, amount }
                if site < 3 && amount > 0 && amount <= 10000 - self.need[site] =>
            {
                self.need[site] += amount;
                units[site] = amount;
            }
            Action::Dispatch if self.transit == [0; 3] => {
                units = self.plan();
                if units == [0; 3] {
                    return Err(422);
                }
                self.stock -= units.iter().sum::<u32>();
                self.transit = units;
            }
            Action::Receive { site } if site < 3 && self.transit[site] > 0 => {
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
        let new = Resource::new;
        let resources = match scenario {
            0 => [
                new([500, 300, 200], [100, 200, 0], 400),
                new([90, 140, 70], [30, 55, 20], 90),
                new([75, 45, 80], [40, 10, 5], 75),
            ],
            1 => [
                new([600, 500, 400], [240, 100, 250], 535),
                new([230, 160, 110], [70, 10, 5], 225),
                new([120, 130, 150], [11, 72, 28], 105),
            ],
            2 => [
                new([850, 950, 350], [100, 275, 200], 950),
                new([180, 200, 120], [80, 50, 60], 120),
                new([150, 110, 90], [90, 35, 25], 120),
            ],
            _ => return Err(422),
        };
        Ok(Self {
            scenario,
            resources,
            history: Vec::new(),
        })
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
        let resource = self.resources.get_mut(event.resource).ok_or(422u16)?;
        let amounts = resource.apply(event.action)?;
        self.history.push(Record { event, at, amounts });
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equalizes_coverage_and_separates_shipping_from_receipts() {
        let mut r = Operation::start(0).unwrap().resources[0].clone();
        assert_eq!(r.apply(Action::Dispatch), Ok([250, 10, 140]));
        assert_eq!(r.stock, 0);
        assert_eq!(r.received, [100, 200, 0]);
        assert!(r.apply(Action::Dispatch).is_err());
        for site in 0..3 {
            r.apply(Action::Receive { site }).unwrap();
            assert!(r.apply(Action::Receive { site }).is_err());
        }
        assert_eq!(r.received, [350, 210, 140]);
    }
    #[test]
    fn preserves_supply_under_shortage_and_surplus() {
        for stock in [0, 1, 23, 395, 400, 699, 700, 701, 10000] {
            let mut r = Operation::start(0).unwrap().resources[0].clone();
            r.stock = stock;
            let plan = r.plan();
            assert_eq!(plan.iter().sum::<u32>(), stock.min(700));
            assert!((0..3).all(|i| plan[i] + r.received[i] <= r.need[i]));
        }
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
}
