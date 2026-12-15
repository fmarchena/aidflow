//! A bounded forward-search planner. Simulate feasible dispatches against the
//! announced situation and an adverse branch, without mutating the live board.
use super::*;
use std::collections::BTreeSet;

#[derive(Serialize)]
pub(super) struct Advice {
    options: Vec<Proposal>,
    evaluated: usize,
    reasons: BTreeSet<String>,
}
#[derive(Serialize)]
struct Proposal {
    order: Mission,
    eta: u64,
    cost: u64,
    km: u32,
    fuel: u32,
    delay: u64,
    lost: u32,
    risk: u32,
    via: Option<usize>,
    score: u64,
    adverse_eta: u64,
    adverse_lost: u32,
}
impl Live {
    fn forecast_trip(&self, trip: &Trip, adverse: bool) -> Trip {
        let mut future = self.clone();
        future.director = None; // Unknown incidents must not leak into the forecast.
        let id = future.trips.len();
        future.launch_trip(trip.clone());
        if adverse {
            // A deterministic stress branch adds a one-hour interruption halfway there.
            let at = trip.depart + (trip.arrive - trip.depart) / 2;
            future.advance(at);
            if !future.trips[id].done {
                future.trips[id].stop(at, 3600);
            }
        }
        while !future.trips[id].done {
            let eta = future.trips[id].arrive;
            future.advance(eta)
        }
        future.trips.swap_remove(id)
    }
    pub(super) fn advise(&self, request: &Mission) -> Advice {
        let mut answer = Advice {
            options: vec![],
            evaluated: 0,
            reasons: BTreeSet::new(),
        };
        if request.to >= self.bases.len() || request.item >= self.items.len() || request.qty > MAX {
            answer.reasons.insert("amount".into());
            return answer;
        }
        for (vehicle, v) in self.fleet.iter().enumerate() {
            if v.base == request.to {
                continue;
            }
            let mut best: Option<Trip> = None;
            let mut reasons = BTreeSet::new();
            let mut drivers: Vec<usize> = self
                .people
                .iter()
                .enumerate()
                .filter(|(_, p)| p.base == v.base && p.skill == v.kind.skill())
                .map(|(i, _)| i)
                .collect();
            drivers.sort_by_key(|&i| (i != request.driver, self.duty[i].until));
            let responders: Vec<Option<usize>> = if request.medic.is_some() {
                self.people
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.base == v.base && p.skill == Skill::Responder)
                    .map(|(i, _)| Some(i))
                    .collect()
            } else {
                vec![None]
            };
            'crew: for driver in drivers {
                for medic in &responders {
                    let candidate = Mission {
                        from: v.base,
                        vehicle,
                        driver,
                        medic: *medic,
                        ..request.clone()
                    };
                    answer.evaluated += 1;
                    match self.quote(&candidate) {
                        Ok(trip) => {
                            best = Some(trip);
                            break 'crew;
                        }
                        Err(e) => {
                            reasons.insert(e);
                            if !matches!(
                                e,
                                "hours"
                                    | "busy"
                                    | "owner"
                                    | "unavailable"
                                    | "fatigue"
                                    | "relief"
                                    | "crew"
                            ) {
                                break 'crew;
                            }
                        }
                    }
                    if answer.evaluated >= 512 {
                        break 'crew;
                    }
                }
            }
            if let Some(trip) = best {
                let main = self.forecast_trip(&trip, false);
                let stress = self.forecast_trip(&trip, true);
                let eta = main.arrive - self.elapsed;
                let adverse_eta = stress.arrive - self.elapsed;
                let mut risk = 0;
                if stress.lost > 0 || main.lost > 0 {
                    risk += 2
                }
                if main.delay > 0 {
                    risk += 1
                }
                if !main.road && v.kind.road() {
                    risk += 1
                }
                // Minimize scenario penalties: seconds, cost (1 second per dollar),
                // and a one-day penalty per fraction of the shipment lost.
                let loss = (3 * u64::from(main.lost) + u64::from(stress.lost)) * DAY
                    / (4 * u64::from(request.qty.max(1)));
                let score =
                    (3 * eta + adverse_eta) / 4 + main.cost / 100 + loss + u64::from(risk) * 300;
                answer.options.push(Proposal {
                    order: main.order,
                    eta,
                    cost: main.cost,
                    km: main.km,
                    fuel: main.motion.fuel,
                    delay: main.delay,
                    lost: main.lost,
                    risk,
                    score,
                    via: None,
                    adverse_eta,
                    adverse_lost: stress.lost,
                });
            } else {
                if reasons.is_empty() {
                    reasons.insert("crew");
                }
                for reason in reasons {
                    answer.reasons.insert(reason.into());
                }
            }
            if answer.evaluated >= 512 {
                break;
            }
        }
        answer
            .options
            .sort_by_key(|p| (p.score, p.cost, p.order.vehicle));
        // Retain the original truck as a baseline even if it is not in the top five.
        if let Some(index) = answer
            .options
            .iter()
            .position(|p| p.order.vehicle == request.vehicle)
            && index >= 5
        {
            let baseline = answer.options.remove(index);
            answer.options.truncate(4);
            answer.options.push(baseline);
        } else {
            answer.options.truncate(5);
        }

        answer
    }
}
