//! National comparisons derived from figures the simulation already keeps.
//!
//! Nothing here is stored, fed back into rules or estimated. GDP lives in the
//! history module; combat damage per nation is not recorded. See
//! `docs/rankings.md`.
use crate::natural::ResourceType;
use crate::*;

/// One country's measured figures, read from the world as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub country: CountryId,
    /// Real people in settlements of provinces the country currently owns
    /// (residents × `World::people_per_resident`).
    pub population: u64,
    pub provinces: u32,
    pub treasury: Money,
    /// Export and import receipts for the last completed day.
    pub exports: Money,
    pub imports: Money,
    /// Mean share of each resource's world quantity that lies in owned provinces,
    /// in basis points (1/100 of a percent). Only resources present in the world count.
    pub resource_share_bp: u32,
    /// Resources for which this country holds the largest quantity in the world.
    pub resources_led: u32,
    /// Installed generating capacity in owned provinces, in MW.
    pub power_mw: u32,
    /// Army attack strength as the war rules count it (1,000 per division).
    pub military: u64,
    /// Installed factory levels in owned provinces, workshops included.
    pub factory_levels: u32,
}

/// What the leaderboard can be ordered by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    Treasury,
    Resources,
    Exports,
    Population,
    Power,
    Military,
    Industry,
}

/// Resource variants, which are fieldless and declared with Potash last.
const KINDS: usize = ResourceType::Potash as usize + 1;

/// Every country's standing, in country order.
pub fn standings(w: &World) -> Vec<Standing> {
    let n = w.countries.len();
    let mut held = vec![[0_u128; KINDS]; n];
    let mut world = [0_u128; KINDS];
    for d in &w.deposits {
        let owner = w.provinces[d.province.0 as usize].owner.0 as usize;
        let k = d.resource_type as usize;
        held[owner][k] += u128::from(d.quantity);
        world[k] += u128::from(d.quantity);
    }
    let present = world.iter().filter(|q| **q > 0).count() as u128;
    let mut population = vec![0_u64; n];
    for s in &w.settlements {
        population[w.provinces[s.province.0 as usize].owner.0 as usize] +=
            u64::from(s.population) * u64::from(w.people_per_resident);
    }
    let mut provinces = vec![0_u32; n];
    let mut power = vec![0_u32; n];
    let mut levels = vec![0_u32; n];
    for p in &w.provinces {
        let o = p.owner.0 as usize;
        provinces[o] += 1;
        power[o] = power[o].saturating_add(p.energy);
        levels[o] += p.industries.iter().map(|l| u32::from(*l)).sum::<u32>()
            + u32::from(p.machine_tool_workshops);
    }
    w.countries
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut share = 0_u128;
            let mut led = 0;
            for k in 0..KINDS {
                if world[k] == 0 {
                    continue;
                }
                share += held[i][k] * 10_000 / world[k];
                // Ties go to the lower country index, so exactly one leader per resource.
                let best = (0..n).max_by_key(|j| (held[*j][k], std::cmp::Reverse(*j)));
                if best == Some(i) && held[i][k] > 0 {
                    led += 1;
                }
            }
            Standing {
                country: c.id,
                population: population[i],
                provinces: provinces[i],
                treasury: c.treasury,
                exports: c.report.exports,
                imports: c.report.imports,
                resource_share_bp: share.checked_div(present).unwrap_or(0) as u32,
                resources_led: led,
                power_mw: power[i],
                military: crate::geopolitics::strength(w, c.id),
                factory_levels: levels[i],
            }
        })
        .collect()
}

impl Standing {
    /// The figure `measure` ranks by.
    pub fn value(&self, measure: Measure) -> i128 {
        match measure {
            Measure::Treasury => i128::from(self.treasury),
            Measure::Resources => i128::from(self.resource_share_bp),
            Measure::Exports => i128::from(self.exports),
            Measure::Population => i128::from(self.population),
            Measure::Power => i128::from(self.power_mw),
            Measure::Military => i128::from(self.military),
            Measure::Industry => i128::from(self.factory_levels),
        }
    }
}

/// Standings ordered best first by `measure`; equal values keep country order.
pub fn ranked(w: &World, measure: Measure) -> Vec<Standing> {
    let mut list = standings(w);
    list.sort_by_key(|s| std::cmp::Reverse(s.value(measure)));
    list
}

/// Competition places for an already ranked list: equal values share a place, and
/// the next distinct value skips ahead (1, 1, 3).
pub fn places(list: &[Standing], measure: Measure) -> Vec<usize> {
    let mut out = Vec::with_capacity(list.len());
    for (i, s) in list.iter().enumerate() {
        let tied = i > 0 && list[i - 1].value(measure) == s.value(measure);
        out.push(if tied { out[i - 1] } else { i + 1 });
    }
    out
}

/// Income group by real GDP per person, World Bank style. The World Bank fixes
/// thresholds in dollars; here each is the same multiple of the world average it
/// was in FY2025 (low ≤ 1,145, lower-middle ≤ 4,515, upper-middle ≤ 14,005 against a
/// world GNI of about 13,100 per person), so groups stay meaningful as output grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Income {
    Low,
    LowerMiddle,
    UpperMiddle,
    High,
}
impl Income {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Low => "Low income",
            Self::LowerMiddle => "Lower-middle income",
            Self::UpperMiddle => "Upper-middle income",
            Self::High => "High income",
        }
    }
}
/// Threshold per-mille of the world average for lower-middle, upper-middle and high.
pub const INCOME_PERMILLE: [i128; 3] = [87, 345, 1_069];
/// Steel and tool works must add this share of goods value to count as industrialised.
pub const INDUSTRIAL_PERMILLE: i64 = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Development {
    pub country: CountryId,
    /// Real GDP over the last twelve recorded months per million people.
    pub per_million: Money,
    pub income: Income,
    /// Steel and tool works' share of real goods value added, in per-mille.
    pub heavy_permille: i64,
    pub industrialised: bool,
}
impl Development {
    /// High income and industrialised is developed; everything else is developing,
    /// and low-income countries are the least developed.
    pub const fn status(&self) -> &'static str {
        match (self.income, self.industrialised) {
            (Income::High, true) => "Developed",
            (Income::Low, _) => "Least developed",
            (_, true) => "Industrialising",
            _ => "Developing",
        }
    }
}

/// Every country's income group and industrial standing, in country order. Empty
/// until the first month is recorded.
pub fn development(w: &World) -> Vec<Development> {
    if w.history.is_empty() {
        return vec![];
    }
    let n = w.countries.len();
    let real: Vec<Money> = (0..n)
        .map(|i| crate::history::yearly_real_gdp(w, CountryId(i as u16)))
        .collect();
    let people: Vec<u64> = (0..n).map(|i| w.people(CountryId(i as u16))).collect();
    let world = i128::from(real.iter().sum::<Money>().max(0)) * 1_000_000
        / i128::from(people.iter().sum::<u64>().max(1));
    (0..n)
        .map(|i| {
            let id = CountryId(i as u16);
            let per = i128::from(real[i].max(0)) * 1_000_000 / i128::from(people[i].max(1));
            let income = match per * 1_000 / world.max(1) {
                x if x >= INCOME_PERMILLE[2] => Income::High,
                x if x >= INCOME_PERMILLE[1] => Income::UpperMiddle,
                x if x >= INCOME_PERMILLE[0] => Income::LowerMiddle,
                _ => Income::Low,
            };
            let heavy = if real[i] > 0 {
                crate::history::yearly_heavy_industry(w, id) * 1_000 / real[i]
            } else {
                0
            };
            Development {
                country: id,
                per_million: per as Money,
                income,
                heavy_permille: heavy,
                industrialised: heavy >= INDUSTRIAL_PERMILLE,
            }
        })
        .collect()
}
