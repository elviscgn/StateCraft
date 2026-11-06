use statecraft_sim::{
    Build, Command, CountryId, Good, Industry, ProvinceId, STOCK_CAPACITY, Simulation,
    inventory_migration::{StockAllocation, activate_local_freight},
    persistence,
    provincial_freight::Link,
    small_world,
};
use statecraft_sim::{PerGood, World};

fn local_world() -> statecraft_sim::World {
    let mut world = small_world();
    let mut allocations: Vec<_> = world
        .provinces
        .iter()
        .map(|p| StockAllocation {
            province: p.id,
            owner: p.owner,
            capacity: STOCK_CAPACITY,
            stock: PerGood::splat(0),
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

fn household_world(pop1: u32, cash: i64, first_food: u32) -> statecraft_sim::World {
    let mut world = small_world();
    for province in &mut world.provinces {
        province.industries = PerGood::splat(0);
    }
    world.settlements[0].population = 500;
    world.settlements[1].population = pop1;
    world.countries[0].stock[Good::Bread.index()] = 10;
    world.countries[0].stock[Good::Tools.index()] = 0;
    world.countries[0].household_cash = cash;
    world.countries[0].industry_cash = 20_000;
    let mut allocations: Vec<_> = world
        .provinces
        .iter()
        .map(|p| StockAllocation {
            province: p.id,
            owner: p.owner,
            capacity: STOCK_CAPACITY,
            stock: PerGood::splat(0),
        })
        .collect();
    for country in &world.countries {
        allocations
            .iter_mut()
            .find(|a| a.owner == country.id)
            .unwrap()
            .stock = country.stock;
    }
    allocations[0].stock[Good::Bread.index()] = first_food;
    allocations[1].stock[Good::Bread.index()] = 10 - first_food;
    activate_local_freight(
        &mut world,
        &allocations,
        vec![Link {
            a: ProvinceId(0),
            b: ProvinceId(1),
            capacity: 5,
            travel_days: 2,
            used: 0,
        }],
    )
    .unwrap();
    world
}

#[test]
fn local_households_need_actual_delivery_and_resume_exactly() {
    let mut sim = Simulation::new(household_world(0, 1000, 0));
    let initial = sim.world.total_goods();
    let money = sim.world.total_money();
    sim.dispatch_local(CountryId(0), ProvinceId(1), ProvinceId(0), Good::Bread, 5)
        .unwrap();
    let mut restored =
        Simulation::new(persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap());
    sim.step();
    restored.step();
    assert_eq!(sim.world, restored.world);
    assert_eq!(
        sim.world.countries[0].report.household_consumed[Good::Bread.index()],
        0
    );
    assert_eq!(sim.world.countries[0].report.unmet_food, 5);
    sim.step();
    restored.step();
    assert_eq!(sim.world, restored.world);
    assert_eq!(
        sim.world.countries[0].report.household_consumed[Good::Bread.index()],
        5
    );
    assert_eq!(sim.world.countries[0].report.unmet_food, 0);
    let paid = 5 * sim.world.market.prices[Good::Bread.index()];
    assert_eq!(sim.world.countries[0].report.sales, paid);
    assert_eq!(sim.world.countries[0].report.tax, paid / 5);
    assert_eq!(sim.world.total_money(), money);
    for good in Good::ALL {
        let i = good.index();
        assert_eq!(
            initial[i] + sim.world.ledger.produced[i],
            sim.world.total_goods()[i]
                + sim.world.ledger.recipe_inputs[i]
                + sim.world.ledger.consumed[i]
                + sim.world.ledger.construction[i]
                + sim.world.ledger.spoiled[i]
        );
    }
}

#[test]
fn local_purchases_share_cash_and_rotate_province_priority() {
    let price = small_world().market.prices[Good::Bread.index()];
    let mut sim = Simulation::new(household_world(500, 3 * price, 5));
    let money = sim.world.total_money();
    sim.step();
    let c = &sim.world.countries[0];
    assert_eq!(c.report.household_consumed[Good::Bread.index()], 3);
    assert_eq!(c.report.unmet_food, 7);
    assert_eq!(c.report.sales, 3 * price);
    assert_eq!(c.report.tax, 3 * price / 5);
    let warehouses = sim.world.local_freight.as_ref().unwrap().warehouses();
    assert_eq!(
        warehouses
            .iter()
            .find(|w| w.province == ProvinceId(0))
            .unwrap()
            .stock[Good::Bread.index()],
        5
    );
    assert_eq!(
        warehouses
            .iter()
            .find(|w| w.province == ProvinceId(1))
            .unwrap()
            .stock[Good::Bread.index()],
        2
    );
    assert_eq!(sim.world.total_money(), money);
    persistence::validate(&sim.world).unwrap();
}

#[test]
fn apportioned_demand_does_not_follow_goods_to_other_provinces() {
    let mut sim = Simulation::new(household_world(1, 1000, 5));
    sim.step();
    let country = &sim.world.countries[0];
    // 501 people require six food. The one-person province receives no whole
    // tonne in this day's apportionment, even though it has food in stock.
    assert_eq!(country.report.household_consumed[Good::Bread.index()], 5);
    assert_eq!(country.report.unmet_food, 1);
    let freight = sim.world.local_freight.as_ref().unwrap();
    assert_eq!(
        freight
            .warehouses()
            .iter()
            .find(|w| w.province == ProvinceId(1))
            .unwrap()
            .stock[Good::Bread.index()],
        5
    );

    let mut no_people = household_world(0, 1000, 5);
    no_people.settlements[0].population = 0;
    let mut sim = Simulation::new(no_people);
    sim.step();
    assert_eq!(
        sim.world.countries[0].report.household_consumed[Good::Bread.index()],
        0
    );
    assert_eq!(sim.world.countries[0].report.unmet_food, 0);
}

#[test]
fn campaign_factory_requires_physical_delivery_and_replays_in_transit() {
    let mut sim = Simulation::new(local_world());
    let money = sim.world.total_money();
    let initial = sim.world.total_goods();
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
                + sim.world.ledger.spoiled[i]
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

/// What a current world becomes when read under a pre-catalogue ruleset, whose
/// per-industry lists put the mine before food works.
fn as_five_good(world: &World) -> World {
    let mut w = world.clone();
    for p in &mut w.provinces {
        p.industries.swap(1, 2);
        p.status.swap(1, 2);
        p.last_batches.swap(1, 2);
        p.neglected.swap(1, 2);
    }
    w
}
#[test]
fn checkpoints_use_distinct_rulesets_and_stop_at_day_limit() {
    let world = local_world();
    let mut local: serde_json::Value =
        serde_json::from_str(&persistence::encode(&world).unwrap()).unwrap();
    assert_eq!(local["ruleset"], "foundation-local-freight-5");
    local["ruleset"] = "foundation-local-freight-1".into();
    assert_eq!(
        persistence::decode(&local.to_string()).unwrap(),
        as_five_good(&world)
    );
    local["ruleset"] = "foundation-local-freight-2".into();
    assert_eq!(
        persistence::decode(&local.to_string()).unwrap(),
        as_five_good(&world)
    );
    local["ruleset"] = "foundation-1".into();
    assert!(persistence::decode(&local.to_string()).is_err());
    let mut legacy: serde_json::Value =
        serde_json::from_str(&persistence::encode(&small_world()).unwrap()).unwrap();
    assert_eq!(legacy["ruleset"], "foundation-2");
    legacy["ruleset"] = "foundation-local-freight-1".into();
    assert!(persistence::decode(&legacy.to_string()).is_err());
    local["ruleset"] = "foundation-local-freight-3".into();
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
fn construction_requires_delivered_local_materials_and_pays_once() {
    let mut world = local_world();
    for p in &mut world.provinces {
        p.industries = PerGood::splat(0);
    }
    for s in &mut world.settlements {
        s.population = 0;
    }
    let mut sim = Simulation::new(world);
    let build = Command::Build {
        actor: CountryId(0),
        province: ProvinceId(0),
        build: Build::Grid,
    };
    let foreign = Command::Build {
        actor: CountryId(0),
        province: ProvinceId(2),
        build: Build::Grid,
    };
    let before = sim.world.clone();
    assert!(sim.command(foreign).is_err());
    assert!(sim.command(build).is_err());
    assert_eq!(sim.world, before);
    let money = sim.world.total_money();
    let goods = sim.world.total_goods();
    for _ in 0..3 {
        sim.dispatch_local(CountryId(0), ProvinceId(1), ProvinceId(0), Good::Steel, 2)
            .unwrap();
        assert!(sim.command(build).is_err());
        sim.step();
    }
    // Two tonnes remain in transit; only four are available locally.
    assert!(sim.command(build).is_err());
    let checkpoint = persistence::encode(&sim.world).unwrap();
    let mut resumed = Simulation::new(persistence::decode(&checkpoint).unwrap());
    sim.step();
    resumed.step();
    assert_eq!(sim.world, resumed.world);
    let price = sim
        .world
        .build_quote(CountryId(0), ProvinceId(0), Build::Grid)
        .unwrap();
    let mut insolvent = Simulation::new(sim.world.clone());
    insolvent.world.countries[0].treasury = price - 1;
    let before = insolvent.world.clone();
    assert!(insolvent.command(build).is_err());
    assert_eq!(insolvent.world, before);
    let treasury = sim.world.countries[0].treasury;
    let industry_cash = sim.world.countries[0].industry_cash;
    let previous_level = sim.world.provinces[0].grid_level;
    sim.command(build).unwrap();
    resumed.command(build).unwrap();
    assert_eq!(sim.world, resumed.world);
    assert_eq!(sim.world.countries[0].treasury, treasury - price);
    assert_eq!(sim.world.countries[0].industry_cash, industry_cash + price);
    assert_eq!(sim.world.total_money(), money);
    assert_eq!(sim.world.ledger.construction[Good::Steel.index()], 6);
    assert_eq!(sim.world.ledger.construction[Good::Tools.index()], 2);
    for g in Good::ALL {
        let i = g.index();
        assert_eq!(
            goods[i],
            sim.world.total_goods()[i]
                + sim.world.ledger.construction[i]
                + sim.world.ledger.spoiled[i]
        );
    }
    let before_duplicate = sim.world.clone();
    assert!(sim.command(build).is_err());
    assert_eq!(sim.world, before_duplicate);
    let checkpoint = persistence::encode(&sim.world).unwrap();
    let mut doc: serde_json::Value = serde_json::from_str(&checkpoint).unwrap();
    doc["world"]["provinces"][0]["construction"]["days_left"] = 0.into();
    assert!(persistence::decode(&doc.to_string()).is_err());
    doc = serde_json::from_str(&checkpoint).unwrap();
    doc["ruleset"] = "foundation-local-freight-2".into();
    assert!(persistence::decode(&doc.to_string()).is_err());
    resumed = Simulation::new(persistence::decode(&checkpoint).unwrap());
    sim.advance(4);
    resumed.advance(4);
    assert_eq!(sim.world, resumed.world);
    assert_eq!(sim.world.provinces[0].grid_level, previous_level);
    sim.step();
    resumed.step();
    assert_eq!(sim.world, resumed.world);
    assert_eq!(sim.world.provinces[0].grid_level, previous_level + 1);
    assert!(sim.world.provinces[0].construction.is_none());
    assert_eq!(sim.world.total_money(), money);
}

#[test]
fn same_country_producers_share_target_with_stock_in_transit_and_staged_output() {
    let mut world = small_world();
    world.countries[0].stock[Good::Wheat.index()] = 9;
    world.provinces[0].industries = [1, 0, 0, 0, 0].into();
    world.provinces[1].industries = [1, 0, 0, 0, 0].into();
    let mut allocations: Vec<_> = world
        .provinces
        .iter()
        .map(|p| StockAllocation {
            province: p.id,
            owner: p.owner,
            capacity: STOCK_CAPACITY,
            stock: PerGood::splat(0),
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
    sim.dispatch_local(CountryId(0), ProvinceId(0), ProvinceId(1), Good::Wheat, 9)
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
        sim.world.countries[0].report.produced[Good::Wheat.index()],
        3
    );
    assert_eq!(sim.world.total_money(), money);
    assert_eq!(sim.world.local_freight.as_ref().unwrap().cargo().len(), 1);
    sim.step();
    resumed.step();
    assert_eq!(sim.world, resumed.world);
    assert_eq!(
        sim.world.countries[0].report.produced[Good::Wheat.index()],
        0
    );
    assert_eq!(sim.world.total_money(), money);
}
