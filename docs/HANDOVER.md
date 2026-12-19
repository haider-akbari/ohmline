# Handover

Updated 19 Dec 2026. This note is for whoever picks Ohmline up next, a person or an agent. It covers where the project stands, what to do next and the decisions already made. Read [AGENTS.md](../AGENTS.md) first for the hard rules, commands and code map.

## Current work in progress

### E³ Reference Manual audit and first features (first on `claude/ecstatic-newton-dwioqc`, finished on `claude/sharp-darwin-t678ax`, 19 Dec 2026)

All 933 pages of the E³ Reference Manual were read and compared with Ohmline; findings are in
[20_E3_REFERENCE_AUDIT/](20_E3_REFERENCE_AUDIT/README.md) (README has the consensus priority list).
Built on this branch, each with tests (`cargo test --bins --examples` passes: 248 + 150 + 142 + 142):

| What | Where | Tests |
|---|---|---|
| DXF export (R12/AC1009, mm, Arial style, layer per colour, one file per sheet) : File ▸ Export ▸ DXF, sheet/folder/project tree ▸ Export DXF (G103) | `src/drawexport.rs` `DxfPen`, `sheets_dxf`; `app.rs` `export_drawing`, `DrawFormat`; `trees.rs` `SheetCmd::Draw` | `g103_*` (re-imports through `dxf.rs`) |
| SVG export (sheet in mm, embedded images) : File ▸ Export ▸ As Image (SVG), tree ▸ Export as Image (SVG) (G134) | `drawexport.rs` `SvgPen`, `sheet_svg`; `model.rs` `EmbeddedImage::png_base64`; `web.rs` `write_folder_as` | `g134_*` |
| Pin Table / Pin List report (`ReportKind::Pins`): View ▸ Pin Table, Tools ▸ Reports Open/Sheet/ASCII, CSV (G127) | `reports.rs` `pins`; `model.rs` ReportKind | `g127_*` |
| Edit ▸ Replace… (Ctrl+H): free texts, sheet titles/attributes, device functions/symbol texts/attributes, project attributes; match case, whole word; preview; one undo step (E³ Edit ▸ Replace, G136 text part) | `model.rs` `replace_text`, `ReplaceOpts`, `Project::replace_all/preview`; `input.rs` Replace window; `keymap.rs` `Cmd::Replace`; `app.rs` `replace_texts` | `g136_*` (in `drawexport.rs` test module; move to `engine.rs` if preferred) |

**Follow-up done on `claude/sharp-darwin-t678ax`:**
1. Menu audit script counts and crosswalk updated, doc 18 appendix regenerated; `--check` passes.
2. Web build run. In the web app (headless Chromium): File ▸ Export shows DXF and As Image (SVG); both download, the DXF has R12 entities with an Arial style, and the SVG renders at paper size. Edit ▸ Replace and Ctrl+H open it; a replace of CONVEYOR → PUMP previewed and changed 4 texts. Fixed there: while *Find what* was empty the window pulled focus back to it every frame, so *Replace with* could not be filled first.
3. Rows G103, G127, G134, G136 updated in docs 11 and 18 (still open: DWG, PNG, component/symbol Replace).

**Still not done:** open an exported DXF in AutoCAD or BricsCAD; try the desktop build interactively; undo of Replace was checked only by its test.

**Signal naming (G92 core), branch `claude/sharp-darwin-t678ax` after PR #76:**

| Feature | Code | Tests |
|---|---|---|
| Edit ▸ Change Signals on Selected Pins… (Ctrl+W): pins of the selected symbols in reading order, current signal, editable pin signal; *Signals* field fills them in order from `DI0..DI7` / `L1..L3, N, PE`; one undo step | `engine.rs` `expand_signal_list`, `pins_of_gates`, `set_pin_signals`; `app.rs` `open_change_signals`, `apply_change_signals`, `SigPinsDlg`; `input.rs` dialog; `keymap.rs` `Cmd::ChangeSignals` | `g92_signal_lists_*`, `g92_pins_of_selected_*`, `g92_change_signals_*` (app) |
| Signals tree ▸ Signal Properties… and Wire Properties ▸ Signal ▸ Rename…: names an unnamed signal (on its first device pin) or renames one on every reference and pin signal, parked options too; a name another signal has is refused (joining is done on purpose with Ctrl+W) | `engine.rs` `rename_signal`, `name_potential`; `app.rs` `open_signal_props`, `apply_signal_name`, `SigNameDlg`; `panels.rs` `SIG_PROPS_REQ`; `dialogs.rs` Wire Properties | `g92_naming_*`, `g92_an_existing_name_*` |

Tried in the web app (headless Chromium): Ctrl+A then Ctrl+W on sheet 1 lists 14 symbols' pins; `L1..L3` + Fill in order + OK logs "Signals changed on 3 pins"; Signal Properties on `#2` with Enter names it MOTOR_U (4 pins). Still open in G92: signal-tree Place, Signal Format (`<.SHEET>`, `<.GRID>`), signal classes.

**Sort Terminals without renaming (G152, part):** Devices tree ▸ strip ▸ Sort Terminals… now asks Terminal number (natural: 1, 2, 10, PE) / Placement column by column / Placement row by row and writes only `strip_order`; "Renumber afterwards from" is an option, off by default (before, the command always renumbered 1..n). `model.rs` `sort_strip`, `StripSort`; `app.rs` `apply_sort_strip`, `SortStripDlg`; test `sort_terminals_orders_a_strip_without_renaming_unless_asked`. Tried in the web app on -X1. Open: Cable, Jumper and Sort file modes (the manual's sort-file page could not be fetched; don't guess its `#` `&` `!` `$` `?` rules).

**Attribute Text (G93 part):** Insert ▸ Attribute Text… (owner: the selected symbol's device, the sheet or the project; attribute list; NAME=VALUE option; live preview) places a free text next to the symbol and selects it. `FreeText` has an optional `owner` device; `render::free_text_string` fills `{dev}`, `{function}`, `{article}`, `{description}`, `{dattr:Name}` (device, else component attribute) and then the title-block placeholders, so **every free text now expands known `{…}` placeholders** (unknown ones stay as typed). Used by drawing, picking (`input::text_box` takes the project) and all exports. Test `g93_attribute_text_shows_live_device_sheet_and_project_values` (includes SVG). Tried in the web app: -Q1 ▸ Setting range=4-6.3 A placed. Open: the text does not move with its symbol; attribute text nodes inside symbols (`TextType`), Swap Symbol.

**Paste Extended (G84, G132 part):** Edit ▸ Paste Extended… (Ctrl+Shift+V, also on the drawing's context menu) opens a dialog listing the copied devices (terminals: one row per strip) with a new-name field each, =HLA / +LOC and "Keep the copied names where they are free". Paste then works as usual; empty fields mean the next free name and the area where it lands; a taken name logs a W - message and the next free name is used. The options are cleared after that paste (`paste_at`) and by a normal Paste. `app.rs` `PasteExt`, `open_paste_extended`; `input.rs` `start_paste_extended`, `paste_items_map`; test `paste_extended_gives_typed_names_and_area_and_is_one_undo_step`. Open: renumbering connection/attribute options of E³'s dialog.

**Next features** (from the audit's consensus list, in order): NC pins, Recent Files, bulk-table widget. Each slice file's "Top 8" gives concrete behaviour and the code to touch.


- Step 4 (PR open, not merged): tree clipboard. Ctrl+X / C / V (and the menus) in the Sheets tree copy or move sheets; a copy brings its whole drawing with new devices. In the Devices tree, Copy pastes unplaced copies into a folder, Cut moves devices. Open: Paste Extended, Cut External, the drawing clipboard for texts / shapes / images / fields.
- Known gaps from PR #68: kept pin signal names are not shown in the UI; G82 only relabelled; desktop app not tried.

## State of `main`

- Head: `90f665a`, the merge of PR #69 (step 3). CI passed.

## Delivered recently

| PR | What |
|---|---|
| #52–#55 | Revision management |
| #60, #62–#64 | ELCAD reference gaps G57–G59 (templates and standard sheets, documents within a project, `/RA1.7` cross-references); user issues U21–U26; whole-strip rename in the Device Table |
| #65 | U27: user-defined hierarchy for the Sheets, Devices and Signals trees (Tree Control Properties ▸ Sort by, up to five keys, presets, Devices info column and placed filter; saved in `settings.trees`; code in `src/treecfg.rs`) |
| #65 | Two audits against the E³ help, merged into one register: doc 18 (menus and context menus, G75–G136) and doc 19 (project window, B8 and G137–G149) |
| #65 | Fixes: B8 (Delete / Ctrl+C / X / V in a focused tree no longer hit the drawing), G140 (delete query with "Don't show again"), G142 (device Delete for unplaced devices), G138 (folder Open / Close all its sheets), G117 folder part (Rename on =HLA folders, Highlight, Reset Highlight), G139 (new sheet number per =HLA / +LOC) |
| #66, #67 | Menu audit folded into #65; this handover note |
| #69 | Step 3: stored =HLA / +LOC nodes, Structure Node Properties (G137, G114 part) |
| #72 | Production audit (doc 20): one BOM grouping for list/CSV/HLA lists, strips and cables in the BOM, missing-component / article / unnumbered-wire checks, ferrules show wire numbers only, terminal destinations across signal references, data safety (library backup, load repair, per-window autosave, crash log), shared library/revisions, PNG images, faster cross-references |
| #73 | Signal references: reference type (Auto star / Auto point to point), reference format, Connect-to filter for referred references |
| (this PR) | Audit rest: E³ import leaves devices without a part out of the BOM and reports article/description gaps; CSV with UTF-8 mark and `,`/`;` choice; one natural sort key everywhere |
| #68 | Step 2: empty menu containers, Keep / Delete Signals, Align objects, multi-selection, report dispatch, command scope, honest export labels (G75–G81, G83, G103) |
| #68 (open WIP) | G75–G83 / G103 menu and selection corrections; invoked-object scoping and empty-scope warnings under G81. Native/web CI green at `1ef3137`; interactive frontend verification pending. |

## Where the status lives

| Document | Holds |
|---|---|
| [11_GAP_AND_BUG_REPORT.md](11_GAP_AND_BUG_REPORT.md) | One row per gap group with its status. Start here for "what is open" |
| [18_E3_MENU_CONTEXT_GAP_LOG.md](18_E3_MENU_CONTEXT_GAP_LOG.md) §7 | **The one ordered work list** for G75–G149 and B8 |
| [19_PROJECT_TREE_AUDIT.md](19_PROJECT_TREE_AUDIT.md) | Trees, Tree Control Properties, sheet and =HLA / +LOC management; table mapping its first IDs to the current ones |
| [17_ELCAD_REFERENCE_GAP_LOG.md](17_ELCAD_REFERENCE_GAP_LOG.md) | G57–G74 against the two reference ELCAD sets; G60–G74 open |
| [13_USER_ISSUE_LOG.md](13_USER_ISSUE_LOG.md) | U1–U27 as the user reported them; only U20 is open (it is G60–G74) |
| [ohmline-gap-log.md](ohmline-gap-log.md) | G1–G56 and the audit round summaries |

Other open items in doc 11: G18 (BOM sheet layout of the E³ template), G19 (partial: PDF security and compression not done) and G47 (partial: image import done; see its row for the rest).

## Next

Merge step 4, then step 5: the P1 reuse slice of doc 18 §7 (G82, G85–G89, G92, G96, G98, G100, G105, G123, G134, G136, G143).

## Decisions already made

- **Placeholders stay** (user, 18 Dec 2026). Greyed "planned" menu items and the Show Planned Commands option are kept. Do not hide or remove them under G75 or G103.
- **Sheets tree structure** is =HLA ▸ sheet code ▸ sheets (U22). The location is written after the sheet name.
- **Sorted trees are a view.** Dropping a sheet on a sorted folder sets = / + only where its levels name them. F2 and folder Rename work on the given structure's =HLA (and, in the Devices tree, +LOC) folders only.
- **Sheet names are unique in the whole project** (`rename_sheet`). E³ allows the same name under different nodes; Ohmline does not, so G139 skips numbers used elsewhere.
- **One highlight style.** Folder Highlight uses the existing magenta frame; E³'s colour and width dialog is not copied.
- **Tree copy and paste** keys in a tree only log a message until G117 / G132 are done.
- Never copy the user's or third parties' drawings into the repository, and do not rebuild a reference drawing as a template ("old wine in a new bottle").

## Working notes

- After any menu change run `python3 -B tools/generate_menu_audit.py --check`. When a planned item becomes a command, update its expected counts (`EXPECTED`, `EXPECTED_TOTAL`, `EXPECTED_FUNCTIONS`, `EXPECTED_ACTIVE*`) and crosswalk (`LABEL_ISSUES`, `ACTIVE_LABEL_ISSUES`, `active_issue`), then run it without `--check` to regenerate doc 18's appendix.
- Wasm check: `cargo check --target wasm32-unknown-unknown`.
- Web check: `bash tools/build-web.sh`, serve `dist/` on port 8080 and drive it with Playwright. egui repaints only on input, so move the mouse before a screenshot and leave about 1 s between clicks.
- The E³ help is online at the link in AGENTS.md; doc 19 cites the pages used.
- `docs/README.md` is empty; it should become an index of `docs/`.
- Update the G / U rows in docs 11, 18 or 19, 13 and the gap log with each fix, and put the IDs in the commit message.
