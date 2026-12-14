//! Small vector toolbar icons (own artwork, drawn with primitives).

use eframe::egui::{self, pos2, Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ico {
    New,
    Open,
    Save,
    SaveAs,
    Undo,
    Redo,
    Delete,
    Rotate,
    Pdf,
    Csv,
    Select,
    Wire,
    Text,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Grid,
    PrevSheet,
    NextSheet,
    WireNum,
    ClearNum,
    Check,
    Reports,
    CompEditor,
    Settings,
    NewSheet,
    DelSheet,
    SheetProps,
    PlaceNext,
    DevProps,
    Renumber,
    Help,
    UpdateLib,
    Net,
    BatchWire,
}

const BLUE: Color32 = Color32::from_rgb(40, 96, 196);
const DBLUE: Color32 = Color32::from_rgb(28, 60, 130);
const YEL: Color32 = Color32::from_rgb(244, 204, 84);
const DYEL: Color32 = Color32::from_rgb(176, 132, 30);
const RED: Color32 = Color32::from_rgb(206, 52, 44);
const GRN: Color32 = Color32::from_rgb(40, 150, 64);
const GRY: Color32 = Color32::from_rgb(96, 96, 96);
const WHT: Color32 = Color32::WHITE;

pub fn draw(p: &egui::Painter, r: Rect, ico: Ico, enabled: bool) {
    let u = |x: f32, y: f32| -> Pos2 { pos2(r.min.x + x / 16.0 * r.width(), r.min.y + y / 16.0 * r.height()) };
    let fade = |c: Color32| if enabled { c } else { Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 90) };
    let st = |w: f32, c: Color32| Stroke::new(w, fade(c));
    let line = |a: (f32, f32), b: (f32, f32), w: f32, c: Color32| {
        p.line_segment([u(a.0, a.1), u(b.0, b.1)], st(w, c));
    };
    let rectf = |a: (f32, f32), b: (f32, f32), fill: Color32, edge: Color32| {
        let rr = Rect::from_two_pos(u(a.0, a.1), u(b.0, b.1));
        p.rect_filled(rr, 0.0, fade(fill));
        p.rect_stroke(rr, 0.0, st(1.0, edge), StrokeKind::Inside);
    };
    let poly = |pts: &[(f32, f32)], fill: Color32, edge: Color32| {
        let v: Vec<Pos2> = pts.iter().map(|q| u(q.0, q.1)).collect();
        p.add(Shape::convex_polygon(v, fade(fill), st(1.0, edge)));
    };
    let page = || {
        poly(&[(3.0, 1.0), (10.0, 1.0), (13.0, 4.0), (13.0, 15.0), (3.0, 15.0)], WHT, GRY);
    };
    let folder = || {
        poly(&[(1.0, 4.0), (6.0, 4.0), (7.0, 5.5), (14.0, 5.5), (14.0, 14.0), (1.0, 14.0)], YEL, DYEL);
    };
    let magnifier = || {
        p.circle_stroke(u(6.5, 6.5), r.width() * 0.26, st(1.4, DBLUE));
        line((9.5, 9.5), (14.5, 14.5), 2.2, DBLUE);
    };
    match ico {
        Ico::New => {
            page();
            p.circle_filled(u(12.0, 4.0), r.width() * 0.16, fade(YEL));
        }
        Ico::Open => {
            folder();
            poly(&[(3.0, 8.0), (15.5, 8.0), (13.0, 14.0), (1.0, 14.0)], Color32::from_rgb(252, 226, 140), DYEL);
        }
        Ico::Save => {
            rectf((2.0, 2.0), (14.0, 14.0), BLUE, DBLUE);
            rectf((4.5, 2.5), (11.5, 7.0), WHT, GRY);
            rectf((5.0, 10.0), (11.0, 14.0), Color32::from_rgb(200, 200, 210), GRY);
        }
        Ico::SaveAs => {
            folder();
            rectf((8.0, 8.0), (15.0, 15.0), BLUE, DBLUE);
            rectf((9.5, 8.5), (13.5, 11.0), WHT, GRY);
        }
        Ico::Undo | Ico::Redo => {
            let flip = ico == Ico::Redo;
            let f = |x: f32| if flip { 16.0 - x } else { x };
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.1 - i as f32 / 12.0 * 1.2);
                    u(f(8.5 + 5.0 * a.cos()), 10.0 - 5.0 * a.sin())
                })
                .collect();
            p.add(Shape::line(pts, st(2.0, BLUE)));
            poly(&[(f(1.0), 7.0), (f(6.5), 7.0), (f(3.5), 12.0)], BLUE, BLUE);
        }
        Ico::Delete => {
            line((3.0, 3.0), (13.0, 13.0), 2.4, RED);
            line((13.0, 3.0), (3.0, 13.0), 2.4, RED);
        }
        Ico::Rotate => {
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = std::f32::consts::PI * (0.2 + i as f32 / 14.0 * 1.5);
                    u(8.0 + 5.5 * a.cos(), 8.0 - 5.5 * a.sin())
                })
                .collect();
            p.add(Shape::line(pts, st(1.8, GRN)));
            poly(&[(11.0, 1.5), (15.0, 5.0), (10.0, 6.5)], GRN, GRN);
        }
        Ico::Pdf => {
            page();
            rectf((1.0, 8.0), (11.0, 13.5), RED, RED);
            p.text(u(6.0, 10.8), egui::Align2::CENTER_CENTER, "PDF", egui::FontId::proportional(r.height() * 0.3), fade(WHT));
        }
        Ico::Csv => {
            page();
            for y in [5.0, 8.0, 11.0] {
                line((4.5, y), (11.5, y), 1.0, GRN);
            }
            line((8.0, 4.0), (8.0, 13.0), 1.0, GRN);
        }
        Ico::Select => {
            poly(&[(4.0, 2.0), (12.5, 10.0), (8.5, 10.5), (6.0, 14.5)], WHT, Color32::BLACK);
        }
        Ico::Wire => {
            p.add(Shape::line(vec![u(2.0, 13.0), u(2.0, 4.0), u(14.0, 4.0)], st(1.6, Color32::BLACK)));
            p.circle_filled(u(2.0, 13.0), r.width() * 0.09, fade(BLUE));
            p.circle_filled(u(14.0, 4.0), r.width() * 0.09, fade(BLUE));
        }
        Ico::BatchWire => {
            // three parallel connections bending together
            for (i, c) in [(0.0f32, BLUE), (3.0, BLUE), (6.0, BLUE)] {
                p.add(Shape::line(vec![u(2.0 + i, 14.0), u(2.0 + i, 8.0 - i), u(14.0, 8.0 - i)], st(1.3, Color32::BLACK)));
                p.circle_filled(u(2.0 + i, 14.0), r.width() * 0.07, fade(c));
            }
        }
        Ico::Text => {
            p.text(u(8.0, 8.5), egui::Align2::CENTER_CENTER, "T", egui::FontId::proportional(r.height() * 0.95), fade(Color32::BLACK));
        }
        Ico::ZoomIn | Ico::ZoomOut | Ico::ZoomFit => {
            magnifier();
            if ico != Ico::ZoomFit {
                line((4.5, 6.5), (8.5, 6.5), 1.4, DBLUE);
            }
            if ico == Ico::ZoomIn {
                line((6.5, 4.5), (6.5, 8.5), 1.4, DBLUE);
            }
            if ico == Ico::ZoomFit {
                p.rect_stroke(Rect::from_two_pos(u(4.5, 5.0), u(8.5, 8.0)), 0.0, st(1.0, DBLUE), StrokeKind::Middle);
            }
        }
        Ico::Grid => {
            for i in 0..4 {
                let v = 2.5 + i as f32 * 3.6;
                for j in 0..4 {
                    p.circle_filled(u(v, 2.5 + j as f32 * 3.6), 1.0, fade(Color32::BLACK));
                }
            }
        }
        Ico::PrevSheet | Ico::NextSheet => {
            page();
            let f = |x: f32| if ico == Ico::PrevSheet { 16.0 - x } else { x };
            poly(&[(f(5.0), 5.0), (f(11.0), 8.5), (f(5.0), 12.0)], BLUE, DBLUE);
        }
        Ico::WireNum => {
            line((1.0, 12.0), (15.0, 12.0), 1.4, Color32::BLACK);
            p.text(u(8.0, 6.0), egui::Align2::CENTER_CENTER, "12", egui::FontId::proportional(r.height() * 0.55), fade(RED));
        }
        Ico::ClearNum => {
            line((1.0, 12.0), (15.0, 12.0), 1.4, Color32::BLACK);
            p.text(u(7.0, 6.0), egui::Align2::CENTER_CENTER, "12", egui::FontId::proportional(r.height() * 0.5), fade(GRY));
            line((10.0, 1.5), (15.0, 9.0), 1.8, RED);
        }
        Ico::Check => {
            p.add(Shape::line(vec![u(2.0, 8.5), u(6.5, 13.0), u(14.5, 3.0)], st(2.4, GRN)));
        }
        Ico::Reports => {
            page();
            for (i, y) in [4.5f32, 7.0, 9.5, 12.0].iter().enumerate() {
                line((5.0, *y), (if i % 2 == 0 { 11.0 } else { 9.0 }, *y), 1.0, BLUE);
            }
        }
        Ico::CompEditor => {
            rectf((2.0, 3.0), (11.0, 13.0), Color32::from_rgb(230, 236, 248), DBLUE);
            for y in [5.5, 8.0, 10.5] {
                line((0.5, y), (2.0, y), 1.0, DBLUE);
                line((11.0, y), (12.5, y), 1.0, DBLUE);
            }
            line((9.0, 14.5), (15.0, 8.5), 2.0, DYEL);
        }
        Ico::Settings => {
            p.circle_stroke(u(8.0, 8.0), r.width() * 0.25, st(2.4, GRY));
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                line((8.0 + 4.5 * a.cos(), 8.0 + 4.5 * a.sin()), (8.0 + 6.8 * a.cos(), 8.0 + 6.8 * a.sin()), 2.2, GRY);
            }
        }
        Ico::NewSheet => {
            page();
            line((8.0, 6.0), (8.0, 12.0), 1.6, GRN);
            line((5.0, 9.0), (11.0, 9.0), 1.6, GRN);
        }
        Ico::DelSheet => {
            page();
            line((5.0, 6.0), (11.0, 12.0), 1.6, RED);
            line((11.0, 6.0), (5.0, 12.0), 1.6, RED);
        }
        Ico::SheetProps => {
            page();
            for y in [5.0, 7.5, 10.0, 12.5] {
                line((5.0, y), (11.0, y), 1.0, GRY);
            }
        }
        Ico::PlaceNext => {
            rectf((1.5, 2.0), (7.0, 7.5), WHT, GRY);
            rectf((7.5, 8.5), (14.5, 14.5), Color32::from_rgb(220, 232, 255), BLUE);
            line((5.0, 8.0), (8.5, 11.0), 1.4, BLUE);
        }
        Ico::DevProps => {
            rectf((3.0, 2.0), (13.0, 14.0), WHT, GRY);
            p.text(u(8.0, 8.5), egui::Align2::CENTER_CENTER, "-K", egui::FontId::proportional(r.height() * 0.5), fade(DBLUE));
        }
        Ico::Renumber => {
            p.text(u(5.0, 5.0), egui::Align2::CENTER_CENTER, "K1", egui::FontId::proportional(r.height() * 0.45), fade(DBLUE));
            p.text(u(10.5, 11.5), egui::Align2::CENTER_CENTER, "K2", egui::FontId::proportional(r.height() * 0.45), fade(RED));
        }
        Ico::Help => {
            p.circle_filled(u(8.0, 8.0), r.width() * 0.45, fade(BLUE));
            p.text(u(8.0, 8.3), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(r.height() * 0.7), fade(WHT));
        }
        Ico::UpdateLib => {
            rectf((2.0, 3.0), (14.0, 13.0), Color32::from_rgb(236, 236, 236), GRY);
            line((5.0, 8.0), (11.0, 8.0), 1.6, GRN);
            poly(&[(9.0, 5.5), (12.5, 8.0), (9.0, 10.5)], GRN, GRN);
        }
        Ico::Net => {
            p.add(Shape::line(vec![u(1.0, 4.0), u(9.0, 4.0), u(9.0, 13.0)], st(1.6, GRN)));
            line((9.0, 8.0), (15.0, 8.0), 1.6, GRN);
            p.circle_filled(u(9.0, 8.0), r.width() * 0.1, fade(GRN));
        }
    }
}

/// Flat toolbar button showing an icon; returns true when clicked.
pub fn button(ui: &mut egui::Ui, ico: Ico, tip: &str, enabled: bool, selected: bool) -> bool {
    let size = egui::vec2(24.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if selected {
        p.rect_filled(rect.shrink(1.0), 2.0, Color32::from_rgb(204, 228, 247));
        p.rect_stroke(rect.shrink(1.0), 2.0, Stroke::new(1.0, Color32::from_rgb(120, 170, 220)), StrokeKind::Inside);
    } else if enabled && resp.hovered() {
        p.rect_filled(rect.shrink(1.0), 2.0, Color32::from_rgb(229, 241, 251));
        p.rect_stroke(rect.shrink(1.0), 2.0, Stroke::new(1.0, Color32::from_rgb(160, 200, 236)), StrokeKind::Inside);
    }
    draw(p, rect.shrink(4.0), ico, enabled);
    let resp = resp.on_hover_text(tip);
    enabled && resp.clicked()
}

/// Dotted grip at the start of a toolbar row.
pub fn grip(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(6.0, 24.0), Sense::hover());
    let p = ui.painter();
    for i in 0..5 {
        p.circle_filled(pos2(rect.center().x, rect.min.y + 5.0 + i as f32 * 3.5), 0.9, Color32::from_rgb(150, 150, 150));
    }
}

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

