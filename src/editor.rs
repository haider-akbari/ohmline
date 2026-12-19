//! Component and Symbol Builder / Editor: wraps the graphical Component Builder workspace
//! (`src/compedit.rs`) and an upgraded graphical Symbol Editor (pan/zoom, select/move/delete,
//! `SlavePin`/`Hla`/`Location` slots, and Master Slave-Graphic Stamping).

pub use crate::compedit::EditorAction;
use crate::compedit::{
    all_symbol_names_and_meta, auto_layout_gates, find_component, find_symbol,
    remap_master_text_slots_after_delete, stamp_slave_into_master, BuilderMode, CompBuilderState,
    StampRefSide,
};
use crate::model::*;
use crate::render;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymItemSel {
    Graphic(usize),
    Node(usize),
    Text(usize),
}

#[derive(Clone, Debug)]
pub struct SymDrag {
    pub item: SymItemSel,
    pub start_mm: [f32; 2],
    pub orig: SymbolDef,
    pub undo_pushed: bool,
}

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
    pub builder: CompBuilderState,
    /// The guided new-component wizard. `Some` temporarily replaces the builder workspace.
    pub creation: Option<crate::compedit::ComponentWizardState>,
    // Symbol tab (G40 + Master Stamping)
    pub sym_selected: Option<String>,
    pub sym_draft: Option<SymbolDef>,
    pub sym_filter: String,
    pub sym_tool: SymTool,
    pub sym_start: Option<[f32; 2]>,
    pub sym_fill: bool,
    pub sym_pin_dir: PinDir,
    pub sym_text_type: Option<TextType>,
    pub sym_status: String,
    pub sym_zoom: f32,
    pub sym_pan: Vec2,
    pub sym_need_fit: bool,
    pub sym_grid_mm: f32,
    pub sym_sel: Option<SymItemSel>,
    pub sym_drag: Option<SymDrag>,
    pub sym_undo: Vec<SymbolDef>,
    pub sym_redo: Vec<SymbolDef>,
    /// The component draft beside each symbol undo / redo step: stamping slaves and deleting
    /// text slots change the master's links too, and undo puts both back.
    pub sym_undo_comp: Vec<Option<ComponentDef>>,
    pub sym_redo_comp: Vec<Option<ComponentDef>>,
    pub sym_right_tab: u8,
}

impl Default for CompEditor {
    fn default() -> Self {
        Self {
            open: false,
            tab: 0,
            selected: None,
            draft: None,
            class_text: String::new(),
            new_attr: Default::default(),
            filter: String::new(),
            status: String::new(),
            builder: CompBuilderState::default(),
            creation: None,
            sym_selected: None,
            sym_draft: None,
            sym_filter: String::new(),
            sym_tool: SymTool::Select,
            sym_start: None,
            sym_fill: false,
            sym_pin_dir: PinDir::Any,
            sym_text_type: None,
            sym_status: String::new(),
            sym_zoom: 11.0,
            sym_pan: Vec2::ZERO,
            sym_need_fit: true,
            sym_grid_mm: 2.0,
            sym_sel: None,
            sym_drag: None,
            sym_undo: vec![],
            sym_redo: vec![],
            sym_undo_comp: vec![],
            sym_redo_comp: vec![],
            sym_right_tab: 0,
        }
    }
}

impl CompEditor {
    pub fn open_for_with_fallback(&mut self, lib: &Library, proj_lib: &Library, name: Option<&str>) {
        self.open = true;
        self.creation = None;
        self.tab = 0;
        self.builder.mode = BuilderMode::Assemble;
        if let Some(n) = name {
            self.load_with_fallback(lib, proj_lib, n);
        } else if let Some(d) = &mut self.draft {
            auto_layout_gates(d, |s| find_symbol(lib, proj_lib, self.sym_draft.as_ref(), s));
            self.builder.need_fit = true;
        } else if let Some(first) = lib.current_components().find(|c| !c.is_symbolic()).or_else(|| proj_lib.current_components().find(|c| !c.is_symbolic())) {
            self.load_with_fallback(lib, proj_lib, &first.name);
        }
    }

    pub fn open_symbol_with_fallback(&mut self, lib: &Library, proj_lib: &Library, name: Option<&str>) {
        self.open = true;
        self.tab = 1;
        self.builder.mode = BuilderMode::SymbolEditor;
        self.builder.return_to_comp = None;
        self.builder.stamp_arm = false;
        if let Some(n) = name {
            self.load_sym_with_fallback(lib, proj_lib, n);
        } else if self.sym_draft.is_none() {
            self.new_empty_symbol();
        }
    }

    pub fn load_with_fallback(&mut self, lib: &Library, proj_lib: &Library, name: &str) {
        if let Some(c) = find_component(lib, proj_lib, name) {
            let mut comp = c.clone();
            auto_layout_gates(&mut comp, |s| find_symbol(lib, proj_lib, None, s));
            self.selected = Some(name.to_string());
            self.class_text = comp.class_path.join(" / ");
            self.builder.reset_for_component(&comp);
            self.status = format!("Editing {} version {}", comp.name, comp.version);
            self.builder.status = self.status.clone();
            self.draft = Some(comp);
        }
    }

    pub fn load_sym_with_fallback(&mut self, lib: &Library, proj_lib: &Library, name: &str) {
        if let Some(s) = find_symbol(lib, proj_lib, None, name) {
            self.sym_selected = Some(name.to_string());
            self.sym_draft = Some(s.clone());
            self.sym_start = None;
            self.sym_sel = None;
            self.sym_drag = None;
            self.sym_undo.clear();
            self.sym_redo.clear();
            self.sym_undo_comp.clear();
            self.sym_redo_comp.clear();
            self.sym_need_fit = true;
            self.sym_status = format!("Editing symbol {} v{}", s.name, s.version);
        }
    }

    pub fn new_empty_symbol(&mut self) {
        self.sym_selected = None;
        self.sym_start = None;
        self.sym_sel = None;
        self.sym_drag = None;
        self.sym_undo.clear();
        self.sym_redo.clear();
        self.sym_undo_comp.clear();
        self.sym_redo_comp.clear();
        self.sym_need_fit = true;
        self.sym_draft = Some(SymbolDef {
            name: "NEW_SYM".into(),
            version: 1,
            class: "User".into(),
            description: "Custom symbol".into(),
            kind: SymKind::Normal,
            graphics: vec![Graphic::Rect { a: [-4.0, 0.0], b: [4.0, 12.0], fill: false }],
            nodes: vec![
                SymNode { no: 1, x: 0.0, y: 0.0, dir: PinDir::Up },
                SymNode { no: 2, x: 0.0, y: 12.0, dir: PinDir::Down },
            ],
            texts: vec![
                TextSlot { ttype: TextType::DeviceTag, x: -5.5, y: 5.0, h: 2.5, align: Align::Right, node: None, text: String::new(), vertical: false },
                TextSlot { ttype: TextType::Function, x: -5.5, y: 8.5, h: 2.0, align: Align::Right, node: None, text: String::new(), vertical: false },
                TextSlot { ttype: TextType::PinName, x: 1.2, y: 1.8, h: 2.0, align: Align::Left, node: Some(1), text: String::new(), vertical: false },
                TextSlot { ttype: TextType::PinName, x: 1.2, y: 10.6, h: 2.0, align: Align::Left, node: Some(2), text: String::new(), vertical: false },
            ],
            bounds: None,
        });
        self.sym_status = "New symbol – draw graphics, set connection points & text slots, then save".into();
    }

    pub fn push_sym_undo(&mut self, sym: &SymbolDef) {
        let comp = self.draft.clone();
        self.push_sym_undo_with(sym, comp);
    }

    /// An undo step of the symbol and of the component draft as it is before the change.
    pub fn push_sym_undo_with(&mut self, sym: &SymbolDef, comp: Option<ComponentDef>) {
        self.sym_undo.push(sym.clone());
        self.sym_undo_comp.push(comp);
        if self.sym_undo.len() > 60 {
            self.sym_undo.remove(0);
            self.sym_undo_comp.remove(0);
        }
        self.sym_redo.clear();
        self.sym_redo_comp.clear();
    }

    pub fn ui(&mut self, ctx: &egui::Context, lib: &mut Library, proj_lib: &Library) -> EditorAction {
        let mut action = EditorAction::None;
        if !self.open {
            return action;
        }
        let mut open = self.open;
        crate::dialog::Dialog::new("Component & Symbol Builder")
            .open(&mut open)
            .default_size([1240.0, 780.0])
            .resizable(true)
            .show(ctx, |ui| {
                action = self.builder_ui(ui, lib, proj_lib);
            });
        self.open = open;
        action
    }

    /// Graphical Symbol Editor (G40 + Master Stamping): zoom/pan, select/move/delete,
    /// `SlavePin`/`Hla`/`Location` slots, origin shift, explicit bounds, and slave graphic stamping.
    pub(crate) fn symbols_ui_with_fallback(&mut self, ui: &mut egui::Ui, lib: &mut Library, proj_lib: &Library) -> Option<(String, u32)> {
        let mut saved = None;
        let sym_entries = all_symbol_names_and_meta(lib, proj_lib);

        egui::Panel::left("se_list").default_size(210.0).min_size(170.0).resizable(true).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.sym_filter).hint_text("Search symbol…"));
            if ui.button("+ New symbol").clicked() {
                self.new_empty_symbol();
            }
            ui.separator();
            egui::ScrollArea::vertical().id_salt("se_list_scroll").auto_shrink([false, false]).show(ui, |ui| {
                let f = self.sym_filter.to_lowercase();
                for (n, _cls, desc) in &sym_entries {
                    if !f.is_empty() && !text_matches(n, &f) && !text_matches(desc, &f) {
                        continue;
                    }
                    let sel = self.sym_selected.as_deref() == Some(n.as_str());
                    if ui.selectable_label(sel, n).on_hover_text(desc).clicked() {
                        self.load_sym_with_fallback(lib, proj_lib, n);
                    }
                }
            });
        });

        let Some(mut sym) = self.sym_draft.take() else {
            ui.centered_and_justified(|ui| ui.label("Select a symbol on the left, or click + New symbol."));
            return saved;
        };

        // Determine if an active component Master uses this symbol (enables Stamp Slaves workflow)
        let master_gate_no = self.builder.return_to_comp
            .filter(|gn| self.draft.as_ref().map(|d| d.is_master(*gn) && d.gate(*gn).map(|g| g.symbol == sym.name).unwrap_or(false)).unwrap_or(false))
            .or_else(|| self.draft.as_ref().and_then(|d| d.gates.iter().find(|g| d.is_master(g.no) && g.symbol == sym.name).map(|g| g.no)));

        if master_gate_no.is_some() && self.builder.stamp_slave_gate.is_none() {
            self.builder.stamp_slave_gate = self.draft.as_ref().and_then(|d| d.gates.iter().find(|g| !d.is_master(g.no) && !g.map.is_empty()).map(|g| g.no));
        }

        // Top Identity & Tool Row inside Symbol Editor
        ui.horizontal_wrapped(|ui| {
            ui.label("Name:");
            ui.add(egui::TextEdit::singleline(&mut sym.name).desired_width(135.0));
            ui.label("Class:");
            ui.add(egui::TextEdit::singleline(&mut sym.class).desired_width(90.0));
            ui.label("Desc:");
            ui.add(egui::TextEdit::singleline(&mut sym.description).desired_width(145.0));
            egui::ComboBox::from_id_salt("se_kind").selected_text(format!("{:?}", sym.kind)).width(85.0).show_ui(ui, |ui| {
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
            ui.separator();
            if ui.add_enabled(!self.sym_undo.is_empty(), egui::Button::new("Undo")).clicked() {
                if let Some(prev) = self.sym_undo.pop() {
                    self.sym_redo.push(sym.clone());
                    self.sym_redo_comp.push(self.draft.clone());
                    if let Some(Some(c)) = self.sym_undo_comp.pop() {
                        self.draft = Some(c);
                    }
                    sym = prev;
                    self.sym_sel = None;
                }
            }
            if ui.add_enabled(!self.sym_redo.is_empty(), egui::Button::new("Redo")).clicked() {
                if let Some(next) = self.sym_redo.pop() {
                    self.sym_undo.push(sym.clone());
                    self.sym_undo_comp.push(self.draft.clone());
                    if let Some(Some(c)) = self.sym_redo_comp.pop() {
                        self.draft = Some(c);
                    }
                    sym = next;
                    self.sym_sel = None;
                }
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.label("Tool:");
            for (t, lbl) in [
                (SymTool::Select, "Select / Move"),
                (SymTool::Line, "Line"),
                (SymTool::Dashed, "Dashed"),
                (SymTool::Rect, "Rect"),
                (SymTool::Circle, "Circle"),
                (SymTool::Pin, "+ Pin"),
                (SymTool::Text, "+ Text"),
                (SymTool::Origin, "Set Origin"),
            ] {
                if ui.selectable_label(!self.builder.stamp_arm && self.sym_tool == t, lbl).clicked() {
                    self.sym_tool = t;
                    self.sym_start = None;
                    self.builder.stamp_arm = false;
                }
            }
            if matches!(self.sym_tool, SymTool::Rect | SymTool::Circle) {
                ui.checkbox(&mut self.sym_fill, "Fill");
            }
            if self.sym_tool == SymTool::Pin {
                egui::ComboBox::from_id_salt("se_pdir").selected_text(self.sym_pin_dir.label()).width(68.0).show_ui(ui, |ui| {
                    for pd in PinDir::ALL {
                        ui.selectable_value(&mut self.sym_pin_dir, pd, pd.label());
                    }
                });
            }
            if self.sym_tool == SymTool::Text {
                let cur_tt = self.sym_text_type.unwrap_or(TextType::DeviceTag);
                egui::ComboBox::from_id_salt("se_tt").selected_text(format!("{cur_tt:?}")).width(112.0).show_ui(ui, |ui| {
                    for tt in [
                        TextType::DeviceTag,
                        TextType::Function,
                        TextType::PinName,
                        TextType::ComponentCode,
                        TextType::SignalName,
                        TextType::Fixed,
                        TextType::RefToMaster,
                        TextType::RefToSlave,
                        TextType::SlavePin,
                        TextType::ContactMirror,
                        TextType::Hla,
                        TextType::Location,
                    ] {
                        if ui.selectable_label(cur_tt == tt, format!("{tt:?}")).clicked() {
                            self.sym_text_type = Some(tt);
                        }
                    }
                });
            }
            ui.separator();
            ui.label("Grid:");
            egui::ComboBox::from_id_salt("se_grid").width(58.0).selected_text(format!("{:.1}mm", self.sym_grid_mm)).show_ui(ui, |ui| {
                for g in [0.5_f32, 1.0, 2.0, 4.0] {
                    ui.selectable_value(&mut self.sym_grid_mm, g, format!("{g:.1} mm"));
                }
            });
            if ui.button("Fit").clicked() {
                self.sym_need_fit = true;
            }
        });
        ui.separator();

        // Right Inspector + Master Stamping Panel
        let mut del_slot_idx: Option<usize> = None;
        egui::Panel::right("se_props_panel").default_size(330.0).min_size(270.0).resizable(true).show(ui, |ui| {
            if master_gate_no.is_some() {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.sym_right_tab, 0, "Stamp Slaves");
                    ui.selectable_value(&mut self.sym_right_tab, 1, "Symbol Properties");
                });
                ui.separator();
            } else {
                self.sym_right_tab = 1;
            }

            egui::ScrollArea::vertical().id_salt("se_props_scroll").auto_shrink([false, false]).show(ui, |ui| {
                if self.sym_right_tab == 0 {
                    if let (Some(mno), Some(mut comp)) = (master_gate_no, self.draft.take()) {
                        self.draw_stamp_slaves_sidebar(ui, &mut sym, &mut comp, mno, lib, proj_lib);
                        self.draft = Some(comp);
                    }
                } else {
                    self.draw_symbol_props_sidebar(ui, &mut sym, &mut del_slot_idx);
                }
            });
        });

        if let Some(slot_i) = del_slot_idx {
            if let Some(comp) = self.draft.as_mut() {
                remap_master_text_slots_after_delete(comp, &sym.name, slot_i as u32);
            }
        }

        // Interactive 2D Symbol Canvas in CentralPanel
        egui::CentralPanel::default().show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let rect = Rect::from_min_size(rect.min, vec2(rect.width().max(200.0), rect.height().max(220.0)));
            let resp = ui.allocate_rect(rect, Sense::click_and_drag());
            let painter = ui.painter_at(rect);

            let (blo, bhi) = sym.bbox();
            if self.sym_need_fit && rect.width() > 40.0 && rect.height() > 40.0 {
                let sw = (bhi[0] - blo[0]).max(16.0);
                let sh = (bhi[1] - blo[1]).max(16.0);
                self.sym_zoom = ((rect.width() * 0.72) / sw).min((rect.height() * 0.72) / sh).clamp(4.0, 22.0);
                let cx = (blo[0] + bhi[0]) * 0.5;
                let cy = (blo[1] + bhi[1]) * 0.5;
                self.sym_pan = vec2(-cx * self.sym_zoom, -cy * self.sym_zoom);
                self.sym_need_fit = false;
            }

            if resp.hovered() {
                let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
                if scroll.abs() > 0.1 {
                    let hp = ui.ctx().input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
                    let old_z = self.sym_zoom;
                    let origin_before = rect.center() + self.sym_pan;
                    let world_mm = [(hp.x - origin_before.x) / old_z, (hp.y - origin_before.y) / old_z];
                    let new_z = (old_z * (1.0 + scroll * 0.0022)).clamp(3.0, 36.0);
                    self.sym_zoom = new_z;
                    let new_origin = pos2(hp.x - world_mm[0] * new_z, hp.y - world_mm[1] * new_z);
                    self.sym_pan = new_origin - rect.center();
                }
            }
            if resp.dragged_by(egui::PointerButton::Middle) || (resp.dragged_by(egui::PointerButton::Secondary) && self.sym_drag.is_none()) {
                self.sym_pan += resp.drag_delta();
            }

            let z = self.sym_zoom;
            let origin = rect.center() + self.sym_pan;
            let to_scr = |p: [f32; 2]| pos2(origin.x + p[0] * z, origin.y + p[1] * z);
            let snap_step = (self.sym_grid_mm * 0.5).clamp(0.5, 2.0);
            let snap_pt = |v: f32| (v / snap_step).round() * snap_step;
            let to_mm = |p: Pos2| [snap_pt((p.x - origin.x) / z), snap_pt((p.y - origin.y) / z)];

            painter.rect_filled(rect, 2.0, Color32::WHITE);
            painter.rect_stroke(rect, 2.0, Stroke::new(1.0, Color32::from_rgb(160, 160, 160)), StrokeKind::Inside);

            // Dynamic Grid + Origin crosshair
            let tl = to_mm(rect.min);
            let br = to_mm(rect.max);
            let step = self.sym_grid_mm.max(0.5);
            let gx0 = (tl[0] / step).floor() as i32;
            let gx1 = (br[0] / step).ceil() as i32;
            let gy0 = (tl[1] / step).floor() as i32;
            let gy1 = (br[1] / step).ceil() as i32;
            if (gx1 - gx0) * (gy1 - gy0) <= 6000 {
                for gx in gx0..=gx1 {
                    for gy in gy0..=gy1 {
                        let sp = to_scr([gx as f32 * step, gy as f32 * step]);
                        painter.rect_filled(Rect::from_center_size(sp, vec2(1.4, 1.4)), 0.0, Color32::from_rgb(205, 205, 205));
                    }
                }
            }
            painter.line_segment([origin - vec2(9.0, 0.0), origin + vec2(9.0, 0.0)], Stroke::new(1.0, Color32::from_rgb(220, 80, 80)));
            painter.line_segment([origin - vec2(0.0, 9.0), origin + vec2(0.0, 9.0)], Stroke::new(1.0, Color32::from_rgb(220, 80, 80)));

            // Explicit bounds preview box
            let brect = Rect::from_min_max(to_scr(blo), to_scr(bhi));
            painter.rect_stroke(brect, 0.0, Stroke::new(1.0, Color32::from_rgb(210, 225, 245)), StrokeKind::Outside);

            // Symbol graphics
            let mut pen = crate::app::EguiPen { painter: painter.clone(), origin, z, open_ends: false };
            render::draw_symbol_graphics(&sym, 0, [0.0, 0.0], &mut pen, render::INK);

            // Selected Graphic highlight
            if let Some(SymItemSel::Graphic(gi)) = self.sym_sel {
                if let Some(gr) = sym.graphics.get(gi) {
                    let (glo, ghi) = graphic_bbox(gr);
                    let r = Rect::from_min_max(to_scr(glo), to_scr(ghi)).expand(4.0);
                    painter.rect_stroke(r, 2.0, Stroke::new(1.5, Color32::from_rgb(0, 120, 220)), StrokeKind::Outside);
                }
            }

            // Connection points + direction arrows
            for (ni, n) in sym.nodes.iter().enumerate() {
                let sp = to_scr([n.x, n.y]);
                let is_sel = self.sym_sel == Some(SymItemSel::Node(ni));
                painter.circle_filled(sp, if is_sel { 5.0 } else { 3.5 }, if is_sel { Color32::from_rgb(220, 90, 0) } else { Color32::from_rgb(0, 105, 220) });
                let dv = match n.dir {
                    PinDir::Up => vec2(0.0, -9.0),
                    PinDir::Down => vec2(0.0, 9.0),
                    PinDir::Left => vec2(-9.0, 0.0),
                    PinDir::Right => vec2(9.0, 0.0),
                    PinDir::Any => vec2(0.0, 0.0),
                };
                if dv != vec2(0.0, 0.0) {
                    painter.line_segment([sp, sp + dv], Stroke::new(1.5, Color32::from_rgb(0, 105, 220)));
                }
                painter.text(sp + vec2(5.0, -5.0), Align2::LEFT_BOTTOM, format!("#{}", n.no), FontId::proportional(10.0), Color32::from_rgb(0, 80, 180));
            }

            // Text slots
            for (ti, ts) in sym.texts.iter().enumerate() {
                let sp = to_scr([ts.x, ts.y]);
                let is_sel = self.sym_sel == Some(SymItemSel::Text(ti));
                let col = match ts.ttype {
                    TextType::RefToSlave | TextType::RefToMaster => Color32::from_rgb(0, 75, 190),
                    TextType::SlavePin => Color32::from_rgb(175, 85, 0),
                    _ => Color32::from_rgb(30, 130, 55),
                };
                let lbl = if ts.text.is_empty() {
                    match ts.ttype {
                        TextType::RefToSlave => format!("Ref#{ti}"),
                        TextType::SlavePin => format!("Pin#{ti}"),
                        _ => format!("<{:?}>", ts.ttype),
                    }
                } else {
                    ts.text.clone()
                };
                if is_sel {
                    let sr = Rect::from_center_size(sp, vec2(46.0, 14.0));
                    painter.rect_stroke(sr, 2.0, Stroke::new(1.5, Color32::from_rgb(220, 90, 0)), StrokeKind::Outside);
                }
                painter.text(sp, Align2::LEFT_CENTER, lbl, FontId::proportional((ts.h * z * 0.48).clamp(8.5, 13.5)), col);
            }

            // Cursor preview (rubber-band or Stamp ghost)
            if let Some(hp) = resp.hover_pos() {
                let cur = to_mm(hp);
                if self.builder.stamp_arm {
                    let sp = to_scr(cur);
                    let gr = Rect::from_center_size(sp, vec2(12.0 * z * self.builder.stamp_scale, 18.0 * z * self.builder.stamp_scale));
                    painter.rect_stroke(gr, 2.0, Stroke::new(1.5, Color32::from_rgb(185, 45, 45)), StrokeKind::Outside);
                    painter.text(gr.center(), Align2::CENTER_CENTER, "Stamp", FontId::proportional(9.5), Color32::from_rgb(185, 45, 45));
                } else if let Some(st) = self.sym_start {
                    painter.line_segment([to_scr(st), to_scr(cur)], Stroke::new(1.2, Color32::from_rgb(0, 120, 215)));
                }
                painter.text(pos2(rect.min.x + 8.0, rect.max.y - 8.0), Align2::LEFT_BOTTOM, format!("({:.1}, {:.1}) mm | {}", cur[0], cur[1], self.sym_status), FontId::proportional(10.5), Color32::from_rgb(70, 75, 85));
            }

            // Canvas Click / Stamp / Draw / Drag
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let pt = to_mm(pos);
                    if self.builder.stamp_arm {
                        if let (Some(mno), Some(sno), Some(mut comp)) = (master_gate_no, self.builder.stamp_slave_gate, self.draft.take()) {
                            let sname_opt = comp.gate(sno).map(|g| g.symbol.clone());
                            if let Some(slave_sym) = sname_opt.and_then(|sn| find_symbol(lib, proj_lib, None, &sn)).cloned() {
                                // L8: a refused stamp leaves undo and redo as they were
                                let kept = (self.sym_redo.clone(), self.sym_redo_comp.clone(), self.builder.redo_stack.clone());
                                self.push_sym_undo_with(&sym, Some(comp.clone()));
                                self.builder.push_undo(&comp);
                                match stamp_slave_into_master(&mut sym, &mut comp, mno, sno, &slave_sym, pt, self.builder.stamp_scale, self.builder.stamp_ref_side) {
                                    Ok((rs, sps)) => {
                                        self.sym_status = format!("Stamped Gate {sno} onto Master (RefToSlave #{rs}, {} SlavePin slots)", sps.len());
                                        // Advance stamp_slave_gate to next unlinked slave if available
                                        let next_unlinked = comp.gates.iter().find(|g| g.no != mno && !comp.is_master(g.no) && !comp.gate(mno).map(|m| m.ref_slots.values().any(|&v| v == g.no)).unwrap_or(false)).map(|g| g.no);
                                        if let Some(nx) = next_unlinked {
                                            self.builder.stamp_slave_gate = Some(nx);
                                        } else {
                                            self.builder.stamp_arm = false;
                                        }
                                    }
                                    Err(e) => {
                                        self.sym_status = e;
                                        self.sym_undo.pop();
                                        self.sym_undo_comp.pop();
                                        self.builder.undo_stack.pop();
                                        (self.sym_redo, self.sym_redo_comp, self.builder.redo_stack) = kept;
                                    }
                                }
                            }
                            self.draft = Some(comp);
                        }
                    } else {
                        match self.sym_tool {
                            SymTool::Select => {
                                self.sym_sel = hit_test_symbol(&sym, pt, (10.0 / z).max(1.2));
                            }
                            SymTool::Line | SymTool::Dashed | SymTool::Rect | SymTool::Circle => {
                                if let Some(a) = self.sym_start.take() {
                                    self.push_sym_undo(&sym);
                                    let gr = match self.sym_tool {
                                        SymTool::Line => Graphic::Line { a, b: pt },
                                        SymTool::Dashed => Graphic::Dashed { a, b: pt },
                                        SymTool::Rect => Graphic::Rect { a, b: pt, fill: self.sym_fill },
                                        _ => {
                                            let r = (((pt[0] - a[0]).powi(2) + (pt[1] - a[1]).powi(2)).sqrt()).max(0.5);
                                            Graphic::Circle { c: a, r, fill: self.sym_fill }
                                        }
                                    };
                                    sym.graphics.push(gr);
                                    self.sym_sel = Some(SymItemSel::Graphic(sym.graphics.len() - 1));
                                } else {
                                    self.sym_start = Some(pt);
                                }
                            }
                            SymTool::Pin => {
                                self.push_sym_undo(&sym);
                                let no = sym.nodes.iter().map(|n| n.no).max().unwrap_or(0) + 1;
                                sym.nodes.push(SymNode { no, x: pt[0], y: pt[1], dir: self.sym_pin_dir });
                                self.sym_sel = Some(SymItemSel::Node(sym.nodes.len() - 1));
                            }
                            SymTool::Text => {
                                self.push_sym_undo(&sym);
                                let ttype = self.sym_text_type.unwrap_or(TextType::DeviceTag);
                                // a pin name belongs to a node: the one nearest the click
                                let node = (ttype == TextType::PinName).then(|| {
                                    sym.nodes.iter().min_by(|a, b| crate::model::dist2([a.x, a.y], pt).total_cmp(&crate::model::dist2([b.x, b.y], pt))).map(|n| n.no).unwrap_or(1)
                                });
                                sym.texts.push(TextSlot { ttype, x: pt[0], y: pt[1], h: 2.2, align: Align::Left, node, text: String::new(), vertical: false });
                                self.sym_sel = Some(SymItemSel::Text(sym.texts.len() - 1));
                            }
                            SymTool::Origin => {
                                self.push_sym_undo(&sym);
                                shift_symbol_origin(&mut sym, pt);
                                self.sym_tool = SymTool::Select;
                                self.sym_status = format!("Shifted symbol origin to ({:.1}, {:.1})", pt[0], pt[1]);
                            }
                        }
                    }
                }
            }
            if resp.secondary_clicked() {
                self.sym_start = None;
                self.builder.stamp_arm = false;
            }

            // Drag selected element in Select tool
            if !self.builder.stamp_arm && self.sym_tool == SymTool::Select {
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let pt = to_mm(pos);
                        let hit = hit_test_symbol(&sym, pt, (10.0 / z).max(1.2));
                        self.sym_sel = hit;
                        if let Some(item) = hit {
                            self.sym_drag = Some(SymDrag { item, start_mm: pt, orig: sym.clone(), undo_pushed: false });
                        }
                    }
                }
                if resp.dragged_by(egui::PointerButton::Primary) {
                    if let (Some(pos), Some(mut sd)) = (resp.interact_pointer_pos(), self.sym_drag.take()) {
                        let pt = to_mm(pos);
                        let dx = pt[0] - sd.start_mm[0];
                        let dy = pt[1] - sd.start_mm[1];
                        if !sd.undo_pushed && (dx.abs() > 0.05 || dy.abs() > 0.05) {
                            self.push_sym_undo(&sd.orig);
                            sd.undo_pushed = true;
                        }
                        move_sym_item(&mut sym, &sd.orig, sd.item, dx, dy);
                        self.sym_drag = Some(sd);
                    }
                }
                if resp.drag_stopped() {
                    self.sym_drag = None;
                }
            }

            // Delete key deletes selected item
            if ui.ctx().input(|i| i.key_pressed(Key::Delete)) && !ui.ctx().egui_wants_keyboard_input() && ui.ctx().top_layer_id().map(|l| l == ui.layer_id()).unwrap_or(true) {
                if let Some(sel) = self.sym_sel.take() {
                    self.push_sym_undo(&sym);
                    match sel {
                        SymItemSel::Node(i) if i < sym.nodes.len() => {
                            sym.nodes.remove(i);
                        }
                        SymItemSel::Text(i) if i < sym.texts.len() => {
                            sym.texts.remove(i);
                            if let Some(comp) = self.draft.as_mut() {
                                remap_master_text_slots_after_delete(comp, &sym.name, i as u32);
                            }
                        }
                        SymItemSel::Graphic(i) if i < sym.graphics.len() => {
                            sym.graphics.remove(i);
                        }
                        _ => {}
                    }
                }
            }
        });

        self.sym_draft = Some(sym);
        saved
    }

    fn draw_stamp_slaves_sidebar(
        &mut self,
        ui: &mut egui::Ui,
        sym: &mut SymbolDef,
        comp: &mut ComponentDef,
        master_gate: u32,
        lib: &Library,
        proj_lib: &Library,
    ) {
        ui.strong(format!("Stamp Slaves onto Master (G{master_gate})"));
        ui.label(egui::RichText::new("Inserts a scaled non-electrical graphic of each slave plus RefToSlave & SlavePin slots and auto-links them.").small().weak());
        ui.separator();

        ui.horizontal(|ui| {
            ui.label("Scale:");
            ui.add(egui::Slider::new(&mut self.builder.stamp_scale, 0.35..=1.10).step_by(0.05));
        });
        ui.horizontal(|ui| {
            ui.label("Ref slot:");
            for rs in [StampRefSide::Left, StampRefSide::Right, StampRefSide::Below] {
                ui.selectable_value(&mut self.builder.stamp_ref_side, rs, rs.label());
            }
        });
        ui.separator();

        let slave_gates: Vec<u32> = comp.gates.iter().filter(|g| g.no != master_gate && !comp.is_master(g.no)).map(|g| g.no).collect();
        if slave_gates.is_empty() {
            ui.weak("No slave gates in component yet. Add gates in Assemble mode first.");
            return;
        }

        if self.builder.stamp_slave_gate.filter(|s| slave_gates.contains(s)).is_none() {
            self.builder.stamp_slave_gate = Some(slave_gates[0]);
        }

        // 1-click Stack All Unlinked button
        let unlinked: Vec<u32> = slave_gates.iter().copied().filter(|sno| !comp.gate(master_gate).map(|m| m.ref_slots.values().any(|&v| v == *sno)).unwrap_or(false)).collect();
        if !unlinked.is_empty() {
            if ui.button(format!("Stamp All Unlinked Slaves ({}) in Column", unlinked.len())).on_hover_text("Automatically stamp every unlinked slave vertically inside this Master symbol and bind all RefToSlave & SlavePin slots").clicked() {
                self.push_sym_undo_with(sym, Some(comp.clone()));
                self.builder.push_undo(comp);
                let (blo, bhi) = sym.bbox();
                let mut cur_y = if sym.graphics.is_empty() && sym.nodes.is_empty() { 0.0 } else { bhi[1] + 8.0 };
                let center_x = if sym.graphics.is_empty() && sym.nodes.is_empty() { 0.0 } else { (blo[0] + bhi[0]) * 0.5 };
                let mut stamped = 0usize;
                for sno in unlinked {
                    let sname_opt = comp.gate(sno).map(|g| g.symbol.clone());
                    if let Some(ssym) = sname_opt.and_then(|sn| find_symbol(lib, proj_lib, None, &sn)).cloned() {
                        let (slo, shi) = ssym.bbox();
                        let scaled_h = (shi[1] - slo[1]).max(6.0) * self.builder.stamp_scale;
                        let cy = cur_y + scaled_h * 0.5;
                        if stamp_slave_into_master(sym, comp, master_gate, sno, &ssym, [center_x, cy], self.builder.stamp_scale, self.builder.stamp_ref_side).is_ok() {
                            stamped += 1;
                            cur_y = cy + scaled_h * 0.5 + 5.5;
                        }
                    }
                }
                self.sym_need_fit = true;
                self.builder.stamp_arm = false;
                self.sym_status = format!("Stamped and auto-linked {stamped} slave graphic(s)");
            }
            ui.separator();
        }

        ui.strong("Stamp One Slave at Click:");
        for &sno in &slave_gates {
            let Some(sg) = comp.gate(sno) else { continue };
            let pins: Vec<String> = sg.map.iter().filter_map(|&(_, p)| comp.pin(p).map(|x| x.name.clone())).collect();
            let is_stamped = comp.gate(master_gate).map(|m| m.ref_slots.values().any(|&v| v == sno)).unwrap_or(false);
            let sel = self.builder.stamp_slave_gate == Some(sno);
            ui.horizontal(|ui| {
                if ui.selectable_label(sel, format!("G{sno} · {} ({})", sg.symbol, pins.join("/"))).clicked() {
                    self.builder.stamp_slave_gate = Some(sno);
                    self.builder.stamp_arm = true;
                }
                if is_stamped {
                    ui.colored_label(Color32::from_rgb(20, 130, 60), "✓");
                }
            });
        }
        ui.separator();
        if let Some(sno) = self.builder.stamp_slave_gate {
            let armed = self.builder.stamp_arm;
            if ui.selectable_label(armed, if armed { format!("Armed: Click Canvas to Stamp Gate {sno}") } else { format!("Stamp Gate {sno} at Cursor…") }).clicked() {
                self.builder.stamp_arm = !armed;
            }
        }
    }

    fn draw_symbol_props_sidebar(&mut self, ui: &mut egui::Ui, sym: &mut SymbolDef, del_slot_idx: &mut Option<usize>) {
        // Selected item inspector first for immediate visual feedback
        if let Some(sel) = self.sym_sel {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                match sel {
                    SymItemSel::Node(i) if i < sym.nodes.len() => {
                        ui.strong(format!("Selected Pin #{}", sym.nodes[i].no));
                        let n = &mut sym.nodes[i];
                        ui.horizontal(|ui| {
                            ui.label("#:");
                            ui.add(egui::DragValue::new(&mut n.no).range(1..=999));
                            ui.label("X:");
                            ui.add(egui::DragValue::new(&mut n.x).speed(0.5));
                            ui.label("Y:");
                            ui.add(egui::DragValue::new(&mut n.y).speed(0.5));
                        });
                    }
                    SymItemSel::Text(i) if i < sym.texts.len() => {
                        ui.strong(format!("Selected Text Slot #{i}"));
                        let ts = &mut sym.texts[i];
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut ts.x).speed(0.5).prefix("x:"));
                            ui.add(egui::DragValue::new(&mut ts.y).speed(0.5).prefix("y:"));
                            ui.add(egui::DragValue::new(&mut ts.h).speed(0.2).range(1.0..=10.0).prefix("h:"));
                        });
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt(("se_sel_al", i)).selected_text(format!("{:?}", ts.align)).width(70.0).show_ui(ui, |ui| {
                                ui.selectable_value(&mut ts.align, Align::Left, "Left");
                                ui.selectable_value(&mut ts.align, Align::Center, "Center");
                                ui.selectable_value(&mut ts.align, Align::Right, "Right");
                            });
                            ui.checkbox(&mut ts.vertical, "Vertical");
                        });
                        if ts.ttype == TextType::Fixed {
                            ui.text_edit_singleline(&mut ts.text);
                        } else if ts.ttype == TextType::PinName {
                            let mut nno = ts.node.unwrap_or(1);
                            ui.horizontal(|ui| {
                                ui.label("Node #:");
                                if ui.add(egui::DragValue::new(&mut nno).range(1..=999)).changed() {
                                    ts.node = Some(nno);
                                }
                            });
                        }
                    }
                    SymItemSel::Graphic(i) if i < sym.graphics.len() => {
                        ui.strong(format!("Selected Graphic #{i}"));
                        match &mut sym.graphics[i] {
                            Graphic::Line { a, b } | Graphic::Dashed { a, b } => {
                                ui.horizontal(|ui| {
                                    ui.add(egui::DragValue::new(&mut a[0]).speed(0.5).prefix("ax:"));
                                    ui.add(egui::DragValue::new(&mut a[1]).speed(0.5).prefix("ay:"));
                                    ui.add(egui::DragValue::new(&mut b[0]).speed(0.5).prefix("bx:"));
                                    ui.add(egui::DragValue::new(&mut b[1]).speed(0.5).prefix("by:"));
                                });
                            }
                            Graphic::Rect { a, b, fill } => {
                                ui.horizontal(|ui| {
                                    ui.add(egui::DragValue::new(&mut a[0]).speed(0.5).prefix("ax:"));
                                    ui.add(egui::DragValue::new(&mut a[1]).speed(0.5).prefix("ay:"));
                                    ui.add(egui::DragValue::new(&mut b[0]).speed(0.5).prefix("bx:"));
                                    ui.add(egui::DragValue::new(&mut b[1]).speed(0.5).prefix("by:"));
                                });
                                ui.checkbox(fill, "Filled");
                            }
                            Graphic::Circle { c, r, fill } => {
                                ui.horizontal(|ui| {
                                    ui.add(egui::DragValue::new(&mut c[0]).speed(0.5).prefix("cx:"));
                                    ui.add(egui::DragValue::new(&mut c[1]).speed(0.5).prefix("cy:"));
                                    ui.add(egui::DragValue::new(r).speed(0.2).range(0.2..=100.0).prefix("r:"));
                                });
                                ui.checkbox(fill, "Filled");
                            }
                            Graphic::Label { p, h, text, .. } => {
                                ui.text_edit_singleline(text);
                                ui.horizontal(|ui| {
                                    ui.add(egui::DragValue::new(&mut p[0]).speed(0.5).prefix("x:"));
                                    ui.add(egui::DragValue::new(&mut p[1]).speed(0.5).prefix("y:"));
                                    ui.add(egui::DragValue::new(h).speed(0.2).range(1.0..=10.0).prefix("h:"));
                                });
                            }
                            Graphic::Poly { pts, .. } | Graphic::Path { pts, .. } => {
                                ui.label(format!("{} vertices", pts.len()));
                            }
                        }
                    }
                    _ => {}
                }
            });
            ui.separator();
        }

        ui.strong("Bounds (optional override)");
        let mut use_bounds = sym.bounds.is_some();
        if ui.checkbox(&mut use_bounds, "Explicit symbol bounds").changed() {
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
        ui.strong(format!("Connection points ({})", sym.nodes.len()));
        let mut del_node = None;
        egui::Grid::new("se_nodes").striped(true).num_columns(5).show(ui, |ui| {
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
                egui::ComboBox::from_id_salt(("se_ndir", i)).selected_text(n.dir.label()).width(55.0).show_ui(ui, |ui| {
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
            self.push_sym_undo(sym);
            self.sym_sel = None;
            sym.nodes.remove(i);
        }
        ui.separator();
        ui.strong(format!("Text slots ({})", sym.texts.len()));
        let mut del_txt = None;
        for (i, ts) in sym.texts.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if ui.selectable_label(self.sym_sel == Some(SymItemSel::Text(i)), format!("#{i} {:?}", ts.ttype)).clicked() {
                    self.sym_sel = Some(SymItemSel::Text(i));
                }
                ui.add(egui::DragValue::new(&mut ts.x).speed(0.5).prefix("x:"));
                ui.add(egui::DragValue::new(&mut ts.y).speed(0.5).prefix("y:"));
                if ui.small_button("✕").clicked() {
                    del_txt = Some(i);
                }
            });
        }
        if let Some(i) = del_txt {
            self.push_sym_undo(sym);
            self.sym_sel = None;
            sym.texts.remove(i);
            *del_slot_idx = Some(i);
        }
        ui.separator();
        ui.strong(format!("Graphics ({})", sym.graphics.len()));
        let mut del_gr = None;
        for (i, gr) in sym.graphics.iter().enumerate() {
            ui.horizontal(|ui| {
                let desc = match gr {
                    Graphic::Line { a, b } => format!("Line ({:.1},{:.1})–({:.1},{:.1})", a[0], a[1], b[0], b[1]),
                    Graphic::Dashed { a, b } => format!("Dashed ({:.1},{:.1})–({:.1},{:.1})", a[0], a[1], b[0], b[1]),
                    Graphic::Rect { a, b, fill } => format!("Rect ({:.1},{:.1})–({:.1},{:.1}){}", a[0], a[1], b[0], b[1], if *fill { " fill" } else { "" }),
                    Graphic::Circle { c, r, fill } => format!("Circle ({:.1},{:.1}) r={:.1}{}", c[0], c[1], r, if *fill { " fill" } else { "" }),
                    Graphic::Poly { pts, .. } => format!("Poly ({} pts)", pts.len()),
                    Graphic::Label { p, text, .. } => format!("Label '{}' @({:.1},{:.1})", text, p[0], p[1]),
                    Graphic::Path { pts, line, fill, .. } => format!("Path ({} pts, {}){}", pts.len(), line.label(), if fill.is_some() { " fill" } else { "" }),
                };
                if ui.selectable_label(self.sym_sel == Some(SymItemSel::Graphic(i)), desc).clicked() {
                    self.sym_sel = Some(SymItemSel::Graphic(i));
                }
                if ui.small_button("✕").clicked() {
                    del_gr = Some(i);
                }
            });
        }
        if let Some(i) = del_gr {
            self.push_sym_undo(sym);
            self.sym_sel = None;
            sym.graphics.remove(i);
        }
    }
}

fn graphic_bbox(gr: &Graphic) -> ([f32; 2], [f32; 2]) {
    match gr {
        Graphic::Line { a, b } | Graphic::Dashed { a, b } | Graphic::Rect { a, b, .. } => {
            ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])])
        }
        Graphic::Circle { c, r, .. } => ([c[0] - r, c[1] - r], [c[0] + r, c[1] + r]),
        Graphic::Poly { pts, .. } | Graphic::Path { pts, .. } => {
            let (mut lx, mut ly, mut hx, mut hy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for p in pts {
                lx = lx.min(p[0]);
                ly = ly.min(p[1]);
                hx = hx.max(p[0]);
                hy = hy.max(p[1]);
            }
            if lx > hx { ([0.0, 0.0], [1.0, 1.0]) } else { ([lx, ly], [hx, hy]) }
        }
        Graphic::Label { p, h, .. } => ([p[0] - h, p[1] - h], [p[0] + h * 3.0, p[1] + h]),
    }
}

fn dist_point_seg(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-6 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
    (p[0] - (a[0] + t * dx)).hypot(p[1] - (a[1] + t * dy))
}

fn hit_test_symbol(sym: &SymbolDef, pt: [f32; 2], tol: f32) -> Option<SymItemSel> {
    for (i, n) in sym.nodes.iter().enumerate() {
        if (pt[0] - n.x).hypot(pt[1] - n.y) <= tol * 1.2 {
            return Some(SymItemSel::Node(i));
        }
    }
    for (i, ts) in sym.texts.iter().enumerate() {
        if (pt[0] - ts.x).abs() <= tol * 2.2 && (pt[1] - ts.y).abs() <= tol * 1.2 {
            return Some(SymItemSel::Text(i));
        }
    }
    for (i, gr) in sym.graphics.iter().enumerate().rev() {
        let hit = match gr {
            Graphic::Line { a, b } | Graphic::Dashed { a, b } => dist_point_seg(pt, *a, *b) <= tol,
            Graphic::Rect { a, b, .. } => {
                let (lx, hx) = (a[0].min(b[0]), a[0].max(b[0]));
                let (ly, hy) = (a[1].min(b[1]), a[1].max(b[1]));
                pt[0] >= lx - tol && pt[0] <= hx + tol && pt[1] >= ly - tol && pt[1] <= hy + tol
            }
            Graphic::Circle { c, r, .. } => ((pt[0] - c[0]).hypot(pt[1] - c[1]) - r).abs() <= tol * 1.3,
            Graphic::Poly { pts, closed, .. } | Graphic::Path { pts, closed, .. } => {
                let n = pts.len();
                let segs = if *closed && n > 1 { n } else { n.saturating_sub(1) };
                (0..segs).any(|k| dist_point_seg(pt, pts[k], pts[(k + 1) % n]) <= tol)
            }
            Graphic::Label { p, .. } => (pt[0] - p[0]).abs() <= tol * 2.5 && (pt[1] - p[1]).abs() <= tol * 1.2,
        };
        if hit {
            return Some(SymItemSel::Graphic(i));
        }
    }
    None
}

fn move_sym_item(sym: &mut SymbolDef, orig: &SymbolDef, item: SymItemSel, dx: f32, dy: f32) {
    match item {
        SymItemSel::Node(i) => {
            if let (Some(n), Some(on)) = (sym.nodes.get_mut(i), orig.nodes.get(i)) {
                n.x = on.x + dx;
                n.y = on.y + dy;
            }
        }
        SymItemSel::Text(i) => {
            if let (Some(t), Some(ot)) = (sym.texts.get_mut(i), orig.texts.get(i)) {
                t.x = ot.x + dx;
                t.y = ot.y + dy;
            }
        }
        SymItemSel::Graphic(i) => {
            if let (Some(gr), Some(ogr)) = (sym.graphics.get_mut(i), orig.graphics.get(i)) {
                match (gr, ogr) {
                    (Graphic::Line { a, b }, Graphic::Line { a: oa, b: ob })
                    | (Graphic::Dashed { a, b }, Graphic::Dashed { a: oa, b: ob })
                    | (Graphic::Rect { a, b, .. }, Graphic::Rect { a: oa, b: ob, .. }) => {
                        *a = [oa[0] + dx, oa[1] + dy];
                        *b = [ob[0] + dx, ob[1] + dy];
                    }
                    (Graphic::Circle { c, .. }, Graphic::Circle { c: oc, .. }) => {
                        *c = [oc[0] + dx, oc[1] + dy];
                    }
                    (Graphic::Poly { pts, .. }, Graphic::Poly { pts: opts, .. })
                    | (Graphic::Path { pts, .. }, Graphic::Path { pts: opts, .. }) => {
                        for (p, op) in pts.iter_mut().zip(opts.iter()) {
                            *p = [op[0] + dx, op[1] + dy];
                        }
                    }
                    (Graphic::Label { p, .. }, Graphic::Label { p: op, .. }) => {
                        *p = [op[0] + dx, op[1] + dy];
                    }
                    _ => {}
                }
            }
        }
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
            Graphic::Poly { pts, .. } | Graphic::Path { pts, .. } => {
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
