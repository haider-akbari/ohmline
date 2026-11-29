# 1. Functional Breakdown of the Reference Product (E3.series 2021 SP2, build 22.20)

This study describes how the reference electrical CAD system works, so that an
**independent** application (Ohmline) can follow the same engineering principles.
No proprietary code, data or artwork is reused; only behaviour and structure are documented.

## Evidence legend

| Mark | Meaning |
|------|---------|
| **[V-DB]** | Verified by reading the installed component/symbol/configuration databases (Access `.mdb`, opened read-only from a copy) |
| **[V-FILE]** | Verified from installed text files: project templates (`*.e3t`, record schema), automation scripts (`scripts/*.vbs`, `reports/*.vbs`), `settings.cfg` |
| **[V-CODE]** | Verified by decompiling `E3.series.exe` (Ghidra) – function address given |
| **[V-HELP]** | Verified from the installed help (`E3.series_e.chm`) |
| **[V-UI]** | Seen in the running program's window (screenshot / UI tree) |
| **[INF]** | Inferred from behaviour or standard electrical-CAD practice – *not* verified |

---

## 1.1 Overall software architecture

* **One executable, several modes.** `E3.series.exe` is a native 64-bit MFC/C++ program
  (BCGSoft UI toolkit). The same program runs **Project mode** (schematic design) and
  **Database Editor mode (DBE)** for components, symbols, models and sheet borders. [V-FILE: import table; V-HELP]
* **Licensed modules** decide which features are enabled: *E3.schematic*, *E3.cable*,
  *E3.panel*, *E3.formboard*, *E3.logic*, *E3.fluid*, *E3.view*. The window title shows the
  active module ("E³.cable"). Scripts declare a module bit-mask (`Modules: 0x00001e7f`). [V-UI, V-FILE]
* **Supporting libraries** (DLLs): object DB (`E3DBObjects`), graphics kernel (`E3_Gdk`),
  compare/search services, shared and global libraries, PDF output (`pdflib`), 3D (OpenCascade),
  gRPC/protobuf for services. [V-FILE]
* **Automation API (COM)**: every object is reachable from scripts – `Job` (project), `Sheet`,
  `Device`, `Component`, `Symbol`, `Pin`, `Connection`, `NetSegment`, `Signal`, `Cable`/`Core`,
  `Text`, `Attribute`. Reports, wire numbering and device renaming ship as VBScripts that
  use this API. [V-FILE: `scripts/tools/Classes.vbs`, `e3.tlb`]
* **Workspace (UI)**: menu `File Edit View Insert Format Tools Add-ons Window Help`; three
  toolbar rows; docked **Sheet / Panel-Placed / Panel-Not placed / Devices** tree on the left;
  sheet canvas centre; **Component / Symbol / Misc** database tree on the right with
  *Article number* and *Description* filters; **Messages / Results** output at the bottom and a
  **Preview** window bottom-right; status bar with cursor coordinates and unit. [V-UI]

### Projects, sheets, libraries, databases – the distinctions

| Concept | What it is | Where it lives |
|---|---|---|
| **Component database** | The master library of parts (part number, supplier, pins, symbol assignment, attributes) | Relational DB: Access `Components.mdb`, or SQL Server / Oracle [V-FILE: `CDatabase` class detects `OraOLEDB`, `SQLOLEDB`, `MSOLEDBSQL`] |
| **Symbol database** | Graphic symbol definitions (lines, arcs, text slots, connection nodes), sheet borders | `symbols_*.mdb` (IEC/ANSI/JIC variants) [V-DB] |
| **Configuration database** | Attribute definitions, text-type catalogue, wire colours, cross-sections, connection types, letter codes | `Configuration.mdb` [V-DB] |
| **Project** | One self-contained design. It stores *copies* of every component and symbol it uses (with name + version), so it opens without the library | `.e3s` file; text exchange format with `$D <RECORD>` / `$F <fields>` records [V-FILE: `*.e3t`] |
| **Sheet** | One drawing page inside the project, based on a sheet-border symbol (e.g. A3 with column/row grid) | `CBSHEET` record, border = `DBSYMBRD` [V-FILE] |
| **Device** | One occurrence of a component in the project, identified by item designation `=HLA+LOC-DEVDES` | `CBDEVICE` [V-FILE] |
| **Symbol instance ("cell")** | One placed graphic of a device on a sheet | `CBCELLS` [V-FILE] |

### End-to-end workflow (new project → deliverables)

1. *File → New* project from a template (`Project_IEC.e3t`) – gives settings, text-type map,
   reference formats, sheet borders. [V-FILE]
2. Insert sheets (cover sheet, schematic sheets, terminal plans) in the sheet tree. [V-UI]
3. Drag components from the database tree onto a sheet. The device receives an automatic
   designation from its *device letter code* (e.g. `Q`, `K`, `X`) plus a counter. [V-DB: `DeviceLetterCode`; INF: counter rule]
4. Place remaining symbols of the same device (slave contacts) anywhere in the project. [V-HELP]
5. Draw connections between symbol nodes; the program builds nets and signals. [V-FILE: `CBNODES`, `CBNET`]
6. Run wire numbering, device renaming and checks (scripts / built-in). [V-FILE]
7. Generate terminal plans, cable plans, BOM, connection lists (built-in sheets or Excel/Access
   via scripts). [V-FILE: `reports/`]
8. Print / export PDF, DXF, etc. [V-FILE: `pdflib.dll`; INF for menu path]

---

## 1.2 Component & symbol management

* **Component = physical part.** "Components are physically available units. A device is a
  component that is marked with an item designation." A component contains one or more
  symbols plus an optional model (panel outline/3D). [V-HELP]
* **Core identity** (`ComponentData` table): `ENTRY` (component code, unique key),
  `VERSION` + `VSTATUS` (`C` = current, older versions kept), `ArticleNumber`, `Supplier`,
  `Description`, `Class` / `Class-main` (classification tree), `DeviceLetterCode`,
  `ENTRYTYP` / `SUBTYP` (kind: device, terminal, connector, cable, block, assembly …),
  pointers `LPNTR` (logic/pin definition), `MPNTR` (model), `SPNTR`. [V-DB]
* **Logic definition is shared.** Many part numbers point to the same `LPNTR`
  (e.g. 10 Siemens 3RT1015 contactors share one pin/gate definition). Pins and gates are
  stored under the logic entry, not the part number. [V-DB]
* **Pins** (`Pin` table): `PINNAME`, `COPY` (index), `PHYSPIN`, pin equivalence fields
  (`PINEQUIV`, `LPINEQV`, `NPINEQV`) used for swapping, `FUNCT` flags. [V-DB]
* **Gates = symbol slots** (`Gate` table): each row assigns a symbol name (`CCTNAME`) to the
  component, e.g. a contactor = coil symbol + 3-pole main-contact symbol + aux NO contact
  + contact-arrangement (mirror) symbol + a `.NOCONN.` gate. [V-DB]
* **Pin mapping** (`GatePinRelation`): `(GateNumber, NodeNumber) → PinNumber`, plus
  `Representation` for alternative views (-1). This is how a symbol's connection node #k
  becomes component pin "A1". [V-DB]
* **Special gates**: `.NOCONN.` holds pins not drawn on any symbol; `.SUPPLY.` holds implicit
  supply pins. Library queries exclude them. [V-CODE: strings at `0x1428980e0`, `append_noconn_devgat` `0x1410fc2ce`]
* **Attributes**: open name/value list per component (`ComponentAttribute`) and per pin
  (`PinAttribute`), multilingual descriptions (`Description_english` …), EAN, groups. Attribute
  definitions (type, owner, default, visibility, unique) live in the configuration DB. [V-DB]
* **Cables** are components too: cores with name, colour, cross-section, shields and jacket
  (`Cable` table, parent/child via `ParentID`). [V-DB]
* **Assemblies**: a component made of sub-components (`Assembly` table). [V-DB]

### Master and slave symbols

* Defined in the Database Editor with *Master/Slave Assignment*: one symbol of a component
  is the master, and an ordered list of other symbols are its slaves. Multiple masters are
  allowed. Purpose: **cross-referencing** – the master shows where each slave is placed
  (contact mirror), each slave shows where its master is. [V-HELP]
* Stored as `SLAVEPTR` on the component gate (`DBCIRC`) and on project device gates
  (`CBDEVGAT`). [V-FILE]
* **Rule found in code**: a device gate is a master if its component gate has a slave list;
  for a device without a component, if its own gate has slaves or flag `0x1000`.
  [V-CODE: `get_master_gates` `0x141ef5180`]
* **Reference texts**: text type **16** "Reference to master" on slaves, **18** "Reference to
  slave" on masters. The n-th type-18 text on the master is matched to the n-th slave cell;
  explicit text links override position; pin-view cells are ordered last.
  [V-CODE: `get_slave_cell_by_text` `0x141efb730`; V-DB `TextInformation`]
* Master text attributes can be mirrored on slaves (e.g. PLC address on PLC card master and
  I/O slaves) through *text assignment* – editing either updates both. [V-HELP]

### Library → project relationship & propagation

* On placement the component and its symbols are **copied into the project**
  (`DBCOMP`, `DBCIRC`, `DBPINS`, `DBSYMBOL`, `DBSYMGRA`, `DBSYMTXT`, `DBSYMPIN`). [V-FILE]
* Changing the library does **not** change existing projects automatically; projects are
  updated explicitly ("update components/symbols from database"), keyed on name + version.
  [INF from copy-in design + `VERSION`/`VSTATUS`; help mentions *Update configuration data*]
* Future projects always get the current (`VSTATUS='C'`) version. [V-DB, V-FILE `ComponentFile.vbs` query]

## 1.3 Component database & data structure

* **Relational** (not proprietary files): ADO/OLE DB to Access, SQL Server or Oracle;
  identifiers quoted per dialect. [V-FILE: `CDatabase.TFN/SV`]
* Main tables (row counts in the shipped demo DB) [V-DB]:

| Table | Rows | Role |
|---|---|---|
| `ComponentData` | 7 231 | one row per component version |
| `ComponentAttribute` | 193 906 | name/value attributes per component |
| `Pin` | 45 236 | pins of logic entries |
| `Gate` | 22 414 | symbol slots of a component |
| `GatePinRelation` | 68 358 | symbol node → pin map |
| `PinAttribute` | 28 099 | per-pin attributes |
| `PhysPin` | 20 275 | physical pin data (wire range, AWG, connection type) |
| `Cable` | 1 988 | cable cores/shields |
| `Assembly` | 988 | assembly content |
| `ModelData`, `Slots`, `Outlines` | | panel/3D models |
| `COMPONENT_STATES` | 427 | switching states per symbol |

* **Symbol database** tables: `SymbolData` (name, version, class, type), `SymbolGraphic`
  (per primitive: type, line width/colour, fill, binary coordinates as little-endian doubles),
  `SymbolNodes` (connection points `LIBNX/LIBNY`, node number), `SymbolText` (text slots:
  type, position, height, justification, rotation, bound node), `SymbolDimension`
  (bounding box). [V-DB]
  * Units in symbol DB: **0.1 mm** (text height 25 ⇒ 2.5 mm; matches the default text height
    shown in the toolbar). [V-DB + V-UI]
  * Graphic type codes seen: 1 = line (x1,y1,x2,y2), 3 = rectangle, 7 = polyline/polygon,
    2 = circle-like (3 values), 8 = embedded bitmap (JFIF). [V-DB; meaning of 2 partly INF]
* **Import/export**: database merge/copy between DBs, text export of projects (`.e3t`),
  multi-user import/export scripts. [V-FILE]

## 1.4 Drawing & project management

* **Sheet tree** with folders/document types; each sheet has a name (sheet number, text type
  24), document type, higher-level assignment/location, border symbol. [V-UI, V-HELP]
* **Sheet border grid** used for references (A3 "DINA3"): columns `1..8` (first 55.2 mm, then
  50 mm), rows `F..A` (43.7/50 mm), drawing area 21..415.2 × 20.8..292.2 mm. [V-FILE: `DBSYMBRD`]
* **Reference format** (`CBREFSET`): `HLA` (text 34, shortened) + `LOC` (text 35, shortened)
  + `"/"` + sheet number (text 24) + `"."` + grid column ⇒ e.g. `/3.5`. Flags include
  *shorten*, *place*, *connection target*. [V-FILE; V-CODE strings `REFSETFLG_*`]
* **Item designation**: `=` higher-level assignment, `+` location, `-` device, `:` pin.
  [V-FILE `settings`: `SEPARATOR_ASSIGNMENT '='`, `SEPARATOR_LOCATION '+'`, `SEPARATOR_DEVDES '-'`, `SEPARATE_PIN ':'`]
* **Cross-sheet connections** use *signal reference* symbols (source/destination: star,
  unique star, direct point-to-point, auto). Same signal ⇒ same net; the symbol prints the
  target sheet/column. [V-HELP]
* **Change propagation**: all drawings are views of one object database – renaming a device
  or signal updates every symbol, reference text, report sheet instantly. [V-HELP; INF on mechanism]
* **Revision data**: sheet texts for issue, change, date of modification, modified by,
  replaces/replaced-by, approval; project compare tool. [V-DB `TextInformation`; V-FILE `E3_compare.dll`]

## 1.5 Electrical schematic engine

* **Connectivity is object-based, not graphical.** Records: `CBNODES` (connection points
  with sheet, x, y, signal, net segment), `CBLINES` (drawn line pieces with `NETID`,
  `NETSEGID`), `CBNET` (net), `CBNETSEG` (segment between two nodes, optionally carrying a
  physical wire/core `CABWIRID`), `CBSIGNAL` (signal/potential name). [V-FILE]
* **Signal vs. net vs. connection**: a *signal* is a logical potential name (may span sheets);
  a *net* is a connected graph on a sheet; a *net segment* is the edge between two nodes; a
  *connection* (API) is a pin-to-pin path. System signals are auto-named `#<number>`;
  user signals have real names (`L1`, `24V`). [V-FILE: `CheckSignalName` in `WireNumberMain.vbs`]
* **Wire numbering** (verified algorithm, `WireNumberMain.vbs`):
  * Modes: `Number`, `Sheet.Number` (`<sheet>.<n>`, restart per sheet), `Signal`
    (number = signal name), `PLC` (physical address), `Clear`.
  * Ordering key: sheet order, then pin X, then pin Y (top to bottom).
  * By default only *system* signals are numbered; `All` numbers user signals too.
  * Existing numbers are kept and skipped when generating new ones.
  * Terminals interrupt numbering unless `IgnoreTerminals` (then the same number continues
    through a terminal that has the same signal on both sides).
  * Result stored as attribute `WireNumber` on net segments; text symbols
    `WireNumber_hori/_vert` are placed at the middle of each segment ≥ 2 × alt-grid long.
* **Device naming** scripts: letter + number, letter + sheet + grid, etc. [V-FILE]
* **Checks**: repair/consistency checks, electrical checks (eCheck: current, voltage drop,
  temperature), unconnected pins, open ends. [V-CODE strings `check_shtref`, `check_cell_texts_ref_master_slave`; V-HELP]
* **Grid**: default 4 mm snap grid. [V-FILE: `GRIDSIZE '4'`]
* Interactive routing details (auto-route rules, junction placement) – **not verified**, see
  unknowns. [INF]

## 1.6 Engineering outputs

All reports are generated from the object model, never by reading drawings:

| Output | Source objects | Evidence |
|---|---|---|
| BOM / parts list | devices grouped by component (count, article no., description, supplier, price), optional per assignment/location | `PartsMain.vbs` [V-FILE] |
| Terminal plan | terminal strips → pins → destinations split **internal** (same `=`/`+` as strip) vs **external**, with cores | `TerminalsMain.vbs` [V-FILE] |
| Connection list | connections sorted by signal: from device:pin, to device:pin, wire number, type, colour, cross-section, cable | `ConnectionMain.vbs` [V-FILE] |
| Cable plan | cables → cores → both destinations, sorted by name/assignment/location | `CableMain.vbs` [V-FILE] |
| Table of contents | sheets with descriptions, dates, document type | `ContentMain.vbs` [V-FILE] |
| Graphic terminal plans | generated terminal-plan sheets with table symbols (text types 350–409) | [V-HELP] |
| Wiring/formboard, panel | from model/panel data | [V-HELP] |
| PDF/DXF | exporters | [V-FILE `pdflib.dll`; INF] |

---

## 1.7 Summary of what an independent tool must reproduce

1. A **library** of components with pins, gates (symbol slots), node→pin maps, attributes and
   supplier data, versioned.
2. A **symbol library** with graphics, connection nodes and typed text slots.
3. A **project** that copies the library parts it uses and stores devices, gates, pins,
   placed symbol instances, nodes, net segments, signals.
4. **Master/slave** cross-references computed from gate relations and sheet grid positions.
5. **Connectivity** derived from nodes/segments and signal names, independent of drawing.
6. **Numbering** (wires, devices) and **checks**.
7. **Reports** (BOM, terminal, connection, cable lists) and **exports** (PDF).
