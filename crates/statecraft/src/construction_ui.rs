//! Placement toolbar and inspector overlay. It holds no simulation state: it only
//! describes `Construction` and offers the paid validator's result honestly.
use crate::{
    construction::{Construction, Selection, Tool, length},
    ground::Land,
    runtime::{Action, Game},
    ui::{CARD, INK, INK2, LINE, MUTED, WARM, bold, button, label},
};
use bevy::prelude::*;

#[derive(Component)]
pub struct Bar;

const LEFT: f32 = 192.;
const TOP: f32 = 128.;
const WIDTH: f32 = 560.;
const HEIGHT: f32 = 92.;
/// The construction dock is 46px tall and sits 16px above the window edge.
const DOCK_CLEARANCE: f32 = 70.;

/// Tallest the panel may grow before it scrolls, keeping its end clear of the dock.
pub fn max_height(window_height: f32) -> f32 {
    (window_height - TOP - DOCK_CLEARANCE).max(HEIGHT)
}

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
            max_height: vh(78),
            overflow: Overflow::scroll_y(),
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
        ScrollPosition::default(),
        crate::input::PointerRegion::Overlay,
    ));
}
#[derive(Default)]
pub struct Presentation {
    last: Option<(u64, u64, bool)>,
    selection: Option<Selection>,
    retained: crate::retained_ui::RetainedUi,
}
pub fn refresh(
    mut commands: Commands,
    game: Res<Game>,
    state: Res<Construction>,
    land: Res<Land>,
    icons: Res<crate::icons::Icons>,
    mut bars: Query<(Entity, &mut Node, &mut ScrollPosition), With<Bar>>,
    mut presentation: Local<Presentation>,
) {
    let key = (state.revision, game.revision, game.detail);
    if presentation.last == Some(key) {
        return;
    }
    presentation.last = Some(key);
    let selection_changed = presentation.selection != state.selection;
    presentation.selection = state.selection;
    let w = &game.sim.world;
    for (entity, mut node, mut scroll) in &mut bars {
        if selection_changed {
            scroll.y = 0.;
        }
        let display = if game.detail && visible(&state) {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if display == Display::None {
            continue;
        }
        presentation
            .retained
            .publish(&mut commands, entity, |bar| match state.tool {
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
                                        "{} · {} · ready in {} days",
                                        w.provinces[province.0 as usize].name,
                                        crate::ui::money(cost),
                                        build.days_on(w.map)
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
                    if state.moving.is_none() {
                        crate::facility_inspector::requirements(
                            bar,
                            &icons,
                            w,
                            &w.provinces[game.selected.0 as usize],
                            build,
                        );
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
                        "Click a blue connection dot to start.".to_string()
                    } else {
                        format!("{} points · {}", state.route.len(), length(w, &state.route))
                    };
                    label(bar, line, 12., INK2);
                    label(
                        bar,
                        if state.reason.is_empty() {
                            if kind == crate::construction::RouteKind::Power {
                                "Power line plan · no transmission effect yet.".into()
                            } else {
                                let mode = if kind == crate::construction::RouteKind::Road {
                                    statecraft_sim::plant_freight::Mode::Road
                                } else {
                                    statecraft_sim::plant_freight::Mode::Rail
                                };
                                let points: Vec<_> = state
                                    .route
                                    .iter()
                                    .map(|p| statecraft_sim::plant_freight::Point {
                                        x: p.x,
                                        z: p.z,
                                    })
                                    .collect();
                                let cost = statecraft_sim::plant_freight::PlantFreight::route_cost(
                                    mode, &points,
                                )
                                .map_or_else(
                                    |_| "Cost shown after drawing".into(),
                                    crate::ui::money,
                                );
                                format!(
                                    "{cost} · {} / day · add points over open ground, finish on another blue dot, then click Build connection. {}",
                                    statecraft_sim::calibration::item_count(u64::from(mode.capacity())),
                                    "Paid from your treasury; no stockpile materials required."
                                )
                            }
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
                                &if kind == crate::construction::RouteKind::Power {
                                    "Save plan".to_string()
                                } else {
                                    let mode = if kind == crate::construction::RouteKind::Rail { statecraft_sim::plant_freight::Mode::Rail } else { statecraft_sim::plant_freight::Mode::Road };
                                    let points: Vec<_> = state.route.iter().map(|p| statecraft_sim::plant_freight::Point { x: p.x, z: p.z }).collect();
                                    statecraft_sim::plant_freight::PlantFreight::route_cost(mode, &points).map_or_else(|_| "Build connection".into(), |cost| format!("Build connection · {}", crate::ui::money(cost)))
                                },
                                Action::FinishRoute,
                                Val::Auto,
                                None,
                            );
                        }
                        if !state.route.is_empty() { button(row, "Undo last point", Action::CancelTool, Val::Auto, None); }
                        button(row, "Cancel drawing", Action::CancelRoute, Val::Auto, None);
                    });
                }
                None => match state.selection {
                    Some(Selection::Facility(id)) => {
                        if let Some(f) = state.layout.facility(id) {
                            crate::facility_inspector::building(bar, &icons, w, &state.layout, f);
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
                            crate::facility_inspector::connection(bar, &icons, w, r);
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
