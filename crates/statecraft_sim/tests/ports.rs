use statecraft_sim::*;

fn trade_world(sea: bool) -> Simulation {
    let mut w = small_world();
    for c in &mut w.countries {
        c.ai = false;
        c.stock.fill(0);
    }
    for p in &mut w.provinces {
        p.industries.fill(0);
        p.coastal = true;
    }
    for s in &mut w.settlements {
        s.population = 0;
    }
    w.routes.truncate(1);
    w.routes[0].sea = sea;
    w.countries[1].stock[Good::Steel.index()] = 40;
    Simulation::new(w)
}

#[test]
fn no_ports_block_sea_but_not_land_trade() {
    let mut sea = trade_world(true);
    let money = sea.world.total_money();
    let goods = sea.world.total_goods();
    sea.advance(3);
    assert!(sea.world.shipments.is_empty());
    assert_eq!(sea.world.total_money(), money);
    assert_eq!(sea.world.total_goods(), goods);
    let mut land = trade_world(false);
    land.step();
    assert!(!land.world.shipments.is_empty());
}

#[test]
fn paid_port_construction_opens_sea_trade_and_continues_after_save() {
    let mut sim = trade_world(true);
    let target = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == PLAYER)
        .unwrap()
        .id;
    let other = sim
        .world
        .provinces
        .iter_mut()
        .find(|p| p.owner == CountryId(1))
        .unwrap();
    other.ports = 1;
    for (g, amount) in Build::Port
        .materials_on(MapKind::Prototype, 0)
        .iter()
        .enumerate()
    {
        sim.world.countries[0].stock[g] += amount;
    }
    let money = sim.world.total_money();
    sim.command(Command::Build {
        actor: PLAYER,
        province: target,
        build: Build::Port,
    })
    .unwrap();
    sim.advance(5);
    assert_eq!(sim.world.provinces[target.0 as usize].ports, 1);
    assert!(!sim.world.shipments.is_empty());
    assert_eq!(sim.world.total_money(), money);
    let raw = persistence::encode(&sim.world).unwrap();
    let mut loaded = Simulation::new(persistence::decode(&raw).unwrap());
    sim.advance(30);
    loaded.advance(30);
    assert_eq!(sim.world, loaded.world);
}

#[test]
fn earth_ports_follow_profiles_and_sea_lanes() {
    let w = earth_world();
    assert!(!w.land_borders.is_empty());
    assert!(w.provinces[0].coastal);
    assert_eq!(w.provinces[0].ports, 1);
    assert!(w.port_capacity(CountryId(0)) > 0);
    assert!(
        w.routes
            .iter()
            .any(|r| r.sea && (r.a == CountryId(0) || r.b == CountryId(0)))
    );
    for r in &w.routes {
        assert_eq!(r.sea, w.sea_between(r.a, r.b));
        if r.sea && r.a != CountryId(0) && r.b != CountryId(0) {
            assert_eq!(w.lane_capacity(r), r.capacity);
        }
    }
    persistence::validate(&w).unwrap();
}

#[test]
fn zanzibar_can_fund_an_expansion_port_from_starting_materials() {
    let w = earth_world();
    assert!(
        w.build_check(CountryId(0), ProvinceId(0), Build::Port, 0)
            .is_ok()
    );
}
