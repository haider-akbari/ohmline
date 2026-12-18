//! Shape bar: the drawing tools and the look of drawn shapes (bottom toolbar).

use crate::app::{App, Tool};
use crate::model::*;
use crate::shapes::{bbox, cloud};
use eframe::egui;

/// A shape button: the shape drawn small.
fn shape_button(ui: &mut egui::Ui, kind: ShapeKind, on: bool, enabled: bool) -> egui::Response {
    let resp = ui.add_enabled(enabled, egui::Button::selectable(on, "").min_size(egui::vec2(24.0, 22.0)));
    let r = resp.rect.shrink2(egui::vec2(5.0, 5.0));
    let c = if enabled { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let st = egui::Stroke::new(1.4, c);
    let p = ui.painter();
    let u = |x: f32, y: f32| egui::pos2(r.left() + x * r.width(), r.top() + y * r.height());
    match kind {
        ShapeKind::Line => {
            p.line_segment([u(0.0, 1.0), u(1.0, 0.0)], st);
        }
        ShapeKind::Rect => {
            p.rect_stroke(r, 0.0, st, egui::StrokeKind::Middle);
        }
        ShapeKind::Ellipse => {
            p.circle_stroke(r.center(), r.height() / 2.0, st);
        }
        ShapeKind::Curve => {
            let pts: Vec<egui::Pos2> = (0..=16).map(|i| {
                let t = i as f32 / 16.0;
                u(t, 0.5 - 0.45 * (t * std::f32::consts::TAU).sin())
            })
            .collect();
            p.add(egui::Shape::line(pts, st));
        }
        ShapeKind::Polygon => {
            p.add(egui::Shape::closed_line(vec![u(0.5, 0.0), u(1.0, 0.4), u(0.8, 1.0), u(0.2, 1.0), u(0.0, 0.4)], st));
        }
        ShapeKind::Cloud => {
            let poly = vec![[0.1, 0.15], [0.9, 0.15], [0.9, 0.85], [0.1, 0.85]];
            let pts: Vec<egui::Pos2> = cloud(&poly, 0.0).iter().map(|q| u(q[0], q[1])).collect();
            // the cloud's arcs at icon size: scale the outline
            let (lo, hi) = bbox(&cloud(&poly, 0.0));
            let fit: Vec<egui::Pos2> = pts
                .iter()
                .map(|q| {
                    let x = ((q.x - r.left()) / r.width() - lo[0]) / (hi[0] - lo[0]);
                    let y = ((q.y - r.top()) / r.height() - lo[1]) / (hi[1] - lo[1]);
                    u(x, y)
                })
                .collect();
            p.add(egui::Shape::closed_line(fit, st));
        }
    }
    resp
}

impl App {
    /// Shape bar: draw a line, rectangle, circle, curve, polygon or revision cloud, and set
    /// line width, colour, line type and fill (of the selected shapes, else of the next ones).
    pub(crate) fn shape_bar(&mut self, ui: &mut egui::Ui) {
        let has_sheet = self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some();
        let focus_properties = std::mem::take(&mut self.focus_shape_bar);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for k in ShapeKind::ALL {
                let on = matches!(&self.tool, Tool::Shape { kind, .. } if *kind == k);
                if shape_button(ui, k, on, has_sheet).on_hover_text(k.name()).clicked() {
                    self.clear_selection();
                    self.tool = Tool::Shape { kind: k, pts: vec![] };
                }
            }
            crate::icons::sep(ui);
            ui.spacing_mut().item_spacing.x = 4.0;
            let selection = self.selection_snapshot();
            let sel = selection.shapes.clone();
            let mut st = sel.first().and_then(|id| self.project.shapes.get(id)).map(|s| s.style).unwrap_or(self.shape_style);
            let st0 = st;
            let tip = if sel.is_empty() { "for the next shapes" } else { "for the selected shape(s)" };
            ui.label("Width");
            let width = ui.add(egui::DragValue::new(&mut st.width).range(0.05..=10.0).speed(0.01).max_decimals(2).suffix(" mm")).on_hover_text(format!("Line width {tip}"));
            if focus_properties {
                width.request_focus();
            }
            egui::ComboBox::from_id_salt("sh_w").width(14.0).selected_text("").show_ui(ui, |ui| {
                for v in [0.13, 0.18, 0.25, 0.35, 0.5, 0.7, 1.0, 1.4, 2.0] {
                    ui.selectable_value(&mut st.width, v, format!("{v} mm"));
                }
            });
            let mut rgb = st.color.unwrap_or(crate::render::INK);
            if ui.color_edit_button_srgb(&mut rgb).on_hover_text(format!("Line colour {tip}")).changed() {
                st.color = Some(rgb);
            }
            egui::ComboBox::from_id_salt("sh_line").width(86.0).selected_text(st.line.label()).show_ui(ui, |ui| {
                for l in [LineStyle::Solid, LineStyle::Dashed, LineStyle::Dotted, LineStyle::DashDot] {
                    ui.selectable_value(&mut st.line, l, l.label());
                }
            })
            .response
            .on_hover_text(format!("Line type {tip}"));
            let mut filled = st.fill.is_some();
            if ui.checkbox(&mut filled, "Fill").on_hover_text(format!("Fill closed shapes {tip}")).changed() {
                st.fill = if filled { Some(st.fill.unwrap_or([255, 240, 160])) } else { None };
            }
            if let Some(mut f) = st.fill {
                if ui.color_edit_button_srgb(&mut f).on_hover_text(format!("Fill colour {tip}")).changed() {
                    st.fill = Some(f);
                }
            }
            // U21: in front of or behind the drawing
            let layered = !sel.is_empty() || !selection.images.is_empty();
            crate::icons::sep(ui);
            if ui.add_enabled(layered, egui::Button::new("To Front")).on_hover_text("Bring the selected shapes and images in front of the drawing (right-click ▸ Display Order for one step)").clicked() {
                self.arrange_selected(Arrange::ToFront);
            }
            if ui.add_enabled(layered, egui::Button::new("To Back")).on_hover_text("Send the selected shapes and images behind the drawing").clicked() {
                self.arrange_selected(Arrange::ToBack);
            }
            if st == st0 {
                return;
            }
            if sel.is_empty() {
                self.shape_style = st;
                return;
            }
            // one undo step for a drag or a colour being picked, not one per frame
            self.checkpoint_edit("shape_style");
            for id in sel {
                if let Some(s) = self.project.shapes.get_mut(&id) {
                    // only what was changed here goes to every selected shape
                    if st.width != st0.width {
                        s.style.width = st.width;
                    }
                    if st.color != st0.color {
                        s.style.color = st.color;
                    }
                    if st.line != st0.line {
                        s.style.line = st.line;
                    }
                    if st.fill != st0.fill {
                        s.style.fill = st.fill;
                    }
                }
            }
            // the next shapes look like the last edited ones
            self.shape_style = st;
            self.project.touch();
        });
    }
}
