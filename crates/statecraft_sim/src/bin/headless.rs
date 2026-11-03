use statecraft_sim::{Command, Good, PLAYER, Simulation, persistence};
use std::{path::PathBuf, time::Instant};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help") {
        println!(
            "statecraft-headless [--days N] [--runs N] [--copies 1..32] [--closed] [--no-ai] [--load FILE] [--save FILE]\nTimes each daily tick; reports p50/p95/max microseconds and deterministic checksum."
        );
        return Ok(());
    }
    let mut days = 365_u32;
    let mut runs = 1_u32;
    let mut copies = 1_u16;
    let mut load = None;
    let mut save = None;
    let mut closed = false;
    let mut no_ai = false;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        match arg.as_str() {
            "--closed" => closed = true,
            "--no-ai" => no_ai = true,
            "--days" | "--runs" | "--load" | "--save" | "--copies" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| format!("Missing value for {arg}"))?;
                match arg.as_str() {
                    "--days" => days = value.parse().map_err(|_| "Invalid day count")?,
                    "--runs" => runs = value.parse().map_err(|_| "Invalid run count")?,
                    "--copies" => copies = value.parse().map_err(|_| "Invalid copy count")?,
                    "--load" => load = Some(PathBuf::from(value)),
                    _ => save = Some(PathBuf::from(value)),
                }
            }
            _ => return Err(format!("Unknown option: {arg}")),
        }
        index += 1;
    }
    if days == 0
        || days > 1_000_000
        || runs == 0
        || runs > 100
        || u64::from(days) * u64::from(runs) > 5_000_000
    {
        return Err(
            "Use 1–1,000,000 days, 1–100 runs, and at most 5,000,000 measured ticks".into(),
        );
    }
    if load.is_some() && copies != 1 {
        return Err("--copies cannot be combined with --load".into());
    }
    let mut initial = match load {
        Some(path) => persistence::load(&path)?,
        None => statecraft_sim::stress_world(copies)?,
    };
    if no_ai {
        for c in &mut initial.countries {
            c.ai = false;
        }
    }
    let mut samples = Vec::with_capacity(days as usize * runs as usize);
    let mut checksum = None;
    let mut result = None;
    let start = Instant::now();
    for _ in 0..runs {
        let mut sim = Simulation::new(initial.clone());
        if closed {
            sim.command(Command::SetTrade {
                actor: PLAYER,
                open: false,
            })?;
        }
        for _ in 0..days {
            let tick = Instant::now();
            sim.step();
            samples.push(tick.elapsed().as_nanos() as u64);
        }
        persistence::validate(&sim.world)?;
        let current = sim.world.checksum();
        if checksum.is_some_and(|previous| previous != current) {
            return Err("Determinism failure between repeated runs".into());
        }
        checksum = Some(current);
        result = Some(sim.world);
    }
    let wall = start.elapsed();
    samples.sort_unstable();
    let percentile = |percent: usize| samples[(samples.len() - 1) * percent / 100] as f64 / 1_000.0;
    println!(
        "{} days × {} runs | elapsed {:.3}s | tick µs: p50 {:.2}, p95 {:.2}, max {:.2}",
        days,
        runs,
        wall.as_secs_f64(),
        percentile(50),
        percentile(95),
        percentile(100)
    );
    let world = result.expect("at least one run");
    println!(
        "day {} | checksum {:016x} | shipments {} | total credits {}",
        world.day,
        world.checksum(),
        world.shipments.len(),
        world.total_money()
    );
    for c in &world.countries {
        println!(
            "{} | treasury {} | enterprise {} | households {} | stock {:?} | unmet food {} t/day",
            c.name, c.treasury, c.industry_cash, c.household_cash, c.stock, c.report.unmet_food
        );
    }
    for g in Good::ALL {
        println!(
            "{}: {} credits/t | traded {} t total",
            g.name(),
            world.market.prices[g.index()],
            world.ledger.traded[g.index()]
        );
    }
    if let Some(path) = save {
        persistence::save_atomic(&path, &world)?;
        println!("Saved {}", path.display());
    }
    Ok(())
}
