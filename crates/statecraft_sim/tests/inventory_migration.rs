use statecraft_sim::PerGood;
use statecraft_sim::{
    CountryId, Good, ProvinceId, STOCK_CAPACITY, Shipment, World,
    inventory_migration::{StockAllocation, validate_allocation},
    persistence, small_world,
};

fn allocation(world: &World) -> Vec<StockAllocation> {
    world
        .countries
        .iter()
        .map(|c| StockAllocation {
            province: world.provinces.iter().find(|p| p.owner == c.id).unwrap().id,
            owner: c.id,
            capacity: STOCK_CAPACITY,
            stock: c.stock,
        })
        .collect()
}

#[test]
fn valid_split_preserves_world_checkpoint_and_is_order_independent() {
    let world = small_world();
    let original = persistence::encode(&world).unwrap();
    let mut plan = allocation(&world);
    let share = plan[0].stock[Good::Wheat.index()] / 2;
    plan[0].stock[Good::Wheat.index()] -= share;
    let mut stock = PerGood::splat(0);
    stock[Good::Wheat.index()] = share;
    plan.push(StockAllocation {
        province: ProvinceId(1),
        owner: CountryId(0),
        capacity: STOCK_CAPACITY,
        stock,
    });
    assert!(validate_allocation(&world, &plan).is_ok());
    plan.reverse();
    assert!(validate_allocation(&world, &plan).is_ok());
    assert_eq!(persistence::encode(&world).unwrap(), original);
    assert_eq!(persistence::decode(&original).unwrap(), world);
}

#[test]
fn rejects_missing_duplicate_foreign_over_capacity_and_stale_stock() {
    let world = small_world();
    let plan = allocation(&world);
    let mut missing = plan.clone();
    missing[0].stock[0] -= 1;
    assert!(validate_allocation(&world, &missing).is_err());
    let mut duplicate = plan.clone();
    duplicate.push(plan[0].clone());
    assert!(validate_allocation(&world, &duplicate).is_err());
    let mut foreign = plan.clone();
    foreign[0].owner = CountryId(1);
    assert!(validate_allocation(&world, &foreign).is_err());
    let mut excessive = plan.clone();
    excessive[0].capacity = 1;
    assert!(validate_allocation(&world, &excessive).is_err());
    let mut invalid = plan.clone();
    invalid[0].province = ProvinceId(u16::MAX);
    assert!(validate_allocation(&world, &invalid).is_err());
    let mut changed = world.clone();
    changed.countries[0].stock[0] += 1;
    assert!(validate_allocation(&changed, &plan).is_err());
}

#[test]
fn refuses_to_allocate_while_paid_international_cargo_is_unresolved() {
    let mut world = small_world();
    world.countries[1].stock[Good::Wheat.index()] -= 1;
    world.routes[0].last_volume = 1;
    world.shipments.push(Shipment {
        from_province: None,
        to_province: None,
        from: CountryId(1),
        to: CountryId(0),
        route: 0,
        good: Good::Wheat,
        amount: 1,
        departed: 0,
        arrives: 2,
        state: false,
    });
    assert!(persistence::validate(&world).is_ok());
    let plan = allocation(&world);
    assert!(
        validate_allocation(&world, &plan)
            .unwrap_err()
            .contains("international cargo")
    );
}
