//! Integer quotes with saved fractional changes: small orders cannot force a Crown jump.
use crate::{Good, Market, Money, PerGood};
pub const SCALE: i64 = 1_000_000;
/// The highest a price can go, as a multiple of its normal price. Ten times
/// let coal, crude oil and gas sit at the ceiling for years while steel works
/// lost money on their fuel; four times still pays any works in a shortage.
pub const CEILING: i64 = 4;
/// Saves from before the ceiling came down hold quotes up to ten times
/// normal; they load, and the first day's discovery brings them under it.
pub const SAVED_CEILING: i64 = 10;
/// A quote moves at most about 3% of itself a day. Tried on a day-15,000 Earth
/// save: 0.5% left every blast furnace idle for years; 10% made car and crude
/// iron quotes swing two- to three-fold every few weeks; 3% cleared the crude
/// iron shortage in about a month and kept quotes steady.
pub const DAILY_DIVISOR: i64 = 33;
/// The smallest quote the daily pace is worked out from.
pub const MIN_PACE: i64 = 4;
pub(crate) fn is_zero(values: &crate::PerGood<i64>) -> bool {
    values.iter().all(|q| *q == 0)
}

/// Margin over unit cost that a settled quote drifts toward, permille.
pub const COST_MARGIN_PERMILLE: i64 = 100;
/// A settled quote closes this fraction (1/n) of its gap to cost each day.
pub const REVERT_DAYS: i64 = 30;

/// What one unit of each good costs to make at one set of quotes: its recipe
/// inputs plus the crew's pay at `unit_labour_cost` (a wage level, permille of
/// base, at neutral productivity). Worked out once a day before any quote
/// moves, so the order in which goods are visited cannot change a reference.
/// A reference for quotes only; no money moves. Power and capital are left out.
pub(crate) fn unit_costs(
    prices: &PerGood<Money>,
    map: crate::MapKind,
    unit_labour_cost: u32,
) -> PerGood<Money> {
    let mut costs = PerGood::splat(0);
    for g in Good::ALL {
        let r = crate::Industry(g).recipe_on(map);
        let out = Money::from(r.output_amount.max(1));
        let inputs: Money = r
            .inputs
            .iter()
            .map(|&(i, q)| Money::from(q) * prices[i])
            .sum();
        let pay = crate::economy::batch_pay(r.workers, 1_000, unit_labour_cost);
        costs[g] = (inputs + pay + out - 1) / out;
    }
    costs
}

/// Moves one quote from the day's order pressure. With a unit `cost` (Earth), a
/// quote whose orders have been balanced over the filter, or that has no orders
/// at all, drifts toward that cost plus [`COST_MARGIN_PERMILLE`] instead of
/// freezing wherever trading stopped: coal sat at its ceiling for years once its
/// orders balanced, and a good nobody traded kept ten times its normal price.
/// One-sided orders move it exactly as before, within the same bounds. Without
/// a cost (prototype maps) settled quotes stay put.
///
/// A floor at unit cost was tried and rejected: over five years on a
/// day-16,778 save it halved the goods pinned at the floor but cut real output
/// by 13.6%, because households with fixed budgets bought fewer of the goods it
/// made dearer and gluts could no longer clear below cost.
pub(crate) fn discover(market: &mut Market, good: Good, cost: Option<Money>) {
    let base = good.base_price();
    let (floor, ceiling) = ((base / 4).max(1), base * CEILING);
    let price = market.prices[good];
    let demand = i64::from(market.demand[good]);
    let supply = i64::from(market.supply[good]);
    let pressure = if demand + supply == 0 {
        0
    } else {
        (demand - supply) * SCALE / (demand + supply)
    };
    let filtered = (market.quote_pressure[good] * 7 + pressure) / 8;
    market.quote_pressure[good] = filtered;
    // No orders means no price discovery from orders. A market balanced over the
    // filter's eight days also clears unearned momentum rather than spending a
    // residue on a later jump. One balanced day inside a long shortage does not:
    // clearing then threw away a cheap good's progress, so coal stayed at 1 Crown
    // while buyers wanted four times what sellers offered.
    let deadband = SCALE / 20;
    let (next, remainder) = if demand + supply == 0 || pressure.abs() <= deadband {
        let settled = demand + supply == 0 || filtered.abs() <= deadband;
        match cost {
            Some(cost) if settled => {
                let target = (cost * (1_000 + COST_MARGIN_PERMILLE) / 1_000).clamp(floor, ceiling);
                let accumulated =
                    market.quote_remainder[good] + (target - price) * SCALE / REVERT_DAYS;
                (price + accumulated / SCALE, accumulated % SCALE)
            }
            _ if settled => (price, 0),
            _ => (price, market.quote_remainder[good]),
        }
    } else {
        // Up to about 3% of the quote per economic day, in proportion to how
        // one-sided the (eight-day filtered) orders are. At the old 0.5% a market
        // with almost no sellers took months to make idle works profitable again.
        // The filter keeps one odd day from moving it, and opposite orders must
        // reverse the filtered pressure before the quote moves back.
        // A quote far below its normal price moves at the normal price's pace:
        // whole-Crown quotes near the floor would otherwise take months per Crown.
        // At least about a tenth of a Crown a day under full pressure, so a 1-Crown
        // good in short supply (coal at 1 while buyers wanted three times the offer)
        // does not need two months per Crown.
        let pace = price.max(base).max(MIN_PACE);
        let adjustment = if filtered.signum() == pressure.signum() {
            pace * filtered / DAILY_DIVISOR
        } else {
            0
        };
        let accumulated = market.quote_remainder[good] + adjustment;
        (price + accumulated / SCALE, accumulated % SCALE)
    };
    let bounded = next.clamp(floor, ceiling);
    market.prices[good] = bounded;
    market.quote_remainder[good] = if next == bounded { remainder } else { 0 };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::small_world;
    #[test]
    fn cheap_quotes_accumulate_instead_of_doubling_each_day() {
        let mut m = small_world().market;
        let g = Good::IronOre;
        m.prices[g] = 2;
        m.demand[g] = 100;
        m.supply[g] = 0;
        // One day of orders moves the filtered pressure only an eighth of the way.
        discover(&mut m, g, None);
        assert_eq!(m.prices[g], 2);
        for _ in 0..30 {
            discover(&mut m, g, None);
        }
        assert!(m.prices[g] > 2, "sustained scarcity moves the quote");
    }
    #[test]
    fn a_glut_still_takes_a_quote_to_its_floor_whatever_it_costs() {
        let mut m = small_world().market;
        let g = Good::Steel;
        let base = g.base_price();
        // Sellers offer far more than buyers want: cost does not hold it up.
        m.demand[g] = 1;
        m.supply[g] = 1_000;
        for _ in 0..400 {
            discover(&mut m, g, Some(base * 3));
        }
        assert_eq!(m.prices[g], (base / 4).max(1));
    }
    #[test]
    fn a_quote_without_orders_drifts_to_cost_instead_of_freezing() {
        let mut m = small_world().market;
        let g = Good::Steel;
        let base = g.base_price();
        m.prices[g] = base * CEILING;
        m.demand[g] = 0;
        m.supply[g] = 0;
        for _ in 0..365 {
            discover(&mut m, g, Some(base));
        }
        let target = base * (1_000 + COST_MARGIN_PERMILLE) / 1_000;
        assert!(
            (m.prices[g] - target).abs() <= 1,
            "{} vs {target}",
            m.prices[g]
        );
        // Without a cost (prototype maps) it stays where trading stopped.
        m.prices[g] = base * CEILING;
        for _ in 0..365 {
            discover(&mut m, g, None);
        }
        assert_eq!(m.prices[g], base * CEILING);
    }
    #[test]
    fn balanced_orders_settle_toward_cost_but_one_sided_orders_still_rule() {
        let mut m = small_world().market;
        let g = Good::Steel;
        let base = g.base_price();
        m.prices[g] = base * 4;
        // Within the 5% deadband every day: settles toward cost.
        m.demand[g] = 1_000;
        m.supply[g] = 1_020;
        for _ in 0..365 {
            discover(&mut m, g, Some(base));
        }
        assert!(m.prices[g] <= base * 12 / 10, "{}", m.prices[g]);
        // A lasting shortage still raises it above cost.
        m.supply[g] = 0;
        for _ in 0..90 {
            discover(&mut m, g, Some(base));
        }
        assert!(m.prices[g] >= base * 2, "{}", m.prices[g]);
    }
    #[test]
    fn unit_costs_follow_recipe_inputs_and_pay() {
        let mut prices = *crate::goods::base_prices();
        let g = Good::Steel;
        let r = crate::Industry(g).recipe_on(crate::MapKind::Earth);
        let out = Money::from(r.output_amount);
        let inputs: Money = r
            .inputs
            .iter()
            .map(|&(i, q)| Money::from(q) * prices[i])
            .sum();
        let before = unit_costs(&prices, crate::MapKind::Earth, 1_000)[g];
        assert!(before * out >= inputs, "covers its inputs");
        for &(i, _) in r.inputs {
            prices[i] *= 2;
        }
        let after = unit_costs(&prices, crate::MapKind::Earth, 1_000)[g];
        assert!(
            ((after - before) - inputs / out).abs() <= 1,
            "dearer inputs raise the cost by exactly their extra cost per unit"
        );
        // Dearer labour raises it too.
        assert!(unit_costs(&prices, crate::MapKind::Earth, 40_000)[g] > after);
    }
    #[test]
    fn scarce_goods_can_reach_the_ceiling_and_no_further() {
        let mut m = small_world().market;
        let g = Good::Steel;
        m.demand[g] = 100;
        m.supply[g] = 0;
        for _ in 0..4_000 {
            discover(&mut m, g, None);
        }
        assert_eq!(m.prices[g], g.base_price() * CEILING);
    }
    #[test]
    fn alternating_orders_do_not_flip_quotes_and_no_orders_do_not_drift() {
        let mut m = small_world().market;
        let g = Good::IronOre;
        let initial = m.prices[g];
        for day in 0..600 {
            m.demand[g] = if day % 2 == 0 { 100 } else { 0 };
            m.supply[g] = 100 - m.demand[g];
            discover(&mut m, g, None);
        }
        assert!((m.prices[g] - initial).abs() <= 1);
        m.demand[g] = 0;
        m.supply[g] = 0;
        let price = m.prices[g];
        for _ in 0..100 {
            discover(&mut m, g, None);
        }
        assert_eq!(m.prices[g], price);
        assert_eq!(m.quote_remainder[g], 0);
    }
    #[test]
    fn a_shortage_clears_in_weeks_not_months_and_moves_at_most_3_percent_a_day() {
        let mut m = small_world().market;
        let g = Good::CrudeIron;
        let start = m.prices[g];
        m.demand[g] = 100_000;
        m.supply[g] = 0;
        let mut last = start;
        for _ in 0..45 {
            discover(&mut m, g, None);
            // 3% of the quote, plus the whole Crown its saved remainder can add.
            assert!(m.prices[g] <= last + last * 3 / 100 + 1);
            last = m.prices[g];
        }
        // Six weeks of almost no sellers at least doubles the quote.
        assert!(m.prices[g] >= start * 2, "{} from {start}", m.prices[g]);
    }
}
