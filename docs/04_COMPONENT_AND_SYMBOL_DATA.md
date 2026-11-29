# 4. Component and Symbol Data Structure

The reference product separates **what a part is** (component: pins, part number,
supplier) from **how it is drawn** (symbols) and links them through **gates** (symbol slots)
with a node→pin map. Ohmline keeps that separation.

## 4.1 Symbol definition (units: millimetres, Y grows downward on the sheet)

```json
{
  "name": "CONTACT_NO", "version": 1, "class": "Contacts", "kind": "Normal",
  "graphics": [
    { "Line": { "a": [0,0],  "b": [0,4]  } },
    { "Line": { "a": [-2,4], "b": [0,8]  } },
    { "Line": { "a": [0,8],  "b": [0,12] } }
  ],
  "nodes": [ { "no": 1, "x": 0, "y": 0 }, { "no": 2, "x": 0, "y": 12 } ],
  "texts": [
    { "ttype": "DeviceTag",     "x": -3, "y": 6,  "h": 2.5, "align": "Right" },
    { "ttype": "PinName",       "x": 1,  "y": 1.5,"h": 2.0, "node": 1 },
    { "ttype": "PinName",       "x": 1,  "y": 11, "h": 2.0, "node": 2 },
    { "ttype": "RefToMaster",   "x": -3, "y": 9,  "h": 2.0, "align": "Right" }
  ]
}
```

Text types (subset; numbers mirror the reference catalogue for traceability):

| Ohmline `ttype` | Ref. type | Filled with |
|---|---|---|
| `PinName` | 3 | pin name mapped to the bound node |
| `ComponentCode` | 5 | component name |
| `DeviceTag` | 12 | `-K1` (with `=HLA+LOC` when not shortened) |
| `RefToMaster` | 16 | `/sheet.column` of the master |
| `RefToSlave` | 18 | positional: n-th slave's `/sheet.column` |
| `ContactMirror` | (contact arrangement) | table of all slaves with pin pairs and references |
| `WireNumber` | 410 | number on a wire |
| `SignalName` | 7 | signal on the bound node |
| `SheetRef` | 1037 | target reference on signal-reference symbols |
| `Fixed` | 11 | literal text |

## 4.2 Component definition

```json
{
  "name": "CTR-3P-24VDC", "version": 1, "status": "Current",
  "kind": "Device",
  "part_number": "CT-0915-24D", "supplier": "Generic Switchgear",
  "description": "Contactor 3-pole 9 A AC-3, coil 24 V DC, 1 NO aux",
  "class_path": ["Switching", "Contactors"],
  "letter_code": "K",
  "attributes": { "Rated current": "9 A", "Coil voltage": "24 V DC", "Price": "18.50" },
  "pins": [
    {"no":1,"name":"A1"},{"no":2,"name":"A2"},
    {"no":3,"name":"1"},{"no":4,"name":"2"},{"no":5,"name":"3"},{"no":6,"name":"4"},
    {"no":7,"name":"5"},{"no":8,"name":"6"},{"no":9,"name":"13"},{"no":10,"name":"14"}
  ],
  "gates": [
    {"no":1,"symbol":"COIL",          "map":[[1,1],[2,2]],               "slaves":[2,3]},
    {"no":2,"symbol":"CONTACT_3P",    "map":[[1,3],[2,4],[3,5],[4,6],[5,7],[6,8]], "slaves":[]},
    {"no":3,"symbol":"CONTACT_NO",    "map":[[1,9],[2,10]],              "slaves":[]}
  ]
}
```

Rules:
* `map` entries are `[symbol_node_no, pin_no]` – the equivalent of the reference
  `GatePinRelation`.
* A gate with a non-empty `slaves` list is a **master**; listed gates are its **slaves** in
  display order. A component may have several masters.
* Pins that appear in no gate are "not-drawn" pins (the reference's `.NOCONN.` gate); they
  still appear in reports.
* `kind = Terminal`: each terminal is a device with one gate; terminal strips are grouped by
  designation (`-X1:1`, `-X1:2` …).
* `kind = SignalRef`: a symbol with one node and a `SheetRef` text; its device name is the
  signal name; all signal-references with equal names join the same net.
* Versioning: saving a changed component creates `version+1`, marks the old one `Old`.
  Projects keep using their embedded copy until the user runs *Update from library*.

## 4.3 Project-side instance data

```json
"devices": { "17": { "id":17, "name":"K1", "hla":"", "loc":"", "component":["CTR-3P-24VDC",1],
                      "attributes": {"Function":"Motor M1 on"} } },
"gates":   { "40": { "id":40, "device":17, "gate_no":1, "sheet":2, "x":208, "y":120, "rot":0 },
             "41": { "id":41, "device":17, "gate_no":2, "sheet":2, "x":96,  "y":60,  "rot":0 },
             "42": { "id":42, "device":17, "gate_no":3, "sheet":null } }
```

A gate with `sheet: null` is an *unplaced* symbol of the device (shown in the device tree,
placeable later). Cross-references are computed from placed gates only.

## 4.4 Symbol rendering mechanism

1. For each placed gate: transform symbol coordinates by rotation (0/90/180/270), mirror,
   and translation to sheet mm.
2. Draw graphics primitives with the canvas transform (mm → screen pixels via zoom/pan).
3. Resolve each text slot from the live model (designation, pin name of the bound node,
   computed cross-reference, wire number) – texts are never stored as dead strings.
4. Pin nodes are drawn as small markers when unconnected (open-end indication).

## 4.5 Library storage

* Phase 1: `library.ohmlib` JSON (symbols + components) – loaded at start, editable in the
  Component Editor, saved back with versioning.
* Phase 3: SQLite with tables mirroring §3 (`component`, `pin`, `gate`, `gate_pin`,
  `gate_slave`, `attribute`, `symbol`, `symbol_graphic`, `symbol_node`, `symbol_text`),
  indexes on part number, class, supplier; import/export to JSON/CSV for exchange.
