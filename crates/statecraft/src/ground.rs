//! The national ground stage. Geography and decorative scenery never grant capacity.
use crate::{camera, kenney::Models, runtime::Game};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use statecraft_sim::{Build, CountryId, Industry, ProvinceId, World};
use std::collections::{BTreeMap, BTreeSet};

/// A shared outline between two provinces; `national` when the owners differ.
#[derive(Clone, Copy)]
pub struct Border {
    pub a: Vec2,
    pub b: Vec2,
    pub national: bool,
}
/// A settlement placed on the ground.
#[derive(Clone, Copy)]
pub struct Town {
    pub centre: Vec2,
    pub province: ProvinceId,
    pub count: usize,
    pub capital: bool,
    pub owner: CountryId,
    /// Real people represented (residents × people per resident), for building scale.
    pub people: u64,
    /// The owner's development tier (0 poorest to 4), from its calibration profile.
    pub tier: u8,
    /// One of the dispersed villages that stand for a province's rural settlement.
    pub village: bool,
    /// Dry climate: flat-roofed courtyard blocks instead of pitched suburban houses.
    pub arid: bool,
    /// Latitude in degrees, for regional roof colours.
    pub lat: f32,
}
/// Lots in a built-up area: grows with the square root of its people, so a megacity
/// is dense but bounded. 10,000 people make 8 lots, a million 70, ten million 220.
pub fn lots_for(people: u64) -> usize {
    ((people as f32 / 1000.).sqrt() * 2.2).clamp(8., 320.) as usize
}
/// The nation the player leads, when it starts undeveloped (tier 0): its Ground shows
/// only a small capital town and villages, with no harbour, rail or bases, so the
/// player builds the country up from near nothing. People and accounts are unchanged.
pub fn frontier(w: &statecraft_sim::World, country: CountryId) -> bool {
    country == w.player()
        && statecraft_sim::development::profile(&w.countries[country.0 as usize].name)
            .is_some_and(|p| p.tier() == 0)
}
/// Villages a rural settlement is drawn as, and each village's lots.
pub fn villages_for(people: u64) -> (usize, usize) {
    let villages = (1 + people / 1_000_000).min(3) as usize;
    let each = people / villages as u64;
    (
        villages,
        ((each as f32 / 1000.).sqrt() * 0.8).clamp(5., 14.) as usize,
    )
}
impl Town {
    /// Radius of the built-up area, matching the street layout.
    pub fn reach(&self) -> f32 {
        crate::towns::radius(if self.capital {
            (self.count * 3 / 2).clamp(36, 320)
        } else {
            self.count
        }) as f32
            * crate::towns::CELL
            + 0.12
    }
}
#[derive(Clone)]
pub struct Island {
    pub province: ProvinceId,
    pub ring: Vec<Vec2>,
    low: Vec2,
    high: Vec2,
}
impl Island {
    pub fn bounds(&self) -> (Vec2, Vec2) {
        (self.low, self.high)
    }
}
#[derive(Resource, Clone, Default)]
pub struct Land {
    /// Nation whose territory is currently framed, independent of player control.
    pub viewed: Option<CountryId>,
    /// Map-space centre and span of the national frame (inverse of the ground projection).
    frame: (Vec2, f32),
    /// Every province in the ground region, any owner: terrain is one continuous surface.
    pub islands: Vec<Island>,
    anchors: BTreeMap<u16, Vec2>,
    /// Ring edges with open water outside them. Borders between provinces are not coast.
    coast: Vec<(Vec2, Vec2)>,
    /// Country colour on the land side of each `coast` edge, for the coastal halo.
    coast_tint: Vec<[u8; 3]>,
    /// Spatial index of `coast` edges by 0.6-unit cell, for fast clearance queries.
    coast_index: BTreeMap<(i32, i32), Vec<u32>>,
    /// Coarse coast-distance lattice: fades relief to sea level at the shore.
    shore: Option<Shore>,
    /// Province id per lattice cell (rasterised islands): O(1) bulk land queries.
    ids: Lattice,
    /// Owned settlements: centre, population-derived house count, province.
    pub towns: Vec<Town>,
    pub districts: Vec<crate::towns::District>,
    /// River segments (start, end, half-width): houses and trees keep off the water.
    pub water: Vec<(Vec2, Vec2, f32)>,
    /// Roads between towns, street plans inside them, and bridges where roads cross rivers.
    pub roads: Vec<Vec<Vec2>>,
    pub streets: Vec<crate::towns::Street>,
    pub bridges: Vec<crate::towns::Bridge>,
    /// Ring edges shared with another province, tagged `(a, b, same_owner)`.
    pub borders: Vec<Border>,
    foreign: BTreeSet<u16>,
    relief_low: Vec2,
    relief_cell: f32,
    relief_heights: Vec<f32>,
    relief_cols: usize,
    owners: BTreeMap<u16, CountryId>,
}
/// Presentation-only window of the East Africa coastal mask, in map units.
fn inside_coast_window(p: &statecraft_sim::Province) -> bool {
    camera::ground_rings(p)
        .iter()
        .flatten()
        .all(|q| (9. ..=10.25).contains(&q.x) && (0.75..=2.25).contains(&q.y))
}
impl Land {
    /// Ground for the led nation. Runtime code always names the viewed country.
    #[cfg(test)]
    pub fn from_world(w: &World) -> Self {
        Self::from_world_for(w, w.player())
    }

    /// Island outlines of the ground region for `viewed` and its projection frame:
    /// the first, cheap stage of `from_world_for`. Camera framing needs only this.
    pub fn islands_for(w: &World, viewed: CountryId) -> (Vec<Island>, (Vec2, f32), BTreeSet<u16>) {
        // Region: the focused province plus a margin of neighbouring land, so the
        // ground has no cut-out edge and never shrinks as the nation grows.
        // Provinces outside it are simply not on this board.
        let frame = camera::ground_frame(w, viewed);
        let half = Vec2::splat(frame.1 * (0.5 + 0.35));
        let (lo, hi) = (frame.0 - half, frame.0 + half);
        let in_region: BTreeSet<u16> = w
            .provinces
            .iter()
            .filter(|p| {
                camera::ground_rings(p)
                    .iter()
                    .flatten()
                    .any(|q| q.x >= lo.x && q.x <= hi.x && q.y >= lo.y && q.y <= hi.y)
            })
            .map(|p| p.id.0)
            .collect();
        let mut cells: BTreeMap<u16, Vec<[Vec2; 4]>> = BTreeMap::new();
        if crate::earth::enabled(w) {
            crate::coast::cells(|id, cell| {
                if in_region.contains(&id.0)
                    && w.provinces
                        .get(id.0 as usize)
                        .is_some_and(inside_coast_window)
                {
                    cells.entry(id.0).or_default().push(cell);
                }
            });
        }
        let mut islands = Vec::new();
        for p in w.provinces.iter().filter(|p| in_region.contains(&p.id.0)) {
            let rings = if let Some(cells) = cells.get(&p.id.0) {
                contours(cells)
            } else {
                camera::ground_rings(p)
            };
            let rings: Vec<Vec<Vec2>> = rings
                .into_iter()
                .map(|ring| {
                    ring.into_iter()
                        .map(|q| Vec2::splat(100.) + (q - frame.0) / frame.1 * 18.)
                        .collect()
                })
                .collect();
            let largest = rings.iter().map(|r| area(r).abs()).fold(0., f32::max);
            for ring in rings {
                let a = area(&ring).abs();
                // Tiny islets are dropped, except a province's own largest landmass: its
                // facilities and settlements need somewhere to stand.
                let keep = a > 0.1 || (a >= largest && a > 0.004);
                if ring.len() >= 3 && keep {
                    let (low, high) = bounds(&ring);
                    islands.push(Island {
                        province: p.id,
                        ring,
                        low,
                        high,
                    });
                }
            }
        }
        (islands, frame, in_region)
    }
    /// Build ground terrain for a country being inspected, without changing ownership.
    pub fn from_world_for(w: &World, viewed: CountryId) -> Self {
        let (islands, frame, in_region) = Self::islands_for(w, viewed);
        let ids = Lattice::build(&islands);
        let reach = (ids.step * 1.2).max(0.03);
        let mut coast = Vec::new();
        let mut coast_tint: Vec<[u8; 3]> = Vec::new();
        let mut borders = Vec::new();
        for island in &islands {
            let sign = area(&island.ring).signum();
            let owner = w.provinces[island.province.0 as usize].owner;
            for (a, b) in island
                .ring
                .iter()
                .zip(island.ring.iter().cycle().skip(1))
                .take(island.ring.len())
            {
                let d = (*b - *a).normalize_or_zero();
                let probe = (*a + *b) * 0.5 + Vec2::new(d.y, -d.x) * sign * reach;
                match ids.at(probe) {
                    None => {
                        coast.push((*a, *b));
                        coast_tint.push(w.countries[owner.0 as usize].color);
                    }
                    Some(other) if other.0 > island.province.0 => borders.push(Border {
                        a: *a,
                        b: *b,
                        national: w.provinces[other.0 as usize].owner != owner,
                    }),
                    Some(_) => {}
                }
            }
        }
        let mut coast_index: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
        for (i, (a, b)) in coast.iter().enumerate() {
            let (lo, hi) = (a.min(*b), a.max(*b));
            for cy in (lo.y / COAST_CELL).floor() as i32..=(hi.y / COAST_CELL).floor() as i32 {
                for cx in (lo.x / COAST_CELL).floor() as i32..=(hi.x / COAST_CELL).floor() as i32 {
                    coast_index.entry((cx, cy)).or_default().push(i as u32);
                }
            }
        }
        let relief_low = islands
            .iter()
            .fold(Vec2::splat(f32::MAX), |lo, i| lo.min(i.low));
        let relief_high = islands
            .iter()
            .fold(Vec2::splat(f32::MIN), |hi, i| hi.max(i.high));
        let relief_extent = relief_high - relief_low;
        let relief_cell = (relief_extent.x * relief_extent.y / 90_000.)
            .sqrt()
            .clamp(0.1, 0.3);
        let mut land = Self {
            viewed: Some(viewed),
            frame,
            relief_low,
            relief_cell,
            relief_heights: Vec::new(),
            relief_cols: 0,
            owners: w.provinces.iter().map(|p| (p.id.0, p.owner)).collect(),
            islands,
            anchors: BTreeMap::new(),
            coast,
            coast_tint,
            coast_index,
            shore: None,
            ids,
            towns: Vec::new(),
            districts: Vec::new(),
            water: Vec::new(),
            roads: Vec::new(),
            streets: Vec::new(),
            bridges: Vec::new(),
            borders,
            foreign: w
                .provinces
                .iter()
                .filter(|p| p.owner != viewed)
                .map(|p| p.id.0)
                .collect(),
        };
        for p in w
            .provinces
            .iter()
            .filter(|p| p.owner == viewed && in_region.contains(&p.id.0))
        {
            let at = camera::ground_position_for(w, viewed, p.id);
            let anchor = land.nearest(Vec2::new(at.x, at.z), p.id, 0.3);
            land.anchors.insert(p.id.0, anchor);
        }
        if !land.islands.is_empty() {
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for island in &land.islands {
                lo = lo.min(island.low);
                hi = hi.max(island.high);
            }
            land.shore = Some(Shore::new(&land, lo, hi - lo));
        }
        // Filter source elevation once at the actual mesh resolution. All consumers
        // then share this continuous heightfield, including across DEM coverage edges.
        land.relief_cols = (relief_extent.x / relief_cell).ceil() as usize + 2;
        let rows = (relief_extent.y / relief_cell).ceil() as usize + 2;
        land.relief_heights = (0..rows * land.relief_cols)
            .map(|i| {
                let p = relief_low
                    + Vec2::new((i % land.relief_cols) as f32, (i / land.relief_cols) as f32)
                        * relief_cell;
                land.source_height(p)
            })
            .collect();
        // The capital is the largest built-up settlement in the nation's seat of
        // government, so a conquered metropolis does not displace it; a nation
        // without a standing seat uses its largest town. Never its countryside.
        let seat = |owner: CountryId| {
            w.countries[owner.0 as usize]
                .army
                .capital
                .filter(|p| w.provinces[p.0 as usize].owner == owner)
        };
        let mut capitals = BTreeMap::new();
        for s in w.settlements.iter().filter(|s| !s.rural) {
            let owner = w.provinces[s.province.0 as usize].owner;
            let in_seat = |s: &statecraft_sim::Settlement| seat(owner) == Some(s.province);
            let best = capitals.entry(owner.0).or_insert(s);
            if (in_seat(s), s.population, std::cmp::Reverse(s.id.0))
                > (in_seat(best), best.population, std::cmp::Reverse(best.id.0))
            {
                *best = s;
            }
        }
        let tier = |owner: CountryId| {
            statecraft_sim::development::profile(&w.countries[owner.0 as usize].name)
                .map_or(2, |p| p.tier())
        };
        let mut towns: Vec<Town> = Vec::new();
        let mut rural = Vec::new();
        for s in w
            .settlements
            .iter()
            .filter(|s| in_region.contains(&s.province.0))
        {
            let at = camera::ground_projection_for(
                w,
                viewed,
                Vec2::from_array(s.position.map(|v| v as f32 / 100.)),
            );
            let owner = w.provinces[s.province.0 as usize].owner;
            let people = u64::from(s.population) * u64::from(w.people_per_resident.max(1));
            let base = Town {
                centre: land.nearest(Vec2::new(at.x, at.z), s.province, 0.3),
                province: s.province,
                owner,
                capital: capitals.get(&owner.0).is_some_and(|c| c.id == s.id),
                count: if w.people_per_resident > 1 {
                    lots_for(people)
                } else {
                    (s.population / 14).clamp(12, 256) as usize
                },
                people,
                tier: tier(owner),
                village: false,
                arid: crate::towns::arid(s.position[0] as f32 / 25., -(s.position[1] as f32) / 25.),
                lat: -(s.position[1] as f32) / 25.,
            };
            if frontier(w, owner) && base.capital {
                // An undeveloped player nation's capital is a small market town.
                towns.push(Town { count: 12, ..base });
            } else if !s.rural && !frontier(w, owner) {
                towns.push(base);
            } else if s.population > 0 {
                rural.push((s, base));
            }
        }
        // Neighbouring places whose built-up areas would overlap are one metropolitan
        // area with one street plan, not tangled grids at different angles.
        towns.sort_by(|a, b| {
            b.people
                .cmp(&a.people)
                .then(a.province.0.cmp(&b.province.0))
        });
        let mut metros: Vec<Town> = Vec::new();
        for t in towns {
            if let Some(m) = metros.iter_mut().find(|m| {
                m.owner == t.owner && m.centre.distance(t.centre) < (m.reach() + t.reach()) * 0.8
            }) {
                m.people += t.people;
                m.capital |= t.capital;
                if w.people_per_resident > 1 {
                    m.count = lots_for(m.people);
                }
            } else {
                metros.push(t);
            }
        }
        let mut towns = metros;
        for (s, base) in rural {
            let people = base.people;
            // Rural people live in villages scattered over the province's own land.
            let (villages, lots) = villages_for(people);
            let rings: Vec<&Island> = land
                .islands
                .iter()
                .filter(|i| i.province == s.province)
                .collect();
            let mut placed = 0;
            for attempt in 0..villages * 12 {
                if placed == villages {
                    break;
                }
                let Some(island) = rings.get(attempt % rings.len().max(1)) else {
                    break;
                };
                let (lo, hi) = island.bounds();
                let salt = u32::from(s.id.0) * 31 + attempt as u32;
                let p = lo
                    + (hi - lo)
                        * Vec2::new(
                            crate::scatter::hash(salt as i32, 7, 11),
                            crate::scatter::hash(salt as i32, 13, 17),
                        );
                let clear = land.land_at(p) == Some(s.province)
                    && !land.wet(p)
                    && towns
                        .iter()
                        .all(|t| t.centre.distance(p) > t.reach() + 0.35);
                if clear {
                    towns.push(Town {
                        centre: p,
                        count: lots,
                        village: true,
                        capital: false,
                        people: people / villages as u64,
                        ..base
                    });
                    placed += 1;
                }
            }
        }
        land.towns = towns;
        if let Some(shore) = &land.shore {
            let (lo, extent) = (shore.low(), shore.extent());
            land.water = crate::surface::rivers(&land, lo, extent);
        }
        crate::towns::plan(&mut land);
        land
    }
    /// Province under a ground point from the rasterised lattice (fast, ~0.05 accurate).
    pub fn foreign(&self, p: Vec2) -> bool {
        self.land_at(p)
            .is_some_and(|id| self.foreign.contains(&id.0))
    }
    pub fn land_at(&self, p: Vec2) -> Option<ProvinceId> {
        self.ids.at(p)
    }
    /// Is this ground point inside a river channel (with a small bank margin)?
    pub fn wet(&self, p: Vec2) -> bool {
        self.water.iter().any(|(a, b, w)| {
            let reach = w * 1.4 + 0.03;
            if p.x < a.x.min(b.x) - reach
                || p.x > a.x.max(b.x) + reach
                || p.y < a.y.min(b.y) - reach
                || p.y > a.y.max(b.y) + reach
            {
                return false;
            }
            let t = ((p - *a).dot(*b - *a) / (*b - *a).length_squared().max(1e-6)).clamp(0., 1.);
            p.distance(a.lerp(*b, t)) < reach
        })
    }
    /// Distance to the nearest coast, interpolated from a coarse lattice.
    pub fn shore(&self, p: Vec2) -> f32 {
        self.shore.as_ref().map_or(0., |s| s.at(p))
    }
    /// Ground height: sea level at the coast, rising inland with real elevation plus
    /// hills. Relief is exaggerated for readability; it never affects the simulation.
    pub fn height(&self, p: Vec2) -> f32 {
        // Match the triangles actually rendered, rather than the unsampled analytic
        // hill function: otherwise thin roads disappear into coarse relief triangles.
        if self.relief_cell <= 0. {
            return self.natural_height(p);
        }
        let q = (p - self.relief_low) / self.relief_cell;
        let base = q.floor();
        let f = q - base;
        let corners = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y]
            .map(|d| self.relief_low + (base + d) * self.relief_cell);
        if corners
            .iter()
            .any(|p| self.land_at(*p).is_none() || self.shore(*p) <= 0.025)
        {
            return GROUND;
        }
        let h = corners.map(|p| self.natural_height(p));
        if f.x >= f.y {
            h[0] * (1. - f.x) + h[1] * (f.x - f.y) + h[2] * f.y
        } else {
            h[0] * (1. - f.y) + h[2] * f.x + h[3] * (f.y - f.x)
        }
    }
    pub fn natural_height(&self, p: Vec2) -> f32 {
        if self.relief_heights.is_empty() {
            return self.source_height(p);
        }
        let q = (p - self.relief_low) / self.relief_cell;
        let rows = self.relief_heights.len() / self.relief_cols;
        let q = q.clamp(
            Vec2::ZERO,
            Vec2::new((self.relief_cols - 2) as f32, (rows - 2) as f32),
        );
        let base = q.floor().as_uvec2();
        let f = q.fract();
        let at = |x: usize, y: usize| self.relief_heights[y * self.relief_cols + x];
        let (x, y) = (base.x as usize, base.y as usize);
        let a = at(x, y) + (at(x + 1, y) - at(x, y)) * f.x;
        let b = at(x, y + 1) + (at(x + 1, y + 1) - at(x, y + 1)) * f.x;
        a + (b - a) * f.y
    }
    fn source_height(&self, p: Vec2) -> f32 {
        let fade = smooth_step(0.12, 1.0, self.shore(p));
        if fade <= 0. {
            return GROUND;
        }
        let geo = self.geo(p) * 4.;
        // Broad peaks at map scale, rather than a single DEM sample stretched into a needle.
        let radius = (self.frame.1 * 4. / 18. * self.relief_cell * 1.5).max(0.035);
        let mut metres = 0.;
        for y in -1_i32..=1 {
            for x in -1_i32..=1 {
                let g = geo + Vec2::new(x as f32, y as f32) * radius;
                let (lon, lat) = (f64::from(g.x), f64::from(-g.y));
                let global = statecraft_sim::terrain::global_metres(lon, lat).max(0.) as f32;
                let regional = statecraft_sim::terrain::metres(lon, lat).max(0.) as f32;
                let edge = (g.x - 36.).min(41. - g.x).min(-g.y + 9.).min(-3. + g.y);
                let blend = smooth_step(0., 0.35, edge);
                let weight = (if x == 0 { 2. } else { 1. }) * (if y == 0 { 2. } else { 1. });
                metres += (global + (regional - global) * blend) * weight / 16.;
            }
        }
        let hills = (crate::scatter::fbm(p * 0.7) - 0.45) * 0.15;
        GROUND + (0.7 * (1. - (-metres / 3200.).exp()) + hills).max(0.) * fade
    }
    /// Ownership is checked for the whole footprint, not only a settlement centre.
    pub(crate) fn belongs(&self, p: Vec2, owner: CountryId) -> bool {
        self.land_at(p)
            .and_then(|id| self.owners.get(&id.0))
            .is_some_and(|id| *id == owner)
            && self
                .province(p)
                .and_then(|id| self.owners.get(&id.0))
                .is_some_and(|id| *id == owner)
    }
    /// True over real open water: no land drawn here and the elevation model is at or
    /// below sea level. The region's cut edge is "coast" to the lattice, not to this.
    pub fn open_sea(&self, p: Vec2) -> bool {
        let g = self.geo(p);
        self.land_at(p).is_none()
            && statecraft_sim::terrain::metres(f64::from(g.x) * 4., -f64::from(g.y) * 4.) <= 0.
    }
    /// Map-space (longitude/4, -latitude/4) position of a ground point.
    pub fn geo(&self, ground: Vec2) -> Vec2 {
        (ground - Vec2::splat(100.)) / 18. * self.frame.1 + self.frame.0
    }
    /// Reuse the region's frame instead of rescanning every national polygon
    /// for every point along an animated freight route.
    pub fn project(&self, map: Vec2) -> Vec2 {
        (map - self.frame.0) / self.frame.1 * 18. + Vec2::splat(100.)
    }
    pub fn anchor(&self, id: ProvinceId) -> Vec2 {
        self.try_anchor(id).unwrap_or(Vec2::splat(100.))
    }
    /// Ground position of a province, or `None` when it is outside this ground frame.
    pub fn try_anchor(&self, id: ProvinceId) -> Option<Vec2> {
        self.anchors.get(&id.0).copied()
    }
    pub fn province(&self, p: Vec2) -> Option<ProvinceId> {
        self.islands
            .iter()
            .find(|s| {
                p.x >= s.low.x
                    && p.x <= s.high.x
                    && p.y >= s.low.y
                    && p.y <= s.high.y
                    && inside(p, &s.ring)
            })
            .map(|s| s.province)
    }
    pub fn clearance(&self, p: Vec2) -> f32 {
        if self.land_at(p).is_none() {
            return 0.;
        }
        let (cx, cy) = (
            (p.x / COAST_CELL).floor() as i32,
            (p.y / COAST_CELL).floor() as i32,
        );
        let mut best = f32::MAX;
        // Distances beyond a few units never matter (relief fades by 1, beaches by 0.1).
        for ring in 0..=8_i32 {
            for y in cy - ring..=cy + ring {
                for x in cx - ring..=cx + ring {
                    if (x - cx).abs().max((y - cy).abs()) != ring {
                        continue;
                    }
                    let Some(edges) = self.coast_index.get(&(x, y)) else {
                        continue;
                    };
                    for &i in edges {
                        let (a, b) = self.coast[i as usize];
                        let t = ((p - a).dot(b - a) / b.distance_squared(a).max(0.000001))
                            .clamp(0., 1.);
                        best = best.min(p.distance(a.lerp(b, t)));
                    }
                }
            }
            // Anything in a farther ring is at least `ring` whole cells away.
            if best <= ring as f32 * COAST_CELL {
                break;
            }
        }
        best.min(5.)
    }
    /// Nearest dry point of `province` with at least `margin` of shore clearance. Small
    /// islands relax the margin step by step, so the result is always on land when the
    /// province has any (never the unadjusted target out at sea).
    /// Nearest open-water shore edge within `within` of `p`: its midpoint and its
    /// direction along the coast. Presentation helper for ports and naval yards.
    /// Coast segments within `within` of `p`, nearest first, as (midpoint, direction).
    pub fn shores_near(&self, p: Vec2, within: f32) -> Vec<(Vec2, Vec2)> {
        let mut all: Vec<_> = self
            .coast
            .iter()
            .map(|(a, b)| ((*a + *b) * 0.5, (*b - *a).normalize_or_zero()))
            .filter(|(c, _)| c.distance(p) < within)
            .collect();
        all.sort_by(|(a, _), (b, _)| a.distance_squared(p).total_cmp(&b.distance_squared(p)));
        all
    }
    pub fn shore_near(&self, p: Vec2, within: f32) -> Option<(Vec2, Vec2)> {
        self.coast
            .iter()
            .map(|(a, b)| ((*a + *b) * 0.5, (*b - *a).normalize_or_zero()))
            .filter(|(c, _)| c.distance(p) < within)
            .min_by(|(a, _), (b, _)| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
    }
    pub fn nearest(&self, desired: Vec2, province: ProvinceId, margin: f32) -> Vec2 {
        self.nearest_where(desired, province, margin, |_| true)
    }
    /// Nearest open site: never on a town's blocks or streets, unless the province has
    /// no such ground left (then the plain nearest point, so a site always exists).
    pub fn nearest_open(&self, desired: Vec2, province: ProvinceId, margin: f32) -> Vec2 {
        self.nearest_where(desired, province, margin, |p| !crate::towns::built(self, p))
    }
    fn nearest_where(
        &self,
        desired: Vec2,
        province: ProvinceId,
        margin: f32,
        open: impl Fn(Vec2) -> bool,
    ) -> Vec2 {
        for m in [margin, margin * 0.5, margin * 0.2, 0.0] {
            let mut best: Option<(f32, Vec2)> = None;
            for island in self.islands.iter().filter(|i| i.province == province) {
                let (lo, hi) = bounds(&island.ring);
                let step = if m == 0. { 0.04 } else { 0.1 };
                for y in 0..=((hi.y - lo.y) / step).ceil() as usize {
                    for x in 0..=((hi.x - lo.x) / step).ceil() as usize {
                        let p = lo + Vec2::new(x as f32, y as f32) * step;
                        let d = p.distance_squared(desired);
                        if best.is_none_or(|b| d < b.0)
                            && inside(p, &island.ring)
                            && self.land_at(p) == Some(province)
                            && !self.wet(p)
                            && self.clearance(p) >= m
                            && open(p)
                        {
                            best = Some((d, p));
                        }
                    }
                }
            }
            if let Some((_, p)) = best {
                return p;
            }
        }
        if !open(desired) {
            return self.nearest(desired, province, margin);
        }
        desired
    }
}
const COAST_CELL: f32 = 0.6;
/// Rasterised province ids, filled by scanline from the island rings.
#[derive(Clone, Default)]
pub struct Lattice {
    low: Vec2,
    step: f32,
    cols: usize,
    rows: usize,
    cells: Vec<u16>,
}
impl Lattice {
    fn build(islands: &[Island]) -> Self {
        if islands.is_empty() {
            return Self::default();
        }
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for i in islands {
            lo = lo.min(i.low);
            hi = hi.max(i.high);
        }
        let extent = hi - lo;
        let step = (extent.x * extent.y / 1_500_000.).sqrt().max(0.05);
        let cols = (extent.x / step).ceil() as usize + 2;
        let rows = (extent.y / step).ceil() as usize + 2;
        let mut cells = vec![u16::MAX; cols * rows];
        for island in islands {
            let first = (((island.low.y - lo.y) / step).floor().max(0.)) as usize;
            let last = (((island.high.y - lo.y) / step).ceil() as usize).min(rows - 1);
            for row in first..=last {
                let y = lo.y + (row as f32 + 0.5) * step;
                let mut xs: Vec<f32> = Vec::new();
                for (a, b) in island
                    .ring
                    .iter()
                    .zip(island.ring.iter().cycle().skip(1))
                    .take(island.ring.len())
                {
                    if (a.y > y) != (b.y > y) {
                        xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                    }
                }
                xs.sort_by(f32::total_cmp);
                for pair in xs.chunks_exact(2) {
                    let from = (((pair[0] - lo.x) / step - 0.5).ceil().max(0.)) as usize;
                    let to = (((pair[1] - lo.x) / step - 0.5).floor().max(-1.)) as isize;
                    for col in from..=(to.max(-1) as usize).min(cols - 1) {
                        if to >= 0 && cells[row * cols + col] == u16::MAX {
                            cells[row * cols + col] = island.province.0;
                        }
                    }
                }
            }
        }
        Self {
            low: lo,
            step,
            cols,
            rows,
            cells,
        }
    }
    fn at(&self, p: Vec2) -> Option<ProvinceId> {
        if self.cells.is_empty() {
            return None;
        }
        let q = (p - self.low) / self.step;
        if q.x < 0. || q.y < 0. {
            return None;
        }
        let (x, y) = (q.x as usize, q.y as usize);
        if x >= self.cols || y >= self.rows {
            return None;
        }
        let id = self.cells[y * self.cols + x];
        (id != u16::MAX).then_some(ProvinceId(id))
    }
}
/// Sea-level plane of the ground stage.
pub const GROUND: f32 = 0.18;
fn smooth_step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// Distance field to the coast on a coarse lattice, so relief fades and beaches are cheap.
#[derive(Clone)]
pub struct Shore {
    low: Vec2,
    step: f32,
    cols: usize,
    rows: usize,
    values: Vec<f32>,
}
impl Shore {
    pub fn low(&self) -> Vec2 {
        self.low
    }
    pub fn extent(&self) -> Vec2 {
        Vec2::new(self.cols as f32 - 2., self.rows as f32 - 2.) * self.step
    }
    pub fn new(land: &Land, low: Vec2, extent: Vec2) -> Self {
        let step = (extent.max_element() / 220.).max(0.05);
        let cols = (extent.x / step).ceil() as usize + 2;
        let rows = (extent.y / step).ceil() as usize + 2;
        let mut values = Vec::with_capacity(cols * rows);
        for y in 0..rows {
            for x in 0..cols {
                values.push(land.clearance(low + Vec2::new(x as f32, y as f32) * step));
            }
        }
        Self {
            low,
            step,
            cols,
            rows,
            values,
        }
    }
    pub fn at(&self, p: Vec2) -> f32 {
        let q = (p - self.low) / self.step;
        let (x, y) = (
            q.x.clamp(0., self.cols as f32 - 1.01),
            q.y.clamp(0., self.rows as f32 - 1.01),
        );
        let (ix, iy) = (x as usize, y as usize);
        let (u, v) = (x - ix as f32, y - iy as f32);
        let s = |x: usize, y: usize| self.values[y * self.cols + x];
        (s(ix, iy) * (1. - u) + s(ix + 1, iy) * u) * (1. - v)
            + (s(ix, iy + 1) * (1. - u) + s(ix + 1, iy + 1) * u) * v
    }
}
fn area(ring: &[Vec2]) -> f32 {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .take(ring.len())
        .map(|(a, b)| a.perp_dot(*b))
        .sum::<f32>()
        * 0.5
}
pub(crate) fn inside(p: Vec2, ring: &[Vec2]) -> bool {
    let mut hit = false;
    for (a, b) in ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .take(ring.len())
    {
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            hit = !hit;
        }
    }
    hit
}
fn bounds(ring: &[Vec2]) -> (Vec2, Vec2) {
    ring.iter().fold(
        (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    )
}
fn contours(cells: &[[Vec2; 4]]) -> Vec<Vec<Vec2>> {
    type Point = (i32, i32);
    let quantize = |p: Vec2| ((p.x * 512.).round() as i32, (p.y * 512.).round() as i32);
    let mut edges = BTreeSet::<(Point, Point)>::new();
    for cell in cells {
        for i in 0..4 {
            let a = quantize(cell[i]);
            let b = quantize(cell[(i + 1) % 4]);
            if !edges.remove(&(b, a)) {
                edges.insert((a, b));
            }
        }
    }
    let mut result = Vec::new();
    while let Some(&(a, b)) = edges.first() {
        edges.remove(&(a, b));
        let mut ring = vec![a, b];
        let mut current = b;
        while current != a {
            let next = edges
                .range((current, (i32::MIN, i32::MIN))..=(current, (i32::MAX, i32::MAX)))
                .next()
                .copied();
            let Some((_, next)) = next else {
                break;
            };
            edges.remove(&(current, next));
            current = next;
            ring.push(current);
        }
        if current == a && ring.len() > 4 {
            ring.pop();
            let points: Vec<_> = ring
                .into_iter()
                .map(|(x, y)| Vec2::new(x as f32, y as f32) / 512.)
                .collect();
            // Positive loops are land; small enclosed water loops are kept out of scenery.
            if area(&points) > 0. {
                result.push(smooth(&points));
            }
        }
    }
    result
}
fn smooth(ring: &[Vec2]) -> Vec<Vec2> {
    let mut points = ring.to_vec();
    // Remove collinear raster corners before applying a bounded two-pass corner cut.
    points = points
        .iter()
        .enumerate()
        .filter(|(i, p)| {
            let a = points[(*i + points.len() - 1) % points.len()];
            let b = points[(*i + 1) % points.len()];
            (**p - a).perp_dot(b - **p).abs() > 0.00000001
        })
        .map(|(_, p)| *p)
        .collect();
    for _ in 0..3 {
        points = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .take(points.len())
            .flat_map(|(a, b)| [a.lerp(*b, 0.25), a.lerp(*b, 0.75)])
            .collect();
    }
    points
}
#[derive(Default)]
pub(crate) struct Batch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}
impl Batch {
    pub(crate) fn triangle(&mut self, t: [Vec3; 3], color: Color) {
        let normal = (t[1] - t[0])
            .cross(t[2] - t[0])
            .normalize_or_zero()
            .to_array();
        for p in t {
            self.positions.push(p.to_array());
            self.normals.push(normal);
            self.colors.push(color.to_linear().to_f32_array());
        }
    }
    pub(crate) fn polygon(&mut self, ring: &[Vec2], height: f32, color: Color) {
        let flat: Vec<_> = ring.iter().flat_map(|p| [p.x as f64, p.y as f64]).collect();
        if let Ok(indices) = earcutr::earcut(&flat, &[], 2) {
            for t in indices.chunks_exact(3) {
                let mut tri =
                    [ring[t[0]], ring[t[1]], ring[t[2]]].map(|p| Vec3::new(p.x, height, p.y));
                if (tri[1] - tri[0]).cross(tri[2] - tri[0]).y < 0. {
                    tri.swap(1, 2);
                }
                self.triangle(tri, color);
            }
        }
    }
    /// A line draped over the relief, `lift` above the ground, split into short pieces.
    pub(crate) fn line_on(
        &mut self,
        land: &Land,
        a: Vec2,
        b: Vec2,
        width: f32,
        lift: f32,
        color: Color,
    ) {
        let count = (a.distance(b) / 0.025).ceil().clamp(1., 400.) as usize;
        let side = Vec2::new(-(b - a).y, (b - a).x).normalize_or_zero() * width * 0.5;
        for i in 0..count {
            let p = a.lerp(b, i as f32 / count as f32);
            let q = a.lerp(b, (i + 1) as f32 / count as f32);
            let v = |p: Vec2| Vec3::new(p.x, land.height(p) + lift, p.y);
            let c = [v(p - side), v(p + side), v(q + side), v(q - side)];
            self.triangle([c[0], c[1], c[2]], color);
            self.triangle([c[0], c[2], c[3]], color);
        }
    }
    #[allow(clippy::too_many_arguments)]
    /// A box from `a` to `b` (centre line) with the given width, between two heights.
    pub(crate) fn cuboid(
        &mut self,
        a: Vec2,
        b: Vec2,
        width: f32,
        bottom: f32,
        top: f32,
        top_color: Color,
        side_color: Color,
    ) {
        let d = (b - a).normalize_or_zero();
        let s = d.perp() * width * 0.5;
        let corner = |p: Vec2, h: f32| Vec3::new(p.x, h, p.y);
        let ring = [a - s, a + s, b + s, b - s];
        let tri = |batch: &mut Self, q: [Vec3; 4], color: Color| {
            batch.triangle([q[0], q[1], q[2]], color);
            batch.triangle([q[0], q[2], q[3]], color);
        };
        tri(self, ring.map(|p| corner(p, top)), top_color);
        for i in 0..4 {
            let (p, q) = (ring[i], ring[(i + 1) % 4]);
            tri(
                self,
                [
                    corner(p, bottom),
                    corner(q, bottom),
                    corner(q, top),
                    corner(p, top),
                ],
                side_color,
            );
        }
    }
    pub(crate) fn line(&mut self, a: Vec2, b: Vec2, width: f32, height: f32, color: Color) {
        let s = Vec2::new(-(b - a).y, (b - a).x).normalize_or_zero() * width * 0.5;
        let q = [a - s, a + s, b + s, b - s].map(|p| Vec3::new(p.x, height, p.y));
        self.triangle([q[0], q[1], q[2]], color);
        self.triangle([q[0], q[2], q[3]], color);
    }
    pub(crate) fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}
/// Relief cells per streamed texture tile edge.
const CHUNK_CELLS: usize = 14;
/// Texels per tile edge, and how many tiles may be sharp at once.
const TILE_SIDE: usize = 1024;
const TILE_LIMIT: usize = 20;
struct ChunkInfo {
    centre: Vec2,
    low: Vec2,
    extent: Vec2,
    entity: Entity,
    low_mesh: Handle<Mesh>,
    high_mesh: Handle<Mesh>,
    /// Sharp material while this tile is streamed in.
    near: Option<Handle<StandardMaterial>>,
}
/// Near-camera high-resolution ground tiles; the region-wide texture is the fallback.
#[derive(Resource)]
pub struct GroundTiles {
    chunks: Vec<ChunkInfo>,
    land: std::sync::Arc<Land>,
    bake: std::sync::Arc<crate::surface::Bake>,
    fallback: Handle<StandardMaterial>,
    tasks: Vec<(usize, bevy::tasks::Task<Image>)>,
}
/// Chooses which sharp tiles to revert and which missing tiles to bake, nearest first.
///
/// Only the nearest `TILE_LIMIT` tiles inside `radius` may be requested. Eviction
/// removes the farthest sharp tiles first, so it can never revert a requested tile.
/// Without that bound, more than `TILE_LIMIT` tiles in range were baked, evicted
/// and re-baked every frame, saturating the bake threads and texture uploads.
fn plan_tiles(
    distances: &[f32],
    sharp: &[bool],
    baking: &[usize],
    radius: f32,
    active: bool,
) -> (Vec<usize>, Vec<usize>) {
    let mut nearest: Vec<usize> = (0..distances.len())
        .filter(|&i| distances[i] < radius)
        .collect();
    nearest.sort_by(|&a, &b| distances[a].total_cmp(&distances[b]).then(a.cmp(&b)));
    nearest.truncate(TILE_LIMIT);
    let mut kept: Vec<usize> = (0..distances.len()).filter(|&i| sharp[i]).collect();
    kept.sort_by(|&a, &b| distances[b].total_cmp(&distances[a]).then(b.cmp(&a)));
    let over = kept.len().saturating_sub(TILE_LIMIT);
    let evict: Vec<usize> = kept
        .iter()
        .enumerate()
        .filter(|&(rank, &i)| !active || distances[i] > radius * 1.6 || rank < over)
        .map(|(_, &i)| i)
        .collect();
    if !active {
        return (evict, Vec::new());
    }
    let wanted = nearest
        .into_iter()
        .filter(|i| (!sharp[*i] || evict.contains(i)) && !baking.contains(i))
        .collect();
    (evict, wanted)
}
/// Streams sharp tiles around the camera and reverts far ones to the soft fallback.
pub fn stream_tiles(
    mut commands: Commands,
    game: Res<Game>,
    rig: Res<camera::Rig>,
    tiles: Option<ResMut<GroundTiles>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(mut tiles) = tiles else { return };
    let tiles = &mut *tiles;
    let active = game.detail && rig.distance < 9.;
    let centre = Vec2::new(rig.target.x, rig.target.z);
    let radius = rig.distance * 1.4 + 3.;
    // Finish bakes.
    let mut finished = Vec::new();
    tiles.tasks.retain_mut(|(index, task)| {
        match bevy::tasks::block_on(bevy::tasks::poll_once(task)) {
            Some(image) => {
                finished.push((*index, image));
                false
            }
            None => true,
        }
    });
    for (index, image) in finished {
        let chunk = &mut tiles.chunks[index];
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(images.add(image)),
            perceptual_roughness: 1.,
            reflectance: 0.05,
            ..default()
        });
        commands.entity(chunk.entity).insert((
            Mesh3d(chunk.high_mesh.clone()),
            MeshMaterial3d(material.clone()),
        ));
        chunk.near = Some(material);
    }
    let distances: Vec<f32> = tiles
        .chunks
        .iter()
        .map(|c| c.centre.distance(centre))
        .collect();
    let sharp: Vec<bool> = tiles.chunks.iter().map(|c| c.near.is_some()).collect();
    let baking: Vec<usize> = tiles.tasks.iter().map(|(i, _)| *i).collect();
    let (evict, wanted) = plan_tiles(&distances, &sharp, &baking, radius, active);
    for index in evict {
        let chunk = &mut tiles.chunks[index];
        commands.entity(chunk.entity).insert((
            Mesh3d(chunk.low_mesh.clone()),
            MeshMaterial3d(tiles.fallback.clone()),
        ));
        chunk.near = None;
    }
    let pool = bevy::tasks::AsyncComputeTaskPool::get();
    for index in wanted {
        if tiles.tasks.len() >= 3 {
            break;
        }
        let (land, bake) = (tiles.land.clone(), tiles.bake.clone());
        let (low, extent) = (tiles.chunks[index].low, tiles.chunks[index].extent);
        tiles.tasks.push((
            index,
            pool.spawn(async move { bake.image(&land, low, extent, TILE_SIDE, TILE_SIDE, 1) }),
        ));
    }
}
#[derive(Component)]
pub struct GroundRoot;
#[derive(Component)]
pub struct SelectionGlow;
/// A white halo around the selected province's outline, rebuilt only when it changes.
#[allow(clippy::too_many_arguments)]
pub fn selection_glow(
    mut commands: Commands,
    game: Res<Game>,
    rig: Res<camera::Rig>,
    land: Res<Land>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    existing: Query<Entity, With<SelectionGlow>>,
    roots: Query<Entity, With<GroundRoot>>,
    mut last: Local<Option<(u16, u64, i32)>>,
) {
    let bucket = (rig.shown.max(0.45).log2() * 4.).round() as i32;
    let scale = (2_f32.powf(bucket as f32 / 4.) / 12.).clamp(0.025, 1.);
    let key = (game.selected.0, game.scene_revision, bucket);
    let missing = existing.is_empty() && !roots.is_empty();
    if *last == Some(key) && !land.is_changed() && !missing {
        return;
    }
    let Some(root) = roots.iter().next() else {
        return;
    };
    *last = Some(key);
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    let mut batch = Batch::default();
    for island in land.islands.iter().filter(|i| i.province == game.selected) {
        for (a, b) in island
            .ring
            .iter()
            .zip(island.ring.iter().cycle().skip(1))
            .take(island.ring.len())
        {
            batch.line_on(
                &land,
                *a,
                *b,
                0.055 * scale,
                0.0085,
                Color::srgba(1., 1., 1., 0.2),
            );
            batch.line_on(
                &land,
                *a,
                *b,
                0.024 * scale,
                0.009,
                Color::srgba(1., 1., 1., 0.85),
            );
        }
    }
    commands.spawn((
        Mesh3d(meshes.add(batch.mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        })),
        SelectionGlow,
        ChildOf(root),
    ));
}
/// A drifting cloud sheet; `home` is where it hovers on average.
#[derive(Component)]
pub struct Cloud {
    home: Vec2,
}
/// Slow, bounded drift so clouds never leave the region or need a wrap seam. The sheet
/// sits between the camera and the land, so it fades out as the player zooms in: it is
/// gone at distance 10 and fully back at 20, where it reads as weather, not fog.
pub fn drift_clouds(
    time: Res<crate::performance::SceneryTime>,
    rig: Res<camera::Rig>,
    mut clouds: Query<(
        &Cloud,
        &mut Transform,
        &mut Visibility,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let t = time.0 * 0.03;
    let alpha = smooth_step(18., 32., rig.shown);
    for (cloud, mut transform, mut visibility, handle) in &mut clouds {
        if alpha > 0.01 {
            let mut translation = transform.translation;
            translation.x = cloud.home.x + t.sin() * 3.0;
            translation.z = cloud.home.y + (t * 0.7).cos() * 1.6;
            if translation != transform.translation {
                transform.translation = translation;
            }
        }
        visibility.set_if_neq(if alpha > 0.01 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if materials
            .get(&handle.0)
            .is_some_and(|m| (m.base_color.alpha() - alpha).abs() > 0.01)
            && let Some(mut material) = materials.get_mut(&handle.0)
        {
            material.base_color = Color::WHITE.with_alpha(alpha);
        }
    }
}
#[derive(Component)]
pub(crate) struct Facilities;
#[derive(Resource, Default)]
pub(crate) struct GroundCache {
    owner: Option<CountryId>,
    revision: u64,
    signature: Vec<(statecraft_sim::PerGood<u16>, Option<Build>, u16)>,
    /// A new board being built off the main thread, so the window keeps
    /// drawing (and shows progress) instead of freezing.
    pending: Option<Pending>,
}
pub(crate) struct Pending {
    task: bevy::tasks::Task<Prepared>,
    /// Steps finished, out of [`PREPARE_STEPS`].
    stage: std::sync::Arc<std::sync::atomic::AtomicU32>,
    /// Where the board is going, for the loading card.
    name: String,
    /// What the board is built for, to tell when the world has moved on.
    viewed: CountryId,
}
const PREPARE_STEPS: u32 = 4;
/// Everything slow about a new board, computed off the main thread: the land,
/// trees and rocks, the sea-depth grid and the baked ground texture.
pub(crate) struct Prepared {
    land: Land,
    scatter: crate::scatter::Scatter,
    sea: Vec<f32>,
    bake: Option<(Image, crate::surface::Bake)>,
}
fn prepare(
    world: World,
    viewed: CountryId,
    stage: std::sync::Arc<std::sync::atomic::AtomicU32>,
) -> Prepared {
    use std::sync::atomic::Ordering;
    let land = Land::from_world_for(&world, viewed);
    stage.store(1, Ordering::Relaxed);
    let scatter = crate::scatter::generate(&land);
    stage.store(2, Ordering::Relaxed);
    let sea = sea_depths(&land);
    stage.store(3, Ordering::Relaxed);
    let bake = land_bounds(&land).map(|(lo, hi)| crate::surface::bake(&land, lo, hi - lo));
    stage.store(4, Ordering::Relaxed);
    Prepared {
        land,
        scatter,
        sea,
        bake,
    }
}
/// Bounds of every island on the board, if it has land.
fn land_bounds(land: &Land) -> Option<(Vec2, Vec2)> {
    if land.islands.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for island in &land.islands {
        lo = lo.min(island.low);
        hi = hi.max(island.high);
    }
    Some((lo, hi))
}
const SEA_CELLS: usize = 320;
/// Distance to the coast at each point of the sea grid (bathymetry colours).
fn sea_depths(land: &Land) -> Vec<f32> {
    let n = SEA_CELLS;
    let step = 120. / n as f32;
    let water = |p: Vec2| {
        land.coast
            .iter()
            .map(|(a, b)| {
                let t = ((p - *a).dot(*b - *a) / a.distance_squared(*b).max(1e-6)).clamp(0., 1.);
                p.distance(a.lerp(*b, t))
            })
            .fold(10_f32, f32::min)
    };
    (0..=n)
        .flat_map(|y| (0..=n).map(move |x| (x, y)))
        .map(|(x, y)| water(Vec2::splat(40.) + Vec2::new(x as f32, y as f32) * step))
        .collect()
}
#[allow(clippy::too_many_arguments)]
fn terrain(
    parent: &mut ChildSpawnerCommands,
    land: &Land,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    material: &Handle<StandardMaterial>,
    ocean: &crate::ocean::OceanSurface,
    sea: Option<Vec<f32>>,
    bake: Option<(Image, crate::surface::Bake)>,
) {
    let clock = std::time::Instant::now();
    let mut batch = Batch::default();
    // Open sea: deep water, then shelves that lighten toward the coast.
    batch.polygon(
        &[
            Vec2::new(40., 40.),
            Vec2::new(160., 40.),
            Vec2::new(160., 160.),
            Vec2::new(40., 160.),
        ],
        -0.3,
        Color::srgb_u8(14, 48, 82),
    );
    // A bounded vertex-colour bathymetry grid, interpolated continuously by the GPU.
    let n = SEA_CELLS;
    let step = 120. / n as f32;
    let colors = sea.unwrap_or_else(|| sea_depths(land));
    let mut sea = Batch::default();
    for y in 0..n {
        for x in 0..n {
            let ids = [
                y * (n + 1) + x,
                (y + 1) * (n + 1) + x,
                (y + 1) * (n + 1) + x + 1,
                y * (n + 1) + x + 1,
            ];
            let points = [
                Vec2::new(x as f32, y as f32),
                Vec2::new(x as f32, y as f32 + 1.),
                Vec2::new(x as f32 + 1., y as f32 + 1.),
                Vec2::new(x as f32 + 1., y as f32),
            ]
            .map(|q| Vec3::new(40. + q.x * step, -0.11, 40. + q.y * step));
            for i in [0, 1, 2, 0, 2, 3] {
                sea.positions.push(points[i].to_array());
                sea.normals.push([0., 1., 0.]);
                sea.colors.push([colors[ids[i]], 0., 0., 1.]);
            }
        }
    }
    let uv: Vec<[f32; 2]> = sea
        .positions
        .iter()
        .map(|p| [p[0] * 0.65, p[2] * 0.65])
        .collect();
    let tangents = vec![[1., 0., 0., -1.]; uv.len()];
    let ocean_mesh = sea
        .mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
    parent.spawn((
        Mesh3d(meshes.add(ocean_mesh)),
        MeshMaterial3d(ocean.0.clone()),
        crate::ocean::Water,
        bevy::light::NotShadowCaster,
    ));
    // A single joined ribbon: shared endpoint tangents prevent seams and round cell caps.
    let key = |p: Vec2| (p.x.to_bits(), p.y.to_bits());
    let mut nodes = BTreeMap::<(u32, u32), (Vec2, f32, f32)>::new();
    for &(a, b, width) in &land.water {
        let direction = (b - a).normalize_or_zero();
        for p in [a, b] {
            let node = nodes.entry(key(p)).or_default();
            node.0 += direction;
            node.1 = node.1.max(width);
        }
        let downstream = nodes.get(&key(b)).map_or(0., |n| n.2);
        nodes.entry(key(a)).or_default().2 = downstream + a.distance(b);
    }
    let downstream_nodes: BTreeSet<_> = land.water.iter().map(|(_, b, _)| key(*b)).collect();
    for (k, node) in &mut nodes {
        if !downstream_nodes.contains(k) {
            node.1 = 0.002; // Tributaries begin as narrow springs, never square blue ends.
        }
    }
    let mut channel = Batch::default();
    let mut river_uv = Vec::new();
    for &(a, b, _) in &land.water {
        let na = nodes[&key(a)];
        let nb = nodes[&key(b)];
        let length = a.distance(b);
        let ta = na.0.normalize_or_zero() * length;
        let tb = nb.0.normalize_or_zero() * length;
        let edge = |t: f32, side: f32| {
            let t2 = t * t;
            let t3 = t2 * t;
            let centre = a * (2. * t3 - 3. * t2 + 1.)
                + ta * (t3 - 2. * t2 + t)
                + b * (-2. * t3 + 3. * t2)
                + tb * (t3 - t2);
            let tangent = (a * (6. * t2 - 6. * t)
                + ta * (3. * t2 - 4. * t + 1.)
                + b * (-6. * t2 + 6. * t)
                + tb * (3. * t2 - 2. * t))
                .normalize_or_zero();
            let width = na.1 + (nb.1 - na.1) * t;
            let q = centre + Vec2::new(-tangent.y, tangent.x) * width * side;
            Vec3::new(q.x, land.height(q) + 0.004, q.y)
        };
        for step in 0..4 {
            let t0 = step as f32 / 4.;
            let t1 = (step + 1) as f32 / 4.;
            let q = [edge(t0, -1.), edge(t0, 1.), edge(t1, 1.), edge(t1, -1.)];
            let da = na.2 + (nb.2 - na.2) * t0;
            let db = na.2 + (nb.2 - na.2) * t1;
            channel.triangle([q[0], q[1], q[2]], Color::WHITE);
            channel.triangle([q[0], q[2], q[3]], Color::WHITE);
            river_uv.extend([[0., da], [1., da], [1., db], [0., da], [1., db], [0., db]]);
        }
    }
    if !river_uv.is_empty() {
        parent.spawn((
            Mesh3d(
                meshes.add(
                    channel
                        .mesh()
                        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, river_uv),
                ),
            ),
            MeshMaterial3d(ocean.1.clone()),
            bevy::light::NotShadowCaster,
        ));
    }
    // Land: the smooth coastline polygons textured from one baked surface image.
    if !land.islands.is_empty() {
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for island in &land.islands {
            lo = lo.min(island.low);
            hi = hi.max(island.high);
        }
        let extent = hi - lo;
        let baked = std::time::Instant::now();
        let (baked_image, bake_inputs) =
            bake.unwrap_or_else(|| crate::surface::bake(land, lo, extent));
        let texture = images.add(baked_image);
        info!(
            ms = baked.elapsed().as_millis() as u64,
            "ground: surface baked"
        );
        let surface = materials.add(StandardMaterial {
            base_color_texture: Some(texture),
            perceptual_roughness: 1.,
            reflectance: 0.05,
            ..default()
        });
        let mut positions = Vec::new();
        let mut uvs = Vec::new();
        for island in &land.islands {
            let flat: Vec<_> = island
                .ring
                .iter()
                .flat_map(|p| [p.x as f64, p.y as f64])
                .collect();
            if let Ok(indices) = earcutr::earcut(&flat, &[], 2) {
                for t in indices.chunks_exact(3) {
                    let mut tri = [island.ring[t[0]], island.ring[t[1]], island.ring[t[2]]];
                    if (tri[1] - tri[0]).perp_dot(tri[2] - tri[0]) > 0. {
                        tri.swap(1, 2);
                    }
                    for p in tri {
                        positions.push([p.x, 0.18, p.y]);
                        let uv = (p - lo) / extent;
                        uvs.push([uv.x, uv.y]);
                    }
                }
            }
        }
        let normals = vec![[0., 1., 0.]; positions.len()];
        parent.spawn((
            Mesh3d(
                meshes.add(
                    Mesh::new(
                        PrimitiveTopology::TriangleList,
                        RenderAssetUsages::default(),
                    )
                    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
                    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
                    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs),
                ),
            ),
            MeshMaterial3d(surface.clone()),
        ));
        info!(
            ms = clock.elapsed().as_millis() as u64,
            "ground: terrain before relief"
        );
        // Interior relief: a lit heightfield that meets the flat coast polygon at sea level.
        let cell = (extent.x * extent.y / 90_000.).sqrt().clamp(0.1, 0.3);
        let cols = (extent.x / cell).ceil() as usize + 1;
        let rows = (extent.y / cell).ceil() as usize + 1;
        if cols * rows < 300_000 {
            // Grid heights and normals once; chunks below slice it.
            let mut verts: Vec<Option<([f32; 3], [f32; 3])>> = vec![None; cols * rows];
            for y in 0..rows {
                for x in 0..cols {
                    let p = lo + Vec2::new(x as f32, y as f32) * cell;
                    if land.shore(p) > 0.025 && land.land_at(p).is_some() {
                        let h = land.natural_height(p);
                        let e = cell * 0.5;
                        let n = Vec3::new(
                            land.natural_height(p - Vec2::X * e)
                                - land.natural_height(p + Vec2::X * e),
                            e * 6.,
                            land.natural_height(p - Vec2::Y * e)
                                - land.natural_height(p + Vec2::Y * e),
                        )
                        .normalize();
                        verts[y * cols + x] = Some(([p.x, h + 0.0015, p.y], n.to_array()));
                    }
                }
            }
            info!(
                ms = clock.elapsed().as_millis() as u64,
                "ground: relief vertices"
            );
            let land_arc = std::sync::Arc::new(land.clone());
            let mut infos = Vec::new();
            for cy in (0..rows - 1).step_by(CHUNK_CELLS) {
                for cx in (0..cols - 1).step_by(CHUNK_CELLS) {
                    let (x1, y1) = (
                        (cx + CHUNK_CELLS).min(cols - 1),
                        (cy + CHUNK_CELLS).min(rows - 1),
                    );
                    let chunk_lo = lo + Vec2::new(cx as f32, cy as f32) * cell;
                    let chunk_ext = Vec2::new((x1 - cx) as f32, (y1 - cy) as f32) * cell;
                    let mut index = vec![u32::MAX; (x1 - cx + 1) * (y1 - cy + 1)];
                    let (mut pos, mut nor): (Vec<[f32; 3]>, Vec<[f32; 3]>) =
                        (Vec::new(), Vec::new());
                    let (mut uv_low, mut uv_high): (Vec<[f32; 2]>, Vec<[f32; 2]>) =
                        (Vec::new(), Vec::new());
                    for y in cy..=y1 {
                        for x in cx..=x1 {
                            if let Some((p, n)) = verts[y * cols + x] {
                                index[(y - cy) * (x1 - cx + 1) + (x - cx)] = pos.len() as u32;
                                pos.push(p);
                                nor.push(n);
                                let g = (Vec2::new(p[0], p[2]) - lo) / extent;
                                uv_low.push([g.x, g.y]);
                                let l = (Vec2::new(p[0], p[2]) - chunk_lo) / chunk_ext;
                                uv_high.push([l.x, l.y]);
                            }
                        }
                    }
                    let mut tris = Vec::new();
                    let width = x1 - cx + 1;
                    for y in 0..(y1 - cy) {
                        for x in 0..(x1 - cx) {
                            let c = [
                                index[y * width + x],
                                index[y * width + x + 1],
                                index[(y + 1) * width + x + 1],
                                index[(y + 1) * width + x],
                            ];
                            if c.contains(&u32::MAX) {
                                continue;
                            }
                            tris.extend([c[0], c[2], c[1], c[0], c[3], c[2]]);
                        }
                    }
                    if tris.is_empty() {
                        continue;
                    }
                    let mut make = |uv: Vec<[f32; 2]>| {
                        meshes.add(
                            Mesh::new(
                                PrimitiveTopology::TriangleList,
                                RenderAssetUsages::default(),
                            )
                            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos.clone())
                            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor.clone())
                            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
                            .with_inserted_indices(bevy::mesh::Indices::U32(tris.clone())),
                        )
                    };
                    let (low_mesh, high_mesh) = (make(uv_low), make(uv_high));
                    let entity = parent
                        .spawn((Mesh3d(low_mesh.clone()), MeshMaterial3d(surface.clone())))
                        .id();
                    infos.push(ChunkInfo {
                        centre: chunk_lo + chunk_ext * 0.5,
                        low: chunk_lo,
                        extent: chunk_ext,
                        entity,
                        low_mesh,
                        high_mesh,
                        near: None,
                    });
                }
            }
            parent.commands().insert_resource(GroundTiles {
                chunks: infos,
                land: land_arc,
                bake: std::sync::Arc::new(bake_inputs),
                fallback: surface.clone(),
                tasks: Vec::new(),
            });
        }
        // Drifting clouds: one soft translucent sheet above the land; no shadows cast.
        let cloud_material = materials.add(StandardMaterial {
            base_color_texture: Some(images.add(crate::surface::clouds())),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        let middle = (lo + hi) * 0.5;
        let size = extent.max_element() * 1.5;
        parent.spawn((
            Mesh3d(meshes.add(Rectangle::new(size, size))),
            MeshMaterial3d(cloud_material),
            Transform::from_xyz(middle.x, 1.6, middle.y)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            bevy::light::NotShadowCaster,
            Cloud { home: middle },
        ));
    }
    // One continuous surface: cliffs and the coastal lip exist only where there is water.
    for (a, b) in &land.coast {
        let q = [
            Vec3::new(a.x, 0.1, a.y),
            Vec3::new(b.x, 0.1, b.y),
            Vec3::new(b.x, 0.18, b.y),
            Vec3::new(a.x, 0.18, a.y),
        ];
        batch.triangle([q[0], q[1], q[2]], Color::srgb_u8(150, 132, 96));
        batch.triangle([q[0], q[2], q[3]], Color::srgb_u8(150, 132, 96));
    }
    for (a, b) in &land.coast {
        batch.line(*a, *b, 0.03, 0.181, Color::srgb_u8(206, 192, 146));
    }
    // Administrative boundaries are overlays on the landscape, never changes in height.
    let mut glow = Batch::default();
    for border in &land.borders {
        if border.national {
            // Country border: a soft warm halo under a bright double line.
            glow.line_on(
                land,
                border.a,
                border.b,
                0.065,
                0.008,
                Color::srgba(1., 0.9, 0.62, 0.10),
            );
            glow.line_on(
                land,
                border.a,
                border.b,
                0.04,
                0.009,
                Color::srgba(1., 0.92, 0.68, 0.18),
            );
            glow.line_on(
                land,
                border.a,
                border.b,
                0.034,
                0.004,
                Color::srgba(1., 0.95, 0.78, 0.55),
            );
            batch.line_on(
                land,
                border.a,
                border.b,
                0.017,
                0.018,
                Color::srgb_u8(255, 218, 157),
            );
        } else {
            glow.line_on(
                land,
                border.a,
                border.b,
                0.05,
                0.003,
                Color::srgba(0., 0., 0., 0.10),
            );
            batch.line_on(
                land,
                border.a,
                border.b,
                0.011,
                0.005,
                Color::srgb_u8(143, 145, 124),
            );
        }
    }
    // Foam where sea meets land, just outside the lip.
    for (i, (a, b)) in land.coast.iter().enumerate() {
        glow.line(*a, *b, 0.05, 0.1795, Color::srgba(0.86, 0.97, 0.95, 0.3));
        // Country-coloured halo straddling the coast, like a painted territorial edge.
        let t = land.coast_tint[i].map(|v| f32::from(v) / 255. * 0.6 + 0.4);
        glow.line(*a, *b, 0.035, 0.1797, Color::srgba(t[0], t[1], t[2], 0.3));
    }
    parent.spawn((
        Mesh3d(meshes.add(glow.mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        })),
    ));
    parent.spawn((
        Mesh3d(meshes.add(batch.mesh())),
        MeshMaterial3d(material.clone()),
    ));
}
#[derive(Component)]
pub struct CoarseDistrict(usize);
#[derive(Component)]
pub struct DetailedDistrict(usize);
#[derive(Default)]
pub struct TownStream {
    key: Option<(CountryId, u64, u64)>,
    live: BTreeSet<usize>,
}

/// Detailed Kenney districts are limited to the six nearest visible towns. At
/// national scale, one batched roof mesh per town preserves the population footprint.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn stream_towns(
    mut commands: Commands,
    game: Res<Game>,
    rig: Res<camera::Rig>,
    land: Res<Land>,
    models: Res<Models>,
    kit: Res<crate::kit::Kit>,
    clearing: Res<crate::clearing::Clearing>,
    detailed: Query<(Entity, &DetailedDistrict)>,
    mut coarse: Query<(&CoarseDistrict, &mut Visibility), Without<DetailedDistrict>>,
    mut cache: Local<TownStream>,
) {
    let clear = (game.ground_country == game.sim.world.player()).then_some(clearing.as_ref());
    let key = (
        game.ground_country,
        game.scene_revision,
        clear.map_or(0, |c| c.revision),
    );
    if cache.key != Some(key) {
        for (entity, _) in &detailed {
            commands.entity(entity).despawn();
        }
        cache.live.clear();
        cache.key = Some(key);
    }
    let mut nearest: Vec<_> = land
        .districts
        .iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let distance = d.centre.distance(Vec2::new(rig.target.x, rig.target.z));
            (game.detail && rig.shown <= 6. && distance < rig.shown * 1.5 + d.half)
                .then_some((i, distance))
        })
        .collect();
    nearest.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let wanted: BTreeSet<_> = nearest.into_iter().take(6).map(|v| v.0).collect();
    for (entity, district) in &detailed {
        if !wanted.contains(&district.0) {
            commands.entity(entity).despawn();
        }
    }
    // At most two new districts per frame, nearest first, so entering Ground or
    // panning into a city spreads its model spawning instead of one long frame.
    let mut fresh: Vec<_> = wanted.difference(&cache.live).copied().collect();
    fresh.sort_by(|a, b| {
        let d = |i: usize| {
            land.districts[i]
                .centre
                .distance(Vec2::new(rig.target.x, rig.target.z))
        };
        d(*a).total_cmp(&d(*b)).then(a.cmp(b))
    });
    let deferred: BTreeSet<usize> = fresh.iter().skip(2).copied().collect();
    for &index in fresh.iter().take(2) {
        commands
            .spawn((
                Transform::default(),
                Visibility::default(),
                DetailedDistrict(index),
            ))
            .with_children(|root| {
                district_scenery(
                    root,
                    &land,
                    &land.districts[index],
                    land.towns.get(index),
                    &models,
                    &kit,
                    clear,
                )
            });
    }
    let wanted: BTreeSet<usize> = wanted.difference(&deferred).copied().collect();
    for (district, mut visibility) in &mut coarse {
        // Beyond close range only capitals keep their blocks: hundreds of small
        // towns' boxes otherwise read as a pale speckle across the whole country.
        let capital = land.towns.get(district.0).is_some_and(|t| t.capital);
        let blocks = land.districts.get(district.0).map_or(0, |d| d.blocks.len());
        let far = rig.shown
            > if capital {
                30.
            } else if blocks >= 6 {
                20.
            } else {
                10.
            };
        visibility.set_if_neq(if far || wanted.contains(&district.0) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    cache.live = wanted;
}

fn district_scenery(
    parent: &mut ChildSpawnerCommands,
    land: &Land,
    district: &crate::towns::District,
    town: Option<&Town>,
    models: &Models,
    kit: &crate::kit::Kit,
    clearing: Option<&crate::clearing::Clearing>,
) {
    let (people, tier) = town.map_or((0, 0), |t| (t.people, t.tier));
    let put =
        |parent: &mut ChildSpawnerCommands, key: &str, at: Vec2, y: f32, yaw: f32, scale: f32| {
            kit.get(key).spawn(
                parent,
                Transform::from_xyz(at.x, y, at.y)
                    .with_scale(Vec3::splat(scale))
                    .with_rotation(Quat::from_rotation_y(yaw)),
            );
        };
    let hash =
        |p: Vec2, salt: u32| crate::scatter::hash((p.x * 613.) as i32, (p.y * 619.) as i32, salt);
    for lot in &district.lots {
        if lot.park {
            if clearing.is_some_and(|c| c.contains(lot.at)) {
                continue;
            }
            models.get("oak").spawn(
                parent,
                Transform::from_xyz(lot.at.x, land.height(lot.at) + 0.004, lot.at.y)
                    .with_scale(Vec3::splat(0.027)),
            );
            // A low fence round the park and a ring of street trees round its oak.
            let ground = land.height(lot.at) + 0.004;
            for k in 0..4 {
                let edge = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_2);
                put(
                    parent,
                    "suburban/fence-low",
                    lot.at + edge * 0.03,
                    ground,
                    edge.x.atan2(edge.y) + std::f32::consts::FRAC_PI_2,
                    0.045,
                );
            }
            for k in 0..4 {
                let at = lot.at + Vec2::from_angle(k as f32 * 1.571 + 0.4) * 0.024;
                let key = ["suburban/tree-large", "suburban/tree-small"][k % 2];
                if clearing.is_some_and(|c| c.contains(at)) {
                    continue;
                }
                kit.get(key).spawn(
                    parent,
                    Transform::from_xyz(at.x, land.height(at) + 0.004, at.y)
                        .with_scale(Vec3::splat(0.05)),
                );
            }
        } else {
            let transform = Transform::from_xyz(lot.at.x, lot.base + 0.002, lot.at.y)
                .with_scale(Vec3::splat(lot.scale))
                .with_rotation(Quat::from_rotation_y(lot.yaw));
            match lot.model.strip_prefix("kit:") {
                Some(key) => {
                    let roofed = lot
                        .roof
                        .checked_sub(1)
                        .and_then(|r| crate::kit::ROOFS.get(usize::from(r)))
                        .zip(key.strip_prefix("suburban/"))
                        .and_then(|(name, f)| {
                            kit.models.get(format!("suburban-{name}/{f}").as_str())
                        });
                    roofed
                        .unwrap_or_else(|| kit.get(key))
                        .spawn(parent, transform);
                }
                None => models.get(lot.model).spawn(parent, transform),
            }
            // Most suburban gardens have a Kenney garden tree behind the house and a
            // driveway out front.
            let house = lot.model.starts_with("kit:suburban/");
            let roll = hash(lot.at, 23);
            let garden_at = lot.at - lot.front * 0.042 + lot.front.perp() * (roll - 0.35) * 0.06;
            if house && roll < 0.7 && clearing.is_none_or(|c| !c.contains(garden_at)) {
                let at = garden_at;
                let key = if roll < 0.35 {
                    "suburban/tree-large"
                } else {
                    "suburban/tree-small"
                };
                kit.get(key).spawn(
                    parent,
                    Transform::from_xyz(at.x, lot.base + 0.002, at.y)
                        .with_scale(Vec3::splat(lot.scale)),
                );
            }
            if house {
                // Driveway to one side, a stepping-stone path, a side fence, a planter.
                let side = lot.front.perp();
                let drive = if roll < 0.5 {
                    "suburban/driveway-long"
                } else {
                    "suburban/driveway-short"
                };
                let y = lot.base + 0.0035;
                put(
                    parent,
                    drive,
                    lot.at + lot.front * 0.032 + side * 0.014,
                    y,
                    lot.yaw,
                    lot.scale,
                );
                put(
                    parent,
                    "suburban/path-stones-short",
                    lot.at + lot.front * 0.034 - side * 0.006,
                    y,
                    lot.yaw,
                    lot.scale,
                );
                // A fence along one side lot line, clear of the house walls.
                if roll < 0.6 {
                    put(
                        parent,
                        "suburban/fence-1x3",
                        lot.at + side * 0.031,
                        lot.base + 0.002,
                        // The fence's long X axis already runs front to back at `yaw`.
                        lot.yaw,
                        0.047,
                    );
                }
                if roll > 0.6 {
                    put(
                        parent,
                        "suburban/planter",
                        lot.at + lot.front * 0.03 - side * 0.02,
                        y,
                        lot.yaw,
                        lot.scale,
                    );
                }
            }
            // Shopfronts: awnings over the pavement, café parasols in front.
            let shop =
                lot.model.starts_with("kit:commercial/building-") || lot.model.starts_with("shop-");
            if shop {
                let front = lot.at + lot.front * 0.028;
                let awning = [
                    "commercial/detail-awning-wide",
                    "commercial/detail-awning",
                    "commercial/detail-overhang",
                ][(roll * 30.) as usize % 3];
                put(parent, awning, lot.at, lot.base + 0.002, lot.yaw, lot.scale);
                if roll < 0.5 {
                    let parasol = if roll < 0.25 {
                        "commercial/detail-parasol-a"
                    } else {
                        "commercial/detail-parasol-b"
                    };
                    for k in [-1., 1.] {
                        put(
                            parent,
                            parasol,
                            front + lot.front.perp() * 0.012 * k,
                            lot.base + 0.0035,
                            lot.yaw,
                            lot.scale * 0.8,
                        );
                    }
                }
            }
        }
    }
    // Parked cars along the kerbs: sedans, vans and the odd bin lorry.
    for tile in &district.roads {
        let Some(next) = [IVec2::X, IVec2::Y]
            .into_iter()
            .find_map(|step| district.roads.iter().find(|r| r.cell == tile.cell + step))
        else {
            continue;
        };
        let roll = hash(tile.at, 31);
        if roll > 0.45 {
            continue;
        }
        let dir = (next.at - tile.at).normalize_or_zero();
        let side = if roll < 0.22 { 1. } else { -1. };
        let at = tile.at.lerp(next.at, 0.3 + roll) + dir.perp() * side * 0.008;
        let yaw = dir.x.atan2(dir.y);
        let street = land.height(at) + 0.014;
        // Big cities run trams down the middle of some streets, on embedded rails.
        if people >= 1_000_000 && tier >= 2 && roll < 0.06 {
            let mid = tile.at.lerp(next.at, 0.5);
            let tram = [
                "train/train-tram-modern",
                "train/train-tram-classic",
                "train/train-tram-round",
            ][(tile.cell.x.unsigned_abs() + tile.cell.y.unsigned_abs()) as usize % 3];
            put(
                parent,
                "train/railroad-rail-straight",
                tile.at,
                street,
                yaw,
                tile.at.distance(next.at) / 4.,
            );
            put(parent, tram, mid, street + 0.359 * 0.008, yaw, 0.008);
            continue;
        }
        let rich = tier >= 3;
        let key = match (roll * 1000.) as u32 % 20 {
            0 => "car/garbage-truck",
            1 => "car/ambulance",
            2 => "car/police",
            3 if people >= 500_000 => "car/firetruck",
            4..=6 if people >= 300_000 => "car/taxi",
            7 | 8 => "car/van",
            9 => "car/delivery-flat",
            10 | 11 if rich => "car/suv-luxury",
            12 if rich => "car/sedan-sports",
            13 | 14 => "car/hatchback-sports",
            _ => "car/sedan",
        };
        // Car origins sit 0.3 above the wheels' lowest point.
        put(parent, key, at, street + 0.3 * 0.0055, yaw, 0.0055);
    }
}

fn scenery(
    parent: &mut ChildSpawnerCommands,
    land: &Land,
    models: &Models,
    materials: &mut Assets<StandardMaterial>,
    meshes: &mut Assets<Mesh>,
    material: &Handle<StandardMaterial>,
) {
    let local_material = materials.add(StandardMaterial {
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let mut streets = Batch::default();
    // Roads share the same terrain-draped geometry at every zoom. Opaque overlap
    // avoids the repeated round caps that appeared in the old texture bake.
    for road in &land.roads {
        for pair in road.windows(2) {
            if [pair[0], pair[1], (pair[0] + pair[1]) * 0.5]
                .iter()
                .all(|p| land.land_at(*p).is_some())
                && !land.wet((pair[0] + pair[1]) * 0.5)
            {
                // Highways: kerbed asphalt with a pale centre line.
                streets.line_on(
                    land,
                    pair[0],
                    pair[1],
                    0.048,
                    0.012,
                    Color::srgb_u8(150, 148, 140),
                );
                streets.line_on(
                    land,
                    pair[0],
                    pair[1],
                    0.038,
                    0.014,
                    Color::srgb_u8(74, 77, 82),
                );
                streets.line_on(
                    land,
                    pair[0],
                    pair[1],
                    0.003,
                    0.0152,
                    Color::srgb_u8(214, 206, 170),
                );
            }
        }
    }
    for (index, district) in land.districts.iter().enumerate() {
        // Villages appear only up close: at national scale they read as speckle.
        let village = land.towns.get(index).is_some_and(|t| t.village);
        let mut coarse = Batch::default();
        let mut local_roads = Batch::default();
        for tile in &district.roads {
            for step in [IVec2::X, IVec2::Y] {
                if let Some(next) = district.roads.iter().find(|r| r.cell == tile.cell + step) {
                    // Pavement either side of a grey asphalt street.
                    local_roads.line_on(
                        land,
                        tile.at,
                        next.at,
                        0.036,
                        0.013,
                        Color::srgb_u8(182, 180, 172),
                    );
                    local_roads.line_on(
                        land,
                        tile.at,
                        next.at,
                        0.025,
                        0.014,
                        Color::srgb_u8(92, 95, 100),
                    );
                }
            }
        }
        for lot in district.lots.iter().filter(|_| !village) {
            if !lot.park {
                local_roads.line_on(
                    land,
                    lot.at,
                    lot.entrance,
                    0.009,
                    0.015,
                    Color::srgb_u8(170, 167, 158),
                );
                // Gardens round houses, paving round urban blocks.
                let paved = lot.model.starts_with("urban-")
                    || lot.model.starts_with("kit:commercial/")
                    || lot.model.starts_with("shop-");
                let (top, side_color) = if paved {
                    (Color::srgb_u8(128, 127, 121), Color::srgb_u8(112, 111, 106))
                } else {
                    (Color::srgb_u8(84, 116, 60), Color::srgb_u8(74, 102, 54))
                };
                let side = lot.front.perp() * 0.033;
                // Pads fade with the minor streets so far zoom shows no paving grid.
                local_roads.cuboid(
                    lot.at - side,
                    lot.at + side,
                    0.064,
                    lot.bottom - 0.004,
                    lot.base + 0.003,
                    top,
                    side_color,
                );
            }
        }

        parent.spawn((
            Mesh3d(meshes.add(local_roads.mesh())),
            MeshMaterial3d(local_material.clone()),
            LocalStreets,
        ));
        // From afar a town is its street blocks, each one solid built-up slab with the
        // streets as gaps: a dot per house read as a speckled cloud.
        let town = land.towns.get(index);
        let arid = town.is_some_and(|t| t.arid);
        let tier = town.map_or(0, |t| t.tier);
        for (n, block) in district.blocks.iter().enumerate().filter(|_| !village) {
            let roll = crate::scatter::hash(index as i32, n as i32, 61);
            let corners = [
                block.a + (block.b - block.a).perp().normalize_or_zero() * block.width * 0.5,
                block.a - (block.b - block.a).perp().normalize_or_zero() * block.width * 0.5,
                block.b + (block.b - block.a).perp().normalize_or_zero() * block.width * 0.5,
                block.b - (block.b - block.a).perp().normalize_or_zero() * block.width * 0.5,
            ];
            let heights = corners.map(|p| land.height(p));
            let low = heights.iter().copied().fold(f32::MAX, f32::min);
            let high = heights.iter().copied().fold(f32::MIN, f32::max);
            let rise = if block.tall {
                0.05 + 0.05 * roll
            } else if block.urban > 0.5 {
                0.014 + 0.008 * roll
            } else {
                0.006 + 0.004 * roll
            };
            let shade = |c: [u8; 3]| {
                let k = 0.96 + 0.08 * roll;
                Color::srgb_u8(
                    (c[0] as f32 * k).min(255.) as u8,
                    (c[1] as f32 * k).min(255.) as u8,
                    (c[2] as f32 * k).min(255.) as u8,
                )
            };
            // Muted, close to the ground's value, so a city reads as one built-up patch.
            let top = if block.urban > 0.5 {
                [112, 112, 108]
            } else if arid {
                [164, 150, 124]
            } else if tier <= 1 {
                [118, 106, 90]
            } else {
                [124, 100, 86]
            };
            coarse.cuboid(
                block.a,
                block.b,
                block.width,
                low - 0.004,
                high + rise,
                shade(top),
                shade([top[0] - 14, top[1] - 14, top[2] - 14]),
            );
        }
        parent.spawn((
            Mesh3d(meshes.add(coarse.mesh())),
            MeshMaterial3d(material.clone()),
            CoarseDistrict(index),
        ));
    }
    // Civic squares and a bounded landmark distinguish the derived national capitals.
    for town in land.towns.iter().filter(|t| t.capital) {
        let c = town.centre;
        let corners = [
            Vec2::new(-0.075, -0.075),
            Vec2::new(-0.075, 0.075),
            Vec2::new(0.075, 0.075),
            Vec2::new(0.075, -0.075),
        ]
        .map(|p| c + p);
        if corners
            .iter()
            .all(|p| land.belongs(*p, town.owner) && !land.wet(*p))
        {
            let v = corners.map(|p| Vec3::new(p.x, land.height(p) + 0.008, p.y));
            let paving = Color::srgb_u8(172, 158, 130);
            streets.triangle([v[0], v[1], v[2]], paving);
            streets.triangle([v[0], v[2], v[3]], paving);
            let h = land.height(c) + 0.01;
            models.get("shop-a").spawn(
                parent,
                Transform::from_xyz(c.x, h, c.y).with_scale(Vec3::splat(0.075)),
            );
        }
    }
    // Harbours are drawn by `props` (quay, ships, cranes, container yard).
    // Timber bridges where a road crosses a river: deck, side rails and posts.
    for bridge in &land.bridges {
        let (a, b) = (
            bridge.at - bridge.dir * bridge.length * 0.5,
            bridge.at + bridge.dir * bridge.length * 0.5,
        );
        // A river bridge needs a bank at both ends; never a pier out over the sea.
        if land.land_at(a).is_none() || land.land_at(b).is_none() || land.open_sea(bridge.at) {
            continue;
        }
        let (ha, hb) = (land.height(a), land.height(b));
        let deck = (ha + hb) * 0.5 + 0.022;
        let side = bridge.dir.perp();
        streets.cuboid(
            a,
            b,
            0.075,
            deck - 0.012,
            deck,
            Color::srgb_u8(168, 132, 88),
            Color::srgb_u8(110, 84, 56),
        );
        for sign in [-1_f32, 1.] {
            let off = side * sign * 0.038;
            streets.cuboid(
                a + off,
                b + off,
                0.008,
                deck,
                deck + 0.026,
                Color::srgb_u8(122, 92, 60),
                Color::srgb_u8(84, 62, 40),
            );
            for k in 0..=4 {
                let p = a.lerp(b, k as f32 / 4.) + off;
                streets.cuboid(
                    p,
                    p + bridge.dir * 0.008,
                    0.012,
                    deck - 0.03,
                    deck + 0.034,
                    Color::srgb_u8(92, 68, 44),
                    Color::srgb_u8(70, 52, 34),
                );
            }
        }
    }
    parent.spawn((
        Mesh3d(meshes.add(streets.mesh())),
        MeshMaterial3d(material.clone()),
    ));
}
pub fn facility_sites(w: &World, land: &Land) -> Vec<(ProvinceId, Build, Vec2)> {
    let mut result = Vec::new();
    for p in w.provinces.iter().filter(|p| p.owner == w.player()) {
        let at = camera::ground_position(w, p.id);
        let mut center = land.nearest(Vec2::new(at.x, at.z), p.id, 0.3);
        // Works sit beyond the province's largest built-up area, not inside its streets.
        if let Some(town) = land
            .towns
            .iter()
            .filter(|t| {
                t.province == p.id && !t.village && t.centre.distance(center) < t.reach() + 0.65
            })
            .max_by_key(|t| t.people)
        {
            let away = (center - town.centre).normalize_or(Vec2::X);
            center = land.nearest(town.centre + away * (town.reach() + 0.15), p.id, 0.3);
        }
        let mut index = 0;
        for industry in Industry::ALL {
            for _ in 0..p.industries[industry.index()].min(12) {
                let desired = center
                    + Vec2::new(
                        if index % 2 == 0 { 0.65 } else { -0.65 },
                        0.7 + (index / 2) as f32 * 0.6,
                    );
                let point = land.nearest_open(desired, p.id, 0.21);
                result.push((p.id, Build::Industry(industry), point));
                index += 1;
            }
        }
        for k in 0..p.schools.min(4) {
            let desired = center + Vec2::new(-1.6 - f32::from(k) * 0.6, -0.8);
            result.push((p.id, Build::School, land.nearest_open(desired, p.id, 0.21)));
        }
        for k in 0..p.universities.min(2) {
            let desired = center + Vec2::new(1.6 + f32::from(k) * 0.7, -0.9);
            result.push((
                p.id,
                Build::University,
                land.nearest_open(desired, p.id, 0.21),
            ));
        }
        if p.grid_level > 0 {
            result.push((
                p.id,
                Build::Grid,
                land.nearest_open(center + Vec2::Y * 2.5, p.id, 0.15),
            ));
        }
    }
    result
}
pub fn model_key(build: Build) -> &'static str {
    match build {
        Build::Industry(Industry::Farm) => "wheat",
        Build::Industry(Industry::Mine) => "rock",
        Build::Industry(Industry::FoodWorks) => "food-works",
        Build::Industry(Industry::SteelWorks) => "steel-works",
        Build::Industry(Industry::ToolWorks) => "tools-works",
        Build::MachineToolWorkshop | Build::Port | Build::IndustrialPark => "tools-works",
        Build::RoadAccess => "urban-building-f",
        Build::MilitaryBase => "urban-building-f",
        Build::Grid | Build::PowerPlant(_) => "power",
        Build::School => "urban-building-f",
        Build::University => "urban-building-h",
        // The wider catalogue reuses the prototype's five building families until
        // each industry has its own model.
        Build::Industry(i) => match (i.source(), i.tier()) {
            (statecraft_sim::Source::Land, _) => "wheat",
            (statecraft_sim::Source::Deposit(_) | statecraft_sim::Source::Quarry, _) => "rock",
            (_, statecraft_sim::Tier::Basic) => "food-works",
            (_, statecraft_sim::Tier::Industrial) => "steel-works",
            _ => "tools-works",
        },
    }
}
pub fn setup(
    mut commands: Commands,
    game: Res<Game>,
    ocean: Res<crate::ocean::OceanSurface>,
    models: Res<Models>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let started = std::time::Instant::now();
    let land = Land::from_world_for(&game.sim.world, game.ground_country);
    info!(
        ms = started.elapsed().as_millis() as u64,
        islands = land.islands.len(),
        coast = land.coast.len(),
        "ground: land built"
    );
    let material = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    commands
        .spawn((Transform::default(), Visibility::default(), GroundRoot))
        .with_children(|root| {
            terrain(
                root,
                &land,
                &mut meshes,
                &mut materials,
                &mut images,
                &material,
                &ocean,
                None,
                None,
            );
            let t = std::time::Instant::now();
            scenery(root, &land, &models, &mut materials, &mut meshes, &material);
            info!(ms = t.elapsed().as_millis() as u64, "ground: scenery built");
        });
    let t = std::time::Instant::now();
    let scatter = crate::scatter::generate(&land);
    info!(
        ms = t.elapsed().as_millis() as u64,
        placements = scatter.len(),
        "ground: scatter built"
    );
    crate::scatter::install(&mut commands, scatter, 0);
    commands.insert_resource(land);
    commands.init_resource::<GroundCache>();
    commands.init_resource::<crate::scatter::Streamed>();
}
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync(
    mut commands: Commands,
    mut game: ResMut<Game>,
    land: Option<Res<Land>>,
    ocean: Res<crate::ocean::OceanSurface>,
    models: Res<Models>,
    mut cache: ResMut<GroundCache>,
    mut roots: Query<(Entity, Has<Facilities>, &mut Visibility), With<GroundRoot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut tinted: Local<BTreeSet<bevy::asset::AssetId<StandardMaterial>>>,
) {
    // A finished background build replaces the board. Everything projected onto
    // it (props, facilities, routes) follows through a new scene revision.
    let finished = cache
        .pending
        .as_mut()
        .and_then(|p| bevy::tasks::block_on(bevy::tasks::poll_once(&mut p.task)));
    if let Some(prepared) = finished {
        let viewed = cache.pending.take().map(|p| p.viewed);
        for (entity, _, _) in &mut roots {
            commands.entity(entity).despawn();
        }
        let Prepared {
            land: next,
            scatter,
            sea,
            bake,
        } = prepared;
        let material = materials.add(StandardMaterial {
            unlit: true,
            ..default()
        });
        commands
            .spawn((Transform::default(), Visibility::default(), GroundRoot))
            .with_children(|root| {
                terrain(
                    root,
                    &next,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                    &material,
                    &ocean,
                    Some(sea),
                    bake,
                );
                scenery(root, &next, &models, &mut materials, &mut meshes, &material);
            });
        game.scene_revision += 1;
        crate::scatter::install(&mut commands, scatter, game.scene_revision);
        commands.insert_resource(next);
        cache.owner = viewed;
        cache.revision = game.scene_revision;
        return;
    }
    // A new focus far across a large nation moves the fixed-scale board.
    let moved = land
        .as_ref()
        .is_some_and(|l| l.frame != camera::ground_frame(&game.sim.world, game.ground_country));
    let game = game.into_inner();
    let w = &game.sim.world;
    let viewed = game.ground_country;
    let signature: Vec<_> = w
        .provinces
        .iter()
        .filter(|p| p.owner == viewed)
        .map(|p| {
            (
                p.industries,
                p.construction.as_ref().map(|c| c.build),
                p.construction.as_ref().map_or(0, |c| c.days_left),
            )
        })
        .collect();
    let rebuild = cache.owner.is_some()
        && (cache.owner != Some(viewed) || cache.revision != game.scene_revision || moved);
    if rebuild && cache.pending.is_none() {
        // The old board stays until the new one is ready; a loading card covers it.
        let stage = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let world = w.clone();
        let progress = stage.clone();
        let focus = camera::ground_focus(w, viewed).unwrap_or(game.selected);
        cache.pending = Some(Pending {
            task: bevy::tasks::AsyncComputeTaskPool::get()
                .spawn(async move { prepare(world, viewed, progress) }),
            stage,
            name: w.provinces[focus.0 as usize].name.clone(),
            viewed,
        });
    }
    for (_, _, mut v) in &mut roots {
        v.set_if_neq(if game.detail {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if cache.pending.is_none() {
        cache.owner = Some(viewed);
        cache.revision = game.scene_revision;
    }
    cache.signature = signature;
    // Recolour only presentation materials; the original CC0 files remain unchanged.
    for (key, model) in &models.entries {
        for (part, (_, handle)) in model.parts.iter().enumerate() {
            if tinted.contains(&handle.id()) {
                continue;
            }
            if let Some(mut mat) = materials.get_mut(handle) {
                mat.metallic = 0.;
                mat.perceptual_roughness = 1.;
                mat.unlit = false;
                // Buildings keep their original Kenney colormap (roofs, walls, windows);
                // only nature models are repainted to match the terrain palette.
                if !matches!(*key, "oak" | "palm" | "wheat" | "rock") {
                    mat.base_color = Color::srgb(0.82, 0.70, 0.54);
                    tinted.insert(handle.id());
                    continue;
                }
                mat.base_color_texture = None;
                let rgb = match (*key, part) {
                    ("oak" | "palm", 0) => [87, 131, 84],
                    ("oak" | "palm", _) => [121, 107, 74],
                    ("wheat", 0) => [156, 164, 93],
                    ("wheat", _) => [122, 140, 74],
                    ("rock", _) => [125, 125, 106],
                    ("house-a", _) => [185, 182, 160],
                    ("house-b", _) => [160, 169, 152],
                    ("house-c", _) => [197, 188, 166],
                    (_, 0) => [168, 173, 155],
                    (_, _) => [102, 112, 104],
                };
                mat.base_color = Color::srgb_u8(rgb[0], rgb[1], rgb[2]);
                tinted.insert(handle.id());
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tile_streaming_settles_when_more_tiles_are_in_range_than_the_limit() {
        // Sixty tiles all inside the radius: more than TILE_LIMIT can be sharp.
        let distances: Vec<f32> = (0..60).map(|i| i as f32 * 0.25).collect();
        let radius = 20.;
        let mut sharp = vec![false; distances.len()];
        let mut bakes = 0;
        for frame in 0..200 {
            let (evict, wanted) = plan_tiles(&distances, &sharp, &[], radius, true);
            for i in evict {
                sharp[i] = false;
            }
            // Bakes finish instantly here; the real system starts at most three per frame.
            for i in wanted.into_iter().take(3) {
                sharp[i] = true;
                if frame >= 20 {
                    bakes += 1;
                }
            }
        }
        assert_eq!(bakes, 0, "tiles kept being re-baked after settling");
        assert_eq!(sharp.iter().filter(|s| **s).count(), TILE_LIMIT);
        assert!(
            sharp[..TILE_LIMIT].iter().all(|s| *s),
            "nearest tiles are sharp"
        );
        let (evict, wanted) = plan_tiles(&distances, &sharp, &[], radius, false);
        assert_eq!(evict.len(), TILE_LIMIT);
        assert!(wanted.is_empty());
    }
    #[test]
    fn settlements_stay_inside_their_country_and_dem_edges_are_continuous() {
        for name in ["Swahilia", "Zanzibar", "Nordmark"] {
            let mut w = statecraft_sim::earth_world();
            let owner = w.countries.iter().find(|c| c.name == name).unwrap().id;
            w.lead(owner).unwrap();
            let before = w.clone();
            let land = Land::from_world(&w);
            assert_eq!(w, before, "presentation generation changed the world");
            for (town, district) in land.towns.iter().zip(&land.districts) {
                for lot in &district.lots {
                    for x in [-0.038, 0., 0.038] {
                        for y in [-0.038, 0., 0.038] {
                            let p = lot.at + lot.front * x + lot.front.perp() * y;
                            assert!(
                                land.belongs(p, town.owner),
                                "{name}: plot crosses owner at {p:?}"
                            );
                        }
                    }
                }
                for road in &district.roads {
                    assert!(
                        land.belongs(road.at, town.owner),
                        "{name}: street crosses owner"
                    );
                }
            }
            if name == "Swahilia" {
                for border in land.borders.iter().filter(|b| b.national) {
                    let p = (border.a + border.b) * 0.5;
                    let side = (border.b - border.a).normalize_or_zero().perp() * 0.001;
                    if land.shore(p) > 0.5 {
                        assert!(
                            (land.height(p - side) - land.height(p + side)).abs() < 0.025,
                            "terrain tears across national border at {p:?}"
                        );
                    }
                }
                for lon in [36., 41.] {
                    for lat in [-8., -6., -4.] {
                        let p = Vec2::splat(100.)
                            + (Vec2::new(lon / 4., -lat / 4.) - land.frame.0) / land.frame.1 * 18.;
                        let a = land.natural_height(p - Vec2::X * 0.0001);
                        let b = land.natural_height(p + Vec2::X * 0.0001);
                        assert!(
                            (a - b).abs() < 0.002,
                            "DEM coverage seam at {lon},{lat}: {a} / {b}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn foreign_ground_uses_visited_nation_without_changing_player() {
        let world = statecraft_sim::earth_world();
        let led = world.player();
        let congo = world
            .countries
            .iter()
            .find(|c| c.name == "Congo")
            .expect("Congo exists")
            .id;
        assert_ne!(congo, led);
        let land = Land::from_world_for(&world, congo);
        assert_eq!(land.viewed, Some(congo));
        for province in world.provinces.iter().filter(|p| p.owner == congo) {
            let map = Vec2::new(province.center[0] as f32, province.center[1] as f32) / 100.;
            let expected = camera::ground_projection_for(&world, congo, map);
            assert!(
                land.project(map)
                    .distance(Vec2::new(expected.x, expected.z))
                    < 1e-5
            );
            assert!(land.geo(land.project(map)).distance(map) < 1e-5);
        }
        assert!(
            land.islands
                .iter()
                .any(|i| world.provinces[i.province.0 as usize].owner == congo)
        );
        assert!(land.towns.iter().any(|town| town.owner == congo));
        assert_eq!(world.player(), led, "inspection must not change government");
    }

    #[test]
    fn coastal_contours_form_real_land_and_keep_islands_separate() {
        let w = statecraft_sim::earth_world();
        let land = Land::from_world(&w);
        assert!(land.islands.len() >= 2);
        assert!(land.islands.iter().all(|i| area(&i.ring).abs() > 0.025));
        assert!(land.province(Vec2::new(-500., -500.)).is_none());
    }
}
#[cfg(test)]
mod continuity {
    use super::*;
    #[test]
    fn congo_ground_is_one_surface_with_neighbours_and_coast_only_walls() {
        let mut w = statecraft_sim::earth_world();
        let congo = w.countries.iter().find(|c| c.name == "Congo").unwrap().id;
        w.lead(congo).unwrap();
        let land = Land::from_world(&w);
        let owned = land
            .islands
            .iter()
            .filter(|i| w.provinces[i.province.0 as usize].owner == congo)
            .count();
        let foreign = land.islands.len() - owned;
        assert!(owned >= 10, "all Congo provinces are present");
        assert!(foreign > 0, "neighbouring land continues past the border");
        // Borders between provinces are boundaries to draw, not coast to build cliffs on.
        assert!(!land.borders.is_empty());
        assert!(land.coast.len() < land.islands.iter().map(|i| i.ring.len()).sum::<usize>());
        // A point in the middle of the country resolves to a province and is far from any coast.
        let centre = Vec2::splat(100.);
        assert!(land.province(centre).is_some());
        assert!(land.clearance(centre) > 1.);
    }
}

/// Minor streets recede into the terrain at national scale, using one shared material.
#[derive(Component)]
pub struct LocalStreets;
pub fn fade_streets(
    rig: Res<camera::Rig>,
    query: Query<&MeshMaterial3d<StandardMaterial>, With<LocalStreets>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let alpha = 1. - smooth_step(4., 12., rig.shown);
    if let Some(handle) = query.iter().next()
        && let Some(mut material) = materials.get_mut(&handle.0)
    {
        material.base_color = Color::WHITE.with_alpha(alpha);
    }
}

#[derive(Component)]
pub struct GroundLoading;
#[derive(Component)]
pub struct GroundLoadingText;
#[derive(Component)]
pub struct GroundLoadingFill;

/// A loading card while a new board is built in the background: where you are
/// going, the current step and a bar that eases toward it.
pub fn loading_card(
    mut commands: Commands,
    cache: Res<GroundCache>,
    time: Res<Time>,
    card: Query<Entity, With<GroundLoading>>,
    mut text: Query<&mut Text, With<GroundLoadingText>>,
    mut fill: Query<&mut Node, With<GroundLoadingFill>>,
    mut shown: Local<f32>,
) {
    use crate::ui::{INK, INK2};
    let Some(pending) = &cache.pending else {
        for entity in &card {
            commands.entity(entity).despawn();
        }
        *shown = 0.;
        return;
    };
    let stage = pending.stage.load(std::sync::atomic::Ordering::Relaxed);
    let step = [
        "Shaping the land",
        "Planting forests and fields",
        "Charting the coast",
        "Painting the ground",
        "Placing towns and roads",
    ][(stage as usize).min(PREPARE_STEPS as usize)];
    // The bar creeps within the current step, so it never looks stuck.
    let target = ((stage as f32 + 0.85) / (PREPARE_STEPS as f32 + 1.)).min(1.);
    *shown += (target - *shown) * (1. - (-time.delta_secs() * 1.5).exp());
    let line = format!("{step}  ·  {}%", (*shown * 100.) as u32);
    if card.is_empty() {
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::BLACK.with_alpha(0.55)),
                GlobalZIndex(60),
                GroundLoading,
            ))
            .with_children(|back| {
                back.spawn((
                    Node {
                        width: px(420),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(12),
                        padding: UiRect::all(px(24)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(16)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.055, 0.065, 0.085, 0.97)),
                    BorderColor::all(Color::srgba(0.96, 0.75, 0.32, 0.45)),
                ))
                .with_children(|c| {
                    c.spawn((
                        Text::new(format!("Travelling to {}", pending.name)),
                        TextFont::from_font_size(22.),
                        TextColor(INK),
                    ));
                    c.spawn((
                        Text::new(line.clone()),
                        TextFont::from_font_size(13.),
                        TextColor(INK2),
                        GroundLoadingText,
                    ));
                    c.spawn((
                        Node {
                            width: percent(100),
                            height: px(8),
                            border_radius: BorderRadius::all(px(4)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::WHITE.with_alpha(0.08)),
                    ))
                    .with_children(|bar| {
                        bar.spawn((
                            Node {
                                width: percent(0),
                                height: percent(100),
                                border_radius: BorderRadius::all(px(4)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.96, 0.75, 0.32)),
                            GroundLoadingFill,
                        ));
                    });
                });
            });
        return;
    }
    for mut t in &mut text {
        if t.0 != line {
            t.0.clone_from(&line);
        }
    }
    for mut node in &mut fill {
        node.width = percent(*shown * 100.);
    }
}
