//! Helpers for the East Africa window shared by picking and texture baking.
use bevy::prelude::*;

/// Is a map-space point inside the detailed East Africa window?
pub fn contains(p: Vec2) -> bool {
    (9. ..10.25).contains(&p.x) && (0.75..2.25).contains(&p.y)
}
/// Box-filtered mip chain stored level after level (RGBA8).
pub(crate) fn mip_chain(mut level: Vec<u8>, mut w: usize, mut h: usize) -> (Vec<u8>, u32) {
    let mut all = level.clone();
    let mut count = 1;
    while w > 1 && h > 1 {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(dx, dy)| u32::from(level[((y * 2 + dy) * w + x * 2 + dx) * 4 + c]))
                        .sum();
                    next[(y * nw + x) * 4 + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        all.extend_from_slice(&next);
        level = next;
        (w, h) = (nw, nh);
        count += 1;
    }
    (all, count)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mip_chain_has_every_level() {
        let (data, count) = mip_chain(vec![255; 8 * 4 * 4], 8, 4);
        assert_eq!(count, 3);
        assert_eq!(data.len(), (8 * 4 + 4 * 2 + 2) * 4);
    }
}
