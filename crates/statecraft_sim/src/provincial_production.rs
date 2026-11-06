//! A separate, opt-in physical production experiment; not the campaign economy.
use crate::{CountryId, Industry, Money, ProvinceId, provincial_freight::FreightWorld};
use serde::{Deserialize, Serialize};

const VERSION: u8 = 1;

/// Aggregate enterprise and household balances, following campaign wage accounting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalAccounts {
    pub owner: CountryId,
    pub industry_cash: Money,
    pub household_cash: Money,
}

/// Fixed daily operating resources are scenario assumptions, not employees or paid wages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facility {
    pub province: ProvinceId,
    pub owner: CountryId,
    pub industry: Industry,
    pub workers: u32,
    pub energy: u32,
    pub batch_capacity: u32,
    last_day: Option<u32>,
}
impl Facility {
    pub fn new(
        province: ProvinceId,
        owner: CountryId,
        industry: Industry,
        workers: u32,
        energy: u32,
        batch_capacity: u32,
    ) -> Self {
        Self {
            province,
            owner,
            industry,
            workers,
            energy,
            batch_capacity,
            last_day: None,
        }
    }
}

/// Physical production and logistics share the same authoritative warehouse stock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductionWorld {
    version: u8,
    freight: FreightWorld,
    facilities: Vec<Facility>,
    /// None preserves the original unfunded experiment and its checkpoints.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    accounts: Option<Vec<LocalAccounts>>,
}
impl ProductionWorld {
    pub fn new(freight: FreightWorld, facilities: Vec<Facility>) -> Result<Self, String> {
        let world = Self {
            version: VERSION,
            freight,
            facilities,
            accounts: None,
        };
        world.validate()?;
        Ok(world)
    }
    pub fn freight(&self) -> &FreightWorld {
        &self.freight
    }
    /// Freight commands retain their own authorization and capacity validation.
    pub fn freight_mut(&mut self) -> &mut FreightWorld {
        &mut self.freight
    }
    pub fn facilities(&self) -> &[Facility] {
        &self.facilities
    }
    /// Enable funded wages before any production. Balances are scenario inputs,
    /// never a copy or mutation of the campaign's accounts.
    pub fn with_accounts(mut self, accounts: Vec<LocalAccounts>) -> Result<Self, String> {
        if self.facilities.iter().any(|f| f.last_day.is_some()) || self.accounts.is_some() {
            return Err("accounts must be set before production".into());
        }
        self.accounts = Some(accounts);
        self.validate()?;
        Ok(self)
    }
    pub fn accounts(&self) -> Option<&[LocalAccounts]> {
        self.accounts.as_deref()
    }
    /// Run each site once in stable facility order; input and output always remain local.
    /// At most one site per province ensures output cannot feed another site in the same phase.
    pub fn produce_day(&mut self) -> Result<Vec<u32>, String> {
        self.validate()?;
        let day = self.freight.day();
        if self.facilities.iter().any(|f| f.last_day == Some(day)) {
            return Err("production already run this day".into());
        }
        let mut produced = Vec::with_capacity(self.facilities.len());
        for f in &mut self.facilities {
            let recipe = f.industry.recipe_on(crate::MapKind::Prototype);
            let mut batches = 0;
            let wage_per_batch = crate::economy::wage_per_batch(recipe.workers);
            let account = self.accounts.as_mut().map(|accounts| {
                accounts
                    .iter_mut()
                    .find(|a| a.owner == f.owner)
                    .expect("validated owner")
            });
            let affordable = account.as_ref().map_or(u32::MAX, |a| {
                (a.industry_cash / wage_per_batch).min(Money::from(u32::MAX)) as u32
            });
            let limit = f
                .batch_capacity
                .min(f.workers / recipe.workers)
                .min(f.energy / recipe.energy)
                .min(affordable);
            while batches < limit
                && self.freight.transform_local(
                    f.province,
                    crate::PerGood::with(recipe.inputs),
                    recipe.output,
                    recipe.output_amount,
                )?
            {
                batches += 1;
            }
            if let Some(account) = account {
                let wages = Money::from(batches) * wage_per_batch;
                account.industry_cash -= wages;
                account.household_cash += wages;
            }
            f.last_day = Some(day);
            produced.push(batches);
        }
        Ok(produced)
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }
    pub fn decode(data: &[u8]) -> Result<Self, String> {
        if data.len() > 1024 * 1024 {
            return Err("production checkpoint too large".into());
        }
        let world: Self = serde_json::from_slice(data).map_err(|e| e.to_string())?;
        world.validate()?;
        Ok(world)
    }
    pub fn validate(&self) -> Result<(), String> {
        self.freight.validate()?;
        if self.version != VERSION || self.facilities.is_empty() || self.facilities.len() > 256 {
            return Err("production version or size".into());
        }
        for (i, f) in self.facilities.iter().enumerate() {
            if !matches!(
                f.industry,
                Industry::FoodWorks | Industry::SteelWorks | Industry::ToolWorks
            ) || f.workers > 1_000_000
                || f.energy > 1_000_000
                || f.batch_capacity == 0
                || f.batch_capacity > 1_000_000
                || f.last_day.is_some_and(|d| d > self.freight.day())
                || f.last_day != self.facilities[0].last_day
                || self.facilities[..i]
                    .iter()
                    .any(|other| other.province == f.province)
                || !self
                    .freight
                    .warehouses()
                    .iter()
                    .any(|w| w.province == f.province && w.owner == f.owner)
            {
                return Err("invalid facility".into());
            }
        }
        if let Some(accounts) = &self.accounts {
            if accounts.is_empty() || accounts.len() > 256 {
                return Err("invalid local accounts".into());
            }
            let mut total = 0_i64;
            for (i, a) in accounts.iter().enumerate() {
                if a.industry_cash < 0
                    || a.household_cash < 0
                    || accounts[..i].iter().any(|other| other.owner == a.owner)
                    || !self.facilities.iter().any(|f| f.owner == a.owner)
                {
                    return Err("invalid local account".into());
                }
                total = total
                    .checked_add(a.industry_cash)
                    .and_then(|v| v.checked_add(a.household_cash))
                    .ok_or("local accounts overflow")?;
            }
            if self
                .facilities
                .iter()
                .any(|f| !accounts.iter().any(|a| a.owner == f.owner))
            {
                return Err("facility owner has no account".into());
            }
        }
        Ok(())
    }
}
