use crate::operation::Resource;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize, Copy, Clone, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    Coverage,
    Priority,
    PerCapita,
    Equal,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub name: String,
    pub policy: Policy,
    pub reserve: u32,
    pub communities: Vec<Community>,
    pub supplies: Vec<Supply>,
    pub hubs: Vec<Hub>,
    pub vehicles: Vec<Vehicle>,
    pub teams: Vec<Team>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Community {
    pub name: String,
    pub population: u32,
    pub priority: u32,
    pub wait_hours: u32,
    pub accessible: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Supply {
    pub name: String,
    pub unit: String,
    pub grams: u32,
    pub stock: u32,
    pub need: Vec<u32>,
    pub received: Vec<u32>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Hub {
    pub name: String,
    pub kg: u32,
    pub active: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Vehicle {
    pub name: String,
    pub kg: u32,
    pub trips: u32,
    pub active: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Team {
    pub name: String,
    pub people: u32,
    pub kg_per_person: u32,
    pub active: bool,
}

#[derive(Serialize)]
pub struct Capacity {
    pub hubs: u32,
    pub vehicles: u32,
    pub teams: u32,
    pub limit: u32,
}

fn label(text: &str, max: usize) -> bool {
    text.trim() == text
        && text.starts_with(char::is_alphanumeric)
        && text.chars().count() <= max
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || " .()-/".contains(c))
}
fn unique<'a>(names: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = HashSet::new();
    names
        .into_iter()
        .all(|s| label(s, 32) && seen.insert(s.to_lowercase()))
}
impl Scenario {
    pub fn preset(n: u8) -> Result<Self, u16> {
        let (name, values) = match n {
            0 => (
                "Crecida del río",
                [
                    ([500, 300, 200], [100, 200, 0], 400),
                    ([90, 140, 70], [30, 55, 20], 90),
                    ([75, 45, 80], [40, 10, 5], 75),
                ],
            ),
            1 => (
                "Tormenta costera",
                [
                    ([600, 500, 400], [240, 100, 250], 535),
                    ([230, 160, 110], [70, 10, 5], 225),
                    ([120, 130, 150], [11, 72, 28], 105),
                ],
            ),
            2 => (
                "Sequía regional",
                [
                    ([850, 950, 350], [100, 275, 200], 950),
                    ([180, 200, 120], [80, 50, 60], 120),
                    ([150, 110, 90], [90, 35, 25], 120),
                ],
            ),
            _ => return Err(422),
        };
        Ok(Self {
            name: name.into(),
            policy: Policy::Coverage,
            reserve: 0,
            communities: [
                ("El Valle", 125, 2, 12),
                ("Santa Rosa", 75, 1, 4),
                ("Río Claro", 50, 3, 24),
            ]
            .into_iter()
            .map(|(name, population, priority, wait_hours)| Community {
                name: name.into(),
                population,
                priority,
                wait_hours,
                accessible: true,
            })
            .collect(),
            supplies: [
                ("Agua potable", "L", 1000),
                ("Alimentos", "cajas", 5000),
                ("Higiene", "kits", 1500),
            ]
            .into_iter()
            .zip(values)
            .map(|((name, unit, grams), (need, received, stock))| Supply {
                name: name.into(),
                unit: unit.into(),
                grams,
                stock,
                need: need.to_vec(),
                received: received.to_vec(),
            })
            .collect(),
            hubs: vec![Hub {
                name: "Central".into(),
                kg: 1500,
                active: true,
            }],
            vehicles: vec![
                Vehicle {
                    name: "Camión 01".into(),
                    kg: 900,
                    trips: 1,
                    active: true,
                },
                Vehicle {
                    name: "Camioneta 02".into(),
                    kg: 300,
                    trips: 2,
                    active: true,
                },
            ],
            teams: vec![
                Team {
                    name: "Brigada Norte".into(),
                    people: 8,
                    kg_per_person: 125,
                    active: true,
                },
                Team {
                    name: "Brigada Sur".into(),
                    people: 4,
                    kg_per_person: 125,
                    active: true,
                },
            ],
        })
    }
    pub fn validate(&self) -> Result<(), u16> {
        let n = self.communities.len();
        let valid = label(&self.name, 40)
            && self.reserve <= 100
            && (1..=8).contains(&n)
            && (1..=10).contains(&self.supplies.len())
            && self.teams.len() <= 12
            && self.vehicles.len() <= 12
            && self.hubs.len() <= 12
            && unique(self.communities.iter().map(|x| x.name.as_str()))
            && unique(self.supplies.iter().map(|x| x.name.as_str()))
            && unique(self.teams.iter().map(|x| x.name.as_str()))
            && unique(self.hubs.iter().map(|x| x.name.as_str()))
            && unique(self.vehicles.iter().map(|x| x.name.as_str()))
            && self.communities.iter().all(|c| {
                (1..=100000).contains(&c.population)
                    && (1..=5).contains(&c.priority)
                    && c.wait_hours <= 720
            })
            && self.supplies.iter().all(|s| {
                label(&s.unit, 12)
                    && (1..=100000).contains(&s.grams)
                    && s.stock <= 10000
                    && s.need.len() == n
                    && s.received.len() == n
                    && s.need
                        .iter()
                        .zip(&s.received)
                        .all(|(d, r)| *d <= 10000 && r <= d)
            })
            && self.hubs.iter().all(|h| (1..=100000).contains(&h.kg))
            && self
                .vehicles
                .iter()
                .all(|v| (1..=30000).contains(&v.kg) && (1..=20).contains(&v.trips))
            && self
                .teams
                .iter()
                .all(|t| (1..=500).contains(&t.people) && (1..=1000).contains(&t.kg_per_person));
        if valid { Ok(()) } else { Err(422) }
    }
    pub fn capacity(&self) -> Capacity {
        let hubs: u32 = self.hubs.iter().filter(|h| h.active).map(|h| h.kg).sum();
        let vehicles: u32 = self
            .vehicles
            .iter()
            .filter(|v| v.active)
            .map(|v| v.kg * v.trips)
            .sum();
        let teams: u32 = self
            .teams
            .iter()
            .filter(|t| t.active)
            .map(|t| t.kg_per_person * t.people)
            .sum();
        Capacity {
            hubs,
            vehicles,
            teams,
            limit: hubs.min(teams).min(vehicles),
        }
    }
    pub fn plan(&self, r: &Resource, i: usize, policy: Policy) -> Vec<u32> {
        let grams = self.supplies[i].grams;
        let capacity = self.capacity();
        // One item must fit in one vehicle. Each trip carries whole units.
        let trips: u64 = self
            .vehicles
            .iter()
            .filter(|v| v.active)
            .map(|v| u64::from(v.kg * 1000 / grams) * u64::from(v.trips))
            .sum();
        let budget = u64::from(r.stock * (100 - self.reserve) / 100)
            .min(u64::from(capacity.limit) * 1000 / u64::from(grams))
            .min(trips);
        let mut allocations = vec![0; r.need.len()];
        let weights: Vec<u64> = self
            .communities
            .iter()
            .enumerate()
            .map(|(j, c)| {
                u64::from(match policy {
                    Policy::Equal => 1,
                    Policy::Coverage => r.need[j],
                    Policy::Priority => r.need[j] * c.priority * (24 + c.wait_hours),
                    Policy::PerCapita => c.population,
                })
            })
            .collect();
        // Lowest covered share wins the next unit. Ties use the catalog order.
        for _ in 0..budget {
            let covered = |j: usize| r.received[j] + r.transit[j] + allocations[j];
            let score = |j: usize| {
                u64::from(if policy == Policy::Equal {
                    allocations[j]
                } else {
                    covered(j)
                })
            };
            let site = (0..r.need.len())
                .filter(|&j| self.communities[j].accessible && covered(j) < r.need[j])
                .min_by(|&a, &b| (score(a) * weights[b]).cmp(&(score(b) * weights[a])));
            let Some(j) = site else { break };
            allocations[j] += 1;
        }
        allocations
    }
}
