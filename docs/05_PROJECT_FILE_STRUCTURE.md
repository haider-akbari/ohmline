# 5. Project and Drawing File Structure

## 5.1 Reference product (verified)

The reference stores a project as one file (`.e3s`) whose text form (`.e3t`) is a sequence of
record blocks `$D <NAME>` with a field list `$F V<ver>,<fields>` and one line per record.
Verified record families (from `Project_IEC.e3t`):

| Group | Records |
|---|---|
| Header/config | `CBHEAD`, `CBFONT`, `CBLEVEL`, `ATTNAM` (attribute definitions), `DBCONFIG`, `CBREFSET` (reference formats), `TXTTRANS` |
| Embedded library | `DBCOMP`, `DBCIRC` (gates, with `SLAVEPTR`), `DBPINS`, `DBSYMBOL`, `DBSYMGRA`, `DBSYMTXT`, `DBSYMPIN`, `DBSYMBRD` (borders + grid), `DBCABTYP`, `DBWIRTYP` |
| Project objects | `CBJOB`, `CBSIGNAL`, `CBSHEET`, `CBCELLS` (placed symbols), `CBNODES`, `CBTEXT`, `CBLINES`, `CBNET`, `CBNETSEG`, `CBGRAPHS`, `CBDEVICE`, `CBDEVGAT`, `CBDEVPIN`, `CBCABLE`, `CBCABWIR`, `CBBLOCK`, `CBCONN`… |
| Variants, structure, trees | `CBVARIAN`, `CBSTRUCT`, `CBTREE`, `ATTVAL` (attribute values), `GIDS` |

Conclusion: **a project is a self-contained object database** including copies of library data.

## 5.2 Ohmline project file (`*.ohm`, JSON, UTF-8)

```text
{
  "format": "ohmline-project", "schema": 1,
  "name": "Conveyor 3",
  "settings": {
    "grid_mm": 4.0,
    "wire_numbering": "Number" | "SheetNumber" | "Signal",
    "number_start": 1,
    "terminals_interrupt_numbering": true,
    "separators": { "hla": "=", "loc": "+", "dev": "-", "pin": ":" }
  },
  "library":  { "symbols": [...], "components": [...] },   // embedded copies (name+version)
  "sheets":   [ { "id", "name", "title", "doc_type", "order", "border", "hla", "loc",
                  "revision": {"issue","date","by","change"} } ],
  "devices":  { "<id>": { "id","name","hla","loc","component":[name,ver],"attributes":{} } },
  "gates":    { "<id>": { "id","device","gate_no","sheet","x","y","rot" } },
  "nodes":    { "<id>": { "id","sheet","x","y" } },            // wire end / junction nodes
  "wires":    { "<id>": { "id","sheet","a","b","number","color","section" } },
  "texts":    { "<id>": { "id","sheet","x","y","h","text" } },  // free annotations
  "revisions":[ { "index","date","author","text" } ],
  "next_id": 1234
}
```

* Pin nodes are **not stored** – they are derived from placed gates, so moving a symbol moves
  its pins and any wire whose endpoint node coincides with the pin stays connected (the node
  follows the pin; see connectivity rules in `MECHANICS.md`).
* Derived data (nets, signals of unnamed nets, cross-references) is rebuilt on load.
* Wire numbers are stored (they are released engineering data).

## 5.3 Folder layout

```text
MyProject/
  MyProject.ohm            project database (single file, diff-friendly JSON)
  exports/
    MyProject.pdf          all sheets, vector
    BOM.csv  Wires.csv  Terminals.csv  Devices.csv
library/
  library.ohmlib           shared component & symbol library (versioned)
templates/
  IEC_A3.ohmt              project template = project file without devices
```

## 5.4 Drawing / page numbering

* Sheets have an `order` (position in tree) and a `name` (the sheet number printed in the
  title block and used in references). Default names are `1, 2, 3…`; renumbering is a command.
* Reference string: `[=HLA][+LOC]/<sheet>.<column>`; HLA/LOC omitted when equal to the
  current sheet's (shortening).
* Column = border grid column (A3: 8 columns, 1..8) containing the symbol origin; row letters
  (A..F) are available for formats that need `sheet.column.row`.
