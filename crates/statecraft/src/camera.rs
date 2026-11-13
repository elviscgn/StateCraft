use crate::runtime::{Action, Game, GameClock, Intents};
use bevy::{
    input::{
        gestures::PinchGesture,
        mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    },
    prelude::*,
    window::PrimaryWindow,
    winit::{UpdateMode, WinitSettings},
};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

#[derive(Component)]
pub struct WorldCamera;

/// The equirectangular world spans 360 degrees over this many map units.
pub const WORLD_WIDTH: f32 = 90.;
/// Playable band, about 84°N to 58°S: polar caps hold no provinces and are cropped.
pub const BAND_NORTH: f32 = -21.;
pub const BAND_SOUTH: f32 = 14.5;
/// Wraps an east-west coordinate into [-WORLD_WIDTH/2, WORLD_WIDTH/2).
pub fn wrap_x(x: f32) -> f32 {
    x - WORLD_WIDTH * ((x + WORLD_WIDTH * 0.5) / WORLD_WIDTH).floor()
}
/// Shifts `x` by whole world widths so it is the copy nearest `reference`.
pub fn nearest_copy(x: f32, reference: f32) -> f32 {
    x + WORLD_WIDTH * ((reference - x) / WORLD_WIDTH).round()
}
/// Largest vertical view that still fills the usable canvas with the world.
pub fn fit_distance(aspect: f32) -> f32 {
    (WORLD_WIDTH / aspect.max(0.5)).min(BAND_SOUTH - BAND_NORTH)
}
/// Keeps the world-map camera inside its bounds: fitted zoom-out, wrapped east-west,
/// clamped north-south. `follow` receives the same wrap shift to avoid a visual jump.
pub fn constrain_map(rig: &mut Rig, aspect: f32, follow: Option<&mut f32>) {
    rig.distance = rig.distance.min(fit_distance(aspect));
    rig.shown = rig.shown.min(fit_distance(aspect));
    let wrapped = wrap_x(rig.target.x);
    let shift = wrapped - rig.target.x;
    if shift != 0. {
        rig.target.x = wrapped;
        if let Some(x) = follow {
            *x += shift;
        }
    }
    let half = if rig.shown > 0. {
        rig.shown
    } else {
        rig.distance
    } * 0.5;
    let (low, high) = (BAND_NORTH + half, BAND_SOUTH - half);
    rig.target.z = rig.target.z.clamp(low.min(high), high.max(low));
}
/// Zooms about a cursor (viewport NDC, y up) so the ground point under it stays put.
pub fn anchored_zoom(
    rig: &mut Rig,
    factor: f32,
    cursor: Option<Vec2>,
    _aspect: f32,
    range: (f32, f32),
) {
    rig.distance = (rig.distance * factor).clamp(range.0, range.1.max(range.0));
    rig.zoom_cursor = cursor;
}

/// Vertical two-finger scroll and mouse wheel zoom, independent of Retina scaling.
pub fn scroll_zoom_factor(y: f32, unit: MouseScrollUnit, scale: f32) -> f32 {
    let amount = match unit {
        MouseScrollUnit::Pixel => y / scale.max(1.) * 0.0035,
        MouseScrollUnit::Line => y * 0.10,
    };
    (-amount).exp()
}

#[derive(Resource)]
pub struct Rig {
    pub target: Vec3,
    pub distance: f32,
    /// Eased distance actually shown; follows `distance` so zoom is damped.
    pub shown: f32,
    pub yaw: f32,
    pub pitch: f32,
    active_until: f64,
    pub unlimited: bool,
    zoom_cursor: Option<Vec2>,
    /// Province whose main town `ground::frame_town` centres once its board is ready.
    pub frame_town: Option<statecraft_sim::ProvinceId>,
}
impl Default for Rig {
    fn default() -> Self {
        Self {
            target: Vec3::new(-1.6, 0.0, 1.3),
            distance: 35.0,
            shown: 0.,
            yaw: 0.0,
            pitch: 0.90,
            active_until: 0.0,
            unlimited: false,
            zoom_cursor: None,
            frame_town: None,
        }
    }
}
impl Rig {
    fn advance_zoom(&mut self, dt: f32, aspect: f32) {
        let before = if self.shown > 0. {
            self.shown
        } else {
            self.distance
        };
        let next = before + (self.distance - before) * (1. - (-dt.min(0.1) * 22.).exp());
        self.shown = if (next - self.distance).abs() < self.distance * 0.0001 {
            self.distance
        } else {
            next
        };
        if let Some(n) = self.zoom_cursor {
            let right = Vec3::new(self.yaw.cos(), 0., -self.yaw.sin());
            let forward = Vec3::new(self.yaw.sin(), 0., self.yaw.cos());
            let offset =
                right * (n.x * aspect * 0.5) - forward * (n.y * 0.5 / self.pitch.sin().max(0.2));
            self.target += offset * (before - self.shown);
        }
        if self.shown == self.distance {
            self.zoom_cursor = None;
        }
    }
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
        self.zoom_cursor = None;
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
        self.zoom_cursor = None;
        if game.detail {
            refocus_ground(game, true);
            self.target = Vec3::new(100., 0.18, 100.);
            self.distance = 12.8;
            self.pitch = 0.70;
            self.yaw = std::f32::consts::FRAC_PI_4;
            // Framing needs island outlines only, not relief, rivers or town plans.
            let (islands, _, _) =
                crate::ground::Land::islands_for(&game.sim.world, game.ground_country);
            let right = Vec3::new(self.yaw.cos(), 0., -self.yaw.sin());
            let up = Vec3::new(
                -self.yaw.sin() * self.pitch.sin(),
                0.,
                -self.yaw.cos() * self.pitch.sin(),
            );
            let mut lo = Vec2::splat(f32::MAX);
            let mut hi = Vec2::splat(f32::MIN);
            // Frame the province the board is centred on, not the whole nation.
            let focus = ground_focus(&game.sim.world, game.ground_country);
            // The town, not the empty middle of the province, is what opens on screen.
            self.frame_town = focus;
            let owned = |i: &&crate::ground::Island| Some(i.province) == focus;
            // Frame the main cluster: islands near the country's largest landmass, so a
            // distant outlying province does not leave the view mostly empty sea.
            let anchor = islands
                .iter()
                .filter(owned)
                .max_by(|a, b| {
                    let size = |i: &crate::ground::Island| {
                        let (l, h) = i.bounds();
                        (h - l).length()
                    };
                    size(a).total_cmp(&size(b))
                })
                .map(|i| {
                    let (l, h) = i.bounds();
                    (l + h) * 0.5
                });
            for island in islands.iter().filter(owned).filter(|i| {
                anchor.is_none_or(|a| {
                    let (l, h) = i.bounds();
                    ((l + h) * 0.5).distance(a) < 9.
                })
            }) {
                for p in &island.ring {
                    let delta = Vec3::new(p.x - 100., 0., p.y - 100.);
                    let screen = Vec2::new(delta.dot(right), delta.dot(up));
                    lo = lo.min(screen);
                    hi = hi.max(screen);
                }
            }
            if lo.x.is_finite() && lo.x < hi.x {
                // Close enough that the town's detailed districts load (they stream
                // in at 6 and nearer); a large province is then framed at its middle.
                self.distance = ((hi.y - lo.y) / 0.70)
                    .max((hi.x - lo.x) / (1.5 * 0.90))
                    .min(6.);
                let center = (lo + hi) * 0.5;
                self.target += right * center.x
                    + up * ((center.y - self.distance * 0.05) / up.length_squared());
            }
        } else {
            let unlimited = self.unlimited;
            *self = Self::for_world(&game.sim.world);
            // Returning from a foreign Ground visit should frame that country
            // rather than unexpectedly jumping back to the led nation's capital.
            if game.inspected_country() != game.sim.world.player() {
                self.focus_selected(game);
            }
            self.unlimited = unlimited;
        }
    }
    pub fn focus_province(&mut self, game: &Game) {
        if game.detail {
            refocus_ground(game, false);
            self.target = ground_position_for(&game.sim.world, game.ground_country, game.selected);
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

/// Smallest span (map units, longitude / 4) of the 18-unit Ground board, so a
/// tiny province is not blown up past its buildings' scale.
pub const GROUND_SPAN: f32 = 0.3;
/// Ground is re-centred once the focused province sits further than this share of
/// the span from the board's centre.
const RECENTRE: f32 = 0.3;

/// The province the Ground board is centred on. Presentation only: it never
/// reaches the simulation. `u32::MAX` means "the viewed nation's capital".
static GROUND_FOCUS: AtomicU32 = AtomicU32::new(u32::MAX);

fn province_bounds(p: &statecraft_sim::Province) -> (Vec2, Vec2) {
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    for ring in ground_rings(p) {
        for v in ring {
            lo = lo.min(v);
            hi = hi.max(v);
        }
    }
    (lo, hi)
}

/// The province Ground centres on for `viewed`: the stored focus while that nation
/// still owns it, otherwise its seat of government, otherwise its largest town.
pub fn ground_focus(
    w: &statecraft_sim::World,
    viewed: statecraft_sim::CountryId,
) -> Option<statecraft_sim::ProvinceId> {
    let stored = GROUND_FOCUS.load(Ordering::Relaxed);
    if let Some(p) = w.provinces.get(stored as usize)
        && p.owner == viewed
    {
        return Some(p.id);
    }
    let seat = w.countries[viewed.0 as usize]
        .army
        .capital
        .filter(|p| w.provinces[p.0 as usize].owner == viewed);
    seat.or_else(|| {
        w.settlements
            .iter()
            .filter(|s| !s.rural && w.provinces[s.province.0 as usize].owner == viewed)
            .max_by_key(|s| (s.population, std::cmp::Reverse(s.id.0)))
            .map(|s| s.province)
    })
    .or_else(|| w.provinces.iter().find(|p| p.owner == viewed).map(|p| p.id))
}

/// Centre and span (map units) of the Ground board for `viewed`: the focused
/// province fills the board, so its scale depends on that province alone and
/// conquering more land never shrinks it. A one-province nation looks exactly
/// as it did when the board fitted the whole nation.
pub fn ground_frame(w: &statecraft_sim::World, viewed: statecraft_sim::CountryId) -> (Vec2, f32) {
    let Some(focus) = ground_focus(w, viewed) else {
        return (Vec2::ZERO, GROUND_SPAN);
    };
    let (lo, hi) = province_bounds(&w.provinces[focus.0 as usize]);
    ((lo + hi) * 0.5, (hi - lo).max_element().max(GROUND_SPAN))
}

/// Centres Ground on the selected province when it is the viewed nation's and
/// `always` is set or it has drifted off the middle of the board. `ground::sync`
/// rebuilds the board when the frame changes.
pub fn refocus_ground(game: &Game, always: bool) {
    let w = &game.sim.world;
    let Some(p) = w.provinces.get(game.selected.0 as usize) else {
        return;
    };
    if p.owner != game.ground_country {
        return;
    }
    let (centre, span) = ground_frame(w, game.ground_country);
    let (lo, hi) = province_bounds(p);
    let off = ((lo + hi) * 0.5 - centre).abs().max_element();
    if always || off > span * RECENTRE {
        GROUND_FOCUS.store(u32::from(p.id.0), Ordering::Relaxed);
    }
}

/// National ground coordinates use one uniform scale for all province geometry.
pub fn ground_projection(w: &statecraft_sim::World, at: Vec2) -> Vec3 {
    ground_projection_for(w, w.player(), at)
}

/// Projects a geographic point into the currently visited country's local ground.
pub fn ground_projection_for(
    w: &statecraft_sim::World,
    viewed: statecraft_sim::CountryId,
    at: Vec2,
) -> Vec3 {
    let (centre, span) = ground_frame(w, viewed);
    let point = (at - centre) / span * 18.;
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
    ground_position_for(w, w.player(), id)
}

/// Resolve a province inside the currently visited nation's coordinate frame.
pub fn ground_position_for(
    w: &statecraft_sim::World,
    viewed: statecraft_sim::CountryId,
    id: statecraft_sim::ProvinceId,
) -> Vec3 {
    let p = &w.provinces[id.0 as usize];
    ground_projection_for(
        w,
        viewed,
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

/// Press position and whether the current left press has become a drag.
type Status<'w, 's> = (
    Res<'w, crate::branding::BrandState>,
    Res<'w, crate::runtime::Options>,
    MessageReader<'w, 's, PinchGesture>,
    Local<'s, crate::input::Gesture>,
    ResMut<'w, crate::input::MapPointer>,
    Res<'w, crate::input::Regions>,
    Res<'w, crate::construction::Construction>,
    Res<'w, crate::landscape::MapStyle>,
    Option<Res<'w, crate::item_search::Search>>,
);
#[allow(clippy::too_many_arguments)]
pub fn control(
    time: Res<Time<Real>>,
    status: Status,
    navigation: Res<crate::navigation::Navigation>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Single<&Window, With<PrimaryWindow>>,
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
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    mut focus: ResMut<bevy::input_focus::InputFocus>,
) {
    let (
        brand,
        options,
        mut pinch,
        mut drag,
        mut pointer_state,
        regions,
        construction,
        style,
        search,
    ) = status;
    pointer_state.click = None;
    pointer_state.double = false;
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
    if options.still() && crate::earth::enabled(&game.sim.world) && !game.detail {
        let aspect =
            (physical.x as f32 / scale - 176.).max(1.) / (physical.y as f32 / scale - 56.).max(1.);
        constrain_map(&mut rig, aspect, None);
    }
    if options.still() || rig.shown <= 0. {
        rig.shown = rig.distance;
    } else {
        let aspect = (window.width() - 176.).max(1.) / (window.height() - 56.).max(1.);
        rig.advance_zoom(time.delta_secs(), aspect);
    }
    if game.detail && land.viewed == Some(game.ground_country) {
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        for island in &land.islands {
            if game.sim.world.provinces[island.province.0 as usize].owner == game.ground_country {
                let (a, b) = island.bounds();
                lo = lo.min(a);
                hi = hi.max(b);
            }
        }
        if lo.is_finite() && hi.is_finite() {
            rig.target.x = rig.target.x.clamp(lo.x - 0.5, hi.x + 0.5);
            rig.target.z = rig.target.z.clamp(lo.y - 0.5, hi.y + 0.5);
            rig.distance = rig.distance.min(24.);
            rig.shown = rig.shown.min(24.);
        }
    }
    set_scale(&mut camera.3, rig.shown);
    if options.still() {
        camera.2.set_if_neq(rig.transform());
        return;
    }
    if brand.open {
        return;
    }
    if !window.focused {
        if game.detail && land.viewed == Some(game.ground_country) {
            let mut lo = Vec2::splat(f32::MAX);
            let mut hi = Vec2::splat(f32::MIN);
            for island in &land.islands {
                if game.sim.world.provinces[island.province.0 as usize].owner == game.ground_country
                {
                    let (a, b) = island.bounds();
                    lo = lo.min(a);
                    hi = hi.max(b);
                }
            }
            if lo.is_finite() && hi.is_finite() {
                rig.target.x = rig.target.x.clamp(lo.x - 0.5, hi.x + 0.5);
                rig.target.z = rig.target.z.clamp(lo.y - 0.5, hi.y + 0.5);
                rig.distance = rig.distance.min(24.);
                rig.shown = rig.shown.min(24.);
            }
        }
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
        }
        return;
    }
    if search.as_ref().is_some_and(|s| s.block_shortcuts) {
        if buttons.just_pressed(MouseButton::Left)
            && window.cursor_position().is_some_and(|p| !regions.covers(p))
        {
            focus.clear();
        }
        return;
    }
    if keys.just_pressed(KeyCode::F10) {
        rig.unlimited = !rig.unlimited;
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
    let pinch_total: f32 = pinch.read().map(|p| p.0).sum();
    let pointer = window.cursor_position();
    let in_map = pointer.is_some_and(|position| {
        !navigation.covers(position, Vec2::new(window.width(), window.height()))
            && !regions.covers(position)
    });
    let drag_delta = drag.update(
        pointer,
        buttons.pressed(MouseButton::Left),
        buttons.just_pressed(MouseButton::Left),
        buttons.just_released(MouseButton::Left),
        in_map,
        time.elapsed_secs_f64(),
        &mut pointer_state,
    );
    if in_map {
        if buttons.pressed(MouseButton::Right) {
            let pan = rig.shown / (window.height() - 56.).max(1.);
            let depth = 1. / rig.pitch.sin().max(0.2);
            rig.target +=
                (-right * motion.delta.x - forward * motion.delta.y * depth) * pan / scale;
        }
        if buttons.pressed(MouseButton::Middle) {
            rig.yaw -= motion.delta.x * 0.005;
            rig.pitch = (rig.pitch + motion.delta.y * 0.005).clamp(0.35, 1.35);
        }
        let earth = crate::earth::enabled(&game.sim.world);
        let view = Vec2::new(
            (window.width() - 176.).max(1.),
            (window.height() - 56.).max(1.),
        );
        let aspect = view.x / view.y;
        let range = (
            if game.detail {
                0.45
            } else if earth {
                0.8
            } else {
                18.
            },
            if earth && !game.detail {
                fit_distance(aspect)
            } else {
                75.
            },
        );
        let cursor = pointer.map(|p| {
            Vec2::new(
                ((p.x - 176.) / view.x) * 2. - 1.,
                1. - ((p.y - 56.) / view.y) * 2.,
            )
        });
        if scroll.delta != Vec2::ZERO {
            debug!(unit = ?scroll.unit, delta = ?scroll.delta, "map scroll");
        }
        let per_pixel = rig.shown / view.y;
        let depth = 1. / rig.pitch.sin().max(0.2);
        if scroll.delta.y != 0. {
            anchored_zoom(
                &mut rig,
                scroll_zoom_factor(scroll.delta.y, scroll.unit, scale),
                cursor,
                aspect,
                range,
            );
        }
        if pinch_total != 0. {
            anchored_zoom(
                &mut rig,
                (1. + pinch_total.clamp(-0.8, 3.)).recip(),
                cursor,
                aspect,
                range,
            );
        }
        // Press and hold, then drag, to pan; a short click without movement selects.
        if drag_delta != Vec2::ZERO {
            rig.zoom_cursor = None;
            rig.target += (-right * drag_delta.x - forward * drag_delta.y * depth) * per_pixel;
        }
        if pointer_state.double && construction.tool.is_none() {
            let factor = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                2.
            } else {
                0.5
            };
            anchored_zoom(&mut rig, factor, cursor, aspect, range);
        }
        let clicked = pointer_state.click.is_some() && construction.tool.is_none();
        if clicked
            && let Some(position) = pointer
            && let Ok(ray) = camera.0.viewport_to_world(camera.1, position)
            && let Some(distance) =
                ray.intersect_plane(Vec3::new(0.0, 0.18, 0.0), InfinitePlane3d::new(Vec3::Y))
        {
            let mut hit = ray.get_point(distance);
            if !game.detail && crate::earth::enabled(&game.sim.world) {
                hit.x = wrap_x(hit.x);
            }
            if game.detail {
                for _ in 0..4 {
                    let h = land.height(Vec2::new(hit.x, hit.z));
                    if let Some(d) =
                        ray.intersect_plane(Vec3::new(0., h, 0.), InfinitePlane3d::new(Vec3::Y))
                    {
                        hit = ray.get_point(d);
                    }
                }
            }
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
                            at.x = nearest_copy(at.x, rig.target.x);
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
            let deposit = if !game.detail
                && crate::earth::enabled(&game.sim.world)
                && style.mode == 5
                && rig.shown < 9.
            {
                crate::earth::pick_resource(
                    &game.sim.world,
                    Vec2::new(hit.x, hit.z),
                    rig.shown.max(0.1),
                    style.resource_filter,
                )
                // Only the picked province's markers are drawn, so only they can be hit.
                .filter(|&i| {
                    game.province_picked && game.sim.world.deposits[i].province == game.selected
                })
            } else {
                None
            };
            if let Some(index) = deposit {
                intents.0.push(Action::SelectDeposit(index));
                redraw.write(bevy::window::RequestRedraw);
            } else if let Some(id) = selected {
                intents.0.push(Action::MapPick(id));
                redraw.write(bevy::window::RequestRedraw);
            }
        }
    }
    if crate::earth::enabled(&game.sim.world) && !game.detail {
        let aspect = (window.width() - 176.).max(1.) / (window.height() - 56.).max(1.);
        constrain_map(&mut rig, aspect, Some(&mut camera.2.translation.x));
    } else {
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
    }
    let transform = rig.transform();
    let moved = transform.translation.distance_squared(previous.translation) > 0.00001
        || transform.rotation != previous.rotation
        || camera.2.translation.distance_squared(transform.translation) > 0.00001
        || rig.shown != rig.distance
        || (in_map && (scroll.delta != Vec2::ZERO || pinch_total != 0.));
    if moved {
        rig.active_until = time.elapsed_secs_f64() + 0.2;
    }
    camera.2.set_if_neq(transform);
    set_scale(&mut camera.3, rig.shown);
}

fn set_scale(projection: &mut Mut<Projection>, scale: f32) {
    if matches!(&**projection, Projection::Orthographic(p) if p.scale != scale)
        && let Projection::Orthographic(p) = &mut **projection
    {
        p.scale = scale;
    }
}

fn frame_cadence(paused: bool, menu: bool, unlimited: bool, moving: bool) -> u8 {
    if menu {
        1
    } else if unlimited {
        255
    } else if moving {
        60
    } else if paused {
        1
    } else {
        // A running world animates trains, cargo and water every frame. Ground
        // and World both hold about 16.7 ms frames on the reference Mac, so a
        // 30 Hz cap only halved smoothness; paused views and menus still sleep.
        60
    }
}

/// Runs even when camera input returns early for menus, search or focus loss.
/// Window events still wake paused views immediately; unrelated raw device
/// events no longer drive the renderer while the pointer is outside the game.
pub fn pace(
    time: Res<Time<Real>>,
    clock: Res<GameClock>,
    options: Res<crate::runtime::Options>,
    brand: Res<crate::branding::BrandState>,
    rig: Res<Rig>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut pacing: ResMut<WinitSettings>,
) {
    if options.still() {
        return;
    }
    let unlimited = rig.unlimited && window.focused && !brand.open;
    let present = if unlimited {
        bevy::window::PresentMode::AutoNoVsync
    } else {
        bevy::window::PresentMode::AutoVsync
    };
    if window.present_mode != present {
        window.present_mode = present;
    }
    let cadence = if options.measure && !clock.paused && !brand.open {
        std::env::var("STATECRAFT_MEASURE_CADENCE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(60)
    } else {
        frame_cadence(
            clock.paused,
            brand.open,
            unlimited,
            time.elapsed_secs_f64() < rig.active_until,
        )
    };
    let mode = if cadence == 255 {
        UpdateMode::Continuous
    } else {
        capped_mode(cadence)
    };
    if pacing.focused_mode != mode {
        pacing.focused_mode = mode;
    }
    let unfocused = UpdateMode::reactive_low_power(Duration::from_secs(1));
    if pacing.unfocused_mode != unfocused {
        pacing.unfocused_mode = unfocused;
    }
}

/// Coalesce input during animation into the next scheduled frame. Sleeping
/// paused views still wake on window input; active input waits at most one frame.
pub fn capped_mode(cadence: u8) -> UpdateMode {
    if cadence == 1 {
        return UpdateMode::reactive_low_power(Duration::from_secs(1));
    }
    UpdateMode::Reactive {
        wait: Duration::from_secs_f64(1.0 / f64::from(cadence)),
        react_to_device_events: false,
        react_to_user_events: false,
        react_to_window_events: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paused_scenes_and_menus_sleep_but_camera_motion_and_benchmarks_stay_responsive() {
        assert_eq!(frame_cadence(true, false, false, false), 1);
        assert_eq!(frame_cadence(true, false, false, true), 60);
        assert_eq!(frame_cadence(false, false, false, false), 60);
        assert_eq!(frame_cadence(false, true, true, true), 1);
        assert_eq!(frame_cadence(true, false, true, false), 255);
    }
    #[test]
    fn an_unchanged_view_does_not_invalidate_camera_extraction() {
        let mut world = bevy::prelude::World::new();
        let entity = world
            .spawn(Projection::Orthographic(OrthographicProjection {
                scale: 6.,
                ..OrthographicProjection::default_3d()
            }))
            .id();
        world.clear_trackers();
        let mut entity = world.entity_mut(entity);
        let mut projection = entity.get_mut::<Projection>().unwrap();
        set_scale(&mut projection, 6.);
        assert!(!projection.is_changed());
        set_scale(&mut projection, 3.);
        assert!(projection.is_changed());
    }
    #[test]
    fn longitude_wraps_without_a_jump_in_either_direction() {
        assert_eq!(wrap_x(0.), 0.);
        assert!((wrap_x(46.) - -44.).abs() < 1e-4);
        assert!((wrap_x(-46.) - 44.).abs() < 1e-4);
        assert!((wrap_x(45. + 90. * 3.) - -45.).abs() < 1e-3);
        assert!((nearest_copy(44., -44.) - -46.).abs() < 1e-4);
        assert!((nearest_copy(-44., 44.) - 46.).abs() < 1e-4);
    }
    #[test]
    fn zoom_out_fits_the_world_and_latitude_stays_bounded() {
        let mut rig = Rig {
            distance: 500.,
            target: Vec3::new(200., 0., 50.),
            ..default()
        };
        constrain_map(&mut rig, 1.5, None);
        assert_eq!(rig.distance, 35.5);
        assert!(rig.target.x.abs() <= 45.);
        // Fully zoomed out, the band is exactly the view: no room to pan north or south.
        assert!((rig.target.z - (BAND_NORTH + BAND_SOUTH) * 0.5).abs() < 1e-3);
        rig.distance = 10.;
        rig.target.z = 99.;
        constrain_map(&mut rig, 1.5, None);
        assert!(rig.target.z <= BAND_SOUTH - 5. + 1e-4);
    }
    #[test]
    fn scroll_zoom_is_dpi_independent_and_composes_across_event_batches() {
        let logical = scroll_zoom_factor(40., MouseScrollUnit::Pixel, 1.);
        let retina = scroll_zoom_factor(80., MouseScrollUnit::Pixel, 2.);
        assert!((logical - retina).abs() < 1e-6);
        let small = scroll_zoom_factor(4., MouseScrollUnit::Pixel, 1.).powi(10);
        assert!((logical - small).abs() < 1e-6);
        assert!(logical < 1.);
        assert!((logical * scroll_zoom_factor(-40., MouseScrollUnit::Pixel, 1.) - 1.).abs() < 1e-6);
    }
    #[test]
    fn cursor_anchored_zoom_keeps_the_point_under_the_cursor() {
        let mut rig = Rig {
            pitch: std::f32::consts::FRAC_PI_2 - 0.001,
            distance: 20.,
            shown: 20.,
            ..default()
        };
        let cursor = Vec2::new(0.6, -0.3);
        let aspect = 1.5;
        let point = |rig: &Rig| {
            let right = Vec3::new(rig.yaw.cos(), 0., -rig.yaw.sin());
            let forward = Vec3::new(rig.yaw.sin(), 0., rig.yaw.cos());
            rig.target
                + (right * (cursor.x * aspect * 0.5) - forward * (cursor.y * 0.5 / rig.pitch.sin()))
                    * rig.shown
        };
        let before = point(&rig);
        anchored_zoom(&mut rig, 0.5, Some(cursor), aspect, (1., 100.));
        for _ in 0..100 {
            rig.advance_zoom(1. / 60., aspect);
            assert!((point(&rig) - before).length() < 1e-3);
        }
        assert_eq!(rig.distance, 10.);
    }
}
