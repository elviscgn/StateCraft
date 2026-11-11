//! Whether the player's enemies would accept peace, and what conquest needs.
//! `cargo run -p statecraft_sim --example peace-probe -- <save.json>`
use statecraft_sim::*;

fn main() {
    let path = std::env::args().nth(1).expect("save path");
    let sim = Simulation::new(persistence::load(std::path::Path::new(&path)).expect("load"));
    let w = &sim.world;
    let me = w.player();
    for war in w
        .wars
        .iter()
        .filter(|x| x.attacker == me || x.defender == me)
    {
        let enemy = if war.attacker == me {
            war.defender
        } else {
            war.attacker
        };
        let c = &w.countries[enemy.0 as usize];
        let battles: Vec<String> = war
            .battles
            .iter()
            .map(|b| {
                format!(
                    "{} ({} attacking {}-{})",
                    w.provinces[b.province.0 as usize].name,
                    w.countries[b.attacker.0 as usize].name,
                    b.attacker_ground,
                    b.defender_ground
                )
            })
            .collect();
        println!(
            "{}: provinces {} divisions {} peace refused {} war days {}",
            c.name,
            w.provinces.iter().filter(|p| p.owner == enemy).count(),
            c.army.divisions,
            sim.peace_refused(me, enemy),
            w.day - war.started
        );
        println!("  battles: {battles:?}");
    }
    println!("my divisions {}", w.countries[me.0 as usize].army.divisions);
}
