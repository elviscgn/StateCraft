//! A separate, opt-in physical production experiment; not the campaign economy.
use crate::{CountryId, Industry, ProvinceId, provincial_freight::FreightWorld};
use serde::{Deserialize, Serialize};

const VERSION: u8 = 1;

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
}
impl ProductionWorld {
    pub fn new(freight: FreightWorld, facilities: Vec<Facility>) -> Result<Self, String> {
        let world = Self {
            version: VERSION,
            freight,
            facilities,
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
            let recipe = f.industry.recipe();
            let mut batches = 0;
            let limit = f
                .batch_capacity
                .min(f.workers / recipe.workers)
                .min(f.energy / recipe.energy);
            while batches < limit
                && self.freight.transform_local(
                    f.province,
                    recipe.inputs,
                    recipe.output,
                    recipe.output_amount,
                )?
            {
                batches += 1;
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
        Ok(())
    }
}
