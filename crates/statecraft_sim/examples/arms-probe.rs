//! The arms industry: each war good's recipe, its batch margin for a few large
//! AI governments, installed levels worldwide, and why AI investment passes it by.
//! `cargo run -p statecraft_sim --example arms-probe -- <save.json> [days]`
use statecraft_sim::geopolitics::EQUIPMENT;
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    let world = persistence::load(std::path::Path::new(&path)).expect("load");
    let mut sim = Simulation::new(world);
    for _ in 0..days {
        sim.step();
    }
    let w = &sim.world;
    println!("day {}", w.day);
    let goods: Vec<Good> = [Good::Ammunition, Good::InfantryWeapons]
        .into_iter()
        .chain(EQUIPMENT.iter().map(|e| e.0))
        .collect();
    let names = ["Eastasia", "Hindustan", "Laurentia", "Rhenmark", "Arabia"];
    let ids: Vec<CountryId> = names
        .iter()
        .filter_map(|n| w.countries.iter().find(|c| c.name == *n).map(|c| c.id))
        .collect();
    for g in goods {
        let i = Industry(g);
        let r = i.recipe_on(w.map);
        let levels: u32 = w
            .provinces
            .iter()
            .map(|p| u32::from(p.industries[i.index()]))
            .sum();
        let made: u32 = w
            .provinces
            .iter()
            .map(|p| p.last_batches[i.index()])
            .sum::<u32>()
            * r.output_amount;
        let inputs: Vec<String> = r
            .inputs
            .iter()
            .map(|(g, q)| format!("{q} {g:?}@{}", w.market.prices[*g]))
            .collect();
        let owed: u64 = w
            .import_orders
            .iter()
            .filter(|o| o.good == g)
            .map(|o| u64::from(o.remaining))
            .sum();
        let stock: u64 = w
            .local_freight
            .as_ref()
            .map(|f| f.warehouses().iter().map(|h| u64::from(h.stock[g])).sum())
            .unwrap_or(0);
        println!(
            "\n{g:?}: on order {owed} | market stock {stock} | demand {} supply {}",
            w.market.demand[g], w.market.supply[g]
        );
        println!(
            "{g:?}: price {} | out {} | workers {} | energy {} | cost {} | world levels {levels}, made today {made}\n  inputs {}",
            w.market.prices[g],
            r.output_amount,
            r.workers,
            r.energy,
            r.cost,
            inputs.join(", ")
        );
        for c in &ids {
            let mine: u32 = w
                .provinces
                .iter()
                .filter(|p| p.owner == *c)
                .map(|p| u32::from(p.industries[i.index()]))
                .sum();
            let quote = w
                .provinces
                .iter()
                .filter(|p| p.owner == *c && p.construction.is_none())
                .find_map(|p| w.build_site_quote(*c, p.id, Build::Industry(i)).ok());
            println!(
                "  {}: margin {} levels {mine} build quote {:?}",
                w.countries[c.0 as usize].name,
                enterprise::batch_margin(w, i, *c),
                quote
            );
        }
    }
}
