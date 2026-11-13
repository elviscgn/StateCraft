//! Private credit: business loans and household credit (Earth campaign).
//!
//! Like government bonds ([`crate::debt`]), a loan is a claim, not money. The
//! lender's Crowns go to the borrower; interest and repayments go back. No
//! Crown is created or destroyed, so `World::total_money` never changes, and a
//! default writes claims down without moving money.
//!
//! - **Business loans.** A country's firms borrow its households' spare savings
//!   (the same pool bonds draw on, [`crate::debt::lendable`]) to fund a project
//!   that already passes the private investment test but costs more than the
//!   cash they hold above their working reserve. Five-year term, repaid in equal
//!   monthly instalments with interest.
//! - **Household credit.** Households whose cash has fallen below their savings
//!   cushion ([`crate::households::SAVINGS_DAYS`] of income) borrow firms' spare
//!   cash: half of what they hold beyond [`FIRM_CUSHION_DAYS`] of wages. One-year
//!   term, monthly instalments. This smooths spending after a fall in income; it
//!   does not raise it for long, since repayments come out of later budgets.
//! - **Limits and price.** Each kind of debt is capped at [`LIMIT_PERMILLE`] of
//!   national income. The yearly rate is the bond base rate, plus a premium for
//!   the kind of borrower, plus a point for every 10% of that kind's debt to
//!   income, plus [`crate::debt::DEFAULT_PREMIUM_PERMILLE`] after a default.
//!   Nobody borrows above [`MAX_BORROWING_RATE_PERMILLE`].
//! - **Service.** Each month borrowers pay interest and an instalment. A
//!   borrower short of cash borrows the gap again if lenders will lend;
//!   otherwise that kind of borrower defaults: every such loan in the country
//!   loses [`crate::debt::HAIRCUT_PERMILLE`], is pushed back a full term, and
//!   lenders refuse it new loans for [`crate::debt::EXCLUSION_DAYS`].
use crate::*;
use serde::{Deserialize, Serialize};

/// Who borrows, and so who lends: firms borrow from households, households
/// from firms. Both sides are in the same country.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LoanKind {
    Business,
    Household,
}

impl LoanKind {
    pub const ALL: [Self; 2] = [Self::Business, Self::Household];
    /// Loan term in economic days.
    pub fn term(self) -> u64 {
        match self {
            Self::Business => BUSINESS_DAYS,
            Self::Household => HOUSEHOLD_DAYS,
        }
    }
    /// Yearly premium over the bond base rate, permille.
    pub fn premium(self) -> Money {
        match self {
            Self::Business => 20,
            Self::Household => 40,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Business => "Business loans",
            Self::Household => "Household credit",
        }
    }
}

/// Business loan term (five years).
pub const BUSINESS_DAYS: u64 = 1_800;
/// Household credit term (one year).
pub const HOUSEHOLD_DAYS: u64 = 360;
/// Each kind of private debt is capped at this share of national income.
pub const LIMIT_PERMILLE: Money = 250;
/// Borrowers do not take new loans above this yearly rate.
pub const MAX_BORROWING_RATE_PERMILLE: Money = 120;
/// Days of wages firms keep before lending to households.
pub const FIRM_CUSHION_DAYS: Money = 60;
/// Share of spare firm cash lent to households, permille.
pub const FIRM_LEND_SHARE_PERMILLE: Money = 500;
/// Smallest new loan, Crowns.
pub const MIN_LOAN: Money = 100;
/// Loans are capped so a checkpoint stays bounded.
pub const MAX_LOANS: usize = 16_384;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loan {
    pub kind: LoanKind,
    pub country: CountryId,
    /// What is still owed, Crowns.
    pub principal: Money,
    /// Principal repaid each month.
    pub instalment: Money,
    /// Yearly interest, permille of principal, fixed when lent.
    pub rate_permille: Money,
    pub issued: u64,
    pub matures: u64,
}

/// When a country's firms or households last defaulted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreditDefault {
    pub country: CountryId,
    pub kind: LoanKind,
    pub day: u64,
}

/// What `country`'s firms or households owe.
pub fn owed(w: &World, country: CountryId, kind: LoanKind) -> Money {
    w.loans
        .iter()
        .filter(|l| l.country == country && l.kind == kind)
        .map(|l| l.principal)
        .sum()
}

fn last_default(w: &World, country: CountryId, kind: LoanKind) -> Option<u64> {
    w.credit_defaults
        .iter()
        .filter(|d| d.country == country && d.kind == kind)
        .map(|d| d.day)
        .max()
}

/// Whether lenders refuse new loans after a recent default.
pub fn excluded(w: &World, country: CountryId, kind: LoanKind) -> bool {
    last_default(w, country, kind).is_some_and(|d| w.day < d + crate::debt::EXCLUSION_DAYS)
}

/// The yearly rate a new loan would carry today, permille.
pub fn rate(w: &World, country: CountryId, kind: LoanKind) -> Money {
    let income = crate::debt::national_income(w, country);
    let debt = owed(w, country, kind);
    let ratio = if debt == 0 {
        0
    } else if income == 0 {
        10_000
    } else {
        (debt.saturating_mul(1_000) / income).min(10_000)
    };
    let recent = last_default(w, country, kind)
        .is_some_and(|d| w.day < d + crate::debt::DEFAULT_MEMORY_DAYS);
    (crate::debt::BASE_RATE_PERMILLE
        + kind.premium()
        + ratio / 10
        + if recent {
            crate::debt::DEFAULT_PREMIUM_PERMILLE
        } else {
            0
        })
    .min(crate::debt::MAX_RATE_PERMILLE)
}

/// What lenders would put up today, before limits.
pub fn lendable(w: &World, country: CountryId, kind: LoanKind) -> Money {
    if excluded(w, country, kind) {
        return 0;
    }
    match kind {
        LoanKind::Business => crate::debt::lendable(w, country),
        LoanKind::Household => {
            let c = &w.countries[country.0 as usize];
            let spare = c.industry_cash - c.report.wages.max(0) * FIRM_CUSHION_DAYS;
            spare.max(0) * FIRM_LEND_SHARE_PERMILLE / 1_000
        }
    }
}

/// What a borrower may take as a new loan today: what lenders offer, within
/// the debt limit, and nothing at a rate borrowers refuse.
pub fn room(w: &World, country: CountryId, kind: LoanKind) -> Money {
    if rate(w, country, kind) > MAX_BORROWING_RATE_PERMILLE {
        return 0;
    }
    let cap = crate::debt::national_income(w, country) * LIMIT_PERMILLE / 1_000;
    lendable(w, country, kind)
        .min(cap - owed(w, country, kind))
        .max(0)
}

/// The borrower's and lender's accounts.
fn accounts(c: &mut Country, kind: LoanKind) -> (&mut Money, &mut Money) {
    match kind {
        LoanKind::Business => (&mut c.industry_cash, &mut c.household_cash),
        LoanKind::Household => (&mut c.household_cash, &mut c.industry_cash),
    }
}

/// Lends `amount` now, if lenders will lend it (limits are the caller's
/// choice: [`room`] for new borrowing, [`lendable`] for a rollover). A loan
/// taken in the same month joins the month's existing loan.
pub(crate) fn borrow(
    w: &mut World,
    country: CountryId,
    kind: LoanKind,
    amount: Money,
) -> Result<(), String> {
    if country.0 as usize >= w.countries.len() {
        return Err("Unknown country".into());
    }
    if amount <= 0 {
        return Err("Borrow a positive amount".into());
    }
    if amount > lendable(w, country, kind) {
        return Err("Lenders will not lend that much".into());
    }
    let rate_permille = rate(w, country, kind);
    let (day, term) = (w.day, kind.term());
    let recent = w.loans.iter().rposition(|l| {
        l.kind == kind && l.country == country && l.issued + crate::history::MONTH > day
    });
    if recent.is_none() && w.loans.len() >= MAX_LOANS {
        return Err("Too many loans outstanding".into());
    }
    let (debtor, lender) = accounts(&mut w.countries[country.0 as usize], kind);
    *lender -= amount;
    *debtor += amount;
    match recent {
        Some(i) => {
            let l = &mut w.loans[i];
            let total = l.principal + amount;
            l.rate_permille = (l.rate_permille * l.principal + rate_permille * amount) / total;
            l.principal = total;
            l.instalment = instalment(total, l.matures.saturating_sub(day).max(1));
        }
        None => w.loans.push(Loan {
            kind,
            country,
            principal: amount,
            instalment: instalment(amount, term),
            rate_permille,
            issued: day,
            matures: day + term,
        }),
    }
    Ok(())
}

fn instalment(principal: Money, days: u64) -> Money {
    let months = days.div_ceil(crate::history::MONTH).max(1) as Money;
    (principal + months - 1) / months
}

fn interest(l: &Loan) -> Money {
    l.principal * l.rate_permille / 12_000
}

/// What a loan asks this month: interest and an instalment, or everything at
/// maturity. Loans made today start next month.
fn due(l: &Loan, day: u64) -> (Money, Money) {
    if l.issued >= day {
        return (0, 0);
    }
    let principal = if l.matures <= day {
        l.principal
    } else {
        l.instalment.min(l.principal)
    };
    (interest(l), principal)
}

/// Monthly: every country's loans are serviced, then households short of their
/// cushion borrow.
pub(crate) fn month(w: &mut World) {
    for ci in 0..w.countries.len() {
        for kind in LoanKind::ALL {
            service(w, CountryId(ci as u16), kind);
        }
    }
    for ci in 0..w.countries.len() {
        let country = CountryId(ci as u16);
        let c = &w.countries[ci];
        let gap = c.income.max(0) * crate::households::SAVINGS_DAYS - c.household_cash;
        let amount = gap.min(room(w, country, LoanKind::Household));
        if amount >= MIN_LOAN {
            let _ = borrow(w, country, LoanKind::Household, amount);
        }
    }
}

fn service(w: &mut World, country: CountryId, kind: LoanKind) {
    let ci = country.0 as usize;
    let day = w.day;
    let total: Money = w
        .loans
        .iter()
        .filter(|l| l.country == country && l.kind == kind)
        .map(|l| {
            let (i, p) = due(l, day);
            i + p
        })
        .sum();
    if total == 0 {
        return;
    }
    let cash = {
        let (debtor, _) = accounts(&mut w.countries[ci], kind);
        (*debtor).max(0)
    };
    let short = total - cash;
    if short > 0 && borrow(w, country, kind, short).is_err() {
        default(w, country, kind);
        return;
    }
    for i in 0..w.loans.len() {
        if w.loans[i].country != country || w.loans[i].kind != kind {
            continue;
        }
        let (paid_interest, paid_principal) = due(&w.loans[i], day);
        w.loans[i].principal -= paid_principal;
        let (debtor, lender) = accounts(&mut w.countries[ci], kind);
        *debtor -= paid_interest + paid_principal;
        *lender += paid_interest + paid_principal;
    }
    w.loans.retain(|l| l.principal > 0);
}

/// Borrowers who cannot pay: every claim on them is cut and pushed back a
/// term. No money moves.
fn default(w: &mut World, country: CountryId, kind: LoanKind) {
    let day = w.day;
    for l in w
        .loans
        .iter_mut()
        .filter(|l| l.country == country && l.kind == kind)
    {
        l.principal = l.principal * (1_000 - crate::debt::HAIRCUT_PERMILLE) / 1_000;
        l.matures = day + kind.term();
        l.instalment = instalment(l.principal, kind.term());
    }
    w.loans.retain(|l| l.principal > 0);
    w.credit_defaults
        .retain(|d| !(d.country == country && d.kind == kind));
    w.credit_defaults.push(CreditDefault { country, kind, day });
    let name = w.countries[country.0 as usize].name.clone();
    let who = match kind {
        LoanKind::Business => "firms",
        LoanKind::Household => "households",
    };
    crate::geopolitics::news(w, format!("{name}'s {who} default on their loans"));
}

/// Loans name real countries and owe positive amounts.
pub(crate) fn validate(w: &World) -> Result<(), String> {
    let n = w.countries.len();
    if w.loans.len() > MAX_LOANS || w.credit_defaults.len() > 2 * n {
        return Err("too many loans".into());
    }
    for l in &w.loans {
        if l.country.0 as usize >= n
            || l.principal <= 0
            || l.instalment <= 0
            || !(0..=crate::debt::MAX_RATE_PERMILLE).contains(&l.rate_permille)
            || l.matures < l.issued
        {
            return Err("loan".into());
        }
    }
    if w.credit_defaults.iter().any(|d| d.country.0 as usize >= n) {
        return Err("credit default".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An Earth world whose first country has income, spare household savings
    /// and spare firm cash.
    fn economy() -> (World, CountryId) {
        let mut w = crate::earth_world();
        let c = CountryId(0);
        let country = &mut w.countries[0];
        country.income = 1_000;
        country.household_cash = 1_000 * crate::households::SAVINGS_DAYS + 200_000;
        country.purchase_plans = PerGood::splat(0);
        country.industry_cash = 100_000;
        country.report.wages = 500;
        (w, c)
    }

    #[test]
    fn firms_borrow_household_savings_and_repay_with_interest() {
        let (mut w, c) = economy();
        let money = w.total_money();
        // Half the savings above the cushion, within a quarter of 360,000 income.
        assert_eq!(lendable(&w, c, LoanKind::Business), 100_000);
        assert_eq!(room(&w, c, LoanKind::Business), 90_000);
        borrow(&mut w, c, LoanKind::Business, 60_000).unwrap();
        assert_eq!(owed(&w, c, LoanKind::Business), 60_000);
        assert_eq!(w.countries[0].industry_cash, 160_000);
        assert_eq!(w.total_money(), money);
        // A second loan the same month joins the first.
        borrow(&mut w, c, LoanKind::Business, 1_000).unwrap();
        assert_eq!(w.loans.len(), 1);
        let households = w.countries[0].household_cash;
        w.day += crate::history::MONTH;
        month(&mut w);
        let l = &w.loans[0];
        assert!(l.principal < 61_000);
        assert!(w.countries[0].household_cash > households + (61_000 - l.principal));
        assert_eq!(w.total_money(), money);
        validate(&w).unwrap();
    }

    #[test]
    fn households_short_of_their_cushion_borrow_firms_spare_cash() {
        let (mut w, c) = economy();
        w.countries[0].household_cash = 10_000;
        // Firms keep 60 days of wages (30,000) and lend half the rest.
        assert_eq!(lendable(&w, c, LoanKind::Household), 35_000);
        let money = w.total_money();
        w.day += crate::history::MONTH;
        month(&mut w);
        // They borrow the 20,000 gap to their 30,000 cushion.
        assert_eq!(owed(&w, c, LoanKind::Household), 20_000);
        assert_eq!(w.countries[0].household_cash, 30_000);
        assert_eq!(w.total_money(), money);
        // Income recovers; a year of instalments clears the loan.
        w.countries[0].household_cash += 100_000;
        w.countries[0].industry_cash -= 100_000;
        for _ in 0..13 {
            w.day += crate::history::MONTH;
            month(&mut w);
            assert_eq!(w.total_money(), money);
        }
        assert_eq!(owed(&w, c, LoanKind::Household), 0);
        validate(&w).unwrap();
    }

    #[test]
    fn borrowers_who_cannot_pay_default_and_are_shut_out() {
        let (mut w, c) = economy();
        borrow(&mut w, c, LoanKind::Business, 80_000).unwrap();
        w.countries[0].industry_cash = 0;
        w.countries[0].household_cash = 0;
        let money = w.total_money();
        w.day += crate::history::MONTH;
        month(&mut w);
        assert_eq!(
            owed(&w, c, LoanKind::Business),
            80_000 * (1_000 - crate::debt::HAIRCUT_PERMILLE) / 1_000
        );
        assert_eq!(w.total_money(), money, "a default moves no money");
        assert!(excluded(&w, c, LoanKind::Business));
        assert!(!excluded(&w, c, LoanKind::Household));
        w.countries[0].household_cash = 10_000_000;
        assert_eq!(room(&w, c, LoanKind::Business), 0);
        validate(&w).unwrap();
    }
}
