//! View ▸ Options... (G39): project options such as "Additional pump 1". Switching one off
//! takes its devices and their branch wiring out of drawing, trees, reports and exports.

use crate::app::App;
use crate::model::*;
use eframe::egui;

#[derive(Clone, Default)]
pub(crate) struct OptionsDialog {
    pub new_name: String,
    pub assign_to: String,
}

impl App {
    /// Devices of the selected symbols.
    fn selected_devices(&self) -> Vec<Id> {
        let mut v: Vec<Id> = self
            .selected_gates()
            .iter()
            .filter_map(|g| self.project.gates.get(g))
            .map(|g| g.device)
            .collect();
        v.sort();
        v.dedup();
        v
    }

    pub(crate) fn toggle_option(&mut self, name: &str, active: bool) {
        self.checkpoint();
        self.clear_selection();
        let (d, w) = self.project.set_option_active(name, active);
        if active {
            self.log(format!(
                "I - Option {name} on: {d} device(s) and {w} wire segment(s) back in the project"
            ));
        } else {
            self.log(format!("I - Option {name} off: {d} device(s) and {w} wire segment(s) left out of drawing, trees, reports and exports"));
        }
    }

    pub(crate) fn options_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.options_dialog.clone() else {
            return;
        };
        let mut open = true;
        let mut toggles: Vec<(String, bool)> = vec![];
        let mut renames: Vec<(String, String)> = vec![];
        let mut descs: Vec<(String, String)> = vec![];
        let mut desc_cp = false;
        let mut delete = None;
        let mut add = false;
        let mut assign: Option<String> = None;
        let sel_devs = self.selected_devices();
        let names: Vec<String> = self
            .project
            .options
            .iter()
            .map(|o| o.name.clone())
            .collect();
        if !names.contains(&st.assign_to) {
            st.assign_to = names.first().cloned().unwrap_or_default();
        }
        crate::dialog::Dialog::new("Options").open(&mut open).default_width(560.0).show(ctx, |ui| {
            ui.label("An option that is off leaves its devices, their symbols and the wiring that only leads to them out of the drawing, the trees, the reports and the PDF.");
            ui.add_space(4.0);
            egui::Grid::new("optgrid").striped(true).num_columns(5).spacing([8.0, 3.0]).show(ui, |ui| {
                for h in ["On", "Name", "Description", "Devices", ""] {
                    ui.strong(h);
                }
                ui.end_row();
                for (k, o) in self.project.options.iter().enumerate() {
                    let mut on = o.active;
                    if ui.checkbox(&mut on, "").changed() {
                        toggles.push((o.name.clone(), on));
                    }
                    // the name being typed lives in the UI's memory until the field is left,
                    // then the option is renamed (if the name is new and not empty)
                    let nid = ui.make_persistent_id(("opt_name", k));
                    let mut n: String = ui.data(|m| m.get_temp(nid)).unwrap_or_else(|| o.name.clone());
                    let r = ui.add(egui::TextEdit::singleline(&mut n).desired_width(140.0).id(nid));
                    if r.has_focus() {
                        ui.data_mut(|m| m.insert_temp(nid, n.clone()));
                    } else {
                        ui.data_mut(|m| m.remove::<String>(nid));
                        if r.lost_focus() && n.trim() != o.name && !n.trim().is_empty() && !names.iter().any(|x| x == n.trim()) {
                            renames.push((o.name.clone(), n.trim().to_string()));
                        }
                    }
                    let mut dsc = o.description.clone();
                    let r = ui.add(egui::TextEdit::singleline(&mut dsc).desired_width(180.0));
                    if r.gained_focus() {
                        desc_cp = true;
                    }
                    if r.changed() {
                        descs.push((o.name.clone(), dsc));
                    }
                    let live = self.project.devices.values().filter(|d| d.option == o.name).count();
                    ui.label(format!("{}", live + o.parked.devices.len()));
                    if ui.small_button("Delete").on_hover_text("Delete the option; its devices stay, always fitted").clicked() {
                        delete = Some(o.name.clone());
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut st.new_name).hint_text("New option, e.g. Additional pump 1").desired_width(240.0));
                let ok = !st.new_name.trim().is_empty() && !names.iter().any(|x| x == st.new_name.trim());
                if ui.add_enabled(ok, egui::Button::new("Add option")).clicked() {
                    add = true;
                }
            });
            ui.separator();
            ui.label(format!("{} device(s) selected on the sheet", sel_devs.len()));
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!names.is_empty(), |ui| {
                    egui::ComboBox::from_id_salt("opt_assign").selected_text(st.assign_to.clone()).show_ui(ui, |ui| {
                        for n in &names {
                            ui.selectable_value(&mut st.assign_to, n.clone(), n);
                        }
                    });
                });
                if ui.add_enabled(!sel_devs.is_empty() && !st.assign_to.is_empty(), egui::Button::new("Assign selected devices")).clicked() {
                    assign = Some(st.assign_to.clone());
                }
                if ui.add_enabled(!sel_devs.is_empty(), egui::Button::new("Make always fitted")).clicked() {
                    assign = Some(String::new());
                }
            });
        });
        if add {
            self.checkpoint();
            self.project.options.push(ProjectOption {
                name: st.new_name.trim().to_string(),
                description: String::new(),
                active: true,
                parked: Parked::default(),
            });
            self.project.touch();
            st.new_name.clear();
        }
        for (o, n) in renames {
            self.checkpoint();
            self.project.rename_option(&o, &n);
        }
        if desc_cp {
            self.checkpoint();
        }
        for (o, d) in descs {
            if let Some(x) = self.project.options.iter_mut().find(|x| x.name == o) {
                x.description = d;
                self.project.touch();
            }
        }
        if let Some(opt) = assign {
            self.checkpoint();
            for d in &sel_devs {
                if let Some(dv) = self.project.devices.get_mut(d) {
                    dv.option = opt.clone();
                }
            }
            self.project.touch();
            let what = if opt.is_empty() {
                "always fitted".to_string()
            } else {
                format!("in option {opt}")
            };
            self.log(format!("I - {} device(s) now {what}", sel_devs.len()));
        }
        for (n, on) in toggles {
            self.toggle_option(&n, on);
        }
        if let Some(n) = delete {
            self.checkpoint();
            self.project.delete_option(&n);
        }
        self.options_dialog = if open { Some(st) } else { None };
    }
}
