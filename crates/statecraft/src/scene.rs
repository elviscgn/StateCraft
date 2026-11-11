use crate::{
    camera::{Rig, WorldCamera, map_point},
    runtime::{Game, GameClock, Options},
};
use bevy::{light::GlobalAmbientLight, prelude::*};
use statecraft_sim::World as SimWorld;

#[derive(Resource)]
pub struct CaptureSurface(pub Option<Handle<Image>>);

#[derive(Resource)]
pub struct Geometry {
    cube: Handle<Mesh>,
    earth_texture: Handle<Image>,
    route: Handle<StandardMaterial>,
    cargo: Vec<Handle<StandardMaterial>>,
}

#[derive(Component)]
pub(crate) struct CargoVisual(usize);
#[derive(Component)]
pub(crate) struct StrategicOnly;
#[derive(Component)]
pub(crate) struct MapRoot;

#[derive(Default)]
pub struct SceneCache {
    revision: u64,
    owners: Vec<u16>,
}

fn material(
    materials: &mut Assets<StandardMaterial>,
    color: Color,
    unlit: bool,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.95,
        unlit,
        ..default()
    })
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    game: Res<Game>,
    rig: Res<Rig>,
    options: Res<Options>,
) {
    commands.insert_resource(bevy::light::DirectionalLightShadowMap { size: 4096 });
    commands.insert_resource(GlobalAmbientLight {
        brightness: 540.0,
        color: Color::srgb(0.72, 0.82, 1.0),
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 9_000.0,
            color: Color::srgb(1.0, 0.93, 0.82),
            shadow_maps_enabled: true,
            ..default()
        },
        bevy::light::CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 0.1,
            maximum_distance: 160.0,
            first_cascade_far_bound: 160.0,
            overlap_proportion: 0.0,
        }
        .build(),
        Transform::from_xyz(-22.0, 13.0, 12.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let target = if options.still() {
        let mut image = Image::new_target_texture(
            options.capture_size[0],
            options.capture_size[1],
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            None,
        );
        image.texture_descriptor.usage |= bevy::render::render_resource::TextureUsages::COPY_SRC;
        let handle = images.add(image);
        commands.insert_resource(CaptureSurface(Some(handle.clone())));
        bevy::camera::RenderTarget::Image(handle.into())
    } else {
        commands.insert_resource(CaptureSurface(None));
        bevy::camera::RenderTarget::default()
    };
    commands.spawn((
        Camera3d::default(),
        target.clone(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: bevy::camera::ScalingMode::FixedVertical {
                viewport_height: 1.,
            },
            scale: rig.distance,
            near: 0.1,
            far: 1000.,
            ..OrthographicProjection::default_3d()
        }),
        rig.transform(),
        WorldCamera,
        Msaa::Sample4,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        bevy::core_pipeline::tonemapping::DebandDither::Disabled,
    ));
    commands.spawn((
        Camera2d,
        target,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        bevy::ui::IsDefaultUiCamera,
    ));
    let texture = Image::from_buffer(
        include_bytes!("../../../assets/world/earth-terrain.jpg"),
        bevy::image::ImageType::Extension("jpg"),
        bevy::image::CompressedImageFormats::NONE,
        true,
        bevy::image::ImageSampler::linear(),
        bevy::asset::RenderAssetUsages::default(),
    )
    .expect("embedded Earth terrain JPEG");
    let mut texture = texture;
    // Grade the basemap once: richer saturation, warmer land, deeper blue sea.
    let (width, height) = (texture.width() as usize, texture.height() as usize);
    let mut land = vec![255u8; width * height];
    if let Some(data) = texture.data.as_mut() {
        for (index, px) in data.chunks_exact_mut(4).enumerate() {
            let c = [
                f32::from(px[0]) / 255.,
                f32::from(px[1]) / 255.,
                f32::from(px[2]) / 255.,
            ];
            let lum = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
            let sea = c[2] >= c[0] && c[2] >= c[1] * 0.92;
            land[index] = if sea { 0 } else { 255 };
            let boost = if sea { 1.55 } else { 1.35 };
            let mut g: [f32; 3] = std::array::from_fn(|i| lum + (c[i] - lum) * boost);
            if sea {
                g = [g[0] * 0.8, g[1] * 1.0, g[2] * 1.12];
            } else {
                g = [g[0] * 1.08, g[1] * 1.03, g[2] * 0.86];
            }
            for i in 0..3 {
                px[i] = (g[i].clamp(0., 1.) * 255.) as u8;
            }
        }
    }
    if let Some(data) = &texture.data {
        commands.insert_resource(crate::worldtiles::BaseRaster::new(
            width,
            height,
            data.clone(),
            land,
            game.sim
                .world
                .settlements
                .iter()
                .map(|s| {
                    (
                        f64::from(s.position[0]) / 100. * 4.,
                        -f64::from(s.position[1]) / 100. * 4.,
                    )
                })
                .collect(),
        ));
    }
    let earth_texture = images.add(texture);
    let geometry = Geometry {
        earth_texture,
        cube: meshes.add(Cuboid::default()),
        route: material(&mut materials, Color::srgb_u8(153, 157, 120), true),
        cargo: [
            [232, 205, 125],
            [204, 221, 159],
            [171, 151, 138],
            [160, 189, 204],
            [237, 177, 103],
        ]
        .map(|rgb| material(&mut materials, Color::srgb_u8(rgb[0], rgb[1], rgb[2]), true))
        .to_vec(),
    };
    let sea = material(&mut materials, Color::srgb_u8(32, 32, 29), true);
    commands.spawn((
        Mesh3d(geometry.cube.clone()),
        MeshMaterial3d(sea),
        Transform::from_xyz(0.0, -1.0, 0.0).with_scale(Vec3::new(200.0, 0.25, 200.0)),
    ));
    spawn_map(
        &mut commands,
        &mut meshes,
        &mut materials,
        &geometry,
        &game.sim.world,
    );
    for index in 0..48 {
        commands.spawn((
            Mesh3d(geometry.cube.clone()),
            MeshMaterial3d(geometry.cargo[0].clone()),
            Transform::from_scale(Vec3::splat(0.14)),
            Visibility::Hidden,
            CargoVisual(index),
        ));
    }
    commands.insert_resource(geometry);
}

fn spawn_map(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    geo: &Geometry,
    world: &SimWorld,
) {
    commands
        .spawn((Transform::default(), Visibility::default(), MapRoot))
        .with_children(|root| {
            if crate::earth::enabled(world) {
                crate::earth::spawn(root, meshes, materials, world, geo.earth_texture.clone());
            } else {
                crate::landscape::spawn(root, meshes, materials, world);
            }
            for route in world
                .routes
                .iter()
                .filter(|_| !crate::earth::enabled(world))
            {
                let (Some(a), Some(b)) = (capital(world, route.a.0), capital(world, route.b.0))
                else {
                    continue;
                };
                for index in 0..24 {
                    let p = arc(a, b, index as f32 / 24.0);
                    let q = arc(a, b, (index + 1) as f32 / 24.0);
                    root.spawn((
                        Mesh3d(geo.cube.clone()),
                        MeshMaterial3d(geo.route.clone()),
                        segment(p, q, 0.012),
                        StrategicOnly,
                    ));
                }
            }
        });
}

fn segment(a: Vec3, b: Vec3, width: f32) -> Transform {
    let direction = b - a;
    Transform::from_translation((a + b) / 2.0)
        .with_rotation(Quat::from_rotation_arc(
            Vec3::Y,
            direction.normalize_or_zero(),
        ))
        .with_scale(Vec3::new(width, direction.length(), width))
}

fn capital(world: &SimWorld, country: u16) -> Option<Vec3> {
    world
        .provinces
        .iter()
        .find(|p| p.owner.0 == country)
        .map(|p| map_point(p.center))
}
fn arc(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t) + Vec3::Y * (0.6 + (t * std::f32::consts::PI).sin() * 2.4)
}

pub fn sync_scene(
    mut commands: Commands,
    game: Res<Game>,
    geo: Res<Geometry>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut roots: Query<(Entity, &mut Visibility), With<MapRoot>>,
    mut cache: Local<SceneCache>,
) {
    let world = &game.sim.world;
    // Earth updates province paint, country markers and borders in earth::update.
    // Replacing its geographic meshes here stalls rendering on every annexation.
    let earth = crate::earth::enabled(world);
    let ownership_changed = !earth
        && !cache.owners.is_empty()
        && (cache.owners.len() != world.provinces.len()
            || cache
                .owners
                .iter()
                .zip(&world.provinces)
                .any(|(owner, province)| *owner != province.owner.0));
    if game.scene_revision != cache.revision || ownership_changed {
        for (entity, _) in &mut roots {
            commands.entity(entity).despawn();
        }
        spawn_map(
            &mut commands,
            &mut meshes,
            &mut materials,
            &geo,
            &game.sim.world,
        );
        cache.revision = game.scene_revision;
    }
    cache.owners.clear();
    if !earth {
        cache
            .owners
            .extend(world.provinces.iter().map(|p| p.owner.0));
    }
    for (_, mut visible) in &mut roots {
        visible.set_if_neq(if game.detail {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

pub fn animate_cargo(
    game: Res<Game>,
    clock: Res<GameClock>,
    geo: Res<Geometry>,
    mut cargo: Query<(
        &CargoVisual,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    for (visual, mut transform, mut visibility, mut material) in &mut cargo {
        let Some(shipment) = game
            .sim
            .world
            .shipments
            .get(visual.0)
            .filter(|_| !game.detail && !crate::earth::enabled(&game.sim.world))
        else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (Some(a), Some(b)) = (
            capital(&game.sim.world, shipment.from.0),
            capital(&game.sim.world, shipment.to.0),
        ) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let duration = (shipment.arrives - shipment.departed) as f64;
        let progress = ((game.sim.world.day - shipment.departed) as f64
            + clock.accumulator.min(1.0))
            / duration;
        let mut next = *transform;
        next.translation = arc(a, b, progress.clamp(0.0, 1.0) as f32);
        next.rotation = Quat::from_rotation_y(progress as f32 * 2.0);
        transform.set_if_neq(next);
        if material.0 != geo.cargo[shipment.good.index()] {
            material.0 = geo.cargo[shipment.good.index()].clone();
        }
        visibility.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use statecraft_sim::{CountryId, Simulation};

    #[test]
    fn earth_annexation_updates_paint_and_markers_without_replacing_geography() {
        let world = statecraft_sim::earth_world();
        let province = world
            .provinces
            .iter()
            .find(|p| {
                world
                    .provinces
                    .iter()
                    .filter(|other| other.owner == p.owner)
                    .count()
                    > 1
            })
            .unwrap()
            .id;
        let old_owner = world.provinces[province.0 as usize].owner;
        let new_owner = CountryId(if old_owner.0 == 0 { 1 } else { 0 });
        let mut app = App::new();
        app.insert_resource(Game {
            sim: Simulation::new(world),
            selected: province,
            province_picked: false,
            ground_country: old_owner,
            selected_deposit: None,
            detail: false,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        })
        .insert_resource(Geometry {
            cube: default(),
            earth_texture: default(),
            route: default(),
            cargo: Vec::new(),
        })
        .init_resource::<Rig>()
        .init_resource::<crate::landscape::MapStyle>()
        .init_resource::<crate::earth::EarthCache>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, (sync_scene, crate::earth::update).chain());
        let root = app.world_mut().spawn((MapRoot, Visibility::Inherited)).id();
        let patch = app
            .world_mut()
            .spawn((
                ChildOf(root),
                crate::earth::EarthPatch(province.0 as usize),
                MeshMaterial3d::<StandardMaterial>::default(),
                Visibility::Inherited,
            ))
            .id();
        let marker = app
            .world_mut()
            .spawn((
                ChildOf(root),
                crate::earth::EarthMarker(old_owner.0 as usize),
                Transform::default(),
                Visibility::Inherited,
            ))
            .id();
        app.update();
        let paint = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(patch)
            .unwrap()
            .0
            .clone();
        app.world_mut()
            .resource_mut::<Game>()
            .sim
            .world
            .assign_owner(province, new_owner)
            .unwrap();
        let expected = app.world().resource::<Game>().sim.world.clone();
        app.update();
        assert!(
            app.world().get_entity(root).is_ok(),
            "annexation retains geographic entities"
        );
        assert_ne!(
            paint,
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(patch)
                .unwrap()
                .0
        );
        let next = expected
            .provinces
            .iter()
            .find(|p| p.owner == old_owner)
            .unwrap();
        let pt = Vec2::new(next.center[0] as f32 / 100., next.center[1] as f32 / 100.);
        assert_eq!(
            app.world().get::<Transform>(marker).unwrap().translation,
            Vec3::new(pt.x, crate::earth::height(pt) + 0.09, pt.y)
        );
        assert_eq!(
            app.world().resource::<Game>().sim.world,
            expected,
            "presentation preserves the world"
        );
    }
}
