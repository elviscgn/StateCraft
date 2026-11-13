//! Native dock components measured from the approved StateCraft handoff.
use crate::{
    icons::Icons,
    navigation::{Navigation, Screen},
    runtime::*,
};
use bevy::{
    picking::hover::Hovered,
    prelude::*,
    text::{FontSize, FontWeight},
    ui::Pressed,
    ui_widgets::{Activate, Button},
    window::PrimaryWindow,
};
use statecraft_sim::{Build, Good, Industry, World};
pub(crate) const INK: Color = Color::srgb_u8(240, 237, 230);
pub(crate) const INK2: Color = Color::srgb_u8(185, 180, 170);
pub(crate) const MUTED: Color = Color::srgb_u8(143, 139, 128);
pub(crate) const ACCENT: Color = Color::srgb_u8(221, 166, 63);
pub(crate) const PANEL: Color = Color::srgb_u8(24, 24, 22);
pub(crate) const LINE: Color = Color::srgb_u8(49, 48, 44);
pub(crate) const CARD: Color = Color::srgb_u8(33, 32, 29);
pub(crate) const POS: Color = Color::srgb_u8(79, 181, 143);
pub(crate) const WARM: Color = Color::srgb_u8(231, 135, 92);
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Field {
    Nation,
    Treasury,
    Net,
    People,
    Research,
    Stability,
    Date,
    Clock,
    Province,
    AllCountry,
    TradeStatus,
    PanelTitle,
    PanelSubtitle,
}
#[derive(Component, Clone, Copy, PartialEq)]
pub struct ClickAction(pub Action);
#[derive(Component, Clone, Copy, PartialEq)]
pub struct Available(pub bool);
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Button,
    Ghost,
    Primary,
    Nav,
    Tab,
    Segment,
    Pill,
}
#[derive(Component)]
pub struct ButtonLabel;
#[derive(Component)]
pub struct ButtonIcon;
#[derive(Component)]
pub struct PanelFrame;
#[derive(Component)]
pub struct PanelTabs;
#[derive(Component)]
pub struct Workspace;
#[derive(Component)]
pub struct BuildBar;
#[derive(Component)]
pub struct Catalogue;
#[derive(Component)]
pub struct Pager;
#[derive(Component)]
pub struct WorldSummary;
#[derive(Component)]
pub struct WorldTools;
#[derive(Component)]
pub struct ResourcesTools;
#[derive(Component)]
pub struct Activity;
#[derive(Component)]
pub struct RailGroup;
#[derive(Component)]
pub struct PlayerFlag;
#[derive(Component)]
pub struct TopFigure(Field);

pub(crate) fn label(
    parent: &mut ChildSpawnerCommands,
    value: impl Into<String>,
    size: f32,
    color: Color,
) -> Entity {
    parent
        .spawn((
            Text::new(value),
            TextFont {
                font_size: FontSize::Px(size),
                weight: FontWeight::NORMAL,
                ..default()
            },
            TextColor(color),
        ))
        .id()
}
pub(crate) fn bold(
    parent: &mut ChildSpawnerCommands,
    value: impl Into<String>,
    size: f32,
    color: Color,
) -> Entity {
    let id = label(parent, value, size, color);
    parent.commands().entity(id).insert(TextFont {
        font_size: FontSize::Px(size),
        weight: FontWeight::SEMIBOLD,
        ..default()
    });
    id
}
fn dynamic(
    parent: &mut ChildSpawnerCommands,
    field: Field,
    size: f32,
    color: Color,
    strong: bool,
) -> Entity {
    let id = if strong {
        bold(parent, "", size, color)
    } else {
        label(parent, "", size, color)
    };
    parent.commands().entity(id).insert(field);
    id
}
pub(crate) fn icon(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    key: &str,
    size: f32,
    color: Color,
) -> Entity {
    parent
        .spawn((
            ImageNode {
                image: icons.get(key),
                color,
                ..default()
            },
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.,
                ..default()
            },
        ))
        .id()
}
/// Full-colour artwork (goods illustrations, portrait studies): never tinted like the
/// monochrome icons. A missing binding keeps the box so rows stay aligned.
pub(crate) fn art(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    key: &str,
    width: f32,
    height: f32,
) {
    let mut node = parent.spawn(Node {
        width: px(width),
        height: px(height),
        flex_shrink: 0.,
        ..default()
    });
    if let Some(image) = icons.find(key) {
        node.insert(ImageNode::new(image));
    }
}
/// A ledger row led by a good's illustration; the name stays as the label.
pub(crate) fn good_ledger(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    good: Good,
    value: String,
    color: Color,
) {
    parent
        .spawn((
            Node {
                width: percent(100),
                min_height: px(34),
                padding: UiRect::vertical(px(5)),
                align_items: AlignItems::Center,
                column_gap: px(8),
                border: UiRect::bottom(px(1)),
                ..default()
            },
            BorderColor::all(LINE),
        ))
        .with_children(|p| {
            art(p, icons, crate::icons::good_art(good), 24., 24.);
            p.spawn(Node {
                flex_grow: 1.,
                ..default()
            })
            .with_children(|name| {
                label(name, good.name(), 13., INK2);
            });
            bold(p, value, 14., color);
        });
}
pub(crate) fn flag(parent: &mut ChildSpawnerCommands, icons: &Icons, key: &str, width: f32) {
    flag_for(parent, icons, key, width, u16::MAX);
}
pub(crate) fn flag_for(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    key: &str,
    width: f32,
    _country: u16,
) {
    if !key.is_empty() {
        parent.spawn((
            ImageNode {
                image: icons.get(&format!("flags/{key}")),
                ..default()
            },
            Node {
                width: px(width),
                height: px(width * 2. / 3.),
                flex_shrink: 0.,
                border_radius: BorderRadius::all(px(2)),
                overflow: Overflow::clip(),
                ..default()
            },
        ));
    }
}
pub(crate) fn section(parent: &mut ChildSpawnerCommands, title: &str, aside: Option<String>) {
    parent
        .spawn(Node {
            width: percent(100),
            min_height: px(20),
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: px(12),
            ..default()
        })
        .with_children(|p| {
            bold(p, title, 13., INK);
            p.spawn((
                Node {
                    flex_grow: 1.,
                    height: px(1),
                    ..default()
                },
                BackgroundColor(LINE),
            ));
            if let Some(text) = aside {
                label(p, text, 12., MUTED);
            }
        });
}
fn dot(parent: &mut ChildSpawnerCommands, color: Color) {
    parent.spawn((
        Node {
            width: px(7),
            height: px(7),
            flex_shrink: 0.,
            border_radius: BorderRadius::MAX,
            margin: UiRect::top(px(5)),
            ..default()
        },
        BackgroundColor(color),
    ));
}
pub(crate) fn control(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    action: Action,
    width: Val,
    style: Style,
    art: Option<(&Icons, &str)>,
    field: Option<Field>,
) -> Entity {
    let nav = style == Style::Nav;
    let tab = style == Style::Tab;
    parent
        .spawn((
            Button,
            Hovered::default(),
            ClickAction(action),
            Available(true),
            style,
            Node {
                width: if nav { px(164) } else { width },
                margin: if nav {
                    UiRect::horizontal(px(6))
                } else {
                    UiRect::ZERO
                },
                align_self: if matches!(width, Val::Auto) {
                    AlignSelf::FlexStart
                } else {
                    AlignSelf::Auto
                },
                min_height: px(if nav {
                    40.
                } else if tab {
                    36.
                } else if style == Style::Segment {
                    28.
                } else if matches!(action, Action::Strike(_)) {
                    60.
                } else {
                    32.
                }),
                flex_shrink: 0.,
                padding: UiRect::horizontal(px(if nav {
                    14.
                } else if matches!(action, Action::MapMode(_)) {
                    10.
                } else if matches!(style, Style::Ghost | Style::Tab) {
                    0.
                } else {
                    10.
                })),
                justify_content: if nav {
                    JustifyContent::FlexStart
                } else {
                    JustifyContent::Center
                },
                align_items: AlignItems::Center,
                column_gap: px(if nav { 10. } else { 6. }),
                border: if nav {
                    UiRect::left(px(3))
                } else if tab {
                    UiRect::bottom(px(2))
                } else {
                    UiRect::all(px(1))
                },
                border_radius: BorderRadius::all(px(if style == Style::Pill { 18. } else { 4. })),
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(Color::NONE),
            BoxShadow(if style == Style::Primary {
                vec![ShadowStyle {
                    color: Color::srgba(0.867, 0.651, 0.247, 0.18),
                    x_offset: px(0),
                    y_offset: px(4),
                    spread_radius: px(0),
                    blur_radius: px(14),
                }]
            } else {
                Vec::new()
            }),
        ))
        .with_children(|p| {
            if let Some((icons, key)) = art {
                let e = icon(p, icons, key, if nav { 17. } else { 16. }, INK2);
                p.commands().entity(e).insert(ButtonIcon);
            }
            if !title.is_empty() || field.is_some() {
                let e = bold(
                    p,
                    title,
                    if matches!(action, Action::DismissCountry | Action::Strike(_)) {
                        20.
                    } else {
                        13.
                    },
                    INK2,
                );
                p.commands().entity(e).insert(ButtonLabel);
                if let Some(f) = field {
                    p.commands().entity(e).insert(f);
                }
            }
        })
        .id()
}
pub fn activate(
    event: On<Activate>,
    buttons: Query<(&ClickAction, &Available)>,
    mut intents: ResMut<Intents>,
) {
    if let Ok((action, available)) = buttons.get(event.entity)
        && available.0
    {
        intents.0.push(action.0);
    }
}
pub(crate) fn button(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    action: Action,
    width: Val,
    field: Option<Field>,
) {
    control(parent, title, action, width, Style::Button, None, field);
}
fn group(parent: &mut ChildSpawnerCommands, name: &str) -> Entity {
    let mut text = Entity::PLACEHOLDER;
    parent
        .spawn((
            Node {
                height: px(18),
                margin: UiRect {
                    left: px(16),
                    top: px(18),
                    bottom: px(5),
                    ..default()
                },
                ..default()
            },
            RailGroup,
        ))
        .with_children(|p| {
            text = bold(p, name, 12., MUTED);
        });
    text
}
fn figure(parent: &mut ChildSpawnerCommands, title: &str, field: Field, color: Color) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.,
                row_gap: px(0),
                ..default()
            },
            TopFigure(field),
        ))
        .with_children(|p| {
            label(p, title, 12., MUTED);
            dynamic(p, field, 15., color, true);
        });
}
/// Serif faces for map lettering: engraved capitals for countries, a text serif for places.
#[derive(Resource, Clone)]
pub struct MapFonts {
    pub capitals: Handle<Font>,
    pub places: Handle<Font>,
}
/// Like `bold`, but in one of the map serif faces.
pub(crate) fn serif(
    parent: &mut ChildSpawnerCommands,
    value: impl Into<String>,
    size: f32,
    color: Color,
    font: &Handle<Font>,
) -> Entity {
    let id = label(parent, value, size, color);
    parent.commands().entity(id).insert(TextFont {
        font: bevy::text::FontSource::Handle(font.clone()),
        font_size: FontSize::Px(size),
        weight: FontWeight::SEMIBOLD,
        ..default()
    });
    id
}
pub fn setup(
    mut commands: Commands,
    game: Res<Game>,
    icons: Res<Icons>,
    mut fonts: ResMut<Assets<Font>>,
    paper: Res<crate::chrome::Paper>,
) {
    let map_fonts = MapFonts {
        capitals: fonts.add(Font::from_bytes(
            include_bytes!("../../../assets/fonts/work-sans-variable.ttf").to_vec(),
        )),
        places: fonts.add(Font::from_bytes(
            include_bytes!("../../../assets/fonts/work-sans-variable.ttf").to_vec(),
        )),
    };
    commands.insert_resource(map_fonts.clone());
    fonts
        .insert(
            bevy::asset::AssetId::default(),
            Font::from_bytes(
                include_bytes!("../../../assets/fonts/work-sans-variable.ttf").to_vec(),
            ),
        )
        .expect("embedded Work Sans");
    let player = &game.sim.world.countries[game.sim.world.player().0 as usize];
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                height: px(56),
                padding: UiRect::horizontal(px(16)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(24),
                border: UiRect::bottom(px(1)),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(20, 20, 19)),
            BorderColor::all(LINE),
            GlobalZIndex(30),
        ))
        .with_children(|bar| {
            bar.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(24),
                flex_shrink: 0.,
                ..default()
            })
            .with_children(|left| {
                left.spawn(Node {
                    width: px(138),
                    padding: UiRect::left(px(44)),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|brand| {
                    bold(brand, "StateCraft", 19., INK);
                });
                left.spawn((
                    Button,
                    Hovered::default(),
                    ClickAction(Action::CountryTab(0)),
                    Available(true),
                    Node {
                        height: px(34),
                        padding: UiRect::left(px(24)),
                        border: UiRect::left(px(1)),
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        ..default()
                    },
                    BorderColor::all(LINE),
                ))
                .with_children(|nation| {
                    nation.spawn((
                        ImageNode {
                            image: icons.get(&format!("flags/{}", player.flag)),
                            ..default()
                        },
                        Node {
                            width: px(36),
                            height: px(24),
                            flex_shrink: 0.,
                            ..default()
                        },
                        PlayerFlag,
                    ));
                    nation
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|p| {
                            dynamic(p, Field::Nation, 14., INK, true);
                            label(p, "Your nation", 12., MUTED);
                        });
                });
            });
            bar.spawn(Node {
                flex_grow: 1.,
                justify_content: JustifyContent::Center,
                column_gap: px(24),
                ..default()
            })
            .with_children(|ledger| {
                figure(ledger, "Treasury", Field::Treasury, INK);
                figure(ledger, "Tax − transfers · avg", Field::Net, POS);
                figure(ledger, "People", Field::People, INK);
                figure(ledger, "Workforce skills", Field::Research, INK);
                figure(ledger, "Stability", Field::Stability, INK);
            });
            bar.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(12),
                flex_shrink: 0.,
                ..default()
            })
            .with_children(|time| {
                time.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    min_width: px(86),
                    ..default()
                })
                .with_children(|date| {
                    dynamic(date, Field::Date, 14., INK, true);
                    dynamic(date, Field::Clock, 12., MUTED, false);
                });
                time.spawn((
                    Node {
                        height: px(36),
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(6)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(CARD),
                    BorderColor::all(Color::srgb_u8(66, 64, 59)),
                ))
                .with_children(|speed| {
                    control(
                        speed,
                        "",
                        Action::Pause,
                        px(40),
                        Style::Ghost,
                        Some((&icons, "play")),
                        None,
                    );
                    for (title, s) in [("1×", 1), ("4×", 4), ("12×", 12)] {
                        control(
                            speed,
                            title,
                            Action::Speed(s),
                            px(38),
                            Style::Ghost,
                            None,
                            None,
                        );
                    }
                    control(
                        speed,
                        "",
                        Action::Step,
                        px(36),
                        Style::Ghost,
                        Some((&icons, "step")),
                        None,
                    );
                });
                control(
                    time,
                    "",
                    Action::Activity,
                    px(32),
                    Style::Ghost,
                    Some((&icons, "bell")),
                    None,
                );
                control(
                    time,
                    "",
                    Action::Menu,
                    px(32),
                    Style::Ghost,
                    Some((&icons, "menu")),
                    None,
                );
            });
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(56),
                bottom: px(0),
                width: px(176),
                padding: UiRect::top(px(24)),
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                border: UiRect::right(px(1)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(LINE),
            GlobalZIndex(20),
        ))
        .with_children(|rail| {
            rail.spawn((
                Node {
                    height: px(36),
                    margin: UiRect::horizontal(px(12)),
                    padding: UiRect::all(px(3)),
                    column_gap: px(2),
                    ..default()
                },
                BackgroundColor(CARD),
            ))
            .with_children(|p| {
                control(
                    p,
                    "Ground",
                    Action::Scene(true),
                    percent(50),
                    Style::Segment,
                    None,
                    None,
                );
                control(
                    p,
                    "World",
                    Action::Scene(false),
                    percent(50),
                    Style::Segment,
                    None,
                    None,
                );
            });
            group(rail, "Build");
            for (i, (name, key)) in [
                ("Industry", "industry"),
                ("Logistics", "logistics"),
                ("Energy", "energy"),
            ]
            .into_iter()
            .enumerate()
            {
                control(
                    rail,
                    name,
                    Action::GroundBuild(i as u8),
                    percent(100),
                    Style::Nav,
                    Some((&icons, key)),
                    None,
                );
            }
            let heading = group(rail, &player.name);
            // The heading follows the nation being led, not the one at launch.
            rail.commands().entity(heading).insert(Field::Nation);
            for (i, s) in Screen::ALL.into_iter().enumerate() {
                if matches!(
                    s,
                    Screen::Technology | Screen::Skills | Screen::Companies | Screen::Factories
                ) {
                    continue;
                }
                if s == Screen::Provinces {
                    control(
                        rail,
                        Screen::Factories.title(),
                        Action::Panel(Screen::Factories),
                        percent(100),
                        Style::Nav,
                        Some((&icons, Screen::Factories.icon())),
                        None,
                    );
                }
                if i == 5 {
                    group(rail, "Abroad");
                }
                if i == 7 {
                    group(rail, "Progress");
                }
                if i == 9 {
                    group(rail, "World");
                }
                let title = match s {
                    Screen::Country => "Your country",
                    Screen::Economy => "Markets",
                    Screen::Trade => "Trade",
                    Screen::Companies => "Companies",
                    _ => s.title(),
                };
                control(
                    rail,
                    title,
                    if s == Screen::Country {
                        Action::CountryTab(0)
                    } else if s == Screen::Economy {
                        Action::Markets
                    } else {
                        Action::Panel(s)
                    },
                    percent(100),
                    Style::Nav,
                    Some((&icons, s.icon())),
                    (s == Screen::Trade).then_some(Field::TradeStatus),
                );
            }
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: percent(48),
                top: px(72),
                height: px(48),
                padding: UiRect::axes(px(8), px(4)),
                align_items: AlignItems::Center,
                column_gap: px(8),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(LINE),
            GlobalZIndex(2),
            Pager,
            crate::input::PointerRegion::Overlay,
        ))
        .with_children(|p| {
            control(
                p,
                "",
                Action::NextProvince(-1),
                px(28),
                Style::Ghost,
                Some((&icons, "back")),
                None,
            );
            p.spawn(Node {
                width: px(184),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|name| {
                dynamic(name, Field::Province, 14., INK, true);
                label(name, "Province   ·   Tab to cycle", 12., MUTED);
            });
            control(
                p,
                "",
                Action::NextProvince(1),
                px(28),
                Style::Ghost,
                Some((&icons, "next")),
                None,
            );
            control(
                p,
                "All provinces",
                Action::Home,
                px(124),
                Style::Button,
                None,
                Some(Field::AllCountry),
            );
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(176),
                top: px(56),
                bottom: px(0),
                width: px(880),
                flex_direction: FlexDirection::Column,
                border: UiRect::right(px(1)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(LINE),
            GlobalZIndex(10),
            PanelFrame,
            crate::input::PointerRegion::Overlay,
            BoxShadow(vec![ShadowStyle {
                color: Color::BLACK.with_alpha(0.35),
                x_offset: px(5),
                blur_radius: px(18),
                ..default()
            }]),
        ))
        .with_children(|panel| {
            crate::chrome::backdrop(panel, &paper, crate::chrome::Surface::Body);
            // Gold rule across the top and a fine inner keyline: a restrained frame.
            panel.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    top: px(0),
                    height: px(2),
                    ..default()
                },
                BackgroundColor(ACCENT.with_alpha(0.85)),
                ZIndex(1),
                Pickable::IGNORE,
            ));
            panel.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(8),
                    right: px(8),
                    top: px(8),
                    bottom: px(8),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BorderColor::all(ACCENT.with_alpha(0.10)),
                ZIndex(1),
                Pickable::IGNORE,
            ));
            // Corner brackets on the keyline, drawn from plain nodes (no art needed).
            for (left, top) in [(true, true), (false, true), (true, false), (false, false)] {
                for horizontal in [true, false] {
                    let (w, h) = if horizontal { (18., 2.) } else { (2., 18.) };
                    let mut node = Node {
                        position_type: PositionType::Absolute,
                        width: px(w),
                        height: px(h),
                        ..default()
                    };
                    if left {
                        node.left = px(7);
                    } else {
                        node.right = px(7);
                    }
                    if top {
                        node.top = px(7);
                    } else {
                        node.bottom = px(7);
                    }
                    panel.spawn((
                        node,
                        BackgroundColor(ACCENT.with_alpha(0.75)),
                        ZIndex(1),
                        Pickable::IGNORE,
                    ));
                }
            }
            panel
                .spawn(Node {
                    height: px(84),
                    flex_shrink: 0.,
                    padding: UiRect {
                        left: px(24),
                        right: px(12),
                        top: px(12),
                        bottom: px(8),
                    },
                    align_items: AlignItems::Center,
                    column_gap: px(12),
                    ..default()
                })
                .with_children(|header| {
                    crate::chrome::backdrop(header, &paper, crate::chrome::Surface::Heading);
                    crate::chrome::emblem(header, &icons);
                    header
                        .spawn(Node {
                            flex_grow: 1.,
                            min_width: px(0),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(2),
                            ..default()
                        })
                        .with_children(|title| {
                            let id = dynamic(title, Field::PanelTitle, 24., INK, true);
                            title.commands().entity(id).insert(TextFont {
                                font: bevy::text::FontSource::Handle(map_fonts.places.clone()),
                                font_size: FontSize::Px(24.),
                                weight: FontWeight::SEMIBOLD,
                                ..default()
                            });
                            dynamic(title, Field::PanelSubtitle, 13., MUTED, false);
                        });
                    control(
                        header,
                        "",
                        Action::BackPanel,
                        px(28),
                        Style::Ghost,
                        Some((&icons, "back")),
                        None,
                    );
                    control(
                        header,
                        "",
                        Action::ClosePanel,
                        px(28),
                        Style::Ghost,
                        Some((&icons, "close")),
                        None,
                    );
                });
            panel.spawn((
                Node {
                    min_height: px(38),
                    flex_wrap: FlexWrap::Wrap,
                    flex_shrink: 0.,
                    padding: UiRect::horizontal(px(24)),
                    column_gap: px(16),
                    border: UiRect::bottom(px(1)),
                    ..default()
                },
                BorderColor::all(LINE),
                PanelTabs,
            ));
            panel.spawn((
                Node {
                    flex_grow: 1.,
                    min_height: px(0),
                    padding: UiRect {
                        left: px(24),
                        right: px(24),
                        top: px(12),
                        bottom: px(16),
                    },
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                ScrollPosition::default(),
                Workspace,
                crate::input::PointerRegion::Workspace,
            ));
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: percent(42),
                bottom: px(16),
                height: px(46),
                padding: UiRect::axes(px(16), px(6)),
                align_items: AlignItems::Center,
                column_gap: px(8),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(24)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(LINE),
            GlobalZIndex(5),
            BuildBar,
            crate::input::PointerRegion::Overlay,
        ))
        .with_children(|p| {
            bold(p, "Construction", 13., INK2);
            for (i, title) in ["Industry", "Logistics", "Energy"].into_iter().enumerate() {
                control(
                    p,
                    title,
                    Action::GroundBuild(i as u8),
                    Val::Auto,
                    Style::Pill,
                    None,
                    None,
                );
            }
        });
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(192),
            top: px(72),
            width: px(320),
            padding: UiRect::all(px(16)),
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BackgroundColor(CARD),
        BorderColor::all(ACCENT.with_alpha(0.35)),
        GlobalZIndex(3),
        WorldSummary,
        crate::input::PointerRegion::Overlay,
    ));
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(192),
                bottom: px(16),
                height: px(36),
                padding: UiRect::all(px(2)),
                column_gap: px(4),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(LINE),
            GlobalZIndex(4),
            WorldTools,
            crate::input::PointerRegion::Overlay,
        ))
        .with_children(|p| {
            for (name, mode) in [
                ("Political", 1),
                ("Terrain", 2),
                ("Satellite", 3),
                ("Trade", 4),
                ("Resources", 5),
            ] {
                control(
                    p,
                    name,
                    Action::MapMode(mode),
                    Val::Auto,
                    Style::Ghost,
                    None,
                    None,
                );
            }
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(16),
                top: px(72),
                width: px(244),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(LINE),
            GlobalZIndex(4),
            ResourcesTools,
            crate::input::PointerRegion::Overlay,
        ))
        .with_children(|panel| {
            bold(panel, "WORLD RESOURCES", 15., INK);
            control(
                panel,
                "All resources",
                Action::ResourceFilter(None),
                percent(100),
                Style::Ghost,
                None,
                None,
            );
            panel
                .spawn(Node {
                    width: percent(100),
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(4),
                    row_gap: px(4),
                    ..default()
                })
                .with_children(|filters| {
                    for family in crate::earth::ResourceFamily::ALL {
                        let button = control(
                            filters,
                            family.name(),
                            Action::ResourceFilter(Some(family)),
                            px(106),
                            Style::Ghost,
                            None,
                            None,
                        );
                        filters.commands().entity(button).with_children(|p| {
                            dot(p, family.color());
                        });
                    }
                });
            label(
                panel,
                "Brighter = richer for that mineral. Click a country, then one of its provinces.",
                11.,
                MUTED,
            );
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(16),
                bottom: px(16),
                height: px(36),
                column_gap: px(8),
                ..default()
            },
            GlobalZIndex(4),
            WorldTools,
            crate::input::PointerRegion::Overlay,
        ))
        .with_children(|p| {
            control(
                p,
                "",
                Action::Zoom(-1),
                px(32),
                Style::Button,
                Some((&icons, "minus")),
                None,
            );
            control(
                p,
                "",
                Action::Zoom(1),
                px(32),
                Style::Button,
                Some((&icons, "plus")),
                None,
            );
            control(
                p,
                &player.name,
                Action::Focus,
                Val::Auto,
                Style::Button,
                Some((&icons, "focus")),
                None,
            );
            control(
                p,
                "World",
                Action::WorldOverview,
                Val::Auto,
                Style::Button,
                Some((&icons, "globe")),
                None,
            );
        });
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            top: px(72),
            width: px(288),
            padding: UiRect::all(px(16)),
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BackgroundColor(CARD),
        BorderColor::all(LINE),
        GlobalZIndex(15),
        Activity,
        crate::input::PointerRegion::Overlay,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(192),
            right: px(16),
            bottom: px(16),
            height: Val::Auto,
            max_height: percent(65),
            overflow: Overflow::scroll_y(),
            padding: UiRect::all(px(16)),
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor::all(LINE),
        GlobalZIndex(12),
        Catalogue,
        ScrollPosition::default(),
        crate::input::PointerRegion::Overlay,
    ));
}
fn set_display(node: &mut Mut<Node>, visible: bool) {
    let d = if visible {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != d {
        node.display = d;
    }
}
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn refresh(
    game: Res<Game>,
    options: Res<Options>,
    clock: Res<GameClock>,
    nav: Res<Navigation>,
    style: Res<crate::landscape::MapStyle>,
    icons: Res<Icons>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut fields: Query<(&Field, &mut Text)>,
    mut nodes: Query<(
        &mut Node,
        Has<PanelFrame>,
        Has<Pager>,
        Has<BuildBar>,
        Has<WorldSummary>,
        Has<WorldTools>,
        Has<ResourcesTools>,
        Has<Activity>,
        Has<Catalogue>,
    )>,
    mut flags: Query<&mut ImageNode, With<PlayerFlag>>,
) {
    let w = &game.sim.world;
    let c = &w.countries[w.player().0 as usize];
    let recent = statecraft_sim::reporting::recent(w, c.id);
    for (mut node, panel, pager, bar, summary, tools, resources, activity, catalogue) in &mut nodes
    {
        if panel {
            set_display(&mut node, nav.screen.is_some() && !nav.peek);
            let width = px(nav.panel_width(options.ui_size(&window)));
            if node.width != width {
                node.width = width;
            }
        }
        if pager {
            set_display(&mut node, game.detail);
        }
        if bar {
            set_display(
                &mut node,
                game.detail && nav.catalogue.is_none() && (nav.screen.is_none() || nav.peek),
            );
        }
        if summary {
            set_display(
                &mut node,
                !game.detail && !nav.summary_hidden && (nav.screen.is_none() || nav.peek),
            );
        }
        if tools {
            set_display(&mut node, !game.detail);
        }
        if resources {
            set_display(&mut node, !game.detail && style.mode == 5);
        }
        if activity {
            set_display(&mut node, nav.activity);
        }
        if catalogue {
            set_display(
                &mut node,
                game.detail && nav.catalogue.is_some() && (nav.screen.is_none() || nav.peek),
            );
        }
    }
    for mut node in &mut flags {
        let image = icons.get(&format!("flags/{}", c.flag));
        if node.image != image {
            node.image = image;
        }
    }
    for (f, mut text) in &mut fields {
        let value = match f {
            Field::Nation => c.name.clone(),
            Field::Treasury => money(c.treasury),
            Field::Net => signed_average(recent.tax - recent.transfers, recent.days),
            Field::People => people(w.people(c.id)),
            // National skills: what schools build and what unlocks industries.
            Field::Research if c.society.active => format!("{}%", c.society.skills / 10_000),
            Field::Research | Field::Stability => "—".into(),
            Field::Date => format!("Day {:04}", w.day),
            Field::Clock => {
                if clock.paused {
                    "Paused".into()
                } else {
                    format!("Running · {}×", clock.speed)
                }
            }
            Field::Province => {
                let p = &w.provinces[game.selected.0 as usize];
                // A neighbour's province can be selected on the continuous ground; say so.
                if p.owner == c.id {
                    p.name.clone()
                } else {
                    format!("{} · {}", p.name, w.countries[p.owner.0 as usize].name)
                }
            }
            Field::AllCountry => format!("All {}", c.name),
            Field::TradeStatus => if c.trade_open {
                "Trade · Open"
            } else {
                "Trade · Closed"
            }
            .into(),
            Field::PanelTitle => nav.screen.map_or("", Screen::title).into(),
            // The war room is always the player's own, whoever the map has selected.
            Field::PanelSubtitle if nav.screen == Some(Screen::Military) => {
                Screen::Military.subtitle().into()
            }
            Field::PanelSubtitle => format!(
                "Inspecting {} · {}",
                w.countries[game.inspected_country().0 as usize].name,
                nav.screen.map_or("", Screen::subtitle)
            ),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}
/// Real people, compact: 2.2M, 1.45B, 9,000.
pub fn people(n: u64) -> String {
    let short = |v: f64, unit: &str| {
        let text = if v >= 100. {
            format!("{v:.0}")
        } else if v >= 10. {
            format!("{v:.1}")
        } else {
            format!("{v:.2}")
        };
        let text = text.trim_end_matches('0').trim_end_matches('.').to_string();
        format!("{text}{unit}")
    };
    match n {
        1_000_000_000.. => short(n as f64 / 1e9, "B"),
        1_000_000.. => short(n as f64 / 1e6, "M"),
        _ => number(n as i64),
    }
}
/// Generating capacity: each running batch draws its recipe's megawatts.
pub fn power(mw: u32) -> String {
    if mw >= 1_000 {
        format!("{:.1} GW", f64::from(mw) / 1_000.)
    } else {
        format!("{mw} MW")
    }
}
/// The tier colour: white, yellow, aqua and light purple, slightly muted.
pub fn tier_color(t: statecraft_sim::Tier) -> Color {
    let [r, g, b] = t.colour();
    Color::srgb_u8(r, g, b)
}
/// Money for display, in US dollars. The simulation counts money in Crowns;
/// [`statecraft_sim::calibration::USD_PER_CROWN`] converts them at the rate under
/// which staple grain prices match the world (see `docs/units.md`).
pub fn money(crowns: i64) -> String {
    let usd = i128::from(crowns) * i128::from(statecraft_sim::calibration::USD_PER_CROWN);
    dollars(usd as f64)
}
/// Average only for presentation. Convert before division so a small sale over
/// thirty days does not round to zero whole Crowns and disappear again.
pub(crate) fn money_average(crowns: i64, days: u32) -> String {
    dollars(
        crowns as f64 * statecraft_sim::calibration::USD_PER_CROWN as f64 / f64::from(days.max(1)),
    )
}
fn signed_average(crowns: i64, days: u32) -> String {
    format!(
        "{}{}",
        if crowns >= 0 { "+" } else { "" },
        money_average(crowns, days)
    )
}
fn dollars(usd: f64) -> String {
    let sign = if usd < 0. { "-" } else { "" };
    let v = usd.abs();
    let body = match v {
        x if x >= 1e12 => format!("{:.2}T", x / 1e12),
        x if x >= 1e9 => format!("{:.2}B", x / 1e9),
        x if x >= 1e6 => format!("{:.2}M", x / 1e6),
        x if x >= 1e3 => format!("{:.1}k", x / 1e3),
        x => format!("{x:.0}"),
    };
    format!("{sign}${body}")
}
/// The price of one item in US dollars.
pub fn price_each(crowns: i64) -> String {
    format!("{} each", money(crowns))
}

/// [`money`] with an explicit sign for gains.
pub fn signed_money(crowns: i64) -> String {
    if crowns >= 0 {
        format!("+{}", money(crowns))
    } else {
        money(crowns)
    }
}

pub fn number(n: i64) -> String {
    let negative = n < 0;
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if negative {
        out.insert(0, '-');
    }
    out
}
fn attention(w: &World, country: statecraft_sim::CountryId) -> usize {
    w.provinces
        .iter()
        .filter(|p| p.owner == country)
        .filter(|p| {
            p.status.iter().any(|s| {
                !matches!(
                    s,
                    statecraft_sim::Bottleneck::Idle | statecraft_sim::Bottleneck::Operating
                )
            })
        })
        .count()
}
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn button_colors(
    brand: Res<crate::branding::BrandState>,
    nav: Res<Navigation>,
    game: Res<Game>,
    clock: Res<GameClock>,
    style: Res<crate::landscape::MapStyle>,
    mut buttons: Query<(
        &ClickAction,
        &Style,
        &Hovered,
        Has<Pressed>,
        &Available,
        &Children,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut text: Query<&mut TextColor, With<ButtonLabel>>,
    mut art: Query<&mut ImageNode, With<ButtonIcon>>,
    icons: Res<Icons>,
) {
    let p = brand.palette();
    for (action, kind, hover, pressed, available, children, mut background, mut border) in
        &mut buttons
    {
        let selected = match action.0 {
            Action::Panel(s) => nav.rail_screen() == Some(s),
            Action::CountryTab(_) => nav.screen == Some(Screen::Country),
            Action::Markets => nav.screen == Some(Screen::Economy) && nav.tab == 2,
            // One selected section at a time: an open management panel owns the highlight.
            Action::GroundBuild(tab) | Action::Catalogue(tab) => {
                nav.catalogue == Some(tab) && (nav.screen.is_none() || nav.peek)
            }
            Action::Tab(tab) => nav.tab == tab,
            Action::OrderAmount(amount) => nav.order_amount() == amount,
            Action::Market(good) => nav.good == Some(good),
            Action::ChartMetric(m) => nav.chart_metric == m,
            Action::BuildCategory(c) => nav.build_category == c,
            Action::GdpSort(s) => nav.gdp_sort == s,
            Action::InventoryView(country) => nav.inventory_country == country,
            Action::PickGood(good) => nav.good == Some(good),
            Action::OrderForPlants(plants) => nav.order_for_plants == plants,
            Action::Select(id) => game.selected == id,
            Action::ChartSeries(code) => {
                crate::play::chosen_series(&nav, &game.sim.world).contains(&code)
            }
            Action::Scene(local) => game.detail == local,
            Action::Speed(speed) => !clock.paused && clock.speed == speed,
            Action::MapMode(mode) => style.mode == mode,
            Action::ResourceFilter(kind) => style.resource_filter == kind,
            _ => false,
        };
        let (bg, line, ink) = if !available.0 {
            (p.disabled, p.line, p.muted)
        } else if *kind == Style::Primary || (*kind == Style::Segment && selected) {
            (p.accent, p.accent, Color::srgb_u8(29, 22, 8))
        } else if selected
            && *kind == Style::Ghost
            && matches!(action.0, Action::MapMode(_) | Action::ResourceFilter(_))
        {
            (p.hover, p.accent, p.ink)
        } else if selected && *kind == Style::Nav {
            (Color::srgb_u8(55, 47, 28), p.accent, p.ink)
        } else if *kind == Style::Tab {
            (
                Color::NONE,
                if selected { p.accent } else { Color::NONE },
                if selected { p.ink } else { p.muted },
            )
        } else if pressed {
            (p.pressed, p.accent, p.ink)
        } else if hover.get() {
            (
                p.hover,
                if matches!(kind, Style::Button | Style::Pill) {
                    p.line
                } else {
                    Color::NONE
                },
                p.ink,
            )
        } else if matches!(kind, Style::Button | Style::Pill) {
            (Color::NONE, p.line, p.ink)
        } else {
            (
                Color::NONE,
                Color::NONE,
                if selected { p.ink } else { INK2 },
            )
        };
        if background.0 != bg {
            background.0 = bg;
        }
        let wanted = BorderColor::all(line);
        if *border != wanted {
            *border = wanted;
        }
        for child in children.iter() {
            if let Ok(mut color) = text.get_mut(child)
                && color.0 != ink
            {
                color.0 = ink;
            }
            if let Ok(mut image) = art.get_mut(child) {
                if image.color != ink {
                    image.color = ink;
                }
                if matches!(action.0, Action::Pause) {
                    let handle = icons.get(if clock.paused { "play" } else { "pause" });
                    if image.image != handle {
                        image.image = handle;
                    }
                }
            }
        }
    }
}
pub fn label_buttons(
    mut buttons: Query<(&ClickAction, &Children, &mut bevy::a11y::AccessibilityNode), With<Button>>,
    text: Query<&Text>,
) {
    for (action, children, mut accessible) in &mut buttons {
        let title = children
            .iter()
            .filter_map(|id| text.get(id).ok())
            .map(|t| t.0.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let name = if title.is_empty() {
            match action.0 {
                Action::Pause => "Pause or resume",
                Action::Step => "Advance one day",
                Action::Menu => "Menu",
                Action::Activity => "Activity",
                Action::ClosePanel => "Close panel",
                Action::BackPanel => "Back",
                Action::NextProvince(-1) => "Previous province",
                Action::NextProvince(_) => "Next province",
                _ => "Control",
            }
            .to_string()
        } else {
            title
        };
        if accessible.label() != Some(name.as_str()) {
            accessible.set_label(name);
        }
    }
}
pub(crate) fn metric(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    value: String,
    detail: &str,
    color: Color,
) {
    parent
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                padding: UiRect::axes(px(16), px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                border: UiRect::right(px(1)),
                ..default()
            },
            BorderColor::all(LINE),
        ))
        .with_children(|p| {
            bold(p, title, 13., MUTED);
            p.spawn(Node {
                align_items: AlignItems::Baseline,
                column_gap: px(4),
                ..default()
            })
            .with_children(|row| {
                bold(row, value, 24., color);
                label(row, detail, 12., MUTED);
            });
        });
}
pub(crate) fn ledger(parent: &mut ChildSpawnerCommands, key: &str, value: String, color: Color) {
    parent
        .spawn((
            Node {
                width: percent(100),
                min_height: px(34),
                padding: UiRect::vertical(px(7)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::bottom(px(1)),
                ..default()
            },
            BorderColor::all(LINE),
        ))
        .with_children(|p| {
            label(p, key, 13., INK2);
            bold(p, value, 14., color);
        });
}
pub(crate) fn card(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    detail: impl Into<String>,
    action: Option<(&str, Action)>,
) {
    parent
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::axes(px(16), px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(LINE),
        ))
        .with_children(|p| {
            p.spawn(Node {
                column_gap: px(12),
                ..default()
            })
            .with_children(|row| {
                dot(row, WARM);
                row.spawn(Node {
                    flex_grow: 1.,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(3),
                    ..default()
                })
                .with_children(|text| {
                    bold(text, title, 14., INK);
                    label(text, detail, 13., MUTED);
                    if let Some((title, action)) = action {
                        control(text, title, action, Val::Auto, Style::Primary, None, None);
                    }
                });
            });
        });
}
fn province_rows(parent: &mut ChildSpawnerCommands, w: &World, game: &Game) {
    for p in w
        .provinces
        .iter()
        .filter(|p| p.owner == game.inspected_country())
    {
        parent
            .spawn(Node {
                height: px(52),
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(12),
                ..default()
            })
            .with_children(|row| {
                dot(
                    row,
                    if game.sim.world.day == 0 {
                        MUTED
                    } else if p
                        .status
                        .iter()
                        .any(|s| matches!(s, statecraft_sim::Bottleneck::Input(_)))
                    {
                        WARM
                    } else {
                        POS
                    },
                );
                row.spawn(Node {
                    flex_grow: 1.,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    ..default()
                })
                .with_children(|name| {
                    control(
                        name,
                        &p.name,
                        Action::Select(p.id),
                        Val::Auto,
                        Style::Ghost,
                        None,
                        None,
                    );
                    label(
                        name,
                        if p.fertile {
                            "Fertile land"
                        } else {
                            "Industrial province"
                        },
                        12.,
                        MUTED,
                    );
                });
                label(
                    row,
                    format!(
                        "{} works",
                        p.industries.iter().map(|v| u32::from(*v)).sum::<u32>()
                            + u32::from(p.machine_tool_workshops)
                    ),
                    12.,
                    MUTED,
                );
            });
    }
}
fn today(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    game: &Game,
    briefing: &mut crate::play::Briefing,
) {
    let c = &w.countries[game.inspected_country().0 as usize];
    let recent = statecraft_sim::reporting::recent(w, c.id);
    if c.id == w.player() {
        crate::journey_ui::detail(parent, w, icons);
        crate::play::adviser(parent, w, icons, briefing);
    }
    let provinces: Vec<_> = w.provinces.iter().filter(|p| p.owner == c.id).collect();
    let installed: usize = provinces
        .iter()
        .map(|p| {
            p.industries.iter().map(|v| usize::from(*v)).sum::<usize>()
                + usize::from(p.machine_tool_workshops)
        })
        .sum();
    let running = provinces
        .iter()
        .flat_map(|p| p.last_batches)
        .filter(|n| *n > 0)
        .count();
    let short = provinces
        .iter()
        .flat_map(|p| p.status)
        .filter(|s| matches!(s, statecraft_sim::Bottleneck::Input(_)))
        .count();
    parent
        .spawn((
            Node {
                min_height: px(69),
                width: percent(100),
                flex_shrink: 0.,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(LINE),
        ))
        .with_children(|k| {
            metric(
                k,
                "Works running",
                running.to_string(),
                &format!("of {installed}"),
                INK,
            );
            metric(k, "Short of inputs", short.to_string(), "", WARM);
            metric(
                k,
                "Idle",
                installed.saturating_sub(running).to_string(),
                "",
                INK,
            );
            metric(
                k,
                "Trade balance / day",
                signed_average(recent.exports - recent.imports, recent.days),
                &format!("{}-day average", recent.days),
                if recent.exports < recent.imports {
                    WARM
                } else {
                    POS
                },
            );
            metric(
                k,
                "Energy used",
                provinces
                    .iter()
                    .map(|p| p.energy_used)
                    .sum::<u32>()
                    .to_string(),
                "MW",
                INK,
            );
        });
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(24),
            ..default()
        })
        .with_children(|columns| {
            columns
                .spawn(Node {
                    width: percent(52),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12),
                    ..default()
                })
                .with_children(|left| {
                    section(
                        left,
                        "Production constraints",
                        Some(attention(w, game.inspected_country()).to_string()),
                    );
                    if w.day == 0 {
                        card(
                            left,
                            "Economy is ready",
                            "Advance a day to see production, wages and household demand.",
                            Some(("Advance one day", Action::Step)),
                        );
                    }
                    let mut count = 0;
                    for p in &provinces {
                        for build in production_builds(p) {
                            let cause = production_status(w, p, build);
                            if matches!(
                                cause,
                                statecraft_sim::Bottleneck::Idle
                                    | statecraft_sim::Bottleneck::Operating
                            ) {
                                continue;
                            }
                            card(
                                left,
                                &format!("{} · {}", build.name(), p.name),
                                format!("{}", cause),
                                Some(("See the works", Action::Tab(1))),
                            );
                            count += 1;
                            if count >= 3 {
                                break;
                            }
                        }
                        if count >= 3 {
                            break;
                        }
                    }
                    if w.day > 0 && count == 0 {
                        card(
                            left,
                            "No production alerts",
                            "Installed works have no reported input or capacity constraint.",
                            Some(("See production", Action::Tab(1))),
                        );
                    }
                    section(left, "National accounts", None);
                    ledger(
                        left,
                        "Tax receipts",
                        format!("{} / day", money(c.report.tax)),
                        INK,
                    );
                    ledger(
                        left,
                        "Household transfers",
                        format!("{} / day", money(c.report.public_transfers)),
                        INK,
                    );
                });
            columns
                .spawn(Node {
                    flex_grow: 1.,
                    flex_basis: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(8),
                    ..default()
                })
                .with_children(|right| {
                    section(right, "Provinces", Some("Select one to inspect".into()));
                    province_rows(right, w, game);
                    if c.id == w.player() {
                        section(right, "You could", None);
                        right
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: px(4),
                                ..default()
                            })
                            .with_children(|p| {
                                bold(p, "Develop your industry", 14., INK);
                                label(
                                    p,
                                    "Place facilities on valid land in your provinces.",
                                    13.,
                                    MUTED,
                                );
                            });
                    }
                    section(
                        right,
                        if w.local_freight.is_some() {
                            "Provincial stocks · on hand total"
                        } else {
                            "National stockpiles"
                        },
                        None,
                    );
                    for good in Good::ALL {
                        good_ledger(
                            right,
                            icons,
                            good,
                            statecraft_sim::calibration::item_count(
                                w.country_stock(c.id)[good.index()],
                            ),
                            INK,
                        );
                    }
                });
        });
}
fn production_builds(p: &statecraft_sim::Province) -> impl Iterator<Item = Build> + '_ {
    Industry::ALL
        .into_iter()
        .map(Build::Industry)
        .chain([Build::MachineToolWorkshop])
        .filter(|b| p.level_of(*b) > 0)
}
fn production_batches(p: &statecraft_sim::Province, build: Build) -> u32 {
    match build {
        Build::MachineToolWorkshop => p.workshop_last_batches,
        Build::Industry(i) => p.industry_batches(i),
        _ => 0,
    }
}
fn production_status(
    w: &World,
    p: &statecraft_sim::Province,
    build: Build,
) -> statecraft_sim::Bottleneck {
    use statecraft_sim::Bottleneck;
    let industry = build.industry().expect("production building");
    let mut status = None;
    for d in &w.plant_freight.depots {
        let t = d.terminal;
        if t.province == p.id
            && t.industry == Some(industry)
            && t.workshop == (build == Build::MachineToolWorkshop)
            && t.unit < p.level_of(build)
        {
            if !matches!(d.status, Bottleneck::Operating | Bottleneck::Idle) {
                return d.status;
            }
            status = Some(d.status);
        }
    }
    status.unwrap_or(p.status[industry.index()])
}
fn production(parent: &mut ChildSpawnerCommands, w: &World, icons: &Icons, game: &Game) {
    section(
        parent,
        "Installed works",
        Some("Select a good to open its market".into()),
    );
    parent
        .spawn((
            Node {
                height: px(30),
                width: percent(100),
                column_gap: px(16),
                ..default()
            },
            BackgroundColor(CARD),
        ))
        .with_children(|row| {
            for (name, width) in [
                ("Works", percent(32)),
                ("Province", percent(26)),
                ("Output / day", percent(20)),
                ("Status", percent(22)),
            ] {
                row.spawn(Node {
                    width,
                    padding: UiRect::all(px(6)),
                    ..default()
                })
                .with_children(|p| {
                    bold(p, name, 12., MUTED);
                });
            }
        });
    for p in w
        .provinces
        .iter()
        .filter(|p| p.owner == game.inspected_country())
    {
        for build in production_builds(p) {
            let level = p.level_of(build);
            let recipe = build.recipe_on(w.map).expect("production building");
            let batches = production_batches(p, build);
            let status = production_status(w, p, build);
            parent
                .spawn((
                    Node {
                        min_height: px(52),
                        width: percent(100),
                        align_items: AlignItems::Center,
                        column_gap: px(16),
                        border: UiRect::bottom(px(1)),
                        ..default()
                    },
                    BorderColor::all(LINE),
                ))
                .with_children(|row| {
                    row.spawn(Node {
                        width: percent(32),
                        align_items: AlignItems::Center,
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|p| {
                        art(p, icons, crate::icons::good_art(recipe.output), 28., 28.);
                        bold(p, format!("{} ×{}", recipe.name, level), 14., INK);
                    });
                    row.spawn(Node {
                        width: percent(26),
                        ..default()
                    })
                    .with_children(|cell| {
                        label(cell, &p.name, 13., MUTED);
                    });
                    row.spawn(Node {
                        width: percent(20),
                        ..default()
                    })
                    .with_children(|cell| {
                        control(
                            cell,
                            &format!(
                                "{} {}",
                                u64::from(recipe.output_amount) * u64::from(batches),
                                recipe.output.name()
                            ),
                            Action::Market(recipe.output),
                            Val::Auto,
                            Style::Ghost,
                            None,
                            None,
                        );
                    });
                    row.spawn(Node {
                        width: percent(22),
                        ..default()
                    })
                    .with_children(|row| {
                        label(row, format!("{status}"), 13., MUTED);
                    });
                });
        }
    }
}
fn country(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    nav: &crate::navigation::Navigation,
    icons: &Icons,
    game: &Game,
    query: &str,
    feedback: Option<&crate::market_ui::OrderFeedback>,
) {
    let tab = nav.tab;
    let c = &w.countries[game.inspected_country().0 as usize];
    if tab == 4 {
        storage_note(parent, w, c.id);
        // The grid and the selected item's buy panel side by side: no trip to Markets.
        parent
            .spawn(Node {
                width: percent(100),
                column_gap: px(20),
                align_items: AlignItems::FlexStart,
                ..default()
            })
            .with_children(|cols| {
                cols.spawn(Node {
                    flex_grow: 1.,
                    flex_basis: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                })
                .with_children(|grid| {
                    crate::play::inventory(
                        grid,
                        w,
                        c.id,
                        icons,
                        query,
                        nav.inventory_country,
                        Action::PickGood,
                    );
                });
                if let Some(good) = nav.good {
                    cols.spawn((
                        Node {
                            width: px(340),
                            flex_shrink: 0.,
                            padding: UiRect::left(px(20)),
                            border: UiRect::left(px(1)),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(10),
                            ..default()
                        },
                        BorderColor::all(LINE),
                    ))
                    .with_children(|detail| {
                        detail
                            .spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: px(12),
                                ..default()
                            })
                            .with_children(|head| {
                                art(head, icons, crate::icons::good_art(good), 56., 56.);
                                head.spawn(Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(2),
                                    ..default()
                                })
                                .with_children(|t| {
                                    bold(t, good.name(), 22., INK);
                                    bold(t, price_each(w.market.prices[good]), 16., INK2);
                                });
                            });
                        crate::market_ui::buy(detail, w, nav, game, good, feedback);
                    });
                }
            });
        return;
    }
    if tab == 5 {
        crate::play::national_skills(parent, w, icons);
        return;
    }
    if tab == 2 {
        crate::play::technology(parent, w);
        return;
    }
    if tab == 0 {
        section(parent, "Your country at a glance", Some(c.name.clone()));
        let (power, used) = w.provinces.iter().filter(|p| p.owner == c.id).fold(
            (0_u64, 0_u64),
            |(power, used), p| {
                (
                    power + u64::from(p.power_output),
                    used + u64::from(p.energy_used),
                )
            },
        );
        ledger(parent, "Treasury", money(c.treasury), INK);
        let recent = statecraft_sim::reporting::recent(w, c.id);
        ledger(
            parent,
            "Tax minus household transfers · daily average",
            signed_money((recent.tax - recent.transfers) / i64::from(recent.days.max(1))),
            INK,
        );
        ledger(
            parent,
            "Production workers",
            number(i64::from(c.report.workers)),
            INK,
        );
        ledger(
            parent,
            "Electricity used / available",
            format!("{used} / {power} MW"),
            if used >= power { WARM } else { INK },
        );
        ledger(
            parent,
            "Trade borders",
            if c.trade_open {
                "Open"
            } else {
                "Closed — automatic imports and exports stopped"
            }
            .into(),
            if c.trade_open { POS } else { WARM },
        );
        parent
            .spawn(Node {
                column_gap: px(8),
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|r| {
                button(r, "Budget & education", Action::Tab(1), Val::Auto, None);
                button(r, "Industrial development", Action::Tab(2), Val::Auto, None);
                button(r, "Optional upgrades", Action::Tab(5), Val::Auto, None);
            });
        section(parent, &format!("People of {}", c.name), None);
        ledger(parent, "Population", people(w.people(c.id)), INK);
        let available: u32 = w
            .provinces
            .iter()
            .filter(|p| p.owner == c.id)
            .map(|p| w.workers(p.id))
            .sum();
        ledger(
            parent,
            "Workers employed today",
            format!(
                "{} / {} available",
                number(i64::from(c.report.workers)),
                number(i64::from(available))
            ),
            INK,
        );
        ledger(parent, "Wages paid today", money(c.report.wages), INK);
        ledger(parent, "Household savings", money(c.household_cash), INK);
        ledger(
            parent,
            "Food demand not met today",
            statecraft_sim::calibration::item_count((c.report.unmet_food) as u64),
            if c.report.unmet_food > 0 { WARM } else { INK },
        );
        ledger(
            parent,
            "Workforce skills · built by education",
            format!("{}%", c.society.skills / 10_000),
            INK,
        );
        ledger(
            parent,
            "Health",
            format!("{}%", c.society.health / 10_000),
            INK,
        );
        label(
            parent,
            "Employment is today's production workforce. Unmet food is wanted purchases that were not supplied, not a mortality count. Public services are funded in Budget.",
            13.,
            MUTED,
        );
        button(
            parent,
            "View public services budget",
            Action::Tab(1),
            Val::Auto,
            None,
        );
    }
    if tab == 0 {
        section(parent, "Economic output · yearly", None);
        if w.history.is_empty() {
            label(
                parent,
                "GDP appears after the first 30 days of production.",
                13.,
                MUTED,
            );
        } else {
            let real = statecraft_sim::history::yearly_real_gdp(w, c.id);
            if w.history.len() < 12 {
                label(
                    parent,
                    format!(
                        "Early estimate · annualised from {} recorded months. A new factory can move this rate sharply; it is not a completed year's earnings.",
                        w.history.len()
                    ),
                    12.,
                    ACCENT,
                );
            }
            ledger(parent, "Real GDP", format!("{} / year", money(real)), INK);
            ledger(
                parent,
                "Real GDP per capita",
                format!(
                    "{} / person / year",
                    crate::play::per_person(real, w.people(c.id))
                ),
                INK,
            );
            ledger(
                parent,
                "Nominal GDP",
                format!(
                    "{} / year",
                    money(statecraft_sim::history::yearly_gdp(w, c.id))
                ),
                INK2,
            );
        }
        label(
            parent,
            "Goods produced minus inputs used. Real uses fixed prices; nominal uses market prices. Services and construction are not included.",
            12.,
            MUTED,
        );
    }

    if tab == 0 {
        return;
    }
    if tab == 3 {
        production(parent, w, icons, game);
        return;
    }

    parent
        .spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(16),
            padding: UiRect::bottom(px(16)),
            ..default()
        })
        .with_children(|p| {
            // The inspected country's portrait study, bound by flag key; inspecting
            // abroad changes only what is shown, not the nation being led.
            p.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(3),
                ..default()
            })
            .with_children(|frame| {
                art(frame, icons, &crate::icons::portrait(&c.flag), 72., 90.);
                label(frame, "Portrait study", 10., MUTED);
            });
            flag(p, icons, &c.flag, 64.);
            p.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            })
            .with_children(|t| {
                bold(t, &c.name, 28., INK);
                label(
                    t,
                    format!(
                        "{} provinces · {} people",
                        w.provinces.iter().filter(|p| p.owner == c.id).count(),
                        people(w.people(c.id))
                    ),
                    13.,
                    MUTED,
                );
            });
        });
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(24),
            ..default()
        })
        .with_children(|cols| {
            cols.spawn(Node {
                width: percent(52),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                ..default()
            })
            .with_children(|left| {
                section(
                    left,
                    if tab == 1 {
                        "Public budget"
                    } else {
                        "National accounts"
                    },
                    None,
                );
                ledger(left, "Treasury", money(c.treasury), INK);
                ledger(
                    left,
                    "Tax receipts",
                    format!("{} / day", money(c.report.tax)),
                    POS,
                );
                ledger(
                    left,
                    "Public transfers",
                    format!("{} / day", money(c.report.public_transfers)),
                    INK,
                );
                ledger(left, "Enterprise cash", money(c.industry_cash), INK);
                ledger(left, "Household savings", money(c.household_cash), INK);
                section(left, "People", None);
                ledger(left, "Population", people(w.people(c.id)), INK);
                ledger(
                    left,
                    "Workers used",
                    number(i64::from(c.report.workers)),
                    INK,
                );
                ledger(left, "Household wages", money(c.report.wages), INK);
                ledger(
                    left,
                    "Unmet food demand",
                    c.report.unmet_food.to_string(),
                    if c.report.unmet_food > 0 { WARM } else { INK },
                );
            });
            cols.spawn(Node {
                flex_grow: 1.,
                flex_basis: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                ..default()
            })
            .with_children(|right| {
                if tab == 1 {
                    public_services(right, w, c);
                    crate::play::policy(right, w, c);
                    return;
                }
                section(right, "Trade and goods", None);
                let recent = statecraft_sim::reporting::recent(w, c.id);
                label(
                    right,
                    format!("Daily averages over {} recorded days", recent.days),
                    12.,
                    MUTED,
                );
                ledger(
                    right,
                    "Exports",
                    format!("{} / day", money_average(recent.exports, recent.days)),
                    POS,
                );
                ledger(
                    right,
                    "Imports",
                    format!("{} / day", money_average(recent.imports, recent.days)),
                    INK,
                );
                let stocks = w.country_stock(c.id);
                for g in Good::ALL
                    .into_iter()
                    .filter(|g| stocks[g.index()] > 0)
                    .take(8)
                {
                    good_ledger(
                        right,
                        icons,
                        g,
                        statecraft_sim::calibration::item_count(stocks[g.index()]),
                        INK,
                    );
                }
                control(
                    right,
                    "See everything you have",
                    Action::Tab(4),
                    Val::Auto,
                    Style::Primary,
                    None,
                    None,
                );
                control(
                    right,
                    "Open production",
                    Action::Panel(Screen::Economy),
                    Val::Auto,
                    Style::Primary,
                    None,
                    None,
                );
                control(
                    right,
                    "Inspect provinces",
                    Action::Panel(Screen::Provinces),
                    Val::Auto,
                    Style::Button,
                    None,
                    None,
                );
            });
        });
}
/// Public services and the productivity they build. The led nation can move each
/// service's share of the daily disbursement in 5% steps; others are read-only.
fn public_services(parent: &mut ChildSpawnerCommands, w: &World, c: &statecraft_sim::Country) {
    let s = &c.society;
    section(
        parent,
        "Public services",
        Some("share of daily disbursement".into()),
    );
    if !s.active {
        label(
            parent,
            "Public services are not modelled in this world.",
            13.,
            MUTED,
        );
        return;
    }
    let mine = c.id == w.player();
    let pct = |ppm: u32| format!("{}%", ppm / 10_000);
    for (index, (name, share, stock, built)) in [
        ("Education", s.education, s.skills, "Workforce skills"),
        ("Healthcare", s.healthcare, s.health, "Health"),
        ("Governance", s.governance, s.institutions, "Institutions"),
    ]
    .into_iter()
    .enumerate()
    {
        parent
            .spawn((
                Node {
                    width: percent(100),
                    min_height: px(40),
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    border: UiRect::bottom(px(1)),
                    ..default()
                },
                BorderColor::all(LINE),
            ))
            .with_children(|row| {
                row.spawn(Node {
                    flex_grow: 1.,
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|t| {
                    label(t, name, 13., INK2);
                    label(t, format!("{built} {}", pct(stock)), 11., MUTED);
                });
                if mine {
                    button(row, "−", Action::Services(index as u8, -50), px(28), None);
                }
                bold(row, format!("{}%", share / 10), 14., INK);
                if mine {
                    button(row, "+", Action::Services(index as u8, 50), px(28), None);
                }
            });
    }
    ledger(
        parent,
        "Services paid",
        format!("{} / day", money(c.report.public_services)),
        INK,
    );
    ledger(
        parent,
        "Diverted by corruption",
        format!("{} / day", money(c.report.diverted)),
        if c.report.diverted > 0 { WARM } else { INK },
    );
    section(parent, "Productivity", None);
    ledger(
        parent,
        "Labour productivity",
        format!("{}%", s.labour_permille() / 10),
        INK,
    );
    ledger(
        parent,
        "Plant capacity",
        format!("{}%", s.capacity_permille() / 10),
        INK,
    );
    ledger(parent, "Corruption", pct(s.corruption_ppm()), INK);
    label(
        parent,
        "Skills and health cut the workers each batch needs; institutions set the batches each level runs. Stocks build over years and decay without funding.",
        12.,
        MUTED,
    );
}
#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum ProvinceValue {
    Works,
    Workers,
    Energy,
    Iron,
    Industry(Industry),
    Workshop,
}
impl ProvinceValue {
    fn value(self, w: &World, selected: statecraft_sim::ProvinceId) -> String {
        let p = &w.provinces[selected.0 as usize];
        match self {
            Self::Works => (p.industries.iter().map(|v| u32::from(*v)).sum::<u32>()
                + u32::from(p.machine_tool_workshops))
            .to_string(),
            Self::Workers => p.workers_used.to_string(),
            Self::Energy => format!(
                "{} / {}",
                power(p.energy_used),
                power(if w.day == 0 { p.energy } else { p.power_output })
            ),
            Self::Iron => {
                statecraft_sim::calibration::item_count((i64::from(p.iron_deposit)) as u64)
            }
            Self::Industry(i) => format!(
                "{} · {}",
                p.industries[i.index()],
                production_status(w, p, Build::Industry(i))
            ),
            Self::Workshop => format!(
                "{} · {}",
                p.machine_tool_workshops,
                production_status(w, p, Build::MachineToolWorkshop)
            ),
        }
    }
}
fn province_ledger(
    parent: &mut ChildSpawnerCommands,
    key: &str,
    field: ProvinceValue,
    w: &World,
    game: &Game,
) {
    parent
        .spawn((
            Node {
                width: percent(100),
                min_height: px(34),
                padding: UiRect::vertical(px(7)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::bottom(px(1)),
                ..default()
            },
            BorderColor::all(LINE),
        ))
        .with_children(|row| {
            label(row, key, 13., INK2);
            let id = bold(row, field.value(w, game.selected), 14., INK);
            row.commands().entity(id).insert(field);
        });
}
fn provinces(parent: &mut ChildSpawnerCommands, w: &World, game: &Game) {
    let p = &w.provinces[game.selected.0 as usize];
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(24),
            ..default()
        })
        .with_children(|cols| {
            cols.spawn((
                Node {
                    width: px(220),
                    flex_shrink: 0.,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                    padding: UiRect::right(px(12)),
                    border: UiRect::right(px(1)),
                    ..default()
                },
                BorderColor::all(LINE),
            ))
            .with_children(|list| {
                section(list, "Provinces", None);
                for p in w
                    .provinces
                    .iter()
                    .filter(|p| p.owner == game.inspected_country())
                {
                    control(
                        list,
                        &p.name,
                        Action::Select(p.id),
                        percent(100),
                        Style::Button,
                        None,
                        None,
                    );
                }
            });
            cols.spawn(Node {
                flex_grow: 1.,
                flex_basis: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                ..default()
            })
            .with_children(|right| {
                bold(right, &p.name, 22., INK);
                label(
                    right,
                    format!(
                        "{} · {}",
                        w.countries[p.owner.0 as usize].name,
                        if p.fertile {
                            "Fertile land"
                        } else {
                            "Industrial land"
                        }
                    ),
                    13.,
                    MUTED,
                );
                for (title, field) in [
                    ("Installed works", ProvinceValue::Works),
                    ("Workers used", ProvinceValue::Workers),
                    ("Energy", ProvinceValue::Energy),
                    ("Iron reserves", ProvinceValue::Iron),
                ] {
                    province_ledger(right, title, field, w, game);
                }
                let sites: Vec<_> = w
                    .deposits
                    .iter()
                    .filter(|deposit| deposit.province == p.id)
                    .collect();
                if !sites.is_empty() {
                    section(right, "Geological sites (estimated)", None);
                    for site in sites.iter().take(8) {
                        ledger(
                            right,
                            &site.name,
                            format!(
                                "{} · {}",
                                crate::earth::mined_label(site.resource_type),
                                statecraft_sim::calibration::item_count(site.quantity)
                            ),
                            INK,
                        );
                    }
                    if sites.len() > 8 {
                        label(
                            right,
                            format!("{} more sites in this province", sites.len() - 8),
                            12.,
                            MUTED,
                        );
                    }
                }
                section(right, "Production", None);
                for i in Industry::ALL {
                    if p.industries[i.index()] > 0 {
                        province_ledger(
                            right,
                            i.recipe().name,
                            ProvinceValue::Industry(i),
                            w,
                            game,
                        );
                    }
                }
                if p.machine_tool_workshops > 0 {
                    province_ledger(
                        right,
                        Build::MachineToolWorkshop.name(),
                        ProvinceValue::Workshop,
                        w,
                        game,
                    );
                }
                if let Some(c) = &p.construction {
                    card(
                        right,
                        c.build.name(),
                        format!("Construction · {} days remaining", c.days_left),
                        None,
                    );
                }
                right
                    .spawn(Node {
                        column_gap: px(8),
                        flex_wrap: FlexWrap::Wrap,
                        row_gap: px(8),
                        ..default()
                    })
                    .with_children(|actions| {
                        control(
                            actions,
                            "Show on world map",
                            Action::Scene(false),
                            Val::Auto,
                            Style::Button,
                            None,
                            None,
                        );
                        control(
                            actions,
                            "Go to the ground",
                            Action::Scene(true),
                            Val::Auto,
                            Style::Primary,
                            None,
                            None,
                        );
                    });
            });
        });
}
#[allow(clippy::too_many_arguments)]
fn markets(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    nav: &Navigation,
    icons: &Icons,
    game: &Game,
    images: Option<&mut Assets<Image>>,
    chart: &mut Option<Handle<Image>>,
    query: &str,
    feedback: Option<&crate::market_ui::OrderFeedback>,
) {
    if w.local_freight.is_some() && !w.provincial_campaign() {
        label(
            parent,
            "International order matching is disabled in this experiment. Household purchases use the saved quotes. Open Logistics to inspect available provincial stock and cargo reservations.",
            14.,
            MUTED,
        );
        return;
    }
    let c = &w.countries[game.inspected_country().0 as usize];
    let selected = nav.good.unwrap_or(Good::Wheat);
    let opportunities = nav
        .show_margins
        .then(|| crate::market_ui::Opportunities::for_player(w, game.selected))
        .flatten();
    let Some(good) = Some(selected)
        .filter(|g| crate::item_search::matches(*g, query))
        .or_else(|| {
            Good::ALL
                .into_iter()
                .find(|g| crate::item_search::matches(*g, query))
        })
    else {
        label(
            parent,
            "No matching items. Try another name or clear search.",
            14.,
            MUTED,
        );
        return;
    };
    let i = good.index();
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(24),
            ..default()
        })
        .with_children(|cols| {
            cols.spawn(Node {
                width: percent(58),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            })
            .with_children(|table| {
                section(
                    table,
                    "World prices · US$ per item",
                    Some(format!("{} goods", Good::ALL.len())),
                );
                label(table, "Prices are per item; money converts at $50,000 per Crown. Wages and household money are not yet calibrated to the same scale.", 12., MUTED);
                label(table, "Week figures show price changes. The optional margin calculator uses your nation's costs at current quotes.", 12., MUTED);
                control(table, if nav.show_margins { "Hide margin estimates" } else { "Show my margin estimates" }, Action::MarketMargins(!nav.show_margins), Val::Auto, Style::Ghost, None, None);
                if let Some(opportunities) = &opportunities {
                    label(table, format!("Your margin · {} / {} · after inputs, local wages and sales tax. Select an item for its cost breakdown.", w.countries[w.player().0 as usize].name, w.provinces[opportunities.province.0 as usize].name), 12., ACCENT);
                }
                for category in statecraft_sim::Category::ALL {
                    let goods: Vec<_> = Good::ALL.into_iter().filter(|g| g.category() == category && crate::item_search::matches(*g, query)).collect();
                    if goods.is_empty() { continue; }
                    bold(table, category.name(), 12., MUTED);
                    for g in goods {
                        let price = w.market.prices[g.index()];
                        table
                            .spawn((
                                Node {
                                    width: percent(100),
                                    min_height: px(if opportunities.is_some() { 54. } else { 40. }),
                                    align_items: AlignItems::Center,
                                    column_gap: px(8),
                                    border: UiRect::bottom(px(1)),
                                    ..default()
                                },
                                BorderColor::all(LINE),
                            ))
                            .with_children(|row| {
                                // The tier stripe: white, yellow, aqua, light purple.
                                row.spawn((
                                    Node {
                                        width: px(4),
                                        height: px(26),
                                        flex_shrink: 0.,
                                        ..default()
                                    },
                                    BackgroundColor(tier_color(g.tier())),
                                ));
                                art(row, icons, crate::icons::good_art(g), 26., 26.);
                                row.spawn(Node {
                                    flex_grow: 1.,
                                    flex_basis: px(0),
                                    flex_direction: FlexDirection::Column,
                                    overflow: Overflow::clip(),
                                    ..default()
                                })
                                .with_children(|n| {
                                    control(
                                        n,
                                        g.name(),
                                        Action::Market(g),
                                        Val::Auto,
                                        Style::Ghost,
                                        None,
                                        None,
                                    );
                                    if let Some(opportunities) = &opportunities {
                                        let estimate = opportunities.estimate(g);
                                        label(n, format!("{} est. margin", estimate.margin()), 11., estimate.color());
                                    }
                                });
                                row.spawn(Node { width: px(112), flex_shrink: 0., flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: px(3), ..default() }).with_children(|quote| {
                                    bold(quote, price_each(price), 13., INK);
                                    label(
                                    quote,
                                    w.market.weekly_change(g).map_or("—".to_string(), |d| format!("{d:+}% this week")),
                                    11.,
                                    match w.market.weekly_change(g) {
                                        Some(d) if d > 0 => POS,
                                        Some(d) if d < 0 => WARM,
                                        _ => MUTED,
                                    },
                                );
                                });
                            });
                    }
                }
            });
            cols.spawn((
                Node {
                    flex_grow: 1.,
                    flex_basis: px(0),
                    padding: UiRect::left(px(20)),
                    border: UiRect::left(px(1)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                },
                BorderColor::all(LINE),
            ))
            .with_children(|detail| {
                detail
                    .spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: px(14),
                        ..default()
                    })
                    .with_children(|head| {
                        art(head, icons, crate::icons::good_art(good), 72., 72.);
                        head.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(4),
                            ..default()
                        })
                        .with_children(|t| {
                            bold(t, good.name(), 24., INK);
                            bold(
                                t,
                                format!(
                                    "{}{}",
                                    good.tier().name(),
                                    if good.strategic() {
                                        " · strategic"
                                    } else {
                                        ""
                                    }
                                ),
                                13.,
                                tier_color(good.tier()),
                            );
                            label(
                                t,
                                format!("Reference: {}", price_each(good.base_price())),
                                12.,
                                MUTED,
                            );
                        });
                    });
                bold(
                    detail,
                    price_each(w.market.prices[i]),
                    28.,
                    INK,
                );
                if let Some(opportunities) = &opportunities {
                    opportunities.detail(detail, good);
                }
                if let Some(images) = images {
                    let handle = chart.get_or_insert_with(|| images.add(crate::play::blank_market_chart())).clone();
                    crate::play::market_price_chart(detail, w, good, icons, images, &handle);
                }
                crate::market_ui::buy(detail, w, nav, game, good, feedback);
                let r = statecraft_sim::Industry(good).recipe_on(w.map);
                let inputs: Vec<String> = r
                    .inputs
                    .iter()
                    .map(|(g, q)| format!("{} {}", statecraft_sim::calibration::item_count(u64::from(*q)), g.name().to_lowercase()))
                    .collect();
                label(
                    detail,
                    format!(
                        "Made in a {} from {} · {} workers, {} MW a batch, {} a batch",
                        r.name.to_lowercase(),
                        if inputs.is_empty() {
                            "land, deposits and labour".into()
                        } else {
                            inputs.join(", ")
                        },
                        r.workers,
                        r.energy,
                        statecraft_sim::calibration::item_count(u64::from(r.output_amount))
                    ),
                    12.,
                    INK2,
                );
                if let Some(month) = w.history.last() {
                    let mut makers: Vec<(u64, &str)> = month
                        .produced
                        .iter()
                        .zip(&w.countries)
                        .map(|(made, c)| (made[i], c.name.as_str()))
                        .filter(|(n, _)| *n > 0)
                        .collect();
                    makers.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
                    let total: u64 = makers.iter().map(|m| m.0).sum();
                    section(
                        detail,
                        "Producers last month",
                        Some(format!("{} countries", makers.len())),
                    );
                    if makers.is_empty() {
                        label(detail, "No country made any.", 12., MUTED);
                    }
                    for (made, name) in makers.into_iter().take(5) {
                        ledger(
                            detail,
                            name,
                            format!("{} · {}%", statecraft_sim::calibration::item_count(made), made * 100 / total.max(1)),
                            INK,
                        );
                    }
                }
                section(detail, "Market orders · today", None);
                label(detail, "Requests are warehouse targets. Cash, routes and capacity determine which orders can trade.", 12., MUTED);
                ledger(detail, "Offered today", statecraft_sim::calibration::item_count((w.market.supply[i]) as u64), INK);
                ledger(detail, "Requested today", statecraft_sim::calibration::item_count((w.market.demand[i]) as u64), INK);
                ledger(
                    detail,
                    "Traded today",
                    statecraft_sim::calibration::item_count((w.market.traded[i]) as u64),
                    POS,
                );
                section(
                    detail,
                    if w.local_freight.is_some() {
                        "Provincial stocks · on hand total"
                    } else {
                        "National stock"
                    },
                    None,
                );
                ledger(
                    detail,
                    "Available",
                    statecraft_sim::calibration::item_count(w.country_stock(c.id)[i]),
                    INK,
                );
                ledger(
                    detail,
                    "Produced today",
                    statecraft_sim::calibration::item_count((c.report.produced[i]) as u64),
                    INK,
                );
                ledger(
                    detail,
                    "Household consumption",
                    statecraft_sim::calibration::item_count((c.report.household_consumed[i]) as u64),
                    INK,
                );
                control(
                    detail,
                    "See production",
                    Action::Tab(1),
                    Val::Auto,
                    Style::Button,
                    None,
                    None,
                );
            });
        });
    crate::play::intelligence(parent, w, good);
}
fn trade(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    game: &Game,
    nav: &Navigation,
) {
    if w.local_freight.is_some() && !w.provincial_campaign() {
        label(
            parent,
            "International trade is disabled in this experiment. Open Logistics for domestic physical cargo.",
            14.,
            MUTED,
        );
        return;
    }
    let c = &w.countries[game.inspected_country().0 as usize];
    section(parent, "Trade policy", None);
    parent
        .spawn((Node {
            width: percent(100),
            padding: UiRect::all(px(12)),
            column_gap: px(16),
            align_items: AlignItems::Center,
            border: UiRect::left(px(3)),
            ..default()
        }, BackgroundColor(CARD), BorderColor::all(if c.trade_open { POS } else { WARM })))
        .with_children(|row| {
            row.spawn(Node {
                flex_grow: 1., flex_basis: px(0),
                flex_direction: FlexDirection::Column, row_gap: px(5),
                ..default()
            }).with_children(|text| {
                bold(text, if c.trade_open { "Borders open" } else { "Borders closed" },
                    17., if c.trade_open { POS } else { WARM });
                label(text, if c.trade_open {
                    "Firms can import fuel and inputs, and export goods."
                } else {
                    "Automatic imports and exports are stopped. Factories cannot buy fuel or inputs from abroad."
                }, 12., INK2);
                label(text, "State purchases and cargo already on the way still arrive.", 11., MUTED);
            });
            if c.id == w.player() {
                control(row, if c.trade_open { "Close borders" } else { "Open borders" },
                    Action::Trade, Val::Auto, Style::Button, None, None);
            }
        });
    let held = nav
        .trade_snapshot
        .as_ref()
        .filter(|(country, _)| *country == c.id);
    let recent = held.map_or_else(
        || statecraft_sim::reporting::recent(w, c.id),
        |(_, snapshot)| snapshot.clone(),
    );
    let incoming = w.shipments.iter().filter(|s| s.to == c.id).count();
    let outgoing = w.shipments.iter().filter(|s| s.from == c.id).count();
    label(
        parent,
        format!(
            "{} · days {}–{} · {} recorded days. Daily averages include quiet days; totals retain sales after the day changes.",
            if held.is_some() {
                "Figures held for reading"
            } else {
                "Recent trade"
            },
            recent.first,
            recent.last,
            recent.days
        ),
        13.,
        INK2,
    );
    control(
        parent,
        if held.is_some() {
            "Resume live figures"
        } else {
            "Hold figures to read"
        },
        Action::HoldTrade(held.is_none()),
        Val::Auto,
        Style::Ghost,
        None,
        None,
    );
    parent
        .spawn((
            Node {
                min_height: px(90),
                width: percent(100),
                ..default()
            },
            BackgroundColor(CARD),
        ))
        .with_children(|row| {
            metric(
                row,
                "Exports / day",
                money_average(recent.exports, recent.days),
                &format!("{} total", money(recent.exports)),
                POS,
            );
            metric(
                row,
                "Imports / day",
                money_average(recent.imports, recent.days),
                &format!("{} total", money(recent.imports)),
                INK,
            );
            metric(row, "Incoming", incoming.to_string(), "shipments", INK);
            metric(row, "Outgoing", outgoing.to_string(), "shipments", INK);
        });
    // Retain actual dispatched quantities. Multiplying old tonnes by today's
    // quote would mislabel a valuation as the money their buyers really paid.
    let top = |amounts: &statecraft_sim::PerGood<u64>| {
        let mut v: Vec<(Good, u64)> = Good::ALL
            .into_iter()
            .filter(|g| amounts[*g] > 0)
            .map(|g| (g, amounts[g]))
            .collect();
        v.sort_by_key(|(g, amount)| (std::cmp::Reverse(*amount), g.index()));
        v.truncate(10);
        v
    };
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(20),
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .with_children(|cols| {
            for (title, list, color) in [
                ("Recent exports", top(&recent.exported), POS),
                ("Recent imports", top(&recent.imported), INK),
            ] {
                cols.spawn(Node {
                    flex_grow: 1.,
                    flex_basis: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                    ..default()
                })
                .with_children(|col| {
                    section(col, title, Some(format!("{}-day quantities", recent.days)));
                    if list.is_empty() {
                        label(col, "No cargo in this recorded period.", 13., MUTED);
                    }
                    for (good, amount) in list {
                        col.spawn((
                            Button,
                            Hovered::default(),
                            ClickAction(Action::Market(good)),
                            Available(true),
                            Style::Button,
                            Node {
                                width: percent(100),
                                column_gap: px(8),
                                padding: UiRect::axes(px(6), px(4)),
                                align_items: AlignItems::Center,
                                ..default()
                            },
                        ))
                        .with_children(|row| {
                            art(row, icons, crate::icons::good_art(good), 24., 24.);
                            row.spawn(Node {
                                flex_grow: 1.,
                                ..default()
                            })
                            .with_children(|n| {
                                bold(n, good.name(), 13., INK);
                            });
                            bold(
                                row,
                                statecraft_sim::calibration::item_count(amount),
                                13.,
                                color,
                            );
                        });
                    }
                });
            }
        });
    section(
        parent,
        "Latest day · live detail",
        Some(format!("Day {}", w.day)),
    );
    ledger(parent, "Exports today", money(c.report.exports), POS);
    ledger(parent, "Imports today", money(c.report.imports), INK);
    label(
        parent,
        "Live figures reset each day. The recent view above keeps the last 30 recorded days and survives saving and loading.",
        12.,
        MUTED,
    );
    section(parent, "Connected markets", None);
    for route in w.routes.iter().filter(|r| r.a == c.id || r.b == c.id) {
        let id = if route.a == c.id { route.b } else { route.a };
        let nation = &w.countries[id.0 as usize];
        ledger(
            parent,
            &nation.name,
            format!(
                "{} a day · {} days transit",
                statecraft_sim::calibration::item_count(u64::from(w.lane_capacity(route))),
                route.travel_days
            ),
            INK,
        );
    }
    section(parent, "Cargo in transit", None);
    let mut any = false;
    for s in w
        .shipments
        .iter()
        .filter(|s| s.to == c.id || s.from == c.id)
        .take(10)
    {
        any = true;
        good_ledger(
            parent,
            icons,
            s.good,
            format!(
                "{} · {} → {} · arrives day {}",
                statecraft_sim::calibration::item_count(u64::from(s.amount)),
                s.from_province.map_or_else(
                    || w.countries[s.from.0 as usize].name.as_str(),
                    |p| w.provinces[p.0 as usize].name.as_str()
                ),
                s.to_province.map_or_else(
                    || w.countries[s.to.0 as usize].name.as_str(),
                    |p| w.provinces[p.0 as usize].name.as_str()
                ),
                s.arrives
            ),
            INK,
        );
    }
    if !any {
        label(
            parent,
            "No contracted cargo is currently in transit.",
            13.,
            MUTED,
        );
    }
}
/// Statistics the leaderboard cannot show yet, and what each one is waiting for.
pub(crate) const UNTRACKED: [(&str, &str); 4] = [
    (
        "GDP",
        "The GDP tab measures goods production only (value added after intermediate goods, real and nominal). Full national accounts also need construction, depreciation and the services the economy does not model yet.",
    ),
    (
        "GDP per capita",
        "The GDP tab shows annual goods GDP divided by the number of people, in US dollars per person. Services and construction are not included.",
    ),
    (
        "Damage dealt, total",
        "Battles record each war's losses, but no running total of damage per nation.",
    ),
    (
        "Damage dealt, this week",
        "Needs a weekly record of the damage each nation dealt.",
    ),
];
fn share(bp: u32) -> String {
    format!("{}.{}%", bp / 100, bp % 100 / 10)
}
fn rankings(parent: &mut ChildSpawnerCommands, w: &World, tab: u8, icons: &Icons, game: &Game) {
    use statecraft_sim::rankings::{Measure, places, ranked};
    let measure = match tab {
        0 => Measure::Treasury,
        1 => Measure::Resources,
        2 => Measure::Exports,
        3 => Measure::Population,
        7 => Measure::Power,
        8 => Measure::Military,
        9 => Measure::Industry,
        _ => {
            section(parent, "Not yet tracked", None);
            label(
                parent,
                "These need parts of the simulation that are not built yet. They show no number rather than an estimate.",
                14.,
                INK2,
            );
            for (name, need) in UNTRACKED {
                parent
                    .spawn((
                        Node {
                            width: percent(100),
                            padding: UiRect::axes(px(0), px(12)),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(4),
                            border: UiRect::bottom(px(1)),
                            ..default()
                        },
                        BorderColor::all(LINE),
                    ))
                    .with_children(|row| {
                        bold(row, name, 15., INK);
                        label(row, need, 13., MUTED);
                    });
            }
            return;
        }
    };
    let list = ranked(w, measure);
    let place = places(&list, measure);
    let has_resources = !w.deposits.is_empty();
    section(
        parent,
        "World leaderboard",
        Some(format!("{} nations · day {}", list.len(), w.day)),
    );
    label(
        parent,
        match measure {
            Measure::Treasury => "Government cash on hand, in US dollars.",
            Measure::Resources => {
                "Average share of each resource's world deposits inside the nation's provinces."
            }
            Measure::Exports => "Export sales over the last completed day, in US dollars.",
            Measure::Population => {
                "Residents of owned settlements. Every settlement now starts with 500, so this mostly counts settlements."
            }
            Measure::Power => "Installed generating capacity in owned provinces.",
            Measure::Military => {
                "Army strength as battles count it, in divisions: rifles plus crewed heavy equipment, scaled by readiness and workforce."
            }
            Measure::Industry => {
                "Installed factory levels in owned provinces, machine-tool workshops included."
            }
        },
        13.,
        MUTED,
    );
    let columns: [(&str, Measure); 4] = if matches!(
        measure,
        Measure::Power | Measure::Military | Measure::Industry
    ) {
        [
            ("Power", Measure::Power),
            ("Military", Measure::Military),
            ("Factory levels", Measure::Industry),
            ("Treasury", Measure::Treasury),
        ]
    } else {
        [
            ("Treasury", Measure::Treasury),
            ("Resources", Measure::Resources),
            ("Exports / day", Measure::Exports),
            ("Population", Measure::Population),
        ]
    };
    let cell = |row: &mut ChildSpawnerCommands, text: String, active: bool| {
        row.spawn(Node {
            width: px(92),
            flex_shrink: 0.,
            justify_content: JustifyContent::FlexEnd,
            ..default()
        })
        .with_children(|c| {
            if active {
                bold(c, text, 14., INK);
            } else {
                label(c, text, 13., INK2);
            }
        });
    };
    parent
        .spawn((
            Node {
                width: percent(100),
                height: px(30),
                margin: UiRect::top(px(8)),
                align_items: AlignItems::Center,
                column_gap: px(8),
                border: UiRect::bottom(px(1)),
                ..default()
            },
            BorderColor::all(LINE),
        ))
        .with_children(|row| {
            row.spawn(Node {
                flex_grow: 1.,
                ..default()
            })
            .with_children(|c| {
                label(c, "Nation", 12., MUTED);
            });
            for (name, m) in columns {
                row.spawn(Node {
                    width: px(92),
                    flex_shrink: 0.,
                    justify_content: JustifyContent::FlexEnd,
                    ..default()
                })
                .with_children(|c| {
                    label(c, name, 12., if m == measure { ACCENT } else { MUTED });
                });
            }
        });
    for (s, &place) in list.iter().zip(&place) {
        let c = &w.countries[s.country.0 as usize];
        let player = s.country == game.sim.world.player();
        parent
            .spawn((
                Node {
                    width: percent(100),
                    height: px(50),
                    padding: UiRect::horizontal(px(6)),
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    border: UiRect::bottom(px(1)),
                    ..default()
                },
                BackgroundColor(if player { CARD } else { Color::NONE }),
                BorderColor::all(LINE),
            ))
            .with_children(|row| {
                row.spawn(Node {
                    width: px(24),
                    flex_shrink: 0.,
                    ..default()
                })
                .with_children(|n| {
                    bold(
                        n,
                        place.to_string(),
                        14.,
                        if place <= 3 { ACCENT } else { MUTED },
                    );
                });
                flag(row, icons, &c.flag, 26.);
                row.spawn(Node {
                    flex_grow: 1.,
                    flex_basis: px(0),
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::clip(),
                    ..default()
                })
                .with_children(|name| {
                    bold(
                        name,
                        if player {
                            format!("{} (you)", c.name)
                        } else {
                            c.name.clone()
                        },
                        14.,
                        INK,
                    );
                    let mut detail = format!(
                        "{} province{}",
                        s.provinces,
                        if s.provinces == 1 { "" } else { "s" }
                    );
                    if s.resources_led > 0 {
                        detail.push_str(&format!(
                            " · leads {} resource{}",
                            s.resources_led,
                            if s.resources_led == 1 { "" } else { "s" }
                        ));
                    }
                    label(name, detail, 12., MUTED);
                });
                for (_, m) in columns {
                    let text = match m {
                        Measure::Treasury => money(s.treasury),
                        Measure::Resources if has_resources => share(s.resource_share_bp),
                        Measure::Resources => "—".into(),
                        Measure::Exports => money(s.exports),
                        Measure::Population => people(s.population),
                        Measure::Power => power(s.power_mw),
                        Measure::Military => {
                            format!("{}.{}", s.military / 1_000, s.military % 1_000 / 100)
                        }
                        Measure::Industry => s.factory_levels.to_string(),
                    };
                    cell(row, text, measure == m);
                }
            });
    }
    label(
        parent,
        "Goods GDP is on the GDP tab. Damage dealt per nation is not recorded yet.",
        12.,
        MUTED,
    );
}
fn tabs(screen: Screen) -> &'static [&'static str] {
    match screen {
        Screen::Economy | Screen::Trade | Screen::Companies => &[
            "Today",
            "Production",
            "Markets",
            "Trade",
            "Companies",
            "Logistics",
        ],
        Screen::Country => &[
            "Overview",
            "Budget & education",
            "Development",
            "Production",
            "Stockpiles",
            "Upgrades",
        ],
        Screen::Provinces => &["Provinces"],
        Screen::Diplomacy => &["Relations", "News"],
        Screen::Military | Screen::Factories => &[],
        Screen::Technology => &["Capabilities"],
        Screen::Skills => &["Country upgrades"],
        Screen::Rankings => &[
            "Treasury",
            "Resources",
            "Exports",
            "Population",
            "GDP",
            "Graphs",
            "Education",
            "Power",
            "Military",
            "Industry",
        ],
    }
}
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn workspace(
    mut commands: Commands,
    game: Res<Game>,
    nav: Res<Navigation>,
    icons: Res<Icons>,
    fonts: Res<MapFonts>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut chart: Local<Option<Handle<Image>>>,
    mut market_chart: Local<Option<Handle<Image>>>,
    (search, construction): (
        Option<Res<crate::item_search::Search>>,
        Option<Res<crate::construction::Construction>>,
    ),
    order_feedback: Option<Res<crate::market_ui::OrderFeedback>>,
    mut briefing: Local<crate::play::Briefing>,
    mut retained: Local<crate::retained_ui::RetainedUi>,
    clock: Option<Res<GameClock>>,
    mut published: Local<Option<std::time::Instant>>,
    roots: Query<(
        Entity,
        Has<Workspace>,
        Has<PanelTabs>,
        Has<WorldSummary>,
        Has<Activity>,
        Has<Catalogue>,
    )>,
    mut last: Local<
        Option<(
            u64,
            Option<crate::navigation::Page>,
            Option<u8>,
            (u16, bool),
            (bool, bool, bool, bool, Option<usize>, Option<Good>),
            (
                u8,
                Option<Vec<u16>>,
                u8,
                u8,
                u8,
                u32,
                String,
                u64,
                (Option<(u16, u16)>, Option<u16>),
                u64,
            ),
        )>,
    >,
) {
    let query = search.as_ref().map_or("", |s| s.query.as_str());
    let key = (
        game.revision,
        nav.page(),
        nav.catalogue,
        (game.selected.0, game.province_picked),
        (
            nav.activity,
            nav.peek,
            game.detail,
            nav.summary_hidden,
            game.selected_deposit,
            nav.good,
        ),
        (
            nav.chart_metric,
            nav.chart_series.clone(),
            nav.gdp_sort,
            nav.build_category,
            nav.build_page,
            nav.order_amount(),
            query.to_string(),
            order_feedback.as_ref().map_or(0, |f| f.revision),
            (nav.expanded_war, nav.battle),
            construction.as_ref().map_or(0, |c| c.revision),
        ),
    );
    if last.as_ref() == Some(&key) {
        return;
    }
    let navigation_changed = last.as_ref().is_none_or(|previous| {
        previous.1 != key.1
            || previous.2 != key.2
            || previous.3 != key.3
            || previous.4 != key.4
            || previous.5 != key.5
    });
    // Economic publication is bounded while running. Navigation and paused
    // single-day commands remain immediate, including opening a hidden view.
    if !navigation_changed
        && clock.as_ref().is_some_and(|clock| !clock.paused)
        && published.is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(250))
    {
        return;
    }
    let reset_scroll = last.as_ref().is_none_or(|previous| {
        previous.1 != key.1
            || previous.2 != key.2
            || previous.3 != key.3
            || previous.4.5 != key.4.5
            || previous.5.3 != key.5.3
            || previous.5.4 != key.5.4
            || previous.5.6 != key.5.6
    });
    *published = Some(std::time::Instant::now());
    *last = Some(key);
    let w = &game.sim.world;
    for (entity, body, tabbar, summary, activity, catalogue) in &roots {
        if reset_scroll && (body || catalogue) {
            commands.entity(entity).insert(ScrollPosition::default());
        }
        if body && nav.screen.is_some() && !nav.peek {
            retained.publish(&mut commands, entity, |parent| {
                if let Some(screen) = nav.screen {
                    if (screen == Screen::Country && nav.tab == 4)
                        || (matches!(screen, Screen::Economy | Screen::Trade | Screen::Companies)
                            && nav.tab == 2)
                    {
                        crate::item_search::bar(parent, query);
                    }
                    match screen {
                        Screen::Economy | Screen::Trade | Screen::Companies => match nav.tab {
                            0 => today(parent, w, &icons, &game, &mut briefing),
                            1 => production(parent, w, &icons, &game),
                            2 => markets(
                                parent,
                                w,
                                &nav,
                                &icons,
                                &game,
                                images.as_deref_mut(),
                                &mut market_chart,
                                query,
                                order_feedback.as_deref(),
                            ),
                            3 => trade(parent, w, &icons, &game, &nav),
                            4 => crate::play::companies(parent, w, &game),
                            _ => {
                                crate::market_ui::receipt(
                                    parent,
                                    w,
                                    order_feedback.as_deref(),
                                    None,
                                );
                                logistics(parent, w, &game)
                            }
                        },
                        Screen::Country => country(
                            parent,
                            w,
                            &nav,
                            &icons,
                            &game,
                            query,
                            order_feedback.as_deref(),
                        ),
                        Screen::Provinces => provinces(parent, w, &game),
                        Screen::Skills => crate::play::national_skills(parent, w, &icons),
                        Screen::Technology => crate::play::technology(parent, w),
                        Screen::Diplomacy if nav.tab == 1 => crate::play::news(parent, w),
                        Screen::Diplomacy => crate::play::diplomacy(parent, w, &icons, &game.sim),
                        Screen::Factories => {
                            if let Some(c) = construction.as_deref() {
                                crate::factories_ui::page(parent, w, &icons, &c.layout)
                            }
                        }
                        Screen::Military => crate::play::military(
                            parent,
                            w,
                            &game.sim,
                            &icons,
                            nav.expanded_war,
                            nav.battle,
                        ),
                        Screen::Rankings if nav.tab == 4 => {
                            crate::play::output_rankings(parent, w, &nav, &icons)
                        }
                        Screen::Rankings if nav.tab == 5 => {
                            if let Some(images) = images.as_deref_mut() {
                                let handle = chart
                                    .get_or_insert_with(|| images.add(crate::play::blank_chart()))
                                    .clone();
                                crate::play::graphs(parent, w, &nav, &icons, images, &handle)
                            }
                        }
                        Screen::Rankings if nav.tab == 6 => {
                            crate::play::education_rankings(parent, w, &icons)
                        }
                        Screen::Rankings => rankings(parent, w, nav.tab, &icons, &game),
                    }
                }
            });
        }
        if tabbar && navigation_changed {
            // A one-page screen has no tabs, so it gets no empty strip either.
            let display = if nav.screen.is_some_and(|screen| tabs(screen).is_empty()) {
                Display::None
            } else {
                Display::Flex
            };
            commands
                .entity(entity)
                .entry::<Node>()
                .and_modify(move |mut node| node.display = display);
            retained.publish(&mut commands, entity, |parent| {
                if let Some(screen) = nav.screen {
                    for (i, title) in tabs(screen).iter().enumerate() {
                        control(
                            parent,
                            title,
                            Action::Tab(i as u8),
                            Val::Auto,
                            Style::Tab,
                            None,
                            None,
                        );
                    }
                }
            });
        }
        if summary && !game.detail && !nav.summary_hidden && (nav.screen.is_none() || nav.peek) {
            retained.publish(&mut commands, entity, |parent| {
                world_summary(parent, w, &game, &icons, &fonts);
            });
        }
        if activity && nav.activity {
            retained.publish(&mut commands, entity, |parent| {
                section(
                    parent,
                    "Activity",
                    Some(attention(w, w.player()).to_string()),
                );
                let mut count = 0;
                for p in w.provinces.iter().filter(|p| p.owner == w.player()) {
                    if let Some(project) = &p.construction {
                        card(
                            parent,
                            &format!("Building {}", project.build.name()),
                            format!("{} · {} days left", p.name, project.days_left),
                            None,
                        );
                        count += 1;
                    }
                }
                for shipment in w.shipments.iter().filter(|s| s.to == w.player()).take(4) {
                    card(
                        parent,
                        &format!(
                            "{} {} on the way",
                            statecraft_sim::calibration::item_count(u64::from(shipment.amount)),
                            shipment.good.name()
                        ),
                        format!("Arrives on day {}", shipment.arrives),
                        None,
                    );
                    count += 1;
                }
                if count == 0 {
                    label(parent, "No construction or cargo is pending.", 13., MUTED);
                }
            });
        }
        if catalogue && game.detail && nav.catalogue.is_some() && (nav.screen.is_none() || nav.peek)
        {
            retained.publish(&mut commands, entity, |parent| {
                    parent
                        .spawn(Node {
                            width: percent(100),
                            align_items: AlignItems::Center,
                            column_gap: px(24),
                            ..default()
                        })
                        .with_children(|header| {
                            for (i, title) in ["Industry", "Logistics", "Energy"].iter().enumerate()
                            {
                                control(
                                    header,
                                    title,
                                    Action::Catalogue(i as u8),
                                    Val::Auto,
                                    Style::Tab,
                                    None,
                                    None,
                                );
                            }
                            label(header, "Scroll for more buildings", 11., MUTED);
                            header.spawn(Node {
                                flex_grow: 1.,
                                ..default()
                            });
                            control(
                                header,
                                "",
                                Action::ClosePanel,
                                px(28),
                                Style::Ghost,
                                Some((&icons, "close")),
                                None,
                            );
                        });
                    // Industry: one goods category at a time, buildable plants first,
                    // six cards a page.
                    const PAGE: usize = 6;
                    let industry_tab = !matches!(nav.catalogue, Some(1) | Some(2));
                    let category = statecraft_sim::Category::ALL[usize::from(nav.build_category)
                        .min(statecraft_sim::Category::ALL.len() - 1)];
                    let mut industries: Vec<(bool, Industry)> = Industry::ALL
                        .into_iter()
                        .filter(|i| i.output().category() == category)
                        // Leave out works this province can never host: mines
                        // without a deposit and farms without farmland. What it
                        // could build later (skills, materials, money) still shows.
                        .filter(|i| {
                            let p = &w.provinces[game.selected.0 as usize];
                            match i.source() {
                                statecraft_sim::goods::Source::Land => p.fertile,
                                statecraft_sim::goods::Source::Deposit(kind) => {
                                    w.reserve(game.selected, kind) > 0
                                }
                                _ => true,
                            }
                        })
                        .map(|i| {
                            (
                                w.build_quote(w.player(), game.selected, Build::Industry(i))
                                    .is_ok(),
                                i,
                            )
                        })
                        .collect();
                    industries.sort_by_key(|(ok, i)| (!ok, i.tier(), i.index()));
                    let pages = industries.len().div_ceil(PAGE).max(1);
                    let page = usize::from(nav.build_page).min(pages - 1);
                    if industry_tab {
                        parent
                            .spawn(Node {
                                width: percent(100),
                                column_gap: px(4),
                                row_gap: px(4),
                                flex_wrap: FlexWrap::Wrap,
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|chips| {
                                for (i, c) in statecraft_sim::Category::ALL.iter().enumerate() {
                                    control(
                                        chips,
                                        c.name(),
                                        Action::BuildCategory(i as u8),
                                        Val::Auto,
                                        Style::Segment,
                                        None,
                                        None,
                                    );
                                }
                                if pages > 1 {
                                    control(
                                        chips,
                                        "‹",
                                        Action::BuildPage(false),
                                        px(28),
                                        Style::Button,
                                        None,
                                        None,
                                    );
                                    label(chips, format!("{}/{pages}", page + 1), 12., MUTED);
                                    control(
                                        chips,
                                        "›",
                                        Action::BuildPage(true),
                                        px(28),
                                        Style::Button,
                                        None,
                                        None,
                                    );
                                }
                            });
                    }
                    parent
                        .spawn(Node {
                            width: percent(100),
                            column_gap: px(12),
                            row_gap: px(12),
                            flex_wrap: FlexWrap::Wrap,
                            ..default()
                        })
                        .with_children(|cards| {
                            let tools: Vec<crate::construction::Tool> = match nav.catalogue {
                                Some(2) => vec![
                                    crate::construction::Tool::Facility(Build::PowerPlant(statecraft_sim::PowerKind::Coal)),
                                    crate::construction::Tool::Facility(Build::PowerPlant(statecraft_sim::PowerKind::Gas)),
                                    crate::construction::Tool::Facility(Build::PowerPlant(statecraft_sim::PowerKind::Solar)),
                                    crate::construction::Tool::Facility(Build::PowerPlant(statecraft_sim::PowerKind::Wind)),
                                    crate::construction::Tool::Route(
                                        crate::construction::RouteKind::Power,
                                    ),
                                ],
                                Some(1) => vec![
                                    crate::construction::Tool::Facility(Build::Port),
                                    crate::construction::Tool::Facility(Build::RoadAccess),
                                    crate::construction::Tool::Facility(Build::MilitaryBase),
                                    crate::construction::Tool::Route(
                                        crate::construction::RouteKind::Road,
                                    ),
                                    crate::construction::Tool::Route(
                                        crate::construction::RouteKind::Rail,
                                    ),
                                ],
                                _ => industries
                                    .iter()
                                    .skip(page * PAGE)
                                    .take(PAGE)
                                    .map(|(_, i)| {
                                        crate::construction::Tool::Facility(Build::Industry(*i))
                                    })
                                    .chain([
                                        crate::construction::Tool::Facility(Build::MachineToolWorkshop),
                                        crate::construction::Tool::Facility(Build::School),
                                        crate::construction::Tool::Facility(Build::University),
                                    ])
                                    .collect(),
                            };
                            for tool in tools {
                                let (detail, note, ok) = match tool {
                                    crate::construction::Tool::Facility(build) => {
                                        let p = &w.provinces[game.selected.0 as usize];
                                        let level = p.level_of(build);
                                        let needs: Vec<String> = build
                                            .materials_on(w.map, level)
                                            .iter()
                                            .enumerate()
                                            .filter(|(_, q)| **q > 0)
                                            .map(|(g, q)| {
                                                format!(
                                                    "{} {}",
                                                    statecraft_sim::calibration::item_count(u64::from(*q)),
                                                    Good::ALL[g].name().to_lowercase()
                                                )
                                            })
                                            .collect();
                                        let needs = format!("Uses {}", needs.join(", "));
                                        let needs = match build {
                                            Build::PowerPlant(kind) => match kind.fuel() {
                                                Some(fuel) => format!("{needs} · burns {} daily; fuel shortages reduce output", fuel.name().to_lowercase()),
                                                None => format!("{needs} · no fuel required"),
                                            },
                                            Build::Port => format!("{needs} · {} of daily sea trade capacity per lane", statecraft_sim::calibration::item_count(u64::from(statecraft_sim::PORT_STEP * statecraft_sim::LANE_SCALE))),
                                            Build::RoadAccess => format!("{needs} · connects this province's sites by road"),
                                            Build::MachineToolWorkshop => format!("{needs} · steel + ordinary tools → machine tools · 1 batch/day, 4 MW, 30% skills"),
                                            _ => needs,
                                        };
                                        match w.build_quote(w.player(), game.selected, build) {
                                            Ok(cost) => (
                                                format!(
                                                    "{} · {} days",
                                                    money(cost),
                                                    build.days_on(w.map)
                                                ),
                                                if build == Build::University {
                                                    format!("{needs} · needs skilled lecturers")
                                                } else if build == Build::School {
                                                    format!("{needs} · teachers come from the education budget")
                                                } else {
                                                    needs
                                                },
                                                true,
                                            ),
                                            Err(e) => {
                                                let short = crate::market_ui::missing(w, game.selected, build);
                                                let lacking: Vec<String> = Good::ALL
                                                    .into_iter()
                                                    .filter(|g| short[*g] > 0)
                                                    .map(|g| format!("{} {}", statecraft_sim::calibration::item_count(u64::from(short[g])), g.name().to_lowercase()))
                                                    .collect();
                                                let legal = w.build_site_quote(w.player(), game.selected, build).is_ok();
                                                if legal && !lacking.is_empty() && w.provincial_campaign() {
                                                    let cost: i64 = Good::ALL
                                                        .into_iter()
                                                        .map(|g| w.purchase_quote(w.player(), game.selected, g, short[g].min(statecraft_sim::lanes::PURCHASE_MAX)).map_or(i64::from(short[g]) * w.market.prices[g], |q| q.cost))
                                                        .sum();
                                                    (
                                                        format!("Click to buy what's missing · about {}", money(cost)),
                                                        format!("Short of {}", lacking.join(", ")),
                                                        true,
                                                    )
                                                } else {
                                                    (e, needs, false)
                                                }
                                            }
                                        }
                                    }
                                    crate::construction::Tool::Route(kind) => (
                                        if kind == crate::construction::RouteKind::Power { "Transmission plan" } else { "Draw a freight connection" }.to_string(),
                                        if kind == crate::construction::RouteKind::Power { "Power lines remain plans; generation is shared provincially." } else { "Connect a factory to the port / warehouse. Paid routes carry actual cargo; rail has greater capacity." }.to_string(),
                                        true,
                                    ),
                                };
                                cards
                                    .spawn((
                                        Button,
                                        Hovered::default(),
                                        ClickAction(match tool {
                                            crate::construction::Tool::Facility(build)
                                                if w.build_quote(w.player(), game.selected, build).is_err() =>
                                            {
                                                Action::BuyMissing(build)
                                            }
                                            _ => Action::Tool(tool),
                                        }),
                                        Available(ok),
                                        Style::Button,
                                        Node {
                                            flex_grow: 1.,
                                            flex_basis: px(200),
                                            min_height: px(120),
                                            min_width: px(200),
                                            max_width: percent(100),
                                            flex_shrink: 0.,
                                            padding: UiRect::all(px(12)),
                                            flex_direction: FlexDirection::Column,
                                            row_gap: px(6),
                                            border: UiRect::all(px(1)),
                                            border_radius: BorderRadius::all(px(6)),
                                            ..default()
                                        },
                                        BackgroundColor(CARD),
                                        BorderColor::all(LINE),
                                    ))
                                    .with_children(|p| {
                                        let tint = match tool {
                                            crate::construction::Tool::Facility(
                                                Build::Industry(i),
                                            ) => tier_color(i.tier()),
                                            _ => INK,
                                        };
                                        bold(p, tool.name(), 14., tint);
                                        label(p, detail, 12., if ok { INK2 } else { WARM });
                                        label(p, note, 11., MUTED);
                                    });
                            }
                        });
                });
        }
    }
}
fn world_summary(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    game: &Game,
    icons: &Icons,
    fonts: &MapFonts,
) {
    let p = &w.provinces[game.selected.0 as usize];
    let c = &w.countries[p.owner.0 as usize];
    parent
        .spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(12),
            ..default()
        })
        .with_children(|row| {
            flag(row, icons, &c.flag, 64.);
            row.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            })
            .with_children(|name| {
                serif(name, &c.name, 26., INK, &fonts.places);
                label(
                    name,
                    if c.id == w.player() {
                        "Your nation"
                    } else {
                        "Foreign nation"
                    },
                    13.,
                    MUTED,
                );
            });
            control(
                row,
                "×",
                Action::DismissCountry,
                px(28),
                Style::Ghost,
                None,
                None,
            );
        });
    let count = w.provinces.iter().filter(|p| p.owner == c.id).count();
    label(
        parent,
        format!(
            "{count} provinces · {} people · {} trade",
            people(w.people(c.id)),
            if c.trade_open { "Open" } else { "Closed" }
        ),
        12.,
        MUTED,
    );
    ledger(parent, "Treasury", money(c.treasury), INK);
    ledger(
        parent,
        "Tax minus household transfers",
        signed_money(c.report.tax - c.report.public_transfers),
        if c.report.tax >= c.report.public_transfers {
            POS
        } else {
            WARM
        },
    );
    // Until a province is picked the card describes the whole country.
    let resources = if game.province_picked {
        label(parent, format!("Inspecting {}", p.name), 12., INK2);
        crate::earth::province_resource_totals(w, p.id)
    } else {
        label(
            parent,
            "Click again on a province to inspect it",
            12.,
            MUTED,
        );
        crate::earth::country_resource_totals(w, c.id)
    };
    section(parent, "Mapped resources", None);
    if resources.is_empty() {
        label(
            parent,
            if game.province_picked {
                "No geological sites mapped in this province yet."
            } else {
                "No geological sites mapped in this country yet."
            },
            12.,
            MUTED,
        );
    } else {
        for (kind, amount) in resources.iter().take(5) {
            ledger(
                parent,
                crate::earth::resource_name(*kind),
                statecraft_sim::calibration::item_count(*amount),
                INK,
            );
        }
        if resources.len() > 5 {
            label(
                parent,
                format!("And {} other mapped resources", resources.len() - 5),
                12.,
                MUTED,
            );
        }
        label(
            parent,
            "Gameplay estimates, not verified reserves.",
            11.,
            MUTED,
        );
    }
    if let Some(site) = game
        .selected_deposit
        .and_then(|index| w.deposits.get(index))
    {
        section(parent, "Geological site", None);
        bold(parent, &site.name, 15., ACCENT);
        ledger(
            parent,
            "Resource",
            crate::earth::resource_name(site.resource_type).to_string(),
            INK,
        );
        if site.resource_type.borrowed() {
            ledger(
                parent,
                "Mined as",
                crate::earth::resource_name(site.resource_type.mined_as()).to_string(),
                INK,
            );
        }
        ledger(
            parent,
            "Size",
            statecraft_sim::calibration::item_count(site.quantity),
            INK,
        );
        use statecraft_sim::natural::DiscoveryState;
        let status = match site.discovery {
            DiscoveryState::Proven => "Ore reserve declared",
            DiscoveryState::Surveyed => "Resource defined, no reserve",
            DiscoveryState::Reported | DiscoveryState::Undiscovered => "Reported estimate",
        };
        ledger(parent, "Status", status.to_string(), INK);
        label(
            parent,
            "Size compares sites of one resource. It is not the amount mined.",
            11.,
            MUTED,
        );
    }
    parent
        .spawn(Node {
            column_gap: px(12),
            ..default()
        })
        .with_children(|row| {
            control(
                row,
                "Country",
                Action::Panel(Screen::Country),
                Val::Auto,
                Style::Ghost,
                None,
                None,
            );
            control(
                row,
                "Provinces",
                Action::Panel(Screen::Provinces),
                Val::Auto,
                Style::Ghost,
                None,
                None,
            );
            control(
                row,
                "Trade",
                Action::Panel(Screen::Trade),
                Val::Auto,
                Style::Ghost,
                None,
                None,
            );
        });
    control(
        parent,
        "Inspect economy",
        Action::Panel(Screen::Economy),
        percent(100),
        Style::Primary,
        None,
        None,
    );
    if c.id != w.player() && !w.nation_chosen {
        control(
            parent,
            "Lead this nation",
            Action::Lead,
            percent(100),
            Style::Ghost,
            None,
            None,
        );
    } else if c.id != w.player() {
        label(
            parent,
            format!(
                "You lead {} for this game.",
                w.countries[w.player().0 as usize].name
            ),
            12.,
            MUTED,
        );
    } else {
        control(
            parent,
            "Go to the ground",
            Action::Scene(true),
            percent(100),
            Style::Ghost,
            None,
            None,
        );
    }
}
#[derive(Component)]
pub struct SceneLabel {
    province: u16,
    world: bool,
    small: bool,
}
pub fn setup_labels(
    mut commands: Commands,
    game: Res<Game>,
    icons: Res<Icons>,
    fonts: Res<MapFonts>,
    existing: Query<Entity, With<SceneLabel>>,
    mut revision: Local<Option<u64>>,
) {
    if *revision == Some(game.scene_revision) {
        return;
    }
    *revision = Some(game.scene_revision);
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    let w = &game.sim.world;
    for p in &w.provinces {
        commands
            .spawn((
                SceneLabel {
                    province: p.id.0,
                    world: false,
                    small: false,
                },
                Node {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    align_items: AlignItems::Center,
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                GlobalZIndex(1),
            ))
            .with_children(|root| {
                let capital = w
                    .settlements
                    .iter()
                    .filter(|s| w.provinces[s.province.0 as usize].owner == p.owner)
                    .max_by_key(|s| (s.population, std::cmp::Reverse(s.id.0)))
                    .is_some_and(|s| s.province == p.id);
                let name = if capital {
                    format!("{} · Capital", p.name)
                } else {
                    p.name.clone()
                };
                let id = serif(root, name, 17., INK, &fonts.places);
                root.commands().entity(id).insert(TextShadow {
                    offset: Vec2::splat(1.5),
                    color: Color::BLACK,
                });
            });
    }
    for c in &w.countries {
        let (lo, hi) = w
            .provinces
            .iter()
            .filter(|p| p.owner == c.id)
            .flat_map(|p| p.geometry.iter())
            .flat_map(|p| p.rings[0].iter())
            .map(|q| crate::earth::geo(*q))
            .fold(
                (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
                |(lo, hi), q| (lo.min(q), hi.max(q)),
            );
        let small = (hi - lo).max_element() < 0.5;
        // Letters follow the country's long axis, clamped so names never read upside down.
        let pts: Vec<Vec2> = w
            .provinces
            .iter()
            .filter(|p| p.owner == c.id)
            .flat_map(|p| p.geometry.iter())
            .flat_map(|p| p.rings[0].iter())
            .map(|q| crate::earth::geo(*q))
            .collect();
        let mean = pts.iter().copied().sum::<Vec2>() / pts.len().max(1) as f32;
        let (mut sxx, mut syy, mut sxy) = (0., 0., 0.);
        for q in &pts {
            let d = *q - mean;
            sxx += d.x * d.x;
            syy += d.y * d.y;
            sxy += d.x * d.y;
        }
        let elongation = ((sxx - syy).hypot(2. * sxy) / (sxx + syy).max(1e-6)).clamp(0., 1.);
        let angle = (0.5 * (2. * sxy).atan2(sxx - syy)).clamp(-0.7, 0.7) * elongation.min(0.8);
        if let Some(p) = w.provinces.iter().find(|p| p.owner == c.id) {
            commands
                .spawn((
                    SceneLabel {
                        province: p.id.0,
                        world: true,
                        small,
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        display: Display::None,
                        align_items: AlignItems::Center,
                        flex_direction: FlexDirection::Column,
                        row_gap: px(4),
                        ..default()
                    },
                    GlobalZIndex(1),
                ))
                .with_children(|root| {
                    if !small {
                        flag_for(root, &icons, &c.flag, 24., c.id.0);
                    }
                    let id = if small {
                        serif(root, &c.name, 14., INK, &fonts.places)
                    } else {
                        serif(root, c.name.to_uppercase(), 20., INK, &fonts.capitals)
                    };
                    if !small {
                        root.commands().entity(id).insert((
                            UiTransform::from_rotation(Rot2::radians(angle)),
                            TextLayout::default(),
                        ));
                    }
                    root.commands().entity(id).insert(TextShadow {
                        offset: Vec2::splat(1.5),
                        color: Color::BLACK,
                    });
                });
        }
    }
}
#[allow(clippy::too_many_arguments)]
pub fn refresh_labels(
    game: Res<Game>,
    regions: Res<crate::input::Regions>,
    options: Res<Options>,
    nav: Res<Navigation>,
    rig: Res<crate::camera::Rig>,
    land: Res<crate::ground::Land>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::camera::WorldCamera>>,
    mut labels: Query<(&SceneLabel, &mut Node)>,
    mut previous: Local<std::collections::BTreeSet<(bool, u16)>>,
) {
    let w = &game.sim.world;
    let size = options.ui_size(&window);
    let mut occupied: Vec<Rect> = Vec::new();
    let mut next = std::collections::BTreeSet::new();
    let selected_owner = w.provinces[game.selected.0 as usize].owner;
    let mut ordered: Vec<_> = labels.iter_mut().collect();
    ordered.sort_by_key(|(label, _)| {
        let owner = w.provinces.get(label.province as usize).map(|p| p.owner);
        (
            owner != Some(w.player()),
            owner != Some(selected_owner),
            label.small,
            label.province,
        )
    });
    for (label, mut node) in ordered {
        let retained = previous.contains(&(label.world, label.province));
        let Some(p) = w.provinces.get(label.province as usize) else {
            set_display(&mut node, false);
            continue;
        };
        let foreign_ground = game.detail && label.world && p.owner != w.player();
        if (label.world == game.detail && !foreign_ground)
            || (!label.world && p.owner != game.ground_country)
        {
            set_display(&mut node, false);
            continue;
        }
        let at = if foreign_ground {
            let site = land
                .islands
                .iter()
                .filter(|i| w.provinces[i.province.0 as usize].owner == p.owner)
                .max_by(|a, b| {
                    let (al, ah) = a.bounds();
                    let (bl, bh) = b.bounds();
                    ((ah - al).element_product()).total_cmp(&(bh - bl).element_product())
                });
            let Some(site) = site else {
                set_display(&mut node, false);
                continue;
            };
            let (lo, hi) = site.bounds();
            let mut points = Vec2::ZERO;
            let mut count = 0.;
            for z in -4..=4 {
                for x in -4..=4 {
                    // Sample the fixed national frame, never the camera viewport.
                    // This keeps the name and flag attached to one place on the map.
                    let at = Vec2::splat(100.) + Vec2::new(x as f32, z as f32) * 2.4;
                    if land
                        .land_at(at)
                        .is_some_and(|id| w.provinces[id.0 as usize].owner == p.owner)
                    {
                        points += at;
                        count += 1.;
                    }
                }
            }
            let q = if count > 0. {
                points / count
            } else {
                (lo + hi) * 0.5
            };
            Vec3::new(q.x, land.height(q) + 0.03, q.y)
        } else if label.world {
            let q = crate::earth::country_label(w, p.owner.0)
                .unwrap_or(Vec2::from_array(p.center.map(|v| v as f32 / 100.)));
            Vec3::new(
                crate::camera::nearest_copy(q.x, rig.target.x),
                crate::landscape::height(w, q) + 0.1,
                q.y,
            )
        } else {
            // Province names belong to the ground frame being shown; a province
            // outside it has no position there and must not fall back to its centre.
            let Some(near) = land.try_anchor(p.id) else {
                set_display(&mut node, false);
                continue;
            };
            // The name (and "Capital") sits just below the province's main town,
            // so it marks the place people live rather than an empty middle.
            match crate::ground::main_town(&land, p.id) {
                Some(town) => {
                    // Toward the camera on the ground is straight down the screen.
                    let below = Vec2::new(rig.yaw.sin(), rig.yaw.cos()) * (town.reach() + 0.1);
                    let q = town.centre + below;
                    Vec3::new(q.x, land.height(q), q.y)
                }
                None => Vec3::new(near.x, 0.25, near.y + 0.5),
            }
        };
        if let Ok(mut screen) = camera.0.world_to_viewport(camera.1, at) {
            let width = if label.small {
                w.countries[p.owner.0 as usize].name.len() as f32 * 7.5 + 12.
            } else if label.world {
                w.countries[p.owner.0 as usize].name.len() as f32 * 11. + 24.
            } else {
                p.name.len() as f32 * 8.5 + 24.
            };
            if label.small {
                screen.x += width * 0.5 + 12.;
                screen.y += 6.;
            }
            let rect = Rect::from_center_size(
                screen,
                Vec2::new(width, if label.world { 44. } else { 24. }),
            );
            let overlaps = label_overlap(rect, &occupied, retained);
            let hidden = screen.x < 190.
                || screen.y < 64.
                || screen.x > size.x - 12.
                || screen.y > size.y - 48.
                || nav.covers(screen, size)
                || overlaps
                || regions.overlaps(rect)
                || (label.world && rig.shown > if retained { 72. } else { 68. });
            set_display(&mut node, !hidden);
            let left = px(screen.x - width / 2.);
            let top = px(screen.y - if label.world { 24. } else { 0. });
            if node.left != left {
                node.left = left;
            }
            if node.top != top {
                node.top = top;
            }
            if node.width != px(width) {
                node.width = px(width);
            }
            if !hidden {
                occupied.push(rect);
                next.insert((label.world, label.province));
            }
        } else {
            set_display(&mut node, false);
        }
    }
    *previous = next;
}
#[allow(clippy::type_complexity)]
pub fn scrolling(
    scroll: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    brand: Res<crate::branding::BrandState>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut nodes: Query<
        (
            &mut ScrollPosition,
            &ComputedNode,
            &UiGlobalTransform,
            &Node,
        ),
        Or<(
            With<Workspace>,
            With<Catalogue>,
            With<crate::construction_ui::Bar>,
        )>,
    >,
) {
    if brand.open || scroll.delta.y == 0. {
        return;
    }
    let Some(pointer) = window.cursor_position() else {
        return;
    };
    let delta = match scroll.unit {
        bevy::input::mouse::MouseScrollUnit::Pixel => scroll.delta.y / window.scale_factor(),
        bevy::input::mouse::MouseScrollUnit::Line => scroll.delta.y * 28.,
    };
    for (mut position, computed, transform, node) in &mut nodes {
        let rect = Rect::from_center_size(
            transform.affine().translation * computed.inverse_scale_factor(),
            computed.size() * computed.inverse_scale_factor(),
        );
        if node.display == Display::None || !rect.contains(pointer) {
            continue;
        }
        let max = ((computed.content_size().y - computed.size().y)
            * computed.inverse_scale_factor())
        .max(0.);
        position.y = (position.y - delta).clamp(0., max);
    }
}

#[allow(clippy::type_complexity)]
pub fn responsive(
    window: Single<&Window, With<PrimaryWindow>>,
    options: Res<Options>,
    mut nodes: Query<(
        &mut Node,
        Option<&Style>,
        Has<RailGroup>,
        Option<&TopFigure>,
        Has<crate::construction_ui::Bar>,
    )>,
) {
    let size = options.ui_size(&window);
    let compact = size.y < 820.;
    for (mut node, style, group, figure, inspector) in &mut nodes {
        if inspector {
            let height = px(crate::construction_ui::max_height(size.y));
            if node.max_height != height {
                node.max_height = height;
            }
        }
        if let Some(figure) = figure {
            let visible = match figure.0 {
                Field::Research | Field::Stability => size.x >= 1280.,
                Field::Net => size.x >= 1160.,
                _ => true,
            };
            set_display(&mut node, visible);
        }
        if style == Some(&Style::Nav) {
            let h = px(if compact { 34. } else { 40. });
            if node.height != h {
                node.height = h;
            }
            if node.min_height != h {
                node.min_height = h;
            }
        }
        if group {
            let margin = px(if compact { 10. } else { 18. });
            let height = px(if compact { 16. } else { 18. });
            if node.margin.top != margin {
                node.margin.top = margin;
            }
            if node.height != height {
                node.height = height;
            }
        }
    }
}

// Separate thresholds keep a visible label stable during subpixel camera motion.
fn label_overlap(rect: Rect, occupied: &[Rect], retained: bool) -> bool {
    let collision = rect.inflate(if retained { -2. } else { 4. });
    occupied.iter().any(|r| {
        r.min.x < collision.max.x
            && r.max.x > collision.min.x
            && r.min.y < collision.max.y
            && r.max.y > collision.min.y
    })
}
/// The physical inspector reads the same stocks and decisions as daily production.
/// A thin horizontal meter: `filled` of `total`, in `color`.
fn meter(parent: &mut ChildSpawnerCommands, filled: u64, total: u64, color: Color) {
    let share = if total == 0 {
        0.
    } else {
        (filled.min(total) as f32 / total as f32) * 100.
    };
    parent
        .spawn((
            Node {
                width: percent(100),
                height: px(6),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(LINE),
        ))
        .with_children(|bar| {
            bar.spawn((
                Node {
                    width: percent(share),
                    height: percent(100),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor(color),
            ));
        });
}
/// One table row of fixed-share cells: (text, width %, colour, bold).
fn cells(parent: &mut ChildSpawnerCommands, row: &[(String, f32, Color, bool)]) {
    parent
        .spawn(Node {
            width: percent(100),
            padding: UiRect::vertical(px(5)),
            border: UiRect::bottom(px(1)),
            align_items: AlignItems::Center,
            ..default()
        })
        .insert(BorderColor::all(LINE))
        .with_children(|r| {
            for (text, width, color, strong) in row {
                r.spawn(Node {
                    width: percent(*width),
                    ..default()
                })
                .with_children(|c| {
                    if *strong {
                        bold(c, text.clone(), 13., *color);
                    } else {
                        label(c, text.clone(), 13., *color);
                    }
                });
            }
        });
}
fn panel_card(parent: &mut ChildSpawnerCommands, body: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::all(px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(LINE),
        ))
        .with_children(body);
}
fn chips(parent: &mut ChildSpawnerCommands, body: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(6),
            row_gap: px(6),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(body);
}
/// Yesterday's warehouse rent, which firms pay for stock beyond their needs.
fn storage_note(parent: &mut ChildSpawnerCommands, w: &World, c: statecraft_sim::CountryId) {
    let cost = w.countries[c.0 as usize].report.storage_costs;
    label(
        parent,
        if cost > 0 {
            format!(
                "Storage: firms pay {} a day to keep stock beyond twice what they need. Selling the surplus cuts it.",
                money(cost)
            )
        } else {
            "Storage: no surplus stock, so no storage costs.".into()
        },
        12.,
        if cost > 0 { WARM } else { MUTED },
    );
}
fn logistics(parent: &mut ChildSpawnerCommands, w: &World, game: &Game) {
    let item_count = |n: u64| statecraft_sim::calibration::item_count(n);
    let Some(f) = &w.local_freight else {
        section(parent, "Logistics", Some(format!("Day {}", w.day)));
        label(
            parent,
            "This ruleset pools goods nationally, so there are no provincial warehouses or corridors to manage.",
            14.,
            MUTED,
        );
        return;
    };
    let me = game.inspected_country();
    let mine = me == w.player();
    if !w.provincial_campaign() && mine {
        label(
            parent,
            "Experiment: build steel works in Greenfold and tool works in Westhaven, send steel along the corridor, then expand it.",
            13.,
            INK2,
        );
    }

    // 1. Pick a province: one row of chips, the selected one highlighted.
    section(parent, "Province", Some(format!("Day {}", w.day)));
    chips(parent, |row| {
        for p in w.provinces.iter().filter(|p| p.owner == me) {
            control(
                row,
                &p.name,
                Action::Select(p.id),
                Val::Auto,
                Style::Segment,
                None,
                None,
            );
        }
        if mine && w.provincial_campaign() {
            control(
                row,
                if f.automatic(me) {
                    "Auto freight: on"
                } else {
                    "Auto freight: off"
                },
                Action::AutoFreight(!f.automatic(me)),
                Val::Auto,
                Style::Segment,
                None,
                None,
            );
        }
    });

    let Some(warehouse) = f
        .warehouses()
        .iter()
        .find(|h| h.owner == me && (h.province == game.selected || !w.provincial_campaign()))
    else {
        label(parent, "Select one of your provinces.", 13., MUTED);
        return;
    };
    let p = &w.provinces[warehouse.province.0 as usize];

    // 2. Warehouse: what is here, who owns it, what is coming.
    let held: u64 = Good::ALL
        .into_iter()
        .map(|g| u64::from(warehouse.stock[g]) + u64::from(warehouse.reserve[g]))
        .sum();
    section(
        parent,
        &format!("{} warehouse", p.name),
        Some(format!(
            "{} per item · {} workers free · {} power free",
            item_count(u64::from(warehouse.room())),
            w.workers(p.id).saturating_sub(p.workers_used),
            power(p.energy.saturating_sub(p.energy_used))
        )),
    );
    storage_note(parent, w, me);
    panel_card(parent, |c| {
        let rows: Vec<Good> = Good::ALL
            .into_iter()
            .filter(|g| {
                warehouse.stock[*g] > 0
                    || warehouse.reserve[*g] > 0
                    || w.province_incoming(p.id, *g) > 0
            })
            .collect();
        if rows.is_empty() || held == 0 && rows.is_empty() {
            label(c, "Empty: nothing stored or on the way.", 13., MUTED);
            return;
        }
        cells(
            c,
            &[
                ("Item".into(), 34., MUTED, false),
                ("State".into(), 18., MUTED, false),
                ("Market".into(), 18., MUTED, false),
                ("Arriving".into(), 18., MUTED, false),
                ("Full".into(), 12., MUTED, false),
            ],
        );
        for g in rows {
            let state = u64::from(warehouse.reserve[g]);
            let market = u64::from(warehouse.stock[g]);
            let incoming = w.province_incoming(p.id, g);
            let full = (state + market + incoming) * 100 / u64::from(warehouse.room().max(1));
            cells(
                c,
                &[
                    (g.name().into(), 34., INK, true),
                    (
                        item_count(state),
                        18.,
                        if state > 0 { ACCENT } else { MUTED },
                        state > 0,
                    ),
                    (
                        item_count(market),
                        18.,
                        if market > 0 { INK } else { MUTED },
                        false,
                    ),
                    (
                        if incoming > 0 {
                            format!("+{}", item_count(incoming))
                        } else {
                            "—".into()
                        },
                        18.,
                        if incoming > 0 { POS } else { MUTED },
                        false,
                    ),
                    (
                        format!("{full}%"),
                        12.,
                        if full >= 90 { WARM } else { MUTED },
                        false,
                    ),
                ],
            );
        }
        label(
            c,
            "State is your government's stockpile. Market stock belongs to the economy and plants use it.",
            11.,
            MUTED,
        );
    });

    // 3. Plants here: one line each with a coloured status.
    let plants: Vec<Build> = production_builds(p).collect();
    if !plants.is_empty() || p.construction.is_some() {
        section(
            parent,
            "Plants here",
            Some(format!("{} types", plants.len())),
        );
        panel_card(parent, |c| {
            if let Some(job) = &p.construction {
                cells(
                    c,
                    &[
                        (format!("Building {}", job.build.name()), 60., INK, true),
                        (format!("{} days left", job.days_left), 40., ACCENT, false),
                    ],
                );
            }
            for build in plants {
                let batches = production_batches(p, build);
                let status = production_status(w, p, build);
                let running = batches > 0;
                let r = build.recipe_on(w.map).expect("production building");
                let inputs: Vec<String> = r
                    .inputs
                    .iter()
                    .map(|(g, _)| g.name().to_lowercase())
                    .collect();
                cells(
                    c,
                    &[
                        (format!("{} ×{}", r.name, p.level_of(build)), 40., INK, true),
                        (
                            if running {
                                format!("Running · {batches} batches")
                            } else {
                                format!("Stopped · {status}")
                            },
                            30.,
                            if running { POS } else { WARM },
                            false,
                        ),
                        (
                            if inputs.is_empty() {
                                "No inputs".into()
                            } else {
                                format!("Uses {}", inputs.join(", "))
                            },
                            30.,
                            MUTED,
                            false,
                        ),
                    ],
                );
            }
        });
    }

    // 4. Corridors touching this province.
    let links: Vec<(usize, &statecraft_sim::provincial_freight::Link)> = f
        .links()
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            w.provinces[l.a.0 as usize].owner == me
                && w.provinces[l.b.0 as usize].owner == me
                && (!w.provincial_campaign() || l.a == p.id || l.b == p.id)
        })
        .collect();
    if !links.is_empty() {
        section(
            parent,
            "Corridors",
            Some(format!("{} from {}", links.len(), p.name)),
        );
        for (index, link) in links {
            let open = f.link_open(index);
            let other = if link.a == p.id { link.b } else { link.a };
            panel_card(parent, |c| {
                c.spawn(Node {
                    width: percent(100),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|head| {
                    bold(
                        head,
                        format!("{} ↔ {}", p.name, w.provinces[other.0 as usize].name),
                        14.,
                        INK,
                    );
                    label(
                        head,
                        if open {
                            format!("Open · {} days", link.travel_days)
                        } else {
                            "Disconnected".into()
                        },
                        12.,
                        if open { POS } else { WARM },
                    );
                });
                meter(
                    c,
                    u64::from(link.used),
                    u64::from(link.capacity),
                    if link.used * 10 >= link.capacity * 9 {
                        WARM
                    } else {
                        ACCENT
                    },
                );
                label(
                    c,
                    format!(
                        "{} of {} a day used, both directions and all goods together",
                        item_count(u64::from(link.used)),
                        item_count(u64::from(link.capacity))
                    ),
                    11.,
                    MUTED,
                );
                if !mine {
                    return;
                }
                let units = statecraft_sim::corridors::step(link.capacity);
                let [(_, steel), (_, tools)] = statecraft_sim::corridors::materials(units);
                let expand = format!(
                    "Expand +{units} a day · {} + {steel} steel, {tools} tools",
                    money(i64::from(units) * statecraft_sim::corridors::LABOUR)
                );
                chips(c, |row| {
                    control(
                        row,
                        if open { "Disconnect" } else { "Reconnect" },
                        Action::LocalLink(index, !open),
                        Val::Auto,
                        Style::Segment,
                        None,
                        None,
                    );
                    control(
                        row,
                        &expand,
                        Action::ExpandLink(index),
                        Val::Auto,
                        Style::Segment,
                        None,
                        None,
                    );
                });
                // Only goods this province actually has to send.
                let sendable: Vec<Good> = Good::ALL
                    .into_iter()
                    .filter(|g| warehouse.stock[*g] >= 2)
                    .take(8)
                    .collect();
                if open && !sendable.is_empty() {
                    label(
                        c,
                        format!("Send 2 to {}:", w.provinces[other.0 as usize].name),
                        11.,
                        MUTED,
                    );
                    chips(c, |row| {
                        for g in sendable {
                            control(
                                row,
                                g.name(),
                                Action::LocalDispatch(p.id, other, g, 2),
                                Val::Auto,
                                Style::Segment,
                                None,
                                None,
                            );
                        }
                    });
                }
            });
        }
    }

    // 5. Everything on the move, with progress.
    let domestic: Vec<_> = f.cargo().iter().filter(|c| c.owner == me).collect();
    let foreign: Vec<_> = w
        .shipments
        .iter()
        .filter(|s| s.to == me || s.from == me)
        .collect();
    section(
        parent,
        "On the way",
        Some(format!("{} shipments", domestic.len() + foreign.len())),
    );
    panel_card(parent, |c| {
        if domestic.is_empty() && foreign.is_empty() {
            label(c, "Nothing in transit.", 13., MUTED);
            return;
        }
        let name = |p: statecraft_sim::ProvinceId| w.provinces[p.0 as usize].name.clone();
        let row = |c: &mut ChildSpawnerCommands,
                   what: String,
                   route: String,
                   tag: (&str, Color),
                   departed: u64,
                   arrives: u64| {
            cells(
                c,
                &[
                    (what, 34., INK, true),
                    (route, 36., INK2, false),
                    (tag.0.to_string(), 14., tag.1, false),
                    (
                        format!("{} d", arrives.saturating_sub(w.day)),
                        16.,
                        MUTED,
                        false,
                    ),
                ],
            );
            meter(
                c,
                w.day.saturating_sub(departed),
                arrives.saturating_sub(departed),
                POS,
            );
        };
        for s in foreign {
            let from = s
                .from_province
                .map_or_else(|| w.countries[s.from.0 as usize].name.clone(), name);
            let to = s
                .to_province
                .map_or_else(|| w.countries[s.to.0 as usize].name.clone(), name);
            let tag = if s.to != me {
                ("Export", MUTED)
            } else if s.state {
                ("Your order", ACCENT)
            } else {
                ("Import", INK2)
            };
            row(
                c,
                format!(
                    "{} {}",
                    item_count(u64::from(s.amount)),
                    s.good.name().to_lowercase()
                ),
                format!("{from} → {to}"),
                tag,
                s.departed,
                s.arrives,
            );
        }
        for cargo in domestic {
            row(
                c,
                format!(
                    "{} {}",
                    item_count(u64::from(cargo.quantity)),
                    cargo.good.name().to_lowercase()
                ),
                format!("{} → {}", name(cargo.from), name(cargo.to)),
                ("Domestic", INK2),
                u64::from(cargo.departed),
                u64::from(cargo.arrival),
            );
        }
    });
}

#[cfg(test)]
mod label_stability {
    use super::*;
    #[derive(Resource, Default)]
    struct LabelChanges(usize);

    fn count_label_changes(
        nodes: Query<(), (With<SceneLabel>, Changed<Node>)>,
        mut count: ResMut<LabelChanges>,
    ) {
        count.0 = nodes.iter().count();
    }

    fn map_labels_app() -> App {
        let world = statecraft_sim::earth_world();
        let player = world.player();
        let selected = world
            .provinces
            .iter()
            .find(|p| p.owner == player)
            .unwrap()
            .id;
        let mut app = App::new();
        for p in &world.provinces {
            app.world_mut().spawn((
                SceneLabel {
                    province: p.id.0,
                    world: false,
                    small: false,
                },
                Node {
                    display: Display::None,
                    ..default()
                },
            ));
        }
        for c in &world.countries {
            let p = world.provinces.iter().find(|p| p.owner == c.id).unwrap();
            app.world_mut().spawn((
                SceneLabel {
                    province: p.id.0,
                    world: true,
                    small: false,
                },
                Node {
                    display: Display::None,
                    ..default()
                },
            ));
        }
        let mut rig = crate::camera::Rig::for_world(&world);
        rig.target = Vec3::ZERO;
        rig.pitch = std::f32::consts::FRAC_PI_2 - 0.001;
        rig.shown = 35.5;
        rig.distance = 35.5;
        let mut camera = Camera::default();
        camera.computed.target_info = Some(bevy::camera::RenderTargetInfo {
            physical_size: UVec2::new(1440, 900),
            scale_factor: 1.,
        });
        use bevy::camera::CameraProjection;
        let mut projection = OrthographicProjection::default_3d();
        projection.scaling_mode = bevy::camera::ScalingMode::FixedVertical {
            viewport_height: 1.,
        };
        projection.scale = 60.;
        projection.update(1440., 900.);
        camera.computed.clip_from_view = projection.get_clip_from_view();
        app.world_mut().spawn((
            camera,
            GlobalTransform::from(rig.transform()),
            crate::camera::WorldCamera,
        ));
        app.world_mut().spawn((
            Window {
                resolution: bevy::window::WindowResolution::new(1440, 900),
                ..default()
            },
            PrimaryWindow,
        ));
        app.insert_resource(Game {
            sim: statecraft_sim::Simulation::new(world),
            selected,
            province_picked: true,
            selected_deposit: None,
            ground_country: player,
            detail: false,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        })
        .insert_resource(Options {
            peak_test: false,
            provincial_slice: false,
            save: "/tmp/statecraft-label-profile/checkpoint.json".into(),
            smoke: false,
            earth_smoke: false,
            earth_economy_smoke: false,
            capture: None,
            capture_size: [1440, 900],
            focus_country: None,
            capture_mode: 1,
            light_theme: false,
            capture_menu: false,
            capture_panel: false,
            capture_screen: None,
            world_view: true,
            capture_view: None,
            capture_town: None,
            lead: None,
            measure: false,
        })
        .insert_resource(rig)
        .init_resource::<crate::input::Regions>()
        .init_resource::<crate::ground::Land>()
        .init_resource::<Navigation>()
        .init_resource::<LabelChanges>()
        .add_systems(Update, (refresh_labels, count_label_changes).chain());
        app
    }

    /// Label publication/change detection only; excludes layout, text shaping and GPU work.
    #[test]
    #[ignore]
    fn profile_map_labels() {
        let mut app = map_labels_app();
        for _ in 0..5 {
            app.update();
        }
        let visible = app
            .world_mut()
            .query::<(&SceneLabel, &Node)>()
            .iter(app.world())
            .filter(|(_, n)| n.display != Display::None)
            .count();
        assert!(visible > 0);
        let mut samples = Vec::new();
        let mut changed = 0;
        for _ in 0..240 {
            let start = std::time::Instant::now();
            app.update();
            samples.push(start.elapsed().as_secs_f64() * 1_000_000.);
            changed += app.world().resource::<LabelChanges>().0;
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "LABEL_PROFILE visible={visible} changed_per_update={} p50_us={:.2} p95_us={:.2}",
            changed / 240,
            samples[120],
            samples[228]
        );
    }

    #[test]
    fn stationary_map_labels_preserve_layout_and_navigation_still_updates_them() {
        let mut app = map_labels_app();
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(app.world().resource::<LabelChanges>().0, 0);
        let checksum = app.world().resource::<Game>().sim.world.checksum();
        let visible = |app: &mut App| {
            app.world_mut()
                .query::<(&SceneLabel, &Node)>()
                .iter(app.world())
                .filter(|(_, n)| n.display != Display::None)
                .count()
        };
        assert!(visible(&mut app) > 0);
        let camera = app
            .world_mut()
            .query_filtered::<Entity, With<crate::camera::WorldCamera>>()
            .single(app.world())
            .unwrap();
        let moved = app.world().resource::<crate::camera::Rig>().transform();
        app.world_mut()
            .get_mut::<GlobalTransform>(camera)
            .unwrap()
            .set_if_neq(GlobalTransform::from(Transform {
                translation: moved.translation + Vec3::X,
                ..moved
            }));
        app.update();
        assert!(app.world().resource::<LabelChanges>().0 > 0);
        app.world_mut()
            .resource_mut::<Navigation>()
            .open(Screen::Country);
        app.update();
        app.world_mut().resource_mut::<Navigation>().close();
        app.update();
        assert!(visible(&mut app) > 0);
        app.update();
        assert_eq!(app.world().resource::<LabelChanges>().0, 0);
        app.world_mut().resource_mut::<Game>().detail = true;
        app.update();
        assert_eq!(visible(&mut app), 0);
        app.update();
        assert_eq!(app.world().resource::<LabelChanges>().0, 0);
        assert_eq!(
            app.world().resource::<Game>().sim.world.checksum(),
            checksum
        );
    }

    #[test]
    fn purchase_feedback_and_quantity_changes_preserve_market_scroll() {
        let mut world = statecraft_sim::earth_world();
        let player = world.player();
        let selected = world
            .provinces
            .iter()
            .find(|p| p.owner == player)
            .unwrap()
            .id;
        world.provinces[selected.0 as usize].ports = 1;
        let good = Good::ALL
            .into_iter()
            .find(|g| crate::market_ui::availability(&world, selected, *g).is_ok_and(|n| n > 1))
            .unwrap();
        let mut app = App::new();
        app.insert_resource(Game {
            sim: statecraft_sim::Simulation::new(world),
            selected,
            province_picked: true,
            selected_deposit: None,
            ground_country: player,
            detail: true,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        })
        .insert_resource(Icons(Default::default()))
        .insert_resource(MapFonts {
            capitals: default(),
            places: default(),
        })
        .init_resource::<Navigation>()
        .init_resource::<crate::market_ui::OrderFeedback>()
        .add_systems(Update, workspace);
        let root = app
            .world_mut()
            .spawn((Node::default(), Workspace, ScrollPosition::default()))
            .id();
        {
            let mut nav = app.world_mut().resource_mut::<Navigation>();
            nav.open_tab(Screen::Economy, 2);
            nav.good = Some(good);
            nav.order_amount = 1;
        }
        app.update();
        app.world_mut().get_mut::<ScrollPosition>(root).unwrap().y = 320.;
        let buy_button = app
            .world_mut()
            .query::<(Entity, &ClickAction)>()
            .iter(app.world())
            .find(|(_, action)| action.0 == Action::Purchase(good, 1))
            .unwrap()
            .0;
        app.world_mut()
            .resource_scope(|world, mut game: Mut<Game>| {
                let before = game.sim.world.countries[player.0 as usize].report.imported[good];
                let treasury = game.sim.world.countries[player.0 as usize].treasury;
                let shipments = game.sim.world.shipments.len();
                game.sim
                    .command(statecraft_sim::Command::Purchase {
                        actor: player,
                        province: selected,
                        good,
                        amount: 1,
                        stockpile: true,
                    })
                    .unwrap();
                world
                    .resource_mut::<crate::market_ui::OrderFeedback>()
                    .record(
                        &game.sim.world,
                        selected,
                        good,
                        1,
                        before,
                        treasury,
                        shipments,
                        None,
                    );
                game.change();
            });
        app.update();
        assert_eq!(app.world().get::<ScrollPosition>(root).unwrap().y, 320.);
        assert_eq!(app.world().resource::<Navigation>().good, Some(good));
        assert_eq!(
            app.world().get::<ClickAction>(buy_button).unwrap().0,
            Action::Purchase(good, 1)
        );
        assert_eq!(
            app.world()
                .resource::<crate::market_ui::OrderFeedback>()
                .last
                .as_ref()
                .unwrap()
                .filled,
            1
        );
        app.world_mut().resource_mut::<Navigation>().order_amount = 5;
        app.update();
        assert_eq!(app.world().get::<ScrollPosition>(root).unwrap().y, 320.);
        app.world_mut().resource_mut::<Navigation>().good = Some(if good == Good::Tools {
            Good::Steel
        } else {
            Good::Tools
        });
        app.update();
        assert_eq!(app.world().get::<ScrollPosition>(root).unwrap().y, 0.);
    }

    #[test]
    fn unchanged_visibility_does_not_invalidate_layout() {
        let mut world = bevy::prelude::World::new();
        let entity = world.spawn(Node::default()).id();
        world.clear_trackers();
        let mut entity = world.entity_mut(entity);
        let mut node = entity.get_mut::<Node>().unwrap();
        assert!(!node.is_changed());
        set_display(&mut node, true);
        assert!(!node.is_changed());
        set_display(&mut node, false);
        assert!(node.is_changed());
    }
    /// Isolates publication and deferred ECS work from simulation and rendering.
    /// Run serially with --ignored --nocapture to compare the same Earth workload.
    #[test]
    #[ignore]
    fn profile_daily_workspace() {
        let world = statecraft_sim::earth_world();
        let mut app = App::new();
        app.insert_resource(Game {
            selected: world
                .provinces
                .iter()
                .find(|p| p.owner == world.player())
                .unwrap()
                .id,
            ground_country: world.player(),
            sim: statecraft_sim::Simulation::new(world),
            province_picked: true,
            selected_deposit: None,
            detail: true,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        })
        .insert_resource(Icons(Default::default()))
        .insert_resource(MapFonts {
            capitals: default(),
            places: default(),
        })
        .init_resource::<Assets<Image>>()
        .init_resource::<Navigation>()
        .add_systems(Update, workspace);
        app.world_mut().spawn((Node::default(), Workspace));
        app.world_mut().spawn((Node::default(), PanelTabs));
        app.world_mut().spawn((Node::default(), WorldSummary));
        app.world_mut().spawn((Node::default(), Activity));
        app.world_mut().spawn((Node::default(), Catalogue));
        for screen in [
            Screen::Country,
            Screen::Economy,
            Screen::Trade,
            Screen::Companies,
            Screen::Provinces,
            Screen::Rankings,
        ] {
            app.world_mut().resource_mut::<Navigation>().open(screen);
            app.update();
            let mut samples = Vec::new();
            let mut removed = 0;
            for _ in 0..30 {
                let before: Vec<_> = app
                    .world_mut()
                    .query::<Entity>()
                    .iter(app.world())
                    .collect();
                {
                    let mut game = app.world_mut().resource_mut::<Game>();
                    game.sim.step();
                    game.revision += 1;
                }
                let start = std::time::Instant::now();
                app.update();
                samples.push(start.elapsed().as_secs_f64() * 1000.);
                removed += before
                    .iter()
                    .filter(|e| app.world().get_entity(**e).is_err())
                    .count();
            }
            samples.sort_by(f64::total_cmp);
            println!(
                "UI_PROFILE {screen:?} p50_ms={:.3} p95_ms={:.3} max_ms={:.3} removed={removed}",
                samples[15], samples[28], samples[29]
            );
        }
    }
    #[test]
    fn province_daily_values_keep_existing_entities() {
        let world = statecraft_sim::small_world();
        let mut app = App::new();
        app.insert_resource(Game {
            sim: statecraft_sim::Simulation::new(world.clone()),
            selected: statecraft_sim::ProvinceId(0),
            province_picked: true,
            ground_country: world.player(),
            selected_deposit: None,
            detail: true,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        })
        .insert_resource(Icons(Default::default()))
        .insert_resource(MapFonts {
            capitals: default(),
            places: default(),
        })
        .init_resource::<Navigation>()
        .init_resource::<Intents>()
        .add_systems(Update, workspace);
        app.world_mut()
            .resource_mut::<Navigation>()
            .open(Screen::Provinces);
        app.world_mut().spawn((Node::default(), Workspace));
        app.world_mut().spawn((Node::default(), PanelTabs));
        app.update();
        let before: Vec<Entity> = app
            .world_mut()
            .query::<Entity>()
            .iter(app.world())
            .collect();
        {
            let mut game = app.world_mut().resource_mut::<Game>();
            game.sim.world.provinces[0].workers_used = 123;
            game.revision += 1;
        }
        app.update();
        let after: Vec<Entity> = app
            .world_mut()
            .query::<Entity>()
            .iter(app.world())
            .collect();
        assert_eq!(
            before, after,
            "daily values must not recreate the panel or tabs"
        );
        let mut values = app.world_mut().query::<(&ProvinceValue, &Text)>();
        assert!(
            values
                .iter(app.world())
                .any(|(field, text)| matches!(field, ProvinceValue::Workers) && text.0 == "123")
        );
        app.world_mut().resource_mut::<Game>().sim.world.provinces[0].industries[0] += 1;
        app.world_mut().resource_mut::<Game>().revision += 1;
        app.update();
        let rebuilt: Vec<Entity> = app
            .world_mut()
            .query::<Entity>()
            .iter(app.world())
            .collect();
        assert_ne!(
            after, rebuilt,
            "installed capacity must refresh structural rows"
        );
    }
    #[test]
    fn foreign_inspectors_read_selection_without_changing_authority() {
        let world = statecraft_sim::provincial_slice_world();
        let mut app = App::new();
        app.insert_resource(Game {
            sim: statecraft_sim::Simulation::new(world.clone()),
            selected: statecraft_sim::ProvinceId(2),
            province_picked: false,
            ground_country: world.player(),
            selected_deposit: None,
            detail: true,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        })
        .insert_resource(Icons(Default::default()))
        .insert_resource(MapFonts {
            capitals: default(),
            places: default(),
        })
        .init_resource::<Navigation>()
        .init_resource::<Intents>()
        .add_systems(Update, workspace);
        app.world_mut().spawn((Node::default(), Workspace));
        // The Logistics table shows the foreign warehouse's 90 units in tonnes.
        let held = statecraft_sim::calibration::item_count(90);
        for (screen, tab, expected) in [
            (Screen::Country, 0, "Marov"),
            (Screen::Provinces, 0, "Ironreach"),
            (Screen::Economy, 0, "Redridge"),
            (Screen::Economy, 1, "Ironreach"),
            (Screen::Economy, 3, "Trade policy"),
            (Screen::Economy, 4, "Iron mine"),
            (Screen::Economy, 5, held.as_str()),
        ] {
            app.world_mut()
                .resource_mut::<Navigation>()
                .open_tab(screen, tab);
            // National trade has its own inspector; local worlds deliberately disable it.
            if tab == 3 {
                app.world_mut()
                    .resource_mut::<Game>()
                    .sim
                    .world
                    .local_freight = None;
            }
            app.update();
            let texts = app
                .world_mut()
                .query::<&Text>()
                .iter(app.world())
                .map(|t| t.0.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            assert!(texts.contains(expected), "{screen:?}/{tab}: {texts}");
            assert!(
                !texts.contains("Westhaven"),
                "foreign inspector leaked player province rows"
            );
            for action in app.world_mut().query::<&ClickAction>().iter(app.world()) {
                assert!(
                    !matches!(
                        action.0,
                        Action::Trade
                            | Action::Build(_)
                            | Action::Purchase(..)
                            | Action::OrderImport(..)
                            | Action::CancelImport(..)
                            | Action::KeepHome(..)
                            | Action::LocalDispatch(..)
                            | Action::LocalLink(..)
                            | Action::ExpandLink(_)
                    ),
                    "foreign inspector exposed an operating control"
                );
            }
            let game = app.world().resource::<Game>();
            assert_eq!(game.inspected_country(), statecraft_sim::CountryId(1));
            assert_eq!(game.sim.world.player(), statecraft_sim::CountryId(0));
            assert!(game.detail);
            app.world_mut().resource_mut::<Game>().sim.world = world.clone();
        }
        assert_eq!(app.world().resource::<Game>().sim.world, world);
    }
    #[test]
    fn subpixel_gaps_do_not_toggle_visibility() {
        let occupied = [Rect::from_corners(Vec2::ZERO, Vec2::splat(100.))];
        for offset in [-0.4, 0., 0.4] {
            let candidate =
                Rect::from_corners(Vec2::new(101. + offset, 10.), Vec2::new(140. + offset, 40.));
            assert!(label_overlap(candidate, &occupied, false));
            assert!(!label_overlap(candidate, &occupied, true));
        }
        let clear = Rect::from_corners(Vec2::new(106., 10.), Vec2::new(140., 40.));
        assert!(!label_overlap(clear, &occupied, false));
        let blocked = Rect::from_corners(Vec2::new(96., 10.), Vec2::new(140., 40.));
        assert!(label_overlap(blocked, &occupied, true));
    }
}

#[cfg(test)]
mod rankings_panel {
    use super::*;
    fn texts(app: &mut App) -> String {
        app.world_mut()
            .query::<&Text>()
            .iter(app.world())
            .map(|t| t.0.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
    #[test]
    fn leaderboard_lists_every_nation_and_shows_no_number_for_untracked_statistics() {
        let world = statecraft_sim::earth_world();
        let mut app = App::new();
        app.insert_resource(Game {
            sim: statecraft_sim::Simulation::new(world.clone()),
            selected: statecraft_sim::ProvinceId(0),
            province_picked: false,
            ground_country: world.player(),
            selected_deposit: None,
            detail: true,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        })
        .insert_resource(Icons(Default::default()))
        .insert_resource(MapFonts {
            capitals: default(),
            places: default(),
        })
        .init_resource::<Navigation>()
        .init_resource::<Intents>()
        .add_systems(Update, workspace);
        app.world_mut().spawn((Node::default(), Workspace));
        for tab in 0..4 {
            app.world_mut()
                .resource_mut::<Navigation>()
                .open_tab(Screen::Rankings, tab);
            app.update();
            let text = texts(&mut app);
            for c in &world.countries {
                assert!(text.contains(&c.name), "tab {tab} is missing {}", c.name);
            }
            assert!(text.contains("(you)"));
            assert!(!text.contains("GDP /"), "tab {tab} shows a GDP figure");
        }
        // Tab 4 ranks GDP from goods production, measured from recorded months.
        {
            let mut game = app.world_mut().resource_mut::<Game>();
            game.sim.advance(60);
            game.revision += 1;
        }
        app.world_mut()
            .resource_mut::<Navigation>()
            .open_tab(Screen::Rankings, 4);
        app.update();
        let text = texts(&mut app);
        assert!(text.contains("GDP / person"), "{text}");
        assert!(text.contains("Developed") || text.contains("Developing"));
        for c in &world.countries {
            assert!(text.contains(&c.name), "GDP tab is missing {}", c.name);
        }
        // Tab 5 offers every nation and continent as a chart line.
        app.init_resource::<Assets<Image>>();
        app.world_mut()
            .resource_mut::<Navigation>()
            .open_tab(Screen::Rankings, 5);
        app.update();
        let text = texts(&mut app);
        for name in ["World", "Africa", "Europe", "Oceania"] {
            assert!(text.contains(name), "graphs miss {name}");
        }
        for c in &world.countries {
            assert!(text.contains(&c.name), "graphs miss {}", c.name);
        }
    }
}
