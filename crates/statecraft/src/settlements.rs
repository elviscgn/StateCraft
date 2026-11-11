//! Provisional geographic scenery: never authoritative settlement or port capacity.
use crate::{
    camera::{Rig, WorldCamera},
    runtime::Game,
};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};

struct Site {
    name: &'static str,
    lon: f32,
    lat: f32,
    radius: f32,
}
const SITES: &[Site] = &[
    Site {
        name: "Zanzibar · Malindi",
        lon: 39.19,
        lat: -6.16,
        radius: 0.009,
    },
    Site {
        name: "Mkoani",
        lon: 39.65,
        lat: -5.46,
        radius: 0.004,
    },
    Site {
        name: "Tanga",
        lon: 39.10,
        lat: -5.07,
        radius: 0.008,
    },
    Site {
        name: "Bagamoyo",
        lon: 38.91,
        lat: -6.44,
        radius: 0.005,
    },
    Site {
        name: "Dar es Salaam",
        lon: 39.29,
        lat: -6.82,
        radius: 0.014,
    },
];
#[derive(Component)]
pub struct Scenery;
#[derive(Component)]
pub struct SiteLabel(usize);
fn anchor(s: &Site) -> Vec2 {
    Vec2::new(s.lon * 0.25, -s.lat * 0.25)
}
#[derive(Default)]
struct Batch {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}
impl Batch {
    fn block(&mut self, p: Vec2, size: Vec3, color: Color, level: f32) {
        let lo = Vec3::new(p.x - size.x / 2., level, p.y - size.z / 2.);
        let hi = lo + size;
        let v = [
            Vec3::new(lo.x, lo.y, lo.z),
            Vec3::new(hi.x, lo.y, lo.z),
            Vec3::new(hi.x, lo.y, hi.z),
            Vec3::new(lo.x, lo.y, hi.z),
            Vec3::new(lo.x, hi.y, lo.z),
            Vec3::new(hi.x, hi.y, lo.z),
            Vec3::new(hi.x, hi.y, hi.z),
            Vec3::new(lo.x, hi.y, hi.z),
        ];
        for (face, shade) in [
            ([4, 7, 6, 4, 6, 5], 1.),
            ([0, 4, 5, 0, 5, 1], 0.72),
            ([1, 5, 6, 1, 6, 2], 0.83),
            ([2, 6, 7, 2, 7, 3], 0.7),
            ([3, 7, 4, 3, 4, 0], 0.85),
        ] {
            let mut c = color.to_linear().to_f32_array();
            for channel in &mut c[..3] {
                *channel *= shade;
            }
            for i in face {
                self.positions.push(v[i].to_array());
                self.colors.push(c);
            }
        }
    }
    fn mesh(self) -> Mesh {
        let n = self.positions.len();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}
pub fn spawn(
    root: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let material = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    for site in SITES {
        let center = anchor(site);
        let mut batch = Batch::default();
        // Bounded blocks clipped to the same coastal mask used by territory picking.
        for z in -5_i32..=5 {
            for x in -5_i32..=5 {
                if x * x + z * z > 26 || (x + 2 * z).rem_euclid(5) == 0 {
                    continue;
                }
                let p = center + Vec2::new(x as f32, z as f32) * site.radius / 5.;
                if crate::coast::pick(p).is_none() {
                    continue;
                }
                let width = site.radius * 0.135;
                let h = 0.0007 + (x + z).rem_euclid(3) as f32 * 0.0003;
                let level = crate::earth::height(p) + 0.0007;
                batch.block(
                    p,
                    Vec3::new(width, h, width * 0.8),
                    Color::srgb_u8(200, 186, 151),
                    level,
                );
                batch.block(
                    p,
                    Vec3::new(width * 1.07, 0.0003, width * 0.87),
                    Color::srgb_u8(128, 86, 65),
                    level + h,
                );
            }
        }
        // Nearest mask shore gives a bounded schematic quay, not navigable geometry.
        let mut shore = None;
        'search: for r in 1..=30 {
            for i in 0..32 {
                let angle = i as f32 * std::f32::consts::TAU / 32.;
                let direction = Vec2::new(angle.cos(), angle.sin());
                let water = center + direction * r as f32 * 0.0005;
                let land = water - direction * 0.002;
                if crate::coast::pick(water).is_none() && crate::coast::pick(land).is_some() {
                    shore = Some((water, land));
                    break 'search;
                }
            }
        }
        if let Some((water, land)) = shore {
            for i in 0..=12 {
                let p = land.lerp(water, i as f32 / 12.);
                batch.block(
                    p,
                    Vec3::new(0.00065, 0.0006, 0.00065),
                    Color::srgb_u8(155, 153, 132),
                    0.001,
                );
            }
            batch.block(
                land,
                Vec3::new(0.002, 0.0014, 0.001),
                Color::srgb_u8(174, 162, 135),
                crate::earth::height(land) + 0.0008,
            );
        }
        root.spawn((
            Mesh3d(meshes.add(batch.mesh())),
            MeshMaterial3d(material.clone()),
            Scenery,
            Visibility::Hidden,
        ));
    }
}
pub fn labels(mut commands: Commands, game: Res<Game>) {
    if !crate::earth::enabled(&game.sim.world) {
        return;
    }
    for (i, site) in SITES.iter().enumerate() {
        commands.spawn((
            SiteLabel(i),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            Text::new(site.name),
            TextFont {
                font_size: FontSize::Px(11.),
                ..default()
            },
            TextColor(Color::srgb_u8(242, 231, 204)),
            TextShadow {
                offset: Vec2::ONE,
                color: Color::srgb_u8(25, 38, 40),
            },
        ));
    }
}
pub fn update(
    game: Res<Game>,
    rig: Res<Rig>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut scenery: Query<&mut Visibility, With<Scenery>>,
    mut labels: Query<(&SiteLabel, &mut Node)>,
) {
    let visible = !game.detail && rig.distance < 2.5;
    for mut v in &mut scenery {
        v.set_if_neq(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (label, mut node) in &mut labels {
        if !visible {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        }
        let mut p = anchor(&SITES[label.0]);
        p.x = crate::camera::nearest_copy(p.x, rig.target.x);
        let screen = camera.0.world_to_viewport(
            camera.1,
            Vec3::new(p.x, crate::earth::height(p) + 0.003, p.y),
        );
        let show = visible
            && rig.distance < 1.6
            && screen.as_ref().is_ok_and(|s| s.x > 310. && s.y > 100.);
        let mut next = node.clone();
        next.display = if show { Display::Flex } else { Display::None };
        if show && let Ok(s) = screen {
            next.left = px(s.x + 7.);
            next.top = px(s.y + 5.);
        }
        node.set_if_neq(next);
    }
}
