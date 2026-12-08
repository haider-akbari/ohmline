# Ohmline – open gaps and bugs: work orders for AI agents

**State:** `main` at `cd2a7ab` (8 Dec 2026). 28 tests pass (`cargo test`). **Source of truth:** [ohmline-gap-log.md](ohmline-gap-log.md). This report turns its open rows into work orders and adds bugs found during the sessions that are not in the log. If the two disagree, the gap log wins; update both when you change a status.

**Count at this commit:** 56 tracked items. 24 fixed, 13 partial, 17 open, 1 to check (G9), 1 note (G23). Plus 7 untracked bugs (B1–B7) below.

---

## 1. Rules before you start

1. **Do not use the E³ installed on this PC.** `C:\Program Files\Zuken\E3.series_2021` is a patched (unlicensed) copy. Do not launch it, script it, decompile it or read its databases or help files to build Ohmline. E³ behaviour comes only from: the existing logs ([e3-workflow-log.md](e3-workflow-log.md), [e3-interactive-log.md](e3-interactive-log.md)), the user-supplied guide PDF in `../reference/` (cited as "guide p. N" or "QT p. N"), and what the user reports. If an item needs E³ behaviour you cannot find there, mark it **to check** and ask the user.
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

### P1 – editing that users hit every day

**G56 · Select everything and move it together** (open; user report 8 Dec, not seen in E³)
* Expected: Ctrl+A or a frame selects symbols **and** connection lines, texts and fields; the whole selection moves as one, wires keeping shape and connections.
* Now: `select_all` and `area_select` (`input.rs`) pick gates only; `begin_move` drags one gate (`Drag` holds a single `gate`).
* Done when: Ctrl+A then a drag shifts every object on the sheet by the same grid-snapped offset; wires between selected objects keep their shape; wires to unselected objects stay connected (re-routed like a single move); one undo step; frame selection behaves the same for the objects inside the frame. Add a model-level test that moves a set of gates + wires and checks connectivity is unchanged.

**B1 · Device Table edits of = / + bypass the rename rules** (bug)
* Now: typing in the Assignment or Location cell writes `d.hla` / `d.loc` directly on every keystroke (`devprops.rs`, the `match col` after the table). No rename on a clash, terminals not renumbered, half-typed values applied.
* Done when: = / + cells commit on Enter / focus loss through `assign_area` (same as the batch bar and tree drops); a duplicate designation is renamed, not created.

**G31 + G48 · Warn before a part swap or library update moves signals** (partial / open)
* Expected: before replacing a component in a wired project, show which pins change signal or position (QT p. 31; G48 row).
* Now: a reversed pin map moves `24V` from pin 11 to 12 with no warning, both in Device Properties (component swap) and in Update from Library (`app.rs`, search "Update from Library").
* Done when: both paths list per device "pin X: signal A → B" (and moved connection points) and ask OK/Cancel; Cancel leaves the project unchanged. Test with the reversed-pin fixture from G31/G48.

**G33 · Edit terminals from the terminal plan** (partial)
* Expected (QT pp. 56–58): reorder a terminal in the plan without renaming; change its number in the plan and see it on the schematic; renumber a strip from a chosen start.
* Now: plan cells read-only; Sort Terminals renumbers from 1 by drawing position.
* Done when: those three edits work and reach the schematic, the terminal sheet and the PDF.

**G43 · Configure a terminal plan** (partial)
* Expected (QT pp. 32–33): generate a plan for chosen strips only, starting at a chosen sheet name, with jumpers.
* Now: Insert Terminal Plan makes `TP.n` pages for all strips; fixed layout; "Jumpers" heading only.

**G15 · No sheet open after opening a project** (open; P17)
* Now: `open` (`app.rs`) keeps or picks a current sheet. Decide with the user whether to match E³; if yes, allow an empty canvas state until a sheet is opened.

**G7 · Several sheets open at once** (open; W2)
* Now: one current sheet; the tree's tick box marks only it. Larger change (window/tab model); agree the design with the user first.

### P2 – drawing details that differ from E³

| ID | Expected (source) | Now | Done when |
|---|---|---|---|
| G4 | Clicked points kept as clicked; one-shot vs continuous drawing (W4, QT pp. 35–36) | Bends snap to right angles (Shift for free angle); one connection per command | Agree with user which mode is default; offer the other |
| G5 / G23 | Mid-wire wire-type marker (e.g. `H07V-K 1.5mm²-BK`) when "connect and use default wire" is set (W4, P14) | No marker | Marker drawn per connection when the setting is on; off for "connect only graphically" |
| G11 | Double-click on symbol graphics or text opens nothing (W6) | Opens Device Properties (`open_props_for_sel`) | User decides: match E³ or keep |
| G9 | Wheel zoom: W7 saw none in fitted view; QT p. 11 describes Ctrl+wheel | Wheel zooms | **To check** with the user; no change until then |
| G20 | Separate snap (1.5 mm) and grid (4 mm), placement/prefix and rename settings (P4) | One grid; reconnect setting exists | Settings dialog has the P4 placement and connection options that Ohmline can honour |
| G14 | Insert New Sheet with Characteristic and per-sheet format (P6) | Fixed A3 label, no Characteristic | Per-sheet format and characteristic stored and used |

### P3 – library and search

| ID | Expected | Now | Done when |
|---|---|---|---|
| G21 | Component rows expand into symbols/model (P8) | `*`/`?` wildcards done; rows do not expand | A component row opens to its symbols |
| G22 | Double-click in the database only expands (P8) | Double-click starts placement (`panels.rs`, component tree) | Match E³ (placement by drag) or user decision |
| G10 | Preview shows a product picture (W3) | Symbol graphics | Optional picture per component, shown in Preview |
| G40 | Graphical symbol editor (QT pp. 125–136) | Parts can be authored from existing symbols only | New symbol: graphics, connection points with direction, text slots, origin, bounds |
| G46 | Find a signal: list and jump to each pin/line (QT p. 62) | Jump to device or highlight a whole potential | Result list of occurrences, each jumps and selects |

### P4 – output and documents

| ID | Expected | Now | Done when |
|---|---|---|---|
| G19 | PDF options: PDF/A, security, colour, compression (P19) | Range + open-after done | Options dialog; at least colour/monochrome and PDF/A |
| G35 | All project text survives in PDF | WinAnsi + Symbol font; CJK/Arabic print `?` | Embedded TrueType subset for other scripts |
| G47 | Images, DXF, embedded documents; real printing (QT pp. 65–68) | Disabled; Print = PDF; "Excel" = CSV | Image import first, then printing |
| G45 | Text IDs and drawing language switch (QT pp. 24–27, 51–52) | None | Translation table + language switch |
| G18 | BOM sheet layout of the E³ template (P18) | Different columns | Template-driven BOM columns (see G13/G17) |

### P5 – decisions for the user before any code

* **G13 / G17 / G18 – which template to match** (new-project sheets, tree layout per template, BOM layout).
* **G36 – opening `.e3s` projects.** Needs a legal, licensed source of the format; do not reverse it from the local install.
* **G37 reusable wired subcircuits, G38 PLC channels, G39 project options/variants, G41 cables and connectors, G42 panel layout** – separate modules; agree scope first.

---

## 5. Bugs and loose ends not in the gap log

| ID | What | Where | Severity |
|---|---|---|---|
| B1 | Device Table = / + cell edits bypass `assign_area` (see P1) | `devprops.rs` Device Table | **High** – can create duplicate designations |
| B2 | A device in a field whose = is empty keeps an empty = when its sheet gets `=A1`; E³ may treat the field as inheriting the sheet's =. Seen with `-P2` in `+DESK`. | `model.rs` `area_at`, `set_sheet_area` | Medium – **to check** with the user |
| B3 | A device with symbols on several sheets follows whichever sheet's = / + changes last (e.g. `-K1`: coil on sheet 2, contact on sheet 1). | `model.rs` `set_sheet_area` | Medium – rule needs a decision (master symbol's sheet?) |
| B4 | The 30 Nov round (G6, G8, G16, G19, G21, G24, G25, G27, G30, G32, G34) passes its tests but was **not tried in the running app**; G34's PDF links were not opened in an independent PDF reader. | – | Medium – verify before relying on it |
| B5 | Gap-log rows G19 and G21: the status cell is current, but the "Ohmline" column still describes the old behaviour. | `docs/ohmline-gap-log.md` | Low – documentation |
| B6 | A tree drag (`sheet_drag` / `dev_drag`) is only finished while its tree is drawn; switching tabs mid-drag can leave it pending until the next release over that tree. | `trees.rs` | Low |
| B7 | A touch long-press on a tree row opens the project's context menu (egui `long_touched`). Mouse use is unaffected. | `trees.rs` context menus | Low |

Also not yet tracked as gaps (user mentioned or seen in the guide): Cut / Paste of sheets and devices in the trees (guide p. 2270), moving one symbol from one device to another in the Devices tree (guide p. 112).

## 6. Recently fixed – do not redo, but re-verify if you touch the code

G1–G3, G6, G8, G12, G16, G24–G30, G32, G34, G44, G49–G55. Their rows in the gap log name the test (`gNN_*`) and whether they were checked in the app. Re-run `cargo test` and `cargo run --example schematic_audit` after any change to `model.rs`, `engine.rs`, `reports.rs`, `listpages.rs` or `render.rs`.
