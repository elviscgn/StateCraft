use statecraft_sim::PerGood;
use statecraft_sim::{
    CountryId, Good, ProvinceId,
    provincial_freight::{FreightWorld, Link, Warehouse},
};

fn example() -> FreightWorld {
    let w = |id, grain| Warehouse {
        province: ProvinceId(id),
        owner: CountryId(0),
        capacity: 20,
        stock: [grain, 0, 0, 0, 0].into(),
        reserve: PerGood::splat(0),
    };
    FreightWorld::new(
        vec![w(0, 10), w(1, 0), w(2, 0)],
        vec![Link {
            a: ProvinceId(0),
            b: ProvinceId(1),
            capacity: 5,
            travel_days: 2,
            used: 0,
        }],
    )
    .unwrap()
}
#[test]
fn local_input_requires_connected_delayed_cargo_and_conserves_it() {
    let mut w = example();
    let before = w.total_goods();
    assert!(
        !w.consume_local(CountryId(0), ProvinceId(1), Good::Wheat, 2)
            .unwrap()
    );
    assert!(
        w.dispatch(CountryId(0), ProvinceId(0), ProvinceId(2), Good::Wheat, 2)
            .is_err()
    );
    w.dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Wheat, 5)
        .unwrap();
    assert_eq!(w.total_goods(), before);
    w.step().unwrap();
    assert!(
        !w.consume_local(CountryId(0), ProvinceId(1), Good::Wheat, 2)
            .unwrap()
    );
    w.step().unwrap();
    assert_eq!(w.total_goods(), before);
    assert!(
        w.consume_local(CountryId(0), ProvinceId(1), Good::Wheat, 2)
            .unwrap()
    );
    assert_eq!(
        w.total_goods()[Good::Wheat.index()] + 2,
        before[Good::Wheat.index()]
    );
}
#[test]
fn route_capacity_is_shared_and_reservations_block_overbooking() {
    let mut w = example();
    w.dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Wheat, 5)
        .unwrap();
    assert!(
        w.dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Wheat, 1)
            .is_err()
    );
    w.step().unwrap();
    w.dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Wheat, 5)
        .unwrap();
    w.step().unwrap();
    assert!(
        w.dispatch(CountryId(0), ProvinceId(1), ProvinceId(0), Good::Wheat, 5)
            .is_ok()
    );
    assert!(
        w.dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Bread, 1)
            .is_err()
    );
    let a = Warehouse {
        province: ProvinceId(0),
        owner: CountryId(0),
        capacity: 20,
        stock: [10, 0, 0, 0, 0].into(),
        reserve: PerGood::splat(0),
    };
    let b = Warehouse {
        province: ProvinceId(1),
        owner: CountryId(0),
        capacity: 6,
        // Room for sixty (ten times capacity): 54 held leaves six, so five
        // booked and two more overbook it.
        stock: [54, 0, 0, 0, 0].into(),
        reserve: PerGood::splat(0),
    };
    let link = Link {
        a: ProvinceId(0),
        b: ProvinceId(1),
        capacity: 5,
        travel_days: 2,
        used: 0,
    };
    let mut w = FreightWorld::new(vec![a, b], vec![link]).unwrap();
    w.dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Wheat, 5)
        .unwrap();
    w.step().unwrap();
    assert!(
        w.dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Wheat, 2)
            .is_err()
    );
}
#[test]
fn exact_save_continuation_and_reject_invalid_data() {
    let mut a = example();
    a.dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Wheat, 4)
        .unwrap();
    let bytes = a.encode().unwrap();
    let mut b = FreightWorld::decode(&bytes).unwrap();
    for _ in 0..3 {
        a.step().unwrap();
        b.step().unwrap();
        assert_eq!(a, b);
    }
    let mut doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    doc["cargo"][0]["arrival"] = 0.into();
    assert!(FreightWorld::decode(&serde_json::to_vec(&doc).unwrap()).is_err());
    let mut doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    doc["cargo"][0]["to"] = 9.into();
    assert!(FreightWorld::decode(&serde_json::to_vec(&doc).unwrap()).is_err());
    let mut doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    // Warehouses hold ten times their capacity, so only no capacity at all is
    // too small for this one.
    doc["warehouses"][1]["capacity"] = 0.into();
    assert!(FreightWorld::decode(&serde_json::to_vec(&doc).unwrap()).is_err());
    assert!(
        a.dispatch(CountryId(1), ProvinceId(0), ProvinceId(1), Good::Wheat, 1)
            .is_err()
    );
}

#[test]
fn simultaneous_goods_and_reverse_direction_share_capacity() {
    let a = Warehouse {
        province: ProvinceId(0),
        owner: CountryId(0),
        capacity: 20,
        stock: [5, 5, 0, 0, 0].into(),
        reserve: PerGood::splat(0),
    };
    let b = Warehouse {
        province: ProvinceId(1),
        owner: CountryId(0),
        capacity: 20,
        stock: [3, 0, 0, 0, 0].into(),
        reserve: PerGood::splat(0),
    };
    let link = Link {
        a: ProvinceId(0),
        b: ProvinceId(1),
        capacity: 5,
        travel_days: 2,
        used: 0,
    };
    let mut w = FreightWorld::new(vec![a, b], vec![link]).unwrap();
    let total = w.total_goods();
    w.dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Bread, 3)
        .unwrap();
    assert!(
        w.dispatch(CountryId(0), ProvinceId(1), ProvinceId(0), Good::Wheat, 3)
            .is_err()
    );
    w.dispatch(CountryId(0), ProvinceId(1), ProvinceId(0), Good::Wheat, 2)
        .unwrap();
    assert_eq!(total, w.total_goods());
}

#[test]
fn rejects_over_capacity_earlier_departures_in_checkpoint() {
    let mut world = example();
    world
        .dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Wheat, 3)
        .unwrap();
    world.step().unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&world.encode().unwrap()).unwrap();
    let duplicate = doc["cargo"][0].clone();
    doc["cargo"].as_array_mut().unwrap().push(duplicate);
    assert!(FreightWorld::decode(&serde_json::to_vec(&doc).unwrap()).is_err());
}
