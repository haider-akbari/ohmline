//! Drawn shapes on sheets: line, rectangle, circle / ellipse, curve, polygon and revision
//! cloud, each with its own line width, colour, line type and (closed shapes) fill.
//! Outline geometry, drawing (screen and PDF through the `Pen`), picking and handles.

use crate::model::*;
use crate::render::{Pen, Rgb, INK};

/// Points of a closed or open outline in sheet mm: what is drawn, filled and picked.
pub fn outline(s: &SheetShape) -> (Vec<[f32; 2]>, bool) {
    let p = &s.pts;
    match s.kind {
        _ if p.is_empty() => (vec![], false),
        ShapeKind::Line => (p.clone(), false),
        ShapeKind::Rect => {
            let (lo, hi) = bbox(p);
            (vec![lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]], true)
        }
        ShapeKind::Ellipse => {
            let (lo, hi) = bbox(p);
            let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            let (rx, ry) = ((hi[0] - lo[0]) / 2.0, (hi[1] - lo[1]) / 2.0);
            let n = 72;
            ((0..n).map(|i| {
                let a = std::f32::consts::TAU * i as f32 / n as f32;
                [c[0] + rx * a.cos(), c[1] + ry * a.sin()]
            })
            .collect(), true)
        }
        ShapeKind::Curve => (catmull_rom(p), false),
        ShapeKind::Polygon => (p.clone(), true),
        ShapeKind::Cloud => {
            let poly = if p.len() == 2 {
                let (lo, hi) = bbox(p);
                vec![lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]]
            } else {
                p.clone()
            };
            (cloud(&poly, s.style.width), true)
        }
    }
}

pub fn bbox(p: &[[f32; 2]]) -> ([f32; 2], [f32; 2]) {
    let mut lo = [f32::MAX, f32::MAX];
    let mut hi = [f32::MIN, f32::MIN];
    for q in p {
        lo = [lo[0].min(q[0]), lo[1].min(q[1])];
        hi = [hi[0].max(q[0]), hi[1].max(q[1])];
    }
    (lo, hi)
}

/// A smooth curve through every point (Catmull-Rom), as short straight pieces.
fn catmull_rom(p: &[[f32; 2]]) -> Vec<[f32; 2]> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let at = |i: isize| p[i.clamp(0, p.len() as isize - 1) as usize];
    let mut out = vec![p[0]];
    for i in 0..p.len() as isize - 1 {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 1..=16 {
            let t = k as f32 / 16.0;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3);
            out.push([f(p0[0], p1[0], p2[0], p3[0]), f(p0[1], p1[1], p2[1], p3[1])]);
        }
    }
    out
}

/// A revision cloud: arcs bulging outwards along every edge of the polygon.
pub(crate) fn cloud(poly: &[[f32; 2]], width: f32) -> Vec<[f32; 2]> {
    if poly.len() < 2 {
        return poly.to_vec();
    }
    // the polygon's turning sense tells which side is outside
    let area: f32 = (0..poly.len()).map(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        a[0] * b[1] - b[0] * a[1]
    })
    .sum();
    let out_sign = if area >= 0.0 { -1.0 } else { 1.0 };
    let arc = (4.0 + width * 4.0).clamp(3.0, 20.0);
    let mut pts = vec![];
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if len < 1e-3 {
            continue;
        }
        let n = (len / arc).round().max(1.0) as usize;
        let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        let nrm = [-u[1] * out_sign, u[0] * out_sign];
        let step = len / n as f32;
        for k in 0..n {
            let s0 = [a[0] + u[0] * step * k as f32, a[1] + u[1] * step * k as f32];
            // a half circle over each piece, flattened a little
            for j in 0..10 {
                let t = j as f32 / 10.0;
                let ang = std::f32::consts::PI * t;
                let along = step * (1.0 - ang.cos()) / 2.0;
                let bulge = step * 0.42 * ang.sin();
                pts.push([s0[0] + u[0] * along + nrm[0] * bulge, s0[1] + u[1] * along + nrm[1] * bulge]);
            }
        }
    }
    pts
}

/// Dash pattern (on, off, on, off...) in mm for a line type at line width `w`.
fn pattern(line: LineStyle, w: f32) -> Option<Vec<f32>> {
    let k = (w / 0.35).clamp(1.0, 4.0);
    match line {
        LineStyle::Solid => None,
        LineStyle::Dashed => Some(vec![3.0 * k, 1.5 * k]),
        LineStyle::Dotted => Some(vec![0.3 * k, 1.0 * k]),
        LineStyle::DashDot => Some(vec![5.0 * k, 1.2 * k, 0.5 * k, 1.2 * k]),
    }
}

/// Draw a polyline with a line type that runs on round corners and curves.
pub fn styled_polyline(pen: &mut dyn Pen, pts: &[[f32; 2]], closed: bool, w: f32, line: LineStyle, c: Rgb) {
    if pts.len() < 2 {
        return;
    }
    let Some(pat) = pattern(line, w) else {
        pen.poly(pts, closed, w, c, None);
        return;
    };
    let mut segs: Vec<([f32; 2], [f32; 2])> = pts.windows(2).map(|s| (s[0], s[1])).collect();
    if closed {
        segs.push((*pts.last().unwrap(), pts[0]));
    }
    let (mut k, mut left, mut on) = (0usize, pat[0], true);
    let mut run: Vec<[f32; 2]> = vec![pts[0]];
    for (a, b) in segs {
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let mut t = 0.0;
        while len - t > 1e-5 {
            let d = left.min(len - t);
            t += d;
            left -= d;
            let p = [a[0] + (b[0] - a[0]) * t / len, a[1] + (b[1] - a[1]) * t / len];
            if on {
                run.push(p);
            }
            if left <= 1e-5 {
                if on && run.len() >= 2 {
                    pen.poly(&run, false, w, c, None);
                }
                run.clear();
                on = !on;
                k = (k + 1) % pat.len();
                left = pat[k];
                if on {
                    run.push(p);
                }
            }
        }
    }
    if on && run.len() >= 2 {
        pen.poly(&run, false, w, c, None);
    }
}

/// Draw a shape in its own look (or all in `over` when given: selection, preview).
pub fn draw(s: &SheetShape, pen: &mut dyn Pen, over: Option<Rgb>) {
    let (pts, closed) = outline(s);
    if pts.len() < 2 {
        return;
    }
    let st = &s.style;
    if closed && over.is_none() {
        if let Some(f) = st.fill {
            pen.poly(&pts, true, 0.0, f, Some(f));
        }
    }
    let c = over.unwrap_or(st.color.unwrap_or(INK));
    styled_polyline(pen, &pts, closed, st.width.max(0.05), st.line, c);
}

fn seg_dist(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 < 1e-9 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) };
    ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
}

fn inside(p: [f32; 2], poly: &[[f32; 2]]) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
    }
    c
}

/// Is the point on the shape's line (within `tol` mm), or inside a filled one?
pub fn hit(s: &SheetShape, p: [f32; 2], tol: f32) -> bool {
    let (pts, closed) = outline(s);
    if pts.len() < 2 {
        return false;
    }
    let tol = tol + s.style.width / 2.0;
    let mut near = pts.windows(2).any(|w| seg_dist(p, w[0], w[1]) <= tol);
    if closed {
        near |= seg_dist(p, *pts.last().unwrap(), pts[0]) <= tol;
        near |= s.style.fill.is_some() && inside(p, &pts);
    }
    near
}

/// Handles: the eight box handles of a rectangle / ellipse (and a two-point cloud), else one
/// handle on every point.
pub fn handles(s: &SheetShape) -> Vec<[f32; 2]> {
    // L4: no points, no handles (bbox would be f32::MAX..MIN)
    if s.pts.is_empty() {
        return vec![];
    }
    if s.kind.is_box() || (s.kind == ShapeKind::Cloud && s.pts.len() == 2) {
        let (lo, hi) = bbox(&s.pts);
        crate::geom::rect_handles(lo, hi).to_vec()
    } else {
        s.pts.clone()
    }
}

/// Move handle `i` of the shape as it was (`s0`) to `p`.
pub fn drag_handle(s0: &SheetShape, i: usize, p: [f32; 2]) -> Vec<[f32; 2]> {
    if s0.pts.is_empty() {
        return vec![];
    }
    if s0.kind.is_box() || (s0.kind == ShapeKind::Cloud && s0.pts.len() == 2) {
        let (lo, hi) = bbox(&s0.pts);
        let (lo, hi) = crate::geom::drag_rect(lo, hi, i as u8, p, 0.5);
        vec![lo, hi]
    } else {
        let mut v = s0.pts.clone();
        if let Some(q) = v.get_mut(i) {
            *q = p;
        }
        v
    }
}

/// How many points finish a shape being drawn (None = any number, double-click ends).
pub fn points_needed(kind: ShapeKind) -> Option<usize> {
    match kind {
        ShapeKind::Line | ShapeKind::Rect | ShapeKind::Ellipse => Some(2),
        _ => None,
    }
}

/// The shape being drawn from its clicked points and the cursor. A circle is drawn from its
/// centre: the cursor sets the radius.
pub fn preview(kind: ShapeKind, pts: &[[f32; 2]], cursor: [f32; 2], style: ShapeStyle) -> SheetShape {
    let mut v = pts.to_vec();
    v.push(cursor);
    if kind == ShapeKind::Ellipse && v.len() == 2 {
        v = circle_box(v[0], v[1]);
    }
    SheetShape { id: 0, sheet: 0, kind, pts: v, style, layer: Default::default() }
}

/// The box of a circle round `c` through `p`.
pub fn circle_box(c: [f32; 2], p: [f32; 2]) -> Vec<[f32; 2]> {
    let r = ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt().max(0.25);
    vec![[c[0] - r, c[1] - r], [c[0] + r, c[1] + r]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(kind: ShapeKind, pts: Vec<[f32; 2]>) -> SheetShape {
        SheetShape { id: 1, sheet: 1, kind, pts, style: ShapeStyle::default(), layer: Default::default() }
    }

    #[test]
    fn shapes_outline_pick_and_resize() {
        let r = shape(ShapeKind::Rect, vec![[10.0, 10.0], [30.0, 20.0]]);
        assert_eq!(outline(&r).0.len(), 4);
        assert!(hit(&r, [20.0, 10.1], 0.5) && !hit(&r, [20.0, 15.0], 0.5));
        let mut filled = r.clone();
        filled.style.fill = Some([255, 255, 0]);
        assert!(hit(&filled, [20.0, 15.0], 0.5));
        assert_eq!(handles(&r).len(), 8);
        // the right edge handle widens it
        assert_eq!(drag_handle(&r, 3, [40.0, 15.0]), vec![[10.0, 10.0], [40.0, 20.0]]);
        // a circle from its centre
        let c = preview(ShapeKind::Ellipse, &[[50.0, 50.0]], [55.0, 50.0], ShapeStyle::default());
        assert_eq!(c.pts, vec![[45.0, 45.0], [55.0, 55.0]]);
        assert!(hit(&c, [55.0, 50.0], 0.3) && !hit(&c, [50.0, 50.0], 0.3));
        // a curve passes through its points; a polygon has a handle per point
        let cv = shape(ShapeKind::Curve, vec![[0.0, 0.0], [10.0, 10.0], [20.0, 0.0]]);
        let (o, closed) = outline(&cv);
        assert!(!closed && o.len() > 10 && o.iter().any(|p| (p[0] - 10.0).abs() < 1e-3 && (p[1] - 10.0).abs() < 1e-3));
        assert_eq!(handles(&shape(ShapeKind::Polygon, vec![[0.0, 0.0], [10.0, 0.0], [5.0, 8.0]])).len(), 3);
        // a cloud round a box bulges outwards: all of it lies outside the box or on it
        let cl = shape(ShapeKind::Cloud, vec![[0.0, 0.0], [40.0, 20.0]]);
        let (o, _) = outline(&cl);
        assert!(o.len() > 40);
        assert!(o.iter().all(|p| !(p[0] > 0.5 && p[0] < 39.5 && p[1] > 0.5 && p[1] < 19.5)), "arcs point outwards");
        assert!(o.iter().any(|p| p[1] < -1.0) && o.iter().any(|p| p[1] > 21.0));
    }

    #[test]
    fn line_types_run_round_curves() {
        struct Count(usize);
        impl Pen for Count {
            fn line(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: Rgb) {}
            fn rect(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: Rgb, _: Option<Rgb>) {}
            fn circle(&mut self, _: [f32; 2], _: f32, _: f32, _: Rgb, _: Option<Rgb>) {}
            fn poly(&mut self, _: &[[f32; 2]], _: bool, _: f32, _: Rgb, _: Option<Rgb>) {
                self.0 += 1;
            }
            fn text(&mut self, _: [f32; 2], _: f32, _: &str, _: Align, _: bool, _: Rgb, _: bool) {}
        }
        let pts = [[0.0, 0.0], [45.0, 0.0]];
        let mut c = Count(0);
        styled_polyline(&mut c, &pts, false, 0.35, LineStyle::Dashed, INK);
        assert_eq!(c.0, 10, "45 mm of 3 + 1.5 mm dashes");
        let mut c = Count(0);
        styled_polyline(&mut c, &pts, false, 0.35, LineStyle::Solid, INK);
        assert_eq!(c.0, 1);
    }
}

