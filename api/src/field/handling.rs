//! Internal facilities, transport planning and documented cold-chain holds.
use super::*;
use time::{OffsetDateTime, UtcOffset};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Facility {
    pub point: Uuid,
    kind: String,
    directions: String,
    open: u16,
    close: u16,
    unload: u16,
    kg: u32,
    pub(super) cold_kg: u32,
    setpoint: Option<i16>,
    backup: u16,
    #[serde(default = "one")]
    bays: u16,
    road: bool,
    dock: bool,
    air: bool,
    pub(super) enabled: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spec {
    pub item: Uuid,
    pub(super) low: i16,
    pub(super) high: i16,
    pub(super) interval: u16,
    margin: u16,
    reference: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Inspection {
    logger: String,
    value: i16,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    waybill: String,
    packages: u32,
    seal: String,
    start: i64,
    minutes: u16,
    buffer: u16,
    #[serde(default)]
    loading: u16,
    mode: String,
    logger: String,
    autonomy: u16,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sample {
    low: i16,
    high: i16,
    intact: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Reading {
    at: i64,
    by: String,
    stage: String,
    sample: Sample,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Decision {
    at: i64,
    by: String,
    release: bool,
    reference: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Control {
    plan: Plan,
    pub(super) spec: Option<Spec>,
    #[serde(default)]
    pub(super) evidence: Vec<sensors::Evidence>,
    unload: u16,
    pub(super) departed: Option<i64>,
    arrived: Option<i64>,
    readings: Vec<Reading>,
    alerts: Vec<String>,
    decision: Option<Decision>,
}

fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}
fn valid_temp(v: i16) -> bool {
    (-1000..=800).contains(&v)
}
fn minute(at: i64) -> laravel::Result<u16> {
    let t = OffsetDateTime::from_unix_timestamp(at)
        .map_err(|_| laravel::abort(422))?
        .to_offset(UtcOffset::from_hms(-5, 0, 0).unwrap());
    Ok(u16::from(t.hour()) * 60 + u16::from(t.minute()))
}
fn one() -> u16 {
    1
}
impl Facility {
    fn available(&self, start: i64, minutes: u16) -> laravel::Result<bool> {
        let t = minute(start)?;
        if self.open == self.close {
            return Ok(true);
        }
        let span = (1440 + self.close - self.open) % 1440;
        Ok((1440 + t - self.open) % 1440 + minutes.max(1) <= span)
    }
    fn handles(&self, kind: &str) -> bool {
        self.enabled
            && match kind {
                "boat" => self.dock,
                "plane" | "small_plane" | "helicopter" => self.air,
                _ => self.road,
            }
    }
    fn accepts(&self, s: &Spec) -> bool {
        self.enabled && self.cold_kg > 0 && self.setpoint.is_some_and(|t| s.contains(t))
    }
}
impl Spec {
    fn contains(&self, t: i16) -> bool {
        (self.low..=self.high).contains(&t)
    }
}
impl Board {
    fn facility(&self, id: Uuid) -> Option<&Facility> {
        self.facilities.iter().find(|f| f.point == id)
    }
    fn spec(&self, id: Uuid) -> laravel::Result<&Spec> {
        self.specs.iter().find(|s| s.item == id).or_abort(422)
    }
    pub(super) fn configure_facility(&mut self, f: &Facility) -> laravel::Result<()> {
        let n = self.node(f.point)?;
        check(
            (if n.hub {
                matches!(f.kind.as_str(), "warehouse" | "collection" | "crossdock")
            } else {
                matches!(
                    f.kind.as_str(),
                    "community" | "shelter" | "clinic" | "distribution"
                )
            }) && f.directions.trim() == f.directions
                && f.directions.chars().count() <= 160
                && !f.directions.chars().any(char::is_control)
                && f.open < 1440
                && f.close < 1440
                && (1..=480).contains(&f.unload)
                && (1..=100).contains(&f.bays)
                && count(f.kg)
                && f.cold_kg <= f.kg
                && f.backup <= 10080
                && (f.road || f.dock || f.air)
                && if f.cold_kg > 0 {
                    f.setpoint.is_some_and(valid_temp)
                } else {
                    f.setpoint.is_none()
                },
        )?;
        check(
            !self
                .deliveries
                .iter()
                .any(|d| d.active() && (d.from == n.id || d.to == n.id)),
        )?;
        for l in self.lots.iter().filter(|l| l.hub == f.point) {
            if self.item(l.item)?.cold
                && let Ok(s) = self.spec(l.item)
            {
                check(f.setpoint.is_some_and(|v| s.contains(v)))?;
            }
        }
        self.check_space(f, None)?;
        self.facilities.retain(|x| x.point != f.point);
        self.facilities.push(f.clone());
        Ok(())
    }
    pub(super) fn configure_spec(&mut self, s: &Spec) -> laravel::Result<()> {
        check(
            self.item(s.item)?.cold
                && valid_temp(s.low)
                && valid_temp(s.high)
                && s.low < s.high
                && (1..=1440).contains(&s.interval)
                && s.margin <= 3650
                && label(&s.reference, 48)
                && !self
                    .deliveries
                    .iter()
                    .any(|d| d.active() && d.item == s.item),
        )?;
        for l in self.lots.iter().filter(|l| l.item == s.item) {
            if let Some(f) = self.facility(l.hub) {
                check(f.setpoint.is_some_and(|v| s.contains(v)))?;
            }
        }
        self.specs.retain(|x| x.item != s.item);
        self.specs.push(s.clone());
        Ok(())
    }
    // A reserved load still occupies origin space. Inbound freight reserves destination space.
    fn check_space(&self, f: &Facility, extra: Option<(Uuid, u32)>) -> laravel::Result<()> {
        let mut total = 0u64;
        let mut cold = 0u64;
        let stock = self
            .lots
            .iter()
            .filter(|l| l.hub == f.point)
            .map(|l| (l.item, l.qty));
        let inbound = self
            .deliveries
            .iter()
            .filter(|d| {
                d.active() && (d.to == f.point || (d.status == "reserved" && d.from == f.point))
            })
            .map(|d| (d.item, d.qty));
        for (id, q) in stock.chain(inbound).chain(extra) {
            let p = self.item(id)?;
            let grams = u64::from(p.grams) * u64::from(q);
            total += grams;
            if p.cold {
                cold += grams
            }
        }
        check(total <= u64::from(f.kg) * 1000 && cold <= u64::from(f.cold_kg) * 1000)
    }
    pub(super) fn storage(
        &self,
        lot: &Lot,
        inspection: Option<&Inspection>,
    ) -> laravel::Result<()> {
        let f = self.facility(lot.hub);
        if let Some(f) = f {
            check(f.enabled)?;
            self.check_space(f, Some((lot.item, lot.qty)))?;
        }
        if !self.item(lot.item)?.cold {
            return check(inspection.is_none());
        }
        let s = self.spec(lot.item)?;
        let record = inspection.or_abort(422)?;
        check(
            f.is_some_and(|f| f.accepts(s))
                && lot
                    .expires
                    .is_some_and(|e| e.distance(Day::today()) >= i64::from(s.margin))
                && s.contains(record.value)
                && label(&record.logger, 36),
        )
    }

    // A reservation occupies one receiving bay from ETA through contingency and unloading.
    // Test each interval start within the proposed booking, not the total number of overlaps.
    fn bay_available(&self, f: &Facility, eta: i64, minutes: u16, skip: Option<Uuid>) -> bool {
        let until = eta + i64::from(minutes) * 60;
        let mut events = vec![(eta, 1i32)];
        for j in self
            .deliveries
            .iter()
            .filter(|j| j.active() && j.to == f.point && Some(j.id) != skip)
        {
            if let Some(c) = &j.control {
                let start = c.arrived.unwrap_or_else(|| {
                    c.departed.unwrap_or(c.plan.start) + i64::from(c.plan.minutes) * 60
                });
                let end = start + i64::from(c.unload + c.plan.buffer) * 60;
                if start < until && end > eta {
                    events.push((start.max(eta), 1));
                    events.push((end, -1));
                }
            }
        }
        events.sort_unstable();
        let mut used = 0;
        events.into_iter().all(|(_, change)| {
            used += change;
            used <= i32::from(f.bays)
        })
    }
    pub(super) fn shipment_plan(
        &self,
        a: &Action,
        v: &Vehicle,
    ) -> laravel::Result<Option<Control>> {
        let Action::Dispatch {
            from,
            to,
            item,
            qty,
            plan,
            ..
        } = a
        else {
            return Err(laravel::abort(422));
        };
        let cold = self.item(*item)?.cold;
        let origin = self.facility(*from);
        let target = self.facility(*to);
        let Some(p) = plan else {
            check(!cold && origin.is_none() && target.is_none())?;
            return Ok(None);
        };
        let time = now();
        check(
            label(&p.waybill, 36)
                && !self.deliveries.iter().any(|d| {
                    d.control
                        .as_ref()
                        .is_some_and(|x| x.plan.waybill.eq_ignore_ascii_case(&p.waybill))
                })
                && count(p.packages)
                && (p.seal.is_empty() || label(&p.seal, 36))
                && (time - 900..=time + 90 * 86400).contains(&p.start)
                && (1..=10080).contains(&p.minutes)
                && p.loading <= 480
                && p.buffer <= 2880,
        )?;
        if let Some(f) = origin {
            check(
                f.handles(&v.kind)
                    && f.available(p.start - i64::from(p.loading) * 60, p.loading + 1)?,
            )?;
        }
        let unload = target.map_or(0, |f| f.unload);
        if let Some(f) = target {
            check(
                f.handles(&v.kind)
                    && f.available(p.start + i64::from(p.minutes) * 60, unload + p.buffer)?,
            )?;
            check(self.bay_available(
                f,
                p.start + i64::from(p.minutes) * 60,
                unload + p.buffer,
                None,
            ))?;
            self.check_space(f, Some((*item, *qty)))?;
        }
        let spec = if cold {
            let s = self.spec(*item)?;
            check(
                origin.is_some_and(|f| f.accepts(s))
                    && target.is_some_and(|f| f.accepts(s))
                    && (p.mode == "passive" || (p.mode == "active" && v.cold))
                    && label(&p.logger, 36)
                    && label(&p.seal, 36)
                    && p.autonomy >= p.loading + p.minutes + p.buffer + unload
                    && p.autonomy <= 20160,
            )?;
            Some(s.clone())
        } else {
            check(p.mode == "ambient" && p.logger.is_empty() && p.autonomy == 0)?;
            None
        };
        Ok(Some(Control {
            plan: p.clone(),
            spec,
            unload,
            evidence: vec![],
            departed: None,
            arrived: None,
            readings: vec![],
            alerts: vec![],
            decision: None,
        }))
    }
    pub(super) fn sample(&mut self, id: Uuid, value: &Sample, u: &User) -> laravel::Result<()> {
        let j = self
            .deliveries
            .iter_mut()
            .find(|j| j.id == id)
            .or_abort(422)?;
        if field_role(&u.role) {
            fail(j.operator.to_string() == u.id, 403)?;
        }
        check(j.status == "en_route")?;
        j.control
            .as_mut()
            .or_abort(422)?
            .observe("transit", Some(value), u, now())
    }
    pub(super) fn disposition(
        &mut self,
        id: Uuid,
        release: bool,
        reference: &str,
        u: &User,
    ) -> laravel::Result<()> {
        let j = self
            .deliveries
            .iter_mut()
            .find(|j| j.id == id)
            .or_abort(422)?;
        let control = j.control.as_mut().or_abort(422)?;
        check(
            j.status == "arrived"
                && !control.alerts.is_empty()
                && control.decision.is_none()
                && label(reference, 64)
                && u.id != j.operator.to_string(),
        )?;
        control.decision = Some(Decision {
            at: now(),
            by: u.id.clone(),
            release,
            reference: reference.to_owned(),
        });
        Ok(())
    }
    pub(super) fn departure(&self, id: Uuid) -> laravel::Result<()> {
        let d = self.deliveries.iter().find(|d| d.id == id).or_abort(422)?;
        let Some(c) = &d.control else {
            return check(!self.item(d.item)?.cold);
        };
        let t = now();
        if let Some(f) = self.facility(d.from) {
            check(f.available(t - i64::from(c.plan.loading) * 60, c.plan.loading + 1)?)?
        }
        if let Some(f) = self.facility(d.to) {
            let eta = t + i64::from(c.plan.minutes) * 60;
            check(
                f.available(eta, c.unload + c.plan.buffer)?
                    && self.bay_available(f, eta, c.unload + c.plan.buffer, Some(id)),
            )?
        }
        check(d.manifest.iter().all(|l| c.usable(l, t)))
    }
}
impl Control {
    fn usable(&self, l: &Lot, at: i64) -> bool {
        let finish = at + 60 * i64::from(self.plan.minutes + self.plan.buffer + self.unload);
        let days = (finish - 18000).div_euclid(86400) - (now() - 18000).div_euclid(86400);
        let margin = self.spec.as_ref().map_or(0, |s| i64::from(s.margin));
        l.expires.map_or(self.spec.is_none(), |e| {
            e.distance(Day::today()) >= days.max(0) + margin
        })
    }
    pub(super) fn eligible(&self, l: &Lot) -> bool {
        self.usable(l, self.plan.start.max(now()))
    }
    pub(super) fn alert(&mut self, reason: &str) {
        if !self.alerts.iter().any(|v| v == reason) {
            self.alerts.push(reason.into())
        }
    }
    fn observe(
        &mut self,
        stage: &str,
        sample: Option<&Sample>,
        u: &User,
        time: i64,
    ) -> laravel::Result<()> {
        let Some(s) = self.spec.clone() else {
            return check(sample.is_none());
        };
        let r = sample.or_abort(422)?;
        check(
            valid_temp(r.low)
                && valid_temp(r.high)
                && r.low <= r.high
                && self.readings.len() < (if stage == "transit" { 2047 } else { 2048 }),
        )?;
        let excursion = !s.contains(r.low) || !s.contains(r.high);
        if stage == "en_route" {
            check(!excursion && r.intact)?
        }
        if excursion {
            self.alert("range")
        }
        if !r.intact {
            self.alert("seal")
        }
        if self
            .readings
            .last()
            .is_some_and(|e| time - e.at > i64::from(s.interval) * 60)
        {
            self.alert("gap")
        }
        if self.departed.is_some_and(|start| {
            time - start + i64::from(self.unload + self.plan.loading) * 60
                > i64::from(self.plan.autonomy) * 60
        }) {
            self.alert("autonomy")
        }
        self.readings.push(Reading {
            at: time,
            by: u.id.clone(),
            stage: stage.into(),
            sample: r.clone(),
        });
        Ok(())
    }
    pub(super) fn transition(
        &mut self,
        status: &str,
        sample: Option<&Sample>,
        u: &User,
    ) -> laravel::Result<()> {
        if status == "cancelled" {
            return check(sample.is_none());
        }
        let t = now();
        if status == "arrived" && self.spec.is_some() && sample.is_none() {
            self.alert("missing")
        } else {
            self.observe(status, sample, u, t)?;
        }
        if status == "en_route" {
            self.departed = Some(t)
        } else {
            self.arrived = Some(t)
        }
        Ok(())
    }
    pub(super) fn retained(&self) -> bool {
        !self.alerts.is_empty() && self.decision.as_ref().is_none_or(|d| !d.release)
    }
    pub(super) fn arrival_checks(
        &mut self,
        facilities: &[Facility],
        target: Uuid,
        lots: &[Lot],
    ) -> laravel::Result<()> {
        if let Some(at) = self.arrived
            && let Some(s) = &self.spec
        {
            let minimum = i64::from(s.margin)
                + (at + 60 * i64::from(self.unload) - 18000).div_euclid(86400)
                - (at - 18000).div_euclid(86400);
            if lots
                .iter()
                .any(|l| l.expires.is_none_or(|d| d.distance(Day::today()) < minimum))
            {
                self.alert("shelf")
            }
            if let Some(f) = facilities.iter().find(|f| f.point == target)
                && !f.available(at, self.unload)?
            {
                self.alert("window")
            }
        }
        Ok(())
    }
    pub(super) fn allow_receipt(&self, qty: u32) -> laravel::Result<()> {
        if self.alerts.is_empty() {
            return Ok(());
        }
        let d = self.decision.as_ref().or_abort(422)?;
        check(d.release || qty == 0)
    }
}
