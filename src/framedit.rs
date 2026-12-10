//! Graphical Plot Frame (Sheet Format) Editor and report sheets.
//!
//! Provides an interactive 2D CAD-style editor for plot frames (sheet formats), allowing users to:
//! - Open an existing plot frame as a new copy (`Open Existing as Copy…`), save named frames to
//!   the library, apply a frame to the project default, or assign it to a specific sheet.
//! - View and edit title-block cells, cover-sheet boxes, sheet/project attributes (`{sheet}`,
//!   `{title}`, `{page}`, `{pages}`, `{hla}`, `{loc}`, `{date}`, `{drawn_by}`, `{project}`,
//!   `{order}`, `{attr:...}`, `{rev1.*}`, etc.), vector graphics, raster logos/images, and
//!   imported DXF CAD geometry directly on a zoomable, snappable 2D canvas.
//! - Switch seamlessly between Schematic/Report view and Cover Sheet view, and toggle between
//!   live expanded attribute values and raw `{placeholder}` tags.

use crate::app::*;
use crate::dxf;
use crate::model::*;
use crate::render;
use crate::reports;
use eframe::egui::{
    self, vec2, Align2, Color32, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

/// Active interactive tool inside the graphical Plot Frame Editor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameTool {
    #[default]
    Select,
    PlaceAttr,
    AddCell,
    AddText,
    Line,
    Rect,
    Circle,
    Poly,
}

/// Selected element on the Plot Frame Editor canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameItemSel {
    /// Title-block cell (`FrameDef::cells[idx]`).
    TitleCell(usize),
    /// Cover-sheet cell (`FrameDef::cover_cells[idx]`).
    CoverCell(usize),
    /// Standalone text or placed `{...}` attribute (`FrameDef::texts[idx]`).
    Text(usize),
    /// Custom vector primitive (`FrameDef::graphics[idx]`).
    Graphic(usize),
    /// Embedded raster image (`FrameDef::images[idx]`).
    Image(usize),
    /// Imported DXF vector group (`FrameDef::dxf_groups[idx]`).
    Dxf(usize),
}

/// Which resize handle or body drag is active on the Plot Frame Editor canvas.
#[derive(Clone, Debug)]
pub enum FrameDrag {
    Move {
        sel: FrameItemSel,
        start_mm: [f32; 2],
        base: FrameDef,
    },
    ResizeBox {
        sel: FrameItemSel,
        corner: u8, // 0=NW, 1=NE, 2=SE, 3=SW
        start_mm: [f32; 2],
        orig_rect: [f32; 4], // [x, y, w, h] in the item's coordinate space
        scale_x: f32,
        base: FrameDef,
    },
    LineEnd {
        idx: usize,
        end_b: bool,
        base: FrameDef,
    },
    CircleRadius {
        idx: usize,
        base: FrameDef,
    },
    CreateBox {
        tool: FrameTool,
        start_mm: [f32; 2],
        cur_mm: [f32; 2],
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameInspectorTab {
    #[default]
    Inspector,
    Setup,
    CellsTable,
    ProjectAttrs,
}

/// Persistent state of the graphical Plot Frame Editor (`App::frame_ed`).
pub struct FrameEditorState {
    pub initialized: bool,
    pub draft: FrameDef,
    pub undo_stack: Vec<FrameDef>,
    pub redo_stack: Vec<FrameDef>,
    pub sel: Option<FrameItemSel>,
    pub drag: Option<FrameDrag>,
    pub tool: FrameTool,
    /// Polyline vertices being digitized when `tool == FrameTool::Poly`.
    pub poly_pts: Vec<[f32; 2]>,
    pub poly_closed: bool,
    /// Preview/edit mode: `false` = Schematic / Report sheet, `true` = Cover sheet.
    pub cover_mode: bool,
    /// `true` = show expanded values from active sheet/project, `false` = show raw `{placeholder}` tags.
    pub expand_preview: bool,
    pub show_grid: bool,
    pub snap_mm: f32,
    pub zoom: f32,
    pub pan: Vec2,
    pub need_fit: bool,
    pub mouse_mm: Option<[f32; 2]>,
    /// Selected placeholder for `FrameTool::PlaceAttr`.
    pub attr_token: String,
    pub place_as_cell: bool,
    /// Default style for newly created graphics/texts.
    pub stroke_width: f32,
    pub stroke_style: LineStyle,
    pub use_stroke_color: bool,
    pub stroke_color: [u8; 3],
    pub use_fill_color: bool,
    pub fill_color: [u8; 3],
    pub text_size: f32,
    pub dxf_unit_scale: f32,
    pub dxf_fit_to_frame: bool,
    /// Copy-from-existing modal sub-bar state (`Some((source_name, new_copy_name))`).
    pub copy_prompt: Option<(String, String)>,
    pub right_tab: FrameInspectorTab,
    pub status: String,
    pub new_pattr_name: String,
}

impl Default for FrameEditorState {
    fn default() -> Self {
        Self {
            initialized: false,
            draft: FrameDef::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            sel: None,
            drag: None,
            tool: FrameTool::Select,
            poly_pts: Vec::new(),
            poly_closed: false,
            cover_mode: false,
            expand_preview: false,
            show_grid: true,
            snap_mm: 1.0,
            zoom: 2.0,
            pan: vec2(24.0, 24.0),
            need_fit: true,
            mouse_mm: None,
            attr_token: "{title}".into(),
            place_as_cell: false,
            stroke_width: 0.25,
            stroke_style: LineStyle::Solid,
            use_stroke_color: false,
            stroke_color: [0, 0, 0],
            use_fill_color: false,
            fill_color: [236, 240, 246],
            text_size: 2.5,
            dxf_unit_scale: 1.0,
            dxf_fit_to_frame: true,
            copy_prompt: None,
            right_tab: FrameInspectorTab::Inspector,
            status:
                "Ready — click any attribute, cell, graphic, image or DXF block to select & drag"
                    .into(),
            new_pattr_name: String::new(),
        }
    }
}

/// Built-in categorized sheet & project attribute placeholders for the palette.
pub const ATTR_PALETTE: &[(&str, &[(&str, &str)])] = &[
    (
        "Sheet Attributes",
        &[
            ("{sheet}", "Sheet number / code"),
            ("{title}", "Sheet title"),
            ("{title1}", "Title line 1 (before '|')"),
            ("{title2}", "Title line 2 (after '|')"),
            ("{subtitle}", "Subtitle (if distinct from doc type)"),
            ("{page}", "Current page index (1..N)"),
            ("{pages}", "Total page count (N)"),
            ("{page} / {pages}", "Page X / Y"),
            ("={hla}", "Higher-level assignment (=)"),
            ("+{loc}", "Location (+)"),
            ("{date}", "Sheet date"),
            ("{issue}", "Sheet issue"),
            ("{drawn_by}", "Drawn by"),
            ("{doctype}", "Document type"),
            ("{format}", "Paper format (DINA3, DINA1…)"),
            ("{characteristic}", "Sheet characteristic"),
        ],
    ),
    (
        "Project Attributes",
        &[
            ("{project}", "Project name"),
            ("{order}", "Order / Job number"),
            ("{revision}", "Latest project revision"),
            ("{attr:Company}", "Company name"),
            ("{attr:Company address}", "Company address"),
            ("{attr:Client}", "Client / Customer"),
            ("{attr:Client short}", "Client short name"),
            ("{attr:Consultant}", "Consultant"),
            ("{attr:Drawing number}", "Drawing number"),
            ("{attr:Project ref}", "Project reference"),
            ("{attr:Subject}", "Drawing set subject"),
            ("{attr:Site}", "Site name"),
            ("{attr:Scale}", "Drawing scale"),
            ("{attr:Checked by}", "Checked by"),
            ("{attr:Approved by}", "Approved by"),
            ("{attr:Status}", "Status (Original / Preliminary…)"),
            ("{notes}", "Numbered general notes"),
        ],
    ),
    (
        "Revision & Symbols",
        &[
            ("{rev1.index}", "Revision 1 — Index"),
            ("{rev1.date}", "Revision 1 — Date"),
            ("{rev1.text}", "Revision 1 — Description"),
            ("{rev1.user}", "Revision 1 — Drawn by"),
            ("{rev1.checked}", "Revision 1 — Checked by"),
            ("{rev1.approved}", "Revision 1 — Approved by"),
            ("{rev2.index}", "Revision 2 — Index"),
            ("{rev2.date}", "Revision 2 — Date"),
            ("{rev2.text}", "Revision 2 — Description"),
            ("{logo:Company}", "Company logo slot"),
            ("{logo:Client?}", "Client logo slot (optional)"),
            ("{symbol:projection}", "First-angle projection symbol"),
        ],
    ),
];

impl FrameEditorState {
    pub fn push_undo(&mut self) {
        if self.undo_stack.last() != Some(&self.draft) {
            self.undo_stack.push(self.draft.clone());
            if self.undo_stack.len() > 60 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
    }

    pub fn push_undo_state(&mut self, prev: FrameDef) {
        if self.undo_stack.last() != Some(&prev) {
            self.undo_stack.push(prev);
            if self.undo_stack.len() > 60 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            let cur = std::mem::replace(&mut self.draft, prev);
            self.redo_stack.push(cur);
            self.sel = None;
            self.status = "Undo".into();
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            let cur = std::mem::replace(&mut self.draft, next);
            self.undo_stack.push(cur);
            self.sel = None;
            self.status = "Redo".into();
        }
    }

    pub fn snap_pt(&self, p: [f32; 2]) -> [f32; 2] {
        if self.snap_mm <= 0.01 {
            [round2(p[0]), round2(p[1])]
        } else {
            [
                round2((p[0] / self.snap_mm).round() * self.snap_mm),
                round2((p[1] / self.snap_mm).round() * self.snap_mm),
            ]
        }
    }

    pub fn active_scope(&self) -> FrameScope {
        if self.cover_mode {
            FrameScope::CoverOnly
        } else {
            FrameScope::SchematicOnly
        }
    }

    pub fn active_doc_type(&self) -> DocType {
        if self.cover_mode {
            DocType::Cover
        } else {
            DocType::Schematic
        }
    }

    /// Sheet-millimetre bounding box `[lo, hi]` for any selectable frame element.
    pub fn item_bounds(&self, sel: FrameItemSel) -> Option<([f32; 2], [f32; 2])> {
        let f = &self.draft;
        match sel {
            FrameItemSel::TitleCell(i) => {
                let c = f.cells.get(i)?;
                let (o, k) = f.title_origin();
                let a = [o[0] + c.x * k, o[1] + c.y];
                let b = [o[0] + (c.x + c.w) * k, o[1] + c.y + c.h];
                Some((
                    [a[0].min(b[0]), a[1].min(b[1])],
                    [a[0].max(b[0]), a[1].max(b[1])],
                ))
            }
            FrameItemSel::CoverCell(i) => {
                let c = f.cover_cells.get(i)?;
                let a = [c.x, c.y];
                let b = [c.x + c.w, c.y + c.h];
                Some((
                    [a[0].min(b[0]), a[1].min(b[1])],
                    [a[0].max(b[0]), a[1].max(b[1])],
                ))
            }
            FrameItemSel::Text(i) => {
                let t = f.texts.get(i)?;
                let lines: Vec<&str> = t.text.lines().collect();
                let nlines = lines.len().max(1) as f32;
                let max_ch = lines
                    .iter()
                    .map(|l| l.chars().count())
                    .max()
                    .unwrap_or(4)
                    .max(2) as f32;
                let w = (max_ch * t.size * 0.62).max(t.size * 1.5);
                let h = t.size * 1.35 * nlines;
                if t.vertical {
                    let (y0, y1) = match t.align {
                        Align::Left => (t.y - w, t.y),
                        Align::Center => (t.y - w * 0.5, t.y + w * 0.5),
                        Align::Right => (t.y, t.y + w),
                    };
                    Some(([t.x - t.size * 0.7, y0], [t.x + h - t.size * 0.5, y1]))
                } else {
                    let (x0, x1) = match t.align {
                        Align::Left => (t.x, t.x + w),
                        Align::Center => (t.x - w * 0.5, t.x + w * 0.5),
                        Align::Right => (t.x - w, t.x),
                    };
                    Some(([x0, t.y - t.size * 0.65], [x1, t.y - t.size * 0.65 + h]))
                }
            }
            FrameItemSel::Graphic(i) => {
                let g = f.graphics.get(i)?;
                Some(g.bounds())
            }
            FrameItemSel::Image(i) => {
                let im = f.images.get(i)?;
                Some((
                    [im.x.min(im.x + im.w), im.y.min(im.y + im.h)],
                    [im.x.max(im.x + im.w), im.y.max(im.y + im.h)],
                ))
            }
            FrameItemSel::Dxf(i) => {
                let dg = f.dxf_groups.get(i)?;
                Some((
                    [dg.x.min(dg.x + dg.w), dg.y.min(dg.y + dg.h)],
                    [dg.x.max(dg.x + dg.w), dg.y.max(dg.y + dg.h)],
                ))
            }
        }
    }

    /// Hit-test topmost visible element at `p` in sheet millimetres.
    pub fn hit_test(&self, p: [f32; 2], tol_mm: f32) -> Option<FrameItemSel> {
        let doc = self.active_doc_type();
        let f = &self.draft;
        // 1. Standalone texts / placed attributes (topmost first)
        for (i, t) in f.texts.iter().enumerate().rev() {
            if !t.scope.matches(doc) {
                continue;
            }
            if let Some((lo, hi)) = self.item_bounds(FrameItemSel::Text(i)) {
                if p[0] >= lo[0] - tol_mm
                    && p[0] <= hi[0] + tol_mm
                    && p[1] >= lo[1] - tol_mm
                    && p[1] <= hi[1] + tol_mm
                {
                    return Some(FrameItemSel::Text(i));
                }
            }
        }
        // 2. Custom vector graphics
        for (i, g) in f.graphics.iter().enumerate().rev() {
            if !g.scope().matches(doc) {
                continue;
            }
            let hit = match g {
                FrameGraphic::Line { a, b, .. } => seg_distance(p, *a, *b) <= tol_mm.max(1.5),
                FrameGraphic::Rect { a, b, fill, .. } => {
                    let lo = [a[0].min(b[0]), a[1].min(b[1])];
                    let hi = [a[0].max(b[0]), a[1].max(b[1])];
                    if fill.is_some() {
                        p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1]
                    } else {
                        let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]], lo];
                        corners
                            .windows(2)
                            .any(|w| seg_distance(p, w[0], w[1]) <= tol_mm.max(1.5))
                    }
                }
                FrameGraphic::Circle { c, r, fill, .. } => {
                    let d = ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt();
                    if fill.is_some() {
                        d <= *r + tol_mm
                    } else {
                        (d - *r).abs() <= tol_mm.max(1.5)
                    }
                }
                FrameGraphic::Poly {
                    pts, closed, fill, ..
                } => {
                    if pts.len() < 2 {
                        false
                    } else {
                        let cnt = if *closed { pts.len() } else { pts.len() - 1 };
                        let edge = (0..cnt).any(|k| {
                            seg_distance(p, pts[k], pts[(k + 1) % pts.len()]) <= tol_mm.max(1.5)
                        });
                        if edge {
                            true
                        } else if *closed && fill.is_some() {
                            let (lo, hi) = g.bounds();
                            p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1]
                        } else {
                            false
                        }
                    }
                }
            };
            if hit {
                return Some(FrameItemSel::Graphic(i));
            }
        }
        // 3. Embedded raster images
        for (i, im) in f.images.iter().enumerate().rev() {
            if !im.scope.matches(doc) {
                continue;
            }
            if let Some((lo, hi)) = self.item_bounds(FrameItemSel::Image(i)) {
                if p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1] {
                    return Some(FrameItemSel::Image(i));
                }
            }
        }
        // 4. Imported DXF groups
        for (i, dg) in f.dxf_groups.iter().enumerate().rev() {
            if !dg.scope.matches(doc) {
                continue;
            }
            if let Some((lo, hi)) = self.item_bounds(FrameItemSel::Dxf(i)) {
                if p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1] {
                    return Some(FrameItemSel::Dxf(i));
                }
            }
        }
        // 5. Title-block or Cover-sheet cells (smallest-area cell wins when nested, e.g. logo inside dark cover panel)
        if self.cover_mode {
            let mut best: Option<(usize, f32)> = None;
            for (i, _) in f.cover_cells.iter().enumerate().rev() {
                if let Some((lo, hi)) = self.item_bounds(FrameItemSel::CoverCell(i)) {
                    if p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1] {
                        let area = (hi[0] - lo[0]).max(1.0) * (hi[1] - lo[1]).max(1.0);
                        if best.map(|b| area < b.1 * 0.95).unwrap_or(true) {
                            best = Some((i, area));
                        }
                    }
                }
            }
            if let Some((idx, _)) = best {
                return Some(FrameItemSel::CoverCell(idx));
            }
        } else {
            let mut best: Option<(usize, f32)> = None;
            for (i, _) in f.cells.iter().enumerate().rev() {
                if let Some((lo, hi)) = self.item_bounds(FrameItemSel::TitleCell(i)) {
                    if p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1] {
                        let area = (hi[0] - lo[0]).max(1.0) * (hi[1] - lo[1]).max(1.0);
                        if best.map(|b| area < b.1 * 0.95).unwrap_or(true) {
                            best = Some((i, area));
                        }
                    }
                }
            }
            if let Some((idx, _)) = best {
                return Some(FrameItemSel::TitleCell(idx));
            }
        }
        None
    }

    pub fn move_item_from_base(&mut self, sel: FrameItemSel, base: &FrameDef, dx: f32, dy: f32) {
        self.draft = base.clone();
        match sel {
            FrameItemSel::TitleCell(i) => {
                let (_, k) = base.title_origin();
                let inv_k = 1.0 / k.max(0.05);
                if let Some(c) = self.draft.cells.get_mut(i) {
                    c.x = round2((c.x + dx * inv_k).max(0.0));
                    c.y = round2(c.y + dy);
                }
            }
            FrameItemSel::CoverCell(i) => {
                if let Some(c) = self.draft.cover_cells.get_mut(i) {
                    c.x = round2(c.x + dx);
                    c.y = round2(c.y + dy);
                }
            }
            FrameItemSel::Text(i) => {
                if let Some(t) = self.draft.texts.get_mut(i) {
                    t.x = round2(t.x + dx);
                    t.y = round2(t.y + dy);
                }
            }
            FrameItemSel::Graphic(i) => {
                if let Some(g) = self.draft.graphics.get_mut(i) {
                    g.translate(round2(dx), round2(dy));
                }
            }
            FrameItemSel::Image(i) => {
                if let Some(im) = self.draft.images.get_mut(i) {
                    im.x = round2(im.x + dx);
                    im.y = round2(im.y + dy);
                }
            }
            FrameItemSel::Dxf(i) => {
                if let Some(dg) = self.draft.dxf_groups.get_mut(i) {
                    dg.x = round2(dg.x + dx);
                    dg.y = round2(dg.y + dy);
                }
            }
        }
    }

    pub fn delete_selected(&mut self) {
        let Some(sel) = self.sel.take() else { return };
        self.push_undo();
        match sel {
            FrameItemSel::TitleCell(i) if i < self.draft.cells.len() => {
                self.draft.cells.remove(i);
                self.status = "Deleted title-block cell".into();
            }
            FrameItemSel::CoverCell(i) if i < self.draft.cover_cells.len() => {
                self.draft.cover_cells.remove(i);
                self.status = "Deleted cover-sheet cell".into();
            }
            FrameItemSel::Text(i) if i < self.draft.texts.len() => {
                self.draft.texts.remove(i);
                self.status = "Deleted frame text / attribute".into();
            }
            FrameItemSel::Graphic(i) if i < self.draft.graphics.len() => {
                self.draft.graphics.remove(i);
                self.status = "Deleted graphic".into();
            }
            FrameItemSel::Image(i) if i < self.draft.images.len() => {
                self.draft.images.remove(i);
                self.status = "Deleted embedded image".into();
            }
            FrameItemSel::Dxf(i) if i < self.draft.dxf_groups.len() => {
                self.draft.dxf_groups.remove(i);
                self.status = "Deleted DXF group".into();
            }
            _ => {}
        }
    }

    pub fn duplicate_selected(&mut self) {
        let Some(sel) = self.sel else { return };
        self.push_undo();
        let nudge = 4.0;
        match sel {
            FrameItemSel::TitleCell(i) => {
                if let Some(mut c) = self.draft.cells.get(i).cloned() {
                    c.x += nudge;
                    c.y += nudge;
                    let ni = self.draft.cells.len();
                    self.draft.cells.push(c);
                    self.sel = Some(FrameItemSel::TitleCell(ni));
                    self.status = "Duplicated title-block cell".into();
                }
            }
            FrameItemSel::CoverCell(i) => {
                if let Some(mut c) = self.draft.cover_cells.get(i).cloned() {
                    c.x += nudge;
                    c.y += nudge;
                    let ni = self.draft.cover_cells.len();
                    self.draft.cover_cells.push(c);
                    self.sel = Some(FrameItemSel::CoverCell(ni));
                    self.status = "Duplicated cover cell".into();
                }
            }
            FrameItemSel::Text(i) => {
                if let Some(mut t) = self.draft.texts.get(i).cloned() {
                    t.x += nudge;
                    t.y += nudge;
                    let ni = self.draft.texts.len();
                    self.draft.texts.push(t);
                    self.sel = Some(FrameItemSel::Text(ni));
                    self.status = "Duplicated attribute / text".into();
                }
            }
            FrameItemSel::Graphic(i) => {
                if let Some(mut g) = self.draft.graphics.get(i).cloned() {
                    g.translate(nudge, nudge);
                    let ni = self.draft.graphics.len();
                    self.draft.graphics.push(g);
                    self.sel = Some(FrameItemSel::Graphic(ni));
                    self.status = "Duplicated graphic".into();
                }
            }
            FrameItemSel::Image(i) => {
                if let Some(mut im) = self.draft.images.get(i).cloned() {
                    im.x += nudge;
                    im.y += nudge;
                    let ni = self.draft.images.len();
                    self.draft.images.push(im);
                    self.sel = Some(FrameItemSel::Image(ni));
                    self.status = "Duplicated image".into();
                }
            }
            FrameItemSel::Dxf(i) => {
                if let Some(mut dg) = self.draft.dxf_groups.get(i).cloned() {
                    dg.x += nudge;
                    dg.y += nudge;
                    let ni = self.draft.dxf_groups.len();
                    self.draft.dxf_groups.push(dg);
                    self.sel = Some(FrameItemSel::Dxf(ni));
                    self.status = "Duplicated DXF group".into();
                }
            }
        }
    }

    /// Explode an imported DXF group into individual editable `FrameGraphic` and `FrameText` items.
    pub fn explode_dxf(&mut self, idx: usize) {
        if idx >= self.draft.dxf_groups.len() {
            return;
        }
        self.push_undo();
        let dg = self.draft.dxf_groups.remove(idx);
        let nat = dg.natural_size();
        let sx = dg.w / nat[0].max(0.1);
        let sy = dg.h / nat[1].max(0.1);
        let su = (sx + sy) * 0.5;
        let g_count = dg.graphics.len();
        let t_count = dg.texts.len();
        for mut g in dg.graphics {
            g.scale(sx, sy);
            g.translate(dg.x, dg.y);
            g.set_scope(dg.scope);
            self.draft.graphics.push(g);
        }
        for mut t in dg.texts {
            t.x = round2(dg.x + t.x * sx);
            t.y = round2(dg.y + t.y * sy);
            t.size = round2((t.size * su).clamp(0.8, 40.0));
            t.scope = dg.scope;
            self.draft.texts.push(t);
        }
        self.sel = None;
        self.status = format!(
            "Exploded DXF '{}' into {g_count} graphic(s) and {t_count} text(s)",
            dg.name
        );
    }

    /// Place decoded image bytes onto the current frame draft.
    pub fn add_image_bytes(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let dyn_im = image::load_from_memory(bytes)
            .map_err(|e| format!("Could not decode image '{name}': {e}"))?;
        let dyn_im = if dyn_im.width() > 800 || dyn_im.height() > 800 {
            dyn_im.resize(800, 800, image::imageops::FilterType::Triangle)
        } else {
            dyn_im
        };
        let rgba = dyn_im.to_rgba8();
        let (pw, ph) = rgba.dimensions();
        if pw == 0 || ph == 0 {
            return Err("Image has zero dimensions".into());
        }
        let emb = EmbeddedImage::from_rgba(pw, ph, rgba.as_raw())
            .ok_or_else(|| "Invalid RGBA buffer".to_string())?;
        let aspect = (ph as f32 / pw as f32).clamp(0.05, 20.0);
        let w_mm = 36.0;
        let h_mm = round2((w_mm * aspect).clamp(4.0, 180.0));
        let sz = self.draft.size();
        let pos = if self.cover_mode {
            [round2(sz[0] * 0.5 - w_mm * 0.5), round2(sz[1] * 0.35)]
        } else {
            [
                round2(sz[0] - 4.8 - w_mm - 10.0),
                round2(self.draft.title_y() - h_mm - 4.0).max(10.0),
            ]
        };
        self.push_undo();
        let idx = self.draft.images.len();
        self.draft.images.push(FrameImage {
            x: pos[0],
            y: pos[1],
            w: w_mm,
            h: h_mm,
            name: name.to_string(),
            image: emb,
            scope: self.active_scope(),
        });
        self.sel = Some(FrameItemSel::Image(idx));
        self.tool = FrameTool::Select;
        self.status =
            format!("Imported image '{name}' ({pw}×{ph} px) — drag or use handles to resize");
        Ok(())
    }

    /// Parse and place an ASCII DXF file onto the current frame draft.
    pub fn add_dxf_str(&mut self, name: &str, text: &str) -> Result<(), String> {
        let mut dg = dxf::import_dxf(name, text, self.dxf_unit_scale)?;
        dg.scope = self.active_scope();
        let (lo, hi) = (self.draft.frame_lo(), self.draft.frame_hi());
        let avail_w = (hi[0] - lo[0]).max(20.0);
        let avail_h = (hi[1] - lo[1]).max(20.0);
        if self.dxf_fit_to_frame || dg.w > avail_w * 1.05 || dg.h > avail_h * 1.05 {
            let k = (avail_w / dg.w.max(0.1)).min(avail_h / dg.h.max(0.1));
            dg.w = round2(dg.w * k);
            dg.h = round2(dg.h * k);
            dg.x = round2(lo[0] + (avail_w - dg.w) * 0.5);
            dg.y = round2(lo[1] + (avail_h - dg.h) * 0.5);
        } else {
            dg.x = round2(lo[0]);
            dg.y = round2(lo[1]);
            dg.w = round2(dg.w);
            dg.h = round2(dg.h);
        }
        let n_g = dg.graphics.len();
        let n_t = dg.texts.len();
        self.push_undo();
        let idx = self.draft.dxf_groups.len();
        self.draft.dxf_groups.push(dg);
        self.sel = Some(FrameItemSel::Dxf(idx));
        self.tool = FrameTool::Select;
        self.status = format!("Imported DXF '{name}' ({n_g} vector shapes, {n_t} texts)");
        Ok(())
    }
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

fn edit_opt_rgb(
    ui: &mut egui::Ui,
    label: &str,
    val: &mut Option<[u8; 3]>,
    default_rgb: [u8; 3],
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let mut has = val.is_some();
        if ui.checkbox(&mut has, label).changed() {
            *val = if has { Some(default_rgb) } else { None };
            changed = true;
        }
        if let Some(rgb) = val.as_mut() {
            let mut col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            if ui.color_edit_button_srgba(&mut col).changed() {
                *rgb = [col.r(), col.g(), col.b()];
                changed = true;
            }
        }
    });
    changed
}

impl App {
    /// Collect all available named plot frames (built-ins + library + embedded project frames).
    pub(crate) fn available_frame_names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut push_uniq = |n: &str| {
            let t = n.trim();
            if !t.is_empty() && !out.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                out.push(t.to_string());
            }
        };
        push_uniq("Classic");
        push_uniq("Utility");
        for f in &self.lib.frames {
            push_uniq(&f.name);
        }
        for f in &self.project.library.frames {
            push_uniq(&f.name);
        }
        push_uniq(&self.project.frame.name);
        out
    }

    pub(crate) fn resolve_frame_by_name(&self, name: &str) -> Option<FrameDef> {
        if let Some(f) = self.project.library.frame(name) {
            return Some(f.clone());
        }
        if let Some(f) = self.lib.frame(name) {
            return Some(f.clone());
        }
        self.project.named_frame(name)
    }

    pub(crate) fn pick_frame_image(&mut self) {
        #[cfg(target_arch = "wasm32")]
        crate::web::pick_png(crate::web::PngTarget::FrameImage);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Image (PNG / JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
            else {
                return;
            };
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("image.png")
                .to_string();
            match std::fs::read(&path) {
                Ok(bytes) => {
                    if let Err(e) = self.frame_ed.add_image_bytes(&name, &bytes) {
                        self.frame_ed.status = e.clone();
                        self.log(format!("E - {e}"));
                    }
                }
                Err(e) => {
                    let msg = format!("Could not read image {}: {e}", path.display());
                    self.frame_ed.status = msg.clone();
                    self.log(format!("E - {msg}"));
                }
            }
        }
    }

    pub(crate) fn pick_frame_dxf(&mut self) {
        #[cfg(target_arch = "wasm32")]
        crate::web::pick_dxf();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("AutoCAD DXF", &["dxf", "DXF"])
                .pick_file()
            else {
                return;
            };
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("drawing.dxf")
                .to_string();
            match std::fs::read(&path) {
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes);
                    if let Err(e) = self.frame_ed.add_dxf_str(&name, &text) {
                        self.frame_ed.status = e.clone();
                        self.log(format!("E - {e}"));
                    }
                }
                Err(e) => {
                    let msg = format!("Could not read DXF {}: {e}", path.display());
                    self.frame_ed.status = msg.clone();
                    self.log(format!("E - {msg}"));
                }
            }
        }
    }

    fn sync_report_sheets_after_frame_change(&mut self) {
        self.need_fit = true;
        self.refresh();
        let kinds: Vec<ReportKind> = ReportKind::ALL
            .into_iter()
            .filter(|k| self.project.sheets.iter().any(|s| s.report == Some(*k)))
            .collect();
        for k in kinds {
            let d = std::mem::take(&mut self.derived);
            reports::update_report_sheets(&mut self.project, &d, k);
            self.derived = d;
        }
    }

    pub(crate) fn frame_editor(&mut self, ctx: &egui::Context) {
        if !self.show_frame_editor {
            self.frame_cp = false;
            self.frame_ed.initialized = false;
            return;
        }
        if !self.frame_ed.initialized {
            // Load active sheet's frame if a sheet with a named override is open, else project default frame
            let start_frame = self
                .project
                .sheet(self.cur_sheet)
                .and_then(|s| s.frame_name.as_deref())
                .and_then(|n| self.resolve_frame_by_name(n))
                .unwrap_or_else(|| self.project.frame.clone());
            let start_cover = self
                .project
                .sheet(self.cur_sheet)
                .map(|s| s.doc_type == DocType::Cover)
                .unwrap_or(false);
            self.frame_ed.draft = start_frame;
            self.frame_ed.cover_mode = start_cover;
            self.frame_ed.undo_stack.clear();
            self.frame_ed.redo_stack.clear();
            self.frame_ed.sel = None;
            self.frame_ed.drag = None;
            self.frame_ed.poly_pts.clear();
            self.frame_ed.need_fit = true;
            self.frame_ed.initialized = true;
        }

        let mut open = true;
        let frame_names = self.available_frame_names();
        let cur_sheet_id = self.cur_sheet;
        let cur_sheet_label = self
            .project
            .sheet(cur_sheet_id)
            .map(|s| format!("Sheet {}", s.name))
            .unwrap_or_default();

        // Actions deferred out of UI closures so `self` borrows stay clean
        let mut act_load_frame: Option<String> = None;
        let mut act_open_copy_confirm: Option<(String, String)> = None;
        let mut act_save_to_lib = false;
        let mut act_apply_project = false;
        let mut act_assign_sheet = false;
        let mut act_pick_img = false;
        let mut act_pick_dxf = false;
        let mut logo_pick: Option<&'static str> = None;
        let mut logo_clear: Option<&'static str> = None;

        crate::dialog::Dialog::new("Plot Frame Editor")
            .open(&mut open)
            .default_size([1160.0, 740.0])
            .resizable(true)
            .show(ctx, |ui| {
                // ── Top Bar 1: Frame Management (Open, Open Existing as Copy, Save to Library, Apply) ──
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Frame:");
                    egui::ComboBox::from_id_salt("fe_pick_existing")
                        .width(155.0)
                        .selected_text(&self.frame_ed.draft.name)
                        .show_ui(ui, |ui| {
                            for n in &frame_names {
                                if ui.selectable_label(self.frame_ed.draft.name == *n, n).clicked() {
                                    act_load_frame = Some(n.clone());
                                }
                            }
                        });
                    ui.label("Name:");
                    ui.add(egui::TextEdit::singleline(&mut self.frame_ed.draft.name).desired_width(135.0));

                    if ui
                        .button("Open Existing as Copy…")
                        .on_hover_text("Clone an existing library or project plot frame under a new name without modifying the original")
                        .clicked()
                    {
                        let src = self.frame_ed.draft.name.clone();
                        let suggested = self.lib.unique_frame_copy_name(&src, &frame_names);
                        self.frame_ed.copy_prompt = Some((src, suggested));
                    }
                    if ui
                        .button("Save to Library")
                        .on_hover_text("Save this named plot frame into the component/frame library and project")
                        .clicked()
                    {
                        act_save_to_lib = true;
                    }
                    if ui
                        .button("Apply to Project")
                        .on_hover_text("Set this plot frame as the project's default frame for all sheets")
                        .clicked()
                    {
                        act_apply_project = true;
                    }
                    if !cur_sheet_label.is_empty()
                        && ui
                            .button(format!("Assign to {cur_sheet_label}"))
                            .on_hover_text("Save this named frame into the project and assign it specifically to the open sheet")
                            .clicked()
                    {
                        act_assign_sheet = true;
                    }
                });

                // Optional inline "Open Existing as Copy" bar
                if let Some((mut src_name, mut copy_name)) = self.frame_ed.copy_prompt.clone() {
                    let mut close_prompt = false;
                    egui::Frame::new()
                        .fill(Color32::from_rgb(235, 243, 252))
                        .stroke(Stroke::new(1.0, Color32::from_rgb(120, 160, 210)))
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong("Open Existing Frame as New Copy — Source:");
                                egui::ComboBox::from_id_salt("fe_copy_src")
                                    .width(150.0)
                                    .selected_text(&src_name)
                                    .show_ui(ui, |ui| {
                                        for n in &frame_names {
                                            if ui.selectable_label(src_name == *n, n).clicked() {
                                                src_name = n.clone();
                                                copy_name = self.lib.unique_frame_copy_name(&src_name, &frame_names);
                                            }
                                        }
                                    });
                                ui.label("New frame name:");
                                ui.add(egui::TextEdit::singleline(&mut copy_name).desired_width(170.0));
                                if ui
                                    .add_enabled(!copy_name.trim().is_empty(), egui::Button::new("Create Copy"))
                                    .clicked()
                                {
                                    act_open_copy_confirm = Some((src_name.clone(), copy_name.trim().to_string()));
                                    close_prompt = true;
                                }
                                if ui.button("Cancel").clicked() {
                                    close_prompt = true;
                                }
                            });
                        });
                    self.frame_ed.copy_prompt = if close_prompt { None } else { Some((src_name, copy_name)) };
                }

                ui.separator();

                // ── Top Bar 2: Interactive Drawing, Attribute Placement & Import Toolbar ──
                ui.horizontal_wrapped(|ui| {
                    for (t, lbl, tip) in [
                        (FrameTool::Select, "Select / Move", "Click to select, drag to move, drag corner handles to resize (Del = delete, Ctrl+D = duplicate)"),
                        (FrameTool::PlaceAttr, "+ Attribute", "Pick a sheet/project attribute and click on the frame to place it"),
                        (FrameTool::AddCell, "+ Box / Cell", "Drag on the canvas to draw a framed cell box (title-block cell or cover box)"),
                        (FrameTool::AddText, "+ Free Text", "Click on the canvas to place a static label or multi-line note"),
                        (FrameTool::Line, "Line", "Drag to draw a line on the plot frame"),
                        (FrameTool::Rect, "Rect", "Drag to draw a rectangle on the plot frame"),
                        (FrameTool::Circle, "Circle", "Drag from center to draw a circle on the plot frame"),
                        (FrameTool::Poly, "Polyline", "Click vertices to draw a polyline; double-click or click Finish Poly to complete"),
                    ] {
                        if ui.selectable_label(self.frame_ed.tool == t, lbl).on_hover_text(tip).clicked() {
                            self.frame_ed.tool = t;
                            self.frame_ed.poly_pts.clear();
                        }
                    }

                    ui.separator();
                    if ui
                        .button("Import Image…")
                        .on_hover_text("Import a PNG or JPEG raster image (logo, stamp, diagram) onto the plot frame")
                        .clicked()
                    {
                        act_pick_img = true;
                    }
                    if ui
                        .button("Import DXF…")
                        .on_hover_text("Import an ASCII AutoCAD DXF vector drawing onto the plot frame")
                        .clicked()
                    {
                        act_pick_dxf = true;
                    }

                    ui.separator();
                    if ui
                        .add_enabled(!self.frame_ed.undo_stack.is_empty(), egui::Button::new("Undo"))
                        .on_hover_text("Undo frame edit (Ctrl+Z)")
                        .clicked()
                    {
                        self.frame_ed.undo();
                    }
                    if ui
                        .add_enabled(!self.frame_ed.redo_stack.is_empty(), egui::Button::new("Redo"))
                        .on_hover_text("Redo frame edit (Ctrl+Y)")
                        .clicked()
                    {
                        self.frame_ed.redo();
                    }
                    if ui
                        .add_enabled(self.frame_ed.sel.is_some(), egui::Button::new("Duplicate"))
                        .on_hover_text("Duplicate selected item (Ctrl+D)")
                        .clicked()
                    {
                        self.frame_ed.duplicate_selected();
                    }
                    if ui
                        .add_enabled(self.frame_ed.sel.is_some(), egui::Button::new("Delete"))
                        .on_hover_text("Delete selected item (Del)")
                        .clicked()
                    {
                        self.frame_ed.delete_selected();
                    }
                });

                // ── Top Bar 3: Context controls (Attribute picker when PlaceAttr active, View toggles, Snap/Zoom) ──
                ui.horizontal_wrapped(|ui| {
                    ui.label("View:");
                    if ui.selectable_label(!self.frame_ed.cover_mode, "Schematic / Report").clicked() {
                        self.frame_ed.cover_mode = false;
                        self.frame_ed.sel = None;
                    }
                    if ui.selectable_label(self.frame_ed.cover_mode, "Cover Sheet").clicked() {
                        self.frame_ed.cover_mode = true;
                        self.frame_ed.sel = None;
                    }
                    ui.separator();
                    ui.checkbox(&mut self.frame_ed.expand_preview, "Live values")
                        .on_hover_text("Toggle between raw {placeholder} tags and expanded sheet/project values");
                    ui.checkbox(&mut self.frame_ed.show_grid, "Grid");
                    ui.label("Snap:");
                    ui.add(egui::DragValue::new(&mut self.frame_ed.snap_mm).speed(0.1).range(0.0..=20.0).suffix(" mm"));
                    if ui.button("Fit").on_hover_text("Fit entire plot frame in canvas").clicked() {
                        self.frame_ed.need_fit = true;
                    }

                    if self.frame_ed.tool == FrameTool::PlaceAttr {
                        ui.separator();
                        ui.strong("Attribute:");
                        egui::ComboBox::from_id_salt("fe_attr_pick")
                            .width(180.0)
                            .selected_text(&self.frame_ed.attr_token)
                            .show_ui(ui, |ui| {
                                for (cat, items) in ATTR_PALETTE {
                                    ui.strong(*cat);
                                    for (tok, desc) in *items {
                                        if ui
                                            .selectable_label(self.frame_ed.attr_token == *tok, format!("{tok}  — {desc}"))
                                            .clicked()
                                        {
                                            self.frame_ed.attr_token = (*tok).to_string();
                                        }
                                    }
                                    ui.separator();
                                }
                                ui.strong("Project Custom Attributes");
                                for k in self.project.attributes.keys() {
                                    let tok = format!("{{attr:{k}}}");
                                    if ui.selectable_label(self.frame_ed.attr_token == tok, &tok).clicked() {
                                        self.frame_ed.attr_token = tok;
                                    }
                                }
                            });
                        ui.add(egui::TextEdit::singleline(&mut self.frame_ed.attr_token).desired_width(120.0));
                        ui.checkbox(&mut self.frame_ed.place_as_cell, "Framed box")
                            .on_hover_text("Place inside a framed cell box instead of standalone attribute text");
                    } else if self.frame_ed.tool == FrameTool::Poly {
                        ui.separator();
                        ui.checkbox(&mut self.frame_ed.poly_closed, "Closed");
                        if ui
                            .add_enabled(self.frame_ed.poly_pts.len() >= 2, egui::Button::new("Finish Poly"))
                            .clicked()
                        {
                            let pts = std::mem::take(&mut self.frame_ed.poly_pts);
                            self.frame_ed.push_undo();
                            let idx = self.frame_ed.draft.graphics.len();
                            self.frame_ed.draft.graphics.push(FrameGraphic::Poly {
                                pts,
                                closed: self.frame_ed.poly_closed,
                                width: self.frame_ed.stroke_width,
                                style: self.frame_ed.stroke_style,
                                color: self.frame_ed.use_stroke_color.then_some(self.frame_ed.stroke_color),
                                fill: (self.frame_ed.poly_closed && self.frame_ed.use_fill_color)
                                    .then_some(self.frame_ed.fill_color),
                                scope: self.frame_ed.active_scope(),
                            });
                            self.frame_ed.sel = Some(FrameItemSel::Graphic(idx));
                            self.frame_ed.status = "Placed polyline".into();
                        }
                    }
                });

                ui.separator();

                // ── Bottom Status Bar inside Dialog ──
                egui::Panel::bottom("fe_status_bar").exact_size(22.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let coord_txt = match self.frame_ed.mouse_mm {
                            Some([x, y]) => format!("({x:6.1}, {y:6.1}) mm"),
                            None => "(  --- ,   --- ) mm".into(),
                        };
                        ui.monospace(coord_txt);
                        ui.separator();
                        ui.label(
                            egui::RichText::new(format!(
                                "{}  [{} · {:.0}×{:.0} mm · Zoom {:.0}%]",
                                self.frame_ed.status,
                                self.frame_ed.draft.paper.name(),
                                self.frame_ed.draft.size()[0],
                                self.frame_ed.draft.size()[1],
                                self.frame_ed.zoom * 100.0
                            ))
                            .small(),
                        );
                    });
                });

                // ── Right Panel: Property Inspector, Frame Setup, Cells Table & Project Attributes ──
                egui::Panel::right("fe_right_panel")
                    .default_size(335.0)
                    .min_size(270.0)
                    .resizable(true)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.frame_ed.right_tab, FrameInspectorTab::Inspector, "Inspector");
                            ui.selectable_value(&mut self.frame_ed.right_tab, FrameInspectorTab::Setup, "Setup & Import");
                            ui.selectable_value(&mut self.frame_ed.right_tab, FrameInspectorTab::CellsTable, "Cells List");
                            ui.selectable_value(&mut self.frame_ed.right_tab, FrameInspectorTab::ProjectAttrs, "Proj. Attrs");
                        });
                        ui.separator();
                        egui::ScrollArea::vertical().id_salt("fe_right_scroll").auto_shrink([false, false]).show(ui, |ui| {
                            match self.frame_ed.right_tab {
                                FrameInspectorTab::Inspector => {
                                    self.draw_frame_inspector(ui);
                                }
                                FrameInspectorTab::Setup => {
                                    self.draw_frame_setup_tab(ui, &mut logo_pick, &mut logo_clear, &mut act_pick_img, &mut act_pick_dxf);
                                }
                                FrameInspectorTab::CellsTable => {
                                    self.draw_frame_cells_table(ui);
                                }
                                FrameInspectorTab::ProjectAttrs => {
                                    self.draw_frame_project_attrs(ui);
                                }
                            }
                        });
                    });

                // ── Central Interactive 2D Plot Frame Canvas ──
                egui::CentralPanel::default().show(ui, |ui| {
                    self.draw_frame_canvas(ui);
                });
            });

        // ── Execute Deferred Actions ──
        if let Some(name) = act_load_frame {
            if let Some(found) = self.resolve_frame_by_name(&name) {
                self.frame_ed.push_undo();
                self.frame_ed.draft = found;
                self.frame_ed.sel = None;
                self.frame_ed.need_fit = true;
                self.frame_ed.status = format!("Loaded frame '{name}'");
            }
        }
        if let Some((src_name, copy_name)) = act_open_copy_confirm {
            let mut base = self
                .resolve_frame_by_name(&src_name)
                .unwrap_or_else(|| self.frame_ed.draft.clone());
            base.name = copy_name.clone();
            if base.description.is_empty() {
                base.description = format!("Copy of {src_name}");
            }
            self.frame_ed.push_undo();
            self.frame_ed.draft = base.clone();
            self.frame_ed.sel = None;
            self.frame_ed.need_fit = true;
            // Save copy into library & project library immediately so it's selectable right away without touching original!
            self.lib.save_frame(base.clone());
            self.project.library.save_frame(base);
            self.save_library();
            self.project.touch();
            self.frame_ed.status =
                format!("Opened '{src_name}' as new copy '{copy_name}' (original preserved)");
            self.log(format!(
                "I - Created plot frame copy '{copy_name}' from '{src_name}'"
            ));
        }
        if act_save_to_lib {
            if self.frame_ed.draft.name.trim().is_empty() {
                self.frame_ed.draft.name = "Custom Frame".into();
            }
            let f = self.frame_ed.draft.clone();
            let name = f.name.clone();
            self.lib.save_frame(f.clone());
            self.project.library.save_frame(f);
            self.save_library();
            self.project.touch();
            self.frame_ed.status = format!("Saved plot frame '{name}' to library");
            self.log(format!("I - Plot frame '{name}' saved to library"));
        }
        if act_apply_project {
            self.checkpoint();
            let prev_paper = self.project.frame.paper;
            let prev_th = self.project.frame.title_h;
            let prev_tpl = self.project.frame.template;
            let f = self.frame_ed.draft.clone();
            let name = f.name.clone();
            if f.template == FrameTemplate::Utility {
                for (k, v) in utility_attributes() {
                    self.project
                        .attributes
                        .entry(k.to_string())
                        .or_insert_with(|| v.to_string());
                }
            }
            self.project.library.save_frame(f.clone());
            self.project.frame = f.clone();
            self.project.touch();
            if f.paper != prev_paper || f.title_h != prev_th || f.template != prev_tpl {
                self.sync_report_sheets_after_frame_change();
            }
            self.frame_ed.status = format!("Applied '{name}' as project default plot frame");
            self.log(format!("I - Applied plot frame '{name}' to project"));
        }
        if act_assign_sheet {
            if self.frame_ed.draft.name.trim().is_empty() {
                self.frame_ed.draft.name = "Custom Frame".into();
            }
            let f = self.frame_ed.draft.clone();
            let fname = f.name.clone();
            self.checkpoint();
            self.lib.save_frame(f.clone());
            self.project.library.save_frame(f.clone());
            if let Some(sh) = self
                .project
                .sheets
                .iter_mut()
                .find(|s| s.id == cur_sheet_id)
            {
                sh.frame_name = Some(fname.clone());
                sh.paper = Some(f.paper);
            }
            self.project.touch();
            self.need_fit = true;
            self.frame_ed.status = format!("Assigned frame '{fname}' to {cur_sheet_label}");
            self.log(format!(
                "I - Assigned plot frame '{fname}' to {cur_sheet_label}"
            ));
        }
        if act_pick_img {
            self.pick_frame_image();
        }
        if act_pick_dxf {
            self.pick_frame_dxf();
        }
        if let Some(k) = logo_pick {
            self.pick_logo(k);
        }
        if let Some(k) = logo_clear {
            self.checkpoint();
            self.project.logos.remove(k);
            self.project.touch();
        }

        if !open {
            self.show_frame_editor = false;
            self.frame_cp = false;
        }
    }

    fn draw_frame_inspector(&mut self, ui: &mut egui::Ui) {
        let Some(sel) = self.frame_ed.sel else {
            ui.label(egui::RichText::new("Nothing selected.").strong());
            ui.add_space(4.0);
            ui.label("• Click any title-block cell, attribute, graphic, logo image, or DXF group on the canvas to inspect & move it.");
            ui.label("• Drag the blue corner handles on a selected box, image, or DXF group to resize it.");
            ui.label("• Use '+ Attribute' on the toolbar to click-place sheet & project attributes ({sheet}, {title}, {page}, {attr:…}).");
            ui.separator();
            ui.strong("Default New Graphic / Text Style");
            egui::Grid::new("fe_def_style")
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("Line width (mm)");
                    ui.add(
                        egui::DragValue::new(&mut self.frame_ed.stroke_width)
                            .speed(0.05)
                            .range(0.08..=5.0),
                    );
                    ui.end_row();
                    ui.label("Line style");
                    egui::ComboBox::from_id_salt("fe_def_lstyle")
                        .selected_text(self.frame_ed.stroke_style.label())
                        .show_ui(ui, |ui| {
                            for st in LineStyle::ALL {
                                ui.selectable_value(
                                    &mut self.frame_ed.stroke_style,
                                    st,
                                    st.label(),
                                );
                            }
                        });
                    ui.end_row();
                    ui.label("Text height (mm)");
                    ui.add(
                        egui::DragValue::new(&mut self.frame_ed.text_size)
                            .speed(0.1)
                            .range(0.8..=30.0),
                    );
                    ui.end_row();
                });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.frame_ed.use_stroke_color, "Custom ink");
                if self.frame_ed.use_stroke_color {
                    let mut c = Color32::from_rgb(
                        self.frame_ed.stroke_color[0],
                        self.frame_ed.stroke_color[1],
                        self.frame_ed.stroke_color[2],
                    );
                    if ui.color_edit_button_srgba(&mut c).changed() {
                        self.frame_ed.stroke_color = [c.r(), c.g(), c.b()];
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.frame_ed.use_fill_color, "Fill shapes");
                if self.frame_ed.use_fill_color {
                    let mut c = Color32::from_rgb(
                        self.frame_ed.fill_color[0],
                        self.frame_ed.fill_color[1],
                        self.frame_ed.fill_color[2],
                    );
                    if ui.color_edit_button_srgba(&mut c).changed() {
                        self.frame_ed.fill_color = [c.r(), c.g(), c.b()];
                    }
                }
            });
            return;
        };

        let before = self.frame_ed.draft.clone();
        let mut changed = false;
        let mut explode_idx: Option<usize> = None;

        match sel {
            FrameItemSel::TitleCell(i) | FrameItemSel::CoverCell(i) => {
                let is_cover = matches!(sel, FrameItemSel::CoverCell(_));
                ui.strong(if is_cover {
                    format!("Cover Sheet Cell #{}", i + 1)
                } else {
                    format!("Title-Block Cell #{}", i + 1)
                });
                let cells = if is_cover {
                    &mut self.frame_ed.draft.cover_cells
                } else {
                    &mut self.frame_ed.draft.cells
                };
                if let Some(c) = cells.get_mut(i) {
                    egui::Grid::new("fe_insp_cell")
                        .num_columns(2)
                        .spacing([8.0, 4.0])
                        .show(ui, |ui| {
                            ui.label("Header label:");
                            changed |= ui.text_edit_singleline(&mut c.label).changed();
                            ui.end_row();
                            ui.label("Insert attribute:");
                            egui::ComboBox::from_id_salt("fe_cell_ins_attr")
                                .width(175.0)
                                .selected_text("Choose {placeholder}…")
                                .show_ui(ui, |ui| {
                                    for (cat, items) in ATTR_PALETTE {
                                        ui.strong(*cat);
                                        for (tok, desc) in *items {
                                            if ui
                                                .selectable_label(false, format!("{tok}  ({desc})"))
                                                .clicked()
                                            {
                                                if c.value.is_empty() {
                                                    c.value = (*tok).to_string();
                                                } else {
                                                    c.value.push(' ');
                                                    c.value.push_str(tok);
                                                }
                                                changed = true;
                                            }
                                        }
                                        ui.separator();
                                    }
                                    for k in self.project.attributes.keys() {
                                        let tok = format!("{{attr:{k}}}");
                                        if ui.selectable_label(false, &tok).clicked() {
                                            if c.value.is_empty() {
                                                c.value = tok;
                                            } else {
                                                c.value.push(' ');
                                                c.value.push_str(&tok);
                                            }
                                            changed = true;
                                        }
                                    }
                                });
                            ui.end_row();
                            ui.label("Value / text:");
                            changed |= ui
                                .add(
                                    egui::TextEdit::multiline(&mut c.value)
                                        .desired_rows(3)
                                        .desired_width(185.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label(if is_cover {
                                "X (sheet mm):"
                            } else {
                                "X (title-block mm):"
                            });
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut c.x)
                                        .speed(0.5)
                                        .range(-200.0..=1500.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label(if is_cover {
                                "Y (sheet mm):"
                            } else {
                                "Y (title-block mm):"
                            });
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut c.y)
                                        .speed(0.5)
                                        .range(-200.0..=1500.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Width (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut c.w)
                                        .speed(0.5)
                                        .range(1.0..=1500.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Height (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut c.h)
                                        .speed(0.5)
                                        .range(1.0..=1500.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Text height (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut c.size)
                                        .speed(0.1)
                                        .range(0.8..=25.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Alignment:");
                            changed |= ui.checkbox(&mut c.center, "Centred").changed();
                            ui.end_row();
                        });
                    changed |= edit_opt_rgb(ui, "Fill colour", &mut c.fill, [236, 240, 246]);
                    changed |= edit_opt_rgb(ui, "Text colour", &mut c.ink, [0, 0, 0]);
                }
            }
            FrameItemSel::Text(i) => {
                ui.strong(format!("Placed Attribute / Text #{}", i + 1));
                if let Some(t) = self.frame_ed.draft.texts.get_mut(i) {
                    egui::Grid::new("fe_insp_txt")
                        .num_columns(2)
                        .spacing([8.0, 4.0])
                        .show(ui, |ui| {
                            ui.label("Quick attribute:");
                            egui::ComboBox::from_id_salt("fe_txt_ins_attr")
                                .width(175.0)
                                .selected_text("Replace / append…")
                                .show_ui(ui, |ui| {
                                    for (cat, items) in ATTR_PALETTE {
                                        ui.strong(*cat);
                                        for (tok, desc) in *items {
                                            if ui
                                                .selectable_label(
                                                    t.text == *tok,
                                                    format!("{tok}  ({desc})"),
                                                )
                                                .clicked()
                                            {
                                                t.text = (*tok).to_string();
                                                changed = true;
                                            }
                                        }
                                        ui.separator();
                                    }
                                    for k in self.project.attributes.keys() {
                                        let tok = format!("{{attr:{k}}}");
                                        if ui.selectable_label(t.text == tok, &tok).clicked() {
                                            t.text = tok;
                                            changed = true;
                                        }
                                    }
                                });
                            ui.end_row();
                            ui.label("Text / {attr}:");
                            changed |= ui
                                .add(
                                    egui::TextEdit::multiline(&mut t.text)
                                        .desired_rows(3)
                                        .desired_width(185.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("X (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut t.x)
                                        .speed(0.5)
                                        .range(-100.0..=1500.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Y (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut t.y)
                                        .speed(0.5)
                                        .range(-100.0..=1500.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Font height (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut t.size)
                                        .speed(0.1)
                                        .range(0.8..=40.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Horizontal align:");
                            egui::ComboBox::from_id_salt("fe_txt_align")
                                .selected_text(format!("{:?}", t.align))
                                .show_ui(ui, |ui| {
                                    changed |= ui
                                        .selectable_value(&mut t.align, Align::Left, "Left")
                                        .changed();
                                    changed |= ui
                                        .selectable_value(&mut t.align, Align::Center, "Center")
                                        .changed();
                                    changed |= ui
                                        .selectable_value(&mut t.align, Align::Right, "Right")
                                        .changed();
                                });
                            ui.end_row();
                            ui.label("Orientation:");
                            changed |= ui.checkbox(&mut t.vertical, "Vertical (90° CCW)").changed();
                            ui.end_row();
                            ui.label("Show on:");
                            egui::ComboBox::from_id_salt("fe_txt_scope")
                                .selected_text(t.scope.label())
                                .show_ui(ui, |ui| {
                                    for sc in FrameScope::ALL {
                                        changed |= ui
                                            .selectable_value(&mut t.scope, sc, sc.label())
                                            .changed();
                                    }
                                });
                            ui.end_row();
                        });
                    changed |= edit_opt_rgb(ui, "Custom colour", &mut t.color, [0, 0, 0]);
                }
            }
            FrameItemSel::Graphic(i) => {
                ui.strong(format!("Frame Graphic #{}", i + 1));
                if let Some(g) = self.frame_ed.draft.graphics.get_mut(i) {
                    match g {
                        FrameGraphic::Line {
                            a,
                            b,
                            width,
                            style,
                            color,
                            scope,
                        } => {
                            egui::Grid::new("fe_insp_gline")
                                .num_columns(2)
                                .spacing([8.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label("Start X / Y (mm):");
                                    ui.horizontal(|ui| {
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut a[0]).speed(0.5))
                                            .changed();
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut a[1]).speed(0.5))
                                            .changed();
                                    });
                                    ui.end_row();
                                    ui.label("End X / Y (mm):");
                                    ui.horizontal(|ui| {
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut b[0]).speed(0.5))
                                            .changed();
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut b[1]).speed(0.5))
                                            .changed();
                                    });
                                    ui.end_row();
                                    ui.label("Line width (mm):");
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut *width)
                                                .speed(0.05)
                                                .range(0.08..=5.0),
                                        )
                                        .changed();
                                    ui.end_row();
                                    ui.label("Line style:");
                                    egui::ComboBox::from_id_salt("fe_gl_st")
                                        .selected_text(style.label())
                                        .show_ui(ui, |ui| {
                                            for st in LineStyle::ALL {
                                                changed |= ui
                                                    .selectable_value(style, st, st.label())
                                                    .changed();
                                            }
                                        });
                                    ui.end_row();
                                    ui.label("Show on:");
                                    egui::ComboBox::from_id_salt("fe_gl_sc")
                                        .selected_text(scope.label())
                                        .show_ui(ui, |ui| {
                                            for sc in FrameScope::ALL {
                                                changed |= ui
                                                    .selectable_value(scope, sc, sc.label())
                                                    .changed();
                                            }
                                        });
                                    ui.end_row();
                                });
                            changed |= edit_opt_rgb(ui, "Line colour", color, [0, 0, 0]);
                        }
                        FrameGraphic::Rect {
                            a,
                            b,
                            width,
                            style,
                            color,
                            fill,
                            scope,
                        } => {
                            egui::Grid::new("fe_insp_grect")
                                .num_columns(2)
                                .spacing([8.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label("Top-left X / Y:");
                                    ui.horizontal(|ui| {
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut a[0]).speed(0.5))
                                            .changed();
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut a[1]).speed(0.5))
                                            .changed();
                                    });
                                    ui.end_row();
                                    ui.label("Bottom-right X / Y:");
                                    ui.horizontal(|ui| {
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut b[0]).speed(0.5))
                                            .changed();
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut b[1]).speed(0.5))
                                            .changed();
                                    });
                                    ui.end_row();
                                    ui.label("Line width (mm):");
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut *width)
                                                .speed(0.05)
                                                .range(0.08..=5.0),
                                        )
                                        .changed();
                                    ui.end_row();
                                    ui.label("Line style:");
                                    egui::ComboBox::from_id_salt("fe_gr_st")
                                        .selected_text(style.label())
                                        .show_ui(ui, |ui| {
                                            for st in LineStyle::ALL {
                                                changed |= ui
                                                    .selectable_value(style, st, st.label())
                                                    .changed();
                                            }
                                        });
                                    ui.end_row();
                                    ui.label("Show on:");
                                    egui::ComboBox::from_id_salt("fe_gr_sc")
                                        .selected_text(scope.label())
                                        .show_ui(ui, |ui| {
                                            for sc in FrameScope::ALL {
                                                changed |= ui
                                                    .selectable_value(scope, sc, sc.label())
                                                    .changed();
                                            }
                                        });
                                    ui.end_row();
                                });
                            changed |= edit_opt_rgb(ui, "Outline colour", color, [0, 0, 0]);
                            changed |= edit_opt_rgb(ui, "Fill colour", fill, [236, 240, 246]);
                        }
                        FrameGraphic::Circle {
                            c,
                            r,
                            width,
                            style,
                            color,
                            fill,
                            scope,
                        } => {
                            egui::Grid::new("fe_insp_gcirc")
                                .num_columns(2)
                                .spacing([8.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label("Center X / Y:");
                                    ui.horizontal(|ui| {
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut c[0]).speed(0.5))
                                            .changed();
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut c[1]).speed(0.5))
                                            .changed();
                                    });
                                    ui.end_row();
                                    ui.label("Radius (mm):");
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut *r)
                                                .speed(0.2)
                                                .range(0.2..=800.0),
                                        )
                                        .changed();
                                    ui.end_row();
                                    ui.label("Line width (mm):");
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut *width)
                                                .speed(0.05)
                                                .range(0.08..=5.0),
                                        )
                                        .changed();
                                    ui.end_row();
                                    ui.label("Line style:");
                                    egui::ComboBox::from_id_salt("fe_gc_st")
                                        .selected_text(style.label())
                                        .show_ui(ui, |ui| {
                                            for st in LineStyle::ALL {
                                                changed |= ui
                                                    .selectable_value(style, st, st.label())
                                                    .changed();
                                            }
                                        });
                                    ui.end_row();
                                    ui.label("Show on:");
                                    egui::ComboBox::from_id_salt("fe_gc_sc")
                                        .selected_text(scope.label())
                                        .show_ui(ui, |ui| {
                                            for sc in FrameScope::ALL {
                                                changed |= ui
                                                    .selectable_value(scope, sc, sc.label())
                                                    .changed();
                                            }
                                        });
                                    ui.end_row();
                                });
                            changed |= edit_opt_rgb(ui, "Outline colour", color, [0, 0, 0]);
                            changed |= edit_opt_rgb(ui, "Fill colour", fill, [236, 240, 246]);
                        }
                        FrameGraphic::Poly {
                            pts,
                            closed,
                            width,
                            style,
                            color,
                            fill,
                            scope,
                        } => {
                            ui.label(format!("Polyline ({} vertices)", pts.len()));
                            egui::Grid::new("fe_insp_gpoly")
                                .num_columns(2)
                                .spacing([8.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label("Closed polygon:");
                                    changed |= ui.checkbox(closed, "Closed").changed();
                                    ui.end_row();
                                    ui.label("Line width (mm):");
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut *width)
                                                .speed(0.05)
                                                .range(0.08..=5.0),
                                        )
                                        .changed();
                                    ui.end_row();
                                    ui.label("Line style:");
                                    egui::ComboBox::from_id_salt("fe_gp_st")
                                        .selected_text(style.label())
                                        .show_ui(ui, |ui| {
                                            for st in LineStyle::ALL {
                                                changed |= ui
                                                    .selectable_value(style, st, st.label())
                                                    .changed();
                                            }
                                        });
                                    ui.end_row();
                                    ui.label("Show on:");
                                    egui::ComboBox::from_id_salt("fe_gp_sc")
                                        .selected_text(scope.label())
                                        .show_ui(ui, |ui| {
                                            for sc in FrameScope::ALL {
                                                changed |= ui
                                                    .selectable_value(scope, sc, sc.label())
                                                    .changed();
                                            }
                                        });
                                    ui.end_row();
                                });
                            changed |= edit_opt_rgb(ui, "Outline colour", color, [0, 0, 0]);
                            if *closed {
                                changed |= edit_opt_rgb(ui, "Fill colour", fill, [236, 240, 246]);
                            }
                        }
                    }
                }
            }
            FrameItemSel::Image(i) => {
                ui.strong(format!("Embedded Image #{}", i + 1));
                if let Some(im) = self.frame_ed.draft.images.get_mut(i) {
                    let aspect =
                        (im.image.height as f32 / im.image.width.max(1) as f32).clamp(0.05, 20.0);
                    ui.label(format!(
                        "File: {} ({}×{} px)",
                        im.name, im.image.width, im.image.height
                    ));
                    egui::Grid::new("fe_insp_img")
                        .num_columns(2)
                        .spacing([8.0, 4.0])
                        .show(ui, |ui| {
                            ui.label("X (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut im.x)
                                        .speed(0.5)
                                        .range(-200.0..=1500.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Y (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut im.y)
                                        .speed(0.5)
                                        .range(-200.0..=1500.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Width (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut im.w)
                                        .speed(0.5)
                                        .range(1.0..=1200.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Height (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut im.h)
                                        .speed(0.5)
                                        .range(1.0..=1200.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Show on:");
                            egui::ComboBox::from_id_salt("fe_im_sc")
                                .selected_text(im.scope.label())
                                .show_ui(ui, |ui| {
                                    for sc in FrameScope::ALL {
                                        changed |= ui
                                            .selectable_value(&mut im.scope, sc, sc.label())
                                            .changed();
                                    }
                                });
                            ui.end_row();
                        });
                    if ui.button("Lock Aspect Ratio to Width").clicked() {
                        im.h = round2((im.w * aspect).max(1.0));
                        changed = true;
                    }
                }
            }
            FrameItemSel::Dxf(i) => {
                ui.strong(format!("Imported DXF Group #{}", i + 1));
                if let Some(dg) = self.frame_ed.draft.dxf_groups.get_mut(i) {
                    let nat = dg.natural_size();
                    let aspect = (nat[1] / nat[0].max(0.1)).clamp(0.02, 50.0);
                    ui.label(format!(
                        "{} ({} shapes, {} texts)",
                        dg.name,
                        dg.graphics.len(),
                        dg.texts.len()
                    ));
                    egui::Grid::new("fe_insp_dxf")
                        .num_columns(2)
                        .spacing([8.0, 4.0])
                        .show(ui, |ui| {
                            ui.label("X (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut dg.x)
                                        .speed(0.5)
                                        .range(-500.0..=2000.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Y (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut dg.y)
                                        .speed(0.5)
                                        .range(-500.0..=2000.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Width (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut dg.w)
                                        .speed(0.5)
                                        .range(1.0..=2000.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Height (mm):");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut dg.h)
                                        .speed(0.5)
                                        .range(1.0..=2000.0),
                                )
                                .changed();
                            ui.end_row();
                            ui.label("Show on:");
                            egui::ComboBox::from_id_salt("fe_dxf_sc")
                                .selected_text(dg.scope.label())
                                .show_ui(ui, |ui| {
                                    for sc in FrameScope::ALL {
                                        changed |= ui
                                            .selectable_value(&mut dg.scope, sc, sc.label())
                                            .changed();
                                    }
                                });
                            ui.end_row();
                        });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Keep Aspect").clicked() {
                            dg.h = round2((dg.w * aspect).max(1.0));
                            changed = true;
                        }
                        if ui.button("1:1 Natural mm").clicked() {
                            dg.w = round2(nat[0]);
                            dg.h = round2(nat[1]);
                            changed = true;
                        }
                        if ui
                            .button("Explode DXF")
                            .on_hover_text("Convert DXF group into individual editable lines, polylines, circles, and texts")
                            .clicked()
                        {
                            explode_idx = Some(i);
                        }
                    });
                }
            }
        }

        if changed {
            self.frame_ed.push_undo_state(before);
        }
        if let Some(idx) = explode_idx {
            self.frame_ed.explode_dxf(idx);
        }
    }

    fn draw_frame_setup_tab(
        &mut self,
        ui: &mut egui::Ui,
        logo_pick: &mut Option<&'static str>,
        logo_clear: &mut Option<&'static str>,
        act_pick_img: &mut bool,
        act_pick_dxf: &mut bool,
    ) {
        let before = self.frame_ed.draft.clone();
        let mut changed = false;
        let mut paper_changed = false;

        ui.strong("Sheet Format & Reference Grid");
        egui::Grid::new("fe_setup_grid")
            .num_columns(2)
            .spacing([10.0, 5.0])
            .show(ui, |ui| {
                ui.label("Description:");
                changed |= ui
                    .text_edit_singleline(&mut self.frame_ed.draft.description)
                    .changed();
                ui.end_row();
                ui.label("Paper format:");
                let cur_p = self.frame_ed.draft.paper;
                egui::ComboBox::from_id_salt("fe_setup_paper")
                    .selected_text(format!(
                        "{} ({:.0}×{:.0} mm)",
                        cur_p.name(),
                        cur_p.size()[0],
                        cur_p.size()[1]
                    ))
                    .show_ui(ui, |ui| {
                        for p in Paper::ALL {
                            if ui
                                .selectable_value(
                                    &mut self.frame_ed.draft.paper,
                                    p,
                                    format!(
                                        "{} ({:.0}×{:.0} mm)",
                                        p.name(),
                                        p.size()[0],
                                        p.size()[1]
                                    ),
                                )
                                .changed()
                            {
                                changed = true;
                                paper_changed = true;
                            }
                        }
                    });
                ui.end_row();
                ui.label("Grid columns (1..n):");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.frame_ed.draft.columns).range(1..=40))
                    .changed();
                ui.end_row();
                ui.label("Grid rows (A..Z):");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.frame_ed.draft.rows).range(1..=26))
                    .changed();
                ui.end_row();
                ui.label("Title-block height (mm):");
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut self.frame_ed.draft.title_h)
                            .speed(0.5)
                            .range(0.0..=150.0),
                    )
                    .changed();
                ui.end_row();
                ui.label("Left strip width (mm):");
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut self.frame_ed.draft.strip_w)
                            .speed(0.2)
                            .range(0.0..=60.0),
                    )
                    .changed();
                ui.end_row();
                ui.label("Layout family:");
                let mut tpl = self.frame_ed.draft.template;
                egui::ComboBox::from_id_salt("fe_setup_tpl")
                    .width(180.0)
                    .selected_text(tpl.label())
                    .show_ui(ui, |ui| {
                        for x in FrameTemplate::ALL {
                            ui.selectable_value(&mut tpl, x, x.label());
                        }
                    });
                if tpl != self.frame_ed.draft.template {
                    let keep_name = self.frame_ed.draft.name.clone();
                    self.frame_ed.draft = match tpl {
                        FrameTemplate::Classic => FrameDef {
                            name: keep_name,
                            paper: self.frame_ed.draft.paper,
                            ..FrameDef::default()
                        },
                        FrameTemplate::Utility => FrameDef {
                            name: keep_name,
                            ..FrameDef::utility()
                        },
                    };
                    self.frame_ed.sel = None;
                    paper_changed = true;
                    changed = true;
                }
                ui.end_row();
            });

        ui.horizontal_wrapped(|ui| {
            if ui.button("Reset to Standard Classic").clicked() {
                let keep_name = self.frame_ed.draft.name.clone();
                self.frame_ed.draft = FrameDef {
                    name: keep_name,
                    ..FrameDef::default()
                };
                self.frame_ed.sel = None;
                paper_changed = true;
                changed = true;
            }
            if ui
                .button("Clear All Cells (Blank DXF/Custom Frame)")
                .clicked()
            {
                self.frame_ed.draft.cells.clear();
                self.frame_ed.draft.title_h = 0.0;
                self.frame_ed.draft.strip_w = 0.0;
                self.frame_ed.sel = None;
                changed = true;
            }
        });

        if changed {
            self.frame_ed.push_undo_state(before);
        }
        if paper_changed {
            self.frame_ed.need_fit = true;
        }

        ui.separator();
        ui.strong("Import CAD (DXF) & Raster Images");
        ui.label(egui::RichText::new("Import an existing company DXF border/title-block or PNG/JPEG logo directly onto the frame:").small());
        egui::Grid::new("fe_dxf_opts")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("DXF scale factor:");
                ui.add(
                    egui::DragValue::new(&mut self.frame_ed.dxf_unit_scale)
                        .speed(0.05)
                        .range(0.001..=1000.0),
                );
                ui.end_row();
                ui.label("Fit DXF to border:");
                ui.checkbox(
                    &mut self.frame_ed.dxf_fit_to_frame,
                    "Auto-fit into paper border",
                );
                ui.end_row();
            });
        ui.horizontal(|ui| {
            if ui.button("Import DXF File…").clicked() {
                *act_pick_dxf = true;
            }
            if ui.button("Import Image (PNG/JPEG)…").clicked() {
                *act_pick_img = true;
            }
        });

        ui.separator();
        ui.strong("Project Logo Slots ({logo:Company} / {logo:Client})");
        for key in ["Company", "Client"] {
            ui.horizontal(|ui| {
                let has = self.project.logos.contains_key(key);
                ui.label(format!("{key} logo:"));
                if ui
                    .button(if has { "Replace…" } else { "Load Image…" })
                    .clicked()
                {
                    *logo_pick = Some(key);
                }
                if ui.add_enabled(has, egui::Button::new("Clear")).clicked() {
                    *logo_clear = Some(key);
                }
            });
        }
    }

    fn draw_frame_cells_table(&mut self, ui: &mut egui::Ui) {
        let before = self.frame_ed.draft.clone();
        let mut changed = false;
        let is_cover = self.frame_ed.cover_mode;
        ui.label(
            egui::RichText::new(if is_cover {
                "Cover Sheet Cells (click row to select on canvas)"
            } else {
                "Title-Block Cells (click row to select on canvas)"
            })
            .strong(),
        );

        let title_w = self.frame_ed.draft.title_w();
        let title_h = self.frame_ed.draft.title_h;
        if ui.button("+ Add Cell").clicked() {
            let (x, y) = if is_cover {
                (30.0, 30.0)
            } else {
                (title_w, 0.0)
            };
            let cells = if is_cover {
                &mut self.frame_ed.draft.cover_cells
            } else {
                &mut self.frame_ed.draft.cells
            };
            let idx = cells.len();
            cells.push(FrameCell {
                x,
                y,
                w: 40.0,
                h: title_h.max(8.0),
                label: "Label".into(),
                value: "{title}".into(),
                size: 2.2,
                center: false,
                fill: None,
                ink: None,
            });
            self.frame_ed.sel = Some(if is_cover {
                FrameItemSel::CoverCell(idx)
            } else {
                FrameItemSel::TitleCell(idx)
            });
            changed = true;
        }
        ui.add_space(4.0);

        let cur_sel = self.frame_ed.sel;
        let mut new_sel = cur_sel;
        let mut del_idx = None;
        let cells = if is_cover {
            &mut self.frame_ed.draft.cover_cells
        } else {
            &mut self.frame_ed.draft.cells
        };
        egui::Grid::new("fe_cells_tbl")
            .striped(true)
            .num_columns(4)
            .spacing([4.0, 3.0])
            .show(ui, |ui| {
                ui.strong("#");
                ui.strong("Label");
                ui.strong("Value / {attr}");
                ui.strong("");
                ui.end_row();
                for (i, c) in cells.iter_mut().enumerate() {
                    let target = if is_cover {
                        FrameItemSel::CoverCell(i)
                    } else {
                        FrameItemSel::TitleCell(i)
                    };
                    if ui
                        .selectable_label(cur_sel == Some(target), format!("{}", i + 1))
                        .clicked()
                    {
                        new_sel = Some(target);
                    }
                    if ui
                        .add(egui::TextEdit::singleline(&mut c.label).desired_width(68.0))
                        .changed()
                    {
                        new_sel = Some(target);
                        changed = true;
                    }
                    let mut flat = c.value.replace('\n', "\\n");
                    if ui
                        .add(egui::TextEdit::singleline(&mut flat).desired_width(145.0))
                        .changed()
                    {
                        c.value = flat.replace("\\n", "\n");
                        new_sel = Some(target);
                        changed = true;
                    }
                    if ui.small_button("×").on_hover_text("Delete cell").clicked() {
                        del_idx = Some(i);
                    }
                    ui.end_row();
                }
            });
        if let Some(i) = del_idx {
            cells.remove(i);
            new_sel = None;
            changed = true;
        }
        self.frame_ed.sel = new_sel;
        if changed {
            self.frame_ed.push_undo_state(before);
        }
    }

    fn draw_frame_project_attrs(&mut self, ui: &mut egui::Ui) {
        ui.strong("Project Attributes ({attr:Name})");
        ui.label(egui::RichText::new("Values edited here update the project live.").small());
        ui.add_space(4.0);
        let keys: Vec<String> = self.project.attributes.keys().cloned().collect();
        let mut del_key: Option<String> = None;
        let mut place_tok: Option<String> = None;
        egui::Grid::new("fe_pattrs_grid")
            .striped(true)
            .num_columns(3)
            .spacing([6.0, 4.0])
            .show(ui, |ui| {
                for k in keys {
                    if ui
                        .small_button(&k)
                        .on_hover_text(format!("Click to place {{attr:{k}}} on the plot frame"))
                        .clicked()
                    {
                        place_tok = Some(format!("{{attr:{k}}}"));
                    }
                    if let Some(v) = self.project.attributes.get_mut(&k) {
                        if ui
                            .add(egui::TextEdit::singleline(v).desired_width(155.0))
                            .changed()
                        {
                            self.project.touch();
                        }
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text("Remove attribute")
                        .clicked()
                    {
                        del_key = Some(k);
                    }
                    ui.end_row();
                }
            });
        if let Some(k) = del_key {
            self.checkpoint();
            self.project.attributes.remove(&k);
            self.project.touch();
        }
        if let Some(tok) = place_tok {
            self.frame_ed.attr_token = tok.clone();
            self.frame_ed.tool = FrameTool::PlaceAttr;
            self.frame_ed.status = format!("Click on the frame canvas to place {tok}");
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.frame_ed.new_pattr_name)
                    .hint_text("New attribute name")
                    .desired_width(150.0),
            );
            if ui
                .add_enabled(
                    !self.frame_ed.new_pattr_name.trim().is_empty(),
                    egui::Button::new("Add"),
                )
                .clicked()
            {
                let k = self.frame_ed.new_pattr_name.trim().to_string();
                self.project.attributes.entry(k).or_default();
                self.project.touch();
                self.frame_ed.new_pattr_name.clear();
            }
        });
    }

    fn draw_frame_canvas(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(198, 203, 212));

        let paper_sz = self.frame_ed.draft.size();
        if self.frame_ed.need_fit && rect.width() > 40.0 && rect.height() > 40.0 {
            let zx = (rect.width() - 40.0) / paper_sz[0].max(1.0);
            let zy = (rect.height() - 40.0) / paper_sz[1].max(1.0);
            self.frame_ed.zoom = zx.min(zy).clamp(0.25, 20.0);
            self.frame_ed.pan = vec2(
                (rect.width() - paper_sz[0] * self.frame_ed.zoom) * 0.5,
                (rect.height() - paper_sz[1] * self.frame_ed.zoom) * 0.5,
            );
            self.frame_ed.need_fit = false;
        }

        // Pan & wheel zoom
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.1 {
                let factor = (scroll * 0.0025).exp();
                let old_z = self.frame_ed.zoom;
                let new_z = (old_z * factor).clamp(0.2, 30.0);
                if let Some(hp) = ui.input(|i| i.pointer.hover_pos()) {
                    let rel = hp - rect.min - self.frame_ed.pan;
                    self.frame_ed.pan -= rel * (new_z / old_z - 1.0);
                }
                self.frame_ed.zoom = new_z;
            }
            if ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Middle)) {
                self.frame_ed.need_fit = true;
            }
        }
        if resp.dragged_by(egui::PointerButton::Middle)
            || resp.dragged_by(egui::PointerButton::Secondary)
        {
            self.frame_ed.pan += resp.drag_delta();
        }

        let origin = rect.min + self.frame_ed.pan;
        let z = self.frame_ed.zoom;
        let to_screen = |q: [f32; 2]| -> Pos2 { origin + vec2(q[0] * z, q[1] * z) };
        let to_mm = |p: Pos2| -> [f32; 2] { [(p.x - origin.x) / z, (p.y - origin.y) / z] };

        self.frame_ed.mouse_mm = resp.hover_pos().map(to_mm);

        // Keyboard shortcuts when canvas or dialog is active (and no text field has focus)
        let text_focused =
            ui.ctx().memory(|m| m.focused().is_some()) && ui.ctx().egui_wants_keyboard_input();
        if !text_focused {
            if ui.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
                self.frame_ed.delete_selected();
            }
            if ui.input(|i| i.modifiers.command && i.key_pressed(Key::Z)) {
                self.frame_ed.undo();
            }
            if ui.input(|i| i.modifiers.command && i.key_pressed(Key::Y)) {
                self.frame_ed.redo();
            }
            if ui.input(|i| i.modifiers.command && i.key_pressed(Key::D)) {
                self.frame_ed.duplicate_selected();
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                if !self.frame_ed.poly_pts.is_empty() {
                    self.frame_ed.poly_pts.clear();
                } else if self.frame_ed.tool != FrameTool::Select {
                    self.frame_ed.tool = FrameTool::Select;
                } else {
                    self.frame_ed.sel = None;
                }
            }
            // Arrow-key nudging of selected element
            let step = if ui.input(|i| i.modifiers.shift) {
                5.0
            } else {
                self.frame_ed.snap_mm.max(0.5)
            };
            let mut nudge = [0.0f32, 0.0f32];
            if ui.input(|i| i.key_pressed(Key::ArrowLeft)) {
                nudge[0] -= step;
            }
            if ui.input(|i| i.key_pressed(Key::ArrowRight)) {
                nudge[0] += step;
            }
            if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                nudge[1] -= step;
            }
            if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                nudge[1] += step;
            }
            if (nudge[0] != 0.0 || nudge[1] != 0.0) && self.frame_ed.sel.is_some() {
                let sel = self.frame_ed.sel.unwrap();
                let base = self.frame_ed.draft.clone();
                self.frame_ed.push_undo_state(base.clone());
                self.frame_ed
                    .move_item_from_base(sel, &base, nudge[0], nudge[1]);
            }
        }

        // Draw white paper drop-shadow & background
        let paper_rect = Rect::from_min_max(to_screen([0.0, 0.0]), to_screen(paper_sz));
        painter.rect_filled(
            paper_rect.translate(vec2(4.0, 4.0)),
            0.0,
            Color32::from_black_alpha(45),
        );
        painter.rect_filled(paper_rect, 0.0, Color32::WHITE);
        painter.rect_stroke(
            paper_rect,
            0.0,
            Stroke::new(1.0, Color32::from_rgb(130, 135, 145)),
            StrokeKind::Outside,
        );

        // Optional millimetre snap/reference grid on paper
        if self.frame_ed.show_grid {
            let g_step = if z >= 3.5 {
                5.0
            } else if z >= 1.4 {
                10.0
            } else {
                20.0
            };
            let grid_col = Color32::from_rgb(236, 240, 246);
            let mut gx = g_step;
            while gx < paper_sz[0] {
                painter.line_segment(
                    [to_screen([gx, 0.0]), to_screen([gx, paper_sz[1]])],
                    Stroke::new(1.0, grid_col),
                );
                gx += g_step;
            }
            let mut gy = g_step;
            while gy < paper_sz[1] {
                painter.line_segment(
                    [to_screen([0.0, gy]), to_screen([paper_sz[0], gy])],
                    Stroke::new(1.0, grid_col),
                );
                gy += g_step;
            }
        }

        // Build preview `Sheet` matching `cover_mode` so live/placeholder rendering uses real sheet metadata
        let preview_sheet = self
            .project
            .sheet(self.cur_sheet)
            .cloned()
            .or_else(|| {
                self.project
                    .sheets
                    .iter()
                    .find(|s| (s.doc_type == DocType::Cover) == self.frame_ed.cover_mode)
                    .cloned()
            })
            .unwrap_or_else(|| Sheet {
                id: 1,
                name: if self.frame_ed.cover_mode {
                    "0".into()
                } else {
                    "1".into()
                },
                title: if self.frame_ed.cover_mode {
                    "Cover Sheet".into()
                } else {
                    "Power Circuit | Main Supply".into()
                },
                doc_type: self.frame_ed.active_doc_type(),
                hla: "A1".into(),
                loc: "CAB1".into(),
                issue: "A".into(),
                date: today(),
                drawn_by: "Engineer".into(),
                paper: Some(self.frame_ed.draft.paper),
                frame_name: None,
                characteristic: "Circuit diagram".into(),
                report: None,
                report_page: 0,
            });
        let mut preview_sheet = preview_sheet;
        preview_sheet.doc_type = self.frame_ed.active_doc_type();
        preview_sheet.paper = Some(self.frame_ed.draft.paper);

        // Render the entire plot frame through `EguiPen`!
        let mut pen = EguiPen {
            painter: painter.clone(),
            origin,
            z,
            open_ends: true,
        };
        render::draw_frame_with_mode(
            &self.project,
            &preview_sheet,
            &self.frame_ed.draft,
            self.frame_ed.expand_preview,
            &mut pen,
        );

        // Subtle dashed interactive badges around standalone placed `{...}` attributes so they are easy to spot & grab
        let doc = self.frame_ed.active_doc_type();
        for (i, t) in self.frame_ed.draft.texts.iter().enumerate() {
            if !t.scope.matches(doc) {
                continue;
            }
            if t.text.contains('{') {
                if let Some((lo, hi)) = self.frame_ed.item_bounds(FrameItemSel::Text(i)) {
                    let r = Rect::from_min_max(to_screen(lo), to_screen(hi)).expand(2.0);
                    painter.rect_stroke(
                        r,
                        2.0,
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(30, 110, 210, 110)),
                        StrokeKind::Outside,
                    );
                }
            }
        }

        // ── Pointer Interaction (Select, Drag, Resize Handles, Place Attributes & Shapes) ──
        let handle_tol_mm = (7.0 / z).max(1.2);
        let hit_tol_mm = (5.0 / z).max(1.0);

        if resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(pos) = resp.interact_pointer_pos() {
                let raw_mm = to_mm(pos);
                let snapped_mm = self.frame_ed.snap_pt(raw_mm);
                match self.frame_ed.tool {
                    FrameTool::Select => {
                        // First check if dragging a resize handle of the currently selected item!
                        let mut started_handle = false;
                        if let Some(cur_sel) = self.frame_ed.sel {
                            match cur_sel {
                                FrameItemSel::Graphic(gi) => {
                                    if let Some(g) = self.frame_ed.draft.graphics.get(gi).cloned() {
                                        match g {
                                            FrameGraphic::Line { a, b, .. } => {
                                                if dist2(raw_mm, a) <= handle_tol_mm * handle_tol_mm
                                                {
                                                    self.frame_ed.drag = Some(FrameDrag::LineEnd {
                                                        idx: gi,
                                                        end_b: false,
                                                        base: self.frame_ed.draft.clone(),
                                                    });
                                                    started_handle = true;
                                                } else if dist2(raw_mm, b)
                                                    <= handle_tol_mm * handle_tol_mm
                                                {
                                                    self.frame_ed.drag = Some(FrameDrag::LineEnd {
                                                        idx: gi,
                                                        end_b: true,
                                                        base: self.frame_ed.draft.clone(),
                                                    });
                                                    started_handle = true;
                                                }
                                            }
                                            FrameGraphic::Circle { c, r, .. } => {
                                                let hp = [c[0] + r, c[1]];
                                                if dist2(raw_mm, hp)
                                                    <= handle_tol_mm * handle_tol_mm
                                                {
                                                    self.frame_ed.drag =
                                                        Some(FrameDrag::CircleRadius {
                                                            idx: gi,
                                                            base: self.frame_ed.draft.clone(),
                                                        });
                                                    started_handle = true;
                                                }
                                            }
                                            FrameGraphic::Rect { a, b, .. } => {
                                                let lo = [a[0].min(b[0]), a[1].min(b[1])];
                                                let hi = [a[0].max(b[0]), a[1].max(b[1])];
                                                let corners =
                                                    [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
                                                if let Some(ci) = (0..4).find(|&c_idx| {
                                                    dist2(raw_mm, corners[c_idx])
                                                        <= handle_tol_mm * handle_tol_mm
                                                }) {
                                                    self.frame_ed.drag =
                                                        Some(FrameDrag::ResizeBox {
                                                            sel: cur_sel,
                                                            corner: ci as u8,
                                                            start_mm: snapped_mm,
                                                            orig_rect: [
                                                                lo[0],
                                                                lo[1],
                                                                hi[0] - lo[0],
                                                                hi[1] - lo[1],
                                                            ],
                                                            scale_x: 1.0,
                                                            base: self.frame_ed.draft.clone(),
                                                        });
                                                    started_handle = true;
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                FrameItemSel::TitleCell(ci_idx)
                                | FrameItemSel::CoverCell(ci_idx)
                                | FrameItemSel::Image(ci_idx)
                                | FrameItemSel::Dxf(ci_idx) => {
                                    let _ = ci_idx;
                                    if let Some((lo, hi)) = self.frame_ed.item_bounds(cur_sel) {
                                        let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
                                        if let Some(corner_i) = (0..4).find(|&k| {
                                            dist2(raw_mm, corners[k])
                                                <= handle_tol_mm * handle_tol_mm
                                        }) {
                                            let (orig_r, kx) = match cur_sel {
                                                FrameItemSel::TitleCell(idx) => {
                                                    let (_, k) = self.frame_ed.draft.title_origin();
                                                    let c = &self.frame_ed.draft.cells[idx];
                                                    ([c.x, c.y, c.w, c.h], k)
                                                }
                                                FrameItemSel::CoverCell(idx) => {
                                                    let c = &self.frame_ed.draft.cover_cells[idx];
                                                    ([c.x, c.y, c.w, c.h], 1.0)
                                                }
                                                FrameItemSel::Image(idx) => {
                                                    let im = &self.frame_ed.draft.images[idx];
                                                    ([im.x, im.y, im.w, im.h], 1.0)
                                                }
                                                FrameItemSel::Dxf(idx) => {
                                                    let dg = &self.frame_ed.draft.dxf_groups[idx];
                                                    ([dg.x, dg.y, dg.w, dg.h], 1.0)
                                                }
                                                _ => ([0.0; 4], 1.0),
                                            };
                                            self.frame_ed.drag = Some(FrameDrag::ResizeBox {
                                                sel: cur_sel,
                                                corner: corner_i as u8,
                                                start_mm: snapped_mm,
                                                orig_rect: orig_r,
                                                scale_x: kx,
                                                base: self.frame_ed.draft.clone(),
                                            });
                                            started_handle = true;
                                        }
                                    }
                                }
                                FrameItemSel::Text(_) => {}
                            }
                        }

                        if !started_handle {
                            self.frame_ed.sel = self.frame_ed.hit_test(raw_mm, hit_tol_mm);
                            if let Some(hit) = self.frame_ed.sel {
                                self.frame_ed.drag = Some(FrameDrag::Move {
                                    sel: hit,
                                    start_mm: snapped_mm,
                                    base: self.frame_ed.draft.clone(),
                                });
                            }
                        }
                    }
                    FrameTool::AddCell | FrameTool::Line | FrameTool::Rect | FrameTool::Circle => {
                        self.frame_ed.drag = Some(FrameDrag::CreateBox {
                            tool: self.frame_ed.tool,
                            start_mm: snapped_mm,
                            cur_mm: snapped_mm,
                        });
                    }
                    FrameTool::PlaceAttr | FrameTool::AddText | FrameTool::Poly => {}
                }
            }
        }

        if resp.dragged_by(egui::PointerButton::Primary) {
            if let Some(pos) = resp.interact_pointer_pos() {
                let snapped_mm = self.frame_ed.snap_pt(to_mm(pos));
                if let Some(drag) = self.frame_ed.drag.clone() {
                    match drag {
                        FrameDrag::Move {
                            sel,
                            start_mm,
                            base,
                        } => {
                            let dx = snapped_mm[0] - start_mm[0];
                            let dy = snapped_mm[1] - start_mm[1];
                            self.frame_ed.move_item_from_base(sel, &base, dx, dy);
                        }
                        FrameDrag::ResizeBox {
                            sel,
                            corner,
                            start_mm,
                            orig_rect,
                            scale_x,
                            base,
                        } => {
                            let dx = (snapped_mm[0] - start_mm[0]) / scale_x.max(0.05);
                            let dy = snapped_mm[1] - start_mm[1];
                            let (mut x, mut y, mut w, mut h) =
                                (orig_rect[0], orig_rect[1], orig_rect[2], orig_rect[3]);
                            match corner {
                                0 => {
                                    x += dx;
                                    w = (w - dx).max(1.5);
                                    y += dy;
                                    h = (h - dy).max(1.5);
                                }
                                1 => {
                                    w = (w + dx).max(1.5);
                                    y += dy;
                                    h = (h - dy).max(1.5);
                                }
                                2 => {
                                    w = (w + dx).max(1.5);
                                    h = (h + dy).max(1.5);
                                }
                                _ => {
                                    x += dx;
                                    w = (w - dx).max(1.5);
                                    h = (h + dy).max(1.5);
                                }
                            }
                            self.frame_ed.draft = base;
                            match sel {
                                FrameItemSel::TitleCell(i) => {
                                    if let Some(c) = self.frame_ed.draft.cells.get_mut(i) {
                                        c.x = round2(x.max(0.0));
                                        c.y = round2(y);
                                        c.w = round2(w);
                                        c.h = round2(h);
                                    }
                                }
                                FrameItemSel::CoverCell(i) => {
                                    if let Some(c) = self.frame_ed.draft.cover_cells.get_mut(i) {
                                        c.x = round2(x);
                                        c.y = round2(y);
                                        c.w = round2(w);
                                        c.h = round2(h);
                                    }
                                }
                                FrameItemSel::Image(i) => {
                                    if let Some(im) = self.frame_ed.draft.images.get_mut(i) {
                                        im.x = round2(x);
                                        im.y = round2(y);
                                        im.w = round2(w);
                                        im.h = round2(h);
                                    }
                                }
                                FrameItemSel::Dxf(i) => {
                                    if let Some(dg) = self.frame_ed.draft.dxf_groups.get_mut(i) {
                                        dg.x = round2(x);
                                        dg.y = round2(y);
                                        dg.w = round2(w);
                                        dg.h = round2(h);
                                    }
                                }
                                FrameItemSel::Graphic(i) => {
                                    if let Some(FrameGraphic::Rect { a, b, .. }) =
                                        self.frame_ed.draft.graphics.get_mut(i)
                                    {
                                        *a = [round2(x), round2(y)];
                                        *b = [round2(x + w), round2(y + h)];
                                    }
                                }
                                FrameItemSel::Text(_) => {}
                            }
                        }
                        FrameDrag::LineEnd { idx, end_b, base } => {
                            self.frame_ed.draft = base;
                            if let Some(FrameGraphic::Line { a, b, .. }) =
                                self.frame_ed.draft.graphics.get_mut(idx)
                            {
                                if end_b {
                                    *b = snapped_mm;
                                } else {
                                    *a = snapped_mm;
                                }
                            }
                        }
                        FrameDrag::CircleRadius { idx, base } => {
                            self.frame_ed.draft = base;
                            if let Some(FrameGraphic::Circle { c, r, .. }) =
                                self.frame_ed.draft.graphics.get_mut(idx)
                            {
                                let nr = ((snapped_mm[0] - c[0]).powi(2)
                                    + (snapped_mm[1] - c[1]).powi(2))
                                .sqrt();
                                *r = round2(nr.max(0.5));
                            }
                        }
                        FrameDrag::CreateBox { tool, start_mm, .. } => {
                            self.frame_ed.drag = Some(FrameDrag::CreateBox {
                                tool,
                                start_mm,
                                cur_mm: snapped_mm,
                            });
                        }
                    }
                }
            }
        }

        if resp.drag_stopped_by(egui::PointerButton::Primary) {
            if let Some(drag) = self.frame_ed.drag.take() {
                match drag {
                    FrameDrag::Move { base, .. }
                    | FrameDrag::ResizeBox { base, .. }
                    | FrameDrag::LineEnd { base, .. }
                    | FrameDrag::CircleRadius { base, .. } => {
                        if self.frame_ed.draft != base {
                            self.frame_ed.push_undo_state(base);
                        }
                    }
                    FrameDrag::CreateBox {
                        tool,
                        start_mm,
                        cur_mm,
                    } => {
                        self.finish_create_box_tool(tool, start_mm, cur_mm);
                    }
                }
            }
        }

        // Click actions (Select without drag, PlaceAttr, AddText, Polyline vertex)
        if resp.clicked_by(egui::PointerButton::Primary) {
            if let Some(pos) = resp.interact_pointer_pos() {
                let raw_mm = to_mm(pos);
                let p = self.frame_ed.snap_pt(raw_mm);
                match self.frame_ed.tool {
                    FrameTool::Select => {
                        self.frame_ed.sel = self.frame_ed.hit_test(raw_mm, hit_tol_mm);
                        if self.frame_ed.sel.is_some() {
                            self.frame_ed.right_tab = FrameInspectorTab::Inspector;
                        }
                    }
                    FrameTool::PlaceAttr => {
                        let tok = self.frame_ed.attr_token.clone();
                        self.frame_ed.push_undo();
                        if self.frame_ed.place_as_cell {
                            if self.frame_ed.cover_mode {
                                let idx = self.frame_ed.draft.cover_cells.len();
                                self.frame_ed.draft.cover_cells.push(FrameCell {
                                    x: p[0],
                                    y: p[1],
                                    w: 40.0,
                                    h: 10.0,
                                    label: String::new(),
                                    value: tok.clone(),
                                    size: self.frame_ed.text_size,
                                    center: false,
                                    fill: self
                                        .frame_ed
                                        .use_fill_color
                                        .then_some(self.frame_ed.fill_color),
                                    ink: self
                                        .frame_ed
                                        .use_stroke_color
                                        .then_some(self.frame_ed.stroke_color),
                                });
                                self.frame_ed.sel = Some(FrameItemSel::CoverCell(idx));
                            } else {
                                let (o, k) = self.frame_ed.draft.title_origin();
                                let cx = round2(((p[0] - o[0]) / k.max(0.05)).max(0.0));
                                let cy = round2(p[1] - o[1]);
                                let idx = self.frame_ed.draft.cells.len();
                                self.frame_ed.draft.cells.push(FrameCell {
                                    x: cx,
                                    y: cy,
                                    w: 36.0,
                                    h: 8.0,
                                    label: String::new(),
                                    value: tok.clone(),
                                    size: self.frame_ed.text_size,
                                    center: false,
                                    fill: self
                                        .frame_ed
                                        .use_fill_color
                                        .then_some(self.frame_ed.fill_color),
                                    ink: self
                                        .frame_ed
                                        .use_stroke_color
                                        .then_some(self.frame_ed.stroke_color),
                                });
                                self.frame_ed.sel = Some(FrameItemSel::TitleCell(idx));
                            }
                        } else {
                            let idx = self.frame_ed.draft.texts.len();
                            self.frame_ed.draft.texts.push(FrameText {
                                x: p[0],
                                y: p[1],
                                text: tok.clone(),
                                size: self.frame_ed.text_size,
                                align: Align::Left,
                                vertical: false,
                                color: self
                                    .frame_ed
                                    .use_stroke_color
                                    .then_some(self.frame_ed.stroke_color),
                                scope: self.frame_ed.active_scope(),
                            });
                            self.frame_ed.sel = Some(FrameItemSel::Text(idx));
                        }
                        self.frame_ed.right_tab = FrameInspectorTab::Inspector;
                        self.frame_ed.status =
                            format!("Placed {tok} at ({:.1}, {:.1}) mm", p[0], p[1]);
                    }
                    FrameTool::AddText => {
                        self.frame_ed.push_undo();
                        let idx = self.frame_ed.draft.texts.len();
                        self.frame_ed.draft.texts.push(FrameText {
                            x: p[0],
                            y: p[1],
                            text: "Label".into(),
                            size: self.frame_ed.text_size,
                            align: Align::Left,
                            vertical: false,
                            color: self
                                .frame_ed
                                .use_stroke_color
                                .then_some(self.frame_ed.stroke_color),
                            scope: self.frame_ed.active_scope(),
                        });
                        self.frame_ed.sel = Some(FrameItemSel::Text(idx));
                        self.frame_ed.tool = FrameTool::Select;
                        self.frame_ed.right_tab = FrameInspectorTab::Inspector;
                        self.frame_ed.status = "Placed text — edit content in Inspector".into();
                    }
                    FrameTool::Poly => {
                        self.frame_ed.poly_pts.push(p);
                        self.frame_ed.status = format!(
                            "Polyline: {} point(s) — click next point, double-click or click 'Finish Poly' to finish",
                            self.frame_ed.poly_pts.len()
                        );
                    }
                    _ => {}
                }
            }
        }

        if resp.double_clicked_by(egui::PointerButton::Primary)
            && self.frame_ed.tool == FrameTool::Poly
            && self.frame_ed.poly_pts.len() >= 2
        {
            let pts = std::mem::take(&mut self.frame_ed.poly_pts);
            self.frame_ed.push_undo();
            let idx = self.frame_ed.draft.graphics.len();
            self.frame_ed.draft.graphics.push(FrameGraphic::Poly {
                pts,
                closed: self.frame_ed.poly_closed,
                width: self.frame_ed.stroke_width,
                style: self.frame_ed.stroke_style,
                color: self
                    .frame_ed
                    .use_stroke_color
                    .then_some(self.frame_ed.stroke_color),
                fill: (self.frame_ed.poly_closed && self.frame_ed.use_fill_color)
                    .then_some(self.frame_ed.fill_color),
                scope: self.frame_ed.active_scope(),
            });
            self.frame_ed.sel = Some(FrameItemSel::Graphic(idx));
            self.frame_ed.tool = FrameTool::Select;
            self.frame_ed.status = "Placed polyline".into();
        }

        // ── Draw Rubber-Band Tool Preview ──
        let preview_stroke = Stroke::new(1.5, Color32::from_rgb(0, 120, 215));
        if let Some(FrameDrag::CreateBox {
            tool,
            start_mm,
            cur_mm,
        }) = &self.frame_ed.drag
        {
            match tool {
                FrameTool::Line => {
                    painter
                        .line_segment([to_screen(*start_mm), to_screen(*cur_mm)], preview_stroke);
                }
                FrameTool::Circle => {
                    let r = ((cur_mm[0] - start_mm[0]).powi(2) + (cur_mm[1] - start_mm[1]).powi(2))
                        .sqrt();
                    painter.circle_stroke(to_screen(*start_mm), r * z, preview_stroke);
                }
                FrameTool::Rect | FrameTool::AddCell => {
                    let r = Rect::from_two_pos(to_screen(*start_mm), to_screen(*cur_mm));
                    painter.rect_stroke(r, 0.0, preview_stroke, StrokeKind::Outside);
                }
                _ => {}
            }
        }
        if self.frame_ed.tool == FrameTool::Poly && !self.frame_ed.poly_pts.is_empty() {
            let mut pts_s: Vec<Pos2> = self
                .frame_ed
                .poly_pts
                .iter()
                .map(|q| to_screen(*q))
                .collect();
            if let Some(m) = self.frame_ed.mouse_mm {
                pts_s.push(to_screen(self.frame_ed.snap_pt(m)));
            }
            painter.add(egui::Shape::line(pts_s, preview_stroke));
        }
        if self.frame_ed.tool == FrameTool::PlaceAttr {
            if let Some(m) = self.frame_ed.mouse_mm {
                let sp = to_screen(self.frame_ed.snap_pt(m));
                painter.text(
                    sp + vec2(6.0, -6.0),
                    Align2::LEFT_BOTTOM,
                    &self.frame_ed.attr_token,
                    FontId::monospace(12.0),
                    Color32::from_rgb(0, 100, 200),
                );
                painter.circle_filled(sp, 3.0, Color32::from_rgb(0, 120, 215));
            }
        }

        // ── Draw Selection Outline & Interactive Resize Handles ──
        if let Some(sel) = self.frame_ed.sel {
            let sel_col = Color32::from_rgb(0, 120, 215);
            let draw_handle = |pt_mm: [f32; 2]| {
                let sp = to_screen(pt_mm);
                let hr = Rect::from_center_size(sp, vec2(7.0, 7.0));
                painter.rect_filled(hr, 1.0, Color32::WHITE);
                painter.rect_stroke(hr, 1.0, Stroke::new(1.5, sel_col), StrokeKind::Outside);
            };
            match sel {
                FrameItemSel::Graphic(gi) => {
                    if let Some(g) = self.frame_ed.draft.graphics.get(gi) {
                        match g {
                            FrameGraphic::Line { a, b, .. } => {
                                painter.line_segment(
                                    [to_screen(*a), to_screen(*b)],
                                    Stroke::new(2.0, sel_col),
                                );
                                draw_handle(*a);
                                draw_handle(*b);
                            }
                            FrameGraphic::Circle { c, r, .. } => {
                                painter.circle_stroke(
                                    to_screen(*c),
                                    *r * z,
                                    Stroke::new(1.6, sel_col),
                                );
                                draw_handle([c[0] + *r, c[1]]);
                            }
                            _ => {
                                if let Some((lo, hi)) = self.frame_ed.item_bounds(sel) {
                                    let r = Rect::from_min_max(to_screen(lo), to_screen(hi));
                                    painter.rect_stroke(
                                        r,
                                        0.0,
                                        Stroke::new(1.6, sel_col),
                                        StrokeKind::Outside,
                                    );
                                    if matches!(g, FrameGraphic::Rect { .. }) {
                                        for hp in [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]] {
                                            draw_handle(hp);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                FrameItemSel::TitleCell(_)
                | FrameItemSel::CoverCell(_)
                | FrameItemSel::Image(_)
                | FrameItemSel::Dxf(_) => {
                    if let Some((lo, hi)) = self.frame_ed.item_bounds(sel) {
                        let r = Rect::from_min_max(to_screen(lo), to_screen(hi));
                        painter.rect_stroke(r, 0.0, Stroke::new(1.8, sel_col), StrokeKind::Outside);
                        for hp in [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]] {
                            draw_handle(hp);
                        }
                    }
                }
                FrameItemSel::Text(_) => {
                    if let Some((lo, hi)) = self.frame_ed.item_bounds(sel) {
                        let r = Rect::from_min_max(to_screen(lo), to_screen(hi)).expand(2.0);
                        painter.rect_stroke(r, 2.0, Stroke::new(1.8, sel_col), StrokeKind::Outside);
                    }
                }
            }
        }
    }

    fn finish_create_box_tool(&mut self, tool: FrameTool, a: [f32; 2], b: [f32; 2]) {
        let lo = [a[0].min(b[0]), a[1].min(b[1])];
        let hi = [a[0].max(b[0]), a[1].max(b[1])];
        let w = (hi[0] - lo[0]).max(2.0);
        let h = (hi[1] - lo[1]).max(2.0);
        let scope = self.frame_ed.active_scope();
        let stroke_col = self
            .frame_ed
            .use_stroke_color
            .then_some(self.frame_ed.stroke_color);
        let fill_col = self
            .frame_ed
            .use_fill_color
            .then_some(self.frame_ed.fill_color);

        match tool {
            FrameTool::Line => {
                if dist2(a, b) < 0.25 {
                    return;
                }
                self.frame_ed.push_undo();
                let idx = self.frame_ed.draft.graphics.len();
                self.frame_ed.draft.graphics.push(FrameGraphic::Line {
                    a,
                    b,
                    width: self.frame_ed.stroke_width,
                    style: self.frame_ed.stroke_style,
                    color: stroke_col,
                    scope,
                });
                self.frame_ed.sel = Some(FrameItemSel::Graphic(idx));
                self.frame_ed.status = "Created line".into();
            }
            FrameTool::Rect => {
                self.frame_ed.push_undo();
                let idx = self.frame_ed.draft.graphics.len();
                self.frame_ed.draft.graphics.push(FrameGraphic::Rect {
                    a: lo,
                    b: [lo[0] + w, lo[1] + h],
                    width: self.frame_ed.stroke_width,
                    style: self.frame_ed.stroke_style,
                    color: stroke_col,
                    fill: fill_col,
                    scope,
                });
                self.frame_ed.sel = Some(FrameItemSel::Graphic(idx));
                self.frame_ed.status = "Created rectangle".into();
            }
            FrameTool::Circle => {
                let r = round2(
                    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2))
                        .sqrt()
                        .max(1.0),
                );
                self.frame_ed.push_undo();
                let idx = self.frame_ed.draft.graphics.len();
                self.frame_ed.draft.graphics.push(FrameGraphic::Circle {
                    c: a,
                    r,
                    width: self.frame_ed.stroke_width,
                    style: self.frame_ed.stroke_style,
                    color: stroke_col,
                    fill: fill_col,
                    scope,
                });
                self.frame_ed.sel = Some(FrameItemSel::Graphic(idx));
                self.frame_ed.status = format!("Created circle (R = {r:.1} mm)");
            }
            FrameTool::AddCell => {
                self.frame_ed.push_undo();
                if self.frame_ed.cover_mode {
                    let idx = self.frame_ed.draft.cover_cells.len();
                    self.frame_ed.draft.cover_cells.push(FrameCell {
                        x: lo[0],
                        y: lo[1],
                        w: round2(w),
                        h: round2(h),
                        label: "Label:".into(),
                        value: "{project}".into(),
                        size: self.frame_ed.text_size,
                        center: false,
                        fill: fill_col,
                        ink: stroke_col,
                    });
                    self.frame_ed.sel = Some(FrameItemSel::CoverCell(idx));
                } else {
                    let (o, k) = self.frame_ed.draft.title_origin();
                    let inv_k = 1.0 / k.max(0.05);
                    let cx = round2(((lo[0] - o[0]) * inv_k).max(0.0));
                    let cy = round2(lo[1] - o[1]);
                    let cw = round2((w * inv_k).max(4.0));
                    let idx = self.frame_ed.draft.cells.len();
                    self.frame_ed.draft.cells.push(FrameCell {
                        x: cx,
                        y: cy,
                        w: cw,
                        h: round2(h),
                        label: "Label:".into(),
                        value: "{title}".into(),
                        size: self.frame_ed.text_size,
                        center: false,
                        fill: fill_col,
                        ink: stroke_col,
                    });
                    self.frame_ed.sel = Some(FrameItemSel::TitleCell(idx));
                }
                self.frame_ed.tool = FrameTool::Select;
                self.frame_ed.right_tab = FrameInspectorTab::Inspector;
                self.frame_ed.status =
                    "Created cell box — edit label & attribute in Inspector".into();
            }
            _ => {}
        }
    }

    /// Insert → Report sheets: a list as sheets of the project (one per page). Inserting it again
    /// brings it up to date.
    pub(crate) fn insert_report_sheets(&mut self, kind: ReportKind) {
        self.refresh();
        self.checkpoint();
        let existed = self.project.sheets.iter().any(|s| s.report == Some(kind));
        let d = std::mem::take(&mut self.derived);
        let first = reports::update_report_sheets(&mut self.project, &d, kind);
        self.derived = d;
        if let Some(first) = first {
            let n = self
                .project
                .sheets
                .iter()
                .filter(|s| s.report == Some(kind))
                .count();
            self.goto_sheet(first);
            self.log(format!(
                "I - {} {} as {n} sheet(s)",
                kind.title(),
                if existed { "updated" } else { "inserted" }
            ));
        }
    }

    /// Bring every report sheet up to date (page count follows the data).
    pub(crate) fn update_all_report_sheets(&mut self) {
        let kinds: Vec<ReportKind> = ReportKind::ALL
            .into_iter()
            .filter(|k| self.project.sheets.iter().any(|s| s.report == Some(*k)))
            .collect();
        if kinds.is_empty() {
            self.log("I - No report sheets in the project (Insert → Report Sheets)");
            return;
        }
        self.refresh();
        self.checkpoint();
        let cur = self.cur_sheet;
        for k in &kinds {
            let d = std::mem::take(&mut self.derived);
            reports::update_report_sheets(&mut self.project, &d, *k);
            self.derived = d;
        }
        if self.project.sheet(cur).is_none() {
            self.ensure_sheet();
        }
        self.log(format!("I - {} report list(s) updated", kinds.len()));
    }

    pub(crate) fn open_terminal_plan_dialog(&mut self) {
        let mut available: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for d in self.project.devices.values() {
            if self
                .project
                .device_comp(d)
                .map(|c| c.kind == CompKind::Terminal)
                .unwrap_or(false)
            {
                available.insert(self.project.designation(d));
            }
        }
        let cur = &self.project.settings.terminal_plan_strips;
        let all_strips = cur.is_empty();
        let strips = if all_strips {
            available
        } else {
            cur.iter().cloned().collect()
        };
        self.term_plan_dialog = Some(TermPlanDialog {
            strips,
            all_strips,
            prefix: self.project.settings.terminal_plan_prefix.clone(),
            start: self.project.settings.terminal_plan_start.max(1),
            jumpers: self.project.settings.terminal_plan_jumpers,
        });
    }
}
