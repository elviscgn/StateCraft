use statecraft_sim::*;
fn at(w: &World, lon: f64, lat: f64) -> Option<&Province> {
    let p = [(lon * 1e6).round() as i32, (lat * 1e6).round() as i32];
    w.provinces
        .iter()
        .find(|p1| p1.geometry.iter().any(|g| g.contains(p)))
}
#[test]
fn earth_sources_and_african_sovereignty_are_preserved() {
    let w = earth_world();
    assert_eq!(w.countries.len(), 34);
    assert_eq!(
        earth_catalog()
            .countries
            .iter()
            .filter(|c| c.region == "Africa")
            .count(),
        11
    );
    assert!(!w.countries.iter().any(|c| c.name == "Capeland"));
    for (lon, lat, name) in [
        (18.42, -33.92, "Azania"),
        (28.23, -29.61, "Azania"),
        (31.47, -26.52, "Azania"),
        (47.5, -18.9, "Madagascar"),
        (39.28, -6.05, "Zanzibar"),
        (35., -6., "Swahilia"),
    ] {
        let p = at(&w, lon, lat).unwrap_or_else(|| panic!("{name} location missing"));
        assert_eq!(w.countries[p.owner.0 as usize].name, name);
    }
    assert_eq!(
        w.provinces
            .iter()
            .filter(|p| p.owner == CountryId(0))
            .count(),
        1
    );
    persistence::validate(&w).unwrap();
}
#[test]
fn every_nation_can_be_led_without_free_assets_or_changed_rules() {
    let mut w = earth_world();
    let money = w.total_money();
    let goods = w.total_goods();
    for i in 0..w.countries.len() {
        let id = CountryId(i as u16);
        w.lead(id).unwrap();
        assert_eq!(w.player(), id);
        assert_eq!(w.countries.iter().filter(|c| !c.ai).count(), 1);
        assert!(w.provinces.iter().any(|p| p.owner == id));
    }
    assert_eq!(w.total_money(), money);
    assert_eq!(w.total_goods(), goods);
    let saved = persistence::decode(&persistence::encode(&w).unwrap()).unwrap();
    assert_eq!(w, saved);
}
#[test]
fn ownership_and_save_continuation_do_not_replace_geography() {
    let mut w = earth_world();
    let geometry = w.provinces[0].geometry.clone();
    let people = w.population(CountryId(0));
    let money = w.total_money();
    let goods = w.total_goods();
    w.assign_owner(ProvinceId(0), CountryId(1)).unwrap();
    assert_eq!(w.provinces[0].geometry, geometry);
    assert_eq!(w.population(CountryId(0)), 0);
    assert!(w.population(CountryId(1)) >= people);
    assert_eq!(w.total_goods(), goods);
    assert_eq!(w.total_money(), money);
    let mut a = Simulation::new(w);
    for _ in 0..100 {
        a.step();
    }
    let mut b =
        Simulation::new(persistence::decode(&persistence::encode(&a.world).unwrap()).unwrap());
    for _ in 0..365 {
        a.step();
        b.step();
    }
    assert_eq!(a.world, b.world);
    assert_eq!(a.world.total_money(), money);
    persistence::validate(&a.world).unwrap();
}
#[test]
fn fixed_point_polygon_holes_and_small_islands_are_selectable() {
    let poly = GeoPolygon {
        rings: vec![
            vec![[0, 0], [100, 0], [100, 100], [0, 100]],
            vec![[30, 30], [70, 30], [70, 70], [30, 70]],
        ],
    };
    assert!(poly.contains([10, 10]));
    assert!(!poly.contains([50, 50]));
    assert!(!poly.contains([101, 10]));
}

fn components(
    w: &statecraft_sim::World,
    graph: &[Vec<statecraft_sim::ProvinceId>],
    country: &str,
) -> usize {
    let id = w.countries.iter().find(|c| c.name == country).unwrap().id;
    let own: Vec<usize> = w
        .provinces
        .iter()
        .filter(|p| p.owner == id)
        .map(|p| p.id.0 as usize)
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut groups = 0;
    for &start in &own {
        if !seen.insert(start) {
            continue;
        }
        groups += 1;
        let mut stack = vec![start];
        while let Some(at) = stack.pop() {
            for n in &graph[at] {
                let n = n.0 as usize;
                if own.contains(&n) && seen.insert(n) {
                    stack.push(n);
                }
            }
        }
    }
    groups
}

#[test]
fn mainland_provinces_form_one_connected_adjacency_graph() {
    let w = statecraft_sim::earth_world();
    let graph = statecraft_sim::province_adjacency(&w.provinces);
    assert_eq!(graph.len(), w.provinces.len());
    for (a, list) in graph.iter().enumerate() {
        for b in list {
            assert!(
                graph[b.0 as usize].iter().any(|n| n.0 as usize == a),
                "symmetry"
            );
            assert_ne!(b.0 as usize, a);
        }
    }
    // Congo is one contiguous mainland country, and it borders other countries' provinces.
    assert_eq!(components(&w, &graph, "Congo"), 1);
    let congo = w.countries.iter().find(|c| c.name == "Congo").unwrap().id;
    assert!(w.provinces.iter().filter(|p| p.owner == congo).any(|p| {
        graph[p.id.0 as usize]
            .iter()
            .any(|n| w.provinces[n.0 as usize].owner != congo)
    }));
    // Zanzibar is an island country: no land neighbours.
    let zanzibar = w
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    assert!(
        w.provinces
            .iter()
            .filter(|p| p.owner == zanzibar)
            .all(|p| graph[p.id.0 as usize].is_empty())
    );
    // Deterministic.
    assert_eq!(graph, statecraft_sim::province_adjacency(&w.provinces));
}

#[test]
fn provinces_follow_real_admin_borders_not_a_grid() {
    let w = earth_world();
    assert!(w.provinces.len() > 1000);
    for (lon, lat, province, nation) in [
        (27.48, -11.66, "Katanga", "Congo"),
        (11.58, 48.14, "Bayern", "Rhenmark"),
        (-82.99, 39.96, "Ohio", "Laurentia"),
        (80.95, 26.85, "Uttar Pradesh", "Hindustan"),
        (121.47, -30.75, "Western Australia", "Australis"),
        (-96.80, 32.78, "Texas", "Laurentia"),
    ] {
        let p = at(&w, lon, lat).expect("city lies in a province");
        assert_eq!(p.name, province);
        assert_eq!(w.countries[p.owner.0 as usize].name, nation);
    }
    // Neighbouring provinces share identical border segments; no segment is
    // claimed by three provinces, so coasts and land borders render correctly.
    let mut edges = std::collections::BTreeMap::new();
    for p in &w.provinces {
        for g in &p.geometry {
            for r in &g.rings {
                for (a, b) in r.iter().zip(r.iter().cycle().skip(1)).take(r.len()) {
                    *edges.entry((*a.min(b), *a.max(b))).or_insert(0u8) += 1;
                }
            }
        }
    }
    assert!(edges.values().all(|n| *n <= 2));
    let names: std::collections::BTreeSet<_> = w.provinces.iter().map(|p| &p.name).collect();
    assert_eq!(
        names.len(),
        w.provinces.len(),
        "settlement names are unique"
    );
}

#[test]
fn checkpoints_from_another_province_map_are_rejected() {
    let mut w = earth_world();
    w.provinces[1].geometry[0].rings[0][0][0] += 1;
    let text = persistence::encode(&w).unwrap();
    assert!(persistence::decode(&text).is_err());
    let text = persistence::encode(&earth_world()).unwrap();
    persistence::decode(&text).unwrap();
}
