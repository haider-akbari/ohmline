//! Component and Symbol editor: component identity, attributes, product image (G10), pins,
//! gates (symbol + node→pin map), master/slave, plus graphical Symbol Editor (G40).

use crate::model::*;
use crate::render;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind,
};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SymTool {
    #[default]
    Select,
    Line,
    Dashed,
    Rect,
    Circle,
    Pin,
    Text,
    Origin,
}

#[derive(Default)]
pub struct CompEditor {
    pub open: bool,
    pub tab: u8,
    // Component tab
    pub selected: Option<String>,
    pub draft: Option<ComponentDef>,
    pub class_text: String,
    pub new_attr: (String, String),
    pub filter: String,
    pub status: String,
    // Symbol tab (G40)
    pub sym_selected: Option<String>,
    pub sym_draft: Option<SymbolDef>,
    pub sym_filter: String,
    pub sym_tool: SymTool,
    pub sym_start: Option<[f32; 2]>,
    pub sym_fill: bool,
    pub sym_pin_dir: PinDir,
    pub sym_text_type: Option<TextType>,
    pub sym_status: String,
}

pub enum EditorAction {
    None,
    Saved(String, u32),
}

impl CompEditor {
    pub fn open_for(&mut self, lib: &Library, name: Option<&str>) {
        self.open = true;
        self.tab = 0;
        if let Some(n) = name {
            self.load(lib, n);
        }
    }

    pub fn open_symbol(&mut self, lib: &Library, name: Option<&str>) {
        self.open = true;
        self.tab = 1;
        if let Some(n) = name {
            self.load_sym(lib, n);
        } else if self.sym_draft.is_none() {
            self.new_empty_symbol();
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

    fn load_sym(&mut self, lib: &Library, name: &str) {
        if let Some(s) = lib.symbol(name) {
            self.sym_selected = Some(name.to_string());
            self.sym_draft = Some(s.clone());
            self.sym_start = None;
            self.sym_status = format!("Editing symbol {} v{}", s.name, s.version);
        }
    }

    fn new_empty_symbol(&mut self) {
        self.sym_selected = None;
        self.sym_start = None;
        self.sym_draft = Some(SymbolDef {
            name: "NEW_SYM".into(),
            version: 1,
            class: "User".into(),
            description: "Custom symbol".into(),
            kind: SymKind::Normal,
            graphics: vec![Graphic::Rect {
                a: [-4.0, 0.0],
                b: [4.0, 12.0],
                fill: false,
            }],
            nodes: vec![
                SymNode {
                    no: 1,
                    x: 0.0,
                    y: 0.0,
                    dir: PinDir::Up,
                },
                SymNode {
                    no: 2,
                    x: 0.0,
                    y: 12.0,
                    dir: PinDir::Down,
                },
            ],
            texts: vec![
                TextSlot {
                    ttype: TextType::DeviceTag,
                    x: -5.5,
                    y: 5.0,
                    h: 2.5,
                    align: Align::Right,
                    node: None,
                    text: String::new(),
                },
                TextSlot {
                    ttype: TextType::Function,
                    x: -5.5,
                    y: 8.5,
                    h: 2.0,
                    align: Align::Right,
                    node: None,
                    text: String::new(),
                },
                TextSlot {
                    ttype: TextType::PinName,
                    x: 1.2,
                    y: 1.8,
                    h: 2.0,
                    align: Align::Left,
                    node: Some(1),
                    text: String::new(),
                },
                TextSlot {
                    ttype: TextType::PinName,
                    x: 1.2,
                    y: 10.6,
                    h: 2.0,
                    align: Align::Left,
                    node: Some(2),
                    text: String::new(),
                },
            ],
            bounds: None,
        });
        self.sym_status =
            "New symbol – draw graphics, set connection points & text slots, then save".into();
    }

    pub fn ui(&mut self, ctx: &egui::Context, lib: &mut Library) -> EditorAction {
        let mut action = EditorAction::None;
        if !self.open {
            return action;
        }
        let mut open = self.open;
        crate::dialog::Dialog::new("Library Editor – Components & Symbols")
            .open(&mut open)
            .default_size([980.0, 680.0])
            .resizable(true)
            .show(ctx, |ui| {
                crate::dialog::tabs(
                    ui,
                    &mut self.tab,
                    &["Components", "Symbols (Graphical Editor)"],
                );
                if self.tab == 0 {
                    action = self.components_ui(ui, lib);
                } else {
                    if let Some((saved_sym, v)) = self.symbols_ui(ui, lib) {
                        action = EditorAction::Saved(saved_sym, v);
                    }
                }
            });
        self.open = open;
        action
    }

    fn components_ui(&mut self, ui: &mut egui::Ui, lib: &mut Library) -> EditorAction {
        let mut action = EditorAction::None;
        egui::Panel::left("ce_list")
            .default_size(230.0)
            .resizable(true)
            .show(ui, |ui| {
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
                        pins: vec![
                            PinDef {
                                no: 1,
                                name: "1".into(),
                            },
                            PinDef {
                                no: 2,
                                name: "2".into(),
                            },
                        ],
                        gates: vec![GateDef {
                            no: 1,
                            symbol: "FUSE".into(),
                            map: vec![(1, 1), (2, 2)],
                            slaves: vec![],
                        }],
                        image_path: String::new(),
                        picture: None,
                    });
                    self.class_text = "User".into();
                    self.selected = None;
                    self.status = "New component – fill in the fields and save".into();
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let f = self.filter.to_lowercase();
                        let names: Vec<(String, u32, String)> = lib
                            .current_components()
                            .filter(|c| {
                                f.is_empty()
                                    || crate::model::text_matches(&c.name, &f)
                                    || crate::model::text_matches(&c.description, &f)
                            })
                            .map(|c| (c.name.clone(), c.version, c.part_number.clone()))
                            .collect();
                        for (n, v, pn) in names {
                            let sel = self.selected.as_deref() == Some(n.as_str());
                            if ui
                                .selectable_label(sel, format!("{n}  v{v}"))
                                .on_hover_text(pn)
                                .clicked()
                            {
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
            let mut jump_sym: Option<String> = None;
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
                ui.horizontal(|ui| {
                    ui.label("Product image (G10):");
                    if let Some(pic) = &d.picture {
                        ui.label(format!("{}×{} px", pic.width, pic.height));
                        if ui.small_button("Clear image").clicked() {
                            d.picture = None;
                            d.image_path.clear();
                        }
                    } else {
                        ui.label("none");
                    }
                    #[cfg(target_arch = "wasm32")]
                    if ui.button("Load PNG…").clicked() {
                        crate::web::pick_png(crate::web::PngTarget::ComponentPicture);
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if ui.button("Load PNG…").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("PNG image", &["png"]).pick_file() {
                            if let Ok(bytes) = std::fs::read(&path) {
                                if let Ok(dyn_im) = image::load_from_memory(&bytes) {
                                    let rgba = dyn_im.to_rgba8();
                                    let (w, h) = rgba.dimensions();
                                    d.picture = EmbeddedImage::from_rgba(w, h, rgba.as_raw());
                                    d.image_path = path.display().to_string();
                                }
                            }
                        }
                    }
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
                            if ui.small_button("Edit symbol…").clicked() {
                                jump_sym = Some(g.symbol.clone());
                            }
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
            if let Some(sn) = jump_sym {
                self.load_sym(lib, &sn);
                self.tab = 1;
            }
        });
        action
    }

    /// Graphical Symbol Editor (G40: graphics primitives, connection points with direction,
    /// text slots, origin shift, explicit bounds, save to library).
    fn symbols_ui(&mut self, ui: &mut egui::Ui, lib: &mut Library) -> Option<(String, u32)> {
        let mut saved = None;
        egui::Panel::left("se_list")
            .default_size(210.0)
            .resizable(true)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.sym_filter).hint_text("Search symbol…"),
                );
                if ui.button("New symbol").clicked() {
                    self.new_empty_symbol();
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let f = self.sym_filter.to_lowercase();
                        let list: Vec<(String, String)> = lib
                            .symbols
                            .iter()
                            .filter(|s| {
                                f.is_empty()
                                    || crate::model::text_matches(&s.name, &f)
                                    || crate::model::text_matches(&s.description, &f)
                            })
                            .map(|s| (s.name.clone(), s.description.clone()))
                            .collect();
                        for (n, desc) in list {
                            let sel = self.sym_selected.as_deref() == Some(n.as_str());
                            if ui.selectable_label(sel, &n).on_hover_text(desc).clicked() {
                                self.load_sym(lib, &n);
                            }
                        }
                    });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            let Some(sym) = self.sym_draft.as_mut() else {
                ui.label("Select a symbol on the left, or click New symbol.");
                return;
            };
            ui.horizontal_wrapped(|ui| {
                ui.label("Name:");
                ui.add(egui::TextEdit::singleline(&mut sym.name).desired_width(110.0));
                ui.label("Class:");
                ui.add(egui::TextEdit::singleline(&mut sym.class).desired_width(90.0));
                ui.label("Description:");
                ui.add(egui::TextEdit::singleline(&mut sym.description).desired_width(150.0));
                egui::ComboBox::from_id_salt("se_kind")
                    .selected_text(format!("{:?}", sym.kind))
                    .width(90.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut sym.kind, SymKind::Normal, "Normal");
                        ui.selectable_value(&mut sym.kind, SymKind::Terminal, "Terminal");
                        ui.selectable_value(&mut sym.kind, SymKind::SignalRef, "SignalRef");
                    });
                if ui.button("Save Symbol").clicked() {
                    if sym.name.trim().is_empty() {
                        self.sym_status = "Symbol needs a name".into();
                    } else {
                        let s = sym.clone();
                        let name = s.name.clone();
                        let v = lib.save_symbol(s);
                        sym.version = v;
                        self.sym_selected = Some(name.clone());
                        self.sym_status = format!("Saved symbol {name} (v{v})");
                        saved = Some((name, v));
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Tool:");
                for (t, lbl) in [
                    (SymTool::Select, "Inspect"),
                    (SymTool::Line, "Line"),
                    (SymTool::Dashed, "Dashed"),
                    (SymTool::Rect, "Rect"),
                    (SymTool::Circle, "Circle"),
                    (SymTool::Pin, "+ Pin"),
                    (SymTool::Text, "+ Text"),
                    (SymTool::Origin, "Set Origin"),
                ] {
                    if ui.selectable_label(self.sym_tool == t, lbl).clicked() {
                        self.sym_tool = t;
                        self.sym_start = None;
                    }
                }
                if matches!(self.sym_tool, SymTool::Rect | SymTool::Circle) {
                    ui.checkbox(&mut self.sym_fill, "Fill");
                }
                if self.sym_tool == SymTool::Pin {
                    egui::ComboBox::from_id_salt("se_pdir")
                        .selected_text(self.sym_pin_dir.label())
                        .width(70.0)
                        .show_ui(ui, |ui| {
                            for pd in PinDir::ALL {
                                ui.selectable_value(&mut self.sym_pin_dir, pd, pd.label());
                            }
                        });
                }
                if self.sym_tool == SymTool::Text {
                    let cur_tt = self.sym_text_type.unwrap_or(TextType::DeviceTag);
                    egui::ComboBox::from_id_salt("se_tt")
                        .selected_text(format!("{cur_tt:?}"))
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            for tt in [
                                TextType::DeviceTag,
                                TextType::Function,
                                TextType::PinName,
                                TextType::ComponentCode,
                                TextType::SignalName,
                                TextType::Fixed,
                                TextType::RefToMaster,
                                TextType::RefToSlave,
                                TextType::ContactMirror,
                            ] {
                                if ui
                                    .selectable_label(cur_tt == tt, format!("{tt:?}"))
                                    .clicked()
                                {
                                    self.sym_text_type = Some(tt);
                                }
                            }
                        });
                }
            });
            ui.separator();

            // Interactive 2D symbol canvas on the left, structured lists on the right
            ui.columns(2, |cols| {
                let (rect, resp) = cols[0].allocate_exact_size(
                    vec2(cols[0].available_width(), 340.0),
                    Sense::click_and_drag(),
                );
                let painter = cols[0].painter_at(rect);
                painter.rect_filled(rect, 2.0, Color32::WHITE);
                painter.rect_stroke(
                    rect,
                    2.0,
                    Stroke::new(1.0, Color32::from_rgb(160, 160, 160)),
                    StrokeKind::Inside,
                );

                let z = 11.0_f32; // 11 px per mm
                let center = pos2(rect.center().x, rect.center().y - 30.0);
                let to_scr =
                    |p: [f32; 2]| -> Pos2 { pos2(center.x + p[0] * z, center.y + p[1] * z) };
                let to_mm = |p: Pos2| -> [f32; 2] {
                    let snap05 = |v: f32| (v * 2.0).round() / 2.0;
                    [snap05((p.x - center.x) / z), snap05((p.y - center.y) / z)]
                };

                // Grid (2 mm step) + origin crosshair
                let mut gx = -16.0_f32;
                while gx <= 16.0 {
                    let mut gy = -12.0_f32;
                    while gy <= 20.0 {
                        let sp = to_scr([gx, gy]);
                        if rect.contains(sp) {
                            painter.rect_filled(
                                Rect::from_center_size(sp, vec2(1.5, 1.5)),
                                0.0,
                                Color32::from_rgb(205, 205, 205),
                            );
                        }
                        gy += 2.0;
                    }
                    gx += 2.0;
                }
                painter.line_segment(
                    [
                        pos2(center.x - 8.0, center.y),
                        pos2(center.x + 8.0, center.y),
                    ],
                    Stroke::new(1.0, Color32::from_rgb(220, 80, 80)),
                );
                painter.line_segment(
                    [
                        pos2(center.x, center.y - 8.0),
                        pos2(center.x, center.y + 8.0),
                    ],
                    Stroke::new(1.0, Color32::from_rgb(220, 80, 80)),
                );

                // Explicit bounds preview box
                let (blo, bhi) = sym.bbox();
                let brect = Rect::from_min_max(to_scr(blo), to_scr(bhi));
                painter.rect_stroke(
                    brect,
                    0.0,
                    Stroke::new(1.0, Color32::from_rgb(210, 225, 245)),
                    StrokeKind::Outside,
                );

                // Symbol graphics
                let mut pen = crate::app::EguiPen {
                    painter: painter.clone(),
                    origin: center,
                    z,
                    open_ends: false,
                };
                render::draw_symbol_graphics(sym, 0, [0.0, 0.0], &mut pen, render::INK);

                // Connection points + direction arrows
                for n in &sym.nodes {
                    let sp = to_scr([n.x, n.y]);
                    painter.circle_filled(sp, 3.5, Color32::from_rgb(0, 105, 220));
                    let dv = match n.dir {
                        PinDir::Up => vec2(0.0, -9.0),
                        PinDir::Down => vec2(0.0, 9.0),
                        PinDir::Left => vec2(-9.0, 0.0),
                        PinDir::Right => vec2(9.0, 0.0),
                        PinDir::Any => vec2(0.0, 0.0),
                    };
                    if dv != vec2(0.0, 0.0) {
                        painter.line_segment(
                            [sp, sp + dv],
                            Stroke::new(1.5, Color32::from_rgb(0, 105, 220)),
                        );
                    }
                    painter.text(
                        sp + vec2(5.0, -5.0),
                        Align2::LEFT_BOTTOM,
                        format!("#{}", n.no),
                        FontId::proportional(10.0),
                        Color32::from_rgb(0, 80, 180),
                    );
                }
                // Text slots
                for ts in &sym.texts {
                    let sp = to_scr([ts.x, ts.y]);
                    let lbl = if ts.text.is_empty() {
                        format!("<{:?}>", ts.ttype)
                    } else {
                        ts.text.clone()
                    };
                    painter.text(
                        sp,
                        Align2::LEFT_CENTER,
                        lbl,
                        FontId::proportional((ts.h * z * 0.45).clamp(9.0, 14.0)),
                        Color32::from_rgb(40, 130, 60),
                    );
                }

                // Rubber-band preview & click handling
                if let Some(hp) = resp.hover_pos() {
                    let cur = to_mm(hp);
                    if let Some(st) = self.sym_start {
                        let a = to_scr(st);
                        let b = to_scr(cur);
                        painter
                            .line_segment([a, b], Stroke::new(1.2, Color32::from_rgb(0, 120, 215)));
                    }
                    cols[0].label(format!(
                        "Cursor: ({:.1}, {:.1}) mm  |  {}",
                        cur[0], cur[1], self.sym_status
                    ));
                } else {
                    cols[0].label(&self.sym_status);
                }

                if resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let pt = to_mm(pos);
                        match self.sym_tool {
                            SymTool::Select => {}
                            SymTool::Line | SymTool::Dashed | SymTool::Rect | SymTool::Circle => {
                                if let Some(a) = self.sym_start.take() {
                                    let gr = match self.sym_tool {
                                        SymTool::Line => Graphic::Line { a, b: pt },
                                        SymTool::Dashed => Graphic::Dashed { a, b: pt },
                                        SymTool::Rect => Graphic::Rect {
                                            a,
                                            b: pt,
                                            fill: self.sym_fill,
                                        },
                                        _ => {
                                            let r = (((pt[0] - a[0]).powi(2)
                                                + (pt[1] - a[1]).powi(2))
                                            .sqrt())
                                            .max(0.5);
                                            Graphic::Circle {
                                                c: a,
                                                r,
                                                fill: self.sym_fill,
                                            }
                                        }
                                    };
                                    sym.graphics.push(gr);
                                } else {
                                    self.sym_start = Some(pt);
                                }
                            }
                            SymTool::Pin => {
                                let no = sym.nodes.iter().map(|n| n.no).max().unwrap_or(0) + 1;
                                sym.nodes.push(SymNode {
                                    no,
                                    x: pt[0],
                                    y: pt[1],
                                    dir: self.sym_pin_dir,
                                });
                            }
                            SymTool::Text => {
                                let ttype = self.sym_text_type.unwrap_or(TextType::DeviceTag);
                                sym.texts.push(TextSlot {
                                    ttype,
                                    x: pt[0],
                                    y: pt[1],
                                    h: 2.2,
                                    align: Align::Left,
                                    node: None,
                                    text: String::new(),
                                });
                            }
                            SymTool::Origin => {
                                shift_symbol_origin(sym, pt);
                                self.sym_tool = SymTool::Select;
                                self.sym_status = format!(
                                    "Shifted symbol origin to ({:.1}, {:.1})",
                                    pt[0], pt[1]
                                );
                            }
                        }
                    }
                }
                if resp.secondary_clicked() {
                    self.sym_start = None;
                }

                // Right column: structured tables for bounds, connection points, text slots, graphics
                egui::ScrollArea::vertical()
                    .id_salt("se_props")
                    .max_height(380.0)
                    .show(&mut cols[1], |ui| {
                        ui.strong("Bounds (optional override)");
                        let mut use_bounds = sym.bounds.is_some();
                        if ui
                            .checkbox(&mut use_bounds, "Explicit symbol bounds")
                            .changed()
                        {
                            sym.bounds = if use_bounds { Some(sym.bbox()) } else { None };
                        }
                        if let Some((lo, hi)) = sym.bounds.as_mut() {
                            ui.horizontal(|ui| {
                                ui.label("lo:");
                                ui.add(egui::DragValue::new(&mut lo[0]).speed(0.5));
                                ui.add(egui::DragValue::new(&mut lo[1]).speed(0.5));
                                ui.label("hi:");
                                ui.add(egui::DragValue::new(&mut hi[0]).speed(0.5));
                                ui.add(egui::DragValue::new(&mut hi[1]).speed(0.5));
                            });
                        }
                        ui.separator();
                        ui.strong("Connection points (pins)");
                        let mut del_node = None;
                        egui::Grid::new("se_nodes")
                            .striped(true)
                            .num_columns(5)
                            .show(ui, |ui| {
                                ui.label("#");
                                ui.label("X");
                                ui.label("Y");
                                ui.label("Dir");
                                ui.label("");
                                ui.end_row();
                                for (i, n) in sym.nodes.iter_mut().enumerate() {
                                    ui.add(egui::DragValue::new(&mut n.no).range(1..=999));
                                    ui.add(egui::DragValue::new(&mut n.x).speed(0.5));
                                    ui.add(egui::DragValue::new(&mut n.y).speed(0.5));
                                    egui::ComboBox::from_id_salt(("se_ndir", i))
                                        .selected_text(n.dir.label())
                                        .width(60.0)
                                        .show_ui(ui, |ui| {
                                            for pd in PinDir::ALL {
                                                ui.selectable_value(&mut n.dir, pd, pd.label());
                                            }
                                        });
                                    if ui.small_button("✕").clicked() {
                                        del_node = Some(i);
                                    }
                                    ui.end_row();
                                }
                            });
                        if let Some(i) = del_node {
                            sym.nodes.remove(i);
                        }
                        ui.separator();
                        ui.strong("Text slots");
                        let mut del_txt = None;
                        for (i, ts) in sym.texts.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("{:?}", ts.ttype));
                                ui.add(egui::DragValue::new(&mut ts.x).speed(0.5).prefix("x:"));
                                ui.add(egui::DragValue::new(&mut ts.y).speed(0.5).prefix("y:"));
                                ui.add(
                                    egui::DragValue::new(&mut ts.h)
                                        .speed(0.2)
                                        .range(1.0..=10.0)
                                        .prefix("h:"),
                                );
                                if ts.ttype == TextType::Fixed {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut ts.text)
                                            .desired_width(60.0),
                                    );
                                }
                                if ui.small_button("✕").clicked() {
                                    del_txt = Some(i);
                                }
                            });
                        }
                        if let Some(i) = del_txt {
                            sym.texts.remove(i);
                        }
                        ui.separator();
                        ui.strong(format!("Graphics ({})", sym.graphics.len()));
                        let mut del_gr = None;
                        for (i, gr) in sym.graphics.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let desc = match gr {
                                    Graphic::Line { a, b } => format!(
                                        "Line ({:.1},{:.1})–({:.1},{:.1})",
                                        a[0], a[1], b[0], b[1]
                                    ),
                                    Graphic::Dashed { a, b } => format!(
                                        "Dashed ({:.1},{:.1})–({:.1},{:.1})",
                                        a[0], a[1], b[0], b[1]
                                    ),
                                    Graphic::Rect { a, b, fill } => format!(
                                        "Rect ({:.1},{:.1})–({:.1},{:.1}){}",
                                        a[0],
                                        a[1],
                                        b[0],
                                        b[1],
                                        if *fill { " fill" } else { "" }
                                    ),
                                    Graphic::Circle { c, r, fill } => format!(
                                        "Circle ({:.1},{:.1}) r={:.1}{}",
                                        c[0],
                                        c[1],
                                        r,
                                        if *fill { " fill" } else { "" }
                                    ),
                                    Graphic::Poly { pts, .. } => {
                                        format!("Poly ({} pts)", pts.len())
                                    }
                                    Graphic::Label { p, text, .. } => {
                                        format!("Label '{}' @({:.1},{:.1})", text, p[0], p[1])
                                    }
                                };
                                ui.label(desc);
                                if ui.small_button("✕").clicked() {
                                    del_gr = Some(i);
                                }
                            });
                        }
                        if let Some(i) = del_gr {
                            sym.graphics.remove(i);
                        }
                    });
            });
        });
        saved
    }
}

/// Shift all coordinates of a symbol so `new_origin` becomes `(0, 0)` (G40).
pub fn shift_symbol_origin(sym: &mut SymbolDef, new_origin: [f32; 2]) {
    let [dx, dy] = new_origin;
    if dx.abs() < 1e-5 && dy.abs() < 1e-5 {
        return;
    }
    for gr in &mut sym.graphics {
        match gr {
            Graphic::Line { a, b } | Graphic::Dashed { a, b } | Graphic::Rect { a, b, .. } => {
                a[0] -= dx;
                a[1] -= dy;
                b[0] -= dx;
                b[1] -= dy;
            }
            Graphic::Circle { c, .. } => {
                c[0] -= dx;
                c[1] -= dy;
            }
            Graphic::Poly { pts, .. } => {
                for p in pts {
                    p[0] -= dx;
                    p[1] -= dy;
                }
            }
            Graphic::Label { p, .. } => {
                p[0] -= dx;
                p[1] -= dy;
            }
        }
    }
    for n in &mut sym.nodes {
        n.x -= dx;
        n.y -= dy;
    }
    for t in &mut sym.texts {
        t.x -= dx;
        t.y -= dy;
    }
    if let Some((lo, hi)) = sym.bounds.as_mut() {
        lo[0] -= dx;
        lo[1] -= dy;
        hi[0] -= dx;
        hi[1] -= dy;
    }
}
