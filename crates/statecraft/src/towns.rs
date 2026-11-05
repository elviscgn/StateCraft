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
fn dry(land: &Land, p: Vec2) -> bool {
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
    pub centre: Vec2,
    pub dir: Vec2,
    pub half: f32,
    pub lots: Vec<Lot>,
    pub roads: Vec<RoadTile>,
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
        town.centre + q + Vec2::new((q.y * 3.).sin(), (q.x * 2.4).sin()) * 0.025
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
    let mut candidates = BTreeSet::new();
    for z in -r..=r {
        for x in -r..=r {
            // An irregular disc, not a square lattice: the edge wanders with the angle.
            let wander = 0.78 + 0.3 * hash(seed, ((z as f32).atan2(x as f32) * 2.2) as i32, 5);
            let inside = ((x * x + z * z) as f32) <= (r * r) as f32 * wander;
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
    for z in -r..=r {
        for x in -r..=r {
            let cell = IVec2::new(x, z);
            if road_cells.contains(&(x, z)) || !valid(cell) {
                continue;
            }
            if let Some(front) = STEPS
                .iter()
                .find(|d| roads.iter().any(|r| r.cell == cell + **d))
            {
                cells.push((x * x + z * z, cell, *front));
            }
        }
    }
    cells.sort_by_key(|(d, p, _)| (*d, p.y, p.x));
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
        if footprint
            .iter()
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
        let core = at.distance(town.centre) < CELL * 2.5;
        let model = if core && town.population >= 20_000 && town.development >= 8 {
            [
                "urban-building-skyscraper-a",
                "urban-building-skyscraper-c",
                "urban-building-n",
            ][i % 3]
        } else if core && town.population >= 2_000 {
            [
                "urban-building-d",
                "urban-building-f",
                "urban-building-h",
                "urban-building-j",
                "urban-building-l",
            ][i % 5]
        } else if core && i < 2 {
            ["shop-a", "shop-b"][i % 2]
        } else {
            [
                "house-a", "house-b", "house-c", "house-d", "house-e", "house-f", "house-g",
                "house-h", "house-i", "house-j", "house-k",
            ][(cell.x.unsigned_abs() as usize * 7
                + cell.y.unsigned_abs() as usize * 3
                + seed as usize)
                % 11]
        };
        lots.push(Lot {
            at,
            front,
            entrance,
            base,
            bottom,
            yaw: front.x.atan2(front.y),
            model,
            scale: if model.starts_with("urban-") {
                0.058
            } else {
                0.054 + hash(cell.x, cell.y, 31) * 0.014
            },
            park: (town.capital && at.distance(town.centre) < CELL * 1.7) || i > 4 && i % 19 == 0,
        });
    }
    District {
        centre: town.centre,
        dir,
        half: (r as f32 + 0.5) * CELL,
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
