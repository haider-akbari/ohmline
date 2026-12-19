//! Graphical Component Builder & Master/Slave Visual Linker.
//!
//! Works on top of the project & shared library so components (including multi-symbol devices
//! like MiCOM protection relays or multi-contact relays) can be assembled visually on a 2D
//! grid canvas, pins edited inline, master/slave cross-references and `SlavePin` slots linked
//! by clicking hotspots, and scaled miniature slave graphics stamped onto master symbols.

use crate::app::{c32, EguiPen};
use crate::model::*;
use crate::render::{self, Pen};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::{BTreeMap, BTreeSet};

pub enum EditorAction {
    None,
    Saved(String, u32),
    SavedAndUpdate(String, u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BuilderMode {
    #[default]
    Assemble,
    LinkMaster,
    SymbolEditor,
}

/// E3-inspired guided creation flow: choose a supported component type, identify it,
/// enter catalog properties, choose blank/copied structure, then edit graphically or save.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ComponentWizardStep {
    #[default]
    Type,
    Identification,
    Properties,
    Structure,
    Complete,
}

#[derive(Clone, Debug)]
pub struct ComponentWizardState {
    pub step: ComponentWizardStep,
    pub component: ComponentDef,
    pub base_component: Option<String>,
    pub copy_structure: bool,
    /// Protect an existing in-progress builder draft until the user explicitly confirms it
    /// may be replaced by this newly-created component.
    pub replace_existing_draft: bool,
    pub confirm_replace: bool,
    pub class_path: String,
    pub attribute_name: String,
    pub attribute_value: String,
    pub message: String,
}

impl Default for ComponentWizardState {
    fn default() -> Self {
        Self {
            step: ComponentWizardStep::Type,
            component: ComponentDef {
                name: String::new(),
                version: 0,
                status: VersionStatus::Current,
                kind: CompKind::Device,
                part_number: String::new(),
                supplier: String::new(),
                description: String::new(),
                class_path: vec!["User".into()],
                letter_code: "K".into(),
                price: 0.0,
                attributes: BTreeMap::new(),
                pins: vec![],
                gates: vec![],
                image_path: String::new(),
                picture: None,
                parts: vec![],
                descriptions: BTreeMap::new(),
            },
            base_component: None,
            copy_structure: false,
            replace_existing_draft: false,
            confirm_replace: false,
            class_path: "User".into(),
            attribute_name: String::new(),
            attribute_value: String::new(),
            message: String::new(),
        }
    }
}

impl ComponentWizardState {
    pub fn set_kind(&mut self, kind: CompKind) {
        self.component.kind = kind;
        self.component.letter_code = match kind {
            CompKind::Device => "K".into(),
            CompKind::Terminal => "X".into(),
            CompKind::SignalRef => String::new(),
        };
        self.base_component = None;
        self.copy_structure = false;
    }

    pub fn apply_base_structure(&mut self, base: &ComponentDef) {
        self.component.pins = base.pins.clone();
        self.component.gates = base.gates.clone();
        self.component.parts = base.parts.clone();
        self.copy_structure = true;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RightTab {
    #[default]
    Component,
    GatePins,
    MasterLinks,
    Validate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StampRefSide {
    Left,
    #[default]
    Right,
    Below,
}

impl StampRefSide {
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Below => "Below",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinPreset {
    ContactNo,
    ContactNc,
    ContactCo,
    Coil,
    Sequential,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LinkArm {
    #[default]
    None,
    RefSlot { master: u32, slot: u32 },
    PinSlot { master: u32, slot: u32 },
    AttachMaster { master: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompIssue {
    pub error: bool,
    pub gate: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoBindOffer {
    pub master_gate: u32,
    pub ref_slot: u32,
    pub slave_gate: u32,
    pub count: usize,
    pub flipped: bool,
}

#[derive(Clone, Debug)]
pub struct GateDragState {
    pub gate_no: u32,
    pub start_pos: [f32; 2],
    pub start_mouse_mm: [f32; 2],
    pub undo_pushed: bool,
}

#[derive(Clone, Debug)]
pub struct InlinePinEdit {
    pub pin_no: u32,
    pub buf: String,
    pub focus_requested: bool,
}

pub struct CompBuilderState {
    pub mode: BuilderMode,
    pub right_tab: RightTab,
    pub zoom: f32,
    pub pan: Vec2,
    pub need_fit: bool,
    pub show_grid: bool,
    pub snap_mm: f32,
    pub simulate_refs: bool,
    pub sel_gate: Option<u32>,
    pub active_master: Option<u32>,
    pub link_arm: LinkArm,
    pub auto_bind_offer: Option<AutoBindOffer>,
    pub undo_stack: Vec<ComponentDef>,
    pub redo_stack: Vec<ComponentDef>,
    /// M9: the component before this repaint's inspector edits (cloned only when it changed)
    pub shadow: Option<ComponentDef>,
    /// M9: a typed or dragged inspector edit already took its undo step
    pub edit_open: bool,
    pub dragging_sym: Option<String>,
    pub gate_drag: Option<GateDragState>,
    pub inline_pin: Option<InlinePinEdit>,
    pub lib_sym_filter: String,
    pub lib_sym_pick: Option<String>,
    pub return_to_comp: Option<u32>,
    pub stamp_slave_gate: Option<u32>,
    pub stamp_scale: f32,
    pub stamp_ref_side: StampRefSide,
    pub stamp_arm: bool,
    pub status: String,
}

impl Default for CompBuilderState {
    fn default() -> Self {
        Self {
            mode: BuilderMode::Assemble,
            right_tab: RightTab::Component,
            zoom: 5.5,
            pan: Vec2::ZERO,
            need_fit: true,
            show_grid: true,
            snap_mm: 4.0,
            simulate_refs: false,
            sel_gate: None,
            active_master: None,
            link_arm: LinkArm::None,
            auto_bind_offer: None,
            undo_stack: vec![],
            redo_stack: vec![],
            shadow: None,
            edit_open: false,
            dragging_sym: None,
            gate_drag: None,
            inline_pin: None,
            lib_sym_filter: String::new(),
            lib_sym_pick: None,
            return_to_comp: None,
            stamp_slave_gate: None,
            stamp_scale: 0.55,
            stamp_ref_side: StampRefSide::Right,
            stamp_arm: false,
            status: "Drag symbols onto the grid or double-click from the library to build a component.".into(),
        }
    }
}

impl CompBuilderState {
    pub fn reset_for_component(&mut self, comp: &ComponentDef) {
        self.mode = BuilderMode::Assemble;
        self.right_tab = RightTab::Component;
        self.need_fit = true;
        self.simulate_refs = false;
        self.link_arm = LinkArm::None;
        self.auto_bind_offer = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.dragging_sym = None;
        self.gate_drag = None;
        self.inline_pin = None;
        self.return_to_comp = None;
        self.stamp_arm = false;
        self.sel_gate = comp.gates.iter().find(|g| comp.is_master(g.no)).or_else(|| comp.gates.first()).map(|g| g.no);
        self.active_master = comp.gates.iter().find(|g| comp.is_master(g.no)).map(|g| g.no);
        self.stamp_slave_gate = comp.gates.iter().find(|g| !comp.is_master(g.no) && !g.map.is_empty()).map(|g| g.no);
    }

    pub fn push_undo(&mut self, comp: &ComponentDef) {
        self.undo_stack.push(comp.clone());
        if self.undo_stack.len() > 60 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    /// After undo / redo: half-done link, bind offer, pin rename and drag refer to a state
    /// that is gone; the selected gate must still exist.
    pub fn forget_transient(&mut self, comp: &ComponentDef) {
        self.link_arm = LinkArm::None;
        self.auto_bind_offer = None;
        self.inline_pin = None;
        self.gate_drag = None;
        if self.sel_gate.map(|g| comp.gate(g).is_none()).unwrap_or(false) {
            self.sel_gate = comp.gates.first().map(|g| g.no);
        }
    }

    /// M9: inspector fields (texts, drag values) change the component directly; one
    /// undo step per edit, not per keystroke. Call `inspector_begin` before drawing them and
    /// `inspector_end` after; an action that took its own step is left alone.
    pub fn inspector_begin(&mut self, comp: &ComponentDef) -> usize {
        if self.shadow.as_ref() != Some(comp) {
            self.shadow = Some(comp.clone());
        }
        self.undo_stack.len()
    }

    pub fn inspector_end(&mut self, comp: &ComponentDef, steps_before: usize, editing: bool) {
        if self.undo_stack.len() != steps_before {
            self.edit_open = false;
        } else if self.shadow.as_ref().is_some_and(|s| s != comp) && !self.edit_open {
            if let Some(prev) = self.shadow.take() {
                self.push_undo(&prev);
            }
            self.edit_open = true;
        }
        if !editing {
            self.edit_open = false;
        }
    }

    pub fn undo(&mut self, comp: &mut ComponentDef) -> bool {
        self.edit_open = false;
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(comp.clone());
            *comp = prev;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self, comp: &mut ComponentDef) -> bool {
        self.edit_open = false;
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(comp.clone());
            *comp = next;
            true
        } else {
            false
        }
    }
}

// ───────────────────────────── Library Lookups ─────────────────────────────

pub fn find_symbol<'a>(
    lib: &'a Library,
    proj: &'a Library,
    sym_draft: Option<&'a SymbolDef>,
    name: &str,
) -> Option<&'a SymbolDef> {
    if let Some(s) = sym_draft.filter(|s| s.name == name) {
        return Some(s);
    }
    lib.symbol(name).or_else(|| proj.symbol(name))
}

pub fn find_component<'a>(lib: &'a Library, proj: &'a Library, name: &str) -> Option<&'a ComponentDef> {
    lib.current_component(name).or_else(|| proj.current_component(name))
}

pub fn all_component_entries(lib: &Library, proj: &Library) -> Vec<(String, u32, String, bool)> {
    let mut map: BTreeMap<String, (u32, String, bool)> = BTreeMap::new();
    for c in proj.current_components() {
        if !c.is_symbolic() {
            map.entry(c.name.clone()).or_insert((c.version, c.part_number.clone(), true));
        }
    }
    for c in lib.current_components() {
        if !c.is_symbolic() {
            map.insert(c.name.clone(), (c.version, c.part_number.clone(), false));
        }
    }
    map.into_iter().map(|(n, (v, pn, proj_only))| (n, v, pn, proj_only)).collect()
}

pub fn all_symbol_names_and_meta(lib: &Library, proj: &Library) -> Vec<(String, String, String)> {
    let mut map: BTreeMap<String, (String, String)> = BTreeMap::new();
    for s in &proj.symbols {
        map.entry(s.name.clone()).or_insert_with(|| (s.class.clone(), s.description.clone()));
    }
    for s in &lib.symbols {
        map.insert(s.name.clone(), (s.class.clone(), s.description.clone()));
    }
    map.into_iter().map(|(n, (c, d))| (n, c, d)).collect()
}

// ───────────────────────────── Pure Component Operations ─────────────────────────────

fn snap_grid(v: f32, step: f32) -> f32 {
    if step <= 0.01 {
        v
    } else {
        (v / step).round() * step
    }
}

/// Keep `g.slaves` in sync with `g.ref_slots` (ordered by ref_slots keys, preserving any manually
/// attached slaves afterwards, never containing `g.no`).
pub fn sync_master_slaves(g: &mut GateDef) {
    let self_no = g.no;
    g.slaves.retain(|&s| s != self_no);
    g.ref_slots.retain(|_, &mut s| s != self_no);
    let mut ordered = Vec::new();
    for &s in g.ref_slots.values() {
        if !ordered.contains(&s) {
            ordered.push(s);
        }
    }
    for &s in &g.slaves {
        if !ordered.contains(&s) {
            ordered.push(s);
        }
    }
    g.slaves = ordered;
    if !g.slaves.is_empty() || !g.ref_slots.is_empty() {
        g.is_master_role = true;
    }
}

fn gate_bbox_size<'a>(sym: Option<&'a SymbolDef>) -> ([f32; 2], [f32; 2]) {
    if let Some(s) = sym {
        let (lo, hi) = s.bbox();
        ([lo[0].min(hi[0]), lo[1].min(hi[1])], [lo[0].max(hi[0]), lo[1].max(hi[1])])
    } else {
        ([-8.0, -4.0], [8.0, 4.0])
    }
}

/// Assign clean non-overlapping `editor_pos` on a 4 mm grid for any gate whose `editor_pos` is `None`.
pub fn auto_layout_gates<'a>(comp: &mut ComponentDef, sym_lookup: impl Fn(&str) -> Option<&'a SymbolDef>) {
    if comp.gates.iter().all(|g| g.editor_pos.is_some()) {
        return;
    }
    let has_masters = comp.gates.iter().any(|g| comp.is_master(g.no));
    let mut occupied: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for g in &comp.gates {
        if let Some(p) = g.editor_pos {
            let (lo, hi) = gate_bbox_size(sym_lookup(&g.symbol));
            occupied.push(([p[0] + lo[0] - 8.0, p[1] + lo[1] - 8.0], [p[0] + hi[0] + 8.0, p[1] + hi[1] + 8.0]));
        }
    }

    let mut master_y = 0.0_f32;
    let mut master_max_r = 40.0_f32;
    for g in &comp.gates {
        if comp.is_master(g.no) {
            let (lo, hi) = gate_bbox_size(sym_lookup(&g.symbol));
            master_max_r = master_max_r.max((hi[0] - lo[0]) + 32.0);
        }
    }

    // Place masters on the left first
    let mut masters: Vec<usize> = Vec::new();
    let mut slaves: Vec<usize> = Vec::new();
    for (idx, g) in comp.gates.iter().enumerate() {
        if g.editor_pos.is_some() {
            continue;
        }
        if comp.is_master(g.no) {
            masters.push(idx);
        } else {
            slaves.push(idx);
        }
    }

    for idx in masters {
        let sym_name = comp.gates[idx].symbol.clone();
        let (lo, hi) = gate_bbox_size(sym_lookup(&sym_name));
        let x = snap_grid(-lo[0], 4.0);
        let mut y = snap_grid(master_y - lo[1], 4.0);
        while collides([x, y], (lo, hi), &occupied) {
            y += 16.0;
        }
        comp.gates[idx].editor_pos = Some([x, y]);
        let r = ([x + lo[0] - 8.0, y + lo[1] - 8.0], [x + hi[0] + 8.0, y + hi[1] + 8.0]);
        occupied.push(r);
        master_y = r.1[1] + 16.0;
        master_max_r = master_max_r.max(r.1[0] + 32.0);
    }

    // Place remaining gates in neat columns to the right of masters (or from x=0 if no master)
    let mut col_x = if has_masters { snap_grid(master_max_r, 4.0) } else { 0.0 };
    let mut col_y = 0.0_f32;
    let mut col_w = 24.0_f32;
    for idx in slaves {
        let sym_name = comp.gates[idx].symbol.clone();
        let (lo, hi) = gate_bbox_size(sym_lookup(&sym_name));
        let gw = (hi[0] - lo[0]).max(16.0);
        let gh = (hi[1] - lo[1]).max(12.0);
        if col_y > 120.0 {
            col_x = snap_grid(col_x + col_w + 26.0, 4.0);
            col_y = 0.0;
            col_w = gw;
        }
        let mut x = snap_grid(col_x - lo[0], 4.0);
        let mut y = snap_grid(col_y - lo[1], 4.0);
        while collides([x, y], (lo, hi), &occupied) {
            y += 16.0;
            if y > 220.0 {
                x += 36.0;
                y = 0.0;
            }
        }
        comp.gates[idx].editor_pos = Some([x, y]);
        occupied.push(([x + lo[0] - 8.0, y + lo[1] - 8.0], [x + hi[0] + 8.0, y + hi[1] + 8.0]));
        col_w = col_w.max(gw);
        col_y = y + hi[1] + 18.0;
        let _ = gh;
    }
}

fn collides(pos: [f32; 2], (lo, hi): ([f32; 2], [f32; 2]), boxes: &[([f32; 2], [f32; 2])]) -> bool {
    let a0 = [pos[0] + lo[0] - 6.0, pos[1] + lo[1] - 6.0];
    let a1 = [pos[0] + hi[0] + 6.0, pos[1] + hi[1] + 6.0];
    boxes.iter().any(|(b0, b1)| a0[0] < b1[0] && b0[0] < a1[0] && a0[1] < b1[1] && b0[1] < a1[1])
}

pub fn relayout_all_gates<'a>(comp: &mut ComponentDef, sym_lookup: impl Fn(&str) -> Option<&'a SymbolDef>) {
    for g in &mut comp.gates {
        g.editor_pos = None;
    }
    auto_layout_gates(comp, sym_lookup);
}

fn next_unique_pin_name(existing: &BTreeSet<String>, base_no: u32) -> String {
    let mut n = base_no.max(1);
    loop {
        let s = n.to_string();
        if !existing.contains(&s) {
            return s;
        }
        n += 1;
    }
}

/// Add a new gate from `sym` at `at_mm`, auto-creating component pins and populating `GateDef::map`.
pub fn add_gate_from_symbol(comp: &mut ComponentDef, sym: &SymbolDef, at_mm: [f32; 2]) -> u32 {
    let gate_no = comp.gates.iter().map(|g| g.no).max().unwrap_or(0) + 1;
    let mut existing_names: BTreeSet<String> = comp.pins.iter().map(|p| p.name.clone()).collect();
    let mut next_pin_no = comp.pins.iter().map(|p| p.no).max().unwrap_or(0) + 1;
    let mut nodes: Vec<&SymNode> = sym.nodes.iter().collect();
    nodes.sort_by_key(|n| n.no);
    let mut map = Vec::with_capacity(nodes.len());
    for n in nodes {
        let pno = next_pin_no;
        next_pin_no += 1;
        let pname = next_unique_pin_name(&existing_names, pno);
        existing_names.insert(pname.clone());
        comp.pins.push(PinDef { no: pno, name: pname });
        map.push((n.no, pno));
    }
    let has_master_slots = sym.texts.iter().any(|t| matches!(t.ttype, TextType::RefToSlave | TextType::SlavePin | TextType::ContactMirror));
    comp.gates.push(GateDef {
        no: gate_no,
        symbol: sym.name.clone(),
        map,
        slaves: vec![],
        text_pins: BTreeMap::new(),
        ref_slots: BTreeMap::new(),
        editor_pos: Some(at_mm),
        is_master_role: has_master_slots,
    });
    gate_no
}

/// Remove gate `gate_no`, cleaning master/slave references, `ref_slots`, orphaned pins, and `text_pins`.
pub fn remove_gate(comp: &mut ComponentDef, gate_no: u32) {
    let Some(pos) = comp.gates.iter().position(|g| g.no == gate_no) else { return };
    let removed_pins: BTreeSet<u32> = comp.gates[pos].map.iter().map(|&(_, p)| p).collect();
    comp.gates.remove(pos);
    let still_mapped: BTreeSet<u32> = comp.gates.iter().flat_map(|g| g.map.iter().map(|&(_, p)| p)).collect();
    let orphaned: BTreeSet<u32> = removed_pins.difference(&still_mapped).copied().collect();
    if !orphaned.is_empty() {
        comp.pins.retain(|p| !orphaned.contains(&p.no));
    }
    for g in &mut comp.gates {
        g.slaves.retain(|&s| s != gate_no);
        g.ref_slots.retain(|_, &mut s| s != gate_no);
        if !orphaned.is_empty() {
            g.text_pins.retain(|_, &mut p| !orphaned.contains(&p));
        }
    }
}

fn increment_pin_name(old: &str, used: &BTreeSet<String>, fallback_no: u32) -> String {
    let trimmed = old.trim();
    // IEC 2-digit contact convention (13->23, 14->24, 11->21, 12->22)
    if let Ok(n) = trimmed.parse::<u32>() {
        if (10..=89).contains(&n) {
            let mut cand = n + 10;
            while cand < 100 && used.contains(&cand.to_string()) {
                cand += 10;
            }
            if cand < 100 && !used.contains(&cand.to_string()) {
                return cand.to_string();
            }
        }
        let mut cand = n + 1;
        while used.contains(&cand.to_string()) {
            cand += 1;
        }
        return cand.to_string();
    }
    // Alpha prefix + numeric suffix (e.g. A1 -> A2, IN1 -> IN2)
    let split = trimmed.char_indices().rev().find(|&(_, c)| !c.is_ascii_digit()).map(|(i, c)| i + c.len_utf8()).unwrap_or(0);
    if split < trimmed.len() {
        if let Ok(num) = trimmed[split..].parse::<u32>() {
            let prefix = &trimmed[..split];
            let mut cand = num + 1;
            loop {
                let s = format!("{prefix}{cand}");
                if !used.contains(&s) {
                    return s;
                }
                cand += 1;
            }
        }
    }
    next_unique_pin_name(used, fallback_no)
}

/// Duplicate a gate shifted down/right on the canvas with fresh unique pins.
pub fn duplicate_gate(comp: &mut ComponentDef, gate_no: u32, sym: Option<&SymbolDef>) -> Option<u32> {
    let src = comp.gate(gate_no)?.clone();
    let new_no = comp.gates.iter().map(|g| g.no).max().unwrap_or(0) + 1;
    let mut used: BTreeSet<String> = comp.pins.iter().map(|p| p.name.clone()).collect();
    let mut next_pin_no = comp.pins.iter().map(|p| p.no).max().unwrap_or(0) + 1;
    let mut new_map = Vec::with_capacity(src.map.len());
    for &(node_no, old_pin_no) in &src.map {
        let old_name = comp.pin(old_pin_no).map(|p| p.name.as_str()).unwrap_or("");
        let pno = next_pin_no;
        next_pin_no += 1;
        let pname = increment_pin_name(old_name, &used, pno);
        used.insert(pname.clone());
        comp.pins.push(PinDef { no: pno, name: pname });
        new_map.push((node_no, pno));
    }
    let (_, hi) = gate_bbox_size(sym);
    let (lo, _) = gate_bbox_size(sym);
    let step_y = snap_grid((hi[1] - lo[1]).max(12.0) + 12.0, 4.0);
    let base_pos = src.editor_pos.unwrap_or([48.0, 0.0]);
    comp.gates.push(GateDef {
        no: new_no,
        symbol: src.symbol,
        map: new_map,
        slaves: vec![],
        text_pins: BTreeMap::new(),
        ref_slots: BTreeMap::new(),
        editor_pos: Some([base_pos[0], base_pos[1] + step_y]),
        is_master_role: false,
    });
    Some(new_no)
}

pub fn set_gate_master(comp: &mut ComponentDef, gate_no: u32, is_master: bool) {
    let Some(g) = comp.gates.iter_mut().find(|g| g.no == gate_no) else { return };
    g.is_master_role = is_master;
    if !is_master {
        g.slaves.clear();
        g.ref_slots.clear();
        g.text_pins.clear();
    }
}

pub fn attach_slave_to_master(comp: &mut ComponentDef, master_gate: u32, slave_gate: u32) {
    if master_gate == slave_gate || comp.gate(slave_gate).is_none() {
        return;
    }
    if let Some(m) = comp.gates.iter_mut().find(|g| g.no == master_gate) {
        m.is_master_role = true;
        if !m.slaves.contains(&slave_gate) {
            m.slaves.push(slave_gate);
        }
        sync_master_slaves(m);
    }
}

pub fn detach_slave_from_master(comp: &mut ComponentDef, master_gate: u32, slave_gate: u32) {
    if let Some(m) = comp.gates.iter_mut().find(|g| g.no == master_gate) {
        m.slaves.retain(|&s| s != slave_gate);
        m.ref_slots.retain(|_, &mut s| s != slave_gate);
    }
}

pub fn link_ref_slot(comp: &mut ComponentDef, master_gate: u32, text_slot: u32, slave_gate: u32) {
    if master_gate == slave_gate || comp.gate(slave_gate).is_none() {
        return;
    }
    if let Some(m) = comp.gates.iter_mut().find(|g| g.no == master_gate) {
        m.ref_slots.insert(text_slot, slave_gate);
        m.is_master_role = true;
        sync_master_slaves(m);
    }
}

pub fn unlink_ref_slot(comp: &mut ComponentDef, master_gate: u32, text_slot: u32) {
    if let Some(m) = comp.gates.iter_mut().find(|g| g.no == master_gate) {
        m.ref_slots.remove(&text_slot);
    }
}

/// Find the closest unbound `TextType::SlavePin` slots near a `RefToSlave` slot on `master_sym` and
/// bind them in geometric order to `slave_gate`'s mapped component pins.
pub fn auto_bind_nearest_slave_pins(
    comp: &mut ComponentDef,
    master_sym: &SymbolDef,
    master_gate: u32,
    ref_slot_idx: u32,
    slave_gate: u32,
    flip: bool,
) -> usize {
    let Some(ref_ts) = master_sym.texts.get(ref_slot_idx as usize) else { return 0 };
    let mut slave_pins: Vec<u32> = comp.gate(slave_gate).map(|s| s.map.iter().map(|&(_, p)| p).collect()).unwrap_or_default();
    if slave_pins.is_empty() {
        return 0;
    }
    let Some(m) = comp.gates.iter_mut().find(|g| g.no == master_gate) else { return 0 };
    let slave_pin_set: BTreeSet<u32> = slave_pins.iter().copied().collect();

    // Candidates: unbound SlavePin slots (or already bound to this very slave, when toggling `flip`)
    let mut cands: Vec<(u32, f32, f32, f32)> = master_sym
        .texts
        .iter()
        .enumerate()
        .filter(|(i, ts)| {
            ts.ttype == TextType::SlavePin
                && match m.text_pins.get(&(*i as u32)) {
                    None => true,
                    Some(p) => slave_pin_set.contains(p),
                }
        })
        .map(|(i, ts)| {
            let d = (ts.x - ref_ts.x).hypot(ts.y - ref_ts.y);
            (i as u32, d, ts.x, ts.y)
        })
        .filter(|c| c.1 <= 48.0)
        .collect();
    if cands.is_empty() {
        return 0;
    }
    cands.sort_by(|a, b| a.1.total_cmp(&b.1));
    cands.truncate(slave_pins.len());

    // Order picked slots cleanly along their dominant geometric axis
    let (xmin, xmax) = cands.iter().fold((f32::MAX, f32::MIN), |(a, b), c| (a.min(c.2), b.max(c.2)));
    let (ymin, ymax) = cands.iter().fold((f32::MAX, f32::MIN), |(a, b), c| (a.min(c.3), b.max(c.3)));
    if (ymax - ymin) >= (xmax - xmin) {
        cands.sort_by(|a, b| a.3.total_cmp(&b.3).then(a.2.total_cmp(&b.2)));
    } else {
        cands.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.3.total_cmp(&b.3)));
    }
    if flip {
        slave_pins.reverse();
    }
    let count = cands.len().min(slave_pins.len());
    for k in 0..count {
        m.text_pins.insert(cands[k].0, slave_pins[k]);
    }
    count
}

/// Transform & stamp a scaled non-electrical miniature of `slave_sym` onto `master_sym` at `at_mm`,
/// adding 1 `RefToSlave` slot and 1 `SlavePin` slot per mapped pin, and auto-wiring `ref_slots` + `text_pins`.
pub fn stamp_slave_into_master(
    master_sym: &mut SymbolDef,
    comp: &mut ComponentDef,
    master_gate: u32,
    slave_gate: u32,
    slave_sym: &SymbolDef,
    at_mm: [f32; 2],
    scale: f32,
    ref_side: StampRefSide,
) -> Result<(u32, Vec<u32>), String> {
    let slave = comp.gate(slave_gate).cloned().ok_or_else(|| format!("Slave gate {slave_gate} does not exist"))?;
    let scale = scale.clamp(0.25, 1.5);
    let (slo, shi) = gate_bbox_size(Some(slave_sym));
    let sc = [(slo[0] + shi[0]) * 0.5, (slo[1] + shi[1]) * 0.5];
    let xf = |q: [f32; 2]| -> [f32; 2] { [at_mm[0] + (q[0] - sc[0]) * scale, at_mm[1] + (q[1] - sc[1]) * scale] };

    for gr in &slave_sym.graphics {
        let tr = match gr {
            Graphic::Line { a, b } => Graphic::Line { a: xf(*a), b: xf(*b) },
            Graphic::Dashed { a, b } => Graphic::Dashed { a: xf(*a), b: xf(*b) },
            Graphic::Rect { a, b, fill } => Graphic::Rect { a: xf(*a), b: xf(*b), fill: *fill },
            Graphic::Circle { c, r, fill } => Graphic::Circle { c: xf(*c), r: (*r * scale).max(0.25), fill: *fill },
            Graphic::Poly { pts, closed, fill } => Graphic::Poly { pts: pts.iter().map(|p| xf(*p)).collect(), closed: *closed, fill: *fill },
            Graphic::Path { pts, closed, line, color, fill } => Graphic::Path {
                pts: pts.iter().map(|p| xf(*p)).collect(),
                closed: *closed,
                line: *line,
                color: *color,
                fill: *fill,
            },
            Graphic::Label { p, h, text, align, vertical } => Graphic::Label {
                p: xf(*p),
                h: (*h * scale).max(1.2),
                text: text.clone(),
                align: *align,
                vertical: *vertical,
            },
        };
        master_sym.graphics.push(tr);
    }

    let mlo = xf(slo);
    let mhi = xf(shi);
    let (rx, ry, ralign) = match ref_side {
        StampRefSide::Right => (mhi[0].max(mlo[0]) + 2.4, at_mm[1], Align::Left),
        StampRefSide::Left => (mlo[0].min(mhi[0]) - 2.4, at_mm[1], Align::Right),
        StampRefSide::Below => (at_mm[0], mhi[1].max(mlo[1]) + 2.2, Align::Center),
    };
    master_sym.texts.push(TextSlot {
        ttype: TextType::RefToSlave,
        x: rx,
        y: ry,
        h: (2.0 * scale.max(0.8)).clamp(1.6, 2.2),
        align: ralign,
        node: None,
        text: String::new(),
        vertical: false,
    });
    let ref_slot_idx = (master_sym.texts.len() - 1) as u32;

    let mut sp_indices = Vec::with_capacity(slave.map.len());
    let mut map_sorted = slave.map.clone();
    map_sorted.sort_by_key(|m| m.0);
    for (node_no, pin_no) in map_sorted {
        let Some(n) = slave_sym.node(node_no) else { continue };
        let p = xf([n.x, n.y]);
        let vertical_lead = (n.y - sc[1]).abs() >= (n.x - sc[0]).abs();
        let (tx, ty, align) = if vertical_lead {
            (p[0] + 1.1, p[1] + if n.y < sc[1] { 0.8 } else { -0.8 }, Align::Left)
        } else {
            (p[0] + if n.x < sc[0] { 0.8 } else { -0.8 }, p[1] - 1.1, Align::Center)
        };
        master_sym.texts.push(TextSlot {
            ttype: TextType::SlavePin,
            x: tx,
            y: ty,
            h: 1.6,
            align,
            node: None,
            text: String::new(),
            vertical: false,
        });
        let sp_idx = (master_sym.texts.len() - 1) as u32;
        if let Some(m) = comp.gates.iter_mut().find(|g| g.no == master_gate) {
            m.text_pins.insert(sp_idx, pin_no);
        }
        sp_indices.push(sp_idx);
    }

    link_ref_slot(comp, master_gate, ref_slot_idx, slave_gate);
    Ok((ref_slot_idx, sp_indices))
}

/// Keep `ref_slots` and `text_pins` indices accurate when deleting a `TextSlot` from a symbol.
pub fn remap_master_text_slots_after_delete(comp: &mut ComponentDef, sym_name: &str, deleted_slot: u32) {
    let shift = |map: &mut BTreeMap<u32, u32>| {
        let old = std::mem::take(map);
        for (k, v) in old {
            if k < deleted_slot {
                map.insert(k, v);
            } else if k > deleted_slot {
                map.insert(k - 1, v);
            }
        }
    };
    for g in &mut comp.gates {
        if g.symbol == sym_name {
            shift(&mut g.ref_slots);
            shift(&mut g.text_pins);
        }
    }
}

pub fn renumber_gate_pins_preset(comp: &mut ComponentDef, gate_no: u32, preset: PinPreset) {
    let Some(g) = comp.gate(gate_no).cloned() else { return };
    let other_names: BTreeSet<String> = comp
        .gates
        .iter()
        .filter(|og| og.no != gate_no)
        .flat_map(|og| og.map.iter().filter_map(|&(_, pno)| comp.pin(pno).map(|p| p.name.clone())))
        .collect();
    let tens = (1..=99u32)
        .find(|t| {
            let d1 = format!("{t}1");
            let d2 = format!("{t}2");
            let d3 = format!("{t}3");
            let d4 = format!("{t}4");
            !other_names.contains(&d1) && !other_names.contains(&d2) && !other_names.contains(&d3) && !other_names.contains(&d4)
        })
        .unwrap_or(1);
    let mut used = other_names;
    let mut seq = (1..=999u32).filter(|n| !used.contains(&n.to_string())).collect::<Vec<_>>().into_iter();
    let mut sorted_map = g.map;
    sorted_map.sort_by_key(|m| m.0);
    for (idx, &(_, pin_no)) in sorted_map.iter().enumerate() {
        let name = match preset {
            PinPreset::ContactNo => match idx {
                0 => format!("{tens}3"),
                1 => format!("{tens}4"),
                _ => format!("{tens}{}", idx + 3),
            },
            PinPreset::ContactNc => match idx {
                0 => format!("{tens}1"),
                1 => format!("{tens}2"),
                _ => format!("{tens}{}", idx + 1),
            },
            PinPreset::ContactCo => match idx {
                0 => format!("{tens}1"),
                1 => format!("{tens}2"),
                2 => format!("{tens}4"),
                _ => format!("{tens}{}", idx + 2),
            },
            PinPreset::Coil => match idx {
                0 if !used.contains("A1") => "A1".into(),
                1 if !used.contains("A2") => "A2".into(),
                _ => format!("A{}", idx + 1),
            },
            PinPreset::Sequential => seq.next().unwrap_or(idx as u32 + 1).to_string(),
        };
        used.insert(name.clone());
        if let Some(p) = comp.pins.iter_mut().find(|p| p.no == pin_no) {
            p.name = name;
        }
    }
}

pub fn validate_component<'a>(comp: &ComponentDef, sym_lookup: impl Fn(&str) -> Option<&'a SymbolDef>) -> Vec<CompIssue> {
    let mut issues = Vec::new();
    if comp.name.trim().is_empty() {
        issues.push(CompIssue { error: true, gate: None, text: "Component name is empty".into() });
    }
    let gate_set: BTreeSet<u32> = comp.gates.iter().map(|g| g.no).collect();
    for g in &comp.gates {
        let sym_opt = sym_lookup(&g.symbol);
        if sym_opt.is_none() {
            issues.push(CompIssue { error: true, gate: Some(g.no), text: format!("Gate {} references missing symbol '{}'", g.no, g.symbol) });
        }
        // Check duplicate pin names on same gate
        let mut seen_names = BTreeSet::new();
        for &(node_no, pin_no) in &g.map {
            if let Some(sym) = sym_opt {
                if sym.node(node_no).is_none() {
                    issues.push(CompIssue { error: true, gate: Some(g.no), text: format!("Gate {} maps missing node #{}", g.no, node_no) });
                }
            }
            match comp.pin(pin_no) {
                None => issues.push(CompIssue { error: true, gate: Some(g.no), text: format!("Gate {} maps missing pin #{}", g.no, pin_no) }),
                Some(p) => {
                    if !p.name.trim().is_empty() && !seen_names.insert(p.name.clone()) {
                        issues.push(CompIssue { error: true, gate: Some(g.no), text: format!("Gate {} has duplicate pin name '{}'", g.no, p.name) });
                    }
                }
            }
        }
        if let Some(sym) = sym_opt {
            let unmapped: Vec<u32> = sym.nodes.iter().filter(|n| !g.map.iter().any(|m| m.0 == n.no)).map(|n| n.no).collect();
            if !unmapped.is_empty() {
                issues.push(CompIssue { error: false, gate: Some(g.no), text: format!("Gate {} ({}) has unmapped symbol nodes: {:?}", g.no, g.symbol, unmapped) });
            }
        }
        // Check cyclic or dangling master/slave relationships
        for &s in &g.slaves {
            if s == g.no {
                issues.push(CompIssue { error: true, gate: Some(g.no), text: format!("Gate {} lists itself as a slave", g.no) });
            } else if !gate_set.contains(&s) {
                issues.push(CompIssue { error: true, gate: Some(g.no), text: format!("Gate {} lists missing slave gate {}", g.no, s) });
            } else if comp.gate(s).map(|sg| sg.slaves.contains(&g.no) || sg.ref_slots.values().any(|&x| x == g.no)).unwrap_or(false) {
                issues.push(CompIssue { error: true, gate: Some(g.no), text: format!("Cyclic master/slave relationship between gates {} and {}", g.no, s) });
            }
        }
        if comp.is_master(g.no) {
            if let Some(sym) = sym_opt {
                let ref_slots: Vec<u32> = sym.texts.iter().enumerate().filter(|(_, t)| t.ttype == TextType::RefToSlave).map(|(i, _)| i as u32).collect();
                let sp_slots: Vec<u32> = sym.texts.iter().enumerate().filter(|(_, t)| t.ttype == TextType::SlavePin).map(|(i, _)| i as u32).collect();
                let has_mirror = sym.texts.iter().any(|t| t.ttype == TextType::ContactMirror);
                if !g.slaves.is_empty() && ref_slots.is_empty() && !has_mirror {
                    issues.push(CompIssue { error: false, gate: Some(g.no), text: format!("Master gate {} ({}) has slaves but neither RefToSlave nor ContactMirror slots", g.no, g.symbol) });
                }
                let unbound_refs = ref_slots.iter().filter(|slot| !g.ref_slots.contains_key(slot) && g.ref_slots.is_empty() == false).count();
                let unbound_pos = if g.ref_slots.is_empty() { ref_slots.len().saturating_sub(g.slaves.len()) } else { unbound_refs };
                if unbound_pos > 0 {
                    issues.push(CompIssue { error: false, gate: Some(g.no), text: format!("Master gate {} has {} unlinked RefToSlave slot(s)", g.no, unbound_pos) });
                }
                let unbound_sp = sp_slots.iter().filter(|slot| !g.text_pins.contains_key(slot)).count();
                if unbound_sp > 0 {
                    issues.push(CompIssue { error: false, gate: Some(g.no), text: format!("Master gate {} has {} unlinked SlavePin slot(s)", g.no, unbound_sp) });
                }
            }
        } else if comp.master_of(g.no).is_some() {
            if let Some(sym) = sym_opt {
                if !sym.texts.iter().any(|t| t.ttype == TextType::RefToMaster) {
                    issues.push(CompIssue { error: false, gate: Some(g.no), text: format!("Slave gate {} ({}) has no RefToMaster text slot", g.no, g.symbol) });
                }
            }
        }
    }
    issues
}

// ───────────────────────────── Visual Canvas Helpers ─────────────────────────────

fn draw_bezier(painter: &egui::Painter, p0: Pos2, p3: Pos2, stroke: Stroke) {
    let dx = ((p3.x - p0.x).abs() * 0.45).clamp(28.0, 140.0);
    let p1 = pos2(p0.x + dx, p0.y);
    let p2 = pos2(p3.x - dx, p3.y);
    let mut pts = Vec::with_capacity(21);
    for i in 0..=20 {
        let t = i as f32 / 20.0;
        let u = 1.0 - t;
        let x = u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x;
        let y = u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y;
        pts.push(pos2(x, y));
    }
    painter.add(egui::Shape::line(pts, stroke));
}

pub fn draw_symbol_preview(painter: &egui::Painter, rect: Rect, sym: &SymbolDef) {
    painter.rect_filled(rect, 2.0, c32([255, 255, 255]));
    let (lo, hi) = sym.bbox();
    let sw = (hi[0] - lo[0]).max(4.0);
    let sh = (hi[1] - lo[1]).max(4.0);
    let z = ((rect.width() - 16.0) / sw).min((rect.height() - 16.0) / sh).clamp(1.2, 12.0);
    let center = pos2(rect.center().x - (lo[0] + hi[0]) * 0.5 * z, rect.center().y - (lo[1] + hi[1]) * 0.5 * z);
    let mut pen = EguiPen { painter: painter.clone(), origin: center, z, open_ends: false };
    render::draw_symbol_graphics(sym, 0, [0.0, 0.0], &mut pen, render::INK);
    for n in &sym.nodes {
        let sp = pos2(center.x + n.x * z, center.y + n.y * z);
        painter.circle_filled(sp, 2.3, Color32::from_rgb(0, 105, 220));
    }
}

fn mock_slave_ref(k: usize) -> String {
    let sh = 1 + k / 3;
    let zones = ["B2", "C4", "D6", "B5", "C7", "E3"];
    format!("/{}.{}", sh, zones[k % zones.len()])
}

fn resolve_slave_ref_slot(g: &GateDef, sym: &SymbolDef, slot_idx: usize) -> Option<u32> {
    if !g.ref_slots.is_empty() {
        return g.ref_slots.get(&(slot_idx as u32)).copied();
    }
    let k = sym.texts[..slot_idx].iter().filter(|t| t.ttype == TextType::RefToSlave).count();
    g.slaves.get(k).copied()
}

// ───────────────────────────── Builder Workspace UI ─────────────────────────────

impl crate::editor::CompEditor {
    /// Guided, E3-inspired component creation. This replaces the canvas until the user
    /// chooses the graphical editor or direct library save at the final step.
    fn component_creation_ui(
        &mut self,
        ui: &mut egui::Ui,
        lib: &mut Library,
        proj_lib: &Library,
    ) -> EditorAction {
        let Some(mut w) = self.creation.take() else { return EditorAction::None };
        let mut move_step: Option<i8> = None;
        let mut finish: Option<bool> = None; // true = edit graphically, false = save directly
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            ui.heading("Create a component");
            ui.label("Follow the steps to define a schematic component, then choose whether to edit its symbols or save it now.");
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for (step, label) in [
                    (ComponentWizardStep::Type, "1 · Type"),
                    (ComponentWizardStep::Identification, "2 · Identification"),
                    (ComponentWizardStep::Properties, "3 · Properties"),
                    (ComponentWizardStep::Structure, "4 · Structure"),
                    (ComponentWizardStep::Complete, "5 · Complete"),
                ] {
                    let selected = w.step == step;
                    ui.label(if selected { egui::RichText::new(label).strong().color(Color32::from_rgb(35, 105, 180)) } else { egui::RichText::new(label).weak() });
                    ui.add_space(5.0);
                }
            });
            ui.separator();
            egui::Frame::group(ui.style()).show(ui, |ui| {
                match w.step {
                    ComponentWizardStep::Type => {
                        ui.heading("Choose the component type");
                        ui.label("This creator currently supports standard schematic devices and terminals.");
                        ui.add_space(8.0);
                        ui.radio_value(&mut w.component.kind, CompKind::Device, "Standard device — a physical part with one or more schematic symbols");
                        ui.radio_value(&mut w.component.kind, CompKind::Terminal, "Terminal — a terminal component with terminal numbering");
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Cable, connector, busbar, block, assembly and subcircuit creation use different data structures and are not offered here.").small().weak());
                        ui.label(egui::RichText::new("Panel hardware is managed separately in Add-ons ▸ Panel; reusable E3 mounting models and typed slots are a different workflow (G41/G42/G91), not schematic components.").small().weak());
                        ui.label(egui::RichText::new("A Signal Reference is a specialized Ohmline component; create one from the Library’s signal-reference tools rather than this general wizard.").small().weak());
                    }
                    ComponentWizardStep::Identification => {
                        ui.heading("Identification");
                        egui::Grid::new("component_wizard_identification").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                            ui.label("Component name");
                            ui.add(egui::TextEdit::singleline(&mut w.component.name).hint_text("e.g. MOTOR_3PH").desired_width(300.0));
                            ui.end_row();
                            ui.label("Device letter code");
                            ui.add(egui::TextEdit::singleline(&mut w.component.letter_code).hint_text("e.g. M").desired_width(100.0));
                            ui.end_row();
                            ui.label("Version");
                            ui.label("Assigned automatically when saved; each save creates the next library version.");
                            ui.end_row();
                        });
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Choose a new, unused component name. To create a revision of an existing component, open it and use Save Version.").small().weak());
                    }
                    ComponentWizardStep::Properties => {
                        ui.heading("Component properties");
                        egui::Grid::new("component_wizard_properties").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                            ui.label("Description");
                            ui.add(egui::TextEdit::singleline(&mut w.component.description).desired_width(360.0));
                            ui.end_row();
                            ui.label("Part number");
                            ui.add(egui::TextEdit::singleline(&mut w.component.part_number).desired_width(240.0));
                            ui.end_row();
                            ui.label("Manufacturer / supplier");
                            ui.add(egui::TextEdit::singleline(&mut w.component.supplier).desired_width(240.0));
                            ui.end_row();
                            ui.label("Price");
                            ui.add(egui::DragValue::new(&mut w.component.price).speed(0.1).range(0.0..=1_000_000.0));
                            ui.end_row();
                            ui.label("Library classification");
                            ui.add(egui::TextEdit::singleline(&mut w.class_path).hint_text("e.g. Motors / AC").desired_width(300.0));
                            ui.end_row();
                        });
                        ui.separator();
                        ui.strong("Additional attributes");
                        if w.component.attributes.is_empty() {
                            ui.label(egui::RichText::new("None yet. You can add component attributes in the editor after creation.").small().weak());
                        } else {
                            let mut remove = None;
                            for (key, value) in &mut w.component.attributes {
                                ui.horizontal(|ui| {
                                    ui.label(key);
                                    ui.text_edit_singleline(value);
                                    if ui.small_button("×").on_hover_text("Remove attribute").clicked() { remove = Some(key.clone()); }
                                });
                            }
                            if let Some(key) = remove { w.component.attributes.remove(&key); }
                        }
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut w.attribute_name).hint_text("Attribute name").desired_width(150.0));
                            ui.add(egui::TextEdit::singleline(&mut w.attribute_value).hint_text("Value").desired_width(200.0));
                            if ui.button("Add attribute").clicked() && !w.attribute_name.trim().is_empty() {
                                w.component.attributes.insert(w.attribute_name.trim().to_string(), w.attribute_value.clone());
                                w.attribute_name.clear();
                                w.attribute_value.clear();
                            }
                        });
                    }
                    ComponentWizardStep::Structure => {
                        ui.heading("Choose a starting structure");
                        ui.radio_value(&mut w.copy_structure, false, "Start with an empty structure — add symbols and assign pins in the graphical editor");
                        ui.radio_value(&mut w.copy_structure, true, "Copy the symbol and pin structure from an existing component");
                        if w.copy_structure {
                            let mut names: BTreeSet<String> = lib.current_components()
                                .filter(|c| c.kind == w.component.kind && !c.is_symbolic())
                                .map(|c| c.name.clone()).collect();
                            names.extend(proj_lib.current_components()
                                .filter(|c| c.kind == w.component.kind && !c.is_symbolic())
                                .map(|c| c.name.clone()));
                            names.remove(&w.component.name);
                            let selected = w.base_component.clone().unwrap_or_default();
                            egui::ComboBox::from_id_salt("component_wizard_base")
                                .selected_text(if selected.is_empty() { "Select a base component…".into() } else { selected.clone() })
                                .show_ui(ui, |ui| {
                                    for name in &names {
                                        if ui.selectable_label(w.base_component.as_ref() == Some(name), name).clicked() {
                                            w.base_component = Some(name.clone());
                                        }
                                    }
                                });
                            ui.label(egui::RichText::new("Only the schematic pins, symbol gates and assembly parts are copied; the new component’s name and properties remain independent.").small().weak());
                            if names.is_empty() {
                                ui.label("No compatible base component is available in the current library.");
                            }
                        }
                    }
                    ComponentWizardStep::Complete => {
                        ui.heading("Complete");
                        ui.label(format!("{} · {} · {} pin(s) · {} symbol gate(s)",
                            w.component.name,
                            if w.component.kind == CompKind::Terminal { "Terminal" } else { "Standard device" },
                            w.component.pins.len(),
                            w.component.gates.len()));
                        ui.add_space(6.0);
                        ui.label(if w.copy_structure { format!("Structure copied from {}", w.base_component.as_deref().unwrap_or("base component")) } else { "Empty structure — symbols and pins will be added later".to_string() });
                        ui.label("Choose what happens next:");
                        let has_existing_draft = self.draft.as_ref().is_some_and(|draft| {
                            !draft.name.is_empty() && draft.name != "NEW-COMPONENT"
                        });
                        if has_existing_draft && !w.replace_existing_draft {
                            ui.colored_label(Color32::from_rgb(170, 105, 25), format!("The builder currently contains ‘{}’. Starting this component will replace that unsaved draft.", self.draft.as_ref().map(|d| d.name.as_str()).unwrap_or("")));
                            if ui.checkbox(&mut w.confirm_replace, "I understand — replace the current unsaved draft").changed() {
                                w.replace_existing_draft = w.confirm_replace;
                            }
                        }
                        let can_finish = !has_existing_draft || w.replace_existing_draft;
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(can_finish, |ui| {
                                if ui.button("Finish & edit graphically").on_hover_text("Open the component canvas to place symbols, assign pins and link master/slave references").clicked() { finish = Some(true); }
                                if ui.button("Save directly to library").on_hover_text("Save this component without opening the graphical canvas").clicked() { finish = Some(false); }
                            });
                        });
                        ui.label(egui::RichText::new("For a useful schematic component, the graphical editor is usually the next step. Direct save is appropriate for an intentionally empty/dynamic definition.").small().weak());
                    }
                }
            });
            if !w.message.is_empty() {
                ui.add_space(5.0);
                ui.colored_label(Color32::from_rgb(170, 60, 40), &w.message);
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() { move_step = Some(-1); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w.step != ComponentWizardStep::Type && ui.button("Back").clicked() { move_step = Some(-2); }
                    if w.step != ComponentWizardStep::Complete && ui.button("Continue").clicked() { move_step = Some(1); }
                });
            });
        });

        if move_step == Some(-1) {
            self.status = "Component creation cancelled".into();
            return EditorAction::None;
        }
        if move_step == Some(-2) {
            w.message.clear();
            w.step = match w.step {
                ComponentWizardStep::Identification => ComponentWizardStep::Type,
                ComponentWizardStep::Properties => ComponentWizardStep::Identification,
                ComponentWizardStep::Structure => ComponentWizardStep::Properties,
                ComponentWizardStep::Complete => ComponentWizardStep::Structure,
                ComponentWizardStep::Type => ComponentWizardStep::Type,
            };
        } else if move_step == Some(1) {
            w.message.clear();
            if w.step == ComponentWizardStep::Identification {
                let name = w.component.name.trim();
                if name.is_empty() {
                    w.message = "Enter a component name before continuing.".into();
                } else if find_component(lib, proj_lib, name).is_some() {
                    w.message = "That name already exists. Open the component and use Save Version to revise it.".into();
                } else {
                    w.component.name = name.to_string();
                    w.step = ComponentWizardStep::Properties;
                }
            } else if w.step == ComponentWizardStep::Properties {
                w.component.class_path = w.class_path.split('/').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
                if w.component.class_path.is_empty() { w.component.class_path = vec!["User".into()]; }
                w.step = ComponentWizardStep::Structure;
            } else if w.step == ComponentWizardStep::Structure {
                if w.copy_structure {
                    if let Some(base) = w.base_component.as_deref().and_then(|n| find_component(lib, proj_lib, n)) {
                        if base.kind != w.component.kind {
                            w.message = "Choose a base component of the same type.".into();
                        } else {
                            w.apply_base_structure(base);
                            w.step = ComponentWizardStep::Complete;
                        }
                    } else {
                        w.message = "Choose a base component, or select Start with an empty structure.".into();
                    }
                } else {
                    w.component.pins.clear();
                    w.component.gates.clear();
                    w.component.parts.clear();
                    w.base_component = None;
                    w.step = ComponentWizardStep::Complete;
                }
            } else if w.step == ComponentWizardStep::Type {
                w.component.letter_code = match w.component.kind { CompKind::Terminal => "X".into(), CompKind::SignalRef => String::new(), CompKind::Device => "K".into() };
                w.step = ComponentWizardStep::Identification;
            }
        }

        if let Some(edit_graphically) = finish {
            w.component.class_path = w.class_path.split('/').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
            if w.component.class_path.is_empty() { w.component.class_path = vec!["User".into()]; }
            self.class_text = w.component.class_path.join(" / ");
            self.selected = None;
            self.builder.reset_for_component(&w.component);
            self.builder.need_fit = true;
            self.draft = Some(w.component);
            self.builder.mode = BuilderMode::Assemble;
            if edit_graphically {
                self.creation = None;
                self.builder.status = "New component — add symbols, assign pins, then Save Version.".into();
                self.status = self.builder.status.clone();
                return EditorAction::None;
            }
            let result = self.save_builder_component(lib, proj_lib, false).unwrap_or(EditorAction::None);
            self.creation = None;
            return result;
        }

        self.creation = Some(w);
        EditorAction::None
    }

    /// Unified Component Builder + Symbol Editor rendering inside `CompEditor::ui`.
    pub(crate) fn builder_ui(
        &mut self,
        ui: &mut egui::Ui,
        lib: &mut Library,
        proj_lib: &Library,
    ) -> EditorAction {
        if self.creation.is_some() {
            return self.component_creation_ui(ui, lib, proj_lib);
        }
        let mut action = EditorAction::None;
        // Initialize draft if opened without one
        if self.draft.is_none() && self.builder.mode != BuilderMode::SymbolEditor {
            if let Some(first) = all_component_entries(lib, proj_lib).first() {
                self.load_with_fallback(lib, proj_lib, &first.0);
            }
        }
        // Keep `tab` synced for callers/tests inspecting `editor.tab`
        self.tab = if self.builder.mode == BuilderMode::SymbolEditor { 1 } else { 0 };

        // ── Top Bar 1: Component & Mode Controls ──
        let all_comps = all_component_entries(lib, proj_lib);
        let mut act_load_comp: Option<String> = None;
        let mut act_new_comp = false;
        let mut act_dup_comp = false;
        let mut act_save_only = false;
        let mut act_save_update = false;

        let mut back_saved: Option<(String, u32)> = None;
        ui.horizontal_wrapped(|ui| {
            let cur_label = self.draft.as_ref().map(|d| format!("{} (v{})", d.name, d.version)).unwrap_or_else(|| "Select component…".into());
            egui::ComboBox::from_id_salt("cb_pick_comp").width(210.0).selected_text(cur_label).show_ui(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter components…").desired_width(195.0));
                ui.separator();
                let f = self.filter.to_lowercase();
                egui::ScrollArea::vertical().id_salt("cb_pick_scroll").max_height(260.0).show(ui, |ui| {
                    for (n, v, pn, proj_only) in &all_comps {
                        if !f.is_empty() && !text_matches(n, &f) && !text_matches(pn, &f) {
                            continue;
                        }
                        let sel = self.selected.as_deref() == Some(n.as_str());
                        let tag = if *proj_only { format!("{n}  [proj v{v}]") } else { format!("{n}  v{v}") };
                        if ui.selectable_label(sel, tag).on_hover_text(pn).clicked() {
                            act_load_comp = Some(n.clone());
                        }
                    }
                });
            });

            if ui.button("+ New component…").on_hover_text("Open the guided component creation steps").clicked() {
                act_new_comp = true;
            }
            if ui.add_enabled(self.draft.is_some(), egui::Button::new("Duplicate")).on_hover_text("Clone this component under a new name").clicked() {
                act_dup_comp = true;
            }
            if ui.add_enabled(self.draft.is_some(), egui::Button::new("Save Version")).on_hover_text("Save component (and any edited symbols) as the next version in the library").clicked() {
                act_save_only = true;
            }
            if ui.add_enabled(self.draft.is_some(), egui::Button::new("Save & Update Project")).on_hover_text("Save to library and update matching devices placed in the open schematic").clicked() {
                act_save_update = true;
            }

            ui.separator();

            for (m, lbl, tip) in [
                (BuilderMode::Assemble, "Assemble", "Drag symbols from library onto grid, position gates, and edit pins"),
                (BuilderMode::LinkMaster, "Link Master", "Click RefToSlave & SlavePin hotspots on the Master to wire cross-refs and pin numbers"),
                (BuilderMode::SymbolEditor, "Symbol Editor", "Draw or stamp miniature slave graphics inside a symbol"),
            ] {
                if ui.selectable_label(self.builder.mode == m, lbl).on_hover_text(tip).clicked() {
                    if m == BuilderMode::SymbolEditor && self.sym_draft.is_none() {
                        if let Some(sname) = self.builder.sel_gate.and_then(|gn| self.draft.as_ref().and_then(|d| d.gate(gn)).map(|g| g.symbol.clone())) {
                            self.load_sym_with_fallback(lib, proj_lib, &sname);
                        } else if let Some(sn) = all_symbol_names_and_meta(lib, proj_lib).first().map(|s| s.0.clone()) {
                            self.load_sym_with_fallback(lib, proj_lib, &sn);
                        } else {
                            self.new_empty_symbol();
                        }
                    }
                    self.builder.mode = m;
                    self.builder.link_arm = LinkArm::None;
                    self.builder.stamp_arm = false;
                }
            }

            if let Some(back_gate) = self.builder.return_to_comp {
                if self.builder.mode == BuilderMode::SymbolEditor {
                    if ui.button("← Back to Component").on_hover_text("Apply symbol edits in memory and return to the Component Builder canvas").clicked() {
                        back_saved = self.apply_sym_draft_to_lib(lib);
                        self.builder.mode = if self.draft.as_ref().map(|d| d.is_master(back_gate)).unwrap_or(false) {
                            BuilderMode::LinkMaster
                        } else {
                            BuilderMode::Assemble
                        };
                        self.builder.return_to_comp = None;
                        self.builder.stamp_arm = false;
                    }
                }
            }
        });

        // Execute top-bar actions cleanly
        if let Some(name) = act_load_comp {
            self.load_with_fallback(lib, proj_lib, &name);
        }
        if act_new_comp {
            self.creation = Some(ComponentWizardState::default());
        }
        if self.creation.is_some() {
            return self.component_creation_ui(ui, lib, proj_lib);
        }
        if act_dup_comp {
            if let Some(mut c) = self.draft.clone() {
                let base = format!("{}-COPY", c.name);
                let mut cand = base.clone();
                let mut k = 2;
                while find_component(lib, proj_lib, &cand).is_some() {
                    cand = format!("{base}-{k}");
                    k += 1;
                }
                c.name = cand;
                c.version = 0;
                self.selected = None;
                self.builder.reset_for_component(&c);
                self.builder.status = format!("Duplicated as '{}' (unsaved)", c.name);
                self.draft = Some(c);
            }
        }
        if act_save_only || act_save_update {
            if let Some(act) = self.save_builder_component(lib, proj_lib, act_save_update) {
                action = act;
            }
        }
        // the symbol edits taken back to the component are in the library: store it
        if let Some((n, v)) = back_saved {
            if action_is_none(&action) {
                action = EditorAction::Saved(n, v);
            }
        }

        // Branch cleanly into Symbol Editor mode (preserving back-to-component & stamping!)
        if self.builder.mode == BuilderMode::SymbolEditor {
            ui.separator();
            if let Some((saved_sym, v)) = self.symbols_ui_with_fallback(ui, lib, proj_lib) {
                if action_is_none(&action) {
                    action = EditorAction::Saved(saved_sym, v);
                }
            }
            return action;
        }

        // ── Top Bar 2: Canvas Tools, Undo/Redo, Simulate & Validation Pill ──
        let Some(mut d) = self.draft.take() else {
            ui.centered_and_justified(|ui| {
                ui.label("Select a component above or click '+ New' to start assembling symbols visually.");
            });
            return action;
        };
        auto_layout_gates(&mut d, |s| find_symbol(lib, proj_lib, self.sym_draft.as_ref(), s));
        let issues = validate_component(&d, |s| find_symbol(lib, proj_lib, self.sym_draft.as_ref(), s));
        let n_err = issues.iter().filter(|i| i.error).count();
        let n_warn = issues.iter().filter(|i| !i.error).count();

        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.builder.show_grid, "Grid");
            ui.label("Snap:");
            egui::ComboBox::from_id_salt("cb_snap").width(58.0).selected_text(format!("{:.0}mm", self.builder.snap_mm)).show_ui(ui, |ui| {
                for mm in [1.0_f32, 2.0, 4.0] {
                    ui.selectable_value(&mut self.builder.snap_mm, mm, format!("{mm:.0} mm"));
                }
            });
            if ui.button("Fit").on_hover_text("Zoom & pan to fit all symbols in view").clicked() {
                self.builder.need_fit = true;
            }
            if ui.button("Auto-Arrange").on_hover_text("Arrange masters on the left and slaves in neat columns on the right").clicked() {
                self.builder.push_undo(&d);
                relayout_all_gates(&mut d, |s| find_symbol(lib, proj_lib, self.sym_draft.as_ref(), s));
                self.builder.need_fit = true;
            }
            ui.separator();
            ui.checkbox(&mut self.builder.simulate_refs, "Simulate Refs")
                .on_hover_text("Preview realistic schematic device tag, live SlavePin numbers, ContactMirror, and cross-references");
            ui.separator();
            if ui.add_enabled(!self.builder.undo_stack.is_empty(), egui::Button::new("Undo")).clicked() {
                if self.builder.undo(&mut d) {
                    self.builder.status = "Undid component change".into();
                    self.builder.forget_transient(&d);
                    self.class_text = d.class_path.join(" / ");
                }
            }
            if ui.add_enabled(!self.builder.redo_stack.is_empty(), egui::Button::new("Redo")).clicked() {
                if self.builder.redo(&mut d) {
                    self.builder.status = "Redid component change".into();
                    self.builder.forget_transient(&d);
                    self.class_text = d.class_path.join(" / ");
                }
            }
            ui.separator();
            let (v_lbl, v_col) = if n_err > 0 {
                (format!("✕ {n_err} error(s), {n_warn} warn"), Color32::from_rgb(190, 40, 40))
            } else if n_warn > 0 {
                (format!("⚠ {n_warn} warning(s)"), Color32::from_rgb(175, 110, 0))
            } else {
                ("✓ Valid (0 issues)".into(), Color32::from_rgb(20, 130, 60))
            };
            if ui.button(egui::RichText::new(v_lbl).color(v_col).strong()).clicked() {
                self.builder.right_tab = RightTab::Validate;
            }
            if self.builder.link_arm != LinkArm::None {
                ui.separator();
                let arm_msg = match &self.builder.link_arm {
                    LinkArm::RefSlot { master, slot } => format!("Linking Master G{master} RefToSlave slot #{slot} → click a Slave gate on canvas"),
                    LinkArm::PinSlot { master, slot } => format!("Linking Master G{master} SlavePin slot #{slot} → click a Slave Pin on canvas"),
                    LinkArm::AttachMaster { master } => format!("Attaching slave to Master G{master} → click any Slave gate"),
                    LinkArm::None => String::new(),
                };
                ui.colored_label(Color32::from_rgb(0, 95, 195), arm_msg);
                if ui.small_button("Cancel").clicked() {
                    self.builder.link_arm = LinkArm::None;
                }
            }
        });
        ui.separator();

        // ── Bottom Status Strip ──
        egui::Panel::bottom("cb_status_bar").exact_size(22.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&self.builder.status).small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(format!("{} gates · {} pins · Zoom {:.0}%", d.gates.len(), d.pins.len(), self.builder.zoom * 15.0)).small().weak());
                });
            });
        });

        // ── Left Dock: Symbol Library Browser + Drag & Drop + Preview ──
        egui::Panel::left("cb_left_symbols")
            .default_size(235.0)
            .min_size(190.0)
            .resizable(true)
            .show(ui, |ui| {
                self.draw_builder_left_dock(ui, &mut d, lib, proj_lib);
            });

        // ── Right Dock: 4-Tab Contextual Inspector ──
        let mut jump_edit_sym: Option<(String, Option<u32>, bool)> = None;
        egui::Panel::right("cb_right_inspector")
            .default_size(315.0)
            .min_size(265.0)
            .resizable(true)
            .show(ui, |ui| {
                self.draw_builder_right_dock(ui, &mut d, lib, proj_lib, &issues, &mut jump_edit_sym);
            });

        // ── Central Grid Canvas ──
        egui::CentralPanel::default().show(ui, |ui| {
            self.draw_builder_canvas(ui, &mut d, lib, proj_lib, &mut jump_edit_sym);
        });

        // Paint dragged symbol ghost across dialog panels while dragging from left dock
        if let Some(ref sym_name) = self.builder.dragging_sym {
            if let Some(pos) = ui.ctx().input(|i| i.pointer.hover_pos()) {
                let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("cb_drag_ghost")));
                let bx = Rect::from_center_size(pos + vec2(12.0, 12.0), vec2(130.0, 26.0));
                lp.rect_filled(bx, 4.0, Color32::from_rgba_unmultiplied(28, 90, 165, 220));
                lp.text(bx.center(), Align2::CENTER_CENTER, format!("+ {sym_name}"), FontId::proportional(11.5), Color32::WHITE);
            }
            if ui.ctx().input(|i| !i.pointer.any_down()) {
                self.builder.dragging_sym = None;
            }
        }

        if let Some((sn, ret_gate, stamp_tab)) = jump_edit_sym {
            self.load_sym_with_fallback(lib, proj_lib, &sn);
            self.builder.return_to_comp = ret_gate;
            self.builder.mode = BuilderMode::SymbolEditor;
            self.tab = 1;
            if stamp_tab {
                self.builder.stamp_slave_gate = d.gates.iter().find(|g| !d.is_master(g.no) && !g.map.is_empty()).map(|g| g.no);
                // open on the Stamp Slaves tab, not on the tab used last
                self.sym_right_tab = 0;
            }
        }

        self.draft = Some(d);
        action
    }

    fn draw_builder_left_dock(
        &mut self,
        ui: &mut egui::Ui,
        comp: &mut ComponentDef,
        lib: &Library,
        proj_lib: &Library,
    ) {
        ui.strong("Symbol Library");
        ui.label(egui::RichText::new("Drag a symbol onto the canvas or double-click to add").small().weak());
        ui.add(egui::TextEdit::singleline(&mut self.builder.lib_sym_filter).hint_text("Search symbols…").desired_width(f32::INFINITY));
        ui.separator();

        let all_syms = all_symbol_names_and_meta(lib, proj_lib);
        let f = self.builder.lib_sym_filter.to_lowercase();
        let mut by_class: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for (n, cls, desc) in all_syms {
            if !f.is_empty() && !text_matches(&n, &f) && !text_matches(&desc, &f) && !text_matches(&cls, &f) {
                continue;
            }
            let c = if cls.is_empty() { "General".into() } else { cls };
            by_class.entry(c).or_default().push((n, desc));
        }

        let preview_h = 138.0_f32;
        let list_h = (ui.available_height() - preview_h).max(120.0);
        egui::ScrollArea::vertical().id_salt("cb_sym_lib_scroll").max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
            for (cls, items) in by_class {
                let default_open = !f.is_empty() || cls != "E3 import";
                egui::CollapsingHeader::new(format!("{cls} ({})", items.len())).default_open(default_open).show(ui, |ui| {
                    for (sname, sdesc) in items {
                        let picked = self.builder.lib_sym_pick.as_deref() == Some(sname.as_str());
                        let r = ui.add(egui::Label::new(egui::RichText::new(&sname).size(11.5).color(if picked { Color32::from_rgb(0, 95, 190) } else { ui.visuals().text_color() })).sense(Sense::click_and_drag()));
                        if r.clicked() {
                            self.builder.lib_sym_pick = Some(sname.clone());
                        }
                        if r.drag_started() {
                            self.builder.lib_sym_pick = Some(sname.clone());
                            self.builder.dragging_sym = Some(sname.clone());
                        }
                        if r.double_clicked() {
                            if let Some(sym) = find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &sname) {
                                self.builder.push_undo(comp);
                                let new_no = add_gate_from_symbol(comp, sym, [0.0, 0.0]);
                                if let Some(g) = comp.gates.iter_mut().find(|g| g.no == new_no) {
                                    g.editor_pos = None;
                                }
                                auto_layout_gates(comp, |s| find_symbol(lib, proj_lib, self.sym_draft.as_ref(), s));
                                self.builder.sel_gate = Some(new_no);
                                self.builder.need_fit = true;
                                self.builder.status = format!("Added Gate {new_no} ({sname})");
                            }
                        }
                        if !sdesc.is_empty() {
                            r.on_hover_text(sdesc);
                        }
                    }
                });
            }
        });

        ui.separator();
        // Fixed bottom symbol preview card
        egui::Frame::group(ui.style()).show(ui, |ui| {
            let pick = self.builder.lib_sym_pick.clone();
            if let Some(sname) = pick {
                if let Some(sym) = find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &sname) {
                    ui.horizontal(|ui| {
                        ui.strong(&sym.name);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("+ Add").clicked() {
                                self.builder.push_undo(comp);
                                let new_no = add_gate_from_symbol(comp, sym, [0.0, 0.0]);
                                if let Some(g) = comp.gates.iter_mut().find(|g| g.no == new_no) {
                                    g.editor_pos = None;
                                }
                                auto_layout_gates(comp, |s| find_symbol(lib, proj_lib, self.sym_draft.as_ref(), s));
                                self.builder.sel_gate = Some(new_no);
                                self.builder.need_fit = true;
                            }
                        });
                    });
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(80.0), 74.0), Sense::hover());
                    draw_symbol_preview(&ui.painter_at(rect), rect, sym);
                    let mut tags = vec![format!("{} pin(s)", sym.nodes.len())];
                    if sym.texts.iter().any(|t| t.ttype == TextType::RefToSlave) {
                        tags.push("RefToSlave".into());
                    }
                    if sym.texts.iter().any(|t| t.ttype == TextType::SlavePin) {
                        tags.push("SlavePin".into());
                    }
                    if sym.texts.iter().any(|t| t.ttype == TextType::RefToMaster) {
                        tags.push("RefToMaster".into());
                    }
                    if sym.texts.iter().any(|t| t.ttype == TextType::ContactMirror) {
                        tags.push("Mirror".into());
                    }
                    ui.label(egui::RichText::new(tags.join(" · ")).small().weak());
                }
            } else {
                ui.label(egui::RichText::new("Click any symbol to preview its pins & text slots.").small().weak());
            }
        });
    }

    fn draw_builder_right_dock(
        &mut self,
        ui: &mut egui::Ui,
        comp: &mut ComponentDef,
        lib: &Library,
        proj_lib: &Library,
        issues: &[CompIssue],
        jump_edit_sym: &mut Option<(String, Option<u32>, bool)>,
    ) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.builder.right_tab, RightTab::Component, "Component");
            ui.selectable_value(&mut self.builder.right_tab, RightTab::GatePins, "Gate & Pins");
            ui.selectable_value(&mut self.builder.right_tab, RightTab::MasterLinks, "Master Links");
            ui.selectable_value(&mut self.builder.right_tab, RightTab::Validate, format!("Validate ({})", issues.len()));
        });
        ui.separator();

        let steps = self.builder.inspector_begin(comp);
        egui::ScrollArea::vertical().id_salt("cb_right_scroll").auto_shrink([false, false]).show(ui, |ui| match self.builder.right_tab {
            RightTab::Component => self.draw_inspector_component(ui, comp),
            RightTab::GatePins => self.draw_inspector_gate_pins(ui, comp, lib, proj_lib, jump_edit_sym),
            RightTab::MasterLinks => self.draw_inspector_master_links(ui, comp, lib, proj_lib, jump_edit_sym),
            RightTab::Validate => self.draw_inspector_validate(ui, comp, issues),
        });
        // a text field with focus or a value being dragged is still the same edit
        let editing = ui.ctx().memory(|m| m.focused().is_some()) || ui.ctx().dragged_id().is_some();
        self.builder.inspector_end(comp, steps, editing);
    }

    fn draw_inspector_component(&mut self, ui: &mut egui::Ui, d: &mut ComponentDef) {
        ui.strong("Component Identity & BOM");
        egui::Grid::new("cb_id_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Name (code):");
            ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(175.0));
            ui.end_row();
            ui.label("Article No.:");
            ui.add(egui::TextEdit::singleline(&mut d.part_number).desired_width(175.0));
            ui.end_row();
            ui.label("Supplier:");
            ui.add(egui::TextEdit::singleline(&mut d.supplier).desired_width(175.0));
            ui.end_row();
            ui.label("Description:");
            ui.add(egui::TextEdit::singleline(&mut d.description).desired_width(175.0));
            ui.end_row();
            ui.label("Letter code:");
            ui.add(egui::TextEdit::singleline(&mut d.letter_code).desired_width(80.0));
            ui.end_row();
            ui.label("Class (A / B):");
            ui.add(egui::TextEdit::singleline(&mut self.class_text).desired_width(175.0));
            ui.end_row();
            ui.label("Kind:");
            egui::ComboBox::from_id_salt("cb_kind").selected_text(format!("{:?}", d.kind)).show_ui(ui, |ui| {
                ui.selectable_value(&mut d.kind, CompKind::Device, "Device");
                ui.selectable_value(&mut d.kind, CompKind::Terminal, "Terminal");
                ui.selectable_value(&mut d.kind, CompKind::SignalRef, "SignalRef");
            });
            ui.end_row();
            ui.label("Unit price:");
            ui.add(egui::DragValue::new(&mut d.price).speed(0.1).range(0.0..=1.0e6));
            ui.end_row();
        });

        ui.collapsing(format!("Translations ({})", d.descriptions.len()), |ui| {
            let mut drop = None;
            egui::Grid::new("cb_desc_tr").num_columns(3).show(ui, |ui| {
                for (lang, text) in d.descriptions.iter_mut() {
                    ui.label(lang.as_str());
                    ui.add(egui::TextEdit::singleline(text).desired_width(150.0));
                    if ui.small_button("✕").clicked() {
                        drop = Some(lang.clone());
                    }
                    ui.end_row();
                }
            });
            if let Some(l) = drop {
                d.descriptions.remove(&l);
            }
            let key = ui.make_persistent_id("cb_new_lang");
            let mut nl: String = ui.data_mut(|m| m.get_temp(key).unwrap_or_default());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut nl).hint_text("lang e.g. de").desired_width(90.0));
                if ui.button("Add").clicked() && !nl.trim().is_empty() {
                    d.descriptions.entry(nl.trim().to_lowercase()).or_default();
                    nl.clear();
                }
            });
            ui.data_mut(|m| m.insert_temp(key, nl));
        });

        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Picture:");
            if let Some(pic) = &d.picture {
                ui.label(format!("{}×{}", pic.width, pic.height));
                if ui.small_button("Clear").clicked() {
                    d.picture = None;
                    d.image_path.clear();
                }
            } else {
                ui.weak("none");
            }
            #[cfg(target_arch = "wasm32")]
            if ui.small_button("Load PNG…").clicked() {
                crate::web::pick_png(crate::web::PngTarget::ComponentPicture);
            }
            #[cfg(not(target_arch = "wasm32"))]
            if ui.small_button("Load PNG…").clicked() {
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
        ui.strong(format!("Attributes ({})", d.attributes.len()));
        let mut remove = None;
        egui::Grid::new("cb_attr").striped(true).num_columns(3).show(ui, |ui| {
            let keys: Vec<String> = d.attributes.keys().cloned().collect();
            for k in keys {
                ui.label(&k);
                if let Some(v) = d.attributes.get_mut(&k) {
                    ui.add(egui::TextEdit::singleline(v).desired_width(115.0));
                }
                if ui.small_button("✕").clicked() {
                    remove = Some(k.clone());
                }
                ui.end_row();
            }
            ui.add(egui::TextEdit::singleline(&mut self.new_attr.0).hint_text("Key").desired_width(90.0));
            ui.add(egui::TextEdit::singleline(&mut self.new_attr.1).hint_text("Value").desired_width(115.0));
            if ui.button("Add").clicked() && !self.new_attr.0.trim().is_empty() {
                d.attributes.insert(self.new_attr.0.trim().to_string(), self.new_attr.1.clone());
                self.new_attr = Default::default();
            }
            ui.end_row();
        });
        if let Some(k) = remove {
            d.attributes.remove(&k);
        }
    }

    fn draw_inspector_gate_pins(
        &mut self,
        ui: &mut egui::Ui,
        comp: &mut ComponentDef,
        lib: &Library,
        proj_lib: &Library,
        jump_edit_sym: &mut Option<(String, Option<u32>, bool)>,
    ) {
        let sel_no = self.builder.sel_gate.filter(|gn| comp.gate(*gn).is_some()).or_else(|| comp.gates.first().map(|g| g.no));
        self.builder.sel_gate = sel_no;

        if let Some(gno) = sel_no {
            let Some(gi) = comp.gates.iter().position(|g| g.no == gno) else { return };
            let cur_sym = comp.gates[gi].symbol.clone();
            let sym_list = all_symbol_names_and_meta(lib, proj_lib);

            ui.horizontal(|ui| {
                ui.strong(format!("Gate {gno}"));
                egui::ComboBox::from_id_salt("cb_sel_gate").width(155.0).selected_text(&cur_sym).show_ui(ui, |ui| {
                    for g in &comp.gates {
                        let tag = if comp.is_master(g.no) { format!("G{} · {} [M]", g.no, g.symbol) } else { format!("G{} · {}", g.no, g.symbol) };
                        if ui.selectable_label(g.no == gno, tag).clicked() {
                            self.builder.sel_gate = Some(g.no);
                        }
                    }
                });
            });

            let mut new_sym = cur_sym.clone();
            ui.horizontal(|ui| {
                ui.label("Symbol:");
                egui::ComboBox::from_id_salt("cb_gate_sym").width(145.0).selected_text(&new_sym).show_ui(ui, |ui| {
                    for (sn, _, _) in &sym_list {
                        ui.selectable_value(&mut new_sym, sn.clone(), sn);
                    }
                });
                if ui.small_button("Edit…").clicked() {
                    *jump_edit_sym = Some((cur_sym.clone(), Some(gno), false));
                }
            });
            if new_sym != cur_sym {
                self.builder.push_undo(comp);
                comp.gates[gi].symbol = new_sym;
            }

            let mut is_m = comp.is_master(gno);
            let mut deleted = false;
            ui.horizontal(|ui| {
                if ui.checkbox(&mut is_m, "Master Gate").on_hover_text("Master gates cross-reference slaves and can host RefToSlave / SlavePin graphics").changed() {
                    self.builder.push_undo(comp);
                    set_gate_master(comp, gno, is_m);
                    if is_m {
                        self.builder.active_master = Some(gno);
                    }
                }
                if ui.small_button("Duplicate").on_hover_text("Duplicate this gate with incremented pin numbers").clicked() {
                    self.builder.push_undo(comp);
                    let sym_ref = find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &comp.gates[gi].symbol);
                    if let Some(dno) = duplicate_gate(comp, gno, sym_ref) {
                        self.builder.sel_gate = Some(dno);
                    }
                }
                if ui.small_button("Delete").clicked() {
                    self.builder.push_undo(comp);
                    remove_gate(comp, gno);
                    self.builder.sel_gate = comp.gates.first().map(|g| g.no);
                    self.builder.link_arm = LinkArm::None;
                    self.builder.auto_bind_offer = None;
                    self.builder.inline_pin = None;
                    self.builder.gate_drag = None;
                    deleted = true;
                }
            });
            if deleted {
                return;
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.strong("Pin Mapping & Names");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("1/2…").clicked() {
                        self.builder.push_undo(comp);
                        renumber_gate_pins_preset(comp, gno, PinPreset::Sequential);
                    }
                    if ui.small_button("A1/A2").clicked() {
                        self.builder.push_undo(comp);
                        renumber_gate_pins_preset(comp, gno, PinPreset::Coil);
                    }
                    if ui.small_button("11/12/14").clicked() {
                        self.builder.push_undo(comp);
                        renumber_gate_pins_preset(comp, gno, PinPreset::ContactCo);
                    }
                    if ui.small_button("11/12").clicked() {
                        self.builder.push_undo(comp);
                        renumber_gate_pins_preset(comp, gno, PinPreset::ContactNc);
                    }
                    if ui.small_button("13/14").clicked() {
                        self.builder.push_undo(comp);
                        renumber_gate_pins_preset(comp, gno, PinPreset::ContactNo);
                    }
                });
            });

            let sym_opt = find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &comp.gates[gi].symbol);
            let node_nos: Vec<u32> = sym_opt.map(|s| s.nodes.iter().map(|n| n.no).collect()).unwrap_or_default();
            if node_nos.is_empty() {
                ui.label(egui::RichText::new("This symbol has 0 electrical connection points (overview / graphics gate).").small().weak());
            } else {
                egui::Grid::new("cb_gate_pins_tbl").striped(true).num_columns(3).show(ui, |ui| {
                    ui.strong("Node");
                    ui.strong("Pin Name");
                    ui.strong("Pin #");
                    ui.end_row();
                    for node_no in node_nos {
                        let mapped_pno = comp.gates[gi].map.iter().find(|m| m.0 == node_no).map(|m| m.1);
                        ui.label(format!("#{node_no}"));
                        if let Some(pno) = mapped_pno {
                            if let Some(pin) = comp.pins.iter_mut().find(|p| p.no == pno) {
                                ui.add(egui::TextEdit::singleline(&mut pin.name).desired_width(80.0));
                            } else {
                                ui.label("—");
                            }
                            let mut swap_pno = pno;
                            let all_pins: Vec<(u32, String)> = comp.pins.iter().map(|p| (p.no, p.name.clone())).collect();
                            egui::ComboBox::from_id_salt(("cb_pno", gno, node_no)).width(85.0).selected_text(format!("pin #{pno}")).show_ui(ui, |ui| {
                                for (apno, apname) in all_pins {
                                    ui.selectable_value(&mut swap_pno, apno, format!("#{apno} ({apname})"));
                                }
                            });
                            if swap_pno != pno {
                                self.builder.push_undo(comp);
                                comp.gates[gi].map.retain(|m| m.0 != node_no);
                                comp.gates[gi].map.push((node_no, swap_pno));
                                comp.gates[gi].map.sort();
                            }
                        } else {
                            ui.weak("Unmapped");
                            if ui.small_button("+ Map Pin").clicked() {
                                self.builder.push_undo(comp);
                                let new_pno = comp.pins.iter().map(|p| p.no).max().unwrap_or(0) + 1;
                                let existing: BTreeSet<String> = comp.pins.iter().map(|p| p.name.clone()).collect();
                                let name = next_unique_pin_name(&existing, new_pno);
                                comp.pins.push(PinDef { no: new_pno, name });
                                comp.gates[gi].map.push((node_no, new_pno));
                                comp.gates[gi].map.sort();
                            }
                        }
                        ui.end_row();
                    }
                });
            }
        } else {
            ui.weak("No gates in component yet.");
        }

        ui.separator();
        let undrawn: Vec<(u32, String)> = comp.undrawn_pins().into_iter().map(|p| (p.no, p.name.clone())).collect();
        ui.horizontal(|ui| {
            ui.strong(format!("Spare / Undrawn Pins ({})", undrawn.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("+ Spare Pin").clicked() {
                    self.builder.push_undo(comp);
                    let no = comp.pins.iter().map(|p| p.no).max().unwrap_or(0) + 1;
                    let existing: BTreeSet<String> = comp.pins.iter().map(|p| p.name.clone()).collect();
                    let name = next_unique_pin_name(&existing, no);
                    comp.pins.push(PinDef { no, name });
                }
            });
        });
        if !undrawn.is_empty() {
            let mut del_pin = None;
            ui.horizontal_wrapped(|ui| {
                for (pno, _) in &undrawn {
                    if let Some(p) = comp.pins.iter_mut().find(|p| p.no == *pno) {
                        ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(40.0));
                        if ui.small_button("✕").clicked() {
                            del_pin = Some(*pno);
                        }
                    }
                }
            });
            if let Some(pno) = del_pin {
                self.builder.push_undo(comp);
                comp.pins.retain(|p| p.no != pno);
            }
        }
    }

    fn draw_inspector_master_links(
        &mut self,
        ui: &mut egui::Ui,
        comp: &mut ComponentDef,
        lib: &Library,
        proj_lib: &Library,
        jump_edit_sym: &mut Option<(String, Option<u32>, bool)>,
    ) {
        let masters: Vec<u32> = comp.gates.iter().filter(|g| comp.is_master(g.no)).map(|g| g.no).collect();
        if masters.is_empty() {
            ui.label("No Master gate assigned yet.");
            if let Some(gno) = self.builder.sel_gate.filter(|gn| comp.gate(*gn).is_some()) {
                if ui.button(format!("Assign Gate {gno} as Master")).clicked() {
                    self.builder.push_undo(comp);
                    set_gate_master(comp, gno, true);
                    self.builder.active_master = Some(gno);
                    self.builder.mode = BuilderMode::LinkMaster;
                }
            }
            return;
        }

        let m_no = self.builder.active_master.filter(|m| masters.contains(m)).unwrap_or(masters[0]);
        self.builder.active_master = Some(m_no);
        ui.horizontal(|ui| {
            ui.strong("Active Master:");
            egui::ComboBox::from_id_salt("cb_active_master").width(175.0).selected_text(format!("Gate {m_no}")).show_ui(ui, |ui| {
                for &mno in &masters {
                    let symn = comp.gate(mno).map(|g| g.symbol.as_str()).unwrap_or("");
                    if ui.selectable_label(mno == m_no, format!("G{mno} · {symn}")).clicked() {
                        self.builder.active_master = Some(mno);
                    }
                }
            });
        });

        let Some(mg) = comp.gate(m_no).cloned() else { return };
        let m_sym_opt = find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &mg.symbol).cloned();

        // CTA button to stamp slaves into Master graphics
        if ui.button("Stamp Slave Graphics onto Master →").on_hover_text("Open the Master symbol in Symbol Editor with 1-click slave graphic stamping").clicked() {
            *jump_edit_sym = Some((mg.symbol.clone(), Some(m_no), true));
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.strong(format!("Attached Slaves ({})", mg.slaves.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Link on Canvas").clicked() {
                    self.builder.mode = BuilderMode::LinkMaster;
                    self.builder.link_arm = LinkArm::AttachMaster { master: m_no };
                }
            });
        });
        let unassigned: Vec<u32> = comp.gates.iter().filter(|g| g.no != m_no && !mg.slaves.contains(&g.no) && !comp.is_master(g.no)).map(|g| g.no).collect();
        if !unassigned.is_empty() {
            let mut pick_attach: Option<u32> = None;
            egui::ComboBox::from_id_salt("cb_attach_slave").width(220.0).selected_text("+ Attach slave gate…").show_ui(ui, |ui| {
                for s in &unassigned {
                    let sg = comp.gate(*s).unwrap();
                    let pins: Vec<String> = sg.map.iter().filter_map(|&(_, pno)| comp.pin(pno).map(|p| p.name.clone())).collect();
                    if ui.selectable_label(false, format!("G{s} · {} ({})", sg.symbol, pins.join("/"))).clicked() {
                        pick_attach = Some(*s);
                    }
                }
            });
            if let Some(s) = pick_attach {
                self.builder.push_undo(comp);
                attach_slave_to_master(comp, m_no, s);
            }
        }
        let mut reorder: Option<(usize, isize)> = None;
        let mut detach: Option<u32> = None;
        for (idx, &sno) in mg.slaves.iter().enumerate() {
            let s_label = comp.gate(sno).map(|sg| {
                let pins: Vec<String> = sg.map.iter().filter_map(|&(_, p)| comp.pin(p).map(|x| x.name.clone())).collect();
                format!("G{sno} · {} ({})", sg.symbol, pins.join("/"))
            }).unwrap_or_else(|| format!("G{sno}"));
            ui.horizontal(|ui| {
                ui.label(format!("{}.", idx + 1));
                ui.label(s_label);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("✕").clicked() {
                        detach = Some(sno);
                    }
                    if idx + 1 < mg.slaves.len() && ui.small_button("↓").clicked() {
                        reorder = Some((idx, 1));
                    }
                    if idx > 0 && ui.small_button("↑").clicked() {
                        reorder = Some((idx, -1));
                    }
                });
            });
        }
        if let Some((idx, delta)) = reorder {
            self.builder.push_undo(comp);
            if let Some(m) = comp.gates.iter_mut().find(|g| g.no == m_no) {
                let to = (idx as isize + delta) as usize;
                m.slaves.swap(idx, to);
            }
        }
        if let Some(sno) = detach {
            self.builder.push_undo(comp);
            detach_slave_from_master(comp, m_no, sno);
        }

        // RefToSlave Slots Mapper
        if let Some(ref m_sym) = m_sym_opt {
            let ref_slots: Vec<u32> = m_sym.texts.iter().enumerate().filter(|(_, t)| t.ttype == TextType::RefToSlave).map(|(i, _)| i as u32).collect();
            let sp_slots: Vec<u32> = m_sym.texts.iter().enumerate().filter(|(_, t)| t.ttype == TextType::SlavePin).map(|(i, _)| i as u32).collect();

            ui.separator();
            ui.strong(format!("Master RefToSlave Slots ({})", ref_slots.len()));
            if ref_slots.is_empty() {
                ui.weak("No RefToSlave text slots on Master symbol yet — stamp slaves or add RefToSlave slots in Symbol Editor.");
            } else {
                let mut set_ref: Option<(u32, Option<u32>)> = None;
                let mut do_autobind: Option<(u32, u32)> = None;
                for &slot in &ref_slots {
                    let cur_s = mg.ref_slots.get(&slot).copied();
                    let armed = matches!(self.builder.link_arm, LinkArm::RefSlot { master, slot: sl } if master == m_no && sl == slot);
                    ui.horizontal(|ui| {
                        ui.monospace(format!("#{slot}"));
                        let lbl = cur_s.map(|s| format!("→ G{s}")).unwrap_or_else(|| "Unlinked".into());
                        egui::ComboBox::from_id_salt(("cb_rs", m_no, slot)).width(115.0).selected_text(lbl).show_ui(ui, |ui| {
                            if ui.selectable_label(cur_s.is_none(), "— Unlinked —").clicked() {
                                set_ref = Some((slot, None));
                            }
                            for g in &comp.gates {
                                if g.no != m_no {
                                    let pins: Vec<String> = g.map.iter().filter_map(|&(_, p)| comp.pin(p).map(|x| x.name.clone())).collect();
                                    if ui.selectable_label(cur_s == Some(g.no), format!("G{} · {} ({})", g.no, g.symbol, pins.join("/"))).clicked() {
                                        set_ref = Some((slot, Some(g.no)));
                                    }
                                }
                            }
                        });
                        if ui.selectable_label(armed, "Pick").on_hover_text("Click a Slave gate on canvas to link this RefToSlave slot").clicked() {
                            self.builder.mode = BuilderMode::LinkMaster;
                            self.builder.link_arm = LinkArm::RefSlot { master: m_no, slot };
                        }
                        if let Some(sgno) = cur_s {
                            if !sp_slots.is_empty() && ui.small_button("Pins").on_hover_text("Auto-bind nearest SlavePin slots on Master to this slave's pins").clicked() {
                                do_autobind = Some((slot, sgno));
                            }
                        }
                    });
                }
                if let Some((slot, target)) = set_ref {
                    self.builder.push_undo(comp);
                    match target {
                        Some(sg) => {
                            link_ref_slot(comp, m_no, slot, sg);
                            let n = auto_bind_nearest_slave_pins(comp, m_sym, m_no, slot, sg, false);
                            self.builder.auto_bind_offer = if n > 0 {
                                Some(AutoBindOffer { master_gate: m_no, ref_slot: slot, slave_gate: sg, count: n, flipped: false })
                            } else {
                                None
                            };
                        }
                        None => unlink_ref_slot(comp, m_no, slot),
                    }
                }
                if let Some((slot, sgno)) = do_autobind {
                    self.builder.push_undo(comp);
                    let n = auto_bind_nearest_slave_pins(comp, m_sym, m_no, slot, sgno, false);
                    self.builder.status = format!("Auto-bound {n} SlavePin slot(s) for Gate {sgno}");
                }
            }

            ui.separator();
            ui.strong(format!("Master SlavePin Slots ({})", sp_slots.len()));
            if sp_slots.is_empty() {
                ui.weak("No SlavePin slots on Master symbol yet.");
            } else {
                // Build option list: every mapped (pin_no, gate_no, pin_name) across slaves
                let mut pin_opts: Vec<(u32, String)> = Vec::new();
                for g in &comp.gates {
                    if g.no == m_no {
                        continue;
                    }
                    for &(_, pno) in &g.map {
                        if let Some(p) = comp.pin(pno) {
                            pin_opts.push((pno, format!("G{}: {} (#{})", g.no, p.name, pno)));
                        }
                    }
                }
                let mut set_tp: Option<(u32, Option<u32>)> = None;
                for &slot in &sp_slots {
                    let cur_p = mg.text_pins.get(&slot).copied();
                    let armed = matches!(self.builder.link_arm, LinkArm::PinSlot { master, slot: sl } if master == m_no && sl == slot);
                    let lbl = cur_p.and_then(|pno| comp.pin(pno).map(|p| format!("{} (#{pno})", p.name))).unwrap_or_else(|| "Unbound".into());
                    ui.horizontal(|ui| {
                        ui.monospace(format!("#{slot}"));
                        egui::ComboBox::from_id_salt(("cb_sp", m_no, slot)).width(135.0).selected_text(lbl).show_ui(ui, |ui| {
                            if ui.selectable_label(cur_p.is_none(), "— Unbound —").clicked() {
                                set_tp = Some((slot, None));
                            }
                            for (pno, desc) in &pin_opts {
                                if ui.selectable_label(cur_p == Some(*pno), desc).clicked() {
                                    set_tp = Some((slot, Some(*pno)));
                                }
                            }
                        });
                        if ui.selectable_label(armed, "Pick Pin").on_hover_text("Click any mapped Slave pin on the canvas to bind this slot").clicked() {
                            self.builder.mode = BuilderMode::LinkMaster;
                            self.builder.link_arm = LinkArm::PinSlot { master: m_no, slot };
                        }
                    });
                }
                if let Some((slot, opt_pno)) = set_tp {
                    self.builder.push_undo(comp);
                    if let Some(m) = comp.gates.iter_mut().find(|g| g.no == m_no) {
                        match opt_pno {
                            Some(pno) => {
                                m.text_pins.insert(slot, pno);
                            }
                            None => {
                                m.text_pins.remove(&slot);
                            }
                        }
                    }
                }
            }
        }
    }

    fn draw_inspector_validate(&mut self, ui: &mut egui::Ui, comp: &ComponentDef, issues: &[CompIssue]) {
        ui.strong("Component Summary");
        let n_m = comp.gates.iter().filter(|g| comp.is_master(g.no)).count();
        let n_mapped = comp.gates.iter().map(|g| g.map.len()).sum::<usize>();
        let n_spare = comp.undrawn_pins().len();
        ui.label(format!("Gates: {} ({} Master) · Pins: {} ({} mapped, {} spare)", comp.gates.len(), n_m, comp.pins.len(), n_mapped, n_spare));
        ui.separator();
        ui.strong("Validation Checks");
        if issues.is_empty() {
            ui.colored_label(Color32::from_rgb(20, 130, 60), "✓ No errors or warnings found.");
        } else {
            for iss in issues {
                let col = if iss.error { Color32::from_rgb(190, 40, 40) } else { Color32::from_rgb(175, 110, 0) };
                let tag = if iss.error { "E" } else { "W" };
                if ui.add(egui::Label::new(egui::RichText::new(format!("[{tag}] {}", iss.text)).color(col).size(11.5)).sense(Sense::click())).clicked() {
                    if let Some(gno) = iss.gate {
                        self.builder.sel_gate = Some(gno);
                        self.builder.need_fit = true;
                    }
                }
            }
        }
    }

    fn draw_builder_canvas(
        &mut self,
        ui: &mut egui::Ui,
        comp: &mut ComponentDef,
        lib: &Library,
        proj_lib: &Library,
        jump_edit_sym: &mut Option<(String, Option<u32>, bool)>,
    ) {
        // Floating Auto-Bind Bar at top of canvas when triggered in LinkMaster mode
        if let Some(offer) = self.builder.auto_bind_offer.clone() {
            let mut dismiss = false;
            let mut flip_now = false;
            egui::Frame::new()
                .fill(Color32::from_rgb(232, 243, 252))
                .stroke(Stroke::new(1.0, Color32::from_rgb(70, 140, 210)))
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!(
                            "Linked slot #{} → Gate {}. Bound {} nearest SlavePin slot(s){}.",
                            offer.ref_slot,
                            offer.slave_gate,
                            offer.count,
                            if offer.flipped { " (flipped)" } else { "" }
                        )).color(Color32::from_rgb(15, 55, 110)));
                        if offer.count > 1 && ui.small_button("Flip Pin Order").clicked() {
                            flip_now = true;
                        }
                        if ui.small_button("Done").clicked() {
                            dismiss = true;
                        }
                    });
                });
            if flip_now {
                if let Some(m_sym) = comp.gate(offer.master_gate).and_then(|g| find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &g.symbol)).cloned() {
                    self.builder.push_undo(comp);
                    let next_flip = !offer.flipped;
                    let cnt = auto_bind_nearest_slave_pins(comp, &m_sym, offer.master_gate, offer.ref_slot, offer.slave_gate, next_flip);
                    self.builder.auto_bind_offer = Some(AutoBindOffer { count: cnt, flipped: next_flip, ..offer });
                }
            }
            if dismiss {
                self.builder.auto_bind_offer = None;
            }
        }

        let rect = ui.available_rect_before_wrap();
        let rect = Rect::from_min_size(rect.min, vec2(rect.width().max(200.0), rect.height().max(200.0)));
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        // Compute world bounding box for Fit
        let mut wlo = [f32::MAX, f32::MAX];
        let mut whi = [f32::MIN, f32::MIN];
        for g in &comp.gates {
            let p = g.editor_pos.unwrap_or([0.0, 0.0]);
            let (lo, hi) = gate_bbox_size(find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &g.symbol));
            wlo[0] = wlo[0].min(p[0] + lo[0] - 12.0);
            wlo[1] = wlo[1].min(p[1] + lo[1] - 12.0);
            whi[0] = whi[0].max(p[0] + hi[0] + 12.0);
            whi[1] = whi[1].max(p[1] + hi[1] + 12.0);
        }
        if wlo[0] > whi[0] {
            wlo = [-30.0, -25.0];
            whi = [60.0, 45.0];
        }
        if self.builder.need_fit && rect.width() > 40.0 && rect.height() > 40.0 {
            let ww = (whi[0] - wlo[0]).max(40.0);
            let wh = (whi[1] - wlo[1]).max(30.0);
            self.builder.zoom = ((rect.width() * 0.84) / ww).min((rect.height() * 0.82) / wh).clamp(2.2, 18.0);
            let cx = (wlo[0] + whi[0]) * 0.5;
            let cy = (wlo[1] + whi[1]) * 0.5;
            self.builder.pan = vec2(-cx * self.builder.zoom, -cy * self.builder.zoom);
            self.builder.need_fit = false;
        }

        // Scroll zoom around pointer
        if resp.hovered() {
            let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.1 {
                let hp = ui.ctx().input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
                let old_z = self.builder.zoom;
                let origin_before = rect.center() + self.builder.pan;
                let world_mm = [(hp.x - origin_before.x) / old_z, (hp.y - origin_before.y) / old_z];
                let new_z = (old_z * (1.0 + scroll * 0.0022)).clamp(2.0, 30.0);
                self.builder.zoom = new_z;
                let new_origin = pos2(hp.x - world_mm[0] * new_z, hp.y - world_mm[1] * new_z);
                self.builder.pan = new_origin - rect.center();
            }
        }

        let z = self.builder.zoom;
        let origin = rect.center() + self.builder.pan;
        let to_scr = |q: [f32; 2]| pos2(origin.x + q[0] * z, origin.y + q[1] * z);
        let to_mm = |p: Pos2| [(p.x - origin.x) / z, (p.y - origin.y) / z];

        // Canvas background + grid
        painter.rect_filled(rect, 2.0, c32([252, 253, 255]));
        painter.rect_stroke(rect, 2.0, Stroke::new(1.0, Color32::from_rgb(180, 186, 195)), StrokeKind::Inside);

        if self.builder.show_grid {
            let step = (self.builder.snap_mm).max(2.0);
            let tl = to_mm(rect.min);
            let br = to_mm(rect.max);
            let gx0 = (tl[0] / step).floor() as i32;
            let gx1 = (br[0] / step).ceil() as i32;
            let gy0 = (tl[1] / step).floor() as i32;
            let gy1 = (br[1] / step).ceil() as i32;
            if (gx1 - gx0) * (gy1 - gy0) <= 6000 {
                let dot_col = Color32::from_rgba_unmultiplied(150, 162, 178, 120);
                for gx in gx0..=gx1 {
                    for gy in gy0..=gy1 {
                        let sp = to_scr([gx as f32 * step, gy as f32 * step]);
                        painter.rect_filled(Rect::from_center_size(sp, vec2(1.4, 1.4)), 0.0, dot_col);
                    }
                }
            }
            // Subtle origin crosshair
            let o = to_scr([0.0, 0.0]);
            if rect.contains(o) {
                painter.line_segment([o - vec2(8.0, 0.0), o + vec2(8.0, 0.0)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(200, 70, 70, 120)));
                painter.line_segment([o - vec2(0.0, 8.0), o + vec2(0.0, 8.0)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(200, 70, 70, 120)));
            }
        }

        // Handle Drop from left symbol library onto canvas
        if let Some(ref drag_sname) = self.builder.dragging_sym {
            if let Some(hp) = ui.ctx().input(|i| i.pointer.hover_pos()) {
                if rect.contains(hp) {
                    let m = to_mm(hp);
                    let snap_pt = [snap_grid(m[0], self.builder.snap_mm), snap_grid(m[1], self.builder.snap_mm)];
                    let ghost = Rect::from_center_size(to_scr(snap_pt), vec2(20.0 * z, 16.0 * z));
                    painter.rect_stroke(ghost, 2.0, Stroke::new(1.5, Color32::from_rgb(0, 110, 210)), StrokeKind::Outside);
                    if ui.ctx().input(|i| !i.pointer.any_down()) {
                        let sname = drag_sname.clone();
                        self.builder.dragging_sym = None;
                        if let Some(sym) = find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &sname) {
                            let (lo, hi) = sym.bbox();
                            let drop_pos = [
                                snap_grid(snap_pt[0] - (lo[0] + hi[0]) * 0.5, self.builder.snap_mm),
                                snap_grid(snap_pt[1] - (lo[1] + hi[1]) * 0.5, self.builder.snap_mm),
                            ];
                            self.builder.push_undo(comp);
                            let gno = add_gate_from_symbol(comp, sym, drop_pos);
                            self.builder.sel_gate = Some(gno);
                            self.builder.status = format!("Placed Gate {gno} ({sname}) at ({:.1}, {:.1}) mm", drop_pos[0], drop_pos[1]);
                        }
                    }
                }
            }
        }

        // Precompute gate rects + hotspot rects + pin node hits for this frame
        struct GateRenderBox {
            gate_no: u32,
            card: Rect,
            gpos: [f32; 2],
            is_master: bool,
        }
        struct HotspotHit {
            master: u32,
            slot: u32,
            is_pin_slot: bool,
            rect: Rect,
            center: Pos2,
            linked_slave: Option<u32>,
        }
        struct PinHit {
            gate_no: u32,
            pin_no: u32,
            rect: Rect,
            center: Pos2,
        }

        let mut gate_boxes: Vec<GateRenderBox> = Vec::with_capacity(comp.gates.len());
        let mut hotspots: Vec<HotspotHit> = Vec::new();
        let mut pin_hits: Vec<PinHit> = Vec::new();

        for g in &comp.gates {
            let gpos = g.editor_pos.unwrap_or([0.0, 0.0]);
            let sym_opt = find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &g.symbol);
            let (lo, hi) = gate_bbox_size(sym_opt);
            let pmin = to_scr([gpos[0] + lo[0] - 5.0, gpos[1] + lo[1] - 5.0]);
            let pmax = to_scr([gpos[0] + hi[0] + 5.0, gpos[1] + hi[1] + 5.0]);
            let card = Rect::from_min_max(pos2(pmin.x.min(pmax.x), pmin.y.min(pmax.y)), pos2(pmin.x.max(pmax.x), pmin.y.max(pmax.y)))
                .expand2(vec2(6.0, 4.0));
            let card = if card.width() < 76.0 { Rect::from_center_size(card.center(), vec2(76.0, card.height().max(54.0))) } else { card };
            let is_m = comp.is_master(g.no);
            gate_boxes.push(GateRenderBox { gate_no: g.no, card, gpos, is_master: is_m });

            // Card container (hidden in Simulate Refs mode for pure schematic look)
            if !self.builder.simulate_refs {
                let sel = self.builder.sel_gate == Some(g.no);
                let fill = if is_m { Color32::from_rgba_unmultiplied(255, 248, 248, 230) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 225) };
                let border_col = if sel {
                    Color32::from_rgb(0, 110, 220)
                } else if is_m {
                    Color32::from_rgb(190, 55, 55)
                } else {
                    Color32::from_rgb(175, 184, 198)
                };
                painter.rect_filled(card, 4.0, fill);
                painter.rect_stroke(card, 4.0, Stroke::new(if sel { 2.0 } else { 1.0 }, border_col), StrokeKind::Outside);

                // Compact header badge above card
                let hdr_rect = Rect::from_min_max(pos2(card.min.x, card.min.y - 16.0), pos2(card.max.x.max(card.min.x + 88.0), card.min.y));
                let hdr_bg = if is_m { Color32::from_rgb(185, 42, 42) } else if comp.master_of(g.no).is_some() { Color32::from_rgb(32, 92, 168) } else { Color32::from_rgb(78, 88, 102) };
                painter.rect_filled(hdr_rect, 2.5, hdr_bg);
                let role_tag: String = if is_m { " [M]".into() } else if let Some(m) = comp.master_of(g.no) { format!(" →G{m}") } else { String::new() };
                let title: String = g.symbol.chars().take(14).collect();
                painter.text(hdr_rect.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, format!("G{} · {title}{role_tag}", g.no), FontId::proportional(10.0), Color32::WHITE);
            }

            if let Some(sym) = sym_opt {
                let mut pen = EguiPen { painter: painter.clone(), origin, z, open_ends: false };
                render::draw_symbol_graphics(sym, 0, gpos, &mut pen, render::INK);

                // Draw ContactMirror in Simulate Refs mode
                if self.builder.simulate_refs && is_m {
                    for ts in sym.texts.iter().filter(|t| t.ttype == TextType::ContactMirror) {
                        let base = [gpos[0] + ts.x - 5.0, gpos[1] + ts.y - 6.0];
                        for (sk, &sno) in g.slaves.iter().enumerate() {
                            if let Some(sg) = comp.gate(sno) {
                                let y = base[1] + sk as f32 * 4.4;
                                pen.line([base[0] - 4.0, y], [base[0] - 1.5, y], 0.18, render::INK);
                                pen.line([base[0] + 1.5, y], [base[0] + 4.0, y], 0.18, render::INK);
                                pen.line([base[0] - 1.5, y], [base[0] + 1.5, y - 1.8], 0.18, render::INK);
                                let pnames: Vec<String> = sg.map.iter().filter_map(|&(_, p)| comp.pin(p).map(|x| x.name.clone())).collect();
                                if let Some(a) = pnames.first() {
                                    pen.text([base[0] - 2.6, y + 1.5], 1.6, a, Align::Center, false, render::INK, false);
                                }
                                if let Some(b) = pnames.get(1) {
                                    pen.text([base[0] + 2.6, y + 1.5], 1.6, b, Align::Center, false, render::INK, false);
                                }
                                pen.text([base[0] + 5.5, y - 0.5], 1.6, &mock_slave_ref(sk), Align::Left, false, render::REF_INK, false);
                            }
                        }
                    }
                }

                // Draw dynamic text slots & clickable Master hotspots
                let tag_sample = if comp.letter_code.is_empty() { "-K1".into() } else { format!("-{}1", comp.letter_code) };
                for (si, ts) in sym.texts.iter().enumerate() {
                    let sp = to_scr([gpos[0] + ts.x, gpos[1] + ts.y]);
                    let align = match ts.align {
                        Align::Left => Align2::LEFT_CENTER,
                        Align::Center => Align2::CENTER_CENTER,
                        Align::Right => Align2::RIGHT_CENTER,
                    };
                    let fsz = (ts.h * z * 0.85).clamp(9.0, 14.0);
                    match ts.ttype {
                        TextType::DeviceTag => {
                            painter.text(sp, align, &tag_sample, FontId::proportional(fsz), c32(render::INK));
                        }
                        TextType::ComponentCode => {
                            let s = if comp.part_number.is_empty() { &comp.name } else { &comp.part_number };
                            painter.text(sp, align, s, FontId::proportional(fsz), c32(render::INK));
                        }
                        TextType::Function => {
                            if !self.builder.simulate_refs {
                                painter.text(sp, align, "<Function>", FontId::proportional(fsz * 0.9), Color32::from_rgb(100, 108, 120));
                            }
                        }
                        TextType::Fixed => {
                            painter.text(sp, align, &ts.text, FontId::proportional(fsz), c32(render::INK));
                        }
                        TextType::PinName => {
                            if let Some(node_no) = ts.node {
                                if let Some((_, pno)) = g.map.iter().find(|m| m.0 == node_no) {
                                    let pname = comp.pin(*pno).map(|p| p.name.as_str()).unwrap_or("?");
                                    painter.text(sp, align, pname, FontId::proportional(fsz), c32(render::INK));
                                }
                            }
                        }
                        TextType::RefToMaster => {
                            let txt = if self.builder.simulate_refs {
                                if comp.master_of(g.no).is_some() { "/1.B4".into() } else { String::new() }
                            } else {
                                comp.master_of(g.no).map(|m| format!("←G{m}")).unwrap_or_else(|| "←?".into())
                            };
                            if !txt.is_empty() {
                                painter.text(sp, align, txt, FontId::proportional(fsz.max(9.5)), c32(render::REF_INK));
                            }
                        }
                        TextType::RefToSlave => {
                            let target = resolve_slave_ref_slot(g, sym, si);
                            if self.builder.simulate_refs {
                                if let Some(sno) = target {
                                    let k = g.slaves.iter().position(|&s| s == sno).unwrap_or(si);
                                    painter.text(sp, align, mock_slave_ref(k), FontId::proportional(fsz), c32(render::REF_INK));
                                }
                            } else {
                                let label = target.map(|s| format!("G{s}")).unwrap_or_else(|| "Link".into());
                                let pw = (label.len() as f32 * 6.4 + 10.0).max(26.0);
                                let pill = match ts.align {
                                    Align::Left => Rect::from_min_size(pos2(sp.x - 2.0, sp.y - 7.5), vec2(pw, 15.0)),
                                    Align::Right => Rect::from_min_size(pos2(sp.x - pw + 2.0, sp.y - 7.5), vec2(pw, 15.0)),
                                    Align::Center => Rect::from_center_size(sp, vec2(pw, 15.0)),
                                };
                                let armed = matches!(self.builder.link_arm, LinkArm::RefSlot { master, slot } if master == g.no && slot == si as u32);
                                let bg = if armed {
                                    Color32::from_rgb(0, 120, 230)
                                } else if target.is_some() {
                                    Color32::from_rgb(214, 232, 252)
                                } else {
                                    Color32::from_rgb(255, 240, 210)
                                };
                                let fg = if armed { Color32::WHITE } else if target.is_some() { Color32::from_rgb(10, 60, 145) } else { Color32::from_rgb(155, 90, 0) };
                                painter.rect_filled(pill, 3.0, bg);
                                painter.rect_stroke(pill, 3.0, Stroke::new(1.0, fg), StrokeKind::Inside);
                                painter.text(pill.center(), Align2::CENTER_CENTER, label, FontId::proportional(9.5), fg);
                                hotspots.push(HotspotHit {
                                    master: g.no,
                                    slot: si as u32,
                                    is_pin_slot: false,
                                    rect: pill,
                                    center: pill.center(),
                                    linked_slave: target,
                                });
                            }
                        }
                        TextType::SlavePin => {
                            let bound = g.text_pins.get(&(si as u32)).copied();
                            let pname = bound.and_then(|pno| comp.pin(pno).map(|p| p.name.clone()));
                            if self.builder.simulate_refs {
                                if let Some(txt) = pname {
                                    painter.text(sp, align, txt, FontId::proportional(fsz.max(8.5)), c32(render::INK));
                                }
                            } else {
                                let label = pname.unwrap_or_else(|| "?".into());
                                let pw = (label.len() as f32 * 5.8 + 8.0).max(16.0);
                                let pill = Rect::from_center_size(sp, vec2(pw, 13.0));
                                let armed = matches!(self.builder.link_arm, LinkArm::PinSlot { master, slot } if master == g.no && slot == si as u32);
                                let bg = if armed {
                                    Color32::from_rgb(215, 115, 0)
                                } else if bound.is_some() {
                                    Color32::from_rgb(216, 244, 224)
                                } else {
                                    Color32::from_rgb(254, 232, 194)
                                };
                                let fg = if armed { Color32::WHITE } else if bound.is_some() { Color32::from_rgb(12, 105, 45) } else { Color32::from_rgb(155, 85, 0) };
                                painter.rect_filled(pill, 2.5, bg);
                                painter.rect_stroke(pill, 2.5, Stroke::new(1.0, fg), StrokeKind::Inside);
                                painter.text(pill.center(), Align2::CENTER_CENTER, label, FontId::proportional(9.0), fg);
                                hotspots.push(HotspotHit {
                                    master: g.no,
                                    slot: si as u32,
                                    is_pin_slot: true,
                                    rect: pill,
                                    center: pill.center(),
                                    linked_slave: None,
                                });
                            }
                        }
                        TextType::Hla | TextType::Location | TextType::SignalName | TextType::SheetRef | TextType::ContactMirror => {}
                    }
                }

                // Draw node pins & interactive pin badges
                for n in &sym.nodes {
                    let sp = to_scr([gpos[0] + n.x, gpos[1] + n.y]);
                    let pno = g.map.iter().find(|m| m.0 == n.no).map(|m| m.1);
                    if !self.builder.simulate_refs {
                        let targeting_pin = matches!(self.builder.link_arm, LinkArm::PinSlot { master, .. } if master != g.no) && pno.is_some();
                        let col = if targeting_pin { Color32::from_rgb(225, 120, 0) } else if pno.is_some() { Color32::from_rgb(0, 105, 220) } else { Color32::from_rgb(160, 160, 160) };
                        painter.circle_filled(sp, if targeting_pin { 4.8 } else { 3.2 }, col);
                    }
                    if let Some(pin_no) = pno {
                        let pname = comp.pin(pin_no).map(|p| p.name.as_str()).unwrap_or("?");
                        // Interactive badge offset slightly from node so inline clicks never miss
                        let bpos = sp + vec2(0.0, 0.0);
                        let brect = Rect::from_center_size(bpos, vec2((pname.len() as f32 * 6.5 + 12.0).max(20.0), 16.0));
                        pin_hits.push(PinHit { gate_no: g.no, pin_no, rect: brect, center: sp });
                        if !sym.texts.iter().any(|t| t.ttype == TextType::PinName && t.node == Some(n.no)) && !self.builder.simulate_refs {
                            painter.text(sp + vec2(6.0, -5.0), Align2::LEFT_BOTTOM, pname, FontId::proportional(9.5), Color32::from_rgb(35, 75, 145));
                        }
                    }
                }
            }
        }

        // Master ↔ Slave Bezier Link Overlay
        if !self.builder.simulate_refs {
            for gb in &gate_boxes {
                let Some(g) = comp.gate(gb.gate_no) else { continue };
                if !gb.is_master {
                    continue;
                }
                let m_hover = self.builder.sel_gate == Some(g.no) || self.builder.active_master == Some(g.no);
                // Lines from RefToSlave hotspots to linked Slave cards
                let mut linked_via_slot = BTreeSet::new();
                for hs in hotspots.iter().filter(|h| h.master == g.no && !h.is_pin_slot) {
                    if let Some(sno) = hs.linked_slave {
                        linked_via_slot.insert(sno);
                        if let Some(sb) = gate_boxes.iter().find(|b| b.gate_no == sno) {
                            let is_hi = m_hover || self.builder.sel_gate == Some(sno);
                            let col = if is_hi { Color32::from_rgba_unmultiplied(24, 115, 220, 190) } else { Color32::from_rgba_unmultiplied(110, 140, 180, 95) };
                            draw_bezier(&painter, pos2(hs.center.x + 8.0, hs.center.y), pos2(sb.card.min.x, sb.card.center().y), Stroke::new(if is_hi { 1.7 } else { 1.1 }, col));
                        }
                    }
                }
                // Any attached slaves not bound to a RefToSlave slot get a link from Master's right edge
                for &sno in &g.slaves {
                    if linked_via_slot.contains(&sno) {
                        continue;
                    }
                    if let Some(sb) = gate_boxes.iter().find(|b| b.gate_no == sno) {
                        let is_hi = m_hover || self.builder.sel_gate == Some(sno);
                        let col = if is_hi { Color32::from_rgba_unmultiplied(180, 75, 75, 170) } else { Color32::from_rgba_unmultiplied(160, 140, 140, 85) };
                        draw_bezier(&painter, pos2(gb.card.max.x, gb.card.center().y), pos2(sb.card.min.x, sb.card.center().y), Stroke::new(if is_hi { 1.5 } else { 1.0 }, col));
                    }
                }
            }
        }

        // Rubber-band curve when a link arm is active
        if self.builder.link_arm != LinkArm::None {
            if let Some(hp) = ui.ctx().input(|i| i.pointer.hover_pos()) {
                let start_p = match &self.builder.link_arm {
                    LinkArm::RefSlot { master, slot } | LinkArm::PinSlot { master, slot } => hotspots
                        .iter()
                        .find(|h| h.master == *master && h.slot == *slot)
                        .map(|h| h.center)
                        .or_else(|| gate_boxes.iter().find(|b| b.gate_no == *master).map(|b| b.card.center())),
                    LinkArm::AttachMaster { master } => gate_boxes.iter().find(|b| b.gate_no == *master).map(|b| b.card.center()),
                    LinkArm::None => None,
                };
                if let Some(p0) = start_p {
                    draw_bezier(&painter, p0, hp, Stroke::new(2.0, Color32::from_rgb(0, 125, 240)));
                }
            }
        }

        // ── Inline Pin Rename Overlay ──
        if let Some(mut edit) = self.builder.inline_pin.take() {
            if let Some(ph) = pin_hits.iter().find(|p| p.pin_no == edit.pin_no) {
                let er = Rect::from_center_size(ph.center + vec2(12.0, -6.0), vec2(54.0, 20.0));
                let r = ui.put(er, egui::TextEdit::singleline(&mut edit.buf).font(FontId::proportional(11.0)));
                if edit.focus_requested {
                    r.request_focus();
                    edit.focus_requested = false;
                }
                let enter = r.lost_focus() && ui.ctx().input(|i| i.key_pressed(Key::Enter));
                let tab = r.lost_focus() && ui.ctx().input(|i| i.key_pressed(Key::Tab));
                let esc = ui.ctx().input(|i| i.key_pressed(Key::Escape));
                if enter || tab || r.lost_focus() {
                    if !esc && !edit.buf.trim().is_empty() {
                        if comp.pin(edit.pin_no).map(|p| p.name.as_str()) != Some(edit.buf.trim()) {
                            self.builder.push_undo(comp);
                            if let Some(p) = comp.pins.iter_mut().find(|p| p.no == edit.pin_no) {
                                p.name = edit.buf.trim().to_string();
                            }
                        }
                    }
                    if tab {
                        // Advance to next pin on the same gate
                        if let Some(g) = comp.gate(ph.gate_no) {
                            if let Some(idx) = g.map.iter().position(|m| m.1 == edit.pin_no) {
                                if let Some(&(_, next_pno)) = g.map.get(idx + 1) {
                                    let nb = comp.pin(next_pno).map(|p| p.name.clone()).unwrap_or_default();
                                    self.builder.inline_pin = Some(InlinePinEdit { pin_no: next_pno, buf: nb, focus_requested: true });
                                }
                            }
                        }
                    }
                } else {
                    self.builder.inline_pin = Some(edit);
                }
            }
        }

        // ── Canvas Pointer Interactions ──
        let mut ctx_gate: Option<u32> = None;

        // Pan canvas with middle drag or right drag on empty background
        if resp.dragged_by(egui::PointerButton::Middle) || (resp.dragged_by(egui::PointerButton::Secondary) && self.builder.gate_drag.is_none()) {
            self.builder.pan += resp.drag_delta();
        }

        // Left clicks
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if self.builder.mode == BuilderMode::LinkMaster {
                    // 1. If PinSlot is armed, clicking a Slave pin binds it
                    if let LinkArm::PinSlot { master, slot } = self.builder.link_arm.clone() {
                        if let Some(ph) = pin_hits.iter().find(|p| p.gate_no != master && (p.rect.contains(pos) || p.center.distance(pos) <= 12.0)) {
                            self.builder.push_undo(comp);
                            if let Some(m) = comp.gates.iter_mut().find(|g| g.no == master) {
                                m.text_pins.insert(slot, ph.pin_no);
                            }
                            self.builder.status = format!("Bound Master G{master} SlavePin slot #{slot} → pin {}", comp.pin(ph.pin_no).map(|p| p.name.as_str()).unwrap_or("?"));
                            self.builder.link_arm = LinkArm::None;
                        } else if let Some(hs) = hotspots.iter().find(|h| h.rect.contains(pos)) {
                            self.builder.link_arm = if hs.is_pin_slot { LinkArm::PinSlot { master: hs.master, slot: hs.slot } } else { LinkArm::RefSlot { master: hs.master, slot: hs.slot } };
                        } else {
                            self.builder.link_arm = LinkArm::None;
                        }
                    } else if let LinkArm::RefSlot { master, slot } = self.builder.link_arm.clone() {
                        // 2. If RefSlot is armed, clicking any other gate binds that slave & offers auto-bind pins
                        if let Some(gb) = gate_boxes.iter().rev().find(|b| b.gate_no != master && b.card.contains(pos)) {
                            self.builder.push_undo(comp);
                            link_ref_slot(comp, master, slot, gb.gate_no);
                            let n = if let Some(msym) = comp.gate(master).and_then(|mg| find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &mg.symbol)).cloned() {
                                auto_bind_nearest_slave_pins(comp, &msym, master, slot, gb.gate_no, false)
                            } else {
                                0
                            };
                            self.builder.auto_bind_offer = if n > 0 {
                                Some(AutoBindOffer { master_gate: master, ref_slot: slot, slave_gate: gb.gate_no, count: n, flipped: false })
                            } else {
                                None
                            };
                            self.builder.status = format!("Linked Master G{master} RefToSlave #{slot} → Gate {}", gb.gate_no);
                            self.builder.link_arm = LinkArm::None;
                        } else if let Some(hs) = hotspots.iter().find(|h| h.rect.contains(pos)) {
                            self.builder.link_arm = if hs.is_pin_slot { LinkArm::PinSlot { master: hs.master, slot: hs.slot } } else { LinkArm::RefSlot { master: hs.master, slot: hs.slot } };
                        } else {
                            self.builder.link_arm = LinkArm::None;
                        }
                    } else if let LinkArm::AttachMaster { master } = self.builder.link_arm.clone() {
                        if let Some(gb) = gate_boxes.iter().rev().find(|b| b.gate_no != master && b.card.contains(pos)) {
                            self.builder.push_undo(comp);
                            attach_slave_to_master(comp, master, gb.gate_no);
                            self.builder.status = format!("Attached Gate {} to Master Gate {master}", gb.gate_no);
                            self.builder.link_arm = LinkArm::None;
                        } else {
                            self.builder.link_arm = LinkArm::None;
                        }
                    } else {
                        // Arm hotspot or select gate
                        if let Some(hs) = hotspots.iter().find(|h| h.rect.contains(pos)) {
                            self.builder.sel_gate = Some(hs.master);
                            self.builder.active_master = Some(hs.master);
                            self.builder.link_arm = if hs.is_pin_slot { LinkArm::PinSlot { master: hs.master, slot: hs.slot } } else { LinkArm::RefSlot { master: hs.master, slot: hs.slot } };
                        } else if let Some(gb) = gate_boxes.iter().rev().find(|b| b.card.contains(pos)) {
                            self.builder.sel_gate = Some(gb.gate_no);
                            if gb.is_master {
                                self.builder.active_master = Some(gb.gate_no);
                            }
                        }
                    }
                } else {
                    // Assemble mode: click pin pill to inline-edit, or click gate card to select
                    if let Some(ph) = pin_hits.iter().find(|p| p.rect.contains(pos)) {
                        self.builder.sel_gate = Some(ph.gate_no);
                        let buf = comp.pin(ph.pin_no).map(|p| p.name.clone()).unwrap_or_default();
                        self.builder.inline_pin = Some(InlinePinEdit { pin_no: ph.pin_no, buf, focus_requested: true });
                    } else if let Some(gb) = gate_boxes.iter().rev().find(|b| b.card.contains(pos)) {
                        self.builder.sel_gate = Some(gb.gate_no);
                        if gb.is_master {
                            self.builder.active_master = Some(gb.gate_no);
                        }
                    } else {
                        self.builder.sel_gate = None;
                    }
                }
            }
        }

        // Right-click hotspot unbinds it; right-click gate opens context menu
        if resp.secondary_clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some(hs) = hotspots.iter().find(|h| h.rect.contains(pos)) {
                    self.builder.push_undo(comp);
                    if hs.is_pin_slot {
                        if let Some(m) = comp.gates.iter_mut().find(|g| g.no == hs.master) {
                            m.text_pins.remove(&hs.slot);
                        }
                        self.builder.status = format!("Unbound SlavePin slot #{} on Master G{}", hs.slot, hs.master);
                    } else {
                        unlink_ref_slot(comp, hs.master, hs.slot);
                        self.builder.status = format!("Unlinked RefToSlave slot #{} on Master G{}", hs.slot, hs.master);
                    }
                } else if let Some(gb) = gate_boxes.iter().rev().find(|b| b.card.contains(pos)) {
                    ctx_gate = Some(gb.gate_no);
                    self.builder.sel_gate = Some(gb.gate_no);
                }
                if ctx_gate.is_none() {
                    // a hotspot or the empty canvas: no menu for the gate clicked before
                    ui.data_mut(|m| m.remove::<u32>(egui::Id::unique("cb_ctx_gate")));
                }
            }
        }

        // Double-click gate in Assemble mode -> open its symbol in Symbol Editor
        if resp.double_clicked() && self.builder.mode == BuilderMode::Assemble {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some(gb) = gate_boxes.iter().rev().find(|b| b.card.contains(pos)) {
                    if let Some(g) = comp.gate(gb.gate_no) {
                        let is_m = comp.is_master(g.no);
                        *jump_edit_sym = Some((g.symbol.clone(), Some(g.no), is_m));
                    }
                }
            }
        }

        // Gate body drag in Assemble mode
        if self.builder.mode == BuilderMode::Assemble {
            if resp.drag_started_by(egui::PointerButton::Primary) {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if let Some(gb) = gate_boxes.iter().rev().find(|b| b.card.contains(pos)) {
                        self.builder.sel_gate = Some(gb.gate_no);
                        self.builder.gate_drag = Some(GateDragState {
                            gate_no: gb.gate_no,
                            start_pos: gb.gpos,
                            start_mouse_mm: to_mm(pos),
                            undo_pushed: false,
                        });
                    }
                }
            }
            if resp.dragged_by(egui::PointerButton::Primary) {
                if let (Some(pos), Some(mut gd)) = (resp.interact_pointer_pos(), self.builder.gate_drag.take()) {
                    let cur = to_mm(pos);
                    let dx = cur[0] - gd.start_mouse_mm[0];
                    let dy = cur[1] - gd.start_mouse_mm[1];
                    if !gd.undo_pushed && (dx.abs() > 0.2 || dy.abs() > 0.2) {
                        self.builder.push_undo(comp);
                        gd.undo_pushed = true;
                    }
                    let nx = snap_grid(gd.start_pos[0] + dx, self.builder.snap_mm);
                    let ny = snap_grid(gd.start_pos[1] + dy, self.builder.snap_mm);
                    if let Some(g) = comp.gates.iter_mut().find(|x| x.no == gd.gate_no) {
                        g.editor_pos = Some([nx, ny]);
                    }
                    self.builder.gate_drag = Some(gd);
                }
            }
            if resp.drag_stopped() {
                self.builder.gate_drag = None;
            }
        }

        // Context menu on right-clicked gate
        if let Some(gno) = ctx_gate {
            ui.data_mut(|m| m.insert_temp(egui::Id::unique("cb_ctx_gate"), gno));
        }
        let mut action_after_ctx: Option<Box<dyn FnOnce(&mut ComponentDef, &mut CompBuilderState)>> = None;
        let stored_ctx_gate: Option<u32> = ui.data(|m| m.get_temp(egui::Id::unique("cb_ctx_gate")));
        resp.context_menu(|ui| {
            let Some(gno) = stored_ctx_gate.filter(|n| comp.gate(*n).is_some()) else {
                ui.weak("Right-click a gate for actions");
                return;
            };
            let is_m = comp.is_master(gno);
            let sname = comp.gate(gno).map(|g| g.symbol.clone()).unwrap_or_default();
            ui.strong(format!("Gate {gno} ({sname})"));
            ui.separator();
            if ui.button(if is_m { "Unmark as Master" } else { "Assign as Master" }).clicked() {
                action_after_ctx = Some(Box::new(move |c, b| {
                    b.push_undo(c);
                    set_gate_master(c, gno, !is_m);
                    if !is_m {
                        b.active_master = Some(gno);
                    }
                }));
                ui.close();
            }
            if is_m && ui.button("Stamp Slave Graphics onto Master…").clicked() {
                *jump_edit_sym = Some((sname.clone(), Some(gno), true));
                ui.close();
            }
            if ui.button("Edit Symbol…").clicked() {
                *jump_edit_sym = Some((sname.clone(), Some(gno), is_m));
                ui.close();
            }
            if !is_m {
                let masters: Vec<u32> = comp.gates.iter().filter(|g| g.no != gno && comp.is_master(g.no)).map(|g| g.no).collect();
                for mno in masters {
                    let attached = comp.gate(mno).map(|m| m.slaves.contains(&gno)).unwrap_or(false);
                    if attached {
                        if ui.button(format!("Detach from Master G{mno}")).clicked() {
                            action_after_ctx = Some(Box::new(move |c, b| {
                                b.push_undo(c);
                                detach_slave_from_master(c, mno, gno);
                            }));
                            ui.close();
                        }
                    } else if ui.button(format!("Attach to Master G{mno}")).clicked() {
                        action_after_ctx = Some(Box::new(move |c, b| {
                            b.push_undo(c);
                            attach_slave_to_master(c, mno, gno);
                        }));
                        ui.close();
                    }
                }
            }
            let sym_clone = find_symbol(lib, proj_lib, self.sym_draft.as_ref(), &sname).cloned();
            if ui.button("Duplicate Gate (+10 pins)").clicked() {
                action_after_ctx = Some(Box::new(move |c, b| {
                    b.push_undo(c);
                    if let Some(dno) = duplicate_gate(c, gno, sym_clone.as_ref()) {
                        b.sel_gate = Some(dno);
                    }
                }));
                ui.close();
            }
            ui.separator();
            if ui.button("Delete Gate").clicked() {
                action_after_ctx = Some(Box::new(move |c, b| {
                    b.push_undo(c);
                    remove_gate(c, gno);
                    b.sel_gate = c.gates.first().map(|g| g.no);
                }));
                ui.close();
            }
        });
        if let Some(act) = action_after_ctx {
            act(comp, &mut self.builder);
        }

        // Delete key removes selected gate when no text input owns keyboard focus
        if ui.ctx().input(|i| i.key_pressed(Key::Delete)) && !ui.ctx().egui_wants_keyboard_input() && ui.ctx().top_layer_id().map(|l| l == ui.layer_id()).unwrap_or(true) {
            if let Some(gno) = self.builder.sel_gate {
                self.builder.push_undo(comp);
                remove_gate(comp, gno);
                self.builder.sel_gate = comp.gates.first().map(|g| g.no);
            }
        }
    }

    pub(crate) fn save_builder_component(
        &mut self,
        lib: &mut Library,
        proj_lib: &Library,
        and_update_project: bool,
    ) -> Option<EditorAction> {
        let mut c = self.draft.as_ref()?.clone();
        c.class_path = self.class_text.split('/').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        if c.name.trim().is_empty() {
            self.builder.status = "Error: a component needs a non-empty name.".into();
            self.status = self.builder.status.clone();
            return None;
        }
        // Save active sym_draft if it belongs to this component, and copy any project-local symbols into lib
        let needed_syms: Vec<String> = c.gates.iter().map(|g| g.symbol.clone()).collect();
        if self.sym_draft.as_ref().map(|s| needed_syms.contains(&s.name)).unwrap_or(false) {
            self.apply_sym_draft_to_lib(lib);
        }
        for sn in needed_syms {
            if lib.symbol(&sn).is_none() {
                if let Some(ps) = proj_lib.symbol(&sn) {
                    lib.save_symbol(ps.clone());
                }
            }
        }
        // a component known only to the project (imported, version 3) is saved above the
        // project's version, so Update from Library takes it into the placed devices
        let floor = proj_lib.components.iter().filter(|x| x.name == c.name).map(|x| x.version).max().unwrap_or(0);
        let mut v = lib.save_component_version(c.clone());
        if v <= floor {
            v = floor + 1;
            if let Some(last) = lib.components.iter_mut().rev().find(|x| x.name == c.name) {
                last.version = v;
            }
        }
        c.version = v;
        self.selected = Some(c.name.clone());
        self.builder.status = format!("Saved {} as version {v}", c.name);
        self.status = self.builder.status.clone();
        let name = c.name.clone();
        self.draft = Some(c);
        Some(if and_update_project {
            EditorAction::SavedAndUpdate(name, v)
        } else {
            EditorAction::Saved(name, v)
        })
    }

    /// Store the symbol being edited in the library when it differs; returns its name and
    /// new version when it was stored.
    pub(crate) fn apply_sym_draft_to_lib(&mut self, lib: &mut Library) -> Option<(String, u32)> {
        let s = self.sym_draft.as_mut()?;
        if !s.name.trim().is_empty() && lib.symbol(&s.name) != Some(&*s) {
            let v = lib.save_symbol(s.clone());
            s.version = v;
            self.sym_selected = Some(s.name.clone());
            return Some((s.name.clone(), v));
        }
        None
    }
}

fn action_is_none(a: &EditorAction) -> bool {
    matches!(a, EditorAction::None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_wizard_defaults_and_copies_structure_explicitly() {
        let mut w = ComponentWizardState::default();
        assert_eq!(w.step, ComponentWizardStep::Type);
        assert_eq!(w.component.kind, CompKind::Device);
        assert_eq!(w.component.letter_code, "K");
        w.set_kind(CompKind::Terminal);
        assert_eq!(w.component.letter_code, "X");
        assert!(!w.copy_structure);

        let library = crate::seed::library();
        let base = library.components.iter().find(|c| c.kind == CompKind::Device && !c.gates.is_empty()).expect("seed device");
        w.component.name = "WIZARD_COPY".into();
        w.set_kind(CompKind::Device);
        w.apply_base_structure(base);
        assert!(w.copy_structure);
        assert_eq!(w.component.pins, base.pins);
        assert_eq!(w.component.gates, base.gates);
        assert_eq!(w.component.parts, base.parts);
        assert_ne!(w.component.name, base.name, "identity remains independent from copied structure");
    }

    #[test]
    fn typing_a_name_in_the_component_inspector_is_one_undo_step() {
        let lib0 = crate::seed::library();
        let mut c = lib0.components.iter().find(|c| !c.gates.is_empty()).unwrap().clone();
        let start = c.clone();
        let mut b = CompBuilderState::default();
        for ch in "ABC".chars() {
            let n = b.inspector_begin(&c);
            c.name.push(ch); // a keystroke while the field keeps focus
            b.inspector_end(&c, n, true);
        }
        let n = b.inspector_begin(&c);
        b.inspector_end(&c, n, false); // focus left the field
        assert_eq!(b.undo_stack.len(), 1);
        let n = b.inspector_begin(&c);
        c.price += 1.0; // the next edit is a step of its own
        b.inspector_end(&c, n, true);
        assert_eq!(b.undo_stack.len(), 2);
        b.undo(&mut c);
        b.undo(&mut c);
        assert!(c == start);
    }

    #[test]
    fn a_component_known_only_to_the_project_is_saved_above_its_project_version() {
        let lib0 = crate::seed::library();
        let mut proj_lib = Library::default();
        let mut c = lib0.components.iter().find(|c| !c.gates.is_empty()).unwrap().clone();
        c.name = "PROJECT_ONLY".into();
        c.version = 3;
        proj_lib.components.push(c.clone());
        let mut lib = Library::default();
        let mut ed = crate::editor::CompEditor::default();
        ed.draft = Some(c);
        let Some(EditorAction::SavedAndUpdate(n, v)) = ed.save_builder_component(&mut lib, &proj_lib, true) else { panic!("not saved") };
        assert_eq!((n.as_str(), v), ("PROJECT_ONLY", 4));
        assert_eq!(lib.components.iter().find(|x| x.name == "PROJECT_ONLY").map(|x| x.version), Some(4));
    }

    #[test]
    fn saving_a_component_leaves_an_unrelated_symbol_draft_alone() {
        let lib0 = crate::seed::library();
        let c = lib0.components.iter().find(|c| !c.gates.is_empty()).unwrap().clone();
        let mut lib = lib0.clone();
        let mut ed = crate::editor::CompEditor::default();
        ed.draft = Some(c);
        ed.new_empty_symbol();
        let syms = lib.symbols.len();
        ed.save_builder_component(&mut lib, &Library::default(), false).unwrap();
        assert_eq!(lib.symbols.len(), syms, "the unrelated NEW_SYM draft is not stored");
    }
}
