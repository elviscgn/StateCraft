//! Town ground baked into the terrain texture: streets with pavements, packed
//! earth and paving between buildings, gardens, parks and the capital's plaza.
//!
//! Each district's street plan is a bent integer grid (`towns::District`), so a
//! ground point is mapped back to grid coordinates and coloured from the cells and
//! street segments around it. Painting the town into the lit terrain replaces the
//! separate grey pads and floating street ribbons that left every building on its
//! own slab of raw grass. Dead-end streets continue as dirt tracks that fade into
//! the countryside instead of stopping at a hard edge. Presentation only.
use crate::{
    ground::Land,
    scatter::noise,
    surface::{mix, smooth},
    towns::CELL,
};
use bevy::prelude::*;
use std::collections::HashMap;

/// World-space bucket size for finding the districts near a texel.
const BUCKET: f32 = 0.5;
/// Street asphalt half-width and pavement outer half-width, in grid cells.
const STREET: f32 = 0.2;
const PAVEMENT: f32 = 0.31;
/// Length of the fading track beyond a dead end, in grid cells.
const TRACK: f32 = 2.2;

#[derive(Clone, Copy, PartialEq)]
enum Use {
    Road,
    Paved,
    Garden,
    Park,
    Plaza,
}
struct Segment {
    a: Vec2,
    b: Vec2,
    half: f32,
    /// A track leaving town: full at `a`, gone at `b`.
    track: bool,
    path: bool,
}
struct Plan {
    centre: Vec2,
    dir: Vec2,
    /// Street-plan radius in grid cells.
    radius: f32,
    village: bool,
    arid: bool,
    /// Asphalt everywhere (developed nations), otherwise only in the core.
    sealed: bool,
    cells: HashMap<(i32, i32), Use>,
    segments: Vec<Segment>,
    by_cell: HashMap<(i32, i32), Vec<u32>>,
}
impl Plan {
    fn grid(&self, p: Vec2) -> Vec2 {
        crate::towns::grid_of(self.centre, self.dir, p)
    }
}
#[derive(Default)]
pub struct TownGround {
    plans: Vec<Plan>,
    buckets: HashMap<(i32, i32), Vec<u32>>,
}
fn key(g: Vec2) -> (i32, i32) {
    (g.x.round() as i32, g.y.round() as i32)
}
impl TownGround {
    pub fn new(land: &Land) -> Self {
        let mut out = Self::default();
        for (district, town) in land.districts.iter().zip(&land.towns) {
            if district.roads.is_empty() {
                continue;
            }
            let roads: std::collections::BTreeSet<(i32, i32)> = district
                .roads
                .iter()
                .map(|r| (r.cell.x, r.cell.y))
                .collect();
            let mut plan = Plan {
                centre: district.centre,
                dir: district.dir,
                radius: roads
                    .iter()
                    .map(|&(x, z)| x.abs().max(z.abs()))
                    .max()
                    .unwrap_or(1)
                    .max(1) as f32,
                village: town.village,
                arid: town.arid,
                sealed: town.tier >= 2 && !town.village,
                cells: roads.iter().map(|&c| (c, Use::Road)).collect(),
                segments: Vec::new(),
                by_cell: HashMap::new(),
            };
            let world = |g: Vec2| district.world(g);
            for &(x, z) in &roads {
                let here = Vec2::new(x as f32, z as f32);
                let mut neighbours = Vec::new();
                for step in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
                    if roads.contains(&(x + step.x, z + step.y)) {
                        neighbours.push(step.as_vec2());
                        if step == IVec2::X || step == IVec2::Y {
                            plan.segments.push(Segment {
                                a: here,
                                b: here + step.as_vec2(),
                                half: STREET,
                                track: false,
                                path: false,
                            });
                        }
                    }
                }
                // A dead end runs on as a track until it reaches water or a border.
                if let [only] = neighbours[..] {
                    let mut length = 0.;
                    while length < TRACK {
                        let next = here - only * (length + 0.25);
                        if !crate::towns::dry(land, world(next))
                            || !land.belongs(world(next), town.owner)
                        {
                            break;
                        }
                        length += 0.25;
                    }
                    if length > 0.5 {
                        plan.segments.push(Segment {
                            a: here,
                            b: here - only * length,
                            half: STREET * 0.85,
                            track: true,
                            path: false,
                        });
                    }
                }
            }
            for lot in &district.lots {
                let g = district.grid(lot.at);
                let cell = key(g);
                let urban = lot.model.starts_with("urban-")
                    || lot.model.starts_with("kit:commercial/")
                    || lot.model.starts_with("shop-");
                let kind = if lot.park && town.capital && lot.at.distance(town.centre) < CELL * 1.7
                {
                    Use::Plaza
                } else if lot.park {
                    Use::Park
                } else if urban {
                    Use::Paved
                } else {
                    Use::Garden
                };
                plan.cells.insert(cell, kind);
                if !lot.park && !town.village {
                    plan.segments.push(Segment {
                        a: g,
                        b: district.grid(lot.entrance),
                        half: 0.05,
                        track: false,
                        path: true,
                    });
                }
            }
            for (i, s) in plan.segments.iter().enumerate() {
                let (lo, hi) = (s.a.min(s.b), s.a.max(s.b));
                for z in lo.y.round() as i32..=hi.y.round() as i32 {
                    for x in lo.x.round() as i32..=hi.x.round() as i32 {
                        plan.by_cell.entry((x, z)).or_default().push(i as u32);
                    }
                }
            }
            let index = out.plans.len() as u32;
            let reach = district.half + (TRACK + 1.) * CELL;
            let (lo, hi) = (
                ((district.centre - Vec2::splat(reach)) / BUCKET).floor(),
                ((district.centre + Vec2::splat(reach)) / BUCKET).floor(),
            );
            for y in lo.y as i32..=hi.y as i32 {
                for x in lo.x as i32..=hi.x as i32 {
                    out.buckets.entry((x, y)).or_default().push(index);
                }
            }
            out.plans.push(plan);
        }
        out
    }
    /// Paints the town ground at `p` over the countryside colour `color`.
    pub fn paint(&self, p: Vec2, mut color: [f32; 3]) -> [f32; 3] {
        let bucket = ((p.x / BUCKET).floor() as i32, (p.y / BUCKET).floor() as i32);
        let Some(list) = self.buckets.get(&bucket) else {
            return color;
        };
        for &i in list {
            let plan = &self.plans[i as usize];
            let g = plan.grid(p);
            if g.abs().max_element() > plan.radius + TRACK + 1.5 {
                continue;
            }
            let c = key(g);
            // Core streets are sealed; the outskirts and villages use packed earth.
            let urban = if plan.village {
                0.
            } else {
                1. - smooth(0.45, 0.9, g.length() / plan.radius)
            };
            let sealed = if plan.sealed { 1. } else { urban };
            let earth = if plan.arid {
                [0.64, 0.57, 0.44]
            } else {
                [0.50, 0.46, 0.37]
            };
            let paving = [0.58, 0.56, 0.52];
            // Ground between buildings: soft, slightly ragged edge round the plan.
            let mut gap = f32::MAX;
            for dz in -2..=2 {
                for dx in -2..=2 {
                    if plan.cells.contains_key(&(c.0 + dx, c.1 + dz)) {
                        let d = (g - Vec2::new((c.0 + dx) as f32, (c.1 + dz) as f32)).abs();
                        gap = gap.min((d.max_element() - 0.5).max(0.));
                    }
                }
            }
            if gap < 2. {
                let edge = 0.25 + 0.45 * noise(p * 11.);
                let fill = (1. - smooth(edge * 0.4, edge + 0.3, gap))
                    * if plan.village {
                        0.5
                    } else {
                        0.55 + 0.25 * urban
                    }
                    * (0.75 + 0.25 * noise(p * 23. + Vec2::splat(5.)));
                color = mix(color, mix(earth, paving, urban), fill);
            }
            // The cell's own yard, inset so neighbouring plots show a boundary.
            if let Some(&kind) = plan.cells.get(&c) {
                let d = (g - Vec2::new(c.0 as f32, c.1 as f32)).abs();
                let inside = 1. - smooth(0.4, 0.46, d.max_element());
                let n = 0.94 + 0.12 * noise(p * 60.);
                let yard = match kind {
                    Use::Road => None,
                    Use::Paved => Some(([0.59 * n, 0.57 * n, 0.53 * n], 0.55)),
                    Use::Garden => Some(([0.33 * n, 0.45 * n, 0.23 * n], 0.75)),
                    Use::Park => {
                        let walk = (d.x - d.y).abs().min((d.x + d.y - 0.5).abs());
                        let path = 1. - smooth(0.03, 0.06, walk);
                        let lawn = [0.30 * n, 0.45 * n, 0.21 * n];
                        Some((mix(lawn, [0.70, 0.65, 0.55], path), 0.9))
                    }
                    Use::Plaza => {
                        let f = (g * 4.).fract_gl();
                        let joint = 1. - smooth(0.0, 0.06, f.min(Vec2::ONE - f).min_element());
                        Some((
                            [
                                0.72 - 0.05 * joint,
                                0.67 - 0.05 * joint,
                                0.57 - 0.05 * joint,
                            ],
                            0.95,
                        ))
                    }
                };
                if let Some((tone, strength)) = yard {
                    color = mix(color, tone, inside * strength);
                }
            }
            // Streets, garden paths and the tracks leaving town.
            let (mut street, mut kerb, mut path, mut track) = (0_f32, 0_f32, 0_f32, 0_f32);
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let Some(ids) = plan.by_cell.get(&(c.0 + dx, c.1 + dz)) else {
                        continue;
                    };
                    for &s in ids {
                        let s = &plan.segments[s as usize];
                        let ab = s.b - s.a;
                        let t = ((g - s.a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0., 1.);
                        let d = g.distance(s.a + ab * t);
                        if s.path {
                            path = path.max(1. - smooth(s.half * 0.6, s.half, d));
                        } else if s.track {
                            let wander = (noise(p * 7.) - 0.5) * 0.08 * t;
                            let half = s.half * (1. - 0.55 * t);
                            let cover = (1. - smooth(half * 0.7, half, (d + wander).abs()))
                                * (1. - smooth(0.25, 1., t));
                            track = track.max(cover);
                        } else {
                            street = street.max(1. - smooth(s.half - 0.03, s.half + 0.02, d));
                            kerb = kerb.max(1. - smooth(PAVEMENT - 0.03, PAVEMENT, d));
                        }
                    }
                }
            }
            let dirt = if plan.arid {
                [0.60, 0.52, 0.39]
            } else {
                [0.47, 0.42, 0.33]
            };
            let rut = 0.92 + 0.12 * noise(Vec2::new(p.x * 90., p.y * 90.));
            if path > 0. {
                color = mix(color, [0.66, 0.63, 0.57], path * 0.8);
            }
            if track > 0. {
                color = mix(color, dirt.map(|v| v * rut), track * 0.7);
            }
            if kerb > 0. {
                // Pavements only along sealed streets; earth roads have soft verges.
                color = mix(color, [0.67, 0.65, 0.61], kerb * sealed * 0.9);
            }
            if street > 0. {
                let asphalt = [0.27, 0.27, 0.28];
                color = mix(color, mix(dirt.map(|v| v * rut), asphalt, sealed), street);
            }
        }
        color
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grid_inverts_the_bent_street_plan_and_streets_are_painted() {
        let mut world = statecraft_sim::earth_world();
        let id = world
            .countries
            .iter()
            .find(|c| c.name == "Zanzibar")
            .unwrap()
            .id;
        world.lead(id).unwrap();
        let checksum = world.checksum();
        let land = Land::from_world(&world);
        let ground = TownGround::new(&land);
        let grass = [0.3, 0.5, 0.2];
        let mut painted = 0;
        for district in land.districts.iter().filter(|d| d.roads.len() > 4) {
            for road in &district.roads {
                let g = district.grid(road.at);
                assert!(g.distance(road.cell.as_vec2()) < 1e-3, "grid round trip");
                if ground.paint(road.at, grass) != grass {
                    painted += 1;
                }
            }
        }
        assert!(painted > 20, "streets are baked into the ground");
        // Far from every town the countryside is untouched.
        assert_eq!(ground.paint(Vec2::new(-500., -500.), grass), grass);
        assert_eq!(checksum, world.checksum());
    }
}
