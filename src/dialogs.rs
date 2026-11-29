//! Property dialogs, report window and component editor hookup.

use crate::app::*;
use crate::editor::EditorAction;
use crate::model::*;
use eframe::egui;

impl App {
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        self.command_windows(ctx);
        self.extra_windows(ctx);
        self.frame_editor(ctx);
        self.revision_windows(ctx);
        let mut open = self.props.is_some();
        let mut changed = false;
        // remember the project as the dialog found it, so Cancel / Esc can put it back
        match self.props {
            Some(pr) if self.props_base.as_ref().map(|b| b.0) != Some(pr) => self.props_base = Some((pr, self.project.clone())),
            None => self.props_base = None,
            _ => {}
        }
        let mut cancel = false;
        if let Some(pr) = self.props {
            let title = match pr {
                Props::Device(_) => "Device Properties",
                Props::Wire(_) => "Wire Properties",
                Props::Text(_) => "Text Properties",
                Props::Sheet(_) => "Sheet Properties",
                Props::Sheets => "Properties of Selected Sheets",
                Props::Project => "Project Settings",
                Props::Field(_) => "Field Properties",
            };
            crate::dialog::Dialog::new(title).open(&mut open).resizable(true).default_width(420.0).show(ctx, |ui| {
                changed = self.props_ui(ui, pr);
                // OK keeps the changes, Cancel (or Esc) undoes them – as in the original dialogs
                match crate::dialog::buttons(ui, &[("OK", true), ("Cancel", true), ("Apply", true), ("Help", false)]) {
                    Some(0) => self.props = None,
                    Some(1) => cancel = true,
                    // Apply: keep what is there now as the state Cancel returns to
                    Some(2) => self.props_base = Some((pr, self.project.clone())),
                    _ => {}
                }
            });
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
        }
        if changed {
            self.project.touch();
        }
        if cancel {
            if let Some((_, base)) = self.props_base.take() {
                if base.rev != self.project.rev {
                    // the snapshot keeps its own revision: an unchanged project stays "saved",
                    // and the derived data (computed for a later revision) is rebuilt
                    let base_rev = base.rev;
                    self.project = base;
                    self.ensure_sheet();
                    // nothing changed after all: drop the undo snapshot taken when the dialog opened
                    if self.undo.last().map(|u| u.rev == base_rev).unwrap_or(false) {
                        self.undo.pop();
                    }
                }
            }
            self.props = None;
        }
        if !open {
            self.props = None;
        }
        if self.show_reports {
            self.refresh();
            let mut open = true;
            let tables = self.all_reports();
            let mut tab = self.report_tab.min(tables.len() - 1);
            crate::dialog::Dialog::new("Reports").open(&mut open).default_size([980.0, 520.0]).resizable(true).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (i, t) in tables.iter().enumerate() {
                        ui.selectable_value(&mut tab, i, t.title);
                    }
                    ui.separator();
                    if ui.button("Export this table as CSV…").clicked() {
                        let t = &tables[tab];
                        if let Some(path) = rfd::FileDialog::new().add_filter("CSV", &["csv"]).set_file_name(format!("{}.csv", t.title)).save_file() {
                            let _ = std::fs::write(&path, t.to_csv());
                        }
                    }
                });
                ui.separator();
                let t = &tables[tab];
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    egui::Grid::new("report_grid").striped(true).spacing([14.0, 3.0]).show(ui, |ui| {
                        for h in &t.header {
                            ui.strong(*h);
                        }
                        ui.end_row();
                        for r in &t.rows {
                            for c in r {
                                ui.label(c);
                            }
                            ui.end_row();
                        }
                    });
                });
            });
            self.report_tab = tab;
            self.show_reports = open;
        }
        if let EditorAction::Saved(name, v) = self.editor.ui(ctx, &mut self.lib) {
            self.log(format!("I - Component {name} saved to library as version {v}"));
            self.save_library();
        }
    }

    fn props_ui(&mut self, ui: &mut egui::Ui, pr: Props) -> bool {
        let mut changed = false;
        match pr {
            Props::Device(id) => {
                changed |= self.device_props_ui(ui, id);
            }
            Props::Wire(id) => {
                let k = self.derived.wirenet_of_wire.get(&id).copied();
                let sig = k.map(|k| self.derived.potentials[self.derived.wirenets[k].potential].signal.clone()).unwrap_or_default();
                let net_wires: Vec<Id> = k.map(|k| self.derived.wirenets[k].wires.clone()).unwrap_or_default();
                let Some(w) = self.project.wires.get(&id).cloned() else { return false };
                let mut w2 = w.clone();
                egui::Grid::new("wirep").num_columns(2).show(ui, |ui| {
                    ui.label("Wire number");
                    ui.text_edit_singleline(&mut w2.number);
                    ui.end_row();
                    ui.label("Colour");
                    ui.text_edit_singleline(&mut w2.color);
                    ui.end_row();
                    ui.label("Cross-section (mm²)");
                    ui.text_edit_singleline(&mut w2.section);
                    ui.end_row();
                    ui.label("Signal");
                    ui.label(&sig);
                    ui.end_row();
                    ui.label("Segments in connection");
                    ui.label(net_wires.len().to_string());
                    ui.end_row();
                });
                ui.label("Changes apply to every segment of this connection.");
                if w2 != w {
                    for wid in net_wires {
                        if let Some(x) = self.project.wires.get_mut(&wid) {
                            x.number = w2.number.clone();
                            x.color = w2.color.clone();
                            x.section = w2.section.clone();
                        }
                    }
                    changed = true;
                }
            }
            Props::Text(id) => {
                if let Some(t) = self.project.texts.get_mut(&id) {
                    changed |= ui.text_edit_multiline(&mut t.text).changed();
                    ui.horizontal(|ui| {
                        ui.label("Height (mm)");
                        changed |= ui.add(egui::DragValue::new(&mut t.h).speed(0.1).range(1.0..=20.0)).changed();
                    });
                }
            }
            Props::Sheet(id) => {
                if let Some(s) = self.project.sheets.iter_mut().find(|s| s.id == id) {
                    egui::Grid::new("sheetp").num_columns(2).show(ui, |ui| {
                        ui.label("Sheet number");
                        changed |= ui.text_edit_singleline(&mut s.name).changed();
                        ui.end_row();
                        ui.label("Title");
                        changed |= ui.text_edit_singleline(&mut s.title).changed();
                        ui.end_row();
                        ui.label("Document type");
                        egui::ComboBox::from_id_salt("doct").selected_text(format!("{:?}", s.doc_type)).show_ui(ui, |ui| {
                            changed |= ui.selectable_value(&mut s.doc_type, DocType::Schematic, "Schematic").changed();
                            changed |= ui.selectable_value(&mut s.doc_type, DocType::Cover, "Cover").changed();
                        });
                        ui.end_row();
                        ui.label("Higher level assignment (=)");
                        changed |= ui.text_edit_singleline(&mut s.hla).changed();
                        ui.end_row();
                        ui.label("Location (+)");
                        changed |= ui.text_edit_singleline(&mut s.loc).changed();
                        ui.end_row();
                        ui.label("Issue");
                        changed |= ui.text_edit_singleline(&mut s.issue).changed();
                        ui.end_row();
                        ui.label("Date");
                        changed |= ui.text_edit_singleline(&mut s.date).changed();
                        ui.end_row();
                        ui.label("Drawn by");
                        changed |= ui.text_edit_singleline(&mut s.drawn_by).changed();
                        ui.end_row();
                    });
                }
                ui.separator();
                let devs = self.project.devices_on_sheet_outside_fields(id);
                ui.horizontal(|ui| {
                    if ui.button(format!("Give the {} devices on this sheet (outside fields) its = and +", devs.len())).clicked() {
                        if let Some(s) = self.project.sheet(id).cloned() {
                            self.checkpoint();
                            for d in &devs {
                                self.project.assign_area(*d, &s.hla, &s.loc);
                            }
                            self.messages.push(format!("I - {} devices now ={} +{}", devs.len(), s.hla, s.loc));
                            changed = true;
                        }
                    }
                    if ui.button("Edit Plot Frame…").clicked() {
                        self.show_frame_editor = true;
                    }
                });
                let idx = self.project.sheet_index(id);
                ui.horizontal(|ui| {
                    if ui.add_enabled(idx > 0 && idx != usize::MAX, egui::Button::new("Move up")).clicked() {
                        self.project.sheets.swap(idx, idx - 1);
                        changed = true;
                    }
                    if ui.add_enabled(idx + 1 < self.project.sheets.len(), egui::Button::new("Move down")).clicked() {
                        self.project.sheets.swap(idx, idx + 1);
                        changed = true;
                    }
                });
            }
            Props::Sheets => {
                let names: Vec<String> = self.sheet_sel.iter().filter_map(|id| self.project.sheet(*id)).map(|s| s.name.clone()).collect();
                ui.label(format!("{} sheets selected: {}", names.len(), names.join(", ")));
                ui.label("Tick a field to set it on every selected sheet; unticked fields stay as they are.");
                ui.separator();
                let d = &mut self.sheet_draft;
                egui::Grid::new("msheet").num_columns(3).show(ui, |ui| {
                    for (label, f) in [
                        ("Title", &mut d.title),
                        ("Higher level assignment (=)", &mut d.hla),
                        ("Location (+)", &mut d.loc),
                        ("Issue", &mut d.issue),
                        ("Date", &mut d.date),
                        ("Drawn by", &mut d.drawn_by),
                    ] {
                        ui.checkbox(&mut f.0, "");
                        ui.label(label);
                        if ui.text_edit_singleline(&mut f.1).changed() {
                            f.0 = true;
                        }
                        ui.end_row();
                    }
                    ui.checkbox(&mut d.cover.0, "");
                    ui.label("Document type");
                    ui.horizontal(|ui| {
                        if ui.radio(!d.cover.1, "Schematic").clicked() {
                            d.cover = (true, false);
                        }
                        if ui.radio(d.cover.1, "Cover").clicked() {
                            d.cover = (true, true);
                        }
                    });
                    ui.end_row();
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(format!("Apply to {} sheets", names.len())).clicked() {
                        let d = self.sheet_draft.clone();
                        self.checkpoint();
                        for s in self.project.sheets.iter_mut().filter(|s| self.sheet_sel.contains(&s.id)) {
                            if d.title.0 {
                                s.title = d.title.1.clone();
                            }
                            if d.hla.0 {
                                s.hla = d.hla.1.clone();
                            }
                            if d.loc.0 {
                                s.loc = d.loc.1.clone();
                            }
                            if d.issue.0 {
                                s.issue = d.issue.1.clone();
                            }
                            if d.date.0 {
                                s.date = d.date.1.clone();
                            }
                            if d.drawn_by.0 {
                                s.drawn_by = d.drawn_by.1.clone();
                            }
                            if d.cover.0 {
                                s.doc_type = if d.cover.1 { DocType::Cover } else { DocType::Schematic };
                            }
                        }
                        changed = true;
                        self.messages.push(format!("I - Properties applied to {} sheets", names.len()));
                    }
                    if ui.button("Select all sheets").clicked() {
                        self.sheet_sel = self.project.sheets.iter().map(|s| s.id).collect();
                    }
                });
            }
            Props::Field(id) => {
                let Some(f) = self.project.fields.get(&id).cloned() else { return false };
                let mut f2 = f.clone();
                egui::Grid::new("fieldp").num_columns(2).show(ui, |ui| {
                    ui.label("Higher level assignment (=)");
                    ui.text_edit_singleline(&mut f2.hla);
                    ui.end_row();
                    ui.label("Location (+)");
                    ui.text_edit_singleline(&mut f2.loc);
                    ui.end_row();
                    ui.label("Text");
                    ui.text_edit_singleline(&mut f2.text);
                    ui.end_row();
                    ui.label("Size (mm)");
                    ui.label(format!("{:.0} × {:.0}", (f2.hi[0] - f2.lo[0]).abs(), (f2.hi[1] - f2.lo[1]).abs()));
                    ui.end_row();
                });
                ui.label("Devices placed inside this field take its assignment and location.");
                if f2 != f {
                    self.project.fields.insert(id, f2.clone());
                    changed = true;
                }
                let devs = self.project.devices_in_field(id);
                ui.horizontal(|ui| {
                    if ui.button(format!("Apply to the {} devices inside", devs.len())).clicked() {
                        self.checkpoint();
                        for d in &devs {
                            self.project.assign_area(*d, &f2.hla, &f2.loc);
                        }
                        self.messages.push(format!("I - {} devices in the field now ={} +{}", devs.len(), f2.hla, f2.loc));
                        changed = true;
                    }
                    if ui.button("Delete field").clicked() {
                        self.checkpoint();
                        self.project.fields.remove(&id);
                        self.sel = None;
                        changed = true;
                    }
                });
            }
            Props::Project => {
                let p = &mut self.project;
                egui::Grid::new("projp").num_columns(2).show(ui, |ui| {
                    ui.label("Project name");
                    changed |= ui.text_edit_singleline(&mut p.name).changed();
                    ui.end_row();
                    ui.label("Order number");
                    changed |= ui.text_edit_singleline(&mut p.order_no).changed();
                    ui.end_row();
                    ui.label("Grid (mm)");
                    changed |= ui.add(egui::DragValue::new(&mut p.settings.grid_mm).speed(0.5).range(0.5..=20.0)).changed();
                    ui.end_row();
                    ui.label("Wire numbering");
                    egui::ComboBox::from_id_salt("pnum").selected_text(format!("{:?}", p.settings.numbering)).show_ui(ui, |ui| {
                        changed |= ui.selectable_value(&mut p.settings.numbering, WireNumbering::Number, "Number").changed();
                        changed |= ui.selectable_value(&mut p.settings.numbering, WireNumbering::SheetNumber, "Sheet.Number").changed();
                        changed |= ui.selectable_value(&mut p.settings.numbering, WireNumbering::Signal, "Signal").changed();
                    });
                    ui.end_row();
                    ui.label("Start value");
                    changed |= ui.add(egui::DragValue::new(&mut p.settings.number_start).range(0..=99999)).changed();
                    ui.end_row();
                    ui.label("Terminals interrupt numbering");
                    changed |= ui.checkbox(&mut p.settings.terminals_interrupt, "").changed();
                    ui.end_row();
                    ui.label("Reconnect after deleting symbols");
                    changed |= ui.checkbox(&mut p.settings.reconnect_after_delete, "").changed();
                    ui.end_row();
                    ui.label("Number user signals too");
                    changed |= ui.checkbox(&mut p.settings.number_all, "").changed();
                    ui.end_row();
                    ui.label("Separators = + - :");
                    ui.horizontal(|ui| {
                        for s in [&mut p.settings.sep_hla, &mut p.settings.sep_loc, &mut p.settings.sep_dev, &mut p.settings.sep_pin] {
                            changed |= ui.add(egui::TextEdit::singleline(s).desired_width(22.0)).changed();
                        }
                    });
                    ui.end_row();
                });
            }
        }
        changed
    }
}
