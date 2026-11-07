//! Read-only purchase estimates; execution remains the simulation's paid command.
use crate::{
    navigation::Navigation,
    runtime::{Action, Game},
    ui::*,
};
use bevy::prelude::*;
use statecraft_sim::{Good, World};

pub(crate) fn availability(
    w: &World,
    province: statecraft_sim::ProvinceId,
    good: Good,
) -> Result<u32, &'static str> {
    let actor = w.player();
    if !w.provincial_campaign() {
        return Err("Manual imports are unavailable in this scenario.");
    }
    let Some(_province) = w
        .provinces
        .get(province.0 as usize)
        .filter(|p| p.owner == actor)
    else {
        return Err("Select one of your own provinces for delivery.");
    };
    if w.besieged(province) {
        return Err("This province is under siege.");
    }
    let f = w.local_freight.as_ref().expect("campaign warehouses");
    let Some(warehouse) = f.warehouse_at(province) else {
        return Err("This province has no warehouse.");
    };
    let incoming = w.province_incoming(province, good);
    let space = u64::from(warehouse.capacity).saturating_sub(
        u64::from(warehouse.stock[good]) + u64::from(warehouse.reserve[good]) + incoming,
    );
    if space == 0 {
        return Err("The destination warehouse is full for this item.");
    }
    let price = w.market.prices[good];
    let afford = (w.countries[actor.0 as usize].treasury / price).max(0) as u64;
    if afford == 0 {
        return Err("The treasury cannot afford this item.");
    }
    let mut capacity = 0_u32;
    let mut surplus = 0_u32;
    let mut connected = false;
    let mut needs_port = false;
    for r in w
        .routes
        .iter()
        .filter(|r| r.enabled && (r.a == actor || r.b == actor))
    {
        let seller = if r.a == actor { r.b } else { r.a };
        if !w.countries[seller.0 as usize].trade_open
            || !statecraft_sim::policy::may_trade(w, actor, seller)
        {
            continue;
        }
        connected = true;
        needs_port |= r.sea && w.port_capacity(actor) == 0;
        let lane = w.lane_capacity(r).saturating_sub(r.last_volume);
        capacity = capacity.saturating_add(lane);
        let spare = f
            .warehouses()
            .iter()
            .filter(|h| h.owner == seller && !w.besieged(h.province))
            .map(|h| h.stock[good].saturating_sub(w.province_target(h.province)[good]))
            .max()
            .unwrap_or(0);
        surplus = surplus.saturating_add(lane.min(spare));
    }
    if !connected {
        return Err("No open shipping lane connects you to a trading partner.");
    }
    if capacity == 0 {
        return Err(if needs_port {
            "Build a port first to receive sea imports."
        } else {
            "No shipping capacity is free today. Advance a day or expand your ports and lanes."
        });
    }
    if surplus == 0 {
        return Err("Your trading partners have no surplus of this item for sale right now.");
    }
    Ok(u64::from(surplus)
        .min(space)
        .min(afford)
        .min(u64::from(statecraft_sim::lanes::PURCHASE_MAX)) as u32)
}

pub(crate) fn buy(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    nav: &Navigation,
    game: &Game,
    good: Good,
) {
    section(parent, "Buy for your country", None);
    if game.inspected_country() != w.player() {
        label(
            parent,
            "Inspect your own country to place an order.",
            12.,
            MUTED,
        );
        return;
    }
    let p = &w.provinces[game.selected.0 as usize];
    label(
        parent,
        format!("Delivery: {} · paid from your treasury", p.name),
        12.,
        INK2,
    );
    label(
        parent,
        format!(
            "State stockpile here: {} · reserved for your construction",
            statecraft_sim::calibration::tonnes(u64::from(w.province_reserve(p.id)[good]))
        ),
        12.,
        INK2,
    );
    let amount = nav.order_amount();
    parent
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(4),
            row_gap: px(4),
            ..default()
        })
        .with_children(|row| {
            for quantity in [1, 5, 10, 25, 100, 500] {
                control(
                    row,
                    &statecraft_sim::calibration::tonnes(u64::from(quantity)),
                    Action::OrderAmount(quantity),
                    Val::Auto,
                    Style::Segment,
                    None,
                    None,
                );
            }
        });
    let available = availability(w, game.selected, good);
    let reason = match available {
        Ok(max) if max >= amount => None,
        Ok(_) => Some("Choose a smaller order or wait for more shipping capacity and supply."),
        Err(reason) => Some(reason),
    };
    if let Ok(max) = available {
        label(
            parent,
            format!(
                "{} available to order now",
                statecraft_sim::calibration::tonnes(u64::from(max))
            ),
            12.,
            MUTED,
        );
    }
    let id = control(
        parent,
        &format!(
            "Buy {} · {}",
            statecraft_sim::calibration::tonnes(u64::from(amount)),
            money(w.market.prices[good] * i64::from(amount))
        ),
        Action::Purchase(good, amount),
        percent(100),
        Style::Primary,
        None,
        None,
    );
    parent
        .commands()
        .entity(id)
        .insert(Available(reason.is_none()));
    if let Some(reason) = reason {
        label(parent, reason, 12., WARM);
    }
    label(
        parent,
        "Orders need a real seller and a usable lane. Cargo takes time to arrive and lands in the state stockpile, which plants and households cannot use; the price shown is the current quote.",
        11.,
        MUTED,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use statecraft_sim::{Command, Simulation};

    #[test]
    fn estimate_requires_port_and_buy_still_pays_a_real_seller() {
        let mut w = statecraft_sim::earth_world();
        let actor = w.player();
        let target = w.provinces.iter().find(|p| p.owner == actor).unwrap().id;
        assert!(
            availability(&w, target, Good::Steel)
                .unwrap_err()
                .contains("port")
        );
        w.provinces[target.0 as usize].ports = 1;
        let partner = w
            .routes
            .iter()
            .find_map(|r| {
                (r.a == actor)
                    .then_some(r.b)
                    .or_else(|| (r.b == actor).then_some(r.a))
            })
            .unwrap();
        let source = w.provinces.iter().find(|p| p.owner == partner).unwrap().id;
        let good = Good::ALL
            .into_iter()
            .find(|g| availability(&w, target, *g).is_ok_and(|n| n > 0))
            .expect("a trading partner has surplus stock");
        let before = w.clone();
        assert!(availability(&w, target, good).unwrap() > 0);
        assert_eq!(w, before, "preview must not spend cash or reserve cargo");
        let (money, goods, treasury) = (
            w.total_money(),
            w.total_goods(),
            w.countries[actor.0 as usize].treasury,
        );
        let mut sim = Simulation::new(w);
        sim.command(Command::Purchase {
            actor,
            province: target,
            good,
            amount: 1,
        })
        .unwrap();
        assert_eq!(sim.world.total_money(), money);
        assert_eq!(sim.world.total_goods(), goods);
        assert!(sim.world.countries[actor.0 as usize].treasury < treasury);
        assert!(
            sim.world
                .shipments
                .iter()
                .any(|s| s.to_province == Some(target) && s.good == good)
        );
        assert!(
            availability(&sim.world, source, good)
                .unwrap_err()
                .contains("own provinces")
        );
    }

    #[test]
    fn inventory_slots_include_empty_items_and_open_the_selected_market() {
        let w = statecraft_sim::small_world();
        let player = w.player();
        let icons = crate::icons::Icons(Default::default());
        let mut app = App::new();
        app.add_systems(Startup, move |mut commands: Commands| {
            commands.spawn(Node::default()).with_children(|parent| {
                crate::play::inventory(parent, &w, player, &icons);
            });
        });
        app.update();
        let actions: Vec<_> = app
            .world_mut()
            .query::<&ClickAction>()
            .iter(app.world())
            .filter_map(|a| {
                if let Action::Market(good) = a.0 {
                    Some(good)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(actions.len(), Good::ALL.len());
        assert!(Good::ALL.into_iter().all(|g| actions.contains(&g)));
    }

    #[test]
    fn day_zero_chart_has_only_the_current_observation() {
        let mut w = statecraft_sim::small_world();
        let before = w.clone();
        let points = crate::play::market_price_points(&w, Good::Steel);
        assert_eq!(points.len(), 1);
        assert_eq!(points[0].0, 0);
        assert_eq!(w, before);
        let mut sim = Simulation::new(w);
        sim.advance(30);
        w = sim.world;
        assert_eq!(
            crate::play::market_price_points(&w, Good::Steel).len(),
            1,
            "monthly close and current quote share one day"
        );
        w.day += 1;
        w.market.prices[Good::Steel] += 1;
        let points = crate::play::market_price_points(&w, Good::Steel);
        assert_eq!(points.len(), 2);
        assert_eq!(points[1].0, 31);
        assert!(points[1].1 > points[0].1);
    }

    #[test]
    fn order_size_stays_inside_the_existing_command_limit() {
        let mut nav = Navigation::default();
        assert_eq!(nav.order_amount(), 10);
        nav.order_amount = u32::MAX;
        assert_eq!(nav.order_amount(), statecraft_sim::lanes::PURCHASE_MAX);
    }
}
