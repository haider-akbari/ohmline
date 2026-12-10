//! Device Properties (tabbed like the reference dialog), Insert New Sheet and the Device Table.

use crate::app::*;
use crate::engine;
use crate::model::*;
use eframe::egui;
use std::collections::BTreeSet;

impl App {
    /// Components the device may be switched to: same kind, and every *placed* symbol slot the
    /// device currently has on a sheet exists with a compatible symbol (or same connection-node count).
    fn compatible_components(&self, dev: &Device) -> Vec<(String, u32, String)> {
        let Some(cur) = self.project.device_comp(dev) else {
            return vec![];
        };
        let placed: Vec<(u32, String)> = self
            .project
            .device_gates(dev.id)
            .iter()
            .filter(|g| g.sheet.is_some())
            .filter_map(|g| cur.gate(g.gate_no).map(|gd| (g.gate_no, gd.symbol.clone())))
            .collect();
        let mut v: Vec<(String, u32, String)> = self
            .lib
            .current_components()
            .filter(|c| c.kind == cur.kind)
            .filter(|c| {
                placed.iter().all(|(no, sym)| {
                    let Some(ng) = c.gate(*no) else { return false };
                    if &ng.symbol == sym {
                        return true;
                    }
                    let old_cnt = self
                        .project
                        .library
                        .symbol(sym)
                        .or_else(|| self.lib.symbol(sym))
                        .map(|s| s.nodes.len());
                    let new_cnt = self
                        .lib
                        .symbol(&ng.symbol)
                        .or_else(|| self.project.library.symbol(&ng.symbol))
                        .map(|s| s.nodes.len());
                    matches!((old_cnt, new_cnt), (Some(a), Some(b)) if a == b)
                })
            })
            .map(|c| (c.name.clone(), c.version, c.part_number.clone()))
            .collect();
        v.sort();
        v
    }

    fn change_component(&mut self, dev_id: Id, name: &str, version: u32) {
        if let Some(comp) = self.lib.component(name, version).cloned() {
            let impacts = engine::preview_component_change(&self.project, &self.lib, dev_id, &comp);
            if !impacts.is_empty() {
                self.pending_pin_warn = Some(PendingPinWarning {
                    action: PendingPinAction::ChangeComponent {
                        dev_id,
                        name: name.to_string(),
                        version,
                    },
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
        let Some(comp) = self.project.library.component(name, version).cloned() else {
            return;
        };
        let have: BTreeSet<u32> = self
            .project
            .device_gates(dev_id)
            .iter()
            .map(|g| g.gate_no)
            .collect();
        for g in &comp.gates {
            if !have.contains(&g.no) {
                let gid = self.project.alloc();
                self.project.gates.insert(
                    gid,
                    GateInst {
                        id: gid,
                        device: dev_id,
                        gate_no: g.no,
                        sheet: None,
                        x: 0.0,
                        y: 0.0,
                        rot: 0,
                        text_moves: Default::default(),
                    },
                );
            }
        }
        // drop unplaced symbol slots the new component does not have
        let drop: Vec<Id> = self
            .project
            .gates
            .values()
            .filter(|g| g.device == dev_id && g.sheet.is_none() && comp.gate(g.gate_no).is_none())
            .map(|g| g.id)
            .collect();
        for g in drop {
            self.project.gates.remove(&g);
        }
        if let Some(d) = self.project.devices.get_mut(&dev_id) {
            d.component = name.to_string();
            d.comp_version = version;
        }
        self.project.touch();
        let msg = format!(
            "I - Component of {} changed to {name}",
            self.project
                .devices
                .get(&dev_id)
                .map(|d| self.project.designation(d))
                .unwrap_or_default()
        );
        self.log(msg);
    }

    pub(crate) fn device_props_ui(&mut self, ui: &mut egui::Ui, id: Id) -> bool {
        let mut changed = false;
        let Some(dev) = self.project.devices.get(&id).cloned() else {
            ui.label("The device no longer exists.");
            return false;
        };
        let Some(comp) = self.project.device_comp(&dev).cloned() else {
            return false;
        };
        crate::dialog::tabs(
            ui,
            &mut self.devprop_tab,
            &["Device", "Device II", "Signal", "Pins", "Component"],
        );
        match self.devprop_tab {
            0 => {
                let hlas: BTreeSet<String> = self
                    .project
                    .devices
                    .values()
                    .map(|d| d.hla.clone())
                    .chain(self.project.sheets.iter().map(|s| s.hla.clone()))
                    .filter(|s| !s.is_empty())
                    .collect();
                let locs: BTreeSet<String> = self
                    .project
                    .devices
                    .values()
                    .map(|d| d.loc.clone())
                    .chain(self.project.sheets.iter().map(|s| s.loc.clone()))
                    .filter(|s| !s.is_empty())
                    .collect();
                let compat = self.compatible_components(&dev);
                let opt_names: Vec<String> = self
                    .project
                    .options
                    .iter()
                    .map(|o| o.name.clone())
                    .collect();
                let signals: BTreeSet<String> = self
                    .project
                    .devices
                    .values()
                    .filter(|o| {
                        o.id != id
                            && !o.name.is_empty()
                            && self
                                .project
                                .device_comp(o)
                                .map(|c| c.kind == CompKind::SignalRef)
                                .unwrap_or(false)
                    })
                    .map(|o| o.name.clone())
                    .collect();
                let mut change_to: Option<(String, u32)> = None;
                let mut open_editor = false;
                let d = self.project.devices.get_mut(&id).unwrap();
                egui::Grid::new("devp_main")
                    .num_columns(2)
                    .spacing([10.0, 5.0])
                    .show(ui, |ui| {
                        let label = match comp.kind {
                            CompKind::SignalRef => "Signal name:",
                            CompKind::Terminal => "Terminal strip:",
                            CompKind::Device => "Device designation:",
                        };
                        // U3: the tick box in front of a field shows that part on the drawing
                        ui.horizontal(|ui| {
                            let mut show = !d.hide_name;
                            if ui
                                .checkbox(&mut show, "")
                                .on_hover_text("Show on the drawing")
                                .changed()
                            {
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
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut d.name)
                                            .desired_width(240.0),
                                    )
                                    .changed();
                                egui::ComboBox::from_id_salt("devp_sig")
                                    .width(18.0)
                                    .selected_text("")
                                    .show_ui(ui, |ui| {
                                        for v in &signals {
                                            if ui.selectable_label(&d.name == v, v).clicked() {
                                                d.name = v.clone();
                                                changed = true;
                                            }
                                        }
                                    });
                            });
                        } else {
                            changed |= ui
                                .add(egui::TextEdit::singleline(&mut d.name).desired_width(260.0))
                                .changed();
                        }
                        ui.end_row();
                        if comp.kind == CompKind::Terminal {
                            ui.label("Terminal number:");
                            let mut t = d.pin_names.values().next().cloned().unwrap_or_default();
                            if ui
                                .add(egui::TextEdit::singleline(&mut t).desired_width(260.0))
                                .changed()
                            {
                                for v in d.pin_names.values_mut() {
                                    *v = t.clone();
                                }
                                changed = true;
                            }
                            ui.end_row();
                        }
                        for (label, field, list, salt, hide) in [
                            (
                                "Higher level assignment:",
                                &mut d.hla,
                                &hlas,
                                "hla",
                                &mut d.hide_hla,
                            ),
                            ("Location:", &mut d.loc, &locs, "loc", &mut d.hide_loc),
                        ] {
                            ui.horizontal(|ui| {
                                let mut show = !*hide;
                                if ui
                                    .checkbox(&mut show, "")
                                    .on_hover_text("Show on the drawing")
                                    .changed()
                                {
                                    *hide = !show;
                                    changed = true;
                                }
                                ui.label(label);
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(field)
                                            .hint_text("<no entry>")
                                            .desired_width(240.0),
                                    )
                                    .changed();
                                egui::ComboBox::from_id_salt(("devp", salt))
                                    .width(18.0)
                                    .selected_text("")
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(field.is_empty(), "<no entry>")
                                            .clicked()
                                        {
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
                            egui::ComboBox::from_id_salt("devp_comp")
                                .width(232.0)
                                .selected_text(format!("{}  ({})", comp.name, comp.part_number))
                                .show_ui(ui, |ui| {
                                    for (n, v, pn) in &compat {
                                        if ui
                                            .selectable_label(
                                                *n == comp.name,
                                                format!("{n}  ({pn})"),
                                            )
                                            .clicked()
                                            && *n != comp.name
                                        {
                                            change_to = Some((n.clone(), *v));
                                        }
                                    }
                                });
                            if ui
                                .button("...")
                                .on_hover_text("Open the component in the component editor")
                                .clicked()
                            {
                                open_editor = true;
                            }
                        });
                        ui.end_row();
                        ui.label("Function:");
                        changed |= ui
                            .add(egui::TextEdit::singleline(&mut d.function).desired_width(260.0))
                            .changed();
                        ui.end_row();
                        // G39: option membership (options are set up in View ▸ Options...)
                        ui.label("Option:");
                        let shown = if d.option.is_empty() {
                            "<always fitted>".to_string()
                        } else {
                            d.option.clone()
                        };
                        ui.add_enabled_ui(!opt_names.is_empty(), |ui| {
                            egui::ComboBox::from_id_salt("devp_opt")
                                .width(232.0)
                                .selected_text(shown)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(d.option.is_empty(), "<always fitted>")
                                        .clicked()
                                        && !d.option.is_empty()
                                    {
                                        d.option.clear();
                                        changed = true;
                                    }
                                    for n in &opt_names {
                                        if ui.selectable_label(d.option == *n, n).clicked()
                                            && d.option != *n
                                        {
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
                let mut keys: BTreeSet<String> = comp.attributes.keys().cloned().collect();
                keys.extend(d.attributes.keys().cloned());
                egui::Grid::new("devp_attr")
                    .striped(true)
                    .num_columns(2)
                    .min_col_width(140.0)
                    .show(ui, |ui| {
                        ui.strong("Show  Name")
                            .on_hover_text("Ticked attributes are drawn on the schematic");
                        ui.strong("Entry");
                        ui.end_row();
                        for k in keys {
                            // U4: ticked attributes are drawn on the schematic
                            ui.horizontal(|ui| {
                                let mut show = d.shown_attrs.contains(&k);
                                if ui
                                    .checkbox(&mut show, "")
                                    .on_hover_text("Show on the schematic")
                                    .changed()
                                {
                                    if show {
                                        d.shown_attrs.insert(k.clone());
                                    } else {
                                        d.shown_attrs.remove(&k);
                                    }
                                    changed = true;
                                }
                                ui.label(&k);
                            });
                            let default = comp.attributes.get(&k).cloned().unwrap_or_default();
                            let mut v = d
                                .attributes
                                .get(&k)
                                .cloned()
                                .unwrap_or_else(|| default.clone());
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut v)
                                        .hint_text("<no entry>")
                                        .desired_width(240.0),
                                )
                                .changed()
                            {
                                if v == default {
                                    d.attributes.remove(&k);
                                } else {
                                    d.attributes.insert(k.clone(), v);
                                }
                                changed = true;
                            }
                            ui.end_row();
                        }
                    });
                let key_id = ui.make_persistent_id(("devp_newattr", id));
                let mut new_attr: (String, String) =
                    ui.data_mut(|m| m.get_temp(key_id).unwrap_or_default());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut new_attr.0)
                            .hint_text("new attribute")
                            .desired_width(140.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut new_attr.1)
                            .hint_text("value")
                            .desired_width(160.0),
                    );
                    if ui.button("Add").clicked() && !new_attr.0.trim().is_empty() {
                        d.attributes
                            .insert(new_attr.0.trim().to_string(), new_attr.1.clone());
                        new_attr = Default::default();
                        changed = true;
                    }
                });
                ui.data_mut(|m| m.insert_temp(key_id, new_attr));
                // the original's bottom options; "Don't purge if device is unused" works here
                // (Purge leaves such devices alone), the others aren't available yet
                ui.separator();
                let mut keep = d
                    .attributes
                    .get("Don't purge")
                    .map(|v| v == "1")
                    .unwrap_or(false);
                ui.horizontal(|ui| {
                    if ui
                        .checkbox(&mut keep, "Don't purge if device is unused")
                        .changed()
                    {
                        if keep {
                            d.attributes.insert("Don't purge".into(), "1".into());
                        } else {
                            d.attributes.remove("Don't purge");
                        }
                        changed = true;
                    }
                    ui.add_enabled(
                        false,
                        egui::Checkbox::new(&mut true.clone(), "Use structure from device"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.add_enabled(
                        false,
                        egui::Checkbox::new(&mut false.clone(), "Device is master of assembly"),
                    );
                    ui.add_enabled(false, egui::Checkbox::new(&mut false.clone(), "Sealed"));
                });
                if let Some((n, v)) = change_to {
                    self.change_component(id, &n, v);
                    if self.pending_pin_warn.is_none() {
                        changed = true;
                    }
                }
                if open_editor {
                    self.editor.open_for(&self.lib, Some(&comp.name));
                }
            }
            1 => {
                ui.label("Symbols of this device, their role and where they are placed (reference format /sheet.RowColumn).");
                egui::Grid::new("devp_gates")
                    .striped(true)
                    .num_columns(4)
                    .show(ui, |ui| {
                        ui.strong("Symbol");
                        ui.strong("Pins");
                        ui.strong("Role");
                        ui.strong("Placement");
                        ui.end_row();
                        for g in self.project.device_gates(id) {
                            let Some(gd) = comp.gate(g.gate_no) else {
                                continue;
                            };
                            ui.label(&gd.symbol);
                            ui.label(
                                gd.map
                                    .iter()
                                    .map(|m| self.project.pin_name(&dev, m.1))
                                    .collect::<Vec<_>>()
                                    .join(","),
                            );
                            ui.label(if comp.is_master(g.gate_no) {
                                "master"
                            } else if comp.master_of(g.gate_no).is_some() {
                                "slave"
                            } else {
                                "-"
                            });
                            ui.label(if g.sheet.is_some() {
                                engine::gate_ref(&self.project, g, None)
                            } else {
                                "not placed".into()
                            });
                            ui.end_row();
                        }
                    });
                // the cross-references as the named attributes the original shows (G16); they are
                // worked out from the placements, so they are read-only here
                ui.add_space(8.0);
                ui.strong("Cross-reference attributes");
                egui::Grid::new("devp_xref")
                    .striped(true)
                    .num_columns(3)
                    .show(ui, |ui| {
                        ui.strong("Symbol");
                        ui.strong("Name");
                        ui.strong("Entry");
                        ui.end_row();
                        let mut any = false;
                        for g in self.project.device_gates(id) {
                            if g.sheet.is_none() {
                                continue;
                            }
                            let Some(gd) = comp.gate(g.gate_no) else {
                                continue;
                            };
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
                            v.push((
                                self.project.pin_name(&dev, pp.pin_no),
                                self.derived.potentials[self.derived.pot_of_pin[i]]
                                    .signal
                                    .clone(),
                                self.derived.pin_connected[i],
                                pp.pin_no,
                            ));
                        }
                    }
                    v.sort_by(|a, b| natural(&a.0).cmp(&natural(&b.0)));
                    v.dedup_by(|a, b| a.3 == b.3);
                    v
                };
                if self.devprop_tab == 2 {
                    egui::Grid::new("devp_sig")
                        .striped(true)
                        .num_columns(2)
                        .show(ui, |ui| {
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
                    let dev_line =
                        format!("{}  {}", self.project.designation(&dev), comp.part_number);
                    egui::Frame::new()
                        .stroke(egui::Stroke::new(
                            1.0,
                            egui::Color32::from_rgb(170, 170, 170),
                        ))
                        .inner_margin(4.0)
                        .show(ui, |ui| {
                            ui.strong("Selected devices");
                            egui::CollapsingHeader::new(dev_line)
                                .id_salt(("devp_pintree", id))
                                .default_open(true)
                                .show(ui, |ui| {
                                    for g in self.project.device_gates(id) {
                                        let Some(gd) = comp.gate(g.gate_no) else {
                                            continue;
                                        };
                                        let placed = if g.sheet.is_some() {
                                            engine::gate_ref(&self.project, g, None)
                                        } else {
                                            "not placed".into()
                                        };
                                        egui::CollapsingHeader::new(format!(
                                            "{}    {placed}",
                                            gd.symbol
                                        ))
                                        .id_salt(("devp_pintree_g", g.id))
                                        .default_open(true)
                                        .show(ui, |ui| {
                                            egui::Grid::new(("devp_pintree_pins", g.id))
                                                .num_columns(2)
                                                .spacing([24.0, 1.0])
                                                .show(ui, |ui| {
                                                    for m in &gd.map {
                                                        ui.label(format!(
                                                            "→ {}",
                                                            self.project.pin_name(&dev, m.1)
                                                        ));
                                                        let sig = rows
                                                            .iter()
                                                            .find(|r| r.3 == m.1)
                                                            .map(|r| r.1.clone())
                                                            .unwrap_or_default();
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
                    egui::Grid::new("devp_pins")
                        .striped(true)
                        .num_columns(3)
                        .show(ui, |ui| {
                            ui.strong("Pin name");
                            ui.strong("Connected");
                            ui.strong("Component pin");
                            ui.end_row();
                            for p in &comp.pins {
                                let mut n = d
                                    .pin_names
                                    .get(&p.no)
                                    .cloned()
                                    .unwrap_or_else(|| p.name.clone());
                                if ui
                                    .add(egui::TextEdit::singleline(&mut n).desired_width(80.0))
                                    .changed()
                                {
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
            }
            _ => {
                egui::Grid::new("devp_comp")
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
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
        let cur = (self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some())
            .then_some(self.cur_sheet);
        let at = at
            .or(cur)
            .or_else(|| self.project.sheets.last().map(|s| s.id));
        let base = at.and_then(|a| self.project.sheet(a)).cloned();
        let n = self
            .project
            .sheets
            .iter()
            .filter_map(|s| s.name.parse::<u32>().ok())
            .max()
            .map(|m| m + 1)
            .unwrap_or(1);
        self.new_sheet = Some(NewSheetDraft {
            name: n.to_string(),
            title: "Circuit diagram".into(),
            hla: base.as_ref().map(|s| s.hla.clone()).unwrap_or_default(),
            loc: base.as_ref().map(|s| s.loc.clone()).unwrap_or_default(),
            paper: base.as_ref().and_then(|s| s.paper),
            frame_name: base.as_ref().and_then(|s| s.frame_name.clone()),
            characteristic: base
                .as_ref()
                .map(|s| s.characteristic.clone())
                .unwrap_or_default(),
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
            let at_name =
                d.at.and_then(|a| self.project.sheet(a))
                    .map(|s| s.name.clone())
                    .unwrap_or_default();
            let def_paper = self.project.frame.paper;
            let def_frame_name = self.project.frame.name.clone();
            let avail_frames = self.available_frame_names();
            crate::dialog::Dialog::new("Insert New Sheet")
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .show(ctx, |ui| {
                    egui::Grid::new("ns")
                        .num_columns(2)
                        .spacing([10.0, 5.0])
                        .show(ui, |ui| {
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
                            egui::ComboBox::from_id_salt("ns_frame")
                                .selected_text(fr_lbl)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut d.frame_name,
                                        None,
                                        format!("{def_frame_name} (project default)"),
                                    );
                                    for fname in &avail_frames {
                                        ui.selectable_value(
                                            &mut d.frame_name,
                                            Some(fname.clone()),
                                            fname,
                                        );
                                    }
                                });
                            ui.end_row();
                            ui.label("Format:");
                            let fmt_label = match d.paper {
                                None => format!("{} (project default)", def_paper.name()),
                                Some(p) => p.name().to_string(),
                            };
                            egui::ComboBox::from_id_salt("ns_fmt")
                                .selected_text(fmt_label)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut d.paper,
                                        None,
                                        format!("{} (project default)", def_paper.name()),
                                    );
                                    for p in Paper::ALL {
                                        ui.selectable_value(&mut d.paper, Some(p), p.name());
                                    }
                                });
                            ui.end_row();
                            ui.label("Characteristic:");
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut d.characteristic)
                                        .hint_text("<no entry>")
                                        .desired_width(130.0),
                                );
                                egui::ComboBox::from_id_salt("ns_char")
                                    .selected_text("")
                                    .width(22.0)
                                    .show_ui(ui, |ui| {
                                        for ch in [
                                            "",
                                            "Circuit diagram",
                                            "Overview",
                                            "Power",
                                            "Control",
                                            "Panel",
                                            "Terminal plan",
                                        ] {
                                            let lbl = if ch.is_empty() { "<no entry>" } else { ch };
                                            if ui
                                                .selectable_label(d.characteristic == ch, lbl)
                                                .clicked()
                                            {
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
                                self.project
                                    .attributes
                                    .entry(k.to_string())
                                    .or_insert_with(|| v.to_string());
                            }
                        }
                        self.project.library.save_frame(fdef);
                    }
                }
                let id = self.project.add_sheet(
                    &d.name,
                    &d.title,
                    if d.cover {
                        DocType::Cover
                    } else {
                        DocType::Schematic
                    },
                );
                let mut s = self.project.sheets.pop().unwrap();
                s.hla = d.hla.clone();
                s.loc = d.loc.clone();
                s.paper = d.paper;
                s.frame_name = d.frame_name.clone();
                s.characteristic = d.characteristic.clone();
                let idx =
                    d.at.map(|a| self.project.sheet_index(a))
                        .filter(|i| *i != usize::MAX)
                        .map(|i| if d.before { i } else { i + 1 })
                        .unwrap_or(self.project.sheets.len());
                self.project
                    .sheets
                    .insert(idx.min(self.project.sheets.len()), s);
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
            let mut edit: Option<(Id, usize, String)> = None;
            let mut batch: Option<Vec<Id>> = None;
            let mut shown: Vec<Id> = vec![];
            crate::dialog::Dialog::new("Device Table").open(&mut open).default_size([760.0, 440.0]).resizable(true).show(ctx, |ui| {
                ui.label("Edit designation, assignment, location or function directly; the drawing updates at once. Type in the first row to filter (* = any text). Tick rows to change their = / + together.");
                // preselected from sheets chosen in the Sheets tree
                let on_sheets: Option<Vec<Id>> = self.devtable_sheets.clone();
                if let Some(ss) = &on_sheets {
                    let names: Vec<String> = self.project.sheets.iter().filter(|s| ss.contains(&s.id)).map(|s| s.name.clone()).collect();
                    ui.horizontal(|ui| {
                        ui.label(format!("Devices on sheets {}", names.join(", ")));
                        if ui.link("Show all devices").clicked() {
                            self.devtable_sheets = None;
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
                let mut list: Vec<&Device> = self.project.devices.values().filter(|d| self.project.device_comp(d).map(|c| c.kind != CompKind::SignalRef).unwrap_or(false)).filter(|d| on_sheets.as_ref().map(|ss| self.project.device_gates(d.id).iter().any(|g| g.sheet.map(|s| ss.contains(&s)).unwrap_or(false))).unwrap_or(true)).collect();
                list.sort_by(|a, b| natural(&self.project.designation(a)).cmp(&natural(&self.project.designation(b))));
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    egui::Grid::new("devtable").striped(true).num_columns(7).spacing([6.0, 2.0]).show(ui, |ui| {
                        ui.label("");
                        for h in ["Device", "Assignment", "Location", "Component", "Function"] {
                            ui.strong(h);
                        }
                        ui.strong("Placement");
                        ui.end_row();
                        ui.label("");
                        for f in self.devtable_filter.iter_mut() {
                            ui.add_sized([110.0, 18.0], egui::TextEdit::singleline(f).hint_text("<All>"));
                        }
                        ui.label("");
                        ui.end_row();
                        let matches = |pat: &str, v: &str| {
                            if pat.is_empty() {
                                return true;
                            }
                            crate::model::text_matches(v, pat)
                        };
                        for d in list {
                            let comp = self.project.device_comp(d).map(|c| c.name.clone()).unwrap_or_default();
                            let mut name = d.name.clone();
                            let is_term = self.project.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false);
                            if is_term {
                                name = format!("{}:{}", name, d.pin_names.values().next().cloned().unwrap_or_default());
                            }
                            let vals = [name.clone(), d.hla.clone(), d.loc.clone(), comp.clone(), d.function.clone()];
                            if !vals.iter().zip(self.devtable_filter.iter()).all(|(v, f)| matches(f, v)) {
                                continue;
                            }
                            shown.push(d.id);
                            let mut on = self.devtable_sel.contains(&d.id);
                            if ui.checkbox(&mut on, "").changed() {
                                if on {
                                    self.devtable_sel.insert(d.id);
                                } else {
                                    self.devtable_sel.remove(&d.id);
                                }
                            }
                            for (col, v) in vals.iter().enumerate() {
                                if col == 3 || (col == 0 && is_term) {
                                    ui.label(v);
                                    continue;
                                }
                                let cell_id = ui.make_persistent_id(("devtable_cell", d.id, col));
                                let mut s: String = ui.data(|m| m.get_temp(cell_id)).unwrap_or_else(|| v.clone());
                                let resp = ui.add_sized([110.0, 18.0], egui::TextEdit::singleline(&mut s).id(cell_id));
                                if resp.has_focus() {
                                    ui.data_mut(|m| m.insert_temp(cell_id, s.clone()));
                                } else if resp.lost_focus() {
                                    ui.data_mut(|m| m.remove::<String>(cell_id));
                                    if &s != v {
                                        edit = Some((d.id, col, s));
                                    }
                                } else {
                                    ui.data_mut(|m| m.remove::<String>(cell_id));
                                }
                            }
                            let placed = self.project.device_gates(d.id).iter().find(|g| g.sheet.is_some()).map(|g| engine::gate_ref(&self.project, g, None)).unwrap_or_else(|| "not placed".into());
                            if ui.link(placed).clicked() {
                                goto = Some(d.id);
                            }
                            ui.end_row();
                        }
                    });
                });
            });
            match batch {
                Some(ids) if ids.is_empty() => self.devtable_sel.extend(shown.iter().copied()),
                Some(ids) => {
                    let (h, l) = self.devtable_batch.clone();
                    self.move_devices(&ids, &h, Some(&l));
                }
                None => {}
            }
            if let Some((id, col, s)) = edit {
                if !self.devtable_cp {
                    self.checkpoint();
                    self.devtable_cp = true;
                }
                match col {
                    0 => {
                        if let Some(d) = self.project.devices.get(&id).cloned() {
                            let s = s.trim().to_string();
                            if !s.is_empty() && s != d.name {
                                let clash = self.project.devices.values().any(|o| {
                                    o.id != id
                                        && o.name == s
                                        && o.hla == d.hla
                                        && o.loc == d.loc
                                        && self
                                            .project
                                            .device_comp(o)
                                            .map(|c| c.kind == CompKind::Device)
                                            .unwrap_or(false)
                                });
                                if clash {
                                    let letter = self
                                        .project
                                        .device_comp(&d)
                                        .map(|c| c.letter_code.clone())
                                        .unwrap_or_else(|| "A".into());
                                    let next =
                                        self.project.next_device_name(&letter, &d.hla, &d.loc);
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
                    1 => {
                        if let Some(loc) = self.project.devices.get(&id).map(|d| d.loc.clone()) {
                            self.project.assign_area(id, s.trim(), &loc);
                        }
                    }
                    2 => {
                        if let Some(hla) = self.project.devices.get(&id).map(|d| d.hla.clone()) {
                            self.project.assign_area(id, &hla, s.trim());
                        }
                    }
                    _ => {
                        if let Some(d) = self.project.devices.get_mut(&id) {
                            d.function = s;
                        }
                        self.project.touch();
                    }
                }
            }
            if let Some(id) = goto {
                if let Some(g) = self
                    .project
                    .device_gates(id)
                    .into_iter()
                    .find(|g| g.sheet.is_some())
                    .cloned()
                {
                    self.goto_sheet(g.sheet.unwrap());
                    self.sel = Some(Sel::Gate(g.id));
                    self.center_on = Some([g.x, g.y]);
                }
            }
            if !open {
                self.devtable_cp = false;
            }
            self.show_device_table = open;
        }
    }
}
