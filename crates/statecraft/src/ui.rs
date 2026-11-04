use crate::{
    navigation::{Navigation, Screen},
    runtime::*,
};
use bevy::{
    picking::hover::Hovered,
    prelude::*,
    text::FontSize,
    ui::Pressed,
    ui_widgets::{Activate, Button, observe},
    window::PrimaryWindow,
};
use statecraft_sim::Good;
pub(crate) const INK: Color = Color::srgb_u8(240, 237, 230);
pub(crate) const MUTED: Color = Color::srgb_u8(185, 180, 170);
pub(crate) const ACCENT: Color = Color::srgb_u8(221, 166, 63);
pub(crate) const PANEL: Color = Color::srgba(0.094, 0.094, 0.086, 0.99);
pub(crate) const LINE: Color = Color::srgb_u8(49, 48, 44);
#[derive(Component, Clone, Copy)]
pub enum Field {
    Nation,
    Treasury,
    Net,
    People,
    Calendar,
    Pause,
    Province,
    Scene,
    PanelTitle,
    Notice,
}
#[derive(Component)]
pub struct ClickAction(pub Action);
#[derive(Component)]
pub struct Available(bool);
#[derive(Component)]
pub struct PanelFrame;
#[derive(Component)]
pub struct Catalogue;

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
                ..default()
            },
            TextColor(color),
        ))
        .id()
}
fn dynamic(parent: &mut ChildSpawnerCommands, field: Field, size: f32, color: Color) {
    parent.spawn((
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        field,
    ));
}
fn rule(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node {
            width: percent(100),
            height: px(1),
            margin: UiRect::vertical(px(3)),
            ..default()
        },
        BackgroundColor(LINE),
    ));
}
pub(crate) fn button(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    action: Action,
    width: Val,
    field: Option<Field>,
) {
    let rail = matches!(width, Val::Percent(v) if v == 100.)
        && matches!(
            action,
            Action::Panel(_) | Action::Catalogue(_) | Action::View
        );
    parent
        .spawn((
            Button,
            Hovered::default(),
            ClickAction(action),
            Available(true),
            Node {
                width,
                height: px(if rail { 36. } else { 32. }),
                flex_shrink: 0.0,
                padding: UiRect::horizontal(px(10)),
                justify_content: if rail {
                    JustifyContent::FlexStart
                } else {
                    JustifyContent::Center
                },
                align_items: AlignItems::Center,
                border: if rail {
                    UiRect::left(px(3))
                } else {
                    UiRect::all(px(1))
                },
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(33, 32, 29)),
            BorderColor::all(LINE),
            observe(move |_: On<Activate>, mut intents: ResMut<Intents>| {
                intents.0.push(action);
            }),
        ))
        .with_children(|child| {
            let entity = label(child, title, 13.0, INK);
            if let Some(field) = field {
                child.commands().entity(entity).insert(field);
            }
        });
}

fn column(parent: &mut ChildSpawnerCommands, title: &str, field: Field) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(1),
            ..default()
        })
        .with_children(|p| {
            label(p, title, 11., MUTED);
            dynamic(p, field, 14., INK);
        });
}
pub fn setup(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    fonts
        .insert(
            bevy::asset::AssetId::default(),
            Font::from_bytes(
                include_bytes!("../../../assets/fonts/work-sans-variable.ttf").to_vec(),
            ),
        )
        .expect("embedded font");
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                height: px(56),
                padding: UiRect::axes(px(16), px(8)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(14),
                ..default()
            },
            BackgroundColor(PANEL),
            GlobalZIndex(10),
        ))
        .with_children(|bar| {
            bar.spawn(Node {
                width: px(160),
                padding: UiRect::left(px(44)),
                ..default()
            })
            .with_children(|b| {
                label(b, "StateCraft", 19., INK);
            });
            column(bar, "Your nation", Field::Nation);
            column(bar, "Treasury", Field::Treasury);
            column(bar, "Net per day", Field::Net);
            column(bar, "People", Field::People);
            bar.spawn(Node {
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|p| {
                label(p, "Research  /  Stability", 11., MUTED);
                label(p, "—    /    —", 14., MUTED);
            });
            column(bar, "Calendar", Field::Calendar);
            bar.spawn(Node {
                column_gap: px(3),
                ..default()
            })
            .with_children(|p| {
                button(p, "Play", Action::Pause, px(54), Some(Field::Pause));
                for (text, speed) in [("1×", 1), ("4×", 4), ("12×", 12)] {
                    button(p, text, Action::Speed(speed), px(38), None);
                }
                button(p, "Menu", Action::Menu, px(54), None);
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
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                border: UiRect::right(px(1)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(LINE),
            GlobalZIndex(10),
        ))
        .with_children(|rail| {
            button(
                rail,
                "Ground  |  World",
                Action::View,
                percent(100),
                Some(Field::Scene),
            );
            label(rail, "Build", 12., MUTED);
            for (i, title) in ["Industry", "Logistics", "Energy"].iter().enumerate() {
                button(rail, title, Action::Catalogue(i as u8), percent(100), None);
            }
            for (i, screen) in Screen::ALL.into_iter().enumerate() {
                if i == 0 {
                    dynamic(rail, Field::Nation, 11., MUTED);
                }
                if i == 5 {
                    label(rail, "Abroad", 12., MUTED);
                }
                if i == 7 {
                    label(rail, "Progress", 12., MUTED);
                }
                button(
                    rail,
                    screen.title(),
                    Action::Panel(screen),
                    percent(100),
                    None,
                );
            }
            rail.spawn(Node {
                flex_grow: 1.,
                ..default()
            });
            label(rail, "G scene   ·   H peek\nAlt+1–9 panels", 10., MUTED);
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: percent(48),
                top: px(72),
                height: px(42),
                padding: UiRect::all(px(4)),
                column_gap: px(8),
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(PANEL),
            GlobalZIndex(2),
        ))
        .with_children(|p| {
            button(p, "‹", Action::NextProvince(-1), px(32), None);
            dynamic(p, Field::Province, 13., INK);
            button(p, "›", Action::NextProvince(1), px(32), None);
            button(p, "All provinces  [A]", Action::Home, px(142), None);
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(176),
                top: px(56),
                bottom: px(0),
                width: px(860),
                padding: UiRect::all(px(24)),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                border: UiRect::right(px(1)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(LINE),
            GlobalZIndex(5),
            PanelFrame,
        ))
        .with_children(|p| {
            p.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                r.spawn(Node {
                    flex_grow: 1.,
                    ..default()
                })
                .with_children(|title| dynamic(title, Field::PanelTitle, 20., INK));
                button(r, "‹", Action::BackPanel, px(32), None);
                button(r, "H", Action::Peek, px(32), None);
                button(r, "×", Action::ClosePanel, px(32), None);
            });
            label(p, "National management", 12., MUTED);
            rule(p);
            p.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(16),
                    ..default()
                },
                Workspace,
            ));
            p.spawn(Node {
                flex_grow: 1.,
                ..default()
            });
            p.spawn(Node {
                column_gap: px(8),
                ..default()
            })
            .with_children(|r| {
                button(r, "Country", Action::Panel(Screen::Country), px(100), None);
                button(r, "Economy", Action::Panel(Screen::Economy), px(100), None);
                button(
                    r,
                    "Provinces",
                    Action::Panel(Screen::Provinces),
                    px(100),
                    None,
                );
            });
            label(
                p,
                "Panels keep your scene and camera. H to peek · Esc to close",
                12.,
                MUTED,
            );
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(20),
                left: percent(42),
                height: px(40),
                padding: UiRect::all(px(4)),
                column_gap: px(8),
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(PANEL),
            GlobalZIndex(6),
        ))
        .with_children(|p| {
            label(p, "Build on the ground", 12., MUTED);
            for (i, t) in ["Industry", "Logistics", "Energy"].into_iter().enumerate() {
                button(p, t, Action::Catalogue(i as u8), px(90), None);
            }
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(70),
                left: px(200),
                right: px(24),
                height: px(114),
                padding: UiRect::all(px(18)),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                ..default()
            },
            BackgroundColor(PANEL),
            GlobalZIndex(6),
            Catalogue,
        ))
        .with_children(|p| {
            label(p, "Construction · next milestone", 18., ACCENT);
            label(
                p,
                "Freeform facility placement and point-by-point routes will appear here.",
                13.,
                MUTED,
            );
            button(p, "Close catalogue", Action::ClosePanel, px(160), None);
        });
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(196),
            bottom: px(3),
            ..default()
        },
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(10.),
            ..default()
        },
        TextColor(MUTED),
        Field::Notice,
    ));
}
#[allow(clippy::too_many_arguments)]
pub fn refresh(
    game: Res<Game>,
    clock: Res<GameClock>,
    nav: Res<Navigation>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut fields: Query<(&Field, &mut Text)>,
    mut panels: Query<&mut Node, (With<PanelFrame>, Without<Catalogue>)>,
    mut catalogues: Query<&mut Node, (With<Catalogue>, Without<PanelFrame>)>,
) {
    let w = &game.sim.world;
    let c = &w.countries[w.player().0 as usize];
    let currency = &c.currency;
    for mut panel in &mut panels {
        panel.display = if nav.screen.is_some() && !nav.peek {
            Display::Flex
        } else {
            Display::None
        };
        panel.width = px((window.width() - 176. - 340.).min(880.));
    }
    for mut node in &mut catalogues {
        node.display = if nav.catalogue.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    for (field, mut text) in &mut fields {
        let value = match field {
            Field::Nation => c.name.clone(),
            Field::Treasury => format!("{} {currency}", c.treasury),
            Field::Net => format!("{:+} {currency}", c.report.tax - c.report.public_transfers),
            Field::People => w.population(c.id).to_string(),
            Field::Calendar => format!("Day {:04}", w.day),
            Field::Pause => if clock.paused { "▶" } else { "Ⅱ" }.into(),
            Field::Province => w.provinces[game.selected.0 as usize].name.clone(),
            Field::Scene => if game.detail {
                "Ground   ·   World"
            } else {
                "Ground   ·   World ◦"
            }
            .into(),
            Field::Notice => game.notice.clone(),
            Field::PanelTitle => nav.screen.map_or("", Screen::title).into(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}
pub fn label_buttons(
    mut buttons: Query<(&Children, &mut bevy::a11y::AccessibilityNode), With<Button>>,
    text: Query<&Text>,
) {
    for (children, mut accessible) in &mut buttons {
        if let Some(child) = children.first()
            && let Ok(label) = text.get(*child)
            && accessible.label() != Some(label.0.as_str())
        {
            accessible.set_label(label.0.clone());
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn button_colors(
    brand: Res<crate::branding::BrandState>,
    nav: Res<Navigation>,
    mut buttons: Query<(
        &ClickAction,
        &Hovered,
        Has<Pressed>,
        &Available,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let p = brand.palette();
    for (action, hovered, pressed, available, mut color, mut border) in &mut buttons {
        let selected = matches!(action.0, Action::Panel(screen) if nav.screen == Some(screen))
            || matches!(action.0, Action::Catalogue(tab) if nav.catalogue == Some(tab));
        let rail = matches!(
            action.0,
            Action::Panel(_) | Action::Catalogue(_) | Action::View
        );
        let (background, outline) = if selected {
            (p.pressed, p.accent)
        } else if !available.0 {
            (p.disabled, p.line)
        } else if pressed {
            (p.pressed, p.accent)
        } else if hovered.get() {
            (p.hover, p.accent)
        } else {
            if rail {
                (Color::NONE, Color::NONE)
            } else {
                (p.button, p.line)
            }
        };
        if color.0 != background {
            color.0 = background;
        }
        let wanted = BorderColor::all(outline);
        if *border != wanted {
            *border = wanted;
        }
    }
}

#[derive(Component)]
pub struct SceneLabel(u16);
pub fn setup_labels(mut commands: Commands, game: Res<Game>) {
    for p in &game.sim.world.provinces {
        commands.spawn((
            SceneLabel(p.id.0),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            Text::new(&p.name),
            TextFont {
                font_size: FontSize::Px(12.),
                ..default()
            },
            TextColor(INK),
            TextShadow {
                offset: Vec2::ONE,
                color: Color::BLACK,
            },
        ));
    }
}
pub fn refresh_labels(
    game: Res<Game>,
    nav: Res<Navigation>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::camera::WorldCamera>>,
    mut labels: Query<(&SceneLabel, &mut Node, &mut Text)>,
) {
    let w = &game.sim.world;
    for (label, mut node, mut text) in &mut labels {
        let Some(p) = w.provinces.get(label.0 as usize) else {
            node.display = Display::None;
            continue;
        };
        let at = if game.detail {
            if p.owner != w.player() {
                node.display = Display::None;
                continue;
            }
            text.0 = p.name.clone();
            crate::camera::ground_position(w, p.id) + Vec3::Z * 2.
        } else {
            if w.provinces
                .iter()
                .find(|q| q.owner == p.owner)
                .is_some_and(|q| q.id != p.id)
            {
                node.display = Display::None;
                continue;
            }
            text.0 = w.countries[p.owner.0 as usize].name.clone();
            let at = crate::earth::country_label(w, p.owner.0)
                .unwrap_or(Vec2::from_array(p.center.map(|v| v as f32 / 100.)));
            Vec3::new(at.x, crate::landscape::height(w, at) + 0.1, at.y)
        };
        if let Ok(screen) = camera.0.world_to_viewport(camera.1, at) {
            node.display = if nav.covers(screen, Vec2::new(window.width(), window.height())) {
                Display::None
            } else {
                Display::Flex
            };
            node.left = px(screen.x);
            node.top = px(screen.y);
        } else {
            node.display = Display::None;
        }
    }
}

#[derive(Component)]
pub struct Workspace;
fn metric(parent: &mut ChildSpawnerCommands, title: &str, value: String) {
    parent
        .spawn((
            Node {
                flex_grow: 1.,
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::right(px(1)),
                ..default()
            },
            BorderColor::all(LINE),
        ))
        .with_children(|p| {
            label(p, title, 12., MUTED);
            label(p, value, 20., INK);
        });
}
fn card(parent: &mut ChildSpawnerCommands, title: &str, detail: String) {
    parent
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::all(px(16)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(32, 31, 28)),
            BorderColor::all(LINE),
        ))
        .with_children(|p| {
            label(p, title, 14., INK);
            label(p, detail, 13., MUTED);
        });
}
pub fn workspace(
    mut commands: Commands,
    game: Res<Game>,
    nav: Res<Navigation>,
    roots: Query<Entity, With<Workspace>>,
    mut last: Local<Option<(u64, Option<Screen>)>>,
) {
    let key = (game.revision, nav.screen);
    if last.as_ref() == Some(&key) {
        return;
    }
    *last = Some(key);
    let w = &game.sim.world;
    let c = &w.countries[w.player().0 as usize];
    let unit = &c.currency;
    for root in &roots {
        commands.entity(root).despawn_children().with_children(|body| {
            body.spawn((Node{width:percent(100),border:UiRect::all(px(1)),border_radius:BorderRadius::all(px(4)),..default()},BackgroundColor(Color::srgb_u8(32,31,28)),BorderColor::all(LINE))).with_children(|row| {
                metric(row,"Treasury",format!("{} {unit}",c.treasury));
                metric(row,"People",w.population(c.id).to_string());
                metric(row,"Tax / day",format!("{} {unit}",c.report.tax));
                metric(row,"Exports / day",format!("{} {unit}",c.report.exports));
            });
            body.spawn(Node{width:percent(100),column_gap:px(20),..default()}).with_children(|columns| {
                columns.spawn(Node{width:percent(52),flex_direction:FlexDirection::Column,row_gap:px(12),..default()}).with_children(|left| {
                    label(left,"National accounts",14.,INK);
                    card(left,"Public budget",format!("Tax receipts: {} {unit} / day\nPublic transfers: {} {unit} / day",c.report.tax,c.report.public_transfers));
                    card(left,"Households and industry",format!("Household savings: {} {unit}\nEnterprise cash: {} {unit}",c.household_cash,c.industry_cash));
                    card(left,"Food access",format!("{} people with unmet food needs",c.report.unmet_food));
                });
                columns.spawn(Node{flex_grow:1.,flex_direction:FlexDirection::Column,row_gap:px(12),..default()}).with_children(|right| {
                    label(right,"Your provinces",14.,INK);
                    for p in w.provinces.iter().filter(|p|p.owner==c.id).take(5) {
                        card(right,&p.name,format!("{} installed works · {} workers used",p.industries.iter().map(|v|u32::from(*v)).sum::<u32>(),p.workers_used));
                    }
                    label(right,"National stockpiles",14.,INK);
                    for good in Good::ALL {label(right,format!("{}     {} t",good.name(),c.stock[good.index()]),13.,MUTED);}
                });
            });
        });
    }
}
