//! Monthly economic health probe.
//!
//! `cargo run -p statecraft_sim --example econ-probe -- <years> [months-between-rows]`
//!
//! For reference countries prints GDP per person in US dollars, the wage and
//! labour productivity, health and skills, where money sits (households, firms,
//! treasury, as days of national income), employment and service jobs, plus
//! world food and steel prices. Diagnostic only: it issues no commands.
use statecraft_sim::*;

const WATCH: [&str; 6] = [
    "Laurentia",
    "Rhenmark",
    "Eastasia",
    "Hindustan",
    "Mekong",
    "Congo",
];

fn main() {
    let mut args = std::env::args().skip(1);
    let years: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(2);
    let every: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(3);
    let mut sim = Simulation::new(earth_world());
    let money = sim.world.total_money();
    let usd = calibration::USD_PER_CROWN as i64;
    println!(
        "month country       $GDP/person wage‰ labour‰ health skills | days: house firms treas | empl% svc  unmetfood"
    );
    for month in 1..=years * 12 {
        let mut income = vec![0i64; sim.world.countries.len()];
        let mut trade = vec![0i64; sim.world.countries.len()];
        for _ in 0..30 {
            sim.step();
            for (i, c) in sim.world.countries.iter().enumerate() {
                let r = &c.report;
                trade[i] += r.exports - r.imports + r.foreign_income - r.repatriated;
                income[i] += r.wages
                    + r.service_wages
                    + r.dividends
                    + r.public_transfers
                    + r.public_services;
            }
        }
        assert_eq!(sim.world.total_money(), money);
        if month % every != 0 {
            continue;
        }
        let w = &sim.world;
        let m = w.history.last().unwrap();
        for name in WATCH {
            let Some(c) = w.countries.iter().find(|c| c.name == name) else {
                continue;
            };
            let ci = c.id.0 as usize;
            let people = w.people(c.id).max(1) as i64;
            let gdp = m.value_added.get(ci).copied().unwrap_or(0) * 12;
            let daily = (income[ci] / 30).max(1);
            let residents = w.population(c.id).max(1);
            let goods: u32 = w
                .provinces
                .iter()
                .filter(|p| p.owner == c.id)
                .map(|p| w.workers(p.id))
                .sum();
            let empl = (c.report.workers + c.report.service_workers) * 200 / residents;
            println!(
                "{month:>5} {name:<12} {:>9} {:>6} {:>7} {:>6} {:>6} | {:>5} {:>5} {:>5} | {:>4} {:>5}/{:<5} {} | money {}k trade {}k",
                gdp * usd / people,
                c.wage,
                c.labour(),
                c.society.health,
                c.society.skills,
                c.household_cash / daily,
                c.industry_cash / daily,
                c.treasury / daily,
                empl,
                c.report.service_workers,
                goods,
                c.report.unmet_food,
                (c.household_cash + c.industry_cash + c.treasury) / 1000,
                trade[ci] / 1000,
            );
        }
        if std::env::var("PLANTS").is_ok() {
            let c = w.countries.iter().find(|c| c.name == "Laurentia").unwrap();
            let mut counts = std::collections::BTreeMap::<String, u32>::new();
            for p in w.provinces.iter().filter(|p| p.owner == c.id) {
                for i in Industry::ALL {
                    let l = u32::from(p.industries[i.index()]);
                    if l > 0 {
                        *counts
                            .entry(format!("{}={}", i.recipe().name, p.status[i.index()]))
                            .or_default() += l;
                    }
                }
            }
            println!("      Laurentia plants {counts:?}");
            let wanted: Vec<_> = Good::ALL
                .iter()
                .filter(|g| c.report.wanted[**g] > 0)
                .map(|g| {
                    format!(
                        "{}:{}/{}",
                        g.name(),
                        c.report.household_consumed[*g],
                        c.report.wanted[*g]
                    )
                })
                .collect();
            println!("      Laurentia bought/wanted {wanted:?}");
        }
        if std::env::var("FOOD").is_ok() {
            let residents: u32 = w.countries.iter().map(|c| w.population(c.id)).sum();
            let need = households::basic_needs(residents);
            for g in [
                Good::Wheat,
                Good::Flour,
                Good::Bread,
                Good::Vegetables,
                Good::Fruit,
                Good::Milk,
                Good::ProcessedMeat,
                Good::Livestock,
                Good::AnimalFeed,
                Good::Cheese,
                Good::CookedFish,
                Good::PackagedMeals,
            ] {
                let made: u64 = (0..w.countries.len())
                    .map(|c| m.produced[c][g.index()])
                    .sum::<u64>()
                    / 30;
                let ate: u64 = w
                    .countries
                    .iter()
                    .map(|c| u64::from(c.report.household_consumed[g]))
                    .sum();
                let stock: u64 = w.total_goods()[g.index()];
                println!(
                    "      food {:<16} made/day {:>7} eaten {:>7} need {:>7} stock {:>8} price {}",
                    g.name(),
                    made,
                    ate,
                    need[g],
                    stock,
                    w.market.prices[g]
                );
            }
        }
        if std::env::var("FOOD").is_ok() {
            let mut rows: Vec<_> = w
                .countries
                .iter()
                .map(|c| {
                    (
                        w.country_stock(c.id)[Good::Bread],
                        c.report.unmet_food,
                        c.report.household_consumed[Good::Bread],
                        c.household_cash / 1000,
                        c.name.clone(),
                        w.population(c.id),
                    )
                })
                .collect();
            rows.sort();
            rows.reverse();
            for r in rows.iter().take(8) {
                println!(
                    "      bread stock {} unmet {} ate {} cash {}k {} residents {}",
                    r.0, r.1, r.2, r.3, r.4, r.5
                );
            }
            let mut rows: Vec<_> = w
                .countries
                .iter()
                .map(|c| {
                    (
                        c.report.unmet_food,
                        w.country_stock(c.id)[Good::Bread],
                        c.household_cash / 1000,
                        c.name.clone(),
                        w.population(c.id),
                        c.report.imported[Good::Bread],
                    )
                })
                .collect();
            rows.sort();
            rows.reverse();
            for r in rows.iter().take(6) {
                println!(
                    "      hungry unmet {} stock {} cash {}k {} residents {} imported {}",
                    r.0, r.1, r.2, r.3, r.4, r.5
                );
            }
        }
        if std::env::var("FOOD").is_ok() {
            if let Some(f) = &w.local_freight {
                for name in ["Eastasia", "Hindustan", "Laurentia"] {
                    let c = w.countries.iter().find(|c| c.name == name).unwrap();
                    let mine = |p: ProvinceId| w.provinces[p.0 as usize].owner == c.id;
                    let links: Vec<_> = f
                        .links()
                        .iter()
                        .filter(|l| mine(l.a) && mine(l.b))
                        .collect();
                    let full = links.iter().filter(|l| l.used >= l.capacity).count();
                    let cap: u64 = links.iter().map(|l| u64::from(l.capacity)).sum();
                    let used: u64 = links.iter().map(|l| u64::from(l.used)).sum();
                    let mut empty = 0;
                    let mut stocked = 0;
                    let mut empty_res = 0;
                    for wh in f.warehouses().iter().filter(|wh| wh.owner == c.id) {
                        let res: u32 = w
                            .settlements
                            .iter()
                            .filter(|s| s.province == wh.province)
                            .map(|s| s.population)
                            .sum();
                        if wh.stock[Good::Bread] == 0 && res > 0 {
                            empty += 1;
                            empty_res += res;
                        }
                        if wh.stock[Good::Bread] > 20 {
                            stocked += 1;
                        }
                    }
                    println!(
                        "      freight {name}: links {} full {} used {used}/{cap} | provinces w/o bread {empty} ({empty_res} residents), stocked {stocked}",
                        links.len(),
                        full
                    );
                }
            }
        }
        let p = &w.market.prices;
        println!(
            "      prices bread {} wheat {} flour {} steel {} tools {} cars {}",
            p[Good::Bread],
            p[Good::Wheat],
            p[Good::Flour],
            p[Good::Steel],
            p[Good::Tools],
            p[Good::Cars]
        );
    }
}
