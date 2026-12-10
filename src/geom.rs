//! Sheet format, reference grid and symbol transforms.
//!
//! The A3 grid follows the verified border definition of the reference product
//! (DBSYMBRD "DINA3"): columns 1..8 starting at 4.8 mm, first and last 55.2 mm wide,
//! the others 50 mm; rows A..F with 43.7 / 50 mm bands. Converted to a Y-down sheet.

/// Column boundaries in mm (x), 8 columns.
pub const COL_BOUNDS: [f32; 9] = [4.8, 60.0, 110.0, 160.0, 210.0, 260.0, 310.0, 360.0, 415.2];
/// Row boundaries in mm (y, downward), rows A..F.
pub const ROW_BOUNDS: [f32; 7] = [4.8, 48.5, 98.5, 148.5, 198.5, 248.5, 292.2];

/// Orientation code: bits 0-1 = quarter turns clockwise, bit 2 (value 4) = mirrored
/// (symbol flipped left↔right before rotating).
pub const MIRROR: u8 = 4;

/// Next orientation after a quarter turn, keeping the mirror flag.
pub fn rot_next(rot: u8) -> u8 {
    (rot & MIRROR) | ((rot + 1) & 3)
}
/// Mirror on the Y axis (flip left↔right on the sheet).
pub fn mirror_y(rot: u8) -> u8 {
    // flipping on screen = flip local x, with the rotation mirrored too
    let turns = rot & 3;
    let new_turns = (4 - turns) & 3;
    (rot ^ MIRROR) & MIRROR | new_turns
}
/// Mirror on the X axis (flip top↔bottom on the sheet) = Y mirror plus a half turn.
pub fn mirror_x(rot: u8) -> u8 {
    let m = mirror_y(rot);
    (m & MIRROR) | ((m + 2) & 3)
}

/// Rotate a symbol-local point by quarter turns clockwise (Y down), optionally mirrored, and translate.
pub fn xform(p: [f32; 2], rot: u8, at: [f32; 2]) -> [f32; 2] {
    let (x, y) = if rot & MIRROR != 0 {
        (-p[0], p[1])
    } else {
        (p[0], p[1])
    };
    let (rx, ry) = match rot & 3 {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    };
    [rx + at[0], ry + at[1]]
}

pub fn snap(v: f32, grid: f32) -> f32 {
    if grid <= 0.0 {
        v
    } else {
        (v / grid).round() * grid
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mirrors_and_rotations() {
        let p = [3.0, 1.0];
        for r in 0..8u8 {
            assert_eq!(mirror_y(mirror_y(r)), r);
            assert_eq!(mirror_x(mirror_x(r)), r);
            let q = xform(p, r, [0.0, 0.0]);
            // mirror on Y flips x on the sheet, mirror on X flips y
            let qy = xform(p, mirror_y(r), [0.0, 0.0]);
            let qx = xform(p, mirror_x(r), [0.0, 0.0]);
            assert!(
                (qy[0] + q[0]).abs() < 1e-5 && (qy[1] - q[1]).abs() < 1e-5,
                "mirror_y {r}"
            );
            assert!(
                (qx[0] - q[0]).abs() < 1e-5 && (qx[1] + q[1]).abs() < 1e-5,
                "mirror_x {r}"
            );
            assert_eq!(rot_next(rot_next(rot_next(rot_next(r)))), r);
        }
    }
}
