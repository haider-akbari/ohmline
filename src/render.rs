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

const LW: f32 = 0.25;

pub fn draw_border(p: &Project, sheet: &Sheet, pen: &mut dyn Pen) {
    let f = &p.frame;
    let cb = f.col_bounds();
    let rb = f.row_bounds();
    let (lo, hi) = (f.frame_lo(), f.frame_hi());
    let size = f.size();
    let (nc, nr) = (cb.len() - 1, rb.len() - 1);
    // the frame runs on the grid; column numbers and row letters sit in the margin outside
    pen.rect(lo, hi, 0.35, FRAME_INK, None);
    for i in 0..nc {
        let (x0, x1) = (cb[i], cb[i + 1]);
        if i > 0 {
            pen.line([x0, 0.0], [x0, lo[1]], 0.18, FRAME_INK);
            pen.line([x0, hi[1]], [x0, size[1]], 0.18, FRAME_INK);
        }
        let cx = (x0 + x1) / 2.0;
        pen.text([cx, lo[1] / 2.0], 2.0, &(i + 1).to_string(), Align::Center, false, FRAME_INK, false);
        pen.text([cx, (hi[1] + size[1]) / 2.0], 2.0, &(i + 1).to_string(), Align::Center, false, FRAME_INK, false);
    }
    for i in 0..nr {
        let (y0, y1) = (rb[i], rb[i + 1]);
        if i > 0 {
            pen.line([0.0, y0], [lo[0], y0], 0.18, FRAME_INK);
            pen.line([hi[0], y0], [size[0], y0], 0.18, FRAME_INK);
        }
        let cy = (y0 + y1) / 2.0;
        let n = FrameDef::row_name(i);
        pen.text([lo[0] / 2.0, cy], 2.0, &n, Align::Center, false, FRAME_INK, false);
        pen.text([(hi[0] + size[0]) / 2.0, cy], 2.0, &n, Align::Center, false, FRAME_INK, false);
    }
    // note strip on the left: the legal note written upwards
    let sx = f.area_lo()[0];
    if sx > lo[0] + 0.5 {
        let ty = if sheet.doc_type == DocType::Cover { hi[1] } else { f.title_y() };
        let note_bottom = ty - 12.5;
        pen.line([sx, lo[1]], [sx, ty], 0.3, FRAME_INK);
        pen.line([lo[0], note_bottom], [sx, note_bottom], 0.18, FRAME_INK);
        let note = expand_frame_text(p, sheet, &p.attributes.get("Disclaimer").cloned().unwrap_or_default());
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
        draw_cells(p, sheet, &f.cover_cells, [0.0, 0.0], 1.0, pen);
    } else {
        draw_title_block(p, sheet, pen);
    }
}

/// Fill a title-block placeholder text from the project and sheet.
pub fn expand_frame_text(p: &Project, sheet: &Sheet, s: &str) -> String {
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
            "project" => p.name.clone(),
            "order" => p.order_no.clone(),
            "title" => sheet.title.clone(),
            // the title when it adds something to the document type
            "subtitle" => {
                if sheet.title.trim().eq_ignore_ascii_case(doc_type_name(sheet)) {
                    String::new()
                } else {
                    sheet.title.clone()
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
            "format" => p.frame.paper.name().to_string(),
            "doctype" => doc_type_name(sheet).to_string(),
            k if k.starts_with("attr:") => p.attributes.get(&k[5..]).cloned().unwrap_or_default(),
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

fn draw_title_block(p: &Project, sheet: &Sheet, pen: &mut dyn Pen) {
    let f = &p.frame;
    if f.title_h <= 0.0 {
        return;
    }
    let (lo, hi) = (f.frame_lo(), f.frame_hi());
    let y0 = f.title_y();
    pen.line([lo[0], y0], [hi[0], y0], 0.35, FRAME_INK);
    let (o, k) = f.title_origin();
    draw_cells(p, sheet, &f.cells, o, k, pen);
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

/// Draw frame cells at `origin` (x scaled by `k`), filling their texts from the project.
fn draw_cells(p: &Project, sheet: &Sheet, cells: &[FrameCell], origin: [f32; 2], k: f32, pen: &mut dyn Pen) {
    for c in cells {
        let a = [origin[0] + c.x * k, origin[1] + c.y];
        let b = [origin[0] + (c.x + c.w) * k, origin[1] + c.y + c.h];
        pen.rect(a, b, 0.18, FRAME_INK, None);
        let mut top = a[1];
        if !c.label.is_empty() {
            let lh = (c.size * 0.8).clamp(1.3, 3.0);
            pen.text([a[0] + 1.0, a[1] + lh * 0.9], lh, &c.label, Align::Left, false, INK, false);
            if c.h > lh * 3.0 {
                top += lh * 1.6;
            }
        }
        if c.value.trim() == "{symbol:projection}" {
            draw_projection_symbol([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], (b[1] - a[1]).min(12.0), pen);
            continue;
        }
        let text = expand_frame_text(p, sheet, &c.value);
        // blank lines keep their space (as in the subject box), but a box of blanks draws nothing
        let lines: Vec<&str> = text.lines().collect();
        if lines.iter().all(|l| l.trim().is_empty()) {
            continue;
        }
        let size = c.size.clamp(0.8, 20.0);
        let step = size * 1.35;
        // a labelled box puts its text under the label, others centre it
        let first_y = if !c.label.is_empty() && c.h > size * 4.0 { top + size * 1.6 } else { (top + b[1]) / 2.0 - step * (lines.len() as f32 - 1.0) / 2.0 };
        let mut y = first_y;
        // a labelled one-line box writes the value beside the label
        let beside = !c.label.is_empty() && c.h <= size * 4.0;
        let x_left = if beside { a[0] + 1.0 + c.label.chars().count() as f32 * (c.size * 0.8).clamp(1.3, 3.0) * 0.6 + 2.0 } else { a[0] + 1.5 };
        for l in lines {
            let max_chars = (((b[0] - x_left.max(a[0])) - 1.0) / (size * 0.6)).max(1.0) as usize;
            let clipped: String = if l.chars().count() > max_chars { l.chars().take(max_chars).collect() } else { l.to_string() };
            if c.center && !beside {
                pen.text([(a[0] + b[0]) / 2.0, y], size, &clipped, Align::Center, false, INK, false);
            } else {
                pen.text([x_left, y], size, &clipped, Align::Left, false, INK, false);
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
        for w in corners.windows(2) {
            dash_dot(pen, w[0], w[1], 0.25, FIELD_INK);
        }
        let mut tag = String::new();
        if !f.hla.is_empty() {
            tag += &format!("{}{}", p.settings.sep_hla, f.hla);
        }
        if !f.loc.is_empty() {
            tag += &format!("{}{}", p.settings.sep_loc, f.loc);
        }
        if !f.text.is_empty() {
            tag += &format!("  {}", f.text);
        }
        if !tag.is_empty() {
            pen.text([lo[0] + 1.2, lo[1] + 2.4], 2.5, &tag, Align::Left, false, FIELD_INK, false);
        }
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
fn draw_report(p: &Project, d: &Derived, sheet: &Sheet, kind: ReportKind, pen: &mut dyn Pen) {
    match kind {
        ReportKind::Contents => draw_contents(p, sheet, pen),
        ReportKind::Bom => draw_bom(p, sheet, pen),
        ReportKind::Terminals => draw_terminal_page(p, d, sheet, pen),
        _ => draw_table(p, d, sheet, kind, pen),
    }
}

/// Table of contents: page | description | index modification (one column per release).
fn draw_contents(p: &Project, sheet: &Sheet, pen: &mut dyn Pen) {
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
    let heads: Vec<String> = if p.revisions.is_empty() {
        (0..10).map(|i| ((b'A' + i as u8) as char).to_string()).collect()
    } else {
        let mut v: Vec<String> = p.revisions.iter().take(10).map(|r| r.index()).collect();
        v.resize(10, String::new());
        v
    };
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
    for (r, s) in p.sheets.iter().skip(page * per).take(per).enumerate() {
        let yc = y2 + rh * r as f32 + rh / 2.0;
        let i = p.sheet_index(s.id) + 1;
        pen.text([x0 + 3.0, yc], 3.4, &i.to_string(), Align::Left, false, INK, false);
        let dt = doc_type_name(s);
        let desc = if s.title.trim().is_empty() || s.title.trim().eq_ignore_ascii_case(dt) { dt.to_string() } else { format!("{dt} – {}", s.title) };
        pen.text([x_desc + 5.0, yc], 3.4, &fit(&desc, x_idx - x_desc - 5.0, 3.4), Align::Left, false, INK, false);
        if p.revisions.is_empty() {
            pen.text([x_idx + cw / 2.0, yc], 3.4, &s.issue, Align::Center, false, INK, false);
        } else {
            for (c, rev) in p.revisions.iter().take(10).enumerate() {
                if rev.applies_to(s.id) {
                    pen.text([x_idx + cw * c as f32 + cw / 2.0, yc], 3.0, &rev.index(), Align::Center, false, INK, false);
                }
            }
        }
    }
}

/// Bill of material: quantity line, then one row per article and location.
fn draw_bom(p: &Project, sheet: &Sheet, pen: &mut dyn Pen) {
    let a = p.frame.area_lo();
    let hi = p.frame.frame_hi();
    let qty = p.attributes.get("Quantity").cloned().unwrap_or_else(|| "1".into());
    pen.text([a[0] + 6.8, a[1] + 5.6], 3.8, &format!("Quantity:  {qty}    Nos."), Align::Left, false, INK, false);
    let top = a[1] + 12.0;
    let rh = crate::listpages::BOM_ROW_H;
    let per = crate::listpages::bom_rows_per_page(p);
    let rows = crate::listpages::bom_sheet_rows(p);
    let page = sheet.report_page as usize;
    let xs = [a[0], 113.2, 135.8, 179.0, 221.9, 364.7, hi[0]];
    let heads = ["(Quantity) Designation", "Location", "Article Number", "Manufacturer", "Description", "HLA"];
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
    for (r, row) in rows.iter().skip(page * per).take(per).enumerate() {
        let yc = top + rh * (r as f32 + 1.5);
        for (i, cell) in row.iter().enumerate().take(6) {
            pen.text([xs[i] + 1.5, yc], th, &fit(cell, xs[i + 1] - xs[i] - 1.5, th), Align::Left, false, INK, false);
        }
    }
}

/// Terminal list: one strip per page, one column per terminal (the reference's terminal plan).
fn draw_terminal_page(p: &Project, d: &Derived, sheet: &Sheet, pen: &mut dyn Pen) {
    let pages = crate::listpages::terminal_pages(p, d);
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
    pen.text([86.3, (ys[9] + ys[10]) / 2.0], 1.5, "TERMINAL FUNCTION", Align::Center, true, INK, false);
    // strip name, big and upright
    pen.text([31.7, (ys[3] + ys[9]) / 2.0], 3.4, "terminal strip", Align::Center, true, INK, false);
    pen.text([45.6, (ys[3] + ys[9]) / 2.0], 6.5, &tp.strip, Align::Center, true, INK, false);
    // row labels
    let lx = (x_lab + x_cols) / 2.0;
    pen.text([lx, (ys[3] + ys[4]) / 2.0], 1.6, "Placement in Schematics", Align::Center, true, INK, false);
    pen.text([lx - 2.5, (ys[4] + ys[5]) / 2.0], 2.6, "target", Align::Center, true, INK, false);
    pen.text([lx + 2.5, (ys[4] + ys[5]) / 2.0], 2.6, "internal", Align::Center, true, INK, false);
    pen.text([lx, (ys[5] + ys[6]) / 2.0], 2.0, "jumpers", Align::Center, false, INK, false);
    pen.text([lx, (ys[6] + ys[7]) / 2.0], 2.0, "terminal number", Align::Center, false, INK, false);
    pen.text([lx, (ys[7] + ys[8]) / 2.0], 2.0, "potential", Align::Center, false, INK, false);
    pen.text([lx - 2.5, (ys[8] + ys[9]) / 2.0], 2.6, "target", Align::Center, true, INK, false);
    pen.text([lx + 2.5, (ys[8] + ys[9]) / 2.0], 2.6, "external", Align::Center, true, INK, false);
    // one column per terminal
    let th = 2.0;
    for (i, t) in tp.cols.iter().enumerate() {
        let x = x_cols + cw * i as f32;
        pen.line([x + cw, ys[0]], [x + cw, ys[10]], 0.15, INK);
        let cx = x + cw / 2.0;
        pen.text([cx, ys[4] - 1.5], 1.8, &t.placement, Align::Left, true, INK, false);
        let side = |targets: &Vec<String>, pin_at: f32, dev_at: f32, pen: &mut dyn Pen| {
            if let Some(first) = targets.first() {
                let (dev, pin) = match first.rfind(':') {
                    Some(k) => (&first[..k], &first[k..]),
                    None => (first.as_str(), ""),
                };
                pen.text([cx, pin_at], th, pin, Align::Left, true, INK, false);
                let more = if targets.len() > 1 { format!(" (+{})", targets.len() - 1) } else { String::new() };
                pen.text([cx, dev_at], th, &format!("{dev}{more}"), Align::Left, true, INK, false);
            }
        };
        side(&t.internal, ys[4] + 21.0, ys[5] - 1.0, pen);
        pen.text([cx, (ys[6] + ys[7]) / 2.0], 2.4, &t.number, Align::Center, true, INK, false);
        pen.text([cx, (ys[7] + ys[8]) / 2.0], th, &t.potential, Align::Center, true, INK, false);
        side(&t.external, ys[8] + 18.0, ys[9] - 1.0, pen);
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
fn draw_table(p: &Project, d: &Derived, sheet: &Sheet, kind: ReportKind, pen: &mut dyn Pen) {
    let t = crate::reports::table(p, d, kind);
    let (lo, hi) = (p.frame.area_lo(), p.frame.frame_hi());
    let x0 = lo[0] + 5.0;
    let x1 = hi[0] - 5.0;
    let top = lo[1] + 14.0;
    pen.text([x0, lo[1] + 7.0], 4.5, t.title, Align::Left, false, INK, false);
    let per = crate::reports::rows_per_page(p);
    let pages = t.rows.len().div_ceil(per).max(1);
    let page = (sheet.report_page as usize).min(pages - 1);
    // column widths from the longest text, scaled to the table width
    let ncol = t.header.len();
    let mut want: Vec<f32> = t.header.iter().map(|h| h.chars().count() as f32).collect();
    for r in &t.rows {
        for (i, c) in r.iter().enumerate().take(ncol) {
            want[i] = want[i].max((c.chars().count() as f32).min(60.0));
        }
    }
    let total: f32 = want.iter().map(|w| w + 2.0).sum();
    let ws: Vec<f32> = want.iter().map(|w| (w + 2.0) / total * (x1 - x0)).collect();
    let rh = crate::reports::ROW_H;
    pen.rect([x0, top], [x1, top + rh], 0.3, INK, None);
    let mut x = x0;
    for (i, h) in t.header.iter().enumerate() {
        pen.text([x + 1.0, top + rh / 2.0], 2.6, h, Align::Left, false, INK, false);
        x += ws[i];
        if i + 1 < ncol {
            pen.line([x, top], [x, top + rh * (1.0 + per as f32)], 0.15, INK);
        }
    }
    let rows = t.rows.iter().skip(page * per).take(per);
    let mut y = top + rh;
    for r in rows {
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

pub fn draw_sheet(p: &Project, d: &Derived, sheet_id: Id, pen: &mut dyn Pen) {
    let Some(sheet) = p.sheet(sheet_id) else { return };
    draw_border(p, sheet, pen);
    if let (DocType::Report, Some(kind)) = (sheet.doc_type, sheet.report) {
        draw_report(p, d, sheet, kind, pen);
    }
    draw_fields(p, sheet_id, pen);
    // wires
    for w in p.wires.values().filter(|w| w.sheet == sheet_id) {
        let (Some(a), Some(b)) = (p.nodes.get(&w.a), p.nodes.get(&w.b)) else { continue };
        let (pa, pb) = ([a.x, a.y], [b.x, b.y]);
        pen.line(pa, pb, LW, WIRE);
        if !w.number.is_empty() {
            let len = ((pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2)).sqrt();
            // reference rule: label each straight segment at least 2 × grid long, at its middle
            if len >= 2.0 * p.settings.grid_mm {
                let m = [(pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0];
                if (pa[0] - pb[0]).abs() < 0.01 {
                    pen.text([m[0] - 1.2, m[1]], 2.0, &w.number, Align::Center, true, NUM_INK, false);
                } else {
                    pen.text([m[0], m[1] - 1.4], 2.0, &w.number, Align::Center, false, NUM_INK, false);
                }
            }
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
        pen.text([t.x, t.y], t.h, &t.text, Align::Left, false, INK, false);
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
            Graphic::Line { a, b } => pen.line(x(*a), x(*b), LW, col),
            Graphic::Dashed { a, b } => pen.dashed(x(*a), x(*b), 0.18, col),
            Graphic::Rect { a, b, fill } => {
                let (pa, pb) = (x(*a), x(*b));
                let lo = [pa[0].min(pb[0]), pa[1].min(pb[1])];
                let hi = [pa[0].max(pb[0]), pa[1].max(pb[1])];
                pen.rect(lo, hi, LW, col, if *fill { Some(col) } else { None })
            }
            Graphic::Circle { c, r, fill } => pen.circle(x(*c), *r, LW, col, if *fill { Some(col) } else { None }),
            Graphic::Poly { pts, closed, fill } => {
                let v: Vec<[f32; 2]> = pts.iter().map(|p| x(*p)).collect();
                pen.poly(&v, *closed, LW, col, if *fill { Some(col) } else { None })
            }
            Graphic::Label { p, h, text, align } => pen.text(x(*p), *h, text, *align, false, col, false),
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
    for (i, t) in sym.texts.iter().enumerate() {
        let mut pos = xform([t.x, t.y], g.rot, at);
        if let Some(m) = g.text_moves.get(&(i as u32)) {
            pos = [pos[0] + m[0], pos[1] + m[1]];
        }
        let s: String = match t.ttype {
            TextType::DeviceTag => match g.sheet {
                Some(s) => p.designation_at(dev, s, at),
                None => p.designation(dev),
            },
            TextType::ComponentCode => comp.part_number.clone(),
            TextType::Function => dev.function.clone(),
            TextType::Fixed => t.text.clone(),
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
        out.push(GateText { slot: i as u32, ttype: t.ttype, pos, h: t.h, text: s, align });
    }
    out
}

fn draw_gate(p: &Project, d: &Derived, g: &GateInst, pen: &mut dyn Pen) {
    let Some((_, _, sym)) = p.gate_def(g) else { return };
    let at = [g.x, g.y];
    draw_symbol_graphics(sym, g.rot, at, pen, INK);
    for (i, t) in sym.texts.iter().enumerate() {
        if t.ttype == TextType::ContactMirror {
            let mut pos = xform([t.x, t.y], g.rot, at);
            if let Some(m) = g.text_moves.get(&(i as u32)) {
                pos = [pos[0] + m[0], pos[1] + m[1]];
            }
            draw_mirror(p, g, pos, t.h, pen);
        }
    }
    for t in gate_texts(p, d, g) {
        let col = match t.ttype {
            TextType::RefToMaster | TextType::RefToSlave | TextType::SheetRef => REF_INK,
            _ => INK,
        };
        pen.text(t.pos, t.h, &t.text, t.align, false, col, false);
    }
}

/// Contact mirror (contact arrangement) drawn under a master symbol.
fn draw_mirror(p: &Project, g: &GateInst, at: [f32; 2], h: f32, pen: &mut dyn Pen) {
    let lines = engine::contact_mirror(p, g);
    if lines.is_empty() {
        return;
    }
    let row = h * 1.9;
    let w = 30.0;
    let x0 = at[0] - w / 2.0;
    pen.line([x0, at[1]], [x0 + w, at[1]], 0.18, INK);
    let mut y = at[1] + row * 0.6;
    for l in &lines {
        let pins = l.pins.iter().map(|(a, b)| format!("{a}-{b}")).collect::<Vec<_>>().join(" ");
        // small contact glyph
        let gx = x0 + 1.5;
        match l.kind.as_str() {
            "NC" => {
                pen.line([gx + 1.6, y - h * 0.5], [gx + 1.6, y - h * 0.15], 0.15, INK);
                pen.line([gx, y + h * 0.45], [gx + 2.0, y - h * 0.35], 0.15, INK);
            }
            _ => {
                pen.line([gx, y + h * 0.45], [gx + 1.6, y - h * 0.45], 0.15, INK);
            }
        }
        pen.text([x0 + 4.5, y], h, &format!("{} {}", l.kind, pins), Align::Left, false, INK, false);
        pen.text([x0 + w, y], h, &l.reference, Align::Right, false, REF_INK, false);
        y += row;
    }
    pen.line([x0 + w * 0.62, at[1]], [x0 + w * 0.62, y - row * 0.4], 0.12, [120, 120, 120]);
}

// ───────────────────────────── PDF ─────────────────────────────

pub struct PdfPen {
    pub ops: String,
    pub page_h: f32,
    /// cross-reference texts drawn on this page: PDF rectangle and the reference (G34)
    pub links: Vec<([f32; 4], String)>,
}

const K: f32 = 72.0 / 25.4;

impl PdfPen {
    fn pt(&self, p: [f32; 2]) -> (f32, f32) {
        (p[0] * K, (self.page_h - p[1]) * K)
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

/// A text string as runs for `Tj`, each `(symbol font?, escaped PDF string)` (G35). Characters
/// that neither font has print as `?`.
fn pdf_runs(s: &str) -> Vec<(bool, String)> {
    let mut runs: Vec<(bool, String)> = vec![];
    for ch in s.chars() {
        let (sym, byte) = match win_ansi(ch) {
            Some(b) => (false, b),
            None => match symbol_font(ch) {
                Some(b) => (true, b),
                None => (false, b'?'),
            },
        };
        if runs.last().map(|r| r.0) != Some(sym) {
            runs.push((sym, String::new()));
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
    }
    runs
}

/// `Tj` operators for `s` in font `font` at `size`, switching to the Symbol font (F3) and back.
fn pdf_show(s: &str, font: &str, size: f32) -> String {
    let mut out = String::new();
    let runs = pdf_runs(s);
    for (i, (sym, text)) in runs.iter().enumerate() {
        if *sym {
            out += &format!("/F3 {size:.2} Tf ");
        } else if i > 0 {
            out += &format!("/{font} {size:.2} Tf ");
        }
        out += &format!("({text}) Tj ");
    }
    out
}

impl PdfPen {
    fn stroke_cfg(&mut self, w: f32, c: Rgb) {
        self.ops += &format!(
            "{:.3} w {:.3} {:.3} {:.3} RG\n",
            (w * K).max(0.2),
            c[0] as f32 / 255.0,
            c[1] as f32 / 255.0,
            c[2] as f32 / 255.0
        );
    }
    fn fill_cfg(&mut self, c: Rgb) {
        self.ops += &format!("{:.3} {:.3} {:.3} rg\n", c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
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
        let width = s.chars().count() as f32 * size * cw;
        let shift = match align {
            Align::Left => 0.0,
            Align::Center => -width / 2.0,
            Align::Right => -width,
        };
        let (x, y) = self.pt(p);
        let font = if mono { "F2" } else { "F1" };
        // a cross-reference ("/2.D2") becomes a link to that place (G34)
        if c == REF_INK && s.contains('/') {
            let r = if vertical { [x - size * 0.15, y + shift, x + size * 0.85, y + shift + width] } else { [x + shift, y - size * 0.6, x + shift + width, y + size * 0.6] };
            self.links.push((r, s.to_string()));
        }
        self.fill_cfg(c);
        if vertical {
            self.ops += &format!(
                "BT /{font} {size:.2} Tf 0 1 -1 0 {:.2} {:.2} Tm {}ET\n",
                x + size * 0.35,
                y + shift,
                pdf_show(s, font, size)
            );
        } else {
            self.ops += &format!("BT /{font} {size:.2} Tf {:.2} {:.2} Td {}ET\n", x + shift, y - size * 0.35, pdf_show(s, font, size));
        }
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
    let rows = p.frame.row_bounds();
    let cols = p.frame.col_bounds();
    let row = (0..rows.len().saturating_sub(1)).find(|r| FrameDef::row_name(*r).eq_ignore_ascii_case(&letters))?;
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
    let sheets: Vec<&Sheet> = p.sheets.iter().filter(|s| which.contains(&s.id)).collect();
    // project sheet index -> page index in this file
    let page_of: std::collections::HashMap<usize, usize> = sheets.iter().enumerate().map(|(k, s)| (p.sheet_index(s.id), k)).collect();
    let mut pages = vec![];
    let mut page_links: Vec<Vec<([f32; 4], String)>> = vec![];
    for s in &sheets {
        let mut pen = PdfPen { ops: String::from("1 J 1 j\n"), page_h: p.frame.size()[1], links: vec![] };
        draw_sheet(p, d, s.id, &mut pen);
        pages.push(pen.ops);
        page_links.push(pen.links);
    }
    let n = pages.len();
    let page_id = |i: usize| 6 + i * 2;
    // after the fonts and the pages: one annotation per resolvable link, then the outline
    let mut next = 6 + 2 * n;
    let mut annots: Vec<Vec<(usize, String)>> = vec![vec![]; n];
    let ph = p.frame.size()[1];
    for (pi, links) in page_links.iter().enumerate() {
        for (r, text) in links {
            let Some((sheet_ix, at)) = reference_target(p, text) else { continue };
            let Some(&target) = page_of.get(&sheet_ix) else { continue };
            let dest = format!("[{} 0 R /XYZ {:.2} {:.2} 0]", page_id(target), at[0] * K, (ph - at[1]) * K);
            let body = format!(
                "<< /Type /Annot /Subtype /Link /Rect [{:.2} {:.2} {:.2} {:.2}] /Border [0 0 0] /Dest {dest} >>",
                r[0].min(r[2]),
                r[1].min(r[3]),
                r[0].max(r[2]),
                r[1].max(r[3])
            );
            annots[pi].push((next, body));
            next += 1;
        }
    }
    let outline_root = next;
    let first_item = outline_root + 1;
    // objects: 1 catalog, 2 pages, 3 font F1, 4 font F2, 5 font F3 (Symbol),
    // then per page: page obj, content obj; then annotations; then the outline
    let mut objs: Vec<Vec<u8>> = vec![];
    objs.push(format!("<< /Type /Catalog /Pages 2 0 R /Outlines {outline_root} 0 R /PageMode /UseOutlines >>").into_bytes());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", page_id(i))).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n).into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>".to_vec());
    let (w, h) = (p.frame.size()[0] * K, p.frame.size()[1] * K);
    for (i, ops) in pages.iter().enumerate() {
        let annot_ref = if annots[i].is_empty() {
            String::new()
        } else {
            format!(" /Annots [{}]", annots[i].iter().map(|(id, _)| format!("{id} 0 R")).collect::<Vec<_>>().join(" "))
        };
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {} 0 R{annot_ref} >>",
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
    // outline: one bookmark per sheet, "number – title"
    objs.push(format!("<< /Type /Outlines /First {} 0 R /Last {} 0 R /Count {n} >>", first_item, first_item + n.saturating_sub(1)).into_bytes());
    for (i, s) in sheets.iter().enumerate() {
        let title = if s.title.trim().is_empty() { s.name.clone() } else { format!("{} - {}", s.name, s.title) };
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
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

/// A bookmark title as a PDF string: brackets and backslashes escaped; characters outside
/// Latin-1 written as '?' (PDFDocEncoding agrees with Latin-1 for these).
fn outline_text(s: &str) -> String {
    let mut o = String::new();
    for ch in s.chars() {
        match ch {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(ch);
            }
            c if (c as u32) < 0x20 => o.push(' '),
            c if (c as u32) < 0x80 => o.push(c),
            c if (c as u32) < 0x100 => o += &format!("\\{:03o}", c as u32),
            _ => o.push('?'),
        }
    }
    o
}
