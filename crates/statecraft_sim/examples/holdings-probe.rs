//! Steps a save and prints every change of hands involving the player.
//! `cargo run -p statecraft_sim --example holdings-probe -- <save.json> <days>`
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(30);
    let mut sim = Simulation::new(persistence::load(std::path::Path::new(&path)).expect("load"));
    let me = sim.world.player();
    let mut owners: Vec<CountryId> = sim.world.provinces.iter().map(|p| p.owner).collect();
    let mut seen = sim.world.news.len();
    for _ in 0..days {
        sim.step();
        let w = &sim.world;
        for (i, p) in w.provinces.iter().enumerate() {
            if p.owner != owners[i] && (p.owner == me || owners[i] == me) {
                println!(
                    "day {} {}: {} -> {}",
                    w.day,
                    p.name,
                    w.countries[owners[i].0 as usize].name,
                    w.countries[p.owner.0 as usize].name
                );
            }
            owners[i] = p.owner;
        }
        let me_name = &w.countries[me.0 as usize].name;
        for n in w.news.iter().skip(seen.min(w.news.len())) {
            if n.text.contains(me_name.as_str())
                && (n.text.contains("cut off")
                    || n.text.contains("takes")
                    || n.text.contains("calls off"))
            {
                println!("  news {}: {}", n.day, n.text);
            }
        }
        seen = w.news.len();
    }
}
