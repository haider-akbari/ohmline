# Mechanics sheet – rules taken from the reference product and how Ohmline applies them

Sources: decompiled `E3.series.exe` (Ghidra, addresses below), installed scripts (`scripts/WireNumberMain.vbs`,
`reports/*.vbs`, `scripts/tools/Classes.vbs`), project template `Project_IEC.e3t`, and the shipped
Access databases (`Components.mdb`, `symbols_IEC.mdb`, `Configuration.mdb`), read from copies.
No code was copied; Ohmline implements these rules in its own code (`src/engine.rs`, `src/geom.rs`).

## Master / slave
| Rule | Value | Source |
|---|---|---|
| A gate is a master when its component gate has a non-empty slave list | rule | `get_master_gates` 0x141ef5180 |
| Free device (no component): master when its own gate has slaves or flag 0x1000 | rule | 0x141ef5180 |
| Reference-to-slave texts (type 18) map positionally to slaves; pin-view cells last; explicit link (flag 0x1000) overrides | rule | `get_slave_cell_by_text` 0x141efb730 |
| Reference to master = text type 16, reference to slave = type 18 | 16 / 18 | `Configuration.mdb` TextInformation; help |
| Pins on no symbol live in a `.NOCONN.` gate; supply pins in `.SUPPLY.` | rule | strings 0x1428980e0, `append_noconn_devgat` |

## Cross-references
| Rule | Value | Source |
|---|---|---|
| Reference format | `[=HLA][+LOC]/sheet.column`, HLA/LOC shortened when equal to viewing sheet | `CBREFSET` rows 199/202 in `Project_IEC.e3t`; `REFSETFLG_SHORTEN` |
| A3 columns | 8; bounds 4.8, 60, 110, …, 360, 415.2 mm | `DBSYMBRD` "DINA3" |
| A3 rows | A..F; bounds 4.8, 48.5, 98.5, 148.5, 198.5, 248.5, 292.2 mm (Y-down conversion) | `DBSYMBRD` |
| Item designation separators | `=` `+` `-` `:` | `CBHEAD` SEPARATOR_* |

## Connectivity and numbering
| Rule | Value | Source |
|---|---|---|
| Snap grid | 4 mm | `CBHEAD` GRIDSIZE |
| Symbol units | 0.1 mm in the symbol DB (text height 25 → 2.5 mm) | `symbols_IEC.mdb` |
| Wire number modes | Number, Sheet.Number (restart per sheet, `sheet.n`), Signal, PLC, Clear | `WireNumberMain.vbs` |
| Numbering order | sheet order, then X, then Y top→bottom of the connection's first pin | `InitWireNumberElement` in the script |
| Existing numbers kept and skipped | rule | `CreateWireNumberElements`/`CreateNewWireNum` |
| Only system signals (`#n`) numbered unless "All"; others get the signal name | rule | `CheckSignalName` |
| Terminals interrupt numbering unless IgnoreTerminals | default: interrupt | script header |
| Wire number label placed at the middle of each straight segment ≥ 2 × alt grid | Ohmline uses 2 × grid (8 mm); alt grid value **estimated** | `PlaceWireSymbol` |
| Signal references with the same name join one signal across sheets | rule | help "Signal References" |
| Connection lines drawn blue; no two lines on top of each other | rule | E3 help (connections) |
| Shift held while digitising a connection → free-angle segment (no elbow) | rule | E3 help (Insert Connection) |
| Insert → Autoconnect Inside Area (both / vertical / horizontal) joins free pins facing each other in a frame | rule | E3 help (Autoconnect) |
| Unconnect removes the connection lines touching the selected symbols' pins | rule | E3 help (Unconnect) |
| Cross-reference format `/sheet.RowColumn` (e.g. `/13.E6`) | rule | Quick Tour |

## Reports
| Rule | Source |
|---|---|
| BOM groups devices by component; qty, article number, description, supplier, price | `PartsMain.vbs` |
| Terminal plan: destinations with the same assignment/location as the strip are internal, others external | `TerminalsMain.vbs` `GetDest` |
| Connection list sorted by signal / wire, from-to pins | `ConnectionMain.vbs` |
| Terminal plan fallback when everything shares one location: top node = internal side | **estimated** |

## Keyboard commands (drafting)
Source: accelerator table 2001 in `E3.series.exe` resources (`.rsrc/1033/ACCELERATOR/2001`), command
names from the program's MENU resources and string table. Ohmline uses the same default keys:
C connection · Space corner · Backspace back · D last symbol · R rotate · X / Y mirror on X / Y axis ·
Ctrl+T rotation/mirroring · Ctrl+M move · W snap move mode · T text · O fit to window · Z zoom ·
J adjust zoom · + / = / - zoom in/out · N next object · P input coordinates · S settings · F2 rename ·
F3 search · Shift+F3 reset highlight · F5 refresh · F6 / Shift+F6 highlight signal / reset ·
F11 full screen · F12 save as · Ctrl+A/C/X/V/D/Z/Y/N/O/S/P · Alt+Backspace undo · Del · Esc abort ·
PgUp/PgDn/Home/End sheets (help: Keyboard, Mouse, Cursor). Arrow keys move the cursor by one grid in
the reference; Ohmline moves the selected symbol by one grid instead (**adaptation**).
Not yet implemented: Shift+C bus, B curve connection, L levels, M dimension, Q assign cable,
Ctrl+W change signals, Ctrl+L/U lock.

## Assignment, location and fields
| Rule | Value | Source |
|---|---|---|
| A new device takes the = assignment and + location of where it is placed: the innermost field holding the point, else the sheet's | rule | E3 help (Fields; Sheet Properties) |
| Its name is the next free one for its letter in that = / + (terminals: next number on the strip there) | rule | E3 device naming |
| Placing the first symbol of an unplaced device without = / + gives it the area's | rule | E3 help |
| Field = dash-dot frame with its own = / +; "Apply to devices inside" and the sheet's "Give devices its = and +" update existing devices | rule | E3 help (Insert → Field) |

## Plot frame and report sheets
| Rule | Value | Source |
|---|---|---|
| Plot frame shared by all sheets: format DINA4…DINA0, column/row count, title block cells with placeholders ({project}, {title}, {sheet}, {page}, {attr:Name}…) | Format → Plot Frame | E3 sheet formats (DINA3 border data) |
| Lists inserted as sheets (Insert → Report Sheets): table of contents, parts list, device list, terminal plan, connection list; one sheet per page, names BOM.1, TP.1… | rows per page = space between heading and title block / 5 mm | E3 "Terminal Plan" / report sheets |
| Report sheets always show current data; "Update" adds or removes pages as the data grows or shrinks | rule | — |

## Revision management (Add-ons → Revision Management)
| Rule | Value | Source |
|---|---|---|
| Index = version.revision; project release → version + 1, revision 0; modification release → revision + 1 | e.g. 1.0, 1.1, 2.0 | E3.RevisionManagement manual §3.1 |
| Project release: change marks removed, release entered in every sheet's title block, state archived | rule | §3.1 |
| Modification release: object comparison with the last release; changed objects get change marks; release entered only on changed sheets; changes listed (Modification list sheets) | rule | §3.1, §4.11–4.12 |
| Compared: sheets (title, =, +, number), devices (designation, component, function, attributes, pin numbers), symbols (placed / moved / removed), connection lines (by geometry; number, colour, cross-section), texts, fields | rule | §4.5 comparison options |
| Free comparison lists changes without releasing; Delete modification information removes the marks | rule | §3.2.3, §3.2.4 |
| Title block: modification index, text, date and user per sheet ({revN.index} …) | rule | §2.4 sheet header information |
| Fields listed under their sheet in the sheet tree with their = / + | rule | New Features 2021 (Designer-29233) |

## Drawing outputs (reference drawing Z-…-PIX-01-30-D, A3, 26 sheets)
| Rule | Value | Source |
|---|---|---|
| Frame on the grid (4.8 mm margin with columns 1–8 / rows A–F), 16.2 mm note strip on the left with the legal note written upwards | mm measured from the PDF | reference PDF |
| Title block 16 mm along the bottom: revision table (Index/Description/Date/Name), Subject, Origin/Repl., company box, Title (document type + sheet title), Order Nr, Drawing Nr, =HLA/+LOC, Sheet n / N Sh. | cell grid | reference PDF |
| Cover sheet: Project ref (+QR box), Project name, Consultant, Client, Subject boxes on the right; scale + projection symbol, company and client boxes, address; 12-row revision table with Index/Date/Description/Drawn/Checked/Approved | cover cells | reference PDF page 1 |
| Table of contents: Page / Description / Index modification (10 columns), 5.05 mm rows | | page 2 |
| Bill of material: "Quantity: n Nos.", rows per article and location "(qty) -A,-B", Location, Article Number, Manufacturer, Description, HLA; 10 mm rows, 24 per sheet | | pages 16–17 |
| Terminal list: one strip per sheet, 7 mm column per terminal (40 per sheet): placement /sheet.RowCol, target internal, jumpers, terminal number, potential, target external, terminal type | | pages 18–26 |
| Logos are replaced by neutral company/client name boxes | rule | no brand artwork |
