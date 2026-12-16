//! Tools ▸ PLC Interface ▸ I/O Table... (G38): every PLC channel with its address, comment and
//! signal. Edits go to the device, so the schematic and Device Properties show the same values.

use crate::app::{App, Sel};
use crate::model::*;
use eframe::egui;

#[derive(Clone, Default)]
pub(crate) struct PlcDialog {
    pub filter: String,
}

impl App {
    pub(crate) fn plc_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.plc_dialog.clone() else {
            return;
        };
        let mut open = true;
        self.refresh();
        let rows = self.project.plc_rows();
        let mut edits: Vec<(Id, u32, String, String)> = vec![];
        let mut focus = false;
        let mut goto: Option<Id> = None;
        crate::dialog::Dialog::new("PLC I/O Table").open(&mut open).default_size([760.0, 460.0]).resizable(true).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Filter");
                ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text("device, address, comment or signal").desired_width(220.0));
                ui.label(format!("{} channels", rows.len()));
            });
            if rows.is_empty() {
                ui.label("No PLC in the project. Place a component drawn with PLC_DI4 / PLC_DO4 / PLC_AI4 / PLC_AO4 cards (e.g. PLC-16DI-16DO-24DC).");
            }
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                egui::Grid::new("plcgrid").striped(true).num_columns(7).spacing([8.0, 2.0]).show(ui, |ui| {
                    for h in ["Device", "Type", "Pin", "Address", "Comment", "Signal", "Placement"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    let f = st.filter.to_lowercase();
                    for r in &rows {
                        let Some(d) = self.project.devices.get(&r.device) else { continue };
                        let des = self.project.designation(d);
                        let signal = r
                            .gate
                            .filter(|g| self.project.gates.get(g).map(|g| g.sheet.is_some()).unwrap_or(false))
                            .and_then(|g| self.derived.pin_index.get(&(g, r.node)))
                            .and_then(|i| self.derived.potentials.get(self.derived.pot_of_pin[*i]))
                            .map(|p| p.signal.clone())
                            .unwrap_or_default();
                        if !f.is_empty() && ![&des, &r.address, &r.comment, &signal, &r.pin].iter().any(|s| s.to_lowercase().contains(&f)) {
                            continue;
                        }
                        ui.label(&des);
                        ui.label(r.kind);
                        ui.label(&r.pin);
                        let (ra, a) = crate::dialog::buffered_singleline(ui, ui.make_persistent_id(("plc_addr", r.device, r.pin_no)), &r.address, 80.0, "", true);
                        let (rc, c) = crate::dialog::buffered_singleline(ui, ui.make_persistent_id(("plc_cmt", r.device, r.pin_no)), &r.comment, 220.0, "", true);
                        focus |= ra.gained_focus() || rc.gained_focus();
                        if a.is_some() || c.is_some() {
                            edits.push((r.device, r.pin_no, a.unwrap_or_else(|| r.address.clone()), c.unwrap_or_else(|| r.comment.clone())));
                        }
                        ui.label(signal);
                        match r.gate.and_then(|g| self.project.gates.get(&g)).filter(|g| g.sheet.is_some()) {
                            Some(g) => {
                                if ui.link(crate::engine::gate_ref(&self.project, g, None)).clicked() {
                                    goto = Some(g.id);
                                }
                            }
                            None => {
                                ui.label("not placed");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        });
        if focus {
            self.checkpoint();
        }
        for (d, pin, a, c) in edits {
            self.project.set_plc_channel(d, pin, &a, &c);
        }
        if let Some(gid) = goto {
            if let Some(g) = self.project.gates.get(&gid).cloned() {
                self.goto_sheet(g.sheet.unwrap());
                self.sel = Some(Sel::Gate(g.id));
                self.center_on = Some([g.x, g.y]);
            }
        }
        self.plc_dialog = if open { Some(st) } else { None };
    }

    /// The PLC channels of one device, editable (Device Properties ▸ Device II).
    pub(crate) fn plc_channels_ui(&mut self, ui: &mut egui::Ui, id: Id) -> bool {
        let rows: Vec<PlcRow> = self
            .project
            .plc_rows()
            .into_iter()
            .filter(|r| r.device == id)
            .collect();
        if rows.is_empty() {
            return false;
        }
        let mut edits = vec![];
        let mut focus = false;
        ui.add_space(8.0);
        ui.strong("PLC channels");
        egui::Grid::new("devp_plc")
            .striped(true)
            .num_columns(4)
            .show(ui, |ui| {
                for h in ["Type", "Pin", "Address", "Comment"] {
                    ui.strong(h);
                }
                ui.end_row();
                for r in &rows {
                    ui.label(r.kind);
                    ui.label(&r.pin);
                    let (ra, a) = crate::dialog::buffered_singleline(ui, ui.make_persistent_id(("devp_plc_addr", r.device, r.pin_no)), &r.address, 80.0, "", true);
                    let (rc, c) = crate::dialog::buffered_singleline(ui, ui.make_persistent_id(("devp_plc_cmt", r.device, r.pin_no)), &r.comment, 200.0, "", true);
                    focus |= ra.gained_focus() || rc.gained_focus();
                    if a.is_some() || c.is_some() {
                        edits.push((r.pin_no, a.unwrap_or_else(|| r.address.clone()), c.unwrap_or_else(|| r.comment.clone())));
                    }
                    ui.end_row();
                }
            });
        if focus {
            self.checkpoint();
        }
        let changed = !edits.is_empty();
        for (pin, a, c) in edits {
            self.project.set_plc_channel(id, pin, &a, &c);
        }
        changed
    }
}
