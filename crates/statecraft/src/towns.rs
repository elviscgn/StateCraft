//! Town street plans, inter-town roads and bridges. Presentation only: none of this
//! creates population, capacity or freight; it draws where existing settlements sit.
use crate::{ground::Land, scatter::hash};
use bevy::prelude::*;

#[derive(Clone, Copy)]
pub struct Street {
    pub a: Vec2,
    pub b: Vec2,
}
#[derive(Clone, Copy)]
pub struct Bridge {
    pub at: Vec2,
    pub dir: Vec2,
    pub length: f32,
}
pub(crate) fn dry(land: &Land, p: Vec2) -> bool {
    land.land_at(p).is_some() && land.shore(p) > 0.06 && !land.wet(p)
}
fn segment_hit(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<Vec2> {
    let (r, s) = (b - a, d - c);
    let denom = r.perp_dot(s);
    if denom.abs() < 1e-9 {
        return None;
    }
    let t = (c - a).perp_dot(s) / denom;
    let u = (c - a).perp_dot(r) / denom;
    ((0. ..=1.).contains(&t) && (0. ..=1.).contains(&u)).then(|| a + r * t)
}
fn plan_bridges(land: &Land) -> Vec<Bridge> {
    let mut out: Vec<Bridge> = Vec::new();
    let mut check = |a: Vec2, b: Vec2| {
        for (c, d, w) in &land.water {
            if let Some(at) = segment_hit(a, b, *c, *d)
                && out.iter().all(|x| x.at.distance(at) > 0.18)
            {
                out.push(Bridge {
                    at,
                    dir: (b - a).normalize_or_zero(),
                    length: (w * 2. + 0.2).max(0.3),
                });
            }
        }
    };
    for road in &land.roads {
        for pair in road.windows(2) {
            check(pair[0], pair[1]);
        }
    }
    out
}
/// Fraction of a ring of probe points around `c` that is wet or off land.
fn spoilage(land: &Land, c: Vec2, reach: f32, owner: statecraft_sim::CountryId) -> f32 {
    let mut bad = 0;
    let mut total = 0;
    for ring in [0.4_f32, 0.8, 1.2] {
        for k in 0..12 {
            let a = k as f32 / 12. * std::f32::consts::TAU;
            let p = c + Vec2::new(a.cos(), a.sin()) * reach * ring;
            total += 1;
            if !dry(land, p) || !land.belongs(p, owner) {
                bad += 1;
            }
        }
    }
    bad as f32 / total as f32
}
/// Moves each settlement's drawn centre to the nearest place whose built-up area sits on
/// one dry bank, so rivers pass beside towns instead of cutting them in two.
fn relocate(land: &mut Land) {
    for i in 0..land.towns.len() {
        let t = land.towns[i];
        let reach = t.reach();
        let mut best = (spoilage(land, t.centre, reach, t.owner), 0., t.centre);
        for step in 1..=10 {
            let r = step as f32 * 0.14;
            for k in 0..16 {
                let a = k as f32 / 16. * std::f32::consts::TAU + step as f32 * 0.3;
                let c = t.centre + Vec2::new(a.cos(), a.sin()) * r;
                if land.land_at(c) != Some(t.province) || !dry(land, c) {
                    continue;
                }
                let score = spoilage(land, c, reach, t.owner) + r * 0.08;
                if score < best.0 + best.1 {
                    best = (spoilage(land, c, reach, t.owner), r * 0.08, c);
                }
            }
            if best.0 + best.1 < 0.04 {
                break;
            }
        }
        land.towns[i].centre = best.2;
    }
}
/// Chooses a road network that links settlements and bridges rivers. Called once per land.
pub fn plan(land: &mut Land) {
    relocate(land);
    land.roads = crate::surface::roads(land);
    land.districts = land.towns.iter().map(|t| district(land, t)).collect();
    land.streets = land
        .districts
        .iter()
        .flat_map(|d| {
            d.roads.iter().flat_map(move |r| {
                [Vec2::X, Vec2::Y].into_iter().filter_map(move |step| {
                    let neighbour = r.cell + step.as_ivec2();
                    d.roads
                        .iter()
                        .find(|q| q.cell == neighbour)
                        .map(|q| Street { a: r.at, b: q.at })
                })
            })
        })
        .collect();
    land.bridges = plan_bridges(land);
}

/// A road socket grid: one shared metre-like scale for pavements, plots and houses.
pub const CELL: f32 = 0.11;
pub fn radius(count: usize) -> i32 {
    (((count as f32 / 0.44).sqrt() - 1.) * 0.5)
        .ceil()
        .clamp(3., 12.) as i32
}
#[derive(Clone)]
pub struct Lot {
    /// Roof colour variant for houses, see `roof`.
    pub roof: u8,
    pub at: Vec2,
    pub front: Vec2,
    pub yaw: f32,
    pub model: &'static str,
    pub scale: f32,
    pub park: bool,
    pub entrance: Vec2,
    pub base: f32,
    pub bottom: f32,
}
#[derive(Clone)]
pub struct RoadTile {
    pub cell: IVec2,
    pub at: Vec2,
}
#[derive(Clone)]
pub struct District {
    /// One built-up slab per street block, drawn in place of buildings beyond close range.
    pub blocks: Vec<Block>,
    pub centre: Vec2,
    /// The street grid's main axis (unit length); its perpendicular is the cross axis.
    pub dir: Vec2,
    pub half: f32,
    pub lots: Vec<Lot>,
    pub roads: Vec<RoadTile>,
}
/// The gentle bend applied to every street grid, so plans are not ruler-straight.
fn bend(q: Vec2) -> Vec2 {
    Vec2::new((q.y * 3.).sin(), (q.x * 2.4).sin()) * 0.025
}
impl District {
    /// Ground position of fractional grid coordinates (`RoadTile::cell` units).
    pub fn world(&self, g: Vec2) -> Vec2 {
        let q = (self.dir * g.x + self.dir.perp() * g.y) * CELL;
        self.centre + q + bend(q)
    }
    /// Fractional grid coordinates of a ground point: the inverse of `world`.
    pub fn grid(&self, p: Vec2) -> Vec2 {
        grid_of(self.centre, self.dir, p)
    }
}
/// Grid coordinates of `p` for a plan centred at `centre` with main axis `dir`.
pub fn grid_of(centre: Vec2, dir: Vec2, p: Vec2) -> Vec2 {
    // The bend is a small contraction, so a few fixed-point steps converge.
    let mut q = p - centre;
    for _ in 0..3 {
        q = p - centre - bend(q);
    }
    Vec2::new(q.dot(dir), q.dot(dir.perp())) / CELL
}
/// A street block as seen from afar: the strip from `a` to `b`, `width` across.
#[derive(Clone)]
pub struct Block {
    pub a: Vec2,
    pub b: Vec2,
    pub width: f32,
    /// Share of lots holding mid- or high-rise buildings, 0 to 1.
    pub urban: f32,
    pub tall: bool,
}
/// High-rise towers. Kenney's untextured "low-detail" towers are left out: they
/// rendered as bare white boxes beside the textured colormap buildings.
const TOWERS: [&str; 5] = [
    "urban-building-skyscraper-a",
    "urban-building-skyscraper-c",
    "kit:commercial/building-skyscraper-b",
    "kit:commercial/building-skyscraper-d",
    "kit:commercial/building-skyscraper-e",
];
const MIDRISE: [&str; 11] = [
    "urban-building-d",
    "urban-building-f",
    "urban-building-h",
    "urban-building-j",
    "urban-building-l",
    "urban-building-n",
    "kit:commercial/building-e",
    "kit:commercial/building-g",
    "kit:commercial/building-i",
    "kit:commercial/building-k",
    "kit:commercial/building-m",
];
/// Small walk-up apartment and shop blocks: the dense fabric of poorer and drier cities.
const BLOCKS: [&str; 11] = [
    "shop-a",
    "shop-b",
    "shop-c",
    "urban-building-d",
    "urban-building-f",
    "urban-building-h",
    "urban-building-j",
    "kit:commercial/building-e",
    "kit:commercial/building-g",
    "kit:commercial/building-i",
    "kit:commercial/building-k",
];
/// Detached houses with gardens; roofs are recoloured per town (`roof`).
const HOUSES: [&str; 21] = [
    "kit:suburban/building-type-a",
    "kit:suburban/building-type-b",
    "kit:suburban/building-type-c",
    "kit:suburban/building-type-d",
    "kit:suburban/building-type-e",
    "kit:suburban/building-type-f",
    "kit:suburban/building-type-g",
    "kit:suburban/building-type-h",
    "kit:suburban/building-type-i",
    "kit:suburban/building-type-j",
    "kit:suburban/building-type-k",
    "kit:suburban/building-type-l",
    "kit:suburban/building-type-m",
    "kit:suburban/building-type-n",
    "kit:suburban/building-type-o",
    "kit:suburban/building-type-p",
    "kit:suburban/building-type-q",
    "kit:suburban/building-type-r",
    "kit:suburban/building-type-s",
    "kit:suburban/building-type-t",
    "kit:suburban/building-type-u",
];
/// Small plain houses for villages and modest suburbs.
const COTTAGES: [&str; 5] = [
    "kit:suburban/building-type-c",
    "kit:suburban/building-type-d",
    "kit:suburban/building-type-h",
    "kit:suburban/building-type-e",
    "kit:suburban/building-type-i",
];

/// Approximate hot and cold desert belts as (west, south, east, north) degree boxes:
/// Mesopotamia and Iran,
/// Sahara to Thar, Central Asia, Gobi, Kalahari and Namib, interior Australia, the
/// Atacama, and the North American south-west. Deliberately coarse; presentation only.
const DRY: [(f32, f32, f32, f32); 9] = [
    (-17., 15., 75., 32.),
    // Mesopotamia, the Levant interior and the Iranian plateau.
    (36., 28., 62., 37.5),
    (48., 35., 80., 47.),
    (90., 38., 112., 46.),
    (12., -30., 28., -18.),
    (115., -32., 145., -19.),
    (-75., -30., -68., -15.),
    (-117., 24., -103., 36.),
    (34., 12., 52., 15.),
];
pub fn arid(lon: f32, lat: f32) -> bool {
    DRY.iter()
        .any(|(w, s, e, n)| (*w..=*e).contains(&lon) && (*s..=*n).contains(&lat))
}
/// Roof colour for a house: 0 keeps Kenney's green, otherwise 1 + an index of
/// `kit::ROOFS` (terracotta, clay, slate, brown, sand). Mediterranean and subtropical
/// towns lean terracotta, northern towns slate and clay, poorer towns rust and grey.
pub fn roof(town: &crate::ground::Town, roll: f32) -> u8 {
    let palette: &[u8] = if town.tier <= 1 {
        &[4, 4, 3, 2, 1, 5]
    } else if town.lat.abs() < 40. {
        &[1, 1, 1, 2, 5, 4]
    } else if town.lat.abs() >= 47. {
        &[3, 3, 2, 2, 4, 0]
    } else {
        &[1, 2, 3, 4, 3, 0]
    };
    palette[((roll * palette.len() as f32) as usize).min(palette.len() - 1)]
}

/// Building for a lot at `d` (0 centre, 1 edge) of `town`, and its scale. Height and
/// density follow the town's real population and its country's development, so a
/// megacity, a provincial town and a farming village look different, and a rich
/// country's suburbs differ from a poor country's dense low blocks.
pub fn pick(
    town: &crate::ground::Town,
    d: f32,
    i: usize,
    cell: IVec2,
    seed: i32,
) -> (&'static str, f32) {
    let roll = hash(cell.x, cell.y, 41);
    let n = cell.x.unsigned_abs() as usize * 7 + cell.y.unsigned_abs() as usize * 3 + seed as usize;
    let (p, t) = (town.people, town.tier);
    let towers = if p >= 8_000_000 {
        0.34
    } else if p >= 3_000_000 && t >= 1 {
        0.26
    } else if (p >= 1_000_000 && t >= 2) || (p >= 600_000 && t >= 4) {
        0.18
    } else {
        0.
    };
    let midrise = if p >= 300_000 {
        0.58
    } else if p >= 60_000 {
        0.3
    } else {
        0.
    };
    if d < towers {
        return (TOWERS[n % TOWERS.len()], 0.058);
    }
    if d < midrise {
        // Poorer cities build lower and denser.
        return if t <= 1 && roll < 0.7 {
            (BLOCKS[n % BLOCKS.len()], 0.048)
        } else {
            (MIDRISE[n % MIDRISE.len()], 0.058)
        };
    }
    if !town.village && i < 2 && d < 0.3 {
        return (["shop-a", "shop-b"][i % 2], 0.054);
    }
    if town.arid {
        // Desert towns: flat roofs and walled compounds at every income level.
        return (BLOCKS[n % BLOCKS.len()], if t >= 3 { 0.048 } else { 0.042 });
    }
    match t {
        3.. => (HOUSES[n % HOUSES.len()], 0.054),
        2 if roll < 0.5 => (HOUSES[n % HOUSES.len()], 0.052),
        2 => (COTTAGES[n % COTTAGES.len()], 0.05),
        _ if roll < 0.45 && !town.village => (BLOCKS[n % BLOCKS.len()], 0.04),
        _ => (COTTAGES[n % COTTAGES.len()], 0.046),
    }
}
const STEPS: [IVec2; 4] = [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y];
fn district(land: &Land, town: &crate::ground::Town) -> District {
    use std::collections::{BTreeSet, VecDeque};
    let r = radius(if town.capital {
        (town.count * 3 / 2).clamp(36, 320)
    } else {
        town.count
    });
    let seed = i32::from(town.province.0);
    // Main streets follow the local contour; steep cross-slope lots are left open.
    let e = 0.16;
    let gradient = Vec2::new(
        land.height(town.centre + Vec2::X * e) - land.height(town.centre - Vec2::X * e),
        land.height(town.centre + Vec2::Y * e) - land.height(town.centre - Vec2::Y * e),
    );
    let angle = if gradient.length() > 0.015 {
        gradient.perp().to_angle()
    } else {
        hash(seed, 3, 1) * std::f32::consts::PI
    };
    let dir = Vec2::new(angle.cos(), angle.sin());
    let world = |p: IVec2| {
        let q = (dir * p.x as f32 + dir.perp() * p.y as f32) * CELL;
        town.centre + q + bend(q)
    };
    let valid = |p: IVec2| {
        let at = world(p);
        [
            Vec2::ZERO,
            Vec2::new(-0.5, -0.5),
            Vec2::new(0.5, -0.5),
            Vec2::new(0.5, 0.5),
            Vec2::new(-0.5, 0.5),
        ]
        .into_iter()
        .all(|q| {
            let p = at + (dir * q.x + dir.perp() * q.y) * CELL;
            dry(land, p) && land.belongs(p, town.owner)
        })
    };
    // Towns grow as a rotated rectangle of street blocks with a few corner blocks
    // missing, not a disc: from above they read as a planned grid, not a dot cloud.
    let aspect = 1. + 0.8 * hash(seed, 9, 2);
    let (rx, rz) = (
        r as f32 * 0.86 * aspect.sqrt(),
        r as f32 * 0.86 / aspect.sqrt(),
    );
    let span = rx.max(rz).ceil() as i32 + 1;
    let rect = |x: i32, z: i32| {
        let (fx, fz) = (x as f32 / rx, z as f32 / rz);
        let block = (x.div_euclid(3), z.div_euclid(3));
        let corner = fx.abs() > 0.62 && fz.abs() > 0.62;
        fx.abs() <= 1. && fz.abs() <= 1. && !(corner && hash(block.0 + seed * 31, block.1, 7) < 0.6)
    };
    let mut candidates = BTreeSet::new();
    for z in -span..=span {
        for x in -span..=span {
            let inside = rect(x, z);
            let grid = 3;
            if inside
                && (x % grid == 0 || z % grid == 0)
                && valid(IVec2::new(x, z))
                && STEPS.iter().all(|d| {
                    (land.height(world(IVec2::new(x, z) + *d))
                        - land.height(world(IVec2::new(x, z))))
                    .abs()
                        < CELL * 0.5
                })
            {
                candidates.insert((x, z));
            }
        }
    }
    // Keep a single connected street network, including on narrow islands and river banks.
    let mut road_cells = BTreeSet::new();
    if let Some(&(x, z)) = candidates.iter().min_by_key(|(x, z)| x * x + z * z) {
        let mut queue = VecDeque::from([(x, z)]);
        while let Some((x, z)) = queue.pop_front() {
            if !candidates.contains(&(x, z)) || !road_cells.insert((x, z)) {
                continue;
            }
            for d in STEPS {
                queue.push_back((x + d.x, z + d.y));
            }
        }
    }
    let mut roads = Vec::new();
    for &(x, z) in &road_cells {
        let cell = IVec2::new(x, z);
        let sockets = STEPS.iter().enumerate().fold(0, |m, (i, d)| {
            m | if road_cells.contains(&(x + d.x, z + d.y)) {
                1 << i
            } else {
                0
            }
        });
        if sockets == 0 {
            continue;
        }
        roads.push(RoadTile {
            cell,
            at: world(cell),
        });
    }
    let mut cells = Vec::new();
    for z in -span..=span {
        for x in -span..=span {
            let cell = IVec2::new(x, z);
            if road_cells.contains(&(x, z)) || !rect(x, z) || !valid(cell) {
                continue;
            }
            if let Some(front) = STEPS
                .iter()
                .find(|d| roads.iter().any(|r| r.cell == cell + **d))
            {
                // Fill outward in the rectangle's own proportions.
                let d = (x as f32 / rx).abs().max((z as f32 / rz).abs());
                cells.push(((d * 1000.) as i32, cell, *front));
            }
        }
    }
    cells.sort_by_key(|(d, p, _)| (*d, p.y, p.x));
    let mut block_lots: std::collections::BTreeMap<(i32, i32), (u8, u8, bool)> = Default::default();
    let mut lots = Vec::new();
    for (i, (_, cell, front)) in cells
        .into_iter()
        .take(if town.capital {
            (town.count * 3 / 2).clamp(36, 320)
        } else {
            town.count
        })
        .enumerate()
    {
        let entrance = world(cell + front);
        let front = (entrance - world(cell)).normalize_or_zero();
        let at =
            world(cell) + front * 0.022 + front.perp() * (hash(cell.x, cell.y, 17) - 0.5) * 0.014;
        let footprint = [
            Vec2::new(-0.038, -0.038),
            Vec2::new(-0.038, 0.038),
            Vec2::new(0.038, -0.038),
            Vec2::new(0.038, 0.038),
        ]
        .map(|q| at + front * q.x + front.perp() * q.y);
        // Corners and edge midpoints: a border can cut a plot between two corners.
        let edges = [
            Vec2::new(0., -0.038),
            Vec2::new(0., 0.038),
            Vec2::new(-0.038, 0.),
            Vec2::new(0.038, 0.),
        ]
        .map(|q| at + front * q.x + front.perp() * q.y);
        if footprint
            .iter()
            .chain(&edges)
            .any(|p| !dry(land, *p) || !land.belongs(*p, town.owner))
        {
            continue;
        }
        let base = footprint
            .iter()
            .map(|p| land.height(*p))
            .fold(f32::MIN, f32::max);
        let bottom = footprint
            .iter()
            .map(|p| land.height(*p))
            .fold(f32::MAX, f32::min);
        if base - bottom > 0.022 {
            continue;
        }
        let reach = (r as f32 + 0.5) * CELL;
        let (model, scale) = pick(town, at.distance(town.centre) / reach, i, cell, seed);
        let urban = model.starts_with("urban-")
            || model.starts_with("kit:commercial/")
            || model.starts_with("shop-");
        let entry = block_lots
            .entry((cell.x.div_euclid(3), cell.y.div_euclid(3)))
            .or_default();
        entry.0 += 1;
        entry.1 += u8::from(urban);
        entry.2 |= TOWERS.contains(&model);
        lots.push(Lot {
            roof: roof(town, hash(cell.x, cell.y, 47)),
            at,
            front,
            entrance,
            base,
            bottom,
            yaw: front.x.atan2(front.y),
            model,
            scale: scale + hash(cell.x, cell.y, 31) * 0.01 * f32::from(scale < 0.056),
            park: !town.village
                && ((town.capital && at.distance(town.centre) < CELL * 1.7)
                    || i > 4 && i % [41, 31, 23, 17, 13][usize::from(town.tier.min(4))] == 0),
        });
    }
    let worldf = |x: f32, z: f32| {
        let q = (dir * x + dir.perp() * z) * CELL;
        town.centre + q + bend(q)
    };
    let blocks = block_lots
        .into_iter()
        .filter(|(_, (n, _, _))| *n >= 2)
        .map(|((bx, bz), (n, urban, tall))| {
            // The block between street lines 3b and 3b + 3, inset for the streets.
            let (x0, z) = (bx as f32 * 3., bz as f32 * 3. + 1.5);
            Block {
                a: worldf(x0 + 0.18, z),
                b: worldf(x0 + 2.82, z),
                width: 2.64 * CELL,
                urban: f32::from(urban) / f32::from(n),
                tall,
            }
        })
        .collect();
    District {
        blocks,
        centre: town.centre,
        dir,
        half: (span as f32 + 0.5) * CELL,
        lots,
        roads,
    }
}
/// True where scenery (trees) should keep clear: town cores, streets, roads, bridges.
pub fn built(land: &Land, p: Vec2) -> bool {
    if land
        .towns
        .iter()
        .any(|t| p.distance(t.centre) < t.reach() * 1.12)
    {
        return true;
    }
    let near = |a: Vec2, b: Vec2, r: f32| {
        let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0., 1.);
        p.distance(a.lerp(b, t)) < r
    };
    land.roads
        .iter()
        .any(|r| r.windows(2).any(|w| near(w[0], w[1], 0.09)))
        || land.streets.iter().any(|s| near(s.a, s.b, 0.09))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lots_have_dry_level_foundations_and_paths_to_real_streets() {
        let mut world = statecraft_sim::earth_world();
        for name in ["Sahelia", "Congo", "Zanzibar"] {
            let id = world.countries.iter().find(|c| c.name == name).unwrap().id;
            world.lead(id).unwrap();
            let checksum = world.checksum();
            let land = Land::from_world(&world);
            let mut count = 0;
            for district in &land.districts {
                for lot in &district.lots {
                    count += 1;
                    assert!(dry(&land, lot.at));
                    assert!(lot.base >= lot.bottom);
                    assert!(lot.base - lot.bottom <= 0.022);
                    assert!(
                        district
                            .roads
                            .iter()
                            .any(|r| r.at.distance(lot.entrance) < 1e-5)
                    );
                    for q in [
                        Vec2::new(-0.038, -0.038),
                        Vec2::new(-0.038, 0.038),
                        Vec2::new(0.038, -0.038),
                        Vec2::new(0.038, 0.038),
                    ] {
                        let p = lot.at + lot.front * q.x + lot.front.perp() * q.y;
                        assert!(dry(&land, p));
                        assert!(land.height(p) <= lot.base + 1e-6);
                    }
                }
            }
            assert!(count > 20, "{name} lost its settlements");
            assert_eq!(checksum, world.checksum());
        }
    }
}
