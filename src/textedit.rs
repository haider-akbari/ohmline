//! Texts on the sheet, edited as texts (G155): F2 edits the selected text in place, where it is
//! drawn, in its own font and size; Text Properties (double-click, or Properties) shows the
//! text in a live preview with its value, its whole format, its place and the format tools
//! (copy / paste a format, give every text of the same kind this format).
//!
//! One set of rules serves both: `text_value` / `set_text_value` say what a text's value is and
//! how a typed value is written back. A designation, =HLA or +LOC is the device's, written as
//! Device Properties writes it (a designation already used at that =/+ is refused); a field's
//! +LOC, =HLA or name is the field's; a fixed symbol text keeps its value for that placement;
//! texts worked out from the drawing (references, pins, signals, part numbers) are not typed.

use crate::app::*;
use crate::model::*;
use crate::render;
use eframe::egui::{self, pos2, vec2, Color32, FontId, Rect, Stroke};

/// A text on the sheet that can be edited as a text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TextTarget {
    /// A free text, or a field's +LOC / =HLA / name.
    Free(Id),
    /// A text of a placed symbol: (gate, text slot).
    Sym(Id, u32),
    /// A cover-sheet or title-block attribute of the current sheet (its index on the sheet).
    Frame(usize),
}

impl TextTarget {
    pub(crate) fn of(sel: Sel) -> Option<TextTarget> {
        match sel {
            Sel::Text(t) => Some(TextTarget::Free(t)),
            Sel::Label(g, s) => Some(TextTarget::Sym(g, s)),
            Sel::FrameAttr(i) => Some(TextTarget::Frame(i)),
            _ => None,
        }
    }
    pub(crate) fn sel(self) -> Sel {
        match self {
            TextTarget::Free(t) => Sel::Text(t),
            TextTarget::Sym(g, s) => Sel::Label(g, s),
            TextTarget::Frame(i) => Sel::FrameAttr(i),
        }
    }
}

/// The value of a text as it is edited: what is typed, whether it may run over several lines,
/// and why it cannot be typed (a text worked out from the drawing).
pub(crate) struct TextValue {
    pub value: String,
    pub multiline: bool,
    pub locked: Option<&'static str>,
}

/// A text's look: font and emphasis, height, alignment, direction, box and place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TextLook {
    pub style: TextStyle,
    pub h: f32,
    /// written upwards (free text) / turned a quarter from the symbol's (symbol text)
    pub vertical: bool,
    /// free texts: the box the text wraps in (0 = none)
    pub w: f32,
    pub bh: f32,
    /// free texts: where the text stands; symbol texts: how far it was moved from its place
    pub at: [f32; 2],
}

/// The in-place editor (F2): the text being typed over its place on the sheet.
#[derive(Clone, Debug)]
pub(crate) struct InlineEdit {
    pub target: TextTarget,
    pub buf: String,
    pub orig: String,
    pub multiline: bool,
    pub focused: bool,
    pub error: Option<String>,
}

/// The Text Properties dialog's typed value (kept between frames, as the text is typed) and
/// why it cannot be kept.
#[derive(Clone, Debug, Default)]
pub(crate) struct TextDlg {
    pub target: Option<TextTarget>,
    pub buf: String,
    pub error: Option<String>,
    pub scope_project: bool,
}

/// A value typed with its sign (`-K1`, `=A1`, `+DOOR`) loses it: the sign is drawn, not stored.
fn unsigned(v: &str, sign: &str) -> String {
    let v = v.trim();
    v.strip_prefix(sign).map(str::trim).unwrap_or(v).to_string()
}

impl App {
    pub(crate) fn text_value(&self, tg: TextTarget) -> Option<TextValue> {
        let s = &self.project.settings;
        let plain = |v: String, multiline: bool| Some(TextValue { value: v, multiline, locked: None });
        match tg {
            TextTarget::Free(id) => {
                let t = self.project.texts.get(&id)?;
                match t.field.and_then(|f| self.project.fields.get(&f)) {
                    Some(f) if t.field_part == FieldPart::Name => plain(f.text.clone(), true),
                    Some(f) => plain(self.project.field_part_string(f, t.field_part), false),
                    None => plain(t.text.clone(), true),
                }
            }
            TextTarget::Sym(gid, slot) => {
                let g = self.project.gates.get(&gid)?;
                let gt = render::gate_texts(&self.project, &self.derived, g).into_iter().find(|t| t.slot == slot)?;
                let d = self.project.devices.get(&g.device)?;
                if let Some(k) = d.shown_attrs.iter().find(|k| render::attr_slot(k) == slot) {
                    return plain(d.attributes.get(k).cloned().unwrap_or(gt.text), false);
                }
                if let Some(v) = g.texts.get(&slot) {
                    return plain(v.clone(), false);
                }
                let sigref = self.project.device_comp(d).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
                let locked = |why| Some(TextValue { value: gt.text.clone(), multiline: false, locked: Some(why) });
                match gt.ttype {
                    TextType::DeviceTag if sigref => locked("A signal reference shows its signal: change it in Signal Reference properties (double-click)."),
                    TextType::DeviceTag => plain(format!("{}{}", s.sep_dev, d.name), false),
                    TextType::Hla => plain(gt.text.clone(), false),
                    TextType::Location => plain(gt.text.clone(), false),
                    TextType::Function => plain(d.function.clone(), false),
                    TextType::Fixed => plain(gt.text.clone(), false),
                    TextType::ComponentCode => locked("The part number comes from the component: change the component in Device Properties."),
                    _ => locked("Worked out from the drawing (reference, pin or signal name): not typed."),
                }
            }
            TextTarget::Frame(idx) => {
                let sheet = self.project.sheet(self.cur_sheet)?;
                let h = render::frame_attr_hits(&self.project, sheet).into_iter().nth(idx)?;
                let multiline = h.key.is_multiline();
                plain(h.key.get(&self.project, self.cur_sheet), multiline)
            }
        }
    }

    /// Writes a typed value back (into `self.project`, the draft while the dialog is open).
    /// Ok(true) when something changed; Err (nothing changed) when the value cannot be kept.
    pub(crate) fn set_text_value(&mut self, tg: TextTarget, v: &str) -> Result<bool, String> {
        let Some(cur) = self.text_value(tg) else { return Err("The text no longer exists.".into()) };
        if let Some(why) = cur.locked {
            return Err(why.into());
        }
        if cur.value == v {
            return Ok(false);
        }
        let (sep_dev, sep_hla, sep_loc) = (self.project.settings.sep_dev.clone(), self.project.settings.sep_hla.clone(), self.project.settings.sep_loc.clone());
        match tg {
            TextTarget::Free(id) => {
                let Some(t) = self.project.texts.get(&id).cloned() else { return Err("The text no longer exists.".into()) };
                match t.field {
                    Some(fid) => {
                        let Some(f) = self.project.fields.get_mut(&fid) else { return Err("The field no longer exists.".into()) };
                        match t.field_part {
                            FieldPart::Name => f.text = v.to_string(),
                            FieldPart::Hla => f.hla = unsigned(v, &sep_hla),
                            FieldPart::Loc => f.loc = unsigned(v, &sep_loc),
                        }
                    }
                    None => {
                        if let Some(t) = self.project.texts.get_mut(&id) {
                            t.text = v.to_string();
                        }
                    }
                }
            }
            TextTarget::Sym(gid, slot) => {
                let Some(g) = self.project.gates.get(&gid).cloned() else { return Err("The symbol no longer exists.".into()) };
                let Some(gt) = render::gate_texts(&self.project, &self.derived, &g).into_iter().find(|t| t.slot == slot) else { return Err("The text is not drawn now.".into()) };
                let dev_id = g.device;
                let Some(before) = self.project.devices.get(&dev_id).cloned() else { return Err("The device no longer exists.".into()) };
                let attr = before.shown_attrs.iter().find(|k| render::attr_slot(k) == slot).cloned();
                let d = self.project.devices.get_mut(&dev_id).unwrap();
                match (attr, g.texts.contains_key(&slot), gt.ttype) {
                    (Some(k), _, _) => {
                        d.attributes.insert(k, v.to_string());
                    }
                    (None, true, _) | (None, false, TextType::Fixed) => {
                        if let Some(gi) = self.project.gates.get_mut(&gid) {
                            gi.texts.insert(slot, v.to_string());
                        }
                    }
                    (None, false, TextType::DeviceTag) => {
                        let n = unsigned(v, &sep_dev);
                        if n.is_empty() {
                            return Err("A device needs a designation.".into());
                        }
                        d.name = n;
                    }
                    (None, false, TextType::Hla) => d.hla = unsigned(v, &sep_hla),
                    (None, false, TextType::Location) => d.loc = unsigned(v, &sep_loc),
                    (None, false, TextType::Function) => d.function = v.to_string(),
                    _ => return Err("This text is worked out from the drawing.".into()),
                }
                // S1/S2: the rule of Device Properties
                if let Some(o) = self.project.designation_clash(dev_id) {
                    let msg = format!("{} is already used at this =/+. Choose another designation.", self.project.designation(o));
                    self.project.devices.insert(dev_id, before);
                    return Err(msg);
                }
            }
            TextTarget::Frame(idx) => {
                let Some(sheet) = self.project.sheet(self.cur_sheet).cloned() else { return Err("No sheet.".into()) };
                let Some(h) = render::frame_attr_hits(&self.project, &sheet).into_iter().nth(idx) else { return Err("The attribute is not on this sheet.".into()) };
                match h.key {
                    // the sheet's own = / +: its devices follow, as in Sheet Properties
                    render::FrameAttrKey::SheetHla => {
                        self.project.set_sheet_area(sheet.id, &unsigned(v, &sep_hla), &sheet.loc);
                    }
                    render::FrameAttrKey::SheetLoc => {
                        self.project.set_sheet_area(sheet.id, &sheet.hla, &unsigned(v, &sep_loc));
                    }
                    k => k.set(&mut self.project, sheet.id, v.to_string()),
                }
            }
        }
        Ok(true)
    }

    pub(crate) fn text_look(&self, tg: TextTarget) -> Option<TextLook> {
        match tg {
            TextTarget::Free(id) => {
                let t = self.project.texts.get(&id)?;
                Some(TextLook { style: t.style, h: t.h, vertical: t.vertical, w: t.w, bh: t.bh, at: [t.x, t.y] })
            }
            TextTarget::Sym(gid, slot) => {
                let g = self.project.gates.get(&gid)?;
                let gt = render::gate_texts(&self.project, &self.derived, g).into_iter().find(|t| t.slot == slot)?;
                let style = TextStyle { align: gt.align, ..gt.style.unwrap_or_default() };
                Some(TextLook { style, h: gt.h, vertical: g.text_turns.contains_key(&slot), w: 0.0, bh: 0.0, at: g.text_moves.get(&slot).copied().unwrap_or([0.0, 0.0]) })
            }
            TextTarget::Frame(_) => None,
        }
    }

    /// Gives a text this look (into `self.project`). `place`: also its direction, box and place.
    pub(crate) fn set_text_look(&mut self, tg: TextTarget, l: &TextLook, place: bool) {
        let Some(cur) = self.text_look(tg) else { return };
        match tg {
            TextTarget::Free(id) => {
                if let Some(t) = self.project.texts.get_mut(&id) {
                    t.style = l.style;
                    t.h = l.h.max(0.5);
                    if place {
                        t.vertical = l.vertical;
                        t.w = l.w.max(0.0);
                        t.bh = l.bh.max(0.0);
                        t.x = l.at[0];
                        t.y = l.at[1];
                    }
                }
            }
            TextTarget::Sym(gid, slot) => {
                let Some(g) = self.project.gates.get_mut(&gid) else { return };
                let style = TextStyle { align: Align::Left, valign: VAlign::Top, ..l.style };
                let mut f = g.text_fmt.get(&slot).copied().unwrap_or_default();
                f.style = style;
                if (l.h - cur.h).abs() > 1e-4 {
                    f.h = l.h.max(0.5);
                }
                if l.style.align != cur.style.align {
                    f.align = Some(l.style.align);
                }
                if f == SymTextFmt::default() {
                    g.text_fmt.remove(&slot);
                } else {
                    g.text_fmt.insert(slot, f);
                }
                if place {
                    if l.vertical != cur.vertical {
                        if l.vertical {
                            g.text_turns.insert(slot, l.style.align);
                        } else {
                            g.text_turns.remove(&slot);
                        }
                    }
                    if l.at == [0.0, 0.0] {
                        g.text_moves.remove(&slot);
                    } else {
                        g.text_moves.insert(slot, l.at);
                    }
                }
            }
            TextTarget::Frame(_) => {}
        }
    }

    /// Texts of the same kind as `tg` (free texts; a field's +, = or name; a symbol text type),
    /// on the current sheet or in the whole project.
    pub(crate) fn same_kind_texts(&self, tg: TextTarget, project: bool) -> (Vec<TextTarget>, String) {
        let on = |sheet: Id| project || sheet == self.cur_sheet;
        match tg {
            TextTarget::Free(id) => {
                let Some(t) = self.project.texts.get(&id) else { return (vec![], String::new()) };
                let (field, part) = (t.field.is_some(), t.field_part);
                let v = self.project.texts.values().filter(|o| on(o.sheet) && o.field.is_some() == field && (!field || o.field_part == part)).map(|o| TextTarget::Free(o.id)).collect();
                let what = if !field {
                    "free texts".to_string()
                } else {
                    match part {
                        FieldPart::Loc => "field + texts".into(),
                        FieldPart::Hla => "field = texts".into(),
                        FieldPart::Name => "field names".into(),
                    }
                };
                (v, what)
            }
            TextTarget::Sym(gid, slot) => {
                let Some(g) = self.project.gates.get(&gid) else { return (vec![], String::new()) };
                let Some(tt) = render::gate_texts(&self.project, &self.derived, g).into_iter().find(|t| t.slot == slot).map(|t| t.ttype) else { return (vec![], String::new()) };
                let attr = slot >= render::ATTR_SLOT && render::tag_part_of(slot).is_none();
                let mut v = vec![];
                for o in self.project.gates.values().filter(|o| o.sheet.map(on).unwrap_or(false)) {
                    for t in render::gate_texts(&self.project, &self.derived, o) {
                        let o_attr = t.slot >= render::ATTR_SLOT && render::tag_part_of(t.slot).is_none();
                        if t.ttype == tt && o_attr == attr && t.movable() {
                            v.push(TextTarget::Sym(o.id, t.slot));
                        }
                    }
                }
                let what = match tt {
                    _ if attr => "shown attributes",
                    TextType::DeviceTag => "device designations",
                    TextType::Hla => "= texts of devices",
                    TextType::Location => "+ texts of devices",
                    TextType::Function => "function texts",
                    TextType::ComponentCode => "part numbers",
                    TextType::RefToMaster | TextType::RefToSlave => "cross-references",
                    _ => "fixed symbol texts",
                };
                (v, what.to_string())
            }
            TextTarget::Frame(_) => (vec![], String::new()),
        }
    }

    // ───────────── F2: edit in place ─────────────

    /// F2 on a selected text: type over it where it stands.
    pub(crate) fn start_inline_edit(&mut self, tg: TextTarget) {
        let Some(v) = self.text_value(tg) else { return };
        if let Some(why) = v.locked {
            self.log(format!("I - {why}"));
            return;
        }
        self.sel = Some(tg.sel());
        self.inline_edit = Some(InlineEdit { target: tg, buf: v.value.clone(), orig: v.value, multiline: v.multiline, focused: false, error: None });
    }

    /// Where the text being edited stands on the sheet (mm), and its font and height.
    fn inline_anchor(&self, tg: TextTarget) -> Option<([f32; 2], [f32; 2], f32, TextStyle)> {
        match tg {
            TextTarget::Free(id) => {
                let t = self.project.texts.get(&id).filter(|t| t.sheet == self.cur_sheet)?;
                let (lo, hi) = crate::input::text_box(&self.project, t);
                Some((lo, hi, t.h, t.style))
            }
            TextTarget::Sym(gid, slot) => {
                let g = self.project.gates.get(&gid).filter(|g| g.sheet == Some(self.cur_sheet))?;
                let gt = render::gate_texts(&self.project, &self.derived, g).into_iter().find(|t| t.slot == slot)?;
                let (lo, hi) = gt.bbox();
                Some((lo, hi, gt.h, gt.style.unwrap_or_default()))
            }
            TextTarget::Frame(idx) => {
                let sheet = self.project.sheet(self.cur_sheet)?;
                let h = render::frame_attr_hits(&self.project, sheet).into_iter().nth(idx)?;
                Some((h.lo, h.hi, ((h.hi[1] - h.lo[1]) * 0.55).clamp(1.8, 5.0), TextStyle::default()))
            }
        }
    }

    /// Draws the in-place editor over the text (from `canvas`). Enter keeps the value
    /// (Shift+Enter starts a new line where the text may have several), Esc drops it, a click
    /// elsewhere keeps it. A value that cannot be kept stays in the editor with the reason.
    pub(crate) fn inline_edit_ui(&mut self, ctx: &egui::Context, canvas: Rect) {
        let Some(mut ed) = self.inline_edit.clone() else { return };
        let Some((lo, hi, h, st)) = self.inline_anchor(ed.target) else {
            self.inline_edit = None;
            return;
        };
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        // Enter without Shift keeps the value; Shift+Enter is a new line in a multi-line text
        let enter = ctx.input_mut(|i| {
            let n = i.events.len();
            i.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, modifiers, .. } if !(modifiers.shift && ed.multiline)));
            n != i.events.len()
        });
        if esc {
            self.inline_edit = None;
            self.log("I - Text edit cancelled");
            return;
        }
        let px = (h * self.zoom * if crate::fonts::ready() { 1.25 } else { 1.3 }).clamp(9.0, 64.0);
        let font = FontId::new(px, crate::fonts::family(st.font, st.bold, st.italic));
        let a = self.to_screen(canvas, lo);
        let b = self.to_screen(canvas, hi);
        let width = (b.x - a.x).max(80.0) + px * 2.0;
        let ink = st.color.map(|c| Color32::from_rgb(c[0], c[1], c[2])).unwrap_or(Color32::from_rgb(20, 20, 20));
        let mut lost = false;
        let id = egui::Id::NULL.with(("ohm_inline_edit", format!("{:?}", ed.target)));
        egui::Area::new(egui::Id::NULL.with("ohm_inline_area")).order(egui::Order::Foreground).fixed_pos(pos2(a.x - 3.0, a.y - 3.0)).show(ctx, |ui| {
            egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.5, Color32::from_rgb(230, 110, 0))).inner_margin(2.0).corner_radius(2.0).show(ui, |ui| {
                let te = if ed.multiline { egui::TextEdit::multiline(&mut ed.buf).desired_rows(1) } else { egui::TextEdit::singleline(&mut ed.buf) };
                let r = ui.add(te.id(id).font(font.clone()).text_color(ink).desired_width(width).frame(egui::Frame::NONE));
                if !ed.focused {
                    r.request_focus();
                    // the whole value selected, ready to be typed over
                    if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(ed.buf.chars().count()));
                        state.cursor.set_char_range(Some(all));
                        state.store(ui.ctx(), id);
                    }
                    ed.focused = true;
                } else if r.lost_focus() && !enter {
                    lost = true;
                }
                let hint = if ed.multiline { "Enter: keep · Shift+Enter: new line · Esc: cancel" } else { "Enter: keep · Esc: cancel" };
                match &ed.error {
                    Some(e) => {
                        ui.label(egui::RichText::new(e).small().color(Color32::from_rgb(200, 30, 30)));
                    }
                    None => {
                        ui.label(egui::RichText::new(hint).small().weak());
                    }
                }
            });
        });
        if enter || lost {
            match self.commit_inline(&ed) {
                Ok(()) => {
                    self.inline_edit = None;
                    return;
                }
                Err(e) if lost => {
                    self.log(format!("E - {e} The text was left as it was."));
                    self.inline_edit = None;
                    return;
                }
                Err(e) => {
                    ed.error = Some(e);
                    ctx.memory_mut(|m| m.request_focus(id));
                }
            }
        }
        self.inline_edit = Some(ed);
    }

    /// Keeps the typed value: one undo step when it changes something.
    pub(crate) fn commit_inline(&mut self, ed: &InlineEdit) -> Result<(), String> {
        if ed.buf == ed.orig {
            return Ok(());
        }
        let saved = self.project.clone();
        match self.set_text_value(ed.target, &ed.buf) {
            Ok(true) => {
                let new = std::mem::replace(&mut self.project, saved);
                self.checkpoint();
                self.project = new;
                self.project.touch();
                self.log(format!("I - Text changed to \"{}\"", ed.buf.replace('\n', " / ")));
                Ok(())
            }
            Ok(false) => Ok(()),
            Err(e) => {
                self.project = saved;
                Err(e)
            }
        }
    }

    // ───────────── Text Properties ─────────────

    /// The body of Text Properties for a free text, a field's text or a symbol's text: a live
    /// preview, the value, the whole format, direction, box and place, and the format tools.
    pub(crate) fn text_props_ui(&mut self, ui: &mut egui::Ui, tg: TextTarget) -> bool {
        let mut changed = false;
        let Some(val) = self.text_value(tg) else {
            ui.label("This text is not on the sheet any more.");
            return false;
        };
        let Some(mut look) = self.text_look(tg) else { return false };
        if self.text_dlg.target != Some(tg) {
            self.text_dlg = TextDlg { target: Some(tg), buf: val.value.clone(), error: None, scope_project: self.text_dlg.scope_project };
        }
        let is_free = matches!(tg, TextTarget::Free(_));
        let shown = match tg {
            TextTarget::Free(id) => self.project.texts.get(&id).map(|t| render::free_text_string(&self.project, t)).unwrap_or_default(),
            TextTarget::Sym(gid, slot) => self.project.gates.get(&gid).and_then(|g| render::gate_texts(&self.project, &self.derived, g).into_iter().find(|t| t.slot == slot)).map(|t| t.text).unwrap_or_default(),
            TextTarget::Frame(_) => String::new(),
        };
        let ink = match tg {
            TextTarget::Free(id) => self.project.texts.get(&id).map(|t| render::free_text_color(&self.project, t)).unwrap_or(render::INK),
            _ => look.style.color.unwrap_or(render::INK),
        };
        preview(ui, &shown, &look, ink);
        ui.add_space(4.0);

        // ── value
        let kind = match (tg, val.locked.is_some()) {
            (_, true) => "Shown",
            (TextTarget::Free(id), _) => match self.project.texts.get(&id).and_then(|t| t.field.map(|_| t.field_part)) {
                Some(FieldPart::Name) => "Field name",
                Some(FieldPart::Hla) => "Field =",
                Some(FieldPart::Loc) => "Field +",
                None => "Text",
            },
            _ => "Value",
        };
        egui::Grid::new("tp_value").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label(kind);
            ui.vertical(|ui| {
                if let Some(why) = val.locked {
                    ui.label(egui::RichText::new(&val.value).strong());
                    ui.label(egui::RichText::new(why).small().weak());
                } else {
                    let mut buf = self.text_dlg.buf.clone();
                    let r = if val.multiline {
                        ui.add(egui::TextEdit::multiline(&mut buf).desired_width(300.0).desired_rows(2))
                    } else {
                        ui.add(egui::TextEdit::singleline(&mut buf).desired_width(300.0))
                    };
                    if r.changed() {
                        self.text_dlg.buf = buf.clone();
                        match self.set_text_value(tg, &buf) {
                            Ok(c) => {
                                changed |= c;
                                self.text_dlg.error = None;
                            }
                            Err(e) => self.text_dlg.error = Some(e),
                        }
                    }
                    if is_free && self.project.texts.get(&match tg {
                        TextTarget::Free(i) => i,
                        _ => 0,
                    }).map(|t| t.owner.is_some()).unwrap_or(false)
                    {
                        ui.label(egui::RichText::new("{dev}, {function}, {article}, {dattr:Name} … show the owner device's values").small().weak());
                    }
                }
            });
            ui.end_row();
            // a designation part can be left out of the drawing, as in Device Properties
            if let TextTarget::Sym(gid, slot) = tg {
                let tt = self.project.gates.get(&gid).and_then(|g| render::gate_texts(&self.project, &self.derived, g).into_iter().find(|t| t.slot == slot)).map(|t| t.ttype);
                let dev = self.project.gates.get(&gid).map(|g| g.device);
                if let (Some(tt @ (TextType::DeviceTag | TextType::Hla | TextType::Location)), Some(dev)) = (tt, dev) {
                    if val.locked.is_none() {
                        if let Some(d) = self.project.devices.get_mut(&dev) {
                            let flag = match tt {
                                TextType::DeviceTag => &mut d.hide_name,
                                TextType::Hla => &mut d.hide_hla,
                                _ => &mut d.hide_loc,
                            };
                            ui.label("");
                            let mut show = !*flag;
                            if ui.checkbox(&mut show, "Shown on every symbol of the device").changed() {
                                *flag = !show;
                                changed = true;
                            }
                            ui.end_row();
                        }
                    }
                }
            }
        });
        if let Some(e) = &self.text_dlg.error {
            ui.label(egui::RichText::new(e).color(ui.visuals().error_fg_color));
        }
        ui.separator();

        // ── format
        let before = look;
        egui::Grid::new("tp_format").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Font");
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("tp_font").width(150.0).selected_text(look.style.font.name()).show_ui(ui, |ui| {
                    for f in TextFont::ALL {
                        ui.selectable_value(&mut look.style.font, f, egui::RichText::new(f.name()).family(crate::fonts::family(f, false, false)));
                    }
                });
                ui.add(egui::DragValue::new(&mut look.h).range(0.5..=100.0).speed(0.05).max_decimals(2).suffix(" mm")).on_hover_text("Text height");
                egui::ComboBox::from_id_salt("tp_size").width(14.0).selected_text("").show_ui(ui, |ui| {
                    for v in [1.8, 2.0, 2.5, 3.5, 5.0, 7.0, 10.0, 14.0] {
                        ui.selectable_value(&mut look.h, v, format!("{v} mm"));
                    }
                });
            });
            ui.end_row();
            ui.label("Style");
            ui.horizontal(|ui| {
                let toggle = |ui: &mut egui::Ui, on: &mut bool, t: egui::RichText, tip: &str| {
                    if ui.add(egui::Button::selectable(*on, t).min_size(vec2(26.0, 22.0))).on_hover_text(tip).clicked() {
                        *on = !*on;
                    }
                };
                toggle(ui, &mut look.style.bold, egui::RichText::new("B").strong(), "Bold");
                toggle(ui, &mut look.style.italic, egui::RichText::new("I").italics(), "Italic");
                toggle(ui, &mut look.style.underline, egui::RichText::new("U").underline(), "Underline");
                ui.separator();
                let mut wp = if look.style.width_pct > 0 { look.style.width_pct } else { (self.project.settings.text_width * 100.0).round() as u16 };
                if ui.add(egui::DragValue::new(&mut wp).range(30..=200).suffix(" %")).on_hover_text("Letter width (narrow or widen)").changed() {
                    look.style.width_pct = wp;
                }
                ui.label(egui::RichText::new("width").small().weak());
            });
            ui.end_row();
            ui.label("Colour");
            ui.horizontal(|ui| {
                let mut rgb = look.style.color.unwrap_or(ink);
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    look.style.color = Some(rgb);
                }
                // the drawing's own colours, one click each
                for (c, name) in [(render::INK, "Ink"), (render::FIELD_INK, "Field green"), (render::REF_INK, "Reference blue"), ([200, 30, 30], "Red")] {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::click());
                    ui.painter().rect_filled(r, 3.0, Color32::from_rgb(c[0], c[1], c[2]));
                    if ui.interact(r, ui.scope_id().with(("tp_sw", name)), egui::Sense::click()).on_hover_text(name).clicked() {
                        look.style.color = Some(c);
                    }
                }
                if look.style.color.is_some() && ui.small_button("Auto").on_hover_text("Back to the colour the drawing gives it").clicked() {
                    look.style.color = None;
                }
            });
            ui.end_row();
            ui.label("Alignment");
            ui.horizontal(|ui| {
                for (a, name) in [(Align::Left, "Left"), (Align::Center, "Centre"), (Align::Right, "Right")] {
                    if crate::panels::align_button(ui, look.style.align == a, Some(a), None).on_hover_text(name).clicked() {
                        look.style.align = a;
                    }
                }
                if is_free {
                    ui.separator();
                    for (v, name) in [(VAlign::Top, "Top of the box"), (VAlign::Middle, "Middle of the box"), (VAlign::Bottom, "Bottom of the box")] {
                        if crate::panels::align_button(ui, look.style.valign == v, None, Some(v)).on_hover_text(name).clicked() {
                            look.style.valign = v;
                        }
                    }
                }
            });
            ui.end_row();
            ui.label("Direction");
            ui.horizontal(|ui| {
                if is_free {
                    ui.radio_value(&mut look.vertical, false, "Horizontal");
                    ui.radio_value(&mut look.vertical, true, "Upwards");
                } else {
                    ui.checkbox(&mut look.vertical, "Turned a quarter from the symbol's text");
                }
            });
            ui.end_row();
            if is_free {
                ui.label("Box");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut look.w).speed(0.5).range(0.0..=1000.0).prefix("W ").suffix(" mm")).on_hover_text("Width the text wraps in (0 = no wrapping)");
                    ui.add(egui::DragValue::new(&mut look.bh).speed(0.5).range(0.0..=1000.0).prefix("H ").suffix(" mm")).on_hover_text("Box height (0 = fits the lines)");
                    if (look.w > 0.0 || look.bh > 0.0) && ui.small_button("Fit text").on_hover_text("No box: one line per paragraph").clicked() {
                        look.w = 0.0;
                        look.bh = 0.0;
                    }
                });
                ui.end_row();
                ui.label("Place");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut look.at[0]).speed(0.5).prefix("X ").suffix(" mm"));
                    ui.add(egui::DragValue::new(&mut look.at[1]).speed(0.5).prefix("Y ").suffix(" mm"));
                });
                ui.end_row();
            } else {
                ui.label("Place");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut look.at[0]).speed(0.5).prefix("ΔX ").suffix(" mm")).on_hover_text("Moved this far from where the symbol puts it");
                    ui.add(egui::DragValue::new(&mut look.at[1]).speed(0.5).prefix("ΔY ").suffix(" mm"));
                    if look.at != [0.0, 0.0] && ui.small_button("Back to the symbol's place").clicked() {
                        look.at = [0.0, 0.0];
                    }
                });
                ui.end_row();
            }
        });
        if look != before {
            self.set_text_look(tg, &look, true);
            changed = true;
        }
        ui.separator();

        // ── format tools
        ui.horizontal(|ui| {
            if ui.button("Copy format").on_hover_text("Font, height, emphasis, alignment and colour, to paste on other texts (also on the format bar)").clicked() {
                self.fmt_clip = Some((look.style, look.h));
            }
            if ui.add_enabled(self.fmt_clip.is_some(), egui::Button::new("Paste format")).clicked() {
                if let Some((st, h)) = self.fmt_clip {
                    let l = TextLook { style: st, h, ..look };
                    self.set_text_look(tg, &l, false);
                    changed = true;
                }
            }
            if !is_free {
                if let TextTarget::Sym(gid, slot) = tg {
                    if self.project.gates.get(&gid).map(|g| g.text_fmt.contains_key(&slot)).unwrap_or(false) && ui.button("Symbol's format").on_hover_text("Drop the format given on the sheet").clicked() {
                        if let Some(g) = self.project.gates.get_mut(&gid) {
                            g.text_fmt.remove(&slot);
                        }
                        changed = true;
                    }
                }
            }
        });
        let (scope_targets, what) = self.same_kind_texts(tg, self.text_dlg.scope_project);
        if !what.is_empty() {
            ui.horizontal(|ui| {
                let mut proj = self.text_dlg.scope_project;
                ui.label("Give this format to all");
                ui.label(egui::RichText::new(&what).strong());
                egui::ComboBox::from_id_salt("tp_scope").width(110.0).selected_text(if proj { "in the project" } else { "on this sheet" }).show_ui(ui, |ui| {
                    ui.selectable_value(&mut proj, false, "on this sheet");
                    ui.selectable_value(&mut proj, true, "in the project");
                });
                self.text_dlg.scope_project = proj;
                if ui.button(format!("Apply to {}", scope_targets.len())).on_hover_text("Font, height, emphasis, alignment and colour; values and places stay").clicked() {
                    for t in scope_targets {
                        if let Some(cur) = self.text_look(t) {
                            self.set_text_look(t, &TextLook { style: look.style, h: look.h, ..cur }, false);
                        }
                    }
                    changed = true;
                }
            });
        }
        changed
    }
}

/// The text as it will be drawn: its font, emphasis, colour, alignment and direction on a
/// strip of paper, at a size that shows heights against each other.
fn preview(ui: &mut egui::Ui, s: &str, l: &TextLook, ink: render::Rgb) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(360.0), 84.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, Color32::from_rgb(252, 252, 248));
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, Color32::from_gray(200)), egui::StrokeKind::Inside);
    let c = l.style.color.unwrap_or(ink);
    let col = Color32::from_rgb(c[0], c[1], c[2]);
    let size = (l.h * 7.0).clamp(9.0, 40.0);
    let text = if s.is_empty() { "(empty)".to_string() } else { s.to_string() };
    let galley = p.layout(text, FontId::new(size, crate::fonts::family(l.style.font, l.style.bold, l.style.italic)), col, rect.width() - 24.0);
    let gs = galley.size();
    let wscale = if l.style.width_pct > 0 { l.style.width_pct as f32 / 100.0 } else { 1.0 };
    let w = gs.x * wscale;
    let x = match l.style.align {
        Align::Left => rect.left() + 12.0,
        Align::Center => rect.center().x - w / 2.0,
        Align::Right => rect.right() - 12.0 - w,
    };
    if l.vertical {
        let pos = pos2(rect.center().x - gs.y / 2.0, rect.bottom() - 6.0);
        p.add(egui::epaint::TextShape::new(pos, galley, col).with_angle(-std::f32::consts::FRAC_PI_2));
    } else {
        let top = rect.center().y - gs.y / 2.0;
        p.galley(pos2(x, top), galley.clone(), col);
        if l.style.underline {
            for row in &galley.rows {
                let r = row.rect();
                let y = top + r.max.y - 1.0;
                p.line_segment([pos2(x + r.min.x, y), pos2(x + r.max.x, y)], Stroke::new((size / 14.0).max(1.0), col));
            }
        }
    }
    p.text(rect.right_top() + vec2(-6.0, 4.0), egui::Align2::RIGHT_TOP, format!("{:.1} mm", l.h), FontId::proportional(10.0), Color32::from_gray(150));
}
