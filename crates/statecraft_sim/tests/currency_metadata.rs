use statecraft_sim::{Simulation, World, persistence};

#[test]
fn legacy_currency_metadata_preserves_accounts_and_continuation() {
    let original = Simulation::default().world;
    let mut json = serde_json::to_value(&original).unwrap();
    for country in json["countries"].as_array_mut().unwrap() {
        country.as_object_mut().unwrap().remove("currency");
    }
    let legacy: World = serde_json::from_value(json).unwrap();
    assert!(legacy.countries.iter().all(|c| c.currency == "units"));
    assert_eq!(legacy.total_money(), original.total_money());
    persistence::validate(&legacy).unwrap();
    let mut expected = original;
    for c in &mut expected.countries {
        c.currency = "units".into();
    }
    let mut a = Simulation::new(expected);
    let mut b = Simulation::new(legacy);
    for _ in 0..30 {
        a.step();
        b.step();
    }
    assert_eq!(a.world, b.world);
}

#[test]
fn currency_is_catalog_metadata_and_is_validated() {
    let mut w = statecraft_sim::earth_world();
    assert_eq!(w.countries[w.player().0 as usize].currency, "ZSh");
    w.countries[0].currency = "x".repeat(17);
    assert!(persistence::validate(&w).is_err());
}
