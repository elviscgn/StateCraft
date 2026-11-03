use crate::{
    camera::{WorldCamera, map_point, over_ui},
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
use statecraft_sim::{Build, Good, Industry};

pub(crate) const INK: Color = Color::srgb(0.88, 0.90, 0.86);
pub(crate) const MUTED: Color = Color::srgb(0.54, 0.65, 0.66);
pub(crate) const ACCENT: Color = Color::srgb(0.88, 0.73, 0.46);
pub(crate) const PANEL: Color = Color::srgba(0.055, 0.095, 0.12, 0.97);
pub(crate) const LINE: Color = Color::srgb(0.18, 0.29, 0.31);

#[derive(Component, Clone, Copy)]
pub enum Field {
    Calendar,
    Pause,
    ProvinceTitle,
    ProvinceInfo,
    Industry(Industry),
    Project,
    Nation,
    Market(Good),
    Stocks,
    Finances,
    Border,
    Build(Build),
    Notice,
    Performance,
    Fps,
    Lead,
    View,
    BuildTitle,
}
#[derive(Component)]
pub struct ClickAction(pub Action);
#[derive(Component)]
pub struct Available(bool);
#[derive(Component)]
pub struct MapLabel(u16);
#[derive(Component)]
pub struct WorldControls;
#[derive(Component)]
pub struct DetailPanel;
#[derive(Component)]
pub struct ProvincePanel;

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
    parent
        .spawn((
            Button,
            Hovered::default(),
            ClickAction(action),
            Available(true),
            Node {
                width,
                height: px(34),
                flex_shrink: 0.0,
                padding: UiRect::horizontal(px(10)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.10, 0.18, 0.21)),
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
fn side_node(left: bool) -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: px(88),
        bottom: px(156),
        left: if left { px(16) } else { Val::Auto },
        right: if left { Val::Auto } else { px(16) },
        width: px(if left { 246 } else { 246 }),
        padding: UiRect::all(px(16)),
        flex_direction: FlexDirection::Column,
        row_gap: px(7),
        border: UiRect::all(px(1)),
        border_radius: BorderRadius::all(px(4)),
        ..default()
    }
}

pub fn setup(mut commands: Commands, game: Res<Game>, mut fonts: ResMut<Assets<Font>>) {
    fonts
        .insert(
            bevy::asset::AssetId::default(),
            Font::from_bytes(
                include_bytes!("../../../assets/fonts/work-sans-variable.ttf").to_vec(),
            ),
        )
        .expect("default font asset ID is valid");
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                left: px(0),
                right: px(0),
                height: px(72),
                padding: UiRect {
                    left: px(68),
                    right: px(18),
                    top: px(12),
                    bottom: px(12),
                },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(22),
                ..default()
            },
            BackgroundColor(PANEL),
        ))
        .with_children(|bar| {
            bar.spawn(Node {
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|brand| {
                label(brand, "StateCraft", 24.0, INK);
                label(brand, "ECONOMY & POWER", 9.0, MUTED);
            });
            bar.spawn(Node {
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|title| {
                label(title, "Earth · Fictional nations", 14.0, ACCENT);
                label(title, "An offline world", 11.0, MUTED);
            });
            dynamic(bar, Field::Calendar, 15.0, INK);
            bar.spawn(Node {
                column_gap: px(5),
                ..default()
            })
            .with_children(|controls| {
                button(controls, "Begin", Action::Pause, px(82), Some(Field::Pause));
                button(controls, "1x", Action::Speed(1), px(43), None);
                button(controls, "4x", Action::Speed(4), px(43), None);
                button(controls, "12x", Action::Speed(12), px(48), None);
                button(controls, "+ Day", Action::Step, px(64), None);
                button(controls, "Save", Action::Save, px(56), None);
                button(controls, "Load", Action::Load, px(56), None);
                button(controls, "Theme", Action::Theme, px(58), None);
                button(controls, "Menu", Action::Menu, px(54), None);
            });
        });
    commands.spawn((side_node(true),BackgroundColor(PANEL),BorderColor::all(LINE),ProvincePanel)).with_children(|panel| {
        label(panel,"SELECTED TERRITORY",11.0,ACCENT);
        dynamic(panel,Field::ProvinceTitle,22.0,INK);
        dynamic(panel,Field::ProvinceInfo,12.0,MUTED);
        panel.spawn((Node{flex_direction:FlexDirection::Column,row_gap:px(7),..default()},DetailPanel)).with_children(|panel|{
        rule(panel);
        label(panel,"PRODUCTION  /  TODAY",11.0,ACCENT);
        for i in Industry::ALL {dynamic(panel,Field::Industry(i),13.0,INK);}
        dynamic(panel,Field::Project,12.0,ACCENT);

        rule(panel);
        label(panel,"NATIONAL ACCOUNTS",11.0,ACCENT);
        dynamic(panel,Field::Nation,13.0,INK);
        panel.spawn(Node{flex_grow:1.0,..default()});
        });
        panel.spawn((Node{flex_direction:FlexDirection::Column,row_gap:px(7),..default()},WorldControls)).with_children(|panel|{
        button(panel,"Lead selected nation  [B]",Action::Lead,percent(100),Some(Field::Lead));
        button(panel,"Focus nation  [H]",Action::Focus,percent(100),None);
        });
        button(panel,"Enter construction  [Enter]",Action::View,percent(100),Some(Field::View));
        label(panel,"Click territory · Tab cycles nations\nH focus · B lead selected nation\nWASD pan · Q/E orbit · Wheel zoom",11.0,MUTED);
    });
    commands
        .spawn((
            side_node(false),
            DetailPanel,
            BackgroundColor(PANEL),
            BorderColor::all(LINE),
        ))
        .with_children(|panel| {
            label(panel, "GLOBAL MARKET", 11.0, ACCENT);
            label(panel, "The price of dependence", 20.0, INK);
            label(panel, "Credits / tonne · Orders / day", 11.0, MUTED);
            for g in Good::ALL {
                dynamic(panel, Field::Market(g), 13.0, INK);
                rule(panel);
            }
            label(panel, "YOUR NATIONAL STOCKPILES", 11.0, ACCENT);
            dynamic(panel, Field::Stocks, 13.0, INK);
            dynamic(panel, Field::Finances, 12.0, MUTED);
            button(
                panel,
                "Borders open",
                Action::Trade,
                percent(100),
                Some(Field::Border),
            );
            label(
                panel,
                "Closing borders stops new trade.\nGoods already contracted still arrive.",
                11.0,
                MUTED,
            );
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                right: px(16),
                bottom: px(28),
                height: px(116),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(LINE),
            DetailPanel,
        ))
        .with_children(|footer| {
            dynamic(footer, Field::BuildTitle, 12.0, ACCENT);
            footer
                .spawn(Node {
                    width: percent(100),
                    column_gap: px(8),
                    ..default()
                })
                .with_children(|row| {
                    for build in Build::ALL {
                        button(
                            row,
                            build.name(),
                            Action::Build(build),
                            percent(100.0 / 6.0 - 0.7),
                            Some(Field::Build(build)),
                        );
                    }
                });
            dynamic(footer, Field::Notice, 12.0, INK);
        });
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(24),
            right: px(24),
            bottom: px(5),
            ..default()
        },
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(10.0),
            ..default()
        },
        TextColor(MUTED),
        Field::Performance,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(20),
            bottom: px(32),
            padding: UiRect::axes(px(12), px(6)),
            ..default()
        },
        BackgroundColor(PANEL),
        Text::new("FPS warming up"),
        TextFont {
            font_size: FontSize::Px(15.),
            ..default()
        },
        TextColor(INK),
        Field::Fps,
    ));
    // Labels project the economic map positions; they do not become simulation entities.
    let labels: Vec<u16> = if crate::earth::enabled(&game.sim.world) {
        (0..game.sim.world.countries.len())
            .map(|i| 0x8000 | i as u16)
            .collect()
    } else {
        game.sim.world.provinces.iter().map(|p| p.id.0).collect()
    };
    for id in labels {
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: px(136),
                ..default()
            },
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(11.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(if id & 0x8000 != 0 {
                Color::srgb_u8(32, 50, 56)
            } else {
                INK
            }),
            TextShadow {
                offset: Vec2::splat(1.0),
                color: if id & 0x8000 != 0 {
                    Color::srgba(0.95, 0.95, 0.90, 0.7)
                } else {
                    Color::srgba(0.0, 0.0, 0.0, 0.55)
                },
            },
            MapLabel(id),
        ));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn refresh(
    game: Res<Game>,
    brand: Res<crate::branding::BrandState>,
    clock: Res<GameClock>,
    telemetry: Res<Telemetry>,
    time: Res<Time<Real>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut text: Query<(&Field, &mut Text), Without<MapLabel>>,
    mut labels: Query<(&MapLabel, &mut Node, &mut Text, &mut TextFont), Without<Field>>,
    mut buttons: Query<(&ClickAction, &mut Available)>,
    mut last: Local<(u64, f64, bool, u8)>,
    rig: Res<crate::camera::Rig>,
    mut panels: Query<&mut Node, (With<DetailPanel>, Without<MapLabel>, Without<ProvincePanel>)>,
    mut inspector: Query<&mut Node, (With<ProvincePanel>, Without<MapLabel>, Without<DetailPanel>)>,
    mut label_cache: Local<Option<(Mat4, bool, bool, u64, u64, Vec2)>>,
    mut world_controls: Query<
        &mut Node,
        (
            With<WorldControls>,
            Without<MapLabel>,
            Without<DetailPanel>,
            Without<ProvincePanel>,
        ),
    >,
) {
    let world = &game.sim.world;
    let player_id = world.player();
    for mut node in &mut world_controls {
        let display = if game.detail {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
    }
    for mut node in &mut panels {
        let display = if game.detail {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for mut node in &mut inspector {
        let bottom = if game.detail { px(156) } else { Val::Auto };
        if node.bottom != bottom {
            node.bottom = bottom;
        }
    }
    let p = &world.provinces[game.selected.0 as usize];
    let c = &world.countries[p.owner.0 as usize];
    let player = &world.countries[player_id.0 as usize];
    // Project labels each frame while the camera moves; economic text is published at 4 Hz.
    let label_state = (
        camera.1.to_matrix(),
        rig.distance > 44.,
        game.detail,
        game.scene_revision,
        world.provinces.iter().fold(0_u64, |v, p| {
            v.wrapping_mul(31).wrapping_add(u64::from(p.owner.0))
        }),
        Vec2::new(window.width(), window.height()),
    );
    if label_cache.as_ref() != Some(&label_state) {
        *label_cache = Some(label_state);
        let mut occupied = Vec::<Rect>::new();
        for priority in [true, false] {
            for (label, mut node, mut text, mut font) in &mut labels {
                let earth = label.0 & 0x8000 != 0;
                let selected = if earth {
                    label.0 & 0x7fff == p.owner.0
                } else {
                    label.0 == p.id.0
                };
                if selected != priority {
                    continue;
                }
                let province = if earth {
                    world
                        .provinces
                        .iter()
                        .find(|p| p.owner.0 == label.0 & 0x7fff)
                } else {
                    world.provinces.get(label.0 as usize)
                };
                let Some(province) = province else {
                    node.display = Display::None;
                    continue;
                };
                if game.detail {
                    node.display = Display::None;
                    continue;
                }
                let far = earth || rig.distance > 44.;
                let size = FontSize::Px(if earth {
                    12.
                } else if far {
                    18.
                } else {
                    12.
                });
                if font.font_size != size {
                    font.font_size = size;
                }
                if !earth
                    && far
                    && world
                        .provinces
                        .iter()
                        .find(|p| p.owner == province.owner)
                        .is_some_and(|p| p.id != province.id)
                {
                    node.display = Display::None;
                    continue;
                }
                let mut position = map_point(province.center);
                if earth && let Some(p) = crate::earth::country_label(world, province.owner.0) {
                    position.x = p.x;
                    position.z = p.y;
                }
                position.y =
                    crate::landscape::height(world, Vec2::new(position.x, position.z)) + 0.35;
                position.z += 0.55;
                if let Ok(screen) = camera.0.world_to_viewport(camera.1, position) {
                    if earth {
                        let width = (world.countries[province.owner.0 as usize].name.len() as f32
                            * 7.2
                            + 8.)
                            .min(132.);
                        let rect =
                            Rect::from_center_size(screen + Vec2::Y * 8., Vec2::new(width, 18.));
                        if !selected
                            && occupied.iter().any(|r| {
                                r.min.x < rect.max.x
                                    && r.max.x > rect.min.x
                                    && r.min.y < rect.max.y
                                    && r.max.y > rect.min.y
                            })
                        {
                            node.display = Display::None;
                            continue;
                        }
                        occupied.push(rect);
                    }
                    node.display = if over_ui(screen, &window) {
                        Display::None
                    } else {
                        Display::Flex
                    };
                    node.left = px(screen.x - 68.0);
                    node.top = px(screen.y);
                    let title = if earth {
                        world.countries[province.owner.0 as usize]
                            .name
                            .to_uppercase()
                    } else if far {
                        world.countries[province.owner.0 as usize]
                            .name
                            .to_uppercase()
                            .chars()
                            .map(|c| c.to_string())
                            .collect::<Vec<_>>()
                            .join("  ")
                    } else {
                        province.name.to_uppercase()
                    };
                    if text.0 != title {
                        text.0 = title;
                    }
                } else {
                    node.display = Display::None;
                }
            }
        }
    }
    let now = time.elapsed_secs_f64();
    if last.0 == game.revision
        && now - last.1 < 0.25
        && last.2 == clock.paused
        && last.3 == clock.speed
    {
        return;
    }
    *last = (game.revision, now, clock.paused, clock.speed);
    let population = world.population(p.owner);
    let settlement_population: u32 = world
        .settlements
        .iter()
        .filter(|s| s.province == p.id)
        .map(|s| s.population)
        .sum();
    for (field, mut text) in &mut text {
        let value = match *field {
            Field::Calendar => format!(
                "DAY {:04}  /  {}\n{}",
                world.day,
                if clock.paused { "PAUSED" } else { "RUNNING" },
                if clock.paused {
                    "Space to resume".into()
                } else {
                    format!("{} days / second", clock.speed * 2)
                }
            ),
            Field::Pause => {
                if clock.paused {
                    "Begin".into()
                } else {
                    "Pause".into()
                }
            }
            Field::ProvinceTitle => p.name.clone(),
            Field::ProvinceInfo => format!(
                "{}  /  {}\n{} people · {} workers\nElectricity  {} / {} MWh\n{}",
                c.name,
                if p.owner == player_id {
                    "Your territory"
                } else {
                    "Independent nation"
                },
                settlement_population,
                p.workers_used,
                p.energy_used,
                p.energy,
                if p.fertile {
                    "Fertile farmland"
                } else {
                    "Mineral country"
                }
            ),
            Field::Industry(i) => {
                let r = i.recipe();
                let level = p.industries[i.index()];
                if level == 0 {
                    format!("{}  —", r.name)
                } else {
                    format!(
                        "{}  ·  Lv {}  ·  {} t\n{}",
                        r.name,
                        level,
                        p.last_batches[i.index()] * r.output_amount,
                        p.status[i.index()]
                    )
                }
            }
            Field::Project => match &p.construction {
                Some(job) => format!(
                    "BUILDING {} · {} days left",
                    job.build.name(),
                    job.days_left
                ),
                None => "No project under construction".into(),
            },
            Field::Nation => format!(
                "{} · {} people\nTreasury  {} cr\nEnterprise  {} cr\nHouseholds  {} cr\nFood served  {} / {} t\nBudget  {:+} cr / day\nTax {} · Support {} cr",
                c.name,
                population,
                c.treasury,
                c.industry_cash,
                c.household_cash,
                c.report.household_consumed[Good::Food.index()],
                world.household_demand(c.id)[Good::Food.index()],
                c.report.tax - c.report.public_transfers,
                c.report.tax,
                c.report.public_transfers
            ),
            Field::Market(g) => {
                let gi = g.index();
                format!(
                    "{}    {} cr/t\nOffer {} · Want {} · Sold {}",
                    g.name(),
                    world.market.prices[gi],
                    world.market.supply[gi],
                    world.market.demand[gi],
                    world.market.traded[gi]
                )
            }
            Field::Stocks => format!(
                "Grain {} t  ·  Food {} t\nIron {} t  ·  Steel {} t  ·  Tools {} t",
                player.stock[0], player.stock[1], player.stock[2], player.stock[3], player.stock[4]
            ),
            Field::Finances => format!(
                "Trade  +{} / -{} cr today\nCargo in transit  {} shipments",
                player.report.exports,
                player.report.imports,
                world.shipments.len()
            ),
            Field::Border => format!(
                "Borders {}  [O]",
                if player.trade_open { "open" } else { "closed" }
            ),
            Field::Build(build) => match world.build_quote(player_id, p.id, build) {
                Ok(price) => format!("{} · {} cr", build.name(), price),
                Err(_) => build.name().into(),
            },
            Field::BuildTitle => format!(
                "COMMISSION IN {}  /  5 DAYS  /  {}",
                p.name.to_uppercase(),
                if p.owner != player_id {
                    "Foreign territory"
                } else if p.construction.is_some() {
                    "One project at a time"
                } else {
                    "Materials: 6 t steel + 2 t tools (farm: 2 t tools)"
                }
            ),
            Field::Notice => game.notice.clone(),
            Field::Lead => {
                if p.owner == player_id {
                    format!("Leading {}", c.name)
                } else {
                    format!("Lead {}  [B]", c.name)
                }
            }
            Field::Fps => format!(
                "{:.0} FPS  ·  {:.1} ms  ·  {}",
                telemetry.fps,
                if telemetry.fps > 0. {
                    1000. / telemetry.fps
                } else {
                    0.
                },
                if rig.unlimited {
                    "UNCAPPED [F10]"
                } else if clock.paused {
                    "VSYNC / ADAPTIVE"
                } else {
                    "VSYNC [F10]"
                }
            ),
            Field::Performance if !brand.diagnostics => "Click territory · Tab nations · H focus · B lead · Enter construction · P map · F8 theme · F1 menu · F3 diagnostics".into(),
            Field::Performance => format!(
                "P: AUTO / POLITICAL / GEOGRAPHY   ·   WASD PAN   ·   Q/E ORBIT   ·   WHEEL ZOOM   ·   ENTER CONSTRUCTION   ·   F5 / F9 CHECKPOINT       {:.0} FPS  |  SIM {:.3} ms  (peak {:.3})  |  {} countries / {} provinces  |  delayed ticks {}",
                telemetry.fps,
                game.sim.timings.total.as_secs_f64() * 1000.0,
                telemetry.max_tick.max(game.sim.timings.total).as_secs_f64() * 1000.0,
                world.countries.len(),
                world.provinces.len(),
                clock.slow_frames
            ),
            Field::View => {
                if game.detail {
                    "World map  [Enter]".into()
                } else {
                    "Settlement view  [Enter]".into()
                }
            }
        };
        if text.0 != value {
            text.0 = value;
        }
    }
    for (action, mut available) in &mut buttons {
        available.0 = match action.0 {
            Action::Build(build) => world.build_quote(player_id, p.id, build).is_ok(),
            _ => true,
        };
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

pub fn button_colors(
    brand: Res<crate::branding::BrandState>,
    mut buttons: Query<(
        &Hovered,
        Has<Pressed>,
        &Available,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let p = brand.palette();
    for (hovered, pressed, available, mut color, mut border) in &mut buttons {
        let (background, outline) = if !available.0 {
            (p.disabled, p.line)
        } else if pressed {
            (p.pressed, p.accent)
        } else if hovered.get() {
            (p.hover, p.accent)
        } else {
            (p.button, p.line)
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
