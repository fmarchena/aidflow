//! An offer is a promise. Only an inspected receipt can create usable stock.
use super::*;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Default, Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Policy {
    pub(super) tracked: bool,
    pub(super) requested: bool,
    pub(super) min_days: u16,
    pub(super) expiry: bool,
    pub(super) local_only: bool,
    pub(super) independent: bool,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Source {
    Community,
    Company,
    Organization,
    Government,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Offer {
    pub(super) hub: Uuid,
    pub(super) item: Uuid,
    pub(super) qty: u32,
    pub(super) code: String,
    pub(super) expires: Option<Day>,
    pub(super) food: bool,
    pub(super) source: Source,
    pub(super) reference: String,
    pub(super) origin: String,
}
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Reason {
    Damage,
    Cold,
    Missing,
    Documents,
    Expiry,
    Unneeded,
    Withdrawn,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Review {
    pub(super) id: Uuid,
    pub(super) qty: u32,
    clearance: String,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Receipt {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    inspection: Option<handling::Inspection>,
    pub(super) id: Uuid,
    pub(super) qty: u32,
    inspected: bool,
    temperature_ok: bool,
    reason: Option<Reason>,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Status {
    Offered,
    Approved,
    Received,
    Rejected,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub(super) struct Donation {
    pub(super) id: Uuid,
    pub(super) offer: Offer,
    pub(super) status: Status,
    author: String,
    offered_on: Day,
    approved_by: Option<String>,
    pub(super) review: Option<Review>,
    resolved_by: Option<String>,
    closed_on: Option<Day>,
    pub(super) receipt: Option<Receipt>,
    rejection: Option<Reason>,
}
impl Donation {
    pub(super) fn pending(&self) -> bool {
        matches!(self.status, Status::Offered | Status::Approved)
    }
}

#[derive(Deserialize)]
struct Country {
    country: String,
}
fn countries() -> &'static HashMap<u32, Country> {
    static NAMES: OnceLock<HashMap<u32, Country>> = OnceLock::new();
    NAMES.get_or_init(|| {
        serde_json::from_str(include_str!("../places.json")).expect("bundled countries")
    })
}
impl Board {
    pub(super) fn valid_lot(&self, item: Uuid, code: &str, expires: Option<Day>) -> bool {
        let matches =
            |l: &Lot| l.item != item || !l.code.eq_ignore_ascii_case(code) || l.expires == expires;
        self.lots.iter().all(matches)
            && self
                .deliveries
                .iter()
                .flat_map(|d| &d.manifest)
                .all(matches)
            && self.donations.iter().all(|d| {
                d.status == Status::Rejected
                    || d.offer.item != item
                    || !d.offer.code.eq_ignore_ascii_case(code)
                    || d.offer.expires == expires
            })
    }
    pub(super) fn configure_donations(&mut self, p: &Policy) -> laravel::Result<()> {
        check(
            !self.donations.iter().any(Donation::pending)
                && p.min_days <= 3650
                && (p.tracked || p == &Policy::default()),
        )?;
        self.policy = p.clone();
        Ok(())
    }
    // Covers a network-wide need, never double counts reserved stock or open transfers.
    pub(super) fn shortage(&self, item: Uuid, except: Uuid) -> u64 {
        let need: u64 = self
            .needs
            .iter()
            .filter(|n| n.item == item)
            .map(|n| u64::from(n.qty - n.served))
            .sum();
        let incoming: u64 = self
            .deliveries
            .iter()
            .filter(|d| d.item == item && d.active())
            .map(|d| u64::from(d.qty))
            .sum();
        let today = Day::today();
        let usable: u64 = self
            .lots
            .iter()
            .filter(|l| l.item == item && l.expires.is_none_or(|d| d >= today))
            .map(|l| u64::from(l.qty))
            .sum();
        let approved: u64 = self
            .donations
            .iter()
            .filter(|d| d.id != except && d.offer.item == item && d.status == Status::Approved)
            .filter_map(|d| d.review.as_ref().map(|r| u64::from(r.qty)))
            .sum();
        need.saturating_sub(usable + incoming + approved)
    }
    pub(super) fn validate_offer(&self, o: &Offer) -> laravel::Result<bool> {
        let hub = self.node(o.hub)?;
        let item = self.item(o.item)?;
        check(
            hub.hub
                && count(o.qty)
                && label(&o.reference, 36)
                && label(&o.code, 36)
                && countries().values().any(|p| p.country == o.origin)
                && self.valid_lot(o.item, &o.code, o.expires),
        )?;
        let abroad = countries().get(&hub.place).or_abort(422)?.country != o.origin;
        check(!abroad || !self.policy.local_only)?;
        let now = Day::today();
        check(match o.expires {
            Some(day) => day.distance(now) >= i64::from(self.policy.min_days),
            None => !o.food && !item.cold && !self.policy.expiry,
        })?;
        Ok(abroad)
    }
    pub(super) fn offer(&mut self, o: &Offer, id: Uuid, u: &User) -> laravel::Result<()> {
        check(
            !id.is_nil()
                && self.donations.len() < 2000
                && !self
                    .donations
                    .iter()
                    .any(|d| d.offer.reference.eq_ignore_ascii_case(&o.reference)),
        )?;
        self.validate_offer(o)?;
        check(!self.policy.requested || self.shortage(o.item, id) > 0)?;
        self.donations.push(Donation {
            id,
            offer: o.clone(),
            status: Status::Offered,
            author: u.id.clone(),
            offered_on: Day::today(),
            review: None,
            approved_by: None,
            receipt: None,
            resolved_by: None,
            closed_on: None,
            rejection: None,
        });
        Ok(())
    }
    pub(super) fn approve(&mut self, r: &Review, u: &User) -> laravel::Result<()> {
        let i = self
            .donations
            .iter()
            .position(|d| d.id == r.id && d.status == Status::Offered)
            .or_abort(422)?;
        let donation = &self.donations[i];
        fail(!self.policy.independent || donation.author != u.id, 403)?;
        let o = &donation.offer;
        let abroad = self.validate_offer(o)?;
        check(
            count(r.qty)
                && r.qty <= o.qty
                && ((!abroad && r.clearance.is_empty()) || label(&r.clearance, 48))
                && (!self.policy.requested || u64::from(r.qty) <= self.shortage(o.item, r.id)),
        )?;
        let d = &mut self.donations[i];
        d.status = Status::Approved;
        d.approved_by = Some(u.id.clone());
        d.review = Some(r.clone());
        Ok(())
    }
    pub(super) fn reject(&mut self, id: Uuid, reason: Reason, u: &User) -> laravel::Result<()> {
        let d = self
            .donations
            .iter_mut()
            .find(|d| d.id == id && d.pending())
            .or_abort(422)?;
        d.status = Status::Rejected;
        d.rejection = Some(reason);
        d.resolved_by = Some(u.id.clone());
        d.closed_on = Some(Day::today());
        Ok(())
    }
    pub(super) fn intake(&mut self, r: &Receipt, u: &User) -> laravel::Result<()> {
        let i = self
            .donations
            .iter()
            .position(|d| d.id == r.id && d.status == Status::Approved)
            .or_abort(422)?;
        let d = &self.donations[i];
        let o = &d.offer;
        self.validate_offer(o)?;
        let authorized = d.review.as_ref().or_abort(422)?.qty;
        check(
            count(r.qty)
                && r.qty <= authorized
                && (r.qty < authorized) == r.reason.is_some()
                && r.inspected
                && (!self.item(o.item)?.cold || r.temperature_ok)
                && (!self.policy.requested || u64::from(r.qty) <= self.shortage(o.item, r.id)),
        )?;
        let lot = Lot {
            hub: o.hub,
            item: o.item,
            code: o.code.clone(),
            expires: o.expires,
            qty: r.qty,
        };
        self.storage(&lot, r.inspection.as_ref())?;
        self.credit(lot)?;
        let d = &mut self.donations[i];
        d.status = Status::Received;
        d.receipt = Some(r.clone());
        d.resolved_by = Some(u.id.clone());
        d.closed_on = Some(Day::today());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_field_board_and_need_replay_remain_compatible() {
        let old = serde_json::json!({
            "title":"Regional","members":[],"nodes":[],"vehicles":[],"items":[],"deliveries":[],"lots":[],
            "needs":[{"item":Uuid::nil(),"site":Uuid::nil(),"qty":30,"served":10}]
        });
        let b: Board = serde_json::from_value(old).unwrap();
        assert!(!b.needs[0].urgent);
        assert_eq!(b.policy, Policy::default());
        assert!(b.donations.is_empty());
        let legacy =
            serde_json::json!({"type":"need","item":Uuid::nil(),"site":Uuid::nil(),"qty":30});
        let action: Action = serde_json::from_value(legacy.clone()).unwrap();
        assert_eq!(serde_json::to_value(action).unwrap(), legacy);
    }

    #[test]
    fn donated_food_must_be_dated_and_meet_the_configured_threshold() {
        let hub = Uuid::new_v4();
        let item = Uuid::new_v4();
        let board = Board {
            policy: Policy {
                tracked: true,
                min_days: 30,
                ..Policy::default()
            },
            nodes: vec![Node {
                id: hub,
                name: "Centro".into(),
                place: 1159150667,
                hub: true,
            }],
            items: vec![Item {
                id: item,
                name: "Arroz".into(),
                unit: "kg".into(),
                grams: 1000,
                cold: false,
            }],
            ..Board::default()
        };
        let mut offer = Offer {
            hub,
            item,
            qty: 11,
            code: "L-1".into(),
            expires: None,
            food: true,
            source: Source::Community,
            reference: "R1".into(),
            origin: "PAN".into(),
        };
        assert!(board.validate_offer(&offer).is_err());
        offer.expires = Day::today().offset(29);
        assert!(board.validate_offer(&offer).is_err());
        offer.expires = Day::today().offset(30);
        assert!(!board.validate_offer(&offer).unwrap());
        offer.origin = "COL".into();
        assert!(board.validate_offer(&offer).unwrap());
    }
}
