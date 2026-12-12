# Signal names, wire numbers, and schematic labels — audit

**Date:** 2026-12-11 UTC
**Branch:** `arena/85855458-ohmline`
**Scope:** automatic signal-reference naming, derived potential names, physical-conductor inference, wire-number generation and editing, schematic label placement, and the connection/panel wire-list outputs.

## Status

| Finding | Status |
|---|---|
| N1 | **Fixed.** Every conductor gets a number of its own, unique in the whole project; the signal name is never used as a wire number (the "Signal name" scheme and "Number user signals too" are gone — show signals with *Wires show*). Pin-based numbers use the full designation when the short one is taken in another area. Verify reports a repeated number as an error, Wire Properties refuses one, and *Number Wires* keeps it on the first wire and renumbers the others. |
| N2 | **Fixed.** Each connection's wiring order is *proposed* from the drawing until the designer confirms or changes it in Wire Properties (▲/▼, Confirm order, Use proposed order). Verify lists how many connections of three or more pins are still proposed; the panel builder list has an *Order* column (confirmed / proposed). |
| N3 | **Fixed.** New automatic signal names also avoid names in switched-off options. |
| N4 | **Fixed.** A reference follows the wire ending at it, or drawn on the segment touching it, not the first number of the connection. |
| N5 | **Fixed.** Each conductor's label is tried at several points of each of its segments and placed where it clears symbols, their texts, free texts, other wires and other labels; a test checks the samples have no overlaps. With unique numbers, only a repeated *signal name* is drawn once per connection. |
| N6 | **Fixed.** Colour and cross-section are taken over the whole conductor; where they differ the lists show "mixed: BK / BU" and Verify warns. The panel layout's wire table shows the wire number. The samples' supply leads are now one control wire end to end. |

## Verdict

**The current implementation does not guarantee unique, manufacturer-ready wire numbers.** Some modes intentionally reuse the signal name for several physical conductors; manually entered duplicates are accepted and preserved; pin-derived modes are unique only within an area; and panel endpoints are inferred from schematic connectivity rather than always being an explicitly authored point-to-point wiring plan. The renderer places labels using a heuristic but does not check text collisions or prove every physical conductor has a visible, unambiguous label.

The main distinction to preserve is:

- A **signal name** identifies a logical potential. Repeating `24V` on several wires that share that potential is normal.
- A **wire number** identifies one physical conductor for assembly. Under the requested rule, every conductor in the manufacturer's scope needs its own unique number. A signal name should not silently substitute for that identifier.

## Audit method and limits

Source-traced `engine::compute`, `build_conductors`, `number_wires`, signal-reference synchronization, wire properties, schematic rendering, and the connection/panel lists. Reviewed the relevant existing unit tests. `cargo` and `rustc` are not installed in this environment, so Rust tests/builds and live canvas/PDF visual checks could not be run. This report is therefore a code-path audit, not a production sign-off or a replay against a panel manufacturer's wiring standard.

## Findings

### N1 — Number generation does not enforce unique physical wire numbers (**P1 — release blocker for a strict unique-ID requirement**)

`number_wires` preserves existing conductor numbers and assigns numbers only to unnumbered conductors ([`engine.rs`](../src/engine.rs#L830-L923)). Its signal branch assigns `pot.signal` directly as the conductor number when the numbering mode is `Signal`, or when the potential has a user name and **Number user signals too** is off ([`engine.rs`](../src/engine.rs#L858-L863)). Consequently, multiple physical conductors on one named potential receive the same “Wire no.” in the default configuration; `Signal` mode also repeats the potential's name for every conductor on that potential.

`Device pin` and `From/to pins` use suffixes to avoid collisions **within the sheet's `=HLA + location` area**, not across the entire project ([`engine.rs`](../src/engine.rs#L840-L847), [`engine.rs`](../src/engine.rs#L871-L894)). Thus identical relative pin labels in different areas can still produce identical wire-number strings.

Existing values are deliberately kept, but the automatic-numbering path does not reject or repair duplicate stored values. The wire-properties editor calls `set_conductor_number`, which accepts any non-empty string without checking whether another conductor already uses it ([`dialogs.rs`](../src/dialogs.rs#L285-L330), [`engine.rs`](../src/engine.rs#L944-L951)). I found no duplicate-wire-number check in `run_checks`. A project can therefore contain duplicate numbers after manual edits or import and still proceed to its reports.

**Impact:** the current “Wire no.” column and schematic labels cannot be treated as a unique conductor identifier across all modes. Serial numbering is unique for newly numbered, unnamed conductors when no conflicting pre-existing values exist, but that does not establish the project-wide invariant.

### N2 — The generated point-to-point conductors are a heuristic, not always the designer's physical wiring plan (**P1 — verify before issuing panel instructions**)

The electrical model stores wire segments and nodes. `build_conductors` turns connected pin sets into physical-wire records by sorting device pins by location and drawing order, then making consecutive pins a pin-to-pin chain ([`engine.rs`](../src/engine.rs#L134-L146), [`engine.rs`](../src/engine.rs#L229-L253), [`engine.rs`](../src/engine.rs#L288-L306)). When a direct path between consecutive pins cannot be found on one sheet, it connects each side to a signal reference. For a branched net or a potential spanning pages, that ordering and the breadth-first path are an inferred wiring sequence; the drawing does not necessarily specify that the installer should wire those exact endpoints in that exact chain.

This distinction matters for the panel-builder report: it emits a row for each inferred `Conductor` and its selected `From`/`To` pins ([`reports.rs`](../src/reports.rs#L142-L159), [`reports.rs`](../src/reports.rs#L162-L215)). The separate panel route is computed between **device placement centres**, not electrical pin locations ([`wiring.rs`](../src/wiring.rs#L423-L448)). Also, the panel list intentionally excludes conductors that leave the device location; those require the cable/terminal documentation path, rather than being a complete project-wide wiring list ([`reports.rs`](../src/reports.rs#L177-L183)).

**Impact:** a unique label on an inferred conductor would not, by itself, prove the endpoint pair or route matches the panel manufacturer's intended build. Schematic connectivity tells us that pins share a potential; it does not always encode the physical splice, terminal, or daisy-chain arrangement.

### N3 — Generated signal names can collide with names hidden in inactive options (**P1 — possible accidental cross-connection**)

`fresh_signal_name` searches names in `Project.devices` only and returns the first unused `S1`, `S2`, … ([`engine.rs`](../src/engine.rs#L679-L683)). When an option is disabled, its devices are moved out of that map into `ProjectOption.parked.devices` ([`model.rs`](../src/model.rs#L2956-L3033)); parked signal-reference names are therefore not reserved by the generator.

When a parked option is reactivated, signal references with the same name are intentionally joined into one potential ([`engine.rs`](../src/engine.rs#L394-L409)). A new automatic reference created while an option containing the same name is off can therefore reuse that name; turning the option back on can merge what were separate nets, with no conflict warning because the names now match.

Generated `#n` potential names are a separate mechanism: they are derived during recomputation, not stable physical-wire identifiers ([`engine.rs`](../src/engine.rs#L411-L469)). With **Signal name = wire number** enabled, an unnamed potential takes the number of its first conductor ([`engine.rs`](../src/engine.rs#L494-L504)); duplicate conductor numbers can then also create duplicate derived signal labels. The source does not validate those derived labels for uniqueness across distinct potentials.

### N4 — Signal references can inherit one conductor number where the net has several (**P2 — ambiguous auto-name source**)

An automatically following TO reference looks for a non-empty conductor number connected to its signal. When it is not itself an endpoint in `conductors_of_pin`, the fallback walks the wire net's conductors and takes the first non-empty number ([`engine.rs`](../src/engine.rs#L740-L761)). A branched net can have several physical conductor numbers, so “first” is an implementation order, not a uniquely specified signal identity. Renumbering or changing the inferred chain can consequently change the signal-reference name.

### N5 — Wire-label placement is deterministic but does not prove labels are unambiguous (**P2 — drawing review needed**)

`wire_labels` chooses a candidate segment for each conductor, preferring long/vertical segments and penalizing segments shared by multiple conductors ([`render.rs`](../src/render.rs#L898-L937)). The `2 × grid` length rule is only a score penalty, not a hard minimum; there is no text-bounds or collision test against other labels, symbol text, pins, or graphics. Labels on the same selected segment are evenly spaced, while the renderer uses fixed offsets ([`render.rs`](../src/render.rs#L969-L989)).

The renderer also suppresses identical text on the same wire net ([`render.rs`](../src/render.rs#L913-L916)). That is reasonable for a repeated **signal name**, but if a duplicate is being used as a physical wire number, it can hide labels for additional conductors and make the drawing look as if one label covers the whole net.

**Impact:** source review confirms a placement heuristic, not a guarantee that each conductor's unique wire number is visible beside the correct conductor without overlap. No live-sheet or PDF collision review was possible in this audit.

### N6 — Material shown in a wire list is taken from one segment without checking the whole conductor (**P2 — adjacent manufacturing-data risk**)

The connection and panel reports take colour/cross-section from the first drawn segment of a conductor ([`reports.rs`](../src/reports.rs#L137-L140), [`reports.rs`](../src/reports.rs#L190-L205)); panel routing does the same ([`wiring.rs`](../src/wiring.rs#L429-L448)). The conductor's segments are sorted by ID before being stored ([`engine.rs`](../src/engine.rs#L309-L317)), not selected by a validated physical route. I found no check that every segment assigned to one conductor agrees on colour and cross-section. A mixed-attribute path can therefore be represented by just one segment's data.

## Numbering-mode assessment

| Mode / setting | Current behavior | Meets “unique wire number for every conductor”? |
|---|---|---|
| **Serial (default)** | Newly numbered system conductors use a project-wide used-name set. Named potentials use their signal name while `number_all` is off. Existing values are retained. | **Only conditionally.** Unique for newly numbered system conductors; not guaranteed for named potentials or pre-existing duplicates. |
| **Page.serial** | Per-page counters, with generated names checked against the global used-name set. Named potentials and existing values follow the same exceptions as Serial. | **Only conditionally.** |
| **Page.column** | Adds letter suffixes to reused column names and checks generated values project-wide. Named potentials and existing values remain exceptions. | **Only conditionally.** |
| **Device pin / From-to pins** | Adds suffix letters when a candidate has already been used in the same HLA/location area. | **No project-wide guarantee.** Repeated relative pin names can occur in separate areas. |
| **Signal name** | Uses the logical potential name as every conductor's number. | **No.** Reuse is inherent in this mode. |
| **Manual number** | Stores the entered string for the conductor; no uniqueness validation. Automatic numbering preserves it. | **No.** |

## Existing test coverage and gaps

The test named `wire_numbering_schemes_name_every_conductor_uniquely` verifies that conductors are non-empty, but uniqueness assertions skip `Signal` mode and user-named potentials; pin-based modes are checked within `(HLA, location)` ([`engine.rs`](../src/engine.rs#L2217-L2247)). It does not prove that **all** wire numbers are unique project-wide. The existing chain test validates the chosen pin-order chain on the starter fixture, not whether that chain is the manufacturer's intended point-to-point wiring ([`engine.rs`](../src/engine.rs#L2250-L2293)). The label test checks label counts on a selected fixture but not text overlap or misassociation. I found no tests for manually entered duplicates, parked-option signal collisions, duplicate panel-list numbers, or graphical label bounding boxes.

## Recommendations before calling the output manufacturer-ready

1. **Separate logical signal name from physical wire ID.** Keep signal names repeatable across a potential; require a distinct wire number for every physical conductor. Do not let `Signal` mode or `number_all = false` silently populate a manufacturer's `Wire no.` field with a shared signal name.
2. **Make uniqueness an enforced invariant.** Validate every generated and manually entered number against the intended manufacturing scope (project-wide, or a clearly qualified panel scope). Reject or flag duplicates in Wire Properties, Verify, and before CSV/PDF issue. Do not silently preserve duplicate imported values.
3. **Model or confirm physical endpoints.** For branched nets and cross-sheet continuations, let the designer confirm the conductor chain / terminal or splice arrangement. Mark inferred connections as proposed and prevent the panel list from presenting them as verified wiring instructions.
4. **Reserve signal names from active and parked option devices.** Normalize names consistently, prevent accidental generated-name reuse, and warn before activation if the resulting same-name references would merge separate nets. Keep intentional same-name cross-sheet references supported.
5. **Make number placement auditable.** Require one visible label per physical conductor (or an explicit callout/leader where space is insufficient), enforce a minimum usable segment length, and run text-bounds collision checks against symbols and other labels. Add PDF-level layout tests for dense branches and cross-sheet continuations.
6. **Validate conductor attributes and panel outputs.** Detect mixed colour/cross-section values along an inferred conductor; show an error or explicit “mixed/unspecified” result rather than selecting the first segment. Include the unique wire number in the Panel Layout wire table as well as the exported panel list.

### Suggested acceptance fixtures

- A named potential with three device pins, a branch, and both local and cross-sheet signal references; compare the generated `From`/`To` chain with an explicitly approved panel wiring plan.
- Run every numbering mode with `number_all` both off and on; assert a non-empty, unique physical wire number for each conductor, including user-signal conductors.
- Enter the same manual number on two conductors, import a project with duplicates, and verify the duplicate is blocked/reported and prevents an issue-ready panel list.
- Use identical relative device-pin labels in two HLA/location areas and verify the exported identifier remains unambiguous in the agreed scope.
- Park an option containing `S1`, generate an automatic signal reference while it is off, reactivate it, and verify no unintended potentials merge.
- Check a terminal on both sides, open-ended wires, a T-junction, a loop, moved/split/rejoined wires, and two sheet references; verify stable conductor identities or an explicit renumber prompt.
- Render a crowded schematic and PDF. Verify every distinct wire ID is adjacent to its own conductor, no text overlaps pins/symbols/other labels, and label suppression never hides a distinct wire ID.
- Compare the panel CSV row set with the approved internal conductor set; verify every in-panel conductor appears exactly once and off-panel/cable conductors are explicitly routed to their cable/terminal documentation.

**Release conclusion:** until duplicate numbering is rejected, physical conductor endpoints are confirmed, and label placement is visually collision-checked, use the generated panel wire list as a review aid—not as an automatically certified manufacturing instruction.