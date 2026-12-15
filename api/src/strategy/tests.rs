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
