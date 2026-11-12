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
    assert_eq!(w.deposits, statecraft_sim::natural::resource_sites());
    // Only named geological deposits carry a defined resource or a declared reserve.
    assert!(
        w.deposits.iter().all(|d| {
            d.discovery == DiscoveryState::Reported || d.source_id == "african-ree-v1"
        })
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
fn resource_sites_lie_in_their_provinces_and_follow_real_endowment() {
    let catalog = earth_catalog();
    let sites = natural::resource_sites();
    assert!(
        (1000..=4096).contains(&sites.len()),
        "{} sites",
        sites.len()
    );
    let mut ids = std::collections::BTreeSet::new();
    let mut per_province = std::collections::BTreeSet::new();
    for d in &sites {
        assert!(ids.insert(d.id.as_str()), "duplicate {}", d.id);
        // One site per province and resource, except named deposits with their own grades.
        if d.source_id != "african-ree-v1" {
            assert!(per_province.insert((d.province.0, d.resource_type as u8)));
        }
        assert!(
            catalog.provinces[d.province.0 as usize]
                .geometry
                .iter()
                .any(|polygon| polygon.contains(d.position)),
            "{} outside its province",
            d.id
        );
    }
    let nation = |name: &str| {
        catalog
            .countries
            .iter()
            .position(|c| c.name == name)
            .unwrap() as u16
    };
    // Each commodity's world pool, as held by each nation's provinces today.
    let held = |country: &str, kind: ResourceType| -> u64 {
        sites
            .iter()
            .filter(|d| {
                d.resource_type == kind
                    && catalog.provinces[d.province.0 as usize].owner == nation(country)
            })
            .map(|d| d.quantity)
            .sum()
    };
    let leader = |kind: ResourceType| {
        catalog
            .countries
            .iter()
            .max_by_key(|c| held(&c.name, kind))
            .unwrap()
            .name
            .as_str()
    };
    // The world is deliberately unequal: real producers dominate their commodities.
    assert_eq!(leader(ResourceType::CrudeOil), "Arabia");
    assert_eq!(leader(ResourceType::Cobalt), "Congo");
    assert_eq!(leader(ResourceType::RareEarths), "Eastasia");
    assert_eq!(leader(ResourceType::Coal), "Laurentia");
    assert_eq!(leader(ResourceType::Copper), "Andesia");
    assert_eq!(leader(ResourceType::IronOre), "Australis");
    assert!(held("Congo", ResourceType::Cobalt) > 500_000_000);
    // Reserves, not output: Africa's unmined phosphate, manganese and bauxite count.
    assert_eq!(leader(ResourceType::Phosphate), "Maghreb");
    assert_eq!(leader(ResourceType::Bauxite), "Sahelia");
    assert_eq!(leader(ResourceType::Manganese), "Azania");
    // Platinum (Bushveld), chromium (Great Dyke) and tantalum (Kivu coltan) are African.
    assert_eq!(leader(ResourceType::Platinum), "Azania");
    assert_eq!(leader(ResourceType::Chromium), "Zambezia");
    assert_eq!(leader(ResourceType::Tantalum), "Congo");
    // Hand-checked African deposits place endowment that MRDS barely maps.
    let handchecked: Vec<_> = sites
        .iter()
        .filter(|d| d.source_id == "african-deposits-v1")
        .map(|d| d.id.as_str())
        .collect();
    assert!(handchecked.len() >= 80, "{}", handchecked.len());
    // Congo's real districts (Kivu, Maniema, Kasai, CAR, Gabon) are covered, not just Katanga.
    let congo: std::collections::BTreeSet<_> = sites
        .iter()
        .filter(|d| catalog.provinces[d.province.0 as usize].owner == nation("Congo"))
        .map(|d| d.province.0)
        .collect();
    assert!(congo.len() >= 20, "{} Congo provinces", congo.len());
    for id in [
        "african-deposits-v1:simandou:IronOre",
        "african-deposits-v1:kamoa-kakula:Copper",
        "african-deposits-v1:jwaneng:Gemstones",
    ] {
        assert!(handchecked.contains(&id), "{id}");
    }
    assert_eq!(
        sites
            .iter()
            .filter(|d| catalog.provinces[d.province.0 as usize].owner == nation("Zanzibar"))
            .count(),
        0,
        "Zanzibar receives no invented endowment"
    );
}

#[test]
fn curated_world_resources_are_saved_and_unchanged_by_conquest() {
    let mut world = earth_world();
    let before = world.deposits.clone();
    let global = before
        .iter()
        .find(|d| d.source_id == "energy-shares-v1")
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

#[test]
fn african_rare_earths_follow_published_geological_resources() {
    let catalog = earth_catalog();
    let sites = natural::resource_sites();
    let named = |key: &str| {
        sites
            .iter()
            .find(|d| d.id == format!("african-ree-v1:{key}"))
            .unwrap_or_else(|| panic!("{key} missing"))
    };
    let keys = [
        "ngualla",
        "mrima-hill",
        "kangankunde",
        "songwe-hill",
        "longonjo",
        "makuutu",
        "lofdal",
        "steenkampskraal",
        "phalaborwa",
        "monte-muambe",
        "gakara",
        "nkombwa-hill",
    ];
    for key in keys {
        assert_eq!(named(key).resource_type, ResourceType::RareEarths);
    }
    // Sizes follow contained oxide in each published resource, not today's output:
    // Kangankunde 5.6 Mt > Ngualla 4.6 Mt > Longonjo 4.5 Mt >> Gakara 7 kt.
    let q = |key| named(key).quantity;
    assert!(q("kangankunde") > q("ngualla") && q("ngualla") > q("longonjo"));
    assert!(q("longonjo") > 5 * q("songwe-hill") && q("songwe-hill") > q("lofdal"));
    assert!(q("lofdal") > 10 * q("gakara"));
    let ratio = q("ngualla") as f64 / q("phalaborwa") as f64;
    assert!((ratio - 4_601_000. / 154_000.).abs() < 0.01, "{ratio}");
    // Declared reserves, defined resources and unquantified occurrences stay distinct.
    assert_eq!(named("ngualla").discovery, DiscoveryState::Proven);
    assert_eq!(named("lofdal").discovery, DiscoveryState::Surveyed);
    assert_eq!(named("mrima-hill").discovery, DiscoveryState::Reported);
    // Grade and extraction differ: Gakara's veins are rich, Makuutu's clays lean but easy.
    assert!(named("gakara").quality > 900 && named("makuutu").quality < 200);
    assert!(
        named("makuutu").extraction_difficulty < named("steenkampskraal").extraction_difficulty
    );
    // Africa now holds substantial endowment, while Eastasia still leads by a wide margin.
    let nation = |d: &statecraft_sim::natural::Deposit| {
        catalog.countries[catalog.provinces[d.province.0 as usize].owner as usize]
            .name
            .as_str()
    };
    let african = [
        "Zanzibar",
        "Swahilia",
        "Nubia",
        "Congo",
        "Sahelia",
        "Zambezia",
        "Angola",
        "Kalaharia",
        "Azania",
        "Madagascar",
        "Maghreb",
    ];
    let ree: Vec<_> = sites
        .iter()
        .filter(|d| d.resource_type == ResourceType::RareEarths)
        .collect();
    let total: u64 = ree.iter().map(|d| d.quantity).sum();
    let share = |f: &dyn Fn(&str) -> bool| {
        ree.iter()
            .filter(|d| f(nation(d)))
            .map(|d| d.quantity)
            .sum::<u64>() as f64
            / total as f64
    };
    let africa = share(&|n| african.contains(&n));
    assert!((0.12..0.25).contains(&africa), "{africa}");
    assert!(share(&|n| n == "Eastasia") > 2. * share(&|n| n == "Zambezia"));
}

#[test]
fn every_deposit_feeds_a_mine_of_an_existing_ore() {
    let mined: Vec<ResourceType> = Industry::ALL
        .into_iter()
        .filter_map(|i| match i.recipe().source {
            goods::Source::Deposit(kind) => Some(kind),
            _ => None,
        })
        .collect();
    let w = earth_world();
    for d in &w.deposits {
        let kind = d.resource_type.mined_as();
        assert!(mined.contains(&kind), "{:?} has no mine", d.resource_type);
        assert_eq!(kind.mined_as(), kind, "an ore is mined as itself");
        assert_eq!(d.resource_type.borrowed(), kind != d.resource_type);
    }
    assert!(ResourceType::Gold.borrowed());
    assert_eq!(ResourceType::Graphite.mined_as(), ResourceType::Coal);
}

#[test]
fn an_older_save_works_its_borrowed_deposits_once_and_keeps_its_accounts() {
    let mut w = earth_world();
    // As saved before borrowed ores: no flag, no alloy tonnes in iron counts,
    // and no mine on any deposit that had no item of its own.
    w.borrowed_ores = false;
    let mut alloy = vec![0_u64; w.provinces.len()];
    let mut borrowed = vec![Vec::new(); w.provinces.len()];
    for d in &w.deposits {
        if d.resource_type.borrowed() {
            borrowed[d.province.0 as usize].push(d.resource_type.mined_as());
            if d.resource_type.mined_as() == ResourceType::IronOre {
                alloy[d.province.0 as usize] += d.quantity;
            }
        }
    }
    for (i, p) in w.provinces.iter_mut().enumerate() {
        p.iron_deposit = (u64::from(p.iron_deposit) - alloy[i]) as u32;
        for i2 in Industry::ALL {
            if let goods::Source::Deposit(kind) = i2.recipe().source
                && borrowed[i].contains(&kind)
            {
                p.industries[i2.index()] = 0;
            }
        }
    }
    // Older saves passed older validation, so wrap this one in a current
    // envelope by hand rather than through `encode`.
    let mut doc: serde_json::Value =
        serde_json::from_str(&persistence::encode(&earth_world()).unwrap()).unwrap();
    doc["world"] = serde_json::to_value(&w).unwrap();
    let raw = doc.to_string();
    let loaded = persistence::decode(&raw).unwrap();
    assert!(loaded.borrowed_ores);
    let seeded = loaded
        .provinces
        .iter()
        .zip(&w.provinces)
        .filter(|(a, b)| a.industries != b.industries)
        .count();
    assert!(seeded > 0, "countries gained their first mines on new ores");
    assert_eq!(loaded.total_money(), w.total_money());
    assert_eq!(loaded.total_goods(), w.total_goods());
    // A second load changes nothing more.
    let again = persistence::decode(&persistence::encode(&loaded).unwrap()).unwrap();
    assert_eq!(again, loaded);
    // The ground layout saved beside the old checkpoint still belongs to it:
    // the layout sidecar keeps the old world's checksum across the migration.
    let dir = std::env::temp_dir().join(format!("statecraft-borrowed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("earth-checkpoint.json");
    std::fs::write(&path, &raw).unwrap();
    assert_ne!(loaded.checksum(), w.checksum());
    assert!(persistence::compatible_layout_checksum(
        &path,
        &loaded,
        w.checksum()
    ));
    assert!(!persistence::compatible_layout_checksum(
        &path,
        &loaded,
        loaded.checksum() ^ 1
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}
