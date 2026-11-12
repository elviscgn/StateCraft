//! National economic policy: a handful of levers with visible costs.
//!
//! - **Sales tax** funds the treasury; higher tax leaves firms less for wages,
//!   inputs and imports.
//! - **Spending pace** is how many days the treasury takes to pay out its balance.
//!   A slow pace saves for state projects; a fast pace funds services and
//!   household transfers now.
//! - **Import tariff** is paid by domestic buyers into their own treasury. It makes
//!   imports dearer and hurts relations with trading partners, except agreement
//!   partners, who trade tariff-free.
//! - **Priority industry**: the treasury co-funds 30% of private projects in it.
use crate::*;
use serde::{Deserialize, Serialize};

pub const TAX_RANGE: (u16, u16) = (50, 400);
pub const SPENDING_RANGE: (u16, u16) = (20, 240);
pub const TARIFF_MAX: u16 = 500;
/// Share of a priority industry's private projects the treasury pays, permille.
pub const SUBSIDY: Money = 300;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Policy {
    /// Sales tax on every domestic sale and export, permille.
    pub tax: u16,
    pub spending_days: u16,
    pub tariff: u16,
    /// No longer has any effect; kept so older saves load.
    pub foreign_investment: bool,
    pub priority: Option<Industry>,
    /// Countries this one refuses to trade with or accept investment from.
    pub embargo: Vec<CountryId>,
    /// Tariff-free trade partners. Always held by both sides.
    pub agreements: Vec<CountryId>,
    /// Defensive allies. Always held by both sides.
    pub allies: Vec<CountryId>,
    /// Items its firms may not sell abroad: kept at home for its own plants and
    /// construction. Left out of saves while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep_home: Vec<Good>,
}
impl Default for Policy {
    /// The rules every world ran before policy existed: 20% tax, sixty-day pace.
    fn default() -> Self {
        Self {
            tax: 200,
            spending_days: 60,
            tariff: 0,
            foreign_investment: true,
            priority: None,
            embargo: vec![],
            agreements: vec![],
            allies: vec![],
            keep_home: vec![],
        }
    }
}
impl Policy {
    pub fn tax_on(&self, paid: Money) -> Money {
        paid * Money::from(self.tax) / 1_000
    }
    /// Tariff a buyer here pays on `paid` worth of imports from `seller`.
    pub fn tariff_on(&self, seller: CountryId, paid: Money) -> Money {
        if self.agreements.contains(&seller) {
            0
        } else {
            paid * Money::from(self.tariff) / 1_000
        }
    }
    pub fn validate(&self, countries: usize) -> Result<(), String> {
        let ids = |list: &[CountryId]| {
            list.len() <= countries && list.iter().all(|c| (c.0 as usize) < countries)
        };
        if !(TAX_RANGE.0..=TAX_RANGE.1).contains(&self.tax)
            || !(SPENDING_RANGE.0..=SPENDING_RANGE.1).contains(&self.spending_days)
            || self.tariff > TARIFF_MAX
            || !ids(&self.embargo)
            || !ids(&self.agreements)
            || !ids(&self.allies)
        {
            return Err("Policy outside supported bounds".into());
        }
        Ok(())
    }
}
/// Whether `a` and `b` trade: neither embargoes the other and they are not at war.
pub fn may_trade(w: &World, a: CountryId, b: CountryId) -> bool {
    let (ca, cb) = (&w.countries[a.0 as usize], &w.countries[b.0 as usize]);
    !ca.policy.embargo.contains(&b)
        && !cb.policy.embargo.contains(&a)
        && !crate::geopolitics::at_war(w, a, b)
}
