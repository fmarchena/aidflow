//! Optional shared loading capacity. A held quantity remains physically in its
//! original lot, taking up space but unavailable for a new mission.
use super::*;
#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Bay {
    minutes: u32,
    slots: u32,
    held: Vec<Lot>,
}
impl Default for Bay {
    fn default() -> Self {
        Self {
            minutes: 5,
            slots: 0,
            held: vec![],
        }
    }
}
impl Bay {
    pub(super) fn held(&self, l: &Lot) -> u32 {
        self.held
            .iter()
            .find(|p| p.item == l.item && p.expires == l.expires)
            .map_or(0, |p| p.qty)
    }
    fn hold(&mut self, l: Lot) {
        self.held
            .retain(|p| p.item != l.item || p.expires != l.expires);
        if l.qty != 0 {
            self.held.push(l)
        }
    }
}
impl Live {
    pub(super) fn inspect(&mut self, base: usize, lot: Lot) -> Check<()> {
        ensure(
            self.base(base, Node::Hub)?
                .lots
                .iter()
                .any(|l| l.item == lot.item && l.expires == lot.expires && lot.qty <= l.qty),
            "stock",
        )?;
        self.bases[base].bay.hold(lot);
        Ok(())
    }
    pub(super) fn configure(&mut self, base: usize, minutes: u32, slots: u32) -> Check<()> {
        self.base(base, Node::Hub)?;
        ensure((1..=180).contains(&minutes) && slots <= 12, "amount")?;
        let bay = &mut self.bases[base].bay;
        bay.minutes = minutes;
        bay.slots = slots;
        Ok(())
    }
    pub(super) fn loading(&self, base: usize) -> (u64, u64) {
        let bay = &self.bases[base].bay;
        let work = u64::from(bay.minutes) * 60;
        if bay.slots == 0 {
            return (self.elapsed + work, 0);
        }
        // Earlier bookings retain their slots if new settings take effect.
        let mut ends = self
            .trips
            .iter()
            .filter(|j| j.order.from == base)
            .map(|j| j.depart.saturating_sub(j.clearance))
            .filter(|&end| end > self.elapsed)
            .collect::<Vec<_>>();
        ends.sort_unstable_by(|a, b| b.cmp(a));
        let start = ends
            .get(bay.slots as usize - 1)
            .copied()
            .unwrap_or(self.elapsed);
        (start + work, start - self.elapsed)
    }
    pub(super) fn clear_holds(&mut self) {
        for b in &mut self.bases {
            b.bay.held.retain(|l| {
                b.lots
                    .iter()
                    .any(|p| p.item == l.item && p.expires == l.expires)
            });
        }
    }
    pub(super) fn receive(&mut self, id: usize, received: u32) -> Check<()> {
        let t = self.trips.get(id).ok_or("receipt")?;
        let m = &t.order;
        ensure(
            t.done && m.qty > 0 && t.receipt.is_none() && received <= m.qty - t.lost,
            "receipt",
        )?;
        let mut difference = m.qty - t.lost - received;
        if difference > 0 {
            // Do not roll back a subsequent issue or move missing units across lots.
            let b = self.base(m.to, Node::Hub).map_err(|_| "receipt")?;
            ensure(
                !self
                    .trips
                    .iter()
                    .any(|j| j.order.from == m.to && j.start >= t.arrive && j.order.item == m.item),
                "receipt",
            )?;
            let mut bay = b.bay.clone();
            let day = self.day_at(t.arrive);
            for lot in t
                .lots
                .iter()
                .rev()
                .filter(|l| l.expires.is_none_or(|d| d >= day))
            {
                if difference == 0 {
                    break;
                }
                let already = bay.held(lot);
                let stored = b
                    .lots
                    .iter()
                    .find(|l| l.item == lot.item && l.expires == lot.expires)
                    .map_or(0, |l| l.qty);
                let n = difference.min(lot.qty).min(stored.saturating_sub(already));
                if n > 0 {
                    bay.hold(Lot {
                        qty: already + n,
                        ..lot.clone()
                    });
                    difference -= n;
                }
            }
            ensure(difference == 0, "receipt")?;
            self.bases[m.to].bay = bay;
        }
        self.trips[id].receipt = Some(received);
        Ok(())
    }
}
