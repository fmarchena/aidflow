use super::*;
use crate::signals::{Entry, now};

#[derive(Serialize, Deserialize, Clone, Default)]
pub(super) struct Radar {
    pub(super) enabled: bool,
    pub(super) checked: u64,
    pub(super) crossing: Option<String>,
    conditions: Vec<Condition>,
    applied: Vec<Applied>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Condition {
    base: usize,
    source: String,
    road: u64,
    air: u64,
    sea: u64,
    minutes: u64,
    until: u64,
}
#[derive(Serialize, Deserialize, Clone)]
struct Applied {
    source: String,
    key: String,
    base: usize,
    at: u64,
    stamp: u64,
}
impl Radar {
    pub(super) fn toggle(&mut self, on: bool, crossing: &Option<String>) -> Check<()> {
        ensure(
            crossing
                .as_ref()
                .is_none_or(|x| x.len() <= 40 && x.bytes().all(|b| b.is_ascii_alphanumeric())),
            "hazard",
        )?;
        self.enabled = on;
        self.crossing = crossing.clone();
        self.conditions.clear();
        self.checked = 0;
        Ok(())
    }
}
// These are exercise penalties, never instructions to operate a vehicle.
fn local(row: &Entry, base: usize, crossing: &Option<String>) -> Option<Condition> {
    let v = &row.data;
    let mut c = Condition {
        base,
        source: row.source.clone(),
        road: 0,
        air: 0,
        sea: 0,
        minutes: 0,
        until: row.until,
    };
    match row.source.as_str() {
        "open_meteo" => {
            let mm = v["mm"].as_f64()?;
            let gust = v["gust"].as_f64()?.max(v["wind"].as_f64()?);
            let severe = v["code"].as_u64()? >= 95;
            c.road = if severe || mm >= 5. {
                40
            } else if mm >= 1. {
                22
            } else if mm > 0. || gust >= 45. {
                10
            } else {
                0
            };
            c.air = if severe || gust >= 55. {
                55
            } else if gust >= 32. || mm >= 1. {
                20
            } else {
                0
            };
            c.sea = if severe || gust >= 45. {
                45
            } else if gust >= 28. || mm >= 1. {
                15
            } else {
                0
            };
        }
        "tomtom" => {
            if v["confidence"].as_f64()? < 0.5 {
                return None;
            }
            let speed = v["speed"].as_f64()?.max(1.);
            c.road = (((v["free"].as_f64()? / speed - 1.) * 100.).clamp(0., 100.)) as u64;
            if v["closed"].as_bool()? {
                c.minutes = 30
            }
        }
        "cbp" if crossing.as_deref() == Some(&row.key) => {
            c.minutes = v["delay"].as_u64()?.min(1440);
        }
        _ => return None,
    }
    if c.road + c.air + c.sea + c.minutes > 0 {
        Some(c)
    } else {
        None
    }
}
impl Live {
    pub(super) fn calibrate(&self, t: &mut Trip) {
        if !self.radar.enabled || t.back <= self.elapsed || t.motion.blocked {
            return;
        }
        let mut road = 0;
        let mut air = 0;
        let mut sea = 0;
        let mut minutes = 0;
        let m = &t.order;
        let kind = self.fleet[m.vehicle].kind;
        let at = now();
        for c in &self.radar.conditions {
            if c.until <= at || (c.base != m.from && c.base != m.to) {
                continue;
            }
            if c.source == "cbp" && (kind != Kind::Car || t.done || c.base != m.to) {
                continue;
            }
            road = road.max(c.road);
            air = air.max(c.air);
            sea = sea.max(c.sea);
            minutes = minutes.max(c.minutes)
        }
        let pct = match kind.skill() {
            Skill::Driver => road,
            Skill::Captain => sea,
            _ => air,
        };
        let end = if t.done { t.back } else { t.arrive };
        let start = if t.done {
            t.arrive + if t.order.medic.is_some() { 1800 } else { 600 }
        } else {
            t.depart
        };
        // Existing penalties already extend the leg. Exclude them from the
        // next sample so repeated refreshes cannot compound on short trips.
        let prior = if t.done {
            t.motion.env_return
        } else {
            t.motion.env_out
        };
        let travel = end
            .saturating_sub(self.elapsed.max(start))
            .saturating_sub(prior);
        // A city observation is only representative of a short local segment.
        let target =
            (travel.min(3600) * pct).div_ceil(100) + if kind.road() { minutes * 60 } else { 0 };
        let extra = target.saturating_sub(prior);
        if extra > 0 {
            t.stretch(self.elapsed, extra)
        }
    }
    pub(super) fn refresh(&mut self, rows: &[Entry], stamp: u64) {
        self.radar.checked = stamp;
        self.radar.conditions.clear();
        for row in rows.iter().filter(|r| r.until > stamp) {
            let v = &row.data;
            if let Some(place) = v["place"].as_u64() {
                if let Some(i) = self.bases.iter().position(|b| u64::from(b.place) == place)
                    && let Some(c) = local(row, i, &self.radar.crossing)
                {
                    self.radar.conditions.push(c)
                }
                continue;
            }
            let mag = v["mag"].as_f64().unwrap_or(0.);
            let mut level = v["level"].as_u64().unwrap_or(0) as u32;
            if level == 0 && mag >= 5.0 {
                level = 1
            }
            if !(1..=3).contains(&level) {
                continue;
            }
            let kind = match v["kind"].as_str() {
                Some("EQ") => KindOfEvent::Quake,
                Some("TC") => KindOfEvent::Hurricane,
                Some("FL" | "TS") => KindOfEvent::Flood,
                Some("WF") => KindOfEvent::Wildfire,
                _ => continue,
            };
            let (Some(lat), Some(lon), Some(radius)) =
                (v["lat"].as_f64(), v["lon"].as_f64(), v["radius"].as_f64())
            else {
                continue;
            };
            let observed = v["at"].as_u64().unwrap_or(0);
            for i in 0..self.bases.len() {
                let km = crate::logistics::range_km(self.bases[i].place, lat, lon);
                if km > radius
                    || self.radar.applied.iter().any(|a| {
                        a.base == i
                            && ((a.key == row.key && a.source == row.source)
                                || (a.source != row.source
                                    && kind == KindOfEvent::Quake
                                    && a.at.abs_diff(observed) <= 300))
                    })
                {
                    continue;
                }
                if self.schedule(kind, i, level, 0, level * 2, None).is_ok() {
                    self.radar.applied.push(Applied {
                        source: row.source.clone(),
                        key: row.key.clone(),
                        base: i,
                        at: observed,
                        stamp,
                    });
                }
            }
        }
        for i in 0..self.trips.len() {
            let mut t = self.trips[i].clone();
            self.calibrate(&mut t);
            let extra = t.delay - self.trips[i].delay;
            if extra > 0 {
                self.log(
                    "signal",
                    if t.done { t.order.from } else { t.order.to },
                    Some(i),
                    extra.div_ceil(60),
                    0,
                );
                self.trips[i] = t
            }
        }
        self.next_event = self.milestone();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn weather() -> Entry {
        Entry {
            source: "open_meteo".into(),
            key: PAN.to_string(),
            data: json!({"at":now(),"place":PAN,"gust":31,"wind":20,"code":85,"mm":7.}),
            until: now() + 1000,
            fetched: now(),
        }
    }
    #[test]
    fn rejects_stale_and_never_doubles_the_same_penalty() {
        let mut s = Live::seed(&Operation::start(4).unwrap(), 10);
        let m = Mission {
            from: 0,
            to: 1,
            driver: 0,
            vehicle: 0,
            qty: 25,
            medic: None,
            item: 0,
        };
        let original = s.quote(&m).unwrap();
        s.launch_trip(original.clone());
        s.advance(s.elapsed + 3600);
        let pos = s.trips[0].meters(s.elapsed);
        s.radar.enabled = true;
        let mut stale = weather();
        stale.until = now() - 1;
        s.refresh(&[stale], now());
        assert_eq!(original.arrive, s.trips[0].arrive);
        s.refresh(&[weather()], now());
        assert_eq!(pos, s.trips[0].meters(s.elapsed));
        assert_eq!(s.trips[0].arrive, original.arrive + 1440);
        s.refresh(&[weather()], now());
        assert_eq!(s.trips[0].arrive, original.arrive + 1440);
        s.advance(s.elapsed + DAY);
        assert!(s.trips[0].done);
    }
    #[test]
    fn short_leg_does_not_compound_on_repeated_traffic_samples() {
        let mut s = Live::seed(&Operation::start(4).unwrap(), 10);
        let m = Mission {
            from: 0,
            to: 1,
            driver: 0,
            vehicle: 0,
            qty: 25,
            medic: None,
            item: 0,
        };
        let trip = s.quote(&m).unwrap();
        let arrival = trip.arrive;
        s.launch_trip(trip);
        s.advance(arrival - 900);
        s.radar.enabled = true;
        let row = Entry {
            source: "tomtom".into(),
            key: PAN.to_string(),
            data: json!({"at":now(),"place":PAN,"speed":30,"free":45,"confidence":0.95,"closed":false}),
            until: now() + 600,
            fetched: now(),
        };
        for _ in 0..4 {
            s.refresh(std::slice::from_ref(&row), now());
            assert_eq!(s.trips[0].arrive, arrival + 450);
        }
    }
    #[test]
    fn mapped_quake_affects_only_nearby_bases_once() {
        let mut s = Live::seed(&Operation::start(4).unwrap(), 10);
        s.radar.enabled = true;
        let row = Entry {
            source: "usgs".into(),
            key: "key1".into(),
            data: json!({"kind":"EQ","level":2,"at":now(),"lat":8.97,"lon":-79.53,"radius":15}),
            until: now() + 60,
            fetched: now(),
        };
        s.refresh(std::slice::from_ref(&row), now());
        s.refresh(&[row], now());
        assert_eq!(s.hazards.len(), 1);
        assert_eq!(s.hazards[0].base, 0);
    }
}
