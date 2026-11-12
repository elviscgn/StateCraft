//! Integer quotes with saved fractional changes: small orders cannot force a Crown jump.
use crate::{Good, Market};
pub const SCALE: i64 = 1_000_000;
/// The highest a price can go, as a multiple of its normal price.
pub const CEILING: i64 = 10;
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

pub(crate) fn discover(market: &mut Market, good: Good) {
    let demand = i64::from(market.demand[good]);
    let supply = i64::from(market.supply[good]);
    let pressure = if demand + supply == 0 {
        0
    } else {
        (demand - supply) * SCALE / (demand + supply)
    };
    let filtered = (market.quote_pressure[good] * 7 + pressure) / 8;
    market.quote_pressure[good] = filtered;
    // No orders means no price discovery. A market balanced over the filter's
    // eight days also clears unearned momentum rather than spending a residue on
    // a later jump. One balanced day inside a long shortage does not: clearing
    // then threw away a cheap good's progress, so coal stayed at 1 Crown while
    // buyers wanted four times what sellers offered.
    let deadband = SCALE / 20;
    if demand + supply == 0 || pressure.abs() <= deadband {
        if demand + supply == 0 || filtered.abs() <= deadband {
            market.quote_remainder[good] = 0;
        }
        return;
    }
    // Up to about 3% of the quote per economic day, in proportion to how one-sided
    // the (eight-day filtered) orders are. At the old 0.5% a market with almost
    // no sellers took months to make idle works profitable again. The filter
    // keeps one odd day from moving it, and opposite orders must reverse the
    // filtered pressure before the quote moves back.
    // A quote far below its normal price moves at the normal price's pace:
    // whole-Crown quotes near the floor would otherwise take months per Crown.
    // At least about a tenth of a Crown a day under full pressure, so a 1-Crown
    // good in short supply (coal at 1 while buyers wanted three times the offer)
    // does not need two months per Crown.
    let pace = market.prices[good].max(good.base_price()).max(MIN_PACE);
    let adjustment = if filtered.signum() == pressure.signum() {
        pace * filtered / DAILY_DIVISOR
    } else {
        0
    };
    let accumulated = market.quote_remainder[good] + adjustment;
    let next = market.prices[good] + accumulated / SCALE;
    let bounded = next.clamp((good.base_price() / 4).max(1), good.base_price() * CEILING);
    market.prices[good] = bounded;
    market.quote_remainder[good] = if next == bounded {
        accumulated % SCALE
    } else {
        0
    };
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
        discover(&mut m, g);
        assert_eq!(m.prices[g], 2);
        for _ in 0..30 {
            discover(&mut m, g);
        }
        assert!(m.prices[g] > 2, "sustained scarcity moves the quote");
    }
    #[test]
    fn scarce_goods_can_reach_ten_times_normal_and_no_further() {
        let mut m = small_world().market;
        let g = Good::Steel;
        m.demand[g] = 100;
        m.supply[g] = 0;
        for _ in 0..4_000 {
            discover(&mut m, g);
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
            discover(&mut m, g);
        }
        assert!((m.prices[g] - initial).abs() <= 1);
        m.demand[g] = 0;
        m.supply[g] = 0;
        let price = m.prices[g];
        for _ in 0..100 {
            discover(&mut m, g);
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
            discover(&mut m, g);
            // 3% of the quote, plus the whole Crown its saved remainder can add.
            assert!(m.prices[g] <= last + last * 3 / 100 + 1);
            last = m.prices[g];
        }
        // Six weeks of almost no sellers at least doubles the quote.
        assert!(m.prices[g] >= start * 2, "{} from {start}", m.prices[g]);
    }
}
