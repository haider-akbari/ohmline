# Reference drawing sets (ELCAD) – can Ohmline reproduce them? Gap log G57–G74

**Date:** 2026-12-18. **Ohmline:** `main` at `891ef01`.

**Sources:** two issued drawing sets supplied by the user, kept **outside** the repository (see AGENTS.md):

- **CP50**: 132 kV transformer control panel, 37 pages.
- **RP3**: 132 kV line protection panel, 28 pages.

Both were drawn in ELCAD 7.7.1 on an A3 landscape frame.

**Method:**
- Every page of both PDFs was read.
- The Ohmline side was **traced** in source: `model.rs`, `engine.rs`, `render.rs`, `listpages.rs`, `reports.rs`, `seed.rs`, `framedit.rs`.
- Nothing here was replayed in a running build, so the statuses below are trace results, not app checks.

## 1. How the sets are organised

Each set is a stack of **documents**. A document is one or more sheets that share a document number, for example `(3)G76001-EA076-S0863-A` for the five annunciation sheets RA1–RA5. A sheet is identified in four ways:

| Element | Example | Meaning |
|---|---|---|
| Kind of document | `A`, `B`, `S`, `U`, `V` | `A` = cover/list of documents, `B` = explanations/overview/component list, `S` = circuit diagram, `U` = arrangement, `V` = terminal diagram |
| Plant / location | `=E..` `+CP50` | IEC 81346 function and location of the whole panel |
| Sheet designation | `D1`, `MA1`, `QA1`, `RA3`, `Z4`, `V9` | Function code (D = AC supply, G = DC supply, MA = general control, QA/QB = check-back indication, RA = alarm, SA = metering, N* = protection, Z = device list) plus a running number |
| Sheet in document | `Sheet 3+` … `5 Sh.` | Position in the document. `+` = continued on the next sheet, `-` = last sheet. The total counts this document only, not the whole project |

**Cross-references** are `/RA1.7`: sheet name and **column only**, with no row letter.

- Contact labels carry a reference back to the device's own **List of Device** sheet, for example `-F100 /Z1.1`. It does not point to the coil's sheet.
- Interruption points show the signal name over the wire end (`2L1+`) and the target (`/RA2.1`).

## 2. Sheet inventory and what Ohmline does today

| Sheet type (example) | Static or generated | Can Ohmline produce it today? |
|---|---|---|
| Cover sheet (A1) | Standard graphics and text, project fields | **Yes.** Frame cover with `{attr:…}` placeholders (U14). The producer's logo would be our own |
| List of documents (B1–B3) | Generated | **Partly.** `ReportKind::Contents` lists page, description and index columns only. It has no designation (kind, =, +), producer document number, sheet-of-sheets, date or "designed by". Columns are hard-coded in `draw_contents`. See G58, G62 |
| Designation system explanation (AB1, CP50) | Standard text and graphics | **Yes.** Comes with File ▸ New ▸ *DACI panel* as AB1/AB2, redrawn for DACI (G57, fixed) |
| Graphical symbols legend (AB2–AB3 CP50, AB1 RP3) | Semi-standard: list of the symbols used | **Yes, as a standard sheet** (AB3 of the *DACI panel* template, symbols drawn from the library, G57). Not yet generated from the symbols a project uses. See G64 |
| Protection designation and type (AB2, RP3) | Project text table | **Yes, by hand** (free text, black-box symbols) |
| Component list (AC1–AC2) | Generated BOM | **Partly.** The BOM report exists and part data is complete (`ComponentDef` part number, supplier, description). The column set and the footnote differ (Qty / Description and function / Identification data / Item / Identifying symbol / Remarks). The layout is fixed; G18 is still open. See G62 |
| Circuit diagrams (D1, G1, MA1, QA1, QB1, RA1–RA5, SA1–SA2, NA*, NC*, ND*, NE1) | Drawn | **Yes for content, with visible differences:** cross-reference format, junction style, section and colour marks, cam-switch table, CT-shorting test block. See G59, G65–G69 |
| List of Device / contact images (Z1–Z5) | Generated | **No.** Ohmline draws the contact mirror under a coil (`draw_mirror`). It has no report sheet that shows every device with all its contacts and a usage table. See G60 |
| Assembly drawing (U1) | Imported mechanical drawing, own frame | **Yes from DXF** on a sheet with its own frame (`SheetImage.dxf`, per-sheet `frame_name`). **No DWG.** See G72 |
| Connection tables (V1–V10) | Generated, one per terminal strip | **Partly.** The terminal plan has two sides, jumpers and target columns. It lacks the cable/core matrix, the line-up type and wiring header, the link column with bridge dots, insulation plates, test-socket and slide-bridge marks, and the legend footer. See G61 |

**Verdict:** Ohmline can draw every **circuit diagram** in these sets today. A checker would see that it is not the same house style. The set as a **document** cannot be reproduced yet, for four reasons:

- sheets are not grouped into documents (G58, fixed 2026-12-18);
- there are no List of Device sheets (G60);
- the connection-table layout differs (G61);
- report column layouts are fixed (G62).

The standard sheets now arrive with a new project (G57, fixed 2026-12-18): File ▸ New ▸ *DACI panel* on the frame chosen, or a company template saved with File ▸ Save as Template.

## 3. Gap log

**Priority:**
- **P1** is needed to issue a set of this kind.
- **P2** is house-style parity a checker would notice.
- **P3** is convenience.

**Size** is a rough estimate of the work: S = days, M = one to two weeks, L = more.

| # | Area | Reference sets | Ohmline now (trace) | Pri | Size | Status |
|---|---|---|---|---|---|---|
| G57 | Project templates and standard sheets | Every set starts with the same cover, designation-system and symbol-legend sheets on the chosen frame | File ▸ New offers four **hard-coded** `ProjectTemplate`s (`seed::new_project`). There is no Save as Template and no user template library. The frame cannot be chosen in the New dialog. Add-ons ▸ Create Cover Sheet only adds a cover | P1 | M | **fixed**: built-in template *DACI panel* (`stdsheets.rs`: cover, list of documents, AB1–AB2 designation system, AB3 graphical symbols from the library, AB4 general notes, DA1/GA1 circuit sheets, equipment list, terminal diagrams; graphics and text only, laid out for the frame chosen). File ▸ Save as Template keeps the project or its selected sheets in the company library (`Library.templates`); File ▸ New lists them, picks the frame and deletes templates |
| G58 | Documents within a project | Sheets grouped into documents. Each has a kind letter, document number, "Sheet n+/n-" and "m Sh." counted per document | `{page}`/`{pages}` count the whole project (`render.rs` ~469). There are no document objects and no continuation mark. `SHEET_ATTR_NAMES` has "Document type" and "Drawing number" as free text only | P1 | M | **fixed** (2026-12-18): sheets carry a kind of document and a document number (Sheet Properties). Empty number = the sheet name without its running number, so RA1–RA5 make document RA; an empty kind falls back to the list's own (contents A, lists T, terminals V, interconnection X). Project Settings ▸ Sheet count *per document* makes `{page}` give "3+" / "5-" and `{pages}` the document's sheets; `{docpage}`, `{docpages}`, `{cont}`, `{kind}`, `{document}`, `{projpage}`, `{projpages}` are always there. List sheet names take a prefix of their own (B1, AC1, V1). The DACI panel template uses all three. Not yet: a list of documents with one row per document (G62) |
| G59 | Cross-reference format | `/RA1.7`: sheet and column | `engine::place_ref` always writes `/sheet.RowColumn` (e.g. `/RA1.B7`) and has no setting | P1 | S | **fixed** (2026-12-18): Project Settings ▸ Cross-references *Sheet and column (/1.7)* (`settings.xref_column_only`, `Project::cell_ref`), used by contact and coil references, signal search, terminal plans and pin places. Clicking or PDF links resolve both forms (`reference_target`). On in the DACI panel template |
| G60 | List of Device (contact image) report | One sheet area per device: full symbol with every contact, pin numbers, and a table of where each contact is used (`/RA4.4`). It also covers terminal blocks, test blocks and black-box relays. Contact labels on the circuit point here (`/Z1.1`) | Only the contact mirror under the coil (`draw_mirror`, `contact_mirror`). No report kind, and no reference target of this kind | P1 | L | **open** |
| G61 | Connection table layout | Per strip: header (terminal range, line-up type, type of wiring); cable matrix (designation, type, cores, destination, level, core columns 1–15); Termination A and B as `=plant +loc -dev :pin`; link column with bridge dots; insulation plates; test socket and slide bridge marks; cross-reference per terminal; legend footer | Terminal plan (`render.rs` ~1308) has both sides, jumper bars and REF/TARGET. The cable matrix, header fields, plate and test-socket marks and legend are missing. Layout is fixed (G43 covers the plan configuration) | P1 | M | **open** |
| G62 | Report column layouts | Component list and list of documents have their own columns, header captions and a footnote ("When reordering equipment…") | Columns and captions are hard-coded per report (`draw_contents` and others). BOM layout is G18 (open) | P1 | M | **open** (extends G18) |
| G63 | Title-block fields | Producer and customer document number, "Designed by", "Orig./Repl.f./Repl.by", 3-line sheet title plus document-type line, kind letter box | Most can be bound with `{sattr:…}`/`{attr:…}`. The title is two lines (`title` split on "\|"). The kind letter, per-document number and continuation need G58 | P2 | S | **partial** |
| G64 | Symbol legend report | Table: symbol graphic, kind code (`-K`, `-Q`), description; only symbols used in the project | None | P2 | M | **open** |
| G65 | Junction style | T-branches drawn with a 45° chamfer (no dot). Dots are kept where four wires meet | Filled dot only (`render.rs` ~1846) | P2 | S | **open** |
| G66 | Wire section and colour marks | Tick marks across a group of wires with section text (`4mm2`, `2.5 sq mm`). Core colour per wire (`RD`, `BK`). Sheet footnote of the default wiring ("H07-K 1.5 mm² grey if not otherwise specified") | `Wire.section`/`color` exist. They are drawn only as the E³-style mid-wire box when `use_default_wire` is on. There are no group ticks and no colour text. The footnote is possible as free text, not bound to the project default | P2 | M | **open** |
| G67 | Placeholder designations for other panels | Many `-X..` terminals and `=E.. +..` boxes for equipment outside the panel, all with the same name | A name already used in the same =/+ is renamed (`assign_area`, devprops.rs ~827), so repeated `-X..` would clash. **Unverified** in the app | P2 | S | **to check** |
| G68 | Test block with CT shorting | 2RMLG01/7XG22: paired test circuits, CT circuits short on withdrawal. SCB6 terminals with test sockets and slide links shown in the connection table | `TEST_BLOCK` is four plain circuits (seed.rs ~1086). `TERMINAL_TEST`/`TERMINAL_DISCONNECT` exist. There is no shorting relation and no marks in the plan | P2 | M | **open** |
| G69 | Cam and selector switch position table | Switch positions (OFF/C, OFF, ON, ON/C; R-Y … B-N) drawn by the actuator. Contacts numbered `3(1)` | One gate per contact pair (seed.rs ~1646). Pin names are free text, so `3(1)` works. There is no position-table graphic or data | P2 | M | **open** |
| G70 | Relay internal diagrams | 7SA522, 7SJ80, TS101 drawn with binary inputs and outputs and the power supply. Partial views on circuit sheets, full view on Z sheets | Component and symbol editor can build them (`compedit.rs` master/slave gates). This is library content, not code | P3 | M (content) | **open** |
| G71 | Column headings | A function text above each column ("Cubicle heating", "DC Supply A") | Free text. No per-column description attribute that feeds the frame or the list of documents | P3 | S | **open** |
| G72 | DWG import | Assembly drawing (U1) came from AutoCAD | DXF import with wizard works. DWG is not parsed (the wizard title says DWG/DXF) | P3 | L | **open** (G47 partial) |
| G73 | Side strip file information | Vertical strip with tool version, project path, symbol libraries, archive path | Frame texts can be vertical and bound to attributes. No placeholders for file name, app version or library names | P3 | S | **open** |
| G74 | Device-sheet reference on contacts | Each contact and device label shows `/Z1.1`, the location of its device-list image | `TextType::RefToMaster` points to the master gate (coil) instead. G60 needs a second target | P2 | S | **open** (after G60) |

**Already supported** (no row needed):
- IEC 81346 `= + -` designations, with each part hidden per device (U3).
- Dash-dot location boxes (`Field`) that assign =/+.
- Dashed black-box outlines.
- Interruption points with signal name and target.
- Rotated and multi-line text.
- Multi-contact devices across sheets.
- Free sheet names (`RA1`, `Z4`).
- Per-sheet frame.
- Cross-reference PDF links.
- About 200 built-in symbols, covering every basic symbol on the legend sheets: NO/NC contact, coil, MCB 1P/2P with aux, key switch, lamp, diode, resistor, socket, terminal, CT, VT, earth switch, isolator, circuit breaker, bell, horn/hooter, meters.

## 4. Standard sheets: proposal for G57

**Status (2026-12-18): phase 1 done.** Built as proposed, with these choices:

- **Built-in template** *DACI panel* (`src/stdsheets.rs`):
  - A1 cover, then the list of documents;
  - AB1 designation system (structure, plant, location, kinds of document, examples, cross-reference reading);
  - AB2 device letters and function codes;
  - AB3 graphical symbols, 33 rows drawn from the symbol library;
  - AB4 general notes (wiring, terminals, panel);
  - DA1 and GA1 circuit sheets, then the equipment list and terminal diagrams.
- **Content:** the standard sheets are texts, shapes and symbol graphics with no devices. They are redrawn for DACI and keep the reference information. They are laid out for the A3 drawing area and scaled to the frame chosen in File ▸ New.
- **Company templates** live in the company library (`Library.templates`, saved with `library.ohmlib` or the browser library), not in a separate template file.
  - File ▸ Save as Template stores the project or its selected sheets, without revisions, change marks or frozen list data.
  - Choosing another frame for a company template swaps the frame only; its content is not laid out again.
- **Since then:** the template counts sheets per document, names its lists B1 / AC1 / V1 and writes column-only cross-references (G58, G59, fixed 2026-12-18).
- **Still open:** report slots in the reference layout (G60–G62).


What should arrive with a new project, judging by these sets:

1. **Cover sheet:** frame cover with project attributes (customer, project, =plant +location, panel title).
2. **List of documents:** a report placeholder, filled on Regenerate (needs G58/G62 for this layout).
3. **Designation system:** static explanation of `= + -` and the document kinds and function codes.
4. **Graphical symbols:** static to start with, generated later (G64).
5. **Component list, List of Device, connection tables:** report placeholders (G60–G62).
6. **Notes:** e.g. default wiring ("H07-K 1.5 mm² grey unless stated"), panel colour, IP rating.

**Suggested design:**

- **What a project template holds:**
  - the frame (and paper);
  - default project and sheet attributes;
  - the designation and cross-reference settings;
  - an ordered list of **standard sheets** (graphics and text, copied as-is, with `{attr:…}` placeholders resolved at draw time);
  - **report slots** that File ▸ New creates empty and Regenerate fills.
- **File ▸ New:** the user picks a template (for example "DACI A3 control panel" or "DACI A3 protection panel"). That fixes the frame, and the standard sheets come with it under their sheet names (`A1`, `B1`, `AB1` …).
- **File ▸ Save as Template:** saves selected sheets of the open project plus its settings to a template file. Templates sit in the library next to the frames. They work in the web app through the same storage as `.ohmframes`. The four built-in templates stay as defaults.
- **Phases:**
  1. G57 template file, Save as Template and the frame choice in File ▸ New.
  2. G58 documents and G59 cross-reference format.
  3. G60–G62 reports in this layout.

**Copyright and branding:** the designation-system and symbol sheets in the reference sets carry the producer's copyright notice and logo. DACI's standard sheets should be **redrawn** in our own words and frame, not traced from those pages. The IEC 81346 scheme they explain is a public standard; the producer's page is not.
