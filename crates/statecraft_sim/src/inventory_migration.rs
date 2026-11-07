//! Validated allocation and restricted day-zero campaign activation.

use crate::{CountryId, Inventory, PerGood, ProvinceId, STOCK_CAPACITY, World, persistence};

/// A proposed warehouse for a currently owned province. Capacity is per good.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockAllocation {
    pub province: ProvinceId,
    pub owner: CountryId,
    pub capacity: u32,
    pub stock: Inventory,
}

/// Check that a proposed partition accounts for all existing national stocks.
///
/// Outstanding international shipments are rejected: their destination is only
/// a country, and a future migration must choose and reserve a provincial port
/// without altering the paid contract. No allocation is applied or serialized.
pub fn validate_allocation(world: &World, allocations: &[StockAllocation]) -> Result<(), String> {
    if world.local_freight.is_some() {
        return Err("World already uses provincial stocks".into());
    }
    persistence::validate(world)?;
    if !world.shipments.is_empty() {
        return Err("Outstanding international cargo requires a destination policy".into());
    }
    if allocations.len() > world.provinces.len() {
        return Err("Too many provincial allocations".into());
    }
    let mut seen = vec![false; world.provinces.len()];
    let mut totals = vec![PerGood::splat(0_u64); world.countries.len()];
    for allocation in allocations {
        let index = usize::from(allocation.province.0);
        let province = world.provinces.get(index).ok_or("Unknown province")?;
        if seen[index] {
            return Err("Duplicate province allocation".into());
        }
        seen[index] = true;
        if province.owner != allocation.owner {
            return Err("Allocation owner does not own province".into());
        }
        if !(1..=STOCK_CAPACITY).contains(&allocation.capacity)
            || allocation.stock.iter().any(|s| *s > allocation.capacity)
        {
            return Err("Provincial storage capacity exceeded".into());
        }
        for (total, quantity) in totals[usize::from(allocation.owner.0)]
            .iter_mut()
            .zip(allocation.stock)
        {
            *total += u64::from(quantity);
        }
    }
    for (country, allocated) in world.countries.iter().zip(totals) {
        if allocated != country.stock.map(u64::from) {
            return Err(format!(
                "Allocation does not match stock of {}",
                country.name
            ));
        }
    }
    Ok(())
}

/// Activate an explicitly restricted local-logistics campaign at day zero.
/// This atomically moves the national stocks; no copies remain in the campaign.
pub fn activate_local_freight(
    world: &mut World,
    allocations: &[StockAllocation],
    links: Vec<crate::provincial_freight::Link>,
) -> Result<(), String> {
    validate_allocation(world, allocations)?;
    if world.day != 0
        || allocations.len() != world.provinces.len()
        || world.provinces.iter().any(|p| p.construction.is_some())
    {
        return Err(
            "Local logistics requires a complete day-zero allocation with no construction".into(),
        );
    }
    let warehouses = allocations
        .iter()
        .map(|a| crate::provincial_freight::Warehouse {
            province: a.province,
            owner: a.owner,
            capacity: a.capacity,
            stock: a.stock,
            reserve: PerGood::splat(0),
        })
        .collect();
    let freight = crate::provincial_freight::FreightWorld::new(warehouses, links)?;
    for country in &mut world.countries {
        country.stock = PerGood::splat(0);
    }
    world.local_freight = Some(freight);
    Ok(())
}
