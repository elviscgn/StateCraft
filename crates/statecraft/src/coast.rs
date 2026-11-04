//! Presentation-only coastal mask. Saved polygons and offline source grids are untouched.
use bevy::prelude::*;
use statecraft_sim::{ProvinceId, terrain};
use std::sync::OnceLock;
const W: usize = 640;
const H: usize = 768;
const STEP: f64 = 1. / 128.;
fn position(x: usize, y: usize) -> (f64, f64) {
    (36. + (x as f64 + 0.5) * STEP, -3. - (y as f64 + 0.5) * STEP)
}
fn mask() -> &'static [Option<ProvinceId>] {
    static MASK: OnceLock<Vec<Option<ProvinceId>>> = OnceLock::new();
    MASK.get_or_init(|| {
        let cell = |i: usize| -> Option<ProvinceId> {
            let (lon, lat) = position(i % W, i / W);
            if terrain::landcover(lon, lat) == Some(80) {
                return None;
            }
            terrain::province(lon, lat).or_else(|| {
                // Reconcile small source-coast discrepancies only, with stable tie order.
                for radius in 1_i32..=12 {
                    for dy in -radius..=radius {
                        for dx in -radius..=radius {
                            if dx.abs().max(dy.abs()) != radius {
                                continue;
                            }
                            if let Some(id) =
                                terrain::province(lon + dx as f64 * STEP, lat + dy as f64 * STEP)
                            {
                                return Some(id);
                            }
                        }
                    }
                }
                None
            })
        };
        // Rows are independent and the result is order-stable, so split them across threads.
        let threads = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .min(8);
        let rows_per = H.div_ceil(threads);
        let mut out = vec![None; W * H];
        std::thread::scope(|scope| {
            for (k, chunk) in out.chunks_mut(rows_per * W).enumerate() {
                let cell = &cell;
                scope.spawn(move || {
                    for (j, slot) in chunk.iter_mut().enumerate() {
                        *slot = cell(k * rows_per * W + j);
                    }
                });
            }
        });
        out
    })
}
pub fn pick(p: Vec2) -> Option<ProvinceId> {
    let x = ((p.x as f64 * 4. - 36.) / STEP).floor() as usize;
    let y = ((-3. + p.y as f64 * 4.) / STEP).floor() as usize;
    if x < W && y < H {
        mask()[y * W + x]
    } else {
        None
    }
}
pub fn edges(mut emit: impl FnMut(Vec2, Vec2, Option<ProvinceId>, Option<ProvinceId>)) {
    let data = mask();
    let at = |x: usize, y: usize| {
        Vec2::new(
            (36. + x as f64 * STEP) as f32 * 0.25,
            (3. + y as f64 * STEP) as f32 * 0.25,
        )
    };
    for y in 0..H {
        for x in 0..W {
            let a = data[y * W + x];
            if x + 1 < W {
                let b = data[y * W + x + 1];
                if a != b {
                    emit(at(x + 1, y), at(x + 1, y + 1), a, b);
                }
            }
            if y + 1 < H {
                let b = data[(y + 1) * W + x];
                if a != b {
                    emit(at(x, y + 1), at(x + 1, y + 1), a, b);
                }
            }
        }
    }
}

/// Presentation cells from the existing offline coastal mask, shared with picking.
pub fn cells(mut emit: impl FnMut(ProvinceId, [Vec2; 4])) {
    for (i, id) in mask().iter().enumerate() {
        if let Some(id) = id {
            let x = i % W;
            let y = i / W;
            let at = |x: usize, y: usize| {
                Vec2::new(
                    (36. + x as f64 * STEP) as f32 * 0.25,
                    (3. + y as f64 * STEP) as f32 * 0.25,
                )
            };
            emit(
                *id,
                [at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coastal_edges_and_picking_share_identity() {
        let mut count = 0;
        edges(|a, b, left, right| {
            let mid = (a + b) * 0.5;
            let normal = Vec2::new(-(b - a).y, (b - a).x).normalize() * (STEP as f32 * 0.25 * 0.2);
            let hits = [pick(mid + normal), pick(mid - normal)];
            assert!(hits == [left, right] || hits == [right, left]);
            count += 1;
        });
        assert!(count > 1000);
        assert_eq!(pick(Vec2::new(40.5 * 0.25, 6. * 0.25)), None);
        assert!(pick(Vec2::new(39.3 * 0.25, 6.1 * 0.25)).is_some());
    }
}
