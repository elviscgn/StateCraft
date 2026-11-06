use statecraft_sim::*;

#[test]
fn parks_require_power_roads_and_paid_timed_construction() {
    let mut w = small_world();
    for c in &mut w.countries {
        c.ai = false;
    }
    let province = ProvinceId(0);
    assert!(
        w.build_quote(PLAYER, province, Build::IndustrialPark)
            .unwrap_err()
            .contains("road")
    );
    w.provinces[0].road_access = 1;
    let power = w.provinces[0].energy;
    w.provinces[0].energy = 0;
    assert!(
        w.build_quote(PLAYER, province, Build::IndustrialPark)
            .unwrap_err()
            .contains("power")
    );
    w.provinces[0].energy = power;
    let money = w.total_money();
    let before = w.total_goods();
    let mut s = Simulation::new(w);
    let treasury = s.world.countries[0].treasury;
    s.command(Command::Build {
        actor: PLAYER,
        province,
        build: Build::IndustrialPark,
    })
    .unwrap();
    assert!(s.world.countries[0].treasury < treasury);
    assert_eq!(s.world.park_space(province), 0);
    s.advance(5);
    assert_eq!(s.world.provinces[0].industrial_parks, 1);
    assert_eq!(s.world.park_space(province), 8);
    assert_eq!(s.world.total_money(), money);
    let after = s.world.total_goods();
    for g in Good::ALL {
        assert_eq!(
            before[g] + s.world.ledger.produced[g],
            after[g]
                + s.world.ledger.recipe_inputs[g]
                + s.world.ledger.consumed[g]
                + s.world.ledger.construction[g]
                + s.world.ledger.spoiled[g]
        );
    }
    let mut loaded =
        Simulation::new(persistence::decode(&persistence::encode(&s.world).unwrap()).unwrap());
    s.advance(30);
    loaded.advance(30);
    assert_eq!(s.world, loaded.world);
}

#[test]
fn park_capacity_counts_private_plant_levels_and_requires_service() {
    let mut w = small_world();
    w.provinces[0].industrial_parks = 1;
    w.provinces[0].road_access = 1;
    assert_eq!(w.park_space(ProvinceId(0)), 8);
    w.provinces[0].industries[Industry::ToolWorks.index()] = 8;
    w.companies.push(Company {
        home: PLAYER,
        province: ProvinceId(0),
        industry: Industry::ToolWorks,
        levels: 8,
        invested: 1,
        profit_month: 0,
        profit_last: 0,
        repatriated: 0,
    });
    assert_eq!(w.park_space(ProvinceId(0)), 0);
    w.companies.clear();
    w.provinces[0].road_access = 0;
    assert_eq!(w.park_space(ProvinceId(0)), 0);
    // A public factory still uses the normal validator outside a park.
    assert!(
        w.build_site_quote(
            PLAYER,
            ProvinceId(0),
            Build::Industry(Industry::ToolWorks),
            0
        )
        .is_ok()
    );
}
