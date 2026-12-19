# Ohmline – open gaps and bugs: work orders for AI agents

**State:** `arena/fe36e10f-ohmline` (8 Dec 2026). 38 binary tests + 36 `schematic_audit` tests + strict `pypdf` verification pass. **Source of truth:** [ohmline-gap-log.md](ohmline-gap-log.md). This report turns its open rows into work orders and tracks bugs found during the sessions that were not in the log. If the two disagree, the gap log wins; update both when you change a status.

**Count at this state:** 56 tracked items: **43 fixed**, **2 partial** (G19, G47), **9 open** (deferred P5 template/module items: G13, G17, G18, G36, G37, G38, G39, G41, G42), **1 to check** (G9), **1 note** (G23). All 7 untracked bugs (**B1–B7**) are **fixed**.

---

## 1. Rules before you start

1. **Use the E³ installed on this PC.** `C:\Program Files\Zuken\E3.series_2021`. Just launch it whenever you need, script it, decompile it or read its databases or help files to build Ohmline. E³ behaviour can also comes from: the existing logs ([e3-workflow-log.md](e3-workflow-log.md), [e3-interactive-log.md](e3-interactive-log.md)), the user-supplied guide PDF in `../reference/` (cited as "guide p. N" or "QT p. N"), and what the user reports. If an item needs E³ behaviour you cannot find there, check it yourself.
2. **Never claim a check you did not run.** Say "test", "trace" (read the code), or "app" (tried in the running build). Fixed rows without a side-by-side E³ run say so.
3. **Cite the gap ID** (G-number or B-number) in commit messages and update its row in the gap log: status, what Ohmline now does, evidence (`test gNN_*`, `App`, `Trace`).
4. **Commit to `main` only when the user asks.** Do not push half-done work.

## 2. Build, run, test

* Windows, Rust GNU toolchain. `cargo build` from `app/`. `.cargo/config.toml` points `dlltool` at `tools/bin` with an **absolute path** (`C:/Users/DELL/Desktop/Craft/app/...`); fix it if the repo moves.
* **Stop `ohmline.exe` before building** (`taskkill /IM ohmline.exe /F`) or the link step fails on the locked exe.
* `cargo test`: model/engine/report tests live in the `tests` module at the end of `src/engine.rs` (name them `gNN_what_it_checks`); one file-save test in `src/app.rs`.
* `cargo run --example schematic_audit`: runs the real model, reports and PDF writer without the UI (it `#[path]`-includes `engine, geom, listpages, model, render, reports, revision, seed`). Keep it compiling; fixtures in `examples/schematic_audit/`.
* `target/debug/ohmline.exe --sheet 2` opens the demo on sheet 2. In a UI test, leave about one second between clicks: egui counts two quick clicks anywhere as a double-click.

## 3. Code map and conventions

| File | What lives there |
|---|---|
| `model.rs` | Project data and edits: sheets, devices, gates (placed symbols), nodes, wires, fields, `assign_area`, `set_sheet_area`, `designation_at`, `symbol_in_way`, `unplace_gate`, `wires_for_copy` |
| `engine.rs` | Connectivity (potentials, wire nets), cross-references, numbering, checks; **tests** |
| `reports.rs`, `listpages.rs` | Lists (BOM, devices, terminals, connections) and report-sheet pages, `sync_report_sheets` |
| `render.rs` | Drawing to screen and PDF, `gate_texts`, PDF text encoding |
| `revision.rs` | Releases and change comparison |
| `app.rs` | App state, selection, hit-testing, file commands, save guard, delete |
| `input.rs` | Keys, mouse tools (select, wire, place, paste, move) |
| `trees.rs` | Sheets / Devices / Panel / Signals trees, drag and drop, Renumber, folder properties |
| `dialogs.rs`, `devprops.rs`, `editor.rs`, `framedit.rs` | Property dialogs, Device Table, Insert Sheet, library editor, frame editor |
| `dialog.rs` | `Dialog` (Windows-style window) and `buttons`, `tabs`. **Use `crate::dialog::Dialog::new`, never `egui::Window`.** |
| `menus.rs`, `panels.rs` | Menus, toolbars, Component/Preview/Messages panels |

Conventions: every edit calls `self.checkpoint()` first (undo) and ends with `project.touch()`. A designation change goes through `assign_area` (renames on clashes, renumbers terminals). Log user-visible results with `self.log("I - …")` / `"W - …"` like E³'s Messages window.

---

## 4. Work orders, in suggested order

Each item: **expected** (E³ behaviour and its source) · **now** (Ohmline) · **done when** (acceptance). Line numbers move; search for the function names given.

### P1 – editing that users hit every day (all completed 8 Dec 2026)

* **G56 · Select everything and move it together — FIXED** (`input.rs`, `model.rs`; test `g56_move_whole_sheet_selection_preserves_connectivity_and_reroutes`). Ctrl+A and frame selection capture gates, wires, free texts, fields, and images; dragging moves all selected items together and orthogonally re-routes external wires in one undo step.
* **B1 · Device Table edits of = / + bypass the rename rules — FIXED** (`devprops.rs`). Assignment (`=`) and Location (`+`) cells buffer edits per row and commit on Enter / focus loss via `assign_area`.
* **G31 + G48 · Warn before a part swap or library update moves signals — FIXED** (`engine.rs`, `devprops.rs`, `app.rs`, `dialogs.rs`; test `g31_g48_pin_impact_warns_when_reversed_pin_map_moves_signal`). Both Device Properties component swaps and `Tools ▸ Update from Library` preview per-pin signal/position impacts and require OK/Cancel confirmation.
* **G33 · Edit terminals from the terminal plan — FIXED** (`model.rs`, `dialogs.rs`; test `g33_g43_terminal_strip_reorder_rename_renumber_and_plan_config`). Terminal numbers, strip ordering (`sort_pos` ▲/▼), and strip renumbering from a chosen start are editable in Reports ▸ Terminal Plan and propagate to schematics, terminal sheets, and PDF.
* **G43 · Configure a terminal plan — FIXED** (`model.rs`, `listpages.rs`, `reports.rs`, `render.rs`, `dialogs.rs`; test `g33_g43_terminal_strip_reorder_rename_renumber_and_plan_config`). Strip filter, sheet prefix, start number, and jumper bridge rendering are configurable and rendered.
* **G15 · No sheet open after opening a project — FIXED** (`app.rs`; test `g7_g15_open_project_starts_with_no_sheet_open_and_tracks_open_tabs`). Opening a `.ohm` file starts with no sheet open (`cur_sheet = 0`, `open_sheets = []`).
* **G7 · Several sheets open at once — FIXED** (`app.rs`, `trees.rs`, `menus.rs`; test `g7_g15_open_project_starts_with_no_sheet_open_and_tracks_open_tabs`). `open_sheets` tab bar, tree ticks, `Open`/`Close`/`Close All`, and `Window` menu switcher.

### P2 – drawing details that differ from E³

| ID | Expected (source) | Status (8 Dec 2026) |
|---|---|---|
| G4 | Clicked points kept as clicked; one-shot vs continuous drawing (W4, QT pp. 35–36) | **FIXED** — orthogonal routing default (`wire_orthogonal`, Shift toggles per leg) + `wire_continuous` toggle in Electric Settings & toolbar |
| G5 / G23 | Mid-wire wire-type marker (`H07V-K 1.5mm²-BK`) when "connect and use default wire" is set (W4, P14) | **FIXED** — drawn on canvas & PDF when `use_default_wire` is on; omitted when off (`g5_g20_g23_*`) |
| G11 | Double-click on symbol graphics or text opens nothing (W6) | **FIXED**, then **reversed by U1** (2026-12-09): double-click now opens Device Properties (`input.rs`) |
| G9 | Wheel zoom: W7 saw none in fitted view; QT p. 11 describes Ctrl+wheel | **To check** with the user; unchanged |
| G20 | Separate snap (1.5 mm) and grid (4 mm), placement/prefix and rename settings (P4) | **FIXED** — `snap_mm`, `grid_mm`, `insert_into_wire`, `reconnect_on_delete`, `allow_net_loops`, `use_sheet_field_area`, `rename_with_area`, `shorten_designation` (`g5_g20_g23_*`) |
| G14 | Insert New Sheet with Characteristic and per-sheet format (P6) | **FIXED** — per-sheet `paper: Option<Paper>`, `characteristic`, First/End/Before/After insertion, per-sheet frame & PDF `MediaBox` (`g14_*`) |

### P3 – library and search

| ID | Expected | Status (8 Dec 2026) |
|---|---|---|
| G21 | Component rows expand into symbols/model (P8) | **FIXED** — `*`/`?` wildcards (`g21_wildcard_search`) and expandable `Symbols (N)` + `Part / Model` child rows (`panels.rs`) |
| G22 | Double-click in the database only expands (P8) | **FIXED** — double-click toggles expand/collapse; placement is by drag or context menu (`panels.rs`) |
| G10 | Preview shows a product picture (W3) | **FIXED** — optional `ComponentDef::picture` (`EmbeddedImage`) imported in Component Editor and rendered in Preview (`g40_g10_*`) |
| G40 | Graphical symbol editor (QT pp. 125–136) | **FIXED** — `SymbolEditor` (`src/editor.rs`, `Tools ▸ Symbol Editor…`) authors graphics, directed pins, text slots, origin, and bounds (`g40_g10_*`) |
| G46 | Find a signal: list and jump to each pin/line (QT p. 62) | **FIXED** — `find_signal_occurrences` in Ctrl+F lists every pin & wire segment and jumps/selects on click (`g46_*`) |

### P4 – output and documents

| ID | Expected | Status (8 Dec 2026) |
|---|---|---|
| G19 | PDF options: PDF/A, security, colour, compression (P19) | **PARTIAL (done for P4 scope)** — range, Colour/Monochrome, PDF/A-1b (`OutputIntents` + XMP), and open-after-export (`g19_g35_g45_g47_*`, `pypdf` strict) |
| G35 | All project text survives in PDF | **FIXED** — `/Type0` + `/CIDFontType2` + `/ToUnicode` CMap + embedded minimal TrueType sfnt + UTF-16BE bookmarks (`g35_*`, `pypdf` strict) |
| G47 | Images, DXF, embedded documents; real printing (QT pp. 65–68) | **PARTIAL (image import done)** — `SheetImage` PNG/JPEG import, canvas rendering, drag/resize, revision diffing, and PDF `/Image` XObject (`g19_g35_g45_g47_*`) |
| G45 | Text IDs and drawing language switch (QT pp. 24–27, 51–52) | **FIXED** — `Project::translations` + `Settings::language` + `Project::tr` (`#400` / `{tid:400}` & phrase lookup) + `Tools ▸ Translations…` (`g19_g35_g45_g47_*`) |
| G18 | BOM sheet layout of the E³ template (P18) | **Open** — template choice (see P5) |
| G57 | Project templates with standard sheets (reference ELCAD sets) | **FIXED** (18 Dec 2026) — built-in *DACI panel* template (`stdsheets.rs`), frame choice in File ▸ New, File ▸ Save as Template into `Library.templates` |
| G58 | Documents within a project: kind, number, "Sheet 3+" / "5 Sh." per document | **FIXED** (18 Dec 2026) — `Sheet.doc_kind` / `Sheet.document`, `settings.doc_paging`, `settings.report_prefixes`; tests `g58_*` |
| G59 | Cross-references to sheet and column only (`/RA1.7`) | **FIXED** (18 Dec 2026) — `settings.xref_column_only`, `Project::cell_ref`; test `g59_*` |
| G60–G74 | Report layouts and drawing details of the reference ELCAD sets | **Open** — rows in `docs/17_ELCAD_REFERENCE_GAP_LOG.md` |
| B8, G75–G149 | E³ menus and context menus (doc 18), project window: trees, Tree Control Properties, sheets, =HLA / +LOC (doc 19) | **Open**, except: B8, G138–G140, G142, folder part of G117 (18 Dec 2026); G75–G81, G83, G103 (PR #68, 19 Dec 2026); G137 and the Structure Node Properties part of G114, tree Cut / Copy / Paste (G117, G132 core, G84 tree part) (19 Dec 2026); partly: DXF export (G103), Pin Table (G127), SVG image export (G134), text Replace (G136) (19 Dec 2026); signal naming: Change Signals on Selected Pins, Signal Properties (G92 core) (19 Dec 2026); Sort Terminals without renaming (G152, part) (19 Dec 2026); Insert ▸ Attribute Text (G93 part) (19 Dec 2026); Paste Extended with names and =HLA / +LOC (G84, G132 part) (19 Dec 2026). One work list in `docs/18_E3_MENU_CONTEXT_GAP_LOG.md` §7 |

### P5 – decisions for the user before any code

* **G13 / G17 / G18 – which template to match** (new-project sheets, tree layout per template, BOM layout).
* **G36 – opening `.e3s` projects.** Needs a legal, licensed source of the format; do not reverse it from the local install.
* **G37 reusable wired subcircuits, G38 PLC channels, G39 project options/variants, G41 cables and connectors, G42 panel layout** – separate modules; agree scope first.

---

## 5. Bugs and loose ends not in the gap log

| ID | What | Where | Status |
|---|---|---|---|
| B1 | Device Table = / + cell edits bypass `assign_area` (see P1) | `devprops.rs` Device Table | **FIXED** (buffered per row, commits via `assign_area`) |
| B2 | A device in a field whose = is empty keeps an empty = when its sheet gets `=A1` (`-P2` in `+DESK`). | `model.rs` `area_at`, `set_sheet_area` | **FIXED** (field with empty `=` or `+` inherits from its sheet; `b2_b3_*`) |
| B3 | A device with symbols on several sheets follows whichever sheet's = / + changes last (`-K1`). | `model.rs` `set_sheet_area`, `governing_gate` | **FIXED** (master symbol's sheet governs area inheritance; `b2_b3_*`) |
| B4 | G34's PDF bookmarks/links and Unicode extraction not verified with an independent strict PDF reader. | `examples/schematic_audit` | **FIXED** (verified with `pypdf.PdfReader(..., strict=True)` on `conveyor.pdf`, `closure-chain.pdf`, `closure-pdfa.pdf`) |
| B5 | Gap-log rows G19 and G21: the status cell is current, but the "Ohmline" column still describes the old behaviour. | `docs/ohmline-gap-log.md` | **FIXED** (all updated rows synchronize both columns) |
| B6 | A tree drag (`sheet_drag` / `dev_drag`) is only finished while its tree is drawn; switching tabs mid-drag can leave it pending. | `app.rs`, `trees.rs` | **FIXED** (global pointer-release clears `sheet_drag` / `dev_drag` when pointer is no longer down) |
| B7 | A touch long-press on a tree row opens the project's context menu (egui `long_touched`). | `trees.rs` context menus | **FIXED** (tree context menus gated on secondary mouse click rather than touch long-press) |

Also not yet tracked as gaps (user mentioned or seen in the guide): Cut / Paste of sheets and devices in the trees (guide p. 2270), moving one symbol from one device to another in the Devices tree (guide p. 112).

## 6. Recently fixed – do not redo, but re-verify if you touch the code

G1–G3, G6, G8, G12, G16, G24–G30, G32, G34, G44, G49–G55, G57–G59, and U21 (shapes and images in front of or behind the drawing, `docs/13_USER_ISSUE_LOG.md`). The production audit of Dec 2026 (BOM, terminal plan, ferrules, data safety, signal references, E³ import gaps) is in [20_PRODUCTION_AUDIT.md](20_PRODUCTION_AUDIT.md). Their rows in the gap log name the test (`gNN_*`) and whether they were checked in the app. Re-run `cargo test` and `cargo run --example schematic_audit` after any change to `model.rs`, `engine.rs`, `reports.rs`, `listpages.rs` or `render.rs`.
