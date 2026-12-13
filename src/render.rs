//! One sheet renderer for screen and PDF, through the `Pen` trait.

use crate::engine::{self, Derived};
use crate::geom::*;
use crate::model::*;

pub type Rgb = [u8; 3];
pub const INK: Rgb = [0, 0, 0];
/// Connection lines are drawn blue, as the E3 help recommends for individual connections.
pub const WIRE: Rgb = [0, 0, 220];
pub const REF_INK: Rgb = [0, 0, 170];
pub const NUM_INK: Rgb = [140, 0, 0];
pub const FRAME_INK: Rgb = [60, 60, 60];

pub trait Pen {
    fn line(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb);
    fn rect(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb, fill: Option<Rgb>);
    fn circle(&mut self, c: [f32; 2], r: f32, w: f32, col: Rgb, fill: Option<Rgb>);
    fn poly(&mut self, pts: &[[f32; 2]], closed: bool, w: f32, c: Rgb, fill: Option<Rgb>);
    /// Text anchored vertically at its middle. `vertical` = rotated 90° (reads bottom→top).
    fn text(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, mono: bool);
    /// Bold text (frame and cover texts); plain text where the pen has no bold.
    fn text_bold(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb) {
        self.text(p, h, s, align, vertical, c, false);
    }
    /// Text in a free-text style (font, bold, italic, underline); `c` is the resolved colour.
    fn text_styled(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, c: Rgb, st: &TextStyle) {
        if st.bold {
            self.text_bold(p, h, s, align, false, c);
        } else {
            self.text(p, h, s, align, false, c, st.font == TextFont::Mono);
        }
        if st.underline && !s.is_empty() {
            let w = styled_text_width(s, h, st);
            let x0 = match align {
                Align::Left => p[0],
                Align::Center => p[0] - w / 2.0,
                Align::Right => p[0] - w,
            };
            self.line([x0, p[1] + h * 0.62], [x0 + w, p[1] + h * 0.62], (h * 0.07).max(0.13), c);
        }
    }
    /// Bitmap image inside `[a, b]` in sheet millimetres (G47).
    fn image(&mut self, a: [f32; 2], b: [f32; 2], img: &EmbeddedImage) {
        let _ = img;
        self.rect(a, b, 0.15, FRAME_INK, None);
    }
    fn dashed(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb) {
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if len < 0.01 {
            return;
        }
        let dash = 1.2;
        let n = (len / dash).floor() as i32;
        for i in (0..n).step_by(2) {
            let t0 = i as f32 * dash / len;
            let t1 = ((i + 1) as f32 * dash / len).min(1.0);
            self.line(
                [a[0] + (b[0] - a[0]) * t0, a[1] + (b[1] - a[1]) * t0],
                [a[0] + (b[0] - a[0]) * t1, a[1] + (b[1] - a[1]) * t1],
                w,
                c,
            );
        }
    }
    fn screen(&self) -> bool {
        false
    }
}

thread_local! {
    /// Line weight of the project being drawn (`Settings::line_weight`), set by `draw_sheet`.
    static LINE_WEIGHT: std::cell::Cell<f32> = const { std::cell::Cell::new(1.25) };
    /// Width of the letters of the texts drawn now (`Settings::text_width`, frame texts their
    /// own), read by the pens.
    static TEXT_WIDTH: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// Width of the letters of the texts being drawn, 1 = the font's own.
pub fn text_width() -> f32 {
    TEXT_WIDTH.with(|w| w.get())
}

/// Draw the texts that follow with this letter width; returns the one before.
pub fn set_text_width(w: f32) -> f32 {
    let w = if w > 0.05 { w } else { 1.0 };
    TEXT_WIDTH.with(|c| c.replace(w))
}

/// Line weights of frames, symbols and wires relative to a 0.25 mm pen: the project's line
/// weight (1.25 by default, 25 % over the pen).
#[allow(non_snake_case)]
pub fn WEIGHT() -> f32 {
    LINE_WEIGHT.with(|w| w.get())
}

/// Use the project's line weight for what is drawn next.
pub fn set_line_weight(p: &Project) {
    let w = if p.settings.line_weight > 0.0 { p.settings.line_weight } else { 1.25 };
    LINE_WEIGHT.with(|c| c.set(w));
    set_text_width(p.settings.text_width);
}

#[allow(non_snake_case)]
fn LW() -> f32 {
    0.25 * WEIGHT()
}

pub fn draw_border(p: &Project, sheet: &Sheet, pen: &mut dyn Pen) {
    let f = p.sheet_frame(sheet.id);
    draw_frame_with_mode(p, sheet, &f, true, pen);
}

/// Render a plot frame `f` for `sheet` (used both by live sheet/PDF rendering and by the Plot Frame Editor preview).
/// When `expand_placeholders` is `false`, `{sheet}`, `{title}`, `{attr:...}` etc. are shown literally as `{...}` tags.
pub fn draw_frame_with_mode(p: &Project, sheet: &Sheet, f: &FrameDef, expand_placeholders: bool, pen: &mut dyn Pen) {
    let cb = f.col_bounds();
    let rb = f.row_bounds();
    let (lo, hi) = (f.frame_lo(), f.frame_hi());
    let size = f.size();
    let (nc, nr) = (cb.len() - 1, rb.len() - 1);
    // a company frame brings its own border, zone marks and notes (imported graphics)
    let own = f.border.is_none();
    if own {
    // the frame runs on the grid; column numbers and row letters sit in the margin outside
    pen.rect(lo, hi, 0.35 * WEIGHT(), FRAME_INK, None);
    for i in 0..nc {
        let (x0, x1) = (cb[i], cb[i + 1]);
        if i > 0 {
            pen.line([x0, 0.0], [x0, lo[1]], 0.18 * WEIGHT(), FRAME_INK);
            pen.line([x0, hi[1]], [x0, size[1]], 0.18 * WEIGHT(), FRAME_INK);
        }
        let cx = (x0 + x1) / 2.0;
        pen.text([cx, lo[1] / 2.0], 2.0, &(i + 1).to_string(), Align::Center, false, FRAME_INK, false);
        pen.text([cx, (hi[1] + size[1]) / 2.0], 2.0, &(i + 1).to_string(), Align::Center, false, FRAME_INK, false);
    }
    for i in 0..nr {
        let (y0, y1) = (rb[i], rb[i + 1]);
        if i > 0 {
            pen.line([0.0, y0], [lo[0], y0], 0.18 * WEIGHT(), FRAME_INK);
            pen.line([hi[0], y0], [size[0], y0], 0.18 * WEIGHT(), FRAME_INK);
        }
        let cy = (y0 + y1) / 2.0;
        let n = f.row_label(i);
        pen.text([lo[0] / 2.0, cy], 2.0, &n, Align::Center, false, FRAME_INK, false);
        pen.text([(hi[0] + size[0]) / 2.0, cy], 2.0, &n, Align::Center, false, FRAME_INK, false);
    }
    }
    // note strip on the left: the legal note written upwards
    let sx = f.area_lo()[0];
    // the Utility cover sheet has its own left panel instead of the note strip (U14)
    let strip = !(f.template == FrameTemplate::Utility && sheet.doc_type == DocType::Cover);
    if own && strip && sx > lo[0] + 0.5 {
        let ty = if sheet.doc_type == DocType::Cover { hi[1] } else { f.title_y() };
        let note_bottom = ty - 12.5;
        pen.line([sx, lo[1]], [sx, ty], 0.3 * WEIGHT(), FRAME_INK);
        pen.line([lo[0], note_bottom], [sx, note_bottom], 0.18 * WEIGHT(), FRAME_INK);
        let note = if expand_placeholders {
            expand_frame_text(p, sheet, &p.attributes.get("Disclaimer").cloned().unwrap_or_default())
        } else {
            "{attr:Disclaimer}".into()
        };
        let lines: Vec<&str> = note.lines().filter(|l| !l.trim().is_empty()).collect();
        let step = 4.6;
        let x_first = (lo[0] + sx) / 2.0 - step * (lines.len() as f32 - 1.0) / 2.0;
        let cy = (lo[1] + note_bottom) / 2.0;
        for (i, l) in lines.iter().enumerate() {
            pen.text([x_first + step * i as f32, cy], 2.0, l, Align::Center, true, INK, false);
        }
        let path = p.attributes.get("File path").cloned().unwrap_or_default();
        if !path.is_empty() {
            pen.text([lo[0] + 3.0, hi[1] - 1.0], 1.5, &path, Align::Left, true, INK, false);
        }
    }
    if sheet.doc_type == DocType::Cover {
        draw_cells_mode(p, sheet, &f.cover_cells, [0.0, 0.0], 1.0, expand_placeholders, pen);
    } else if f.title_h > 0.0 {
        let y0 = f.title_y();
        pen.line([lo[0], y0], [hi[0], y0], 0.35 * WEIGHT(), FRAME_INK);
        let (o, k) = f.title_origin();
        draw_cells_mode(p, sheet, &f.cells, o, k, expand_placeholders, pen);
    }
    draw_frame_extras(p, sheet, f, expand_placeholders, pen);
}

/// Fill a title-block placeholder text from the project and sheet.
pub fn expand_frame_text(p: &Project, sheet: &Sheet, s: &str) -> String {
    expand_depth(p, sheet, s, 0)
}

fn expand_depth(p: &Project, sheet: &Sheet, s: &str, depth: u8) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        out += &rest[..i];
        let Some(j) = rest[i..].find('}') else {
            out += &rest[i..];
            return out;
        };
        let key = &rest[i + 1..i + j];
        let v: String = match key {
            "project" => p.tr(&p.name),
            "order" => p.order_no.clone(),
            "title" => p.tr(&sheet.title),
            // U14: a title "LINE 1 | LINE 2" is drawn in two lines
            "title1" => p.tr(sheet.title.split('|').next().unwrap_or("").trim()),
            "title2" => p.tr(sheet.title.split_once('|').map(|x| x.1.trim()).unwrap_or("")),
            // U14: general notes, one per line or separated by ";", numbered
            "notes" => {
                let n = p.attributes.get("General notes").cloned().unwrap_or_default();
                n.split(['\n', ';']).map(str::trim).filter(|l| !l.is_empty()).enumerate().map(|(i, l)| format!("{}. {}", i + 1, p.tr(l))).collect::<Vec<_>>().join("\n")
            }
            k if k.starts_with("logo:") => format!("{{{k}}}"),
            // the title when it adds something to the document type
            "subtitle" => {
                if sheet.title.trim().eq_ignore_ascii_case(doc_type_name(sheet)) {
                    String::new()
                } else {
                    p.tr(&sheet.title)
                }
            }
            "sheet" => sheet.name.clone(),
            "page" => (p.sheet_index(sheet.id) + 1).to_string(),
            "pages" => p.sheets.len().to_string(),
            "hla" => sheet.hla.clone(),
            "loc" => sheet.loc.clone(),
            "date" => sheet.date.clone(),
            "issue" => sheet.issue.clone(),
            "drawn_by" => sheet.drawn_by.clone(),
            "format" => sheet.paper.unwrap_or(p.frame.paper).name().to_string(),
            "characteristic" => p.tr(&sheet.characteristic),
            "doctype" => p.tr(doc_type_name(sheet)),
            k if k.starts_with("attr:") => {
                // an attribute may itself use placeholders (e.g. {attr:Company} in a notice)
                let v = p.tr(&p.attributes.get(&k[5..]).cloned().unwrap_or_default());
                if depth < 2 && v.contains('{') {
                    expand_depth(p, sheet, &v, depth + 1)
                } else {
                    v
                }
            }
            k if k.starts_with("sattr:") => p.tr(p.sheet_attrs.get(&sheet.id).and_then(|a| a.iter().find(|x| x.name == k[6..])).map(|x| x.value.as_str()).unwrap_or("")),
            k if k.starts_with("tid:") => p.tr(&format!("#{}", &k[4..])),
            k if k.starts_with("symbol:") => format!("{{{k}}}"),
            // {rev1.index} {rev1.text} {rev1.date} {rev1.user} {rev1.checked} {rev1.approved}:
            // releases documented on this sheet, newest first
            k if k.starts_with("rev") && k.contains('.') => {
                let (n, field) = k[3..].split_once('.').unwrap_or(("1", "index"));
                let n: usize = n.parse().unwrap_or(1);
                let h = p.sheet_history(sheet);
                let i = match field {
                    "index" => 0,
                    "text" => 1,
                    "date" => 2,
                    "user" => 3,
                    "checked" => 4,
                    _ => 5,
                };
                h.get(n.saturating_sub(1)).map(|r| r[i].clone()).unwrap_or_default()
            }
            "revision" => p.revisions.last().map(|r| r.index()).unwrap_or_else(|| sheet.issue.clone()),
            k => format!("{{{k}}}"),
        };
        out += &v;
        rest = &rest[i + j + 1..];
    }
    out += rest;
    out
}

pub fn doc_type_name(sheet: &Sheet) -> &'static str {
    match sheet.doc_type {
        DocType::Cover => "Cover Sheet",
        DocType::Schematic => "Schematic Diagram",
        DocType::Report => match sheet.report {
            Some(k) => k.title(),
            None => "List",
        },
    }
}

#[allow(dead_code)]
fn draw_title_block(p: &Project, sheet: &Sheet, pen: &mut dyn Pen) {
    let f = p.sheet_frame(sheet.id);
    if f.title_h <= 0.0 {
        return;
    }
    let (lo, hi) = (f.frame_lo(), f.frame_hi());
    let y0 = f.title_y();
    pen.line([lo[0], y0], [hi[0], y0], 0.35, FRAME_INK);
    let (o, k) = f.title_origin();
    draw_cells_mode(p, sheet, &f.cells, o, k, true, pen);
}

fn draw_styled_seg(pen: &mut dyn Pen, a: [f32; 2], b: [f32; 2], w: f32, style: LineStyle, col: Rgb) {
    match style {
        LineStyle::Solid => pen.line(a, b, w, col),
        LineStyle::Dashed => pen.dashed(a, b, w, col),
        LineStyle::Dotted => dotted(pen, a, b, w, col),
        LineStyle::DashDot => dash_dot(pen, a, b, w, col),
    }
}

fn draw_frame_graphic(g: &FrameGraphic, ox: f32, oy: f32, sx: f32, sy: f32, pen: &mut dyn Pen) {
    let su = (sx + sy) * 0.5;
    let map = |p: [f32; 2]| [ox + p[0] * sx, oy + p[1] * sy];
    match g {
        FrameGraphic::Line { a, b, width, style, color, .. } => {
            let col = color.unwrap_or(FRAME_INK);
            let lw = (width * su * WEIGHT()).clamp(0.08, 5.0);
            draw_styled_seg(pen, map(*a), map(*b), lw, *style, col);
        }
        FrameGraphic::Rect { a, b, width, style, color, fill, .. } => {
            let col = color.unwrap_or(FRAME_INK);
            let lw = (width * su * WEIGHT()).clamp(0.08, 5.0);
            let (ma, mb) = (map(*a), map(*b));
            let lo = [ma[0].min(mb[0]), ma[1].min(mb[1])];
            let hi = [ma[0].max(mb[0]), ma[1].max(mb[1])];
            if *style == LineStyle::Solid {
                pen.rect(lo, hi, lw, col, *fill);
            } else {
                if let Some(fc) = fill {
                    pen.rect(lo, hi, 0.0, *fc, Some(*fc));
                }
                let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]], lo];
                for seg in corners.windows(2) {
                    draw_styled_seg(pen, seg[0], seg[1], lw, *style, col);
                }
            }
        }
        FrameGraphic::Circle { c, r, width, style, color, fill, .. } => {
            let col = color.unwrap_or(FRAME_INK);
            let lw = (width * su * WEIGHT()).clamp(0.08, 5.0);
            let mc = map(*c);
            let mr = (*r * su).max(0.1);
            if *style == LineStyle::Solid && (sx - sy).abs() < 1e-3 {
                pen.circle(mc, mr, lw, col, *fill);
            } else {
                let steps = 32usize;
                let pts: Vec<[f32; 2]> = (0..steps)
                    .map(|i| {
                        let ang = std::f32::consts::TAU * (i as f32 / steps as f32);
                        map([c[0] + r * ang.cos(), c[1] + r * ang.sin()])
                    })
                    .collect();
                if let Some(fc) = fill {
                    pen.poly(&pts, true, 0.0, *fc, Some(*fc));
                }
                for i in 0..steps {
                    draw_styled_seg(pen, pts[i], pts[(i + 1) % steps], lw, *style, col);
                }
            }
        }
        FrameGraphic::Poly { pts, closed, width, style, color, fill, .. } => {
            if pts.len() < 2 {
                return;
            }
            let col = color.unwrap_or(FRAME_INK);
            let lw = (width * su * WEIGHT()).clamp(0.08, 5.0);
            let mpts: Vec<[f32; 2]> = pts.iter().copied().map(map).collect();
            if *style == LineStyle::Solid {
                pen.poly(&mpts, *closed, lw, col, *fill);
            } else {
                if *closed {
                    if let Some(fc) = fill {
                        pen.poly(&mpts, true, 0.0, *fc, Some(*fc));
                    }
                }
                let cnt = if *closed { mpts.len() } else { mpts.len() - 1 };
                for i in 0..cnt {
                    draw_styled_seg(pen, mpts[i], mpts[(i + 1) % mpts.len()], lw, *style, col);
                }
            }
        }
    }
}

fn draw_frame_text_item(
    p: &Project,
    sheet: &Sheet,
    t: &FrameText,
    ox: f32,
    oy: f32,
    sx: f32,
    sy: f32,
    expand_placeholders: bool,
    pen: &mut dyn Pen,
) {
    let su = (sx + sy) * 0.5;
    let pos = [ox + t.x * sx, oy + t.y * sy];
    let size = (t.size * su).clamp(0.8, 50.0);
    let ink = t.color.unwrap_or(INK);
    let content = if !expand_placeholders {
        t.text.clone()
    } else if t.text.contains('{') {
        expand_frame_text(p, sheet, &t.text)
    } else {
        p.tr(&t.text)
    };
    let lines: Vec<&str> = content.lines().collect();
    if lines.iter().all(|l| l.trim().is_empty()) {
        return;
    }
    let step = size * 1.35;
    for (idx, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let lp = if t.vertical {
            [pos[0] + step * idx as f32, pos[1]]
        } else {
            [pos[0], pos[1] + step * idx as f32]
        };
        let before = set_text_width(t.width);
        if t.bold {
            pen.text_bold(lp, size, line, t.align, t.vertical, ink);
        } else {
            pen.text(lp, size, line, t.align, t.vertical, ink, false);
        }
        set_text_width(before);
    }
}

/// Draw custom frame images, DXF groups, vector primitives, and free/attribute texts matching `sheet.doc_type`.
fn draw_frame_extras(p: &Project, sheet: &Sheet, f: &FrameDef, expand_placeholders: bool, pen: &mut dyn Pen) {
    // 1. Embedded raster images (logos, stamps, diagrams)
    for im in &f.images {
        if !im.scope.matches(sheet.doc_type) {
            continue;
        }
        let a = [im.x.min(im.x + im.w), im.y.min(im.y + im.h)];
        let b = [im.x.max(im.x + im.w), im.y.max(im.y + im.h)];
        pen.image(a, b, &im.image);
    }
    // 2. Imported DXF vector groups
    for dg in &f.dxf_groups {
        if !dg.scope.matches(sheet.doc_type) {
            continue;
        }
        let nat = dg.natural_size();
        let sx = dg.w / nat[0].max(0.1);
        let sy = dg.h / nat[1].max(0.1);
        for g in &dg.graphics {
            if g.scope().matches(sheet.doc_type) {
                draw_frame_graphic(g, dg.x, dg.y, sx, sy, pen);
            }
        }
        for t in &dg.texts {
            if t.scope.matches(sheet.doc_type) {
                draw_frame_text_item(p, sheet, t, dg.x, dg.y, sx, sy, expand_placeholders, pen);
            }
        }
    }
    // 3. Custom vector graphics
    for g in &f.graphics {
        if g.scope().matches(sheet.doc_type) {
            draw_frame_graphic(g, 0.0, 0.0, 1.0, 1.0, pen);
        }
    }
    // 4. Standalone texts and placed `{...}` attributes
    for t in &f.texts {
        if t.scope.matches(sheet.doc_type) {
            draw_frame_text_item(p, sheet, t, 0.0, 0.0, 1.0, 1.0, expand_placeholders, pen);
        }
    }
}

/// First-angle projection symbol (truncated cone seen from the side and from the end).
fn draw_projection_symbol(c: [f32; 2], h: f32, pen: &mut dyn Pen) {
    let s = h / 8.0;
    let cone = [[c[0] - 9.0 * s, c[1] - 1.5 * s], [c[0] - 1.5 * s, c[1] - 3.2 * s], [c[0] - 1.5 * s, c[1] + 3.2 * s], [c[0] - 9.0 * s, c[1] + 1.5 * s]];
    pen.poly(&cone, true, 0.2, INK, None);
    pen.line([c[0] - 11.0 * s, c[1]], [c[0] + 0.0 * s, c[1]], 0.13, INK);
    let e = [c[0] + 5.5 * s, c[1]];
    pen.circle(e, 3.2 * s, 0.2, INK, None);
    pen.circle(e, 1.5 * s, 0.2, INK, None);
    pen.line([e[0] - 4.5 * s, e[1]], [e[0] + 4.5 * s, e[1]], 0.13, INK);
}

/// Draw frame cells at `origin` (x scaled by `k`), filling their texts from the project (or showing raw `{...}` placeholders).
fn draw_cells_mode(
    p: &Project,
    sheet: &Sheet,
    cells: &[FrameCell],
    origin: [f32; 2],
    k: f32,
    expand_placeholders: bool,
    pen: &mut dyn Pen,
) {
    for c in cells {
        let a = [origin[0] + c.x * k, origin[1] + c.y];
        let b = [origin[0] + (c.x + c.w) * k, origin[1] + c.y + c.h];
        // a coloured box on its own background (cover panel) needs no outline
        if c.fill.is_some() && c.fill == cells.first().and_then(|f| f.fill) && c.ink.is_some() && !std::ptr::eq(c, &cells[0]) {
            pen.rect(a, b, 0.0, c.fill.unwrap(), c.fill);
        } else {
            pen.rect(a, b, 0.18 * WEIGHT(), FRAME_INK, c.fill);
        }
        let ink = c.ink.unwrap_or(INK);
        let mut top = a[1];
        let cell_label = p.tr(&c.label);
        if !cell_label.is_empty() {
            let lh = (c.size * 0.8).clamp(1.3, 3.0);
            pen.text([a[0] + 1.0, a[1] + lh * 0.9], lh, &cell_label, Align::Left, false, ink, false);
            if c.h > lh * 3.0 {
                top += lh * 1.6;
            }
        }
        // U14: a logo cell shows the image from Project Settings, else the company name
        if let Some(key) = c.value.trim().strip_prefix("{logo:").and_then(|k| k.strip_suffix('}')) {
            if !expand_placeholders {
                pen.text([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], c.size.clamp(0.8, 20.0), c.value.trim(), Align::Center, false, ink, false);
                continue;
            }
            // "{logo:Client?}": nothing when no logo is set; otherwise the company name stands in
            let (key, fallback) = match key.strip_suffix('?') {
                Some(k) => (k, false),
                None => (key, true),
            };
            if let Some(img) = p.logos.get(key) {
                let (bw, bh) = (b[0] - a[0] - 2.0, b[1] - a[1] - 2.0);
                let asp = img.height as f32 / img.width.max(1) as f32;
                let (w, h) = if bw * asp <= bh { (bw, bw * asp) } else { (bh / asp, bh) };
                let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                pen.image([m[0] - w / 2.0, m[1] - h / 2.0], [m[0] + w / 2.0, m[1] + h / 2.0], img);
                continue;
            }
            let name = if fallback && key == "Company" { p.attributes.get("Company").cloned().unwrap_or_default() } else { String::new() };
            if !name.is_empty() {
                pen.text([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], c.size.clamp(0.8, 20.0), &p.tr(&name), Align::Center, false, ink, false);
            }
            continue;
        }
        if c.value.trim() == "{symbol:projection}" {
            draw_projection_symbol([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], (b[1] - a[1]).min(12.0), pen);
            continue;
        }
        let text = if !expand_placeholders {
            c.value.clone()
        } else {
            let expanded = expand_frame_text(p, sheet, &c.value);
            if c.value.contains('{') { expanded } else { p.tr(&expanded) }
        };
        // blank lines keep their space (as in the subject box), but a box of blanks draws nothing
        let lines: Vec<&str> = text.lines().collect();
        if lines.iter().all(|l| l.trim().is_empty()) {
            continue;
        }
        let size = c.size.clamp(0.8, 20.0);
        let step = size * 1.35;
        // a labelled box puts its text under the label, others centre it
        let first_y = if !cell_label.is_empty() && c.h > size * 4.0 { top + size * 1.6 } else { (top + b[1]) / 2.0 - step * (lines.len() as f32 - 1.0) / 2.0 };
        let mut y = first_y;
        // a labelled one-line box writes the value beside the label
        let beside = !cell_label.is_empty() && c.h <= size * 4.0;
        let x_left = if beside { a[0] + 1.0 + cell_label.chars().count() as f32 * (c.size * 0.8).clamp(1.3, 3.0) * 0.6 + 2.0 } else { a[0] + 1.5 };
        for l in lines {
            let max_chars = (((b[0] - x_left.max(a[0])) - 1.0) / (size * 0.6)).max(1.0) as usize;
            let clipped: String = if l.chars().count() > max_chars { l.chars().take(max_chars).collect() } else { l.to_string() };
            if c.center && !beside {
                pen.text([(a[0] + b[0]) / 2.0, y], size, &clipped, Align::Center, false, ink, false);
            } else {
                pen.text([x_left, y], size, &clipped, Align::Left, false, ink, false);
            }
            y += step;
        }
    }
}

/// Field outlines: dash-dot frame with its =assignment +location in the top-left corner.
pub const FIELD_INK: Rgb = [0, 130, 60];
fn draw_fields(p: &Project, sheet_id: Id, pen: &mut dyn Pen) {
    for f in p.fields.values().filter(|f| f.sheet == sheet_id) {
        let lo = [f.lo[0].min(f.hi[0]), f.lo[1].min(f.hi[1])];
        let hi = [f.lo[0].max(f.hi[0]), f.lo[1].max(f.hi[1])];
        let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]], lo];
        let ink = f.color.unwrap_or(FIELD_INK);
        let lw = if f.width > 0.0 { f.width } else { 0.25 };
        for w in corners.windows(2) {
            match f.style {
                LineStyle::DashDot => dash_dot(pen, w[0], w[1], lw, ink),
                LineStyle::Dashed => pen.dashed(w[0], w[1], lw, ink),
                LineStyle::Dotted => dotted(pen, w[0], w[1], lw, ink),
                LineStyle::Solid => pen.line(w[0], w[1], lw, ink),
            }
        }
        // like E³, the tag leaves out what the sheet itself already says
        let (sh_hla, sh_loc) = p.sheet(sheet_id).map(|s| (s.hla.as_str(), s.loc.as_str())).unwrap_or_default();
        let mut tag = String::new();
        if !f.hla.is_empty() && f.hla != sh_hla {
            tag += &format!("{}{}", p.settings.sep_hla, f.hla);
        }
        if !f.loc.is_empty() && f.loc != sh_loc {
            tag += &format!("{}{}", p.settings.sep_loc, f.loc);
        }
        if !f.text.is_empty() {
            tag += &format!("  {}", p.tr(&f.text));
        }
        if !tag.is_empty() {
            // a field with its own outline colour has a black tag, as E³ draws it
            let tc = if f.color.is_some() { INK } else { ink };
            pen.text_bold([lo[0] + 1.2, lo[1] + 2.4], 2.5, &tag, Align::Left, false, tc);
        }
    }
}

fn dotted(pen: &mut dyn Pen, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb) {
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    if len < 0.01 {
        return;
    }
    let at = |t: f32| [a[0] + (b[0] - a[0]) * t / len, a[1] + (b[1] - a[1]) * t / len];
    let mut t = 0.0;
    while t < len {
        pen.line(at(t), at((t + 0.3).min(len)), w, c);
        t += 1.2;
    }
}

fn dash_dot(pen: &mut dyn Pen, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb) {
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    if len < 0.01 {
        return;
    }
    let at = |t: f32| [a[0] + (b[0] - a[0]) * t / len, a[1] + (b[1] - a[1]) * t / len];
    let mut t = 0.0;
    while t < len {
        let e = (t + 5.0).min(len);
        pen.line(at(t), at(e), w, c);
        let d = (e + 1.2).min(len);
        let d2 = (d + 0.5).min(len);
        if d < len {
            pen.line(at(d), at(d2), w, c);
        }
        t = d2 + 1.2;
    }
}

/// Text cut to fit `width` mm at height `h`.
fn fit(s: &str, width: f32, h: f32) -> String {
    let max = ((width - 1.0) / (h * 0.6)).max(1.0) as usize;
    if s.chars().count() > max {
        s.chars().take(max).collect()
    } else {
        s.to_string()
    }
}

/// A page of a generated list.
/// A report sheet draws the data frozen at its last generation (`Project::report_data`);
/// a project without it (an older file) draws the live data.
fn draw_report(p: &Project, d: &Derived, sheet: &Sheet, kind: ReportKind, pen: &mut dyn Pen) {
    use crate::listpages::ReportData;
    let live;
    let data = match p.report_data.get(&kind) {
        Some(data) => data,
        None => {
            live = ReportData::new(p, d, kind);
            &live
        }
    };
    match data {
        ReportData::Contents { heads, releases, rows } => draw_contents(p, sheet, heads, *releases, rows, pen),
        ReportData::Bom { quantity, rows, pages } => {
            // an empty list still shows its (empty) table
            let page_rows = pages.get(sheet.report_page as usize).and_then(|pg| rows.get(pg.start..(pg.start + pg.len).min(rows.len()))).unwrap_or(&[]);
            draw_bom(p, quantity, page_rows, pen);
        }
        ReportData::Terminals { pages } => draw_terminal_page(p, sheet, pages, pen),
        ReportData::Table { title, header, rows } => draw_table(p, sheet, title, header, rows, pen),
    }
}

/// Table of contents: page | description | index modification (one column per release).
fn draw_contents(p: &Project, sheet: &Sheet, heads: &[String], releases: bool, rows: &[crate::listpages::ContentsRow], pen: &mut dyn Pen) {
    let (x0, x_desc, x_idx, x1) = (25.9, 46.0, 166.0, 326.0);
    let (y0, y1, y2) = (24.0, 33.0, 41.4);
    let rh = crate::listpages::TOC_ROW_H;
    let per = crate::listpages::toc_rows_per_page(p);
    let page = sheet.report_page as usize;
    let bottom = y2 + rh * per as f32;
    pen.rect([x0, y0], [x1, bottom], 0.3, INK, None);
    pen.line([x0, y1], [x1, y1], 0.2, INK);
    pen.line([x0, y2], [x1, y2], 0.2, INK);
    pen.line([x_desc, y0], [x_desc, bottom], 0.2, INK);
    pen.line([x_idx, y0], [x_idx, bottom], 0.2, INK);
    pen.text([(x0 + x_desc) / 2.0, (y0 + y1) / 2.0 + 0.4], 4.0, "PAGE", Align::Center, false, INK, false);
    pen.text([(x_desc + x_idx) / 2.0, (y0 + y1) / 2.0 + 0.4], 4.0, "DESCRIPTION", Align::Center, false, INK, false);
    pen.text([(x_idx + x1) / 2.0 - 20.0, (y0 + y1) / 2.0 + 0.4], 4.0, "INDEX MODIFICATION", Align::Center, false, INK, false);
    // index columns: the releases (or A..J before the first release)
    let cw = (x1 - x_idx) / 10.0;
    for (i, h) in heads.iter().enumerate() {
        let x = x_idx + cw * i as f32;
        if i > 0 {
            pen.line([x, y1], [x, bottom], 0.15, INK);
        }
        pen.text([x + cw / 2.0, (y1 + y2) / 2.0], 3.6, h, Align::Center, false, INK, false);
    }
    for r in 0..per {
        let y = y2 + rh * (r + 1) as f32;
        pen.line([x0, y], [x1, y], 0.12, INK);
    }
    for (r, row) in rows.iter().skip(page * per).take(per).enumerate() {
        let yc = y2 + rh * r as f32 + rh / 2.0;
        pen.text([x0 + 3.0, yc], 3.4, &row.page, Align::Left, false, INK, false);
        pen.text([x_desc + 5.0, yc], 3.4, &fit(&row.description, x_idx - x_desc - 5.0, 3.4), Align::Left, false, INK, false);
        for (c, m) in row.marks.iter().enumerate().take(10) {
            if !m.is_empty() {
                pen.text([x_idx + cw * c as f32 + cw / 2.0, yc], if releases { 3.0 } else { 3.4 }, m, Align::Center, false, INK, false);
            }
        }
    }
}

/// Bill of material: quantity line, then one row per article and location.
/// A parts-list page with its rows.
fn draw_bom(p: &Project, qty: &str, rows: &[Vec<String>], pen: &mut dyn Pen) {
    let a = p.frame.area_lo();
    let hi = p.frame.frame_hi();
    pen.text([a[0] + 6.8, a[1] + 5.6], 3.8, &format!("Quantity:  {qty}    Nos."), Align::Left, false, INK, false);
    let top = a[1] + 12.0;
    let rh = crate::listpages::BOM_ROW_H;
    let per = crate::listpages::bom_rows_per_page(p);
    let template = p.settings.bom_layout == BomLayout::Template;
    let xs = if template { [a[0], a[0] + 14.0, a[0] + 28.0, a[0] + 78.0, a[0] + 218.0, a[0] + 268.0, hi[0]] } else { [a[0], 113.2, 135.8, 179.0, 221.9, 364.7, hi[0]] };
    let heads = if template {
        ["Pos", "No.", "Article Number", "Description", "Manufacturer", "Device designation"]
    } else {
        ["(Quantity) Designation", "Location", "Article Number", "Manufacturer", "Description", "HLA"]
    };
    pen.line([a[0], top], [hi[0], top], 0.3, INK);
    let bottom = top + rh * (per as f32 + 1.0);
    for (i, x) in xs.iter().enumerate().skip(1).take(5) {
        let _ = i;
        pen.line([*x, top], [*x, bottom], 0.2, INK);
    }
    for r in 0..=per + 1 {
        let y = top + rh * r as f32;
        pen.line([a[0], y], [hi[0], y], if r <= 1 { 0.3 } else { 0.15 }, INK);
    }
    let th = 3.3;
    for (i, h) in heads.iter().enumerate() {
        pen.text([xs[i] + 1.5, top + rh / 2.0], th, h, Align::Left, false, INK, false);
    }
    for (r, row) in rows.iter().take(per).enumerate() {
        let yc = top + rh * (r as f32 + 1.5);
        if row.len() == 2 && row[0] == "#" {
            // =HLA +Location group header (BOM_1)
            pen.text([xs[2] + 1.5, yc], 3.6, &row[1], Align::Left, false, INK, false);
            continue;
        }
        for (i, cell) in row.iter().enumerate().take(6) {
            pen.text([xs[i] + 1.5, yc], th, &fit(cell, xs[i + 1] - xs[i] - 1.5, th), Align::Left, false, INK, false);
        }
    }
}

/// Terminal list: one strip per page, one column per terminal (the reference's terminal plan).
fn draw_terminal_page(p: &Project, sheet: &Sheet, pages: &[crate::listpages::TermPage], pen: &mut dyn Pen) {
    let Some(tp) = pages.get(sheet.report_page as usize) else { return };
    let x_left = p.frame.area_lo()[0];
    let (x_lab, x_cols) = (54.8, 88.9);
    let cw = crate::listpages::TERM_COL_W;
    let x_end = 371.0;
    let ys = [11.7, 16.8, 21.9, 27.0, 57.9, 119.0, 133.0, 145.8, 160.1, 224.7, 270.0];
    // outline and row lines
    pen.rect([x_left, ys[0]], [x_end, ys[10]], 0.3, INK, None);
    for (i, y) in ys.iter().enumerate().skip(1).take(9) {
        let from = if i <= 3 || i == 9 { x_left } else { x_lab };
        pen.line([from, *y], [x_end, *y], 0.2, INK);
    }
    pen.line([x_lab, ys[0]], [x_lab, ys[9]], 0.2, INK);
    pen.line([x_cols, ys[0]], [x_cols, ys[10]], 0.2, INK);
    // bottom cable table on the left, with the terminal-function label
    for r in 1..6 {
        let y = ys[9] + (ys[10] - ys[9]) * r as f32 / 6.0;
        pen.line([x_left, y], [83.8, y], 0.15, INK);
    }
    pen.line([x_lab, ys[9]], [x_lab, ys[10]], 0.15, INK);
    pen.line([83.8, ys[9]], [83.8, ys[10]], 0.15, INK);
    for (y, a, b) in [(ys[2] + 2.6, "cable type", "cable designations"), (ys[9] + 2.0, "cable type", "cable designations")] {
        pen.text([(x_left + x_lab) / 2.0 + 6.0, y], 1.4, a, Align::Center, false, INK, false);
        pen.text([(x_lab + x_cols) / 2.0, y], 1.4, b, Align::Center, false, INK, false);
    }
    pen.text([86.3, (ys[9] + ys[10]) / 2.0], 1.5, "field cables", Align::Center, true, INK, false);
    // the cables: panel-side ones in the two rows above the heading, field-side ones in the
    // five rows under theirs; each terminal shows its core in the cable's row
    let top_rows = [(ys[1] + ys[2]) / 2.0, (ys[0] + ys[1]) / 2.0];
    let bottom_row = |k: usize| ys[9] + (ys[10] - ys[9]) * (k as f32 + 1.5) / 6.0;
    for (k, (name, kind)) in tp.int_cables.iter().enumerate().take(2) {
        pen.text([x_left + 1.5, top_rows[k]], 1.8, &fit(kind, x_lab - x_left - 3.0, 1.8), Align::Left, false, INK, false);
        pen.text([x_lab + 1.5, top_rows[k]], 1.8, &fit(name, x_cols - x_lab - 3.0, 1.8), Align::Left, false, INK, false);
    }
    for (k, (name, kind)) in tp.ext_cables.iter().enumerate().take(5) {
        pen.text([x_left + 1.5, bottom_row(k)], 1.8, &fit(kind, x_lab - x_left - 3.0, 1.8), Align::Left, false, INK, false);
        pen.text([x_lab + 1.5, bottom_row(k)], 1.8, &fit(name, 83.8 - x_lab - 3.0, 1.8), Align::Left, false, INK, false);
    }
    // strip name, big and upright; its size and the page of the strip beside it
    pen.text([31.7, (ys[3] + ys[9]) / 2.0], 3.4, "terminal strip", Align::Center, true, INK, false);
    pen.text([45.6, (ys[3] + ys[9]) / 2.0], 6.5, &tp.strip, Align::Center, true, INK, false);
    if tp.page_of[2] > 0 {
        let mut info = format!("{} terminals", tp.page_of[2]);
        if tp.page_of[1] > 1 {
            info += &format!("  ·  page {} / {}", tp.page_of[0], tp.page_of[1]);
        }
        pen.text([16.0, (ys[3] + ys[9]) / 2.0], 2.2, &info, Align::Center, true, INK, false);
    }
    // row labels
    let lx = (x_lab + x_cols) / 2.0;
    pen.text([lx - 1.4, (ys[3] + ys[4]) / 2.0], 1.6, "Placement in Schematics", Align::Center, true, INK, false);
    pen.text([lx + 1.4, (ys[3] + ys[4]) / 2.0], 1.6, "function", Align::Center, true, INK, false);
    pen.text([lx - 2.5, (ys[4] + ys[5]) / 2.0], 2.6, "target", Align::Center, true, INK, false);
    pen.text([lx + 2.5, (ys[4] + ys[5]) / 2.0], 2.6, "internal", Align::Center, true, INK, false);
    pen.text([lx, (ys[5] + ys[6]) / 2.0], 2.0, "jumpers", Align::Center, false, INK, false);
    pen.text([lx, (ys[6] + ys[7]) / 2.0], 2.0, "terminal number", Align::Center, false, INK, false);
    pen.text([lx, (ys[7] + ys[8]) / 2.0 - 1.4], 2.0, "wire number /", Align::Center, false, INK, false);
    pen.text([lx, (ys[7] + ys[8]) / 2.0 + 1.4], 2.0, "potential", Align::Center, false, INK, false);
    pen.text([lx - 2.5, (ys[8] + ys[9]) / 2.0], 2.6, "target", Align::Center, true, INK, false);
    pen.text([lx + 2.5, (ys[8] + ys[9]) / 2.0], 2.6, "external", Align::Center, true, INK, false);
    // one column per terminal
    let th = 1.8;
    // vertical lines of text side by side in a column, centred, reading upwards from `y`
    let lines = |texts: &[String], cx: f32, y: f32, pen: &mut dyn Pen| {
        let n = texts.len().min(3);
        for (i, t) in texts.iter().take(3).enumerate() {
            let x = cx + (i as f32 - (n as f32 - 1.0) / 2.0) * 2.6 + th * 0.35;
            let s = if i == 2 && texts.len() > 3 { format!("{t} (+{})", texts.len() - 3) } else { t.clone() };
            pen.text([x, y], th, &s, Align::Left, true, INK, false);
        }
    };
    for (i, t) in tp.cols.iter().enumerate() {
        let x = x_cols + cw * i as f32;
        pen.line([x + cw, ys[0]], [x + cw, ys[10]], 0.15, INK);
        let cx = x + cw / 2.0;
        let mut place = vec![t.placement.clone()];
        if !t.function.is_empty() {
            place.push(fit(&t.function, ys[4] - ys[3] - 3.0, th));
        }
        lines(&place, cx - th * 0.35, ys[4] - 1.5, pen);
        lines(&t.internal, cx - th * 0.35, ys[5] - 1.0, pen);
        if t.jumper_next {
            let jy = (ys[5] + ys[6]) / 2.0;
            pen.circle([cx, jy], 0.9, 0.2, INK, Some(INK));
            pen.line([cx, jy], [cx + cw, jy], 0.4, INK);
            pen.circle([cx + cw, jy], 0.9, 0.2, INK, Some(INK));
        }
        pen.text([cx, (ys[6] + ys[7]) / 2.0], 2.4, &t.number, Align::Center, true, INK, false);
        pen.text([cx, (ys[7] + ys[8]) / 2.0], th, &t.potential, Align::Center, true, INK, false);
        lines(&t.external, cx - th * 0.35, ys[9] - 1.0, pen);
        for (k, core) in &t.int_cores {
            if *k < 2 {
                pen.text([cx, top_rows[*k]], 1.7, core, Align::Center, false, INK, false);
            }
        }
        for (k, core) in &t.ext_cores {
            if *k < 5 {
                pen.text([cx, bottom_row(*k)], 1.7, core, Align::Center, false, INK, false);
            }
        }
    }
    // terminal types on the right
    pen.text([377.0, 225.0], 2.4, "Terminal type", Align::Left, true, INK, false);
    for (i, ty) in tp.types.iter().enumerate() {
        let x = 383.0 + 6.0 * i as f32;
        pen.line([x + 3.0, 65.0], [x + 3.0, 200.0], 0.15, INK);
        pen.text([x, 195.0], 2.0, ty, Align::Left, true, INK, false);
        pen.text([x + 1.5, 210.0], 1.6, "terminal", Align::Left, true, INK, false);
    }
}

/// Other lists: a plain table.
fn draw_table(p: &Project, sheet: &Sheet, title: &str, header: &[String], rows: &[Vec<String>], pen: &mut dyn Pen) {
    let (lo, hi) = (p.frame.area_lo(), p.frame.frame_hi());
    let x0 = lo[0] + 5.0;
    let x1 = hi[0] - 5.0;
    let top = lo[1] + 14.0;
    pen.text([x0, lo[1] + 7.0], 4.5, title, Align::Left, false, INK, false);
    let per = crate::reports::rows_per_page(p);
    let pages = rows.len().div_ceil(per).max(1);
    let page = (sheet.report_page as usize).min(pages - 1);
    // column widths from the longest text, scaled to the table width
    let ncol = header.len();
    let mut want: Vec<f32> = header.iter().map(|h| h.chars().count() as f32).collect();
    for r in rows {
        for (i, c) in r.iter().enumerate().take(ncol) {
            want[i] = want[i].max((c.chars().count() as f32).min(60.0));
        }
    }
    let total: f32 = want.iter().map(|w| w + 2.0).sum();
    let ws: Vec<f32> = want.iter().map(|w| (w + 2.0) / total * (x1 - x0)).collect();
    let rh = crate::reports::ROW_H;
    pen.rect([x0, top], [x1, top + rh], 0.3, INK, None);
    let mut x = x0;
    for (i, h) in header.iter().enumerate() {
        pen.text([x + 1.0, top + rh / 2.0], 2.6, h, Align::Left, false, INK, false);
        x += ws[i];
        if i + 1 < ncol {
            pen.line([x, top], [x, top + rh * (1.0 + per as f32)], 0.15, INK);
        }
    }
    let page_rows = rows.iter().skip(page * per).take(per);
    let mut y = top + rh;
    for r in page_rows {
        let mut x = x0;
        for (i, c) in r.iter().enumerate().take(ncol) {
            pen.text([x + 1.0, y + rh / 2.0], 2.2, &fit(c, ws[i] - 1.0, 2.2), Align::Left, false, INK, false);
            x += ws[i];
        }
        pen.line([x0, y + rh], [x1, y + rh], 0.12, INK);
        y += rh;
    }
    pen.rect([x0, top], [x1, top + rh * (1.0 + per as f32)], 0.3, INK, None);
}

/// The wire segments that carry the wire number on a sheet: one per connection (wire net) and
/// number, on its longest segment (vertical ones preferred), at least 2 × grid long. Numbering
/// every segment repeats the same number all over the drawing.
/// Signal names printed on wires: dark green, apart from the wire numbers.
pub const SIG_INK: Rgb = [0, 110, 45];

/// What conductor `k` prints, by the project's "wires show" setting: its number, its signal
/// name, or both (number first). Generated signal names (#n) and a signal equal to the number
/// are left out.
pub fn conductor_texts(p: &Project, d: &Derived, k: usize) -> Vec<(String, Rgb)> {
    let Some(c) = d.conductors.get(k) else { return vec![] };
    let sig = d.potentials.get(c.potential).map(|pot| pot.signal.clone()).filter(|s| !s.is_empty() && !s.starts_with('#'));
    // a wire numbered with its signal's name prints in the signal colour
    let n_ink = if sig.as_deref() == Some(c.number.as_str()) { SIG_INK } else { NUM_INK };
    let signal = sig.filter(|s| *s != c.number);
    let number = Some(c.number.clone()).filter(|n| !n.is_empty());
    let (n, s) = (number.map(|n| (n, n_ink)), signal.map(|s| (s, SIG_INK)));
    match p.settings.wire_label {
        WireLabel::Number => n.into_iter().collect(),
        WireLabel::Signal => s.or(n).into_iter().collect(),
        WireLabel::Both => n.into_iter().chain(s).collect(),
    }
}

/// One wire label placed on a sheet: the point on the wire it sits at, whether the wire runs
/// vertically there, and its texts (number, then signal).
#[derive(Clone, Debug)]
pub struct PlacedWireLabel {
    #[allow(dead_code)]
    pub wire: Id,
    #[allow(dead_code)]
    pub conductor: usize,
    pub at: [f32; 2],
    pub vert: bool,
    pub texts: Vec<(String, Rgb)>,
}

impl PlacedWireLabel {
    /// Boxes of its texts, as drawn (2 mm high, the first left of / above the wire).
    pub fn boxes(&self) -> Vec<([f32; 2], [f32; 2])> {
        label_boxes(self.at, self.vert, &self.texts)
    }
}

const WIRE_TEXT_H: f32 = 2.0;

/// Where text `k` of a wire label goes, relative to its point on the wire.
fn label_text_pos(at: [f32; 2], vert: bool, k: usize) -> [f32; 2] {
    if vert {
        // a vertical text's glyphs sit left of its point: keep both clear of the line
        [at[0] + if k == 0 { -1.8 } else { 2.2 }, at[1]]
    } else {
        [at[0], at[1] + if k == 0 { -1.4 } else { 2.2 }]
    }
}

fn label_boxes(at: [f32; 2], vert: bool, texts: &[(String, Rgb)]) -> Vec<([f32; 2], [f32; 2])> {
    texts
        .iter()
        .take(2)
        .enumerate()
        .map(|(k, (t, _))| {
            let w = t.chars().count() as f32 * WIRE_TEXT_H * 0.6;
            let q = label_text_pos(at, vert, k);
            if vert {
                ([q[0] - WIRE_TEXT_H * 0.65, q[1] - w / 2.0], [q[0] + WIRE_TEXT_H * 0.35, q[1] + w / 2.0])
            } else {
                ([q[0] - w / 2.0, q[1] - WIRE_TEXT_H * 0.6], [q[0] + w / 2.0, q[1] + WIRE_TEXT_H * 0.6])
            }
        })
        .collect()
}

fn boxes_overlap(a: &([f32; 2], [f32; 2]), b: &([f32; 2], [f32; 2])) -> bool {
    a.0[0] < b.1[0] && b.0[0] < a.1[0] && a.0[1] < b.1[1] && b.0[1] < a.1[1]
}

fn box_hits_segment(bx: &([f32; 2], [f32; 2]), a: [f32; 2], b: [f32; 2]) -> bool {
    // orthogonal segments only need a box test; others are sampled
    let n = 8;
    (0..=n).any(|i| {
        let f = i as f32 / n as f32;
        let q = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
        q[0] > bx.0[0] && q[0] < bx.1[0] && q[1] > bx.0[1] && q[1] < bx.1[1]
    }) || (a[0] == b[0] && a[0] > bx.0[0] && a[0] < bx.1[0] && a[1].min(b[1]) < bx.0[1] && a[1].max(b[1]) > bx.1[1])
        || (a[1] == b[1] && a[1] > bx.0[1] && a[1] < bx.1[1] && a[0].min(b[0]) < bx.0[0] && a[0].max(b[0]) > bx.1[0])
}

/// Where the wire labels go on a sheet: one per conductor, on one of its segments there. Each
/// is tried at several points of each of its segments and goes where it clears symbols, their
/// texts, free texts, other wires and the labels already placed, preferring long (vertical)
/// segments no other conductor runs along.
pub fn wire_labels(p: &Project, d: &Derived, sheet_id: Id) -> Vec<PlacedWireLabel> {
    // what a label must not cover
    let mut blocks: Vec<([f32; 2], [f32; 2])> = vec![];
    for g in p.gates.values().filter(|g| g.sheet == Some(sheet_id)) {
        if let Some((_, _, sym)) = p.gate_def(g) {
            let (lo, hi) = sym.bbox();
            let pts: Vec<[f32; 2]> = [[lo[0], lo[1]], [hi[0], lo[1]], [lo[0], hi[1]], [hi[0], hi[1]]].iter().map(|c| xform(*c, g.rot, [g.x, g.y])).collect();
            let mn = [pts.iter().map(|q| q[0]).fold(f32::MAX, f32::min), pts.iter().map(|q| q[1]).fold(f32::MAX, f32::min)];
            let mx = [pts.iter().map(|q| q[0]).fold(f32::MIN, f32::max), pts.iter().map(|q| q[1]).fold(f32::MIN, f32::max)];
            blocks.push((mn, mx));
        }
        for t in gate_texts(p, d, g) {
            blocks.push(t.bbox());
        }
    }
    for t in p.texts.values().filter(|t| t.sheet == sheet_id) {
        let w = t.text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * t.h * 0.6;
        let lines = t.text.lines().count().max(1) as f32;
        blocks.push(([t.x - w, t.y - t.h * lines], [t.x + w, t.y + t.h * lines]));
    }
    let segs: Vec<(Id, [f32; 2], [f32; 2])> = p
        .wires
        .values()
        .filter(|w| w.sheet == sheet_id)
        .filter_map(|w| Some((w.id, p.nodes.get(&w.a).map(|n| [n.x, n.y])?, p.nodes.get(&w.b).map(|n| [n.x, n.y])?)))
        .collect();
    let seg_of: std::collections::HashMap<Id, ([f32; 2], [f32; 2])> = segs.iter().map(|s| (s.0, (s.1, s.2))).collect();
    let mut out: Vec<PlacedWireLabel> = vec![];
    let mut seen = std::collections::HashSet::new();
    for (k, c) in d.conductors.iter().enumerate() {
        let own: Vec<Id> = c.wires.iter().copied().filter(|w| seg_of.contains_key(w)).collect();
        if own.is_empty() {
            continue;
        }
        let texts = conductor_texts(p, d, k);
        if texts.is_empty() {
            continue;
        }
        // the same text twice on one connection (a signal name on its own) only once
        let net = d.wirenet_of_wire.get(&own[0]).copied();
        if !seen.insert((net, texts.iter().map(|t| t.0.clone()).collect::<Vec<_>>())) {
            continue;
        }
        let mut best: Option<(f32, PlacedWireLabel)> = None;
        for &wid in &own {
            let (a, b) = seg_of[&wid];
            let (dx, dy) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
            let len = (dx * dx + dy * dy).sqrt();
            let vert = dx < 0.01;
            let shared = d.conductors_of_wire.get(&wid).map(|v| v.len()).unwrap_or(1) - 1;
            let text_len = texts.iter().map(|t| t.0.chars().count()).max().unwrap_or(0) as f32 * WIRE_TEXT_H * 0.6;
            let mut base = if vert { len * 1.5 } else { len } / (1.0 + shared as f32);
            if len < 2.0 * p.settings.grid_mm || text_len > len {
                base *= 0.1;
            }
            for f in [0.5f32, 0.35, 0.65, 0.2, 0.8] {
                let at = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
                let cand = PlacedWireLabel { wire: wid, conductor: k, at, vert, texts: texts.clone() };
                let boxes = cand.boxes();
                let mut hits = 0usize;
                for bx in &boxes {
                    hits += 4 * blocks.iter().filter(|o| boxes_overlap(bx, o)).count();
                    hits += 4 * out.iter().flat_map(|l| l.boxes()).filter(|o| boxes_overlap(bx, o)).count();
                    hits += segs.iter().filter(|s| s.0 != wid && box_hits_segment(bx, s.1, s.2)).count();
                }
                // clear spots first, then the preferred segment, then the middle
                let score = base / (1.0 + 10.0 * hits as f32) - (f - 0.5).abs() * 0.01;
                if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                    best = Some((score, cand));
                }
            }
        }
        if let Some((_, l)) = best {
            out.push(l);
        }
    }
    out
}

pub fn draw_sheet(p: &Project, d: &Derived, sheet_id: Id, pen: &mut dyn Pen) {
    set_line_weight(p);
    let Some(sheet) = p.sheet(sheet_id) else { return };
    draw_border(p, sheet, pen);
    // attributes ticked "show on drawing", top left of the drawing area
    if let Some(attrs) = p.sheet_attrs.get(&sheet_id) {
        let lo = p.sheet_frame(sheet_id).area_lo();
        for (i, a) in attrs.iter().filter(|a| a.show && !a.value.is_empty()).enumerate() {
            pen.text([lo[0] + 3.0, lo[1] + 4.0 + i as f32 * 4.0], 2.5, &format!("{}: {}", a.name, a.value), Align::Left, false, INK, false);
        }
    }
    if let (DocType::Report, Some(kind)) = (sheet.doc_type, sheet.report) {
        draw_report(p, d, sheet, kind, pen);
    }
    draw_fields(p, sheet_id, pen);
    // sheet bitmap images (G47)
    for im in p.images.values().filter(|im| im.sheet == sheet_id) {
        match &im.dxf {
            Some(dg) => {
                let nat = dg.natural_size();
                let (sx, sy) = (im.w / nat[0].max(0.1), im.h / nat[1].max(0.1));
                for g in &dg.graphics {
                    draw_frame_graphic(g, im.x, im.y, sx, sy, pen);
                }
                for t in &dg.texts {
                    draw_frame_text_item(p, sheet, t, im.x, im.y, sx, sy, false, pen);
                }
            }
            None => pen.image([im.x, im.y], [im.x + im.w, im.y + im.h], &im.image),
        }
    }
    // drawn shapes, in the order they were drawn
    for sh in p.shapes.values().filter(|s| s.sheet == sheet_id) {
        crate::shapes::draw(sh, pen, None);
    }
    // wires
    let mut marked_nets = std::collections::HashSet::new();
    let labels = wire_labels(p, d, sheet_id);
    for w in p.wires.values().filter(|w| w.sheet == sheet_id) {
        let (Some(a), Some(b)) = (p.nodes.get(&w.a), p.nodes.get(&w.b)) else { continue };
        let (pa, pb) = ([a.x, a.y], [b.x, b.y]);
        pen.line(pa, pb, LW(), WIRE);
        let len = ((pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2)).sqrt();
        // G5 / G23: mid-wire wire-type marker when "connect and use default wire" is enabled
        if p.settings.use_default_wire && (!w.color.is_empty() || !w.section.is_empty()) && len >= 2.5 * p.settings.grid_mm {
            let net_key = d.wirenet_of_wire.get(&w.id).copied().unwrap_or(usize::MAX - w.id as usize);
            if marked_nets.insert((sheet_id, net_key)) {
                let m = [(pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0];
                let fam = p.settings.default_wire_type.trim();
                let mut parts = Vec::new();
                if !fam.is_empty() {
                    parts.push(fam.to_string());
                }
                let spec = match (w.section.is_empty(), w.color.is_empty()) {
                    (false, false) => format!("{}mm²-{}", w.section, w.color),
                    (false, true) => format!("{}mm²", w.section),
                    (true, false) => w.color.clone(),
                    (true, true) => String::new(),
                };
                if !spec.is_empty() {
                    parts.push(spec);
                }
                let label = parts.join(" ");
                let vert = (pa[0] - pb[0]).abs() < (pa[1] - pb[1]).abs();
                // slash tick across the wire + dashed marker box (W4)
                pen.line([m[0] - 1.1, m[1] + 1.1], [m[0] + 1.1, m[1] - 1.1], 0.2, NUM_INK);
                let (bx0, by0, bx1, by1) = ([m[0] - 1.8, m[1] - 1.8], [m[0] + 1.8, m[1] - 1.8], [m[0] + 1.8, m[1] + 1.8], [m[0] - 1.8, m[1] + 1.8]);
                pen.dashed(bx0, bx1, 0.14, NUM_INK);
                pen.dashed(bx1, by0, 0.14, NUM_INK);
                pen.dashed(by0, by1, 0.14, NUM_INK);
                pen.dashed(by1, bx0, 0.14, NUM_INK);
                if vert {
                    pen.text([m[0] + 2.4, m[1]], 1.8, &label, Align::Center, true, NUM_INK, false);
                } else {
                    pen.text([m[0], m[1] + 2.6], 1.8, &label, Align::Center, false, NUM_INK, false);
                }
            }
        }
    }
    // wire numbers and signal names
    for l in &labels {
        for (k, (t, ink)) in l.texts.iter().enumerate().take(2) {
            pen.text(label_text_pos(l.at, l.vert, k), WIRE_TEXT_H, t, Align::Center, l.vert, *ink, false);
        }
    }
    // junction dots and open ends
    for n in p.nodes.values().filter(|n| n.sheet == sheet_id) {
        let deg = d.node_degree.get(&n.id).copied().unwrap_or(0);
        if deg >= 3 {
            pen.circle([n.x, n.y], 0.6, 0.1, WIRE, Some(WIRE));
        } else if deg == 1 && pen.screen() {
            pen.circle([n.x, n.y], 0.8, 0.15, [215, 165, 0], Some([255, 220, 40]));
        }
    }
    // symbols
    for g in p.gates.values().filter(|g| g.sheet == Some(sheet_id)) {
        draw_gate(p, d, g, pen);
    }
    for t in p.texts.values().filter(|t| t.sheet == sheet_id) {
        let before = if t.style.width_pct > 0 { set_text_width(t.style.width_pct as f32 / 100.0) } else { text_width() };
        let lay = free_text_layout(t, &p.tr(&t.text));
        for (at, line) in &lay.lines {
            if t.vertical {
                pen.text(*at, t.h, line, Align::Left, true, t.style.color.unwrap_or(INK), false);
            } else {
                pen.text_styled(*at, t.h, line, t.style.align, t.style.color.unwrap_or(INK), &t.style);
            }
        }
        set_text_width(before);
    }
    // change marks of the last modification release: a triangle with the index
    for m in p.change_marks.iter().filter(|m| m.sheet == sheet_id) {
        let c = [m.at[0] - 5.0, m.at[1] - 5.0];
        let tri = [[c[0], c[1] - 2.6], [c[0] - 3.0, c[1] + 2.2], [c[0] + 3.0, c[1] + 2.2]];
        pen.poly(&tri, true, 0.3, MARK_INK, None);
        pen.text([c[0], c[1] + 0.6], 1.6, &m.index, Align::Center, false, MARK_INK, false);
    }
}

pub const MARK_INK: Rgb = [210, 40, 40];

pub fn draw_symbol_graphics(sym: &SymbolDef, rot: u8, at: [f32; 2], pen: &mut dyn Pen, col: Rgb) {
    let x = |p: [f32; 2]| xform(p, rot, at);
    for gr in &sym.graphics {
        match gr {
            Graphic::Line { a, b } => pen.line(x(*a), x(*b), LW(), col),
            Graphic::Dashed { a, b } => pen.dashed(x(*a), x(*b), 0.18 * WEIGHT(), col),
            Graphic::Rect { a, b, fill } => {
                let (pa, pb) = (x(*a), x(*b));
                let lo = [pa[0].min(pb[0]), pa[1].min(pb[1])];
                let hi = [pa[0].max(pb[0]), pa[1].max(pb[1])];
                pen.rect(lo, hi, LW(), col, if *fill { Some(col) } else { None })
            }
            Graphic::Circle { c, r, fill } => pen.circle(x(*c), *r, LW(), col, if *fill { Some(col) } else { None }),
            Graphic::Poly { pts, closed, fill } => {
                let v: Vec<[f32; 2]> = pts.iter().map(|p| x(*p)).collect();
                pen.poly(&v, *closed, LW(), col, if *fill { Some(col) } else { None })
            }
            Graphic::Label { p, h, text, align, vertical } => {
                // fixed labels turn with the symbol and stay readable: the reading direction
                // turned by `rot` decides horizontal or upward, and which side the anchor is
                let d = xform(if *vertical { [0.0, -1.0] } else { [1.0, 0.0] }, rot, [0.0, 0.0]);
                let (v, back) = if d[0].abs() > 0.5 { (false, d[0] < 0.0) } else { (true, d[1] > 0.0) };
                let a = match (align, back) {
                    (Align::Left, true) => Align::Right,
                    (Align::Right, true) => Align::Left,
                    (a, _) => *a,
                };
                pen.text(x(*p), *h, text, a, v, col, false)
            }
            Graphic::Path { pts, closed, line, color, fill } => {
                // own colours only in the normal drawing; a highlight colours everything
                let own = col == INK;
                let ink = if own { color.unwrap_or(col) } else { col };
                let v: Vec<[f32; 2]> = pts.iter().map(|p| x(*p)).collect();
                if let Some(f) = fill {
                    pen.poly(&v, true, LW(), ink, Some(if own { *f } else { col }));
                    if *line == LineStyle::Solid {
                        continue;
                    }
                }
                if *line == LineStyle::Solid {
                    pen.poly(&v, *closed, LW(), ink, None);
                } else {
                    let n = v.len();
                    let segs = if *closed && n > 2 { n } else { n.saturating_sub(1) };
                    for i in 0..segs {
                        draw_styled_seg(pen, v[i], v[(i + 1) % n], 0.18 * WEIGHT(), *line, ink);
                    }
                }
            }
        }
    }
}

/// One text of a placed symbol, where it is drawn.
pub struct GateText {
    /// index of the symbol's text slot
    pub slot: u32,
    pub ttype: TextType,
    pub pos: [f32; 2],
    pub h: f32,
    pub text: String,
    pub align: Align,
    /// written upwards
    pub vertical: bool,
}

impl GateText {
    /// The text's box on the sheet (estimated from its length, as for free texts).
    pub fn bbox(&self) -> ([f32; 2], [f32; 2]) {
        let w = self.text.chars().count() as f32 * self.h * 0.6;
        let x0 = match self.align {
            Align::Left => self.pos[0],
            Align::Center => self.pos[0] - w / 2.0,
            Align::Right => self.pos[0] - w,
        };
        ([x0, self.pos[1] - self.h * 0.6], [x0 + w, self.pos[1] + self.h * 0.6])
    }
    /// Texts the user can pick and move on their own (G2), as the device designation in the
    /// reference: not pin names or signal names, which belong to their connection points.
    pub fn movable(&self) -> bool {
        matches!(self.ttype, TextType::DeviceTag | TextType::Function | TextType::ComponentCode | TextType::RefToMaster | TextType::RefToSlave | TextType::Fixed)
    }
}

/// The texts of a placed symbol with their values and sheet positions, including any shift
/// the user gave them. The contact mirror is not a text and is left out.
pub fn gate_texts(p: &Project, d: &Derived, g: &GateInst) -> Vec<GateText> {
    let Some((comp, gd, sym)) = p.gate_def(g) else { return vec![] };
    let dev = &p.devices[&g.device];
    let at = [g.x, g.y];
    let slaves = engine::slave_refs(p, g);
    let mut slave_i = 0;
    let mut out = vec![];
    // a symbol with texts of its own for the location or the =HLA leaves them out of the tag
    let own_loc = sym.texts.iter().any(|t| t.ttype == TextType::Location);
    let own_hla = sym.texts.iter().any(|t| t.ttype == TextType::Hla);
    let (d_hla, d_loc, d_name) = p.designation_parts_drawn(dev, g.sheet, at);
    for (i, t) in sym.texts.iter().enumerate() {
        // a text this placement leaves out
        if g.hidden.contains(&(i as u32)) {
            if t.ttype == TextType::RefToSlave {
                slave_i += 1;
            }
            continue;
        }
        let mut pos = xform([t.x, t.y], g.rot, at);
        if let Some(m) = g.text_moves.get(&(i as u32)) {
            pos = [pos[0] + m[0], pos[1] + m[1]];
        }
        let s: String = match t.ttype {
            // a value this placement keeps for itself
            _ if g.texts.contains_key(&(i as u32)) && t.ttype != TextType::RefToSlave => p.tr(&g.texts[&(i as u32)]),
            TextType::DeviceTag if own_loc || own_hla => {
                let mut s = String::new();
                if !own_hla {
                    s += &d_hla;
                }
                if !own_loc {
                    s += &d_loc;
                }
                s + &d_name
            }
            TextType::DeviceTag => p.designation_drawn(dev, g.sheet, at),
            TextType::Location => d_loc.clone(),
            TextType::Hla => d_hla.clone(),
            TextType::SlavePin => gd.text_pins.get(&(i as u32)).map(|&pin| p.pin_name(dev, pin)).unwrap_or_default(),
            TextType::ComponentCode => comp.part_number.clone(),
            TextType::Function => p.tr(&dev.function),
            TextType::Fixed => p.tr(&t.text),
            TextType::PinName => t.node.and_then(|n| gd.map.iter().find(|m| m.0 == n)).map(|m| p.pin_name(dev, m.1)).unwrap_or_default(),
            TextType::SignalName => {
                if comp.kind == CompKind::SignalRef {
                    dev.name.clone()
                } else {
                    t.node.and_then(|n| d.pin_index.get(&(g.id, n))).map(|&i| d.potentials[d.pot_of_pin[i]].signal.clone()).unwrap_or_default()
                }
            }
            TextType::RefToMaster => engine::master_ref(p, g),
            TextType::RefToSlave => {
                let r = slaves.get(slave_i).cloned().unwrap_or_default();
                slave_i += 1;
                r
            }
            TextType::SheetRef => engine::signal_ref_targets(p, g),
            TextType::ContactMirror => String::new(),
        };
        if s.is_empty() {
            continue;
        }
        // texts stay upright; when the symbol's local x axis points left on the sheet
        // (mirrored or turned 180°) left/right alignment swaps so texts keep their side
        let ax = xform([1.0, 0.0], g.rot, [0.0, 0.0]);
        let align = if ax[0] < -0.5 {
            match t.align {
                Align::Left => Align::Right,
                Align::Right => Align::Left,
                Align::Center => Align::Center,
            }
        } else {
            t.align
        };
        out.push(GateText { slot: i as u32, ttype: t.ttype, pos, h: t.h, text: s, align, vertical: t.vertical });
    }
    // U4: ticked attributes, one line each under the designation, on the master symbol (or
    // the first one placed when the device has no master); they move like other texts
    let first_placed = p.device_gates(dev.id).into_iter().filter(|x| x.sheet.is_some()).min_by_key(|x| (!comp.is_master(x.gate_no), x.id)).map(|x| x.id);
    if !dev.shown_attrs.is_empty() && first_placed == Some(g.id) {
        let tag = sym.texts.iter().enumerate().find(|(_, t)| t.ttype == TextType::DeviceTag);
        // laid out from where the texts sit before the user moved them; a moved designation
        // then carries the attributes along
        let (base, shift, h, align) = match tag {
            Some((i, t)) => {
                let m = g.text_moves.get(&(i as u32)).copied().unwrap_or([0.0, 0.0]);
                (xform([t.x, t.y], g.rot, at), m, t.h * 0.85, out.iter().find(|x| x.slot == i as u32).map(|x| x.align).unwrap_or(t.align))
            }
            None => ([g.x, g.y + 4.0], [0.0, 0.0], 2.0, Align::Left),
        };
        // start under the lowest text in the designation's column (function, reference,
        // part number), so nothing is written over them
        let mut y = base[1];
        let mut prev_h = h;
        for t in out.iter().filter(|t| t.ttype != TextType::PinName && t.ttype != TextType::SignalName) {
            let m = g.text_moves.get(&t.slot).copied().unwrap_or([0.0, 0.0]);
            let (x0, y0) = (t.pos[0] - m[0], t.pos[1] - m[1]);
            if (x0 - base[0]).abs() < 1.0 && y0 >= y {
                y = y0;
                prev_h = t.h;
            }
        }
        for k in &dev.shown_attrs {
            let v = dev.attributes.get(k).cloned().or_else(|| comp.attributes.get(k).cloned()).unwrap_or_default();
            if v.is_empty() {
                continue;
            }
            y += (prev_h + h) * 0.7;
            prev_h = h;
            let slot = attr_slot(k);
            let mut pos = [base[0] + shift[0], y + shift[1]];
            if let Some(m) = g.text_moves.get(&slot) {
                pos = [pos[0] + m[0], pos[1] + m[1]];
            }
            out.push(GateText { slot, ttype: TextType::Fixed, pos, h, text: p.tr(&v), align, vertical: false });
        }
    }
    out
}

/// Text slots from here on are a device's shown attributes (U4), not symbol texts.
pub const ATTR_SLOT: u32 = 1000;

/// The text slot of a shown attribute: fixed by its name, so a move the user gave it stays
/// with it when other attributes are shown or hidden.
pub fn attr_slot(name: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in name.bytes() {
        h = (h ^ b as u32).wrapping_mul(0x0100_0193);
    }
    ATTR_SLOT + h % 1_000_000_000
}

fn draw_gate(p: &Project, d: &Derived, g: &GateInst, pen: &mut dyn Pen) {
    let Some((_, _, sym)) = p.gate_def(g) else { return };
    let at = [g.x, g.y];
    draw_symbol_graphics(&sym, g.rot, at, pen, INK);
    for (i, t) in sym.texts.iter().enumerate() {
        if t.ttype == TextType::ContactMirror {
            let mut pos = xform([t.x, t.y], g.rot, at);
            if let Some(m) = g.text_moves.get(&(i as u32)) {
                pos = [pos[0] + m[0], pos[1] + m[1]];
            }
            draw_mirror(p, g, pos, t.h, pen);
        }
    }
    draw_plc_channels(p, g, pen);
    for t in gate_texts(p, d, g) {
        let col = match t.ttype {
            TextType::RefToMaster | TextType::RefToSlave | TextType::SheetRef => REF_INK,
            _ => INK,
        };
        pen.text(t.pos, t.h, &t.text, t.align, t.vertical, col, false);
    }
}

/// G38: address and comment of each PLC channel, written along its connection line outside
/// the card (above inputs, below outputs).
fn draw_plc_channels(p: &Project, g: &GateInst, pen: &mut dyn Pen) {
    let Some((_, gd, sym)) = p.gate_def(g) else { return };
    if plc_kind(&gd.symbol).is_none() {
        return;
    }
    let Some(dev) = p.devices.get(&g.device) else { return };
    let (lo, hi) = sym.bbox();
    let (ymin, ymax) = (lo[1], hi[1]);
    let ymid = (ymin + ymax) / 2.0;
    for (node, pin) in &gd.map {
        let Some(n) = sym.node(*node) else { continue };
        let addr = p.plc_address(dev, *pin);
        let comment = dev.channels.get(pin).map(|c| p.tr(&c.comment)).unwrap_or_default();
        let s = [addr, comment].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("  ");
        if s.is_empty() {
            continue;
        }
        // pins on top of the card: text upwards from above the pin; below: downwards, past the pin numbers
        let top = n.y <= ymid;
        let local = if top { [n.x + 1.6, n.y.min(ymin) - 1.0] } else { [n.x + 1.6, n.y.max(ymax) + 5.0] };
        let pos = xform(local, g.rot, [g.x, g.y]);
        let vertical = g.rot % 2 == 0;
        pen.text(pos, 1.8, &s, if top { Align::Left } else { Align::Right }, vertical, REF_INK, false);
    }
}

/// Contact image under a coil: a link line runs from the coil down past the rail,
/// and every contact of the device is drawn across it as a small horizontal contact with its
/// pin numbers under the contact lines and, on the right, where it is used (unused contacts
/// carry no reference). Main contacts come first, then NO, NC and changeover contacts as the
/// component lists them.
fn draw_mirror(p: &Project, g: &GateInst, at: [f32; 2], h: f32, pen: &mut dyn Pen) {
    let lines = engine::contact_mirror(p, g);
    if lines.is_empty() {
        return;
    }
    let th = (h * 1.15).max(1.8);
    let row = 4.6;
    // link line 7 mm left of the coil's axis (the slot sits 14 mm under a coil's lower pin)
    let lx = at[0] - 7.0;
    let top = at[1] - 10.0;
    // from the coil body to just above its lower connection, where the rail usually runs
    if g.rot == 0 && p.gate_def(g).map(|(_, gd, _)| gd.symbol == "COIL").unwrap_or(false) {
        let (cx, cy) = (g.x, g.y);
        if (at[0] - cx).abs() < 0.01 {
            pen.line([cx - 4.0, cy + 6.0], [lx, cy + 6.0], 0.18 * WEIGHT(), INK);
            pen.line([lx, cy + 6.0], [lx, cy + 10.5], 0.18 * WEIGHT(), INK);
        }
    }
    let mut rows: Vec<(&engine::MirrorLine, usize)> = vec![];
    for l in &lines {
        let n = if l.symbol.contains("3P") || l.symbol.contains("BREAKER_3") { 3 } else { 1 };
        for k in 0..n {
            rows.push((l, k));
        }
    }
    let mut y = top + row * 0.7;
    let (xl, xa, xb, xr) = (lx - 6.0, lx - 3.0, lx + 3.0, lx + 6.0);
    for (l, k) in &rows {
        let sym = l.symbol.as_str();
        let delayed = sym.contains("TON") || sym.contains("TOF");
        let nc = sym.contains("NC") && !sym.contains("_CO");
        let co = sym.contains("_CO") || l.pin_names.len() == 3;
        let main = l.symbol.contains("3P") || l.symbol.contains("BREAKER");
        let w = if main { 0.3 * WEIGHT() } else { 0.18 * WEIGHT() };
        // fixed contact lines with the pin numbers under them
        pen.line([xl, y], [xa, y], w, INK);
        pen.line([xb, y], [xr, y], w, INK);
        let (a, b, c) = if co {
            (l.pin_names.first().cloned().unwrap_or_default(), l.pin_names.get(1).cloned().unwrap_or_default(), l.pin_names.get(2).cloned().unwrap_or_default())
        } else {
            let (a, b) = l.pins.get(*k).cloned().unwrap_or_default();
            (a, b, String::new())
        };
        pen.text([(xl + xa) / 2.0, y + th * 0.75], th, &a, Align::Center, false, INK, false);
        pen.text([(xb + xr) / 2.0, y + th * 0.75], th, &b, Align::Center, false, INK, false);
        if co {
            // changeover: NC side as drawn, NO terminal above it
            pen.line([xb, y], [xb, y + 1.4], w, INK);
            pen.line([xa, y], [xb + 0.8, y + 1.6], w, INK);
            pen.line([xb, y - 2.4], [xr, y - 2.4], w, INK);
            pen.text([xr + 1.6, y - 2.4], th * 0.85, &c, Align::Center, false, INK, false);
        } else if nc {
            pen.line([xb, y], [xb, y + 1.4], w, INK);
            pen.line([xa, y], [xb + 0.8, y + 1.6], w, INK);
        } else {
            pen.line([xa, y], [xb, y - 2.0], w, INK);
        }
        if delayed {
            // small half-circle mark of a time-delayed contact on the link side
            pen.line([lx - 1.0, y - 3.0], [lx + 1.0, y - 3.0], 0.15, INK);
        }
        if !l.reference.is_empty() {
            pen.text([xr + if co { 3.4 } else { 2.0 }, y - 0.6], th, &l.reference, Align::Left, false, REF_INK, false);
        }
        y += row;
    }
    // the mechanical link through all contacts
    pen.line([lx, top], [lx, y - row + 1.2], 0.18 * WEIGHT(), INK);
}

// ───────────────────────────── PDF ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PdfColorMode {
    #[default]
    Color,
    Grayscale,
    Monochrome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfOptions {
    pub color_mode: PdfColorMode,
    pub pdf_a: bool,
    /// Flate-compress page contents and images (G19).
    pub compress: bool,
    /// Password protection (G19): opening password (empty = none) and permissions password.
    pub user_password: String,
    pub owner_password: String,
    pub allow_print: bool,
    pub allow_copy: bool,
}

impl Default for PdfOptions {
    fn default() -> Self {
        PdfOptions { color_mode: PdfColorMode::Color, pdf_a: false, compress: true, user_password: String::new(), owner_password: String::new(), allow_print: true, allow_copy: true }
    }
}

impl PdfOptions {
    /// Encryption is used when a password is given; PDF/A does not allow it.
    pub fn encrypted(&self) -> bool {
        !self.pdf_a && (!self.user_password.is_empty() || !self.owner_password.is_empty())
    }
}

pub struct PdfPen {
    pub ops: String,
    pub page_h: f32,
    pub color_mode: PdfColorMode,
    /// cross-reference texts drawn on this page: PDF rectangle and the reference (G34)
    pub links: Vec<([f32; 4], String)>,
    /// non-WinAnsi/Symbol characters assigned sequential CIDs 1..=N on `/F4` (G35)
    pub unicode_map: std::collections::BTreeMap<char, u16>,
    pub unicode_list: Vec<char>,
    /// embedded raster images drawn on this page: `(name_idx, width, height, rgb_bytes)` (G47)
    pub ximages: Vec<(usize, u32, u32, Vec<u8>)>,
    /// slant the next texts (italic free texts)
    pub italic: bool,
    /// font resource for the next texts instead of F1 / F2 (styled texts)
    pub face: Option<&'static str>,
}

/// Standard PDF fonts F5..F14 after the base fonts: (resource, BaseFont).
const PDF_STYLE_FONTS: [(&str, &str); 10] = [
    ("F5", "Helvetica-Bold"),
    ("F6", "Helvetica-Oblique"),
    ("F7", "Helvetica-BoldOblique"),
    ("F8", "Times-Roman"),
    ("F9", "Times-Bold"),
    ("F10", "Times-Italic"),
    ("F11", "Times-BoldItalic"),
    ("F12", "Courier-Bold"),
    ("F13", "Courier-Oblique"),
    ("F14", "Courier-BoldOblique"),
];

/// The PDF font resource of a text face: Arial and Calibri as Helvetica, Times New Roman as
/// Times, Courier New as Courier.
pub fn pdf_face(f: TextFont, bold: bool, italic: bool) -> &'static str {
    let i = match (bold, italic) {
        (false, false) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    };
    match f {
        TextFont::Sans | TextFont::Calibri => ["F1", "F5", "F6", "F7"][i],
        TextFont::Serif => ["F8", "F9", "F10", "F11"][i],
        TextFont::Mono => ["F2", "F12", "F13", "F14"][i],
    }
}

const K: f32 = 72.0 / 25.4;

/// Advance widths (1/1000 em) of ASCII 32..=126: Helvetica (= Arial), Helvetica-Bold, Times-Roman.
const W_HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, //
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, //
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const W_HELV_B: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, //
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, //
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];
const W_TIMES: [u16; 95] = [
    250, 333, 408, 500, 500, 833, 778, 180, 333, 333, 500, 564, 250, 333, 250, 278, 500, 500, 500, 500, 500, 500, 500, 500, 500, 500, 278, 278, 564, 564, 564, 444, //
    921, 722, 667, 667, 722, 611, 556, 722, 722, 333, 389, 722, 611, 889, 722, 722, 556, 722, 667, 556, 611, 722, 722, 944, 722, 722, 611, 333, 278, 333, 469, 500, //
    333, 444, 500, 444, 500, 444, 333, 500, 500, 278, 278, 500, 278, 778, 500, 500, 500, 500, 333, 389, 278, 500, 500, 722, 500, 500, 444, 480, 200, 480, 541,
];

/// Width in sheet mm of a text in a free-text style, from the font's real character widths
/// (the same metrics on screen and in the PDF), so wrapped lines break alike in both.
pub fn styled_text_width(s: &str, h: f32, st: &TextStyle) -> f32 {
    let em = h * 1.25 * if st.width_pct > 0 { st.width_pct as f32 / 100.0 } else { text_width() };
    if st.font == TextFont::Mono {
        return s.chars().count() as f32 * em * 0.6;
    }
    let (tab, k) = match (st.font, st.bold) {
        (TextFont::Serif, b) => (&W_TIMES, if b { 1.04 } else { 1.0 }),
        (TextFont::Calibri, false) => (&W_HELV, 0.89),
        (TextFont::Calibri, true) => (&W_HELV_B, 0.86),
        (_, false) => (&W_HELV, 1.0),
        (_, true) => (&W_HELV_B, 1.0),
    };
    let units: u32 = s
        .chars()
        .map(|c| match c as u32 {
            32..=126 => tab[c as usize - 32] as u32,
            0x2E80.. => 1000,
            _ => 580,
        })
        .sum();
    units as f32 / 1000.0 * em * k
}

/// Inner margin of a free-text box, mm.
pub const TEXT_PAD: f32 = 0.5;

/// A free text laid out in its box: the box and each line's anchor (aligned as the style says).
pub struct TextLayout {
    pub lo: [f32; 2],
    pub hi: [f32; 2],
    pub lines: Vec<([f32; 2], String)>,
}

/// Break `para` into lines no wider than `max` mm (at spaces; a word longer than a line is split).
fn wrap_para(para: &str, h: f32, st: &TextStyle, max: f32, out: &mut Vec<String>) {
    let fits = |s: &str| styled_text_width(s, h, st) <= max;
    let mut line = String::new();
    for word in para.split(' ') {
        let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if fits(&cand) || (line.is_empty() && word.is_empty()) {
            line = cand;
            continue;
        }
        if !line.is_empty() {
            out.push(std::mem::take(&mut line));
        }
        // the word alone, split by characters where even it is too wide
        for ch in word.chars() {
            line.push(ch);
            if !fits(&line) && line.chars().count() > 1 {
                line.pop();
                out.push(std::mem::take(&mut line));
                line.push(ch);
            }
        }
    }
    out.push(line);
}

/// Lay out a free text showing `s`: a box `w` wide wraps the text inside it; without one every
/// paragraph is one line and the box fits the text. The first line's middle is at (x, y) when
/// top-left aligned, so texts without a box stay where they always were.
pub fn free_text_layout(t: &FreeText, s: &str) -> TextLayout {
    let (h, st) = (t.h.max(0.1), &t.style);
    let pitch = h * 1.4;
    if t.vertical {
        // written upwards: lines run up the sheet from (x, y), each next line to the right
        let lines: Vec<String> = s.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
        let len = lines.iter().map(|l| styled_text_width(l, h, st)).fold(0.0f32, f32::max).max(h);
        let lo = [t.x - pitch / 2.0, t.y - len - TEXT_PAD];
        let hi = [t.x - pitch / 2.0 + pitch * lines.len().max(1) as f32, t.y + TEXT_PAD];
        let lines = lines.into_iter().enumerate().map(|(i, l)| ([t.x + pitch * i as f32, t.y], l)).collect();
        return TextLayout { lo, hi, lines };
    }
    let slant = if st.italic { h * 0.25 } else { 0.0 };
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let para = para.trim_end_matches('\r');
        if t.w > 0.0 {
            wrap_para(para, h, st, (t.w - 2.0 * TEXT_PAD - slant).max(h * 0.5), &mut lines);
        } else {
            lines.push(para.to_string());
        }
    }
    let content_w = lines.iter().map(|l| styled_text_width(l, h, st)).fold(0.0f32, f32::max).max(h) + slant;
    let block_h = pitch * lines.len() as f32;
    let lo = [t.x - TEXT_PAD, t.y - pitch / 2.0];
    let bw = if t.w > 0.0 { t.w } else { content_w + 2.0 * TEXT_PAD };
    // a box never cuts its text off: it is at least as tall as the lines
    let bh = t.bh.max(block_h);
    let hi = [lo[0] + bw, lo[1] + bh];
    let off = match st.valign {
        VAlign::Top => 0.0,
        VAlign::Middle => ((bh - block_h) / 2.0).max(0.0),
        VAlign::Bottom => (bh - block_h).max(0.0),
    };
    let x = match st.align {
        Align::Left => lo[0] + TEXT_PAD,
        Align::Center => (lo[0] + hi[0] - slant) / 2.0,
        Align::Right => hi[0] - TEXT_PAD - slant,
    };
    let lines = lines.into_iter().enumerate().map(|(i, l)| ([x, lo[1] + off + pitch * (i as f32 + 0.5)], l)).collect();
    TextLayout { lo, hi, lines }
}

impl PdfPen {
    fn pt(&self, p: [f32; 2]) -> (f32, f32) {
        (p[0] * K, (self.page_h - p[1]) * K)
    }
    fn cid_for(&mut self, ch: char) -> u16 {
        if let Some(&cid) = self.unicode_map.get(&ch) {
            return cid;
        }
        let cid = (self.unicode_list.len() + 1).min(65534) as u16;
        self.unicode_list.push(ch);
        self.unicode_map.insert(ch, cid);
        cid
    }
}

/// The byte of `c` in WinAnsiEncoding (Windows-1252), the encoding of the Helvetica and
/// Courier fonts in the exported PDF: ASCII, Latin-1 (`²`, `³`, `°`, `µ`, `±`, `Ø`, accented
/// letters) and the Windows extras (`€`, `–`, `—`, `•`, `™` …).
fn win_ansi(c: char) -> Option<u8> {
    let u = c as u32;
    if u < 0x80 || (0xA0..=0xFF).contains(&u) {
        return Some(u as u8);
    }
    Some(match c {
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8A,
        '‹' => 0x8B,
        'Œ' => 0x8C,
        'Ž' => 0x8E,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9A,
        '›' => 0x9B,
        'œ' => 0x9C,
        'ž' => 0x9E,
        'Ÿ' => 0x9F,
        '⌀' => 0xD8,
        _ => return None,
    })
}

/// The byte of `c` in the standard Symbol font: Greek letters (`Ω`, `Δ`, `φ` …), arrows and
/// the common engineering signs.
fn symbol_font(c: char) -> Option<u8> {
    const GREEK: &str = "ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖαβχδεφγηιϕκλμνοπθρστυϖωξψζ";
    const CODES: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    if let Some(i) = GREEK.chars().position(|g| g == c) {
        return Some(CODES[i]);
    }
    Some(match c {
        '→' => 0xAE,
        '←' => 0xAC,
        '↑' => 0xAD,
        '↓' => 0xAF,
        '↔' => 0xAB,
        '≤' => 0xA3,
        '≥' => 0xB3,
        '≠' => 0xB9,
        '≈' => 0xBB,
        '∞' => 0xA5,
        '√' => 0xD6,
        '∑' => 0xE5,
        '∆' => 0x44,
        '\u{2126}' => 0x57, // ohm sign
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PdfFontRun {
    Base,
    Symbol,
    Unicode,
}

impl PdfPen {
    /// A text string as runs for `Tj`, switching between base font (`F1`/`F2`), Symbol (`F3`),
    /// and Unicode CIDFont (`F4`, `/Identity-H` with `/ToUnicode` CMap) (G35).
    fn pdf_runs(&mut self, s: &str) -> Vec<(PdfFontRun, String)> {
        let mut runs: Vec<(PdfFontRun, String)> = vec![];
        for ch in s.chars() {
            if let Some(byte) = win_ansi(ch) {
                if runs.last().map(|r| r.0) != Some(PdfFontRun::Base) {
                    runs.push((PdfFontRun::Base, String::new()));
                }
                let o = &mut runs.last_mut().unwrap().1;
                match byte {
                    b'(' | b')' | b'\\' => {
                        o.push('\\');
                        o.push(byte as char);
                    }
                    32..=126 => o.push(byte as char),
                    _ => o.push_str(&format!("\\{byte:03o}")),
                }
            } else if let Some(byte) = symbol_font(ch) {
                if runs.last().map(|r| r.0) != Some(PdfFontRun::Symbol) {
                    runs.push((PdfFontRun::Symbol, String::new()));
                }
                let o = &mut runs.last_mut().unwrap().1;
                match byte {
                    b'(' | b')' | b'\\' => {
                        o.push('\\');
                        o.push(byte as char);
                    }
                    32..=126 => o.push(byte as char),
                    _ => o.push_str(&format!("\\{byte:03o}")),
                }
            } else {
                let cid = self.cid_for(ch);
                if runs.last().map(|r| r.0) != Some(PdfFontRun::Unicode) {
                    runs.push((PdfFontRun::Unicode, String::new()));
                }
                runs.last_mut().unwrap().1.push_str(&format!("{cid:04X}"));
            }
        }
        runs
    }

    /// `Tj` operators for `s` in font `font` at `size`, switching to F3 (Symbol) or F4 (Unicode) and back.
    fn pdf_show(&mut self, s: &str, font: &str, size: f32) -> String {
        let mut out = String::new();
        let runs = self.pdf_runs(s);
        for (i, (kind, text)) in runs.iter().enumerate() {
            match kind {
                PdfFontRun::Base => {
                    if i > 0 {
                        out += &format!("/{font} {size:.2} Tf ");
                    }
                    out += &format!("({text}) Tj ");
                }
                PdfFontRun::Symbol => {
                    out += &format!("/F3 {size:.2} Tf ({text}) Tj ");
                }
                PdfFontRun::Unicode => {
                    out += &format!("/F4 {size:.2} Tf <{text}> Tj ");
                }
            }
        }
        out
    }

    fn stroke_cfg(&mut self, w: f32, c: Rgb) {
        let lw = (w * K).max(0.2);
        match self.color_mode {
            PdfColorMode::Color => {
                self.ops += &format!(
                    "{lw:.3} w {:.3} {:.3} {:.3} RG\n",
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0
                );
            }
            PdfColorMode::Grayscale => {
                let g = (0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32) / 255.0;
                self.ops += &format!("{lw:.3} w {g:.3} G\n");
            }
            PdfColorMode::Monochrome => {
                let lum = 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32;
                let g = if lum >= 245.0 { 1.0 } else { 0.0 };
                self.ops += &format!("{lw:.3} w {g:.3} G\n");
            }
        }
    }
    fn fill_cfg(&mut self, c: Rgb) {
        match self.color_mode {
            PdfColorMode::Color => {
                self.ops += &format!("{:.3} {:.3} {:.3} rg\n", c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
            }
            PdfColorMode::Grayscale => {
                let g = (0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32) / 255.0;
                self.ops += &format!("{g:.3} g\n");
            }
            PdfColorMode::Monochrome => {
                let lum = 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32;
                let g = if lum >= 245.0 { 1.0 } else { 0.0 };
                self.ops += &format!("{g:.3} g\n");
            }
        }
    }
}

impl Pen for PdfPen {
    fn line(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb) {
        self.stroke_cfg(w, c);
        let (ax, ay) = self.pt(a);
        let (bx, by) = self.pt(b);
        self.ops += &format!("{ax:.2} {ay:.2} m {bx:.2} {by:.2} l S\n");
    }
    fn rect(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb, fill: Option<Rgb>) {
        self.stroke_cfg(w, c);
        let (ax, ay) = self.pt(a);
        let (bx, by) = self.pt(b);
        let op = if let Some(f) = fill {
            self.fill_cfg(f);
            "B"
        } else {
            "S"
        };
        self.ops += &format!("{:.2} {:.2} {:.2} {:.2} re {op}\n", ax.min(bx), ay.min(by), (bx - ax).abs(), (by - ay).abs());
    }
    fn circle(&mut self, c: [f32; 2], r: f32, w: f32, col: Rgb, fill: Option<Rgb>) {
        self.stroke_cfg(w, col);
        let (cx, cy) = self.pt(c);
        let r = r * K;
        let k = 0.5523 * r;
        self.ops += &format!(
            "{:.2} {:.2} m {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c ",
            cx + r, cy,
            cx + r, cy + k, cx + k, cy + r, cx, cy + r,
            cx - k, cy + r, cx - r, cy + k, cx - r, cy,
            cx - r, cy - k, cx - k, cy - r, cx, cy - r,
            cx + k, cy - r, cx + r, cy - k, cx + r, cy
        );
        if let Some(f) = fill {
            self.fill_cfg(f);
            self.ops += "B\n";
        } else {
            self.ops += "S\n";
        }
    }
    fn poly(&mut self, pts: &[[f32; 2]], closed: bool, w: f32, c: Rgb, fill: Option<Rgb>) {
        if pts.len() < 2 {
            return;
        }
        self.stroke_cfg(w, c);
        let (x0, y0) = self.pt(pts[0]);
        self.ops += &format!("{x0:.2} {y0:.2} m ");
        for p in &pts[1..] {
            let (x, y) = self.pt(*p);
            self.ops += &format!("{x:.2} {y:.2} l ");
        }
        if let Some(f) = fill {
            self.fill_cfg(f);
            self.ops += "h B\n";
        } else if closed {
            self.ops += "h S\n";
        } else {
            self.ops += "S\n";
        }
    }
    fn text(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, mono: bool) {
        if s.is_empty() {
            return;
        }
        let size = h * K * 1.25;
        let cw = if mono { 0.6 } else { 0.52 };
        let tw = text_width();
        let width = s.chars().count() as f32 * size * cw * tw;
        // narrowed or widened letters: the PDF's horizontal scaling
        let tz = if (tw - 1.0).abs() > 1e-3 { format!("{:.0} Tz ", tw * 100.0) } else { String::new() };
        let shift = match align {
            Align::Left => 0.0,
            Align::Center => -width / 2.0,
            Align::Right => -width,
        };
        let (x, y) = self.pt(p);
        let font = self.face.unwrap_or(if mono { "F2" } else { "F1" });
        // a cross-reference ("/2.D2") becomes a link to that place (G34)
        if c == REF_INK && s.contains('/') {
            let r = if vertical { [x - size * 0.15, y + shift, x + size * 0.85, y + shift + width] } else { [x + shift, y - size * 0.6, x + shift + width, y + size * 0.6] };
            self.links.push((r, s.to_string()));
        }
        self.fill_cfg(c);
        let show = self.pdf_show(s, font, size);
        if vertical {
            self.ops += &format!(
                "BT /{font} {size:.2} Tf {tz}0 1 -1 0 {:.2} {:.2} Tm {show}ET\n",
                x + size * 0.35,
                y + shift,
            );
        } else {
            if self.italic {
                self.ops += &format!("BT /{font} {size:.2} Tf {tz}1 0 0.21 1 {:.2} {:.2} Tm {show}ET\n", x + shift, y - size * 0.35);
            } else {
                self.ops += &format!("BT /{font} {size:.2} Tf {tz}{:.2} {:.2} Td {show}ET\n", x + shift, y - size * 0.35);
            }
        }
        if !tz.is_empty() {
            self.ops += "100 Tz\n";
        }
    }
    fn text_styled(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, c: Rgb, st: &TextStyle) {
        self.face = Some(pdf_face(st.font, st.bold, st.italic));
        self.text(p, h, s, align, false, c, st.font == TextFont::Mono);
        self.face = None;
        if st.underline && !s.is_empty() {
            let w = styled_text_width(s, h, st);
            let x0 = match align {
                Align::Left => p[0],
                Align::Center => p[0] - w / 2.0,
                Align::Right => p[0] - w,
            };
            self.line([x0, p[1] + h * 0.62], [x0 + w, p[1] + h * 0.62], (h * 0.07).max(0.13), c);
        }
    }
    fn text_bold(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb) {
        self.face = Some("F5");
        self.text(p, h, s, align, vertical, c, false);
        self.face = None;
    }
    fn image(&mut self, a: [f32; 2], b: [f32; 2], img: &EmbeddedImage) {
        let Some(rgba) = img.to_rgba() else {
            self.rect(a, b, 0.15, FRAME_INK, None);
            return;
        };
        if img.width == 0 || img.height == 0 {
            return;
        }
        let mut rgb = Vec::with_capacity((img.width * img.height * 3) as usize);
        for px in rgba.chunks_exact(4) {
            let alpha = px[3] as f32 / 255.0;
            let blend = |v: u8| ((v as f32 * alpha + 255.0 * (1.0 - alpha)).round().clamp(0.0, 255.0)) as u8;
            let (mut r, mut g, mut b_ch) = (blend(px[0]), blend(px[1]), blend(px[2]));
            match self.color_mode {
                PdfColorMode::Color => {}
                PdfColorMode::Grayscale => {
                    let lum = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b_ch as f32).round().clamp(0.0, 255.0) as u8;
                    r = lum;
                    g = lum;
                    b_ch = lum;
                }
                PdfColorMode::Monochrome => {
                    let lum = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b_ch as f32;
                    let bw = if lum >= 180.0 { 255 } else { 0 };
                    r = bw;
                    g = bw;
                    b_ch = bw;
                }
            }
            rgb.extend_from_slice(&[r, g, b_ch]);
        }
        let idx = self.ximages.len();
        self.ximages.push((idx, img.width, img.height, rgb));
        let (ax, ay) = self.pt(a);
        let (bx, by) = self.pt(b);
        let x0 = ax.min(bx);
        let y0 = ay.min(by);
        let w = (bx - ax).abs().max(0.5);
        let h = (by - ay).abs().max(0.5);
        self.ops += &format!("q {w:.2} 0 0 {h:.2} {x0:.2} {y0:.2} cm /Im{idx} Do Q\n");
    }
}

/// Where a cross-reference text ("/2.D2", "=A+B/12.C4") points: the sheet index and the
/// top-left corner of its grid cell in sheet millimetres.
pub fn reference_target(p: &Project, s: &str) -> Option<(usize, [f32; 2])> {
    let rest = &s[s.rfind('/')? + 1..];
    // the sheet name may itself contain dots: try the longest matching name
    let mut best: Option<(usize, usize)> = None;
    for (i, sh) in p.sheets.iter().enumerate() {
        if let Some(cell) = rest.strip_prefix(sh.name.as_str()).and_then(|r| r.strip_prefix('.')) {
            let letters = cell.chars().take_while(|c| c.is_ascii_alphabetic()).count();
            let digits = &cell[letters..];
            if letters > 0 && !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) && best.map(|b| sh.name.len() > b.1).unwrap_or(true) {
                best = Some((i, sh.name.len()));
            }
        }
    }
    let (i, n) = best?;
    let cell = &rest[n + 1..];
    let letters: String = cell.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let col: usize = cell[letters.len()..].parse().ok()?;
    let sf = p.sheet_frame(p.sheets[i].id);
    let rows = sf.row_bounds();
    let cols = sf.col_bounds();
    let row = (0..rows.len().saturating_sub(1)).find(|r| sf.row_label(*r).eq_ignore_ascii_case(&letters))?;
    let x = *cols.get(col.saturating_sub(1))?;
    Some((i, [x, rows[row]]))
}

/// Write every sheet as one vector PDF page, with a bookmark per sheet and every
/// cross-reference clickable (G34).
#[allow(dead_code)] // used by the tests and the audit example
pub fn export_pdf(p: &Project, d: &Derived) -> Vec<u8> {
    let all: Vec<Id> = p.sheets.iter().map(|s| s.id).collect();
    export_pdf_sheets(p, d, &all)
}

/// Only the given sheets, in project order (G19 range). Links to sheets not in the file are left
/// as plain text.
pub fn export_pdf_sheets(p: &Project, d: &Derived, which: &[Id]) -> Vec<u8> {
    export_pdf_sheets_with_options(p, d, which, PdfOptions { compress: false, ..PdfOptions::default() })
}

/// Export selected sheets with explicit colour/grayscale/monochrome and PDF/A options (G19, G35, G47).
pub fn export_pdf_sheets_with_options(p: &Project, d: &Derived, which: &[Id], opts: PdfOptions) -> Vec<u8> {
    let sheets: Vec<&Sheet> = p.sheets.iter().filter(|s| which.contains(&s.id)).collect();
    // project sheet index -> page index in this file
    let page_of: std::collections::HashMap<usize, usize> = sheets.iter().enumerate().map(|(k, s)| (p.sheet_index(s.id), k)).collect();
    let mut pages = vec![];
    let mut page_sizes: Vec<[f32; 2]> = vec![];
    let mut page_links: Vec<Vec<([f32; 4], String)>> = vec![];
    let mut page_ximages: Vec<Vec<(usize, u32, u32, Vec<u8>)>> = vec![];
    let mut unicode_map: std::collections::BTreeMap<char, u16> = std::collections::BTreeMap::new();
    let mut unicode_list: Vec<char> = vec![];
    for s in &sheets {
        let sf = p.sheet_frame(s.id);
        let sz = sf.size();
        let mut pen = PdfPen {
            ops: String::from("1 J 1 j\n"),
            page_h: sz[1],
            color_mode: opts.color_mode,
            links: vec![],
            unicode_map,
            unicode_list,
            ximages: vec![],
            italic: false,
            face: None,
        };
        draw_sheet(p, d, s.id, &mut pen);
        pages.push(pen.ops);
        page_sizes.push(sz);
        page_links.push(pen.links);
        page_ximages.push(pen.ximages);
        unicode_map = pen.unicode_map;
        unicode_list = pen.unicode_list;
    }
    let n = pages.len();
    let has_unicode = !unicode_list.is_empty();
    let base_font_objs = if has_unicode { 10 } else { 5 } + PDF_STYLE_FONTS.len();
    // objects: 1 catalog, 2 pages, 3 F1, 4 F2, 5 F3, [6 F4 Type0, 7 CIDFont, 8 ToUnicode, 9 FontDescriptor, 10 TTF],
    // then per page: page obj, content obj; then annotations; then XObject images; then outline; [then XMP + OutputIntent]
    let first_page_obj = base_font_objs + 1;
    let page_id = |i: usize| first_page_obj + i * 2;
    let mut next = first_page_obj + 2 * n;
    let mut annots: Vec<Vec<(usize, String)>> = vec![vec![]; n];
    for (pi, links) in page_links.iter().enumerate() {
        for (r, text) in links {
            let Some((sheet_ix, at)) = reference_target(p, text) else { continue };
            let Some(&target) = page_of.get(&sheet_ix) else { continue };
            let t_ph = page_sizes[target][1];
            let dest = format!("[{} 0 R /XYZ {:.2} {:.2} 0]", page_id(target), at[0] * K, (t_ph - at[1]) * K);
            let body = format!(
                "<< /Type /Annot /Subtype /Link /Rect [{:.2} {:.2} {:.2} {:.2}] /Border [0 0 0] /F 4 /Dest {dest} >>",
                r[0].min(r[2]),
                r[1].min(r[3]),
                r[0].max(r[2]),
                r[1].max(r[3])
            );
            annots[pi].push((next, body));
            next += 1;
        }
    }
    let mut ximg_objs: Vec<Vec<(usize, usize, Vec<u8>)>> = vec![vec![]; n];
    for (pi, imgs) in page_ximages.into_iter().enumerate() {
        for (local_idx, w, h, rgb) in imgs {
            let obj_id = next;
            next += 1;
            let mut stream = format!(
                "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length {} >>\nstream\n",
                rgb.len()
            )
            .into_bytes();
            stream.extend_from_slice(&rgb);
            stream.extend_from_slice(b"\nendstream");
            ximg_objs[pi].push((local_idx, obj_id, stream));
        }
    }
    let outline_root = next;
    let first_item = outline_root + 1;
    next = first_item + n;
    let (meta_id, intent_id, info_id) = if opts.pdf_a {
        let m = next;
        let oi = next + 1;
        let inf = next + 2;
        (Some(m), Some(oi), Some(inf))
    } else {
        (None, None, None)
    };

    let mut objs: Vec<Vec<u8>> = vec![];
    let mut catalog = format!("<< /Type /Catalog /Pages 2 0 R /Outlines {outline_root} 0 R /PageMode /UseOutlines");
    if let (Some(m), Some(oi)) = (meta_id, intent_id) {
        catalog += &format!(" /Metadata {m} 0 R /OutputIntents [{oi} 0 R]");
    }
    catalog += " >>";
    objs.push(catalog.into_bytes());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", page_id(i))).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n).into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>".to_vec());
    if has_unicode {
        // Objects 6..=10: Type0 + CIDFontType2 + ToUnicode CMap + FontDescriptor + embedded minimal TrueType program
        objs.push(b"<< /Type /Font /Subtype /Type0 /BaseFont /OhmlineUnicode /Encoding /Identity-H /DescendantFonts [7 0 R] /ToUnicode 8 0 R >>".to_vec());
        objs.push(b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /OhmlineUnicode /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /DW 1000 /CIDToGIDMap /Identity /FontDescriptor 9 0 R >>".to_vec());
        let cmap = build_tounicode_cmap(&unicode_list);
        let mut cmap_obj = format!("<< /Length {} >>\nstream\n", cmap.len()).into_bytes();
        cmap_obj.extend_from_slice(&cmap);
        cmap_obj.extend_from_slice(b"\nendstream");
        objs.push(cmap_obj);
        objs.push(b"<< /Type /FontDescriptor /FontName /OhmlineUnicode /Flags 4 /FontBBox [0 -200 1000 800] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /FontFile2 10 0 R >>".to_vec());
        let ttf = build_minimal_unicode_ttf(unicode_list.len());
        let mut ttf_obj = format!("<< /Length {} /Length1 {} >>\nstream\n", ttf.len(), ttf.len()).into_bytes();
        ttf_obj.extend_from_slice(&ttf);
        ttf_obj.extend_from_slice(b"\nendstream");
        objs.push(ttf_obj);
    }
    // the standard bold / italic / serif faces after the base fonts
    let style_first = objs.len() + 1;
    for (_, base) in PDF_STYLE_FONTS {
        objs.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>").into_bytes());
    }
    let mut font_res = if has_unicode { "/F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R".to_string() } else { "/F1 3 0 R /F2 4 0 R /F3 5 0 R".to_string() };
    for (i, (res, _)) in PDF_STYLE_FONTS.iter().enumerate() {
        font_res += &format!(" /{res} {} 0 R", style_first + i);
    }
    for (i, ops) in pages.iter().enumerate() {
        let (w, h) = (page_sizes[i][0] * K, page_sizes[i][1] * K);
        let annot_ref = if annots[i].is_empty() {
            String::new()
        } else {
            format!(" /Annots [{}]", annots[i].iter().map(|(id, _)| format!("{id} 0 R")).collect::<Vec<_>>().join(" "))
        };
        let xobj_ref = if ximg_objs[i].is_empty() {
            String::new()
        } else {
            let entries: Vec<String> = ximg_objs[i].iter().map(|(li, oid, _)| format!("/Im{li} {oid} 0 R")).collect();
            format!(" /XObject << {} >>", entries.join(" "))
        };
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Resources << /Font << {font_res} >>{xobj_ref} >> /Contents {} 0 R{annot_ref} >>",
                page_id(i) + 1
            )
            .into_bytes(),
        );
        let mut c = format!("<< /Length {} >>\nstream\n", ops.len()).into_bytes();
        c.extend_from_slice(ops.as_bytes());
        c.extend_from_slice(b"\nendstream");
        objs.push(c);
    }
    for list in &annots {
        for (_, body) in list {
            objs.push(body.clone().into_bytes());
        }
    }
    for list in ximg_objs {
        for (_, _, stream) in list {
            objs.push(stream);
        }
    }
    // outline: one bookmark per sheet, "number – title"
    if n == 0 {
        objs.push(b"<< /Type /Outlines /Count 0 >>".to_vec());
    } else {
        objs.push(format!("<< /Type /Outlines /First {} 0 R /Last {} 0 R /Count {n} >>", first_item, first_item + n.saturating_sub(1)).into_bytes());
    }
    for (i, s) in sheets.iter().enumerate() {
        let st_title = p.tr(&s.title);
        let title = if st_title.trim().is_empty() { s.name.clone() } else { format!("{} - {}", s.name, st_title) };
        let mut item = format!("<< /Title ({}) /Parent {outline_root} 0 R /Dest [{} 0 R /Fit]", outline_text(&title), page_id(i));
        if i > 0 {
            item += &format!(" /Prev {} 0 R", first_item + i - 1);
        }
        if i + 1 < n {
            item += &format!(" /Next {} 0 R", first_item + i + 1);
        }
        item += " >>";
        objs.push(item.into_bytes());
    }
    if opts.pdf_a {
        let xmp = format!(
            "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
  <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
    <rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">\n\
      <pdfaid:part>1</pdfaid:part>\n\
      <pdfaid:conformance>B</pdfaid:conformance>\n\
    </rdf:Description>\n\
    <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
      <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:title>\n\
    </rdf:Description>\n\
  </rdf:RDF>\n\
</x:xmpmeta>\n\
<?xpacket end=\"w\"?>",
            xml_escape(&p.tr(&p.name))
        );
        let mut xmp_obj = format!("<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n", xmp.len()).into_bytes();
        xmp_obj.extend_from_slice(xmp.as_bytes());
        xmp_obj.extend_from_slice(b"\nendstream");
        objs.push(xmp_obj);
        objs.push(
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB IEC61966-2.1) /Info (sRGB IEC61966-2.1) >>".to_vec(),
        );
        objs.push(
            format!("<< /Title ({}) /Producer (Ohmline) /Creator (Ohmline) >>", outline_text(&p.tr(&p.name))).into_bytes(),
        );
    }
    if opts.compress {
        crate::pdfpost::compress_streams(&mut objs);
    }
    let file_id: [u8; 16] = {
        let mut seed = p.name.clone().into_bytes();
        seed.extend_from_slice(format!("{}{}", objs.len(), p.order_no).as_bytes());
        crate::pdfpost::md5(&seed)
    };
    let mut encrypt_id = None;
    if opts.encrypted() {
        let perms = crate::pdfpost::Permissions { print: opts.allow_print, copy: opts.allow_copy, modify: false };
        let dict = crate::pdfpost::encrypt(&mut objs, &opts.user_password, &opts.owner_password, perms, &file_id);
        objs.push(dict.into_bytes());
        encrypt_id = Some(objs.len());
    }
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    let info_entry = info_id.map(|id| format!(" /Info {id} 0 R")).unwrap_or_default();
    let id_entry = if opts.pdf_a || encrypt_id.is_some() {
        let h = crate::pdfpost::hex(&file_id);
        let enc = encrypt_id.map(|e| format!(" /Encrypt {e} 0 R")).unwrap_or_default();
        format!(" /ID [<{h}> <{h}>]{enc}")
    } else {
        String::new()
    };
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R{info_entry}{id_entry} >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

fn xml_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            _ => o.push(ch),
        }
    }
    o
}

/// Build a PDF `/ToUnicode` CMap mapping CIDs `1..=chars.len()` to UTF-16BE code units (G35).
fn build_tounicode_cmap(chars: &[char]) -> Vec<u8> {
    let mut s = String::from(
        "/CIDInit /ProcSet findresource begin\n\
12 dict begin\n\
begincmap\n\
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
/CMapName /Ohmline-UTF16 def\n\
/CMapType 2 def\n\
1 begincodespacerange\n\
<0000> <FFFF>\n\
endcodespacerange\n",
    );
    for (chunk_idx, chunk) in chars.chunks(100).enumerate() {
        s += &format!("{} beginbfchar\n", chunk.len());
        for (i, &ch) in chunk.iter().enumerate() {
            let cid = (chunk_idx * 100 + i + 1) as u16;
            let mut u16buf = [0u16; 2];
            let enc = ch.encode_utf16(&mut u16buf);
            let mut hex = String::new();
            for &u in enc.iter() {
                hex += &format!("{u:04X}");
            }
            s += &format!("<{cid:04X}> <{hex}>\n");
        }
        s += "endbfchar\n";
    }
    s += "endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend";
    s.into_bytes()
}

/// Minimal valid TrueType `sfnt` font program with `1 + count` glyphs so PDF viewers and PDF/A
/// validators have an embedded `/FontFile2` glyph outline table for `/F4` (G35, G19).
fn build_minimal_unicode_ttf(count: usize) -> Vec<u8> {
    let num_glyphs = (count + 1).min(65535) as u16;
    let mut glyf = Vec::new();
    let mut loca_offsets = vec![0u32];
    for _ in 0..num_glyphs {
        let mut g = Vec::with_capacity(28);
        for v in [1i16, 120, 40, 760, 680] {
            g.extend_from_slice(&v.to_be_bytes());
        }
        g.extend_from_slice(&3u16.to_be_bytes());
        g.extend_from_slice(&0u16.to_be_bytes());
        g.extend_from_slice(&[0x01, 0x01, 0x01, 0x01]);
        for dx in [120i16, 640, 0, -640] {
            g.extend_from_slice(&dx.to_be_bytes());
        }
        for dy in [40i16, 0, 640, -640] {
            g.extend_from_slice(&dy.to_be_bytes());
        }
        while g.len() % 4 != 0 {
            g.push(0);
        }
        glyf.extend_from_slice(&g);
        loca_offsets.push(glyf.len() as u32);
    }
    let mut loca = Vec::with_capacity(loca_offsets.len() * 4);
    for off in loca_offsets {
        loca.extend_from_slice(&off.to_be_bytes());
    }
    let mut hmtx = Vec::with_capacity(num_glyphs as usize * 4);
    for _ in 0..num_glyphs {
        hmtx.extend_from_slice(&880u16.to_be_bytes());
        hmtx.extend_from_slice(&120i16.to_be_bytes());
    }
    let mut head = Vec::with_capacity(54);
    head.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    head.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    head.extend_from_slice(&0u32.to_be_bytes());
    head.extend_from_slice(&0x5F0F_3CF5u32.to_be_bytes());
    head.extend_from_slice(&0x000Bu16.to_be_bytes());
    head.extend_from_slice(&1000u16.to_be_bytes());
    head.extend_from_slice(&0u64.to_be_bytes());
    head.extend_from_slice(&0u64.to_be_bytes());
    for v in [0i16, -200, 880, 800] {
        head.extend_from_slice(&v.to_be_bytes());
    }
    head.extend_from_slice(&0u16.to_be_bytes());
    head.extend_from_slice(&8u16.to_be_bytes());
    for v in [2i16, 1, 0] {
        head.extend_from_slice(&v.to_be_bytes());
    }
    let mut hhea = Vec::with_capacity(36);
    hhea.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    for v in [800i16, -200, 0] {
        hhea.extend_from_slice(&v.to_be_bytes());
    }
    hhea.extend_from_slice(&880u16.to_be_bytes());
    for v in [0i16, 0, 800, 1, 0, 0, 0, 0, 0, 0, 0] {
        hhea.extend_from_slice(&v.to_be_bytes());
    }
    hhea.extend_from_slice(&num_glyphs.to_be_bytes());
    let mut maxp = Vec::with_capacity(32);
    maxp.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    for v in [num_glyphs, 4, 1, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0] {
        maxp.extend_from_slice(&v.to_be_bytes());
    }
    let mut post = Vec::with_capacity(32);
    post.extend_from_slice(&0x0003_0000u32.to_be_bytes());
    post.extend_from_slice(&0u32.to_be_bytes());
    post.extend_from_slice(&(-100i16).to_be_bytes());
    post.extend_from_slice(&50i16.to_be_bytes());
    for _ in 0..5 {
        post.extend_from_slice(&0u32.to_be_bytes());
    }
    let name = [0u8, 0, 0, 0, 0, 6].to_vec();
    let tables: [(&[u8; 4], Vec<u8>); 8] = [
        (b"glyf", glyf),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"loca", loca),
        (b"maxp", maxp),
        (b"name", name),
        (b"post", post),
    ];
    let num_t = tables.len() as u16;
    let entry_sel = 3u16;
    let search_range = (1u16 << entry_sel) * 16;
    let range_shift = num_t * 16 - search_range;
    let mut sfnt = Vec::new();
    sfnt.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    for v in [num_t, search_range, entry_sel, range_shift] {
        sfnt.extend_from_slice(&v.to_be_bytes());
    }
    let mut offset = 12u32 + (num_t as u32) * 16;
    let mut bodies = Vec::new();
    for (tag, mut data) in tables {
        let orig_len = data.len() as u32;
        while data.len() % 4 != 0 {
            data.push(0);
        }
        let mut csum = 0u32;
        for ch in data.chunks_exact(4) {
            csum = csum.wrapping_add(u32::from_be_bytes([ch[0], ch[1], ch[2], ch[3]]));
        }
        sfnt.extend_from_slice(tag);
        sfnt.extend_from_slice(&csum.to_be_bytes());
        sfnt.extend_from_slice(&offset.to_be_bytes());
        sfnt.extend_from_slice(&orig_len.to_be_bytes());
        offset += data.len() as u32;
        bodies.extend_from_slice(&data);
    }
    sfnt.extend_from_slice(&bodies);
    sfnt
}

/// A bookmark title as a PDF string: UTF-16BE with BOM (`\376\377`) when non-Latin-1 characters
/// are present, otherwise escaped PDFDocEncoding (G35).
fn outline_text(s: &str) -> String {
    if s.chars().any(|c| (c as u32) >= 0x100) {
        let mut o = String::from("\\376\\377");
        for ch in s.chars() {
            let mut u16buf = [0u16; 2];
            for &u in ch.encode_utf16(&mut u16buf).iter() {
                for b in u.to_be_bytes() {
                    o += &format!("\\{b:03o}");
                }
            }
        }
        return o;
    }
    let mut o = String::new();
    for ch in s.chars() {
        match ch {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(ch);
            }
            c if (c as u32) < 0x20 => o.push(' '),
            c if (c as u32) < 0x80 => o.push(c),
            c => o += &format!("\\{:03o}", c as u32),
        }
    }
    o
}
