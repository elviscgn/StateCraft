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
    feedback: Option<&OrderFeedback>,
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
    receipt(parent, w, feedback, Some(good));
    let tonnes = statecraft_sim::calibration::tonnes;
    ledger(
        parent,
        "Your state stockpile",
        tonnes(u64::from(w.province_reserve(p.id)[good])),
        INK,
    );
    ledger(
        parent,
        "Market stock here",
        tonnes(u64::from(w.province_stock(p.id)[good])),
        INK2,
    );
    ledger(
        parent,
        "Used by industry today",
        tonnes(industry_used(w, p.id, good)),
        INK2,
    );
    if let Some(job) = &p.construction {
        let materials = job.build.materials_on(w.map, p.level_of(job.build));
        if materials[good] > 0 {
            label(
                parent,
                format!(
                    "{} used when {} construction started",
                    tonnes(u64::from(materials[good])),
                    job.build.name()
                ),
                11.,
                MUTED,
            );
        }
    }
    let incoming = w.province_incoming(p.id, good);
    ledger(
        parent,
        "Still arriving",
        tonnes(incoming),
        if incoming > 0 { POS } else { MUTED },
    );
    if let Some(arrives) = w
        .shipments
        .iter()
        .filter(|s| s.to_province == Some(p.id) && s.good == good)
        .map(|s| s.arrives)
        .min()
    {
        label(
            parent,
            format!(
                "Next delivery: day {arrives} · {} days remaining",
                arrives.saturating_sub(w.day)
            ),
            12.,
            POS,
        );
    }
    label(
        parent,
        "Construction orders wait in your state stockpile; plant orders go to market stock.",
        11.,
        MUTED,
    );
    label(
        parent,
        format!("Delivery: {} · paid from your treasury", p.name),
        12.,
        INK2,
    );
    parent
        .spawn(Node {
            column_gap: px(4),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            label(row, "Deliver for", 12., MUTED);
            for (name, plants) in [("Construction", false), ("Plants", true)] {
                control(
                    row,
                    name,
                    Action::OrderForPlants(plants),
                    Val::Auto,
                    Style::Segment,
                    None,
                    None,
                );
            }
        });
    label(
        parent,
        if nav.order_for_plants {
            "Goes into market stock, where your plants use it as an input. Companies can also use it."
        } else {
            "Goes into your state stockpile, kept for your own construction. Plants cannot use it."
        },
        11.,
        MUTED,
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
        "Orders need a real seller and a usable lane. Cargo takes time to arrive; the price shown is the current quote.",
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
            stockpile: true,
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
                crate::play::inventory(parent, &w, player, &icons, "", false, Action::Market);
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

#[derive(Resource, Default)]
pub struct OrderFeedback {
    pub revision: u64,
    pub last: Option<OrderReceipt>,
}
pub struct OrderReceipt {
    pub province: statecraft_sim::ProvinceId,
    pub good: Good,
    pub requested: u32,
    pub filled: u32,
    pub paid: statecraft_sim::Money,
    pub day: u64,
    pub arrival: Option<(u64, u64)>,
    pub error: Option<String>,
}
impl OrderFeedback {
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &mut self,
        w: &World,
        province: statecraft_sim::ProvinceId,
        good: Good,
        requested: u32,
        imported_before: u32,
        treasury_before: statecraft_sim::Money,
        shipments_before: usize,
        error: Option<String>,
    ) {
        self.revision = self.revision.wrapping_add(1);
        let c = &w.countries[w.player().0 as usize];
        let mut arrival = None;
        for s in w
            .shipments
            .iter()
            .skip(shipments_before)
            .filter(|s| s.to_province == Some(province) && s.good == good)
        {
            arrival = Some(
                arrival.map_or((s.arrives, s.arrives), |(first, last): (u64, u64)| {
                    (first.min(s.arrives), last.max(s.arrives))
                }),
            );
        }
        self.last = Some(OrderReceipt {
            province,
            good,
            requested,
            filled: c.report.imported[good].saturating_sub(imported_before),
            paid: treasury_before - c.treasury,
            day: w.day,
            arrival,
            error,
        });
    }
}
pub(crate) fn receipt(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    feedback: Option<&OrderFeedback>,
    good: Option<Good>,
) {
    let Some(r) = feedback
        .and_then(|f| f.last.as_ref())
        .filter(|r| good.is_none_or(|g| g == r.good))
    else {
        return;
    };
    parent
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::all(px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(if r.error.is_some() { WARM } else { POS }),
        ))
        .with_children(|box_| {
            if let Some(error) = &r.error {
                bold(box_, "Order NOT placed · nothing charged", 13., WARM);
                label(box_, error, 12., INK2);
            } else {
                bold(
                    box_,
                    if r.filled < r.requested {
                        "Order partly filled"
                    } else {
                        "Order placed"
                    },
                    13.,
                    POS,
                );
                label(
                    box_,
                    format!(
                        "{} {} → {} · paid {}",
                        statecraft_sim::calibration::tonnes(u64::from(r.filled)),
                        r.good.name().to_lowercase(),
                        w.provinces[r.province.0 as usize].name,
                        money(r.paid)
                    ),
                    12.,
                    INK,
                );
                if let Some((first, last)) = r.arrival {
                    label(
                        box_,
                        if w.day >= last {
                            format!("Delivered by day {last} into your state stockpile.")
                        } else if first == last {
                            format!(
                                "Arrives day {first} · {} days remaining",
                                first.saturating_sub(w.day)
                            )
                        } else {
                            format!("Arrives between days {first} and {last}")
                        },
                        12.,
                        INK2,
                    );
                }
                label(box_, format!("Ordered on day {}", r.day), 11., MUTED);
            }
        });
}
pub(crate) fn industry_used(w: &World, province: statecraft_sim::ProvinceId, good: Good) -> u64 {
    let p = &w.provinces[province.0 as usize];
    statecraft_sim::Industry::ALL
        .into_iter()
        .map(|i| {
            i.recipe_on(w.map)
                .inputs
                .iter()
                .filter(|(g, _)| *g == good)
                .map(|(_, q)| u64::from(*q) * u64::from(p.last_batches[i.index()]))
                .sum::<u64>()
        })
        .sum()
}

#[cfg(test)]
mod order_tests {
    use super::*;
    #[test]
    fn failed_order_records_no_charge_and_success_reports_actual_fill_and_eta() {
        let mut w = statecraft_sim::earth_world();
        let actor = w.player();
        let province = w.provinces.iter().find(|p| p.owner == actor).unwrap().id;
        let mut sim = statecraft_sim::Simulation::new(w.clone());
        let mut feedback = OrderFeedback::default();
        let before = sim.world.clone();
        let treasury = w.countries[actor.0 as usize].treasury;
        let error = sim
            .command(statecraft_sim::Command::Purchase {
                actor,
                province,
                good: Good::Steel,
                amount: 1,
                stockpile: true,
            })
            .unwrap_err();
        feedback.record(
            &sim.world,
            province,
            Good::Steel,
            1,
            0,
            treasury,
            0,
            Some(error),
        );
        assert_eq!(sim.world, before);
        assert!(feedback.last.as_ref().unwrap().error.is_some());
        assert_eq!(feedback.last.as_ref().unwrap().paid, 0);
        w.provinces[province.0 as usize].ports = 1;
        let good = Good::ALL
            .into_iter()
            .find(|g| availability(&w, province, *g).is_ok_and(|n| n > 0))
            .unwrap();
        let imported = w.countries[actor.0 as usize].report.imported[good];
        let shipments = w.shipments.len();
        let mut sim = statecraft_sim::Simulation::new(w);
        sim.command(statecraft_sim::Command::Purchase {
            actor,
            province,
            good,
            amount: 1,
            stockpile: true,
        })
        .unwrap();
        feedback.record(
            &sim.world, province, good, 1, imported, treasury, shipments, None,
        );
        let receipt = feedback.last.as_ref().unwrap();
        assert_eq!(receipt.filled, 1);
        assert_eq!(receipt.paid, sim.world.market.prices[good]);
        assert!(receipt.arrival.unwrap().0 > sim.world.day);
    }
    #[test]
    fn industrial_use_is_derived_from_actual_completed_batches() {
        let mut w = statecraft_sim::small_world();
        let p = statecraft_sim::ProvinceId(0);
        w.provinces[0].last_batches.fill(0);
        assert_eq!(industry_used(&w, p, Good::Steel), 0);
        let i = statecraft_sim::Industry::ToolWorks;
        w.provinces[0].last_batches[i.index()] = 3;
        let per_batch = i
            .recipe_on(w.map)
            .inputs
            .iter()
            .find(|(g, _)| *g == Good::Steel)
            .unwrap()
            .1;
        assert_eq!(industry_used(&w, p, Good::Steel), u64::from(per_batch) * 3);
    }
}

/// Materials a build in `province` still lacks after its state stockpile, market
/// stock and cargo already on the way.
pub(crate) fn missing(
    w: &World,
    province: statecraft_sim::ProvinceId,
    build: statecraft_sim::Build,
) -> statecraft_sim::Inventory {
    let p = &w.provinces[province.0 as usize];
    let need = build.materials_on(w.map, p.level_of(build));
    let stock = w.province_stock(province);
    let reserve = w.province_reserve(province);
    statecraft_sim::PerGood(std::array::from_fn(|g| {
        let good = Good::ALL[g];
        let have =
            u64::from(stock[g]) + u64::from(reserve[g]) + w.province_incoming(province, good);
        (u64::from(need[g]).saturating_sub(have)).min(u64::from(u32::MAX)) as u32
    }))
}
