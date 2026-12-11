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
    let (x, y) = if rot & MIRROR != 0 { (-p[0], p[1]) } else { (p[0], p[1]) };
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
            assert!((qy[0] + q[0]).abs() < 1e-5 && (qy[1] - q[1]).abs() < 1e-5, "mirror_y {r}");
            assert!((qx[0] - q[0]).abs() < 1e-5 && (qx[1] + q[1]).abs() < 1e-5, "mirror_x {r}");
            assert_eq!(rot_next(rot_next(rot_next(rot_next(r)))), r);
        }
    }
}

/// The eight handle points of a rectangle, clockwise from the top left.
pub fn rect_handles(lo: [f32; 2], hi: [f32; 2]) -> [[f32; 2]; 8] {
    let (mx, my) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
    [[lo[0], lo[1]], [mx, lo[1]], [hi[0], lo[1]], [hi[0], my], [hi[0], hi[1]], [mx, hi[1]], [lo[0], hi[1]], [lo[0], my]]
}

/// Move the edges handle `i` holds to `p`; at least `min` mm wide and high.
pub fn drag_rect(lo: [f32; 2], hi: [f32; 2], i: u8, p: [f32; 2], min: f32) -> ([f32; 2], [f32; 2]) {
    let (mut lo, mut hi) = (lo, hi);
    if matches!(i, 0 | 6 | 7) {
        lo[0] = p[0].min(hi[0] - min);
    }
    if matches!(i, 2 | 3 | 4) {
        hi[0] = p[0].max(lo[0] + min);
    }
    if matches!(i, 0 | 1 | 2) {
        lo[1] = p[1].min(hi[1] - min);
    }
    if matches!(i, 4 | 5 | 6) {
        hi[1] = p[1].max(lo[1] + min);
    }
    (lo, hi)
}

/// Batch connection: wires from every start point running parallel to the `lead` path (an
/// orthogonal polyline starting at `starts[0]`), keeping their spacing round every bend like
/// a ribbon. Each start keeps its side-offset from the lead, measured across the lead's first
/// leg; its wire ends offset the same way from the lead's end.
pub fn ribbon(starts: &[[f32; 2]], lead: &[[f32; 2]]) -> Vec<Vec<[f32; 2]>> {
    // the lead without zero-length legs, straight runs merged
    let mut l: Vec<[f32; 2]> = vec![];
    for p in lead {
        if l.last().map(|q| (q[0] - p[0]).abs() + (q[1] - p[1]).abs() < 1e-4).unwrap_or(false) {
            continue;
        }
        if l.len() >= 2 {
            let (a, b) = (l[l.len() - 2], l[l.len() - 1]);
            let cross = (b[0] - a[0]) * (p[1] - b[1]) - (b[1] - a[1]) * (p[0] - b[0]);
            let dot = (b[0] - a[0]) * (p[0] - b[0]) + (b[1] - a[1]) * (p[1] - b[1]);
            if cross.abs() < 1e-4 && dot > 0.0 {
                *l.last_mut().unwrap() = *p;
                continue;
            }
        }
        l.push(*p);
    }
    if l.len() < 2 {
        return starts.iter().map(|s| vec![*s]).collect();
    }
    let unit = |a: [f32; 2], b: [f32; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let n = (dx * dx + dy * dy).sqrt().max(1e-6);
        [dx / n, dy / n]
    };
    let dirs: Vec<[f32; 2]> = l.windows(2).map(|w| unit(w[0], w[1])).collect();
    let norm = |u: [f32; 2]| [-u[1], u[0]];
    let n0 = norm(dirs[0]);
    starts
        .iter()
        .map(|s| {
            let off = (s[0] - l[0][0]) * n0[0] + (s[1] - l[0][1]) * n0[1];
            let mut path = vec![*s];
            for j in 1..l.len() - 1 {
                let (ua, ub) = (dirs[j - 1], dirs[j]);
                let (na, nb) = (norm(ua), norm(ub));
                // where the two offset legs meet: P + off·na + t·ua lies on P + off·nb + r·ub
                let pa = [l[j][0] + off * na[0], l[j][1] + off * na[1]];
                let pb = [l[j][0] + off * nb[0], l[j][1] + off * nb[1]];
                let den = ua[0] * ub[1] - ua[1] * ub[0];
                let c = if den.abs() < 1e-6 {
                    pb
                } else {
                    let t = ((pb[0] - pa[0]) * ub[1] - (pb[1] - pa[1]) * ub[0]) / den;
                    [pa[0] + t * ua[0], pa[1] + t * ua[1]]
                };
                path.push(c);
            }
            let nl = norm(*dirs.last().unwrap());
            let e = *l.last().unwrap();
            path.push([e[0] + off * nl[0], e[1] + off * nl[1]]);
            path.dedup_by(|a, b| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 1e-4);
            path
        })
        .collect()
}

#[cfg(test)]
mod ribbon_tests {
    use super::ribbon;

    fn close(a: &[[f32; 2]], b: &[[f32; 2]]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3)
    }

    #[test]
    fn parallel_wires_keep_their_spacing_round_bends() {
        // three pins 8 mm apart in a row, the lead goes down 20, right 40, down 20
        let starts = [[0.0, 0.0], [8.0, 0.0], [16.0, 0.0]];
        let lead = [[0.0, 0.0], [0.0, 20.0], [40.0, 20.0], [40.0, 40.0]];
        let r = ribbon(&starts, &lead);
        assert!(close(&r[0], &lead));
        // the wires keep their side: inside the first bend, outside the second; no crossings
        assert!(close(&r[1], &[[8.0, 0.0], [8.0, 12.0], [48.0, 12.0], [48.0, 40.0]]), "{:?}", r[1]);
        assert!(close(&r[2], &[[16.0, 0.0], [16.0, 4.0], [56.0, 4.0], [56.0, 40.0]]), "{:?}", r[2]);
        // straight down: three plain parallel wires
        let r = ribbon(&starts, &[[0.0, 0.0], [0.0, 30.0]]);
        assert!(close(&r[2], &[[16.0, 0.0], [16.0, 30.0]]));
        // staggered pins still start where they are
        let r = ribbon(&[[0.0, 0.0], [8.0, 4.0]], &[[0.0, 0.0], [0.0, 30.0]]);
        assert!(close(&r[1], &[[8.0, 4.0], [8.0, 30.0]]));
    }
}
