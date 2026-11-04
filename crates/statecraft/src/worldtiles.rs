//! Streamed, multi-LOD terrain tiles for the world map.
//!
//! The graded Natural Earth raster stays underneath as the global basemap. Tiles are
//! baked on background threads in the same painted style as the ground (canopy,
//! farmland, rock, snow, relief shading), masked to land, and cross-faded in as the
//! camera zooms. Three levels (15°, 7.5°, 3.75°) each use 480×480 texels, so memory
//! and bake time stay bounded; far tiles are evicted. Presentation only.
use crate::{
    camera::{Rig, WORLD_WIDTH},
    runtime::Game,
    scatter::{biome, fbm, hash, noise},
    surface::{crowns, grade, mix, smooth},
};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use statecraft_sim::terrain;
use std::{collections::HashMap, sync::Arc};

const SIDE: usize = 480;
/// Tile size in degrees, and the camera distance below which the level fades in.
const LEVELS: [(f64, f32, f32); 3] = [(15., 34., 26.), (7.5, 14., 10.), (3.75, 5.5, 3.5)];
const LIMITS: [usize; 3] = [150, 100, 80];
const IN_FLIGHT: usize = 6;

/// Graded basemap pixels plus a land mask, shared with background bakers.
#[derive(Resource, Clone)]
pub struct BaseRaster(Arc<Raster>);
struct Raster {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
    land: Vec<u8>,
}
impl BaseRaster {
    pub fn new(w: usize, h: usize, rgba: Vec<u8>, land: Vec<u8>) -> Self {
        Self(Arc::new(Raster { w, h, rgba, land }))
    }
}
impl Raster {
    fn at(&self, lon: f64, lat: f64) -> ([f32; 3], f32) {
        let x = ((lon + 180.) / 360. * self.w as f64 - 0.5).clamp(0., self.w as f64 - 1.001);
        let y = ((90. - lat) / 180. * self.h as f64 - 0.5).clamp(0., self.h as f64 - 1.001);
        let (ix, iy) = (x as usize, y as usize);
        let (u, v) = ((x - ix as f64) as f32, (y - iy as f64) as f32);
        let px =
            |x: usize, y: usize, c: usize| f32::from(self.rgba[(y * self.w + x) * 4 + c]) / 255.;
        let ld = |x: usize, y: usize| f32::from(self.land[y * self.w + x]) / 255.;
        let rgb = std::array::from_fn(|c| {
            (px(ix, iy, c) * (1. - u) + px(ix + 1, iy, c) * u) * (1. - v)
                + (px(ix, iy + 1, c) * (1. - u) + px(ix + 1, iy + 1, c) * u) * v
        });
        let land = (ld(ix, iy) * (1. - u) + ld(ix + 1, iy) * u) * (1. - v)
            + (ld(ix, iy + 1) * (1. - u) + ld(ix + 1, iy + 1) * u) * v;
        (rgb, land)
    }
}
/// Pseudo-height in kilometres: real coarse elevation plus detail where it is rugged.
fn height_km(lon: f64, lat: f64) -> f32 {
    let metres = terrain::metres(lon, lat).max(0.) as f32;
    let p = Vec2::new(lon as f32, lat as f32);
    let rough = (metres / 900.).clamp(0.15, 1.);
    metres / 1000. + (fbm(p * 2.6) - 0.45) * 0.7 * rough
}
/// RGBA of one tile texel: transparent over sea, painted over land.
fn paint(raster: &Raster, lon: f64, lat: f64) -> [u8; 4] {
    let (base, land) = raster.at(lon, lat);
    // Inside the detailed window the 430 m land cover decides the coastline.
    let land = match terrain::landcover(lon, lat) {
        Some(80) => 0.,
        Some(_) => 1.,
        None => smooth(0.25, 0.75, land),
    };
    if land <= 0.001 {
        return [0, 0, 0, 0];
    }
    let b = biome(lon, lat);
    let p = Vec2::new(lon as f32, -lat as f32);
    let metres = b.height;
    // Slope and light from the pseudo-height.
    // A baseline wider than the 0.5° source grid keeps the gradient smooth.
    let e = 0.4;
    let dx = (height_km(lon + e, lat) - height_km(lon - e, lat)) / (2. * e as f32);
    let dz = (height_km(lon, lat + e) - height_km(lon, lat - e)) / (2. * e as f32);
    let slope = dx.hypot(dz);
    let normal = Vec3::new(-dx * 0.9, 1., dz * 0.9).normalize();
    let shade = (0.62 + 0.62 * normal.dot(Vec3::new(-0.55, 0.8, 0.3).normalize()).max(0.))
        .clamp(0.55, 1.25);
    let patch = ((fbm(p * 0.9) - 0.32) * 3.2).clamp(0., 1.);
    let treeness = b.density * (0.5 + 0.6 * patch);
    let forest = smooth(0.22, 0.46, treeness);
    let mut color = b.color;
    // Mix in the basemap's own regional character so deserts and tundra stay believable.
    color = mix(color, base, 0.25);
    color = color.map(|c| c * (0.92 + 0.16 * noise(p * 22.)));
    // Farmland patches on gentle lowland clearings.
    let field = smooth(0.58, 0.7, noise(p * 0.8 + Vec2::splat(21.)))
        * (1. - smooth(0.3, 0.7, metres / 1000.))
        * (1. - forest)
        * (1. - smooth(0.25, 0.5, slope));
    if field > 0. && !b.wet {
        let cell = (p / 0.3).floor();
        let (fx, fy) = (cell.x as i32, cell.y as i32);
        let crop = hash(fx, fy, 61);
        let tone = if crop < 0.28 {
            [0.80, 0.68, 0.30]
        } else if crop < 0.52 {
            [0.62, 0.40, 0.22]
        } else if crop < 0.78 {
            [0.46, 0.62, 0.22]
        } else {
            [0.52, 0.38, 0.26]
        };
        color = mix(color, tone, field * 0.7);
    }
    if forest > 0. {
        let (dome, id) = crowns(p * 3.0);
        let hue = if b.wet {
            [0.12, 0.27, 0.22]
        } else {
            [0.14, 0.26, 0.10]
        };
        let tone = mix(hue, [0.21, 0.35, 0.13], id);
        let crown = if dome > 0. {
            tone.map(|c| c * (0.5 + 0.75 * dome))
        } else {
            [0.10, 0.17, 0.09]
        };
        color = mix(color, crown, forest * (1. - smooth(0.3, 0.8, slope)));
    }
    let rock = smooth(0.35, 0.9, slope);
    if rock > 0. {
        let strata = 0.82 + 0.3 * noise(Vec2::new(p.x * 4., p.y * 18.));
        color = mix(
            color,
            [0.50 * strata, 0.43 * strata, 0.36 * strata],
            rock * 0.85,
        );
    }
    let snow = smooth(2900., 4300., metres + 400. * (noise(p * 3.) - 0.5))
        .max(smooth(64., 76., lat.abs() as f32) * 0.8);
    color = mix(color, [0.93, 0.95, 0.98], snow);
    let color = grade(color).map(|c| (c * shade).clamp(0., 1.));
    [
        (color[0] * 255.) as u8,
        (color[1] * 255.) as u8,
        (color[2] * 255.) as u8,
        (land * 255.) as u8,
    ]
}
/// Bakes one tile (with a mip chain) covering `size` degrees at its grid index.
fn bake(raster: &Raster, level: usize, ix: i32, iy: i32) -> Image {
    let size = LEVELS[level].0;
    let (lon0, lat1) = (-180. + f64::from(ix) * size, 85. - f64::from(iy) * size);
    let mut data = vec![0u8; SIDE * SIDE * 4];
    for y in 0..SIDE {
        for x in 0..SIDE {
            let lon = lon0 + (x as f64 + 0.5) / SIDE as f64 * size;
            let lat = lat1 - (y as f64 + 0.5) / SIDE as f64 * size;
            data[(y * SIDE + x) * 4..][..4].copy_from_slice(&paint(raster, lon, lat));
        }
    }
    let (chain, mips) = crate::region::mip_chain(data, SIDE, SIDE);
    let mut image = Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; SIDE * SIDE * 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(chain);
    image.texture_descriptor.mip_level_count = mips;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image
}
fn quad(level: usize, ix: i32, iy: i32) -> Mesh {
    let size = LEVELS[level].0 as f32;
    let (lon0, lat1) = (-180. + ix as f32 * size, 85. - iy as f32 * size);
    // One texel of inset keeps bilinear sampling inside the tile image.
    let inset = 0.5 / SIDE as f32;
    // Overlap neighbours by a sliver (clamped UVs repeat the edge texel) to hide cracks.
    let grow = 0.004;
    let (x0, x1) = (lon0 * 0.25 - grow, (lon0 + size) * 0.25 + grow);
    let (z0, z1) = (-lat1 * 0.25 - grow, -(lat1 - size) * 0.25 + grow);
    let spread = grow / (size * 0.25);
    let y = 0.011 + level as f32 * 0.001;
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; 4])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![
            [inset - spread, inset - spread],
            [1. - inset + spread, inset - spread],
            [1. - inset + spread, 1. - inset + spread],
            [inset - spread, 1. - inset + spread],
        ],
    )
    .with_inserted_indices(bevy::mesh::Indices::U32(vec![0, 2, 1, 0, 3, 2]))
}
#[derive(Component)]
pub struct MapTile;
enum State {
    Baking(Task<Image>),
    Ready {
        material: Handle<StandardMaterial>,
        entities: Vec<Entity>,
        seen: u64,
    },
}
#[derive(Resource, Default)]
pub struct Tiles {
    map: HashMap<(usize, i32, i32), State>,
    frame: u64,
}
fn fade(level: usize, distance: f32) -> f32 {
    let (_, from, to) = LEVELS[level];
    smooth(from, to, distance)
}
/// Requests, finishes and evicts tiles for the current view; sets their opacity.
#[allow(clippy::too_many_arguments)]
pub fn stream(
    mut commands: Commands,
    game: Res<Game>,
    rig: Res<Rig>,
    raster: Option<Res<BaseRaster>>,
    style: Res<crate::landscape::MapStyle>,
    mut tiles: ResMut<Tiles>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut visibility: Query<&mut Visibility, With<MapTile>>,
) {
    let Some(raster) = raster else { return };
    if !crate::earth::enabled(&game.sim.world) {
        return;
    }
    tiles.frame += 1;
    let frame = tiles.frame;
    let visible = !game.detail && !matches!(style.mode, 1 | 4);
    let distance = rig.shown.max(0.1);
    let centre = Vec2::new(crate::camera::wrap_x(rig.target.x), rig.target.z);
    // Which tiles does the view need? Half-extent in map units, generously.
    let reach = distance * 1.15;
    let mut wanted = Vec::new();
    if visible {
        for (level, (size, from, _)) in LEVELS.iter().enumerate() {
            if distance >= *from {
                continue;
            }
            let units = (*size as f32) * 0.25;
            let (lo, hi) = (centre - Vec2::splat(reach), centre + Vec2::splat(reach));
            let cols = (360. / size) as i32;
            let (i0, i1) = (
                ((lo.x * 4. + 180.) / *size as f32).floor() as i32,
                ((hi.x * 4. + 180.) / *size as f32).floor() as i32,
            );
            let (j0, j1) = (
                ((85. + lo.y * 4.) / *size as f32).floor() as i32,
                ((85. + hi.y * 4.) / *size as f32).floor() as i32,
            );
            for j in j0.max(0)..=j1.min((143. / size) as i32) {
                for i in i0..=i1 {
                    let ix = i.rem_euclid(cols);
                    let middle = Vec2::new(
                        ((-180. + (f64::from(ix) + 0.5) * size) * 0.25) as f32,
                        ((f64::from(j) + 0.5) * size * 0.25 - 85. * 0.25) as f32,
                    );
                    wanted.push((level, ix, j, units, middle));
                }
            }
        }
    }
    // Start bakes, nearest first, within the in-flight budget.
    wanted.sort_by(|a, b| {
        let da = a.4.distance(centre);
        let db = b.4.distance(centre);
        a.0.cmp(&b.0).then(da.total_cmp(&db))
    });
    let mut flying = tiles
        .map
        .values()
        .filter(|s| matches!(s, State::Baking(_)))
        .count();
    let pool = AsyncComputeTaskPool::get();
    for (level, ix, iy, _, _) in &wanted {
        if flying >= IN_FLIGHT {
            break;
        }
        let key = (*level, *ix, *iy);
        if tiles.map.contains_key(&key) {
            if let Some(State::Ready { seen, .. }) = tiles.map.get_mut(&key) {
                *seen = frame;
            }
            continue;
        }
        let r = raster.clone();
        let (level, ix, iy) = (*level, *ix, *iy);
        let task = pool.spawn(async move { bake(&r.0, level, ix, iy) });
        tiles.map.insert(key, State::Baking(task));
        flying += 1;
    }
    for (level, ix, iy, _, _) in &wanted {
        if let Some(State::Ready { seen, .. }) = tiles.map.get_mut(&(*level, *ix, *iy)) {
            *seen = frame;
        }
    }
    // Finish baked tiles.
    let keys: Vec<_> = tiles.map.keys().copied().collect();
    for key in keys {
        let finished = match tiles.map.get_mut(&key) {
            Some(State::Baking(task)) => block_on(poll_once(task)),
            _ => None,
        };
        if let Some(image) = finished {
            let (level, ix, iy) = key;
            let material = materials.add(StandardMaterial {
                base_color_texture: Some(images.add(image)),
                base_color: Color::srgba(1., 1., 1., 0.),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            });
            let mesh = meshes.add(quad(level, ix, iy));
            let mut entities = Vec::new();
            for copy in [-1., 0., 1.] {
                entities.push(
                    commands
                        .spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            Transform::from_xyz(copy * WORLD_WIDTH, 0., 0.),
                            Visibility::Hidden,
                            MapTile,
                        ))
                        .id(),
                );
            }
            tiles.map.insert(
                key,
                State::Ready {
                    material,
                    entities,
                    seen: frame,
                },
            );
        }
    }
    // Opacity follows zoom; hidden when the map is not showing terrain.
    for (key, state) in &tiles.map {
        if let State::Ready { material, .. } = state
            && let Some(mut m) = materials.get_mut(material)
        {
            let alpha = if visible { fade(key.0, distance) } else { 0. };
            let color = Color::srgba(1., 1., 1., alpha);
            if m.base_color != color {
                m.base_color = color;
            }
        }
    }
    for mut v in &mut visibility {
        v.set_if_neq(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    // Evict tiles not wanted recently, beyond each level's budget.
    for (level, limit) in LIMITS.iter().enumerate() {
        let mut ready: Vec<_> = tiles
            .map
            .iter()
            .filter_map(|(k, s)| match s {
                State::Ready { seen, .. } if k.0 == level => Some((*k, *seen)),
                _ => None,
            })
            .collect();
        if ready.len() > *limit {
            ready.sort_by_key(|(_, seen)| *seen);
            for (key, _) in ready.iter().take(ready.len() - *limit) {
                if let Some(State::Ready { entities, .. }) = tiles.map.remove(key) {
                    for e in entities {
                        commands.entity(e).despawn();
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn flat() -> Raster {
        Raster {
            w: 4,
            h: 2,
            rgba: vec![140; 4 * 2 * 4],
            land: vec![255; 8],
        }
    }
    #[test]
    fn sea_is_transparent_and_land_is_painted() {
        let mut r = flat();
        r.land = vec![0; 8];
        assert_eq!(paint(&r, -30., 0.)[3], 0);
        let r = flat();
        assert_eq!(paint(&r, 20., 20.)[3], 255);
    }
    #[test]
    fn levels_fade_in_as_the_camera_approaches() {
        assert_eq!(fade(0, 60.), 0.);
        assert_eq!(fade(0, 10.), 1.);
        assert!(fade(2, 4.5) > 0. && fade(2, 4.5) < 1.);
    }
}
