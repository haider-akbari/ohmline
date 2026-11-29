# 3. Entity Relationship Diagram

Two databases: the **Library** (reusable, versioned) and the **Project** (one design). The
project holds *copies* of library entities it uses (`ProjectLibrary`), keyed by `(name, version)`.

```mermaid
erDiagram
    SYMBOL_DEF ||--o{ SYMBOL_GRAPHIC : "drawn by"
    SYMBOL_DEF ||--o{ SYMBOL_NODE : "connection points"
    SYMBOL_DEF ||--o{ SYMBOL_TEXT_SLOT : "typed text slots"
    TEXT_TYPE ||--o{ SYMBOL_TEXT_SLOT : "classifies"

    COMPONENT_DEF ||--o{ PIN_DEF : "has pins"
    COMPONENT_DEF ||--o{ GATE_DEF : "has symbol slots"
    GATE_DEF }o--|| SYMBOL_DEF : "uses symbol"
    GATE_DEF ||--o{ GATE_PIN_MAP : "node -> pin"
    GATE_PIN_MAP }o--|| PIN_DEF : "maps to"
    GATE_DEF ||--o{ GATE_DEF : "master -> slaves (ordered)"
    COMPONENT_DEF ||--o{ ATTRIBUTE_VALUE : "attributes"
    PIN_DEF ||--o{ ATTRIBUTE_VALUE : "pin attributes"
    ATTRIBUTE_DEF ||--o{ ATTRIBUTE_VALUE : "defines"
    COMPONENT_DEF }o--|| CLASS_NODE : "classified in"
    COMPONENT_DEF ||--o{ CABLE_CORE_DEF : "cores (cables)"

    PROJECT ||--o{ SHEET : contains
    PROJECT ||--o{ DEVICE : contains
    PROJECT ||--o{ SIGNAL : contains
    PROJECT ||--o{ REVISION : history
    SHEET }o--|| BORDER_DEF : "format/grid"
    DEVICE }o--|| COMPONENT_DEF : "instance of (copied)"
    DEVICE ||--o{ GATE_INSTANCE : "symbols"
    DEVICE ||--o{ DEVICE_PIN : "pins"
    DEVICE_PIN }o--|| PIN_DEF : "from"
    GATE_INSTANCE }o--|| GATE_DEF : "from"
    GATE_INSTANCE }o--o| SHEET : "placed on (or unplaced)"
    SHEET ||--o{ NODE : "connection nodes"
    SHEET ||--o{ WIRE_SEGMENT : "wires"
    WIRE_SEGMENT }o--|| NODE : "from"
    WIRE_SEGMENT }o--|| NODE : "to"
    NODE }o--o| DEVICE_PIN : "pin node (derived)"
    NET ||--o{ NODE : "groups (derived)"
    NET }o--|| SIGNAL : "carries"
    WIRE_SEGMENT }o--o| CABLE_CORE : "realised by"
    DEVICE ||--o{ CABLE_CORE : "cable cores"
    SHEET ||--o{ FREE_GRAPHIC : "annotations"
```

## Entities and key attributes

### Library
| Entity | Key | Main attributes |
|---|---|---|
| `SymbolDef` | `name, version` | class, kind (normal / terminal / signal-ref / border / text-template), bbox, graphics[], nodes[], text_slots[] |
| `SymbolGraphic` | (symbol, index) | kind (line, rect, circle, arc, polyline, text), points, width, filled |
| `SymbolNode` | (symbol, node_no) | x, y (symbol units), direction |
| `SymbolTextSlot` | (symbol, index) | text_type, x, y, height, align, rotation, bound node |
| `TextType` | id | name, owner (symbol / sheet / terminal table…), max length |
| `ComponentDef` | `name, version` | status (current/old), part_number, supplier, description, class path, letter code, kind (device / terminal / connector / cable / signal-ref), attributes |
| `PinDef` | (component, pin_no) | name, function, equivalence group, attributes |
| `GateDef` | (component, gate_no) | symbol (name, version), role, `slaves: [gate_no]` (ordered) |
| `GatePinMap` | (component, gate_no, node_no) | pin_no |
| `AttributeDef` | name | owner (component / pin / device / sheet / wire), type, default, unique |

### Project
| Entity | Key | Main attributes |
|---|---|---|
| `Project` | file | name, settings (grid, numbering mode, separators, reference format), library copies |
| `Sheet` | id | number/name, title, document type, border, order, HLA, location, revision fields |
| `Device` | id | designation (`=HLA+LOC-NAME`), component ref, attributes overrides |
| `GateInstance` | id | device, gate_no, sheet (optional), x, y, rotation, mirror |
| `DevicePin` | (device, pin_no) | derived from `PinDef`; signal (derived) |
| `Node` | id | sheet, x, y (mm); pin nodes are derived from placed gates |
| `WireSegment` | id | sheet, from node, to node, wire_number, colour, cross-section, core |
| `Signal` | name | user-defined name or system `#n` |
| `Net` (derived) | id | nodes, signal, wire number |
| `Revision` | index | date, author, text |

## Index strategy
* Primary maps keyed by integer ids (`u64`), monotonically allocated → O(log n) lookups, stable
  references in files.
* Secondary indexes built on load / revision: `designation → device`, `sheet → gates`,
  `sheet → segments`, `(sheet, x, y) → node` (hash on snapped coordinates), `signal → nets`,
  `component → devices` (for BOM). These are caches, never saved.
* In the later SQLite back-end the same keys become primary keys with indexes on
  `component.part_number`, `component.class`, `device.designation`, `gate.sheet_id`.
