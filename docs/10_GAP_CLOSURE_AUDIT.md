# Gap closure audit: what changed since the first E³ comparison?

**Build:** Ohmline 0.1.0, `899cd61`, 29 November 2026 UTC. **Verdict:** the missing terminal page is fixed, as are first-placement numbering and the two reported revision-history errors. The stock conveyor now has the right wire sizes on both sheets. **Do not use the connection list as the sole assembly schedule yet:** on three lamps with two explicitly drawn wires, one row names a pin the wire does not start on.

| Status in the [gap log](ohmline-gap-log.md) | IDs |
|---|---|
| Fixed for the tracked operation (7) | G1, G2, G3, G12, G26, G28, G29 |
| Partial — a working path and a remaining gap (16) | G4, G14, G20, G24, G25, G27, G30, G31, G32, G33, G35, G40, G43, G45, G46, G47 |
| Open (23) | G5–G8, G10–G11, G13, G15–G19, G21–G22, G34, G36–G39, G41–G42, G44, G48 |
| Needs matched desktop check (1) | G9: wheel zoom in a fitted versus enlarged E³ view |
| Note, not a defect (1) | G23: the reference wire-type marker depends on the wiring setting |

These are counts of tracker rows, not a percentage of E³ functionality. The [original audit](08_E3_FUNCTIONAL_AUDIT.md) and [Quick Tour comparison](09_E3_QUICK_TOUR.md) describe the earlier `f92dc86` build.

## Closures that held

- **G26 — terminal pages.** Grow `-X1` from 3 to 41 terminals while `-X2` still needs its page. The refresh command produced `TP.1/-X1`, `TP.2/-X1`, `TP.3/-X2` without a manual Update. In the fixture PDF **page 7** has `-X1` in both title and body and contains terminal 41; **page 8** has `-X2` in both. The old eight-page failure can still be produced by calling the renderer on stale sheet records directly. That bypasses [the refresh called by File → Export → PDF](../src/app.rs#L590-L595); it is not an app-path failure.
- **G28/G29 — revisions and numbering.** Removing `+DESK` now records one field deletion on schematic sheet 2. A sheet created after release 1.0 shows its own issue `A`. Fresh component placement in an empty area produced `-K1`, `-X1:1`, `-X1:2` rather than `-K2`, `-X1:2`, `-X1:4`.
- **G1/G2/G3/G12 — drafting.** The earlier fix round reported manual app checks. This audit traced successful single-drop placement back to Select and the device-menu Place/Place One-by-One handlers. The label-move/save-reload and through-symbol wire tests passed. G2 is a closure for **moving the label independently**; it does not give a selected label its own height editor. G3 applies to drawing a connection, not every way of moving objects on the sheet.

## Five closure claims that need a narrower status

| Gap | What now passes | Remaining case and how to tell |
|---|---|---|
| **G24 — wire endpoints** | Demo `24V`: the power-sheet row now says BK 1.5 mm², the two control-sheet rows BU 0.75 mm². | Place three lamps at x = 40, 80, 120 mm. Draw from P1:X1 to P2:X1 (BK 1.5), then **P2:X1 to P3:X1** (BU 0.75). The CSV calls the second one **P1:X1 to P3:X1**. The [report walk](../src/reports.rs#L195-L259) visits the pin at the middle node on a separate branch; the next segment still inherits P1 as its source. This is not an ambiguous T-junction. |
| **G25 — terminal sides** | Moving only X1:1 to `FIELD` puts `+FIELD-M1:U1` inside and `-K1:2` outside in both table and plan. The mixed-location table also passed after turning the terminal 180° about its centre. | For the same-location fallback, clear the motor's `FIELD` location. With *Terminals interrupt numbering* on, the sides are `-K1:2` / `-M1:U1`. Turn it off: **both become internal**, in both outputs, with no physical edit. The [side classifier](../src/reports.rs#L266-L302) sees the merged wire net twice. The fallback itself is an [estimate](../MECHANICS.md#reports), not a new E³ observation; changing only numbering should not change a physical plan. |
| **G27 — unsaved edits** | New/Open/Close/Exit now have a guard. The safe-save helper's replace and failed-rename regression passed. | **Source trace, not a GUI replay:** edit a disposable project → Open → answer **No** to saving → cancel the file picker, or pick an unreadable/invalid project. [No marks the old project clean before Open succeeds](../src/app.rs#L544-L570). The old edits are still in memory but the next Exit need not warn. Cancel **at the initial guard** is not the failing path. |
| **G30 — wired copy** | Copy Stop/Start to a blank sheet: `-S3:12` and `-S4:13` are joined by two segments. | On demo sheet 2, box `(50,38)` to `(70,101)` mm. The box includes the outgoing leg `(60,40)–(60,60)`, but Copy uses [the symbol bounds](../src/input.rs#L465-L483), not the selected rectangle. Paste normally, then repeat on an empty sheet pressing **R** before dropping. The rotated copy still reports two segments but **S3:12 and S4:13 are not connected**: [orientation changes the symbols](../src/input.rs#L279-L292), not the [wire offsets used at drop](../src/input.rs#L586-L595). |
| **G32 — delete from drawing** | Delete an inline NC contact between Start and the coil. Reconnect on + matching wires: endpoints rejoin. Off, or on with a different colour on one side: stay open. Undo restored gates, nodes and wires in all three runs. | Delete the **only** symbol of `-P1`: the device is removed from the project, not retained as unplaced. The reconnect subtask is closed; device retention still differs from printed Quick Tour p. 19. The installed E³ session did not test deletion. |

## Other release checks

- **G31/G48 — pin assignments.** A grey-to-blue terminal swap preserved connectivity and changed the BOM from four grey to three grey and one blue. On wired Stop, reversing the node-to-pin map while keeping the same symbol moved `24V` **from pin 11 to 12**. Both Device Properties substitution and Update from Library accepted it. The first logged only the type change; the second reported one device updated and zero skipped. Neither identified the affected pins before acceptance.
- **G33/G34/G35/G44 — issued drawings.** The generated PDF shows terminal 19 on both schematic and plan after a device edit; the plan is still read-only. The stock seven-page PDF has printed cross-references but **zero outlines, named destinations or link annotations**. `+DESK-P2` still prints inside the matching field. Page 5 now prints `mm²`, not `mm?`. A separate label `2.5 mm² / 10 Ω / 25 °C / 水` extracts as `2.5 mm² / 10 Ω / 25 °C / ?`: the common units survive, not all required scripts.

**Fix first:** correct G24/G25 on the boundary fixtures and retain the dirty flag on an aborted Open (G27). Before signing off a reused circuit or library update, check actual pin pairs after rotation and pin remapping (G30/G31/G48), not the count of pasted wires or updated devices. Template layout, cable/harness and cabinet deliverables remain separate scope decisions.

## How to repeat the checks

On a workstation with the project's native dependencies, use a **new** output directory:

```sh
cargo test --locked --bin ohmline
cargo run --locked --example schematic_audit -- target/closure-output
```

Read `closure-chain.csv`; compare `qt-auto-refresh.pdf` to the **unsynchronized control** `qt-before-update.pdf`; inspect `conveyor.pdf` and `closure-chain.pdf` for labels and navigation. The [boundary fixtures](../examples/schematic_audit/closure.rs) and [pagination fixture](../examples/schematic_audit/quicktour.rs) use the actual model and exporter, not vendor training projects. For command/UI cases, use the gestures in the table on **copies** of the demo.

**Audit environment:** 19/19 engine/geometry tests passed using the repository's example sources in an isolated Linux Cargo harness (Rust 1.85; core dependencies at lockfile versions). The unchanged `write_safely` helper and its [G27 test](../src/app.rs#L1476-L1493) passed separately. Non-widget commands for copy/orient/paste, delete/undo, part replacement, library update, hit testing and refresh were run in a temporary state holder against the real model. PDFs were independently read with `pypdf` 7.2.0 in strict mode. The full desktop target could not resolve `image` offline; neither desktop was operated in this audit. Prior manual observations, current command results and source-only findings are labeled separately in the tracker.
