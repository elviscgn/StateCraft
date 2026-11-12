use statecraft_sim::*;
use std::{fs, path::PathBuf};

fn controlled() -> Simulation {
    let mut world = small_world();
    for c in &mut world.countries {
        c.ai = false;
        c.trade_open = false;
    }
    Simulation::new(world)
}

fn inert() -> Simulation {
    let mut sim = controlled();
    for p in &mut sim.world.provinces {
        p.industries.fill(0);
    }
    for s in &mut sim.world.settlements {
        s.population = 0;
    }
    for c in &mut sim.world.countries {
        c.stock.fill(0);
        c.trade_open = true;
    }
    sim
}

#[test]
fn repeated_commands_and_save_continuation_are_exact() {
    let mut a = Simulation::default();
    let mut b = Simulation::default();
    let build = Command::Build {
        actor: PLAYER,
        province: ProvinceId(1),
        build: Build::Industry(Industry::Farm),
    };
    a.command(build).unwrap();
    b.command(build).unwrap();
    a.advance(120);
    b.advance(120);
    assert_eq!(a.world, b.world);
    assert_eq!(a.world.checksum(), b.world.checksum());
    let raw = persistence::encode(&a.world).unwrap();
    let mut loaded = Simulation::new(persistence::decode(&raw).unwrap());
    a.advance(365);
    loaded.advance(365);
    assert_eq!(a.world, loaded.world);
}

#[test]
fn all_physical_goods_reconcile_through_production_trade_consumption_and_construction() {
    let mut sim = Simulation::default();
    let initial = sim.world.total_goods();
    sim.command(Command::Build {
        actor: PLAYER,
        province: ProvinceId(1),
        build: Build::Industry(Industry::Farm),
    })
    .unwrap();
    for _ in 0..1_000 {
        sim.step();
        let total = sim.world.total_goods();
        for g in Good::ALL {
            let gi = g.index();
            assert_eq!(
                initial[gi] + sim.world.ledger.produced[gi],
                total[gi]
                    + sim.world.ledger.recipe_inputs[gi]
                    + sim.world.ledger.consumed[gi]
                    + sim.world.ledger.construction[gi]
                    + sim.world.ledger.spoiled[gi],
                "{} on day {}",
                g.name(),
                sim.world.day
            );
        }
        persistence::validate(&sim.world).unwrap();
    }
}

#[test]
fn wages_sales_trade_taxes_dividends_and_builds_conserve_all_money() {
    let mut sim = Simulation::default();
    let money = sim.world.total_money();
    sim.command(Command::Build {
        actor: PLAYER,
        province: ProvinceId(0),
        build: Build::Grid,
    })
    .unwrap();
    for _ in 0..3_650 {
        sim.step();
        assert_eq!(sim.world.total_money(), money);
        for c in &sim.world.countries {
            assert!(c.industry_cash >= 0 && c.household_cash >= 0 && c.treasury >= 0);
        }
    }
    assert!(sim.world.ledger.traded.iter().sum::<u64>() > 0);
}

#[test]
fn production_cannot_consume_same_day_upstream_output() {
    let mut sim = controlled();
    sim.world.countries[0].stock[Good::Wheat.index()] = 0;
    sim.step();
    assert_eq!(
        sim.world.countries[0].report.produced[Good::Wheat.index()],
        12
    );
    assert_eq!(
        sim.world.countries[0].report.produced[Good::Bread.index()],
        0
    );
    assert_eq!(
        sim.world.provinces[0].status[Industry::FoodWorks.index()],
        Bottleneck::Input(Good::Wheat)
    );
    sim.step();
    assert!(sim.world.countries[0].report.produced[Good::Bread.index()] > 0);
}

#[test]
fn production_requires_electricity_but_not_a_resident_workforce() {
    let mut sim = controlled();
    sim.world.countries[0].stock[Good::Wheat.index()] = 0;
    sim.world.countries[0].stock[Good::Tools.index()] = 0;
    sim.world.provinces[0].energy = 0;
    sim.world.settlements[1].population = 0;
    sim.step();
    assert_eq!(
        sim.world.provinces[0].status[Industry::ToolWorks.index()],
        Bottleneck::Power
    );
    // Plants hire the crews they run; residents are not a cap.
    assert_ne!(
        sim.world.provinces[1].status[Industry::Farm.index()],
        Bottleneck::Labour
    );
    assert!(sim.world.provinces[1].last_batches[Industry::Farm.index()] > 0);
}

#[test]
fn scarce_power_is_shared_within_province() {
    let mut sim = controlled();
    sim.world.settlements[0].population = 40;
    sim.world.provinces[0].energy = 12;
    sim.step();
    assert!(sim.world.provinces[0].energy_used <= 12);
}

#[test]
fn input_starved_industries_do_not_reserve_workers_from_viable_production() {
    let mut sim = controlled();
    sim.world.countries[0].stock[Good::Wheat.index()] = 0;
    sim.world.settlements[1].population = 40;
    sim.world.provinces[1].industries[Industry::FoodWorks.index()] = 10;
    sim.step();
    assert_eq!(
        sim.world.provinces[1].last_batches[Industry::Farm.index()],
        4
    );
    assert_eq!(sim.world.provinces[1].workers_used, 20);
    assert_eq!(
        sim.world.provinces[1].last_batches[Industry::FoodWorks.index()],
        0
    );
}

#[test]
fn stockpile_and_incoming_reservations_bound_production() {
    let mut sim = controlled();
    sim.world.countries[0].stock[Good::Wheat.index()] = STOCK_CAPACITY;
    sim.world.provinces[0].industries[Industry::FoodWorks.index()] = 0;
    sim.step();
    assert_eq!(
        sim.world.countries[0].report.produced[Good::Wheat.index()],
        0
    );
    assert_eq!(
        sim.world.countries[0].stock[Good::Wheat.index()],
        STOCK_CAPACITY
    );
    assert_eq!(
        sim.world.provinces[1].status[Industry::Farm.index()],
        Bottleneck::Storage
    );
}

#[test]
fn trade_is_paid_at_departure_and_delivery_waits_for_arrival_day() {
    let mut sim = inert();
    sim.world.countries[1].stock[Good::Steel.index()] = 40;
    let money = sim.world.total_money();
    let goods = sim.world.total_goods();
    sim.step();
    let shipment = sim
        .world
        .shipments
        .iter()
        .find(|s| s.to == PLAYER && s.good == Good::Steel)
        .unwrap()
        .clone();
    assert!(sim.world.countries[0].report.imports > 0);
    assert_eq!(sim.world.countries[0].stock[Good::Steel.index()], 0);
    assert_eq!(sim.world.total_goods(), goods);
    assert_eq!(sim.world.total_money(), money);
    sim.step();
    assert_eq!(sim.world.countries[0].stock[Good::Steel.index()], 0);
    sim.step();
    assert_eq!(sim.world.day, shipment.arrives);
    assert_eq!(
        sim.world.countries[0].stock[Good::Steel.index()],
        shipment.amount
    );
}

#[test]
fn corridor_capacity_is_shared_and_no_new_trades_pass_a_closed_border() {
    let mut sim = inert();
    sim.world.countries[1].stock = PerGood::splat(100);
    sim.world.routes[0].capacity = 2;
    sim.step();
    assert!(sim.world.routes[0].last_volume <= sim.world.routes[0].carries());
    let contracted: u32 = sim
        .world
        .shipments
        .iter()
        .filter(|s| s.route == 0)
        .map(|s| s.amount)
        .sum();
    assert!(contracted > 0 && contracted <= sim.world.routes[0].carries());
    sim.command(Command::SetTrade {
        actor: PLAYER,
        open: false,
    })
    .unwrap();
    let closed_day = sim.world.day;
    sim.advance(4);
    assert!(
        sim.world
            .shipments
            .iter()
            .all(|s| !(s.from == PLAYER || s.to == PLAYER) || s.departed <= closed_day)
    );
    assert!(
        sim.world.countries[0].stock[Good::Steel.index()] > 0
            || sim.world.countries[0].stock[Good::Tools.index()] > 0
    );
}

#[test]
fn an_insolvent_buyer_cannot_create_imports() {
    let mut sim = inert();
    sim.world.countries[0].industry_cash = 0;
    sim.world.countries[1].stock[Good::Steel.index()] = 100;
    sim.step();
    assert!(!sim.world.shipments.iter().any(|s| s.to == PLAYER));
    assert_eq!(sim.world.countries[0].industry_cash, 0);
}

#[test]
fn construction_is_paid_once_takes_five_days_and_rejects_foreign_land() {
    let mut sim = controlled();
    let foreign = Command::Build {
        actor: PLAYER,
        province: ProvinceId(2),
        build: Build::Grid,
    };
    let before = sim.world.clone();
    assert!(sim.command(foreign).is_err());
    assert_eq!(before, sim.world);
    let build = Build::Industry(Industry::Farm);
    let price = sim.world.build_quote(PLAYER, ProvinceId(1), build).unwrap();
    let money = sim.world.total_money();
    sim.command(Command::Build {
        actor: PLAYER,
        province: ProvinceId(1),
        build,
    })
    .unwrap();
    assert_eq!(
        sim.world.countries[0].treasury,
        before.countries[0].treasury - price
    );
    assert_eq!(sim.world.total_money(), money);
    sim.advance(4);
    assert_eq!(sim.world.provinces[1].industries[0], 1);
    sim.step();
    assert_eq!(sim.world.provinces[1].industries[0], 2);
    assert!(sim.world.provinces[1].construction.is_none());
}

#[test]
fn trade_changes_physical_dependencies_instead_of_granting_external_stock() {
    let mut open = controlled();
    for c in &mut open.world.countries {
        c.trade_open = true;
    }
    let mut closed = Simulation::new(open.world.clone());
    closed
        .command(Command::SetTrade {
            actor: PLAYER,
            open: false,
        })
        .unwrap();
    open.advance(45);
    closed.advance(45);
    assert!(open.world.ledger.traded[Good::Steel.index()] > 0);
    assert!(
        open.world.countries[0].report.produced[Good::Tools.index()]
            > closed.world.countries[0].report.produced[Good::Tools.index()]
    );
}

#[test]
fn ai_uses_treasury_materials_and_construction_time() {
    let mut sim = Simulation::default();
    let money = sim.world.total_money();
    sim.advance(7);
    assert!(
        sim.world
            .provinces
            .iter()
            .any(|p| p.owner != PLAYER && p.construction.is_some())
    );
    assert!(sim.world.ledger.construction.iter().sum::<u64>() > 0);
    assert_eq!(sim.world.total_money(), money);
}

#[test]
fn ten_year_default_economy_still_transacts_and_owner_capital_is_funded() {
    let mut sim = Simulation::default();
    let initial_money = sim.world.total_money();
    sim.advance(3_550);
    let traded = sim.world.ledger.traded;
    sim.advance(100);
    assert!(
        sim.world
            .ledger
            .traded
            .iter()
            .zip(traded)
            .any(|(now, before)| *now > before)
    );
    assert!(
        sim.world
            .countries
            .iter()
            .all(|c| c.report.unmet_food < sim.world.household_demand(c.id)[Good::Bread.index()])
    );
    assert_eq!(sim.world.total_money(), initial_money);
    persistence::validate(&sim.world).unwrap();
}

#[test]
fn larger_fixture_preserves_dense_references_and_all_invariants() {
    let world = stress_world(32).unwrap();
    assert_eq!(world.countries.len(), 96);
    assert_eq!(world.provinces.len(), 192);
    persistence::validate(&world).unwrap();
    let money = world.total_money();
    let mut sim = Simulation::new(world);
    sim.advance(90);
    assert_eq!(sim.world.total_money(), money);
    persistence::validate(&sim.world).unwrap();
}

#[test]
fn a_paid_mine_project_can_be_saved_after_the_existing_deposit_is_exhausted() {
    let mut sim = controlled();
    sim.world.provinces[2].iron_deposit = 4;
    sim.world.countries[1].stock[Good::IronOre.index()] = 0;
    sim.command(Command::Build {
        actor: CountryId(1),
        province: ProvinceId(2),
        build: Build::Industry(Industry::Mine),
    })
    .unwrap();
    sim.step();
    assert_eq!(sim.world.provinces[2].iron_deposit, 0);
    let checkpoint = persistence::encode(&sim.world).unwrap();
    assert_eq!(persistence::decode(&checkpoint).unwrap(), sim.world);
}

#[test]
fn damaged_saves_reject_versions_references_negative_money_and_overbooked_cargo() {
    let sim = Simulation::default();
    let raw = persistence::encode(&sim.world).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&raw).unwrap();
    json["version"] = 99.into();
    assert!(persistence::decode(&json.to_string()).is_err());
    let mut broken = sim.world.clone();
    broken.provinces[0].owner = CountryId(99);
    assert!(persistence::validate(&broken).is_err());
    let mut broken = sim.world.clone();
    broken.countries[0].industry_cash = -1;
    assert!(persistence::validate(&broken).is_err());
    let mut broken = sim.world.clone();
    broken.countries[0].stock[3] = STOCK_CAPACITY;
    broken.shipments.push(Shipment {
        from_province: None,
        to_province: None,
        from: CountryId(1),
        to: PLAYER,
        route: 0,
        good: Good::Steel,
        amount: 1,
        departed: 0,
        arrives: 2,
        state: false,
    });
    broken.routes[0].last_volume = 1;
    assert!(persistence::validate(&broken).is_err());
    assert!(persistence::decode(&"x".repeat(8 * 1024 * 1024 + 1)).is_err());
    assert_eq!(sim.world, small_world());
}

fn test_dir() -> PathBuf {
    std::env::temp_dir().join(format!("statecraft-save-test-{}", std::process::id()))
}

#[test]
fn atomic_save_preserves_previous_checkpoint_and_corrupt_current_does_not_destroy_backup() {
    let directory = test_dir();
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("world.json");
    let mut sim = Simulation::default();
    persistence::save_atomic(&path, &sim.world).unwrap();
    sim.advance(10);
    persistence::save_atomic(&path, &sim.world).unwrap();
    assert_eq!(persistence::load(&path).unwrap(), sim.world);
    assert_eq!(
        persistence::load(&persistence::previous_path(&path)).unwrap(),
        small_world()
    );
    fs::write(&path, "broken").unwrap();
    assert!(persistence::load(&path).is_err());
    sim.advance(2);
    persistence::save_atomic(&path, &sim.world).unwrap();
    assert_eq!(
        persistence::load(&persistence::previous_path(&path)).unwrap(),
        small_world()
    );
    fs::remove_dir_all(directory).unwrap();
}
