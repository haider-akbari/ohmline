# Handover

Updated 18 Dec 2026. This note is for whoever picks Ohmline up next, a person or an agent. It covers where the project stands, what to do next and the decisions already made. Read [AGENTS.md](../AGENTS.md) first for the hard rules, commands and code map.

## Current work in progress

- PR #68 (`arena/a1fc39dd-ohmline`) contains the G75–G83 / G103 menu and selection corrections. The code-bearing commit is `1ef3137`; later commits are documentation-only. It is **not merged**; do not treat this branch as verified `main`.
- Latest local checks are Rust parser-only validation, `git diff --check`, and menu-audit generation / `--check`. This environment has no Cargo compiler or browser, so those checks are not a substitute for tests or a web interaction check.
- CI runs `50376870625` (`1ef3137`) and `50377698617` (`6fa92fb`) passed both native tests and the web build. The main binary reported 229 passed / 0 failed / 4 ignored; the example suites also passed. The G81 app, tree, and partial-strip regressions passed, including global/tree PDF ranges, empty-scope warnings, and stale scoped-report tabs. Earlier cancelled runs supplied no native result.
- G81 now separates global File PDF/print ranges from captured tree scopes. Global defaults remain All for zero/one selected sheet and Selected for multiple sheets; tree invocations retain their invoking object scope. Empty scopes warn and do not widen to the project.
- Sheet context menus still lack Terminal Table (project/folder/strip/terminal menus have it). That pre-existing gap and the requested desktop/web interaction matrix remain open; shared Rust tests and a web build are not separate frontend interaction tests.
- Paste keeps its existing active-sheet placement behavior. Sheet/folder tree Copy/Paste remains G117/G132; no whole-sheet paste semantics were added under G81.

## State of `main`

- Head: `fd3a6d6`, the merge of PR #65. CI passed (test, build) and GitHub Pages redeployed behind the site password.
- Tests: `cargo test --bins --examples` passed 216 / 141 / 133 / 133 on `39bd380`, with 9 ignored (E³ checks that need a real `.e3s` file).
- Not tried this round: the Windows desktop build. All runtime checks were made in the web app.

## Delivered recently

| PR | What |
|---|---|
| #52–#55 | Revision management |
| #60, #62–#64 | ELCAD reference gaps G57–G59 (templates and standard sheets, documents within a project, `/RA1.7` cross-references); user issues U21–U26; whole-strip rename in the Device Table |
| #65 | U27: user-defined hierarchy for the Sheets, Devices and Signals trees (Tree Control Properties ▸ Sort by, up to five keys, presets, Devices info column and placed filter; saved in `settings.trees`; code in `src/treecfg.rs`) |
| #65 | Two audits against the E³ help, merged into one register: doc 18 (menus and context menus, G75–G136) and doc 19 (project window, B8 and G137–G149) |
| #65 | Fixes: B8 (Delete / Ctrl+C / X / V in a focused tree no longer hit the drawing), G140 (delete query with "Don't show again"), G142 (device Delete for unplaced devices), G138 (folder Open / Close all its sheets), G117 folder part (Rename on =HLA folders, Highlight, Reset Highlight), G139 (new sheet number per =HLA / +LOC) |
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

## Next: step 2 of the work list

The P0 slice of doc 18. Each row in doc 18 has the source trace and a "done when" line.

| ID | What |
|---|---|
| G75 | Empty menu containers (six containers, seven buttons) that show nothing. **Scope narrowed by the user's decision below**: give each its greyed planned entries, or remove it if it has none |
| G76 | Unconnect Keep Signals and Delete Signals do the same thing; Keep is not implemented |
| G77 | The drawing's Align objects submenu holds Rotate / Mirror; `align_selected()` already has the six align and two distribute modes |
| G78 | Edit ▸ Modify opens properties instead of resizing; Graphic Properties is image-only |
| G79 | Commands read the primary selection, not the whole multi-selection |
| G80 | Report dispatch by position; Changes and Cables reports left out of `all_reports()` |
| G81 | Export PDF / Print / Device Table do not take the scope of the folder or sheet they were called on |
| G83 | Mislabelled or always-on drawing commands (Auto Route, Place New Device View, Cabling Table) |
| G103 | Export entries that suggest DXF / DWG / E³ export exists. Keep them greyed (decision below) but make the labels honest |
| G110 | Every fix carries tests and a web check; desktop where files or windows are touched |

After step 2: step 3 is stored =HLA / +LOC nodes (G137, G114), which step 4 (tree Cut / Copy / Paste, G84, G117, G132) needs.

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
- `docs/README.md` is empty although AGENTS.md says to start there. It should become an index of `docs/`.
- Update the G / U rows in docs 11, 18 or 19, 13 and the gap log with each fix, and put the IDs in the commit message.
