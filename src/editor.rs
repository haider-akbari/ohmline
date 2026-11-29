//! Component editor: identity, attributes, pins, gates (symbol + node→pin map), master/slave.

use crate::model::*;
use eframe::egui;

#[derive(Default)]
pub struct CompEditor {
    pub open: bool,
    pub selected: Option<String>,
    pub draft: Option<ComponentDef>,
    pub class_text: String,
    pub new_attr: (String, String),
    pub filter: String,
    pub status: String,
}

pub enum EditorAction {
    None,
    Saved(String, u32),
}

impl CompEditor {
    pub fn open_for(&mut self, lib: &Library, name: Option<&str>) {
        self.open = true;
        if let Some(n) = name {
            self.load(lib, n);
        }
    }

    fn load(&mut self, lib: &Library, name: &str) {
        if let Some(c) = lib.current_component(name) {
            self.selected = Some(name.to_string());
            self.class_text = c.class_path.join(" / ");
            self.draft = Some(c.clone());
            self.status = format!("Editing {} version {}", c.name, c.version);
        }
    }

    pub fn ui(&mut self, ctx: &egui::Context, lib: &mut Library) -> EditorAction {
        let mut action = EditorAction::None;
        if !self.open {
            return action;
        }
        let mut open = self.open;
        crate::dialog::Dialog::new("Component Editor")
            .open(&mut open)
            .default_size([920.0, 640.0])
            .resizable(true)
            .show(ctx, |ui| {
                egui::Panel::left("ce_list").default_size(230.0).resizable(true).show(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Search component…"));
                    if ui.button("New empty component").clicked() {
                        self.draft = Some(ComponentDef {
                            name: "NEW-COMPONENT".into(),
                            version: 0,
                            status: VersionStatus::Current,
                            kind: CompKind::Device,
                            part_number: String::new(),
                            supplier: String::new(),
                            description: String::new(),
                            class_path: vec!["User".into()],
                            letter_code: "A".into(),
                            price: 0.0,
                            attributes: Default::default(),
                            pins: vec![PinDef { no: 1, name: "1".into() }, PinDef { no: 2, name: "2".into() }],
                            gates: vec![GateDef { no: 1, symbol: "FUSE".into(), map: vec![(1, 1), (2, 2)], slaves: vec![] }],
                        });
                        self.class_text = "User".into();
                        self.selected = None;
                        self.status = "New component – fill in the fields and save".into();
                    }
                    ui.separator();
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let f = self.filter.to_lowercase();
                        let names: Vec<(String, u32, String)> = lib
                            .current_components()
                            .filter(|c| f.is_empty() || c.name.to_lowercase().contains(&f) || c.description.to_lowercase().contains(&f))
                            .map(|c| (c.name.clone(), c.version, c.part_number.clone()))
                            .collect();
                        for (n, v, pn) in names {
                            let sel = self.selected.as_deref() == Some(n.as_str());
                            if ui.selectable_label(sel, format!("{n}  v{v}")).on_hover_text(pn).clicked() {
                                self.load(lib, &n);
                            }
                        }
                    });
                });
                egui::CentralPanel::default().show(ui, |ui| {
                    let symbol_names: Vec<String> = lib.symbols.iter().map(|s| s.name.clone()).collect();
                    let Some(d) = self.draft.as_mut() else {
                        ui.label("Select a component on the left, or create a new one.");
                        return;
                    };
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.heading("Component");
                        egui::Grid::new("ce_id").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                            ui.label("Name (code)");
                            ui.text_edit_singleline(&mut d.name);
                            ui.label("Article number");
                            ui.text_edit_singleline(&mut d.part_number);
                            ui.end_row();
                            ui.label("Supplier");
                            ui.text_edit_singleline(&mut d.supplier);
                            ui.label("Device letter code");
                            ui.text_edit_singleline(&mut d.letter_code);
                            ui.end_row();
                            ui.label("Description");
                            ui.text_edit_singleline(&mut d.description);
                            ui.label("Class (A / B)");
                            ui.text_edit_singleline(&mut self.class_text);
                            ui.end_row();
                            ui.label("Kind");
                            egui::ComboBox::from_id_salt("ce_kind").selected_text(format!("{:?}", d.kind)).show_ui(ui, |ui| {
                                ui.selectable_value(&mut d.kind, CompKind::Device, "Device");
                                ui.selectable_value(&mut d.kind, CompKind::Terminal, "Terminal");
                                ui.selectable_value(&mut d.kind, CompKind::SignalRef, "SignalRef");
                            });
                            ui.label("Unit price");
                            ui.add(egui::DragValue::new(&mut d.price).speed(0.1).range(0.0..=1.0e6));
                            ui.end_row();
                        });
                        ui.separator();
                        ui.heading("Attributes");
                        let mut remove = None;
                        egui::Grid::new("ce_attr").striped(true).num_columns(3).show(ui, |ui| {
                            let keys: Vec<String> = d.attributes.keys().cloned().collect();
                            for k in keys {
                                ui.label(&k);
                                if let Some(v) = d.attributes.get_mut(&k) {
                                    ui.text_edit_singleline(v);
                                }
                                if ui.small_button("✕").clicked() {
                                    remove = Some(k.clone());
                                }
                                ui.end_row();
                            }
                            ui.text_edit_singleline(&mut self.new_attr.0);
                            ui.text_edit_singleline(&mut self.new_attr.1);
                            if ui.button("Add").clicked() && !self.new_attr.0.trim().is_empty() {
                                d.attributes.insert(self.new_attr.0.trim().to_string(), self.new_attr.1.clone());
                                self.new_attr = Default::default();
                            }
                            ui.end_row();
                        });
                        if let Some(k) = remove {
                            d.attributes.remove(&k);
                        }
                        ui.separator();
                        ui.heading("Pins");
                        let mut remove_pin = None;
                        ui.horizontal_wrapped(|ui| {
                            for (i, p) in d.pins.iter_mut().enumerate() {
                                ui.label(format!("{}:", p.no));
                                ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(44.0));
                                if ui.small_button("✕").clicked() {
                                    remove_pin = Some(i);
                                }
                                ui.add_space(6.0);
                            }
                            if ui.button("+ pin").clicked() {
                                let no = d.pins.iter().map(|p| p.no).max().unwrap_or(0) + 1;
                                d.pins.push(PinDef { no, name: no.to_string() });
                            }
                        });
                        if let Some(i) = remove_pin {
                            let no = d.pins[i].no;
                            d.pins.remove(i);
                            for g in &mut d.gates {
                                g.map.retain(|m| m.1 != no);
                            }
                        }
                        let undrawn: Vec<String> = d.undrawn_pins().iter().map(|p| p.name.clone()).collect();
                        if !undrawn.is_empty() {
                            ui.label(egui::RichText::new(format!("Pins not drawn on any symbol: {}", undrawn.join(", "))).italics());
                        }
                        ui.separator();
                        ui.heading("Symbols (gates) and master/slave");
                        ui.label("A gate with slaves is a master: it shows where each slave is placed, and each slave shows where its master is.");
                        let gate_nos: Vec<u32> = d.gates.iter().map(|g| g.no).collect();
                        let pins: Vec<(u32, String)> = d.pins.iter().map(|p| (p.no, p.name.clone())).collect();
                        let mut remove_gate = None;
                        for gi in 0..d.gates.len() {
                            let g = &mut d.gates[gi];
                            egui::Frame::group(ui.style()).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(format!("Gate {}", g.no));
                                    egui::ComboBox::from_id_salt(("ce_sym", gi)).selected_text(&g.symbol).show_ui(ui, |ui| {
                                        for s in &symbol_names {
                                            ui.selectable_value(&mut g.symbol, s.clone(), s);
                                        }
                                    });
                                    if ui.small_button("Remove gate").clicked() {
                                        remove_gate = Some(gi);
                                    }
                                });
                                // node → pin mapping
                                if let Some(sym) = lib.symbol(&g.symbol) {
                                    ui.horizontal_wrapped(|ui| {
                                        for n in &sym.nodes {
                                            let cur = g.map.iter().find(|m| m.0 == n.no).map(|m| m.1);
                                            let txt = cur.and_then(|c| pins.iter().find(|p| p.0 == c)).map(|p| p.1.clone()).unwrap_or("—".into());
                                            ui.label(format!("node {} →", n.no));
                                            egui::ComboBox::from_id_salt(("ce_map", gi, n.no)).width(60.0).selected_text(txt).show_ui(ui, |ui| {
                                                if ui.selectable_label(cur.is_none(), "—").clicked() {
                                                    g.map.retain(|m| m.0 != n.no);
                                                }
                                                for (pno, pname) in &pins {
                                                    if ui.selectable_label(cur == Some(*pno), pname).clicked() {
                                                        g.map.retain(|m| m.0 != n.no);
                                                        g.map.push((n.no, *pno));
                                                        g.map.sort();
                                                    }
                                                }
                                            });
                                        }
                                    });
                                }
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Slaves (in order):");
                                    for other in &gate_nos {
                                        if *other == g.no {
                                            continue;
                                        }
                                        let mut on = g.slaves.contains(other);
                                        if ui.checkbox(&mut on, format!("gate {other}")).changed() {
                                            if on {
                                                g.slaves.push(*other);
                                            } else {
                                                g.slaves.retain(|s| s != other);
                                            }
                                        }
                                    }
                                    if !g.slaves.is_empty() {
                                        ui.label(egui::RichText::new("MASTER").color(egui::Color32::from_rgb(180, 40, 40)).strong());
                                    }
                                });
                            });
                        }
                        if let Some(gi) = remove_gate {
                            let no = d.gates[gi].no;
                            d.gates.remove(gi);
                            for g in &mut d.gates {
                                g.slaves.retain(|s| *s != no);
                            }
                        }
                        if ui.button("+ gate").clicked() {
                            let no = d.gates.iter().map(|g| g.no).max().unwrap_or(0) + 1;
                            d.gates.push(GateDef { no, symbol: "CONTACT_NO".into(), map: vec![], slaves: vec![] });
                        }
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button("Save to library (new version)").clicked() {
                                let mut c = d.clone();
                                c.class_path = self.class_text.split('/').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                                if c.name.trim().is_empty() {
                                    self.status = "A component needs a name".into();
                                } else {
                                    let v = lib.save_component_version(c.clone());
                                    c.version = v;
                                    self.status = format!("Saved {} as version {v}", c.name);
                                    self.selected = Some(c.name.clone());
                                    action = EditorAction::Saved(c.name.clone(), v);
                                    *d = c;
                                }
                            }
                            ui.label(&self.status);
                        });
                    });
                });
            });
        self.open = open;
        action
    }
}
