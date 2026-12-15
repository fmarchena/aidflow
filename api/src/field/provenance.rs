//! The manifest fixes FEFO across physical lots. Within one identical lot,
//! attribute units in receipt order. Reserving marks shares in place so
//! cancelling one of several trips cannot move a donor to the back of the queue.
//! This ledger is private snapshot state. Only trace() is suitable for donors.
use super::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Ledger {
    batches: Vec<Batch>,
    closed: BTreeMap<Uuid, Closed>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Closed {
    lost: u32,
    destinations: BTreeMap<u32, u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Batch {
    hub: Uuid,
    item: Uuid,
    code: String,
    expires: Option<Day>,
    parts: Vec<Part>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Part {
    // None is an ordinary warehouse credit or an unattributed legacy balance.
    donation: Option<Uuid>,
    shipment: Option<Uuid>,
    qty: u32,
}

impl Batch {
    fn matches(&self, lot: &Lot) -> bool {
        self.hub == lot.hub
            && self.item == lot.item
            && self.code == lot.code
            && self.expires == lot.expires
    }

    fn reserve(&mut self, shipment: Uuid, mut qty: u32) -> laravel::Result<()> {
        for i in 0..self.parts.len() {
            let p = &mut self.parts[i];
            if p.shipment.is_some() {
                continue;
            }
            if p.qty > qty {
                let rest = Part {
                    qty: p.qty - qty,
                    ..*p
                };
                p.qty = qty;
                p.shipment = Some(shipment);
                self.parts.insert(i + 1, rest);
                return Ok(());
            }
            p.shipment = Some(shipment);
            qty -= p.qty;
            if qty == 0 {
                return Ok(());
            }
        }
        Err(laravel::abort(422))
    }

    fn cancel(&mut self, shipment: Uuid, qty: u32) -> laravel::Result<()> {
        let mut released = 0;
        for part in self
            .parts
            .iter_mut()
            .filter(|p| p.shipment == Some(shipment))
        {
            part.shipment = None;
            released += part.qty;
        }
        check(released == qty)?;
        // Repeated reserve/cancel cycles should not grow the snapshot.
        self.parts.dedup_by(|next, prev| {
            if prev.donation == next.donation && prev.shipment == next.shipment {
                prev.qty += next.qty;
                true
            } else {
                false
            }
        });
        Ok(())
    }
}

impl Ledger {
    pub(super) fn is_empty(&self) -> bool {
        self.closed.is_empty()
    }

    fn add(&mut self, lot: &Lot, part: Part) -> laravel::Result<()> {
        if let Some(b) = self.batches.iter_mut().find(|b| b.matches(lot)) {
            if let Some(last) = b.parts.last_mut()
                && last.donation == part.donation
                && last.shipment == part.shipment
            {
                last.qty = last.qty.checked_add(part.qty).or_abort(422)?;
            } else {
                b.parts.push(part);
            }
        } else {
            self.batches.push(Batch {
                hub: lot.hub,
                item: lot.item,
                code: lot.code.clone(),
                expires: lot.expires,
                parts: vec![part],
            })
        }
        Ok(())
    }

    fn batch(&mut self, lot: &Lot) -> laravel::Result<&mut Batch> {
        self.batches
            .iter_mut()
            .find(|b| b.matches(lot))
            .or_abort(422)
    }

    // The first inspected donation turns tracking on. Seed only the actual
    // balances, without guessing which older donations funded them.
    fn start(&mut self, lots: &[Lot], trips: &[Delivery], first: &Lot) -> laravel::Result<()> {
        for trip in trips.iter().filter(|d| d.active()) {
            for lot in &trip.manifest {
                self.add(
                    lot,
                    Part {
                        donation: None,
                        shipment: Some(trip.id),
                        qty: lot.qty,
                    },
                )?;
            }
        }
        for lot in lots {
            let qty = if lot.hub == first.hub
                && lot.item == first.item
                && lot.code == first.code
                && lot.expires == first.expires
            {
                lot.qty.checked_sub(first.qty).or_abort(422)?
            } else {
                lot.qty
            };
            if qty != 0 {
                self.add(
                    lot,
                    Part {
                        donation: None,
                        shipment: None,
                        qty,
                    },
                )?;
            }
        }
        Ok(())
    }

    fn receive(&mut self, trip: &Delivery, to: &Node, today: Day) -> laravel::Result<()> {
        let mut balance = trip.received;
        for lot in &trip.manifest {
            // Use exactly the eligible prefix the field receipt credited.
            let mut take = if lot.expires.is_some_and(|e| e < today) {
                0
            } else {
                balance.min(lot.qty)
            };
            balance -= take;
            let parts: Vec<_> = self
                .batch(lot)?
                .parts
                .extract_if(.., |p| p.shipment == Some(trip.id))
                .collect();
            check(parts.iter().map(|p| p.qty).sum::<u32>() == lot.qty)?;
            for part in parts {
                let qty = take.min(part.qty);
                take -= qty;
                if let Some(id) = part.donation {
                    let closed = self.closed.get_mut(&id).or_abort(422)?;
                    closed.lost += part.qty - qty;
                    if !to.hub && qty > 0 {
                        *closed.destinations.entry(to.place).or_default() += qty;
                    }
                }
                if to.hub && qty > 0 {
                    let target = Lot {
                        hub: to.id,
                        qty,
                        ..lot.clone()
                    };
                    self.add(
                        &target,
                        Part {
                            donation: part.donation,
                            shipment: None,
                            qty,
                        },
                    )?;
                }
            }
            check(take == 0)?;
        }
        self.batches.retain(|b| !b.parts.is_empty());
        check(balance == 0)
    }
}

impl Board {
    /// Called after applying the stock delta, before committing the snapshot.
    pub(super) fn trace_event(&mut self, a: &Action, id: Uuid, today: Day) -> laravel::Result<()> {
        if self.provenance.is_empty() && !matches!(a, Action::Intake { .. }) {
            return Ok(());
        }
        let ledger = &mut self.provenance;
        match a {
            Action::Intake { receipt: r } => {
                let d = self.donations.iter().find(|d| d.id == r.id).or_abort(422)?;
                let lot = Lot {
                    hub: d.offer.hub,
                    item: d.offer.item,
                    code: d.offer.code.clone(),
                    expires: d.offer.expires,
                    qty: r.qty,
                };
                if ledger.is_empty() {
                    ledger.start(&self.lots, &self.deliveries, &lot)?;
                }
                check(ledger.closed.insert(d.id, Closed::default()).is_none())?;
                ledger.add(
                    &lot,
                    Part {
                        donation: Some(d.id),
                        shipment: None,
                        qty: r.qty,
                    },
                )?;
            }
            Action::Stock {
                inspection: _,
                hub,
                item,
                code,
                expires,
                qty,
            } => {
                let lot = Lot {
                    hub: *hub,
                    item: *item,
                    code: code.clone(),
                    expires: *expires,
                    qty: *qty,
                };
                ledger.add(
                    &lot,
                    Part {
                        donation: None,
                        shipment: None,
                        qty: *qty,
                    },
                )?;
            }
            Action::Dispatch { .. } => {
                let trip = self
                    .deliveries
                    .last()
                    .filter(|d| d.id == id)
                    .or_abort(422)?;
                for lot in &trip.manifest {
                    ledger.batch(lot)?.reserve(id, lot.qty)?;
                }
            }
            Action::Move { id, status, .. } if status == "cancelled" => {
                let trip = self.deliveries.iter().find(|d| d.id == *id).or_abort(422)?;
                for lot in &trip.manifest {
                    ledger.batch(lot)?.cancel(*id, lot.qty)?;
                }
            }
            Action::Receive { id, .. } => {
                let trip = self.deliveries.iter().find(|d| d.id == *id).or_abort(422)?;
                let to = self.nodes.iter().find(|n| n.id == trip.to).or_abort(422)?;
                ledger.receive(trip, to, today)?;
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn trace(&self, id: Uuid) -> Option<Value> {
        let d = self.donations.iter().find(|d| d.id == id)?;
        let accepted = d.receipt.as_ref().map_or(0, |r| r.qty);
        let trips: HashMap<_, _> = self
            .deliveries
            .iter()
            .filter(|d| d.active())
            .map(|d| (d.id, d.status.as_str()))
            .collect();
        let mut held = 0;
        let (mut stored, mut reserved, mut en_route, mut arrived) = (0, 0, 0, 0);
        for part in self
            .provenance
            .batches
            .iter()
            .flat_map(|b| &b.parts)
            .filter(|p| p.donation == Some(id))
        {
            match part.shipment {
                None => stored += part.qty,
                Some(key) => {
                    if self
                        .deliveries
                        .iter()
                        .any(|d| d.id == key && d.control.as_ref().is_some_and(|c| c.retained()))
                    {
                        held += part.qty;
                    }
                    match *trips.get(&key)? {
                        "reserved" => reserved += part.qty,
                        "en_route" => en_route += part.qty,
                        "arrived" => arrived += part.qty,
                        _ => return None,
                    }
                }
            }
        }
        let closed = self.provenance.closed.get(&id);
        let lost = closed.map_or(0, |c| c.lost);
        let destinations: Vec<_> = closed
            .into_iter()
            .flat_map(|c| &c.destinations)
            .map(|(place, qty)| json!({"place":place, "qty":qty}))
            .collect();
        let delivered: u32 = closed.map_or(0, |c| c.destinations.values().sum());
        let untracked =
            accepted.checked_sub(stored + reserved + en_route + arrived + delivered + lost)?;
        let mut result = json!({
            "status":d.status, "offered":d.offer.qty,
            "approved":d.review.as_ref().map_or(0, |r| r.qty),
            "accepted":accepted, "stored":stored, "reserved":reserved,
            "en_route":en_route, "arrived":arrived, "delivered":delivered,
            "lost":lost, "untracked":untracked, "destinations":destinations
        });
        if held > 0 {
            result["held"] = json!(held)
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PAN: Uuid = Uuid::from_u128(1);
    const COL: Uuid = Uuid::from_u128(2);
    const DAVID: Uuid = Uuid::from_u128(3);
    const BALBOA: Uuid = Uuid::from_u128(4);
    const ITEM: Uuid = Uuid::from_u128(5);

    fn network() -> Board {
        let mut b = Board {
            items: vec![Item {
                id: ITEM,
                name: "Agua".into(),
                unit: "L".into(),
                grams: 1000,
                cold: false,
            }],
            ..Board::default()
        };
        for (id, place, hub) in [
            (PAN, 1159150667, true),
            (COL, 1159146487, true),
            (DAVID, 1159149505, false),
            (BALBOA, 1159146489, false),
        ] {
            b.nodes.push(Node {
                id,
                place,
                hub,
                name: "Private".into(),
            });
            if !hub {
                b.needs.push(Need {
                    site: id,
                    item: ITEM,
                    qty: 100,
                    served: 0,
                    urgent: false,
                });
            }
        }
        for _ in 0..2 {
            b.members.push(Uuid::new_v4().to_string());
            b.vehicles.push(Vehicle {
                id: Uuid::new_v4(),
                name: "Private".into(),
                kind: "car".into(),
                capacity: 100,
                cold: false,
            });
        }
        b
    }

    fn post(b: &mut Board, value: Value) -> Uuid {
        let id = Uuid::new_v4();
        let u = User {
            id: b.members[0].clone(),
            username: "Private".into(),
            role: "manager".into(),
        };
        let a: Action = serde_json::from_value(value).unwrap();
        b.apply(&a, id, &u).unwrap();
        // Each command reloads the authoritative snapshot, including in-flight shares.
        *b = serde_json::from_slice(&serde_json::to_vec(b).unwrap()).unwrap();
        if !b.provenance.is_empty() {
            // Cross-check private shares against the independent warehouse
            // balances and manifests, including ordinary stock.
            let mut actual = BTreeMap::new();
            for batch in &b.provenance.batches {
                for p in &batch.parts {
                    let key = (
                        batch.hub,
                        batch.item,
                        &batch.code,
                        batch.expires,
                        p.shipment,
                    );
                    *actual.entry(key).or_insert(0u32) += p.qty;
                }
            }
            let mut expected = BTreeMap::new();
            for l in &b.lots {
                expected.insert((l.hub, l.item, &l.code, l.expires, None), l.qty);
            }
            for d in b.deliveries.iter().filter(|d| d.active()) {
                for l in &d.manifest {
                    expected.insert((l.hub, l.item, &l.code, l.expires, Some(d.id)), l.qty);
                }
            }
            assert_eq!(actual, expected);
            for donor in b.provenance.closed.keys() {
                assert_eq!(b.trace(*donor).unwrap()["untracked"], 0);
            }
        }
        id
    }

    fn gift(b: &mut Board, code: &str, qty: u32, expires: Option<Day>) -> Uuid {
        let id = post(
            b,
            json!({"type":"offer","offer":{
                "reference":Uuid::new_v4(), "source":"company", "origin":"PAN",
                "hub":PAN,"item":ITEM,"code":code,"expires":expires,
                "qty":qty+2,"food":false
            }}),
        );
        assert_eq!(b.trace(id).unwrap()["status"], "offered");
        post(
            b,
            json!({"type":"approve","review":{"id":id,"qty":qty+1,"clearance":""}}),
        );
        assert_eq!(b.trace(id).unwrap()["status"], "approved");
        post(
            b,
            json!({"type":"intake","receipt":{"id":id,"qty":qty,"inspected":true,
            "temperature_ok":false,"reason":"damage"}}),
        );
        assert_eq!(b.trace(id).unwrap()["accepted"], qty);
        id
    }

    fn stock(b: &mut Board, hub: Uuid, qty: u32) {
        post(
            b,
            json!({"type":"stock","hub":hub,"item":ITEM,"code":"SAME","qty":qty,"expires":null}),
        );
    }

    fn ship(b: &mut Board, from: Uuid, to: Uuid, qty: u32, team: usize) -> Uuid {
        let event = json!({"type":"dispatch","from":from,"to":to,"item":ITEM,
            "operator":b.members[team],"vehicle":b.vehicles[team].id,"qty":qty});
        post(b, event)
    }

    fn advance(b: &mut Board, id: Uuid, status: &str) {
        post(b, json!({"type":"move","id":id,"status":status}));
    }

    fn receive(b: &mut Board, id: Uuid, received: u32) {
        advance(b, id, "en_route");
        advance(b, id, "arrived");
        post(
            b,
            json!({"type":"receive","id":id,"received":received,"note":"Private"}),
        );
    }

    #[test]
    fn parallel_reservations_restore_original_fifo_across_direct_credits() {
        let mut b = network();
        stock(&mut b, PAN, 5);
        let legacy = ship(&mut b, PAN, DAVID, 2, 0);
        let a = gift(&mut b, "SAME", 6, None);
        stock(&mut b, PAN, 4);
        let other = gift(&mut b, "SAME", 4, None);
        advance(&mut b, legacy, "cancelled");
        let first = ship(&mut b, PAN, DAVID, 8, 0);
        let second = ship(&mut b, PAN, BALBOA, 9, 1);
        assert_eq!(b.trace(a).unwrap()["reserved"], 6);
        assert_eq!(b.trace(other).unwrap()["reserved"], 2);
        advance(&mut b, first, "cancelled");
        assert_eq!(b.trace(a).unwrap()["stored"], 3);
        assert_eq!(b.trace(other).unwrap()["reserved"], 2);
        let first = ship(&mut b, PAN, DAVID, 8, 0);
        advance(&mut b, first, "en_route");
        assert_eq!(b.trace(a).unwrap()["en_route"], 3);
        advance(&mut b, first, "arrived");
        assert_eq!(b.trace(a).unwrap()["arrived"], 3);
        assert_eq!(b.trace(a).unwrap()["delivered"], 0);
        receive(&mut b, second, 9);
        post(
            &mut b,
            json!({"type":"receive","id":first,"received":8,"note":""}),
        );
        assert_eq!(
            b.trace(a).unwrap(),
            json!({
                "status":"received","offered":8,"approved":7,"accepted":6,"stored":0,
                "reserved":0,"en_route":0,"arrived":0,"delivered":6,"lost":0,"untracked":0,
                "destinations":[{"place":1159146489,"qty":3},{"place":1159149505,"qty":3}]
            })
        );
        assert_eq!(b.trace(other).unwrap()["delivered"], 2);
        assert_eq!(b.trace(other).unwrap()["stored"], 2);
    }

    #[test]
    fn transfer_keeps_sources_and_receipt_attributes_each_loss_once() {
        let mut b = network();
        stock(&mut b, COL, 2);
        let a = gift(&mut b, "SAME", 7, None);
        let other = gift(&mut b, "SAME", 8, None);
        let early = gift(&mut b, "FIRST", 4, Day::today().offset(7));
        let transfer = ship(&mut b, PAN, COL, 14, 0);
        assert_eq!(b.trace(early).unwrap()["reserved"], 4);
        assert_eq!(b.trace(other).unwrap()["reserved"], 3);
        receive(&mut b, transfer, 12);
        assert_eq!(b.trace(other).unwrap()["lost"], 2);
        assert_eq!(b.trace(other).unwrap()["stored"], 6);
        assert_eq!(b.trace(a).unwrap()["delivered"], 0);
        let last = ship(&mut b, COL, DAVID, 14, 0);
        receive(&mut b, last, 12);
        assert_eq!(b.trace(early).unwrap()["delivered"], 4);
        assert_eq!(b.trace(a).unwrap()["delivered"], 6);
        assert_eq!(b.trace(a).unwrap()["lost"], 1);
        assert_eq!(b.trace(other).unwrap()["lost"], 3);
        assert_eq!(b.trace(other).unwrap()["stored"], 5);
        assert_eq!(b.trace(other).unwrap()["destinations"], json!([]));
    }

    #[test]
    fn expired_share_cannot_displace_an_eligible_share_in_a_partial_receipt() {
        let mut b = network();
        let today = Day::today();
        let expired = gift(&mut b, "FIRST", 4, today.offset(1));
        let fresh = gift(&mut b, "LAST", 3, today.offset(7));
        let id = ship(&mut b, PAN, DAVID, 7, 0);
        advance(&mut b, id, "en_route");
        advance(&mut b, id, "arrived");
        let trip = &mut b.deliveries[0];
        trip.received = 3;
        trip.status = "received".into();
        b.provenance
            .receive(trip, &b.nodes[2], today.offset(2).unwrap())
            .unwrap();
        assert_eq!(b.trace(expired).unwrap()["lost"], 4);
        assert_eq!(b.trace(expired).unwrap()["delivered"], 0);
        assert_eq!(b.trace(fresh).unwrap()["delivered"], 3);
    }

    #[test]
    fn legacy_receipts_with_matching_lot_are_not_attributed_to_new_gifts() {
        let mut b = network();
        let old = gift(&mut b, "SAME", 5, None);
        let mut v = serde_json::to_value(&b).unwrap();
        v.as_object_mut().unwrap().remove("provenance");
        b = serde_json::from_value(v).unwrap();
        let new = gift(&mut b, "SAME", 5, None);
        let trip = ship(&mut b, PAN, DAVID, 6, 0);
        receive(&mut b, trip, 6);
        assert_eq!(b.trace(new).unwrap()["delivered"], 1);
        assert_eq!(b.trace(old).unwrap()["delivered"], 0);
        assert_eq!(b.trace(old).unwrap()["untracked"], 5);
        assert_eq!(b.trace(Uuid::new_v4()), None);
    }
}
