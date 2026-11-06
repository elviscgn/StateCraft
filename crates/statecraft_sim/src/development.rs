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
    /// Authored posture, 0 (none) to 3 (extensive). Presentation only for now.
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
/// start, by tier, in percent. Rich importers and poor, hungry countries stay below 100.
const FED: [u32; 5] = [75, 85, 95, 95, 90];
/// Share of industrial power demand the starting grid covers, by tier, in percent.
const POWERED: [u32; 5] = [55, 70, 85, 100, 110];
/// Starting daily capacity of a domestic freight corridor, by tier, in tonnes: roads,
/// rail and handling a more developed country already has.
const FREIGHT: [u32; 5] = [12, 18, 28, 40, 52];
/// Days of wages each actor starts with, so new capital is not idle on day one.
const WAGE_DAYS: Money = 12;

const AGRI: &[&str] = &["agriculture", "livestock", "dairy", "food-processing"];
const MINING: &[&str] = &[
    "mining",
    "iron",
    "copper",
    "cobalt",
    "nickel",
    "platinum",
    "chromium",
    "phosphate",
    "gold",
    "diamonds",
    "lithium",
    "coal",
    "manganese",
    "tantalum",
    "silver",
    "uranium",
    "metals",
];
const HEAVY: &[&str] = &[
    "manufacturing",
    "heavy-industry",
    "metallurgy",
    "machinery",
    "automobiles",
    "chemicals",
    "shipping",
    "infrastructure",
];
const ADVANCED: &[&str] = &[
    "electronics",
    "technology",
    "machinery",
    "engineering",
    "automobiles",
    "aerospace",
    "research",
    "pharmaceuticals",
];

/// Relative share of a country's industrial jobs each industry takes, beyond food.
fn weights(p: &Profile) -> [u32; INDUSTRY_COUNT] {
    let t = u32::from(p.tier());
    let on = |tags| u32::from(p.has(tags));
    [
        // Export agriculture, on top of the farms that feed the country.
        3 * on(AGRI),
        1 + 5 * on(MINING),
        on(AGRI),
        // Manufacturing intensity rises with the square of development: in this
        // economy productivity comes from what is made, not from better workers.
        on(HEAVY) * (1 + t * t / 2) + t / 2,
        on(ADVANCED) * (t * t / 2) + on(HEAVY) * t / 2,
    ]
}

/// Places `levels` of `industry` one at a time in the owned province with the most
/// spare workers that can host it, so capital follows people and never exceeds them.
fn place(
    provinces: &mut [Province],
    owned: &[usize],
    spare: &mut [u32],
    industry: Industry,
    levels: u32,
) {
    let per_level = 4 * industry.recipe().workers;
    for _ in 0..levels {
        let host = owned
            .iter()
            .copied()
            .filter(|&i| {
                let p = &provinces[i];
                p.industries[industry.index()] < MAX_LEVEL
                    && spare[i] >= per_level
                    && (industry != Industry::Farm || p.fertile)
                    && (industry != Industry::Mine || p.iron_deposit > 0)
            })
            .max_by_key(|&i| (spare[i], std::cmp::Reverse(i)));
        let Some(i) = host else { return };
        provinces[i].industries[industry.index()] += 1;
        spare[i] -= per_level;
    }
}

/// Installs starting industry, grid power and cash from the profiles. Runs once while
/// the Earth world is built, before provincial logistics are created.
pub(crate) fn establish(w: &mut World) {
    let mut residents = vec![0_u32; w.provinces.len()];
    for s in &w.settlements {
        residents[s.province.0 as usize] += s.population;
    }
    let mut spare: Vec<u32> = residents.iter().map(|r| r / 2).collect();
    for c in 0..w.countries.len() {
        let Some(profile) = profile(&w.countries[c].name) else {
            continue;
        };
        let tier = usize::from(profile.tier());
        let owned: Vec<usize> = (0..w.provinces.len())
            .filter(|&i| w.provinces[i].owner.0 as usize == c)
            .collect();
        // Mines already sit on every iron deposit; their labour is taken first.
        for &i in &owned {
            let p = &mut w.provinces[i];
            p.industries = [0, p.industries[Industry::Mine.index()], 0, 0, 0];
            spare[i] = spare[i].saturating_sub(
                u32::from(p.industries[Industry::Mine.index()])
                    * 4
                    * Industry::Mine.recipe().workers,
            );
        }
        // Food first: one food works level makes 8 food a day from 12 grain, which one
        // farm level grows; households eat one food per 100 residents a day.
        let people: u32 = owned.iter().map(|&i| residents[i]).sum();
        let food = (people / 100 * FED[tier] / 100).div_ceil(8);
        place(
            &mut w.provinces,
            &owned,
            &mut spare,
            Industry::FoodWorks,
            food,
        );
        place(&mut w.provinces, &owned, &mut spare, Industry::Farm, food);
        // Then industry, sized for the whole country so large plants are not rounded away.
        let jobs = people / 2 * EMPLOYED[tier] / 100;
        let weights = weights(profile);
        let total: u32 = weights.iter().sum();
        for i in [
            Industry::ToolWorks,
            Industry::SteelWorks,
            Industry::Mine,
            Industry::FoodWorks,
            Industry::Farm,
        ] {
            let levels = jobs * weights[i.index()] / total.max(1) / (4 * i.recipe().workers);
            place(&mut w.provinces, &owned, &mut spare, i, levels);
        }
        // Mining economies smelt some ore near the mine (copper and cobalt in Katanga,
        // for example). Steel works stand in for all primary metal processing.
        if profile.has(MINING) {
            for &i in &owned {
                if w.provinces[i].industries[Industry::Mine.index()] >= 2 {
                    place(&mut w.provinces, &[i], &mut spare, Industry::SteelWorks, 1);
                }
            }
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
        let mut stock = [0, people.div_ceil(100) * 3, 0, 0, people.div_ceil(500) * 5];
        for &i in &owned {
            for industry in Industry::ALL {
                let level = u32::from(w.provinces[i].industries[industry.index()]);
                for (g, input) in industry.recipe().inputs.into_iter().enumerate() {
                    stock[g] += input * level * 4 * 3;
                }
            }
        }
        let country = &mut w.countries[c];
        for (have, want) in country.stock.iter_mut().zip(stock) {
            *have = (*have).max(want).min(STOCK_CAPACITY);
        }
        country.industry_cash = country.industry_cash.max(bill * WAGE_DAYS);
        country.household_cash = country.household_cash.max(bill * WAGE_DAYS / 2);
        country.treasury = country.treasury.max(bill * WAGE_DAYS / 3);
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
    if let Some(freight) = &mut w.local_freight {
        for link in freight.links_mut() {
            link.capacity = link.capacity.max(FREIGHT[tiers[owners[link.a.0 as usize]]]);
        }
    }
}
