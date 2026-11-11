//! Every factory on one page: short cards of icons and numbers, each saying what
//! it makes, what it is short of, and how to grow it. Presentation only.
use crate::{
    construction::{Facility, Layout},
    facility_inspector::{cause, status_line},
    icons::{Icons, good_art},
    runtime::Action,
    ui::{
        ACCENT, CARD, INK, INK2, LINE, MUTED, POS, Style, WARM, art, bold, button, control, icon,
        label, money,
    },
};
use bevy::prelude::*;
use statecraft_sim::{
    Bottleneck, Build, Good, PowerKind, World, calibration::item_count, plant_freight::Terminal,
};

/// A plant the market has stopped is working as intended, so it gets a quiet
/// note instead of a warning.
fn market_pause(status: Bottleneck) -> Option<&'static str> {
    match status {
        Bottleneck::Demand => Some("Paused · no buyers right now"),
        Bottleneck::Unprofitable => Some("Paused · would lose money"),
        _ => None,
    }
}

fn is_factory(build: Build) -> bool {
    matches!(build, Build::Industry(_) | Build::MachineToolWorkshop)
}

fn chip(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    key: &str,
    text: impl Into<String>,
    colour: Color,
) {
    parent
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(4),
                padding: UiRect::axes(px(7), px(3)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(Color::BLACK.with_alpha(0.28)),
        ))
        .with_children(|c| {
            icon(c, icons, key, 12., colour);
            bold(c, text.into(), 11., INK2);
        });
}

fn strip(parent: &mut ChildSpawnerCommands, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn(Node {
            width: percent(100),
            align_items: AlignItems::Center,
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(6),
            row_gap: px(6),
            ..default()
        })
        .with_children(build);
}

fn progress(parent: &mut ChildSpawnerCommands, value: u32, full: u32, colour: Color) {
    parent
        .spawn((
            Node {
                width: percent(100),
                height: px(8),
                flex_shrink: 0.,
                border_radius: BorderRadius::all(px(4)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(LINE),
        ))
        .with_children(|track| {
            track.spawn((
                Node {
                    width: percent((value as f32 / full.max(1) as f32 * 100.).clamp(0., 100.)),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(colour),
            ));
        });
}

/// Everything held, as a row of icons and counts, most valuable first.
pub fn stock_strip(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    stock: &statecraft_sim::PerGood<u64>,
) {
    let mut held: Vec<Good> = Good::ALL.into_iter().filter(|g| stock[*g] > 0).collect();
    held.sort_by_key(|g| std::cmp::Reverse(stock[*g] as i64 * w.market.prices[*g]));
    strip(parent, |s| {
        for good in held {
            s.spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(5),
                    padding: UiRect::axes(px(7), px(3)),
                    border_radius: BorderRadius::all(px(7)),
                    ..default()
                },
                BackgroundColor(Color::BLACK.with_alpha(0.28)),
            ))
            .with_children(|item| {
                art(item, icons, good_art(good), 24., 24.);
                bold(item, item_count(stock[good]), 12., INK);
            });
        }
    });
}

/// One building's production lines that are open today.
fn open_lines<'a>(layout: &'a Layout, f: &'a Facility, day: u64) -> Vec<&'a Facility> {
    std::iter::once(f)
        .chain(layout.annexes(f))
        .filter(|line| line.ready_day <= day)
        .collect()
}

fn terminals(layout: &Layout, f: &Facility, day: u64) -> Vec<Terminal> {
    open_lines(layout, f, day)
        .into_iter()
        .map(|line| layout.terminal(line))
        .collect()
}

fn status_of(w: &World, terminals: &[Terminal]) -> Bottleneck {
    let all = terminals.iter().map(|t| {
        w.plant_freight
            .depot_index(*t)
            .map_or(Bottleneck::Idle, |d| w.plant_freight.depots[d].status)
    });
    all.clone()
        .find(|s| *s != Bottleneck::Operating)
        .or_else(|| all.last())
        .unwrap_or(Bottleneck::Idle)
}

fn held(w: &World, terminals: &[Terminal], good: Good) -> u32 {
    terminals
        .iter()
        .map(|t| match w.plant_freight.depot_index(*t) {
            Some(d) => w.plant_freight.depots[d].stock[good],
            None => w.province_stock(t.province)[good],
        })
        .sum()
}

pub fn page(parent: &mut ChildSpawnerCommands, w: &World, icons: &Icons, layout: &Layout) {
    let me = w.player();
    let mut factories: Vec<&Facility> = layout
        .facilities
        .iter()
        .filter(|f| {
            is_factory(f.build)
                && !layout.is_annex(f)
                && !layout.closed(w, f)
                && w.provinces[f.province.0 as usize].owner == me
        })
        .collect();
    // Real problems first, then running plants, then those the market has paused.
    factories.sort_by_key(|f| {
        let status = status_of(w, &terminals(layout, f, w.day));
        let rank = match status {
            Bottleneck::Operating => 1,
            _ if market_pause(status).is_some() => 2,
            _ => 0,
        };
        (rank, f.id)
    });
    let mine = || w.provinces.iter().filter(|p| p.owner == me);
    let used: u32 = mine().map(|p| p.workers_used).sum();
    let workers: u32 = mine().map(|p| w.workers(p.id)).sum();
    let power_used: u32 = mine().map(|p| p.energy_used).sum();
    let power: u32 = mine().map(|p| p.power_output).sum();
    let steel: u32 = mine()
        .map(|p| w.province_reserve(p.id)[Good::Steel] + w.province_stock(p.id)[Good::Steel])
        .sum();
    strip(parent, |s| {
        chip(
            s,
            icons,
            "industry",
            format!("{} factories", factories.len()),
            ACCENT,
        );
        chip(
            s,
            icons,
            "skills",
            format!("{used} / {workers} workers"),
            ACCENT,
        );
        chip(
            s,
            icons,
            "energy",
            format!("{power_used} / {power} MW"),
            ACCENT,
        );
        chip(
            s,
            icons,
            "industry",
            format!("{} steel", item_count(u64::from(steel))),
            ACCENT,
        );
    });
    let reserve = w.country_reserve(me);
    let mut total = w.country_stock(me);
    for good in Good::ALL {
        total[good] += reserve[good];
    }
    stock_strip(parent, w, icons, &total);
    if factories.is_empty() {
        label(
            parent,
            "No factories yet. Place one from Build › Industry.",
            13.,
            MUTED,
        );
    }
    parent
        .spawn(Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(10),
            row_gap: px(10),
            ..default()
        })
        .with_children(|grid| {
            for f in factories {
                card(grid, w, icons, layout, f);
            }
        });
    power_cards(parent, w, icons);
}

/// What the materials in a building are worth at today's prices.
fn worth(w: &World, build: Build, levels: u16) -> String {
    format!(
        "Worth {}",
        money(build.worth_on(w.map, levels, &w.market.prices))
    )
}

/// Every power plant, each with its own upgrade.
fn power_cards(parent: &mut ChildSpawnerCommands, w: &World, icons: &Icons) {
    let me = w.player();
    parent
        .spawn(Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(10),
            row_gap: px(10),
            ..default()
        })
        .with_children(|grid| {
            for p in w.provinces.iter().filter(|p| p.owner == me) {
                for kind in PowerKind::ALL {
                    let mw = p.generation[kind.index()];
                    if mw == 0 {
                        continue;
                    }
                    let build = Build::PowerPlant(kind);
                    let level = p.level_of(build);
                    let next = build.materials_on(w.map, level)[Good::Steel];
                    grid.spawn((
                        Node {
                            flex_grow: 1.,
                            flex_basis: percent(45),
                            min_width: px(340),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(10),
                            padding: UiRect::all(px(14)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(12)),
                            ..default()
                        },
                        BackgroundColor(CARD),
                        BorderColor::all(LINE),
                    ))
                    .with_children(|card| {
                        bold(card, kind.name().split(" (").next().unwrap_or(""), 15., INK);
                        strip(card, |s| {
                            chip(s, icons, "provinces", p.name.clone(), ACCENT);
                            chip(
                                s,
                                icons,
                                "industry",
                                format!("{level} levels in all"),
                                ACCENT,
                            );
                            chip(s, icons, "energy", format!("{mw} MW"), ACCENT);
                            chip(s, icons, "industry", worth(w, build, level), ACCENT);
                        });
                        control(
                            card,
                            &format!("Upgrade · {next} steel · +24 MW"),
                            Action::UpgradePower(p.id.0, kind),
                            percent(100),
                            Style::Primary,
                            None,
                            None,
                        );
                    });
                }
            }
        });
}

fn card(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    layout: &Layout,
    f: &Facility,
) {
    let p = &w.provinces[f.province.0 as usize];
    let c = &w.countries[p.owner.0 as usize];
    let anchor = layout.terminal(f);
    let recipe = anchor.recipe(w.map).expect("a factory has a recipe");
    let lines = terminals(layout, f, w.day);
    let capacity = c.society.capacity_permille();
    let full: u32 = lines.iter().map(|t| t.batches(capacity)).sum();
    let ran: u32 = lines
        .iter()
        .filter_map(|t| w.plant_freight.depot_index(*t))
        .map(|d| w.plant_freight.depots[d].last_batches)
        .sum();
    let status = status_of(w, &lines);
    let building = f.ready_day > w.day;
    let healthy = status == Bottleneck::Operating;
    let paused = market_pause(status);
    let colour = if building {
        ACCENT
    } else if healthy {
        POS
    } else if paused.is_some() {
        MUTED
    } else {
        WARM
    };
    let opening = layout
        .annexes(f)
        .filter(|a| a.ready_day > w.day)
        .map(|a| a.ready_day - w.day)
        .max();
    parent
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: percent(45),
                min_width: px(340),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                padding: UiRect::all(px(14)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(LINE),
        ))
        .with_children(|card| {
            card.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(12),
                ..default()
            })
            .with_children(|top| {
                top.spawn((
                    Node {
                        padding: UiRect::all(px(6)),
                        border_radius: BorderRadius::all(px(10)),
                        flex_shrink: 0.,
                        ..default()
                    },
                    BackgroundColor(Color::BLACK.with_alpha(0.3)),
                ))
                .with_children(|tile| art(tile, icons, good_art(recipe.output), 48., 48.));
                top.spawn(Node {
                    flex_grow: 1.,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(5),
                    ..default()
                })
                .with_children(|t| {
                    bold(t, recipe.name, 15., INK);
                    strip(t, |s| {
                        chip(s, icons, "provinces", p.name.clone(), ACCENT);
                        chip(
                            s,
                            icons,
                            "industry",
                            format!("Level {}", lines.len().max(1)),
                            ACCENT,
                        );
                        let crew =
                            statecraft_sim::society::workers_per_batch(recipe.workers, c.labour());
                        chip(s, icons, "skills", (ran * crew).to_string(), ACCENT);
                        chip(
                            s,
                            icons,
                            "energy",
                            format!("{} MW", ran * recipe.energy),
                            ACCENT,
                        );
                        chip(
                            s,
                            icons,
                            "industry",
                            worth(w, f.build, lines.len() as u16),
                            ACCENT,
                        );
                    });
                });
            });
            if building {
                bold(
                    card,
                    format!("Opens in {} days", f.ready_day - w.day),
                    13.,
                    ACCENT,
                );
                return;
            }
            strip(card, |r| {
                for (i, &(good, per_batch)) in recipe.inputs.iter().enumerate() {
                    if i > 0 {
                        bold(r, "+", 14., MUTED);
                    }
                    let need = per_batch * full;
                    let have = held(w, &lines, good);
                    art(r, icons, good_art(good), 26., 26.);
                    bold(
                        r,
                        format!(
                            "{}/{}",
                            item_count(u64::from(have)),
                            item_count(u64::from(need))
                        ),
                        13.,
                        if have >= need { POS } else { WARM },
                    );
                }
                if !recipe.inputs.is_empty() {
                    bold(r, "=", 14., MUTED);
                }
                art(r, icons, good_art(recipe.output), 26., 26.);
                bold(
                    r,
                    format!("{} a day", recipe.output_amount * full),
                    13.,
                    INK,
                );
            });
            if !healthy && paused.is_none() {
                card.spawn((
                    Node {
                        width: percent(100),
                        align_items: AlignItems::Center,
                        column_gap: px(6),
                        padding: UiRect::axes(px(10), px(6)),
                        border_radius: BorderRadius::all(px(8)),
                        ..default()
                    },
                    BackgroundColor(WARM.with_alpha(0.16)),
                ))
                .with_children(|alert| {
                    if let Bottleneck::Input(good) = status {
                        bold(alert, "Needs more", 12., WARM);
                        art(alert, icons, good_art(good), 18., 18.);
                        bold(alert, good.name().to_lowercase(), 12., WARM);
                    } else {
                        bold(alert, status_line(cause(status)), 12., WARM);
                    }
                });
            }
            card.spawn(Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            })
            .with_children(|b| {
                progress(b, ran, full, colour);
                if let Some(note) = paused {
                    bold(b, note, 12., MUTED);
                }
                label(
                    b,
                    match opening {
                        Some(days) => {
                            format!("{ran} / {full} batches today · new line in {days} days")
                        }
                        None => format!(
                            "{ran} / {full} batches today · next level +{} a day",
                            recipe.output_amount * full / lines.len().max(1) as u32
                        ),
                    },
                    11.,
                    MUTED,
                );
            });
            card.spawn(Node {
                width: percent(100),
                column_gap: px(8),
                ..default()
            })
            .with_children(|actions| {
                if matches!(f.build, Build::Industry(_)) {
                    let next = f.build.materials_on(w.map, p.level_of(f.build))[Good::Steel];
                    actions
                        .spawn(Node {
                            flex_grow: 1.,
                            ..default()
                        })
                        .with_children(|slot| {
                            control(
                                slot,
                                &format!("Upgrade · {next} steel"),
                                Action::UpgradeFacility(f.id),
                                percent(100),
                                if healthy {
                                    Style::Primary
                                } else {
                                    Style::Segment
                                },
                                None,
                                None,
                            );
                        });
                }
                button(actions, "View", Action::InspectFacility(f.id), px(72), None);
            });
        });
}
