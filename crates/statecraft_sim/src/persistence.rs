//! Versioned, bounded checkpoints. Load into a temporary World before replacing live state.
use crate::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const VERSION: u16 = 1;
const FORMAT: &str = "statecraft-world";
const RULESET: &str = "foundation-1";
const LOCAL_RULESET: &str = "foundation-local-freight-3";
const PREVIOUS_LOCAL_RULESETS: [&str; 2] =
    ["foundation-local-freight-1", "foundation-local-freight-2"];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    format: String,
    version: u16,
    ruleset: String,
    world: World,
}

pub fn validate(world: &World) -> Result<(), String> {
    let fail = |reason: &str| Err(format!("Invalid checkpoint: {reason}"));
    if world.day > 10_000_000
        || world.countries.is_empty()
        || world.countries.len() > 128
        || world.provinces.is_empty()
        || world.provinces.len() > 4_096
        || world.settlements.len() > 8_192
        || world.routes.len() > 8_192
        || world.shipments.len() > 32_768
    {
        return fail("world size or day outside supported bounds");
    }
    let valid_name =
        |name: &str| !name.is_empty() && name.len() <= 80 && !name.chars().any(char::is_control);
    let valid_point = |p: &[i32; 2]| p.iter().all(|v| (-100_000..=100_000).contains(v));
    let valid_money = |value| (0..=1_000_000_000_000_i64).contains(&value);
    for (index, c) in world.countries.iter().enumerate() {
        if c.id.0 as usize != index
            || !valid_name(&c.name)
            || !valid_name(&c.currency)
            || c.currency.len() > 16
            || c.flag.len() > 40
            || !c
                .flag
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            || ![c.treasury, c.industry_cash, c.household_cash]
                .into_iter()
                .all(valid_money)
            || c.stock.iter().any(|s| *s > STOCK_CAPACITY)
        {
            return fail("country ID, name, currency, accounts or stocks");
        }
        let r = &c.report;
        if ![
            r.wages,
            r.tax,
            r.exports,
            r.imports,
            r.sales,
            r.dividends,
            r.public_transfers,
            r.equity,
        ]
        .into_iter()
        .all(valid_money)
            || r.workers > 1_000_000_000
            || r.unmet_food > 10_000_000
            || r.produced
                .iter()
                .chain(&r.household_consumed)
                .any(|v| *v > 10_000_000)
        {
            return fail("country report");
        }
    }
    if world.total_money() > 1_000_000_000_000 {
        return fail("total monetary stock");
    }
    if let Some(freight) = &world.local_freight {
        freight.validate()?;
        if u64::from(freight.day()) != world.day
            || !world.shipments.is_empty()
            || world.countries.iter().any(|c| c.stock != [0; GOOD_COUNT])
            || freight.warehouses().len() != world.provinces.len()
            || freight.warehouses().iter().any(|w| {
                w.capacity > STOCK_CAPACITY
                    || world
                        .provinces
                        .get(w.province.0 as usize)
                        .is_none_or(|p| p.owner != w.owner)
            })
        {
            return fail("local logistics authority or campaign restrictions");
        }
    }
    for (index, p) in world.provinces.iter().enumerate() {
        if p.id.0 as usize != index
            || p.owner.0 as usize >= world.countries.len()
            || !valid_name(&p.name)
            || !valid_point(&p.center)
            || !(3..=4096).contains(&p.polygon.len())
            || !p.polygon.iter().all(valid_point)
            || p.energy > 10_000
            || p.energy_used > p.energy
            || p.grid_level > MAX_LEVEL
            || p.industries.iter().any(|l| *l > MAX_LEVEL)
            || p.iron_deposit > 1_000_000_000
            || (!p.fertile && p.industries[Industry::Farm.index()] > 0)
        {
            return fail("province reference, geometry or capacity");
        }
        if p.geometry.len() > 256
            || p.geometry.iter().any(|g| {
                g.rings.is_empty()
                    || g.rings.len() > 128
                    || g.rings.iter().any(|r| {
                        !(3..=4096).contains(&r.len())
                            || r.iter().any(|v| {
                                v[0].unsigned_abs() > 180_000_000
                                    || v[1].unsigned_abs() > 90_000_000
                            })
                    })
            })
        {
            return fail("geographic polygon bounds");
        }
        if p.last_batches
            .iter()
            .zip(p.industries)
            .any(|(b, l)| *b > u32::from(l) * 4)
        {
            return fail("production report");
        }
        if let Some(job) = &p.construction {
            let level = match job.build {
                Build::Grid => p.grid_level,
                Build::Industry(i) => p.industries[i.index()],
            };
            if !(1..=5).contains(&job.days_left)
                || level >= MAX_LEVEL
                || (job.build == Build::Grid && p.energy > 9_976)
                || (job.build == Build::Industry(Industry::Farm) && !p.fertile)
            {
                return fail("construction job");
            }
        }
    }
    if world.deposits.len() > 4096 {
        return fail("deposit catalog size");
    }
    let mut deposit_ids = std::collections::BTreeSet::new();
    for d in &world.deposits {
        if d.id.is_empty()
            || d.id.len() > 100
            || !deposit_ids.insert(&d.id)
            || !valid_name(&d.name)
            || d.province.0 as usize >= world.provinces.len()
            || d.position[0].unsigned_abs() > 180_000_000
            || d.position[1].unsigned_abs() > 90_000_000
            || d.quantity > 1_000_000_000
            || d.quality > 1000
            || d.extraction_difficulty > 1000
            || d.source_id.len() > 80
            || d.source_url.len() > 300
        {
            return fail("deposit reference, position or estimates");
        }
    }
    for p in &world.provinces {
        let iron: Vec<_> = world
            .deposits
            .iter()
            .filter(|d| {
                d.province == p.id && d.resource_type == crate::natural::ResourceType::IronOre
            })
            .collect();
        if !iron.is_empty()
            && iron.iter().map(|d| d.quantity).sum::<u64>() != u64::from(p.iron_deposit)
        {
            return fail("geological iron reserve reconciliation");
        }
    }
    let mut population = 0_u64;
    for (index, s) in world.settlements.iter().enumerate() {
        if s.id.0 as usize != index
            || s.province.0 as usize >= world.provinces.len()
            || !valid_name(&s.name)
            || !valid_point(&s.position)
            || s.population > 10_000_000
        {
            return fail("settlement reference or population");
        }
        population += u64::from(s.population);
    }
    if population > 1_000_000_000 {
        return fail("total population");
    }
    for (index, r) in world.routes.iter().enumerate() {
        if r.a == r.b
            || r.a.0 as usize >= world.countries.len()
            || r.b.0 as usize >= world.countries.len()
            || !(1..=2_000).contains(&r.capacity)
            || r.last_volume > r.capacity
            || !(1..=30).contains(&r.travel_days)
            || world.routes[..index]
                .iter()
                .any(|q| (q.a == r.a && q.b == r.b) || (q.a == r.b && q.b == r.a))
        {
            return fail("route endpoints, duplicate route or capacity");
        }
    }
    let mut incoming = vec![[0_u64; GOOD_COUNT]; world.countries.len()];
    let mut departed = vec![0_u32; world.routes.len()];
    for s in &world.shipments {
        let Some(route) = world.routes.get(s.route as usize) else {
            return fail("shipment route reference");
        };
        if !((s.from == route.a && s.to == route.b) || (s.from == route.b && s.to == route.a))
            || s.amount == 0
            || s.amount > route.capacity
            || s.departed > world.day
            || s.arrives <= world.day
            || s.arrives != s.departed + u64::from(route.travel_days)
        {
            return fail("shipment endpoints, quantity or dates");
        }
        incoming[s.to.0 as usize][s.good.index()] += u64::from(s.amount);
        if s.departed == world.day {
            departed[s.route as usize] += s.amount;
        }
    }
    for (ci, stock) in incoming.iter().enumerate() {
        if stock
            .iter()
            .zip(world.countries[ci].stock)
            .any(|(a, b)| *a + u64::from(b) > u64::from(STOCK_CAPACITY))
        {
            return fail("incoming cargo overbooks storage");
        }
    }
    if departed
        .iter()
        .zip(&world.routes)
        .any(|(volume, r)| *volume != r.last_volume)
    {
        return fail("route departure accounting");
    }
    for g in Good::ALL {
        let gi = g.index();
        if !(1..=g.base_price() * 4).contains(&world.market.prices[gi])
            || [
                world.market.supply[gi],
                world.market.demand[gi],
                world.market.traded[gi],
            ]
            .iter()
            .any(|q| *q > 1_000_000)
        {
            return fail("market quotes or orders");
        }
        if [
            world.ledger.produced[gi],
            world.ledger.recipe_inputs[gi],
            world.ledger.consumed[gi],
            world.ledger.construction[gi],
            world.ledger.traded[gi],
        ]
        .iter()
        .any(|v| *v > 1_000_000_000_000_000)
        {
            return fail("ledger bounds");
        }
    }
    Ok(())
}

pub fn encode(world: &World) -> Result<String, String> {
    validate(world)?;
    // Borrow serialization avoids cloning an entire campaign just to save it.
    #[derive(Serialize)]
    struct Borrowed<'a> {
        format: &'static str,
        version: u16,
        ruleset: &'static str,
        world: &'a World,
    }
    serde_json::to_string(&Borrowed {
        format: FORMAT,
        version: VERSION,
        ruleset: if world.local_freight.is_some() {
            LOCAL_RULESET
        } else {
            RULESET
        },
        world,
    })
    .map_err(|e| e.to_string())
}

pub fn decode(raw: &str) -> Result<World, String> {
    if raw.len() as u64 > MAX_BYTES {
        return Err("Checkpoint exceeds 8 MiB".into());
    }
    let save: Checkpoint =
        serde_json::from_str(raw).map_err(|e| format!("Cannot read checkpoint: {e}"))?;
    let expected_ruleset = if save.world.local_freight.is_some() {
        LOCAL_RULESET
    } else {
        RULESET
    };
    let prior_local = save.world.local_freight.is_some()
        && PREVIOUS_LOCAL_RULESETS.contains(&save.ruleset.as_str());
    if save.format != FORMAT
        || save.version != VERSION
        || (save.ruleset != expected_ruleset && !prior_local)
    {
        return Err("Unsupported checkpoint format or version".into());
    }
    if prior_local
        && save
            .world
            .provinces
            .iter()
            .any(|p| p.construction.is_some())
    {
        return Err("Older local rulesets do not allow construction".into());
    }
    validate(&save.world)?;
    Ok(save.world)
}

pub fn load(path: &Path) -> Result<World, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > MAX_BYTES {
        return Err("Checkpoint exceeds 8 MiB".into());
    }
    let mut raw = String::new();
    file.take(MAX_BYTES + 1)
        .read_to_string(&mut raw)
        .map_err(|e| e.to_string())?;
    decode(&raw)
}

pub fn previous_path(path: &Path) -> PathBuf {
    path.with_extension("previous.json")
}

/// Flush a same-directory temporary file before atomically replacing its destination.
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let temporary = path.with_extension(format!("tmp-{}-{nonce}", std::process::id()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        fs::File::open(
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?
        .sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result.map_err(|e: std::io::Error| e.to_string())
}

pub fn save_atomic(path: &Path, world: &World) -> Result<(), String> {
    let raw = encode(world)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    if path.exists()
        && let Ok(previous) = load(path)
    {
        atomic_write(&previous_path(path), encode(&previous)?.as_bytes())?;
    }
    atomic_write(path, raw.as_bytes())
}
