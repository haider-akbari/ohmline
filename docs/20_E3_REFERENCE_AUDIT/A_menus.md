# Slice A: E3 Menu Reference (main menus and context menus) vs Ohmline

Reviewer: slice A. Evidence is from reading the manual text and grepping/reading Ohmline source at
`2eeced9` (trace only; no cargo run, no app run). Doc 18 (G75-G136) already audited these menus, so
rows below reuse its IDs and concentrate on placeholders, report commands and items doc 18 missed.

## 1. Coverage

33 pages read (6 are heading-only stubs: Content/context-misc, Menu_Reference, context-database-window,
context-menus, context-project-window, main-menus). Files: __Content__context-misc, menus__Menu_Reference,
context-database-window, context-menus, context-project-window, context_connect, context_database_component,
context_database_misc, context_database_symbol, context_database_window, context_device_table,
context_drawing_area, context_edit_points, context_move, context_paste, context_project_DBE,
context_project_device, context_project_panel, context_project_sheet, context_project_signal,
context_project_var_opt, context_window, main/help/IDD_ABOUTBOX, main-menus, main_addons, main_edit,
main_file, main_format, main_help, main_insert, main_tools, main_view, main_window.

Note for the register: two doc 18 rows look already done in code. G76: `input.rs:unconnect_selected_with_mode`
now has KeepSignals/DeleteSignals modes. G80/G89 (report part): `menus.rs` Tools > Reports now iterates
`ReportKind::ALL` (8 kinds incl. Cables, WireList), View > Cabling Table opens `ReportKind::Cables`, and
ASCII calls `export_ascii_report` (`app.rs:1844`). Worth re-checking those rows.

## 2. Findings

| # | E3 function / workflow | Manual page(s) | Ohmline today + evidence | Existing ID or NEW | Area | Pri | Size |
|---|---|---|---|---|---|---|---|
| 1 | Export sheets/selection/range as image (tif, gif, jpg, bmp, png) | main_file, context_project_sheet | Missing. Only `app.rs:save_png` (window screenshot for `--screenshot`); `image` crate with png/jpeg already a dependency | G134 | Output | P1 | M |
| 2 | Export WebView (SVG) | main_file | Missing. `render::Pen` trait (`render.rs:31`) has PdfPen/EguiPen; an SvgPen is a thin new impl | G112 (change disposition to Implement) | Output | P2 | S |
| 3 | Export DWG/DXF of sheet or part of sheet | main_file, context_project_sheet | Missing; `dxf.rs` is import only. A DXF R12 writer as a `Pen` impl covers lines, polys, circles, text | G103 (change disposition to Implement for DXF) | Output | P1 | M |
| 4 | Import Drawing: merge another design (sheets, devices) into the current project | main_file | Missing. Tree sheet clipboard paste exists (`trees.rs` SheetCmd::Paste, `input.rs:paste_items_map`); could merge sheets from another `.ohm` | G111 | Drafting | P2 | M |
| 5 | Recent files: 8 most recently opened | main_file | Missing (`menus.rs:167` placeholder). `prefs::load/store` available for desktop; web needs `fsa.js` handle persistence | G85 | Settings | P1 | S |
| 6 | Print Setup: printer, paper size, orientation; print A3 drawing on A4 | main_file | Partial. `print_now_scoped` (`app.rs:1463`) sends PDF to system printer; `PdfOptions` (`render.rs:2286`) has no paper/fit-to-page | G131 | Output | P2 | M |
| 7 | Paste Extended: edit designation, =HLA, +LOC of pasted devices/subcircuit | main_edit, context_drawing_area, context_paste, context_database_component | Missing (`menus.rs:192,982`). `ClipItem` already carries `hla`/`loc`; `paste_items_map` assigns names | G84 / G132 | Drafting | P1 | S |
| 8 | Paste: Place at original position (Shift+O) on another sheet | context_paste | Missing. `Tool::Paste` places at cursor only | G132 | Drafting | P2 | S |
| 9 | Edit > Replace (Ctrl+H): search attribute/text values and replace | main_edit | Missing. Search dialog (`input.rs:2568`) is find and highlight only | G136 (text/attribute part) | Drafting | P1 | M |
| 10 | Change Signals on Selected Pins (Ctrl+W) | main_edit | Missing UI. Model exists: `Device.pin_signals` (`model.rs:2791`) is read by `engine.rs:570` to name potentials | G92 | Connectivity | P2 | S |
| 11 | Signal tree: Place / Assign signal to selection / Signal Properties (rename net) / Load signal structure | context_project_signal | Partial. Highlight works (`panels.rs:830`); others planned. Reuse `pin_signals` or SIG-OUT refs | G92 | Connectivity | P2 | S |
| 12 | Logic lines for signals/conductors; Highlight Signal F6 / Reset Shift+F6 | main_view | Partial. F6 highlight via `hi_nets`; no logic-line overlay between unconnected same-signal pins | G82 / G127 | Connectivity | P2 | M |
| 13 | Group / Ungroup / nested groups / Unplace and Place group / Group Properties | context_drawing_area, main_format | Missing. No group model (grep: no group field in `model.rs`) | G94 | Drafting | P2 | M |
| 14 | Lock / Unlock Objects (key marker, optional password), locked sheet greyed; Lock Structure | context_drawing_area, context_project_*, context_device_table | Missing. No `locked` field anywhere | G94 / G114 | Drafting | P2 | M |
| 15 | Dimension, Running Dimension, Dimension Line graphic, Delete all dimensions, Dimension Properties | main_insert, main_edit, main_format | Missing | G95 | Drafting | P3 | M |
| 16 | Graphic Arc (centre), Arc (3-point), open polyline (double-click ends open polygon) | main_insert | Missing. `ShapeKind::ALL` (`model.rs:477`) = Line, Rect, Ellipse, Curve, closed Polygon, Cloud | NEW | Drafting | P2 | S |
| 17 | Edit Points (add/delete point, delete segment, close shape) and Trim Graphic | context_edit_points, context_drawing_area | Missing; shapes only resize as a whole | G122 | Drafting | P3 | M |
| 18 | Curve Connection (B); change connect line to spline and back | main_insert, context_connect | Missing | G96 | Drafting | P3 | M |
| 19 | Connect Open End / Reconnect Conductors | main_insert, context_drawing_area | Missing; open ends are displayed (View > Open Connection Ends) but not reconnected by command | G96 | Connectivity | P3 | M |
| 20 | Autoconnect From/To Area | main_insert | Partial. Inside Area, Vertical, Horizontal present (`menus.rs` Autoconnect) | G128 | Connectivity | P2 | M |
| 21 | Default Wire indicator: apply default wire type to a clicked connection | main_insert | Partial. `Settings.use_default_wire`/`default_wire_type` apply at creation only | G90 | Connectivity | P2 | S |
| 22 | Insert Cable; Connect Conductors / Connect Cables Continuously from component table | main_insert, context_database_component, context_device_table | Partial. `cables_ui.rs` dialog assigns cores; menu entry planned (`menus.rs:476`); no continuous click-to-assign mode | G89 | Connectivity | P1 | S (menu) / M (mode) |
| 23 | Attribute Text: a placed text that shows a device/sheet/project attribute live | main_insert | Missing on sheets. `render::expand_frame_text` (`render.rs:433`) resolves `{attr:}`, `{sattr:}` for frames only; `FreeText` not expanded | G93 | Drafting | P2 | S |
| 24 | Template symbol / Place Attribute Template / Place on segment | main_insert, context_project_device | Missing | G135 | Drafting | P3 | L |
| 25 | Block and Dynamic Symbol insertion | main_insert | Missing (macros exist but are not blocks) | G135 | Drafting | P3 | L |
| 26 | Levels (L): show/hide object classes and text types | main_view | Missing. `TextType` enum (`model.rs:22`) could key visibility | G97 | Settings | P2 | M |
| 27 | Rulers | main_view | Missing | G97 | Drafting | P3 | S |
| 28 | Window: New View, Tile, Cascade (two sheets side by side) | main_window, context_window | Missing; tabs and Close/Close All only (`menus.rs` Window) | G130 | Drafting | P2 | L |
| 29 | Properties window: live panel for the selected object | main_view | Partial. Modal dialogs via `open_props_for_sel`; no dockable properties pane | NEW | Drafting | P2 | M |
| 30 | Workspace Configurations (save/restore window layout) | main_view | Partial. `PanelLayout` + `set_layout` (`app.rs:3872`) + `prefs` | G97 | Settings | P3 | S |
| 31 | Pin Table | main_view, context_device_table | Missing. Derivable from `Derived.pins`, `pot_of_pin`, `reports::pin_label` | G127 | Reports | P2 | S |
| 32 | Table commands: Add/Remove Column, filter, match case/whole word, sort, Jump to, fit widths, Save/Load configuration, "non-existent attribute as" | context_device_table | Partial. Device Table has filter/sort/jump/batch edit; report tabs only "Export this table as CSV" (`dialogs.rs:107-294`) | G100 / G123 | Reports | P1 | M |
| 33 | Terminal Table edits: Insert Terminal, Internal/External, Swap internal/external, Swap Conductors | context_device_table | Partial. Terminal tab has renumber/reorder only | G87 / G124 | Reports | P2 | M |
| 34 | Tools > Reports > Excel as a real workbook | main_tools | Partial. CSV only (`export_csv`, `app.rs:1809`). `miniz_oxide` present for a minimal .xlsx zip | NEW | Reports | P2 | M |
| 35 | Tools > Reports > Word / Access | main_tools | Missing (hidden planned) | G116 | Reports | P3 | L |
| 36 | Labeling systems: wire, terminal and device marker export for label printers | main_addons, main_tools | Missing. `reports::panel_wiring` (`reports.rs:253`) is the nearest (Wire List for Panel Builder CSV) | G102 | Reports | P2 | M |
| 37 | Customize: menus, toolbars, user add-on commands | main_tools, main_addons | Partial. Key rebinding exists (`keymap.rs` keys.json, `input.rs:2929`); menus fixed | G102 | Settings | P3 | M |
| 38 | Reload Settings from a template (.e3t) | main_tools | Missing. Templates exist (`ProjectTemplate`, Save as Template `app.rs:281`) | G105 | Settings | P2 | S |
| 39 | Calculation | main_tools | Missing | G116 | Settings | P3 | L |
| 40 | Swap Symbol: exchange a placed symbol with another (also unplaced) symbol of the same device | context_drawing_area | Missing (`menus.rs:1069`). Swap `GateInst.gate_no` between gates of one device with the same `GateDef.symbol` | G136 | Drafting | P1 | S |
| 41 | Symbol Properties (per placement) | main_format, context_drawing_area | Partial. `GateInst` rot/scale/hidden texts edited via Device Properties | G93 | Drafting | P2 | S |
| 42 | Assembly Properties | main_format, context_database_component | Partial. Assemblies exist (`trees.rs` Make/Dissolve Assembly) | G93 | Library | P3 | S |
| 43 | Supply Properties / Format > Supply | main_format | Missing | G93 | Connectivity | P3 | M |
| 44 | Format definitions: wire colours, cross-sections, colour table, text types, connection types, attribute lists | main_format | Partial. Attribute lists via `AttrDef.choices`; wire colour/section are free text (`model.rs:3312`) | G129 | Settings | P2 | M |
| 45 | Assign Options to selection | main_edit | Partial. `options_ui.rs` assigns selected devices | G88 | Drafting | P2 | S |
| 46 | Open Referenced Sheets: open every sheet the current sheet's cross-references point to | context_project_sheet, context_drawing_area | Missing. `render::sheet_ref_links` + `render::reference_target` + `goto_sheet` (`app.rs:2576-2620`) | G85 | Drafting | P2 | S |
| 47 | Jump to Tree / Device Tree / Signal Tree / Terminal Plan from canvas | context_drawing_area | Partial. Ctrl+click reveals device or sheet (`input.rs:1482`); no jump to signal tree or terminal-plan row | G122 | Drafting | P2 | S |
| 48 | Terminal strip: Merge Terminals (multi-level), Autosolve strip (end plates/covers), Generate Jumpers on Terminals | context_project_device | Partial. Jumper bridges only drawn on terminal plan (`listpages.rs:563`); no jumper devices, no accessories | G124 | Connectivity | P2 | M |
| 49 | Cable/wire tree: Insert Conductors, Add Shield/Twisted Pair/Bundle, Rename Conductors/Wires, Generate New Wire Name | context_project_device, context_drawing_area | Partial. `cables_ui.rs` edits cores incl. `Core.shield`; numbering is whole-project | G124 | Connectivity | P3 | M |
| 50 | Save to Database for a selected device/component | context_project_device, main_file | Partial. `open_lib_export` (`dialogs.rs:1378`) is project/sheet scoped | G86 | Library | P2 | S |
| 51 | Database: Update in Project per item, Update Device Attributes, Show old versions, Open Hyperlink (datasheet) | context_database_* | Partial. Whole-project `update_from_library` only | G86 / G121 | Library | P2 | M |
| 52 | Place as Graphic / Place as Symbol (symbol without device logic) | context_database_*, context_drawing_area | Missing | G128 / G135 | Drafting | P3 | S |
| 53 | Variants/options tree: packages, configurations, store/restore visibility | context_project_var_opt | Partial. Options only (`options_ui.rs`) | G119 | Drafting | P3 | L |
| 54 | Insert Object / File (embedded PDFs as external documents), Mark for Hyperlink | main_insert, context_project_sheet | Missing | G115 | Drafting | P3 | M |
| 55 | Help: Contents/Search/Index/Quick Tour; About with version and plug-ins | main_help, IDD_ABOUTBOX | Partial. Help shows shortcuts; version only in Messages | G130 | Settings | P3 | S |

Present, no gap: New, Open, Close, Save, Save As, Exit, PDF export with options, Print with scope, DXF/image/E3S
import, Undo/Redo, Cut/Copy/Paste/Duplicate (symbols), Move (Rotate), Rotate/Mirror X/Y, Rotation/Mirroring
dialog (Ctrl+T), Delete, Unconnect Keep/Delete Signals, Select all, Search, Reset Highlight, Zoom, Fit, Adjust
Zoom, Full Screen, Grid, Crosshairs, Connection Types, Status Bar, Device/Sheet/Connection/Cabling/Terminal
tables (as report tabs), Insert Sheet, Field, Terminal Plan, Last Symbol, Text, Connection, Multi-Connection,
Autoconnect Inside Area (3 variants), Align/Distribute, Display order, Highlight all symbols, device Jump,
Delete/Delete Forced, Purge Unused Objects, Rename, Renumber sheets, folder Highlight/Reset, Insert Terminal,
Purge Terminal Strip, Sort Terminals, Insert Terminal Plan, Regenerate/Update report sheets, ASCII and CSV report
export, Verify, Settings, Start Database Editor, Translations, Attribute Definitions, Device Table preselection.

Out of scope: main_edit Node/Adjust Segment Length/Rotate Branch/Edit Node Coordinates/MIL Standard; main_insert
Shared Sheet, Busbar, Default Hose/Tube/Busbar, Mount, Cable Duct, Slot, Contour, Drill Hole, Contact arrangement,
Model view, STEP Model, Freehand; main_file multi-user commands, DGN/VRML/STEP/JT/CGM, DDS-C/Promis/EPLAN/VarCAD/
CADdy/Ruplan/Redlining; main_format Drill/Layers/Pin Design/Wire Materials/Twisted Wires/Functional Units;
context_move pivots; context_drawing_area variant positions, cable duct highlight, hierarchy, formboard, MIL views,
2D views, block/functional assignment; context_project_panel; context_project_DBE; topology/functional ports and
eCheck states; 3D Preview Window; Fluid Settings, Hoses/Tubes.

## 3. Placeholders

Format: label (call sites) -> E3 behaviour -> reuse -> effort. "Hide" means no core value; keep greyed or drop.

- `<Recent Files>` (menus.rs:167) -> 8 MRU projects on File menu -> `prefs::store("recent", Vec<PathBuf>)` on desktop in `file_cmd`/`save`; web stores FSA handles in IndexedDB via `web/fsa.js` -> S (desktop), M (web).
- `As Image...` / `Export as Image...` (menus.rs:159, trees.rs:943,1054,1189) -> sheet(s)/selection to png/jpg/tif/bmp -> new raster `Pen` over `render::draw_sheet`, encode with existing `image` crate (`app.rs:save_png` shows the encode path); scope from `ProjectScope` like `export_pdf_scoped` -> M.
- `DXF/DWG Export...` / `Export DXF/DWG...` (menus.rs:148, trees.rs:939,1050,1185) -> sheet or part as DXF -> new `DxfPen: Pen` writing R12 LINE/LWPOLYLINE/CIRCLE/TEXT; round-trip test through `dxf.rs` parser -> M.
- `Drawing Export...` / `Export Drawing...` (menus.rs:147, trees.rs:938,1049,1184) -> .e3p ASCII design export -> nearest useful equivalent: "Export sheets as .ohm" reusing tree sheet clipboard serialisation (`trees.rs:2987`) -> M; otherwise hide.
- `Drawing...` import (menus.rs:134) -> merge .e3p into project -> "Merge sheets from .ohm project" via `paste_items_map` / sheet paste -> M.
- `E3 Project (.e3s) Export...` (menus.rs:149) -> not an E3 menu item as such; `e3s_export.rs` is record-stream only -> L, keep hidden (G103).
- `Print Setup...` (menus.rs:165) -> printer/paper/orientation -> add target paper + fit-to-page to `PdfOptions` and the PDF dialog (`app.rs:open_pdf_dialog`) -> M.
- `Paste Extended` (menus.rs:192,982) -> paste with editable designation/=HLA/+LOC -> small dialog before `Tool::Paste`, writes `ClipItem.hla/loc` and a rename rule into `paste_items_map` (`input.rs:1081`) -> S.
- `Unconnect Conductors/Hoses/Tubes` (menus.rs:212) -> remove cable cores from a connection -> clear `Core.from/to` for cores on the selected wire (`cables_ui.rs`) -> S for conductors; hoses out of scope.
- `Node`, `Adjust Segment Length`, `Rotate Branch` (menus.rs:215-217) -> formboard -> hide (G106).
- `Change Signals on Selected Pins` (menus.rs:233, Ctrl+W) -> drag area, give pins a signal -> dialog writing `Device.pin_signals` for pins of selected gates; `engine.rs:570` already names potentials and flags conflicts -> S.
- `Assign Options...` (menus.rs:234) -> assign option to selection -> open `options_window` with selection (`options_ui.rs:selected_devices`) -> S.
- `Contour...` (menus.rs:236,444) -> panel/model contours -> hide (out of scope).
- `Group Objects` / `Ungroup Objects` / `Select Group` / `Group Properties...` (menus.rs:245-247,525; trees.rs:960,1094,1219) -> graphical group incl. nested, select/move as one -> new `groups: BTreeMap<Id, Group>` in `Project` with member `Sel` list; selection expansion in `selection_snapshot`. Tree "Group Objects" is a different thing (structure, G114) -> M.
- `Levels...` (menus.rs:270) -> toggle visibility per object class/level -> view-only filter set keyed by `TextType` + object kind, consulted in `render::draw_sheet` (screen only, PDF optional) -> M.
- `Rulers` (menus.rs:272) -> ruler bars with graduations -> paint in canvas using zoom/pan and `Settings.grid_mm` -> S.
- `Highlight Conductor Logic Lines of Signal` (menus.rs:285,1115; panels.rs:835; trees.rs:2381,2563) -> dashed logic lines between pins of one signal not graphically joined -> overlay from `Derived.potentials`/`pot_of_pin` drawn in `EguiPen` only -> M.
- `Sheet Overview` (menus.rs:321) -> thumbnail overview window -> reuse Preview pane renderer per sheet -> M, P3.
- `DB Object Relations` (menus.rs:331) -> not described in slice A pages; "where used" for a library item could reuse `Project::devices` scan -> S, P3.
- `3D Preview Window` (menus.rs:334) -> hide (G107).
- `Pin Table` (menus.rs:341) -> table of all pins: device, pin, signal, connected to -> new `ReportKind::Pins` from `Derived.pins` + `reports::pin_label/pin_place` -> S.
- `Workspace Configurations...` (menus.rs:373) -> named layouts -> `prefs` list of `PanelLayout` + tab choices -> S.
- `Clipboard Window` (menus.rs:374) -> clipboard structure tree with merge -> low value; hide -> M.
- `Shared Sheet` (menus.rs:404) -> panel/formboard region -> hide (G104).
- `Block...`, `Dynamic Symbol` (menus.rs:417,421) -> block devices / ad hoc symbol from pins -> G135, L; hide until designed.
- `Dimension`, `Running Dimension`, `Dimension Properties...` (menus.rs:439,440,524) -> measured dimension objects -> new shape kind with measured text; reuse `SheetShape` styling and `shapes.rs` hit-test -> M.
- `Attribute Text...` (menus.rs:445) -> text bound to an attribute -> let `FreeText.text` use `{attr:..}`/`{sattr:..}`/`{dev:..}` tokens expanded by `render::expand_frame_text` at draw time; picker lists `attr_defs` -> S.
- `Variant Text...` (menus.rs:446) -> text visible per variant -> hide (G104).
- `Curve Connection` (menus.rs:451) -> spline connection -> new wire geometry flag; G96 -> M, P3.
- `Reconnect Connection` / `Connect Open End` (menus.rs:455,456) -> join open line ends -> use open-end detection behind View > Open Connection Ends and `Tool::Wire` -> M.
- `Default Wire` (menus.rs:473) -> click connections to give them the default wire -> click tool setting `Wire.color/section` from `Settings.default_wire_type` -> S.
- `Default Hose/Tube` (menus.rs:474), `Hoses/Tubes` (menus.rs:588), `Fluid Settings...` (menus.rs:638) -> fluid -> hide.
- `Update connector pin terminal` (menus.rs:475) -> cavity parts -> hide (out of scope).
- `Cable...` (menus.rs:476) -> Insert Cable dialog -> open `cables_dialog` (`cables_ui.rs`) on a new cable -> S.
- `Template Symbol` (menus.rs:477) -> attribute template on a connect line -> G135, L.
- `Mount...`, `Cable Duct...` (menus.rs:486,487) -> panel objects -> `panel_ui.rs` rails/ducts; G91 -> M, P3.
- `Object...`, `File...`, `Insert File...` (menus.rs:489,490; trees.rs:1162) -> embed external docs -> hide (G115).
- `Assembly Properties...` (menus.rs:501) -> properties of an assembly -> Device Properties on the assembly head (`devprops.rs`) -> S.
- `Symbol Properties...` (menus.rs:505,1184) -> per-placement symbol data -> small dialog over `GateInst` rot/scale/hidden/variant -> S.
- `Signal Class Properties...` (menus.rs:522), `Signal Format...` (menus.rs:1116, panels.rs:837) -> not described in slice A pages (Format lists no signal class) -> defer to the slice that covers signals.
- `Supply Properties...` (menus.rs:523) -> supply definitions -> no model; P3, M.
- `Customize...` (menus.rs:555) -> menus/toolbars/user commands -> start by opening the existing key rebinding dialog (`input.rs:2929`); full menu customisation needs G109 command registry -> S then L.
- `Calculation` (menus.rs:560) -> licensed calculations -> hide (G116).
- `Export Report to Word...` / `Export Report to Access...` (menus.rs:601,604) -> hide; offer .xlsx instead (finding 34).
- `Reload Settings...` (menus.rs:629) -> replace project settings with a template's -> pick a template (`ProjectTemplate` or library template), copy its `Settings` (+ attr_defs, frame) with undo -> S.
- `Labeling Settings...` (menus.rs:652) -> marker export setup -> CSV/marker export of device tags, terminal numbers and wire numbers built on `reports::panel_wiring` and `listpages::terminal_pages` -> M.
- `Open Referenced Sheets Read-Only` (menus.rs:996; trees.rs:936,1044,1168,1181) -> open every sheet referenced by this sheet's cross-references -> `render::sheet_ref_links` + `reference_target` + `goto_sheet`; drop "read-only" (single user) -> S.
- `Open read only` (trees.rs:935,1043,1180) -> multi-user read access -> hide; or tie to Lock Objects on sheet.
- `Lock Objects` (menus.rs:1038; trees.rs:949,1074,1207,2361,2483,2549) and `Lock Structure` (trees.rs:948) -> lock against edit, key marker -> `locked: bool` on gates/texts/shapes/images/fields/sheets; guard in `delete_selected`, move and props -> M.
- `Swap Symbol` (menus.rs:1069) -> exchange placed symbol with another symbol of the device -> pick target gate (placed or unplaced) with same `GateDef.symbol`, swap `gate_no`, keep x/y/rot -> S.
- `Ignore for Cabling Table` / `Allow for Cabling Table` (menus.rs:1119; trees.rs:962-963,1096-1097,1221-1222,2405-2406,2566-2567) -> exclude object from cabling table -> device/sheet attribute read by `reports::wires`/Cables report -> S, P3.
- `Place` (signal tree, panels.rs:836) -> assign tree signal to an object -> place SIG-OUT ref named after the signal (`start_place_comp("SIG-OUT")`) or set `pin_signals` -> S.
- `Signal Properties...` (panels.rs:838) -> rename signal -> rename SignalRef devices or set `pin_signals` across the potential -> S.
- `Cut` (device/strip tree, trees.rs:2350,2478,2544) -> cut devices to clipboard -> reuse `copy_selection` + Delete with placed gates parked -> M (G117).
- `Cut External` (trees.rs:1063,1197,2351,2479,2545) -> cross-instance clipboard -> hide.
- `Delete Forced` on sheet folder (trees.rs:1073) -> E3 defines it for devices only; hide on folders.
- `Previous Sheet` / `Next Sheet` (trees.rs:1213-1214) -> sheet jump -> call `step_sheet(-1/1)` (`app.rs:2620`), already bound to `Cmd::PrevSheet/NextSheet` -> S (trivial).
- `Mark for Hyperlink` (trees.rs:1217) -> hide (G115).
- `Place New Device View...` (trees.rs:2345) -> further view symbol of a device -> G91; hide for core.
- `Save to Database...` (trees.rs:2382,2564) -> save selected component -> `open_lib_export` preselected with the device's component -> S.
- `Search Configuration...` / `Load Search Configuration...` (trees.rs, 6 sites each), `Structure Node Properties...` (trees.rs:1109) -> not described in slice A beyond the label (Component Table search config) -> G114.

## 4. Top 8 recommendations

1. **Paste Extended (G84/G132).** User copies a motor-starter circuit, presses Ctrl+Shift+V, a dialog shows each pasted device with its new designation plus fields for =HLA, +LOC and "renumber from"; OK starts the paste tool. Touches `input.rs:start_paste/paste_items_map` (ClipItem.hla/loc already exist) and a new `Dialog`. Test: pasted devices land in the given =/+ with unique names.
2. **Swap Symbol (G136).** Right-click a relay contact, Swap Symbol lists the device's other gates with the same symbol (placed or not); choosing one exchanges the gate numbers so 13-14 becomes 23-24 in place and cross-references update. Touches `menus.rs:e3_context_menu`, a `Project::swap_gates` in `model.rs`. Test: pins, xrefs and wire connectivity follow the swap.
3. **Image and SVG export (G134/G112).** File > Export > As Image/SVG and the tree entries export the chosen scope (sheet, folder, project) at a chosen DPI, one file per sheet. Implement `SvgPen` and a raster pen over `render::draw_sheet`, encode PNG/JPEG with the existing `image` crate; web uses `web::download`. Test: SVG element counts match a `Count` pen; PNG has the expected pixel size.
4. **DXF export (G103).** File > Export > DXF writes each sheet (or the selection) as R12 DXF in mm, Arial text style, layers per object class. A `DxfPen: Pen` reuses all rendering; a unit test re-imports the output through `dxf.rs` and compares entity counts. High value for UK clients who receive AutoCAD.
5. **Change Signals on Selected Pins and Signal Properties (G92).** Ctrl+W on a selection opens a dialog listing pins with their current signal; the user types L1/N/24V; `Device.pin_signals` is written and `engine.rs` renames the potential (conflict check already there). Signal tree Signal Properties renames a net the same way. Test: potential name follows, conflict raises Verify error.
6. **Report tables with columns, filter and jump, plus Pin Table (G100/G123/G127).** Give every report tab the Device Table's filter/sort/jump and an Add/Remove Column list of attributes, saved per project; add `ReportKind::Pins`. Touches `reports.rs`, `dialogs.rs:107-294`, `model.rs:ReportKind`. Test: column config survives save/load; pin rows equal `Derived.pins` count.
7. **Recent files and Open Referenced Sheets (G85).** File menu lists the last 8 projects (desktop via `prefs`, web via stored FSA handles); sheet context "Open Referenced Sheets" opens every sheet the current sheet's cross-references point to as tabs. Touches `menus.rs`, `app.rs:file_cmd/save`, `render::sheet_ref_links`. Test: MRU ordering/dedupe; referenced set for the demo sheet.
8. **Attribute Text and Edit > Replace (G93/G136).** Insert > Attribute Text places a free text holding `{attr:Name}`/`{sattr:..}`/`{dev:..}` tokens rendered through `expand_frame_text`; Ctrl+H Replace searches free texts, device functions and attribute values, previews hits, replaces with one undo step. Touches `render.rs` FreeText draw, `input.rs` search dialog. Test: token expands on screen and PDF; replace count and undo.

Close runners-up: Print Setup with fit-to-paper (G131), Default Wire click tool (G90), Reload Settings from template (G105), open polyline and arcs (NEW), marker/label export (G102), native .xlsx (NEW).
