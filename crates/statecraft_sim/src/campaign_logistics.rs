//! The normal Earth campaign's inventory boundary. No parallel economic engine.
use crate::{
    provincial_freight::{FreightWorld, Link, Warehouse},
    *,
};

/// Move legacy national stock and paid cargo obligations into provincial storage.
/// Works on a temporary clone: rejected migration cannot partially mutate a save.
pub fn migrate_earth(world: &mut World) -> Result<(), String> {
    if world.map != MapKind::Earth || world.local_freight.is_some() {
        return Ok(());
    }
    crate::persistence::validate(world)?;
    let mut migrated = world.clone();
    let mut warehouses: Vec<_> = world
        .provinces
        .iter()
        .map(|p| Warehouse {
            province: p.id,
            owner: p.owner,
            capacity: STOCK_CAPACITY,
            stock: PerGood::splat(0),
            reserve: PerGood::splat(0),
        })
        .collect();
    let mut hubs = vec![None; world.countries.len()];
    let mut links = vec![];
    for country in &world.countries {
        let owned: Vec<_> = world
            .provinces
            .iter()
            .filter(|p| p.owner == country.id)
            .collect();
        let Some(hub) = owned.first() else {
            if country.stock != PerGood::splat(0)
                || world
                    .shipments
                    .iter()
                    .any(|s| s.from == country.id || s.to == country.id)
            {
                return Err("Legacy stock/cargo has no provincial endpoint".into());
            }
            continue;
        };
        hubs[country.id.0 as usize] = Some(hub.id);
        warehouses[hub.id.0 as usize].stock = country.stock;
        // Sparse strategic corridors, not the decorative ground road/harbour meshes.
        // A hub-and-spoke national network keeps every existing province reachable;
        // integer centre distance determines one to thirty days of transit.
        for province in owned.iter().skip(1) {
            let dx = i64::from(province.center[0]) - i64::from(hub.center[0]);
            let dy = i64::from(province.center[1]) - i64::from(hub.center[1]);
            let distance = ((dx * dx + dy * dy) as u64).isqrt();
            links.push(Link {
                a: hub.id,
                b: province.id,
                capacity: 12,
                travel_days: (1 + distance / 300).min(30) as u32,
                used: 0,
            });
        }
    }
    let mut freight = FreightWorld::new(warehouses, links)?;
    freight.activate_campaign(world.day.try_into().map_err(|_| "Freight day limit")?);
    for shipment in &mut migrated.shipments {
        shipment.from_province = hubs[shipment.from.0 as usize];
        shipment.to_province = hubs[shipment.to.0 as usize];
    }
    for country in &mut migrated.countries {
        country.stock = PerGood::splat(0);
    }
    migrated.local_freight = Some(freight);
    crate::persistence::validate(&migrated)?;
    *world = migrated;
    Ok(())
}
