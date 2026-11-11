//! StateCraft identity and presentation preferences. Economic state is untouched.
use crate::{
    runtime::{Action, Intents, Options},
    ui,
};
use bevy::{
    prelude::*,
    text::{FontSize, FontWeight},
    ui_widgets::Button,
};
#[derive(Resource, Default)]
pub struct BrandState {
    pub open: bool,
    pub credits: bool,
    pub dark: bool,
    pub diagnostics: bool,
}
#[derive(Resource)]
pub struct Logos {
    pub light: Handle<Image>,
    pub dark: Handle<Image>,
}
#[derive(Component)]
pub struct BrandLogo;
#[derive(Component)]
pub struct MenuScreen;
#[derive(Component)]
pub struct Credits;
#[derive(Component)]
pub struct LoadingText;
#[derive(Clone, Copy)]
pub struct Palette {
    pub ink: Color,
    pub muted: Color,
    pub accent: Color,
    pub panel: Color,
    pub line: Color,
    pub button: Color,
    pub hover: Color,
    pub pressed: Color,
    pub disabled: Color,
}
impl BrandState {
    pub fn palette(&self) -> Palette {
        if self.dark {
            Palette {
                ink: Color::srgb_u8(240, 237, 230),
                muted: Color::srgb_u8(143, 139, 128),
                accent: Color::srgb_u8(221, 166, 63),
                panel: Color::srgb_u8(24, 24, 22),
                line: Color::srgb_u8(49, 48, 44),
                button: Color::srgb_u8(33, 32, 29),
                hover: Color::srgb_u8(48, 46, 40),
                pressed: Color::srgb_u8(68, 56, 31),
                disabled: Color::srgb_u8(28, 28, 26),
            }
        } else {
            Palette {
                ink: Color::srgb_u8(27, 42, 49),
                muted: Color::srgb_u8(94, 111, 116),
                accent: Color::srgb_u8(167, 111, 26),
                panel: Color::srgba(0.975, 0.972, 0.955, 0.98),
                line: Color::srgb_u8(204, 211, 208),
                button: Color::srgb_u8(240, 239, 230),
                hover: Color::srgb_u8(232, 223, 200),
                pressed: Color::srgb_u8(220, 202, 158),
                disabled: Color::srgb_u8(226, 228, 222),
            }
        }
    }
}
fn load(bytes: &[u8], images: &mut Assets<Image>) -> Handle<Image> {
    images.add(
        Image::from_buffer(
            bytes,
            bevy::image::ImageType::Extension("png"),
            bevy::image::CompressedImageFormats::NONE,
            true,
            bevy::image::ImageSampler::linear(),
            bevy::asset::RenderAssetUsages::default(),
        )
        .expect("original brand PNG"),
    )
}
pub fn setup(
    mut commands: Commands,
    options: Res<Options>,
    mut state: ResMut<BrandState>,
    mut images: ResMut<Assets<Image>>,
) {
    state.dark = if options.light_theme {
        false
    } else {
        std::fs::read_to_string(options.save.with_file_name("theme.txt"))
            .map_or(true, |s| s.trim() != "light")
    };
    state.open = options.capture_menu;
    let logos = Logos {
        light: load(
            include_bytes!("../../../assets/branding/statecraft-light.png"),
            &mut images,
        ),
        dark: load(
            include_bytes!("../../../assets/branding/statecraft-dark.png"),
            &mut images,
        ),
    };
    let palette = state.palette();
    commands.spawn((
        ImageNode {
            image: if state.dark {
                logos.dark.clone()
            } else {
                logos.light.clone()
            },
            rect: Some(Rect::new(55., 68., 250., 220.)),
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            top: px(13),
            width: px(34),
            height: px(27),
            ..default()
        },
        GlobalZIndex(40),
        BrandLogo,
    ));
    let logo = if state.dark {
        logos.dark.clone()
    } else {
        logos.light.clone()
    };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                bottom: px(0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(palette.panel),
            GlobalZIndex(100),
            MenuScreen,
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: px(470),
                padding: UiRect::all(px(28)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(15),
                ..default()
            })
            .with_children(|r| {
                r.spawn((
                    ImageNode::new(logo),
                    Node {
                        width: px(190),
                        height: Val::Auto,
                        ..default()
                    },
                    BrandLogo,
                ));
                ui::label(r, "Economies. Nations. Consequences.", 23., palette.ink);
                r.spawn((
                    Text::new("Preparing your offline world…"),
                    TextFont {
                        font_size: FontSize::Px(13.),
                        ..default()
                    },
                    TextColor(palette.muted),
                    LoadingText,
                ));
                ui::button(r, "Return to scene", Action::ResumeMenu, percent(100), None);
                ui::button(r, "Save checkpoint  [F5]", Action::Save, percent(100), None);
                ui::button(r, "Load checkpoint  [F9]", Action::Load, percent(100), None);
                ui::button(
                    r,
                    "Load automatic backup",
                    Action::LoadBackup,
                    percent(100),
                    None,
                );
                ui::button(
                    r,
                    "New game (replaces current save)",
                    Action::NewGame,
                    percent(100),
                    None,
                );
                ui::button(
                    r,
                    "Light / dark theme  [F8]",
                    Action::Theme,
                    percent(100),
                    None,
                );
                ui::button(
                    r,
                    "Geographic data & credits",
                    Action::Credits,
                    percent(100),
                    None,
                );
                ui::label(
                    r,
                    "Select any nation on the map · F1 opens this menu",
                    11.,
                    palette.muted,
                );
            });
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: percent(12),
                right: percent(12),
                top: percent(10),
                bottom: percent(10),
                padding: UiRect::all(px(28)),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                overflow: Overflow::scroll_y(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(palette.panel),
            GlobalZIndex(110),
            Credits,
        ))
        .with_children(|r| {
            ui::label(r, "Geographic data & credits", 24., palette.ink);
            ui::label(
                r,
                include_str!("../../../assets/world/credits.txt"),
                12.,
                palette.muted,
            );
            ui::button(r, "Back", Action::Credits, px(100), None);
        });
    commands.insert_resource(logos);
}
pub fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<BrandState>,
    focus: Res<bevy::input_focus::InputFocus>,
    buttons: Query<(), With<Button>>,
    mut intents: ResMut<Intents>,
) {
    if keys.just_pressed(KeyCode::F3) {
        intents.0.push(Action::Diagnostics);
    }
    if keys.just_pressed(KeyCode::F8) {
        intents.0.push(Action::Theme);
    }
    if keys.just_pressed(KeyCode::F1) {
        intents.0.push(Action::Menu);
    }
    if state.open && keys.just_pressed(KeyCode::Escape) {
        intents.0.push(Action::ResumeMenu);
    }
    if state.open
        && keys.just_pressed(KeyCode::Enter)
        && !focus.get().is_some_and(|e| buttons.contains(e))
    {
        intents.0.push(Action::ResumeMenu);
    }
}
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn refresh(
    state: Res<BrandState>,
    logos: Res<Logos>,
    mut menu: Query<&mut Node, (With<MenuScreen>, Without<Credits>)>,
    mut credits: Query<&mut Node, (With<Credits>, Without<MenuScreen>)>,
    mut logo_nodes: Query<&mut ImageNode, With<BrandLogo>>,
    mut loading: Query<&mut Text, With<LoadingText>>,
    mut background: Query<&mut BackgroundColor>,
    mut borders: Query<&mut BorderColor>,
    mut text: Query<&mut TextColor>,
    mut last: Local<Option<(bool, Palette)>>,
) {
    for mut node in &mut menu {
        let display = if state.open {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for mut node in &mut credits {
        let display = if state.open && state.credits {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for mut value in &mut loading {
        // The synchronous startup systems have already prepared the offline world.
        // Idle render throughput can be zero, so it cannot serve as a readiness flag.
        let label = "Your offline world is ready.";
        if value.0 != label {
            value.0 = label.into();
        }
    }
    if last.as_ref().is_some_and(|s| s.0 == state.dark) {
        return;
    }
    let old = last.as_ref().map_or(
        Palette {
            ink: ui::INK,
            muted: ui::MUTED,
            accent: ui::ACCENT,
            panel: ui::PANEL,
            line: ui::LINE,
            button: Color::srgb_u8(33, 32, 29),
            hover: Color::srgb_u8(48, 46, 40),
            pressed: Color::srgb_u8(68, 56, 31),
            disabled: Color::srgb_u8(28, 28, 26),
        },
        |s| s.1,
    );
    let p = state.palette();
    let remap = |color: Color| {
        for (a, b) in [
            (old.ink, p.ink),
            (old.muted, p.muted),
            (old.accent, p.accent),
            (old.panel, p.panel),
            (old.line, p.line),
            (old.button, p.button),
            (old.hover, p.hover),
            (old.pressed, p.pressed),
            (old.disabled, p.disabled),
        ] {
            if color == a {
                return b;
            }
        }
        color
    };
    for mut color in &mut background {
        let v = remap(color.0);
        if color.0 != v {
            color.0 = v;
        }
    }
    for mut color in &mut borders {
        let v = BorderColor {
            top: remap(color.top),
            bottom: remap(color.bottom),
            left: remap(color.left),
            right: remap(color.right),
        };
        if *color != v {
            *color = v;
        }
    }
    for mut color in &mut text {
        let v = remap(color.0);
        if color.0 != v {
            color.0 = v;
        }
    }
    for mut node in &mut logo_nodes {
        let h = if state.dark {
            &logos.dark
        } else {
            &logos.light
        };
        if node.image != *h {
            node.image = h.clone();
        }
    }
    *last = Some((state.dark, p));
}
pub fn typography(mut text: Query<(&Text, &mut TextFont), Added<TextFont>>) {
    for (label, mut font) in &mut text {
        let size = match font.font_size {
            FontSize::Px(v) => v,
            _ => 13.,
        };
        font.weight = if size >= 20. || label.0 == "StateCraft" {
            FontWeight::EXTRA_BOLD
        } else if label.0.chars().any(char::is_alphabetic) && label.0 == label.0.to_uppercase() {
            FontWeight::SEMIBOLD
        } else {
            font.weight
        };
    }
}
