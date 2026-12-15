use super::*;

fn demo() -> Live {
    Live::seed(&Operation::start(4).unwrap(), 1000)
}
fn water(to: usize) -> Mission {
    Mission {
        from: 0,
        to,
        vehicle: 0,
        driver: 0,
        medic: None,
        item: 0,
        qty: 60,
    }
}
fn stock(s: &Live, k: usize) -> u32 {
    s.bases[k]
        .lots
        .iter()
        .filter(|lot| lot.item == 0)
        .map(|l| l.qty)
        .sum()
}
#[test]
fn transfer_conserves_lots_and_locks_the_return() {
    let mut s = demo();
    let m = water(1);
    let plan = s.quote(&m).unwrap();
    assert!(plan.road && plan.return_road);
    assert_eq!((plan.km, plan.return_km), (250, 249));
    assert_eq!(plan.cost, 499 * 65);
    s.apply(&Command::Dispatch { order: m.clone() }).unwrap();
    assert_eq!(stock(&s, 0) + stock(&s, 1) + stock(&s, 2), 340);
    assert_eq!(s.quote(&m).unwrap_err(), "busy");
    s.apply(&Command::Next).unwrap();
    assert_eq!(stock(&s, 0) + stock(&s, 1) + stock(&s, 2), 400);
    assert_eq!(s.quote(&m).unwrap_err(), "busy");
    assert_eq!(s.bases[1].served[0], 0);
    s.apply(&Command::Next).unwrap();
    assert_eq!(s.elapsed, plan.back);
    assert_eq!(s.quote(&m).unwrap_err(), "hours");
    s.apply(&Command::Next).unwrap();
    assert!(s.quote(&m).is_ok());
}
#[test]
fn real_clock_frozen_by_pause_and_delay_is_loss_aware() {
    let mut s = demo();
    s.apply(&Command::Speed { rate: 60 }).unwrap();
    s.tick(3000);
    assert_eq!(s.elapsed, 8 * 3600 + 120);
    s.apply(&Command::Speed { rate: 0 }).unwrap();
    s.tick(9000);
    assert_eq!(s.elapsed, 8 * 3600 + 120);
    s.donation(
        0,
        &Lot {
            item: 0,
            qty: 14,
            expires: Some(s.date),
        },
    )
    .unwrap();
    s.apply(&Command::Dispatch { order: water(3) }).unwrap();
    assert_eq!(s.trips[0].lots[0].qty, 14);
    s.apply(&Command::Delay {
        trip: 0,
        minutes: 1440,
    })
    .unwrap();
    s.apply(&Command::Next).unwrap();
    assert_eq!(s.trips[0].lost, 14);
    assert_eq!(s.bases[3].served[0], 46);
    s.advance(s.elapsed + 20000);
    assert_eq!(s.bases[3].served[0], 46);
}
#[test]
fn volunteer_car_and_cargo_are_one_atomic_contribution() {
    let mut s = demo();
    let mut car = s.fleet[1].clone();
    car.owner = None;
    car.name = "Auto del barrio".into();
    let person = Person {
        name: "Sol".into(),
        base: 0,
        skill: Skill::Driver,
        hours: 8,
    };
    let (vehicle, driver, initial) = (s.fleet.len(), s.people.len(), stock(&s, 0));
    let add = |qty| Command::Join {
        person: person.clone(),
        vehicle: Some(car.clone()),
        cargo: Some(Lot {
            item: 0,
            qty,
            expires: None,
        }),
    };
    assert_eq!(s.apply(&add(1000)), Err("weight"));
    assert_eq!(s.fleet.len(), vehicle);
    s.apply(&add(15)).unwrap();
    assert_eq!(stock(&s, 0), initial + 15);
    assert_eq!(
        s.quote(&Mission {
            vehicle,
            ..water(3)
        })
        .unwrap_err(),
        "owner"
    );
    assert_eq!(
        s.quote(&Mission { driver, ..water(3) }).unwrap_err(),
        "owner"
    );
    assert!(
        s.quote(&Mission {
            vehicle,
            driver,
            ..water(3)
        })
        .is_ok()
    );
    assert_eq!(s.apply(&add(15)), Err("duplicate"));
    assert_eq!(stock(&s, 0), initial + 15);
}
#[test]
fn air_bridge_and_first_aid_require_correct_crew_and_access() {
    let mut s = demo();
    assert_eq!(s.quote(&water(5)).unwrap_err(), "access");
    let medic = s.people.iter().position(|p| p.skill == Skill::Responder);
    let mut flight = Mission {
        vehicle: 2,
        medic,
        ..water(5)
    };
    assert_eq!(s.quote(&flight).unwrap_err(), "crew");
    flight.driver = 2;
    s.bases[5].strip = false;
    assert_eq!(s.quote(&flight).unwrap_err(), "strip");
    s.bases[5].strip = true;
    s.apply(&Command::Dispatch { order: flight }).unwrap();
    assert_eq!(
        s.quote(&Mission {
            vehicle: 4,
            driver: 4,
            medic,
            ..water(5)
        })
        .unwrap_err(),
        "busy"
    );
    s.apply(&Command::Next).unwrap();
    assert_eq!(s.bases[5].treated, 1);
    assert_eq!(s.bases[5].served[0], 60);
    assert_eq!(s.bases[3].treated, 0);
}
#[test]
fn reserves_space_and_demand_across_concurrent_trips() {
    let mut s = demo();
    s.bases[3].need[0] = 80;
    s.apply(&Command::Dispatch { order: water(3) }).unwrap();
    let m = Mission {
        driver: 1,
        vehicle: 1,
        ..water(3)
    };
    assert_eq!(s.quote(&m).unwrap_err(), "need");
    s.apply(&Command::Dispatch {
        order: Mission { qty: 20, ..m },
    })
    .unwrap();
    s.advance(99999);
    assert_eq!(s.bases[3].served[0], 80);
    s.bases[1].kg = 5;
    assert_eq!(
        s.quote(&Mission {
            driver: 1,
            vehicle: 1,
            ..water(1)
        })
        .unwrap_err(),
        "space"
    );
}
#[test]
fn invalid_ids_and_capacities_are_rejected_without_debit() {
    let mut s = demo();
    for bad in [
        Mission {
            item: 500,
            ..water(1)
        },
        Mission {
            qty: u32::MAX,
            ..water(1)
        },
        Mission {
            from: 900,
            ..water(1)
        },
        Mission {
            driver: 800,
            ..water(1)
        },
        water(0),
        water(99),
    ] {
        assert!(s.apply(&Command::Dispatch { order: bad }).is_err());
    }
    assert_eq!(s.revision, 0);
    assert_eq!(s.spent, 0);
    s.budget = 0;
    assert_eq!(s.quote(&water(3)).unwrap_err(), "budget");
}

fn bridge(after: u32) -> Command {
    Command::Hazard {
        kind: KindOfEvent::Bridge,
        base: 1,
        via: Some(0),
        severity: 3,
        after,
        hours: 8,
    }
}
#[test]
fn detour_is_costed_once_and_poll_interval_independent() {
    let mut s = demo();
    s.apply(&Command::Dispatch { order: water(1) }).unwrap();
    let departure = s.trips[0].depart;
    let before = s.trips[0].clone();
    let tank = s.machines[0].fuel;
    s.apply(&bridge(60)).unwrap();
    let mut slow = s.clone();
    let step = s.elapsed + 3600;
    let meters = before.meters(step);
    s.advance(step);
    let j = &s.trips[0];
    assert_eq!(j.meters(step), meters);
    assert!(j.motion.detour);
    assert_eq!(j.km, 261);
    assert_eq!(j.cost, before.cost + 11 * 65);
    assert_eq!(s.spent, j.cost);
    assert!(s.machines[0].fuel < tank);
    assert!(j.arrive > before.arrive);
    assert_eq!(j.meters(departure), 0);
    let end = step + 86400;
    while s.elapsed < end {
        s.advance((s.elapsed + 310).min(end))
    }
    slow.advance(end);
    assert_eq!(stock(&s, 1), 135);
    assert_eq!(
        serde_json::to_value(s).unwrap(),
        serde_json::to_value(slow).unwrap()
    );
}
#[test]
fn after_cut_road_closure_does_not_teleport_a_truck() {
    let mut s = demo();
    s.apply(&Command::Dispatch { order: water(1) }).unwrap();
    let arrival = s.trips[0].arrive;
    s.advance(arrival - 600);
    s.apply(&bridge(0)).unwrap();
    assert_eq!(s.trips[0].arrive, arrival);
    assert_eq!(s.trips[0].km, 250);
}
#[test]
fn closed_access_breakdown_refuel_and_repair_honor_resources() {
    let mut s = demo();
    s.apply(&Command::Dispatch { order: water(1) }).unwrap();
    s.advance(s.elapsed + 1350);
    let position = s.trips[0].meters(s.elapsed);
    let closure = |blocked| Command::Access {
        base: 1,
        blocked,
        strip: true,
        dock: false,
    };
    s.apply(&closure(true)).unwrap();
    s.advance(s.elapsed + 36000);
    assert_eq!(s.trips[0].meters(s.elapsed), position);
    assert!(!s.trips[0].done);
    s.apply(&closure(false)).unwrap();
    s.apply(&Command::Service {
        vehicle: 0,
        mode: Service::Breakdown,
    })
    .unwrap();
    s.advance(s.elapsed + 5399);
    assert_eq!(s.trips[0].meters(s.elapsed), position);
    s.advance(s.trips[0].back);
    assert_eq!(stock(&s, 1), 135);
    let spent = s.spent;
    s.apply(&Command::Service {
        vehicle: 0,
        mode: Service::Refuel,
    })
    .unwrap();
    assert!(s.spent > spent);
    let repair = Command::Service {
        vehicle: 0,
        mode: Service::Maintenance,
    };
    assert_eq!(s.apply(&repair), Err("service"));
    s.advance(s.elapsed + 900);
    s.apply(&repair).unwrap();
    assert_eq!(s.machines[0].odometer, 0);
    assert!(s.duty[0].until > s.elapsed);
}
#[test]
fn transshipment_rechecks_crew_and_pins_lots() {
    let mut s = demo();
    let second = Mission {
        from: 1,
        to: 4,
        vehicle: 7,
        driver: 7,
        ..water(4)
    };
    s.apply(&Command::Relay {
        first: water(1),
        second,
    })
    .unwrap();
    let mut missing = s.clone();
    missing
        .apply(&Command::Duty {
            person: 7,
            available: false,
        })
        .unwrap();
    s.advance(s.elapsed + 86400);
    missing.advance(missing.elapsed + 86400);
    assert_eq!(s.trips.len(), 2);
    assert_eq!(s.bases[4].served[0], 60);
    assert_eq!(stock(&s, 1), 75);
    assert_eq!(
        serde_json::to_value(&s.trips[0].lots).unwrap(),
        serde_json::to_value(&s.trips[1].lots).unwrap()
    );
    assert_eq!(missing.trips.len(), 1);
    assert_eq!(stock(&missing, 1), 135);
}
#[test]
fn forecasts_are_read_only_and_exercises_progress_during_large_time_jumps() {
    let mut s = demo();
    s.apply(&bridge(70)).unwrap();
    let before = serde_json::to_value(&s).unwrap();
    let result = serde_json::to_value(s.advise(&water(1))).unwrap();
    assert_eq!(before, serde_json::to_value(&s).unwrap());
    let p = result["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["order"]["vehicle"] == 0)
        .unwrap();
    assert_eq!(p["km"], 261);
    assert!(p["adverse_eta"].as_u64() > p["eta"].as_u64());
    s.apply(&Command::Exercise {
        base: 3,
        after: 1440,
    })
    .unwrap();
    let need = s.bases[3].need[0];
    s.advance(s.elapsed + 2 * DAY);
    assert!(s.hazards.iter().all(|h| h.stage == 3));
    assert!(s.bases[3].need[0] > need);
}
#[test]
fn queued_loads_use_slots_and_keep_quarantine_in_stock() {
    let mut s = demo();
    s.apply(&Command::Bay {
        base: 0,
        minutes: 10,
        slots: 1,
    })
    .unwrap();
    let order = water(1);
    let t = s.quote(&order).unwrap();
    assert_eq!(t.depart - t.start, 600);
    s.launch_trip(t);
    let car = Mission {
        driver: 1,
        vehicle: 1,
        ..water(3)
    };
    let q = s.quote(&car).unwrap();
    assert_eq!(q.queue, 600);
    assert_eq!(q.depart - q.start, 1200);
    let l = s.bases[0].lots.iter().find(|l| l.item == 0).unwrap();
    let hold = Command::Inspect {
        base: 0,
        item: 0,
        expires: l.expires,
        qty: l.qty,
    };
    let count = stock(&s, 0);
    s.apply(&hold).unwrap();
    assert_eq!(stock(&s, 0), count);
    assert_eq!(
        s.quote(&Mission {
            qty: count,
            vehicle: 1,
            driver: 1,
            ..order
        })
        .unwrap_err(),
        "stock"
    );
}
#[test]
fn receiving_a_short_shipment_is_a_hold_not_a_loss() {
    let mut s = demo();
    s.apply(&Command::Dispatch { order: water(1) }).unwrap();
    s.advance(s.trips[0].arrive);
    let receipt = Command::Receipt {
        trip: 0,
        received: 58,
    };
    s.apply(&receipt).unwrap();
    assert_eq!(s.apply(&receipt), Err("receipt"));
    assert_eq!(
        s.bases[1]
            .lots
            .iter()
            .map(|l| s.bases[1].bay.held(l))
            .sum::<u32>(),
        2
    );
    assert_eq!(stock(&s, 1), 135);
    let onward = Mission {
        from: 1,
        to: 4,
        driver: 7,
        vehicle: 7,
        qty: 40,
        ..water(4)
    };
    s.apply(&Command::Dispatch { order: onward }).unwrap();
    s.advance(s.elapsed + DAY);
    assert_eq!(s.bases[4].served[0], 40);
    assert_eq!(stock(&s, 1), 95);
    assert_eq!(s.trips[0].lost, 0);
}
#[test]
fn seeded_dynamic_incidents_replay_without_polling_or_spoilers() {
    let mut s = demo();
    let baseline = serde_json::to_value(s.advise(&water(1))).unwrap();
    s.apply(&Command::Director {
        seed: 310,
        count: 5,
    })
    .unwrap();
    assert_eq!(baseline, serde_json::to_value(s.advise(&water(1))).unwrap());
    s.apply(&Command::Dispatch { order: water(1) }).unwrap();
    let mut replica = s.clone();
    let end = s.elapsed + DAY * 3;
    s.advance(end);
    while replica.elapsed < end {
        replica.advance((replica.elapsed + 729).min(end))
    }
    assert_eq!(s.hazards.len(), 5);
    assert!(s.director.is_none());
    assert_eq!(
        serde_json::to_value(s).unwrap(),
        serde_json::to_value(replica).unwrap()
    );
}
#[test]
fn return_is_rechecked_when_a_bridge_is_still_closed() {
    let mut s = demo();
    s.apply(&Command::Dispatch { order: water(1) }).unwrap();
    let eta = s.trips[0].arrive;
    s.advance(eta - 60);
    s.apply(&bridge(0)).unwrap();
    let back = s.trips[0].back;
    s.advance(eta);
    assert!(s.trips[0].back > back);
    assert_eq!(s.trips[0].arrive, eta);
    assert_eq!(stock(&s, 1), 135);
}
