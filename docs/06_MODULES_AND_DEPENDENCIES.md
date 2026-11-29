# 6. Development Modules and Dependencies

```mermaid
graph TD
    M[model: ids, library, project types] --> P[persistence: JSON project/library]
    M --> G[geometry: transforms, grid, border]
    G --> C[connectivity engine]
    M --> C
    C --> X[xref engine: master/slave, signal refs]
    G --> X
    C --> N[numbering: wires, devices]
    C --> K[checks / DRC]
    X --> K
    C --> R[reports: BOM, wires, terminals, devices]
    N --> R
    G --> E[export: PDF, SVG, CSV]
    X --> E
    R --> E
    M --> CMD[command layer + undo]
    CMD --> UI[UI shell]
    C & X & N & K & R & E --> UI
    M --> ED[component & symbol editor]
    ED --> UI
    LIB[seed library] --> M
```

| # | Module | Responsibility | Depends on | Status in this build |
|---|---|---|---|---|
| 1 | `model` | Library (`SymbolDef`, `ComponentDef`, `GateDef`, `PinDef`) and project types (`Sheet`, `Device`, `GateInst`, `Node`, `Wire`), id allocation | – | done |
| 2 | `library` (seed) | Built-in original IEC-style symbols and generic parts (contactor, breaker, motor, terminals, push buttons, lamps, signal references, PSU) | model | done |
| 3 | `geometry` | mm↔screen transforms, rotation, snap grid 4 mm, A3 border grid (8 columns × 6 rows) | model | done |
| 4 | `persistence` | Save/load `.ohm` project and `.ohmlib` library (serde JSON), schema version | model | done |
| 5 | `connectivity` | Union-find over pin nodes, wire nodes, T-junctions, signal references → nets, signal names, open-end detection | model, geometry | done |
| 6 | `xref` | Master/slave reference texts, contact mirror, signal-reference targets, reference format `/sheet.column` | connectivity, geometry | done |
| 7 | `numbering` | Wire numbering (Number, Sheet.Number, Signal; keep existing; terminal break), device auto-designation | connectivity | done |
| 8 | `checks` | Unconnected pins, open wire ends, duplicate designations, unplaced gates, single-pin nets, slave without master | connectivity, xref | done |
| 9 | `reports` | BOM, device list, wire/connection list, terminal plan (int/ext), sheet index; CSV | connectivity, numbering | done |
| 10 | `export` | Multi-page vector PDF (own writer), CSV | geometry, xref, reports | done |
| 11 | `commands` | Place, move, rotate, delete, connect, rename, undo/redo snapshots | model | done (snapshot undo) |
| 12 | `ui` | E3-like workspace: menus, 3 toolbar rows, sheet/device tree, canvas, component/symbol database tree with filters, messages/results, preview, properties | all | done |
| 13 | `editor` | Component editor: identity, attributes, pins, gates with symbol + node→pin map, master/slave lists, save as new version | model, library | done (form-based) |
| 14 | Symbol graphic editor | Draw lines/rects/circles/nodes/text slots for new symbols | geometry | phase 2 |
| 15 | Cables & cores | Cable devices, core assignment to wires, cable plan | connectivity | phase 2 |
| 16 | SQLite library back-end | Shared multi-user component DB with indexes | model | phase 3 |
| 17 | Panel layout / 3D, harness | Physical design | model | phase 4 |
| 18 | Scripting API | Expose commands to scripts | commands | phase 4 |
