//! Placement toolbar and inspector overlay. It holds no simulation state: it only
//! describes `Construction` and offers the paid validator's result honestly.
use crate::{
    construction::{Construction, Selection, Tool, length},
    ground::Land,
    runtime::{Action, Game},
    ui::{CARD, INK, INK2, LINE, MUTED, WARM, bold, button, label, number},
};
use bevy::prelude::*;

#[derive(Component)]
pub struct Bar;

const LEFT: f32 = 192.;
const TOP: f32 = 128.;
const WIDTH: f32 = 560.;
const HEIGHT: f32 = 92.;

/// Screen rectangle occupied by the overlay while it has something to show.
pub fn covers(state: &Construction, p: Vec2, _size: Vec2) -> bool {
    visible(state) && p.x >= LEFT && p.x <= LEFT + WIDTH && p.y >= TOP && p.y <= TOP + HEIGHT
}
fn visible(state: &Construction) -> bool {
    state.tool.is_some() || state.selection.is_some()
}
pub fn setup(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(LEFT),
            top: px(TOP),
            width: px(WIDTH),
            min_height: px(HEIGHT),
            padding: UiRect::all(px(14)),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(8)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(CARD),
        BorderColor::all(LINE),
        GlobalZIndex(4),
        Bar,
        crate::input::PointerRegion::Overlay,
    ));
}
pub fn refresh(
    mut commands: Commands,
    game: Res<Game>,
    state: Res<Construction>,
    land: Res<Land>,
    mut bars: Query<(Entity, &mut Node), With<Bar>>,
    mut last: Local<Option<(u64, u64, bool)>>,
) {
    let key = (state.revision, game.revision, game.detail);
    if *last == Some(key) {
        return;
    }
    *last = Some(key);
    let w = &game.sim.world;
    let unit = &w.countries[w.player().0 as usize].currency;
    for (entity, mut node) in &mut bars {
        node.display = if game.detail && visible(&state) {
            Display::Flex
        } else {
            Display::None
        };
        commands
            .entity(entity)
            .despawn_children()
            .with_children(|bar| match state.tool {
                Some(Tool::Facility(build)) => {
                    if state.moving.is_some() {
                        bold(bar, format!("Move {}", build.name()), 14., INK);
                    } else {
                        bold(bar, format!("Place {}", build.name()), 14., INK);
                    }
                    if let Some(pending) = state.pending {
                        let at = pending.point.ground(w);
                        match state.quote(w, &land, build, at, pending.rotation) {
                            Ok((province, cost)) => {
                                let line = if state.moving.is_some() {
                                    "Moving is free; the facility keeps its capacity.".into()
                                } else {
                                    format!(
                                        "{} · {} {unit} · ready in {} days",
                                        w.provinces[province.0 as usize].name,
                                        number(cost),
                                        statecraft_sim::BUILD_DAYS
                                    )
                                };
                                label(bar, line, 12., INK2);
                            }
                            Err(e) => {
                                label(bar, e, 12., WARM);
                            }
                        }
                    } else if state.reason.is_empty() {
                        label(
                            bar,
                            "Click dry land inside your territory. R rotates, Esc cancels.",
                            12.,
                            MUTED,
                        );
                    } else {
                        label(bar, state.reason.clone(), 12., WARM);
                    }
                    bar.spawn(Node {
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|row| {
                        if state.pending.is_some() {
                            button(
                                row,
                                if state.moving.is_some() {
                                    "Move here"
                                } else {
                                    "Commission"
                                },
                                Action::ConfirmSite,
                                Val::Auto,
                                None,
                            );
                        }
                        button(row, "Rotate  [R]", Action::RotateSite, Val::Auto, None);
                        button(row, "Cancel  [Esc]", Action::CancelTool, Val::Auto, None);
                    });
                }
                Some(Tool::Route(kind)) => {
                    bold(
                        bar,
                        format!("Draw {}", kind.name().to_lowercase()),
                        14.,
                        INK,
                    );
                    let line = if state.route.is_empty() {
                        "Click to start. Double-click or Enter finishes.".to_string()
                    } else {
                        format!("{} points · {}", state.route.len(), length(w, &state.route))
                    };
                    label(bar, line, 12., INK2);
                    label(
                        bar,
                        if state.reason.is_empty() {
                            "Saved route plan: costs nothing and adds no capacity yet.".to_string()
                        } else {
                            state.reason.clone()
                        },
                        12.,
                        if state.reason.is_empty() { MUTED } else { WARM },
                    );
                    bar.spawn(Node {
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|row| {
                        if state.route.len() >= 2 {
                            button(
                                row,
                                "Save plan  [Enter]",
                                Action::FinishRoute,
                                Val::Auto,
                                None,
                            );
                        }
                        button(row, "Cancel  [Esc]", Action::CancelTool, Val::Auto, None);
                    });
                }
                None => match state.selection {
                    Some(Selection::Facility(id)) => {
                        if let Some(f) = state.layout.facility(id) {
                            bold(bar, f.build.name(), 14., INK);
                            let p = &w.provinces[f.province.0 as usize];
                            label(
                                bar,
                                if f.ready_day > w.day {
                                    format!(
                                        "{} · under construction, {} days left",
                                        p.name,
                                        f.ready_day - w.day
                                    )
                                } else {
                                    format!("{} · operating capacity unit", p.name)
                                },
                                12.,
                                INK2,
                            );
                            let c = &w.countries[p.owner.0 as usize];
                            let about = match f.build {
                                statecraft_sim::Build::School => format!(
                                    "{} schools in {} · teachers are paid from the education budget ({} a day) and raise national skills, which unlock better industry.",
                                    p.schools,
                                    p.name,
                                    crate::ui::money(c.report.public_services)
                                ),
                                statecraft_sim::Build::University => format!(
                                    "{} universities in {} · train skilled workers for advanced plants; needs lecturers from the education budget.",
                                    p.level_of(statecraft_sim::Build::University),
                                    p.name
                                ),
                                statecraft_sim::Build::Port => format!(
                                    "{} ports in {} · each adds {} a day of sea trade capacity to every shipping lane. Imports and your orders land here.",
                                    p.ports,
                                    p.name,
                                    statecraft_sim::calibration::tonnes(u64::from(statecraft_sim::PORT_STEP))
                                ),
                                _ => "Output comes from the province's simulated capacity.".to_string(),
                            };
                            label(bar, about, 12., MUTED);
                            if let statecraft_sim::Build::Industry(industry) = f.build
                                && f.ready_day <= w.day
                            {
                                plant_status(bar, w, p, industry);
                            }
                        }
                        bar.spawn(Node {
                            column_gap: px(8),
                            ..default()
                        })
                        .with_children(|row| {
                            if state
                                .layout
                                .facility(id)
                                .is_some_and(|f| f.ready_day <= w.day)
                            {
                                button(row, "Move", Action::MoveSite, Val::Auto, None);
                            }
                            button(row, "Close", Action::CancelTool, Val::Auto, None);
                        });
                    }
                    Some(Selection::Route(id)) => {
                        if let Some(r) = state.layout.routes.iter().find(|r| r.id == id) {
                            bold(bar, format!("{} plan", r.kind.name()), 14., INK);
                            label(
                                bar,
                                format!("{} points · {}", r.points.len(), length(w, &r.points)),
                                12.,
                                INK2,
                            );
                            label(
                                bar,
                                "Layout only. It carries no freight or power in the simulation.",
                                12.,
                                MUTED,
                            );
                        }
                        bar.spawn(Node::default()).with_children(|row| {
                            button(row, "Close", Action::CancelTool, Val::Auto, None);
                        });
                    }
                    None => {}
                },
            });
    }
}

/// How a plant is doing: share of capacity used today, the plain reason when it
/// is held back, and each input it is short of, with a one-click order.
fn plant_status(
    bar: &mut ChildSpawnerCommands,
    w: &statecraft_sim::World,
    p: &statecraft_sim::Province,
    industry: statecraft_sim::Industry,
) {
    use statecraft_sim::{Bottleneck, calibration::tonnes};
    let i = industry.index();
    let max = u32::from(p.industries[i]) * 4;
    let ran = p.last_batches[i].min(max);
    let share = ran * 100 / max.max(1);
    let colour = if share >= 90 {
        crate::ui::POS
    } else if share > 0 {
        crate::ui::ACCENT
    } else {
        crate::ui::WARM
    };
    bold(
        bar,
        format!(
            "Running at {share}% · {ran} of {max} batches today ({} levels)",
            p.industries[i]
        ),
        14.,
        colour,
    );
    let why = match p.status[i] {
        Bottleneck::Operating if share >= 90 => None,
        Bottleneck::Operating => Some("Partly running: inputs or workers ran short part of the day.".to_string()),
        Bottleneck::Idle => Some("Idle: nothing has run yet.".to_string()),
        Bottleneck::Labour => Some("Short of workers: the province has no free labour. Grow population or raise Production skill.".to_string()),
        Bottleneck::Power => Some("Short of electricity: build power plants or a grid here.".to_string()),
        Bottleneck::Input(g) => Some(format!("Missing input: {}. Buy it for plants below, or build a plant that makes it.", g.name().to_lowercase())),
        Bottleneck::Storage => Some("Warehouse full of its output: nothing is buying it. Open trade lanes or add a port.".to_string()),
        Bottleneck::Cash => Some("Owners cannot pay wages right now.".to_string()),
        Bottleneck::Deposit => Some("The deposit here is used up.".to_string()),
        Bottleneck::Demand => Some("Paused on purpose: enough output is already stocked.".to_string()),
        Bottleneck::Unprofitable => Some("Paused: its output sells for less than wages and inputs cost at world prices.".to_string()),
    };
    if let Some(why) = why {
        label(
            bar,
            why,
            12.,
            if share == 0 { crate::ui::WARM } else { INK2 },
        );
    }
    let r = industry.recipe_on(w.map);
    if r.inputs.is_empty() {
        return;
    }
    let stock = w.province_stock(p.id);
    let mut short = false;
    for &(g, per) in r.inputs {
        let day = per * max;
        let have = stock[g];
        let incoming = w.province_incoming(p.id, g);
        label(
            bar,
            format!(
                "{}: {} here · {} arriving · needs {} a day at full speed",
                g.name(),
                tonnes(u64::from(have)),
                tonnes(incoming),
                tonnes(u64::from(day))
            ),
            12.,
            if u64::from(have) + incoming < u64::from(day) {
                crate::ui::WARM
            } else {
                INK2
            },
        );
        short |= u64::from(have) + incoming < u64::from(day) * 5;
    }
    if short && p.owner == w.player() && w.provincial_campaign() {
        button(
            bar,
            "Buy 5 days of missing inputs for this plant",
            Action::BuyInputs(industry),
            Val::Auto,
            None,
        );
    }
}
