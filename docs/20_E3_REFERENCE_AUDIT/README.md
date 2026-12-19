# E³ Reference Manual audit (19 Dec 2026)

Every page of the Zuken E³.series Reference Manual (933 pages: Menu, Functional, Dialog and Database
Editor references, help build 5 Aug 2025) was read and compared with Ohmline at `2eeced9`, in nine
slices. Each slice file has: Coverage (pages read), Findings (E³ function, page, Ohmline today with
`file.rs:fn` evidence, existing G-ID or NEW, area, daily-use priority, size), Placeholders (greyed
`planned` items mapped to E³ behaviour and reusable code) and its Top 8 recommendations.

Evidence in the slice files is **trace only** (code read, nothing run). Rows marked NEW have no
G-number yet; give them numbers from **G152** when you take one on (G150/G151 are used).

| File | Manual pages |
|---|---|
| [A_menus.md](A_menus.md) | Menu Reference, context menus; all planned placeholders |
| [B_basics.md](B_basics.md) | Basic Functionality, Modifications, Placement, Block, Views, References |
| [C_connectivity.md](C_connectivity.md) | Connections, Signals, Busbars, Supplies, Splices, Twisted Pairs, PLC |
| [D_tables.md](D_tables.md) | Terminal Plan, Bulk Data tables, Trees, Variants, eCheck (+ out-of-scope modules) |
| [E_settings.md](E_settings.md) | Tools ▸ Settings (electric; fluid pages only diffed) |
| [F_properties.md](F_properties.md) | Project-mode property dialogs |
| [G_io.md](G_io.md) | Export, Import, Insert, Miscellaneous, Project, Tree Control dialogs |
| [H1_dbe_dialogs.md](H1_dbe_dialogs.md) | Database Editor dialogs |
| [H2_database.md](H2_database.md) | Database Editor reference |

Out of scope throughout: Formboard, Topology, Fluid, MIL, Multi-user, Cavity parts, Functional
Design, Hierarchical design, 3D panel.

## Consensus priorities (named by several slices)

1. Signal naming: edit pin signals (`L1..L3`), rename a net from Connection Properties / Signal tree, Change Signals on Selected Pins (G92): **done** (Place, Signal Format and classes still open).
2. Find and Replace texts (Ctrl+H): **done**, see below.
3. DXF and SVG drawing export (G103, G134): **done**.
4. Pin Table (G127): **done**; then a shared bulk-table widget: column chooser, Boolean filter, fill-down, editable Connection / Sheet tables (G87, G100, G123).
5. Terminals: sort without renumbering (G152: **done** for terminal number and placement; Cable, Jumper and sort-file modes open), internal/external override, jumper levels, Generate Jumpers.
6. Attribute Text (symbol and free texts bound to attributes) and Swap Symbol (G93, G136): Insert ▸ Attribute Text **done** for free texts; attribute text nodes inside symbols and Swap Symbol open.
7. Paste Extended with =/+ and renumber options (G84/G132) — **done** 19 Dec 2026 (names, =HLA / +LOC, keep names); Export/Import Drawing between projects (G103/G111/G37).
8. NC pins and pin equivalence so spare PLC channels stop flooding Verify (NEW).
9. Library cable types and Insert ▸ Cable (G41/G89); library New from / Delete / Where used (G121).
10. Recent Files (G85); Print Setup with fit and tiling (G131); connection target texts (NEW).

Possible bugs found by trace (not reproduced): Device tab accepts a duplicate designation at the
same =/+ (F_properties); device rename compares case-sensitively (B_basics); doc 18 rows G76 and the
report part of G80/G89 look already fixed and should be re-checked and closed (A_menus).
