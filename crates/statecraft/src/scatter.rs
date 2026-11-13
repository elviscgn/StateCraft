//! Biome-driven vegetation as data, streamed in chunks with distance LOD.
//!
//! Placements are deterministic functions of geography (land cover inside the regional
//! window, latitude and elevation elsewhere), clustered with value noise so forests have
//! clearings and edges instead of a uniform carpet. They carry no economic meaning.
//! Only chunks near the camera exist as entities, and far zoom draws a thinned,
//! enlarged subset, so entity count stays bounded at every scale.
use crate::{camera::Rig, ground::Land, kenney::Models, runtime::Game};
use bevy::prelude::*;
use statecraft_sim::terrain;
use std::collections::BTreeMap;

pub const KEYS: [&str; 3] = ["oak", "palm", "rock"];
const CHUNK: f32 = 2.5;
const SPACING: f32 = 0.12;

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub model: u8,
    pub at: Vec2,
    pub scale: f32,
    pub yaw: f32,
}
#[derive(Resource, Default)]
pub struct Scatter {
    chunks: BTreeMap<(i32, i32), Vec<Placement>>,
    revision: u64,
}
impl Scatter {
    pub fn len(&self) -> usize {
        self.chunks.values().map(Vec::len).sum()
    }
}
#[derive(Component)]
pub struct Chunk;
#[derive(Resource, Default)]
pub struct Streamed {
    level: u8,
    revision: u64,
    clearing: u64,
    center: Vec2,
    radius: f32,
}
pub(crate) fn hash(x: i32, z: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA6B) ^ salt;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.
}
pub(crate) fn noise(p: Vec2) -> f32 {
    let (x, z) = (p.x.floor(), p.y.floor());
    let (u, v) = (p.x - x, p.y - z);
    let (u, v) = (u * u * (3. - 2. * u), v * v * (3. - 2. * v));
    let (x, z) = (x as i32, z as i32);
    let a = hash(x, z, 1);
    let b = hash(x + 1, z, 1);
    let c = hash(x, z + 1, 1);
    let d = hash(x + 1, z + 1, 1);
    (a * (1. - u) + b * u) * (1. - v) + (c * (1. - u) + d * u) * v
}
pub(crate) fn fbm(p: Vec2) -> f32 {
    noise(p) * 0.55
        + noise(p * 2.1 + Vec2::splat(17.)) * 0.3
        + noise(p * 4.3 + Vec2::splat(41.)) * 0.15
}
/// Geographic character of a place: tree density, species hints, ground colour.
#[derive(Clone, Copy, Debug)]
pub struct Biome {
    pub density: f32,
    pub wet: bool,
    pub tropical: bool,
    pub height: f32,
    pub color: [f32; 3],
}
fn rgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255., g as f32 / 255., b as f32 / 255.]
}
/// Piecewise-linear lookup so the latitude model has no hard steps.
fn table(x: f32, points: &[(f32, f32)]) -> f32 {
    let mut last = points[0];
    for &(px, py) in points {
        if x <= px {
            let t = ((x - last.0) / (px - last.0).max(1e-6)).clamp(0., 1.);
            return last.1 + (py - last.1) * t;
        }
        last = (px, py);
    }
    last.1
}
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] * (1. - t) + b[i] * t)
}
/// Latitude-and-elevation model used worldwide and as the fallback around detailed data.
fn zonal(lat: f64) -> (f32, [f32; 3]) {
    let l = lat.abs() as f32;
    let density = table(
        l,
        &[
            (0., 0.85),
            (10., 0.8),
            (22., 0.35),
            (32., 0.28),
            (44., 0.7),
            (62., 0.5),
            (75., 0.12),
        ],
    );
    let stops = [
        (0., rgb(60, 90, 52)),
        (12., rgb(80, 100, 58)),
        (24., rgb(138, 128, 82)),
        (32., rgb(150, 134, 92)),
        (44., rgb(78, 98, 60)),
        (62., rgb(88, 100, 84)),
        (75., rgb(150, 156, 150)),
    ];
    let mut color = stops[0].1;
    let mut last = stops[0];
    for s in stops {
        if l <= s.0 {
            color = lerp3(
                last.1,
                s.1,
                ((l - last.0) / (s.0 - last.0).max(1e-6)).clamp(0., 1.),
            );
            break;
        }
        last = s;
        color = s.1;
    }
    (density, color)
}
pub fn biome(lon: f64, lat: f64) -> Biome {
    let height = terrain::metres(lon, lat) as f32;
    let tropical = lat.abs() < 14.;
    let (zone_density, zone_color) = zonal(lat);
    let mut b = Biome {
        density: zone_density,
        wet: false,
        tropical,
        height,
        color: zone_color,
    };
    if let Some(cover) = terrain::landcover(lon, lat) {
        let (density, wet, color) = match cover {
            10 => (0.95, false, rgb(64, 88, 54)),
            95 => (0.85, true, rgb(58, 92, 74)),
            90 => (0.45, true, rgb(70, 98, 78)),
            20 => (0.38, false, rgb(112, 112, 68)),
            30 => (0.2, false, rgb(112, 124, 70)),
            40 => (0.1, false, rgb(150, 142, 82)),
            50 => (0.12, false, rgb(128, 122, 108)),
            60 => (0.03, false, rgb(160, 144, 112)),
            _ => (0.25, false, rgb(104, 114, 68)),
        };
        // Detailed land cover fades into the zonal model over a degree at the window edge.
        let edge = (lon - 36.).min(41. - lon).min(lat + 9.).min(-3. - lat) as f32;
        let t = (edge.clamp(0., 1.)).powi(2) * (3. - 2. * edge.clamp(0., 1.));
        b.density = zone_density * (1. - t) + density * t;
        b.color = lerp3(zone_color, color, t);
        b.wet = wet && t > 0.5;
    }
    if height > 2800. {
        b.density *= 0.15;
        let snow = ((height - 2800.) / 2500.).clamp(0., 0.6);
        b.color = std::array::from_fn(|i| b.color[i] * (1. - snow) + 0.85 * snow);
    }
    b
}
/// Hillshade multiplier from coarse real elevation (about 0.8 to 1.2).
pub fn hillshade(lon: f64, lat: f64) -> f32 {
    let d = 0.2;
    let per = |a: f64, b: f64| (terrain::metres(lon + a, lat + b) as f32).max(0.);
    let dx = (per(-d, 0.) - per(d, 0.)) / 44_000.;
    let dz = (per(0., d) - per(0., -d)) / 44_000.;
    let n = Vec3::new(dx * 9., 1., dz * 9.).normalize();
    0.82 + 0.4 * n.dot(Vec3::new(-0.5, 0.8, 0.3).normalize()).max(0.)
}
pub fn generate(land: &Land) -> Scatter {
    let mut scatter = Scatter::default();
    for island in &land.islands {
        let (lo, hi) = island.bounds();
        let cols = ((hi.x - lo.x) / SPACING).ceil() as i32;
        let rows = ((hi.y - lo.y) / SPACING).ceil() as i32;
        for y in 0..rows {
            for x in 0..cols {
                let jitter = Vec2::new(hash(x, y, 11), hash(x, y, 13));
                let at = lo + (Vec2::new(x as f32, y as f32) + jitter) * SPACING;
                if land.land_at(at) != Some(island.province)
                    || land.shore(at) < 0.08
                    || land.wet(at)
                    || crate::towns::built(land, at)
                {
                    continue;
                }
                let geo = land.geo(at) * 4.;
                let b = biome(f64::from(geo.x), f64::from(-geo.y));
                let (density, wet, height) = (b.density, b.wet, b.height);
                // Clusters and clearings: forests are patches, not a lattice.
                let patch = ((fbm(at * 0.55) - 0.32) * 3.2).clamp(0., 1.);
                let chance = density * (0.02 + 2.4 * crate::surface::smooth(0.42, 0.78, patch));
                let roll = hash(x, y, 17);
                if roll > chance {
                    continue;
                }
                let kind = hash(x, y, 19);
                let model = if height > 1800. && kind < 0.5 || kind > 0.96 {
                    2
                } else if wet
                    || (b.tropical && kind < 0.22)
                    || (land.shore(at) < 0.35 && kind < 0.6)
                {
                    1
                } else {
                    0
                };
                // Trees about 1.2 to 1.6 times a two-storey house (0.045 tall), so
                // woods frame towns instead of towering over them.
                let scale = match model {
                    2 => 0.025 + hash(x, y, 23) * 0.018,
                    _ => 0.04 + hash(x, y, 23) * 0.016 + patch * 0.008,
                };
                let key = ((at.x / CHUNK).floor() as i32, (at.y / CHUNK).floor() as i32);
                scatter.chunks.entry(key).or_default().push(Placement {
                    model,
                    at,
                    scale,
                    yaw: hash(x, y, 29) * std::f32::consts::TAU,
                });
            }
        }
    }
    scatter
}
fn level_for(distance: f32) -> u8 {
    if distance < 5. {
        0
    } else if distance < 24. {
        1
    } else {
        // Beyond this the baked canopy texture carries the forest; no 3D trees.
        2
    }
}
/// Spawns exactly the chunks the camera can see at the current LOD.
#[allow(clippy::too_many_arguments)]
pub fn stream(
    mut commands: Commands,
    game: Res<Game>,
    rig: Res<Rig>,
    models: Res<Models>,
    scatter: Res<Scatter>,
    land: Res<Land>,
    clearing: Res<crate::clearing::Clearing>,
    mut streamed: ResMut<Streamed>,
    chunks: Query<(Entity, &Chunk)>,
    root: Query<Entity, With<crate::ground::GroundRoot>>,
) {
    if !game.detail {
        return;
    }
    let Some(root) = root.iter().next() else {
        return;
    };
    let level = level_for(rig.distance);
    let radius = rig.distance * 1.5 / rig.pitch.sin().max(0.4) + CHUNK;
    let center = Vec2::new(rig.target.x, rig.target.z);
    let cleared = game.ground_country == game.sim.world.player();
    let clearing_revision = if cleared { clearing.revision } else { 0 };
    let stale = streamed.level != level
        || streamed.clearing != clearing_revision
        || streamed.revision != scatter.revision
        || chunks.is_empty() != (scatter.len() == 0)
        || center.distance(streamed.center) > radius * 0.25
        || (radius - streamed.radius).abs() > radius * 0.3;
    if !stale {
        return;
    }
    for (entity, _) in &chunks {
        commands.entity(entity).despawn();
    }
    let (stride, enlarge) = match level {
        0 => (1, 1.),
        1 => (3, 1.5),
        _ => (usize::MAX, 1.),
    };
    // Bound live vegetation even in a very large national frame.
    let mut live_trees = 0;
    for (key, list) in &scatter.chunks {
        let middle = (Vec2::new(key.0 as f32, key.1 as f32) + Vec2::splat(0.5)) * CHUNK;
        if middle.distance(center) > radius + CHUNK {
            continue;
        }
        commands
            .spawn((
                Transform::default(),
                Visibility::default(),
                Chunk,
                ChildOf(root),
            ))
            .with_children(|chunk| {
                for (i, p) in list.iter().enumerate() {
                    if stride == usize::MAX || i % stride != 0 || live_trees >= 6000 {
                        continue;
                    }
                    if cleared && clearing.contains(p.at) {
                        continue;
                    }
                    live_trees += 1;
                    let model = models.get(KEYS[p.model as usize]);
                    let transform = Transform::from_xyz(p.at.x, land.height(p.at), p.at.y)
                        .with_rotation(Quat::from_rotation_y(p.yaw))
                        .with_scale(Vec3::splat(p.scale * enlarge));
                    for (mesh, material) in &model.parts {
                        chunk.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            transform,
                        ));
                    }
                }
            });
    }
    streamed.level = level;
    streamed.revision = scatter.revision;
    streamed.clearing = clearing_revision;
    streamed.center = center;
    streamed.radius = radius;
}
pub fn install(commands: &mut Commands, mut scatter: Scatter, revision: u64) {
    scatter.revision = revision;
    commands.insert_resource(scatter);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placement_is_deterministic_and_clustered() {
        let a = (0..200).map(|i| hash(i, 7, 3)).collect::<Vec<_>>();
        let b = (0..200).map(|i| hash(i, 7, 3)).collect::<Vec<_>>();
        assert_eq!(a, b);
        // Value noise is continuous: neighbouring samples differ by little.
        let step = (noise(Vec2::new(3.2, 4.1)) - noise(Vec2::new(3.21, 4.1))).abs();
        assert!(step < 0.05);
    }
    #[test]
    fn biome_density_follows_geography() {
        // Congo basin forest is dense; high Sahara latitudes are arid; peaks thin out.
        let forest = biome(23., -2.).density;
        let desert = biome(15., 24.).density;
        assert!(forest > desert, "{forest} vs {desert}");
        assert!(biome(37., -3.07).density < 1.);
        assert!(hillshade(37.3, -3.07) > 0.7);
    }
}
