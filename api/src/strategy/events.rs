//! Simulation boundaries are deterministic. Reading once or stepping through
//! each change produces the same bookings, arrival order and inventory.
use super::*;

#[derive(Serialize, Deserialize, PartialEq, Clone, Copy, Debug)]
#[serde(rename_all = "snake_case")]
pub(super) enum KindOfEvent {
    Flood,
    Hurricane,
    Quake,
    Wildfire,
    Bridge,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Hazard {
    pub(super) kind: KindOfEvent,
    pub(super) base: usize,
    pub(super) start: u64,
    end: u64,
    severity: u32,
    pub(super) stage: u8,
    via: Option<usize>,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Bulletin {
    at: u64,
    code: String,
    base: usize,
    trip: Option<usize>,
    minutes: u64,
    km: u32,
}
#[derive(Deserialize)]
struct Bypass {
    extra: u32,
    cut: u32,
    fork: u32,
}
fn detour(a: u32, b: u32) -> Option<&'static Bypass> {
    static DATA: OnceLock<HashMap<String, Bypass>> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../detours.json")).expect("bypass data"))
        .get(&format!("{a}-{b}"))
}
impl Hazard {
    fn recovery(&self) -> u64 {
        self.start + (self.end - self.start) * 3 / 4
    }
    fn next(&self) -> Option<u64> {
        match self.stage {
            0 => Some(self.start),
            1 => Some(self.recovery()),
            2 => Some(self.end),
            _ => None,
        }
    }
    fn touches(&self, m: &Mission) -> bool {
        (m.from == self.base || m.to == self.base)
            && self.via.is_none_or(|b| b == m.from || b == m.to)
    }
}
impl Live {
    pub(super) fn log(
        &mut self,
        code: &str,
        base: usize,
        trip: Option<usize>,
        minutes: u64,
        km: u32,
    ) {
        if self.bulletins.len() >= 160 {
            self.bulletins.remove(0);
        }
        self.bulletins.push(Bulletin {
            at: self.elapsed,
            code: code.into(),
            base,
            trip,
            minutes,
            km,
        })
    }
    pub(super) fn milestone(&self) -> Option<u64> {
        self.hazards
            .iter()
            .filter_map(Hazard::next)
            .chain(
                self.trips
                    .iter()
                    .filter(|t| !t.motion.blocked)
                    .flat_map(|t| [t.arrive, t.back]),
            )
            .chain(self.machines.iter().map(|m| m.ready))
            .chain(self.care_next())
            .chain(self.relief_next())
            .chain(self.director.as_ref().map(|d| d.next))
            .filter(|&n| n > self.elapsed)
            .min()
    }
    pub(super) fn schedule(
        &mut self,
        kind: KindOfEvent,
        base: usize,
        severity: u32,
        after: u32,
        hours: u32,
        via: Option<usize>,
    ) -> Check<()> {
        ensure(
            self.hazards.len() < 48
                && base < self.bases.len()
                && (1..=3).contains(&severity)
                && after <= 10080
                && (1..=168).contains(&hours),
            "hazard",
        )?;
        ensure(
            if kind == KindOfEvent::Bridge {
                via.is_some_and(|i| i < self.bases.len() && i != base)
            } else {
                via.is_none()
            },
            "hazard",
        )?;
        let start = self.elapsed + u64::from(after) * 60;
        self.hazards.push(Hazard {
            kind,
            base,
            severity,
            start,
            end: start + u64::from(hours) * 3600,
            stage: 0,
            via,
        });
        if after > 0 {
            self.log("warning", base, None, u64::from(after), 0)
        } else {
            self.evolve()
        }
        Ok(())
    }
    pub(super) fn exercise(&mut self, base: usize, after: u32) -> Check<()> {
        ensure(
            self.hazards.len() <= 44 && after <= 4320 && base < self.bases.len(),
            "hazard",
        )?;
        let second = self
            .bases
            .iter()
            .enumerate()
            .filter(|(i, b)| *i != base && b.kind == Node::Hub)
            .min_by(|(_, a), (_, b)| {
                distance(a.place, self.bases[base].place)
                    .total_cmp(&distance(b.place, self.bases[base].place))
            })
            .map(|(i, _)| i)
            .ok_or("base")?;
        self.schedule(KindOfEvent::Hurricane, base, 3, after, 10, None)?;
        self.schedule(KindOfEvent::Flood, second, 2, after + 45, 9, None)?;
        self.schedule(KindOfEvent::Bridge, base, 3, after + 75, 8, Some(second))?;
        self.schedule(KindOfEvent::Flood, base, 2, after + 120, 12, None)
    }
    pub(super) fn advance(&mut self, time: u64) {
        while self.elapsed < time {
            let stop = self.milestone().map_or(time, |n| time.min(n));
            for t in self.trips.iter_mut().filter(|t| t.motion.blocked) {
                t.stop(self.elapsed, stop - self.elapsed)
            }
            self.care_advance(stop);
            self.clear_holds();
            self.elapsed = stop;
            self.deliver();
            self.relief_tick();
            self.finish_duties();
            self.surprise();
            self.evolve();
            self.handoffs();
        }
        self.next_event = self.milestone();
    }
    fn evolve(&mut self) {
        for i in 0..self.hazards.len() {
            let h = &mut self.hazards[i];
            if h.next().is_none_or(|t| t > self.elapsed) {
                continue;
            }
            h.stage += 1;
            let event = h.clone();
            let base = event.base;
            let code = match event.stage {
                1 => "impact",
                2 => "recovery",
                _ => "clear",
            };
            self.log(
                code,
                base,
                None,
                event
                    .next()
                    .unwrap_or(self.elapsed)
                    .saturating_sub(self.elapsed)
                    / 60,
                0,
            );
            if event.stage != 1 {
                continue;
            }
            if event.kind != KindOfEvent::Bridge {
                self.care_disaster(
                    base,
                    event.severity,
                    ((event.end - event.start) / 3600) as u32,
                );
                let b = &mut self.bases[base];
                if b.kind == Node::Hub {
                    self.log("outage", base, None, (event.end - event.start) / 60, 0);
                } else {
                    // Scale existing supply needs. Do not invent water demand for custom units.
                    for (n, p) in b.need.iter_mut().zip(&self.items) {
                        if *n > 0 {
                            let add = (*n * event.severity).div_ceil(10);
                            *n = (*n + add).min(MAX)
                        } else if p.name == "Botiquines" {
                            *n = event.severity
                        }
                    }
                }
            }
            for k in 0..self.trips.len() {
                self.reroute(k, &event);
            }
        }
    }
    // Check the return leg once when the cargo is discharged. Existing storms
    // are already included in the outbound calculation; a bridge may still be closed.
    pub(super) fn check_return(&mut self, k: usize) {
        for i in 0..self.hazards.len() {
            let event = &self.hazards[i];
            if event.stage == 1
                && event.kind == KindOfEvent::Bridge
                && event.recovery() > self.elapsed
            {
                self.reroute(k, &event.clone());
            }
        }
    }
    fn reroute(&mut self, k: usize, event: &Hazard) {
        let base = event.base;
        let t = &self.trips[k];
        if t.back <= self.elapsed || !event.touches(&t.order) {
            return;
        }
        let mut trip = t.clone();
        let previous = trip.clone();
        self.disrupt(&mut trip, event, true);
        let change = trip.delay - previous.delay;
        if change == 0 {
            return;
        }
        let km = (trip.km + trip.return_km) - (previous.km + previous.return_km);
        let machine = &mut self.machines[trip.order.vehicle];
        machine.fuel -= trip.motion.fuel - previous.motion.fuel;
        machine.odometer += km;
        self.spent += trip.cost - previous.cost;
        self.log(
            if km == 0 { "wait" } else { "reroute" },
            base,
            Some(k),
            change.div_ceil(60),
            km,
        );
        if trip.back - trip.start > u64::from(self.people[trip.order.driver].hours) * 3600
            && trip.motion.relief.is_none()
        {
            self.log("fatigue", base, Some(k), 0, 0)
        }
        self.trips[k] = trip;
    }
    // One local road disruption per corridor. New routes and moving vehicles
    // use identical constraints. Re-evaluate at event onset, not per HTTP poll.
    fn disrupt(&self, t: &mut Trip, event: &Hazard, active: bool) {
        let now = self.elapsed;
        let m = &t.order;
        let kind = self.fleet[m.vehicle].kind;
        let road = kind.road();
        use KindOfEvent::*;
        let affected = match event.kind {
            Bridge => road,
            Flood => road || kind == Kind::Boat,
            Hurricane => true,
            Quake => true,
            Wildfire => kind != Kind::Boat,
        };
        if !affected || !event.touches(m) || t.back <= now {
            return;
        }
        let remaining = event.recovery().saturating_sub(now);
        if remaining == 0 {
            return;
        }
        let incoming = t.done;
        let (from, to, km) = if incoming {
            (m.to, m.from, t.return_km)
        } else {
            (m.from, m.to, t.km)
        };
        let meters = t
            .meters(now)
            .saturating_sub(if incoming { t.km * 1000 } else { 0 });
        let until = if incoming { t.back } else { t.arrive };
        let hard = event.kind == Bridge
            || event.severity == 3
            || (event.severity >= 2 && matches!(event.kind, Flood | Quake | Hurricane));
        if road && hard {
            let existing = if incoming {
                t.motion.reverse
            } else {
                t.motion.detour
            };
            let alt = detour(self.bases[from].place, self.bases[to].place);
            let at = alt.map_or(7000, |x| x.cut);
            if existing && event.kind == Bridge {
                return;
            }
            let total = u64::from(km) * 1000;
            let cut = total * u64::from(at) / 10000;
            if event.kind == Bridge && u64::from(meters) >= cut {
                return;
            }
            let speed = u64::from(self.fleet[m.vehicle].speed);
            let seconds_to_cut = (cut.saturating_sub(u64::from(meters)) * 36).div_ceil(speed * 10);
            let departure = if incoming {
                t.arrive + if t.order.medic.is_some() { 1800 } else { 600 }
            } else {
                t.depart
            };
            let reach = now.max(t.hold).max(departure) + seconds_to_cut;
            if event.kind == Bridge && reach >= event.recovery() {
                return;
            }
            let wait = event.recovery().saturating_sub(if event.kind == Bridge {
                reach
            } else {
                now.max(t.hold)
            });
            if let Some(alt) = alt
                && !existing
                && u64::from(meters) * 10000 < total * u64::from(alt.fork)
            {
                let seconds = (u64::from(alt.extra) * 3600).div_ceil(speed);
                let cost = u64::from(alt.extra) * u64::from(self.fleet[m.vehicle].cents);
                let vehicle = &self.machines[m.vehicle];
                let fuel = vehicle.burn(t.km + t.return_km + alt.extra);
                let reserved = if active { t.motion.fuel } else { 0 };
                let reserved_cost = if active { 0 } else { t.cost };
                if seconds < wait
                    && fuel <= vehicle.fuel + reserved
                    && cost + reserved_cost <= self.budget - self.spent
                    && vehicle.can_drive(if active {
                        alt.extra
                    } else {
                        t.km + t.return_km + alt.extra
                    })
                {
                    t.motion.fuel = fuel;
                    t.cost += cost;
                    t.bypass(now, alt.extra, seconds, incoming);
                    return;
                }
            }
            if event.kind == Bridge {
                // Halt just before the closure instead of adding an artificial detour.
                let halt = reach.min(until - 1);
                t.stop(halt, wait);
                if halt > now {
                    t.hold = t.hold.min(now)
                }
            } else {
                t.stop(now, wait)
            }
        } else {
            let exposure = (until - now).min(remaining);
            let seconds = if hard && matches!(event.kind, Hurricane | Wildfire) {
                event.recovery().saturating_sub(t.hold.max(now))
            } else {
                (exposure * u64::from(event.severity)).div_ceil(4)
            };
            t.stop(now, seconds)
        }
    }
    pub(super) fn check_hazards(&self, t: &mut Trip) -> Check<()> {
        for h in &self.hazards {
            if h.stage == 1 {
                self.disrupt(t, h, false)
            }
            if h.stage == 2 && h.touches(&t.order) && h.kind != KindOfEvent::Bridge {
                t.stop(self.elapsed, (h.end - self.elapsed).min(600))
            }
        }
        ensure(t.back - t.start <= DAY * 2, "hours")
    }
    pub(super) fn access_changed(&mut self, base: usize) {
        for i in 0..self.trips.len() {
            let t = &mut self.trips[i];
            let m = &t.order;
            if t.back <= self.elapsed || !(m.from == base || m.to == base) {
                continue;
            }
            let a = &self.bases[m.from];
            let b = &self.bases[m.to];
            let blocked = match self.fleet[m.vehicle].kind {
                Kind::Boat => !(a.dock && b.dock),
                Kind::SmallPlane | Kind::Plane => !(a.strip && b.strip),
                Kind::Helicopter => false,
                _ => a.blocked || b.blocked,
            };
            if t.motion.blocked != blocked {
                t.motion.blocked = blocked;
                if blocked {
                    t.hold = t.hold.max(self.elapsed)
                }
                self.log(if blocked { "wait" } else { "clear" }, base, Some(i), 0, 0);
            }
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Director {
    next: u64,
    seed: u32,
    remaining: u32,
}
impl Live {
    pub(super) fn direct(&mut self, seed: u32, count: u32) -> Check<()> {
        ensure(
            count <= 12 && self.hazards.len() + count as usize <= 48,
            "hazard",
        )?;
        self.director = (count > 0).then_some(Director {
            next: self.elapsed + 900,
            seed,
            remaining: count,
        });
        Ok(())
    }
    fn surprise(&mut self) {
        if self.director.as_ref().is_none_or(|d| d.next > self.elapsed) {
            return;
        }
        let mut d = self.director.take().expect("scheduled incident");
        if self.hazards.len() >= 48 {
            return;
        }
        // Deterministic for replays and all observers. The first incident involves
        // a live corridor whenever possible, later ones may affect any location.
        d.seed = d.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let roll = d.seed as usize;
        let trips = self
            .trips
            .iter()
            .filter(|t| t.back > self.elapsed && !t.motion.blocked)
            .collect::<Vec<_>>();
        let selected = trips.get((roll >> 9) % trips.len().max(1));
        let base = selected.map_or((roll >> 12) % self.bases.len(), |t| t.order.to);
        use KindOfEvent::*;
        let mut kind = [Flood, Hurricane, Quake, Wildfire][(roll >> 15) % 4];
        let mut via = None;
        if let Some(t) = selected
            && self.fleet[t.order.vehicle].kind.road()
            && roll.is_multiple_of(3)
        {
            kind = Bridge;
            via = Some(t.order.from);
        }
        d.remaining -= 1;
        if d.remaining > 0 {
            d.next = self.elapsed + 60 * (40 + u64::from(d.seed % 111));
            self.director = Some(d);
        }
        self.hazards.push(Hazard {
            kind,
            base,
            via,
            start: self.elapsed,
            end: self.elapsed + 3600 * (2 + ((roll >> 5) % 9) as u64),
            severity: 1 + ((roll >> 16) % 3) as u32,
            stage: 0,
        });
    }
}
