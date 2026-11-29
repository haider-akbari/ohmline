# E3.series 2021 SP2 – workflow investigation log (session 3, 2026-11-29)

Method: the installed original (`C:\Program Files\Zuken\E3.series_2021\E3.series.exe`, module
E³.cable) was operated with mouse and keyboard through desktop control. Only **disposable**
projects were changed: `capture/e3-study/drawing-study.e3s` (a copy of the reference) and new test
projects in `capture/e3-study/`. The reference project and the copy in Downloads were never saved
(their timestamps were checked afterwards). Evidence: screenshots in `capture/e3-study/shots/`
where saved, otherwise the session transcript.

Columns: menu location · command · activation · interaction · result · data affected ·
dependencies · evidence. "Not tested" is written where something could not be exercised.

## Part A – drawing on the reference copy (sheet 12)

| # | Menu location | Command | Activation | Interaction sequence | Result | Data affected | Depends on | Evidence |
|---|---|---|---|---|---|---|---|---|
| W1 | Sheets tree | Study each sheet | double-click sheet 1–26 | — | Sheets 1 cover, 2 contents, 3–6 symbol legends (tables of symbol / designation / description), 7–15 schematics (power distribution, CT circuit, PT circuit, control, indication, spare contacts, VCB master symbol, relay master symbol MICOM P122 with slave reference columns, relay settings table), 16–17 BOM, 18–26 terminal lists (one strip per sheet). Schematics use fields (dashed coloured frames with `+S1.D` etc.), black-box device outlines (dash-dot), cross-references `/14.C2` under contacts, signal-reference arrows with `/7.D8`, terminals `-X5 34` drawn as small circles on the wire, notes text. | view | — | transcript |
| W2 | Sheets tree | Open several sheets | double-click | — | Every opened sheet stays open: its check box keeps the red tick (sheets 2–16 ticked at once). | view | — | transcript |
| W3 | Component window | Place component by drag | press on `3RV1011-0AA10`, drag onto sheet, release | single click first shows the product picture in Preview | Device **-F114** placed (next free F number), drawn horizontally (1/L1→2/T1 …); project title gets `*`; Messages lists `W - Unknown attribute name 'Class_polish'` … (database attributes); status back to "Ready" (one placement only). | new device + symbol | component DB | transcript |
| W4 | Sheet | Insert connection | key `C`, click start pin, click corners, double-click end pin | dashed rubber band from the last point to the cursor | Direct route into a pin facing away: refused – `W - No or invalid way to connect to digitized connect node !`, status `*** COLLISION *** (324,95.9)`; a partial stub may remain (`W - No valid connect point at position (255.889,88.035)`). Route with corners clear of symbols: accepted, drawn blue, legs as clicked (not forced orthogonal), wire-type marker mid-wire, whole net shown with dotted boxes. | new connection | default wire type (toolbar `H07V-K`, `1.5mm²-BK`) | transcript |
| W5 | Sheet | Move (Rotate) | select symbol, Ctrl+M, move mouse, click | dashed ghost follows; status `Move to position (332,92) Shift (6,-4)` | `Move completed at position (332,92) Shift (6,-4)`; the connection stays on the pin with an added jog. A quick press-drag on the symbol did **not** move it. | symbol position, wire geometry | — | transcript |
| W6 | Sheet | Double-click text / symbol | double-click | — | On "-F114": the text alone is selected (handles; text toolbar height 3.175 mm). On the symbol graphics: nothing opened. | none | — | transcript |
| W7 | Sheet | Zoom | `Z` + two clicks / drag; toolbar zoom-in (step "in ratio defined by setting"), `O` fit; wheel, Ctrl+wheel | — | Z-window zooms; toolbar steps; O fits; wheel / Ctrl+wheel gave no zoom in the fitted view. | view | — | transcript |
| W8 | File | Exit | File ▸ Exit | "Do you want to save your changes to the project?" Yes/No/Cancel → **No** | E3 closes, copy unchanged. | none | — | transcript |

Limitation: one click meant for File ▸ Exit in an empty E3 window hit the recent-files list and opened `Downloads\Z-…#A.e3s`; E3 logged `E - locked attribute 'HISTORY_TDATE' deleted` on load. It was closed without saving (no prompt) and the file's timestamp (2026-11-28 16:43) is unchanged.

## Ohmline observations for the same steps

| # | Step | Ohmline result |
|---|---|---|
| O1 | Drag MPCB-6.3A from Component tree | Ghost while dragging, status `Place MPCB-6.3A here as = + … R rotate · X / Y mirror · Esc ends`; placed as -Q3 (`I - Placed -Q3 (MPCB-6.3A)`); placement continues with a second ghost. |
| O2 | Wire -Q3:1 → N line | `C`, click pin, click on the line → wire with junction dot; tool stays active. A click on empty space adds a bend. |
| O3 | Drag -Q3 | Symbol moves live, the wire follows with an added jog; no readout. |
| O4 | Drag the "-Q3" text | Moves the whole symbol. |
| O5 | Alt+Backspace | Undoes the move. |

## Part B – workflows on a new disposable project (`capture/e3-study/test1.e3s`)

| # | Menu location | Command | Activation | Interaction sequence | Result | Data affected | Depends on | Evidence |
|---|---|---|---|---|---|---|---|---|
| P1 | File | New | File ▸ New (Ctrl+N) | none – no dialog | Project "Untitled" with sheet 1; Messages `Project C:\Users\DELL\Desktop\Craft\app\Untitled.e3s created.` (only an `Untitled.lck` lock file is written in the working directory until saved). Project window tabs in this template: **Sheet** (columns Sheet │ Info column) · Panel - Placed · Panel - Not Placed · Devices. Wire toolbar defaults `H07V-K`, `1.5-BK`, `CoreName_hori`, `CoreName_vert`. | new project | template `Project_IEC.e3t` | transcript |
| P2 | File | Save As | F12 | Windows Save dialog, file type "Schema File (*.e3s)" | `I - File …\capture\e3-study\test1.e3s saved  - ready to continue...`; project renamed `test1` in the tree. | file written | — | transcript |
| P3 | File ▸ Import / Export | (submenus) | hover | — | Import ▸ opened an empty submenu in this installation. Export ▸ Drawing… · DXF/DWG… · PDF… · VRML… · STEP… · DGN… · WebView… · As Image… · CGM… (grey) · XVL… (grey, shown with a sheet open). | none | licence/modules | transcript |
| P4 | Tools | Settings… | Tools ▸ Settings… (`S`) | dialog **Electric Settings**, categories General / Connection / Placement / Graphic / Dimensions / Panel / Variants/Options / MIL-Standard / Electrical Checks / Auto Routing; OK / Apply / Cancel / Help | General: working grid 4 mm, snap size 1.5 mm, alternative grid, mm/inch, automatic backup, template `Project_IEC.e3t`, CR-5000 compatibility, align distances. Connection: **Allow inserting symbol in connection** ✓, Keep signal for all connections ☐, **Reconnect after deleting symbols** ✓, preferred direction vertical; Allow net loops ☐; unconnect if conductor not routed ✓; template symbols CoreName_hori/vert; Connect and Wire = "connect only graphically" (alternative "connect and use default wire"). Placement: prefixes `=` `+` `-`, blocks `A`, cables `W`; **Shorten HLA/location against sheet/field** ✓, **Use HLA and location of sheet/field** ✓, **Rename devices when changing the designations for sheet/field** ✓; IEC 81346 options. Closed with Cancel. | none | project settings | transcript |
| P5 | Tools | Customize… | menu | tabs Commands · Toolbars · Keyboard · Menu · Add-ons · Application Look · Options | Keyboard tab: Category + Commands list, "Set Accelerator for: Default", Current Keys, Press New Shortcut Key, Assign / Remove / Reset All. Toolbar tooltip seen: "Snap move mode (W)". **The full shortcut list was not enumerated.** | none | — | transcript |
| P6 | Insert | Sheet… | Insert ▸ Sheet… | dialog **Insert New Sheet**: Name (next number `2` proposed), Higher level assignment, Location (editable combos), Format `DINA3`, Characteristic, Type `Schematic`, insert position first / end, format preview, Region (grey) | Sheet 2 created and opened at once with the DINA3 frame. Typing into a combo showing `<no entry>` appended to that text (`=<no entry>A1`). | new sheet | sheet formats | transcript |
| P7 | Sheet tree ▸ sheet | Sheet Properties… | right-click | dialog **Sheet Properties** (tab Sheet Info): Name / HLA / Location with tick boxes, Format, Characteristic, Schematic Type(s), attribute table (Name (1), Name (2), Document number, Drawing number, Customer, Order number …), OK / Cancel / Apply / Help | After `A1` / `CAB` the tree shows `2 =A1 +CAB` (prefixes added automatically; this template lists sheets flat with their designation). | sheet attributes | — | transcript |
| P8 | Component window | Search | Description combo `*contactor*`, Enter | — | Tree reduced to folders with matches (wildcards). A component expands to its **symbols** (ZUK07-50-18, S00305, ZUK07-02-06, S00229) and model; selecting shows the description in the status bar and a picture/symbol in Preview. Double-click on a component only expands/collapses it (no placement). | none | component DB | transcript |
| P9 | Component window | Place component | click component, then drag onto the sheet | — | Only the **first** symbol is placed: `Symbol ZUK07-50-18 (component: 3RT10151AH02) placed at position (120,108)`; the device takes `=A1 +CAB` from the sheet. A drag without a prior click sometimes did not drop. | new device | — | transcript |
| P10 | Devices tab | Place remaining symbols | drag unplaced (yellow) symbol rows onto the sheet | — | Coil (A1/A2) at /2.D3, main contacts at /2.E5. Device tree in this template groups by letter (`-Q` folder), columns Devices │ Placement │ Info column (article number). | symbols placed | — | transcript |
| P11 | Sheet | Cross-references | automatic | — | Immediately: coil shows `/2.C3`; contact-image symbol shows contacts 1-2, 3-4, 5-6, 21-22 with `/2.E5` and `/2.D3`. Device Properties lists them as text attributes "Reference to slave (1) /2.D3", "Reference to slave (2) /2.E5", "Reference to master /2.C3". | text attributes | master/slave symbols | screenshot saved by the tool |
| P12 | Devices tab ▸ device | context menu | right-click | — | With unplaced symbols the menu starts **Place · Place One-by-One** │ Place New Device View… · Insert Terminal Plan… │ Cut … │ Device Properties… · Device Table… │ Tree Control Properties… | none | — | transcript |
| P13 | Device Properties | Edit device tag | Device designation `-Q1` → `-K1`, OK | tabs Component · Functional Attributes · Model · Shape · Slots/Pins · Contour / Device · Device II · Signal · Pins · Connector Pin Terminals · Pin Assignment | All symbols show `-K1`; the device moves to a `-K` folder in the tree. | designation | — | transcript |
| P14 | Sheet | Connection pin–pin | `C`, click coil A2, double-click contact 1 | — | Straight wire; command ends ("Ready"); whole net shown with dotted boxes. **No wire-type marker** in this project ("connect only graphically"). | new connection | P4 | transcript |
| P15 | Sheet | Junction | `C`, click contact 3, click corner, double-click on the existing wire | — | T-junction with a filled dot. | connection + node | — | transcript |
| P16 | Component window | Terminal into a wire | search `*terminal block*`, folder Feed-through terminal block, click `3208760`, drag onto the wire | — | `Symbol ZUK03-02-18 (component: 3208760) placed at position (156,128)`; device **-X1**; the wire is split and the terminal sits in series; tree gets a `-X` folder. | terminal, wire split | P4 | transcript |
| P17 | File | Save / Close / reopen | Ctrl+S; File ▸ Close; recent `1 test1.e3s` | — | `… saved - ready to continue...`, `I - Project 'test1' closed`, `I - Opening Project …`, `… opened`. After reopening **no sheet is open**; sheet 2 content intact. | file | — | transcript |
| P18 | Tools ▸ Reports ▸ Sheet | Bill of Material | menu | — | `I - gathering components / devices / terminals … I - script done`; new sheet **BOM_1** opened: "bill of material", header Higher Level Assignment / Location designation, columns Pos · No. · Article Number · Description · manufacturer · Device designation; rows 3RT10151AH02 (Siemens, `=A1+CAB-K1`) and 3208760 (Phoenix Contact, `=A1+CAB-X1`). | report sheet | report scripts | transcript |
| P19 | File ▸ Export | PDF… | menu | dialog "PDF Files": range All / Current sheet / Selection / Sheets ("1;3;5-12"), Acrobat 8, pagination, security (no printing/modifying/copying, password), colour "Auto Colour", PDF/A, external documents, 3D, compression; Save | `Writing data to file: […\test1.pdf]`, then "Show the exported PDF file?" Yes/No → No. `test1.pdf` (64 KB) written. | file | — | transcript |
| P20 | File | Exit | File menu, `x` | — | E3 closed (saved before, no prompt). | none | — | transcript |

### Not exercised in this session (stated plainly)
* Every toolbar button individually; the complete keyboard-shortcut list; Graphic / Dimensions / Panel / Variants / Auto Routing settings pages.
* Insert ▸ Terminal Plan, Insert ▸ Node, Connect Open End, signal references across sheets, cables, Excel/ASCII reports, Contents and Connections report sheets, DXF/DWG and image export.
* Renaming a device directly in the tree, deleting a symbol to see "Reconnect after deleting symbols".
* Mouse-wheel behaviour when zoomed in (only tried in the fitted view).

## Feature inventory (operated in E3, with Ohmline status)

| Workflow | E3 (operated) | Ohmline today |
|---|---|---|
| New project | P1 – immediate, template based, sheet 1 | File ▸ New: cover sheet + sheet 1 |
| Save / Save As / reopen | P2, P17 | yes |
| Insert sheet with =/+ | P6 | Insert ▸ Sheet… dialog (to compare, G14) |
| Sheet properties | P7 | Sheet Properties dialog |
| Component search | P8 – wildcards, component expands to symbols | substring filter, no expansion (G21) |
| Place component | W3, P9 – drag, first symbol only | drag or double-click, first symbol; placement repeats (G1, G22) |
| Place remaining symbols | P10, P12 | symbol rows / Place One-by-One on symbols (G12) |
| Cross-references | P11 – automatic, stored as attributes | automatic `/sheet.col` texts |
| Edit device tag | P13 | Device Properties designation |
| Wires / junctions | W4, P14, P15 | yes; G3–G5, G8 |
| Terminal into wire | P16 | code exists (`insert_into_wires`) – verify in the GUI |
| Move with wires | W5 | yes; G6 |
| BOM report sheet | P18 | Tools ▸ Reports ▸ Sheet ▸ Bill of Material |
| PDF export | P19 – options dialog | all sheets, no options (G19) |
| Settings | P4 | Project settings dialog (option set differs, G20) |
