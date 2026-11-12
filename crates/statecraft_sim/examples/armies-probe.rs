//! How AI armies grow after armies stopped being capped by head-count: the
//! largest armies against their pre-change manpower cap, and every war.
//! `cargo run -p statecraft_sim --example armies-probe -- <save.json> <days> [every]`
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(90);
    let every: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(30);
    let world = persistence::load(std::path::Path::new(&path)).expect("load");
    let mut sim = Simulation::new(world);
    for day in 0..=days {
        if day % every == 0 {
            report(&sim.world);
        }
        if day < days {
            sim.step();
        }
    }
}

fn report(w: &World) {
    println!("== day {}", w.day);
    let mut armies: Vec<_> = w
        .countries
        .iter()
        .filter(|c| w.provinces.iter().any(|p| p.owner == c.id))
        .collect();
    armies.sort_by_key(|c| std::cmp::Reverse(c.army.divisions));
    let total: u64 = armies.iter().map(|c| u64::from(c.army.divisions)).sum();
    let over = armies
        .iter()
        .filter(|c| c.army.divisions > geopolitics::manpower(w, c.id))
        .count();
    println!("  world divisions {total}, {over} countries above old manpower cap");
    for c in armies.iter().filter(|c| {
        c.army.divisions > geopolitics::manpower(w, c.id)
            && !w
                .wars
                .iter()
                .any(|x| x.attacker == c.id || x.defender == c.id)
    }) {
        println!(
            "  at peace above cap: {} div {} target {} manpower {} pay/day {} tax/day {}",
            c.name,
            c.army.divisions,
            c.army.target,
            geopolitics::manpower(w, c.id),
            i64::from(c.army.divisions) * geopolitics::DIVISION_PAY,
            c.report.tax
        );
    }
    for c in armies.iter().take(8) {
        println!(
            "  {:<14} div {:>6} target {:>6} manpower {:>6} treasury {:>14} rifles {:>7} ammo {:>7} ships {:>3}",
            c.name,
            c.army.divisions,
            c.army.target,
            geopolitics::manpower(w, c.id),
            c.treasury,
            geopolitics::army_available(w, c.id, Good::InfantryWeapons),
            geopolitics::army_available(w, c.id, Good::Ammunition),
            c.army.equipment[Good::Warships],
        );
    }
    for x in &w.wars {
        let a = &w.countries[x.attacker.0 as usize];
        let d = &w.countries[x.defender.0 as usize];
        println!(
            "  war {} ({} div, {} prov) vs {} ({} div, {} prov): battles {} taken {} losses {}/{}",
            a.name,
            a.army.divisions,
            w.provinces.iter().filter(|p| p.owner == a.id).count(),
            d.name,
            d.army.divisions,
            w.provinces.iter().filter(|p| p.owner == d.id).count(),
            x.battles.len(),
            x.taken.len(),
            x.attacker_losses,
            x.defender_losses,
        );
    }
}
