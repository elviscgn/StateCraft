//! AI governments start, fight and end wars on their own, armies buy what they
//! use from real stock, and nothing is created or destroyed on the books.
use statecraft_sim::*;

fn zanzibar_game() -> Simulation {
    let mut world = earth_world();
    let zanzibar = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(zanzibar).unwrap();
    Simulation::new(world)
}

fn conserved(sim: &Simulation, money: Money, start: PerGood<u64>) {
    assert_eq!(sim.world.total_money(), money, "money");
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
fn rival_neighbours_start_tense_and_allies_are_never_rivals() {
    let sim = zanzibar_game();
    let w = &sim.world;
    let rivals: Vec<_> = w
        .land_borders
        .iter()
        .filter(|(a, b)| geopolitics::rivals(w, *a, *b))
        .collect();
    assert!(rivals.len() >= 5, "only {} rival borders", rivals.len());
    for (a, b) in rivals {
        // Lanes may soften the start a little; rivals still begin tense.
        assert!(geopolitics::relation(w, *a, *b) <= i32::from(geopolitics::RIVAL_START) + 10);
        assert!(!w.countries[a.0 as usize].policy.allies.contains(b));
    }
    // A pair with no land border is never a rivalry.
    let (a, b) = (CountryId(0), CountryId(1));
    if !w.land_borders.contains(&(a, b)) {
        assert!(!geopolitics::rivals(w, a, b));
    }
}

#[test]
fn ai_wars_start_end_and_never_wipe_out_a_country() {
    let mut sim = zanzibar_game();
    let money = sim.world.total_money();
    let goods = sim.world.total_goods();
    let holders: Vec<CountryId> = sim
        .world
        .countries
        .iter()
        .map(|c| c.id)
        .filter(|c| sim.world.provinces.iter().any(|p| p.owner == *c))
        .collect();
    let cap = geopolitics::war_cap(sim.world.countries.len());
    let mut started = std::collections::BTreeSet::new();
    let ammunition_before = sim.world.ledger.consumed[Good::Ammunition];
    for _ in 0..360 {
        sim.step();
        assert!(sim.world.wars.len() <= cap, "wars exceed the cap");
        for war in &sim.world.wars {
            started.insert((war.attacker.0, war.defender.0, war.started));
            assert!(war.started >= 90, "AI wars wait for the first season");
        }
    }
    assert!(started.len() >= 3, "only {} wars started", started.len());
    let ended = started
        .iter()
        .filter(|(a, d, s)| {
            !sim.world
                .wars
                .iter()
                .any(|w| w.attacker.0 == *a && w.defender.0 == *d && w.started == *s)
        })
        .count();
    assert!(ended >= 1, "no war ended");
    assert!(!sim.world.truces.is_empty(), "peace records a truce");
    for c in holders {
        assert!(
            sim.world.provinces.iter().any(|p| p.owner == c),
            "{} was wiped out",
            sim.world.countries[c.0 as usize].name
        );
    }
    assert!(sim.world.ledger.consumed[Good::Ammunition] > ammunition_before);
    conserved(&sim, money, goods);
}

#[test]
fn truce_partners_do_not_fight_again() {
    let mut sim = zanzibar_game();
    sim.advance(540);
    assert!(!sim.world.truces.is_empty());
    for war in &sim.world.wars {
        for (a, b, until) in &sim.world.truces {
            let pair = (war.attacker == *a && war.defender == *b)
                || (war.attacker == *b && war.defender == *a);
            if pair {
                let peace = until - geopolitics::TRUCE_DAYS;
                assert!(
                    war.started >= *until || war.started < peace,
                    "war in a truce"
                );
            }
        }
    }
}

#[test]
fn a_war_tick_buys_ammunition_and_fuel_from_real_stock() {
    let mut sim = zanzibar_game();
    // Arsenals have had a month to fill warehouses.
    sim.advance(30);
    let (a, b) = sim
        .world
        .land_borders
        .iter()
        .copied()
        .find(|(a, b)| {
            let w = &sim.world;
            w.countries[a.0 as usize].ai
                && !geopolitics::at_war(w, *a, *b)
                && w.countries[a.0 as usize].army.divisions > 0
                && w.countries[b.0 as usize].army.divisions > 0
                && geopolitics::army_available(w, *a, Good::Ammunition) > 0
        })
        .expect("armed neighbours");
    // Let an AI government decide to fight: the player is not involved.
    let declared = sim.command(Command::Diplomacy {
        actor: a,
        target: b,
        act: geopolitics::Act::DeclareWar,
    });
    assert!(declared.is_ok(), "{declared:?}");
    // Run to just before the next war tick, then across it.
    while !(sim.world.day + 1).is_multiple_of(geopolitics::WAR_TICK) {
        sim.step();
    }
    let money = sim.world.total_money();
    let goods = sim.world.total_goods();
    let ledger = sim.world.ledger.clone();
    let treasury = sim.world.countries[a.0 as usize].treasury;
    sim.step();
    assert!(geopolitics::at_war(&sim.world, a, b));
    let used = sim.world.ledger.consumed[Good::Ammunition] - ledger.consumed[Good::Ammunition];
    assert!(used > 0, "no ammunition used at war");
    assert!(sim.world.countries[a.0 as usize].report.military > 0);
    // Tax can outweigh a day of war, so compare against the day's revenue.
    let c = &sim.world.countries[a.0 as usize];
    assert!(c.treasury < treasury + c.report.tax + c.report.tariffs);
    // Money moved between accounts only; goods left only through the ledger.
    assert_eq!(sim.world.total_money(), money);
    let now = sim.world.total_goods();
    let l = &sim.world.ledger;
    for g in Good::ALL {
        assert_eq!(
            goods[g] + (l.produced[g] - ledger.produced[g]),
            now[g]
                + (l.consumed[g] - ledger.consumed[g])
                + (l.recipe_inputs[g] - ledger.recipe_inputs[g])
                + (l.construction[g] - ledger.construction[g])
                + (l.spoiled[g] - ledger.spoiled[g]),
            "{g:?}"
        );
    }
}

#[test]
fn wars_continue_deterministically_from_a_save() {
    let mut sim = zanzibar_game();
    sim.advance(200);
    let saved = persistence::encode(&sim.world).unwrap();
    let mut resumed = Simulation::new(persistence::decode(&saved).unwrap());
    sim.advance(120);
    resumed.advance(120);
    assert_eq!(sim.world.checksum(), resumed.world.checksum());
    assert_eq!(sim.world.wars, resumed.world.wars);
}
