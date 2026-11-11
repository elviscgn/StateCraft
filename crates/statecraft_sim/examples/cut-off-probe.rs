//! Lists conquests cut off from their holder in a save, and whom they return to.
//! `cargo run -p statecraft_sim --example cut-off-probe -- <save.json>`
use statecraft_sim::*;

fn main() {
    let path = std::env::args().nth(1).expect("save path");
    let world = persistence::load(std::path::Path::new(&path)).expect("load");
    let sim = Simulation::new(world);
    let w = &sim.world;
    let catalog = &geography::earth_catalog().provinces;
    let player = w.player();
    let conquered = (0..w.provinces.len())
        .filter(|i| catalog[*i].owner != w.provinces[*i].owner.0)
        .count();
    let cut = sim.cut_off_provinces();
    println!(
        "day {} conquered {} cut off {}",
        w.day,
        conquered,
        cut.len()
    );
    for p in cut {
        let p = &w.provinces[p.0 as usize];
        let name = |c: u16| w.countries[c as usize].name.as_str();
        println!(
            "  {:<24} held by {:<18} returns to {}{}",
            p.name,
            name(p.owner.0),
            name(catalog[p.id.0 as usize].owner),
            if p.owner == player { "  (YOURS)" } else { "" }
        );
    }
    let mine: Vec<_> = w
        .provinces
        .iter()
        .filter(|p| p.owner == player)
        .map(|p| p.name.as_str())
        .collect();
    println!("player holds {}: {:?}", mine.len(), mine);
    if let Some(look) = std::env::args().nth(2) {
        let graph = geography::province_adjacency(&w.provinces);
        let p = w
            .provinces
            .iter()
            .find(|p| p.name == look)
            .expect("province");
        for q in &graph[p.id.0 as usize] {
            let q = &w.provinces[q.0 as usize];
            println!(
                "  next to {:<22} held by {:<12} originally {}",
                q.name,
                w.countries[q.owner.0 as usize].name,
                w.countries[catalog[q.id.0 as usize].owner as usize].name
            );
        }
    }
}
