//! Cheap steel always has a buyer, and nothing is created to give it one.
use statecraft_sim::*;

fn run(steel_price: Money) -> (u64, Money, Money) {
    let mut world = earth_world();
    let z = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(z).unwrap();
    world.market.prices[Good::Steel] = steel_price;
    let mut sim = Simulation::new(world);
    let money = sim.world.total_money();
    sim.advance(21);
    (
        sim.world.ledger.construction[Good::Steel],
        money,
        sim.world.total_money(),
    )
}

#[test]
fn ai_countries_put_cheap_steel_into_factories() {
    let normal = Good::Steel.base_price();
    let (usual, _, _) = run(normal);
    let (cheap, before, after) = run(normal / 3);
    assert!(
        cheap > usual,
        "{cheap} steel built with at a low price, {usual} at a normal one"
    );
    assert_eq!(before, after, "steel upgrades only move existing money");
}

#[test]
fn a_coastal_country_without_a_port_builds_one() {
    let mut world = earth_world();
    let z = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(z).unwrap();
    let laurentia = world
        .countries
        .iter()
        .find(|c| c.name == "Laurentia")
        .unwrap()
        .id;
    for p in world.provinces.iter_mut().filter(|p| p.owner == laurentia) {
        p.ports = 0;
    }
    let mut sim = Simulation::new(world);
    let money = sim.world.total_money();
    let mut started = false;
    for _ in 0..240 {
        sim.step();
        started |= sim
            .world
            .provinces
            .iter()
            .filter(|p| p.owner == laurentia)
            .any(|p| {
                p.ports > 0
                    || p.construction
                        .as_ref()
                        .is_some_and(|c| c.build == Build::Port)
            });
    }
    assert!(started, "Laurentia never started a port");
    assert_eq!(sim.world.total_money(), money);
}

#[test]
fn only_the_leader_builds_in_the_led_country() {
    let mut world = earth_world();
    let z = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(z).unwrap();
    // Older saves lead a country without having recorded the choice.
    world.nation_chosen = false;
    let province = world.provinces.iter().find(|p| p.owner == z).unwrap().id;
    let farm = Industry::Farm;
    let before = world.provinces[province.0 as usize].industries[farm.index()];
    world.provinces[province.0 as usize].construction = Some(Construction {
        build: Build::Industry(farm),
        days_left: 90,
        investor: Some(z),
    });
    world.companies.push(Company {
        home: z,
        province,
        industry: farm,
        levels: 0,
        invested: 5,
        profit_month: 0,
        profit_last: 0,
        repatriated: 0,
    });
    world.countries[z.0 as usize].household_cash += 1_000_000;
    world.countries[z.0 as usize].industry_cash += 1_000_000;
    let mut sim = Simulation::new(world);
    let money = sim.world.total_money();
    for _ in 0..120 {
        sim.step();
        let site = &sim.world.provinces[province.0 as usize];
        assert!(
            site.construction
                .as_ref()
                .is_none_or(|j| j.investor.is_none())
        );
        assert!(!sim.world.companies.iter().any(|c| c.province == province));
    }
    assert!(sim.world.provinces[province.0 as usize].industries[farm.index()] > before);
    assert_eq!(sim.world.total_money(), money);
}

#[test]
fn generators_burn_fuel_held_in_the_state_stockpile() {
    let mut world = earth_world();
    let z = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(z).unwrap();
    let province = world.provinces.iter().find(|p| p.owner == z).unwrap().id;
    let gas = PowerKind::Gas.index();
    let index = province.0 as usize;
    world.provinces[index].generation[gas] = 24;
    world.provinces[index].energy += 24;
    let house = world
        .local_freight
        .as_mut()
        .unwrap()
        .warehouse_mut(province)
        .unwrap();
    house.stock[Good::NaturalGas] = 0;
    house.reserve[Good::NaturalGas] = 100;
    let mut sim = Simulation::new(world);
    let before = sim.world.total_goods()[Good::NaturalGas];
    sim.step();
    let site = &sim.world.provinces[index];
    assert_eq!(
        site.power_output, site.energy,
        "the plant ran on stockpiled gas"
    );
    assert!(sim.world.province_reserve(province)[Good::NaturalGas] < 100);
    assert!(before > 0);
}

#[test]
fn a_broke_country_bids_nothing_it_cannot_pay_for() {
    let w = earth_world();
    let east = w
        .countries
        .iter()
        .find(|c| c.name == "Eastasia")
        .unwrap()
        .id;
    let mut paying = Simulation::new(w.clone());
    paying.step();
    let mut broke = Simulation::new(w);
    // Far deeper in debt than a day of sales can repay.
    broke.world.countries[east.0 as usize].industry_cash = -1_000_000_000;
    broke.step();
    let total = |s: &Simulation| {
        s.world
            .market
            .demand
            .iter()
            .map(|q| u64::from(*q))
            .sum::<u64>()
    };
    assert!(
        total(&broke) < total(&paying),
        "a broke country's wants are not world demand: {} vs {}",
        total(&broke),
        total(&paying)
    );
}
