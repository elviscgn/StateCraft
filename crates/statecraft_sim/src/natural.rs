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
impl ResourceType {
    /// The ore a deposit is mined as. Twenty of the atlas's minerals have no
    /// item of their own (2026-11-12); rather than lie idle they are worked as
    /// the closest ore the economy uses. Steel-alloying metals count as iron
    /// ore, base and precious metals from sulphide ores as copper ore, carbon
    /// as coal, light metal as bauxite, specialty electronics metals as
    /// rare-earth ore, fertiliser and chemical minerals as phosphate rock. The
    /// deposit keeps its real name; only its output is the shared ore.
    pub const fn mined_as(self) -> ResourceType {
        use ResourceType::*;
        match self {
            Manganese | Chromium | Vanadium | Titanium | Tungsten | Niobium => IronOre,
            Zinc | Lead | Silver | Gold | Tin | Platinum => Copper,
            Graphite => Coal,
            Magnesium => Bauxite,
            Tantalum | Zirconium => RareEarths,
            Thorium => Uranium,
            Potash | Fluorspar => Phosphate,
            Gemstones => Silica,
            other => other,
        }
    }
    /// Whether this mineral is worked as another ore (see [`Self::mined_as`]).
    pub const fn borrowed(self) -> bool {
        self as u8 != self.mined_as() as u8
    }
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
        .filter(|d| d.resource_type.mined_as() == kind)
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
        if d.resource_type.mined_as() != kind {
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
        .filter(|d| d.province == province && d.resource_type.mined_as() == ResourceType::IronOre)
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

/// A province's iron count: the tonnes of its deposits mined as iron ore,
/// capped at what the count holds.
pub(crate) fn iron_count(tonnes: u64) -> u32 {
    tonnes.min(u64::from(u32::MAX)) as u32
}

/// Brings an Earth save from before [`ResourceType::mined_as`] up to date, once.
/// A province's iron count grows by its alloy-metal deposits, and every country
/// with deposits of a newly worked mineral but no mine on any of them gets one
/// level of that ore's mine in the province holding the most. That level is
/// granted, not built: without it the new ores would wait years for investment.
pub(crate) fn adopt_borrowed_ores(w: &mut crate::World) {
    use crate::{Industry, MapKind, goods::Source};
    if w.borrowed_ores || w.map != MapKind::Earth || w.deposits.is_empty() {
        return;
    }
    w.borrowed_ores = true;
    let n = w.provinces.len();
    let mut alloy = vec![0_u64; n];
    // Per province, tonnes of borrowed deposits by the ore they are mined as.
    let mut borrowed: Vec<Vec<(ResourceType, u64)>> = vec![Vec::new(); n];
    for d in &w.deposits {
        let i = d.province.0 as usize;
        if i >= n {
            continue;
        }
        let kind = d.resource_type.mined_as();
        if d.resource_type.borrowed() && kind == ResourceType::IronOre {
            alloy[i] += d.quantity;
        }
        if d.resource_type.borrowed() && d.quantity > 0 {
            match borrowed[i].iter_mut().find(|(k, _)| *k == kind) {
                Some((_, q)) => *q += d.quantity,
                None => borrowed[i].push((kind, d.quantity)),
            }
        }
    }
    for (i, p) in w.provinces.iter_mut().enumerate() {
        p.iron_deposit = iron_count(u64::from(p.iron_deposit) + alloy[i]);
    }
    let mines: Vec<(ResourceType, Industry)> = Industry::ALL
        .into_iter()
        .filter_map(|i| match i.recipe_on(w.map).source {
            Source::Deposit(kind) => Some((kind, i)),
            _ => None,
        })
        .collect();
    for c in 0..w.countries.len() {
        for &(kind, mine) in &mines {
            let sites: Vec<(usize, u64)> = (0..n)
                .filter(|&i| w.provinces[i].owner.0 as usize == c)
                .filter_map(|i| {
                    borrowed[i]
                        .iter()
                        .find(|(k, _)| *k == kind)
                        .map(|(_, q)| (i, *q))
                })
                .collect();
            if sites
                .iter()
                .any(|(i, _)| w.provinces[*i].industries[mine.index()] > 0)
            {
                continue;
            }
            // Richest first; the lower province id breaks a tie.
            if let Some(&(i, _)) = sites
                .iter()
                .max_by_key(|(i, q)| (*q, std::cmp::Reverse(*i)))
            {
                w.provinces[i].industries[mine.index()] = 1;
            }
        }
    }
}
