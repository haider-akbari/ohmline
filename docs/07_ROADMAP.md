# 7. Phased Development Roadmap

## Phase 1 – Foundation (this delivery)
**Goal:** a working single-user schematic editor with real electrical intelligence.
* Project with sheets (A3 border with column/row grid), sheet tree, device tree.
* Component library with pins, gates, node→pin maps, master/slave lists; component editor.
* Place components and remaining slave symbols; move, rotate, delete; snap to 4 mm grid.
* Wires with bends and T-junctions; live connectivity; signal names; signal references
  across sheets.
* Master/slave cross-references (`/sheet.column`), contact mirror under coils.
* Automatic wire numbering (3 modes), device auto-designation.
* Design checks in the Results window.
* Reports: BOM, devices, wires/connections, terminal plan; CSV export; multi-page PDF.
* Save/open projects (JSON) and library.

**Main technical challenges:** stable connectivity when symbols move (pin nodes derived
from gate positions; wire endpoints snapped to pins), positional master/slave matching,
readable PDF output without external libraries.

## Phase 2 – Professional drafting (8–12 weeks)
* Graphical symbol editor (draw primitives, place nodes and typed text slots).
* Orthogonal auto-routing with obstacle avoidance; drag wires keeping orthogonality.
* Multi-select, copy/paste across sheets with device renaming, macros/templates of circuits.
* Cables and cores, cable plan; wire attributes (colour, cross-section) from a wire-type table.
* Generated terminal-plan sheets and BOM sheets inside the project.
* Revision index per sheet, revision clouds, compare two project versions.
* DXF and SVG export, print preview.

## Phase 3 – Data management (8–10 weeks)
* SQLite (later PostgreSQL) component DB, import from CSV/Excel supplier data, versioning
  with approval states, *update project from library* with diff preview.
* Project templates, structure templates (IEC 81346 `=`/`+` hierarchy), document types.
* Large-project performance: spatial index per sheet, incremental connectivity per sheet,
  lazy rendering; target 500 sheets / 20 000 devices.

## Phase 4 – Advanced engineering
* PLC I/O cards with master/slave address mirroring, PLC assignment import/export.
* Electrical checks (voltage drop, current, cross-section rules).
* Panel layout with DIN rails/ducts, 2D/3D, harness/formboard.
* Scripting API and add-ons, multi-user project locking.

## Risks and mitigations
| Risk | Mitigation |
|---|---|
| Scope of the reference product is very large | strict module boundaries, phase gates, engineering-first features |
| Library data volume | seed with generic parts; importer for supplier CSV in phase 3 |
| Connectivity regressions | engines are pure functions → unit-testable with small fixture projects |
| IP | own symbols, own names, own file formats; behaviour inspired only |

## Wishlist (not scheduled)

| Item | Note |
|---|---|
| Embedded documents on sheets (gap G47) | Images, DXF drawings and printing the sheet set already work. Wanted: attach any file (PDF, Word, Excel) to a sheet as an icon or preview that opens in its own program. Desktop can do this on every OS; live in-place OLE editing would be Windows-only. The web build can store the file in the project and offer it as a download. |
| E³ project import (gap G36) | Partial: File ▸ Import reads `.e3s` (E³ 2021) into a new project; remaining differences are listed in the gap log. |
| Electrical checks | Data and checks like E³'s `ECHECK_*` attributes: nominal and maximum current and voltage, voltage drop along a wire run, cross-section against load, resistance, power, temperature. The built-in attribute definitions already hold Rated/Max current and voltage, Power, Resistance and Max temperature; the checks that read them are not written. |
| Report row templates | User-designed row symbols for report tables (E³'s `APK_LV_BOM_ROW`), instead of the fixed row layout. |
