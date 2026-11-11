//! Who could land on the player's provinces: ports in reach and warships.
//! `cargo run -p statecraft_sim --example reach-probe -- [save.json] [days]`
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let world = match args.next() {
        Some(p) if p != "-" => persistence::load(std::path::Path::new(&p)).expect("load"),
        _ => {
            let mut w = earth_world();
            let z = w
                .countries
                .iter()
                .find(|c| c.name == "Zanzibar")
                .unwrap()
                .id;
            w.choose_nation(z).unwrap();
            w
        }
    };
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    let mut sim = Simulation::new(world);
    for _ in 0..days {
        sim.step();
    }
    let w = &sim.world;
    let me = w.player();
    for c in w.countries.iter().filter(|c| c.ai) {
        let ports: Vec<&str> = w
            .provinces
            .iter()
            .filter(|q| q.owner == c.id && q.ports > 0)
            .filter(|q| {
                w.provinces
                    .iter()
                    .any(|p| p.owner == me && geopolitics::within_sea_reach(q, p))
            })
            .map(|q| q.name.as_str())
            .collect();
        let land = w
            .land_borders
            .iter()
            .any(|(a, b)| (*a == c.id && *b == me) || (*a == me && *b == c.id));
        if !ports.is_empty() || land {
            println!(
                "{} warships {} ports-in-reach {:?} land-border {} divisions {}",
                c.name,
                c.army.equipment[Good::Warships],
                ports,
                land,
                c.army.divisions
            );
            println!(
                "  treasury {} warship price {} wanted {:?} order {:?} stock available {}",
                c.treasury,
                w.market.prices[Good::Warships],
                Simulation::equipment_wanted(w, c.id)[Good::Warships],
                Simulation::equipment_order(w, c.id)[Good::Warships],
                geopolitics::army_available(w, c.id, Good::Warships)
            );
        }
    }
}
