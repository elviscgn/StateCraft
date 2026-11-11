//! Render throughput, separate from simulation steps and event-driven app updates.
use bevy::{
    prelude::*,
    render::{
        RenderApp,
        renderer::{RenderGraph, RenderGraphSystems},
    },
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

#[derive(Resource, Clone, Default)]
pub struct RenderedFrames {
    total: Arc<AtomicU64>,
    samples: Option<Arc<Mutex<VecDeque<Instant>>>>,
}
impl RenderedFrames {
    pub fn take_samples(&self) -> Vec<Instant> {
        self.samples.as_ref().map_or_else(Vec::new, |s| {
            s.lock().expect("render samples").drain(..).collect()
        })
    }
}

/// Cosmetic time stops while paused, in menus or in the background. It never
/// enters simulation state, and resuming cannot jump by time spent away.
#[derive(Resource, Default)]
pub struct SceneryTime(pub f32);

fn advance_scenery(
    time: Res<Time<Real>>,
    clock: Res<crate::runtime::GameClock>,
    brand: Res<crate::branding::BrandState>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    mut scenery: ResMut<SceneryTime>,
) {
    if !clock.paused && !brand.open && window.focused {
        scenery.0 += time.delta_secs().min(0.1);
    }
}

pub struct PerformancePlugin;
impl Plugin for PerformancePlugin {
    fn build(&self, app: &mut App) {
        let mut frames = RenderedFrames::default();
        if app.world().resource::<crate::runtime::Options>().measure {
            frames.samples = Some(Arc::new(Mutex::new(VecDeque::with_capacity(2048))));
        }
        app.insert_resource(frames.clone());
        app.init_resource::<SceneryTime>();
        app.add_systems(
            Update,
            advance_scenery
                .after(crate::runtime::drive_simulation)
                .before(crate::ocean::animate)
                .before(crate::ground::drift_clouds)
                .before(crate::worldtiles::drift_world_clouds),
        );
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
        frames.total.fetch_add(1, Ordering::Relaxed);
        if let Some(samples) = &frames.samples {
            let mut samples = samples.lock().expect("render samples");
            if samples.len() == 2048 {
                samples.pop_front();
            }
            samples.push_back(Instant::now());
        }
    }
}
fn sample_frames(
    frames: Res<RenderedFrames>,
    mut telemetry: ResMut<crate::runtime::Telemetry>,
    mut sample: Local<Option<(Instant, u64)>>,
) {
    let total = frames.total.load(Ordering::Relaxed);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenery_freezes_on_pause_menu_and_focus_loss_without_resuming_away_time() {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<SceneryTime>()
            .init_resource::<crate::runtime::GameClock>()
            .init_resource::<crate::branding::BrandState>()
            .add_systems(Update, advance_scenery);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: true,
                    ..default()
                },
                bevy::window::PrimaryWindow,
            ))
            .id();
        app.world_mut()
            .resource_mut::<crate::runtime::GameClock>()
            .paused = false;
        let update = |app: &mut App, seconds: f32| {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(std::time::Duration::from_secs_f32(seconds));
            app.update();
        };
        update(&mut app, 0.02);
        let before = app.world().resource::<SceneryTime>().0;
        assert!(before > 0.);
        app.world_mut()
            .resource_mut::<crate::runtime::GameClock>()
            .paused = true;
        update(&mut app, 10.);
        assert_eq!(app.world().resource::<SceneryTime>().0, before);
        app.world_mut()
            .resource_mut::<crate::runtime::GameClock>()
            .paused = false;
        app.world_mut()
            .resource_mut::<crate::branding::BrandState>()
            .open = true;
        update(&mut app, 10.);
        assert_eq!(app.world().resource::<SceneryTime>().0, before);
        app.world_mut()
            .resource_mut::<crate::branding::BrandState>()
            .open = false;
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        update(&mut app, 10.);
        assert_eq!(app.world().resource::<SceneryTime>().0, before);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        update(&mut app, 10.);
        assert!((app.world().resource::<SceneryTime>().0 - before - 0.1).abs() < 1e-6);
    }
}
