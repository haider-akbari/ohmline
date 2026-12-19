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

/// The underline of a `w` long text at `p` (M24): under the letters, also when the text is
/// vertical (reads bottom→top, so "under" is to the right and the text runs up).
pub fn underline<P: Pen + ?Sized>(pen: &mut P, p: [f32; 2], h: f32, w: f32, align: Align, vertical: bool, c: Rgb) {
    let s0 = match align {
        Align::Left => 0.0,
        Align::Center => -w / 2.0,
        Align::Right => -w,
    };
    let lw = (h * 0.07).max(0.13);
    if vertical {
        pen.line([p[0] + h * 0.62, p[1] - s0], [p[0] + h * 0.62, p[1] - s0 - w], lw, c);
    } else {
        pen.line([p[0] + s0, p[1] + h * 0.62], [p[0] + s0 + w, p[1] + h * 0.62], lw, c);
    }
}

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
    /// `vertical` = rotated 90° like `text` (M24: vertical free texts keep their style).
    #[allow(clippy::too_many_arguments)]
    fn text_styled(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, st: &TextStyle) {
        if st.bold {
            self.text_bold(p, h, s, align, vertical, c);
        } else {
            self.text(p, h, s, align, vertical, c, st.font == TextFont::Mono);
        }
        if st.underline && !s.is_empty() {
            // M24: as long as `text` above placed the letters (its estimate), not the screen's
            let cw = if st.font == TextFont::Mono { 0.6 } else { 0.52 };
            let w = s.chars().map(|ch| if ch as u32 >= 0x2E80 { 1.0 } else { cw }).sum::<f32>() * h * 1.25 * text_width();
            underline(self, p, h, w, align, vertical, c);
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

/// An editable project or sheet attribute displayed by a cover-sheet or title-block placeholder.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FrameAttrKey {
    ProjectName,
    OrderNo,
    ProjectAttr(String),
    SheetTitle,
    SheetDate,
    SheetDrawnBy,
    SheetIssue,
    SheetHla,
    SheetLoc,
    SheetCharacteristic,
    SheetAttr(String),
}

impl FrameAttrKey {
    pub fn label(&self) -> String {
        match self {
            FrameAttrKey::ProjectName => "Project".into(),
            FrameAttrKey::OrderNo => "Order / Document No.".into(),
            FrameAttrKey::ProjectAttr(k) => k.clone(),
            FrameAttrKey::SheetTitle => "Sheet title".into(),
            FrameAttrKey::SheetDate => "Date".into(),
            FrameAttrKey::SheetDrawnBy => "Drawn by".into(),
            FrameAttrKey::SheetIssue => "Issue / Revision".into(),
            FrameAttrKey::SheetHla => "Higher-level assignment (=)".into(),
            FrameAttrKey::SheetLoc => "Location (+)".into(),
            FrameAttrKey::SheetCharacteristic => "Characteristic".into(),
            FrameAttrKey::SheetAttr(k) => k.clone(),
        }
    }

    pub fn is_project_scope(&self) -> bool {
        matches!(self, FrameAttrKey::ProjectName | FrameAttrKey::OrderNo | FrameAttrKey::ProjectAttr(_))
    }

    pub fn is_multiline(&self) -> bool {
        match self {
            FrameAttrKey::ProjectAttr(k) | FrameAttrKey::SheetAttr(k) => {
                let low = k.to_ascii_lowercase();
                low.contains("note") || low.contains("address") || low.contains("disclaimer") || low.contains("description")
            }
            _ => false,
        }
    }

    pub fn get(&self, p: &Project, sheet_id: Id) -> String {
        match self {
            FrameAttrKey::ProjectName => p.name.clone(),
            FrameAttrKey::OrderNo => p.order_no.clone(),
            FrameAttrKey::ProjectAttr(k) => p.attributes.get(k).cloned().unwrap_or_default(),
            FrameAttrKey::SheetTitle => p.sheet(sheet_id).map(|s| s.title.clone()).unwrap_or_default(),
            FrameAttrKey::SheetDate => p.sheet(sheet_id).map(|s| s.date.clone()).unwrap_or_default(),
            FrameAttrKey::SheetDrawnBy => p.sheet(sheet_id).map(|s| s.drawn_by.clone()).unwrap_or_default(),
            FrameAttrKey::SheetIssue => p.sheet(sheet_id).map(|s| s.issue.clone()).unwrap_or_default(),
            FrameAttrKey::SheetHla => p.sheet(sheet_id).map(|s| s.hla.clone()).unwrap_or_default(),
            FrameAttrKey::SheetLoc => p.sheet(sheet_id).map(|s| s.loc.clone()).unwrap_or_default(),
            FrameAttrKey::SheetCharacteristic => p.sheet(sheet_id).map(|s| s.characteristic.clone()).unwrap_or_default(),
            FrameAttrKey::SheetAttr(k) => p
                .sheet_attrs
                .get(&sheet_id)
                .and_then(|a| a.iter().find(|x| x.name == *k))
                .map(|x| x.value.clone())
                .unwrap_or_default(),
        }
    }

    pub fn set(&self, p: &mut Project, sheet_id: Id, val: String) {
        match self {
            FrameAttrKey::ProjectName => p.name = val,
            FrameAttrKey::OrderNo => p.order_no = val,
            FrameAttrKey::ProjectAttr(k) => {
                if val.is_empty() {
                    p.attributes.remove(k);
                } else {
                    p.attributes.insert(k.clone(), val);
                }
            }
            FrameAttrKey::SheetTitle => {
                if let Some(s) = p.sheets.iter_mut().find(|s| s.id == sheet_id) {
                    s.title = val;
                }
            }
            FrameAttrKey::SheetDate => {
                if let Some(s) = p.sheets.iter_mut().find(|s| s.id == sheet_id) {
                    s.date = val;
                }
            }
            FrameAttrKey::SheetDrawnBy => {
                if let Some(s) = p.sheets.iter_mut().find(|s| s.id == sheet_id) {
                    s.drawn_by = val;
                }
            }
            FrameAttrKey::SheetIssue => {
                if let Some(s) = p.sheets.iter_mut().find(|s| s.id == sheet_id) {
                    s.issue = val;
                }
            }
            FrameAttrKey::SheetHla => {
                if let Some(s) = p.sheets.iter_mut().find(|s| s.id == sheet_id) {
                    s.hla = val;
                }
            }
            FrameAttrKey::SheetLoc => {
                if let Some(s) = p.sheets.iter_mut().find(|s| s.id == sheet_id) {
                    s.loc = val;
                }
            }
            FrameAttrKey::SheetCharacteristic => {
                if let Some(s) = p.sheets.iter_mut().find(|s| s.id == sheet_id) {
                    s.characteristic = val;
                }
            }
            FrameAttrKey::SheetAttr(k) => {
                let attrs = p.sheet_attrs.entry(sheet_id).or_default();
                if let Some(a) = attrs.iter_mut().find(|x| x.name == *k) {
                    a.value = val;
                } else if !val.is_empty() {
                    attrs.push(SheetAttr { name: k.clone(), value: val, ..Default::default() });
                }
                attrs.retain(|a| a.show || !a.value.is_empty());
            }
        }
    }
}

/// Clickable bounding box (in sheet mm) for an editable cover/frame attribute text.
#[derive(Clone, Debug)]
pub struct FrameAttrHit {
    pub key: FrameAttrKey,
    pub lo: [f32; 2],
    pub hi: [f32; 2],
}

/// Extract the first editable attribute key from a frame placeholder template string.
pub fn frame_attr_key(template: &str) -> Option<FrameAttrKey> {
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        let Some(j) = rest[i..].find('}') else { break };
        let k = &rest[i + 1..i + j];
        let found = match k {
            "project" => Some(FrameAttrKey::ProjectName),
            "order" => Some(FrameAttrKey::OrderNo),
            "notes" => Some(FrameAttrKey::ProjectAttr("General notes".into())),
            "title" | "title1" | "title2" | "subtitle" => Some(FrameAttrKey::SheetTitle),
            "date" => Some(FrameAttrKey::SheetDate),
            "drawn_by" => Some(FrameAttrKey::SheetDrawnBy),
            "issue" => Some(FrameAttrKey::SheetIssue),
            "hla" => Some(FrameAttrKey::SheetHla),
            "loc" => Some(FrameAttrKey::SheetLoc),
            "characteristic" => Some(FrameAttrKey::SheetCharacteristic),
            s if s.starts_with("attr:") && s.len() > 5 => Some(FrameAttrKey::ProjectAttr(s[5..].into())),
            s if s.starts_with("sattr:") && s.len() > 6 => Some(FrameAttrKey::SheetAttr(s[6..].into())),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
        rest = &rest[i + j + 1..];
    }
    None
}

/// All editable attribute text boxes on `sheet` (from cover cells, title-block cells, and frame texts).
pub fn frame_attr_hits(p: &Project, sheet: &Sheet) -> Vec<FrameAttrHit> {
    let f = p.sheet_frame(sheet.id);
    let is_cover = sheet.doc_type == DocType::Cover;
    let mut out = vec![];

    // 1. Cover cells or title-block cells
    let (cells, origin, scale) = if is_cover {
        (&f.cover_cells[..], [0.0f32, 0.0f32], 1.0f32)
    } else if f.title_h > 0.0 {
        let (o, k) = f.title_origin();
        (&f.cells[..], o, k)
    } else {
        (&[][..], [0.0, 0.0], 1.0)
    };
    for c in cells {
        if let Some(key) = frame_attr_key(&c.value) {
            let a = [origin[0] + c.x * scale, origin[1] + c.y * scale];
            let b = [a[0] + c.w * scale, a[1] + c.h * scale];
            out.push(FrameAttrHit { key, lo: a, hi: b });
        }
    }

    // 2. Frame texts (e.g. DACI cover & title block attribute fields)
    let mut push_text = |t: &FrameText, ox: f32, oy: f32, sx: f32, sy: f32| {
        if !t.scope.matches(sheet.doc_type) {
            return;
        }
        let Some(key) = frame_attr_key(&t.text) else { return };
        let su = (sx + sy) * 0.5;
        let pos = [ox + t.x * sx, oy + t.y * sy];
        let size = (t.size * su).clamp(0.8, 50.0);
        let expanded = expand_frame_text(p, sheet, &t.text);
        let lines: Vec<&str> = expanded.lines().filter(|l| !l.trim().is_empty()).collect();
        let n_lines = lines.len().max(1) as f32;
        let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
        let text_w = (max_chars * size * 0.65 * t.width).max(24.0);
        let text_h = (n_lines * size * 1.35).max(4.5);
        let (lo, hi) = if t.vertical {
            ([pos[0] - size * 0.6, pos[1] - text_w], [pos[0] + text_h, pos[1] + 1.0])
        } else {
            let (x0, x1) = match t.align {
                Align::Left => (pos[0] - 0.8, pos[0] + text_w + 0.8),
                Align::Center => (pos[0] - text_w * 0.5 - 0.8, pos[0] + text_w * 0.5 + 0.8),
                Align::Right => (pos[0] - text_w - 0.8, pos[0] + 0.8),
            };
            ([x0, pos[1] - size * 0.75], [x1, pos[1] + (n_lines - 1.0) * size * 1.35 + size * 0.75])
        };
        out.push(FrameAttrHit { key, lo, hi });
    };
    for dg in &f.dxf_groups {
        if !dg.scope.matches(sheet.doc_type) {
            continue;
        }
        let nat = dg.natural_size();
        let sx = if nat[0] > 1e-4 { dg.w / nat[0] } else { 1.0 };
        let sy = if nat[1] > 1e-4 { dg.h / nat[1] } else { 1.0 };
        for t in &dg.texts {
            push_text(t, dg.x, dg.y, sx, sy);
        }
    }
    for t in &f.texts {
        push_text(t, 0.0, 0.0, 1.0, 1.0);
    }
    out
}

/// Fill a title-block placeholder text from the project and sheet.
/// What a free text shows: translated, and with placeholders filled in (G93 Attribute Text):
/// `{dev}`, `{function}`, `{article}`, `{description}` and `{dattr:Name}` of the text's owner
/// device (its own attribute, else its component's), then the sheet and project placeholders
/// of title blocks (`{attr:Name}`, `{sattr:Name}`, `{sheet}`, `{page}` …). A text without `{`
/// is only translated.
pub fn free_text_string(p: &Project, t: &FreeText) -> String {
    if let Some(f) = t.field.and_then(|f| p.fields.get(&f)) {
        return p.field_part_string(f, t.field_part);
    }
    let s = p.tr(&t.text);
    if !s.contains('{') {
        return s;
    }
    let dev = t.owner.and_then(|id| p.devices.get(&id));
    let comp = dev.and_then(|d| p.device_comp(d));
    let mut out = String::new();
    let mut rest = s.as_str();
    while let Some(i) = rest.find('{') {
        out += &rest[..i];
        let Some(j) = rest[i..].find('}') else {
            out += &rest[i..];
            rest = "";
            break;
        };
        let key = &rest[i + 1..i + j];
        let v: Option<String> = match key {
            "dev" => Some(dev.map(|d| p.designation(d)).unwrap_or_default()),
            "function" => Some(dev.map(|d| p.tr(&d.function)).unwrap_or_default()),
            "article" => Some(comp.map(|c| c.part_number.clone()).unwrap_or_default()),
            "description" => Some(comp.map(|c| p.tr(&c.description)).unwrap_or_default()),
            k if k.starts_with("dattr:") => {
                let name = &k[6..];
                Some(p.tr(&dev.and_then(|d| d.attributes.get(name)).or_else(|| comp.and_then(|c| c.attributes.get(name))).cloned().unwrap_or_default()))
            }
            _ => None,
        };
        match v {
            Some(v) => out += &v,
            None => out += &rest[i..i + j + 1],
        }
        rest = &rest[i + j + 1..];
    }
    out += rest;
    match p.sheet(t.sheet) {
        Some(sheet) => expand_frame_text(p, sheet, &out),
        None => out,
    }
}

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
            // G58: per document ("3+", last "5-") when the project counts sheets so
            "page" if p.settings.doc_paging => {
                let (i, _, c) = p.document_page(sheet.id);
                format!("{i}{c}")
            }
            "pages" if p.settings.doc_paging => p.document_page(sheet.id).1.to_string(),
            "page" | "projpage" => (p.sheet_index(sheet.id) + 1).to_string(),
            "pages" | "projpages" => p.sheets.len().to_string(),
            "docpage" => p.document_page(sheet.id).0.to_string(),
            "docpages" => p.document_page(sheet.id).1.to_string(),
            "cont" => p.document_page(sheet.id).2.to_string(),
            "kind" => sheet.kind_of_document(),
            "document" => sheet.document_no(),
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
            // the newest release documented on this sheet (a modification release that did not
            // touch it leaves it at its earlier index), else its own issue
            "revision" => p.sheet_history(sheet).first().map(|r| r[0].clone()).unwrap_or_else(|| sheet.issue.clone()),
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
            if let Some(img) = p.logos.get(key).filter(|i| i.width > 0 && i.height > 0) {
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
        // the field's +LOC, =HLA and name are free texts of their own (`FreeText::field`)
    }
}

/// The colour a free text is drawn in: its own, else ink; a field's name text without a colour
/// of its own takes the field's green, or black when the field has an outline colour (as E³).
pub fn free_text_color(p: &Project, t: &FreeText) -> Rgb {
    if let Some(c) = t.style.color {
        return c;
    }
    match t.field.and_then(|f| p.fields.get(&f)) {
        Some(f) if f.color.is_none() => FIELD_INK,
        _ => INK,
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
            draw_bom(p, sheet, quantity, rows, pages, pen);
        }
        ReportData::Terminals { pages } => draw_terminal_page(p, sheet, pages, pen),
        ReportData::Table { title, header, rows } => draw_table(p, sheet, title, header, rows, pen),
    }
}

/// Table of contents: page | description | index modification (one column per release).
fn draw_contents(p: &Project, sheet: &Sheet, heads: &[String], releases: bool, rows: &[crate::listpages::ContentsRow], pen: &mut dyn Pen) {
    // M24: on paper narrower than A3 the table ends inside the frame
    let right = p.sheet_frame(sheet.id).frame_hi()[0] - 4.0;
    let (x0, x_desc, x_idx, x1) = (25.9, 46.0, 166.0f32.min(right - 60.0), 326.0f32.min(right));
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

// Shared report palette: lines and text only, no fills, bands or zebra rows, so a monochrome
// print shows no black or grey bands.
const RPT_DARK: Rgb = [32, 36, 42];
const RPT_LINE: Rgb = [188, 194, 202];
const RPT_VLINE: Rgb = [210, 215, 222];
const RPT_MUTED: Rgb = [92, 98, 108];
const RPT_JUMPER: Rgb = [196, 44, 32];
const RPT_PE_G: Rgb = [0, 148, 68];
const RPT_PE_Y: Rgb = [232, 196, 20];

/// Split `"(3) -K1,-K2"` into `("3", "-K1, -K2")` for crisp tabular BOM columns.
fn parse_qty_desig(s: &str) -> (String, String) {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix('(') {
        if let Some((q, tail)) = rest.split_once(')') {
            let clean = tail.trim().replace(',', ", ");
            return (q.trim().to_string(), clean);
        }
    }
    (String::new(), t.to_string())
}

/// Wrap text cleanly onto at most two lines to fit `max_w` mm at font height `h`.
fn wrap_two_lines(s: &str, max_w: f32, h: f32) -> Vec<String> {
    let s = s.trim();
    if s.is_empty() {
        return vec![];
    }
    let max_chars = ((max_w / (h * 0.56)).floor() as usize).max(3);
    if s.chars().count() <= max_chars {
        return vec![s.to_string()];
    }
    // Prefer breaking at a comma or space near `max_chars`
    let chars: Vec<char> = s.chars().collect();
    let split = (1..=max_chars.min(chars.len()))
        .rev()
        .find(|&i| chars[i - 1] == ',' || chars[i - 1] == ' ' || chars[i - 1] == '/')
        .unwrap_or(max_chars.min(chars.len()));
    let line1: String = chars[..split].iter().collect::<String>().trim().to_string();
    let rest: String = chars[split..].iter().collect::<String>().trim().to_string();
    if rest.is_empty() {
        vec![line1]
    } else {
        vec![line1, fit(&rest, max_w, h)]
    }
}

/// Draw 1 or 2 stacked lines vertically centred in `[y_top, y_bot]`.
fn draw_cell_lines(
    pen: &mut dyn Pen,
    x: f32,
    y_top: f32,
    y_bot: f32,
    max_w: f32,
    h: f32,
    text: &str,
    align: Align,
    color: Rgb,
    mono: bool,
    bold: bool,
) {
    let lines = wrap_two_lines(text, max_w, h);
    if lines.is_empty() {
        return;
    }
    let ym = (y_top + y_bot) * 0.5;
    if lines.len() == 1 {
        if bold {
            pen.text_bold([x, ym], h, &lines[0], align, false, color);
        } else {
            pen.text([x, ym], h, &lines[0], align, false, color, mono);
        }
    } else {
        let off = (h * 0.66).min((y_bot - y_top) * 0.25);
        for (idx, line) in lines.iter().enumerate() {
            let y = if idx == 0 { ym - off } else { ym + off };
            if bold {
                pen.text_bold([x, y], h, line, align, false, color);
            } else {
                pen.text([x, y], h, line, align, false, color, mono);
            }
        }
    }
}

/// Bill of Material (Parts List): redesigned modern engineering layout with top summary banner,
/// crisp tabular hierarchy, 2-line wrapping, zebra striping, and page/project totals footer.
fn draw_bom(
    p: &Project,
    sheet: &Sheet,
    qty: &str,
    all_rows: &[Vec<String>],
    pages: &[crate::listpages::BomPage],
    pen: &mut dyn Pen,
) {
    let sf = p.sheet_frame(sheet.id);
    let lo = sf.area_lo();
    let hi = sf.frame_hi();
    let margin = 4.5;
    let x0 = lo[0] + margin;
    let x1 = hi[0] - margin;
    let y0 = lo[1] + margin;
    let y1 = sf.title_y() - margin;
    let w = (x1 - x0).max(40.0);

    let page_idx = sheet.report_page as usize;
    let total_pages = pages.len().max(1);
    let cur_page = pages.get(page_idx);
    let page_start = cur_page.map(|pg| pg.start).unwrap_or(0);
    let page_rows = cur_page
        .and_then(|pg| all_rows.get(pg.start..(pg.start + pg.len).min(all_rows.len())))
        .unwrap_or(&[]);
    let page_hla = cur_page.map(|pg| pg.hla.as_str()).unwrap_or("");
    let template = p.settings.bom_layout == BomLayout::Template;

    // Count items & total component pieces across page and full BOM
    let count_rows = |slice: &[Vec<String>]| -> (usize, usize) {
        let mut items = 0usize;
        let mut pcs = 0usize;
        for r in slice {
            if r.len() == 2 && r[0] == "#" {
                continue;
            }
            items += 1;
            let q = if template {
                r.get(1).and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(1)
            } else {
                parse_qty_desig(r.first().map(|s| s.as_str()).unwrap_or("")).0.parse::<usize>().unwrap_or(1)
            };
            pcs += q;
        }
        (items, pcs)
    };
    let (page_items, page_pcs) = count_rows(page_rows);
    let (tot_items, tot_pcs) = count_rows(all_rows);

    // ── 1. Top Title Strip (Clean Neutral Engineering Header) ──
    let ban_h = 13.0;
    let ban_y1 = y0 + ban_h;
    pen.rect([x0, y0], [x1, ban_y1], 0.30, RPT_DARK, None);

    pen.text_bold([x0 + 4.0, y0 + 3.6], 1.9, "BILL OF MATERIALS", Align::Left, false, RPT_MUTED);
    let heading = if page_hla.is_empty() {
        format!("PARTS LIST  —  {}", p.tr(&p.name))
    } else {
        format!("PARTS LIST  —  {}{}", p.settings.sep_hla, page_hla)
    };
    pen.text_bold([x0 + 4.0, y0 + 8.6], 3.9, &fit(&heading, w * 0.56, 3.9), Align::Left, false, RPT_DARK);

    // Right-side summary metrics inside title strip
    let metrics = format!(
        "BUILD QTY: {} SET(S)  |  ITEMS: {}  |  TOTAL PCS: {}  |  PAGE {} / {}",
        qty, tot_items, tot_pcs, page_idx + 1, total_pages
    );
    pen.text([x1 - 4.0, y0 + 6.6], 2.3, &fit(&metrics, w * 0.42, 2.3), Align::Right, false, RPT_DARK, true);

    // ── 2. Table Geometry ──
    let top = ban_y1 + 2.5;
    let hdr_h = 7.5;
    let ftr_h = 8.5;
    let rh = crate::listpages::BOM_ROW_H;
    let per = (((y1 - ftr_h - (top + hdr_h)) / rh).floor() as usize).max(1);
    let body_top = top + hdr_h;
    let body_bot = body_top + rh * per as f32;
    let ftr_bot = body_bot + ftr_h;

    let (fracs, heads): (Vec<f32>, Vec<&str>) = if template {
        (
            vec![0.05, 0.06, 0.16, 0.34, 0.15, 0.24],
            vec!["Pos", "Qty", "Article Number", "Description", "Manufacturer", "Device designation"],
        )
    } else {
        (
            vec![0.045, 0.055, 0.15, 0.13, 0.31, 0.20, 0.11],
            vec!["POS", "QTY", "ARTICLE NO.", "MANUFACTURER", "DESCRIPTION", "DESIGNATION", "AREA"],
        )
    };
    let mut xs = Vec::with_capacity(fracs.len() + 1);
    let mut acc = x0;
    xs.push(acc);
    for f in &fracs {
        acc += w * f;
        xs.push(acc);
    }
    *xs.last_mut().unwrap() = x1;

    // Header band
    pen.rect([x0, top], [x1, body_top], 0.25, RPT_DARK, None);
    for (i, h) in heads.iter().enumerate() {
        let align = if i <= 1 { Align::Center } else { Align::Left };
        let tx = if i <= 1 { (xs[i] + xs[i + 1]) * 0.5 } else { xs[i] + 2.0 };
        pen.text_bold([tx, top + hdr_h * 0.5], 2.3, h, align, false, RPT_DARK);
    }
    pen.line([x0, body_top], [x1, body_top], 0.35, RPT_DARK);

    // Compute starting serial position for PerLocation mode across pages
    let mut pos_num = all_rows
        .iter()
        .take(page_start)
        .filter(|r| !(r.len() == 2 && r[0] == "#"))
        .count();

    // Body rows
    for r in 0..per {
        let ry0 = body_top + rh * r as f32;
        let ry1 = ry0 + rh;
        let row_opt = page_rows.get(r);
        let is_group = row_opt.map(|row| row.len() == 2 && row[0] == "#").unwrap_or(false);

        pen.line([x0, ry1], [x1, ry1], if is_group { 0.24 } else { 0.12 }, if is_group { RPT_DARK } else { RPT_LINE });

        let Some(row) = row_opt else { continue };
        if is_group {
            pen.text_bold([x0 + 3.0, (ry0 + ry1) * 0.5], 2.6, &row[1], Align::Left, false, RPT_DARK);
            continue;
        }
        pos_num += 1;
        let th = 2.4;
        if template {
            // [pos, qty, article, description, manufacturer, devices]
            let pos = row.first().map(|s| s.as_str()).unwrap_or("");
            let q = row.get(1).map(|s| s.as_str()).unwrap_or("");
            let art = row.get(2).map(|s| s.as_str()).unwrap_or("");
            let desc = row.get(3).map(|s| s.as_str()).unwrap_or("");
            let mfr = row.get(4).map(|s| s.as_str()).unwrap_or("");
            let devs = row.get(5).map(|s| s.as_str()).unwrap_or("");
            pen.text([(xs[0] + xs[1]) * 0.5, (ry0 + ry1) * 0.5], 2.3, pos, Align::Center, false, RPT_MUTED, true);
            pen.text_bold([(xs[1] + xs[2]) * 0.5, (ry0 + ry1) * 0.5], 2.5, q, Align::Center, false, RPT_DARK);
            draw_cell_lines(pen, xs[2] + 2.0, ry0, ry1, xs[3] - xs[2] - 4.0, th, art, Align::Left, INK, true, true);
            draw_cell_lines(pen, xs[3] + 2.0, ry0, ry1, xs[4] - xs[3] - 4.0, th, desc, Align::Left, INK, false, false);
            draw_cell_lines(pen, xs[4] + 2.0, ry0, ry1, xs[5] - xs[4] - 4.0, th, mfr, Align::Left, RPT_MUTED, false, false);
            draw_cell_lines(pen, xs[5] + 2.0, ry0, ry1, xs[6] - xs[5] - 4.0, 2.2, devs, Align::Left, INK, true, false);
        } else {
            // [qty_desig, loc, article, manufacturer, description, hla]
            let (q, desig) = parse_qty_desig(row.first().map(|s| s.as_str()).unwrap_or(""));
            let loc = row.get(1).map(|s| s.as_str()).unwrap_or("");
            let art = row.get(2).map(|s| s.as_str()).unwrap_or("");
            let mfr = row.get(3).map(|s| s.as_str()).unwrap_or("");
            let desc = row.get(4).map(|s| s.as_str()).unwrap_or("");
            let hla = row.get(5).map(|s| s.as_str()).unwrap_or("");
            let area = match (hla.is_empty(), loc.is_empty()) {
                (false, false) => format!("{hla} {loc}"),
                (false, true) => hla.to_string(),
                (true, false) => loc.to_string(),
                (true, true) => "—".to_string(),
            };
            pen.text([(xs[0] + xs[1]) * 0.5, (ry0 + ry1) * 0.5], 2.3, &format!("{pos_num:02}"), Align::Center, false, RPT_MUTED, true);
            pen.text_bold([(xs[1] + xs[2]) * 0.5, (ry0 + ry1) * 0.5], 2.5, if q.is_empty() { "1" } else { &q }, Align::Center, false, RPT_DARK);
            draw_cell_lines(pen, xs[2] + 2.0, ry0, ry1, xs[3] - xs[2] - 4.0, th, art, Align::Left, INK, true, true);
            draw_cell_lines(pen, xs[3] + 2.0, ry0, ry1, xs[4] - xs[3] - 4.0, th, mfr, Align::Left, RPT_MUTED, false, false);
            draw_cell_lines(pen, xs[4] + 2.0, ry0, ry1, xs[5] - xs[4] - 4.0, th, desc, Align::Left, INK, false, false);
            draw_cell_lines(pen, xs[5] + 2.0, ry0, ry1, xs[6] - xs[5] - 4.0, 2.2, &desig, Align::Left, INK, true, false);
            draw_cell_lines(pen, xs[6] + 2.0, ry0, ry1, xs[7] - xs[6] - 4.0, 2.2, &area, Align::Left, RPT_MUTED, true, false);
        }
    }

    // Subtle vertical column separators (skip over group headers)
    for &x in xs.iter().skip(1).take(xs.len().saturating_sub(2)) {
        pen.line([x, top], [x, body_top], 0.16, RPT_LINE);
        for r in 0..per {
            let is_group = page_rows.get(r).map(|row| row.len() == 2 && row[0] == "#").unwrap_or(false);
            if !is_group {
                let ry0 = body_top + rh * r as f32;
                pen.line([x, ry0], [x, ry0 + rh], 0.10, RPT_VLINE);
            }
        }
    }

    // ── 3. Summary Footer Bar ──
    pen.rect([x0, body_bot], [x1, ftr_bot], 0.25, RPT_DARK, None);
    pen.line([x0, body_bot], [x1, body_bot], 0.3, RPT_DARK);
    let fy = (body_bot + ftr_bot) * 0.5;
    pen.text(
        [x0 + 3.0, fy],
        2.1,
        &format!("Quantities listed per single assembly (Build Qty: {qty} set). Verify part variants before procurement."),
        Align::Left,
        false,
        RPT_MUTED,
        false,
    );
    let ftr_right = format!(
        "PAGE SUBTOTAL: {} PCS ({} ITEMS)  |  PROJECT TOTAL: {} PCS ({} ITEMS)",
        page_pcs, page_items, tot_pcs, tot_items
    );
    pen.text_bold([x1 - 4.0, fy], 2.0, &fit(&ftr_right, w * 0.48, 2.0), Align::Right, false, RPT_DARK);

    // Outer table frame
    pen.rect([x0, top], [x1, ftr_bot], 0.35, RPT_DARK, None);
}

/// Terminal Plan: redesigned modern vertical layout with TWO side-by-side tables (20 rows each =
/// 40 terminals per page), symmetric Internal (Panel) ↔ Terminal ↔ External (Field) columns,
/// ferrule numbers on both sides, vertical jumper bars, cable/hardware summary footer.
fn draw_terminal_page(p: &Project, sheet: &Sheet, pages: &[crate::listpages::TermPage], pen: &mut dyn Pen) {
    let Some(tp) = pages.get(sheet.report_page as usize) else { return };
    let sf = p.sheet_frame(sheet.id);
    let lo = sf.area_lo();
    let hi = sf.frame_hi();
    let margin = 4.0;
    let x0 = lo[0] + margin;
    let x1 = hi[0] - margin;
    let y0 = lo[1] + margin;
    let y1 = sf.title_y() - margin;
    let w = (x1 - x0).max(60.0);

    let half_rows = crate::listpages::TERMS_PER_HALF;
    let n_bridged = tp.cols.iter().filter(|c| c.jumper_next).count();
    let n_spare = tp.cols.iter().filter(|c| c.internal.is_empty() && c.external.is_empty()).count();

    // ── 1. Top Strip Header (Clean Neutral Engineering Title Bar) ──
    let ban_h = 13.0;
    let ban_y1 = y0 + ban_h;
    pen.rect([x0, y0], [x1, ban_y1], 0.30, RPT_DARK, None);

    pen.text_bold([x0 + 4.0, y0 + 3.4], 1.9, "TERMINAL PLAN  —  INTERNAL / EXTERNAL WIRING & FERRULES", Align::Left, false, RPT_MUTED);
    let mut strip_title = format!("STRIP  {}", tp.strip);
    if !tp.strip_desc.is_empty() {
        strip_title.push_str(&format!("   —   {}", tp.strip_desc));
    }
    pen.text_bold([x0 + 4.0, y0 + 8.5], 3.9, &fit(&strip_title, w * 0.62, 3.9), Align::Left, false, RPT_DARK);

    let total_t = if tp.page_of[2] > 0 { tp.page_of[2] as usize } else { tp.cols.len() };
    let page_no = tp.page_of[0].max(1);
    let page_cnt = tp.page_of[1].max(1);
    let stats = format!(
        "TERMINALS: {}  |  BRIDGES: {}  |  SPARE: {}  |  PAGE {} / {}",
        total_t, n_bridged, n_spare, page_no, page_cnt
    );
    pen.text([x1 - 4.0, y0 + 6.6], 2.25, &fit(&stats, w * 0.36, 2.25), Align::Right, false, RPT_DARK, true);

    // ── 2. Two Vertical Tables Side by Side ──
    let ftr_h = 11.5;
    let tbl_y0 = ban_y1 + 2.2;
    let tbl_y1 = y1 - ftr_h - 2.0;
    let gap = 4.5;
    let tw = (w - gap) * 0.5;
    let tier1_h = 4.6;
    let tier2_h = 5.2;
    let hdr_h = tier1_h + tier2_h;
    let body_h = (tbl_y1 - tbl_y0 - hdr_h).max(20.0);
    let rh = body_h / half_rows as f32;

    // 11 symmetric columns (41% Internal | 18% Terminal Center | 41% External)
    let fracs = [0.08, 0.16, 0.08, 0.09, 0.045, 0.065, 0.07, 0.09, 0.09, 0.15, 0.08];
    let heads = ["REF", "TARGET (INT)", "WIRE/SPEC", "FERRULE", "JMP", "TERM", "SIGNAL", "FERRULE", "WIRE/CABLE", "TARGET (EXT)", "FUNCTION"];

    for half in 0..2usize {
        let tx0 = x0 + half as f32 * (tw + gap);
        let tx1 = tx0 + tw;
        let mut xs = Vec::with_capacity(fracs.len() + 1);
        let mut acc = tx0;
        xs.push(acc);
        for f in &fracs {
            acc += tw * f;
            xs.push(acc);
        }
        *xs.last_mut().unwrap() = tx1;

        let body_y0 = tbl_y0 + hdr_h;

        // Tier 1: Group Banner (INTERNAL | TERMINAL | EXTERNAL) — clean neutral engineering bands
        pen.rect([xs[0], tbl_y0], [xs[4], tbl_y0 + tier1_h], 0.18, RPT_DARK, None);
        pen.text_bold([(xs[0] + xs[4]) * 0.5, tbl_y0 + tier1_h * 0.5], 2.0, "INTERNAL (PANEL SIDE)", Align::Center, false, RPT_DARK);

        pen.rect([xs[4], tbl_y0], [xs[7], tbl_y0 + tier1_h], 0.18, RPT_DARK, None);
        pen.text_bold([(xs[4] + xs[7]) * 0.5, tbl_y0 + tier1_h * 0.5], 2.0, "TERMINAL", Align::Center, false, RPT_DARK);

        pen.rect([xs[7], tbl_y0], [xs[11], tbl_y0 + tier1_h], 0.18, RPT_DARK, None);
        pen.text_bold([(xs[7] + xs[11]) * 0.5, tbl_y0 + tier1_h * 0.5], 2.0, "EXTERNAL (FIELD SIDE)", Align::Center, false, RPT_DARK);

        // Tier 2: Column Headers
        pen.rect([tx0, tbl_y0 + tier1_h], [tx1, body_y0], 0.18, RPT_DARK, None);
        let h_cy = tbl_y0 + tier1_h + tier2_h * 0.5;
        let hdr_th = (1.75 * (tw / 185.0).clamp(0.76, 1.05)).clamp(1.35, 1.85);
        for (ci, h) in heads.iter().enumerate() {
            let cx = (xs[ci] + xs[ci + 1]) * 0.5;
            pen.text_bold([cx, h_cy], hdr_th, &fit(h, xs[ci + 1] - xs[ci] - 0.8, hdr_th), Align::Center, false, RPT_DARK);
        }
        pen.line([tx0, body_y0], [tx1, body_y0], 0.35, RPT_DARK);

        // Rows for this half (0..20 or 20..40)
        for r in 0..half_rows {
            let global_i = half * half_rows + r;
            let ry0 = body_y0 + rh * r as f32;
            let ry1 = ry0 + rh;
            let ym = (ry0 + ry1) * 0.5;


            if let Some(t) = tp.cols.get(global_i) {
                let th = (rh * 0.23).clamp(1.55, 2.05);
                let th_sm = (th * 0.90).clamp(1.45, 1.85);

                // PE / Earth terminal green-yellow accent stripe on left edge of Term cell
                let is_pe = t.number.eq_ignore_ascii_case("PE")
                    || t.signal.eq_ignore_ascii_case("PE")
                    || t.number.eq_ignore_ascii_case("GND")
                    || t.signal.eq_ignore_ascii_case("GND");
                if is_pe {
                    pen.rect([xs[5], ry0], [xs[5] + 1.0, ym], 0.0, RPT_PE_G, Some(RPT_PE_G));
                    pen.rect([xs[5], ym], [xs[5] + 1.0, ry1], 0.0, RPT_PE_Y, Some(RPT_PE_Y));
                }

                // Col 0: Ref (/sheet.zone)
                if !t.placement.is_empty() {
                    // the terminal's place: a link to it, on screen and in the PDF
                    pen.text([(xs[0] + xs[1]) * 0.5, ym], th_sm, &fit(&t.placement, xs[1] - xs[0] - 1.2, th_sm), Align::Center, false, REF_INK, true);
                }
                // Col 1: Internal target(s)
                if !t.internal.is_empty() {
                    let s = t.internal.join(", ");
                    draw_cell_lines(pen, xs[1] + 1.2, ry0, ry1, xs[2] - xs[1] - 2.4, th, &s, Align::Left, INK, true, false);
                }
                // Col 2: Internal wire spec / cable core
                let int_wire = if !t.int_cores.is_empty() {
                    t.int_cores
                        .iter()
                        .filter_map(|(k, core)| tp.int_cables.get(*k).map(|(cn, _)| format!("{cn}:{core}")))
                        .collect::<Vec<_>>()
                        .join(", ")
                } else {
                    t.int_spec.clone()
                };
                if !int_wire.is_empty() {
                    draw_cell_lines(pen, (xs[2] + xs[3]) * 0.5, ry0, ry1, xs[3] - xs[2] - 1.2, th_sm, &int_wire, Align::Center, RPT_MUTED, true, false);
                }
                // Col 3: Internal Ferrule No.
                let int_ferr = if !t.int_ferrules.is_empty() {
                    t.int_ferrules.join(" / ")
                } else if !t.internal.is_empty() && !t.potential.is_empty() && !t.potential.starts_with('#') {
                    t.potential.clone()
                } else {
                    String::new()
                };
                if !int_ferr.is_empty() {
                    draw_cell_lines(pen, (xs[3] + xs[4]) * 0.5, ry0, ry1, xs[4] - xs[3] - 1.4, th, &int_ferr, Align::Center, NUM_INK, true, true);
                }

                // Col 4: Vertical Jumper / Bridge graphic
                let jx = (xs[4] + xs[5]) * 0.5;
                let prev_jumped = global_i > 0 && tp.cols.get(global_i - 1).map(|c| c.jumper_next).unwrap_or(false);
                if prev_jumped || t.jumper_next {
                    pen.circle([jx, ym], 0.85, 0.2, RPT_JUMPER, Some(RPT_JUMPER));
                }
                if t.jumper_next {
                    if r + 1 < half_rows {
                        pen.line([jx, ym], [jx, ym + rh], 0.55, RPT_JUMPER);
                    } else {
                        // Bridge continues to top of right table
                        pen.line([jx, ym], [jx, ry1 - 0.8], 0.45, RPT_JUMPER);
                        pen.text_bold([jx + 2.0, ry1 - 1.5], 1.5, "→", Align::Center, false, RPT_JUMPER);
                    }
                }
                if prev_jumped && r == 0 && half == 1 {
                    pen.line([jx, ry0 + 0.8], [jx, ym], 0.45, RPT_JUMPER);
                }

                // Col 5: Terminal Number (bold focal point)
                pen.text_bold([(xs[5] + xs[6]) * 0.5, ym], (th * 1.15).min(2.4), &fit(&t.number, xs[6] - xs[5] - 1.4, 2.2), Align::Center, false, RPT_DARK);

                // Col 6: Signal / Potential (only fall back to legacy `potential` when no ferrules are populated)
                let sig = if !t.signal.is_empty() {
                    t.signal.as_str()
                } else if t.int_ferrules.is_empty() && t.ext_ferrules.is_empty() && !t.potential.starts_with('#') {
                    t.potential.as_str()
                } else {
                    ""
                };
                if !sig.is_empty() {
                    draw_cell_lines(pen, (xs[6] + xs[7]) * 0.5, ry0, ry1, xs[7] - xs[6] - 1.2, th_sm, sig, Align::Center, SIG_INK, true, false);
                } else {
                    pen.text([(xs[6] + xs[7]) * 0.5, ym], th_sm, "—", Align::Center, false, RPT_LINE, false);
                }

                // Col 7: External Ferrule No.
                let ext_ferr = if !t.ext_ferrules.is_empty() {
                    t.ext_ferrules.join(" / ")
                } else if !t.external.is_empty() && !t.potential.is_empty() && !t.potential.starts_with('#') {
                    t.potential.clone()
                } else {
                    String::new()
                };
                if !ext_ferr.is_empty() {
                    draw_cell_lines(pen, (xs[7] + xs[8]) * 0.5, ry0, ry1, xs[8] - xs[7] - 1.4, th, &ext_ferr, Align::Center, NUM_INK, true, true);
                }

                // Col 8: External Wire Spec / Field Cable & Core
                let ext_wire = if !t.ext_cores.is_empty() {
                    t.ext_cores
                        .iter()
                        .filter_map(|(k, core)| tp.ext_cables.get(*k).map(|(cn, _)| format!("{cn}:{core}")))
                        .collect::<Vec<_>>()
                        .join(", ")
                } else {
                    t.ext_spec.clone()
                };
                if !ext_wire.is_empty() {
                    draw_cell_lines(pen, (xs[8] + xs[9]) * 0.5, ry0, ry1, xs[9] - xs[8] - 1.2, th_sm, &ext_wire, Align::Center, RPT_MUTED, true, false);
                }

                // Col 9: External target(s)
                if !t.external.is_empty() {
                    let s = t.external.join(", ");
                    draw_cell_lines(pen, xs[9] + 1.2, ry0, ry1, xs[10] - xs[9] - 2.4, th, &s, Align::Left, INK, true, false);
                }

                // Col 10: Circuit / Terminal Function
                if !t.function.is_empty() {
                    draw_cell_lines(pen, xs[10] + 1.2, ry0, ry1, xs[11] - xs[10] - 2.0, th_sm, &t.function, Align::Left, RPT_MUTED, false, false);
                }
            } else {
                // Spare / unused form slot marker
                pen.text([(xs[5] + xs[6]) * 0.5, ym], 1.6, "·", Align::Center, false, RPT_LINE, false);
            }

            pen.line([tx0, ry1], [tx1, ry1], 0.12, RPT_LINE);
        }

        // Vertical dividers: strong lines flanking the Terminal Center spine, subtle hairlines elsewhere
        for ci in 1..xs.len() - 1 {
            let is_spine = ci == 4 || ci == 7;
            pen.line(
                [xs[ci], if is_spine { tbl_y0 } else { tbl_y0 + tier1_h }],
                [xs[ci], tbl_y1],
                if is_spine { 0.30 } else { 0.11 },
                if is_spine { RPT_DARK } else { RPT_VLINE },
            );
        }
        // Outer table frame
        pen.rect([tx0, tbl_y0], [tx1, tbl_y1], 0.35, RPT_DARK, None);
    }

    // ── 3. Bottom Hardware, Cables & Legend Footer ──
    let fy0 = tbl_y1 + 2.0;
    let fy1 = y1;
    let fmid = (fy0 + fy1) * 0.5;
    pen.rect([x0, fy0], [x1, fy1], 0.25, RPT_DARK, None);

    let x_cables = x0 + w * 0.38;
    let x_legend = x0 + w * 0.78;
    pen.line([x_cables, fy0], [x_cables, fy1], 0.18, RPT_LINE);
    pen.line([x_legend, fy0], [x_legend, fy1], 0.18, RPT_LINE);

    // Block A: Terminal Block Types / Hardware
    pen.text_bold([x0 + 2.5, fy0 + 3.0], 1.8, "TERMINAL BLOCK TYPES", Align::Left, false, RPT_DARK);
    let types_str = if tp.types.is_empty() { "—".to_string() } else { tp.types.join("   ·   ") };
    pen.text([x0 + 2.5, fy0 + 7.5], 2.0, &fit(&types_str, x_cables - x0 - 5.0, 2.0), Align::Left, false, INK, true);

    // Block B: Panel & Field Cables
    pen.text_bold([x_cables + 2.5, fy0 + 3.0], 1.8, "CONNECTED CABLES", Align::Left, false, RPT_DARK);
    let mut cab_parts = vec![];
    for (n, k) in &tp.int_cables {
        cab_parts.push(if k.is_empty() { format!("Int: {n}") } else { format!("Int: {n} ({k})") });
    }
    for (n, k) in &tp.ext_cables {
        cab_parts.push(if k.is_empty() { format!("Field: {n}") } else { format!("Field: {n} ({k})") });
    }
    let cab_str = if cab_parts.is_empty() { "Individual panel / field conductors".to_string() } else { cab_parts.join("   ·   ") };
    pen.text([x_cables + 2.5, fy0 + 7.5], 2.0, &fit(&cab_str, x_legend - x_cables - 5.0, 2.0), Align::Left, false, INK, true);

    // Block C: Visual Legend
    pen.text_bold([x_legend + 2.5, fy0 + 3.0], 1.8, "LEGEND", Align::Left, false, RPT_DARK);
    let leg_w = (x1 - x_legend).max(30.0);
    let leg_th = (1.8 * (leg_w / 80.0).clamp(0.75, 1.0)).clamp(1.4, 1.8);
    let ly = fmid + 1.8;
    let l1 = x_legend + 3.0;
    pen.circle([l1, ly], 0.7, 0.2, RPT_JUMPER, Some(RPT_JUMPER));
    pen.line([l1, ly], [l1 + 4.0, ly], 0.48, RPT_JUMPER);
    pen.circle([l1 + 4.0, ly], 0.7, 0.2, RPT_JUMPER, Some(RPT_JUMPER));
    pen.text([l1 + 5.8, ly], leg_th, "Bridge", Align::Left, false, RPT_MUTED, false);

    let l2 = x_legend + leg_w * 0.34;
    pen.text_bold([l2, ly], leg_th, "W#", Align::Left, false, NUM_INK);
    pen.text([l2 + 4.8, ly], leg_th, "Ferrule", Align::Left, false, RPT_MUTED, false);

    let l3 = x_legend + leg_w * 0.66;
    pen.rect([l3, ly - 1.1], [l3 + 1.1, ly], 0.0, RPT_PE_G, Some(RPT_PE_G));
    pen.rect([l3, ly], [l3 + 1.1, ly + 1.1], 0.0, RPT_PE_Y, Some(RPT_PE_Y));
    pen.text([l3 + 2.4, ly], leg_th, "PE Earth", Align::Left, false, RPT_MUTED, false);
}

/// Other lists: a plain table.
fn draw_table(p: &Project, sheet: &Sheet, title: &str, header: &[String], rows: &[Vec<String>], pen: &mut dyn Pen) {
    // M24: the sheet's own frame (a list page can have another paper size)
    let fr = p.sheet_frame(sheet.id);
    let (lo, hi) = (fr.area_lo(), fr.frame_hi());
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
    // placed images (G47) and drawn shapes behind the drawing, in their stacking order (U21)
    let stack = p.layer_order(sheet_id);
    draw_layer(p, sheet, stack.iter().filter(|(l, _)| !l.front).map(|x| x.1), pen);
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
                let (bx0, bx1, by0, by1) = ([m[0] - 1.8, m[1] - 1.8], [m[0] + 1.8, m[1] - 1.8], [m[0] + 1.8, m[1] + 1.8], [m[0] - 1.8, m[1] + 1.8]);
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
        let lay = free_text_layout(t, &free_text_string(p, t));
        for (at, line) in &lay.lines {
            // M24: a vertical free text keeps its font, bold, italic and underline
            let align = if t.vertical { Align::Left } else { t.style.align };
            pen.text_styled(*at, t.h, line, align, t.vertical, free_text_color(p, t), &t.style);
        }
        set_text_width(before);
    }
    // images and shapes brought in front of the drawing (U21)
    draw_layer(p, sheet, stack.iter().filter(|(l, _)| l.front).map(|x| x.1), pen);
    // change marks of the last modification release: a revision cloud round the changed
    // objects with the index in a triangle at its corner (unless the project leaves clouds off
    // the schematics; the title block still shows the release)
    let marks = if p.settings.rev_clouds { p.change_marks.as_slice() } else { &[] };
    for m in marks.iter().filter(|m| m.sheet == sheet_id) {
        let (lo, hi) = m.cloud_box();
        let rect = [[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
        pen.poly(&crate::shapes::cloud(&rect, 0.3), true, 0.3, MARK_INK, None);
        let c = [lo[0] - 1.5, lo[1] - 1.5];
        let tri = [[c[0], c[1] - 2.6], [c[0] - 3.0, c[1] + 2.2], [c[0] + 3.0, c[1] + 2.2]];
        pen.poly(&tri, true, 0.3, MARK_INK, Some([255, 255, 255]));
        pen.text([c[0], c[1] + 0.6], 1.6, &m.index, Align::Center, false, MARK_INK, false);
    }
}

/// Placed images and drawn shapes, bottom first (U21).
fn draw_layer(p: &Project, sheet: &Sheet, items: impl Iterator<Item = LayerItem>, pen: &mut dyn Pen) {
    for it in items {
        match it {
            LayerItem::Image(id) => {
                let Some(im) = p.images.get(&id) else { continue };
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
            LayerItem::Shape(id) => {
                if let Some(sh) = p.shapes.get(&id) {
                    crate::shapes::draw(sh, pen, None);
                }
            }
        }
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
    /// a format the user gave this text on the sheet (font, emphasis, colour, letter width)
    pub style: Option<TextStyle>,
}

/// Line pitch of a stacked symbol text (a designation written as +LOC / =HLA / -NAME).
pub const STACK_PITCH: f32 = 1.2;

impl GateText {
    /// The text's lines with where each is drawn. A stacked text (lines split by `\n`) keeps
    /// its last line at `pos` and stacks the others above it, so the device name stays where
    /// the symbol puts it (for a text written upwards, "above" is to its left).
    pub fn lines(&self) -> Vec<([f32; 2], &str)> {
        let v: Vec<&str> = self.text.split('\n').collect();
        let n = v.len();
        let step = self.h * STACK_PITCH;
        v.into_iter()
            .enumerate()
            .map(|(k, l)| {
                let up = (n - 1 - k) as f32 * step;
                (if self.vertical { [self.pos[0] - up, self.pos[1]] } else { [self.pos[0], self.pos[1] - up] }, l)
            })
            .collect()
    }

    /// The text's box on the sheet (estimated from its length, as for free texts).
    pub fn bbox(&self) -> ([f32; 2], [f32; 2]) {
        let w = self.text.split('\n').map(|l| l.chars().count()).max().unwrap_or(0) as f32 * self.h * 0.6;
        let extra = self.text.matches('\n').count() as f32 * self.h * STACK_PITCH;
        if self.vertical {
            // M24: reads bottom→top, so the text runs up from its point (sheet y grows down)
            let y1 = match self.align {
                Align::Left => self.pos[1],
                Align::Center => self.pos[1] + w / 2.0,
                Align::Right => self.pos[1] + w,
            };
            return ([self.pos[0] - self.h * 0.6 - extra, y1 - w], [self.pos[0] + self.h * 0.6, y1]);
        }
        let x0 = match self.align {
            Align::Left => self.pos[0],
            Align::Center => self.pos[0] - w / 2.0,
            Align::Right => self.pos[0] - w,
        };
        ([x0, self.pos[1] - self.h * 0.6 - extra], [x0 + w, self.pos[1] + self.h * 0.6])
    }
    /// Texts the user can pick and move on their own (G2), as the device designation in the
    /// reference: not pin names or signal names, which belong to their connection points.
    pub fn movable(&self) -> bool {
        matches!(self.ttype, TextType::DeviceTag | TextType::Hla | TextType::Location | TextType::Function | TextType::ComponentCode | TextType::RefToMaster | TextType::RefToSlave | TextType::Fixed)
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
            // signal references keep their one-line name
            TextType::DeviceTag if comp.kind == CompKind::SignalRef => p.designation_drawn(dev, g.sheet, at),
            // the name only: its +LOC and =HLA are texts of their own, stacked above it (below)
            TextType::DeviceTag => d_name.clone(),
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
                if !gd.ref_slots.is_empty() {
                    gd.ref_slots.get(&(i as u32)).map(|&s| engine::slave_ref_for_gate(p, g, s)).unwrap_or_default()
                } else {
                    let r = slaves.get(slave_i).cloned().unwrap_or_default();
                    slave_i += 1;
                    r
                }
            }
            TextType::SheetRef => engine::signal_ref_targets(p, g),
            TextType::ContactMirror => String::new(),
        };
        // a designation whose name is hidden can still show its + and = lines
        if s.is_empty() && t.ttype != TextType::DeviceTag {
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
        let (align, vertical) = match g.text_turns.get(&(i as u32)) {
            Some(&al) => (al, !t.vertical),
            None => (align, t.vertical),
        };
        // E³ stacks a designation: +LOC, =HLA and -NAME one under the other. The location and
        // the assignment are texts of their own (slots `tag_part_slot`), each picked, moved,
        // edited and formatted alone; by default they stand above the name, where it was put
        // before the user moved anything.
        if t.ttype == TextType::DeviceTag && comp.kind != CompKind::SignalRef && !g.texts.contains_key(&(i as u32)) {
            let base = xform([t.x, t.y], g.rot, at);
            let step = t.h * STACK_PITCH;
            let mut up = 0.0;
            for (part, ttype, own) in [(TagPart::Hla, TextType::Hla, own_hla), (TagPart::Loc, TextType::Location, own_loc)] {
                let v = if ttype == TextType::Hla { &d_hla } else { &d_loc };
                if own || v.is_empty() {
                    continue;
                }
                up += step;
                let slot = tag_part_slot(i as u32, part);
                if g.hidden.contains(&slot) {
                    continue;
                }
                let mut ppos = if vertical { [base[0] - up, base[1]] } else { [base[0], base[1] - up] };
                if let Some(m) = g.text_moves.get(&slot) {
                    ppos = [ppos[0] + m[0], ppos[1] + m[1]];
                }
                let (ph, palign, pstyle) = with_fmt(g, slot, t.h, align);
                out.push(GateText { slot, ttype, pos: ppos, h: ph, text: v.clone(), align: palign, vertical, style: pstyle });
            }
        }
        if s.is_empty() {
            continue;
        }
        let (h, align, style) = with_fmt(g, i as u32, t.h, align);
        out.push(GateText { slot: i as u32, ttype: t.ttype, pos, h, text: s, align, vertical, style });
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
            let (h, align, style) = with_fmt(g, slot, h, align);
            out.push(GateText { slot, ttype: TextType::Fixed, pos, h, text: p.tr(&v), align, vertical: false, style });
        }
    }
    out
}

/// The two parts of a designation drawn as texts of their own next to the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagPart {
    Hla,
    Loc,
}

const TAG_HLA_BIT: u32 = 1 << 30;
const TAG_LOC_BIT: u32 = 1 << 31;

/// The text slot of the =HLA or +LOC line of the designation text in slot `tag`.
pub fn tag_part_slot(tag: u32, part: TagPart) -> u32 {
    tag | if part == TagPart::Hla { TAG_HLA_BIT } else { TAG_LOC_BIT }
}

/// The designation slot and part a text slot stands for, if it is such a line.
pub fn tag_part_of(slot: u32) -> Option<(u32, TagPart)> {
    if slot & TAG_LOC_BIT != 0 {
        Some((slot & !TAG_LOC_BIT, TagPart::Loc))
    } else if slot & TAG_HLA_BIT != 0 {
        Some((slot & !TAG_HLA_BIT, TagPart::Hla))
    } else {
        None
    }
}

/// A symbol text's height, alignment and style with the format the user gave it on the sheet.
fn with_fmt(g: &GateInst, slot: u32, h: f32, align: Align) -> (f32, Align, Option<TextStyle>) {
    match g.text_fmt.get(&slot) {
        Some(f) => (if f.h > 0.0 { f.h } else { h }, f.align.unwrap_or(align), Some(f.style)),
        None => (h, align, None),
    }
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
        match &t.style {
            Some(st) => {
                let before = if st.width_pct > 0 { set_text_width(st.width_pct as f32 / 100.0) } else { text_width() };
                for (at, line) in t.lines() {
                    pen.text_styled(at, t.h, line, t.align, t.vertical, st.color.unwrap_or(col), st);
                }
                set_text_width(before);
            }
            None => {
                for (at, line) in t.lines() {
                    pen.text(at, t.h, line, t.align, t.vertical, col, false);
                }
            }
        }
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
    /// PDF/A maps each used character to a real embedded face, avoiding standard unembedded fonts.
    pub pdf_a: bool,
    pub font_cids: std::collections::BTreeMap<&'static str, std::collections::BTreeMap<char, u16>>,
    pub font_chars: std::collections::BTreeMap<&'static str, Vec<char>>,
    /// embedded raster images drawn on this page: `(name_idx, width, height, rgb_bytes)` (G47)
    pub ximages: Vec<(usize, u32, u32, Vec<u8>)>,
    /// slant the next texts (italic free texts)
    pub italic: bool,
    /// font resource for the next texts instead of F1 / F2 (styled texts)
    pub face: Option<&'static str>,
}

/// Calibri faces F16..F19 (M24): Carlito, metric-compatible with Calibri and the face the
/// screen uses for it, embedded in both PDF kinds and only when a text uses it.
const CALIBRI_FONTS: [(&str, &str, &[u8]); 4] = [
    ("F16", "Carlito-Regular", include_bytes!("fonts/Carlito-Regular.ttf")),
    ("F17", "Carlito-Bold", include_bytes!("fonts/Carlito-Bold.ttf")),
    ("F18", "Carlito-Italic", include_bytes!("fonts/Carlito-Italic.ttf")),
    ("F19", "Carlito-BoldItalic", include_bytes!("fonts/Carlito-BoldItalic.ttf")),
];

fn calibri_font(face: &str) -> Option<(&'static str, &'static [u8])> {
    CALIBRI_FONTS.iter().find(|(f, _, _)| *f == face).map(|(f, _, ttf)| (*f, *ttf))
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

/// Embedded TrueType faces used for PDF/A: resource, internal PostScript name, font data.
/// F3 is a Symbol-font alias to F1; F4 is used only by the non-PDF/A Unicode path.
const PDF_A_FONTS: [(&str, &str, &[u8]); 12] = [
    ("F1", "OhmlineSans-Regular", include_bytes!("fonts/OhmlineSans-Regular.ttf")),
    ("F2", "OhmlineMono-Regular", include_bytes!("fonts/OhmlineMono-Regular.ttf")),
    ("F5", "OhmlineSans-Bold", include_bytes!("fonts/OhmlineSans-Bold.ttf")),
    ("F6", "OhmlineSans-Italic", include_bytes!("fonts/OhmlineSans-Italic.ttf")),
    ("F7", "OhmlineSans-BoldItalic", include_bytes!("fonts/OhmlineSans-BoldItalic.ttf")),
    ("F8", "OhmlineSerif-Regular", include_bytes!("fonts/OhmlineSerif-Regular.ttf")),
    ("F9", "OhmlineSerif-Bold", include_bytes!("fonts/OhmlineSerif-Bold.ttf")),
    ("F10", "OhmlineSerif-Italic", include_bytes!("fonts/OhmlineSerif-Italic.ttf")),
    ("F11", "OhmlineSerif-BoldItalic", include_bytes!("fonts/OhmlineSerif-BoldItalic.ttf")),
    ("F12", "OhmlineMono-Bold", include_bytes!("fonts/OhmlineMono-Bold.ttf")),
    ("F13", "OhmlineMono-Italic", include_bytes!("fonts/OhmlineMono-Italic.ttf")),
    ("F14", "OhmlineMono-BoldItalic", include_bytes!("fonts/OhmlineMono-BoldItalic.ttf")),
];

/// Unifont is a compact fixed-cell fallback for codepoints missing from the main text fonts.
/// It is kept zlib-compressed in the executable and inflated only when an export needs it.
fn unifont_font() -> &'static [u8] {
    static FONT: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        miniz_oxide::inflate::decompress_to_vec_zlib(include_bytes!("fonts/Unifont-15.0.01.ttf.zlib"))
            .expect("the bundled Unifont fallback font must decompress")
    })
}

/// The PDF font resource of a text face: Arial as Helvetica, Times New Roman as Times,
/// Courier New as Courier (embedded Ohmline faces in PDF/A), Calibri as embedded Carlito.
pub fn pdf_face(f: TextFont, bold: bool, italic: bool) -> &'static str {
    let i = match (bold, italic) {
        (false, false) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    };
    match f {
        TextFont::Sans => ["F1", "F5", "F6", "F7"][i],
        TextFont::Calibri => ["F16", "F17", "F18", "F19"][i],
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

    fn cid_for_face(&mut self, face: &'static str, ch: char) -> u16 {
        if let Some(&cid) = self.font_cids.get(face).and_then(|m| m.get(&ch)) {
            return cid;
        }
        let chars = self.font_chars.entry(face).or_default();
        let cid = (chars.len() + 1).min(65534) as u16;
        chars.push(ch);
        self.font_cids.entry(face).or_default().insert(ch, cid);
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

fn pdf_a_face(face: &str) -> &'static str {
    PDF_A_FONTS.iter().find(|(name, _, _)| *name == face).map(|(name, _, _)| *name).unwrap_or("F1")
}

fn pdf_a_font(face: &str) -> &'static [u8] {
    PDF_A_FONTS.iter().find(|(name, _, _)| *name == face).map(|(_, _, font)| *font).unwrap_or(PDF_A_FONTS[0].2)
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

    /// `Tj` operators for `s`, switching between the selected face and the embedded Unicode fallback.
    fn pdf_show(&mut self, s: &str, font: &str, size: f32) -> String {
        let embedded = calibri_font(font).or_else(|| self.pdf_a.then(|| (pdf_a_face(font), pdf_a_font(font))));
        if let Some((face, ttf)) = embedded {
            let mut active_face = face;
            let mut hex = String::new();
            let mut out = String::new();
            for ch in s.chars() {
                let target = if ttf_glyph_index(ttf, ch) == 0 { "F15" } else { face };
                if target != active_face {
                    if !hex.is_empty() {
                        out += &format!("<{hex}> Tj ");
                        hex.clear();
                    }
                    out += &format!("/{target} {size:.2} Tf ");
                    active_face = target;
                }
                let cid = self.cid_for_face(target, ch);
                hex.push_str(&format!("{cid:04X}"));
            }
            if !hex.is_empty() {
                out += &format!("<{hex}> Tj ");
            }
            return out;
        }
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
                    let mut active_face = "";
                    let mut hex = String::new();
                    for cid_hex in text.as_bytes().chunks_exact(4) {
                        let code = std::str::from_utf8(cid_hex).ok().and_then(|x| u16::from_str_radix(x, 16).ok()).unwrap_or(0);
                        let ch = code.checked_sub(1).and_then(|i| self.unicode_list.get(i as usize)).copied().unwrap_or('\u{FFFD}');
                        let target = if ttf_glyph_index(include_bytes!("fonts/OhmlineSans-Regular.ttf"), ch) == 0 { "F15" } else { "F4" };
                        if target != active_face {
                            if !hex.is_empty() {
                                out += &format!("<{hex}> Tj ");
                                hex.clear();
                            }
                            out += &format!("/{target} {size:.2} Tf ");
                            active_face = target;
                        }
                        if target == "F15" {
                            let cid = self.cid_for_face("F15", ch);
                            hex.push_str(&format!("{cid:04X}"));
                        } else {
                            hex.push_str(std::str::from_utf8(cid_hex).unwrap_or("0000"));
                        }
                    }
                    if !hex.is_empty() {
                        out += &format!("<{hex}> Tj ");
                    }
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
        let (ax, ay) = self.pt(a);
        let (bx, by) = self.pt(b);
        let op = match (w > 0.0, fill) {
            (true, Some(f)) => {
                self.stroke_cfg(w, c);
                self.fill_cfg(f);
                "B"
            }
            (false, Some(f)) => {
                self.fill_cfg(f);
                "f"
            }
            (true, None) => {
                self.stroke_cfg(w, c);
                "S"
            }
            (false, None) => return,
        };
        self.ops += &format!("{:.2} {:.2} {:.2} {:.2} re {op}\n", ax.min(bx), ay.min(by), (bx - ax).abs(), (by - ay).abs());
    }
    fn circle(&mut self, c: [f32; 2], r: f32, w: f32, col: Rgb, fill: Option<Rgb>) {
        // M24: no width is no outline, as on screen and in `rect`
        if w <= 0.0 && fill.is_none() {
            return;
        }
        if w > 0.0 {
            self.stroke_cfg(w, col);
        }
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
            self.ops += if w > 0.0 { "B\n" } else { "f\n" };
        } else {
            self.ops += "S\n";
        }
    }
    fn poly(&mut self, pts: &[[f32; 2]], closed: bool, w: f32, c: Rgb, fill: Option<Rgb>) {
        if pts.len() < 2 || (w <= 0.0 && fill.is_none()) {
            return;
        }
        if w > 0.0 {
            self.stroke_cfg(w, c);
        }
        let (x0, y0) = self.pt(pts[0]);
        self.ops += &format!("{x0:.2} {y0:.2} m ");
        for p in &pts[1..] {
            let (x, y) = self.pt(*p);
            self.ops += &format!("{x:.2} {y:.2} l ");
        }
        if let Some(f) = fill {
            self.fill_cfg(f);
            self.ops += if w > 0.0 { "h B\n" } else { "h f\n" };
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
        let width = s.chars().map(|ch| if ch as u32 >= 0x2E80 { 1.0 } else { cw }).sum::<f32>() * size * tw;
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
            // a vertical text's glyphs stand left of its baseline (x + 0.35 size)
            let r = if vertical { [x - size * 0.45, y + shift, x + size * 0.55, y + shift + width] } else { [x + shift, y - size * 0.6, x + shift + width, y + size * 0.6] };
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
    fn text_styled(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, st: &TextStyle) {
        self.face = Some(pdf_face(st.font, st.bold, st.italic));
        self.text(p, h, s, align, vertical, c, st.font == TextFont::Mono);
        self.face = None;
        if st.underline && !s.is_empty() {
            // M24: as long as `text` above placed the letters (its estimate), not the screen's
            let cw = if st.font == TextFont::Mono { 0.6 } else { 0.52 };
            let w = s.chars().map(|ch| if ch as u32 >= 0x2E80 { 1.0 } else { cw }).sum::<f32>() * h * 1.25 * text_width();
            underline(self, p, h, w, align, vertical, c);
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
        let Some(rgb_len) = usize::try_from(img.width).ok().and_then(|w| w.checked_mul(img.height as usize)).and_then(|pixels| pixels.checked_mul(3)) else {
            return;
        };
        let mut rgb = Vec::new();
        if rgb.try_reserve_exact(rgb_len).is_err() {
            return;
        }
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
/// A cross-reference drawn on a sheet: its box (mm, sheet coordinates) and its text.
pub type RefLink = ([f32; 2], [f32; 2], String);

/// Records where cross-references ("/2.D2", drawn in REF_INK) land on a sheet, so the
/// screen can make them clickable as the PDF does (G34).
#[derive(Default)]
struct RefLinkPen(Vec<RefLink>);

impl Pen for RefLinkPen {
    fn line(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: Rgb) {}
    fn rect(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: Rgb, _: Option<Rgb>) {}
    fn circle(&mut self, _: [f32; 2], _: f32, _: f32, _: Rgb, _: Option<Rgb>) {}
    fn poly(&mut self, _: &[[f32; 2]], _: bool, _: f32, _: Rgb, _: Option<Rgb>) {}
    fn text(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, mono: bool) {
        if c != REF_INK || !s.contains('/') {
            return;
        }
        // the same text box as the PDF link
        let size = h * 1.25;
        let width = s.chars().count() as f32 * if mono { 0.6 } else { 0.52 } * size * text_width();
        let shift = match align {
            Align::Left => 0.0,
            Align::Center => -width / 2.0,
            Align::Right => -width,
        };
        let (lo, hi) = if vertical {
            ([p[0] - size * 0.55, p[1] - width - shift], [p[0] + size * 0.45, p[1] - shift])
        } else {
            ([p[0] + shift, p[1] - size * 0.6], [p[0] + shift + width, p[1] + size * 0.6])
        };
        self.0.push((lo, hi, s.to_string()));
    }
}

/// The cross-references drawn on a sheet that lead somewhere (a sheet of the project).
pub fn sheet_ref_links(p: &Project, d: &Derived, sheet: Id) -> Vec<RefLink> {
    let mut pen = RefLinkPen::default();
    draw_sheet(p, d, sheet, &mut pen);
    pen.0.retain(|l| reference_target(p, &l.2).is_some());
    pen.0
}

pub fn reference_target(p: &Project, s: &str) -> Option<(usize, [f32; 2])> {
    let rest = &s[s.rfind('/')? + 1..];
    // the sheet name may itself contain dots: try the longest matching name
    let mut best: Option<(usize, usize)> = None;
    for (i, sh) in p.sheets.iter().enumerate() {
        if let Some(cell) = rest.strip_prefix(sh.name.as_str()).and_then(|r| r.strip_prefix('.')) {
            let letters = cell.chars().take_while(|c| c.is_ascii_alphabetic()).count();
            let digits = &cell[letters..];
            // G59: "/RA1.7" (column only) as well as "/RA1.B7"
            if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) && best.map(|b| sh.name.len() > b.1).unwrap_or(true) {
                best = Some((i, sh.name.len()));
            }
        }
    }
    let (i, n) = best?;
    let cell = &rest[n + 1..];
    let letters: String = cell.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    // L12: columns count from 1; a column 0 is no place
    let col: usize = cell[letters.len()..].parse().ok().filter(|c| *c > 0)?;
    let sf = p.sheet_frame(p.sheets[i].id);
    let rows = sf.row_bounds();
    let cols = sf.col_bounds();
    let row = if letters.is_empty() { 0 } else { (0..rows.len().saturating_sub(1)).find(|r| sf.row_label(*r).eq_ignore_ascii_case(&letters))? };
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
    let mut font_cids: std::collections::BTreeMap<&'static str, std::collections::BTreeMap<char, u16>> = Default::default();
    let mut font_chars: std::collections::BTreeMap<&'static str, Vec<char>> = Default::default();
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
            pdf_a: opts.pdf_a,
            font_cids,
            font_chars,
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
        font_cids = pen.font_cids;
        font_chars = pen.font_chars;
    }
    let n = pages.len();
    // M24: F4 only when one of its letters is drawn with it (the others go to F15)
    let has_unicode = unicode_list.iter().any(|&ch| ttf_glyph_index(include_bytes!("fonts/OhmlineSans-Regular.ttf"), ch) != 0);
    let has_unicode_fallback = font_chars.get("F15").is_some_and(|chars| !chars.is_empty());
    let calibri_used: Vec<_> = CALIBRI_FONTS.iter().filter(|(f, _, _)| font_chars.get(f).is_some_and(|c| !c.is_empty())).collect();
    let base_font_objs = 6 * calibri_used.len()
        + if opts.pdf_a {
            2 + 6 * PDF_A_FONTS.len() + if has_unicode_fallback { 6 } else { 0 }
        } else {
            (if has_unicode { 11 } else { 5 }) + PDF_STYLE_FONTS.len() + if has_unicode_fallback { 6 } else { 0 }
        };
    // Base objects are the catalog/pages, PDF/A faces (or F1-F3 plus optional F4 and standard faces),
    // and optional F15 Unicode fallback; then per-page objects, annotations/images, outlines and PDF/A metadata.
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
    let (meta_id, intent_id, profile_id, info_id) = if opts.pdf_a {
        let m = next;
        let oi = next + 1;
        let profile = next + 2;
        let inf = next + 3;
        (Some(m), Some(oi), Some(profile), Some(inf))
    } else {
        (None, None, None, None)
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
    let font_res = if opts.pdf_a {
        let mut resources = String::new();
        for (i, (face, name, ttf)) in PDF_A_FONTS.iter().enumerate() {
            let first = 3 + i * 6;
            let chars = font_chars.get(face).map(Vec::as_slice).unwrap_or(&[]);
            let serif = matches!(*face, "F8" | "F9" | "F10" | "F11");
            push_cid_font(&mut objs, first, name, chars, ttf, serif);
            resources += &format!("/{face} {first} 0 R ");
        }
        resources += "/F3 3 0 R";
        if has_unicode_fallback {
            let first = 3 + 6 * PDF_A_FONTS.len();
            let chars = font_chars.get("F15").map(Vec::as_slice).unwrap_or(&[]);
            push_cid_font(&mut objs, first, "UnifontMedium", chars, unifont_font(), false);
            resources += &format!(" /F15 {first} 0 R");
        }
        resources
    } else {
        objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
        objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec());
        objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>".to_vec());
        if has_unicode {
            // F4 embeds the real bundled font and an explicit Unicode-codepoint-to-glyph map.
            push_cid_font(&mut objs, 6, "OhmlineSans-Regular", &unicode_list, include_bytes!("fonts/OhmlineSans-Regular.ttf"), false);
        }
        let style_first = objs.len() + 1;
        for (_, base) in PDF_STYLE_FONTS {
            objs.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>").into_bytes());
        }
        let mut resources = if has_unicode { "/F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R".to_string() } else { "/F1 3 0 R /F2 4 0 R /F3 5 0 R".to_string() };
        for (i, (res, _)) in PDF_STYLE_FONTS.iter().enumerate() {
            resources += &format!(" /{res} {} 0 R", style_first + i);
        }
        if has_unicode_fallback {
            let first = style_first + PDF_STYLE_FONTS.len();
            let chars = font_chars.get("F15").map(Vec::as_slice).unwrap_or(&[]);
            push_cid_font(&mut objs, first, "UnifontMedium", chars, unifont_font(), false);
            resources += &format!(" /F15 {first} 0 R");
        }
        resources
    };
    let mut font_res = font_res;
    for (face, name, ttf) in &calibri_used {
        let first = objs.len() + 1;
        push_cid_font(&mut objs, first, name, &font_chars[face], ttf, false);
        font_res += &format!(" /{face} {first} 0 R");
    }
    debug_assert_eq!(objs.len(), base_font_objs, "font objects as counted");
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
        let profile_id = profile_id.expect("PDF/A output intent profile object");
        objs.push(format!("<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB IEC61966-2.1) /Info (sRGB IEC61966-2.1) /DestOutputProfile {profile_id} 0 R >>").into_bytes());
        let profile = include_bytes!("icc/sRGB.icc");
        let mut profile_obj = format!("<< /N 3 /Alternate /DeviceRGB /Length {} >>\nstream\n", profile.len()).into_bytes();
        profile_obj.extend_from_slice(profile);
        profile_obj.extend_from_slice(b"\nendstream");
        objs.push(profile_obj);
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

fn read_be_u16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn read_be_u32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn ttf_table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let count = read_be_u16(font, 4)? as usize;
    for i in 0..count {
        let entry = 12usize.checked_add(i.checked_mul(16)?)?;
        if font.get(entry..entry + 4)? == tag {
            let offset = read_be_u32(font, entry + 8)? as usize;
            let length = read_be_u32(font, entry + 12)? as usize;
            return font.get(offset..offset.checked_add(length)?);
        }
    }
    None
}

fn cmap_format4(sub: &[u8], codepoint: u16) -> Option<u16> {
    let segments = (read_be_u16(sub, 6)? / 2) as usize;
    let end_base = 14usize;
    let start_base = end_base.checked_add(segments.checked_mul(2)?)?.checked_add(2)?;
    let delta_base = start_base.checked_add(segments.checked_mul(2)?)?;
    let range_base = delta_base.checked_add(segments.checked_mul(2)?)?;
    for i in 0..segments {
        let end = read_be_u16(sub, end_base + 2 * i)?;
        let start = read_be_u16(sub, start_base + 2 * i)?;
        if codepoint < start || codepoint > end {
            continue;
        }
        let delta = read_be_u16(sub, delta_base + 2 * i)?;
        let range_pos = range_base + 2 * i;
        let range = read_be_u16(sub, range_pos)? as usize;
        let glyph = if range == 0 {
            codepoint.wrapping_add(delta)
        } else {
            let glyph_pos = range_pos.checked_add(range)?.checked_add((codepoint - start) as usize * 2)?;
            let raw = read_be_u16(sub, glyph_pos)?;
            if raw == 0 { 0 } else { raw.wrapping_add(delta) }
        };
        return Some(glyph);
    }
    None
}

fn cmap_format12(sub: &[u8], codepoint: u32) -> Option<u16> {
    let groups = read_be_u32(sub, 12)? as usize;
    for i in 0..groups {
        let at = 16usize.checked_add(i.checked_mul(12)?)?;
        let first = read_be_u32(sub, at)?;
        let last = read_be_u32(sub, at + 4)?;
        if (first..=last).contains(&codepoint) {
            let glyph = read_be_u32(sub, at + 8)?.checked_add(codepoint - first)?;
            return u16::try_from(glyph).ok();
        }
    }
    None
}

/// The glyph index for a Unicode scalar in a TrueType `cmap` (format 12 or 4); zero is `.notdef`.
fn ttf_glyph_index(font: &[u8], ch: char) -> u16 {
    let Some(cmap) = ttf_table(font, b"cmap") else { return 0 };
    let Some(count) = read_be_u16(cmap, 2).map(usize::from) else { return 0 };
    let codepoint = ch as u32;
    let mut f12 = None;
    let mut f4 = None;
    for i in 0..count {
        let Some(offset) = read_be_u32(cmap, 8 + i * 8).map(|v| v as usize) else { continue };
        let Some(sub) = cmap.get(offset..) else { continue };
        match read_be_u16(sub, 0) {
            Some(12) if codepoint > 0xffff => f12 = Some(sub),
            Some(4) if codepoint <= 0xffff => f4 = Some(sub),
            _ => {}
        }
    }
    f12.and_then(|sub| cmap_format12(sub, codepoint))
        .or_else(|| f4.and_then(|sub| cmap_format4(sub, codepoint as u16)))
        .unwrap_or(0)
}

fn ttf_width_1000(font: &[u8], glyph: u16) -> u16 {
    let (Some(head), Some(hhea), Some(maxp), Some(hmtx)) = (ttf_table(font, b"head"), ttf_table(font, b"hhea"), ttf_table(font, b"maxp"), ttf_table(font, b"hmtx")) else {
        return 600;
    };
    let units = read_be_u16(head, 18).unwrap_or(1000).max(1) as u32;
    let glyph_count = read_be_u16(maxp, 4).unwrap_or(1).max(1);
    let metrics = read_be_u16(hhea, 34).unwrap_or(1).max(1).min(glyph_count);
    let glyph = glyph.min(glyph_count - 1);
    let metric = glyph.min(metrics - 1) as usize;
    let advance = read_be_u16(hmtx, metric * 4).unwrap_or(units.min(u16::MAX as u32) as u16) as u32;
    ((advance * 1000 + units / 2) / units).min(u16::MAX as u32) as u16
}

fn ttf_render_glyph_index(font: &[u8], ch: char) -> u16 {
    let glyph = ttf_glyph_index(font, ch);
    if glyph != 0 {
        return glyph;
    }
    let replacement = ttf_glyph_index(font, '\u{FFFD}');
    if replacement != 0 { replacement } else { ttf_glyph_index(font, '?') }
}

fn build_cid_to_gid_map(chars: &[char], font: &[u8]) -> Vec<u8> {
    let mut map = vec![0; (chars.len() + 1) * 2];
    for (i, ch) in chars.iter().enumerate() {
        let gid = ttf_render_glyph_index(font, *ch);
        map[(i + 1) * 2..(i + 2) * 2].copy_from_slice(&gid.to_be_bytes());
    }
    map
}

fn build_cid_widths(chars: &[char], font: &[u8]) -> String {
    if chars.is_empty() {
        return "[]".into();
    }
    let widths = chars.iter().map(|ch| ttf_width_1000(font, ttf_render_glyph_index(font, *ch)).to_string()).collect::<Vec<_>>().join(" ");
    format!("[1 [{widths}]]")
}

fn scale_ttf_metric(value: i16, units: u16) -> i32 {
    let value = i64::from(value) * 1000;
    let units = i64::from(units.max(1));
    if value >= 0 { ((value + units / 2) / units) as i32 } else { ((value - units / 2) / units) as i32 }
}

fn ttf_font_bbox(font: &[u8]) -> [i32; 4] {
    let Some(head) = ttf_table(font, b"head") else { return [0, -250, 1000, 900] };
    let units = read_be_u16(head, 18).unwrap_or(1000).max(1);
    [36, 38, 40, 42].map(|at| read_be_u16(head, at).map(|v| scale_ttf_metric(v as i16, units)).unwrap_or(0))
}

fn ttf_metric(font: &[u8], tag: &[u8; 4], at: usize, fallback: i32) -> i32 {
    let Some(table) = ttf_table(font, tag) else { return fallback };
    let units = ttf_table(font, b"head").and_then(|head| read_be_u16(head, 18)).unwrap_or(1000).max(1);
    read_be_u16(table, at).map(|v| scale_ttf_metric(v as i16, units)).unwrap_or(fallback)
}

fn ttf_italic_angle(font: &[u8]) -> f32 {
    ttf_table(font, b"post").and_then(|post| read_be_u32(post, 4)).map(|v| (v as i32) as f32 / 65536.0).unwrap_or(0.0)
}

fn push_cid_font(objs: &mut Vec<Vec<u8>>, first: usize, name: &str, chars: &[char], font: &[u8], serif: bool) {
    let cmap = build_tounicode_cmap(chars);
    let cid_map = build_cid_to_gid_map(chars, font);
    let widths = build_cid_widths(chars, font);
    objs.push(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>", first + 1, first + 2).into_bytes());
    objs.push(format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /DW 1000 /W {widths} /CIDToGIDMap {} 0 R /FontDescriptor {} 0 R >>", first + 5, first + 3).into_bytes());
    let mut cmap_obj = format!("<< /Length {} >>\nstream\n", cmap.len()).into_bytes();
    cmap_obj.extend_from_slice(&cmap);
    cmap_obj.extend_from_slice(b"\nendstream");
    objs.push(cmap_obj);
    let bbox = ttf_font_bbox(font);
    let ascent = ttf_metric(font, b"hhea", 4, 900);
    let descent = ttf_metric(font, b"hhea", 6, -220);
    let cap_height = ttf_metric(font, b"OS/2", 88, ascent);
    let italic_angle = ttf_italic_angle(font);
    let weight = ttf_table(font, b"OS/2").and_then(|os2| read_be_u16(os2, 4)).unwrap_or(400);
    let fixed = ttf_table(font, b"post").and_then(|post| read_be_u32(post, 12)).unwrap_or(0) != 0;
    let italic = italic_angle.abs() > 0.01;
    let flags = 32 | if fixed { 1 } else { 0 } | if serif { 2 } else { 0 } | if italic { 64 } else { 0 };
    let stem_v = if weight >= 600 { 120 } else { 80 };
    objs.push(format!("<< /Type /FontDescriptor /FontName /{name} /Flags {flags} /FontBBox [{} {} {} {}] /ItalicAngle {italic_angle:.2} /Ascent {ascent} /Descent {descent} /CapHeight {cap_height} /StemV {stem_v} /FontFile2 {} 0 R >>", bbox[0], bbox[1], bbox[2], bbox[3], first + 4).into_bytes());
    let mut ttf_obj = format!("<< /Length {} /Length1 {} >>\nstream\n", font.len(), font.len()).into_bytes();
    ttf_obj.extend_from_slice(font);
    ttf_obj.extend_from_slice(b"\nendstream");
    objs.push(ttf_obj);
    let mut cid_map_obj = format!("<< /Length {} >>\nstream\n", cid_map.len()).into_bytes();
    cid_map_obj.extend_from_slice(&cid_map);
    cid_map_obj.extend_from_slice(b"\nendstream");
    objs.push(cid_map_obj);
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

#[cfg(test)]
mod pdf_font_tests {
    use super::*;

    #[test]
    fn a_vertical_free_text_keeps_bold_and_its_underline_runs_along_it() {
        #[derive(Default)]
        struct Rec {
            lines: Vec<([f32; 2], [f32; 2])>,
            bold_vertical: Vec<bool>,
        }
        impl Pen for Rec {
            fn line(&mut self, a: [f32; 2], b: [f32; 2], _: f32, _: Rgb) {
                self.lines.push((a, b));
            }
            fn rect(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: Rgb, _: Option<Rgb>) {}
            fn circle(&mut self, _: [f32; 2], _: f32, _: f32, _: Rgb, _: Option<Rgb>) {}
            fn poly(&mut self, _: &[[f32; 2]], _: bool, _: f32, _: Rgb, _: Option<Rgb>) {}
            fn text(&mut self, _: [f32; 2], _: f32, _: &str, _: Align, _: bool, _: Rgb, _: bool) {}
            fn text_bold(&mut self, _: [f32; 2], _: f32, _: &str, _: Align, vertical: bool, _: Rgb) {
                self.bold_vertical.push(vertical);
            }
        }
        let st = TextStyle { bold: true, underline: true, ..Default::default() };
        let mut pen = Rec::default();
        pen.text_styled([10.0, 50.0], 3.0, "ABC", Align::Left, true, INK, &st);
        assert_eq!(pen.bold_vertical, vec![true]);
        let (a, b) = pen.lines[0];
        assert!((a[0] - b[0]).abs() < 1e-4 && b[1] < a[1], "underline runs up beside the text: {a:?} {b:?}");
        assert!(a[0] > 10.0);
    }

    fn test_pen(pdf_a: bool) -> PdfPen {
        PdfPen {
            ops: String::new(),
            page_h: 100.0,
            color_mode: PdfColorMode::Color,
            links: vec![],
            unicode_map: Default::default(),
            unicode_list: vec![],
            pdf_a,
            font_cids: Default::default(),
            font_chars: Default::default(),
            ximages: vec![],
            italic: false,
            face: None,
        }
    }

    #[test]
    fn missing_glyph_runs_are_routed_to_the_embedded_fallback() {
        let mut ordinary = test_pen(false);
        let ordinary_show = ordinary.pdf_show("水", "F1", 12.0);
        assert!(ordinary_show.contains("/F15 12.00 Tf <0001> Tj"));
        assert_eq!(ordinary.font_chars.get("F15").unwrap(), &vec!['水']);
        assert_eq!(ordinary.unicode_list, vec!['水']);

        let mut pdf_a = test_pen(true);
        let pdf_a_show = pdf_a.pdf_show("A水", "F1", 12.0);
        assert!(pdf_a_show.contains("<0001> Tj /F15 12.00 Tf <0001> Tj"));
        assert_eq!(pdf_a.font_chars.get("F1").unwrap(), &vec!['A']);
        assert_eq!(pdf_a.font_chars.get("F15").unwrap(), &vec!['水']);
    }

    #[test]
    fn ttf_cmaps_map_supported_unicode_and_the_embedded_unicode_fallback() {
        let sans = include_bytes!("fonts/OhmlineSans-Regular.ttf");
        assert_ne!(ttf_glyph_index(sans, 'A'), 0);
        assert_ne!(ttf_glyph_index(sans, 'Ω'), 0);
        assert_eq!(ttf_glyph_index(sans, '水'), 0, "the main sans face does not contain CJK glyphs");

        let fallback = unifont_font();
        let water_gid = ttf_glyph_index(fallback, '水');
        assert_ne!(water_gid, 0);
        assert_ne!(ttf_glyph_index(fallback, '🄯'), 0, "format 12 maps supported supplementary-plane codepoints");
        assert_ne!(ttf_render_glyph_index(fallback, '\u{10FFFF}'), 0, "an unsupported scalar uses a visible replacement glyph");
        let width = ttf_width_1000(fallback, water_gid);
        assert_ne!(width, 0);

        let map = build_cid_to_gid_map(&['水'], fallback);
        assert_eq!(u16::from_be_bytes([map[2], map[3]]), water_gid);
        assert!(build_cid_widths(&['水'], fallback).contains(width.to_string().as_str()));
    }

    #[test]
    fn cid_font_objects_reference_matching_embedded_font_programs() {
        let font = include_bytes!("fonts/OhmlineSans-Regular.ttf");
        let mut objects = Vec::new();
        push_cid_font(&mut objects, 1, "OhmlineSans-Regular", &['A', 'Ω'], font, false);
        assert_eq!(objects.len(), 6);
        let type0 = String::from_utf8_lossy(&objects[0]);
        let cidfont = String::from_utf8_lossy(&objects[1]);
        let descriptor = String::from_utf8_lossy(&objects[3]);
        assert!(type0.contains("/BaseFont /OhmlineSans-Regular"));
        assert!(cidfont.contains("/CIDToGIDMap 6 0 R") && cidfont.contains("/FontDescriptor 4 0 R"));
        assert!(descriptor.contains("/FontName /OhmlineSans-Regular") && descriptor.contains("/FontFile2 5 0 R"));
        assert!(descriptor.contains("/FontBBox ["));
    }
}
