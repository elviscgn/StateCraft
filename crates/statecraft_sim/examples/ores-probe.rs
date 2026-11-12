//! Deposits worked as another ore: the mines an older save gains on load, then
//! world prices and output of each ore as days pass.
//! `cargo run -p statecraft_sim --example ores-probe -- <save.json> <days> [every]`
use statecraft_sim::*;

const ORES: [Good; 8] = [
    Good::IronOre,
    Good::CopperOre,
    Good::Coal,
    Good::Bauxite,
    Good::RareEarthOre,
    Good::PhosphateRock,
    Good::Steel,
    Good::Aluminium,
];

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(90);
    let every: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(30);
    let raw = std::fs::read_to_string(&path).expect("read");
    let before: serde_json::Value = serde_json::from_str(&raw).expect("json");
    let world = persistence::decode(&raw).expect("decode");
    let mut seeded = 0;
    for (p, old) in world
        .provinces
        .iter()
        .zip(before["world"]["provinces"].as_array().expect("provinces"))
    {
        for i in Industry::ALL
            .into_iter()
            .filter(|i| matches!(i.recipe().source, goods::Source::Deposit(_)))
        {
            let was = old["industries"][i.recipe().output.variant()]
                .as_u64()
                .unwrap_or(0);
            if u64::from(p.industries[i.index()]) > was {
                seeded += 1;
                if std::env::var_os("LIST").is_some() {
                    println!(
                        "  seeded {} in {} ({})",
                        i.recipe().name,
                        p.name,
                        world.countries[p.owner.0 as usize].name
                    );
                }
            }
        }
    }
    println!("{seeded} mines seeded");
    let mut sim = Simulation::new(world);
    let goods = sim.world.total_goods();
    for day in 0..=days {
        if day % every == 0 {
            let w = &sim.world;
            print!("day {}", w.day);
            for g in ORES {
                print!(
                    " | {} {} (base {}) made {}",
                    g.name(),
                    w.market.prices[g],
                    g.base_price(),
                    w.ledger.produced[g]
                );
            }
            println!();
        }
        if day < days {
            sim.step();
        }
    }
    let _ = goods;
}
