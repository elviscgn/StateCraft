//! Headless campaign report.
//!
//! `cargo run -p statecraft_sim --example campaign -- <years> [active|passive] [COUNTRY] [SAVE_DIR]`
//!
//! Prints yearly figures for five reference countries. With `active`, a scripted
//! Zanzibar player funds education, builds what it can afford, follows the skills
//! ladder with its priority industry and expands full lanes; otherwise the player
//! is passive. `COUNTRY` is the nation led (default Zanzibar; the script plays
//! whichever is led); with `SAVE_DIR` the final world is written to
//! `SAVE_DIR/checkpoint.json` for the native app's `--save-dir`.
use statecraft_sim::*;
use std::time::Instant;

const WATCH: [&str; 5] = ["Zanzibar", "Congo", "Arabia", "Eastasia", "Rhenmark"];

fn play_zanzibar(sim: &mut Simulation, z: CountryId) {
    let w = &sim.world;
    let c = &w.countries[z.0 as usize];
    let provinces: Vec<_> = w
        .provinces
        .iter()
        .filter(|p| p.owner == z)
        .map(|p| p.id)
        .collect();
    // The best project by annual return at today's prices and wages: four
    // batches a day at the current margin, against the quoted cost. Only plants
    // whose inputs are in the province's warehouse and that have power.
    let mut best: Option<(i64, ProvinceId, Build)> = None;
    for province in &provinces {
        let p = &w.provinces[province.0 as usize];
        let stock = w.province_stock(*province);
        for build in Build::ALL {
            let Ok(cost) = w.build_quote(z, *province, build) else {
                continue;
            };
            if c.treasury - cost < 300 {
                continue;
            }
            let value = match build {
                Build::Grid if p.status.contains(&Bottleneck::Power) => 1_000,
                Build::Grid => 0,
                Build::Industry(i) => {
                    let r = i.recipe();
                    let margin = enterprise::batch_margin(w, i, z);
                    let inputs = r
                        .inputs
                        .iter()
                        .enumerate()
                        .all(|(g, q)| *q == 0 || stock[g] >= q * 4);
                    let power = p.energy_used + r.energy * 4 <= p.energy;
                    if margin <= 0 || !inputs || !power {
                        0
                    } else {
                        margin * 4 * 365 * 100 / cost
                    }
                }
            };
            if value > 0 && best.is_none_or(|b| value > b.0) {
                best = Some((value, *province, build));
            }
        }
    }
    // Co-fund private investors in the most profitable industry we can run.
    let priority = Industry::ALL
        .iter()
        .filter(|i| c.society.skills >= i.skill_required())
        .max_by_key(|i| enterprise::batch_margin(w, **i, z))
        .copied();
    let policy = c.policy.clone();
    let _ = sim.command(Command::SetPolicy {
        actor: z,
        tax: 200,
        spending_days: 90,
        tariff: policy.tariff,
        foreign_investment: true,
        priority,
    });
    if let Some((_, province, build)) = best {
        let _ = sim.command(Command::Build {
            actor: z,
            province,
            build,
        });
    }
    if let Some(route) = sim
        .world
        .routes
        .iter()
        .position(|r| (r.a == z || r.b == z) && r.last_volume >= r.capacity)
    {
        let _ = sim.command(Command::ExpandLane {
            actor: z,
            route: route as u16,
        });
    }
}

/// A year of one country's daily money flows, summed.
#[derive(Default, Clone, Copy)]
struct Flows {
    wages: i64,
    sales: i64,
    exports: i64,
    imports: i64,
    tax: i64,
    dividends: i64,
    equity: i64,
    public: i64,
    repatriated: i64,
    foreign_income: i64,
    private_investment: i64,
    storage: i64,
    wanted_tools: u64,
    bought_tools: u64,
    unmet_food: u64,
    imported: [u64; GOOD_COUNT],
    exported: [u64; GOOD_COUNT],
}
impl Flows {
    fn add(&mut self, r: &CountryReport) {
        self.wages += r.wages;
        self.sales += r.sales;
        self.exports += r.exports;
        self.imports += r.imports;
        self.tax += r.tax;
        self.dividends += r.dividends;
        self.equity += r.equity;
        self.public += r.public_transfers + r.public_services;
        self.repatriated += r.repatriated;
        self.foreign_income += r.foreign_income;
        self.private_investment += r.private_investment;
        self.storage += r.storage_costs;
        self.wanted_tools += u64::from(r.wanted[Good::Tools.index()]);
        self.bought_tools += u64::from(r.household_consumed[Good::Tools.index()]);
        self.unmet_food += u64::from(r.unmet_food);
        for g in 0..GOOD_COUNT {
            self.imported[g] += u64::from(r.imported[g]);
            self.exported[g] += u64::from(r.exported[g]);
        }
    }
}
fn national_money(c: &Country) -> i64 {
    c.treasury + c.industry_cash + c.household_cash
}

fn main() {
    let mut args = std::env::args().skip(1);
    let years: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(2);
    let active = args.next().as_deref() == Some("active");
    let lead = args.next().unwrap_or_else(|| "Zanzibar".into());
    let save = args.next();
    let mut w = earth_world();
    let z = w.countries.iter().find(|c| c.name == lead).unwrap().id;
    w.choose_nation(z).unwrap();
    let mut sim = Simulation::new(w);
    if active {
        sim.command(Command::SetPublicServices {
            actor: z,
            education: 450,
            healthcare: 250,
            governance: 200,
        })
        .unwrap();
    }
    let money = sim.world.total_money();
    let t = Instant::now();
    println!(
        "{lead} player: {}",
        if active {
            "active (scripted)"
        } else {
            "passive"
        }
    );
    let n = sim.world.countries.len();
    for year in 1..=years {
        let mut flows = vec![Flows::default(); n];
        let start: Vec<i64> = sim.world.countries.iter().map(national_money).collect();
        for day in 0..365 {
            if active && day % 7 == 0 {
                play_zanzibar(&mut sim, z);
            }
            sim.step();
            for (f, c) in flows.iter_mut().zip(&sim.world.countries) {
                f.add(&c.report);
            }
        }
        let w = &sim.world;
        assert_eq!(w.total_money(), money);
        persistence::validate(w).expect("valid world");
        let world_gdp: i64 = w
            .countries
            .iter()
            .map(|c| history::yearly_gdp(w, c.id))
            .sum();
        let mut wages: Vec<u32> = w.countries.iter().map(|c| c.wage).collect();
        wages.sort();
        let hoard = w
            .countries
            .iter()
            .map(|c| c.household_cash)
            .max()
            .unwrap_or(0);
        println!(
            "== year {year} ({:.0}s) · world GDP {}/yr real {} · prices {:?} · wages min/median/max {}/{}/{}‰ · largest household balance {}% of money · {} lanes, {} companies ({} foreign), {} wars",
            t.elapsed().as_secs_f32(),
            world_gdp,
            w.countries.iter().map(|c| history::yearly_real_gdp(w, c.id)).sum::<i64>(),
            w.market.prices,
            wages[0],
            wages[wages.len() / 2],
            wages[wages.len() - 1],
            hoard * 100 / money,
            w.routes.len(),
            w.companies.len(),
            w.companies.iter().filter(|c| c.foreign(w)).count(),
            w.wars.len()
        );
        for name in WATCH {
            let c = w.countries.iter().find(|c| c.name == name).unwrap();
            let r = &c.report;
            let workforce: u32 = w
                .provinces
                .iter()
                .filter(|p| p.owner == c.id)
                .map(|p| w.workers(p.id))
                .sum();
            let levels: u32 = w
                .provinces
                .iter()
                .filter(|p| p.owner == c.id)
                .map(|p| p.industries.iter().map(|l| u32::from(*l)).sum::<u32>())
                .sum();
            let made: Vec<u64> = (0..GOOD_COUNT)
                .map(|g| {
                    w.history
                        .iter()
                        .rev()
                        .take(12)
                        .map(|m| m.produced[c.id.0 as usize][g])
                        .sum()
                })
                .collect();
            println!(
                "  {name:<9} GDP {:>8}/yr real {:>8} · made/yr {:?} · employed {:>3}% · wage {:>4}‰ · exp/imp {}/{} per day · cash tr {} firms {} hh {} · {} levels, {} private · skills {}%",
                history::yearly_gdp(w, c.id),
                history::yearly_real_gdp(w, c.id),
                made,
                u64::from(r.workers) * 100 / u64::from(workforce.max(1)),
                c.wage,
                r.exports,
                r.imports,
                c.treasury,
                c.industry_cash,
                c.household_cash,
                levels,
                w.companies
                    .iter()
                    .filter(|co| w.provinces[co.province.0 as usize].owner == c.id)
                    .map(|co| u32::from(co.levels))
                    .sum::<u32>(),
                c.society.skills / 10_000
            );
        }
        // Money flows over the year, for the watched countries and the two
        // largest gainers of money.
        let mut gainers: Vec<usize> = (0..n).collect();
        gainers.sort_by_key(|i| start[*i] - national_money(&w.countries[*i]));
        let mut show: Vec<usize> = WATCH
            .iter()
            .map(|name| w.countries.iter().position(|c| c.name == *name).unwrap())
            .collect();
        for g in gainers.into_iter().take(2) {
            if !show.contains(&g) {
                show.push(g);
            }
        }
        println!(
            "  flows/yr  {:<9} {:>9} {:>9} {:>9} {:>9} {:>8} {:>9} {:>8} {:>9} {:>8} {:>8} {:>8} {:>7} | tools wanted/bought, food unmet",
            "", "dMoney", "wages", "sales", "exports", "imports", "dividend", "equity", "public", "repat", "fdi-in", "invest", "storage"
        );
        for i in show {
            let (c, f) = (&w.countries[i], &flows[i]);
            let d = national_money(c) - start[i];
            // The external balance not explained by trade and profits is net
            // foreign investment (and aid).
            let fdi = d - (f.exports - f.imports - f.repatriated + f.foreign_income);
            println!(
                "            {:<9} {:>9} {:>9} {:>9} {:>9} {:>8} {:>9} {:>8} {:>9} {:>8} {:>8} {:>8} {:>7} | {}/{} {} | t in {:?} out {:?}",
                c.name, d, f.wages, f.sales, f.exports, f.imports, f.dividends, f.equity, f.public,
                f.repatriated - f.foreign_income, fdi, f.private_investment, f.storage,
                f.wanted_tools, f.bought_tools, f.unmet_food, f.imported, f.exported
            );
        }
        // Why plants stand idle: bottleneck counts by industry in two countries.
        for name in ["Eastasia", "Zanzibar"] {
            let c = w.countries.iter().find(|c| c.name == name).unwrap();
            let mut causes: Vec<String> = Vec::new();
            for i in Industry::ALL {
                let mut counts: std::collections::BTreeMap<String, u32> = Default::default();
                for p in w.provinces.iter().filter(|p| p.owner == c.id) {
                    if p.industries[i.index()] > 0 {
                        *counts.entry(p.status[i.index()].to_string()).or_default() += 1;
                    }
                }
                if !counts.is_empty() {
                    causes.push(format!("{}: {:?}", i.recipe().name, counts));
                }
            }
            println!("  {name} plants: {}", causes.join(" · "));
        }
        let mut stocks = [0_u64; GOOD_COUNT];
        for c in &w.countries {
            for (t, s) in stocks.iter_mut().zip(w.country_stock(c.id)) {
                *t += s;
            }
        }
        println!("  world stocks {stocks:?} · world demand bids {:?} supply offers {:?}", w.market.demand, w.market.supply);
        for n in w.news.iter().rev().take(3) {
            println!("  news day {}: {}", n.day, n.text);
        }
    }
    if let Some(dir) = save {
        let path = std::path::Path::new(&dir).join("checkpoint.json");
        std::fs::create_dir_all(&dir).expect("save directory");
        persistence::save_atomic(&path, &sim.world).expect("checkpoint saved");
        println!("saved {}", path.display());
    }
}
