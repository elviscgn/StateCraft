//! Why AI armies are weak: readiness, upkeep supplies and heavy equipment for
//! the largest armies, against world stocks, prices and output of war goods.
//! `cargo run -p statecraft_sim --example army-supply-probe -- <save.json> [days]`
use statecraft_sim::geopolitics::EQUIPMENT;
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    let world = persistence::load(std::path::Path::new(&path)).expect("load");
    let mut sim = Simulation::new(world);
    let before = sim.world.ledger.produced;
    for _ in 0..days {
        sim.step();
    }
    let w = &sim.world;
    println!("day {}", w.day);
    let goods = [Good::Ammunition, Good::Diesel, Good::InfantryWeapons]
        .into_iter()
        .chain(EQUIPMENT.iter().map(|e| e.0));
    println!("good | price | world stock | produced over run | produced total");
    for g in goods {
        let stock: u64 = w
            .local_freight
            .as_ref()
            .map(|f| {
                f.warehouses()
                    .iter()
                    .map(|h| u64::from(h.stock[g] + h.reserve[g]))
                    .sum()
            })
            .unwrap_or(0);
        println!(
            "{g:?} | {} | {stock} | {} | {}",
            w.market.prices[g],
            w.ledger.produced[g] - before[g],
            w.ledger.produced[g]
        );
    }
    let mut armies: Vec<_> = w.countries.iter().filter(|c| c.ai).collect();
    armies.sort_by_key(|c| std::cmp::Reverse(c.army.divisions));
    for c in armies.iter().take(6) {
        let (ammo, diesel): (u64, u64) = w
            .local_freight
            .as_ref()
            .map(|f| {
                f.warehouses()
                    .iter()
                    .filter(|h| h.owner == c.id)
                    .fold((0, 0), |(a, d), h| {
                        (
                            a + u64::from(h.stock[Good::Ammunition] + h.reserve[Good::Ammunition]),
                            d + u64::from(h.stock[Good::Diesel] + h.reserve[Good::Diesel]),
                        )
                    })
            })
            .unwrap_or((0, 0));
        let order = Simulation::equipment_order(w, c.id);
        let wanted = Simulation::equipment_wanted(w, c.id);
        println!(
            "\n{}: divisions {} readiness {} treasury {} skills {:?}",
            c.name, c.army.divisions, c.army.readiness, c.treasury, c.progress.skills
        );
        println!(
            "  upkeep need ammo {} diesel {} / held ammo {ammo} diesel {diesel}",
            c.army.divisions.div_ceil(2),
            c.army.divisions.div_ceil(4)
        );
        for (g, _, _) in EQUIPMENT {
            println!(
                "  {g:?}: have {} want {} order {}",
                c.army.equipment[g], wanted[g], order[g]
            );
        }
    }
}
