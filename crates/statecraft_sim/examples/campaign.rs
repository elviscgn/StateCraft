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
    let skills = w.countries[z.0 as usize].society.skills;
    let priority = Industry::ALL
        .iter()
        .rev()
        .find(|i| skills >= i.skill_required() && **i != Industry::Mine)
        .copied();
    let p = w.countries[z.0 as usize].policy.clone();
    let provinces: Vec<_> = w
        .provinces
        .iter()
        .filter(|p| p.owner == z)
        .map(|p| p.id)
        .collect();
    let _ = sim.command(Command::SetPolicy {
        actor: z,
        tax: 200,
        spending_days: 90,
        tariff: p.tariff,
        foreign_investment: true,
        priority,
    });
    let order = [
        Build::Industry(Industry::ToolWorks),
        Build::Industry(Industry::SteelWorks),
        Build::Industry(Industry::FoodWorks),
        Build::Industry(Industry::Farm),
        Build::Industry(Industry::Mine),
        Build::Grid,
    ];
    'build: for build in order {
        for province in &provinces {
            let p = &sim.world.provinces[province.0 as usize];
            if build == Build::Grid && !p.status.contains(&Bottleneck::Power) {
                continue;
            }
            if sim
                .command(Command::Build {
                    actor: z,
                    province: *province,
                    build,
                })
                .is_ok()
            {
                break 'build;
            }
        }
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
    for year in 1..=years {
        for day in 0..365 {
            if active && day % 7 == 0 {
                play_zanzibar(&mut sim, z);
            }
            sim.step();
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
            "== year {year} ({:.0}s) · world GDP {}/yr · prices {:?} · wages min/median/max {}/{}/{}‰ · largest household balance {}% of money · {} lanes, {} companies ({} foreign), {} wars",
            t.elapsed().as_secs_f32(),
            world_gdp,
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
                "  {name:<9} GDP {:>8}/yr · made/yr {:?} · employed {:>3}% · wage {:>4}‰ · exp/imp {}/{} per day · cash tr {} firms {} hh {} · {} levels, {} private · skills {}%",
                history::yearly_gdp(w, c.id),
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
