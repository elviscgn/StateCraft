//! Integer quotes with saved fractional changes: small orders cannot force a Crown jump.
use crate::{Good, Market};
pub const SCALE: i64 = 1_000_000;
/// The highest a price can go, as a multiple of its normal price.
pub const CEILING: i64 = 10;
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
    // No orders means no price discovery. Balanced/near-balanced markets also
    // clear unearned momentum rather than spending a residue on a later jump.
    if (demand + supply == 0) || pressure.abs() <= SCALE / 20 {
        market.quote_remainder[good] = 0;
        return;
    }
    // At most 0.5% of the quote per economic day under sustained one-sided orders.
    // Opposite orders must reverse filtered pressure before moving the quote.
    let adjustment = if filtered.signum() == pressure.signum() {
        market.prices[good] * filtered / 200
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
        for _ in 0..30 {
            discover(&mut m, g);
        }
        assert_eq!(m.prices[g], 2);
        for _ in 0..120 {
            discover(&mut m, g);
        }
        assert!(m.prices[g] > 2, "sustained scarcity still moves the quote");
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
}
