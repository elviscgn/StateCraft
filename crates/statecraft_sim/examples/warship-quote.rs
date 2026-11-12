//! Why a government cannot buy a warship abroad: its quote and the world's holders.
//! `cargo run -p statecraft_sim --example warship-quote -- <save.json> <country>`
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let name = args.next().expect("country");
    let world = persistence::load(std::path::Path::new(&path)).expect("load");
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    let mut sim = Simulation::new(world);
    let w = &sim.world;
    let c = w
        .countries
        .iter()
        .find(|c| c.name == name)
        .expect("country")
        .id;
    let g = Good::Warships;
    println!(
        "price {} treasury {}",
        w.market.prices[g], w.countries[c.0 as usize].treasury
    );
    if let Some(f) = &w.local_freight {
        for h in f
            .warehouses()
            .iter()
            .filter(|h| h.stock[g] + h.reserve[g] > 0)
        {
            println!(
                "  held: {} in {} stock {} reserve {}",
                w.countries[h.owner.0 as usize].name,
                w.provinces[h.province.0 as usize].name,
                h.stock[g],
                h.reserve[g]
            );
        }
    }
    for p in w.provinces.iter().filter(|p| p.owner == c && p.ports > 0) {
        println!(
            "  quote at {}: {:?}",
            p.name,
            w.purchase_quote(c, p.id, g, 1).map(|_| "ok")
        );
    }
    for _ in 0..days {
        sim.step();
        let w = &sim.world;
        let reserve: u32 = w
            .local_freight
            .as_ref()
            .map(|f| {
                f.warehouses()
                    .iter()
                    .filter(|h| h.owner == c)
                    .map(|h| h.reserve[g])
                    .sum()
            })
            .unwrap_or(0);
        let incoming: u64 = w
            .provinces
            .iter()
            .filter(|p| p.owner == c)
            .map(|p| w.province_incoming(p.id, g))
            .sum();
        println!(
            "day {} treasury {} ships {} reserve {} incoming {}",
            w.day,
            w.countries[c.0 as usize].treasury,
            w.countries[c.0 as usize].army.equipment[g],
            reserve,
            incoming
        );
    }
}
