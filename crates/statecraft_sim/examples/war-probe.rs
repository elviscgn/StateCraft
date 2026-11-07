//! Wars and the military goods market on Earth.
//!
//! `cargo run -p statecraft_sim --example war-probe -- <days> [days-between-rows]`
//!
//! Prints active and cumulative wars, then for each military good its world price
//! against the base price, tonnes produced, traded and consumed in the period, and
//! checks that money and goods are conserved. Diagnostic only: it issues no
//! commands, so the player country stays at peace unless attacked.
use statecraft_sim::*;

const GOODS: [Good; 11] = [
    Good::Ammunition,
    Good::InfantryWeapons,
    Good::Diesel,
    Good::MilitaryTrucks,
    Good::ArmouredCars,
    Good::Artillery,
    Good::Tanks,
    Good::MilitaryDrones,
    Good::Missiles,
    Good::FighterJets,
    Good::Warships,
];

fn main() {
    let mut args = std::env::args().skip(1);
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(360);
    let every: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(90);
    let mut world = earth_world();
    let zanzibar = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(zanzibar).unwrap();
    let mut sim = Simulation::new(world);
    let money = sim.world.total_money();
    let goods = sim.world.total_goods();
    let mut seen = std::collections::BTreeSet::new();
    let mut last = sim.world.ledger.clone();
    let mut spend = 0_i64;
    let mut peak = 0;
    for day in 1..=days {
        sim.step();
        for war in &sim.world.wars {
            seen.insert((war.attacker.0, war.defender.0, war.started));
        }
        peak = peak.max(sim.world.wars.len());
        spend += sim
            .world
            .countries
            .iter()
            .map(|c| c.report.military)
            .sum::<i64>();
        if day % every == 0 || day == days {
            let w = &sim.world;
            println!(
                "day {day}: {} wars active (peak {peak}), {} started so far; military spend {spend}",
                w.wars.len(),
                seen.len()
            );
            for war in &w.wars {
                println!(
                    "  {} v {} day {} taken {} losses {}/{}",
                    w.countries[war.attacker.0 as usize].name,
                    w.countries[war.defender.0 as usize].name,
                    w.day - war.started,
                    war.taken.len(),
                    war.attacker_losses,
                    war.defender_losses
                );
            }
            println!("  good              price/base  produced  traded  consumed");
            for g in GOODS {
                let l = &w.ledger;
                println!(
                    "  {:<17} {:>5}/{:<5} {:>8} {:>7} {:>9}",
                    format!("{g:?}"),
                    w.market.prices[g],
                    g.base_price(),
                    l.produced[g] - last.produced[g],
                    l.traded[g] - last.traded[g],
                    l.consumed[g] - last.consumed[g]
                );
            }
            last = w.ledger.clone();
            spend = 0;
        }
    }
    let w = &sim.world;
    assert_eq!(w.total_money(), money, "money conserved");
    let now = w.total_goods();
    let l = &w.ledger;
    for g in Good::ALL {
        assert_eq!(
            goods[g] + l.produced[g],
            now[g] + l.consumed[g] + l.recipe_inputs[g] + l.construction[g] + l.spoiled[g],
            "{g:?}"
        );
    }
    let recent: Vec<_> = w.news.iter().rev().take(12).collect();
    for n in recent.into_iter().rev() {
        println!("news day {}: {}", n.day, n.text);
    }
    println!("conservation ok");
}
