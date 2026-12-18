# 13 — User issue log (web app testing)

Issues found while testing the web app (https://haider-akbari.github.io/ohmline/). Issues are
**logged only** until the user asks for a fix round. U1–U14 were fixed in the 2026-12-09 round. Both builds share one
codebase, so a fix applies to the web and desktop apps alike unless a row says otherwise.

Status: **open** → **fixed** (with commit/test) or **won't fix** (with reason).

| # | Area | Reported behaviour | Expected | Status | Notes |
|---|---|---|---|---|---|
| U1 | Sheet: device | Double-clicking a device on the sheet does not open its properties. | Double-click a device opens **Device Properties**. | fixed | Double-click on a symbol, text, field or image opens its properties (G11 reversed). `input.rs` |
| U2 | Sheets tree | The whole project cannot be selected in the Sheets pane to edit properties shared by all sheets. | Select the project (or several sheets), right-click, and edit common title-block fields (Drawn by, Checked by, etc.) for all sheets at once. | fixed | Clicking the project row selects every sheet; its menu has **Properties of All Sheets...** (title, =, +, issue, date, drawn by, document type, plus project-wide Checked by / Approved by). `trees.rs`, `dialogs.rs` |
| U3 | Device Properties | Designation, location (+) and HLA (=) are always shown on the drawing. | A tick box left of each field; unticked hides that text on the drawing. | fixed | Tick boxes before designation, = and +; `Device::hide_name/hide_hla/hide_loc`, `Project::designation_drawn`. `devprops.rs`, `render.rs` |
| U4 | Device Properties: attributes | Attributes are listed but cannot be shown on the schematic. | A tick box per attribute; ticked attributes are drawn on the schematic next to the device. | fixed | "Show" column in the attribute grid; `Device::shown_attrs`, drawn under the device tag of the master / first symbol. `devprops.rs`, `render.rs` |
| U5 | Sheet → Devices tree | Ctrl+click on a device does nothing special. | Ctrl+click a device switches the left pane to the **Devices** tab and expands that device's symbol tree. | fixed | Ctrl+click reveals the device in the Devices tab (opens its = / + / device nodes and scrolls to it); Ctrl+click still adds to the selection. `input.rs`, `trees.rs` `reveal_device` |
| U6 | Dialogs | Long dialogs grow past the bottom of the browser window. | Dialogs never exceed the visible window; content that doesn't fit scrolls. | fixed | Dialogs are capped at the window size; fixed-size dialogs scroll. `dialog.rs` |
| U7 | Connection tool (web) | Pressing **C** sometimes does not start the connection cursor; after pressing Esc a few times it works. | **C** always starts the connection tool on the first press. | fixed | Cause: any focused widget (e.g. a toolbar combo) swallowed shortcuts. Shortcuts now stop only while a text field has focus, and clicking the sheet takes focus back. `input.rs`, `app.rs` |
| U8 | Wires | A wire drawn with several clicks moves as separate segments. | Collinear segments with no device between them act as one wire when selected or moved. | fixed | Straight runs are merged into one wire after drawing and before / after moving (`Project::merge_collinear`; joints at pins, branches, colour/section/number changes stay). Test `straight_multi_click_wire_merges_into_one_and_open_ends_box_select` |
| U9 | Fields | Right-clicking a selected field offers no way to change its colour or line style. | The field context menu (and properties) let you change colour and line style. | fixed | Field context menu: **Field Line Style** and **Field Colour**; Field Properties: colour, line style, line width. `menus.rs`, `dialogs.rs`, `render.rs` |
| U10 | Selection | Open wire ends can be selected one at a time but are not picked up by a selection rectangle. | Rubber-band selection includes open wire ends inside the rectangle. | fixed | Rubber band adds wires whose open end lies inside (`Project::wires_with_open_end_in`). `input.rs` |
| U11 | Signal reference | When placing or assigning a signal reference, a slave signal cannot be picked. | Every signal can be chosen, including slave signals. | fixed | Device Properties of a signal reference has a drop-down of every existing signal name (outgoing and incoming), so the partner reference can be picked. `devprops.rs` |
| U12 | Signal reference | Two signal references cannot be connected in parallel. | Two signal references can be wired in parallel to the same net. | fixed | The same-net refusal no longer applies when an end is a signal-reference pin. `input.rs` `signal_ref_pin_at` |
| U13 | Canvas zoom | Double-clicking the mouse wheel (middle button) does nothing. | A middle-button double-click zooms to extents (fit the whole sheet). | fixed | Middle-button double-click fits the sheet. `app.rs` |
| U14 | Sheet templates | Only the built-in IEC frame and cover sheet exist. | A cover sheet and A1 and A3 plot frames modelled on the user's reference drawing set. See [U14 spec](#u14-cover-sheet-and-a1--a3-frames) below. | fixed | **Utility** template in the Plot Frame Editor: A1 zones 1–16 × A–M and A3 1–10 × A–F (no I / O), full-width title block (`{title1}` / `{title2}` from "LINE 1 &#124; LINE 2"), cover sheet with dark panel, cards, revision history, document control, numbered notes (`{notes}`), status strip. Company / client logos are PNGs loaded in the editor (`{logo:Company}`). Paper per sheet in Sheet Properties. Test `utility_frame_scales_to_a1_and_renders_cover_and_title_block` |
| U15 | Revision Management | The release index is generated (1.0, 1.1, 2.0) and cannot be chosen. Audit (2026-12-17) also found: `{revision}` in a title block showed the project's newest index on sheets a modification release did not touch; Delete Modification Information also removed modification releases issued before the last project release; a modification release with no listed change could be made (documented on no sheet); Checked / Approved by could not be entered per release. | The user types the index code (e.g. P01, C01, A); duplicates and blanks are refused. | fixed | Release dialog: editable **Index** (offered from the last release: `1.0` → `1.1` / `2.0`, `P01` → `P02`), Checked by / Approved by; `Revision::code`, `Project::release_as`, `suggest_index`, `next_code`. `{revision}` = sheet's own newest release. Delete Modification Information removes only those since the last project release. Older files keep `version.revision`. Test `the_release_index_is_the_users_code` |
| U16 | Date entry | Dates (release, sheet, title block / project / sheet attributes) are typed by hand. | A date picker wherever a date is entered. | fixed | `datepick::date_edit`: text field plus calendar button (month view, Monday first, Today); a picked date keeps the field's format (`2026-12-17`, `17/12/2026`, `17.12.2026`), else `yyyy-mm-dd`. Used in the release dialog (date now editable), Sheet Properties (one or several sheets), the title block attribute editor and attributes named "…date…". Test `the_date_picker_reads_and_keeps_the_fields_format`; tried in the web build (release dialog) |
| U17 | Dialogs | Dialog title bars are the panel colour whatever the theme; the date picker's calendar looks cramped. | Title bars follow the theme's accent (red in White + Red); a roomier calendar. | fixed | `dialog.rs`: title bar filled with the accent, title and × in the theme's text-on-accent colour (`on_colour`), × shades under the mouse. Calendar: 32×28 day cells, arrow buttons, centred month heading, full-width Today, padded popup. Test `dialog_title_text_reads_on_every_themes_accent`; tried in the web build (White + Red only) |
| U18 | Revision Management | Modification Release is offered when nothing changed; each modification release replaces the earlier round's clouds. Found while testing: the demo and starter projects were released before their terminal strips existed, so the first edit listed every strip as "terminal strip added". | Grey out Modification Release with nothing to release; an option to keep the earlier rounds' clouds beside the new ones. | fixed | Menu item greyed with the reason on hover (no release yet / nothing changed), from `Project::changes_since_release`, compared once per project state. *Keep clouds of earlier modification releases* (menu and release dialog, `Settings::rev_keep_clouds`); clouds of different releases stay apart. `release_as` syncs terminal strips before comparing and archiving. Test `modification_release_needs_a_change_and_can_keep_earlier_clouds`; tried in the web build (greyed menu, two kept rounds 1.1 and 1.2 in the Status window) |
| U19 | Web app | The browser offers no "install as an app" for the web app. | Install Ohmline from Edge/Chrome like Outlook or OneDrive, with its own window and icon. | fixed | `web/manifest.webmanifest` plus `web/icons/` (SVG and 192/512/maskable/apple-touch PNGs), linked from `web/index.html` and the locked page; both build scripts copy them, unencrypted (no code in them). Chromium's installability check reports no errors on the plain and locked builds. Offline use needs a service worker and is not done. |
| U20 | Project set-up / reports | Can Ohmline reproduce the two reference ELCAD sets (control and protection panel)? Standard sheets should come with a new project once the frame is chosen. | A gap log, then templates that bring the standard sheets. | open (G57–G59 fixed) | Gap log G57–G74 in `docs/17_ELCAD_REFERENCE_GAP_LOG.md`: circuit diagrams can be drawn today; documents within a project, List of Device sheets, the connection-table layout, report column layouts and user templates (G57) are missing. |
| U21 | Drawing | Inserted and drawn shapes (and placed images) are always under the wires, symbols and texts. | Place them behind the drawing or in front of it. | fixed | Shapes and images carry a layer (`Layer`: in front or behind, and their order). Right-click ▸ Display Order: Bring to Front, Bring Forward, Send Backward, Send to Back; To Front / To Back on the shape bar. The drawing is one place in the stack, so one step forward from the top of the back layer goes in front of it. Front items draw after texts and are picked first. Tests `shapes_go_in_front_of_and_behind_the_drawing`, `a_filled_shape_in_front_of_a_text_is_picked_before_it` |
| U22 | Sheets tree | The Sheets tree does not group sheets by sheet code; every sheet code should sit under its =HLA. | =HLA ▸ sheet code ▸ sheets, with the sheet code shown with its own icon. | fixed | The Sheets tree (structure layout) is now =HLA ▸ sheet code (the G58 document: RA1–RA5 under RA) ▸ sheets. The +Location level is gone and the location is written after the sheet name. Sheets without =HLA sit by sheet code under the project, and a numbered sheet with no letters sits right under its =HLA. A sheet code has a blue page-stack icon, not the yellow =HLA folder, and starts open. Test `the_sheets_tree_groups_sheets_by_sheet_code_under_their_hla`; tried in the web app |

## U14: cover sheet and A1 / A3 frames

Reference: a drawing set the user supplied on 2026-12-09 (8 pages, PDF + DXF). The files are not
stored in this repository because the drawing is marked confidential. Ask the user for them
again when implementing. Build these as **generic templates**: field values come from the project
and sheet properties, and the company name, logo and address are settings, not hard-coded text.

**A1 landscape frame (841 × 594 mm)**, used for schematics (single-line and key-line diagrams):
- Zone grid along the border: columns **1–16** across, rows **A–M** down (no I), labelled on all four sides.
- Vertical rights notice in the left margin, set as a sheet property.
- Title block along the full bottom edge, from left to right:
  1. Revision table: Index / Date / Description / Name, about 3 rows, newest at the top.
  2. Date / Ed. / Appr. names, plus Original / Replacement of / Replaced by.
  3. Project, in two lines (project name + site).
  4. Company logo.
  5. Drawing title, in two lines (e.g. "33 kV SINGLE LINE DIAGRAM" / "PANELS H01 TO H06").
  6. Job No. and Drawing No.
  7. FUNC (=), LOCN (+), SCALE (e.g. NTS), Page code (e.g. "SLD2") and Page x / y.

**A3 landscape frame (420 × 297 mm)**, used for tables (BOM, control & trip matrix):
- Zone grid: columns **1–10**, rows **A–F**.
- Same title block content, scaled down.

**Cover sheet (A3 landscape)**:
- Left panel (dark): logo, company name and tagline, drawing set type, project title (large), drawing set title, a boxed Drawing No., decorative symbols, and the company's address, tel, email and website at the bottom.
- Right panel, top strip: Job No. (+ short number) | Revision (highlighted) | Suitability | Sheet x / y and the sheet name.
- Three cards:
  - **Project**: project, description, system voltage.
  - **ICP / Customer**: name, client ref., contact, address, logo image.
  - **Site & Network**: site name, site address, grid ref., DNO, IDNO, DNO/IDNO ref.
- **Revision history** table (Rev / Date / Description / Drn. / App.), filled from the project's revisions.
- **Document control**: drawn, checked, approved, created, last edited, replacement of, replaced by.
- **General notes**: numbered, multi-line project text.
- Confidentiality footer; status strip at the bottom (e.g. "Original").

**Shared rules:**
- Every field is a project or sheet property, editable once for all sheets (see U2).
- "Page x / y" and the sheet code fill in automatically.
- The frames render the same on screen and in PDF export.
- The user picks the frame per sheet (A1 or A3), extending the per-sheet paper choice from G14.
