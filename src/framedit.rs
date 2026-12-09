//! Plot frame (sheet format) editor and report sheets.
//!
//! The plot frame is project data: paper size, the reference grid (columns 1..n, rows A..),
//! and the title block made of cells whose texts fill from the project and the sheet
//! ({project}, {title}, {sheet}, {page}, {attr:Company}...). Every sheet uses it, so a change
//! shows on all sheets at once and in the PDF.

use crate::app::*;
use crate::model::*;
use crate::reports;
use eframe::egui;

const PLACEHOLDERS: &str = "{project} {order} {title} {sheet} {page} {pages} {hla} {loc} {date} {issue} {drawn_by} {doctype} {format} {attr:Name} {title1} {title2} {notes} {revision} {logo:Company} {logo:Client}";

impl App {
    pub(crate) fn frame_editor(&mut self, ctx: &egui::Context) {
        if !self.show_frame_editor {
            self.frame_cp = false;
            return;
        }
        let mut open = true;
        let before = self.project.frame.clone();
        let attrs_before = self.project.attributes.clone();
        let mut frame = before.clone();
        let mut attrs = attrs_before.clone();
        let mut logo_pick: Option<&str> = None;
        let mut logo_clear: Option<&str> = None;
        crate::dialog::Dialog::new("Plot Frame Editor").open(&mut open).default_size([760.0, 560.0]).resizable(true).show(ctx, |ui| {
            ui.label("The plot frame is shared by every sheet. Changes show at once on the sheet behind this window.");
            ui.separator();
            egui::Grid::new("frame_fmt").num_columns(4).spacing([12.0, 4.0]).show(ui, |ui| {
                ui.label("Format");
                egui::ComboBox::from_id_salt("paper").selected_text(format!("{} ({:.0} × {:.0} mm)", frame.paper.name(), frame.size()[0], frame.size()[1])).show_ui(ui, |ui| {
                    for p in Paper::ALL {
                        ui.selectable_value(&mut frame.paper, p, format!("{} ({:.0} × {:.0} mm)", p.name(), p.size()[0], p.size()[1]));
                    }
                });
                ui.label("Title block height (mm)");
                ui.add(egui::DragValue::new(&mut frame.title_h).speed(0.5).range(0.0..=120.0));
                ui.end_row();
                ui.label("Columns (1, 2, 3...)");
                ui.add(egui::DragValue::new(&mut frame.columns).range(1..=40));
                ui.label("Rows (A, B, C...)");
                ui.add(egui::DragValue::new(&mut frame.rows).range(1..=26));
                ui.end_row();
                ui.label("Note strip width (mm)");
                ui.add(egui::DragValue::new(&mut frame.strip_w).speed(0.2).range(0.0..=60.0));
                ui.label("(the Disclaimer attribute, written upwards)");
                ui.end_row();
            });
            // U14: frame template and logos
            ui.horizontal(|ui| {
                ui.label("Template");
                let mut t = frame.template;
                egui::ComboBox::from_id_salt("frame_tpl").width(260.0).selected_text(t.label()).show_ui(ui, |ui| {
                    for x in FrameTemplate::ALL {
                        ui.selectable_value(&mut t, x, x.label());
                    }
                });
                if t != frame.template {
                    frame = match t {
                        FrameTemplate::Classic => FrameDef { paper: frame.paper, ..FrameDef::default() },
                        FrameTemplate::Utility => FrameDef::utility(),
                    };
                    if t == FrameTemplate::Utility {
                        for (k, v) in utility_attributes() {
                            attrs.entry(k.to_string()).or_insert_with(|| v.to_string());
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                for key in ["Company", "Client"] {
                    let has = self.project.logos.contains_key(key);
                    ui.label(format!("{key} logo:"));
                    if ui.button(if has { "Replace..." } else { "Load PNG..." }).clicked() {
                        logo_pick = Some(key);
                    }
                    if ui.add_enabled(has, egui::Button::new("Clear")).clicked() {
                        logo_clear = Some(key);
                    }
                    ui.add_space(12.0);
                }
            });
            ui.label(egui::RichText::new("Each sheet picks its paper (A1 / A3...) in Sheet Properties. A title \"LINE 1 | LINE 2\" is drawn in two lines ({title1} {title2}); General notes are numbered ({notes}, one per line or separated by ;).").small());
            ui.separator();
            let cover_id = ui.make_persistent_id("frame_edit_cover");
            let mut cover: bool = ui.data(|d| d.get_temp(cover_id)).unwrap_or(false);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut cover, false, "Title block cells");
                ui.selectable_value(&mut cover, true, "Cover sheet cells");
                let where_ = if cover { "on the sheet" } else { "from the title block's top-left" };
                ui.label(egui::RichText::new(format!("(position and size in mm {where_}; texts may use {PLACEHOLDERS} {{symbol:projection}})")).small());
            });
            ui.data_mut(|d| d.insert_temp(cover_id, cover));
            let title_w = frame.title_w();
            let title_h = frame.title_h;
            let cells = if cover { &mut frame.cover_cells } else { &mut frame.cells };
            let mut remove = None;
            let mut dup = None;
            egui::ScrollArea::vertical().id_salt("cells").max_height(260.0).show(ui, |ui| {
                egui::Grid::new("cells_g").striped(true).num_columns(10).spacing([6.0, 3.0]).show(ui, |ui| {
                    for h in ["Label", "Text (value)", "X", "Y", "W", "H", "Text h", "Centre", "", ""] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for (i, c) in cells.iter_mut().enumerate() {
                        ui.add(egui::TextEdit::singleline(&mut c.label).desired_width(90.0));
                        // a new line in the value is typed as \n
                        let mut v = c.value.replace('\n', "\\n");
                        if ui.add(egui::TextEdit::singleline(&mut v).desired_width(230.0)).changed() {
                            c.value = v.replace("\\n", "\n");
                        }
                        ui.add(egui::DragValue::new(&mut c.x).speed(0.5).range(0.0..=1200.0));
                        ui.add(egui::DragValue::new(&mut c.y).speed(0.5).range(0.0..=120.0));
                        ui.add(egui::DragValue::new(&mut c.w).speed(0.5).range(1.0..=1200.0));
                        ui.add(egui::DragValue::new(&mut c.h).speed(0.5).range(1.0..=120.0));
                        ui.add(egui::DragValue::new(&mut c.size).speed(0.1).range(0.8..=20.0));
                        ui.checkbox(&mut c.center, "");
                        if ui.small_button("Copy").clicked() {
                            dup = Some(i);
                        }
                        if ui.small_button("Delete").clicked() {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                });
            });
            if let Some(i) = dup {
                let mut c = cells[i].clone();
                c.x += c.w;
                cells.insert(i + 1, c);
            }
            if let Some(i) = remove {
                cells.remove(i);
            }
            let mut reset = false;
            ui.horizontal(|ui| {
                if ui.button("Add cell").clicked() {
                    let (x, y) = if cover { (30.0, 30.0) } else { (title_w, 0.0) };
                    cells.push(FrameCell { x, y, w: 40.0, h: title_h.max(4.0), label: "Label".into(), value: "".into(), size: 2.2, center: false, fill: None, ink: None });
                }
                if ui.button("Reset to the standard frame").clicked() {
                    reset = true;
                }
            });
            if reset {
                frame = FrameDef::default();
            }
            ui.separator();
            ui.strong("Project attributes (use them in cells as {attr:Name})");
            let mut del = None;
            let keys: Vec<String> = attrs.keys().cloned().collect();
            egui::Grid::new("pattrs").num_columns(3).show(ui, |ui| {
                for k in keys {
                    ui.label(&k);
                    if let Some(v) = attrs.get_mut(&k) {
                        ui.add(egui::TextEdit::singleline(v).desired_width(260.0));
                    }
                    if ui.small_button("Delete").clicked() {
                        del = Some(k.clone());
                    }
                    ui.end_row();
                }
            });
            if let Some(k) = del {
                attrs.remove(&k);
            }
            ui.horizontal(|ui| {
                let id = ui.make_persistent_id("new_pattr");
                let mut name: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
                ui.add(egui::TextEdit::singleline(&mut name).hint_text("new attribute name").desired_width(160.0));
                if ui.add_enabled(!name.trim().is_empty(), egui::Button::new("Add attribute")).clicked() {
                    attrs.entry(name.trim().to_string()).or_default();
                    name.clear();
                }
                ui.data_mut(|d| d.insert_temp(id, name));
            });
        });
        if let Some(k) = logo_pick {
            self.pick_logo(k);
        }
        if let Some(k) = logo_clear {
            self.checkpoint();
            self.project.logos.remove(k);
            self.project.touch();
        }
        if frame != before || attrs != attrs_before {
            if !self.frame_cp {
                self.checkpoint();
                self.frame_cp = true;
            }
            let size_changed = frame.paper != before.paper || frame.title_h != before.title_h || frame.template != before.template;
            self.project.frame = frame;
            self.project.attributes = attrs;
            self.project.touch();
            if size_changed {
                self.need_fit = true;
                // report pages hold as many rows as now fit
                self.refresh();
                let kinds: Vec<ReportKind> = ReportKind::ALL.into_iter().filter(|k| self.project.sheets.iter().any(|s| s.report == Some(*k))).collect();
                for k in kinds {
                    let d = std::mem::take(&mut self.derived);
                    reports::update_report_sheets(&mut self.project, &d, k);
                    self.derived = d;
                }
            }
        }
        if !open {
            self.show_frame_editor = false;
            self.frame_cp = false;
            self.log("I - Plot frame updated");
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
            let n = self.project.sheets.iter().filter(|s| s.report == Some(kind)).count();
            self.goto_sheet(first);
            self.log(format!("I - {} {} as {n} sheet(s)", kind.title(), if existed { "updated" } else { "inserted" }));
        }
    }

    /// Bring every report sheet up to date (page count follows the data).
    pub(crate) fn update_all_report_sheets(&mut self) {
        let kinds: Vec<ReportKind> = ReportKind::ALL.into_iter().filter(|k| self.project.sheets.iter().any(|s| s.report == Some(*k))).collect();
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
            if self.project.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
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
