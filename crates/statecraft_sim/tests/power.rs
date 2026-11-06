use statecraft_sim::*;

fn generator(kind: PowerKind, fuel: u32) -> Simulation {
    let mut w = small_world();
    for c in &mut w.countries {
        c.ai = false;
        c.trade_open = false;
    }
    for p in &mut w.provinces {
        p.industries.fill(0);
    }
    let p = &mut w.provinces[0];
    p.energy = 24;
    p.grid_level = 1;
    p.generation[kind.index()] = 24;
    for good in [Good::Coal, Good::NaturalGas] {
        w.countries[0].stock[good] = fuel;
    }
    Simulation::new(w)
}

#[test]
fn thermal_fuel_is_consumed_once_and_shortage_removes_output() {
    for kind in [PowerKind::Coal, PowerKind::Gas] {
        let mut s = generator(kind, 1);
        let fuel = kind.fuel().unwrap();
        let initial = s.world.total_goods();
        let money = s.world.total_money();
        for _ in 0..10 {
            s.step();
            assert_eq!(s.world.provinces[0].power_output, 24);
        }
        assert_eq!(s.world.countries[0].stock[fuel], 0);
        assert_eq!(s.world.ledger.recipe_inputs[fuel], 1);
        s.step();
        assert_eq!(s.world.provinces[0].power_output, 0);
        assert_eq!(
            initial[fuel],
            s.world.total_goods()[fuel] + s.world.ledger.recipe_inputs[fuel]
        );
        assert_eq!(s.world.total_money(), money);
        persistence::validate(&s.world).unwrap();
    }
}

#[test]
fn renewable_power_needs_no_fuel_and_costs_more_to_build() {
    for kind in [PowerKind::Solar, PowerKind::Wind] {
        let mut s = generator(kind, 0);
        s.advance(30);
        assert_eq!(s.world.provinces[0].power_output, 24);
        assert_eq!(s.world.ledger.recipe_inputs[Good::Coal], 0);
        assert_eq!(s.world.ledger.recipe_inputs[Good::NaturalGas], 0);
        assert!(kind.cost() > PowerKind::Coal.cost());
    }
}

#[test]
fn fuel_remainders_continue_exactly_after_save_and_legacy_defaults_work() {
    let mut s = generator(PowerKind::Coal, 2);
    s.advance(3);
    let raw = persistence::encode(&s.world).unwrap();
    let mut loaded = Simulation::new(persistence::decode(&raw).unwrap());
    s.advance(30);
    loaded.advance(30);
    assert_eq!(s.world, loaded.world);
    let raw = persistence::encode(&small_world()).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&raw).unwrap();
    for p in json["world"]["provinces"].as_array_mut().unwrap() {
        for field in ["generation", "fuel_credit", "power_output"] {
            p.as_object_mut().unwrap().remove(field);
        }
    }
    let w = persistence::decode(&json.to_string()).unwrap();
    assert!(w.provinces.iter().all(|p| p.generation == [0; 4]));
}

#[test]
fn selected_generation_is_paid_completed_and_valid_after_retirement() {
    for kind in PowerKind::ALL {
        let mut s = generator(PowerKind::Solar, 0);
        let money = s.world.total_money();
        let treasury = s.world.countries[0].treasury;
        let installed = s.world.provinces[0].generation[kind.index()];
        s.command(Command::Build {
            actor: PLAYER,
            province: ProvinceId(0),
            build: Build::PowerPlant(kind),
        })
        .unwrap();
        assert!(s.world.countries[0].treasury < treasury);
        assert_eq!(s.world.provinces[0].generation[kind.index()], installed);
        s.advance(5);
        assert_eq!(
            s.world.provinces[0].generation[kind.index()],
            installed + 24
        );
        assert_eq!(s.world.total_money(), money);
        s.command(Command::Demolish {
            actor: PLAYER,
            province: ProvinceId(0),
            build: Build::PowerPlant(kind),
        })
        .unwrap();
        persistence::validate(&s.world).unwrap();
    }
}

#[test]
fn grid_fuel_is_an_intermediate_cost_in_goods_value_added() {
    let mut s = generator(PowerKind::Coal, 1);
    s.step();
    let c = &s.world.countries[0];
    assert_eq!(c.report.power_fuel, [1, 0]);
    assert_eq!(c.month.value_added, -s.world.market.prices[Good::Coal]);
    assert_eq!(c.month.real_value_added, -Good::Coal.base_price());
}
