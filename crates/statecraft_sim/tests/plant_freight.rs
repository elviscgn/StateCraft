use statecraft_sim::*;

#[test]
fn chosen_earth_buffers_and_filtered_quotes_continue_exactly_after_a_checkpoint() {
    let mut w = earth_world();
    let player = w.player();
    w.choose_nation(player).unwrap();
    let p = w.provinces.iter().find(|p| p.owner == player).unwrap().id;
    // Authored fixture capital and stock, all counted before the invariant baseline.
    w.provinces[p.0 as usize].industries[Good::Cars.index()] = 1;
    let mut stock = w.province_stock(p);
    for &(g, _) in Industry(Good::Cars).recipe_on(MapKind::Earth).inputs {
        stock[g] = 100;
    }
    let mut authored = serde_json::to_value(&w).unwrap();
    authored["local_freight"]["warehouses"][p.0 as usize]["stock"] =
        serde_json::to_value(stock).unwrap();
    w = serde_json::from_value(authored).unwrap();
    let goods = w.total_goods();
    let money = w.total_money();
    let mut sim = Simulation::new(w);
    for _ in 0..5 {
        sim.step();
    }
    assert!(
        sim.world
            .plant_freight
            .index(p, Industry(Good::Cars))
            .is_some()
    );
    let raw = persistence::encode(&sim.world).unwrap();
    assert!(raw.contains("earth-provincial-11"));
    assert_eq!(
        persistence::decode(&raw.replace("earth-provincial-11", "earth-provincial-10")).unwrap(),
        sim.world
    );
    let mut restored = Simulation::new(persistence::decode(&raw).unwrap());
    for _ in 0..5 {
        sim.step();
        restored.step();
        assert_eq!(sim.world, restored.world);
        persistence::validate(&sim.world).unwrap();
        assert_eq!(sim.world.total_money(), money);
        for g in Good::ALL {
            assert_eq!(
                goods[g] + sim.world.ledger.produced[g],
                sim.world.total_goods()[g]
                    + sim.world.ledger.recipe_inputs[g]
                    + sim.world.ledger.consumed[g]
                    + sim.world.ledger.construction[g]
                    + sim.world.ledger.spoiled[g],
                "{}",
                g.name()
            );
        }
    }
}

#[test]
fn previous_earth_saves_keep_their_stocks_and_layout_checksum_before_the_first_step() {
    let w = earth_world();
    let checksum = w.checksum();
    let mut raw: serde_json::Value =
        serde_json::from_str(&persistence::encode(&w).unwrap()).unwrap();
    raw["ruleset"] = "earth-provincial-3".into();
    let world = raw["world"].as_object_mut().unwrap();
    assert!(world.remove("plant_freight").is_none());
    let market = world.get_mut("market").unwrap().as_object_mut().unwrap();
    assert!(market.remove("quote_remainder").is_none());
    assert!(market.remove("quote_pressure").is_none());
    let loaded = persistence::decode(&raw.to_string()).unwrap();
    assert_eq!(loaded, w);
    assert_eq!(loaded.checksum(), checksum);
}

#[test]
fn version_four_complex_save_keeps_stock_and_splits_empty_individual_factories() {
    let mut w = earth_world();
    let player = w.player();
    w.provinces[0].industries[Good::Cars.index()] = 2;
    w.choose_nation(player).unwrap();
    let terminal = plant_freight::Terminal {
        workshop: false,
        province: ProvinceId(0),
        industry: Some(Industry(Good::Cars)),
        unit: 0,
    };
    w.plant_freight.depots.push(plant_freight::Depot {
        requires_connection: false,
        terminal,
        stock: PerGood::with(&[(Good::Engines, 37)]),
        last_batches: 0,
        status: Bottleneck::Idle,
    });
    let checksum = w.checksum();
    let mut raw: serde_json::Value =
        serde_json::from_str(&persistence::encode(&w).unwrap()).unwrap();
    raw["ruleset"] = "earth-provincial-4".into();
    let old = raw["world"]["plant_freight"]["depots"][0]
        .as_object_mut()
        .unwrap();
    assert!(!old.contains_key("last_batches"));
    assert!(!old["terminal"].as_object().unwrap().contains_key("unit"));
    let loaded = persistence::decode(&raw.to_string()).unwrap();
    assert_eq!(loaded.checksum(), checksum);
    assert_eq!(loaded.total_goods(), w.total_goods());
    let mut sim = Simulation::new(loaded);
    sim.step();
    let second = plant_freight::Terminal {
        workshop: false,
        unit: 1,
        ..terminal
    };
    let second = sim.world.plant_freight.depot_index(second).unwrap();
    assert_eq!(
        sim.world.plant_freight.depots[second].stock,
        PerGood::splat(0)
    );
    persistence::validate(&sim.world).unwrap();
}
