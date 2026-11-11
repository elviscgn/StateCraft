//! Live battles on the map: floating markers, a tracker stack and a slide-in card.
//! Presentation only. Every score and result is read from the simulation; the
//! easing, flashes and floating numbers never feed back into it.
use crate::icons::{Icons, good_art};
use crate::input::PointerRegion;
use crate::runtime::Game;
use crate::ui::{INK, INK2, MUTED, art, bold, flag, icon, label};
use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, Button},
    window::PrimaryWindow,
};
use statecraft_sim::{
    CountryId, World,
    geopolitics::{Battle, EQUIPMENT, GROUND_GOAL, Round},
};
use std::collections::BTreeMap;

const BLUE: Color = Color::srgb(0.30, 0.55, 0.98);
const BLUE_DEEP: Color = Color::srgb(0.13, 0.29, 0.66);
const RED: Color = Color::srgb(0.93, 0.33, 0.28);
const RED_DEEP: Color = Color::srgb(0.55, 0.13, 0.13);
const GOLD: Color = Color::srgb(0.96, 0.75, 0.32);
const GLASS: Color = Color::srgba(0.055, 0.065, 0.085, 0.975);
const EDGE: Color = Color::srgba(1., 1., 1., 0.09);
const TRACK: Color = Color::srgba(1., 1., 1., 0.08);
pub const STACK_WIDTH: f32 = 330.;
const CARD_WIDTH: f32 = 470.;
pub const RIGHT_MARGIN: f32 = 16.;
pub const STACK_TOP: f32 = 124.;
const RESULT_SECONDS: f32 = 2.6;
/// Battle cards on screen at once; the rest wait behind a "+N more" chip.
const MAX_TRACKERS: usize = 3;
const BANNER_SECONDS: f32 = 4.5;

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Tracker,
    Marker,
    AttackerScore,
    DefenderScore,
    AttackerFill,
    DefenderFill,
    AttackerShine,
    DefenderShine,
    Goal,
    Round,
    Result,
    AwayAttacker,
    AwayDefender,
    /// The ATTACK / DEFEND button, hidden once the battle is won.
    Fight,
    /// "Won · yours in N days": replaces the button while cargo lands.
    Siege,
}
#[derive(Component)]
pub struct Hud {
    province: u16,
    part: Part,
}
#[derive(Component)]
pub struct Floater {
    age: f32,
    color: Color,
}
#[derive(Component)]
pub struct Stack;
#[derive(Component)]
pub struct MapLayer;
#[derive(Component)]
pub struct LastStandStrip;
#[derive(Component)]
pub struct WarsChip;
/// Holds the battle cards, so the "+N more" chip stays below them.
#[derive(Component)]
pub struct TrackerList;
#[derive(Component)]
pub struct MoreChip;
/// A big VICTORY / DEFEAT line when provinces change hands.
#[derive(Component)]
pub struct Banner {
    age: f32,
    colour: Color,
}

struct Live {
    attacker: CountryId,
    defender: CountryId,
    province: String,
    attacker_name: String,
    defender_name: String,
    target: (f32, f32),
    shown: (f32, f32),
    pop: (f32, f32),
    kick: f32,
    last: Option<Round>,
    ended: Option<f32>,
    result: String,
    tracker: Option<Entity>,
    marker: Entity,
    compact: bool,
    /// Days until a won province changes hands, once its cargo has landed.
    siege: Option<u64>,
    /// Whether this battle's card is among those on screen.
    listed: bool,
    /// You are the defender: a siege here is a province you are losing.
    defending: bool,
}
#[derive(Resource, Default)]
pub struct BattleHud {
    live: BTreeMap<u16, Live>,
    selected: Option<u16>,
    card: Option<(u16, Entity)>,
    open: f32,
    /// Card order last applied to the tracker list.
    order: Vec<Entity>,
}

pub fn setup(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        GlobalZIndex(2),
        Pickable::IGNORE,
        MapLayer,
    ));
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(RIGHT_MARGIN),
                top: px(STACK_TOP),
                width: px(STACK_WIDTH),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                ..default()
            },
            GlobalZIndex(7),
            Pickable::IGNORE,
            Stack,
        ))
        .with_children(|stack| {
            let mut chip = stack.spawn((
                Button,
                Hovered::default(),
                Node {
                    display: Display::None,
                    align_self: AlignSelf::FlexEnd,
                    padding: UiRect::axes(px(10), px(4)),
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                BackgroundColor(Color::BLACK.with_alpha(0.38)),
                Text::new(""),
                TextFont::from_font_size(11.),
                TextColor(Color::WHITE.with_alpha(0.72)),
                WarsChip,
                PointerRegion::Overlay,
            ));
            chip.observe(
                |_: On<Activate>, mut intents: ResMut<crate::runtime::Intents>| {
                    intents.0.push(crate::runtime::Action::Panel(
                        crate::navigation::Screen::Military,
                    ));
                },
            );
            stack.spawn((
                Node {
                    display: Display::None,
                    padding: UiRect::axes(px(14), px(9)),
                    border: UiRect::left(px(3)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.45, 0.13, 0.08, 0.94)),
                BorderColor::all(GOLD),
                Text::new(""),
                TextFont::from_font_size(13.),
                TextColor(INK),
                LastStandStrip,
            ));
            stack.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(8),
                    ..default()
                },
                Pickable::IGNORE,
                TrackerList,
            ));
            let mut more = stack.spawn((
                Button,
                Hovered::default(),
                Node {
                    display: Display::None,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(px(12), px(8)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(GLASS),
                Text::new(""),
                TextFont::from_font_size(13.),
                TextColor(GOLD),
                TextLayout {
                    justify: Justify::Center,
                    ..default()
                },
                MoreChip,
                PointerRegion::Overlay,
            ));
            more.observe(
                |_: On<Activate>, mut intents: ResMut<crate::runtime::Intents>| {
                    intents.0.push(crate::runtime::Action::Panel(
                        crate::navigation::Screen::Military,
                    ));
                },
            );
        });
}

/// You always sit on the left in blue; only battles you defend need turning.
fn flipped(w: &World, b: &Battle) -> bool {
    b.defender == w.player()
}

/// (attacker colour, defender colour) for a battle drawn with `flip`.
fn sides(flip: bool) -> (Color, Color) {
    if flip { (RED, BLUE) } else { (BLUE, RED) }
}

fn gradient(deep: Color, bright: Color) -> BackgroundGradient {
    BackgroundGradient::from(LinearGradient::to_right(vec![deep.into(), bright.into()]))
}

/// Two lanes that close in on one goalpost: a race, never health bars.
#[allow(clippy::too_many_arguments)]
fn race(parent: &mut ChildSpawnerCommands, province: u16, height: f32, post: f32, flip: bool) {
    parent
        .spawn(Node {
            width: percent(100),
            height: px(post),
            align_items: AlignItems::Center,
            flex_direction: if flip {
                FlexDirection::RowReverse
            } else {
                FlexDirection::Row
            },
            ..default()
        })
        .with_children(|race| {
            let lane = |race: &mut ChildSpawnerCommands, attacker: bool| {
                race.spawn((
                    Node {
                        flex_grow: 1.,
                        flex_basis: px(0),
                        height: px(height),
                        justify_content: if attacker != flip {
                            JustifyContent::FlexStart
                        } else {
                            JustifyContent::FlexEnd
                        },
                        border_radius: BorderRadius::all(px(height / 2.)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(TRACK),
                ))
                .with_children(|track| {
                    let (fill, shine) = if attacker {
                        (Part::AttackerFill, Part::AttackerShine)
                    } else {
                        (Part::DefenderFill, Part::DefenderShine)
                    };
                    // The left lane is yours (blue) and brightens toward the goal.
                    let paint = if attacker != flip {
                        gradient(BLUE_DEEP, BLUE)
                    } else {
                        gradient(RED, RED_DEEP)
                    };
                    track
                        .spawn((
                            Node {
                                width: percent(0),
                                height: percent(100),
                                border_radius: BorderRadius::all(px(height / 2.)),
                                ..default()
                            },
                            paint,
                            Hud {
                                province,
                                part: fill,
                            },
                        ))
                        .with_children(|bar| {
                            bar.spawn((
                                Node {
                                    width: percent(100),
                                    height: percent(100),
                                    ..default()
                                },
                                BackgroundColor(Color::WHITE.with_alpha(0.)),
                                Hud {
                                    province,
                                    part: shine,
                                },
                            ));
                        });
                });
            };
            lane(race, true);
            race.spawn((
                Node {
                    width: px(3),
                    height: percent(100),
                    margin: UiRect::horizontal(px(5)),
                    border_radius: BorderRadius::all(px(2)),
                    ..default()
                },
                BackgroundColor(GOLD),
                BoxShadow::new(GOLD.with_alpha(0.6), px(0), px(0), px(1), px(7)),
                Hud {
                    province,
                    part: Part::Goal,
                },
            ));
            lane(race, false);
        });
}

fn tag(commands: &mut ChildSpawnerCommands, entity: Entity, province: u16, part: Part) {
    commands
        .commands()
        .entity(entity)
        .insert(Hud { province, part });
}

fn clickable(entity: &mut EntityCommands, province: u16) {
    entity.insert((Button, Hovered::default())).observe(
        move |_: On<Activate>, mut hud: ResMut<BattleHud>| {
            hud.selected = if hud.selected == Some(province) {
                None
            } else {
                Some(province)
            };
        },
    );
}

fn spawn_tracker(commands: &mut Commands, icons: &Icons, w: &World, b: &Battle) -> Entity {
    let province = b.province.0;
    let flag_of = |c: CountryId| w.countries[c.0 as usize].flag.clone();
    let name = w.provinces[province as usize].name.clone();
    let flip = flipped(w, b);
    let (attacker_colour, defender_colour) = sides(flip);
    let row = if flip {
        FlexDirection::RowReverse
    } else {
        FlexDirection::Row
    };
    let mut root = commands.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            padding: UiRect::axes(px(12), px(10)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(GLASS),
        BorderColor::all(EDGE),
        BoxShadow::new(Color::BLACK.with_alpha(0.45), px(0), px(6), px(0), px(16)),
        Hud {
            province,
            part: Part::Tracker,
        },
        PointerRegion::Overlay,
    ));
    clickable(&mut root, province);
    root.with_children(|card| {
        card.spawn(Node {
            width: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            flex_direction: row,
            ..default()
        })
        .with_children(|head| {
            head.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(8),
                flex_direction: row,
                ..default()
            })
            .with_children(|l| {
                flag(l, icons, &flag_of(b.attacker), 28.);
                let score = bold(l, "0", 21., attacker_colour);
                tag(l, score, province, Part::AttackerScore);
            });
            head.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|mid| {
                icon(mid, icons, "military", 13., GOLD);
                label(mid, name, 11., INK2);
            });
            head.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(8),
                flex_direction: row,
                ..default()
            })
            .with_children(|r| {
                let score = bold(r, "0", 21., defender_colour);
                tag(r, score, province, Part::DefenderScore);
                flag(r, icons, &flag_of(b.defender), 28.);
            });
        });
        race(card, province, 8., 18., flip);
        let result = bold(card, "", 13., GOLD);
        card.commands().entity(result).insert(Hud {
            province,
            part: Part::Result,
        });
        let siege = bold(card, "", 14., GOLD);
        card.commands().entity(siege).insert((
            Node {
                display: Display::None,
                width: percent(100),
                padding: UiRect::vertical(px(8)),
                ..default()
            },
            TextLayout {
                justify: Justify::Center,
                ..default()
            },
            Hud {
                province,
                part: Part::Siege,
            },
        ));
        let mut fight = card.spawn((
            Hud {
                province,
                part: Part::Fight,
            },
            Button,
            Hovered::default(),
            Node {
                width: percent(100),
                height: px(34),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.76, 0.14, 0.1)),
            PointerRegion::Overlay,
        ));
        fight.observe(
            move |_: On<Activate>, mut intents: ResMut<crate::runtime::Intents>| {
                intents.0.push(crate::runtime::Action::Strike(province));
            },
        );
        fight.with_children(|button| {
            let order = if b.attacker == w.player() {
                "ATTACK"
            } else if b.defender == w.player() {
                "DEFEND"
            } else {
                "FIGHT"
            };
            bold(button, order, 15., Color::WHITE);
        });
    });
    root.id()
}

fn spawn_marker(
    commands: &mut Commands,
    icons: &Icons,
    w: &World,
    b: &Battle,
    compact: bool,
) -> Entity {
    let province = b.province.0;
    let flip = flipped(w, b);
    let (attacker_colour, defender_colour) = sides(flip);
    let mut root = commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            flex_direction: if flip {
                FlexDirection::RowReverse
            } else {
                FlexDirection::Row
            },
            width: px(if compact { 104. } else { 176. }),
            align_items: AlignItems::Center,
            column_gap: px(5),
            padding: UiRect::axes(px(7), px(5)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(9)),
            ..default()
        },
        BackgroundColor(GLASS),
        BorderColor::all(GOLD.with_alpha(0.55)),
        BoxShadow::new(GOLD.with_alpha(0.22), px(0), px(0), px(1), px(10)),
        Hud {
            province,
            part: Part::Marker,
        },
        PointerRegion::Overlay,
    ));
    clickable(&mut root, province);
    root.with_children(|m| {
        flag(m, icons, &w.countries[b.attacker.0 as usize].flag, 20.);
        if !compact {
            let left = bold(m, "0", 12., attacker_colour);
            tag(m, left, province, Part::AttackerScore);
        }
        m.spawn(Node {
            flex_grow: 1.,
            ..default()
        })
        .with_children(|slot| race(slot, province, 5., 14., flip));
        if !compact {
            let right = bold(m, "0", 12., defender_colour);
            tag(m, right, province, Part::DefenderScore);
        }
        flag(m, icons, &w.countries[b.defender.0 as usize].flag, 20.);
    });
    root.id()
}

fn forces(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    w: &World,
    side: CountryId,
    color: Color,
) {
    let army = &w.countries[side.0 as usize].army;
    parent
        .spawn(Node {
            flex_grow: 1.,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            ..default()
        })
        .with_children(|col| {
            bold(col, crate::play::power_text(w, side), 13., color);
            col.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(8),
                row_gap: px(6),
                ..default()
            })
            .with_children(|gear| {
                let mut shown = 0;
                for (good, _, _) in EQUIPMENT {
                    if army.equipment[good] == 0 {
                        continue;
                    }
                    shown += 1;
                    gear.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: px(4),
                        ..default()
                    })
                    .with_children(|item| {
                        if icons.find(good_art(good)).is_some() {
                            art(item, icons, good_art(good), 34., 34.);
                        } else {
                            icon(item, icons, "military", 24., GOLD);
                        }
                        label(item, army.equipment[good].to_string(), 12., INK);
                    });
                }
                if shown == 0 {
                    label(gear, "Infantry only", 12., MUTED);
                }
            });
        });
}

fn spawn_card(commands: &mut Commands, icons: &Icons, w: &World, b: &Battle) -> Entity {
    let province = b.province.0;
    let me = w.player();
    let name = |c: CountryId| w.countries[c.0 as usize].name.clone();
    let flag_of = |c: CountryId| w.countries[c.0 as usize].flag.clone();
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(STACK_TOP),
                right: px(-CARD_WIDTH),
                width: px(CARD_WIDTH),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                padding: UiRect::all(px(20)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(16)),
                ..default()
            },
            BackgroundColor(GLASS),
            BorderColor::all(GOLD.with_alpha(0.35)),
            BoxShadow::new(Color::BLACK.with_alpha(0.55), px(0), px(14), px(0), px(34)),
            GlobalZIndex(8),
            PointerRegion::Overlay,
        ))
        .with_children(|card| {
            card.spawn(Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(10),
                ..default()
            })
            .with_children(|head| {
                icon(head, icons, "military", 22., GOLD);
                head.spawn(Node {
                    flex_grow: 1.,
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|t| {
                    label(t, "BATTLE FOR", 10., MUTED);
                    bold(t, w.provinces[province as usize].name.clone(), 22., INK);
                });
                let stance = if b.attacker == me {
                    ("Attacking", BLUE)
                } else if b.defender == me {
                    ("Defending", BLUE)
                } else {
                    ("Watching", MUTED)
                };
                head.spawn((
                    Node {
                        padding: UiRect::axes(px(10), px(4)),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(stance.1.with_alpha(0.18)),
                ))
                .with_children(|p| {
                    bold(p, stance.0, 11., stance.1);
                });
                let mut close = head.spawn((
                    Button,
                    Hovered::default(),
                    Node {
                        width: px(26),
                        height: px(26),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                ));
                close.observe(|_: On<Activate>, mut hud: ResMut<BattleHud>| hud.selected = None);
                close.with_children(|c| {
                    icon(c, icons, "close", 15., INK2);
                });
            });
            card.spawn(Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                flex_direction: if flipped(w, b) {
                    FlexDirection::RowReverse
                } else {
                    FlexDirection::Row
                },
                ..default()
            })
            .with_children(|scores| {
                let flip = flipped(w, b);
                let (attacker_colour, defender_colour) = sides(flip);
                let side = |s: &mut ChildSpawnerCommands,
                            c: CountryId,
                            color: Color,
                            part: Part,
                            away: Part,
                            mirror: bool| {
                    s.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: px(12),
                        flex_direction: if mirror {
                            FlexDirection::RowReverse
                        } else {
                            FlexDirection::Row
                        },
                        ..default()
                    })
                    .with_children(|r| {
                        flag(r, icons, &flag_of(c), 58.);
                        r.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: if mirror {
                                AlignItems::FlexEnd
                            } else {
                                AlignItems::FlexStart
                            },
                            ..default()
                        })
                        .with_children(|t| {
                            let score = bold(t, "0", 44., color);
                            tag(t, score, province, part);
                            label(t, name(c), 13., INK2);
                            let points = label(t, "", 11., color);
                            tag(t, points, province, away);
                        });
                    });
                };
                side(
                    scores,
                    b.attacker,
                    attacker_colour,
                    Part::AttackerScore,
                    Part::AwayAttacker,
                    flip,
                );
                side(
                    scores,
                    b.defender,
                    defender_colour,
                    Part::DefenderScore,
                    Part::AwayDefender,
                    !flip,
                );
            });
            race(card, province, 16., 44., flipped(w, b));
            card.spawn(Node {
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|t| {
                bold(t, format!("{GROUND_GOAL} TO WIN"), 14., GOLD);
            });
            card.spawn((
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(12), px(9)),
                    border_radius: BorderRadius::all(px(9)),
                    ..default()
                },
                BackgroundColor(TRACK),
            ))
            .with_children(|r| {
                let line = bold(r, "First round about to begin", 13., INK);
                tag(r, line, province, Part::Round);
            });
            card.spawn(Node {
                width: percent(100),
                column_gap: px(14),
                ..default()
            })
            .with_children(|row| {
                let flip = flipped(w, b);
                let (attacker_colour, defender_colour) = sides(flip);
                let mut pair = [(b.attacker, attacker_colour), (b.defender, defender_colour)];
                if flip {
                    pair.reverse();
                }
                for (side, colour) in pair {
                    forces(row, icons, w, side, colour);
                }
            });
        })
        .id()
}

/// Spawns, retires and triggers effects from the simulation's battles.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync(
    mut commands: Commands,
    game: Res<Game>,
    icons: Res<Icons>,
    time: Res<Time>,
    mut hud: ResMut<BattleHud>,
    nav: Res<crate::navigation::Navigation>,
    stack: Single<
        (Entity, &mut Node),
        (
            With<Stack>,
            Without<LastStandStrip>,
            Without<WarsChip>,
            Without<MoreChip>,
        ),
    >,
    layer: Single<Entity, With<MapLayer>>,
    strip: Single<
        (&mut Node, &mut Text),
        (With<LastStandStrip>, Without<WarsChip>, Without<MoreChip>),
    >,
    chip: Single<
        (&mut Node, &mut Text),
        (With<WarsChip>, Without<LastStandStrip>, Without<MoreChip>),
    >,
    more: Single<
        (&mut Node, &mut Text),
        (
            With<MoreChip>,
            Without<WarsChip>,
            Without<LastStandStrip>,
            Without<Stack>,
        ),
    >,
    list: Single<Entity, With<TrackerList>>,
) {
    let (_, mut stack_node) = stack.into_inner();
    let list = *list;
    let stack_display = if nav.screen.is_some() && !nav.peek {
        Display::None
    } else {
        Display::Flex
    };
    if stack_node.display != stack_display {
        stack_node.display = stack_display;
    }
    let w = &game.sim.world;
    let me = w.player();
    let all: Vec<&Battle> = w.wars.iter().flat_map(|x| x.battles.iter()).collect();
    // Your own wars have the battle tracker; this is only a quiet note of the rest.
    let elsewhere = w
        .wars
        .iter()
        .filter(|x| x.attacker != me && x.defender != me)
        .count();
    let (mut chip_node, mut chip_text) = chip.into_inner();
    let chip_display = if elsewhere == 0 {
        Display::None
    } else {
        Display::Flex
    };
    if chip_node.display != chip_display {
        chip_node.display = chip_display;
    }
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let chip_line = format!("{} around the world", plural(elsewhere, "war"));
    if chip_text.0 != chip_line {
        chip_text.0 = chip_line;
    }
    let (mut strip_node, mut strip_text) = strip.into_inner();
    let stand = w
        .wars
        .iter()
        .filter(|x| x.attacker == me || x.defender == me)
        .find_map(|x| {
            x.last_stands
                .iter()
                .find(|(_, until)| *until > w.day)
                .map(|(country, until)| {
                    let enemy = if x.attacker == *country {
                        x.defender
                    } else {
                        x.attacker
                    };
                    (*country, enemy, *until)
                })
        });
    let massing = if stand.is_none() {
        w.invasion_warning
    } else {
        None
    };
    let display = if stand.is_some() || massing.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if strip_node.display != display {
        strip_node.display = display;
    }
    if let Some((country, enemy, until)) = stand {
        let name = |c: CountryId| w.countries[c.0 as usize].name.as_str();
        let days = until - w.day;
        let text = if country == me {
            format!(
                "LAST STAND  ·  {} is invading  ·  {days} days to the final battle",
                name(enemy)
            )
        } else {
            format!(
                "{} is making its Last Stand  ·  {days} days to the final battle",
                name(country)
            )
        };
        if strip_text.0 != text {
            strip_text.0 = text;
        }
    }
    if let Some(warning) = massing {
        let text = format!(
            "WARNING  ·  {} is massing against you  ·  invasion in {} days",
            w.countries[warning.attacker.0 as usize].name,
            warning.strikes.saturating_sub(w.day)
        );
        if strip_text.0 != text {
            strip_text.0 = text;
        }
    }
    for b in &all {
        let key = b.province.0;
        let mine = b.attacker == me || b.defender == me;
        // A counter-attack on the same province is a new battle with the sides
        // swapped; the old tracker's flags, score and result no longer apply.
        if hud
            .live
            .get(&key)
            .is_some_and(|old| old.attacker != b.attacker)
        {
            if let Some(old) = hud.live.remove(&key) {
                if let Some(tracker) = old.tracker {
                    commands.entity(tracker).despawn();
                }
                commands.entity(old.marker).despawn();
            }
            if let Some((card_key, card)) = hud.card
                && card_key == key
            {
                commands.entity(card).despawn();
                hud.card = None;
            }
        }
        if let std::collections::btree_map::Entry::Vacant(slot) = hud.live.entry(key) {
            let tracker = mine.then(|| {
                let tracker = spawn_tracker(&mut commands, &icons, w, b);
                commands.entity(list).add_child(tracker);
                tracker
            });
            let marker = spawn_marker(&mut commands, &icons, w, b, !mine);
            commands.entity(*layer).add_child(marker);
            slot.insert(Live {
                attacker: b.attacker,
                defender: b.defender,
                province: w.provinces[key as usize].name.clone(),
                attacker_name: w.countries[b.attacker.0 as usize].name.clone(),
                defender_name: w.countries[b.defender.0 as usize].name.clone(),
                target: (0., 0.),
                shown: (0., 0.),
                pop: (0., 0.),
                kick: 0.,
                last: b.last,
                ended: None,
                result: String::new(),
                tracker,
                marker,
                compact: !mine,
                siege: None,
                listed: false,
                defending: b.defender == me,
            });
        }
        let live = hud.live.get_mut(&key).expect("just inserted");
        live.target = (f32::from(b.attacker_ground), f32::from(b.defender_ground));
        // A won province changes hands the day after its last cargo lands.
        live.siege = (mine && b.attacker_ground >= GROUND_GOAL).then(|| {
            w.shipments
                .iter()
                .filter(|s| {
                    s.from_province == Some(b.province) || s.to_province == Some(b.province)
                })
                .map(|s| s.arrives.saturating_sub(w.day))
                .max()
                .unwrap_or(0)
        });
        let fresh = b
            .last
            .filter(|round| live.last.is_none_or(|old| old.day != round.day));
        if let Some(round) = fresh {
            live.last = Some(round);
            if let Some(attacker) = round.attacker_won {
                if attacker {
                    live.pop.0 = 1.;
                } else {
                    live.pop.1 = 1.;
                }
                if round.ground >= 4 {
                    live.kick = 1.;
                }
                let left_side = attacker != (live.defender == me);
                let color = if left_side { BLUE } else { RED };
                let Some(tracker) = live.tracker else {
                    continue;
                };
                commands.entity(tracker).with_children(|c| {
                    c.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: percent(if left_side { 30 } else { 62 }),
                            top: px(4),
                            ..default()
                        },
                        Text::new(format!("+{}", round.ground)),
                        TextFont::from_font_size(19.),
                        TextColor(color),
                        Floater { age: 0., color },
                    ));
                });
            }
        }
    }
    let dt = time.delta_secs();
    let mut gone = Vec::new();
    // (you won, province) for each of your battles that ended this frame.
    let mut outcomes: Vec<(bool, String)> = Vec::new();
    for (key, live) in &mut hud.live {
        if all.iter().any(|b| b.province.0 == *key) {
            continue;
        }
        let remaining = match live.ended {
            None => {
                let goal = f32::from(GROUND_GOAL);
                let name = |c: CountryId| w.countries[c.0 as usize].name.as_str();
                // Read who holds the province now rather than guessing from points.
                let owner = w.provinces[*key as usize].owner;
                let taken = owner == live.attacker;
                live.result = if taken {
                    format!("{} takes {}", name(live.attacker), live.province)
                } else if owner == live.defender && live.target.1 + 8. >= goal {
                    format!("{} holds {}", name(live.defender), live.province)
                } else {
                    "Battle over".into()
                };
                if (live.attacker == me || live.defender == me) && live.result != "Battle over" {
                    let won = (live.attacker == me) == taken;
                    outcomes.push((won, live.province.clone()));
                }
                live.kick = 1.;
                RESULT_SECONDS
            }
            Some(left) => left - dt,
        };
        live.ended = Some(remaining);
        if remaining <= 0. {
            gone.push(*key);
        }
    }
    if !outcomes.is_empty() {
        let won: Vec<&str> = outcomes
            .iter()
            .filter(|o| o.0)
            .map(|o| o.1.as_str())
            .collect();
        let lost: Vec<&str> = outcomes
            .iter()
            .filter(|o| !o.0)
            .map(|o| o.1.as_str())
            .collect();
        let list = |names: &[&str]| match names.len() {
            1 => names[0].to_string(),
            2 => format!("{} and {}", names[0], names[1]),
            n => format!("{}, {} and {} more", names[0], names[1], n - 2),
        };
        let (text, colour) = if lost.is_empty() {
            (
                format!("VICTORY  ·  {} is yours", list(&won)).replace(" and 0 more", ""),
                GOLD,
            )
        } else if won.is_empty() {
            (format!("DEFEAT  ·  {} lost", list(&lost)), RED)
        } else {
            (format!("{} won  ·  {} lost", list(&won), list(&lost)), GOLD)
        };
        let text = if won.len() > 1 && lost.is_empty() {
            text.replace(" is yours", " are yours")
        } else {
            text
        };
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(STACK_TOP + 20.),
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                GlobalZIndex(25),
                Pickable::IGNORE,
                Banner { age: 0., colour },
            ))
            .with_children(|b| {
                b.spawn((
                    Node {
                        padding: UiRect::axes(px(28), px(14)),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(14)),
                        ..default()
                    },
                    BackgroundColor(GLASS),
                    BorderColor::all(colour),
                    BoxShadow::new(colour.with_alpha(0.35), px(0), px(0), px(2), px(24)),
                    Text::new(text),
                    TextFont::from_font_size(28.),
                    TextColor(colour),
                    Pickable::IGNORE,
                ));
            });
    }
    // Show your unwon battles first, then the ones waiting on cargo; the rest
    // sit behind the "+N more" chip.
    let mut mine: Vec<(bool, u16)> = hud
        .live
        .iter()
        .filter(|(_, l)| l.tracker.is_some() && l.ended.is_none())
        .map(|(k, l)| (l.siege.is_some(), *k))
        .collect();
    mine.sort();
    let shown: Vec<u16> = mine.iter().take(MAX_TRACKERS).map(|(_, k)| *k).collect();
    for (key, live) in &mut hud.live {
        live.listed = live.ended.is_some() || shown.contains(key);
    }
    // Results first, then battles still to fight, then those waiting on cargo.
    let mut order: Vec<(u8, u16, Entity)> = hud
        .live
        .iter()
        .filter_map(|(k, l)| {
            let rank = if l.ended.is_some() {
                0
            } else if l.siege.is_none() {
                1
            } else {
                2
            };
            l.tracker.map(|t| (rank, *k, t))
        })
        .collect();
    order.sort();
    let order: Vec<Entity> = order.into_iter().map(|(_, _, t)| t).collect();
    if order != hud.order {
        // Every card is passed, so none is detached from the list.
        commands.entity(list).replace_children(&order);
        hud.order = order;
    }
    let hidden = mine.len().saturating_sub(MAX_TRACKERS);
    let (mut more_node, mut more_text) = more.into_inner();
    let more_display = if hidden > 0 {
        Display::Flex
    } else {
        Display::None
    };
    if more_node.display != more_display {
        more_node.display = more_display;
    }
    let more_line = format!(
        "+{} more {}  ·  open the war room",
        hidden,
        if hidden == 1 { "battle" } else { "battles" }
    );
    if hidden > 0 && more_text.0 != more_line {
        more_text.0 = more_line;
    }
    for key in gone {
        if let Some(live) = hud.live.remove(&key) {
            if let Some(tracker) = live.tracker {
                commands.entity(tracker).despawn();
            }
            commands.entity(live.marker).despawn();
        }
        if hud.selected == Some(key) {
            hud.selected = None;
        }
    }
    // The detail card follows the selected tracker and slides in and out.
    let wanted = hud
        .selected
        .and_then(|key| all.iter().find(|b| b.province.0 == key).copied());
    if let Some(b) = wanted
        && hud.card.is_none_or(|(key, _)| key != b.province.0)
    {
        if let Some((_, old)) = hud.card.take() {
            commands.entity(old).despawn();
        }
        hud.card = Some((b.province.0, spawn_card(&mut commands, &icons, w, b)));
        hud.open = 0.;
    }
}

/// Eases everything each frame; only values that actually change are written.
#[allow(clippy::type_complexity)]
pub fn animate(
    time: Res<Time>,
    mut commands: Commands,
    mut hud: ResMut<BattleHud>,
    mut parts: Query<(
        &Hud,
        Option<&mut Node>,
        Option<&mut Text>,
        Option<&mut BackgroundColor>,
    )>,
    mut nodes: Query<&mut Node, (Without<Hud>, Without<Floater>)>,
    mut floaters: Query<(Entity, &mut Floater, &mut Node, &mut TextColor), Without<Hud>>,
) {
    let dt = time.delta_secs();
    let ease = 1. - (-dt * 9.).exp();
    let decay = (-dt * 5.).exp();
    let now = time.elapsed_secs();
    for live in hud.live.values_mut() {
        live.shown.0 += (live.target.0 - live.shown.0) * ease;
        live.shown.1 += (live.target.1 - live.shown.1) * ease;
        live.pop.0 *= decay;
        live.pop.1 *= decay;
        live.kick *= decay;
    }
    let goal = f32::from(GROUND_GOAL);
    for (tag, node, text, background) in &mut parts {
        let Some(live) = hud.live.get(&tag.province) else {
            continue;
        };
        match tag.part {
            Part::AttackerScore | Part::DefenderScore => {
                let attacker = tag.part == Part::AttackerScore;
                let value = if attacker { live.shown.0 } else { live.shown.1 };
                let shown = format!("{:.0}", value);
                if let Some(mut text) = text
                    && text.0 != shown
                {
                    text.0 = shown;
                }
            }
            Part::AttackerFill | Part::DefenderFill => {
                let value = if tag.part == Part::AttackerFill {
                    live.shown.0
                } else {
                    live.shown.1
                };
                if let Some(mut node) = node {
                    node.width = percent(value / goal * 100.);
                }
            }
            Part::AttackerShine | Part::DefenderShine => {
                let pop = if tag.part == Part::AttackerShine {
                    live.pop.0
                } else {
                    live.pop.1
                };
                if let Some(mut background) = background {
                    background.0 = Color::WHITE.with_alpha(pop * 0.75);
                }
            }
            Part::Goal => {
                let closest = goal - live.target.0.max(live.target.1);
                let pulse = if closest <= 32. {
                    0.7 + 0.3 * (now * 5.).sin().abs()
                } else {
                    0.85
                };
                if let Some(mut background) = background {
                    background.0 = GOLD.with_alpha(pulse);
                }
            }
            Part::Tracker => {
                if let Some(mut node) = node {
                    node.left = px((now * 62.).sin() * live.kick * 6.);
                    let display = if live.listed {
                        Display::Flex
                    } else {
                        Display::None
                    };
                    if node.display != display {
                        node.display = display;
                    }
                }
            }
            Part::Fight => {
                if let Some(mut node) = node {
                    let display = if live.siege.is_some() {
                        Display::None
                    } else {
                        Display::Flex
                    };
                    if node.display != display {
                        node.display = display;
                    }
                }
            }
            Part::Siege => {
                let when = |days: u64| match days {
                    0 | 1 => "tomorrow".to_string(),
                    n => format!("in about {n} days"),
                };
                let line = live.siege.map(|days| {
                    if live.defending {
                        format!("Lost  ·  {} falls {}", live.province, when(days))
                    } else {
                        format!("Won  ·  {} is yours {}", live.province, when(days))
                    }
                });
                if let Some(mut node) = node {
                    let display = if line.is_some() {
                        Display::Flex
                    } else {
                        Display::None
                    };
                    if node.display != display {
                        node.display = display;
                    }
                }
                if let (Some(mut text), Some(line)) = (text, line)
                    && text.0 != line
                {
                    text.0 = line;
                }
            }
            Part::Marker => {}
            Part::Round => {
                if let (Some(mut text), Some(round)) = (text, live.last) {
                    let damage = format!(
                        "Damage {} vs {}",
                        crate::play::damage_text(round.attacker_damage),
                        crate::play::damage_text(round.defender_damage)
                    );
                    let line = match round.attacker_won {
                        Some(true) => format!(
                            "{} wins the day  +{} ground  ·  {damage}",
                            live.attacker_name, round.ground
                        ),
                        Some(false) => format!(
                            "{} wins the day  +{} ground  ·  {damage}",
                            live.defender_name, round.ground
                        ),
                        None => format!("An even day, no ground  ·  {damage}"),
                    };
                    if text.0 != line {
                        text.0 = line;
                    }
                }
            }
            Part::Result => {
                if let Some(mut text) = text
                    && text.0 != live.result
                {
                    text.0.clone_from(&live.result);
                }
            }
            Part::AwayAttacker | Part::AwayDefender => {
                let value = if tag.part == Part::AwayAttacker {
                    live.target.0
                } else {
                    live.target.1
                };
                let line = format!("{:.0} points away", (goal - value).max(0.));
                if let Some(mut text) = text
                    && text.0 != line
                {
                    text.0 = line;
                }
            }
        }
    }
    for (entity, mut floater, mut node, mut color) in &mut floaters {
        floater.age += dt;
        let t = floater.age / 0.9;
        if t >= 1. {
            commands.entity(entity).despawn();
            continue;
        }
        node.top = px(4. - t * 26.);
        color.0 = floater.color.with_alpha(1. - t * t);
    }
    let want = if hud.selected.is_some() { 1. } else { 0. };
    let open = hud.open + (want - hud.open) * ease;
    hud.open = open;
    if let Some((_, card)) = hud.card {
        if want == 0. && open < 0.01 {
            commands.entity(card).despawn();
            hud.card = None;
        } else if let Ok(mut node) = nodes.get_mut(card) {
            let shown = RIGHT_MARGIN + STACK_WIDTH + 10.;
            node.right = px(-CARD_WIDTH + (CARD_WIDTH + shown) * open);
        }
    }
}

/// Keeps each marker pinned to its province as the camera moves.
#[allow(clippy::too_many_arguments)]
pub fn place_markers(
    game: Res<Game>,
    hud: Res<BattleHud>,
    rig: Res<crate::camera::Rig>,
    land: Res<crate::ground::Land>,
    options: Res<crate::runtime::Options>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::camera::WorldCamera>>,
    mut markers: Query<(&Hud, &mut Node)>,
) {
    let w = &game.sim.world;
    let size = options.ui_size(&window);
    let mut items: Vec<_> = markers
        .iter_mut()
        .filter(|(tag, _)| tag.part == Part::Marker)
        .filter_map(|(tag, node)| hud.live.get(&tag.province).map(|l| (tag.province, l, node)))
        .collect();
    // Your battles claim their spot first; a marker that would sit on top of one
    // already shown is hidden rather than stacked into an unreadable pile.
    items.sort_by_key(|(province, live, _)| (live.compact, *province));
    let mut placed: Vec<Rect> = Vec::new();
    for (province, live, mut node) in items {
        let p = &w.provinces[province as usize];
        let at = if game.detail {
            land.try_anchor(p.id)
                .map(|near| Vec3::new(near.x, 0.25, near.y))
        } else {
            let q = Vec2::from_array(p.center.map(|v| v as f32 / 100.));
            Some(Vec3::new(
                crate::camera::nearest_copy(q.x, rig.target.x),
                crate::landscape::height(w, q) + 0.1,
                q.y,
            ))
        };
        let screen = at.and_then(|at| camera.0.world_to_viewport(camera.1, at).ok());
        let (half, height) = (if live.compact { 52. } else { 88. }, 32.);
        let rect = screen.map(|s| Rect::new(s.x - half, s.y - 42., s.x + half, s.y - 42. + height));
        // A won battle waiting on cargo says so on its card; its marker adds nothing.
        let visible = live.siege.is_none()
            && screen.is_some_and(|s| {
                s.x > 190. && s.x < size.x - STACK_WIDTH - 110. && s.y > 76. && s.y < size.y - 70.
            })
            && rect.is_some_and(|r| placed.iter().all(|q| q.intersect(r).is_empty()));
        if visible && let Some(r) = rect {
            placed.push(r);
        }
        let display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if let Some(r) = rect {
            node.left = px(r.min.x);
            node.top = px(r.min.y);
        }
    }
}

/// Holds each result banner, then fades it out.
pub fn animate_banners(
    mut commands: Commands,
    time: Res<Time>,
    mut banners: Query<(Entity, &mut Banner, &Children)>,
    mut parts: Query<(&mut TextColor, &mut BackgroundColor, &mut BorderColor)>,
) {
    for (entity, mut banner, children) in &mut banners {
        banner.age += time.delta_secs();
        if banner.age >= BANNER_SECONDS {
            commands.entity(entity).despawn();
            continue;
        }
        let alpha = ((BANNER_SECONDS - banner.age) / 0.8).clamp(0., 1.);
        for child in children.iter() {
            if let Ok((mut text, mut background, mut border)) = parts.get_mut(child) {
                text.0 = banner.colour.with_alpha(alpha);
                background.0 = GLASS.with_alpha(GLASS.alpha() * alpha);
                *border = BorderColor::all(banner.colour.with_alpha(alpha));
            }
        }
    }
}
