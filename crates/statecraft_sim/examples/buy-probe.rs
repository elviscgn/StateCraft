//! Why a purchase is refused: lane room per seller and the shipment cap.
//! `cargo run -p statecraft_sim --example buy-probe -- <save.json> <good> <amount>`
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let good_name = args.next().expect("good");
    let amount: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(1000);
    let days: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    let mut sim = Simulation::new(persistence::load(std::path::Path::new(&path)).expect("load"));
    for _ in 0..days {
        sim.step();
    }
    let w = &sim.world;
    let good = Good::ALL
        .into_iter()
        .find(|g| format!("{g:?}") == good_name)
        .expect("good");
    let me = w.player();
    let home = w.provinces.iter().find(|p| p.owner == me).unwrap().id;
    println!(
        "day {} shipments {} treasury {} price {}",
        w.day,
        w.shipments.len(),
        w.countries[me.0 as usize].treasury,
        w.market.prices[good]
    );
    println!(
        "quote {amount}: {:?}",
        w.purchase_quote(me, home, good, amount).map(|q| q.amount)
    );
    for r in w.routes.iter().filter(|r| r.a == me || r.b == me) {
        let other = if r.a == me { r.b } else { r.a };
        println!(
            "  lane to {:<14} enabled {} sea {} capacity {} used {} travel {}",
            w.countries[other.0 as usize].name,
            r.enabled,
            r.sea,
            w.lane_capacity(r),
            r.last_volume,
            r.travel_days
        );
    }
}
