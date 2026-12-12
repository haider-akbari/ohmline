# Web schematic-drafting audit

**Date:** 2026-12-11 UTC
**Branch:** `arena/ef9f26b7-ohmline`
**Scope:** the browser build and shared drafting UI/model paths most likely to affect an engineer editing schematics: file lifecycle, keyboard routing, properties dialogs, the canvas, and undo/recompute behaviour.

## Executive summary

Ohmline already has a substantial drafting workflow: shared desktop/web model, orthogonal wiring, signal and cross-reference calculation, device properties, reports, undo, and PDF/CSV output. This pass found **six actionable issues in the current source**, including two web file-safety problems. The most urgent are the browser retaining a project/library file handle before Rust validates the selected file, and library-save cancellation being invisible to the unsaved-work guard. Keyboard commands can also reach the canvas while a non-text dialog is open.

This is a **source audit**, not an interactive acceptance test or an electrical certification. No app behaviour is described below as browser-reproduced.

## Audit method and limits

Reviewed `web/index.html`, `web/fsa.js`, `src/web.rs`, and the app's file-save/open, keyboard, dialog, tree, library-editor, project, engine, and rendering paths. The JavaScript syntax check passed with Node. `cargo test --bins --examples` could not run because this environment has no `cargo`/Rust toolchain; the WASM build and live Chrome/Edge interaction therefore remain unverified.

Severity guide: **P1** can lose, overwrite, or unintentionally change engineering work; **P2** materially disrupts common drafting/navigation; **P3** is a usability or performance improvement. All findings below are source-traced; the verification needed to close them is listed.

## Findings

### W1 — A rejected project open changes the browser's save target before project validation (**P1 — data safety**)

`ohm_proj_open` assigns `projHandle = h` as soon as it has read the selected file (`web/fsa.js:145–151`). The Rust side then parses the JSON in `App::load_project_text` (`src/app.rs:839–862`). On parse failure, Rust only logs an error and retains the current project/path. The next web Save nevertheless writes through the newly assigned JavaScript handle (`web/fsa.js:154–165`), not the retained Rust path.

**Risk:** after selecting a malformed, unsupported-version, or otherwise non-Ohmline `.ohm` file, pressing Save can replace that selected file with the still-open project's contents. The analogous library flow stores and remembers `libHandle` before Rust validates the JSON (`web/fsa.js:109–117`; parsing occurs in `src/app.rs:2415–2438`), so Save Library can target a rejected library file as well.

**Recommendation:** make open a two-phase operation. Keep the picked handle as a pending candidate; only make it the active save handle after Rust reports successful deserialization/validation. On failure or cancellation, preserve the previous handle. Validate a library before persisting its handle in IndexedDB. Add regression checks for valid open, invalid JSON, wrong schema/version, cancellation, and a subsequent Save; assert that the old target is untouched.

### W2 — Cancelled library saves can look successful and are not covered by the web unsaved-work guard (**P1 — data safety**)

The component editor mutates `self.lib` when Save to library is clicked (`src/editor.rs:374–385`), and `src/dialogs.rs:263–266` immediately logs the save and calls `save_library()`. On the web, an aborted file picker becomes `null` (`web/fsa.js:55–62`); `src/web.rs:154–159` emits `LibSaved` only for a returned filename and emits no cancellation/failure result. The browser's dirty flag is set from `App::dirty()`, which only compares project revisions (`src/app.rs:758–760`, `2577–2583`; `web/fsa.js:253–257`).

**Risk:** if no library is linked and the user cancels the Save Library picker, a newly created/edited component remains only in memory, while the editor has already said it was saved. Closing or reloading the tab can lose it without a leave-page warning. The same state-model gap applies to other library edits that trigger a save.

**Recommendation:** track a separate library dirty/saved revision (and any editor draft state). Return explicit `Saved`, `Cancelled`, and `Failed` outcomes; update success messages and the visible saved indicator only on success. Include unsaved library/editor changes in the leave-page guard, and preserve the in-memory draft on cancel.

### W3 — Canvas shortcuts are still dispatched while non-text dialogs are open (**P1 — unintended drawing edits**)

`App::ui` calls `handle_keys` before it draws dialogs (`src/app.rs:2550–2556`). The keyboard handler returns early only when `ctx.text_edit_focused()` is true (`src/input.rs:25–32`); it does not check whether a modal/dialog owns input. With a button, checkbox, or combo box active rather than a text field, canvas shortcuts such as Delete, Rotate, or Connect can still be dispatched against the current sheet/selection.

**Risk:** an engineer editing properties or using a confirmation dialog can unintentionally delete or alter a selected schematic object behind that dialog. This can be undone, but the change is easy to miss before saving.

**Recommendation:** establish explicit input ownership. While a modal dialog is open, route keys to that dialog and suppress canvas commands (except deliberate dialog actions such as Enter/Escape). For modeless windows, dispatch canvas commands only when the canvas has focus. Add an interactive regression test: open Device Properties with a gate selected, press Delete/Rotate/C, and verify the project and tool remain unchanged.

### W4 — The web page suppresses Ctrl+F, but the default Ohmline search shortcut is F3 (**P2 — search/navigation**)

`web/index.html:18–21` calls `preventDefault()` for Ctrl/Cmd+F. The default `Cmd::Search` mapping is plain F3 (`src/keymap.rs:201`), and the Edit menu advertises F3. No default Ctrl+F mapping is present. The search UI is available through `Cmd::Search` (`src/input.rs:169`).

**Risk:** in the default web configuration, Ctrl/Cmd+F neither opens Ohmline Search nor the browser's Find UI. This also disagrees with the G46 description in `docs/ohmline-gap-log.md`, which describes Ctrl+F for signal occurrence search.

**Recommendation:** either map Ctrl/Cmd+F to the in-app Search command and show the shortcut consistently, or remove `f` from the page-level suppression list. Add a web shortcut test for both the default and user-remapped keymap.

### W5 — Closing a live-edit Properties dialog with × commits its edits instead of cancelling (**P2 — dialog safety**)

Properties mutate the project as fields are edited, with `props_base` held for Cancel/Escape restoration (`src/dialogs.rs:23–82`). The custom dialog's × only sets `open = false` (`src/dialog.rs:105–135`); the properties handler then clears `self.props` when `open` is false (`src/dialogs.rs:84–85`) without restoring `props_base`. Thus × has different semantics from the visible Cancel button and Escape: it keeps the edits.

**Risk:** users may use the standard close control expecting to discard a partial edit; instead, sheet/device/wire settings are committed and the project becomes dirty.

**Recommendation:** define one close policy and apply it everywhere. For these live-edit property forms, route × through the same rollback as Cancel/Escape, or show a clear “Apply changes / Discard / Keep editing” confirmation when the draft differs. Test close-X, Cancel, Escape, Apply-then-Cancel, and OK independently.

### W6 — Tall resizable dialogs have no internal vertical scroll area (**P2 — accessibility and workflow**)

`Dialog::show` constrains windows to the viewport, but wraps the body in a `ScrollArea` only when `resizable == false` (`src/dialog.rs:71–123`). Resizable dialogs—including the Device/Project Properties dialog, Library Editor, and Plot Frame Editor—take the unscrolled `body(ui)` path (`src/dialogs.rs:44–45`, `src/editor.rs:117–121`, `src/framedit.rs:951–955`). The window itself does not enable `.vscroll(true)`.

**Risk:** on a short browser viewport or at high browser zoom, the window cannot grow beyond the screen and content/action controls below the viewport may be clipped rather than scrollable. Users can also lose access to a fixed OK/Cancel row if it is part of the scrolled content.

**Recommendation:** use a scrollable content region for every dialog that can overflow, with a fixed footer for primary actions. Ensure the scroll region adapts to viewport changes and keyboard focus can reach all fields/buttons. Verify at 1366×768, 1024×600, browser zoom 150–200%, and narrow tablet width.

## Improvement plan

### Highest value for engineers drafting schematics

1. **Make work state explicit:** separate “Project saved” and “Library saved” indicators; show the active filename, save-in-progress, last successful save, and unsaved status. Add recoverable autosave snapshots in IndexedDB (with user-controlled restore) for tab crashes/browser termination, not just a `beforeunload` warning.
2. **Keep drafting input safe:** make canvas focus visible, disable canvas shortcuts while modal forms are active, and show the current tool prominently with a one-key Escape/Cancel hint. After a wire is committed, provide an easy “inspect net / inspect endpoint” action from the success message.
3. **Turn checks into an actionable review:** retain severity and filter controls, add a one-click jump/zoom to each finding, identify the exact wire/pin/device and the likely repair, and provide an export-time review of unresolved opens, unplaced gates, duplicate designations, missing library definitions, and report-sheet freshness. Do not present a clean connectivity check as proof of electrical sizing or safety analysis.
4. **Responsive drafting workspace:** panels have large desktop defaults (left 372 px and right 366 px, plus output and toolbars; `src/app.rs:2591–2614`). Add collapsible/auto-hide side panes and a focused canvas mode that remembers the user's layout. On narrower browsers, switch the component browser and project tree to tabs instead of squeezing the drawing.
5. **Reduce command clutter:** several menu entries are permanently disabled, including Import/Export formats and Recent Files (`src/menus.rs:79–103`). Hide unsupported commands or place them in a clearly labeled “Not available”/“Planned” group with a reason. Make the menu match the web build's actual capabilities.
6. **Faster component and command discovery:** add a command palette, recent/favourite components, and natural-language aliases for common part-number/description searches. Keep the current category/filter browser for users who prefer it.

### Recommended dialog restructuring

- **Frequent object properties:** use a right-side, modeless inspector for device, wire, text, and field properties so the engineer can see the sheet while editing. Keep a compact modal “More properties” path for seldom-used settings. Support safe multi-selection editing with mixed-value indicators.
- **Device Properties:** group fields into **Identity & location**, **Component / pin mapping**, **Display**, and **Attributes**. Keep designation/HLA/location, hide/show controls, and function in the first section; make advanced library/version details explicit and read-only unless an intentional swap is chosen.
- **Sheet / project settings:** separate **Sheet identity**, **Frame & paper**, **Revision/document control**, and **Electrical defaults**. Explain whether a setting is project-wide or per-sheet next to the field, not only in help text.
- **Dialog behavior:** use a fixed footer (`OK`, `Cancel`, `Apply` where needed), consistent Escape/Enter behavior, visible validation messages beside fields, and a discard confirmation only when a dirty draft would be lost. Avoid stacking unrelated dialogs; if multiple windows are allowed, make the active one obvious and keep keyboard focus scoped.
- **Print/export:** use a short review flow—range/sheets, color/monochrome and paper settings, preview, then export/print—with visible output filename and success/failure. Preserve the last-used settings per project.

### Performance and scale checks (not measured in this pass)

Every `checkpoint()` clones the complete `Project` and retains up to 100 snapshots (`src/app.rs:613–619`); every project revision triggers a full `engine::compute` and related synchronization (`src/app.rs:704–718`). For larger web projects, embedded images and project-library copies can make undo memory expensive, while full recompute can cause editing pauses. Before claiming scale readiness, benchmark representative 50/200/500-sheet projects and 1k/5k/20k devices on the WASM build. If profiling confirms a bottleneck, move toward delta/command-based undo, per-sheet rendering/hit-test indexes, and incremental connectivity recomputation. No performance claim is made here.

## Regression checklist for a follow-up fix round

- Open a valid project, then attempt malformed JSON and a future/unsupported schema; verify the previous project and save handle remain unchanged.
- Repeat for a malformed library; verify it is neither remembered nor used as the Save Library target.
- Cancel a first-time library Save after editing a component; verify a visible unsaved state remains and reload recovery is available.
- With a selected gate, open each Properties dialog and press Delete, Rotate, Connect, Ctrl+S, and Escape from button/combo focus; verify only the intended dialog action occurs.
- Verify Ctrl/Cmd+F opens in-app Search (or is not suppressed), and F3 remains consistent with menu/keymap labels.
- Compare close-X, Cancel, Escape, Apply, and OK semantics for live-edit property dialogs.
- Verify tall resizable dialogs at the viewport sizes and zoom levels above, including keyboard-only access to the action footer.
- Run `cargo test --bins --examples`, build `wasm32-unknown-unknown`, and manually test Chrome and Edge using a copy of a representative schematic.

## Status after the follow-up fix round

| Finding | Status |
|---|---|
| W1 | Fixed: a picked project or library file becomes the save target (and is remembered) only after Ohmline has read it. |
| W2 | Fixed: unsaved library changes are tracked; a cancelled or failed library save warns, keeps "(library not saved)" in the title and the leave-page warning. |
| W3 | Fixed: while a dialog is open, canvas shortcuts act only after the drawing itself was clicked again; a dialog that just opened always takes the keys. |
| W4 | Fixed: Ctrl/Cmd+F opens Search (F3 still does). |
| W5 | Fixed: the × of the Properties dialog discards the edits, as Cancel and Esc do. |
| W6 | Fixed for form dialogs: Properties scrolls with a fixed OK / Cancel / Apply footer; other form dialogs scroll inside; workspace dialogs keep their own panels. |

From the improvement plan: recovery copies of unsaved work (IndexedDB / settings folder, offered on the next start), hideable side panes with View menu entries and Focus on the Drawing (Ctrl+Shift+F), layout remembered, and unimplemented menu commands hidden (View ▸ Show Planned Commands lists them).

Scale (desktop release build, `examples/scale_bench.rs`): at 500 sheets / 5,200 devices / 11,700 wire segments an edit (undo snapshot, connectivity, checks, report-page check) now takes about 85 ms, down from about 1.3 s; connectivity alone 36 ms; save 8 ms, open 16 ms.
