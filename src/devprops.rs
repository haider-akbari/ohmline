//! Device Properties (tabbed like the reference dialog), Insert New Sheet and the Device Table.

use crate::app::*;
use crate::engine;
use crate::model::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke};
use std::collections::BTreeSet;

/// Whether a strip-level Device Table edit may include every terminal (G81).
fn strip_fully_in_scope(p: &Project, scope: Option<&BTreeSet<Id>>, term: Id) -> bool {
    let Some(ids) = scope else { return true };
    let Some(d) = p.devices.get(&term) else { return false };
    let members = p.strip_terminals(&d.name, &d.hla, &d.loc);
    !members.is_empty() && members.iter().all(|id| ids.contains(id))
}

impl App {
    /// Components the device may be switched to: the same kind and device structure (the same
    /// symbol in every slot), see `ComponentDef::same_structure`.
    pub(crate) fn compatible_components(&self, dev: &Device) -> Vec<(String, u32, String)> {
        let Some(cur) = self.project.device_comp(dev) else { return vec![] };
        let mut v: Vec<(String, u32, String)> = self
            .lib
            .current_components()
            .filter(|c| cur.same_structure(c))
            .map(|c| (c.name.clone(), c.version, c.part_number.clone()))
            .collect();
        // the component in use always stays in the list
        if !v.iter().any(|x| x.0 == cur.name && x.1 == cur.version) {
            v.push((cur.name.clone(), cur.version, cur.part_number.clone()));
        }
        v.sort();
        v
    }

    fn change_component(&mut self, dev_id: Id, name: &str, version: u32) {
        if let Some(comp) = self.lib.component(name, version).cloned() {
            let impacts = engine::preview_component_change(&self.project, &self.lib, dev_id, &comp);
            if !impacts.is_empty() {
                self.pending_pin_warn = Some(PendingPinWarning {
                    action: PendingPinAction::ChangeComponent { dev_id, name: name.to_string(), version },
                    impacts,
                });
                return;
            }
        }
        self.apply_change_component(dev_id, name, version);
    }

    pub(crate) fn apply_change_component(&mut self, dev_id: Id, name: &str, version: u32) {
        if !self.project.import_component(&self.lib, name, version) {
            return;
        }
        let Some(comp) = self.project.library.component(name, version).cloned() else { return };
        let have: BTreeSet<u32> = self.project.device_gates(dev_id).iter().map(|g| g.gate_no).collect();
        for g in &comp.gates {
            if !have.contains(&g.no) {
                let gid = self.project.alloc();
                self.project.gates.insert(gid, GateInst { id: gid, device: dev_id, gate_no: g.no, sheet: None, x: 0.0, y: 0.0, rot: 0, text_moves: Default::default(), texts: Default::default(), hidden: Default::default(), scale: 1.0, variant: false, text_turns: Default::default() });
            }
        }
        // drop unplaced symbol slots the new component does not have
        let drop: Vec<Id> = self.project.gates.values().filter(|g| g.device == dev_id && g.sheet.is_none() && comp.gate(g.gate_no).is_none()).map(|g| g.id).collect();
        for g in drop {
            self.project.gates.remove(&g);
        }
        if let Some(d) = self.project.devices.get_mut(&dev_id) {
            d.component = name.to_string();
            d.comp_version = version;
        }
        self.project.touch();
        let msg = format!("I - Component of {} changed to {name}", self.project.devices.get(&dev_id).map(|d| self.project.designation(d)).unwrap_or_default());
        self.log(msg);
    }

    /// Device Table: a new component for a row, named by component name or by article
    /// number. A strip's row changes every terminal of the strip; a terminal strip takes only
    /// terminal components, a device only device components.
    pub(crate) fn replace_component_in_table(&mut self, ids: &[Id], key: &str, by_article: bool) {
        let Some(d) = ids.first().and_then(|i| self.project.devices.get(i)).cloned() else { return };
        let Some(kind) = self.project.device_comp(&d).map(|c| c.kind) else { return };
        if key.is_empty() {
            return;
        }
        let what = if by_article { "article number" } else { "component" };
        let Some((name, version)) = find_component(&self.lib, &self.project.library, key, by_article, kind) else {
            self.log(format!("E - No {} component with {what} {key} in the database", if kind == CompKind::Terminal { "terminal" } else { "device" }));
            return;
        };
        if ids.len() == 1 && kind != CompKind::Terminal {
            if (d.component.as_str(), d.comp_version) != (name.as_str(), version) {
                self.change_component(ids[0], &name, version);
            }
            return;
        }
        // a terminal strip: every terminal (one pin each) takes the new type
        if !self.project.import_component(&self.lib, &name, version) && self.project.library.component(&name, version).is_none() {
            return;
        }
        let mut n = 0;
        for i in ids {
            if let Some(dm) = self.project.devices.get_mut(i) {
                if (dm.component.as_str(), dm.comp_version) != (name.as_str(), version) {
                    dm.component = name.clone();
                    dm.comp_version = version;
                    n += 1;
                }
            }
        }
        if n > 0 {
            self.project.touch();
            self.log(format!("I - Terminal strip {} changed to {name} ({n} terminal(s))", self.project.designation(&d)));
        }
    }

    /// Rename the whole terminal strip `term` belongs to: the strip and every terminal of it,
    /// in the Device Table, the Devices tree (F2) and wherever else a strip is renamed.
    /// Refused when the name is already used at that =/+ (by a strip or a device).
    pub(crate) fn rename_whole_strip(&mut self, term: Id, name: &str) {
        self.project.sync_strips();
        let Some(d) = self.project.devices.get(&term).cloned() else { return };
        let Some(sid) = d.parent.filter(|s| self.project.strips.contains_key(s)) else { return };
        if name.is_empty() || name == d.name {
            return;
        }
        let device_there = self.project.devices.values().any(|o| o.parent != Some(sid) && o.name == name && o.hla == d.hla && o.loc == d.loc);
        let strip_there = self.project.strips.values().any(|o| o.id != sid && o.name == name && o.hla == d.hla && o.loc == d.loc);
        if device_there || strip_there {
            self.log(format!("W - -{name} is already used there; strip -{} not renamed", d.name));
            return;
        }
        self.checkpoint();
        self.project.rename_strip(sid, name, &d.hla, &d.loc);
        self.project.touch();
        let n = self.project.devices.values().filter(|o| o.parent == Some(sid)).count();
        self.log(format!("I - Terminal strip -{} renamed to -{name} ({n} terminal(s))", d.name));
    }

    /// Every terminal of the strip `term` belongs to.
    pub(crate) fn strip_terminals_of(&mut self, term: Id) -> Vec<Id> {
        self.project.sync_strips();
        let Some(sid) = self.project.devices.get(&term).and_then(|d| d.parent) else { return vec![term] };
        let mut v: Vec<Id> = self.project.devices.values().filter(|o| o.parent == Some(sid)).map(|o| o.id).collect();
        v.sort();
        v
    }

    pub(crate) fn device_props_ui(&mut self, ui: &mut egui::Ui, id: Id) -> bool {
        let mut changed = false;
        let Some(dev) = self.project.devices.get(&id).cloned() else {
            ui.label("The device no longer exists.");
            return false;
        };
        let Some(comp) = self.project.device_comp(&dev).cloned() else { return false };
        // a signal reference is no component: its own small dialog
        if comp.kind == CompKind::SignalRef {
            return self.sigref_props_ui(ui, id);
        }
        crate::dialog::tabs(ui, &mut self.devprop_tab, &["Device", "Device II", "Signal", "Pins", "Component"]);
        match self.devprop_tab {
            0 => {
                let hlas: BTreeSet<String> = self.project.devices.values().map(|d| d.hla.clone()).chain(self.project.sheets.iter().map(|s| s.hla.clone())).filter(|s| !s.is_empty()).collect();
                let locs: BTreeSet<String> = self.project.devices.values().map(|d| d.loc.clone()).chain(self.project.sheets.iter().map(|s| s.loc.clone())).filter(|s| !s.is_empty()).collect();
                let compat = self.compatible_components(&dev);
                let opt_names: Vec<String> = self.project.options.iter().map(|o| o.name.clone()).collect();
                let signals: BTreeSet<String> = self
                    .project
                    .devices
                    .values()
                    .filter(|o| o.id != id && !o.name.is_empty() && self.project.device_comp(o).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false))
                    .map(|o| o.name.clone())
                    .collect();
                let mut change_to: Option<(String, u32)> = None;
                let mut open_editor = false;
                let attr_defs = self.project.all_attr_defs();
                let d = self.project.devices.get_mut(&id).unwrap();
                egui::Grid::new("devp_main").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                    let label = match comp.kind {
                        CompKind::SignalRef => "Signal name:",
                        CompKind::Terminal => "Terminal strip:",
                        CompKind::Device => "Device designation:",
                    };
                    // U3: the tick box in front of a field shows that part on the drawing
                    ui.horizontal(|ui| {
                        let mut show = !d.hide_name;
                        if ui.checkbox(&mut show, "").on_hover_text("Show on the drawing").changed() {
                            d.hide_name = !show;
                            changed = true;
                        }
                        ui.label(label);
                    });
                    if comp.kind == CompKind::SignalRef {
                        // U11: pick an existing signal (any outgoing or incoming reference) so
                        // this one becomes its partner
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            changed |= ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(240.0)).changed();
                            egui::ComboBox::from_id_salt("devp_sig").width(18.0).selected_text("").show_ui(ui, |ui| {
                                for v in &signals {
                                    if ui.selectable_label(&d.name == v, v).clicked() {
                                        d.name = v.clone();
                                        changed = true;
                                    }
                                }
                            });
                        });
                    } else {
                        changed |= ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(260.0)).changed();
                    }
                    ui.end_row();
                    if comp.kind == CompKind::Terminal {
                        ui.label("Terminal number:");
                        let mut t = d.pin_names.values().next().cloned().unwrap_or_else(|| comp.pins.first().map(|p| p.name.clone()).unwrap_or_default());
                        if ui.add(egui::TextEdit::singleline(&mut t).desired_width(260.0)).changed() {
                            // every pin of the terminal carries the number, also when none was
                            // set on the device yet (the component's own names were shown)
                            for p in &comp.pins {
                                d.pin_names.insert(p.no, t.clone());
                            }
                            for v in d.pin_names.values_mut() {
                                *v = t.clone();
                            }
                            changed = true;
                        }
                        ui.end_row();
                    }
                    for (label, field, list, salt, hide) in [
                        ("Higher level assignment:", &mut d.hla, &hlas, "hla", &mut d.hide_hla),
                        ("Location:", &mut d.loc, &locs, "loc", &mut d.hide_loc),
                    ] {
                        ui.horizontal(|ui| {
                            let mut show = !*hide;
                            if ui.checkbox(&mut show, "").on_hover_text("Show on the drawing").changed() {
                                *hide = !show;
                                changed = true;
                            }
                            ui.label(label);
                        });
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            changed |= ui.add(egui::TextEdit::singleline(field).hint_text("<no entry>").desired_width(240.0)).changed();
                            egui::ComboBox::from_id_salt(("devp", salt)).width(18.0).selected_text("").show_ui(ui, |ui| {
                                if ui.selectable_label(field.is_empty(), "<no entry>").clicked() {
                                    field.clear();
                                    changed = true;
                                }
                                for v in list {
                                    if ui.selectable_label(field == v, v).clicked() {
                                        *field = v.clone();
                                        changed = true;
                                    }
                                }
                            });
                        });
                        ui.end_row();
                    }
                    ui.label("View number:");
                    ui.add_enabled(false, egui::Label::new("<no entry>"));
                    ui.end_row();
                    ui.label("Component:");
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("devp_comp").width(232.0).selected_text(format!("{}  ({})", comp.name, comp.part_number)).show_ui(ui, |ui| {
                            for (n, v, pn) in &compat {
                                if ui.selectable_label(*n == comp.name, format!("{n}  ({pn})")).clicked() && *n != comp.name {
                                    change_to = Some((n.clone(), *v));
                                }
                            }
                        });
                        if ui.button("...").on_hover_text("Open the component in the component editor").clicked() {
                            open_editor = true;
                        }
                    });
                    ui.end_row();
                    ui.label("Function:");
                    changed |= ui.add(egui::TextEdit::singleline(&mut d.function).desired_width(260.0)).changed();
                    ui.end_row();
                    // G39: option membership (options are set up in View ▸ Options...)
                    ui.label("Option:");
                    let shown = if d.option.is_empty() { "<always fitted>".to_string() } else { d.option.clone() };
                    ui.add_enabled_ui(!opt_names.is_empty(), |ui| {
                        egui::ComboBox::from_id_salt("devp_opt").width(232.0).selected_text(shown).show_ui(ui, |ui| {
                            if ui.selectable_label(d.option.is_empty(), "<always fitted>").clicked() && !d.option.is_empty() {
                                d.option.clear();
                                changed = true;
                            }
                            for n in &opt_names {
                                if ui.selectable_label(d.option == *n, n).clicked() && d.option != *n {
                                    d.option = n.clone();
                                    changed = true;
                                }
                            }
                        });
                    });
                    ui.end_row();
                });
                ui.add_space(6.0);
                // attribute grid: component values as defaults, device entries override
                ui.strong("Attributes");
                let keys = device_attr_keys(d, &comp.attributes);
                let mut delete: Option<String> = None;
                egui::Grid::new("devp_attr").striped(true).num_columns(2).min_col_width(140.0).show(ui, |ui| {
                    ui.strong("Show  Name").on_hover_text("Ticked attributes are drawn on the schematic");
                    ui.strong("Entry");
                    ui.end_row();
                    for k in keys {
                        // U4: ticked attributes are drawn on the schematic
                        ui.horizontal(|ui| {
                            let mut show = d.shown_attrs.contains(&k);
                            if ui.checkbox(&mut show, "").on_hover_text("Show on the schematic").changed() {
                                if show {
                                    d.shown_attrs.insert(k.clone());
                                } else {
                                    d.shown_attrs.remove(&k);
                                }
                                changed = true;
                            }
                            ui.label(&k);
                        });
                        let in_comp = comp.attributes.contains_key(&k);
                        let default = comp.attributes.get(&k).cloned().unwrap_or_default();
                        let mut v = d.attributes.get(&k).cloned().unwrap_or_else(|| default.clone());
                        ui.horizontal(|ui| {
                            // a defined attribute: its own kind of input, its unit, its rule
                            if crate::dialogs::attr_value_ui(ui, attr_defs.iter().find(|a| a.name == k), &mut v, 240.0) {
                                // a component attribute set back to its default drops the
                                // override; the device's own attribute stays (even empty), so
                                // its row does not vanish or move while it is typed in
                                if in_comp && v == default {
                                    d.attributes.remove(&k);
                                } else {
                                    d.attributes.insert(k.clone(), v);
                                }
                                changed = true;
                            }
                            if !in_comp && ui.small_button("✕").on_hover_text("Delete this attribute").clicked() {
                                delete = Some(k.clone());
                            }
                        });
                        ui.end_row();
                    }
                });
                if let Some(k) = delete {
                    d.attributes.remove(&k);
                    d.attr_order.retain(|x| *x != k);
                    d.shown_attrs.remove(&k);
                    changed = true;
                }
                let key_id = ui.make_persistent_id(("devp_newattr", id));
                let mut new_attr: (String, String) = ui.data_mut(|m| m.get_temp(key_id).unwrap_or_default());
                ui.horizontal(|ui| {
                    // the defined device attributes to pick from
                    egui::ComboBox::from_id_salt(("devp_defattr", id)).selected_text("Defined…").width(90.0).show_ui(ui, |ui| {
                        for a in attr_defs.iter().filter(|a| a.owned_by(AttrOwner::Device) && !d.attributes.contains_key(&a.name)) {
                            let label = if a.unit.is_empty() { a.name.clone() } else { format!("{} [{}]", a.name, a.unit) };
                            if ui.selectable_label(false, label).on_hover_text(&a.description).clicked() {
                                new_attr.0 = a.name.clone();
                            }
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut new_attr.0).hint_text("new attribute").desired_width(140.0));
                    ui.add(egui::TextEdit::singleline(&mut new_attr.1).hint_text("value").desired_width(160.0));
                    if ui.button("Add").clicked() && !new_attr.0.trim().is_empty() {
                        let name = new_attr.0.trim().to_string();
                        d.attributes.insert(name.clone(), new_attr.1.clone());
                        // added attributes go to the end of the list, not into alphabetic order
                        if !comp.attributes.contains_key(&name) && !d.attr_order.contains(&name) {
                            d.attr_order.push(name);
                        }
                        new_attr = Default::default();
                        changed = true;
                    }
                });
                ui.data_mut(|m| m.insert_temp(key_id, new_attr));
                // the original's bottom options; "Don't purge if device is unused" works here
                // (Purge leaves such devices alone), the others aren't available yet
                if let Some(o) = &d.origin {
                    ui.label(format!("From macro {} (revision {})", o.name, o.revision)).on_hover_text(format!("Macro ID {}\nInsertion {}", o.guid, o.instance));
                }
                ui.separator();
                let mut keep = d.attributes.get("Don't purge").map(|v| v == "1").unwrap_or(false);
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut keep, "Don't purge if device is unused").changed() {
                        if keep {
                            d.attributes.insert("Don't purge".into(), "1".into());
                        } else {
                            d.attributes.remove("Don't purge");
                        }
                        changed = true;
                    }
                    ui.add_enabled(false, egui::Checkbox::new(&mut true.clone(), "Use structure from device"));
                });
                ui.horizontal(|ui| {
                    ui.add_enabled(false, egui::Checkbox::new(&mut false.clone(), "Device is master of assembly"));
                    ui.add_enabled(false, egui::Checkbox::new(&mut false.clone(), "Sealed"));
                });
                if let Some((n, v)) = change_to {
                    self.change_component(id, &n, v);
                    if self.pending_pin_warn.is_none() {
                        changed = true;
                    }
                }
                if open_editor {
                    self.editor.open_for_with_fallback(&self.lib, &self.project.library, Some(&comp.name));
                }
            }
            1 => {
                ui.label("Symbols of this device, their role and where they are placed (reference format /sheet.RowColumn).");
                let mut gate_edit: Vec<(Id, Option<f32>, bool)> = Vec::new();
                egui::Grid::new("devp_gates").striped(true).num_columns(6).show(ui, |ui| {
                    ui.strong("Symbol");
                    ui.strong("Pins");
                    ui.strong("Role");
                    ui.strong("Placement");
                    ui.strong("Scale");
                    ui.strong("Texts");
                    ui.end_row();
                    for g in self.project.device_gates(id) {
                        let Some(gd) = comp.gate(g.gate_no) else { continue };
                        ui.label(&gd.symbol);
                        ui.label(gd.map.iter().map(|m| self.project.pin_name(&dev, m.1)).collect::<Vec<_>>().join(","));
                        ui.label(if comp.is_master(g.gate_no) {
                            "master"
                        } else if comp.master_of(g.gate_no).is_some() {
                            "slave"
                        } else {
                            "-"
                        });
                        ui.label(if g.sheet.is_some() { engine::gate_ref(&self.project, g, None) } else { "not placed".into() });
                        // drawn bigger or smaller than the symbol (legends, overviews)
                        let mut sc = g.scale;
                        let r = ui.add(egui::DragValue::new(&mut sc).range(0.1..=10.0).speed(0.05).max_decimals(2)).on_hover_text("Drawn this many times the symbol's size");
                        let new_scale = (r.changed() && sc > 0.0).then_some(sc);
                        let mut show = false;
                        if g.hidden.is_empty() {
                            ui.label("-");
                        } else if ui.button(format!("Show {} hidden", g.hidden.len())).on_hover_text("Bring back the texts deleted from this symbol").clicked() {
                            show = true;
                        }
                        if new_scale.is_some() || show {
                            gate_edit.push((g.id, new_scale, show));
                        }
                        ui.end_row();
                    }
                });
                if !gate_edit.is_empty() {
                    self.checkpoint();
                    for (gid, sc, show) in gate_edit {
                        if show {
                            if let Some(gi) = self.project.gates.get_mut(&gid) {
                                gi.hidden.clear();
                            }
                        }
                        if let Some(sc) = sc {
                            self.rescale_gate(gid, sc);
                        }
                    }
                    self.project.touch();
                    changed = true;
                }
                // the cross-references as the named attributes the original shows (G16); they are
                // worked out from the placements, so they are read-only here
                ui.add_space(8.0);
                ui.strong("Cross-reference attributes");
                egui::Grid::new("devp_xref").striped(true).num_columns(3).show(ui, |ui| {
                    ui.strong("Symbol");
                    ui.strong("Name");
                    ui.strong("Entry");
                    ui.end_row();
                    let mut any = false;
                    for g in self.project.device_gates(id) {
                        if g.sheet.is_none() {
                            continue;
                        }
                        let Some(gd) = comp.gate(g.gate_no) else { continue };
                        let m = engine::master_ref(&self.project, g);
                        if !m.is_empty() {
                            ui.label(&gd.symbol);
                            ui.label("Reference to master");
                            ui.label(m);
                            ui.end_row();
                            any = true;
                        }
                        for (k, s) in engine::slave_refs(&self.project, g).iter().enumerate() {
                            ui.label(&gd.symbol);
                            ui.label(format!("Reference to slave ({})", k + 1));
                            ui.label(s);
                            ui.end_row();
                            any = true;
                        }
                    }
                    if !any {
                        ui.label("–");
                        ui.label("no master/slave references");
                        ui.end_row();
                    }
                });
            }
            2 | 3 => {
                let rows: Vec<(String, String, bool, u32)> = {
                    let mut v = vec![];
                    for (i, pp) in self.derived.pins.iter().enumerate() {
                        if pp.device == id {
                            v.push((self.project.pin_name(&dev, pp.pin_no), self.derived.potentials[self.derived.pot_of_pin[i]].signal.clone(), self.derived.pin_connected[i], pp.pin_no));
                        }
                    }
                    v.sort_by(|a, b| natural(&a.0).cmp(&natural(&b.0)));
                    v.dedup_by(|a, b| a.3 == b.3);
                    v
                };
                if self.devprop_tab == 2 {
                    egui::Grid::new("devp_sig").striped(true).num_columns(2).show(ui, |ui| {
                        ui.strong("Pin");
                        ui.strong("Signal");
                        ui.end_row();
                        for (n, s, _, _) in &rows {
                            ui.label(n);
                            ui.label(s);
                            ui.end_row();
                        }
                    });
                } else {
                    // as in the original's Pins tab: device → each symbol with its placement → its pins with their signal
                    let dev_line = format!("{}  {}", self.project.designation(&dev), comp.part_number);
                    egui::Frame::new().stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(170, 170, 170))).inner_margin(4.0).show(ui, |ui| {
                        ui.strong("Selected devices");
                        egui::CollapsingHeader::new(dev_line).id_salt(("devp_pintree", id)).default_open(true).show(ui, |ui| {
                            for g in self.project.device_gates(id) {
                                let Some(gd) = comp.gate(g.gate_no) else { continue };
                                let placed = if g.sheet.is_some() { engine::gate_ref(&self.project, g, None) } else { "not placed".into() };
                                egui::CollapsingHeader::new(format!("{}    {placed}", gd.symbol)).id_salt(("devp_pintree_g", g.id)).default_open(true).show(ui, |ui| {
                                    egui::Grid::new(("devp_pintree_pins", g.id)).num_columns(2).spacing([24.0, 1.0]).show(ui, |ui| {
                                        for m in &gd.map {
                                            ui.label(format!("→ {}", self.project.pin_name(&dev, m.1)));
                                            let sig = rows.iter().find(|r| r.3 == m.1).map(|r| r.1.clone()).unwrap_or_default();
                                            ui.label(sig);
                                            ui.end_row();
                                        }
                                    });
                                });
                            }
                        });
                    });
                    ui.add_space(6.0);
                    let d = self.project.devices.get_mut(&id).unwrap();
                    egui::Grid::new("devp_pins").striped(true).num_columns(3).show(ui, |ui| {
                        ui.strong("Pin name");
                        ui.strong("Connected");
                        ui.strong("Component pin");
                        ui.end_row();
                        for p in &comp.pins {
                            let mut n = d.pin_names.get(&p.no).cloned().unwrap_or_else(|| p.name.clone());
                            if ui.add(egui::TextEdit::singleline(&mut n).desired_width(80.0)).changed() {
                                if n == p.name {
                                    d.pin_names.remove(&p.no);
                                } else {
                                    d.pin_names.insert(p.no, n.clone());
                                }
                                changed = true;
                            }
                            let con = rows.iter().find(|r| r.3 == p.no).map(|r| r.2);
                            ui.label(match con {
                                Some(true) => "yes",
                                Some(false) => "no",
                                None => "not placed",
                            });
                            ui.label(&p.name);
                            ui.end_row();
                        }
                    });
                }
                changed |= self.plc_channels_ui(ui, id);
                self.cable_pins_ui(ui, id);
            }
            _ => {
                egui::Grid::new("devp_comp").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                    for (k, v) in [
                        ("Component", comp.name.clone()),
                        ("Version", dev.comp_version.to_string()),
                        ("Article number", comp.part_number.clone()),
                        ("Supplier", comp.supplier.clone()),
                        ("Description", comp.description.clone()),
                        ("Class", comp.class_path.join(" / ")),
                        ("Device letter code", comp.letter_code.clone()),
                        ("Price", format!("{:.2}", comp.price)),
                    ] {
                        ui.label(k);
                        ui.label(v);
                        ui.end_row();
                    }
                    for (k, v) in &comp.attributes {
                        ui.label(k);
                        ui.label(v);
                        ui.end_row();
                    }
                });
            }
        }
        changed
    }

    pub(crate) fn open_new_sheet_dialog(&mut self, at: Option<Id>) {
        let cur = (self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some()).then_some(self.cur_sheet);
        let at = at.or(cur).or_else(|| self.project.sheets.last().map(|s| s.id));
        let base = at.and_then(|a| self.project.sheet(a)).cloned();
        // U23: next to a sheet of a sheet group the new sheet takes the group's next number;
        // G139: otherwise the next number in the sheet's =HLA / +LOC
        let name = match base.as_ref().and_then(|s| s.group_code()) {
            Some(code) => self.project.next_group_name(&code, None),
            None => match base.as_ref() {
                Some(b) => self.project.next_sheet_number(&b.hla, &b.loc),
                None => self.project.next_sheet_number("", ""),
            },
        };
        self.new_sheet = Some(NewSheetDraft {
            name,
            title: "Circuit diagram".into(),
            hla: base.as_ref().map(|s| s.hla.clone()).unwrap_or_default(),
            loc: base.as_ref().map(|s| s.loc.clone()).unwrap_or_default(),
            paper: base.as_ref().and_then(|s| s.paper),
            frame_name: base.as_ref().and_then(|s| s.frame_name.clone()),
            characteristic: base.as_ref().map(|s| s.characteristic.clone()).unwrap_or_default(),
            cover: false,
            at,
            before: false,
        });
    }

    pub(crate) fn extra_windows(&mut self, ctx: &egui::Context) {
        // ── Insert New Sheet ──
        if let Some(mut d) = self.new_sheet.take() {
            let mut open = true;
            let mut ok = false;
            let mut cancel = false;
            let at_name = d.at.and_then(|a| self.project.sheet(a)).map(|s| s.name.clone()).unwrap_or_default();
            let def_paper = self.project.frame.paper;
            let def_frame_name = self.project.frame.name.clone();
            let avail_frames = self.available_frame_names();
            crate::dialog::Dialog::new("Insert New Sheet").open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
                egui::Grid::new("ns").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                    ui.label("Name:");
                    ui.text_edit_singleline(&mut d.name);
                    ui.end_row();
                    ui.label("Higher level assignment:");
                    ui.add(egui::TextEdit::singleline(&mut d.hla).hint_text("<no entry>"));
                    ui.end_row();
                    ui.label("Location:");
                    ui.add(egui::TextEdit::singleline(&mut d.loc).hint_text("<no entry>"));
                    ui.end_row();
                    ui.label("Title:");
                    ui.text_edit_singleline(&mut d.title);
                    ui.end_row();
                    ui.label("Plot frame:");
                    let fr_lbl = match d.frame_name.as_deref() {
                        None => format!("{def_frame_name} (project default)"),
                        Some(n) => n.to_string(),
                    };
                    egui::ComboBox::from_id_salt("ns_frame").selected_text(fr_lbl).show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.frame_name, None, format!("{def_frame_name} (project default)"));
                        for fname in &avail_frames {
                            ui.selectable_value(&mut d.frame_name, Some(fname.clone()), fname);
                        }
                    });
                    ui.end_row();
                    ui.label("Format:");
                    let fmt_label = match d.paper {
                        None => format!("{} (project default)", def_paper.name()),
                        Some(p) => p.name().to_string(),
                    };
                    egui::ComboBox::from_id_salt("ns_fmt").selected_text(fmt_label).show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.paper, None, format!("{} (project default)", def_paper.name()));
                        for p in Paper::ALL {
                            ui.selectable_value(&mut d.paper, Some(p), p.name());
                        }
                    });
                    ui.end_row();
                    ui.label("Characteristic:");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut d.characteristic).hint_text("<no entry>").desired_width(130.0));
                        egui::ComboBox::from_id_salt("ns_char").selected_text("").width(22.0).show_ui(ui, |ui| {
                            for ch in ["", "Circuit diagram", "Overview", "Power", "Control", "Panel", "Terminal plan"] {
                                let lbl = if ch.is_empty() { "<no entry>" } else { ch };
                                if ui.selectable_label(d.characteristic == ch, lbl).clicked() {
                                    d.characteristic = ch.to_string();
                                }
                            }
                        });
                    });
                    ui.end_row();
                    ui.label("Type:");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.cover, false, "Schematic");
                        ui.radio_value(&mut d.cover, true, "Cover sheet");
                    });
                    ui.end_row();
                });
                ui.separator();
                ui.label(format!("Insert position – Sheet: {at_name}"));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut d.before, true, "Insert before");
                    ui.radio_value(&mut d.before, false, "Insert after");
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("   OK   ").clicked() {
                        ok = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
            if cancel {
                open = false;
            }
            if ok {
                self.checkpoint();
                if let Some(fname) = &d.frame_name {
                    if let Some(fdef) = self.resolve_frame_by_name(fname) {
                        if fdef.template == FrameTemplate::Utility {
                            for (k, v) in utility_attributes() {
                                self.project.attributes.entry(k.to_string()).or_insert_with(|| v.to_string());
                            }
                        }
                        std::sync::Arc::make_mut(&mut self.project.library).save_frame(fdef);
                    }
                }
                let id = self.project.add_sheet(&d.name, &d.title, if d.cover { DocType::Cover } else { DocType::Schematic });
                let mut s = self.project.sheets.pop().unwrap();
                s.hla = d.hla.clone();
                s.loc = d.loc.clone();
                s.paper = d.paper;
                s.frame_name = d.frame_name.clone();
                s.characteristic = d.characteristic.clone();
                // U23: named in the group of the sheet it goes next to: it belongs to that group
                if let Some(b) = d.at.and_then(|a| self.project.sheet(a)) {
                    if b.group_code().is_some() && s.group_code() == b.group_code() {
                        s.document = b.document.clone();
                        s.doc_kind = if b.report.is_some() { String::new() } else { b.doc_kind.clone() };
                    }
                }
                let idx = d.at.map(|a| self.project.sheet_index(a)).filter(|i| *i != usize::MAX).map(|i| if d.before { i } else { i + 1 }).unwrap_or(self.project.sheets.len());
                self.project.sheets.insert(idx.min(self.project.sheets.len()), s);
                self.project.touch();
                self.goto_sheet(id);
                self.sheet_sel = [id].into_iter().collect();
                self.log(format!("I - Sheet {} inserted", d.name));
            } else if open {
                self.new_sheet = Some(d);
            }
        }
        // ── Device Table ──
        if self.show_device_table {
            let mut open = true;
            let mut goto: Option<Id> = None;
            let mut edit: Option<(Vec<Id>, usize, String)> = None;
            let mut batch: Option<Vec<Id>> = None;
            let mut shown: Vec<Id> = vec![];
            crate::dialog::Dialog::new("Device Table").open(&mut open).default_size([760.0, 440.0]).resizable(true).show(ctx, |ui| {
                ui.label("Edit designation, assignment, location, component, article number or function directly; the drawing updates at once. A terminal strip is one row: its component and article number apply to all its terminals. Type in the first row to filter (* = any text). Tick rows to change their = / + together.");
                // The invoking tree node, not a later drawing/sheet selection (G81).
                let scope: Option<ProjectScope> = self.devtable_scope.clone();
                let scoped_ids: Option<std::collections::BTreeSet<Id>> = scope.as_ref().map(|s| s.device_ids(&self.project));
                if let Some(s) = &scope {
                    ui.horizontal(|ui| {
                        ui.label(format!("Scope: {}", s.description(&self.project)));
                        ui.label(egui::RichText::new("Partial terminal-strip cells are read-only; batch actions affect shown terminals only.").small());
                        if ui.link("Show all devices").clicked() {
                            self.devtable_scope = None;
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.label(format!("{} ticked:", self.devtable_sel.len()));
                    ui.label("=");
                    ui.add(egui::TextEdit::singleline(&mut self.devtable_batch.0).desired_width(80.0));
                    ui.label("+");
                    ui.add(egui::TextEdit::singleline(&mut self.devtable_batch.1).desired_width(80.0));
                    if ui.add_enabled(!self.devtable_sel.is_empty(), egui::Button::new("Apply to ticked rows")).clicked() {
                        batch = Some(self.devtable_sel.iter().copied().collect());
                    }
                    if ui.button("Tick all shown").clicked() {
                        batch = Some(vec![]);
                    }
                    if ui.button("Untick all").clicked() {
                        self.devtable_sel.clear();
                    }
                });
                let mut list: Vec<&Device> = self.project.devices.values().filter(|d| self.project.device_comp(d).map(|c| c.kind != CompKind::SignalRef).unwrap_or(false)).filter(|d| scoped_ids.as_ref().map(|ids| ids.contains(&d.id)).unwrap_or(true)).collect();
                list.sort_by(|a, b| natural(&self.project.designation(a)).cmp(&natural(&self.project.designation(b))));
                // rows with the text of each column, filtered and sorted like a spreadsheet; the
                // terminals of a strip make one row (the strip, of one component type)
                let matches = |pat: &str, v: &str| pat.is_empty() || crate::model::text_matches(v, pat);
                let mut rows: Vec<(Vec<Id>, [String; 6], bool)> = vec![];
                let mut strip_row: std::collections::HashMap<(String, String, String), usize> = Default::default();
                for d in list {
                    let Some(c) = self.project.device_comp(d) else { continue };
                    let is_term = c.kind == CompKind::Terminal;
                    if is_term {
                        if let Some(&i) = strip_row.get(&(d.name.clone(), d.hla.clone(), d.loc.clone())) {
                            rows[i].0.push(d.id);
                            // a strip of mixed terminal types shows them all
                            for (col, v) in [(3usize, c.name.clone()), (4, c.part_number.clone())] {
                                if !rows[i].1[col].split(", ").any(|x| x == v) {
                                    rows[i].1[col] = format!("{}, {v}", rows[i].1[col]);
                                }
                            }
                            continue;
                        }
                        strip_row.insert((d.name.clone(), d.hla.clone(), d.loc.clone()), rows.len());
                    }
                    let func = if is_term { String::new() } else { d.function.clone() };
                    rows.push((vec![d.id], [d.name.clone(), d.hla.clone(), d.loc.clone(), c.name.clone(), c.part_number.clone(), func], is_term));
                }
                rows.retain(|r| r.1.iter().zip(self.devtable_filter.iter()).all(|(v, f)| matches(f, v)));
                let (sc, desc) = self.devtable_sort;
                if sc < 6 {
                    rows.sort_by(|a, b| {
                        let o = natural(&a.1[sc]).cmp(&natural(&b.1[sc]));
                        if desc { o.reverse() } else { o }
                    });
                }
                const COLS: [f32; 8] = [26.0, 130.0, 110.0, 110.0, 150.0, 130.0, 130.0, 120.0];
                const RH: f32 = 21.0;
                // grid colours from the UI theme, so the table reads in light and dark themes
                let pal = self.palette();
                let line = pal.border;
                let (head_bg, filt_bg, row_bg, row_alt, ink) = if pal.is_dark {
                    (pal.elev, pal.sub, pal.well, pal.panel, pal.text)
                } else {
                    (Color32::from_rgb(226, 226, 226), Color32::from_rgb(250, 250, 246), Color32::WHITE, Color32::from_rgb(246, 248, 252), Color32::BLACK)
                };
                let total_w: f32 = COLS.iter().sum();
                // one row of the grid: background, gridlines; returns the cells
                let grid_row = |ui: &mut egui::Ui, fill: Color32| -> Vec<Rect> {
                    let (r, _) = ui.allocate_exact_size(vec2(total_w, RH), Sense::hover());
                    ui.painter().rect_filled(r, 0.0, fill);
                    let mut x = r.min.x;
                    let mut cells = vec![];
                    for w in COLS {
                        cells.push(Rect::from_min_size(pos2(x, r.min.y), vec2(w, RH)));
                        x += w;
                        ui.painter().line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(1.0, line));
                    }
                    ui.painter().line_segment([pos2(r.min.x, r.max.y), pos2(r.max.x, r.max.y)], Stroke::new(1.0, line));
                    ui.painter().line_segment([pos2(r.min.x, r.min.y), pos2(r.max.x, r.min.y)], Stroke::new(1.0, line));
                    ui.painter().line_segment([pos2(r.min.x, r.min.y), pos2(r.min.x, r.max.y)], Stroke::new(1.0, line));
                    cells
                };
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    // header with the sort arrow
                    let cells = grid_row(ui, head_bg);
                    for (i, h) in ["Device designation", "Assignment", "Location", "Component", "Article number", "Function", "Placement"].iter().enumerate() {
                        let r = cells[i + 1];
                        let resp = ui.interact(r, ui.make_persistent_id(("devtable_head", i)), Sense::click());
                        let arrow = if self.devtable_sort.0 == i { if self.devtable_sort.1 { "  ▼" } else { "  ▲" } } else { "" };
                        ui.painter().text(pos2(r.min.x + 5.0, r.center().y), Align2::LEFT_CENTER, format!("{h}{arrow}"), FontId::proportional(12.5), ink);
                        if resp.clicked() && i < 6 {
                            self.devtable_sort = if self.devtable_sort.0 == i { if self.devtable_sort.1 { (usize::MAX, false) } else { (i, true) } } else { (i, false) };
                        }
                    }
                    // filter row: <All>
                    let cells = grid_row(ui, filt_bg);
                    for (i, f) in self.devtable_filter.iter_mut().enumerate() {
                        ui.put(cells[i + 1].shrink2(vec2(1.0, 1.0)), egui::TextEdit::singleline(f).frame(egui::Frame::NONE).hint_text("<All>").margin(vec2(4.0, 2.0)));
                    }
                    for (n, (ids, vals, is_strip)) in rows.iter().enumerate() {
                        let id = &ids[0];
                        let whole_strip = strip_fully_in_scope(&self.project, scoped_ids.as_ref(), *id);
                        shown.extend(ids.iter().copied());
                        let cells = grid_row(ui, if n % 2 == 1 { row_alt } else { row_bg });
                        let mut on = ids.iter().all(|i| self.devtable_sel.contains(i));
                        if ui.put(cells[0], egui::Checkbox::without_text(&mut on)).changed() {
                            for i in ids {
                                if on {
                                    self.devtable_sel.insert(*i);
                                } else {
                                    self.devtable_sel.remove(i);
                                }
                            }
                        }
                        for (col, v) in vals.iter().enumerate() {
                            let cell = cells[col + 1].shrink2(vec2(1.0, 1.0));
                            // a strip's function belongs to each terminal (Device Properties)
                            if col == 5 && *is_strip {
                                ui.painter().text(pos2(cell.min.x + 4.0, cell.center().y), Align2::LEFT_CENTER, format!("({} terminals)", ids.len()), FontId::proportional(12.0), ink.gamma_multiply(0.6));
                                continue;
                            }
                            if *is_strip && !whole_strip {
                                ui.painter().text(pos2(cell.min.x + 4.0, cell.center().y), Align2::LEFT_CENTER, v, FontId::proportional(12.0), ink);
                                continue;
                            }
                            let cell_id = ui.make_persistent_id(("devtable_cell", *id, col));
                            let mut s: String = ui.data(|m| m.get_temp(cell_id)).unwrap_or_else(|| v.clone());
                            let resp = ui.put(cell, egui::TextEdit::singleline(&mut s).frame(egui::Frame::NONE).margin(vec2(4.0, 2.0)).id(cell_id));
                            if resp.has_focus() {
                                ui.data_mut(|m| m.insert_temp(cell_id, s.clone()));
                            } else if resp.lost_focus() {
                                ui.data_mut(|m| m.remove::<String>(cell_id));
                                if &s != v {
                                    edit = Some((ids.clone(), col, s));
                                }
                            } else {
                                ui.data_mut(|m| m.remove::<String>(cell_id));
                            }
                        }
                        let placed = ids.iter().find_map(|i| self.project.device_gates(*i).iter().find(|g| g.sheet.is_some()).map(|g| engine::gate_ref(&self.project, g, None))).unwrap_or_else(|| "not placed".into());
                        if ui.put(cells[7].shrink2(vec2(4.0, 1.0)), egui::Link::new(placed)).clicked() {
                            goto = ids.iter().copied().find(|i| self.project.device_gates(*i).iter().any(|g| g.sheet.is_some())).or(Some(*id));
                        }
                    }
                });
            });
            match batch {
                Some(ids) if ids.is_empty() => self.devtable_sel.extend(shown.iter().copied()),
                Some(ids) => {
                    let allowed: Option<BTreeSet<Id>> = self.devtable_scope.as_ref().map(|scope| scope.device_ids(&self.project));
                    let ids: Vec<Id> = ids.into_iter().filter(|id| allowed.as_ref().map(|scope| scope.contains(id)).unwrap_or(true)).collect();
                    if ids.is_empty() {
                        self.log("I - No ticked devices belong to this table scope");
                    } else {
                        let (h, l) = self.devtable_batch.clone();
                        self.move_devices(&ids, &h, Some(&l));
                    }
                }
                None => {}
            }
            let edit = edit.filter(|(ids, _, _)| {
                let Some(id) = ids.first().copied() else { return false };
                let is_strip = self.project.devices.get(&id).map(|d| self.project.is_terminal(d)).unwrap_or(false);
                if !is_strip {
                    return true;
                }
                let scoped_ids: Option<BTreeSet<Id>> = self.devtable_scope.as_ref().map(|scope| scope.device_ids(&self.project));
                if strip_fully_in_scope(&self.project, scoped_ids.as_ref(), id) {
                    true
                } else {
                    self.log("W - Partial terminal-strip cells are read-only; show the whole strip to edit them");
                    false
                }
            });
            if let Some((ids, col, s)) = edit {
                if !self.devtable_cp {
                    self.checkpoint();
                    self.devtable_cp = true;
                }
                let id = ids[0];
                let is_strip = self.project.devices.get(&id).map(|d| self.project.is_terminal(d)).unwrap_or(false);
                let scoped_ids: Option<BTreeSet<Id>> = self.devtable_scope.as_ref().map(|scope| scope.device_ids(&self.project));
                let whole_strip = strip_fully_in_scope(&self.project, scoped_ids.as_ref(), id);
                // A complete strip row stands for the whole strip. A partial scoped row never
                // expands to terminals hidden by that scope (G81).
                let ids = if is_strip && whole_strip { self.strip_terminals_of(id) } else { ids };
                match col {
                    0 if is_strip && whole_strip => self.rename_whole_strip(id, s.trim()),
                    0 => {
                        if let Some(d) = self.project.devices.get(&id).cloned() {
                            let s = s.trim().to_string();
                            if !s.is_empty() && s != d.name {
                                let clash = self.project.devices.values().any(|o| {
                                    o.id != id
                                        && o.name == s
                                        && o.hla == d.hla
                                        && o.loc == d.loc
                                        && self.project.device_comp(o).map(|c| c.kind == CompKind::Device).unwrap_or(false)
                                });
                                if clash {
                                    let letter = self.project.device_comp(&d).map(|c| c.letter_code.clone()).unwrap_or_else(|| "A".into());
                                    let next = self.project.next_device_name(&letter, &d.hla, &d.loc);
                                    if let Some(dm) = self.project.devices.get_mut(&id) {
                                        dm.name = next.clone();
                                    }
                                    self.log(format!("W - Designation -{s} already used there; renamed to -{next}"));
                                } else if let Some(dm) = self.project.devices.get_mut(&id) {
                                    dm.name = s;
                                }
                                self.project.touch();
                            }
                        }
                    }
                    1 | 2 => {
                        for i in &ids {
                            if let Some((hla, loc)) = self.project.devices.get(i).map(|d| (d.hla.clone(), d.loc.clone())) {
                                if col == 1 {
                                    self.project.assign_area(*i, s.trim(), &loc);
                                } else {
                                    self.project.assign_area(*i, &hla, s.trim());
                                }
                            }
                        }
                    }
                    3 | 4 => self.replace_component_in_table(&ids, s.trim(), col == 4),
                    _ => {
                        if let Some(d) = self.project.devices.get_mut(&id) {
                            d.function = s;
                        }
                        self.project.touch();
                    }
                }
            }
            if let Some(id) = goto {
                if let Some(g) = self.project.device_gates(id).into_iter().find(|g| g.sheet.is_some()).cloned() {
                    self.goto_sheet(g.sheet.unwrap());
                    self.sel = Some(Sel::Gate(g.id));
                    self.center_on = Some([g.x, g.y]);
                }
            }
            if !open {
                self.devtable_cp = false;
            }
            self.show_device_table = open;
            if !open {
                self.devtable_scope = None;
            }
        }
    }
}

impl App {
    /// Signal reference dialog: its signal, whether it follows the signal, and Connect to.
    pub(crate) fn sigref_props_ui(&mut self, ui: &mut egui::Ui, id: Id) -> bool {
        use crate::engine::{self, SigDir};
        let mut changed = false;
        let Some(dev) = self.project.devices.get(&id).cloned() else { return false };
        let dir = engine::sig_dir(&self.project, &dev);
        ui.label(egui::RichText::new(match dir {
            Some(SigDir::To) => "Signal TO: the signal continues on another page",
            _ => "Signal FROM: the signal comes from another page",
        }).strong());
        ui.add_space(4.0);
        let cands = engine::sig_connect_candidates(&self.project, id, !self.sig_show_referred);
        let mut connect: Option<Id> = None;
        egui::Grid::new("sigref").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            let d = self.project.devices.get_mut(&id).unwrap();
            ui.horizontal(|ui| {
                let mut show = !d.hide_name;
                if ui.checkbox(&mut show, "").on_hover_text("Show the signal name on the drawing").changed() {
                    d.hide_name = !show;
                    changed = true;
                }
                ui.label("Signal name:");
            });
            if ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(220.0).hint_text("(takes the signal when connected)")).changed() {
                // a typed name stays as typed
                d.sig_auto = false;
                d.sig_link = None;
                changed = true;
            }
            ui.end_row();
            ui.label("");
            let tip = match dir {
                Some(SigDir::To) => "Take the signal of the connection this reference sits on",
                _ => "Take the signal of the TO reference it is connected to",
            };
            if ui.checkbox(&mut d.sig_auto, "Follow the signal automatically").on_hover_text(tip).changed() {
                changed = true;
            }
            ui.end_row();
            ui.label("Connect to:");
            let none = match dir {
                Some(SigDir::To) if !self.sig_show_referred => "(no unconnected FROM reference)",
                _ if !self.sig_show_referred => "(no unconnected TO reference)",
                Some(SigDir::To) => "(no FROM reference)",
                _ => "(no TO reference)",
            };
            ui.add_enabled_ui(!cands.is_empty(), |ui| {
                egui::ComboBox::from_id_salt("sig_connect").width(260.0).selected_text(if cands.is_empty() { none } else { "choose…" }).show_ui(ui, |ui| {
                    for (o, label) in &cands {
                        if ui.selectable_label(false, label).clicked() {
                            connect = Some(*o);
                        }
                    }
                });
            });
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut self.sig_show_referred, "Also list references that already have a partner")
                .on_hover_text("Off: only references without a partner (E³'s \"Show only not referred references\"). Choosing a connected one moves it here.");
            ui.end_row();
            ui.label("References:");
            let g = self.project.gates.values().find(|g| g.device == id && g.sheet.is_some()).cloned();
            let refs = g.map(|g| engine::signal_ref_targets(&self.project, &g)).unwrap_or_default();
            ui.label(if refs.is_empty() { "—".to_string() } else { refs });
            ui.end_row();
        });
        if let Some(o) = connect {
            if engine::connect_sig_refs(&mut self.project, id, o) {
                let n = self.project.devices[&id].name.clone();
                self.log(format!("I - Signal references connected: {n}"));
                changed = true;
            }
        }
        changed
    }
}

/// The attribute rows of the Device Properties dialog, in a fixed order: the component's
/// attributes, then the device's own ones the user added earlier without an order (by name),
/// then those in `attr_order` (in the order they were added). Editing a value never moves a row.
pub(crate) fn device_attr_keys(d: &Device, comp: &std::collections::BTreeMap<String, String>) -> Vec<String> {
    let mut keys: Vec<String> = comp.keys().cloned().collect();
    for k in d.attributes.keys().filter(|k| !d.attr_order.contains(k)) {
        if !keys.contains(k) {
            keys.push(k.clone());
        }
    }
    for k in &d.attr_order {
        if d.attributes.contains_key(k) && !keys.contains(k) {
            keys.push(k.clone());
        }
    }
    keys
}

/// A component of `kind` named `key` (by_article: with article number `key`), from the
/// database or else the project's own library; the newest version when there are several.
pub(crate) fn find_component(lib: &crate::model::Library, own: &crate::model::Library, key: &str, by_article: bool, kind: CompKind) -> Option<(String, u32)> {
    let hit = |c: &&crate::model::ComponentDef| c.kind == kind && if by_article { c.part_number.trim().eq_ignore_ascii_case(key) } else { c.name.eq_ignore_ascii_case(key) };
    lib.components.iter().filter(hit).max_by_key(|c| c.version).or_else(|| own.components.iter().filter(hit).max_by_key(|c| c.version)).map(|c| (c.name.clone(), c.version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g81_partial_strip_scope_cannot_expand_a_device_table_edit() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let (_, terminals) = p.terminal_strips().into_iter().find(|(_, ids)| ids.len() > 1).expect("a multi-terminal strip");
        let first = terminals[0];
        let all: BTreeSet<Id> = terminals.iter().copied().collect();
        let one: BTreeSet<Id> = [first].into_iter().collect();
        assert!(strip_fully_in_scope(&p, None, first), "legacy project table keeps whole-strip editing");
        assert!(strip_fully_in_scope(&p, Some(&all), first));
        assert!(!strip_fully_in_scope(&p, Some(&one), first), "hidden siblings must not be edited");
    }
}
