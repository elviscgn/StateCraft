//! Render throughput, separate from simulation steps and event-driven app updates.
use bevy::{
    prelude::*,
    render::{Render, RenderApp, RenderSystems},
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
        app.sub_app_mut(RenderApp)
            .insert_resource(frames)
            .add_systems(
                Render,
                count_frames
                    .in_set(RenderSystems::Render)
                    .before(bevy::render::renderer::render_system),
            );
        app.add_systems(Update, sample_frames.before(crate::ui::refresh));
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
    let (start, previous) = sample.get_or_insert_with(|| (Instant::now(), total));
    let elapsed = start.elapsed().as_secs_f64();
    if elapsed >= 0.5 {
        telemetry.fps = (total - *previous) as f64 / elapsed;
        *start = Instant::now();
        *previous = total;
    }
}
