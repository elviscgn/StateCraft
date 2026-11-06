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
/// Positions of each province's deposits in `World::deposits`, built on first use.
/// Deposits keep their province for life, so the index never goes stale; it is
/// derived data and never saved or compared.
#[derive(Clone, Debug, Default)]
pub struct DepositIndex(std::sync::OnceLock<Vec<Vec<u32>>>);
impl PartialEq for DepositIndex {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for DepositIndex {}
impl DepositIndex {
    pub fn of(&self, deposits: &[Deposit], province: ProvinceId) -> &[u32] {
        let index = self.0.get_or_init(|| {
            let n = deposits
                .iter()
                .map(|d| d.province.0 as usize + 1)
                .max()
                .unwrap_or(0);
            let mut by = vec![vec![]; n];
            for (i, d) in deposits.iter().enumerate() {
                by[d.province.0 as usize].push(i as u32);
            }
            by
        });
        index.get(province.0 as usize).map_or(&[], Vec::as_slice)
    }
}
/// Units of `kind` left in a province's deposits.
pub fn reserve(
    deposits: &[Deposit],
    index: &DepositIndex,
    province: ProvinceId,
    kind: ResourceType,
) -> u64 {
    index
        .of(deposits, province)
        .iter()
        .map(|&i| &deposits[i as usize])
        .filter(|d| d.resource_type == kind)
        .map(|d| d.quantity)
        .sum()
}
/// Draw `amount` units of `kind` from a province's deposits, in catalogue order.
pub(crate) fn consume(
    deposits: &mut [Deposit],
    index: &DepositIndex,
    province: ProvinceId,
    kind: ResourceType,
    amount: u32,
) {
    let mut remaining = u64::from(amount);
    let positions: Vec<u32> = index.of(deposits, province).to_vec();
    for i in positions {
        let d = &mut deposits[i as usize];
        if d.resource_type != kind {
            continue;
        }
        let take = d.quantity.min(remaining);
        d.quantity -= take;
        remaining -= take;
        if remaining == 0 {
            break;
        }
    }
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
