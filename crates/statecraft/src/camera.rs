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
    pub fn for_world(w: &statecraft_sim::World) -> Self {
        if crate::earth::enabled(w) {
            Self {
                target: w
                    .provinces
                    .iter()
                    .find(|p| p.owner == w.player())
                    .map_or(Vec3::ZERO, |p| {
                        map_point(p.center) + Vec3::new(-3.8, 0., 0.7)
                    }),
                distance: 17.,
                pitch: std::f32::consts::FRAC_PI_2 - 0.001,
                ..default()
            }
        } else {
            Self::default()
        }
    }
    pub fn focus_selected(&mut self, game: &Game) {
        let p = &game.sim.world.provinces[game.selected.0 as usize];
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        for r in game
            .sim
            .world
            .provinces
            .iter()
            .filter(|r| r.owner == p.owner)
        {
            for poly in &r.geometry {
                for q in &poly.rings[0] {
                    let v = crate::earth::geo(*q);
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
        }
        if lo.x.is_finite() && lo.x < hi.x {
            let center = (lo + hi) * 0.5;
            self.target = Vec3::new(center.x, 0., center.y);
            self.distance = ((hi - lo).max_element() * 1.2).clamp(0.25, 90.);
            self.pitch = std::f32::consts::FRAC_PI_2 - 0.001;
            self.yaw = 0.;
        }
    }
    pub fn focus(&mut self, game: &Game) {
        if game.detail {
            self.target = Vec3::new(100., 0.18, 100.);
            self.distance = 12.8;
            self.pitch = 0.70;
            self.yaw = std::f32::consts::FRAC_PI_4;
            let land = crate::ground::Land::from_world(&game.sim.world);
            let right = Vec3::new(self.yaw.cos(), 0., -self.yaw.sin());
            let up = Vec3::new(
                -self.yaw.sin() * self.pitch.sin(),
                0.,
                -self.yaw.cos() * self.pitch.sin(),
            );
            let mut lo = Vec2::splat(f32::MAX);
            let mut hi = Vec2::splat(f32::MIN);
            for island in &land.islands {
                for p in &island.ring {
                    let delta = Vec3::new(p.x - 100., 0., p.y - 100.);
                    let screen = Vec2::new(delta.dot(right), delta.dot(up));
                    lo = lo.min(screen);
                    hi = hi.max(screen);
                }
            }
            if lo.x.is_finite() && lo.x < hi.x {
                self.distance = ((hi.y - lo.y) / 0.70).max((hi.x - lo.x) / (1.5 * 0.90));
                let center = (lo + hi) * 0.5;
                self.target += right * center.x
                    + up * ((center.y - self.distance * 0.05) / up.length_squared());
            }
        } else {
            let unlimited = self.unlimited;
            *self = Self::for_world(&game.sim.world);
            self.unlimited = unlimited;
        }
    }
    pub fn focus_province(&mut self, game: &Game) {
        if game.detail {
            self.target = ground_position(&game.sim.world, game.selected);
            self.distance = 6.;
        } else {
            self.focus_selected(game);
        }
    }
    pub fn transform(&self) -> Transform {
        let height = 80.;
        let horizontal = height * self.pitch.cos();
        Transform::from_translation(
            self.target
                + Vec3::new(
                    self.yaw.sin() * horizontal,
                    height * self.pitch.sin(),
                    self.yaw.cos() * horizontal,
                ),
        )
        .looking_at(self.target, Vec3::Y)
    }
}

pub fn map_point(point: [i32; 2]) -> Vec3 {
    Vec3::new(point[0] as f32 / 100.0, 0.18, point[1] as f32 / 100.0)
}

/// National ground coordinates use one uniform scale for all province geometry.
pub fn ground_projection(w: &statecraft_sim::World, at: Vec2) -> Vec3 {
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    for p in w.provinces.iter().filter(|p| p.owner == w.player()) {
        for ring in ground_rings(p) {
            for v in ring {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
    }
    let point = (at - (lo + hi) * 0.5) / (hi - lo).max_element().max(0.001) * 18.;
    Vec3::new(100. + point.x, 0.18, 100. + point.y)
}

pub fn ground_rings(p: &statecraft_sim::Province) -> Vec<Vec<Vec2>> {
    if p.geometry.is_empty() {
        vec![
            p.polygon
                .iter()
                .map(|q| Vec2::new(q[0] as f32 / 100., q[1] as f32 / 100.))
                .collect(),
        ]
    } else {
        p.geometry
            .iter()
            .map(|poly| {
                poly.rings[0]
                    .iter()
                    .map(|q| crate::earth::geo(*q))
                    .collect()
            })
            .collect()
    }
}
pub fn ground_position(w: &statecraft_sim::World, id: statecraft_sim::ProvinceId) -> Vec3 {
    let p = &w.provinces[id.0 as usize];
    ground_projection(
        w,
        Vec2::new(p.center[0] as f32 / 100., p.center[1] as f32 / 100.),
    )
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
    status: (
        Res<crate::branding::BrandState>,
        Res<GameClock>,
        Res<crate::runtime::Options>,
    ),
    navigation: Res<crate::navigation::Navigation>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut camera: Single<
        (
            &mut Camera,
            &GlobalTransform,
            &mut Transform,
            &mut Projection,
        ),
        With<WorldCamera>,
    >,
    land: Res<crate::ground::Land>,
    mut rig: ResMut<Rig>,
    game: Res<Game>,
    mut intents: ResMut<Intents>,
    mut pacing: ResMut<WinitSettings>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    mut focus: ResMut<bevy::input_focus::InputFocus>,
) {
    let (brand, clock, options) = status;
    let physical = if options.still() {
        UVec2::from_array(options.capture_size)
    } else {
        window.physical_size()
    };
    let scale = if options.still() {
        1.
    } else {
        window.scale_factor()
    };
    let rail = (176. * scale) as u32;
    let bar = (56. * scale) as u32;
    let viewport = bevy::camera::Viewport {
        physical_position: UVec2::new(rail, bar),
        physical_size: UVec2::new(
            physical.x.saturating_sub(rail).max(1),
            physical.y.saturating_sub(bar).max(1),
        ),
        ..default()
    };
    if camera.0.viewport.as_ref().is_none_or(|v| {
        v.physical_position != viewport.physical_position
            || v.physical_size != viewport.physical_size
    }) {
        camera.0.viewport = Some(viewport);
    }
    if let Projection::Orthographic(projection) = &mut *camera.3 {
        projection.scale = rig.distance;
    }
    if options.still() {
        *camera.2 = rig.transform();
        return;
    }
    if brand.open {
        return;
    }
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
            if camera.2.translation.distance_squared(transform.translation) < 0.0000001 {
                *camera.2 = transform;
            }
            if camera.2.translation.distance_squared(transform.translation) < 0.0000001 {
                *camera.2 = transform;
            }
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
        - f32::from(keys.pressed(KeyCode::ArrowLeft));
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
    let in_map = pointer.is_some_and(|position| {
        !navigation.covers(position, Vec2::new(window.width(), window.height()))
    });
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
        let earth = crate::earth::enabled(&game.sim.world);
        rig.distance = (rig.distance * (-wheel * 0.12).exp()).clamp(
            if game.detail {
                2.5
            } else if earth {
                0.8
            } else {
                18.
            },
            if earth && !game.detail { 150. } else { 75. },
        );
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
            let selected = if game.detail {
                land.province(Vec2::new(hit.x, hit.z))
            } else if crate::earth::enabled(&game.sim.world) {
                crate::earth::pick(&game.sim.world, Vec2::new(hit.x, hit.z)).or_else(|| {
                    game.sim
                        .world
                        .countries
                        .iter()
                        .filter_map(|c| {
                            let p = game.sim.world.provinces.iter().find(|p| p.owner == c.id)?;
                            let mut at = map_point(p.center);
                            at.y = crate::earth::height(Vec2::new(at.x, at.z)) + 0.09;
                            let screen = camera.0.world_to_viewport(camera.1, at).ok()?;
                            (screen.distance(position) < 10.)
                                .then_some((screen.distance(position), p.id))
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|p| p.1)
                })
            } else {
                game.sim
                    .world
                    .provinces
                    .iter()
                    .find(|p| {
                        contains(Vec2::new(hit.x, hit.z), &p.polygon)
                            && crate::landscape::height(&game.sim.world, Vec2::new(hit.x, hit.z))
                                > 0.
                    })
                    .map(|p| p.id)
            };
            if let Some(id) = selected {
                intents.0.push(Action::Select(id));
                redraw.write(bevy::window::RequestRedraw);
            }
        }
    }
    rig.target.x = rig.target.x.clamp(
        if game.detail {
            80.
        } else if crate::earth::enabled(&game.sim.world) {
            -47.
        } else {
            -20.
        },
        if game.detail {
            120.
        } else if crate::earth::enabled(&game.sim.world) {
            47.
        } else if crate::earth::enabled(&game.sim.world) {
            24.
        } else {
            22.
        },
    );
    rig.target.z = rig.target.z.clamp(
        if game.detail {
            80.
        } else if crate::earth::enabled(&game.sim.world) {
            -24.
        } else {
            -18.
        },
        if game.detail {
            120.
        } else if crate::earth::enabled(&game.sim.world) {
            24.
        } else {
            22.
        },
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
        if camera.2.translation.distance_squared(transform.translation) < 0.0000001 {
            *camera.2 = transform;
        }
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
