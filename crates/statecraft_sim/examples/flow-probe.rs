//! Where a good is stuck: per country, idle stocked output against works that
//! wait for it, so a blocked flow shows as domestic (both in one country) or
//! international (makers and users in different countries).
//! `cargo run -p statecraft_sim --example flow-probe -- <save.json> <Good> [days]`
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let name = args.next().unwrap_or_else(|| "Coal".into());
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    let mut sim = Simulation::new(persistence::load(std::path::Path::new(&path)).expect("load"));
    for _ in 0..days {
        sim.step();
    }
    let w = &sim.world;
    let g = *Good::ALL
        .iter()
        .find(|g| format!("{g:?}") == name)
        .expect("good");
    let maker = Industry(g);
    let mut rows = Vec::new();
    for c in &w.countries {
        let mut stocked = 0u64;
        let mut stock = 0u64;
        let mut waiting = 0u64;
        for p in w.provinces.iter().filter(|p| p.owner == c.id) {
            if p.industries[maker.index()] > 0
                && p.status[maker.index()].to_string() == "Working buffer stocked"
            {
                stocked += u64::from(p.industries[maker.index()]);
            }
            stock += u64::from(w.province_stock(p.id)[g]);
            for i in Industry::ALL {
                if p.industries[i.index()] > 0 && p.status[i.index()] == Bottleneck::Input(g) {
                    waiting += u64::from(p.industries[i.index()]);
                }
            }
        }
        if stocked + waiting > 0 {
            rows.push((c.name.clone(), stocked, stock, waiting, c.trade_open));
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.1 + r.3));
    println!(
        "{name}: country | maker levels stocked up | stock held | levels waiting for it | trade open"
    );
    for r in rows.iter().take(20) {
        println!("{} | {} | {} | {} | {}", r.0, r.1, r.2, r.3, r.4);
    }
}
