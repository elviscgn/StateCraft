//! Read-only purchase and private production estimates. Execution remains the
//! simulation's paid command; opportunities never influence AI or world state.
use crate::{
    navigation::Navigation,
    runtime::{Action, Game},
    ui::*,
};
use bevy::prelude::*;
use statecraft_sim::{Good, World};

/// A private, read-only producer estimate. Nothing here enters AI scoring,
/// orders or the accounts; quoted margins assume the whole batch actually sells.
pub(crate) struct Opportunities<'a> {
    world: &'a World,
    pub province: statecraft_sim::ProvinceId,
    workers: u32,
    power: u32,
}
pub(crate) struct Opportunity {
    pub revenue: i64,
    pub inputs: i64,
    pub wages: i64,
    pub tax: i64,
    pub net: i64,
    pub margin_bp: i64,
    pub hint: &'static str,
    pub reason: String,
}
impl Opportunities<'_> {
    pub fn for_player(
        world: &World,
        selected: statecraft_sim::ProvinceId,
    ) -> Option<Opportunities<'_>> {
        let owner = world.player();
        let p = world
            .provinces
            .get(selected.0 as usize)
            .filter(|p| p.owner == owner)
            .or_else(|| world.provinces.iter().find(|p| p.owner == owner))?;
        Some(Opportunities {
            world,
            province: p.id,
            workers: world.workers(p.id).saturating_sub(p.workers_used),
            power: (if world.day == 0 {
                p.energy
            } else {
                p.power_output
            })
            .saturating_sub(p.energy_used),
        })
    }

    pub fn estimate(&self, good: Good) -> Opportunity {
        use statecraft_sim::{Build, Industry, enterprise, society};
        let w = self.world;
        let owner = w.player();
        let c = &w.countries[owner.0 as usize];
        let industry = Industry(good);
        let r = industry.recipe_on(w.map);
        let revenue = i64::from(r.output_amount) * w.market.prices[good];
        let inputs: i64 = r
            .inputs
            .iter()
            .map(|(g, q)| i64::from(*q) * w.market.prices[*g])
            .sum();
        let before_tax = enterprise::batch_margin(w, industry, owner);
        let wages = revenue - inputs - before_tax;
        let tax = c.policy.tax_on(revenue);
        let net = before_tax - tax;
        let margin_bp = (i128::from(net) * 10_000 / i128::from(revenue.max(1))) as i64;
        let batches = society::batches_for(1, c.society.capacity_permille()).max(1);
        let crew = society::workers_per_batch(r.workers, c.labour()) * batches;
        let stock = w.province_stock(self.province);
        let missing: Vec<_> = r
            .inputs
            .iter()
            .filter(|(g, q)| stock[*g] < *q)
            .map(|(g, _)| g.name().to_lowercase())
            .collect();
        let (hint, reason) = if net <= 0 {
            ("Break-even check", "At current quotes, sales do not exceed the cost of recipe inputs, your wages and sales tax.".into())
        } else if let Err(reason) =
            w.build_site_quote(owner, self.province, Build::Industry(industry))
        {
            ("Site requirement", reason)
        } else if self.power < r.energy * batches {
            (
                "Power capacity",
                format!(
                    "One extra level would need about {} MW at full batches; only {} MW is spare here today.",
                    r.energy * batches,
                    self.power
                ),
            )
        } else if self.workers < crew {
            (
                "Workforce",
                format!(
                    "One extra level would need about {crew} workers at your productivity; {} are unused here today.",
                    self.workers
                ),
            )
        } else if !missing.is_empty() {
            (
                "Input stock",
                format!(
                    "On-hand stock here is short of a batch of {}. This estimate values those inputs at current quotes, excluding import tariffs.",
                    missing.join(", ")
                ),
            )
        } else {
            ("Quote estimate", "This is a margin on one batch if sold. It does not predict buyers, sales volume or future prices.".into())
        };
        Opportunity {
            revenue,
            inputs,
            wages,
            tax,
            net,
            margin_bp,
            hint,
            reason,
        }
    }

    pub fn detail(&self, parent: &mut ChildSpawnerCommands, good: Good) {
        let w = self.world;
        let estimate = self.estimate(good);
        let r = statecraft_sim::Industry(good).recipe_on(w.map);
        section(
            parent,
            "Your production opportunity",
            Some(w.countries[w.player().0 as usize].name.clone()),
        );
        bold(
            parent,
            format!("{} estimated margin", estimate.margin()),
            15.,
            estimate.color(),
        );
        label(
            parent,
            format!(
                "{} net per {} batch if sold at this quote · {}.",
                money(estimate.net),
                statecraft_sim::calibration::item_count(u64::from(r.output_amount)),
                w.provinces[self.province.0 as usize].name
            ),
            12.,
            INK2,
        );
        label(
            parent,
            format!("{} · {}", estimate.hint, estimate.reason),
            12.,
            MUTED,
        );
        label(
            parent,
            format!(
                "Sale {} − inputs {} − wages {} − sales tax {}. Before import tariffs, maintenance, power supply and construction costs. Prices can change during the {}-day build.",
                money(estimate.revenue),
                money(estimate.inputs),
                money(estimate.wages),
                money(estimate.tax),
                statecraft_sim::Build::Industry(statecraft_sim::Industry(good)).days_on(w.map)
            ),
            12.,
            MUTED,
        );
    }
}
impl Opportunity {
    pub fn margin(&self) -> String {
        format!("{:+.1}%", self.margin_bp as f64 / 100.)
    }
    pub fn color(&self) -> Color {
        if self.net < 0 {
            WARM
        } else if self.net > 0 {
            POS
        } else {
            MUTED
        }
    }
}

#[cfg(test)]
mod opportunity_tests {
    use super::*;
    use statecraft_sim::{Industry, ProvinceId};

    #[test]
    fn rising_input_costs_wages_and_tax_reduce_the_players_margin_without_changing_rules() {
        let mut world = statecraft_sim::small_world();
        let player = world.player();
        world.market.prices[Good::Steel] = 1_000;
        world.market.prices[Good::IronOre] = 1;
        let before = world.clone();
        let initial = Opportunities::for_player(&world, ProvinceId(0))
            .unwrap()
            .estimate(Good::Steel);
        assert!(initial.net > 0);
        for good in Good::ALL {
            let _ = Opportunities::for_player(&world, ProvinceId(0))
                .unwrap()
                .estimate(good);
        }
        assert_eq!(
            world, before,
            "viewing opportunities cannot alter money, goods or the AI"
        );
        world.countries[player.0 as usize].policy.tax = 400;
        let taxed = Opportunities::for_player(&world, ProvinceId(0))
            .unwrap()
            .estimate(Good::Steel);
        assert!(taxed.net < initial.net);
        world.countries[player.0 as usize].wage *= 2;
        let higher_wages = Opportunities::for_player(&world, ProvinceId(0))
            .unwrap()
            .estimate(Good::Steel);
        assert!(higher_wages.net < taxed.net);
        world.market.prices[Good::IronOre] = 10_000;
        let loss = Opportunities::for_player(&world, ProvinceId(0))
            .unwrap()
            .estimate(Good::Steel);
        assert!(loss.net < 0 && loss.margin_bp < 0);
        assert_eq!(loss.hint, "Break-even check");
    }

    #[test]
    fn estimates_stay_personal_and_profitable_locked_industries_are_not_recommended() {
        let mut world = statecraft_sim::earth_world();
        let player = world.player();
        let foreign = world
            .provinces
            .iter()
            .find(|p| p.owner != player)
            .unwrap()
            .id;
        world.market.prices[Good::Cars] *= 4;
        let context = Opportunities::for_player(&world, foreign).unwrap();
        assert_eq!(world.provinces[context.province.0 as usize].owner, player);
        let cars = context.estimate(Good::Cars);
        assert!(cars.net > 0);
        assert_eq!(cars.hint, "Site requirement");
        assert!(cars.reason.contains("skills"));
        let c = &world.countries[player.0 as usize];
        assert_eq!(
            cars.wages,
            statecraft_sim::economy::batch_pay(
                Industry(Good::Cars).recipe().workers,
                c.labour(),
                c.wage
            )
        );
        let other = world.provinces[foreign.0 as usize].owner;
        world.countries[other.0 as usize].wage *= 2;
        assert_eq!(
            Opportunities::for_player(&world, foreign)
                .unwrap()
                .estimate(Good::Cars)
                .net,
            cars.net
        );
    }
}

pub(crate) fn availability(
    w: &World,
    province: statecraft_sim::ProvinceId,
    good: Good,
) -> Result<u32, &'static str> {
    w.purchase_quote(
        w.player(),
        province,
        good,
        statecraft_sim::lanes::PURCHASE_MAX,
    )
    .map(|q| q.amount)
}

/// Where an order arrives: the selected province when it is yours, otherwise
/// your capital, so you can buy while looking at another country.
pub(crate) fn delivery(w: &World, game: &Game) -> statecraft_sim::ProvinceId {
    let me = w.player();
    if w.provinces[game.selected.0 as usize].owner == me {
        return game.selected;
    }
    w.countries[me.0 as usize]
        .army
        .capital
        .filter(|p| w.provinces[p.0 as usize].owner == me)
        .or_else(|| w.provinces.iter().find(|p| p.owner == me).map(|p| p.id))
        .unwrap_or(game.selected)
}

/// Large orders: buy what is spare now, and foreign works make the rest.
fn standing_orders(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    to: statecraft_sim::ProvinceId,
    good: Good,
) {
    let kept = w.countries[w.player().0 as usize]
        .policy
        .keep_home
        .contains(&good);
    section(parent, "Exports", None);
    label(
        parent,
        if kept {
            "Kept at home: your firms do not sell this abroad. What they make stays for your own plants and construction."
        } else {
            "Your firms sell stock above their working needs abroad. Keep it at home to hold it for your own plants and construction (they still pay to store a large surplus). Items on a standing order are never exported."
        },
        11.,
        MUTED,
    );
    control(
        parent,
        if kept {
            "Allow exports again"
        } else {
            "Keep at home"
        },
        Action::KeepHome(good, !kept),
        Val::Auto,
        Style::Segment,
        None,
        None,
    );
    section(parent, "Standing order", None);
    label(
        parent,
        format!(
            "Delivered to {}. Buys what is spare abroad now and keeps the rest on order. Foreign works see the order as demand and make it; each day the order buys what they made, at the world price.",
            w.provinces[to.0 as usize].name
        ),
        11.,
        MUTED,
    );
    parent
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(4),
            row_gap: px(4),
            ..default()
        })
        .with_children(|row| {
            for quantity in [5_000, 20_000, 100_000, 500_000] {
                control(
                    row,
                    &format!(
                        "Order {}",
                        statecraft_sim::calibration::item_count(u64::from(quantity))
                    ),
                    Action::OrderImport(good, quantity),
                    Val::Auto,
                    Style::Segment,
                    None,
                    None,
                );
            }
        });
    let me = w.player();
    for o in w
        .import_orders
        .iter()
        .filter(|o| o.actor == me && o.good == good)
    {
        parent
            .spawn(Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                label(
                    r,
                    format!(
                        "{} still owed to {} ({})",
                        statecraft_sim::calibration::item_count(u64::from(o.remaining)),
                        w.provinces[o.province.0 as usize].name,
                        if o.stockpile {
                            "stockpile"
                        } else {
                            "market stock"
                        }
                    ),
                    12.,
                    INK2,
                );
                control(
                    r,
                    "Cancel",
                    Action::CancelImport(good, o.province),
                    Val::Auto,
                    Style::Segment,
                    None,
                    None,
                );
            });
    }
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
    let to = delivery(w, game);
    let p = &w.provinces[to.0 as usize];
    if to != game.selected {
        label(parent, format!("Delivered to {}", p.name), 12., INK2);
    }
    let item_count = statecraft_sim::calibration::item_count;
    ledger(
        parent,
        "Your state stockpile",
        item_count(u64::from(w.province_reserve(p.id)[good])),
        INK,
    );
    ledger(
        parent,
        "Market stock here",
        item_count(u64::from(w.province_stock(p.id)[good])),
        INK2,
    );
    ledger(
        parent,
        "Used by industry today",
        item_count(industry_used(w, p.id, good)),
        INK2,
    );
    if let Some(job) = &p.construction {
        let materials = job.build.materials_on(w.map, p.level_of(job.build));
        if materials[good] > 0 {
            label(
                parent,
                format!(
                    "{} used when {} construction started",
                    item_count(u64::from(materials[good])),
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
        item_count(incoming),
        if incoming > 0 { POS } else { MUTED },
    );
    let arrival = w
        .shipments
        .iter()
        .filter(|s| s.to_province == Some(p.id) && s.good == good)
        .map(|s| s.arrives)
        .min();
    label(
        parent,
        arrival.map_or_else(
            || "No incoming delivery scheduled.".into(),
            |arrives| {
                format!(
                    "Next delivery: day {arrives} · {} days remaining",
                    arrives.saturating_sub(w.day)
                )
            },
        ),
        12.,
        if arrival.is_some() { POS } else { MUTED },
    );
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
            for quantity in [1, 5, 10, 25, 100, 500, 1_000, 2_000] {
                control(
                    row,
                    &statecraft_sim::calibration::item_count(u64::from(quantity)),
                    Action::OrderAmount(quantity),
                    Val::Auto,
                    Style::Segment,
                    None,
                    None,
                );
            }
        });
    let available = availability(w, to, good);
    let reason = match available {
        Ok(max) if max >= amount => None,
        Ok(_) => Some("Choose a smaller order or wait for more shipping capacity and supply."),
        Err(reason) => Some(reason),
    };
    label(
        parent,
        available.map_or_else(
            |_| "No supply available to order now.".into(),
            |max| {
                format!(
                    "{} available to order now",
                    statecraft_sim::calibration::item_count(u64::from(max))
                )
            },
        ),
        12.,
        MUTED,
    );
    let id = control(
        parent,
        &format!(
            "Buy {} · {}",
            statecraft_sim::calibration::item_count(u64::from(amount)),
            money(
                w.purchase_quote(w.player(), to, good, amount)
                    .map_or(w.market.prices[good] * i64::from(amount), |q| q.cost)
            )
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
    if let Ok(quote) = w.purchase_quote(w.player(), game.selected, good, amount)
        && quote.premium_amount > 0
    {
        label(
            parent,
            format!(
                "Includes {} at the priority price (2× spot).",
                item_count(u64::from(quote.premium_amount))
            ),
            12.,
            WARM,
        );
    }
    standing_orders(parent, w, to, good);
    receipt(parent, w, feedback, Some(good));
    supplier_access(parent, w, good);

    label(
        parent,
        "Regular surplus is bought at spot. Bidding for suppliers’ working stock costs twice spot and leaves their next day’s needs. The button shows the payable quote; cargo takes time to arrive.",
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
        w.provinces[target.0 as usize].ports = 0;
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
                        statecraft_sim::calibration::item_count(u64::from(r.filled)),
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
                .map(|(_, q)| u64::from(*q) * u64::from(p.industry_batches(i)))
                .sum::<u64>()
        })
        .sum::<u64>()
        + statecraft_sim::goods::MACHINE_TOOL_WORKSHOP
            .inputs
            .iter()
            .filter(|(g, _)| *g == good)
            .map(|(_, q)| u64::from(*q) * u64::from(p.workshop_last_batches))
            .sum::<u64>()
}

#[cfg(test)]
mod order_tests {
    use super::*;
    #[test]
    fn failed_order_records_no_charge_and_success_reports_actual_fill_and_eta() {
        let mut w = statecraft_sim::earth_world();
        let actor = w.player();
        let province = w.provinces.iter().find(|p| p.owner == actor).unwrap().id;
        w.provinces[province.0 as usize].ports = 0;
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

/// Global stock and reachable supply are different. List real remote holders and
/// expose the same paid lane command as Trade instead of a dead-end buy button.
fn supplier_access(parent: &mut ChildSpawnerCommands, w: &World, good: Good) {
    let Some(f) = &w.local_freight else {
        return;
    };
    let actor = w.player();
    let global: u64 = f
        .warehouses()
        .iter()
        .map(|h| u64::from(h.stock[good]))
        .sum();
    section(
        parent,
        "Find suppliers",
        Some(statecraft_sim::calibration::item_count(global)),
    );
    label(
        parent,
        "Worldwide market stock. Any trading partner can ship to you; sanctions and war block it.",
        11.,
        MUTED,
    );
    let mut suppliers: Vec<_> = w
        .countries
        .iter()
        .filter(|c| c.id != actor)
        .map(|c| {
            let stock: u64 = f
                .warehouses()
                .iter()
                .filter(|h| h.owner == c.id && !w.besieged(h.province))
                .map(|h| {
                    u64::from(
                        h.stock[good]
                            .saturating_sub(w.province_target(h.province)[good].div_ceil(5)),
                    )
                })
                .sum();
            (c, stock)
        })
        .filter(|(_, n)| *n > 0)
        .collect();
    suppliers.sort_by_key(|(c, n)| (std::cmp::Reverse(*n), c.id.0));
    if suppliers.is_empty() {
        label(
            parent,
            "No foreign warehouse can offer this item above its next day's needs. A higher bid cannot create goods; producers need inputs, power and time.",
            12.,
            WARM,
        );
    }
    for (c, n) in suppliers.iter().take(4) {
        let route = w
            .routes
            .iter()
            .find(|r| (r.a == actor && r.b == c.id) || (r.b == actor && r.a == c.id));
        let status = if !c.trade_open || !statecraft_sim::policy::may_trade(w, actor, c.id) {
            "trade restricted"
        } else if route.is_none() {
            "ships direct"
        } else if route.is_some_and(|r| !r.enabled) {
            "lane closed"
        } else {
            "connected"
        };
        label(
            parent,
            format!(
                "{} · up to {} · {status}",
                c.name,
                statecraft_sim::calibration::item_count(*n)
            ),
            12.,
            INK2,
        );
    }
}
