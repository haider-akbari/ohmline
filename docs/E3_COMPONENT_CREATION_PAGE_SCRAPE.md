# E3.series Component Creation — Page-by-Page Workflow Scrape

**Purpose.** This is a workflow-oriented reading of the E3.series online Help pages for the Component Wizard and the directly linked component/symbol authoring workflows. It records what each page says users do, the available branches, dependencies, and where a workflow ends. It is intended to inform Ohmline's component-creation redesign, not to copy E3's UI or imply feature parity.

**Scope and boundary.** The scrape covers every page listed in the E3 Component Wizard chapter index (13 pages), plus the closely connected `Define Component`, `Define Symbol`, dynamic/no-structure and component-modification workflows. It focuses on schematic database components and their symbol structure. E3.panel reusable models, mounts and typed slots are a separate authoring area, cross-referenced to existing Ohmline gap IDs G41/G42/G91; the Component Wizard pages do not define that complete panel-model workflow. This is not a page-by-page scrape of all E3.series help, the whole Database Editor, every dialog, or the entire E3.panel manual.

**Source note.** The linked Zuken documentation was fetched on 2026-12-19. The descriptions below are paraphrased workflow notes; wording, product availability and behavior can vary by E3.series version/licence. Where an E3 page branches into a separate reference page, that dependency is linked rather than silently treated as part of the wizard.

## 1. Component Wizard chapter map

| Page | What the page contributes to the workflow |
|---|---|
| [Component Wizard index](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz.htm) | Enumerates the wizard's common stages and type-specific branches: Overview, Identification, Properties, Standard Device/Terminal, Busbar, Cable, Wire Group, Connector, Subcircuit, Block/Assembly/Connector Pin Terminal Group, Hose/Tube, Complete, and Generate Symbol. |
| [Overview](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-overview.htm) | Gives two entry points in Database Editor: create a new component from the Component column header, or use New on an existing component to base a new one on it. Identification and Properties are common; later pages depend on type. The wizard is preparation for graphical component creation. |

### Common stage A — Identification

[Identification page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz_identification.htm)

1. Select a component type. The listed types are Standard Device, Busbar, Cable, Overbraid, Wire Group, Terminal, Connector, Connector with Inserts, Feed-Through Connector, Subcircuit, Block, Assembly, Hose/Tube, Cavity Part Group and Insert Group.
2. Enter the new component name. E3 rejects a name already present unless the operation explicitly uses another version or marks it old. The help describes a 64-character component/code limit, permits spaces in component and symbol names, and notes a 255-character database-conversion limit.
3. Select version/current-old status and enter version text. The page says a new component defaults to version 1 and that editing a current component can cause it to be marked old.
4. Enter/select the device letter code used in item designations. The field is inactive for Wire Group and Subcircuit.
5. Optionally base the new component on an existing component: select its name/version to use its attributes and structure as the source for later choices.
6. Optionally assign a supply before the Symbol Wizard; the available workflow depends on type, and the field is disabled for several non-electrical/component-group types.
7. For Block only, optionally import block information from `.e3b` or `.csv`. The page describes selective attribute transfer and collision/type restrictions; it is not a general-purpose full-structure import.
8. Continue to Properties.

**State carried forward:** chosen type, identity/version fields, optional base component/version, optional supply and (for Block) import file. The help treats the base component as a source for both properties and structure, not simply as a visual example.

### Common stage B — Properties

[Properties page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-properties.htm)

1. Confirm the component name and version carried from Identification.
2. Define the component's attribute rows. The Name column can use pre-defined database/customer attribute names; the page also describes entering a name in a new row. Attribute-name catalogs are managed separately through Format → Attribute Names.
3. Enter the value/description in Entry. When based on an existing component, its attributes and entries are brought forward and may be changed for the new component.
4. Continue into the type-specific structure page(s). The page links to Standard Device/Terminal, Cable, Wire Group, Connector, Subcircuit, Block/Assembly/Cavity Part Group and the Symbol Generator.

**Important semantic detail:** attributes belong to the component's own data. E3 distinguishes this from a shared component structure: component-specific attributes can remain independent even when structure is reused.

## 2. Type-specific Structure pages

### Standard Device / Terminal

[Standard Device / Terminal Structure page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-standard_device.htm)

The structure page offers three materially different strategies when a base component is available:

1. **Use current structure (read-only here).** The new component points to the existing structure. Structural edits affect every component sharing it. The help distinguishes these shared structure changes from component-local attributes, code letter, table symbol, default template, preview symbol and topology symbol. If accepted, this choice can go directly to save without further structural edits. E3 warns that simultaneous editing of components sharing one structure is restricted.
2. **Make new copy.** Clone the base structure so the new component can be edited independently without changing the base or other users of its structure.
3. **Completely new structure.** Start empty; the new structure must be authored later. This is also the prerequisite for Generate Symbol.

The page previews the resulting structure. A brand-new component only previews its name; a based component previews its constituent parts, such as symbols and model. Choose Generate Symbol only for a completely new structure. Otherwise proceed to Complete.

The page explicitly allows direct-saving a completely new, empty structure to make a dynamic/no-structure component; the follow-on [dynamic component page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/define_dynamic_component.htm) describes the consequential behavior and distinction from a mechanical no-structure component.

### Busbar

[Busbar page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-busbar.htm)

1. Enter the Busbar name, which is used on electrical busbar connections and can encode technical information (the help suggests dimensions/material as useful content).
2. If a Database Editor language is configured, optionally choose a translated text from the Translation Table.
3. Select the database Model used by the busbar. A base busbar pre-populates its model; model selection can be changed only when creating a completely new busbar.
4. Continue to Complete.

This is a distinct busbar identity/model workflow, not an ordinary standard device with a differently named symbol.

### Cable / Overbraid

[Cable Structure page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-cable.htm)

1. Choose among shared current structure, independent copy, or completely new structure when a compatible base cable/overbraid is used. The page explains the same shared-versus-copy consequence as Standard Device: shared structural edits propagate; a new copy is independent.
2. For a completely new structure, enter the number of conductors. It is shown when the component sheet opens.
3. Review the preview, which may include cable shields/conductors when based on an existing cable.
4. Continue to Complete. There is no extra wizard page for this type.

### Wire Group

[Wire Group page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz_wire-group.htm)

1. Define each wire row's name. For translated conductor names, use F2 and the Translation Table; language configuration determines display/validation language. The page lists forbidden characters and disallows blanks in wire names.
2. Select its cross-section from the database list.
3. Optionally define outer diameter. The page documents downstream uses including duct-fill calculation and 3D/STEP/export/API behavior; when no diameter is stored, cross-section plus insulation factor is used.
4. Select color from the Database Editor's wire-color/material definitions.
5. Use the row context menu to Add Wire or Remove Wire. A based wire group starts with its existing wires and their values, editable in the new group.
6. Continue to Complete; the page states this is the last wizard step.

### Connector / Connector with Inserts / Feed-through Connector

[Connector page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-connector.htm) contains several substeps, then Complete.

**Connector Structure substep**

1. Choose shared current structure, independent copy, or completely new structure if based on another connector.
2. For a new structure, configure pin count for a normal connector or connector-with-inserts. A no-pin connector is automatically treated as a Cavity Plug, has significant placement/model restrictions and cannot gain pins later; it is used from the device tree rather than placed directly on a drawing sheet.
3. For a new Feed-through connector, define the number of symbols/pin representations.
4. Select the Connector symbol for normal/feed-through connector types from symbols typed as Connector.
5. For Connector with Inserts, optionally select the default insert.
6. For a normal Connector, select a Block symbol typed as Block Connector. The page says that dragging a connector across a block border changes it to this symbol; without it the connector cannot be assigned to a block.

**Connector Views substep**

Define additional connector view symbols for normal and feed-through connectors. The help says this view choice is not available for connector-with-inserts.

**Connector Master substep**

Choose the master/documentation symbol representing the connector in preview and the drawing. This applies to all connector types; it can be deferred and defined later. When based on an existing connector, its master is inherited and editable only when the new structure is independent (copy or completely new).

The page then directs readers to the separate [Connector Symbol Definition](https://www.zuken.com/doc/e3/series/en/Content/reference/database/symbols/define_connector.htm) and [special connector types](https://www.zuken.com/doc/e3/series/en/Content/reference/database/connectors/general_info_conn_with_inserts_feed-through.htm) references, then Complete.

**Connected specialized workflows:**

- [Connector symbol definition](https://www.zuken.com/doc/e3/series/en/Content/reference/database/symbols/define_connector.htm) differentiates electrical connector symbols, block symbols, additional connector views and a documentation/master symbol. It specifies mating-connector definitions in Component Properties and orientation/origin/pin-side conventions so paired connectors align and rotate correctly. Connector views can be multi-pin or single-pin/table-style representations.
- [Connector with inserts / feed-through overview](https://www.zuken.com/doc/e3/series/en/Content/reference/database/connectors/general_info_conn_with_inserts_feed-through.htm) says connector cavities can accept different insert types and pin counts, while feed-through connectors model internally connected pin groups usable from both sides. Feed-through connectors cannot be placed on blocks.

### Subcircuit

[Subcircuit page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-sub-circuit.htm)

1. Prerequisite: create and export a drawing as an `.e3p` subcircuit file.
2. Select that file in the Subcircuit field/file picker. A component based on another subcircuit starts with the prior file and allows it to be changed.
3. The page describes the default CDB location and says alternate storage depends on E3 installation/registry configuration.
4. Continue to Complete; there is no further structure dialog.

### Block / Assembly / Connector Pin Terminal Group (Cavity Part Group)

[Block/Assembly/Connector Pin Terminal Group page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz_block_assembly.htm)

Identification and Properties are the wizard portion. The page deliberately sends the user to the component sheet for the actual work: graphical modification, assembly element definition, or definition of the individual cavity parts in the group. Finish the wizard, then complete those structures graphically. The page does not describe a simplified field-based structure editor.

### Hose / Tube

[Hose/Tube page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz_hose_tube.htm)

1. Select fluid subtype Hose or Tube.
2. Select the inner diameter from values already defined in the database.
3. Set outer diameter; E3 uses it in duct-fill and 3D/STEP/API calculations.
4. Choose material from the Database Editor's wire color / hose-tube material catalog.
5. Continue to Complete.

This is a fluid/physical data flow, not a schematic pin/symbol structure flow.

## 3. Symbol Generator branch

[Generate Symbol page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/com_wiz-generate-symbol.htm)

**Entry condition:** click Generate Symbol from the Standard Device/Terminal Structure page, after choosing a completely new structure.

**Define Symbol Properties substep**

1. Choose an existing model (which carries its pin count) or enter a desired number of pins without a model.
2. Choose whether to generate an ASIC/FPGA symbol; the page says this option is selected by default and results in that symbol type.
3. Continue to Pin Definition.

**Pin Definition substep**

1. Review the generated rectangular symbol and edit each pin's type, signal type, direction/location, displayed pin text, symbol pin name(s), and physical pin name(s).
2. Sort table columns as needed; insert rows, separators, or delete rows via the first-column context menu. Re-index can restore sequential numbering after sorting.
3. Define the symbol name and inspect the preview.
4. Optionally save/load a Symbol Generator `.sgm` definition. Pin-definition imports are documented for Aldec `.csv`, Altera `.fit`, and Zuken `.csv`/`.txt` formats.
5. If the pin set spans multiple symbols, select Next symbol and define another symbol layout.
6. Finish and confirm the prompt to save the generated symbol to the database (the page says it is stored in `<No Class>`), then return to Structure and continue to Complete.

## 4. Completion and downstream authoring

### Complete

[Complete page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/Component_Wizard/comp_wiz-complete.htm)

The final page offers two outcomes:

- **Edit component graphically:** Finish opens a component sheet for changing attributes/structure. Depending on prior choices it is blank (new empty structure), contains generated symbols/model, or contains the copied base structure. The option is disabled for a shared current structure because that structure is read-only through this creation path.
- **Save to database:** write the new component directly, without graphically changing the structure. It can still be edited later from the Database Window's Component tree.

Some type-specific paths do not open a sheet even when a copied structure is selected: the help calls out Wire Group and Subcircuit as direct-save/no-sheet outcomes. A completely new structure saved directly can trigger a confirmation distinguishing a dynamic component from an ordinary component without structure; these are not interchangeable states (see next page).

### Define Component — graphical composition

[Define Component page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/define_component.htm)

E3 defines a component as a physical unit, optionally containing one or several schematic symbols and a model. After choosing graphical editing:

**One-symbol standard device/terminal path**

1. Open the component sheet; grid/rulers and sheet size come from Database Editor component settings.
2. Drag a symbol from Component/Symbol view onto the sheet.
3. Use Pin Assignment to name the symbol pins. The page specifies `$` as the terminal pin name.
4. Set component properties (version/current-old, version text, device letter code, table symbol, attributes) and pin-level mating connector/connector pin-terminal properties as appropriate.
5. Save to Database.

**Multiple-symbol path**

1. Drag the required symbols onto the sheet.
2. Set symbol order with Reorder, Insert or Swap. Reorder assigns increasing order on clicks; Swap exchanges the selected order with the clicked symbol; Insert places at a number and shifts later symbols. The first symbol is used in component-tree preview.
3. Assign pin names.
4. Define Master/Slave relationships using the symbol context/Edit command. Select slave symbols and their display order. A typical component has one master referencing multiple slaves, but the page permits multiple master/slave relationships.
5. Optionally add a model: drag the model to the sheet, name its model pins, then use Schema/Model Pin Assignment to map schematic pins to corresponding physical model pins.
6. Save to Database.

This is why E3 distinguishes reusable symbol authoring from component assembly; the wizard alone does not create all multi-symbol, pin-order, reference or model-mapping behavior.

### Define Symbol — reusable symbol authoring

[Define Symbol page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/symbols/define_symbol.htm)

1. Start a new symbol from the Database Editor's symbol or component context, or use the wizard's Symbol Generator. A symbol sheet is created with origin/grid controlled by Symbol settings.
2. Create graphic objects, set their display order, and optionally reuse another symbol as graphic-only or as a complete symbol including pins/text nodes.
3. Place pins using Node Templates and define pin order with Reorder, Swap or Insert. Set pin text order separately using the corresponding text-order workflow.
4. Set pin-name display mode (number, type/description or location marker). Add user text nodes with a selected text type; group pin-related texts to pins where required, and ungroup to detach.
5. Define symbol type/name/version/version text/attributes in Symbol Properties. Edit text formatting and type/alignment/orientation as required.
6. Set symbol origin and space requirements; save to Database.
7. For special symbols, use type-specific conventions. The page details connector and block-connector symbol orientation/pin-origin rules; connector symbols also require pin-number text grouped to pins. It also describes specialized reference text types for reference symbols.

### Dynamic component vs. component without structure

[Define Component without Structure / Dynamic Components page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/define_dynamic_component.htm)

The wizard's direct-save confirmation is a semantic fork:

- **Dynamic component:** electrically extendable, has a main-data identity but no fixed structure, can be assigned to an existing project device through the device properties' “without structure” option, and can later inherit the structure of that project device. The resulting device can be saved back to the database; the page notes that this overwrites/converts the dynamic definition. Dynamic components use a red icon. Additional Part metadata may also be listed in the BOM. The page distinguishes this workflow from dragging a fully defined catalog component directly into a drawing.
- **Component without structure:** described as a mechanical part with no electrical meaning. It cannot be assigned as a device; it can only be attached as an Additional Part for BOM information. The page shows a green icon.
- Both can later be completed in Database Editor. Blocks have additional save rules for block connectors and functional pin assignments.

### Modify an existing component and manage shared structures

[Modify Component / Wire Group / Connector / Sub-Circuit page](https://www.zuken.com/doc/e3/series/en/Content/reference/database/components/modify_connector.htm)

1. Right-click a database component and choose Edit. Database Editor opens if needed; standard devices/terminals/cables open their component sheet.
2. Modify the structure/properties and invoke Save to Database. If the structure is shared, E3 reports the number of affected components and asks whether to create a new structure for this component or change the shared structure for all.
3. Transfer saved library changes into placed project objects with Update in Project.
4. Wire Group modification is property/tab based; Connector modification is graphical and preserves its established identity. Component/pin properties, mating connectors and connector pin terminals are editable through their property dialogs.
5. Dynamic/no-structure components re-enter the Component Wizard for completion.

This page is essential for understanding the full lifecycle: wizard completion is not the end of editing, and a shared-structure choice has consequences on later edits and on every component using that structure.

## 5. Workflow synthesis: paths through the pages

```text
Database Window: New Component or New-from-existing
  -> Identification
  -> Properties
  -> type branch:
       Standard Device / Terminal -> [shared | copy | new] -> optional Symbol Generator
       Busbar -> busbar name + model
       Cable / Overbraid -> [shared | copy | new] + conductor count for new
       Wire Group -> named wires + cross-section/diameter/color rows
       Connector family -> [shared | copy | new] + pin/symbol counts + views + master
       Subcircuit -> select previously-exported .e3p
       Block / Assembly / cavity group -> complete definition on component sheet
       Hose / Tube -> fluid subtype + physical data
  -> Complete:
       graphical edit -> define symbol(s), pins, order, master/slave, optional model mapping -> save
       direct save -> save now; possible dynamic/no-structure confirmation; edit later if needed
```

## 6. Implications for Ohmline (semantic mapping, not feature claims)

Ohmline's current implementation is deliberately narrower than this E3 wizard:

- The guided path implemented in `src/compedit.rs` exposes Standard Device and Terminal, captures identity/catalog properties, supports empty or **independently copied** same-kind structure, and hands off to graphical editing or direct save.
- E3's **Use current structure** (shared structure with explicit propagation consequences) is not the same as Ohmline's copy. It is not currently represented by the wizard and should not be added as a label-only option.
- E3's types have distinct schemas and save semantics (e.g. Busbar models, wire-group rows, connector mating/view behavior, `.e3p` subcircuits, dynamic-vs-mechanical no-structure, hose/tube dimensions). They should not be mapped onto ordinary `ComponentDef` devices unless Ohmline gains the underlying data model and lifecycle.
- E3 attributes draw from a separately managed attribute-name catalog. Ohmline's wizard currently accepts arbitrary key/value attributes; this is a practical UX simplification, not exact E3 behavior.
- E3's graphical component workflow includes explicit symbol order modes, schema/model pin mapping, multiple masters, and connector-specific authoring. Ohmline has an existing graphical builder with gate/pin and master/slave functionality, but the model and interactions should be compared feature-by-feature before asserting parity.
- The panel side remains distinct. Ohmline already has a 2D panel workflow; E3's reusable panel models and typed slots belong to the existing G41/G42/G91 investigation, not this schematic-component wizard.

## 7. Source-page inventory and crawl limits

Scraped Component Wizard chapter pages: `comp_wiz.htm`, `comp_wiz-overview.htm`, `comp_wiz_identification.htm`, `comp_wiz-properties.htm`, `comp_wiz-standard_device.htm`, `comp_wiz-busbar.htm`, `comp_wiz-cable.htm`, `comp_wiz_wire-group.htm`, `comp_wiz-connector.htm` (both content chunks), `comp_wiz-sub-circuit.htm`, `comp_wiz_block_assembly.htm`, `comp_wiz_hose_tube.htm`, `comp_wiz-complete.htm`, `com_wiz-generate-symbol.htm`.

Follow-on pages reviewed: `define_component.htm` (both chunks), `define_symbol.htm` (both chunks), `define_dynamic_component.htm`, `modify_connector.htm`, `define_connector.htm`, and `general_info_conn_with_inserts_feed-through.htm`.

Not fully scraped here: all Dialog Reference target pages, the entire Database Editor settings/manual, every symbol subtype reference, all model/slot/mount/plate definition pages for E3.panel, and all linked project-side placement/update workflows. Those are a separate crawl and should be appended as page-by-page records if the requested scope expands beyond component creation.
