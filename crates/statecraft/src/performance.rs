//! Render throughput, separate from simulation steps and event-driven app updates.
use bevy::{
    prelude::*,
    render::{
        RenderApp,
        renderer::{RenderGraph, RenderGraphSystems},
    },
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

#[derive(Resource, Clone, Default)]
struct RenderedFrames(Arc<AtomicU64>);
pub struct PerformancePlugin;
impl Plugin for PerformancePlugin {
    fn build(&self, app: &mut App) {
        let frames = RenderedFrames::default();
        app.insert_resource(frames.clone());
        app.sub_app_mut(RenderApp).insert_resource(frames);
        app.add_systems(Update, sample_frames.before(crate::ui::refresh));
        app.add_systems(Startup, setup_overlay);
        app.add_systems(Update, overlay.after(sample_frames));
    }
    fn finish(&self, app: &mut App) {
        // RenderPlugin installs its base graph in finish, replacing an earlier
        // schedule. Register after that rather than losing the counter at startup.
        app.sub_app_mut(RenderApp)
            .add_systems(RenderGraph, count_frames.in_set(RenderGraphSystems::Finish));
    }
}
fn count_frames(
    frames: Res<RenderedFrames>,
    windows: Query<&bevy::render::view::window::ExtractedWindow>,
) {
    if windows.iter().any(|w| w.swap_chain_texture.is_some()) {
        frames.0.fetch_add(1, Ordering::Relaxed);
    }
}
fn sample_frames(
    frames: Res<RenderedFrames>,
    mut telemetry: ResMut<crate::runtime::Telemetry>,
    mut sample: Local<Option<(Instant, u64)>>,
) {
    let total = frames.0.load(Ordering::Relaxed);
    telemetry.rendered_frames = total;
    let (start, previous) = sample.get_or_insert_with(|| (Instant::now(), total));
    let elapsed = start.elapsed().as_secs_f64();
    if elapsed >= 0.5 {
        telemetry.fps = (total - *previous) as f64 / elapsed;
        *start = Instant::now();
        *previous = total;
    }
}

#[derive(Component)]
struct Counter;
#[derive(Component)]
struct CounterFrame;
fn setup_overlay(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(16),
                bottom: px(64),
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            Pickable::IGNORE,
            BackgroundColor(crate::ui::CARD.with_alpha(0.92)),
            BorderColor::all(crate::ui::LINE),
            GlobalZIndex(20),
            CounterFrame,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("— FPS · starting"),
                TextFont {
                    font_size: FontSize::Px(12.),
                    ..default()
                },
                TextColor(crate::ui::INK2),
                Pickable::IGNORE,
                Counter,
            ));
        });
}
fn overlay(
    telemetry: Res<crate::runtime::Telemetry>,
    clock: Res<crate::runtime::GameClock>,
    options: Res<crate::runtime::Options>,
    rig: Res<crate::camera::Rig>,
    mut labels: Query<&mut Text, With<Counter>>,
    nav: Res<crate::navigation::Navigation>,
    mut frames: Query<&mut Node, With<CounterFrame>>,
) {
    for mut frame in &mut frames {
        let display = if nav.catalogue.is_some() || nav.screen.is_some() {
            Display::None
        } else {
            Display::Flex
        };
        if frame.display != display {
            frame.display = display;
        }
    }
    let value = if options.still() {
        "— FPS · still capture".into()
    } else if telemetry.fps <= 0. {
        "— FPS · waiting for render".into()
    } else if clock.paused && telemetry.fps < 5. && !rig.unlimited {
        format!("{:.0} FPS · idle  |  F10 uncapped", telemetry.fps)
    } else {
        format!(
            "{:.0} FPS · {:.1} ms{}",
            telemetry.fps,
            1000. / telemetry.fps,
            if rig.unlimited { " · uncapped" } else { "" }
        )
    };
    for mut text in &mut labels {
        if text.0 != value {
            text.0.clone_from(&value);
        }
    }
}
