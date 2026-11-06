//! National comparisons derived from figures the simulation already keeps.
//!
//! Nothing here is stored, fed back into rules or estimated. GDP, GDP per capita
//! and combat damage are absent because the simulation does not yet produce them;
//! see `docs/rankings.md` for what each still needs.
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
}

/// What the leaderboard can be ordered by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    Treasury,
    Resources,
    Exports,
    Population,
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
    for p in &w.provinces {
        provinces[p.owner.0 as usize] += 1;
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
