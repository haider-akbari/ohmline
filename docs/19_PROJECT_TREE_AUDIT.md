# Project window audit against E³: Sheets and Devices trees, Tree Control Properties, sheet and =HLA / +LOC management (B8, G137–G149)

**Date:** 2026-12-18. **Ohmline:** branch `claude/gracious-maxwell-879uly` at `51ae065` (PR #65, U27 tree hierarchy included).

**Sources (E³ help):** the E³.series online help, pages:
- Context menus: Project Window (Sheet), (Device), (Signal).
- Working in Trees; Tree Functionality – Overview.
- Tree Structure: overview, structure rules and templates, adding empty structures, user-defined structure attributes.
- Structure Node Properties.
- Tree Control Properties: General and Sorting tabs, Defining Properties, User-Defined Project Windows, Tree Control Search Configuration.
- Sheets: New Sheet, Handling Sheets, Sheet Properties – Sheet Info, Sheet Renumber, Sheet Table.

**Method:**
- Ohmline was **traced** in `trees.rs`, `panels.rs`, `input.rs`, `devprops.rs`, `menus.rs`, `model.rs` and `treecfg.rs`.
- **App** marks a row checked in the web build (`tools/build-web.sh`, demo project). Everything else is a trace.

## IDs: one register with doc 18

This audit first used G75–G96. The same numbers were taken by the menu and context-menu register in [18_E3_MENU_CONTEXT_GAP_LOG.md](18_E3_MENU_CONTEXT_GAP_LOG.md) (PR #66), which is now the one register. Rows below that repeat a doc 18 row carry its ID; rows that are new here are **G137–G149**. Commits `51ae065`–`7ada834` and the first version of this file used the old numbers.

| Old | Now | Old | Now | Old | Now |
|---|---|---|---|---|---|
| G75 | G117 / G132 (via G84) | G83 | G94 / G114 | G91 | G145 |
| G76 | **G137** | G84 | G103 / G134 | G92 | G146 |
| G77 | G114 | G85 | **G142** (fixed) | G93 | G114 |
| G78 | **G138** (fixed) + G117 | G86 | G117 / G132 | G94 | G147 |
| G79 | **G139** (fixed) | G87 | **G143** | G95 | G148 |
| G80 | **G140** (fixed) | G88 | G83 / G86 / G91 | G96 | G149 |
| G81 | G87 / G100 | G89 | G92 | B8 | B8 (fixed) |
| G82 | **G141** | G90 | **G144** | | |

## 1. What already matches E³

| Area | E³ | Ohmline | Check |
|---|---|---|---|
| Project window tabs | Sheet, Device, Signal, Panel Placed / Unplaced | Same five tabs | App |
| Open and close sheets | Checkbox per sheet; double-click jumps | Same, plus Close Other Sheets | App |
| New Sheet | Name, =, +, format, characteristic, type; insert before / after the sheet clicked | Same; type is Schematic / Cover; a new sheet in a sheet-code group takes the group's next number (U23) | Trace |
| Rename (F2) | Sheets, devices, structure nodes; a node rename applies to all sub-elements | Sheets, devices, =HLA and +LOC folders. An =HLA rename changes only objects with that exact =HLA (U24) | App |
| Renumber | On a folder or a selection; start = smallest numeric name | Same, per sheet group (U23) | Trace |
| Sheet Properties | One sheet, a selection, a folder, or the whole project | Same (Sheet Properties, Properties of All Sheets) | Trace |
| Moving into a folder | The object takes the folder's properties and keeps the others | A sheet or device dropped on an =/+ folder takes that = / + and keeps the rest | App (U24) |
| Device tree commands | Place, Place one-by-one, Jump, Highlight all symbols, Insert Terminal, Purge Terminal Strip, Sort Terminals, Insert Terminal Plan, Copy, Delete Forced, Device Properties, Device Table | All present; assemblies too | Trace |
| Tree Control Properties ▸ Sorting | Use given structure, or Sort by 1.–5. key ascending / descending, token (natural) sort | Same, with presets; empty values skip a level (U27) | App |
| Tree Control Properties ▸ General | Placement All / Placed / Unplaced; info column | Devices only; one info attribute (U27) | App |
| Sorted trees | Not every command works on sorted folders (a folder can sum several structure nodes) | Drop and rename only where a level names = / + | Trace |

## 2. Findings

Priority: **P1** = blocks normal work or loses data, **P2** = an E³ workflow is missing, **P3** = convenience or rarely used.

### Bug

| ID | P | Finding | Evidence | Fix |
|---|---|---|---|---|
| **B8** | P1 | With the tree focused, **Delete, Ctrl+X, Ctrl+C and Ctrl+V act on the drawing's selection**, not on the tree item. E³ deletes the selected sheet or device (after a query) and copies or pastes tree objects. | **App.** Sheet 2 open, Ctrl+A on the drawing, then click the TOC folder in the Sheets tree and press Delete. Result: "8 symbol(s) removed from the sheet" and the drawing emptied. Cause: `input.rs` routes only F2 by `tree_focus` (line 191); `Cmd::Delete` and `Cmd::Copy`/`Paste` go to the drawing (lines 131–172). | **Fixed** (2026-12-18). With the tree focused, Delete asks to remove the picked sheets or unplaced devices (G140, G142); Ctrl+C / X / V / D only log that tree copy is not available yet (G117/G132), and the drawing keeps its selection. A folder click clears an earlier sheet or device pick, so Delete on a folder removes nothing. Tests `b8_delete_in_a_focused_sheets_tree_*` and `b8_g142_delete_in_the_devices_tree_*`. App: folder + Delete gives a warning; sheet 1 + Ctrl+C + Delete gives the query; Yes deletes sheet 1 only. |

### Sheets tree and sheet management

| ID | P | E³ | Ohmline now | Proposed |
|---|---|---|---|---|
| **G117/G132** | P1 | Cut / Copy / Paste of **sheets and whole structure parts**: an =HLA folder with its sheets and devices can be pasted elsewhere. Paste Extended lets the user change the designations, =, + on the way in. | Cut / Copy greyed out ("planned") in the sheet and folder menus. Only drawing objects copy. | Copy a folder or sheets to an internal clipboard. Paste under a folder (taking its = / +) or behind a sheet, renaming clashing sheets and devices. Paste Extended dialog for new = / +. This is the standard way to repeat a feeder (=A1 → =A2). |
| **G137** | P1 | **New Object / New Sub-Object ▸ Assignment, Location**: build empty =HLA / +LOC folders first, then drop sheets and components into them. | Both submenus offer only "Sheet...". An =/+ folder exists only while some sheet or device carries it. | Store the project's =HLA and +LOC nodes (with order) in the model, so empty folders show. Add New Assignment / New Location in the folder and project menus. **Fixed** (2026-12-19): `Project.structure` keeps =HLA / +LOC nodes in creation order; empty ones show in the Sheets (=HLA) and Devices (=HLA ▸ +LOC) trees. New Sub-Object ▸ Assignment on the project row, New Object / New Sub-Object ▸ Assignment / Location on folders, Delete Empty Node; renames carry the node. Test `g137_g114_*`; web app. |
| **G114** | P2 | **Structure Node Properties**: a node's name and attributes (e.g. its description). Attributes pass down to the sheets and devices below it. | Greyed out. There is no list of =HLA / +LOC with descriptions. The device-folder Properties changes = / + only. | With G137: a node dialog (name, description, free attributes) that title blocks, lists and device labels can read (e.g. `=A1 Incomer 1`). |
| **G138** (+ G117) | P2 | Folder **Open / Close** opens or closes **every** sheet in the folder; folder Highlight / Reset Highlight. | Folder Open opens only the first sheet. No Close. Highlight is greyed out. **Rename is greyed out in the folder menu although F2 works.** | **Fixed** (2026-12-18): folder Open gives every sheet a tab and shows the first; Close closes them; Rename works on =HLA folders (the F2 editor; sheet-code and sorted folders have no name of their own, so it stays greyed there); Highlight frames every placed symbol on the folder's sheets, Reset Highlight clears it. E³'s colour / width dialog is not copied: Ohmline has one highlight style. Test `g138_g117_*`. |
| **G139** | P2 | New sheet number: the **highest number within the structure node** + 1. | Project-wide highest number + 1 (`devprops.rs:597`), except inside sheet groups. A new sheet under =A2 continues =A1's numbering. | **Fixed** (2026-12-18): the highest number among sheets with the same =HLA and +LOC, + 1; sheet groups keep their own numbering. Ohmline sheet names are unique in the whole project, so a number used in another node is skipped (E³ allows the same name in different nodes). Test `g139_*`. |
| **G140** | P2 | Delete a sheet: a query (Yes / No, "don't show again"). | Deleted at once; undo is the only safeguard. | **Fixed** (2026-12-18): Yes / No query with "Don't show this message again" (kept per user), for the menu and the Delete key. |
| **G87** | P2 | **Sheet Table**: an editable grid of sheet name, =, +, sheet attributes and texts. Rows can be copied, pasted, added and deleted; several rows can be edited at once. Jump to the sheet or the tree. | View ▸ Sheet Table opens the read-only Table of Contents report. | An editable sheet grid like the Device Table, sharing the rename and = / + rules of the tree. |
| **G141** | P3 | Insert ▸ Sheet... from the main menu: insert as first or at the end of the project. | Before / after the current sheet. | Add first / end when there is no current sheet in focus. |
| **G94/G114** | P3 | Lock Objects / Lock Structure on sheets and folders. | Greyed out. | Later; it matters once several people work on one project. |
| **G103/G134** | P3 | Export DXF/DWG, Export as Image, Export Drawing from the tree. | Greyed out (PDF and Print work). | Ohmline has no DXF or image export at all (`dxf.rs` only imports), so this is new work. Open read-only does not apply to a single-user file. |

### Devices tree

| ID | P | E³ | Ohmline now | Proposed |
|---|---|---|---|---|
| **G142** | P2 | **Delete** a device whose symbols are all unplaced (plus Delete Forced for placed ones). | Delete Forced only. | **Fixed** (2026-12-18): Delete in the device menu and on the Delete key, for devices with no placed symbol; a placed one gets a warning pointing to Delete Forced. |
| **G117/G132** | P2 | Cut / Paste a device **into a folder**: it takes that folder's = / +. Paste Extended. | Copy exists; Cut and Paste into a folder are greyed out. Dragging onto a folder already moves the device. | Paste into the folder under the cursor; Paste Extended with new = / +. |
| **G143** | P2 | Drag a component **from the database tree into a tree folder**: it becomes an unplaced device with the folder's = / +. | A library drag starts placing on the drawing only (`panels.rs:1211`). | Drop on a Devices-tree folder creates an unplaced device there. |
| **G83/G86/G91** | P3 | Place New Device View, Save to Database, Jump to Panel / Terminal Plan. | Greyed out or missing. | Later. |

### Signals tree

| ID | P | E³ | Ohmline now | Proposed |
|---|---|---|---|---|
| **G92** | P3 | Place a signal, Assign signal to selection, Signal Properties (name, description). | Highlight works. Place, Signal Format and Signal Properties are greyed out. | Signal Properties first (rename a signal everywhere), then Assign to selection. |

### Tree Control Properties

| ID | P | E³ | Ohmline now (after U27) | Proposed |
|---|---|---|---|---|
| **G144** | P2 | **Add Tree Control / New Project Window**: any number of named trees, each with its own objects, filter and sorting. For example "!Unplaced", or a tree per panel. | One fixed configuration per built-in tab. | A list of user trees in `settings.trees` shown as extra tabs; the General tab gets Name. |
| **G145** | P2 | General ▸ **Show these objects**: devices, symbols, pins, sheets, fields; each with its own info column. Several info attributes, ordered. | Devices: placement filter and one info attribute. Sheets and Signals have no General options. | An info column for sheets (e.g. Title, Revision), and a list of info attributes. Pins with wire or signal name as an option for the Devices tree. |
| **G146** | P2 | Sorting options: **Use IEC 81346**, **Sort by name** (one flat level), **show / hide structure elements** under Use given structure; the project name is greyed when a structured project is shown sorted. | None of these options. Assembly parts are always shown under their assembly. | Add Sort by name and structure-element show / hide first; grey the project row when sorted. |
| **G114** | P2 | **Tree search configuration**: a filter by structure-node attributes, saved and loaded as XML. | Greyed out. There is no filter box in the trees. | A filter field above each tree (name, =, +, attribute value). Attribute-based filters come after G114. |
| **G147** | P3 | Show / hide and move the tree columns (Placement, Info, Characteristic). | Fixed columns. | Later. |

### =HLA / +LOC and structure

| ID | P | E³ | Ohmline now | Proposed |
|---|---|---|---|---|
| **G148** | P3 | **Structure template file** (XML) in Project Properties: Project ▸ attribute ▸ Assignment ▸ Location ▸ Device / Sheet. Classic.xml is flat. Existing objects that do not fit are listed when a template is loaded. | Structure / Flat radio button; =HLA ▸ sheet code ▸ sheets is the DACI given structure (U22). | Keep the built-in structure. Consider loading E³ templates only for E³ imports (`e3s.rs`). |
| **G149** | P3 | IEC 81346 mode: **Product (-)** aspect for sheets; "Function" replaces higher level assignment. A case-only change of = / + asks whether to apply it project-wide. **Fields** are shown in the Sheets tree under their structure node and can be dragged to another node. | No product aspect on sheets. Case-only renames are not queried. Fields are not in the tree. | Fields in the tree first (they carry = / + already); the rest only on demand. |

**Note on naming:** E³'s "Group Objects" on sheets ties drawing objects across sheets so they move together. Ohmline's **sheet groups** (U23) are sheet-code documents such as AB1, AB2, which is a different idea. Keep the names apart in the UI and the docs.

## 3. Order of work

The combined order for these rows and the doc 18 register is the one work list in [18_E3_MENU_CONTEXT_GAP_LOG.md §7](18_E3_MENU_CONTEXT_GAP_LOG.md#7-one-work-list-and-delivery-order).
