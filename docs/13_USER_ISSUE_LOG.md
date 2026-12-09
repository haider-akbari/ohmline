# 13 — User issue log (web app testing)

Issues found while testing the web app (https://haider-akbari.github.io/ohmline/). They are
**logged only**: do not fix them until the user asks for a fix round. Both builds share one
codebase, so a fix applies to the web and desktop apps alike unless a row says otherwise.

Status: **open** → **fixed** (with commit/test) or **won't fix** (with reason).

| # | Area | Reported behaviour | Expected | Status | Notes |
|---|---|---|---|---|---|
| U1 | Sheet: device | Double-clicking a device on the sheet does not open its properties. | Double-click a device opens **Device Properties**. | open | Reverses G11 (which copied E³: double-click only selects). User decision 2026-12-09 overrides G11. `input.rs` |
| U2 | Sheets tree | The whole project cannot be selected in the Sheets pane to edit properties shared by all sheets. | Select the project (or several sheets), right-click, and edit common title-block fields (Drawn by, Checked by, etc.) for all sheets at once. | open | `trees.rs` sheet context menu, title-block fields |
| U3 | Device Properties | Designation, location (+) and HLA (=) are always shown on the drawing. | A tick box left of each field; unticked hides that text on the drawing. | open | `devprops.rs`, `render.rs` |
| U4 | Device Properties: attributes | Attributes are listed but cannot be shown on the schematic. | A tick box per attribute; ticked attributes are drawn on the schematic next to the device. | open | `devprops.rs`, `render.rs`, saved in the project |
| U5 | Sheet → Devices tree | Ctrl+click on a device does nothing special. | Ctrl+click a device switches the left pane to the **Devices** tab and expands that device's symbol tree. | open | `input.rs`, `trees.rs` |
| U6 | Dialogs | Long dialogs grow past the bottom of the browser window. | Dialogs never exceed the visible window; content that doesn't fit scrolls. | open | `dialog.rs` (shared dialog frame) |
| U7 | Connection tool (web) | Pressing **C** sometimes does not start the connection cursor; after pressing Esc a few times it works. | **C** always starts the connection tool on the first press. | open | Likely keyboard focus or a leftover tool/drag state blocking the shortcut. Reproduce steps still needed. `input.rs` `handle_keys` |
| U8 | Wires | A wire drawn with several clicks moves as separate segments. | Collinear segments with no device between them act as one wire when selected or moved. | open | `model.rs` wire segments, `input.rs` move |
| U9 | Fields | Right-clicking a selected field offers no way to change its colour or line style. | The field context menu (and properties) let you change colour and line style. | open | `input.rs` context menu, field model |
| U10 | Selection | Open wire ends can be selected one at a time but are not picked up by a selection rectangle. | Rubber-band selection includes open wire ends inside the rectangle. | open | `input.rs` frame selection (G56 covered gates, wires, texts, fields, images) |
| U11 | Signal reference | When placing or assigning a signal reference, a slave signal cannot be picked. | Every signal can be chosen, including slave signals. | open | Needs the exact steps (place from the database or assign afterwards). `SignalRef` component kind |
| U12 | Signal reference | Two signal references cannot be connected in parallel. | Two signal references can be wired in parallel to the same net. | open | Check whether the connection tool's collision or net rules refuse it. `input.rs`, `engine.rs` |
