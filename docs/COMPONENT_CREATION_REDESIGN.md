# Component Creation Redesign — E3.series-informed

## Problem

Ohmline's previous `+ New` control immediately created a generic, blank `ComponentDef` named `NEW-COMPONENT` and placed the user in a complex canvas. It did not ask what was being created, gather identity/catalog properties, explain the structure choices, or make the next step clear. The user had to infer that a component is built from symbol gates and pins.

## E3 reference model

The E3 Component Wizard separates creation into:

1. **Identification** — type, name, device letter code, version, and optional base component.
2. **Properties** — component attributes and catalog metadata.
3. **Structure** — retain/use an existing structure, copy it, create a new structure, and (for supported types) generate a symbol.
4. **Complete** — either open the graphical component sheet or save directly to the database.

For standard devices and terminals, E3's graphical component editor places symbols, assigns pin names/numbers, defines symbol order, and sets master/slave cross-reference relationships. The wizard branches to different structure flows for cables, connectors, blocks, assemblies, subcircuits, busbars, etc.

Reference pages: [Wizard overview](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-overview.htm), [Identification](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz_identification.htm), [Properties](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-properties.htm), [Standard Device / Terminal](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-standard_device.htm), [Complete](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-complete.htm), [Defining Components](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/define_component.htm).

For the detailed, page-by-page E3 workflow capture—including all type branches and downstream symbol/component authoring—see [`E3_COMPONENT_CREATION_PAGE_SCRAPE.md`](E3_COMPONENT_CREATION_PAGE_SCRAPE.md).

## Redesigned Ohmline flow

The Component Builder's `+ New component…` now opens a guided five-step workflow in place of dropping the user directly into an empty canvas:

1. **Type:** currently-supported Standard Device or Terminal; unsupported E3 types are named but not offered as fake, partially-working choices.
2. **Identification:** unique component name and device letter code. Ohmline assigns the next version on save; revisions use the existing **Save Version** workflow.
3. **Properties:** description, part number, supplier, price, library classification, and optional component attributes.
4. **Structure:** start blank or copy pins, symbol gates and assembly parts from a same-kind base component. The copy is independent; it is not a shared structure. Existing graphical editing then supports pin maps and ordered master/slave relations.
5. **Complete:** **Finish & edit graphically** opens the existing builder, or **Save directly to library** stores the component immediately. Ohmline currently saves an empty component definition; unlike E3, it does not distinguish dynamic electrical components from mechanical components without structure.

The workflow validates a non-empty, unused name and requires a base component when copy-structure is selected. Cancel discards the wizard draft. The existing builder, symbol editor, undo/redo, save-version and update-project behavior remain in place.

## Deliberate Ohmline/E3 differences

- Ohmline currently models `Device`, `Terminal`, and specialized `SignalRef` component kinds. The general wizard exposes only Device and Terminal; signal references remain on their specialized creation path.
- E3 component structures include database-shared structure revisions, models, connectors, cables, buses, and other module-specific types. Ohmline's current component model does not represent those concepts as equivalent wizard flows, so they are not simulated by mapping them onto ordinary devices.
- This is the **schematic component** creator, not the panel-hardware editor. Ohmline already provides 2D panel plates, rails, ducts, device placement, routing and fit checks in **Add-ons ▸ Panel**; reusable E3 mounting models/typed slots remain a distinct partial-parity area tracked by **G41/G42/G91** in the existing gap register. This wizard intentionally does not pretend a schematic component is a panel model.
- Ohmline assigns library versions automatically. It does not currently store E3's separate per-version text/status workflow; revisions remain handled by `Library::save_component_version`.
- The base-structure copy is a local clone of available Ohmline pins/gates/assembly parts. It does not imply E3's shared-structure behavior.

## Acceptance checks

- A new component cannot advance with an empty or already-used name.
- Standard Device and Terminal produce the correct `CompKind` and default letter-code (`K` / `X`), editable by the user.
- Properties and attributes survive through either completion path.
- Blank structure results in no gates/pins; copied structure matches a same-kind base but can be edited independently.
- Graphical completion enters the existing component canvas without saving unexpectedly.
- Direct completion saves a new library version and returns through the existing save action.
- Cancel leaves the current library and component draft unchanged.
- Existing duplicate/revision flows, symbol editor, and component update tests continue to pass.

**Verification:** implementation is source-level in `src/compedit.rs` and `src/editor.rs`. `cargo test --bins --examples` still needs to be run when the Rust toolchain is available; `cargo` was unavailable in this environment at the time of this change.
