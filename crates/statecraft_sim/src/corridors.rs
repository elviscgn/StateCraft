//! Widening domestic freight links (Earth campaign).
//!
//! A link carries every good, both ways, within one daily capacity. On the
//! day-16,778 save a quarter of all domestic links were at least nine tenths
//! full every day, median capacity was 29 a day, and the old expansion added 2
//! a day up to 998, which no AI government ever bought. Coal stayed at inland
//! mines while its price sat at the ceiling.
//!
//! An expansion now adds a fifth of the link's capacity (at least
//! [`MIN_STEP`]). It uses one steel per unit added and a tool per two, taken from
//! either endpoint: the state's own stockpile first, then market stock, which
//! the treasury buys from firms at the market price. The treasury also pays
//! firms [`LABOUR`] a unit for the work. Steel and tools are consumed into the
//! construction ledger; no goods or money appear from nowhere.
//!
//! Each month an AI government widens its links that were busy on at least
//! [`BUSY_DAYS`] days, busiest first, spending at most a quarter of what its
//! treasury holds beyond its debt-service reserve.
use crate::*;

/// Smallest expansion, units a day.
pub const MIN_STEP: u32 = 2;
/// Expansion per step, permille of current capacity.
pub const STEP_PERMILLE: u32 = 200;
/// No link is widened beyond this many units a day.
pub const MAX_CAPACITY: u32 = 100_000;
/// Treasury payment to firms for the work, per unit a day added.
pub const LABOUR: Money = 120;
/// Days in a month a link must be nine tenths full before the AI widens it.
pub const BUSY_DAYS: u16 = 20;

/// Units a day the next expansion adds to a link of `capacity`.
pub fn step(capacity: u32) -> u32 {
    ((u64::from(capacity) * u64::from(STEP_PERMILLE) / 1_000) as u32)
        .max(MIN_STEP)
        .min(MAX_CAPACITY.saturating_sub(capacity))
}

/// Steel and tools an expansion of `units` uses.
pub fn materials(units: u32) -> [(Good, u32); 2] {
    [(Good::Steel, units), (Good::Tools, units.div_ceil(2))]
}

/// What an expansion would cost now: the endpoint that supplies the materials,
/// and the treasury payment (work plus any market stock bought).
fn quote(w: &World, actor: CountryId, link: usize) -> Result<(ProvinceId, u32, Money), String> {
    let freight = w
        .local_freight
        .as_ref()
        .ok_or("Local logistics is not enabled")?;
    let route = freight.owned_link(actor, link)?;
    let units = step(route.capacity);
    if units == 0 {
        return Err("Freight expansion limit reached".into());
    }
    let mut cheapest: Option<(ProvinceId, Money)> = None;
    for at in [route.a, route.b] {
        let Some(house) = freight.warehouse_at(at) else {
            continue;
        };
        let mut cost = Money::from(units) * LABOUR;
        let mut enough = true;
        for (g, need) in materials(units) {
            let from_stock = need.saturating_sub(house.reserve[g]);
            if from_stock > house.stock[g] {
                enough = false;
            }
            cost += Money::from(from_stock) * w.market.prices[g];
        }
        if enough && cheapest.is_none_or(|(_, c)| cost < c) {
            cheapest = Some((at, cost));
        }
    }
    let (at, cost) = cheapest.ok_or_else(|| {
        let [(_, steel), (_, tools)] = materials(units);
        format!("Expansion needs {steel} steel and {tools} tools at one end of the link")
    })?;
    Ok((at, units, cost))
}

/// Widens one of `actor`'s links, paid from its treasury. Atomic: on error
/// nothing changes. Returns units a day added.
pub(crate) fn expand(w: &mut World, actor: CountryId, link: usize) -> Result<u32, String> {
    let (at, units, cost) = quote(w, actor, link)?;
    let country = w
        .countries
        .get_mut(actor.0 as usize)
        .ok_or("Unknown country")?;
    if country.treasury < cost {
        return Err(format!(
            "Expansion needs {} in the treasury",
            crate::calibration::usd(cost)
        ));
    }
    country.treasury -= cost;
    country.industry_cash += cost;
    let freight = w.local_freight.as_mut().expect("quoted");
    let house = freight.warehouse_mut(at).expect("quoted endpoint");
    for (g, need) in materials(units) {
        let reserved = need.min(house.reserve[g]);
        house.reserve[g] -= reserved;
        house.stock[g] -= need - reserved;
        w.ledger.construction[g.index()] += u64::from(need);
    }
    freight.expand_link(link, units);
    Ok(units)
}

/// Monthly: AI governments widen their busiest links, then the busy record
/// starts over.
pub(crate) fn month(w: &mut World) {
    let Some(freight) = &w.local_freight else {
        return;
    };
    if !freight.campaign() {
        return;
    }
    let mut busy: Vec<(u16, usize, CountryId)> = freight
        .links()
        .iter()
        .enumerate()
        .filter(|(i, _)| freight.busy_days(*i) >= BUSY_DAYS && freight.link_open(*i))
        .filter_map(|(i, l)| {
            let a = freight.warehouse_at(l.a)?.owner;
            (freight.warehouse_at(l.b)?.owner == a).then_some((freight.busy_days(i), i, a))
        })
        .collect();
    busy.sort_by_key(|(days, i, _)| (std::cmp::Reverse(*days), *i));
    let mut budget: Vec<Money> = w
        .countries
        .iter()
        .map(|c| {
            if c.ai && w.local_freight.as_ref().is_some_and(|f| f.automatic(c.id)) {
                ((c.treasury - crate::debt::service_reserve(w, c.id)) / 4).max(0)
            } else {
                0
            }
        })
        .collect();
    for (_, link, owner) in busy {
        let b = &mut budget[owner.0 as usize];
        let Ok((_, _, cost)) = quote(w, owner, link) else {
            continue;
        };
        if cost <= *b && expand(w, owner, link).is_ok() {
            *b -= cost;
        }
    }
    if let Some(f) = &mut w.local_freight {
        f.clear_busy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_grow_with_the_link_and_stop_at_the_limit() {
        assert_eq!(step(0), MIN_STEP);
        assert_eq!(step(29), MIN_STEP.max(5));
        assert_eq!(step(1_141), 228);
        assert_eq!(step(MAX_CAPACITY - 1), 1);
        assert_eq!(step(MAX_CAPACITY), 0);
    }
}
