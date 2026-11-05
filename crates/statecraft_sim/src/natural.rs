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


/// Curated, approximate districts used to establish geographical resource
/// asymmetry on the full Earth map. These are not surveyed reserves.
#[derive(Deserialize)]
struct GlobalAtlasSite {
    id: String,
    name: String,
    position: [i32; 2],
    resource_type: ResourceType,
    quantity: u64,
    quality: u16,
    extraction_difficulty: u16,
}

/// Resolve atlas coordinates against the actual Earth province polygons instead
/// of attaching a resource to a fictional nation. Ownership can then change
/// without moving the resource.
pub fn global_deposits(catalog: &crate::geography::EarthCatalog) -> Vec<Deposit> {
    let seeds: Vec<GlobalAtlasSite> =
        serde_json::from_str(include_str!("../../../assets/world/global-deposits.json"))
            .expect("valid bundled global resource atlas");
    let mut ids = std::collections::BTreeSet::new();
    seeds
        .into_iter()
        .map(|site| {
            assert!(ids.insert(site.id.clone()), "duplicate global deposit ID");
            assert!(
                site.quantity > 0
                    && site.quantity <= 1_000_000_000
                    && site.quality <= 1000
                    && site.extraction_difficulty <= 1000,
                "invalid global deposit estimates: {}",
                site.id
            );
            let province = catalog
                .provinces
                .iter()
                .find(|p| p.geometry.iter().any(|g| g.contains(site.position)))
                .unwrap_or_else(|| panic!("global resource outside Earth provinces: {}", site.id));
            Deposit {
                id: site.id,
                name: site.name,
                position: site.position,
                resource_type: site.resource_type,
                quantity: site.quantity,
                quality: site.quality,
                extraction_difficulty: site.extraction_difficulty,
                discovery: DiscoveryState::Reported,
                province: ProvinceId(province.id),
                // These approximate locations and quantities are gameplay
                // authoring, unlike source-linked USGS MRDS occurrences.
                source_id: "gameplay-atlas-v1".to_owned(),
                source_url: String::new(),
            }
        })
        .collect()
}
