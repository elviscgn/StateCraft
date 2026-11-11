use statecraft_sim::{plant_freight::Terminal, *};

const ACTOR: CountryId = CountryId(0);
const SITE: ProvinceId = ProvinceId(0);
const WORKSHOP: Build = Build::MachineToolWorkshop;

// A small, isolated Earth campaign with no machine tools anywhere. Authored
// supplies are counted before the conservation baseline; no live save is used.
fn fixture() -> World {
    let mut w = small_world();
    w.map = MapKind::Earth;
    w.choose_nation(ACTOR).unwrap();
    for c in &mut w.countries {
        c.ai = false;
        c.trade_open = false;
        c.stock.fill(0);
    }
    for p in &mut w.provinces {
        p.industries.fill(0);
    }
    let c = &mut w.countries[0];
    c.stock = PerGood::with(&[
        (Good::Steel, 500),
        (Good::Tools, 500),
        (Good::Cement, 10),
        (Good::Concrete, 10),
        (Good::Bread, 500),
    ]);
    c.treasury = 100_000;
    c.industry_cash = 100_000;
    c.society.active = true;
    c.society.skills = 600_000;
    w.market.prices[Good::MachineTools] = Good::MachineTools.base_price() * 4;
    w.provinces[0].road_access = 1;
    w.provinces[0].energy = 1000;
    w.provinces[0].geometry = vec![GeoPolygon {
        rings: vec![vec![[0, 0], [100_000, 0], [100_000, 100_000], [0, 100_000]]],
    }];
    campaign_logistics::migrate_earth(&mut w).unwrap();
    w
}
fn terminal(unit: u16) -> Terminal {
    Terminal {
        workshop: true,
        unit,
        province: SITE,
        industry: Some(Industry(Good::MachineTools)),
    }
}
fn build(sim: &mut Simulation, build: Build) -> Result<(), String> {
    sim.command(Command::Build {
        actor: ACTOR,
        province: SITE,
        build,
    })
}
fn reconcile(w: &World, initial: PerGood<u64>, money: Money) {
    persistence::validate(w).unwrap();
    assert_eq!(w.total_money(), money);
    for g in Good::ALL {
        assert_eq!(
            initial[g] + w.ledger.produced[g],
            w.total_goods()[g]
                + w.ledger.recipe_inputs[g]
                + w.ledger.consumed[g]
                + w.ledger.construction[g]
                + w.ledger.spoiled[g],
            "{}",
            g.name()
        );
    }
}

#[test]
fn workshop_bootstraps_from_zero_machine_tools_with_paid_materials_and_exact_serialized_continuation()
 {
    let w = fixture();
    assert_eq!(w.total_goods()[Good::MachineTools], 0);
    let goods = w.total_goods();
    let money = w.total_money();
    let mut sim = Simulation::new(w);
    let quote = sim.world.build_quote(ACTOR, SITE, WORKSHOP).unwrap();
    let treasury = sim.world.countries[0].treasury;
    let firms = sim.world.countries[0].industry_cash;
    build(&mut sim, WORKSHOP).unwrap();
    assert_eq!(sim.world.countries[0].treasury, treasury - quote);
    assert_eq!(sim.world.countries[0].industry_cash, firms + quote);
    assert_eq!(
        sim.world.provinces[0]
            .construction
            .as_ref()
            .unwrap()
            .days_left,
        120
    );
    for g in Good::ALL {
        assert_eq!(
            sim.world.ledger.construction[g],
            u64::from(WORKSHOP.materials(0)[g])
        );
    }
    for _ in 0..119 {
        sim.step();
    }
    assert_eq!(sim.world.provinces[0].machine_tool_workshops, 0);
    assert_eq!(sim.world.total_goods()[Good::MachineTools], 0);
    let mut restored =
        Simulation::new(serde_json::from_str(&serde_json::to_string(&sim.world).unwrap()).unwrap());
    // Completion does not silently attach the new workshop to road access.
    for _ in 0..5 {
        sim.step();
        restored.step();
        assert_eq!(sim.world, restored.world);
    }
    assert_eq!(sim.world.ledger.produced[Good::MachineTools], 0);
    let d = sim.world.plant_freight.depot_index(terminal(0)).unwrap();
    assert!(sim.world.plant_freight.depots[d].requires_connection);
    assert_eq!(
        sim.world.plant_freight.depots[d].status,
        Bottleneck::Freight
    );
    for s in [&mut sim, &mut restored] {
        s.build_plant_route(
            ACTOR,
            plant_freight::PlantFreight::hub(SITE),
            terminal(0),
            plant_freight::Mode::Road,
            vec![
                plant_freight::Point { x: 1000, z: -1000 },
                plant_freight::Point { x: 2000, z: -2000 },
            ],
        )
        .unwrap();
    }
    let mut ran = false;
    for _ in 0..24 {
        sim.step();
        restored.step();
        assert_eq!(sim.world, restored.world);
        reconcile(&sim.world, goods, money);
        let p = &sim.world.provinces[0];
        assert_eq!(p.machine_tool_workshops, 1);
        assert!(p.workshop_last_batches <= 1);
        let d = sim.world.plant_freight.depot_index(terminal(0)).unwrap();
        let depot = &sim.world.plant_freight.depots[d];
        if depot.last_batches == 1 {
            ran = true;
            assert!(p.energy_used >= goods::MACHINE_TOOL_WORKSHOP.energy);
            assert!(
                p.workers_used >= society::workers_per_batch(40, sim.world.countries[0].labour())
            );
            assert!(sim.world.countries[0].report.wages > 0);
        }
    }
    assert!(
        ran,
        "delivered steel and ordinary tools must run the workshop"
    );
    assert!(sim.world.ledger.produced[Good::MachineTools] > 0);
    assert!(sim.world.ledger.recipe_inputs[Good::Steel] >= 4);
    assert!(sim.world.ledger.recipe_inputs[Good::Tools] >= 1);
    assert!(
        sim.world.province_stock(SITE)[Good::MachineTools] > 0,
        "output must be collected to the construction warehouse"
    );
    assert_eq!(sim.world.provinces[0].industries[Good::MachineTools], 0);
}

#[test]
fn workshop_rejections_are_atomic_for_materials_cash_skills_ownership_and_limits() {
    let w = fixture();
    let mut cases = vec![];
    let mut missing = w.clone();
    // Change the authored fixture through serde because warehouse stock is private.
    let mut value = serde_json::to_value(&missing).unwrap();
    value["local_freight"]["warehouses"][0]["stock"]["Tools"] = 0.into();
    missing = serde_json::from_value(value).unwrap();
    cases.push(missing);
    let mut poor = w.clone();
    poor.countries[0].treasury = 0;
    cases.push(poor);
    let mut unskilled = w.clone();
    unskilled.countries[0].society.skills = 0;
    cases.push(unskilled);
    let mut full = w.clone();
    full.provinces[0].machine_tool_workshops = MAX_LEVEL;
    cases.push(full);
    for world in cases {
        let mut sim = Simulation::new(world.clone());
        assert!(build(&mut sim, WORKSHOP).is_err());
        assert_eq!(sim.world, world);
    }
    let mut sim = Simulation::new(w.clone());
    assert!(
        sim.command(Command::Build {
            actor: CountryId(1),
            province: SITE,
            build: WORKSHOP
        })
        .is_err()
    );
    assert_eq!(sim.world, w);
}

#[test]
fn workshop_and_advanced_works_keep_distinct_stores_recipes_and_save_limits() {
    let mut w = fixture();
    w.provinces[0].machine_tool_workshops = 2;
    w.provinces[0].industries[Good::MachineTools] = 1;
    w.companies.push(enterprise::Company {
        home: CountryId(1),
        province: SITE,
        industry: Industry(Good::MachineTools),
        levels: 1,
        invested: 1_000,
        profit_month: 0,
        profit_last: 0,
        repatriated: 0,
    });
    let goods = w.total_goods();
    let money = w.total_money();
    let mut sim = Simulation::new(w);
    for _ in 0..6 {
        sim.step();
        reconcile(&sim.world, goods, money);
    }
    // Private works in the led country pass to the state, so no company can
    // claim the public workshop's output.
    assert!(
        sim.world.companies.iter().all(|c| c.province != SITE),
        "the led country's private works pass to the state"
    );
    let standard = Terminal {
        workshop: false,
        ..terminal(0)
    };
    let d = sim.world.plant_freight.depot_index(standard).unwrap();
    assert_eq!(
        sim.world.plant_freight.depots[d].last_batches, 0,
        "ordinary tools cannot feed the advanced recipe"
    );
    for unit in 0..2 {
        let d = sim.world.plant_freight.depot_index(terminal(unit)).unwrap();
        assert!(sim.world.plant_freight.depots[d].last_batches <= 1);
    }
    assert_eq!(
        terminal(0).recipe(MapKind::Earth).unwrap().inputs,
        &[(Good::Steel, 4), (Good::Tools, 1)]
    );
    let mut bad = sim.world.clone();
    let d = bad.plant_freight.depot_index(terminal(0)).unwrap();
    bad.plant_freight.depots[d].last_batches = 2;
    assert!(persistence::validate(&bad).is_err());
    bad = sim.world.clone();
    bad.plant_freight.depots[d].terminal.industry = Some(Industry(Good::Cars));
    assert!(persistence::validate(&bad).is_err());
    sim.command(Command::Demolish {
        actor: ACTOR,
        province: SITE,
        build: WORKSHOP,
    })
    .unwrap();
    reconcile(&sim.world, goods, money);
    let mut restored =
        Simulation::new(serde_json::from_str(&serde_json::to_string(&sim.world).unwrap()).unwrap());
    for _ in 0..5 {
        sim.step();
        restored.step();
        assert_eq!(sim.world, restored.world);
        reconcile(&sim.world, goods, money);
    }
}

#[test]
fn earth_workshop_checkpoint_keeps_buffers_cargo_and_legacy_defaults() {
    let mut w = earth_world();
    let actor = w.player();
    w.choose_nation(actor).unwrap();
    w.provinces[0].machine_tool_workshops = 1;
    let mut stock = w.province_stock(SITE);
    stock[Good::Steel] = 100;
    stock[Good::Tools] = 50;
    let mut json = serde_json::to_value(w).unwrap();
    json["local_freight"]["warehouses"][0]["stock"] = serde_json::to_value(stock).unwrap();
    w = serde_json::from_value(json).unwrap();
    let initial = w.total_goods();
    let money = w.total_money();
    let mut sim = Simulation::new(w);
    sim.step();
    let raw = persistence::encode(&sim.world).unwrap();
    let mut restored = Simulation::new(persistence::decode(&raw).unwrap());
    for _ in 0..6 {
        sim.step();
        restored.step();
        assert_eq!(sim.world, restored.world);
        reconcile(&sim.world, initial, money);
    }
    let legacy = earth_world();
    let raw = persistence::encode(&legacy).unwrap();
    assert!(!raw.contains("machine_tool_workshops"));
    assert!(!raw.contains("workshop_last_batches"));
    assert!(!raw.contains("\"workshop\""));
    assert_eq!(persistence::decode(&raw).unwrap(), legacy);
}

#[test]
fn non_player_workshops_use_the_existing_foreign_transport_abstraction() {
    let mut w = fixture();
    let foreign = CountryId(1);
    w.assign_owner(SITE, foreign).unwrap();
    let goods = w.total_goods();
    let money = w.total_money();
    let mut sim = Simulation::new(w);
    sim.command(Command::Build {
        actor: foreign,
        province: SITE,
        build: WORKSHOP,
    })
    .unwrap();
    for _ in 0..135 {
        sim.step();
    }
    let depot = sim.world.plant_freight.depot_index(terminal(0)).unwrap();
    assert!(!sim.world.plant_freight.depots[depot].requires_connection);
    assert!(sim.world.ledger.produced[Good::MachineTools] > 0);
    reconcile(&sim.world, goods, money);
}
