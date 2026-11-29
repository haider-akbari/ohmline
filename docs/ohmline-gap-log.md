# Ohmline vs E3.series – gap log (fix later)

Differences found by operating the installed original (E3.series 2021 SP2, E³.cable) and Ohmline
side by side. Each row is something an engineer would notice. **Nothing here is fixed yet** unless
the Status column says so. Evidence numbers refer to [e3-workflow-log.md](e3-workflow-log.md).

| # | Area | E3 behaviour (observed) | Ohmline behaviour (observed) | Status | Evidence |
|---|---|---|---|---|---|
| G1 | Place from database | Dragging a component from the Component tree onto the sheet places **one** device (next free number, e.g. -F114) and returns to "Ready". | After the drop a second copy stays on the cursor (placement repeats until Esc). | open | W3, O1 |
| G2 | Device designation text | "-F114" is its own text object: a click selects only the text (handles, text toolbar shows its height 3.175 mm), so it can be moved off wires. | The designation belongs to the symbol; dragging "-Q3" moves the whole breaker. | open | W6, O4 |
| G3 | Wire collision | A connection that would run through a symbol is refused: Messages `W - No or invalid way to connect to digitized connect node !`, status bar `*** COLLISION *** (x,y)`. | Wires can be drawn straight through symbols. | open | W4 |
| G4 | Wire rubber band | While digitising, a dashed line runs from the last point to the cursor; a double-click ends the connection and the command ends (status "Ready"). Clicked points are kept as clicked (a slightly slanted leg stays slanted). | A wire ends on a pin/wire click, then the tool stays active for the next wire ("click a start point"). | open | W4, O2 |
| G5 | Wire type marker | A small slash marker in a dashed box sits mid-wire, showing the default wire type `H07V-K 1.5mm²-BK` from the toolbar. | No marker. | open | W4 |
| G6 | Move feedback | Ctrl+M: a dashed ghost follows the cursor; status bar `Move to position (332,92) Shift (6,-4)`; after the click `Move completed at position … Shift …`. | The real symbol moves; no position/shift readout. | open | W5, O3 |
| G7 | Several open sheets | Every sheet opened with a double-click stays open (ticked in the Sheets tree; window list). | Only one sheet is open at a time. | open | W2 |
| G8 | Net highlight after wiring | When a connection is finished the whole net (connected terminals and symbols) is shown with dotted boxes. | No net highlight. | open | W4 |
| G9 | Mouse wheel | Wheel and Ctrl+wheel did **not** zoom in the fitted view (zoom via Z window, toolbar zoom buttons, O = fit). | Wheel zooms. | open (check E3 again when zoomed in) | W7 |
| G10 | Component preview | Selecting a database component shows its **product picture** in Preview. | Preview shows the symbol graphics. | open (Ohmline has no pictures) | W3 |
| G11 | Symbol double-click on sheet | Double-click on the symbol graphics or on its text did not open a dialog (text gets selected). | (not yet compared) | to check | W6 |
| G12 | Device menu – place | A device with unplaced symbols offers **Place** and **Place One-by-One** at the top of its tree menu. | Only the symbol rows offer Place / Place One-by-One. | open | P12 |
| G13 | New project | File ▸ New creates "Untitled" with one sheet at once, no dialog (template `Project_IEC.e3t`). | Creates a cover sheet and sheet 1. | open (decide which template) | P1 |
| G14 | Insert sheet | Insert New Sheet: Name (next number), HLA, Location, Format, Characteristic, Type, insert first/end; new sheet opens at once; `=`/`+` added automatically. | Insert New Sheet dialog exists; fields and behaviour not yet compared. | to check | P6 |
| G15 | Reopen | After opening a project no sheet is open. | (to check) | to check | P17 |
| G16 | Cross-reference storage | References are text attributes of the device ("Reference to slave (n)", "Reference to master"), visible in Device Properties. | References are computed for drawing; not shown as attributes in Device Properties. | open | P11 |
| G17 | Tree layout per template | The new-project template lists sheets flat (`2 =A1 +CAB`) and devices in letter folders (`-K`, `-X`); the reference project uses structure folders. Layout is a project setting (Tree Control Properties). | Fixed structure layout. | open (low) | P7, P10 |
| G18 | BOM sheet format | Template BOM sheet "BOM_1": Pos · No. · Article Number · Description · manufacturer · Device designation, HLA/Location header. | BOM sheets follow the reference drawing's layout ("BOM.1"). | open (template choice) | P18 |
| G19 | PDF export | Options dialog: range (all / current / list), PDF/A, security, colour, compression; then "Show the exported PDF file?". | Exports all sheets, no options, no prompt. | open | P19 |
| G20 | Settings | Electric Settings with separate snap size (1.5 mm) and grid (4 mm), "Allow inserting symbol in connection", "Reconnect after deleting symbols", net loops, placement prefix rules, rename devices with sheet/field. | Project settings have a different, smaller option set. | open | P4 |
| G21 | Component search | Wildcards (`*contactor*`) filter folders; a component expands to its symbols and model. | Substring filter; components do not expand. | open | P8 |
| G22 | Double-click in database | Double-click only expands/collapses a component; placing is by drag. | Double-click places. | open (low) | P8 |
| G23 | Wire-type marker depends on setting | The marker (G5) appeared in the reference project but not in a new project using "connect only graphically". | — | note for G5 | P14 |

Already fixed (session 2026-11-29, tree/menu round): device double-click expands, symbol click selects / double-click jumps with zoom and magenta frame, Preview shows the picked tree item, trees start collapsed, Place New Device View… in the device menu, sheet menu Open/Close and Device Table…, OK/Cancel/Esc in property dialogs, E3-like Edit/View/Format/Add-ons menus.
