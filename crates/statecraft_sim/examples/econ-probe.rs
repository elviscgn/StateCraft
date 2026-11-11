//! Monthly economic health probe.
//!
//! `cargo run -p statecraft_sim --example econ-probe -- <years> [months-between-rows]`
//!
//! For reference countries prints GDP per person in US dollars, the wage and
//! labour productivity, health and skills, where money sits (households, firms,
//! treasury, as days of national income), employment and service jobs, plus
//! world food and steel prices. Diagnostic only: it issues no commands.
#![allow(clippy::collapsible_if)] // diagnostic sections are toggled independently
use statecraft_sim::*;

const WATCH: [&str; 7] = [
    "Zanzibar",
    "Laurentia",
    "Rhenmark",
    "Eastasia",
    "Hindustan",
    "Mekong",
    "Congo",
];

fn main() {
    let mut args = std::env::args().skip(1);
    // A day suffix supports short diagnostic runs before committing to years.
    let duration = args.next().unwrap_or_else(|| "2".into());
    let days: u32 = if let Some(days) = duration.strip_suffix('d') {
        days.parse().expect("day count")
    } else {
        duration.parse::<u32>().expect("year count") * 360
    };
    let every: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(3);
    let mut sim = Simulation::new(earth_world());
    let money = sim.world.total_money();
    let initial_goods = sim.world.total_goods();
    let usd = calibration::USD_PER_CROWN as i64;
    println!(
        "month country       $GDP/person wage‰ labour‰ health skills | days: house firms treas | empl% svc  unmetfood"
    );
    for month in 1..=days.div_ceil(30) {
        let mut income = vec![0i64; sim.world.countries.len()];
        let mut trade = vec![0i64; sim.world.countries.len()];
        for _ in 0..(days - (month - 1) * 30).min(30) {
            let watch = std::env::var("DROP").ok();
            let before = watch.as_ref().map(|n| {
                let c = sim.world.countries.iter().find(|c| &c.name == n).unwrap();
                (c.id, c.treasury + c.industry_cash + c.household_cash)
            });
            sim.step();
            if let Some((id, was)) = before {
                let c = &sim.world.countries[id.0 as usize];
                let now = c.treasury + c.industry_cash + c.household_cash;
                if now < was - was / 50 {
                    println!(
                        "DROP day {} {} -> {} | {:?}",
                        sim.world.day, was, now, c.report
                    );
                }
            }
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
        persistence::validate(&sim.world).expect("valid monthly checkpoint");
        let goods = sim.world.total_goods();
        for g in Good::ALL {
            assert_eq!(
                initial_goods[g] + sim.world.ledger.produced[g],
                goods[g]
                    + sim.world.ledger.recipe_inputs[g]
                    + sim.world.ledger.consumed[g]
                    + sim.world.ledger.construction[g]
                    + sim.world.ledger.spoiled[g],
                "goods conservation: {g:?}"
            );
        }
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
            if std::env::var_os("POWER").is_some() {
                let (available, installed) = w
                    .provinces
                    .iter()
                    .filter(|p| p.owner == c.id)
                    .fold((0_u32, 0_u32), |(a, b), p| {
                        (a + p.power_output, b + p.energy)
                    });
                let stock = w.country_stock(c.id);
                println!(
                    "      {name} power {available}/{installed} MW · coal {} · gas {}",
                    calibration::item_count(stock[Good::Coal]),
                    calibration::item_count(stock[Good::NaturalGas])
                );
            }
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
        if std::env::var("VEG").is_ok() {
            for g in [Good::Vegetables, Good::Milk, Good::Bread] {
                let mut rows: Vec<_> = w
                    .countries
                    .iter()
                    .map(|c| {
                        let ci = c.id.0 as usize;
                        (
                            w.country_stock(c.id)[g],
                            c.report.household_consumed[g],
                            c.report.wanted[g],
                            m.produced[ci][g.index()] / 30,
                            c.report.exported[g],
                            c.trade_open,
                            c.name.clone(),
                        )
                    })
                    .collect();
                rows.sort();
                rows.reverse();
                println!(
                    "      {} spoiled total {} market supply {} demand {}",
                    g.name(),
                    w.ledger.spoiled[g.index()],
                    w.market.supply[g.index()],
                    w.market.demand[g.index()]
                );
                for r in rows.iter().take(5) {
                    println!(
                        "        stock {} ate {} wanted {} made/d {} exp {} open {} {}",
                        r.0, r.1, r.2, r.3, r.4, r.5, r.6
                    );
                }
            }
        }
        if std::env::var("PROV").is_ok() {
            let f = w.local_freight.as_ref().unwrap();
            let c = w
                .countries
                .iter()
                .find(|c| c.name == std::env::var("PROV").unwrap())
                .unwrap();
            for wh in f.warehouses().iter().filter(|wh| wh.owner == c.id) {
                let res: u32 = w
                    .settlements
                    .iter()
                    .filter(|s| s.province == wh.province)
                    .map(|s| s.population)
                    .sum();
                let links = f
                    .links()
                    .iter()
                    .filter(|l| l.a == wh.province || l.b == wh.province)
                    .count();
                let p = &w.provinces[wh.province.0 as usize];
                let farms: Vec<_> = Industry::ALL
                    .iter()
                    .filter(|i| {
                        p.industries[i.index()] > 0 && households::is_food(i.recipe().output)
                    })
                    .map(|i| {
                        format!(
                            "{}{}:{}",
                            i.recipe().output.name(),
                            p.industries[i.index()],
                            p.status[i.index()]
                        )
                    })
                    .collect();
                println!(
                    "        prov {:>4} res {:>5} links {} bread {:>4} veg {:>4} milk {:>4} {:?}",
                    wh.province.0,
                    res,
                    links,
                    wh.stock[Good::Bread],
                    wh.stock[Good::Vegetables],
                    wh.stock[Good::Milk],
                    farms
                );
            }
        }
        if std::env::var("BUILD").is_ok() {
            let lv = |g: Good| -> u32 {
                w.provinces
                    .iter()
                    .map(|p| u32::from(p.industries[Industry(g).index()]))
                    .sum()
            };
            let inv: i64 = w
                .countries
                .iter()
                .map(|c| c.report.private_investment)
                .sum();
            let cash: i64 = w.countries.iter().map(|c| c.industry_cash).sum();
            println!(
                "      levels flour {} bread {} wheat {} veg {} milk {} | invest today {} firm cash {}k",
                lv(Good::Flour),
                lv(Good::Bread),
                lv(Good::Wheat),
                lv(Good::Vegetables),
                lv(Good::Milk),
                inv,
                cash / 1000
            );
        }
        for name in WATCH {
            let c = w.countries.iter().find(|c| c.name == name).unwrap();
            let want = Simulation::equipment_order(w, c.id);
            println!(
                "      army {name}: divisions {} equipment {:?} wanted {:?}",
                c.army.divisions,
                Good::ALL
                    .iter()
                    .filter(|g| c.army.equipment[**g] > 0)
                    .map(|g| (g.name(), c.army.equipment[*g]))
                    .collect::<Vec<_>>(),
                Good::ALL
                    .iter()
                    .filter(|g| want[**g] > 0)
                    .map(|g| (g.name(), want[*g]))
                    .collect::<Vec<_>>()
            );
        }
        if std::env::var("TARGETS").is_ok() {
            let f = w.local_freight.as_ref().unwrap();
            let g = Good::Bread;
            let mut base_t = 0u64;
            let mut extra_t = 0u64;
            let mut stock = 0u64;
            let mut over = 0u64;
            let mut under = 0u64;
            for wh in f.warehouses() {
                let res: u32 = w
                    .settlements
                    .iter()
                    .filter(|s| s.province == wh.province)
                    .map(|s| s.population)
                    .sum();
                let t = w.province_target_for(wh.province, res)[g];
                base_t += u64::from(t);
                stock += u64::from(wh.stock[g]);
                if wh.stock[g] > t {
                    over += u64::from(wh.stock[g] - t)
                } else {
                    under += u64::from(t - wh.stock[g])
                }
            }
            for c in &w.countries {
                let basic = households::basic_needs(w.population(c.id));
                extra_t += u64::from(c.demand[g].saturating_sub(basic[g])) * 4;
            }
            let cargo: u64 = w
                .shipments
                .iter()
                .filter(|s| s.good == g)
                .map(|s| u64::from(s.amount))
                .sum();
            println!(
                "      bread targets base {base_t} extra {extra_t} stock {stock} (above base-target {over}, below {under}) in-transit {cargo} · market supply {} demand {}",
                w.market.supply[g.index()],
                w.market.demand[g.index()]
            );
        }
        println!(
            "      cpi {} · base bread {} veg {} clothing {} tools {}",
            economy::consumer_prices(&w.market.prices),
            Good::Bread.base_price(),
            Good::Vegetables.base_price(),
            Good::Clothing.base_price(),
            Good::Tools.base_price()
        );
        let dev = rankings::development(w);
        for n in WATCH {
            let c = w.countries.iter().find(|c| c.name == n).unwrap();
            print!(
                "{n}={} ",
                dev.get(c.id.0 as usize).map_or("-", |d| d.income.name())
            );
        }
        println!();
        let p = &w.market.prices;
        println!(
            "      prices bread {} wheat {} flour {} steel {} tools {} cars {} · wars {}",
            p[Good::Bread],
            p[Good::Wheat],
            p[Good::Flour],
            p[Good::Steel],
            p[Good::Tools],
            p[Good::Cars],
            w.wars.len()
        );
    }
}
