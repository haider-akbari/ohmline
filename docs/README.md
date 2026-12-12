# Ohmline – study and design documents

1. [Functional breakdown of the reference product](01_FUNCTIONAL_BREAKDOWN.md)
2. [System architecture](02_SYSTEM_ARCHITECTURE.md)
3. [Entity relationship diagram](03_ERD.md)
4. [Component and symbol data structure](04_COMPONENT_AND_SYMBOL_DATA.md)
5. [Project and drawing file structure](05_PROJECT_FILE_STRUCTURE.md)
6. [Modules and dependencies](06_MODULES_AND_DEPENDENCIES.md)
7. [Phased roadmap](07_ROADMAP.md)
8. [Ohmline vs. Zuken E³: schematic workflow audit](08_E3_FUNCTIONAL_AUDIT.md) — tested capabilities, production blockers and how to reproduce the findings.
9. [Can Ohmline finish the E³ Quick Tour?](09_E3_QUICK_TOUR.md) — page-cited checkpoints for the pump, panel, cable and database exercises, with tested native equivalents.
10. [E3 workflow investigation log (operated original, session 3)](e3-workflow-log.md) — the W/O/P evidence behind gap-log entries G1–G23.
11. [Gap closure audit at `899cd61`](10_GAP_CLOSURE_AUDIT.md) — which fixes held, which cases still fail, and how to repeat them.
12. [Open gaps and bugs: work orders for AI agents](11_GAP_AND_BUG_REPORT.md) — rules (no use of the local E³ install), build/test, code map, prioritised open items with acceptance checks, and bugs not yet in the gap log.
13. [Web schematic-drafting audit](14_WEB_SCHEMATIC_AUDIT.md) — source-traced web file-safety, keyboard/dialog findings, UX recommendations, and a follow-up regression checklist.
14. [Signal names and wire-numbering audit](15_SIGNAL_AND_WIRE_NUMBER_AUDIT.md) — source-traced conductor identity, numbering uniqueness, signal-name collisions, panel-list assumptions, and schematic label placement.

[Ohmline vs E3.series – gap log (fix later)](ohmline-gap-log.md) — the issue tracker for the original desktop observations and subsequent audit findings, with stable IDs, statuses and evidence.

E³ export: [`.e3s` exporter and Save As design](e3s-export-design.md) — proposed format boundary, implementation phases, risks and acceptance gates.

Engineering rules with their sources: [../MECHANICS.md](../MECHANICS.md).

## Phase-1 application (this build)
Run the built `ohmline.exe`. It opens Demo Conveyor: cover, contents, power and control circuits, bill of material and terminal plans.
* Drag or double-click a part in the **Component** tree to place it; `R` rotates, `Esc` ends.
* **Devices** tab: a click selects a symbol; double-click a placed symbol to jump to it, or double-click/drag an unplaced symbol to place it.
* `C` draws one connection; click a pin or wire to end it. `W` toggles snap move mode.
* Tools → Verify / Reports / Start Database Editor. Wire numbering and device renumbering are under Add-ons.
* File → Export → PDF (all sheets, vector) or Lists as CSV.
