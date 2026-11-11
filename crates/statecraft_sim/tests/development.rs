use statecraft_sim::development::{PEOPLE_PER_RESIDENT, profile, profiles};
use statecraft_sim::*;

fn country(w: &World, name: &str) -> CountryId {
    w.countries.iter().find(|c| c.name == name).unwrap().id
}
fn levels(w: &World, c: CountryId, i: Industry) -> u32 {
    w.provinces
        .iter()
        .filter(|p| p.owner == c)
        .map(|p| u32::from(p.industries[i.index()]))
        .sum()
}

#[test]
fn starting_population_follows_the_profiles_and_is_unequal() {
    let w = earth_world();
    persistence::validate(&w).unwrap();
    assert_eq!(w.people_per_resident, PEOPLE_PER_RESIDENT);
    assert_eq!(profiles().len(), w.countries.len());
    for c in &w.countries {
        let p = profile(&c.name).expect("profile for every country");
        let settlements = w
            .settlements
            .iter()
            .filter(|s| w.provinces[s.province.0 as usize].owner == c.id)
            .count() as u64;
        // Each settlement rounds to whole residents, and a listed town keeps at least one.
        let per = u64::from(PEOPLE_PER_RESIDENT);
        assert!(
            w.people(c.id).abs_diff(p.population) <= settlements * per,
            "{} has {} people for a {} target",
            c.name,
            w.people(c.id),
            p.population
        );
    }
    let big = w.population(country(&w, "Eastasia"));
    let small = w.population(country(&w, "Zanzibar"));
    assert!(big > 500 * small, "{big} vs {small}");
    // Real cities: the largest settlements are named metropolitan areas, not provinces.
    let largest = w
        .settlements
        .iter()
        .filter(|s| !s.rural)
        .max_by_key(|s| s.population)
        .unwrap();
    assert_eq!(largest.name, "Tokyo");
    assert!(w.settlements.iter().filter(|s| s.rural).count() >= w.provinces.len() / 2);
}

#[test]
fn starting_capital_reflects_development_and_never_exceeds_labour() {
    let w = earth_world();
    let mut residents = vec![0_u32; w.provinces.len()];
    for s in &w.settlements {
        residents[s.province.0 as usize] += s.population;
    }
    for p in &w.provinces {
        // Crews at the owner's starting productivity, as the plants were sized.
        let labour = w.countries[p.owner.0 as usize].labour();
        let crew = |i: Industry| society::workers_per_batch(i.recipe().workers, labour);
        let jobs: u32 = Industry::ALL
            .iter()
            .map(|i| u32::from(p.industries[i.index()]) * 4 * crew(*i))
            .sum();
        // Mines are installed on deposits first and may exceed a thinly settled province.
        let mine = u32::from(p.industries[Industry::Mine.index()]) * 4 * crew(Industry::Mine);
        assert!(
            jobs - mine <= residents[p.id.0 as usize] / 2,
            "{} over-employed",
            p.name
        );
        assert!(p.energy <= 32 + 24 * u32::from(MAX_LEVEL));
    }
    let at_least = |name, tier: Tier| {
        let c = country(&w, name);
        Industry::ALL
            .iter()
            .filter(|i| i.tier() >= tier)
            .map(|i| levels(&w, c, *i))
            .sum::<u32>()
    };
    let extraction = |name| {
        let c = country(&w, name);
        Industry::ALL
            .iter()
            .filter(|i| matches!(i.source(), Source::Deposit(_)))
            .map(|i| levels(&w, c, *i))
            .sum::<u32>()
    };
    // Rhenmark has sophisticated industry despite modest domestic ore: far more of
    // its starting jobs are in advanced works than in its (low-labour) iron mines.
    let jobs = |name, industry: Industry| {
        levels(&w, country(&w, name), industry) * industry.recipe().workers
    };
    let advanced_jobs: u32 = Industry::ALL
        .iter()
        .filter(|i| i.tier() >= Tier::Advanced)
        .map(|i| jobs("Rhenmark", *i))
        .sum();
    assert!(at_least("Rhenmark", Tier::Advanced) > 10);
    assert!(advanced_jobs > 4 * jobs("Rhenmark", Industry::Mine));
    // Congo has the geology but not the manufacturing.
    assert_eq!(at_least("Congo", Tier::Industrial), 0);
    assert!(extraction("Congo") > 10);
    // Eastasia leads the world in sophisticated manufacturing, and only the most
    // advanced economies start with Frontier plants.
    let advanced = |n| at_least(n, Tier::Advanced);
    assert!(
        advanced("Eastasia") > advanced("Laurentia")
            && advanced("Laurentia") > advanced("Hindustan")
    );
    assert!(at_least("Eastasia", Tier::Frontier) > at_least("Laurentia", Tier::Frontier));
    assert!(at_least("Cascadia", Tier::Frontier) > 0 && at_least("Hindustan", Tier::Frontier) == 0);
    // The player starts as a near-blank slate: a few basic food plants.
    let z = country(&w, "Zanzibar");
    assert_eq!(at_least("Zanzibar", Tier::Industrial), 0);
    let basic: u32 = Industry::ALL.iter().map(|i| levels(&w, z, *i)).sum();
    assert!((1..=5).contains(&basic), "{basic}");
    assert!(
        w.provinces
            .iter()
            .filter(|p| p.owner == z)
            .all(|p| p.grid_level == 0)
    );
    assert_eq!(w.countries[z.0 as usize].treasury, 8_000);
    // Starting cash covers the starting wage bill rather than being equal everywhere.
    let cash = |n| w.countries[country(&w, n).0 as usize].industry_cash;
    assert!(cash("Eastasia") > 10 * cash("Zanzibar"));
    assert_eq!(earth_world(), w, "starting world is deterministic");
}

/// Calibration diagnostic, not a displayed statistic: after the economy runs, goods
/// value added per country should rank roughly like the proposed GDP targets.
#[test]
fn simulated_output_ranks_like_the_gdp_targets() {
    let mut sim = Simulation::new(earth_world());
    let money = sim.world.total_money();
    let mut added = vec![0_i64; sim.world.countries.len()];
    // Warm-up lets prices and stocks settle away from the authored opening state.
    for day in 0..24 {
        sim.step();
        if day < 16 {
            continue;
        }
        let w = &sim.world;
        for c in &w.countries {
            for i in Industry::ALL {
                let r = i.recipe();
                let batches = i64::from(c.report.produced[r.output.index()] / r.output_amount);
                let out = i64::from(r.output_amount) * w.market.prices[r.output.index()];
                let inputs: i64 = r
                    .inputs
                    .iter()
                    .map(|&(g, n)| i64::from(n) * w.market.prices[g])
                    .sum();
                added[c.id.0 as usize] += batches * (out - inputs);
            }
        }
    }
    assert_eq!(sim.world.total_money(), money);
    let rank = |v: Vec<f64>| {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|a, b| v[*a].total_cmp(&v[*b]).then(a.cmp(b)));
        let mut r = vec![0.0; v.len()];
        for (k, i) in idx.into_iter().enumerate() {
            r[i] = k as f64;
        }
        r
    };
    let a = rank(added.iter().map(|v| *v as f64).collect());
    let b = rank(
        sim.world
            .countries
            .iter()
            .map(|c| profile(&c.name).unwrap().gdp_usd_bn)
            .collect(),
    );
    let n = a.len() as f64;
    let d2: f64 = a.iter().zip(&b).map(|(x, y)| (x - y) * (x - y)).sum();
    let rho = 1. - 6. * d2 / (n * (n * n - 1.));
    eprintln!("value added vs GDP target rank correlation {rho:.3}");
    assert!(rho > 0.8, "rank correlation {rho:.3}");
}

#[test]
fn specialist_producers_and_finished_buffers_exist_for_industrial_supply() {
    let w = earth_world();
    for g in [
        Good::Lubricants,
        Good::MiningExplosives,
        Good::IndustrialRobots,
        Good::Generators,
        Good::IndustrialSpareParts,
        Good::Locomotives,
        Good::FreightWagons,
        Good::AgriculturalMachinery,
        Good::Compressors,
    ] {
        assert!(
            w.provinces.iter().any(|p| p.industries[g] > 0),
            "no real {} producer",
            g.name()
        );
        assert!(
            w.total_goods()[g] > 0,
            "no finite opening {} stock",
            g.name()
        );
    }
}
