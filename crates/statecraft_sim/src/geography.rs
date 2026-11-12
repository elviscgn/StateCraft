//! Earth catalog and fixed-point geographic identity, independent of the renderer.
use crate::*;

/// Explicit planning/stress fixture, never a migration of a saved campaign. 600,000
/// residents per settlement (the most that keeps the world under the validated total)
/// and authored installed capital exercise dense visuals and peak demand under the
/// ordinary conservation/command rules.
pub const PEAK_RESIDENTS: u32 = 600_000;
pub fn peak_earth_world() -> World {
    let mut w = earth_world();
    for s in &mut w.settlements {
        s.population = PEAK_RESIDENTS;
    }
    for p in &mut w.provinces {
        p.industries = PerGood::from_industries([
            if p.fertile { PEAK_LEVEL } else { 0 },
            if p.iron_deposit > 0 { PEAK_LEVEL } else { 0 },
            PEAK_LEVEL,
            PEAK_LEVEL,
            PEAK_LEVEL,
        ]);
        p.grid_level = PEAK_LEVEL;
        p.energy = 32 + u32::from(PEAK_LEVEL) * 24;
        // This explicit stress fixture replaces installed capacity, not a save.
        p.generation = [0; 4];
        p.fuel_credit = [0; 2];
        p.power_output = p.energy;
    }
    w.local_freight = None;
    for c in &mut w.countries {
        c.treasury = 100_000_000;
        c.industry_cash = 100_000_000;
        c.household_cash = 100_000_000;
        c.stock = PerGood::splat(STOCK_CAPACITY);
    }
    for r in w.routes.clone() {
        crate::geopolitics::adjust(&mut w, r.a, r.b, 10);
    }
    crate::campaign_logistics::migrate_earth(&mut w).expect("authored peak Earth migration");
    w
}
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Longitude/latitude in millionths of a degree; rings omit the repeated last point.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeoPolygon {
    pub rings: Vec<Vec<[i32; 2]>>,
}
impl GeoPolygon {
    pub fn contains(&self, p: [i32; 2]) -> bool {
        self.rings.first().is_some_and(|r| ring_contains(r, p))
            && !self.rings.iter().skip(1).any(|r| ring_contains(r, p))
    }
}
fn ring_contains(r: &[[i32; 2]], p: [i32; 2]) -> bool {
    let mut inside = false;
    for (a, b) in r.iter().zip(r.iter().cycle().skip(1)).take(r.len()) {
        let cross = (i128::from(b[0]) - i128::from(a[0])) * (i128::from(p[1]) - i128::from(a[1]))
            - (i128::from(b[1]) - i128::from(a[1])) * (i128::from(p[0]) - i128::from(a[0]));
        if cross == 0
            && (a[0].min(b[0])..=a[0].max(b[0])).contains(&p[0])
            && (a[1].min(b[1])..=a[1].max(b[1])).contains(&p[1])
        {
            return true;
        }
        if (a[1] > p[1]) != (b[1] > p[1]) && ((cross > 0) == (b[1] > a[1])) {
            inside = !inside;
        }
    }
    inside
}
#[derive(Deserialize)]
pub struct EarthCountry {
    #[serde(default)]
    pub flag: String,
    #[serde(default = "crate::model::default_currency")]
    pub currency: String,
    pub name: String,
    pub region: String,
    pub color: [u8; 3],
    pub label: [f64; 2],
}
#[derive(Deserialize)]
pub struct EarthProvince {
    pub id: u16,
    pub name: String,
    pub owner: u16,
    pub center: [i32; 2],
    pub geometry: Vec<GeoPolygon>,
    pub fertile: bool,
    pub iron_deposit: u32,
}
#[derive(Deserialize)]
pub struct EarthCatalog {
    pub countries: Vec<EarthCountry>,
    pub provinces: Vec<EarthProvince>,
}
pub fn earth_catalog() -> &'static EarthCatalog {
    static CATALOG: OnceLock<EarthCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/world/earth.json"))
            .expect("validated bundled Earth catalog")
    })
}
pub fn earth_world() -> World {
    let catalog = earth_catalog();
    let mut w = small_world();
    w.map = MapKind::Earth;
    w.countries = catalog
        .countries
        .iter()
        .enumerate()
        .map(|(i, c)| Country {
            flag: c.flag.clone(),
            currency: c.currency.clone(),
            id: CountryId(i as u16),
            name: c.name.clone(),
            color: c.color,
            treasury: 8000,
            industry_cash: 20000,
            household_cash: 12000,
            stock: [60, 40, 48, 24, 16].into(),
            trade_open: true,
            ai: i != 0,
            report: CountryReport::default(),
            society: Society::default(),
            policy: Policy::default(),
            army: Army::default(),
            wage: 1_000,
            month: Default::default(),
            income: 0,
            demand: PerGood::splat(0),
            purchase_plans: PerGood::splat(0),
            public_project: None,
            progress: Default::default(),
            defaulted: None,
            unfed: 0,
        })
        .collect();
    w.provinces = catalog
        .provinces
        .iter()
        .map(|p| Province {
            machine_tool_workshops: 0,
            workshop_last_batches: 0,
            id: ProvinceId(p.id),
            name: p.name.clone(),
            owner: CountryId(p.owner),
            polygon: p.geometry[0].rings[0]
                .iter()
                .map(|v| {
                    [
                        (v[0] as f64 / 40000.).round() as i32,
                        (-v[1] as f64 / 40000.).round() as i32,
                    ]
                })
                .collect(),
            geometry: p.geometry.clone(),
            center: p.center,
            fertile: p.fertile,
            iron_deposit: p.iron_deposit,
            energy: 32,
            grid_level: 0,
            generation: [0; 4],
            fuel_credit: [0; 2],
            power_output: 0,
            schools: 0,
            military_bases: 0,
            universities: 0,
            ports: 0,
            industrial_parks: 0,
            road_access: 0,
            coastal: p.geometry.iter().flat_map(|g| &g.rings).flatten().any(|v| {
                [-0.08, 0.0, 0.08].iter().any(|dx| {
                    [-0.08, 0.0, 0.08].iter().any(|dy| {
                        let lon = f64::from(v[0]) / 1_000_000.0 + dx;
                        let lat = f64::from(v[1]) / 1_000_000.0 + dy;
                        let height = crate::terrain::metres(lon, lat);
                        // Regional dry-land relief clamps the ocean to zero.
                        height < 0.0
                            || (height == 0.0 && crate::terrain::global_metres(lon, lat) < 0.0)
                    })
                })
            }),
            industries: PerGood::from_industries([
                u16::from(p.fertile),
                u16::from(p.iron_deposit > 0),
                u16::from(p.fertile),
                u16::from(p.iron_deposit > 0),
                u16::from(p.id % 3 == 0),
            ]),
            construction: None,
            status: PerGood::splat(Bottleneck::Idle),
            last_batches: PerGood::splat(0),
            energy_used: 0,
            workers_used: 0,
            neglected: PerGood::splat(0),
        })
        .collect();
    let mut borders = std::collections::BTreeSet::new();
    for (i, neighbours) in province_adjacency(&w.provinces).iter().enumerate() {
        for neighbour in neighbours {
            let a = w.provinces[i].owner;
            let b = w.provinces[neighbour.0 as usize].owner;
            if a != b {
                borders.insert(if a.0 < b.0 { (a.0, b.0) } else { (b.0, a.0) });
            }
        }
    }
    w.land_borders = borders
        .into_iter()
        .map(|(a, b)| (CountryId(a), CountryId(b)))
        .collect();
    w.settlements = crate::development::settlements();
    for p in &mut w.provinces {
        p.road_access = u16::from(
            w.settlements
                .iter()
                .any(|s| s.province == p.id && s.population > 0),
        );
    }
    w.people_per_resident = crate::development::PEOPLE_PER_RESIDENT;
    w.deposits = crate::natural::resource_sites();
    w.borrowed_ores = true;
    for p in &mut w.provinces {
        // Iron deposits set the province's count; alloy metals worked as iron
        // ore (see `ResourceType::mined_as`) add to it, or to the catalogue's
        // count where the atlas records no iron deposit.
        let (mut real, mut alloy, mut recorded) = (0_u64, 0_u64, false);
        for d in w.deposits.iter().filter(|d| d.province == p.id) {
            if d.resource_type == crate::natural::ResourceType::IronOre {
                real += d.quantity;
                recorded = true;
            } else if d.resource_type.mined_as() == crate::natural::ResourceType::IronOre {
                alloy += d.quantity;
            }
        }
        if recorded {
            p.iron_deposit = crate::natural::iron_count(real + alloy);
        } else if alloy > 0 {
            p.iron_deposit = crate::natural::iron_count(u64::from(p.iron_deposit) + alloy);
        }
        if recorded || alloy > 0 {
            p.industries[Industry::Mine.index()] = 1;
        }
    }
    // Richer states tax more of their economies (about 15% of spending in the
    // poorest to 35% in the richest), which funds their public services.
    for c in &mut w.countries {
        let tier = crate::development::profile(&c.name).map_or(0, |p| p.tier());
        c.policy.tax = Society::tax_for_tier(tier);
    }
    crate::development::establish(&mut w);
    // Productivity starts from each country's development tier, then follows funding.
    for c in &mut w.countries {
        let tier = crate::development::profile(&c.name).map_or(0, |p| p.tier());
        c.society = Society::for_tier(tier);
        // Pay starts at four-fifths of what workers produce, about the real
        // labour share of output and where the labour market settles, so unit
        // labour costs start equal and wages do not fall a fifth in the first
        // months.
        c.wage = (c.society.labour_permille() * 4 / 5)
            .clamp(crate::economy::WAGE_RANGE.0, crate::economy::WAGE_RANGE.1);
    }
    crate::industrialisation::establish(&mut w);
    crate::power::establish(&mut w);
    // Standing forces follow the authored military posture; neighbours with a lane
    // start on mildly friendly terms. Both then change only through play.
    for i in 0..w.countries.len() {
        let posture = crate::development::profile(&w.countries[i].name).map_or(1, |p| p.military);
        let residents = w.population(CountryId(i as u16));
        w.countries[i].army.divisions = residents * u32::from(posture.min(3)) / 1_500;
        // Standing forces hold the equipment their country could have made.
        let ceiling = crate::development::profile(&w.countries[i].name)
            .map_or(Tier::Industrial, crate::development::ceiling);
        let divisions = w.countries[i].army.divisions;
        for (g, per_ten, _) in crate::geopolitics::EQUIPMENT {
            if g.tier() <= ceiling {
                w.countries[i].army.equipment[g] = (divisions * per_ten).div_ceil(10);
            }
        }
    }
    w.relations = vec![0; w.countries.len() * w.countries.len()];
    // Disputed borders start tense; relations between rivals then fall with
    // border incidents until one side judges a war worth fighting.
    let n = w.countries.len();
    for a in 0..n {
        for b in 0..n {
            if crate::geopolitics::disputed(&w, CountryId(a as u16), CountryId(b as u16)) {
                w.relations[a * n + b] = crate::geopolitics::RIVAL_START;
            }
        }
    }
    w.routes.clear();
    // A bounded initial corridor graph; this is still the existing paid trade model,
    // not a port network or an entitlement to international trade.
    // Manufacturing: installed works of Industrial tier and above.
    let mut tool_works = vec![0_u32; w.countries.len()];
    for p in &w.provinces {
        tool_works[p.owner.0 as usize] += Industry::ALL
            .iter()
            .filter(|i| i.source() == Source::Works && i.tier() >= Tier::Industrial)
            .map(|i| u32::from(p.industries[i.index()]))
            .sum::<u32>();
    }
    for i in 0..w.countries.len() {
        let a = catalog.countries[i].label;
        let mut neighbours: Vec<_> = (0..w.countries.len())
            .filter(|j| *j != i)
            .map(|j| {
                let b = catalog.countries[j].label;
                let lon = (a[0] - b[0]).abs().min(360. - (a[0] - b[0]).abs());
                (j, (lon * (a[1].to_radians().cos())).hypot(a[1] - b[1]))
            })
            .collect();
        neighbours.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        // A country with no manufacturing also gets a lane to the nearest economy
        // with plenty, as East Africa buys manufactures from the Gulf and Asia by sea.
        let lane = (tool_works[i] == 0)
            .then(|| {
                neighbours
                    .iter()
                    .copied()
                    .find(|(j, _)| tool_works[*j] >= 40)
            })
            .flatten();
        for (j, d) in neighbours.into_iter().take(3).chain(lane) {
            if w.routes.iter().any(|r| {
                (r.a.0 as usize == i && r.b.0 as usize == j)
                    || (r.b.0 as usize == i && r.a.0 as usize == j)
            }) {
                continue;
            }
            w.routes.push(TradeRoute {
                a: CountryId(i as u16),
                b: CountryId(j as u16),
                capacity: 22,
                travel_days: (d / 8.).ceil().clamp(2., 30.) as u8,
                enabled: true,
                last_volume: 0,
                sea: w.sea_between(CountryId(i as u16), CountryId(j as u16)),
            });
        }
    }
    // Retain the finite opening construction kit for early island expansion.
    // New Zanzibar campaigns also have an authored starting harbour below.
    if let Some(c) = w.countries.iter_mut().find(|c| c.name == "Zanzibar") {
        for (g, q) in Build::Port.materials(0).iter().enumerate() {
            c.stock[g] = c.stock[g].max(*q);
        }
    }
    // Authored starting infrastructure: the island campaign begins with one harbour.
    if let Some(c) = w.countries.iter().find(|c| c.name == "Zanzibar") {
        let capital = w
            .settlements
            .iter()
            .filter(|s| w.provinces[s.province.0 as usize].owner == c.id && !s.rural)
            .max_by_key(|s| s.population)
            .map(|s| s.province);
        if let Some(id) = capital {
            w.provinces[id.0 as usize].ports = 1;
        }
    }
    for c in &w.countries {
        if c.name == "Zanzibar" || crate::development::profile(&c.name).is_none() {
            continue;
        }
        let capacity: u32 = w
            .routes
            .iter()
            .filter(|r| r.sea && (r.a == c.id || r.b == c.id))
            .map(|r| r.capacity)
            .sum();
        let port = w
            .provinces
            .iter()
            .filter(|p| p.owner == c.id && p.coastal)
            .max_by_key(|p| {
                (
                    w.settlements
                        .iter()
                        .filter(|s| s.province == p.id)
                        .map(|s| s.population)
                        .sum::<u32>(),
                    std::cmp::Reverse(p.id.0),
                )
            })
            .map(|p| p.id);
        if let Some(id) = port {
            w.provinces[id.0 as usize].ports = capacity.div_ceil(PORT_STEP) as u16;
        }
    }
    for r in w.routes.clone() {
        crate::geopolitics::adjust(&mut w, r.a, r.b, 10);
    }
    crate::campaign_logistics::migrate_earth(&mut w).expect("authored Earth provincial economy");
    crate::power::distribute_starting_fuel(&mut w);
    crate::development::equip_links(&mut w);
    crate::persistence::validate(&w).expect("developed Earth starting world");
    w
}
impl World {
    pub fn player(&self) -> CountryId {
        self.countries
            .iter()
            .find(|c| !c.ai)
            .map_or(PLAYER, |c| c.id)
    }
    pub fn lead(&mut self, country: CountryId) -> Result<(), String> {
        if country.0 as usize >= self.countries.len() {
            return Err("Unknown country".into());
        }
        for c in &mut self.countries {
            c.ai = c.id != country;
        }
        Ok(())
    }
    /// The player's nation choice: allowed once per game, then locked. `lead` stays the
    /// unrestricted data operation for tools, tests and scenario setup.
    pub fn choose_nation(&mut self, country: CountryId) -> Result<(), String> {
        if self.nation_chosen && country != self.player() {
            return Err(format!(
                "You lead {} for this whole game; a nation is chosen once.",
                self.countries[self.player().0 as usize].name
            ));
        }
        self.lead(country)?;
        self.nation_chosen = true;
        Ok(())
    }
    /// Ownership changes never replace geography, capital, population or inventory.
    /// Diplomatic/war validation belongs in future commands, not this data operation.
    pub fn assign_owner(&mut self, province: ProvinceId, owner: CountryId) -> Result<(), String> {
        if self.local_freight.is_some() && !self.provincial_campaign() {
            return Err("Ownership changes are unavailable in the local logistics scenario".into());
        }
        if owner.0 as usize >= self.countries.len() {
            return Err("Unknown country".into());
        }
        if self
            .shipments
            .iter()
            .any(|s| s.from_province == Some(province) || s.to_province == Some(province))
        {
            return Err("Ownership change has outstanding trade obligations".into());
        }
        if let Some(f) = &mut self.local_freight {
            f.change_owner(province, owner)?;
        }
        self.provinces
            .get_mut(province.0 as usize)
            .ok_or("Unknown province")?
            .owner = owner;
        Ok(())
    }
}

/// Land adjacency between provinces, derived deterministically from fixed-point geometry.
///
/// Two provinces are adjacent when their outlines run together for several kilometres,
/// including across the antimeridian. This graph is geographical identity: it never
/// changes with ownership, and it does not include sea links (those are a separate
/// maritime concept). Each list is sorted and symmetric.
pub fn province_adjacency(provinces: &[crate::Province]) -> Vec<Vec<crate::ProvinceId>> {
    use std::collections::{BTreeMap, BTreeSet};
    const CELL: i64 = 40_000; // 0.04 degrees, about 4.4 km at the equator
    const COLUMNS: i64 = 360_000_000 / CELL;
    let cell = |p: [i32; 2]| -> (i64, i64) {
        (
            (i64::from(p[0]) + 180_000_000)
                .div_euclid(CELL)
                .rem_euclid(COLUMNS),
            i64::from(p[1]).div_euclid(CELL),
        )
    };
    let mut cells: BTreeMap<(i64, i64), BTreeSet<u16>> = BTreeMap::new();
    for p in provinces {
        for polygon in &p.geometry {
            for ring in &polygon.rings {
                for (a, b) in ring
                    .iter()
                    .zip(ring.iter().cycle().skip(1))
                    .take(ring.len())
                {
                    let length = (i64::from(b[0]) - i64::from(a[0]))
                        .abs()
                        .max((i64::from(b[1]) - i64::from(a[1])).abs());
                    let steps = (length / (CELL / 2)).max(1);
                    for i in 0..=steps {
                        let q = [
                            (i64::from(a[0]) + (i64::from(b[0]) - i64::from(a[0])) * i / steps)
                                as i32,
                            (i64::from(a[1]) + (i64::from(b[1]) - i64::from(a[1])) * i / steps)
                                as i32,
                        ];
                        cells.entry(cell(q)).or_default().insert(p.id.0);
                    }
                }
            }
        }
    }
    let mut contact: BTreeMap<(u16, u16), u32> = BTreeMap::new();
    for owners in cells.values().filter(|o| o.len() > 1) {
        let owners: Vec<_> = owners.iter().copied().collect();
        for (i, a) in owners.iter().enumerate() {
            for b in &owners[i + 1..] {
                *contact.entry((*a, *b)).or_default() += 1;
            }
        }
    }
    let mut graph = vec![Vec::new(); provinces.len()];
    for ((a, b), count) in contact {
        // A shared border covers many cells; a lone touching vertex or narrow strait does not.
        if count >= 3 {
            graph[a as usize].push(crate::ProvinceId(b));
            graph[b as usize].push(crate::ProvinceId(a));
        }
    }
    for list in &mut graph {
        list.sort_by_key(|p| p.0);
    }
    graph
}
