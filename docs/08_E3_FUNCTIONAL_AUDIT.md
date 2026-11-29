# Functional audit: can Ohmline do the job of Zuken E³?

**Historical baseline:** For current statuses and retests after the fix round, see the [gap closure audit](10_GAP_CLOSURE_AUDIT.md).

**Build audited:** Ohmline 0.1.0, `f92dc86`, 29 November 2026. **Reference:** E³.series 2021 SP2 (build 22.20), the version studied in this repository. The primary question here is **single-user schematic design**, not whether every separately licensed E³ module is present.

**Verdict:** An E³ user can recognize the workflow and perform meaningful schematic work: place a physical device, distribute its symbols across sheets, wire pins, follow a cross-reference and generate project documents. This is more than a drawing program. It is **not yet a substitute for E³ for issuing production wiring documentation**. In the supplied demo, the electrical checks report no errors or warnings, yet the connection list gives the wrong wire specification for part of the control circuit. Fixing that matters more than matching another menu or toolbar.

**Follow-up:** The subsequently supplied 2021 Quick Tour is compared [task by task here](09_E3_QUICK_TOUR.md), including the pump, cabling, panel and library exercises. This first audit records the independent baseline. The [gap log](ohmline-gap-log.md) tracks the findings by issue ID.

## What was actually verified

- **Reference evidence:** [Functional breakdown, especially §§1.2–1.6](01_FUNCTIONAL_BREAKDOWN.md), [mechanics and their sources](../MECHANICS.md), and the [prior interactive E³.cable session](e3-interactive-log.md). These are the repository author's observations, not a new run of E³. For example, that session observed a save prompt on exit and opened the reports menu, but **did not generate reports**; branching from an existing line was inconclusive. The Quick Tour and help file were not available for this initial pass; the follow-up uses the PDF, not the help file.
- **Executed:** Compiled the unchanged Rust model, engine, geometry, reports, list pages, revisions, seed and PDF renderer in a temporary Linux Cargo harness (Rust 1.85.0; Serde/JSON dependencies at the versions in `Cargo.lock`). **All 9 existing tests passed**: [8 engine/workflow tests](../src/engine.rs#L591-L832) and [1 transform test](../src/geom.rs#L53-L71). Also ran the [audit probe](../examples/schematic_audit.rs) on the built-in Demo Conveyor and isolated edits to copies of it.
- **Fixture:** 7 sheets, 21 device records including signal references, 47 wire segments, 17 potentials. The check engine returned **0 errors, 0 warnings, 4 informational findings**. On a copy, deliberately renaming `S2` to `S1` correctly raised a duplicate-designation error. Serializing, deserializing and recomputing produced the same serialized project and the same six report tables, without looking up external parts. An independent PDF reader (`pypdf`, strict mode) opened all 7 exported A3 landscape pages. This checks a round trip and file contents, not interactive save dialogs or print quality on paper.
- **Inspected, not operated:** Desktop commands were traced from UI handlers into the model. The full desktop build could not be tested here: `cargo test --locked --offline` stopped at an uncached `image` dependency; there was no graphical session. Neither existing screenshots nor a roadmap entry were counted as passing a workflow. Large-project performance and exact behavior against a live E³ installation remain unverified.

## Workflow comparison

**Demonstrated** means a narrow operation ran on a fixture, not equivalence to the entire E³ feature. **Partial** means there is a real implementation with a material limitation; **absent** means no corresponding workflow was found in this build.

| E³-style task | What Ohmline delivers | Limit of the match |
|---|---|---|
| Find a sheet, device or pin | **Partial; UI traced.** Sheet, device and signal trees, library browser, preview, Messages/Results, device → symbol → pin inspection and familiar drafting keys. These correspond to observations 2–8 and 17–27 in the [E³ UI log](e3-interactive-log.md). [Trees](../src/trees.rs#L736-L794) · [device properties](../src/devprops.rs#L56-L69) | Familiar navigation is a strength. Five device-property tabs are wired up, not the full component/model/connector dialogs of the logged E³.cable configuration. Desktop interaction speed and usability were not measured. |
| Start a job, organize and reopen sheets | **Partial.** Embedded component/symbol copies in `.ohm` JSON; cover, schematic and report sheets; `=` assignment / `+` location trees and fields. Demo round trip demonstrated. [Project model](../src/model.rs#L656-L730) · [file commands](../src/app.rs#L427-L476) | New constructs a fixed starting project, not a selectable template library. No native `.e3s` project or `.e3t` template exchange. Unsaved changes are at risk (finding 3). |
| Place a multi-symbol device and find its other contacts | **Demonstrated.** The demo K1 coil at `/2.D2` resolves to three slave locations (`/1.C3`, `/2.B2`, `/2.B4`); all three resolve back to the same coil. Those four placed symbols count **once** in the BOM (`1 × OL-CT09-24D`). Pin mappings and the contact mirror are data-driven. [References](../src/engine.rs#L306-L405) · [rendering](../src/render.rs#L594-L689) | Placement, jump and highlight UI paths exist. Ordered gate slots are not general alternative device views, PLC address mirroring or connector-pin assignment. The actual row/column reference format should be checked against the user's template. |
| Draw, move and reuse a wired circuit | **Partial.** Grid snap, elbows/free-angle lines, T-junction splitting, insertion into a wire, dragging a connected device or segment while retaining connectivity. Move/drag/insertion have executable tests. [Wire model](../src/model.rs#L1053-L1121) · [input](../src/input.rs#L763-L821) | Area autoconnect pairs aligned free pins; it is not obstacle-aware routing. Copy collects **gates**, not a wired subcircuit with its lines and texts. Blocks, bus/curve/multi-connection, dimensions and levels are not full tools here. [Clipboard](../src/input.rs#L438-L470) · [autoconnect](../src/model.rs#L1282-L1335) · [commands](../src/menus.rs#L239-L294) |
| Name signals, number wires/devices and verify the design | **Partial.** Same-name signal references join across sheets. Number, Sheet.Number, Signal and Clear; terminal interruption and a start value. Checks include duplicate designations, open ends, unconnected pins, conflicting signal names and missing placements. [Engine](../src/engine.rs#L174-L205) · [numbering/checks](../src/engine.rs#L407-L587) | No PLC numbering mode. “Unconnect Keep Signals” and “Unconnect Delete Signals” call the same handler. Verify is a connectivity/consistency check, not current, voltage-drop or conductor-sizing analysis. Tags can skip on first placement (finding 5). [Edit commands](../src/menus.rs#L123-L143) |
| Create a company part and update a project | **Partial.** 15 seed component definitions, 14 symbols. Editor for parts, attributes, pin names, existing symbols, node-to-pin maps, ordered slaves and new component versions. Project update is explicit. [Editor](../src/editor.rs#L139-L265) · [update](../src/app.rs#L519-L555) | No graphical authoring of a new symbol with its connection nodes/text slots, supplier import or shared relational catalog. Update checks for old gate **numbers**; it does not preview changed pin maps or node positions before replacing definitions. A part revision needs electrical review, not just a matching slot count. |
| Produce a BOM, terminal plan and connection list | **Partial.** Model-based quantities, designations, device list, contents, terminal and connection tables; paginated report sheets. Values follow the design; **Update All Report Sheets** adjusts the page set. [Tables](../src/reports.rs#L40-L215) · [pages](../src/listpages.rs#L15-L73) · [update command](../src/framedit.rs#L174-L206) | Simple lists are useful. From/to conductor identity and terminal destination sides are **not reliable** in the cases below. The printed “jumpers” and “cable” headings do not represent modeled bridges or cores. |
| Deliver drawings and control revisions | **Partial.** Editable plot frame/title block, vector PDF, CSV, project/modification releases, object comparison, change marks and sheet history. PDF generation and a modification-release test ran. [Exporter](../src/render.rs#L826-L870) · [release](../src/revision.rs#L248-L320) | Print calls PDF export; “Excel” writes CSV, not a native workbook. DXF/DWG import/export is disabled. Revision history can misstate what changed; PDF can change engineering units (findings 4 and 6). [File menu](../src/menus.rs#L63-L84) |

**Beyond schematic drafting:** Cable/core assignment, connector mating and cable schedules are **absent**: the [component kinds](../src/model.rs#L122-L147) and [project records](../src/model.rs#L624-L687) do not model these objects; Insert Cable and the Cables report are disabled. **Panel** tabs are inventories: [`panel_tree`](../src/trees.rs#L794-L816) explicitly treats every device as not placed in a cabinet. There is no cabinet layout, rail/duct routing or harness formboard. No user scripting API, multi-user locking or shared project editing was found. These are separate decisions about scope, not reasons to reject a *schematic-only* pilot. Conversely, a customer who needs a cable schedule or cabinet drawing cannot finish that job here.

## Findings that affect real jobs

### 1. Wrong conductor data in the connection list — reproduced

On the unmodified demo, `24V` has **BK 1.5 mm² on sheet 1** and **BU 0.75 mm² on sheet 2**. All three `24V` report rows say **sheet 1, BK 1.5**, including `-S1:11 → -Q1:13` between two control-sheet pins. [Signal references merge both graphs](../src/engine.rs#L188-L205); the [report](../src/reports.rs#L124-L171) pairs consecutive position-ordered pins and takes every row's material and sheet from the first segment. Electrical commonality is not a physical wiring order. **Do not use this list as wire-by-wire assembly instructions.**

**Pass when:** The logical potential highlights across sheets, but each physical connection retains its own endpoints and attributes. On a mixed-material, branched fixture, the list matches a hand-checked wiring schedule before and after moving symbols.

### 2. Terminal plan puts an internal destination in the external column — reproduced

In a demo copy, set **only `-X1:1`'s location to `FIELD`**, the motor's location. In both the table used for CSV and the data used to draw the terminal sheet, internal is empty and external contains `-K1:2, +FIELD-M1:U1`. Under the [documented same-assignment/location rule](01_FUNCTIONAL_BREAKDOWN.md#16-engineering-outputs) the motor destination is internal and K1 is external. This is a mixed-location case, not the ambiguous all-in-one-location fallback. Both [CSV](../src/reports.rs#L190-L213) and [terminal page](../src/listpages.rs#L95-L117) also depend on node side.

**Pass when:** Internal/external follows the agreed location rule in both outputs after swapping the destinations and rotating the symbol.

### 3. Unsaved work can be lost on open or exit — source traced

The UI shows `*`, but successful Open replaces the project and clears undo; File → Exit requests window close directly. New/Close start a new project. No Save / Discard / Cancel guard found. Save writes directly to the destination. Compare the observed E³ exit prompt in [session item 16](e3-interactive-log.md). [Open/save/new](../src/app.rs#L427-L476) · [Close/Exit](../src/menus.rs#L46-L90)

**Pass when:** With unsaved work, Cancel must preserve it on Open, New, Close and window exit. A failed or interrupted save must leave the previous good file recoverable. Test on copies.

### 4. A release can omit or backdate sheet changes — reproduced

Delete only the demo's `+DESK` field after release 1.0: free comparison finds **0 changes**. Separately, a sheet added after 1.0 shows **1.0** in its history. The comparator walks current fields but not deleted fields; a project release [applies to every sheet ID](../src/revision.rs#L77-L83), not just the sheets in that release. [Field comparison](../src/revision.rs#L225-L245)

**Pass when:** Field removal must appear on the affected sheet's modification list. A new sheet must not claim an issue predating its creation. Test title block, contents and change list together.

### 5. First placement skips designations — reproduced at model level

On a new unassigned sheet, the normal Component-tree allocation sequence produces **`-K2`, `-X1:2`, `-X1:4`** for the first contactor and first two feed-through terminals. [`create_device`](../src/model.rs#L989-L1023) allocates a provisional tag; [`init_area`](../src/model.rs#L768-L787) counts that same device again in the empty `=`/`+` area. This is the [canvas placement path](../src/input.rs#L810-L823), not the separate “insert next terminal” operation covered by a unit test.

**Pass when:** The empty area yields `-K1`, `-X1:1`, `-X1:2`. Repeat in another location; adding or pasting into a populated area must not collide or skip because of the provisional object.

### 6. Printed units differ from project data — reproduced

Demo BOM page 5 contains **`Feed-through terminal 2.5 mm?, grey`**; the `.ohm` component description contains `mm²`. [`pdf_escape`](../src/render.rs#L707-L720) replaces most non-ASCII characters with `?`. A valid seven-page PDF is not sufficient proof of drawing fidelity.

**Pass when:** In the rendered and text-extracted PDF, `mm²`, `Ω`, accented names and the project's required scripts must survive. Compare with the on-screen sheet and source text.

## What to do next

1. **Before issuing a drawing package:** fix findings 1–3 first; include 4 and 6 for released drawings. Make a small, manually checked two-sheet fixture with a coil/contact, T-branch, cross-sheet potential, two wire sizes and a terminal between locations. Compare normalized endpoints, materials, sheet references, BOM quantities, terminal sides and PDF labels before/after a move, renumber, save/reopen and revision. A visually similar sheet or a clean Verify is not a pass.
2. **Replay the highest-risk Quick Tour edits on a workstation.** The [page-cited follow-up](09_E3_QUICK_TOUR.md) now covers the documented steps and headless equivalents. The actual pump exercise starts from `Cooling water pump.e3s` (printed p. 23), **not a blank project**. For exact parity, compare the completed reference project and its issued lists with a native Ohmline equivalent under matching settings. Start with part substitution, copying a wired area, delete/reconnect and two-way terminal edits.
3. **Then expand by customer need.** For schematic users, prioritize graphical symbol creation, pin-safe library updates and copying a *wired* circuit. Run a clean workstation build and benchmark open/edit/check/export on representative project sizes: edits can [clone a project](../src/app.rs#L376-L382) and checks [scan wires for each node](../src/engine.rs#L527-L540). The [roadmap](07_ROADMAP.md) is not proof of scale or completeness; some later-phase items (report sheets, revision comparison, segment dragging) already have implementations. Add cables/panel/automation only if the target jobs require those outputs.

### Repeating the Ohmline checks

On a workstation able to build the repository's native dependencies:

```sh
cargo test --locked --bin ohmline
cargo run --locked --example schematic_audit
# Optional: write the original demo outputs and the follow-up fixture PDFs into a NEW directory.
cargo run --locked --example schematic_audit -- target/audit-output
```

The probe uses the actual core sources, the seeded project and small native fixtures; no E³ installation, customer project or file conversion is involved. By default it prints observations, not a conformance score. For a Windows **GNU** build, check the [target-specific dlltool setting](../.cargo/config.toml#L4-L5): it points to an absolute path on the original developer's machine. For interactive trials use **C** to draw a connection; **W** toggles snap move mode.
