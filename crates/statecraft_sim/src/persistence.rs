//! Versioned, bounded checkpoints. Load into a temporary World before replacing live state.
use crate::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// A hundred-good campaign with decades of monthly history runs to tens of MB.
const MAX_BYTES: u64 = 96 * 1024 * 1024;
const VERSION: u16 = 1;
const FORMAT: &str = "statecraft-world";
const RULESET: &str = "foundation-2";
const EARTH_RULESET: &str = "earth-provincial-12";
const LOCAL_RULESET: &str = "foundation-local-freight-5";
const PREVIOUS_LOCAL_RULESETS: [&str; 4] = [
    "foundation-local-freight-1",
    "foundation-local-freight-2",
    "foundation-local-freight-3",
    "foundation-local-freight-4",
];
/// Rulesets from before the goods catalogue. Their per-industry lists are in the
/// prototype order (farm, mine, food works, steel, tools); the catalogue puts
/// food works (bread) before the mine (iron ore).
const FIVE_GOOD_RULESETS: [&str; 6] = [
    "foundation-1",
    "earth-provincial-1",
    "foundation-local-freight-1",
    "foundation-local-freight-2",
    "foundation-local-freight-3",
    "foundation-local-freight-4",
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    format: String,
    version: u16,
    ruleset: String,
    world: World,
}

pub fn validate(world: &World) -> Result<(), String> {
    crate::reporting::validate(world).map_err(|e| format!("Invalid checkpoint: {e}"))?;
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
    let mut previous = None;
    for &(a, b) in &world.land_borders {
        let pair = (a.0, b.0);
        if a.0 >= b.0
            || b.0 as usize >= world.countries.len()
            || previous.is_some_and(|p| p >= pair)
        {
            return fail("land border endpoints or order");
        }
        previous = Some(pair);
    }
    let valid_name =
        |name: &str| !name.is_empty() && name.len() <= 80 && !name.chars().any(char::is_control);
    let valid_point = |p: &[i32; 2]| p.iter().all(|v| (-100_000..=100_000).contains(v));
    let valid_money = |value| (0..=1_000_000_000_000_i64).contains(&value);
    for (index, c) in world.countries.iter().enumerate() {
        if c.report.power_fuel.iter().any(|q| {
            u64::from(*q)
                > world.provinces.len() as u64 * (10_000 / crate::power::FUEL_MW_DAYS as u64 + 1)
        }) {
            return fail("daily grid fuel report");
        }
        if c.id.0 as usize != index
            || !valid_name(&c.name)
            || !valid_name(&c.currency)
            || c.currency.len() > 16
            || c.flag.len() > 40
            || !c
                .flag
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            || ![c.treasury, c.household_cash].into_iter().all(valid_money)
            // Campaign firms may owe their domestic payroll credit.
            || !(if world.map == MapKind::Earth { -1_000_000_000_000 } else { 0 }
                ..=1_000_000_000_000)
                .contains(&c.industry_cash)
            || c.public_project.is_some_and(|(p,_)| usize::from(p.0) >= world.provinces.len())
            || c.purchase_plans.iter().any(|v| !(0..=100_000_000_000_000).contains(v))
            || c.stock.iter().any(|s| *s > STOCK_CAPACITY)
        {
            return fail("country ID, name, currency, accounts or stocks");
        }
        if c.progress.industry.engineering_days > crate::industrialisation::FRONTIER_DAYS
            || c.progress.industry.electronics_days > crate::industrialisation::ELECTRONICS_DAYS
        {
            return fail("industrial experience");
        }
        let soc = &c.society;
        if [soc.skills, soc.health, soc.institutions]
            .iter()
            .any(|v| *v > crate::society::PPM)
            || u32::from(soc.education) + u32::from(soc.healthcare) + u32::from(soc.governance)
                > 1_000
        {
            return fail("public service stocks or shares");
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
            || (!world.provincial_campaign() && !world.shipments.is_empty())
            || world.countries.iter().any(|c| c.stock != PerGood::splat(0))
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
            || p.generation.iter().map(|n| u64::from(*n)).sum::<u64>() > u64::from(p.energy)
            || p.fuel_credit
                .iter()
                .any(|n| u32::from(*n) >= crate::power::FUEL_MW_DAYS)
            || p.power_output > p.energy
            || p.grid_level > MAX_LEVEL
            || p.machine_tool_workshops > MAX_LEVEL
            || p.industrial_parks > MAX_LEVEL
            || p.road_access > 1
            || p.ports > MAX_LEVEL
            || (p.ports > 0 && !p.coastal)
            || p.schools > MAX_LEVEL
            || p.military_bases > MAX_LEVEL
            || p.universities > MAX_LEVEL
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
        if p.workshop_last_batches > u32::from(p.machine_tool_workshops)
            || p.workshop_last_batches > p.last_batches[Good::MachineTools]
        {
            return fail("workshop production report");
        }
        if Industry::ALL.into_iter().any(|i| {
            p.industry_batches(i) > crate::society::batches_for(p.industries[i.index()], 1_300)
        }) {
            return fail("production report");
        }
        if let Some(job) = &p.construction {
            let level = match job.build {
                Build::Grid | Build::PowerPlant(_) => p.grid_level,
                Build::School => p.schools,
                Build::MilitaryBase => p.military_bases,
                Build::University => p.universities,
                Build::Port => p.ports,
                Build::IndustrialPark => p.industrial_parks,
                Build::RoadAccess => p.road_access,
                Build::Industry(i) => p.industries[i.index()],
                Build::MachineToolWorkshop => p.machine_tool_workshops,
            };
            if !(1..=job.build.days_on(world.map)).contains(&job.days_left)
                || level >= MAX_LEVEL
                || (job.build == Build::RoadAccess && p.road_access > 0)
                || (job.build == Build::Port && !p.coastal)
                || (matches!(job.build, Build::Grid | Build::PowerPlant(_)) && p.energy > 9_976)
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
    // Where the atlas records iron, the province's count is its iron and
    // alloy-metal deposits together (see `ResourceType::mined_as`).
    for p in &world.provinces {
        let (mut tonnes, mut recorded) = (0_u64, false);
        for d in world.deposits.iter().filter(|d| d.province == p.id) {
            recorded |= d.resource_type == crate::natural::ResourceType::IronOre;
            if d.resource_type.mined_as() == crate::natural::ResourceType::IronOre {
                tonnes += d.quantity;
            }
        }
        if recorded && crate::natural::iron_count(tonnes) != p.iron_deposit {
            return fail("geological iron reserve reconciliation");
        }
    }
    if !(1..=100_000).contains(&world.people_per_resident) {
        return fail("people per resident");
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
    // Daily national population and workforce are accumulated in u32. Bounding the
    // whole world below u32::MAX keeps every nation's sum exact under any ownership.
    if population > 4_000_000_000 {
        return fail("total population");
    }
    world.plant_freight.validate(world)?;
    if !world.plant_freight.depots.is_empty()
        && (!world.provincial_campaign() || world.map != MapKind::Earth)
    {
        return fail("Plant freight requires Earth warehouses");
    }
    for (index, r) in world.routes.iter().enumerate() {
        if r.a == r.b
            || r.a.0 as usize >= world.countries.len()
            || r.b.0 as usize >= world.countries.len()
            || !(1..=2_000).contains(&r.capacity)
            || r.last_volume > r.carries()
            || !(1..=30).contains(&r.travel_days)
            || world.routes[..index]
                .iter()
                .any(|q| (q.a == r.a && q.b == r.b) || (q.a == r.b && q.b == r.a))
        {
            return fail("route endpoints, duplicate route or capacity");
        }
    }
    let mut local_incoming = vec![PerGood::splat(0_u64); world.provinces.len()];
    let mut incoming = vec![PerGood::splat(0_u64); world.countries.len()];
    let mut departed = vec![0_u32; world.routes.len()];
    for s in &world.shipments {
        let Some(route) = world.routes.get(s.route as usize) else {
            return fail("shipment route reference");
        };
        if !((s.from == route.a && s.to == route.b) || (s.from == route.b && s.to == route.a))
            || s.amount == 0
            || s.good.lane_load(s.amount) > route.carries()
            || s.departed > world.day
            || s.arrives <= world.day
            || s.arrives != s.departed + u64::from(route.travel_days)
        {
            return fail("shipment endpoints, quantity or dates");
        }
        if world.provincial_campaign() {
            let from = s.from_province.ok_or("Trade source province missing")?;
            let to = s.to_province.ok_or("Trade destination province missing")?;
            if world
                .provinces
                .get(from.0 as usize)
                .is_none_or(|p| p.owner != s.from)
                || world
                    .provinces
                    .get(to.0 as usize)
                    .is_none_or(|p| p.owner != s.to)
            {
                return fail("trade province ownership");
            }
            local_incoming[to.0 as usize][s.good.index()] += u64::from(s.amount);
        } else if s.from_province.is_some() || s.to_province.is_some() {
            return fail("provincial cargo in national ruleset");
        }
        incoming[s.to.0 as usize][s.good.index()] += u64::from(s.amount);
        if s.departed == world.day {
            departed[s.route as usize] += s.good.lane_load(s.amount);
        }
    }
    if world.provincial_campaign() {
        let freight = world.local_freight.as_ref().expect("campaign");
        for c in &world.plant_freight.cargo {
            if c.to.industry.is_none() {
                local_incoming[c.to.province.0 as usize][c.good] += u64::from(c.amount);
            }
        }
        for c in freight.cargo() {
            local_incoming[c.to.0 as usize][c.good.index()] += u64::from(c.quantity);
        }
        for warehouse in freight.warehouses() {
            for (g, (stock, reserve)) in warehouse.stock.iter().zip(warehouse.reserve).enumerate() {
                if u64::from(*stock)
                    + u64::from(reserve)
                    + local_incoming[warehouse.province.0 as usize][g]
                    > u64::from(warehouse.room())
                {
                    return fail("combined domestic/international reservation");
                }
            }
        }
    }
    for (ci, stock) in incoming
        .iter()
        .enumerate()
        .filter(|_| !world.provincial_campaign())
    {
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
        if !(1..=g.base_price() * crate::pricing::SAVED_CEILING).contains(&world.market.prices[gi])
            || world.market.quote_remainder[gi].unsigned_abs() >= crate::pricing::SCALE as u64
            || world.market.quote_pressure[gi].unsigned_abs() > crate::pricing::SCALE as u64
            || [
                world.market.supply[gi],
                world.market.demand[gi],
                world.market.traded[gi],
            ]
            .iter()
            // Sanity bound on daily world orders; developed Earth bids about 1,000 t
            // per province, so this leaves headroom for several thousand provinces.
            .any(|q| *q > 10_000_000)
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
    validate_statecraft(world).map_err(|e| format!("Invalid checkpoint: {e}"))
}

/// Policy, companies, relations, armies, wars, news and history.
fn validate_statecraft(w: &World) -> Result<(), String> {
    let n = w.countries.len();
    let country = |c: CountryId| (c.0 as usize) < n;
    for c in &w.countries {
        c.policy.validate(n)?;
        if !(crate::economy::WAGE_RANGE.0..=crate::economy::WAGE_RANGE.1).contains(&c.wage)
            || c.army.divisions > 10_000_000
            || c.army.target > 10_000_000
            || c.army.readiness > 1_000_000
        {
            return Err("army bounds".into());
        }
    }
    if !(w.relations.is_empty() || w.relations.len() == n * n)
        || w.relations.iter().any(|r| !(-100..=100).contains(r))
    {
        return Err("relations".into());
    }
    crate::debt::validate(w)?;
    crate::credit::validate(w)?;
    if w.companies.len() > 65_536 {
        return Err("too many companies".into());
    }
    for co in &w.companies {
        let Some(p) = w.provinces.get(co.province.0 as usize) else {
            return Err("company province".into());
        };
        if !country(co.home)
            || crate::enterprise::private_levels(w, co.province, co.industry)
                > p.industries[co.industry.index()]
            || co.invested < 0
        {
            return Err("company ownership".into());
        }
    }
    if w.wars.len() > 1_024
        || w.wars.iter().any(|war| {
            !country(war.attacker)
                || !country(war.defender)
                || war.attacker == war.defender
                || war.taken.len() > 4_096
                || war.battles.len() > 4_096
                || war.battles.iter().any(|b| {
                    b.strikes.len() > 4_096
                        || b.clicks.len() > 4_096
                        || !country(b.attacker)
                        || !country(b.defender)
                        || b.province.0 as usize >= w.provinces.len()
                        || b.attacker_ground > crate::geopolitics::GROUND_GOAL
                        || b.defender_ground > crate::geopolitics::GROUND_GOAL
                })
        })
    {
        return Err("wars".into());
    }
    if w.state_exports.len() > w.provinces.len() * GOOD_COUNT
        || w.state_exports
            .iter()
            .any(|(c, p, _)| c.0 as usize >= w.countries.len() || p.0 as usize >= w.provinces.len())
    {
        return Err("state exports".into());
    }
    if w.import_orders.len() > w.countries.len() * crate::lanes::IMPORT_ORDERS
        || w.import_orders.iter().any(|o| {
            o.actor.0 as usize >= w.countries.len()
                || o.province.0 as usize >= w.provinces.len()
                || o.remaining == 0
        })
    {
        return Err("import orders".into());
    }
    if w.cut_off.iter().any(|p| p.0 as usize >= w.provinces.len()) {
        return Err("cut-off provinces".into());
    }
    if w.invasion_warning
        .is_some_and(|x| x.attacker.0 as usize >= w.countries.len())
    {
        return Err("invasion warning".into());
    }
    if w.news.len() > 64 || w.news.iter().any(|e| e.text.len() > 300) {
        return Err("news".into());
    }
    if w.history.len() > crate::history::MAX_SNAPSHOTS
        || w.history
            .iter()
            .any(|h| h.produced.len() != n || h.exported.len() != n || h.output.len() != n)
    {
        return Err("history".into());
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
        ruleset: if world.provincial_campaign() {
            EARTH_RULESET
        } else if world.local_freight.is_some() {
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
    let mut save: Checkpoint =
        serde_json::from_str(raw).map_err(|e| format!("Cannot read checkpoint: {e}"))?;
    let expected_ruleset = if save.world.provincial_campaign() {
        EARTH_RULESET
    } else if save.world.local_freight.is_some() {
        LOCAL_RULESET
    } else {
        RULESET
    };
    let prior_local = save.world.local_freight.is_some()
        && !save.world.provincial_campaign()
        && PREVIOUS_LOCAL_RULESETS.contains(&save.ruleset.as_str());
    let five_goods = FIVE_GOOD_RULESETS.contains(&save.ruleset.as_str());
    let prior = match save.ruleset.as_str() {
        "foundation-1" => expected_ruleset == RULESET,
        "earth-provincial-1"
        | "earth-provincial-2"
        | "earth-provincial-3"
        | "earth-provincial-4"
        | "earth-provincial-5"
        | "earth-provincial-6"
        | "earth-provincial-7"
        | "earth-provincial-8"
        | "earth-provincial-9"
        | "earth-provincial-10"
        | "earth-provincial-11" => expected_ruleset == EARTH_RULESET,
        _ => false,
    };
    if save.format != FORMAT
        || save.version != VERSION
        || (save.ruleset != expected_ruleset && !prior_local && !prior)
    {
        return Err("Unsupported checkpoint format or version".into());
    }
    if five_goods {
        for p in &mut save.world.provinces {
            p.industries.swap(1, 2);
            p.status.swap(1, 2);
            p.last_batches.swap(1, 2);
            p.neglected.swap(1, 2);
        }
    }
    if matches!(
        save.ruleset.as_str(),
        "foundation-local-freight-1" | "foundation-local-freight-2"
    ) && save
        .world
        .provinces
        .iter()
        .any(|p| p.construction.is_some())
    {
        return Err("Older local rulesets do not allow construction".into());
    }
    // A lane's daily volume is derived from the cargo that left on it today.
    // Recount it by shipping weight: saves from before military goods shipped
    // at their own weight counted whole units. Nothing simulated changes.
    let mut departed = vec![0_u32; save.world.routes.len()];
    for s in &save.world.shipments {
        if s.departed == save.world.day
            && let Some(v) = departed.get_mut(s.route as usize)
        {
            *v += s.good.lane_load(s.amount);
        }
    }
    for (r, v) in save.world.routes.iter_mut().zip(departed) {
        r.last_volume = v;
    }
    crate::natural::adopt_borrowed_ores(&mut save.world);
    // Sieges are derived from open battles; a stored one could outlive its
    // battle and block a province's trade until the war ended.
    for war in &mut save.world.wars {
        war.siege = None;
    }
    validate(&save.world)?;
    // Regional rasters and deposits name provinces by bundled catalogue ID. A
    // checkpoint from a different province catalogue would silently mismatch them.
    if save.world.map == MapKind::Earth {
        let catalog = &crate::geography::earth_catalog().provinces;
        if save.world.provinces.len() != catalog.len()
            || save
                .world
                .provinces
                .iter()
                .zip(catalog)
                .any(|(p, c)| p.geometry != c.geometry)
        {
            return Err("Checkpoint uses an older Earth province map".into());
        }
    }
    crate::campaign_logistics::migrate_earth(&mut save.world)?;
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
/// Writes `bytes` to `path` through a uniquely named temporary file and a
/// rename, so readers and concurrent writers never see a partial file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    atomic_write(path, bytes)
}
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

/// Presentation sidecars can retain their old checksum only when the actual old
/// checkpoint migrates to exactly the current authoritative world.
pub fn compatible_layout_checksum(path: &Path, world: &World, checksum: u64) -> bool {
    if !world.provincial_campaign() {
        return false;
    }
    [path.to_path_buf(), previous_path(path)]
        .iter()
        .any(|file| {
            let Ok(file) = fs::File::open(file) else {
                return false;
            };
            if !file.metadata().is_ok_and(|m| m.len() <= MAX_BYTES) {
                return false;
            }
            let mut raw = String::new();
            if file.take(MAX_BYTES + 1).read_to_string(&mut raw).is_err() {
                return false;
            }
            let Ok(old) = serde_json::from_str::<Checkpoint>(&raw) else {
                return false;
            };
            old.ruleset == EARTH_RULESET
                && old.world.map == MapKind::Earth
                && old.world.checksum() == checksum
                && decode(&raw).is_ok_and(|migrated| migrated == *world)
        })
}
