//! Save tool: puts back the led country's works that maintenance scrapped while
//! idle (before the player's works were exempt), as the news recorded them.
//! Reads one checkpoint and writes another; the input is never changed.
//!
//! `cargo run -p statecraft_sim --example restore-scrapped -- IN.json OUT.json [NEWS...]`
//!
//! News keeps only recent items: older scrapping reports (copied from an earlier
//! save) can be passed after the paths, exactly as the news worded them.
//!
//! Each scrapped level gave its state-owned steel back to the province's
//! stockpile; that steel is taken back where it is still held (the goods ledger
//! is reversed with it). A level whose steel was already spent is restored
//! anyway, as a correction of the rule, and reported. The ground layout sidecar
//! is bound to the world checksum: re-stamp it with the printed checksum.
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: restore-scrapped IN.json OUT.json [NEWS...]");
        std::process::exit(2);
    };
    assert_ne!(input, output, "write to a new file");
    let raw = std::fs::read_to_string(&input).expect("read save");
    let mut w = persistence::decode(&raw).expect("decode save");
    let me = w.player();
    let goods = w.total_goods();
    let money = w.total_money();
    let mut restored = 0;
    let scrapped: Vec<String> = w
        .news
        .iter()
        .map(|n| n.text.clone())
        .chain(args)
        .filter(|t| t.starts_with("An idle ") && t.contains(" was scrapped: "))
        .collect();
    for text in scrapped {
        let rest = &text["An idle ".len()..];
        let Some((name, rest)) = rest.split_once(" in ") else {
            continue;
        };
        let Some((province, _)) = rest.split_once(" was scrapped") else {
            continue;
        };
        let Some(industry) = Industry::ALL
            .into_iter()
            .find(|i| i.recipe().name.to_lowercase() == name)
        else {
            println!("  skipped (unknown works): {text}");
            continue;
        };
        let Some(p) = w
            .provinces
            .iter()
            .position(|p| p.owner == me && p.name == province)
        else {
            println!("  skipped (province not held): {text}");
            continue;
        };
        let id = w.provinces[p].id;
        let level = w.provinces[p].industries[industry.index()];
        let steel = Build::Industry(industry).salvage_on(w.map, level + 1);
        let g = Good::Steel.index();
        let mut taken = 0;
        if let Some(f) = &mut w.local_freight {
            let house = f.warehouse_mut(id).expect("warehouse");
            let from_reserve = steel.min(house.reserve[g]);
            house.reserve[g] -= from_reserve;
            let from_stock = (steel - from_reserve).min(house.stock[g]);
            house.stock[g] -= from_stock;
            taken = from_reserve + from_stock;
        }
        w.ledger.produced[g] -= u64::from(taken);
        w.provinces[p].industries[industry.index()] += 1;
        w.provinces[p].neglected[industry.index()] = 0;
        restored += 1;
        println!(
            "  restored a {name} in {province} (level {level} -> {}), took back {taken} of {steel} salvaged steel",
            level + 1
        );
    }
    w.news.retain(|n| !n.text.contains(" was scrapped: "));
    persistence::validate(&w).expect("valid world");
    assert_eq!(w.total_money(), money, "money is conserved");
    // Goods only left stock with their ledger entry reversed.
    let after = w.total_goods();
    for good in Good::ALL {
        assert!(after[good] <= goods[good]);
    }
    persistence::save_atomic(std::path::Path::new(&output), &w).expect("write save");
    println!("restored {restored} levels; wrote {output} (day {})", w.day);
    println!("checksum {}", w.checksum());
}
