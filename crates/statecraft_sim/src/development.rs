//! Starting conditions of the Earth world, sized from calibration references.
//!
//! `assets/world/development-profiles.json` holds a proposed GDP and population for
//! each country, its economic strengths and a military posture. They decide where
//! people live and how much productive capital, grid power and cash a country starts
//! with. None of them is a statistic: GDP is never set from a profile, and nothing
//! here runs after the world is built. Every rule uses integers so the starting
//! world is identical on every machine.
use crate::*;
use serde::Deserialize;
use std::sync::OnceLock;

/// One simulated resident stands for this many people in the Earth world. At this
/// scale the 6.6 billion people of the profiles become about 657,000 residents, close
/// to the 709,000 the economy was balanced for (500 in each of 1,418 settlements).
pub const PEOPLE_PER_RESIDENT: u32 = 10_000;

#[derive(Clone, Debug, Deserialize)]
pub struct Profile {
    pub name: String,
    /// Proposed GDP in billions of US dollars. A calibration target only.
    pub gdp_usd_bn: f64,
    /// Proposed population in people. Settlements are scaled to sum to this.
    pub population: u64,
    pub strengths: Vec<String>,
    /// Authored posture, 0 (none) to 3 (extensive). Sizes standing forces and
    /// military industry, and decides rivalries and AI war-making.
    pub military: u8,
}
impl Profile {
    /// Proposed GDP per person in US dollars, rounded.
    pub fn gdp_per_head_usd(&self) -> u64 {
        ((self.gdp_usd_bn * 1e9) as u64)
            .checked_div(self.population)
            .unwrap_or(0)
    }
    /// Development tier from proposed GDP per head: 0 under $2,000, 1 under $8,000,
    /// 2 under $18,000, 3 under $40,000, otherwise 4.
    pub fn tier(&self) -> u8 {
        match self.gdp_per_head_usd() {
            0..2_000 => 0,
            2_000..8_000 => 1,
            8_000..18_000 => 2,
            18_000..40_000 => 3,
            _ => 4,
        }
    }
    /// Permille of the working-age population employed in farming, mining and
    /// industry, by tier: roughly the agriculture-plus-industry employment share
    /// from low-income (~75%) to the richest economies (~22%). The rest work in
    /// services. Rounded calibration figures, not a statistic of any country.
    pub fn goods_share_permille(&self) -> u32 {
        [750, 550, 450, 300, 220][usize::from(self.tier())]
    }
    pub fn has(&self, tags: &[&str]) -> bool {
        self.strengths.iter().any(|s| tags.contains(&s.as_str()))
    }
}

#[derive(Deserialize)]
struct Profiles {
    countries: Vec<Profile>,
}
#[derive(Deserialize)]
struct Place {
    province: u16,
    name: String,
    people: u64,
    lon: f64,
    lat: f64,
    rural: bool,
}
#[derive(Deserialize)]
struct Places {
    settlements: Vec<Place>,
}

pub fn profiles() -> &'static [Profile] {
    static P: OnceLock<Vec<Profile>> = OnceLock::new();
    P.get_or_init(|| {
        serde_json::from_str::<Profiles>(include_str!(
            "../../../assets/world/development-profiles.json"
        ))
        .expect("bundled development profiles")
        .countries
    })
}
/// [`Profile::goods_share_permille`] for a country, or all of the labour force
/// where no profile exists (the prototype fixtures).
pub fn goods_share(name: &str) -> u32 {
    profile(name).map_or(1_000, Profile::goods_share_permille)
}

pub fn profile(name: &str) -> Option<&'static Profile> {
    profiles().iter().find(|p| p.name == name)
}

/// Starting settlements from Natural Earth places, in residents. A listed town keeps
/// at least one resident; a rural share smaller than one resident stays empty.
pub(crate) fn settlements() -> Vec<Settlement> {
    let places: Places =
        serde_json::from_str(include_str!("../../../assets/world/settlements.json"))
            .expect("bundled settlements");
    let per = u64::from(PEOPLE_PER_RESIDENT);
    places
        .settlements
        .into_iter()
        .enumerate()
        .map(|(i, s)| Settlement {
            id: SettlementId(i as u16),
            province: ProvinceId(s.province),
            name: s.name,
            population: ((s.people + per / 2) / per).max(u64::from(!s.rural)) as u32,
            // Same fixed-point frame as province centres: 25 units per degree.
            position: [(s.lon * 25.).round() as i32, (-s.lat * 25.).round() as i32],
            rural: s.rural,
        })
        .collect()
}

/// Share of a country's workers employed by installed industry beyond what feeds the
/// population, by tier, in percent.
const EMPLOYED: [u32; 5] = [4, 6, 14, 26, 40];
/// Share of household food demand that domestic farms and food works can meet at the
/// start, by tier, in percent. The real world grows more food than it eats (about
/// 120% of calorie needs): hunger comes from poverty and distribution, not a
/// global shortfall. Middle-income agricultural exporters produce a surplus; the
/// poorest and the richest (importers) sit near their own needs.
const FED: [u32; 5] = [95, 105, 115, 115, 100];
/// Percent of households' starting manufactures budget made at home.
const HOME_MADE: Money = 70;
/// Share of industrial power demand the starting grid covers, by tier, in percent.
const POWERED: [u32; 5] = [55, 70, 85, 100, 110];
/// Minimum starting daily capacity of a domestic freight corridor, by tier, in
/// kilotonnes: roads, rail and handling a more developed country already has.
const FREIGHT: [u32; 5] = [12, 18, 28, 40, 52];
/// Starting corridor capacity per thousand residents of the two provinces it
/// joins, by tier, in kilotonnes a day. Food alone is ten per thousand
/// residents (1 kg a person); real freight moves several times food's tonnage,
/// more in industrial economies, and much of it between provinces.
const FREIGHT_PER_THOUSAND: [u32; 5] = [25, 35, 50, 70, 90];
/// Days of wages each actor starts with, so new capital is not idle on day one.
const WAGE_DAYS: Money = 12;

/// A sector: the strength tags that call for it and the goods it makes, weighted by
/// their share of the sector's jobs. Upstream industries are added by
/// [`chain`] where the country can host them, otherwise inputs are imported.
type Sector = (&'static [&'static str], &'static [(Good, u32)]);
const SECTORS: &[Sector] = {
    use Good::*;
    &[
        (
            &["agriculture"],
            &[
                (Wheat, 3),
                (Maize, 2),
                (Soybeans, 2),
                (Cotton, 1),
                (Fruit, 1),
                (Vegetables, 1),
            ],
        ),
        (
            &["livestock", "dairy"],
            &[(ProcessedMeat, 2), (Cheese, 1), (Milk, 1)],
        ),
        (
            &["food-processing"],
            &[(PackagedMeals, 2), (CookingOil, 1), (Flour, 1)],
        ),
        (&["fisheries", "maritime"], &[(Fish, 2), (CookedFish, 1)]),
        (
            &["forestry"],
            &[(TimberLogs, 2), (Lumber, 2), (Furniture, 1)],
        ),
        (&["iron", "metals"], &[(IronOre, 2), (CrudeIron, 1)]),
        (&["copper"], &[(CopperOre, 2), (RefinedCopper, 1)]),
        (&["cobalt"], &[(CobaltOre, 2)]),
        (&["nickel"], &[(NickelOre, 2), (RefinedNickel, 1)]),
        (&["lithium"], &[(LithiumOre, 2), (LithiumSalts, 1)]),
        (&["coal"], &[(Coal, 3)]),
        (&["uranium"], &[(UraniumOre, 2)]),
        (&["phosphate"], &[(PhosphateRock, 2), (Fertiliser, 1)]),
        (&["rare-earths"], &[(RareEarthOre, 1), (RareEarthOxides, 1)]),
        (
            &["mining"],
            &[(IronOre, 1), (CopperOre, 1), (Bauxite, 1), (Coal, 1)],
        ),
        (
            &["oil", "gas", "petrochemicals", "refining"],
            &[
                (CrudeOil, 3),
                (NaturalGas, 2),
                (Petrol, 2),
                (Diesel, 2),
                (JetFuel, 1),
                (Lpg, 1),
                (IndustrialChemicals, 1),
                (Lubricants, 1),
                (Plastics, 1),
            ],
        ),
        (
            &["manufacturing"],
            &[
                (Steel, 2),
                (Cement, 2),
                (Concrete, 1),
                (Glass, 1),
                (Tools, 2),
                (MechanicalComponents, 2),
                (Textiles, 1),
                (Clothing, 2),
                (Bicycles, 1),
                (HouseholdAppliances, 1),
            ],
        ),
        (
            &["heavy-industry", "metallurgy", "infrastructure"],
            &[
                (Steel, 3),
                (RailwayTracks, 1),
                (IndustrialPipes, 1),
                (Aluminium, 1),
                (ElectricalCables, 1),
            ],
        ),
        (
            &["machinery", "engineering"],
            &[
                (MachineTools, 1),
                (Engines, 2),
                (ElectricMotors, 2),
                (Pumps, 1),
                (Compressors, 1),
                (Transmissions, 1),
                (AgriculturalMachinery, 1),
                (IndustrialSpareParts, 2),
                (Locomotives, 1),
                (FreightWagons, 1),
                (Generators, 1),
                (Transformers, 1),
            ],
        ),
        (
            &["automobiles"],
            &[(Cars, 3), (FreightTrucks, 2), (Buses, 1)],
        ),
        (
            &["electronics"],
            &[
                (Semiconductors, 1),
                (CircuitBoards, 2),
                (ComputingModules, 1),
                (Smartphones, 2),
                (Computers, 1),
                (Batteries, 1),
                (Sensors, 1),
                (PowerElectronics, 1),
                (SolarPanels, 1),
            ],
        ),
        (
            &["technology", "research"],
            &[
                (Semiconductors, 1),
                (ComputingModules, 1),
                (TelecomEquipment, 1),
                (IndustrialRobots, 1),
                (Pharmaceuticals, 1),
            ],
        ),
        (
            &["aerospace"],
            &[
                (AerospaceAlloys, 1),
                (JetEngines, 1),
                (Avionics, 1),
                (CargoAircraft, 1),
            ],
        ),
        (
            &["chemicals", "pharmaceuticals"],
            &[
                (IndustrialChemicals, 2),
                (Plastics, 2),
                (Pharmaceuticals, 2),
                (MedicalSupplies, 1),
                (Fertiliser, 1),
                (MiningExplosives, 1),
                (Lubricants, 1),
            ],
        ),
        (&["shipping", "ports"], &[(CargoShips, 1)]),
        (
            &["hydropower", "energy"],
            &[
                (ElectricalCables, 1),
                (Transformers, 1),
                (Generators, 1),
                (WindTurbines, 1),
            ],
        ),
    ]
};
/// Military industry by authored posture (0 to 3).
fn arsenal(posture: u8) -> &'static [(Good, u32)] {
    use Good::*;
    match posture {
        0 => &[],
        1 => &[(InfantryWeapons, 1), (Ammunition, 1)],
        2 => &[
            (InfantryWeapons, 2),
            (Ammunition, 2),
            (Artillery, 1),
            (ArmouredCars, 1),
            (MilitaryTrucks, 1),
            (Tanks, 1),
        ],
        _ => &[
            (InfantryWeapons, 2),
            (Ammunition, 3),
            (Artillery, 1),
            (Tanks, 2),
            (MilitaryTrucks, 1),
            (Warships, 1),
            (MilitaryDrones, 1),
            (FighterJets, 1),
            (Missiles, 1),
        ],
    }
}
/// The most sophisticated tier a country starts with installed. Starting skills
/// (22, 38, 56, 72, 86% by development tier) decide what it could have built;
/// tier-3 economies with a technology specialism also run some Frontier plants.
pub(crate) fn ceiling(p: &Profile) -> Tier {
    match p.tier() {
        0 => Tier::Basic,
        1 => Tier::Industrial,
        2 => Tier::Advanced,
        3 if p.has(&["electronics", "technology", "aerospace"]) => Tier::Frontier,
        3 => Tier::Advanced,
        _ => Tier::Frontier,
    }
}

/// Places up to `levels` of `industry` one at a time in the owned province with the
/// most spare workers that can host it, so capital follows people and never exceeds
/// them. Returns the levels placed.
fn place(
    provinces: &mut [Province],
    owned: &[usize],
    spare: &mut [u32],
    hosts: &dyn Fn(usize, Industry) -> bool,
    industry: Industry,
    levels: u32,
    labour: u32,
) -> u32 {
    let per_level = 4 * crate::society::workers_per_batch(industry.recipe().workers, labour);
    for placed in 0..levels {
        let host = owned
            .iter()
            .copied()
            .filter(|&i| {
                provinces[i].industries[industry.index()] < MAX_LEVEL
                    && spare[i] >= per_level
                    && hosts(i, industry)
            })
            .max_by_key(|&i| (spare[i], std::cmp::Reverse(i)));
        let Some(i) = host else { return placed };
        provinces[i].industries[industry.index()] += 1;
        spare[i] -= per_level;
    }
    levels
}

/// Installs enough of `good`'s industry for `daily` units a day, then (to depth
/// four) the upstream industries its placed levels need, where the country can host
/// them and is sophisticated enough; everything else it starts out importing.
#[allow(clippy::too_many_arguments)]
fn chain(
    provinces: &mut [Province],
    owned: &[usize],
    spare: &mut [u32],
    hosts: &dyn Fn(usize, Industry) -> bool,
    ceiling: Tier,
    good: Good,
    daily: u32,
    depth: u32,
    labour: u32,
) {
    if good.tier() > ceiling || daily == 0 {
        return;
    }
    let industry = Industry(good);
    let r = industry.recipe();
    let placed = place(
        provinces,
        owned,
        spare,
        hosts,
        industry,
        daily.div_ceil(r.output_amount * 4),
        labour,
    );
    if depth >= 4 {
        return;
    }
    for &(input, q) in r.inputs {
        chain(
            provinces,
            owned,
            spare,
            hosts,
            ceiling,
            input,
            placed * 4 * q,
            depth + 1,
            labour,
        );
    }
}

/// Installs starting industry, grid power and cash from the profiles. Runs once while
/// the Earth world is built, before provincial logistics are created.
pub(crate) fn establish(w: &mut World) {
    let mut residents = vec![0_u32; w.provinces.len()];
    for s in &w.settlements {
        residents[s.province.0 as usize] += s.population;
    }
    // Starting industry is sized to the goods-producing share of the labour force.
    let mut spare: Vec<u32> = residents
        .iter()
        .zip(&w.provinces)
        .map(|(r, p)| r / 2 * goods_share(&w.countries[p.owner.0 as usize].name) / 1_000)
        .collect();
    let fertile: Vec<bool> = w.provinces.iter().map(|p| p.fertile).collect();
    let mut present = vec![Vec::new(); w.provinces.len()];
    for d in &w.deposits {
        let kinds: &mut Vec<crate::natural::ResourceType> = &mut present[d.province.0 as usize];
        let kind = d.resource_type.mined_as();
        if d.quantity > 0 && !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    for c in 0..w.countries.len() {
        let Some(profile) = profile(&w.countries[c].name) else {
            continue;
        };
        let tier = usize::from(profile.tier());
        // Crews are sized at the country's starting productivity.
        let labour = crate::Society::for_tier(profile.tier()).labour_permille();
        let owned: Vec<usize> = (0..w.provinces.len())
            .filter(|&i| w.provinces[i].owner.0 as usize == c)
            .collect();
        let ceiling = ceiling(profile);
        let present = &present;
        let hosts = |i: usize, industry: Industry| match industry.source() {
            Source::Land => fertile[i],
            Source::Deposit(kind) => present[i].contains(&kind),
            Source::Quarry | Source::Works => true,
        };
        // Mines already sit on every iron deposit; their labour is taken first.
        for &i in &owned {
            let p = &mut w.provinces[i];
            p.industries = PerGood::with(&[(Good::IronOre, p.industries[Industry::Mine.index()])]);
            spare[i] = spare[i].saturating_sub(
                u32::from(p.industries[Industry::Mine.index()])
                    * 4
                    * crate::society::workers_per_batch(Industry::Mine.recipe().workers, labour),
            );
        }
        // Reserve a minimum specialist base before household chains consume all
        // available industrial workers. These are real installed plants with
        // finite crews and site/resource checks, not an external market source.
        let mut wanted: Vec<(Good, u32)> = vec![
            (Good::Clothing, 1),
            (Good::Cement, 1),
            (Good::Lumber, 1),
            (Good::Tools, 1),
        ];
        for (tags, goods) in SECTORS {
            if profile.has(tags) {
                wanted.extend_from_slice(goods);
            }
        }
        wanted.extend_from_slice(arsenal(profile.military));
        let mut seeded = [false; GOOD_COUNT];
        for &(good, _) in &wanted {
            if seeded[good.index()] || good.tier() > ceiling {
                continue;
            }
            seeded[good.index()] = true;
            place(
                &mut w.provinces,
                &owned,
                &mut spare,
                &hosts,
                Industry(good),
                1,
                labour,
            );
        }
        // Food first: the share of households' food ration domestic producers meet,
        // in each form, with the farms, mills and ranches behind it.
        let people: u32 = owned.iter().map(|&i| residents[i]).sum();
        let ration = crate::households::basic_needs(people);
        for (good, _) in crate::households::FOOD {
            let daily = ration[good] * FED[tier] / 100;
            chain(
                &mut w.provinces,
                &owned,
                &mut spare,
                &hosts,
                ceiling,
                good,
                daily,
                0,
                labour,
            );
        }
        // Consumer manufactures sized to what households buy at the starting
        // wage: the goods share of full-employment income, split in the household
        // spending shares, of which [`HOME_MADE`] percent is made at home and the
        // rest left to trade. Without this, specialisms decided what was made and
        // households' manufactures budgets found nothing to buy.
        let income = Money::from(people / 2) * crate::economy::WAGE * Money::from(labour) / 1_000;
        let manufactures = income * Money::from(profile.goods_share_permille()) / 1_000;
        for (good, share) in crate::households::DISCRETIONARY {
            let units = manufactures * share / 100 * HOME_MADE / 100 / good.base_price().max(1);
            chain(
                &mut w.provinces,
                &owned,
                &mut spare,
                &hosts,
                ceiling,
                good,
                units.min(Money::from(u32::MAX)) as u32,
                0,
                labour,
            );
        }
        // Then industry by specialism, sized for the whole country so large plants
        // are not rounded away. Every country makes some basic manufactures.
        let jobs = people / 2 * EMPLOYED[tier] / 100;
        let total: u32 = wanted.iter().map(|(_, weight)| weight).sum();
        // The most sophisticated plants are placed first, in the provinces with the
        // most workers to spare; simpler works fill in around them.
        wanted.sort_by_key(|(g, _)| (std::cmp::Reverse(g.tier()), g.index()));
        for (good, weight) in wanted {
            let per = 4
                * crate::society::workers_per_batch(Industry(good).recipe().workers, labour)
                * total.max(1);
            // A positive specialist allocation must not disappear because its
            // fraction rounds below one plant. Placement still checks real
            // remaining workers, resources, sophistication and site limits.
            let levels = ((u64::from(jobs) * u64::from(weight) * 2 / u64::from(per)).div_ceil(2)
                as u32)
                .max(u32::from(jobs > 0));
            let daily = levels * 4 * good.recipe_output();
            chain(
                &mut w.provinces,
                &owned,
                &mut spare,
                &hosts,
                ceiling,
                good,
                daily,
                0,
                labour,
            );
        }
        let mut bill = 0;
        for &i in &owned {
            let p = &mut w.provinces[i];
            let demand: u32 = Industry::ALL
                .iter()
                .map(|i| u32::from(p.industries[i.index()]) * 4 * i.recipe().energy)
                .sum();
            p.grid_level = (demand * POWERED[tier] / 100)
                .saturating_sub(p.energy)
                .div_ceil(24)
                .min(u32::from(MAX_LEVEL)) as u16;
            p.energy += 24 * u32::from(p.grid_level);
            bill += Industry::ALL
                .iter()
                .map(|i| {
                    Money::from(p.industries[i.index()])
                        * 4
                        * crate::economy::wage_per_batch(i.recipe().workers)
                })
                .sum::<Money>();
        }
        // Opening stocks: a few days of what households and installed industry use,
        // held at the national hub (the warehouse limit caps the largest countries).
        let mut stock = crate::households::basic_needs(people).map(|n| n * 3);
        stock[Good::Tools] = people.div_ceil(500) * 5;
        // A construction reserve: building materials for a few new plants, and the
        // equipment more developed economies keep for their own kind of works.
        let reserve: &[(Good, u32)] = match tier {
            0 | 1 => &[(Good::Lumber, 24), (Good::Cement, 24), (Good::Steel, 12)],
            2 | 3 => &[
                (Good::Lumber, 24),
                (Good::Cement, 32),
                (Good::Steel, 24),
                (Good::Concrete, 24),
                (Good::MachineTools, 4),
            ],
            _ => &[
                (Good::Lumber, 24),
                (Good::Cement, 32),
                (Good::Steel, 24),
                (Good::Concrete, 32),
                (Good::MachineTools, 6),
                (Good::IndustrialRobots, 2),
            ],
        };
        for &(g, q) in reserve {
            stock[g] += q;
        }
        for &i in &owned {
            for industry in Industry::ALL {
                let level = u32::from(w.provinces[i].industries[industry.index()]);
                if level == 0 {
                    continue;
                }
                for &(g, input) in industry.recipe().inputs {
                    stock[g] += input * level * 4 * 3;
                }
                // Mature producers begin with a finite two-day finished-goods
                // buffer as well as inputs. This is authored opening inventory,
                // never an ongoing supply source or a recorded campaign sale.
                stock[industry.output()] += industry.recipe().output_amount * level * 4 * 2;
                // One maintenance round for what is installed.
                let (g, q) = crate::goods::maintenance(industry);
                stock[g] += q * level;
                if let Some((g, q)) = crate::goods::lubrication(industry) {
                    stock[g] += q * level;
                }
            }
        }
        let country = &mut w.countries[c];
        for (have, want) in country.stock.iter_mut().zip(stock) {
            *have = (*have).max(want).min(STOCK_CAPACITY);
        }
        // Opening balances are sized to the economy at the starting wage, so the
        // money stock fits the calibrated productivity rather than forcing wages
        // and prices to deflate until it does. Service pay is for the whole
        // service labour force.
        let service_pay =
            Money::from(people / 2) * Money::from(1_000 - profile.goods_share_permille()) / 1_000
                * crate::economy::WAGE
                * Money::from(labour)
                / 1_000;
        // Households' daily income at full employment: goods payroll and service
        // takings (service pay plus the profit owners receive as dividends).
        let income = bill + service_pay * 1_000 / crate::services::LABOUR_SHARE;
        // Firms hold their goods working buffer and a few days of service payroll;
        // households their savings cushion; the treasury the taxes it disburses
        // over its spending period.
        country.industry_cash = country
            .industry_cash
            .max(bill * WAGE_DAYS + service_pay * 5);
        country.household_cash = country
            .household_cash
            .max(income * crate::households::SAVINGS_DAYS);
        country.treasury = country.treasury.max(
            income * Money::from(country.policy.tax) / 1_000
                * Money::from(country.policy.spending_days),
        );
        country.income = income;
    }
}

/// Sizes the domestic freight corridors created by provincial logistics by the owner's
/// development. Runs once on the newly built Earth world.
pub(crate) fn equip_links(w: &mut World) {
    let tiers: Vec<usize> = w
        .countries
        .iter()
        .map(|c| profile(&c.name).map_or(0, |p| usize::from(p.tier())))
        .collect();
    let owners: Vec<usize> = w.provinces.iter().map(|p| p.owner.0 as usize).collect();
    let mut residents = vec![0_u64; w.provinces.len()];
    for s in &w.settlements {
        residents[s.province.0 as usize] += u64::from(s.population);
    }
    if let Some(freight) = &mut w.local_freight {
        for link in freight.links_mut() {
            let tier = tiers[owners[link.a.0 as usize]];
            let served = residents[link.a.0 as usize] + residents[link.b.0 as usize];
            let sized = (served * u64::from(FREIGHT_PER_THOUSAND[tier]) / 1_000)
                .min(u64::from(u32::MAX)) as u32;
            link.capacity = link.capacity.max(FREIGHT[tier]).max(sized);
        }
    }
}
