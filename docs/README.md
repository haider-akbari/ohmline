# Ohmline – study and design documents

1. [Functional breakdown of the reference product](01_FUNCTIONAL_BREAKDOWN.md)
2. [System architecture](02_SYSTEM_ARCHITECTURE.md)
3. [Entity relationship diagram](03_ERD.md)
4. [Component and symbol data structure](04_COMPONENT_AND_SYMBOL_DATA.md)
5. [Project and drawing file structure](05_PROJECT_FILE_STRUCTURE.md)
6. [Modules and dependencies](06_MODULES_AND_DEPENDENCIES.md)
7. [Phased roadmap](07_ROADMAP.md)
8. [E3 workflow investigation log (operated original, session 3)](e3-workflow-log.md)
9. [Ohmline vs E3 gap log – differences to fix](ohmline-gap-log.md)

Engineering rules with their sources: [../MECHANICS.md](../MECHANICS.md).

## Phase-1 application (this build)
Run `ohmline.exe`. It opens a demo project (cover sheet, power circuit, control circuit).
* Drag or double-click a part in the **Component** tree to place it; `R` rotates, `Esc` ends.
* **Devices** tab: every device with its symbols; click an unplaced slave to place it.
* `W` draws wires; clicking a pin or wire ends it; T-junctions are created automatically.
* Tools → Wire numbering / Renumber devices / Check project / Reports / Component editor.
* File → Export PDF (all sheets, vector) and CSV reports.
