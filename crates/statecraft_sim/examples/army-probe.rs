//! Why an AI army cannot rebuild: recruitment limits for one country in a save.
//! `cargo run -p statecraft_sim --example army-probe -- <save.json> <country>`
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let name = args.next().expect("country");
    let world = persistence::load(std::path::Path::new(&path)).expect("load");
    let mut sim = Simulation::new(world);
    let w = &sim.world;
    let c = w
        .countries
        .iter()
        .find(|c| c.name == name)
        .expect("country");
    let id = c.id;
    println!(
        "divisions {} manpower {} treasury {} tax {} population {}",
        c.army.divisions,
        geopolitics::manpower(w, id),
        c.treasury,
        c.report.tax,
        w.population(id)
    );
    for g in [
        Good::InfantryWeapons,
        Good::Ammunition,
        Good::Diesel,
        Good::Tanks,
    ] {
        println!(
            "  {:?}: available {} world price {}",
            g,
            geopolitics::army_available(w, id, g),
            w.market.prices[g]
        );
    }
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    for day in 0..days {
        sim.step();
        if day % 7 == 6 {
            let w = &sim.world;
            let c = &w.countries[id.0 as usize];
            let held = w.provinces.iter().filter(|p| p.owner == id).count();
            let battles = w
                .wars
                .iter()
                .flat_map(|x| x.battles.iter())
                .filter(|b| b.defender == id)
                .count();
            println!(
                "day {} divisions {} provinces {} defending {} treasury {} rifles {} ammo {}",
                w.day,
                c.army.divisions,
                held,
                battles,
                c.treasury,
                geopolitics::army_available(w, id, Good::InfantryWeapons),
                geopolitics::army_available(w, id, Good::Ammunition)
            );
        }
    }
}
