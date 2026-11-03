use crate::runtime::{Action, Game, GameClock, Intents};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    window::PrimaryWindow,
    winit::{UpdateMode, WinitSettings},
};
use std::time::Duration;

#[derive(Component)]
pub struct WorldCamera;

#[derive(Resource)]
pub struct Rig {
    pub target: Vec3,
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
    active_until: f64,
    cadence: u8,
    pub unlimited: bool,
}
impl Default for Rig {
    fn default() -> Self {
        Self {
            target: Vec3::new(-1.6, 0.0, 1.3),
            distance: 35.0,
            yaw: 0.0,
            pitch: 0.90,
            active_until: 0.0,
            cadence: 0,
            unlimited: false,
        }
    }
}
impl Rig {
    pub fn focus(&mut self, game: &Game) {
        if game.detail {
            let p = &game.sim.world.provinces[game.selected.0 as usize];
            self.target = Vec3::new(100., 0.18, 100.);
            let _ = p;
            self.distance = 9.0;
            self.pitch = 0.78;
        } else {
            let unlimited = self.unlimited;
            *self = Self::default();
            self.unlimited = unlimited;
        }
    }
    pub fn transform(&self) -> Transform {
        let horizontal = self.distance * self.pitch.cos();
        Transform::from_translation(
            self.target
                + Vec3::new(
                    self.yaw.sin() * horizontal,
                    self.distance * self.pitch.sin(),
                    self.yaw.cos() * horizontal,
                ),
        )
        .looking_at(self.target, Vec3::Y)
    }
}

pub fn map_point(point: [i32; 2]) -> Vec3 {
    Vec3::new(point[0] as f32 / 100.0, 0.18, point[1] as f32 / 100.0)
}

pub fn over_ui(position: Vec2, window: &Window) -> bool {
    (position.x < 304.0 && position.y < 345.0)
        || position.y < 84.0
        || position.y > window.height() - 30.0
}

fn contains(point: Vec2, polygon: &[[i32; 2]]) -> bool {
    let mut inside = false;
    let mut previous = polygon.len() - 1;
    for current in 0..polygon.len() {
        let a = Vec2::new(
            polygon[current][0] as f32 / 100.0,
            polygon[current][1] as f32 / 100.0,
        );
        let b = Vec2::new(
            polygon[previous][0] as f32 / 100.0,
            polygon[previous][1] as f32 / 100.0,
        );
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

#[allow(clippy::too_many_arguments)]
pub fn control(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut camera: Single<(&Camera, &GlobalTransform, &mut Transform), With<WorldCamera>>,
    mut rig: ResMut<Rig>,
    game: Res<Game>,
    clock: Res<GameClock>,
    mut intents: ResMut<Intents>,
    mut pacing: ResMut<WinitSettings>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    mut focus: ResMut<bevy::input_focus::InputFocus>,
) {
    if !window.focused {
        let transform = rig.transform();
        if *camera.2 != transform {
            let k = if camera.2.translation.distance(transform.translation) > 30. {
                1.
            } else {
                1.0 - (-time.delta_secs().min(0.1) * 16.).exp()
            };
            camera.2.translation = camera.2.translation.lerp(transform.translation, k);
            camera.2.rotation = camera.2.rotation.slerp(transform.rotation, k);
        }
        return;
    }
    if keys.just_pressed(KeyCode::F10) {
        rig.unlimited = !rig.unlimited;
    }
    let present = if rig.unlimited {
        bevy::window::PresentMode::AutoNoVsync
    } else {
        bevy::window::PresentMode::AutoVsync
    };
    if window.present_mode != present {
        window.present_mode = present;
    }
    let dt = time.delta_secs().min(0.05);
    let previous = rig.transform();
    let right = Vec3::new(rig.yaw.cos(), 0.0, -rig.yaw.sin());
    let forward = Vec3::new(rig.yaw.sin(), 0.0, rig.yaw.cos());
    let x = f32::from(keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight))
        - f32::from(keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft));
    let y = f32::from(keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp))
        - f32::from(keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown));
    let speed = rig.distance
        * 0.5
        * dt
        * if keys.pressed(KeyCode::ShiftLeft) {
            2.0
        } else {
            1.0
        };
    rig.target += (right * x - forward * y) * speed;
    rig.yaw +=
        (f32::from(keys.pressed(KeyCode::KeyE)) - f32::from(keys.pressed(KeyCode::KeyQ))) * dt;
    let pointer = window.cursor_position();
    let in_map = pointer.is_some_and(|position| !over_ui(position, &window));
    if in_map {
        if buttons.pressed(MouseButton::Right) {
            let pan = rig.distance / window.height() * 1.2;
            rig.target += (-right * motion.delta.x + forward * motion.delta.y) * pan;
        }
        if buttons.pressed(MouseButton::Middle) {
            rig.yaw -= motion.delta.x * 0.005;
            rig.pitch = (rig.pitch + motion.delta.y * 0.005).clamp(0.35, 1.35);
        }
        let wheel = scroll.delta.y
            * if scroll.unit == MouseScrollUnit::Pixel {
                0.02
            } else {
                1.0
            };
        rig.distance = (rig.distance * (-wheel * 0.12).exp())
            .clamp(if game.detail { 5.0 } else { 18.0 }, 75.0);
        if buttons.just_pressed(MouseButton::Left)
            && let Some(position) = pointer
            && let Ok(ray) = camera.0.viewport_to_world(camera.1, position)
            && let Some(distance) =
                ray.intersect_plane(Vec3::new(0.0, 0.18, 0.0), InfinitePlane3d::new(Vec3::Y))
        {
            let mut hit = ray.get_point(distance);
            if !game.detail {
                for _ in 0..5 {
                    let h = crate::landscape::height(&game.sim.world, Vec2::new(hit.x, hit.z));
                    if let Some(d) = ray.intersect_plane(Vec3::Y * h, InfinitePlane3d::new(Vec3::Y))
                    {
                        hit = ray.get_point(d);
                    }
                }
            }
            focus.clear();
            if let Some(p) = game.sim.world.provinces.iter().find(|p| {
                contains(Vec2::new(hit.x, hit.z), &p.polygon)
                    && crate::landscape::height(&game.sim.world, Vec2::new(hit.x, hit.z)) > 0.
            }) {
                intents.0.push(Action::Select(p.id));
                redraw.write(bevy::window::RequestRedraw);
            }
        }
    }
    rig.target.x = rig.target.x.clamp(
        if game.detail { 80. } else { -20. },
        if game.detail { 120. } else { 22. },
    );
    rig.target.z = rig.target.z.clamp(
        if game.detail { 80. } else { -18. },
        if game.detail { 120. } else { 22. },
    );
    let transform = rig.transform();
    let moved = transform.translation.distance_squared(previous.translation) > 0.00001
        || transform.rotation != previous.rotation
        || camera.2.translation.distance_squared(transform.translation) > 0.00001;
    if moved {
        rig.active_until = time.elapsed_secs_f64() + 0.2;
    }
    if *camera.2 != transform {
        let k = if camera.2.translation.distance(transform.translation) > 30. {
            1.
        } else {
            1.0 - (-time.delta_secs().min(0.1) * 16.).exp()
        };
        camera.2.translation = camera.2.translation.lerp(transform.translation, k);
        camera.2.rotation = camera.2.rotation.slerp(transform.rotation, k);
    }
    let cadence = if rig.unlimited || time.elapsed_secs_f64() < rig.active_until {
        255
    } else if clock.paused {
        1
    } else {
        30
    };
    if cadence != rig.cadence {
        pacing.focused_mode = if cadence == 255 {
            UpdateMode::Continuous
        } else {
            UpdateMode::reactive(Duration::from_secs_f64(1.0 / f64::from(cadence)))
        };
        rig.cadence = cadence;
    }
}
