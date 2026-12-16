//! Small vector toolbar icons (own artwork, drawn with primitives).

use eframe::egui::{self, pos2, Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};

pub fn sep(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 24.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(rect.center().x, rect.min.y + 4.0), pos2(rect.center().x, rect.max.y - 4.0)],
        Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
    );
}

/// Vertical divider for the taller top horizontal command ribbon.
pub fn ribbon_sep(ui: &mut egui::Ui, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 44.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(rect.center().x, rect.min.y + 5.0), pos2(rect.center().x, rect.max.y - 5.0)],
        Stroke::new(1.0, col),
    );
}

/// Bigger, high-contrast 2-tone icons for the top horizontal command ribbon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RibbonIco {
    Select,
    Wire,
    Batch,
    AutoWire,
    Place,
    RefTo,
    RefFrom,
    Field,
    Text,
    Shapes,
    Zoom,
    WireNum,
    SignalNum,
    DbEditor,
    PlotFrame,
    RefreshReports,
    AlignLeft,
    AlignCenterH,
    AlignRight,
    AlignTop,
    AlignMiddleV,
    AlignBottom,
    DistributeH,
    DistributeV,
}

/// Draw a 24x24 duotone vector icon inside `r` using the active 2-tone theme palette.
pub fn draw_ribbon(p: &egui::Painter, r: Rect, ico: RibbonIco, pal: &crate::theme::Palette, enabled: bool) {
    let u = |x: f32, y: f32| -> Pos2 { pos2(r.min.x + x / 24.0 * r.width(), r.min.y + y / 24.0 * r.height()) };
    let fade = |c: Color32| if enabled { c } else { Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 95) };
    let accent = fade(pal.accent);
    let accent_soft = fade(pal.accent_soft);
    let ink = fade(pal.text);
    let ok = fade(pal.ok);
    let warn = fade(pal.warn);
    let well = fade(pal.well);
    let line = |a: (f32, f32), b: (f32, f32), w: f32, c: Color32| {
        p.line_segment([u(a.0, a.1), u(b.0, b.1)], Stroke::new(w, c));
    };
    let poly = |pts: &[(f32, f32)], fill: Color32, edge: Stroke| {
        let v: Vec<Pos2> = pts.iter().map(|q| u(q.0, q.1)).collect();
        p.add(Shape::convex_polygon(v, fill, edge));
    };
    match ico {
        RibbonIco::Select => {
            poly(&[(5.0, 3.0), (19.0, 11.5), (12.2, 13.4), (9.8, 20.0)], accent_soft, Stroke::new(2.0, accent));
        }
        RibbonIco::Wire => {
            p.add(Shape::line(vec![u(5.0, 19.0), u(5.0, 7.0), u(19.0, 7.0)], Stroke::new(2.4, accent)));
            p.circle(u(5.0, 19.0), r.width() * 0.13, well, Stroke::new(2.0, ink));
            p.circle_filled(u(19.0, 7.0), r.width() * 0.13, accent);
        }
        RibbonIco::Batch => {
            p.add(Shape::line(vec![u(4.0, 19.5), u(4.0, 5.0), u(20.0, 5.0)], Stroke::new(2.0, accent)));
            p.add(Shape::line(vec![u(9.0, 19.5), u(9.0, 10.0), u(20.0, 10.0)], Stroke::new(2.0, ink)));
            p.add(Shape::line(vec![u(14.0, 19.5), u(14.0, 15.0), u(20.0, 15.0)], Stroke::new(2.0, warn)));
        }
        RibbonIco::AutoWire => {
            let b = Rect::from_two_pos(u(3.5, 3.5), u(20.5, 20.5));
            p.rect_filled(b, 3.0, accent_soft);
            p.rect_stroke(b, 3.0, Stroke::new(1.6, accent), StrokeKind::Inside);
            line((7.5, 12.0), (16.5, 12.0), 2.2, ink);
            line((12.0, 7.5), (12.0, 16.5), 2.2, ink);
        }
        RibbonIco::Place => {
            let b = Rect::from_two_pos(u(6.0, 5.0), u(18.0, 19.0));
            p.rect_filled(b, 2.0, accent_soft);
            p.rect_stroke(b, 2.0, Stroke::new(1.9, ink), StrokeKind::Inside);
            for y in [9.0, 15.0] {
                line((2.0, y), (6.0, y), 2.2, accent);
                line((18.0, y), (22.0, y), 2.2, accent);
            }
            p.circle_filled(u(12.0, 12.0), r.width() * 0.09, accent);
        }
        RibbonIco::RefTo => {
            p.circle(u(4.5, 12.0), r.width() * 0.11, well, Stroke::new(2.0, ink));
            line((7.0, 12.0), (14.0, 12.0), 2.5, accent);
            poly(&[(13.5, 6.5), (21.5, 12.0), (13.5, 17.5)], accent, Stroke::NONE);
        }
        RibbonIco::RefFrom => {
            poly(&[(2.5, 6.5), (10.5, 12.0), (2.5, 17.5)], ok, Stroke::NONE);
            line((10.0, 12.0), (17.0, 12.0), 2.5, ok);
            p.circle(u(19.5, 12.0), r.width() * 0.11, well, Stroke::new(2.0, ink));
        }
        RibbonIco::Field => {
            let b = Rect::from_two_pos(u(3.0, 5.0), u(21.0, 19.0));
            p.rect_filled(b, 2.0, pal.warn_soft);
            p.rect_stroke(b, 2.0, Stroke::new(1.8, warn), StrokeKind::Inside);
            p.text(u(12.0, 12.5), egui::Align2::CENTER_CENTER, "=+", egui::FontId::monospace(r.height() * 0.42), ink);
        }
        RibbonIco::Text => {
            line((5.0, 5.5), (19.0, 5.5), 2.4, ink);
            line((12.0, 5.5), (12.0, 19.0), 2.4, ink);
            line((8.5, 19.0), (15.5, 19.0), 2.2, ink);
            p.circle_filled(u(18.5, 17.5), r.width() * 0.11, accent);
        }
        RibbonIco::Shapes => {
            let sq = Rect::from_two_pos(u(3.5, 10.0), u(13.0, 19.5));
            p.rect_filled(sq, 1.5, accent_soft);
            p.rect_stroke(sq, 1.5, Stroke::new(1.9, accent), StrokeKind::Inside);
            p.circle(u(15.5, 8.5), r.width() * 0.21, well, Stroke::new(1.9, ink));
        }
        RibbonIco::Zoom => {
            p.circle(u(10.5, 10.5), r.width() * 0.27, accent_soft, Stroke::new(2.0, ink));
            line((15.2, 15.2), (20.5, 20.5), 2.6, accent);
            line((8.0, 10.5), (13.0, 10.5), 1.9, accent);
            line((10.5, 8.0), (10.5, 13.0), 1.9, accent);
        }
        RibbonIco::WireNum => {
            line((3.0, 18.5), (21.0, 18.5), 2.2, ink);
            p.circle_filled(u(4.0, 18.5), r.width() * 0.08, ink);
            p.circle_filled(u(20.0, 18.5), r.width() * 0.08, ink);
            let b = Rect::from_two_pos(u(5.5, 3.0), u(18.5, 13.5));
            p.rect_filled(b, 2.5, accent_soft);
            p.rect_stroke(b, 2.5, Stroke::new(1.7, accent), StrokeKind::Inside);
            p.text(b.center(), egui::Align2::CENTER_CENTER, "#1", egui::FontId::monospace(r.height() * 0.38), accent);
        }
        RibbonIco::SignalNum => {
            p.add(Shape::line(vec![u(2.5, 17.0), u(7.5, 17.0), u(10.0, 12.0), u(13.0, 20.0), u(15.5, 17.0), u(21.5, 17.0)], Stroke::new(2.0, ok)));
            let b = Rect::from_two_pos(u(10.5, 2.5), u(21.5, 11.5));
            p.rect_filled(b, 2.0, accent_soft);
            p.rect_stroke(b, 2.0, Stroke::new(1.6, accent), StrokeKind::Inside);
            p.text(b.center(), egui::Align2::CENTER_CENTER, "S#", egui::FontId::monospace(r.height() * 0.34), accent);
        }
        RibbonIco::DbEditor => {
            let body = Rect::from_two_pos(u(5.0, 6.0), u(19.0, 19.0));
            p.rect_filled(body, 3.0, accent_soft);
            p.rect_stroke(body, 3.0, Stroke::new(1.8, ink), StrokeKind::Inside);
            line((5.0, 10.5), (19.0, 10.5), 1.6, accent);
            line((5.0, 14.8), (19.0, 14.8), 1.6, accent);
        }
        RibbonIco::PlotFrame => {
            let outer = Rect::from_two_pos(u(3.0, 4.5), u(21.0, 19.5));
            p.rect_filled(outer, 1.5, well);
            p.rect_stroke(outer, 1.5, Stroke::new(1.8, ink), StrokeKind::Inside);
            let tb = Rect::from_two_pos(u(12.0, 13.0), u(21.0, 19.5));
            p.rect_filled(tb, 0.0, accent_soft);
            p.rect_stroke(tb, 0.0, Stroke::new(1.6, accent), StrokeKind::Inside);
        }
        RibbonIco::RefreshReports => {
            let doc = Rect::from_two_pos(u(3.0, 3.0), u(15.5, 18.5));
            p.rect_filled(doc, 2.0, well);
            p.rect_stroke(doc, 2.0, Stroke::new(1.7, ink), StrokeKind::Inside);
            for y in [7.0, 10.5, 14.0] {
                line((5.5, y), (13.0, y), 1.5, ink);
            }
            // Circular refresh badge at bottom-right
            let cx = 16.0f32;
            let cy = 15.5f32;
            let rad = 5.0f32;
            p.circle_filled(u(cx, cy), r.width() * 0.25, well);
            let mut arc = Vec::with_capacity(11);
            for i in 0..=10 {
                let a = (-40.0 + i as f32 * 26.0).to_radians();
                arc.push(u(cx + rad * a.cos(), cy + rad * a.sin()));
            }
            p.add(Shape::line(arc, Stroke::new(2.1, accent)));
            // Arrowhead at the start of the arc (top-right of the circle)
            poly(&[(19.8, 10.2), (21.6, 13.8), (17.6, 13.4)], accent, Stroke::NONE);
        }
        RibbonIco::AlignLeft => {
            line((4.0, 3.0), (4.0, 21.0), 2.2, accent);
            let b1 = Rect::from_two_pos(u(6.5, 5.5), u(19.5, 10.5));
            let b2 = Rect::from_two_pos(u(6.5, 13.5), u(14.5, 18.5));
            for b in [b1, b2] {
                p.rect_filled(b, 1.5, accent_soft);
                p.rect_stroke(b, 1.5, Stroke::new(1.6, ink), StrokeKind::Inside);
            }
        }
        RibbonIco::AlignCenterH => {
            line((12.0, 3.0), (12.0, 21.0), 2.0, accent);
            let b1 = Rect::from_two_pos(u(4.5, 5.5), u(19.5, 10.5));
            let b2 = Rect::from_two_pos(u(7.5, 13.5), u(16.5, 18.5));
            for b in [b1, b2] {
                p.rect_filled(b, 1.5, accent_soft);
                p.rect_stroke(b, 1.5, Stroke::new(1.6, ink), StrokeKind::Inside);
            }
        }
        RibbonIco::AlignRight => {
            line((20.0, 3.0), (20.0, 21.0), 2.2, accent);
            let b1 = Rect::from_two_pos(u(4.5, 5.5), u(17.5, 10.5));
            let b2 = Rect::from_two_pos(u(9.5, 13.5), u(17.5, 18.5));
            for b in [b1, b2] {
                p.rect_filled(b, 1.5, accent_soft);
                p.rect_stroke(b, 1.5, Stroke::new(1.6, ink), StrokeKind::Inside);
            }
        }
        RibbonIco::AlignTop => {
            line((3.0, 4.0), (21.0, 4.0), 2.2, accent);
            let b1 = Rect::from_two_pos(u(5.5, 6.5), u(10.5, 19.5));
            let b2 = Rect::from_two_pos(u(13.5, 6.5), u(18.5, 14.5));
            for b in [b1, b2] {
                p.rect_filled(b, 1.5, accent_soft);
                p.rect_stroke(b, 1.5, Stroke::new(1.6, ink), StrokeKind::Inside);
            }
        }
        RibbonIco::AlignMiddleV => {
            line((3.0, 12.0), (21.0, 12.0), 2.0, accent);
            let b1 = Rect::from_two_pos(u(5.5, 4.5), u(10.5, 19.5));
            let b2 = Rect::from_two_pos(u(13.5, 7.5), u(18.5, 16.5));
            for b in [b1, b2] {
                p.rect_filled(b, 1.5, accent_soft);
                p.rect_stroke(b, 1.5, Stroke::new(1.6, ink), StrokeKind::Inside);
            }
        }
        RibbonIco::AlignBottom => {
            line((3.0, 20.0), (21.0, 20.0), 2.2, accent);
            let b1 = Rect::from_two_pos(u(5.5, 4.5), u(10.5, 17.5));
            let b2 = Rect::from_two_pos(u(13.5, 9.5), u(18.5, 17.5));
            for b in [b1, b2] {
                p.rect_filled(b, 1.5, accent_soft);
                p.rect_stroke(b, 1.5, Stroke::new(1.6, ink), StrokeKind::Inside);
            }
        }
        RibbonIco::DistributeH => {
            line((3.5, 4.0), (3.5, 20.0), 2.0, accent);
            line((20.5, 4.0), (20.5, 20.0), 2.0, accent);
            let b = Rect::from_two_pos(u(9.0, 6.5), u(15.0, 17.5));
            p.rect_filled(b, 1.5, accent_soft);
            p.rect_stroke(b, 1.5, Stroke::new(1.6, ink), StrokeKind::Inside);
        }
        RibbonIco::DistributeV => {
            line((4.0, 3.5), (20.0, 3.5), 2.0, accent);
            line((4.0, 20.5), (20.0, 20.5), 2.0, accent);
            let b = Rect::from_two_pos(u(6.5, 9.0), u(17.5, 15.0));
            p.rect_filled(b, 1.5, accent_soft);
            p.rect_stroke(b, 1.5, Stroke::new(1.6, ink), StrokeKind::Inside);
        }
    }
}

/// Stacked flashy icon + label tile for the top horizontal command bar.
#[allow(clippy::too_many_arguments)]
pub fn ribbon_tile(
    ui: &mut egui::Ui,
    ico: RibbonIco,
    label: &str,
    key: &str,
    tip: &str,
    pal: &crate::theme::Palette,
    enabled: bool,
    active: bool,
) -> bool {
    let w = (label.chars().count() as f32 * 6.8 + 16.0).max(54.0);
    let size = egui::vec2(w, 46.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let r = rect.shrink(1.0);
    if active {
        p.rect_filled(r, 6.0, pal.accent_soft);
        p.rect_stroke(r, 6.0, Stroke::new(1.2, pal.accent), StrokeKind::Inside);
        p.line_segment([pos2(r.min.x + 8.0, r.max.y - 1.0), pos2(r.max.x - 8.0, r.max.y - 1.0)], Stroke::new(2.2, pal.accent));
    } else if enabled && resp.hovered() {
        p.rect_filled(r, 6.0, pal.elev);
        p.rect_stroke(r, 6.0, Stroke::new(1.0, pal.border_hi), StrokeKind::Inside);
    }
    let icon_rect = Rect::from_center_size(pos2(r.center().x, r.min.y + 15.5), egui::vec2(22.0, 22.0));
    draw_ribbon(p, icon_rect, ico, pal, enabled);
    if !key.is_empty() {
        p.text(pos2(r.max.x - 4.0, r.min.y + 4.0), egui::Align2::RIGHT_TOP, key, egui::FontId::monospace(9.5), pal.muted);
    }
    let lbl_col = if !enabled {
        Color32::from_rgba_unmultiplied(pal.muted.r(), pal.muted.g(), pal.muted.b(), 120)
    } else if active {
        pal.accent_hi
    } else {
        pal.text
    };
    p.text(pos2(r.center().x, r.max.y - 8.5), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(11.0), lbl_col);
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let resp = resp.on_hover_text(tip);
    enabled && resp.clicked()
}

