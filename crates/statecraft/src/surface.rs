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

const MAX_SIDE: usize = 2048;
const CROWN: f32 = 0.06;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] * (1. - t) + b[i] * t)
}
/// Overlapping jittered crowns: returns (crown shade 0..1, crown id hash).
fn crowns(p: Vec2) -> (f32, f32) {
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
/// Distance field to the coast on a coarse lattice, so beaches cost almost nothing.
struct Shore {
    low: Vec2,
    step: f32,
    cols: usize,
    rows: usize,
    values: Vec<f32>,
}
impl Shore {
    fn new(land: &Land, low: Vec2, extent: Vec2) -> Self {
        let step = (extent.max_element() / 160.).max(0.05);
        let cols = (extent.x / step).ceil() as usize + 2;
        let rows = (extent.y / step).ceil() as usize + 2;
        let mut values = Vec::with_capacity(cols * rows);
        for y in 0..rows {
            for x in 0..cols {
                values.push(land.clearance(low + Vec2::new(x as f32, y as f32) * step));
            }
        }
        Self {
            low,
            step,
            cols,
            rows,
            values,
        }
    }
    fn at(&self, p: Vec2) -> f32 {
        let q = (p - self.low) / self.step;
        let (x, y) = (
            q.x.clamp(0., self.cols as f32 - 1.01),
            q.y.clamp(0., self.rows as f32 - 1.01),
        );
        let (ix, iy) = (x as usize, y as usize);
        let (u, v) = (x - ix as f32, y - iy as f32);
        let s = |x: usize, y: usize| self.values[y * self.cols + x];
        (s(ix, iy) * (1. - u) + s(ix + 1, iy) * u) * (1. - v)
            + (s(ix, iy + 1) * (1. - u) + s(ix + 1, iy + 1) * u) * v
    }
}
fn texel(land: &Land, shore: &Shore, p: Vec2) -> [f32; 3] {
    let geo = land.geo(p) * 4.;
    let (lon, lat) = (f64::from(geo.x), f64::from(-geo.y));
    let b = biome(lon, lat);
    let shade = hillshade(lon, lat);
    // Same clustered field the 3D trees use, so canopy and trees agree.
    let patch = ((fbm(p * 0.55) - 0.32) * 3.2).clamp(0., 1.);
    let treeness = b.density * (0.5 + 0.6 * patch);
    let wet = b.wet;
    // Open ground: streaked grass, dry speckle, or field patches.
    let streak = 0.9 + 0.2 * noise(Vec2::new(p.x * 55., p.y * 18.));
    let speckle = 0.92 + 0.16 * noise(p * 70.);
    let mut open = b.color;
    if b.density < 0.16 {
        // Cropland: rotated field cells with stripes and varied crops.
        let cell = (p / 0.22).floor();
        let (fx, fy) = (cell.x as i32, cell.y as i32);
        let angle = hash(fx, fy, 3) * std::f32::consts::PI;
        let (s, c) = angle.sin_cos();
        let local = Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c);
        let crop = hash(fx, fy, 5);
        let tone = if crop < 0.3 {
            [0.62, 0.58, 0.30]
        } else if crop < 0.6 {
            [0.42, 0.52, 0.26]
        } else {
            [0.54, 0.44, 0.28]
        };
        let rows = 0.93 + 0.07 * (local.x * 150.).sin();
        open = mix(open, tone.map(|v| v * rows), 0.55);
    }
    let mut color = open.map(|c| c * streak * speckle);
    let forest = smooth(0.22, 0.46, treeness);
    if forest > 0. {
        let (dome, id) = crowns(p);
        let gap = [0.10, 0.17, 0.09];
        let hue = if wet {
            [0.12, 0.27, 0.22]
        } else {
            [0.14, 0.26, 0.10]
        };
        let tone = mix(hue, [0.21, 0.35, 0.13], id);
        let crown = if dome > 0. {
            tone.map(|c| c * (0.5 + 0.75 * dome))
        } else {
            gap
        };
        color = mix(color, crown, forest);
    }
    // Beach: a sand band along the shoreline.
    let sand = 1. - smooth(0.03, 0.09, shore.at(p));
    color = mix(color, [0.80, 0.74, 0.55], sand * 0.9);
    color.map(|c| (c * shade).clamp(0., 1.))
}
/// Region texture covering `[low, low + extent]`, with a full mip chain.
pub fn bake(land: &Land, low: Vec2, extent: Vec2) -> Image {
    let scale = MAX_SIDE as f32 / extent.max_element().max(0.001);
    let w = ((extent.x * scale).ceil() as usize).clamp(64, MAX_SIDE);
    let h = ((extent.y * scale).ceil() as usize).clamp(64, MAX_SIDE);
    let shore = Shore::new(land, low, extent);
    let mut data = vec![255u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let p = low
                + Vec2::new(
                    (x as f32 + 0.5) / w as f32 * extent.x,
                    (y as f32 + 0.5) / h as f32 * extent.y,
                );
            let c = texel(land, &shore, p);
            let i = (y * w + x) * 4;
            for k in 0..3 {
                data[i + k] = (c[k] * 255.).round() as u8;
            }
        }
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
