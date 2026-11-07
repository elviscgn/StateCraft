//! Freeform site layouts and route plans. Economic authority stays in statecraft_sim.
use crate::{
    camera,
    ground::Land,
    kenney::Models,
    navigation::Navigation,
    runtime::{Game, Options},
};
use bevy::{prelude::*, window::PrimaryWindow};
use serde::{Deserialize, Serialize};
use statecraft_sim::{Build, Command, CountryId, Industry, ProvinceId, World};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub z: i32,
}
impl Point {
    pub fn from_ground(w: &World, at: Vec2) -> Self {
        let p = ground_unproject(w, at);
        Self {
            x: (p.x * 1_000_000.).round() as i32,
            z: (p.y * 1_000_000.).round() as i32,
        }
    }
    pub fn ground(self, w: &World) -> Vec2 {
        let q = camera::ground_projection(w, Vec2::new(self.x as f32, self.z as f32) / 1_000_000.);
        Vec2::new(q.x, q.z)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RouteKind {
    Road,
    Rail,
    Power,
}
impl RouteKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Road => "Road",
            Self::Rail => "Freight railway",
            Self::Power => "Power line",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Facility(Build),
    Route(RouteKind),
}
impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Facility(b) => b.name(),
            Self::Route(k) => k.name(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facility {
    pub id: u64,
    pub province: ProvinceId,
    pub build: Build,
    pub point: Point,
    pub rotation: u8,
    pub ready_day: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutePlan {
    pub id: u64,
    pub actor: CountryId,
    pub kind: RouteKind,
    pub points: Vec<Point>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub next_id: u64,
    pub facilities: Vec<Facility>,
    pub routes: Vec<RoutePlan>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u8,
    world_checksum: u64,
    layout: Layout,
}
impl Layout {
    fn id(&mut self) -> u64 {
        self.next_id = self.next_id.max(1);
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    pub fn facility(&self, id: u64) -> Option<&Facility> {
        self.facilities.iter().find(|f| f.id == id)
    }
    pub fn save(&self, path: &Path, w: &World) -> Result<(), String> {
        let path = layout_path(path);
        let previous = path.with_extension("previous.json");
        let temp = path.with_extension("tmp");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec(&Envelope {
            version: 1,
            world_checksum: w.checksum(),
            layout: self.clone(),
        })
        .map_err(|e| e.to_string())?;
        fs::write(&temp, bytes).map_err(|e| e.to_string())?;
        if path.exists() {
            fs::copy(&path, previous).map_err(|e| e.to_string())?;
        }
        fs::rename(temp, path).map_err(|e| e.to_string())
    }
    pub fn load(path: &Path, w: &World) -> Self {
        let checkpoint_path = path;
        let path = layout_path(path);
        for file in [&path, &path.with_extension("previous.json")] {
            let Ok(meta) = fs::metadata(file) else {
                continue;
            };
            if meta.len() > 4 * 1024 * 1024 {
                continue;
            }
            let Ok(bytes) = fs::read(file) else {
                continue;
            };
            let Ok(envelope) = serde_json::from_slice::<Envelope>(&bytes) else {
                continue;
            };
            if envelope.version == 1
                && (envelope.world_checksum == w.checksum()
                    || statecraft_sim::persistence::compatible_layout_checksum(
                        checkpoint_path,
                        w,
                        envelope.world_checksum,
                    ))
                && envelope.layout.valid(w)
            {
                return envelope.layout;
            }
        }
        Self::default()
    }
    fn valid(&self, w: &World) -> bool {
        if self.facilities.len() > 4096 || self.routes.len() > 512 {
            return false;
        }
        let mut ids = BTreeSet::new();
        let point =
            |p: Point| p.x.unsigned_abs() <= 100_000_000 && p.z.unsigned_abs() <= 100_000_000;
        self.facilities.iter().all(|f| {
            f.id < self.next_id
                && ids.insert(f.id)
                && (f.province.0 as usize) < w.provinces.len()
                && f.rotation < 4
                && point(f.point)
                && f.ready_day <= 10_000_005
        }) && self.routes.iter().all(|r| {
            r.id < self.next_id
                && ids.insert(r.id)
                && (r.actor.0 as usize) < w.countries.len()
                && (2..=128).contains(&r.points.len())
                && r.points.iter().all(|p| point(*p))
        })
    }
}
fn layout_path(path: &Path) -> PathBuf {
    path.with_extension("layout.json")
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Facility(u64),
    Route(u64),
}
#[derive(Clone, Copy, Debug)]
pub struct Pending {
    pub point: Point,
    pub rotation: u8,
}
type ProvinceSignature = (statecraft_sim::PerGood<u16>, [u32; 10], Option<Build>, u8);

#[derive(Resource, Default)]
pub struct Construction {
    pub layout: Layout,
    pub tool: Option<Tool>,
    pub rotation: u8,
    pub pointer: Option<Vec2>,
    pub pending: Option<Pending>,
    pub route: Vec<Point>,
    pub selection: Option<Selection>,
    pub moving: Option<u64>,
    pub reason: String,
    pub revision: u64,
    signature: Vec<ProvinceSignature>,
    owner: Option<CountryId>,
    scene_revision: u64,
}
impl Construction {
    pub fn reset(&mut self, layout: Layout) {
        *self = Self {
            layout,
            ..default()
        };
    }
    pub fn pick(&mut self, tool: Tool) {
        self.tool = Some(tool);
        self.pending = None;
        self.route.clear();
        self.moving = None;
        self.reason.clear();
        self.selection = None;
        self.revision += 1;
    }
    pub fn cancel_step(&mut self) -> bool {
        if self.pending.take().is_some() {
            self.revision += 1;
            return true;
        }
        if !self.route.is_empty() {
            self.route.clear();
            self.revision += 1;
            return true;
        }
        if self.tool.take().is_some() {
            self.moving = None;
            self.revision += 1;
            return true;
        }
        if self.selection.take().is_some() {
            self.revision += 1;
            return true;
        }
        false
    }
    pub fn quote(
        &self,
        w: &World,
        land: &Land,
        build: Build,
        at: Vec2,
        rotation: u8,
    ) -> Result<(ProvinceId, i64), String> {
        let province = land.province(at).ok_or("Needs dry land")?;
        if land.wet(at) {
            return Err("Rivers need a bridge, not a building".into());
        }
        if w.provinces[province.0 as usize].owner != w.player() {
            return Err("Build inside your country's territory".into());
        }
        let extent = if rotation.is_multiple_of(2) {
            Vec2::new(0.22, 0.15)
        } else {
            Vec2::new(0.15, 0.22)
        };
        for offset in [
            Vec2::new(-extent.x, -extent.y),
            Vec2::new(extent.x, -extent.y),
            extent,
            Vec2::new(-extent.x, extent.y),
        ] {
            if land.province(at + offset) != Some(province) {
                return Err("Keep the whole footprint on dry land".into());
            }
        }
        // The footprint may not cover any town's blocks or streets.
        if [Vec2::ZERO, extent, -extent, extent.perp(), -extent.perp()]
            .into_iter()
            .any(|offset| {
                let p = at + offset;
                land.towns
                    .iter()
                    .any(|t| p.distance(t.centre) < t.reach() * 1.05)
            })
        {
            return Err("A town is here: build on open ground".into());
        }
        if self
            .layout
            .facilities
            .iter()
            .filter(|f| {
                Some(f.id) != self.moving && w.provinces[f.province.0 as usize].owner == w.player()
            })
            .any(|f| f.point.ground(w).distance(at) < 0.48)
        {
            return Err("Too close to another facility".into());
        }
        let cost = if self.moving.is_some() {
            0
        } else {
            w.build_quote(w.player(), province, build)?
        };
        Ok((province, cost))
    }
    pub fn confirm(&mut self, game: &mut Game, land: &Land) -> Result<(), String> {
        let pending = self.pending.ok_or("Click a valid position first")?;
        let Some(Tool::Facility(build)) = self.tool else {
            return Err("Choose a facility".into());
        };
        let at = pending.point.ground(&game.sim.world);
        let (province, _) = self.quote(&game.sim.world, land, build, at, pending.rotation)?;
        if let Some(id) = self.moving.take() {
            let f = self
                .layout
                .facilities
                .iter_mut()
                .find(|f| f.id == id)
                .ok_or("Facility is no longer available")?;
            f.point = pending.point;
            f.rotation = pending.rotation;
            self.selection = Some(Selection::Facility(id));
        } else {
            game.sim.command(Command::Build {
                actor: game.sim.world.player(),
                province,
                build,
            })?;
            let id = self.layout.id();
            self.layout.facilities.push(Facility {
                id,
                province,
                build,
                point: pending.point,
                rotation: pending.rotation,
                ready_day: game.sim.world.day + u64::from(statecraft_sim::BUILD_DAYS),
            });
            self.selection = Some(Selection::Facility(id));
        }
        self.pending = None;
        self.tool = None;
        self.reason.clear();
        self.revision += 1;
        Ok(())
    }
    pub fn finish_route(&mut self, w: &World, land: &Land) -> Result<(), String> {
        let Some(Tool::Route(kind)) = self.tool else {
            return Err("Choose a route tool".into());
        };
        if self.route.len() < 2 {
            return Err("Add at least two points".into());
        }
        for pair in self.route.windows(2) {
            self.valid_segment(w, land, pair[0], pair[1])?;
        }
        let id = self.layout.id();
        self.layout.routes.push(RoutePlan {
            id,
            actor: w.player(),
            kind,
            points: std::mem::take(&mut self.route),
        });
        self.selection = Some(Selection::Route(id));
        self.tool = None;
        self.reason.clear();
        self.revision += 1;
        Ok(())
    }
    pub fn valid_segment(&self, w: &World, land: &Land, a: Point, b: Point) -> Result<(), String> {
        let a = a.ground(w);
        let b = b.ground(w);
        let count = (a.distance(b) / 0.04).ceil().clamp(1., 1024.) as usize;
        for i in 0..=count {
            let p = a.lerp(b, i as f32 / count as f32);
            let Some(id) = land.province(p) else {
                return Err("Routes need a continuous path over dry land".into());
            };
            if w.provinces[id.0 as usize].owner != w.player() {
                return Err("Draw inside your country's territory".into());
            }
        }
        Ok(())
    }
    pub fn move_selected(&mut self, w: &World) -> Result<(), String> {
        let Some(Selection::Facility(id)) = self.selection else {
            return Err("Select a facility".into());
        };
        let f = self.layout.facility(id).ok_or("Facility is unavailable")?;
        if f.ready_day > w.day {
            return Err("Finish construction before moving this facility".into());
        }
        self.tool = Some(Tool::Facility(f.build));
        self.moving = Some(id);
        self.rotation = f.rotation;
        self.pending = None;
        self.selection = None;
        self.revision += 1;
        Ok(())
    }
}
pub fn setup(mut commands: Commands, game: Res<Game>, options: Res<Options>) {
    commands.insert_resource(Construction {
        layout: Layout::load(&options.save, &game.sim.world),
        ..default()
    });
}
#[allow(clippy::too_many_arguments)]
pub fn reconcile(game: Res<Game>, land: Res<Land>, mut state: ResMut<Construction>) {
    let w = &game.sim.world;
    // Layout reconciliation uses the player's national coordinate frame.
    // Inspecting a foreign country must never relocate the player's facilities.
    if game.ground_country != w.player() || land.viewed != Some(w.player()) {
        return;
    }
    let signature: Vec<_> = w
        .provinces
        .iter()
        .filter(|p| p.owner == w.player())
        .map(|p| {
            (
                p.industries,
                [
                    u32::from(p.grid_level),
                    u32::from(p.schools),
                    u32::from(p.universities),
                    u32::from(p.ports),
                    u32::from(p.industrial_parks),
                    u32::from(p.road_access),
                    p.generation[0],
                    p.generation[1],
                    p.generation[2],
                    p.generation[3],
                ],
                p.construction.as_ref().map(|c| c.build),
                p.construction.as_ref().map_or(0, |c| c.days_left),
            )
        })
        .collect();
    if state.signature == signature
        && state.owner == Some(w.player())
        && state.scene_revision == game.scene_revision
    {
        return;
    }
    // Reconcile legacy aggregate capacities without changing any simulated account or stock.
    let sites = crate::ground::facility_sites(w, &land);
    // Older layouts could put works on a town's blocks; move them to open ground.
    // Facility points are presentation layout only, so no simulated state changes.
    for f in state
        .layout
        .facilities
        .iter_mut()
        .filter(|f| w.provinces[f.province.0 as usize].owner == w.player())
    {
        let at = f.point.ground(w);
        if crate::towns::built(&land, at) {
            f.point = Point::from_ground(w, land.nearest_open(at, f.province, 0.21));
        }
    }
    for p in w.provinces.iter().filter(|p| p.owner == w.player()) {
        for build in Industry::ALL.into_iter().map(Build::Industry).chain([
            Build::Grid,
            Build::School,
            Build::University,
            Build::Port,
            Build::IndustrialPark,
            Build::RoadAccess,
            Build::PowerPlant(statecraft_sim::PowerKind::Coal),
            Build::PowerPlant(statecraft_sim::PowerKind::Gas),
            Build::PowerPlant(statecraft_sim::PowerKind::Solar),
            Build::PowerPlant(statecraft_sim::PowerKind::Wind),
        ]) {
            let target = match build {
                Build::Industry(i) => usize::from(p.industries[i.index()]),
                Build::Grid => usize::from(p.grid_level)
                    .saturating_sub((p.generation.iter().sum::<u32>() / 24) as usize),
                Build::PowerPlant(k) => (p.generation[k.index()] / 24) as usize,
                Build::School => usize::from(p.schools),
                Build::University => usize::from(p.universities),
                Build::Port => usize::from(p.ports),
                Build::IndustrialPark => usize::from(p.industrial_parks),
                Build::RoadAccess => usize::from(p.road_access),
            };
            let mut existing = state
                .layout
                .facilities
                .iter()
                .filter(|f| {
                    f.province == p.id
                        && f.build == build
                        && (f.ready_day <= w.day || p.construction.is_none())
                })
                .count();
            while existing < target {
                let candidate = sites
                    .iter()
                    .filter(|(province, b, _)| *province == p.id && *b == build)
                    .nth(existing)
                    .map(|s| s.2)
                    .unwrap_or_else(|| land.anchor(p.id));
                let id = state.layout.id();
                state.layout.facilities.push(Facility {
                    id,
                    province: p.id,
                    build,
                    point: Point::from_ground(w, candidate),
                    rotation: 0,
                    ready_day: w.day,
                });
                existing += 1;
            }
        }
        if let Some(project) = &p.construction
            && !state
                .layout
                .facilities
                .iter()
                .any(|f| f.province == p.id && f.ready_day > w.day)
        {
            let at = land.nearest_open(land.anchor(p.id) + Vec2::new(0.8, 1.8), p.id, 0.23);
            let id = state.layout.id();
            state.layout.facilities.push(Facility {
                id,
                province: p.id,
                build: project.build,
                point: Point::from_ground(w, at),
                rotation: 0,
                ready_day: w.day + u64::from(project.days_left),
            });
        }
    }
    state.signature = signature;
    state.owner = Some(w.player());
    state.scene_revision = game.scene_revision;
    state.revision += 1;
}
#[allow(clippy::too_many_arguments)]
pub fn pointer(
    pointer: Res<crate::input::MapPointer>,
    options: Res<Options>,
    game: Res<Game>,
    nav: Res<Navigation>,
    land: Res<Land>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<camera::WorldCamera>>,
    mut state: ResMut<Construction>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    if options.still() || !game.detail || game.ground_country != game.sim.world.player() {
        return;
    }
    let Some(screen) = window.cursor_position() else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    if nav.covers(screen, size) || crate::construction_ui::covers(&state, screen, size) {
        return;
    }
    let Ok(ray) = camera.0.viewport_to_world(camera.1, screen) else {
        return;
    };
    let Some(d) = ray.intersect_plane(Vec3::new(0., 0.18, 0.), InfinitePlane3d::new(Vec3::Y))
    else {
        return;
    };
    let mut at = ray.get_point(d);
    for _ in 0..4 {
        let h = land.height(Vec2::new(at.x, at.z));
        if let Some(d) = ray.intersect_plane(Vec3::new(0., h, 0.), InfinitePlane3d::new(Vec3::Y)) {
            at = ray.get_point(d);
        }
    }
    let at = (Vec2::new(at.x, at.z) / 0.06).round() * 0.06;
    if state.pending.is_none() {
        state.pointer = Some(at);
    }
    if pointer.click.is_none() {
        return;
    }
    if let Some(tool) = state.tool {
        match tool {
            Tool::Facility(build) => {
                if state.pending.is_some() {
                    return;
                }
                match state.quote(&game.sim.world, &land, build, at, state.rotation) {
                    Ok(_) => {
                        state.pending = Some(Pending {
                            point: Point::from_ground(&game.sim.world, at),
                            rotation: state.rotation,
                        });
                        state.reason.clear();
                    }
                    Err(reason) => state.reason = reason,
                }
            }
            Tool::Route(_) => {
                if pointer.double && state.route.len() >= 2 {
                    if let Err(error) = state.finish_route(&game.sim.world, &land) {
                        state.reason = error;
                    }
                } else if state.route.len() >= 128 {
                    state.reason = "A route can contain at most 128 points".into();
                } else if let Some(province) = land.province(at) {
                    if game.sim.world.provinces[province.0 as usize].owner
                        == game.sim.world.player()
                    {
                        let point = Point::from_ground(&game.sim.world, at);
                        let result = state.route.last().map_or(Ok(()), |last| {
                            state.valid_segment(&game.sim.world, &land, *last, point)
                        });
                        match result {
                            Ok(()) => {
                                if state.route.last() != Some(&point) {
                                    state.route.push(point);
                                }
                                state.reason.clear();
                            }
                            Err(e) => state.reason = e,
                        }
                    }
                } else {
                    state.reason = "Needs dry land".into();
                }
            }
        }
    } else {
        let w = &game.sim.world;
        let facility = state
            .layout
            .facilities
            .iter()
            .filter(|f| w.provinces[f.province.0 as usize].owner == w.player())
            .filter_map(|f| {
                let d = f.point.ground(w).distance(at);
                (d < 0.4).then_some((d, f.id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        state.selection = facility.map(|(_, id)| Selection::Facility(id));
        if state.selection.is_none() {
            for r in state.layout.routes.iter().filter(|r| r.actor == w.player()) {
                if r.points
                    .windows(2)
                    .any(|p| segment_distance(at, p[0].ground(w), p[1].ground(w)) < 0.12)
                {
                    state.selection = Some(Selection::Route(r.id));
                    break;
                }
            }
        }
    }
    state.revision += 1;
    redraw.write(bevy::window::RequestRedraw);
}
fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared().max(0.000001)).clamp(0., 1.);
    p.distance(a.lerp(b, t))
}
pub fn length(w: &World, points: &[Point]) -> String {
    let map_units: f64 = points
        .windows(2)
        .map(|p| {
            let latitude = (p[0].z as f64 + p[1].z as f64) * -2. / 1_000_000.;
            let dx = (p[1].x - p[0].x) as f64 / 1_000_000. * latitude.to_radians().cos();
            let dz = (p[1].z - p[0].z) as f64 / 1_000_000.;
            dx.hypot(dz)
        })
        .sum();
    if crate::earth::enabled(w) {
        format!("{:.1} km", map_units * 4. * 111.32)
    } else {
        format!("{map_units:.1} map units")
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Visual {
    Sites,
    Ghost,
    Draft,
}
#[derive(Resource)]
pub(crate) struct Geometry {
    cube: Handle<Mesh>,
    solid: Handle<StandardMaterial>,
    line: Handle<StandardMaterial>,
    good: Handle<StandardMaterial>,
    bad: Handle<StandardMaterial>,
    scaffold: Handle<StandardMaterial>,
    fender: Handle<StandardMaterial>,
    crane: Handle<StandardMaterial>,
}
#[derive(Default)]
pub(crate) struct VisualCache {
    layout: Option<Layout>,
    owner: Option<CountryId>,
    day: u64,
    selection: Option<Selection>,
    ghost: Option<(Tool, Vec2, u8, bool)>,
    draft: Vec<Point>,
    draft_kind: Option<Tool>,
    tip: Option<Vec2>,
}
pub fn setup_visuals(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Geometry {
        cube: meshes.add(Cuboid::default()),
        solid: materials.add(StandardMaterial {
            unlit: true,
            ..default()
        }),
        line: materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        }),
        good: materials.add(StandardMaterial {
            base_color: Color::srgba(0.28, 0.73, 0.51, 0.38),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        }),
        bad: materials.add(StandardMaterial {
            base_color: Color::srgba(0.85, 0.30, 0.22, 0.4),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        }),
        scaffold: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(221, 166, 63),
            unlit: true,
            ..default()
        }),
        fender: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(72, 74, 78),
            perceptual_roughness: 0.9,
            ..default()
        }),
        crane: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(214, 98, 44),
            perceptual_roughness: 0.7,
            ..default()
        }),
    });
}
fn bar(parent: &mut ChildSpawnerCommands, geo: &Geometry, a: Vec3, b: Vec3, width: f32) {
    let d = b - a;
    parent.spawn((
        Mesh3d(geo.cube.clone()),
        MeshMaterial3d(geo.scaffold.clone()),
        Transform::from_translation((a + b) * 0.5)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize_or_zero()))
            .with_scale(Vec3::new(width, d.length(), width)),
    ));
}
fn scaffold(parent: &mut ChildSpawnerCommands, geo: &Geometry, at: Vec2, y: f32) {
    let corners = [
        Vec2::new(-0.22, -0.15),
        Vec2::new(0.22, -0.15),
        Vec2::new(0.22, 0.15),
        Vec2::new(-0.22, 0.15),
    ];
    for i in 0..4 {
        let a = at + corners[i];
        let b = at + corners[(i + 1) % 4];
        bar(
            parent,
            geo,
            Vec3::new(a.x, y + 0.01, a.y),
            Vec3::new(a.x, y + 0.40, a.y),
            0.012,
        );
        bar(
            parent,
            geo,
            Vec3::new(a.x, y + 0.40, a.y),
            Vec3::new(b.x, y + 0.40, b.y),
            0.012,
        );
    }
}
fn ring(batch: &mut crate::ground::Batch, land: &Land, at: Vec2, radius: f32, color: Color) {
    for i in 0..48 {
        let a = i as f32 * std::f32::consts::TAU / 48.;
        let b = (i + 1) as f32 * std::f32::consts::TAU / 48.;
        batch.line_on(
            land,
            at + Vec2::new(a.cos(), a.sin()) * radius,
            at + Vec2::new(b.cos(), b.sin()) * radius,
            0.018,
            0.017,
            color,
        );
    }
}
fn route_mesh(
    batch: &mut crate::ground::Batch,
    land: &Land,
    kind: RouteKind,
    points: &[Vec2],
    selected: bool,
) {
    let sun = Color::srgb_u8(221, 166, 63);
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let direction = (b - a).normalize_or_zero();
        let side = Vec2::new(-direction.y, direction.x);
        match kind {
            RouteKind::Road => {
                batch.line_on(
                    land,
                    a,
                    b,
                    if selected { 0.13 } else { 0.11 },
                    0.192,
                    if selected {
                        sun
                    } else {
                        Color::srgb_u8(56, 55, 47)
                    },
                );
                batch.line_on(land, a, b, 0.065, 0.015, Color::srgb_u8(165, 151, 113));
                let n = (a.distance(b) / 0.12).ceil().max(1.) as usize;
                for i in 0..n {
                    if i.is_multiple_of(2) {
                        let t = i as f32 / n as f32;
                        let u = ((i + 1) as f32 / n as f32).min(1.);
                        batch.line_on(land, a.lerp(b, t), a.lerp(b, u), 0.009, 0.018, sun);
                    }
                }
            }
            RouteKind::Rail => {
                batch.line_on(
                    land,
                    a,
                    b,
                    0.10,
                    0.012,
                    if selected {
                        sun
                    } else {
                        Color::srgb_u8(54, 54, 47)
                    },
                );
                let n = (a.distance(b) / 0.08).ceil().max(1.) as usize;
                for i in 0..=n {
                    let p = a.lerp(b, i as f32 / n as f32);
                    batch.line_on(
                        land,
                        p - side * 0.045,
                        p + side * 0.045,
                        0.014,
                        0.015,
                        Color::srgb_u8(153, 143, 114),
                    );
                }
                for sign in [-1., 1.] {
                    batch.line_on(
                        land,
                        a + side * 0.027 * sign,
                        b + side * 0.027 * sign,
                        0.01,
                        0.018,
                        Color::srgb_u8(192, 193, 170),
                    );
                }
            }
            RouteKind::Power => batch.line_on(
                land,
                a,
                b,
                0.015,
                0.12,
                if selected {
                    sun
                } else {
                    Color::srgb_u8(187, 157, 91)
                },
            ),
        }
    }
}
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn visuals(
    mut commands: Commands,
    game: Res<Game>,
    state: Res<Construction>,
    land: Res<Land>,
    models: Res<Models>,
    kit: Option<Res<crate::kit::Kit>>,
    geo: Res<Geometry>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut roots: Query<(Entity, &Visual, &mut Visibility)>,
    mut cache: Local<VisualCache>,
) {
    let w = &game.sim.world;
    if cache.layout.as_ref() != Some(&state.layout)
        || cache.owner != Some(w.player())
        || cache.day != w.day
        || cache.selection != state.selection
    {
        for (entity, kind, _) in &mut roots {
            if *kind == Visual::Sites {
                commands.entity(entity).despawn();
            }
        }
        commands
            .spawn((Transform::default(), Visibility::default(), Visual::Sites))
            .with_children(|root| {
                let mut lines = crate::ground::Batch::default();
                for f in state
                    .layout
                    .facilities
                    .iter()
                    .filter(|f| w.provinces[f.province.0 as usize].owner == w.player())
                {
                    let at = f.point.ground(w);
                    if f.ready_day > w.day {
                        scaffold(root, &geo, at, land.height(at));
                    } else if f.build == Build::Industry(Industry::Farm) {
                        for y in 0..4 {
                            for x in 0..4 {
                                let p = at + Vec2::new(x as f32 - 1.5, y as f32 - 1.5) * 0.09;
                                // Crops stay out of streets and blocks, at crop height.
                                if !land.belongs(p, w.player())
                                    || land.wet(p)
                                    || crate::towns::built(&land, p)
                                {
                                    continue;
                                }
                                models.get("wheat").spawn(
                                    root,
                                    Transform::from_xyz(p.x, land.height(p) + 0.01, p.y)
                                        .with_scale(Vec3::splat(0.05)),
                                );
                            }
                        }
                    } else if let (Some(kit), Build::Industry(industry)) = (kit.as_deref(), f.build)
                    {
                        let yaw = f32::from(f.rotation) * std::f32::consts::FRAC_PI_2;
                        plant(root, kit, &models, &land, at, yaw, industry);
                    } else if let Some(kit) = kit
                        .as_deref()
                        .filter(|_| matches!(f.build, Build::School | Build::Port))
                    {
                        let yaw = f32::from(f.rotation) * std::f32::consts::FRAC_PI_2;
                        compound(root, kit, &geo, &land, at, yaw, f.build);
                    } else {
                        models.get(crate::ground::model_key(f.build)).spawn(
                            root,
                            Transform::from_xyz(at.x, land.height(at) + 0.01, at.y)
                                .with_rotation(Quat::from_rotation_y(
                                    f32::from(f.rotation) * std::f32::consts::FRAC_PI_2,
                                ))
                                .with_scale(Vec3::splat(0.075)),
                        );
                    }
                    if state.selection == Some(Selection::Facility(f.id)) {
                        ring(&mut lines, &land, at, 0.34, Color::srgb_u8(221, 166, 63));
                    }
                }
                for route in state.layout.routes.iter().filter(|r| r.actor == w.player()) {
                    let points: Vec<_> = route.points.iter().map(|p| p.ground(w)).collect();
                    route_mesh(
                        &mut lines,
                        &land,
                        route.kind,
                        &points,
                        state.selection == Some(Selection::Route(route.id)),
                    );
                    if route.kind == RouteKind::Power {
                        for pair in points.windows(2) {
                            let count = (pair[0].distance(pair[1]) / 0.55).ceil().max(1.) as usize;
                            for i in 0..=count {
                                let p = pair[0].lerp(pair[1], i as f32 / count as f32);
                                let h = land.height(p);
                                bar(
                                    root,
                                    &geo,
                                    Vec3::new(p.x - 0.035, h + 0.01, p.y),
                                    Vec3::new(p.x, h + 0.29, p.y),
                                    0.012,
                                );
                                bar(
                                    root,
                                    &geo,
                                    Vec3::new(p.x + 0.035, h + 0.01, p.y),
                                    Vec3::new(p.x, h + 0.29, p.y),
                                    0.012,
                                );
                                bar(
                                    root,
                                    &geo,
                                    Vec3::new(p.x - 0.08, h + 0.25, p.y),
                                    Vec3::new(p.x + 0.08, h + 0.25, p.y),
                                    0.012,
                                );
                            }
                        }
                    }
                }
                root.spawn((
                    Mesh3d(meshes.add(lines.mesh())),
                    MeshMaterial3d(geo.solid.clone()),
                ));
            });
        cache.layout = Some(state.layout.clone());
        cache.owner = Some(w.player());
        cache.day = w.day;
        cache.selection = state.selection;
    }
    // Selection rings can change without any economic or layout mutation.
    let position = state.pending.map(|p| p.point.ground(w)).or(state.pointer);
    let rotation = state.pending.map_or(state.rotation, |p| p.rotation);
    let ghost = match (state.tool, position) {
        (Some(tool @ Tool::Facility(build)), Some(at)) => Some((
            tool,
            at,
            rotation,
            state.quote(w, &land, build, at, rotation).is_ok(),
        )),
        _ => None,
    };
    if cache.ghost != ghost {
        for (entity, kind, _) in &mut roots {
            if *kind == Visual::Ghost {
                commands.entity(entity).despawn();
            }
        }
        if let Some((Tool::Facility(build), at, rotation, valid)) = ghost {
            let handle = if valid {
                geo.good.clone()
            } else {
                geo.bad.clone()
            };
            commands
                .spawn((Transform::default(), Visibility::default(), Visual::Ghost))
                .with_children(|root| {
                    let hy = land.height(at) + 0.02;
                    let extent = if rotation.is_multiple_of(2) {
                        Vec2::new(0.22, 0.15)
                    } else {
                        Vec2::new(0.15, 0.22)
                    };
                    let corners = [
                        at - extent,
                        at + Vec2::new(extent.x, -extent.y),
                        at + extent,
                        at + Vec2::new(-extent.x, extent.y),
                    ];
                    let mut batch = crate::ground::Batch::default();
                    batch.polygon(
                        &corners,
                        hy,
                        Color::srgba(
                            if valid { 0.24 } else { 0.85 },
                            if valid { 0.68 } else { 0.24 },
                            0.37,
                            0.18,
                        ),
                    );
                    for i in 0..4 {
                        batch.line(
                            corners[i],
                            corners[(i + 1) % 4],
                            0.022,
                            hy + 0.005,
                            if valid {
                                Color::srgb_u8(79, 181, 143)
                            } else {
                                Color::srgb_u8(211, 84, 61)
                            },
                        );
                    }
                    root.spawn((
                        Mesh3d(meshes.add(batch.mesh())),
                        MeshMaterial3d(geo.line.clone()),
                    ));
                    for (mesh, _) in &models.get(crate::ground::model_key(build)).parts {
                        root.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(handle.clone()),
                            Transform::from_xyz(at.x, hy + 0.01, at.y)
                                .with_rotation(Quat::from_rotation_y(
                                    f32::from(rotation) * std::f32::consts::FRAC_PI_2,
                                ))
                                .with_scale(Vec3::splat(
                                    if build == Build::Industry(Industry::Farm) {
                                        0.6
                                    } else {
                                        0.075
                                    },
                                )),
                        ));
                    }
                });
        }
        cache.ghost = ghost;
    }
    if cache.draft != state.route || cache.tip != state.pointer || cache.draft_kind != state.tool {
        for (entity, kind, _) in &mut roots {
            if *kind == Visual::Draft {
                commands.entity(entity).despawn();
            }
        }
        if let Some(Tool::Route(kind)) = state.tool {
            let mut points: Vec<_> = state.route.iter().map(|p| p.ground(w)).collect();
            if let Some(at) = state.pointer {
                points.push(at);
            }
            commands
                .spawn((Transform::default(), Visibility::default(), Visual::Draft))
                .with_children(|root| {
                    let mut batch = crate::ground::Batch::default();
                    route_mesh(&mut batch, &land, kind, &points, true);
                    for p in &points {
                        ring(&mut batch, &land, *p, 0.045, Color::srgb_u8(221, 166, 63));
                    }
                    root.spawn((
                        Mesh3d(meshes.add(batch.mesh())),
                        MeshMaterial3d(geo.solid.clone()),
                    ));
                });
        }
        cache.draft = state.route.clone();
        cache.tip = state.pointer;
        cache.draft_kind = state.tool;
    }
    for (_, _, mut visible) in &mut roots {
        // Private construction layouts are defined in the led nation's frame.
        // Never display them over a foreign country being inspected.
        visible.set_if_neq(if game.detail && game.ground_country == w.player() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn ground_unproject(w: &statecraft_sim::World, at: Vec2) -> Vec2 {
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    for p in w.provinces.iter().filter(|p| p.owner == w.player()) {
        for ring in camera::ground_rings(p) {
            for v in ring {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
    }
    (at - Vec2::splat(100.)) / 18. * (hi - lo).max_element().max(0.001) + (lo + hi) * 0.5
}
/// A player plant as its industry's site (`plants`), turned to the facility.
fn plant(
    root: &mut ChildSpawnerCommands,
    kit: &crate::kit::Kit,
    models: &Models,
    land: &Land,
    at: Vec2,
    yaw: f32,
    industry: Industry,
) {
    let site = crate::plants::site(industry);
    let turn = Vec2::from_angle(-yaw);
    for (key, x, z, spin, scale, lift) in crate::plants::pieces(site, industry.output()) {
        let p = at + turn.rotate(Vec2::new(x, z));
        let boat = key.starts_with("watercraft/")
            && key != "watercraft/cargo-pile-a"
            && key != "watercraft/cargo-pile-b";
        if boat {
            if !land.open_sea(p) {
                continue;
            }
        } else if land.wet(p) {
            continue;
        }
        let y = if boat {
            land.height(p) - 0.003
        } else {
            land.height(p) + 0.002 + lift
        };
        let transform = Transform::from_xyz(p.x, y, p.y)
            .with_rotation(Quat::from_rotation_y(yaw + spin))
            .with_scale(Vec3::splat(scale));
        match key.strip_prefix("k:") {
            Some(model) => models.get(model).spawn(root, transform),
            None => kit.get(key).spawn(root, transform),
        }
    }
}

/// A flat-topped box from `a` to `b` on the ground, `width` across, between heights
/// `low` and `high` above the higher end's terrain.
#[allow(clippy::too_many_arguments)]
fn block(
    parent: &mut ChildSpawnerCommands,
    geo: &Geometry,
    land: &Land,
    material: &Handle<StandardMaterial>,
    a: Vec2,
    b: Vec2,
    width: f32,
    low: f32,
    high: f32,
) {
    let base = land.height(a).max(land.height(b));
    let d = b - a;
    let mid = (a + b) * 0.5;
    parent.spawn((
        Mesh3d(geo.cube.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(mid.x, base + (low + high) * 0.5, mid.y)
            .with_rotation(Quat::from_rotation_y(-d.y.atan2(d.x)))
            .with_scale(Vec3::new(d.length().max(0.001), high - low, width)),
    ));
}

/// Schools and ports drawn as places, using the same CC0 Kenney pieces and scales
/// as town lots and the decorative harbours (`props`). Purely visual.
fn compound(
    root: &mut ChildSpawnerCommands,
    kit: &crate::kit::Kit,
    geo: &Geometry,
    land: &Land,
    at: Vec2,
    yaw: f32,
    build: Build,
) {
    let put =
        |root: &mut ChildSpawnerCommands, key: &str, p: Vec2, yaw: f32, scale: f32, lift: f32| {
            kit.get(key).spawn(
                root,
                Transform::from_xyz(p.x, land.height(p) + 0.002 + lift, p.y)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::splat(scale)),
            );
        };
    if build == Build::School {
        // Compact campus at town-lot scale: a classroom block, a low hall wing,
        // and a fenced yard with trees in front.
        let turn = |v: Vec2| Vec2::from_angle(-yaw).rotate(v);
        let dry = |p: Vec2| !land.wet(p);
        let main = at + turn(Vec2::new(0., -0.03));
        if dry(main) {
            put(root, "commercial/building-g", main, yaw, 0.058, 0.);
        }
        let wing = at + turn(Vec2::new(0.065, -0.025));
        if dry(wing) {
            put(
                root,
                "commercial/low-detail-building-wide-a",
                wing,
                yaw + std::f32::consts::FRAC_PI_2,
                0.05,
                0.,
            );
        }
        let yard = at + turn(Vec2::new(0.0, 0.05));
        for k in 0..4 {
            let edge = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_2 - yaw);
            let p = yard + edge * 0.03;
            if dry(p) {
                put(
                    root,
                    "suburban/fence-low",
                    p,
                    edge.x.atan2(edge.y) + std::f32::consts::FRAC_PI_2,
                    0.045,
                    0.,
                );
            }
        }
        for (k, key) in ["suburban/tree-large", "suburban/tree-small"]
            .into_iter()
            .enumerate()
        {
            let p = yard + turn(Vec2::new(if k == 0 { -0.015 } else { 0.016 }, 0.008));
            if dry(p) {
                put(root, key, p, 0., 0.05, 0.);
            }
        }
        let bus = at + turn(Vec2::new(0.07, 0.04));
        if dry(bus) {
            put(root, "car/van", bus, yaw, 0.011, 0.);
        }
        return;
    }
    // Port: a quay on the nearest real sea coast, like the decorative harbours.
    let quayside = land
        .shores_near(at, 0.9)
        .into_iter()
        .filter_map(|(shore, along)| {
            let n = along.perp();
            let inland = if land.land_at(shore + n * 0.06).is_some() {
                n
            } else {
                -n
            };
            [0.08, 0.2, 0.35]
                .into_iter()
                .all(|d| land.open_sea(shore - inland * d))
                .then_some((shore, along, inland))
        })
        .next();
    let Some((shore, along, inland)) = quayside else {
        // No open sea in reach: a small cargo depot only.
        for (k, key) in [
            "industrial/shipping-container-a",
            "industrial/shipping-container-b",
        ]
        .into_iter()
        .enumerate()
        {
            put(
                root,
                key,
                at + Vec2::X * (k as f32 * 0.07 - 0.035),
                yaw,
                0.074,
                0.,
            );
        }
        return;
    };
    let face = along.x.atan2(along.y);
    let sea = -inland;
    let half = 0.21;
    let quay = shore + inland * 0.05;
    // One berth: a cargo ship alongside and two gantry cranes over it.
    // Moor alongside, or a little further out where the shallows run wide.
    if let Some(berth) = [0.055, 0.08, 0.11, 0.14, 0.17]
        .into_iter()
        .map(|d| shore + sea * d)
        .find(|p| land.open_sea(*p))
    {
        put(
            root,
            ["watercraft/ship-cargo-a", "watercraft/ship-cargo-b"][usize::from(at.x > 0.)],
            berth,
            face,
            0.024,
            -0.004,
        );
    }
    for c in [-0.06, 0.06] {
        let foot = quay + along * c;
        let back = foot + inland * 0.025;
        let front = foot + sea * 0.025;
        for leg in [back, front] {
            block(
                root,
                geo,
                land,
                &geo.crane,
                leg,
                leg + along * 0.006,
                0.006,
                0.,
                0.07,
            );
        }
        block(
            root,
            geo,
            land,
            &geo.crane,
            back + inland * 0.02,
            front + sea * 0.075,
            0.008,
            0.066,
            0.075,
        );
        block(
            root,
            geo,
            land,
            &geo.fender,
            foot,
            foot + along * 0.014,
            0.016,
            0.075,
            0.083,
        );
    }
    for (k, x) in [-0.16_f32, 0.16].into_iter().enumerate() {
        let q = quay + along * x + inland * 0.015;
        if !land.wet(q) {
            put(
                root,
                ["watercraft/cargo-pile-a", "watercraft/cargo-pile-b"][k],
                q,
                face,
                0.022,
                0.004,
            );
        }
    }
    // Container yard behind the apron.
    let cont = [
        "industrial/shipping-container-a",
        "industrial/shipping-container-b",
        "industrial/shipping-container-c",
    ];
    let yard = shore + inland * 0.13;
    for r in 0..2 {
        for c in 0..5 {
            let q = yard + inland * (r as f32 * 0.034) + along * ((c as f32 - 2.) * 0.066);
            if land.wet(q) {
                continue;
            }
            let tall = 1 + (r + c) % 3;
            for k in 0..tall {
                put(
                    root,
                    cont[(r * 3 + c + k) % 3],
                    q,
                    face,
                    0.074,
                    k as f32 * 0.0258,
                );
            }
        }
    }
    let shed = yard + inland * 0.11;
    if !land.wet(shed) {
        put(root, "industrial/building-o", shed, face, 0.06, 0.);
    }
    let truck = yard + inland * 0.017 + along * 0.17;
    if !land.wet(truck) {
        put(root, "car/truck", truck, face, 0.011, 0.);
    }
    let tug = shore + sea * 0.16 + along * (half * 0.6);
    if land.open_sea(tug) {
        put(
            root,
            "watercraft/boat-tug-a",
            tug,
            face + 0.6,
            0.012,
            -0.003,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_sidecar_round_trips_and_is_bound_to_the_world() {
        let w = statecraft_sim::earth_world();
        let dir = std::env::temp_dir().join(format!("statecraft-layout-{}", std::process::id()));
        let path = dir.join("save.bin");
        let mut layout = Layout::default();
        let id = layout.id();
        layout.facilities.push(Facility {
            id,
            province: ProvinceId(0),
            build: Build::Grid,
            point: Point { x: 10, z: -20 },
            rotation: 1,
            ready_day: 0,
        });
        layout.save(&path, &w).unwrap();
        assert_eq!(Layout::load(&path, &w), layout);
        let mut other = w.clone();
        other.day += 1;
        assert_eq!(Layout::load(&path, &other), Layout::default());
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn route_tools_cancel_in_order_without_touching_the_world() {
        let mut state = Construction::default();
        state.pick(Tool::Route(RouteKind::Road));
        state.route.push(Point { x: 0, z: 0 });
        assert!(state.cancel_step());
        assert!(state.route.is_empty() && state.tool.is_some());
        assert!(state.cancel_step());
        assert!(state.tool.is_none());
        assert!(!state.cancel_step());
    }
}
