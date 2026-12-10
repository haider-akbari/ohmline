//! Menus, toolbars, trees, database browser, messages and preview.

use crate::app::*;
use crate::engine::{self, Severity};
use crate::icons::{self, Ico};
use crate::model::*;
use crate::render::{self, Pen};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind};

impl App {
    pub(crate) fn run_check(&mut self) {
        self.refresh();
        self.bottom_tab = BottomTab::Results;
        let e = self
            .derived
            .checks
            .iter()
            .filter(|c| c.severity == Severity::Error)
            .count();
        let w = self
            .derived
            .checks
            .iter()
            .filter(|c| c.severity == Severity::Warning)
            .count();
        self.log(format!("I - Check finished: {e} errors, {w} warnings"));
    }

    pub(crate) fn open_editor(&mut self) {
        let name = match &self.lib_sel {
            Some(LibSel::Comp(n, _)) => Some(n.clone()),
            _ => None,
        };
        self.editor.open_for(&self.lib, name.as_deref());
    }

    pub(crate) fn toolbars(&mut self, ui: &mut egui::Ui) {
        let has_sheet = self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some();
        let is_select = self.tool == Tool::Select;
        let is_wire = matches!(self.tool, Tool::Wire(_));
        let is_text = self.tool == Tool::Text;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            icons::grip(ui);
            if icons::button(ui, Ico::New, "New project", true, false) {
                self.file_cmd(crate::app::FileAct::New, &ui.ctx().clone());
            }
            if icons::button(ui, Ico::Open, "Open project", true, false) {
                self.file_cmd(crate::app::FileAct::Open, &ui.ctx().clone());
            }
            if icons::button(ui, Ico::SaveAs, "Save project as", true, false) {
                self.save(true);
            }
            if icons::button(ui, Ico::Save, "Save project", true, false) {
                self.save(false);
            }
            icons::sep(ui);
            let has_sel = self.sel.is_some();
            if icons::button(ui, Ico::Delete, "Delete selection", has_sel, false) {
                self.delete_selected();
            }
            if icons::button(
                ui,
                Ico::Rotate,
                "Rotate symbol",
                matches!(self.sel, Some(Sel::Gate(_))),
                false,
            ) {
                self.rotate_selected();
            }
            if icons::button(ui, Ico::DevProps, "Properties", has_sel, false) {
                self.open_props_for_sel();
            }
            icons::sep(ui);
            if icons::button(ui, Ico::Pdf, "Export PDF", true, false) {
                self.export_pdf();
            }
            if icons::button(ui, Ico::Help, "Keyboard help", true, false) {
                self.log("I - F1 lists every keyboard command (E3 default keys)");
            }
            icons::sep(ui);
            if icons::button(ui, Ico::Undo, "Undo", !self.undo.is_empty(), false) {
                self.do_undo();
            }
            if icons::button(ui, Ico::Redo, "Redo", !self.redo.is_empty(), false) {
                self.do_redo();
            }
            icons::sep(ui);
            if icons::button(
                ui,
                Ico::Select,
                "Select / move",
                has_sheet,
                is_select && has_sheet,
            ) {
                self.tool = Tool::Select;
            }
            if icons::button(ui, Ico::Text, "Insert text", has_sheet, is_text) {
                self.tool = Tool::Text;
            }
            if icons::button(ui, Ico::Wire, "Insert connection (C)", has_sheet, is_wire) {
                self.tool = Tool::Wire(vec![]);
            }
            if icons::button(
                ui,
                Ico::Net,
                "Highlight net of selected wire",
                matches!(self.sel, Some(Sel::Wire(_))) || self.hi_net.is_some(),
                self.hi_net.is_some(),
            ) {
                if self.hi_net.is_some() {
                    self.hi_net = None;
                } else if let Some(Sel::Wire(w)) = self.sel {
                    self.hi_net = self
                        .derived
                        .wirenet_of_wire
                        .get(&w)
                        .map(|k| self.derived.wirenets[*k].potential);
                }
            }
            icons::sep(ui);
            if icons::button(ui, Ico::ZoomIn, "Zoom in", has_sheet, false) {
                self.zoom_by(1.25);
            }
            if icons::button(ui, Ico::ZoomOut, "Zoom out", has_sheet, false) {
                self.zoom_by(0.8);
            }
            if icons::button(ui, Ico::ZoomFit, "Fit to window (O)", has_sheet, false) {
                self.need_fit = true;
            }
            icons::sep(ui);
            if icons::button(ui, Ico::Grid, "Show grid", has_sheet, self.show_grid) {
                self.show_grid = !self.show_grid;
            }
            if icons::button(
                ui,
                Ico::PrevSheet,
                "Previous sheet (PgUp)",
                !self.project.sheets.is_empty(),
                false,
            ) {
                self.step_sheet(-1);
            }
            if icons::button(
                ui,
                Ico::NextSheet,
                "Next sheet (PgDn)",
                !self.project.sheets.is_empty(),
                false,
            ) {
                self.step_sheet(1);
            }
            icons::sep(ui);
            if icons::button(ui, Ico::WireNum, "Automatic wire numbering", true, false) {
                self.run_numbering();
            }
            if icons::button(ui, Ico::ClearNum, "Clear wire numbers", true, false) {
                self.checkpoint();
                engine::clear_wire_numbers(&mut self.project);
                self.log("I - Wire numbers cleared");
            }
            if icons::button(ui, Ico::Renumber, "Renumber devices", true, false) {
                self.renumber_devices();
            }
            if icons::button(ui, Ico::Check, "Check project", true, false) {
                self.run_check();
            }
            icons::sep(ui);
            if icons::button(
                ui,
                Ico::Reports,
                "Reports: BOM, devices, wires, terminals",
                true,
                self.show_reports,
            ) {
                self.show_reports = !self.show_reports;
            }
            if icons::button(ui, Ico::Csv, "Export reports as CSV", true, false) {
                self.export_csv();
            }
            if icons::button(
                ui,
                Ico::CompEditor,
                "Component editor",
                true,
                self.editor.open,
            ) {
                self.open_editor();
            }
            if icons::button(
                ui,
                Ico::UpdateLib,
                "Update project from library",
                true,
                false,
            ) {
                self.update_from_library();
            }
            if icons::button(ui, Ico::Settings, "Project settings", true, false) {
                self.checkpoint();
                self.props = Some(Props::Project);
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            icons::grip(ui);
            if icons::button(ui, Ico::NewSheet, "Insert sheet", true, false) {
                self.add_sheet();
            }
            if icons::button(
                ui,
                Ico::DelSheet,
                "Delete current sheet",
                has_sheet && self.project.sheets.len() > 1,
                false,
            ) {
                self.delete_sheet();
            }
            if icons::button(ui, Ico::SheetProps, "Sheet properties", has_sheet, false) {
                self.checkpoint();
                self.props = Some(Props::Sheet(self.cur_sheet));
            }
            icons::sep(ui);
            if icons::button(
                ui,
                Ico::PlaceNext,
                "Place next symbol of the selected device (slave)",
                has_sheet && matches!(self.sel, Some(Sel::Gate(_))),
                false,
            ) {
                self.place_next_unplaced();
            }
            icons::sep(ui);
            ui.label("Grid");
            let mut g = self.project.settings.grid_mm;
            egui::ComboBox::from_id_salt("grid")
                .width(64.0)
                .selected_text(format!("{g} mm"))
                .show_ui(ui, |ui| {
                    for v in [1.0, 2.0, 4.0, 8.0] {
                        ui.selectable_value(&mut g, v, format!("{v} mm"));
                    }
                });
            if g != self.project.settings.grid_mm {
                self.project.settings.grid_mm = g;
                self.project.touch();
            }
            icons::sep(ui);
            ui.label("Wire numbers");
            let mut m = self.project.settings.numbering;
            let label = match m {
                WireNumbering::Number => "Number",
                WireNumbering::SheetNumber => "Sheet.Number",
                WireNumbering::Signal => "Signal",
            };
            egui::ComboBox::from_id_salt("numbering")
                .width(110.0)
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut m, WireNumbering::Number, "Number");
                    ui.selectable_value(&mut m, WireNumbering::SheetNumber, "Sheet.Number");
                    ui.selectable_value(&mut m, WireNumbering::Signal, "Signal");
                });
            if m != self.project.settings.numbering {
                self.project.settings.numbering = m;
                self.project.touch();
            }
            let mut ti = self.project.settings.terminals_interrupt;
            if ui.checkbox(&mut ti, "Terminals interrupt").changed() {
                self.project.settings.terminals_interrupt = ti;
                self.project.touch();
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            icons::grip(ui);
            ui.label("Wire colour");
            egui::ComboBox::from_id_salt("wcol").width(70.0).selected_text(self.wire_color.clone()).show_ui(ui, |ui| {
                for c in ["BK", "BU", "BN", "GY", "RD", "WH", "GNYE", "OG", "VT"] {
                    ui.selectable_value(&mut self.wire_color, c.to_string(), c);
                }
            });
            ui.label("Cross-section");
            egui::ComboBox::from_id_salt("wsec").width(76.0).selected_text(format!("{} mm²", self.wire_section)).show_ui(ui, |ui| {
                for c in ["0.5", "0.75", "1.0", "1.5", "2.5", "4", "6"] {
                    ui.selectable_value(&mut self.wire_section, c.to_string(), format!("{c} mm²"));
                }
            });
            let can = matches!(self.sel, Some(Sel::Wire(_)));
            if ui.add_enabled(can, egui::Button::new("Apply to connection")).on_hover_text("Set colour and cross-section on every segment of the selected wire's connection").clicked() {
                if let Some(Sel::Wire(w)) = self.sel {
                    if let Some(k) = self.derived.wirenet_of_wire.get(&w).copied() {
                        self.checkpoint();
                        for wid in self.derived.wirenets[k].wires.clone() {
                            if let Some(x) = self.project.wires.get_mut(&wid) {
                                x.color = self.wire_color.clone();
                                x.section = self.wire_section.clone();
                            }
                        }
                        self.project.touch();
                    }
                }
            }
            let mut udw = self.project.settings.use_default_wire;
            if ui.checkbox(&mut udw, "Wire marker").on_hover_text("Connect and use default wire: show mid-wire type marker (e.g. H07V-K 1.5mm²-BK)").changed() {
                self.project.settings.use_default_wire = udw;
                self.project.touch();
            }
            let mut cont = self.project.settings.wire_continuous;
            if ui.checkbox(&mut cont, "Continuous").on_hover_text("Stay in connection drawing mode after completing each connection").changed() {
                self.project.settings.wire_continuous = cont;
                self.project.touch();
            }
            icons::sep(ui);
            ui.label("Text height");
            egui::ComboBox::from_id_salt("th").width(70.0).selected_text(format!("{} mm", self.text_h)).show_ui(ui, |ui| {
                for v in [2.0, 2.5, 3.5, 5.0, 7.0] {
                    ui.selectable_value(&mut self.text_h, v, format!("{v} mm"));
                }
            });
            icons::sep(ui);
            let moving = self.drag.as_ref().map(|d| d.follow).unwrap_or(false);
            let status = match &self.tool {
                // as the original reports a move: position and shift, sheet coordinates in mm with
                // the origin at the bottom left (G6)
                _ if moving => match &self.drag {
                    Some(d) => {
                        let h = self.project.sheet_frame(self.cur_sheet).size()[1];
                        format!(
                            "Move to position ({:.0},{:.0}) Shift ({:.0},{:.0}) · click drops it · Esc aborts",
                            d.last[0],
                            h - d.last[1],
                            d.last[0] - d.orig[0],
                            d.orig[1] - d.last[1]
                        )
                    }
                    None => String::new(),
                },
                Tool::Select => "Select: click or drag a frame · drag a symbol, a wire segment or a junction dot to move it · F1 keys".to_string(),
                Tool::Wire(p) if p.is_empty() => "Connection: click a start point (Esc aborts)".into(),
                Tool::Wire(_) => format!(
                    "Connection: click bends · Space corner ({}) · Backspace back · click a pin/wire or right-click to end",
                    if self.wire_vfirst { "vertical first" } else { "horizontal first" }
                ),
                Tool::PlaceComp { name, .. } => {
                    let (h, l) = self.mouse_mm.map(|m| self.project.area_at(self.cur_sheet, m)).unwrap_or_default();
                    format!("Place {name} here as ={h} +{l} (from the field or sheet): click · R rotate · X / Y mirror · Esc ends")
                }
                Tool::Field { start: None } => "Field: click the first corner (or drag a frame); devices inside take its = and +".into(),
                Tool::Field { .. } => "Field: click the second corner".into(),
                Tool::PlaceGate { .. } => "Place symbol: click · R rotate · X / Y mirror · Esc cancels".into(),
                Tool::Text => "Text: click where the text goes".into(),
                Tool::Zoom { start: None } => "Zoom: click the first corner (or drag a frame)".into(),
                Tool::Autoconnect { start: None, .. } => "Autoconnect: click the first corner of the area (or drag a frame)".into(),
                Tool::Autoconnect { .. } => "Autoconnect: click the second corner".into(),
                Tool::Zoom { .. } => "Zoom: click the second corner".into(),
                Tool::Paste { items } => format!("Paste {} symbols: click to drop · R / X / Y orient · Esc aborts", items.len()),
                Tool::PlaceTerminal { strip, hla, loc, .. } => format!("Terminals {}{}: click places {}{}{} · each click the next number · R / X / Y orient · Esc ends", self.project.settings.sep_dev, strip, strip, self.project.settings.sep_pin, self.project.next_terminal_no_at(strip, hla, loc)),
            };
            ui.label(egui::RichText::new(status).color(Color32::from_rgb(90, 90, 90)));
        });
    }

    pub(crate) fn pane_title(ui: &mut egui::Ui, title: &str, active: bool) {
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            ui.label(egui::RichText::new(title).size(19.0).color(if active {
                TITLE_ACTIVE
            } else {
                TITLE_GREY
            }));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new("✕").size(11.0).color(TITLE_GREY));
                ui.label(egui::RichText::new("▫").size(11.0).color(TITLE_GREY));
                ui.label(egui::RichText::new("▼").size(9.0).color(TITLE_GREY));
            });
        });
    }

    pub(crate) fn tab_strip<T: PartialEq + Copy>(
        ui: &mut egui::Ui,
        cur: &mut T,
        items: &[(T, &str, Color32)],
    ) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (v, label, col) in items {
                let sel = *cur == *v;
                let (rect, resp) = ui.allocate_exact_size(
                    vec2(18.0 + label.len() as f32 * 5.9, 20.0),
                    Sense::click(),
                );
                let p = ui.painter();
                if sel {
                    p.rect_filled(rect, 0.0, Color32::WHITE);
                    p.rect_stroke(
                        rect,
                        0.0,
                        Stroke::new(1.0, Color32::from_rgb(190, 190, 190)),
                        StrokeKind::Inside,
                    );
                }
                let ib = Rect::from_min_size(rect.min + vec2(3.0, 5.0), vec2(9.0, 11.0));
                p.rect_filled(ib, 0.0, *col);
                p.rect_stroke(
                    ib,
                    0.0,
                    Stroke::new(1.0, Color32::from_rgb(70, 70, 70)),
                    StrokeKind::Inside,
                );
                p.text(
                    rect.min + vec2(15.0, 10.0),
                    Align2::LEFT_CENTER,
                    *label,
                    FontId::proportional(11.0),
                    Color32::BLACK,
                );
                if sel {
                    p.line_segment(
                        [rect.left_bottom(), rect.right_bottom()],
                        Stroke::new(2.0, Color32::from_rgb(240, 196, 64)),
                    );
                }
                if resp.clicked() {
                    *cur = *v;
                }
            }
        });
    }

    pub(crate) fn left_panel(&mut self, ui: &mut egui::Ui) {
        let title = match self.left_tab {
            LeftTab::Sheet => "Sheets",
            LeftTab::Devices => "Devices",
            LeftTab::PanelPlaced => "Panel - Placed",
            LeftTab::PanelNotPlaced => "Panel - Not Placed",
            LeftTab::Signals => "Signals",
        };
        Self::pane_title(ui, title, false);
        let avail = ui.available_height() - 26.0;
        egui::Frame::new()
            .fill(Color32::WHITE)
            .stroke(Stroke::new(1.0, Color32::from_rgb(200, 200, 200)))
            .show(ui, |ui| {
                ui.set_min_height(avail);
                ui.set_width(ui.available_width());
                egui::ScrollArea::both()
                    .id_salt("left_scroll")
                    .max_height(avail)
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.left_tab {
                        LeftTab::Sheet => self.sheet_tree(ui),
                        LeftTab::Devices => self.device_tree(ui),
                        LeftTab::PanelPlaced => self.panel_tree(ui, true),
                        LeftTab::PanelNotPlaced => self.panel_tree(ui, false),
                        LeftTab::Signals => self.signal_tree(ui),
                    });
            });
        if self.left_tab != LeftTab::Sheet
            && self.sheet_drag.is_some()
            && ui.input(|i| i.pointer.any_released())
        {
            self.sheet_drag = None;
        }
        if self.left_tab != LeftTab::Devices
            && self.dev_drag.is_some()
            && ui.input(|i| i.pointer.any_released())
        {
            self.dev_drag = None;
        }
        let mut t = self.left_tab;
        Self::tab_strip(
            ui,
            &mut t,
            &[
                (LeftTab::Sheet, "Sheets", Color32::WHITE),
                (LeftTab::Devices, "Devices", Color32::from_rgb(90, 190, 90)),
                (
                    LeftTab::PanelPlaced,
                    "Panel - Pla...",
                    Color32::from_rgb(110, 200, 90),
                ),
                (
                    LeftTab::PanelNotPlaced,
                    "Panel - Not...",
                    Color32::from_rgb(230, 200, 60),
                ),
                (LeftTab::Signals, "Signals", Color32::from_rgb(240, 200, 60)),
            ],
        );
        self.left_tab = t;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tree_row(
        ui: &mut egui::Ui,
        indent: f32,
        expander: Option<bool>,
        icon: u8,
        text: &str,
        info: &str,
        selected: bool,
    ) -> egui::Response {
        let w = ui.available_width().max(200.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 16.0), Sense::click_and_drag());
        let p = ui.painter();
        let x = rect.min.x + 4.0 + indent;
        let cy = rect.center().y;
        if let Some(open) = expander {
            let b = Rect::from_center_size(pos2(x + 4.0, cy), vec2(8.0, 8.0));
            p.rect_stroke(
                b,
                0.0,
                Stroke::new(1.0, Color32::from_rgb(140, 140, 140)),
                StrokeKind::Inside,
            );
            p.line_segment(
                [pos2(b.min.x + 2.0, cy), pos2(b.max.x - 2.0, cy)],
                Stroke::new(1.0, Color32::BLACK),
            );
            if !open {
                p.line_segment(
                    [
                        pos2(b.center().x, b.min.y + 2.0),
                        pos2(b.center().x, b.max.y - 2.0),
                    ],
                    Stroke::new(1.0, Color32::BLACK),
                );
            }
        }
        let ix = x + 12.0;
        match icon {
            1 => {
                let cb = Rect::from_min_size(pos2(ix, cy - 5.0), vec2(10.0, 10.0));
                p.rect_stroke(
                    cb,
                    0.0,
                    Stroke::new(1.0, Color32::from_rgb(110, 110, 110)),
                    StrokeKind::Inside,
                );
                p.line_segment(
                    [pos2(cb.min.x + 2.0, cy), pos2(cb.min.x + 4.0, cy + 3.0)],
                    Stroke::new(1.4, Color32::from_rgb(200, 30, 30)),
                );
                p.line_segment(
                    [
                        pos2(cb.min.x + 4.0, cy + 3.0),
                        pos2(cb.max.x - 1.5, cy - 3.5),
                    ],
                    Stroke::new(1.4, Color32::from_rgb(200, 30, 30)),
                );
                let pg = Rect::from_min_size(pos2(ix + 13.0, cy - 6.0), vec2(9.0, 12.0));
                p.rect_filled(pg, 0.0, Color32::WHITE);
                p.rect_stroke(
                    pg,
                    0.0,
                    Stroke::new(1.0, Color32::from_rgb(60, 60, 60)),
                    StrokeKind::Inside,
                );
            }
            2 => {
                let f = Rect::from_min_size(pos2(ix, cy - 5.0), vec2(14.0, 10.0));
                p.rect_filled(f, 1.0, Color32::from_rgb(244, 204, 84));
                p.rect_stroke(
                    f,
                    1.0,
                    Stroke::new(1.0, Color32::from_rgb(176, 132, 30)),
                    StrokeKind::Inside,
                );
            }
            3 => {
                let pg = Rect::from_min_size(pos2(ix, cy - 6.0), vec2(10.0, 12.0));
                p.rect_filled(pg, 0.0, Color32::WHITE);
                p.rect_stroke(
                    pg,
                    0.0,
                    Stroke::new(1.0, Color32::from_rgb(30, 30, 30)),
                    StrokeKind::Inside,
                );
                p.line_segment(
                    [
                        pos2(pg.min.x + 2.0, pg.min.y + 3.0),
                        pos2(pg.max.x - 2.0, pg.min.y + 3.0),
                    ],
                    Stroke::new(1.0, Color32::from_rgb(200, 40, 40)),
                );
            }
            4 => {
                for (i, c) in [
                    Color32::from_rgb(30, 60, 200),
                    Color32::from_rgb(40, 160, 60),
                    Color32::from_rgb(210, 40, 40),
                ]
                .iter()
                .enumerate()
                {
                    p.rect_filled(
                        Rect::from_min_size(pos2(ix + i as f32 * 4.0, cy - 5.0), vec2(4.0, 10.0)),
                        0.0,
                        *c,
                    );
                }
            }
            5 => {
                p.circle_filled(pos2(ix + 5.0, cy), 3.0, Color32::from_rgb(40, 150, 64));
            }
            6 => {
                p.circle_stroke(
                    pos2(ix + 5.0, cy),
                    3.0,
                    Stroke::new(1.0, Color32::from_rgb(150, 150, 150)),
                );
            }
            _ => {}
        }
        let tx = ix + if icon == 1 { 26.0 } else { 17.0 };
        if selected {
            let tw = text.chars().count() as f32 * 7.0 + 6.0;
            p.rect_filled(
                Rect::from_min_size(pos2(tx - 2.0, rect.min.y), vec2(tw, 16.0)),
                0.0,
                Color32::from_rgb(204, 228, 247),
            );
        }
        p.text(
            pos2(tx, cy),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(12.0),
            Color32::BLACK,
        );
        if !info.is_empty() {
            let ix2 = (rect.min.x + 154.0).max(tx + text.chars().count() as f32 * 7.0 + 10.0);
            p.text(
                pos2(ix2, cy),
                Align2::LEFT_CENTER,
                info,
                FontId::proportional(11.5),
                Color32::from_rgb(70, 70, 70),
            );
        }
        resp
    }

    fn signal_tree(&mut self, ui: &mut egui::Ui) {
        // as in the original: "Signals" column, project, "Project Signals" folder, one "Sig <name>"
        // row per signal (named ones first, then the automatic #n ones)
        ui.spacing_mut().item_spacing.y = 0.0;
        let w = ui.available_width();
        let (hr, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
        ui.painter().text(
            hr.min + vec2(4.0, 9.0),
            Align2::LEFT_CENTER,
            "Signals",
            FontId::proportional(12.0),
            Color32::BLACK,
        );
        let pots = &self.derived.potentials;
        let mut list: Vec<(bool, String, usize, usize)> = pots
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.pins.is_empty())
            .map(|(i, p)| (!p.user, p.signal.clone(), i, p.pins.len()))
            .collect();
        list.sort_by(|a, b| (a.0, natural(&a.1)).cmp(&(b.0, natural(&b.1))));
        Self::tree_row(
            ui,
            0.0,
            Some(true),
            3,
            &self.project.name.clone(),
            "",
            false,
        );
        let fid = ui.make_persistent_id("sig_folder_open");
        let open: bool = ui.data_mut(|d| *d.get_temp_mut_or(fid, true));
        if Self::tree_row(ui, 16.0, Some(open), 2, "Project Signals", "", false).clicked() {
            ui.data_mut(|d| d.insert_temp(fid, !open));
        }
        if !open {
            return;
        }
        let mut act: Option<(usize, bool)> = None;
        for (_, name, k, n) in list {
            let (rect, r) = ui.allocate_exact_size(vec2(w.max(200.0), 16.0), Sense::click());
            let p = ui.painter();
            if self.hi_net == Some(k) {
                p.rect_filled(
                    Rect::from_min_max(pos2(rect.min.x + 52.0, rect.min.y), rect.max),
                    0.0,
                    Color32::from_rgb(204, 228, 247),
                );
            }
            p.text(
                pos2(rect.min.x + 56.0, rect.center().y),
                Align2::LEFT_CENTER,
                "Sig",
                FontId::new(11.5, egui::FontFamily::Proportional),
                Color32::BLACK,
            );
            p.text(
                pos2(rect.min.x + 57.0, rect.center().y),
                Align2::LEFT_CENTER,
                "Sig",
                FontId::new(11.5, egui::FontFamily::Proportional),
                Color32::BLACK,
            );
            p.text(
                pos2(rect.min.x + 80.0, rect.center().y),
                Align2::LEFT_CENTER,
                &name,
                FontId::proportional(12.0),
                Color32::BLACK,
            );
            let r = r.on_hover_text(format!("{n} pins"));
            if r.clicked() {
                act = Some((k, self.hi_net == Some(k)));
            }
            r.context_menu(|ui| {
                if crate::menus::item(ui, "Highlight", "", true) {
                    act = Some((k, false));
                }
                if crate::menus::item(ui, "Highlight Conductor Logic Lines of Signal", "F6", true) {
                    act = Some((k, false));
                }
                crate::menus::item(ui, "Place", "", false);
                crate::menus::item(ui, "Signal Format...", "", false);
                crate::menus::item(ui, "Signal Properties...", "", false);
            });
        }
        if let Some((k, was)) = act {
            self.hi_net = if was { None } else { Some(k) };
        }
    }

    pub(crate) fn right_panel(&mut self, ui: &mut egui::Ui) {
        Self::pane_title(ui, "Component", true);
        let mut articles: Vec<String> = self
            .lib
            .current_components()
            .map(|c| c.part_number.clone())
            .filter(|s| !s.is_empty())
            .collect();
        articles.sort();
        articles.dedup();
        let mut descs: Vec<String> = self
            .lib
            .current_components()
            .map(|c| c.description.clone())
            .filter(|s| !s.is_empty())
            .collect();
        descs.sort();
        descs.dedup();
        let w = ui.available_width() - 100.0;
        egui::Grid::new("filters")
            .num_columns(2)
            .spacing([6.0, 4.0])
            .show(ui, |ui| {
                for (label, value, list) in [
                    ("Article number", &mut self.filter_article, &articles),
                    ("Description", &mut self.filter_desc, &descs),
                ] {
                    let lr = ui.label(label);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add(
                            egui::TextEdit::singleline(value)
                                .hint_text("<All>")
                                .desired_width((w - 22.0).max(60.0)),
                        )
                        .labelled_by(lr.id);
                        egui::ComboBox::from_id_salt(label)
                            .width(18.0)
                            .selected_text("")
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(value.is_empty(), "<All>").clicked() {
                                    value.clear();
                                }
                                for a in list.iter() {
                                    if ui.selectable_label(value == a, a).clicked() {
                                        *value = a.clone();
                                    }
                                }
                            })
                            .response
                            .labelled_by(lr.id);
                    });
                    ui.end_row();
                }
            });
        ui.vertical_centered(|ui| {
            if ui
                .add(egui::Button::new("Reset search").min_size(vec2(104.0, 18.0)))
                .clicked()
            {
                self.filter_article.clear();
                self.filter_desc.clear();
            }
        });
        ui.add_space(4.0);
        let avail = ui.available_height() - 26.0;
        egui::Frame::new()
            .fill(Color32::WHITE)
            .stroke(Stroke::new(1.0, Color32::from_rgb(200, 200, 200)))
            .show(ui, |ui| {
                ui.set_min_height(avail);
                ui.set_width(ui.available_width());
                let w = ui.available_width();
                let (hr, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
                let p = ui.painter();
                let head = match self.right_tab {
                    RightTab::Component => "Component",
                    RightTab::Symbol => "Symbol",
                    RightTab::Misc => "Misc",
                };
                p.text(
                    hr.min + vec2(4.0, 9.0),
                    Align2::LEFT_CENTER,
                    head,
                    FontId::proportional(12.0),
                    Color32::BLACK,
                );
                p.line_segment(
                    [
                        pos2(hr.min.x + w * 0.66, hr.min.y),
                        pos2(hr.min.x + w * 0.66, hr.max.y),
                    ],
                    Stroke::new(1.0, Color32::from_rgb(210, 210, 210)),
                );
                p.text(
                    hr.min + vec2(w * 0.66 + 6.0, 9.0),
                    Align2::LEFT_CENTER,
                    "Characteristic",
                    FontId::proportional(12.0),
                    Color32::BLACK,
                );
                egui::ScrollArea::both()
                    .id_salt("db_scroll")
                    .max_height(avail - 20.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        match self.right_tab {
                            RightTab::Component => self.component_tree(ui, w),
                            RightTab::Symbol => self.symbol_tree(ui, w),
                            RightTab::Misc => self.misc_tree(ui, w),
                        }
                    });
            });
        let mut t = self.right_tab;
        Self::tab_strip(
            ui,
            &mut t,
            &[
                (
                    RightTab::Component,
                    "Component",
                    Color32::from_rgb(60, 120, 220),
                ),
                (RightTab::Symbol, "Symbol", Color32::from_rgb(80, 180, 80)),
                (RightTab::Misc, "Misc", Color32::from_rgb(220, 60, 60)),
            ],
        );
        self.right_tab = t;
    }

    #[allow(clippy::too_many_arguments)]
    fn lib_row(
        ui: &mut egui::Ui,
        w: f32,
        indent: f32,
        expander: Option<bool>,
        folder: bool,
        text: &str,
        info: &str,
        selected: bool,
    ) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 16.0), Sense::click_and_drag());
        let p = ui.painter();
        let x = rect.min.x + 4.0 + indent;
        let cy = rect.center().y;
        if let Some(open) = expander {
            let b = Rect::from_center_size(pos2(x + 4.0, cy), vec2(8.0, 8.0));
            p.rect_stroke(
                b,
                0.0,
                Stroke::new(1.0, Color32::from_rgb(140, 140, 140)),
                StrokeKind::Inside,
            );
            p.line_segment(
                [pos2(b.min.x + 2.0, cy), pos2(b.max.x - 2.0, cy)],
                Stroke::new(1.0, Color32::BLACK),
            );
            if !open {
                p.line_segment(
                    [
                        pos2(b.center().x, b.min.y + 2.0),
                        pos2(b.center().x, b.max.y - 2.0),
                    ],
                    Stroke::new(1.0, Color32::BLACK),
                );
            }
        }
        let ix = x + 13.0;
        if folder {
            let f = Rect::from_min_size(pos2(ix, cy - 5.0), vec2(15.0, 10.0));
            p.rect_filled(f, 1.0, Color32::from_rgb(244, 204, 84));
            p.rect_stroke(
                f,
                1.0,
                Stroke::new(1.0, Color32::from_rgb(176, 132, 30)),
                StrokeKind::Inside,
            );
        } else {
            let b = Rect::from_min_size(pos2(ix + 2.0, cy - 5.0), vec2(10.0, 10.0));
            p.rect_filled(b, 0.0, Color32::from_rgb(236, 242, 252));
            p.rect_stroke(
                b,
                0.0,
                Stroke::new(1.0, Color32::from_rgb(40, 90, 190)),
                StrokeKind::Inside,
            );
        }
        let tx = ix + 19.0;
        let col_x = rect.min.x + w * 0.66;
        if selected {
            p.rect_filled(
                Rect::from_min_max(pos2(tx - 2.0, rect.min.y), pos2(col_x - 2.0, rect.max.y)),
                0.0,
                Color32::from_rgb(204, 228, 247),
            );
        }
        let clip = Rect::from_min_max(rect.min, pos2(col_x - 4.0, rect.max.y));
        p.with_clip_rect(clip).text(
            pos2(tx, cy),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(12.0),
            Color32::BLACK,
        );
        p.text(
            pos2(col_x + 6.0, cy),
            Align2::LEFT_CENTER,
            info,
            FontId::proportional(11.5),
            Color32::from_rgb(60, 60, 60),
        );
        resp
    }

    fn component_tree(&mut self, ui: &mut egui::Ui, w: f32) {
        let fa = self.filter_article.to_lowercase();
        let fd = self.filter_desc.to_lowercase();
        let mut groups: std::collections::BTreeMap<String, Vec<(String, u32, String, String)>> =
            Default::default();
        for c in self.lib.current_components() {
            if c.kind == CompKind::SignalRef {
                continue;
            }
            // `*` and `?` are wildcards as in the original (G21); plain text still finds a part
            if !fa.is_empty()
                && !crate::model::text_matches(&c.part_number, &fa)
                && !crate::model::text_matches(&c.name, &fa)
            {
                continue;
            }
            if !fd.is_empty() && !crate::model::text_matches(&c.description, &fd) {
                continue;
            }
            let folder = c
                .class_path
                .first()
                .cloned()
                .unwrap_or_else(|| "Unclassified".into());
            groups.entry(folder).or_default().push((
                c.name.clone(),
                c.version,
                c.part_number.clone(),
                c.description.clone(),
            ));
        }
        let root = self.lib_path.display().to_string();
        Self::lib_row(ui, w, 0.0, Some(true), false, &root, "", false)
            .on_hover_text("Component library file");
        let filtering = !fa.is_empty() || !fd.is_empty();
        let mut action: Option<(String, u32, bool)> = None;
        let mut sym_pick: Option<String> = None;
        let mut edit: Option<String> = None;
        for (folder, items) in groups {
            let id = ui.make_persistent_id(("folder", &folder));
            let mut open = ui.data_mut(|d| *d.get_temp_mut_or(id, false));
            let r = Self::lib_row(
                ui,
                w,
                16.0,
                Some(open || filtering),
                true,
                &folder,
                "",
                false,
            );
            if r.clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_temp(id, open));
            }
            if open || filtering {
                for (name, ver, pn, desc) in items {
                    let comp_id = ui.make_persistent_id(("comp_exp", &name, ver));
                    let mut comp_open = ui.data_mut(|d| *d.get_temp_mut_or(comp_id, false));
                    let sel = self.lib_sel == Some(LibSel::Comp(name.clone(), ver));
                    let gates_info: Vec<(u32, String, String)> = self
                        .lib
                        .component(&name, ver)
                        .map(|c| {
                            c.gates
                                .iter()
                                .map(|g| {
                                    let pins = g
                                        .map
                                        .iter()
                                        .filter_map(|(_, pno)| c.pin(*pno).map(|p| p.name.clone()))
                                        .collect::<Vec<_>>()
                                        .join(",");
                                    (g.no, g.symbol.clone(), pins)
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let r = Self::lib_row(ui, w, 32.0, Some(comp_open), false, &name, &pn, sel)
                        .on_hover_text(&desc);
                    let exp_max_x = r.rect.min.x + 32.0 + 14.0;
                    if r.clicked() {
                        if r.interact_pointer_pos()
                            .map(|p| p.x <= exp_max_x)
                            .unwrap_or(false)
                        {
                            comp_open = !comp_open;
                            ui.data_mut(|d| d.insert_temp(comp_id, comp_open));
                        }
                        action = Some((name.clone(), ver, false));
                    }
                    // G22: double-click expands/collapses the component row (placement is by drag or context menu)
                    if r.double_clicked() {
                        comp_open = !comp_open;
                        ui.data_mut(|d| d.insert_temp(comp_id, comp_open));
                        action = Some((name.clone(), ver, false));
                    }
                    if r.drag_started() {
                        action = Some((name.clone(), ver, true));
                    }
                    if !r.long_touched() {
                        r.context_menu(|ui| {
                            if ui.button("Place on sheet").clicked() {
                                action = Some((name.clone(), ver, true));
                                ui.close();
                            }
                            if ui.button("Edit component…").clicked() {
                                edit = Some(name.clone());
                                ui.close();
                            }
                        });
                    }
                    if comp_open {
                        for (gno, sym_name, pins) in gates_info {
                            let ssel = self.lib_sel == Some(LibSel::Symbol(sym_name.clone()));
                            let lbl = format!("{} (slot {gno})", sym_name);
                            let sr = Self::lib_row(ui, w, 48.0, None, false, &lbl, &pins, ssel);
                            if sr.clicked() {
                                sym_pick = Some(sym_name.clone());
                            }
                            if sr.drag_started() {
                                action = Some((name.clone(), ver, true));
                            }
                        }
                    }
                }
            }
        }
        if let Some(sn) = sym_pick {
            self.lib_sel = Some(LibSel::Symbol(sn));
            self.tree_pick = None;
        }
        if let Some((n, v, place)) = action {
            self.lib_sel = Some(LibSel::Comp(n.clone(), v));
            self.tree_pick = None;
            if place {
                self.start_place_comp(&n, v);
            }
        }
        if let Some(n) = edit {
            self.editor.open_for(&self.lib, Some(&n));
        }
    }

    fn symbol_tree(&mut self, ui: &mut egui::Ui, w: f32) {
        ui.horizontal(|ui| {
            if ui.small_button("+ New symbol…").clicked() {
                self.editor.open_symbol(&self.lib, None);
            }
        });
        let mut groups: std::collections::BTreeMap<String, Vec<(String, String)>> =
            Default::default();
        for s in &self.lib.symbols {
            groups
                .entry(s.class.clone())
                .or_default()
                .push((s.name.clone(), s.description.clone()));
        }
        let mut pick = None;
        let mut edit_sym = None;
        let mut place: Option<String> = None;
        for (folder, items) in groups {
            Self::lib_row(ui, w, 0.0, Some(true), true, &folder, "", false);
            for (n, d) in items {
                let sel = self.lib_sel == Some(LibSel::Symbol(n.clone()));
                let r = Self::lib_row(ui, w, 16.0, None, false, &n, &d, sel);
                if r.clicked() {
                    pick = Some(n.clone());
                }
                // drag (or double-click) a symbol onto the sheet: a graphical symbol with connections
                if r.drag_started() || r.double_clicked() {
                    place = Some(n.clone());
                }
                let r = r.on_hover_text("Drag onto a schematic sheet to place this symbol on its own (graphical, with connection points)");
                if !r.long_touched() {
                    r.context_menu(|ui| {
                        if ui.button("Place on sheet").clicked() {
                            place = Some(n.clone());
                            ui.close();
                        }
                        if ui.button("Edit symbol…").clicked() {
                            edit_sym = Some(n.clone());
                            ui.close();
                        }
                    });
                }
            }
        }
        if let Some(n) = pick {
            self.lib_sel = Some(LibSel::Symbol(n));
            self.tree_pick = None;
        }
        if let Some(n) = edit_sym {
            self.editor.open_symbol(&self.lib, Some(&n));
        }
        if let Some(n) = place {
            self.lib_sel = Some(LibSel::Symbol(n.clone()));
            self.start_place_symbol(&n);
        }
    }

    fn misc_tree(&mut self, ui: &mut egui::Ui, w: f32) {
        Self::lib_row(ui, w, 0.0, Some(true), true, "Signal references", "", false);
        let mut action = None;
        let items: Vec<(String, u32, String)> = self
            .lib
            .current_components()
            .filter(|c| c.kind == CompKind::SignalRef)
            .map(|c| (c.name.clone(), c.version, c.description.clone()))
            .collect();
        for (n, v, d) in items {
            let sel = self.lib_sel == Some(LibSel::Comp(n.clone(), v));
            let r = Self::lib_row(ui, w, 16.0, None, false, &n, &d, sel);
            if r.clicked() {
                action = Some((n.clone(), v, false));
            }
            if r.double_clicked() || r.drag_started() {
                action = Some((n.clone(), v, true));
            }
        }
        Self::lib_row(ui, w, 0.0, Some(true), true, "Sheet formats", "", false);
        Self::lib_row(
            ui,
            w,
            16.0,
            None,
            false,
            "A3 landscape, 8 columns x 6 rows",
            "420 x 297 mm",
            false,
        );
        if let Some((n, v, place)) = action {
            self.lib_sel = Some(LibSel::Comp(n.clone(), v));
            self.tree_pick = None;
            if place {
                self.start_place_comp(&n, v);
            }
        }
    }

    pub(crate) fn bottom_area(&mut self, ui: &mut egui::Ui) {
        if self.show_preview {
            egui::Panel::right("preview")
                .exact_size(340.0)
                .resizable(false)
                .frame(egui::Frame::new().fill(PANEL_BG))
                .show(ui, |ui| {
                    Self::pane_title(ui, "Preview", false);
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(
                            ui.available_width() - 4.0,
                            (ui.available_height() - 4.0).max(10.0),
                        ),
                        Sense::hover(),
                    );
                    let p = ui.painter_at(rect);
                    p.rect_filled(rect, 0.0, Color32::WHITE);
                    self.draw_preview(&p, rect.shrink(6.0));
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL_BG))
            .show(ui, |ui| {
                Self::pane_title(ui, "Messages", false);
                let avail = ui.available_height() - 26.0;
                let mut goto: Option<(Id, Option<[f32; 2]>)> = None;
                egui::Frame::new().fill(Color32::WHITE).show(ui, |ui| {
                    ui.set_min_height(avail);
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::both()
                        .id_salt("msg_scroll")
                        .max_height(avail)
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            match self.bottom_tab {
                                BottomTab::Messages => {
                                    for m in &self.messages {
                                        let col = if m.starts_with("E -") {
                                            Color32::from_rgb(180, 0, 0)
                                        } else {
                                            Color32::BLACK
                                        };
                                        ui.label(
                                            egui::RichText::new(m)
                                                .font(FontId::monospace(13.0))
                                                .color(col),
                                        );
                                    }
                                }
                                BottomTab::Results => {
                                    if self.derived.checks.is_empty() {
                                        ui.label(
                                            egui::RichText::new("No problems found.")
                                                .font(FontId::monospace(13.0)),
                                        );
                                    }
                                    for c in &self.derived.checks {
                                        let (tag, col) = match c.severity {
                                            Severity::Error => {
                                                ("E -", Color32::from_rgb(190, 0, 0))
                                            }
                                            Severity::Warning => {
                                                ("W -", Color32::from_rgb(170, 110, 0))
                                            }
                                            Severity::Info => {
                                                ("I -", Color32::from_rgb(60, 60, 60))
                                            }
                                        };
                                        let r = ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(format!("{tag} {}", c.text))
                                                    .font(FontId::monospace(13.0))
                                                    .color(col),
                                            )
                                            .sense(Sense::click()),
                                        );
                                        if r.clicked() {
                                            if let Some(s) = c.sheet {
                                                goto = Some((s, c.at));
                                            }
                                        }
                                    }
                                }
                            }
                        });
                });
                if let Some((s, at)) = goto {
                    self.goto_sheet(s);
                    self.center_on = at;
                }
                let mut t = self.bottom_tab;
                Self::tab_strip(
                    ui,
                    &mut t,
                    &[
                        (
                            BottomTab::Messages,
                            "Messages",
                            Color32::from_rgb(220, 220, 230),
                        ),
                        (
                            BottomTab::Results,
                            "Results",
                            Color32::from_rgb(200, 220, 240),
                        ),
                    ],
                );
                self.bottom_tab = t;
            });
    }

    /// The selected tree item in the Preview window, as the original shows it: a device or symbol
    /// as its symbol with the designation (=HLA +LOC -NAME) and part number beside it, a sheet as
    /// a thumbnail of that sheet. Returns false when there is nothing to show.
    fn draw_tree_pick(&self, p: &egui::Painter, rect: Rect) -> bool {
        let gate = match self.tree_pick {
            Some(TreePick::Sheet(s)) => {
                if self.project.sheet(s).is_none() {
                    return false;
                }
                let [sw, sh] = self.project.sheet_frame(s).size();
                let z = (rect.width() / sw).min(rect.height() / sh);
                let origin = rect.center() - vec2(sw * z / 2.0, sh * z / 2.0);
                p.rect_filled(
                    Rect::from_min_size(origin, vec2(sw * z, sh * z)),
                    0.0,
                    Color32::WHITE,
                );
                let mut pen = EguiPen {
                    painter: p.clone(),
                    origin,
                    z,
                    open_ends: false,
                };
                render::draw_sheet(&self.project, &self.derived, s, &mut pen);
                return true;
            }
            Some(TreePick::Gate(g)) => self.project.gates.get(&g).cloned(),
            Some(TreePick::Device(d)) => {
                let mut gs: Vec<GateInst> =
                    self.project.device_gates(d).into_iter().cloned().collect();
                gs.sort_by_key(|g| g.gate_no);
                gs.into_iter().next()
            }
            None => None,
        };
        let Some(g) = gate else { return false };
        let Some(dev) = self.project.devices.get(&g.device) else {
            return false;
        };
        let Some((comp, _, sym)) = self.project.gate_def(&g) else {
            return false;
        };
        let (lo, hi) = sym.bbox();
        // room on the left for the designation, like the original
        let label_w = 0.38 * rect.width();
        let area = Rect::from_min_max(pos2(rect.min.x + label_w, rect.min.y), rect.max);
        let w = (hi[0] - lo[0]).max(1.0) + 8.0;
        let h = (hi[1] - lo[1]).max(1.0) + 8.0;
        let z = (area.width() / w).min(area.height() / h).min(10.0);
        let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let origin = area.center() - vec2(c[0] * z, c[1] * z);
        let mut pen = EguiPen {
            painter: p.clone(),
            origin,
            z,
            open_ends: false,
        };
        render::draw_symbol_graphics(sym, 0, [0.0, 0.0], &mut pen, render::INK);
        let sep = &self.project.settings;
        let mut lines: Vec<String> = vec![];
        if !dev.hla.is_empty() {
            lines.push(format!("{}{}", sep.sep_hla, dev.hla));
        }
        if !dev.loc.is_empty() {
            lines.push(format!("{}{}", sep.sep_loc, dev.loc));
        }
        lines.push(format!("{}{}", sep.sep_dev, dev.name));
        let font = FontId::proportional(15.0);
        let lh = 17.0;
        let top = rect.center().y - lh * lines.len() as f32 / 2.0;
        for (i, l) in lines.iter().enumerate() {
            p.text(
                pos2(area.min.x - 6.0, top + lh * (i as f32 + 0.5)),
                Align2::RIGHT_CENTER,
                l,
                font.clone(),
                Color32::BLACK,
            );
        }
        if !comp.part_number.is_empty() {
            p.text(
                pos2(area.min.x - 6.0, top + lh * (lines.len() as f32 + 0.4)),
                Align2::RIGHT_CENTER,
                &comp.part_number,
                FontId::proportional(11.0),
                Color32::from_rgb(60, 60, 60),
            );
        }
        true
    }

    fn draw_embedded_image(p: &egui::Painter, rect: Rect, pic: &EmbeddedImage) -> bool {
        if pic.width == 0 || pic.height == 0 {
            return false;
        }
        let Some(rgba) = pic.to_rgba() else {
            return false;
        };
        let scale = (rect.width() / pic.width as f32).min(rect.height() / pic.height as f32);
        let draw_w = pic.width as f32 * scale;
        let draw_h = pic.height as f32 * scale;
        let origin = rect.center() - vec2(draw_w / 2.0, draw_h / 2.0);
        // Subsample large images so immediate-mode preview painting stays crisp and fast
        let step_x = ((pic.width as f32 / 96.0).ceil() as u32).max(1);
        let step_y = ((pic.height as f32 / 96.0).ceil() as u32).max(1);
        let pw = step_x as f32 * scale;
        let ph = step_y as f32 * scale;
        let mut y = 0u32;
        while y < pic.height {
            let mut x = 0u32;
            while x < pic.width {
                let idx = ((y * pic.width + x) * 4) as usize;
                let a = rgba[idx + 3];
                if a > 8 {
                    let col =
                        Color32::from_rgba_unmultiplied(rgba[idx], rgba[idx + 1], rgba[idx + 2], a);
                    let r = Rect::from_min_size(
                        origin + vec2(x as f32 * scale, y as f32 * scale),
                        vec2(pw.max(1.0), ph.max(1.0)),
                    );
                    p.rect_filled(r, 0.0, col);
                }
                x += step_x;
            }
            y += step_y;
        }
        true
    }

    fn draw_preview(&self, p: &egui::Painter, rect: Rect) {
        if self.draw_tree_pick(p, rect) {
            return;
        }
        // G10: if the selected database component has an embedded product picture, display it in Preview
        if let Some(LibSel::Comp(n, v)) = &self.lib_sel {
            if let Some(cdef) = self.lib.component(n, *v) {
                if let Some(pic) = &cdef.picture {
                    let inner = rect.shrink2(vec2(6.0, 16.0));
                    if Self::draw_embedded_image(p, inner, pic) {
                        p.text(
                            rect.left_top(),
                            Align2::LEFT_TOP,
                            format!("{}  {}", cdef.part_number, cdef.supplier),
                            FontId::proportional(11.0),
                            Color32::from_rgb(60, 60, 60),
                        );
                        p.text(
                            rect.left_bottom(),
                            Align2::LEFT_BOTTOM,
                            format!(
                                "{} pins · {} symbols (product image)",
                                cdef.pins.len(),
                                cdef.gates.len()
                            ),
                            FontId::proportional(11.0),
                            Color32::from_rgb(60, 60, 60),
                        );
                        return;
                    }
                }
            }
        }
        let sym_to_show: Option<&SymbolDef> = match &self.lib_sel {
            Some(LibSel::Comp(n, v)) => self
                .lib
                .component(n, *v)
                .and_then(|c| c.gates.first())
                .and_then(|g| self.lib.symbol(&g.symbol)),
            Some(LibSel::Symbol(n)) => self.lib.symbol(n),
            None => None,
        };
        if let Some(sym) = sym_to_show {
            let (lo, hi) = sym.bbox();
            let w = (hi[0] - lo[0]).max(1.0) + 10.0;
            let h = (hi[1] - lo[1]).max(1.0) + 10.0;
            let z = (rect.width() / w).min(rect.height() / h).min(10.0);
            let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            let origin = rect.center() - vec2(c[0] * z, c[1] * z);
            let mut pen = EguiPen {
                painter: p.clone(),
                origin,
                z,
                open_ends: false,
            };
            render::draw_symbol_graphics(sym, 0, [0.0, 0.0], &mut pen, render::INK);
            for n in &sym.nodes {
                pen.circle([n.x, n.y], 0.5, 0.1, [0, 100, 220], Some([0, 100, 220]));
            }
            if let Some(LibSel::Comp(n, v)) = &self.lib_sel {
                if let Some(cdef) = self.lib.component(n, *v) {
                    p.text(
                        rect.left_top(),
                        Align2::LEFT_TOP,
                        format!("{}  {}", cdef.part_number, cdef.supplier),
                        FontId::proportional(11.0),
                        Color32::from_rgb(60, 60, 60),
                    );
                    p.text(
                        rect.left_bottom(),
                        Align2::LEFT_BOTTOM,
                        format!("{} pins · {} symbols", cdef.pins.len(), cdef.gates.len()),
                        FontId::proportional(11.0),
                        Color32::from_rgb(60, 60, 60),
                    );
                }
            }
            return;
        }
        if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).is_none() {
            return;
        }
        let [sw, sh] = self.project.sheet_frame(self.cur_sheet).size();
        let z = (rect.width() / sw).min(rect.height() / sh);
        let origin = rect.center() - vec2(sw * z / 2.0, sh * z / 2.0);
        let paper = Rect::from_min_size(origin, vec2(sw * z, sh * z));
        p.rect_filled(paper, 0.0, Color32::WHITE);
        let mut pen = EguiPen {
            painter: p.clone(),
            origin,
            z,
            open_ends: false,
        };
        render::draw_sheet(&self.project, &self.derived, self.cur_sheet, &mut pen);
    }

    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            match (&self.status_note, &self.tool) {
                (Some(n), Tool::Wire(_)) => {
                    ui.label(egui::RichText::new(n).color(Color32::from_rgb(200, 0, 0)))
                }
                _ => ui.label("Ready"),
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dim = Color32::from_rgb(150, 150, 150);
                ui.label(egui::RichText::new("SCRL").color(dim));
                ui.label("NUM");
                ui.label(egui::RichText::new("CAP").color(dim));
                ui.add_space(12.0);
                ui.label("MM");
                ui.add_space(12.0);
                let pos = self
                    .mouse_mm
                    .map(|m| format!("{:.3},{:.3}", m[0], m[1]))
                    .unwrap_or_default();
                ui.label(pos);
                ui.add_space(16.0);
                if let Some(m) = self.mouse_mm {
                    if self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some() {
                        let sf = self.project.sheet_frame(self.cur_sheet);
                        if m[0] >= 0.0
                            && m[0] <= sf.size()[0]
                            && m[1] >= 0.0
                            && m[1] <= sf.size()[1]
                        {
                            ui.label(format!(
                                "column {}  row {}",
                                sf.column_of(m[0]),
                                sf.row_of(m[1])
                            ));
                        }
                    }
                }
            });
        });
    }

    pub(crate) fn graphics_bar(&mut self, ui: &mut egui::Ui) {
        let has_sheet = self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            icons::grip(ui);
            if icons::button(
                ui,
                Ico::Text,
                "Insert text",
                has_sheet,
                self.tool == Tool::Text,
            ) {
                self.tool = Tool::Text;
            }
            if icons::button(
                ui,
                Ico::Wire,
                "Insert connection (C)",
                has_sheet,
                matches!(self.tool, Tool::Wire(_)),
            ) {
                self.tool = Tool::Wire(vec![]);
            }
            if icons::button(
                ui,
                Ico::Select,
                "Select",
                has_sheet,
                self.tool == Tool::Select && has_sheet,
            ) {
                self.tool = Tool::Select;
            }
            icons::sep(ui);
            ui.label(format!("Zoom {:.0} %", self.zoom / 3.78 * 100.0));
            icons::sep(ui);
            let sheet = self
                .project
                .sheet(self.cur_sheet)
                .map(|s| format!("Sheet {}  –  {}", s.name, s.title))
                .unwrap_or_else(|| "No sheet open".into());
            ui.label(sheet);
            icons::sep(ui);
            let e = self
                .derived
                .checks
                .iter()
                .filter(|c| c.severity == Severity::Error)
                .count();
            let w = self
                .derived
                .checks
                .iter()
                .filter(|c| c.severity == Severity::Warning)
                .count();
            let col = if e > 0 {
                Color32::from_rgb(190, 0, 0)
            } else if w > 0 {
                Color32::from_rgb(170, 110, 0)
            } else {
                Color32::from_rgb(40, 140, 60)
            };
            if ui
                .add(
                    egui::Label::new(
                        egui::RichText::new(format!("Check: {e} errors, {w} warnings")).color(col),
                    )
                    .sense(Sense::click()),
                )
                .clicked()
            {
                self.bottom_tab = BottomTab::Results;
            }
        });
    }
}
