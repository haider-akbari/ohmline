//! Dialog windows finished like the reference's (native Windows 11 dialogs): a light grey
//! #F0F0F0 body, a title bar in the theme's accent colour with the title on the left and a
//! plain × that shades under the mouse, a thin grey border with a soft shadow, and a buttons row
//! (OK · Cancel · Apply · Help) in the bottom right corner with the default button outlined
//! in blue. Same builder calls as `egui::Window`, so every dialog of the program uses it.

use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Rect, Sense, Stroke, Vec2};

const TITLE_H: f32 = 31.0;
const CLOSE_W: f32 = 46.0;

pub(crate) struct Dialog<'a> {
    title: String,
    open: Option<&'a mut bool>,
    default_size: Option<Vec2>,
    default_width: Option<f32>,
    resizable: bool,
    /// W6: the body scrolls (default: fixed-size dialogs do; resizable workspaces with their
    /// own panels and tables fill the window instead)
    scroll: Option<bool>,
    /// Told apart from another dialog with the same title (the window id is the title's)
    salt: Option<String>,
}

impl<'a> Dialog<'a> {
    pub(crate) fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), open: None, default_size: None, default_width: None, resizable: false, scroll: None, salt: None }
    }
    /// A window of its own for a title another dialog uses too.
    pub(crate) fn id_salt(mut self, salt: impl Into<String>) -> Self {
        self.salt = Some(salt.into());
        self
    }
    pub(crate) fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }
    pub(crate) fn default_size(mut self, size: impl Into<Vec2>) -> Self {
        self.default_size = Some(size.into());
        self
    }
    pub(crate) fn default_width(mut self, w: f32) -> Self {
        self.default_width = Some(w);
        self
    }
    pub(crate) fn resizable(mut self, r: bool) -> Self {
        self.resizable = r;
        self
    }
    /// W6: make a resizable form dialog scroll inside instead of being clipped.
    pub(crate) fn scroll(mut self, s: bool) -> Self {
        self.scroll = Some(s);
        self
    }
    /// Windows dialogs cannot be collapsed; kept so call sites read like `egui::Window`.
    pub(crate) fn collapsible(self, _c: bool) -> Self {
        self
    }

    pub(crate) fn show<R>(self, ctx: &egui::Context, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
        self.show_parts(ctx, add_contents, None::<fn(&mut egui::Ui)>).map(|r| r.0)
    }

    /// W6: like `show`, with `footer` (the OK / Cancel row) kept below the scrolling body, so it
    /// stays reachable however short the browser window is.
    pub(crate) fn show_with_footer<R, F>(
        self,
        ctx: &egui::Context,
        add_contents: impl FnOnce(&mut egui::Ui) -> R,
        footer: impl FnOnce(&mut egui::Ui) -> F,
    ) -> Option<(R, Option<F>)> {
        self.show_parts(ctx, add_contents, Some(footer))
    }

    fn show_parts<R, F>(
        self,
        ctx: &egui::Context,
        add_contents: impl FnOnce(&mut egui::Ui) -> R,
        footer: Option<impl FnOnce(&mut egui::Ui) -> F>,
    ) -> Option<(R, Option<F>)> {
        let Dialog { title, open, default_size, default_width, resizable, scroll, salt } = self;
        let scroll = scroll.unwrap_or(!resizable);
        if let Some(o) = &open {
            if !**o {
                return None;
            }
        }
        let id = match &salt {
            Some(s) => Id::unique(("ohm_dialog", title.as_str(), s.as_str())),
            None => Id::unique(("ohm_dialog", title.as_str())),
        };
        mark_shown(ctx, id);
        let vis = ctx.style_of(ctx.theme()).visuals.clone();
        let dlg_bg = vis.window_fill;
        let dlg_border = vis.window_stroke.color;
        let frame = Frame::new()
            .fill(dlg_bg)
            .stroke(Stroke::new(1.0, dlg_border))
            .corner_radius(CornerRadius::same(8))
            .shadow(vis.window_shadow)
            .inner_margin(Margin::same(0));
        // opens centred on the program window, as Windows dialogs do; it can be moved after
        let mut w = egui::Window::new(title.as_str())
            .id(id)
            .title_bar(false)
            .collapsible(false)
            .resizable(resizable)
            .frame(frame)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center());
        // U6: a dialog never grows past the visible window
        let screen = ctx.content_rect();
        let max_h = (screen.height() - 24.0).max(160.0);
        let max_w = (screen.width() - 24.0).max(200.0);
        w = w.constrain_to(screen).max_height(max_h).max_width(max_w);
        if let Some(s) = default_size {
            w = w.default_size(vec2(s.x.min(max_w), s.y.min(max_h - TITLE_H)));
        }
        if let Some(dw) = default_width {
            w = w.default_width(dw);
        }
        let mut close = false;
        // Esc while typing leaves the text field, it does not close the dialog (the field gives
        // up its focus during this pass, so look before the body runs)
        let typing = ctx.egui_wants_keyboard_input();
        let width_key = id.with("content_w");
        let r = w.show(ctx, |ui| {
            // ── title bar: the theme's accent (red, green, ochre …), title left, × right ──
            let font = FontId::proportional(13.0);
            let accent = ui.visuals().selection.stroke.color;
            let txt_col = on_colour(accent);
            // the bar is painted under the title once the body has set the dialog's width
            let bar_bg = ui.painter().add(egui::Shape::Noop);
            let title_w = ui.ctx().fonts_mut(|f| f.layout_no_wrap(title.clone(), font.clone(), txt_col).size().x);
            let last_w: f32 = ui.data(|d| d.get_temp(width_key)).unwrap_or(0.0);
            let bar_w = if resizable { ui.available_width() } else { last_w.max(title_w + CLOSE_W + 40.0) };
            let (bar, _) = ui.allocate_exact_size(vec2(bar_w, TITLE_H), Sense::hover());
            let p = ui.painter();
            p.text(pos2(bar.min.x + 12.0, bar.center().y), Align2::LEFT_CENTER, &title, font, txt_col);
            let xr = Rect::from_min_max(pos2(bar.max.x - CLOSE_W, bar.min.y), bar.max);
            let xresp = ui.interact(xr, id.with("close"), Sense::click());
            if xresp.hovered() {
                let shade = if txt_col == Color32::WHITE { Color32::from_black_alpha(60) } else { Color32::from_white_alpha(70) };
                p.rect_filled(xr, CornerRadius { nw: 0, ne: 8, sw: 0, se: 0 }, shade);
            }
            let x_col = txt_col;
            let c = xr.center();
            let s = 5.0;
            p.line_segment([pos2(c.x - s, c.y - s), pos2(c.x + s, c.y + s)], Stroke::new(1.0, x_col));
            p.line_segment([pos2(c.x - s, c.y + s), pos2(c.x + s, c.y - s)], Stroke::new(1.0, x_col));
            if xresp.clicked() {
                close = true;
            }
            // ── body ── (U6: scrolls when it is taller than the window; resizable dialogs
            // lay out to their own size and scroll inside)
            let body = |ui: &mut egui::Ui| {
                Frame::new()
                    .inner_margin(Margin { left: 12, right: 12, top: 10, bottom: 12 })
                    .show(ui, |ui| {
                        dialog_spacing(ui);
                        add_contents(ui)
                    })
                    .inner
            };
            // W6: every dialog body scrolls when it is taller than the space left; the footer
            // (when there is one) keeps its room below it
            let foot_h: f32 = ui.data(|d| d.get_temp(id.with("foot_h"))).unwrap_or(0.0);
            let room = (max_h - TITLE_H - 8.0 - foot_h).max(80.0);
            let inner = if scroll {
                egui::ScrollArea::vertical().id_salt(id.with("body")).max_height(room).auto_shrink([!resizable, true]).show(ui, body).inner
            } else {
                body(ui)
            };
            let foot = footer.map(|footer| {
                let top = ui.cursor().min.y;
                let f = Frame::new().inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 10 }).show(ui, |ui| {
                    dialog_spacing(ui);
                    footer(ui)
                });
                let fh = ui.cursor().min.y - top;
                ui.data_mut(|d| d.insert_temp(id.with("foot_h"), fh));
                f.inner
            });
            let used = ui.min_rect().width();
            ui.data_mut(|d| d.insert_temp(width_key, used));
            let full = Rect::from_min_size(bar.min, vec2(used.max(bar.width()), TITLE_H));
            ui.painter().set(bar_bg, egui::epaint::RectShape::filled(full, CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, accent));
            (inner, foot)
        });
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::Escape)) && ctx.top_layer_id().map(|l| l.id == id).unwrap_or(false) {
            close = true;
        }
        if close {
            if let Some(o) = open {
                *o = false;
            }
        }
        r.and_then(|r| r.inner)
    }
}

/// White or near-black text, whichever reads better on `bg` (the dark-yellow theme's accent
/// wants dark text).
pub(crate) fn on_colour(bg: Color32) -> Color32 {
    let l = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
    if l > 140.0 {
        Color32::from_rgb(24, 21, 12)
    } else {
        Color32::WHITE
    }
}

const SHOWN: &str = "ohm_dialog_shown";

/// W3: note that a dialog is on screen this pass, and whether it just opened.
fn mark_shown(ctx: &egui::Context, id: Id) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let prev: u64 = d.get_temp(id.with(SHOWN)).unwrap_or(0);
        if prev + 1 < pass {
            d.insert_temp(Id::unique(SHOWN).with("opened"), pass);
        }
        d.insert_temp(id.with(SHOWN), pass);
        d.insert_temp(Id::unique(SHOWN), pass);
    });
}

/// W3: (a dialog was on screen in the last pass, one opened in the last pass).
pub(crate) fn dialog_state(ctx: &egui::Context) -> (bool, bool) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| {
        let shown: u64 = d.get_temp(Id::unique(SHOWN)).unwrap_or(0);
        let opened: u64 = d.get_temp(Id::unique(SHOWN).with("opened")).unwrap_or(0);
        (shown > 0 && shown + 1 >= pass, opened > 0 && opened + 1 >= pass)
    })
}

/// Control sizes inside dialogs: 23 px high buttons and fields, Windows spacing.
pub(crate) fn dialog_spacing(ui: &mut egui::Ui) {
    let s = ui.spacing_mut();
    s.item_spacing = vec2(8.0, 6.0);
    s.button_padding = vec2(10.0, 3.0);
    s.interact_size.y = 22.0;
}

/// The buttons row of a dialog, right-aligned as in the reference. Items are (label, enabled);
/// the first one is the default button (blue outline). Returns the index of the clicked button.
pub(crate) fn buttons(ui: &mut egui::Ui, items: &[(&str, bool)]) -> Option<usize> {
    let mut clicked = None;
    let accent = ui.visuals().selection.stroke.color;
    ui.add_space(4.0);
    // one row high: a plain right-to-left layout would take all the height left
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 23.0), Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (i, (label, enabled)) in items.iter().enumerate().rev() {
            let mut b = egui::Button::new(*label).min_size(vec2(75.0, 23.0));
            if i == 0 {
                b = b.stroke(Stroke::new(1.5, accent));
            }
            if ui.add_enabled(*enabled, b).clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// A themed tab control: tabs on a line with a crisp 2-tone top accent bar on the active tab.
pub(crate) fn tabs(ui: &mut egui::Ui, selected: &mut u8, labels: &[&str]) {
    let font = FontId::proportional(12.5);
    let vis = ui.visuals();
    let line = vis.widgets.noninteractive.bg_stroke.color;
    let bg_idle = vis.window_fill;
    let bg_hover = vis.widgets.hovered.bg_fill;
    let bg_sel = vis.extreme_bg_color;
    let accent = vis.selection.stroke.color;
    let txt = vis.text_color();
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::hover());
    // L9: the clicks first, then the drawing, so a click never draws one frame of the new
    // tab's label in the old tab's place
    let mut x = row.min.x;
    let mut tabs = vec![];
    for (i, label) in labels.iter().enumerate() {
        let w = ui.ctx().fonts_mut(|f| f.layout_no_wrap((*label).to_string(), font.clone(), txt).size().x) + 20.0;
        let r = Rect::from_min_size(pos2(x, row.min.y + 2.0), vec2(w, row.height() - 2.0));
        let resp = ui.interact(r, ui.scope_id().with(("tab", i, *label)), Sense::click());
        if resp.clicked() {
            *selected = i as u8;
        }
        tabs.push((r, resp.hovered()));
        x += w - 1.0;
    }
    let mut sel_rect = None;
    for (i, (label, (r, hovered))) in labels.iter().zip(tabs).enumerate() {
        let p = ui.painter();
        if *selected == i as u8 {
            sel_rect = Some((r.expand2(vec2(0.0, 2.0)).translate(vec2(0.0, -1.0)), *label));
            continue;
        }
        p.rect_filled(r, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, if hovered { bg_hover } else { bg_idle });
        p.rect_stroke(r, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        p.text(r.center(), Align2::CENTER_CENTER, *label, font.clone(), txt);
    }
    let p = ui.painter();
    p.line_segment([pos2(row.min.x, row.max.y - 0.5), pos2(row.max.x, row.max.y - 0.5)], Stroke::new(1.0, line));
    if let Some((r, label)) = sel_rect {
        p.rect_filled(r, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, bg_sel);
        p.rect_stroke(r, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        p.line_segment([pos2(r.min.x + 1.0, r.min.y + 1.0), pos2(r.max.x - 1.0, r.min.y + 1.0)], Stroke::new(2.0, accent));
        p.line_segment([pos2(r.min.x + 1.0, row.max.y - 0.5), pos2(r.max.x - 1.0, row.max.y - 0.5)], Stroke::new(1.5, bg_sel));
        p.text(r.center(), Align2::CENTER_CENTER, label, font, txt);
    }
    ui.add_space(4.0);
}

/// A one-line text field whose text, while it has focus, is kept exactly as typed in the UI's
/// memory, so a value that the model normalises (trimmed, parsed, replaced by a default when
/// empty) does not snap back under the cursor. Returns the response and the typed text when it
/// changed this frame.
pub fn buffered_singleline(ui: &mut egui::Ui, id: egui::Id, shown: &str, width: f32, hint: &str, enabled: bool) -> (egui::Response, Option<String>) {
    let mut t: String = ui.data(|m| m.get_temp(id)).unwrap_or_else(|| shown.to_string());
    let r = ui.add_enabled(enabled, egui::TextEdit::singleline(&mut t).hint_text(hint).desired_width(width).id(id));
    if r.has_focus() {
        ui.data_mut(|m| m.insert_temp(id, t.clone()));
    } else {
        ui.data_mut(|m| m.remove::<String>(id));
    }
    let changed = r.changed();
    (r, changed.then_some(t))
}
