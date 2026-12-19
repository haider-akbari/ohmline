//! Add-ons ▸ Cabling ▸ Cables... (G41): the cable table (cables and their cores with both ends),
//! the connector view (every pin of one device with the cores landing on it) and the pin view
//! in Device Properties. All three edit the same `Project::cables` records.

use crate::app::App;
use crate::model::*;
use crate::reports::natural_key;
use crate::wiring;
use eframe::egui;

#[derive(Clone)]
pub(crate) struct CablesDialog {
    pub sel: Option<Id>,
    /// type for a new cable, e.g. `4G1.5`
    pub new_kind: String,
    /// 0 = cables, 1 = connector view
    pub tab: u8,
    pub device: Option<Id>,
    /// the type being edited, for cable `kind_for`
    pub kind_buf: String,
    pub kind_for: Option<Id>,
    /// the cable's type when `kind_buf` was filled: a different one (undo) refills it
    pub kind_seen: String,
    /// project revision right after the undo step taken on entering a field: a re-type made
    /// with nothing else changed since needs no second step
    pub cp_rev: Option<u64>,
}

impl Default for CablesDialog {
    fn default() -> Self {
        CablesDialog { sel: None, new_kind: "4G1.5".into(), tab: 0, device: None, kind_buf: String::new(), kind_for: None, kind_seen: String::new(), cp_rev: None }
    }
}

/// Every device pin of the project with its label, in designation order (core end picker).
pub(crate) fn pin_choices(p: &Project) -> Vec<(PinRef, String)> {
    let mut v = vec![];
    for d in p.devices.values() {
        let Some(c) = p.device_comp(d) else { continue };
        if c.kind == CompKind::SignalRef {
            continue;
        }
        for pin in &c.pins {
            let r = PinRef { device: d.id, pin: pin.no };
            v.push((r, wiring::pin_ref_label(p, &r)));
        }
    }
    v.sort_by_cached_key(|(_, l)| natural_key(l));
    v
}

/// A combo box choosing a core end (or none).
fn end_picker(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, cur: Option<PinRef>, pins: &[(PinRef, String)], p: &Project) -> Option<Option<PinRef>> {
    let text = cur.map(|r| wiring::pin_ref_label(p, &r)).unwrap_or_else(|| "—".into());
    let mut out = None;
    egui::ComboBox::from_id_salt(id).selected_text(text).width(150.0).height(320.0).show_ui(ui, |ui| {
        if ui.selectable_label(cur.is_none(), "—").clicked() {
            out = Some(None);
        }
        for (r, l) in pins {
            if ui.selectable_label(cur == Some(*r), l).clicked() {
                out = Some(Some(*r));
            }
        }
    });
    out
}

/// Re-type a cable: new cores from the type, keeping each core's ends by position.
pub(crate) fn retype_cable(c: &mut Cable, kind: &str) {
    let mut cores = wiring::cable_cores(kind);
    for (i, k) in cores.iter_mut().enumerate() {
        if let Some(old) = c.cores.get(i) {
            k.from = old.from;
            k.to = old.to;
        }
    }
    c.kind = kind.into();
    c.cores = cores;
}

enum Act {
    New,
    Delete(Id),
    Set(Id, Cable),
}

impl App {
    pub(crate) fn cables_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.cables_dialog.clone() else {
            return;
        };
        let mut open = true;
        let pins = pin_choices(&self.project);
        let mut acts: Vec<Act> = vec![];
        let mut focus = false;
        crate::dialog::Dialog::new("Cables").open(&mut open).default_size([900.0, 520.0]).resizable(true).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut st.tab, 0, "Cable table");
                ui.selectable_value(&mut st.tab, 1, "Connector view");
            });
            ui.separator();
            if st.tab == 0 {
                ui.horizontal(|ui| {
                    ui.label("Type");
                    ui.add(egui::TextEdit::singleline(&mut st.new_kind).desired_width(90.0)).on_hover_text("e.g. 4G1.5 (G = with green-yellow), 7x0.75, 2x1.5 C (screened)");
                    if ui.button("New cable").clicked() {
                        acts.push(Act::New);
                    }
                    ui.add_enabled_ui(st.sel.is_some(), |ui| {
                        if ui.button("Delete cable").clicked() {
                            acts.push(Act::Delete(st.sel.unwrap()));
                        }
                    });
                    ui.label(format!("{} cables", self.project.cables.len()));
                });
                ui.add_space(4.0);
                let mut list: Vec<&Cable> = self.project.cables.values().collect();
                list.sort_by_cached_key(|c| natural_key(&wiring::cable_designation(&self.project, c)));
                egui::Panel::left("cbl_list").resizable(true).default_size(220.0).show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for c in &list {
                            let used = c.cores.iter().filter(|k| k.from.is_some() || k.to.is_some()).count();
                            let t = format!("{}  {}  ({used}/{} used)", wiring::cable_designation(&self.project, c), c.kind, c.cores.len());
                            if ui.selectable_label(st.sel == Some(c.id), t).clicked() {
                                st.sel = Some(c.id);
                            }
                        }
                        if list.is_empty() {
                            ui.label("No cables yet: enter a type and press New cable.");
                        }
                    });
                });
                egui::CentralPanel::default().show(ui, |ui| {
                    let Some(c0) = st.sel.and_then(|s| self.project.cables.get(&s)).cloned() else {
                        ui.label("Select a cable.");
                        return;
                    };
                    let mut c = c0.clone();
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        focus |= ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(60.0)).gained_focus();
                        ui.label(&self.project.settings.sep_hla);
                        focus |= ui.add(egui::TextEdit::singleline(&mut c.hla).desired_width(60.0)).gained_focus();
                        ui.label(&self.project.settings.sep_loc);
                        focus |= ui.add(egui::TextEdit::singleline(&mut c.loc).desired_width(60.0)).gained_focus();
                        ui.label("Length m");
                        let r = ui.add(egui::DragValue::new(&mut c.length_m).range(0.0..=10000.0).speed(0.5));
                        focus |= r.gained_focus() || r.drag_started();
                    });
                    ui.horizontal(|ui| {
                        ui.label("Type");
                        if st.kind_for != Some(c.id) || st.kind_seen != c.kind {
                            st.kind_for = Some(c.id);
                            st.kind_buf = c.kind.clone();
                            st.kind_seen = c.kind.clone();
                        }
                        let r = ui.add(egui::TextEdit::singleline(&mut st.kind_buf).desired_width(110.0));
                        focus |= r.gained_focus();
                        if r.lost_focus() && st.kind_buf.trim() != c.kind {
                            retype_cable(&mut c, st.kind_buf.trim());
                        }
                        ui.label(egui::RichText::new("new cores from the type; ends kept by position").small());
                    });
                    ui.horizontal(|ui| {
                        ui.label("Article number");
                        focus |= ui.add(egui::TextEdit::singleline(&mut c.part_number).desired_width(110.0)).gained_focus();
                        ui.label("Supplier");
                        focus |= ui.add(egui::TextEdit::singleline(&mut c.supplier).desired_width(90.0)).gained_focus();
                        ui.label("Description");
                        focus |= ui.add(egui::TextEdit::singleline(&mut c.description).desired_width(160.0)).gained_focus();
                    })
                    .response
                    .on_hover_text("A cable with an article number is listed in the parts list, with its total length");
                    ui.add_space(4.0);
                    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                        egui::Grid::new("cbl_cores").striped(true).num_columns(5).spacing([8.0, 2.0]).show(ui, |ui| {
                            for h in ["Core", "Colour", "mm²", "From", "To"] {
                                ui.strong(h);
                            }
                            ui.end_row();
                            for (i, k) in c.cores.iter_mut().enumerate() {
                                focus |= ui.add_sized([56.0, 20.0], egui::TextEdit::singleline(&mut k.label)).gained_focus();
                                focus |= ui.add_sized([56.0, 20.0], egui::TextEdit::singleline(&mut k.color)).gained_focus();
                                focus |= ui.add(egui::TextEdit::singleline(&mut k.section).desired_width(40.0)).gained_focus();
                                if let Some(v) = end_picker(ui, ("cf", c0.id, i), k.from, &pins, &self.project) {
                                    k.from = v;
                                }
                                if let Some(v) = end_picker(ui, ("ct", c0.id, i), k.to, &pins, &self.project) {
                                    k.to = v;
                                }
                                ui.end_row();
                            }
                        });
                    });
                    if c != c0 {
                        acts.push(Act::Set(c.id, c));
                    }
                });
            } else {
                self.connector_view(ui, &mut st, &pins, &mut acts);
            }
        });
        if focus {
            self.checkpoint();
            st.cp_rev = Some(self.project.rev);
        }
        for a in acts {
            match a {
                Act::New => {
                    self.checkpoint();
                    let (hla, loc) = st.sel.and_then(|s| self.project.cables.get(&s)).map(|c| (c.hla.clone(), c.loc.clone())).unwrap_or_default();
                    st.sel = Some(wiring::add_cable(&mut self.project, &st.new_kind, &hla, &loc));
                }
                Act::Delete(id) => {
                    self.checkpoint();
                    self.project.cables.remove(&id);
                    self.project.touch();
                    st.sel = None;
                    st.kind_for = None;
                    st.kind_buf.clear();
                }
                Act::Set(id, c) => {
                    // structural edits (end pickers, re-typing) get their own undo step
                    let Some(old) = self.project.cables.get(&id) else { continue };
                    let structural = old.cores.len() != c.cores.len() || old.cores.iter().zip(&c.cores).any(|(a, b)| a.from != b.from || a.to != b.to);
                    if structural && st.cp_rev != Some(self.project.rev) {
                        self.checkpoint();
                    }
                    self.project.cables.insert(id, c);
                    self.project.touch();
                }
            }
        }
        self.cables_dialog = if open { Some(st) } else { None };
    }

    /// Connector view: the pins of one device and the cable cores on each.
    fn connector_view(&mut self, ui: &mut egui::Ui, st: &mut CablesDialog, pins: &[(PinRef, String)], acts: &mut Vec<Act>) {
        let mut devs: Vec<(String, Id)> = vec![];
        for (r, _) in pins {
            if devs.last().map(|d| d.1) != Some(r.device) && !devs.iter().any(|d| d.1 == r.device) {
                if let Some(d) = self.project.devices.get(&r.device) {
                    devs.push((self.project.designation(d), d.id));
                }
            }
        }
        devs.sort_by_cached_key(|d| natural_key(&d.0));
        ui.horizontal(|ui| {
            ui.label("Device");
            let cur = st.device.and_then(|d| devs.iter().find(|x| x.1 == d)).map(|x| x.0.clone()).unwrap_or_else(|| "—".into());
            egui::ComboBox::from_id_salt("cbl_dev").selected_text(cur).height(320.0).show_ui(ui, |ui| {
                for (l, id) in &devs {
                    ui.selectable_value(&mut st.device, Some(*id), l);
                }
            });
        });
        let Some(dev) = st.device.and_then(|d| self.project.devices.get(&d)).cloned() else {
            ui.label("Choose a device to see its pins and the cable cores on them.");
            return;
        };
        let mut cables: Vec<&Cable> = self.project.cables.values().collect();
        cables.sort_by_cached_key(|c| natural_key(&wiring::cable_designation(&self.project, c)));
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("cbl_conn").striped(true).num_columns(4).spacing([10.0, 2.0]).show(ui, |ui| {
                for h in ["Pin", "Cable / core", "Other end", ""] {
                    ui.strong(h);
                }
                ui.end_row();
                for (r, _) in pins.iter().filter(|(r, _)| r.device == dev.id) {
                    let here = wiring::cores_at(&self.project, *r);
                    ui.label(self.project.pin_name(&dev, r.pin));
                    if here.is_empty() {
                        // land a free core of any cable here
                        let mut pick: Option<(Id, usize)> = None;
                        egui::ComboBox::from_id_salt(("cbl_land", r.pin)).selected_text("—").width(170.0).height(320.0).show_ui(ui, |ui| {
                            for c in &cables {
                                for (i, k) in c.cores.iter().enumerate() {
                                    if k.from.is_none() || k.to.is_none() {
                                        if ui.selectable_label(false, format!("{} / {}", wiring::cable_designation(&self.project, c), k.label)).clicked() {
                                            pick = Some((c.id, i));
                                        }
                                    }
                                }
                            }
                        });
                        ui.label("");
                        ui.label("");
                        if let Some((cid, i)) = pick {
                            let mut c = self.project.cables[&cid].clone();
                            if c.cores[i].from.is_none() {
                                c.cores[i].from = Some(*r);
                            } else {
                                c.cores[i].to = Some(*r);
                            }
                            acts.push(Act::Set(cid, c));
                        }
                    } else {
                        let mut first = true;
                        for (cid, i) in here {
                            if !first {
                                ui.end_row();
                                ui.label("");
                            }
                            first = false;
                            let c = &self.project.cables[&cid];
                            let k = &c.cores[i];
                            if ui.link(format!("{} / {}", wiring::cable_designation(&self.project, c), k.label)).clicked() {
                                st.sel = Some(cid);
                                st.tab = 0;
                            }
                            let other = if k.from == Some(*r) { k.to } else { k.from };
                            ui.label(other.map(|o| wiring::pin_ref_label(&self.project, &o)).unwrap_or_else(|| "—".into()));
                            if ui.small_button("Remove").clicked() {
                                let mut c2 = c.clone();
                                if c2.cores[i].from == Some(*r) {
                                    c2.cores[i].from = None;
                                } else {
                                    c2.cores[i].to = None;
                                }
                                acts.push(Act::Set(cid, c2));
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }

    /// The cable cores on the pins of one device (Device Properties ▸ Device II); a click opens the cable.
    pub(crate) fn cable_pins_ui(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(dev) = self.project.devices.get(&id).cloned() else { return };
        let Some(comp) = self.project.device_comp(&dev).cloned() else { return };
        let rows: Vec<(String, Id, String, String)> = comp
            .pins
            .iter()
            .flat_map(|p| {
                let r = PinRef { device: id, pin: p.no };
                wiring::cores_at(&self.project, r).into_iter().map(move |x| (r, x))
            })
            .map(|(r, (cid, i))| {
                let c = &self.project.cables[&cid];
                let k = &c.cores[i];
                let other = if k.from == Some(r) { k.to } else { k.from };
                (self.project.pin_name(&dev, r.pin), cid, format!("{} / {}", wiring::cable_designation(&self.project, c), k.label), other.map(|o| wiring::pin_ref_label(&self.project, &o)).unwrap_or_default())
            })
            .collect();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.strong("Cable cores");
            if ui.small_button("Connector view…").clicked() {
                self.cables_dialog = Some(CablesDialog { tab: 1, device: Some(id), ..Default::default() });
            }
        });
        if rows.is_empty() {
            ui.label("No cable core lands on this device.");
            return;
        }
        egui::Grid::new("devp_cbl").striped(true).num_columns(3).show(ui, |ui| {
            for h in ["Pin", "Cable / core", "Other end"] {
                ui.strong(h);
            }
            ui.end_row();
            for (pin, cid, core, other) in rows {
                ui.label(pin);
                if ui.link(core).clicked() {
                    self.cables_dialog = Some(CablesDialog { sel: Some(cid), ..Default::default() });
                }
                ui.label(other);
                ui.end_row();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retype_keeps_core_ends_by_position() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let id = wiring::add_cable(&mut p, "3G1.5", "", "");
        let r = PinRef { device: 7, pin: 1 };
        p.cables.get_mut(&id).unwrap().cores[0].from = Some(r);
        let mut c = p.cables[&id].clone();
        retype_cable(&mut c, "5G2.5 C");
        assert_eq!(c.cores.len(), 6);
        assert_eq!(c.cores[0].from, Some(r));
        assert_eq!(c.cores[4].label, "GNYE");
        assert!(c.cores[5].shield);
        assert_eq!(c.cores[0].section, "2.5");
    }
}
