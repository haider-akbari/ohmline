# 2. Proposed System Architecture – Ohmline

Ohmline is an original, standalone electrical schematic tool written in Rust (eframe/egui).
It follows the *engineering principles* documented in `01_FUNCTIONAL_BREAKDOWN.md`, but all
code, data formats, symbols and names are its own.

## 2.1 Principles

| Principle | How the architecture satisfies it |
|---|---|
| Data first | Every engineering fact (component, pin, symbol slot, device, wire) is a typed record with a stable id. Graphics are *views* of records. |
| Electrical intelligence independent of graphics | Connectivity is computed from **connection nodes** and **wire segments** (topology), plus signal names; moving lines never changes the netlist unless endpoints change nodes. |
| Library copy-in | A project embeds the exact version of every component/symbol it uses (like the reference product), so projects are portable and library changes are explicit updates. |
| Derived data is recomputed, not stored | Nets, cross-references, wire numbers on unnumbered segments, report tables are derived by engines from the model and cached. |
| Modularity | Engines (connectivity, numbering, xref, checks, reports, export) are pure functions over the model; the UI only issues commands. |
| Scale | Id-indexed maps (`BTreeMap<Id, T>`), per-sheet spatial index, union-find connectivity O(n α(n)), incremental recompute triggered by a revision counter. Target: 500 sheets / 20 000 devices. |

## 2.2 Layered view

```
┌──────────────────────────────────────────────────────────────────────┐
│ UI shell (egui)                                                       │
│  menus · toolbars · sheet tree · canvas · database tree · messages ·  │
│  preview · property inspector · component/symbol editor · reports     │
├──────────────────────────────────────────────────────────────────────┤
│ Command layer  (place, move, rotate, connect, delete, rename, …)      │
│  – every edit is a command → undo/redo stack → model revision++       │
├──────────────────────────────────────────────────────────────────────┤
│ Engines (pure, recomputed on revision change)                         │
│  connectivity │ xref (master/slave, signal refs) │ numbering │ checks  │
│  reports (BOM, wire list, terminal plan, cable list) │ export (PDF/SVG/CSV) │
├──────────────────────────────────────────────────────────────────────┤
│ Domain model                                                          │
│  Library: SymbolDef · ComponentDef · GateDef · PinDef · Attributes    │
│  Project: Sheet · Device · Gate(instance) · Wire · Node · Signal ·    │
│           Cable/Core · Revision · Settings · embedded library copies  │
├──────────────────────────────────────────────────────────────────────┤
│ Persistence                                                           │
│  project file (*.ohm, JSON, versioned schema)                         │
│  library file (*.ohmlib, JSON)  → later: SQLite back-end (same model) │
└──────────────────────────────────────────────────────────────────────┘
```

## 2.3 Key runtime flows

**Place a component**
1. User drags component `C` from the database tree onto sheet `S`.
2. Command `PlaceComponent` copies `C` and its symbols into the project library (if that
   version is not there yet), creates `Device` with designation = letter code + next free
   number, creates one `GateInstance` per gate, and places the **first unplaced gate**
   (normally the master) at the snapped cursor position.
3. Revision increments → connectivity, xref, numbering, checks re-run → canvas redraws.

**Place a slave**
Device context menu → "Place next symbol": next unplaced gate of the device is attached to
the cursor. Cross-references on master and slave update immediately.

**Draw a wire**
Click node A, click intermediate bends, click node B (or another wire → creates a junction
node). Each straight piece is a `WireSegment` between two `Node`s. Connectivity engine
unions pin nodes, wire nodes and same-named signal references into nets.

**Run wire numbering**
Engine orders numbered nets by (sheet order, x, y) of their first pin, keeps existing
numbers, fills the rest per mode (Number / Sheet.Number / Signal), writes them as
`wire_number` on segments (stored, because numbers are engineering data that must be
stable once assigned).

## 2.4 Technology choices

| Concern | Choice | Reason |
|---|---|---|
| Language | Rust | memory safety, speed for large netlists, single exe |
| UI | eframe/egui (immediate mode, glow) | fast to iterate, custom canvas drawing, no external runtime |
| Storage | JSON via serde (phase 1) → SQLite (phase 3) | human-diffable, versionable; same structs map to tables |
| PDF | built-in minimal PDF writer (vector lines + Helvetica text) | no native dependencies, exact control of output |
| Reports | in-app tables + CSV export | Excel/LibreOffice compatible |

## 2.5 Extension points

* New object kinds (PLC cards, cables with cores, harness) = new record types + engines.
* New report = function `fn(&Project) -> Table`.
* New export = trait `Exporter { fn export(&Project, &Settings) }`.
* Scripting (phase 4): expose command layer via an embedded interpreter (e.g. Rhai).
