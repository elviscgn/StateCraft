//! Original, bounded native panel ornament. One shared grain texture, no external art
//! or runtime asset fetch. Work Sans stays on data; serif headings carry the journal style.
use crate::{branding::BrandState, icons::Icons, navigation::Navigation, ui::ACCENT};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

#[derive(Resource)]
pub struct Paper(Handle<Image>);

#[derive(Component, Clone, Copy)]
pub enum Surface {
    Body,
    Heading,
}

impl Surface {
    fn tint(self, dark: bool) -> Color {
        match (self, dark) {
            (Self::Body, true) => Color::srgba(0.34, 0.29, 0.23, 0.18),
            (Self::Heading, true) => Color::srgba(0.30, 0.16, 0.14, 0.85),
            (Self::Body, false) => Color::srgba(0.45, 0.32, 0.18, 0.09),
            (Self::Heading, false) => Color::srgba(0.62, 0.44, 0.24, 0.20),
        }
    }
}

#[derive(Component)]
pub struct Emblem;

pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    const SIDE: u32 = 512;
    let mut rgba = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            // Fine paper fibre, a quiet woven pattern and a broad rubbed edge.
            let mut seed = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
            seed = (seed ^ (seed >> 13)).wrapping_mul(1_274_126_177);
            let grain = (seed ^ (seed >> 16)) as f32 / u32::MAX as f32;
            let edge = x.min(SIDE - 1 - x).min(y.min(SIDE - 1 - y)) as f32 / 70.;
            let weave = if (x + y) % 5 == 0 { 0.04 } else { 0. };
            let tone = (0.66 + grain * 0.22 + edge.min(1.) * 0.08 + weave) * 255.;
            rgba.extend_from_slice(&[tone as u8, tone as u8, tone as u8, 255]);
        }
    }
    let texture = images.add(Image::new(
        Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ));
    commands.insert_resource(Paper(texture));
}

pub fn backdrop(parent: &mut ChildSpawnerCommands, paper: &Paper, surface: Surface) {
    parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode {
            image: paper.0.clone(),
            color: surface.tint(true),
            image_mode: bevy::ui::widget::NodeImageMode::Stretch,
            ..default()
        },
        Pickable::IGNORE,
        surface,
    ));
}

pub fn emblem(parent: &mut ChildSpawnerCommands, icons: &Icons) {
    parent
        .spawn((
            Node {
                width: px(42),
                height: px(42),
                flex_shrink: 0.,
                padding: UiRect::all(px(10)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgba(0.10, 0.085, 0.06, 0.65)),
            BorderColor::all(ACCENT.with_alpha(0.6)),
        ))
        .with_children(|plate| {
            plate.spawn((
                Node {
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                ImageNode {
                    image: icons.get("economy"),
                    color: ACCENT,
                    ..default()
                },
                Emblem,
            ));
        });
}

pub fn refresh(
    state: Res<BrandState>,
    nav: Res<Navigation>,
    icons: Res<Icons>,
    mut surfaces: Query<(&Surface, &mut ImageNode), Without<Emblem>>,
    mut emblems: Query<&mut ImageNode, With<Emblem>>,
) {
    for (surface, mut image) in &mut surfaces {
        image.color = surface.tint(state.dark);
    }
    if let Some(screen) = nav.screen {
        for mut image in &mut emblems {
            image.image = icons.get(screen.icon());
        }
    }
}
