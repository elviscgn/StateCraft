use statecraft_sim::{CountryId, earth_world};

#[test]
fn a_nation_is_chosen_once_and_then_locked() {
    let mut w = earth_world();
    assert!(!w.nation_chosen);
    let first = CountryId(3);
    w.choose_nation(first).unwrap();
    assert!(w.nation_chosen);
    assert_eq!(w.player(), first);
    // Choosing the same nation again is harmless; another nation is refused.
    w.choose_nation(first).unwrap();
    assert!(w.choose_nation(CountryId(5)).is_err());
    assert_eq!(w.player(), first);
    // The lock survives a save and reload.
    let saved = serde_json::to_string(&w).unwrap();
    let mut loaded: statecraft_sim::World = serde_json::from_str(&saved).unwrap();
    assert!(loaded.choose_nation(CountryId(5)).is_err());
}
