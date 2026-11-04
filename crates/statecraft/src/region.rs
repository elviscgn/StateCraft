//! Bounded regional LOD over the shared offline terrain catalog.
use crate::{camera::Rig, runtime::Game};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use statecraft_sim::{ProvinceId, terrain};
use std::collections::BTreeMap;
#[derive(Component)]
pub struct RegionalTile {
    lon: i32,
    lat: i32,
    level: u8,
    low: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}
#[derive(Component)]
pub struct RegionalPatch(Option<ProvinceId>);
#[derive(Resource, Default)]
pub struct RegionalPaint {
    countries: Vec<Handle<StandardMaterial>>,
    neutral: Option<Handle<StandardMaterial>>,
}
pub fn contains(p: Vec2) -> bool {
    (9. ..10.25).contains(&p.x) && (0.75..2.25).contains(&p.y)
}
fn vertex(lon: f64, lat: f64) -> [f32; 3] {
    let p = Vec2::new(lon as f32 * 0.25, -lat as f32 * 0.25);
    [p.x, crate::earth::height(p), p.y]
}
fn base_mesh(v: Vec<[f32; 3]>, indices: Vec<u32>, colors: Option<Vec<[f32; 4]>>) -> Mesh {
    let n = v.len();
    let uv: Vec<_> = v
        .iter()
        .map(|p| [(p[0] + 45.) / 90., (p[2] + 22.5) / 45.])
        .collect();
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, v)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices));
    if let Some(c) = colors {
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, c);
    }
    m
}
fn global_color(lon: f64, lat: f64) -> [f32; 3] {
    let bytes = include_bytes!("../../../assets/world/east-africa/global-edge.rgb");
    let x = ((lon + 180.) * 5. - 0.5 - 1078.).clamp(0., 28.);
    let y = ((90. - lat) * 5. - 0.5 - 463.).clamp(0., 33.);
    let ix = x.floor() as usize;
    let iy = y.floor() as usize;
    let u = (x - ix as f64) as f32;
    let v = (y - iy as f64) as f32;
    let sample =
        |x: usize, y: usize, c: usize| bytes[(y.min(33) * 29 + x.min(28)) * 3 + c] as f32 / 255.;
    std::array::from_fn(|c| {
        (sample(ix, iy, c) * (1. - u) + sample(ix + 1, iy, c) * u) * (1. - v)
            + (sample(ix, iy + 1, c) * (1. - u) + sample(ix + 1, iy + 1, c) * u) * v
    })
}
fn natural(lon: f64, lat: f64) -> [f32; 4] {
    let cover = terrain::landcover(lon, lat).unwrap_or(80);
    let h = terrain::metres(lon, lat);
    let mut rgb = match cover {
        10 => [0.23, 0.36, 0.22],
        95 => [0.18, 0.34, 0.27],
        40 => [0.52, 0.53, 0.29],
        50 => [0.48, 0.44, 0.37],
        20 => [0.42, 0.46, 0.27],
        30 => [0.47, 0.51, 0.31],
        60 => [0.64, 0.57, 0.42],
        90 => [0.28, 0.42, 0.30],
        80 => [0.12, 0.34, 0.43],
        _ => [0.42, 0.48, 0.31],
    };
    if cover != 80 && h < 4. {
        rgb = [0.69, 0.65, 0.45];
    }
    let step = 1. / 256.;
    let scale = 0.000035;
    let normal = Vec3::new(
        (terrain::metres(lon - step, lat) - terrain::metres(lon + step, lat)) as f32 * scale,
        (step * 0.5) as f32,
        (terrain::metres(lon, lat + step) - terrain::metres(lon, lat - step)) as f32 * scale,
    )
    .normalize();
    let light = 0.61 + 0.39 * normal.dot(Vec3::new(-0.5, 0.8, 0.3).normalize()).max(0.);
    let edge = ((lon - 36.).min(41. - lon).min(lat + 9.).min(-3. - lat) / 1.0).clamp(0., 1.) as f32;
    let blend = edge * edge * (3. - 2. * edge);
    let base = global_color(lon, lat);
    // Water shares the global raster palette, including at the regional perimeter.
    if cover == 80 {
        return Color::srgb(base[0], base[1], base[2])
            .to_linear()
            .to_f32_array();
    }
    Color::srgb(
        rgb[0] * light * blend + base[0] * (1. - blend),
        rgb[1] * light * blend + base[1] * (1. - blend),
        rgb[2] * light * blend + base[2] * (1. - blend),
    )
    .to_linear()
    .to_f32_array()
}
fn low(lon: i32, lat: i32) -> Mesh {
    let side = 9;
    let mut v = Vec::new();
    let mut ix = Vec::new();
    let mut colors = Vec::new();
    for z in 0..side {
        for x in 0..side {
            let a = lon as f64 + x as f64 / 8.;
            let b = lat as f64 + 1. - z as f64 / 8.;
            v.push(vertex(a, b));
            let rgb = global_color(a, b);
            colors.push(
                Color::srgb(rgb[0], rgb[1], rgb[2])
                    .to_linear()
                    .to_f32_array(),
            );
        }
    }
    for z in 0..8 {
        for x in 0..8 {
            let a = (z * side + x) as u32;
            let b = a + side as u32;
            ix.extend([a, b + 1, a + 1, a, b, b + 1]);
        }
    }
    base_mesh(v, ix, Some(colors))
}
fn high(lon: i32, lat: i32, step: usize) -> Vec<(Option<ProvinceId>, Mesh)> {
    let side = 256 / step + 1;
    let mut points = Vec::with_capacity(side * side);
    let mut colors = Vec::with_capacity(side * side);
    for z in 0..side {
        for x in 0..side {
            let a = lon as f64 + x as f64 * step as f64 / 256.;
            let b = lat as f64 + 1. - z as f64 * step as f64 / 256.;
            points.push(vertex(a, b));
            colors.push(natural(a, b));
        }
    }
    let mut groups: BTreeMap<u16, Vec<u32>> = BTreeMap::new();
    for z in 0..side - 1 {
        for x in 0..side - 1 {
            let a = (z * side + x) as u32;
            let b = a + side as u32;
            let px = lon as f64 + (x as f64 + 0.5) * step as f64 / 256.;
            let py = lat as f64 + 1. - (z as f64 + 0.5) * step as f64 / 256.;
            let owner = if terrain::landcover(px, py) == Some(80) {
                u16::MAX
            } else {
                crate::coast::pick(Vec2::new(px as f32 * 0.25, -py as f32 * 0.25))
                    .map_or(u16::MAX, |p| p.0)
            };
            groups
                .entry(owner)
                .or_default()
                .extend([a, b + 1, a + 1, a, b, b + 1]);
        }
    }
    groups
        .into_iter()
        .map(|(p, i)| {
            (
                if p == u16::MAX {
                    None
                } else {
                    Some(ProvinceId(p))
                },
                base_mesh(points.clone(), i, Some(colors.clone())),
            )
        })
        .collect()
}
fn forest(lon: i32, lat: i32) -> Option<Mesh> {
    let mut v = Vec::new();
    let mut colors = Vec::new();
    let mut count = 0;
    for z in (4..256).step_by(8) {
        for x in (4..256).step_by(8) {
            if count >= 300 {
                break;
            }
            let a = lon as f64 + x as f64 / 256.;
            let b = lat as f64 + 1. - z as f64 / 256.;
            if !matches!(terrain::landcover(a, b), Some(10 | 95)) {
                continue;
            }
            let pos = Vec3::from_array(vertex(a, b));
            let r = 0.00075 + ((x * 37 + z * 13) % 11) as f32 * 0.00003;
            let tall = r * 1.7;
            for side in 0..6 {
                let angle = side as f32 * std::f32::consts::TAU / 6.;
                let next = angle + std::f32::consts::TAU / 6.;
                let p = pos + Vec3::new(angle.cos() * r, tall * 0.2, angle.sin() * r);
                let q = pos + Vec3::new(next.cos() * r, tall * 0.2, next.sin() * r);
                let top = pos + Vec3::Y * tall;
                v.extend([p.to_array(), top.to_array(), q.to_array()]);
                let shade = 0.85 + angle.cos() * 0.12;
                colors.extend(
                    [Color::srgb(0.16 * shade, 0.29 * shade, 0.17 * shade)
                        .to_linear()
                        .to_f32_array(); 3],
                );
            }
            count += 1;
        }
    }
    if v.is_empty() {
        None
    } else {
        let indices = (0..v.len() as u32).collect();
        Some(base_mesh(v, indices, Some(colors)))
    }
}
pub fn spawn(
    root: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    _material: Handle<StandardMaterial>,
) {
    let material = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    for lat in -9..-3 {
        for lon in 36..41 {
            let low = meshes.add(low(lon, lat));
            root.spawn((
                Transform::default(),
                Visibility::default(),
                RegionalTile {
                    lon,
                    lat,
                    level: 0,
                    low: low.clone(),
                    material: material.clone(),
                },
            ))
            .with_children(|r| {
                r.spawn((Mesh3d(low), MeshMaterial3d(material.clone())));
            });
        }
    }
}
#[allow(clippy::too_many_arguments)]
pub fn update(
    mut commands: Commands,
    game: Res<Game>,
    rig: Res<Rig>,
    style: Res<crate::landscape::MapStyle>,
    mut tiles: Query<(Entity, &mut RegionalTile, &mut Visibility)>,
    mut patches: Query<(&RegionalPatch, &mut MeshMaterial3d<StandardMaterial>)>,
    mut paint: ResMut<RegionalPaint>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !crate::earth::enabled(&game.sim.world) {
        return;
    }
    if paint.neutral.is_none() {
        paint.neutral = Some(materials.add(StandardMaterial {
            unlit: true,
            ..default()
        }));
    }
    if paint.countries.len() != game.sim.world.countries.len() {
        paint.countries = game
            .sim
            .world
            .countries
            .iter()
            .map(|_| {
                materials.add(StandardMaterial {
                    unlit: true,
                    ..default()
                })
            })
            .collect();
    }
    let blend = match style.mode {
        1 => 0.4,
        2 => 0.,
        _ => ((rig.distance - 2.) / 20.).clamp(0., 0.35),
    };
    for c in &game.sim.world.countries {
        if let Some(mut mat) = materials.get_mut(&paint.countries[c.id.0 as usize]) {
            let color = Color::srgb(
                c.color[0] as f32 / 255.,
                c.color[1] as f32 / 255.,
                c.color[2] as f32 / 255.,
            )
            .to_linear();
            let tint = Color::linear_rgb(
                1. - blend + color.red * blend,
                1. - blend + color.green * blend,
                1. - blend + color.blue * blend,
            );
            if mat.base_color != tint {
                mat.base_color = tint;
            }
        }
    }
    for (patch, mut material) in &mut patches {
        let h = patch
            .0
            .and_then(|id| game.sim.world.provinces.get(id.0 as usize))
            .map_or(paint.neutral.as_ref().unwrap(), |p| {
                &paint.countries[p.owner.0 as usize]
            });
        if material.0 != *h {
            material.0 = h.clone();
        }
    }
    for (entity, mut tile, mut visibility) in &mut tiles {
        visibility.set_if_neq(if game.detail || matches!(style.mode, 1 | 4) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        // Keep one LOD across this bounded window: mixed tiles expose rectangular seams.
        let visible = !game.detail;
        let level = if visible && rig.distance < 3. {
            2
        } else if visible && rig.distance < 12. {
            4
        } else {
            0
        };
        if level == tile.level {
            continue;
        }
        commands.entity(entity).despawn_children();
        if level == 0 {
            let m = tile.material.clone();
            let mesh = tile.low.clone();
            commands.entity(entity).with_children(|r| {
                r.spawn((Mesh3d(mesh), MeshMaterial3d(m)));
            });
        } else {
            let generated = high(tile.lon, tile.lat, level as usize);
            let vegetation = if level == 2 {
                forest(tile.lon, tile.lat)
            } else {
                None
            };
            let neutral = paint.neutral.clone().unwrap();
            commands.entity(entity).with_children(|r| {
                if let Some(mesh) = vegetation {
                    r.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(neutral.clone())));
                }
                for (province, mesh) in generated {
                    r.spawn((
                        Mesh3d(meshes.add(mesh)),
                        MeshMaterial3d(neutral.clone()),
                        RegionalPatch(province),
                    ));
                }
            });
        }
        tile.level = level;
    }
}
