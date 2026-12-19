//! DXF import wizard ("DWG/DXF Options"): shows the sheet with the drawing's extent as a grey
//! box that can be dragged anywhere on the sheet, scale and offset fields, the font for the
//! texts and the attribute / selection options. OK turns the drawing into real sheet objects –
//! lines, polygons, circles and rectangles as shapes, texts as free texts – that can be selected
//! and edited one by one.

use crate::app::{App, EguiPen, Sel};
use crate::model::*;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};

pub(crate) struct DxfWizard {
    name: String,
    text: String,
    group: DxfGroup,
    omitted: Vec<(String, usize)>,
    /// largest scale that still fits the drawing area
    fit: f32,
    scale: f32,
    /// offset of the drawing's top left from the drawing area's top left, mm
    x: f32,
    y: f32,
    font: TextFont,
    ignore_attribs: bool,
    select: bool,
    /// where inside the box the mouse took hold of it, mm
    grab: [f32; 2],
    frames: u8,
}

impl DxfWizard {
    /// The largest scale at which the drawing fits an area of `size` mm.
    fn fit_to(&mut self, size: [f32; 2]) {
        self.fit = (size[0] / self.group.w.max(0.1)).min(size[1] / self.group.h.max(0.1)).max(1e-4);
    }
    #[cfg(test)]
    pub(crate) fn scale_for_test(&mut self, k: f32) -> f32 {
        self.scale = k;
        k
    }

    fn load(&mut self) -> Result<(), String> {
        let (g, om) = crate::app::guarded(|| crate::dxf::import_dxf_with_options(&self.name, &self.text, 1.0, self.ignore_attribs))?;
        self.group = g;
        self.omitted = om;
        Ok(())
    }
}

fn drawing_area(sf: &FrameDef) -> ([f32; 2], [f32; 2]) {
    let (lo, hi) = (sf.area_lo(), sf.frame_hi());
    (lo, [hi[0] - lo[0], sf.title_y() - lo[1]])
}

impl App {
    /// Open the wizard for the DXF `text` (current sheet).
    pub(crate) fn open_dxf_wizard(&mut self, name: &str, text: &str) {
        if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).is_none() {
            self.log("W - Open a sheet first before inserting a DXF drawing");
            return;
        }
        let mut w = DxfWizard {
            name: name.to_string(),
            text: text.to_string(),
            group: DxfGroup { name: String::new(), x: 0.0, y: 0.0, w: 1.0, h: 1.0, scope: FrameScope::All, graphics: vec![], texts: vec![] },
            omitted: vec![],
            fit: 1.0,
            scale: 1.0,
            x: 0.0,
            y: 0.0,
            font: TextFont::Sans,
            ignore_attribs: false,
            select: true,
            grab: [0.0, 0.0],
            frames: 0,
        };
        if let Err(e) = w.load() {
            self.log(format!("E - Could not import DXF {name}: {e}"));
            return;
        }
        let sf = self.project.sheet_frame(self.cur_sheet);
        let (_, size) = drawing_area(&sf);
        w.fit_to(size);
        w.scale = w.fit.min(1.0);
        w.x = ((size[0] - w.group.w * w.scale) / 2.0).max(0.0);
        w.y = ((size[1] - w.group.h * w.scale) / 2.0).max(0.0);
        self.dxf_wiz = Some(w);
    }

    pub(crate) fn dxf_wizard_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.dxf_wiz.take() else { return };
        // the window sizes itself over the first frames
        if w.frames < 3 {
            w.frames += 1;
            ctx.request_repaint();
        }
        let sheet = self.cur_sheet;
        let sf = self.project.sheet_frame(sheet);
        let (alo, asize) = drawing_area(&sf);
        let paper = sf.size();
        let mut open = true;
        let (mut ok, mut cancel) = (false, false);
        let mut reparse = false;
        // the preview takes what the window leaves over the fields below it
        let room = (ctx.content_rect().height() - 520.0).clamp(150.0, 400.0);
        let pw = (room * paper[0] / paper[1].max(1.0)).min(600.0);
        crate::dialog::Dialog::new("DWG/DXF Options").open(&mut open).default_width(pw + 40.0).show_with_footer(ctx, |ui| {
            // ── preview ──
            let ph = pw * paper[1] / paper[0].max(1.0);
            let (resp, painter) = ui.allocate_painter(Vec2::new(pw, ph), Sense::click_and_drag());
            let z = pw / paper[0].max(1.0);
            let origin = resp.rect.min;
            painter.rect_filled(resp.rect, 0.0, Color32::WHITE);
            let clip = painter.with_clip_rect(resp.rect);
            let mut pen = EguiPen { painter: clip.clone(), origin, z, open_ends: false };
            crate::render::draw_sheet(&self.project, &self.derived, sheet, &mut pen);
            let (bw, bh) = (w.group.w * w.scale, w.group.h * w.scale);
            let max_x = (asize[0] - bw).max(0.0);
            let max_y = (asize[1] - bh).max(0.0);
            if let Some(p) = resp.interact_pointer_pos() {
                let mm = [(p.x - origin.x) / z, (p.y - origin.y) / z];
                if resp.drag_started() || resp.clicked() {
                    let (bx, by) = (alo[0] + w.x, alo[1] + w.y);
                    let inside = mm[0] >= bx && mm[0] <= bx + bw && mm[1] >= by && mm[1] <= by + bh;
                    w.grab = if inside { [mm[0] - bx, mm[1] - by] } else { [bw / 2.0, bh / 2.0] };
                }
                if resp.dragged() || resp.clicked() {
                    w.x = (mm[0] - w.grab[0] - alo[0]).clamp(0.0, max_x);
                    w.y = (mm[1] - w.grab[1] - alo[1]).clamp(0.0, max_y);
                }
            }
            let to_px = |x: f32, y: f32| Pos2::new(origin.x + (alo[0] + w.x + x * w.scale) * z, origin.y + (alo[1] + w.y + y * w.scale) * z);
            let boxr = Rect::from_min_max(to_px(0.0, 0.0), to_px(w.group.w, w.group.h));
            clip.rect_filled(boxr, 0.0, Color32::from_rgba_unmultiplied(120, 120, 120, 70));
            clip.rect_stroke(boxr, 0.0, Stroke::new(1.0, Color32::from_rgb(90, 90, 90)), egui::StrokeKind::Inside);
            let ink = Stroke::new(0.8, Color32::from_rgb(20, 20, 120));
            for g in &w.group.graphics {
                match g {
                    FrameGraphic::Line { a, b, .. } => {
                        clip.line_segment([to_px(a[0], a[1]), to_px(b[0], b[1])], ink);
                    }
                    FrameGraphic::Rect { a, b, .. } => {
                        clip.rect_stroke(Rect::from_two_pos(to_px(a[0], a[1]), to_px(b[0], b[1])), 0.0, ink, egui::StrokeKind::Middle);
                    }
                    FrameGraphic::Circle { c, r, .. } => {
                        clip.circle_stroke(to_px(c[0], c[1]), r * w.scale * z, ink);
                    }
                    FrameGraphic::Poly { pts, closed, .. } => {
                        let mut v: Vec<Pos2> = pts.iter().map(|p| to_px(p[0], p[1])).collect();
                        if *closed && v.len() > 2 {
                            v.push(v[0]);
                        }
                        clip.add(egui::Shape::line(v, ink));
                    }
                }
            }
            for t in &w.group.texts {
                let s = (t.size * w.scale * z).max(2.0);
                if s > 3.0 {
                    clip.text(to_px(t.x, t.y), egui::Align2::LEFT_CENTER, &t.text, egui::FontId::proportional(s), Color32::from_rgb(20, 20, 120));
                }
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Drag the grey box to move the drawing on the sheet.").weak().small());
            ui.add_space(4.0);

            // ── numbers ──
            egui::Grid::new("dxfwiz").num_columns(3).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Scale:");
                ui.label(egui::RichText::new(format!("max: {:.6}", w.fit)).weak());
                if ui.add(egui::DragValue::new(&mut w.scale).range(1e-4..=w.fit).speed(w.fit * 0.002).max_decimals(6)).changed() {
                    let (bw, bh) = (w.group.w * w.scale, w.group.h * w.scale);
                    w.x = w.x.min((asize[0] - bw).max(0.0));
                    w.y = w.y.min((asize[1] - bh).max(0.0));
                }
                ui.end_row();
                ui.label("X-Offset:");
                ui.label(egui::RichText::new(format!("max: {:.3} mm", max_x)).weak());
                ui.add(egui::DragValue::new(&mut w.x).range(0.0..=max_x).suffix(" mm").max_decimals(3));
                ui.end_row();
                ui.label("Y-Offset:");
                ui.label(egui::RichText::new(format!("max: {:.3} mm", max_y)).weak());
                ui.add(egui::DragValue::new(&mut w.y).range(0.0..=max_y).suffix(" mm").max_decimals(3));
                ui.end_row();
                ui.label("Text Font:");
                ui.label("");
                egui::ComboBox::from_id_salt("dxfwiz_font").selected_text(w.font.name()).show_ui(ui, |ui| {
                    for f in TextFont::ALL {
                        ui.selectable_value(&mut w.font, f, f.name());
                    }
                });
                ui.end_row();
            });
            ui.add_space(4.0);
            if ui.checkbox(&mut w.ignore_attribs, "Ignore attribute tags").changed() {
                reparse = true;
            }
            ui.checkbox(&mut w.select, "Select imported graphic");
            ui.label(egui::RichText::new(format!("{} lines and shapes, {} texts{}", w.group.graphics.len(), w.group.texts.len(), if w.omitted.is_empty() { String::new() } else { format!("; left out: {}", crate::dxf::summarize_omitted(&w.omitted)) })).weak().small());
        }, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("   OK   ").clicked() {
                    ok = true;
                }
                if ui.button(" Cancel ").clicked() {
                    cancel = true;
                }
            });
            ui.add_space(4.0);
        });
        if reparse {
            let _ = w.load();
            // M25: the drawing's size changed with it: scale and offsets stay on the sheet
            w.fit_to(asize);
            w.scale = w.scale.min(w.fit);
            w.x = w.x.clamp(0.0, (asize[0] - w.group.w * w.scale).max(0.0));
            w.y = w.y.clamp(0.0, (asize[1] - w.group.h * w.scale).max(0.0));
        }
        if ok {
            self.apply_dxf_wizard(&w);
        } else if open && !cancel {
            self.dxf_wiz = Some(w);
        }
    }

    #[cfg(test)]
    pub(crate) fn apply_dxf_wizard_for_test(&mut self, w: &DxfWizard) {
        self.apply_dxf_wizard(w);
    }

    /// Make real sheet objects of the drawing: shapes for the lines, texts for the texts.
    fn apply_dxf_wizard(&mut self, w: &DxfWizard) {
        let sheet = self.cur_sheet;
        let sf = self.project.sheet_frame(sheet);
        let (alo, _) = drawing_area(&sf);
        let (ox, oy, k) = (alo[0] + w.x, alo[1] + w.y, w.scale);
        let map = |p: [f32; 2]| [ox + p[0] * k, oy + p[1] * k];
        self.checkpoint();
        let (mut shapes, mut texts) = (Vec::new(), Vec::new());
        let style = |width: f32, color: Option<[u8; 3]>, line: LineStyle, fill: Option<[u8; 3]>| ShapeStyle { width: if width > 0.0 { (width * k).max(0.05) } else { 0.25 }, color, line, fill };
        let mut add = |app: &mut App, kind: ShapeKind, pts: Vec<[f32; 2]>, st: ShapeStyle| {
            let id = app.project.alloc();
            app.project.shapes.insert(id, SheetShape { id, sheet, kind, pts, style: st, layer: Default::default() });
            shapes.push(id);
        };
        for g in &w.group.graphics {
            match g {
                FrameGraphic::Line { a, b, width, style: ls, color, .. } => {
                    if a != b {
                        add(self, ShapeKind::Line, vec![map(*a), map(*b)], style(*width, *color, *ls, None));
                    }
                }
                FrameGraphic::Rect { a, b, width, style: ls, color, fill, .. } => add(self, ShapeKind::Rect, vec![map(*a), map(*b)], style(*width, *color, *ls, *fill)),
                FrameGraphic::Circle { c, r, width, style: ls, color, fill, .. } => {
                    add(self, ShapeKind::Ellipse, vec![map([c[0] - r, c[1] - r]), map([c[0] + r, c[1] + r])], style(*width, *color, *ls, *fill))
                }
                FrameGraphic::Poly { pts, closed, width, style: ls, color, fill, .. } => {
                    let v: Vec<[f32; 2]> = pts.iter().map(|p| map(*p)).collect();
                    if *closed && v.len() >= 3 {
                        add(self, ShapeKind::Polygon, v, style(*width, *color, *ls, *fill));
                    } else {
                        let n = if *closed { v.len() } else { v.len().saturating_sub(1) };
                        for i in 0..n {
                            let (a, b) = (v[i], v[(i + 1) % v.len()]);
                            if (a[0] - b[0]).abs() > 1e-4 || (a[1] - b[1]).abs() > 1e-4 {
                                add(self, ShapeKind::Line, vec![a, b], style(*width, *color, *ls, None));
                            }
                        }
                    }
                }
            }
        }
        for t in &w.group.texts {
            let id = self.project.alloc();
            let hh = (t.size * k).max(0.3);
            let mut ft = FreeText { id, sheet, x: 0.0, y: 0.0, h: hh, text: t.text.clone(), style: TextStyle::default(), w: 0.0, bh: 0.0, vertical: t.vertical, owner: None, field: None, field_part: Default::default() };
            ft.style.font = w.font;
            ft.style.color = t.color;
            ft.style.bold = t.bold;
            let [x, y] = map([t.x, t.y]);
            let len = t.text.lines().map(|l| crate::render::styled_text_width(l, hh, &ft.style)).fold(0.0f32, f32::max);
            if t.vertical {
                ft.x = x;
                ft.y = match t.align { Align::Left => y, Align::Center => y + len / 2.0, Align::Right => y + len };
            } else {
                ft.x = match t.align { Align::Left => x, Align::Center => x - len / 2.0, Align::Right => x - len };
                ft.y = y;
            }
            self.project.texts.insert(id, ft);
            texts.push(id);
        }
        self.project.touch();
        self.clear_selection();
        if w.select {
            if let Some(&s) = shapes.first() {
                self.sel = Some(Sel::Shape(s));
                self.extra_shapes = shapes[1..].to_vec();
                self.extra_texts = texts.clone();
            } else if let Some(&t) = texts.first() {
                self.sel = Some(Sel::Text(t));
                self.extra_texts = texts[1..].to_vec();
            }
        }
        self.log(format!("I - DXF '{}' imported on the sheet ({} shapes, {} texts)", w.name, shapes.len(), texts.len()));
        if !w.omitted.is_empty() {
            self.log(format!("W - DXF '{}' left out unsupported or unresolved entities: {}", w.name, crate::dxf::summarize_omitted(&w.omitted)));
        }
    }
}
