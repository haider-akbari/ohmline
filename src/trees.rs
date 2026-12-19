//! Project window trees laid out like the reference: the Sheet tree (sheets with
//! "name =HLA +LOC") and the Devices tree (columns Devices | Placement | Info column,
//! folders per device letter, symbols with their pins, placed = blue, not placed = yellow).

use crate::app::*;
use crate::engine;
use crate::menus::item;
use crate::model::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind};
use std::collections::BTreeMap;

const COL_PLACE: f32 = 184.0;
const COL_INFO: f32 = 270.0;
const BLUE: Color32 = Color32::from_rgb(40, 110, 220);
const YELLOW: Color32 = Color32::from_rgb(230, 190, 30);

#[derive(Clone, Copy, PartialEq)]
enum Icon {
    Project,
    Folder,
    Device,
    Strip,
    SymPlaced,
    SymOpen,
    Pin,
    /// a terminal of a strip (green comb)
    Terminal,
    /// a device in the panel lists (yellow cabinet part)
    Panel,
}

enum SheetCmd {
    /// Export DXF/DWG… / Export as Image… (G103, G134)
    Draw(ProjectScope, crate::app::DrawFormat),
    NewSheet(Option<Id>),
    Open(Id),
    Close(Id),
    CloseOthers(Id),
    Pdf(ProjectScope),
    Print(ProjectScope),
    Delete,
    Props(Id),
    MultiProps,
    /// U2: select every sheet and edit their common properties at once
    AllProps,
    ProjectProps,
    Purge,
    ResetHighlight,
    DeviceTable(ProjectScope),
    TerminalTable(ProjectScope),
    /// Renumber… on these sheets (Sheet Renumber dialog)
    Renumber(Vec<Id>),
    /// Sort these sheets by name in the places they take
    Sort(Vec<Id>),
    /// Sheet Properties for a folder's sheets
    PropsOf(Vec<Id>),
    /// U23: a new sheet at the end of this sheet's group (AC3 after AC1, AC2)
    NewInGroup(Id),
    /// F2 / Rename: edit the sheet's name in the tree
    Rename(Id),
    /// G138: a folder's Open / Close: every sheet in it
    OpenAll(Vec<Id>),
    CloseAll(Vec<Id>),
    /// G117: a =HLA folder's Rename (the same in-place editor as F2)
    RenameHla(String),
    /// G117: a folder's Highlight: every placed symbol on its sheets
    Highlight(Vec<Id>),
    /// G137 / G114: structure nodes
    Struct(StructCmd),
    /// G117: Cut (true) / Copy of these sheets onto the tree clipboard
    Clip(Vec<Id>, bool),
    /// G132: Paste into an =HLA folder or after a sheet
    Paste(Option<String>, Option<Id>),
}

/// G117 / G132: what Cut / Copy in a tree put on the tree's clipboard.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TreeClip {
    /// sheets to copy (cut: to move) on Paste
    Sheets { ids: Vec<Id>, cut: bool },
    /// devices: Copy pastes unplaced copies, Cut moves them to the target's = / +
    Devices { ids: Vec<Id>, cut: bool },
}

/// G137 / G114: what the structure-node dialog does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum StructKind {
    NewHla,
    NewLoc,
    Props,
}

/// The New Assignment / New Location / Structure Node Properties dialog's content.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StructDraft {
    pub kind: StructKind,
    pub hla: String,
    pub loc: String,
    pub description: String,
    pub attrs: Vec<(String, String)>,
}

impl StructDraft {
    pub(crate) fn new(p: &Project, kind: StructKind, hla: &str, loc: &str) -> Self {
        let node = p.struct_node(hla, loc);
        StructDraft {
            kind,
            hla: hla.into(),
            loc: loc.into(),
            description: if kind == StructKind::Props { node.map(|n| n.description.clone()).unwrap_or_default() } else { String::new() },
            attrs: if kind == StructKind::Props { node.map(|n| n.attrs.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default() } else { vec![] },
        }
    }
}

/// New Object ▸ Assignment (a sibling =HLA, or a sibling +LOC under a +LOC folder) and
/// New Sub-Object ▸ Location (under an =HLA folder): the entries a folder menu adds (G137).
fn new_node_item(app: &App, ui: &mut egui::Ui, hla: &str, loc: Option<&str>, sub: bool) -> Option<StructCmd> {
    let p = &app.project;
    let (label, kind) = match (sub, loc) {
        (false, None) => ("Assignment...", StructKind::NewHla),
        _ => ("Location...", StructKind::NewLoc),
    };
    // a sub-object of a +LOC folder: none (the structure has two levels)
    let ok = !(sub && loc.is_some()) && (kind == StructKind::NewHla || !hla.is_empty());
    (ok && item(ui, label, "", true)).then(|| StructCmd::Open(StructDraft::new(p, kind, if kind == StructKind::NewHla { "" } else { hla }, "")))
}

/// The structure-node entries of a folder menu (Sheets and Devices trees): Structure Node
/// Properties and Delete of an empty node (G137, G114).
fn struct_items(app: &App, ui: &mut egui::Ui, hla: &str, loc: Option<&str>) -> Option<StructCmd> {
    let mut out = None;
    let p = &app.project;
    let l = loc.unwrap_or("");
    if item(ui, "Structure Node Properties...", "", !hla.is_empty()) {
        out = Some(StructCmd::Open(StructDraft::new(p, StructKind::Props, hla, l)));
    }
    let empty = !hla.is_empty() && p.struct_node(hla, l).is_some() && !p.area_in_use(hla, loc);
    if item(ui, "Delete Empty Node", "", empty) {
        out = Some(StructCmd::Remove(hla.to_string(), l.to_string()));
    }
    out
}

/// A structure-node command from a tree menu.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum StructCmd {
    Open(StructDraft),
    Remove(String, String),
}

/// Where sheets dragged in the Sheets tree are dropped.
pub(crate) enum SheetDrop {
    /// in front of this sheet, into its folder
    Sheet(Id),
    /// into a =/+ folder (key of the tree node)
    Folder(String),
    /// onto the project: no = / +, at the end
    Project,
}

enum DevCmd {
    /// G137 / G114: structure nodes
    Struct(StructCmd),
    /// G132: paste the tree clipboard's devices into this = / +
    Paste(String, Option<String>),
    /// select a device or symbol in the tree (the Preview shows it), no jump
    Pick(TreePick),
    /// a folder that names no = / + picked: nothing stays picked (B8)
    PickNone,
    Goto(Id),
    Place(Id),
    OneByOne,
    /// place these symbols one after the other (device menu, G12)
    OneByOneOf(Vec<Id>),
    Props(Id),
    Table(ProjectScope),
    Delete(Id),
    /// G142: Delete, for a device with no placed symbol
    DeleteUnplaced(Id),
    Copy(ProjectScope),
    Highlight(Id),
    /// Insert Terminal Plan: the interactive strip editor.
    TermReport,
    /// Terminal Table: the generated Terminals report tab (G83/G81).
    TerminalTable(ProjectScope),
    NewTerminal(Id),
    PurgeStrip(String, String, String),
    SortStrip(String, String, String),
    DeleteStrip(String, String, String),
    /// Highlight every connected potential at these explicitly placed symbols (G79/G82).
    Signal(Vec<Id>),
    /// Ctrl+click: add or remove a device from the selection
    ToggleDev(Id),
    /// start dragging this device (with the other selected ones)
    DragDevs(Id),
    /// F2 / Rename: edit the device's name in the tree
    Rename(Id),
    /// the in-place name editor closed: the new name (None: Esc)
    RenameDone(Id, Option<String>),
    /// F2 / Rename on an =HLA (+LOC) folder
    RenameFolder(String, Option<String>),
    /// a folder's in-place name editor closed
    FolderRenameDone(TreeRename, Option<String>),
    /// a =HLA (+LOC) folder clicked: F2 renames it
    PickFolder(String, Option<String>),
    /// Properties of a =/+ folder: change the = / + of every device in it
    FolderProps(String, Option<String>),
    /// Strip Properties: the strip's designation and its own part
    StripProps(String, String, String),
    /// Make Assembly from the selected devices (and this one)
    MakeAssembly(Id),
    /// a part leaves its assembly
    LeaveAssembly(Id),
    /// every part leaves the assembly
    Dissolve(Id),
    /// store the assembly in its component and save it to the library
    SaveAssembly(Id),
    /// a strip's row picked (by its first terminal)
    PickStrip(Id),
}


/// The Ctrl / Shift state at the moment of this frame's click (the button events carry it),
/// so a quick Ctrl+click still counts even when Ctrl is let go in the same frame.
/// Context-menu request to open Tree Control Properties (set from &self menus).
pub(crate) const TREE_PROPS_REQ: &str = "ohm_tree_props_req";

fn click_mods(ui: &egui::Ui) -> egui::Modifiers {
    ui.input(|i| {
        i.events
            .iter()
            .rev()
            .find_map(|e| match e {
                egui::Event::PointerButton { button: egui::PointerButton::Primary, modifiers, .. } => Some(*modifiers),
                _ => None,
            })
            .map(|m| egui::Modifiers { command: m.command || i.modifiers.command, shift: m.shift || i.modifiers.shift, ..m })
            .unwrap_or(i.modifiers)
    })
}

/// "Tree Control Properties..." in a tree's right-click menu.
pub(crate) fn tree_props_item(ui: &mut egui::Ui) {
    if item(ui, "Tree Control Properties...", "", true) {
        ui.data_mut(|m| m.insert_temp(egui::Id::unique(TREE_PROPS_REQ), true));
        ui.close();
    }
}

/// Right-click menu of a =/+ folder in the Devices tree.
fn folder_menu(app: &App, r: &egui::Response, hla: &str, loc: Option<&str>, cmd: &mut Option<DevCmd>) {
    if r.long_touched() {
        return;
    }
    let devices: Vec<Id> = app.project.devices.values().filter(|d| d.hla == hla && loc.map(|l| d.loc == l).unwrap_or(true)).map(|d| d.id).collect();
    let name = match loc {
        Some(loc) => format!("{hla}/{loc}"),
        None => hla.to_string(),
    };
    r.context_menu(|ui| {
        if item(ui, "Device Table...", "", true) {
            *cmd = Some(DevCmd::Table(ProjectScope::Folder { name: name.clone(), sheets: vec![], devices: devices.clone() }));
        }
        if item(ui, "Rename", "F2", true) {
            *cmd = Some(DevCmd::RenameFolder(hla.to_string(), loc.map(str::to_string)));
        }
        // G132: devices cut / copied in this tree go into this folder's = / +
        if item(ui, "Paste", "Ctrl+V", matches!(app.tree_clip, Some(TreeClip::Devices { .. }))) {
            *cmd = Some(DevCmd::Paste(hla.to_string(), loc.map(str::to_string)));
        }
        ui.separator();
        if !hla.is_empty() {
            ui.menu_button("New Object", |ui| {
                if let Some(c) = new_node_item(app, ui, hla, loc, false) {
                    *cmd = Some(DevCmd::Struct(c));
                }
            });
            if loc.is_none() {
                ui.menu_button("New Sub-Object", |ui| {
                    if let Some(c) = new_node_item(app, ui, hla, loc, true) {
                        *cmd = Some(DevCmd::Struct(c));
                    }
                });
            }
        }
        if let Some(c) = struct_items(app, ui, hla, loc) {
            *cmd = Some(DevCmd::Struct(c));
        }
        ui.separator();
        // the guide: change = and + of all devices in a folder through its Properties
        if item(ui, "Properties...", "", true) {
            *cmd = Some(DevCmd::FolderProps(hla.to_string(), loc.map(str::to_string)));
        }
        tree_props_item(ui);
    });
}

/// One tree row with three columns. Returns the row's response.
#[allow(clippy::too_many_arguments)]
fn row(ui: &mut egui::Ui, indent: f32, expander: Option<bool>, icon: Icon, text: &str, place: &str, info: &str, selected: bool) -> egui::Response {
    let w = ui.available_width().max(COL_INFO + 80.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 19.0), Sense::click_and_drag());
    let vis = ui.visuals();
    let accent = vis.selection.stroke.color;
    let sel_bg = vis.selection.bg_fill;
    let txt_col = vis.text_color();
    let muted_col = vis.weak_text_color();
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 3.0, sel_bg);
        p.line_segment([rect.left_top() + vec2(1.0, 2.0), rect.left_bottom() + vec2(1.0, -2.0)], Stroke::new(2.0, accent));
    } else if resp.hovered() {
        p.rect_filled(rect, 3.0, vis.widgets.hovered.bg_fill);
    }
    let x = rect.min.x + 5.0 + indent;
    let cy = rect.center().y;
    if let Some(open) = expander {
        let glyph = if open { "▾" } else { "▸" };
        p.text(pos2(x + 4.0, cy), Align2::CENTER_CENTER, glyph, FontId::proportional(11.0), muted_col);
    }
    let ix = x + 13.0;
    let st = |c: Color32| Stroke::new(1.1, c);
    match icon {
        Icon::Project => {
            let pg = Rect::from_min_size(pos2(ix, cy - 6.0), vec2(10.0, 12.0));
            p.rect_filled(pg, 1.5, sel_bg);
            p.rect_stroke(pg, 1.5, st(accent), StrokeKind::Inside);
            p.line_segment([pos2(pg.min.x + 2.5, cy - 2.0), pos2(pg.max.x - 2.5, cy - 2.0)], Stroke::new(1.2, accent));
            p.line_segment([pos2(pg.min.x + 2.5, cy + 1.5), pos2(pg.max.x - 2.5, cy + 1.5)], Stroke::new(1.0, muted_col));
        }
        Icon::Folder => {
            let f = Rect::from_min_size(pos2(ix, cy - 4.5), vec2(13.0, 9.5));
            p.rect_filled(f, 1.5, Color32::from_rgba_unmultiplied(235, 179, 67, 56));
            p.rect_stroke(f, 1.5, st(Color32::from_rgb(196, 142, 24)), StrokeKind::Inside);
            p.line_segment([pos2(ix + 1.0, cy - 5.5), pos2(ix + 6.0, cy - 5.5)], Stroke::new(1.4, Color32::from_rgb(196, 142, 24)));
        }
        Icon::Device => {
            let b = Rect::from_min_size(pos2(ix, cy - 5.0), vec2(11.0, 10.0));
            p.rect_filled(b, 2.0, Color32::from_rgba_unmultiplied(40, 180, 75, 42));
            p.rect_stroke(b, 2.0, Stroke::new(1.3, Color32::from_rgb(40, 175, 78)), StrokeKind::Inside);
            p.line_segment([pos2(b.center().x - 2.5, cy), pos2(b.center().x + 2.5, cy)], Stroke::new(1.3, Color32::from_rgb(40, 175, 78)));
            p.line_segment([pos2(b.center().x, cy - 2.5), pos2(b.center().x, cy + 2.5)], Stroke::new(1.3, Color32::from_rgb(40, 175, 78)));
        }
        Icon::Strip => {
            let g = muted_col;
            for i in 0..4 {
                let b = Rect::from_min_size(pos2(ix + i as f32 * 3.1, cy - 4.0), vec2(2.8, 7.5));
                p.rect_filled(b, 0.5, vis.faint_bg_color);
                p.rect_stroke(b, 0.5, st(g), StrokeKind::Inside);
            }
            p.line_segment([pos2(ix - 0.5, cy + 4.5), pos2(ix + 12.5, cy + 4.5)], Stroke::new(1.4, accent));
        }
        Icon::Terminal => {
            let b = Rect::from_min_size(pos2(ix, cy - 3.5), vec2(12.0, 7.5));
            p.rect_filled(b, 1.0, Color32::from_rgba_unmultiplied(40, 180, 75, 50));
            p.rect_stroke(b, 1.0, st(Color32::from_rgb(40, 175, 78)), StrokeKind::Inside);
            p.circle_stroke(b.center(), 2.0, Stroke::new(1.1, Color32::from_rgb(40, 175, 78)));
        }
        Icon::Panel => {
            let b = Rect::from_min_size(pos2(ix + 1.0, cy - 5.5), vec2(10.0, 11.0));
            p.rect_filled(b, 1.5, Color32::from_rgba_unmultiplied(235, 179, 67, 56));
            p.rect_stroke(b, 1.5, st(Color32::from_rgb(196, 142, 24)), StrokeKind::Inside);
            p.line_segment([pos2(b.min.x + 3.0, b.min.y + 2.0), pos2(b.min.x + 3.0, b.max.y - 2.0)], st(Color32::from_rgb(196, 142, 24)));
        }
        Icon::SymPlaced => {
            p.circle_filled(pos2(ix + 5.0, cy), 3.6, BLUE);
        }
        Icon::SymOpen => {
            p.circle_stroke(pos2(ix + 5.0, cy), 3.6, Stroke::new(1.5, YELLOW));
        }
        Icon::Pin => {
            p.line_segment([pos2(ix, cy), pos2(ix + 8.5, cy)], Stroke::new(1.8, BLUE));
            p.circle_filled(pos2(ix + 8.5, cy), 2.3, BLUE);
        }
    }
    let tx = ix + 17.0;
    let col1 = rect.min.x + COL_PLACE;
    let col2 = rect.min.x + COL_INFO;
    let clip1 = p.with_clip_rect(Rect::from_min_max(rect.min, pos2(if place.is_empty() && info.is_empty() { rect.max.x } else { col1 - 3.0 }, rect.max.y)));
    clip1.text(pos2(tx, cy), Align2::LEFT_CENTER, text, FontId::proportional(12.0), txt_col);
    p.with_clip_rect(Rect::from_min_max(pos2(col1, rect.min.y), pos2(col2 - 3.0, rect.max.y)))
        .text(pos2(col1 + 4.0, cy), Align2::LEFT_CENTER, place, FontId::proportional(11.5), muted_col);
    p.text(pos2(col2 + 4.0, cy), Align2::LEFT_CENTER, info, FontId::proportional(11.5), muted_col);
    resp
}

fn header(ui: &mut egui::Ui, cols: &[&str]) {
    let w = ui.available_width().max(COL_INFO + 80.0);
    let (hr, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
    let vis = ui.visuals();
    let p = ui.painter();
    p.rect_filled(hr, 0.0, vis.faint_bg_color);
    let border = vis.widgets.noninteractive.bg_stroke.color;
    let muted = vis.weak_text_color();
    let xs = [0.0, COL_PLACE, COL_INFO];
    for (i, c) in cols.iter().enumerate() {
        let x = hr.min.x + xs[i];
        if i > 0 {
            p.line_segment([pos2(x, hr.min.y), pos2(x, hr.max.y + 2000.0)], Stroke::new(1.0, border));
        }
        p.text(pos2(x + 6.0, hr.center().y), Align2::LEFT_CENTER, *c, FontId::proportional(11.5), muted);
    }
}

/// Sheets of one sheet code (document, G58) under an =HLA in the Sheets tree.
pub(crate) struct SheetGroup {
    /// the sheet code (document number, U23: whatever kind each sheet says)
    pub key: String,
    /// folder text: the document number (empty: the sheets sit right under the =HLA)
    pub label: String,
    pub sheets: Vec<Id>,
}

/// The Sheets tree's structure: every =HLA (sheets without one first, then in the order the
/// sheets, devices and fields name them) with its sheets grouped by sheet code, in project order.
pub(crate) fn sheet_groups(p: &Project) -> Vec<(String, Vec<SheetGroup>)> {
    let mut out: Vec<(String, Vec<SheetGroup>)> = vec![(String::new(), vec![])];
    let hla = |h: &str, out: &mut Vec<(String, Vec<SheetGroup>)>| -> usize {
        match out.iter().position(|(x, _)| x == h) {
            Some(i) => i,
            None => {
                out.push((h.to_string(), vec![]));
                out.len() - 1
            }
        }
    };
    for s in &p.sheets {
        let i = hla(&s.hla, &mut out);
        let key = s.document_no();
        let groups = &mut out[i].1;
        match groups.iter_mut().find(|g| g.key == key) {
            Some(g) => g.sheets.push(s.id),
            None => groups.push(SheetGroup { label: key.clone(), key, sheets: vec![s.id] }),
        }
    }
    for d in p.devices.values().filter(|d| !d.hla.is_empty() && p.device_comp(d).map(|c| c.kind != CompKind::SignalRef).unwrap_or(false)) {
        hla(&d.hla, &mut out);
    }
    for f in p.fields.values().filter(|f| !f.hla.is_empty()) {
        hla(&f.hla, &mut out);
    }
    // G137: =HLA nodes created on their own, empty until something takes them
    for n in &p.structure {
        hla(&n.hla, &mut out);
    }
    out
}

/// Persistent key of a sheet-code folder.
fn doc_folder_key(hla: &str, code: &str) -> String {
    format!("h{hla}d|{code}")
}

fn open_state(ui: &mut egui::Ui, key: &str) -> (egui::Id, bool) {
    let id = ui.make_persistent_id(("ptree", key));
    // everything below the project starts collapsed, as the original opens a project; a sheet
    // code (document) starts open, so its sheets show once its =HLA is opened
    let open = ui.data_mut(|d| *d.get_temp_mut_or(id, key.contains('|')));
    (id, open)
}

/// What Delete in a tree removes, once the query is answered (B8, G140).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TreeDelete {
    Sheets(Vec<Id>),
    /// devices none of whose symbols is placed (G142; placed ones need Delete Forced)
    Devices(Vec<Id>),
}

/// Tree Control Properties being edited: the tree shown, the given structure and every tree's
/// hierarchy.
#[derive(Clone)]
pub(crate) struct TreeDraft {
    pub tab: TreeKind,
    pub layout: TreeLayout,
    pub cfg: TreeConfigs,
}

/// The sheet code of a sheet-group folder key (None for an =HLA folder).
fn folder_code(key: &str) -> Option<&str> {
    key.split_once("d|").map(|(_, c)| c)
}

const RENAME_BUF: &str = "tree_rename_buf";

/// The in-place name editor of a tree row (F2): Some(Some(name)) on Enter or a click
/// elsewhere, Some(None) on Esc, None while it is being edited.
fn rename_box(ui: &mut egui::Ui, r: Rect, t: TreeRename, name: &str) -> Option<Option<String>> {
    let id = egui::Id::unique(RENAME_BUF);
    let (_, mut s, first): (TreeRename, String, bool) = ui.data(|d| d.get_temp(id)).filter(|x: &(TreeRename, String, bool)| x.0 == t).unwrap_or((t.clone(), name.to_string(), true));
    // floated over the row, so the tree's rows keep their places
    let resp = egui::Area::new(egui::Id::unique("tree_rename_area"))
        .order(egui::Order::Foreground)
        .fixed_pos(r.min)
        .show(ui.ctx(), |ui| ui.add(egui::TextEdit::singleline(&mut s).id_salt("tree_rename").font(FontId::proportional(12.0)).margin(egui::Margin::symmetric(2, 1)).desired_width(r.width())))
        .inner;
    if first {
        resp.request_focus();
        // the whole name selected, ready to be typed over
        let te = resp.id;
        let mut st = egui::text_edit::TextEditState::load(ui.ctx(), te).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(s.chars().count()))));
        st.store(ui.ctx(), te);
    }
    if resp.lost_focus() {
        ui.data_mut(|d| d.remove::<(TreeRename, String, bool)>(id));
        return Some(if ui.input(|i| i.key_pressed(egui::Key::Escape)) { None } else { Some(s) });
    }
    ui.data_mut(|d| d.insert_temp(id, (t, s, false)));
    None
}

impl App {
    /// The Sheets tree, drawn the way the running original draws it (measured on its screen):
    /// a "Sheets" column header; Windows tree styling with dotted connector lines, 9 px +/-
    /// boxes and 20 px per level; the project name in bold with a stacked-pages icon; each sheet
    /// with a check box (ticked while the sheet is open) and a page icon with a folded corner;
    /// yellow folders for structure nodes. Sheets without structure come first, then the
    /// =assignment nodes, then +location-only nodes, each in the order the structure was created
    /// (not alphabetical: +S1.R before +S1.D in the reference). Every structure node of the
    /// project is listed, also those without sheets, and each assignment ends with a
    /// "<Location>" node for its sheets without a location. Only sheets are listed here.
    pub(crate) fn sheet_tree(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        ui.spacing_mut().item_spacing.y = 0.0;
        // Ctrl+click on an empty part of a sheet: open the folders the sheet is in
        let reveal = self.reveal_sheet.take();
        if let Some(s) = reveal.and_then(|id| self.project.sheet(id)) {
            let keys = vec![format!("h{}", s.hla), doc_folder_key(&s.hla, &s.document_no())];
            for k in keys {
                let id = ui.make_persistent_id(("ptree", format!("st3{k}").as_str()));
                ui.data_mut(|m| m.insert_temp(id, true));
            }
        }
        let w = ui.available_width();
        let (hr, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
        ui.painter().text(hr.min + vec2(5.0, 9.0), Align2::LEFT_CENTER, "Sheets", FontId::proportional(12.0), pal.text);
        let mut cmd: Option<SheetCmd> = None;
        let mut clicked: Option<Id> = None;
        let mut dbl: Option<(Id, bool)> = None;
        let mut toggled_open: Option<Id> = None;
        let n_sel = self.sheet_sel.len();
        let has_hi = !self.hi_nets.is_empty() || !self.hi_gates.is_empty();
        let has_clip = matches!(self.tree_clip, Some(TreeClip::Sheets { .. }));
        let dirty = if self.project.rev != self.saved_rev { "*" } else { "" };

        // ── =HLA folders (also those only devices or fields use), each with its sheets by
        // sheet code (document, G58): =HLA ▸ RA ▸ RA1 … RA5 ──
        enum K {
            Project,
            Folder(String, Option<Id>),
            Sheet(Id),
        }
        struct N {
            depth: usize,
            last: bool,
            kind: K,
            text: String,
            open: Option<bool>,
            key: String,
        }
        /// A tree item before it is flattened into rows.
        enum T {
            Folder { key: String, text: String, children: Vec<T> },
            Sheet(Id),
        }
        let sheets = self.project.sheets.clone();
        let stale = self.stale_reports.clone();
        let sep_loc = self.project.settings.sep_loc.clone();
        let label = |s: &Sheet| {
            let mut base = if s.report == Some(ReportKind::Terminals) && !s.title.is_empty() { format!("{} {}", s.name, s.title) } else { s.name.clone() };
            // the location the folders no longer show
            if !s.loc.is_empty() {
                base += &format!(" {sep_loc}{}", s.loc);
            }
            // a generated list that no longer matches the project
            if s.report.map(|k| stale.contains(&k)).unwrap_or(false) {
                format!("{base}  ⚠ out of date")
            } else {
                base
            }
        };
        // the = / + a sheet dropped on a folder takes (None: keeps its location, guide p. 2270)
        let mut areas: std::collections::HashMap<String, (String, Option<String>)> = Default::default();
        // the sheets of each folder (its sheets selected with a click on it)
        let mut members_of: std::collections::HashMap<String, Vec<Id>> = Default::default();
        let mut top: Vec<T> = vec![];
        for (h, groups) in sheet_groups(&self.project) {
            let hkey = format!("h{h}");
            let mut items: Vec<T> = vec![];
            for g in groups {
                if g.label.is_empty() {
                    items.extend(g.sheets.iter().map(|id| T::Sheet(*id)));
                    continue;
                }
                let key = doc_folder_key(&h, &g.key);
                areas.insert(key.clone(), (h.clone(), None));
                members_of.insert(key.clone(), g.sheets.clone());
                items.push(T::Folder { key, text: g.label.clone(), children: g.sheets.iter().map(|id| T::Sheet(*id)).collect() });
            }
            if h.is_empty() {
                top.extend(items);
            } else {
                areas.insert(hkey.clone(), (h.clone(), None));
                members_of.insert(hkey.clone(), sheets.iter().filter(|s| s.hla == h).map(|s| s.id).collect());
                top.push(T::Folder { key: hkey, text: format!("{}{h}", self.project.settings.sep_hla), children: items });
            }
        }
        // a tree sorted by the user's keys (Tree Control Properties ▸ Sort by): folders per
        // level instead of the given structure; a folder's = / + (where its levels name them)
        // is what a sheet dropped on it takes
        let scfg = self.project.settings.trees.sheets.clone();
        let sorted = scfg.sort_by && !scfg.levels.is_empty();
        if sorted {
            use crate::treecfg::{folder_label, group, sheet_value, Group};
            areas.clear();
            members_of.clear();
            let items: Vec<(Id, Vec<String>)> = sheets.iter().map(|s| (s.id, scfg.levels.iter().map(|l| sheet_value(&self.project, s, &l.key)).collect())).collect();
            let root = group(&items, &scfg.levels);
            fn all(g: &Group<Id>, out: &mut Vec<Id>) {
                out.extend(g.items.iter().copied());
                for x in &g.groups {
                    all(x, out);
                }
            }
            fn conv(g: &Group<Id>, levels: &[TreeLevel], st: &Settings, areas: &mut std::collections::HashMap<String, (String, Option<String>)>, members_of: &mut std::collections::HashMap<String, Vec<Id>>, order: &[Id]) -> Vec<T> {
                let mut out = vec![];
                for sub in &g.groups {
                    let key = format!("q{}", sub.path.join("\u{1}"));
                    let val = |k: TreeKey| levels.iter().take(sub.level + 1).position(|l| l.key == k).map(|i| sub.path[i].clone()).filter(|v| !v.is_empty());
                    if let Some(h) = val(TreeKey::Hla) {
                        areas.insert(key.clone(), (h, val(TreeKey::Loc)));
                    }
                    let mut m = vec![];
                    all(sub, &mut m);
                    m.sort_by_key(|id| order.iter().position(|x| x == id));
                    members_of.insert(key.clone(), m);
                    out.push(T::Folder { key, text: folder_label(st, &levels[sub.level].key, &sub.value), children: conv(sub, levels, st, areas, members_of, order) });
                }
                out.extend(g.items.iter().map(|id| T::Sheet(*id)));
                out
            }
            let order: Vec<Id> = sheets.iter().map(|s| s.id).collect();
            top = conv(&root, &scfg.levels, &self.project.settings, &mut areas, &mut members_of, &order);
        }
        let mut nodes: Vec<N> = vec![N { depth: 0, last: true, kind: K::Project, text: format!("{}{}", self.project.name, dirty), open: Some(true), key: "proj".into() }];
        let open_of = |ui: &mut egui::Ui, key: &str| open_state(ui, &format!("st3{key}")).1;
        fn first_sheet(t: &T) -> Option<Id> {
            match t {
                T::Sheet(id) => Some(*id),
                T::Folder { children, .. } => children.iter().find_map(first_sheet),
            }
        }
        fn flatten(ui: &mut egui::Ui, items: &[T], depth: usize, nodes: &mut Vec<N>, label: &dyn Fn(&Sheet) -> String, sheets: &[Sheet], open_of: &dyn Fn(&mut egui::Ui, &str) -> bool) {
            let n = items.len();
            for (i, t) in items.iter().enumerate() {
                let last = i + 1 == n;
                match t {
                    T::Sheet(id) => {
                        let text = sheets.iter().find(|s| s.id == *id).map(label).unwrap_or_default();
                        nodes.push(N { depth, last, kind: K::Sheet(*id), text, open: None, key: String::new() });
                    }
                    T::Folder { key, text, children } => {
                        let o = open_of(ui, key);
                        nodes.push(N { depth, last, kind: K::Folder(key.clone(), first_sheet(t)), text: text.clone(), open: if children.is_empty() { None } else { Some(o) }, key: key.clone() });
                        if o {
                            flatten(ui, children, depth + 1, nodes, label, sheets, open_of);
                        }
                    }
                }
            }
        }
        flatten(ui, &top, 1, &mut nodes, &label, &sheets, &open_of);

        // G17: flat layout of the IEC template: every sheet right under the project, "1 =A1 +CAB"
        if self.project.settings.tree_layout == TreeLayout::Flat && !sorted {
            nodes.truncate(1);
            let n = sheets.len();
            for (i, s) in sheets.iter().enumerate() {
                let mut t = label(s);
                if !s.hla.is_empty() {
                    t += &format!(" {}{}", self.project.settings.sep_hla, s.hla);
                }
                if !s.loc.is_empty() {
                    t += &format!(" {}{}", self.project.settings.sep_loc, s.loc);
                }
                nodes.push(N { depth: 1, last: i + 1 == n, kind: K::Sheet(s.id), text: t, open: None, key: String::new() });
            }
        }

        // ── draw ──
        const LEVEL: f32 = 20.0;
        const ROW: f32 = 16.0;
        let dot = pal.border_hi;
        let ink = pal.text;
        let box_edge = if pal.is_dark { pal.border_hi } else { Color32::BLACK };
        let fsel_id = ui.make_persistent_id("sheet_tree_folder_sel");
        let sel_folder: Option<String> = ui.data(|d| d.get_temp(fsel_id));
        let mut new_folder_sel: Option<Option<String>> = None;
        let mut select_all = false;
        // "has more siblings below" per depth, to continue vertical lines through deeper rows
        let mut more: Vec<bool> = vec![false; 8];
        // sheets in the order the tree shows them (Shift+click ranges, drag and drop)
        let visible: Vec<Id> = nodes.iter().filter_map(|n| if let K::Sheet(id) = n.kind { Some(id) } else { None }).collect();
        let mut drop_at: Option<(SheetDrop, Rect)> = None;
        let mut start_drag: Option<Id> = None;
        // U23: a sheet-group folder dragged: all its sheets
        let mut start_group_drag: Option<Vec<Id>> = None;
        let mut rename_done: Option<(TreeRename, Option<String>)> = None;
        let renaming_hla = match &self.tree_rename {
            Some(TreeRename::Hla(h)) => Some(h.clone()),
            _ => None,
        };
        for n in &nodes {
            let (rect, resp) = ui.allocate_exact_size(vec2(w.max(200.0), ROW), Sense::click_and_drag());
            let p = ui.painter().clone();
            let x0 = rect.min.x + 2.0;
            let cy = rect.center().y.round() + 0.5;
            let cx = |d: usize| (x0 + 8.0 + d as f32 * LEVEL).round() + 0.5;
            // 1-pixel dots every 2 pixels, like the Windows tree control
            let ppp = ui.ctx().pixels_per_point();
            let px = 1.0 / ppp;
            // exact pixel squares in a mesh: no edge smoothing, so single-pixel dots stay crisp
            let snap = |v: f32| (v * ppp).floor() / ppp;
            let dotted_v = |x: f32, y0: f32, y1: f32| {
                let mut m = egui::Mesh::default();
                let xs = snap(x);
                let mut y = (y0 * ppp).ceil() / ppp;
                while y < y1 {
                    m.add_colored_rect(Rect::from_min_size(pos2(xs, y), vec2(px, px)), dot);
                    y += 2.0 * px;
                }
                p.add(egui::Shape::mesh(m));
            };
            let dotted_h = |xa: f32, xb: f32, y: f32| {
                let mut m = egui::Mesh::default();
                let ys = snap(y);
                let mut x = (xa * ppp).ceil() / ppp;
                while x < xb {
                    m.add_colored_rect(Rect::from_min_size(pos2(x, ys), vec2(px, px)), dot);
                    x += 2.0 * px;
                }
                p.add(egui::Shape::mesh(m));
            };
            // ancestors' continuing lines
            for d in 1..n.depth {
                if more[d] {
                    dotted_v(cx(d), rect.min.y, rect.max.y);
                }
            }
            // own connector
            if n.depth > 0 {
                let x = cx(n.depth);
                dotted_v(x, rect.min.y, if n.last { cy } else { rect.max.y });
                dotted_h(x, x + 13.0, cy);
            }
            more[n.depth] = !n.last;
            // children's line starts below an open node
            if n.open == Some(true) {
                more[n.depth + 1] = true;
            }
            // +/- box (the project's sits at level 0)
            let bx = cx(n.depth);
            if let Some(o) = n.open {
                let b = Rect::from_center_size(pos2(bx, cy), vec2(9.0, 9.0));
                p.rect_filled(b, 0.0, pal.well);
                p.rect_stroke(b, 0.0, Stroke::new(1.0, pal.border_hi), StrokeKind::Inside);
                p.line_segment([pos2(bx - 2.5, cy), pos2(bx + 2.5, cy)], Stroke::new(1.0, pal.text));
                if !o {
                    p.line_segment([pos2(bx, cy - 2.5), pos2(bx, cy + 2.5)], Stroke::new(1.0, pal.text));
                }
            }
            let ix = bx + 12.0;
            let mut tx = bx + 34.0;
            let mut highlight: Option<(Color32, Color32)> = None;
            match &n.kind {
                K::Project => {
                    // two stacked pages
                    let a = Rect::from_min_size(pos2(ix + 0.5, cy - 6.5), vec2(8.0, 10.0));
                    let b = Rect::from_min_size(pos2(ix + 3.5, cy - 3.5), vec2(8.0, 10.0));
                    for r in [a, b] {
                        p.rect_filled(r, 0.0, Color32::WHITE);
                        p.rect_stroke(r, 0.0, Stroke::new(1.0, box_edge), StrokeKind::Inside);
                    }
                    p.line_segment([pos2(b.max.x - 3.0, b.min.y), pos2(b.max.x, b.min.y + 3.0)], Stroke::new(1.0, box_edge));
                }
                // a sheet code (document): a stack of blue-edged pages, not a structure folder
                K::Folder(key, _) if key.contains('|') => {
                    let edge = Color32::from_rgb(40, 100, 170);
                    let back = Color32::from_rgb(200, 222, 245);
                    for k in [0.0, 3.0] {
                        let r = Rect::from_min_size(pos2(ix + k + 0.5, cy - 6.5 + k), vec2(9.0, 11.0));
                        p.rect_filled(r, 0.0, back);
                        p.rect_stroke(r, 0.0, Stroke::new(1.0, edge), StrokeKind::Inside);
                    }
                    let f = Rect::from_min_size(pos2(ix + 6.5, cy - 0.5), vec2(9.0, 7.0));
                    p.rect_filled(f, 0.0, Color32::WHITE);
                    p.rect_stroke(f, 0.0, Stroke::new(1.0, edge), StrokeKind::Inside);
                    for dy in [2.0, 4.5] {
                        p.line_segment([pos2(f.min.x + 2.0, f.min.y + dy), pos2(f.max.x - 2.0, f.min.y + dy)], Stroke::new(1.0, edge));
                    }
                    tx = ix + 22.0;
                    if sel_folder.as_deref() == Some(key.as_str()) {
                        highlight = Some((pal.accent, pal.accent_fg));
                    }
                }
                K::Folder(key, _) => {
                    let open_icon = n.open == Some(true);
                    let body = Color32::from_rgb(248, 214, 102);
                    let edge = Color32::from_rgb(190, 140, 30);
                    let tab = Rect::from_min_size(pos2(ix, cy - 6.0), vec2(6.0, 3.0));
                    p.rect_filled(tab, 1.0, body);
                    p.rect_stroke(tab, 1.0, Stroke::new(1.0, edge), StrokeKind::Inside);
                    let r = Rect::from_min_size(pos2(ix, cy - 4.0), vec2(15.0, 10.0));
                    p.rect_filled(r, 1.0, body);
                    p.rect_stroke(r, 1.0, Stroke::new(1.0, edge), StrokeKind::Inside);
                    if open_icon {
                        p.add(egui::Shape::convex_polygon(
                            vec![pos2(ix + 2.0, cy - 1.0), pos2(ix + 17.0, cy - 1.0), pos2(ix + 14.0, cy + 6.0), pos2(ix, cy + 6.0)],
                            Color32::from_rgb(252, 230, 140),
                            Stroke::new(1.0, edge),
                        ));
                    }
                    tx = ix + 22.0;
                    if sel_folder.as_deref() == Some(key.as_str()) {
                        highlight = Some((pal.accent, pal.accent_fg));
                    }
                }
                K::Sheet(id) => {
                    if reveal == Some(*id) {
                        resp.scroll_to_me(Some(egui::Align::Center));
                    }
                    // check box (open sheet = red tick), then the page with a folded corner
                    let cb = Rect::from_min_size(pos2(ix - 3.0, cy - 5.5), vec2(11.0, 11.0));
                    p.rect_filled(cb, 0.0, Color32::WHITE);
                    p.rect_stroke(cb, 0.0, Stroke::new(1.0, box_edge), StrokeKind::Inside);
                    if self.open_sheets.contains(id) {
                        let red = Stroke::new(1.6, Color32::from_rgb(220, 20, 20));
                        p.line_segment([pos2(cb.min.x + 2.0, cy), pos2(cb.min.x + 4.5, cy + 2.5)], red);
                        p.line_segment([pos2(cb.min.x + 4.5, cy + 2.5), pos2(cb.max.x - 2.0, cy - 3.0)], red);
                    }
                    let pg = Rect::from_min_size(pos2(ix + 12.0, cy - 6.5), vec2(10.0, 13.0));
                    p.rect_filled(pg.translate(vec2(1.0, 1.0)), 0.0, Color32::from_rgb(120, 120, 120));
                    p.add(egui::Shape::convex_polygon(
                        vec![pg.min, pos2(pg.max.x - 4.0, pg.min.y), pos2(pg.max.x, pg.min.y + 4.0), pg.max, pos2(pg.min.x, pg.max.y)],
                        Color32::WHITE,
                        Stroke::new(1.0, box_edge),
                    ));
                    p.add(egui::Shape::convex_polygon(
                        vec![pos2(pg.max.x - 4.0, pg.min.y), pos2(pg.max.x, pg.min.y + 4.0), pos2(pg.max.x - 4.0, pg.min.y + 4.0)],
                        Color32::from_rgb(150, 150, 150),
                        Stroke::new(1.0, box_edge),
                    ));
                    tx = ix + 31.0;
                    if self.sheet_sel.contains(id) && sel_folder.is_none() {
                        highlight = Some((pal.accent, pal.accent_fg));
                    } else if *id == self.cur_sheet {
                        highlight = Some((pal.accent_soft, pal.accent_hi));
                    }
                }
            }
            let font = if matches!(n.kind, K::Project) { FontId::new(12.0, egui::FontFamily::Name("bold".into())) } else { FontId::proportional(12.0) };
            let color = highlight.map(|h| h.1).unwrap_or(ink);
            if let Some((bg, _)) = highlight {
                p.rect_filled(Rect::from_min_max(pos2(tx - 3.0, rect.min.y), rect.max), 2.0, bg);
            }
            match &n.kind {
                K::Folder(key, _) if renaming_hla.as_ref().map(|h| format!("h{h}") == *key).unwrap_or(false) => {
                    let h = renaming_hla.clone().unwrap_or_default();
                    let r = Rect::from_min_max(pos2(tx - 3.0, cy - 9.0), pos2((tx + 160.0).min(rect.max.x), rect.max.y));
                    if let Some(res) = rename_box(ui, r, TreeRename::Hla(h.clone()), &h) {
                        rename_done = Some((TreeRename::Hla(h), res));
                    }
                }
                &K::Sheet(id) if self.tree_rename == Some(TreeRename::Sheet(id)) => {
                    let r = Rect::from_min_max(pos2(tx - 3.0, cy - 9.0), pos2((tx + 160.0).min(rect.max.x), rect.max.y));
                    let name = sheets.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
                    if let Some(res) = rename_box(ui, r, TreeRename::Sheet(id), &name) {
                        rename_done = Some((TreeRename::Sheet(id), res));
                    }
                }
                _ => {
                    p.text(pos2(tx, cy), Align2::LEFT_CENTER, &n.text, font, color);
                }
            }

            // interaction
            let hit = resp.interact_pointer_pos();
            let on_box = hit.map(|q| n.open.is_some() && (q.x - bx).abs() <= 6.0).unwrap_or(false);
            let on_check = hit.map(|q| matches!(n.kind, K::Sheet(_)) && q.x >= ix - 4.0 && q.x <= ix + 9.0).unwrap_or(false);
            // drag and drop: a sheet row drags the sheet (or all selected sheets)
            if let K::Sheet(id) = &n.kind {
                if resp.drag_started() {
                    start_drag = Some(*id);
                }
            }
            if self.sheet_drag.is_some() {
                if let Some(pp) = ui.ctx().pointer_latest_pos() {
                    if rect.contains(pp) {
                        let t = match &n.kind {
                            K::Project => SheetDrop::Project,
                            K::Folder(k, _) => SheetDrop::Folder(k.clone()),
                            K::Sheet(id) => SheetDrop::Sheet(*id),
                        };
                        drop_at = Some((t, rect));
                    }
                }
            }
            // B7: touch long-press should not trigger context menus inadvertently on tree rows
            let is_long_touch = resp.long_touched();
            match &n.kind {
                K::Project => {
                    // U2: clicking the project selects every sheet (then Sheet Properties edits all)
                    if resp.clicked() || resp.secondary_clicked() {
                        select_all = true;
                    }
                    if !is_long_touch {
                    resp.context_menu(|ui| {
                        ui.menu_button("New Sub-Object", |ui| {
                            if item(ui, "Sheet...", "", true) {
                                cmd = Some(SheetCmd::NewSheet(None));
                            }
                            // G137: an =HLA folder before any sheet has it
                            if item(ui, "Assignment...", "", true) {
                                cmd = Some(SheetCmd::Struct(StructCmd::Open(StructDraft::new(&self.project, StructKind::NewHla, "", ""))));
                            }
                        });
                        if item(ui, "Purge Unused Objects", "", true) {
                            cmd = Some(SheetCmd::Purge);
                        }
                        ui.separator();
                        let first_sheet = self.project.sheets.first().map(|s| s.id);
                        if item(ui, "Open", "", first_sheet.is_some()) {
                            cmd = first_sheet.map(SheetCmd::Open);
                        }
                        crate::menus::planned(ui, "Open read only", "");
                        crate::menus::planned(ui, "Open Referenced Sheets Read-Only", "");
                        ui.separator();
                        crate::menus::planned(ui, "Export Drawing... (writer not implemented)", "");
                        if item(ui, "Export DXF...", "", true) {
                            cmd = Some(SheetCmd::Draw(ProjectScope::Project, crate::app::DrawFormat::Dxf));
                        }
                        if item(ui, "Export PDF...", "", true) {
                            cmd = Some(SheetCmd::Pdf(ProjectScope::Project));
                        }
                        if item(ui, "Export as Image (SVG)...", "", true) {
                            cmd = Some(SheetCmd::Draw(ProjectScope::Project, crate::app::DrawFormat::Svg));
                        }
                        if item(ui, "Print...", "Ctrl+P", true) {
                            cmd = Some(SheetCmd::Print(ProjectScope::Project));
                        }
                        ui.separator();
                        crate::menus::planned(ui, "Lock Structure", "");
                        crate::menus::planned(ui, "Lock Objects", "Ctrl+L");
                        if item(ui, "Renumber...", "", true) {
                            cmd = Some(SheetCmd::Renumber(self.project.sheets.iter().map(|s| s.id).collect()));
                        }
                        if item(ui, "Reset Highlight", "", has_hi) {
                            cmd = Some(SheetCmd::ResetHighlight);
                        }
                        if item(ui, "Sort", "", true) {
                            cmd = Some(SheetCmd::Sort(self.project.sheets.iter().map(|s| s.id).collect()));
                        }
                        ui.separator();
                        crate::menus::planned(ui, "Group Objects", "");
                        ui.separator();
                        crate::menus::planned(ui, "Ignore for Cabling Table", "");
                        crate::menus::planned(ui, "Allow for Cabling Table", "");
                        ui.separator();
                        if item(ui, "Project Properties...", "", true) {
                            cmd = Some(SheetCmd::ProjectProps);
                        }
                        let prop_sheet = if self.picked_sheet() != 0 { Some(self.picked_sheet()) } else { first_sheet };
                        if item(ui, "Sheet Properties...", "", n_sel > 1 || prop_sheet.is_some()) {
                            cmd = if n_sel > 1 { Some(SheetCmd::MultiProps) } else { prop_sheet.map(SheetCmd::Props) };
                        }
                        if item(ui, "Properties of All Sheets...", "", !self.project.sheets.is_empty()) {
                            cmd = Some(SheetCmd::AllProps);
                        }
                        if item(ui, "Device Table...", "", true) {
                            cmd = Some(SheetCmd::DeviceTable(ProjectScope::Project));
                        }
                        if item(ui, "Terminal Table...", "", true) {
                            cmd = Some(SheetCmd::TerminalTable(ProjectScope::Project));
                        }
                        ui.separator();
                        if item(ui, "Tree Control Properties...", "", true) {
                ui.data_mut(|m| m.insert_temp(egui::Id::unique(TREE_PROPS_REQ), true));
                ui.close();
            }
                        crate::menus::planned(ui, "Search Configuration...", "");
                        crate::menus::planned(ui, "Load Search Configuration...", "");
                    });
                    }
                }
                K::Folder(key, first) => {
                    if resp.clicked() {
                        if on_box || resp.double_clicked() {
                            let oid = open_state(ui, &format!("st3{}", n.key)).0;
                            ui.data_mut(|d| d.insert_temp(oid, !n.open.unwrap_or(false)));
                        } else {
                            new_folder_sel = Some(Some(key.clone()));
                        }
                    }
                    let first = *first;
                    let code = folder_code(key);
                    if resp.drag_started() && code.is_some() {
                        start_group_drag = members_of.get(key).cloned();
                    }
                    // a sheet group's new sheet takes the group's next number (AC3 after AC2)
                    let mut new_sheet = match (code, first) {
                        (Some(_), Some(f)) => Some(SheetCmd::NewInGroup(f)),
                        _ => Some(SheetCmd::NewSheet(first)),
                    };
                    // the folder's sheets, plus any sheets selected with Ctrl (guide p. 3406)
                    let mut members: Vec<Id> = members_of.get(key).cloned().unwrap_or_default();
                    let with_sel: Vec<Id> = sheets.iter().map(|s| s.id).filter(|id| members.contains(id) || self.sheet_sel.contains(id)).collect();
                    members.sort_by_key(|id| visible.iter().position(|v| v == id));
                    let invoked_scope = ProjectScope::Folder { name: key.clone(), sheets: members.clone(), devices: vec![] };
                    if !is_long_touch {
                    resp.context_menu(|ui| {
                        let node_hla = areas.get(key).filter(|_| key.starts_with('h') && code.is_none()).map(|(h, _)| h.clone());
                        ui.menu_button("New Object", |ui| {
                            if item(ui, "Sheet...", "", true) {
                                cmd = new_sheet.take();
                            }
                            if let Some(h) = &node_hla {
                                if let Some(c) = new_node_item(self, ui, h, None, false) {
                                    cmd = Some(SheetCmd::Struct(c));
                                }
                            }
                        });
                        ui.menu_button("New Sub-Object", |ui| {
                            if item(ui, "Sheet...", "", true) {
                                cmd = new_sheet.take();
                            }
                            if let Some(h) = &node_hla {
                                if let Some(c) = new_node_item(self, ui, h, None, true) {
                                    cmd = Some(SheetCmd::Struct(c));
                                }
                            }
                        });
                        ui.separator();
                        // G138: Open / Close take every sheet in the folder (guide: context menu ▸ Sheet)
                        if item(ui, "Open", "", !members.is_empty()) {
                            cmd = Some(SheetCmd::OpenAll(members.clone()));
                        }
                        crate::menus::planned(ui, "Open read only", "");
                        crate::menus::planned(ui, "Open Referenced Sheets Read-Only", "");
                        if item(ui, "Close", "", members.iter().any(|id| self.open_sheets.contains(id))) {
                            cmd = Some(SheetCmd::CloseAll(members.clone()));
                        }
                        ui.separator();
                        crate::menus::planned(ui, "Export Drawing... (writer not implemented)", "");
                        if item(ui, "Export DXF...", "", true) {
                            cmd = Some(SheetCmd::Draw(invoked_scope.clone(), crate::app::DrawFormat::Dxf));
                        }
                        if item(ui, "Export PDF...", "", true) {
                            cmd = Some(SheetCmd::Pdf(invoked_scope.clone()));
                        }
                        if item(ui, "Export as Image (SVG)...", "", true) {
                            cmd = Some(SheetCmd::Draw(invoked_scope.clone(), crate::app::DrawFormat::Svg));
                        }
                        if item(ui, "Print...", "Ctrl+P", true) {
                            cmd = Some(SheetCmd::Print(invoked_scope.clone()));
                        }
                        ui.separator();
                        // G117 / G132: the tree clipboard
                        if item(ui, "Cut", "Ctrl+X", !members.is_empty()) {
                            cmd = Some(SheetCmd::Clip(members.clone(), true));
                        }
                        crate::menus::planned(ui, "Cut External", "");
                        if item(ui, "Copy", "Ctrl+C", !members.is_empty()) {
                            cmd = Some(SheetCmd::Clip(members.clone(), false));
                        }
                        if item(ui, "Paste", "Ctrl+V", has_clip) {
                            cmd = Some(match &node_hla {
                                Some(h) => SheetCmd::Paste(Some(h.clone()), None),
                                None => SheetCmd::Paste(None, members.last().copied()),
                            });
                        }
                        crate::menus::planned(ui, "Delete Forced", "");
                        crate::menus::planned(ui, "Lock Objects", "Ctrl+L");
                        // G117: a =HLA folder renames like F2; a sheet-code group or a sorted
                        // folder has no name of its own to change
                        let hla = areas.get(key).filter(|_| key.starts_with('h') && code.is_none()).map(|(h, _)| h.clone());
                        if item(ui, "Rename", "F2", hla.is_some()) {
                            cmd = hla.map(SheetCmd::RenameHla);
                        }
                        if item(ui, "Renumber...", "", !with_sel.is_empty()) {
                            cmd = Some(SheetCmd::Renumber(with_sel.clone()));
                        }
                        if item(ui, "Highlight", "", !members.is_empty()) {
                            cmd = Some(SheetCmd::Highlight(members.clone()));
                        }
                        if item(ui, "Reset Highlight", "", has_hi) {
                            cmd = Some(SheetCmd::ResetHighlight);
                        }
                        if item(ui, "Sort", "", members.len() > 1) {
                            cmd = Some(SheetCmd::Sort(members.clone()));
                        }
                        ui.separator();
                        crate::menus::planned(ui, "Group Objects", "");
                        ui.separator();
                        crate::menus::planned(ui, "Ignore for Cabling Table", "");
                        crate::menus::planned(ui, "Allow for Cabling Table", "");
                        ui.separator();
                        if item(ui, "Sheet Properties...", "", first.is_some()) {
                            cmd = Some(if members.len() > 1 { SheetCmd::PropsOf(members.clone()) } else { first.map(SheetCmd::Props).unwrap_or(SheetCmd::PropsOf(vec![])) });
                        }
                        // G137 / G114: =HLA folders of the given structure are structure nodes
                        match &node_hla {
                            Some(h) => {
                                if let Some(c) = struct_items(self, ui, h, None) {
                                    cmd = Some(SheetCmd::Struct(c));
                                }
                            }
                            None => crate::menus::planned(ui, "Structure Node Properties...", ""),
                        }
                        if item(ui, "Properties of All Sheets...", "", !self.project.sheets.is_empty()) {
                            cmd = Some(SheetCmd::AllProps);
                        }
                        if item(ui, "Device Table...", "", true) {
                            cmd = Some(SheetCmd::DeviceTable(invoked_scope.clone()));
                        }
                        if item(ui, "Terminal Table...", "", true) {
                            cmd = Some(SheetCmd::TerminalTable(invoked_scope.clone()));
                        }
                        ui.separator();
                        if item(ui, "Tree Control Properties...", "", true) {
                ui.data_mut(|m| m.insert_temp(egui::Id::unique(TREE_PROPS_REQ), true));
                ui.close();
            }
                        crate::menus::planned(ui, "Search Configuration...", "");
                        crate::menus::planned(ui, "Load Search Configuration...", "");
                    });
                    }
                }
                K::Sheet(id) => {
                    let id = *id;
                    if let Some(s) = self.project.sheet(id) {
                        let _ = resp.clone().on_hover_text(format!("{}  –  {}", s.name, s.title));
                    }
                    if resp.secondary_clicked() && !is_long_touch && !self.sheet_sel.contains(&id) {
                        self.sheet_sel = [id].into_iter().collect();
                        self.sheet_anchor = Some(id);
                    }
                    let invoked_ids: Vec<Id> = if self.sheet_sel.contains(&id) {
                        sheets.iter().map(|s| s.id).filter(|sheet| self.sheet_sel.contains(sheet)).collect()
                    } else {
                        vec![id]
                    };
                    let invoked_scope = ProjectScope::Sheets(invoked_ids);
                    if resp.double_clicked() {
                        dbl = Some((id, click_mods(ui).shift));
                    } else if resp.clicked() {
                        if on_check {
                            toggled_open = Some(id);
                        } else {
                            clicked = Some(id);
                        }
                        new_folder_sel = Some(None);
                    }
                    if !is_long_touch {
                    resp.context_menu(|ui| {
                        let sel_count = self.sheet_sel.len().max(1);
                        let is_open = self.open_sheets.contains(&id);
                        if item(ui, "New Sheet...", "", true) {
                            cmd = Some(SheetCmd::NewSheet(Some(id)));
                        }
                        crate::menus::planned(ui, "Insert File...", "");
                        ui.separator();
                        if is_open {
                            if id != self.cur_sheet && item(ui, "Activate", "", true) {
                                cmd = Some(SheetCmd::Open(id));
                            }
                            crate::menus::planned(ui, "Open Referenced Sheets Read-Only", "");
                            ui.separator();
                            if item(ui, "Close", "Ctrl+F4", true) {
                                cmd = Some(SheetCmd::Close(id));
                            }
                            if item(ui, "Close Other Sheets", "", self.open_sheets.len() > 1) {
                                cmd = Some(SheetCmd::CloseOthers(id));
                            }
                        } else {
                            if item(ui, "Open", "", true) {
                                cmd = Some(SheetCmd::Open(id));
                            }
                            crate::menus::planned(ui, "Open read only", "");
                            crate::menus::planned(ui, "Open Referenced Sheets Read-Only", "");
                        }
                        ui.separator();
                        crate::menus::planned(ui, "Export Drawing... (writer not implemented)", "");
                        if item(ui, "Export DXF...", "", true) {
                            cmd = Some(SheetCmd::Draw(invoked_scope.clone(), crate::app::DrawFormat::Dxf));
                        }
                        if item(ui, "Export PDF...", "", true) {
                            cmd = Some(SheetCmd::Pdf(invoked_scope.clone()));
                        }
                        if item(ui, "Export as Image (SVG)...", "", true) {
                            cmd = Some(SheetCmd::Draw(invoked_scope.clone(), crate::app::DrawFormat::Svg));
                        }
                        if item(ui, "Print...", "Ctrl+P", true) {
                            cmd = Some(SheetCmd::Print(invoked_scope.clone()));
                        }
                        ui.separator();
                        if item(ui, "Cut", "Ctrl+X", true) {
                            cmd = Some(SheetCmd::Clip(self.picked_tree_sheets(), true));
                        }
                        crate::menus::planned(ui, "Cut External", "");
                        if item(ui, "Copy", "Ctrl+C", true) {
                            cmd = Some(SheetCmd::Clip(self.picked_tree_sheets(), false));
                        }
                        if item(ui, "Paste", "Ctrl+V", has_clip) {
                            cmd = Some(SheetCmd::Paste(None, Some(id)));
                        }
                        if item(ui, &format!("Delete{}", if sel_count > 1 { format!(" ({sel_count} sheets)") } else { String::new() }), "Delete", self.project.sheets.len() > 1) {
                            cmd = Some(SheetCmd::Delete);
                        }
                        crate::menus::planned(ui, "Lock Objects", "Ctrl+L");
                        if item(ui, "Rename", "F2", true) {
                            cmd = Some(SheetCmd::Rename(id));
                        }
                        if crate::menus::show_planned() {
                            ui.menu_button("Jump", |ui| {
                                crate::menus::planned(ui, "Previous Sheet", "");
                                crate::menus::planned(ui, "Next Sheet", "");
                            });
                        }
                        crate::menus::planned(ui, "Mark for Hyperlink", "");
                        ui.separator();
                        crate::menus::planned(ui, "Group Objects", "");
                        ui.separator();
                        crate::menus::planned(ui, "Ignore for Cabling Table", "");
                        crate::menus::planned(ui, "Allow for Cabling Table", "");
                        ui.separator();
                        if item(ui, "Sheet Properties...", "", true) {
                            cmd = Some(if sel_count > 1 { SheetCmd::MultiProps } else { SheetCmd::Props(id) });
                        }
                        if item(ui, "Device Table...", "", true) {
                            cmd = Some(SheetCmd::DeviceTable(invoked_scope.clone()));
                        }
                        ui.separator();
                        if item(ui, "Tree Control Properties...", "", true) {
                ui.data_mut(|m| m.insert_temp(egui::Id::unique(TREE_PROPS_REQ), true));
                ui.close();
            }
                        crate::menus::planned(ui, "Search Configuration...", "");
                        crate::menus::planned(ui, "Load Search Configuration...", "");
                    });
                    }
                }
            }
        }
        if let Some(id) = start_drag {
            let ids: Vec<Id> = if self.sheet_sel.contains(&id) && self.sheet_sel.len() > 1 { visible.iter().copied().filter(|s| self.sheet_sel.contains(s)).collect() } else { vec![id] };
            self.sheet_drag = Some(ids);
            self.sheet_drag_group = false;
        }
        if let Some(ids) = start_group_drag.filter(|v| !v.is_empty()) {
            self.sheet_drag = Some(ids);
            self.sheet_drag_group = true;
        }
        if let Some((t, res)) = rename_done {
            self.finish_tree_rename(t, res);
        }
        if let Some(ids) = self.sheet_drag.clone() {
            let drop_col = pal.accent;
            if let Some((t, r)) = &drop_at {
                match t {
                    SheetDrop::Sheet(_) => {
                        ui.painter().line_segment([pos2(r.min.x + 30.0, r.min.y + 0.5), pos2(r.max.x - 4.0, r.min.y + 0.5)], Stroke::new(2.0, drop_col));
                    }
                    _ => {
                        ui.painter().rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.5, drop_col), StrokeKind::Inside);
                    }
                }
            }
            let group = self.sheet_drag_group;
            let what = match &drop_at {
                Some((SheetDrop::Sheet(t), _)) if group => format!("in front of sheet group {}", self.project.sheet(*t).map(|s| if s.document_no().is_empty() { s.name.clone() } else { s.document_no() }).unwrap_or_default()),
                Some((SheetDrop::Sheet(t), _)) => format!("in front of sheet {}", self.project.sheet(*t).map(|s| s.name.clone()).unwrap_or_default()),
                Some((SheetDrop::Folder(k), _)) if folder_code(k).is_some() => format!("{} sheet group {}", if group { "in front of" } else { "into" }, folder_code(k).unwrap_or_default()),
                Some((SheetDrop::Folder(k), _)) => match areas.get(k) {
                    Some((h, Some(l))) if h.is_empty() => format!("into +{l}"),
                    Some((h, Some(l))) if l.is_empty() => format!("into ={h}"),
                    Some((h, Some(l))) => format!("into ={h} +{l}"),
                    Some((h, None)) if h.is_empty() => "out of its =".into(),
                    Some((h, None)) => format!("into ={h}"),
                    None => String::new(),
                },
                Some((SheetDrop::Project, _)) => "to the end, without = / +".into(),
                None => "(release over the tree)".into(),
            };
            egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), egui::Id::unique("sheet_drag_tip"), egui::PopupAnchor::Pointer).show(|ui| {
                ui.label(format!("Move {} sheet(s) {what}", ids.len()));
            });
            if ui.input(|i| i.pointer.any_released()) {
                self.sheet_drag = None;
                if let Some((t, _)) = drop_at {
                    if group {
                        let t = match t {
                            // in front of the group's first sheet
                            SheetDrop::Folder(k) if folder_code(&k).is_some() => members_of.get(&k).and_then(|m| m.first()).map(|f| SheetDrop::Sheet(*f)).unwrap_or(SheetDrop::Folder(k)),
                            t => t,
                        };
                        self.drop_sheet_group(ids, t, &areas);
                    } else {
                        self.drop_sheets(ids, t, &areas);
                    }
                }
            }
        }
        if select_all {
            self.sheet_sel = self.project.sheets.iter().map(|s| s.id).collect();
        }
        if let Some(Some(_)) = &new_folder_sel {
            // a folder picked replaces the sheet pick (B8: Delete must not hit a sheet picked before)
            self.sheet_sel.clear();
            if matches!(self.tree_pick, Some(TreePick::Sheet(_))) {
                self.tree_pick = None;
            }
        }
        if let Some(f) = &new_folder_sel {
            // an =HLA folder picked: F2 renames it
            self.tree_folder = f.as_ref().filter(|k| k.starts_with('h') && folder_code(k).is_none()).and_then(|k| areas.get(k)).map(|(h, _)| (LeftTab::Sheet, h.clone(), None));
        }
        if let Some(f) = new_folder_sel {
            ui.data_mut(|d| {
                if let Some(k) = f {
                    d.insert_temp(fsel_id, k);
                } else {
                    d.remove::<String>(fsel_id);
                }
            });
        }
        // the check box toggles open/close (G7); a double-click opens/activates (Shift+dbl closes others)
        if let Some(id) = toggled_open {
            if self.open_sheets.contains(&id) {
                self.close_sheet(id);
            } else {
                self.sheet_sel.clear();
                self.goto_sheet(id);
            }
        } else if let Some((id, shift_close_others)) = dbl {
            self.sheet_sel.clear();
            if shift_close_others {
                self.close_other_sheets(id);
            } else {
                self.goto_sheet(id);
            }
        }
        if let Some(id) = clicked {
            self.tree_folder = None;
            // the Preview window shows the clicked sheet
            self.tree_pick = Some(TreePick::Sheet(id));
            self.lib_sel = None;
            let m = click_mods(ui);
            let (ctrl, shift) = (m.command, m.shift);
            if ctrl {
                if !self.sheet_sel.remove(&id) {
                    self.sheet_sel.insert(id);
                }
                self.sheet_anchor = Some(id);
            } else if shift {
                // a range in the order the tree shows, from the last plain click
                let from = self.sheet_anchor.filter(|a| visible.contains(a)).unwrap_or(self.cur_sheet);
                let a = visible.iter().position(|x| *x == from).unwrap_or(0);
                let b = visible.iter().position(|x| *x == id).unwrap_or(0);
                self.sheet_sel = visible[a.min(b)..=a.max(b)].iter().copied().collect();
            } else {
                self.sheet_sel = [id].into_iter().collect();
                self.sheet_anchor = Some(id);
            }
        }
        match cmd {
            Some(SheetCmd::NewSheet(at)) => self.open_new_sheet_dialog(at),
            Some(SheetCmd::NewInGroup(member)) => {
                self.checkpoint();
                match self.project.add_group_sheet(member) {
                    Some(id) => {
                        let (name, code) = self.project.sheet(id).map(|s| (s.name.clone(), s.document_no())).unwrap_or_default();
                        self.goto_sheet(id);
                        self.sheet_sel = [id].into_iter().collect();
                        self.log(format!("I - Sheet {name} added to sheet group {code}"));
                    }
                    None => self.cancel_checkpoint(),
                }
            }
            Some(SheetCmd::Rename(id)) => self.tree_rename = Some(TreeRename::Sheet(id)),
            Some(SheetCmd::RenameHla(h)) => self.tree_rename = Some(TreeRename::Hla(h)),
            Some(SheetCmd::OpenAll(ids)) => self.open_sheet_set(&ids),
            Some(SheetCmd::CloseAll(ids)) => {
                for id in ids {
                    self.close_sheet(id);
                }
            }
            Some(SheetCmd::Highlight(ids)) => self.highlight_sheets(&ids),
            Some(SheetCmd::Struct(c)) => self.struct_cmd(c),
            Some(SheetCmd::Clip(ids, cut)) => {
                self.sheet_sel = ids.into_iter().collect();
                self.tree_copy(cut);
            }
            Some(SheetCmd::Paste(hla, at)) => {
                if let Some(clip) = self.tree_clip.clone() {
                    self.tree_paste_to(clip, hla.map(|h| (h, None)), at);
                }
            }
            Some(SheetCmd::Open(id)) => self.goto_sheet(id),
            Some(SheetCmd::Close(id)) => self.close_sheet(id),
            Some(SheetCmd::CloseOthers(id)) => self.close_other_sheets(id),
            Some(SheetCmd::Pdf(scope)) => self.export_pdf_scoped(scope),
            Some(SheetCmd::Draw(scope, fmt)) => self.export_drawing(fmt, Some(scope)),
            Some(SheetCmd::Print(scope)) => self.print_dialog_scoped(scope),
            Some(SheetCmd::Delete) => {
                let ids: Vec<Id> = if !self.sheet_sel.is_empty() {
                    self.project.sheets.iter().map(|s| s.id).filter(|id| self.sheet_sel.contains(id)).collect()
                } else {
                    vec![self.cur_sheet]
                };
                self.request_tree_delete(TreeDelete::Sheets(ids));
            }
            Some(SheetCmd::Props(id)) => {
                self.checkpoint();
                self.props = Some(Props::Sheet(id));
            }
            Some(SheetCmd::MultiProps) => self.open_multi_sheet_props(),
            Some(SheetCmd::AllProps) => {
                self.sheet_sel = self.project.sheets.iter().map(|s| s.id).collect();
                self.open_multi_sheet_props();
            }
            Some(SheetCmd::PropsOf(ids)) => {
                if !ids.is_empty() {
                    self.sheet_sel = ids.into_iter().collect();
                    self.open_multi_sheet_props();
                }
            }
            Some(SheetCmd::Renumber(ids)) => {
                // report sheets keep their own names (BOM.1, TP.1 …)
                let ids: Vec<Id> = self.project.sheets.iter().filter(|s| ids.contains(&s.id) && s.report.is_none()).map(|s| s.id).collect();
                if !ids.is_empty() {
                    let start = self.project.renumber_start(&ids);
                    self.renumber = Some((ids, start));
                }
            }
            Some(SheetCmd::Sort(ids)) => {
                self.checkpoint();
                self.project.sort_sheets(&ids);
                self.log(format!("I - {} sheets sorted by name", ids.len()));
            }
            Some(SheetCmd::DeviceTable(scope)) => self.open_device_table(Some(scope)),
            Some(SheetCmd::TerminalTable(scope)) => self.open_report_scoped(ReportKind::Terminals, scope),
            Some(SheetCmd::ProjectProps) => {
                self.checkpoint();
                self.props = Some(Props::Project);
            }
            Some(SheetCmd::Purge) => {
                // devices with no symbol on any sheet, unless marked "Don't purge if device is unused"
                self.checkpoint();
                let names = self.project.purge_unused();
                if names.is_empty() {
                    self.log("I - Purge Unused Objects: nothing to purge");
                } else {
                    for n in &names {
                        self.log(format!("I - {n} purged (not placed)"));
                    }
                    self.log(format!("I - Purge Unused Objects: {} device(s) removed", names.len()));
                }
                self.sel = None;
            }
            Some(SheetCmd::ResetHighlight) => self.clear_highlight(),
            None => {}
        }
    }

    /// The Devices tree as the running original shows it: columns Devices | Placement; the
    /// project, then =assignment folders (devices without one under "Unassigned", last), then
    /// +location folders ("<Location>" for none) holding the devices directly, sorted, and the
    /// terminal strips after them. A device opens into its symbols "SYMBOL (pins)" with their
    /// placement; a strip opens into its terminals.
    /// U5: switch the left pane to the Devices tab, open the folders down to the device of
    /// symbol `gate`, expand its symbols and scroll it into view.
    pub(crate) fn reveal_device(&mut self, gate: Id) {
        let Some(dev) = self.project.gates.get(&gate).map(|g| g.device) else { return };
        self.left_tab = LeftTab::Devices;
        self.reveal_dev = Some(dev);
        self.tree_pick = Some(TreePick::Device(dev));
    }

    pub(crate) fn device_tree(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(d) = self.reveal_dev.and_then(|id| self.project.devices.get(&id)) {
            let hkey = if d.hla.is_empty() { "{FFFF}".to_string() } else { d.hla.clone() };
            // the flat layout's letter-code folder (-K, -X …) as well
            let l: String = d.name.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
            let flat = if l.is_empty() { "?".to_string() } else { l.to_uppercase() };
            // a terminal sits in its strip's folder: open that too (U5)
            let strip = format!("strip{}|{}|{}", d.hla, d.loc, d.name);
            for k in [format!("h{hkey}"), format!("h{hkey}l{}", d.loc), format!("dev{}", d.id), format!("flat{flat}"), strip] {
                let id = ui.make_persistent_id(("ptree", k.as_str()));
                ui.data_mut(|m| m.insert_temp(id, true));
            }
        }
        let sep = self.project.settings.clone();
        // the info column is named after what it shows (Tree Control Properties ▸ Info column)
        if sep.trees.devices.info.is_empty() {
            header(ui, &["Devices", "Placement"]);
        } else {
            header(ui, &["Devices", "Placement", &sep.trees.devices.info]);
        }
        // =HLA → +LOC → (devices, strips)
        type Loc = (Vec<(String, Id)>, BTreeMap<(String, u64, String), (String, Vec<(String, Id)>)>);
        let mut tree: BTreeMap<String, BTreeMap<String, Loc>> = Default::default();
        for d in self.project.devices.values() {
            let Some(c) = self.project.device_comp(d) else { continue };
            // signal references are not listed; an assembly's parts are listed under it
            if c.kind == CompKind::SignalRef || self.project.is_assembly_part(d) || !crate::treecfg::placement_shows(&self.project, d.id, sep.trees.devices.placement) {
                continue;
            }
            let hkey = if d.hla.is_empty() { "{FFFF}".to_string() } else { d.hla.clone() };
            let slot = tree.entry(hkey).or_default().entry(d.loc.clone()).or_default();
            if c.kind == CompKind::Terminal {
                slot.1.entry(natural(&d.name)).or_insert_with(|| (d.name.clone(), vec![])).1.push((d.pin_names.values().next().cloned().unwrap_or_default(), d.id));
            } else {
                slot.0.push((d.name.clone(), d.id));
            }
        }
        // G137: stored =HLA / +LOC nodes show as folders while nothing uses them
        for n in &self.project.structure {
            let e = tree.entry(n.hla.clone()).or_default();
            if !n.loc.is_empty() {
                e.entry(n.loc.clone()).or_default();
            }
        }
        let mut cmd: Option<DevCmd> = None;
        let dirty = if self.project.rev != self.saved_rev { "*" } else { "" };
        let pr = row(ui, 0.0, Some(true), Icon::Project, &format!("{}{}", self.project.name, dirty), "", "", false);
        pr.context_menu(|ui| {
            ui.menu_button("New Sub-Object", |ui| {
                if item(ui, "Assignment...", "", true) {
                    cmd = Some(DevCmd::Struct(StructCmd::Open(StructDraft::new(&self.project, StructKind::NewHla, "", ""))));
                }
            });
            if item(ui, "Device Table...", "", true) {
                cmd = Some(DevCmd::Table(ProjectScope::Project));
            }
            ui.separator();
            tree_props_item(ui);
        });
        // a tree sorted by the user's keys (Tree Control Properties ▸ Sort by)
        if sep.trees.devices.sort_by && !sep.trees.devices.levels.is_empty() {
            self.device_tree_sorted(ui, &mut cmd);
            self.reveal_dev = None;
            self.apply_dev_cmd(cmd);
            return;
        }
        if sep.tree_layout == TreeLayout::Flat {
            self.device_tree_flat(ui, &mut cmd);
            self.reveal_dev = None;
            self.apply_dev_cmd(cmd);
            return;
        }
        // folders a dragged device can be dropped on: (row, = , + or None to keep its +)
        let mut targets: Vec<(Rect, String, Option<String>)> = vec![];
        for (hla, locs) in tree.iter_mut() {
            let (key, open) = open_state(ui, &format!("h{hla}"));
            let t = if hla == "{FFFF}" { "Unassigned".to_string() } else { format!("{}{}", sep.sep_hla, hla) };
            let h = if hla == "{FFFF}" { String::new() } else { hla.clone() };
            let picked = self.tree_folder.as_ref().map(|f| f.0 == LeftTab::Devices && f.1 == h && f.2.is_none()).unwrap_or(false);
            let r = row(ui, 16.0, Some(open), Icon::Folder, &t, "", "", picked);
            if r.clicked() {
                // a click opens / closes it and picks it (F2 renames it)
                ui.data_mut(|d| d.insert_temp(key, !open));
                cmd = Some(DevCmd::PickFolder(h.clone(), None));
            }
            if self.tree_rename == Some(TreeRename::Hla(h.clone())) {
                let x = r.rect.min.x + 16.0 + 33.0;
                let rr = Rect::from_min_max(pos2(x, r.rect.center().y - 9.0), pos2((x + 160.0).min(r.rect.max.x), r.rect.max.y - 1.0));
                if let Some(res) = rename_box(ui, rr, TreeRename::Hla(h.clone()), &h) {
                    cmd = Some(DevCmd::FolderRenameDone(TreeRename::Hla(h.clone()), res));
                }
            }
            targets.push((r.rect, h.clone(), None));
            folder_menu(self, &r, &h, None, &mut cmd);
            if !open {
                continue;
            }
            // locations in order, "<Location>" (none) last
            let mut keys: Vec<String> = locs.keys().cloned().collect();
            keys.sort_by_key(|k| (k.is_empty(), k.clone()));
            for loc in keys {
                let (devs, strips) = locs.get_mut(&loc).unwrap();
                let (key, open) = open_state(ui, &format!("h{hla}l{loc}"));
                let t = if loc.is_empty() { "<Location>".to_string() } else { format!("{}{}", sep.sep_loc, loc) };
                let picked = self.tree_folder.as_ref().map(|f| f.0 == LeftTab::Devices && f.1 == h && f.2.as_deref() == Some(loc.as_str())).unwrap_or(false);
                let r = row(ui, 32.0, Some(open), Icon::Folder, &t, "", "", picked);
                if r.clicked() {
                    ui.data_mut(|d| d.insert_temp(key, !open));
                    cmd = Some(DevCmd::PickFolder(h.clone(), Some(loc.clone())));
                }
                let lt = TreeRename::Loc(h.clone(), loc.clone());
                if self.tree_rename.as_ref() == Some(&lt) {
                    let x = r.rect.min.x + 32.0 + 33.0;
                    let rr = Rect::from_min_max(pos2(x, r.rect.center().y - 9.0), pos2((x + 160.0).min(r.rect.max.x), r.rect.max.y - 1.0));
                    if let Some(res) = rename_box(ui, rr, lt.clone(), &loc) {
                        cmd = Some(DevCmd::FolderRenameDone(lt, res));
                    }
                }
                targets.push((r.rect, h.clone(), Some(loc.clone())));
                folder_menu(self, &r, &h, Some(&loc), &mut cmd);
                if !open {
                    continue;
                }
                devs.sort_by(|a, b| natural(&a.0).cmp(&natural(&b.0)));
                for (name, id) in devs.iter() {
                    self.device_node(ui, *id, &format!("{}{}", sep.sep_dev, name), 48.0, &mut cmd);
                }
                for (_, (strip, terms)) in strips.iter_mut() {
                    let h_str = if hla == "{FFFF}" { "" } else { hla.as_str() };
                    let ordered = self.project.strip_terminals(strip, h_str, &loc);
                    terms.sort_by_key(|(_, id)| ordered.iter().position(|x| x == id).unwrap_or(usize::MAX));
                    self.strip_node(ui, strip, h_str, &loc, terms, 48.0, &mut cmd);
                }
            }
        }
        // devices dragged onto a folder take its = (and + for a location folder); an
        // assignment folder keeps their location (guide p. 2270)
        if let Some(ids) = self.dev_drag.clone() {
            let over = ui.ctx().pointer_latest_pos().and_then(|p| targets.iter().find(|t| t.0.contains(p)).cloned());
            let blue = Color32::from_rgb(0, 120, 215);
            if let Some((r, _, _)) = &over {
                ui.painter().rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.5, blue), StrokeKind::Inside);
            }
            let what = match &over {
                Some((_, h, Some(l))) if l.is_empty() => format!("into {}", if h.is_empty() { "Unassigned".into() } else { format!("={h}") }),
                Some((_, h, Some(l))) if h.is_empty() => format!("into +{l}"),
                Some((_, h, Some(l))) => format!("into ={h} +{l}"),
                Some((_, h, None)) if h.is_empty() => "into Unassigned".into(),
                Some((_, h, None)) => format!("into ={h}"),
                None => "(release over a folder)".into(),
            };
            egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), egui::Id::unique("dev_drag_tip"), egui::PopupAnchor::Pointer).show(|ui| {
                ui.label(format!("Move {} device(s) {what}", ids.len()));
            });
            if ui.input(|i| i.pointer.any_released()) {
                self.dev_drag = None;
                if let Some((_, h, l)) = over {
                    self.move_devices(&ids, &h, l.as_deref());
                }
            }
        }
        self.reveal_dev = None;
        self.apply_dev_cmd(cmd);
    }

    /// G17: devices in letter-code folders (-F, -K, -X …), each shown with its full designation;
    /// terminal strips appear as one node under their letter.
    /// The Devices tree sorted by the user's keys (Tree Control Properties ▸ Sort by): folders
    /// per level, devices and terminal strips where their values end. A device shows its = / +
    /// when no level groups by them.
    fn device_tree_sorted(&mut self, ui: &mut egui::Ui, cmd: &mut Option<DevCmd>) {
        use crate::treecfg::{device_value, folder_label, group, Group};
        let st = self.project.settings.clone();
        let cfg = st.trees.devices.clone();
        #[derive(Clone)]
        enum It {
            Dev(Id),
            /// strip name, =, +
            Strip(String, String, String),
        }
        fn group_devices(group: &Group<It>, strips: &std::collections::HashMap<(String, String, String), Vec<(String, Id)>>) -> Vec<Id> {
            let mut ids = vec![];
            for item in &group.items {
                match item {
                    It::Dev(id) => ids.push(*id),
                    It::Strip(strip, hla, loc) => {
                        if let Some(terms) = strips.get(&(strip.clone(), hla.clone(), loc.clone())) {
                            ids.extend(terms.iter().map(|(_, id)| *id));
                        }
                    }
                }
            }
            for sub in &group.groups {
                ids.extend(group_devices(sub, strips));
            }
            ids
        }
        let mut items: Vec<(It, Vec<String>)> = vec![];
        let mut strips: std::collections::HashMap<(String, String, String), Vec<(String, Id)>> = Default::default();
        let mut devs: Vec<&Device> = self.project.devices.values().collect();
        devs.sort_by(|a, b| natural(&self.project.designation(a)).cmp(&natural(&self.project.designation(b))));
        for d in devs {
            let Some(c) = self.project.device_comp(d) else { continue };
            if c.kind == CompKind::SignalRef || self.project.is_assembly_part(d) || !crate::treecfg::placement_shows(&self.project, d.id, cfg.placement) {
                continue;
            }
            let values: Vec<String> = cfg.levels.iter().map(|l| device_value(&self.project, d, &l.key)).collect();
            if c.kind == CompKind::Terminal {
                let k = (d.name.clone(), d.hla.clone(), d.loc.clone());
                let e = strips.entry(k.clone()).or_default();
                if e.is_empty() {
                    items.push((It::Strip(k.0, k.1, k.2), values));
                }
                e.push((d.pin_names.values().next().cloned().unwrap_or_default(), d.id));
            } else {
                items.push((It::Dev(d.id), values));
            }
        }
        let by_hla = cfg.levels.iter().any(|l| l.key == TreeKey::Hla);
        let by_loc = cfg.levels.iter().any(|l| l.key == TreeKey::Loc);
        let root = group(&items, &cfg.levels);
        fn show(app: &App, ui: &mut egui::Ui, g: &Group<It>, ind: f32, st: &Settings, cfg: &TreeConfig, strips: &std::collections::HashMap<(String, String, String), Vec<(String, Id)>>, area: (bool, bool), cmd: &mut Option<DevCmd>) {
            for sub in &g.groups {
                let key = &cfg.levels[sub.level].key;
                let (k, open) = open_state(ui, &format!("qd{}", sub.path.join("\u{1}")));
                let r = row(ui, ind, Some(open), Icon::Folder, &folder_label(st, key, &sub.value), "", "", false).on_hover_text(key.label());
                if r.clicked() {
                    ui.data_mut(|d| d.insert_temp(k, !open));
                    *cmd = Some(DevCmd::PickNone);
                }
                let invoked_scope = ProjectScope::Folder { name: sub.path.join("/"), sheets: vec![], devices: group_devices(sub, strips) };
                r.context_menu(|ui| {
                    if item(ui, "Device Table...", "", true) {
                        *cmd = Some(DevCmd::Table(invoked_scope.clone()));
                    }
                    ui.separator();
                    tree_props_item(ui);
                });
                if open {
                    show(app, ui, sub, ind + 16.0, st, cfg, strips, area, cmd);
                }
            }
            for it in &g.items {
                match it {
                    It::Dev(id) => {
                        let Some(d) = app.project.devices.get(id) else { continue };
                        let mut t = format!("{}{}", st.sep_dev, d.name);
                        if !area.0 && !d.hla.is_empty() {
                            t += &format!(" {}{}", st.sep_hla, d.hla);
                        }
                        if !area.1 && !d.loc.is_empty() {
                            t += &format!(" {}{}", st.sep_loc, d.loc);
                        }
                        app.device_node(ui, *id, &t, ind, cmd);
                    }
                    It::Strip(n, h, l) => {
                        let mut terms = strips.get(&(n.clone(), h.clone(), l.clone())).cloned().unwrap_or_default();
                        let ordered = app.project.strip_terminals(n, h, l);
                        terms.sort_by_key(|(_, id)| ordered.iter().position(|x| x == id).unwrap_or(usize::MAX));
                        app.strip_node(ui, n, h, l, &terms, ind, cmd);
                    }
                }
            }
        }
        show(self, ui, &root, 16.0, &st, &cfg, &strips, (by_hla, by_loc), cmd);
    }

    fn device_tree_flat(&mut self, ui: &mut egui::Ui, cmd: &mut Option<DevCmd>) {
        let sep = self.project.settings.clone();
        let letter = |name: &str| -> String {
            let l: String = name.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
            if l.is_empty() { "?".into() } else { l.to_uppercase() }
        };
        // letter → (devices, strips (designation → terminals))
        type Strips = BTreeMap<(String, u64, String), (String, String, String, Vec<(String, Id)>)>;
        let mut groups: BTreeMap<String, (Vec<(String, Id)>, Strips)> = BTreeMap::new();
        for d in self.project.devices.values() {
            let Some(c) = self.project.device_comp(d) else { continue };
            if c.kind == CompKind::SignalRef || c.is_symbolic() || self.project.is_assembly_part(d) || !crate::treecfg::placement_shows(&self.project, d.id, sep.trees.devices.placement) {
                continue;
            }
            let g = groups.entry(letter(&d.name)).or_default();
            if c.kind == CompKind::Terminal {
                let des = self.project.designation(d);
                g.1.entry(natural(&des)).or_insert_with(|| (d.name.clone(), d.hla.clone(), d.loc.clone(), vec![])).3.push((d.pin_names.values().next().cloned().unwrap_or_default(), d.id));
            } else {
                g.0.push((self.project.designation(d), d.id));
            }
        }
        for (l, (devs, strips)) in groups.iter_mut() {
            let (key, open) = open_state(ui, &format!("flat{l}"));
            let r = row(ui, 16.0, Some(open), Icon::Folder, &format!("{}{}", sep.sep_dev, l), "", "", false);
            if r.clicked() {
                ui.data_mut(|d| d.insert_temp(key, !open));
                *cmd = Some(DevCmd::PickNone);
            }
            if !open {
                continue;
            }
            devs.sort_by(|a, b| natural(&a.0).cmp(&natural(&b.0)));
            for (des, id) in devs.iter() {
                self.device_node(ui, *id, des, 32.0, cmd);
            }
            for (_, (strip, hla, loc, terms)) in strips.iter_mut() {
                let ordered = self.project.strip_terminals(strip, hla, loc);
                terms.sort_by_key(|(_, id)| ordered.iter().position(|x| x == id).unwrap_or(usize::MAX));
                self.strip_node(ui, strip, hla, loc, terms, 32.0, cmd);
            }
        }
    }

    /// Give devices a new = (and + when `loc` is given, else they keep theirs), renamed where
    /// their name is taken there.
    pub(crate) fn move_devices(&mut self, ids: &[Id], hla: &str, loc: Option<&str>) {
        self.checkpoint();
        let mut n = 0;
        for id in ids {
            let Some(d) = self.project.devices.get(id) else { continue };
            let l = loc.map(str::to_string).unwrap_or_else(|| d.loc.clone());
            if d.hla != hla || d.loc != l {
                self.project.assign_area(*id, hla, &l);
                n += 1;
            }
        }
        let place = match loc {
            Some(l) if !l.is_empty() && !hla.is_empty() => format!("={hla} +{l}"),
            Some(l) if !l.is_empty() => format!("+{l}"),
            _ if hla.is_empty() => "Unassigned".to_string(),
            _ => format!("={hla}"),
        };
        self.log(format!("I - {n} device(s) moved to {place}"));
    }

    /// Panel – Placed / Panel – Not Placed: devices by whether they have a view in the cabinet
    /// layout. Ohmline has no cabinet layout yet, so every device is "not placed" there, listed
    /// flat as "-NAME =HLA +LOC" like the original; "Placed" shows the structure only.
    pub(crate) fn panel_tree(&mut self, ui: &mut egui::Ui, placed: bool) {
        ui.spacing_mut().item_spacing.y = 0.0;
        header(ui, &[if placed { "Panel - Placed" } else { "Panel - Not Placed" }, "Info column"]);
        let sep = self.project.settings.clone();
        row(ui, 0.0, Some(true), Icon::Project, &self.project.name, "", "", false);
        if placed {
            // G42: the mounting plates and what sits on them; double-click opens the layout
            let mut cmd = None;
            let mut open_plate = None;
            if self.project.plates.is_empty() {
                row(ui, 16.0, None, Icon::Folder, "No mounting plate yet", "", "", false).on_hover_text("Add-ons ▸ Panel ▸ Panel Layout...");
            }
            for (k, plate) in self.project.plates.iter().enumerate() {
                let r = row(ui, 16.0, Some(true), Icon::Folder, &crate::panel_ui::loc_label(&self.project, &plate.loc), &format!("{} devices", plate.placed.len()), "", false);
                if r.double_clicked() {
                    open_plate = Some(k);
                }
                let mut list: Vec<(String, Id)> = plate.placed.iter().filter_map(|pl| self.project.devices.get(&pl.device)).map(|d| (self.project.designation(d), d.id)).collect();
                list.sort_by(|a, b| natural(&a.0).cmp(&natural(&b.0)));
                for (t, id) in list {
                    if row(ui, 32.0, None, Icon::Panel, &t, "", "", false).double_clicked() {
                        cmd = Some(DevCmd::Props(id));
                    }
                }
            }
            if let Some(k) = open_plate {
                self.panel_dialog = Some(crate::panel_ui::PanelDialog { plate: k, ..Default::default() });
            }
            self.apply_dev_cmd(cmd);
            return;
        }
        let on_plates: std::collections::BTreeSet<Id> = self.project.plates.iter().flat_map(|p| p.placed.iter().map(|x| x.device)).collect();
        let mut list: Vec<(String, Id)> = vec![];
        let mut strips_seen: Vec<String> = vec![];
        for d in self.project.devices.values() {
            let Some(c) = self.project.device_comp(d) else { continue };
            if c.kind == CompKind::SignalRef || on_plates.contains(&d.id) {
                continue;
            }
            let mut t = format!("{}{}", sep.sep_dev, d.name);
            if !d.hla.is_empty() {
                t += &format!(" {}{}", sep.sep_hla, d.hla);
            }
            if !d.loc.is_empty() {
                t += &format!(" {}{}", sep.sep_loc, d.loc);
            }
            if c.kind == CompKind::Terminal {
                if strips_seen.contains(&t) {
                    continue;
                }
                strips_seen.push(t.clone());
            }
            list.push((t, d.id));
        }
        list.sort_by(|a, b| natural(&a.0).cmp(&natural(&b.0)));
        let mut cmd = None;
        for (t, id) in list {
            let r = row(ui, 16.0, None, Icon::Panel, &t, "", "", false);
            if r.double_clicked() {
                cmd = Some(DevCmd::Props(id));
            }
        }
        self.apply_dev_cmd(cmd);
    }

    fn device_node(&self, ui: &mut egui::Ui, id: Id, name: &str, ind: f32, cmd: &mut Option<DevCmd>) {
        let Some(dev) = self.project.devices.get(&id) else { return };
        let Some(comp) = self.project.device_comp(dev) else { return };
        let gates: Vec<GateInst> = self.project.device_gates(id).into_iter().cloned().collect();
        let (key, open) = open_state(ui, &format!("dev{id}"));
        let sel_here = self.tree_pick == Some(TreePick::Device(id)) || self.dev_sel.contains(&id);
        let parts = self.project.assembly_parts(id);
        let mut tip = format!("{}  {}", comp.part_number, comp.description);
        if !parts.is_empty() {
            tip += &format!("\nAssembly of {} parts", parts.len());
        }
        if self.project.is_assembly_part(dev) {
            tip += if dev.no_bom { "\nPart of its assembly (comes with it)" } else { "\nPart of its assembly (ordered on its own)" };
        }
        let info = crate::treecfg::info_value(&self.project, dev, &self.project.settings.trees.devices.info);
        let r = row(ui, ind, Some(open), Icon::Device, name, if parts.is_empty() { "" } else { "assembly" }, &info, sel_here).on_hover_text(tip);
        if self.tree_rename == Some(TreeRename::Device(id)) {
            // F2: the name edited in place over the row's text
            let x = r.rect.min.x + ind + 33.0;
            let rr = Rect::from_min_max(pos2(x, r.rect.center().y - 9.0), pos2((x + 160.0).min(r.rect.max.x), r.rect.max.y - 1.0));
            if let Some(res) = rename_box(ui, rr, TreeRename::Device(id), &dev.name) {
                *cmd = Some(DevCmd::RenameDone(id, res));
            }
        }
        if self.reveal_dev == Some(id) {
            r.scroll_to_me(Some(egui::Align::Center));
        }
        // as in the original: the +/- box or a double-click opens/closes the device, a click on
        // the name selects it (the Preview window shows its symbol)
        let exp_hit = r.interact_pointer_pos().map(|p| p.x < r.rect.min.x + ind + 14.0).unwrap_or(false);
        if r.double_clicked() || (r.clicked() && exp_hit) {
            ui.data_mut(|d| d.insert_temp(key, !open));
        } else if r.clicked() {
            // Ctrl+click adds devices to a selection that moves or opens together
            *cmd = Some(if click_mods(ui).command { DevCmd::ToggleDev(id) } else { DevCmd::Pick(TreePick::Device(id)) });
        }
        if r.drag_started() {
            *cmd = Some(DevCmd::DragDevs(id));
        }
        self.device_menu(&r, id, &gates, cmd);
        if !open {
            return;
        }
        for g in &gates {
            self.symbol_node(ui, dev, comp, g, ind + 16.0, cmd);
        }
        // the assembly's parts
        let sep = self.project.settings.sep_dev.clone();
        for part in parts {
            let n = self.project.devices.get(&part).map(|d| d.name.clone()).unwrap_or_default();
            self.device_node(ui, part, &format!("{sep}{n}"), ind + 16.0, cmd);
        }
    }

    fn symbol_node(&self, ui: &mut egui::Ui, dev: &Device, comp: &ComponentDef, g: &GateInst, ind: f32, cmd: &mut Option<DevCmd>) {
        let Some(gd) = comp.gate(g.gate_no) else { return };
        let pins: Vec<String> = gd.map.iter().map(|m| self.project.pin_name(dev, m.1)).collect();
        let mut uniq = pins.clone();
        uniq.dedup();
        let role = if comp.is_master(g.gate_no) { " [M]" } else { "" };
        let text = format!("{} ({}){role}", gd.symbol, uniq.join(","));
        let place = if g.sheet.is_some() { engine::gate_ref(&self.project, g, None) } else { String::new() };
        let (key, open) = open_state(ui, &format!("sym{}", g.id));
        let selected = self.sel == Some(Sel::Gate(g.id)) || self.dev_tree_sel.contains(&g.id);
        let r = row(ui, ind, Some(open), if g.sheet.is_some() { Icon::SymPlaced } else { Icon::SymOpen }, &text, &place, "", selected);
        let hint = if g.sheet.is_some() { "placed (blue) – double-click to jump to it on its sheet" } else { "not placed (yellow) – drag onto the sheet, or double-click, to place" };
        let r = r.on_hover_text(hint);
        // as in the original: the +/- box toggles the pins, a click selects (Preview shows it),
        // a double-click jumps to the placed symbol (zoomed in, highlighted) or places it
        let exp_hit = r.interact_pointer_pos().map(|p| p.x < r.rect.min.x + ind + 14.0).unwrap_or(false);
        if r.double_clicked() && !exp_hit {
            *cmd = Some(match g.sheet {
                Some(_) => DevCmd::Goto(g.id),
                None => DevCmd::Place(g.id),
            });
        } else if r.clicked() {
            let m = click_mods(ui);
            let (ctrl, shift) = (m.command, m.shift);
            if exp_hit {
                ui.data_mut(|d| d.insert_temp(key, !open));
            } else if ctrl || shift {
                // collect several symbols for "Place One-by-One"
                *cmd = Some(DevCmd::Place(u64::MAX - g.id));
            } else {
                *cmd = Some(DevCmd::Pick(TreePick::Gate(g.id)));
            }
        }
        if r.drag_started() && g.sheet.is_none() {
            *cmd = Some(DevCmd::Place(g.id));
        }
        let n_open = self.dev_tree_sel.iter().filter(|x| self.project.gates.get(x).map(|g| g.sheet.is_none()).unwrap_or(false)).count();
        if !r.long_touched() {
        r.context_menu(|ui| {
            if item(ui, "Place", "", g.sheet.is_none()) {
                *cmd = Some(DevCmd::Place(g.id));
            }
            if item(ui, &format!("Place One-by-One ({} marked)", n_open.max(usize::from(g.sheet.is_none()))), "", n_open > 0 || g.sheet.is_none()) {
                *cmd = Some(DevCmd::OneByOne);
            }
            if item(ui, "Jump to Symbol", "", g.sheet.is_some()) {
                *cmd = Some(DevCmd::Goto(g.id));
            }
            if item(ui, "Highlight all symbols", "", true) {
                *cmd = Some(DevCmd::Highlight(dev.id));
            }
            ui.separator();
            if item(ui, "Device Properties...", "", true) {
                *cmd = Some(DevCmd::Props(dev.id));
            }
            if item(ui, "Device Table...", "", true) {
                *cmd = Some(DevCmd::Table(ProjectScope::Devices(vec![dev.id])));
            }
        });
        }
        if open {
            let mut seen = vec![];
            for (node, pin) in &gd.map {
                if seen.contains(pin) {
                    continue;
                }
                seen.push(*pin);
                let sig = self
                    .derived
                    .pin_index
                    .get(&(g.id, *node))
                    .map(|&i| self.derived.potentials[self.derived.pot_of_pin[i]].signal.clone())
                    .unwrap_or_default();
                row(ui, ind + 16.0, None, Icon::Pin, &self.project.pin_name(dev, *pin), "", &sig, false);
            }
        }
    }

    /// Sheets dropped in the Sheets tree. In front of a sheet: they move there and join that
    /// sheet's folder. On a folder: they take its = (and + for a location folder; an
    /// assignment folder keeps their location, guide p. 2270) and go after its last sheet. The
    /// devices on them go along (`set_sheet_area`).
    pub(crate) fn drop_sheets(&mut self, ids: Vec<Id>, t: SheetDrop, areas: &std::collections::HashMap<String, (String, Option<String>)>) {
        if ids.is_empty() || matches!(t, SheetDrop::Sheet(s) if ids.contains(&s)) {
            return;
        }
        self.checkpoint();
        let mut moved_devs = 0;
        let mut area = |p: &mut Project, h: &str, l: Option<&str>| {
            for id in &ids {
                let keep = p.sheet(*id).map(|s| s.loc.clone()).unwrap_or_default();
                moved_devs += p.set_sheet_area(*id, h, l.unwrap_or(&keep));
            }
        };
        let place = match &t {
            SheetDrop::Sheet(target) => {
                let (h, l) = self.project.sheet(*target).map(|s| (s.hla.clone(), s.loc.clone())).unwrap_or_default();
                area(&mut self.project, &h, Some(&l));
                // U23: in among the sheets of another group: they join it (its next numbers)
                let code = self.project.sheet(*target).map(|s| s.document_no()).unwrap_or_default();
                if !code.is_empty() {
                    for id in &ids {
                        if self.project.sheet(*id).map(|s| s.document_no() != code).unwrap_or(false) {
                            self.project.join_sheet_group(*id, &code);
                        }
                    }
                }
                self.project.move_sheets(&ids, Some(*target));
                format!("in front of sheet {}", self.project.sheet(*target).map(|s| s.name.clone()).unwrap_or_default())
            }
            SheetDrop::Folder(k) if folder_code(k).is_some() => {
                let Some((h, _)) = areas.get(k).cloned() else {
                    self.cancel_checkpoint();
                    return;
                };
                area(&mut self.project, &h, None);
                // U23: into a sheet group: each takes its next number, behind its last sheet
                let code = folder_code(k).unwrap_or_default().to_string();
                for id in &ids {
                    self.project.join_sheet_group(*id, &code);
                }
                format!("into sheet group {code}")
            }
            SheetDrop::Folder(k) => {
                let Some((h, l)) = areas.get(k).cloned() else {
                    self.cancel_checkpoint();
                    return;
                };
                area(&mut self.project, &h, l.as_deref());
                // after the folder's last other sheet
                let last = self.project.sheets.iter().rposition(|s| !ids.contains(&s.id) && s.hla == h && l.as_ref().map(|l| &s.loc == l).unwrap_or(true));
                let before = last.and_then(|i| self.project.sheets[i + 1..].iter().find(|s| !ids.contains(&s.id)).map(|s| s.id));
                self.project.move_sheets(&ids, before);
                match l {
                    Some(l) if h.is_empty() => format!("into +{l}"),
                    Some(l) if !l.is_empty() => format!("into ={h} +{l}"),
                    _ if h.is_empty() => "out of its =".into(),
                    _ => format!("into ={h}"),
                }
            }
            SheetDrop::Project => {
                area(&mut self.project, "", Some(""));
                self.project.move_sheets(&ids, None);
                "to the end".into()
            }
        };
        // a sheet group stays together
        self.project.regroup_sheets();
        self.sheet_sel = ids.iter().copied().collect();
        self.log(format!("I - {} sheet(s) moved {place}; {moved_devs} device(s) moved along", ids.len()));
    }

    /// U23: a sheet group dragged in the Sheets tree. In front of a sheet (or a group's
    /// folder): the group goes in front of that sheet's group and takes its =; on an =HLA folder
    /// or the project as single sheets do. The group keeps its names.
    pub(crate) fn drop_sheet_group(&mut self, ids: Vec<Id>, t: SheetDrop, areas: &std::collections::HashMap<String, (String, Option<String>)>) {
        let SheetDrop::Sheet(target) = t else {
            self.drop_sheets(ids, t, areas);
            return;
        };
        if ids.is_empty() || ids.contains(&target) {
            return;
        }
        let Some(h) = self.project.sheet(target).map(|s| s.hla.clone()) else { return };
        let before = self.project.group_members(target).first().copied().unwrap_or(target);
        self.checkpoint();
        let mut moved_devs = 0;
        for id in &ids {
            let keep = self.project.sheet(*id).map(|s| s.loc.clone()).unwrap_or_default();
            moved_devs += self.project.set_sheet_area(*id, &h, &keep);
        }
        self.project.move_sheets(&ids, Some(before));
        self.project.regroup_sheets();
        let code = self.project.sheet(ids[0]).map(|s| s.document_no()).unwrap_or_default();
        let at = self.project.sheet(before).map(|s| if s.document_no().is_empty() { format!("sheet {}", s.name) } else { format!("sheet group {}", s.document_no()) }).unwrap_or_default();
        self.sheet_sel = ids.iter().copied().collect();
        self.log(format!("I - Sheet group {code} ({} sheet(s)) moved in front of {at}; {moved_devs} device(s) moved along", ids.len()));
    }

    /// F2 with the tree clicked last: rename the sheet or device picked there. False when the
    /// tree shows nothing to rename (F2 then opens the properties as before).
    /// G138: a folder's Open: every sheet of it gets a tab, the first one is shown.
    pub(crate) fn open_sheet_set(&mut self, ids: &[Id]) {
        let ids: Vec<Id> = ids.iter().copied().filter(|id| self.project.sheet(*id).is_some()).collect();
        let Some(&first) = ids.first() else { return };
        for id in &ids {
            if !self.open_sheets.contains(id) {
                self.open_sheets.push(*id);
            }
        }
        self.goto_sheet(first);
    }

    /// G117: a folder's Highlight: the placed symbols on its sheets get the highlight frame
    /// (E³ also asks for the colour and width; Ohmline uses its one highlight style).
    pub(crate) fn highlight_sheets(&mut self, ids: &[Id]) {
        let mut gates: Vec<Id> = self.project.gates.values().filter(|g| g.sheet.map(|s| ids.contains(&s)).unwrap_or(false)).map(|g| g.id).collect();
        gates.sort();
        let n = gates.len();
        self.hi_gates = gates;
        self.log(format!("I - {n} symbol(s) highlighted on {} sheet(s)", ids.len()));
    }

    pub(crate) fn start_tree_rename(&mut self, ctx: &egui::Context) -> bool {
        // a rename left half-done on another item starts afresh
        ctx.data_mut(|d| d.remove::<(TreeRename, String, bool)>(egui::Id::unique(RENAME_BUF)));
        let folder = self.tree_folder.clone().filter(|f| f.0 == self.left_tab).map(|f| match f.2 {
            Some(l) => TreeRename::Loc(f.1, l),
            None => TreeRename::Hla(f.1),
        });
        let t = match self.left_tab {
            _ if folder.is_some() => folder,
            LeftTab::Sheet => {
                let id = self.picked_sheet();
                self.project.sheet(id).map(|_| TreeRename::Sheet(id))
            }
            LeftTab::Devices => match self.tree_pick {
                Some(TreePick::Device(id)) => Some(TreeRename::Device(id)),
                Some(TreePick::Gate(g)) => self.project.gates.get(&g).map(|g| TreeRename::Device(g.device)),
                _ if self.dev_sel.len() == 1 => self.dev_sel.iter().next().map(|id| TreeRename::Device(*id)),
                _ => None,
            },
            _ => None,
        };
        let started = t.is_some();
        if started {
            self.tree_rename = t;
        }
        started
    }

    /// Enter (or a click elsewhere) in the in-place name editor: the new name, unless another
    /// sheet or device has it; Esc leaves the name as it was.
    pub(crate) fn finish_tree_rename(&mut self, t: TreeRename, name: Option<String>) {
        self.tree_rename = None;
        let Some(name) = name.map(|n| n.trim().to_string()) else { return };
        let old = match &t {
            TreeRename::Sheet(id) => self.project.sheet(*id).map(|s| s.name.clone()),
            TreeRename::Device(id) => self.project.devices.get(id).map(|d| d.name.clone()),
            TreeRename::Hla(h) => Some(h.clone()),
            TreeRename::Loc(_, l) => Some(l.clone()),
        };
        if old.as_deref() == Some(name.as_str()) || old.is_none() {
            return;
        }
        let old = old.unwrap_or_default();
        // a terminal (or its strip's row) renames the whole strip
        if let TreeRename::Device(id) = &t {
            if self.project.devices.get(id).map(|d| self.project.is_terminal(d)).unwrap_or(false) {
                self.rename_whole_strip(*id, &name);
                return;
            }
        }
        self.checkpoint();
        let res = match t {
            TreeRename::Sheet(id) => self.project.rename_sheet(id, &name).map(|_| format!("I - Sheet {old} renamed to {name}")),
            TreeRename::Device(id) => self.project.rename_device(id, &name).map(|_| format!("I - Device -{old} renamed to -{name}")),
            // only what has exactly this = (+) changes; a device with an = of its own keeps it
            TreeRename::Hla(h) => self.project.rename_hla(&h, &name).map(|(s, d)| {
                self.tree_folder = Some((self.left_tab, name.clone(), None));
                format!("I - ={h} renamed to ={name}: {s} sheet(s), {d} device(s)")
            }),
            TreeRename::Loc(h, l) => self.project.rename_loc(&h, &l, &name).map(|(s, d)| {
                self.tree_folder = Some((self.left_tab, h.clone(), Some(name.clone())));
                format!("I - ={h} +{l} renamed to +{name}: {s} sheet(s), {d} device(s)")
            }),
        };
        match res {
            Ok(m) => self.log(m),
            Err(e) => {
                self.cancel_checkpoint();
                self.log(format!("E - Not renamed: {e}"));
            }
        }
    }

    /// Properties of a =/+ folder in the Devices tree: a new = (and + for a location folder)
    /// for every device in it (guide p. 112).
    pub(crate) fn folder_props_dialog(&mut self, ctx: &egui::Context) {
        let Some((h0, l0, mut h, mut l)) = self.folder_edit.clone() else { return };
        let devs: Vec<Id> = self
            .project
            .devices
            .values()
            .filter(|d| d.hla == h0 && l0.as_ref().map(|l0| &d.loc == l0).unwrap_or(true))
            .filter(|d| self.project.device_comp(d).map(|c| c.kind != CompKind::SignalRef).unwrap_or(false))
            .map(|d| d.id)
            .collect();
        let mut open = true;
        let mut answer = None;
        let title = match &l0 {
            Some(l) if !l.is_empty() => format!("Folder ={h0} +{l}"),
            _ if h0.is_empty() => "Folder Unassigned".to_string(),
            _ => format!("Folder ={h0}"),
        };
        crate::dialog::Dialog::new(title).open(&mut open).show(ctx, |ui| {
            ui.label(format!("{} device(s) in this folder", devs.len()));
            ui.add_space(4.0);
            egui::Grid::new("folderp").num_columns(2).show(ui, |ui| {
                ui.label("Higher level assignment (=)");
                ui.text_edit_singleline(&mut h);
                ui.end_row();
                if l0.is_some() {
                    ui.label("Location (+)");
                    ui.text_edit_singleline(&mut l);
                    ui.end_row();
                }
            });
            answer = crate::dialog::buttons(ui, &[("OK", true), ("Cancel", true)]);
        });
        if let Some(e) = self.folder_edit.as_mut() {
            e.2 = h.clone();
            e.3 = l.clone();
        }
        match answer {
            Some(0) => {
                self.folder_edit = None;
                self.move_devices(&devs, &h, l0.as_ref().map(|_| l.as_str()));
            }
            Some(_) => self.folder_edit = None,
            None if !open => self.folder_edit = None,
            None => {}
        }
    }

    /// The Sheet Renumber dialog (guide p. 3406): start number, current and new names.
    pub(crate) fn renumber_dialog(&mut self, ctx: &egui::Context) {
        let Some((ids, mut start)) = self.renumber.clone() else { return };
        let mut open = true;
        let mut answer = None;
        let plan = self.project.renumber_plan(&ids, start);
        crate::dialog::Dialog::new("Sheet Renumber").open(&mut open).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Start sheet name");
                ui.add(egui::DragValue::new(&mut start).range(0..=99999));
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                egui::Grid::new("renum").striped(true).num_columns(2).min_col_width(140.0).show(ui, |ui| {
                    ui.strong("Current sheet name");
                    ui.strong("New sheet name");
                    ui.end_row();
                    match &plan {
                        Ok(rows) => {
                            for (_, old, new) in rows {
                                ui.label(old);
                                ui.label(new);
                                ui.end_row();
                            }
                        }
                        Err(e) => {
                            ui.colored_label(Color32::from_rgb(200, 0, 0), e);
                            ui.end_row();
                        }
                    }
                });
            });
            answer = crate::dialog::buttons(ui, &[("OK", plan.is_ok()), ("Cancel", true)]);
        });
        if let Some((_, s)) = self.renumber.as_mut() {
            *s = start;
        }
        match answer {
            Some(0) => {
                self.checkpoint();
                if let Ok(n) = self.project.renumber_sheets(&ids, start) {
                    self.log(format!("I - {n} sheets renumbered from {start}"));
                }
                self.renumber = None;
            }
            Some(_) => self.renumber = None,
            None if !open => self.renumber = None,
            None => {}
        }
    }

    /// Place One-by-One: the marked unplaced symbols follow the cursor in turn.
    fn dev_cmd_one_by_one(&mut self) {
        if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).map(|s| s.doc_type != DocType::Schematic || s.report.is_some()).unwrap_or(true) {
            self.log("W - Open a schematic sheet first before placing symbols");
            return;
        }
        let mut q: std::collections::VecDeque<Id> = self.dev_tree_sel.iter().copied().filter(|g| self.project.gates.get(g).map(|x| x.sheet.is_none()).unwrap_or(false)).collect();
        if let Some(first) = q.pop_front() {
            let n = q.len() + 1;
            self.place_queue = q;
            self.tool = Tool::PlaceGate { gate: first, rot: 0 };
            self.log(format!("I - Place One-by-One: {n} symbols follow the cursor in turn"));
        }
    }

    /// Device menu in the Devices tree (observed in the original).
    fn device_menu(&self, r: &egui::Response, id: Id, gates: &[GateInst], cmd: &mut Option<DevCmd>) {
        if r.long_touched() {
            return;
        }
        let device_ids: Vec<Id> = if self.dev_sel.contains(&id) && self.dev_sel.len() > 1 { self.dev_sel.iter().copied().collect() } else { vec![id] };
        let invoked_scope = ProjectScope::Devices(device_ids);
        let copy_enabled = match &invoked_scope {
            ProjectScope::Devices(ids) => ids.iter().any(|device| self.project.device_gates(*device).iter().any(|g| g.sheet.is_some())),
            _ => false,
        };
        r.context_menu(|ui| {
            // a device with unplaced symbols offers to place them (G12)
            let unplaced: Vec<Id> = gates.iter().filter(|g| g.sheet.is_none()).map(|g| g.id).collect();
            if item(ui, "Place", "", !unplaced.is_empty()) {
                *cmd = Some(DevCmd::Place(unplaced[0]));
            }
            if item(ui, "Place One-by-One", "", !unplaced.is_empty()) {
                *cmd = Some(DevCmd::OneByOneOf(unplaced.clone()));
            }
            ui.separator();
            // Ohmline has no device views (cabinet/panel views) yet
            crate::menus::planned(ui, "Place New Device View...", "");
            if item(ui, "Insert Terminal Plan...", "", true) {
                *cmd = Some(DevCmd::TermReport);
            }
            ui.separator();
            crate::menus::planned(ui, "Cut", "Shift+Delete");
            crate::menus::planned(ui, "Cut External", "");
            if item(ui, "Copy", "Ctrl+C", copy_enabled) {
                *cmd = Some(DevCmd::Copy(invoked_scope.clone()));
            }
            if item(ui, "Delete", "Delete", gates.iter().all(|g| g.sheet.is_none())) {
                *cmd = Some(DevCmd::DeleteUnplaced(id));
            }
            if item(ui, "Delete Forced", "", true) {
                *cmd = Some(DevCmd::Delete(id));
            }
            crate::menus::planned(ui, "Lock Objects", "Ctrl+L");
            if item(ui, "Rename", "F2", true) {
                *cmd = Some(DevCmd::Rename(id));
            }
            let placed: Vec<&GateInst> = gates.iter().filter(|g| g.sheet.is_some()).collect();
            ui.add_enabled_ui(!placed.is_empty(), |ui| {
                ui.menu_button("Jump", |ui| {
                    for g in &placed {
                        if item(ui, &engine::gate_ref(&self.project, g, None), "", true) {
                            *cmd = Some(DevCmd::Goto(g.id));
                        }
                    }
                });
            });
            if item(ui, "Highlight all symbols", "", true) {
                *cmd = Some(DevCmd::Highlight(id));
            }
            if item(ui, "Highlight Signal", "", !placed.is_empty()) {
                *cmd = Some(DevCmd::Signal(placed.iter().map(|g| g.id).collect()));
            }
            crate::menus::planned(ui, "Highlight Conductor Logic Lines of Signal", "F6");
            crate::menus::planned(ui, "Save to Database...", "");
            ui.separator();
            // assemblies: several devices grouped under one (E³ assemblies)
            let others = self.dev_sel.iter().filter(|&&d| d != id).count();
            // (Ctrl+click the devices to group first)
            if item(ui, "Make Assembly...", "", others > 0) {
                *cmd = Some(DevCmd::MakeAssembly(id));
            }
            let dev = self.project.devices.get(&id);
            let is_part = dev.map(|d| self.project.is_assembly_part(d)).unwrap_or(false);
            let has_parts = !self.project.assembly_parts(id).is_empty();
            if is_part && item(ui, "Take out of Assembly", "", true) {
                *cmd = Some(DevCmd::LeaveAssembly(id));
            }
            if has_parts {
                if item(ui, "Dissolve Assembly", "", true) {
                    *cmd = Some(DevCmd::Dissolve(id));
                }
                if item(ui, "Save Assembly to Library", "", true) {
                    *cmd = Some(DevCmd::SaveAssembly(id));
                }
            }
            ui.separator();
            crate::menus::planned(ui, "Ignore for Cabling Table", "");
            crate::menus::planned(ui, "Allow for Cabling Table", "");
            ui.separator();
            if item(ui, "Device Properties...", "", true) {
                *cmd = Some(DevCmd::Props(id));
            }
            if item(ui, "Device Table...", "", true) {
                *cmd = Some(DevCmd::Table(invoked_scope.clone()));
            }
            ui.separator();
            if item(ui, "Tree Control Properties...", "", true) {
                ui.data_mut(|m| m.insert_temp(egui::Id::unique(TREE_PROPS_REQ), true));
                ui.close();
            }
            crate::menus::planned(ui, "Search Configuration...", "");
            crate::menus::planned(ui, "Load Search Configuration...", "");
        });
    }

    /// A terminal strip and its terminals. Each terminal is its own row (its number), opening
    /// into its symbol; dragging the strip places new terminals with the next number.
    #[allow(clippy::too_many_arguments)]
    fn strip_node(&self, ui: &mut egui::Ui, strip: &str, hla: &str, loc: &str, terms: &[(String, Id)], ind: f32, cmd: &mut Option<DevCmd>) {
        let sep = &self.project.settings;
        let (key, open) = open_state(ui, &format!("strip{hla}|{loc}|{strip}"));
        let part = terms.first().and_then(|t| self.project.devices.get(&t.1)).and_then(|d| self.project.device_comp(d)).map(|c| c.part_number.clone()).unwrap_or_default();
        let first = terms.first().map(|t| t.1);
        let picked = first.is_some() && self.tree_pick_strip && self.tree_pick == first.map(TreePick::Device);
        let r = row(ui, ind, Some(open), Icon::Strip, &format!("{}{}", sep.sep_dev, strip), "", "", picked)
            .on_hover_text({
                let own = self.project.strip_at(strip, hla, loc).filter(|s| !s.part_number.is_empty()).map(|s| format!("\nStrip part: {} {}", s.part_number, s.description)).unwrap_or_default();
                format!("Terminal strip, {} terminals ({part}) – drag onto the sheet to place new terminals with the next number{own}", terms.len())
            });
        let exp_hit = r.interact_pointer_pos().map(|p| p.x < r.rect.min.x + ind + 14.0).unwrap_or(false);
        // F2 on the strip or one of its terminals renames the whole strip
        if let Some(TreeRename::Device(x)) = self.tree_rename.clone().filter(|t| matches!(t, TreeRename::Device(x) if terms.iter().any(|t| t.1 == *x))) {
            let px = r.rect.min.x + ind + 33.0;
            let rr = Rect::from_min_max(pos2(px, r.rect.center().y - 9.0), pos2((px + 160.0).min(r.rect.max.x), r.rect.max.y - 1.0));
            if let Some(res) = rename_box(ui, rr, TreeRename::Device(x), strip) {
                *cmd = Some(DevCmd::RenameDone(x, res));
            }
        }
        if r.double_clicked() || (r.clicked() && exp_hit) {
            ui.data_mut(|d| d.insert_temp(key, !open));
        } else if r.clicked() {
            *cmd = first.map(DevCmd::PickStrip);
        }
        if r.drag_started() {
            if let Some(f) = first {
                *cmd = Some(DevCmd::NewTerminal(f));
            }
        }
        let next = self.project.next_terminal_no_at(strip, hla, loc);
        let (s, h, l) = (strip.to_string(), hla.to_string(), loc.to_string());
        let strip_scope = ProjectScope::Strip { strip: s.clone(), hla: h.clone(), loc: l.clone() };
        if !r.long_touched() {
        r.context_menu(|ui| {
            if item(ui, &format!("Insert Terminal {}{}{}{}", sep.sep_dev, strip, sep.sep_pin, next), "", first.is_some()) {
                *cmd = first.map(DevCmd::NewTerminal);
            }
            if item(ui, "Insert Terminal Plan...", "", true) {
                *cmd = Some(DevCmd::TermReport);
            }
            if item(ui, "Purge Terminal Strip", "", true) {
                *cmd = Some(DevCmd::PurgeStrip(s.clone(), h.clone(), l.clone()));
            }
            if item(ui, "Sort Terminals...", "", true) {
                *cmd = Some(DevCmd::SortStrip(s.clone(), h.clone(), l.clone()));
            }
            if item(ui, "Strip Properties...", "", true) {
                *cmd = Some(DevCmd::StripProps(s.clone(), h.clone(), l.clone()));
            }
            ui.separator();
            crate::menus::planned(ui, "Cut", "Shift+Delete");
            crate::menus::planned(ui, "Cut External", "");
            if item(ui, "Delete Forced", "", true) {
                *cmd = Some(DevCmd::DeleteStrip(s.clone(), h.clone(), l.clone()));
            }
            crate::menus::planned(ui, "Lock Objects", "Ctrl+L");
            ui.separator();
            if item(ui, "Device Properties...", "", first.is_some()) {
                *cmd = first.map(DevCmd::Props);
            }
            if item(ui, "Device Table...", "", true) {
                *cmd = Some(DevCmd::Table(strip_scope.clone()));
            }
            if item(ui, "Terminal Table...", "", true) {
                *cmd = Some(DevCmd::TerminalTable(strip_scope.clone()));
            }
            ui.separator();
            if item(ui, "Tree Control Properties...", "", true) {
                ui.data_mut(|m| m.insert_temp(egui::Id::unique(TREE_PROPS_REQ), true));
                ui.close();
            }
            crate::menus::planned(ui, "Search Configuration...", "");
            crate::menus::planned(ui, "Load Search Configuration...", "");
        });
        }
        if !open {
            return;
        }
        for (no, id) in terms {
            let Some(dev) = self.project.devices.get(id) else { continue };
            let Some(comp) = self.project.device_comp(dev) else { continue };
            let gates: Vec<GateInst> = self.project.device_gates(*id).into_iter().cloned().collect();
            let Some(g) = gates.first().cloned() else { continue };
            let (tkey, topen) = open_state(ui, &format!("dev{id}"));
            let picked = (!self.tree_pick_strip && self.tree_pick == Some(TreePick::Device(*id))) || self.sel == Some(Sel::Gate(g.id));
            let r = row(ui, ind + 16.0, Some(topen), Icon::Terminal, no, "", "", picked);
            if self.reveal_dev == Some(*id) {
                r.scroll_to_me(Some(egui::Align::Center));
            }
            let exp_hit = r.interact_pointer_pos().map(|p| p.x < r.rect.min.x + ind + 30.0).unwrap_or(false);
            // like a device: +/- box opens it, click selects, double-click jumps (or places)
            if r.double_clicked() && !exp_hit {
                *cmd = Some(match g.sheet {
                    Some(_) => DevCmd::Goto(g.id),
                    None => DevCmd::Place(g.id),
                });
            } else if r.clicked() {
                if exp_hit {
                    ui.data_mut(|d| d.insert_temp(tkey, !topen));
                } else {
                    *cmd = Some(DevCmd::Pick(TreePick::Device(*id)));
                }
            }
            if r.drag_started() {
                *cmd = Some(match g.sheet {
                    None => DevCmd::Place(g.id),
                    Some(_) => DevCmd::NewTerminal(*id),
                });
            }
            // terminal menu (observed)
            if !r.long_touched() {
            r.context_menu(|ui| {
                if item(ui, &format!("Insert Terminal {}{}{}{}", sep.sep_dev, strip, sep.sep_pin, next), "", true) {
                    *cmd = Some(DevCmd::NewTerminal(*id));
                }
                ui.separator();
                crate::menus::planned(ui, "Cut", "Shift+Delete");
                crate::menus::planned(ui, "Cut External", "");
                if item(ui, "Delete Forced", "", true) {
                    *cmd = Some(DevCmd::Delete(*id));
                }
                crate::menus::planned(ui, "Lock Objects", "Ctrl+L");
                ui.add_enabled_ui(g.sheet.is_some(), |ui| {
                    ui.menu_button("Jump", |ui| {
                        if item(ui, &engine::gate_ref(&self.project, &g, None), "", true) {
                            *cmd = Some(DevCmd::Goto(g.id));
                        }
                    });
                });
                if item(ui, "Highlight all symbols", "", true) {
                    *cmd = Some(DevCmd::Highlight(*id));
                }
                if item(ui, "Highlight Signal", "", g.sheet.is_some()) {
                    *cmd = Some(DevCmd::Signal(vec![g.id]));
                }
                crate::menus::planned(ui, "Highlight Conductor Logic Lines of Signal", "F6");
                crate::menus::planned(ui, "Save to Database...", "");
                ui.separator();
                crate::menus::planned(ui, "Ignore for Cabling Table", "");
                crate::menus::planned(ui, "Allow for Cabling Table", "");
                ui.separator();
                if item(ui, "Device Properties...", "", true) {
                    *cmd = Some(DevCmd::Props(*id));
                }
                if item(ui, "Device Table...", "", true) {
                    *cmd = Some(DevCmd::Table(ProjectScope::Devices(vec![*id])));
                }
                if item(ui, "Terminal Table...", "", true) {
                    *cmd = Some(DevCmd::TerminalTable(ProjectScope::Devices(vec![*id])));
                }
                ui.separator();
                if item(ui, "Tree Control Properties...", "", true) {
                ui.data_mut(|m| m.insert_temp(egui::Id::unique(TREE_PROPS_REQ), true));
                ui.close();
            }
                crate::menus::planned(ui, "Search Configuration...", "");
                crate::menus::planned(ui, "Load Search Configuration...", "");
            });
            }
            if topen {
                for gg in &gates {
                    self.symbol_node(ui, dev, comp, gg, ind + 32.0, cmd);
                }
            }
        }
    }

    fn apply_dev_cmd(&mut self, cmd: Option<DevCmd>) {
        let Some(cmd) = cmd else { return };
        match cmd {
            DevCmd::Struct(c) => self.struct_cmd(c),
            DevCmd::Paste(h, l) => {
                if let Some(clip) = self.tree_clip.clone() {
                    self.tree_paste_to(clip, Some((h, l)), None);
                }
            }
            DevCmd::Rename(id) => self.tree_rename = Some(TreeRename::Device(id)),
            DevCmd::RenameFolder(h, l) => {
                self.tree_rename = Some(match l {
                    Some(l) => TreeRename::Loc(h, l),
                    None => TreeRename::Hla(h),
                })
            }
            DevCmd::FolderRenameDone(t, name) => self.finish_tree_rename(t, name),
            DevCmd::PickFolder(h, l) => self.tree_folder = Some((LeftTab::Devices, h, l)),
            DevCmd::PickNone => {
                self.tree_folder = None;
                self.tree_pick = None;
                self.dev_sel.clear();
            }
            DevCmd::RenameDone(id, name) => self.finish_tree_rename(TreeRename::Device(id), name),
            DevCmd::StripProps(n, h, l) => {
                self.project.sync_strips();
                if let Some(st) = self.project.strip_at(&n, &h, &l).cloned() {
                    self.strip_edit = Some(st);
                }
            }
            DevCmd::MakeAssembly(id) => {
                let mut members: Vec<Id> = self.dev_sel.iter().copied().collect();
                if !members.contains(&id) {
                    members.push(id);
                }
                members.retain(|m| self.project.devices.get(m).map(|d| !self.project.is_terminal(d)).unwrap_or(false));
                members.sort_by_cached_key(|m| crate::reports::natural_key(&self.project.devices[m].name));
                self.make_asm = Some(crate::dialogs::MakeAsmDialog::new(members, Some(id)));
            }
            DevCmd::LeaveAssembly(id) => {
                self.checkpoint();
                self.project.leave_assembly(id);
            }
            DevCmd::Dissolve(id) => {
                self.checkpoint();
                self.project.dissolve_assembly(id);
                self.dev_sel.clear();
            }
            DevCmd::SaveAssembly(id) => {
                self.checkpoint();
                if self.project.store_assembly(id) {
                    let d = &self.project.devices[&id];
                    let key = (d.component.clone(), d.comp_version);
                    let done = self.project.save_to_library(&mut self.lib, &[key.clone()], false);
                    let msg = format!("I - Assembly {} saved to the library as component {} ({} parts; {} components added, {} replaced)", d.name, key.0, self.project.assembly_parts(id).len(), done.components, done.replaced);
                    self.log(msg);
                    self.save_library();
                }
            }
            DevCmd::Signal(gates) => {
                if let Some(sheet) = gates.iter().find_map(|g| self.project.gates.get(g).and_then(|gi| gi.sheet)) {
                    self.goto_sheet(sheet);
                }
                self.highlight_gate_signals(&gates);
            }
            DevCmd::ToggleDev(id) => {
                if !self.dev_sel.remove(&id) {
                    self.dev_sel.insert(id);
                }
            }
            DevCmd::DragDevs(id) => {
                let ids: Vec<Id> = if self.dev_sel.contains(&id) { self.dev_sel.iter().copied().collect() } else { vec![id] };
                self.dev_drag = Some(ids);
            }
            DevCmd::FolderProps(h, l) => {
                let new_l = l.clone().unwrap_or_default();
                self.folder_edit = Some((h.clone(), l, h, new_l));
            }
            DevCmd::PickStrip(f) => {
                self.apply_dev_cmd(Some(DevCmd::Pick(TreePick::Device(f))));
                self.tree_pick_strip = true;
            }
            DevCmd::Pick(p) => {
                self.tree_folder = None;
                self.tree_pick_strip = false;
                self.dev_sel = match p {
                    TreePick::Device(d) => [d].into_iter().collect(),
                    _ => Default::default(),
                };
                self.tree_pick = Some(p);
                self.lib_sel = None;
                self.dev_tree_sel = match p {
                    TreePick::Gate(g) => vec![g],
                    _ => vec![],
                };
            }
            DevCmd::Goto(g) => {
                // as in the original: open the sheet, zoom in on the symbol and outline it in
                // magenta (the highlight stays until Reset Highlight, Shift+F3)
                if let Some(gi) = self.project.gates.get(&g).cloned() {
                    if let Some(s) = gi.sheet {
                        self.goto_sheet(s);
                        self.sel = Some(Sel::Gate(g));
                        self.extra_sel.clear();
                        match self.gate_bbox(&gi) {
                            Some((lo, hi)) => {
                                let m = ((hi[0] - lo[0]).max(hi[1] - lo[1]) * 0.6).max(6.0);
                                self.zoom_req = Some(([lo[0] - m, lo[1] - m], [hi[0] + m, hi[1] + m]));
                            }
                            None => self.center_on = Some([gi.x, gi.y]),
                        }
                        self.hi_nets.clear();
                        self.hi_gates = vec![g];
                    }
                }
                self.tree_pick = Some(TreePick::Gate(g));
                self.dev_tree_sel = vec![g];
            }
            DevCmd::Place(g) if g > u64::MAX / 2 => {
                // Ctrl/Shift+click: toggle the mark
                let g = u64::MAX - g;
                if let Some(i) = self.dev_tree_sel.iter().position(|x| *x == g) {
                    self.dev_tree_sel.remove(i);
                } else {
                    self.dev_tree_sel.push(g);
                }
            }
            DevCmd::Place(g) => {
                if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).map(|s| s.doc_type != DocType::Schematic || s.report.is_some()).unwrap_or(true) {
                    self.log("W - Open a schematic sheet first before placing symbols");
                    return;
                }
                self.place_queue.clear();
                self.tool = Tool::PlaceGate { gate: g, rot: 0 };
                self.dnd = true;
                self.dev_tree_sel = vec![g];
            }
            DevCmd::OneByOneOf(list) => {
                self.dev_tree_sel = list;
                self.dev_cmd_one_by_one();
            }
            DevCmd::OneByOne => self.dev_cmd_one_by_one(),
            DevCmd::Props(d) => {
                self.checkpoint();
                self.props = Some(Props::Device(d));
            }
            DevCmd::Table(scope) => self.open_device_table(Some(scope)),
            DevCmd::Delete(d) => {
                // Delete Forced: the device and all its symbols on every sheet; their wires stay
                self.checkpoint();
                let name = self.project.devices.get(&d).map(|x| self.project.designation(x)).unwrap_or_default();
                let placed = self.project.device_gates(d).iter().filter(|g| g.sheet.is_some()).count();
                let reconnect = self.project.settings.reconnect_after_delete;
                let closed = self.project.delete_device_forced(d, reconnect);
                self.sel = None;
                self.extra_sel.clear();
                self.log(format!("I - Device {name} deleted with {placed} placed symbol(s)"));
                self.log_reconnect(closed);
            }
            DevCmd::DeleteUnplaced(d) => self.request_tree_delete(TreeDelete::Devices(vec![d])),
            DevCmd::Copy(scope) => {
                self.copy_device_scope(scope);
            }
            DevCmd::Highlight(d) => {
                self.hi_gates = self.project.device_gates(d).iter().filter(|g| g.sheet.is_some()).map(|g| g.id).collect();
                let n = self.hi_gates.len();
                self.log(format!("I - {n} symbols highlighted (Shift+F3 resets)"));
            }
            DevCmd::TermReport => self.open_terminal_plan_dialog(),
            DevCmd::TerminalTable(scope) => self.open_report_scoped(ReportKind::Terminals, scope),
            DevCmd::NewTerminal(t) => self.start_terminal_placement(t),
            DevCmd::PurgeStrip(s, h, l) => {
                self.checkpoint();
                let ids: Vec<Id> = self.strip_devices(&s, &h, &l).into_iter().filter(|d| self.project.device_gates(*d).iter().all(|g| g.sheet.is_none())).collect();
                let n = ids.len();
                for d in ids {
                    self.project.delete_device(d);
                }
                self.log(format!("I - {n} unplaced terminals purged from -{s}"));
            }
            DevCmd::SortStrip(s, h, l) => {
                // renumber terminals 1..n in drawing order (sheet, column, top to bottom)
                self.checkpoint();
                let mut ids: Vec<(usize, i64, i64, Id)> = self
                    .strip_devices(&s, &h, &l)
                    .into_iter()
                    .map(|d| {
                        let g = self.project.device_gates(d).first().map(|g| (*g).clone());
                        match g.and_then(|g| g.sheet.map(|sh| (self.project.sheet_index(sh), (g.x * 10.0) as i64, (g.y * 10.0) as i64))) {
                            Some((a, b, c)) => (a, b, c, d),
                            None => (usize::MAX, 0, 0, d),
                        }
                    })
                    .collect();
                ids.sort();
                for (i, (_, _, _, d)) in ids.iter().enumerate() {
                    if let Some(dev) = self.project.devices.get_mut(d) {
                        dev.strip_order = Some(i as u32);
                    }
                    self.project.write_terminal_number(*d, &(i + 1).to_string());
                }
                self.project.touch();
                self.log(format!("I - Terminals of -{s} renumbered 1..{} in drawing order", ids.len()));
            }
            DevCmd::DeleteStrip(s, h, l) => {
                self.checkpoint();
                let reconnect = self.project.settings.reconnect_after_delete;
                let mut closed = 0;
                for d in self.strip_devices(&s, &h, &l) {
                    closed += self.project.delete_device_forced(d, reconnect);
                }
                self.log_reconnect(closed);
                self.sel = None;
                self.log(format!("I - Terminal strip -{s} deleted"));
            }
        }
    }

    fn strip_devices(&self, strip: &str, hla: &str, loc: &str) -> Vec<Id> {
        self.project
            .devices
            .values()
            .filter(|d| d.name == strip && d.hla == hla && d.loc == loc && self.project.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false))
            .map(|d| d.id)
            .collect()
    }
}

impl App {
    /// Tree Control Properties (G17): structure folders or the flat template layout.
    /// Delete pressed while the Sheets, Devices or Signals tree has the focus (B8): the
    /// sheets or devices picked there, never the drawing's selection. Returns whether the key
    /// was for the tree (it always is while the tree has the focus).
    /// The sheets the Sheets tree has picked, in project order.
    fn picked_tree_sheets(&self) -> Vec<Id> {
        if !self.sheet_sel.is_empty() {
            self.project.sheets.iter().map(|s| s.id).filter(|id| self.sheet_sel.contains(id)).collect()
        } else {
            match self.tree_pick {
                Some(TreePick::Sheet(id)) => vec![id],
                _ => vec![],
            }
        }
    }

    /// The devices the Devices tree has picked.
    fn picked_tree_devices(&self) -> Vec<Id> {
        let mut ids: Vec<Id> = match self.tree_pick {
            Some(TreePick::Device(id)) => vec![id],
            Some(TreePick::Gate(g)) => self.project.gates.get(&g).map(|g| vec![g.device]).unwrap_or_default(),
            _ => vec![],
        };
        for id in &self.dev_sel {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
        ids
    }

    /// G117: Ctrl+C / Ctrl+X in a tree: the picked sheets or devices go on the tree's
    /// clipboard (nothing changes until Paste). True when something was taken.
    pub(crate) fn tree_copy(&mut self, cut: bool) -> bool {
        let what = if cut { "cut" } else { "copied" };
        match self.left_tab {
            LeftTab::Sheet => {
                let all = self.picked_tree_sheets();
                let ids: Vec<Id> = all.iter().copied().filter(|id| self.project.sheet(*id).map(|s| s.report.is_none()).unwrap_or(false)).collect();
                if ids.len() < all.len() {
                    self.log("W - Generated list sheets are not copied: insert them again from Tools ▸ Reports");
                }
                if ids.is_empty() {
                    self.log("W - Pick the sheets to copy in the Sheets tree");
                    return false;
                }
                self.log(format!("I - {} sheet(s) {what}: pick a sheet or an =HLA folder and paste (Ctrl+V)", ids.len()));
                self.tree_clip = Some(TreeClip::Sheets { ids, cut });
                self.tree_clip_sys = true;
                true
            }
            LeftTab::Devices => {
                let ids = self.picked_tree_devices();
                if ids.is_empty() {
                    self.log("W - Pick the devices to copy in the Devices tree");
                    return false;
                }
                self.log(format!("I - {} device(s) {what}: pick an =HLA or +LOC folder and paste (Ctrl+V)", ids.len()));
                self.tree_clip = Some(TreeClip::Devices { ids, cut });
                self.tree_clip_sys = true;
                true
            }
            _ => false,
        }
    }

    /// G132: Ctrl+V in a tree. Sheets: copies (or the cut sheets) go after the picked sheet,
    /// into the picked =HLA folder, or to the end; they take its = / +. Devices: unplaced
    /// copies (or the cut devices) go into the picked folder's = / +.
    pub(crate) fn tree_paste(&mut self) {
        let Some(clip) = self.tree_clip.clone() else {
            self.log("I - Nothing to paste: Ctrl+C / Ctrl+X sheets or devices in the tree first");
            return;
        };
        let folder = self.tree_folder.clone().filter(|f| f.0 == self.left_tab).map(|f| (f.1, f.2));
        let at = self.picked_tree_sheets().last().copied();
        self.tree_paste_to(clip, folder, at);
    }

    /// Paste the tree clipboard into this folder (=, +) or after this sheet.
    pub(crate) fn tree_paste_to(&mut self, clip: TreeClip, folder: Option<(String, Option<String>)>, at: Option<Id>) {
        match (clip, self.left_tab) {
            (TreeClip::Sheets { ids, cut }, LeftTab::Sheet) => {
                let ids: Vec<Id> = ids.into_iter().filter(|id| self.project.sheet(*id).is_some()).collect();
                if ids.is_empty() {
                    self.tree_clip = None;
                    self.log("W - The copied sheets no longer exist");
                    return;
                }
                // where: an =HLA folder, else after the picked sheet, else the end
                let mut areas = std::collections::HashMap::new();
                let target = match (&folder, at) {
                    (Some((h, _)), _) => {
                        areas.insert(format!("h{h}"), (h.clone(), None));
                        SheetDrop::Folder(format!("h{h}"))
                    }
                    (None, Some(at)) => {
                        let (h, l) = self.project.sheet(at).map(|s| (s.hla.clone(), s.loc.clone())).unwrap_or_default();
                        let i = self.project.sheet_index(at);
                        match self.project.sheets.get(i + 1).filter(|n| n.hla == h && n.loc == l && !ids.contains(&n.id)) {
                            Some(next) => SheetDrop::Sheet(next.id),
                            None => {
                                areas.insert("paste".to_string(), (h, Some(l)));
                                SheetDrop::Folder("paste".into())
                            }
                        }
                    }
                    (None, None) => SheetDrop::Project,
                };
                if cut {
                    self.drop_sheets(ids, target, &areas);
                    self.tree_clip = None;
                    return;
                }
                self.checkpoint();
                let depth = self.undo.len();
                let Some(copies) = self.copy_sheets(&ids) else { return };
                self.drop_sheets(copies.clone(), target, &areas);
                // one undo step for copy and placement
                self.undo.truncate(depth);
                let names: Vec<String> = copies.iter().filter_map(|id| self.project.sheet(*id).map(|s| s.name.clone())).collect();
                self.log(format!("I - {} sheet(s) pasted as {}", copies.len(), names.join(", ")));
            }
            (TreeClip::Devices { ids, cut }, LeftTab::Devices) => {
                let Some((h, l)) = folder else {
                    self.log("W - Pick the =HLA or +LOC folder to paste into");
                    return;
                };
                let ids: Vec<Id> = ids.into_iter().filter(|id| self.project.devices.contains_key(id)).collect();
                if cut {
                    self.move_devices(&ids, &h, l.as_deref());
                    self.tree_clip = None;
                    return;
                }
                self.checkpoint();
                let loc = l.clone().unwrap_or_default();
                let mut names = vec![];
                for id in &ids {
                    let Some(src) = self.project.devices.get(id).cloned() else { continue };
                    let Some(d) = self.project.create_device(&src.component, src.comp_version) else { continue };
                    if let Some(dv) = self.project.devices.get_mut(&d) {
                        dv.function = src.function.clone();
                        dv.attributes = src.attributes.clone();
                    }
                    self.project.init_new_device(d, &h, &loc);
                    names.push(self.project.designation(&self.project.devices[&d]));
                }
                if names.is_empty() {
                    self.cancel_checkpoint();
                    return;
                }
                self.project.touch();
                self.log(format!("I - {} unplaced device(s) pasted: {}", names.len(), names.join(", ")));
            }
            (TreeClip::Sheets { .. }, _) => self.log("W - Sheets paste in the Sheets tree"),
            (TreeClip::Devices { .. }, _) => self.log("W - Devices paste in the Devices tree"),
        }
    }

    /// G132: copies of these sheets at the end of the project, with their drawing: fields,
    /// symbols (new devices, as Paste makes them), connections, texts, shapes and images. No
    /// undo step of its own; None (project back at the last checkpoint) when it fails.
    pub(crate) fn copy_sheets(&mut self, ids: &[Id]) -> Option<Vec<Id>> {
        let saved = (self.clipboard.clone(), self.clip_wires.clone(), self.clip_wire_ids.clone(), self.clip_sys, self.paste_macro.take(), std::mem::take(&mut self.paste_wires), self.cur_sheet);
        let n_msgs = self.messages.len();
        let mut out = vec![];
        let mut ok = true;
        for &src in ids {
            let Some(s) = self.project.sheet(src).cloned() else { continue };
            let id = self.project.alloc();
            let mut ns = s.clone();
            ns.id = id;
            ns.name = match s.group_code() {
                Some(code) => self.project.next_group_name(&code, None),
                None => self.project.next_sheet_number(&s.hla, &s.loc),
            };
            self.project.sheets.push(ns);
            if let Some(a) = self.project.sheet_attrs.get(&src).cloned() {
                self.project.sheet_attrs.insert(id, a);
            }
            // fields first: pasted devices take the = / + of the field they land in
            let fields: Vec<_> = self.project.fields.values().filter(|f| f.sheet == src).cloned().collect();
            for mut f in fields {
                f.id = self.project.alloc();
                f.sheet = id;
                self.project.fields.insert(f.id, f);
            }
            // symbols through the clipboard: new devices with fresh designations
            let gates: Vec<Id> = self.project.gates.values().filter(|g| g.sheet == Some(src)).map(|g| g.id).collect();
            if !gates.is_empty() && self.copy_gates(gates, None) {
                let at = self.clipboard.first().and_then(|c| self.project.devices.get(&c.dev_key)).and_then(|_| {
                    let c = &self.clipboard[0];
                    self.project.gates.values().find(|g| g.device == c.dev_key && g.gate_no == c.gate_no && g.sheet == Some(src)).map(|g| [g.x, g.y])
                });
                self.clip_wires.clear();
                self.cur_sheet = id;
                let items = self.clipboard.clone();
                if let Some(at) = at {
                    let Some(map) = self.paste_items_map(at, &items) else {
                        ok = false;
                        break;
                    };
                    // a signal reference names its signal: the copy keeps that name
                    for (old, new) in map {
                        let Some(o) = self.project.devices.get(&old).cloned() else { continue };
                        if self.project.device_comp(&o).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
                            if let Some(d) = self.project.devices.get_mut(&new) {
                                d.name = o.name.clone();
                                d.sig_link = o.sig_link;
                            }
                        }
                    }
                }
            }
            // connections, texts, shapes, images as they are
            let mut nmap = std::collections::HashMap::new();
            let nodes: Vec<_> = self.project.nodes.values().filter(|n| n.sheet == src).cloned().collect();
            for mut n in nodes {
                let old = n.id;
                n.id = self.project.alloc();
                n.sheet = id;
                nmap.insert(old, n.id);
                self.project.nodes.insert(n.id, n);
            }
            let wires: Vec<_> = self.project.wires.values().filter(|w| w.sheet == src).cloned().collect();
            for mut w in wires {
                let (Some(a), Some(b)) = (nmap.get(&w.a), nmap.get(&w.b)) else { continue };
                w.id = self.project.alloc();
                w.sheet = id;
                (w.a, w.b) = (*a, *b);
                self.project.wires.insert(w.id, w);
            }
            let texts: Vec<_> = self.project.texts.values().filter(|t| t.sheet == src).cloned().collect();
            for mut t in texts {
                t.id = self.project.alloc();
                t.sheet = id;
                self.project.texts.insert(t.id, t);
            }
            let shapes: Vec<_> = self.project.shapes.values().filter(|t| t.sheet == src).cloned().collect();
            for mut t in shapes {
                t.id = self.project.alloc();
                t.sheet = id;
                self.project.shapes.insert(t.id, t);
            }
            let images: Vec<_> = self.project.images.values().filter(|t| t.sheet == src).cloned().collect();
            for mut t in images {
                t.id = self.project.alloc();
                t.sheet = id;
                self.project.images.insert(t.id, t);
            }
            out.push(id);
        }
        (self.clipboard, self.clip_wires, self.clip_wire_ids, self.clip_sys, self.paste_macro, self.paste_wires, self.cur_sheet) = saved;
        self.clear_selection();
        // the per-sheet copy / paste lines are noise here; keep warnings
        let tail: Vec<String> = self.messages.drain(n_msgs.min(self.messages.len())..).filter(|m| !m.starts_with("I - ")).collect();
        self.messages.extend(tail);
        if !ok {
            return None;
        }
        self.project.touch();
        self.refresh();
        Some(out)
    }

    pub(crate) fn tree_delete_key(&mut self) -> bool {
        if self.tree_folder.as_ref().map(|f| f.0 == self.left_tab).unwrap_or(false) {
            self.log("W - Delete removes sheets and devices, not folders: pick them in the folder");
            return true;
        }
        match self.left_tab {
            LeftTab::Sheet => {
                let ids: Vec<Id> = if !self.sheet_sel.is_empty() {
                    self.project.sheets.iter().map(|s| s.id).filter(|id| self.sheet_sel.contains(id)).collect()
                } else {
                    match self.tree_pick {
                        Some(TreePick::Sheet(id)) => vec![id],
                        _ => vec![],
                    }
                };
                if ids.is_empty() {
                    self.log("W - Pick the sheets to delete in the Sheets tree");
                } else {
                    self.request_tree_delete(TreeDelete::Sheets(ids));
                }
            }
            LeftTab::Devices => {
                let mut ids: Vec<Id> = match self.tree_pick {
                    Some(TreePick::Device(id)) => vec![id],
                    Some(TreePick::Gate(g)) => self.project.gates.get(&g).map(|g| vec![g.device]).unwrap_or_default(),
                    _ => vec![],
                };
                for id in &self.dev_sel {
                    if !ids.contains(id) {
                        ids.push(*id);
                    }
                }
                let placed: Vec<String> = ids
                    .iter()
                    .filter(|id| self.project.device_gates(**id).iter().any(|g| g.sheet.is_some()))
                    .filter_map(|id| self.project.devices.get(id).map(|d| self.project.designation(d)))
                    .collect();
                if !placed.is_empty() {
                    self.log(format!("W - {} has placed symbols: Delete Forced (right-click) removes it with them", placed.join(", ")));
                } else if ids.is_empty() {
                    self.log("W - Pick the devices to delete in the Devices tree");
                } else {
                    self.request_tree_delete(TreeDelete::Devices(ids));
                }
            }
            _ => {}
        }
        true
    }

    /// Ask before deleting (E³'s query, G140), unless "Don't show this message again" was set.
    pub(crate) fn request_tree_delete(&mut self, req: TreeDelete) {
        if let TreeDelete::Sheets(ids) = &req {
            let left = self.project.sheets.iter().filter(|s| !ids.contains(&s.id)).count();
            if ids.is_empty() || left == 0 {
                self.log("W - A project keeps at least one sheet");
                return;
            }
        }
        if self.skip_delete_query {
            self.perform_tree_delete(req);
        } else {
            self.tree_delete = Some(req);
        }
    }

    fn tree_delete_names(&self, req: &TreeDelete) -> Vec<String> {
        match req {
            TreeDelete::Sheets(ids) => ids.iter().filter_map(|id| self.project.sheet(*id)).map(|s| s.name.clone()).collect(),
            TreeDelete::Devices(ids) => ids.iter().filter_map(|id| self.project.devices.get(id)).map(|d| self.project.designation(d)).collect(),
        }
    }

    pub(crate) fn perform_tree_delete(&mut self, req: TreeDelete) {
        let names = self.tree_delete_names(&req);
        match req {
            TreeDelete::Sheets(ids) => {
                let ids: Vec<Id> = ids.into_iter().filter(|id| self.project.sheet(*id).is_some()).collect();
                if ids.is_empty() || ids.len() >= self.project.sheets.len() {
                    return;
                }
                self.checkpoint();
                for id in &ids {
                    self.project.clear_sheet_content(*id);
                }
                self.project.sheets.retain(|s| !ids.contains(&s.id));
                self.open_sheets.retain(|x| !ids.contains(x));
                self.sheet_sel.clear();
                if matches!(self.tree_pick, Some(TreePick::Sheet(id)) if ids.contains(&id)) {
                    self.tree_pick = None;
                }
                self.project.touch();
                self.ensure_sheet();
                self.log(format!("I - Sheet(s) {} deleted; their symbols are now unplaced", names.join(", ")));
            }
            TreeDelete::Devices(ids) => {
                let ids: Vec<Id> = ids.into_iter().filter(|id| self.project.devices.contains_key(id) && self.project.device_gates(*id).iter().all(|g| g.sheet.is_none())).collect();
                if ids.is_empty() {
                    return;
                }
                self.checkpoint();
                for id in &ids {
                    self.project.delete_device(*id);
                }
                self.dev_sel.clear();
                self.tree_pick = None;
                self.project.touch();
                self.log(format!("I - Device(s) {} deleted", names.join(", ")));
            }
        }
    }

    /// The Delete query: Yes / No, and "Don't show this message again" (kept per user).
    /// G137 / G114: a structure-node command from a tree menu.
    pub(crate) fn struct_cmd(&mut self, c: StructCmd) {
        match c {
            StructCmd::Open(d) => self.struct_draft = Some(d),
            StructCmd::Remove(h, l) => {
                self.checkpoint();
                match self.project.remove_struct_node(&h, &l) {
                    Ok(()) => self.log(format!("I - Structure node {} deleted", self.node_label(&h, &l))),
                    Err(e) => {
                        self.cancel_checkpoint();
                        self.log(format!("W - {} not deleted: {e}", self.node_label(&h, &l)));
                    }
                }
            }
        }
    }

    fn node_label(&self, hla: &str, loc: &str) -> String {
        let st = &self.project.settings;
        if loc.is_empty() {
            format!("{}{hla}", st.sep_hla)
        } else {
            format!("{}{hla}{}{loc}", st.sep_hla, st.sep_loc)
        }
    }

    /// The New Assignment / New Location / Structure Node Properties dialog (G137, G114).
    pub(crate) fn struct_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.struct_draft.take() else { return };
        let title = match d.kind {
            StructKind::NewHla => "New Assignment",
            StructKind::NewLoc => "New Location",
            StructKind::Props => "Structure Node Properties",
        };
        let mut open = true;
        let mut answer = None;
        crate::dialog::Dialog::new(title).open(&mut open).resizable(false).default_width(380.0).show(ctx, |ui| {
            egui::Grid::new("struct_node_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("Assignment (=)");
                if d.kind == StructKind::NewHla {
                    ui.text_edit_singleline(&mut d.hla);
                } else {
                    ui.label(&d.hla);
                }
                ui.end_row();
                if d.kind == StructKind::NewLoc || !d.loc.is_empty() {
                    ui.label("Location (+)");
                    if d.kind == StructKind::NewLoc {
                        ui.text_edit_singleline(&mut d.loc);
                    } else {
                        ui.label(&d.loc);
                    }
                    ui.end_row();
                }
                ui.label("Description");
                ui.text_edit_singleline(&mut d.description);
                ui.end_row();
            });
            if d.kind == StructKind::Props {
                ui.separator();
                ui.label("Attributes");
                let mut drop = None;
                egui::Grid::new("struct_node_attrs").num_columns(3).show(ui, |ui| {
                    for (i, (k, v)) in d.attrs.iter_mut().enumerate() {
                        ui.add(egui::TextEdit::singleline(k).hint_text("Name").desired_width(130.0));
                        ui.add(egui::TextEdit::singleline(v).hint_text("Value").desired_width(170.0));
                        if ui.small_button("✕").on_hover_text("Remove").clicked() {
                            drop = Some(i);
                        }
                        ui.end_row();
                    }
                });
                if let Some(i) = drop {
                    d.attrs.remove(i);
                }
                if ui.button("Add Attribute").clicked() {
                    d.attrs.push((String::new(), String::new()));
                }
            }
            ui.add_space(6.0);
            answer = crate::dialog::buttons(ui, &[("OK", true), ("Cancel", true)]);
        });
        match answer {
            Some(0) => {
                self.checkpoint();
                let res = match d.kind {
                    StructKind::NewHla => self.project.add_struct_node(&d.hla, "", &d.description),
                    StructKind::NewLoc => self.project.add_struct_node(&d.hla, &d.loc, &d.description),
                    StructKind::Props => {
                        self.project.set_struct_node(&d.hla, &d.loc, &d.description, d.attrs.iter().cloned().collect());
                        Ok(())
                    }
                };
                let label = self.node_label(d.hla.trim(), d.loc.trim());
                match res {
                    Ok(()) => self.log(match d.kind {
                        StructKind::Props => format!("I - Structure node {label} updated"),
                        StructKind::NewLoc if self.left_tab == LeftTab::Sheet => format!("I - Location {label} created (the Devices tree shows locations)"),
                        _ => format!("I - Structure node {label} created"),
                    }),
                    Err(e) => {
                        self.cancel_checkpoint();
                        self.log(format!("W - {e}"));
                        self.struct_draft = Some(d);
                    }
                }
            }
            Some(_) => {}
            None if open => self.struct_draft = Some(d),
            None => {}
        }
    }

    pub(crate) fn tree_delete_window(&mut self, ctx: &egui::Context) {
        let Some(req) = self.tree_delete.clone() else { return };
        let names = self.tree_delete_names(&req);
        let what = match &req {
            TreeDelete::Sheets(_) if names.len() == 1 => format!("Delete sheet {}?", names[0]),
            TreeDelete::Sheets(_) => format!("Delete {} sheets ({})?", names.len(), names.join(", ")),
            TreeDelete::Devices(_) if names.len() == 1 => format!("Delete device {}?", names[0]),
            TreeDelete::Devices(_) => format!("Delete {} devices ({})?", names.len(), names.join(", ")),
        };
        let note = match &req {
            TreeDelete::Sheets(_) => "The symbols on it become unplaced devices.",
            TreeDelete::Devices(_) => "None of its symbols is placed.",
        };
        let mut open = true;
        let mut answer = None;
        let mut skip = self.skip_delete_query;
        crate::dialog::Dialog::new("Delete").open(&mut open).resizable(false).default_width(340.0).show(ctx, |ui| {
            ui.label(&what);
            ui.label(egui::RichText::new(note).weak());
            ui.add_space(6.0);
            ui.checkbox(&mut skip, "Don't show this message again");
            ui.add_space(6.0);
            answer = crate::dialog::buttons(ui, &[("Yes", true), ("No", true)]);
        });
        if skip != self.skip_delete_query {
            self.skip_delete_query = skip;
            crate::prefs::store("skip_delete_query", &skip);
        }
        if answer.is_some() || !open {
            self.tree_delete = None;
        }
        if answer == Some(0) {
            self.perform_tree_delete(req);
        }
    }

    pub(crate) fn tree_props_window(&mut self, ctx: &egui::Context) {
        use crate::treecfg::{attr_keys, keys_for, presets, INFO_BUILTIN, MAX_LEVELS};
        if ctx.data_mut(|m| m.remove_temp::<bool>(egui::Id::unique(TREE_PROPS_REQ))).unwrap_or(false) {
            self.tree_props = true;
        }
        if !self.tree_props {
            self.tree_draft = None;
            return;
        }
        let st = &self.project.settings;
        let mut d = self.tree_draft.take().unwrap_or_else(|| TreeDraft {
            tab: match self.left_tab {
                LeftTab::Devices | LeftTab::PanelPlaced | LeftTab::PanelNotPlaced => TreeKind::Devices,
                LeftTab::Signals => TreeKind::Signals,
                _ => TreeKind::Sheets,
            },
            layout: st.tree_layout,
            cfg: st.trees.clone(),
        });
        let mut keys = keys_for(d.tab);
        keys.extend(attr_keys(&self.project, d.tab));
        let dev_attrs: Vec<String> = attr_keys(&self.project, TreeKind::Devices).into_iter().filter_map(|k| if let TreeKey::DevAttr(n) = k { Some(n) } else { None }).collect();
        let mut open = true;
        let mut answer = None;
        crate::dialog::Dialog::new("Tree Control Properties").open(&mut open).resizable(false).default_size((480.0, 640.0)).show_with_footer(ctx, |ui| {
            ui.horizontal(|ui| {
                for (k, t) in [(TreeKind::Sheets, "Sheets"), (TreeKind::Devices, "Devices"), (TreeKind::Signals, "Signals")] {
                    ui.selectable_value(&mut d.tab, k, t);
                }
            });
            ui.separator();
            let tab = d.tab;
            let c = d.cfg.of_mut(tab);
            if tab == TreeKind::Devices {
                ui.strong("General");
                egui::Grid::new("tcp_gen").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("Show devices");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut c.placement, TreePlacement::All, "All");
                        ui.radio_value(&mut c.placement, TreePlacement::Placed, "Placed");
                        ui.radio_value(&mut c.placement, TreePlacement::Unplaced, "Unplaced");
                    });
                    ui.end_row();
                    ui.label("Info column");
                    let shown = if c.info.is_empty() { "<no entry>".to_string() } else { c.info.clone() };
                    egui::ComboBox::from_id_salt("tcp_info").selected_text(shown).width(220.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut c.info, String::new(), "<no entry>");
                        for b in INFO_BUILTIN {
                            ui.selectable_value(&mut c.info, b.to_string(), b);
                        }
                        for a in &dev_attrs {
                            ui.selectable_value(&mut c.info, a.clone(), format!("Attribute: {a}"));
                        }
                    });
                    ui.end_row();
                });
                ui.add_space(6.0);
            }
            ui.strong("Sorting");
            ui.radio_value(&mut c.sort_by, false, "Use given structure");
            ui.indent("tcp_given", |ui| {
                ui.add_enabled_ui(!c.sort_by, |ui| {
                    if tab == TreeKind::Signals {
                        ui.label("Every signal in one Project Signals folder, named signals first.");
                    } else {
                        ui.radio_value(&mut d.layout, TreeLayout::Structure, "Structure folders: =HLA ▸ sheet code / +LOC ▸ sheets / devices");
                        ui.radio_value(&mut d.layout, TreeLayout::Flat, "Flat: sheets with their = / +, devices in letter-code folders");
                        ui.label(egui::RichText::new("The given structure is shared by the Sheets and Devices trees. Dropping and renaming folders work here.").small().weak());
                    }
                });
            });
            let c = d.cfg.of_mut(tab);
            ui.radio_value(&mut c.sort_by, true, "Sort by");
            ui.indent("tcp_sort", |ui| {
                ui.add_enabled_ui(c.sort_by, |ui| {
                    let mut pick: Option<Vec<TreeLevel>> = None;
                    egui::ComboBox::from_id_salt(("tcp_preset", tab as u8)).selected_text("Presets…").width(260.0).show_ui(ui, |ui| {
                        for (name, lv) in presets(tab) {
                            if ui.selectable_label(false, name).clicked() {
                                pick = Some(lv);
                            }
                        }
                    });
                    if let Some(lv) = pick {
                        c.levels = lv;
                    }
                    egui::Grid::new(("tcp_keys", tab as u8)).num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
                        for i in 0..MAX_LEVELS {
                            let usable = i <= c.levels.len();
                            ui.add_enabled(usable, egui::Label::new(format!("{}. Key", i + 1)));
                            let cur = c.levels.get(i).map(|l| l.key.label()).unwrap_or_else(|| "<none>".into());
                            let mut chosen: Option<Option<TreeKey>> = None;
                            ui.add_enabled_ui(usable, |ui| {
                                egui::ComboBox::from_id_salt(("tcp_key", tab as u8, i)).selected_text(cur).width(250.0).show_ui(ui, |ui| {
                                    if ui.selectable_label(c.levels.get(i).is_none(), "<none>").clicked() {
                                        chosen = Some(None);
                                    }
                                    for k in &keys {
                                        if ui.selectable_label(c.levels.get(i).map(|l| &l.key == k).unwrap_or(false), k.label()).clicked() {
                                            chosen = Some(Some(k.clone()));
                                        }
                                    }
                                });
                            });
                            match chosen {
                                Some(None) => c.levels.truncate(i),
                                Some(Some(k)) if i < c.levels.len() => c.levels[i].key = k,
                                Some(Some(k)) => c.levels.push(TreeLevel { key: k, desc: false }),
                                None => {}
                            }
                            if let Some(l) = c.levels.get_mut(i) {
                                egui::ComboBox::from_id_salt(("tcp_dir", tab as u8, i)).selected_text(if l.desc { "Descending" } else { "Ascending" }).width(100.0).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut l.desc, false, "Ascending");
                                    ui.selectable_value(&mut l.desc, true, "Descending");
                                });
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
                    ui.label(egui::RichText::new("Folders are sorted naturally (E2 before E10); an object without a value at a level skips that level. Sorted folders are a view: drop sheets or rename on folders that name an =.").small().weak());
                });
            });
        }, |ui| {
            answer = crate::dialog::buttons(ui, &[("OK", true), ("Cancel", true), ("Apply", true)]);
        });
        if matches!(answer, Some(0) | Some(2)) && (d.layout != self.project.settings.tree_layout || d.cfg != self.project.settings.trees) {
            self.checkpoint();
            self.project.settings.tree_layout = d.layout;
            self.project.settings.trees = d.cfg.clone();
            self.project.touch();
            for (k, n) in [(TreeKind::Sheets, "Sheets"), (TreeKind::Devices, "Devices"), (TreeKind::Signals, "Signals")] {
                let c = d.cfg.of(k);
                if c.sort_by && !c.levels.is_empty() {
                    let ks: Vec<String> = c.levels.iter().map(|l| format!("{}{}", l.key.label(), if l.desc { " (desc.)" } else { "" })).collect();
                    self.log(format!("I - {n} tree sorted by {}", ks.join(" ▸ ")));
                } else {
                    self.log(format!("I - {n} tree uses the given structure"));
                }
            }
        }
        if matches!(answer, Some(0) | Some(1)) || !open {
            self.tree_props = false;
            self.tree_draft = None;
        } else {
            self.tree_draft = Some(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g81_sheet_and_folder_scopes_resolve_device_tables() {
        let ctx = egui::Context::default();
        let mut app = crate::app::App::new(&ctx, None, None);
        let k1 = app.project.devices.values().find(|d| d.name == "K1").unwrap().id;
        let sheet = app.project.device_gates(k1).iter().find_map(|g| g.sheet).unwrap();
        let expected: std::collections::BTreeSet<Id> = app.project.gates.values().filter(|g| g.sheet == Some(sheet)).map(|g| g.device).collect();
        assert!(expected.contains(&k1));
        let sheets = ProjectScope::Sheets(vec![sheet]);
        assert_eq!(sheets.device_ids(&app.project), expected);
        let sheet_folder = ProjectScope::Folder { name: "sheet-folder".into(), sheets: vec![sheet], devices: vec![] };
        assert_eq!(sheet_folder.device_ids(&app.project), expected);
        assert_eq!(sheet_folder.sheet_ids(&app.project), vec![sheet]);
        let device_folder = ProjectScope::Folder { name: "device-folder".into(), sheets: vec![], devices: vec![k1] };
        assert_eq!(device_folder.device_ids(&app.project), [k1].into_iter().collect());
        assert!(device_folder.sheet_ids(&app.project).len() > 1, "device folders also resolve their placed sheets");

        app.open_device_table(Some(sheets.clone()));
        assert!(app.show_device_table);
        assert_eq!(app.devtable_scope, Some(sheets));
        let one = crate::reports::devices_scoped(&app.project, &ProjectScope::Devices(vec![k1]));
        assert_eq!(one.rows.len(), 1);
        assert_eq!(one.rows[0][0], app.project.designation(&app.project.devices[&k1]));
    }

    #[test]
    fn g81_device_copy_and_tables_keep_the_invoked_scope() {
        let ctx = egui::Context::default();
        let mut app = crate::app::App::new(&ctx, None, None);
        let k1 = app.project.devices.values().find(|d| d.name == "K1").unwrap().id;
        let gates: Vec<Id> = app.project.device_gates(k1).iter().filter(|g| g.sheet.is_some()).map(|g| g.id).collect();
        let sheets: std::collections::BTreeSet<Id> = gates.iter().filter_map(|id| app.project.gates[id].sheet).collect();
        assert!(sheets.len() > 1, "the demo needs a multi-sheet device");
        app.cur_sheet = *sheets.first().unwrap();
        let on_current = gates.iter().filter(|id| app.project.gates[id].sheet == Some(app.cur_sheet)).count();
        assert!(gates.len() > on_current);

        app.apply_dev_cmd(Some(DevCmd::Copy(ProjectScope::Devices(vec![k1]))));
        assert_eq!(app.clipboard.len(), gates.len(), "Copy includes placed symbols on every sheet");
        let expected: std::collections::BTreeSet<u32> = gates.iter().map(|id| app.project.gates[id].gate_no).collect();
        let copied: std::collections::BTreeSet<u32> = app.clipboard.iter().map(|item| item.gate_no).collect();
        assert_eq!(copied, expected);
        assert!(app.clipboard.iter().all(|item| item.dev_key == k1));

        let other = app.project.devices.values().find(|d| d.name == "G1").unwrap().id;
        let other_gates = app.project.device_gates(other).iter().filter(|g| g.sheet.is_some()).count();
        assert!(app.copy_device_scope(ProjectScope::Devices(vec![k1, other])));
        assert_eq!(app.clipboard.len(), gates.len() + other_gates, "a multi-device selection keeps every member");

        let (strip_key, terminals) = app.project.terminal_strips().into_iter().find(|(_, ids)| ids.len() > 1).expect("a multi-terminal strip");
        let first = &app.project.devices[&terminals[0]];
        let strip_scope = ProjectScope::Strip { strip: first.name.clone(), hla: first.hla.clone(), loc: first.loc.clone() };
        assert_eq!(strip_scope.device_ids(&app.project), terminals.iter().copied().collect());
        let strip_sheets: Vec<Id> = app.project.sheets.iter().map(|s| s.id).filter(|sheet| terminals.iter().any(|id| app.project.device_gates(*id).iter().any(|g| g.sheet == Some(*sheet)))).collect();
        assert_eq!(strip_scope.sheet_ids(&app.project), strip_sheets, "strip export/print scope uses its placed terminals");
        assert!(!strip_key.is_empty());
        let strip_table = crate::reports::terminals_scoped(&app.project, &app.derived, &strip_scope);
        assert_eq!(strip_table.rows.len(), terminals.len());
        let one_table = crate::reports::terminals_scoped(&app.project, &app.derived, &ProjectScope::Devices(vec![terminals[0]]));
        assert_eq!(one_table.rows.len(), 1, "a terminal-row invocation does not show its siblings");

        app.apply_dev_cmd(Some(DevCmd::TerminalTable(strip_scope.clone())));
        assert_eq!(app.report_scope, Some(strip_scope));
        let shown = app.open_report_tables();
        assert_eq!(shown.len(), 1, "a scoped invocation cannot switch to an unscoped report tab");
        assert_eq!(shown[&ReportKind::Terminals].rows.len(), terminals.len());
        app.report_tab = ReportKind::Bom;
        let stale_tab = app.open_report_tables();
        assert_eq!(stale_tab.len(), 1);
        assert!(stale_tab[&ReportKind::Bom].rows.is_empty(), "a stale scoped tab stays empty instead of exposing all project reports");

        let empty = ProjectScope::Sheets(vec![]);
        assert!(empty.sheet_ids(&app.project).is_empty());
        assert!(empty.device_ids(&app.project).is_empty(), "an empty scope must not fall back to the project");
        assert!(!app.copy_device_scope(empty.clone()));
        assert!(app.messages.iter().any(|m| m.contains("Copy scope contains no placed symbols")));
        app.open_device_table(Some(empty.clone()));
        assert!(app.messages.iter().any(|m| m.contains("Device Table scope has no matching devices")));
        app.open_report_scoped(ReportKind::Terminals, empty);
        assert!(app.messages.iter().any(|m| m.contains("Invoked report scope has no matching objects")));
    }

    #[test]
    fn g83_terminal_table_and_plan_editor_are_distinct() {
        let ctx = egui::Context::default();
        let mut app = crate::app::App::new(&ctx, None, None);
        app.apply_dev_cmd(Some(DevCmd::TerminalTable(ProjectScope::Project)));
        assert!(app.show_reports);
        assert_eq!(app.report_tab, ReportKind::Terminals);
        assert!(app.term_plan_dialog.is_none());

        app.show_reports = false;
        app.apply_dev_cmd(Some(DevCmd::TermReport));
        assert!(!app.show_reports);
        assert!(app.term_plan_dialog.is_some());
    }

    #[test]
    fn g79_device_signal_command_uses_all_placed_gates_on_all_sheets() {
        let ctx = egui::Context::default();
        let mut app = crate::app::App::new(&ctx, None, None);
        let k1 = app.project.devices.values().find(|d| d.name == "K1").unwrap().id;
        let gates: Vec<Id> = app.project.device_gates(k1).iter().filter(|g| g.sheet.is_some()).map(|g| g.id).collect();
        let sheets: std::collections::BTreeSet<Id> = gates.iter().filter_map(|g| app.project.gates[g].sheet).collect();
        assert!(gates.len() > 1 && sheets.len() > 1, "the demo needs a multi-sheet device");
        let expected: std::collections::BTreeSet<usize> = app
            .derived
            .pins
            .iter()
            .enumerate()
            .filter(|(i, pin)| gates.contains(&pin.gate) && app.derived.pin_connected[*i])
            .map(|(i, _)| app.derived.pot_of_pin[i])
            .collect();
        assert!(expected.len() > 1, "the coil and contact need distinct connected potentials");

        app.apply_dev_cmd(Some(DevCmd::Signal(gates)));
        assert_eq!(app.hi_nets, expected);
    }
}
