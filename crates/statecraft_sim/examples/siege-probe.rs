//! Why won battles do not take their province: loads a save and steps it.
//! `cargo run -p statecraft_sim --example siege-probe -- <save.json> [days]`
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(10);
    let world = persistence::load(std::path::Path::new(&path)).expect("load");
    let mut sim = Simulation::new(world);
    for _ in 0..=days {
        let w = &sim.world;
        let mut line = format!("day {}:", w.day);
        for war in &w.wars {
            for b in war
                .battles
                .iter()
                .filter(|b| b.attacker_ground >= geopolitics::GROUND_GOAL)
            {
                let p = b.province;
                let ships: Vec<_> = w
                    .shipments
                    .iter()
                    .filter(|s| s.from_province == Some(p) || s.to_province == Some(p))
                    .collect();
                let latest = ships.iter().map(|s| s.arrives).max();
                let mut probe = w.clone();
                let why = probe.assign_owner(p, b.attacker).err();
                line += &format!(
                    "\n  {} owner {} ships {} last-arrival {:?} besieged {} assign {:?}",
                    w.provinces[p.0 as usize].name,
                    w.provinces[p.0 as usize].owner.0,
                    ships.len(),
                    latest,
                    w.besieged(p),
                    why
                );
            }
        }
        println!("{line}");
        sim.step();
    }
}
