//! Which countries could fight the player on even terms: strength each way,
//! army, treasury and how many of their provinces the player can reach today.
//! `cargo run -p statecraft_sim --example rivals-probe -- <save.json> [days]`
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
    let sim = sim;
    let w = &sim.world;
    println!("day {}", w.day);
    let me = w.player();
    let mine = &w.countries[me.0 as usize];
    println!(
        "player {} divisions {} treasury {}",
        mine.name, mine.army.divisions, mine.treasury
    );
    let mut rows: Vec<_> = w
        .countries
        .iter()
        .filter(|c| c.id != me)
        .map(|c| {
            let owned: Vec<_> = w.provinces.iter().filter(|p| p.owner == c.id).collect();
            let reach = owned.iter().filter(|p| sim.within_reach(me, p.id)).count();
            (
                sim.front_strength(c.id, me),
                sim.front_strength(me, c.id),
                c,
                owned.len(),
                reach,
            )
        })
        .filter(|r| r.3 > 0)
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.0));
    println!(
        "country | their attack on you | your attack on them | divisions | potential | treasury | provinces | reachable"
    );
    for (theirs, ours, c, n, reach) in rows.iter().take(25) {
        println!(
            "{} | {} | {} | {} | {} | {} | {} | {} | readiness {} skills {:?}",
            c.name,
            theirs,
            ours,
            c.army.divisions,
            geopolitics::potential_army(w, c.id),
            c.treasury,
            n,
            reach,
            c.army.readiness,
            c.progress.skills
        );
    }
}
