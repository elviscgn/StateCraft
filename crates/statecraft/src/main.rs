mod branding;
mod camera;
mod coast;
mod earth;
mod landscape;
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
    let game = Game::open(&options);
    let mut rig = camera::Rig::for_world(&game.sim.world);
    if options.focus_country.is_some() {
        rig.focus_selected(&game);
    }
    App::new()
        .insert_resource(ClearColor(Color::srgb_u8(17, 31, 40)))
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::reactive(Duration::from_secs_f64(1.0 / 30.0)),
            unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs(1)),
        })
        .insert_resource(game)
        .insert_resource(rig)
        .insert_resource(options)
        .init_resource::<Intents>()
        .init_resource::<branding::BrandState>()
        .init_resource::<GameClock>()
        .init_resource::<Telemetry>()
        .init_resource::<earth::EarthCache>()
        .init_resource::<region::RegionalPaint>()
        .init_resource::<landscape::MapStyle>()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "StateCraft — Earth / Fictional Nations".into(),
                resolution: WindowResolution::new(1440, 900),
                resize_constraints: bevy::window::WindowResizeConstraints {
                    min_width: 1280.0,
                    min_height: 820.0,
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
                ui::button_colors,
                ui::label_buttons,
                branding::refresh,
                branding::typography,
                smoke_test,
            )
                .chain(),
        )
        .run();
}
