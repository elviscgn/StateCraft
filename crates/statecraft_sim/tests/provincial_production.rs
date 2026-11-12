use statecraft_sim::PerGood;
use statecraft_sim::{
    CountryId, Good, Industry, ProvinceId,
    provincial_freight::{FreightWorld, Link, Warehouse},
    provincial_production::{Facility, LocalAccounts, ProductionWorld},
};

fn scenario(capacity: u32) -> ProductionWorld {
    let warehouses = vec![
        Warehouse {
            province: ProvinceId(0),
            owner: CountryId(0),
            capacity: 20,
            stock: [0, 0, 12, 0, 0].into(),
            reserve: PerGood::splat(0),
        },
        Warehouse {
            province: ProvinceId(1),
            owner: CountryId(0),
            capacity: 20,
            stock: PerGood::splat(0),
            reserve: PerGood::splat(0),
        },
        Warehouse {
            province: ProvinceId(2),
            owner: CountryId(0),
            capacity: 20,
            stock: PerGood::splat(0),
            reserve: PerGood::splat(0),
        },
    ];
    let links = vec![Link {
        a: ProvinceId(0),
        b: ProvinceId(1),
        capacity,
        travel_days: 2,
        used: 0,
    }];
    let freight = FreightWorld::new(warehouses, links).unwrap();
    ProductionWorld::new(
        freight,
        vec![
            Facility::new(ProvinceId(0), CountryId(0), Industry::SteelWorks, 15, 6, 1),
            Facility::new(ProvinceId(1), CountryId(0), Industry::ToolWorks, 12, 4, 1),
        ],
    )
    .unwrap()
}

#[test]
fn funded_local_production_waits_for_inputs_and_pays_only_real_work() {
    let accounts = LocalAccounts {
        owner: CountryId(0),
        industry_cash: 100,
        household_cash: 10,
    };
    let mut w = scenario(2).with_accounts(vec![accounts]).unwrap();
    assert_eq!(w.produce_day().unwrap(), vec![1, 0]);
    assert_eq!(w.accounts().unwrap()[0].industry_cash, 70);
    assert_eq!(w.accounts().unwrap()[0].household_cash, 40);
    w.freight_mut()
        .dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Steel, 2)
        .unwrap();
    let mut restored = ProductionWorld::decode(&w.encode().unwrap()).unwrap();
    for expected in [vec![1, 0], vec![1, 0]] {
        for state in [&mut w, &mut restored] {
            state.freight_mut().step().unwrap();
            assert_eq!(state.produce_day().unwrap(), expected);
            let a = &state.accounts().unwrap()[0];
            assert_eq!(a.industry_cash + a.household_cash, 110);
        }
        assert_eq!(w, restored);
    }
    // The delivered steel is real but the processor cannot pay its 24-credit payroll.
    assert_eq!(w.freight().warehouses()[1].stock[Good::Steel.index()], 2);
    assert_eq!(w.freight().total_goods()[Good::IronOre.index()], 3);
    assert_eq!(w.freight().total_goods()[Good::Steel.index()], 6);
    assert_eq!(w.freight().total_goods()[Good::Tools.index()], 0);
    let mut doc: serde_json::Value = serde_json::from_slice(&w.encode().unwrap()).unwrap();
    doc["accounts"][0]["industry_cash"] = (-1).into();
    assert!(ProductionWorld::decode(&serde_json::to_vec(&doc).unwrap()).is_err());
}

#[test]
fn funded_processor_produces_only_after_arrival_and_pays_households() {
    let mut w = scenario(2)
        .with_accounts(vec![LocalAccounts {
            owner: CountryId(0),
            industry_cash: 150,
            household_cash: 0,
        }])
        .unwrap();
    assert_eq!(w.produce_day().unwrap(), vec![1, 0]);
    w.freight_mut()
        .dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Steel, 2)
        .unwrap();
    w.freight_mut().step().unwrap();
    assert_eq!(w.produce_day().unwrap(), vec![1, 0]);
    w.freight_mut().step().unwrap();
    assert_eq!(w.produce_day().unwrap(), vec![1, 1]);
    assert_eq!(w.accounts().unwrap()[0].industry_cash, 36);
    assert_eq!(w.accounts().unwrap()[0].household_cash, 114);
    assert_eq!(w.freight().total_goods()[Good::Tools.index()], 1);
}

#[test]
fn actual_inputs_travel_before_the_downstream_site_produces() {
    let mut w = scenario(2);
    let before = w.freight().total_goods();
    assert_eq!(w.produce_day().unwrap(), vec![1, 0]);
    assert!(w.produce_day().is_err());
    let produced = w.freight().total_goods();
    assert_eq!(
        produced[Good::IronOre.index()] + 3,
        before[Good::IronOre.index()]
    );
    assert_eq!(produced[Good::Steel.index()], 2);
    assert!(
        w.freight_mut()
            .dispatch(CountryId(0), ProvinceId(0), ProvinceId(2), Good::Steel, 2)
            .is_err()
    );
    w.freight_mut()
        .dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Steel, 2)
        .unwrap();
    assert!(
        w.freight_mut()
            .dispatch(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Steel, 1)
            .is_err()
    );
    let mut restored = ProductionWorld::decode(&w.encode().unwrap()).unwrap();
    for expected in [vec![1, 0], vec![1, 1]] {
        for world in [&mut w, &mut restored] {
            world.freight_mut().step().unwrap();
            assert_eq!(world.produce_day().unwrap(), expected);
        }
        assert_eq!(w, restored);
    }
    let totals = w.freight().total_goods();
    assert_eq!(totals[Good::IronOre.index()], 3);
    assert_eq!(totals[Good::Steel.index()], 4);
    assert_eq!(totals[Good::Tools.index()], 1);
}

#[test]
fn inputs_operating_budgets_and_reserved_storage_bound_production() {
    let mut w = scenario(2);
    assert_eq!(w.produce_day().unwrap(), vec![1, 0]);
    for _ in 0..3 {
        w.freight_mut().step().unwrap();
        w.produce_day().unwrap();
    }
    w.freight_mut().step().unwrap();
    assert_eq!(w.produce_day().unwrap(), vec![0, 0]);
    assert_eq!(w.freight().total_goods()[Good::Steel.index()], 8);
    let mut value: serde_json::Value = serde_json::from_slice(&w.encode().unwrap()).unwrap();
    value["facilities"][0]["owner"] = 9.into();
    assert!(ProductionWorld::decode(&serde_json::to_vec(&value).unwrap()).is_err());
    value["facilities"][0]["owner"] = 0.into();
    value["facilities"][0]["last_day"] = 999.into();
    assert!(ProductionWorld::decode(&serde_json::to_vec(&value).unwrap()).is_err());
    value["facilities"][0]["last_day"] = serde_json::Value::Null;
    assert!(ProductionWorld::decode(&serde_json::to_vec(&value).unwrap()).is_err());
}

#[test]
fn labor_energy_and_inbound_reservations_restrict_output() {
    let warehouse = |id, stock| Warehouse {
        province: ProvinceId(id),
        owner: CountryId(0),
        capacity: 3,
        stock,
        reserve: PerGood::splat(0),
    };
    let link = Link {
        a: ProvinceId(0),
        b: ProvinceId(1),
        capacity: 2,
        travel_days: 2,
        used: 0,
    };
    let freight = FreightWorld::new(
        vec![
            // Warehouses hold ten times their capacity: 27 t of steel leaves
            // three tonnes of room, as the fixture always intended.
            warehouse(0, [0, 0, 3, 27, 0].into()),
            warehouse(1, [0, 0, 3, 2, 0].into()),
        ],
        vec![link],
    )
    .unwrap();
    let mut w = ProductionWorld::new(
        freight,
        vec![Facility::new(
            ProvinceId(0),
            CountryId(0),
            Industry::SteelWorks,
            15,
            6,
            1,
        )],
    )
    .unwrap();
    w.freight_mut()
        .dispatch(CountryId(0), ProvinceId(1), ProvinceId(0), Good::Steel, 2)
        .unwrap();
    // Two incoming tonnes leave too little room for a two-tonne output.
    assert_eq!(w.produce_day().unwrap(), vec![0]);
    w.freight_mut().step().unwrap();
    assert_eq!(w.produce_day().unwrap(), vec![0]);
    assert_eq!(w.freight().total_goods()[Good::Steel.index()], 29);

    let freight = FreightWorld::new(vec![warehouse(0, [0, 0, 3, 0, 0].into())], vec![]).unwrap();
    let mut underpowered = ProductionWorld::new(
        freight,
        vec![Facility::new(
            ProvinceId(0),
            CountryId(0),
            Industry::SteelWorks,
            15,
            5,
            1,
        )],
    )
    .unwrap();
    assert_eq!(underpowered.produce_day().unwrap(), vec![0]);
    assert_eq!(
        underpowered.freight().total_goods()[Good::IronOre.index()],
        3
    );
}
