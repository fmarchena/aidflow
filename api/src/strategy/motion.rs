use super::*;

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
pub(super) struct Motion {
    #[serde(default)]
    pub(super) env_out: u64,
    #[serde(default)]
    pub(super) env_return: u64,
    pub(super) legs: Vec<Leg>,
    pub(super) detour: bool,
    pub(super) reverse: bool,
    pub(super) fuel: u32,
    pub(super) rest: u64,
    pub(super) relief: Option<usize>,
    pub(super) due: u64,
    pub(super) handoff: Option<usize>,
    pub(super) breakdown: bool,
    pub(super) blocked: bool,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub(super) struct Leg {
    start: u64,
    end: u64,
    from: u32,
    to: u32,
}
#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Machine {
    pub(super) fuel: u32,
    capacity: u32,
    burn: u32,
    pub(super) odometer: u32,
    due: u32,
    pub(super) ready: u64,
    pub(super) relief: Option<usize>,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Duty {
    pub(super) until: u64,
    pub(super) available: bool,
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Service {
    Refuel,
    Maintenance,
    Breakdown,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Link {
    first: usize,
    second: Mission,
    outcome: String,
    trip: Option<usize>,
}
impl Machine {
    fn new(k: Kind) -> Self {
        let (capacity, burn, due) = match k {
            Kind::Car => (75, 8, 1500),
            Kind::Truck => (360, 28, 2200),
            Kind::Ambulance => (140, 14, 1200),
            Kind::Boat => (760, 44, 1500),
            Kind::Plane => (12500, 200, 8000),
            Kind::Helicopter => (1000, 85, 2500),
            Kind::SmallPlane => (900, 32, 3000),
        };
        Self {
            capacity,
            burn,
            due,
            fuel: capacity,
            odometer: 0,
            ready: 0,
            relief: None,
        }
    }
    pub(super) fn burn(&self, km: u32) -> u32 {
        (km * self.burn).div_ceil(100)
    }
    pub(super) fn can_drive(&self, km: u32) -> bool {
        self.odometer + km <= self.due
    }
}
impl Trip {
    fn initialize(&mut self) {
        if !self.motion.legs.is_empty() {
            return;
        }
        let gap = if self.order.medic.is_some() {
            1800
        } else {
            600
        };
        self.motion.legs = vec![
            Leg {
                start: self.depart,
                end: self.arrive,
                from: 0,
                to: 1000 * self.km,
            },
            Leg {
                start: self.arrive + gap,
                end: self.back,
                from: 1000 * self.km,
                to: 1000 * (self.km + self.return_km),
            },
        ];
        self.motion.due = self.arrive;
    }
    pub(super) fn meters(&self, now: u64) -> u32 {
        let mut current = 0;
        for leg in &self.motion.legs {
            if now <= leg.start {
                break;
            }
            if now >= leg.end {
                current = leg.to;
            } else {
                return leg.from
                    + ((now - leg.start) * u64::from(leg.to - leg.from) / (leg.end - leg.start))
                        as u32;
            }
        }
        current
    }
    // Split at the actual position. Delayed vehicles never jump backwards.
    fn split(&mut self, now: u64) {
        let here = self.meters(now);
        if let Some(i) = self
            .motion
            .legs
            .iter()
            .position(|l| l.start < now && now < l.end)
        {
            let tail = Leg {
                start: now,
                end: self.motion.legs[i].end,
                from: here,
                to: self.motion.legs[i].to,
            };
            self.motion.legs[i].end = now;
            self.motion.legs[i].to = here;
            self.motion.legs.insert(i + 1, tail);
        }
    }
    pub(super) fn stop(&mut self, now: u64, seconds: u64) {
        if seconds == 0 || now >= self.back {
            return;
        }
        self.split(now);
        for l in &mut self.motion.legs {
            if l.start >= now {
                l.start += seconds;
                l.end += seconds
            }
        }
        if self.depart >= now {
            self.depart += seconds
        }
        if self.arrive > now {
            self.arrive += seconds
        }
        self.back += seconds;
        self.delay += seconds;
        self.hold = self.hold.max(now) + seconds;
    }
    pub(super) fn stretch(&mut self, now: u64, extra: u64) {
        self.split(now);
        let end = if self.done { self.back } else { self.arrive };
        if let Some(leg) = self
            .motion
            .legs
            .iter_mut()
            .find(|l| l.end == end && l.start >= now)
        {
            leg.end += extra;
        } else {
            return;
        }
        if self.done {
            self.motion.env_return += extra;
        } else {
            for l in self.motion.legs.iter_mut().filter(|l| l.start >= end) {
                l.start += extra;
                l.end += extra
            }
            self.arrive += extra;
            self.motion.env_out += extra;
        }
        self.delay += extra;
        self.back += extra;
    }
    pub(super) fn bypass(&mut self, now: u64, extra: u32, seconds: u64, inbound: bool) {
        self.split(now);
        for l in &mut self.motion.legs {
            if l.end <= now {
                continue;
            }
            // A stop or mandatory break may already have divided the active leg.
            if (inbound && l.end == self.back) || (!inbound && l.end == self.arrive) {
                l.to += extra * 1000;
                l.end += seconds;
            } else if !inbound && l.start >= self.arrive {
                l.from += extra * 1000;
                l.to += extra * 1000;
                l.start += seconds;
                l.end += seconds;
            }
        }
        if inbound {
            self.return_km += extra;
            self.motion.reverse = true
        } else {
            self.km += extra;
            self.motion.detour = true;
            self.arrive += seconds
        }
        self.back += seconds;
        self.delay += seconds;
    }
}

impl Live {
    pub(super) fn prepare(&mut self) {
        self.care_init();
        for v in &self.fleet[self.machines.len()..] {
            self.machines.push(Machine::new(v.kind))
        }
        self.duty.resize(
            self.people.len(),
            Duty {
                until: 0,
                available: true,
            },
        );
        for t in &mut self.trips {
            t.initialize()
        }
    }
    pub(super) fn in_use(&self, id: usize) -> bool {
        self.trips.iter().any(|t| {
            t.back > self.elapsed
                && (t.order.driver == id
                    || t.order.medic == Some(id)
                    || t.motion.relief == Some(id))
        })
    }
    fn machine_free(&self, id: usize) -> Check<()> {
        let m = self.machines.get(id).ok_or("vehicle")?;
        ensure(m.ready <= self.elapsed, "service")?;
        ensure(
            !self
                .trips
                .iter()
                .any(|j| j.order.vehicle == id && j.back > self.elapsed),
            "busy",
        )
    }
    pub(super) fn relief(&mut self, id: usize, person: Option<usize>) -> Check<()> {
        self.machine_free(id)?;
        let v = &self.fleet[id];
        if let Some(p) = person {
            ensure(v.owner.is_none(), "owner")?;
            self.person(p, v.kind.skill(), v.base, id, 1)?;
        }
        self.machines[id].relief = person;
        Ok(())
    }
    pub(super) fn service(&mut self, id: usize, mode: Service) -> Check<()> {
        let m = self.machines.get(id).ok_or("vehicle")?;
        let (cost, seconds) = match mode {
            Service::Refuel => {
                self.machine_free(id)?;
                ensure(m.capacity > m.fuel, "full")?;
                (u64::from(m.capacity - m.fuel) * 120, 900)
            }
            Service::Maintenance => {
                self.machine_free(id)?;
                (12000, 3600)
            }
            Service::Breakdown => (0, 5400),
        };
        ensure(cost + self.spent <= self.budget, "budget")?;
        let m = &mut self.machines[id];
        let base = self.fleet[id].base;
        match mode {
            Service::Breakdown => {
                ensure(m.ready <= self.elapsed, "service")?;
                if let Some((i, t)) = self
                    .trips
                    .iter_mut()
                    .enumerate()
                    .find(|(_, t)| t.order.vehicle == id && t.back > self.elapsed)
                {
                    ensure(!t.motion.breakdown, "service")?;
                    t.stop(self.elapsed, seconds);
                    t.motion.breakdown = true;
                    self.log("breakdown", base, Some(i), seconds / 60, 0);
                } else {
                    self.log("breakdown", base, None, seconds / 60, 0);
                }
            }
            Service::Maintenance => {
                m.odometer = 0;
                self.log("repair", base, None, seconds / 60, 0);
            }
            Service::Refuel => m.fuel = m.capacity,
        }
        self.machines[id].ready = self.elapsed + seconds;
        self.spent += cost;
        Ok(())
    }
    pub(super) fn equip(&self, t: &mut Trip) -> Check<()> {
        t.initialize();
        let id = t.order.vehicle;
        self.machine_free(id)?;
        let asset = &self.machines[id];
        let v = &self.fleet[id];
        let km = t.km + t.return_km;
        t.motion.relief = asset.relief;
        if let Some(p) = asset.relief {
            ensure(t.order.driver != p, "relief")?;
            self.person(
                p,
                v.kind.skill(),
                v.base,
                id,
                (t.back - t.start).div_ceil(2),
            )?;
        }
        if v.kind.road() && asset.relief.is_none() {
            // Breaks are a scenario parameter, not jurisdictional rules.
            let out = t.arrive - t.depart;
            let ret = t.back - t.motion.legs[1].start;
            for leg in [0usize, 1] {
                let duration = if leg == 0 { out } else { ret };
                for block in 1..=(duration.saturating_sub(1) / 18000) {
                    let offset = if leg == 0 {
                        t.depart
                    } else {
                        t.arrive + if t.order.medic.is_some() { 1800 } else { 600 }
                    };
                    let pause = offset + block * 18000 + (block - 1) * 1800;
                    t.stop(pause, 1800);
                    t.hold = 0;
                    t.motion.rest += 1800;
                }
            }
        }
        t.motion.fuel = asset.burn(km);
        ensure(t.motion.fuel <= asset.fuel, "fuel")?;
        ensure(asset.can_drive(km), "maintenance")?;
        self.check_hazards(t)?;
        self.calibrate(t);
        let duration = t.back - t.start;
        let duty = duration.div_ceil(if asset.relief.is_some() { 2 } else { 1 });
        self.person(t.order.driver, v.kind.skill(), v.base, id, duty)?;
        if let Some(p) = asset.relief {
            self.person(p, v.kind.skill(), v.base, id, duty)?
        }
        if let Some(p) = t.order.medic {
            self.person(p, Skill::Responder, v.base, id, duration)?
        }
        ensure(
            t.lots.iter().all(|l| {
                l.expires
                    .is_none_or(|d| d.distance(self.day_at(t.arrive)) >= i64::from(self.margin))
            }),
            "stock",
        )
    }
    pub(super) fn launch_trip(&mut self, t: Trip) {
        let origin = &mut self.bases[t.order.from];
        for pick in &t.lots {
            let b = origin
                .lots
                .iter_mut()
                .find(|l| l.item == pick.item && l.expires == pick.expires)
                .expect("validated lot");
            b.qty -= pick.qty;
        }
        origin.lots.retain(|l| l.qty > 0);
        self.spent += t.cost;
        let m = &mut self.machines[t.order.vehicle];
        m.fuel -= t.motion.fuel;
        m.odometer += t.km + t.return_km;
        self.trips.push(t)
    }
    pub(super) fn finish_duties(&mut self) {
        for t in self.trips.iter().filter(|t| t.back == self.elapsed) {
            for p in [Some(t.order.driver), t.order.medic, t.motion.relief]
                .into_iter()
                .flatten()
            {
                let seconds = (t.back - t.start).div_ceil(
                    if t.motion.relief.is_some() && t.order.medic != Some(p) {
                        2
                    } else {
                        1
                    },
                );
                let rest = if seconds >= 28800 {
                    8 * 3600
                } else if seconds >= 14400 {
                    1800
                } else {
                    0
                };
                self.duty[p].until = self.duty[p].until.max(t.back + rest);
            }
        }
    }
    pub(super) fn relay(&mut self, a: &Mission, b: &Mission) -> Check<()> {
        ensure(
            a.to == b.from
                && a.from != b.to
                && a.qty > 0
                && a.qty == b.qty
                && a.item == b.item
                && a.medic.is_none(),
            "relay",
        )?;
        self.base(a.to, Node::Hub)?;
        let mut first = self.quote(a)?;
        // Validate everything before charging for the first leg, with an independent forecast.
        let mut simulation = self.clone();
        simulation.launch_trip(first.clone());
        simulation.director = None;
        let id = simulation.trips.len() - 1;
        while !simulation.trips[id].done {
            simulation.advance(simulation.trips[id].arrive);
        }
        ensure(simulation.trips[id].lost == 0, "stock")?;
        simulation.quote(b)?;
        first.motion.handoff = Some(self.links.len());
        self.links.push(Link {
            first: self.trips.len(),
            second: b.clone(),
            trip: None,
            outcome: "waiting".into(),
        });
        self.launch_trip(first);
        Ok(())
    }
    pub(super) fn handoffs(&mut self) {
        for k in 0..self.links.len() {
            let link = &self.links[k];
            let parent = &self.trips[link.first];
            if link.outcome != "waiting" || !parent.done {
                continue;
            }
            let origin = link.second.from;
            let m = link.second.clone();
            let result = if parent.lost > 0 {
                Err("stock")
            } else {
                self.quote(&m)
            };
            match result {
                Ok(mut trip) => {
                    let id = self.trips.len();
                    trip.motion.handoff = Some(k);
                    // Reload the exact batches unloaded by the previous vehicle.
                    trip.lots = parent.lots.clone();
                    if trip.lots.iter().any(|l| {
                        l.expires.is_some_and(|d| {
                            d.distance(self.day_at(trip.arrive)) < i64::from(self.margin)
                        })
                    }) {
                        self.links[k].outcome = "stock".into();
                        self.log("shortage", origin, None, 0, 0);
                        continue;
                    }
                    self.launch_trip(trip);
                    self.links[k].trip = Some(id);
                    self.links[k].outcome = "sent".into();
                    self.log("relay", origin, Some(id), 0, 0)
                }
                Err(reason) => {
                    self.links[k].outcome = reason.into();
                    self.log("shortage", origin, Some(self.links[k].first), 0, 0)
                }
            }
        }
    }
}
