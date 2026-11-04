use crate::{
    camera::{Rig, WorldCamera, map_point},
    runtime::{Game, GameClock},
};
use bevy::{light::GlobalAmbientLight, prelude::*};
use statecraft_sim::{Industry, Province, World as SimWorld};

#[derive(Resource)]
pub struct Geometry {
    cube: Handle<Mesh>,
    earth_texture: Handle<Image>,
    factory: Handle<bevy::world_serialization::WorldAsset>,
    field: Handle<StandardMaterial>,
    construction: Handle<StandardMaterial>,
    route: Handle<StandardMaterial>,
    cargo: Vec<Handle<StandardMaterial>>,
}

#[derive(Component)]
pub(crate) struct Town(u16);
#[derive(Component)]
pub(crate) struct CargoVisual(usize);
#[derive(Component)]
pub(crate) struct StrategicOnly;
#[derive(Component)]
pub(crate) struct MapRoot;

#[derive(Default)]
pub struct SceneCache {
    revision: u64,
    detail: bool,
    economy_revision: Option<u64>,
    view: Option<(bool, u16)>,
    owners: Vec<u16>,
    signatures: Vec<([u16; 5], bool)>,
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
    server: Res<AssetServer>,
    rig: Res<Rig>,
) {
    commands.insert_resource(GlobalAmbientLight {
        brightness: 450.0,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 6_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(-15.0, 25.0, 15.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        rig.transform(),
        WorldCamera,
        Msaa::Sample4,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        bevy::core_pipeline::tonemapping::DebandDither::Disabled,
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
    let geometry = Geometry {
        earth_texture: images.add(texture),
        cube: meshes.add(Cuboid::default()),
        factory: server.load("embedded://statecraft/kenney/factory.glb#Scene0"),
        field: material(&mut materials, Color::srgb_u8(86, 87, 65), false),
        construction: material(&mut materials, Color::srgb_u8(236, 185, 104), true),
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
        Transform::from_xyz(0.0, -0.18, 0.0).with_scale(Vec3::new(200.0, 0.25, 200.0)),
    ));
    for p in game
        .sim
        .world
        .provinces
        .iter()
        .filter(|p| p.owner == game.sim.world.player())
    {
        let mut rings = Vec::new();
        if crate::earth::enabled(&game.sim.world) {
            crate::coast::cells(|id, ring| {
                if id == p.id {
                    rings.push(ring.to_vec());
                }
            });
        }
        if rings.is_empty() {
            rings = crate::camera::ground_rings(p);
        }
        for ring in rings {
            let points: Vec<Vec3> = ring
                .iter()
                .map(|at| crate::camera::ground_projection(&game.sim.world, *at))
                .collect();
            let flat: Vec<f64> = points
                .iter()
                .flat_map(|v| [f64::from(v.x), f64::from(v.z)])
                .collect();
            let Ok(indices) = earcutr::earcut(&flat, &[], 2) else {
                continue;
            };
            let mut vertices = Vec::new();
            for triangle in indices.chunks_exact(3) {
                let mut t = [
                    points[triangle[0]],
                    points[triangle[1]],
                    points[triangle[2]],
                ];
                if (t[1] - t[0]).cross(t[2] - t[0]).y < 0. {
                    t.swap(1, 2);
                }
                vertices.extend(t.map(|v| v.to_array()));
            }
            let count = vertices.len();
            let mesh = Mesh::new(
                bevy::render::render_resource::PrimitiveTopology::TriangleList,
                bevy::asset::RenderAssetUsages::default(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count]);
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(geometry.field.clone()),
                crate::landscape::LocalGround,
                Visibility::Hidden,
            ));
        }
    }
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
            for p in &world.provinces {
                let mut at = map_point(p.center);
                at.y = crate::landscape::height(world, Vec2::new(at.x, at.z)) + 0.02;
                root.spawn((
                    Transform::from_translation(at).with_scale(Vec3::splat(0.25)),
                    Visibility::default(),
                    Town(p.id.0),
                ));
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

fn block(
    parent: &mut ChildSpawnerCommands,
    geo: &Geometry,
    material: &Handle<StandardMaterial>,
    position: Vec3,
    size: Vec3,
) {
    parent.spawn((
        Mesh3d(geo.cube.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_translation(position).with_scale(size),
    ));
}

fn spawn_town(parent: &mut ChildSpawnerCommands, geo: &Geometry, p: &Province, world: &SimWorld) {
    let origin = crate::camera::ground_position(world, p.id);
    let mut land = Vec::new();
    if crate::earth::enabled(world) {
        crate::coast::cells(|id, cell| {
            if id == p.id {
                let at = (cell[0] + cell[2]) * 0.5;
                land.push(crate::camera::ground_projection(world, at) - origin);
            }
        });
    }
    // Bounded visual samples of existing capacity, never construction slots.
    for i in Industry::ALL {
        for n in 0..p.industries[i.index()].min(3) {
            parent.spawn((
                WorldAssetRoot(geo.factory.clone()),
                Transform::from_translation({
                    let desired = Vec3::new(0., 0., i.index() as f32 * 0.7 + f32::from(n));
                    land.iter()
                        .min_by(|a, b| {
                            a.distance_squared(desired)
                                .total_cmp(&b.distance_squared(desired))
                        })
                        .copied()
                        .unwrap_or(desired)
                })
                .with_scale(Vec3::splat(0.45)),
            ));
        }
    }

    if p.construction.is_some() {
        block(
            parent,
            geo,
            &geo.construction,
            Vec3::new(2.0, 0.08, -1.0),
            Vec3::new(0.7, 0.12, 0.7),
        );
        block(
            parent,
            geo,
            &geo.construction,
            Vec3::new(2.0, 0.8, -1.0),
            Vec3::new(0.07, 1.5, 0.07),
        );
        block(
            parent,
            geo,
            &geo.construction,
            Vec3::new(2.25, 1.5, -1.0),
            Vec3::new(0.8, 0.07, 0.07),
        );
    }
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

#[allow(clippy::too_many_arguments)]
pub fn sync_scene(
    mut commands: Commands,
    game: Res<Game>,
    geo: Res<Geometry>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut towns: Query<(Entity, &Town, &mut Transform)>,
    roots: Query<Entity, With<MapRoot>>,
    mut routes: Query<&mut Visibility, With<StrategicOnly>>,
    mut cache: Local<SceneCache>,
) {
    if cache.owners.is_empty() {
        cache.owners = game.sim.world.provinces.iter().map(|p| p.owner.0).collect();
    }
    let borders_changed = cache
        .owners
        .iter()
        .zip(&game.sim.world.provinces)
        .any(|(a, p)| *a != p.owner.0);
    if game.scene_revision != cache.revision
        || (borders_changed && !crate::earth::enabled(&game.sim.world))
    {
        cache.owners = game.sim.world.provinces.iter().map(|p| p.owner.0).collect();
        for root in &roots {
            commands.entity(root).despawn();
        }
        spawn_map(
            &mut commands,
            &mut meshes,
            &mut materials,
            &geo,
            &game.sim.world,
        );
        cache.signatures = game
            .sim
            .world
            .provinces
            .iter()
            .map(|p| (p.industries, p.construction.is_some()))
            .collect();
        cache.revision = game.scene_revision;
        cache.view = None;
        cache.detail = !game.detail;
        cache.economy_revision = Some(game.revision);
        return;
    }
    if borders_changed {
        cache.owners = game.sim.world.provinces.iter().map(|p| p.owner.0).collect();
    }
    if cache.view != Some((game.detail, game.selected.0)) {
        for (entity, town, mut transform) in &mut towns {
            if game.detail
                && game.sim.world.provinces[town.0 as usize].owner == game.sim.world.player()
            {
                commands
                    .entity(entity)
                    .despawn_children()
                    .with_children(|parent| {
                        spawn_town(
                            parent,
                            &geo,
                            &game.sim.world.provinces[town.0 as usize],
                            &game.sim.world,
                        )
                    });
                *transform = Transform::from_translation(crate::camera::ground_position(
                    &game.sim.world,
                    statecraft_sim::ProvinceId(town.0),
                ));
            } else if let Some(p) = game.sim.world.provinces.get(town.0 as usize) {
                commands.entity(entity).despawn_children();
                let mut at = map_point(p.center);
                at.y = crate::landscape::height(&game.sim.world, Vec2::new(at.x, at.z)) + 0.02;
                *transform = Transform::from_translation(at).with_scale(Vec3::splat(0.25));
            }
        }
        cache.view = Some((game.detail, game.selected.0));
    }
    if cache.economy_revision != Some(game.revision) {
        for (entity, town, _) in &mut towns {
            let Some(p) = game.sim.world.provinces.get(town.0 as usize) else {
                continue;
            };
            let signature = (p.industries, p.construction.is_some());
            if game.detail
                && p.owner == game.sim.world.player()
                && !cache.signatures.is_empty()
                && cache.signatures.get(town.0 as usize) != Some(&signature)
            {
                commands
                    .entity(entity)
                    .despawn_children()
                    .with_children(|parent| spawn_town(parent, &geo, p, &game.sim.world));
            }
        }
        cache
            .signatures
            .resize(game.sim.world.provinces.len(), ([0; 5], false));
        for (signature, p) in cache.signatures.iter_mut().zip(&game.sim.world.provinces) {
            *signature = (p.industries, p.construction.is_some());
        }
        cache.economy_revision = Some(game.revision);
    }
    if cache.detail != game.detail {
        for mut visibility in &mut routes {
            *visibility = if game.detail {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
        }
        cache.detail = game.detail;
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
            *visibility = Visibility::Hidden;
            continue;
        };
        let (Some(a), Some(b)) = (
            capital(&game.sim.world, shipment.from.0),
            capital(&game.sim.world, shipment.to.0),
        ) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let duration = (shipment.arrives - shipment.departed) as f64;
        let progress = ((game.sim.world.day - shipment.departed) as f64
            + clock.accumulator.min(1.0))
            / duration;
        transform.translation = arc(a, b, progress.clamp(0.0, 1.0) as f32);
        transform.rotation = Quat::from_rotation_y(progress as f32 * 2.0);
        material.0 = geo.cargo[shipment.good.index()].clone();
        *visibility = Visibility::Inherited;
    }
}
