//! Ground props that make a nation look inhabited, developed and unequal.
//!
//! Presentation only. Three kinds are kept apart so scenery is never mistaken for
//! capacity (`docs/archive/world-development.md`):
//! - **Installed**: one cluster per installed industry level and grid level of the
//!   viewed nation, read from the simulation. They change when its capital changes.
//!   The led nation's own facilities are drawn by `ground::facility_sites` instead.
//! - **Geological**: extraction scenery at real deposits from the resource atlas,
//!   scaled by deposit size. Only iron is mined by the economy, so oilfields, coal pits
//!   and metal mines here represent real-world activity, not simulated output.
//! - **Military**: bases, airfields, naval yards and bunkers from the country's
//!   authored posture tier. There are no forces, garrisons or combat behind them.
//!
//! Props are generated once per viewed nation and streamed in spatial cells near the
//! camera, so entity count stays bounded however large the country is.
use crate::{camera, ground::Batch, ground::Land, kenney::Models, kit::Kit, runtime::Game};
use bevy::prelude::*;
use statecraft_sim::{CountryId, Industry, ProvinceId, World, natural::ResourceType};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Installed(Industry),
    Grid,
    Geological(ResourceType),
    Military(Installation),
    Port,
    /// Freight rail and road-to-rail distribution depots. Scenery for now: the
    /// simulation moves goods along provincial freight links, not along these tracks.
    Rail,
}
/// Military installations a future rules layer can own. Today they are scenery placed
/// from the authored posture tier; nothing garrisons, supplies or fights from them.
/// Frontier bunker lines are drawn as plain procedural blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installation {
    Base,
    Airfield,
    NavalYard,
}
#[derive(Clone, Debug)]
pub struct Prop {
    /// `k:<name>` for the shared Kenney vocabulary, otherwise a kit key.
    pub key: &'static str,
    pub at: Vec2,
    pub y: f32,
    pub yaw: f32,
    pub scale: f32,
    pub kind: Kind,
    /// Large enough to stay visible a little further out.
    pub big: bool,
}
/// A flat procedural block: runways, aprons, piers, pads and bunkers.
#[derive(Clone, Debug)]
pub struct Slab {
    pub a: Vec2,
    pub b: Vec2,
    pub width: f32,
    pub bottom: f32,
    pub top: f32,
    pub color: [u8; 3],
}
#[derive(Default)]
pub struct Cell {
    pub props: Vec<Prop>,
    pub slabs: Vec<Slab>,
}
const CELL: f32 = 1.2;
fn cell_of(p: Vec2) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}
fn hash(a: u32, b: u32, salt: u32) -> f32 {
    crate::scatter::hash(a as i32, b as i32, salt)
}

/// Placement state: claimed discs keep props from overlapping each other.
struct Layout<'a> {
    land: &'a Land,
    claimed: BTreeMap<(i32, i32), Vec<(Vec2, f32)>>,
    built: BTreeMap<(i32, i32), bool>,
    cells: BTreeMap<(i32, i32), Cell>,
}
impl<'a> Layout<'a> {
    fn free(&self, p: Vec2, r: f32) -> bool {
        let (x, y) = ((p.x / 0.25).floor() as i32, (p.y / 0.25).floor() as i32);
        (x - 1..=x + 1).all(|i| {
            (y - 1..=y + 1).all(|j| {
                self.claimed
                    .get(&(i, j))
                    .is_none_or(|v| v.iter().all(|(q, s)| q.distance(p) > r + s))
            })
        })
    }
    fn claim(&mut self, p: Vec2, r: f32) {
        let key = ((p.x / 0.25).floor() as i32, (p.y / 0.25).floor() as i32);
        self.claimed.entry(key).or_default().push((p, r));
    }
    /// Town cores and roads, sampled on a 0.08 lattice and cached. Industry may sit on
    /// a town's outskirts, so only the inner 85% of its built-up reach is excluded.
    fn built(&mut self, p: Vec2) -> bool {
        let key = ((p.x / 0.08).round() as i32, (p.y / 0.08).round() as i32);
        let land = self.land;
        *self.built.entry(key).or_insert_with(|| {
            let near = |a: Vec2, b: Vec2, r: f32| {
                let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0., 1.);
                p.distance(a.lerp(b, t)) < r
            };
            land.towns
                .iter()
                .any(|t| p.distance(t.centre) < t.reach() * 0.85)
                || land
                    .roads
                    .iter()
                    .any(|r| r.windows(2).any(|w| near(w[0], w[1], 0.06)))
                || land.streets.iter().any(|s| near(s.a, s.b, 0.06))
        })
    }
    fn level(&self, p: Vec2, r: f32) -> bool {
        let h = self.land.height(p);
        [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y]
            .iter()
            .all(|d| (self.land.height(p + *d * r) - h).abs() < 0.035)
    }
    /// A free, dry, level point of `province` near `centre`, clear of towns and roads.
    fn spot(
        &mut self,
        province: ProvinceId,
        centre: Vec2,
        spread: f32,
        r: f32,
        salt: u32,
    ) -> Option<Vec2> {
        let islands: Vec<(Vec2, Vec2)> = self
            .land
            .islands
            .iter()
            .filter(|i| i.province == province)
            .map(|i| i.bounds())
            .collect();
        // First near the wanted centre, then anywhere on the province's own land:
        // provinces can be smaller than a city's built-up reach.
        for k in 0..60 {
            let p = if k < 24 || islands.is_empty() {
                let angle = hash(salt, k, 3) * TAU;
                let distance = spread * (0.15 + 0.85 * hash(salt, k, 5)).sqrt();
                centre + Vec2::from_angle(angle) * distance
            } else {
                let (lo, hi) = islands[k as usize % islands.len()];
                lo + (hi - lo) * Vec2::new(hash(salt, k, 7), hash(salt, k, 9))
            };
            if self.land.land_at(p) == Some(province)
                && !self.land.wet(p)
                && self.free(p, r)
                && self.level(p, r)
                && !self.built(p)
            {
                self.claim(p, r);
                return Some(p);
            }
        }
        None
    }
    fn put(&mut self, key: &'static str, at: Vec2, yaw: f32, scale: f32, kind: Kind) {
        self.put_lift(key, at, yaw, scale, kind, 0.);
    }
    /// `put`, raised by `lift` (stacked containers) or lowered (hulls sit in the water).
    fn put_lift(
        &mut self,
        key: &'static str,
        at: Vec2,
        yaw: f32,
        scale: f32,
        kind: Kind,
        lift: f32,
    ) {
        let y = self.land.height(at) + 0.002 + lift;
        // Harbour scenery reads from regional zoom, like large buildings.
        // Track pieces are only worth drawing up close; the ballast shows from afar.
        let big = (scale >= 0.06 || matches!(kind, Kind::Port | Kind::Rail))
            && !key.starts_with("train/railroad");
        self.cells.entry(cell_of(at)).or_default().props.push(Prop {
            key,
            at,
            y,
            yaw,
            scale,
            kind,
            big,
        });
    }
    /// A cuboid from `low` to `high` above the ground at its ends: crane legs and girders.
    fn beam(&mut self, a: Vec2, b: Vec2, width: f32, low: f32, high: f32, color: [u8; 3]) {
        let base = self.land.height(a).max(self.land.height(b));
        self.cells
            .entry(cell_of((a + b) * 0.5))
            .or_default()
            .slabs
            .push(Slab {
                a,
                b,
                width,
                bottom: base + low,
                top: base + high,
                color,
            });
    }
    fn slab(&mut self, a: Vec2, b: Vec2, width: f32, raise: f32, color: [u8; 3]) {
        let base = self.land.height(a).max(self.land.height(b)) + 0.003;
        self.cells
            .entry(cell_of((a + b) * 0.5))
            .or_default()
            .slabs
            .push(Slab {
                a,
                b,
                width,
                bottom: base - 0.01,
                top: base + raise,
                color,
            });
    }
}

const STEEL: [&str; 3] = [
    "industrial/building-e",
    "industrial/building-m",
    "industrial/building-f",
];
const TOOLS: [&str; 6] = [
    "industrial/building-g",
    "industrial/building-k",
    "industrial/building-p",
    "industrial/building-q",
    "industrial/building-r",
    "industrial/building-t",
];
const FOOD: [&str; 3] = [
    "industrial/building-n",
    "industrial/building-l",
    "industrial/building-h",
];
const CONTAINERS: [&str; 3] = [
    "industrial/shipping-container-a",
    "industrial/shipping-container-b",
    "industrial/shipping-container-c",
];
/// Clusters drawn per installed level are capped so a 10-level province stays legible.
const SHOWN_LEVELS: u16 = 6;

fn tier_of(w: &World, c: CountryId) -> u8 {
    statecraft_sim::development::profile(&w.countries[c.0 as usize].name).map_or(2, |p| p.tier())
}

/// All props for the nation the ground currently frames.
pub fn generate(w: &World, land: &Land) -> BTreeMap<(i32, i32), Cell> {
    let Some(viewed) = land.viewed else {
        return BTreeMap::new();
    };
    // An undeveloped player nation starts without decorative harbours, rail, mines or
    // bases: only what the player builds (drawn by `construction`) appears.
    if crate::ground::frontier(w, viewed) {
        return BTreeMap::new();
    }
    let mut l = Layout {
        land,
        claimed: BTreeMap::new(),
        built: BTreeMap::new(),
        cells: BTreeMap::new(),
    };
    let tier = tier_of(w, viewed);
    let owned: Vec<_> = w.provinces.iter().filter(|p| p.owner == viewed).collect();
    let anchor = |p: &statecraft_sim::Province| {
        let at = camera::ground_position_for(w, viewed, p.id);
        land.nearest(Vec2::new(at.x, at.z), p.id, 0.3)
    };
    let main_town = |id: ProvinceId| {
        land.towns
            .iter()
            .filter(|t| t.province == id && !t.village)
            .max_by_key(|t| t.people)
    };
    // --- installed industry and grid ------------------------------------------------
    for p in &owned {
        if p.owner == w.player() {
            continue;
        }
        let salt = u32::from(p.id.0) * 7919;
        let (hub, reach) = main_town(p.id).map_or((anchor(p), 0.), |t| (t.centre, t.reach()));
        let zone = hub + Vec2::from_angle(hash(salt, 1, 1) * TAU) * (reach + 0.2);
        let villages: Vec<Vec2> = land
            .towns
            .iter()
            .filter(|t| t.province == p.id && t.village)
            .map(|t| t.centre)
            .collect();
        let iron = w
            .deposits
            .iter()
            .filter(|d| d.province == p.id && d.resource_type == ResourceType::IronOre)
            .max_by_key(|d| d.quantity)
            .map(|d| {
                let g = camera::ground_projection_for(w, viewed, crate::earth::geo(d.position));
                Vec2::new(g.x, g.z)
            });
        for industry in Industry::ALL {
            let kind = Kind::Installed(industry);
            for level in 0..p.industries[industry.index()].min(SHOWN_LEVELS) {
                let s = salt + u32::from(level) * 31 + industry.index() as u32 * 1009;
                let yaw = (hash(s, 2, 2) * 4.).floor() * TAU / 4.;
                let n = (s / 31) as usize;
                match family(industry) {
                    Industry::SteelWorks => {
                        if let Some(at) = l.spot(p.id, zone, 0.6, 0.09, s) {
                            l.put(STEEL[n % 3], at, yaw, 0.085, kind);
                            let side = at + Vec2::from_angle(yaw) * 0.085;
                            l.put("industrial/detail-tank", side, yaw, 0.055, kind);
                            if level % 2 == 0 {
                                let rail = at - Vec2::from_angle(yaw).perp() * 0.09;
                                l.put("train/train-carriage-coal", rail, yaw, 0.04, kind);
                            }
                        }
                    }
                    Industry::ToolWorks => {
                        if let Some(at) = l.spot(p.id, zone, 0.6, 0.085, s) {
                            l.put(TOOLS[n % 6], at, yaw, 0.08, kind);
                            for c in 0..2 {
                                let q = at + Vec2::from_angle(yaw + 1.2 + c as f32 * 0.4) * 0.08;
                                l.put(CONTAINERS[(n + c) % 3], q, yaw, 0.04, kind);
                            }
                            let q = at + Vec2::from_angle(yaw - 1.4) * 0.075;
                            l.put("car/delivery", q, yaw, 0.028, kind);
                        }
                    }
                    Industry::FoodWorks => {
                        if let Some(at) = l.spot(p.id, zone, 0.7, 0.075, s) {
                            l.put(FOOD[n % 3], at, yaw, 0.072, kind);
                            let q = at + Vec2::from_angle(yaw + 1.6) * 0.07;
                            l.put("industrial/detail-tank", q, yaw, 0.045, kind);
                            let t = at + Vec2::from_angle(yaw - 1.6) * 0.07;
                            l.put("car/truck", t, yaw, 0.028, kind);
                        }
                    }
                    Industry::Mine => {
                        let pit = iron.unwrap_or(zone);
                        if let Some(at) = l.spot(p.id, pit, 0.5, 0.08, s) {
                            for r in 0..3 {
                                let q = at + Vec2::from_angle(r as f32 * 2.1 + yaw) * 0.045;
                                l.put("k:rock", q, yaw + r as f32, 0.05 + 0.01 * r as f32, kind);
                            }
                            let q = at + Vec2::from_angle(yaw + 0.5) * 0.085;
                            l.put("car/tractor-shovel", q, yaw, 0.03, kind);
                            let q = at + Vec2::from_angle(yaw - 0.9) * 0.09;
                            l.put("train/train-carriage-dirt", q, yaw, 0.04, kind);
                        }
                    }
                    Industry::Farm => {
                        let near = villages
                            .get(n % villages.len().max(1))
                            .copied()
                            .unwrap_or(zone);
                        if let Some(at) = l.spot(p.id, near, 0.55, 0.11, s) {
                            for r in 0..3 {
                                for c in 0..3 {
                                    let q = at
                                        + Vec2::from_angle(yaw) * (r as f32 - 1.) * 0.05
                                        + Vec2::from_angle(yaw).perp() * (c as f32 - 1.) * 0.05;
                                    l.put("k:wheat", q, yaw, 0.032, kind);
                                }
                            }
                            let q = at + Vec2::from_angle(yaw + 0.8) * 0.1;
                            l.put("car/tractor", q, yaw, 0.026, kind);
                        }
                    }
                    _ => {}
                }
            }
        }
        if p.grid_level > 0 {
            let s = salt + 77;
            let yaw = hash(s, 2, 2) * TAU;
            if let Some(at) = l.spot(p.id, zone, 0.8, 0.11, s) {
                if tier >= 3 && p.grid_level >= 3 {
                    l.put("industrial/chimney-large", at, yaw, 0.075, Kind::Grid);
                    let q = at + Vec2::from_angle(yaw) * 0.09;
                    l.put("industrial/chimney-large", q, yaw, 0.075, Kind::Grid);
                } else {
                    l.put("industrial/chimney-medium", at, yaw, 0.07, Kind::Grid);
                    let q = at + Vec2::from_angle(yaw) * 0.05;
                    l.put("industrial/chimney-basic", q, yaw, 0.07, Kind::Grid);
                }
                let q = at + Vec2::from_angle(yaw + 1.6) * 0.09;
                l.put("industrial/building-f", q, yaw, 0.07, Kind::Grid);
            }
            // Middle-income and richer grids add a solar farm: rows of panel groups.
            if tier >= 2 && p.grid_level >= 2 {
                let rows = 1 + p.grid_level.min(3) as u32;
                if let Some(at) = l.spot(p.id, anchor(p), 1.0, 0.14, s + 41) {
                    // The model's +X and +Z axes after turning by `yaw` about Y.
                    let across = Vec2::new(yaw.cos(), -yaw.sin());
                    let down = Vec2::new(yaw.sin(), yaw.cos());
                    for r in 0..rows {
                        for c in 0..3 {
                            let q = at
                                + across * ((c as f32 - 1.) * 0.08)
                                + down * ((r as f32 - (rows - 1) as f32 * 0.5) * 0.05);
                            l.put(
                                if r % 2 == 0 {
                                    "industrial/solar-panel-landscape-group"
                                } else {
                                    "industrial/solar-panel-portrait-group"
                                },
                                q,
                                yaw,
                                0.05,
                                Kind::Grid,
                            );
                        }
                    }
                }
            }
            // Richer grids add wind on open ground.
            if tier >= 4 {
                for k in 0..p.grid_level.min(4) {
                    if let Some(at) = l.spot(p.id, anchor(p), 1.2, 0.05, s + 13 * u32::from(k)) {
                        l.put("industrial/windmill-low", at, yaw, 0.05, Kind::Grid);
                    }
                }
            }
        }
    }
    // --- geological extraction scenery ---------------------------------------------
    let mut deposits: Vec<_> = w
        .deposits
        .iter()
        .filter(|d| {
            d.resource_type != ResourceType::IronOre
                && w.provinces[d.province.0 as usize].owner == viewed
        })
        .collect();
    deposits.sort_by_key(|d| (std::cmp::Reverse(d.quantity), d.id.clone()));
    // Pool is 10^9 units per resource: show sites holding at least 0.1% of the world.
    let shown = deposits
        .iter()
        .take_while(|d| d.quantity >= 1_000_000)
        .take(10 + 4 * usize::from(tier))
        .count()
        .max(deposits.len().min(2));
    for (i, d) in deposits.into_iter().take(shown).enumerate() {
        let kind = Kind::Geological(d.resource_type);
        let g = camera::ground_projection_for(w, viewed, crate::earth::geo(d.position));
        let centre = land.nearest(Vec2::new(g.x, g.z), d.province, 0.2);
        let s = 50_000 + i as u32 * 131;
        let yaw = hash(s, 4, 4) * TAU;
        // Share of the world pool, in thousandths, decides cluster size.
        let size = (d.quantity / 1_000_000).clamp(1, 400) as f32;
        match d.resource_type {
            ResourceType::CrudeOil | ResourceType::NaturalGas => {
                let tanks = (2. + size.sqrt() * 0.8).min(12.) as u32;
                for k in 0..tanks {
                    if let Some(at) =
                        l.spot(d.province, centre, 0.35 + 0.03 * tanks as f32, 0.05, s + k)
                    {
                        l.put("industrial/detail-tank-large", at, yaw, 0.042, kind);
                    }
                }
                for k in 0..(1 + tanks / 3) {
                    if let Some(at) = l.spot(d.province, centre, 0.6, 0.03, s + 100 + k) {
                        l.put("industrial/chimney-small", at, yaw, 0.05, kind);
                    }
                }
                if tier >= 2
                    && let Some(at) = l.spot(d.province, centre, 0.4, 0.08, s + 200)
                {
                    l.put("industrial/building-n", at, yaw, 0.08, kind);
                    l.put(
                        "train/train-carriage-tank",
                        at + Vec2::from_angle(yaw) * 0.09,
                        yaw,
                        0.04,
                        kind,
                    );
                }
                // A pipeline towards the nearest large town.
                if let Some(t) = land
                    .towns
                    .iter()
                    .filter(|t| t.owner == viewed && !t.village)
                    .min_by(|a, b| {
                        a.centre
                            .distance(centre)
                            .total_cmp(&b.centre.distance(centre))
                    })
                    && t.centre.distance(centre) < 3.
                {
                    l.slab(centre, t.centre, 0.008, 0.006, [196, 196, 188]);
                }
            }
            _ => {
                let piles = (2. + size.sqrt() * 0.4).min(6.) as u32;
                let dark = matches!(d.resource_type, ResourceType::Coal);
                if let Some(at) = l.spot(d.province, centre, 0.4, 0.1, s) {
                    l.slab(
                        at - Vec2::from_angle(yaw) * 0.07,
                        at + Vec2::from_angle(yaw) * 0.07,
                        0.12,
                        0.0,
                        if dark { [70, 66, 60] } else { [168, 132, 96] },
                    );
                    for k in 0..piles {
                        let q = at + Vec2::from_angle(yaw + k as f32 * 1.3) * 0.05;
                        l.put("k:rock", q, yaw + k as f32, 0.04 + 0.006 * k as f32, kind);
                    }
                    l.put(
                        "car/tractor-shovel",
                        at + Vec2::from_angle(yaw + 2.) * 0.09,
                        yaw,
                        0.03,
                        kind,
                    );
                    l.put(
                        "car/truck-flat",
                        at + Vec2::from_angle(yaw - 2.) * 0.1,
                        yaw,
                        0.03,
                        kind,
                    );
                    if tier >= 1 {
                        let q = at + Vec2::from_angle(yaw + 3.) * 0.12;
                        l.put("industrial/building-s", q, yaw, 0.065, kind);
                    }
                }
            }
        }
    }
    // --- ports ---------------------------------------------------------------------
    // Rail heads at the back of each container yard, joined to the network below.
    let mut harbours: Vec<Vec2> = Vec::new();
    for t in land
        .towns
        .iter()
        .filter(|t| t.owner == viewed && !t.village && t.people >= 400_000)
    {
        // The harbour takes the nearest stretch of real sea coast with open ground
        // behind it, so the yard never spills into the town's streets.
        let open = |q: Vec2| {
            land.land_at(q) == Some(t.province) && !land.wet(q) && !crate::towns::built(land, q)
        };
        let Some((shore, along, inland)) = land
            .shores_near(t.centre, t.reach() * 2.5 + 0.6)
            .into_iter()
            .filter_map(|(shore, along)| {
                let normal = along.perp();
                let inland = if land.land_at(shore + normal * 0.06).is_some() {
                    normal
                } else {
                    -normal
                };
                let sea_ok = [0.12, 0.3, 0.5]
                    .into_iter()
                    .all(|d| land.open_sea(shore - inland * d));
                let ground_ok = [0.12, 0.22, 0.32].into_iter().all(|d| {
                    [-0.15, 0., 0.15]
                        .into_iter()
                        .all(|x| open(shore + inland * d + along * x))
                });
                (sea_ok && ground_ok).then_some((shore, along, inland))
            })
            .next()
        else {
            continue;
        };
        // Ship models run along +Z; this yaw lines them up with the shore.
        let yaw = along.x.atan2(along.y);
        let sea = -inland;
        let s = 90_000 + u32::from(t.province.0) * 17;
        let kind = Kind::Port;
        let roll = |n: u32| hash(s, n, 3);
        let berths = (1
            + usize::from(tier >= 2)
            + usize::from(t.people >= 3_000_000)
            + usize::from(t.people >= 10_000_000))
        .min(4);
        let half = 0.16 * berths as f32 + 0.05;
        // Concrete apron with a dark fender edge at the water.
        let quay = shore + inland * 0.05;
        l.slab(
            quay - along * half,
            quay + along * half,
            0.1,
            0.006,
            [168, 166, 158],
        );
        l.slab(
            shore - along * half,
            shore + along * half,
            0.012,
            0.008,
            [72, 74, 78],
        );
        for b in 0..berths {
            let x = (b as f32 - (berths as f32 - 1.) * 0.5) * 0.32;
            let ship = [
                "watercraft/ship-cargo-a",
                "watercraft/ship-cargo-b",
                "watercraft/ship-cargo-c",
            ][(roll(b as u32) * 3.) as usize % 3];
            let berth = shore + sea * 0.055 + along * x;
            if land.open_sea(berth) {
                l.put_lift(ship, berth, yaw, 0.024, kind, -0.004);
            }
            // Two ship-to-shore gantry cranes per berth, booms out over the hull.
            for c in [-0.06, 0.06] {
                let foot = quay + along * (x + c);
                let back = foot + inland * 0.025;
                let front = foot + sea * 0.025;
                for leg in [back, front] {
                    l.beam(leg, leg + along * 0.006, 0.006, 0., 0.07, [214, 98, 44]);
                }
                l.beam(
                    back + inland * 0.02,
                    front + sea * 0.075,
                    0.008,
                    0.066,
                    0.075,
                    [214, 98, 44],
                );
                l.beam(
                    foot,
                    foot + along * 0.014,
                    0.016,
                    0.075,
                    0.083,
                    [70, 72, 76],
                );
            }
        }
        // Break-bulk cargo piles on the apron between the berths' crane pairs.
        for b in 0..=berths {
            let x = (b as f32 - berths as f32 * 0.5) * 0.32;
            let q = quay + along * x + inland * 0.015;
            if land.land_at(q) == Some(t.province) && !land.wet(q) {
                let pile = ["watercraft/cargo-pile-a", "watercraft/cargo-pile-b"][b % 2];
                l.put_lift(pile, q, yaw, 0.022, kind, 0.004);
            }
        }
        // Container yard behind the apron: rows of stacks with truck lanes between.
        let yard = shore + inland * 0.13;
        let rows = 3 + usize::from(tier >= 2) * 2 + usize::from(t.people >= 3_000_000) * 2;
        // Blocks of eight stacks, a lane every block: dense yards, not scattered boxes.
        let cols = ((half * 2. - 0.06) / 0.066) as i32;
        let cont = [
            "industrial/shipping-container-a",
            "industrial/shipping-container-b",
            "industrial/shipping-container-c",
        ];
        // Paved yard under the stacks.
        let depth = rows as f32 * 0.034 + (rows / 2) as f32 * 0.02 + 0.03;
        let mid = yard + inland * (depth * 0.5 - 0.02);
        l.slab(
            mid - along * half,
            mid + along * half,
            depth,
            0.004,
            [146, 144, 138],
        );
        for r in 0..rows {
            let row = yard + inland * (r as f32 * 0.034 + (r / 2) as f32 * 0.02);
            for c in 0..cols {
                let gap = (c / 5) as f32 * 0.03;
                let q = row + along * ((c as f32 - (cols - 1) as f32 * 0.5) * 0.066 + gap - 0.03);
                if !open(q) || !l.free(q, 0.014) {
                    continue;
                }
                l.claim(q, 0.014);
                let n = (r * 31 + c as usize * 7) as u32;
                let tall = 1 + (roll(n + 40) * 3.) as usize;
                for k in 0..tall {
                    l.put_lift(
                        cont[(roll(n + k as u32) * 3.) as usize % 3],
                        q,
                        yaw,
                        // The container glTF carries a 0.27 node scale: 0.074 here is
                        // a 0.061-long box, about a third of a building's width.
                        0.074,
                        kind,
                        k as f32 * 0.0258,
                    );
                }
            }
        }
        // Trucks on the yard lanes, warehouses and a tank farm behind.
        for k in 0..(2 + rows) {
            let q = yard
                + inland * ((k % rows) as f32 * 0.034 + 0.017)
                + along * ((roll(70 + k as u32) - 0.5) * half * 1.6);
            if open(q) {
                l.put("car/truck", q, yaw, 0.011, kind);
            }
        }
        let back = yard + inland * (depth + 0.05);
        for (k, key) in [
            "industrial/building-o",
            "industrial/building-q",
            "industrial/building-r",
        ]
        .into_iter()
        .take(1 + berths.min(2))
        .enumerate()
        {
            let q = back + along * ((k as f32 - 1.) * 0.14);
            if land.land_at(q) == Some(t.province) && !land.wet(q) && l.free(q, 0.05) {
                l.claim(q, 0.05);
                l.put(key, q, yaw, 0.06, kind);
            }
        }
        harbours.push(back + inland * 0.08);
        // A tug off the berths and channel buoys further out.
        let tug = shore + sea * 0.16 + along * (half * 0.6);
        if land.open_sea(tug) {
            l.put_lift("watercraft/boat-tug-a", tug, yaw + 0.6, 0.012, kind, -0.003);
        }
        // The fishing fleet moors past the far end of the quay.
        for k in 0..(2 + berths) {
            let q = shore + sea * (0.05 + (k % 2) as f32 * 0.035)
                - along * (half + 0.05 + (k / 2) as f32 * 0.05);
            if land.open_sea(q) {
                let turn = (roll(150 + k as u32) - 0.5) * 0.5;
                l.put_lift(
                    "watercraft/boat-fishing-small",
                    q,
                    yaw + turn,
                    0.011,
                    kind,
                    -0.002,
                );
            }
        }
        // The capital keeps a museum sailing ship by the quay.
        if t.capital {
            let q = shore + sea * 0.06 + along * (half + 0.13);
            if land.open_sea(q) {
                l.put_lift("watercraft/ship-large", q, yaw, 0.0085, kind, -0.003);
            }
        }
        for k in 0..3 {
            let q = shore + sea * (0.3 + k as f32 * 0.12) + along * (half + 0.06);
            if land.open_sea(q) {
                l.put_lift("watercraft/buoy", q, 0., 0.008, kind, -0.002);
            }
        }
    }
    // --- freight rail and distribution depots ---------------------------------------
    rail(&mut l, land, viewed, tier, &harbours);
    // --- military installations ----------------------------------------------------
    let posture = statecraft_sim::development::profile(&w.countries[viewed.0 as usize].name)
        .map_or(0, |p| p.military);
    if posture > 0 {
        let capital = land.towns.iter().find(|t| t.owner == viewed && t.capital);
        let mut sites: Vec<(ProvinceId, Vec2)> = Vec::new();
        if let Some(c) = capital {
            sites.push((
                c.province,
                c.centre + Vec2::from_angle(2.4) * (c.reach() + 0.7),
            ));
        }
        // Frontier positions: national border midpoints, pulled inside our territory.
        let mut frontier: Vec<(ProvinceId, Vec2)> = land
            .borders
            .iter()
            .filter(|b| b.national)
            .filter_map(|b| {
                let mid = (b.a + b.b) * 0.5;
                let n = (b.b - b.a).normalize_or_zero().perp();
                [mid + n * 0.45, mid - n * 0.45]
                    .into_iter()
                    .find(|q| land.belongs(*q, viewed))
                    .and_then(|q| land.land_at(q).map(|p| (p, q)))
            })
            .collect();
        frontier.sort_by(|a, b| {
            (a.1.x, a.1.y)
                .partial_cmp(&(b.1.x, b.1.y))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let bases = [0, 1, 3, 6][usize::from(posture.min(3))];
        let step = (frontier.len() / bases.max(1)).max(1);
        sites.extend(
            frontier
                .iter()
                .step_by(step)
                .take(bases.saturating_sub(1))
                .copied(),
        );
        let olive = [108, 112, 84];
        for (i, (province, at)) in sites.iter().enumerate() {
            let s = 70_000 + i as u32 * 97;
            let yaw = (hash(s, 1, 1) * 4.).floor() * TAU / 4.;
            let kind = Kind::Military(Installation::Base);
            let Some(c) = l.spot(*province, *at, 0.5, 0.2, s) else {
                continue;
            };
            let (dx, dz) = (Vec2::from_angle(yaw), Vec2::from_angle(yaw).perp());
            l.slab(c - dx * 0.17, c + dx * 0.17, 0.26, 0.002, olive);
            // Perimeter fence.
            for k in 0..8 {
                let along = (k as f32 - 3.5) * 0.042;
                for side in [-1., 1.] {
                    l.put(
                        "suburban/fence-2x3",
                        c + dx * along + dz * side * 0.13,
                        yaw,
                        0.03,
                        kind,
                    );
                }
            }
            l.put("industrial/building-j", c - dx * 0.08, yaw, 0.07, kind);
            l.put(
                "industrial/building-s",
                c + dx * 0.08 + dz * 0.04,
                yaw,
                0.055,
                kind,
            );
            for k in 0..3 {
                let q = c + dx * (0.04 * k as f32) - dz * 0.06;
                l.put(
                    if k == 1 { "car/suv" } else { "car/truck-flat" },
                    q,
                    yaw,
                    0.026,
                    kind,
                );
            }
        }
        // Airfields on open level ground away from the capital.
        let airfields = usize::from(posture.saturating_sub(1));
        for (i, p) in owned.iter().enumerate().take(airfields * 7).step_by(7) {
            let s = 80_000 + i as u32 * 53;
            let kind = Kind::Military(Installation::Airfield);
            let yaw = hash(s, 2, 2) * TAU;
            let dx = Vec2::from_angle(yaw);
            if let Some(c) = l.spot(p.id, anchor(p), 1.4, 0.38, s) {
                l.slab(c - dx * 0.34, c + dx * 0.34, 0.05, 0.002, [64, 66, 70]);
                l.slab(
                    c - dx * 0.1 + dx.perp() * 0.09,
                    c + dx * 0.1 + dx.perp() * 0.09,
                    0.08,
                    0.002,
                    [92, 94, 96],
                );
                for k in 0..2 {
                    let q = c + dx.perp() * 0.15 + dx * (k as f32 - 0.5) * 0.12;
                    l.put("industrial/building-j", q, yaw, 0.065, kind);
                }
            }
        }
        // A naval yard at the largest coastal town for navies of some size.
        if posture >= 2
            && let Some(t) = land
                .towns
                .iter()
                .filter(|t| t.owner == viewed && !t.village)
                .filter(|t| land.shore_near(t.centre, t.reach() * 3.).is_some())
                .max_by_key(|t| t.people)
            && let Some((shore, along)) = land.shore_near(t.centre, t.reach() * 3.)
        {
            let kind = Kind::Military(Installation::NavalYard);
            let normal = along.perp();
            let sea = if land.open_sea(shore + normal * 0.1) {
                normal
            } else {
                -normal
            };
            let q = shore + along * 0.3;
            // Concrete finger piers with a patrol craft moored at each.
            for k in 0..2 {
                let pier = q + along * k as f32 * 0.09;
                if !land.open_sea(pier + sea * 0.12) {
                    continue;
                }
                l.slab(pier, pier + sea * 0.16, 0.025, 0.006, [120, 122, 124]);
                l.put_lift(
                    "watercraft/boat-tug-b",
                    pier + sea * 0.1 + along * 0.03,
                    sea.x.atan2(sea.y),
                    0.012,
                    kind,
                    -0.003,
                );
            }
            if land.land_at(q - sea * 0.1).is_some() {
                l.put(
                    "industrial/building-s",
                    q - sea * 0.1,
                    along.to_angle(),
                    0.06,
                    kind,
                );
            }
        }
        // Bunker lines along part of the frontier for the heaviest postures.
        if posture >= 2 {
            let lines = if posture >= 3 { 12 } else { 4 };
            let stride = (frontier.len() / lines).max(1);
            for (_, q) in frontier.iter().skip(stride / 2).step_by(stride).take(lines) {
                for k in 0..3 {
                    let b = *q + Vec2::new(k as f32 * 0.05, (k % 2) as f32 * 0.03);
                    if land.belongs(b, viewed) && !land.wet(b) && l.free(b, 0.02) {
                        l.claim(b, 0.02);
                        l.slab(
                            b - Vec2::X * 0.012,
                            b + Vec2::X * 0.012,
                            0.022,
                            0.014,
                            [128, 126, 118],
                        );
                    }
                }
            }
        }
    }
    l.cells
}

#[derive(Component)]
pub struct PropCell((i32, i32));
#[derive(Resource, Default)]
pub struct Props {
    key: Option<(Option<CountryId>, u64, usize)>,
    pub cells: BTreeMap<(i32, i32), Cell>,
    live: BTreeMap<(i32, i32), bool>,
    material: Option<Handle<StandardMaterial>>,
}

/// Regenerates props when the framed nation or its scene changes, then keeps only the
/// cells near the camera alive. Small props appear at district zoom; factories, tanks
/// and runways stay a little further out.
#[allow(clippy::too_many_arguments)]
pub fn stream(
    mut commands: Commands,
    game: Res<Game>,
    rig: Res<camera::Rig>,
    land: Option<Res<Land>>,
    models: Res<Models>,
    kit: Res<Kit>,
    mut props: ResMut<Props>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cells: Query<(Entity, &PropCell)>,
) {
    let Some(land) = land else { return };
    let key = (land.viewed, game.scene_revision, land.towns.len());
    if props.key != Some(key) {
        for (entity, _) in &cells {
            commands.entity(entity).despawn();
        }
        props.live.clear();
        let started = std::time::Instant::now();
        props.cells = generate(&game.sim.world, &land);
        info!(
            ms = started.elapsed().as_millis() as u64,
            props = props.cells.values().map(|c| c.props.len()).sum::<usize>(),
            slabs = props.cells.values().map(|c| c.slabs.len()).sum::<usize>(),
            "ground: props built"
        );
        props.key = Some(key);
    }
    let material = props
        .material
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                unlit: true,
                ..default()
            })
        })
        .clone();
    let target = Vec2::new(rig.target.x, rig.target.z);
    let visible = game.detail && rig.shown <= 10.;
    let mut wanted: BTreeMap<(i32, i32), bool> = BTreeMap::new();
    if visible {
        let near = rig.shown <= 6.;
        let reach = rig.shown * 1.5 + CELL;
        for &c in props.cells.keys() {
            let centre = (Vec2::new(c.0 as f32, c.1 as f32) + 0.5) * CELL;
            if centre.distance(target) < reach {
                wanted.insert(c, near);
            }
        }
    }
    let stale: BTreeSet<(i32, i32)> = props
        .live
        .iter()
        .filter(|(c, near)| wanted.get(*c) != Some(*near))
        .map(|(c, _)| *c)
        .collect();
    for (entity, cell) in &cells {
        if stale.contains(&cell.0) {
            commands.entity(entity).despawn();
        }
    }
    for c in &stale {
        props.live.remove(c);
    }
    // Spawn a bounded number of cells per frame so zooming never stalls a frame.
    let mut budget = 6;
    for (&c, &near) in &wanted {
        if props.live.contains_key(&c) || budget == 0 {
            continue;
        }
        budget -= 1;
        let cell = &props.cells[&c];
        let mut batch = Batch::default();
        for s in &cell.slabs {
            let color = Color::srgb_u8(s.color[0], s.color[1], s.color[2]);
            let side = Color::srgb_u8(
                (s.color[0] as f32 * 0.8) as u8,
                (s.color[1] as f32 * 0.8) as u8,
                (s.color[2] as f32 * 0.8) as u8,
            );
            batch.cuboid(s.a, s.b, s.width, s.bottom, s.top, color, side);
        }
        let mesh = (!cell.slabs.is_empty()).then(|| meshes.add(batch.mesh()));
        commands
            .spawn((Transform::default(), Visibility::default(), PropCell(c)))
            .with_children(|root| {
                if let Some(mesh) = mesh {
                    root.spawn((Mesh3d(mesh), MeshMaterial3d(material.clone())));
                }
                // Bases read as a whole compound, so their vehicles stay with them.
                for p in cell
                    .props
                    .iter()
                    .filter(|p| near || p.big || matches!(p.kind, Kind::Military(_)))
                {
                    let transform = Transform::from_xyz(p.at.x, p.y, p.at.y)
                        .with_rotation(Quat::from_rotation_y(p.yaw))
                        .with_scale(Vec3::splat(p.scale));
                    match p.key.strip_prefix("k:") {
                        Some(k) => models.get(k).spawn(root, transform),
                        None => kit.get(p.key).spawn(root, transform),
                    }
                }
            });
        props.live.insert(c, near);
    }
}

/// Road-to-rail distribution depots on the edge of the larger cities, joined with the
/// harbours by a spanning tree of freight lines. Denser and longer in richer countries.
/// Scale of the Kenney train kit on the Ground map, and one straight track piece's length.
const RAIL: f32 = 0.014;
const TRACK: f32 = 4. * RAIL;
fn rail(l: &mut Layout, land: &Land, viewed: CountryId, tier: u8, harbours: &[Vec2]) {
    let mut cities: Vec<_> = land
        .towns
        .iter()
        .filter(|t| t.owner == viewed && !t.village && t.people >= 250_000)
        .collect();
    cities.sort_by_key(|t| (std::cmp::Reverse(t.people), t.province.0));
    cities.truncate([2, 3, 5, 8, 10][usize::from(tier.min(4))]);
    let open = |q: Vec2| {
        land.belongs(q, viewed)
            && !land.wet(q)
            && !land.open_sea(q)
            && !crate::towns::built(land, q)
    };
    let mut nodes: Vec<Vec2> = harbours.to_vec();
    let kind = Kind::Rail;
    for (i, t) in cities.iter().enumerate() {
        let s = 120_000 + u32::from(t.province.0) * 13;
        let start = hash(s, 1, 1) * TAU;
        let Some(depot) = (0..16)
            .map(|k| t.centre + Vec2::from_angle(start + k as f32 * TAU / 16.) * (t.reach() + 0.2))
            .find(|q| {
                open(*q) && open(*q + Vec2::X * 0.1) && open(*q - Vec2::X * 0.1) && l.free(*q, 0.1)
            })
        else {
            continue;
        };
        l.claim(depot, 0.1);
        // Warehouses on a paved apron, a truck court facing town, a siding behind.
        let out = (depot - t.centre).normalize_or(Vec2::X);
        let side = out.perp();
        let yaw = side.x.atan2(side.y);
        l.slab(
            depot - side * 0.12,
            depot + side * 0.12,
            0.13,
            0.004,
            [150, 148, 142],
        );
        for k in 0..(2 + usize::from(tier >= 2)) {
            let q = depot + side * ((k as f32 - 1.) * 0.075);
            let key = [
                "industrial/building-e",
                "industrial/building-g",
                "industrial/building-f",
            ][k % 3];
            l.put(key, q, yaw, 0.04, kind);
        }
        for k in 0..3 {
            let q = depot - out * 0.045 + side * ((k as f32 - 1.) * 0.05);
            l.put(
                "car/truck",
                q,
                yaw + std::f32::consts::FRAC_PI_2,
                0.011,
                kind,
            );
        }
        // Access road from the town's edge to the truck court.
        l.slab(
            t.centre + out * t.reach() * 0.9,
            depot - out * 0.06,
            0.02,
            0.003,
            [92, 95, 100],
        );
        let siding = depot + out * 0.07;
        // A siding along the warehouses with a shunting engine and two wagons.
        let rail_yaw = side.x.atan2(side.y);
        for k in -2..2 {
            l.put_lift(
                "train/railroad-straight",
                siding + side * (k as f32 * TRACK),
                rail_yaw,
                RAIL,
                kind,
                0.003,
            );
        }
        l.put_lift(
            "train/train-locomotive-a",
            siding - side * 0.05,
            rail_yaw,
            RAIL,
            kind,
            0.004,
        );
        for (k, wagon) in ["train/train-carriage-coal", "train/train-carriage-dirt"]
            .into_iter()
            .enumerate()
        {
            l.put_lift(
                wagon,
                siding + side * (k as f32 * 0.039),
                rail_yaw,
                RAIL,
                kind,
                0.004,
            );
        }
        // Crates and cones round the truck court.
        for k in 0..3 {
            let q = depot - out * 0.075 + side * ((k as f32 - 1.) * 0.06 + 0.03);
            l.put(
                if k == 1 { "car/cone" } else { "car/box" },
                q,
                yaw,
                0.012,
                kind,
            );
        }
        // Megacities keep a metro depot: two parked subway sets on their own sidings.
        if t.people >= 5_000_000 {
            for (row, offset) in [0.045_f32, 0.07].into_iter().enumerate() {
                let base = siding + out * offset;
                for k in -2..2 {
                    l.put_lift(
                        "train/railroad-straight",
                        base + side * (k as f32 * TRACK),
                        rail_yaw,
                        RAIL,
                        kind,
                        0.003,
                    );
                }
                for (c, car) in [
                    "train/train-electric-subway-a",
                    "train/train-electric-subway-b",
                    "train/train-electric-subway-b",
                    "train/train-electric-subway-c",
                ]
                .into_iter()
                .enumerate()
                {
                    let q = base + side * ((c as f32 - 1.5) * 0.037 + row as f32 * 0.01);
                    l.put_lift(car, q, rail_yaw, RAIL, kind, 0.004);
                }
            }
        }
        nodes.push(siding);
        let _ = i;
    }
    if nodes.len() < 2 {
        return;
    }
    // Prim's spanning tree; a line may only cross the viewed country's dry land.
    let dry = |a: Vec2, b: Vec2| {
        let n = (a.distance(b) / 0.1).ceil().max(1.) as usize;
        (0..=n).all(|k| {
            let q = a.lerp(b, k as f32 / n as f32);
            land.belongs(q, viewed) && !land.open_sea(q)
        })
    };
    let mut joined = vec![false; nodes.len()];
    joined[0] = true;
    let mut lines = Vec::new();
    loop {
        let mut best: Option<(f32, usize, usize)> = None;
        for i in (0..nodes.len()).filter(|i| joined[*i]) {
            for j in (0..nodes.len()).filter(|j| !joined[*j]) {
                let d = nodes[i].distance(nodes[j]);
                if d < 9. && best.is_none_or(|b| d < b.0) && dry(nodes[i], nodes[j]) {
                    best = Some((d, i, j));
                }
            }
        }
        let Some((_, i, j)) = best else {
            // A disconnected node starts its own network.
            match joined.iter().position(|j| !*j) {
                Some(k) => {
                    joined[k] = true;
                    continue;
                }
                None => break,
            }
        };
        joined[j] = true;
        lines.push((nodes[i], nodes[j]));
    }
    info!(
        harbours = harbours.len(),
        depots = nodes.len() - harbours.len(),
        lines = lines.len(),
        first_harbour = ?harbours.first(),
        first_depot = ?nodes.get(harbours.len()),
        first_line = ?lines.first(),
        "ground: freight rail laid"
    );
    for (n, (a, b)) in lines.into_iter().enumerate() {
        // A gentle curve, sampled in short pieces so the track follows the terrain.
        let bend = (b - a).perp() * (hash(n as u32, 7, 9) - 0.5) * 0.16;
        let at = |t: f32| a.lerp(b, t) + bend * 4. * t * (1. - t);
        // Kenney track pieces are 4 units long: 0.056 at the trains' 0.014 scale.
        let pieces = (a.distance(b) / TRACK).ceil().max(2.) as usize;
        for k in 0..pieces {
            let (p, q) = (
                at(k as f32 / pieces as f32),
                at((k + 1) as f32 / pieces as f32),
            );
            let mid = (p + q) * 0.5;
            if crate::towns::built(land, mid) || land.open_sea(mid) {
                continue;
            }
            l.slab(p, q, 0.03, 0.002, [118, 104, 88]);
            let d = q - p;
            // The piece runs from its origin along +Z; stretch it to close curve gaps.
            l.put_lift(
                "train/railroad-straight",
                p,
                d.x.atan2(d.y),
                RAIL * d.length() / TRACK,
                Kind::Rail,
                0.003,
            );
        }
        // Rolling stock follows the curve: each car sits at its own point on the line.
        let length = a.distance(b).max(0.01);
        let consist = |l: &mut Layout, t0: f32, cars: &[&'static str]| {
            for (c, key) in cars.iter().enumerate() {
                let t = t0 - c as f32 * 0.039 / length;
                if !(0.02..=0.98).contains(&t) {
                    continue;
                }
                let q = at(t);
                if crate::towns::built(land, q) || !land.belongs(q, viewed) {
                    continue;
                }
                let d = at(t + 0.005) - at(t - 0.005);
                l.put_lift(key, q, d.x.atan2(d.y), RAIL, Kind::Rail, 0.004);
            }
        };
        let pick = |list: &[&'static str], k: usize| list[(n * 7 + k * 3) % list.len()];
        // A freight train: a diesel (steam where poor or on heritage lines) and wagons.
        let engines: &[&str] = if tier <= 1 || n % 4 == 3 {
            &[
                "train/train-locomotive-a",
                "train/train-locomotive-b",
                "train/train-locomotive-c",
            ]
        } else {
            &[
                "train/train-diesel-a",
                "train/train-diesel-b",
                "train/train-diesel-c",
            ]
        };
        const WAGONS: [&str; 12] = [
            "train/train-carriage-container-blue",
            "train/train-carriage-container-red",
            "train/train-carriage-container-green",
            "train/train-carriage-tank",
            "train/train-carriage-tank-large",
            "train/train-carriage-box",
            "train/train-carriage-lumber",
            "train/train-carriage-flatbed",
            "train/train-carriage-flatbed-wood",
            "train/train-carriage-wood",
            "train/train-carriage-coal",
            "train/train-carriage-dirt",
        ];
        let mut freight = vec![pick(engines, 0)];
        freight.extend((1..=4 + tier as usize).map(|k| pick(&WAGONS, k)));
        consist(l, 0.35 + hash(n as u32, 3, 9) * 0.3, &freight);
        // A passenger service on the same line, by income: high-speed sets in the
        // richest countries, double-deck and commuter electrics, then loco-hauled.
        let passenger: Vec<&'static str> = match tier {
            4.. if n % 2 == 0 => vec![
                "train/train-electric-bullet-a",
                "train/train-electric-bullet-b",
                "train/train-electric-bullet-b",
                "train/train-electric-bullet-b",
                "train/train-electric-bullet-c",
            ],
            4.. => vec![
                "train/train-electric-double-a",
                "train/train-electric-double-b",
                "train/train-electric-double-b",
                "train/train-electric-double-c",
            ],
            3 => vec![
                "train/train-electric-city-a",
                "train/train-electric-city-b",
                "train/train-electric-city-b",
                "train/train-electric-city-c",
            ],
            // Diesel multiple units: cab, middle car, cab.
            2 => vec![
                "train/train-diesel-box-a",
                "train/train-diesel-box-b",
                "train/train-diesel-box-c",
            ],
            _ => vec![
                "train/train-locomotive-passenger-a",
                "train/train-locomotive-passenger-b",
                "train/train-locomotive-passenger-b",
            ],
        };
        consist(l, 0.15 + hash(n as u32, 5, 9) * 0.1, &passenger);
    }
}

/// The prototype building family that stands in for an industry's model: farms,
/// mines and quarries, light works, heavy works and engineering works.
fn family(i: Industry) -> Industry {
    use statecraft_sim::{Source, Tier};
    match (i.source(), i.tier()) {
        (Source::Land, _) => Industry::Farm,
        (Source::Deposit(_) | Source::Quarry, _) => Industry::Mine,
        (_, Tier::Basic) => Industry::FoodWorks,
        (_, Tier::Industrial) => Industry::SteelWorks,
        _ => Industry::ToolWorks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn props_for(w: &World, name: &str) -> Vec<Prop> {
        let c = w.countries.iter().find(|c| c.name == name).unwrap().id;
        let land = Land::from_world_for(w, c);
        generate(w, &land)
            .into_values()
            .flat_map(|c| c.props)
            .collect()
    }
    fn count(props: &[Prop], f: impl Fn(&Prop) -> bool) -> usize {
        props.iter().filter(|p| f(p)).count()
    }
    #[test]
    fn installed_props_follow_simulated_capital_and_countries_differ() {
        let w = statecraft_sim::earth_world();
        let steel = |props: &[Prop]| {
            count(props, |p| {
                p.kind == Kind::Installed(Industry::SteelWorks) && STEEL.contains(&p.key)
            })
        };
        let rhenmark = props_for(&w, "Rhenmark");
        let id = w
            .countries
            .iter()
            .find(|c| c.name == "Rhenmark")
            .unwrap()
            .id;
        // Ground shows the focused province and its neighbours, not the whole nation.
        let land = Land::from_world_for(&w, id);
        let shown: usize = w
            .provinces
            .iter()
            .filter(|p| p.owner == id && land.try_anchor(p.id).is_some())
            .map(|p| usize::from(p.industries[Industry::SteelWorks.index()].min(SHOWN_LEVELS)))
            .sum();
        // One plant per shown level; a crowded province may drop a few it cannot fit.
        assert!(
            steel(&rhenmark) <= shown && steel(&rhenmark) * 10 >= shown * 7,
            "{} of {shown}",
            steel(&rhenmark)
        );
        let congo = props_for(&w, "Congo");
        assert_eq!(
            steel(&congo) as u32,
            w.provinces
                .iter()
                .filter(|p| p.owner.0 == 3)
                .map(|p| u32::from(p.industries[3].min(SHOWN_LEVELS)))
                .sum::<u32>()
                .min(steel(&congo) as u32)
        );
        assert_eq!(
            count(&congo, |p| matches!(
                p.kind,
                Kind::Installed(Industry::ToolWorks)
            )),
            0
        );
        let oil = |props: &[Prop]| {
            count(props, |p| {
                matches!(
                    p.kind,
                    Kind::Geological(ResourceType::CrudeOil | ResourceType::NaturalGas)
                ) && p.key == "industrial/detail-tank-large"
            })
        };
        let arabia = props_for(&w, "Arabia");
        assert!(
            oil(&arabia) > 3 * oil(&rhenmark).max(1),
            "Arabia {} vs {}",
            oil(&arabia),
            oil(&rhenmark)
        );
        let military = |props: &[Prop]| count(props, |p| matches!(p.kind, Kind::Military(_)));
        assert!(military(&arabia) > 0);
        // The led nation's own facilities are drawn elsewhere; an undeveloped player
        // nation starts with no decorative harbour, rail, mines or bases at all.
        let zanzibar = props_for(&w, "Zanzibar");
        assert_eq!(w.countries[w.player().0 as usize].name, "Zanzibar");
        assert!(zanzibar.is_empty(), "{} props", zanzibar.len());
        let again = props_for(&w, "Arabia");
        assert_eq!(
            arabia
                .iter()
                .map(|p| (p.key, p.at.to_array()))
                .collect::<Vec<_>>(),
            again
                .iter()
                .map(|p| (p.key, p.at.to_array()))
                .collect::<Vec<_>>()
        );
    }
}
