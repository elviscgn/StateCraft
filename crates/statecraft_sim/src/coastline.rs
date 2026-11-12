//! Shared offline coastal land mask for native drawing and paid route validation.
use crate::{ProvinceId, terrain};
use std::sync::OnceLock;
pub const W: usize = 640;
pub const H: usize = 768;
pub const STEP: f64 = 1. / 128.;
fn position(x: usize, y: usize) -> (f64, f64) {
    (36. + (x as f64 + 0.5) * STEP, -3. - (y as f64 + 0.5) * STEP)
}
pub fn mask() -> &'static [Option<ProvinceId>] {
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

/// Fixed-point longitude/latitude in millionths of a degree.
/// One land-mask cell, in millionths of a degree (128 cells a degree).
pub const CELL: i64 = 1_000_000 / 128;
pub fn province_at(lon: i64, lat: i64) -> Option<ProvinceId> {
    let x = ((lon - 36_000_000) * 128).div_euclid(1_000_000);
    let y = ((-3_000_000 - lat) * 128).div_euclid(1_000_000);
    if x >= 0 && y >= 0 && x < W as i64 && y < H as i64 {
        mask()[y as usize * W + x as usize]
    } else {
        None
    }
}
pub fn covers(p: &crate::Province) -> bool {
    !p.geometry.is_empty()
        && p.geometry
            .iter()
            .flat_map(|g| g.rings.iter().flatten())
            .all(|q| {
                (36_000_000..=41_000_000).contains(&q[0])
                    && (-9_000_000..=-3_000_000).contains(&q[1])
            })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detailed_dry_cells_override_the_old_outline_but_water_still_blocks_routes() {
        let w = crate::earth_world();
        let mut checked_dry = false;
        let mut checked_water = false;
        for p in w.provinces.iter().filter(|p| covers(p)) {
            for (i, owner) in mask().iter().enumerate() {
                let lon = 36_000_000 + ((i % W) as i64 * 1_000_000 + 500_000) / 128;
                let lat = -3_000_000 - ((i / W) as i64 * 1_000_000 + 500_000) / 128;
                let old = p
                    .geometry
                    .iter()
                    .any(|g| g.contains([lon as i32, lat as i32]));
                let points = [crate::plant_freight::Point {
                    x: (lon / 4) as i32,
                    z: (-lat / 4) as i32,
                }; 2];
                if *owner == Some(p.id) && !old && !checked_dry {
                    assert!(crate::plant_freight::PlantFreight::check_ground(p, &points).is_ok());
                    checked_dry = true;
                }
                // Route checks forgive one cell of shore, so the water tested
                // has no cell of this province beside it.
                let open_water = (-1i64..=1).all(|dy| {
                    (-1i64..=1).all(|dx| {
                        let (x, y) = ((i % W) as i64 + dx, (i / W) as i64 + dy);
                        x < 0
                            || y < 0
                            || x >= W as i64
                            || mask()
                                .get((y * W as i64 + x) as usize)
                                .is_none_or(|o| *o != Some(p.id))
                    })
                });
                if owner.is_none() && old && open_water && !checked_water {
                    assert!(crate::plant_freight::PlantFreight::check_ground(p, &points).is_err());
                    checked_water = true;
                }
                if checked_dry && checked_water {
                    return;
                }
            }
        }
        assert!(
            checked_dry && checked_water,
            "exercise both coastline discrepancies"
        );
    }
}
