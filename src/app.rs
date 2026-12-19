//! Main window state, commands, canvas and frame loop.

use crate::editor::CompEditor;
use crate::engine::{self, Derived};
use crate::geom::*;
use crate::model::*;
use crate::render::{self, Pen, Rgb};
use crate::reports;
use crate::seed;
use eframe::egui::{self, pos2, vec2, Color32, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const SEL: Rgb = [230, 110, 0];
const NET_HI: Rgb = [0, 150, 60];

/// Select the first imported sheet that contains actual schematic content, not merely a
/// legend/layout page that E³ leaves classified as a schematic.
fn initial_e3_sheet(project: &Project) -> Id {
    project
        .sheets
        .iter()
        .find(|sheet| {
            sheet.doc_type == DocType::Schematic
                && (project.wires.values().any(|wire| wire.sheet == sheet.id)
                    || project.gates.values().any(|gate| gate.sheet == Some(sheet.id)))
        })
        .or_else(|| project.sheets.iter().find(|sheet| sheet.doc_type == DocType::Schematic))
        .or_else(|| project.sheets.first())
        .map(|sheet| sheet.id)
        .unwrap_or(0)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Sel {
    Gate(Id),
    Wire(Id),
    Text(Id),
    Field(Id),
    /// A raster image placed on a sheet (G47).
    Image(Id),
    /// A drawn line, rectangle, circle, curve, polygon or cloud.
    Shape(Id),
    /// A symbol text moved on its own (G2): its symbol and text slot.
    Label(Id, u32),
    /// An editable cover-sheet or title-block attribute text (F2 or double-click to edit).
    FrameAttr(usize),
}

#[derive(Clone, PartialEq)]
pub(crate) enum Tool {
    /// Insert → Field: frame an area with its own assignment and location
    Field { start: Option<[f32; 2]> },
    Select,
    Wire(Vec<[f32; 2]>),
    PlaceComp { name: String, version: u32, rot: u8 },
    PlaceGate { gate: Id, rot: u8 },
    Text,
    /// Z: drag/click a zoom window
    Zoom { start: Option<[f32; 2]> },
    /// Ctrl+V / Ctrl+D: copied symbols follow the cursor until clicked
    Paste { items: Vec<ClipItem> },
    /// Insert → Autoconnect: frame an area; free pins facing each other get connected
    Autoconnect { vertical: bool, horizontal: bool, start: Option<[f32; 2]> },
    /// Draw a shape: its points clicked so far (Line / Rect / Circle take two, the others
    /// end with a double-click or right-click)
    Shape { kind: crate::model::ShapeKind, pts: Vec<[f32; 2]> },
    /// B: frame several pins (window), then draw: one connection from every pin, all parallel
    BatchWire { start: Option<[f32; 2]>, pins: Vec<[f32; 2]>, pts: Vec<[f32; 2]> },
    /// Terminals of one strip: each click places the next terminal number; Esc ends
    PlaceTerminal { strip: String, hla: String, loc: String, comp: String, version: u32, rot: u8 },
}

/// One copied symbol: its device (so symbols of one device stay one device), component, gate and offset.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct ClipItem {
    pub dev_key: Id,
    pub comp: String,
    pub version: u32,
    pub gate_no: u32,
    pub dx: f32,
    pub dy: f32,
    pub rot: u8,
    pub function: String,
    pub hla: String,
    pub loc: String,
    /// Placement-local state that goes with the symbol: texts left out, and its scale.
    pub hidden: std::collections::BTreeSet<u32>,
    pub scale: f32,
    /// For a cut: the symbol taken off the sheet; pasting puts this same symbol back (same device)
    pub cut_gate: Option<Id>,
}

/// One copied wire segment, relative to the first copied symbol (G30).
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct ClipWire {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub color: String,
    pub section: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Props {
    Device(Id),
    Wire(Id),
    Text(Id),
    Sheet(Id),
    Sheets,
    Project,
    Field(Id),
    Image(Id),
    FrameAttr(Id, usize),
    /// One text of a placed symbol (gate, text slot): its value and its format on the sheet.
    SymText(Id, u32),
}

/// Fields for editing several sheets at once; each applies only when its box is ticked.
#[derive(Default, Clone)]
pub(crate) struct SheetDraft {
    pub title: (bool, String),
    pub cover: (bool, bool),
    pub hla: (bool, String),
    pub loc: (bool, String),
    pub issue: (bool, String),
    pub date: (bool, String),
    pub drawn_by: (bool, String),
    /// the selected sheets have different document types (none ticked until one is chosen)
    pub cover_mixed: bool,
    /// fields whose value differs between the sheets: title, =, +, issue, date, drawn by
    pub mixed: [bool; 6],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LeftTab {
    Sheet,
    Devices,
    PanelPlaced,
    PanelNotPlaced,
    Signals,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RightTab {
    Component,
    Symbol,
    Misc,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RightDockMode {
    Library,
    Inspector,
    Split,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RibbonPanel {
    /// Follows the active drafting tool automatically.
    Auto,
    /// Wire Numbering options ribbon.
    WireNum,
    /// Signal Numbering options ribbon.
    SignalNum,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum BottomTab {
    Messages,
    Results,
}

/// What the last click in a project tree picked; the Preview window shows it (as in the original).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum TreePick {
    Sheet(Id),
    Device(Id),
    Gate(Id),
}

/// A tree item whose name is being edited in place (F2 or Rename in the Sheets / Devices tree).
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum TreeRename {
    Sheet(Id),
    Device(Id),
    /// an =HLA folder (its =)
    Hla(String),
    /// a +LOC folder: its = and +
    Loc(String, String),
}

#[derive(Clone, PartialEq)]
pub(crate) enum LibSel {
    Comp(String, u32),
    Symbol(String),
}

pub(crate) struct Drag {
    pub(crate) gates: Vec<Id>,
    pub(crate) wires: Vec<Id>,
    pub(crate) texts: Vec<Id>,
    pub(crate) fields: Vec<Id>,
    pub(crate) images: Vec<Id>,
    pub(crate) shapes: Vec<Id>,
    pub(crate) start_mm: [f32; 2],
    pub(crate) orig: [f32; 2],
    pub(crate) last: [f32; 2],
    pub(crate) before: Project,
    pub(crate) moved: bool,
    /// Ctrl+M / arrow keys: the symbol follows the cursor without holding the button
    pub(crate) follow: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum PendingPinAction {
    ChangeComponent { dev_id: Id, name: String, version: u32 },
    UpdateFromLibrary,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingPinWarning {
    pub(crate) action: PendingPinAction,
    pub(crate) impacts: Vec<crate::engine::PinImpact>,
}

#[derive(Clone, Debug)]
pub(crate) struct TermPlanDialog {
    pub(crate) strips: std::collections::BTreeSet<String>,
    pub(crate) all_strips: bool,
    pub(crate) prefix: String,
    pub(crate) start: u32,
    pub(crate) jumpers: bool,
}

/// Dragging part of a connection: a straight segment (moves sideways) or a node (junction/bend).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum WireGrab {
    Segment(Id),
    Node(Id),
}

pub(crate) struct WireDrag {
    pub(crate) grab: WireGrab,
    pub(crate) start_mm: [f32; 2],
    pub(crate) orig: [f32; 2],
    pub(crate) last: [f32; 2],
    pub(crate) before: Project,
    pub(crate) moved: bool,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) struct Shot {
    path: PathBuf,
    frame: u32,
    requested: bool,
    done: Arc<Mutex<Option<Result<(), String>>>>,
}

/// PDF/print options plus the object scope captured from the invoking command (G81).
/// `None` is a global File command; `Some` is a project/tree invocation.
#[derive(Clone)]
pub(crate) struct PdfDialog {
    range: u8,
    show: bool,
    opts: render::PdfOptions,
    invoked_scope: Option<ProjectScope>,
}

pub struct App {
    pub(crate) lib: Library,
    pub(crate) lib_path: PathBuf,
    pub(crate) project: Project,
    pub(crate) path: Option<PathBuf>,
    pub(crate) derived: Derived,
    pub(crate) undo: Vec<Project>,
    pub(crate) redo: Vec<Project>,
    /// the redo steps the last checkpoint cleared (`cancel_checkpoint` brings them back)
    pub(crate) redo_kept: Vec<Project>,
    pub(crate) saved_rev: u64,
    /// A file command waiting for the "save changes?" answer (G27).
    pub(crate) pending_file: Option<FileAct>,
    /// PDF export options and invoked object scope while the dialog is open (G19/G81).
    pub(crate) pdf_dialog: Option<PdfDialog>,
    /// File ▸ New template choice (G13, G57).
    pub(crate) new_dialog: Option<NewDlg>,
    /// File ▸ Save as Template dialog (G57).
    pub(crate) save_tpl: Option<SaveTpl>,
    /// The PDF dialog is in Print mode (G47): OK sends the sheets to the printer.
    pub(crate) print_mode: bool,
    /// Tree Control Properties dialog open (G17).
    pub(crate) tree_props: bool,
    /// Tree Control Properties being edited (tab, given structure, hierarchies)
    pub(crate) tree_draft: Option<crate::trees::TreeDraft>,
    /// B8 / G140: sheets or devices waiting for the Delete query
    pub(crate) tree_delete: Option<crate::trees::TreeDelete>,
    /// G137 / G114: the open New Assignment / New Location / Structure Node Properties dialog
    pub(crate) struct_draft: Option<crate::trees::StructDraft>,
    /// G117 / G132: sheets or devices cut / copied in a tree
    pub(crate) tree_clip: Option<crate::trees::TreeClip>,
    /// put a note of the tree clipboard in the system clipboard (so Ctrl+V is reported)
    pub(crate) tree_clip_sys: bool,
    /// "Don't show this message again" in the Delete query (kept per user)
    pub(crate) skip_delete_query: bool,
    /// a PDF just written, waiting for "Show the exported PDF file?"
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) pdf_written: Option<std::path::PathBuf>,
    /// The window may close: nothing unsaved, or the user answered.
    pub(crate) close_ok: bool,
    pub(crate) cur_sheet: Id,
    /// Open sheets in tab order (G7); empty (`cur_sheet == 0`) when no sheet is open (G15).
    pub(crate) open_sheets: Vec<Id>,
    pub(crate) zoom: f32,
    pub(crate) pan: Vec2,
    pub(crate) need_fit: bool,
    pub(crate) center_on: Option<[f32; 2]>,
    pub(crate) tool: Tool,
    pub(crate) sel: Option<Sel>,
    /// All potentials highlighted by the signal command (G79); tree commands toggle one member.
    pub(crate) hi_nets: std::collections::BTreeSet<usize>,
    pub(crate) drag: Option<Drag>,
    pub(crate) left_tab: LeftTab,
    pub(crate) right_tab: RightTab,
    pub(crate) bottom_tab: BottomTab,
    pub(crate) filter_article: String,
    pub(crate) filter_desc: String,
    pub(crate) lib_sel: Option<LibSel>,
    pub(crate) messages: Vec<String>,
    pub(crate) show_reports: bool,
    /// Tree-invoked report scope; None is the ordinary whole-project report dialog (G81).
    pub(crate) report_scope: Option<ProjectScope>,
    pub(crate) show_frame_editor: bool,
    pub(crate) frame_ed: crate::framedit::FrameEditorState,
    /// Revision management: release dialog (kind, what the user entered) and the status window
    pub(crate) rev_dialog: Option<(crate::revision::ReleaseKind, crate::revision::ReleaseInput)>,
    pub(crate) show_rev_status: bool,
    /// Revision Management → Clear All Releases asks first
    pub(crate) rev_clear_confirm: bool,
    pub(crate) frame_cp: bool,
    pub(crate) report_tab: ReportKind,
    pub(crate) props: Option<Props>,
    pub(crate) editor: CompEditor,
    pub(crate) mouse_mm: Option<[f32; 2]>,
    pub(crate) show_grid: bool,
    pub(crate) wire_color: String,
    pub(crate) wire_section: String,
    pub(crate) text_h: f32,
    /// style for new free texts (format bar)
    pub(crate) text_style: TextStyle,
    /// a selection handle being dragged (field / image edge or corner, text size)
    pub(crate) resize: Option<crate::input::Resize>,
    pub(crate) shot: Option<Shot>,
    pub(crate) last_title: String,
    pub(crate) focus_canvas: bool,
    /// Shape Properties reveals and focuses the existing shape-style bar (G78).
    pub(crate) focus_shape_bar: bool,
    pub(crate) sheet_sel: std::collections::BTreeSet<Id>,
    /// Last sheet clicked without Shift: the start of a Shift+click range.
    pub(crate) sheet_anchor: Option<Id>,
    /// Sheets being dragged in the Sheets tree.
    pub(crate) sheet_drag: Option<Vec<Id>>,
    /// U23: the sheets being dragged are a whole sheet group (its folder was dragged)
    pub(crate) sheet_drag_group: bool,
    /// F2 / Rename: the tree item whose name is edited in place
    pub(crate) tree_rename: Option<TreeRename>,
    /// the =HLA (and +LOC) folder clicked last in a tree, when no sheet or device was picked after it
    pub(crate) tree_folder: Option<(LeftTab, String, Option<String>)>,
    /// the left tree pane was clicked last (F2 renames there instead of opening properties)
    pub(crate) tree_focus: bool,
    /// where the left tree pane was drawn last
    pub(crate) tree_rect: Rect,
    /// Open Sheet Renumber dialog: the sheets and the start number.
    pub(crate) renumber: Option<(Vec<Id>, u32)>,
    pub(crate) sheet_draft: SheetDraft,
    /// Space while drawing a connection: route vertical first instead of horizontal first
    pub(crate) wire_vfirst: bool,
    /// further selected symbols (Ctrl+A, Ctrl+click)
    pub(crate) extra_sel: Vec<Id>,
    /// further selected wires, texts, fields and images in a multi-object selection (G56, G47)
    pub(crate) extra_wires: Vec<Id>,
    pub(crate) extra_texts: Vec<Id>,
    pub(crate) extra_fields: Vec<Id>,
    pub(crate) extra_images: Vec<Id>,
    pub(crate) extra_shapes: Vec<Id>,
    /// line width, colour, line type and fill for the next shape (shape bar)
    pub(crate) shape_style: crate::model::ShapeStyle,
    pub(crate) clipboard: Vec<ClipItem>,
    /// Wires copied with the symbols: the lines joining them and those inside the selection.
    pub(crate) clip_wires: Vec<ClipWire>,
    /// the wires of the paste in progress (turned with R / X / Y like its symbols, G30)
    pub(crate) paste_wires: Vec<ClipWire>,
    /// Name of the macro on the cursor (G37); its wires never fall back to the clipboard's.
    pub(crate) paste_macro: Option<String>,
    pub(crate) macro_dialog: Option<crate::macros::MacroDialog>,
    pub(crate) options_dialog: Option<crate::options_ui::OptionsDialog>,
    pub(crate) plc_dialog: Option<crate::plc_ui::PlcDialog>,
    pub(crate) cables_dialog: Option<crate::cables_ui::CablesDialog>,
    pub(crate) panel_dialog: Option<crate::panel_ui::PanelDialog>,
    /// the frame of the last area selection and the symbols it selected (G30)
    pub(crate) sel_frame: Option<([f32; 2], [f32; 2], Vec<Id>)>,
    /// The source wires of the last copy (a cut removes them).
    pub(crate) clip_wire_ids: Vec<Id>,
    /// A symbol text being dragged: symbol, slot, grab point, shift at the start, project before.
    pub(crate) label_drag: Option<(Id, u32, [f32; 2], [f32; 2], Project)>,
    /// Status bar note while a command runs, e.g. "*** COLLISION *** (x,y)" (G3).
    pub(crate) status_note: Option<String>,
    pub(crate) clip_sys: bool,
    pub(crate) last_comp: Option<(String, u32)>,
    pub(crate) pending_click: Option<[f32; 2]>,
    pub(crate) snap_move: bool,
    pub(crate) show_keys: bool,
    /// the command whose new key the shortcuts window waits for
    pub(crate) key_capture: Option<crate::keymap::Cmd>,
    pub(crate) key_capture_add: bool,
    pub(crate) key_filter: String,
    pub(crate) show_search: bool,
    /// Edit ▸ Replace… (Ctrl+H): find, replace-with and options
    pub(crate) show_replace: bool,
    pub(crate) replace_find: String,
    pub(crate) replace_with: String,
    pub(crate) replace_opts: crate::model::ReplaceOpts,
    /// G92: Edit ▸ Change Signals on Selected Pins (Ctrl+W) and Signal Properties
    pub(crate) sig_pins: Option<SigPinsDlg>,
    pub(crate) sig_name: Option<SigNameDlg>,
    /// Devices tree ▸ strip ▸ Sort Terminals…
    pub(crate) sort_strip: Option<SortStripDlg>,
    /// Insert ▸ Attribute Text… (G93)
    pub(crate) attr_text: Option<AttrTextDlg>,
    /// Edit ▸ Paste Extended… (G84/G132): the dialog, then the options the paste tool uses
    pub(crate) paste_ext_dlg: Option<PasteExt>,
    pub(crate) paste_ext: Option<PasteExt>,
    /// F2: the text being typed over where it stands (G155)
    pub(crate) inline_edit: Option<crate::textedit::InlineEdit>,
    /// Text Properties: the typed value and why it cannot be kept
    pub(crate) text_dlg: crate::textedit::TextDlg,
    /// Copy format / Paste format: a text's style and height
    pub(crate) fmt_clip: Option<(TextStyle, f32)>,
    pub(crate) search: String,
    pub(crate) show_coords: bool,
    pub(crate) coord: [f32; 2],
    pub(crate) coord_relative: bool,
    pub(crate) show_rotdlg: bool,
    pub(crate) fullscreen: bool,
    pub(crate) zoom_req: Option<([f32; 2], [f32; 2])>,
    /// area selection rectangle being dragged (start, current)
    pub(crate) rubber: Option<([f32; 2], [f32; 2])>,
    pub(crate) wdrag: Option<WireDrag>,
    /// a placement was started by dragging from a tree: releasing over the sheet drops it
    pub(crate) dnd: bool,
    /// symbols highlighted with "Highlight all symbols"
    pub(crate) hi_gates: Vec<Id>,
    /// symbols of the net just wired, shown with dotted boxes until the next click (G8)
    pub(crate) net_boxes: Vec<Id>,
    pub(crate) crosshair: bool,
    /// View → Connection Types: wires drawn in a colour per signal, with the signal name
    pub(crate) connection_types: bool,
    pub(crate) mark_open_ends: bool,
    pub(crate) show_preview: bool,
    pub(crate) show_status: bool,
    /// which side panels are open (kept between runs)
    pub(crate) layout: PanelLayout,
    /// a pane's ✕ was clicked this frame (0 tree, 1 database, 2 messages)
    pub(crate) pane_close: Option<u8>,
    /// Focus on the drawing: the layout to go back to
    pub(crate) focus_saved: Option<PanelLayout>,
    pub(crate) show_device_table: bool,
    pub(crate) devtable_filter: [String; 6],
    pub(crate) new_sheet: Option<NewSheetDraft>,
    /// symbols marked in the device tree (Ctrl/Shift+click) for "Place One-by-One"
    pub(crate) dev_tree_sel: Vec<Id>,
    /// U5: a device the Devices tree opens its folders for and scrolls to on its next draw.
    pub(crate) reveal_dev: Option<Id>,
    /// A sheet the Sheets tree opens its folders for and scrolls to on its next draw.
    pub(crate) reveal_sheet: Option<Id>,
    /// Cross-references drawn on the open sheet (sheet, project revision, links), for clicks
    /// and the hand cursor.
    pub(crate) ref_links: Option<(Id, u64, Vec<crate::render::RefLink>)>,
    /// Devices selected in the Devices tree (Ctrl+click adds).
    pub(crate) dev_sel: std::collections::BTreeSet<Id>,
    /// Devices being dragged in the Devices tree.
    pub(crate) dev_drag: Option<Vec<Id>>,
    /// Folder Properties dialog: old =, old + (None for an = folder), new =, new +.
    pub(crate) folder_edit: Option<(String, Option<String>, String, String)>,
    /// last item clicked in the Sheets/Devices tree, shown in the Preview window
    pub(crate) tree_pick: Option<TreePick>,
    /// The Devices tree's pick is a terminal strip's row (its first terminal in `tree_pick`).
    pub(crate) tree_pick_strip: bool,
    /// the project as it was when the open properties dialog came up or was last applied
    pub(crate) props_base: Option<(Props, Project)>,
    /// The sheet the user last picked (tree selection or active sheet) while Sheet Properties
    /// is open; picking another one shows that sheet's properties.
    pub(crate) props_sheet_seen: Option<Id>,
    /// The Properties dialog's edits until OK / Apply (the project itself stays as it is).
    pub(crate) props_draft: Option<Project>,
    pub(crate) place_queue: std::collections::VecDeque<Id>,
    pub(crate) devprop_tab: u8,
    pub(crate) devtable_cp: bool,
    /// Device Table sort: column (0..5) and descending; usize::MAX = the designation order
    pub(crate) devtable_sort: (usize, bool),
    /// Device Table rows ticked for a batch change, and the = / + to give them.
    pub(crate) devtable_sel: std::collections::BTreeSet<Id>,
    pub(crate) devtable_batch: (String, String),
    /// Device Table scope captured from the invoking tree node (None: all devices).
    pub(crate) devtable_scope: Option<ProjectScope>,
    /// Warning confirmation dialog before a part swap or library update changes pin signals (G31/G48).
    pub(crate) pending_pin_warn: Option<PendingPinWarning>,
    /// Configure Terminal Plan dialog (G43).
    pub(crate) term_plan_dialog: Option<TermPlanDialog>,
    /// Translations dictionary editor window (G45) + draft `(lang, key, val)` inputs.
    pub(crate) show_translations: bool,
    pub(crate) show_attr_defs: bool,
    pub(crate) dxf_wiz: Option<crate::dxfwiz::DxfWizard>,
    /// "Save Components to Library" window: its rows (picked or not), this sheet only, frames too.
    pub(crate) lib_export: Option<crate::dialogs::LibExportDialog>,
    /// Strip Properties: the strip being edited (its id names the original).
    pub(crate) strip_edit: Option<Strip>,
    /// Make Assembly window.
    pub(crate) make_asm: Option<crate::dialogs::MakeAsmDialog>,
    pub(crate) tr_draft: (String, String, String),
    /// The translation entry currently being edited; only its first live keystroke checkpoints.
    pub(crate) translation_edit: Option<(String, String)>,
    /// The field being edited (typed in, dragged): its edits make one undo step together
    /// (`checkpoint_edit`); cleared when no field has focus and no button is held.
    pub(crate) edit_step: Option<String>,
    /// Web build: the component-database link question shown on load.
    #[cfg(target_arch = "wasm32")]
    pub(crate) lib_prompt: Option<LibPrompt>,
    /// W3: where the drawing is, and whether it (not a dialog) was clicked last
    pub(crate) canvas_rect: Rect,
    pub(crate) canvas_focus: bool,
    /// Recovery copies: `None` until the copy left by the last run was checked; then the
    /// revision last copied (`Some(None)`: none kept)
    pub(crate) autosave_rev: Option<Option<u64>>,
    /// Web, browsers without file access: the revision last "saved" as a download. The browser
    /// cannot tell whether the file was kept, so its recovery copy stays (M16).
    pub(crate) unconfirmed_rev: Option<u64>,
    /// Signal reference dialog: Connect to also lists references that already have a partner.
    pub(crate) sig_show_referred: bool,
    pub(crate) autosave_at: f64,
    /// a recovery copy waiting for Restore / Discard
    pub(crate) recover: Option<crate::autosave::Snapshot>,
    /// generated lists that no longer match the project (marked, regenerated on demand)
    pub(crate) stale_reports: Vec<ReportKind>,
    /// The interactive app works out which list sheets are out of date once edits pause, not
    /// on every edit or drag step (it builds every list); tests and commands do it at once.
    pub(crate) defer_stale: bool,
    pub(crate) stale_pending: bool,
    pub(crate) stale_since: Option<f64>,
    /// W2: library changes not yet written to its file
    pub(crate) lib_unsaved: bool,
    /// Web build: a file command waiting for the asynchronous save to finish.
    #[cfg(target_arch = "wasm32")]
    pub(crate) after_save: Option<FileAct>,
    /// Web build: the tab title and dirty flag last handed to the page.
    #[cfg(target_arch = "wasm32")]
    pub(crate) web_state: (String, bool),
    /// Active 2-tone UI theme (Light CAD White+Red by default).
    pub(crate) ui_theme: crate::theme::UiTheme,
    /// Independent schematic paper surface mode (White by default).
    pub(crate) paper_mode: crate::theme::PaperMode,
    /// Right dock view mode: Library (default), Inspector, or Split.
    pub(crate) right_dock_mode: RightDockMode,
    /// Optional non-tool ribbon mode (Wire Numbering / Signal Numbering).
    pub(crate) ribbon_panel: RibbonPanel,
    /// Ctrl+K Command Palette visibility and search query.
    pub(crate) show_cmd_palette: bool,
    pub(crate) cmd_palette_query: String,
}

/// Web build: what the "Component database" question on load offers.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum LibPrompt {
    /// First visit: no library file linked yet.
    Link,
    /// A remembered library file whose access the browser wants re-allowed with a click.
    Reconnect(String),
}

/// Insert New Sheet dialog fields.
#[derive(Clone, Default)]
pub(crate) struct NewSheetDraft {
    pub name: String,
    pub title: String,
    pub hla: String,
    pub loc: String,
    pub paper: Option<Paper>,
    pub frame_name: Option<String>,
    pub characteristic: String,
    pub cover: bool,
    pub at: Option<Id>,
    pub before: bool,
}

impl App {
    pub fn new(ctx: &egui::Context, shot: Option<PathBuf>, open: Option<PathBuf>) -> Self {
        let ui_theme: crate::theme::UiTheme = crate::prefs::load("ui_theme").unwrap_or_default();
        let paper_mode: crate::theme::PaperMode = crate::prefs::load("paper_mode").unwrap_or_else(|| ui_theme.default_paper());
        crate::theme::apply_visuals(ctx, ui_theme);
        crate::menus::set_show_planned(crate::prefs::load("show_planned").unwrap_or(false));
        set_high_res_images(crate::prefs::load("high_res_images").unwrap_or(true));
        let lib_path = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("library.ohmlib")))
            .unwrap_or_else(|| PathBuf::from("library.ohmlib"));
        let mut messages = vec![format!("Ohmline {} (independent electrical CAD) 64 Bit", crate::app::version())];
        let lib_text = std::fs::read_to_string(&lib_path).ok();
        let parsed = lib_text.as_deref().map(|s| serde_json::from_str::<Library>(s).map_err(|e| e.to_string()));
        if let Some(Err(e)) = &parsed {
            // never let the built-in library be saved over a library that could not be read:
            // keep the file aside for repair
            let aside = lib_path.with_extension("ohmlib.unreadable");
            let kept = std::fs::copy(&lib_path, &aside).is_ok();
            messages.push(format!(
                "E - Library {} could not be read ({e}); the built-in library is used{}",
                lib_path.display(),
                if kept { format!(" and the file was kept as {}", aside.display()) } else { String::new() }
            ));
        }
        let mut lib = match parsed.and_then(|r| r.ok()) {
            Some(l) if shot.is_none() => {
                messages.push(format!("I - Library {} loaded: {} components, {} symbols", lib_path.display(), l.components.len(), l.symbols.len()));
                l
            }
            _ => {
                let l = seed::library();
                messages.push(format!("I - Built-in library: {} components, {} symbols", l.components.len(), l.symbols.len()));
                l
            }
        };
        lib.ensure_builtin_frames();
        let added = seed::add_missing_symbols(&mut lib);
        if added > 0 {
            messages.push(format!("I - {added} built-in symbol(s) added to the symbol list (saved with the library)"));
        }
        seed::add_missing_macros(&mut lib);
        seed::add_missing_frames(&mut lib);
        let added = seed::add_missing_components(&mut lib);
        if added > 0 {
            messages.push(format!("I - {added} built-in component(s) added to the database (saved with the library)"));
        }
        let mut project = seed::demo_project(&lib);
        let mut path = None;
        if let Some(p) = open {
            match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str::<Project>(&s).map_err(|e| e.to_string())) {
                Ok(mut pr) => {
                    pr.upgrade_frame();
                    messages.extend(pr.repair_after_load(version()));
                    project = pr;
                    path = Some(p);
                }
                Err(e) => messages.push(format!("E - Could not open project: {e}")),
            }
        }
        project.rev = 1;
        let derived = engine::compute(&project);
        messages.push(format!(
            "I - Project '{}' opened: {} sheets, {} devices, {} wires, {} signals",
            project.name,
            project.sheets.len(),
            project.devices.len(),
            project.wires.len(),
            derived.potentials.len()
        ));
        let args: Vec<String> = std::env::args().collect();
        let start = args.iter().position(|a| a == "--sheet").and_then(|i| args.get(i + 1)).cloned();
        let cur_sheet = if let Some(n) = start {
            project.sheets.iter().find(|s| s.name == n).map(|s| s.id).unwrap_or(0)
        } else if shot.is_some() || path.is_none() {
            project.sheets.first().map(|s| s.id).unwrap_or(0)
        } else {
            // File opened from disk starts with no sheet open (G15 / e3_strict)
            0
        };
        let open_sheets = if cur_sheet != 0 { vec![cur_sheet] } else { vec![] };
        App {
            lib,
            lib_path,
            project,
            path,
            derived,
            undo: vec![],
            redo: vec![],
            redo_kept: vec![],
            saved_rev: 1,
            pending_file: None,
            pdf_dialog: None,
            new_dialog: None,
            save_tpl: None,
            print_mode: false,
            tree_props: false,
            tree_draft: None,
            tree_delete: None,
            struct_draft: None,
            tree_clip: None,
            tree_clip_sys: false,
            skip_delete_query: crate::prefs::load("skip_delete_query").unwrap_or(false),
            pdf_written: None,
            close_ok: false,
            cur_sheet,
            open_sheets,
            zoom: 2.0,
            pan: Vec2::ZERO,
            need_fit: true,
            center_on: None,
            tool: Tool::Select,
            sel: None,
            hi_nets: Default::default(),
            drag: None,
            left_tab: if args.iter().any(|a| a == "--devices") { LeftTab::Devices } else { LeftTab::Sheet },
            right_tab: RightTab::Component,
            bottom_tab: BottomTab::Messages,
            filter_article: String::new(),
            filter_desc: String::new(),
            lib_sel: None,
            messages,
            show_reports: false,
            report_scope: None,
            show_frame_editor: false,
            frame_ed: crate::framedit::FrameEditorState::default(),
            rev_dialog: None,
            show_rev_status: false,
            rev_clear_confirm: false,
            frame_cp: false,
            report_tab: ReportKind::Bom,
            props: None,
            editor: CompEditor::default(),
            mouse_mm: None,
            show_grid: true,
            wire_color: "BK".into(),
            wire_section: "1.5".into(),
            text_h: 2.5,
            text_style: TextStyle::default(),
            resize: None,
            shot: shot.map(|path| Shot { path, frame: 0, requested: false, done: Arc::new(Mutex::new(None)) }),
            last_title: String::new(),
            focus_canvas: false,
            focus_shape_bar: false,
            sheet_sel: Default::default(),
            sheet_anchor: None,
            sheet_drag: None,
            sheet_drag_group: false,
            tree_rename: None,
            tree_folder: None,
            tree_focus: false,
            tree_rect: Rect::NOTHING,
            renumber: None,
            sheet_draft: SheetDraft::default(),
            wire_vfirst: false,
            extra_sel: vec![],
            extra_wires: vec![],
            extra_texts: vec![],
            extra_fields: vec![],
            extra_images: vec![],
            extra_shapes: vec![],
            shape_style: Default::default(),
            clipboard: vec![],
            clip_wires: vec![],
            paste_wires: vec![],
            paste_macro: None,
            macro_dialog: None,
            options_dialog: None,
            plc_dialog: None,
            cables_dialog: None,
            panel_dialog: None,
            sel_frame: None,
            clip_wire_ids: vec![],
            label_drag: None,
            status_note: None,
            clip_sys: false,
            last_comp: None,
            pending_click: None,
            snap_move: true,
            show_keys: std::env::args().any(|a| a == "--keys"),
            key_capture: None,
            key_capture_add: false,
            key_filter: String::new(),
            show_search: false,
            show_replace: false,
            replace_find: String::new(),
            replace_with: String::new(),
            replace_opts: Default::default(),
            sig_pins: None,
            sig_name: None,
            sort_strip: None,
            attr_text: None,
            paste_ext_dlg: None,
            paste_ext: None,
            inline_edit: None,
            text_dlg: Default::default(),
            fmt_clip: None,
            search: String::new(),
            show_coords: false,
            coord: [0.0, 0.0],
            coord_relative: false,
            show_rotdlg: false,
            fullscreen: false,
            zoom_req: None,
            
            rubber: None,
            wdrag: None,
            dnd: false,
            hi_gates: vec![],
            net_boxes: vec![],
            crosshair: false,
            connection_types: false,
            mark_open_ends: true,
            show_preview: true,
            show_status: true,
            layout: crate::prefs::load("layout").unwrap_or_else(|| PanelLayout::for_width(ctx.content_rect().width())),
            focus_saved: None,
            pane_close: None,
            show_device_table: false,
            devtable_filter: Default::default(),
            new_sheet: None,
            dev_tree_sel: vec![],
            reveal_dev: None,
            reveal_sheet: None,
            ref_links: None,
            dev_sel: Default::default(),
            dev_drag: None,
            folder_edit: None,
            tree_pick: None,
            tree_pick_strip: false,
            props_base: None,
            props_sheet_seen: None,
            props_draft: None,
            place_queue: Default::default(),
            devprop_tab: 0,
            devtable_cp: false,
            devtable_sort: (usize::MAX, false),
            devtable_sel: Default::default(),
            devtable_batch: Default::default(),
            devtable_scope: None,
            pending_pin_warn: None,
            term_plan_dialog: None,
            show_translations: false,
            show_attr_defs: false,
            dxf_wiz: None,
            lib_export: None,
            strip_edit: None,
            make_asm: None,
            tr_draft: ("de".into(), String::new(), String::new()),
            translation_edit: None,
            edit_step: None,
            #[cfg(target_arch = "wasm32")]
            lib_prompt: None,
            lib_unsaved: false,
            stale_reports: vec![],
            defer_stale: false,
            stale_pending: false,
            stale_since: None,
            autosave_rev: None,
            unconfirmed_rev: None,
            sig_show_referred: false,
            autosave_at: 0.0,
            recover: None,
            canvas_rect: Rect::NOTHING,
            canvas_focus: true,
            #[cfg(target_arch = "wasm32")]
            after_save: None,
            #[cfg(target_arch = "wasm32")]
            web_state: (String::new(), false),
            ui_theme,
            paper_mode,
            right_dock_mode: RightDockMode::Library,
            ribbon_panel: RibbonPanel::Auto,
            show_cmd_palette: false,
            cmd_palette_query: String::new(),
        }
    }

    pub(crate) fn palette(&self) -> crate::theme::Palette {
        self.ui_theme.palette()
    }

    pub(crate) fn set_theme(&mut self, ctx: &egui::Context, theme: crate::theme::UiTheme) {
        self.ui_theme = theme;
        self.paper_mode = theme.default_paper();
        crate::theme::apply_visuals(ctx, theme);
        crate::prefs::store("ui_theme", &theme);
        crate::prefs::store("paper_mode", &self.paper_mode);
    }

    pub(crate) fn set_paper(&mut self, paper: crate::theme::PaperMode) {
        self.paper_mode = paper;
        crate::prefs::store("paper_mode", &paper);
    }

    pub(crate) fn log(&mut self, s: impl Into<String>) {
        self.messages.push(s.into());
    }

    pub(crate) fn checkpoint(&mut self) {
        self.edit_step = None;
        self.undo.push(self.project.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        // kept until the next step, for `cancel_checkpoint`
        self.redo_kept = std::mem::take(&mut self.redo);
    }

    /// View ▸ Full Screen (F11): the window on the desktop, the page in the browser (L13).
    pub(crate) fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = ctx;
            self.fullscreen = crate::web::toggle_fullscreen();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.fullscreen = !self.fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
        }
    }

    /// Take back the step the last `checkpoint` took, for an edit that was refused after
    /// all (L8): no empty undo step is left and redo is as it was.
    pub(crate) fn cancel_checkpoint(&mut self) {
        self.undo.pop();
        self.redo = std::mem::take(&mut self.redo_kept);
    }

    /// One undo step for a run of edits of the same field (`key`): every keystroke or drag
    /// frame calls this, only the first one takes the step.
    pub(crate) fn checkpoint_edit(&mut self, key: &str) {
        if self.edit_step.as_deref() != Some(key) {
            self.checkpoint();
            self.edit_step = Some(key.to_string());
        }
    }

    fn bump_rev(&mut self) {
        // a restored snapshot must never look "unchanged" to the derived-data cache
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_000_000);
        self.project.rev = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub(crate) fn clear_selection(&mut self) {
        self.sel = None;
        self.extra_sel.clear();
        self.extra_wires.clear();
        self.extra_texts.clear();
        self.extra_fields.clear();
        self.extra_images.clear();
        self.extra_shapes.clear();
    }

    pub(crate) fn do_undo(&mut self) {
        if let Some(p) = self.undo.pop() {
            let cur = std::mem::replace(&mut self.project, p);
            self.redo.push(cur);
            self.bump_rev();
            self.clear_selection();
            self.ensure_sheet();
        }
    }
    pub(crate) fn do_redo(&mut self) {
        if let Some(p) = self.redo.pop() {
            let cur = std::mem::replace(&mut self.project, p);
            self.undo.push(cur);
            self.bump_rev();
            self.clear_selection();
            self.ensure_sheet();
        }
    }
    pub(crate) fn ensure_sheet(&mut self) {
        self.open_sheets.retain(|id| self.project.sheet(*id).is_some());
        if self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_none() {
            self.cur_sheet = self.open_sheets.last().copied().unwrap_or(0);
        }
        if self.cur_sheet != 0 && !self.open_sheets.contains(&self.cur_sheet) {
            self.open_sheets.push(self.cur_sheet);
        }
    }

    pub(crate) fn close_sheet(&mut self, id: Id) {
        if let Some(pos) = self.open_sheets.iter().position(|x| *x == id) {
            self.open_sheets.remove(pos);
            if self.cur_sheet == id {
                let next = if pos < self.open_sheets.len() {
                    Some(self.open_sheets[pos])
                } else {
                    self.open_sheets.last().copied()
                };
                self.cur_sheet = next.unwrap_or(0);
                self.clear_selection();
                if let Tool::Wire(_) = self.tool {
                    self.tool = Tool::Wire(vec![]);
                }
            }
        }
    }

    pub(crate) fn close_other_sheets(&mut self, keep: Id) {
        if self.project.sheet(keep).is_none() {
            return;
        }
        self.open_sheets = vec![keep];
        if self.cur_sheet != keep {
            self.cur_sheet = keep;
            self.clear_selection();
            if let Tool::Wire(_) = self.tool {
                self.tool = Tool::Wire(vec![]);
            }
        }
    }

    pub(crate) fn close_all_sheets(&mut self) {
        self.open_sheets.clear();
        self.cur_sheet = 0;
        self.clear_selection();
        self.tool = Tool::Select;
    }

    pub(crate) fn refresh(&mut self) {
        if self.derived.rev != self.project.rev {
            // terminals stay under the strip of their designation
            self.project.sync_strips();
            if self.project.park_inactive_members() > 0 {
                self.clear_selection();
            }
            // Potential indices are recomputed, not persistent IDs. Remember the highlighted
            // nets by stable pin and wire identities so an unrelated edit cannot move the
            // highlight to a different signal (G79).
            let highlighted_pins: std::collections::BTreeSet<(Id, u32)> = self
                .hi_nets
                .iter()
                .filter_map(|k| self.derived.potentials.get(*k))
                .flat_map(|pot| pot.pins.iter())
                .filter_map(|i| self.derived.pins.get(*i))
                .map(|pin| (pin.gate, pin.node_no))
                .collect();
            let highlighted_wires: std::collections::BTreeSet<Id> = self
                .project
                .wires
                .values()
                .filter(|w| self.derived.pot_of_node.get(&w.a).is_some_and(|k| self.hi_nets.contains(k)))
                .map(|w| w.id)
                .collect();
            self.derived = engine::compute(&self.project);
            // signal references follow their signal
            if engine::sync_signal_refs(&mut self.project, &self.derived) {
                self.derived = engine::compute(&self.project);
            }
            if self.defer_stale {
                self.stale_pending = true;
                self.stale_since = None;
            } else {
                self.compute_stale();
            }
            let mut remapped = std::collections::BTreeSet::new();
            for (k, potential) in self.derived.potentials.iter().enumerate() {
                if potential.pins.iter().filter_map(|i| self.derived.pins.get(*i)).any(|pin| highlighted_pins.contains(&(pin.gate, pin.node_no))) {
                    remapped.insert(k);
                }
            }
            for wire in self.project.wires.values().filter(|w| highlighted_wires.contains(&w.id)) {
                if let Some(k) = self.derived.pot_of_node.get(&wire.a).copied() {
                    remapped.insert(k);
                }
            }
            self.hi_nets = remapped;
        }
    }

    /// Which list sheets no longer show what the project gives (see `defer_stale`).
    pub(crate) fn compute_stale(&mut self) {
        self.stale_pending = false;
        // report sheets keep what they showed when generated: lists the data no longer
        // matches are marked out of date and regenerated on demand
        if self.project.report_data.len() < ReportKind::ALL.iter().filter(|k| self.project.sheets.iter().any(|s| s.report == Some(**k))).count() {
            crate::reports::freeze_missing_reports(&mut self.project, &self.derived);
        }
        self.stale_reports = crate::reports::stale_reports(&self.project, &self.derived);
        for k in &self.stale_reports {
            let sheet = self.project.sheets.iter().find(|s| s.report == Some(*k)).map(|s| s.id);
            self.derived.checks.push(engine::Check {
                severity: engine::Severity::Warning,
                text: format!("{} is out of date: Tools ▸ Regenerate Reports", k.title()),
                sheet,
                at: None,
            });
        }
    }

    /// The out-of-date lists, worked out now if they are pending (before export or print).
    pub(crate) fn ensure_stale(&mut self) {
        if self.stale_pending {
            self.compute_stale();
        }
    }

    /// Work out pending out-of-date lists once edits and drags have paused for a moment.
    pub(crate) fn stale_tick(&mut self, ctx: &egui::Context) {
        if !self.stale_pending {
            return;
        }
        const PAUSE: f64 = 0.3;
        let busy = self.drag.is_some() || self.wdrag.is_some() || self.resize.is_some() || self.label_drag.is_some() || ctx.input(|i| i.pointer.any_down());
        let now = ctx.input(|i| i.time);
        let since = *self.stale_since.get_or_insert(now);
        if !busy && now - since >= PAUSE {
            self.compute_stale();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(PAUSE));
        }
    }

    // ───────────── file operations ─────────────

    pub(crate) fn save(&mut self, as_new: bool) {
        self.project.saved_by = version().to_string();
        #[cfg(target_arch = "wasm32")]
        {
            match serde_json::to_string_pretty(&self.project) {
                Ok(s) => crate::web::project_save(s, as_new, format!("{}.ohm", self.project.name), self.project.rev),
                Err(e) => {
                    // nothing was saved, so a command waiting for the save must not run later
                    self.after_save = None;
                    self.log(format!("E - Save failed: {e}"));
                }
            }
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let path = if as_new || self.path.is_none() {
            rfd::FileDialog::new().add_filter("Ohmline project", &["ohm"]).set_file_name(format!("{}.ohm", self.project.name)).save_file()
        } else {
            self.path.clone()
        };
        #[cfg(not(target_arch = "wasm32"))]
        let Some(path) = path else { return };
        #[cfg(not(target_arch = "wasm32"))]
        match serde_json::to_string_pretty(&self.project).map_err(|e| e.to_string()).and_then(|s| write_safely(&path, s.as_bytes())) {
            Ok(()) => {
                self.log(format!("I - Project saved to {}", path.display()));
                self.path = Some(path);
                self.saved_rev = self.project.rev;
            }
            Err(e) => self.log(format!("E - Save failed: {e}")),
        }
    }

    pub(crate) fn dirty(&self) -> bool {
        self.project.rev != self.saved_rev
    }

    /// New, Open, Close or Exit: with unsaved changes ask first (G27).
    pub(crate) fn file_cmd(&mut self, act: FileAct, ctx: &egui::Context) {
        if self.dirty() {
            self.pending_file = Some(act);
        } else {
            self.run_file_cmd(act, ctx);
        }
    }

    fn run_file_cmd(&mut self, act: FileAct, ctx: &egui::Context) {
        match act {
            FileAct::New | FileAct::Close => self.new_project(),
            FileAct::Open => self.open(),
            FileAct::ImportE3 => self.import_e3s(),
            FileAct::Exit => {
                self.close_ok = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// The "save changes?" question of a pending file command, and the window's close button.
    pub(crate) fn file_guard(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.close_ok && self.shot.is_none() {
            if self.dirty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.pending_file = Some(FileAct::Exit);
            }
        }
        let Some(act) = self.pending_file else { return };
        let mut open = true;
        let mut answer = None;
        let name = self.project.name.clone();
        crate::dialog::Dialog::new("Ohmline").id_salt("file_guard").open(&mut open).show(ctx, |ui| {
            ui.add_space(6.0);
            ui.label(format!("Do you want to save the changes to project '{name}'?"));
            ui.add_space(10.0);
            answer = crate::dialog::buttons(ui, &[("Yes", true), ("No", true), ("Cancel", true)]);
        });
        match (answer, open) {
            (Some(0), _) => {
                self.pending_file = None;
                // web: the save finishes later; the command runs once it has (`poll_web`)
                #[cfg(target_arch = "wasm32")]
                {
                    self.after_save = Some(act);
                }
                self.save(false);
                // a cancelled or failed save keeps the work and the question's command undone
                #[cfg(not(target_arch = "wasm32"))]
                if !self.dirty() {
                    self.run_file_cmd(act, ctx);
                }
            }
            (Some(1), _) => {
                // "No" discards only if the command goes through: the project is not marked
                // saved here, so a cancelled or failed Open keeps the edits dirty (G27); New,
                // Close and a successful Open replace the project anyway, Exit closes.
                self.pending_file = None;
                // "No" on Exit: the changes were given up on purpose, so no recovery copy
                if act == FileAct::Exit && self.autosave_rev.is_some() {
                    crate::autosave::clear();
                    self.autosave_rev = Some(None);
                }
                self.run_file_cmd(act, ctx);
            }
            (Some(_), _) | (None, false) => self.pending_file = None,
            _ => {}
        }
    }

    pub(crate) fn open(&mut self) {
        #[cfg(target_arch = "wasm32")]
        crate::web::project_open();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = rfd::FileDialog::new().add_filter("Ohmline project", &["ohm"]).pick_file() else { return };
            let text = std::fs::read_to_string(&path).map_err(|e| e.to_string());
            self.load_project_text(path, text);
        }
    }

    /// File ▸ Import ▸ E³ project: pick an `.e3s` file and make a new project of it (G36).
    pub(crate) fn import_e3s(&mut self) {
        #[cfg(target_arch = "wasm32")]
        crate::web::pick_e3s();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = rfd::FileDialog::new().add_filter("E3.series project", &["e3s", "E3S"]).pick_file() else { return };
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("project.e3s").to_string();
            match std::fs::read(&path) {
                Ok(bytes) => self.import_e3s_bytes(&name, &bytes),
                Err(e) => self.log(format!("E - Could not read {}: {e}", path.display())),
            }
        }
    }

    /// Replace the project with the one imported from the E³ file `bytes`; it is a new,
    /// unsaved project (saving asks where).
    pub(crate) fn import_e3s_bytes(&mut self, name: &str, bytes: &[u8]) {
        match guarded(|| crate::e3s::import(name, bytes, Library::default())) {
            Ok((p, sum)) => {
                self.project = p;
                self.bump_rev();
                self.saved_rev = 0;
                self.path = None;
                #[cfg(target_arch = "wasm32")]
                crate::web::project_forget();
                self.undo.clear();
                self.redo.clear();
                self.clear_selection();
                self.cur_sheet = initial_e3_sheet(&self.project);
                self.open_sheets = if self.cur_sheet != 0 { vec![self.cur_sheet] } else { vec![] };
                self.need_fit = true;
                self.log(format!(
                    "I - E3 project imported from {name}: {} sheets, {} devices, {} symbols placed, {} wire segments, {} texts",
                    sum.sheets, sum.devices, sum.gates, sum.wires, sum.texts
                ));
                if sum.unmapped_nodes > 0 {
                    self.log(format!("W - {} connection points could not be matched to a device pin", sum.unmapped_nodes));
                }
                if sum.no_part > 0 {
                    self.log(format!("I - {} devices have no E3 part and are left out of the parts list", sum.no_part));
                }
                if sum.article_from_part > 0 {
                    self.log(format!("W - {} devices have no ArticleNumber attribute: their article number is the E3 part name; check it before ordering", sum.article_from_part));
                }
                if sum.no_description > 0 {
                    self.log(format!("W - {} devices: the file holds no manufacturer or description for their part (E3 keeps them in its component database); fill them in the component library", sum.no_description));
                }
                self.log("I - Tools ▸ Save Components to Library... keeps the imported components for other projects".to_string());
            }
            Err(e) => self.log(format!("E - Could not import {name}: {e}")),
        }
    }

    /// Replace the project with the one read from `path` (G15: no sheet open afterwards).
    /// Returns whether the project was read (W1: only then may the web build save over the file).
    pub(crate) fn load_project_text(&mut self, path: PathBuf, text: Result<String, String>) -> bool {
        match text.and_then(|s| serde_json::from_str::<Project>(&s).map_err(|e| e.to_string())) {
            Ok(mut p) => {
                p.upgrade_frame();
                for m in p.repair_after_load(version()) {
                    self.log(m);
                }
                self.project = p;
                self.bump_rev();
                self.path = Some(path.clone());
                self.undo.clear();
                self.redo.clear();
                self.clear_selection();
                if self.shot.is_some() {
                    self.cur_sheet = self.project.sheets.first().map(|s| s.id).unwrap_or(0);
                    self.open_sheets = if self.cur_sheet != 0 { vec![self.cur_sheet] } else { vec![] };
                } else {
                    // G15: opening an existing project starts with no sheet open
                    self.open_sheets.clear();
                    self.cur_sheet = 0;
                }
                self.need_fit = true;
                self.saved_rev = self.project.rev;
                self.log(format!("I - Project opened: {}", path.display()));
                true
            }
            Err(e) => {
                self.log(format!("E - Could not open {}: {e}", path.display()));
                false
            }
        }
    }

    /// File ▸ New: choose the starting template first (G13).
    pub(crate) fn new_project(&mut self) {
        self.new_dialog = Some(NewDlg::default());
    }

    /// Start afresh on project `p` (File ▸ New).
    fn start_project(&mut self, p: Project, what: &str) {
        self.project = p;
        self.bump_rev();
        self.saved_rev = self.project.rev;
        self.undo.clear();
        self.redo.clear();
        self.path = None;
        #[cfg(target_arch = "wasm32")]
        crate::web::project_forget();
        self.cur_sheet = self.project.sheets.iter().find(|s| s.doc_type == DocType::Schematic).map(|s| s.id).unwrap_or_else(|| self.project.sheets.first().map(|s| s.id).unwrap_or(0));
        self.open_sheets = vec![self.cur_sheet];
        self.need_fit = true;
        self.clear_selection();
        self.log(format!("I - New project created from the template: {what}"));
    }

    /// New project from the dialog's choice: built-in template `pick` (or, past the built-ins,
    /// a template of the library), on library frame `frame` instead of the template's own (G57).
    pub(crate) fn new_project_pick(&mut self, pick: usize, frame: Option<&str>) {
        let f = frame.and_then(|n| self.lib.frames.iter().find(|f| f.name == n)).cloned();
        let n = ProjectTemplate::ALL.len();
        if pick < n {
            let t = ProjectTemplate::ALL[pick];
            self.start_project(seed::new_project_on(t, f), t.label());
        } else if let Some(t) = self.lib.templates.get(pick - n).cloned() {
            self.start_project(seed::project_from_template(&t, f), &t.name);
        }
    }

    /// The File ▸ New template choice (G13, G57): built-in and library templates, and the
    /// frame the new project goes on.
    pub(crate) fn new_project_window(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.new_dialog.take() else { return };
        let mut open = true;
        let mut answer = None;
        let n = ProjectTemplate::ALL.len();
        let frames: Vec<String> = self.lib.frames.iter().map(|f| f.name.clone()).collect();
        let tpls: Vec<(String, String)> = self.lib.templates.iter().map(|t| (t.name.clone(), t.description.clone())).collect();
        crate::dialog::Dialog::new("New Project").open(&mut open).show(ctx, |ui| {
            ui.strong("Template");
            for (i, t) in ProjectTemplate::ALL.iter().enumerate() {
                ui.radio_value(&mut dlg.pick, i, t.label());
            }
            if !tpls.is_empty() {
                ui.add_space(4.0);
                ui.strong("Company templates");
                for (i, (name, desc)) in tpls.iter().enumerate() {
                    let r = ui.radio_value(&mut dlg.pick, n + i, name.as_str());
                    if !desc.is_empty() {
                        r.on_hover_text(desc.as_str());
                    }
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Frame:");
                let shown = dlg.frame.clone().unwrap_or_else(|| "The template's own".into());
                egui::ComboBox::from_id_salt("new_proj_frame").width(220.0).selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut dlg.frame, None, "The template's own");
                    for f in &frames {
                        ui.selectable_value(&mut dlg.frame, Some(f.clone()), f.as_str());
                    }
                });
            });
            ui.label(egui::RichText::new("The DACI panel template lays its standard sheets out for the frame chosen. Tree layout and BOM layout can be changed later (Tree Control Properties, Project Settings).").small());
            ui.add_space(8.0);
            let is_lib = dlg.pick >= n && dlg.pick < n + tpls.len();
            answer = crate::dialog::buttons(ui, &[("OK", true), ("Delete Template", is_lib), ("Cancel", true)]);
        });
        match (answer, open) {
            (Some(0), _) => self.new_project_pick(dlg.pick, dlg.frame.as_deref()),
            (Some(1), _) => {
                if let Some(i) = dlg.pick.checked_sub(n).filter(|i| *i < self.lib.templates.len()) {
                    let t = self.lib.templates.remove(i);
                    self.save_library();
                    self.log(format!("I - Template deleted from the library: {}", t.name));
                }
                dlg.pick = 0;
                self.new_dialog = Some(dlg);
            }
            (Some(_), _) | (None, false) => {}
            _ => self.new_dialog = Some(dlg),
        }
    }

    /// The project (or its selected sheets) as a library template named `name` (G57).
    pub(crate) fn make_template(&self, name: &str, description: &str, selected_only: bool) -> TemplateDef {
        let keep: Vec<Id> = self.sheet_sel.iter().copied().collect();
        let keep = if selected_only && !keep.is_empty() { Some(keep.as_slice()) } else { None };
        TemplateDef { name: name.trim().to_string(), description: description.trim().to_string(), project: Box::new(self.project.to_template(keep)) }
    }

    /// File ▸ Save as Template (G57): name, description, all or the selected sheets.
    pub(crate) fn save_template_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.save_tpl.take() else { return };
        let mut open = true;
        let mut answer = None;
        let sel = self.sheet_sel.len();
        let all = self.project.sheets.len();
        let exists = self.lib.templates.iter().any(|t| t.name == st.name.trim());
        crate::dialog::Dialog::new("Save as Template").open(&mut open).show(ctx, |ui| {
            egui::Grid::new("save_tpl_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("Name:");
                ui.add(egui::TextEdit::singleline(&mut st.name).desired_width(260.0));
                ui.end_row();
                ui.label("Description:");
                ui.add(egui::TextEdit::singleline(&mut st.description).desired_width(260.0));
                ui.end_row();
            });
            ui.add_space(4.0);
            ui.radio_value(&mut st.selected_only, false, format!("All {all} sheets"));
            ui.add_enabled_ui(sel > 0, |ui| ui.radio_value(&mut st.selected_only, true, format!("The {sel} sheet(s) selected in the Sheets tree")));
            if exists {
                ui.label(egui::RichText::new("A template of this name is replaced.").small());
            }
            ui.label(egui::RichText::new("Kept in the company library; File ▸ New offers it. Revisions are not kept.").small());
            ui.add_space(6.0);
            answer = crate::dialog::buttons(ui, &[("OK", !st.name.trim().is_empty()), ("Cancel", true)]);
        });
        match (answer, open) {
            (Some(0), _) => {
                let t = self.make_template(&st.name, &st.description, st.selected_only);
                let (n, name) = (t.project.sheets.len(), t.name.clone());
                self.lib.save_template(t);
                self.save_library();
                self.log(format!("I - Template saved to the library: {name} ({n} sheets)"));
            }
            (Some(_), _) | (None, false) => {}
            _ => self.save_tpl = Some(st),
        }
    }

    /// File ▸ Print… (G47): range and colour, then the browser / system print dialog.
    pub(crate) fn print_dialog(&mut self) {
        self.open_pdf_dialog(true, None);
    }

    pub(crate) fn print_dialog_scoped(&mut self, scope: ProjectScope) {
        self.open_pdf_dialog(true, Some(scope));
    }

    fn open_pdf_dialog(&mut self, printing: bool, invoked_scope: Option<ProjectScope>) {
        // Global File commands keep their original default: Selected for a multi-selection,
        // otherwise All. A tree invocation instead defaults to its captured object scope.
        let range = match invoked_scope.as_ref() {
            Some(scope) if scope == &ProjectScope::Project => 0,
            Some(_) => 3,
            None if self.sheet_sel.len() > 1 => 2,
            None => 0,
        };
        let empty = self.pdf_scope_for_range(range, &invoked_scope).sheet_ids(&self.project).is_empty();
        if empty {
            self.log(if printing { "W - Print scope contains no sheets; choose another range or cancel" } else { "W - PDF export scope contains no sheets; choose another range or cancel" });
        }
        self.print_mode = printing;
        self.pdf_dialog = Some(PdfDialog { range, show: false, opts: render::PdfOptions::default(), invoked_scope });
    }

    fn pdf_scope_for_range(&self, range: u8, invoked: &Option<ProjectScope>) -> ProjectScope {
        match range {
            0 => ProjectScope::Project,
            1 if self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some() => ProjectScope::Sheets(vec![self.cur_sheet]),
            1 => ProjectScope::Sheets(vec![]),
            2 => ProjectScope::Sheets(self.project.sheets.iter().map(|s| s.id).filter(|id| self.sheet_sel.contains(id)).collect()),
            3 => invoked.clone().unwrap_or_else(|| ProjectScope::Sheets(vec![])),
            _ => ProjectScope::Sheets(vec![]),
        }
    }

    /// Warn when sheets about to be exported or printed hold lists that are out of date.
    fn warn_stale_in(&mut self, which: &[Id]) {
        self.ensure_stale();
        let stale: Vec<&'static str> = self
            .stale_reports
            .iter()
            .filter(|k| self.project.sheets.iter().any(|s| s.report == Some(**k) && which.contains(&s.id)))
            .map(|k| k.title())
            .collect();
        if !stale.is_empty() {
            self.log(format!("W - Out-of-date lists in the output: {} (Tools ▸ Regenerate Reports)", stale.join(", ")));
        }
    }

    /// Print the chosen sheets: in the browser through its print dialog, on the desktop with the
    /// system's print command for PDF files (G47).
    pub(crate) fn print_now_scoped(&mut self, scope: ProjectScope, opts: render::PdfOptions) {
        self.refresh();
        let which = scope.sheet_ids(&self.project);
        if which.is_empty() {
            self.log("W - Print scope contains no sheets; nothing was sent to the printer");
            return;
        }
        self.warn_stale_in(&which);
        let opts = render::PdfOptions { user_password: String::new(), owner_password: String::new(), pdf_a: false, ..opts };
        let bytes = render::export_pdf_sheets_with_options(&self.project, &self.derived, &which, opts);
        #[cfg(target_arch = "wasm32")]
        {
            crate::web::print_pdf(&bytes);
            self.log(format!("I - {} sheet(s) sent to the print dialog", which.len()));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = std::env::temp_dir().join(format!("ohmline-print-{}.pdf", std::process::id()));
            match std::fs::write(&path, &bytes) {
                Ok(()) => match print_with_system(&path) {
                    Ok(()) => self.log(format!("I - {} sheet(s) sent to the default printer", which.len())),
                    Err(e) => {
                        self.log(format!("W - Printing failed ({e}); the PDF opens instead, print it from the viewer"));
                        open_with_system(&path);
                    }
                },
                Err(e) => self.log(format!("E - Could not write the print file: {e}")),
            }
        }
    }

    /// File ▸ Export ▸ PDF: first the options (G19), then the file.
    pub(crate) fn export_pdf(&mut self) {
        self.open_pdf_dialog(false, None);
    }

    /// Export exactly the scope captured from a project/tree command (G81).
    pub(crate) fn export_pdf_scoped(&mut self, scope: ProjectScope) {
        self.open_pdf_dialog(false, Some(scope));
    }

    /// Insert ▸ Graphic / Image…: pick a PNG file and place it onto the current sheet (G47).
    pub(crate) fn insert_image_from_file(&mut self) {
        if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).is_none() {
            self.log("W - Open a sheet first before inserting an image");
            return;
        }
        #[cfg(target_arch = "wasm32")]
        crate::web::pick_png(crate::web::PngTarget::Sheet);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = rfd::FileDialog::new().add_filter("Image (PNG / JPEG)", &["png", "jpg", "jpeg"]).pick_file() else { return };
            match std::fs::read(&path) {
                Ok(b) => self.place_image(&path, &b),
                Err(e) => self.log(format!("E - Could not read image {}: {e}", path.display())),
            }
        }
    }

    /// U14: pick a PNG/JPEG as the frame's company or client logo.
    pub(crate) fn pick_logo(&mut self, key: &str) {
        #[cfg(target_arch = "wasm32")]
        crate::web::pick_png(crate::web::PngTarget::Logo(key.to_string()));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = rfd::FileDialog::new().add_filter("Image (PNG / JPEG)", &["png", "jpg", "jpeg"]).pick_file() else { return };
            match std::fs::read(&path) {
                Ok(b) => self.set_logo(key, &path.display().to_string(), &b),
                Err(e) => self.log(format!("E - Could not read image {}: {e}", path.display())),
            }
        }
    }

    pub(crate) fn set_logo(&mut self, key: &str, name: &str, bytes: &[u8]) {
        match image::load_from_memory(bytes) {
            Ok(im) => {
                // keep the project small: logos are scaled down to at most 600 px wide
                let im = if im.width() > 600 { im.resize(600, 600, image::imageops::FilterType::Triangle) } else { im };
                let rgba = im.to_rgba8();
                let (w, h) = rgba.dimensions();
                if let Some(e) = EmbeddedImage::from_rgba(w, h, rgba.as_raw()) {
                    self.checkpoint();
                    self.project.logos.insert(key.to_string(), e);
                    self.project.touch();
                    self.log(format!("I - {key} logo set from {name}"));
                }
            }
            Err(e) => self.log(format!("E - Could not decode PNG {name}: {e}")),
        }
    }

    /// Place PNG `bytes` (read from `path`) onto the current sheet.
    pub(crate) fn place_image(&mut self, path: &std::path::Path, bytes: &[u8]) {
        if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).is_none() {
            self.log("W - Open a sheet first before inserting an image");
            return;
        }
        let dyn_im = match image::load_from_memory(bytes) {
            Ok(im) => im,
            Err(e) => {
                self.log(format!("E - Could not decode PNG {}: {e}", path.display()));
                return;
            }
        };
        let rgba = dyn_im.to_rgba8();
        let (pw, ph) = rgba.dimensions();
        if pw == 0 || ph == 0 {
            return;
        }
        let Some(emb) = EmbeddedImage::from_rgba(pw, ph, rgba.as_raw()) else { return };
        let aspect = (ph as f32 / pw as f32).clamp(0.05, 20.0);
        let w_mm = 40.0;
        let h_mm = (w_mm * aspect).clamp(5.0, 200.0);
        let sf = self.project.sheet_frame(self.cur_sheet);
        let at = self.mouse_mm.unwrap_or([sf.area_lo()[0] + 20.0, sf.area_lo()[1] + 20.0]);
        let g = self.project.settings.grid_mm;
        let x = snap(at[0], g);
        let y = snap(at[1], g);
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("image.png").to_string();
        self.checkpoint();
        let id = self.project.alloc();
        self.project.images.insert(
            id,
            SheetImage { id, sheet: self.cur_sheet, x, y, w: w_mm, h: h_mm, name: name.clone(), image: emb, dxf: None, layer: Default::default() },
        );
        self.project.touch();
        self.clear_selection();
        self.sel = Some(Sel::Image(id));
        self.props = Some(Props::Image(id));
        self.log(format!("I - Image '{name}' ({pw}×{ph} px) placed on sheet"));
    }

    /// Insert ▸ Graphic ▸ DXF drawing… (G47): pick an ASCII DXF and place it on the current sheet.
    pub(crate) fn insert_dxf_from_file(&mut self) {
        if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).is_none() {
            self.log("W - Open a sheet first before inserting a DXF drawing");
            return;
        }
        #[cfg(target_arch = "wasm32")]
        crate::web::pick_sheet_dxf();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = rfd::FileDialog::new().add_filter("AutoCAD DXF", &["dxf", "DXF"]).pick_file() else { return };
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("drawing.dxf").to_string();
            match std::fs::read(&path) {
                Ok(bytes) => self.place_dxf(&name, &String::from_utf8_lossy(&bytes)),
                Err(e) => self.log(format!("E - Could not read DXF {}: {e}", path.display())),
            }
        }
    }

    /// Open the DXF import wizard; OK puts the lines and texts on the sheet as shapes and texts.
    pub(crate) fn place_dxf(&mut self, name: &str, text: &str) {
        self.open_dxf_wizard(name, text);
    }

    /// Write the PDF with the chosen range and options; offers to show it afterwards.
    pub(crate) fn export_pdf_now_scoped(&mut self, scope: ProjectScope, show: bool, opts: render::PdfOptions) {
        self.refresh();
        let which = scope.sheet_ids(&self.project);
        if which.is_empty() {
            self.log("W - PDF export scope contains no sheets; no file was written");
            return;
        }
        self.warn_stale_in(&which);
        #[cfg(target_arch = "wasm32")]
        {
            let bytes = render::export_pdf_sheets_with_options(&self.project, &self.derived, &which, opts);
            let name = format!("{}.pdf", self.project.name);
            let shown = crate::web::download(&name, "application/pdf", &bytes, show);
            self.log(format!("I - {} sheet(s) exported to {name}", which.len()));
            if !shown {
                self.log("W - The browser blocked the new tab for the PDF: allow pop-ups for this page to have it shown; the file is in your downloads");
            }
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let Some(path) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name(format!("{}.pdf", self.project.name)).save_file() else { return };
        #[cfg(not(target_arch = "wasm32"))]
        let bytes = render::export_pdf_sheets_with_options(&self.project, &self.derived, &which, opts.clone());
        #[cfg(not(target_arch = "wasm32"))]
        match write_safely(&path, &bytes) {
            Ok(()) => {
                let mode_lbl = match opts.color_mode {
                    render::PdfColorMode::Color => "Colour",
                    render::PdfColorMode::Grayscale => "Grayscale",
                    render::PdfColorMode::Monochrome => "Black & White",
                };
                let pdfa_lbl = if opts.pdf_a { ", PDF/A-1b" } else { "" };
                self.log(format!("I - {} sheet(s) exported ({mode_lbl}{pdfa_lbl}) to {}", which.len(), path.display()));
                if show {
                    open_with_system(&path);
                } else {
                    self.pdf_written = Some(path);
                }
            }
            Err(e) => self.log(format!("E - PDF export failed: {e}")),
        }
    }

    /// The PDF export options and the "Show the exported PDF file?" question (G19).
    pub(crate) fn pdf_windows(&mut self, ctx: &egui::Context) {
        if let Some(PdfDialog { mut range, mut show, mut opts, invoked_scope }) = self.pdf_dialog.clone() {
            let mut open = true;
            let mut answer = None;
            let n_sel = self.sheet_sel.len();
            let has_cur = self.project.sheet(self.cur_sheet).is_some();
            let cur = self.project.sheet(self.cur_sheet).map(|s| s.name.clone()).unwrap_or_else(|| "none".into());
            let total = self.project.sheets.len();
            let invoked_description = invoked_scope.as_ref().map(|scope| scope.description(&self.project)).unwrap_or_default();
            let invoked_count = invoked_scope.as_ref().map(|scope| scope.sheet_ids(&self.project).len()).unwrap_or(0);
            let has_invoked_scope = invoked_scope.as_ref().is_some_and(|scope| scope != &ProjectScope::Project);
            let printing = self.print_mode;
            let stale: Vec<&'static str> = self.stale_reports.iter().map(|k| k.title()).collect();
            let mut regen = false;
            crate::dialog::Dialog::new(if printing { "Print" } else { "Export PDF" }).open(&mut open).show(ctx, |ui| {
                if !stale.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(egui::Color32::from_rgb(200, 110, 0), format!("⚠ Out of date: {} – these sheets do not show the drawing as it is now.", stale.join(", ")));
                        regen = ui.button("Regenerate Reports").clicked();
                    });
                    ui.add_space(6.0);
                }
                ui.strong("Range");
                ui.radio_value(&mut range, 0, format!("All sheets ({total})"));
                ui.add_enabled_ui(has_cur, |ui| {
                    ui.radio_value(&mut range, 1, format!("Current sheet ({cur})"));
                });
                ui.add_enabled_ui(n_sel > 0, |ui| {
                    ui.radio_value(&mut range, 2, format!("Selected sheets ({n_sel})"));
                });
                if has_invoked_scope {
                    ui.radio_value(&mut range, 3, format!("Invoked scope: {invoked_description} ({invoked_count} sheets)"));
                }
                ui.add_space(6.0);
                ui.strong(if printing { "Colour" } else { "Colour & archival options" });
                ui.horizontal(|ui| {
                    ui.label("Colour mode:");
                    egui::ComboBox::from_id_salt("pdf_color_mode")
                        .selected_text(match opts.color_mode {
                            render::PdfColorMode::Color => "Colour (RGB)",
                            render::PdfColorMode::Grayscale => "Grayscale",
                            render::PdfColorMode::Monochrome => "Black & White (Monochrome)",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut opts.color_mode, render::PdfColorMode::Color, "Colour (RGB)");
                            ui.selectable_value(&mut opts.color_mode, render::PdfColorMode::Grayscale, "Grayscale");
                            ui.selectable_value(&mut opts.color_mode, render::PdfColorMode::Monochrome, "Black & White (Monochrome)");
                        });
                });
                if printing {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(if cfg!(target_arch = "wasm32") { "The browser's print dialog opens (choose the printer and paper there)." } else { "The sheets go to the default printer." }).small());
                    ui.add_space(8.0);
                    answer = crate::dialog::buttons(ui, &[("Print", true), ("Cancel", true)]);
                    return;
                }
                ui.checkbox(&mut opts.pdf_a, "PDF/A-1b (metadata, embedded fonts & ICC output intent)");
                ui.checkbox(&mut opts.compress, "Compress pages and images (smaller file)");
                ui.add_space(6.0);
                ui.strong("Security");
                ui.add_enabled_ui(!opts.pdf_a, |ui| {
                    egui::Grid::new("pdf_sec").num_columns(2).show(ui, |ui| {
                        ui.label("Password to open:");
                        ui.add(egui::TextEdit::singleline(&mut opts.user_password).password(true).desired_width(160.0));
                        ui.end_row();
                        ui.label("Permissions password:");
                        ui.add(egui::TextEdit::singleline(&mut opts.owner_password).password(true).desired_width(160.0));
                        ui.end_row();
                    });
                    ui.add_enabled_ui(opts.encrypted(), |ui| {
                        ui.checkbox(&mut opts.allow_print, "Allow printing");
                        ui.checkbox(&mut opts.allow_copy, "Allow copying text");
                    });
                });
                if opts.pdf_a {
                    ui.label(egui::RichText::new("PDF/A files cannot be password-protected.").small());
                } else if opts.encrypted() {
                    ui.label(egui::RichText::new("Encrypted with 128-bit RC4 (standard security handler).").small());
                }
                ui.add_space(6.0);
                ui.checkbox(&mut show, "Open the PDF file after exporting");
                ui.label(egui::RichText::new("The file has a bookmark per sheet; cross-references are clickable links.").small());
                ui.add_space(8.0);
                answer = crate::dialog::buttons(ui, &[("OK", true), ("Cancel", true)]);
            });
            if regen {
                self.regenerate_reports(false);
            }
            match (answer, open) {
                (Some(0), _) => {
                    let scope = self.pdf_scope_for_range(range, &invoked_scope);
                    self.pdf_dialog = None;
                    if printing {
                        self.print_now_scoped(scope, opts);
                    } else {
                        self.export_pdf_now_scoped(scope, show, opts);
                    }
                }
                (Some(_), _) | (None, false) => self.pdf_dialog = None,
                _ => self.pdf_dialog = Some(PdfDialog { range, show, opts, invoked_scope }),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = self.pdf_written.clone() {
            let mut open = true;
            let mut answer = None;
            crate::dialog::Dialog::new("Ohmline").id_salt("pdf_window").open(&mut open).show(ctx, |ui| {
                ui.add_space(6.0);
                ui.label("Show the exported PDF file?");
                ui.add_space(10.0);
                answer = crate::dialog::buttons(ui, &[("Yes", true), ("No", true)]);
            });
            match (answer, open) {
                (Some(0), _) => {
                    open_with_system(&path);
                    self.pdf_written = None;
                }
                (Some(_), _) | (None, false) => self.pdf_written = None,
                _ => {}
            }
        }
    }

    /// The wire list for the panel builder, as one CSV file.
    pub(crate) fn export_panel_wiring(&mut self) {
        self.refresh();
        let t = reports::panel_wiring(&self.project, &self.derived);
        let name = format!("{} - {}.csv", self.project.name, t.title);
        #[cfg(target_arch = "wasm32")]
        {
            crate::web::download(&name, "text/csv", t.to_csv_file(self.project.settings.csv_comma).as_bytes(), false);
            // L13: the same message as on the desktop
            self.log(format!("I - Wire list for panel builder: {} wires written to {name}", t.rows.len()));
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(file) = rfd::FileDialog::new().set_file_name(&name).add_filter("CSV", &["csv"]).save_file() else { return };
            match write_safely(&file, t.to_csv_file(self.project.settings.csv_comma).as_bytes()) {
                Ok(()) => self.log(format!("I - Wire list for panel builder: {} wires written to {}", t.rows.len(), file.display())),
                Err(e) => self.log(format!("E - Wire list not written: {e}")),
            }
        }
    }

    pub(crate) fn export_csv(&mut self) {
        self.refresh();
        #[cfg(target_arch = "wasm32")]
        {
            let files = self.all_reports().values().map(|t| (format!("{} - {}.csv", file_safe(&self.project.name), t.title), t.to_csv_file(self.project.settings.csv_comma))).collect();
            crate::web::write_folder(files);
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let Some(dir) = rfd::FileDialog::new().pick_folder() else { return };
        #[cfg(not(target_arch = "wasm32"))]
        let tables = self.all_reports();
        #[cfg(not(target_arch = "wasm32"))]
        let mut n = 0;
        #[cfg(not(target_arch = "wasm32"))]
        for t in tables.values() {
            let file = dir.join(format!("{} - {}.csv", file_safe(&self.project.name), t.title));
            match write_safely(&file, t.to_csv_file(self.project.settings.csv_comma).as_bytes()) {
                Ok(()) => n += 1,
                Err(e) => self.log(format!("E - {} not written: {e}", file.display())),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.log(format!("I - {n} reports written as CSV to {}", dir.display()));
    }

    /// Sheets a drawing export works on when no tree scope was given: the sheets ticked in
    /// the Sheets tree, else the open sheet, else the whole project.
    pub(crate) fn default_export_sheets(&self) -> Vec<Id> {
        if self.sheet_sel.len() > 1 {
            return self.project.sheets.iter().map(|s| s.id).filter(|id| self.sheet_sel.contains(id)).collect();
        }
        if self.project.sheet(self.cur_sheet).is_some() {
            return vec![self.cur_sheet];
        }
        self.project.sheets.iter().map(|s| s.id).collect()
    }

    /// File ▸ Export ▸ DXF / As Image (SVG), and the tree's Export DXF/DWG / Export as Image
    /// (G103, G134): one file per sheet, named after the project and the sheet.
    pub(crate) fn export_drawing(&mut self, fmt: DrawFormat, scope: Option<ProjectScope>) {
        self.refresh();
        let ids = match scope {
            Some(sc) => sc.sheet_ids(&self.project),
            None => self.default_export_sheets(),
        };
        if ids.is_empty() {
            self.log("W - No sheet to export");
            return;
        }
        let (ext, what) = match fmt {
            DrawFormat::Dxf => ("dxf", "sheets written as DXF"),
            DrawFormat::Svg => ("svg", "sheets written as SVG"),
        };
        let files: Vec<(String, String)> = ids
            .iter()
            .filter_map(|&id| {
                let sh = self.project.sheet(id)?;
                let body = match fmt {
                    DrawFormat::Dxf => crate::drawexport::sheets_dxf(&self.project, &self.derived, &[id]),
                    DrawFormat::Svg => crate::drawexport::sheet_svg(&self.project, &self.derived, id),
                };
                Some((format!("{} - {}.{ext}", file_safe(&self.project.name), file_safe(&sh.name)), body))
            })
            .collect();
        #[cfg(target_arch = "wasm32")]
        {
            if files.len() == 1 {
                let mime = if ext == "svg" { "image/svg+xml" } else { "application/dxf" };
                crate::web::download(&files[0].0, mime, files[0].1.as_bytes(), false);
                self.log(format!("I - Sheet written as {} to {}", ext.to_uppercase(), files[0].0));
            } else {
                crate::web::write_folder_as(files, what);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if files.len() == 1 {
                let Some(file) = rfd::FileDialog::new().set_file_name(&files[0].0).add_filter(&ext.to_uppercase(), &[ext]).save_file() else { return };
                match write_safely(&file, files[0].1.as_bytes()) {
                    Ok(()) => self.log(format!("I - Sheet written as {} to {}", ext.to_uppercase(), file.display())),
                    Err(e) => self.log(format!("E - {} not written: {e}", file.display())),
                }
                return;
            }
            let Some(dir) = rfd::FileDialog::new().pick_folder() else { return };
            let mut n = 0;
            for (name, body) in &files {
                let file = dir.join(name);
                match write_safely(&file, body.as_bytes()) {
                    Ok(()) => n += 1,
                    Err(e) => self.log(format!("E - {} not written: {e}", file.display())),
                }
            }
            self.log(format!("I - {n} {what} to {}", dir.display()));
        }
    }

    /// G92: open Change Signals on Selected Pins for the selected symbols.
    pub(crate) fn open_change_signals(&mut self) {
        self.refresh();
        let gates = self.selected_gates();
        let pins = crate::engine::pins_of_gates(&self.project, &self.derived, &gates);
        if pins.is_empty() {
            self.log("W - Change Signals: select the symbols whose pins get signals first");
            return;
        }
        let rows = pins
            .into_iter()
            .map(|i| {
                let pp = &self.derived.pins[i];
                let own = self.project.devices.get(&pp.device).and_then(|d| d.pin_signals.get(&pp.pin_no)).cloned().unwrap_or_default();
                SigPinRow {
                    device: pp.device,
                    pin: pp.pin_no,
                    label: reports::pin_label(&self.project, &self.derived, i),
                    signal: self.derived.potentials[self.derived.pot_of_pin[i]].signal.clone(),
                    edit: own.clone(),
                    own,
                }
            })
            .collect();
        self.sig_pins = Some(SigPinsDlg { rows, list: String::new() });
    }

    /// G92: write the pin signals of the Change Signals dialog; one undo step.
    pub(crate) fn apply_change_signals(&mut self, dlg: &SigPinsDlg) -> usize {
        let changes: Vec<(Id, u32, String)> = dlg.rows.iter().filter(|r| r.edit.trim() != r.own).map(|r| (r.device, r.pin, r.edit.trim().to_string())).collect();
        if changes.is_empty() {
            return 0;
        }
        self.checkpoint();
        let n = crate::engine::set_pin_signals(&mut self.project, &changes);
        self.project.touch();
        self.log(format!("I - Signals changed on {n} pins"));
        n
    }

    /// G92: Signal Properties of potential `k` (Signals tree, Wire Properties).
    pub(crate) fn open_signal_props(&mut self, k: usize) {
        self.refresh();
        let Some(pot) = self.derived.potentials.get(k) else { return };
        let Some(&i) = pot.pins.first() else { return };
        let pp = &self.derived.pins[i];
        let name = if pot.user { pot.signal.clone() } else { String::new() };
        self.sig_name = Some(SigNameDlg { anchor: (pp.gate, pp.node_no), old: pot.signal.clone(), named: pot.user, edit: name, pins: pot.pins.len(), error: None, focused: false });
    }

    /// G92: rename (or first name) the signal of the dialog; one undo step. Err keeps it open.
    pub(crate) fn apply_signal_name(&mut self, dlg: &SigNameDlg) -> Result<usize, String> {
        self.refresh();
        let i = self.derived.pins.iter().position(|pp| (pp.gate, pp.node_no) == dlg.anchor).ok_or("the signal is gone")?;
        let k = self.derived.pot_of_pin[i];
        let mut p = self.project.clone();
        let n = crate::engine::name_potential(&mut p, &self.derived, k, &dlg.edit)?;
        if n > 0 {
            self.checkpoint();
            self.project = p;
            self.project.touch();
            let places = if n == 1 { "1 place".to_string() } else { format!("{n} places") };
            let verb = if dlg.named { "renamed" } else { "named" };
            self.log(format!("I - Signal {} {verb} {} ({places})", dlg.old, dlg.edit.trim()));
        }
        Ok(n)
    }

    /// Sort Terminals ▸ OK: sort the strip without renaming, then renumber only when asked.
    pub(crate) fn apply_sort_strip(&mut self, dlg: &SortStripDlg) {
        self.checkpoint();
        let moved = self.project.sort_strip(&dlg.strip, &dlg.hla, &dlg.loc, dlg.how);
        let how = match dlg.how {
            crate::model::StripSort::PinName => "by terminal number",
            crate::model::StripSort::Columns => "by placement, column by column",
            crate::model::StripSort::Rows => "by placement, row by row",
        };
        let first = self.project.strip_terminals(&dlg.strip, &dlg.hla, &dlg.loc).first().copied();
        let des = first.and_then(|d| self.project.devices.get(&d)).map(|d| self.project.designation(d)).unwrap_or_else(|| format!("-{}", dlg.strip));
        if dlg.renumber {
            let n = self.project.renumber_terminal_strip(&des, dlg.start);
            self.log(format!("I - Terminals of {des} sorted {how} and renumbered {}..{}", dlg.start, dlg.start as usize + n.saturating_sub(1)));
        } else {
            self.log(format!("I - Terminals of {des} sorted {how}: {moved} moved, numbers kept"));
        }
        self.project.touch();
    }

    /// G93: Insert ▸ Attribute Text…: the selected symbol's device when one is selected.
    pub(crate) fn open_attr_text(&mut self) {
        let owner = match self.sel {
            Some(Sel::Gate(g)) => self.project.gates.get(&g).map(|g| AttrTextOf::Device(g.device)).unwrap_or(AttrTextOf::Sheet),
            _ => AttrTextOf::Sheet,
        };
        self.attr_text = Some(AttrTextDlg { owner, pick: 0, show_name: false });
    }

    /// G93: place the chosen Attribute Text beside the selected symbol (else at the pointer)
    /// and select it, so it can be moved straight away. Returns the new text.
    pub(crate) fn place_attr_text(&mut self, dlg: &AttrTextDlg) -> Option<Id> {
        let choices = attr_text_choices(&self.project, self.cur_sheet, dlg.owner);
        let (name, token) = choices.get(dlg.pick)?.clone();
        if self.project.sheet(self.cur_sheet).is_none() {
            return None;
        }
        let at = match (dlg.owner, self.sel) {
            (AttrTextOf::Device(_), Some(Sel::Gate(g))) => self.project.gates.get(&g).map(|g| [g.x + 8.0, g.y - 6.0]),
            _ => None,
        }
        .or(self.mouse_mm)
        .unwrap_or([40.0, 40.0]);
        self.checkpoint();
        let id = self.project.alloc();
        let text = if dlg.show_name { format!("{name}={token}") } else { token };
        let owner = match dlg.owner {
            AttrTextOf::Device(d) => Some(d),
            _ => None,
        };
        self.project.texts.insert(id, FreeText { id, sheet: self.cur_sheet, x: at[0], y: at[1], h: self.text_h, text, style: self.text_style, w: 0.0, bh: 0.0, vertical: false, owner, field: None, field_part: Default::default() });
        self.project.touch();
        self.clear_selection();
        self.sel = Some(Sel::Text(id));
        self.log(format!("I - Attribute text {name} placed"));
        Some(id)
    }

    /// G84/G132: Edit ▸ Paste Extended… lists the copied devices for renaming first.
    pub(crate) fn open_paste_extended(&mut self) {
        if self.clipboard.is_empty() {
            self.log("I - Nothing to paste");
            return;
        }
        let mut rows: Vec<(Id, String, String)> = vec![];
        for it in &self.clipboard {
            if it.cut_gate.is_some() || rows.iter().any(|r| r.0 == it.dev_key || PasteExt::same_strip(&self.project, r.0, it.dev_key)) {
                continue;
            }
            let mut shown = self.project.devices.get(&it.dev_key).map(|d| self.project.designation(d)).unwrap_or_else(|| it.comp.clone());
            if self.project.devices.get(&it.dev_key).map(|d| self.project.is_terminal(d)).unwrap_or(false) {
                shown += " (strip)";
            }
            rows.push((it.dev_key, shown, String::new()));
        }
        self.paste_ext_dlg = Some(PasteExt { rows, keep_names: false, ..Default::default() });
    }

    /// Edit ▸ Replace… ▸ Replace All: one undo step for every text changed.
    pub(crate) fn replace_texts(&mut self) -> usize {
        let find = self.replace_find.clone();
        if find.is_empty() {
            return 0;
        }
        if self.project.replace_preview(&find, &self.replace_with, &self.replace_opts).is_empty() {
            self.log(format!("I - \"{find}\" not found"));
            return 0;
        }
        self.checkpoint();
        let hits = self.project.replace_all(&find, &self.replace_with.clone(), &self.replace_opts.clone());
        self.project.touch();
        self.log(format!("I - {} texts changed: \"{find}\" replaced by \"{}\"", hits.len(), self.replace_with));
        hits.len()
    }

    /// Every report kind has exactly one dialog/export entry (G80).
    pub(crate) fn all_reports(&self) -> std::collections::BTreeMap<ReportKind, reports::Table> {
        ReportKind::ALL
            .into_iter()
            .map(|kind| (kind, reports::table(&self.project, &self.derived, kind)))
            .collect()
    }

    /// Write the selected report as a real plain-text table, not just open its tab.
    pub(crate) fn export_ascii_report(&mut self, kind: ReportKind) {
        self.refresh();
        let table = reports::table(&self.project, &self.derived, kind);
        let name = format!("{} - {}.txt", self.project.name, table.title);
        let ascii = table.to_ascii();
        #[cfg(target_arch = "wasm32")]
        {
            crate::web::download(&name, "text/plain", ascii.as_bytes(), false);
            self.log(format!("I - {} written as ASCII to {name}", table.title));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(file) = rfd::FileDialog::new()
                .set_file_name(&name)
                .add_filter("Plain text", &["txt"])
                .save_file()
            else {
                return;
            };
            match write_safely(&file, ascii.as_bytes()) {
                Ok(()) => self.log(format!("I - {} written as ASCII to {}", table.title, file.display())),
                Err(e) => self.log(format!("E - ASCII report not written: {e}")),
            }
        }
    }

    pub(crate) fn save_library(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            // W2: unsaved until the browser reports the file written
            self.lib_unsaved = true;
            match serde_json::to_string_pretty(&self.lib) {
                Ok(s) => crate::web::lib_save(s, false),
                Err(e) => self.log(format!("E - Library save failed: {e}")),
            }
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        match serde_json::to_string_pretty(&self.lib).map_err(|e| e.to_string()).and_then(|s| write_with_backup(&self.lib_path, s.as_bytes())) {
            Ok(()) => {
                self.lib_unsaved = false;
                self.log(format!("I - Library saved to {}", self.lib_path.display()))
            }
            Err(e) => {
                self.lib_unsaved = true;
                self.log(format!("E - Library save failed: {e}"))
            }
        }
    }

    /// Bring every device to the library's current version when its gate layout still fits.
    /// Warns first if any pin signal or connection point would change (G48).
    pub(crate) fn update_from_library(&mut self) {
        let impacts = engine::preview_library_update(&self.project, &self.lib);
        if !impacts.is_empty() {
            self.pending_pin_warn = Some(PendingPinWarning { action: PendingPinAction::UpdateFromLibrary, impacts });
            return;
        }
        self.apply_update_from_library();
    }

    pub(crate) fn apply_update_from_library(&mut self) {
        self.checkpoint();
        let mut updated = 0;
        let mut skipped = 0;
        let ids: Vec<Id> = self.project.devices.keys().copied().collect();
        for id in ids {
            let (name, ver) = {
                let d = &self.project.devices[&id];
                (d.component.clone(), d.comp_version)
            };
            let Some(cur) = self.lib.current_component(&name).cloned() else { continue };
            let sym_changed = cur.gates.iter().any(|g| match (self.project.library.symbol(&g.symbol), self.lib.symbol(&g.symbol)) {
                (Some(ps), Some(ls)) => ps != ls,
                _ => false,
            });
            if cur.version <= ver && !sym_changed {
                continue;
            }
            let old_gates: Vec<u32> = self.project.device_gates(id).iter().map(|g| g.gate_no).collect();
            if old_gates.iter().any(|g| cur.gate(*g).is_none()) {
                skipped += 1;
                continue;
            }
            self.project.import_component(&self.lib, &name, cur.version);
            if let Some(pos) = self.project.library.components.iter().position(|c| c.name == name && c.version == cur.version) {
                std::sync::Arc::make_mut(&mut self.project.library).components[pos] = cur.clone();
            }
            for g in &cur.gates {
                if let Some(s) = self.lib.symbol(&g.symbol) {
                    if let Some(pos) = self.project.library.symbols.iter().position(|x| x.name == g.symbol) {
                        std::sync::Arc::make_mut(&mut self.project.library).symbols[pos] = s.clone();
                    }
                }
                if !old_gates.contains(&g.no) {
                    let gid = self.project.alloc();
                    self.project.gates.insert(gid, GateInst { id: gid, device: id, gate_no: g.no, sheet: None, x: 0.0, y: 0.0, rot: 0, text_moves: Default::default(), texts: Default::default(), hidden: Default::default(), scale: 1.0, variant: false, text_turns: Default::default(), text_fmt: Default::default() });
                }
            }
            self.project.devices.get_mut(&id).unwrap().comp_version = cur.version;
            updated += 1;
        }
        self.project.touch();
        self.log(format!("I - Update from library: {updated} devices updated, {skipped} skipped (gate layout changed)"));
    }

    /// Rename devices per letter code in order of sheet, column position, top to bottom.
    pub(crate) fn renumber_devices(&mut self) {
        self.checkpoint();
        let p = &self.project;
        let mut items: Vec<(String, usize, i64, i64, Id)> = vec![];
        for d in p.devices.values() {
            let Some(c) = p.device_comp(d) else { continue };
            if c.kind != CompKind::Device {
                continue;
            }
            let first = p
                .device_gates(d.id)
                .into_iter()
                .filter(|g| g.sheet.is_some())
                .map(|g| (p.sheet_index(g.sheet.unwrap()), (g.x * 10.0) as i64, (g.y * 10.0) as i64))
                .min()
                .unwrap_or((usize::MAX, 0, 0));
            items.push((c.letter_code.clone(), first.0, first.1, first.2, d.id));
        }
        items.sort();
        let mut counters: std::collections::HashMap<String, u32> = Default::default();
        for (letter, _, _, _, id) in items {
            let n = counters.entry(letter.clone()).or_insert(0);
            *n += 1;
            self.project.devices.get_mut(&id).unwrap().name = format!("{letter}{n}");
        }
        self.project.touch();
        self.log("I - Devices renumbered by letter code, sheet and position");
    }

    pub(crate) fn run_numbering(&mut self) {
        self.checkpoint();
        let n = engine::number_wires(&mut self.project);
        let mode = self.project.settings.numbering.label();
        let rep = if n.repaired > 0 { format!(", {} repeated numbers replaced", n.repaired) } else { String::new() };
        self.log(format!("I - Wire numbering ({mode}) completed: {} new numbers{rep}", n.new));
    }

    /// Modify uses the existing selection-handle interaction for resizable objects.
    /// Other object types keep their established property dialog (G78).
    pub(crate) fn modify_selected(&mut self) {
        let Some(sel) = self.selection_snapshot().single() else {
            self.log("I - Modify works on one object; select a single object to drag its handles");
            return;
        };
        match sel {
            Sel::Field(_) | Sel::Image(_) | Sel::Text(_) | Sel::Shape(_) => {
                if self.selection_handles().is_empty() {
                    self.log("W - The selected object has no resize handles on this sheet");
                    return;
                }
                self.tool = Tool::Select;
                self.focus_canvas = true;
                self.log("I - Modify: drag a selection handle on the canvas");
            }
            _ => self.open_props_for_sel(),
        }
    }

    /// Shape styling lives in the existing contextual shape bar, not a second editor.
    pub(crate) fn open_shape_properties(&mut self) {
        if self.selection_snapshot().shapes.is_empty() {
            self.log("W - Select a shape on the current sheet first");
            return;
        }
        self.tool = Tool::Select;
        self.focus_shape_bar = true;
        self.log("I - Shape properties: edit width, colour, line type and fill in the Shape bar");
    }

    pub(crate) fn open_props_for_sel(&mut self) {
        let Some(sel) = self.selection_snapshot().single() else {
            self.log("I - Properties requires exactly one selected object");
            return;
        };
        let props = match sel {
            Sel::Gate(g) => self.project.gates.get(&g).map(|g| Props::Device(g.device)),
            Sel::Wire(w) => Some(Props::Wire(w)),
            Sel::Text(t) => Some(Props::Text(t)),
            Sel::Field(f) => Some(Props::Field(f)),
            Sel::Image(i) => Some(Props::Image(i)),
            // a shape's look is on the existing contextual shape bar (G78)
            Sel::Shape(_) => {
                self.open_shape_properties();
                return;
            }
            // F2 on a symbol's text edits that text alone (designation, =, +, function, ...)
            Sel::Label(g, slot) => self.project.gates.contains_key(&g).then_some(Props::SymText(g, slot)),
            Sel::FrameAttr(idx) if self.cur_sheet != 0 => Some(Props::FrameAttr(self.cur_sheet, idx)),
            Sel::FrameAttr(_) => None,
        };
        self.props = props;
        if self.props.is_some() {
            self.checkpoint();
        }
    }

    // ───────────── canvas helpers ─────────────

    pub(crate) fn to_screen(&self, rect: Rect, p: [f32; 2]) -> Pos2 {
        rect.min + self.pan + vec2(p[0] * self.zoom, p[1] * self.zoom)
    }
    pub(crate) fn to_mm(&self, rect: Rect, s: Pos2) -> [f32; 2] {
        let v = (s - rect.min - self.pan) / self.zoom;
        [v.x, v.y]
    }

    pub(crate) fn gate_bbox(&self, g: &GateInst) -> Option<([f32; 2], [f32; 2])> {
        self.project.gate_box(g)
    }

    /// A movable symbol text (designation, function …) under `mm` (G2).
    pub(crate) fn hit_label(&self, mm: [f32; 2]) -> Option<(Id, u32)> {
        let pad = (2.0 / self.zoom).max(0.3);
        for g in self.project.gates.values().filter(|g| g.sheet == Some(self.cur_sheet)) {
            for t in render::gate_texts(&self.project, &self.derived, g) {
                let (lo, hi) = t.bbox();
                if t.movable() && mm[0] >= lo[0] - pad && mm[0] <= hi[0] + pad && mm[1] >= lo[1] - pad && mm[1] <= hi[1] + pad {
                    return Some((g.id, t.slot));
                }
            }
        }
        None
    }

    fn hit_layer_item(&self, it: LayerItem, mm: [f32; 2], tol: f32) -> Option<Sel> {
        match it {
            LayerItem::Shape(id) => self.project.shapes.get(&id).filter(|s| crate::shapes::hit(s, mm, tol)).map(|_| Sel::Shape(id)),
            LayerItem::Image(id) => self.project.images.get(&id).filter(|im| mm[0] >= im.x && mm[0] <= im.x + im.w && mm[1] >= im.y && mm[1] <= im.y + im.h).map(|_| Sel::Image(id)),
        }
    }

    /// Arrange the selected shapes and images (U21): in front of or behind the drawing.
    pub(crate) fn arrange_selected(&mut self, how: Arrange) {
        let selection = self.selection_snapshot();
        if !selection.layered_only() {
            self.log("W - Display Order requires a selection of shapes and/or images only");
            return;
        }
        let items: Vec<LayerItem> = selection.images.into_iter().map(LayerItem::Image).chain(selection.shapes.into_iter().map(LayerItem::Shape)).collect();
        self.checkpoint();
        if !self.project.arrange(self.cur_sheet, &items, how) {
            self.cancel_checkpoint();
            return;
        }
        let front = items.iter().filter(|it| self.project.layer_order(self.cur_sheet).iter().any(|(l, x)| x == *it && l.front)).count();
        self.log(format!("I - {} object(s) arranged: {front} in front of the drawing, {} behind it", items.len(), items.len() - front));
    }

    pub(crate) fn hit(&self, mm: [f32; 2]) -> Option<Sel> {
        let tol = (4.0 / self.zoom).max(0.6);
        // shapes and images in front of the drawing come first, the topmost first (U21)
        let stack = self.project.layer_order(self.cur_sheet);
        if let Some(s) = stack.iter().rev().filter(|(l, _)| l.front).find_map(|(_, it)| self.hit_layer_item(*it, mm, tol)) {
            return Some(s);
        }
        // a symbol's designation is its own object: a click on it picks only the text (G2)
        if let Some((g, slot)) = self.hit_label(mm) {
            return Some(Sel::Label(g, slot));
        }
        for g in self.project.gates.values().filter(|g| g.sheet == Some(self.cur_sheet)) {
            if let Some((lo, hi)) = self.gate_bbox(g) {
                if mm[0] >= lo[0] - 1.0 && mm[0] <= hi[0] + 1.0 && mm[1] >= lo[1] - 1.0 && mm[1] <= hi[1] + 1.0 {
                    return Some(Sel::Gate(g.id));
                }
            }
        }
        for w in self.project.wires.values().filter(|w| w.sheet == self.cur_sheet) {
            let (Some(a), Some(b)) = (self.project.nodes.get(&w.a), self.project.nodes.get(&w.b)) else { continue };
            if seg_distance(mm, [a.x, a.y], [b.x, b.y]) < tol {
                return Some(Sel::Wire(w.id));
            }
        }
        for t in self.project.texts.values().filter(|t| t.sheet == self.cur_sheet) {
            // a field's name text with nothing to show is not there to pick
            if t.field.is_some() && crate::render::free_text_string(&self.project, t).is_empty() {
                continue;
            }
            let (lo, hi) = crate::input::text_box(&self.project, t);
            if mm[0] >= lo[0] && mm[0] <= hi[0] && mm[1] >= lo[1] - 0.3 && mm[1] <= hi[1] + 0.3 {
                return Some(Sel::Text(t.id));
            }
        }
        // a field is picked on its outline
        for f in self.project.fields.values().filter(|f| f.sheet == self.cur_sheet) {
            let (lo, hi) = (f.lo, f.hi);
            let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]], lo];
            if corners.windows(2).any(|w| seg_distance(mm, w[0], w[1]) < tol) {
                return Some(Sel::Field(f.id));
            }
        }
        // shapes (on their line, or inside a filled one) and images behind the drawing, the
        // topmost first
        if let Some(s) = stack.iter().rev().filter(|(l, _)| !l.front).find_map(|(_, it)| self.hit_layer_item(*it, mm, tol)) {
            return Some(s);
        }
        if let Some(sheet) = self.project.sheet(self.cur_sheet) {
            let pad = (2.0 / self.zoom).max(0.4);
            for (idx, h) in render::frame_attr_hits(&self.project, sheet).iter().enumerate() {
                if mm[0] >= h.lo[0] - pad && mm[0] <= h.hi[0] + pad && mm[1] >= h.lo[1] - pad && mm[1] <= h.hi[1] + pad {
                    return Some(Sel::FrameAttr(idx));
                }
            }
        }
        None
    }

    /// Snap to a nearby pin or wire node within `settings.snap_mm` (scaled to screen), else to the grid (G20).
    pub(crate) fn snap_point(&self, mm: [f32; 2]) -> [f32; 2] {
        let snap_r = self.project.settings.snap_mm.max(0.25);
        let r = (6.0 / self.zoom).max(snap_r);
        let mut best: Option<([f32; 2], f32)> = None;
        for pp in self.derived.pins.iter().filter(|p| p.sheet == self.cur_sheet) {
            let d = dist2(pp.pos, mm).sqrt();
            if d < r && best.map(|b| d < b.1).unwrap_or(true) {
                best = Some((pp.pos, d));
            }
        }
        for n in self.project.nodes.values().filter(|n| n.sheet == self.cur_sheet) {
            let d = dist2([n.x, n.y], mm).sqrt();
            if d < r && best.map(|b| d < b.1).unwrap_or(true) {
                best = Some(([n.x, n.y], d));
            }
        }
        if let Some((p, _)) = best {
            return p;
        }
        let g = self.project.settings.grid_mm;
        [snap(mm[0], g), snap(mm[1], g)]
    }

    pub(crate) fn is_connection_target(&self, p: [f32; 2]) -> bool {
        self.derived.pins.iter().any(|pp| pp.sheet == self.cur_sheet && dist2(pp.pos, p) < 0.01)
            || self.project.node_at(self.cur_sheet, p).is_some()
            || self.project.wires.values().filter(|w| w.sheet == self.cur_sheet).any(|w| {
                let (Some(a), Some(b)) = (self.project.nodes.get(&w.a), self.project.nodes.get(&w.b)) else { return false };
                point_on_segment(p, [a.x, a.y], [b.x, b.y], 0.05)
            })
    }

    pub(crate) fn gate_pin_positions(&self, g: &GateInst) -> Vec<(u32, [f32; 2])> {
        let Some((_, gd, sym)) = self.project.gate_def(g) else { return vec![] };
        gd.map
            .iter()
            .filter_map(|(n, _)| sym.node(*n).map(|sn| (*n, xform([sn.x, sn.y], g.rot, [g.x, g.y]))))
            .collect()
    }

    pub(crate) fn attached_nodes(&self, gid: Id) -> Vec<(Id, u32)> {
        let Some(g) = self.project.gates.get(&gid) else { return vec![] };
        let Some(sheet) = g.sheet else { return vec![] };
        self.gate_pin_positions(g).into_iter().filter_map(|(no, p)| self.project.node_at(sheet, p).map(|n| (n, no))).collect()
    }

    /// After an edit that started with `checkpoint()`: connect the given symbols into any
    /// wires their pins landed on, then undo the edit if it made wires overlap or put two
    /// connection points on one spot. Returns whether the edit was kept.
    pub(crate) fn settle_symbols(&mut self, gates: &[Id], what: &str) -> bool {
        for g in gates {
            self.project.insert_into_wires(*g);
        }
        let sheets: std::collections::BTreeSet<Id> = gates.iter().filter_map(|g| self.project.gates.get(g).and_then(|g| g.sheet)).collect();
        let Some(before) = self.undo.last() else { return true };
        let worse = sheets.iter().any(|s| self.project.conflicts(*s) > before.conflicts(*s));
        if worse {
            self.project = self.undo.pop().unwrap();
            self.bump_rev();
            self.log(format!("W - {what} refused: connection points or wires would overlap"));
            return false;
        }
        true
    }

    /// Same check for wire edits on one sheet.
    pub(crate) fn settle_wires(&mut self, sheet: Id, what: &str) -> bool {
        let Some(before) = self.undo.last() else { return true };
        if self.project.conflicts(sheet) > before.conflicts(sheet) {
            self.project = self.undo.pop().unwrap();
            self.bump_rev();
            self.log(format!("W - {what} refused: it would lie on top of another wire"));
            return false;
        }
        true
    }

    pub(crate) fn rotate_selected(&mut self) {
        self.reorient_selected(rot_next);
    }

    /// PowerPoint-style alignment & distribution of selected devices on the current sheet.
    pub(crate) fn align_selected(&mut self, mode: crate::model::AlignMode) {
        let selection = self.selection_snapshot();
        // the symbols in the selection; wires, texts and fields picked up with them stay put
        let gates = selection.gates;
        let min_count = mode.min_selection();
        if gates.len() < min_count {
            self.log(format!("I - Select at least {min_count} devices to {}", mode.label()));
            return;
        }
        self.checkpoint();
        let grid = self.project.settings.grid_mm;
        let moved = self.project.align_gates(self.cur_sheet, &gates, mode, grid);
        if moved > 0 {
            self.project.touch();
            self.refresh();
            self.log(format!("I - {}: moved {moved} device(s)", mode.label()));
        } else {
            self.cancel_checkpoint();
            self.log(format!("I - {}: selected devices are already aligned", mode.label()));
        }
    }

    /// Rotate or mirror every selected gate; attached wires follow orthogonally.
    /// Mixed selections are refused rather than silently ignoring their other objects (G79).
    pub(crate) fn reorient_selected(&mut self, f: fn(u8) -> u8) {
        self.reorient_selected_with(f);
    }

    pub(crate) fn reorient_selected_with(&mut self, f: impl Fn(u8) -> u8) {
        let selection = self.selection_snapshot();
        if !selection.gates_only() {
            self.log("W - Rotate / Mirror requires a selection of symbols only");
            return;
        }
        let gates = selection.gates;
        let attachments: Vec<(Id, Vec<(Id, u32)>)> = gates.iter().map(|gid| (*gid, self.attached_nodes(*gid))).collect();
        self.checkpoint();
        let mut moved = vec![];
        for (gid, att) in attachments {
            if let Some(g) = self.project.gates.get(&gid) {
                let look = f(self.project.gate_look(g));
                self.project.orient_gate(gid, look);
            }
            let Some(g) = self.project.gates.get(&gid).cloned() else { continue };
            let pos = self.gate_pin_positions(&g);
            for (nid, no) in att {
                if let Some(p) = pos.iter().find(|x| x.0 == no) {
                    if let Some(n) = self.project.nodes.get_mut(&nid) {
                        moved.push((nid, [n.x, n.y]));
                        n.x = p.1[0];
                        n.y = p.1[1];
                    }
                }
            }
        }
        let grid = self.project.settings.grid_mm;
        self.project.orthogonalize(&moved, grid);
        let kept = self.settle_symbols(&gates, "Rotating/mirroring");
        if kept && self.undo.last().is_some_and(|before| before == &self.project) {
            self.cancel_checkpoint();
            return;
        }
        if kept {
            self.project.touch();
        }
        // A refused edit restores the snapshot with a fresh revision; a kept edit needs its
        // derived pins and potentials recomputed just like every other project edit.
        self.refresh();
    }

    /// Draw a placed symbol `scale` times its size. Its pins move with the scale, so the wires
    /// attached to them follow (orthogonally), as when the symbol is turned.
    pub(crate) fn rescale_gate(&mut self, gid: Id, scale: f32) {
        if !(scale > 0.0) || !self.project.gates.contains_key(&gid) {
            return;
        }
        let att = self.attached_nodes(gid);
        if let Some(g) = self.project.gates.get_mut(&gid) {
            g.scale = scale;
        }
        let Some(g) = self.project.gates.get(&gid).cloned() else { return };
        let pos = self.gate_pin_positions(&g);
        let mut moved = vec![];
        for (nid, no) in att {
            if let Some(p) = pos.iter().find(|x| x.0 == no) {
                if let Some(n) = self.project.nodes.get_mut(&nid) {
                    moved.push((nid, [n.x, n.y]));
                    n.x = p.1[0];
                    n.y = p.1[1];
                }
            }
        }
        let grid = self.project.settings.grid_mm;
        self.project.orthogonalize(&moved, grid);
        self.settle_symbols(&[gid], "Scaling");
    }

    pub(crate) fn delete_selected(&mut self) {
        let selection = self.selection_snapshot();
        if selection.is_empty() {
            return;
        }
        if !selection.frame_attrs.is_empty() {
            // Refuse the whole mixed selection before taking an undo snapshot: cover/title-block
            // attributes are edited, not deleted, and must not leave a partial undeletable edit.
            self.log("I - Cover/title-block attributes cannot be deleted; press F2 to edit or clear the value");
            return;
        }
        let reconnect = self.project.settings.reconnect_after_delete;
        self.checkpoint();
        let mut closed = 0;

        for (gid, slot) in &selection.labels {
            if let Some(gate) = self.project.gates.get_mut(gid) {
                gate.hidden.insert(*slot);
            }
        }
        for sid in &selection.shapes {
            self.project.shapes.remove(sid);
        }
        for tid in &selection.texts {
            // a field's +LOC, =HLA or name text alone: the field leaves that text out until
            // Field Properties shows it again
            if let Some((fid, part)) = self.project.texts.get(tid).and_then(|t| t.field.map(|f| (f, t.field_part))) {
                if !selection.fields.contains(&fid) {
                    if let Some(f) = self.project.fields.get_mut(&fid) {
                        f.hide_texts |= part.bit();
                    }
                }
            }
            self.project.texts.remove(tid);
        }
        for fid in &selection.fields {
            self.project.fields.remove(fid);
        }
        for iid in &selection.images {
            self.project.images.remove(iid);
        }

        // A connection is deleted whole: all its segments from pin to pin, with duplicate
        // segments removed when several selected wires belong to the same connection.
        let mut whole = std::collections::BTreeSet::new();
        for wid in &selection.wires {
            whole.extend(crate::engine::connection_of_wire(&self.project, *wid));
        }
        for wid in whole {
            self.project.delete_wire(wid);
        }

        // Symbols leave the sheet; their devices stay in the project unless deleting the last
        // signal reference removes that reference device itself (Delete Forced is separate).
        let mut kept = 0;
        for gid in &selection.gates {
            if self.project.gates.contains_key(gid) {
                let (c, removed) = self.project.delete_symbol(*gid, reconnect);
                closed += c;
                kept += usize::from(!removed);
            }
        }
        if kept > 0 {
            self.log(format!("I - {kept} symbol(s) removed from the sheet; their devices stay in the project (Delete Forced or Purge Unused Objects removes devices)"));
        }
        if !selection.labels.is_empty() {
            self.log("I - Selected symbol text hidden (Device Properties ▸ Show hidden texts brings it back)");
        }

        if self.undo.last().is_some_and(|before| before == &self.project) {
            self.cancel_checkpoint();
            return;
        }
        self.project.touch();
        self.clear_selection();
        self.log_reconnect(closed);
    }

    pub(crate) fn log_reconnect(&mut self, closed: usize) {
        if closed > 0 {
            self.log(format!("I - {closed} connection(s) closed where the symbol was (Reconnect after deleting symbols)"));
        }
    }

    /// Symbol tab drag & drop: place a symbol on its own, as a graphical device with
    /// connection points but no article (kept out of the parts list; designation hidden).
    pub(crate) fn start_place_symbol(&mut self, symbol: &str) {
        let Some(sym) = self.lib.symbol(symbol).or_else(|| self.project.library.symbol(symbol)).cloned() else { return };
        let comp = symbolic_component(&sym);
        let name = comp.name.clone();
        if self.project.library.symbol(&sym.name).is_none() {
            std::sync::Arc::make_mut(&mut self.project.library).symbols.push(sym);
        }
        if self.project.library.component(&name, 1).is_none() {
            std::sync::Arc::make_mut(&mut self.project.library).components.push(comp);
        }
        self.start_place_comp(&name, 1);
    }

    pub(crate) fn start_place_comp(&mut self, name: &str, version: u32) {
        if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).map(|s| s.doc_type != DocType::Schematic || s.report.is_some()).unwrap_or(true) {
            self.log("W - Open a schematic sheet first before placing components");
            return;
        }
        self.tool = Tool::PlaceComp { name: name.to_string(), version, rot: 0 };
        self.dnd = true;
        self.focus_canvas = true;
    }

    pub(crate) fn place_next_unplaced(&mut self) {
        if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).map(|s| s.doc_type != DocType::Schematic || s.report.is_some()).unwrap_or(true) {
            self.log("W - Open a schematic sheet first before placing symbols");
            return;
        }
        let dev = match self.selection_snapshot().single() {
            Some(Sel::Gate(g)) => self.project.gates.get(&g).map(|g| g.device),
            _ => None,
        };
        if let Some(dev) = dev {
            if let Some(g) = self.project.device_gates(dev).into_iter().find(|g| g.sheet.is_none()) {
                self.tool = Tool::PlaceGate { gate: g.id, rot: 0 };
                return;
            }
            self.log("I - All symbols of this device are placed");
        } else {
            self.log("I - Select a placed symbol of a device first");
        }
    }

    /// Open the shared properties dialog for the selected sheets (prefilled from the first one).
    /// The sheet the user is pointing at: the one sheet picked in the Sheets tree, else the
    /// active sheet.
    pub(crate) fn picked_sheet(&self) -> Id {
        match self.sheet_sel.iter().next() {
            Some(&id) if self.sheet_sel.len() == 1 && self.project.sheet(id).is_some() => id,
            _ => self.cur_sheet,
        }
    }

    /// Sheet Properties follows the sheet clicked on: while it is open, picking another sheet in
    /// the tree (or activating one) keeps the edits so far (as Apply) and shows that sheet.
    pub(crate) fn sheet_props_follow_pick(&mut self) {
        let Some(Props::Sheet(sid)) = self.props else {
            self.props_sheet_seen = None;
            return;
        };
        let pick = self.picked_sheet();
        if let Some(prev) = self.props_sheet_seen {
            if prev != pick && pick != sid && self.project.sheet(pick).is_some() {
                // edits not yet applied stay with their sheet: OK / Apply (or Cancel) first
                let dirty = self.props_draft.as_ref().map(|d| Some(d.rev) != self.props_base.as_ref().map(|b| b.1.rev)).unwrap_or(false);
                if dirty {
                    self.log("I - Sheet Properties: press OK, Apply or Cancel before picking another sheet");
                } else {
                    self.props = Some(Props::Sheet(pick));
                }
            }
        }
        self.props_sheet_seen = Some(pick);
    }

    pub(crate) fn open_multi_sheet_props(&mut self) {
        self.sheet_sel.retain(|id| self.project.sheet(*id).is_some());
        if self.sheet_sel.is_empty() && self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some() {
            self.sheet_sel.insert(self.cur_sheet);
        }
        if self.sheet_sel.is_empty() {
            return;
        }
        let sel: Vec<Sheet> = self.project.sheets.iter().filter(|s| self.sheet_sel.contains(&s.id)).cloned().collect();
        // a value all selected sheets share is shown; one that differs is left blank
        let common = |f: &dyn Fn(&Sheet) -> String| -> (bool, String) {
            let v = sel.first().map(f).unwrap_or_default();
            (false, if sel.iter().all(|s| f(s) == v) { v } else { String::new() })
        };
        let covers: Vec<bool> = sel.iter().map(|s| s.doc_type == DocType::Cover).collect();
        self.sheet_draft = SheetDraft {
            title: common(&|s| s.title.clone()),
            cover: (false, covers.first().copied().unwrap_or(false)),
            hla: common(&|s| s.hla.clone()),
            loc: common(&|s| s.loc.clone()),
            issue: common(&|s| s.issue.clone()),
            date: common(&|s| s.date.clone()),
            drawn_by: common(&|s| s.drawn_by.clone()),
            cover_mixed: covers.iter().any(|c| *c != covers[0]),
            mixed: {
                let fs: [&dyn Fn(&Sheet) -> String; 6] = [&|s| s.title.clone(), &|s| s.hla.clone(), &|s| s.loc.clone(), &|s| s.issue.clone(), &|s| s.date.clone(), &|s| s.drawn_by.clone()];
                fs.map(|f| sel.iter().any(|s| f(s) != sel.first().map(f).unwrap_or_default()))
            },
        };
        self.checkpoint();
        self.props = Some(Props::Sheets);
    }

    /// OK / Apply in Sheet Properties: a new = / + of a sheet takes its devices along
    /// (`set_sheet_area`); for several sheets the typed fields go to every one of them.
    pub(crate) fn sheet_area_follow(&mut self, pr: Props) {
        match pr {
            Props::Sheet(id) => {
                // U23: a new sheet code: the sheet joins that group (next number, behind its last sheet)
                let old_code = self.props_base.as_ref().and_then(|(_, b)| b.sheet(id)).map(|s| s.document.trim().to_string());
                let new_code = self.project.sheet(id).map(|s| s.document.trim().to_string());
                if let (Some(o), Some(n)) = (old_code, new_code) {
                    if o != n && !n.is_empty() {
                        let was = self.project.sheet(id).map(|s| s.name.clone()).unwrap_or_default();
                        if let Some(name) = self.project.join_sheet_group(id, &n) {
                            self.log(format!("I - Sheet {was} is now {name} in sheet group {n}"));
                        }
                    }
                }
                let old = self.props_base.as_ref().and_then(|(_, b)| b.sheet(id)).map(|s| (s.hla.clone(), s.loc.clone()));
                let new = self.project.sheet(id).map(|s| (s.hla.clone(), s.loc.clone()));
                if let (Some(old), Some(new)) = (old, new) {
                    if old != new {
                        if let Some(s) = self.project.sheets.iter_mut().find(|s| s.id == id) {
                            s.hla = old.0;
                            s.loc = old.1;
                        }
                        let n = self.project.set_sheet_area(id, &new.0, &new.1);
                        self.log(format!("I - Sheet now ={} +{}; {n} device(s) on it moved along", new.0, new.1));
                    }
                }
            }
            Props::Sheets => {
                let d = self.sheet_draft.clone();
                let ids: Vec<Id> = self.project.sheets.iter().filter(|s| self.sheet_sel.contains(&s.id)).map(|s| s.id).collect();
                let mut moved = 0;
                for id in &ids {
                    let Some(s) = self.project.sheet(*id).cloned() else { continue };
                    let h = if d.hla.0 { d.hla.1.clone() } else { s.hla.clone() };
                    let l = if d.loc.0 { d.loc.1.clone() } else { s.loc.clone() };
                    moved += self.project.set_sheet_area(*id, &h, &l);
                    if let Some(s) = self.project.sheets.iter_mut().find(|s| s.id == *id) {
                        if d.title.0 {
                            s.title = d.title.1.clone();
                        }
                        if d.issue.0 {
                            s.issue = d.issue.1.clone();
                        }
                        if d.date.0 {
                            s.date = d.date.1.clone();
                        }
                        if d.drawn_by.0 {
                            s.drawn_by = d.drawn_by.1.clone();
                        }
                        if d.cover.0 {
                            s.doc_type = if d.cover.1 { DocType::Cover } else { DocType::Schematic };
                        }
                    }
                }
                self.project.touch();
                self.log(format!("I - Properties applied to {} sheets; {moved} device(s) moved along", ids.len()));
            }
            _ => {}
        }
    }

    /// The cross-reference drawn at `mm` on the open sheet, if any.
    pub(crate) fn ref_link_at(&mut self, mm: [f32; 2]) -> Option<String> {
        let (sheet, rev) = (self.cur_sheet, self.project.rev);
        if self.ref_links.as_ref().map(|c| (c.0, c.1) != (sheet, rev)).unwrap_or(true) {
            let links = crate::render::sheet_ref_links(&self.project, &self.derived, sheet);
            self.ref_links = Some((sheet, rev, links));
        }
        let links = &self.ref_links.as_ref()?.2;
        links.iter().find(|(lo, hi, _)| mm[0] >= lo[0] && mm[0] <= hi[0] && mm[1] >= lo[1] && mm[1] <= hi[1]).map(|l| l.2.clone())
    }

    /// Go to the place a cross-reference names ("/2.D2").
    pub(crate) fn follow_ref(&mut self, text: &str) {
        let Some((i, at)) = crate::render::reference_target(&self.project, text) else { return };
        let Some(id) = self.project.sheets.get(i).map(|s| s.id) else { return };
        self.goto_sheet(id);
        // the middle of the named zone
        let sf = self.project.sheet_frame(id);
        let (cols, rows) = (sf.col_bounds(), sf.row_bounds());
        let cx = cols.iter().position(|x| (*x - at[0]).abs() < 1e-3).and_then(|c| cols.get(c + 1)).map(|x1| (at[0] + x1) / 2.0).unwrap_or(at[0]);
        let cy = rows.iter().position(|y| (*y - at[1]).abs() < 1e-3).and_then(|r| rows.get(r + 1)).map(|y1| (at[1] + y1) / 2.0).unwrap_or(at[1]);
        self.center_on = Some([cx, cy]);
        self.log(format!("I - Followed reference {text}"));
    }

    pub(crate) fn goto_sheet(&mut self, id: Id) {
        if id == 0 || self.project.sheet(id).is_none() {
            return;
        }
        if !self.open_sheets.contains(&id) {
            self.open_sheets.push(id);
        }
        if self.cur_sheet != id {
            let was_empty = self.cur_sheet == 0;
            self.cur_sheet = id;
            self.clear_selection();
            if was_empty {
                self.need_fit = true;
            }
            if let Tool::Wire(_) = self.tool {
                self.tool = Tool::Wire(vec![]);
            }
        }
    }

    pub(crate) fn step_sheet(&mut self, delta: i32) {
        if self.project.sheets.is_empty() {
            return;
        }
        if self.cur_sheet == 0 {
            let idx = if delta >= 0 { 0 } else { self.project.sheets.len() - 1 };
            let id = self.project.sheets[idx].id;
            self.goto_sheet(id);
            return;
        }
        let i = self.project.sheet_index(self.cur_sheet) as i32 + delta;
        if i >= 0 && (i as usize) < self.project.sheets.len() {
            let id = self.project.sheets[i as usize].id;
            self.goto_sheet(id);
        }
    }

    pub(crate) fn zoom_by(&mut self, f: f32) {
        self.zoom = (self.zoom * f).clamp(0.4, 60.0);
    }


    // ───────────── canvas ─────────────

    pub(crate) fn sheet_tab_bar(&mut self, ui: &mut egui::Ui) {
        if self.open_sheets.is_empty() {
            return;
        }
        let pal = self.palette();
        let mut goto = None;
        let mut close = None;
        let mut close_others = None;
        let last_sheet_key = egui::Id::unique("sheet_tab_bar_last_active");
        let last_sheet: Id = ui.data(|d| d.get_temp(last_sheet_key)).unwrap_or(0);
        let sheet_changed = last_sheet != self.cur_sheet;
        if sheet_changed {
            ui.data_mut(|d| d.insert_temp(last_sheet_key, self.cur_sheet));
        }

        let bar_h = 26.0;
        egui::Frame::new()
            .fill(pal.bar)
            .stroke(Stroke::new(1.0, pal.seam))
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                let row_w = ui.available_width().max(40.0);
                ui.allocate_ui_with_layout(vec2(row_w, bar_h), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.set_max_height(bar_h);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);

                    // Right-aligned sheet format metadata and stale-reports indicator
                    if let Some(s) = self.project.sheet(self.cur_sheet) {
                        let sf = self.project.sheet_frame(s.id);
                        let sz = sf.size();
                        ui.label(egui::RichText::new(format!("{} · {:.0}×{:.0} mm", sf.name, sz[0], sz[1])).monospace().small().color(pal.muted));
                    }
                    if !self.stale_reports.is_empty() {
                        let n = self.stale_reports.len();
                        if ui
                            .add(egui::Button::new(egui::RichText::new(format!("↻ {n} Report Stale")).small().color(pal.warn)).fill(pal.warn_soft).stroke(Stroke::new(1.0, pal.warn)))
                            .on_hover_text("Tools ▸ Regenerate Reports")
                            .clicked()
                        {
                            self.regenerate_reports(false);
                        }
                    }

                    // Subtle vertical divider between scrollable tabs and right metadata
                    let (div_r, _) = ui.allocate_exact_size(vec2(5.0, bar_h - 6.0), Sense::hover());
                    ui.painter().line_segment([pos2(div_r.center().x, div_r.min.y), pos2(div_r.center().x, div_r.max.y)], Stroke::new(1.0, pal.seam));

                    // Left: single-row horizontally scrollable sheet tabs
                    let tabs_w = ui.available_width().max(40.0);
                    let tabs: Vec<(Id, String, String)> = self
                        .open_sheets
                        .iter()
                        .filter_map(|id| self.project.sheet(*id).map(|s| (*id, s.name.clone(), s.title.clone())))
                        .collect();
                    ui.allocate_ui_with_layout(vec2(tabs_w, bar_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_max_width(tabs_w);
                        ui.set_max_height(bar_h);
                        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
                        egui::ScrollArea::horizontal()
                            .id_salt("sheet_tabs_scroll")
                            .auto_shrink([false, true])
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    for (id, name, title) in tabs {
                                        let active = id == self.cur_sheet;
                                        let bg = if active { pal.panel } else { pal.bar };
                                        let stroke = Stroke::new(1.0, if active { pal.border_hi } else { Color32::TRANSPARENT });
                                        let frame_resp = egui::Frame::new()
                                            .fill(bg)
                                            .stroke(stroke)
                                            .corner_radius(egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 })
                                            .inner_margin(egui::Margin::symmetric(8, 3))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                                    ui.spacing_mut().item_spacing.x = 4.0;
                                                    let label_txt = if title.is_empty() { format!("Sheet {name}") } else { format!("{name} · {title}") };
                                                    let r = ui
                                                        .add(
                                                            egui::Label::new(
                                                                egui::RichText::new(label_txt)
                                                                    .strong()
                                                                    .color(if active { pal.text } else { pal.muted }),
                                                            )
                                                            .extend()
                                                            .sense(Sense::click()),
                                                        )
                                                        .on_hover_text(format!("Sheet {name} – {title} (middle-click or × to close)"));
                                                    if r.clicked() {
                                                        goto = Some(id);
                                                    }
                                                    if r.middle_clicked() {
                                                        close = Some(id);
                                                    }
                                                    r.context_menu(|ui| {
                                                        if crate::menus::item(ui, "Close", "Ctrl+F4", true) {
                                                            close = Some(id);
                                                        }
                                                        if crate::menus::item(ui, "Close Other Sheets", "", self.open_sheets.len() > 1) {
                                                            close_others = Some(id);
                                                        }
                                                    });
                                                    if ui.add(egui::Button::new(egui::RichText::new("×").small().color(pal.muted)).frame(false)).on_hover_text("Close sheet").clicked() {
                                                        close = Some(id);
                                                    }
                                                });
                                            });
                                        if active {
                                            let rr = frame_resp.response.rect;
                                            ui.painter().line_segment([pos2(rr.min.x + 1.0, rr.min.y + 1.0), pos2(rr.max.x - 1.0, rr.min.y + 1.0)], Stroke::new(2.0, pal.accent));
                                            if sheet_changed {
                                                frame_resp.response.scroll_to_me(None);
                                            }
                                        }
                                    }
                                });
                            });
                    });
                });
            });
        if let Some(id) = goto {
            self.goto_sheet(id);
        }
        if let Some(id) = close_others {
            self.close_other_sheets(id);
        }
        if let Some(id) = close {
            self.close_sheet(id);
        }
    }

    pub(crate) fn canvas(&mut self, ui: &mut egui::Ui) {
        self.sheet_tab_bar(ui);
        let pal = self.palette();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        self.canvas_rect = resp.rect;
        let rect = resp.rect;
        // U7: working on the sheet takes keyboard focus away from any toolbar widget
        if resp.clicked_by(egui::PointerButton::Primary) || resp.drag_started() || resp.secondary_clicked() {
            if let Some(f) = ui.memory(|m| m.focused()) {
                if f != resp.id {
                    ui.memory_mut(|m| m.surrender_focus(f));
                }
            }
        }
        if self.focus_canvas {
            resp.request_focus();
            self.focus_canvas = false;
        }
        painter.rect_filled(rect, 0.0, pal.stage);
        if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).is_none() {
            self.mouse_mm = None;
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "No sheet open — double-click a sheet in the Sheets tree to open it",
                FontId::proportional(14.0),
                pal.muted,
            );
            return;
        }
        let sf = self.project.sheet_frame(self.cur_sheet);
        if self.need_fit && rect.width() > 50.0 {
            self.zoom = ((rect.width() - 24.0) / sf.size()[0]).min((rect.height() - 16.0) / sf.size()[1]);
            self.pan = vec2((rect.width() - sf.size()[0] * self.zoom) / 2.0, (rect.height() - sf.size()[1] * self.zoom) / 2.0);
            self.need_fit = false;
        }
        if let Some((lo, hi)) = self.zoom_req.take() {
            let w = (hi[0] - lo[0]).abs().max(4.0);
            let h = (hi[1] - lo[1]).abs().max(4.0);
            self.zoom = (rect.width() / w).min(rect.height() / h).clamp(0.4, 60.0);
            let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            self.pan = rect.size() / 2.0 - vec2(c[0] * self.zoom, c[1] * self.zoom);
        }
        if let Some(at) = self.center_on.take() {
            self.zoom = self.zoom.max(5.0);
            self.pan = rect.size() / 2.0 - vec2(at[0] * self.zoom, at[1] * self.zoom);
        }
        if let Some(hp) = resp.hover_pos() {
            // G9: plain wheel scrolls arrive as scroll delta; Ctrl+wheel (and pinch) arrive as
            // egui's zoom gesture instead, so both zoom about the pointer.
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            if scroll != 0.0 || pinch != 1.0 {
                let before = self.to_mm(rect, hp);
                self.zoom = (self.zoom * (scroll * 0.0018).exp() * pinch).clamp(0.4, 60.0);
                self.pan = hp - rect.min - vec2(before[0] * self.zoom, before[1] * self.zoom);
            }
        }
        // U13: a double-click of the mouse wheel zooms to extents (the whole sheet)
        if resp.double_clicked_by(egui::PointerButton::Middle) {
            self.need_fit = true;
        }
        // right drag pans; middle drag frames a zoom window (reference mouse behaviour)
        if resp.dragged_by(egui::PointerButton::Secondary) {
            self.pan += resp.drag_delta();
        }
        let mid_id = ui.make_persistent_id("ohm_mid_zoom");
        if resp.drag_started_by(egui::PointerButton::Middle) {
            if let Some(p) = resp.interact_pointer_pos() {
                let a = self.to_mm(rect, p);
                ui.data_mut(|d| d.insert_temp(mid_id, a));
            }
        }
        let mid_start: Option<[f32; 2]> = ui.data(|d| d.get_temp(mid_id));
        if resp.drag_stopped() {
            if let (Some(a), Some(p)) = (mid_start, resp.interact_pointer_pos()) {
                let b = self.to_mm(rect, p);
                if (a[0] - b[0]).abs() > 2.0 && (a[1] - b[1]).abs() > 2.0 {
                    self.zoom_req = Some((a, b));
                }
            }
            ui.data_mut(|d| d.remove::<[f32; 2]>(mid_id));
        }
        // also while something is dragged in from a tree (then the sheet is not "hovered")
        let latest = ui.input(|i| i.pointer.latest_pos()).filter(|p| rect.contains(*p) && ui.ctx().layer_id_at(*p).map(|l| l.order == egui::Order::Background).unwrap_or(true));
        self.mouse_mm = resp.hover_pos().or(if self.dnd { latest } else { None }).map(|p| self.to_mm(rect, p));
        self.canvas_input(&resp, rect);
        self.refresh();

        let sf = self.project.sheet_frame(self.cur_sheet);
        let paper = Rect::from_min_max(self.to_screen(rect, [0.0, 0.0]), self.to_screen(rect, sf.size()));
        painter.rect_filled(paper.translate(vec2(4.0, 4.0)), 0.0, self.paper_mode.shadow(pal.is_dark));
        painter.rect_filled(paper, 0.0, self.paper_mode.bg());
        // the paper edge, also where a frame's own border runs on it (A3 / cover)
        painter.rect_stroke(paper, 0.0, Stroke::new(1.0, self.paper_mode.edge()), StrokeKind::Inside);
        if self.show_grid && self.zoom > 3.0 {
            let g = self.project.settings.grid_mm;
            let step = if self.zoom * g < 8.0 { g * 4.0 } else { g };
            let grid_col = self.paper_mode.grid();
            let mut x = (sf.frame_lo()[0] / step).ceil() * step;
            while x < sf.frame_hi()[0] {
                let mut y = (sf.frame_lo()[1] / step).ceil() * step;
                while y < sf.title_y() {
                    let sp = self.to_screen(rect, [x, y]);
                    if rect.contains(sp) {
                        painter.rect_filled(Rect::from_center_size(sp, vec2(1.0, 1.0)), 0.0, grid_col);
                    }
                    y += step;
                }
                x += step;
            }
        }
        let clip = painter.with_clip_rect(rect);
        let origin = self.to_screen(rect, [0.0, 0.0]);
        let mut pen = EguiPen { painter: clip.clone(), origin, z: self.zoom, open_ends: self.mark_open_ends };
        crate::theme::with_paper(self.paper_mode, || {
            render::draw_sheet(&self.project, &self.derived, self.cur_sheet, &mut pen);
        });

        for k in self.hi_nets.iter().copied() {
            for w in self.project.wires.values().filter(|w| w.sheet == self.cur_sheet) {
                if self.derived.pot_of_node.get(&w.a) == Some(&k) {
                    let (Some(a), Some(b)) = (self.project.nodes.get(&w.a), self.project.nodes.get(&w.b)) else { continue };
                    pen.line([a.x, a.y], [b.x, b.y], 0.7, NET_HI);
                }
            }
        }
        match self.sel {
            Some(Sel::Gate(g)) => {
                if let Some(gi) = self.project.gates.get(&g).cloned() {
                    if gi.sheet == Some(self.cur_sheet) {
                        if let Some((_, _, sym)) = self.project.gate_def(&gi) {
                            render::draw_symbol_graphics(&sym, gi.rot, [gi.x, gi.y], &mut pen, SEL);
                        }
                        if let Some((lo, hi)) = self.gate_bbox(&gi) {
                            let r = Rect::from_min_max(self.to_screen(rect, [lo[0] - 1.0, lo[1] - 1.0]), self.to_screen(rect, [hi[0] + 1.0, hi[1] + 1.0]));
                            clip.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgb(230, 110, 0)), StrokeKind::Middle);
                        }
                    }
                }
            }
            Some(Sel::Wire(w)) => {
                // the whole connection shows selected; the clicked segment a little bolder
                for cw in crate::engine::connection_of_wire(&self.project, w) {
                    if let Some((a, b)) = self.project.wires.get(&cw).and_then(|wr| Some((self.project.nodes.get(&wr.a)?, self.project.nodes.get(&wr.b)?))) {
                        pen.line([a.x, a.y], [b.x, b.y], if cw == w { 0.6 } else { 0.45 }, SEL);
                    }
                }
            }
            Some(Sel::Text(t)) => {
                if let Some(tx) = self.project.texts.get(&t) {
                    let (lo, hi) = crate::input::text_box(&self.project, tx);
                    pen.rect(lo, hi, 0.2, SEL, None);
                }
            }
            Some(Sel::Label(g, slot)) => {
                if let Some(gi) = self.project.gates.get(&g) {
                    if let Some(t) = render::gate_texts(&self.project, &self.derived, gi).into_iter().find(|t| t.slot == slot) {
                        let (lo, hi) = t.bbox();
                        pen.rect([lo[0] - 0.4, lo[1] - 0.2], [hi[0] + 0.4, hi[1] + 0.2], 0.2, SEL, None);
                    }
                }
            }
            Some(Sel::FrameAttr(idx)) => {
                if let Some(sheet) = self.project.sheet(self.cur_sheet) {
                    if let Some(h) = render::frame_attr_hits(&self.project, sheet).get(idx) {
                        pen.rect(h.lo, h.hi, 0.25, SEL, None);
                    }
                }
            }
            Some(Sel::Field(f)) => {
                if let Some(fd) = self.project.fields.get(&f) {
                    pen.rect(fd.lo, fd.hi, 0.5, SEL, None);
                }
            }
            Some(Sel::Image(im_id)) => {
                if let Some(im) = self.project.images.get(&im_id) {
                    pen.rect([im.x, im.y], [im.x + im.w, im.y + im.h], 0.5, SEL, None);
                }
            }
            Some(Sel::Shape(sid)) => {
                if let Some(sh) = self.project.shapes.get(&sid) {
                    crate::shapes::draw(sh, &mut pen, Some(SEL));
                }
            }
            None => {}
        }
        // resize handles of a single selected field, image or text
        let hs = 3.0 / self.zoom.max(0.01);
        for (_, q) in self.selection_handles() {
            pen.rect([q[0] - hs, q[1] - hs], [q[0] + hs, q[1] + hs], 0.1, SEL, Some([255, 255, 255]));
        }
        self.draw_tool_preview(&mut pen, &clip, rect);
        self.draw_overlays(&mut pen, &clip, rect, mid_start);
        drop(pen);
        // F2: the text typed over where it stands
        self.inline_edit_ui(ui.ctx(), rect);
        self.stale_report_mark(ui, rect);
    }

    /// A report sheet whose list no longer matches the project: a mark over the drawing
    /// (screen only, never printed) with a button that regenerates the reports.
    fn stale_report_mark(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let Some(kind) = self.project.sheet(self.cur_sheet).and_then(|s| s.report) else { return };
        if !self.stale_reports.contains(&kind) {
            return;
        }
        let r = Rect::from_min_size(rect.min + vec2(12.0, 10.0), vec2(470.0, 30.0));
        ui.painter().rect(r, 4.0, Color32::from_rgb(255, 236, 200), Stroke::new(1.0, Color32::from_rgb(214, 120, 0)), StrokeKind::Inside);
        ui.painter().text(
            r.left_center() + vec2(10.0, 0.0),
            egui::Align2::LEFT_CENTER,
            format!("⚠ {} is out of date", kind.title()),
            FontId::proportional(13.0),
            Color32::from_rgb(150, 60, 0),
        );
        let b = Rect::from_min_size(r.right_top() + vec2(-168.0, 4.0), vec2(160.0, 22.0));
        if ui.put(b, egui::Button::new("Regenerate Reports")).on_hover_text("Bring every out-of-date list up to date (Tools ▸ Regenerate Reports)").clicked() {
            self.regenerate_reports(false);
        }
    }

}

// ───────────── screen pen ─────────────

pub(crate) struct EguiPen {
    pub painter: egui::Painter,
    pub origin: Pos2,
    pub z: f32,
    pub open_ends: bool,
}

pub(crate) fn c32(c: Rgb) -> Color32 {
    crate::theme::map_paper_rgb(c, crate::theme::active_paper())
}

/// Is the closed outline convex (every turn the same way)?
fn is_convex(v: &[Pos2]) -> bool {
    let n = v.len();
    if n < 4 {
        return true;
    }
    let mut sign = 0.0f32;
    for i in 0..n {
        let (a, b, c) = (v[i], v[(i + 1) % n], v[(i + 2) % n]);
        let z = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        if z.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = z.signum();
        } else if z.signum() != sign {
            return false;
        }
    }
    true
}

/// A filled outline of any shape (nonzero winding, as the PDF's `B`), as one horizontal span
/// per screen pixel row.
fn scanline_fill(v: &[Pos2], col: Color32) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    let (y0, y1) = v.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
    if v.len() < 3 || !(y1 > y0) || y1 - y0 > 8000.0 {
        return mesh;
    }
    let n = v.len();
    let mut xs: Vec<(f32, i32)> = vec![];
    let mut y = y0.floor();
    while y < y1 {
        let yc = y + 0.5;
        xs.clear();
        for i in 0..n {
            let (a, b) = (v[i], v[(i + 1) % n]);
            if (a.y <= yc) != (b.y <= yc) {
                let t = (yc - a.y) / (b.y - a.y);
                xs.push((a.x + t * (b.x - a.x), if b.y > a.y { 1 } else { -1 }));
            }
        }
        xs.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut wind = 0;
        for k in 0..xs.len() {
            let was = wind;
            wind += xs[k].1;
            if was == 0 && wind != 0 {
                if let Some(end) = xs[k + 1..].iter().scan(wind, |w, e| { *w += e.1; Some((*w, e.0)) }).find(|(w, _)| *w == 0).map(|(_, x)| x) {
                    mesh.add_colored_rect(Rect::from_min_max(pos2(xs[k].0, y), pos2(end, y + 1.0)), col);
                }
            }
        }
        y += 1.0;
    }
    mesh
}

fn canvas_stroke_width(width_mm: f32, zoom: f32) -> f32 {
    // at least one screen pixel: thinner lines are drawn faded (alpha), so a fit-to-view
    // sheet of fine pens looks washed out
    (width_mm * zoom).clamp(1.0, 6.0)
}

fn canvas_text_size(height_mm: f32, zoom: f32, em_scale: f32) -> f32 {
    // Do not cull small but valid E3 labels at fit-to-view zoom. Keep them at a 1-point
    // minimum instead of discarding everything below the old 3.2-point cutoff.
    (height_mm * zoom * em_scale).max(1.0)
}

impl EguiPen {
    fn p(&self, q: [f32; 2]) -> Pos2 {
        self.origin + vec2(q[0] * self.z, q[1] * self.z)
    }
    fn w(&self, w: f32) -> f32 {
        canvas_stroke_width(w, self.z)
    }
}

impl Pen for EguiPen {
    fn line(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb) {
        self.painter.line_segment([self.p(a), self.p(b)], Stroke::new(self.w(w), c32(c)));
    }
    fn rect(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb, fill: Option<Rgb>) {
        let r = Rect::from_two_pos(self.p(a), self.p(b));
        if let Some(f) = fill {
            self.painter.rect_filled(r, 0.0, c32(f));
        }
        if w > 0.0 {
            self.painter.rect_stroke(r, 0.0, Stroke::new(self.w(w), c32(c)), StrokeKind::Middle);
        }
    }
    fn circle(&mut self, c: [f32; 2], r: f32, w: f32, col: Rgb, fill: Option<Rgb>) {
        let rr = (r * self.z).max(1.0);
        if let Some(f) = fill {
            self.painter.circle_filled(self.p(c), rr, c32(f));
        }
        self.painter.circle_stroke(self.p(c), rr, Stroke::new(self.w(w), c32(col)));
    }
    fn poly(&mut self, pts: &[[f32; 2]], closed: bool, w: f32, c: Rgb, fill: Option<Rgb>) {
        // repeated corners (an outline closed by repeating its first point) give egui's
        // anti-aliasing a zero-length edge, whose normal shoots spikes across the sheet
        let mut v: Vec<Pos2> = Vec::with_capacity(pts.len());
        for q in pts {
            let p = self.p(*q);
            if v.last().map(|l: &Pos2| l.distance(p) > 0.01).unwrap_or(true) {
                v.push(p);
            }
        }
        if (closed || fill.is_some()) && v.len() > 2 && v[0].distance(v[v.len() - 1]) <= 0.01 {
            v.pop();
        }
        if v.len() < 2 {
            return;
        }
        if let Some(f) = fill {
            // no anti-aliasing fringe: egui's feathering pushes the corners of thin, sharp
            // shapes (logos made of slivers) far out across the sheet
            let mesh = if is_convex(&v) {
                let mut m = egui::Mesh::default();
                for q in &v {
                    m.colored_vertex(*q, c32(f));
                }
                for i in 1..v.len() as u32 - 1 {
                    m.add_triangle(0, i, i + 1);
                }
                m
            } else {
                scanline_fill(&v, c32(f))
            };
            self.painter.add(Shape::mesh(mesh));
        }
        // each edge on its own: a joined outline mitres sharp corners into long spikes
        let stroke = Stroke::new(self.w(w), c32(c));
        let n = v.len();
        let edges = if closed || fill.is_some() { n } else { n - 1 };
        for i in 0..edges {
            self.painter.line_segment([v[i], v[(i + 1) % n]], stroke);
        }
    }
    fn text(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, mono: bool) {
        self.text_face(p, h, s, align, vertical, c, if mono { TextFont::Mono } else { TextFont::Sans }, false, false);
    }
    fn text_styled(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, st: &TextStyle) {
        if !crate::fonts::ready() {
            if vertical {
                // headless: the plain rotated text (egui's layout jobs do not rotate)
                return self.text(p, h, s, align, true, c, st.font == TextFont::Mono);
            }
            return self.text_styled_fallback(p, h, s, align, c, st);
        }
        self.text_face(p, h, s, align, vertical, c, st.font, st.bold, st.italic);
        if st.underline && !s.is_empty() {
            let w = crate::render::styled_text_width(s, h, st);
            crate::render::underline(self, p, h, w, align, vertical, c);
        }
    }
    fn text_bold(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb) {
        if crate::fonts::ready() {
            return self.text_face(p, h, s, align, vertical, c, TextFont::Sans, true, false);
        }
        // headless: the text twice, a stroke's width apart
        let d = (h * 0.06).max(0.7 / self.z.max(1e-3));
        self.text(p, h, s, align, vertical, c, false);
        let q = if vertical { [p[0], p[1] - d] } else { [p[0] + d, p[1]] };
        self.text(q, h, s, align, vertical, c, false);
    }
    fn screen(&self) -> bool {
        self.open_ends
    }
    fn image(&mut self, a: [f32; 2], b: [f32; 2], img: &EmbeddedImage) {
        let r = Rect::from_two_pos(self.p(a), self.p(b));
        if !draw_cached_image(&self.painter, r, img) {
            self.painter.rect_stroke(r, 0.0, Stroke::new(1.0, c32(render::FRAME_INK)), StrokeKind::Middle);
        }
    }
}

static HIGH_RES_IMAGES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub(crate) fn high_res_images() -> bool {
    HIGH_RES_IMAGES.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn set_high_res_images(on: bool) {
    HIGH_RES_IMAGES.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Box-average RGBA downsample so Low-Res mode stays smooth and lightweight on constrained devices.
pub(crate) fn downsample_rgba(width: u32, height: u32, rgba: &[u8], max_dim: u32) -> (u32, u32, Vec<u8>) {
    if width == 0 || height == 0 || max_dim == 0 || (width <= max_dim && height <= max_dim) {
        return (width, height, rgba.to_vec());
    }
    let (nw, nh) = if width >= height {
        (max_dim, ((height as u64 * max_dim as u64) / width as u64).max(1) as u32)
    } else {
        (((width as u64 * max_dim as u64) / height as u64).max(1) as u32, max_dim)
    };
    let mut out = vec![0u8; (nw as usize) * (nh as usize) * 4];
    for dy in 0..nh {
        let y0 = (dy as u64 * height as u64 / nh as u64) as u32;
        let y1 = (((dy + 1) as u64 * height as u64 / nh as u64) as u32).max(y0 + 1).min(height);
        for dx in 0..nw {
            let x0 = (dx as u64 * width as u64 / nw as u64) as u32;
            let x1 = (((dx + 1) as u64 * width as u64 / nw as u64) as u32).max(x0 + 1).min(width);
            let (mut r_pre, mut g_pre, mut b_pre, mut a_sum, mut cnt) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for y in y0..y1 {
                let row = (y as usize) * (width as usize) * 4;
                for x in x0..x1 {
                    let i = row + (x as usize) * 4;
                    let a = rgba[i + 3] as u64;
                    r_pre += rgba[i] as u64 * a;
                    g_pre += rgba[i + 1] as u64 * a;
                    b_pre += rgba[i + 2] as u64 * a;
                    a_sum += a;
                    cnt += 1;
                }
            }
            let di = ((dy as usize) * (nw as usize) + (dx as usize)) * 4;
            if a_sum > 0 && cnt > 0 {
                out[di] = (r_pre / a_sum).min(255) as u8;
                out[di + 1] = (g_pre / a_sum).min(255) as u8;
                out[di + 2] = (b_pre / a_sum).min(255) as u8;
                out[di + 3] = (a_sum / cnt).min(255) as u8;
            }
        }
    }
    (nw, nh, out)
}

/// Paint an `EmbeddedImage` as a single linear-filtered GPU quad, caching the uploaded texture
/// in egui's context memory so hex decoding and upload happen only once per image/quality mode.
pub(crate) fn draw_cached_image(painter: &egui::Painter, rect: Rect, img: &EmbeddedImage) -> bool {
    if img.width == 0 || img.height == 0 {
        return false;
    }
    let high_res = high_res_images();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    // the image's own content hash: no pass over its pixels every frame
    std::hash::Hash::hash(&(img.width, img.height, high_res, img.content_hash()), &mut h);
    let key = std::hash::Hasher::finish(&h);
    let id = egui::Id::NULL.with(("ohm_img_tex", key));
    let ctx = painter.ctx();
    let tex = if let Some(existing) = ctx.data_mut(|d| d.get_temp::<egui::TextureHandle>(id)) {
        existing
    } else {
        let Some(rgba) = img.to_rgba() else { return false };
        let (w, h, pixels) = if high_res {
            (img.width, img.height, rgba)
        } else {
            downsample_rgba(img.width, img.height, &rgba, 256)
        };
        let color_img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels);
        let uploaded = ctx.load_texture(format!("ohm_img_{key:x}"), color_img, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, uploaded.clone()));
        uploaded
    };
    painter.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    true
}

impl EguiPen {
    /// Text in a drawing font face; the em is 1.25 × the text height, as in the PDF.
    #[allow(clippy::too_many_arguments)]
    fn text_face(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, font: TextFont, bold: bool, italic: bool) {
        let size = canvas_text_size(h, self.z, if crate::fonts::ready() { 1.25 } else { 1.3 });
        if s.is_empty() {
            return;
        }
        let fam = crate::fonts::family(font, bold, italic);
        let galley = self.painter.layout_no_wrap(s.to_string(), FontId::new(size, fam), c32(c));
        let tw = render::text_width();
        let at = self.p(p);
        if (tw - 1.0).abs() > 1e-3 {
            return self.text_galley_scaled(&galley, at, tw, align, vertical, c32(c));
        }
        let gs = galley.size();
        if vertical {
            let dx = match align {
                Align::Left => 0.0,
                Align::Center => gs.x / 2.0,
                Align::Right => gs.x,
            };
            let pos = pos2(at.x - gs.y / 2.0, at.y + dx);
            self.painter.add(egui::epaint::TextShape::new(pos, galley, c32(c)).with_angle(-std::f32::consts::FRAC_PI_2));
        } else {
            let x = match align {
                Align::Left => at.x,
                Align::Center => at.x - gs.x / 2.0,
                Align::Right => at.x - gs.x,
            };
            self.painter.galley(pos2(x, at.y - gs.y / 2.0), galley, c32(c));
        }
    }
    /// A laid-out text drawn with its letters `tw` times as wide (E³'s narrowed and widened
    /// texts): the glyph mesh stretched along the line.
    fn text_galley_scaled(&mut self, galley: &egui::Galley, at: Pos2, tw: f32, align: Align, vertical: bool, col: Color32) {
        let gs = galley.size();
        let w = gs.x * tw;
        let off = match align {
            Align::Left => 0.0,
            Align::Center => w / 2.0,
            Align::Right => w,
        };
        // a galley's mesh has texel UVs: the tessellator divides them by the font atlas size,
        // so a mesh drawn directly must do the same (or it samples outside the atlas: no text)
        let [tw_px, th_px] = self.painter.ctx().fonts(|f| f.font_image_size());
        let uvn = vec2(1.0 / tw_px.max(1) as f32, 1.0 / th_px.max(1) as f32);
        let mut mesh = egui::Mesh::default();
        for row in &galley.rows {
            let mut m = row.visuals.mesh.clone();
            for v in &mut m.vertices {
                v.uv = pos2(v.uv.x * uvn.x, v.uv.y * uvn.y);
                let (u, y) = ((v.pos.x + row.pos.x) * tw, v.pos.y + row.pos.y);
                v.pos = if vertical {
                    // reading upwards: along the line is up the screen
                    pos2(at.x - gs.y / 2.0 + y, at.y + off - u)
                } else {
                    pos2(at.x - off + u, at.y - gs.y / 2.0 + y)
                };
                if v.color == Color32::PLACEHOLDER {
                    v.color = col;
                }
            }
            mesh.append(m);
        }
        self.painter.add(Shape::mesh(mesh));
    }
    fn text_styled_fallback(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, c: Rgb, st: &TextStyle) {
        let size = canvas_text_size(h, self.z, 1.3);
        if s.is_empty() {
            return;
        }
        let fam = if st.font == TextFont::Mono { FontFamily::Monospace } else { FontFamily::Proportional };
        let mut job = egui::text::LayoutJob::default();
        job.append(
            s,
            0.0,
            egui::TextFormat {
                font_id: FontId::new(size, fam),
                color: c32(c),
                italics: st.italic,
                underline: if st.underline { Stroke::new((size * 0.07).max(1.0), c32(c)) } else { Stroke::NONE },
                ..Default::default()
            },
        );
        let galley = self.painter.layout_job(job);
        let gs = galley.size();
        let at = self.p(p);
        let x = match align {
            Align::Left => at.x,
            Align::Center => at.x - gs.x / 2.0,
            Align::Right => at.x - gs.x,
        };
        let pos = pos2(x, at.y - gs.y / 2.0);
        if st.bold {
            let d = (size * 0.05).max(0.7);
            self.painter.galley(pos + vec2(d, 0.0), galley.clone(), c32(c));
        }
        self.painter.galley(pos, galley, c32(c));
    }
}

/// The version shown in Messages: the release version the desktop release workflow builds
/// with (`OHMLINE_VERSION`), else the Cargo.toml version.
pub(crate) fn version() -> &'static str {
    option_env!("OHMLINE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

pub(crate) fn natural(s: &str) -> (String, u64, String) {
    // one natural order everywhere; "X1" and "X01" stay two keys (trees use it as a map key)
    crate::reports::natural_key(s)
}

/// Reports regenerated on demand.
impl App {
    /// Tools ▸ Regenerate Reports: bring the out-of-date lists (all with `all`) up to date.
    pub(crate) fn regenerate_reports(&mut self, all: bool) {
        self.refresh();
        self.ensure_stale();
        let kinds = if all { vec![] } else { self.stale_reports.clone() };
        if !all && kinds.is_empty() {
            self.log("I - All reports are up to date");
            return;
        }
        self.checkpoint();
        let done = crate::reports::regenerate_reports(&mut self.project, &kinds);
        self.ensure_sheet();
        self.refresh();
        let names: Vec<&str> = done.iter().map(|k| k.title()).collect();
        self.log(format!("I - Reports regenerated: {}", names.join(", ")));
    }
}

/// Recovery copies of unsaved work (see `autosave`).
impl App {
    /// The copy left by the last run was checked: offer it, or start keeping copies.
    pub(crate) fn found_autosave(&mut self, snap: Option<crate::autosave::Snapshot>) {
        self.autosave_rev = Some(None);
        if let Some(s) = snap {
            self.recover = Some(s);
        }
    }

    /// Called once a frame: copy a changed, unsaved project every `EVERY_SECS`; remove the
    /// copy once the project is saved.
    pub(crate) fn autosave_tick(&mut self, ctx: &egui::Context) {
        if self.shot.is_some() || cfg!(test) {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.autosave_rev.is_none() {
            self.found_autosave(crate::autosave::load());
        }
        // not before the last run's copy was answered for: it must not be overwritten
        let Some(kept) = self.autosave_rev else { return };
        if self.recover.is_some() {
            return;
        }
        let now = ctx.input(|i| i.time);
        if self.dirty() || self.unconfirmed_rev == Some(self.project.rev) {
            if kept != Some(self.project.rev) && (kept.is_none() || now - self.autosave_at >= crate::autosave::EVERY_SECS) {
                if let Ok(text) = serde_json::to_string(&self.project) {
                    crate::autosave::put(&crate::autosave::Snapshot {
                        name: self.project.name.clone(),
                        path: self.path.as_ref().map(|p| p.display().to_string()),
                        saved: crate::autosave::now(),
                        text,
                        slot: None,
                    });
                    self.autosave_rev = Some(Some(self.project.rev));
                    self.autosave_at = now;
                }
            }
            // check again when the half minute is up, even if nothing else repaints
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(crate::autosave::EVERY_SECS));
        } else if kept.is_some() {
            crate::autosave::clear();
            self.autosave_rev = Some(None);
        }
    }

    /// "Recover unsaved work?" shown on start when the last run left a copy.
    pub(crate) fn recover_dialog(&mut self, ctx: &egui::Context) {
        let Some(snap) = self.recover.clone() else { return };
        let mut choice = None;
        let mut open = true;
        crate::dialog::Dialog::new("Recover Unsaved Work").open(&mut open).show(ctx, |ui| {
            ui.set_max_width(440.0);
            ui.label(format!(
                "Ohmline closed before project '{}' was saved. A recovery copy was kept {}.",
                snap.name,
                crate::autosave::age(snap.saved, crate::autosave::now())
            ));
            if let Some(p) = &snap.path {
                ui.label(format!("File: {p}"));
            }
            ui.add_space(4.0);
            ui.label("Restore opens the copy with its changes unsaved; Discard deletes it.");
            ui.add_space(6.0);
            choice = crate::dialog::buttons(ui, &[("Restore", true), ("Discard", true)]);
        });
        match choice {
            Some(0) => {
                self.recover = None;
                let path = snap.path.clone().map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("{}.ohm", snap.name)));
                if self.load_project_text(path, Ok(snap.text.clone())) {
                    // the web build cannot write to the original file again without a picker
                    #[cfg(target_arch = "wasm32")]
                    {
                        self.path = None;
                        crate::web::project_forget();
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if snap.path.is_none() {
                        self.path = None;
                    }
                    self.saved_rev = u64::MAX;
                    self.log("I - Unsaved work restored from the recovery copy: save it to keep it");
                    // this window keeps its own copy of it from now on
                    crate::autosave::discard(&snap);
                } else {
                    crate::autosave::discard(&snap);
                }
            }
            Some(1) => {
                self.recover = None;
                crate::autosave::discard(&snap);
                self.log("I - Recovery copy discarded");
            }
            // × or Esc: neither restored nor deleted; the copy stays until this session's
            // own unsaved work replaces it
            _ if !open => {
                self.recover = None;
                self.log("I - Recovery copy left in place; unsaved changes made from now on replace it");
            }
            _ => {}
        }
    }
}

/// Web build: results of the browser's asynchronous file requests, and the question on load.
#[cfg(target_arch = "wasm32")]
impl App {
    pub(crate) fn poll_web(&mut self, ctx: &egui::Context) {
        use crate::web::Incoming;
        crate::web::theme_color(self.palette().accent);
        for m in crate::web::drain() {
            match m {
                Incoming::LibLoaded { name, text } => match serde_json::from_str::<Library>(&text) {
                    Ok(mut l) => {
                        l.ensure_builtin_frames();
                        let added = seed::add_missing_symbols(&mut l);
                        if added > 0 {
                            self.log(format!("I - {added} built-in symbol(s) added to the symbol list (saved with the library)"));
                        }
                        seed::add_missing_macros(&mut l);
                        seed::add_missing_frames(&mut l);
                        let added = seed::add_missing_components(&mut l);
                        if added > 0 {
                            self.log(format!("I - {added} built-in component(s) added to the database (saved with the library)"));
                        }
                        self.log(format!(
                            "I - Component database {name} linked from this PC: {} components, {} symbols",
                            l.components.len(),
                            l.symbols.len()
                        ));
                        self.lib = l;
                        self.lib_path = PathBuf::from(name);
                        self.lib_prompt = None;
                        self.lib_unsaved = false;
                        crate::web::lib_accept(true);
                    }
                    Err(e) => {
                        crate::web::lib_accept(false);
                        self.log(format!("E - {name} is not an Ohmline library: {e}; the linked library is unchanged"));
                    }
                },
                Incoming::LibNeedsReconnect { name } => self.lib_prompt = Some(LibPrompt::Reconnect(name)),
                Incoming::LibNone => self.lib_prompt = Some(LibPrompt::Link),
                Incoming::LibSaveAborted => {
                    if self.lib_unsaved {
                        self.log("W - Library not saved: its changes are kept in memory only (File ▸ Component Database ▸ Save Library)".to_string());
                    }
                }
                Incoming::LibSaved { name } => {
                    self.lib_path = PathBuf::from(&name);
                    self.lib_prompt = None;
                    self.lib_unsaved = false;
                    self.log(format!("I - Library saved to {name} on this PC"));
                }
                Incoming::ProjectOpened { name, text } => {
                    let ok = self.load_project_text(PathBuf::from(name), Ok(text));
                    crate::web::project_accept(ok);
                }
                Incoming::ProjectSaved { name, rev } if name.starts_with(crate::web::DOWNLOADED) => {
                    let name = &name[crate::web::DOWNLOADED.len()..];
                    self.log(format!("I - Project downloaded as {name}: the browser does not confirm the file was kept, so the recovery copy stays until the project is saved again"));
                    self.saved_rev = rev;
                    self.unconfirmed_rev = Some(rev);
                    // the copy is brought up to the downloaded state at once
                    self.autosave_at = f64::NEG_INFINITY;
                    if let Some(act) = self.after_save.take() {
                        if !self.dirty() {
                            self.run_file_cmd(act, ctx);
                        }
                    }
                }
                Incoming::ProjectSaved { name, rev } => {
                    self.unconfirmed_rev = None;
                    self.log(format!("I - Project saved to {name}"));
                    self.path = Some(PathBuf::from(name));
                    self.saved_rev = rev;
                    if let Some(act) = self.after_save.take() {
                        if !self.dirty() {
                            self.run_file_cmd(act, ctx);
                        }
                    }
                }
                Incoming::ProjectSaveAborted => self.after_save = None,
                Incoming::Png { target, name, bytes } => match target {
                    crate::web::PngTarget::Sheet => self.place_image(std::path::Path::new(&name), &bytes),
                    crate::web::PngTarget::Logo(key) => self.set_logo(&key, &name, &bytes),
                    crate::web::PngTarget::FrameImage => {
                        if let Err(e) = self.frame_ed.add_image_bytes(&name, &bytes) {
                            self.frame_ed.status = e.clone();
                            self.log(format!("E - {e}"));
                        }
                    }
                    crate::web::PngTarget::ComponentPicture => {
                        let im = image::load_from_memory(&bytes).map(|i| i.to_rgba8());
                        match (im, self.editor.draft.as_mut()) {
                            (Ok(rgba), Some(d)) => {
                                let (w, h) = rgba.dimensions();
                                d.picture = EmbeddedImage::from_rgba(w, h, rgba.as_raw());
                                d.image_path = name;
                            }
                            (Err(e), _) => self.log(format!("E - Could not decode PNG {name}: {e}")),
                            _ => {}
                        }
                    }
                },
                Incoming::SheetDxf { name, text } => self.place_dxf(&name, &text),
                Incoming::E3s { name, bytes } => self.import_e3s_bytes(&name, &bytes),
                Incoming::Frames { name, text } => self.import_frames_text(&name, &text),
                Incoming::FrameDxf { name, text } => {
                    if let Err(e) = self.frame_ed.add_dxf_str(&name, &text) {
                        self.frame_ed.status = e.clone();
                        self.log(format!("E - {e}"));
                    }
                }
                Incoming::Autosave(json) => self.found_autosave(json.as_deref().and_then(crate::autosave::parse)),
                Incoming::Info(t) => self.log(t),
                Incoming::Error(e) => self.log(format!("E - {e}")),
            }
        }
    }

    /// "Component database" question on load: link a library file on this PC, or allow
    /// access to the remembered one again.
    pub(crate) fn lib_prompt_dialog(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.lib_prompt.clone() else { return };
        let mut open = true;
        let mut answer = None;
        crate::dialog::Dialog::new("Component database").open(&mut open).show(ctx, |ui| {
            ui.add_space(6.0);
            match &prompt {
                LibPrompt::Reconnect(name) => {
                    ui.label(format!("Reconnect the component database '{name}' on this PC?"));
                    ui.label(egui::RichText::new("The browser asks once per visit to allow access to the file.").small());
                    ui.add_space(10.0);
                    answer = crate::dialog::buttons(ui, &[("Reconnect", true), ("Choose Other File...", true), ("Use Built-in", true)]);
                }
                LibPrompt::Link => {
                    ui.label("Link the component database (library.ohmlib) stored on this PC.");
                    ui.label(
                        egui::RichText::new("It stays on your PC; Ohmline remembers the file and links it again on every visit.").small(),
                    );
                    ui.add_space(10.0);
                    answer = crate::dialog::buttons(ui, &[("Open Library File...", true), ("Save Built-in as File...", true), ("Later", true)]);
                }
            }
        });
        match (prompt, answer, open) {
            (LibPrompt::Reconnect(_), Some(0), _) => crate::web::lib_reconnect(),
            (_, Some(0), _) | (LibPrompt::Reconnect(_), Some(1), _) => crate::web::lib_pick(),
            (LibPrompt::Link, Some(1), _) => self.save_library_as(),
            (_, Some(_), _) | (_, None, false) => {}
            _ => return,
        }
        self.lib_prompt = None;
    }

    /// File ▸ Component Database ▸ Save As...: write the library to a new file and link it.
    pub(crate) fn save_library_as(&mut self) {
        self.lib_unsaved = true;
        match serde_json::to_string_pretty(&self.lib) {
            Ok(s) => crate::web::lib_save(s, true),
            Err(e) => self.log(format!("E - Library save failed: {e}")),
        }
    }

    /// File ▸ Component Database ▸ Unlink: forget the file, go back to the built-in library.
    pub(crate) fn unlink_library(&mut self) {
        crate::web::lib_forget();
        self.lib = seed::library();
        self.lib_path = PathBuf::from("library.ohmlib");
        self.log(format!(
            "I - Component database unlinked; built-in library: {} components, {} symbols",
            self.lib.components.len(),
            self.lib.symbols.len()
        ));
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(target_arch = "wasm32")]
        self.poll_web(&ctx);
        if !ctx.text_edit_focused() && !ctx.input(|i| i.pointer.any_down()) {
            self.edit_step = None;
        }
        self.defer_stale = true;
        self.handle_keys(&ctx);
        self.refresh();
        self.autosave_tick(&ctx);
        self.stale_tick(&ctx);
        let sheet_part = self
            .project
            .sheet(self.cur_sheet)
            .map(|s| {
                let mut t = String::new();
                if !s.hla.is_empty() {
                    t += &format!("{}{}\\", self.project.settings.sep_hla, s.hla);
                }
                if !s.loc.is_empty() {
                    t += &format!("{}{}\\", self.project.settings.sep_loc, s.loc);
                }
                format!(" - [Sheet {}{}]", t, s.name)
            })
            .unwrap_or_default();
        let title = format!(
            "{}{}{} - Ohmline{}",
            self.project.name,
            if self.project.rev != self.saved_rev { "*" } else { "" },
            if self.lib_unsaved { " (library not saved)" } else { "" },
            sheet_part
        );
        #[cfg(target_arch = "wasm32")]
        {
            let st = (title.clone(), self.dirty() || self.lib_unsaved);
            if st != self.web_state {
                crate::web::set_state(&st.0, st.1);
                self.web_state = st;
            }
            self.lib_prompt_dialog(&ctx);
        }
        self.recover_dialog(&ctx);
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }

        let pal = self.palette();
        let bar_frame = egui::Frame::new()
            .fill(pal.bar)
            .stroke(Stroke::new(1.0, pal.seam))
            .inner_margin(egui::Margin::symmetric(6, 2));
        let cmd_frame = egui::Frame::new()
            .fill(pal.panel)
            .stroke(Stroke::new(1.0, pal.seam))
            .inner_margin(egui::Margin::symmetric(6, 3));
        let opt_frame = egui::Frame::new()
            .fill(pal.sub)
            .stroke(Stroke::new(1.0, pal.seam))
            .inner_margin(egui::Margin::symmetric(8, 3));
        let dock_frame = egui::Frame::new()
            .fill(pal.panel)
            .stroke(Stroke::new(1.0, pal.seam))
            .inner_margin(egui::Margin::symmetric(4, 4));

        egui::Panel::top("menu").frame(bar_frame).show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("command_bar").frame(cmd_frame).show(ui, |ui| self.command_bar(ui));
        egui::Panel::top("options_bar").frame(opt_frame).show(ui, |ui| self.context_options_bar(ui));
        if self.show_status {
            egui::Panel::bottom("status").frame(bar_frame).exact_size(24.0).show(ui, |ui| self.status_bar(ui));
        }
        // collapsible side panels: × closes one, the strip left at its edge opens it again
        let mut l = self.layout;
        if l.output {
            egui::Panel::bottom("output")
                .frame(dock_frame)
                .resizable(true)
                .default_size(116.0)
                .min_size(72.0)
                .max_size(420.0)
                .show(ui, |ui| self.bottom_area(ui));
        } else {
            egui::Panel::bottom("output_strip").frame(bar_frame).exact_size(20.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if Self::panel_strip(ui, "▴ Verify & Messages", "Show the diagnostics and messages drawer") {
                        l.output = true;
                    }
                });
            });
        }
        if l.tree {
            egui::Panel::left("tree")
                .frame(dock_frame)
                .resizable(true)
                .default_size(320.0)
                .show(ui, |ui| self.left_panel(ui));
        } else {
            egui::Panel::left("tree_strip").frame(bar_frame).exact_size(20.0).show(ui, |ui| {
                if Self::panel_strip(ui, "▸", "Show the project tree") {
                    l.tree = true;
                }
            });
        }
        if l.database {
            egui::Panel::right("database")
                .frame(dock_frame)
                .resizable(true)
                .default_size(340.0)
                .show(ui, |ui| self.right_panel(ui));
        } else {
            egui::Panel::right("database_strip").frame(bar_frame).exact_size(20.0).show(ui, |ui| {
                if Self::panel_strip(ui, "◂", "Show the component database & inspector") {
                    l.database = true;
                }
            });
        }
        match self.pane_close.take() {
            Some(0) => l.tree = false,
            Some(1) => l.database = false,
            Some(2) => l.output = false,
            _ => {}
        }
        if l != self.layout {
            self.focus_saved = None;
            self.set_layout(l);
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.stage)).show(ui, |ui| self.canvas(ui));

        self.dialogs(&ctx);
        self.cmd_palette_dialog(&ctx);
        self.file_guard(&ctx);
        self.renumber_dialog(&ctx);
        self.folder_props_dialog(&ctx);

        // --screenshot: draw ~120 frames, save the window picture, exit
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(shot) = self.shot.as_mut() {
            shot.frame += 1;
            ctx.request_repaint();
            if shot.frame >= 120 && !shot.requested {
                shot.requested = true;
                let path = shot.path.clone();
                let done = shot.done.clone();
                let c2 = ctx.clone();
                ctx.request_screenshot(move |img| {
                    let res = save_png(&path, &img);
                    *done.lock().unwrap() = Some(res);
                    c2.request_repaint();
                });
            }
            let finished = shot.done.lock().unwrap().take();
            if let Some(res) = finished {
                if let Err(e) = res {
                    eprintln!("screenshot failed: {e}");
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

/// The side panels around the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PanelLayout {
    /// project tree (left)
    pub tree: bool,
    /// component database (right)
    pub database: bool,
    /// messages and tables (bottom)
    pub output: bool,
}

impl PanelLayout {
    /// First start: a narrow window keeps the drawing wide by closing the database panel.
    pub(crate) fn for_width(w: f32) -> Self {
        PanelLayout { tree: true, database: !(w > 0.0 && w < 1100.0), output: true }
    }
}

impl App {
    pub(crate) fn set_layout(&mut self, l: PanelLayout) {
        if l != self.layout {
            self.layout = l;
            crate::prefs::store("layout", &l);
        }
    }

    /// Hide every side panel, or bring back the ones that were open.
    pub(crate) fn toggle_focus_drawing(&mut self) {
        match self.focus_saved.take() {
            Some(l) => self.set_layout(l),
            None => {
                self.focus_saved = Some(self.layout);
                self.set_layout(PanelLayout { tree: false, database: false, output: false });
            }
        }
    }

    /// A thin strip at a closed panel's edge with a button that opens it again.
    fn panel_strip(ui: &mut egui::Ui, glyph: &str, tip: &str) -> bool {
        ui.add_space(4.0);
        ui.add(egui::Button::new(egui::RichText::new(glyph).size(13.0)).frame(false)).on_hover_text(tip).clicked()
    }

}

/// File ▸ New dialog state (G57): the template picked (built-ins, then library templates)
/// and the frame chosen instead of the template's own.
#[derive(Default)]
pub(crate) struct NewDlg {
    pub pick: usize,
    pub frame: Option<String>,
}

/// File ▸ Save as Template dialog state (G57).
#[derive(Default)]
pub(crate) struct SaveTpl {
    pub name: String,
    pub description: String,
    pub selected_only: bool,
}

/// File commands that replace or close the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileAct {
    New,
    Open,
    /// File ▸ Import ▸ E³ project (G36): a new project from an `.e3s` file
    ImportE3,
    Close,
    Exit,
}

/// Run an importer on a file from outside: a fault inside it (a malformed file the reader did
/// not expect) is reported as an error instead of closing the program with the user's work.
/// (The web build cannot catch it; there the recovery copy is offered on the next start.)
pub(crate) fn guarded<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(e) => {
            let why = e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_else(|| "internal error".into());
            Err(format!("the file could not be read ({why})"))
        }
    }
}

/// A project name made safe for a file name (no path separators or characters Windows refuses).
/// Vector drawing formats a sheet can be exported to (G103, G134).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrawFormat {
    Dxf,
    Svg,
}

pub(crate) fn file_safe(name: &str) -> String {
    let s: String = name.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c }).collect();
    if s.trim().is_empty() { "project".into() } else { s }
}

/// Write `bytes` to `path` without ever leaving a half-written project there (G27): write a
/// temporary file next to it, flush it to disk, then replace the old file in one step. If
/// anything fails, the previous file is untouched.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn write_safely(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let res = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res.map_err(|e| e.to_string())
}

/// `write_safely`, keeping the file it replaces as `<name>.bak` (the shared component
/// library: one bad save must not cost the previous one).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn write_with_backup(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    if path.exists() {
        let mut bak = path.as_os_str().to_owned();
        bak.push(".bak");
        let _ = std::fs::copy(path, PathBuf::from(bak));
    }
    write_safely(path, bytes)
}

#[cfg(not(target_arch = "wasm32"))]
fn save_png(path: &std::path::Path, img: &egui::ColorImage) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
    }
    let [w, h] = img.size;
    let mut buf = Vec::with_capacity(w * h * 4);
    for p in &img.pixels {
        buf.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
    }
    let im = image::RgbaImage::from_raw(w as u32, h as u32, buf).ok_or("bad image size")?;
    im.save(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use crate::model::{Id, ProjectScope};

    #[test]
    fn dialog_title_text_reads_on_every_themes_accent() {
        use crate::theme::UiTheme;
        // the title bar is the accent: its text is what the theme itself puts on the accent
        for t in UiTheme::ALL {
            let p = t.palette();
            assert_eq!(crate::dialog::on_colour(p.accent), p.accent_fg, "{}", t.label());
        }
    }

    #[test]
    fn g81_pdf_and_print_keep_single_sheet_folder_and_selection_scopes() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let placed_sheet = app.project.gates.values().filter_map(|g| g.sheet).find(|id| app.project.sheet(*id).map(|s| s.report.is_none()).unwrap_or(false)).expect("a placed schematic sheet");
        let ids: Vec<Id> = std::iter::once(placed_sheet)
            .chain(app.project.sheets.iter().filter(|s| s.report.is_none() && s.id != placed_sheet).map(|s| s.id))
            .take(2)
            .collect();
        assert_eq!(ids.len(), 2);
        let single = ProjectScope::Sheets(vec![ids[0]]);
        app.sheet_sel = [ids[0]].into_iter().collect();
        app.export_pdf_scoped(single.clone());
        let dialog = app.pdf_dialog.clone().unwrap();
        assert_eq!(dialog.range, 3, "a single invoked sheet must not default to All");
        assert_eq!(dialog.invoked_scope, Some(single.clone()));
        assert!(dialog.invoked_scope.as_ref().unwrap().description(&app.project).contains("Sheet scope:"));
        assert!(!app.print_mode);
        app.sheet_sel = app.project.sheets.iter().map(|s| s.id).collect();
        let resolved = app.pdf_scope_for_range(dialog.range, &dialog.invoked_scope);
        assert_eq!(resolved.sheet_ids(&app.project), vec![ids[0]], "later selection changes do not retarget the dialog");
        assert!(!crate::render::export_pdf_sheets(&app.project, &app.derived, &resolved.sheet_ids(&app.project)).is_empty());

        let folder = ProjectScope::Folder { name: "test-folder".into(), sheets: ids.clone(), devices: vec![] };
        app.print_dialog_scoped(folder.clone());
        let print = app.pdf_dialog.clone().unwrap();
        assert!(app.print_mode);
        assert_eq!(print.range, 3);
        let resolved = app.pdf_scope_for_range(print.range, &print.invoked_scope);
        let expected: Vec<Id> = app.project.sheets.iter().map(|s| s.id).filter(|id| ids.contains(id)).collect();
        assert_eq!(resolved.sheet_ids(&app.project), expected, "folder members retain project order");
        assert_eq!(app.pdf_scope_for_range(0, &print.invoked_scope), ProjectScope::Project, "All remains an explicit override");

        let device = app.project.gates.values().find(|g| g.sheet == Some(ids[0])).unwrap().device;
        let device_scope = ProjectScope::Devices(vec![device]);
        let device_sheets: Vec<Id> = app.project.sheets.iter().map(|s| s.id).filter(|sheet| app.project.device_gates(device).iter().any(|g| g.sheet == Some(*sheet))).collect();
        app.export_pdf_scoped(device_scope.clone());
        let device_dialog = app.pdf_dialog.clone().unwrap();
        assert_eq!(app.pdf_scope_for_range(device_dialog.range, &device_dialog.invoked_scope).sheet_ids(&app.project), device_sheets);

        app.sheet_sel = ids.iter().copied().collect();
        app.export_pdf();
        let selected = app.pdf_dialog.clone().unwrap();
        assert_eq!(selected.range, 2, "a global multi-selection keeps the original Selected default");
        assert!(selected.invoked_scope.is_none());
        assert_eq!(app.pdf_scope_for_range(selected.range, &selected.invoked_scope).sheet_ids(&app.project), expected, "global Selected uses the live tree selection");
        app.sheet_sel.clear();
        assert!(app.pdf_scope_for_range(selected.range, &selected.invoked_scope).sheet_ids(&app.project).is_empty(), "an emptied global Selected scope must not fall back to All");

        app.sheet_sel = ids.iter().copied().collect();
        let invoked_selection = ProjectScope::Sheets(ids.clone());
        app.export_pdf_scoped(invoked_selection.clone());
        let captured = app.pdf_dialog.clone().unwrap();
        assert_eq!(captured.range, 3);
        assert_eq!(captured.invoked_scope, Some(invoked_selection));
        app.sheet_sel.clear();
        assert_eq!(app.pdf_scope_for_range(captured.range, &captured.invoked_scope).sheet_ids(&app.project), expected, "a tree sheet-selection is captured rather than read later");

        app.print_dialog_scoped(ProjectScope::Sheets(vec![]));
        let empty = app.pdf_dialog.clone().unwrap();
        assert!(app.pdf_scope_for_range(empty.range, &empty.invoked_scope).sheet_ids(&app.project).is_empty());
        assert!(app.messages.iter().any(|m| m.contains("Print scope contains no sheets")), "an empty invoked print scope warns instead of widening to All");

        app.sheet_sel = [ids[0]].into_iter().collect();
        app.export_pdf();
        let selected_single = app.pdf_dialog.clone().unwrap();
        assert_eq!(selected_single.range, 0, "a global single-selection keeps the original All default");
        assert!(selected_single.invoked_scope.is_none());
        app.sheet_sel.clear();
        app.export_pdf();
        let all = app.pdf_dialog.clone().unwrap();
        assert_eq!(all.range, 0, "no selection preserves the global All default");
        assert!(all.invoked_scope.is_none());
        let current = app.cur_sheet;
        app.cur_sheet = 0;
        assert!(app.pdf_scope_for_range(1, &all.invoked_scope).sheet_ids(&app.project).is_empty(), "an unavailable Current sheet must not fall back to All");
        app.cur_sheet = current;
    }

    #[test]
    fn the_date_picker_reads_and_keeps_the_fields_format() {
        use crate::datepick::{days_in_month, format_date, is_date_name, parse_date, weekday, DateFmt};
        assert_eq!(parse_date("2026-12-17"), Some((2026, 12, 17, DateFmt::Ymd('-'))));
        assert_eq!(parse_date(" 17/12/2026 "), Some((2026, 12, 17, DateFmt::Dmy('/'))));
        assert_eq!(parse_date("1.3.2027"), Some((2027, 3, 1, DateFmt::Dmy('.'))));
        for bad in ["", "Dec 2026", "2026-13-01", "31/04/2026", "29/02/2027", "17/12/26"] {
            assert_eq!(parse_date(bad), None, "{bad}");
        }
        assert_eq!(parse_date("29/02/2028").map(|d| d.2), Some(29));
        // a picked day is written as the field already writes dates
        assert_eq!(format_date(2027, 1, 5, DateFmt::Dmy('/')), "05/01/2027");
        assert_eq!(format_date(2027, 1, 5, DateFmt::Ymd('-')), "2027-01-05");
        assert_eq!((days_in_month(2026, 2), days_in_month(2028, 2), days_in_month(1900, 2), days_in_month(2000, 2)), (28, 29, 28, 29));
        // Monday = 0: 2026-12-17 is a Thursday, 1970-01-01 a Thursday, 2024-02-29 a Thursday, 2027-01-04 a Monday
        assert_eq!((weekday(2026, 12, 17), weekday(1970, 1, 1), weekday(2024, 2, 29), weekday(2027, 1, 4)), (3, 3, 3, 0));
        // today's date (what an empty field opens at) is one the picker reads
        assert!(parse_date(&crate::model::today()).is_some());
        assert!(is_date_name("Issue Date") && is_date_name("date") && !is_date_name("Drawn by"));
        // a release takes the date the user picked; an empty one is today
        use crate::revision::{ReleaseInput, ReleaseKind};
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let mut input = ReleaseInput { index: "C01".into(), date: "05/01/2027".into(), ..Default::default() };
        p.release_as(ReleaseKind::Project, &input).unwrap();
        assert_eq!(p.last_release().unwrap().date, "05/01/2027");
        input.index = "C02".into();
        input.date.clear();
        p.release_as(ReleaseKind::Project, &input).unwrap();
        assert_eq!(p.last_release().unwrap().date, crate::model::today());
    }

    #[test]
    fn attribute_rows_keep_their_place_while_edited() {
        use crate::model::SheetAttr;
        // sheet: standard order, whether a row holds a value or not, frame ones after
        let empty = crate::dialogs::sheet_attr_rows(&[], &["Panel ref".to_string()]);
        let filled = crate::dialogs::sheet_attr_rows(
            &[SheetAttr { name: "Extra".into(), value: "x".into(), show: false }, SheetAttr { name: "Subject".into(), value: "s".into(), show: false }],
            &["Panel ref".to_string()],
        );
        let names = |v: &[SheetAttr]| v.iter().map(|a| a.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&filled)[..empty.len()], names(&empty)[..]);
        assert_eq!(names(&filled).last().unwrap(), "Extra");
        assert_eq!(names(&empty).last().unwrap(), "Panel ref");
        // device: component attributes first, then added ones in the order added (not by name)
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let mut d = p.devices.values().next().unwrap().clone();
        let comp: std::collections::BTreeMap<String, String> = [("B".to_string(), "1".to_string())].into_iter().collect();
        d.attributes.clear();
        for k in ["Zeta", "Alpha"] {
            d.attributes.insert(k.into(), String::new());
            d.attr_order.push(k.into());
        }
        assert_eq!(crate::devprops::device_attr_keys(&d, &comp), ["B", "Zeta", "Alpha"]);
        // an emptied value keeps its row
        d.attributes.insert("Zeta".into(), String::new());
        assert_eq!(crate::devprops::device_attr_keys(&d, &comp), ["B", "Zeta", "Alpha"]);
    }

    #[test]
    fn new_project_from_a_library_template_on_another_frame() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let daci = crate::model::ProjectTemplate::ALL.iter().position(|t| *t == crate::model::ProjectTemplate::DaciPanel).unwrap();
        app.new_project_pick(daci, None);
        assert!(app.project.sheets.iter().any(|s| s.name == "AB3"));
        assert_eq!(app.project.frame.name, "DACI A3");
        // only the selected sheets go into the template
        app.sheet_sel = app.project.sheets.iter().filter(|s| s.name.starts_with("AB")).map(|s| s.id).collect();
        let t = app.make_template("Notes only", "", true);
        assert_eq!(t.project.sheets.len(), 4);
        app.lib.templates.clear();
        app.lib.save_template(t);
        let other = app.lib.frames.iter().find(|f| f.name != "DACI A3").map(|f| f.name.clone()).expect("a second library frame");
        app.new_project_pick(crate::model::ProjectTemplate::ALL.len(), Some(&other));
        assert_eq!(app.project.sheets.len(), 4);
        assert_eq!(app.project.frame.name, other);
        assert!(app.undo.is_empty() && app.path.is_none());
    }

    #[test]
    fn g117_g132_tree_copy_cut_and_paste_of_sheets_and_devices() {
        use super::{LeftTab, TreePick};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sid = |app: &super::App, n: &str| app.project.sheets.iter().find(|s| s.name == n).unwrap().id;
        let s1 = sid(&app, "1");
        let on = |app: &super::App, s: u64| (app.project.gates.values().filter(|g| g.sheet == Some(s)).count(), app.project.wires.values().filter(|w| w.sheet == s).count(), app.project.texts.values().filter(|t| t.sheet == s).count());
        let src = on(&app, s1);
        assert!(src.0 > 0 && src.1 > 0);
        let n_sheets = app.project.sheets.len();
        let n_devs = app.project.devices.len();
        let undo = app.undo.len();
        // Copy sheet 1 in the Sheets tree, paste with sheet 1 picked
        app.left_tab = LeftTab::Sheet;
        app.tree_pick = Some(TreePick::Sheet(s1));
        app.sheet_sel = [s1].into_iter().collect();
        assert!(app.tree_copy(false));
        assert_eq!(app.project.sheets.len(), n_sheets, "Copy alone changes nothing");
        app.tree_paste();
        assert_eq!(app.project.sheets.len(), n_sheets + 1);
        let i1 = app.project.sheet_index(s1);
        let copy = app.project.sheets[i1 + 1].clone();
        assert_ne!(copy.id, s1);
        assert!(app.project.sheets.iter().filter(|s| s.name == copy.name).count() == 1, "the copy has a name of its own: {}", copy.name);
        assert_eq!(on(&app, copy.id), src, "symbols, connections and texts are copied");
        assert!(app.project.devices.len() > n_devs, "the copied symbols are new devices");
        let devs_src: std::collections::BTreeSet<u64> = app.project.gates.values().filter(|g| g.sheet == Some(s1)).map(|g| g.device).collect();
        assert!(app.project.gates.values().filter(|g| g.sheet == Some(copy.id)).all(|g| !devs_src.contains(&g.device)));
        let refs = |app: &super::App, s: u64| {
            let mut v: Vec<String> = app.project.gates.values().filter(|g| g.sheet == Some(s)).filter_map(|g| app.project.devices.get(&g.device)).filter(|d| app.project.device_comp(d).map(|c| c.kind == crate::model::CompKind::SignalRef).unwrap_or(false)).map(|d| d.name.clone()).collect();
            v.sort();
            v
        };
        assert!(!refs(&app, s1).is_empty());
        assert_eq!(refs(&app, copy.id), refs(&app, s1), "signal references keep their signal names");
        assert_eq!(app.undo.len(), undo + 1, "one undo step");
        app.do_undo();
        assert_eq!((app.project.sheets.len(), app.project.devices.len()), (n_sheets, n_devs));
        // Cut + Paste into an =HLA folder moves the sheet
        app.project.add_struct_node("MOVE", "", "").unwrap();
        app.tree_pick = Some(TreePick::Sheet(s1));
        app.sheet_sel = [s1].into_iter().collect();
        assert!(app.tree_copy(true));
        app.tree_folder = Some((LeftTab::Sheet, "MOVE".into(), None));
        app.tree_paste();
        assert_eq!(app.project.sheet(s1).map(|s| s.hla.as_str()), Some("MOVE"));
        assert_eq!(app.project.sheets.len(), n_sheets);
        assert!(app.tree_clip.is_none(), "a cut is pasted once");
        // Devices tree: Copy pastes an unplaced copy into the picked folder
        app.left_tab = LeftTab::Devices;
        app.tree_folder = None;
        let dev = app.project.gates.values().find(|g| g.sheet.is_some()).map(|g| g.device).unwrap();
        app.tree_pick = Some(TreePick::Device(dev));
        app.dev_sel.clear();
        assert!(app.tree_copy(false));
        app.tree_folder = Some((LeftTab::Devices, "PUMP".into(), Some("CAB".into())));
        let before: std::collections::BTreeSet<u64> = app.project.devices.keys().copied().collect();
        app.tree_paste();
        let new: Vec<u64> = app.project.devices.keys().copied().filter(|k| !before.contains(k)).collect();
        assert_eq!(new.len(), 1);
        let d = &app.project.devices[&new[0]];
        assert_eq!((d.hla.as_str(), d.loc.as_str(), d.component.as_str()), ("PUMP", "CAB", app.project.devices[&dev].component.as_str()));
        assert!(app.project.device_gates(d.id).iter().all(|g| g.sheet.is_none()), "the copy is unplaced");
    }

    #[test]
    fn g93_attribute_text_shows_live_device_sheet_and_project_values() {
        use super::{attr_text_choices, AttrTextDlg, AttrTextOf};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let s = app.project.sheets.iter().find(|s| s.name == "1").unwrap().id;
        app.goto_sheet(s);
        let g = app.project.gates.values().find(|g| g.sheet == Some(s) && app.project.devices.contains_key(&g.device)).unwrap().id;
        let dev = app.project.gates[&g].device;
        app.project.devices.get_mut(&dev).unwrap().attributes.insert("Rated current".into(), "9 A".into());
        app.sel = Some(super::Sel::Gate(g));
        // the dialog starts on the selected symbol's device and offers its attributes
        app.open_attr_text();
        let mut dlg: AttrTextDlg = app.attr_text.take().unwrap();
        assert_eq!(dlg.owner, AttrTextOf::Device(dev));
        let choices = attr_text_choices(&app.project, s, dlg.owner);
        dlg.pick = choices.iter().position(|c| c.0 == "Rated current").expect("device attribute offered");
        dlg.show_name = true;
        let id = app.place_attr_text(&dlg).unwrap();
        assert_eq!(app.sel, Some(super::Sel::Text(id)), "selected to move it");
        let shown = |app: &super::App| crate::render::free_text_string(&app.project, &app.project.texts[&id]);
        assert_eq!(shown(&app), "Rated current=9 A");
        // it follows the attribute, also in the exported drawing
        app.project.devices.get_mut(&dev).unwrap().attributes.insert("Rated current".into(), "12 A".into());
        assert_eq!(shown(&app), "Rated current=12 A");
        app.refresh();
        assert!(crate::drawexport::sheet_svg(&app.project, &app.derived, s).contains("Rated current=12 A"));
        // designation and a device that is gone
        let des = app.project.designation(&app.project.devices[&dev]);
        app.project.texts.get_mut(&id).unwrap().text = "{dev} / {dattr:Missing}".into();
        assert_eq!(shown(&app), format!("{des} / "));
        app.project.texts.get_mut(&id).unwrap().owner = Some(999_999);
        assert_eq!(shown(&app), " / ");
        // sheet and project owners use the title-block placeholders
        let sheet_choices = attr_text_choices(&app.project, s, AttrTextOf::Sheet);
        assert!(sheet_choices.iter().any(|c| c.1 == "{page}"));
        app.project.attributes.insert("Customer".into(), "ACME".into());
        let proj = attr_text_choices(&app.project, s, AttrTextOf::Project);
        let k = proj.iter().position(|c| c.1 == "{attr:Customer}").unwrap();
        app.sel = None;
        let pid = app.place_attr_text(&AttrTextDlg { owner: AttrTextOf::Project, pick: k, show_name: false }).unwrap();
        assert_eq!(crate::render::free_text_string(&app.project, &app.project.texts[&pid]), "ACME");
        assert!(app.project.texts[&pid].owner.is_none());
        // a plain text with no placeholder is unchanged; one undo removes the placed text
        app.do_undo();
        assert!(!app.project.texts.contains_key(&pid));
        // saved and loaded with its owner
        let back: crate::model::Project = serde_json::from_str(&serde_json::to_string(&app.project).unwrap()).unwrap();
        assert_eq!(back.texts[&id].owner, Some(999_999));
    }

    #[test]
    fn sort_terminals_orders_a_strip_without_renaming_unless_asked() {
        use crate::model::StripSort;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let p = &app.project;
        let x1 = p.devices.values().find(|d| p.is_terminal(d) && d.name == "X1").expect("demo strip -X1");
        let (s, h, l) = (x1.name.clone(), x1.hla.clone(), x1.loc.clone());
        let ids = p.strip_terminals(&s, &h, &l);
        assert!(ids.len() >= 3, "need three terminals");
        let no = |p: &crate::model::Project, id: Id| p.devices[&id].pin_names.values().next().cloned().unwrap_or_default();
        // give them numbers out of order and a scrambled strip order
        let names = ["10", "2", "1", "PE"];
        for (i, id) in ids.iter().enumerate() {
            app.project.write_terminal_number(*id, names.get(i).copied().unwrap_or(&format!("{}", 20 + i)));
            app.project.devices.get_mut(id).unwrap().strip_order = Some((ids.len() - i) as u32);
        }
        let numbers_before: Vec<String> = ids.iter().map(|&id| no(&app.project, id)).collect();
        let dlg = |how, renumber| super::SortStripDlg { strip: s.clone(), hla: h.clone(), loc: l.clone(), how, renumber, start: 1 };
        // by number: natural order, numbers kept
        app.apply_sort_strip(&dlg(StripSort::PinName, false));
        let order: Vec<String> = app.project.strip_terminals(&s, &h, &l).iter().map(|&id| no(&app.project, id)).collect();
        let mut want = numbers_before.clone();
        want.sort_by_key(|x| crate::model::terminal_natural_key(x));
        assert_eq!(order, want);
        assert_eq!(order.iter().take(3).cloned().collect::<Vec<_>>(), ["1", "2", "10"], "natural, not text order");
        assert_eq!(ids.iter().map(|&id| no(&app.project, id)).collect::<Vec<_>>(), numbers_before, "numbers untouched");
        // by placement: placed terminals follow sheet, then rows or columns
        for how in [StripSort::Rows, StripSort::Columns] {
            app.apply_sort_strip(&dlg(how, false));
            let p = &app.project;
            let key = |id: Id| {
                let g = p.device_gates(id).into_iter().find(|g| g.sheet.is_some()).map(|g| (p.sheet_index(g.sheet.unwrap()), (g.x * 10.0).round() as i64, (g.y * 10.0).round() as i64));
                g.map(|(sh, x, y)| if how == StripSort::Rows { (sh, y, x) } else { (sh, x, y) }).unwrap_or((usize::MAX, 0, 0))
            };
            let keys: Vec<_> = p.strip_terminals(&s, &h, &l).into_iter().map(key).collect();
            assert!(keys.windows(2).all(|w| w[0] <= w[1]), "{how:?}: {keys:?}");
            assert_eq!(ids.iter().map(|&id| no(p, id)).collect::<Vec<_>>(), numbers_before, "{how:?} keeps numbers");
        }
        // renumber only when asked, then one undo step back
        let before = app.project.clone();
        app.apply_sort_strip(&dlg(StripSort::PinName, true));
        let after: Vec<String> = app.project.strip_terminals(&s, &h, &l).iter().map(|&id| no(&app.project, id)).collect();
        assert_eq!(after, (1..=ids.len()).map(|i| i.to_string()).collect::<Vec<_>>());
        app.do_undo();
        assert_eq!(ids.iter().map(|&id| no(&app.project, id)).collect::<Vec<_>>(), ids.iter().map(|&id| no(&before, id)).collect::<Vec<_>>());
    }

    #[test]
    fn g92_change_signals_on_selected_pins_and_signal_properties_are_one_undo_step_each() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        // nothing selected: a warning, no dialog
        app.open_change_signals();
        assert!(app.sig_pins.is_none());
        let s = app.project.sheets.iter().find(|s| s.name == "1").unwrap().id;
        app.goto_sheet(s);
        let gates: Vec<Id> = app.project.gates.values().filter(|g| g.sheet == Some(s)).map(|g| g.id).collect();
        app.sel = Some(super::Sel::Gate(gates[0]));
        app.extra_sel = gates[1..].to_vec();
        app.open_change_signals();
        let mut dlg = app.sig_pins.take().expect("dialog opens");
        assert!(dlg.rows.len() >= 3);
        // the list fills the first pins in order
        for (r, n) in dlg.rows.iter_mut().zip(crate::engine::expand_signal_list("G92_L1..G92_L3")) {
            r.edit = n;
        }
        let before = app.project.clone();
        assert_eq!(app.apply_change_signals(&dlg), 3);
        app.refresh();
        for (r, n) in dlg.rows.iter().zip(["G92_L1", "G92_L2", "G92_L3"]) {
            assert_eq!(app.project.devices[&r.device].pin_signals.get(&r.pin).map(String::as_str), Some(n));
            assert!(app.derived.potentials.iter().any(|x| x.signal == n && x.user));
        }
        // Signal Properties renames one of them everywhere
        let k = app.derived.potentials.iter().position(|x| x.signal == "G92_L2").unwrap();
        app.open_signal_props(k);
        let mut sn = app.sig_name.take().unwrap();
        assert!(sn.named && sn.edit == "G92_L2");
        sn.edit = "G92_L1".into();
        assert!(app.apply_signal_name(&sn).is_err(), "an existing name is refused");
        sn.edit = "G92_N".into();
        assert!(app.apply_signal_name(&sn).unwrap() >= 1);
        app.refresh();
        assert!(app.derived.potentials.iter().any(|x| x.signal == "G92_N"));
        assert!(!app.derived.potentials.iter().any(|x| x.signal == "G92_L2"));
        app.do_undo();
        app.refresh();
        assert!(app.derived.potentials.iter().any(|x| x.signal == "G92_L2"), "undo the rename");
        app.do_undo();
        let pins = |p: &crate::model::Project| p.devices.values().map(|d| d.pin_signals.clone()).collect::<Vec<_>>();
        assert_eq!(pins(&app.project), pins(&before), "undo the pin signals in one step");
    }

    #[test]
    fn g137_g114_structure_nodes_show_empty_folders_carry_properties_and_follow_renames() {
        use crate::trees::{sheet_groups, StructCmd};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let p = &mut app.project;
        // an =HLA and a +LOC before anything uses them
        p.add_struct_node("PUMP", "", "Pump station").unwrap();
        p.add_struct_node("FAN", "CAB2", "").unwrap();
        assert!(p.struct_node("FAN", "").is_some(), "a +LOC node keeps its =HLA");
        assert!(p.add_struct_node("PUMP", "", "").is_err(), "no duplicates");
        assert!(p.add_struct_node(" ", "", "").is_err(), "no empty name");
        let hlas: Vec<String> = sheet_groups(p).into_iter().map(|(h, _)| h).collect();
        assert!(hlas.contains(&"PUMP".to_string()) && hlas.contains(&"FAN".to_string()), "empty =HLA folders show: {hlas:?}");
        // Structure Node Properties, also on a node only sheets use
        p.set_struct_node("PUMP", "", "Pumps", [("Owner".to_string(), "DACI".to_string()), (" ".to_string(), "x".to_string())].into_iter().collect());
        assert_eq!(p.struct_node("PUMP", "").unwrap().attrs.len(), 1, "blank attribute names are dropped");
        // a sheet takes =PUMP; F2 rename carries the node and its properties
        let sid = p.sheets[0].id;
        p.sheets[0].hla = "PUMP".into();
        p.rename_hla("PUMP", "PUMP1").unwrap();
        assert_eq!(p.struct_node("PUMP1", "").map(|n| n.description.as_str()), Some("Pumps"));
        assert!(p.struct_node("PUMP", "").is_none());
        // in use: not deleted; empty: deleted, with its locations
        assert!(p.remove_struct_node("PUMP1", "").is_err());
        p.sheets.iter_mut().find(|s| s.id == sid).unwrap().hla = String::new();
        app.struct_cmd(StructCmd::Remove("FAN".into(), String::new()));
        assert!(app.project.struct_node("FAN", "CAB2").is_none() && app.project.struct_node("FAN", "").is_none());
        app.do_undo();
        assert!(app.project.struct_node("FAN", "CAB2").is_some(), "undo brings it back");
        // saved with the project; older projects load without nodes
        let json = serde_json::to_string(&app.project).unwrap();
        let back: crate::model::Project = serde_json::from_str(&json).unwrap();
        assert_eq!(back.structure, app.project.structure);
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v.as_object_mut().unwrap().remove("structure");
        let old: crate::model::Project = serde_json::from_value(v).unwrap();
        assert!(old.structure.is_empty());
    }

    #[test]
    fn g138_g117_a_folder_opens_closes_and_highlights_all_its_sheets() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let ids: Vec<u64> = app.project.sheets.iter().filter(|s| s.report.is_none()).map(|s| s.id).take(2).collect();
        assert_eq!(ids.len(), 2);
        app.close_all_sheets();
        app.open_sheet_set(&ids);
        assert!(ids.iter().all(|id| app.open_sheets.contains(id)), "Open gives every sheet of the folder a tab");
        assert_eq!(app.cur_sheet, ids[0], "the first one is shown");
        for id in &ids {
            app.close_sheet(*id);
        }
        assert!(app.open_sheets.is_empty() && app.cur_sheet == 0);
        app.highlight_sheets(&ids);
        let want = app.project.gates.values().filter(|g| g.sheet.map(|s| ids.contains(&s)).unwrap_or(false)).count();
        assert!(want > 0 && app.hi_gates.len() == want, "Highlight takes every symbol on the folder's sheets");
        assert!(app.hi_gates.iter().all(|g| ids.contains(&app.project.gates[g].sheet.unwrap())));
    }

    #[test]
    fn g139_a_new_sheet_takes_the_next_number_in_its_hla_and_loc() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let p = &mut app.project;
        p.sheets.retain(|s| s.report.is_some());
        let mk = |p: &mut crate::model::Project, n: &str, h: &str, l: &str| {
            let id = p.add_sheet(n, "", crate::model::DocType::Schematic);
            let s = p.sheets.iter_mut().find(|s| s.id == id).unwrap();
            s.hla = h.into();
            s.loc = l.into();
            id
        };
        mk(p, "1", "", "");
        mk(p, "2", "", "");
        let a1 = mk(p, "10", "A1", "");
        mk(p, "11", "A1", "");
        mk(p, "3", "A2", "CAB");
        assert_eq!(p.next_sheet_number("A1", ""), "12", "highest in =A1 + 1");
        assert_eq!(p.next_sheet_number("", ""), "4", "2 + 1 = 3 is used by =A2+CAB, so 4");
        assert_eq!(p.next_sheet_number("A3", ""), "4", "a new node starts at 1 and skips names in use");
        assert_eq!(p.next_sheet_number("A2", "CAB"), "4");
        app.open_new_sheet_dialog(Some(a1));
        let d = app.new_sheet.as_ref().unwrap();
        assert_eq!((d.name.as_str(), d.hla.as_str()), ("12", "A1"), "Insert New Sheet next to an =A1 sheet");
    }

    #[test]
    fn b8_delete_in_a_focused_sheets_tree_removes_the_picked_sheet_not_the_drawing_selection() {
        use crate::keymap::Cmd;
        use crate::trees::TreeDelete;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.skip_delete_query = false;
        let sid = |app: &super::App, n: &str| app.project.sheets.iter().find(|s| s.name == n).unwrap().id;
        let (s1, s2) = (sid(&app, "1"), sid(&app, "2"));
        app.goto_sheet(s2);
        app.select_all();
        let on2 = |app: &super::App| app.project.gates.values().filter(|g| g.sheet == Some(s2)).count();
        let before = on2(&app);
        assert!(before > 0);
        // sheet 1 picked in the tree, focus in the tree, Delete
        app.left_tab = super::LeftTab::Sheet;
        app.tree_focus = true;
        app.tree_pick = Some(super::TreePick::Sheet(s1));
        app.sheet_sel = [s1].into_iter().collect();
        app.run_key_cmd(Cmd::Delete, true, &ctx);
        assert_eq!(on2(&app), before, "the drawing's selection is untouched");
        assert_eq!(app.tree_delete, Some(TreeDelete::Sheets(vec![s1])), "the query asks first (G140)");
        // Ctrl+C / Ctrl+X in the tree do not touch the drawing either
        app.run_key_cmd(Cmd::Cut, true, &ctx);
        assert_eq!(on2(&app), before);
        // Yes
        let req = app.tree_delete.take().unwrap();
        app.perform_tree_delete(req);
        assert!(app.project.sheet(s1).is_none() && app.project.sheet(s2).is_some());
        assert_eq!(on2(&app), before);
        app.do_undo();
        assert!(app.project.sheet(s1).is_some(), "one undo step brings it back");
        // a folder picked: nothing is deleted
        app.tree_folder = Some((super::LeftTab::Sheet, String::new(), None));
        app.run_key_cmd(Cmd::Delete, true, &ctx);
        assert!(app.tree_delete.is_none());
        app.tree_folder = None;
        // the drawing still deletes its selection when it has the focus
        app.tree_focus = false;
        app.goto_sheet(s2);
        app.select_all();
        app.run_key_cmd(Cmd::Delete, true, &ctx);
        assert!(on2(&app) < before);
    }

    #[test]
    fn b8_g142_delete_in_the_devices_tree_takes_unplaced_devices_only() {
        use crate::keymap::Cmd;
        use crate::trees::TreeDelete;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.skip_delete_query = false;
        let k1 = app.project.devices.values().find(|d| d.name == "K1").unwrap().id;
        app.left_tab = super::LeftTab::Devices;
        app.tree_focus = true;
        app.tree_pick = Some(super::TreePick::Device(k1));
        app.run_key_cmd(Cmd::Delete, true, &ctx);
        assert!(app.tree_delete.is_none(), "a placed device needs Delete Forced");
        assert!(app.messages.last().unwrap().starts_with("W - "));
        for g in app.project.gates.values_mut().filter(|g| g.device == k1) {
            g.sheet = None;
        }
        app.run_key_cmd(Cmd::Delete, true, &ctx);
        assert_eq!(app.tree_delete, Some(TreeDelete::Devices(vec![k1])));
        let req = app.tree_delete.take().unwrap();
        app.perform_tree_delete(req);
        assert!(!app.project.devices.contains_key(&k1));
        // "Don't show this message again": straight through
        app.do_undo();
        app.skip_delete_query = true;
        app.tree_pick = Some(super::TreePick::Device(k1));
        app.run_key_cmd(Cmd::Delete, true, &ctx);
        assert!(app.tree_delete.is_none() && !app.project.devices.contains_key(&k1));
        // the last sheet stays
        let all: Vec<_> = app.project.sheets.iter().map(|s| s.id).collect();
        let n = all.len();
        app.request_tree_delete(TreeDelete::Sheets(all));
        assert_eq!(app.project.sheets.len(), n, "deleting every sheet is refused");
    }

    #[test]
    fn every_tree_preset_draws_the_sheets_devices_and_signals_trees() {
        use crate::model::{TreeKind, TreePlacement};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        assert!(!app.project.sheets.is_empty() && !app.project.devices.is_empty());
        let draw = |app: &mut super::App| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                app.left_panel(ui);
                let ctx = ui.ctx().clone();
                app.tree_props_window(&ctx);
            });
            out.textures_delta.clear();
        };
        app.tree_props = true;
        for (kind, tab) in [(TreeKind::Sheets, super::LeftTab::Sheet), (TreeKind::Devices, super::LeftTab::Devices), (TreeKind::Signals, super::LeftTab::Signals)] {
            app.left_tab = tab;
            app.tree_draft = None;
            draw(&mut app);
            assert_eq!(app.tree_draft.as_ref().map(|d| d.tab), Some(kind), "the dialog opens on the tree shown");
            for (_, lv) in crate::treecfg::presets(kind) {
                let c = app.project.settings.trees.of_mut(kind);
                c.sort_by = true;
                c.levels = lv;
                c.placement = TreePlacement::Placed;
                c.info = "Manufacturer".into();
                draw(&mut app);
                draw(&mut app);
            }
        }
        assert!(app.tree_props, "drawing leaves the dialog open");
    }

    #[test]
    fn a_refused_edit_leaves_undo_and_redo_as_they_were() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.redo.push(app.project.clone());
        let n = app.undo.len();
        app.checkpoint();
        app.cancel_checkpoint();
        assert_eq!(app.undo.len(), n);
        assert_eq!(app.redo.len(), 1, "redo survives a refused edit");
    }

    #[test]
    fn the_edits_of_one_field_make_one_undo_step() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let n = app.undo.len();
        app.checkpoint_edit("inspector:1");
        app.checkpoint_edit("inspector:1");
        assert_eq!(app.undo.len(), n + 1, "keystrokes of one field: one step");
        app.checkpoint_edit("text_style");
        assert_eq!(app.undo.len(), n + 2, "another field: a step of its own");
        app.checkpoint();
        app.checkpoint_edit("text_style");
        assert_eq!(app.undo.len(), n + 4, "after another action the field starts a new step");
    }

    #[test]
    fn reset_highlight_clears_highlighted_symbols_too() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.hi_gates = app.project.gates.keys().copied().take(2).collect();
        app.hi_nets.insert(0);
        app.run_key_cmd(crate::keymap::Cmd::ResetHighlight, true, &ctx);
        assert!(app.hi_gates.is_empty() && app.hi_nets.is_empty());
    }

    #[test]
    fn g79_signal_member_toggles_preserve_unrelated_highlights() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.hi_nets.extend([0, 1]);
        app.toggle_signal_highlight_member(0);
        assert_eq!(app.hi_nets, [1].into_iter().collect());
        app.set_signal_highlight_member(0, true);
        assert_eq!(app.hi_nets, [0, 1].into_iter().collect());
        app.set_signal_highlight_member(1, false);
        assert_eq!(app.hi_nets, [0].into_iter().collect());
    }

    #[test]
    fn translation_edits_clear_redo_once_and_checkpoint_each_field() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.redo.push(app.project.clone());
        app.checkpoint_translation_edit("Pump".into(), "de".into());
        assert!(app.redo.is_empty());
        let first_checkpoint = app.undo.len();

        app.project.translations.entry("Pump".into()).or_default().insert("de".into(), "Pumpe".into());
        app.project.touch();
        app.checkpoint_translation_edit("Pump".into(), "de".into());
        assert_eq!(app.undo.len(), first_checkpoint, "one checkpoint for successive keystrokes in the same field");

        app.finish_translation_edit();
        app.checkpoint_translation_edit("Motor".into(), "de".into());
        assert_eq!(app.undo.len(), first_checkpoint + 1, "a different edit transaction gets its own undo point");
    }

    #[test]
    fn e3_import_starts_on_the_first_sheet_with_circuit_content() {
        use crate::model::{DocType, GateInst, Project};

        let mut project = Project::new("imported");
        let _cover = project.add_sheet("1", "Cover", DocType::Cover);
        let legend = project.add_sheet("3", "Symbol legend", DocType::Schematic);
        let circuit = project.add_sheet("7", "Panel auxiliaries", DocType::Schematic);
        let later_circuit = project.add_sheet("8", "Next circuit", DocType::Schematic);
        let gate = project.alloc();
        project.gates.insert(
            gate,
            GateInst {
                id: gate,
                device: 99,
                gate_no: 1,
                sheet: Some(circuit),
                x: 0.0,
                y: 0.0,
                rot: 0,
                text_moves: Default::default(),
                texts: Default::default(),
                hidden: Default::default(),
                scale: 1.0,
                variant: false,
                text_turns: Default::default(),
                text_fmt: Default::default(),
            },
        );
        let later_gate = project.alloc();
        project.gates.insert(
            later_gate,
            GateInst {
                id: later_gate,
                device: 100,
                gate_no: 1,
                sheet: Some(later_circuit),
                x: 0.0,
                y: 0.0,
                rot: 0,
                text_moves: Default::default(),
                texts: Default::default(),
                hidden: Default::default(),
                scale: 1.0,
                variant: false,
                text_turns: Default::default(),
                text_fmt: Default::default(),
            },
        );

        assert_eq!(super::initial_e3_sheet(&project), circuit);
        project.gates.clear();
        let wire = project.alloc();
        project.wires.insert(
            wire,
            crate::model::Wire {
                id: wire,
                sheet: circuit,
                a: 0,
                b: 0,
                color: String::new(),
                section: String::new(),
            },
        );
        assert_eq!(super::initial_e3_sheet(&project), circuit);
        project.wires.clear();
        assert_eq!(super::initial_e3_sheet(&project), legend);
    }

    #[test]
    fn concave_outlines_fill_inside_only() {
        use eframe::egui::{pos2, Color32};
        // an L: the notch at the top right stays empty
        let l = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 5.0), pos2(20.0, 5.0), pos2(20.0, 10.0), pos2(0.0, 10.0)];
        assert!(!super::is_convex(&l));
        assert!(super::is_convex(&[pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)]));
        let m = super::scanline_fill(&l, Color32::BLACK);
        let area: f32 = m.vertices.chunks(4).map(|q| {
            let (lo, hi) = q.iter().fold((pos2(f32::MAX, f32::MAX), pos2(f32::MIN, f32::MIN)), |(a, b), v| (a.min(v.pos), b.max(v.pos)));
            (hi.x - lo.x) * (hi.y - lo.y)
        }).sum();
        assert!((area - 150.0).abs() < 1.0, "{area}");
        assert!(m.vertices.iter().all(|v| !(v.pos.x > 10.5 && v.pos.y < 4.5)));
    }

    #[test]
    fn fit_to_view_keeps_small_text_and_scales_fine_strokes() {
        assert_eq!(super::canvas_text_size(1.0, 0.5, 1.25), 1.0);
        assert_eq!(super::canvas_text_size(4.0, 0.5, 1.25), 2.5);
        assert_eq!(super::canvas_stroke_width(0.25, 0.5), 1.0);
        assert_eq!(super::canvas_stroke_width(0.5, 4.0), 2.0);
        assert_eq!(super::canvas_stroke_width(20.0, 1.0), 6.0);
    }

    #[test]
    fn g27_safe_save_replaces_the_file_and_leaves_no_temp() {
        let dir = std::env::temp_dir().join(format!("ohmline-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.ohm");
        std::fs::write(&path, b"old").unwrap();
        super::write_safely(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert!(!dir.join("p.ohm.tmp").exists());
        // a destination that cannot be written leaves the old file as it was
        let blocked = dir.join("sub");
        std::fs::create_dir_all(blocked.join("x.ohm")).unwrap();
        assert!(super::write_safely(&blocked.join("x.ohm"), b"new").is_err());
        assert!(blocked.join("x.ohm").is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn g7_g15_open_project_starts_with_no_sheet_open_and_tracks_open_tabs() {
        let dir = std::env::temp_dir().join(format!("ohmline-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("demo.ohm");
        let lib = crate::seed::library();
        let proj = crate::seed::demo_project(&lib);
        std::fs::write(&path, serde_json::to_vec(&proj).unwrap()).unwrap();

        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, Some(path));
        // G15: opening a project from disk starts with no sheet open (e3_strict)
        assert_eq!(app.cur_sheet, 0);
        assert!(app.open_sheets.is_empty());

        // G7: opening sheets adds them to open_sheets; closing active switches to neighbour; close_all returns to 0
        let s1 = app.project.sheets[1].id;
        let s2 = app.project.sheets[2].id;
        app.goto_sheet(s1);
        app.goto_sheet(s2);
        assert_eq!(app.open_sheets, vec![s1, s2]);
        assert_eq!(app.cur_sheet, s2);
        app.close_sheet(s2);
        assert_eq!(app.open_sheets, vec![s1]);
        assert_eq!(app.cur_sheet, s1);
        app.close_all_sheets();
        assert_eq!(app.cur_sheet, 0);
        assert!(app.open_sheets.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dxf_import_makes_editable_shapes_and_texts_within_the_sheet() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app.project.sheets.iter().find(|s| s.doc_type == crate::model::DocType::Schematic).unwrap().id;
        app.cur_sheet = sheet;
        let dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n500\n21\n0\n0\nCIRCLE\n8\n0\n10\n250\n20\n100\n40\n50\n0\nTEXT\n8\n0\n10\n10\n20\n150\n40\n20\n1\nSIDE_VIEW_DXF\n0\nENDSEC\n0\nEOF\n";
        let (shapes0, texts0, images0) = (app.project.shapes.len(), app.project.texts.len(), app.project.images.len());
        app.place_dxf("side.dxf", dxf);
        // the wizard is open; nothing is on the sheet until OK
        assert!(app.dxf_wiz.is_some());
        assert_eq!(app.project.shapes.len(), shapes0);
        let w = app.dxf_wiz.take().unwrap();
        app.apply_dxf_wizard_for_test(&w);
        // no image: a line and a circle as shapes, the text as a free text
        assert_eq!(app.project.images.len(), images0);
        assert_eq!(app.project.shapes.len(), shapes0 + 2);
        assert_eq!(app.project.texts.len(), texts0 + 1);
        let t = app.project.texts.values().find(|t| t.text == "SIDE_VIEW_DXF").unwrap();
        let sf = app.project.sheet_frame(sheet);
        assert!(t.x >= sf.area_lo()[0] - 0.01 && t.x <= sf.frame_hi()[0]);
        for sh in app.project.shapes.values().rev().take(2) {
            for p in &sh.pts {
                assert!(p[0] >= sf.area_lo()[0] - 0.01 && p[0] <= sf.frame_hi()[0] + 0.01, "{p:?}");
            }
        }
        // they are selected, and the whole import undoes in one step
        assert!(app.sel.is_some());
        app.refresh();
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf_sheets(&app.project, &app.derived, &[sheet])).to_string();
        assert!(pdf.contains("SIDE_VIEW_DXF"));
        app.do_undo();
        assert_eq!(app.project.shapes.len(), shapes0);
        assert_eq!(app.project.texts.len(), texts0);
    }

    #[test]
    fn dxf_import_scales_stroke_widths_with_the_drawing() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app.project.sheets.iter().find(|s| s.doc_type == crate::model::DocType::Schematic).unwrap().id;
        app.cur_sheet = sheet;
        // a 1 mm wide polyline, 1000 mm long
        let dxf = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\n0\n90\n2\n70\n0\n43\n1\n10\n0\n20\n0\n10\n1000\n20\n0\n0\nENDSEC\n0\nEOF\n";
        app.place_dxf("w.dxf", dxf);
        let mut w = app.dxf_wiz.take().unwrap();
        let k = w.scale_for_test(0.1);
        app.apply_dxf_wizard_for_test(&w);
        let sh = app.project.shapes.values().last().unwrap();
        assert!((sh.style.width - 1.0 * k).abs() < 0.02, "width {} for scale {k}", sh.style.width);
    }

    #[test]
    fn the_connection_bend_turns_the_other_way_round_a_symbol() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app.project.sheets.iter().find(|s| s.doc_type == crate::model::DocType::Schematic && app.project.gates.values().any(|g| g.sheet == Some(s.id))).unwrap().id;
        app.cur_sheet = sheet;
        // look for two points where only one of the two bends is clear of symbols
        let blocked = |app: &super::App, a: [f32; 2], el: [f32; 2], b: [f32; 2]| app.project.symbol_in_way(sheet, a, el).is_some() || app.project.symbol_in_way(sheet, el, b).is_some();
        let mut found = None;
        'o: for ax in (20..200).step_by(8) {
            for ay in (20..160).step_by(8) {
                for bx in (20..200).step_by(8) {
                    for by in (20..160).step_by(8) {
                        let (a, b) = ([ax as f32, ay as f32], [bx as f32, by as f32]);
                        if ax == bx || ay == by {
                            continue;
                        }
                        let (v, h) = ([a[0], b[1]], [b[0], a[1]]);
                        if blocked(&app, a, h, b) && !blocked(&app, a, v, b) {
                            found = Some((a, b, v));
                            break 'o;
                        }
                    }
                }
            }
        }
        let (a, b, v) = found.expect("a sheet with symbols has such a pair");
        app.wire_vfirst = false;
        assert_eq!(app.wire_elbow(a, b), v);
    }

    #[test]
    fn sheet_attributes_expand_in_frames_and_are_drawn_when_shown() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app.project.sheets.iter().find(|s| s.doc_type == crate::model::DocType::Schematic).unwrap().id;
        app.project.sheet_attrs.insert(sheet, vec![crate::model::SheetAttr { name: "Drawing number".into(), value: "DWG-77".into(), show: true }]);
        let sh = app.project.sheet(sheet).unwrap().clone();
        assert_eq!(crate::render::expand_frame_text(&app.project, &sh, "{sattr:Drawing number}"), "DWG-77");
        app.refresh();
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf_sheets(&app.project, &app.derived, &[sheet])).to_string();
        assert!(pdf.contains("DWG-77"));
        let back: crate::model::Project = serde_json::from_str(&serde_json::to_string(&app.project).unwrap()).unwrap();
        assert_eq!(back.sheet_attrs[&sheet][0].value, "DWG-77");
    }

    /// Scale check of the whole program on a large project: `OHM_BIG=big.ohm cargo test
    /// --release big_project_frames -- --ignored --nocapture` (write big.ohm with
    /// `cargo run --release --example scale_bench profile 500 big.ohm`).
    #[test]
    #[ignore]
    fn big_project_frames() {
        let Some(path) = std::env::var_os("OHM_BIG") else { return };
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(app.load_project_text(path.into(), Ok(text)));
        let sid = app.project.sheets.iter().rev().find(|s| app.project.gates.values().any(|g| g.sheet == Some(s.id))).unwrap().id;
        app.goto_sheet(sid);
        let t = std::time::Instant::now();
        app.refresh();
        println!("open: refresh {:?}", t.elapsed());
        let frame = |app: &mut super::App, label: &str| {
            let t = std::time::Instant::now();
            let mut out = ctx.run_ui(eframe::egui::RawInput { screen_rect: Some(eframe::egui::Rect::from_min_size(Default::default(), eframe::egui::vec2(1600.0, 900.0))), ..Default::default() }, |ui| {
                eframe::egui::Panel::left("tree").show(ui, |ui| app.left_panel(ui));
                eframe::egui::Panel::right("database").show(ui, |ui| app.right_panel(ui));
                eframe::egui::Panel::bottom("output").show(ui, |ui| app.bottom_area(ui));
                eframe::egui::CentralPanel::default().show(ui, |ui| app.canvas(ui));
            });
            out.textures_delta.clear();
            println!("{label}: {:?}", t.elapsed());
        };
        frame(&mut app, "first frame");
        frame(&mut app, "idle frame");
        let t = std::time::Instant::now();
        app.checkpoint();
        app.project.touch();
        app.refresh();
        println!("edit: checkpoint + refresh {:?}", t.elapsed());
        frame(&mut app, "frame after edit");
        let t = std::time::Instant::now();
        app.checkpoint();
        app.project.touch();
        app.refresh();
        println!("second edit: checkpoint + refresh {:?}", t.elapsed());
    }

    #[test]
    fn plot_frame_editor_copy_dxf_image_attributes_and_pdf_export() {
        use crate::framedit::{FrameInspectorTab, FrameItemSel, FrameTool};
        use crate::model::{Align, DocType, FrameGraphic, FrameScope, FrameText, LineStyle, Paper};

        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);

        // 1. Open Plot Frame Editor & run a headless egui frame to exercise the full Dialog + Canvas + Inspector UI
        let run_step = |ctx: &eframe::egui::Context, app: &mut super::App| {
            let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
                let ctx2 = ui.ctx().clone();
                app.frame_editor(&ctx2);
            });
            out.textures_delta.clear();
        };
        app.show_frame_editor = true;
        run_step(&ctx, &mut app);
        assert!(app.frame_ed.initialized);
        assert_eq!(app.frame_ed.draft.name, "Classic");

        // 2. Open existing frame ("Utility") as a new named copy ("Utility — Customer A") without altering original
        let orig_utility = app.resolve_frame_by_name("Utility").expect("built-in Utility frame");
        let existing_names = app.available_frame_names();
        let copy_name = app.lib.unique_frame_copy_name("Utility", &existing_names);
        assert_eq!(copy_name, "Utility (Copy)");

        let mut custom = orig_utility.clone();
        custom.name = "Customer_A3_Format".into();
        custom.paper = Paper::A3;
        custom.columns = 10;
        custom.rows = 6;
        app.frame_ed.draft = custom;

        // 3. Place standalone sheet & project attributes and graphical primitives onto the frame
        app.frame_ed.push_undo();
        app.frame_ed.draft.texts.push(FrameText {
            x: 42.0,
            y: 18.0,
            text: "SHEET-CODE:{sheet} | PROJ:{project} | CLIENT:{attr:Client}".into(),
            size: 3.0,
            align: Align::Left,
            vertical: false,
            color: Some([10, 40, 120]),
            scope: FrameScope::SchematicOnly,
            bold: false,
            width: 1.0,
        });
        app.frame_ed.draft.texts.push(FrameText {
            x: 60.0,
            y: 40.0,
            text: "COVER-ONLY-BADGE:{order}".into(),
            size: 4.0,
            align: Align::Center,
            vertical: false,
            color: None,
            scope: FrameScope::CoverOnly,
            bold: false,
            width: 1.0,
        });
        app.frame_ed.draft.graphics.push(FrameGraphic::Rect {
            a: [38.0, 12.0],
            b: [160.0, 26.0],
            width: 0.35,
            style: LineStyle::Dashed,
            color: Some([20, 80, 160]),
            fill: Some([240, 246, 255]),
            scope: FrameScope::SchematicOnly,
        });
        app.frame_ed.draft.graphics.push(FrameGraphic::Circle {
            c: [180.0, 19.0],
            r: 5.0,
            width: 0.3,
            style: LineStyle::Solid,
            color: Some([180, 30, 30]),
            fill: None,
            scope: FrameScope::All,
        });

        // Verify hit-testing, dragging/repositioning, duplication, and undo/redo on the graphical canvas model
        app.frame_ed.cover_mode = false;
        let hit_attr = app.frame_ed.hit_test([45.0, 18.0], 2.0);
        assert_eq!(hit_attr, Some(FrameItemSel::Text(0)));
        let base_before_move = app.frame_ed.draft.clone();
        app.frame_ed.push_undo_state(base_before_move.clone());
        app.frame_ed.move_item_from_base(FrameItemSel::Text(0), &base_before_move, 12.5, 4.0);
        assert!((app.frame_ed.draft.texts[0].x - 54.5).abs() < 1e-3);
        assert!((app.frame_ed.draft.texts[0].y - 22.0).abs() < 1e-3);
        app.frame_ed.undo();
        assert!((app.frame_ed.draft.texts[0].x - 42.0).abs() < 1e-3);
        app.frame_ed.redo();
        assert!((app.frame_ed.draft.texts[0].x - 54.5).abs() < 1e-3);

        // 4. Import an ASCII DXF containing BLOCK + INSERT (scaled & rotated) + LINE + LWPOLYLINE (bulge) + CIRCLE + ARC + MTEXT
        let sample_dxf = "\
0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
0\nSECTION\n2\nTABLES\n0\nLAYER\n2\nBORDER\n62\n5\n0\nENDSEC\n\
0\nSECTION\n2\nBLOCKS\n\
0\nBLOCK\n2\nLOGO_MARK\n10\n0.0\n20\n0.0\n\
0\nLINE\n8\nBORDER\n10\n0.0\n20\n0.0\n11\n20.0\n21\n10.0\n\
0\nCIRCLE\n8\nBORDER\n10\n10.0\n20\n5.0\n40\n4.0\n\
0\nTEXT\n8\nBORDER\n10\n2.0\n20\n2.0\n40\n3.0\n1\nDXF_BLOCK_STAMP\n\
0\nENDBLK\n\
0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n\
0\nLWPOLYLINE\n8\nBORDER\n70\n1\n10\n0.0\n20\n0.0\n42\n0.25\n10\n100.0\n20\n0.0\n10\n100.0\n20\n50.0\n10\n0.0\n20\n50.0\n\
0\nARC\n8\nBORDER\n10\n50.0\n20\n25.0\n40\n12.0\n50\n0.0\n51\n180.0\n\
0\nMTEXT\n8\nBORDER\n10\n15.0\n20\n35.0\n40\n3.5\n1\n{\\fArial;CAD_REV_HEADER\\PISO_128}\n\
0\nINSERT\n8\nBORDER\n2\nLOGO_MARK\n10\n60.0\n20\n10.0\n41\n1.5\n42\n1.5\n50\n0.0\n\
0\nENDSEC\n0\nEOF\n";

        app.frame_ed.dxf_fit_to_frame = false;
        app.frame_ed.add_dxf_str("company_border.dxf", sample_dxf).expect("DXF should parse cleanly");
        assert_eq!(app.frame_ed.draft.dxf_groups.len(), 1);
        assert!(app.frame_ed.draft.dxf_groups[0].graphics.len() >= 4);
        assert_eq!(app.frame_ed.draft.dxf_groups[0].texts.len(), 2);

        // 5. Import real PNG and JPEG raster images onto the frame
        let mut png_bytes: Vec<u8> = Vec::new();
        {
            let rgba = image::RgbaImage::from_fn(12, 8, |x, y| {
                image::Rgba([(x * 20) as u8, (y * 30) as u8, 180, 255])
            });
            let mut cursor = std::io::Cursor::new(&mut png_bytes);
            image::DynamicImage::ImageRgba8(rgba)
                .write_to(&mut cursor, image::ImageFormat::Png)
                .expect("encode PNG");
        }
        app.frame_ed.add_image_bytes("brand_logo.png", &png_bytes).expect("PNG frame import");
        assert_eq!(app.frame_ed.draft.images.len(), 1);

        // Minimal valid 1x1 baseline JPEG test to verify JPEG decoding (`features = ["png", "jpeg"]`)
        let tiny_jpeg: &[u8] = &[
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x01, 0x00, 0x48,
            0x00, 0x48, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0x03, 0x02, 0x02, 0x03, 0x02, 0x02, 0x03,
            0x03, 0x03, 0x03, 0x04, 0x03, 0x03, 0x04, 0x05, 0x08, 0x05, 0x05, 0x04, 0x04, 0x05, 0x0A, 0x07,
            0x07, 0x06, 0x08, 0x0C, 0x0A, 0x0C, 0x0C, 0x0B, 0x0A, 0x0B, 0x0B, 0x0D, 0x0E, 0x12, 0x10, 0x0D,
            0x0E, 0x11, 0x0E, 0x0B, 0x0B, 0x10, 0x16, 0x10, 0x11, 0x13, 0x14, 0x15, 0x15, 0x15, 0x0C, 0x0F,
            0x17, 0x18, 0x16, 0x14, 0x18, 0x12, 0x14, 0x15, 0x14, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x01,
            0x00, 0x01, 0x01, 0x01, 0x11, 0x00, 0xFF, 0xC4, 0x00, 0x14, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x09, 0xFF, 0xC4, 0x00, 0x14,
            0x10, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0xD2, 0xCF, 0x20, 0xFF,
            0xD9,
        ];
        app.frame_ed.add_image_bytes("stamp.jpg", tiny_jpeg).expect("JPEG frame import");
        assert_eq!(app.frame_ed.draft.images.len(), 2);

        // Exercise all right-hand tabs + canvas rendering with selected DXF/Image/Text/Graphic items
        for sel in [
            Some(FrameItemSel::Text(0)),
            Some(FrameItemSel::Graphic(0)),
            Some(FrameItemSel::Image(0)),
            Some(FrameItemSel::Dxf(0)),
        ] {
            app.frame_ed.sel = sel;
            app.frame_ed.right_tab = FrameInspectorTab::Inspector;
            run_step(&ctx, &mut app);
        }
        for tab in [FrameInspectorTab::Setup, FrameInspectorTab::CellsTable, FrameInspectorTab::ProjectAttrs] {
            app.frame_ed.right_tab = tab;
            app.frame_ed.tool = FrameTool::PlaceAttr;
            run_step(&ctx, &mut app);
        }

        // 6. Save custom copy into library + project and assign specifically to Sheet 1 while keeping original Utility untouched!
        let saved_custom = app.frame_ed.draft.clone();
        app.lib.save_frame(saved_custom.clone());
        std::sync::Arc::make_mut(&mut app.project.library).save_frame(saved_custom.clone());
        assert_eq!(app.resolve_frame_by_name("Utility").unwrap(), orig_utility);

        let cover_id = app.project.sheets.iter().find(|s| s.doc_type == DocType::Cover).unwrap().id;
        let s1_id = app.project.sheets.iter().find(|s| s.name == "1").unwrap().id;
        app.project.sheets.iter_mut().find(|s| s.id == s1_id).unwrap().frame_name = Some("Customer_A3_Format".into());
        app.project.sheets.iter_mut().find(|s| s.id == cover_id).unwrap().frame_name = Some("Customer_A3_Format".into());

        // JSON round-trip preserves named frames, DXF groups, embedded images, graphics, and per-sheet assignment
        let json = serde_json::to_string(&app.project).expect("serialize project");
        let mut reloaded: crate::model::Project = serde_json::from_str(&json).expect("deserialize project");
        reloaded.upgrade_frame();
        assert_eq!(reloaded.sheet_frame(s1_id).name, "Customer_A3_Format");
        assert_eq!(reloaded.sheet_frame(s1_id).dxf_groups.len(), 1);
        assert_eq!(reloaded.sheet_frame(s1_id).images.len(), 2);

        // 7. Export PDF and verify expanded attributes, DXF texts, scope filtering, and embedded `/Im` XObjects
        let derived = crate::engine::compute(&reloaded);
        let pdf_s1 = crate::render::export_pdf_sheets(&reloaded, &derived, &[s1_id]);
        let pdf_s1_str = String::from_utf8_lossy(&pdf_s1);
        assert!(pdf_s1_str.contains("SHEET-CODE:1 | PROJ:Demo Conveyor | CLIENT:DEMO MANUFACTURING LTD."));
        assert!(!pdf_s1_str.contains("COVER-ONLY-BADGE:"));
        assert!(pdf_s1_str.contains("DXF_BLOCK_STAMP"));
        assert!(pdf_s1_str.contains("CAD_REV_HEADER"));
        assert!(pdf_s1_str.contains("/Im0 Do"));

        let pdf_cover = crate::render::export_pdf_sheets(&reloaded, &derived, &[cover_id]);
        let pdf_cover_str = String::from_utf8_lossy(&pdf_cover);
        assert!(pdf_cover_str.contains("COVER-ONLY-BADGE:2026-0417"));
        assert!(!pdf_cover_str.contains("SHEET-CODE:"));

        if let Ok(out_dir) = std::env::var("OHMLINE_TEST_PDF_DIR") {
            let pdir = std::path::PathBuf::from(out_dir);
            let _ = std::fs::create_dir_all(&pdir);
            std::fs::write(pdir.join("frame_s1.pdf"), &pdf_s1).unwrap();
            std::fs::write(pdir.join("frame_cover.pdf"), &pdf_cover).unwrap();
        }
    }

    #[test]
    fn g37_macro_dropped_under_supply_lines_taps_them_and_takes_new_tags() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app
            .project
            .add_sheet("M1", "Macro test", crate::model::DocType::Schematic);
        app.cur_sheet = sheet;
        for y in [40.0, 48.0, 56.0] {
            app.project.add_wire_path(sheet, &[[40.0, y], [240.0, y]]);
        }
        let devs0 = app.project.devices.len();
        for (k, x) in [(0, 80.0), (1, 160.0)] {
            app.start_macro("DOL-Motor_01");
            let crate::app::Tool::Paste { items } = app.tool.clone() else {
                panic!("macro not on the cursor")
            };
            assert_eq!(items.len(), 3);
            app.paste_at([x, 64.0], &items);
            assert_eq!(app.project.devices.len(), devs0 + 3 * (k + 1));
        }
        app.refresh();
        let d = &app.derived;
        // each supply line is one potential that now reaches a breaker pin of both feeders
        for y in [40.0, 48.0, 56.0] {
            let n = app.project.node_at(sheet, [40.0, y]).unwrap();
            let pot = d.pot_of_node[&n];
            let pins = d
                .pins
                .iter()
                .enumerate()
                .filter(|(i, _)| d.pot_of_pin[*i] == pot)
                .count();
            assert_eq!(pins, 2, "line at y={y}");
        }
        // the two feeders got different designations
        let names: std::collections::BTreeSet<String> = app
            .project
            .devices
            .values()
            .filter(|dv| dv.component == "MPCB-6.3A")
            .map(|dv| app.project.designation(dv))
            .collect();
        assert!(names.len() >= 2);
        // a selection saved as a macro round-trips through the library
        let gid = app
            .project
            .gates
            .values()
            .find(|g| g.sheet == Some(sheet))
            .unwrap()
            .id;
        app.sel = Some(crate::app::Sel::Gate(gid));
        app.extra_sel.clear();
        let m = app.macro_from_selection("Mine", "").unwrap();
        assert_eq!(m.items.len(), 1);
        app.lib.save_macro(m);
        assert!(app.lib.macro_def("Mine").is_some());
    }

    #[test]
    fn g39_option_off_removes_devices_and_their_branch_and_on_restores_them() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app
            .project
            .add_sheet("O1", "Option test", crate::model::DocType::Schematic);
        app.cur_sheet = sheet;
        for y in [40.0, 48.0, 56.0] {
            app.project.add_wire_path(sheet, &[[40.0, y], [240.0, y]]);
        }
        let mut pump2 = vec![];
        for x in [80.0, 160.0] {
            let before: Vec<u64> = app.project.devices.keys().copied().collect();
            app.start_macro("DOL-Motor_01");
            let crate::app::Tool::Paste { items } = app.tool.clone() else {
                panic!()
            };
            app.paste_at([x, 64.0], &items);
            pump2 = app
                .project
                .devices
                .keys()
                .copied()
                .filter(|k| !before.contains(k))
                .collect();
        }
        app.project.options.push(crate::model::ProjectOption {
            name: "Additional pump 1".into(),
            active: true,
            ..Default::default()
        });
        for d in &pump2 {
            app.project.devices.get_mut(d).unwrap().option = "Additional pump 1".into();
        }
        app.refresh();
        let full = app.project.clone();
        let line_pins = |app: &super::App| -> Vec<usize> {
            let d = &app.derived;
            [40.0, 48.0, 56.0]
                .iter()
                .map(|y| {
                    let n = app.project.node_at(sheet, [40.0, *y]).unwrap();
                    d.pot_of_pin
                        .iter()
                        .filter(|p| **p == d.pot_of_node[&n])
                        .count()
                })
                .collect()
        };
        assert_eq!(line_pins(&app), vec![2, 2, 2]);
        app.toggle_option("Additional pump 1", false);
        app.refresh();
        assert!(pump2.iter().all(|d| !app.project.devices.contains_key(d)));
        assert_eq!(
            full.wires.len() - app.project.wires.len(),
            9,
            "3 legs + 6 links of the feeder"
        );
        assert_eq!(line_pins(&app), vec![1, 1, 1]);
        // the supply lines still run end to end
        for y in [40.0, 48.0, 56.0] {
            let (a, b) = (
                app.project.node_at(sheet, [40.0, y]).unwrap(),
                app.project.node_at(sheet, [240.0, y]).unwrap(),
            );
            assert_eq!(app.derived.pot_of_node[&a], app.derived.pot_of_node[&b]);
        }
        // the BOM no longer lists the second motor
        let mot = |p: &crate::model::Project| {
            crate::reports::bom(p)
                .rows
                .iter()
                .filter(|r| r.iter().any(|c| c == "OL-M15-4P"))
                .map(|r| r.join("|"))
                .collect::<Vec<_>>()
        };
        assert_ne!(mot(&full), mot(&app.project));
        // survives save/load while off
        let back: crate::model::Project =
            serde_json::from_str(&serde_json::to_string(&app.project).unwrap()).unwrap();
        assert_eq!(back.options[0].parked.devices.len(), 3);
        app.toggle_option("Additional pump 1", true);
        app.refresh();
        assert_eq!(app.project.devices, full.devices);
        assert_eq!(app.project.gates, full.gates);
        assert_eq!(app.project.wires.len(), full.wires.len());
        assert_eq!(line_pins(&app), vec![2, 2, 2]);
    }

    #[test]
    fn g38_plc_channel_address_and_comment_are_one_record_for_table_and_drawing() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app
            .project
            .add_sheet("P1", "PLC", crate::model::DocType::Schematic);
        let lib = app.lib.clone();
        app.project.import_component(&lib, "PLC-16DI-16DO-24DC", 1);
        let d = app.project.create_device("PLC-16DI-16DO-24DC", 1).unwrap();
        for (k, g) in app
            .project
            .gates
            .values_mut()
            .filter(|g| g.device == d)
            .enumerate()
        {
            g.sheet = Some(sheet);
            g.x = 60.0 + 40.0 * (k % 4) as f32;
            g.y = if k < 4 { 60.0 } else { 120.0 };
        }
        let rows = app.project.plc_rows();
        assert_eq!(rows.len(), 32);
        assert_eq!((rows[0].kind, rows[0].address.as_str()), ("DI", "%I0.0"));
        let q5 = rows.iter().find(|r| r.pin == "Q0.5").unwrap().clone();
        assert_eq!((q5.kind, q5.address.as_str()), ("DO", "%Q0.5"));
        app.project
            .set_plc_channel(d, q5.pin_no, "%Q0.5", "Pump 3 on");
        let q6 = rows.iter().find(|r| r.pin == "Q0.6").unwrap().clone();
        app.project
            .set_plc_channel(d, q6.pin_no, "%Q4.6", "Pump 3 fault lamp");
        // the default address is not stored; a changed one is
        assert_eq!(app.project.devices[&d].channels[&q5.pin_no].address, "");
        assert_eq!(
            app.project.plc_address(&app.project.devices[&d], q6.pin_no),
            "%Q4.6"
        );
        let rows = app.project.plc_rows();
        assert_eq!(
            rows.iter().find(|r| r.pin == "Q0.5").unwrap().comment,
            "Pump 3 on"
        );
        let back: crate::model::Project =
            serde_json::from_str(&serde_json::to_string(&app.project).unwrap()).unwrap();
        assert_eq!(back.plc_rows(), rows);
        app.refresh();
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf_sheets(
            &app.project,
            &app.derived,
            &[sheet],
        ))
        .to_string();
        assert!(pdf.contains("%Q0.5  Pump 3 on"));
        assert!(pdf.contains("%Q4.6  Pump 3 fault lamp"));
        assert!(pdf.contains("%I0.0"));
        if let Ok(dir) = std::env::var("OHMLINE_TEST_PDF_DIR") {
            let _ = std::fs::write(
                std::path::Path::new(&dir).join("plc.pdf"),
                crate::render::export_pdf_sheets(&app.project, &app.derived, &[sheet]),
            );
        }
    }
    #[test]
    fn company_frame_with_own_border_and_zones_imports_and_resolves_zones() {
        use crate::model::{FrameDef, Paper};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let f = FrameDef { name: "Company A3".into(), paper: Paper::A3, columns: 10, rows: 6, title_h: 0.0, strip_w: 0.0, cells: vec![], border: Some([5.0, 5.0, 415.0, 281.0]), zone_x: (0..=10).map(|i| 42.0 * i as f32).collect(), zone_y: (0..=6).map(|i| 5.0 + 46.0 * i as f32).collect(), ..FrameDef::default() };
        assert_eq!(f.frame_lo(), [5.0, 5.0]);
        assert_eq!(f.frame_hi(), [415.0, 281.0]);
        assert_eq!((f.column_of(41.0), f.column_of(43.0)), (1, 2));
        assert_eq!(f.col_bounds().len(), 11);
        // a list of frames, a single frame and a library all import
        let text = serde_json::to_string(&vec![f.clone()]).unwrap();
        app.import_frames_text("company.ohmframes", &text);
        assert_eq!(app.lib.frame("Company A3"), Some(&f));
        assert_eq!(crate::framedit::frames_from_text(&serde_json::to_string(&f).unwrap()).unwrap().len(), 1);
        assert!(crate::framedit::frames_from_text("{}").is_err());
        // a project on it still exports
        std::sync::Arc::make_mut(&mut app.project.library).frames.push(f.clone());
        app.project.frame = f;
        app.project.touch();
        app.refresh();
        let s = app.project.sheets.iter().find(|s| s.doc_type == crate::model::DocType::Schematic).unwrap().id;
        assert!(!crate::render::export_pdf_sheets(&app.project, &app.derived, &[s]).is_empty());
    }
    #[test]
    fn g150_plc_address_formats_expand_and_generate_by_io_kind() {
        use crate::model::{expand_plc_format, plc_format_error};
        assert_eq!(expand_plc_format("DI|#2d1-64/1|", 0).as_deref(), Some("DI01"));
        assert_eq!(expand_plc_format("DI|#2d1-64/1|", 9).as_deref(), Some("DI10"));
        assert_eq!(expand_plc_format("%Q|#2x0-3F/1|", 15).as_deref(), Some("%Q0F"));
        assert_eq!(expand_plc_format("Q|#2d1-2/1|", 2), None);
        assert!(plc_format_error("DI|#2d1-64/0|").is_some());
        assert!(plc_format_error("DI|#2d1-64/1").is_some());

        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let lib = app.lib.clone();
        app.project.import_component(&lib, "PLC-16DI-16DO-24DC", 1);
        let d = app.project.create_device("PLC-16DI-16DO-24DC", 1).unwrap();
        app.project.devices.get_mut(&d).unwrap().plc_starts.insert("DI".into(), "DI|#2d1-64/1|".into());
        app.project.devices.get_mut(&d).unwrap().plc_starts.insert("DO".into(), "%Q|#2d1-64/1|".into());
        let (written, errors) = app.project.generate_plc_addresses(d);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(written, 32);
        let rows = app.project.plc_rows();
        assert_eq!(rows.iter().find(|r| r.kind == "DI" && r.pin == "I0.0").unwrap().address, "DI01");
        assert_eq!(rows.iter().find(|r| r.kind == "DO" && r.pin == "Q0.0").unwrap().address, "%Q01");
        assert_eq!(rows.iter().find(|r| r.kind == "DO" && r.pin == "Q0.7").unwrap().address, "%Q08");
    }

    #[test]
    fn g151_verify_levels_filter_by_severity() {
        use crate::engine::{verify_allows, Severity};
        use crate::model::VerifyLevel;
        assert!(verify_allows(VerifyLevel::Release, Severity::Error));
        assert!(!verify_allows(VerifyLevel::Release, Severity::Warning));
        assert!(!verify_allows(VerifyLevel::Release, Severity::Info));
        assert!(verify_allows(VerifyLevel::Development, Severity::Warning));
        assert!(!verify_allows(VerifyLevel::Development, Severity::Info));
        assert!(verify_allows(VerifyLevel::Draft, Severity::Info));
    }

    #[test]
    fn g41_g42_cable_and_panel_dialogs_edit_the_project() {
        use crate::model::{PinRef, ReportKind};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let run = |ctx: &eframe::egui::Context, app: &mut super::App| {
            let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
                let c = ui.ctx().clone();
                app.cables_window(&c);
                app.panel_window(&c);
                app.panel_tree(ui, true);
                app.panel_tree(ui, false);
            });
            out.textures_delta.clear();
        };
        // cables: a new cable, two cores landed on device pins
        let pins = crate::cables_ui::pin_choices(&app.project);
        assert!(pins.len() > 4);
        let id = crate::wiring::add_cable(&mut app.project, "4G1.5", "", "");
        {
            let c = app.project.cables.get_mut(&id).unwrap();
            c.cores[0].from = Some(pins[0].0);
            c.cores[0].to = Some(pins[1].0);
        }
        app.cables_dialog = Some(crate::cables_ui::CablesDialog { sel: Some(id), ..Default::default() });
        run(&ctx, &mut app);
        app.cables_dialog = Some(crate::cables_ui::CablesDialog { tab: 1, device: Some(pins[0].0.device), ..Default::default() });
        run(&ctx, &mut app);
        assert!(app.cables_dialog.is_some());
        assert_eq!(crate::wiring::cores_at(&app.project, pins[0].0), vec![(id, 0)]);
        assert!(crate::wiring::cable_table(&app.project).rows.iter().any(|r| r[5] == pins[0].1 && r[6] == pins[1].1));
        let _ = PinRef { device: 0, pin: 0 };
        // panel: rail devices of +CAB on a plate, auto-placed, routed
        let rail_devs: Vec<u64> = app.project.devices.values().filter(|d| crate::wiring::mounting(&app.project, d) == "TS35").map(|d| d.id).collect();
        for d in &rail_devs {
            app.project.devices.get_mut(d).unwrap().loc = "CAB".into();
        }
        let k = crate::wiring::new_plate(&mut app.project, "CAB");
        let (n, _) = crate::wiring::auto_place(&mut app.project, k);
        assert!(n >= 2);
        app.refresh();
        app.panel_dialog = Some(crate::panel_ui::PanelDialog { plate: k, ..Default::default() });
        run(&ctx, &mut app);
        app.panel_dialog = Some(crate::panel_ui::PanelDialog { plate: k, tab: 1, ..Default::default() });
        run(&ctx, &mut app);
        assert!(app.panel_dialog.is_some());
        assert!(crate::panel_ui::unplaced(&app.project, &app.project.plates[k]).iter().all(|d| crate::wiring::mounting(&app.project, &app.project.devices[d]) != "TS35"));
        // both lists can go on sheets
        app.insert_report_sheets(ReportKind::Cables);
        app.insert_report_sheets(ReportKind::WireList);
        let back: crate::model::Project = serde_json::from_str(&serde_json::to_string(&app.project).unwrap()).unwrap();
        assert_eq!(back.cables, app.project.cables);
        assert_eq!(back.plates, app.project.plates);
    }
    #[test]
    fn field_and_text_resize_handles_text_styles_and_project_frame() {
        use crate::input::{Resize, ResizeWhat};
        use super::Sel;
        use crate::model::{DocType, FreeText, TextFont, TextStyle};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app.project.sheets.iter().find(|s| s.doc_type == DocType::Schematic).unwrap().id;
        app.cur_sheet = sheet;
        // a field: drag its bottom-right corner and its left edge
        let fid = *app.project.fields.keys().next().expect("demo has a field");
        app.project.fields.get_mut(&fid).unwrap().sheet = sheet;
        app.sel = Some(Sel::Field(fid));
        let f0 = app.project.fields[&fid].clone();
        let hs = app.selection_handles();
        assert_eq!(hs.len(), 8);
        let br = hs[4].1;
        assert_eq!(app.hit_handle([br[0] + 0.1, br[1] - 0.1]), Some(ResizeWhat::Field(fid, 4)));
        app.resize = Some(Resize { what: ResizeWhat::Field(fid, 4), before: app.project.clone() });
        app.resize_to([br[0] + 20.0, br[1] + 12.0]);
        let f1 = app.project.fields[&fid].clone();
        assert_eq!(f1.hi[0].max(f1.lo[0]), f0.hi[0].max(f0.lo[0]) + 20.0);
        assert_eq!(f1.hi[1].max(f1.lo[1]), f0.hi[1].max(f0.lo[1]) + 12.0);
        // an edge never crosses the opposite one
        app.resize = Some(Resize { what: ResizeWhat::Field(fid, 7), before: app.project.clone() });
        app.resize_to([1000.0, 0.0]);
        let f2 = &app.project.fields[&fid];
        assert!(f2.lo[0] < f2.hi[0]);
        // a text: eight handles; dragging the right edge sets a box the text wraps in
        let id = app.project.alloc();
        let style = TextStyle { font: TextFont::Mono, bold: true, italic: true, underline: true, color: Some([200, 0, 0]), ..Default::default() };
        app.project.texts.insert(id, FreeText { id, sheet, x: 50.0, y: 50.0, h: 2.5, text: "Pump room".into(), style, w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
        app.clear_selection();
        app.sel = Some(Sel::Text(id));
        let hs = app.selection_handles();
        assert_eq!(hs.len(), 8);
        let one_line = crate::render::free_text_layout(&app.project.texts[&id], "Pump room");
        assert_eq!(one_line.lines.len(), 1);
        app.resize = Some(Resize { what: ResizeWhat::Text(id, 3), before: app.project.clone() });
        app.resize_to([62.0, hs[3].1[1]]);
        let t = &app.project.texts[&id];
        assert!((t.x - 50.0).abs() < 1e-4 && (t.w - 12.5).abs() < 0.01 && t.h == 2.5, "{} {}", t.w, t.h);
        let wrapped = crate::render::free_text_layout(t, &t.text);
        assert_eq!(wrapped.lines.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["Pump", "room"]);
        assert_eq!(t.bh, 0.0, "a side handle leaves the height automatic");
        assert!(wrapped.hi[1] - wrapped.lo[1] >= 2.0 * 2.5 * 1.4 - 1e-3, "the box grows with the lines");
        // centred in the box: the lines' anchor is the box middle; bottom: the last line sits low
        let mut t2 = t.clone();
        t2.style.align = crate::model::Align::Center;
        t2.style.valign = crate::model::VAlign::Bottom;
        t2.bh = 20.0;
        let c = crate::render::free_text_layout(&t2, &t2.text);
        assert!((c.lines[0].0[0] - (c.lo[0] + c.hi[0] - 2.5 * 0.25) / 2.0).abs() < 1e-4);
        assert!(c.lines[1].0[1] > c.hi[1] - 2.5 * 1.4 && c.lines[1].0[1] < c.hi[1]);
        // a long word is split, a new line starts a paragraph
        let mut t3 = t.clone();
        t3.style = TextStyle::default();
        t3.text = "Motorschutzschalter\nX".into();
        t3.w = 10.0;
        let l3 = crate::render::free_text_layout(&t3, &t3.text);
        assert!(l3.lines.len() >= 3 && l3.lines.last().unwrap().1 == "X");
        assert!(l3.lines.iter().all(|l| crate::render::styled_text_width(&l.1, t3.h, &t3.style) <= 10.0 - 1.0));
        // the style survives saving and reaches the PDF (Courier, slanted, stroked, red, underlined)
        let back: crate::model::Project = serde_json::from_str(&serde_json::to_string(&app.project).unwrap()).unwrap();
        assert_eq!(back.texts[&id].style, style);
        app.refresh();
        let mut opts = crate::render::PdfOptions::default();
        opts.compress = false;
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf_sheets_with_options(&app.project, &app.derived, &[sheet], opts)).to_string();
        assert!(pdf.contains("/F14 ") && pdf.contains("/BaseFont /Courier-BoldOblique") && pdf.contains("0.784 0.000 0.000 rg"));
        // a plain text stores no style
        app.project.texts.get_mut(&id).unwrap().style = TextStyle::default();
        assert!(!serde_json::to_string(&app.project.texts[&id]).unwrap().contains("style"));
        // Format > Project Plot Frame
        let f = app.resolve_frame_by_name("DACI A3").expect("DACI A3");
        app.apply_project_frame(f);
        assert_eq!(app.project.frame.name, "DACI A3");
        assert_eq!(app.project.sheet_frame(sheet).name, "DACI A3");
    }
    #[test]
    fn batch_connection_wires_three_pins_at_once() {
        use crate::model::DocType;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        let sheet = app.project.add_sheet("99", "Batch", DocType::Schematic);
        app.cur_sheet = sheet;
        let name = app.lib.current_components().find(|c| c.gates.len() == 1 && c.gates[0].symbol == "MCB_3P_TM").expect("3P MCB").name.clone();
        let place = |app: &mut super::App, at: [f32; 2]| {
            assert!(app.project.import_component(&app.lib, &name, 1));
            let dev = app.project.create_device(&name, 1).unwrap();
            let gid = app.project.device_gates(dev)[0].id;
            let g = app.project.gates.get_mut(&gid).unwrap();
            g.sheet = Some(sheet);
            g.x = at[0];
            g.y = at[1];
            app.project.touch();
            app.refresh();
            gid
        };
        let top = place(&mut app, [100.0, 60.0]);
        let low = place(&mut app, [100.0, 120.0]);
        let pins_of = |app: &super::App, g: crate::model::Id| {
            let mut v: Vec<[f32; 2]> = app.gate_pin_positions(&app.project.gates[&g]).into_iter().map(|p| p.1).collect();
            v.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
            v
        };
        let (tp, lp) = (pins_of(&app, top), pins_of(&app, low));
        let (outs, ins) = (&tp[3..], &lp[..3]);
        // a window round the three outputs of the upper breaker
        let found = app.batch_pins_in([outs[0][0] - 2.0, outs[0][1] - 1.0], [outs[2][0] + 2.0, outs[2][1] + 1.0]);
        assert_eq!(found, outs.to_vec());
        assert!(crate::input::batch_row_is_horizontal(&found));
        app.wire_vfirst = true;
        // the lead goes to the first input of the lower one: the others land on the other two
        let lead = app.batch_lead(&[found[0]], ins[0]);
        let paths = app.batch_paths(&found, &lead);
        for (p, end) in paths.iter().zip(ins) {
            assert_eq!(p.last(), Some(end));
        }
        let (made, skipped) = app.project.add_batch_wires(sheet, &paths, "BK", "1.5");
        assert_eq!((made, skipped), (3, 0));
        app.refresh();
        for (a, b) in outs.iter().zip(ins) {
            assert!(app.net_at(*a).is_some() && app.net_at(*a) == app.net_at(*b));
        }
        assert_ne!(app.net_at(outs[0]), app.net_at(outs[1]));
    }
    #[test]
    fn scaling_a_wired_symbol_keeps_its_connections() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        // the first placed symbol with wires on its pins
        let gid = app.project.gates.values().filter(|g| g.sheet.is_some()).map(|g| g.id).find(|g| app.attached_nodes(*g).len() >= 2).expect("a wired symbol");
        let size = |app: &super::App| -> Vec<usize> {
            let mut v: Vec<usize> = app.derived.pins.iter().enumerate().filter(|(_, p)| p.gate == gid).map(|(i, _)| app.derived.potentials[app.derived.pot_of_pin[i]].pins.len()).collect();
            v.sort();
            v
        };
        let before = size(&app);
        assert!(before.iter().any(|n| *n > 1), "its pins are connected: {before:?}");
        app.rescale_gate(gid, 1.5);
        app.refresh();
        assert_eq!(app.project.gates[&gid].scale, 1.5);
        assert_eq!(size(&app), before);
    }
    #[test]
    fn copies_and_macros_keep_hidden_texts_and_scale() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        let gid = app.project.gates.values().find(|g| g.sheet.is_some()).unwrap().id;
        app.cur_sheet = app.project.gates[&gid].sheet.unwrap();
        {
            let g = app.project.gates.get_mut(&gid).unwrap();
            g.hidden.insert(0);
            g.scale = 2.0;
        }
        app.sel = Some(super::Sel::Gate(gid));
        app.extra_sel.clear();
        // as a macro
        let m = app.macro_from_selection("M", "").expect("macro");
        assert_eq!((m.items[0].hidden.iter().copied().collect::<Vec<_>>(), m.items[0].scale), (vec![0], 2.0));
        // as a copy, pasted elsewhere
        app.sel = Some(super::Sel::Gate(gid));
        assert!(app.copy_selection());
        assert_eq!((app.clipboard[0].hidden.len(), app.clipboard[0].scale), (1, 2.0));
        let n = app.project.gates.len();
        let items = app.clipboard.clone();
        app.paste_at([200.0, 150.0], &items);
        let new = app.project.gates.values().find(|g| g.id != gid && g.x == 200.0 + items[0].dx && g.y == 150.0 + items[0].dy).or_else(|| app.project.gates.values().filter(|g| g.id != gid).max_by_key(|g| g.id));
        assert!(app.project.gates.len() >= n);
        let new = new.unwrap();
        assert!(new.scale == 2.0 && new.hidden.contains(&0), "{:?} {}", new.hidden, new.scale);
    }
    #[test]
    fn pasted_devices_and_terminals_are_new_devices_in_the_area_where_they_land() {
        use crate::model::{CompKind, DocType};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        fn term(p: &crate::model::Project, d: &crate::model::Device) -> bool {
            p.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false)
        }
        let p = &app.project;
        // a device and two terminals of -X1 drawn on the same sheet
        let on = |sheet: u64, f: &dyn Fn(&crate::model::Device) -> bool| -> Vec<u64> {
            p.gates.values().filter(|g| g.sheet == Some(sheet) && p.devices.get(&g.device).map(|d| f(d)).unwrap_or(false)).map(|g| g.id).collect()
        };
        let sheet = p.sheets.iter().map(|s| s.id).find(|s| on(*s, &|d| d.name == "X1" && term(p, d)).len() >= 2 && on(*s, &|d| d.name.starts_with('K') && !term(p, d)).len() >= 1).expect("a sheet with -K and two -X1 terminals");
        let gk = on(sheet, &|d| d.name.starts_with('K') && !term(p, d))[0];
        let gt: Vec<u64> = on(sheet, &|d| d.name == "X1" && term(p, d)).into_iter().take(2).collect();
        app.cur_sheet = sheet;
        app.sel = Some(super::Sel::Gate(gk));
        app.extra_sel = gt.clone();
        assert!(app.copy_selection());
        let items = app.clipboard.clone();
        assert_eq!(items.len(), 3);
        // paste onto a new sheet with its own = and +
        let s = app.project.add_sheet("77", "Paste target", DocType::Schematic);
        let i = app.project.sheets.iter().position(|x| x.id == s).unwrap();
        app.project.sheets[i].hla = "P9".into();
        app.project.sheets[i].loc = "CAB9".into();
        app.cur_sheet = s;
        let before: Vec<u64> = app.project.devices.keys().copied().collect();
        app.paste_at([200.0, 150.0], &items);
        let new: Vec<crate::model::Device> = app.project.devices.values().filter(|d| !before.contains(&d.id)).cloned().collect();
        assert_eq!(new.len(), 3, "three new devices");
        assert!(new.iter().all(|d| d.hla == "P9" && d.loc == "CAB9"));
        let p = &app.project;
        let kn: Vec<String> = new.iter().filter(|d| !term(p, d)).map(|d| p.designation(d)).collect();
        assert_eq!(kn, vec!["=P9+CAB9-K1".to_string()]);
        // the two terminals go onto one new strip, numbered 1 and 2
        let mut tn: Vec<String> = new.iter().filter(|d| term(p, d)).map(|d| format!("{}:{}", p.designation(d), p.pin_name(d, 1))).collect();
        tn.sort();
        assert_eq!(tn, vec!["=P9+CAB9-X1:1".to_string(), "=P9+CAB9-X1:2".to_string()]);
        // pasted again on the same sheet: new designations, not repeats
        let before: Vec<u64> = app.project.devices.keys().copied().collect();
        app.paste_at([300.0, 150.0], &items);
        let p = &app.project;
        let mut again: Vec<String> = p.devices.values().filter(|d| !before.contains(&d.id)).map(|d| if term(p, d) { format!("{}:{}", p.designation(d), p.pin_name(d, 1)) } else { p.designation(d) }).collect();
        again.sort();
        assert_eq!(again, vec!["=P9+CAB9-K2".to_string(), "=P9+CAB9-X2:1".to_string(), "=P9+CAB9-X2:2".to_string()]);
    }

    #[test]
    fn designation_and_field_parts_are_separate_texts_stacked_loc_hla_name() {
        use crate::model::{FieldPart, TextType};
        use crate::render::{tag_part_slot, TagPart};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        // a device whose = and + differ from its sheet: +LOC, =HLA and -NAME are three texts,
        // stacked one under the other with the name where the symbol puts it
        let k = app.project.devices.values().find(|d| d.name == "K1").unwrap().id;
        let g = app.project.gates.values().find(|g| g.device == k && g.sheet.is_some()).unwrap().id;
        app.project.devices.get_mut(&k).unwrap().loc = "DOOR".into();
        app.project.devices.get_mut(&k).unwrap().hla = "DOL STARTER".into();
        app.project.touch();
        app.refresh();
        let texts = |app: &super::App| crate::render::gate_texts(&app.project, &app.derived, &app.project.gates[&g]);
        let ts = texts(&app);
        let name = ts.iter().find(|t| t.ttype == TextType::DeviceTag).unwrap();
        let hla = ts.iter().find(|t| t.ttype == TextType::Hla).unwrap();
        let loc = ts.iter().find(|t| t.ttype == TextType::Location).unwrap();
        assert_eq!((name.text.as_str(), hla.text.as_str(), loc.text.as_str()), ("-K1", "=DOL STARTER", "+DOOR"));
        assert!(loc.pos[1] < hla.pos[1] && hla.pos[1] < name.pos[1], "+LOC over =HLA over -NAME");
        assert_eq!((hla.slot, loc.slot), (tag_part_slot(name.slot, TagPart::Hla), tag_part_slot(name.slot, TagPart::Loc)));
        assert!(name.movable() && hla.movable() && loc.movable());
        // each is picked on its own
        app.cur_sheet = app.project.gates[&g].sheet.unwrap();
        let pick = |app: &super::App, t: &crate::render::GateText| {
            let (lo, hi) = t.bbox();
            app.hit_label([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0])
        };
        assert_eq!(pick(&app, hla), Some((g, hla.slot)));
        assert_eq!(pick(&app, loc), Some((g, loc.slot)));
        assert_eq!(pick(&app, name), Some((g, name.slot)));
        // the =HLA text alone moves; the others stay
        let (hslot, lslot, nslot) = (hla.slot, loc.slot, name.slot);
        let (h0, l0, n0) = (hla.pos, loc.pos, name.pos);
        app.project.gates.get_mut(&g).unwrap().text_moves.insert(hslot, [20.0, 0.0]);
        let ts = texts(&app);
        let at = |s: u32| ts.iter().find(|t| t.slot == s).unwrap().pos;
        assert_eq!((at(hslot), at(lslot), at(nslot)), ([h0[0] + 20.0, h0[1]], l0, n0));
        // F2 on the +LOC text: Text Properties of that text; its value is the device's location,
        // checked like Device Properties before OK / Apply
        app.sel = Some(super::Sel::Label(g, lslot));
        app.open_props_for_sel();
        assert_eq!(app.props, Some(super::Props::SymText(g, lslot)));
        let other = app.project.devices.values().find(|d| d.name == "Q1").unwrap().clone();
        let was = app.project.devices[&k].clone();
        {
            let d = app.project.devices.get_mut(&k).unwrap();
            d.name = other.name.clone();
            d.hla = other.hla.clone();
            d.loc = other.loc.clone();
        }
        assert!(app.props_blocker(super::Props::SymText(g, lslot)).is_some(), "a designation in use is refused here too");
        app.project.devices.insert(k, was);
        app.props = None;
        // the format bar's look on one symbol text only
        app.project.gates.get_mut(&g).unwrap().text_fmt.insert(hslot, crate::model::SymTextFmt { h: 4.0, align: None, style: crate::model::TextStyle { bold: true, ..Default::default() } });
        let ts = texts(&app);
        let hl = ts.iter().find(|t| t.slot == hslot).unwrap();
        assert_eq!(hl.h, 4.0);
        assert!(hl.style.map(|s| s.bold).unwrap_or(false));
        assert!(ts.iter().find(|t| t.slot == nslot).unwrap().style.is_none());
        // deleting the =HLA text leaves the name and +LOC
        app.sel = Some(super::Sel::Label(g, hslot));
        app.delete_selected();
        let ts = texts(&app);
        assert!(ts.iter().all(|t| t.slot != hslot) && ts.iter().any(|t| t.slot == lslot) && ts.iter().any(|t| t.slot == nslot));
        // a signal reference keeps one text
        if let Some(sr) = app.project.gates.values().find(|g| g.sheet.is_some() && app.project.devices.get(&g.device).and_then(|d| app.project.device_comp(d)).map(|c| c.kind == crate::model::CompKind::SignalRef).unwrap_or(false)) {
            for t in crate::render::gate_texts(&app.project, &app.derived, sr) {
                assert!(!matches!(t.ttype, TextType::Hla | TextType::Location), "{}", t.text);
            }
        }

        // a field's +LOC, =HLA and name: three texts of their own, stacked in that order
        let fid = *app.project.fields.keys().next().unwrap();
        let sheet = app.project.fields[&fid].sheet;
        {
            let f = app.project.fields.get_mut(&fid).unwrap();
            f.loc = "DOOR".into();
            f.hla = "DOL STARTER".into();
            f.text = "Panel door".into();
        }
        app.project.touch();
        let part = |app: &super::App, p: FieldPart| app.project.texts.values().find(|t| t.field == Some(fid) && t.field_part == p).map(|t| t.id);
        let (tl, th, tn) = (part(&app, FieldPart::Loc).unwrap(), part(&app, FieldPart::Hla).unwrap(), part(&app, FieldPart::Name).unwrap());
        assert_eq!(app.project.texts.values().filter(|t| t.field == Some(fid)).count(), 3);
        let s = |app: &super::App, id| crate::render::free_text_string(&app.project, &app.project.texts[&id]);
        assert_eq!((s(&app, tl), s(&app, th), s(&app, tn)), ("+DOOR".to_string(), "=DOL STARTER".to_string(), "Panel door".to_string()));
        let y = |app: &super::App, id: Id| app.project.texts[&id].y;
        assert!(y(&app, tl) < y(&app, th) && y(&app, th) < y(&app, tn));
        // each is picked alone
        app.cur_sheet = sheet;
        for id in [tl, th, tn] {
            let t = &app.project.texts[&id];
            let (lo, hi) = crate::input::text_box(&app.project, t);
            assert_eq!(app.hit([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]), Some(super::Sel::Text(id)));
        }
        // the name wraps in a narrow box and moves alone
        app.project.texts.get_mut(&tn).unwrap().w = 12.0;
        let lay = crate::render::free_text_layout(&app.project.texts[&tn], &s(&app, tn));
        assert!(lay.lines.len() > 1, "the name wraps: {:?}", lay.lines);
        let (x0, yl) = (app.project.texts[&tn].x, y(&app, tl));
        app.project.move_selection(sheet, &[], &[], &[tn], &[], [10.0, 5.0], 0.0);
        assert_eq!((app.project.texts[&tn].x, y(&app, tl)), (x0 + 10.0, yl));
        // moving the field takes all three along
        app.project.move_selection(sheet, &[], &[], &[], &[fid], [4.0, 0.0], 0.0);
        assert_eq!(app.project.texts[&tn].x, x0 + 14.0);
        // F2 on the =HLA text edits the field's =
        app.sel = Some(super::Sel::Text(th));
        app.open_props_for_sel();
        assert_eq!(app.props, Some(super::Props::Text(th)));
        app.props = None;
        // deleting the =HLA text alone hides it only; Field Properties shows it again
        app.delete_selected();
        app.project.touch();
        assert!(part(&app, FieldPart::Hla).is_none() && part(&app, FieldPart::Loc).is_some() && part(&app, FieldPart::Name).is_some());
        app.project.fields.get_mut(&fid).unwrap().hide_texts = 0;
        app.project.touch();
        assert!(part(&app, FieldPart::Hla).is_some());
        // the field goes with all its texts; undo brings them back
        app.sel = Some(super::Sel::Field(fid));
        app.delete_selected();
        app.project.touch();
        assert!(app.project.texts.values().all(|t| t.field != Some(fid)));
        app.do_undo();
        assert_eq!(app.project.texts.values().filter(|t| t.field == Some(fid)).count(), 3);
        // a copied sheet's field keeps its texts where they were put
        let off = {
            let (f, t) = (&app.project.fields[&fid], &app.project.texts[&part(&app, FieldPart::Name).unwrap()]);
            [t.x - f.lo[0], t.y - f.lo[1]]
        };
        let new = app.copy_sheets(&[sheet]).unwrap()[0];
        app.project.touch();
        let nf = app.project.fields.values().find(|f| f.sheet == new && f.text == "Panel door").unwrap();
        let nl: Vec<_> = app.project.texts.values().filter(|t| t.field == Some(nf.id)).collect();
        assert_eq!(nl.len(), 3);
        let nn = nl.iter().find(|t| t.field_part == FieldPart::Name).unwrap();
        assert_eq!([nn.x - nf.lo[0], nn.y - nf.lo[1]], off);
    }

    #[test]
    fn f2_types_over_a_text_in_place_and_text_properties_formats_it() {
        use crate::model::{FieldPart, TextType};
        use crate::textedit::{InlineEdit, TextTarget};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        let k = app.project.devices.values().find(|d| d.name == "K1").unwrap().id;
        let g = app.project.gates.values().find(|g| g.device == k && g.sheet.is_some()).unwrap().id;
        app.cur_sheet = app.project.gates[&g].sheet.unwrap();
        let slot_of = |app: &super::App, tt: TextType| crate::render::gate_texts(&app.project, &app.derived, &app.project.gates[&g]).into_iter().find(|t| t.ttype == tt).map(|t| t.slot);
        let name = slot_of(&app, TextType::DeviceTag).unwrap();
        // F2 on a text means typing over it (a text target), on a symbol its properties
        assert_eq!(TextTarget::of(super::Sel::Label(g, name)), Some(TextTarget::Sym(g, name)));
        assert_eq!(TextTarget::of(super::Sel::Gate(g)), None);
        app.start_inline_edit(TextTarget::Sym(g, name));
        let ed = app.inline_edit.clone().expect("editing in place");
        assert_eq!(ed.buf, "-K1", "the text as it is drawn");
        // a designation used at this =/+ stays in the editor with the reason; nothing changes
        let undo = app.undo.len();
        let taken = InlineEdit { buf: "-Q1".into(), ..ed.clone() };
        assert!(app.commit_inline(&taken).is_err());
        assert_eq!((app.project.devices[&k].name.as_str(), app.undo.len()), ("K1", undo));
        // a free one is kept, sign or not, as one undo step
        assert!(app.commit_inline(&InlineEdit { buf: "-K9".into(), ..ed.clone() }).is_ok());
        assert_eq!((app.project.devices[&k].name.as_str(), app.undo.len()), ("K9", undo + 1));
        app.do_undo();
        assert_eq!(app.project.devices[&k].name, "K1");
        // the =HLA line of the designation: typed with its sign, stored without
        app.project.devices.get_mut(&k).unwrap().hla = "A1".into();
        app.project.touch();
        app.refresh();
        let hla = slot_of(&app, TextType::Hla).unwrap();
        app.start_inline_edit(TextTarget::Sym(g, hla));
        let ed = app.inline_edit.clone().unwrap();
        assert_eq!(ed.buf, "=A1");
        assert!(app.commit_inline(&InlineEdit { buf: "=A2".into(), ..ed }).is_ok());
        assert_eq!(app.project.devices[&k].hla, "A2");
        // a worked-out text (cross-reference, part number) is not typed over
        app.refresh();
        if let Some(r) = crate::render::gate_texts(&app.project, &app.derived, &app.project.gates[&g]).into_iter().find(|t| matches!(t.ttype, TextType::RefToMaster | TextType::RefToSlave | TextType::ComponentCode)) {
            app.inline_edit = None;
            app.start_inline_edit(TextTarget::Sym(g, r.slot));
            assert!(app.inline_edit.is_none());
        }
        // a free text and a field's + text
        let sheet = app.cur_sheet;
        let tid = app.project.alloc();
        app.project.texts.insert(tid, crate::model::FreeText { id: tid, sheet, x: 30.0, y: 30.0, h: 2.5, text: "Note".into(), style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
        app.start_inline_edit(TextTarget::Free(tid));
        let ed = app.inline_edit.clone().unwrap();
        assert!(ed.multiline);
        assert!(app.commit_inline(&InlineEdit { buf: "Two\nlines".into(), ..ed }).is_ok());
        assert_eq!(app.project.texts[&tid].text, "Two\nlines");
        if let Some(ft) = app.project.texts.values().find(|t| t.sheet == sheet && t.field_part == FieldPart::Loc && t.field.is_some()).map(|t| t.id) {
            let fid = app.project.texts[&ft].field.unwrap();
            app.start_inline_edit(TextTarget::Free(ft));
            let ed = app.inline_edit.clone().unwrap();
            assert!(app.commit_inline(&InlineEdit { buf: "+DOOR".into(), ..ed }).is_ok());
            assert_eq!(app.project.fields[&fid].loc, "DOOR");
        }

        // Text Properties' format: bold 3.5 mm on one designation, then on all of them on the sheet
        let mut look = app.text_look(TextTarget::Sym(g, name)).unwrap();
        look.style.bold = true;
        look.h = 3.5;
        app.set_text_look(TextTarget::Sym(g, name), &look, false);
        let gt = crate::render::gate_texts(&app.project, &app.derived, &app.project.gates[&g]).into_iter().find(|t| t.slot == name).unwrap();
        assert!(gt.style.unwrap().bold && gt.h == 3.5);
        let (all, what) = app.same_kind_texts(TextTarget::Sym(g, name), false);
        assert_eq!(what, "device designations");
        assert!(all.len() > 1);
        for t in &all {
            let cur = app.text_look(*t).unwrap();
            app.set_text_look(*t, &crate::textedit::TextLook { style: look.style, h: look.h, ..cur }, false);
        }
        for t in all {
            let l = app.text_look(t).unwrap();
            assert!(l.style.bold && l.h == 3.5, "{t:?}");
        }
        // moved and turned from Text Properties' place fields, and back
        let mut l = app.text_look(TextTarget::Sym(g, name)).unwrap();
        l.at = [3.0, -2.0];
        l.vertical = true;
        app.set_text_look(TextTarget::Sym(g, name), &l, true);
        assert_eq!(app.project.gates[&g].text_moves.get(&name), Some(&[3.0, -2.0]));
        assert!(app.project.gates[&g].text_turns.contains_key(&name));
        l.at = [0.0, 0.0];
        l.vertical = false;
        app.set_text_look(TextTarget::Sym(g, name), &l, true);
        assert!(!app.project.gates[&g].text_moves.contains_key(&name) && !app.project.gates[&g].text_turns.contains_key(&name));
    }

    #[test]
    fn properties_edits_reach_the_project_only_on_ok_or_apply() {
        use super::Props;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        let id = *app.project.devices.keys().next().unwrap();
        let before = app.project.devices[&id].function.clone();
        let undo = app.undo.len();
        // the dialog opens on a draft
        app.props = Some(Props::Device(id));
        app.props_base = Some((Props::Device(id), app.project.clone()));
        app.props_draft = Some(app.project.clone());
        // a field edit (with the undo step a field takes) goes into the draft only
        app.with_props_draft(|a| {
            a.checkpoint();
            a.project.devices.get_mut(&id).unwrap().function = "edited".into();
            a.project.touch();
        });
        assert_eq!(app.project.devices[&id].function, before, "the drawing's project is untouched");
        assert_eq!(app.undo.len(), undo, "no undo step yet");
        // Apply: one undo step, the project has the edit, the dialog stays on the new state
        app.commit_props_draft(Props::Device(id));
        assert_eq!(app.project.devices[&id].function, "edited");
        assert_eq!(app.undo.len(), undo + 1);
        // a second Apply with nothing changed adds no step
        app.commit_props_draft(Props::Device(id));
        assert_eq!(app.undo.len(), undo + 1);
        // an edit then Cancel: dropping the draft leaves the project as applied
        app.with_props_draft(|a| {
            a.project.devices.get_mut(&id).unwrap().function = "cancelled".into();
            a.project.touch();
        });
        app.props = None;
        app.props_draft = None;
        app.props_base = None;
        assert_eq!(app.project.devices[&id].function, "edited");
        // undo of the Apply restores the old text
        app.do_undo();
        assert_eq!(app.project.devices[&id].function, before);
    }

    #[test]
    fn s1_s2_a_designation_used_at_the_same_area_is_refused_whatever_its_case() {
        use crate::model::CompKind;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        fn kind(p: &crate::model::Project, d: &crate::model::Device) -> Option<CompKind> {
            p.device_comp(d).map(|c| c.kind)
        }
        let p = &app.project;
        // two plain devices at one =/+
        let (a, b) = {
            let devs: Vec<&crate::model::Device> = p.devices.values().filter(|d| kind(p, d) == Some(CompKind::Device)).collect();
            let a = devs[0];
            let b = devs.iter().find(|o| o.id != a.id && o.hla == a.hla && o.loc == a.loc).expect("two devices in one area");
            (a.clone(), (*b).clone())
        };
        // S1: the Device tab writes the name as typed; OK and Apply wait while it repeats another
        app.props = Some(super::Props::Device(b.id));
        app.project.devices.get_mut(&b.id).unwrap().name = a.name.clone();
        assert!(app.props_blocker(super::Props::Device(b.id)).is_some(), "exact duplicate");
        // S2: the same name in another case is the same designation
        app.project.devices.get_mut(&b.id).unwrap().name = a.name.to_lowercase();
        assert!(app.props_blocker(super::Props::Device(b.id)).is_some(), "case-only duplicate");
        app.project.touch();
        app.refresh();
        assert!(app.derived.checks.iter().any(|c| c.severity == crate::engine::Severity::Error && c.text.starts_with("Device designation") && c.text.ends_with("is used 2 times")), "Verify reports it");
        app.project.devices.get_mut(&b.id).unwrap().name = "Z99".into();
        assert!(app.props_blocker(super::Props::Device(b.id)).is_none());
        // F2 / tree rename and the area rule ignore case too
        let lower = a.name.to_lowercase();
        assert!(app.project.rename_device(b.id, &lower).is_err());
        assert!(app.project.rename_device(b.id, "Z98").is_ok());
        // a device moved to a =/+ where its name exists in another case gets the next free name
        let mut c = app.project.devices[&b.id].clone();
        c.name = lower.clone();
        app.project.devices.insert(c.id, c.clone());
        app.project.assign_area(c.id, "QQ", &a.loc);
        app.project.assign_area(c.id, &a.hla, &a.loc);
        let now = &app.project.devices[&c.id];
        assert!(!now.name.eq_ignore_ascii_case(&a.name), "renamed on the way in: {}", now.name);
        // signal references share names on purpose
        let p = &app.project;
        let refs: Vec<&crate::model::Device> = p.devices.values().filter(|d| kind(p, d) == Some(CompKind::SignalRef)).collect();
        if let Some(r) = refs.iter().find(|r| refs.iter().any(|o| o.id != r.id && o.name == r.name)) {
            assert!(app.props_blocker(super::Props::Device(r.id)).is_none());
        }
    }

    #[test]
    fn paste_extended_gives_typed_names_and_area_and_is_one_undo_step() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        let p = &app.project;
        // a -K device and two terminals of one strip on the same sheet
        let on = |sheet: u64, f: &dyn Fn(&crate::model::Device) -> bool| -> Vec<u64> {
            p.gates.values().filter(|g| g.sheet == Some(sheet) && p.devices.get(&g.device).map(|d| f(d)).unwrap_or(false)).map(|g| g.id).collect()
        };
        let sheet = p.sheets.iter().map(|s| s.id).find(|s| on(*s, &|d| d.name == "X1" && p.is_terminal(d)).len() >= 2 && !on(*s, &|d| d.name.starts_with('K')).is_empty()).expect("sheet");
        let gk = on(sheet, &|d| d.name.starts_with('K'))[0];
        let gt: Vec<u64> = on(sheet, &|d| d.name == "X1" && p.is_terminal(d)).into_iter().take(2).collect();
        app.cur_sheet = sheet;
        app.sel = Some(super::Sel::Gate(gk));
        app.extra_sel = gt;
        assert!(app.copy_selection());
        app.open_paste_extended();
        let mut ext = app.paste_ext_dlg.take().expect("dialog");
        assert_eq!(ext.rows.len(), 2, "one row for -K, one for the strip: {:?}", ext.rows);
        for r in ext.rows.iter_mut() {
            r.2 = if r.1.contains("(strip)") { "X77".into() } else { "K77".into() };
        }
        ext.hla = "=P5".into();
        ext.loc = "+CAB5".into();
        app.start_paste_extended(ext);
        let super::Tool::Paste { items } = app.tool.clone() else { panic!("paste tool") };
        let undo = app.undo.len();
        let before: Vec<u64> = app.project.devices.keys().copied().collect();
        app.paste_at([250.0, 150.0], &items);
        assert_eq!(app.undo.len(), undo + 1, "one undo step");
        assert!(app.paste_ext.is_none(), "only for this paste");
        let p = &app.project;
        let mut got: Vec<String> = p.devices.values().filter(|d| !before.contains(&d.id)).map(|d| p.designation(d)).collect();
        got.sort();
        assert_eq!(got, vec!["=P5+CAB5-K77".to_string(), "=P5+CAB5-X77".into(), "=P5+CAB5-X77".into()]);
        // a name already in use there is not taken: the next free one is
        app.open_paste_extended();
        let mut ext = app.paste_ext_dlg.take().unwrap();
        for r in ext.rows.iter_mut().filter(|r| !r.1.contains("(strip)")) {
            r.2 = "K77".into();
        }
        ext.hla = "P5".into();
        ext.loc = "CAB5".into();
        app.start_paste_extended(ext);
        let before: Vec<u64> = app.project.devices.keys().copied().collect();
        app.paste_at([350.0, 150.0], &items);
        let p = &app.project;
        let k: Vec<String> = p.devices.values().filter(|d| !before.contains(&d.id) && !p.is_terminal(d)).map(|d| p.designation(d)).collect();
        assert_eq!(k.len(), 1);
        assert_ne!(k[0], "=P5+CAB5-K77");
        // undo takes the last paste away in one step
        let n = app.project.devices.len();
        app.do_undo();
        assert_eq!(app.project.devices.len(), n - 3);
    }

    #[test]
    fn a_strip_is_one_component_type_changed_by_component_or_article_number() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        let x1: Vec<u64> = app.project.devices.values().filter(|d| d.name == "X1" && app.project.is_terminal(d)).map(|d| d.id).collect();
        assert!(x1.len() >= 2);
        // by component name: every terminal of the strip
        app.replace_component_in_table(&x1, "TB-2.5-BU", false);
        assert!(x1.iter().all(|i| app.project.devices[i].component == "TB-2.5-BU"));
        // by article number: back to the grey terminal
        app.replace_component_in_table(&x1, "OL-TB25-GY", true);
        assert!(x1.iter().all(|i| app.project.devices[i].component == "TB-2.5-GY"));
        // a device component is refused for a strip
        app.replace_component_in_table(&x1, "CTR-09-24DC", false);
        assert!(x1.iter().all(|i| app.project.devices[i].component == "TB-2.5-GY"));
        // the parts list names the strip once, its terminals still counted
        let bom = crate::reports::bom(&app.project);
        let row = bom.rows.iter().find(|r| r[2] == "OL-TB25-GY").expect("terminal row");
        assert!(row[7].split(", ").any(|n| n.ends_with("-X1")) && !row[7].contains(':'), "{row:?}");
        let n_gy = app.project.devices.values().filter(|d| d.component == "TB-2.5-GY" && !d.no_bom).count();
        assert_eq!(row[1], n_gy.to_string());
        app.project.settings.bom_layout = crate::model::BomLayout::Template;
        let rows = crate::listpages::bom_template_rows(&app.project);
        let t = rows.iter().find(|r| r.len() == 6 && r[2] == "OL-TB25-GY").expect("template terminal row");
        assert!(!t[5].contains(':'), "{t:?}");
        assert_eq!(t[1], n_gy.to_string());
    }

    #[test]
    fn renaming_a_strip_renames_every_terminal_and_f2_renames_a_device() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        let x1: Vec<u64> = app.project.devices.values().filter(|d| d.name == "X1" && d.hla.is_empty() && app.project.is_terminal(d)).map(|d| d.id).collect();
        assert!(x1.len() >= 2);
        // one terminal of -X1 not placed: still part of the strip
        let unplaced = x1[x1.len() - 1];
        for g in app.project.gates.values_mut().filter(|g| g.device == unplaced) {
            g.sheet = None;
        }
        app.rename_whole_strip(x1[0], "X7");
        assert!(x1.iter().all(|i| app.project.devices[i].name == "X7"), "every terminal follows");
        assert!(app.project.strips.values().any(|s| s.name == "X7") && !app.project.strips.values().any(|s| s.name == "X1" && s.hla.is_empty() && s.loc == app.project.devices[&x1[0]].loc));
        // a name already used there is refused
        let other = app.project.devices.values().find(|d| !app.project.is_terminal(d) && app.project.device_comp(d).map(|c| c.kind) != Some(crate::model::CompKind::SignalRef) && d.hla == app.project.devices[&x1[0]].hla && d.loc == app.project.devices[&x1[0]].loc).map(|d| d.name.clone());
        if let Some(n) = other {
            app.rename_whole_strip(x1[0], &n);
            assert!(x1.iter().all(|i| app.project.devices[i].name == "X7"));
        }
        // F2 in the Devices tree on a device
        let k = app.project.devices.values().find(|d| d.name == "K1").unwrap().id;
        app.finish_tree_rename(super::TreeRename::Device(k), Some("K9".into()));
        assert_eq!(app.project.devices[&k].name, "K9");
        app.do_undo();
        assert_eq!(app.project.devices[&k].name, "K1", "one undo step");
    }

    #[test]
    fn signal_references_take_the_signal_and_connect_to_each_other() {
        use crate::engine::{self, SigDir};
        use crate::model::DocType;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        app.refresh();
        let fixed_before: Vec<String> = app.project.devices.values().filter(|d| engine::sig_dir(&app.project, d).is_some()).map(|d| d.name.clone()).collect();
        let s1 = app.project.add_sheet("98", "Signals out", DocType::Schematic);
        let s2 = app.project.add_sheet("99", "Signals in", DocType::Schematic);
        let place = |app: &mut super::App, comp: &str, sheet: crate::model::Id, at: [f32; 2]| {
            assert!(app.project.import_component(&app.lib, comp, 1), "{comp}");
            let dev = app.project.create_device(comp, 1).unwrap();
            let gid = app.project.device_gates(dev)[0].id;
            let g = app.project.gates.get_mut(&gid).unwrap();
            g.sheet = Some(sheet);
            g.x = at[0];
            g.y = at[1];
            app.project.touch();
            app.refresh();
            (dev, app.gate_pin_positions(&app.project.gates[&gid].clone())[0].1)
        };
        // a TO reference has no name until it is connected
        let (to, to_pin) = place(&mut app, "SIG-OUT", s1, [100.0, 60.0]);
        assert_eq!(engine::sig_dir(&app.project, &app.project.devices[&to]), Some(SigDir::To));
        assert!(app.project.devices[&to].name.is_empty());
        // connected to a numbered wire it takes the wire's signal
        let ids = app.project.add_wire_path(s1, &[[to_pin[0] - 40.0, to_pin[1]], to_pin]);
        for w in &ids {
            let d = engine::compute(&app.project);
            for k in d.conductors_of_wire.get(w).cloned().unwrap_or_default() {
                engine::set_conductor_number(&mut app.project, &d, k, "W7").unwrap();
            }
        }
        app.project.touch();
        app.refresh();
        assert_eq!(app.project.devices[&to].name, "W7");
        // a FROM reference on the next page lists it under Connect to, with its page
        let (from, from_pin) = place(&mut app, "SIG-IN", s2, [60.0, 60.0]);
        let cands = engine::sig_connect_candidates(&app.project, from, true);
        assert_eq!(cands.len(), 1, "{cands:?}");
        assert_eq!(cands[0].0, to);
        assert!(cands[0].1.starts_with("W7"), "{}", cands[0].1);
        assert!(engine::connect_sig_refs(&mut app.project, from, to));
        app.refresh();
        assert_eq!(app.project.devices[&from].name, "W7");
        let pot = |app: &super::App, dev: crate::model::Id| {
            let i = app.derived.pins.iter().position(|p| p.device == dev).unwrap();
            app.derived.pot_of_pin[i]
        };
        assert_eq!(pot(&app, from), pot(&app, to));
        let _ = from_pin;
        // paired now: neither is offered any more; a renumbered wire renames both
        assert!(engine::sig_connect_candidates(&app.project, from, true).is_empty());
        for w in &ids {
            let d = engine::compute(&app.project);
            for k in d.conductors_of_wire.get(w).cloned().unwrap_or_default() {
                engine::set_conductor_number(&mut app.project, &d, k, "W12").unwrap();
            }
        }
        app.project.touch();
        app.refresh();
        assert_eq!((app.project.devices[&to].name.as_str(), app.project.devices[&from].name.as_str()), ("W12", "W12"));
        // a TO on an unnumbered connection gets a new name of its own
        let (to2, to2_pin) = place(&mut app, "SIG-OUT", s1, [100.0, 100.0]);
        app.project.add_wire_path(s1, &[[to2_pin[0] - 40.0, to2_pin[1]], to2_pin]);
        app.project.touch();
        app.refresh();
        let n2 = app.project.devices[&to2].name.clone();
        assert!(n2.starts_with('S') && n2 != "W12", "{n2}");
        // references named by hand keep their names
        let fixed_after: Vec<String> = app.project.devices.values().filter(|d| engine::sig_dir(&app.project, d).is_some() && !d.sig_auto).map(|d| d.name.clone()).collect();
        assert_eq!(fixed_before, fixed_after);
    }
    /// A project of named sheets under one =HLA (helper of the U23 tests).
    fn group_project(names: &[&str]) -> crate::model::Project {
        let mut p = crate::model::Project::new("t");
        for n in names {
            p.add_sheet(n, "x", crate::model::DocType::Schematic);
            p.sheets.last_mut().unwrap().hla = "E01".into();
        }
        p
    }

    fn sheet_names(p: &crate::model::Project) -> Vec<String> {
        p.sheets.iter().map(|s| s.name.clone()).collect()
    }

    #[test]
    fn a_sheet_code_set_in_sheet_properties_moves_the_sheet_into_that_group_with_the_next_number() {
        use super::Props;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = group_project(&["AC1", "AC2", "B1", "5"]);
        let five = app.project.sheets[3].id;
        app.props_base = Some((Props::Sheet(five), app.project.clone()));
        app.project.sheets[3].document = "AC".into();
        app.sheet_area_follow(Props::Sheet(five));
        assert_eq!(sheet_names(&app.project), ["AC1", "AC2", "AC3", "B1"], "named AC3, behind AC2");
        assert_eq!(app.project.document_page(five), (3, 3, "-"));
    }

    #[test]
    fn renumbering_numbers_each_sheet_group_on_its_own() {
        let mut p = group_project(&["AC1", "AC5", "B2", "AC7", "3", "9"]);
        let all: Vec<crate::model::Id> = p.sheets.iter().map(|s| s.id).collect();
        p.renumber_sheets(&all, 1).unwrap();
        assert_eq!(sheet_names(&p), ["AC1", "AC2", "B1", "AC3", "1", "2"]);
        // one group from its folder: only that group, from the start asked for
        let mut q = group_project(&["TP.3", "TP.7", "5"]);
        let tp: Vec<crate::model::Id> = q.sheets[..2].iter().map(|s| s.id).collect();
        q.renumber_sheets(&tp, 1).unwrap();
        assert_eq!(sheet_names(&q), ["TP.1", "TP.2", "5"], "the group's separator is kept");
    }

    #[test]
    fn a_new_sheet_from_a_sheet_group_takes_the_next_number_at_the_group_end() {
        let mut p = group_project(&["AC1", "AC2", "B1"]);
        p.sheets[1].loc = "CAB".into();
        let id = p.add_group_sheet(p.sheets[0].id).unwrap();
        assert_eq!(sheet_names(&p), ["AC1", "AC2", "AC3", "B1"]);
        let s = p.sheet(id).unwrap();
        assert_eq!((s.hla.as_str(), s.loc.as_str()), ("E01", "CAB"), "= and + of the group's last sheet");
    }

    #[test]
    fn dragging_a_sheet_group_moves_all_its_sheets_and_a_dropped_sheet_joins_a_group() {
        use crate::trees::SheetDrop;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = group_project(&["B1", "B2", "AC1", "AC2", "7"]);
        let id = |app: &super::App, n: &str| app.project.sheets.iter().find(|s| s.name == n).unwrap().id;
        let areas = std::collections::HashMap::new();
        // the AC group dropped on B1 (or the B folder): in front of the B group
        let ac = vec![id(&app, "AC1"), id(&app, "AC2")];
        app.drop_sheet_group(ac, SheetDrop::Sheet(id(&app, "B2")), &areas);
        assert_eq!(sheet_names(&app.project), ["AC1", "AC2", "B1", "B2", "7"]);
        // sheet 7 dropped on the AC folder joins the group as AC3
        let mut areas = std::collections::HashMap::new();
        areas.insert("hE01d|AC".to_string(), ("E01".to_string(), None));
        app.drop_sheets(vec![id(&app, "7")], SheetDrop::Folder("hE01d|AC".into()), &areas);
        assert_eq!(sheet_names(&app.project), ["AC1", "AC2", "AC3", "B1", "B2"]);
        // dropped in among another group's sheets: it joins that group there
        app.drop_sheets(vec![id(&app, "AC3")], SheetDrop::Sheet(id(&app, "B2")), &areas);
        assert_eq!(sheet_names(&app.project), ["AC1", "AC2", "B1", "B3", "B2"]);
    }

    #[test]
    fn f2_in_the_sheets_or_devices_tree_renames_the_picked_item_there() {
        use super::{LeftTab, TreePick, TreeRename};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let s = app.project.sheets[0].id;
        let other = app.project.sheets[1].name.clone();
        app.tree_focus = true;
        app.left_tab = LeftTab::Sheet;
        app.sheet_sel = [s].into_iter().collect();
        assert!(app.start_tree_rename(&ctx));
        assert_eq!(app.tree_rename, Some(TreeRename::Sheet(s)));
        app.finish_tree_rename(TreeRename::Sheet(s), Some("NEW".into()));
        assert_eq!(app.project.sheet(s).unwrap().name, "NEW");
        assert_eq!(app.tree_rename, None);
        // a name another sheet has is refused; Esc keeps the name
        app.finish_tree_rename(TreeRename::Sheet(s), Some(other));
        assert_eq!(app.project.sheet(s).unwrap().name, "NEW");
        app.finish_tree_rename(TreeRename::Sheet(s), None);
        assert_eq!(app.project.sheet(s).unwrap().name, "NEW");
        // a device picked in the Devices tree
        let dev = *app.project.devices.values().find(|d| !app.project.is_terminal(d)).map(|d| &d.id).unwrap();
        app.left_tab = LeftTab::Devices;
        app.tree_pick = Some(TreePick::Device(dev));
        assert!(app.start_tree_rename(&ctx));
        assert_eq!(app.tree_rename, Some(TreeRename::Device(dev)));
        app.finish_tree_rename(TreeRename::Device(dev), Some("K99".into()));
        assert_eq!(app.project.devices[&dev].name, "K99");
    }

    #[test]
    fn f2_on_an_hla_folder_renames_only_what_has_exactly_that_hla() {
        use super::{LeftTab, TreeRename};
        use crate::model::{DocType, Field};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let p = &mut app.project;
        let s1 = p.add_sheet("1", "x", DocType::Schematic);
        let s2 = p.add_sheet("2", "x", DocType::Schematic);
        p.sheets.iter_mut().for_each(|s| if s.id == s1 || s.id == s2 { s.hla = if s.id == s1 { "A1".into() } else { "B1".into() }; s.loc = "CAB".into() });
        let ids: Vec<crate::model::Id> = p.devices.keys().copied().take(3).collect();
        let (own, field_dev, other) = (ids[0], ids[1], ids[2]);
        for (id, h) in [(own, "A1"), (field_dev, "F9"), (other, "B1")] {
            let d = p.devices.get_mut(&id).unwrap();
            d.hla = h.into();
            d.loc = "CAB".into();
        }
        let f = p.alloc();
        let fld: Field = serde_json::from_str(&format!("{{\"id\":{f},\"sheet\":{s1},\"lo\":[0,0],\"hi\":[10,10],\"hla\":\"F9\",\"loc\":\"CAB\"}}")).unwrap();
        p.fields.insert(f, fld);
        // F2 on the =A1 folder of the Sheets tree
        app.tree_focus = true;
        app.left_tab = LeftTab::Sheet;
        app.tree_folder = Some((LeftTab::Sheet, "A1".into(), None));
        assert!(app.start_tree_rename(&ctx));
        assert_eq!(app.tree_rename, Some(TreeRename::Hla("A1".into())));
        app.finish_tree_rename(TreeRename::Hla("A1".into()), Some("A2".into()));
        let p = &app.project;
        assert_eq!(p.sheet(s1).unwrap().hla, "A2");
        assert_eq!(p.devices[&own].hla, "A2", "a device with exactly =A1 follows");
        assert_eq!(p.devices[&field_dev].hla, "F9", "a device with an = of its own (a field's) keeps it");
        assert_eq!((p.sheet(s2).unwrap().hla.as_str(), p.devices[&other].hla.as_str()), ("B1", "B1"));
        assert_eq!(p.fields[&f].hla, "F9");
        // +LOC folder of the Devices tree: only =A2 +CAB takes the new +
        app.finish_tree_rename(TreeRename::Loc("A2".into(), "CAB".into()), Some("CAB2".into()));
        let p = &app.project;
        assert_eq!((p.sheet(s1).unwrap().loc.as_str(), p.devices[&own].loc.as_str()), ("CAB2", "CAB2"));
        assert_eq!((p.devices[&field_dev].loc.as_str(), p.devices[&other].loc.as_str()), ("CAB", "CAB"));
    }

    #[test]
    fn tree_control_properties_from_a_tree_menu_opens_the_dialog() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        ctx.data_mut(|m| m.insert_temp(eframe::egui::Id::unique(crate::trees::TREE_PROPS_REQ), true));
        let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
            let c = ui.ctx().clone();
            app.tree_props_window(&c);
        });
        out.textures_delta.clear();
        assert!(app.tree_props);
    }

    #[test]
    fn the_sheets_tree_groups_sheets_by_sheet_code_under_their_hla() {
        use crate::model::{DocType, Project};
        let mut p = Project::new("t");
        let add = |p: &mut Project, name: &str, hla: &str| {
            let id = p.add_sheet(name, "x", DocType::Schematic);
            p.sheets.last_mut().unwrap().hla = hla.into();
            id
        };
        let c = add(&mut p, "A1", "");
        let r1 = add(&mut p, "RA1", "E01");
        let m1 = add(&mut p, "MA1", "E01");
        let r2 = add(&mut p, "RA2", "E01");
        let n5 = add(&mut p, "5", "E01");
        let r3 = add(&mut p, "RA1", "E02");
        let g = crate::trees::sheet_groups(&p);
        let view: Vec<(String, Vec<(String, Vec<crate::model::Id>)>)> = g.into_iter().map(|(h, v)| (h, v.into_iter().map(|x| (x.label, x.sheets)).collect())).collect();
        assert_eq!(
            view,
            vec![
                ("".to_string(), vec![("A".to_string(), vec![c])]),
                ("E01".to_string(), vec![("RA".to_string(), vec![r1, r2]), ("MA".to_string(), vec![m1]), ("".to_string(), vec![n5])]),
                ("E02".to_string(), vec![("RA".to_string(), vec![r3])]),
            ],
            "=HLA ▸ sheet code ▸ sheets; a numbered sheet sits right under its =HLA"
        );
    }

    #[test]
    fn a_filled_shape_in_front_of_a_text_is_picked_before_it() {
        use crate::app::Sel;
        use crate::model::{Arrange, FreeText, ShapeKind, ShapeStyle, SheetShape};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app.project.add_sheet("T", "t", crate::model::DocType::Schematic);
        app.cur_sheet = sheet;
        let t = app.project.alloc();
        app.project.texts.insert(t, FreeText { id: t, sheet, x: 20.0, y: 20.0, h: 2.5, text: "NOTE".into(), style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
        let id = app.project.alloc();
        let style = ShapeStyle { fill: Some([255, 255, 0]), ..Default::default() };
        app.project.shapes.insert(id, SheetShape { id, sheet, kind: ShapeKind::Rect, pts: vec![[10.0, 10.0], [50.0, 50.0]], style, layer: Default::default() });
        assert!(matches!(app.hit([21.0, 20.0]), Some(Sel::Text(x)) if x == t), "behind: the text is on top");
        app.sel = Some(Sel::Shape(id));
        let n = app.undo.len();
        app.arrange_selected(Arrange::ToFront);
        assert_eq!(app.undo.len(), n + 1, "one undo step");
        assert!(matches!(app.hit([21.0, 20.0]), Some(Sel::Shape(x)) if x == id), "in front: the shape is picked");
        app.arrange_selected(Arrange::ToFront);
        assert_eq!(app.undo.len(), n + 1, "nothing moved, no undo step");
    }
    #[test]
    fn shapes_are_drawn_restyled_moved_and_exported() {
        use crate::app::Sel;
        use crate::input::{Resize, ResizeWhat};
        use crate::model::{LineStyle, ShapeKind, SheetShape};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::demo_project(&app.lib);
        let sheet = app.project.sheets.iter().find(|s| s.doc_type == crate::model::DocType::Schematic).unwrap().id;
        app.cur_sheet = sheet;
        app.shape_style.width = 0.7;
        app.shape_style.line = LineStyle::Dashed;
        app.shape_style.color = Some([200, 0, 0]);
        app.shape_style.fill = Some([255, 255, 0]);
        let id = app.project.alloc();
        app.project.shapes.insert(id, SheetShape { id, sheet, kind: ShapeKind::Rect, pts: vec![[300.0, 40.0], [340.0, 60.0]], style: app.shape_style, layer: Default::default() });
        app.project.touch();
        // picked inside (filled), eight handles, a handle drag widens it
        assert!(matches!(app.hit([320.0, 50.0]), Some(Sel::Shape(x)) if x == id));
        app.clear_selection();
        app.sel = Some(Sel::Shape(id));
        let hs = app.selection_handles();
        assert_eq!(hs.len(), 8);
        // G78: Modify and Properties reuse these handles and the contextual shape bar.
        app.modify_selected();
        assert!(app.focus_canvas);
        assert!(matches!(app.tool, super::Tool::Select));
        app.open_props_for_sel();
        assert!(app.focus_shape_bar);
        assert!(app.props.is_none());
        app.resize = Some(Resize { what: ResizeWhat::Shape(id, 3), before: app.project.clone() });
        app.resize_to([360.0, 50.0]);
        assert_eq!(app.project.shapes[&id].pts, vec![[300.0, 40.0], [360.0, 60.0]]);
        app.resize = None;
        // moved with the selection
        app.begin_move([300.0, 40.0], false);
        app.move_to([308.0, 48.0]);
        app.end_move(true);
        assert_eq!(app.project.shapes[&id].pts[0], [308.0, 48.0]);
        // saved and loaded alike; in the PDF in red with its yellow fill
        let back: crate::model::Project = serde_json::from_str(&serde_json::to_string(&app.project).unwrap()).unwrap();
        assert_eq!(back.shapes[&id], app.project.shapes[&id]);
        app.refresh();
        let mut opts = crate::render::PdfOptions::default();
        opts.compress = false;
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf_sheets_with_options(&app.project, &app.derived, &[sheet], opts)).to_string();
        assert!(pdf.contains("0.784 0.000 0.000 RG") && pdf.contains("1.000 1.000 0.000 rg"));
        // deleted with the sheet's other objects
        app.delete_selected();
        assert!(app.project.shapes.is_empty());
    }
    #[test]
    fn component_change_offers_only_the_same_device_structure() {
        let ctx = eframe::egui::Context::default();
        let app = super::App::new(&ctx, None, None);
        let lib = &app.lib;
        let syms = |c: &crate::model::ComponentDef| c.gates.iter().map(|g| g.symbol.clone()).collect::<Vec<_>>();
        // a 2-pole MCB: only 2-pole MCBs, never the power supply with the same pin count
        let mcb = lib.current_components().find(|c| syms(c) == vec!["MCB_2P_TM".to_string()]).expect("2P MCB");
        let psu = lib.current_components().find(|c| c.name == "PSU-24DC-5A").expect("PSU");
        assert_eq!(mcb.pins.len(), psu.pins.len());
        assert!(!mcb.same_structure(psu));
        let mcbs: Vec<_> = lib.current_components().filter(|c| mcb.same_structure(c)).collect();
        assert!(mcbs.len() > 1, "several 2P MCBs share the structure");
        assert!(mcbs.iter().all(|c| syms(c) == vec!["MCB_2P_TM".to_string()]));
        // a contactor: only contactors with the same main contacts, NO, NC and coil
        let k = lib.current_components().find(|c| c.class_path.iter().any(|p| p == "Contactors") && c.gates.len() >= 3).expect("contactor");
        for c in lib.current_components().filter(|c| k.same_structure(c)) {
            assert_eq!(c.structure(), k.structure(), "{}", c.name);
        }
        // the demo's power supply G1: its list holds no MCB and only its own structure
        let g1 = app.project.devices.values().find(|d| d.name == "G1").unwrap();
        let cur = app.project.device_comp(g1).unwrap().clone();
        let list = app.compatible_components(g1);
        assert!(list.iter().any(|x| x.0 == cur.name));
        for (n, v, _) in &list {
            let c = lib.component(n, *v).unwrap();
            assert!(cur.same_structure(c), "{n}");
            assert!(!syms(c).iter().any(|s| s.starts_with("MCB")));
        }
    }
    #[test]
    fn daci_frames_are_built_in_with_bold_cover_texts_and_page_edge() {
        use crate::model::{DocType, FrameGraphic, FrameScope, Paper};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let a3 = app.lib.frames.iter().find(|f| f.name == "DACI A3").cloned().expect("DACI A3 built in");
        let a1 = app.lib.frames.iter().find(|f| f.name == "DACI A1").cloned().expect("DACI A1 built in");
        std::sync::Arc::make_mut(&mut app.project.library).frames.push(a1);
        // a library linked before the frames existed gets them on load
        let mut old = crate::seed::library();
        old.frames.retain(|f| !f.name.starts_with("DACI"));
        assert_eq!(crate::seed::add_missing_frames(&mut old), 2);
        let bold: Vec<&str> = a3.texts.iter().filter(|t| t.bold).map(|t| t.text.as_str()).collect();
        for t in ["{project}", "{attr:Drawing set}", "{revision}", "PROJECT", "REVISION HISTORY", "GENERAL NOTES"] {
            assert!(bold.contains(&t), "{t} should be bold");
        }
        assert!(!a3.texts.iter().any(|t| t.bold && t.text == "DRAWING NO."));
        // the page edge on the frame and on the cover
        for scope in [FrameScope::SchematicOnly, FrameScope::CoverOnly] {
            assert!(a3.graphics.iter().any(|g| matches!(g, FrameGraphic::Rect { a, b, scope: sc, .. } if *sc == scope && a[0] < 0.5 && a[1] < 0.5 && b[0] > 419.5 && b[1] > 296.5)));
        }
        app.project.frame = a3;
        let s1 = app.project.sheets.iter().find(|s| s.doc_type == DocType::Schematic).unwrap().id;
        let s2 = app.project.add_sheet("A1", "Key line diagram", DocType::Schematic);
        if let Some(sh) = app.project.sheets.iter_mut().find(|s| s.id == s2) {
            sh.frame_name = Some("DACI A1".into());
            sh.paper = Some(Paper::A1);
        }
        let cover = app.project.sheets.iter().find(|s| s.doc_type == DocType::Cover).map(|s| s.id);
        app.refresh();
        let which: Vec<u64> = cover.into_iter().chain([s1, s2]).collect();
        let pdf = crate::render::export_pdf_sheets(&app.project, &app.derived, &which);
        assert!(cover.is_some());
        let mut opts = crate::render::PdfOptions::default();
        opts.compress = false;
        let plain = String::from_utf8_lossy(&crate::render::export_pdf_sheets_with_options(&app.project, &app.derived, &which, opts)).to_string();
        assert!(plain.contains("/F5 ") && plain.contains("/BaseFont /Helvetica-Bold"), "bold cover texts");
        if let Ok(dir) = std::env::var("OHMLINE_TEST_PDF_DIR") {
            let _ = std::fs::write(std::path::Path::new(&dir).join("daci.pdf"), &pdf);
        }
    }

    #[test]
    fn modern_ui_themes_and_paper_modes_default_to_light_white_red() {
        use crate::theme::{map_paper_rgb, PaperMode, UiTheme};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        // Default: Light CAD (White + Red) + White Paper, Sheets left tab, Library right dock
        assert_eq!(app.ui_theme, UiTheme::WhiteRed);
        assert_eq!(app.paper_mode, PaperMode::White);
        assert_eq!(app.left_tab, super::LeftTab::Sheet);
        assert_eq!(app.right_dock_mode, super::RightDockMode::Library);
        assert_eq!(app.ribbon_panel, super::RibbonPanel::Auto);

        // White + Green keeps identical neutral white chrome as White + Red, with green accent
        let wr = UiTheme::WhiteRed.palette();
        let wg = UiTheme::WhiteGreen.palette();
        assert_eq!(wr.panel, wg.panel);
        assert_eq!(wr.bar, wg.bar);
        assert_eq!(wr.well, wg.well);
        assert_ne!(wr.accent, wg.accent);

        // Switching to Dark Gray + Yellow updates visuals and syncs paper to Dark; paper stays independently overrideable
        app.set_theme(&ctx, UiTheme::GrayYellow);
        assert_eq!(app.ui_theme, UiTheme::GrayYellow);
        assert_eq!(app.paper_mode, PaperMode::Dark);
        app.set_paper(PaperMode::White);
        assert_eq!(app.paper_mode, PaperMode::White);

        // Dark paper adapts black ink to light gray while leaving White paper untouched
        let blk = [0u8, 0, 0];
        assert_eq!(map_paper_rgb(blk, PaperMode::White), eframe::egui::Color32::BLACK);
        let dark_ink = map_paper_rgb(blk, PaperMode::Dark);
        assert!(dark_ink.r() > 200 && dark_ink.g() > 200 && dark_ink.b() > 200);
    }

    #[test]
    fn crisp_image_downsample_and_toggle() {
        // Within max_dim: returned unchanged
        let small = vec![10u8, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255];
        let (w, h, out) = super::downsample_rgba(2, 2, &small, 256);
        assert_eq!((w, h), (2, 2));
        assert_eq!(out, small);

        // Larger than max_dim: preserves aspect ratio and averages each block
        // 4x2 image where left half is red (200,0,0,255) and right half is blue (0,0,200,255)
        let mut wide = Vec::with_capacity(4 * 2 * 4);
        for _y in 0..2 {
            for x in 0..4 {
                if x < 2 {
                    wide.extend_from_slice(&[200, 0, 0, 255]);
                } else {
                    wide.extend_from_slice(&[0, 0, 200, 255]);
                }
            }
        }
        let (nw, nh, ds) = super::downsample_rgba(4, 2, &wide, 2);
        assert_eq!((nw, nh), (2, 1));
        assert_eq!(&ds[0..4], &[200, 0, 0, 255]);
        assert_eq!(&ds[4..8], &[0, 0, 200, 255]);

        // Toggle state round-trips cleanly
        let prev = super::high_res_images();
        super::set_high_res_images(false);
        assert!(!super::high_res_images());
        super::set_high_res_images(true);
        assert!(super::high_res_images());
        super::set_high_res_images(prev);
    }

    #[test]
    fn g83_route_gate_uses_the_same_candidates_as_the_handler() {
        use crate::model::{
            CompKind, ComponentDef, DocType, GateDef, PinDef, PinDir, Project, SymKind, SymNode, SymbolDef, VersionStatus,
        };
        let mut p = Project::new("route-test");
        let sheet = p.add_sheet("1", "Route test", DocType::Schematic);
        let symbol = SymbolDef {
            name: "ROUTE_PIN".into(),
            version: 1,
            class: "Test".into(),
            description: String::new(),
            kind: SymKind::Normal,
            graphics: vec![],
            nodes: vec![SymNode { no: 1, x: 0.0, y: 0.0, dir: PinDir::Up }],
            texts: vec![],
            bounds: None,
        };
        let component = ComponentDef {
            name: "ROUTE_DEVICE".into(),
            version: 1,
            status: VersionStatus::Current,
            kind: CompKind::Device,
            part_number: String::new(),
            supplier: String::new(),
            description: String::new(),
            class_path: vec!["Test".into()],
            letter_code: "R".into(),
            price: 0.0,
            attributes: Default::default(),
            pins: vec![PinDef { no: 1, name: "1".into() }],
            gates: vec![GateDef {
                no: 1,
                symbol: symbol.name.clone(),
                map: vec![(1, 1)],
                slaves: vec![],
                text_pins: Default::default(),
                ref_slots: Default::default(),
                editor_pos: None,
                is_master_role: false,
            }],
            image_path: String::new(),
            picture: None,
            parts: vec![],
            descriptions: Default::default(),
        };
        std::sync::Arc::make_mut(&mut p.library).save_symbol(symbol);
        std::sync::Arc::make_mut(&mut p.library).save_component_version(component);
        let devices = [p.create_device("ROUTE_DEVICE", 1).unwrap(), p.create_device("ROUTE_DEVICE", 1).unwrap()];
        let gates: Vec<_> = devices.iter().map(|d| p.device_gates(*d)[0].id).collect();
        for (gid, x) in [(gates[0], 0.0), (gates[1], 10.0)] {
            let gate = p.gates.get_mut(&gid).unwrap();
            gate.sheet = Some(sheet);
            gate.x = x;
        }

        assert!(!p.has_autoconnect_candidates(sheet, true, false));
        assert!(p.has_autoconnect_candidates(sheet, false, true));
        assert!(p.has_autoconnect_candidates(sheet, true, true));
        assert_eq!(p.autoconnect(sheet, [20.0, 20.0], [30.0, 30.0], false, true), 0);
        assert!(p.has_autoconnect_candidates(sheet, false, true), "a valid area remains available");
        assert_eq!(p.autoconnect(sheet, [-1.0, -1.0], [11.0, 1.0], false, true), 1);
        assert!(p.node_at(sheet, [0.0, 0.0]).is_some());
        assert!(!p.has_autoconnect_candidates(sheet, false, true), "connected pins are no longer candidates");
    }

    #[test]
    fn g77_align_menu_and_handler_share_modes_and_thresholds() {
        use crate::model::AlignMode;
        assert_eq!(AlignMode::ALL.len(), 8);
        for mode in AlignMode::ALL {
            let expected = if matches!(mode, AlignMode::DistributeH | AlignMode::DistributeV) { 3 } else { 2 };
            assert_eq!(mode.min_selection(), expected, "{}", mode.label());
            assert!(!mode.label().is_empty());
        }
    }

    #[test]
    fn g79_g77_selection_scoped_rotation_zoom_align_and_distribute() {
        use crate::model::{AlignMode, DocType, FreeText, Id};
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app.project.add_sheet("A1", "Align Test", DocType::Schematic);
        app.cur_sheet = sheet;
        app.open_sheets.push(sheet);
        let name = app.lib.current_components().find(|c| c.gates.len() == 1 && c.gates[0].symbol == "MCB_3P_TM").expect("3P MCB").name.clone();
        let place = |app: &mut super::App, at: [f32; 2]| {
            assert!(app.project.import_component(&app.lib, &name, 1));
            let dev = app.project.create_device(&name, 1).unwrap();
            let gid = app.project.device_gates(dev)[0].id;
            let g = app.project.gates.get_mut(&gid).unwrap();
            g.sheet = Some(sheet);
            g.x = at[0];
            g.y = at[1];
            app.project.touch();
            app.refresh();
            gid
        };
        // Place three identical devices at staggered X and Y positions
        let g1 = place(&mut app, [40.0, 40.0]);
        let g2 = place(&mut app, [96.0, 64.0]);
        let g3 = place(&mut app, [160.0, 100.0]);
        app.sel = Some(super::Sel::Gate(g1));
        app.extra_sel = vec![g2, g3];

        let snapshot = app.selection_snapshot();
        assert_eq!(snapshot.gates, vec![g1, g2, g3]);
        assert_eq!(snapshot.len(), 3);
        app.extra_sel.push(g2);
        assert_eq!(app.selection_snapshot().gates, vec![g1, g2, g3], "toolbar gates use the same deduplicated snapshot");
        app.extra_sel.pop();
        let gate_ids = [g1, g2, g3];
        // Give every selected symbol one open-ended connection, producing distinct connected
        // potentials without joining the three devices to one another.
        for gid in gate_ids {
            let pin = app.gate_pin_positions(&app.project.gates[&gid])[0].1;
            app.project.add_wire_path(sheet, &[pin, [pin[0] + 5.0, pin[1]]]);
        }
        app.project.touch();
        app.refresh();
        let expected_nets: std::collections::BTreeSet<usize> = app
            .derived
            .pins
            .iter()
            .enumerate()
            .filter(|(index, pin)| gate_ids.contains(&pin.gate) && app.derived.pin_connected[*index])
            .filter_map(|(index, _)| app.derived.pot_of_pin.get(index).copied())
            .collect();
        assert!(expected_nets.len() > 1, "the fixture needs distinct connected potentials");
        app.highlight_selected_signal();
        assert_eq!(app.hi_nets, expected_nets);
        let highlighted_pins: std::collections::BTreeSet<(Id, u32)> = app
            .hi_nets
            .iter()
            .flat_map(|k| app.derived.potentials[*k].pins.iter())
            .map(|i| {
                let pin = &app.derived.pins[*i];
                (pin.gate, pin.node_no)
            })
            .collect();
        // This earlier pin shifts potential indices. Highlighting must follow the old pins,
        // rather than retaining integers that now identify different nets.
        place(&mut app, [0.0, 0.0]);
        let remapped_pins: std::collections::BTreeSet<(Id, u32)> = app
            .hi_nets
            .iter()
            .flat_map(|k| app.derived.potentials[*k].pins.iter())
            .map(|i| {
                let pin = &app.derived.pins[*i];
                (pin.gate, pin.node_no)
            })
            .collect();
        assert_eq!(remapped_pins, highlighted_pins);
        app.clear_highlight();
        assert!(app.hi_nets.is_empty());
        app.highlight_selected_devices();
        assert_eq!(app.hi_gates, vec![g1, g2, g3]);
        app.clear_highlight();
        // Rotation is checked independently of the open-ended highlight fixture wires.
        let fixture_wires: Vec<Id> = app.project.wires.values().filter(|w| w.sheet == sheet).map(|w| w.id).collect();
        for wire in fixture_wires {
            app.project.delete_wire(wire);
        }
        app.project.touch();
        app.refresh();
        let rotations: Vec<u8> = gate_ids.iter().map(|gid| app.project.gates[gid].rot).collect();
        let undo_len = app.undo.len();
        app.rotate_selected();
        assert_eq!(app.undo.len(), undo_len + 1, "one undo step for all three gates");
        for (index, gid) in gate_ids.iter().enumerate() {
            assert_ne!(app.project.gates[gid].rot, rotations[index]);
        }
        app.do_undo();
        for (index, gid) in gate_ids.iter().enumerate() {
            assert_eq!(app.project.gates[gid].rot, rotations[index]);
        }
        app.sel = Some(super::Sel::Gate(g1));
        app.extra_sel.clear();
        let target = crate::geom::rot_next(app.project.gate_look(&app.project.gates[&g1]));
        let undo_len = app.undo.len();
        app.set_orientation(target);
        assert_eq!(app.project.gate_look(&app.project.gates[&g1]), target);
        assert_eq!(app.undo.len(), undo_len + 1, "an absolute orientation is one undo step");
        app.do_undo();
        app.sel = Some(super::Sel::Gate(g1));
        app.extra_sel = vec![g2, g3];

        // A mixed selection is included in zoom but never silently ignored by gate-only commands.
        let text = app.project.alloc();
        app.project.texts.insert(text, FreeText { id: text, sheet, x: 500.0, y: 500.0, h: 2.5, text: "FAR".into(), style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
        app.extra_texts = vec![text];
        let pin = app.derived.pins.iter().position(|pin| pin.gate == g1).unwrap();
        let potential = app.derived.pot_of_pin[pin];
        app.hi_nets.insert(potential);
        app.hi_gates = vec![g1];
        let old_nets = app.hi_nets.clone();
        app.highlight_selected_signal();
        app.highlight_selected_devices();
        assert_eq!(app.hi_nets, old_nets, "a mixed selection must not be partially highlighted");
        assert_eq!(app.hi_gates, vec![g1]);
        app.clear_highlight();
        app.adjust_zoom();
        let (_, hi) = app.zoom_req.expect("selection zoom");
        assert!(hi[0] >= 500.0 && hi[1] >= 500.0, "text bounds must be included: {hi:?}");
        assert!(!app.copy_selection());
        let before = app.project.clone();
        let undo_len = app.undo.len();
        app.rotate_selected();
        assert_eq!(app.project, before, "rotate refuses a mixed gate/text selection");
        assert_eq!(app.undo.len(), undo_len);
        // align takes the symbols of a mixed selection; the text stays where it is
        app.align_selected(AlignMode::Top);
        assert_eq!(app.project.texts[&text], before.texts[&text]);
        assert!(app.project.gates != before.gates, "the symbols were aligned");
        app.do_undo();
        assert_eq!(app.project.gates, before.gates);
        app.extra_texts.clear();
        app.project.texts.remove(&text);
        app.project.touch();
        app.zoom_req = None;
        app.sel = Some(super::Sel::Gate(g1));
        app.extra_sel = vec![g2, g3];

        // Align Top -> all three share the topmost Y
        app.align_selected(AlignMode::Top);
        let y1 = app.project.gates[&g1].y;
        let y2 = app.project.gates[&g2].y;
        let y3 = app.project.gates[&g3].y;
        assert!((y1 - 40.0).abs() < 1e-3 && (y2 - 40.0).abs() < 1e-3 && (y3 - 40.0).abs() < 1e-3, "top align: {y1}, {y2}, {y3}");

        // Distribute Horizontally -> middle gate moves to midpoint of 40 and 160 (= 100)
        app.align_selected(AlignMode::DistributeH);
        assert!((app.project.gates[&g1].x - 40.0).abs() < 1e-3);
        assert!((app.project.gates[&g2].x - 100.0).abs() < 1e-3);
        assert!((app.project.gates[&g3].x - 160.0).abs() < 1e-3);

        // Undo restores previous X of g2
        app.do_undo();
        assert!((app.project.gates[&g2].x - 96.0).abs() < 1e-3);

        // Reset Y positions staggered, then Align Left -> all share leftmost X (= 40)
        app.do_undo(); // back to staggered Y (40, 64, 100)
        assert!((app.project.gates[&g3].y - 100.0).abs() < 1e-3);
        app.sel = Some(super::Sel::Gate(g1));
        app.extra_sel = vec![g2, g3];
        app.align_selected(AlignMode::Left);
        assert!((app.project.gates[&g1].x - 40.0).abs() < 1e-3);
        assert!((app.project.gates[&g2].x - 40.0).abs() < 1e-3);
        assert!((app.project.gates[&g3].x - 40.0).abs() < 1e-3);

        // Distribute Vertically -> middle gate moves from 64 to midpoint of 40 and 100 (= 70, snapped to grid)
        app.align_selected(AlignMode::DistributeV);
        let mid_y = app.project.gates[&g2].y;
        assert!((mid_y - 70.0).abs() <= app.project.settings.grid_mm * 0.5 + 1e-3, "dist V mid_y={mid_y}");
    }

    #[test]
    fn g79_single_commands_ignore_a_stale_primary_id() {
        use crate::model::CompKind;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let first = app.project.gates.values().find(|g| g.sheet.is_some()).unwrap().clone();
        let other = app
            .project
            .gates
            .values()
            .find(|g| {
                g.sheet.is_some()
                    && g.sheet != first.sheet
                    && g.id != first.id
                    && app.project.devices.get(&g.device).and_then(|d| app.project.device_comp(d)).map(|c| c.kind != CompKind::SignalRef).unwrap_or(false)
            })
            .unwrap()
            .clone();
        let first_sheet = first.sheet.unwrap();
        let other_sheet = other.sheet.unwrap();
        let other_device = other.device;
        app.cur_sheet = other_sheet;
        app.open_sheets = vec![other_sheet];
        app.sel = Some(super::Sel::Gate(first.id));
        app.extra_sel = vec![other.id];

        let snapshot = app.selection_snapshot();
        assert_eq!(snapshot.gates, vec![other.id]);
        assert_eq!(snapshot.single(), Some(super::Sel::Gate(other.id)));
        app.open_props_for_sel();
        assert_eq!(app.props, Some(super::Props::Device(other_device)));
        app.props = None;
        app.delete_selected();
        assert_eq!(app.project.gates[&first.id].sheet, Some(first_sheet));
        assert_eq!(app.project.gates[&other.id].sheet, None);
    }

    #[test]
    fn g79_copy_and_cut_keep_primary_clipboard_order() {
        use crate::model::GateInst;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let sheet = app.project.gates.values().find_map(|g| g.sheet).unwrap();
        let mut gates: Vec<GateInst> = app.project.gates.values().filter(|g| g.sheet == Some(sheet)).cloned().collect();
        gates.sort_by_key(|g| g.id);
        assert!(gates.len() >= 2);
        let low = gates[0].clone();
        let high = gates[1].clone();
        app.cur_sheet = sheet;
        app.sel = Some(super::Sel::Gate(high.id));
        app.extra_sel = vec![low.id];

        assert!(app.copy_selection());
        assert_eq!(app.clipboard[0].dev_key, high.device);
        assert!(app.cut_selection());
        assert_eq!(app.clipboard.len(), 2);
        for item in &app.clipboard {
            let gid = item.cut_gate.expect("every copied gate is marked as cut");
            assert_eq!(app.project.gates[&gid].device, item.dev_key, "clipboard and cut IDs must not be zipped in different orders");
        }
        assert_eq!(app.project.gates[&high.id].sheet, None);
        assert_eq!(app.project.gates[&low.id].sheet, None);
    }

    #[test]
    fn cover_sheet_attributes_select_and_open_f2_editor() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::starters_project(&app.lib);
        let cover_id = app.project.sheets.iter().find(|s| s.doc_type == crate::model::DocType::Cover).expect("cover sheet").id;
        app.cur_sheet = cover_id;
        app.open_sheets = vec![cover_id];

        let hits = crate::render::frame_attr_hits(&app.project, app.project.sheet(cover_id).unwrap());
        assert!(!hits.is_empty(), "cover sheet should expose editable attribute hits");

        // Find the Description attribute hit on the DACI cover sheet
        let (idx, desc_hit) = hits
            .iter()
            .enumerate()
            .find(|(_, h)| h.key == crate::render::FrameAttrKey::ProjectAttr("Description".into()))
            .expect("Description attribute should be hit-testable on cover sheet");
        let mid = [(desc_hit.lo[0] + desc_hit.hi[0]) * 0.5, (desc_hit.lo[1] + desc_hit.hi[1]) * 0.5];
        assert_eq!(app.hit(mid), Some(super::Sel::FrameAttr(idx)));

        // Selecting it and pressing F2 (open_props_for_sel) opens Props::FrameAttr
        app.sel = Some(super::Sel::FrameAttr(idx));
        app.open_props_for_sel();
        assert_eq!(app.props, Some(super::Props::FrameAttr(cover_id, idx)));

        // Editing the attribute updates the project attribute and cover expansion
        desc_hit.key.set(&mut app.project, cover_id, "NEW MOTOR CONTROL SUITE".into());
        assert_eq!(
            crate::render::expand_frame_text(&app.project, app.project.sheet(cover_id).unwrap(), "{attr:Description}"),
            "NEW MOTOR CONTROL SUITE"
        );
    }

    #[test]
    fn bottom_output_drawer_does_not_creep_up_across_frames() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.layout.output = true;
        // Seed many log lines so the scroll area has overflowing content
        for i in 0..40 {
            app.messages.push(format!("I - Message line {i}"));
        }
        let mut heights = Vec::new();
        for tab in [super::BottomTab::Messages, super::BottomTab::Results] {
            app.bottom_tab = tab;
            for _ in 0..15 {
                let mut h = 0.0f32;
                let pal = app.palette();
                let dock_frame = eframe::egui::Frame::new()
                    .fill(pal.panel)
                    .stroke(eframe::egui::Stroke::new(1.0, pal.seam))
                    .inner_margin(eframe::egui::Margin::symmetric(4, 4));
                let mut out = ctx.run_ui(
                    eframe::egui::RawInput {
                        screen_rect: Some(eframe::egui::Rect::from_min_size(Default::default(), eframe::egui::vec2(1400.0, 900.0))),
                        ..Default::default()
                    },
                    |ui| {
                        let resp = eframe::egui::Panel::bottom("output")
                            .frame(dock_frame)
                            .resizable(true)
                            .default_size(116.0)
                            .show(ui, |ui| app.bottom_area(ui));
                        h = resp.response.rect.height();
                        eframe::egui::CentralPanel::default().show(ui, |_| {});
                    },
                );
                out.textures_delta.clear();
                heights.push(h);
            }
        }
        let first = heights[1]; // frame 0 initializes panel state; frame 1+ must stay stable
        let last = *heights.last().unwrap();
        assert!(
            (last - first).abs() < 1.0 && last < 150.0,
            "bottom drawer crept upward across frames: first={first:.1}, last={last:.1}, heights={heights:?}"
        );
    }

    #[test]
    fn sheet_tab_bar_stays_single_row_when_many_sheets_are_open() {
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        app.project = crate::seed::starters_project(&app.lib);
        let all_ids: Vec<crate::model::Id> = app.project.sheets.iter().map(|s| s.id).collect();
        assert!(all_ids.len() >= 10, "expected starters sample to have many sheets");

        let mut bar_heights = Vec::new();
        for &sid in &all_ids {
            app.goto_sheet(sid);
            let mut bar_h = 0.0f32;
            let mut out = ctx.run_ui(
                eframe::egui::RawInput {
                    screen_rect: Some(eframe::egui::Rect::from_min_size(Default::default(), eframe::egui::vec2(960.0, 720.0))),
                    ..Default::default()
                },
                |ui| {
                    eframe::egui::CentralPanel::default().show(ui, |ui| {
                        let y0 = ui.cursor().min.y;
                        app.sheet_tab_bar(ui);
                        bar_h = ui.cursor().min.y - y0;
                    });
                },
            );
            out.textures_delta.clear();
            bar_heights.push(bar_h);
        }
        let max_h = bar_heights.iter().copied().fold(0.0f32, f32::max);
        assert!(
            max_h > 20.0 && max_h < 42.0,
            "sheet_tab_bar expanded vertically when switching sheets: max_h={max_h:.1}, heights={bar_heights:?}"
        );
    }

    #[test]
    fn graphical_component_builder_assemble_link_stamp_and_ui_frames() {
        use crate::compedit::{
            add_gate_from_symbol, auto_bind_nearest_slave_pins, duplicate_gate, link_ref_slot,
            remap_master_text_slots_after_delete, renumber_gate_pins_preset, set_gate_master,
            stamp_slave_into_master, validate_component, BuilderMode, EditorAction, PinPreset,
            StampRefSide,
        };
        use crate::model::{
            Align, CompKind, ComponentDef, Graphic, PinDir, SymKind, SymNode, SymbolDef,
            TextSlot, TextType, VersionStatus,
        };
        use std::collections::{BTreeMap, BTreeSet};

        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);

        let mut master_sym = SymbolDef {
            name: "TEST_5NO_COIL".into(),
            version: 1,
            class: "Relays".into(),
            description: "Relay coil".into(),
            kind: SymKind::Normal,
            graphics: vec![Graphic::Rect { a: [-4.0, -3.0], b: [4.0, 3.0], fill: false }],
            nodes: vec![
                SymNode { no: 1, x: 0.0, y: -8.0, dir: PinDir::Up },
                SymNode { no: 2, x: 0.0, y: 8.0, dir: PinDir::Down },
            ],
            texts: vec![
                TextSlot { x: -6.0, y: 0.0, h: 2.5, ttype: TextType::DeviceTag, text: String::new(), align: Align::Right, node: None, vertical: false },
                TextSlot { x: -2.0, y: -6.0, h: 2.0, ttype: TextType::PinName, text: String::new(), align: Align::Right, node: Some(1), vertical: false },
                TextSlot { x: -2.0, y: 6.0, h: 2.0, ttype: TextType::PinName, text: String::new(), align: Align::Right, node: Some(2), vertical: false },
            ],
            bounds: None,
        };
        let no_sym = SymbolDef {
            name: "TEST_5NO_NO".into(),
            version: 1,
            class: "Contacts".into(),
            description: "NO contact".into(),
            kind: SymKind::Normal,
            graphics: vec![Graphic::Line { a: [0.0, -4.0], b: [3.0, 4.0] }],
            nodes: vec![
                SymNode { no: 1, x: 0.0, y: -8.0, dir: PinDir::Up },
                SymNode { no: 2, x: 0.0, y: 8.0, dir: PinDir::Down },
            ],
            texts: vec![
                TextSlot { x: 4.0, y: -2.0, h: 2.5, ttype: TextType::DeviceTag, text: String::new(), align: Align::Left, node: None, vertical: false },
                TextSlot { x: 4.0, y: 2.0, h: 2.0, ttype: TextType::RefToMaster, text: String::new(), align: Align::Left, node: None, vertical: false },
                TextSlot { x: -2.0, y: -6.0, h: 2.0, ttype: TextType::PinName, text: String::new(), align: Align::Right, node: Some(1), vertical: false },
                TextSlot { x: -2.0, y: 6.0, h: 2.0, ttype: TextType::PinName, text: String::new(), align: Align::Right, node: Some(2), vertical: false },
            ],
            bounds: None,
        };
        app.lib.save_symbol(master_sym.clone());
        app.lib.save_symbol(no_sym.clone());

        let mut comp = ComponentDef {
            name: "TEST_5NO_RELAY".into(),
            version: 1,
            status: VersionStatus::Current,
            kind: CompKind::Device,
            part_number: "TEST-5NO".into(),
            supplier: "Test".into(),
            description: "5-NO test relay".into(),
            class_path: vec!["Relays".into()],
            letter_code: "K".into(),
            price: 0.0,
            attributes: BTreeMap::new(),
            pins: vec![],
            gates: vec![],
            image_path: String::new(),
            picture: None,
            parts: vec![],
            descriptions: Default::default(),
        };

        let mg = add_gate_from_symbol(&mut comp, &master_sym, [0.0, 0.0]);
        set_gate_master(&mut comp, mg, true);
        renumber_gate_pins_preset(&mut comp, mg, PinPreset::Coil);

        let n1 = add_gate_from_symbol(&mut comp, &no_sym, [60.0, 0.0]);
        renumber_gate_pins_preset(&mut comp, n1, PinPreset::ContactNo);
        let mut slaves = vec![n1];
        let mut prev = n1;
        for _ in 0..4 {
            let nxt = duplicate_gate(&mut comp, prev, Some(&no_sym)).expect("duplicate NO gate");
            slaves.push(nxt);
            prev = nxt;
        }
        assert_eq!(comp.gates.len(), 6);
        assert_eq!(comp.pins.len(), 12);
        let uniq_pins: BTreeSet<&str> = comp.pins.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(uniq_pins.len(), 12, "auto-incremented pin names must be unique: {:?}", comp.pins);

        let mut ref_slots_created = Vec::new();
        for (i, &sno) in slaves.iter().enumerate() {
            let (rslot, sp_slots) = stamp_slave_into_master(
                &mut master_sym,
                &mut comp,
                mg,
                sno,
                &no_sym,
                [20.0 + i as f32 * 14.0, 0.0],
                0.55,
                StampRefSide::Right,
            )
            .expect("stamp slave onto master");
            assert_eq!(sp_slots.len(), 2);
            ref_slots_created.push(rslot);
        }
        app.lib.save_symbol(master_sym.clone());

        let m_gate = comp.gate(mg).unwrap();
        assert_eq!(m_gate.slaves.len(), 5);
        assert_eq!(m_gate.ref_slots.len(), 5);
        assert_eq!(m_gate.text_pins.len(), 10);
        let issues = validate_component(&comp, |sn| app.lib.symbol(sn));
        assert!(
            !issues.iter().any(|i| i.error),
            "expected zero validation errors, got: {:?}",
            issues.iter().map(|i| &i.text).collect::<Vec<_>>()
        );

        // Verify auto_bind_nearest_slave_pins binds cleanly and flip=true reverses the two pin bindings
        let first_ref = ref_slots_created[0];
        let first_slave = slaves[0];
        assert_eq!(auto_bind_nearest_slave_pins(&mut comp, &master_sym, mg, first_ref, first_slave, false), 2);
        let slave_pins: BTreeSet<u32> = comp.gate(first_slave).unwrap().map.iter().map(|&(_, p)| p).collect();
        let before_pairs: Vec<(u32, u32)> = comp
            .gate(mg)
            .unwrap()
            .text_pins
            .iter()
            .filter(|(_, p)| slave_pins.contains(p))
            .map(|(&s, &p)| (s, p))
            .collect();
        assert_eq!(before_pairs.len(), 2);
        assert_eq!(auto_bind_nearest_slave_pins(&mut comp, &master_sym, mg, first_ref, first_slave, true), 2);
        let after_pairs: Vec<(u32, u32)> = comp
            .gate(mg)
            .unwrap()
            .text_pins
            .iter()
            .filter(|(_, p)| slave_pins.contains(p))
            .map(|(&s, &p)| (s, p))
            .collect();
        assert_eq!(after_pairs[0], (before_pairs[0].0, before_pairs[1].1));
        assert_eq!(after_pairs[1], (before_pairs[1].0, before_pairs[0].1));
        link_ref_slot(&mut comp, mg, first_ref, first_slave);

        // Verify remap_master_text_slots_after_delete shifts indices > deleted slot down by 1
        let mut remapped = comp.clone();
        let del_slot = ref_slots_created[0];
        let later_slot = ref_slots_created[4];
        let later_target = comp.gate(mg).unwrap().ref_slots[&later_slot];
        let max_sp_before = *comp.gate(mg).unwrap().text_pins.keys().max().unwrap();
        let max_sp_pin = comp.gate(mg).unwrap().text_pins[&max_sp_before];
        remap_master_text_slots_after_delete(&mut remapped, "TEST_5NO_COIL", del_slot);
        let rm = remapped.gate(mg).unwrap();
        assert_eq!(rm.ref_slots.len(), 4);
        assert_eq!(rm.ref_slots.get(&(later_slot - 1)), Some(&later_target));
        assert_eq!(rm.text_pins.get(&(max_sp_before - 1)), Some(&max_sp_pin));

        // Drive headless UI frames across Assemble, LinkMaster, Simulate Refs, and SymbolEditor Stamp/Props
        app.editor.open = true;
        app.editor.selected = Some(comp.name.clone());
        app.editor.class_text = "Relays".into();
        app.editor.builder.reset_for_component(&comp);
        app.editor.draft = Some(comp);
        app.editor.sym_draft = Some(master_sym);
        app.editor.sym_selected = Some("TEST_5NO_COIL".into());

        let modes = [
            (0u8, BuilderMode::Assemble, false, 0u8),
            (0u8, BuilderMode::LinkMaster, true, 0u8),
            (1u8, BuilderMode::SymbolEditor, false, 0u8),
            (1u8, BuilderMode::SymbolEditor, false, 1u8),
        ];
        for (tab, mode, sim, sym_tab) in modes {
            app.editor.tab = tab;
            app.editor.builder.mode = mode;
            app.editor.builder.simulate_refs = sim;
            app.editor.sym_right_tab = sym_tab;
            let mut out = ctx.run_ui(
                eframe::egui::RawInput {
                    screen_rect: Some(eframe::egui::Rect::from_min_size(Default::default(), eframe::egui::vec2(1280.0, 820.0))),
                    ..Default::default()
                },
                |ui| {
                    let _ = app.editor.ui(ui.ctx(), &mut app.lib, &app.project.library);
                },
            );
            out.textures_delta.clear();
        }

        // Save builder component and confirm full persistence in shared library
        let act = app.editor.save_builder_component(&mut app.lib, &app.project.library, false);
        assert!(matches!(act, Some(EditorAction::Saved(ref name, _)) if name == "TEST_5NO_RELAY"));
        let saved = app.lib.current_component("TEST_5NO_RELAY").expect("saved component");
        let saved_mg = saved.gate(mg).expect("saved master gate");
        assert!(saved_mg.is_master_role);
        assert_eq!(saved_mg.slaves.len(), 5);
        assert_eq!(saved_mg.ref_slots.len(), 5);
        assert_eq!(saved_mg.text_pins.len(), 10);
        assert!(saved_mg.editor_pos.is_some());
    }

    #[test]
    fn g80_report_registry_and_utf8_builder_safety() {
        use crate::model::ReportKind;
        let ctx = eframe::egui::Context::default();
        let mut app = super::App::new(&ctx, None, None);
        let tables = app.all_reports();
        assert_eq!(tables.len(), ReportKind::ALL.len());
        assert_eq!(tables[&ReportKind::Bom].title, "Bill of materials");
        assert_eq!(tables[&ReportKind::Devices].title, "Device list");
        assert_eq!(tables[&ReportKind::Connections].title, "Connection list");
        assert_eq!(tables[&ReportKind::WireList].title, "Wire list for panel builder");
        assert_eq!(tables[&ReportKind::Terminals].title, "Terminal plan");
        assert_eq!(tables[&ReportKind::Contents].title, "Table of contents");
        assert_eq!(tables[&ReportKind::Changes].title, "Modification list");
        assert_eq!(tables[&ReportKind::Cables].title, "Cable list");

        // C3: UTF-8 multi-byte pin names & >14-byte multi-byte symbol names must not panic
        use crate::compedit::{add_gate_from_symbol, duplicate_gate};
        use crate::model::{CompKind, ComponentDef, PinDir, SymKind, SymNode, SymbolDef, VersionStatus};
        use std::collections::BTreeMap;
        let sym = SymbolDef {
            name: "Relay_Ω_Contact_Long".into(),
            version: 1,
            class: "Test".into(),
            description: String::new(),
            kind: SymKind::Normal,
            graphics: vec![],
            nodes: vec![
                SymNode { no: 1, x: 0.0, y: -4.0, dir: PinDir::Up },
                SymNode { no: 2, x: 0.0, y: 4.0, dir: PinDir::Down },
                SymNode { no: 3, x: 4.0, y: 0.0, dir: PinDir::Right },
            ],
            texts: vec![],
            bounds: None,
        };
        app.lib.save_symbol(sym.clone());
        let mut comp = ComponentDef {
            name: "UTF8_TEST_COMP".into(),
            version: 1,
            status: VersionStatus::Current,
            kind: CompKind::Device,
            part_number: "U-1".into(),
            supplier: "T".into(),
            description: String::new(),
            class_path: vec![],
            letter_code: "K".into(),
            price: 0.0,
            attributes: BTreeMap::new(),
            pins: vec![],
            gates: vec![],
            image_path: String::new(),
            picture: None,
            parts: vec![],
            descriptions: Default::default(),
        };
        let g1 = add_gate_from_symbol(&mut comp, &sym, [0.0, 0.0]);
        comp.pins[0].name = "Ä1".into();
        comp.pins[1].name = "Ø2".into();
        comp.pins[2].name = "Ä".into();
        let g2 = duplicate_gate(&mut comp, g1, Some(&sym)).expect("duplicate gate with UTF-8 pins");
        let pnames: Vec<&str> = comp.gate(g2).unwrap().map.iter().filter_map(|&(_, p)| comp.pin(p).map(|q| q.name.as_str())).collect();
        assert_eq!(pnames[0], "Ä2");
        assert_eq!(pnames[1], "Ø3");
        // Verify canvas draw with multi-byte symbol name > 14 bytes doesn't panic
        app.editor.open = true;
        app.editor.draft = Some(comp);
        let mut out = ctx.run_ui(
            eframe::egui::RawInput {
                screen_rect: Some(eframe::egui::Rect::from_min_size(Default::default(), eframe::egui::vec2(1200.0, 780.0))),
                ..Default::default()
            },
            |ui| {
                let _ = app.editor.ui(ui.ctx(), &mut app.lib, &app.project.library);
            },
        );
        out.textures_delta.clear();
    }
}

/// Send a PDF to the default printer: Windows shell "Print" verb, `lp` on macOS / Linux.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn print_with_system(path: &std::path::Path) -> Result<(), String> {
    #[cfg(windows)]
    let r = {
        let quoted = path.display().to_string().replace('\'', "''");
        std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &format!("Start-Process -FilePath '{quoted}' -Verb Print")]).status()
    };
    #[cfg(not(windows))]
    let r = std::process::Command::new("lp").arg(path).status();
    match r {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("print command exited with {s}")),
        Err(e) => Err(e.to_string()),
    }
}

/// Open a file with the program Windows (or the desktop) associates with it.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn open_with_system(path: &std::path::Path) {
    #[cfg(windows)]
    let r = std::process::Command::new("cmd").args(["/C", "start", ""]).arg(path).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(path).spawn();
    let _ = r;
}

/// G92: one pin in Change Signals on Selected Pins.
#[derive(Clone, Debug)]
pub(crate) struct SigPinRow {
    pub device: Id,
    pub pin: u32,
    pub label: String,
    /// the signal the pin is on now (derived)
    pub signal: String,
    /// the pin's own signal as stored, and as edited
    pub own: String,
    pub edit: String,
}

#[derive(Clone, Debug)]
pub(crate) struct SigPinsDlg {
    pub rows: Vec<SigPinRow>,
    /// list typed to fill the rows in order: `DI0..DI7`, `L1..L3, N`
    pub list: String,
}

/// G92: Signal Properties: the signal is found again by one of its pins (gate, node).
#[derive(Clone, Debug)]
pub(crate) struct SigNameDlg {
    pub anchor: (Id, u32),
    pub old: String,
    pub named: bool,
    pub edit: String,
    pub pins: usize,
    pub error: Option<String>,
    /// the name field has had its first focus
    pub focused: bool,
}

/// Sort Terminals: order mode and optional renumbering of one strip (`-strip` at `=hla +loc`).
#[derive(Clone, Debug)]
pub(crate) struct SortStripDlg {
    pub strip: String,
    pub hla: String,
    pub loc: String,
    pub how: crate::model::StripSort,
    pub renumber: bool,
    pub start: u32,
}

/// G93: whose attribute an Attribute Text shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AttrTextOf {
    Device(Id),
    Sheet,
    Project,
}

/// G93: Insert ▸ Attribute Text…: owner, chosen attribute (label, placeholder) and NAME=VALUE.
#[derive(Clone, Debug)]
pub(crate) struct AttrTextDlg {
    pub owner: AttrTextOf,
    pub pick: usize,
    pub show_name: bool,
}

/// G93: the attributes an owner offers, as (name shown, placeholder written into the text).
pub(crate) fn attr_text_choices(p: &crate::model::Project, sheet: Id, owner: AttrTextOf) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![];
    match owner {
        AttrTextOf::Device(id) => {
            v.extend([("Designation", "{dev}"), ("Function", "{function}"), ("Article number", "{article}"), ("Description", "{description}")].map(|(a, b)| (a.to_string(), b.to_string())));
            if let Some(d) = p.devices.get(&id) {
                let mut names: std::collections::BTreeSet<String> = d.attributes.keys().cloned().collect();
                if let Some(c) = p.device_comp(d) {
                    names.extend(c.attributes.keys().cloned());
                }
                v.extend(names.into_iter().map(|n| (n.clone(), format!("{{dattr:{n}}}"))));
            }
        }
        AttrTextOf::Sheet => {
            v.extend(
                [("Sheet", "{sheet}"), ("Title", "{title}"), ("Page", "{page}"), ("Pages", "{pages}"), ("Date", "{date}"), ("Issue", "{issue}"), ("Drawn by", "{drawn_by}"), ("=HLA", "{hla}"), ("+LOC", "{loc}"), ("Revision", "{revision}")]
                    .map(|(a, b)| (a.to_string(), b.to_string())),
            );
            if let Some(a) = p.sheet_attrs.get(&sheet) {
                v.extend(a.iter().map(|x| (x.name.clone(), format!("{{sattr:{}}}", x.name))));
            }
        }
        AttrTextOf::Project => {
            v.extend([("Project name", "{project}"), ("Order number", "{order}")].map(|(a, b)| (a.to_string(), b.to_string())));
            v.extend(p.attributes.keys().map(|n| (n.clone(), format!("{{attr:{n}}}"))));
        }
    }
    v
}

/// G84/G132 Paste Extended: names and =HLA/+LOC for the devices of the next paste.
#[derive(Clone, Debug, Default)]
pub(crate) struct PasteExt {
    /// one row per copied device: (source device key, shown source designation, new name;
    /// empty: the next free name)
    pub rows: Vec<(Id, String, String)>,
    /// empty: taken from the field or sheet where the symbols land
    pub hla: String,
    pub loc: String,
    /// keep a device's own name when it is still free where it lands
    pub keep_names: bool,
}

impl PasteExt {
    /// Two terminals of one strip: one row of the dialog names the whole strip.
    pub(crate) fn same_strip(p: &Project, a: Id, b: Id) -> bool {
        match (p.devices.get(&a), p.devices.get(&b)) {
            (Some(x), Some(y)) => p.is_terminal(x) && p.is_terminal(y) && x.name == y.name && x.hla == y.hla && x.loc == y.loc,
            _ => false,
        }
    }

    /// The name typed for a copied device (or for its strip), if any.
    pub(crate) fn name_for(&self, p: &Project, dev_key: Id) -> Option<String> {
        self.rows.iter().find(|r| r.0 == dev_key || Self::same_strip(p, r.0, dev_key)).map(|r| r.2.trim().to_string()).filter(|n| !n.is_empty())
    }
}
