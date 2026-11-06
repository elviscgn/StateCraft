use statecraft_sim::{
    natural::{DiscoveryState, ResourceType},
    *,
};
#[test]
fn regional_data_has_real_relief_land_cover_and_bounded_inputs() {
    assert!(terrain::metres(37.35, -3.07) > 4500.); // Kilimanjaro massif, source DSM.
    assert!(terrain::regional_xy(39.3, -6.1).is_some());
    assert!(terrain::regional_xy(18., -33.).is_none());
    assert_eq!(terrain::landcover(40.5, -6.5), Some(80));
    let mut land = 0;
    let mut forest = 0;
    let mut crop = 0;
    let mut shore = 0;
    for y in 0..60 {
        for x in 0..50 {
            let p = terrain::inputs(36.05 + x as f64 * 0.1, -8.95 + y as f64 * 0.1).unwrap();
            assert!(
                [
                    p.agriculture,
                    p.forestry,
                    p.solar,
                    p.wind_exposure,
                    p.hydro_relief,
                    p.port_suitability,
                    p.slope_permille
                ]
                .into_iter()
                .all(|v| v <= 1000)
            );
            land += usize::from(p.elevation_metres > 1.);
            forest += usize::from(p.forest_cover_permille > 0);
            crop += usize::from(p.cropland_cover_permille > 0);
            shore += usize::from(p.port_suitability > 0);
        }
    }
    assert!(land > 100 && forest > 100 && crop > 10 && shore > 0);
}
#[test]
fn deposits_are_geographic_estimates_not_owned_or_relocated_by_conquest() {
    let mut w = earth_world();
    assert_eq!(w.deposits.len(), 38 + 72);
    assert!(
        w.deposits
            .iter()
            .all(|d| d.discovery == DiscoveryState::Reported)
    );
    let deposits = w.deposits.clone();
    let id = w.deposits[0].province;
    w.assign_owner(id, CountryId(0)).unwrap();
    assert_eq!(w.deposits, deposits);
    persistence::validate(&w).unwrap();
    let encoded = persistence::encode(&w).unwrap();
    assert_eq!(persistence::decode(&encoded).unwrap(), w);
    let broken = encoded.replacen("\"quality\":", "\"quality\":10000,\"discard\":", 1);
    assert!(persistence::decode(&broken).is_err());
}
#[test]
fn mining_depletes_geological_reserves_and_preserves_existing_accounting() {
    let w = earth_world();
    let before: u64 = w
        .deposits
        .iter()
        .filter(|d| d.resource_type == ResourceType::IronOre)
        .map(|d| d.quantity)
        .sum();
    let money = w.total_money();
    let mut sim = Simulation::new(w);
    for _ in 0..365 {
        sim.step();
    }
    let after: u64 = sim
        .world
        .deposits
        .iter()
        .filter(|d| d.resource_type == ResourceType::IronOre)
        .map(|d| d.quantity)
        .sum();
    assert!(after < before);
    assert_eq!(sim.world.total_money(), money);
    persistence::validate(&sim.world).unwrap();
    let mut loaded =
        Simulation::new(persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap());
    for _ in 0..100 {
        sim.step();
        loaded.step();
    }
    assert_eq!(sim.world, loaded.world);
}

#[test]
fn global_resource_atlas_uses_real_province_geometry_not_country_bonuses() {
    let catalog = earth_catalog();
    let sites = natural::global_deposits(catalog);
    assert_eq!(sites.len(), 72);
    assert!(sites.iter().all(|d| {
        d.source_id == "gameplay-atlas-v1"
            && d.source_url.is_empty()
            && catalog.provinces[d.province.0 as usize]
                .geometry
                .iter()
                .any(|polygon| polygon.contains(d.position))
    }));
    let mut ids = std::collections::BTreeSet::new();
    assert!(sites.iter().all(|d| ids.insert(d.id.as_str())));

    let zanzibar = catalog
        .countries
        .iter()
        .position(|c| c.name == "Zanzibar")
        .unwrap() as u16;
    assert!(
        !sites
            .iter()
            .any(|d| catalog.provinces[d.province.0 as usize].owner == zanzibar)
    );

    for resource in [
        ResourceType::IronOre,
        ResourceType::Copper,
        ResourceType::Bauxite,
        ResourceType::Coal,
        ResourceType::CrudeOil,
        ResourceType::NaturalGas,
        ResourceType::Lithium,
        ResourceType::Nickel,
        ResourceType::Cobalt,
        ResourceType::RareEarths,
        ResourceType::Uranium,
        ResourceType::Phosphate,
    ] {
        assert!(
            sites.iter().any(|d| d.resource_type == resource),
            "missing {resource:?} from global atlas"
        );
    }
}

#[test]
fn curated_world_resources_are_saved_and_unchanged_by_conquest() {
    let mut world = earth_world();
    let before = world.deposits.clone();
    let global = before
        .iter()
        .find(|d| d.source_id == "gameplay-atlas-v1")
        .unwrap();
    let pid = global.province;
    let original_owner = world.provinces[pid.0 as usize].owner;
    let new_owner = if original_owner == CountryId(0) {
        CountryId(1)
    } else {
        CountryId(0)
    };
    world.assign_owner(pid, new_owner).unwrap();
    assert_eq!(world.deposits, before);
    let save = persistence::encode(&world).unwrap();
    assert_eq!(persistence::decode(&save).unwrap(), world);
}
