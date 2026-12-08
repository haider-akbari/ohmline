//! Drafting input: mouse on the sheet and the keyboard commands.
//!
//! The keys follow the reference product's default shortcut table (accelerator table 2001 in
//! E3.series.exe, read from its resources; see the list in `SHORTCUTS`).

use crate::app::*;
use crate::geom::*;
use crate::model::*;
use crate::render::{self, Pen, Rgb};
use eframe::egui::{self, vec2, Key, Rect, Stroke};

/// (keys, command, how Ohmline handles it). Order and keys follow the reference defaults.
pub(crate) const SHORTCUTS: &[(&str, &str, &str)] = &[
    ("C", "Insert connection (wire)", "yes"),
    ("Space", "Corner – route the next bend the other way", "yes (while drawing a connection)"),
    ("Backspace", "Back – remove the last connection point", "yes (while drawing a connection)"),
    ("D", "Place last symbol again", "yes"),
    ("R", "Rotate", "yes (selected symbol or symbol being placed)"),
    ("X", "Mirror on X-axis", "yes"),
    ("Y", "Mirror on Y-axis", "yes"),
    ("Ctrl+T", "Rotation / mirroring…", "yes"),
    ("Ctrl+M", "Move (symbol follows the cursor, click to drop)", "yes"),
    ("W", "Snap move mode on/off", "yes"),
    ("T", "Text", "yes"),
    ("O", "Fit to window", "yes"),
    ("Z", "Zoom window (click two corners)", "yes"),
    ("J", "Adjust zoom (zoom to selection / used area)", "yes"),
    ("+ / =", "Zoom in", "yes"),
    ("- ", "Zoom out", "yes"),
    ("N", "Select next object", "yes"),
    ("P", "Input coordinates", "yes"),
    ("S", "Settings…", "yes (project settings)"),
    ("F2", "Rename / properties of selection", "yes"),
    ("F3", "Search…", "yes"),
    ("Shift+F3", "Reset highlight", "yes"),
    ("F5", "Refresh", "yes"),
    ("F6", "Highlight signal", "yes"),
    ("Shift+F6", "Reset highlight signal", "yes"),
    ("F11", "Full screen", "yes"),
    ("F12", "Save as…", "yes"),
    ("Ctrl+N / Ctrl+O / Ctrl+S", "New / Open / Save", "yes"),
    ("Ctrl+P", "Print (exports a PDF)", "yes"),
    ("Ctrl+Z / Alt+Backspace", "Undo", "yes"),
    ("Ctrl+Y", "Redo", "yes"),
    ("Ctrl+A", "Select all (symbols on this sheet)", "yes"),
    ("Ctrl+C / Ctrl+Insert", "Copy", "yes (symbols)"),
    ("Ctrl+X / Shift+Delete", "Cut", "yes (symbols)"),
    ("Ctrl+V / Shift+Insert", "Paste (follows the cursor)", "yes (symbols)"),
    ("Ctrl+D", "Duplicate", "yes"),
    ("Delete", "Delete", "yes"),
    ("Esc", "Abort", "yes"),
    ("Page Up / Page Down", "Previous / next sheet", "yes"),
    ("Home / End", "First / last sheet", "yes"),
    ("Arrow keys", "Move the cursor by one grid", "moves the selected symbol by one grid"),
    ("? / F1", "Help contents", "shows this list"),
    ("Shift+C", "Bus connection", "not yet"),
    ("B", "Curve connection", "not yet"),
    ("L", "Levels…", "not yet"),
    ("M", "Dimension", "not yet"),
    ("Q", "Assign cable", "not yet"),
    ("Ctrl+W", "Change signals on selected pins", "not yet"),
    ("Ctrl+L / Ctrl+U", "Lock / unlock objects", "not yet"),
];

const BLUE: Rgb = [0, 90, 200];
const SEL: Rgb = [230, 110, 0];

impl App {
    // ───────────── keyboard ─────────────

    pub(crate) fn handle_keys(&mut self, ctx: &egui::Context) {
        // after a copy or cut, put a note in the system clipboard too: the window system only
        // reports Ctrl+V when the clipboard holds text
        if std::mem::take(&mut self.clip_sys) {
            let names: Vec<String> = self.clipboard.iter().filter_map(|c| self.project.devices.get(&c.dev_key).map(|d| self.project.designation(d))).collect();
            ctx.copy_text(format!("Ohmline symbols: {}", names.join(", ")));
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let m = ctx.input(|i| i.modifiers);
        let plain = !m.command && !m.shift && !m.alt;
        let p = |key: Key| ctx.input(|i| i.key_pressed(key));
        let k = |key: Key| plain && p(key);
        let ctrl = |key: Key| m.command && !m.shift && !m.alt && p(key);
        let shift = |key: Key| m.shift && !m.command && !m.alt && p(key);
        // the window system turns Ctrl+C / Ctrl+X / Ctrl+V into clipboard events, not key presses
        let (ev_copy, ev_cut, ev_paste) = ctx.input(|i| {
            (
                i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                i.events.iter().any(|e| matches!(e, egui::Event::Cut)),
                i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
            )
        });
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

        if p(Key::Escape) {
            self.abort();
            return;
        }
        // ── file / edit ──
        if ctrl(Key::N) {
            self.file_cmd(crate::app::FileAct::New, ctx);
        } else if ctrl(Key::O) {
            self.file_cmd(crate::app::FileAct::Open, ctx);
        } else if ctrl(Key::S) {
            self.save(false);
        } else if ctrl(Key::P) {
            self.export_pdf();
        } else if k(Key::F12) {
            self.save(true);
        } else if ctrl(Key::Z) || (m.alt && p(Key::Backspace)) {
            self.do_undo();
        } else if ctrl(Key::Y) {
            self.do_redo();
        } else if ctrl(Key::A) {
            self.select_all();
        } else if ctrl(Key::C) || ctrl(Key::Insert) {
            self.copy_selection();
        } else if ctrl(Key::X) || shift(Key::Delete) {
            self.cut_selection();
        } else if ctrl(Key::V) || shift(Key::Insert) {
            self.start_paste();
        } else if ctrl(Key::D) {
            if self.copy_selection() {
                self.start_paste();
            }
        } else if ctrl(Key::M) {
            self.start_follow_move();
        } else if ctrl(Key::T) {
            self.show_rotdlg = true;
        } else if ctrl(Key::W) || ctrl(Key::L) || ctrl(Key::U) {
            self.log("I - This command is not available yet in Ohmline");
        }
        // ── drawing commands ──
        else if k(Key::C) {
            self.tool = Tool::Wire(vec![]);
        } else if shift(Key::C) || k(Key::B) || k(Key::L) || k(Key::M) || k(Key::Q) {
            self.log("I - This command is not available yet in Ohmline");
        } else if k(Key::Space) {
            if let Tool::Wire(_) = self.tool {
                self.wire_vfirst = !self.wire_vfirst;
            }
        } else if k(Key::Backspace) {
            if let Tool::Wire(pts) = &mut self.tool {
                pts.pop();
            }
        } else if k(Key::D) {
            if let Some((n, v)) = self.last_comp.clone() {
                self.start_place_comp(&n, v);
            } else {
                self.log("I - No symbol placed yet");
            }
        } else if k(Key::R) {
            self.orient(rot_next);
        } else if k(Key::X) {
            self.orient(mirror_x);
        } else if k(Key::Y) {
            self.orient(mirror_y);
        } else if k(Key::T) {
            self.tool = Tool::Text;
        } else if k(Key::W) {
            self.snap_move = !self.snap_move;
            self.log(format!("I - Snap move mode {}", if self.snap_move { "on" } else { "off" }));
        } else if k(Key::Delete) {
            self.delete_selected();
        }
        // ── view ──
        else if k(Key::O) || k(Key::F) {
            self.need_fit = true;
        } else if k(Key::Z) {
            self.tool = Tool::Zoom { start: None };
        } else if k(Key::J) {
            self.adjust_zoom();
        } else if p(Key::Plus) || p(Key::Equals) {
            self.zoom_by(1.25);
        } else if p(Key::Minus) {
            self.zoom_by(0.8);
        } else if k(Key::N) {
            self.select_next();
        } else if k(Key::P) {
            if let Some(mm) = self.mouse_mm {
                let g = self.project.settings.grid_mm;
                self.coord = [snap(mm[0], g), snap(mm[1], g)];
            }
            self.show_coords = true;
        } else if k(Key::S) {
            self.checkpoint();
            self.props = Some(Props::Project);
        } else if k(Key::F2) {
            self.open_props_for_sel();
        } else if k(Key::F3) {
            self.show_search = true;
        } else if shift(Key::F3) || shift(Key::F6) {
            self.hi_net = None;
        } else if k(Key::F5) {
            self.project.touch();
            self.refresh();
            self.log("I - Refreshed: connectivity, references and checks recalculated");
        } else if k(Key::F6) {
            self.highlight_selected_signal();
        } else if k(Key::F11) {
            self.fullscreen = !self.fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
        } else if k(Key::F1) || p(Key::Questionmark) {
            self.show_keys = true;
        } else if k(Key::PageUp) {
            self.step_sheet(-1);
        } else if k(Key::PageDown) {
            self.step_sheet(1);
        } else if k(Key::Home) {
            if let Some(s) = self.project.sheets.first().map(|s| s.id) {
                self.goto_sheet(s);
            }
        } else if k(Key::End) {
            if let Some(s) = self.project.sheets.last().map(|s| s.id) {
                self.goto_sheet(s);
            }
        } else {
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
            if let (Some(d), Some(Sel::Gate(gid))) = (dir, self.sel) {
                let (x, y) = (self.project.gates[&gid].x, self.project.gates[&gid].y);
                self.begin_move(gid, [x, y], false);
                self.move_to([x + d[0], y + d[1]]);
                self.end_move(true);
            }
        }
    }

    pub(crate) fn abort(&mut self) {
        self.place_queue.clear();
        self.status_note = None;
        if let Some(wd) = self.wdrag.take() {
            self.project = wd.before;
            self.project.touch();
        }
        if let Some(d) = self.drag.take() {
            if d.follow {
                self.project = d.before;
                self.project.touch();
            }
        }
        if let Tool::Wire(pts) = &self.tool {
            if !pts.is_empty() {
                self.tool = Tool::Wire(vec![]);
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
        let target = rot;
        if let Some(Sel::Gate(gid)) = self.sel {
            let cur = self.project.gates.get(&gid).map(|g| g.rot).unwrap_or(0);
            if cur == target {
                return;
            }
            // reach the target through quarter turns and one mirror, keeping wires attached
            let mut steps: Vec<fn(u8) -> u8> = vec![];
            let mut r = cur;
            if (r & MIRROR) != (target & MIRROR) {
                steps.push(mirror_y);
                r = mirror_y(r);
            }
            while r != target && steps.len() < 6 {
                steps.push(rot_next);
                r = rot_next(r);
            }
            for s in steps {
                self.reorient_selected(s);
            }
        }
    }

    pub(crate) fn highlight_selected_signal(&mut self) {
        self.hi_net = match self.sel {
            Some(Sel::Wire(w)) => self.derived.wirenet_of_wire.get(&w).map(|k| self.derived.wirenets[*k].potential),
            Some(Sel::Gate(g)) => self.derived.pins.iter().position(|pp| pp.gate == g).map(|i| self.derived.pot_of_pin[i]),
            _ => None,
        };
        if let Some(k) = self.hi_net {
            let s = self.derived.potentials[k].signal.clone();
            self.log(format!("I - Signal {s} highlighted (Shift+F6 resets)"));
        }
    }

    pub(crate) fn select_all(&mut self) {
        let mut ids: Vec<Id> = self.project.gates.values().filter(|g| g.sheet == Some(self.cur_sheet)).map(|g| g.id).collect();
        ids.sort();
        if let Some(first) = ids.first().copied() {
            self.sel = Some(Sel::Gate(first));
            self.extra_sel = ids[1..].to_vec();
            self.log(format!("I - {} symbols selected", ids.len()));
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
        self.sel = Some(Sel::Gate(ids[next].2));
        self.extra_sel.clear();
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
    pub(crate) fn unconnect_selected(&mut self) {
        let gates = self.selected_gates();
        if gates.is_empty() {
            return;
        }
        self.checkpoint();
        let n = self.project.unconnect(&gates);
        self.log(format!("Unconnect: {n} connection segment(s) removed"));
    }

    /// Zoom to the selection, else to everything drawn on the sheet (J).
    pub(crate) fn adjust_zoom(&mut self) {
        let mut lo = [f32::MAX, f32::MAX];
        let mut hi = [f32::MIN, f32::MIN];
        let mut add = |p: [f32; 2]| {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        };
        let sel = self.selected_gates();
        let gates: Vec<GateInst> = if sel.is_empty() {
            self.project.gates.values().filter(|g| g.sheet == Some(self.cur_sheet)).cloned().collect()
        } else {
            sel.iter().filter_map(|g| self.project.gates.get(g)).cloned().collect()
        };
        for g in &gates {
            if let Some((a, b)) = self.gate_bbox(g) {
                add(a);
                add(b);
            }
        }
        if sel.is_empty() {
            for n in self.project.nodes.values().filter(|n| n.sheet == self.cur_sheet) {
                add([n.x, n.y]);
            }
        }
        if lo[0] <= hi[0] {
            self.zoom_req = Some(([lo[0] - 8.0, lo[1] - 8.0], [hi[0] + 8.0, hi[1] + 8.0]));
        } else {
            self.need_fit = true;
        }
    }

    // ───────────── clipboard ─────────────

    pub(crate) fn copy_selection(&mut self) -> bool {
        let ids = self.selected_gates();
        if ids.is_empty() {
            self.log("I - Select symbols to copy");
            return false;
        }
        let g0 = self.project.gates[&ids[0]].clone();
        let mut items = vec![];
        for gid in ids {
            let g = &self.project.gates[&gid];
            let Some(d) = self.project.devices.get(&g.device) else { continue };
            items.push(ClipItem {
                dev_key: d.id,
                comp: d.component.clone(),
                version: d.comp_version,
                gate_no: g.gate_no,
                dx: g.x - g0.x,
                dy: g.y - g0.y,
                rot: g.rot,
                function: d.function.clone(),
                hla: d.hla.clone(),
                loc: d.loc.clone(),
                cut_gate: None,
            });
        }
        let n = items.len();
        self.clipboard = items;
        // the wires joining the copied symbols go along (G30)
        let gate_ids = self.selected_gates();
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for gid in &gate_ids {
            if let Some((l, h)) = self.project.gates.get(gid).and_then(|g| self.gate_bbox(g)) {
                lo = [lo[0].min(l[0]), lo[1].min(l[1])];
                hi = [hi[0].max(h[0]), hi[1].max(h[1])];
            }
        }
        // a frame selection also takes the lines lying inside the frame, e.g. outgoing legs
        if let Some((fl, fh, fg)) = &self.sel_frame {
            let mut a = fg.clone();
            let mut b = gate_ids.clone();
            a.sort();
            b.sort();
            if a == b {
                lo = [lo[0].min(fl[0]), lo[1].min(fl[1])];
                hi = [hi[0].max(fh[0]), hi[1].max(fh[1])];
            }
        }
        let wires = self.project.wires_for_copy(self.cur_sheet, &gate_ids, lo, hi);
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
        let ids = self.selected_gates();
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
    }

    pub(crate) fn paste_at(&mut self, at: [f32; 2], items: &[ClipItem]) {
        self.checkpoint();
        let mut map: std::collections::HashMap<Id, Id> = Default::default();
        let mut first = None;
        let mut names = vec![];
        let mut placed: Vec<Id> = vec![];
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
                    // pasted devices take the assignment/location of where they land
                    let (hla, loc) = self.project.area_at(self.cur_sheet, [at[0] + it.dx, at[1] + it.dy]);
                    self.project.init_area(d, &hla, &loc);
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
                first.get_or_insert(gid);
                placed.push(gid);
            }
        }
        // the copied connections, re-drawn between the pasted symbols (G30)
        let wires = if self.paste_wires.is_empty() { self.clip_wires.clone() } else { std::mem::take(&mut self.paste_wires) };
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
            return;
        }
        self.sel = first.map(Sel::Gate);
        self.extra_sel = placed.iter().copied().filter(|g| Some(*g) != first).collect();
        self.log(format!("I - Pasted {} with {nwires} connection segment(s)", names.join(", ")));
    }

    // ───────────── moving ─────────────

    pub(crate) fn begin_move(&mut self, gid: Id, start_mm: [f32; 2], follow: bool) {
        let Some(g) = self.project.gates.get(&gid) else { return };
        let orig = [g.x, g.y];
        let nodes = self.attached_nodes(gid).into_iter().map(|(n, _)| (n, [self.project.nodes[&n].x, self.project.nodes[&n].y])).collect();
        self.drag = Some(Drag { gate: gid, start_mm, orig, last: orig, nodes, before: self.project.clone(), moved: false, follow });
    }

    /// Move the dragged symbol so the grab point is at `cur`; wires stay orthogonal.
    pub(crate) fn move_to(&mut self, cur: [f32; 2]) {
        let gsz = self.project.settings.grid_mm;
        let snap_g = if self.snap_move { gsz } else { 0.0 };
        let Some(d) = self.drag.as_mut() else { return };
        let nx = snap(d.orig[0] + cur[0] - d.start_mm[0], snap_g);
        let ny = snap(d.orig[1] + cur[1] - d.start_mm[1], snap_g);
        if [nx, ny] == d.last {
            return;
        }
        d.last = [nx, ny];
        let (dx, dy) = (nx - d.orig[0], ny - d.orig[1]);
        // rebuild from the pre-move state so re-routing never accumulates
        let mut p = d.before.clone();
        if let Some(g) = p.gates.get_mut(&d.gate) {
            g.x = nx;
            g.y = ny;
        }
        for (nid, p0) in &d.nodes {
            if let Some(n) = p.nodes.get_mut(nid) {
                n.x = p0[0] + dx;
                n.y = p0[1] + dy;
            }
        }
        p.orthogonalize(&d.nodes, gsz);
        // never accept a position where wires or connection points would overlap
        if let Some(s) = p.gates.get(&d.gate).and_then(|g| g.sheet) {
            if p.conflicts(s) > d.before.conflicts(s) {
                return;
            }
        }
        p.rev = self.project.rev + 1;
        self.project = p;
        d.moved = dx != 0.0 || dy != 0.0;
    }

    pub(crate) fn end_move(&mut self, commit: bool) {
        if let Some(d) = self.drag.take() {
            if d.moved && commit {
                self.undo.push(d.before);
                self.redo.clear();
                let h = self.project.frame.size()[1];
                self.log(format!(
                    "I - Move completed at position ({:.0},{:.0}) Shift ({:.0},{:.0})",
                    d.last[0],
                    h - d.last[1],
                    d.last[0] - d.orig[0],
                    d.orig[1] - d.last[1]
                ));
                // dropped onto a wire: the symbol is inserted into it
                self.settle_symbols(&[d.gate], "Moving");
            } else if !commit {
                self.project = d.before;
                self.project.touch();
            }
        }
    }

    pub(crate) fn start_follow_move(&mut self) {
        let (Some(Sel::Gate(gid)), Some(mm)) = (self.sel, self.mouse_mm) else {
            self.log("I - Select a symbol, then press Ctrl+M with the cursor on the sheet");
            return;
        };
        let g = &self.project.gates[&gid];
        let grab = if g.sheet == Some(self.cur_sheet) { mm } else { [g.x, g.y] };
        self.begin_move(gid, grab, true);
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
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    let origin = resp.ctx.input(|i| i.pointer.press_origin()).map(|p| self.to_mm(rect, p));
                    if let Some(o) = origin {
                        if let Some(nid) = self.hit_node(o) {
                            let n = &self.project.nodes[&nid];
                            self.wdrag = Some(WireDrag { grab: WireGrab::Node(nid), start_mm: o, orig: [n.x, n.y], last: [0.0, 0.0], before: self.project.clone(), moved: false });
                        } else {
                            match self.hit(o) {
                                Some(Sel::Gate(gid)) => {
                                    self.sel = Some(Sel::Gate(gid));
                                    self.extra_sel.retain(|x| *x != gid);
                                    self.begin_move(gid, o, false);
                                }
                                Some(Sel::Label(gid, slot)) => {
                                    // the text alone moves, the symbol stays (G2)
                                    self.sel = Some(Sel::Label(gid, slot));
                                    self.extra_sel.clear();
                                    let orig = self.project.gates.get(&gid).and_then(|g| g.text_moves.get(&slot).copied()).unwrap_or([0.0, 0.0]);
                                    self.label_drag = Some((gid, slot, o, orig, self.project.clone()));
                                }
                                Some(Sel::Wire(wid)) => {
                                    self.sel = Some(Sel::Wire(wid));
                                    self.extra_sel.clear();
                                    self.wdrag = Some(WireDrag { grab: WireGrab::Segment(wid), start_mm: o, orig: o, last: [0.0, 0.0], before: self.project.clone(), moved: false });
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
                if clicked {
                    if let Some(mm) = press_mm {
                        let h = self.hit(mm);
                        if ctrl_held {
                            if let Some(Sel::Gate(g)) = h {
                                if self.sel == Some(Sel::Gate(g)) {
                                    self.sel = self.extra_sel.pop().map(Sel::Gate);
                                } else if let Some(i) = self.extra_sel.iter().position(|x| *x == g) {
                                    self.extra_sel.remove(i);
                                } else if let Some(Sel::Gate(_)) = self.sel {
                                    self.extra_sel.push(g);
                                } else {
                                    self.sel = Some(Sel::Gate(g));
                                }
                            }
                        } else {
                            self.sel = h;
                            self.extra_sel.clear();
                        }
                    }
                }
                if resp.double_clicked() {
                    if let Some(mm) = press_mm {
                        self.sel = self.hit(mm);
                        self.extra_sel.clear();
                        self.open_props_for_sel();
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
                            let free = resp.ctx.input(|i| i.modifiers.shift);
                            let mut legs = vec![last];
                            if !free && (last[0] - sp[0]).abs() > 0.01 && (last[1] - sp[1]).abs() > 0.01 {
                                legs.push(if self.wire_vfirst { [last[0], sp[1]] } else { [sp[0], last[1]] });
                            }
                            legs.push(sp);
                            // a connection may not run through a symbol (G3)
                            let sheet = self.cur_sheet;
                            let hit = legs.windows(2).find_map(|l| self.project.symbol_in_way(sheet, l[0], l[1]));
                            if let Some(h) = hit {
                                self.status_note = Some(format!("*** COLLISION *** ({:.0},{:.0})", h[0], h[1]));
                                self.log("W - No or invalid way to connect to digitized connect node !");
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
                // the original refuses a connection whose two ends are already on one net
                let same_net = finish && pts.len() >= 2 && {
                    let (a, b) = (self.net_at(pts[0]), self.net_at(*pts.last().unwrap()));
                    a.is_some() && a == b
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
                    self.settle_wires(sheet, "The connection");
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
                    // one connection per command, as in the reference: back to Ready (G4)
                    self.tool = Tool::Select;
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
            Tool::PlaceComp { name, version, rot } => {
                if clicked {
                    if let Some(mm) = press_mm {
                        let g = self.project.settings.grid_mm;
                        let at = [snap(mm[0], g), snap(mm[1], g)];
                        self.checkpoint();
                        if self.project.import_component(&self.lib, &name, version) {
                            if let Some(dev) = self.project.create_device(&name, version) {
                                // a new device takes the assignment/location of the field or sheet it lands in
                                let (hla, loc) = self.project.area_at(self.cur_sheet, at);
                                self.project.init_area(dev, &hla, &loc);
                                if let Some(gid) = self.project.device_gates(dev).first().map(|g| g.id) {
                                    let gi = self.project.gates.get_mut(&gid).unwrap();
                                    gi.sheet = Some(self.cur_sheet);
                                    gi.x = at[0];
                                    gi.y = at[1];
                                    gi.rot = rot;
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
                        if let Some(dev) = self.project.gates.get(&gate).map(|x| x.device) {
                            let first = self.project.device_gates(dev).iter().all(|x| x.sheet.is_none());
                            let blank = self.project.devices.get(&dev).map(|d| d.hla.is_empty() && d.loc.is_empty()).unwrap_or(false);
                            if first && blank {
                                let (hla, loc) = self.project.area_at(self.cur_sheet, at);
                                self.project.assign_area(dev, &hla, &loc);
                            }
                        }
                        if let Some(gi) = self.project.gates.get_mut(&gate) {
                            gi.sheet = Some(self.cur_sheet);
                            gi.x = at[0];
                            gi.y = at[1];
                            gi.rot = rot;
                        }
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
                        self.project.texts.insert(id, FreeText { id, sheet: self.cur_sheet, x: snap(mm[0], g / 2.0), y: snap(mm[1], g / 2.0), h: self.text_h, text: "Text".into() });
                        self.project.touch();
                        self.sel = Some(Sel::Text(id));
                        self.props = Some(Props::Text(id));
                        self.tool = Tool::Select;
                    }
                }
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
                        self.project.fields.insert(id, Field { id, sheet: self.cur_sheet, lo, hi, hla, loc, text: String::new() });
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
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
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
    pub(crate) fn hover_cursor(&self, ctx: &egui::Context) {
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
        if self.hit_node(mm).is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::Move);
            return;
        }
        if let Some(Sel::Wire(w)) = self.hit(mm) {
            let wr = &self.project.wires[&w];
            let (a, b) = (&self.project.nodes[&wr.a], &self.project.nodes[&wr.b]);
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
        if !add {
            self.sel = None;
            self.extra_sel.clear();
        }
        // remembered so Copy takes the connection lines inside this frame too (G30)
        self.sel_frame = Some((lo, hi, ids.clone()));
        for id in ids {
            match self.sel {
                Some(Sel::Gate(_)) => {
                    if !self.extra_sel.contains(&id) && self.sel != Some(Sel::Gate(id)) {
                        self.extra_sel.push(id);
                    }
                }
                _ => self.sel = Some(Sel::Gate(id)),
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
                        render::draw_symbol_graphics(sym, gi.rot, [gi.x, gi.y], pen, SEL);
                    }
                }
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
                    let free = ui_shift;
                    let elbow = if free { *last } else if self.wire_vfirst { [last[0], sp[1]] } else { [sp[0], last[1]] };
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
                let s = self.to_screen(rect, sp);
                clip.line_segment([s - vec2(6.0, 0.0), s + vec2(6.0, 0.0)], Stroke::new(1.0, c32(BLUE)));
                clip.line_segment([s - vec2(0.0, 6.0), s + vec2(0.0, 6.0)], Stroke::new(1.0, c32(BLUE)));
            }
            Tool::PlaceComp { name, version, rot } => {
                let sym = self.lib.component(name, *version).and_then(|c| c.gates.first()).and_then(|gd| self.lib.symbol(&gd.symbol));
                if let Some(sym) = sym {
                    render::draw_symbol_graphics(sym, *rot, at, pen, BLUE);
                }
            }
            Tool::PlaceGate { gate, rot } => {
                if let Some(gi) = self.project.gates.get(gate) {
                    if let Some((_, _, sym)) = self.project.gate_def(gi) {
                        render::draw_symbol_graphics(sym, *rot, at, pen, BLUE);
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
                        render::draw_symbol_graphics(sym, it.rot, [at[0] + it.dx, at[1] + it.dy], pen, BLUE);
                    }
                }
            }
            Tool::PlaceTerminal { strip, hla, loc, comp, version, rot } => {
                let sym = self.project.library.component(comp, *version).or_else(|| self.lib.component(comp, *version)).and_then(|c| c.gates.first()).and_then(|gd| self.project.library.symbol(&gd.symbol).or_else(|| self.lib.symbol(&gd.symbol)));
                if let Some(sym) = sym {
                    render::draw_symbol_graphics(sym, *rot, at, pen, BLUE);
                }
                let no = self.project.next_terminal_no_at(strip, hla, loc);
                let s = self.project.settings.clone();
                pen.text([at[0] + 3.5, at[1] - 2.5], 2.5, &format!("{}{}{}{}", s.sep_dev, strip, s.sep_pin, no), Align::Left, false, BLUE, false);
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
                let k = self.derived.pot_of_node.get(&w.a).copied().unwrap_or(0);
                let col = PALETTE[k % PALETTE.len()];
                pen.line([a.x, a.y], [b.x, b.y], 0.45, col);
                let len = (a.x - b.x).abs() + (a.y - b.y).abs();
                if len >= 12.0 && labelled.insert(k) {
                    let sig = &self.derived.potentials[k].signal;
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
            let mut open = true;
            crate::dialog::Dialog::new("Keyboard shortcuts").open(&mut open).default_size([620.0, 560.0]).show(ctx, |ui| {
                ui.label("Default keys of the reference product's drawing window, and what Ohmline does with each.");
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("keys").striped(true).spacing([18.0, 3.0]).show(ui, |ui| {
                        ui.strong("Key");
                        ui.strong("Command");
                        ui.strong("In Ohmline");
                        ui.end_row();
                        for (k, c, s) in SHORTCUTS {
                            ui.monospace(*k);
                            ui.label(*c);
                            ui.label(*s);
                            ui.end_row();
                        }
                    });
                });
            });
            self.show_keys = open;
        }
        if self.show_search {
            let mut open = true;
            let mut goto: Option<(Id, Id)> = None;
            let mut net: Option<usize> = None;
            crate::dialog::Dialog::new("Search").open(&mut open).default_width(360.0).show(ctx, |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("device, terminal or signal name"));
                r.request_focus();
                let q = self.search.to_lowercase();
                if q.is_empty() {
                    return;
                }
                ui.separator();
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    let mut hits: Vec<(String, Id)> = self
                        .project
                        .devices
                        .values()
                        .filter_map(|d| {
                            let mut n = self.project.designation(d);
                            if self.project.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
                                n = format!("{n}:{}", d.pin_names.values().next().cloned().unwrap_or_default());
                            }
                            n.to_lowercase().contains(&q).then_some((n, d.id))
                        })
                        .collect();
                    hits.sort_by(|a, b| natural(&a.0).cmp(&natural(&b.0)));
                    for (n, id) in hits.iter().take(200) {
                        let g = self.project.device_gates(*id).into_iter().find(|g| g.sheet.is_some()).cloned();
                        let place = g.as_ref().map(|g| crate::engine::gate_ref(&self.project, g, None)).unwrap_or_else(|| "not placed".into());
                        if ui.selectable_label(false, format!("{n}    {place}")).clicked() {
                            if let Some(g) = g {
                                goto = Some((g.sheet.unwrap(), g.id));
                            }
                        }
                    }
                    for (i, p) in self.derived.potentials.iter().enumerate() {
                        if !p.pins.is_empty() && p.signal.to_lowercase().contains(&q) && ui.selectable_label(false, format!("signal {}", p.signal)).clicked() {
                            net = Some(i);
                        }
                    }
                });
            });
            if let Some((s, g)) = goto {
                self.goto_sheet(s);
                self.sel = Some(Sel::Gate(g));
                self.extra_sel.clear();
                if let Some(gi) = self.project.gates.get(&g) {
                    self.center_on = Some([gi.x, gi.y]);
                }
            }
            if net.is_some() {
                self.hi_net = net;
            }
            self.show_search = open;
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
                    if let Some(Sel::Gate(g)) = self.sel {
                        let gi = &self.project.gates[&g];
                        let o = [gi.x, gi.y];
                        self.begin_move(g, o, false);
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
                let cur = match self.sel {
                    Some(Sel::Gate(g)) => self.project.gates.get(&g).map(|g| g.rot),
                    _ => None,
                };
                let Some(cur) = cur else {
                    ui.label("Select a symbol first.");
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
