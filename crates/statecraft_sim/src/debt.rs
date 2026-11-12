//! Government bonds: treasuries borrow households' spare savings.
//!
//! A bond is a claim, not money. Selling one moves Crowns from the lending
//! households to the issuing treasury; coupons and repayment move them back.
//! No Crown is created or destroyed, so `World::total_money` is unchanged by
//! any of it. A default writes claims down: lenders lose what was promised,
//! but no money disappears, because the borrowed money was already spent.
//!
//! - **Lenders.** Only a country's own households lend to it (domestic debt).
//!   They lend at most half their savings above the cushion households keep
//!   anyway ([`crate::households::SAVINGS_DAYS`] of income) and their saved-up
//!   purchase plans.
//! - **Price.** The yearly rate is [`BASE_RATE_PERMILLE`] plus a premium that
//!   grows with debt against national income, plus [`DEFAULT_PREMIUM_PERMILLE`]
//!   for [`DEFAULT_MEMORY_DAYS`] after a default.
//! - **Service.** Each month the treasury pays coupons, then repays bonds that
//!   have matured. A treasury short of a repayment rolls it over with new bonds
//!   if households will lend; otherwise it defaults: every bond it owes is cut
//!   by [`HAIRCUT_PERMILLE`] and pushed back a full term, and households will not
//!   lend to it again for [`EXCLUSION_DAYS`].
//! - **AI.** A government borrows when much of its industry stands idle for
//!   want of buyers or when it is at war, up to [`AI_DEBT_LIMIT_PERMILLE`] of
//!   national income, and repays when the slack has gone.
//!
//! National income is households' usual daily income ([`Country::income`])
//! times 360: a record, not an account.
use crate::*;
use serde::{Deserialize, Serialize};

/// A bond's term in economic days (five years).
pub const BOND_DAYS: u64 = 1_800;
/// The yearly rate on debt-free borrowing, permille.
pub const BASE_RATE_PERMILLE: Money = 30;
/// Highest yearly rate, permille.
pub const MAX_RATE_PERMILLE: Money = 250;
/// Extra yearly rate for a recent defaulter, permille.
pub const DEFAULT_PREMIUM_PERMILLE: Money = 50;
/// How long lenders remember a default when pricing.
pub const DEFAULT_MEMORY_DAYS: u64 = 1_800;
/// How long after a default households refuse to lend at all.
pub const EXCLUSION_DAYS: u64 = 720;
/// Share of each claim lost in a default, permille.
pub const HAIRCUT_PERMILLE: Money = 500;
/// Share of spare savings households will put into bonds, permille.
pub const LEND_SHARE_PERMILLE: Money = 500;
/// AI governments stop borrowing above this much debt per national income.
pub const AI_DEBT_LIMIT_PERMILLE: Money = 600;
/// At war they go on to this.
pub const AI_WAR_DEBT_LIMIT_PERMILLE: Money = 1_000;
/// AI governments do not borrow at a yearly rate above this, permille.
pub const AI_MAX_RATE_PERMILLE: Money = 80;
/// Share of installed levels idle for want of buyers (permille) at which an AI
/// government borrows to spend.
pub const AI_SLACK_PERMILLE: u64 = 300;
/// And below which it repays.
pub const AI_REPAY_SLACK_PERMILLE: u64 = 150;
/// Most saves have no debt; bonds are capped so a checkpoint stays bounded.
pub const MAX_BONDS: usize = 16_384;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bond {
    /// The borrowing government.
    pub issuer: CountryId,
    /// Whose households hold it.
    pub holder: CountryId,
    /// What the treasury owes at maturity, in Crowns.
    pub principal: Money,
    /// Yearly coupon, permille of principal, fixed when sold.
    pub rate_permille: Money,
    pub issued: u64,
    pub matures: u64,
}

/// Everything `country`'s treasury owes.
pub fn debt(w: &World, country: CountryId) -> Money {
    w.bonds
        .iter()
        .filter(|b| b.issuer == country)
        .map(|b| b.principal)
        .sum()
}

/// Households' usual income over a year.
pub fn national_income(w: &World, country: CountryId) -> Money {
    w.countries[country.0 as usize].income.max(0) * 360
}

/// Debt per national income, permille. A country with no income record owes
/// "too much" whenever it owes anything.
pub fn debt_ratio(w: &World, country: CountryId) -> Money {
    let owed = debt(w, country);
    let income = national_income(w, country);
    if owed == 0 {
        0
    } else if income == 0 {
        Money::MAX / 2
    } else {
        owed.saturating_mul(1_000) / income
    }
}

/// The yearly rate a new bond would carry today, permille.
pub fn rate(w: &World, country: CountryId) -> Money {
    let recent_default = w.countries[country.0 as usize]
        .defaulted
        .is_some_and(|day| w.day < day + DEFAULT_MEMORY_DAYS);
    (BASE_RATE_PERMILLE
        + debt_ratio(w, country).min(10_000) / 10
        + if recent_default {
            DEFAULT_PREMIUM_PERMILLE
        } else {
            0
        })
    .min(MAX_RATE_PERMILLE)
}

/// Whether households refuse to lend after a recent default.
pub fn excluded(w: &World, country: CountryId) -> bool {
    w.countries[country.0 as usize]
        .defaulted
        .is_some_and(|day| w.day < day + EXCLUSION_DAYS)
}

/// What `country`'s households would lend it today.
pub fn lendable(w: &World, country: CountryId) -> Money {
    if excluded(w, country) {
        return 0;
    }
    let c = &w.countries[country.0 as usize];
    let plans = c.purchase_plans.iter().sum::<Money>() / 100;
    let spare = c.household_cash - c.income.max(0) * crate::households::SAVINGS_DAYS - plans;
    (spare.max(0) * LEND_SHARE_PERMILLE / 1_000).min(c.household_cash.max(0))
}

/// What a month's coupons on today's debt cost.
pub fn monthly_interest(w: &World, country: CountryId) -> Money {
    w.bonds
        .iter()
        .filter(|b| b.issuer == country)
        .map(coupon)
        .sum()
}

/// What the treasury must hold for next month's bond service: coupons and
/// whatever matures within the month. The budget pays out only cash above it.
pub fn service_reserve(w: &World, country: CountryId) -> Money {
    w.bonds
        .iter()
        .filter(|b| b.issuer == country)
        .map(|b| {
            coupon(b)
                + if b.matures <= w.day + crate::history::MONTH {
                    b.principal
                } else {
                    0
                }
        })
        .sum()
}

fn coupon(b: &Bond) -> Money {
    b.principal * b.rate_permille / 12_000
}

/// Sells `amount` of new bonds to `country`'s own households.
pub(crate) fn issue(w: &mut World, country: CountryId, amount: Money) -> Result<(), String> {
    let ci = country.0 as usize;
    if ci >= w.countries.len() {
        return Err("Unknown country".into());
    }
    if amount <= 0 {
        return Err("Borrow a positive amount".into());
    }
    if excluded(w, country) {
        return Err("Lenders refuse new bonds after a default".into());
    }
    if amount > lendable(w, country) {
        return Err("Households will not lend that much".into());
    }
    if w.bonds.len() >= MAX_BONDS {
        return Err("Too many bonds outstanding".into());
    }
    let rate_permille = rate(w, country);
    let c = &mut w.countries[ci];
    c.household_cash -= amount;
    c.treasury += amount;
    w.bonds.push(Bond {
        issuer: country,
        holder: country,
        principal: amount,
        rate_permille,
        issued: w.day,
        matures: w.day + BOND_DAYS,
    });
    Ok(())
}

/// Buys back up to `amount` of `country`'s bonds, soonest due first.
pub(crate) fn repay(w: &mut World, country: CountryId, amount: Money) -> Result<Money, String> {
    let ci = country.0 as usize;
    if ci >= w.countries.len() {
        return Err("Unknown country".into());
    }
    if amount <= 0 {
        return Err("Repay a positive amount".into());
    }
    if w.countries[ci].treasury < amount {
        return Err("The treasury cannot pay that much".into());
    }
    let mut order: Vec<usize> = (0..w.bonds.len())
        .filter(|&i| w.bonds[i].issuer == country)
        .collect();
    if order.is_empty() {
        return Err("No debt to repay".into());
    }
    order.sort_by_key(|&i| (w.bonds[i].matures, i));
    let mut left = amount;
    for i in order {
        if left == 0 {
            break;
        }
        let paid = left.min(w.bonds[i].principal);
        let holder = w.bonds[i].holder.0 as usize;
        w.bonds[i].principal -= paid;
        w.countries[ci].treasury -= paid;
        w.countries[holder].household_cash += paid;
        left -= paid;
    }
    w.bonds.retain(|b| b.principal > 0);
    Ok(amount - left)
}

/// Monthly: coupons, maturities, rollovers and defaults, then AI borrowing.
pub(crate) fn month(w: &mut World, at_war: &[bool], slack: &[u64]) {
    for ci in 0..w.countries.len() {
        service(w, CountryId(ci as u16));
    }
    for ci in 0..w.countries.len() {
        if w.countries[ci].ai {
            borrow_ai(
                w,
                CountryId(ci as u16),
                at_war.get(ci).copied().unwrap_or(false),
                slack.get(ci).copied().unwrap_or(0),
            );
        }
    }
}

fn service(w: &mut World, country: CountryId) {
    let ci = country.0 as usize;
    // Bonds sold today pay their first coupon next month.
    let interest: Money = w
        .bonds
        .iter()
        .filter(|b| b.issuer == country && b.issued < w.day)
        .map(coupon)
        .sum();
    let due: Money = w
        .bonds
        .iter()
        .filter(|b| b.issuer == country && b.matures <= w.day)
        .map(|b| b.principal)
        .sum();
    if interest + due == 0 {
        return;
    }
    // What the treasury cannot pay from cash it borrows again, before paying;
    // only a government households will no longer lend to defaults.
    let short = (interest + due - w.countries[ci].treasury).max(0);
    if short > 0 && issue(w, country, short).is_err() {
        default(w, country);
        return;
    }
    if interest > 0 {
        for b in w
            .bonds
            .iter()
            .filter(|b| b.issuer == country && b.issued < w.day)
        {
            let paid = coupon(b);
            w.countries[ci].treasury -= paid;
            w.countries[b.holder.0 as usize].household_cash += paid;
        }
    }
    for i in 0..w.bonds.len() {
        let b = &w.bonds[i];
        if b.issuer != country || b.matures > w.day {
            continue;
        }
        let (paid, holder) = (b.principal, b.holder.0 as usize);
        w.countries[ci].treasury -= paid;
        w.countries[holder].household_cash += paid;
        w.bonds[i].principal = 0;
    }
    w.bonds.retain(|b| b.principal > 0);
}

/// A government that cannot pay: every claim on it is cut and pushed back a
/// term. No money moves.
fn default(w: &mut World, country: CountryId) {
    let day = w.day;
    for b in w.bonds.iter_mut().filter(|b| b.issuer == country) {
        b.principal = b.principal * (1_000 - HAIRCUT_PERMILLE) / 1_000;
        b.matures = day + BOND_DAYS;
    }
    w.bonds.retain(|b| b.principal > 0);
    w.countries[country.0 as usize].defaulted = Some(day);
    let name = w.countries[country.0 as usize].name.clone();
    crate::geopolitics::news(w, format!("{name} defaults on its bonds"));
}

fn borrow_ai(w: &mut World, country: CountryId, at_war: bool, slack: u64) {
    let ci = country.0 as usize;
    let limit = if at_war {
        AI_WAR_DEBT_LIMIT_PERMILLE
    } else {
        AI_DEBT_LIMIT_PERMILLE
    };
    let income = national_income(w, country);
    let owed = debt(w, country);
    // Borrowing only to pay the money out again as transfers raised no output
    // in five-year tests, so slack alone is not yet a reason to borrow.
    let _ = slack;
    if at_war && rate(w, country) <= AI_MAX_RATE_PERMILLE && income > 0 {
        let room = income * limit / 1_000 - owed;
        // At most a month of national income at a time.
        let amount = room.min(lendable(w, country)).min(income / 12);
        if amount > 0 {
            let _ = issue(w, country, amount);
        }
    } else if owed > 0 && !at_war && slack < AI_REPAY_SLACK_PERMILLE {
        // Keep three months of coupons in hand, then repay from a quarter of
        // the rest.
        let keep = monthly_interest(w, country) * 3;
        let amount = ((w.countries[ci].treasury - keep) / 4).min(owed);
        if amount > 0 {
            let _ = repay(w, country, amount);
        }
    }
}

/// Bonds name real countries and owe positive amounts.
pub(crate) fn validate(w: &World) -> Result<(), String> {
    let n = w.countries.len();
    if w.bonds.len() > MAX_BONDS {
        return Err("too many bonds".into());
    }
    for b in &w.bonds {
        if b.issuer.0 as usize >= n
            || b.holder.0 as usize >= n
            || b.principal <= 0
            || !(0..=MAX_RATE_PERMILLE).contains(&b.rate_permille)
            || b.matures < b.issued
        {
            return Err("bond".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An Earth world whose first country's households hold spare savings.
    fn lender() -> (World, CountryId) {
        let mut w = crate::earth_world();
        let c = CountryId(0);
        let country = &mut w.countries[0];
        country.income = 1_000;
        country.household_cash = 1_000 * crate::households::SAVINGS_DAYS + 200_000;
        country.purchase_plans = PerGood::splat(0);
        country.treasury = 0;
        (w, c)
    }

    #[test]
    fn selling_and_repaying_bonds_moves_money_and_creates_none() {
        let (mut w, c) = lender();
        let money = w.total_money();
        assert_eq!(
            lendable(&w, c),
            100_000,
            "half the savings above the cushion"
        );
        assert!(issue(&mut w, c, 100_001).is_err());
        issue(&mut w, c, 80_000).unwrap();
        assert_eq!(w.countries[0].treasury, 80_000);
        assert_eq!(debt(&w, c), 80_000);
        assert_eq!(w.total_money(), money);
        assert_eq!(repay(&mut w, c, 30_000).unwrap(), 30_000);
        assert_eq!(debt(&w, c), 50_000);
        assert_eq!(w.countries[0].treasury, 50_000);
        assert_eq!(w.total_money(), money);
        persistence::validate(&w).unwrap();
    }

    #[test]
    fn coupons_reach_the_lenders_and_rates_rise_with_debt() {
        let (mut w, c) = lender();
        let cheap = rate(&w, c);
        assert_eq!(cheap, BASE_RATE_PERMILLE);
        issue(&mut w, c, 72_000).unwrap();
        // 72,000 against 360,000 of yearly income: 20% adds two points.
        assert_eq!(rate(&w, c), BASE_RATE_PERMILLE + 20);
        w.day += crate::history::MONTH;
        w.countries[0].treasury += 10_000;
        let money = w.total_money();
        let households = w.countries[0].household_cash;
        month(&mut w, &[false; 64], &[0; 64]);
        let coupon = 72_000 * BASE_RATE_PERMILLE / 12_000;
        assert_eq!(w.countries[0].household_cash, households + coupon);
        assert_eq!(w.total_money(), money);
        assert!(w.countries[0].defaulted.is_none());
    }

    #[test]
    fn a_government_nobody_will_lend_to_defaults_and_is_shut_out() {
        let (mut w, c) = lender();
        issue(&mut w, c, 100_000).unwrap();
        // The money is spent and households have nothing more to lend.
        w.countries[0].treasury = 0;
        w.countries[0].household_cash = 0;
        let money = w.total_money();
        w.day += crate::history::MONTH;
        month(&mut w, &[false; 64], &[0; 64]);
        assert_eq!(w.countries[0].defaulted, Some(w.day));
        assert_eq!(debt(&w, c), 100_000 * (1_000 - HAIRCUT_PERMILLE) / 1_000);
        assert_eq!(w.total_money(), money, "a default moves no money");
        w.countries[0].household_cash = 10_000_000;
        assert!(excluded(&w, c));
        assert!(issue(&mut w, c, 1_000).is_err());
        assert!(rate(&w, c) >= BASE_RATE_PERMILLE + DEFAULT_PREMIUM_PERMILLE);
        w.day += EXCLUSION_DAYS;
        assert!(issue(&mut w, c, 1_000).is_ok(), "lenders return in time");
    }

    #[test]
    fn a_short_treasury_rolls_over_before_it_defaults() {
        let (mut w, c) = lender();
        issue(&mut w, c, 50_000).unwrap();
        w.countries[0].treasury = 0;
        w.day += BOND_DAYS;
        month(&mut w, &[false; 64], &[0; 64]);
        assert!(w.countries[0].defaulted.is_none());
        assert_eq!(debt(&w, c), 50_000 + 50_000 * BASE_RATE_PERMILLE / 12_000);
        assert!(w.bonds.iter().all(|b| b.matures > w.day));
    }

    #[test]
    fn the_budget_holds_back_next_months_bond_service() {
        let (mut w, c) = lender();
        issue(&mut w, c, 60_000).unwrap();
        assert_eq!(service_reserve(&w, c), 60_000 * BASE_RATE_PERMILLE / 12_000);
        w.day += BOND_DAYS - 10;
        assert!(service_reserve(&w, c) > 60_000, "maturing principal too");
    }

    #[test]
    fn ai_governments_borrow_at_war_within_their_limit() {
        let (mut w, c) = lender();
        w.countries[0].ai = true;
        w.countries[0].household_cash = 1_000 * crate::households::SAVINGS_DAYS + 10_000_000;
        let n = w.countries.len();
        let idle = vec![0; n];
        let mut war = vec![false; n];
        month(&mut w, &war, &idle);
        assert_eq!(debt(&w, c), 0, "no war, no borrowing");
        war[0] = true;
        for _ in 0..40 {
            w.day += crate::history::MONTH;
            w.countries[0].treasury += 1_000_000;
            month(&mut w, &war, &idle);
        }
        assert!(debt(&w, c) > 0);
        assert!(debt(&w, c) <= national_income(&w, c) * AI_WAR_DEBT_LIMIT_PERMILLE / 1_000);
    }
}
