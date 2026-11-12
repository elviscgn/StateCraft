//! Which countries could fight the player on even terms: strength each way,
//! army, treasury and how many of their provinces the player can reach today.
//! `cargo run -p statecraft_sim --example rivals-probe -- <save.json>`
use statecraft_sim::*;

fn main() {
    let path = std::env::args().nth(1).expect("save path");
    let world = persistence::load(std::path::Path::new(&path)).expect("load");
    let sim = Simulation::new(world);
    let w = &sim.world;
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
            "{} | {} | {} | {} | {} | {} | {} | {}",
            c.name,
            theirs,
            ours,
            c.army.divisions,
            geopolitics::potential_army(w, c.id),
            c.treasury,
            n,
            reach
        );
    }
}
