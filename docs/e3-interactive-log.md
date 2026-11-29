# E3.series 2021 SP2 – interactive investigation log (session 2026-11-29)

Method: the installed original (`E3.series.exe`, module E³.cable) was started and operated with
mouse clicks and keystrokes. A **copy** of the reference project
(`reference/Z-2300097462-PIX-01-30-D#A.e3s` → `app/target/e3lab/test/E3-study-copy.e3s`) was
opened, so the person's file was never changed. At the end E3 was closed with **No** to
"Do you want to save your changes to the project?", so even the copy kept its original content.
Every screenshot was cut to the E3 window, and every input was refused unless E3 was the
foreground window (`app/target/e3lab/ui.ps1`). Evidence: `app/target/e3lab/shots/NN-*.png`.

## Commands exercised

| # | Menu location / place | Command | Activation | Interaction | Observed result | Data affected | Depends on | Evidence |
|---|---|---|---|---|---|---|---|---|
| 1 | Command line / Explorer | Open project | `E3.series.exe <file.e3s>` | none | Title `E3-study-copy.e3s - E³.cable`; Messages: `I - Opening Project …`, `Project … opened.` | none | licence | 02 |
| 2 | Sheet tree | Expand structure node | click `+` of `=K14` | — | Sheets without structure (1–6) sit directly under the project; `=K14` holds location folders `+S1.R`, `+S1.D`, `+S2`, `+S4`, `<Location>` | view only | sheet =/+ | 03, 04 |
| 3 | Sheet tree | Open sheet | double-click sheet `9` | — | Sheet opens; window title `[Sheet =K14\+S1.R\9]`; the sheet's tree check box gets a red tick; terminal list sheets read `18 -X2` (number + strip) | view only | — | 05 |
| 4 | Sheet (symbol) | Context menu | select symbol `-F113`, right-click | — | Cut Shift+Delete · Copy Ctrl+C · Paste Ctrl+V · Paste Extended Ctrl+Shift+V · Duplicate Ctrl+D │ Zoom Z · Fit To Window O · Adjust Zoom J · Open Referenced Sheets Read-Only │ Move (Rotate) Ctrl+M · Align objects ▸ · Display Order ▸ │ Delete · Lock Objects Ctrl+L · Unconnect Keep Signal · Unconnect Delete Signal · Auto Route ▸ · Place New Device View… · Highlight all symbols · Swap Symbol · Jump ▸ │ Highlight Conductor Logic Lines of Signal F6 · Signal Format… │ Ignore for Cabling Table │ Sheet Properties… · Cabling Table… · Connection Properties… · Device Properties… · Symbol Properties… | none | selection | 06 |
| 5 | Context menu | Device Properties… | menu item | dialog | Tabs (two rows): Model / Shape / Slots/Pins over Device · Device II · Signal · Pins · Connector Pin Terminals · Pin Assignment · Component. Device tab: Device designation `-F113`, Higher level assignment `=K14`, Location `+S1.R` (combo boxes with ticks), View number; assembly options; Component `A9F44302` with `…`; List options `with structure`; Table symbol; Default Template; attribute table (Technical data 1/2); check boxes Don't purge if device is unused · Use structure from device · Device is master of assembly · Sealed; OK / Cancel / Apply / Help | none (Cancel) | device | 07 |
| 6 | Device Properties | Pins tab | tab click | — | Tree "Selected devices": `-F113 =K14 +S1.R  A9F44302` → symbol `MCB 3P  /9.B1` → pins 1–6 with their signals (`#3818`, `#3819`, `#3820`; pin 4 none); Mating connector, Pin gender, pin attribute table | none | connectivity | 08 |
| 7 | Device Properties | Component tab | tab click | — | (captured) | none | — | 09 |
| 8 | Project window | Devices tab | tab click | — | Top level: `=K14` and **Unassigned** (devices without an assignment); columns Devices / Placement | view | — | 10 |
| 9 | Sheet | Connection | key `C`, clicks at 3 points, double-click | — | Segments drawn black while digitising; status bar briefly showed `*** NET LOOP *** (332,164)`; after the double-click the whole connection is blue and the last leg was routed with a right angle (horizontal first). A small slash mark appears on the first segment (wire of the default type `H07V-K 1.5mm²-BK` from the toolbar) | new connection (discarded) | default wire | 11–13 |
| 10 | Sheet | Connection from a connection | `C`, click on the drawn vertical segment, double-click to the right | — | Messages: `W - No connection possible to the same net!`. The resulting geometry was not what was intended (a leg was added from the open end); **the branching rule is not fully understood** | (discarded) | nets | 14, 16 |
| 11 | Sheet | Zoom window | `Z`, two clicks | — | Zooms to the framed area | view | — | 15 |
| 12 | Main menu | Tools | click | — | Start Database Editor · Customize… · Verify · Calculation · Reports ▸ · Reload Settings… · Settings… S · Electric Settings… · Fluid Settings… | none | — | 16 |
| 13 | Tools | Reports ▸ | hover | — | Sheet ▸ · Excel ▸ · Word ▸ · Access ▸ · ASCII ▸ | none | — | 18 |
| 14 | Tools ▸ Reports | Sheet ▸ | hover | — | Contents · Bill of Material · Connections · Cables · Hoses/Tubes · Terminals (greyed in this project) | none | — | 19 |
| 15 | Main menu | Insert | click | — | Sheet… · Shared Sheet (grey) · Field · Terminal Plan… │ Last Symbol D · Block… · Dynamic Symbol · Graphic ▸ · Dimension M · Running Dimension · Text… T · Contour… (grey) · Attribute Text… · Variant Text… (grey) │ Connection C · Curve Connection B · Multi-Connection · Reconnect Connection · Connect Open End · Autoconnect ▸ · Default Wire · Default Hose/Tube (grey) · Update connector pin terminal (grey) · Cable… · Node (grey) · Template Symbol / │ Mount… · Cable Duct… │ Object… · File… | none | — | 17 |
| 16 | Window | Exit | Alt+F4 | dialog "Do you want to save your changes to the project?" Yes / No / Cancel | answered **No**; E3 closed | none | — | 20 |

## What was changed in Ohmline from these observations

* Sheet tree grouped by structure like #2 (root sheets, `=` folders, `+` folders, `<Location>`),
  sheet labels as #3 (terminal list sheets show the strip).
* Window title `… - [Sheet =HLA\+LOC\name]` (#3).
* Canvas context menu reordered to #4 (unavailable commands greyed).
* Device Properties: Pins tab tree (#6), bottom check boxes (#5); "Don't purge if device is
  unused" is honoured by Purge.
* Device tree: "Unassigned" folder and `<Location>` (#8).
* Connection drawing refuses a connection whose two ends are on one net with the same message
  as #10.
* Insert and Tools menus in the order of #12–#15; Tools ▸ Reports ▸ Sheet ▸ inserts the lists as
  sheets.

## Not investigated / limitations (stated plainly)

* Not exercised this session: creating a new project, inserting/deleting sheets, placing a
  component from the database tree, terminals and junction placement, editing device tags in
  the tree, generating report sheets, saving and re-opening, PDF export, settings dialogs,
  keyboard shortcut list. Earlier rounds used the person's screenshots and the help files for
  these; they have **not** been verified by operating the original.
* The branching behaviour in #10 is unclear (the click on a segment may not have started the
  connection there); needs a repeat at higher zoom.
* E3's own report generation (Tools ▸ Reports ▸ Sheet ▸ …) was only opened as a menu, not run.

## Session 2 – left project pane (same safeguards; copy refreshed from the reference, closed with No)

| # | Place | Action | Observed | Evidence |
|---|---|---|---|---|
| 17 | Sheets tab | look | One column "Sheets" (no info column); project; sheets 1–6 without structure; `=K14` → `+S1.R`, `+S1.D`, `+S2`, `+S4`, `<Location>`. **Only sheets are listed – no devices or fields.** | 30 |
| 18 | Sheets tab, project node | right-click | New Sub-Object ▸ · Purge Unused Objects │ Open · Open read only · Open Referenced Sheets Read-Only │ Export Drawing… · Export DXF/DWG… · Export PDF… · Export as Image… · Print… Ctrl+P │ Lock Structure · Lock Objects Ctrl+L · Renumber… · Reset Highlight · Sort │ Group Objects │ Ignore for Cabling Table · Allow for Cabling Table │ Project Properties… · Sheet Properties… · Device Table… · Terminal Table… │ Tree Control Properties… · Search Configuration… · Load Search Configuration… | 31 |
| 19 | Sheets tab, `=K14` | right-click | New Object ▸ · New Sub-Object ▸ │ Open … Print… │ Cut Shift+Delete · Cut External · Copy Ctrl+C · Delete Forced · Lock Objects · Rename · Renumber… · Highlight · Sort │ Group Objects │ Ignore/Allow for Cabling Table │ Sheet Properties… · Structure Node Properties… · Device Table… · Terminal Table… │ Tree Control / Search Configuration / Load Search Configuration | 32 |
| 20 | Sheets tab, sheet | right-click | New Sheet… · Insert File… │ Open · Open read only · Open Referenced Sheets Read-Only │ Export … · Print… │ Cut · Cut External · Copy · Delete · Lock Objects · Rename · Jump ▸ · Mark for Hyperlink │ Group Objects │ Ignore/Allow for Cabling Table │ Sheet Properties… │ Tree Control / Search / Load Search Configuration | 33 |
| 21 | Devices tab | expand | Columns Devices │ Placement. `=K14` → location folders → **devices directly** (no letter folders), sorted (-F51, -H1, -H2 …); terminal strips (-X2 …, grey strip icon) after the devices; `Unassigned` last | 34, 35, 39 |
| 22 | Devices tab, device | expand | Symbols "NAME (pins)" with placement `/10.D7` (blank when not placed), cyan = placed, yellow = not placed; symbol → pins | 36, 38 |
| 23 | Devices tab, device | right-click | Insert Terminal Plan… │ Cut · Cut External · Copy · Delete Forced · Lock Objects · Rename · Jump ▸ · Highlight all symbols · Highlight Conductor Logic Lines of Signal F6 · Save to Database… │ Ignore/Allow for Cabling Table │ Device Properties… · Device Table… │ Tree Control / Search / Load Search Configuration | 37 |
| 24 | Devices tab, strip | expand | One row per terminal (green terminal icon, number), each expandable | 40 |
| 25 | Devices tab, terminal | right-click | Insert Terminal │ Cut · Cut External · Delete Forced · Lock Objects · Jump ▸ · Highlight all symbols · Highlight … F6 · Save to Database… │ Ignore/Allow │ Device Properties… · Device Table… · Terminal Table… │ Tree Control / Search / Load Search | 41 |
| 26 | Signals tab | expand | Project → "Project Signals" → rows "**Sig** name" (named signals first, then #n) | 42, 45 |
| 27 | Signals tab, signal | right-click | Highlight · Highlight Conductor Logic Lines of Signal F6 · Place · Signal Format… · Signal Properties… | 46 |
| 28 | Panel - Placed / Not Placed tabs | look | Placed: project → `=K14`; Not Placed: flat list "-B11 =K14 +S4", "-F51 =K14 +S1.D" … with a cabinet-part icon; columns "… │ Info column" | 43, 44 |

Not exercised: the strip's own right-click menu (the click landed on a terminal), Tree Control Properties dialog, Search Configuration.

## Sheets tab – pixel comparison (E3 screenshot 05 enlarged 4×, `zoom-tree-e3.png`)

Measured and reproduced: rows 16 px; 20 px per level; 9 px +/- box with grey border; 1-px grey
dots every 2 px for the tree lines (vertical through the level's box column, horizontal to the
item); project name **bold** with a stacked-pages icon; sheets: 11 px black-bordered check box
(red tick = open sheet) + page icon with folded grey corner, text 50 px right of the line; folders
yellow; the open sheet row grey (#E5E5E5) from the text to the right edge, a clicked item blue
(#0078D7, white text); single click selects, double-click or the check box opens. Structure nodes
appear in creation order (+S1.R before +S1.D), empty ones without a +/- box, each assignment ends
with `<Location>`.
