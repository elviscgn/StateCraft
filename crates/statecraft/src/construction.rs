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
    pub fn closed(&self, w: &World, f: &Facility) -> bool {
        f.ready_day <= w.day
            && f.build.industry().is_some()
            && !statecraft_sim::plant_freight::PlantFreight::active(w, self.terminal(f))
    }
    /// Stable per-kind ordinal: visual IDs never own inventory; the simulation terminal does.
    pub fn terminal(&self, f: &Facility) -> statecraft_sim::plant_freight::Terminal {
        let industry = f.build.industry();
        let unit = if industry.is_some() || f.build == Build::Port {
            self.facilities
                .iter()
                .filter(|other| {
                    other.province == f.province && other.build == f.build && other.id < f.id
                })
                .count() as u16
        } else {
            0
        };
        statecraft_sim::plant_freight::Terminal {
            workshop: f.build == Build::MachineToolWorkshop,
            province: f.province,
            industry,
            unit,
        }
    }
    /// Whether this record is a production line inside an earlier building: it
    /// stands on the same spot, and is neither drawn nor selected on its own.
    pub fn is_annex(&self, f: &Facility) -> bool {
        (f.build.industry().is_some() || matches!(f.build, Build::PowerPlant(_)))
            && self.facilities.iter().any(|o| {
                o.id < f.id
                    && o.province == f.province
                    && o.build == f.build
                    && o.point == f.point
                    && o.rotation == f.rotation
            })
    }
    /// The production lines added inside this building.
    pub fn annexes<'a>(&'a self, f: &'a Facility) -> impl Iterator<Item = &'a Facility> {
        self.facilities.iter().filter(move |o| {
            o.id > f.id
                && o.province == f.province
                && o.build == f.build
                && o.point == f.point
                && o.rotation == f.rotation
        })
    }
    pub fn facility(&self, id: u64) -> Option<&Facility> {
        self.facilities.iter().find(|f| f.id == id)
    }
    /// Writes the sidecar for `w`. Save it **before** the world it describes:
    /// if the world write then fails or the app stops, the `previous.json`
    /// sidecar still pairs with the world file left on disk. Both files go
    /// through uniquely named temporaries, so two writers cannot interleave.
    pub fn save(&self, path: &Path, w: &World) -> Result<(), String> {
        let path = layout_path(path);
        let previous = path.with_extension("previous.json");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec(&Envelope {
            version: 1,
            world_checksum: w.checksum(),
            layout: self.clone(),
        })
        .map_err(|e| e.to_string())?;
        if let Ok(old) = fs::read(&path) {
            statecraft_sim::persistence::write_atomic(&previous, &old)?;
        }
        statecraft_sim::persistence::write_atomic(&path, &bytes)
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
type ProvinceSignature = (statecraft_sim::PerGood<u16>, [u32; 11], Option<Build>);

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
        let province = self.site_province(w, land, at, rotation, self.moving)?;
        if build == Build::Port && port_quay(land, at).is_none() {
            return Err("Place the port beside an open sea coast".into());
        }
        let cost = if self.moving.is_some() {
            0
        } else {
            w.build_quote(w.player(), province, build)?
        };
        Ok((province, cost))
    }
    fn site_province(
        &self,
        w: &World,
        land: &Land,
        at: Vec2,
        rotation: u8,
        ignore: Option<u64>,
    ) -> Result<ProvinceId, String> {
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
                    .any(|t| p.distance(t.centre) < t.reach() * 0.85)
            })
        {
            return Err("A town is here: build on open ground".into());
        }
        if self
            .layout
            .facilities
            .iter()
            .filter(|f| {
                Some(f.id) != ignore && w.provinces[f.province.0 as usize].owner == w.player()
            })
            .any(|f| f.point.ground(w).distance(at) < 0.45)
        {
            return Err("Too close to another facility".into());
        }
        if self
            .layout
            .routes
            .iter()
            .filter(|r| r.actor == w.player() && r.kind != RouteKind::Power)
            .any(|r| {
                r.points
                    .windows(2)
                    .any(|pair| segment_distance(at, pair[0].ground(w), pair[1].ground(w)) < 0.22)
            })
        {
            return Err("Keep the building clear of the road or railway".into());
        }
        Ok(province)
    }
    fn free_site(
        &self,
        w: &World,
        land: &Land,
        desired: Vec2,
        province: ProvinceId,
        build: Build,
    ) -> Option<Vec2> {
        let valid = |at| {
            self.site_province(w, land, at, 0, None)
                .is_ok_and(|id| id == province)
                && (build != Build::Port || port_quay(land, at).is_some())
        };
        // Initial Zanzibar facilities belong to the capital island; the other
        // island is available for the player's own expansion and routes.
        if w.day == 0 && w.countries[w.player().0 as usize].name == "Zanzibar" {
            let town = land
                .towns
                .iter()
                .filter(|t| t.province == province && !t.village)
                .max_by_key(|t| t.people)?;
            let island = land
                .islands
                .iter()
                .find(|i| i.province == province && crate::ground::inside(town.centre, &i.ring))?;
            let (lo, hi) = island.bounds();
            let mut best: Option<(f32, Vec2)> = None;
            let nx = ((hi.x - lo.x) / 0.12).ceil() as usize;
            let nz = ((hi.y - lo.y) / 0.12).ceil() as usize;
            for z in 0..=nz {
                for x in 0..=nx {
                    let at = lo + Vec2::new(x as f32, z as f32) * 0.12;
                    let distance = at.distance_squared(desired);
                    if best.is_none_or(|(d, _)| distance < d)
                        && crate::ground::inside(at, &island.ring)
                        && valid(at)
                    {
                        best = Some((distance, at));
                    }
                }
            }
            return best.map(|(_, at)| at);
        }
        if valid(desired) {
            return Some(desired);
        }
        for ring in 1..=8 {
            for step in 0..24 {
                let at = desired
                    + Vec2::from_angle(step as f32 * std::f32::consts::TAU / 24.)
                        * (ring as f32 * 0.25);
                if valid(at) {
                    return Some(at);
                }
            }
        }
        None
    }
    pub fn confirm(&mut self, game: &mut Game, land: &Land) -> Result<(), String> {
        let pending = self.pending.ok_or("Click a valid position first")?;
        let Some(Tool::Facility(build)) = self.tool else {
            return Err("Choose a facility".into());
        };
        let at = pending.point.ground(&game.sim.world);
        let (province, _) = self.quote(&game.sim.world, land, build, at, pending.rotation)?;
        if let Some(id) = self.moving.take() {
            let old = self
                .layout
                .facility(id)
                .ok_or("Facility is no longer available")?
                .clone();
            // Lines added inside the building move with it.
            for f in self.layout.facilities.iter_mut().filter(|f| {
                f.province == old.province
                    && f.build == old.build
                    && f.point == old.point
                    && f.rotation == old.rotation
            }) {
                f.point = pending.point;
                f.rotation = pending.rotation;
            }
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
                ready_day: game.sim.world.day + u64::from(build.days_on(game.sim.world.map)),
            });
            self.selection = Some(Selection::Facility(id));
        }
        self.pending = None;
        self.tool = None;
        self.reason.clear();
        self.revision += 1;
        Ok(())
    }
    /// Adds a production line inside a factory, paid in steel like any level.
    /// Returns the days until it opens.
    pub fn upgrade(&mut self, game: &mut Game, id: u64) -> Result<(), String> {
        let f = self
            .layout
            .facility(id)
            .ok_or("Facility is no longer available")?
            .clone();
        game.sim.command(Command::UpgradePlant {
            actor: game.sim.world.player(),
            province: f.province,
            build: f.build,
            anchor: self.layout.terminal(&f).unit,
        })?;
        self.add_line(game.sim.world.day, f);
        Ok(())
    }
    /// Upgrades a province's power plant of this kind, adding 24 MW at once.
    pub fn upgrade_power(
        &mut self,
        game: &mut Game,
        province: ProvinceId,
        kind: statecraft_sim::PowerKind,
    ) -> Result<(), String> {
        let build = Build::PowerPlant(kind);
        game.sim.command(Command::UpgradePlant {
            actor: game.sim.world.player(),
            province,
            build,
            anchor: 0,
        })?;
        // A starting plant has no building on the map until it reaches 24 MW.
        let built = self
            .layout
            .facilities
            .iter()
            .find(|f| f.province == province && f.build == build)
            .cloned();
        if let Some(f) = built {
            self.add_line(game.sim.world.day, f);
        }
        self.revision += 1;
        Ok(())
    }
    /// Records a new level inside `building`, open today, along with any line
    /// an older save still had on order for this kind of building.
    fn add_line(&mut self, day: u64, building: Facility) {
        for line in &mut self.layout.facilities {
            if line.province == building.province
                && line.build == building.build
                && line.point == building.point
                && line.rotation == building.rotation
            {
                line.ready_day = line.ready_day.min(day);
            }
        }
        let id = self.layout.id();
        self.layout.facilities.push(Facility {
            id,
            ready_day: day,
            ..building
        });
        self.revision += 1;
    }
    pub fn finish_route(&mut self, game: &mut Game, land: &Land) -> Result<(), String> {
        let w = &game.sim.world;
        let Some(Tool::Route(kind)) = self.tool else {
            return Err("Choose a route tool".into());
        };
        if self.layout.routes.len() >= 512 {
            return Err("Route limit reached".into());
        }
        if self.route.len() < 2 {
            return Err("Add at least two points".into());
        }
        for pair in self.route.windows(2) {
            self.valid_segment(w, land, pair[0], pair[1])?;
        }
        if kind != RouteKind::Power {
            let (a, start) = self.terminal_at(w, land, self.route[0])?;
            let (b, end) = self.terminal_at(w, land, *self.route.last().expect("two points"))?;
            let mut snapped = self.route.clone();
            snapped[0] = start;
            *snapped.last_mut().expect("two points") = end;
            self.valid_corridor(w, land, &snapped)?;
            let mode = if kind == RouteKind::Road {
                statecraft_sim::plant_freight::Mode::Road
            } else {
                statecraft_sim::plant_freight::Mode::Rail
            };
            let points = snapped
                .iter()
                .map(|p| statecraft_sim::plant_freight::Point { x: p.x, z: p.z })
                .collect();
            let actor = w.player();
            game.sim.build_plant_route(actor, a, b, mode, points)?;
            self.route = snapped;
            game.revision += 1;
            game.notice = format!(
                "{} opened. Goods dispatch automatically between connected terminals.",
                kind.name()
            );
        }
        let w = &game.sim.world;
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
    pub fn terminal_at(
        &self,
        w: &World,
        land: &Land,
        point: Point,
    ) -> Result<(statecraft_sim::plant_freight::Terminal, Point), String> {
        let at = point.ground(w);
        self.connection_points(w, land)
            .into_iter()
            .map(|(terminal, point)| (point.ground(w).distance(at), terminal, point))
            .filter(|(distance, _, _)| *distance <= 0.45)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, terminal, point)| (terminal, point))
            .ok_or_else(|| {
                if self.layout.facilities.iter().any(|f| self.layout.closed(w, f) && f.point.ground(w).distance(at) <= 0.45) {
                    "This works has closed. It has no freight terminal; build a new works to connect.".into()
                } else { "Click a blue connection dot on a completed factory or port".into() }
            })
    }
    /// The drawing markers and endpoint snapping share the same eligible terminals.
    fn connection_points(
        &self,
        w: &World,
        land: &Land,
    ) -> Vec<(statecraft_sim::plant_freight::Terminal, Point)> {
        use statecraft_sim::plant_freight::{PlantFreight, Terminal};
        let mut points: Vec<_> = self
            .layout
            .facilities
            .iter()
            .filter(|f| {
                f.ready_day <= w.day
                    && !self.layout.is_annex(f)
                    && w.provinces[f.province.0 as usize].owner == w.player()
                    && (f.build == Build::Port
                        || (f.build.industry().is_some()
                            && PlantFreight::active(w, self.layout.terminal(f))))
            })
            .map(|f| (self.layout.terminal(f), f.point))
            .collect();
        for p in w
            .provinces
            .iter()
            .filter(|p| p.owner == w.player() && p.ports == 0)
        {
            points.push((
                Terminal {
                    workshop: false,
                    unit: 0,
                    province: p.id,
                    industry: None,
                },
                Point::from_ground(w, land.anchor(p.id)),
            ));
        }
        points
    }
    pub fn valid_segment(&self, w: &World, land: &Land, a: Point, b: Point) -> Result<(), String> {
        let authored = [
            statecraft_sim::plant_freight::Point { x: a.x, z: a.z },
            statecraft_sim::plant_freight::Point { x: b.x, z: b.z },
        ];
        let a = a.ground(w);
        let b = b.ground(w);
        if w.map == statecraft_sim::MapKind::Earth && w.provincial_campaign() {
            let province = land.province(a).ok_or("Start on dry land")?;
            statecraft_sim::plant_freight::PlantFreight::check_ground(
                &w.provinces[province.0 as usize],
                &authored,
            )?;
        }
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
    /// Native clearance checks complement the simulation's paid graph validator.
    /// End yards may contain the terminal itself; unrelated buildings must stay clear.
    pub fn valid_corridor(&self, w: &World, land: &Land, points: &[Point]) -> Result<(), String> {
        let Some(first) = points.first().copied() else {
            return Ok(());
        };
        let last = *points.last().expect("first point");
        let (start, end) = (first.ground(w), last.ground(w));
        for pair in points.windows(2) {
            self.valid_segment(w, land, pair[0], pair[1])?;
            let (a, b) = (pair[0].ground(w), pair[1].ground(w));
            // Works packed beside a terminal share its yard: a line has to leave
            // past its neighbours, so only buildings clear of both ends block it.
            if self.layout.facilities.iter().any(|f| {
                let at = f.point.ground(w);
                f.point != first
                    && f.point != last
                    && at.distance(start) > 0.30
                    && at.distance(end) > 0.30
                    && segment_distance(at, a, b) < 0.28
            }) {
                return Err("Route crosses another facility. Add a point around it.".into());
            }
            if land.districts.iter().flat_map(|d| &d.lots).any(|lot| {
                !lot.park
                    && lot.at.distance(start) > 0.30
                    && lot.at.distance(end) > 0.30
                    && segment_distance(lot.at, a, b) < 0.095
            }) {
                return Err(
                    "Route crosses a town building. Add points through open ground.".into(),
                );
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
        if f.build.industry().is_some() {
            let terminal = self.layout.terminal(f);
            if w.plant_freight
                .routes
                .iter()
                .any(|r| r.a == terminal || r.b == terminal)
            {
                return Err(
                    "A connected freight terminal cannot be moved while its route is in use".into(),
                );
            }
        }
        if f.build == Build::Port
            && w.plant_freight
                .routes
                .iter()
                .any(|r| r.a == self.layout.terminal(f) || r.b == self.layout.terminal(f))
        {
            return Err("A connected port terminal cannot be moved".into());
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
pub fn restore_routes(layout: &mut Layout, w: &World) {
    for r in &w.plant_freight.routes {
        let points: Vec<_> = r.points.iter().map(|p| Point { x: p.x, z: p.z }).collect();
        if !layout.routes.iter().any(|r| r.points == points) {
            let id = layout.id();
            layout.routes.push(RoutePlan {
                id,
                actor: r.owner,
                kind: if r.mode == statecraft_sim::plant_freight::Mode::Rail {
                    RouteKind::Rail
                } else {
                    RouteKind::Road
                },
                points,
            });
        }
        for (terminal, point) in [
            (r.a, r.points[0]),
            (r.b, *r.points.last().expect("validated route")),
        ] {
            let build = if terminal.workshop {
                Build::MachineToolWorkshop
            } else {
                terminal.industry.map_or(Build::Port, Build::Industry)
            };
            let at = Point {
                x: point.x,
                z: point.z,
            };
            let id = layout
                .facilities
                .iter()
                .filter(|f| f.province == terminal.province && f.build == build)
                .filter(|f| layout.terminal(f) == terminal)
                .map(|f| f.id)
                .next();
            if let Some(id) = id
                && let Some(f) = layout.facilities.iter_mut().find(|f| f.id == id)
            {
                f.point = at;
            }
        }
    }
}
pub fn setup(mut commands: Commands, game: Res<Game>, options: Res<Options>) {
    let mut layout = Layout::load(&options.save, &game.sim.world);
    restore_routes(&mut layout, &game.sim.world);
    commands.insert_resource(Construction {
        layout,
        ..default()
    });
}
#[allow(clippy::too_many_arguments)]
pub fn reconcile(
    game: Res<Game>,
    land: Res<Land>,
    options: Res<Options>,
    mut state: ResMut<Construction>,
) {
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
                    u32::from(p.machine_tool_workshops),
                    p.generation[0],
                    p.generation[1],
                    p.generation[2],
                    p.generation[3],
                ],
                p.construction.as_ref().map(|c| c.build),
            )
        })
        .collect();
    if state.signature == signature
        && state.owner == Some(w.player())
        && state.scene_revision == game.scene_revision
    {
        return;
    }
    restore_routes(&mut state.layout, w);
    // Reconcile legacy aggregate capacities without changing any simulated account or stock.
    // Costly, so worked out only when a building actually needs a site.
    let mut sites = None;
    // Older layouts could put works on a town's blocks; move them to open ground.
    // Facility points are presentation layout only, so no simulated state changes.
    for f in state
        .layout
        .facilities
        .iter_mut()
        .filter(|f| w.provinces[f.province.0 as usize].owner == w.player())
        // Only provinces on the current board: elsewhere there is no ground to test.
        .filter(|f| land.try_anchor(f.province).is_some())
    {
        let at = f.point.ground(w);
        let connected = w.plant_freight.routes.iter().any(|r| {
            r.points
                .first()
                .is_some_and(|p| p.x == f.point.x && p.z == f.point.z)
                || r.points
                    .last()
                    .is_some_and(|p| p.x == f.point.x && p.z == f.point.z)
        });
        if !connected && crate::towns::built(&land, at) {
            f.point = Point::from_ground(w, land.nearest_open(at, f.province, 0.21));
        }
    }
    for p in w.provinces.iter().filter(|p| p.owner == w.player()) {
        for build in Industry::ALL.into_iter().map(Build::Industry).chain([
            Build::MachineToolWorkshop,
            Build::Grid,
            Build::School,
            Build::University,
            Build::Port,
            Build::IndustrialPark,
            Build::RoadAccess,
            Build::MilitaryBase,
            Build::PowerPlant(statecraft_sim::PowerKind::Coal),
            Build::PowerPlant(statecraft_sim::PowerKind::Gas),
            Build::PowerPlant(statecraft_sim::PowerKind::Solar),
            Build::PowerPlant(statecraft_sim::PowerKind::Wind),
        ]) {
            let target = match build {
                Build::Industry(i) => usize::from(p.industries[i.index()]),
                Build::MachineToolWorkshop => usize::from(p.machine_tool_workshops),
                Build::Grid => usize::from(p.grid_level)
                    .saturating_sub((p.generation.iter().sum::<u32>() / 24) as usize),
                Build::PowerPlant(k) => (p.generation[k.index()] / 24) as usize,
                Build::School => usize::from(p.schools),
                Build::University => usize::from(p.universities),
                Build::Port => usize::from(p.ports),
                Build::IndustrialPark => usize::from(p.industrial_parks),
                Build::RoadAccess => usize::from(p.road_access),
                Build::MilitaryBase => usize::from(p.military_bases),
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
                    .get_or_insert_with(|| crate::ground::facility_sites(w, &land))
                    .iter()
                    .filter(|(province, b, _)| *province == p.id && *b == build)
                    .nth(existing)
                    .map(|s| s.2)
                    .unwrap_or_else(|| match build {
                        // A port needs a quay: search outward from the main town.
                        Build::Port => crate::ground::main_town(&land, p.id)
                            .map_or(land.anchor(p.id), |t| t.centre),
                        // Other services join the works at the main town's edge,
                        // never standing alone at the province's geometric middle.
                        _ => {
                            crate::ground::works_centre(w, &land, p.id)
                                + Vec2::new(-0.3 - 0.3 * existing as f32, 0.1)
                        }
                    });
                let Some(candidate) = state.free_site(w, &land, candidate, p.id, build) else {
                    break;
                };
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
            let desired = land.nearest_open(
                crate::ground::works_centre(w, &land, p.id) + Vec2::new(-0.45, 0.35),
                p.id,
                0.23,
            );
            let Some(at) = state.free_site(w, &land, desired, p.id, project.build) else {
                continue;
            };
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
    restore_routes(&mut state.layout, w);
    let capture_build = match options.capture_screen.as_deref() {
        Some("plant") => Some(Build::Industry(Industry(statecraft_sim::Good::Cars))),
        Some("inspect-port") => Some(Build::Port),
        Some("inspect-school") => Some(Build::School),
        Some("inspect-university") => Some(Build::University),
        Some("inspect-grid") => Some(Build::Grid),
        Some("inspect-generator") => Some(Build::PowerPlant(statecraft_sim::PowerKind::Coal)),
        Some("inspect-park") => Some(Build::IndustrialPark),
        Some("inspect-access") => Some(Build::RoadAccess),
        _ => None,
    };
    if state.selection.is_none()
        && let Some(build) = capture_build
        && let Some(f) = state
            .layout
            .facilities
            .iter()
            .find(|f| f.build == build && f.ready_day <= w.day)
    {
        state.selection = Some(Selection::Facility(f.id));
    }
    if options.capture_screen.as_deref() == Some("inspect-road")
        && state.selection.is_none()
        && let Some(r) = state
            .layout
            .routes
            .iter()
            .find(|r| r.kind == RouteKind::Road)
    {
        state.selection = Some(Selection::Route(r.id));
    }
    if options.still() && std::env::var("STATECRAFT_UI_REVIEW_ROUTE").as_deref() == Ok("rail") {
        state.tool = Some(Tool::Route(RouteKind::Rail));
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
                if state.route.len() >= 128 {
                    state.reason = "A route can contain at most 128 points".into();
                } else if let Some(province) = land.province(at) {
                    if game.sim.world.provinces[province.0 as usize].owner
                        == game.sim.world.player()
                    {
                        let raw = Point::from_ground(&game.sim.world, at);
                        let point = state
                            .terminal_at(&game.sim.world, &land, raw)
                            .map_or(raw, |(_, point)| point);
                        let result = if state.route.is_empty()
                            && !matches!(state.tool, Some(Tool::Route(RouteKind::Power)))
                        {
                            state.terminal_at(&game.sim.world, &land, raw).map(|_| ())
                        } else {
                            let mut draft = state.route.clone();
                            draft.push(point);
                            state.valid_corridor(&game.sim.world, &land, &draft)
                        };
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
            .filter(|f| !state.layout.is_annex(f))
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
        .sum::<f64>()
        // An empty sum is -0.0, shown as "-0.0 km".
        + 0.0;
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
    terminals: Vec<Point>,
    closed: Vec<u64>,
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
            base_color: Color::srgb_u8(163, 140, 95),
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
            Vec3::new(a.x, y + 0.08, a.y),
            0.006,
        );
        bar(
            parent,
            geo,
            Vec3::new(a.x, y + 0.08, a.y),
            Vec3::new(b.x, y + 0.08, b.y),
            0.006,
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
fn asset_rails(
    root: &mut ChildSpawnerCommands,
    kit: &crate::kit::Kit,
    land: &Land,
    points: &[Vec2],
    budget: &mut usize,
) -> bool {
    let count: usize = points
        .windows(2)
        .map(|p| (p[0].distance(p[1]) / 0.16).ceil().max(1.) as usize)
        .sum();
    if count > *budget {
        return false;
    }
    *budget -= count;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let direction = b - a;
        let length = direction.length();
        let count = (length / 0.16).ceil().max(1.) as usize;
        let span = length / count as f32;
        for i in 0..count {
            let p = a.lerp(b, i as f32 / count as f32);
            let q = a.lerp(b, (i + 1) as f32 / count as f32);
            let start = Vec3::new(p.x, land.height(p), p.y);
            let end = Vec3::new(q.x, land.height(q), q.y);
            let pitch = -(end.y - start.y).atan2(span.max(0.00001));
            let rotation = Quat::from_rotation_y(direction.x.atan2(direction.y))
                * Quat::from_rotation_x(pitch);
            // The original CC0 model's node is translated -1 on Y. Preserve the
            // source transform and lift its scaled origin back above the ballast.
            kit.get("train/railroad-rail-straight").spawn(
                root,
                Transform::from_translation(start + rotation * Vec3::Y * 0.034)
                    .with_rotation(rotation)
                    .with_scale(Vec3::new(0.0375, 0.03, start.distance(end) / 4.)),
            );
        }
    }
    true
}
fn route_mesh(
    batch: &mut crate::ground::Batch,
    land: &Land,
    kind: RouteKind,
    points: &[Vec2],
    selected: bool,
    asset_rail: bool,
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
                    0.012,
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
                batch.line_on(land, a, b, 0.05, 0.002, Color::srgb_u8(72, 68, 57));
                let n = (a.distance(b) / 0.08).ceil().max(1.) as usize;
                for i in 0..=n {
                    let p = a.lerp(b, i as f32 / n as f32);
                    batch.line_on(
                        land,
                        p - side * 0.0225,
                        p + side * 0.0225,
                        0.007,
                        0.003,
                        Color::srgb_u8(104, 86, 62),
                    );
                }
                if !asset_rail {
                    for sign in [-1., 1.] {
                        batch.line_on(
                            land,
                            a + side * 0.0135 * sign,
                            b + side * 0.0135 * sign,
                            0.0045,
                            0.010,
                            Color::srgb_u8(136, 139, 135),
                        );
                    }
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
    let closed: Vec<_> = state
        .layout
        .facilities
        .iter()
        .filter(|f| state.layout.closed(w, f))
        .map(|f| f.id)
        .collect();
    if cache.closed != closed
        || cache.layout.as_ref() != Some(&state.layout)
        || cache.owner != Some(w.player())
        || state
            .layout
            .facilities
            .iter()
            .any(|f| (f.ready_day > cache.day) != (f.ready_day > w.day))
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
                    .filter(|f| !state.layout.is_annex(f))
                {
                    let at = f.point.ground(w);
                    if closed.contains(&f.id) {
                        ring(&mut lines, &land, at, 0.12, Color::srgb_u8(120, 115, 106));
                        continue;
                    }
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
                    } else if let (Some(kit), Some(industry)) = (kit.as_deref(), f.build.industry())
                    {
                        let industry = if f.build == Build::MachineToolWorkshop {
                            Industry::ToolWorks
                        } else {
                            industry
                        };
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
                                // The same scale as town buildings (`towns::pick`).
                                .with_scale(Vec3::splat(0.058)),
                        );
                    }
                    if state.selection == Some(Selection::Facility(f.id)) {
                        ring(&mut lines, &land, at, 0.34, Color::srgb_u8(221, 166, 63));
                    }
                }
                let mut rail_budget = 2048;
                for route in state.layout.routes.iter().filter(|r| r.actor == w.player()) {
                    let points: Vec<_> = route.points.iter().map(|p| p.ground(w)).collect();
                    let detailed = route.kind == RouteKind::Rail
                        && kit.as_deref().is_some_and(|kit| {
                            asset_rails(root, kit, &land, &points, &mut rail_budget)
                        });
                    route_mesh(
                        &mut lines,
                        &land,
                        route.kind,
                        &points,
                        state.selection == Some(Selection::Route(route.id)),
                        detailed,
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
        cache.closed = closed;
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
    let terminals: Vec<_> = if matches!(state.tool, Some(Tool::Route(_))) {
        state
            .connection_points(w, &land)
            .into_iter()
            .map(|(_, p)| p)
            .collect()
    } else {
        Vec::new()
    };
    if cache.draft != state.route
        || cache.tip != state.pointer
        || cache.draft_kind != state.tool
        || cache.terminals != terminals
    {
        for (entity, kind, _) in &mut roots {
            if *kind == Visual::Draft {
                commands.entity(entity).despawn();
            }
        }
        if let Some(Tool::Route(kind)) = state.tool {
            let mut points: Vec<_> = state.route.iter().map(|p| p.ground(w)).collect();
            if let Some(at) = state.pointer {
                points.push(
                    state
                        .terminal_at(w, &land, Point::from_ground(w, at))
                        .map_or(at, |(_, p)| p.ground(w)),
                );
            }
            commands
                .spawn((Transform::default(), Visibility::default(), Visual::Draft))
                .with_children(|root| {
                    let mut batch = crate::ground::Batch::default();
                    route_mesh(&mut batch, &land, kind, &points, true, false);
                    if kind != RouteKind::Power {
                        for (_, point) in state.connection_points(w, &land) {
                            let at = point.ground(w);
                            let blue = Color::srgb_u8(55, 175, 255);
                            let corners: Vec<_> = (0..24)
                                .map(|i| {
                                    let angle = i as f32 * std::f32::consts::TAU / 24.;
                                    at + Vec2::new(angle.cos(), angle.sin()) * 0.025
                                })
                                .collect();
                            batch.polygon(&corners, land.height(at) + 0.012, blue);
                            // Ground-anchored halo remains visible around the loading yard.
                            for i in 0..32 {
                                let a = i as f32 * std::f32::consts::TAU / 32.;
                                let b = (i + 1) as f32 * std::f32::consts::TAU / 32.;
                                batch.line_on(
                                    &land,
                                    at + Vec2::new(a.cos(), a.sin()) * 0.09,
                                    at + Vec2::new(b.cos(), b.sin()) * 0.09,
                                    0.006,
                                    0.014,
                                    blue,
                                );
                            }
                        }
                    }
                    for p in &points {
                        ring(&mut batch, &land, *p, 0.045, Color::srgb_u8(221, 166, 63));
                    }
                    root.spawn((
                        Mesh3d(meshes.add(batch.mesh())),
                        MeshMaterial3d(geo.solid.clone()),
                    ));
                });
        }
        cache.terminals = terminals;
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
    let (centre, span) = camera::ground_frame(w, w.player());
    (at - Vec2::splat(100.)) / 18. * span + centre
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

pub fn port_quay(land: &Land, at: Vec2) -> Option<(Vec2, Vec2, Vec2)> {
    land.shores_near(at, 0.9)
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
        .next()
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
    // The saved inland loading point is linked to this real coastal quay.
    let Some((shore, along, inland)) = port_quay(land, at) else {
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
    root.spawn((
        Mesh3d(geo.cube.clone()),
        MeshMaterial3d(geo.fender.clone()),
        Transform::from_xyz(at.x, land.height(at) + 0.003, at.y)
            .with_scale(Vec3::new(0.18, 0.006, 0.16)),
    ));
    // The dock apron is a small flat strip; root cubes share the existing geometry.
    let d = yard - at;
    let middle = (yard + at) * 0.5;
    root.spawn((
        Mesh3d(geo.cube.clone()),
        MeshMaterial3d(geo.fender.clone()),
        Transform::from_xyz(middle.x, land.height(middle) + 0.003, middle.y)
            .with_rotation(Quat::from_rotation_y(-d.y.atan2(d.x)))
            .with_scale(Vec3::new(d.length().max(0.01), 0.006, 0.10)),
    ));
    let shed = at;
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
    fn workshops_keep_separate_terminal_ordinals_and_restore_route_positions() {
        use statecraft_sim::{
            Good,
            plant_freight::{Mode, Route},
        };
        let mut w = statecraft_sim::small_world();
        let mut layout = Layout::default();
        for build in [
            Build::MachineToolWorkshop,
            Build::Industry(Industry(Good::MachineTools)),
            Build::MachineToolWorkshop,
        ] {
            let id = layout.id();
            layout.facilities.push(Facility {
                id,
                province: ProvinceId(0),
                build,
                point: Point { x: 0, z: 0 },
                rotation: 0,
                ready_day: 0,
            });
        }
        let first = layout.terminal(&layout.facilities[0]);
        let advanced = layout.terminal(&layout.facilities[1]);
        let second = layout.terminal(&layout.facilities[2]);
        assert!(first.workshop && second.workshop && !advanced.workshop);
        assert_eq!((first.unit, advanced.unit, second.unit), (0, 0, 1));
        let a = statecraft_sim::plant_freight::Point { x: 1000, z: 0 };
        let b = statecraft_sim::plant_freight::Point { x: 2000, z: 0 };
        w.plant_freight.routes.push(Route {
            days: 1,
            owner: w.player(),
            a: first,
            b: advanced,
            mode: Mode::Road,
            points: vec![a, b],
            used: 0,
        });
        restore_routes(&mut layout, &w);
        assert_eq!(layout.facilities[0].point, Point { x: a.x, z: a.z });
        assert_eq!(layout.facilities[1].point, Point { x: b.x, z: b.z });
        assert_eq!(layout.facilities[2].point, Point { x: 0, z: 0 });
    }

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
        // Saved layout-first, a save cut short before its world is written
        // leaves the previous sidecar, which still pairs with the world on disk.
        let mut moved = layout.clone();
        moved.facilities[0].point = Point { x: 99, z: 99 };
        moved.save(&path, &other).unwrap();
        assert_eq!(Layout::load(&path, &w), layout);
        assert_eq!(Layout::load(&path, &other), moved);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn paid_road_connects_real_plant_cargo_and_rebuilds_without_a_sidecar() {
        use statecraft_sim::{Good, Simulation, calibration::item_count};
        let mut w = statecraft_sim::earth_world();
        let actor = w.player();
        let province = ProvinceId(0);
        w.choose_nation(actor).unwrap();
        w.provinces[0].industries[Good::Cars.index()] = 1;
        w.provinces[0].ports = 1;
        w.provinces[0].schools = 1;
        w.provinces[0].universities = 1;
        w.provinces[0].industrial_parks = 1;
        w.provinces[0].generation[0] += 24;
        w.provinces[0].energy += 24;
        w.provinces[0].energy += 24;
        w.provinces[0].grid_level = (w.provinces[0].generation.iter().sum::<u32>() / 24) as u16 + 1;
        let mut stock = w.province_stock(province);
        for &(g, _) in Industry(Good::Cars).recipe_on(w.map).inputs {
            stock[g] = 100;
        }
        stock[Good::Concrete] = 4;
        stock[Good::Tools] = 8;
        stock[Good::Steel] = 100;
        let mut value = serde_json::to_value(w).unwrap();
        value["local_freight"]["warehouses"][0]["stock"] = serde_json::to_value(stock).unwrap();
        w = serde_json::from_value(value).unwrap();
        let mut game = Game {
            sim: Simulation::new(w),
            selected: province,
            province_picked: true,
            ground_country: actor,
            selected_deposit: None,
            detail: true,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        };
        game.sim.step();
        let w = &game.sim.world;
        let land = Land::from_world(w);
        let a = land.nearest_open(land.anchor(province), province, 0.21);
        let mut state = Construction::default();
        let a = Point::from_ground(w, a);
        let b = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y]
            .into_iter()
            .find_map(|d| {
                let b =
                    Point::from_ground(w, land.nearest_open(a.ground(w) + d * 1.1, province, 0.21));
                (a.ground(w).distance(b.ground(w)) > 0.5
                    && state.valid_segment(w, &land, a, b).is_ok())
                .then_some(b)
            })
            .expect("a dry local road near the town");
        state.layout = Layout {
            next_id: 3,
            facilities: vec![
                Facility {
                    id: 1,
                    province,
                    build: Build::Port,
                    point: a,
                    rotation: 0,
                    ready_day: 0,
                },
                Facility {
                    id: 2,
                    province,
                    build: Build::Industry(Industry(Good::Cars)),
                    point: b,
                    rotation: 0,
                    ready_day: 0,
                },
            ],
            routes: vec![],
        };
        state.tool = Some(Tool::Route(RouteKind::Road));
        state.route = vec![a, b];
        let goods = w.total_goods();
        let money = w.total_money();
        let ledger = w.ledger.clone();
        // An unrelated facility blocks the route without spending or moving it.
        let middle = Point::from_ground(w, a.ground(w).lerp(b.ground(w), 0.5));
        state.layout.facilities.push(Facility {
            id: 3,
            province,
            build: Build::School,
            point: middle,
            rotation: 0,
            ready_day: 0,
        });
        state.layout.next_id = 4;
        let before = game.sim.world.clone();
        assert!(
            state
                .finish_route(&mut game, &land)
                .unwrap_err()
                .contains("another facility")
        );
        assert_eq!(game.sim.world, before);
        assert_eq!(state.route, vec![a, b]);
        state.layout.facilities.pop();
        state.finish_route(&mut game, &land).unwrap();
        assert_eq!(game.sim.world.total_money(), money);
        for _ in 0..5 {
            game.sim.step();
        }
        let w = &game.sim.world;
        statecraft_sim::persistence::validate(w).unwrap();
        assert!(w.plant_freight.cargo.iter().any(|c| !c.path.is_empty()));
        for g in Good::ALL {
            assert_eq!(
                goods[g] + w.ledger.produced[g] - ledger.produced[g],
                w.total_goods()[g] + w.ledger.recipe_inputs[g] - ledger.recipe_inputs[g]
                    + w.ledger.consumed[g]
                    - ledger.consumed[g]
                    + w.ledger.construction[g]
                    - ledger.construction[g]
                    + w.ledger.spoiled[g]
                    - ledger.spoiled[g],
                "{}",
                g.name()
            );
        }
        let mut restored = Layout::default();
        restore_routes(&mut restored, w);
        assert_eq!(restored.routes[0].points, vec![a, b]);
        let dir =
            std::env::temp_dir().join(format!("statecraft-freight-preview-{}", std::process::id()));
        let path = dir.join("checkpoint.json");
        statecraft_sim::persistence::save_atomic(&path, w).unwrap();
        state.layout.save(&path, w).unwrap();
        assert_eq!(Layout::load(&path, w), state.layout);
        println!(
            "Native freight fixture: {} · {} in transit",
            dir.display(),
            item_count(
                w.plant_freight
                    .cargo
                    .iter()
                    .map(|c| u64::from(c.amount))
                    .sum()
            )
        );
    }
    #[test]
    fn a_closed_works_has_no_terminal_and_explains_why_it_cannot_connect() {
        let mut w = statecraft_sim::earth_world();
        let land = Land::from_world(&w);
        let mut state = Construction::default();
        let f = Facility {
            id: 1,
            province: ProvinceId(0),
            build: Build::Industry(Industry(statecraft_sim::Good::Limestone)),
            point: Point::from_ground(&w, land.anchor(ProvinceId(0))),
            rotation: 0,
            ready_day: 0,
        };
        state.layout.facilities.push(f.clone());
        w.provinces[0].industries[statecraft_sim::Good::Limestone] = 1;
        assert!(!state.layout.closed(&w, &f));
        assert!(state.terminal_at(&w, &land, f.point).is_ok());
        w.provinces[0].industries[statecraft_sim::Good::Limestone] = 0;
        assert!(state.layout.closed(&w, &f));
        assert!(
            state
                .terminal_at(&w, &land, f.point)
                .unwrap_err()
                .contains("closed")
        );
        assert!(
            !state
                .connection_points(&w, &land)
                .iter()
                .any(|(_, p)| *p == f.point)
        );
    }

    #[test]
    fn starting_harbour_stays_on_the_capital_island() {
        let w = statecraft_sim::earth_world();
        let land = Land::from_world(&w);
        let state = Construction::default();
        let province = ProvinceId(0);
        assert_eq!(w.provinces[0].ports, 1);
        let town = land
            .towns
            .iter()
            .filter(|t| t.province == province && !t.village)
            .max_by_key(|t| t.people)
            .unwrap();
        let island = land
            .islands
            .iter()
            .find(|i| i.province == province && crate::ground::inside(town.centre, &i.ring))
            .unwrap();
        let port = state
            .free_site(&w, &land, land.anchor(province), province, Build::Port)
            .unwrap();
        assert!(crate::ground::inside(port, &island.ring));
        assert!(port_quay(&land, port).is_some());
    }

    #[test]
    fn paid_rail_has_clear_endpoints_and_actual_saved_cargo() {
        use statecraft_sim::{Good, Simulation};
        let mut w = statecraft_sim::earth_world();
        let actor = w.player();
        let province = ProvinceId(0);
        w.choose_nation(actor).unwrap();
        for c in &mut w.countries {
            c.ai = false;
        }
        let p = &mut w.provinces[0];
        p.industries.fill(0);
        p.machine_tool_workshops = 1;
        p.ports = 1;
        p.road_access = 0;
        p.energy = 128;
        p.grid_level = 4;
        p.generation = [0, 0, 96, 0];
        w.countries[actor.0 as usize].society.skills = 600_000;
        w.countries[actor.0 as usize].trade_open = false;
        w.market.prices[Good::MachineTools] *= 4;
        let mut stock = w.province_stock(province);
        for g in [Good::Steel, Good::Tools, Good::RailwayTracks, Good::Cement] {
            stock[g] = 100;
        }
        let mut value = serde_json::to_value(&w).unwrap();
        value["local_freight"]["warehouses"][0]["stock"] = serde_json::to_value(stock).unwrap();
        w = serde_json::from_value(value).unwrap();
        let goods = w.total_goods();
        let money = w.total_money();
        let mut game = Game {
            sim: Simulation::new(w),
            selected: province,
            province_picked: true,
            ground_country: actor,
            selected_deposit: None,
            detail: true,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        };
        game.sim.step();
        let w = &game.sim.world;
        let land = Land::from_world(w);
        let mut state = Construction::default();
        let mut chosen = None;
        'site: for island in land.islands.iter().filter(|i| i.province == province) {
            let (lo, hi) = island.bounds();
            for x in 1..20 {
                for y in 1..20 {
                    let a = lo + (hi - lo) * Vec2::new(x as f32 / 20., y as f32 / 20.);
                    if land.shore(a) > 0.55 || state.quote(w, &land, Build::Port, a, 0).is_err() {
                        continue;
                    }
                    let port = Point::from_ground(w, a);
                    state.layout.facilities = vec![Facility {
                        id: 1,
                        province,
                        build: Build::Port,
                        point: port,
                        rotation: 0,
                        ready_day: 0,
                    }];
                    for k in 0..16 {
                        let b = a + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.) * 1.6;
                        if state
                            .quote(w, &land, Build::MachineToolWorkshop, b, 0)
                            .is_err()
                        {
                            continue;
                        }
                        let plant = Point::from_ground(w, b);
                        if state.valid_corridor(w, &land, &[port, plant]).is_ok() {
                            chosen = Some((port, plant));
                            break 'site;
                        }
                    }
                }
            }
        }
        let (a, b) = chosen.expect("spaced dry terminals with a clear visible rail corridor");
        state.layout.facilities.push(Facility {
            id: 2,
            province,
            build: Build::MachineToolWorkshop,
            point: b,
            rotation: 0,
            ready_day: 0,
        });
        state.layout.next_id = 3;
        // Every visible connection marker must resolve to that same economic endpoint.
        for (terminal, point) in state.connection_points(&game.sim.world, &land) {
            assert_eq!(
                state.terminal_at(&game.sim.world, &land, point).unwrap(),
                (terminal, point)
            );
        }
        let mut unfinished = state.layout.facilities[1].clone();
        unfinished.id = 99;
        unfinished.ready_day = game.sim.world.day + 10;
        unfinished.point = Point {
            x: b.x + 1000,
            z: b.z,
        };
        state.layout.facilities.push(unfinished.clone());
        assert!(
            !state
                .connection_points(&game.sim.world, &land)
                .iter()
                .any(|(_, p)| *p == unfinished.point)
        );
        state.layout.facilities.pop();
        state.tool = Some(Tool::Route(RouteKind::Rail));
        state.route = vec![a, b];
        state.finish_route(&mut game, &land).unwrap();
        assert_eq!(game.sim.world.ledger.construction[Good::RailwayTracks], 0);
        for _ in 0..8 {
            game.sim.step();
        }
        assert!(
            game.sim
                .world
                .plant_freight
                .cargo
                .iter()
                .any(|c| !c.path.is_empty())
        );
        assert_eq!(game.sim.world.total_money(), money);
        for g in Good::ALL {
            let w = &game.sim.world;
            assert_eq!(
                goods[g] + w.ledger.produced[g],
                w.total_goods()[g]
                    + w.ledger.recipe_inputs[g]
                    + w.ledger.consumed[g]
                    + w.ledger.construction[g]
                    + w.ledger.spoiled[g]
            );
        }
        // A connected workshop cannot be moved away from its saved freight terminal.
        state.selection = Some(Selection::Facility(2));
        assert!(state.move_selected(&game.sim.world).is_err());
        let dir = std::env::temp_dir().join(format!(
            "statecraft-rail-layout-review-{}",
            std::process::id()
        ));
        let path = dir.join("checkpoint.json");
        statecraft_sim::persistence::save_atomic(&path, &game.sim.world).unwrap();
        state.layout.save(&path, &game.sim.world).unwrap();
        let centre = a
            .ground(&game.sim.world)
            .lerp(b.ground(&game.sim.world), 0.5);
        println!(
            "RAIL_REVIEW={} CAMERA={},{}",
            dir.display(),
            centre.x,
            centre.y
        );
    }

    #[test]
    fn identical_buildings_have_distinct_stable_economic_terminals() {
        for build in [
            Build::Industry(Industry(statecraft_sim::Good::Cars)),
            Build::Port,
            Build::MachineToolWorkshop,
        ] {
            let mut layout = Layout::default();
            for id in [20, 10] {
                layout.facilities.push(Facility {
                    id,
                    province: ProvinceId(0),
                    build,
                    point: Point { x: id as i32, z: 0 },
                    rotation: 0,
                    ready_day: 0,
                });
            }
            let first = layout.terminal(layout.facility(10).unwrap());
            let second = layout.terminal(layout.facility(20).unwrap());
            assert_eq!(first.unit, 0);
            assert_eq!(second.unit, 1);
            layout.facilities.reverse();
            assert_eq!(first, layout.terminal(layout.facility(10).unwrap()));
            assert_eq!(second, layout.terminal(layout.facility(20).unwrap()));
        }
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
