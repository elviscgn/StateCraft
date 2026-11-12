//! Standing import orders: what the world cannot sell today stays on order and
//! is bought, at the world price, once foreign stock is spare.
use statecraft_sim::*;

fn fixture() -> (World, ProvinceId, ProvinceId) {
    let mut w = small_world();
    w.map = MapKind::Earth;
    for c in &mut w.countries {
        c.ai = false;
        c.stock.fill(0);
    }
    for p in &mut w.provinces {
        p.industries.fill(0);
    }
    let from = w
        .provinces
        .iter()
        .find(|p| p.owner == CountryId(1))
        .unwrap()
        .id;
    w.countries[0].treasury = 1_000_000_000;
    campaign_logistics::migrate_earth(&mut w).unwrap();
    (w, ProvinceId(0), from)
}

fn with_steel(w: World, at: ProvinceId, amount: u32) -> World {
    let mut value = serde_json::to_value(&w).unwrap();
    let warehouses = value["local_freight"]["warehouses"].as_array_mut().unwrap();
    let house = warehouses
        .iter_mut()
        .find(|h| h["province"] == serde_json::json!(at))
        .unwrap();
    house["stock"] = serde_json::to_value(PerGood::with(&[(Good::Steel, amount)])).unwrap();
    serde_json::from_value(value).unwrap()
}

#[test]
fn an_unfilled_order_waits_then_buys_new_stock_at_the_world_price() {
    let (w, to, from) = fixture();
    let actor = w.player();
    let money = w.total_money();
    let mut sim = Simulation::new(w);
    sim.command(Command::OrderImport {
        actor,
        province: to,
        good: Good::Steel,
        amount: 50_000,
        stockpile: true,
    })
    .unwrap();
    assert_eq!(sim.world.import_orders.len(), 1);
    assert_eq!(sim.world.import_orders[0].remaining, 50_000);
    assert_eq!(sim.world.total_money(), money);
    persistence::validate(&sim.world).unwrap();

    // Steel turns up abroad, beyond the seller's own working needs.
    let target = sim.world.province_target(from)[Good::Steel];
    let world = with_steel(sim.world.clone(), from, target + 300);
    let mut sim = Simulation::new(world);
    let treasury = sim.world.countries[0].treasury;
    sim.step();
    let order = sim.world.import_orders[0];
    let bought = 50_000 - order.remaining;
    assert!(bought > 0, "the order bought the spare steel");
    assert!(bought <= 300 + target, "only stock that existed");
    assert!(sim.world.countries[0].treasury < treasury);
    assert_eq!(sim.world.total_money(), money);
    persistence::validate(&sim.world).unwrap();

    sim.command(Command::CancelImport {
        actor,
        province: to,
        good: Good::Steel,
    })
    .unwrap();
    assert!(sim.world.import_orders.is_empty());
}

#[test]
fn orders_merge_and_stay_within_limits() {
    let (w, to, _) = fixture();
    let actor = w.player();
    let mut sim = Simulation::new(w);
    for _ in 0..2 {
        sim.command(Command::OrderImport {
            actor,
            province: to,
            good: Good::Steel,
            amount: 10,
            stockpile: false,
        })
        .unwrap();
    }
    assert_eq!(sim.world.import_orders.len(), 1);
    assert_eq!(sim.world.import_orders[0].remaining, 20);
    assert!(
        sim.command(Command::OrderImport {
            actor,
            province: to,
            good: Good::Steel,
            amount: lanes::IMPORT_ORDER_MAX + 1,
            stockpile: false,
        })
        .is_err()
    );
    // An order survives a save.
    let text = serde_json::to_string(&sim.world).unwrap();
    let back: World = serde_json::from_str(&text).unwrap();
    assert_eq!(back.import_orders, sim.world.import_orders);
    persistence::validate(&back).unwrap();
}

#[test]
fn a_country_keeping_an_item_at_home_does_not_sell_it_abroad() {
    let (w, to, from) = fixture();
    let actor = w.player();
    let seller = w.provinces[from.0 as usize].owner;
    let target = w.province_target(from)[Good::Steel];
    let mut sim = Simulation::new(with_steel(w, from, target + 300));
    assert!(sim.world.purchase_quote(actor, to, Good::Steel, 10).is_ok());
    sim.command(Command::KeepHome {
        actor: seller,
        good: Good::Steel,
        on: true,
    })
    .unwrap();
    assert!(
        sim.world
            .purchase_quote(actor, to, Good::Steel, 10)
            .is_err()
    );
    sim.step();
    assert_eq!(
        sim.world.countries[seller.0 as usize].report.exported[Good::Steel],
        0
    );
    sim.command(Command::KeepHome {
        actor: seller,
        good: Good::Steel,
        on: false,
    })
    .unwrap();
    assert!(
        sim.world.countries[seller.0 as usize]
            .policy
            .keep_home
            .is_empty()
    );
    persistence::validate(&sim.world).unwrap();
}
