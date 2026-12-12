# E³ `.e3s` export and Save As design

**Status:** early implementation attempt. `src/e3s_export.rs` now has a record-stream/string builder prototype and unit tests, but there is still **no complete `.e3s` writer or export command**. Tests could not be run in this environment. The prototype output is not a standalone E³ project.

## Decision

Treat `.e3s` as an **interchange export**, separate from Ohmline's native `.ohm` save. A first exporter should build a new E³ project from the current `Project` model; it should not pretend to losslessly edit the original E³ database.

The current importer turns only part of the E³ record graph into Ohmline objects and does not retain the source record IDs or unknown records. The Ohmline project can also be created without an E³ source. Patching an imported source file would therefore either lose edits made in Ohmline or preserve stale E³ data. Reconstructing the output from the canonical model is the viable long-term route, with explicit diagnostics for features that cannot yet be represented.

Keep `.ohm` as the normal editable, lossless Ohmline save. Prefer **File → Export → E³ Project (.e3s)…** (or a clearly separate “Save a Copy” action) over silently changing the current `.ohm` file's path and dirty-state semantics. If a later UX decision requires one Save As dialog, it must still distinguish native save from lossy interoperability export.

## What is known—and what is not

The current reader in `src/e3s.rs` establishes useful facts about the observed E³ files:

- A record is encoded as a length, ID, payload, and 4-byte padding. The observed file has 16-byte stream headers; the reader searches for a stream and follows subsequent streams.
- The payload's low 16 bits identify its record type. Project objects refer to other records by ID.
- Coordinates are in 0.1 mm with E³'s y-axis pointing up.
- `docs/05_PROJECT_FILE_STRUCTURE.md` describes an E³ text exchange form (`.e3t`) and record families, but this repository has no checked-in E³-generated template or `.e3t` fixture.

These observations are **not** a complete writer specification. The reader tolerates or skips records and fields it does not understand; it does not establish which header fields, records, chains, indexes, or version markers E³ requires when opening a newly written project. The supplied project is valuable reverse-engineering evidence, but it is not by itself a substitute for a small, controlled E³-generated fixture or a successful open/save/reopen in E³.

## Proposed architecture

1. **Build an explicit E³ export model.** Convert `Project` and its embedded library into a writer-specific graph. Validate all references before assigning record IDs. Keep record construction separate from binary-container encoding.
2. **Add a record builder.** Provide typed helpers for payload fields, UTF-16 string records, lists/chains, object IDs, padding, and stream lengths. IDs must be unique and all references must resolve. Do not hand-assemble records throughout the UI or model code.
3. **Encode the container from a known-good basis.** Until the complete header is documented, use an E³-generated template/header for the supported E³ version and modify only fields whose meaning is known. Write output atomically; never overwrite the source `.e3s` implicitly.
4. **Validate, then export.** Run graph validation before opening a save dialog or writing. Return a report with blocking errors and explicit lossy warnings; never silently omit electrical objects.
5. **Keep UI behavior honest.** Keep `.ohm` save/save-as unchanged. Add E³ export only after the writer produces a file that passes the acceptance tests below. On export, do not mark the `.ohm` project clean or change its native path.

The current prototype in `src/e3s_export.rs` covers only low-level record framing, unique ID allocation, and type-36 UTF-16 string records, with a test wrapper that checks the stream against `Db::parse`. It intentionally does not create the outer container, model-to-record graph, or a user-facing file. Continue to keep `src/e3s_export.rs` responsible for model-to-record conversion and isolate container encoding behind a separately documented boundary once the E³ header contract is known. The importer and exporter may share carefully documented record constants and data types, but the reader's offset helpers should not double as an implicit writer schema.

## Mapping and rollout

| Ohmline model | E³ data to emit | Rollout notes |
|---|---|---|
| Project metadata and settings | Project/job header, attributes, numbering and reference settings | Determine required defaults from E³-generated fixtures; reject unsupported settings that change electrical meaning. |
| Sheets and frames | Sheet records, title-block attributes, border/frame definitions and placements | Preserve order, printed names, HLA/location, paper size and frame assignments. |
| Library | Components/parts, symbols, graphics, symbol texts, pins/nodes, gates and pin maps | Output embedded copies, not references to Ohmline's external library. Do not claim full graphics fidelity while E³ graph kinds remain unsupported (the supplied sample has kind-9 graphics in a placed `HVX_MASTER`). |
| Devices and placements | Devices, gates, assignments, locations, attributes, functions, parent/assembly links and text-slot values | Validate every gate and pin mapping against its emitted component and symbol. |
| Electrical network | Nodes, wires/segments, wire properties, signal references and any required net records | Highest priority. Round-trip pin-to-pin connectivity and signal identity; do not flatten electrical structure to drawing lines. |
| Free text, fields, shapes and images | Text, field, graphic and embedded-image records | Track supported transforms, colors, styles and image formats. Unsupported objects must be reported before export. |
| Reports | E³ report definitions or generated report data, depending on what fixtures establish | Initially warn that report pagination/layout may differ. Avoid emitting Ohmline report graphics as if they were native E³ report definitions. |

## Phases

### Phase 0 — establish the file contract

Create or obtain a small disposable project saved by the target E³ version. Include one sheet, one component with a placed symbol, two connected pins, a junction, one signal reference, a field, text, a frame, and a report. Record its version/header and inspect it both as `.e3s` and `.e3t` if E³ supports that export. Add sanitized fixtures and a field-by-field record specification to the repository. Confirm the fixture opens and saves in E³ before using it as an output template.

### Phase 1 — record/container infrastructure

Implement typed record creation, string/list interning, ID allocation, reference validation, container/header encoding and atomic file output. Add byte-level tests for record lengths, padding, IDs, stream boundaries and deterministic output. Decode the writer output with the existing `Db::parse` as an internal sanity check only.

### Phase 2 — electrically meaningful schematic subset

Support sheets, embedded symbol/component definitions, devices, gate placements, pin maps, nodes, wires and signal references. Add export diagnostics for every unsupported model feature. Round-trip the export through Ohmline's reader and compare device identities, pin mappings and derived connectivity. Then open, check, save, close and reopen it in the target E³ version.

### Phase 3 — drawing fidelity

Add title blocks, frames, fields, free texts, symbol text movement/visibility, shapes, colors, line styles, images and non-orthogonal transforms. Compare both rendered pages and editability; an image merely flattened into a page graphic is not equivalent to an image that belongs to its symbol.

### Phase 4 — reports and advanced objects

Implement report definitions, variants/assemblies, cables, terminal-plan details and any remaining E³-specific records only when backed by fixtures and verified mappings. Until then, export with an actionable warning or block export where omitted data would misstate electrical intent.

### Phase 5 — product UX

Add the export command, progress/error reporting and target-extension handling. Preserve the `.ohm` document and its dirty state after E³ export. Provide a completion message that lists any fidelity warnings and tells the user which E³ version the output was tested against.

## Acceptance criteria

- A generated file opens in the named E³ version without repair/recovery warnings, passes E³'s available project checks, and can be saved and reopened there.
- An E³-open/save output re-imports into Ohmline with the same sheets, devices, gate/pin maps, wire topology, signal identities and field assignments for the supported subset.
- Unsupported or lossy features are enumerated before writing; electrical connectivity is never silently dropped.
- The exporter never overwrites the input `.e3s` or changes the native `.ohm` path/clean state on success or failure.
- Tests cover malformed model references, duplicate IDs, empty and Unicode strings, binary padding, large record counts, no-wire projects, multiple gates, cross-sheet references, report duplication and failure-safe writes.

## Current blockers

- No E³-generated minimal fixture/template or complete binary-header/record schema is checked into this repository.
- The existing E³ reader is import-only and does not preserve opaque E³ records or original IDs.
- The importer has known visual gaps (including kind-9 symbol graphics found in the supplied project); export fidelity cannot exceed the model's supported semantics without additional model work.
- The Rust toolchain is unavailable in the current environment, so any future implementation must be built and tested in an environment with the project's locked dependencies. A self-parse test alone is insufficient; opening the output in E³ is a release gate.
