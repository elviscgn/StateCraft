//! Regional detail for the East Africa window, expressed as a baked georeferenced texture.
//!
//! The overlay is derived from the *same* global raster the base map shows, modulated by
//! relief shading and land cover, and feathered to zero alpha at its border. It is drawn
//! with the base map's tint, so there is no rectangle, no tone step and no geometry
//! pop-in; detail fades in smoothly as the camera approaches.
use crate::{camera::Rig, runtime::Game};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use statecraft_sim::terrain;

const W: usize = 1280;
const H: usize = 1536;
const PER_DEGREE: f64 = 256.;
const LON0: f64 = 36.;
const LAT0: f64 = -3.;
/// Detail is fully visible below `NEAR` and absent above `FAR` (camera distance).
const NEAR: f32 = 9.;
const FAR: f32 = 30.;
/// Width in degrees of the alpha feather at the window border.
const FEATHER: f64 = 0.9;

#[derive(Component)]
pub struct RegionalOverlay;
#[derive(Resource, Clone)]
pub struct RegionalDetail {
    material: Handle<StandardMaterial>,
}

pub fn contains(p: Vec2) -> bool {
    (9. ..10.25).contains(&p.x) && (0.75..2.25).contains(&p.y)
}
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn base_sample(base: &Image, lon: f64, lat: f64) -> [f32; 3] {
    let (bw, bh) = (base.width() as usize, base.height() as usize);
    let Some(data) = base.data.as_ref() else {
        return [0.5; 3];
    };
    let channels = data.len() / (bw * bh).max(1);
    let x = ((lon + 180.) / 360. * bw as f64 - 0.5).clamp(0., bw as f64 - 1.001);
    let y = ((90. - lat) / 180. * bh as f64 - 0.5).clamp(0., bh as f64 - 1.001);
    let (ix, iy) = (x.floor() as usize, y.floor() as usize);
    let (u, v) = ((x - ix as f64) as f32, (y - iy as f64) as f32);
    let at = |x: usize, y: usize, c: usize| data[(y * bw + x) * channels + c] as f32 / 255.;
    std::array::from_fn(|c| {
        (at(ix, iy, c) * (1. - u) + at(ix + 1, iy, c) * u) * (1. - v)
            + (at(ix, iy + 1, c) * (1. - u) + at(ix + 1, iy + 1, c) * u) * v
    })
}
fn palette(cover: u8) -> Option<[f32; 3]> {
    Some(match cover {
        10 => [0.27, 0.40, 0.24],
        95 => [0.24, 0.40, 0.31],
        40 => [0.58, 0.57, 0.34],
        50 => [0.60, 0.55, 0.45],
        20 => [0.52, 0.52, 0.34],
        30 => [0.52, 0.56, 0.35],
        60 => [0.72, 0.66, 0.52],
        90 => [0.30, 0.44, 0.33],
        80 => return None,
        _ => [0.50, 0.54, 0.34],
    })
}
/// RGBA colour of one detail pixel; straight alpha, sRGB-encoded.
pub fn detail_pixel(base: &Image, lon: f64, lat: f64) -> [u8; 4] {
    let g = base_sample(base, lon, lat);
    let cover = terrain::landcover(lon, lat).unwrap_or(80);
    let mut rgb = g;
    if let Some(p) = palette(cover) {
        let h = terrain::metres(lon, lat);
        let p = if h < 4. { [0.78, 0.72, 0.52] } else { p };
        let step = 1. / PER_DEGREE;
        let normal = Vec3::new(
            (terrain::metres(lon - step, lat) - terrain::metres(lon + step, lat)) as f32 * 0.000035,
            (step * 0.5) as f32,
            (terrain::metres(lon, lat + step) - terrain::metres(lon, lat - step)) as f32 * 0.000035,
        )
        .normalize();
        let light = 0.61 + 0.39 * normal.dot(Vec3::new(-0.5, 0.8, 0.3).normalize()).max(0.);
        let shade = (light / 0.86).clamp(0.72, 1.14);
        let s = 0.55;
        rgb = std::array::from_fn(|c| ((g[c] * (1. - s) + p[c] * s) * shade).clamp(0., 1.));
    }
    let edge = (lon - LON0).min(41. - lon).min(lat + 9.).min(LAT0 - lat) / FEATHER;
    let alpha = smooth(edge);
    [
        (rgb[0] * 255.).round() as u8,
        (rgb[1] * 255.).round() as u8,
        (rgb[2] * 255.).round() as u8,
        (alpha * 255.).round() as u8,
    ]
}
pub(crate) fn mip_chain(mut level: Vec<u8>, mut w: usize, mut h: usize) -> (Vec<u8>, u32) {
    let mut all = level.clone();
    let mut count = 1;
    while w > 1 && h > 1 {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(dx, dy)| u32::from(level[((y * 2 + dy) * w + x * 2 + dx) * 4 + c]))
                        .sum();
                    next[(y * nw + x) * 4 + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        all.extend_from_slice(&next);
        level = next;
        (w, h) = (nw, nh);
        count += 1;
    }
    (all, count)
}
/// Bakes the detail window, including a full mip chain, from the global base raster.
pub fn bake(base: &Image) -> Image {
    let mut data = vec![0u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let lon = LON0 + (x as f64 + 0.5) / PER_DEGREE;
            let lat = LAT0 - (y as f64 + 0.5) / PER_DEGREE;
            data[(y * W + x) * 4..][..4].copy_from_slice(&detail_pixel(base, lon, lat));
        }
    }
    let (data, mips) = mip_chain(data, W, H);
    let mut image = Image::new(
        Extent3d {
            width: W as u32,
            height: H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; W * H * 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    // The constructor checks one level; the chain is stored level after level.
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = mips;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image
}
fn quad() -> Mesh {
    let (x0, x1) = (LON0 as f32 * 0.25, 41. * 0.25);
    let (z0, z1) = (-LAT0 as f32 * 0.25, 9. * 0.25);
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [x0, 0.012, z0],
            [x1, 0.012, z0],
            [x1, 0.012, z1],
            [x0, 0.012, z1],
        ],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; 4])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
    )
    .with_inserted_indices(bevy::mesh::Indices::U32(vec![0, 2, 1, 0, 3, 2]))
}
/// Creates the shared detail image and material once.
pub fn prepare(
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
    base: &Handle<Image>,
) -> Option<RegionalDetail> {
    let started = std::time::Instant::now();
    let base_image = images.get(base)?;
    let detail = images.add(bake(base_image));
    let material = materials.add(StandardMaterial {
        base_color_texture: Some(detail),
        base_color: crate::earth::TEXTURE_TINT.with_alpha(0.),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    info!(
        bake_ms = started.elapsed().as_secs_f64() * 1000.,
        "Regional detail baked"
    );
    Some(RegionalDetail { material })
}
pub fn spawn(
    root: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    detail: Option<&RegionalDetail>,
) {
    if let Some(detail) = detail {
        root.spawn((
            Mesh3d(meshes.add(quad())),
            MeshMaterial3d(detail.material.clone()),
            RegionalOverlay,
        ));
    }
}
/// Detail opacity for a camera distance: 0 far away, 1 up close, eased between.
pub fn fade(distance: f32) -> f32 {
    smooth(f64::from((FAR - distance) / (FAR - NEAR))) as f32
}
pub fn update(
    game: Res<Game>,
    rig: Res<Rig>,
    style: Res<crate::landscape::MapStyle>,
    detail: Option<Res<RegionalDetail>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut overlays: Query<&mut Visibility, With<RegionalOverlay>>,
) {
    let Some(detail) = detail else {
        return;
    };
    let alpha = if game.detail || matches!(style.mode, 1 | 4) {
        0.
    } else {
        fade(rig.shown.max(0.))
    };
    if let Some(mut m) = materials.get_mut(&detail.material) {
        let color = crate::earth::TEXTURE_TINT.with_alpha(alpha);
        if m.base_color != color {
            m.base_color = color;
        }
    }
    for mut v in &mut overlays {
        v.set_if_neq(if alpha > 0.002 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn flat_base() -> Image {
        Image::new_fill(
            Extent3d {
                width: 4,
                height: 2,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[120, 130, 90, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }
    #[test]
    fn detail_border_is_transparent_and_interior_opaque() {
        let base = flat_base();
        assert_eq!(detail_pixel(&base, 36.0005, -6.)[3], 0);
        assert_eq!(detail_pixel(&base, 38.5, -6.)[3], 255);
        assert_eq!(detail_pixel(&base, 38.5, -3.0005)[3], 0);
    }
    #[test]
    fn open_water_keeps_the_global_colour() {
        let base = flat_base();
        let p = detail_pixel(&base, 40.9, -6.0);
        if terrain::landcover(40.9, -6.0) == Some(80) {
            assert_eq!(&p[..3], &[120, 130, 90]);
        }
    }
    #[test]
    fn fade_is_monotonic_and_bounded() {
        assert_eq!(fade(60.), 0.);
        assert_eq!(fade(3.), 1.);
        let mut last = 0.;
        for d in (30..=90).rev() {
            let f = fade(d as f32 * 0.5);
            assert!(f >= last);
            last = f;
        }
    }
    #[test]
    fn mip_chain_has_every_level() {
        let (data, count) = mip_chain(vec![255; 8 * 4 * 4], 8, 4);
        assert_eq!(count, 3);
        assert_eq!(data.len(), (8 * 4 + 4 * 2 + 2) * 4);
    }
}
