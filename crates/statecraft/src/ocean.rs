//! A fixed-size, procedural ripple texture. Only UVs move: no simulation state,
//! per-wave entities, mesh rebuilds or runtime assets.
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    math::Affine2,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

#[derive(Component)]
pub struct Water;

pub fn material(
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    let size = 256;
    let mut color = Vec::with_capacity(size * size * 4);
    let mut normals = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32 * std::f32::consts::TAU;
            let v = y as f32 / size as f32 * std::f32::consts::TAU;
            let a = u * 4. + v + (v * 2.).sin() * 0.7 + (u + v).cos() * 0.3;
            let b = u * 9. + v * 2. + (v * 3.).sin() * 0.5;
            let ripple = (0.96 + 0.025 * a.sin() + 0.012 * b.sin()).clamp(0., 1.);
            let c = (ripple * 255.) as u8;
            color.extend_from_slice(&[c, c, c, 255]);
            let dx = 0.06 * a.cos() + 0.025 * b.cos();
            let dy = 0.025 * a.cos() + 0.012 * b.cos();
            let n = Vec3::new(-dx, -dy, 1.).normalize();
            normals.extend_from_slice(&[
                ((n.x * 0.5 + 0.5) * 255.) as u8,
                ((n.y * 0.5 + 0.5) * 255.) as u8,
                (n.z * 255.) as u8,
                255,
            ]);
        }
    }
    let make = |bytes, format| {
        let (bytes, mips) = crate::region::mip_chain(bytes, size, size);
        let mut image = Image::new(
            Extent3d {
                width: size as u32,
                height: size as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![0; size * size * 4],
            format,
            RenderAssetUsages::default(),
        );
        image.data = Some(bytes);
        image.texture_descriptor.mip_level_count = mips;
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        image
    };
    let color = images.add(make(color, TextureFormat::Rgba8UnormSrgb));
    let normal = images.add(make(normals, TextureFormat::Rgba8Unorm));
    materials.add(StandardMaterial {
        base_color_texture: Some(color),
        normal_map_texture: Some(normal),
        perceptual_roughness: 0.34,
        metallic: 0.15,
        reflectance: 0.35,
        ..default()
    })
}

pub fn animate(
    time: Res<Time<Real>>,
    game: Res<crate::runtime::Game>,
    water: Query<&MeshMaterial3d<StandardMaterial>, With<Water>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !game.detail {
        return;
    }
    // At 500 seconds both offsets wrap by whole texture repeats (9, 4).
    // Visual time continues while the economic clock is paused.
    let t = (time.elapsed_secs_f64() % 500.) as f32;
    for handle in &water {
        if let Some(mut material) = materials.get_mut(&handle.0) {
            material.uv_transform = Affine2::from_translation(Vec2::new(t * 0.018, t * 0.008));
        }
    }
}
