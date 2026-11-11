//! Travelling heightfield waves, analytic normals and subdued sky reflection.
//! Fixed topology and an embedded shader;
//! animation never changes simulation state.
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef,
};

#[derive(Component)]
pub struct Water;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct OceanMaterial {
    #[uniform(0)]
    pub params: Vec4,
}
impl Material for OceanMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://statecraft/ocean.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://statecraft/ocean.wesl".into()
    }
}
#[derive(Resource)]
pub struct OceanSurface(pub Handle<OceanMaterial>, pub Handle<RiverMaterial>);

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct RiverMaterial {
    #[uniform(0)]
    pub params: Vec4,
}
impl Material for RiverMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://statecraft/river.wesl".into()
    }
}
pub struct OceanPlugin;
impl Plugin for OceanPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "ocean.wesl");
        embedded_asset!(app, "river.wesl");
        app.add_plugins(MaterialPlugin::<RiverMaterial>::default());
        app.add_plugins(MaterialPlugin::<OceanMaterial>::default());
        let handle = app
            .world_mut()
            .resource_mut::<Assets<OceanMaterial>>()
            .add(OceanMaterial { params: Vec4::ZERO });
        let river = app
            .world_mut()
            .resource_mut::<Assets<RiverMaterial>>()
            .add(RiverMaterial { params: Vec4::ZERO });
        app.insert_resource(OceanSurface(handle, river));
    }
}
pub fn animate(
    time: Res<crate::performance::SceneryTime>,
    game: Res<crate::runtime::Game>,
    surface: Res<OceanSurface>,
    mut materials: ResMut<Assets<OceanMaterial>>,
    mut rivers: ResMut<Assets<RiverMaterial>>,
) {
    if !game.detail || !time.is_changed() {
        return;
    }
    if let Some(mut material) = rivers.get_mut(&surface.1) {
        material.params.x = time.0;
    }
    if let Some(mut material) = materials.get_mut(&surface.0) {
        material.params.x = time.0;
    }
}
