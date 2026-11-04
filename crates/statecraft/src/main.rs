mod branding;
mod camera;
mod coast;
mod earth;
mod landscape;
mod navigation;
mod performance;
mod region;
mod runtime;
mod scene;
mod settlements;
mod ui;

use bevy::{
    prelude::*,
    window::{PresentMode, WindowResolution},
    winit::{UpdateMode, WinitSettings},
};
use runtime::*;
use std::time::Duration;

fn main() {
    let options = Options::parse();
    let mut game = Game::open(&options);
    if !options.smoke {
        game.detail = false;
        let _ = options.world_view;
    }
    let mut rig = camera::Rig::for_world(&game.sim.world);
    if game.detail {
        rig.focus(&game);
    }
    if options.focus_country.is_some() && !game.detail {
        rig.focus_selected(&game);
    }
    let mut navigation = navigation::Navigation::default();
    if options.capture_panel {
        navigation.open(navigation::Screen::Economy);
    }
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb_u8(32, 32, 29)))
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::reactive(Duration::from_secs_f64(1.0 / 30.0)),
            unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs(1)),
        })
        .insert_resource(game)
        .insert_resource(rig)
        .insert_resource(options)
        .init_resource::<Intents>()
        .insert_resource(navigation)
        .init_resource::<branding::BrandState>()
        .init_resource::<GameClock>()
        .init_resource::<Telemetry>()
        .init_resource::<earth::EarthCache>()
        .init_resource::<region::RegionalPaint>()
        .init_resource::<landscape::MapStyle>()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "StateCraft — Earth / Fictional Nations".into(),
                resolution: WindowResolution::new(1366, 768),
                resize_constraints: bevy::window::WindowResizeConstraints {
                    min_width: 1024.0,
                    min_height: 768.0,
                    ..default()
                },
                present_mode: PresentMode::AutoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(performance::PerformancePlugin)
        .add_systems(
            Startup,
            (
                scene::setup,
                ui::setup,
                ui::setup_labels,
                branding::setup,
                settlements::labels,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                warm_up_renderer,
                capture_still,
                branding::keyboard,
                keyboard,
                apply_intents,
                drive_simulation,
                camera::control,
                scene::sync_scene,
                landscape::update,
                earth::update,
                region::update,
                settlements::update,
                scene::animate_cargo,
                ui::refresh,
                ui::refresh_labels,
                ui::button_colors,
                ui::label_buttons,
                branding::refresh,
                branding::typography,
                smoke_test,
            )
                .chain(),
        )
        .add_systems(Update, ui::workspace.after(ui::refresh));
    {
        let registry = app
            .world_mut()
            .resource_mut::<bevy::asset::io::embedded::EmbeddedAssetRegistry>();
        registry.insert_asset(
            std::path::PathBuf::new(),
            std::path::Path::new("statecraft/kenney/factory.glb"),
            include_bytes!("../../../assets/kenney/factory.glb"),
        );
        registry.insert_asset(
            std::path::PathBuf::new(),
            std::path::Path::new("statecraft/kenney/Textures/colormap.png"),
            include_bytes!("../../../assets/kenney/Textures/colormap.png"),
        );
    }
    // The minimal feature set does not enable global reflection auto-registration.
    // Register the component vocabulary carried by our static Kenney glTF scenes.
    app.register_type::<Transform>()
        .register_type::<GlobalTransform>()
        .register_type::<bevy::transform::components::TransformTreeChanged>()
        .register_type::<Visibility>()
        .register_type::<InheritedVisibility>()
        .register_type::<ViewVisibility>()
        .register_type::<bevy::camera::visibility::VisibilityClass>()
        .register_type::<Name>()
        .register_type::<ChildOf>()
        .register_type::<Children>()
        .register_type::<Mesh3d>()
        .register_type::<MeshMaterial3d<StandardMaterial>>()
        .register_type::<bevy::camera::primitives::Aabb>()
        .register_type::<bevy::gltf::GltfExtras>()
        .register_type::<bevy::gltf::GltfMeshExtras>()
        .register_type::<bevy::gltf::GltfMaterialExtras>()
        .register_type::<bevy::gltf::GltfSceneExtras>()
        .register_type::<bevy::gltf::GltfSceneName>()
        .register_type::<bevy::gltf::GltfMeshName>()
        .register_type::<bevy::gltf::GltfMaterialName>();
    app.run();
}
