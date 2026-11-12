//! Monthly market snapshots for charts and rankings.
//!
//! Every thirty days the world records each country's production and export
//! tonnes and output value over the month, and the closing world prices. Nothing
//! here feeds back into rules.
use crate::*;
use serde::{Deserialize, Serialize};

pub const MONTH: u64 = 30;
/// Fifty years of months; older snapshots are dropped first.
pub const MAX_SNAPSHOTS: usize = 600;

/// Production and exports accumulated over the current month.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    pub produced: PerGood<u64>,
    pub exported: PerGood<u64>,
    /// Value of production at the day's world prices, in Crowns.
    pub output: Money,
    /// Output value less the recipe inputs it used, at the same prices: GDP from
    /// goods production plus household services (`services.rs`); construction
    /// is not counted.
    #[serde(default)]
    pub value_added: Money,
    /// The same value added at constant base prices ([`Good::base_price`]): real
    /// output, comparable across years and countries whatever prices do.
    #[serde(default)]
    pub real_value_added: Money,
    /// The country's money (all three accounts) when the month began. Money
    /// changes only through payments abroad, so the difference is the month's
    /// external balance. Zero before the first snapshot.
    #[serde(default)]
    pub opening_money: Money,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub day: u64,
    pub prices: PerGood<Money>,
    /// Per country, in country order.
    pub produced: Vec<PerGood<u64>>,
    pub exported: Vec<PerGood<u64>>,
    pub output: Vec<Money>,
    #[serde(default)]
    pub value_added: Vec<Money>,
    #[serde(default)]
    pub real_value_added: Vec<Money>,
    /// People in owned settlements when the month closed. Empty in older saves.
    #[serde(default)]
    pub population: Vec<u64>,
    /// Government treasury when the month closed. Empty in older saves, and
    /// then left out, so an older checkpoint keeps its checksum (the ground
    /// layout sidecar is bound to it).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub treasury: Vec<Money>,
}

#[allow(clippy::needless_range_loop)] // four arrays share the good index
pub(crate) fn tally(w: &mut World) {
    let prices = w.market.prices;
    for p in &w.provinces {
        let (mut used, mut real) = (0, 0);
        for i in Industry::ALL {
            let r = i.recipe_on(w.map);
            let batches = p.industry_batches(i);
            if batches == 0 {
                continue;
            }
            for &(g, q) in r.inputs {
                let tonnes = Money::from(batches * q);
                used += tonnes * prices[g];
                real += tonnes * g.base_price();
            }
        }
        for &(g, q) in crate::goods::MACHINE_TOOL_WORKSHOP.inputs {
            let quantity = Money::from(p.workshop_last_batches * q);
            used += quantity * prices[g];
            real += quantity * g.base_price();
        }
        let month = &mut w.countries[p.owner.0 as usize].month;
        month.value_added -= used;
        month.real_value_added -= real;
    }
    for c in &mut w.countries {
        for (index, fuel) in [Good::Coal, Good::NaturalGas].into_iter().enumerate() {
            let used = Money::from(c.report.power_fuel[index]);
            c.month.value_added -= used * prices[fuel];
            c.month.real_value_added -= used * fuel.base_price();
        }
        for g in 0..GOOD_COUNT {
            c.month.produced[g] += u64::from(c.report.produced[g]);
            c.month.exported[g] += u64::from(c.report.exported[g]);
            c.month.output += Money::from(c.report.produced[g]) * prices[g];
            c.month.value_added += Money::from(c.report.produced[g]) * prices[g];
            c.month.real_value_added +=
                Money::from(c.report.produced[g]) * Good::ALL[g].base_price();
        }
    }
}

pub(crate) fn snapshot(w: &mut World) {
    let snap = Snapshot {
        day: w.day,
        prices: w.market.prices,
        produced: w.countries.iter().map(|c| c.month.produced).collect(),
        exported: w.countries.iter().map(|c| c.month.exported).collect(),
        output: w.countries.iter().map(|c| c.month.output).collect(),
        value_added: w.countries.iter().map(|c| c.month.value_added).collect(),
        real_value_added: w
            .countries
            .iter()
            .map(|c| c.month.real_value_added)
            .collect(),
        population: (0..w.countries.len())
            .map(|i| w.people(CountryId(i as u16)))
            .collect(),
        treasury: w.countries.iter().map(|c| c.treasury).collect(),
    };
    for c in &mut w.countries {
        c.month = Tally {
            opening_money: c.treasury + c.industry_cash + c.household_cash,
            ..Tally::default()
        };
    }
    for co in &mut w.companies {
        co.profit_last = co.profit_month;
        co.profit_month = 0;
    }
    w.history.push(snap);
    if w.history.len() > MAX_SNAPSHOTS {
        w.history.remove(0);
    }
}

/// Output value per year over the last twelve recorded months (fewer early on).
pub fn yearly_output(w: &World, c: CountryId) -> Money {
    let months = w.history.iter().rev().take(12);
    let (sum, count) = months.fold((0, 0), |(s, n), m| {
        (s + m.output.get(c.0 as usize).copied().unwrap_or(0), n + 1)
    });
    if count == 0 { 0 } else { sum * 12 / count }
}

/// GDP from goods production per year over the last twelve recorded months.
pub fn yearly_gdp(w: &World, c: CountryId) -> Money {
    let months = w.history.iter().rev().take(12);
    let (sum, count) = months.fold((0, 0), |(s, n), m| {
        (
            s + m.value_added.get(c.0 as usize).copied().unwrap_or(0),
            n + 1,
        )
    });
    if count == 0 { 0 } else { sum * 12 / count }
}

/// Real GDP per year: value added at constant base prices over the last twelve
/// recorded months. Price changes do not move it; only quantities do.
pub fn yearly_real_gdp(w: &World, c: CountryId) -> Money {
    let months = w.history.iter().rev().take(12);
    let (sum, count) = months.fold((0, 0), |(s, n), m| {
        (
            s + m.real_value_added.get(c.0 as usize).copied().unwrap_or(0),
            n + 1,
        )
    });
    if count == 0 { 0 } else { sum * 12 / count }
}

/// One month of a chart series: twelve-month rolling annual rates (fewer months
/// early on, annualised) for a group of countries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub day: u64,
    pub real: Money,
    pub nominal: Money,
    /// People when the month closed; zero when the save predates the record.
    pub people: u64,
    /// Government treasury when the month closed; `None` before it was recorded.
    pub treasury: Option<Money>,
}

/// Rolling annual GDP for the summed members, one point per recorded month.
pub fn series(w: &World, members: &[CountryId]) -> Vec<Point> {
    let sum = |v: &Vec<Money>| -> Money {
        members
            .iter()
            .map(|c| v.get(c.0 as usize).copied().unwrap_or(0))
            .sum()
    };
    let monthly: Vec<(Money, Money)> = w
        .history
        .iter()
        .map(|m| (sum(&m.real_value_added), sum(&m.value_added)))
        .collect();
    w.history
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let window = &monthly[i.saturating_sub(11)..=i];
            let n = window.len() as Money;
            Point {
                day: m.day,
                real: window.iter().map(|x| x.0).sum::<Money>() * 12 / n,
                nominal: window.iter().map(|x| x.1).sum::<Money>() * 12 / n,
                people: members
                    .iter()
                    .map(|c| m.population.get(c.0 as usize).copied().unwrap_or(0))
                    .sum(),
                treasury: (!m.treasury.is_empty()).then(|| {
                    members
                        .iter()
                        .map(|c| m.treasury.get(c.0 as usize).copied().unwrap_or(0))
                        .sum()
                }),
            }
        })
        .collect()
}

/// Real value added of steel and tool works over the last twelve recorded months,
/// recovered from tonnes produced and the fixed recipes (each good has one maker).
pub fn yearly_heavy_industry(w: &World, c: CountryId) -> Money {
    let months: Vec<_> = w.history.iter().rev().take(12).collect();
    if months.is_empty() {
        return 0;
    }
    let mut total = 0;
    for m in &months {
        let made = m
            .produced
            .get(c.0 as usize)
            .copied()
            .unwrap_or(PerGood::splat(0));
        for i in [Industry::SteelWorks, Industry::ToolWorks] {
            let r = i.recipe_on(w.map);
            let tonnes = made[r.output.index()];
            let batches = Money::from((tonnes / u64::from(r.output_amount)) as u32);
            let used: Money = r
                .inputs
                .iter()
                .map(|&(g, q)| Money::from(q) * g.base_price())
                .sum();
            total += tonnes as Money * r.output.base_price() - batches * used;
        }
    }
    total * 12 / months.len() as Money
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A snapshot recorded before treasuries were kept must serialize exactly as
    /// it did, or the checkpoint's checksum changes and its ground layout is lost.
    #[test]
    fn an_older_snapshot_serializes_unchanged() {
        let snap = Snapshot {
            day: 30,
            prices: PerGood::splat(1),
            produced: vec![],
            exported: vec![],
            output: vec![],
            value_added: vec![],
            real_value_added: vec![],
            population: vec![],
            treasury: vec![],
        };
        let text = serde_json::to_string(&snap).unwrap();
        assert!(!text.contains("treasury"));
        let back: Snapshot = serde_json::from_str(&text).unwrap();
        assert_eq!(back, snap);
    }
}
