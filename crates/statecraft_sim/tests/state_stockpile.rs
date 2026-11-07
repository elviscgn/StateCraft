//! Treasury purchases land in a state stockpile that market users cannot draw on.
use statecraft_sim::*;

fn zanzibar() -> (World, CountryId, ProvinceId) {
    let mut world = earth_world();
    let actor = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(actor).unwrap();
    let province = world
        .provinces
        .iter()
        .find(|p| p.owner == actor)
        .unwrap()
        .id;
    world.provinces[province.0 as usize].ports = 1;
    (world, actor, province)
}

fn conserved(sim: &Simulation, start: PerGood<u64>) {
    let now = sim.world.total_goods();
    let l = &sim.world.ledger;
    for g in Good::ALL {
        assert_eq!(
            start[g] + l.produced[g],
            now[g] + l.consumed[g] + l.recipe_inputs[g] + l.construction[g] + l.spoiled[g],
            "{g:?}"
        );
    }
}

#[test]
fn purchases_wait_in_the_state_stockpile_until_the_state_uses_or_releases_them() {
    let (world, actor, province) = zanzibar();
    let good = Good::ALL
        .into_iter()
        .find(|g| {
            let mut sim = Simulation::new(world.clone());
            sim.command(Command::Purchase {
                actor,
                province,
                good: *g,
                amount: 5,
                stockpile: true,
            })
            .is_ok()
        })
        .expect("something is for sale");
    let goods = world.total_goods();
    let money = world.total_money();
    let mut sim = Simulation::new(world);
    sim.command(Command::Purchase {
        actor,
        province,
        good,
        amount: 5,
        stockpile: true,
    })
    .unwrap();
    let bought: u32 = sim
        .world
        .shipments
        .iter()
        .filter(|s| s.to_province == Some(province) && s.good == good)
        .inspect(|s| assert!(s.state))
        .map(|s| s.amount)
        .sum();
    let arrives = sim.world.shipments.iter().map(|s| s.arrives).max().unwrap();
    let days = (arrives - sim.world.day) as u32;
    sim.advance(days + 30);
    // A month of plants, households and freight later, the delivery is intact.
    assert_eq!(sim.world.province_reserve(province)[good], bought);
    assert_eq!(sim.world.total_money(), money);
    conserved(&sim, goods);

    let treasury = sim.world.countries[actor.0 as usize].treasury;
    let stock = sim.world.province_stock(province)[good];
    sim.command(Command::ReleaseReserve {
        actor,
        province,
        good,
        amount: 1,
    })
    .unwrap();
    assert_eq!(sim.world.province_reserve(province)[good], bought - 1);
    assert_eq!(sim.world.province_stock(province)[good], stock + 1);
    assert_eq!(
        sim.world.countries[actor.0 as usize].treasury,
        treasury + sim.world.market.prices[good]
    );
    assert_eq!(sim.world.total_money(), money);
    conserved(&sim, goods);

    // Saves keep the stockpile and continue identically.
    persistence::validate(&sim.world).unwrap();
    let mut resumed =
        Simulation::new(persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap());
    sim.advance(5);
    resumed.advance(5);
    assert_eq!(sim.world, resumed.world);
}
