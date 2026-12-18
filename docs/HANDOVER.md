# Handover

Updated 18 Dec 2026. This note is for whoever picks Ohmline up next, a person or an agent. It covers where the project stands, what to do next and the decisions already made. Read [AGENTS.md](../AGENTS.md) first for the hard rules, commands and code map.

## Current work in progress

- PR #68 (`arena/a1fc39dd-ohmline`): step 2 of the work list (G75–G83, G103). Not merged.
- Review fixes added on the branch (19 Dec 2026):
  - G76: Unconnect no longer copies the old signal name onto every remaining pin. A name held only by a selected pin moves to one remaining pin; Delete Signals also clears a kept name when no wire is left.
  - G77: Align objects works on the symbols of a mixed selection (wires and texts stay put), from the menu and the toolbar. Rotate / Mirror / Rotation dialog are back on the right-click menu.
  - Tools ▸ Reports ▸ Sheet ▸ Terminals opens the Configure Terminal Plan dialog again.
  - Unused `unconnect`, `print_now`, `export_pdf_now` removed.
- Open: pin signal names kept by Keep Signals are not shown anywhere in the UI (only Delete Signals clears them); sheet menu has no Terminal Table; desktop app not tried.

## State of `main`

- Head: `b17a258`, the merge of PR #67 (this note). PR #65 and #66 are merged / folded in.
- Tests on `39bd380`: 216 / 141 / 133 / 133 passed, 9 ignored (E³ checks that need a real `.e3s`).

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

## Next

Finish and merge PR #68 (step 2), then step 3: stored =HLA / +LOC nodes (G137, G114), which step 4 (tree Cut / Copy / Paste, G84, G117, G132) needs. G82 (logic lines) is only relabelled as planned in #68.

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
