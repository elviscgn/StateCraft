use statecraft_sim::{CURRENCY, Simulation, World, persistence};

#[test]
fn legacy_currency_metadata_preserves_accounts_and_continuation() {
    let original = Simulation::default().world;
    let mut json = serde_json::to_value(&original).unwrap();
    for country in json["countries"].as_array_mut().unwrap() {
        country.as_object_mut().unwrap().remove("currency");
    }
    let legacy: World = serde_json::from_value(json).unwrap();
    assert!(legacy.countries.iter().all(|c| c.currency == CURRENCY));
    assert_eq!(legacy.total_money(), original.total_money());
    persistence::validate(&legacy).unwrap();
    let mut expected = original;
    for c in &mut expected.countries {
        c.currency = CURRENCY.into();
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
fn every_country_uses_the_shared_crown_and_names_are_validated() {
    let mut w = statecraft_sim::earth_world();
    assert!(w.countries.iter().all(|c| c.currency == CURRENCY));
    assert!(
        statecraft_sim::small_world()
            .countries
            .iter()
            .all(|c| c.currency == CURRENCY)
    );
    w.countries[0].currency = "x".repeat(17);
    assert!(persistence::validate(&w).is_err());
}
