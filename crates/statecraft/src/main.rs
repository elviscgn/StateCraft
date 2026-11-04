mod banners;
mod branding;
mod camera;
mod chrome;
mod coast;
mod construction;
mod construction_ui;
mod curved;
mod earth;
mod ground;
mod icons;
mod input;
mod kenney;
mod landscape;
mod navigation;
mod performance;
mod region;
mod runtime;
mod scatter;
mod scene;
mod settlements;
mod surface;
mod towns;
mod ui;
mod worldtiles;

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
        game.detail = !options.world_view;
    }
    let mut rig = camera::Rig::for_world(&game.sim.world);
    if game.detail {
        rig.focus(&game);
    }
    if options.focus_country.is_some() && !game.detail {
        rig.focus_selected(&game);
    }
    if let Some([x, z, distance]) = options.capture_view {
        rig.target = Vec3::new(x, 0., z);
        rig.distance = distance;
    }
    let measure_run = options.measure;
    let title = if options.peak_test {
        "StateCraft · Peak Earth planning"
    } else if options.earth_smoke {
        "StateCraft · Earth validation"
    } else if options.smoke {
        "StateCraft · isolated validation"
    } else {
        "StateCraft"
    };
    let capture_scale = options.still();
    let mut navigation = navigation::Navigation::default();
    if options.capture_panel {
        navigation.open(navigation::Screen::Economy);
    }
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb_u8(32, 32, 29)))
        .insert_resource(if measure_run {
            WinitSettings {
                focused_mode: UpdateMode::Continuous,
                unfocused_mode: UpdateMode::Continuous,
            }
        } else {
            WinitSettings {
                focused_mode: UpdateMode::reactive(Duration::from_secs_f64(1.0 / 30.0)),
                unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs(1)),
            }
        })
        .insert_resource(game)
        .insert_resource(rig)
        .insert_resource(options)
        .init_resource::<Intents>()
        .init_resource::<input::Regions>()
        .init_resource::<input::MapPointer>()
        .insert_resource(navigation)
        .init_resource::<branding::BrandState>()
        .init_resource::<GameClock>()
        .init_resource::<Telemetry>()
        .init_resource::<earth::EarthCache>()
        .init_resource::<landscape::MapStyle>()
        .init_resource::<worldtiles::Tiles>()
        .init_resource::<curved::Curves>()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: title.into(),
                visible: !capture_scale,
                focused: !capture_scale,
                resolution: if capture_scale {
                    WindowResolution::new(1440, 900).with_scale_factor_override(1.)
                } else {
                    WindowResolution::new(1440, 900)
                },
                resize_constraints: bevy::window::WindowResizeConstraints {
                    min_width: if capture_scale { 320. } else { 1024. },
                    min_height: if capture_scale { 240. } else { 768. },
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
                kenney::setup,
                ground::setup,
                runtime::frame_settlement,
                icons::setup,
                chrome::setup,
                ui::setup,
                worldtiles::spawn_clouds,
                banners::vignette,
                construction::setup,
                construction::setup_visuals,
                construction_ui::setup,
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
                (scene::sync_scene, ground::sync).chain(),
                landscape::update,
                earth::update,
                worldtiles::stream,
                settlements::update,
                scene::animate_cargo,
                (ui::responsive, ui::refresh).chain(),
                ui::refresh_labels,
                ui::button_colors,
                ui::label_buttons,
                branding::refresh,
                branding::typography,
                smoke_test,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (ui::workspace, ui::scrolling).chain().after(ui::refresh),
        )
        .add_systems(Update, measure.before(camera::control))
        .add_systems(Update, worldtiles::drift_world_clouds)
        .add_systems(
            PostUpdate,
            input::collect.after(bevy::ui::UiSystems::PostLayout),
        )
        .add_systems(
            Update,
            (ui::setup_labels, curved::setup)
                .chain()
                .before(ui::refresh_labels)
                .after(apply_intents),
        )
        .add_systems(Update, curved::layout.after(ui::refresh_labels))
        .add_systems(Update, chrome::refresh.after(branding::refresh))
        .add_systems(
            Update,
            (banners::sync, banners::layout)
                .chain()
                .after(ui::refresh_labels),
        )
        .add_systems(
            Update,
            (
                scatter::stream,
                ground::stream_towns,
                ground::drift_clouds,
                ground::stream_tiles,
                ground::selection_glow,
                construction::pointer,
                construction::reconcile,
                construction::visuals,
                construction_ui::refresh,
            )
                .chain()
                .after(ground::sync)
                .after(apply_intents),
        );
    kenney::register(&mut app);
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
