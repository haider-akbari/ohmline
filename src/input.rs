//! Drafting input: mouse on the sheet and the keyboard commands.
//!
//! The keys follow the reference product's default shortcut table (accelerator table 2001 in
//! E3.series.exe, read from its resources; defaults in `keymap::Cmd::defaults`, mappable by the user).

use crate::app::*;
use crate::geom::*;
use crate::model::*;
use crate::render::{self, Pen, Rgb};
use eframe::egui::{self, Key, Rect, Stroke};

const BLUE: Rgb = [0, 90, 200];
const SEL: Rgb = [230, 110, 0];

/// Current-sheet objects taking part in a command (G79).  Unlike `sel`, this
/// includes every typed extra selection and excludes stale/other-sheet IDs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SelectionSnapshot {
    pub(crate) gates: Vec<Id>,
    pub(crate) wires: Vec<Id>,
    pub(crate) texts: Vec<Id>,
    pub(crate) fields: Vec<Id>,
    pub(crate) images: Vec<Id>,
    pub(crate) shapes: Vec<Id>,
    pub(crate) labels: Vec<(Id, u32)>,
    pub(crate) frame_attrs: Vec<usize>,
}

impl SelectionSnapshot {
    pub(crate) fn len(&self) -> usize {
        self.gates.len() + self.wires.len() + self.texts.len() + self.fields.len() + self.images.len() + self.shapes.len() + self.labels.len() + self.frame_attrs.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Gate-only commands must not silently drop another selected object type.
    pub(crate) fn gates_only(&self) -> bool {
        !self.gates.is_empty() && self.len() == self.gates.len()
    }

    pub(crate) fn fields_only(&self) -> bool {
        !self.fields.is_empty() && self.len() == self.fields.len()
    }

    pub(crate) fn layered_only(&self) -> bool {
        !self.is_empty() && self.len() == self.shapes.len() + self.images.len()
    }

    pub(crate) fn deletable(&self) -> bool {
        !self.is_empty() && self.frame_attrs.is_empty()
    }

    /// The one valid selected object, independent of a stale primary `sel` ID.
    pub(crate) fn single(&self) -> Option<Sel> {
        if self.len() != 1 {
            return None;
        }
        if let Some(id) = self.gates.first() {
            Some(Sel::Gate(*id))
        } else if let Some(id) = self.wires.first() {
            Some(Sel::Wire(*id))
        } else if let Some(id) = self.texts.first() {
            Some(Sel::Text(*id))
        } else if let Some(id) = self.fields.first() {
            Some(Sel::Field(*id))
        } else if let Some(id) = self.images.first() {
            Some(Sel::Image(*id))
        } else if let Some(id) = self.shapes.first() {
            Some(Sel::Shape(*id))
        } else if let Some((gid, slot)) = self.labels.first() {
            Some(Sel::Label(*gid, *slot))
        } else {
            self.frame_attrs.first().copied().map(Sel::FrameAttr)
        }
    }

    pub(crate) fn single_gate(&self) -> bool {
        matches!(self.single(), Some(Sel::Gate(_)))
    }

    /// Objects for which the existing move interaction has an anchor and a handler.
    pub(crate) fn movable(&self) -> bool {
        !self.is_empty() && self.labels.is_empty() && self.frame_attrs.is_empty()
    }

    /// Signal highlighting accepts electrical objects only; a mixed text/shape selection is
    /// refused by the handler instead of being partially ignored.
    pub(crate) fn signal_objects_only(&self) -> bool {
        !self.is_empty() && self.len() == self.gates.len() + self.wires.len()
    }

    fn normalized(mut self) -> Self {
        // Keep the primary object first: clipboard anchoring and cut_gate assignment rely on
        // the snapshot and the typed selection vectors having the same order.
        fn dedup<T: Copy + Ord>(values: &mut Vec<T>) {
            let mut seen = std::collections::BTreeSet::new();
            values.retain(|value| seen.insert(*value));
        }
        dedup(&mut self.gates);
        dedup(&mut self.wires);
        dedup(&mut self.texts);
        dedup(&mut self.fields);
        dedup(&mut self.images);
        dedup(&mut self.shapes);
        dedup(&mut self.labels);
        dedup(&mut self.frame_attrs);
        self
    }

    fn all_on_sheet(p: &Project, sheet: Id) -> Self {
        Self {
            gates: p.gates.values().filter(|g| g.sheet == Some(sheet)).map(|g| g.id).collect(),
            wires: p.wires.values().filter(|w| w.sheet == sheet).map(|w| w.id).collect(),
            texts: p.texts.values().filter(|t| t.sheet == sheet).map(|t| t.id).collect(),
            fields: p.fields.values().filter(|f| f.sheet == sheet).map(|f| f.id).collect(),
            images: p.images.values().filter(|im| im.sheet == sheet).map(|im| im.id).collect(),
            shapes: p.shapes.values().filter(|s| s.sheet == sheet).map(|s| s.id).collect(),
            labels: vec![],
            frame_attrs: vec![],
        }
        .normalized()
    }
}

impl App {
    // ───────────── keyboard ─────────────

    pub(crate) fn handle_keys(&mut self, ctx: &egui::Context) {
        // after a copy or cut, put a note in the system clipboard too: the window system only
        // reports Ctrl+V when the clipboard holds text
        if std::mem::take(&mut self.clip_sys) {
            let names: Vec<String> = self.clipboard.iter().filter_map(|c| self.project.devices.get(&c.dev_key).map(|d| self.project.designation(d))).collect();
            ctx.copy_text(format!("Ohmline symbols: {}", names.join(", ")));
        }
        // the same for the tree clipboard (G117)
        if std::mem::take(&mut self.tree_clip_sys) {
            let text = match &self.tree_clip {
                Some(crate::trees::TreeClip::Sheets { ids, .. }) => format!("Ohmline sheets: {}", ids.iter().filter_map(|id| self.project.sheet(*id).map(|s| s.name.clone())).collect::<Vec<_>>().join(", ")),
                Some(crate::trees::TreeClip::Devices { ids, .. }) => format!("Ohmline devices: {}", ids.iter().filter_map(|id| self.project.devices.get(id).map(|d| self.project.designation(d))).collect::<Vec<_>>().join(", ")),
                None => String::new(),
            };
            ctx.copy_text(text);
        }
        // U7: only a focused text field takes the keys. A button, check box or combo box that
        // was clicked last keeps egui's keyboard focus, and used to swallow C, R, Del… until
        // Esc cleared it.
        if ctx.text_edit_focused() || self.key_capture.is_some() {
            return;
        }
        if ctx.input(|i| i.modifiers.command && !i.modifiers.shift && !i.modifiers.alt && i.key_pressed(Key::K)) {
            self.show_cmd_palette = !self.show_cmd_palette;
            if self.show_cmd_palette {
                self.cmd_palette_query.clear();
            }
            return;
        }
        // W3: while a dialog is open, the drawing takes keys only after it was clicked again;
        // a dialog that just opened takes them, so Del, R or C never act on the sheet behind it
        let (dlg_open, dlg_new) = crate::dialog::dialog_state(ctx);
        if dlg_new {
            self.canvas_focus = false;
        }
        let press = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
        if let Some(pos) = press {
            let on_canvas = self.canvas_rect.contains(pos) && ctx.layer_id_at(pos).map(|l| l.order == egui::Order::Background).unwrap_or(true);
            self.canvas_focus = on_canvas;
            self.tree_focus = self.tree_rect.contains(pos);
        }
        if dlg_open && !self.canvas_focus {
            return;
        }
        let m = ctx.input(|i| i.modifiers);
        let plain = !m.command && !m.shift && !m.alt;
        let p = |key: Key| ctx.input(|i| i.key_pressed(key));
        let k = |key: Key| plain && p(key);
        // the window system turns Ctrl+C / Ctrl+X / Ctrl+V into clipboard events, not key presses
        let (ev_copy, ev_cut, ev_paste) = ctx.input(|i| {
            (
                i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                i.events.iter().any(|e| matches!(e, egui::Event::Cut)),
                i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
            )
        });
        // B8: with the focus in a tree, cut / copy / paste are for the tree, never the drawing
        if (ev_cut || ev_copy || ev_paste) && self.tree_focus {
            // G117 / G132: the tree's own clipboard (sheets, devices)
            if ev_paste {
                self.tree_paste();
            } else {
                self.tree_copy(ev_cut);
            }
            return;
        }
        if ev_cut {
            if self.cut_selection() {
                self.clip_sys = true;
            }
            return;
        }
        if ev_copy {
            if self.copy_selection() {
                self.clip_sys = true;
            }
            return;
        }
        if ev_paste {
            self.start_paste();
            return;
        }

        // a key being mapped in the shortcuts window starts nothing
        if self.key_capture.is_some() {
            return;
        }
        if p(Key::Escape) {
            self.abort();
            return;
        }
        let has_sheet = self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some();
        let km = crate::keymap::get();
        let cmd = crate::keymap::pressed_key(ctx).and_then(|(key, m)| km.command_for(key, m));
        if let Some(cmd) = cmd {
            self.run_key_cmd(cmd, has_sheet, ctx);
        } else if has_sheet {
            let g = self.project.settings.grid_mm;
            let dir = if k(Key::ArrowLeft) {
                Some([-g, 0.0])
            } else if k(Key::ArrowRight) {
                Some([g, 0.0])
            } else if k(Key::ArrowUp) {
                Some([0.0, -g])
            } else if k(Key::ArrowDown) {
                Some([0.0, g])
            } else {
                None
            };
            if let Some(d) = dir {
                if let Some(anchor) = self.selection_anchor() {
                    self.begin_move(anchor, false);
                    self.move_to([anchor[0] + d[0], anchor[1] + d[1]]);
                    self.end_move(true);
                }
            }
        }
    }

    /// Start a keyboard command (keys from the key map).
    pub(crate) fn run_key_cmd(&mut self, cmd: crate::keymap::Cmd, has_sheet: bool, ctx: &egui::Context) {
        use crate::keymap::Cmd;
        match cmd {
            Cmd::New => self.file_cmd(crate::app::FileAct::New, ctx),
            Cmd::Open => self.file_cmd(crate::app::FileAct::Open, ctx),
            Cmd::Save => self.save(false),
            Cmd::SaveAs => self.save(true),
            Cmd::CloseSheet if has_sheet => self.close_sheet(self.cur_sheet),
            Cmd::Print => self.print_dialog(),
            Cmd::Undo => self.do_undo(),
            Cmd::Redo => self.do_redo(),
            Cmd::SelectAll if has_sheet => self.select_all(),
            // B8: with the focus in a tree these keys are for the tree, never the drawing
            Cmd::Delete if self.tree_focus => {
                self.tree_delete_key();
            }
            Cmd::Copy | Cmd::Cut if self.tree_focus => {
                self.tree_copy(cmd == Cmd::Cut);
            }
            Cmd::Paste if self.tree_focus => self.tree_paste(),
            Cmd::Duplicate if self.tree_focus => {
                if self.tree_copy(false) {
                    self.tree_paste();
                }
            }
            Cmd::Copy if has_sheet => {
                self.copy_selection();
            }
            Cmd::Cut if has_sheet => {
                self.cut_selection();
            }
            Cmd::Paste if has_sheet => self.start_paste(),
            Cmd::PasteExtended if has_sheet => self.open_paste_extended(),
            Cmd::Duplicate if has_sheet => {
                if self.copy_selection() {
                    self.start_paste();
                }
            }
            Cmd::FollowMove if has_sheet => self.start_follow_move(),
            Cmd::RotationDialog if has_sheet => {
                if self.selection_snapshot().single_gate() {
                    self.show_rotdlg = true;
                } else {
                    self.log("I - Rotation / Mirroring requires exactly one selected symbol");
                }
            }
            Cmd::Connect if has_sheet => self.tool = Tool::Wire(vec![]),
            Cmd::BatchConnect if has_sheet => self.tool = Tool::BatchWire { start: None, pins: vec![], pts: vec![] },
            Cmd::WireCorner => match &mut self.tool {
                Tool::Wire(_) | Tool::BatchWire { .. } => self.wire_vfirst = !self.wire_vfirst,
                _ => {}
            },
            Cmd::WireBack => match &mut self.tool {
                Tool::Wire(pts) | Tool::BatchWire { pts, .. } | Tool::Shape { pts, .. } => {
                    pts.pop();
                }
                _ => {}
            },
            Cmd::PlaceLast if has_sheet => {
                if let Some((n, v)) = self.last_comp.clone() {
                    self.start_place_comp(&n, v);
                } else {
                    self.log("I - No symbol placed yet");
                }
            }
            Cmd::Rotate if has_sheet => self.orient(rot_next),
            Cmd::MirrorX if has_sheet => self.orient(mirror_x),
            Cmd::MirrorY if has_sheet => self.orient(mirror_y),
            Cmd::Text if has_sheet => self.tool = Tool::Text,
            Cmd::SnapMove => {
                self.snap_move = !self.snap_move;
                self.log(format!("I - Snap move mode {}", if self.snap_move { "on" } else { "off" }));
            }
            Cmd::Delete if has_sheet => self.delete_selected(),
            Cmd::Fit if has_sheet => self.need_fit = true,
            Cmd::ZoomWindow if has_sheet => self.tool = Tool::Zoom { start: None },
            Cmd::AdjustZoom if has_sheet => self.adjust_zoom(),
            Cmd::ZoomIn if has_sheet => self.zoom_by(1.25),
            Cmd::ZoomOut if has_sheet => self.zoom_by(0.8),
            Cmd::SelectNext if has_sheet => self.select_next(),
            Cmd::InputCoordinates if has_sheet => {
                if let Some(mm) = self.mouse_mm {
                    let g = self.project.settings.grid_mm;
                    self.coord = [snap(mm[0], g), snap(mm[1], g)];
                }
                self.show_coords = true;
            }
            Cmd::Settings => {
                self.checkpoint();
                self.props = Some(Props::Project);
            }
            // F2 in the Sheets or Devices tree: rename the picked item there
            Cmd::Properties if self.tree_focus && self.start_tree_rename(ctx) => {}
            // F2 on a text: edit it where it stands; on anything else: its properties
            Cmd::Properties if has_sheet => match self.selection_snapshot().single().and_then(crate::textedit::TextTarget::of) {
                Some(tg) => self.start_inline_edit(tg),
                None => self.open_props_for_sel(),
            },
            Cmd::Search => self.show_search = true,
            Cmd::Replace => self.show_replace = true,
            Cmd::ChangeSignals if has_sheet => self.open_change_signals(),
            Cmd::ResetHighlight => self.clear_highlight(),
            Cmd::Refresh => {
                self.project.touch();
                self.refresh();
                self.log("I - Refreshed: connectivity, references and checks recalculated");
            }
            Cmd::HighlightSignal if has_sheet => self.highlight_selected_signal(),
            Cmd::FullScreen => {
                self.toggle_fullscreen(ctx);
            }
            Cmd::FocusDrawing => self.toggle_focus_drawing(),
            Cmd::Shortcuts => self.show_keys = true,
            Cmd::PrevSheet => self.step_sheet(-1),
            Cmd::NextSheet => self.step_sheet(1),
            Cmd::FirstSheet => {
                if let Some(s) = self.project.sheets.first().map(|s| s.id) {
                    self.goto_sheet(s);
                }
            }
            Cmd::LastSheet => {
                if let Some(s) = self.project.sheets.last().map(|s| s.id) {
                    self.goto_sheet(s);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn abort(&mut self) {
        self.place_queue.clear();
        self.status_note = None;
        // the snapshots keep their own revision: a project that was saved stays saved, and the
        // derived data (made for a later revision) is rebuilt
        if let Some(wd) = self.wdrag.take() {
            self.project = wd.before;
        }
        if let Some(d) = self.drag.take() {
            if d.follow {
                self.project = d.before;
            }
        }
        if let Tool::Wire(pts) = &self.tool {
            if !pts.is_empty() {
                self.tool = Tool::Wire(vec![]);
                return;
            }
        }
        if let Tool::Shape { kind, pts } = &self.tool {
            if !pts.is_empty() {
                self.tool = Tool::Shape { kind: *kind, pts: vec![] };
                return;
            }
        }
        if let Tool::BatchWire { start, pins, .. } = &self.tool {
            if start.is_some() || !pins.is_empty() {
                self.tool = Tool::BatchWire { start: None, pins: vec![], pts: vec![] };
                return;
            }
        }
        self.rubber = None;
        self.tool = Tool::Select;
    }

    /// R / X / Y: act on the symbol being placed, else on the selected symbol.
    pub(crate) fn orient(&mut self, f: fn(u8) -> u8) {
        match &mut self.tool {
            Tool::PlaceComp { rot, .. } | Tool::PlaceGate { rot, .. } | Tool::PlaceTerminal { rot, .. } => *rot = f(*rot),
            Tool::Paste { items } => {
                for it in items.iter_mut() {
                    let p = xform([it.dx, it.dy], f(0), [0.0, 0.0]);
                    it.dx = p[0];
                    it.dy = p[1];
                    it.rot = f(it.rot);
                }
                // the copied connections turn with the symbols, so the pins stay connected (G30)
                for cw in self.paste_wires.iter_mut() {
                    cw.a = xform(cw.a, f(0), [0.0, 0.0]);
                    cw.b = xform(cw.b, f(0), [0.0, 0.0]);
                }
            }
            _ => self.reorient_selected(f),
        }
    }

    pub(crate) fn set_orientation(&mut self, rot: u8) {
        if !self.selection_snapshot().single_gate() {
            self.log("I - Rotation / Mirroring requires exactly one selected symbol");
            return;
        }
        // Apply the absolute look directly. Replaying quarter-turns used to create several
        // undo checkpoints and could apply the primary gate's delta to a different multi-selection.
        self.reorient_selected_with(|_| rot);
    }

    pub(crate) fn clear_highlight(&mut self) {
        self.hi_nets.clear();
        self.hi_gates.clear();
    }

    pub(crate) fn set_signal_highlight_member(&mut self, potential: usize, on: bool) {
        if on {
            self.hi_nets.insert(potential);
        } else {
            self.hi_nets.remove(&potential);
        }
    }

    pub(crate) fn toggle_signal_highlight_member(&mut self, potential: usize) {
        if !self.hi_nets.remove(&potential) {
            self.hi_nets.insert(potential);
        }
    }

    /// Highlight every placed symbol belonging to every selected gate's device (G79).
    pub(crate) fn highlight_selected_devices(&mut self) {
        let selection = self.selection_snapshot();
        if !selection.gates_only() {
            self.log("W - Highlight all symbols requires a selection of symbols only");
            return;
        }
        let mut highlighted = vec![];
        for gid in &selection.gates {
            if let Some(device) = self.project.gates.get(gid).map(|g| g.device) {
                highlighted.extend(self.project.device_gates(device).iter().filter(|g| g.sheet.is_some()).map(|g| g.id));
            }
        }
        highlighted.sort_unstable();
        highlighted.dedup();
        let n = highlighted.len();
        self.hi_gates = highlighted;
        self.log(format!("I - {n} symbols highlighted for {} selected symbol(s) (Shift+F3 resets)", selection.gates.len()));
    }

    fn signal_nets(&self, gates: &[Id], wires: &[Id]) -> std::collections::BTreeSet<usize> {
        let mut nets = std::collections::BTreeSet::new();
        for wid in wires {
            if let Some(potential) = self.derived.wirenet_of_wire.get(wid).and_then(|k| self.derived.wirenets.get(*k)).map(|net| net.potential) {
                nets.insert(potential);
            }
        }
        for (index, pin) in self.derived.pins.iter().enumerate() {
            // An unconnected pin has no conductor logic to reveal. In particular, do not turn
            // a selected device-tag label into a highlight of every potential on its symbol.
            if gates.contains(&pin.gate) && self.derived.pin_connected.get(index).copied().unwrap_or(false) {
                if let Some(k) = self.derived.pot_of_pin.get(index).copied() {
                    nets.insert(k);
                }
            }
        }
        nets
    }

    fn set_signal_highlight(&mut self, nets: std::collections::BTreeSet<usize>) {
        self.hi_nets = nets;
        if self.hi_nets.is_empty() {
            self.log("I - No connected signal in the selection to highlight");
        } else if self.hi_nets.len() == 1 {
            let k = *self.hi_nets.first().unwrap();
            let signal = self.derived.potentials[k].signal.clone();
            self.log(format!("I - Signal {signal} highlighted (Shift+F3 resets)"));
        } else {
            let n = self.hi_nets.len();
            self.log(format!("I - {n} signals highlighted (Shift+F3 resets)"));
        }
    }

    /// Highlight every connected potential touched by the current electrical selection.
    pub(crate) fn highlight_selected_signal(&mut self) {
        let selection = self.selection_snapshot();
        if !selection.signal_objects_only() {
            self.log("W - Highlight Signal requires symbols and/or connections only");
            return;
        }
        let nets = self.signal_nets(&selection.gates, &selection.wires);
        self.set_signal_highlight(nets);
    }

    /// Tree commands can name placed gates on several sheets; unlike the canvas snapshot,
    /// their explicit IDs must not be filtered down to the sheet being revealed.
    pub(crate) fn highlight_gate_signals(&mut self, gates: &[Id]) {
        let nets = self.signal_nets(gates, &[]);
        self.set_signal_highlight(nets);
    }

    pub(crate) fn select_all(&mut self) {
        if self.cur_sheet == 0 {
            return;
        }
        let mut gates: Vec<Id> = self.project.gates.values().filter(|g| g.sheet == Some(self.cur_sheet)).map(|g| g.id).collect();
        gates.sort();
        let mut wires: Vec<Id> = self.project.wires.values().filter(|w| w.sheet == self.cur_sheet).map(|w| w.id).collect();
        wires.sort();
        let mut texts: Vec<Id> = self.project.texts.values().filter(|t| t.sheet == self.cur_sheet).map(|t| t.id).collect();
        texts.sort();
        let mut fields: Vec<Id> = self.project.fields.values().filter(|f| f.sheet == self.cur_sheet).map(|f| f.id).collect();
        fields.sort();
        let mut images: Vec<Id> = self.project.images.values().filter(|im| im.sheet == self.cur_sheet).map(|im| im.id).collect();
        images.sort();
        let shapes: Vec<Id> = self.project.shapes.values().filter(|s| s.sheet == self.cur_sheet).map(|s| s.id).collect();

        self.clear_selection();
        if let Some(first) = gates.first().copied() {
            self.sel = Some(Sel::Gate(first));
            self.extra_sel = gates[1..].to_vec();
            self.extra_wires = wires.clone();
            self.extra_texts = texts.clone();
            self.extra_fields = fields.clone();
            self.extra_images = images.clone();
        } else if let Some(first) = wires.first().copied() {
            self.sel = Some(Sel::Wire(first));
            self.extra_wires = wires[1..].to_vec();
            self.extra_texts = texts.clone();
            self.extra_fields = fields.clone();
            self.extra_images = images.clone();
        } else if let Some(first) = texts.first().copied() {
            self.sel = Some(Sel::Text(first));
            self.extra_texts = texts[1..].to_vec();
            self.extra_fields = fields.clone();
            self.extra_images = images.clone();
        } else if let Some(first) = fields.first().copied() {
            self.sel = Some(Sel::Field(first));
            self.extra_fields = fields[1..].to_vec();
            self.extra_images = images.clone();
        } else if let Some(first) = images.first().copied() {
            self.sel = Some(Sel::Image(first));
            self.extra_images = images[1..].to_vec();
        }
        // shapes join whatever else is selected
        if self.sel.is_none() {
            if let Some(first) = shapes.first().copied() {
                self.sel = Some(Sel::Shape(first));
                self.extra_shapes = shapes[1..].to_vec();
            }
        } else {
            self.extra_shapes = shapes.clone();
        }
        let total = gates.len() + wires.len() + texts.len() + fields.len() + images.len() + shapes.len();
        if total > 0 {
            self.log(format!(
                "I - Selected {} object(s): {} symbol(s), {} connection segment(s), {} text(s), {} field(s), {} image(s)",
                total,
                gates.len(),
                wires.len(),
                texts.len(),
                fields.len(),
                images.len()
            ));
        }
    }

    pub(crate) fn select_next(&mut self) {
        let mut ids: Vec<(i64, i64, Id)> = self
            .project
            .gates
            .values()
            .filter(|g| g.sheet == Some(self.cur_sheet))
            .map(|g| ((g.x * 10.0) as i64, (g.y * 10.0) as i64, g.id))
            .collect();
        ids.sort();
        if ids.is_empty() {
            return;
        }
        let cur = match self.sel {
            Some(Sel::Gate(g)) => ids.iter().position(|x| x.2 == g),
            _ => None,
        };
        let next = cur.map(|i| (i + 1) % ids.len()).unwrap_or(0);
        self.clear_selection();
        self.sel = Some(Sel::Gate(ids[next].2));
    }

    /// One consistent selection view for menu gates and object-scoped commands.
    pub(crate) fn selection_snapshot(&self) -> SelectionSnapshot {
        let (labels, frame_attrs) = match self.sel {
            Some(Sel::Label(g, slot)) => (vec![(g, slot)], vec![]),
            Some(Sel::FrameAttr(index)) => (vec![], vec![index]),
            _ => (vec![], vec![]),
        };
        let mut snapshot = SelectionSnapshot {
            gates: self.selected_gates(),
            wires: self.selected_wires(),
            texts: self.selected_texts(),
            fields: self.selected_fields(),
            images: self.selected_images(),
            shapes: self.selected_shapes(),
            labels,
            frame_attrs,
        }
        .normalized();
        snapshot.labels.retain(|(gid, slot)| {
            self.project.gates.get(gid).filter(|g| g.sheet == Some(self.cur_sheet)).is_some_and(|g| {
                render::gate_texts(&self.project, &self.derived, g).iter().any(|text| text.slot == *slot && text.movable())
            })
        });
        if !snapshot.frame_attrs.is_empty() {
            let hits = self.project.sheet(self.cur_sheet).map(|sheet| render::frame_attr_hits(&self.project, sheet)).unwrap_or_default();
            snapshot.frame_attrs.retain(|index| hits.get(*index).is_some());
        }
        snapshot
    }

    pub(crate) fn selected_gates(&self) -> Vec<Id> {
        let mut v = vec![];
        if let Some(Sel::Gate(g)) = self.sel {
            v.push(g);
        }
        v.extend(self.extra_sel.iter().copied().filter(|g| Some(Sel::Gate(*g)) != self.sel));
        v.retain(|g| self.project.gates.get(g).map(|x| x.sheet == Some(self.cur_sheet)).unwrap_or(false));
        v
    }

    pub(crate) fn selected_wires(&self) -> Vec<Id> {
        let mut v = vec![];
        if let Some(Sel::Wire(w)) = self.sel {
            v.push(w);
        }
        v.extend(self.extra_wires.iter().copied().filter(|w| Some(Sel::Wire(*w)) != self.sel));
        v.retain(|w| self.project.wires.get(w).map(|x| x.sheet == self.cur_sheet).unwrap_or(false));
        v
    }

    pub(crate) fn selected_texts(&self) -> Vec<Id> {
        let mut v = vec![];
        if let Some(Sel::Text(t)) = self.sel {
            v.push(t);
        }
        v.extend(self.extra_texts.iter().copied().filter(|t| Some(Sel::Text(*t)) != self.sel));
        v.retain(|t| self.project.texts.get(t).map(|x| x.sheet == self.cur_sheet).unwrap_or(false));
        v
    }

    pub(crate) fn selected_fields(&self) -> Vec<Id> {
        let mut v = vec![];
        if let Some(Sel::Field(f)) = self.sel {
            v.push(f);
        }
        v.extend(self.extra_fields.iter().copied().filter(|f| Some(Sel::Field(*f)) != self.sel));
        v.retain(|f| self.project.fields.get(f).map(|x| x.sheet == self.cur_sheet).unwrap_or(false));
        v
    }

    pub(crate) fn selected_images(&self) -> Vec<Id> {
        let mut v = vec![];
        if let Some(Sel::Image(i)) = self.sel {
            v.push(i);
        }
        v.extend(self.extra_images.iter().copied().filter(|i| Some(Sel::Image(*i)) != self.sel));
        v.retain(|i| self.project.images.get(i).map(|x| x.sheet == self.cur_sheet).unwrap_or(false));
        v
    }

    pub(crate) fn selected_shapes(&self) -> Vec<Id> {
        let mut v = vec![];
        if let Some(Sel::Shape(i)) = self.sel {
            v.push(i);
        }
        v.extend(self.extra_shapes.iter().copied().filter(|i| Some(Sel::Shape(*i)) != self.sel));
        v.retain(|i| self.project.shapes.get(i).map(|x| x.sheet == self.cur_sheet).unwrap_or(false));
        v
    }

    pub(crate) fn is_in_selection(&self, s: Sel) -> bool {
        if self.sel == Some(s) {
            return true;
        }
        match s {
            Sel::Gate(id) => self.extra_sel.contains(&id),
            Sel::Wire(id) => self.extra_wires.contains(&id),
            Sel::Text(id) => self.extra_texts.contains(&id),
            Sel::Field(id) => self.extra_fields.contains(&id),
            Sel::Image(id) => self.extra_images.contains(&id),
            Sel::Shape(id) => self.extra_shapes.contains(&id),
            Sel::Label(gid, _) => self.sel == Some(Sel::Gate(gid)) || self.extra_sel.contains(&gid),
            Sel::FrameAttr(_) => false,
        }
    }

    pub(crate) fn has_multi_selection(&self) -> bool {
        self.selection_snapshot().len() > 1
    }

    pub(crate) fn selection_anchor(&self) -> Option<[f32; 2]> {
        if let Some(g) = self.selected_gates().first().and_then(|id| self.project.gates.get(id)) {
            return Some([g.x, g.y]);
        }
        if let Some(w) = self.selected_wires().first().and_then(|id| self.project.wires.get(id)) {
            if let Some(n) = self.project.nodes.get(&w.a) {
                return Some([n.x, n.y]);
            }
        }
        if let Some(t) = self.selected_texts().first().and_then(|id| self.project.texts.get(id)) {
            return Some([t.x, t.y]);
        }
        if let Some(f) = self.selected_fields().first().and_then(|id| self.project.fields.get(id)) {
            return Some(f.lo);
        }
        if let Some(im) = self.selected_images().first().and_then(|id| self.project.images.get(id)) {
            return Some([im.x, im.y]);
        }
        if let Some(p) = self.selected_shapes().first().and_then(|id| self.project.shapes.get(id)).and_then(|s| s.pts.first().copied()) {
            return Some(p);
        }
        None
    }

    /// Is there a pin of a signal reference at this point of the current sheet?
    pub(crate) fn signal_ref_pin_at(&self, p: [f32; 2]) -> bool {
        self.derived.pins.iter().any(|pp| {
            pp.sheet == self.cur_sheet
                && dist2(pp.pos, p) < 0.01
                && self.project.devices.get(&pp.device).and_then(|d| self.project.device_comp(d)).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false)
        })
    }

    /// The net (potential) at a point of the current sheet: a pin, a wire node or a point on a wire.
    pub(crate) fn net_at(&self, p: [f32; 2]) -> Option<usize> {
        let d = &self.derived;
        for (i, pp) in d.pins.iter().enumerate() {
            if pp.sheet == self.cur_sheet && dist2(pp.pos, p) < 0.01 {
                return d.pot_of_pin.get(i).copied();
            }
        }
        if let Some(n) = self.project.node_at(self.cur_sheet, p) {
            if let Some(k) = d.pot_of_node.get(&n) {
                return Some(*k);
            }
        }
        for w in self.project.wires.values().filter(|w| w.sheet == self.cur_sheet) {
            let (Some(a), Some(b)) = (self.project.nodes.get(&w.a), self.project.nodes.get(&w.b)) else { continue };
            if point_on_segment(p, [a.x, a.y], [b.x, b.y], 0.05) {
                return d.pot_of_node.get(&w.a).copied();
            }
        }
        None
    }

    /// Edit → Unconnect: cut the connection lines touching the selected symbols' pins.
    /// The bend of a two-leg connection from `a` to `b`: the preferred way round (V toggles
    /// it), or the other way when the preferred one would run through a symbol and the other
    /// would not.
    pub(crate) fn wire_elbow(&self, a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
        let (v, h) = ([a[0], b[1]], [b[0], a[1]]);
        let (first, second) = if self.wire_vfirst { (v, h) } else { (h, v) };
        let blocked = |el: [f32; 2]| self.project.symbol_in_way(self.cur_sheet, a, el).is_some() || self.project.symbol_in_way(self.cur_sheet, el, b).is_some();
        if blocked(first) && !blocked(second) {
            second
        } else {
            first
        }
    }

    /// Unconnect the selected symbols while retaining their pin signal assignments (G76).
    pub(crate) fn unconnect_selected(&mut self) {
        self.unconnect_selected_with_mode(UnconnectMode::KeepSignals);
    }

    /// Unconnect the selected symbols and clear only their explicit pin assignments (G76).
    pub(crate) fn unconnect_delete_selected(&mut self) {
        self.unconnect_selected_with_mode(UnconnectMode::DeleteSignals);
    }

    fn unconnect_selected_with_mode(&mut self, mode: UnconnectMode) {
        let selection = self.selection_snapshot();
        if !selection.gates_only() {
            self.log("I - Unconnect requires a selection of symbols only");
            return;
        }
        let gates = selection.gates;
        if gates.is_empty() {
            return;
        }
        self.checkpoint();
        let n = self.project.unconnect_with_mode(&gates, mode);
        if n == 0 {
            self.cancel_checkpoint();
            self.log("I - No graphical connection to unconnect");
            return;
        }
        // Recompute potentials and automatic references immediately; the next draw must not
        // show the pre-unconnect signal identities (G76).
        self.refresh();
        let action = match mode {
            UnconnectMode::KeepSignals => "Unconnect Keep Signals",
            UnconnectMode::DeleteSignals => "Unconnect Delete Signals",
        };
        self.log(format!("I - {action}: {n} connection segment(s) or kept signal name(s) removed"));
    }

    /// Zoom to every selected object, else to everything drawn on the sheet (J/G79).
    pub(crate) fn adjust_zoom(&mut self) {
        let selection = self.selection_snapshot();
        let has_selection = !selection.is_empty();
        let objects = if has_selection { selection } else { SelectionSnapshot::all_on_sheet(&self.project, self.cur_sheet) };
        let mut lo = [f32::MAX, f32::MAX];
        let mut hi = [f32::MIN, f32::MIN];
        let mut add = |p: [f32; 2]| {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        };
        let mut add_bounds = |a: [f32; 2], b: [f32; 2]| {
            add(a);
            add(b);
        };
        for gid in &objects.gates {
            if let Some((a, b)) = self.project.gates.get(gid).and_then(|g| self.gate_bbox(g)) {
                add_bounds(a, b);
            }
        }
        for wid in &objects.wires {
            if let Some(w) = self.project.wires.get(wid) {
                if let (Some(a), Some(b)) = (self.project.nodes.get(&w.a), self.project.nodes.get(&w.b)) {
                    add_bounds([a.x, a.y], [b.x, b.y]);
                }
            }
        }
        for tid in &objects.texts {
            if let Some(t) = self.project.texts.get(tid) {
                let (a, b) = text_box(&self.project, t);
                add_bounds(a, b);
            }
        }
        for fid in &objects.fields {
            if let Some(f) = self.project.fields.get(fid) {
                add_bounds(f.lo, f.hi);
            }
        }
        for iid in &objects.images {
            if let Some(im) = self.project.images.get(iid) {
                add_bounds([im.x, im.y], [im.x + im.w, im.y + im.h]);
            }
        }
        for sid in &objects.shapes {
            if let Some(s) = self.project.shapes.get(sid) {
                let points = crate::shapes::outline(s).0;
                if !points.is_empty() {
                    let (a, b) = crate::shapes::bbox(&points);
                    add_bounds(a, b);
                }
            }
        }
        for (gid, slot) in &objects.labels {
            if let Some(g) = self.project.gates.get(gid) {
                for text in render::gate_texts(&self.project, &self.derived, g).into_iter().filter(|t| t.slot == *slot) {
                    let (a, b) = text.bbox();
                    add_bounds(a, b);
                }
            }
        }
        if !objects.frame_attrs.is_empty() {
            if let Some(sheet) = self.project.sheet(self.cur_sheet) {
                let hits = render::frame_attr_hits(&self.project, sheet);
                for index in &objects.frame_attrs {
                    if let Some(hit) = hits.get(*index) {
                        add_bounds(hit.lo, hit.hi);
                    }
                }
            }
        }
        if !has_selection {
            for n in self.project.nodes.values().filter(|n| n.sheet == self.cur_sheet) {
                add([n.x, n.y]);
            }
        }
        if lo[0] <= hi[0] && lo[1] <= hi[1] {
            self.zoom_req = Some(([lo[0] - 8.0, lo[1] - 8.0], [hi[0] + 8.0, hi[1] + 8.0]));
        } else {
            self.need_fit = true;
        }
    }

    // ───────────── clipboard ─────────────

    pub(crate) fn copy_selection(&mut self) -> bool {
        let selection = self.selection_snapshot();
        let selection_len = selection.len();
        let ids = selection.gates;
        if ids.is_empty() {
            self.log("I - Select symbols to copy");
            return false;
        }
        if selection_len != ids.len() {
            self.log("W - Copy supports a selection of symbols only; mixed object selections are unchanged");
            return false;
        }
        self.copy_gates(ids, self.sel_frame.clone())
    }

    /// Copy every placed symbol in an invoked project/tree scope (G81), across sheet boundaries.
    pub(crate) fn copy_device_scope(&mut self, scope: ProjectScope) -> bool {
        let devices = scope.device_ids(&self.project);
        let mut gates: Vec<Id> = self
            .project
            .gates
            .values()
            .filter(|g| devices.contains(&g.device) && g.sheet.is_some())
            .map(|g| g.id)
            .collect();
        gates.sort_by_key(|id| {
            self.project.gates.get(id).map(|g| (g.sheet.map(|s| self.project.sheet_index(s)).unwrap_or(usize::MAX), g.device, g.gate_no, g.id)).unwrap_or((usize::MAX, 0, 0, 0))
        });
        if gates.is_empty() {
            self.log("W - Copy scope contains no placed symbols; nothing was copied");
            return false;
        }
        self.copy_gates(gates, None)
    }

    /// Clipboard implementation for an explicit gate list; canvas callers pass their normalized
    /// snapshot, while tree commands pass the invoked device scope (G79/G81).
    pub(crate) fn copy_gates(&mut self, ids: Vec<Id>, frame: Option<([f32; 2], [f32; 2], Vec<Id>)>) -> bool {
        let mut gate_ids = vec![];
        for id in ids {
            if self.project.gates.get(&id).map(|g| g.sheet.is_some()).unwrap_or(false) && !gate_ids.contains(&id) {
                gate_ids.push(id);
            }
        }
        let Some(g0) = gate_ids.first().and_then(|id| self.project.gates.get(id)).cloned() else {
            self.log("W - Copy scope contains no placed symbols; nothing was copied");
            return false;
        };
        let mut items = vec![];
        for gid in &gate_ids {
            let Some(g) = self.project.gates.get(gid) else { continue };
            let Some(d) = self.project.devices.get(&g.device) else { continue };
            items.push(ClipItem {
                dev_key: d.id,
                comp: d.component.clone(),
                version: d.comp_version,
                gate_no: g.gate_no,
                dx: g.x - g0.x,
                dy: g.y - g0.y,
                rot: self.project.gate_look(g),
                function: d.function.clone(),
                hla: d.hla.clone(),
                loc: d.loc.clone(),
                hidden: g.hidden.clone(),
                scale: g.scale,
                cut_gate: None,
            });
        }
        let n = items.len();
        self.clipboard = items;
        // Wires joining the copied symbols go along (G30), gathered on each source sheet.
        let sheets: std::collections::BTreeSet<Id> = gate_ids.iter().filter_map(|id| self.project.gates.get(id).and_then(|g| g.sheet)).collect();
        let mut wires = vec![];
        for sheet in sheets {
            let sheet_gates: Vec<Id> = gate_ids.iter().copied().filter(|id| self.project.gates.get(id).and_then(|g| g.sheet) == Some(sheet)).collect();
            let mut lo = [f32::MAX; 2];
            let mut hi = [f32::MIN; 2];
            for gid in &sheet_gates {
                if let Some((l, h)) = self.project.gates.get(gid).and_then(|g| self.gate_bbox(g)) {
                    lo = [lo[0].min(l[0]), lo[1].min(l[1])];
                    hi = [hi[0].max(h[0]), hi[1].max(h[1])];
                }
            }
            // A canvas frame also takes lines lying inside it, e.g. outgoing legs.
            if let Some((fl, fh, fg)) = &frame {
                let mut a = fg.clone();
                let mut b = sheet_gates.clone();
                a.sort();
                b.sort();
                if a == b {
                    lo = [lo[0].min(fl[0]), lo[1].min(fl[1])];
                    hi = [hi[0].max(fh[0]), hi[1].max(fh[1])];
                }
            }
            wires.extend(self.project.wires_for_copy(sheet, &sheet_gates, lo, hi));
        }
        wires.sort();
        wires.dedup();
        self.clip_wire_ids = wires.clone();
        self.clip_wires = wires
            .iter()
            .filter_map(|w| self.project.wires.get(w))
            .filter_map(|w| {
                let (a, b) = (self.project.nodes.get(&w.a)?, self.project.nodes.get(&w.b)?);
                Some(crate::app::ClipWire { a: [a.x - g0.x, a.y - g0.y], b: [b.x - g0.x, b.y - g0.y], color: w.color.clone(), section: w.section.clone() })
            })
            .collect();
        self.clip_sys = true;
        let nw = self.clip_wires.len();
        self.log(format!("I - {n} symbols and {nw} connection segments copied (Ctrl+V pastes)"));
        true
    }

    /// Ctrl+X: the selected symbols leave the sheet but their devices stay (with their
    /// designations, attributes and other symbols); Ctrl+V puts the same symbols back.
    pub(crate) fn cut_selection(&mut self) -> bool {
        let ids = self.selection_snapshot().gates;
        if !self.copy_selection() {
            return false;
        }
        for (it, gid) in self.clipboard.iter_mut().zip(ids.iter()) {
            it.cut_gate = Some(*gid);
        }
        self.checkpoint();
        let sheet = self.cur_sheet;
        for gid in &ids {
            if let Some(g) = self.project.gates.get_mut(gid) {
                g.sheet = None;
            }
        }
        // the copied wires leave with the symbols and come back on paste
        for w in std::mem::take(&mut self.clip_wire_ids) {
            self.project.delete_wire(w);
        }
        self.project.remove_zero_wires();
        self.project.touch();
        let _ = sheet;
        self.sel = None;
        self.extra_sel.clear();
        self.log(format!("I - {} symbol(s) cut: Ctrl+V places them again (they follow the cursor until you click)", ids.len()));
        true
    }

    pub(crate) fn start_paste(&mut self) {
        if self.clipboard.is_empty() {
            self.log("I - Nothing to paste");
            return;
        }
        self.tool = Tool::Paste { items: self.clipboard.clone() };
        self.paste_wires = self.clip_wires.clone();
        self.paste_macro = None;
        self.paste_ext = None;
    }

    /// Paste Extended ▸ OK: the paste tool with the dialog's names and =/+.
    pub(crate) fn start_paste_extended(&mut self, ext: PasteExt) {
        self.start_paste();
        self.paste_ext = Some(ext);
    }

    pub(crate) fn paste_at(&mut self, at: [f32; 2], items: &[ClipItem]) {
        self.checkpoint();
        self.paste_items(at, items);
        // Paste Extended applies to the one paste it was opened for
        self.paste_ext = None;
    }

    /// Paste on the current sheet without an undo step of its own (paste_at, sheet copies).
    /// False when the symbols would overlap: the project is back at the last checkpoint.
    pub(crate) fn paste_items(&mut self, at: [f32; 2], items: &[ClipItem]) -> bool {
        self.paste_items_map(at, items).is_some()
    }

    /// paste_items, giving the device each source device became (None: refused).
    pub(crate) fn paste_items_map(&mut self, at: [f32; 2], items: &[ClipItem]) -> Option<std::collections::HashMap<Id, Id>> {
        let mut map: std::collections::HashMap<Id, Id> = Default::default();
        let mut first = None;
        let mut names = vec![];
        let mut placed: Vec<Id> = vec![];
        // (source strip, its =/+, landing =/+) → the new strip its pasted terminals go onto
        let mut new_strips: std::collections::HashMap<(String, String, String, String, String), String> = Default::default();
        for it in items {
            // a cut symbol still off the sheet: put the same symbol back
            if let Some(cg) = it.cut_gate {
                if let Some(g) = self.project.gates.get(&cg).filter(|g| g.sheet.is_none()).cloned() {
                    let gm = self.project.gates.get_mut(&cg).unwrap();
                    gm.sheet = Some(self.cur_sheet);
                    gm.x = at[0] + it.dx;
                    gm.y = at[1] + it.dy;
                    gm.rot = it.rot;
                    map.insert(it.dev_key, g.device);
                    first.get_or_insert(cg);
                    placed.push(cg);
                    if let Some(d) = self.project.devices.get(&g.device) {
                        let n = self.project.designation(d);
                        if !names.contains(&n) {
                            names.push(n);
                        }
                    }
                    continue;
                }
            }
            let dev = match map.get(&it.dev_key) {
                Some(d) => *d,
                None => {
                    if self.project.library.component(&it.comp, it.version).is_none() {
                        self.project.import_component(&self.lib, &it.comp, it.version);
                    }
                    let Some(d) = self.project.create_device(&it.comp, it.version) else { continue };
                    if let Some(dv) = self.project.devices.get_mut(&d) {
                        dv.function = it.function.clone();
                    }
                    // a pasted device is a new device: it takes the assignment/location of the
                    // field or sheet where it lands and a designation unused in that =HLA
                    let (mut hla, mut loc) = self.project.area_at(self.cur_sheet, [at[0] + it.dx, at[1] + it.dy]);
                    // Paste Extended: =HLA / +LOC given in the dialog
                    if let Some(ext) = &self.paste_ext {
                        if !ext.hla.trim().is_empty() {
                            hla = ext.hla.trim().trim_start_matches('=').to_string();
                        }
                        if !ext.loc.trim().is_empty() {
                            loc = ext.loc.trim().trim_start_matches('+').to_string();
                        }
                    }
                    let is_term = self.project.devices.get(&d).and_then(|dv| self.project.device_comp(dv)).map(|c| c.kind == CompKind::Terminal).unwrap_or(false);
                    if is_term {
                        // terminals copied from one strip go onto one new strip, numbered on
                        let src = self.project.devices.get(&it.dev_key).map(|o| o.name.clone()).unwrap_or_default();
                        let key = (src, it.hla.clone(), it.loc.clone(), hla.clone(), loc.clone());
                        match new_strips.get(&key) {
                            Some(strip) => {
                                if let Some(dv) = self.project.devices.get_mut(&d) {
                                    dv.name = strip.clone();
                                }
                                self.project.init_area(d, &hla, &loc);
                            }
                            None => {
                                self.project.init_new_device(d, &hla, &loc);
                                // Paste Extended: a typed name for the new strip
                                if let Some(name) = self.paste_ext.as_ref().and_then(|e| e.name_for(&self.project, it.dev_key)) {
                                    if let Err(e) = self.project.rename_device(d, &name) {
                                        self.log(format!("W - Paste Extended: {name} not used: {e}"));
                                    }
                                }
                                new_strips.insert(key, self.project.devices[&d].name.clone());
                            }
                        }
                    } else {
                        self.project.init_new_device(d, &hla, &loc);
                        // Paste Extended: the typed name, else the device's own when free there
                        if let Some(ext) = self.paste_ext.clone() {
                            let typed = ext.name_for(&self.project, it.dev_key);
                            let own = self.project.devices.get(&it.dev_key).map(|o| o.name.clone()).filter(|_| ext.keep_names);
                            if let Some(name) = typed.clone().or(own) {
                                if let Err(e) = self.project.rename_device(d, &name) {
                                    if typed.is_some() {
                                        self.log(format!("W - Paste Extended: {name} not used: {e}"));
                                    }
                                }
                            }
                        }
                    }
                    map.insert(it.dev_key, d);
                    names.push(self.project.designation(&self.project.devices[&d]));
                    d
                }
            };
            let gid = self.project.gates.values().find(|g| g.device == dev && g.gate_no == it.gate_no).map(|g| g.id);
            if let Some(gid) = gid {
                let g = self.project.gates.get_mut(&gid).unwrap();
                g.sheet = Some(self.cur_sheet);
                g.x = at[0] + it.dx;
                g.y = at[1] + it.dy;
                g.rot = it.rot;
                g.hidden = it.hidden.clone();
                g.scale = it.scale;
                self.project.orient_gate(gid, it.rot);
                first.get_or_insert(gid);
                placed.push(gid);
            }
        }
        // the copied connections, re-drawn between the pasted symbols (G30)
        let from_macro = self.paste_macro.take();
        // every device of this insertion remembers the macro and the insertion (history IDs)
        if let Some(m) = from_macro.as_ref().and_then(|n| self.lib.macro_def(n).or_else(|| self.project.library.macro_def(n))) {
            let origin = MacroOrigin { guid: if m.guid.is_empty() { format!("name:{}", m.name) } else { m.guid.clone() }, name: m.name.clone(), revision: m.revision, instance: new_guid() };
            for d in map.values() {
                if let Some(dv) = self.project.devices.get_mut(d) {
                    dv.origin = Some(origin.clone());
                }
            }
        }
        let wires = if self.paste_wires.is_empty() && from_macro.is_none() { self.clip_wires.clone() } else { std::mem::take(&mut self.paste_wires) };
        let nwires = wires.len();
        for cw in wires {
            let ids = self.project.add_wire_path(self.cur_sheet, &[[at[0] + cw.a[0], at[1] + cw.a[1]], [at[0] + cw.b[0], at[1] + cw.b[1]]]);
            for id in ids {
                if let Some(w) = self.project.wires.get_mut(&id) {
                    w.color = cw.color.clone();
                    w.section = cw.section.clone();
                }
            }
        }
        self.project.touch();
        if !self.settle_symbols(&placed, "Pasting") {
            return None;
        }
        self.sel = first.map(Sel::Gate);
        self.extra_sel = placed.iter().copied().filter(|g| Some(*g) != first).collect();
        match from_macro {
            Some(m) => self.log(format!("I - Macro {m} inserted: {} with {nwires} connection segment(s)", names.join(", "))),
            None => self.log(format!("I - Pasted {} with {nwires} connection segment(s)", names.join(", "))),
        }
        Some(map)
    }

    // ───────────── moving ─────────────

    pub(crate) fn begin_move(&mut self, start_mm: [f32; 2], follow: bool) {
        let selection = self.selection_snapshot();
        if !selection.movable() {
            return;
        }
        let Some(orig) = self.selection_anchor() else { return };
        self.drag = Some(Drag {
            gates: selection.gates,
            wires: selection.wires,
            texts: selection.texts,
            fields: selection.fields,
            images: selection.images,
            shapes: selection.shapes,
            start_mm,
            orig,
            last: orig,
            before: self.project.clone(),
            moved: false,
            follow,
        });
    }

    /// Move the dragged selection so the grab point is at `cur`; wires stay orthogonal (G56).
    pub(crate) fn move_to(&mut self, cur: [f32; 2]) {
        let gsz = self.project.settings.grid_mm;
        let snap_g = if self.snap_move { gsz } else { 0.0 };
        let sheet = self.cur_sheet;
        let Some(d) = self.drag.as_mut() else { return };
        let nx = snap(d.orig[0] + cur[0] - d.start_mm[0], snap_g);
        let ny = snap(d.orig[1] + cur[1] - d.start_mm[1], snap_g);
        if [nx, ny] == d.last {
            return;
        }
        let (dx, dy) = (nx - d.orig[0], ny - d.orig[1]);
        // rebuild from the pre-move state so re-routing never accumulates
        let mut p = d.before.clone();
        if !p.move_selection_with_images(sheet, &d.gates, &d.wires, &d.texts, &d.fields, &d.images, [dx, dy], gsz) {
            return;
        }
        for sid in &d.shapes {
            if let Some(sh) = p.shapes.get_mut(sid) {
                for q in sh.pts.iter_mut() {
                    q[0] += dx;
                    q[1] += dy;
                }
            }
        }
        d.last = [nx, ny];
        p.rev = self.project.rev + 1;
        self.project = p;
        d.moved = dx != 0.0 || dy != 0.0;
    }

    pub(crate) fn end_move(&mut self, commit: bool) {
        if let Some(d) = self.drag.take() {
            if d.moved && commit {
                self.undo.push(d.before);
                if self.undo.len() > 100 {
                    self.undo.remove(0);
                }
                self.redo.clear();
                let h = self.project.sheet_frame(self.cur_sheet).size()[1];
                self.log(format!(
                    "I - Move completed at position ({:.0},{:.0}) Shift ({:.0},{:.0})",
                    d.last[0],
                    h - d.last[1],
                    d.last[0] - d.orig[0],
                    d.orig[1] - d.last[1]
                ));
                if !d.gates.is_empty() {
                    self.settle_symbols(&d.gates, "Moving");
                }
            } else if !commit {
                self.project = d.before;
            }
        }
    }

    pub(crate) fn start_follow_move(&mut self) {
        if !self.selection_snapshot().movable() {
            self.log("I - Select movable drawing objects, then press Ctrl+M with the cursor on the sheet");
            return;
        }
        let Some(anchor) = self.selection_anchor() else {
            self.log("I - Select objects, then press Ctrl+M with the cursor on the sheet");
            return;
        };
        let grab = self.mouse_mm.unwrap_or(anchor);
        self.begin_move(grab, true);
    }

    // ───────────── mouse on the sheet ─────────────

    pub(crate) fn canvas_input(&mut self, resp: &egui::Response, rect: Rect) {
        let mut synth = self.pending_click.take();
        // the dotted boxes of the last wired net go with the next click (G8)
        if resp.clicked() || resp.drag_started() || resp.secondary_clicked() {
            self.net_boxes.clear();
        }
        // drag-and-drop from the Devices / Component tree: releasing over the sheet places
        if self.dnd {
            let (released, pos) = resp.ctx.input(|i| (i.pointer.primary_released(), i.pointer.latest_pos()));
            if released {
                self.dnd = false;
                if !resp.clicked() && synth.is_none() {
                    if let (Some(p), Some(mm)) = (pos, self.mouse_mm) {
                        if rect.contains(p) {
                            synth = Some(mm);
                        }
                    }
                }
            }
        }
        let clicked = resp.clicked() || synth.is_some();
        let press_mm = synth.or_else(|| resp.interact_pointer_pos().map(|p| self.to_mm(rect, p)));
        let ctrl_held = resp.ctx.input(|i| i.modifiers.command || i.modifiers.shift);
        self.hover_cursor(&resp.ctx);

        // Ctrl+M: the symbol follows the cursor; a click drops it, a right-click aborts.
        if self.drag.as_ref().map(|d| d.follow).unwrap_or(false) {
            if let Some(mm) = synth.or(self.mouse_mm) {
                self.move_to(mm);
            }
            if clicked {
                self.end_move(true);
            } else if resp.secondary_clicked() {
                self.end_move(false);
            }
            return;
        }

        match self.tool.clone() {
            Tool::Select => {
                // a selection handle: resize the field, image or text box
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    let origin = resp.ctx.input(|i| i.pointer.press_origin()).map(|p| self.to_mm(rect, p));
                    if let Some(w) = origin.and_then(|o| self.hit_handle(o)) {
                        self.resize = Some(Resize { what: w, before: self.project.clone() });
                    }
                }
                if self.resize.is_some() {
                    if resp.dragged_by(egui::PointerButton::Primary) {
                        if let Some(cur) = press_mm {
                            self.resize_to(cur);
                        }
                    }
                    if resp.drag_stopped() {
                        let r = self.resize.take().unwrap();
                        if r.before != self.project {
                            self.undo.push(r.before);
                            self.redo.clear();
                            self.log(match r.what {
                                ResizeWhat::Text(..) => "I - Text resized",
                                ResizeWhat::Shape(..) => "I - Shape changed",
                                _ => "I - Resized",
                            });
                        }
                    }
                    return;
                }
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    let origin = resp.ctx.input(|i| i.pointer.press_origin()).map(|p| self.to_mm(rect, p));
                    if let Some(o) = origin {
                        let multi = self.has_multi_selection();
                        let h = self.hit(o);
                        if multi && h.map(|s| self.is_in_selection(s)).unwrap_or(false) {
                            // G56: dragging any part of a multi-selection moves the whole selection together
                            self.begin_move(o, false);
                        } else if let Some(nid) = self.hit_node(o) {
                            let n = &self.project.nodes[&nid];
                            self.wdrag = Some(WireDrag { grab: WireGrab::Node(nid), start_mm: o, orig: [n.x, n.y], last: [0.0, 0.0], before: self.project.clone(), moved: false });
                        } else {
                            match h {
                                Some(Sel::Gate(gid)) => {
                                    self.clear_selection();
                                    self.sel = Some(Sel::Gate(gid));
                                    self.begin_move(o, false);
                                }
                                Some(Sel::Label(gid, slot)) => {
                                    // the text alone moves, the symbol stays (G2)
                                    self.clear_selection();
                                    self.sel = Some(Sel::Label(gid, slot));
                                    let orig = self.project.gates.get(&gid).and_then(|g| g.text_moves.get(&slot).copied()).unwrap_or([0.0, 0.0]);
                                    self.label_drag = Some((gid, slot, o, orig, self.project.clone()));
                                }
                                Some(Sel::Wire(wid)) => {
                                    // U8: older drawings may still hold a straight run as several pieces
                                    let wid = if self.project.merge_collinear(self.cur_sheet) > 0 {
                                        match self.hit(o) {
                                            Some(Sel::Wire(w)) => w,
                                            _ => wid,
                                        }
                                    } else {
                                        wid
                                    };
                                    self.clear_selection();
                                    self.sel = Some(Sel::Wire(wid));
                                    self.wdrag = Some(WireDrag { grab: WireGrab::Segment(wid), start_mm: o, orig: o, last: [0.0, 0.0], before: self.project.clone(), moved: false });
                                }
                                Some(Sel::Text(tid)) => {
                                    self.clear_selection();
                                    self.sel = Some(Sel::Text(tid));
                                    self.begin_move(o, false);
                                }
                                Some(Sel::Field(fid)) => {
                                    self.clear_selection();
                                    self.sel = Some(Sel::Field(fid));
                                    self.begin_move(o, false);
                                }
                                Some(Sel::Image(iid)) => {
                                    self.clear_selection();
                                    self.sel = Some(Sel::Image(iid));
                                    self.begin_move(o, false);
                                }
                                Some(Sel::Shape(sid)) => {
                                    self.clear_selection();
                                    self.sel = Some(Sel::Shape(sid));
                                    self.begin_move(o, false);
                                }
                                _ => self.rubber = Some((o, o)),
                            }
                        }
                    }
                }
                if resp.dragged_by(egui::PointerButton::Primary) {
                    if let Some(cur) = press_mm {
                        if let Some((gid, slot, start, orig)) = self.label_drag.as_ref().map(|l| (l.0, l.1, l.2, l.3)) {
                            let g = self.project.settings.grid_mm / 8.0;
                            let off = [snap(orig[0] + cur[0] - start[0], g), snap(orig[1] + cur[1] - start[1], g)];
                            if let Some(gi) = self.project.gates.get_mut(&gid) {
                                if off == [0.0, 0.0] {
                                    gi.text_moves.remove(&slot);
                                } else {
                                    gi.text_moves.insert(slot, off);
                                }
                            }
                            self.project.touch();
                        } else if self.wdrag.is_some() {
                            self.wire_drag_to(cur);
                        } else if self.drag.is_some() {
                            self.move_to(cur);
                        } else if let Some(r) = self.rubber.as_mut() {
                            r.1 = cur;
                        }
                    }
                }
                if resp.drag_stopped() {
                    if let Some((_, _, _, _, before)) = self.label_drag.take() {
                        let moved = before.gates != self.project.gates;
                        if moved {
                            self.undo.push(before);
                            self.redo.clear();
                            self.log("I - Text moved");
                        }
                    }
                    if let Some(wd) = self.wdrag.take() {
                        if wd.moved {
                            self.undo.push(wd.before);
                            self.redo.clear();
                            let sheet = self.cur_sheet;
                            self.project.merge_collinear(sheet);
                            self.log("I - Connection re-routed");
                        }
                        if let Some(Sel::Wire(w)) = self.sel {
                            if !self.project.wires.contains_key(&w) {
                                self.sel = None;
                            }
                        }
                    }
                    if self.drag.is_some() {
                        self.end_move(true);
                    }
                    if let Some((a, b)) = self.rubber.take() {
                        self.area_select(a, b, ctrl_held);
                    }
                }
                // a click on a cross-reference ("/2.D2", e.g. a terminal plan's placement)
                // follows it, as in the PDF
                let link = if clicked && !ctrl_held { press_mm.and_then(|mm| self.ref_link_at(mm)) } else { None };
                if let Some(target) = link {
                    self.follow_ref(&target);
                } else if clicked {
                    if let Some(mm) = press_mm {
                        let h = self.hit(mm);
                        // U5: Ctrl+click on a symbol also shows its device in the Devices tree
                        if resp.ctx.input(|i| i.modifiers.command) {
                            match h {
                                Some(Sel::Gate(g) | Sel::Label(g, _)) => self.reveal_device(g),
                                // an empty part of the sheet shows the sheet in the Sheets tree
                                None => {
                                    self.left_tab = LeftTab::Sheet;
                                    self.reveal_sheet = Some(self.cur_sheet);
                                }
                                _ => {}
                            }
                        }
                        if ctrl_held {
                            match h {
                                Some(Sel::Gate(g)) => {
                                    if self.sel == Some(Sel::Gate(g)) {
                                        self.sel = self.extra_sel.pop().map(Sel::Gate);
                                    } else if let Some(i) = self.extra_sel.iter().position(|x| *x == g) {
                                        self.extra_sel.remove(i);
                                    } else if self.sel.is_some() {
                                        self.extra_sel.push(g);
                                    } else {
                                        self.sel = Some(Sel::Gate(g));
                                    }
                                }
                                Some(Sel::Wire(w)) => {
                                    if self.sel == Some(Sel::Wire(w)) {
                                        self.sel = self.extra_wires.pop().map(Sel::Wire);
                                    } else if let Some(i) = self.extra_wires.iter().position(|x| *x == w) {
                                        self.extra_wires.remove(i);
                                    } else if self.sel.is_some() {
                                        self.extra_wires.push(w);
                                    } else {
                                        self.sel = Some(Sel::Wire(w));
                                    }
                                }
                                Some(Sel::Text(t)) => {
                                    if self.sel == Some(Sel::Text(t)) {
                                        self.sel = self.extra_texts.pop().map(Sel::Text);
                                    } else if let Some(i) = self.extra_texts.iter().position(|x| *x == t) {
                                        self.extra_texts.remove(i);
                                    } else if self.sel.is_some() {
                                        self.extra_texts.push(t);
                                    } else {
                                        self.sel = Some(Sel::Text(t));
                                    }
                                }
                                Some(Sel::Field(f)) => {
                                    if self.sel == Some(Sel::Field(f)) {
                                        self.sel = self.extra_fields.pop().map(Sel::Field);
                                    } else if let Some(i) = self.extra_fields.iter().position(|x| *x == f) {
                                        self.extra_fields.remove(i);
                                    } else if self.sel.is_some() {
                                        self.extra_fields.push(f);
                                    } else {
                                        self.sel = Some(Sel::Field(f));
                                    }
                                }
                                Some(Sel::Shape(sid)) => {
                                    if self.sel == Some(Sel::Shape(sid)) {
                                        self.sel = self.extra_shapes.pop().map(Sel::Shape);
                                    } else if let Some(i) = self.extra_shapes.iter().position(|x| *x == sid) {
                                        self.extra_shapes.remove(i);
                                    } else if self.sel.is_some() {
                                        self.extra_shapes.push(sid);
                                    } else {
                                        self.sel = Some(Sel::Shape(sid));
                                    }
                                }
                                Some(Sel::Image(im_id)) => {
                                    if self.sel == Some(Sel::Image(im_id)) {
                                        self.sel = self.extra_images.pop().map(Sel::Image);
                                    } else if let Some(i) = self.extra_images.iter().position(|x| *x == im_id) {
                                        self.extra_images.remove(i);
                                    } else if self.sel.is_some() {
                                        self.extra_images.push(im_id);
                                    } else {
                                        self.sel = Some(Sel::Image(im_id));
                                    }
                                }
                                _ => {}
                            }
                            // the primary object left the selection: one of the others of any
                            // kind takes its place, so the rest stays selected
                            if self.sel.is_none() {
                                self.sel = self
                                    .extra_sel
                                    .pop()
                                    .map(Sel::Gate)
                                    .or_else(|| self.extra_wires.pop().map(Sel::Wire))
                                    .or_else(|| self.extra_texts.pop().map(Sel::Text))
                                    .or_else(|| self.extra_fields.pop().map(Sel::Field))
                                    .or_else(|| self.extra_shapes.pop().map(Sel::Shape))
                                    .or_else(|| self.extra_images.pop().map(Sel::Image));
                            }
                        } else {
                            self.clear_selection();
                            self.sel = h;
                        }
                    }
                }
                if resp.double_clicked() {
                    if let Some(mm) = press_mm {
                        self.clear_selection();
                        self.sel = self.hit(mm);
                        // U1 (replaces G11): double-clicking a symbol or its designation opens
                        // Device Properties; free texts, fields and images open their editors.
                        if matches!(
                            self.sel,
                            Some(Sel::Gate(_))
                                | Some(Sel::Label(..))
                                | Some(Sel::Text(_))
                                | Some(Sel::Field(_))
                                | Some(Sel::Image(_))
                                | Some(Sel::FrameAttr(_))
                        ) {
                            self.open_props_for_sel();
                        }
                    }
                }
                // a right-click on an object that is not selected selects it, so the context
                // menu offers what is under the cursor (U9)
                if resp.secondary_clicked() {
                    if let Some(mm) = press_mm {
                        if let Some(h) = self.hit(mm) {
                            if !self.is_in_selection(h) {
                                self.clear_selection();
                                self.sel = Some(h);
                            }
                        }
                    }
                }
                self.sheet_context_menu(resp);
            }
            Tool::Wire(mut pts) => {
                let mut finish = false;
                if clicked {
                    if let Some(mm) = press_mm {
                        let sp = if synth.is_some() { mm } else { self.snap_point(mm) };
                        if let Some(last) = pts.last().copied() {
                            let free = self.project.settings.wire_free_angle ^ resp.ctx.input(|i| i.modifiers.shift);
                            let mut legs = vec![last];
                            if !free && (last[0] - sp[0]).abs() > 0.01 && (last[1] - sp[1]).abs() > 0.01 {
                                legs.push(self.wire_elbow(last, sp));
                            }
                            legs.push(sp);
                            // a connection may not run through a symbol (G3)
                            let sheet = self.cur_sheet;
                            let hit = legs.windows(2).find_map(|l| self.project.symbol_in_way(sheet, l[0], l[1]));
                            if let Some(h) = hit {
                                self.status_note = Some(format!("*** COLLISION *** ({:.0},{:.0})", h[0], h[1]));
                                // L10: the key the user has for turning the bend, not a fixed one
                                let k = crate::keymap::get().label(crate::keymap::Cmd::WireCorner);
                                let turn = if k.is_empty() { String::new() } else { format!(", {k} turns the bend") };
                                self.log(format!("W - No or invalid way to connect to digitized connect node ! (the connection would run through a symbol: click bend points to route round it{turn})"));
                            } else {
                                self.status_note = None;
                                pts.extend(legs[1..legs.len() - 1].iter().copied());
                                if dist2(last, sp) > 0.0001 {
                                    pts.push(sp);
                                }
                                if self.is_connection_target(sp) {
                                    finish = true;
                                }
                            }
                        } else {
                            pts.push(sp);
                        }
                    }
                }
                if resp.double_clicked() || resp.secondary_clicked() {
                    finish = true;
                }
                // the original refuses a connection whose two ends are already on one net (unless allow_net_loops is set, G20)
                let same_net = finish && !self.project.settings.allow_net_loops && pts.len() >= 2 && {
                    let (a, b) = (self.net_at(pts[0]), self.net_at(*pts.last().unwrap()));
                    // U12: a signal reference may be wired in parallel with another one of its
                    // signal (they share the net through the name, not through a wire)
                    a.is_some() && a == b && !self.signal_ref_pin_at(pts[0]) && !self.signal_ref_pin_at(*pts.last().unwrap())
                };
                if same_net {
                    self.log("W - No connection possible to the same net!");
                    pts.clear();
                } else if finish && pts.len() >= 2 {
                    self.checkpoint();
                    let ids = self.project.add_wire_path(self.cur_sheet, &pts);
                    for id in ids {
                        if let Some(w) = self.project.wires.get_mut(&id) {
                            w.color = self.wire_color.clone();
                            w.section = self.wire_section.clone();
                        }
                    }
                    self.project.touch();
                    let sheet = self.cur_sheet;
                    if self.settle_wires(sheet, "The connection") {
                        self.project.merge_collinear(sheet);
                    }
                    // show the whole net just connected: dotted boxes round its symbols (G8)
                    self.refresh();
                    let net = pts.first().and_then(|p0| self.net_at(*p0));
                    self.net_boxes = match net {
                        Some(k) => {
                            let mut v: Vec<Id> = self.derived.pins.iter().enumerate().filter(|(i, _)| self.derived.pot_of_pin.get(*i) == Some(&k)).map(|(_, pp)| pp.gate).collect();
                            v.sort();
                            v.dedup();
                            v
                        }
                        None => vec![],
                    };
                    // G4: one-shot returns to Select unless continuous connection mode is on
                    if self.project.settings.wire_continuous && !resp.secondary_clicked() {
                        pts.clear();
                        self.tool = Tool::Wire(pts);
                    } else {
                        self.tool = Tool::Select;
                    }
                    return;
                } else if finish && pts.len() < 2 && resp.secondary_clicked() {
                    // right-click with nothing drawn ends the command
                    self.tool = Tool::Select;
                    return;
                } else if finish {
                    pts.clear();
                }
                self.tool = Tool::Wire(pts);
            }
            Tool::BatchWire { start, pins, mut pts } => {
                // step 1: a window (drag, or two clicks) round the pins to connect
                if pins.is_empty() {
                    let mut done: Option<([f32; 2], [f32; 2])> = None;
                    if resp.drag_started_by(egui::PointerButton::Primary) {
                        let origin = resp.ctx.input(|i| i.pointer.press_origin()).map(|p| self.to_mm(rect, p));
                        self.tool = Tool::BatchWire { start: origin, pins, pts };
                    } else if resp.drag_stopped() {
                        if let (Some(a), Some(b)) = (start, self.mouse_mm.or(press_mm)) {
                            done = Some((a, b));
                        }
                    } else if clicked {
                        match (start, press_mm) {
                            (None, Some(p)) => self.tool = Tool::BatchWire { start: Some(p), pins: vec![], pts: vec![] },
                            (Some(a), Some(b)) => done = Some((a, b)),
                            _ => {}
                        }
                    }
                    if let Some((a, b)) = done {
                        let found = self.batch_pins_in(a, b);
                        if found.len() < 2 {
                            self.log("W - Batch connection: frame at least two free pins");
                            self.tool = Tool::BatchWire { start: None, pins: vec![], pts: vec![] };
                        } else {
                            self.log(format!("I - Batch connection: {} pins; draw the first connection, the others follow", found.len()));
                            // the first leg leaves the pins across their row
                            self.wire_vfirst = batch_row_is_horizontal(&found);
                            let p0 = found[0];
                            self.tool = Tool::BatchWire { start: None, pins: found, pts: vec![p0] };
                        }
                    }
                    if resp.secondary_clicked() {
                        self.tool = Tool::Select;
                    }
                    return;
                }
                // step 2: draw the lead connection; every pin gets one running alongside
                let mut finish = false;
                if clicked {
                    if let Some(mm) = press_mm {
                        let sp = self.snap_point(mm);
                        pts = self.batch_lead(&pts, sp);
                        if pts.len() >= 2 && self.is_connection_target(sp) {
                            finish = true;
                        }
                    }
                }
                if resp.double_clicked() || resp.secondary_clicked() {
                    finish = true;
                }
                if finish && pts.len() >= 2 {
                    let paths = self.batch_paths(&pins, &pts);
                    self.checkpoint();
                    let sheet = self.cur_sheet;
                    let (made, skipped) = self.project.add_batch_wires(sheet, &paths, &self.wire_color.clone(), &self.wire_section.clone());
                    if self.settle_wires(sheet, "The batch connection") {
                        self.project.merge_collinear(sheet);
                    }
                    self.refresh();
                    if skipped > 0 {
                        self.log(format!("W - Batch connection: {made} connections created, {skipped} not (they would run through a symbol or join other signals)"));
                    } else {
                        self.log(format!("I - Batch connection: {made} connections created"));
                    }
                    self.tool = if self.project.settings.wire_continuous && !resp.secondary_clicked() { Tool::BatchWire { start: None, pins: vec![], pts: vec![] } } else { Tool::Select };
                    return;
                } else if finish {
                    self.tool = Tool::BatchWire { start: None, pins: vec![], pts: vec![] };
                    return;
                }
                self.tool = Tool::BatchWire { start, pins, pts };
            }
            Tool::PlaceComp { name, version, rot } => {
                if clicked {
                    if let Some(mm) = press_mm {
                        let g = self.project.settings.grid_mm;
                        let at = [snap(mm[0], g), snap(mm[1], g)];
                        self.checkpoint();
                        let symbolic = name.starts_with(SYMBOLIC_PREFIX);
                        if symbolic || self.project.import_component(&self.lib, &name, version) {
                            if let Some(dev) = self.project.create_device(&name, version) {
                                if symbolic {
                                    // a bare symbol shows no designation until ticked in Device Properties
                                    if let Some(d) = self.project.devices.get_mut(&dev) {
                                        d.hide_name = true;
                                        d.hide_hla = true;
                                        d.hide_loc = true;
                                    }
                                }
                                // a new device takes the assignment/location of the field or sheet it lands in (when use_sheet_area is on, G20)
                                let (hla, loc) = if self.project.settings.use_sheet_area {
                                    self.project.area_at(self.cur_sheet, at)
                                } else {
                                    (String::new(), String::new())
                                };
                                // from the component database: always a new device / strip
                                self.project.init_new_device(dev, &hla, &loc);
                                if let Some(gid) = self.project.device_gates(dev).first().map(|g| g.id) {
                                    let gi = self.project.gates.get_mut(&gid).unwrap();
                                    gi.sheet = Some(self.cur_sheet);
                                    gi.x = at[0];
                                    gi.y = at[1];
                                    gi.rot = rot;
                                    self.project.orient_gate(gid, rot);
                                    self.sel = Some(Sel::Gate(gid));
                                    self.extra_sel.clear();
                                }
                                let msg = format!("I - Placed {} ({})", self.project.designation(&self.project.devices[&dev]), name);
                                self.project.touch();
                                let gates: Vec<Id> = self.project.device_gates(dev).iter().filter(|g| g.sheet.is_some()).map(|g| g.id).collect();
                                if self.settle_symbols(&gates, "Placing") {
                                    self.log(msg);
                                    // one device per drop, then Ready (G1)
                                    self.tool = Tool::Select;
                                } else {
                                    self.sel = None;
                                }
                                self.last_comp = Some((name.clone(), version));
                            }
                        }
                    }
                }
                if resp.secondary_clicked() {
                    self.tool = Tool::Select;
                }
            }
            Tool::PlaceGate { gate, rot } => {
                if clicked {
                    if let Some(mm) = press_mm {
                        let g = self.project.settings.grid_mm;
                        self.checkpoint();
                        let at = [snap(mm[0], g), snap(mm[1], g)];
                        // first symbol of a device without assignment/location: it takes the field's or sheet's
                        if self.project.settings.use_sheet_area {
                            if let Some(dev) = self.project.gates.get(&gate).map(|x| x.device) {
                                let first = self.project.device_gates(dev).iter().all(|x| x.sheet.is_none());
                                let blank = self.project.devices.get(&dev).map(|d| d.hla.is_empty() && d.loc.is_empty()).unwrap_or(false);
                                if first && blank {
                                    let (hla, loc) = self.project.area_at(self.cur_sheet, at);
                                    self.project.assign_area(dev, &hla, &loc);
                                }
                            }
                        }
                        if let Some(gi) = self.project.gates.get_mut(&gate) {
                            gi.sheet = Some(self.cur_sheet);
                            gi.x = at[0];
                            gi.y = at[1];
                            gi.rot = rot;
                        }
                        self.project.orient_gate(gate, rot);
                        self.project.touch();
                        if !self.settle_symbols(&[gate], "Placing") {
                            return;
                        }
                        self.sel = Some(Sel::Gate(gate));
                        self.extra_sel.clear();
                        self.tool = Tool::Select;
                        // Place One-by-One: the next marked symbol follows the cursor
                        if let Some(next) = self.place_queue.pop_front() {
                            self.tool = Tool::PlaceGate { gate: next, rot };
                            return;
                        }
                        // a terminal: carry on with the next terminal number of the same strip
                        let next = self.project.gates.get(&gate).and_then(|g| self.project.devices.get(&g.device)).and_then(|d| {
                            let c = self.project.device_comp(d)?;
                            (c.kind == CompKind::Terminal).then(|| (d.name.clone(), d.hla.clone(), d.loc.clone(), c.name.clone(), c.version))
                        });
                        if let Some((strip, hla, loc, comp, version)) = next {
                            self.tool = Tool::PlaceTerminal { strip, hla, loc, comp, version, rot };
                        }
                    }
                }
                if resp.secondary_clicked() {
                    self.tool = Tool::Select;
                }
            }
            Tool::PlaceTerminal { strip, hla, loc, comp, version, rot } => {
                if clicked {
                    if let Some(mm) = press_mm {
                        let g = self.project.settings.grid_mm;
                        self.checkpoint();
                        if self.project.library.component(&comp, version).is_none() {
                            self.project.import_component(&self.lib, &comp, version);
                        }
                        if let Some(dev) = self.project.add_terminal(&comp, version, &strip, &hla, &loc) {
                            if let Some(gid) = self.project.device_gates(dev).first().map(|g| g.id) {
                                let gi = self.project.gates.get_mut(&gid).unwrap();
                                gi.sheet = Some(self.cur_sheet);
                                gi.x = snap(mm[0], g);
                                gi.y = snap(mm[1], g);
                                gi.rot = rot;
                                self.project.orient_gate(gid, rot);
                                self.sel = Some(Sel::Gate(gid));
                                self.extra_sel.clear();
                            }
                            let d = &self.project.devices[&dev];
                            let msg = format!("I - Placed terminal {}{}{}", self.project.designation(d), self.project.settings.sep_pin, d.pin_names.values().next().cloned().unwrap_or_default());
                            self.project.touch();
                            let gates: Vec<Id> = self.project.device_gates(dev).iter().filter(|g| g.sheet.is_some()).map(|g| g.id).collect();
                            if self.settle_symbols(&gates, "Placing the terminal") {
                                self.log(msg);
                            } else {
                                self.sel = None;
                            }
                        }
                    }
                }
                if resp.secondary_clicked() {
                    self.tool = Tool::Select;
                }
            }
            Tool::Text => {
                if clicked {
                    if let Some(mm) = press_mm {
                        self.checkpoint();
                        let id = self.project.alloc();
                        let g = self.project.settings.grid_mm;
                        self.project.texts.insert(id, FreeText { id, sheet: self.cur_sheet, x: snap(mm[0], g / 2.0), y: snap(mm[1], g / 2.0), h: self.text_h, text: "Text".into(), style: self.text_style, w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
                        self.project.touch();
                        self.sel = Some(Sel::Text(id));
                        self.props = Some(Props::Text(id));
                        self.tool = Tool::Select;
                    }
                }
            }
            Tool::Shape { kind, mut pts } => {
                let g = self.project.settings.grid_mm;
                let q = |m: [f32; 2]| [snap(m[0], g / 2.0), snap(m[1], g / 2.0)];
                let two = crate::shapes::points_needed(kind) == Some(2);
                // two-point shapes: click-click or press-drag-release
                if two && pts.is_empty() && resp.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(o) = resp.ctx.input(|i| i.pointer.press_origin()).map(|p| self.to_mm(rect, p)) {
                        pts.push(q(o));
                    }
                } else if two && pts.len() == 1 && resp.drag_stopped() {
                    if let Some(m) = self.mouse_mm {
                        if dist2(q(m), pts[0]) > 0.01 {
                            pts.push(q(m));
                        }
                    }
                } else if clicked {
                    if let Some(mm) = press_mm {
                        let p = q(mm);
                        if pts.last().map(|l| dist2(*l, p) > 1e-4).unwrap_or(true) {
                            pts.push(p);
                        }
                    }
                }
                let min = match kind {
                    ShapeKind::Polygon => 3,
                    _ => 2,
                };
                let end = (two && pts.len() >= 2) || (!two && (resp.double_clicked() || resp.secondary_clicked()));
                if end && pts.len() >= min {
                    if kind == ShapeKind::Ellipse {
                        pts = crate::shapes::circle_box(pts[0], pts[1]);
                    }
                    self.checkpoint();
                    let id = self.project.alloc();
                    let sheet = self.cur_sheet;
                    self.project.shapes.insert(id, SheetShape { id, sheet, kind, pts: std::mem::take(&mut pts), style: self.shape_style, layer: Default::default() });
                    self.project.touch();
                    self.clear_selection();
                    self.sel = Some(Sel::Shape(id));
                } else if end && resp.secondary_clicked() && pts.len() < 2 {
                    self.tool = Tool::Select;
                    return;
                } else if end {
                    pts.clear();
                }
                self.tool = Tool::Shape { kind, pts };
            }
            Tool::Zoom { start } => {
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    let origin = resp.ctx.input(|i| i.pointer.press_origin()).map(|p| self.to_mm(rect, p));
                    self.tool = Tool::Zoom { start: origin };
                } else if resp.drag_stopped() {
                    if let (Some(a), Some(b)) = (start, self.mouse_mm.or(press_mm)) {
                        self.zoom_req = Some((a, b));
                    }
                    self.tool = Tool::Select;
                } else if clicked {
                    match (start, press_mm) {
                        (None, Some(p)) => self.tool = Tool::Zoom { start: Some(p) },
                        (Some(a), Some(b)) => {
                            self.zoom_req = Some((a, b));
                            self.tool = Tool::Select;
                        }
                        _ => {}
                    }
                }
                if resp.secondary_clicked() {
                    self.tool = Tool::Select;
                }
            }
            Tool::Autoconnect { vertical, horizontal, start } => {
                let mut done: Option<([f32; 2], [f32; 2])> = None;
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    let origin = resp.ctx.input(|i| i.pointer.press_origin()).map(|p| self.to_mm(rect, p));
                    self.tool = Tool::Autoconnect { vertical, horizontal, start: origin };
                } else if resp.drag_stopped() {
                    if let (Some(a), Some(b)) = (start, self.mouse_mm.or(press_mm)) {
                        done = Some((a, b));
                    }
                } else if clicked {
                    match (start, press_mm) {
                        (None, Some(p)) => self.tool = Tool::Autoconnect { vertical, horizontal, start: Some(p) },
                        (Some(a), Some(b)) => done = Some((a, b)),
                        _ => {}
                    }
                }
                if let Some((a, b)) = done {
                    self.checkpoint();
                    let sheet = self.cur_sheet;
                    let n = self.project.autoconnect(sheet, a, b, vertical, horizontal);
                    self.log(format!("I - Autoconnect: {n} connections created"));
                    self.tool = Tool::Autoconnect { vertical, horizontal, start: None };
                }
                if resp.secondary_clicked() {
                    self.tool = Tool::Select;
                }
            }
            Tool::Field { start } => {
                let mut done: Option<([f32; 2], [f32; 2])> = None;
                let g = self.project.settings.grid_mm;
                let sn = |p: [f32; 2]| [snap(p[0], g), snap(p[1], g)];
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    let origin = resp.ctx.input(|i| i.pointer.press_origin()).map(|p| sn(self.to_mm(rect, p)));
                    self.tool = Tool::Field { start: origin };
                } else if resp.drag_stopped() {
                    if let (Some(a), Some(b)) = (start, self.mouse_mm.or(press_mm)) {
                        done = Some((a, sn(b)));
                    }
                } else if clicked {
                    match (start, press_mm) {
                        (None, Some(p)) => self.tool = Tool::Field { start: Some(sn(p)) },
                        (Some(a), Some(b)) => done = Some((a, sn(b))),
                        _ => {}
                    }
                }
                if let Some((a, b)) = done {
                    if (a[0] - b[0]).abs() >= g && (a[1] - b[1]).abs() >= g {
                        self.checkpoint();
                        let id = self.project.alloc();
                        let lo = [a[0].min(b[0]), a[1].min(b[1])];
                        let hi = [a[0].max(b[0]), a[1].max(b[1])];
                        // a new field starts with the area it is drawn in; the person then sets its own
                        let (hla, loc) = self.project.area_at(self.cur_sheet, lo);
                        self.project.fields.insert(id, Field { id, sheet: self.cur_sheet, lo, hi, hla, loc, text: String::new(), color: None, style: LineStyle::default(), width: 0.0, hide_texts: 0 });
                        self.project.touch();
                        self.sel = Some(Sel::Field(id));
                        self.props = Some(Props::Field(id));
                        self.log("I - Field inserted: set its assignment (=) and location (+); devices placed inside take them");
                    }
                    self.tool = Tool::Select;
                }
                if resp.secondary_clicked() {
                    self.tool = Tool::Select;
                }
            }
            Tool::Paste { items } => {
                if clicked {
                    if let Some(mm) = press_mm {
                        let g = self.project.settings.grid_mm;
                        self.paste_at([snap(mm[0], g), snap(mm[1], g)], &items);
                        self.tool = Tool::Select;
                    }
                }
                if resp.secondary_clicked() {
                    self.tool = Tool::Select;
                }
            }
        }
    }

    /// A wire node near `mm` that can be dragged on its own: a junction dot, bend or open
    /// end, but not a wire end sitting on a pin (move the symbol for that).
    /// Start placing new terminals on a strip (next free number each click).
    pub(crate) fn start_terminal_placement(&mut self, strip_dev: Id) {
        let Some(d) = self.project.devices.get(&strip_dev) else { return };
        let Some(c) = self.project.device_comp(d) else { return };
        if c.kind != CompKind::Terminal {
            return;
        }
        let rot = self.project.device_gates(strip_dev).first().map(|g| g.rot).unwrap_or(0);
        self.tool = Tool::PlaceTerminal { strip: d.name.clone(), hla: d.hla.clone(), loc: d.loc.clone(), comp: c.name.clone(), version: c.version, rot };
        self.dnd = true;
        self.focus_canvas = true;
    }

    pub(crate) fn hit_node(&self, mm: [f32; 2]) -> Option<Id> {
        let tol = (5.0 / self.zoom).max(0.8);
        let pins = self.project.pin_keys();
        self.project
            .nodes
            .values()
            .filter(|n| n.sheet == self.cur_sheet && !pins.contains(&pin_key(n.sheet, [n.x, n.y])))
            .map(|n| (dist2([n.x, n.y], mm).sqrt(), n.id))
            .filter(|(d, _)| *d < tol)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }

    /// Re-route from the state before the drag, so repeated moves never pile up jogs.
    fn wire_drag_to(&mut self, cur: [f32; 2]) {
        let g = self.project.settings.grid_mm;
        let sg = if self.snap_move { g } else { 0.0 };
        let Some(wd) = self.wdrag.as_mut() else { return };
        let delta = [snap(cur[0] - wd.start_mm[0], sg), snap(cur[1] - wd.start_mm[1], sg)];
        if delta == wd.last {
            return;
        }
        wd.last = delta;
        let mut p = wd.before.clone();
        match wd.grab {
            WireGrab::Segment(w) => p.drag_segment(w, delta),
            WireGrab::Node(n) => {
                let to = [snap(wd.orig[0] + delta[0], sg), snap(wd.orig[1] + delta[1], sg)];
                p.move_node(n, to, g)
            }
        }
        let sheet = self.cur_sheet;
        if p.conflicts(sheet) > wd.before.conflicts(sheet) {
            return;
        }
        p.rev = self.project.rev + 1;
        self.project = p;
        wd.moved = delta != [0.0, 0.0];
    }

    /// Mouse cursor hint: move cross over a junction/bend, resize arrows over a segment.
    pub(crate) fn hover_cursor(&mut self, ctx: &egui::Context) {
        if self.tool != Tool::Select || self.drag.is_some() {
            return;
        }
        if let Some(wd) = &self.wdrag {
            ctx.set_cursor_icon(match wd.grab {
                WireGrab::Node(_) => egui::CursorIcon::Move,
                WireGrab::Segment(_) => egui::CursorIcon::Grabbing,
            });
            return;
        }
        let Some(mm) = self.mouse_mm else { return };
        // a cross-reference is a link
        if self.resize.is_none() && self.ref_link_at(mm).is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            return;
        }
        if let Some(w) = self.resize.as_ref().map(|r| r.what).or_else(|| self.hit_handle(mm)) {
            ctx.set_cursor_icon(match w {
                ResizeWhat::Shape(id, _) if !self.project.shapes.get(&id).map(|s| s.kind.is_box() || (s.kind == ShapeKind::Cloud && s.pts.len() == 2)).unwrap_or(false) => egui::CursorIcon::Crosshair,
                ResizeWhat::Field(_, i) | ResizeWhat::Image(_, i) | ResizeWhat::Text(_, i) | ResizeWhat::Shape(_, i) => match i {
                    0 | 4 => egui::CursorIcon::ResizeNwSe,
                    2 | 6 => egui::CursorIcon::ResizeNeSw,
                    1 | 5 => egui::CursorIcon::ResizeVertical,
                    _ => egui::CursorIcon::ResizeHorizontal,
                },
            });
            return;
        }
        if self.hit_node(mm).is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::Move);
            return;
        }
        if let Some(Sel::Wire(w)) = self.hit(mm) {
            let Some((a, b)) = self.project.wires.get(&w).and_then(|wr| Some((self.project.nodes.get(&wr.a)?, self.project.nodes.get(&wr.b)?))) else { return };
            let icon = if (a.y - b.y).abs() < 0.01 {
                egui::CursorIcon::ResizeVertical
            } else if (a.x - b.x).abs() < 0.01 {
                egui::CursorIcon::ResizeHorizontal
            } else {
                egui::CursorIcon::Move
            };
            ctx.set_cursor_icon(icon);
        }
    }

    pub(crate) fn area_select(&mut self, a: [f32; 2], b: [f32; 2], add: bool) {
        let lo = [a[0].min(b[0]), a[1].min(b[1])];
        let hi = [a[0].max(b[0]), a[1].max(b[1])];
        let mut ids: Vec<Id> = self
            .project
            .gates
            .values()
            .filter(|g| g.sheet == Some(self.cur_sheet))
            .filter(|g| self.gate_bbox(g).map(|(l, h)| l[0] >= lo[0] && l[1] >= lo[1] && h[0] <= hi[0] && h[1] <= hi[1]).unwrap_or(false))
            .map(|g| g.id)
            .collect();
        ids.sort();
        let mut wids: Vec<Id> = self
            .project
            .wires
            .values()
            .filter(|w| w.sheet == self.cur_sheet)
            .filter(|w| {
                match (self.project.nodes.get(&w.a), self.project.nodes.get(&w.b)) {
                    (Some(na), Some(nb)) => {
                        na.x >= lo[0] - 0.01 && na.x <= hi[0] + 0.01 && na.y >= lo[1] - 0.01 && na.y <= hi[1] + 0.01
                            && nb.x >= lo[0] - 0.01 && nb.x <= hi[0] + 0.01 && nb.y >= lo[1] - 0.01 && nb.y <= hi[1] + 0.01
                    }
                    _ => false,
                }
            })
            .map(|w| w.id)
            .collect();
        // U10: a wire whose open end lies in the frame is taken too
        for w in self.project.wires_with_open_end_in(self.cur_sheet, lo, hi) {
            if !wids.contains(&w) {
                wids.push(w);
            }
        }
        wids.sort();
        let mut tids: Vec<Id> = self
            .project
            .texts
            .values()
            .filter(|t| t.sheet == self.cur_sheet)
            .filter(|t| {
                let w = t.text.chars().count() as f32 * t.h * 0.6;
                t.x >= lo[0] && t.x + w <= hi[0] && t.y - t.h >= lo[1] && t.y + t.h <= hi[1]
            })
            .map(|t| t.id)
            .collect();
        tids.sort();
        let mut fids: Vec<Id> = self
            .project
            .fields
            .values()
            .filter(|f| f.sheet == self.cur_sheet)
            .filter(|f| {
                let flo = [f.lo[0].min(f.hi[0]), f.lo[1].min(f.hi[1])];
                let fhi = [f.lo[0].max(f.hi[0]), f.lo[1].max(f.hi[1])];
                flo[0] >= lo[0] && flo[1] >= lo[1] && fhi[0] <= hi[0] && fhi[1] <= hi[1]
            })
            .map(|f| f.id)
            .collect();
        fids.sort();

        let mut iids: Vec<Id> = self
            .project
            .images
            .values()
            .filter(|im| im.sheet == self.cur_sheet)
            .filter(|im| im.x >= lo[0] && im.y >= lo[1] && im.x + im.w <= hi[0] && im.y + im.h <= hi[1])
            .map(|im| im.id)
            .collect();
        iids.sort();
        let sids: Vec<Id> = self
            .project
            .shapes
            .values()
            .filter(|s| s.sheet == self.cur_sheet)
            .filter(|s| {
                let (a, b) = crate::shapes::bbox(&crate::shapes::outline(s).0);
                a[0] >= lo[0] && a[1] >= lo[1] && b[0] <= hi[0] && b[1] <= hi[1]
            })
            .map(|s| s.id)
            .collect();

        if !add {
            self.clear_selection();
        }
        // remembered so Copy takes the connection lines inside this frame too (G30)
        self.sel_frame = Some((lo, hi, ids.clone()));
        for id in ids {
            if self.sel.is_none() {
                self.sel = Some(Sel::Gate(id));
            } else if !self.extra_sel.contains(&id) && self.sel != Some(Sel::Gate(id)) {
                self.extra_sel.push(id);
            }
        }
        for wid in wids {
            if self.sel.is_none() {
                self.sel = Some(Sel::Wire(wid));
            } else if !self.extra_wires.contains(&wid) && self.sel != Some(Sel::Wire(wid)) {
                self.extra_wires.push(wid);
            }
        }
        for tid in tids {
            if self.sel.is_none() {
                self.sel = Some(Sel::Text(tid));
            } else if !self.extra_texts.contains(&tid) && self.sel != Some(Sel::Text(tid)) {
                self.extra_texts.push(tid);
            }
        }
        for fid in fids {
            if self.sel.is_none() {
                self.sel = Some(Sel::Field(fid));
            } else if !self.extra_fields.contains(&fid) && self.sel != Some(Sel::Field(fid)) {
                self.extra_fields.push(fid);
            }
        }
        for iid in iids {
            if self.sel.is_none() {
                self.sel = Some(Sel::Image(iid));
            } else if !self.extra_images.contains(&iid) && self.sel != Some(Sel::Image(iid)) {
                self.extra_images.push(iid);
            }
        }
        for sid in sids {
            if self.sel.is_none() {
                self.sel = Some(Sel::Shape(sid));
            } else if !self.extra_shapes.contains(&sid) && self.sel != Some(Sel::Shape(sid)) {
                self.extra_shapes.push(sid);
            }
        }
    }

    pub(crate) fn sheet_context_menu(&mut self, resp: &egui::Response) {
        self.e3_context_menu(resp);
    }

    // ───────────── previews drawn over the sheet ─────────────

    pub(crate) fn draw_tool_preview(&self, pen: &mut EguiPen, clip: &egui::Painter, rect: Rect) {
        for gid in &self.extra_sel {
            if let Some(gi) = self.project.gates.get(gid) {
                if gi.sheet == Some(self.cur_sheet) {
                    if let Some((_, _, sym)) = self.project.gate_def(gi) {
                        render::draw_symbol_graphics(&sym, gi.rot, [gi.x, gi.y], pen, SEL);
                    }
                    if let Some((lo, hi)) = self.gate_bbox(gi) {
                        let r = Rect::from_min_max(self.to_screen(rect, [lo[0] - 1.0, lo[1] - 1.0]), self.to_screen(rect, [hi[0] + 1.0, hi[1] + 1.0]));
                        clip.rect_stroke(r, 0.0, Stroke::new(1.0, egui::Color32::from_rgb(230, 110, 0)), egui::StrokeKind::Middle);
                    }
                }
            }
        }
        for wid in &self.extra_wires {
            if let Some(wr) = self.project.wires.get(wid) {
                if wr.sheet == self.cur_sheet {
                    if let (Some(a), Some(b)) = (self.project.nodes.get(&wr.a), self.project.nodes.get(&wr.b)) {
                        pen.line([a.x, a.y], [b.x, b.y], 0.6, SEL);
                    }
                }
            }
        }
        for tid in &self.extra_texts {
            if let Some(tx) = self.project.texts.get(tid) {
                if tx.sheet == self.cur_sheet {
                    let w = tx.text.chars().count() as f32 * tx.h * 0.6;
                    pen.rect([tx.x - 0.5, tx.y - tx.h * 0.7], [tx.x + w, tx.y + tx.h * 0.7], 0.2, SEL, None);
                }
            }
        }
        for fid in &self.extra_fields {
            if let Some(fd) = self.project.fields.get(fid) {
                if fd.sheet == self.cur_sheet {
                    pen.rect(fd.lo, fd.hi, 0.5, SEL, None);
                }
            }
        }
        for iid in &self.extra_images {
            if let Some(im) = self.project.images.get(iid) {
                if im.sheet == self.cur_sheet {
                    pen.rect([im.x, im.y], [im.x + im.w, im.y + im.h], 0.5, SEL, None);
                }
            }
        }
        for sid in &self.extra_shapes {
            if let Some(sh) = self.project.shapes.get(sid).filter(|s| s.sheet == self.cur_sheet) {
                crate::shapes::draw(sh, pen, Some(SEL));
            }
        }
        if let Some((a, b)) = self.rubber {
            let r = Rect::from_two_pos(self.to_screen(rect, a), self.to_screen(rect, b));
            clip.rect_filled(r, 0.0, egui::Color32::from_rgba_unmultiplied(0, 90, 200, 24));
            clip.rect_stroke(r, 0.0, Stroke::new(1.0, c32(BLUE)), egui::StrokeKind::Middle);
        }
        let Some(mm) = self.mouse_mm else { return };
        let ui_shift = clip.ctx().input(|i| i.modifiers.shift);
        let g = self.project.settings.grid_mm;
        let at = [snap(mm[0], g), snap(mm[1], g)];
        match &self.tool {
            Tool::Wire(pts) => {
                let sp = self.snap_point(mm);
                if let Some(last) = pts.last() {
                    let free = self.project.settings.wire_free_angle ^ ui_shift;
                    let elbow = if free { *last } else { self.wire_elbow(*last, sp) };
                    // the leg still following the cursor is a dashed rubber band (G4), red where
                    // it would run through a symbol (G3)
                    let blocked = self.project.symbol_in_way(self.cur_sheet, *last, elbow).is_some() || self.project.symbol_in_way(self.cur_sheet, elbow, sp).is_some();
                    let col = if blocked { [220, 0, 0] } else { BLUE };
                    pen.dashed(*last, elbow, 0.25, col);
                    pen.dashed(elbow, sp, 0.25, col);
                    for w in pts.windows(2) {
                        pen.line(w[0], w[1], 0.25, BLUE);
                    }
                }
                yellow_dot(&clip, self.to_screen(rect, sp), 4.5);
            }
            Tool::Shape { kind, pts } => {
                let at2 = [snap(mm[0], g / 2.0), snap(mm[1], g / 2.0)];
                if !pts.is_empty() {
                    let pv = crate::shapes::preview(*kind, pts, at2, self.shape_style);
                    crate::shapes::draw(&pv, pen, None);
                    if *kind == ShapeKind::Ellipse {
                        pen.dashed(pts[0], at2, 0.15, BLUE);
                    }
                }
                let s = self.to_screen(rect, at2);
                clip.line_segment([s - egui::vec2(7.0, 0.0), s + egui::vec2(7.0, 0.0)], Stroke::new(1.0, c32(BLUE)));
                clip.line_segment([s - egui::vec2(0.0, 7.0), s + egui::vec2(0.0, 7.0)], Stroke::new(1.0, c32(BLUE)));
            }
            Tool::BatchWire { pins, pts, .. } if !pins.is_empty() => {
                let sp = self.snap_point(mm);
                let lead = self.batch_lead(pts, sp);
                let paths = self.batch_paths(pins, &lead);
                let sheet = self.cur_sheet;
                for path in &paths {
                    let blocked = path.windows(2).any(|l| self.project.symbol_in_way(sheet, l[0], l[1]).is_some());
                    let col = if blocked { [220, 0, 0] } else { BLUE };
                    for w in path.windows(2) {
                        pen.dashed(w[0], w[1], 0.25, col);
                    }
                }
                for p in pins {
                    yellow_dot(&clip, self.to_screen(rect, *p), 3.0);
                }
                yellow_dot(&clip, self.to_screen(rect, sp), 4.5);
            }
            Tool::BatchWire { start: None, .. } => {
                yellow_dot(&clip, self.to_screen(rect, at), 4.5);
            }
            Tool::PlaceComp { name, version, rot } => {
                let sym = self
                    .lib
                    .component(name, *version)
                    .and_then(|c| c.gates.first())
                    .and_then(|gd| self.lib.symbol(&gd.symbol))
                    .or_else(|| self.project.library.component(name, *version).and_then(|c| c.gates.first()).and_then(|gd| self.project.library.symbol(&gd.symbol)));
                if let Some(sym) = sym {
                    render::draw_symbol_graphics(&sym, *rot, at, pen, BLUE);
                }
            }
            Tool::PlaceGate { gate, rot } => {
                if let Some(gi) = self.project.gates.get(gate) {
                    if let Some((_, _, sym)) = self.project.gate_def(gi) {
                        render::draw_symbol_graphics(&sym, *rot, at, pen, BLUE);
                    }
                }
            }
            Tool::Paste { items } => {
                for cw in &self.paste_wires {
                    pen.line([at[0] + cw.a[0], at[1] + cw.a[1]], [at[0] + cw.b[0], at[1] + cw.b[1]], 0.25, BLUE);
                }
                for it in items {
                    let sym = self
                        .project
                        .library
                        .component(&it.comp, it.version)
                        .and_then(|c| c.gate(it.gate_no))
                        .and_then(|gd| self.project.library.symbol(&gd.symbol));
                    if let Some(sym) = sym {
                        render::draw_symbol_graphics(&sym, it.rot, [at[0] + it.dx, at[1] + it.dy], pen, BLUE);
                    }
                }
            }
            Tool::PlaceTerminal { strip, hla, loc, comp, version, rot } => {
                let sym = self.project.library.component(comp, *version).or_else(|| self.lib.component(comp, *version)).and_then(|c| c.gates.first()).and_then(|gd| self.project.library.symbol(&gd.symbol).or_else(|| self.lib.symbol(&gd.symbol)));
                if let Some(sym) = sym {
                    render::draw_symbol_graphics(&sym, *rot, at, pen, BLUE);
                }
                let no = self.project.next_terminal_no_at(strip, hla, loc);
                let s = self.project.settings.clone();
                pen.text([at[0] + 3.5, at[1] - 2.5], 2.5, &format!("{}{}{}{}", s.sep_dev, strip, s.sep_pin, no), Align::Left, false, BLUE, false);
            }
            Tool::BatchWire { start: Some(a), pins, .. } if pins.is_empty() => {
                let r = Rect::from_two_pos(self.to_screen(rect, *a), self.to_screen(rect, mm));
                clip.rect_filled(r, 0.0, egui::Color32::from_rgba_unmultiplied(230, 190, 0, 30));
                clip.rect_stroke(r, 0.0, Stroke::new(1.0, egui::Color32::from_rgb(200, 150, 0)), egui::StrokeKind::Middle);
            }
            Tool::Autoconnect { start: Some(a), .. } => {
                let r = Rect::from_two_pos(self.to_screen(rect, *a), self.to_screen(rect, mm));
                clip.rect_filled(r, 0.0, egui::Color32::from_rgba_unmultiplied(20, 150, 60, 24));
                clip.rect_stroke(r, 0.0, Stroke::new(1.0, egui::Color32::from_rgb(20, 150, 60)), egui::StrokeKind::Middle);
            }
            Tool::Field { start: Some(a) } => {
                let g = self.project.settings.grid_mm;
                let b = [snap(mm[0], g), snap(mm[1], g)];
                let r = Rect::from_two_pos(self.to_screen(rect, *a), self.to_screen(rect, b));
                clip.rect_stroke(r, 0.0, Stroke::new(1.2, egui::Color32::from_rgb(0, 130, 60)), egui::StrokeKind::Middle);
            }
            Tool::Zoom { start: Some(a) } => {
                let r = Rect::from_two_pos(self.to_screen(rect, *a), self.to_screen(rect, mm));
                clip.rect_stroke(r, 0.0, Stroke::new(1.0, c32(BLUE)), egui::StrokeKind::Middle);
            }
            _ => {}
        }
    }

    /// View options drawn over the sheet: Connection Types (a colour per signal with the signal
    /// name), symbols highlighted with "Highlight all symbols", crosshairs, middle-drag zoom frame.
    pub(crate) fn draw_overlays(&self, pen: &mut EguiPen, clip: &egui::Painter, rect: Rect, mid_start: Option<[f32; 2]>) {
        const PALETTE: [Rgb; 8] = [[200, 30, 30], [20, 110, 220], [20, 150, 60], [200, 120, 0], [150, 40, 170], [0, 150, 150], [120, 80, 30], [220, 40, 140]];
        if self.connection_types {
            let mut labelled = std::collections::HashSet::new();
            for w in self.project.wires.values().filter(|w| w.sheet == self.cur_sheet) {
                let (Some(a), Some(b)) = (self.project.nodes.get(&w.a), self.project.nodes.get(&w.b)) else { continue };
                let Some(&k) = self.derived.pot_of_node.get(&w.a) else { continue };
                let Some(pot) = self.derived.potentials.get(k) else { continue };
                let col = PALETTE[k % PALETTE.len()];
                pen.line([a.x, a.y], [b.x, b.y], 0.45, col);
                let len = (a.x - b.x).abs() + (a.y - b.y).abs();
                if len >= 12.0 && labelled.insert(k) {
                    let sig = &pot.signal;
                    let m = [(a.x + b.x) / 2.0, (a.y + b.y) / 2.0];
                    let vertical = (a.x - b.x).abs() < 0.01;
                    pen.text(if vertical { [m[0] + 1.6, m[1]] } else { [m[0], m[1] + 1.8] }, 2.0, sig, Align::Center, vertical, col, false);
                }
            }
        }
        // the net just wired: a dotted box round each of its symbols (G8)
        for gid in &self.net_boxes {
            if let Some(gi) = self.project.gates.get(gid) {
                if gi.sheet == Some(self.cur_sheet) {
                    if let Some((lo, hi)) = self.gate_bbox(gi) {
                        let (a, b) = ([lo[0] - 1.0, lo[1] - 1.0], [hi[0] + 1.0, hi[1] + 1.0]);
                        let c = egui::Color32::from_rgb(60, 60, 60);
                        let pts = [a, [b[0], a[1]], b, [a[0], b[1]], a].map(|q| self.to_screen(rect, q));
                        for w in pts.windows(2) {
                            clip.extend(egui::Shape::dashed_line(&[w[0], w[1]], Stroke::new(1.0, c), 2.0, 2.0));
                        }
                    }
                }
            }
        }
        for gid in &self.hi_gates {
            if let Some(gi) = self.project.gates.get(gid) {
                if gi.sheet == Some(self.cur_sheet) {
                    // as in the original: a thick magenta frame round the symbol, which keeps its
                    // own colours (the frame grows with the zoom, about 1 mm wide)
                    if let Some((lo, hi)) = self.gate_bbox(gi) {
                        let r = Rect::from_min_max(self.to_screen(rect, [lo[0] - 1.5, lo[1] - 1.5]), self.to_screen(rect, [hi[0] + 1.5, hi[1] + 1.5]));
                        let w = (self.zoom * 1.0).clamp(2.0, 9.0);
                        clip.rect_stroke(r, 2.0, Stroke::new(w, egui::Color32::from_rgb(255, 0, 255)), egui::StrokeKind::Outside);
                    }
                }
            }
        }
        if let Some(mm) = self.mouse_mm {
            if self.crosshair {
                let s = self.to_screen(rect, mm);
                let c = egui::Color32::from_rgb(120, 120, 120);
                clip.line_segment([egui::pos2(rect.min.x, s.y), egui::pos2(rect.max.x, s.y)], Stroke::new(1.0, c));
                clip.line_segment([egui::pos2(s.x, rect.min.y), egui::pos2(s.x, rect.max.y)], Stroke::new(1.0, c));
            }
            if let Some(a) = mid_start {
                let r = Rect::from_two_pos(self.to_screen(rect, a), self.to_screen(rect, mm));
                clip.rect_stroke(r, 0.0, Stroke::new(1.0, c32(BLUE)), egui::StrokeKind::Middle);
            }
        }
    }

    // ───────────── small command windows ─────────────

    pub(crate) fn command_windows(&mut self, ctx: &egui::Context) {
        if self.show_keys {
            self.shortcuts_window(ctx);
        }
        if self.show_search {
            self.refresh();
            let mut open = true;
            let mut goto_gate: Option<(Id, Id, [f32; 2])> = None;
            let mut goto_wire: Option<(Id, Id, [f32; 2])> = None;
            let mut net: Option<usize> = None;
            crate::dialog::Dialog::new("Search").open(&mut open).default_width(440.0).resizable(true).show(ctx, |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("device, terminal or signal name (* and ? wildcards)"));
                if !r.has_focus() && self.search.is_empty() {
                    r.request_focus();
                }
                let q = self.search.trim().to_string();
                if q.is_empty() {
                    return;
                }
                ui.separator();
                egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                    let mut hits: Vec<(String, Id)> = self
                        .project
                        .devices
                        .values()
                        .filter_map(|d| {
                            let mut n = self.project.designation(d);
                            if self.project.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
                                n = format!("{n}:{}", d.pin_names.values().next().cloned().unwrap_or_default());
                            }
                            crate::model::text_matches(&n, &q).then_some((n, d.id))
                        })
                        .collect();
                    hits.sort_by(|a, b| natural(&a.0).cmp(&natural(&b.0)));
                    for (n, id) in hits.iter().take(120) {
                        let g = self.project.device_gates(*id).into_iter().find(|g| g.sheet.is_some()).cloned();
                        let place = g.as_ref().map(|g| crate::engine::gate_ref(&self.project, g, None)).unwrap_or_else(|| "not placed".into());
                        if ui.selectable_label(false, format!("{n}    {place}")).clicked() {
                            if let Some(g) = g {
                                goto_gate = Some((g.sheet.unwrap(), g.id, [g.x, g.y]));
                            }
                        }
                    }
                    // G46: list every matching signal pin and wire-segment occurrence; clicking jumps and selects it
                    let sig_occ = crate::engine::find_signal_occurrences(&self.project, &self.derived, &q);
                    if !sig_occ.is_empty() {
                        ui.separator();
                        ui.strong(format!("Signal occurrences ({})", sig_occ.len()));
                        for occ in sig_occ.iter().take(200) {
                            if ui.selectable_label(false, &occ.label).clicked() {
                                if let Some(gid) = occ.gate {
                                    goto_gate = Some((occ.sheet, gid, occ.pos));
                                } else if let Some(wid) = occ.wire {
                                    goto_wire = Some((occ.sheet, wid, occ.pos));
                                }
                            }
                        }
                    }
                    for (i, p) in self.derived.potentials.iter().enumerate() {
                        if !p.pins.is_empty() && crate::model::text_matches(&p.signal, &q) && ui.selectable_label(false, format!("Highlight whole net: {}", p.signal)).clicked() {
                            net = Some(i);
                        }
                    }
                });
            });
            if let Some((s, g, pos)) = goto_gate {
                self.goto_sheet(s);
                self.clear_selection();
                self.sel = Some(Sel::Gate(g));
                self.center_on = Some(pos);
            }
            if let Some((s, w, pos)) = goto_wire {
                self.goto_sheet(s);
                self.clear_selection();
                self.sel = Some(Sel::Wire(w));
                self.center_on = Some(pos);
            }
            if let Some(k) = net {
                self.hi_nets.clear();
                self.hi_nets.insert(k);
            }
            self.show_search = open;
        }
        if self.show_replace {
            let mut open = true;
            let mut replace = false;
            let mut goto: Option<Id> = None;
            crate::dialog::Dialog::new("Replace").open(&mut open).default_width(520.0).resizable(true).show(ctx, |ui| {
                egui::Grid::new("replace_fields").num_columns(2).show(ui, |ui| {
                    ui.label("Find what");
                    let r = ui.add(egui::TextEdit::singleline(&mut self.replace_find).desired_width(360.0));
                    // Focus Find what on opening, but never take focus away from Replace with.
                    if self.replace_find.is_empty() && ui.ctx().memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                    ui.end_row();
                    ui.label("Replace with");
                    ui.add(egui::TextEdit::singleline(&mut self.replace_with).desired_width(360.0));
                    ui.end_row();
                });
                let o = &mut self.replace_opts;
                ui.horizontal(|ui| {
                    ui.checkbox(&mut o.match_case, "Match case");
                    ui.checkbox(&mut o.whole_word, "Whole word");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Look in:");
                    ui.checkbox(&mut o.texts, "Free texts");
                    ui.checkbox(&mut o.sheets, "Sheet titles and attributes");
                    ui.checkbox(&mut o.devices, "Device functions, symbol texts and attributes");
                    ui.checkbox(&mut o.project, "Project attributes");
                });
                ui.label(egui::RichText::new("Designations, wire numbers and cross-references are derived: rename or renumber them instead.").small().weak());
                ui.separator();
                let hits = if self.replace_find.is_empty() { vec![] } else { self.project.replace_preview(&self.replace_find, &self.replace_with, &self.replace_opts) };
                ui.label(format!("{} texts would change", hits.len()));
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for h in hits.iter().take(300) {
                        let r = ui.selectable_label(false, format!("{}:  {}  →  {}", h.what, h.before, h.after));
                        if r.clicked() {
                            goto = h.sheet;
                        }
                    }
                });
                ui.separator();
                if ui.add_enabled(!hits.is_empty(), egui::Button::new("Replace All")).clicked() {
                    replace = true;
                }
            });
            if let Some(s) = goto {
                self.goto_sheet(s);
            }
            if replace {
                self.replace_texts();
            }
            self.show_replace = open;
        }
        if let Some(mut dlg) = self.sig_pins.take() {
            let mut open = true;
            let (mut ok, mut cancel) = (false, false);
            crate::dialog::Dialog::new("Change Signals on Selected Pins").open(&mut open).default_width(560.0).resizable(true).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Signals");
                    ui.add(egui::TextEdit::singleline(&mut dlg.list).desired_width(260.0).hint_text("DI0..DI7  or  L1..L3, N, PE"));
                    let names = crate::engine::expand_signal_list(&dlg.list);
                    if ui.add_enabled(!names.is_empty(), egui::Button::new("Fill in order")).on_hover_text("Give the listed names to the pins from the top; the rest stay as they are").clicked() {
                        for (r, n) in dlg.rows.iter_mut().zip(names) {
                            r.edit = n;
                        }
                    }
                    if ui.button("Clear all").clicked() {
                        for r in dlg.rows.iter_mut() {
                            r.edit.clear();
                        }
                    }
                });
                ui.label("Pins with the same signal are one signal, also without a wire between them. Empty: the pin takes its signal from the drawing.");
                ui.separator();
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    egui::Grid::new("sig_pins").num_columns(3).striped(true).show(ui, |ui| {
                        ui.strong("Pin");
                        ui.strong("Signal now");
                        ui.strong("Pin signal");
                        ui.end_row();
                        for r in dlg.rows.iter_mut() {
                            ui.label(&r.label);
                            ui.label(&r.signal);
                            ui.add(egui::TextEdit::singleline(&mut r.edit).desired_width(160.0));
                            ui.end_row();
                        }
                    });
                });
                ui.separator();
                let changed = dlg.rows.iter().filter(|r| r.edit.trim() != r.own).count();
                ui.horizontal(|ui| {
                    if ui.add_enabled(changed > 0, egui::Button::new(format!("OK ({changed} pins)"))).clicked() {
                        ok = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
            if ok {
                self.apply_change_signals(&dlg);
            }
            if open && !ok && !cancel {
                self.sig_pins = Some(dlg);
            }
        }
        if let Some(mut dlg) = self.paste_ext_dlg.take() {
            let mut open = true;
            let (mut ok, mut cancel) = (false, false);
            crate::dialog::Dialog::new("Paste Extended").open(&mut open).default_width(420.0).resizable(true).show(ctx, |ui| {
                egui::Grid::new("paste_ext_area").num_columns(2).show(ui, |ui| {
                    ui.label("=HLA");
                    ui.add(egui::TextEdit::singleline(&mut dlg.hla).desired_width(160.0).hint_text("where it lands"));
                    ui.end_row();
                    ui.label("+LOC");
                    ui.add(egui::TextEdit::singleline(&mut dlg.loc).desired_width(160.0).hint_text("where it lands"));
                    ui.end_row();
                });
                ui.checkbox(&mut dlg.keep_names, "Keep the copied names where they are free");
                ui.separator();
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    egui::Grid::new("paste_ext_rows").num_columns(2).striped(true).show(ui, |ui| {
                        ui.strong("Copied");
                        ui.strong("New name");
                        ui.end_row();
                        for r in dlg.rows.iter_mut() {
                            ui.label(&r.1);
                            ui.add(egui::TextEdit::singleline(&mut r.2).desired_width(140.0).hint_text("next free"));
                            ui.end_row();
                        }
                    });
                });
                ui.label("Empty fields: the next free name, and the =HLA / +LOC of the place where the symbols land. A name in use there is not taken.");
                ui.horizontal(|ui| {
                    if ui.button("Paste").clicked() {
                        ok = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
            if ok {
                self.start_paste_extended(dlg);
            } else if open && !cancel {
                self.paste_ext_dlg = Some(dlg);
            }
        }
        if let Some(mut dlg) = self.attr_text.take() {
            use crate::app::AttrTextOf;
            let mut open = true;
            let (mut ok, mut cancel) = (false, false);
            let sel_dev = match self.sel {
                Some(Sel::Gate(g)) => self.project.gates.get(&g).map(|g| g.device),
                _ => None,
            };
            let dev_id = match dlg.owner {
                AttrTextOf::Device(d) => Some(d),
                _ => sel_dev,
            };
            let choices = crate::app::attr_text_choices(&self.project, self.cur_sheet, dlg.owner);
            crate::dialog::Dialog::new("Attribute Text").open(&mut open).default_width(380.0).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Of");
                    let before = dlg.owner;
                    if let Some(d) = dev_id {
                        let label = self.project.devices.get(&d).map(|x| format!("Device {}", self.project.designation(x))).unwrap_or_default();
                        ui.radio_value(&mut dlg.owner, AttrTextOf::Device(d), label);
                    }
                    ui.radio_value(&mut dlg.owner, AttrTextOf::Sheet, "Sheet");
                    ui.radio_value(&mut dlg.owner, AttrTextOf::Project, "Project");
                    if dlg.owner != before {
                        dlg.pick = 0;
                    }
                });
                if dev_id.is_none() {
                    ui.label("Select a symbol first to show one of its device's attributes.");
                }
                let shown = choices.get(dlg.pick).map(|c| c.0.clone()).unwrap_or_default();
                egui::ComboBox::from_label("Attribute").selected_text(shown).width(220.0).show_ui(ui, |ui| {
                    for (i, (name, _)) in choices.iter().enumerate() {
                        ui.selectable_value(&mut dlg.pick, i, name);
                    }
                });
                ui.checkbox(&mut dlg.show_name, "Show the name too (NAME=VALUE)");
                if let Some((name, token)) = choices.get(dlg.pick) {
                    let probe = FreeText { id: 0, sheet: self.cur_sheet, x: 0.0, y: 0.0, h: 2.5, text: if dlg.show_name { format!("{name}={token}") } else { token.clone() }, style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: dev_id.filter(|_| matches!(dlg.owner, AttrTextOf::Device(_))), field: None, field_part: Default::default() };
                    let v = crate::render::free_text_string(&self.project, &probe);
                    ui.label(format!("Shows now: {}", if v.trim().is_empty() { "(empty)".to_string() } else { v }));
                }
                ui.label("The text follows the attribute: change the value and the drawing shows the new one.");
                ui.horizontal(|ui| {
                    if ui.add_enabled(!choices.is_empty(), egui::Button::new("Place")).clicked() {
                        ok = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
            if ok {
                self.place_attr_text(&dlg);
            } else if open && !cancel {
                self.attr_text = Some(dlg);
            }
        }
        if let Some(mut dlg) = self.sort_strip.take() {
            use crate::model::StripSort;
            let mut open = true;
            let (mut ok, mut cancel) = (false, false);
            crate::dialog::Dialog::new("Sort Terminals").open(&mut open).default_width(360.0).show(ctx, |ui| {
                ui.label(format!("Strip -{}", dlg.strip));
                ui.add_space(4.0);
                ui.radio_value(&mut dlg.how, StripSort::PinName, "Terminal number (1, 2, 10, PE)");
                ui.radio_value(&mut dlg.how, StripSort::Columns, "Placement: sheet, column by column, top to bottom");
                ui.radio_value(&mut dlg.how, StripSort::Rows, "Placement: sheet, row by row, left to right");
                ui.label("Terminals that are not placed go to the end in their current order.");
                ui.separator();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut dlg.renumber, "Renumber afterwards from");
                    ui.add_enabled(dlg.renumber, egui::DragValue::new(&mut dlg.start).range(0..=99999));
                });
                ui.label(if dlg.renumber { "Terminal numbers change: 1, 2, 3 … in the new order." } else { "Terminal numbers stay as they are; only the order on the strip changes." });
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        ok = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
            if ok {
                self.apply_sort_strip(&dlg);
            } else if open && !cancel {
                self.sort_strip = Some(dlg);
            }
        }
        if let Some(mut dlg) = self.sig_name.take() {
            let mut open = true;
            let (mut ok, mut cancel) = (false, false);
            crate::dialog::Dialog::new("Signal Properties").open(&mut open).default_width(380.0).show(ctx, |ui| {
                egui::Grid::new("sig_name").num_columns(2).show(ui, |ui| {
                    ui.label("Signal");
                    ui.label(if dlg.named { dlg.old.clone() } else { format!("{} (no name yet)", dlg.old) });
                    ui.end_row();
                    ui.label("Pins");
                    ui.label(dlg.pins.to_string());
                    ui.end_row();
                    ui.label("Name");
                    let r = ui.add(egui::TextEdit::singleline(&mut dlg.edit).desired_width(200.0));
                    if !dlg.focused {
                        r.request_focus();
                        dlg.focused = true;
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        ok = true;
                    }
                    ui.end_row();
                });
                ui.label(if dlg.named { "Renames the signal on every pin and signal reference that carries it." } else { "The name is stored on the first device pin of the signal." });
                if let Some(e) = &dlg.error {
                    ui.colored_label(egui::Color32::from_rgb(200, 30, 30), e);
                }
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        ok = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
            let mut keep = open && !cancel;
            if ok {
                match self.apply_signal_name(&dlg) {
                    Ok(_) => keep = false,
                    Err(e) => dlg.error = Some(e),
                }
            }
            if keep {
                self.sig_name = Some(dlg);
            }
        }
        if self.show_coords {
            let mut open = true;
            let mut apply = false;
            crate::dialog::Dialog::new("Input Coordinates").open(&mut open).default_width(260.0).show(ctx, |ui| {
                egui::Grid::new("coords").num_columns(2).show(ui, |ui| {
                    ui.label("X (mm)");
                    ui.add(egui::DragValue::new(&mut self.coord[0]).speed(1.0));
                    ui.end_row();
                    ui.label("Y (mm)");
                    ui.add(egui::DragValue::new(&mut self.coord[1]).speed(1.0));
                    ui.end_row();
                });
                ui.checkbox(&mut self.coord_relative, "Relative to the last point / selected symbol");
                ui.label("Acts as a click at this point in the current command (connection, placement, text, move).");
                if ui.button("Apply").clicked() {
                    apply = true;
                }
            });
            if apply {
                let mut p = self.coord;
                if self.coord_relative {
                    let base = match (&self.tool, self.sel) {
                        (Tool::Wire(pts), _) if !pts.is_empty() => *pts.last().unwrap(),
                        (_, Some(Sel::Gate(g))) => self.project.gates.get(&g).map(|g| [g.x, g.y]).unwrap_or([0.0, 0.0]),
                        _ => [0.0, 0.0],
                    };
                    p = [base[0] + p[0], base[1] + p[1]];
                }
                if self.tool == Tool::Select {
                    if let Some(o) = self.selection_anchor() {
                        self.begin_move(o, false);
                        self.move_to(p);
                        self.end_move(true);
                    }
                } else {
                    self.pending_click = Some(p);
                }
            }
            self.show_coords = open;
        }
        if self.show_rotdlg {
            let mut open = true;
            let mut set: Option<u8> = None;
            let mut f: Option<fn(u8) -> u8> = None;
            crate::dialog::Dialog::new("Rotation / Mirroring").open(&mut open).default_width(260.0).show(ctx, |ui| {
                let cur = match self.selection_snapshot().single() {
                    Some(Sel::Gate(g)) => self.project.gates.get(&g).map(|g| self.project.gate_look(g)),
                    _ => None,
                };
                let Some(cur) = cur else {
                    ui.label("Select exactly one symbol first.");
                    return;
                };
                ui.label(format!("Current: {}°{}", (cur & 3) as u32 * 90, if cur & MIRROR != 0 { ", mirrored" } else { "" }));
                ui.horizontal(|ui| {
                    for (i, a) in ["0°", "90°", "180°", "270°"].iter().enumerate() {
                        if ui.selectable_label(cur & 3 == i as u8, *a).clicked() {
                            set = Some((cur & MIRROR) | i as u8);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Mirror on X-axis").clicked() {
                        f = Some(mirror_x);
                    }
                    if ui.button("Mirror on Y-axis").clicked() {
                        f = Some(mirror_y);
                    }
                });
            });
            if let Some(r) = set {
                self.set_orientation(r);
            }
            if let Some(f) = f {
                self.reorient_selected(f);
            }
            self.show_rotdlg = open;
        }
    }
}

// ───────────── selection handles (resize) ─────────────

/// What a selection handle changes: a field's or image's edge/corner (0 = top left, clockwise
/// to 7 = left edge) or a free text's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ResizeWhat {
    Field(Id, u8),
    Image(Id, u8),
    Text(Id, u8),
    /// a drawn shape: box handle (rectangle, circle) or point number
    Shape(Id, u8),
}

#[derive(Clone)]
pub(crate) struct Resize {
    pub what: ResizeWhat,
    pub before: Project,
}

/// The box of a free text on the sheet (as drawn and picked).
pub(crate) fn text_box(p: &Project, t: &FreeText) -> ([f32; 2], [f32; 2]) {
    let l = render::free_text_layout(t, &render::free_text_string(p, t));
    (l.lo, l.hi)
}

fn norm(lo: [f32; 2], hi: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    ([lo[0].min(hi[0]), lo[1].min(hi[1])], [lo[0].max(hi[0]), lo[1].max(hi[1])])
}

impl App {
    /// Handles of the single selected field, image or text: (what, point).
    pub(crate) fn selection_handles(&self) -> Vec<(ResizeWhat, [f32; 2])> {
        match self.selection_snapshot().single() {
            Some(Sel::Field(id)) => match self.project.fields.get(&id) {
                Some(f) => {
                    let (lo, hi) = norm(f.lo, f.hi);
                    rect_handles(lo, hi).iter().enumerate().map(|(i, p)| (ResizeWhat::Field(id, i as u8), *p)).collect()
                }
                None => vec![],
            },
            Some(Sel::Image(id)) => match self.project.images.get(&id) {
                Some(im) => rect_handles([im.x, im.y], [im.x + im.w, im.y + im.h]).iter().enumerate().map(|(i, p)| (ResizeWhat::Image(id, i as u8), *p)).collect(),
                None => vec![],
            },
            Some(Sel::Shape(id)) => match self.project.shapes.get(&id) {
                Some(s) => crate::shapes::handles(s).into_iter().enumerate().map(|(i, p)| (ResizeWhat::Shape(id, i as u8), p)).collect(),
                None => vec![],
            },
            Some(Sel::Text(id)) => match self.project.texts.get(&id) {
                Some(t) => {
                    let (lo, hi) = text_box(&self.project, t);
                    rect_handles(lo, hi).iter().enumerate().map(|(i, p)| (ResizeWhat::Text(id, i as u8), *p)).collect()
                }
                None => vec![],
            },
            _ => vec![],
        }
    }

    /// The handle under a sheet point (5 px around it).
    pub(crate) fn hit_handle(&self, mm: [f32; 2]) -> Option<ResizeWhat> {
        let tol = 5.0 / self.zoom.max(0.01);
        self.selection_handles().into_iter().find(|(_, p)| (p[0] - mm[0]).abs() <= tol && (p[1] - mm[1]).abs() <= tol).map(|h| h.0)
    }

    /// Follow a handle drag: edges on the half grid, text height in 0.1 mm steps.
    pub(crate) fn resize_to(&mut self, cur: [f32; 2]) {
        let Some(r) = self.resize.clone() else { return };
        let g = (self.project.settings.grid_mm / 2.0).max(0.5);
        let q = [snap(cur[0], g), snap(cur[1], g)];
        match r.what {
            ResizeWhat::Field(id, i) => {
                let Some(f0) = r.before.fields.get(&id) else { return };
                let (lo, hi) = norm(f0.lo, f0.hi);
                let (lo, hi) = drag_rect(lo, hi, i, q, g);
                if let Some(f) = self.project.fields.get_mut(&id) {
                    f.lo = lo;
                    f.hi = hi;
                }
            }
            ResizeWhat::Image(id, i) => {
                let Some(im0) = r.before.images.get(&id) else { return };
                let (lo, hi) = drag_rect([im0.x, im0.y], [im0.x + im0.w, im0.y + im0.h], i, cur, 1.0);
                if let Some(im) = self.project.images.get_mut(&id) {
                    im.x = lo[0];
                    im.y = lo[1];
                    im.w = hi[0] - lo[0];
                    im.h = hi[1] - lo[1];
                }
            }
            ResizeWhat::Shape(id, i) => {
                let Some(s0) = r.before.shapes.get(&id) else { return };
                let fine = [snap(cur[0], g / 2.0), snap(cur[1], g / 2.0)];
                let pts = crate::shapes::drag_handle(s0, i as usize, fine);
                if let Some(s) = self.project.shapes.get_mut(&id) {
                    s.pts = pts;
                }
            }
            ResizeWhat::Text(id, i) => {
                // the box changes, the text wraps in it; its size stays (format bar)
                let Some(t0) = r.before.texts.get(&id) else { return };
                let (lo0, hi0) = text_box(&self.project, t0);
                let fine = [snap(cur[0], 0.5), snap(cur[1], 0.5)];
                let (lo, hi) = drag_rect(lo0, hi0, i, fine, (t0.h * 1.4).max(1.0));
                if let Some(t) = self.project.texts.get_mut(&id) {
                    t.x = t0.x + (lo[0] - lo0[0]);
                    t.y = t0.y + (lo[1] - lo0[1]);
                    // a side handle sets the width only, a top/bottom one the height only
                    if i != 1 && i != 5 {
                        t.w = hi[0] - lo[0];
                    }
                    if i != 3 && i != 7 {
                        t.bh = hi[1] - lo[1];
                    }
                }
            }
        }
        self.project.touch();
    }
}

/// The connection cursor: a yellow dot with a dark rim (visible on white paper and on lines).
pub(crate) fn yellow_dot(p: &egui::Painter, at: egui::Pos2, r: f32) {
    p.circle(at, r, egui::Color32::from_rgb(255, 214, 0), Stroke::new(1.0, egui::Color32::from_rgb(120, 90, 0)));
}

/// Pins in a row side by side (they differ in x more than in y): their wires leave vertically.
pub(crate) fn batch_row_is_horizontal(pins: &[[f32; 2]]) -> bool {
    let span = |k: usize| pins.iter().map(|p| p[k]).fold(f32::MIN, f32::max) - pins.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
    span(0) >= span(1)
}

impl App {
    /// The free pins (no connection yet) inside a window, in their row's order.
    pub(crate) fn batch_pins_in(&self, a: [f32; 2], b: [f32; 2]) -> Vec<[f32; 2]> {
        let (lo, hi) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
        let sheet = self.cur_sheet;
        let mut v: Vec<[f32; 2]> = self
            .derived
            .pins
            .iter()
            .filter(|p| p.sheet == sheet && p.pos[0] >= lo[0] - 0.01 && p.pos[0] <= hi[0] + 0.01 && p.pos[1] >= lo[1] - 0.01 && p.pos[1] <= hi[1] + 0.01)
            .filter(|p| self.project.node_at(sheet, p.pos).is_none())
            .map(|p| p.pos)
            .collect();
        v.sort_by(|p, q| p[0].total_cmp(&q[0]).then(p[1].total_cmp(&q[1])));
        v.dedup_by(|p, q| dist2(*p, *q) < 1e-4);
        let k = if batch_row_is_horizontal(&v) { 0 } else { 1 };
        v.sort_by(|p, q| p[k].total_cmp(&q[k]));
        v
    }

    /// The lead connection with its next leg to `sp`: one bend, the first leg across the pin row.
    pub(crate) fn batch_lead(&self, pts: &[[f32; 2]], sp: [f32; 2]) -> Vec<[f32; 2]> {
        let mut v = pts.to_vec();
        let Some(last) = v.last().copied() else { return vec![sp] };
        if (last[0] - sp[0]).abs() > 0.01 && (last[1] - sp[1]).abs() > 0.01 {
            v.push(if self.wire_vfirst { [last[0], sp[1]] } else { [sp[0], last[1]] });
        }
        if dist2(last, sp) > 1e-4 {
            v.push(sp);
        }
        v
    }

    /// Every pin's connection alongside the lead; an end next to a free pin on its line ends there.
    pub(crate) fn batch_paths(&self, pins: &[[f32; 2]], lead: &[[f32; 2]]) -> Vec<Vec<[f32; 2]>> {
        let sheet = self.cur_sheet;
        let mut paths = crate::geom::ribbon(pins, lead);
        let g = self.project.settings.grid_mm.max(0.5);
        for path in paths.iter_mut().skip(1) {
            if path.len() < 2 {
                continue;
            }
            let (a, e) = (path[path.len() - 2], path[path.len() - 1]);
            let horizontal = (a[1] - e[1]).abs() < 1e-3;
            let near = self
                .derived
                .pins
                .iter()
                .filter(|p| p.sheet == sheet && !pins.iter().any(|q| dist2(*q, p.pos) < 1e-4))
                .map(|p| p.pos)
                .filter(|p| if horizontal { (p[1] - e[1]).abs() < 0.05 && (p[0] - e[0]).abs() <= g } else { (p[0] - e[0]).abs() < 0.05 && (p[1] - e[1]).abs() <= g })
                .min_by(|p, q| dist2(*p, e).total_cmp(&dist2(*q, e)));
            if let Some(p) = near {
                *path.last_mut().unwrap() = p;
            }
        }
        paths
    }
}

impl App {
    /// Help ▸ Keyboard Shortcuts: every command with its keys; any key can be mapped to another.
    pub(crate) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        use crate::keymap::{self, Cmd, Shortcut};
        let mut km = keymap::get();
        let mut changed = false;
        // the key for the command waiting for one
        // (not while the filter box is being typed in)
        if let Some(c) = self.key_capture.filter(|_| !ctx.text_edit_focused()) {
            if let Some((key, m)) = keymap::pressed_key(ctx) {
                if key == Key::Escape {
                    // Esc cancels the capture only; the window stays open
                    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
                    self.key_capture = None;
                } else if Shortcut::reserved(key) {
                    self.log("W - Esc and the arrow keys keep their meaning");
                } else {
                    let sc = Shortcut::new(key, m.command, m.shift, m.alt);
                    let add = self.key_capture_add;
                    let taken = if add { km.add(c, sc) } else { km.assign(c, sc) };
                    if let Some(o) = taken {
                        self.log(format!("I - {} moved from \"{}\" to \"{}\"", sc.label(), o.name(), c.name()));
                    }
                    self.key_capture = None;
                    changed = true;
                }
            }
        }
        let mut open = true;
        crate::dialog::Dialog::new("Keyboard shortcuts").open(&mut open).default_size([560.0, 600.0]).show(ctx, |ui| {
            ui.label("Change: press the new key (with Ctrl / Shift / Alt if wanted) · Add: one more key · Esc cancels. Kept for the next session.");
            ui.horizontal(|ui| {
                ui.label("Filter");
                ui.add(egui::TextEdit::singleline(&mut self.key_filter).desired_width(160.0));
                if ui.button("Reset all").clicked() {
                    km = keymap::KeyMap::default();
                    changed = true;
                }
            });
            ui.separator();
            let f = self.key_filter.to_lowercase();
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("keys").striped(true).spacing([14.0, 3.0]).num_columns(3).show(ui, |ui| {
                    ui.strong("Command");
                    ui.strong("Keys");
                    ui.label("");
                    ui.end_row();
                    for c in Cmd::ALL {
                        let keys = km.label(c);
                        if !f.is_empty() && !c.name().to_lowercase().contains(&f) && !keys.to_lowercase().contains(&f) {
                            continue;
                        }
                        ui.label(c.name());
                        if self.key_capture == Some(c) {
                            ui.colored_label(egui::Color32::from_rgb(200, 120, 0), "press a key…");
                        } else {
                            let t = egui::RichText::new(if keys.is_empty() { "—".to_string() } else { keys });
                            ui.label(if km.is_default(c) { t } else { t.strong() });
                        }
                        ui.horizontal(|ui| {
                            let ch = ui.small_button("Change");
                            if ch.clicked() {
                                // the button lets go of the keyboard, so Space or Enter map like any key
                                ch.surrender_focus();
                                self.key_capture = Some(c);
                                self.key_capture_add = false;
                            }
                            let ad = ui.small_button("Add");
                            if ad.clicked() {
                                ad.surrender_focus();
                                self.key_capture = Some(c);
                                self.key_capture_add = true;
                            }
                            if ui.add_enabled(!km.keys(c).is_empty(), egui::Button::new("Clear").small()).clicked() {
                                km.clear(c);
                                changed = true;
                            }
                            if ui.add_enabled(!km.is_default(c), egui::Button::new("Default").small()).clicked() {
                                km.reset(c);
                                changed = true;
                            }
                        });
                        ui.end_row();
                    }
                    ui.label("Abort");
                    ui.label("Esc");
                    ui.weak("fixed");
                    ui.end_row();
                    ui.label("Move the selection by one grid");
                    ui.label("Arrow keys");
                    ui.weak("fixed");
                    ui.end_row();
                });
            });
        });
        if changed {
            keymap::set(km);
        }
        if !open {
            self.key_capture = None;
        }
        self.show_keys = open;
    }
}
