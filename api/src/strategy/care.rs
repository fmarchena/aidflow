//! Aggregate, fictional capacity and electricity constraints for strategy exercises.
//! A transfer reuses the ordinary vehicle trip, including its return and delays.
use super::*;

const HOUR: u64 = 3600;
const OUTAGE_GRACE: u64 = 2 * HOUR;
const GENERATOR_HOUR_CENTS: u64 = 1_000;
const GENERATOR_LIMIT: u64 = 72 * HOUR;

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Care {
    pub(super) centers: Vec<Center>,
    transfers: Vec<Transfer>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Center {
    beds: u32,
    occupied: u32,
    places: u32,
    guests: u32,
    patients: u32,
    displaced: u32,
    until: u64, // Simulation second of grid restoration, or zero when online.
    generator: bool,
    fuel: u64, // Seconds of backup power left. Standby consumes nothing.
    warm: u64,
    pub(super) loss: Vec<u32>,
}

impl Center {
    fn powered(&self) -> bool {
        self.until == 0 || (self.generator && self.fuel > 0)
    }

    fn outage(&mut self, now: u64, hours: u32) {
        if hours == 0 {
            self.until = 0;
            self.warm = 0;
        } else {
            // Extending a failure must not reset the unprotected stock's timer.
            self.until = self.until.max(now + u64::from(hours) * HOUR);
        }
    }

    fn advance(&mut self, from: u64, time: u64) -> bool {
        if self.until == 0 || time <= from {
            return false;
        }
        let duration = time.min(self.until).saturating_sub(from);
        let protected = if self.generator {
            duration.min(self.fuel)
        } else {
            0
        };
        self.fuel -= protected;
        if protected > 0 {
            self.warm = 0;
        }
        self.warm = (self.warm + duration - protected).min(OUTAGE_GRACE);
        let lost = self.warm >= OUTAGE_GRACE;
        if time >= self.until {
            self.until = 0;
            self.warm = 0;
        }
        lost
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Transfer {
    trip: usize,
    admitted: bool,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Capacity {
        base: usize,
        kg: u32,
        beds: u32,
        places: u32,
    },
    Request {
        site: usize,
        patients: u32,
        displaced: u32,
    },
    Shelter {
        site: usize,
        base: usize,
        count: u32,
    },
    Release {
        base: usize,
        beds: u32,
        places: u32,
    },
    Ambulance {
        base: usize,
        site: usize,
        vehicle: usize,
        driver: usize,
        medic: usize,
    },
    Outage {
        base: usize,
        hours: u32,
    },
    Generator {
        base: usize,
        enabled: bool,
    },
    Refuel {
        base: usize,
        hours: u32,
    },
}

impl Live {
    pub(super) fn care_init(&mut self) {
        // Hydrate older snapshots by appending records, never renumbering resources.
        let demo = self.bases.first().is_some_and(|b| b.place == PAN)
            && self.bases.get(1).is_some_and(|b| b.place == SANTIAGO)
            && self.bases.get(2).is_some_and(|b| b.place == DAVID);
        let fresh = self.care.centers.is_empty() && self.revision == 0 && self.trips.is_empty();
        if fresh && demo && !self.items.iter().any(|p| p.cold) {
            let item = self.items.len();
            self.items.push(Item {
                name: "Raciones frías".into(),
                unit: "raciones".into(),
                grams: 500,
                cold: true,
            });
            for b in &mut self.bases {
                b.need.push(if b.kind == Node::Site { 16 } else { 0 });
                b.served.push(0);
            }
            // Capacity includes inbound cargo. Do not overfill custom initial catalogs.
            for base in 0..3 {
                let lot = Lot {
                    item,
                    qty: if base == 0 { 24 } else { 12 },
                    expires: self.date.offset(3),
                };
                if self.space(base, &lot).is_ok() {
                    self.bases[base].credit(lot);
                }
            }
        }
        while self.care.centers.len() < self.bases.len() {
            let i = self.care.centers.len();
            let mut c = Center::default();
            if self.bases[i].kind == Node::Hub {
                c.beds = if i == 0 { 4 } else { 2 };
                c.places = if i == 0 { 24 } else { 12 };
                c.fuel = 4 * HOUR;
            } else if fresh && demo && self.bases[i].place == COLON {
                c.patients = 2;
                c.displaced = 20;
                self.bases[i].aid += c.patients;
            }
            self.care.centers.push(c);
        }
        for c in &mut self.care.centers {
            c.loss.resize(self.items.len(), 0);
        }
    }

    pub(super) fn care_check(&self, base: usize, item: usize, qty: u32) -> Check<()> {
        if qty != 0 && self.items.get(item).ok_or("item")?.cold {
            ensure(
                self.care.centers.get(base).ok_or("base")?.powered(),
                "power",
            )?;
        }
        Ok(())
    }

    // Cargo that was already moving before the outage is charged to its trip,
    // not the warehouse ledger. During grace it goes into suspended storage.
    pub(super) fn care_reject(&self, base: usize, item: usize) -> bool {
        self.items.get(item).is_some_and(|p| p.cold)
            && self
                .care
                .centers
                .get(base)
                .is_some_and(|c| !c.powered() && c.warm >= OUTAGE_GRACE)
    }

    pub(super) fn care_next(&self) -> Option<u64> {
        let now = self.elapsed;
        self.care
            .centers
            .iter()
            .filter(|c| c.until > now)
            .map(|c| {
                if c.generator && c.fuel > 0 {
                    c.until.min(now + c.fuel)
                } else if c.warm < OUTAGE_GRACE {
                    c.until.min(now + OUTAGE_GRACE - c.warm)
                } else {
                    c.until
                }
            })
            .min()
    }

    pub(super) fn care_advance(&mut self, time: u64) {
        if time <= self.elapsed {
            return;
        }
        let day = self.day_at(time);
        for (c, b) in self.care.centers.iter_mut().zip(&mut self.bases) {
            if !c.advance(self.elapsed, time) {
                continue;
            }
            b.lots.retain(|l| {
                // A previously expired lot stays in the expiry ledger.
                if self.items[l.item].cold && l.expires.is_none_or(|d| d >= day) {
                    c.loss[l.item] += l.qty;
                    false
                } else {
                    true
                }
            });
        }
        for transfer in &mut self.care.transfers {
            let trip = &self.trips[transfer.trip];
            if !transfer.admitted && trip.back <= time {
                self.care.centers[trip.order.from].occupied += 1;
                transfer.admitted = true;
            }
        }
    }

    pub(super) fn care_disaster(&mut self, base: usize, severity: u32, hours: u32) {
        let Some(b) = self.bases.get_mut(base) else {
            return;
        };
        let c = &mut self.care.centers[base];
        let level = severity.min(5);
        if b.kind == Node::Hub {
            c.outage(self.elapsed, hours.min(168));
        } else {
            c.patients += level;
            b.aid += level;
            c.displaced += level * 8;
        }
    }

    fn reserved_beds(&self, base: usize) -> u32 {
        self.care
            .transfers
            .iter()
            .filter(|x| !x.admitted && self.trips[x.trip].order.from == base)
            .count() as u32
    }

    fn ambulance(
        &mut self,
        base: usize,
        site: usize,
        vehicle: usize,
        driver: usize,
        medic: usize,
    ) -> Check<()> {
        self.base(base, Node::Hub)?;
        let b = self.base(site, Node::Site)?;
        let center = &self.care.centers[base];
        ensure(
            center.occupied + self.reserved_beds(base) < center.beds,
            "beds",
        )?;
        ensure(self.care.centers[site].patients > 0, "patients")?;
        ensure(
            self.fleet
                .get(vehicle)
                .is_some_and(|v| v.kind == Kind::Ambulance && v.base == base),
            "ambulance",
        )?;
        // If an earlier visit already covered first aid, add just the escort
        // needed by this trip. Failed quotes leave no new request behind.
        let previous = b.aid;
        let incoming = self
            .trips
            .iter()
            .filter(|j| !j.done && j.order.to == site && j.order.medic.is_some())
            .count() as u32;
        self.bases[site].aid = previous.max(b.treated + incoming + 1);
        let quoted = self.quote(&Mission {
            from: base,
            to: site,
            vehicle,
            driver,
            medic: Some(medic),
            item: 0,
            qty: 0,
        });
        let trip = match quoted {
            Ok(trip) => trip,
            Err(error) => {
                self.bases[site].aid = previous;
                return Err(error);
            }
        };
        let id = self.trips.len();
        self.launch_trip(trip);
        self.care.centers[site].patients -= 1;
        self.care.transfers.push(Transfer {
            trip: id,
            admitted: false,
        });
        Ok(())
    }

    pub(super) fn care_action(&mut self, action: &Action) -> Check<()> {
        use Action::*;
        match *action {
            Request {
                site,
                patients,
                displaced,
            } => {
                self.base(site, Node::Site)?;
                let c = &mut self.care.centers[site];
                ensure(
                    patients <= 100
                        && displaced <= 10000
                        && patients + displaced > 0
                        && c.patients + patients <= MAX
                        && c.displaced + displaced <= MAX,
                    "care",
                )?;
                c.patients += patients;
                c.displaced += displaced;
                self.bases[site].aid += patients;
            }
            Ambulance {
                base,
                site,
                vehicle,
                driver,
                medic,
            } => self.ambulance(base, site, vehicle, driver, medic)?,
            Capacity {
                base,
                kg,
                beds,
                places,
            } => {
                self.base(base, Node::Hub)?;
                ensure(
                    (1..=1_000_000).contains(&kg) && beds <= 10000 && places <= MAX,
                    "care",
                )?;
                let c = &self.care.centers[base];
                ensure(beds >= c.occupied + self.reserved_beds(base), "beds")?;
                ensure(places >= c.guests, "shelter")?;
                let old = self.bases[base].kg;
                self.bases[base].kg = kg;
                if let Err(error) = self.space(
                    base,
                    &Lot {
                        item: 0,
                        qty: 0,
                        expires: None,
                    },
                ) {
                    self.bases[base].kg = old;
                    return Err(error);
                }
                let c = &mut self.care.centers[base];
                c.beds = beds;
                c.places = places;
            }
            Shelter { base, site, count } => {
                self.base(base, Node::Hub)?;
                self.base(site, Node::Site)?;
                let c = &self.care.centers[base];
                ensure(
                    count > 0
                        && count <= c.places - c.guests
                        && count <= self.care.centers[site].displaced,
                    "shelter",
                )?;
                self.care.centers[site].displaced -= count;
                self.care.centers[base].guests += count;
            }
            Release { base, beds, places } => {
                self.base(base, Node::Hub)?;
                let c = &mut self.care.centers[base];
                ensure(
                    beds <= c.occupied && places <= c.guests && beds + places > 0,
                    "care",
                )?;
                c.occupied -= beds;
                c.guests -= places;
            }
            Outage { base, hours } => {
                self.base(base, Node::Hub)?;
                ensure(hours <= 168, "care")?;
                self.care.centers[base].outage(self.elapsed, hours);
            }
            Generator { base, enabled } => {
                self.base(base, Node::Hub)?;
                let c = &mut self.care.centers[base];
                ensure(!enabled || c.fuel > 0, "power")?;
                c.generator = enabled;
            }
            Refuel { base, hours } => {
                self.base(base, Node::Hub)?;
                let c = &mut self.care.centers[base];
                let seconds = u64::from(hours) * HOUR;
                ensure(
                    (1..=72).contains(&hours) && c.fuel + seconds <= GENERATOR_LIMIT,
                    "power",
                )?;
                let cost = GENERATOR_HOUR_CENTS * u64::from(hours);
                ensure(cost <= self.budget.saturating_sub(self.spent), "budget")?;
                self.spent += cost;
                c.fuel += seconds;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Live {
        let mut s = Live::seed(&Operation::start(4).unwrap(), 1000);
        s.care_init();
        s
    }
    fn pickup(s: &Live) -> Action {
        let vehicle = s
            .fleet
            .iter()
            .position(|v| v.kind == Kind::Ambulance && v.base == 0)
            .unwrap();
        let driver = s
            .people
            .iter()
            .position(|p| p.base == 0 && p.skill == Skill::Driver)
            .unwrap();
        let medic = s
            .people
            .iter()
            .position(|p| p.base == 0 && p.skill == Skill::Responder)
            .unwrap();
        Action::Ambulance {
            base: 0,
            site: 3,
            vehicle,
            driver,
            medic,
        }
    }
    fn beds(n: u32) -> Action {
        Action::Capacity {
            base: 0,
            kg: 10000,
            beds: n,
            places: 24,
        }
    }
    fn cold(s: &Live) -> usize {
        s.items.iter().position(|p| p.cold).unwrap()
    }

    #[test]
    fn ambulance_holds_bed_until_real_return_and_admits_once() {
        let mut s = demo();
        s.care_action(&beds(1)).unwrap();
        let action = pickup(&s);
        s.care_action(&action).unwrap();
        assert_eq!(s.reserved_beds(0), 1);
        assert_eq!(s.care_action(&beds(0)), Err("beds"));
        assert_eq!(s.care_action(&action), Err("beds"));
        assert_eq!(s.care.centers[3].patients, 1);
        assert_eq!(s.spent, s.trips[0].cost);
        let old = s.trips[0].back;
        s.apply(&Command::Delay {
            trip: 0,
            minutes: 30,
        })
        .unwrap();
        let end = s.trips[0].back;
        assert!(end > old);
        s.advance(s.trips[0].arrive);
        assert_eq!(s.bases[3].treated, 1);
        assert_eq!(s.care.centers[0].occupied, 0);
        s.advance(end - 1);
        assert_eq!(s.reserved_beds(0), 1);
        s.advance(end);
        s.advance(end + 10);
        assert_eq!(s.care.centers[0].occupied, 1);
        assert_eq!(s.reserved_beds(0), 0);
        assert_eq!(s.care_action(&beds(0)), Err("beds"));
        s.care_action(&Action::Release {
            base: 0,
            beds: 1,
            places: 0,
        })
        .unwrap();
        s.care_action(&beds(0)).unwrap();
    }

    #[test]
    fn escort_request_rolls_back_on_failed_quote() {
        let mut s = demo();
        s.bases[3].treated = s.bases[3].aid;
        let previous = s.bases[3].aid;
        let action = pickup(&s);
        s.budget = 0;
        assert_eq!(s.care_action(&action), Err("budget"));
        assert_eq!(s.care.centers[3].patients, 2);
        assert_eq!(s.bases[3].aid, previous);
        assert!(s.care.transfers.is_empty());
        assert!(s.trips.is_empty());
        s.budget = 1_000_000;
        s.care_action(&action).unwrap();
        assert_eq!(s.bases[3].aid, previous + 1);
        assert_eq!(s.care.centers[3].patients, 1);
    }

    #[test]
    fn demand_limits_and_independent_hub_capacity() {
        let mut s = demo();
        s.care_action(&Action::Request {
            site: 4,
            patients: 1,
            displaced: 16,
        })
        .unwrap();
        let intake = |count| Action::Shelter {
            site: 4,
            base: 1,
            count,
        };
        assert_eq!(s.care_action(&intake(13)), Err("shelter"));
        s.care_action(&intake(12)).unwrap();
        assert_eq!(s.care.centers[4].displaced, 4);
        assert_eq!(s.care.centers[1].guests, 12);
        assert_eq!(s.care.centers[0].guests, 0);
        assert_eq!(
            s.care_action(&Action::Capacity {
                base: 1,
                kg: 10000,
                beds: 8,
                places: 8
            }),
            Err("shelter")
        );
        assert_eq!(
            s.care_action(&Action::Capacity {
                base: 1,
                kg: 1,
                beds: 8,
                places: 20
            }),
            Err("space")
        );
        assert_eq!(s.bases[1].kg, 10000);
        assert_eq!(
            s.care_action(&Action::Request {
                site: 4,
                patients: u32::MAX,
                displaced: 1
            }),
            Err("care")
        );
        assert_eq!(
            s.care_action(&Action::Request {
                site: 99,
                patients: 1,
                displaced: 0
            }),
            Err("base")
        );
        s.care_action(&Action::Release {
            base: 1,
            beds: 0,
            places: 5,
        })
        .unwrap();
        s.care_action(&intake(4)).unwrap();
        assert_eq!(s.care.centers[1].guests, 11);
        assert_eq!(s.care.centers[4].displaced, 0);
    }

    #[test]
    fn generator_has_finite_autonomy_and_cold_losses_are_local() {
        let mut s = demo();
        let item = cold(&s);
        let start = s.elapsed;
        let initial = s.care.centers[0].fuel;
        s.care_action(&Action::Generator {
            base: 0,
            enabled: true,
        })
        .unwrap();
        s.advance(start + HOUR);
        assert_eq!(s.care.centers[0].fuel, initial);
        s.care_disaster(0, 2, 8);
        let flat = s.elapsed + initial;
        assert_eq!(s.care_next(), Some(flat));
        s.advance(flat - 1);
        assert!(s.care_check(0, item, 1).is_ok());
        s.advance(flat);
        assert_eq!(s.care_check(0, item, 1), Err("power"));
        assert!(s.care_check(0, 0, 1).is_ok());
        assert_eq!(s.care_next(), Some(flat + OUTAGE_GRACE));
        s.advance(flat + OUTAGE_GRACE - 1);
        assert_eq!(s.care.centers[0].loss[item], 0);
        s.advance(flat + OUTAGE_GRACE);
        assert_eq!(s.care.centers[0].loss[item], 24);
        assert!(s.care_reject(0, item));
        assert!(!s.care_reject(0, 0));
        assert!(!s.care_reject(1, item));
        s.advance(flat + 8 * HOUR);
        assert_eq!(s.care.centers[0].loss[item], 24);
        assert!(s.care_check(0, item, 1).is_ok());
        assert!(
            s.bases[1]
                .lots
                .iter()
                .any(|l| l.item == item && l.qty == 12)
        );
        assert!(!s.bases[0].lots.iter().any(|l| l.item == item));
    }

    #[test]
    fn expired_and_heat_damaged_stock_are_not_double_counted() {
        let mut s = demo();
        let item = cold(&s);
        s.bases[0].credit(Lot {
            item,
            qty: 4,
            expires: s.date.offset(-1),
        });
        s.care_action(&Action::Outage { base: 0, hours: 6 })
            .unwrap();
        s.advance(s.elapsed + OUTAGE_GRACE);
        assert_eq!(s.care.centers[0].loss[item], 24);
        assert_eq!(
            s.bases[0]
                .lots
                .iter()
                .filter(|lot| lot.item == item)
                .map(|lot| lot.qty)
                .sum::<u32>(),
            4
        );
    }

    #[test]
    fn blackout_blocks_new_cargo_and_accounts_for_existing_arrivals_once() {
        let mut s = demo();
        let item = cold(&s);
        let m = Mission {
            from: 0,
            to: 1,
            vehicle: 0,
            driver: 0,
            medic: None,
            item,
            qty: 6,
        };
        let cut = Action::Outage { base: 1, hours: 8 };
        s.care_action(&cut).unwrap();
        assert_eq!(s.quote(&m).unwrap_err(), "power");
        assert_eq!(
            s.donation(
                1,
                &Lot {
                    item,
                    qty: 1,
                    expires: None
                }
            ),
            Err("power")
        );
        s.care_action(&Action::Outage { base: 1, hours: 0 })
            .unwrap();
        s.apply(&Command::Dispatch { order: m }).unwrap();
        s.care_action(&cut).unwrap();
        assert_eq!(
            s.care_action(&Action::Capacity {
                base: 1,
                beds: 5,
                places: 5,
                kg: 1
            }),
            Err("space")
        );
        let arrival = s.trips[0].arrive;
        assert!(arrival > s.elapsed + OUTAGE_GRACE);
        s.advance(arrival);
        assert_eq!(s.trips[0].lost, 6);
        assert_eq!(s.care.centers[1].loss[item], 12);
        s.advance(arrival + DAY);
        assert_eq!(s.care.centers[1].loss[item], 12);
        assert!(!s.bases[1].lots.iter().any(|l| l.item == item));
    }

    #[test]
    fn community_requests_and_zero_capacity_use_separate_ledgers() {
        let mut s = demo();
        let original = s.bases[4].aid;
        s.care_disaster(4, 2, 6);
        assert_eq!(s.bases[4].aid, original + 2);
        assert_eq!(s.care.centers[4].patients, 2);
        assert_eq!(s.care.centers[4].displaced, 16);
        s.care_action(&beds(0)).unwrap();
        s.care_action(&Action::Shelter {
            base: 0,
            site: 4,
            count: 16,
        })
        .unwrap();
        assert_eq!(s.care_action(&pickup(&s)), Err("beds"));
        assert_eq!(s.care.centers[4].patients, 2);
        assert_eq!(s.care.centers[4].displaced, 0);
        assert_eq!(s.care.centers[0].guests, 16);
    }

    #[test]
    fn restored_power_and_saved_snapshot_keep_stock_and_fuel() {
        let mut s = demo();
        let item = cold(&s);
        s.care_action(&Action::Outage { base: 0, hours: 6 })
            .unwrap();
        s.advance(s.elapsed + HOUR);
        let backup = Action::Refuel { base: 0, hours: 2 };
        let budget = s.budget;
        s.budget = 0;
        assert_eq!(s.care_action(&backup), Err("budget"));
        assert_eq!(s.care.centers[0].fuel, 4 * HOUR);
        s.budget = budget;
        s.care_action(&backup).unwrap();
        assert_eq!(s.spent, 2000);
        s.care_action(&Action::Generator {
            base: 0,
            enabled: true,
        })
        .unwrap();
        let mut restored: Live = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        restored.care_init();
        assert_eq!(restored.items.len(), s.items.len());
        restored.advance(s.elapsed + 8 * HOUR);
        assert_eq!(restored.care.centers[0].fuel, HOUR);
        assert_eq!(restored.care.centers[0].loss[item], 0);
        assert!(
            restored.bases[0]
                .lots
                .iter()
                .any(|l| l.item == item && l.qty == 24)
        );
    }
}
