use statecraft_sim::rankings::{Measure, places, ranked, standings};
use statecraft_sim::{CountryId, Money, Simulation, earth_world, history, rankings};

#[test]
fn standings_add_up_to_the_world_and_follow_province_ownership() {
    let w = earth_world();
    let list = standings(&w);
    assert_eq!(list.len(), w.countries.len());
    let people: u64 = w
        .settlements
        .iter()
        .map(|s| u64::from(s.population))
        .sum::<u64>()
        * u64::from(w.people_per_resident);
    assert_eq!(list.iter().map(|s| s.population).sum::<u64>(), people);
    assert_eq!(
        list.iter().map(|s| s.provinces as usize).sum::<usize>(),
        w.provinces.len()
    );
    // Shares are floored per country, so the world total falls just short of 100%.
    let kinds = {
        let mut seen: Vec<_> = w.deposits.iter().map(|d| d.resource_type).collect();
        seen.sort_by_key(|k| *k as usize);
        seen.dedup();
        seen.len() as u32
    };
    let total: u32 = list.iter().map(|s| s.resource_share_bp).sum();
    assert!(
        (10_000 - w.countries.len() as u32..=10_000).contains(&total),
        "{total}"
    );
    assert_eq!(list.iter().map(|s| s.resources_led).sum::<u32>(), kinds);
    for s in &list {
        assert_eq!(s.treasury, w.countries[s.country.0 as usize].treasury);
    }

    // A province changing hands takes its deposits with it.
    let rich = w
        .provinces
        .iter()
        .max_by_key(|p| {
            w.deposits
                .iter()
                .filter(|d| d.province == p.id)
                .map(|d| d.quantity)
                .sum::<u64>()
        })
        .unwrap();
    let from = rich.owner;
    let to = CountryId(if from.0 == 0 { 1 } else { 0 });
    let mut moved = w.clone();
    moved.provinces[rich.id.0 as usize].owner = to;
    let after = standings(&moved);
    assert!(after[to.0 as usize].resource_share_bp > list[to.0 as usize].resource_share_bp);
    assert!(after[from.0 as usize].resource_share_bp < list[from.0 as usize].resource_share_bp);
}

#[test]
fn rankings_order_measured_values_and_leave_the_world_unchanged() {
    let mut sim = Simulation::new(earth_world());
    sim.advance(3);
    let before = sim.world.clone();
    for measure in [
        Measure::Treasury,
        Measure::Resources,
        Measure::Exports,
        Measure::Population,
        Measure::Power,
        Measure::Military,
        Measure::Industry,
    ] {
        let list = ranked(&sim.world, measure);
        let value = |s: &statecraft_sim::rankings::Standing| s.value(measure);
        assert!(list.windows(2).all(|p| value(&p[0]) >= value(&p[1])));
        let mut ids: Vec<_> = list.iter().map(|s| s.country.0).collect();
        ids.sort();
        assert_eq!(
            ids,
            (0..sim.world.countries.len() as u16).collect::<Vec<_>>()
        );
        // Equal values keep country order.
        assert!(
            list.windows(2)
                .all(|p| value(&p[0]) != value(&p[1]) || p[0].country.0 < p[1].country.0)
        );
        let place = places(&list, measure);
        assert_eq!(place[0], 1);
        for i in 1..list.len() {
            let tied = value(&list[i]) == value(&list[i - 1]);
            assert_eq!(place[i], if tied { place[i - 1] } else { i + 1 });
        }
    }
    assert_eq!(sim.world, before);
}

#[test]
fn equal_figures_share_a_place() {
    // The small fixture's treasuries start equal, so no nation is first by order alone.
    let w = statecraft_sim::small_world();
    assert!(
        w.countries
            .iter()
            .all(|c| c.treasury == w.countries[0].treasury)
    );
    let list = ranked(&w, Measure::Treasury);
    assert!(places(&list, Measure::Treasury).iter().all(|p| *p == 1));
}

#[test]
fn development_and_chart_series_read_the_monthly_record() {
    let mut sim = Simulation::new(earth_world());
    assert!(rankings::development(&sim.world).is_empty());
    sim.advance(60);
    let w = &sim.world;
    let all: Vec<CountryId> = w.countries.iter().map(|c| c.id).collect();
    let world = history::series(w, &all);
    assert_eq!(world.len(), w.history.len());
    // Summed lines equal the sum of their members, month by month.
    let parts: Vec<_> = all.iter().map(|c| history::series(w, &[*c])).collect();
    for (m, p) in world.iter().enumerate() {
        assert_eq!(p.real, parts.iter().map(|s| s[m].real).sum::<Money>());
        assert_eq!(p.people, parts.iter().map(|s| s[m].people).sum::<u64>());
        assert!(p.people > 0, "snapshots record population");
    }
    let dev = rankings::development(w);
    assert_eq!(dev.len(), w.countries.len());
    for d in &dev {
        let real = history::yearly_real_gdp(w, d.country);
        assert!(d.heavy_permille <= 1_000 || real <= 0);
        assert_eq!(
            d.industrialised,
            d.heavy_permille >= rankings::INDUSTRIAL_PERMILLE
        );
        if d.status() == "Developed" {
            assert_eq!(d.income, rankings::Income::High);
        }
    }
    // Income groups are ordered by GDP per person.
    for a in &dev {
        for b in &dev {
            if a.per_million > b.per_million {
                assert!(a.income >= b.income);
            }
        }
    }
}

#[test]
fn power_military_and_industry_read_owned_provinces_and_armies() {
    let w = earth_world();
    for s in statecraft_sim::rankings::standings(&w) {
        let owned = || w.provinces.iter().filter(|p| p.owner == s.country);
        assert_eq!(s.power_mw, owned().map(|p| p.energy).sum::<u32>());
        assert_eq!(
            s.factory_levels,
            owned()
                .map(|p| {
                    p.industries.iter().map(|l| u32::from(*l)).sum::<u32>()
                        + u32::from(p.machine_tool_workshops)
                })
                .sum::<u32>()
        );
        assert_eq!(
            s.military,
            statecraft_sim::geopolitics::strength(&w, s.country)
        );
    }
}
