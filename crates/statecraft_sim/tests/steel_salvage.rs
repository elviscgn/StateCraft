//! Peace puts steel into factory levels; war takes 80% of it back out.
use statecraft_sim::*;

fn game() -> (Simulation, CountryId, ProvinceId) {
    let mut world = earth_world();
    let z = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(z).unwrap();
    let p = world.provinces.iter().find(|p| p.owner == z).unwrap().id;
    (Simulation::new(world), z, p)
}

const WORKS: Industry = Industry::ToolWorks;

#[test]
fn upgrades_cost_only_steel_and_each_costs_more() {
    let build = Build::Industry(WORKS);
    let mut last = 0;
    for level in 1..8 {
        let cost = build.materials_on(MapKind::Earth, level);
        let steel = cost[Good::Steel];
        assert!(steel > last, "level {level} costs {steel}, after {last}");
        last = steel;
        let others: u32 = Good::ALL
            .iter()
            .filter(|g| **g != Good::Steel)
            .map(|g| cost[*g])
            .sum();
        assert_eq!(others, 0, "level {level} needs more than steel");
    }
}

#[test]
fn downgrading_returns_eighty_percent_of_the_steel_and_no_cash() {
    let (mut sim, z, p) = game();
    let build = Build::Industry(WORKS);
    let index = WORKS.index();
    sim.world.provinces[p.0 as usize].industries[index] = 3;
    sim.world.provinces[p.0 as usize].construction = None;
    let expected = build.materials_on(MapKind::Earth, 2)[Good::Steel] * 80 / 100;
    assert!(expected > 0);
    let before = sim.world.province_reserve(p)[Good::Steel];
    let produced = sim.world.ledger.produced[Good::Steel];
    let money = sim.world.total_money();
    let treasury = sim.world.countries[z.0 as usize].treasury;
    sim.command(Command::Demolish {
        actor: z,
        province: p,
        build,
    })
    .unwrap();
    assert_eq!(sim.world.provinces[p.0 as usize].industries[index], 2);
    assert_eq!(
        sim.world.province_reserve(p)[Good::Steel],
        before + expected
    );
    assert_eq!(
        sim.world.ledger.produced[Good::Steel],
        produced + u64::from(expected)
    );
    assert_eq!(sim.world.countries[z.0 as usize].treasury, treasury);
    assert_eq!(sim.world.total_money(), money);
    // Down to nothing: the last level can go too.
    for _ in 0..2 {
        sim.command(Command::Demolish {
            actor: z,
            province: p,
            build,
        })
        .unwrap();
    }
    assert_eq!(sim.world.provinces[p.0 as usize].industries[index], 0);
    let error = sim
        .command(Command::Demolish {
            actor: z,
            province: p,
            build,
        })
        .unwrap_err();
    assert!(error.contains("No installed"), "{error}");
}

#[test]
fn salvaged_steel_can_be_sold_to_local_firms_for_real_money() {
    let (mut sim, z, p) = game();
    sim.world.provinces[p.0 as usize].industries[WORKS.index()] = 3;
    sim.world.provinces[p.0 as usize].construction = None;
    sim.command(Command::Demolish {
        actor: z,
        province: p,
        build: Build::Industry(WORKS),
    })
    .unwrap();
    sim.world.countries[z.0 as usize].industry_cash = 1_000_000;
    let money = sim.world.total_money();
    let treasury = sim.world.countries[z.0 as usize].treasury;
    let held = sim.world.province_reserve(p)[Good::Steel];
    sim.command(Command::ReleaseReserve {
        actor: z,
        province: p,
        good: Good::Steel,
        amount: held,
    })
    .unwrap();
    assert!(sim.world.countries[z.0 as usize].treasury > treasury);
    assert_eq!(sim.world.total_money(), money, "firms paid the treasury");
}

#[test]
fn foreign_buyers_pay_the_treasury_for_a_state_stockpile() {
    let (mut sim, z, p) = game();
    sim.world.provinces[p.0 as usize].industries[WORKS.index()] = 12;
    sim.world.provinces[p.0 as usize].construction = None;
    for _ in 0..3 {
        sim.command(Command::Demolish {
            actor: z,
            province: p,
            build: Build::Industry(WORKS),
        })
        .unwrap();
    }
    let start = sim.world.province_reserve(p)[Good::Steel];
    assert!(start > 300, "only {start} steel");
    sim.command(Command::ExportReserve {
        actor: z,
        province: p,
        good: Good::Steel,
        on: true,
    })
    .unwrap();
    let money = sim.world.total_money();
    let mut sold = 0;
    for _ in 0..180 {
        sim.step();
        sold += sim.world.countries[z.0 as usize].report.exported[Good::Steel];
        if sim.world.province_reserve(p)[Good::Steel] == 0 {
            break;
        }
    }
    let left = sim.world.province_reserve(p)[Good::Steel];
    assert!(left < start, "nobody bought any of {start} steel");
    assert!(sold > 0, "the sale did not reach the export accounts");
    assert_eq!(sim.world.total_money(), money, "buyers paid the treasury");
    persistence::validate(&sim.world).unwrap();
    if left == 0 {
        assert!(
            sim.world.state_exports.is_empty(),
            "an empty stockpile ends the sale"
        );
    }
    eprintln!(
        "sold {} of {start}, {left} left, day {}",
        start - left,
        sim.world.day
    );
}

#[test]
fn any_country_can_buy_from_the_world_without_opening_a_lane() {
    let (mut sim, z, p) = game();
    sim.world.routes.retain(|r| r.a != z && r.b != z);
    sim.world.shipments.clear();
    let routes = sim.world.routes.len();
    let money = sim.world.total_money();
    let quote = sim
        .world
        .purchase_quote(z, p, Good::Steel, 5)
        .expect("the world sells steel");
    assert_eq!(quote.amount, 5);
    sim.command(Command::Purchase {
        actor: z,
        province: p,
        good: Good::Steel,
        amount: 5,
        stockpile: true,
    })
    .unwrap();
    assert!(sim.world.routes.len() > routes, "the order opened a lane");
    assert_eq!(sim.world.shipments.len(), quote.lines.len());
    assert_eq!(sim.world.total_money(), money, "the seller was paid");
    for _ in 0..40 {
        sim.step();
    }
    persistence::validate(&sim.world).unwrap();
}

#[test]
fn upgrading_adds_a_line_to_the_same_building() {
    let (mut sim, z, p) = game();
    let build = Build::Industry(Industry(Good::Bread));
    let index = Industry(Good::Bread).index();
    sim.world.provinces[p.0 as usize].industries[index] = 1;
    sim.world.provinces[p.0 as usize].construction = None;
    sim.world
        .local_freight
        .as_mut()
        .unwrap()
        .warehouse_mut(p)
        .unwrap()
        .reserve[Good::Steel] = 500;
    let upgrade = |anchor| Command::UpgradePlant {
        actor: z,
        province: p,
        build,
        anchor,
    };
    assert!(sim.command(upgrade(4)).is_err(), "no such building");
    assert_eq!(sim.world.province_reserve(p)[Good::Steel], 500);
    sim.command(upgrade(0)).unwrap();
    let cost = build.materials_on(MapKind::Earth, 1)[Good::Steel];
    assert_eq!(sim.world.province_reserve(p)[Good::Steel], 500 - cost);
    assert_eq!(
        sim.world.provinces[p.0 as usize].industries[index], 2,
        "an upgrade takes effect at once"
    );
    let (annex, site) = sim.world.plant_freight.annexes[0];
    assert_eq!((annex.unit, site.unit), (1, 0));
    assert!(
        sim.world.plant_freight.depot_index(annex).is_some(),
        "the new line has a depot from the first day"
    );
    // A project elsewhere in the province neither blocks an upgrade nor is lost.
    let school = Construction {
        build: Build::School,
        days_left: 9,
        investor: None,
    };
    sim.world.provinces[p.0 as usize].construction = Some(school.clone());
    sim.command(upgrade(0)).unwrap();
    assert_eq!(sim.world.provinces[p.0 as usize].industries[index], 3);
    assert_eq!(sim.world.provinces[p.0 as usize].construction, Some(school));
    // A new bakery under way here was promised the next level number, so an
    // upgrade waits for it rather than taking that number.
    let bakery = Construction {
        build,
        days_left: 9,
        investor: None,
    };
    sim.world.provinces[p.0 as usize].construction = Some(bakery.clone());
    let error = sim.command(upgrade(0)).unwrap_err();
    assert!(error.contains("under construction"), "{error}");
    assert_eq!(sim.world.provinces[p.0 as usize].industries[index], 3);
    assert_eq!(sim.world.provinces[p.0 as usize].construction, Some(bakery));
}

#[test]
fn a_power_plant_upgrade_adds_power_at_once_for_steel_alone() {
    let (mut sim, z, p) = game();
    let build = Build::PowerPlant(PowerKind::Solar);
    let reserve = |sim: &mut Simulation| {
        sim.world
            .local_freight
            .as_mut()
            .unwrap()
            .warehouse_mut(p)
            .unwrap()
            .reserve[Good::Steel] = 500;
    };
    reserve(&mut sim);
    let upgrade = Command::UpgradePlant {
        actor: z,
        province: p,
        build,
        anchor: 0,
    };
    let province = &mut sim.world.provinces[p.0 as usize];
    province.generation[PowerKind::Solar.index()] = 0;
    province.construction = None;
    assert!(sim.command(upgrade).is_err(), "nothing to upgrade yet");
    let province = &mut sim.world.provinces[p.0 as usize];
    province.generation[PowerKind::Solar.index()] = 24;
    province.energy += 24;
    let energy = province.energy;
    let cost = build.materials_on(MapKind::Earth, 1);
    let others: u32 = Good::ALL
        .iter()
        .filter(|g| **g != Good::Steel)
        .map(|g| cost[*g])
        .sum();
    assert_eq!(others, 0);
    let money = sim.world.total_money();
    sim.command(upgrade).unwrap();
    let province = &sim.world.provinces[p.0 as usize];
    assert_eq!(province.generation[PowerKind::Solar.index()], 48);
    assert_eq!(province.energy, energy + 24);
    assert_eq!(
        sim.world.province_reserve(p)[Good::Steel],
        500 - cost[Good::Steel]
    );
    assert_eq!(sim.world.total_money(), money);
    let prices = sim.world.market.prices;
    assert!(
        build.worth_on(MapKind::Earth, 2, &prices) > build.worth_on(MapKind::Earth, 1, &prices),
        "an upgrade raises what the plant is worth"
    );
}
