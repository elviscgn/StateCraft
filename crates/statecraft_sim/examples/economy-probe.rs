//! Market health over a run: goods pinned at the price floor or ceiling, what
//! installed plant levels are waiting for, world real value added and a few
//! chain prices (coal, crude iron, steel, semiconductors, sensors).
//! `cargo run -p statecraft_sim --example economy-probe -- <save.json> <days> [every]`
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(365);
    let every: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(90);
    let mut sim = Simulation::new(persistence::load(std::path::Path::new(&path)).expect("load"));
    println!(
        "day | floor | ceiling | levels | operating% demand% input% unprofitable% | real VA/month | coal crude-iron steel semis sensors | money"
    );
    for d in 0..=days {
        if d % every == 0 {
            report(&sim.world);
        }
        if d < days {
            sim.step();
        }
    }
    // STATUS=Coal,Steel prints what each industry's levels are waiting for.
    if let Ok(list) = std::env::var("STATUS") {
        for name in list.split(',') {
            let Some(g) = Good::ALL.iter().find(|g| format!("{g:?}") == name) else {
                continue;
            };
            let i = Industry(*g);
            let mut by: std::collections::BTreeMap<String, u64> = Default::default();
            let mut provinces = 0;
            for p in &sim.world.provinces {
                let l = u64::from(p.industries[i.index()]);
                if l > 0 {
                    provinces += 1;
                    *by.entry(p.status[i.index()].to_string()).or_default() += l;
                }
            }
            let buildable = sim
                .world
                .provinces
                .iter()
                .filter(|p| {
                    sim.world
                        .build_site_quote(p.owner, p.id, Build::Industry(i))
                        .is_ok()
                })
                .count();
            println!(
                "{name}: {provinces} provinces, levels by status {by:?}, provinces where a level could be built now {buildable}, demand {} supply {} traded {}",
                sim.world.market.demand[*g],
                sim.world.market.supply[*g],
                sim.world.market.traded[*g]
            );
        }
    }
}

fn report(w: &World) {
    let (mut floor, mut ceiling) = (0, 0);
    for g in Good::ALL {
        let (p, b) = (w.market.prices[g], g.base_price());
        if p <= (b / 4).max(1) {
            floor += 1;
        } else if p >= b * 10 {
            ceiling += 1;
        }
    }
    let (mut levels, mut operating, mut demand, mut input, mut unprofitable) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    for p in &w.provinces {
        for i in Industry::ALL {
            let l = u64::from(p.industries[i.index()]);
            if l == 0 {
                continue;
            }
            levels += l;
            match p.status[i.index()] {
                Bottleneck::Operating => operating += l,
                Bottleneck::Demand => demand += l,
                Bottleneck::Input(_) => input += l,
                Bottleneck::Unprofitable => unprofitable += l,
                _ => {}
            }
        }
    }
    let pct = |x: u64| x * 100 / levels.max(1);
    let va: Money = w
        .history
        .last()
        .map_or(0, |m| m.real_value_added.iter().sum());
    let q = |g: Good| w.market.prices[g];
    println!(
        "{} | {floor} | {ceiling} | {levels} | {}% {}% {}% {}% | {va} | {} {} {} {} {} | {}",
        w.day,
        pct(operating),
        pct(demand),
        pct(input),
        pct(unprofitable),
        q(Good::Coal),
        q(Good::CrudeIron),
        q(Good::Steel),
        q(Good::Semiconductors),
        q(Good::Sensors),
        w.total_money()
    );
}
