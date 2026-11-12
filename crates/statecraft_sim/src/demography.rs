//! Births, deaths and hunger: settlements grow once a year (Earth campaign).
//!
//! Each year a settlement's population changes by its country's birth rate
//! minus its death rate, in permille:
//!
//! - **Births** fall as health rises, as they do with development: about 33 a
//!   year per thousand where health is poorest (0.30) and about 10 where it is
//!   best (0.88).
//! - **Deaths** fall with health too, from about 19 to about 7.
//! - **Hunger** adds deaths: the share of the year's bread need households could
//!   not buy beyond [`HUNGER_GRACE_PERMILLE`], times [`FAMINE_PERMILLE`].
//!
//! Poor countries with improving health grow fastest (about 1.4% a year) and
//! rich ones slowest (about 0.25%). People are residents of
//! [`crate::development::PEOPLE_PER_RESIDENT`]; nobody migrates. Nothing here
//! moves money or goods. More residents need more food and other necessities
//! and can staff more services; their income still comes only from real work
//! and transfers.
use crate::*;

/// Days between population updates.
pub const YEAR: u64 = 360;
/// Yearly births per thousand at zero health.
pub const BIRTHS_AT_ZERO_HEALTH: i64 = 45;
/// Fewer births per thousand at full health.
pub const BIRTHS_HEALTH_DROP: i64 = 40;
/// Yearly deaths per thousand at zero health.
pub const DEATHS_AT_ZERO_HEALTH: i64 = 25;
/// Fewer deaths per thousand at full health.
pub const DEATHS_HEALTH_DROP: i64 = 20;
/// Extra deaths per thousand if no one could eat for a whole year.
pub const FAMINE_PERMILLE: i64 = 100;
/// Share of the year's food need (permille) households can go without by
/// eating less, before anyone dies of it.
pub const HUNGER_GRACE_PERMILLE: i64 = 100;

/// A country's natural yearly change, permille, before hunger. Health is
/// [`crate::society::PPM`]-scaled; inactive societies count as half health.
pub fn natural_permille(c: &Country) -> i64 {
    let ppm = i64::from(crate::society::PPM);
    let health = if c.society.active {
        i64::from(c.society.health).min(ppm)
    } else {
        ppm / 2
    };
    let births = BIRTHS_AT_ZERO_HEALTH * ppm - BIRTHS_HEALTH_DROP * health;
    let deaths = DEATHS_AT_ZERO_HEALTH * ppm - DEATHS_HEALTH_DROP * health;
    (births - deaths) / ppm
}

/// The yearly change, permille, including deaths from the year's hunger.
pub fn yearly_permille(c: &Country, residents: u32) -> i64 {
    // Daily food is one unit per hundred residents.
    let need = i64::from(residents.div_ceil(100)) * YEAR as i64;
    let hunger = if need == 0 {
        0
    } else {
        let short = (c.unfed.min(need as u64) as i64) * 1_000 / need;
        (short - HUNGER_GRACE_PERMILLE).max(0) * FAMINE_PERMILLE / (1_000 - HUNGER_GRACE_PERMILLE)
    };
    natural_permille(c) - hunger
}

/// Once a year: every settlement changes by its owner's yearly rate, rounded
/// to the nearest resident, and the year's hunger record is cleared.
pub(crate) fn year(w: &mut World) {
    let n = w.countries.len();
    let mut residents = vec![0_u32; n];
    for s in &w.settlements {
        residents[w.provinces[s.province.0 as usize].owner.0 as usize] += s.population;
    }
    let rates: Vec<i64> = w
        .countries
        .iter()
        .zip(&residents)
        .map(|(c, r)| yearly_permille(c, *r))
        .collect();
    let total: u64 = residents.iter().map(|r| u64::from(*r)).sum();
    // Stay inside the checkpoint's population bound.
    let room = 3_900_000_000_u64.saturating_sub(total);
    let mut added = 0_u64;
    for s in &mut w.settlements {
        let rate = rates[w.provinces[s.province.0 as usize].owner.0 as usize];
        let people = i64::from(s.population);
        let change = (people * rate + rate.signum() * 500) / 1_000;
        let change = if change > 0 {
            let allowed = (change as u64).min(room - added);
            added += allowed;
            allowed as i64
        } else {
            change
        };
        s.population = (people + change).clamp(1, 10_000_000) as u32;
    }
    for c in &mut w.countries {
        c.unfed = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthy_rich_countries_grow_slowly_and_poor_ones_faster() {
        let mut c = crate::earth_world().countries[0].clone();
        c.society.active = true;
        c.society.health = 300_000;
        let poor = natural_permille(&c);
        c.society.health = 880_000;
        let rich = natural_permille(&c);
        assert!((12..=16).contains(&poor), "{poor}");
        assert!((1..=4).contains(&rich), "{rich}");
    }

    #[test]
    fn hunger_kills_and_a_year_moves_every_settlement() {
        let mut w = crate::earth_world();
        let c = w.countries[0].id;
        let before: u64 = w
            .settlements
            .iter()
            .filter(|s| w.provinces[s.province.0 as usize].owner == c)
            .map(|s| u64::from(s.population))
            .sum();
        let money = w.total_money();
        let fed = yearly_permille(&w.countries[0], before as u32);
        w.countries[0].unfed = before.div_ceil(100) * YEAR;
        let starving = yearly_permille(&w.countries[0], before as u32);
        assert_eq!(fed - starving, FAMINE_PERMILLE);
        // Going a little short only means eating less.
        w.countries[0].unfed = before.div_ceil(100) * YEAR / 20;
        assert_eq!(yearly_permille(&w.countries[0], before as u32), fed);
        w.countries[0].unfed = 0;
        year(&mut w);
        let after: u64 = w
            .settlements
            .iter()
            .filter(|s| w.provinces[s.province.0 as usize].owner == c)
            .map(|s| u64::from(s.population))
            .sum();
        let expected = before as i64 * fed / 1_000;
        assert!(
            (after as i64 - before as i64 - expected).abs() <= w.settlements.len() as i64,
            "{before} -> {after}, expected about {expected}"
        );
        assert_eq!(w.total_money(), money);
        persistence::validate(&w).unwrap();
    }
}
