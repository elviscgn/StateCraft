//! Presentation terrain derived from stable domain territories. No economic state lives here.
use crate::{camera::Rig, runtime::Game};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use statecraft_sim::World;

#[derive(Resource)]
pub struct MapStyle {
    pub(crate) mode: u8,
    pub(crate) resource_filter: Option<crate::earth::ResourceFamily>,
    bucket: i32,
    selected: u16,
    owners: Vec<u16>,
    revision: u64,
}
impl Default for MapStyle {
    fn default() -> Self {
        Self {
            mode: 1,
            resource_filter: None,
            bucket: -1,
            selected: 0,
            owners: Vec::new(),
            revision: 0,
        }
    }
}
#[derive(Component)]
pub struct Patch {
    pub province: usize,
    pub mesh: Handle<Mesh>,
    natural: Vec<[f32; 4]>,
    relief: Vec<f32>,
}
#[derive(Component)]
pub struct Regional;
#[derive(Component)]
pub struct LocalGround;

pub fn contains(p: Vec2, poly: &[[i32; 2]]) -> bool {
    let mut hit = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let a = Vec2::from_array(poly[i].map(|v| v as f32 / 100.));
        let b = Vec2::from_array(poly[j].map(|v| v as f32 / 100.));
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            hit = !hit;
        }
        j = i;
    }
    hit
}
// Fixed lattice noise: no trig waves or random state, and no dependency on ownership.
fn hash(x: i32, z: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x8da6_b343) ^ (z as u32).wrapping_mul(0xd816_3841);
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb_352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846c_a68b);
    n ^= n >> 16;
    (n & 0x00ff_ffff) as f32 / 16_777_215. * 2. - 1.
}
fn noise(x: f32, z: f32) -> f32 {
    let ix = x.floor() as i32;
    let iz = z.floor() as i32;
    let smooth = |v: f32| v * v * v * (v * (v * 6. - 15.) + 10.);
    let u = smooth(x - x.floor());
    let v = smooth(z - z.floor());
    let a = hash(ix, iz) * (1. - u) + hash(ix + 1, iz) * u;
    let b = hash(ix, iz + 1) * (1. - u) + hash(ix + 1, iz + 1) * u;
    a * (1. - v) + b * v
}
fn fbm(p: Vec2) -> f32 {
    noise(p.x, p.y) * 0.57
        + noise(p.x * 2.07 + 13.4, p.y * 2.07 - 7.2) * 0.28
        + noise(p.x * 4.17 - 4.8, p.y * 4.17 + 21.5) * 0.15
}
fn river(t: f32) -> Vec2 {
    Vec2::new(
        -0.7 + (t * 7.).sin() * 0.65 + (t * 19.).sin() * 0.13,
        -7.5 + t * 18.,
    )
}
fn outer_edges(w: &World) -> Vec<(Vec2, Vec2)> {
    let mut edges = Vec::new();
    for p in &w.provinces {
        for i in 0..p.polygon.len() {
            let a = p.polygon[i];
            let b = p.polygon[(i + 1) % p.polygon.len()];
            let shared = w.provinces.iter().filter(|q| q.id != p.id).any(|q| {
                q.polygon
                    .windows(2)
                    .any(|e| (e[0] == a && e[1] == b) || (e[0] == b && e[1] == a))
                    || ((q.polygon[0] == a && q.polygon[q.polygon.len() - 1] == b)
                        || (q.polygon[0] == b && q.polygon[q.polygon.len() - 1] == a))
            });
            if !shared {
                edges.push((
                    Vec2::from_array(a.map(|v| v as f32 / 100.)),
                    Vec2::from_array(b.map(|v| v as f32 / 100.)),
                ));
            }
        }
    }
    edges
}
fn distance(p: Vec2, edges: &[(Vec2, Vec2)]) -> f32 {
    edges
        .iter()
        .map(|(a, b)| {
            let d = *b - *a;
            let t = ((p - *a).dot(d) / d.length_squared()).clamp(0., 1.);
            p.distance(*a + d * t)
        })
        .fold(100., f32::min)
}
fn elevation(p: Vec2, d: f32) -> f32 {
    let inlets = 2.4 * (-((p.x + 12.6).powi(2) / 2.8 + (p.y + 0.5).powi(2) / 5.)).exp()
        + 2.1 * (-((p.x - 13.4).powi(2) / 5. + (p.y - 4.6).powi(2) / 2.)).exp()
        + 2.0 * (-((p.x + 4.8).powi(2) / 2.4 + (p.y - 10.3).powi(2) / 4.)).exp()
        + 1.5 * (-((p.x - 0.5).powi(2) / 3. + (p.y + 10.7).powi(2) / 3.)).exp();
    let coast =
        d - 0.22 - (fbm(p * 0.8) + 1.) * 0.42 - (noise(p.x * 3.1, p.y * 3.1) + 1.) * 0.11 - inlets;
    if coast < 0. {
        return coast * 0.16 - 0.035;
    }
    let warped = p + Vec2::new(
        noise(p.x * 0.23 + 9., p.y * 0.23),
        noise(p.x * 0.21, p.y * 0.21 + 18.),
    ) * 1.7;
    let spine = (-((warped.x - 4.8 + warped.y * 0.28) / 2.5).powi(2)).exp()
        * (-((p.y + 4.5) / 7.8).powi(2)).exp();
    let ridged = (1. - noise(warped.x * 0.9, warped.y * 0.9).abs()) * 0.56
        + (1. - noise(warped.x * 1.83 + 3.1, warped.y * 1.83).abs()) * 0.29
        + (1. - noise(warped.x * 3.7, warped.y * 3.7 - 2.8).abs()) * 0.15;
    let mountains = spine * (0.52 + ridged.powf(2.2) * 2.35);
    let western_hills = (-((p.x + 9.) / 3.4).powi(2) - ((p.y + 3.8) / 3.8).powi(2)).exp()
        * (0.35 + fbm(warped * 1.1).abs() * 0.8);
    let rolling = 0.24 + fbm(warped * 0.52) * 0.18 + fbm(p * 2.3) * 0.045;
    let t = (coast / 1.15).clamp(0., 1.);
    let shore = t * t * (3. - 2. * t);
    // A shallow valley gives the authored river a place in the relief.
    let rt = ((p.y + 7.5) / 18.).clamp(0., 1.);
    let valley = (-((p.x - river(rt).x) / 0.65).powi(2)).exp() * 0.08;
    shore * (rolling + mountains + western_hills - valley) - 0.035
}
pub fn height(w: &World, p: Vec2) -> f32 {
    if crate::earth::enabled(w) {
        return crate::earth::height(p);
    }
    if !w.provinces.iter().any(|r| contains(p, &r.polygon)) {
        return -0.3;
    }
    elevation(p, distance(p, &outer_edges(w)))
}
fn mesh(vertices: Vec<[f32; 3]>, colors: Vec<[f32; 4]>) -> Mesh {
    indexed_mesh(vertices, colors).0
}
fn indexed_mesh(vertices: Vec<[f32; 3]>, colors: Vec<[f32; 4]>) -> (Mesh, Vec<usize>) {
    // Share equal vertices while preserving colour seams (borders, roofs, fields).
    // This work happens only at map creation, not on simulation/render frames.
    let mut lookup = std::collections::HashMap::new();
    let mut unique = Vec::new();
    let mut palette = Vec::new();
    let mut indices = Vec::with_capacity(vertices.len());
    let mut sources = Vec::new();
    for (source, (v, c)) in vertices.into_iter().zip(colors).enumerate() {
        let key = (v.map(f32::to_bits), c.map(f32::to_bits));
        let index = *lookup.entry(key).or_insert_with(|| {
            let index = unique.len() as u32;
            sources.push(source);
            unique.push(v);
            palette.push(linear(c));
            index
        });
        indices.push(index);
    }
    let n = unique.len();
    let result = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, unique)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, palette)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; n])
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
    .with_inserted_indices(bevy::mesh::Indices::U32(indices));
    (result, sources)
}
// Mesh vertex colours are linear; authoring palettes and political colours are sRGB.
fn linear(c: [f32; 4]) -> [f32; 4] {
    Color::srgba(c[0], c[1], c[2], c[3])
        .to_linear()
        .to_f32_array()
}
fn color(p: Vec2, h: f32) -> [f32; 4] {
    let wet = fbm(p * 0.34 + Vec2::new(21., 7.));
    let grain = fbm(p * 9.) * 0.045;
    let c = if h < 0.015 {
        [0.28, 0.54, 0.52]
    } else if h < 0.075 {
        [0.68, 0.66, 0.45]
    } else if h > 2.55 + fbm(p * 2.) * 0.28 {
        [0.83, 0.85, 0.80]
    } else if h > 1.25 + wet * 0.25 {
        let rock = fbm(p * 2.7) * 0.10;
        [0.48 + rock, 0.46 + rock, 0.39 + rock]
    } else if h > 0.75 {
        [0.34 + wet * 0.1, 0.40 + wet * 0.07, 0.27]
    } else {
        let dry = ((p.x - 4.) / 14. + (p.y + 2.) / 30. - wet * 0.7).clamp(0., 1.);
        [
            0.21 + dry * 0.29 + wet * 0.05,
            0.37 + dry * 0.13,
            0.20 + dry * 0.04,
        ]
    };
    let beach = [0.66, 0.64, 0.44];
    let t = ((h - 0.04) / 0.105).clamp(0., 1.);
    let t = t * t * (3. - 2. * t);
    [
        beach[0] * (1. - t) + (c[0] + grain) * t,
        beach[1] * (1. - t) + (c[1] + grain) * t,
        beach[2] * (1. - t) + (c[2] + grain) * t,
        1.,
    ]
}
fn ribbon(
    out: &mut Vec<[f32; 3]>,
    cols: &mut Vec<[f32; 4]>,
    a: Vec3,
    b: Vec3,
    width: f32,
    c: [f32; 4],
) {
    let side = Vec3::new(-(b - a).z, 0., (b - a).x).normalize_or_zero() * width;
    out.extend([
        (a - side).to_array(),
        (a + side).to_array(),
        (b + side).to_array(),
        (a - side).to_array(),
        (b + side).to_array(),
        (b - side).to_array(),
    ]);
    cols.extend([c; 6]);
}

// Peripheral land gives this regional slice a place in a larger world. These
// silhouettes are deliberately outside the playable territories, not new nations.
const PERIPHERY: [(Vec2, Vec2, f32); 5] = [
    (Vec2::new(19., -48.), Vec2::new(40., 30.), 1.4),
    (Vec2::new(-19.2, 2.4), Vec2::new(1.4, 2.2), 0.55),
    (Vec2::new(-17.5, 6.3), Vec2::new(0.9, 1.25), 0.32),
    (Vec2::new(-20.2, 8.4), Vec2::new(1.2, 0.65), 0.27),
    (Vec2::new(19.6, 8.0), Vec2::new(0.8, 1.2), 0.42),
];
fn peripheral_coast(p: Vec2) -> (f32, f32) {
    let mut height: f32 = -1.;
    let mut shore: f32 = 100.;
    for (center, radius, peak) in PERIPHERY {
        let q = (p - center) / radius;
        let r = q.length() + fbm(p * 0.8) * 0.12 + fbm(p * 2.5) * 0.035;
        height = height.max((1. - r) * peak + fbm(p * 1.4) * 0.08);
        shore = shore.min((r - 1.).abs() * radius.min_element());
    }
    (height, shore)
}

fn building(
    out: &mut Vec<[f32; 3]>,
    cols: &mut Vec<[f32; 4]>,
    at: Vec3,
    size: Vec3,
    roof: [f32; 4],
) {
    let v = [
        Vec3::new(-size.x, 0., -size.z),
        Vec3::new(size.x, 0., -size.z),
        Vec3::new(size.x, 0., size.z),
        Vec3::new(-size.x, 0., size.z),
        Vec3::new(-size.x, size.y, -size.z),
        Vec3::new(size.x, size.y, -size.z),
        Vec3::new(size.x, size.y, size.z),
        Vec3::new(-size.x, size.y, size.z),
        Vec3::new(0., size.y + size.x * 0.65, -size.z),
        Vec3::new(0., size.y + size.x * 0.65, size.z),
    ];
    for (face, tri) in [
        [0, 5, 1],
        [0, 4, 5],
        [1, 6, 2],
        [1, 5, 6],
        [2, 7, 3],
        [2, 6, 7],
        [3, 4, 0],
        [3, 7, 4],
        [4, 9, 8],
        [4, 7, 9],
        [8, 9, 6],
        [8, 6, 5],
        [4, 8, 5],
        [7, 6, 9],
    ]
    .iter()
    .enumerate()
    {
        for i in tri {
            out.push((at + v[*i]).to_array());
            let light = if face % 4 < 2 { 0.85 } else { 1. };
            let c = if face >= 8 {
                roof
            } else {
                [0.76, 0.69, 0.53, 1.]
            };
            cols.push([c[0] * light, c[1] * light, c[2] * light, 1.]);
        }
    }
}

pub fn spawn(
    root: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    w: &World,
) {
    let started = std::time::Instant::now();
    let edges = outer_edges(w);
    let white = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        ..default()
    });
    let mut positions = vec![Vec::new(); w.provinces.len()];
    let mut colors: Vec<Vec<[f32; 4]>> = vec![Vec::new(); w.provinces.len()];
    let mut relief = vec![Vec::new(); w.provinces.len()];
    let step = 0.12;
    const NX: usize = 300;
    const NZ: usize = 250;
    // Cache samples once, including a one-cell normal halo. Shared vertices then
    // receive identical height/colour on province seams without repeated noise work.
    let stride = NX + 3;
    let point = |x: usize, z: usize| {
        Vec2::new(-17. + (x as f32 - 1.) * step, -14. + (z as f32 - 1.) * step)
    };
    let heights: Vec<f32> = (0..(NZ + 3) * stride)
        .map(|i| {
            let p = point(i % stride, i / stride);
            elevation(p, distance(p, &edges))
        })
        .collect();
    for iz in 0..NZ {
        for ix in 0..NX {
            let p = point(ix + 1, iz + 1);
            let Some(owner) = w
                .provinces
                .iter()
                .position(|r| contains(p + Vec2::splat(step * 0.5), &r.polygon))
            else {
                continue;
            };
            for (dx, dz) in [(0, 0), (1, 1), (1, 0), (0, 0), (0, 1), (1, 1)] {
                let index = (iz + 1 + dz) * stride + ix + 1 + dx;
                let q = point(ix + 1 + dx, iz + 1 + dz);
                let h = heights[index];
                let normal = Vec3::new(
                    heights[index - 1] - heights[index + 1],
                    step * 2.,
                    heights[index - stride] - heights[index + stride],
                )
                .normalize();
                let shade =
                    0.46 + 0.54 * normal.dot(Vec3::new(-0.55, 0.85, 0.25).normalize()).max(0.);
                let mut c = color(q, h);
                for value in &mut c[..3] {
                    *value *= shade;
                }
                positions[owner].push([q.x, h, q.y]);
                colors[owner].push(c);
                relief[owner].push(shade);
            }
        }
    }
    let terrain_vertices: usize = positions.iter().map(Vec::len).sum();
    let mut terrain_unique_vertices = 0;
    for (i, verts) in positions.into_iter().enumerate() {
        let (terrain, sources) = indexed_mesh(verts, colors[i].clone());
        let natural = sources.iter().map(|s| colors[i][*s]).collect();
        let unique_relief = sources.iter().map(|s| relief[i][*s]).collect();
        terrain_unique_vertices += terrain.count_vertices();
        let handle = meshes.add(terrain);
        root.spawn((
            Mesh3d(handle.clone()),
            MeshMaterial3d(white.clone()),
            Patch {
                province: i,
                mesh: handle,
                natural,
                relief: unique_relief,
            },
        ));
    }
    let mut context = Vec::new();
    let mut context_colors = Vec::new();
    for z in 0..334 {
        for x in 0..334 {
            let p = Vec2::new(-40. + x as f32 * 0.3, -80. + z as f32 * 0.3);
            if peripheral_coast(p).0 < -0.12 {
                continue;
            }
            for o in [
                Vec2::ZERO,
                Vec2::ONE,
                Vec2::X,
                Vec2::ZERO,
                Vec2::Y,
                Vec2::ONE,
            ] {
                let q = p + o * 0.3;
                let h = peripheral_coast(q).0;
                let normal = Vec3::new(
                    peripheral_coast(q - Vec2::X * 0.1).0 - peripheral_coast(q + Vec2::X * 0.1).0,
                    0.2,
                    peripheral_coast(q - Vec2::Y * 0.1).0 - peripheral_coast(q + Vec2::Y * 0.1).0,
                )
                .normalize();
                let light = 0.55 + 0.45 * normal.dot(Vec3::new(-0.5, 0.8, 0.3).normalize()).max(0.);
                let mut c = color(q, h);
                // Atmospheric distance softens the distant mainland, not the islands.
                let haze = if q.y < -13. { 0.24 } else { 0. };
                for i in 0..3 {
                    c[i] = c[i] * light * (1. - haze) + [0.12, 0.28, 0.34][i] * haze;
                }
                context.push([q.x, h, q.y]);
                context_colors.push(c);
            }
        }
    }
    root.spawn((
        Mesh3d(meshes.add(mesh(context, context_colors))),
        MeshMaterial3d(white.clone()),
    ));
    let mut cities = Vec::new();
    let mut cc = Vec::new();
    let mut fields = Vec::new();
    let mut field_colors = Vec::new();
    for settlement in &w.settlements {
        let province = &w.provinces[settlement.province.0 as usize];
        let center = Vec2::from_array(settlement.position.map(|v| v as f32 / 100.));
        let count = (settlement.population / 9).clamp(24, 90) as usize;
        // A compact centre, irregular edges, and varied roofs read as a town rather
        // than identical map tokens. Population controls its baseline footprint.
        for i in 0..count {
            let ring = (i as f32).sqrt() * 0.105;
            let angle = i as f32 * 2.399_963;
            let p = center
                + Vec2::new(angle.cos(), angle.sin()) * ring
                + Vec2::new(hash(i as i32, 17), hash(i as i32, 28)) * 0.025;
            let h = elevation(p, distance(p, &edges));
            let size = Vec3::new(
                0.055 + hash(i as i32, 8).abs() * 0.025,
                0.07 + hash(i as i32, 13).abs() * 0.10,
                0.075,
            );
            building(
                &mut cities,
                &mut cc,
                Vec3::new(p.x, h + 0.015, p.y),
                size,
                if i % 4 == 0 {
                    [0.27, 0.31, 0.32, 1.]
                } else {
                    [0.47, 0.27, 0.18, 1.]
                },
            );
        }
        // Installed industry adds a modest industrial edge, using the same domain
        // province identity as the detailed construction scene.
        let industry = province
            .industries
            .iter()
            .skip(1)
            .map(|v| usize::from(*v))
            .sum::<usize>();
        for i in 0..industry.min(6) {
            let p = center + Vec2::new(0.75 + i as f32 * 0.22, 0.25);
            let h = elevation(p, distance(p, &edges));
            building(
                &mut cities,
                &mut cc,
                Vec3::new(p.x, h, p.y),
                Vec3::new(0.095, 0.16, 0.16),
                [0.22, 0.26, 0.27, 1.],
            );
            building(
                &mut cities,
                &mut cc,
                Vec3::new(p.x + 0.06, h, p.y - 0.1),
                Vec3::new(0.023, 0.38, 0.025),
                [0.36, 0.26, 0.20, 1.],
            );
        }
        if province.fertile {
            for z in -4..=4_i32 {
                for x in -4..=4_i32 {
                    let offset = Vec2::new(x as f32 * 0.48, z as f32 * 0.42);
                    if offset.length() < 0.9 || offset.length() > 2.1 || hash(x + 29, z + 47) < -0.4
                    {
                        continue;
                    }
                    let p = center + offset;
                    let corners = [
                        p + Vec2::new(-0.21, -0.17),
                        p + Vec2::new(0.21, -0.17),
                        p + Vec2::new(0.23, 0.17),
                        p + Vec2::new(-0.19, 0.17),
                    ];
                    let hs = corners.map(|q| elevation(q, distance(q, &edges)));
                    if hs.iter().any(|h| *h < 0.1 || *h > 0.65) {
                        continue;
                    }
                    let shade = hash(x + 37, z + 91) * 0.08;
                    let c = if (x + z).rem_euclid(3) == 0 {
                        [0.44 + shade, 0.39 + shade, 0.22, 1.]
                    } else {
                        [0.56 + shade, 0.53 + shade, 0.28 + shade, 1.]
                    };
                    for iz in 0..4 {
                        for ix in 0..4 {
                            for (dx, dz) in [(0, 0), (1, 1), (1, 0), (0, 0), (0, 1), (1, 1)] {
                                let u = (ix + dx) as f32 / 4.;
                                let v = (iz + dz) as f32 / 4.;
                                let q = corners[0]
                                    .lerp(corners[1], u)
                                    .lerp(corners[3].lerp(corners[2], u), v);
                                fields.push([q.x, elevation(q, distance(q, &edges)) + 0.028, q.y]);
                                field_colors.push(c);
                            }
                        }
                    }
                }
            }
        }
    }
    root.spawn((
        Mesh3d(meshes.add(mesh(cities, cc))),
        MeshMaterial3d(white.clone()),
    ));
    root.spawn((
        Mesh3d(meshes.add(mesh(fields, field_colors))),
        MeshMaterial3d(white.clone()),
        Regional,
    ));
    // Boundaries are draped over terrain. Coastlines are left to the land/water transition.
    let mut lines = Vec::new();
    let mut lc = Vec::new();
    for p in &w.provinces {
        for i in 0..p.polygon.len() {
            let a = p.polygon[i];
            let b = p.polygon[(i + 1) % p.polygon.len()];
            let other = w
                .provinces
                .iter()
                .find(|q| q.id.0 > p.id.0 && q.polygon.contains(&a) && q.polygon.contains(&b));
            let Some(other) = other else {
                continue;
            };
            let a = Vec2::from_array(a.map(|v| v as f32 / 100.));
            let b = Vec2::from_array(b.map(|v| v as f32 / 100.));
            let national = p.owner != other.owner;
            let steps = (a.distance(b) / 0.14).ceil() as usize;
            for j in 0..steps {
                let x = a.lerp(b, j as f32 / steps as f32);
                let y = a.lerp(b, (j + 1) as f32 / steps as f32);
                if elevation(x, distance(x, &edges)) < 0.03
                    || elevation(y, distance(y, &edges)) < 0.03
                {
                    continue;
                }
                let a = Vec3::new(x.x, elevation(x, distance(x, &edges)) + 0.07, x.y);
                let b = Vec3::new(y.x, elevation(y, distance(y, &edges)) + 0.07, y.y);
                ribbon(
                    &mut lines,
                    &mut lc,
                    a,
                    b,
                    if national { 0.052 } else { 0.016 },
                    [0.12, 0.18, 0.16, 1.],
                );
                if national {
                    ribbon(
                        &mut lines,
                        &mut lc,
                        a + Vec3::Y * 0.008,
                        b + Vec3::Y * 0.008,
                        0.022,
                        [0.88, 0.81, 0.58, 1.],
                    );
                }
            }
        }
    }
    root.spawn((
        Mesh3d(meshes.add(mesh(lines, lc))),
        MeshMaterial3d(white.clone()),
    ));
    // Rivers and transport corridors are small shared ribbon meshes, not segment entities.
    let mut lines = Vec::new();
    let mut lc = Vec::new();
    for j in 0..180 {
        let t = j as f32 / 180.;
        let u = (j + 1) as f32 / 180.;
        let path = river;
        let a = path(t);
        let b = path(u);
        ribbon(
            &mut lines,
            &mut lc,
            Vec3::new(a.x, elevation(a, distance(a, &edges)) + 0.025, a.y),
            Vec3::new(b.x, elevation(b, distance(b, &edges)) + 0.035, b.y),
            0.018 + t * 0.055,
            [0.18, 0.39, 0.43, 1.],
        );
    }
    root.spawn((
        Mesh3d(meshes.add(mesh(lines, lc))),
        MeshMaterial3d(white.clone()),
    ));
    let mut forest = Vec::new();
    let mut fc = Vec::new();
    for z in 0..100 {
        for x in 0..120 {
            let p = Vec2::new(
                -14. + x as f32 * 0.25 + noise(x as f32 * 17., z as f32 * 23.) * 0.19,
                -11. + z as f32 * 0.25 + noise(x as f32 * 31., z as f32 * 11.) * 0.19,
            );
            if fbm(p * 0.65 + Vec2::splat(31.)) < -0.06
                || !w.provinces.iter().any(|r| contains(p, &r.polygon))
                || w.provinces.iter().any(|r| {
                    p.distance(Vec2::from_array(r.center.map(|v| v as f32 / 100.)))
                        < if r.fertile { 2.15 } else { 1.15 }
                })
            {
                continue;
            }
            let h = elevation(p, distance(p, &edges));
            if !(0.18..1.25).contains(&h) {
                continue;
            }
            let center = Vec3::new(p.x, h, p.y);
            let size = 0.065 + hash(x, z).abs() * 0.055;
            let tall = if h > 0.65 { 3.1 } else { 1.65 };
            let top = center + Vec3::Y * size * tall;
            // A broad lower crown and sloped shoulder avoids identical pyramids.
            for side in 0..6 {
                let a = side as f32 * std::f32::consts::TAU / 6.;
                let b = a + std::f32::consts::TAU / 6.;
                let low_a = center + Vec3::new(a.cos() * size, size * 0.45, a.sin() * size);
                let low_b = center + Vec3::new(b.cos() * size, size * 0.45, b.sin() * size);
                let shoulder_a = center
                    + Vec3::new(
                        a.cos() * size * 0.70,
                        size * tall * 0.75,
                        a.sin() * size * 0.70,
                    );
                let shoulder_b = center
                    + Vec3::new(
                        b.cos() * size * 0.70,
                        size * tall * 0.75,
                        b.sin() * size * 0.70,
                    );
                forest.extend([
                    low_a.to_array(),
                    shoulder_a.to_array(),
                    low_b.to_array(),
                    low_b.to_array(),
                    shoulder_a.to_array(),
                    shoulder_b.to_array(),
                    shoulder_a.to_array(),
                    top.to_array(),
                    shoulder_b.to_array(),
                ]);
                let light = 0.82 + a.cos() * 0.16 + hash(x + 411, z).abs() * 0.18;
                fc.extend([[0.13 * light, 0.27 * light, 0.14 * light, 1.]; 9]);
            }
        }
    }
    let mut roads = Vec::new();
    let mut rc = Vec::new();
    for country in &w.countries {
        let provinces: Vec<_> = w
            .provinces
            .iter()
            .filter(|p| p.owner == country.id)
            .collect();
        for pair in provinces.windows(2) {
            let a = Vec2::from_array(pair[0].center.map(|v| v as f32 / 100.));
            let b = Vec2::from_array(pair[1].center.map(|v| v as f32 / 100.));
            for j in 0..80 {
                let path = |t: f32| a.lerp(b, t) + Vec2::new((t * 13.).sin() * 0.16, 0.);
                let x = path(j as f32 / 80.);
                let y = path((j + 1) as f32 / 80.);
                ribbon(
                    &mut roads,
                    &mut rc,
                    Vec3::new(x.x, elevation(x, distance(x, &edges)) + 0.04, x.y),
                    Vec3::new(y.x, elevation(y, distance(y, &edges)) + 0.04, y.y),
                    0.034,
                    [0.66, 0.61, 0.45, 1.],
                );
            }
        }
    }
    root.spawn((
        Mesh3d(meshes.add(mesh(roads, rc))),
        MeshMaterial3d(white.clone()),
        Regional,
    ));
    let mut sea = Vec::new();
    let mut sc = Vec::new();
    for z in 0..160 {
        for x in 0..200 {
            let p = Vec2::new(-50. + x as f32 * 0.5, -40. + z as f32 * 0.5);
            for o in [[0., 0.], [1., 1.], [1., 0.], [0., 0.], [0., 1.], [1., 1.]] {
                let q = p + Vec2::from_array(o) * 0.5;
                let t = (distance(q, &edges).min(peripheral_coast(q).1) / 3.4).clamp(0., 1.);
                let edge_fade = ((50. - q.x.abs()).min(40. - q.y.abs()) / 8.).clamp(0., 1.);
                let n = fbm(q * 1.7) * 0.008 * edge_fade;
                sea.push([q.x, 0.001, q.y]);
                sc.push([
                    0.20 * (1. - t) + 0.075 * t + n,
                    0.43 * (1. - t) + 0.22 * t + n,
                    0.46 * (1. - t) + 0.30 * t + n,
                    1.,
                ]);
            }
        }
    }
    root.spawn((
        Mesh3d(meshes.add(mesh(sea, sc))),
        MeshMaterial3d(white.clone()),
    ));
    info!(
        terrain_source_vertices = terrain_vertices,
        terrain_unique_vertices,
        vegetation_vertices = forest.len(),
        build_ms = started.elapsed().as_secs_f64() * 1000.,
        "Regional terrain prepared (CPU; excludes GPU upload)"
    );
    root.spawn((
        Mesh3d(meshes.add(mesh(forest, fc))),
        MeshMaterial3d(white),
        Regional,
    ));
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    keys: Res<ButtonInput<KeyCode>>,
    rig: Res<Rig>,
    game: Res<Game>,
    mut style: ResMut<MapStyle>,
    patches: Query<&Patch>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut regional: Query<&mut Visibility, With<Regional>>,
    mut local: Query<&mut Visibility, (With<LocalGround>, Without<Regional>)>,
) {
    if keys.just_pressed(KeyCode::KeyP) {
        // Cycle through all World modes, including geological Resources.
        style.mode = if (1..=5).contains(&style.mode) {
            style.mode % 5 + 1
        } else {
            1
        };
        style.bucket = -1;
    }
    let blend = if game.detail {
        0.
    } else {
        match style.mode {
            1 => 0.76,
            2 | 5 => 0.,
            _ => ((rig.distance - 32.) / 35.).clamp(0., 0.72),
        }
    };
    let bucket = (blend * 12.).round() as i32;
    let changed = style.owners.len() != game.sim.world.provinces.len()
        || style
            .owners
            .iter()
            .zip(&game.sim.world.provinces)
            .any(|(a, p)| *a != p.owner.0);
    if bucket != style.bucket
        || style.selected != game.selected.0
        || changed
        || style.revision != game.scene_revision
    {
        // A capture recolours its own province. Re-uploading every patch makes the
        // renderer drop the whole terrain for a frame, which reads as a screen flash.
        let everything = bucket != style.bucket
            || style.revision != game.scene_revision
            || style.owners.len() != game.sim.world.provinces.len();
        let selection = [style.selected, game.selected.0];
        for patch in &patches {
            let p = &game.sim.world.provinces[patch.province];
            if !everything
                && style.owners[patch.province] == p.owner.0
                && !selection.contains(&p.id.0)
            {
                continue;
            }
            let rgb = game.sim.world.countries[p.owner.0 as usize]
                .color
                .map(|v| v as f32 / 255.);
            let a = bucket as f32 / 12.;
            let selected = if p.id == game.selected { 0.025 } else { 0. };
            let colors: Vec<[f32; 4]> = patch
                .natural
                .iter()
                .zip(&patch.relief)
                .map(|(c, s)| {
                    [
                        (c[0] * (1. - a) + (rgb[0] * 0.85 + 0.06) * s * a + selected).min(1.),
                        (c[1] * (1. - a) + (rgb[1] * 0.85 + 0.06) * s * a + selected).min(1.),
                        (c[2] * (1. - a) + (rgb[2] * 0.85 + 0.06) * s * a + selected).min(1.),
                        1.,
                    ]
                })
                .collect();
            if let Some(mut m) = meshes.get_mut(&patch.mesh) {
                m.insert_attribute(
                    Mesh::ATTRIBUTE_COLOR,
                    colors.into_iter().map(linear).collect::<Vec<_>>(),
                );
            }
        }
        style.bucket = bucket;
        style.selected = game.selected.0;
        style.owners = game.sim.world.provinces.iter().map(|p| p.owner.0).collect();
        style.revision = game.scene_revision;
    }
    for mut v in &mut regional {
        *v = if rig.distance < 57. && !game.detail && style.mode != 5 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for mut v in &mut local {
        *v = if game.detail {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_geometry_preserves_colour_seams() {
        let m = mesh(
            vec![[0., 0., 0.]; 3],
            vec![
                [0.2, 0.4, 0.2, 1.],
                [0.2, 0.4, 0.2, 1.],
                [0.8, 0.4, 0.2, 1.],
            ],
        );
        assert_eq!(m.count_vertices(), 2);
        assert_eq!(m.indices().unwrap().iter().collect::<Vec<_>>(), [0, 0, 1]);
    }
    #[test]
    fn noise_has_no_lattice_seams() {
        // Mountains must not acquire height discontinuities at noise-cell edges.
        for z in -12..12 {
            for x in -14..16 {
                let p = Vec2::new(x as f32, z as f32 + 0.37);
                assert!((fbm(p - Vec2::X * 0.0001) - fbm(p + Vec2::X * 0.0001)).abs() < 0.002);
            }
        }
    }
    #[test]
    fn authored_palette_is_converted_to_linear_vertex_colour() {
        let c = linear([0.5, 0.5, 0.5, 0.6]);
        assert!((c[0] - 0.214_041).abs() < 0.0001);
        assert_eq!(c[3], 0.6);
    }
    #[test]
    fn geographic_ribbons_face_the_camera_above_the_terrain() {
        let mut p = Vec::new();
        let mut c = Vec::new();
        ribbon(&mut p, &mut c, Vec3::ZERO, Vec3::X, 0.1, [1.; 4]);
        for triangle in p.chunks_exact(3) {
            let a = Vec3::from_array(triangle[0]);
            let b = Vec3::from_array(triangle[1]);
            let c = Vec3::from_array(triangle[2]);
            assert!((b - a).cross(c - a).y > 0.);
        }
    }
    #[test]
    fn terrain_is_repeatable_and_varied() {
        let w = statecraft_sim::small_world();
        assert!(height(&w, Vec2::new(5., -5.)) > height(&w, Vec2::new(-8., 4.)));
        assert!(height(&w, Vec2::new(30., 30.)) < 0.);
        for z in -12..12 {
            for x in -14..16 {
                let p = Vec2::new(x as f32, z as f32);
                let a = height(&w, p);
                assert!(a.is_finite());
                assert_eq!(a, height(&w, p));
            }
        }
    }
    #[test]
    fn territory_identity_is_independent_of_elevation() {
        let w = statecraft_sim::small_world();
        for p in &w.provinces {
            assert!(contains(
                Vec2::from_array(p.center.map(|v| v as f32 / 100.)),
                &p.polygon
            ));
        }
    }
}
