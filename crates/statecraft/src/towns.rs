//! Town street plans, inter-town roads and bridges. Presentation only: none of this
//! creates population, capacity or freight; it draws where existing settlements sit.
use crate::{ground::Land, scatter::hash};
use bevy::prelude::*;

#[derive(Clone, Copy)]
pub struct Street {
    pub a: Vec2,
    pub b: Vec2,
    pub town: usize,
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
/// Longest run of dry points along a candidate segment.
fn clip(land: &Land, a: Vec2, b: Vec2) -> Option<(Vec2, Vec2)> {
    const N: usize = 14;
    let mut best: Option<(usize, usize)> = None;
    let mut start = None;
    for i in 0..=N {
        let ok = dry(land, a.lerp(b, i as f32 / N as f32));
        match (ok, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if best.is_none_or(|(x, y)| i - 1 - s > y - x) {
                    best = Some((s, i - 1));
                }
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start
        && best.is_none_or(|(x, y)| N - s > y - x)
    {
        best = Some((s, N));
    }
    let (s, e) = best?;
    let (p, q) = (
        a.lerp(b, s as f32 / N as f32),
        a.lerp(b, e as f32 / N as f32),
    );
    (p.distance(q) > 0.2).then_some((p, q))
}
fn plan_streets(land: &Land) -> Vec<Street> {
    let mut out = Vec::new();
    for (ti, t) in land.towns.iter().enumerate() {
        let seed = (t.centre.x * 97. + t.centre.y * 31.) as i32 + i32::from(t.province.0);
        let angle = hash(seed, 3, 1) * std::f32::consts::PI;
        let dir = Vec2::new(angle.cos(), angle.sin());
        let side = dir.perp();
        let reach = t.reach();
        let c = t.centre;
        let mut cands = vec![(c - dir * reach * 1.15, c + dir * reach * 1.15)];
        for k in [-1., 1.] {
            cands.push((
                c + side * k * 0.27 - dir * reach * 0.8,
                c + side * k * 0.27 + dir * reach * 0.8,
            ));
        }
        for x in [-0.45_f32, 0., 0.45] {
            let mid = c + dir * x * reach;
            cands.push((mid - side * reach * 0.62, mid + side * reach * 0.62));
        }
        if t.count >= 60 {
            // Larger towns: extra parallel streets and a ring road around the core.
            for k in [-2., 2.] {
                cands.push((
                    c + side * k * 0.27 - dir * reach * 0.6,
                    c + side * k * 0.27 + dir * reach * 0.6,
                ));
            }
            for x in [-0.9_f32, 0.9] {
                let mid = c + dir * x * reach;
                cands.push((mid - side * reach * 0.5, mid + side * reach * 0.5));
            }
            let ring = reach * 0.8;
            for i in 0..8 {
                let (a0, a1) = (
                    i as f32 / 8. * std::f32::consts::TAU,
                    (i + 1) as f32 / 8. * std::f32::consts::TAU,
                );
                cands.push((
                    c + Vec2::new(a0.cos(), a0.sin()) * ring,
                    c + Vec2::new(a1.cos(), a1.sin()) * ring,
                ));
            }
        }
        if t.count < 28 {
            cands.truncate(4);
        }
        for (a, b) in cands {
            if let Some((p, q)) = clip(land, a, b) {
                out.push(Street {
                    a: p,
                    b: q,
                    town: ti,
                });
            }
        }
    }
    out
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
fn spoilage(land: &Land, c: Vec2, reach: f32) -> f32 {
    let mut bad = 0;
    let mut total = 0;
    for ring in [0.4_f32, 0.8, 1.2] {
        for k in 0..12 {
            let a = k as f32 / 12. * std::f32::consts::TAU;
            let p = c + Vec2::new(a.cos(), a.sin()) * reach * ring;
            total += 1;
            if !dry(land, p) {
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
        let mut best = (spoilage(land, t.centre, reach), 0., t.centre);
        for step in 1..=10 {
            let r = step as f32 * 0.14;
            for k in 0..16 {
                let a = k as f32 / 16. * std::f32::consts::TAU + step as f32 * 0.3;
                let c = t.centre + Vec2::new(a.cos(), a.sin()) * r;
                if land.land_at(c) != Some(t.province) || !dry(land, c) {
                    continue;
                }
                let score = spoilage(land, c, reach) + r * 0.08;
                if score < best.0 + best.1 {
                    best = (spoilage(land, c, reach), r * 0.08, c);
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
    land.streets = plan_streets(land);
    land.bridges = plan_bridges(land);
}
/// A house lot on a street frontage.
pub struct Lot {
    pub at: Vec2,
    pub yaw: f32,
    pub model: usize,
    pub scale: f32,
}
const HOUSES: [&str; 11] = [
    "house-a", "house-b", "house-c", "house-d", "house-e", "house-f", "house-g", "house-h",
    "house-i", "house-j", "house-k",
];
pub fn model_name(index: usize) -> &'static str {
    match index {
        0 => "shop-a",
        1 => "shop-b",
        2 => "shop-c",
        n => HOUSES[(n - 3) % HOUSES.len()],
    }
}
/// Houses on both sides of each street, grown outward from the centre, facing the street.
pub fn lots(land: &Land, town: usize) -> Vec<Lot> {
    let t = &land.towns[town];
    let mut cand: Vec<(f32, Lot)> = Vec::new();
    for (si, s) in land
        .streets
        .iter()
        .enumerate()
        .filter(|(_, s)| s.town == town)
    {
        let len = s.a.distance(s.b);
        let dir = (s.b - s.a) / len.max(1e-4);
        let side = dir.perp();
        let theta = dir.y.atan2(dir.x);
        let mut along = 0.06;
        let mut n = 0;
        while along < len {
            for sign in [-1_f32, 1.] {
                let h = |salt: i32| hash(si as i32 * 131 + n * 7 + salt, sign as i32 + 4, 9);
                let setback = 0.05 + h(1) * 0.015;
                let at = s.a + dir * (along + (h(2) - 0.5) * 0.03) + side * sign * setback;
                if !dry(land, at) {
                    continue;
                }
                let d = at.distance(t.centre);
                let model = if d < 0.2 && h(3) < 0.7 {
                    (h(4) * 3.) as usize % 3
                } else {
                    3 + (h(5) * HOUSES.len() as f32) as usize % HOUSES.len()
                };
                let scale = if model < 3 {
                    0.07
                } else {
                    0.056 + h(6) * 0.026
                };
                let yaw =
                    -theta + if sign > 0. { std::f32::consts::PI } else { 0. } + (h(7) - 0.5) * 0.1;
                cand.push((
                    d,
                    Lot {
                        at,
                        yaw,
                        model,
                        scale,
                    },
                ));
            }
            along += 0.085 + hash(si as i32, n, 11) * 0.035;
            n += 1;
        }
    }
    cand.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Lot> = Vec::new();
    for (_, lot) in cand {
        if out.len() >= t.count {
            break;
        }
        if out.iter().all(|o| o.at.distance(lot.at) > 0.068) {
            out.push(lot);
        }
    }
    out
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
