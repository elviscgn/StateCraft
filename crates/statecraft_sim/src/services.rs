//! Services: the work outside farms, mines and factories.
//!
//! Each Earth country's labour force (half its residents) splits into a
//! goods-producing share ([`crate::development::Profile::goods_share_permille`])
//! and services. Households spend the services share of their discretionary
//! budget ([`crate::households::spending`] less necessities) on services, so a
//! country whose people mostly work in services also spends mostly on them. They pay firms; firms hire
//! service workers at the national wage, up to the service labour force, and pay
//! [`LABOUR_SHARE`] of the takings as wages. The rest is profit and reaches
//! owners through the ordinary dividend. Money only moves between existing
//! accounts, and no goods are produced or used.
//!
//! Abstraction: services are one undifferentiated activity. Retail, health,
//! transport, finance and so on are not distinguished, and public services remain
//! the government's separately funded programmes.
use crate::*;

/// Permille of service takings paid as wages.
pub const LABOUR_SHARE: Money = 800;

/// A service worker's daily pay at a national wage level, in milli-Crowns.
fn pay_milli(wage: u32) -> Money {
    crate::economy::WAGE * Money::from(wage)
}

impl Simulation {
    /// Today's household purchases of services and the wages they pay. Runs after
    /// households have bought their goods.
    pub(crate) fn services(&mut self) {
        if self.world.map != MapKind::Earth {
            return;
        }
        for (ci, c) in self.world.countries.iter_mut().enumerate() {
            let share = Money::from(crate::development::goods_share(&c.name));
            if share >= 1_000 {
                continue;
            }
            let residents = self.scratch.population.get(ci).copied().unwrap_or(0);
            let workforce = Money::from(residents / 2) * (1_000 - share) / 1_000;
            let wanted = self.scratch.service_budget.get(ci).copied().unwrap_or(0);
            let pay = pay_milli(c.wage).max(1);
            // Sales tax at the national rate, as on goods: firms keep the rest.
            let keep = 1_000 - Money::from(c.policy.tax).min(900);
            // Workers the takings support at the wage, never more than exist, nor
            // more than households can pay for today.
            let budget = wanted.min(c.household_cash.max(0)) * keep / 1_000 * LABOUR_SHARE / 1_000;
            let hired = (budget * 1_000 / pay).clamp(0, workforce);
            let wages = hired * pay / 1_000;
            if wages <= 0 {
                continue;
            }
            let net = (wages * 1_000 + LABOUR_SHARE - 1) / LABOUR_SHARE;
            let takings = ((net * 1_000 + keep - 1) / keep).min(c.household_cash);
            let tax = takings - net;
            c.household_cash -= takings;
            c.treasury += tax;
            c.industry_cash += net - wages;
            c.household_cash += wages;
            c.report.tax += tax;
            c.report.service_sales += takings;
            c.report.service_wages += wages;
            c.report.service_workers = hired as u32;
            c.month.value_added += takings;
            // At constant prices: what the work produces at the country's labour
            // productivity, valued at the base wage, as goods output is valued
            // at base prices. Counting every service worker as a base worker
            // inflated real output in poor countries.
            let labour = Money::from(c.labour());
            c.month.real_value_added +=
                (hired * crate::economy::WAGE * labour + LABOUR_SHARE - 1) / LABOUR_SHARE;
        }
    }
}
