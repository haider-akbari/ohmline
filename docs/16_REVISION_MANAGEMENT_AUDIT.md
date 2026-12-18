# Revision Management — accuracy, consistency, and standards audit

**Date:** 2026-12-17 UTC
**Branch:** `arena/d18ed746-ohmline`
**Scope:** [`src/revision.rs`](../src/revision.rs) (release workflow, object comparison, change marks, index codes) and [`src/revision_ui.rs`](../src/revision_ui.rs) (release dialogs, free comparison, category filter, status window), plus their integration points: title-block revision rows ([`model.rs`](../src/model.rs)), change-mark rendering ([`render.rs`](../src/render.rs)), the Modification list report ([`reports.rs`](../src/reports.rs)), contents-list revision columns ([`listpages.rs`](../src/listpages.rs)), menu gating ([`menus.rs`](../src/menus.rs)), seed/demo data ([`seed.rs`](../src/seed.rs)) and persistence ([`e3s.rs`](../src/e3s.rs)).

## Status

Closed by the fixes of 2026-12-17 on this branch (`arena/d18ed746-ohmline`); the status column records what happened to each finding.

| Finding | Severity | Status |
|---|---|---|
| R1 Placed-device add/delete never surfaces as a device change | P2 | **Fixed** — `compare` always writes one `device added`/`device deleted` row per device; regression test `an_added_or_deleted_device_is_a_device_change` |
| R2 Wire-number change marks can land on the wrong gate/sheet | P2 | **Fixed** — `end_at` resolves the pin to the gate whose definition maps it (now or in the archived state); regression test `a_wire_number_change_is_marked_on_the_gate_that_owns_its_pin` |
| R3 Revision clouds are replaced each modification release (design decision to re-confirm) | P2 | **Fixed as an option** (2026-12-18, U18) — Revision Management ▸ *Keep clouds of earlier modification releases* (`Settings::rev_keep_clouds`, off by default): each round keeps its clouds with its own index until the next project release or Delete Modification Information; clouds of different releases are never joined. Test `modification_release_needs_a_change_and_can_keep_earlier_clouds` |
| R4 `change_area` misses connections at exact half-tenth coordinates | P3 | **Fixed** — tolerance raised to 0.06 mm (probe: worst rounding error 0.050018 mm) |
| R5 Geometry-key comparison: colliding and split segments give false/no change rows | P3 | **Partly fixed** — coincident segments are compared as counts per key, so duplicates are seen; the split/merge limitation is documented in the module doc |
| R6 Category routing is a fragile string contract (signal names collide) | P3 | **Fixed** — device-only `what` signatures route before object prefixes; regression test `a_signal_named_like_an_object_still_sorts_as_a_device_change` |
| R7 `Project::release` panics when the suggested index is taken | P3 | **Fixed** — returns `Result`, callers updated; regression test `release_refuses_instead_of_panicking_when_the_suggested_index_is_taken` |
| R8 Release dates: UTC, free-format | P3 | **Fixed** — `today()` is the local civil date (Unix `localtime_r` through `libc`; the first version read the wrong `struct tm` fields and was caught by CI, Windows `GetLocalTime`, wasm `js_sys::Date`, UTC fallback). Free-format dates remain by design (the date picker keeps the field's format) |
| R9 Refused modification release contradicts its own "are archived" message | P3 | **Fixed** — a release with only unlisted changes is allowed (archived, documented on no sheet); regression test `a_modification_release_with_only_hidden_changes_archives_them`; the block remains for zero changes |
| R10 Change messages lose information on move/style-only edits | P4 | **Fixed** — `text moved`, `text style changed`, `field moved or restyled`, `field text 'a' → 'b'`, `component version 3 → 4`; regression test `a_moved_text_says_it_moved` |
| R11 `next_code` suggestions: `AZ` → `AAA`; u64 overflow resets to `000…001` | P4 | **Fixed** — letters count up bijectively (`AZ` → `BA`); an overflowing digit run gives no suggestion; test vectors extended |
| R12 Small accuracy nits (attribute order, orphaned wire-number rows, cover register) | P4 | **Partly fixed** — attribute order now counts as a change and orphaned wire-number rows find their old position (R2); the cover register and per-symbol list duplication remain by design |

## Verdict

**The release workflow core behaves correctly and is unusually well tested; the change *detection* has two accuracy gaps you should not ignore when issuing drawings.**

The five documented operations — Project Release, Modification Release, Free Comparison, Delete Modification Information, Clear All Releases ([`revision.rs` L1–L13](../src/revision.rs#L1-L13)) — are internally consistent, undoable, guarded against refused/empty/duplicate indices, and covered by engine tests ([`engine.rs` L1824–L2133](../src/engine.rs#L1824-L2133)). Index-code suggestion, snapshot archival, per-sheet history (G28) and the category filter all check out under both functional and logical review, and the workflow matches the Zuken E³-style revision management the module follows.

Two findings affect the *accuracy* of what the Modification list and the change marks say: a device that is added and placed is recorded only as "symbol placed" rows (R1), and a wire-number change on a multi-gate device can be marked on the wrong gate, possibly the wrong sheet (R2). R3 is a design decision — clouds are replaced on every modification release, so after two modification rounds the first round's changes keep their title-block row but lose their mark; whether that matches your target standard should be confirmed before customer-facing use.

## Review before merge (2026-12-18)

The fixes were compiled and run in a session with the Rust toolchain: `cargo test --bins --examples` passes (all new regression tests included), and the web (`wasm32-unknown-unknown`) and Windows (`x86_64-pc-windows-gnu`) builds pass `cargo check`. Two further tests were added: `a_wire_drawn_on_top_of_another_and_a_reordered_attribute_are_changes` (R5, R12) and `today_is_the_local_date_within_a_day_of_utc` (R8). `today()` was checked under `TZ=Etc/GMT+12` and `TZ=Etc/GMT-14` (17 and 18 Dec at 05:24 UTC). R4 is a tolerance change checked by reading the code only. The Python probe below was the original audit's stand-in for those runs; the Rust tests are now the reference.

## Audit method and limits

Source-traced `revision.rs` and `revision_ui.rs` end to end and every consumer of their data. Reviewed the existing revision tests in [`engine.rs`](../src/engine.rs) and the date/release test in [`app.rs` L3550–L3581](../src/app.rs#L3550-L3581). `cargo`/`rustc` are not installed in this environment and crates.io is unreachable, so the Rust suite could not be re-run here. To compensate, the pure logic (`next_code`, `version_revision`, `suggest_index`, release counters, `Change::category` routing, `merge_clouds`, `seg_key`/`mid`/`near`) was mirrored exactly in [`tools/rev_audit_probe.py`](../tools/rev_audit_probe.py) and probed: 79 mirrored checks agree with the source's behavior (including every `engine.rs` expectation for `next_code`), 200 randomized `merge_clouds` trials uphold the no-overlap invariant, all 46 `(object, what)` message pairs `compare()` can emit route to their intended category, and the probes confirmed the three edge behaviors behind R4, R6, and the `seg_key` collision in R5. This is a code-path and logic audit, not a production sign-off or a visual/PDF replay.

## Functional walkthrough (what was checked, and the result)

| Check | Result |
|---|---|
| First release is 1.0; project release bumps version (`1.2` → `2.0`), modification bumps revision (`1.2` → `1.3`) | **Correct** ([`revision.rs` L629–L643](../src/revision.rs#L629-L643); probe: `suggest_index` chains) |
| Custom codes (`P01` → `P02`, `A` → `B`, `Z` → `AA`, zero-padded `P09` → `P10`, `1.9` → `1.10`) | **Correct** ([`revision.rs` L591–L614](../src/revision.rs#L591-L614); probe: 22 vectors incl. the Rust test vectors) |
| Empty, whitespace, or already-used index refused (case-insensitive); nothing changes on refusal | **Correct** ([`revision.rs` L645–L662](../src/revision.rs#L645-L662); UI re-checks refusal at the click, [`revision_ui.rs` L210–L217](../src/revision_ui.rs#L210-L217)) |
| Modification release before any project release refused, in menu, dialog and API alike | **Correct** ([`menus.rs` L703](../src/menus.rs#L703), [`revision_ui.rs` L9–L13](../src/revision_ui.rs#L9-L13), [`revision.rs` L651–L654](../src/revision.rs#L651-L654)) |
| Project release clears change marks; modification release documents only the changed sheets | **Correct** and standard practice ([`revision.rs` L702–L729](../src/revision.rs#L702-L729); test `modification_release_marks_changed_sheets`) |
| Every change archived; marks, documented sheets and counts follow the category filter | **Correct and consistent** across dialog counts, Modification list and free comparison ([`revision.rs` L207–L216](../src/revision.rs#L207-L216), [`reports.rs` L609–L625](../src/reports.rs#L609-L625)); probe verified the category routing contract |
| Delete Modification Information removes marks and only the trailing modification releases; older history stays; indices freed for reuse | **Correct** ([`revision.rs` L731–L748](../src/revision.rs#L731-L748); test `delete_modification_information_and_clear_all_releases`) |
| Clear All Releases removes everything after confirmation, undo restores | **Correct** ([`revision_ui.rs` L50–L57](../src/revision_ui.rs#L50-L57), confirm dialog L222–L249) |
| A sheet created after a release does not claim it (G28); deleted fields/sheets are recorded on the right sheet | **Correct** ([`revision.rs` L228–L232](../src/revision.rs#L228-L232), L502–L507; gap-log G28 "fixed"; demo seed regenerates reports after its release and the pages keep their own issue) |
| `{revision}` and `{revN.field}` title-block placeholders show the **sheet's** newest release, not the project's | **Correct** ([`render.rs` L495–L511](../src/render.rs#L495-L511); test `the_release_index_is_the_users_code`) |
| Revision clouds render round the changed objects with an index triangle; touching clouds join; `rev_clouds` off leaves title blocks authoritative | **Correct** ([`revision.rs` L287–L308](../src/revision.rs#L287-L308), [`render.rs` L1868–L1885](../src/render.rs#L1868-L1885); probe: merge invariant holds over 200 random trials incl. transitive chains) |
| Old files: `code` falls back to `version.revision`; pre-shape snapshots leave new object kinds out of comparison | **Correct** ([`revision.rs` L220–L226](../src/revision.rs#L220-L226), `Snapshot.full` L45–L50) |
| Save/reopen round-trip preserves the release history | **Correct** — serde round-trip test [`e3s.rs` L1959–L1961](../src/e3s.rs#L1959-L1961) |
| Release date: typed date kept, empty means today | **Correct**, but see R8 ([`revision.rs` L681–L685](../src/revision.rs#L681-L685)) |

## Findings

### R1 — A placed device's addition or deletion is never a device-level change (**P2 — category-filtered lists can omit whole devices**)

`compare` reports a device that is new in the project as `"device added (not placed)"` **only** when none of its gates is placed ([`revision.rs` L386–L390](../src/revision.rs#L386-L390)); a deleted device similarly gets `"device deleted"` only when it had no placed gate in the old snapshot ([`revision.rs` L392–L396](../src/revision.rs#L392-L396)). When the device is (or was) placed, the only rows produced are per-gate `"symbol placed"` / `"symbol removed"` entries ([`revision.rs` L401–L417](../src/revision.rs#L401-L417)), which `Change::category` routes to **SymbolsPlaced** ([`revision.rs` L193–L195](../src/revision.rs#L193-L195)).

That contradicts the filter's own label — "Devices (designation, component, function, added, deleted)" ([`revision.rs` L104](../src/revision.rs#L104)) — and has a concrete consequence: untick *Symbols placed or removed* (legitimate if you only want data changes listed) and the addition of an entire placed device disappears from the Modification list and the change marks, even with *Devices* still ticked. Industry expectation (the modification lists of E³ and similar ECAD tools, IEC 82045-style change records): the creation/removal of a device object is a device change and is listed regardless of how its symbols are treated.

**Suggestion:** always push one `device added` / `device deleted` row per device (category DeviceProps), and keep the per-gate rows for symbol-level marking.

### R2 — Wire-number change marks can be attributed to the wrong gate and sheet (**P2 — wrong sheet can be documented in a release**)

A conductor end is a `(device, pin)` pair ([`model.rs` L2681](../src/model.rs#L2681)). When a wire number changes, `compare` resolves the change position with `p.gates.values().find(|g| g.device == *id && g.sheet.is_some())` ([`revision.rs` L455–L469](../src/revision.rs#L455-L469)) — the **first placed gate of the device in map order**, not the gate that owns the pin. For a multi-gate device (contactor coil on the control sheet, contacts on the power sheet) the wire-number change of the coil conductor can be recorded at the contact gate: the wrong point, and potentially the wrong sheet — which then wrongly receives the release row in its title block (the documented sheets are derived from the changes' `sheet`, [`revision.rs` L700–L701](../src/revision.rs#L700-L701)) and the wrong cloud position.

The same closure also silently drops the position when the named wire segment has been deleted (`p.wires.get(id)` fails), leaving a list row with no sheet.

**Suggestion:** resolve the pin to its gate (the `Derived.pin_index` / `device_gates` mapping already exists for other modules) and fall back to `old.wires`/`old.gates` for removed numbers.

### R3 — Change marks are replaced on every modification release (**P2 — confirm against the target standard**)

A modification release clears all previous marks and rebuilds only its own ([`revision.rs` L702–L713](../src/revision.rs#L702-L713); the model comment says as much, [`model.rs` L2850](../src/model.rs#L2850)). After two modification rounds, a sheet changed only in round 1 keeps its `1.1` row in the title-block history but carries no cloud while `1.2` marks sit elsewhere. Three things suggest the marks were meant to accumulate until the next project release:

1. `ChangeMark` stores a per-mark `index` ([`revision.rs` L239](../src/revision.rs#L239)) and the status window lists marks by that index — data that is constant under replace-semantics;
2. the module doc describes Delete Modification Information as removing "the change marks and the modification **releases** (plural) made since the last project release" ([`revision.rs` L8–L11](../src/revision.rs#L8-L11)) — a group notion that only exists if marks accumulate;
3. traditional drafting practice (and the change tracking of E³ and similar ECAD tools) keeps each revision's clouds, tagged with its revision letter, until the next issue or an explicit delete.

Under replace-semantics, "Delete Modification Information" also cannot restore the marks of earlier rounds — they are already gone before the user asks. If replace-semantics is intended (one active modification run at a time), the module doc and the `index`-per-mark presentation should say so; otherwise, only remove marks of the same index and let rounds accumulate.

### R4 — `change_area` misses connections at exact half-tenth coordinates (**P3 — cosmetic**)

`seg_key` rounds node coordinates to 0.1 mm ([`revision.rs` L313–L320](../src/revision.rs#L313-L320)); `change_area` then finds the wire by `near(mid(key), actual midpoint)` with a **strict** `< 0.05` tolerance ([`revision.rs` L256](../src/revision.rs#L256)). When a coordinate lands on an exact half-tenth (e.g. `x = 257.55`: `f32(x*10)` is exactly `2575.5`, rounding away from zero), the key midpoint differs from the actual midpoint by exactly 0.05 mm and `near` fails — confirmed by the probe (`worst = 0.050018 mm`). The cloud then falls back to the default 10 × 8 box instead of the connection's bounding box. Cosmetic only, but a one-character fix (`<=` or tolerance 0.051) removes it.

### R5 — Geometry-key comparison hides coincident wires and misreads splits (**P3 — comparison noise**)

Connections are compared by rounded geometry ([`revision.rs` L438–L466](../src/revision.rs#L438-L466)). Two consequences, both probe- or code-confirmed:

- two distinct segments inside the same 0.1 mm rounding cell collide on one `seg_key`; the `BTreeMap` keeps one and the other is invisible to the comparison — a duplicate wire drawn on top of another produces no "connection line added";
- splitting one segment with a junction (A–B becomes A–M–M–B) or merging two collinear segments reports "connection line removed" + "connection line added" instead of one modification row, even though the drawing is electrically unchanged.

Geometry-based comparison will always produce some of this noise; for a manufacturer-facing Modification list the rows should ideally be normalized (split/merge recognition) or the limitation documented.

### R6 — Category routing is a string contract that user names can break (**P3 — rare misclassification**)

`Change::category` routes by `starts_with`/equality on the free-text `object` and `what` strings `compare` writes ([`revision.rs` L172–L204](../src/revision.rs#L172-L204)). A **signal-reference** device's designation is its bare, user-chosen name — no `-` prefix ([`model.rs` L3776–L3793](../src/model.rs#L3776-L3793)). A signal named `Text`, `Connection`, `Field`, `Wire 5`, `Sheet 5` or `Cable W1` therefore has its attribute/designation changes routed into Texts, Connections, Fields, WireNumbers, Sheets or Cables (probe-confirmed misclassification) — and hiding that category silently drops the device's changes from the list. Carrying an explicit `ChangeCat` on `Change` (or a structured object tag) instead of re-parsing display strings removes the whole class of bugs; the `object`/`what` strings would remain purely presentational.

### R7 — `Project::release` panics when the suggested index is taken (**P3 — API robustness**)

`release` builds its input from `suggest_index` and then `expect`s success ([`revision.rs` L665–L671](../src/revision.rs#L665-L671)). But `suggest_index` deliberately returns `""` when the natural next code is already used — e.g. a user who typed codes `B` then `A` gets the suggestion `B`, which is taken (probe-confirmed). `release_as` then refuses with "Enter an index" and the `expect` unwinds. The UI path uses `release_as` directly and is safe; the programmatic helper (used by tests and any scripting) panics on plausible user data. Return `Result` instead, or make the helper fall back to the refusal.

### R8 — Release dates are UTC and free-format (**P3 — dating accuracy**)

`today()` computes the civil date from the system clock **in UTC** ([`model.rs` L5558–L5578](../src/model.rs#L5558-L5578)). For a user in Karachi (UTC+5) a release made between midnight and 05:00 local is dated the **previous** day — on a controlled document, the revision date is wrong. Separately, the date field keeps whatever format the user types ([`revision.rs` L683–L685](../src/revision.rs#L683-L685); the test in [`app.rs` L3571–L3580](../src/app.rs#L3571-L3580) shows `05/01/2027` stored verbatim), so one revision table can mix `2026-12-17` and `05/01/2027`. Industry tools use the local date and one project-wide date format. Minor but easy to fix, and it matters exactly on deadline nights.

### R9 — A refused modification release contradicts its own message (**P3 — UX/logic mismatch**)

When every pending change is of a hidden kind, the dialog shows "*N further change(s) of kinds not listed **are archived** but not marked or listed*" ([`revision_ui.rs` L181–L183](../src/revision_ui.rs#L181-L183)) while simultaneously disabling the release button with "No listed change since the last release: nothing to document" ([`revision_ui.rs` L202–L206](../src/revision_ui.rs#L202-L206)). The changes cannot in fact be archived — the release is blocked. Either allow a modification release that documents no sheet (archiving the unlisted changes, as the message promises), or reword the message ("would be archived") when the button is disabled. Blocking is defensible — a modification release with nothing documented anywhere is odd — but the two messages currently disagree.

### R10 — Change messages lose information on move/style-only edits (**P4 — list legibility**)

- a moved or restyled text reports as `text 'A' → 'A'` ([`revision.rs` L487](../src/revision.rs#L487)) — the message shows no position or style delta;
- a field that only moved reports "field changed to =X +Y" ([`revision.rs` L502](../src/revision.rs#L502)) although its designation is unchanged;
- a `comp_version`-only change reports "component A → A" ([`revision.rs` L355–L357](../src/revision.rs#L355-L357)).

Each row is correctly categorized, but the reader of the Modification list cannot tell what actually changed. Prefer "text moved" / "text restyled" / "field moved" / "component version 3 → 4" wording.

### R11 — `next_code` suggestion quirks (**P4 — suggestion quality only**)

- the letter branch increments only the **last** letter ([`revision.rs` L605–L613](../src/revision.rs#L605-L613)): `Z` → `AA` is right, but `AZ` → `AAA` (a bijective A…Z, AA, AB… sequence would give `BA`);
- a digit run wider than `u64` hits `parse().unwrap_or(0) + 1` and rolls over to `000…001`, colliding with an early index (probe-confirmed; `index_taken` then refuses, and the UI asks for a typed index).

Neither affects correctness of releases — the index is the user's, uniqueness is enforced ([`revision.rs` L645–L649](../src/revision.rs#L645-L649)) — but they make the *offered* code wrong in long letter-scheme chains.

### R12 — Small accuracy nits (**P4**)

- **Attribute order:** device attributes compare by map equality ([`revision.rs` L364](../src/revision.rs#L364)); re-ordering `attr_order` with unchanged values reports nothing. Usually invisible; visible if an attribute print order is contractual.
- **Project-release sheet list vs snapshot:** `Revision.sheets` for a project release includes report sheets ([`revision.rs` L724](../src/revision.rs#L724)) while `Snapshot::of` excludes them ([`revision.rs` L55](../src/revision.rs#L55)). Harmless (the comparison skips report pages either way) but asymmetric.
- **Cover-sheet register:** the cover's 12-row revision table uses `{revN.*}` = releases documented **on the cover** ([`model.rs` L2016–L2037](../src/model.rs#L2016-L2037), [`revision.rs` L761–L774](../src/revision.rs#L761-L774)). Per-sheet tables showing only the revisions that touched that sheet are normal drawing practice, but a set-level cover register conventionally lists **every** issue of the set; modification releases that did not touch the cover never appear there. The Status window is currently the only whole-set history view. Consider a `{revall.*}` placeholder variant for covers.
- **Modification-list duplication:** one designation change on a three-gate device produces three rows (one per placed symbol, [`revision.rs` L377–L384](../src/revision.rs#L377-L384)) — intentional ("marked on every placed symbol") but can look like triple documentation to a reader.
- **Undo granularity:** every category checkbox takes its own undo checkpoint ([`revision_ui.rs` L59–L91](../src/revision_ui.rs#L59-L91)); ticking "All" is one step, but a custom selection is several.

## Industry-standards assessment

Measured against Zuken E³-style revision management (the module's reference) and common controlled-drawing practice (IEC 82045 / UK consulting "revision table" conventions):

| Practice | Ohmline | Assessment |
|---|---|---|
| Project issue = archived complete state, new index, marks reset | Yes | **Matches** |
| Modification round = compare with last release, document changed sheets only | Yes | **Matches** |
| Per-page revision table lists only revisions that affected the page | Yes | **Matches** (common practice) |
| Modification list: index, date, name, sheet, object, change | Yes | **Matches** |
| User-defined revision codes with enforced uniqueness | Yes | **Matches** |
| Checked-by / approved-by captured per release | Yes | **Matches** |
| Change marks (cloud + index triangle) on changed objects | Yes | **Matches**, but see R3 (replace vs accumulate) |
| Change marks survive until next issue / explicit delete | Replaced each round | **Deviation risk — R3** |
| Revision dates: local date, one format | UTC + free format | **Deviates — R8** |
| Set-level register of all issues on the cover | Cover shows only its own releases | **Partial — R12** |
| Device creation/deletion listed as device changes | Only as symbol rows | **Deviates — R1** |

## Recommendations (priority order)

1. **Before issuing drawings from this module:** fix R1 (device add/delete rows) and R2 (wire-number mark placement); re-run `engine.rs` and add regressions for both.
2. **Decide R3** against your target standard and align code, module doc and the `ChangeMark.index` presentation.
3. Fix R4 (`near` tolerance), R7 (`release` panic), R8 (local date) and R9 (message) — small, contained changes.
4. Carry a `ChangeCat` on `Change` instead of the string contract (R6), improve the R10 messages, and document the R5 geometry-comparison limits in the user help.
5. Extend the tests: two consecutive modification releases (marks/history interplay), a multi-gate wire-number change (R2), a category-hidden device add (R1), and a `Project::release` call with a colliding suggestion (R7). The probe [`tools/rev_audit_probe.py`](../tools/rev_audit_probe.py) can serve as the fixture list.
