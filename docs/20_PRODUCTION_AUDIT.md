# 20 – Production readiness audit (Dec 2026)

Module-by-module audit aimed at the outputs a panel shop relies on: parts list (BOM), terminal
plan, wire list and ferrules, plus data safety and resource use. Fixed in PRs #72, #73 and the
follow-up "audit rest" PR.

## Outputs

| Finding | Fix |
|---|---|
| Printed BOM, CSV and per-location lists grouped parts differently; a device whose component was missing from the library vanished silently | One grouping (`listpages::bom_items`, by article number); Error check for missing components |
| Terminal strips and cables never reached the BOM | Strips and cables with an article number are listed; cables got article number, supplier and description |
| `X1` and `X01` sorted as one key, so a strip could be merged or hidden (reports and trees) | `natural_key` breaks ties by the digits as written; `app::natural` uses it |
| Ferrules printed the signal name when a wire had no number | Ferrule = wire number only; Warning/Info check for unnumbered wires |
| Terminal plan destinations stopped at signal references; jumper marks on terminals of one potential that were not wired together | Destinations followed across references; jumpers only for terminals joined directly by a conductor |
| PDF/print could go out with stale report sheets | Out-of-date warning and Regenerate Reports in the PDF dialog |
| Signal reference check counted two references of the same direction as partners | Direction-aware check; reference type, reference format and Connect-to filter (E³ Sheet References) |
| CSV opened with broken "Ø"/"µ" in Excel, separator fixed to `;` | UTF-8 byte order mark; Project Properties ▸ CSV separator |

## E³ import

The `.e3s` project file stores the E³ part name but no manufacturer or description (E³ keeps
those in its component database; the strings in the sample file are only texts on its BOM
sheet, which can be edited by hand). The import therefore uses the part name as article number
and says so in Messages, with the count of parts lacking manufacturer/description. Devices
without an E³ part (sub-devices such as `Q1.MAIN`) are left out of the parts list, as E³ does.
The sample file holds no wire colour or cross-section attributes.

## Data safety

Library saves keep a `.bak`, an unreadable library is kept as `.unreadable`; projects are
repaired on load (next id, dangling references), unknown fields survive a save, the saving
version is stamped; importers are guarded against panics; autosave every 15 s in a slot per
window (file lock / Web Locks); browser download-saves are confirmed; a panic writes `crash.log`.

## Resources

Library and revisions are shared (`Arc`) between undo steps; pictures are saved as PNG instead
of hex. At 500 sheets (`scale_bench`): connectivity 102 ms, wire list 28 ms, device list 12 ms.

## Open

- The customer `.e3s` and PDF removed in #72 are still in git history; purging needs a history
  rewrite of `main` by the owner.
- Connectivity takes ~100 ms per edit at 500 sheets (checks and attribute validation dominate).
- E³'s numbered manual point-to-point and Star unique reference types.
