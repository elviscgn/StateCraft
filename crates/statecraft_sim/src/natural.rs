//! Geographical occurrences. Positions and quantities never belong to a country.
use crate::ProvinceId;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceType {
    IronOre,
    Copper,
    Graphite,
    Silica,
    Manganese,
    Nickel,
    Cobalt,
    Bauxite,
    Magnesium,
    Lead,
    Silver,
    Zinc,
    Niobium,
    RareEarths,
    Thorium,
    Titanium,
    Vanadium,
    Gemstones,
    Phosphate,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoveryState {
    Undiscovered,
    Reported,
    Surveyed,
    Proven,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deposit {
    pub id: String,
    pub name: String,
    pub position: [i32; 2],
    pub resource_type: ResourceType,
    /// Gameplay tonnes of extractable output, not a scientific reserve estimate.
    pub quantity: u64,
    pub quality: u16,
    pub extraction_difficulty: u16,
    pub discovery: DiscoveryState,
    /// Geographic association, independent of this province's mutable owner.
    pub province: ProvinceId,
    pub source_id: String,
    pub source_url: String,
}
pub fn east_african_deposits() -> Vec<Deposit> {
    serde_json::from_str(include_str!(
        "../../../assets/world/east-africa/deposits.json"
    ))
    .expect("bundled validated USGS subset")
}
pub(crate) fn consume_iron(deposits: &mut [Deposit], province: ProvinceId, amount: u32) {
    let mut remaining = u64::from(amount);
    for d in deposits
        .iter_mut()
        .filter(|d| d.province == province && d.resource_type == ResourceType::IronOre)
    {
        let take = d.quantity.min(remaining);
        d.quantity -= take;
        remaining -= take;
        if remaining == 0 {
            break;
        }
    }
}
