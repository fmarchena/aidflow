//! Exercise-only assumptions. All durations in the panel are minutes.
use super::*;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Window {
    open: u32,
    close: u32,
    unload: u32,
    cold_kg: u32,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Protection {
    vehicle: usize,
    passive: bool,
    autonomy: u32,
    reserve: u32,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub(super) struct Thermal {
    setup: Protection,
    unload: u32,
    held: bool,
    #[serde(default)]
    probe: Vec<Probe>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
struct Probe {
    at: u64,
    reading: Condition,
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Condition {
    Normal,
    Warning,
    Heat,
    Humidity,
    Offline,
}
impl Window {
    fn available(&self, time: u64, duration: u32) -> bool {
        if self.open == self.close {
            return true;
        }
        let minute = (time / 60 % 1440) as u32;
        let span = (1440 + self.close - self.open) % 1440;
        (1440 + minute - self.open) % 1440 + duration.max(1) <= span
    }
}
impl Live {
    fn protected(&self, id: usize) -> Protection {
        self.protections
            .iter()
            .find(|p| p.vehicle == id)
            .cloned()
            .unwrap_or(Protection {
                vehicle: id,
                passive: false,
                autonomy: 1440,
                reserve: 30,
            })
    }
    pub(super) fn passive(&self, vehicle: usize) -> bool {
        self.protected(vehicle).passive
    }
    pub(super) fn protect(&mut self, p: &Protection) -> Check<()> {
        let v = self.fleet.get(p.vehicle).ok_or("vehicle")?;
        ensure(
            (p.passive || v.cold)
                && (1..=20160).contains(&p.autonomy)
                && p.reserve <= 2880
                && p.autonomy > p.reserve,
            "thermal",
        )?;
        ensure(
            !self
                .trips
                .iter()
                .any(|j| j.order.vehicle == p.vehicle && j.back > self.elapsed),
            "busy",
        )?;
        self.protections.retain(|x| x.vehicle != p.vehicle);
        self.protections.push(p.clone());
        Ok(())
    }
    fn cold_mass(&self, id: usize) -> u64 {
        let inbound = self
            .trips
            .iter()
            .filter(|t| !t.done && t.order.to == id)
            .map(|t| (t.order.item, t.order.qty));
        self.bases[id]
            .lots
            .iter()
            .map(|l| (l.item, l.qty))
            .chain(inbound)
            .filter(|(item, _)| self.items[*item].cold)
            .map(|(item, qty)| self.grams(item, qty))
            .sum()
    }
    pub(super) fn set_window(&mut self, base: usize, w: &Window) -> Check<()> {
        let b = self.bases.get(base).ok_or("base")?;
        ensure(
            w.open < 1440 && w.close < 1440 && (1..=480).contains(&w.unload),
            "window",
        )?;
        ensure(
            w.cold_kg <= b.kg && self.cold_mass(base) <= u64::from(w.cold_kg) * 1000,
            "cold_space",
        )?;
        ensure(
            !self
                .trips
                .iter()
                .any(|j| !j.done && (j.order.from == base || j.order.to == base)),
            "busy",
        )?;
        self.bases[base].window = Some(w.clone());
        Ok(())
    }
    pub(super) fn check_chamber(&self, base: usize, item: usize, qty: u32) -> Check<()> {
        if self.items[item].cold
            && let Some(w) = &self.bases[base].window
        {
            ensure(
                self.cold_mass(base) + self.grams(item, qty) <= u64::from(w.cold_kg) * 1000,
                "cold_space",
            )?;
        }
        Ok(())
    }
    pub(super) fn thermal_plan(&self, t: &mut Trip) -> Check<()> {
        let m = &t.order;
        let cold = m.qty > 0 && self.items[m.item].cold;
        if let Some(w) = &self.bases[m.from].window {
            ensure(w.available(t.depart, 0), "window")?;
        }
        let dest = self.bases[m.to].window.as_ref();
        let setup = self.protected(m.vehicle);
        let reserve = if cold { setup.reserve } else { 0 };
        if let Some(w) = dest {
            ensure(w.available(t.arrive, w.unload + reserve), "window")?;
        }
        if cold {
            self.check_chamber(m.to, m.item, m.qty)?;
            let unload = dest.map_or(10, |w| w.unload);
            let span = t.arrive - t.start + 60 * u64::from(unload + reserve);
            ensure(span <= u64::from(setup.autonomy) * 60, "thermal")?;
            ensure(
                t.lots.iter().all(|l| {
                    l.expires.is_none_or(|d| {
                        d.distance(self.day_at(t.start + span)) >= i64::from(self.margin)
                    })
                }),
                "stock",
            )?;
            t.thermal = Some(Thermal {
                setup,
                unload,
                held: false,
                probe: vec![],
            });
        }
        Ok(())
    }
    pub(super) fn probe(&mut self, id: usize, reading: Condition) -> Check<()> {
        let j = self.trips.get_mut(id).ok_or("trip")?;
        ensure(!j.done, "trip")?;
        let c = j.thermal.as_mut().ok_or("cold")?;
        ensure(c.probe.len() < 64, "trip")?;
        c.probe.push(Probe {
            at: self.elapsed,
            reading,
        });
        Ok(())
    }
    pub(super) fn thermal_hold(&mut self, j: usize) -> bool {
        let trip = &self.trips[j];
        let Some(c) = &trip.thermal else { return false };
        let end = trip.arrive + u64::from(c.unload) * 60;
        let held = c.probe.iter().any(|p| {
            matches!(
                p.reading,
                Condition::Heat | Condition::Humidity | Condition::Offline
            )
        }) || end > trip.start + u64::from(c.setup.autonomy) * 60
            || self.bases[trip.order.to]
                .window
                .as_ref()
                .is_some_and(|w| !w.available(trip.arrive, w.unload))
            || trip.lots.iter().any(|l| {
                l.expires
                    .is_some_and(|d| d.distance(self.day_at(end)) < i64::from(self.margin))
            });
        if held && let Some(c) = &mut self.trips[j].thermal {
            c.held = true
        }
        held
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capacity_hours_and_unplanned_delay() {
        let mut s = Live::seed(&Operation::start(4).unwrap(), 1000);
        s.prepare();
        let item = s.items.iter().position(|p| p.cold).unwrap();
        let order = Mission {
            from: 0,
            to: 3,
            driver: 0,
            vehicle: 0,
            item,
            qty: 8,
            medic: None,
        };
        let mut w = Window {
            open: 0,
            close: 0,
            unload: 10,
            cold_kg: 3,
        };
        s.set_window(3, &w).unwrap();
        assert_eq!(s.quote(&order).unwrap_err(), "cold_space");
        w.cold_kg = 4;
        w.open = 600;
        w.close = 601;
        s.set_window(3, &w).unwrap();
        assert_eq!(s.quote(&order).unwrap_err(), "window");
        w.close = 600;
        s.set_window(3, &w).unwrap();
        let mut p = Protection {
            vehicle: 0,
            passive: false,
            autonomy: 45,
            reserve: 10,
        };
        s.protect(&p).unwrap();
        assert_eq!(s.quote(&order).unwrap_err(), "thermal");
        p.autonomy = 120;
        s.protect(&p).unwrap();
        s.apply(&Command::Dispatch { order }).unwrap();
        let mut excursion = s.clone();
        excursion.probe(0, Condition::Humidity).unwrap();
        excursion.probe(0, Condition::Normal).unwrap();
        excursion.advance(excursion.trips[0].arrive);
        assert_eq!(excursion.trips[0].lost, 8);
        assert_eq!(excursion.probe(0, Condition::Normal).unwrap_err(), "trip");
        let mut on_time = s.clone();
        on_time.advance(on_time.trips[0].arrive);
        assert_eq!(on_time.bases[3].served[item], 8);
        s.apply(&Command::Delay {
            trip: 0,
            minutes: 90,
        })
        .unwrap();
        s.advance(s.trips[0].arrive);
        assert_eq!(s.trips[0].lost, 8);
        assert_eq!(s.bases[3].served[item], 0);
        assert!(s.trips[0].thermal.as_ref().unwrap().held);
    }
}
