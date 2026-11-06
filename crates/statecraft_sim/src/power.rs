//! Generation on the existing provincial grid. No new network authority.
use crate::*;
use serde::{Deserialize, Serialize};

/// One kilotonne of thermal fuel supplies 240 MW-days in this coarse model.
/// This is a gameplay conversion, not a fuel-specific heat-rate measurement.
pub const FUEL_MW_DAYS: u32 = 240;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerKind {
    Coal,
    Gas,
    Solar,
    Wind,
}
impl PowerKind {
    pub const ALL: [Self; 4] = [Self::Coal, Self::Gas, Self::Solar, Self::Wind];
    pub fn index(self) -> usize {
        match self {
            Self::Coal => 0,
            Self::Gas => 1,
            Self::Solar => 2,
            Self::Wind => 3,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Coal => "Coal plant (+24 MW)",
            Self::Gas => "Gas plant (+24 MW)",
            Self::Solar => "Solar farm (+24 MW)",
            Self::Wind => "Wind farm (+24 MW)",
        }
    }
    pub fn fuel(self) -> Option<Good> {
        match self {
            Self::Coal => Some(Good::Coal),
            Self::Gas => Some(Good::NaturalGas),
            _ => None,
        }
    }
    pub fn cost(self) -> Money {
        match self {
            Self::Coal | Self::Gas => 450,
            Self::Solar | Self::Wind => 900,
        }
    }
}
#[derive(Deserialize)]
struct Mixes {
    countries: std::collections::BTreeMap<String, Mix>,
}
#[derive(Deserialize)]
struct Mix {
    permille: [u32; 5],
}

pub(crate) fn establish(w: &mut World) {
    let mixes: Mixes =
        serde_json::from_str(include_str!("../../../assets/world/generation-mixes.json"))
            .expect("bundled Ember mix subset");
    for p in &mut w.provinces {
        let Some(mix) = mixes.countries.get(&w.countries[p.owner.0 as usize].name) else {
            continue;
        };
        for (i, share) in mix.permille[..4].iter().enumerate() {
            p.generation[i] = p.energy * share / 1_000;
        }
    }
    // Initial supply is installed once, uses real deposits and the normal paid
    // extraction recipes thereafter. Countries without deposits must import.
    for kind in [PowerKind::Coal, PowerKind::Gas] {
        let fuel = kind.fuel().expect("thermal");
        let industry = Industry::ALL
            .into_iter()
            .find(|i| i.output() == fuel)
            .expect("fuel recipe");
        for ci in 0..w.countries.len() {
            let owner = CountryId(ci as u16);
            let daily: u32 = w
                .provinces
                .iter()
                .filter(|p| p.owner == owner)
                .map(|p| p.generation[kind.index()])
                .sum::<u32>()
                .div_ceil(FUEL_MW_DAYS);
            w.countries[ci].stock[fuel] = w.countries[ci].stock[fuel]
                .saturating_add(daily * 8)
                .min(STOCK_CAPACITY);
            let Source::Deposit(resource) = industry.source() else {
                unreachable!()
            };
            let site = w
                .provinces
                .iter()
                .filter(|p| p.owner == owner && w.reserve(p.id, resource) > 0)
                .max_by_key(|p| (w.reserve(p.id, resource), std::cmp::Reverse(p.id.0)))
                .map(|p| p.id);
            if let Some(id) = site {
                let p = &w.provinces[id.0 as usize];
                let labour = w.countries[ci].labour();
                let jobs: u32 = Industry::ALL
                    .into_iter()
                    .filter(|i| *i != Industry::Mine)
                    .map(|i| {
                        u32::from(p.industries[i.index()])
                            * 4
                            * crate::society::workers_per_batch(i.recipe().workers, labour)
                    })
                    .sum();
                let free = w.workers(id).saturating_sub(jobs);
                let room = free
                    / (4 * crate::society::workers_per_batch(industry.recipe().workers, labour));
                let p = &mut w.provinces[id.0 as usize];
                let batches =
                    crate::society::batches_for(1, w.countries[ci].society.capacity_permille())
                        .max(1);
                let extra = daily
                    .div_ceil(industry.recipe().output_amount * batches)
                    .min(u32::from(MAX_LEVEL));
                let target = extra.min(u32::from(p.industries[industry.index()]) + room);
                p.industries[industry.index()] = p.industries[industry.index()].max(target as u16);
            }
        }
    }
}

pub(crate) fn dispatch(p: &mut Province, stock: &mut Inventory) -> Inventory {
    let mut burned = Inventory::default();
    let mut output = p.energy - p.generation[0] - p.generation[1];
    for kind in [PowerKind::Coal, PowerKind::Gas] {
        let i = kind.index();
        let fuel = kind.fuel().expect("thermal");
        let available = stock[fuel].saturating_mul(FUEL_MW_DAYS) + u32::from(p.fuel_credit[i]);
        let supplied = p.generation[i].min(available);
        let take = supplied
            .saturating_sub(u32::from(p.fuel_credit[i]))
            .div_ceil(FUEL_MW_DAYS);
        stock[fuel] -= take;
        p.fuel_credit[i] = (u32::from(p.fuel_credit[i]) + take * FUEL_MW_DAYS - supplied) as u16;
        burned[fuel] = take;
        output += supplied;
    }
    p.power_output = output;
    burned
}

/// Move the initial fuel buffer out of the hub to its generators. All transfers
/// happen before day one; no goods are created here or on a later tick.
pub(crate) fn distribute_starting_fuel(w: &mut World) {
    let Some(f) = &mut w.local_freight else {
        return;
    };
    for p in &w.provinces {
        for (i, fuel) in [Good::Coal, Good::NaturalGas].into_iter().enumerate() {
            let need = (p.generation[i] * 4).div_ceil(FUEL_MW_DAYS);
            let have = f.warehouse_at(p.id).expect("starting warehouse").stock[fuel];
            let mut left = need.saturating_sub(have);
            for source in &w.provinces {
                if left == 0 {
                    break;
                }
                if source.id == p.id || source.owner != p.owner {
                    continue;
                }
                let keep = (source.generation[i] * 4).div_ceil(FUEL_MW_DAYS);
                let warehouse = f.warehouse_mut(source.id).expect("starting warehouse");
                let take = left.min(warehouse.stock[fuel].saturating_sub(keep));
                warehouse.stock[fuel] -= take;
                f.warehouse_mut(p.id).expect("starting warehouse").stock[fuel] += take;
                left -= take;
            }
        }
    }
}
