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
    // Global resource atlas additions. Existing variants retain their saved names.
    Coal,
    CrudeOil,
    NaturalGas,
    Lithium,
    Uranium,
    Gold,
    // Minerals where Africa holds much of the world's endowment (November 2026).
    Platinum,
    Chromium,
    Tantalum,
    Tin,
    Tungsten,
    Zirconium,
    Fluorspar,
    Potash,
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

/// The Earth resource catalogue built by `scripts/import-resources.py`: USGS MRDS
/// locations for minerals and authored basins for fuels and uranium, sized by real
/// countries' shares of world production. Quantities are gameplay units comparable
/// within one commodity only, never surveyed reserves.
pub fn resource_sites() -> Vec<Deposit> {
    #[derive(Deserialize)]
    struct Catalogue {
        deposits: Vec<Deposit>,
    }
    serde_json::from_str::<Catalogue>(include_str!("../../../assets/world/resource-sites.json"))
        .expect("bundled resource catalogue")
        .deposits
}
