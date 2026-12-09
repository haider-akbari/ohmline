# 13 — User issue log (web app testing)

Issues found while testing the web app (https://haider-akbari.github.io/ohmline/). They are
**logged only**: do not fix them until the user asks for a fix round. Both builds share one
codebase, so a fix applies to the web and desktop apps alike unless a row says otherwise.

Status: **open** → **fixed** (with commit/test) or **won't fix** (with reason).

| # | Area | Reported behaviour | Expected | Status | Notes |
|---|---|---|---|---|---|
| U1 | Sheet: device | Double-clicking a device on the sheet does not open its properties. | Double-click a device opens **Device Properties**. | open | Reverses G11 (which copied E³: double-click only selects). User decision 2026-12-09 overrides G11. `input.rs` |
| U2 | Sheets tree | The whole project cannot be selected in the Sheets pane to edit properties shared by all sheets. | Select the project (or several sheets), right-click, and edit common title-block fields (Drawn by, Checked by, etc.) for all sheets at once. | open | `trees.rs` sheet context menu, title-block fields |
| U3 | Device Properties | Designation, location (+) and HLA (=) are always shown on the drawing. | A tick box left of each field; unticked hides that text on the drawing. | open | `devprops.rs`, `render.rs` |
| U4 | Device Properties: attributes | Attributes are listed but cannot be shown on the schematic. | A tick box per attribute; ticked attributes are drawn on the schematic next to the device. | open | `devprops.rs`, `render.rs`, saved in the project |
| U5 | Sheet → Devices tree | Ctrl+click on a device does nothing special. | Ctrl+click a device switches the left pane to the **Devices** tab and expands that device's symbol tree. | open | `input.rs`, `trees.rs` |
| U6 | Dialogs | Long dialogs grow past the bottom of the browser window. | Dialogs never exceed the visible window; content that doesn't fit scrolls. | open | `dialog.rs` (shared dialog frame) |
| U7 | Connection tool (web) | Pressing **C** sometimes does not start the connection cursor; after pressing Esc a few times it works. | **C** always starts the connection tool on the first press. | open | Likely keyboard focus or a leftover tool/drag state blocking the shortcut. Reproduce steps still needed. `input.rs` `handle_keys` |
| U8 | Wires | A wire drawn with several clicks moves as separate segments. | Collinear segments with no device between them act as one wire when selected or moved. | open | `model.rs` wire segments, `input.rs` move |
| U9 | Fields | Right-clicking a selected field offers no way to change its colour or line style. | The field context menu (and properties) let you change colour and line style. | open | `input.rs` context menu, field model |
| U10 | Selection | Open wire ends can be selected one at a time but are not picked up by a selection rectangle. | Rubber-band selection includes open wire ends inside the rectangle. | open | `input.rs` frame selection (G56 covered gates, wires, texts, fields, images) |
| U11 | Signal reference | When placing or assigning a signal reference, a slave signal cannot be picked. | Every signal can be chosen, including slave signals. | open | Needs the exact steps (place from the database or assign afterwards). `SignalRef` component kind |
| U12 | Signal reference | Two signal references cannot be connected in parallel. | Two signal references can be wired in parallel to the same net. | open | Check whether the connection tool's collision or net rules refuse it. `input.rs`, `engine.rs` |
| U13 | Canvas zoom | Double-clicking the mouse wheel (middle button) does nothing. | A middle-button double-click zooms to extents (fit the whole sheet). | open | `input.rs` canvas pointer handling. Same as the existing fit command. |
| U14 | Sheet templates | Only the built-in IEC frame and cover sheet exist. | A cover sheet and A1 and A3 plot frames modelled on the user's reference drawing set. See [U14 spec](#u14-cover-sheet-and-a1--a3-frames) below. | open | `model.rs` `Paper`, `sheet_frame`; `render.rs` frame and title block (screen and PDF); `framedit.rs` |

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
