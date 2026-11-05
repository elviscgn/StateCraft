//! Dedicated water material: multiscale wave normals, Fresnel sky reflection,
//! GGX sun glints and coastal absorption. Fixed meshes and embedded shader/texture;
//! animation never changes simulation state.
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
};

#[derive(Component)]
pub struct Water;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct OceanMaterial {
    #[uniform(0)]
    pub params: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub normal: Handle<Image>,
}
impl Material for OceanMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://statecraft/ocean.wesl".into()
    }
}
#[derive(Resource)]
pub struct OceanSurface(pub Handle<OceanMaterial>);
pub struct OceanPlugin;
impl Plugin for OceanPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "ocean.wesl");
        app.add_plugins(MaterialPlugin::<OceanMaterial>::default());
        let normal = ripple_texture(&mut app.world_mut().resource_mut::<Assets<Image>>());
        let handle = app
            .world_mut()
            .resource_mut::<Assets<OceanMaterial>>()
            .add(OceanMaterial {
                params: Vec4::ZERO,
                normal,
            });
        app.insert_resource(OceanSurface(handle));
    }
}
fn ripple_texture(images: &mut Assets<Image>) -> Handle<Image> {
    let size = 512;
    let mut normals = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32 * std::f32::consts::TAU;
            let v = y as f32 / size as f32 * std::f32::consts::TAU;
            // A broad spectrum of small wind waves. Integer frequencies make
            // the tile seamless; independent phases avoid visible parallel bands.
            let mut slope = Vec2::ZERO;
            for k in 0..32 {
                let h = |salt| crate::scatter::hash(k, 91, salt);
                let direction = Vec2::new((h(3) * 44. - 22.).round(), (h(7) * 40. - 20.).round());
                let phase = direction.dot(Vec2::new(u, v)) + h(11) * std::f32::consts::TAU;
                let strength = 0.024 / (1. + k as f32 * 0.035);
                slope += direction.normalize_or_zero() * phase.cos() * strength;
            }
            let n = Vec3::new(-slope.x, -slope.y, 1.).normalize();
            normals.extend_from_slice(&[
                ((n.x * 0.5 + 0.5) * 255.) as u8,
                ((n.y * 0.5 + 0.5) * 255.) as u8,
                ((n.z * 0.5 + 0.5) * 255.) as u8,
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
    images.add(make(normals, TextureFormat::Rgba8Unorm))
}

pub fn animate(
    time: Res<Time<Real>>,
    game: Res<crate::runtime::Game>,
    surface: Res<OceanSurface>,
    mut materials: ResMut<Assets<OceanMaterial>>,
) {
    if !game.detail {
        return;
    }
    if let Some(mut material) = materials.get_mut(&surface.0) {
        material.params.x = time.elapsed_secs();
    }
}
