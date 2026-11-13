mod banners;
mod battle_feed;
mod battle_hud;
mod branding;
mod camera;
mod chrome;
mod clearing;
mod coast;
mod construction;
mod construction_ui;
mod earth;
mod earth_acceptance;
mod facility_inspector;
mod factories_ui;
mod freight_visuals;
mod ground;
mod icons;
mod input;
mod item_search;
mod journey_ui;
mod kenney;
mod kit;
mod landscape;
mod market_ui;
mod navigation;
mod ocean;
mod performance;
mod plants;
mod play;
mod props;
mod region;
mod retained_ui;
mod runtime;
mod scatter;
mod scene;
mod settlements;
mod surface;
mod townground;
mod towns;
mod ui;
mod ui_review;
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
    if !options.smoke || options.provincial_slice || options.earth_economy_smoke {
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
        rig.frame_town = None;
    }
    let measure_run = options.measure;
    let title = if options.provincial_slice {
        "StateCraft · Experimental provincial chain"
    } else if options.peak_test {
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
    if options.provincial_slice {
        navigation.open_tab(navigation::Screen::Economy, 5);
    }
    if let Some(screen) = &options.capture_screen {
        use navigation::Screen;
        match screen.as_str() {
            "summary" | "plant" | "inspect-road" | "inspect-port" | "inspect-school"
            | "inspect-university" | "inspect-generator" | "inspect-grid" | "inspect-park"
            | "inspect-access" => navigation.close(),
            "country" => navigation.open(Screen::Country),
            "budget" => navigation.open_tab(Screen::Country, 1),
            "people" => navigation.open_tab(Screen::Country, 2),
            "country-economy" => navigation.open_tab(Screen::Country, 3),
            "inventory" => navigation.open_tab(Screen::Country, 4),
            "opportunities" => {
                navigation.open_tab(Screen::Economy, 2);
                navigation.show_margins = true;
            }
            "diplomacy" => navigation.open(Screen::Diplomacy),
            "military" => navigation.open(Screen::Military),
            "factories" => navigation.open(Screen::Factories),
            "technology" => navigation.open(Screen::Technology),
            "skills" => navigation.open(Screen::Skills),
            "rankings" => navigation.open(Screen::Rankings),
            "rankings-resources" => navigation.open_tab(Screen::Rankings, 1),
            "rankings-untracked" | "rankings-gdp" => navigation.open_tab(Screen::Rankings, 4),
            "rankings-graphs" => navigation.open_tab(Screen::Rankings, 5),
            "rankings-education" => navigation.open_tab(Screen::Rankings, 6),
            "rankings-power" => navigation.open_tab(Screen::Rankings, 7),
            "rankings-military" => navigation.open_tab(Screen::Rankings, 8),
            "rankings-industry" => navigation.open_tab(Screen::Rankings, 9),
            "provinces" => navigation.open(Screen::Provinces),
            name => navigation.open_tab(
                Screen::Economy,
                match name {
                    "economy" => 0,
                    "production" => 1,
                    "markets" => 2,
                    "trade" => 3,
                    "companies" => 4,
                    "logistics" => 5,
                    _ => unreachable!("validated capture screen"),
                },
            ),
        }
    }
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb_u8(32, 32, 29)))
        .insert_resource(if measure_run {
            WinitSettings {
                focused_mode: camera::capped_mode(60),
                unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs(1)),
            }
        } else {
            WinitSettings {
                focused_mode: UpdateMode::reactive_low_power(Duration::from_secs_f64(1.0 / 30.0)),
                unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs(1)),
            }
        })
        .insert_resource(game)
        .insert_resource(rig)
        .insert_resource(options)
        .init_resource::<Intents>()
        .insert_resource(item_search::Search {
            query: if capture_scale {
                std::env::var("STATECRAFT_UI_REVIEW_QUERY").unwrap_or_default()
            } else {
                String::new()
            },
            ..default()
        })
        .init_resource::<market_ui::OrderFeedback>()
        .init_resource::<input::Regions>()
        .init_resource::<input::MapPointer>()
        .insert_resource(navigation)
        .init_resource::<branding::BrandState>()
        .init_resource::<GameClock>()
        .init_resource::<Telemetry>()
        .init_resource::<clearing::Clearing>()
        .init_resource::<earth::EarthCache>()
        .init_resource::<landscape::MapStyle>()
        .init_resource::<worldtiles::Tiles>()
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
        .add_plugins(ocean::OceanPlugin)
        .add_systems(
            Startup,
            (
                scene::setup,
                kenney::setup,
                kit::setup,
                freight_visuals::setup,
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
                journey_ui::setup,
                branding::setup,
                settlements::labels,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                (warm_up_renderer, capture_still).chain(),
                (item_search::sync, branding::keyboard).chain(),
                keyboard,
                apply_intents,
                drive_simulation,
                (camera::control, camera::pace).chain(),
                (scene::sync_scene, ground::sync, ground::loading_card).chain(),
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
                (smoke_test, provincial_smoke).chain(),
            )
                .chain(),
        )
        .add_systems(
            Update,
            // Rebuilt panels must be styled in the same frame: colours, weights and
            // labels applied a frame later showed as a flicker on every tick.
            (ui::workspace, ui::scrolling)
                .chain()
                .after(ui::refresh)
                .before(ui::button_colors),
        )
        .add_systems(Update, earth_acceptance::run.after(ui::workspace))
        .init_resource::<battle_hud::BattleHud>()
        .init_resource::<battle_feed::Feed>()
        .init_resource::<battle_feed::ShownShares>()
        .init_resource::<battle_feed::ShownGround>()
        .add_systems(Startup, (battle_feed::setup, battle_feed::setup_hotbar))
        .add_systems(
            Update,
            (
                battle_feed::collect,
                battle_feed::tick,
                battle_feed::sync_hotbar,
                battle_feed::animate_pops,
            )
                .chain(),
        )
        .add_systems(
            PostUpdate,
            (battle_feed::smooth_shares, battle_feed::smooth_ground)
                .before(bevy::ui::UiSystems::Prepare),
        )
        .add_systems(Last, runtime::auto_backup)
        .add_systems(Startup, battle_hud::setup)
        .add_systems(
            Update,
            (
                battle_hud::sync,
                battle_hud::animate,
                battle_hud::place_markers,
                battle_hud::animate_banners,
            )
                .chain()
                .after(ui::workspace),
        )
        .add_systems(
            Update,
            journey_ui::refresh
                .after(ui::workspace)
                .before(ui::button_colors),
        )
        .add_systems(
            Update,
            measure.after(drive_simulation).before(camera::control),
        )
        .add_systems(Update, worldtiles::drift_world_clouds)
        .add_systems(
            Update,
            ground::frame_town
                .after(capture_still)
                .after(apply_intents)
                .before(camera::control),
        )
        .add_systems(
            PostUpdate,
            input::collect.after(bevy::ui::UiSystems::PostLayout),
        )
        .add_systems(
            Update,
            ui::setup_labels
                .before(ui::refresh_labels)
                .after(apply_intents),
        )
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
                construction::pointer,
                construction::reconcile,
                clearing::update,
                scatter::stream,
                ground::stream_towns,
                props::stream,
                ground::drift_clouds,
                ocean::animate,
                ground::fade_streets,
                ground::stream_tiles,
                ground::selection_glow,
                construction::visuals,
                freight_visuals::animate,
                construction_ui::refresh,
            )
                .chain()
                .after(ground::sync)
                .after(apply_intents),
        );
    app.add_observer(ui::activate);
    app.init_resource::<ui_review::Review>()
        .add_systems(Update, ui_review::capture.after(ui::workspace));
    kenney::register(&mut app);
    kit::register(&mut app);
    app.init_resource::<props::Props>();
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
