use statecraft_sim::{
    Build, Command, CountryId, Good, Industry, ProvinceId, STOCK_CAPACITY, Simulation,
    inventory_migration::{StockAllocation, activate_local_freight},
    persistence,
    provincial_freight::Link,
    small_world,
};

fn local_world() -> statecraft_sim::World {
    let mut world = small_world();
    let mut allocations: Vec<_> = world
        .provinces
        .iter()
        .map(|p| StockAllocation {
            province: p.id,
            owner: p.owner,
            capacity: STOCK_CAPACITY,
            stock: [0; 5],
        })
        .collect();
    for c in &world.countries {
        // Put Aster's steel in its second province; all other stocks go to a first province.
        let first = allocations.iter().position(|a| a.owner == c.id).unwrap();
        allocations[first].stock = c.stock;
        if c.id == CountryId(0) {
            allocations[first].stock[Good::Steel.index()] = 0;
            allocations[1].stock[Good::Steel.index()] = c.stock[Good::Steel.index()];
        }
    }
    let before = world.total_goods();
    activate_local_freight(
        &mut world,
        &allocations,
        vec![Link {
            a: ProvinceId(0),
            b: ProvinceId(1),
            capacity: 2,
            travel_days: 2,
            used: 0,
        }],
    )
    .unwrap();
    assert_eq!(before, world.total_goods());
    world
}

#[test]
fn campaign_factory_requires_physical_delivery_and_replays_in_transit() {
    let mut sim = Simulation::new(local_world());
    let money = sim.world.total_money();
    let initial = sim.world.total_goods();
    assert!(
        sim.command(Command::Build {
            actor: CountryId(0),
            province: ProvinceId(0),
            build: Build::Grid
        })
        .is_err()
    );
    assert!(
        sim.command(Command::SetTrade {
            actor: CountryId(0),
            open: true
        })
        .is_err()
    );
    assert!(
        sim.dispatch_local(CountryId(0), ProvinceId(1), ProvinceId(0), Good::Steel, 3)
            .is_err()
    );
    assert!(
        sim.dispatch_local(CountryId(1), ProvinceId(1), ProvinceId(0), Good::Steel, 1)
            .is_err()
    );
    assert!(
        sim.dispatch_local(CountryId(0), ProvinceId(1), ProvinceId(2), Good::Steel, 1)
            .is_err()
    );
    sim.dispatch_local(CountryId(0), ProvinceId(1), ProvinceId(0), Good::Steel, 2)
        .unwrap();
    assert_eq!(sim.world.total_goods(), initial);
    let saved = persistence::encode(&sim.world).unwrap();
    let mut resumed = Simulation::new(persistence::decode(&saved).unwrap());
    sim.step();
    resumed.step();
    assert_eq!(sim.world, resumed.world);
    assert_eq!(
        sim.world.provinces[0].last_batches[Industry::ToolWorks.index()],
        0
    );
    sim.step();
    resumed.step();
    assert_eq!(sim.world, resumed.world);
    assert_eq!(
        sim.world.provinces[0].last_batches[Industry::ToolWorks.index()],
        1
    );
    assert!(sim.world.countries[0].report.wages > 0);
    assert_eq!(sim.world.total_money(), money);
    for _ in 0..30 {
        sim.step();
        resumed.step();
        assert_eq!(sim.world, resumed.world);
        persistence::validate(&sim.world).unwrap();
        assert_eq!(sim.world.total_money(), money);
    }
    for good in Good::ALL {
        let i = good.index();
        assert_eq!(
            initial[i] + sim.world.ledger.produced[i],
            sim.world.total_goods()[i]
                + sim.world.ledger.recipe_inputs[i]
                + sim.world.ledger.consumed[i]
                + sim.world.ledger.construction[i]
        );
    }
}

#[test]
fn rejects_duplicate_stock_and_unsafe_ownership_changes() {
    let world = local_world();
    let mut damaged = world.clone();
    damaged.countries[0].stock[0] = 1;
    assert!(persistence::encode(&damaged).is_err());
    let mut changed = world.clone();
    assert!(changed.assign_owner(ProvinceId(0), CountryId(1)).is_err());
    let mut doc: serde_json::Value =
        serde_json::from_str(&persistence::encode(&world).unwrap()).unwrap();
    doc["world"]["local_freight"]["day"] = 1.into();
    assert!(persistence::decode(&serde_json::to_string(&doc).unwrap()).is_err());
}

#[test]
fn checkpoints_use_distinct_rulesets_and_stop_at_day_limit() {
    let world = local_world();
    let mut local: serde_json::Value =
        serde_json::from_str(&persistence::encode(&world).unwrap()).unwrap();
    assert_eq!(local["ruleset"], "foundation-local-freight-1");
    local["ruleset"] = "foundation-1".into();
    assert!(persistence::decode(&local.to_string()).is_err());
    let mut legacy: serde_json::Value =
        serde_json::from_str(&persistence::encode(&small_world()).unwrap()).unwrap();
    assert_eq!(legacy["ruleset"], "foundation-1");
    legacy["ruleset"] = "foundation-local-freight-1".into();
    assert!(persistence::decode(&legacy.to_string()).is_err());
    local["ruleset"] = "foundation-local-freight-1".into();
    local["world"]["day"] = 10_000_000_u64.into();
    local["world"]["local_freight"]["day"] = 10_000_000_u64.into();
    let world = persistence::decode(&local.to_string()).unwrap();
    let mut sim = Simulation::new(world.clone());
    sim.step();
    assert_eq!(sim.world, world);
}

#[test]
fn failed_activation_does_not_move_national_stock() {
    let mut world = small_world();
    let before = world.clone();
    assert!(activate_local_freight(&mut world, &[], vec![]).is_err());
    assert_eq!(world, before);
}

#[test]
fn same_country_producers_share_target_with_stock_in_transit_and_staged_output() {
    let mut world = small_world();
    world.countries[0].stock[Good::Grain.index()] = 9;
    world.provinces[0].industries = [1, 0, 0, 0, 0];
    world.provinces[1].industries = [1, 0, 0, 0, 0];
    let mut allocations: Vec<_> = world
        .provinces
        .iter()
        .map(|p| StockAllocation {
            province: p.id,
            owner: p.owner,
            capacity: STOCK_CAPACITY,
            stock: [0; 5],
        })
        .collect();
    for c in &world.countries {
        allocations
            .iter_mut()
            .find(|a| a.owner == c.id)
            .unwrap()
            .stock = c.stock;
    }
    activate_local_freight(
        &mut world,
        &allocations,
        vec![Link {
            a: ProvinceId(0),
            b: ProvinceId(1),
            capacity: 9,
            travel_days: 3,
            used: 0,
        }],
    )
    .unwrap();
    let mut sim = Simulation::new(world);
    sim.dispatch_local(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Grain, 9)
        .unwrap();
    let saved = persistence::encode(&sim.world).unwrap();
    let mut resumed = Simulation::new(persistence::decode(&saved).unwrap());
    let money = sim.world.total_money();
    sim.step();
    resumed.step();
    assert_eq!(sim.world, resumed.world);
    // Grain's national target is 12; nine tonnes are in transit. One batch
    // of three may be staged across both provinces, not one target per site.
    assert_eq!(
        sim.world.countries[0].report.produced[Good::Grain.index()],
        3
    );
    assert_eq!(sim.world.total_money(), money);
    assert_eq!(sim.world.local_freight.as_ref().unwrap().cargo().len(), 1);
    sim.step();
    resumed.step();
    assert_eq!(sim.world, resumed.world);
    assert_eq!(
        sim.world.countries[0].report.produced[Good::Grain.index()],
        0
    );
    assert_eq!(sim.world.total_money(), money);
}
