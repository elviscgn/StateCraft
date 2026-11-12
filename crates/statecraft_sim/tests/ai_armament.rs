//! AI governments arm from their wealth and from the armies that can reach them,
//! buying rifles and ammunition like any other goods, and band together against
//! a conqueror.
use statecraft_sim::geopolitics::{self, Act};
use statecraft_sim::*;

fn zanzibar_game() -> (World, CountryId) {
    let mut world = earth_world();
    let zanzibar = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(zanzibar).unwrap();
    (world, zanzibar)
}

fn country(w: &World, name: &str) -> CountryId {
    w.countries.iter().find(|c| c.name == name).unwrap().id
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
fn a_disarmed_government_buys_rifles_and_rebuilds_its_army() {
    let (mut w, _) = zanzibar_game();
    let swahilia = country(&w, "Swahilia");
    let army = &mut w.countries[swahilia.0 as usize].army;
    army.divisions = 0;
    army.equipment = PerGood::default();
    let goods = w.total_goods();
    let money = w.total_money();
    let mut sim = Simulation::new(w);
    for _ in 0..180 {
        sim.step();
    }
    reconcile(&sim.world, goods, money);
    let army = &sim.world.countries[swahilia.0 as usize].army;
    assert!(army.target > 0, "it plans an army");
    assert!(army.divisions > 0, "it raised troops from bought rifles");
}

#[test]
fn a_strong_army_in_reach_raises_its_neighbours_targets() {
    let (mut w, zanzibar) = zanzibar_game();
    let swahilia = country(&w, "Swahilia");
    w.countries[zanzibar.0 as usize].army.equipment[Good::InfantryWeapons] = 60_000;
    let mut sim = Simulation::new(w);
    for _ in 0..8 {
        sim.step();
    }
    let threat = geopolitics::strength(&sim.world, zanzibar);
    let target = sim.world.countries[swahilia.0 as usize].army.target;
    assert!(threat > 0);
    // Armies are no longer capped by head-count, so the target covers the
    // whole threatened share.
    assert!(
        u64::from(target) >= threat * geopolitics::THREAT_SHARE / 100 / 1_000,
        "target {target} against a threat of {threat}"
    );
}

#[test]
fn a_conqueror_faces_a_coalition_that_joins_its_wars() {
    let (mut w, zanzibar) = zanzibar_game();
    let swahilia = country(&w, "Swahilia");
    // Zanzibar has taken a block of Swahilia's provinces linked to its port,
    // so they are not returned as cut off.
    let ports: Vec<Province> = w
        .provinces
        .iter()
        .filter(|p| p.owner == zanzibar && p.ports > 0)
        .cloned()
        .collect();
    assert!(!ports.is_empty(), "Zanzibar has a port");
    // Start across the strait, then push inland province by province.
    let adjacency = province_adjacency(&w.provinces);
    let mut taken: Vec<ProvinceId> = w
        .provinces
        .iter()
        .filter(|p| {
            p.owner == swahilia
                && ports
                    .iter()
                    .any(|port| geopolitics::within_sea_reach(port, p))
        })
        .map(|p| p.id)
        .take(1)
        .collect();
    while taken.len() < geopolitics::COALITION_CONQUESTS as usize {
        let next = taken
            .iter()
            .flat_map(|p| adjacency[p.0 as usize].iter().copied())
            .find(|q| w.provinces[q.0 as usize].owner == swahilia && !taken.contains(q))
            .expect("more of Swahilia to take");
        taken.push(next);
    }
    for p in taken {
        w.assign_owner(p, zanzibar).unwrap();
    }
    assert!(geopolitics::conquests(&w)[zanzibar.0 as usize] >= geopolitics::COALITION_CONQUESTS);
    let mut sim = Simulation::new(w);
    for _ in 0..8 {
        sim.step();
    }
    assert!(
        geopolitics::conquests(&sim.world)[zanzibar.0 as usize] >= geopolitics::COALITION_CONQUESTS,
        "the conquests were returned"
    );
    let allies = sim.world.countries[swahilia.0 as usize]
        .policy
        .allies
        .clone();
    assert!(!allies.is_empty(), "Swahilia has coalition allies");
    sim.command(Command::Diplomacy {
        actor: zanzibar,
        target: swahilia,
        act: Act::DeclareWar,
    })
    .unwrap();
    let joined: Vec<CountryId> = sim
        .world
        .wars
        .iter()
        .filter(|x| x.defender == zanzibar)
        .map(|x| x.attacker)
        .collect();
    assert!(!joined.is_empty(), "no ally joined the war");
    assert!(joined.iter().all(|c| allies.contains(c)));
}

#[test]
fn a_government_at_war_only_overseas_buys_a_warship_before_more_troops() {
    let (mut w, zanzibar) = zanzibar_game();
    let swahilia = country(&w, "Swahilia");
    let army = &mut w.countries[swahilia.0 as usize].army;
    army.equipment[Good::Warships] = 0;
    let divisions = army.divisions;
    // Zanzibar's Last Stand has run out: Swahilia must reach the island.
    w.wars.push(geopolitics::War {
        attacker: zanzibar,
        defender: swahilia,
        started: w.day,
        taken: vec![],
        attacker_losses: 0,
        defender_losses: 0,
        siege: None,
        battles: vec![],
        cooldowns: vec![],
        last_stands: vec![(zanzibar, w.day)],
    });
    let goods = w.total_goods();
    let money = w.total_money();
    let mut sim = Simulation::new(w);
    let mut shipless_growth = 0;
    for _ in 0..120 {
        sim.step();
        let army = &sim.world.countries[swahilia.0 as usize].army;
        if army.equipment[Good::Warships] == 0 {
            shipless_growth = shipless_growth.max(army.divisions.saturating_sub(divisions));
        }
    }
    reconcile(&sim.world, goods, money);
    assert!(
        sim.world.countries[swahilia.0 as usize].army.equipment[Good::Warships] > 0,
        "it bought a warship abroad"
    );
    assert_eq!(
        shipless_growth, 0,
        "no troops raised that could reach no one"
    );
}

#[test]
fn a_procurement_budget_buys_the_most_strength_per_crown_first() {
    let (mut w, _) = zanzibar_game();
    let east = country(&w, "Eastasia");
    w.countries[east.0 as usize].army.divisions = 1_000;
    w.countries[east.0 as usize].army.equipment = PerGood::splat(0);
    // Trucks are dear and add little; they once took the whole budget.
    w.market.prices[Good::MilitaryTrucks] = 4_000;
    w.market.prices[Good::Tanks] = 500;
    w.market.prices[Good::Artillery] = 100;
    let price = |g: Good, w: &World| w.market.prices[g];
    w.countries[east.0 as usize].treasury = (price(Good::Tanks, &w) * 200
        + price(Good::Artillery, &w) * 200)
        * geopolitics::PROCUREMENT_MONTHS;
    let order = Simulation::equipment_order(&w, east);
    assert_eq!(order[Good::Artillery], 200, "the best value comes first");
    assert_eq!(order[Good::Tanks], 200);
    assert_eq!(
        order[Good::MilitaryTrucks],
        0,
        "nothing left for the worst value"
    );
}

#[test]
fn equipment_nobody_holds_becomes_a_standing_order() {
    let (mut w, _) = zanzibar_game();
    // Nobody holds heavy equipment, so none can be bought off the shelf.
    let heavy: Vec<Good> = geopolitics::EQUIPMENT.iter().map(|e| e.0).collect();
    for country in &mut w.countries {
        for g in &heavy {
            country.stock[*g] = 0;
        }
    }
    if let Some(f) = &mut w.local_freight {
        let provinces: Vec<ProvinceId> = f.warehouses().iter().map(|h| h.province).collect();
        for p in provinces {
            let house = f.warehouse_mut(p).unwrap();
            for g in &heavy {
                house.stock[*g] = 0;
                house.reserve[*g] = 0;
            }
        }
    }
    // And no seller abroad will sell, so what is missing cannot be filled.
    let east = country(&w, "Eastasia");
    for country in &mut w.countries {
        if country.id != east {
            country.trade_open = false;
        }
    }
    let mut sim = Simulation::new(w);
    sim.world.countries[east.0 as usize].army.divisions = 1_000;
    sim.world.countries[east.0 as usize].treasury = 10_000_000;
    for _ in 0..history::MONTH {
        sim.step();
    }
    let owed: Vec<(Good, u32)> = sim
        .world
        .import_orders
        .iter()
        .filter(|o| o.actor == east && o.stockpile && heavy.contains(&o.good))
        .map(|o| (o.good, o.remaining))
        .collect();
    assert!(!owed.is_empty(), "unfilled army wants stay on order");
    for (g, _) in owed {
        assert!(
            sim.world.market.demand[g] > 0,
            "{g:?} counts as world demand"
        );
    }
}
