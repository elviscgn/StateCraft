//! Baked ground surface: one high-resolution texture for the whole ground region.
//!
//! Forest is drawn as dense overlapping crowns, farmland as field patches, grass as
//! fine streaks, coasts with a sand band, all lit by baked relief shading. The land
//! mesh itself is the smooth coastline polygon with UVs into this texture, so there is
//! no staircase edge and no flat colour. 3D trees are only an extra at close range.
use crate::{
    ground::Land,
    scatter::{biome, fbm, hash, hillshade, noise},
};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const MAX_SIDE: usize = 4096;
const CROWN: f32 = 0.06;

pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub(crate) fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] * (1. - t) + b[i] * t)
}
/// Overlapping jittered crowns: returns (crown shade 0..1, crown id hash).
pub(crate) fn crowns(p: Vec2) -> (f32, f32) {
    let cell = (p / CROWN).floor();
    let (cx, cy) = (cell.x as i32, cell.y as i32);
    let mut best = (0_f32, 0_f32);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (x, y) = (cx + dx, cy + dy);
            let centre = (Vec2::new(x as f32, y as f32)
                + Vec2::new(0.2 + 0.6 * hash(x, y, 31), 0.2 + 0.6 * hash(x, y, 37)))
                * CROWN;
            let radius = CROWN * (0.62 + 0.3 * hash(x, y, 41));
            let d = p.distance(centre) / radius;
            if d < 1. {
                // Dome shading with the light from the upper left.
                let toward = (p - centre) / radius;
                let lit = 0.5 - 0.35 * (toward.x * 0.6 + toward.y * 0.8);
                let dome = (1. - d * d).sqrt() * 0.55 + lit * 0.45;
                if dome > best.0 {
                    best = (dome, hash(x, y, 43));
                }
            }
        }
    }
    best
}
/// Coarse height and slope lattice for rock, snow and field decisions.
struct Relief {
    low: Vec2,
    step: f32,
    cols: usize,
    rows: usize,
    height: Vec<f32>,
    slope: Vec<f32>,
}
impl Relief {
    fn new(land: &Land, low: Vec2, extent: Vec2) -> Self {
        let step = (extent.max_element() / 512.).max(0.04);
        let cols = (extent.x / step) as usize + 2;
        let rows = (extent.y / step) as usize + 2;
        let mut height = vec![0.; cols * rows];
        for y in 0..rows {
            for x in 0..cols {
                let p = low + Vec2::new(x as f32, y as f32) * step;
                height[y * cols + x] = land.height(p) - crate::ground::GROUND;
            }
        }
        let mut slope = vec![0.; cols * rows];
        for y in 1..rows - 1 {
            for x in 1..cols - 1 {
                let dx = (height[y * cols + x + 1] - height[y * cols + x - 1]) / (2. * step);
                let dy = (height[(y + 1) * cols + x] - height[(y - 1) * cols + x]) / (2. * step);
                slope[y * cols + x] = dx.hypot(dy);
            }
        }
        Self {
            low,
            step,
            cols,
            rows,
            height,
            slope,
        }
    }
    fn at(&self, p: Vec2) -> (f32, f32) {
        let q = (p - self.low) / self.step;
        let (x, y) = (
            q.x.clamp(0., self.cols as f32 - 1.01),
            q.y.clamp(0., self.rows as f32 - 1.01),
        );
        let (ix, iy) = (x as usize, y as usize);
        let (u, v) = (x - ix as f32, y - iy as f32);
        let lerp = |a: &Vec<f32>| {
            let s = |x: usize, y: usize| a[y * self.cols + x];
            (s(ix, iy) * (1. - u) + s(ix + 1, iy) * u) * (1. - v)
                + (s(ix, iy + 1) * (1. - u) + s(ix + 1, iy + 1) * u) * v
        };
        (lerp(&self.height), lerp(&self.slope))
    }
}
/// Warmer, richer colour in the spirit of a painted strategy map.
pub(crate) fn grade(c: [f32; 3]) -> [f32; 3] {
    let lum = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
    let saturated: [f32; 3] = std::array::from_fn(|i| lum + (c[i] - lum) * 1.22);
    [
        saturated[0] * 1.06,
        saturated[1] * 1.02,
        saturated[2] * 0.92,
    ]
}
fn texel(land: &Land, relief: &Relief, towns: &crate::townground::TownGround, p: Vec2) -> [f32; 3] {
    let geo = land.geo(p) * 4.;
    let (lon, lat) = (f64::from(geo.x), f64::from(-geo.y));
    // Land cover is a categorical raster: warp the lookup and average four taps so cell
    // edges become organic instead of a mosaic, at any zoom.
    let warp = Vec2::new(noise(p * 6.) - 0.5, noise(p * 6. + Vec2::splat(13.)) - 0.5) * 0.02;
    let (wl, wt) = (lon + f64::from(warp.x), lat + f64::from(warp.y));
    let mut b = biome(wl, wt);
    let mut color = [0.; 3];
    let mut density = 0.;
    for (dx, dz) in [
        (-0.012, -0.012),
        (0.012, -0.012),
        (0.012, 0.012),
        (-0.012, 0.012),
    ] {
        let t = biome(wl + dx, wt + dz);
        for (c, v) in color.iter_mut().zip(t.color) {
            *c += v * 0.25;
        }
        density += t.density * 0.25;
    }
    b.color = color;
    b.density = density;
    // Real lighting shades the relief; only a faint baked tint remains.
    let shade = 0.9 + 0.1 * hillshade(lon, lat);
    // Same clustered field the 3D trees use, so canopy and trees agree.
    let patch = ((fbm(p * 0.55) - 0.32) * 3.2).clamp(0., 1.);
    let treeness = b.density * (0.5 + 0.6 * patch);
    // Open ground: streaked grass, dry speckle, or field patches.
    let streak = 0.94 + 0.12 * noise(Vec2::new(p.x * 55., p.y * 18.));
    let speckle = 0.95 + 0.1 * noise(p * 70.);
    // Fine grass detail: tufts and clumps a few metres across, resolved by the
    // streamed close tiles and averaged away by mips further out.
    let tufts = 0.93 + 0.14 * noise(p * 230.) * (0.6 + 0.4 * noise(p * 47. + Vec2::splat(3.)));
    let mut open = b.color;
    if b.density < 0.16 {
        // Soft cultivated ribbons follow a warped landscape instead of square parcels.
        // Kept close to the grass tone: strong yellow ribbons read as blotches.
        let bend = noise(p * 1.8) * 1.4;
        let crop = noise(Vec2::new(p.x * 3. + bend, p.y * 1.7));
        let tone = mix([0.43, 0.47, 0.28], [0.52, 0.51, 0.31], crop);
        open = mix(open, tone, 0.2 * smooth(0.3, 0.65, noise(p * 2.3)));
    }
    let mut color = open.map(|c| c * streak * speckle * tufts);
    let forest = smooth(0.22, 0.46, treeness);
    // Ground is soil and undergrowth, not a photograph of tree crowns. The
    // streamed tree models supply canopy without magnifying baked blobs.
    if forest > 0. {
        let litter = noise(p * 95.);
        let understory = mix([0.23, 0.29, 0.16], [0.31, 0.37, 0.20], litter);
        let (crown, variation) = crowns(p);
        let canopy = mix(understory, [0.30, 0.39, 0.21], variation);
        color = mix(
            color,
            canopy.map(|v| v * (0.78 + 0.3 * crown)),
            forest * 0.72,
        );
    }
    let (rise, slope) = relief.at(p);
    // Farmland patches on gentle lowland clearings: vivid, rotated, with crop rows.
    let field = smooth(0.58, 0.7, noise(p * 0.85 + Vec2::splat(21.)))
        * (1. - smooth(0.35, 0.6, rise))
        * (1. - forest)
        * (1. - smooth(0.18, 0.3, slope));
    if field > 0. && !b.wet {
        let crop = noise(p * 3. + Vec2::splat(noise(p * 1.2)));
        let tone = mix([0.46, 0.47, 0.29], [0.56, 0.54, 0.34], crop);
        color = mix(color, tone, field * 0.26);
    }
    // Bare rock on steep ground and snow high up.
    let rock = smooth(0.3, 0.62, slope);
    if rock > 0. {
        let strata = 0.82 + 0.3 * noise(Vec2::new(p.x * 14., p.y * 60.));
        color = mix(
            color,
            [0.50 * strata, 0.43 * strata, 0.36 * strata],
            rock * 0.85,
        );
    }
    // Snow follows real elevation and latitude, never the decorative hills.
    let snow = (smooth(2900., 4300., b.height + 400. * (noise(p * 9.) - 0.5))
        * smooth(0.25, 0.45, rise))
    .max(smooth(64., 76., lat.abs() as f32) * 0.8);
    color = mix(color, [0.93, 0.95, 0.98], snow);
    // Streets, pavements, yards and plazas under every town and village.
    color = towns.paint(p, color);
    // Beach: a sand band along the shoreline.
    let sand = 1. - smooth(0.03, 0.09, land.shore(p));
    color = mix(color, [0.80, 0.74, 0.55], sand * 0.9);
    let grain = 0.94 + 0.12 * noise(p * 140.) * (0.5 + 0.5 * noise(p * 37.));
    if land.foreign(p) {
        color = mix(color.map(|v| v * 0.72), [0.14, 0.18, 0.22], 0.12);
    }
    grade(color).map(|c| (c * shade * grain).clamp(0., 1.))
}
/// Flow-accumulation rivers: water runs downhill to the coast; wide where much drains.
pub(crate) fn rivers(land: &Land, low: Vec2, extent: Vec2) -> Vec<(Vec2, Vec2, f32)> {
    let cell = (extent.max_element() / 260.).max(0.12);
    let cols = (extent.x / cell) as usize + 1;
    let rows = (extent.y / cell) as usize + 1;
    let at = |x: usize, y: usize| low + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * cell;
    let mut height = vec![f32::NAN; cols * rows];
    for y in 0..rows {
        for x in 0..cols {
            let p = at(x, y);
            if land.land_at(p).is_some() {
                // A gentle tilt away from the coast makes basins drain outward.
                height[y * cols + x] = land.height(p)
                    + 0.05 * land.shore(p).min(4.)
                    + 0.06 * noise(p * 1.1)
                    + 0.02 * noise(p * 3.1);
            }
        }
    }
    // Priority-flood from the coast: every basin drains outward, so rivers never dead-end.
    let n = cols * rows;
    let mut parent = vec![usize::MAX; n];
    let mut seen = vec![false; n];
    let mut order = Vec::new();
    let mut heap = std::collections::BinaryHeap::new();
    let key = |h: f32| std::cmp::Reverse((h.max(0.) * 1_000_000.) as u32);
    let neighbours = |i: usize| {
        let (x, y) = ((i % cols) as isize, (i / cols) as isize);
        [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ]
        .into_iter()
        .filter_map(move |(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            (nx >= 0 && ny >= 0 && nx < cols as isize && ny < rows as isize)
                .then(|| ny as usize * cols + nx as usize)
        })
    };
    for i in 0..n {
        if !height[i].is_nan() && neighbours(i).any(|j| height[j].is_nan()) {
            seen[i] = true;
            heap.push((key(height[i]), i));
        }
    }
    while let Some((_, i)) = heap.pop() {
        order.push(i);
        for j in neighbours(i) {
            if height[j].is_nan() || seen[j] {
                continue;
            }
            seen[j] = true;
            parent[j] = i;
            height[j] = height[j].max(height[i] + 0.000_02);
            heap.push((key(height[j]), j));
        }
    }
    let mut flow = vec![1.0_f32; n];
    for &i in order.iter().rev() {
        if parent[i] != usize::MAX {
            flow[parent[i]] += flow[i];
        }
    }
    // Smooth each cell toward its downstream neighbours so paths curve instead of stepping.
    let centre = |i: usize| at(i % cols, i / cols);
    let smoothed = |i: usize| {
        let p1 = parent[i];
        if p1 == usize::MAX {
            return centre(i);
        }
        let p2 = if parent[p1] == usize::MAX {
            p1
        } else {
            parent[p1]
        };
        (centre(i) * 2. + centre(p1) + centre(p2)) / 4.
    };
    let mut out = Vec::new();
    for &i in &order {
        let j = parent[i];
        if flow[i] < 240. || j == usize::MAX {
            continue;
        }
        let (a, b) = (smoothed(i), smoothed(j));
        let wobble = |p: Vec2| {
            Vec2::new(noise(p * 1.7) - 0.5, noise(p * 1.7 + Vec2::splat(9.)) - 0.5) * cell * 1.6
        };
        let width = (0.014 + 0.0022 * flow[i].sqrt()).min(0.11);
        out.push((a + wobble(a), b + wobble(b), width));
    }
    out
}
/// Roads: a minimum spanning tree over the towns, wandering gently, never over water.
pub(crate) fn roads(land: &Land) -> Vec<Vec<Vec2>> {
    let towns = &land.towns;
    if towns.len() < 2 {
        return Vec::new();
    }
    let mut joined = vec![false; towns.len()];
    joined[0] = true;
    let mut out = Vec::new();
    for _ in 1..towns.len() {
        let mut best = (f32::MAX, 0, 0);
        for (i, a) in towns.iter().enumerate().filter(|(i, _)| joined[*i]) {
            for (j, b) in towns.iter().enumerate().filter(|(j, _)| !joined[*j]) {
                if a.owner != b.owner {
                    continue;
                }
                let d = a.centre.distance(b.centre);
                if d < best.0 {
                    best = (d, i, j);
                }
            }
        }
        if best.0 == f32::MAX {
            if let Some(next) = joined.iter().position(|v| !*v) {
                joined[next] = true;
            }
            continue;
        }
        joined[best.2] = true;
        let (a, b) = (towns[best.1].centre, towns[best.2].centre);
        let count = (a.distance(b) / 0.2).ceil().max(2.) as usize;
        let side = (b - a).perp().normalize_or_zero();
        let mut line = Vec::new();
        for k in 0..=count {
            let t = k as f32 / count as f32;
            let sway = (noise(a.lerp(b, t) * 1.4) - 0.5) * 0.5 * (t * (1. - t) * 4.).min(1.);
            let p = a.lerp(b, t) + side * sway;
            if land.land_at(p).is_some_and(|id| {
                towns
                    .iter()
                    .any(|town| town.province == id && town.owner == towns[best.1].owner)
            }) {
                line.push(p);
            } else {
                // A sea crossing ends a road, rather than joining its last dry
                // point to a distant island when land resumes.
                if line.len() >= 2 {
                    out.push(std::mem::take(&mut line));
                }
                line.clear();
            }
        }
        if line.len() >= 2 {
            out.push(line);
        }
    }
    out
}
/// Region texture covering `[low, low + extent]`, with a full mip chain.
/// Shared inputs for baking any rectangle of ground: relief lattice, rivers and roads.
pub struct Bake {
    relief: Relief,
    rivers: Vec<(Vec2, Vec2, f32)>,
    towns: crate::townground::TownGround,
}
impl Bake {
    pub fn new(land: &Land, low: Vec2, extent: Vec2) -> Self {
        Self {
            relief: Relief::new(land, low, extent),
            towns: crate::townground::TownGround::new(land),
            rivers: if land.water.is_empty() {
                rivers(land, low, extent)
            } else {
                land.water.clone()
            },
        }
    }
    /// Bakes `[low, low + extent]` to a `w`×`h` texture with mips.
    pub fn image(
        &self,
        land: &Land,
        low: Vec2,
        extent: Vec2,
        w: usize,
        h: usize,
        threads: usize,
    ) -> Image {
        let scale = w as f32 / extent.x.max(0.001);
        let mut data = vec![255u8; w * h * 4];
        let rows = h.div_ceil(threads.max(1));
        std::thread::scope(|scope| {
            for (k, chunk) in data.chunks_mut(rows * w * 4).enumerate() {
                let relief = &self.relief;
                let towns = &self.towns;
                scope.spawn(move || {
                    for (j, px) in chunk.chunks_exact_mut(4).enumerate() {
                        let (x, y) = (j % w, k * rows + j / w);
                        let p = low
                            + Vec2::new(
                                (x as f32 + 0.5) / w as f32 * extent.x,
                                (y as f32 + 0.5) / h as f32 * extent.y,
                            );
                        let c = texel(land, relief, towns, p);
                        for i in 0..3 {
                            px[i] = (c[i] * 255.).round() as u8;
                        }
                    }
                });
            }
        });
        let paint =
            |a: Vec2, b: Vec2, radius: f32, color: [f32; 3], strength: f32, data: &mut [u8]| {
                let to_px = |p: Vec2| {
                    Vec2::new(
                        (p.x - low.x) / extent.x * w as f32,
                        (p.y - low.y) / extent.y * h as f32,
                    )
                };
                let (pa, pb) = (to_px(a), to_px(b));
                let r = radius * scale;
                let (lo, hi) = (
                    pa.min(pb) - Vec2::splat(r + 1.),
                    pa.max(pb) + Vec2::splat(r + 1.),
                );
                if hi.x < 0. || hi.y < 0. || lo.x > w as f32 || lo.y > h as f32 {
                    return;
                }
                for y in lo.y.max(0.) as usize..=(hi.y.min(h as f32 - 1.)) as usize {
                    for x in lo.x.max(0.) as usize..=(hi.x.min(w as f32 - 1.)) as usize {
                        let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let t = ((p - pa).dot(pb - pa) / (pb - pa).length_squared().max(1e-6))
                            .clamp(0., 1.);
                        let d = p.distance(pa.lerp(pb, t));
                        let cover =
                            (1. - ((d - r * 0.6) / (r * 0.4).max(0.5)).clamp(0., 1.)) * strength;
                        if cover > 0. {
                            let i = (y * w + x) * 4;
                            for k in 0..3 {
                                let old = f32::from(data[i + k]) / 255.;
                                data[i + k] =
                                    ((old * (1. - cover) + color[k] * cover) * 255.).round() as u8;
                            }
                        }
                    }
                }
            };
        // Rivers first, then roads, so a road crossing a river reads as a bridge.
        for (a, b, width) in &self.rivers {
            paint(*a, *b, width * 1.12, [0.24, 0.29, 0.22], 0.45, &mut data);
        }
        let (chain, mips) = crate::region::mip_chain(data, w, h);
        let mut image = Image::new(
            Extent3d {
                width: w as u32,
                height: h as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![0; w * h * 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.data = Some(chain);
        image.texture_descriptor.mip_level_count = mips;
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
        image
    }
}
/// Region-wide texture (soft fallback) plus the shared bake inputs for near-camera tiles.
pub fn bake(land: &Land, low: Vec2, extent: Vec2) -> (Image, Bake) {
    let scale = MAX_SIDE as f32 / extent.max_element().max(0.001);
    let w = ((extent.x * scale).ceil() as usize).clamp(64, MAX_SIDE);
    let h = ((extent.y * scale).ceil() as usize).clamp(64, MAX_SIDE);
    let bake = Bake::new(land, low, extent);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(8);
    (bake.image(land, low, extent, w, h, threads), bake)
}
/// Soft cloud sprite sheet: white with fbm-driven alpha that fades to nothing at the border.
pub fn clouds() -> Image {
    const N: usize = 512;
    let mut data = vec![255u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let p = Vec2::new(x as f32, y as f32) / N as f32;
            // Few broad banks, not many small puffs: fine noise read as blotches.
            let n = fbm(p * 5.0 + Vec2::splat(3.7));
            let body = smooth(0.6, 0.85, n);
            let edge = smooth(0.0, 0.18, p.x.min(1. - p.x).min(p.y).min(1. - p.y));
            data[(y * N + x) * 4 + 3] = (body * edge * 55.) as u8;
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image
}
/// Larger, softer puffs for the world map.
pub fn world_clouds() -> Image {
    const N: usize = 512;
    let mut data = vec![255u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let p = Vec2::new(x as f32, y as f32) / N as f32;
            let n = fbm(p * 3.2 + Vec2::splat(8.1));
            let body = smooth(0.62, 0.8, n);
            let edge = smooth(0.0, 0.18, p.x.min(1. - p.x).min(p.y).min(1. - p.y));
            data[(y * N + x) * 4 + 3] = (body * edge * 120.) as u8;
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crowns_cover_a_forest_densely_and_deterministically() {
        let mut inside = 0;
        for i in 0..400 {
            let p = Vec2::new(10. + (i % 20) as f32 * 0.013, 10. + (i / 20) as f32 * 0.013);
            if crowns(p).0 > 0. {
                inside += 1;
            }
            assert_eq!(crowns(p), crowns(p));
        }
        assert!(
            inside > 200,
            "canopy should mostly cover the ground: {inside}"
        );
    }
    #[test]
    fn smoothstep_is_bounded() {
        assert_eq!(smooth(0., 1., -1.), 0.);
        assert_eq!(smooth(0., 1., 2.), 1.);
    }
}
