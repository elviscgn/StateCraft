use statecraft_sim::*;
fn fixture() -> (World, ProvinceId, Good) {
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
    let to = ProvinceId(0);
    w.provinces[from.0 as usize].industries[Good::Tools] = 1;
    w.countries[0].treasury = 1_000_000;
    campaign_logistics::migrate_earth(&mut w).unwrap();
    let target = w.province_target(from)[Good::Steel];
    assert!(target > 1);
    let mut value = serde_json::to_value(&w).unwrap();
    let warehouses = value["local_freight"]["warehouses"].as_array_mut().unwrap();
    let house = warehouses
        .iter_mut()
        .find(|h| h["province"] == serde_json::json!(from))
        .unwrap();
    house["stock"] = serde_json::to_value(PerGood::with(&[(Good::Steel, target)])).unwrap();
    w = serde_json::from_value(value).unwrap();
    (w, to, Good::Steel)
}
#[test]
fn priority_quote_buys_real_working_stock_at_a_disclosed_premium() {
    let (w, to, good) = fixture();
    let actor = w.player();
    let before = w.clone();
    let quote = w.purchase_quote(actor, to, good, 1).unwrap();
    assert_eq!(w, before);
    assert_eq!(quote.premium_amount, 1);
    assert_eq!(quote.cost, w.market.prices[good] * 2);
    let money = w.total_money();
    let goods = w.total_goods();
    let treasury = w.countries[0].treasury;
    let mut sim = Simulation::new(w);
    sim.command(Command::Purchase {
        actor,
        province: to,
        good,
        amount: 1,
        stockpile: true,
    })
    .unwrap();
    assert_eq!(sim.world.countries[0].treasury, treasury - quote.cost);
    assert_eq!(sim.world.total_money(), money);
    assert_eq!(sim.world.total_goods(), goods);
    assert_eq!(sim.world.shipments.last().unwrap().amount, 1);
    assert_eq!(
        sim.world.province_reserve(to)[good],
        before.province_reserve(to)[good]
    );
    persistence::validate(&sim.world).unwrap();
}
#[test]
fn priority_bids_preserve_next_day_needs_and_failed_orders_are_atomic() {
    let (w, to, good) = fixture();
    let actor = w.player();
    let mut sim = Simulation::new(w);
    for _ in 0..30 {
        let _ = sim.command(Command::Purchase {
            actor,
            province: to,
            good,
            amount: 500,
            stockpile: true,
        });
        for r in &mut sim.world.routes {
            r.last_volume = 0;
        }
    }
    for h in sim
        .world
        .local_freight
        .as_ref()
        .unwrap()
        .warehouses()
        .iter()
        .filter(|h| h.owner == CountryId(1))
    {
        if sim.world.provinces[h.province.0 as usize].industries[Good::Tools] > 0 {
            assert!(h.stock[good] >= sim.world.province_target(h.province)[good].div_ceil(5));
        }
    }
    let before = sim.world.clone();
    assert!(
        sim.command(Command::Purchase {
            actor,
            province: to,
            good,
            amount: 1,
            stockpile: true
        })
        .is_err()
    );
    assert_eq!(sim.world, before);
}
