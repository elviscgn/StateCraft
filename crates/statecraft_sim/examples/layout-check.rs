//! Whether a checkpoint's layout sidecar checksum survives loading with this build.
//! `cargo run -p statecraft_sim --example layout-check -- <save.json> <layout checksum>`
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = std::path::PathBuf::from(args.next().expect("save path"));
    let checksum: u64 = args.next().and_then(|a| a.parse().ok()).expect("checksum");
    let world = persistence::load(&path).expect("load");
    println!("day {} borrowed_ores {}", world.day, world.borrowed_ores);
    println!("loaded checksum {} wanted {}", world.checksum(), checksum);
    println!(
        "compatible {}",
        persistence::compatible_layout_checksum(&path, &world, checksum)
    );
    let raw = std::fs::read_to_string(&path).unwrap();
    let again = persistence::decode(&raw).expect("decode");
    println!("decode == load {}", again == world);
    let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
    println!("ruleset {:?}", doc["ruleset"]);
    let old: World = serde_json::from_value(doc["world"].clone()).unwrap();
    println!("old raw checksum {}", old.checksum());
    let a = serde_json::to_value(&old).unwrap();
    for (k, v) in doc["world"].as_object().unwrap() {
        if a.get(k) != Some(v) {
            println!("differs: {k}");
        }
    }
    for k in a.as_object().unwrap().keys() {
        if doc["world"].get(k).is_none() {
            println!("new key: {k}");
        }
    }
}
