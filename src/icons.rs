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
    let u = |x: f32, y: f32| -> Pos2 {
        pos2(
            r.min.x + x / 16.0 * r.width(),
            r.min.y + y / 16.0 * r.height(),
        )
    };
    let fade = |c: Color32| {
        if enabled {
            c
        } else {
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 90)
        }
    };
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
        poly(
            &[
                (3.0, 1.0),
                (10.0, 1.0),
                (13.0, 4.0),
                (13.0, 15.0),
                (3.0, 15.0),
            ],
            WHT,
            GRY,
        );
    };
    let folder = || {
        poly(
            &[
                (1.0, 4.0),
                (6.0, 4.0),
                (7.0, 5.5),
                (14.0, 5.5),
                (14.0, 14.0),
                (1.0, 14.0),
            ],
            YEL,
            DYEL,
        );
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
            poly(
                &[(3.0, 8.0), (15.5, 8.0), (13.0, 14.0), (1.0, 14.0)],
                Color32::from_rgb(252, 226, 140),
                DYEL,
            );
        }
        Ico::Save => {
            rectf((2.0, 2.0), (14.0, 14.0), BLUE, DBLUE);
            rectf((4.5, 2.5), (11.5, 7.0), WHT, GRY);
            rectf(
                (5.0, 10.0),
                (11.0, 14.0),
                Color32::from_rgb(200, 200, 210),
                GRY,
            );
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
            p.text(
                u(6.0, 10.8),
                egui::Align2::CENTER_CENTER,
                "PDF",
                egui::FontId::proportional(r.height() * 0.3),
                fade(WHT),
            );
        }
        Ico::Csv => {
            page();
            for y in [5.0, 8.0, 11.0] {
                line((4.5, y), (11.5, y), 1.0, GRN);
            }
            line((8.0, 4.0), (8.0, 13.0), 1.0, GRN);
        }
        Ico::Select => {
            poly(
                &[(4.0, 2.0), (12.5, 10.0), (8.5, 10.5), (6.0, 14.5)],
                WHT,
                Color32::BLACK,
            );
        }
        Ico::Wire => {
            p.add(Shape::line(
                vec![u(2.0, 13.0), u(2.0, 4.0), u(14.0, 4.0)],
                st(1.6, Color32::BLACK),
            ));
            p.circle_filled(u(2.0, 13.0), r.width() * 0.09, fade(BLUE));
            p.circle_filled(u(14.0, 4.0), r.width() * 0.09, fade(BLUE));
        }
        Ico::Text => {
            p.text(
                u(8.0, 8.5),
                egui::Align2::CENTER_CENTER,
                "T",
                egui::FontId::proportional(r.height() * 0.95),
                fade(Color32::BLACK),
            );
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
                p.rect_stroke(
                    Rect::from_two_pos(u(4.5, 5.0), u(8.5, 8.0)),
                    0.0,
                    st(1.0, DBLUE),
                    StrokeKind::Middle,
                );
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
            poly(
                &[(f(5.0), 5.0), (f(11.0), 8.5), (f(5.0), 12.0)],
                BLUE,
                DBLUE,
            );
        }
        Ico::WireNum => {
            line((1.0, 12.0), (15.0, 12.0), 1.4, Color32::BLACK);
            p.text(
                u(8.0, 6.0),
                egui::Align2::CENTER_CENTER,
                "12",
                egui::FontId::proportional(r.height() * 0.55),
                fade(RED),
            );
        }
        Ico::ClearNum => {
            line((1.0, 12.0), (15.0, 12.0), 1.4, Color32::BLACK);
            p.text(
                u(7.0, 6.0),
                egui::Align2::CENTER_CENTER,
                "12",
                egui::FontId::proportional(r.height() * 0.5),
                fade(GRY),
            );
            line((10.0, 1.5), (15.0, 9.0), 1.8, RED);
        }
        Ico::Check => {
            p.add(Shape::line(
                vec![u(2.0, 8.5), u(6.5, 13.0), u(14.5, 3.0)],
                st(2.4, GRN),
            ));
        }
        Ico::Reports => {
            page();
            for (i, y) in [4.5f32, 7.0, 9.5, 12.0].iter().enumerate() {
                line(
                    (5.0, *y),
                    (if i % 2 == 0 { 11.0 } else { 9.0 }, *y),
                    1.0,
                    BLUE,
                );
            }
        }
        Ico::CompEditor => {
            rectf(
                (2.0, 3.0),
                (11.0, 13.0),
                Color32::from_rgb(230, 236, 248),
                DBLUE,
            );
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
                line(
                    (8.0 + 4.5 * a.cos(), 8.0 + 4.5 * a.sin()),
                    (8.0 + 6.8 * a.cos(), 8.0 + 6.8 * a.sin()),
                    2.2,
                    GRY,
                );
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
            rectf(
                (7.5, 8.5),
                (14.5, 14.5),
                Color32::from_rgb(220, 232, 255),
                BLUE,
            );
            line((5.0, 8.0), (8.5, 11.0), 1.4, BLUE);
        }
        Ico::DevProps => {
            rectf((3.0, 2.0), (13.0, 14.0), WHT, GRY);
            p.text(
                u(8.0, 8.5),
                egui::Align2::CENTER_CENTER,
                "-K",
                egui::FontId::proportional(r.height() * 0.5),
                fade(DBLUE),
            );
        }
        Ico::Renumber => {
            p.text(
                u(5.0, 5.0),
                egui::Align2::CENTER_CENTER,
                "K1",
                egui::FontId::proportional(r.height() * 0.45),
                fade(DBLUE),
            );
            p.text(
                u(10.5, 11.5),
                egui::Align2::CENTER_CENTER,
                "K2",
                egui::FontId::proportional(r.height() * 0.45),
                fade(RED),
            );
        }
        Ico::Help => {
            p.circle_filled(u(8.0, 8.0), r.width() * 0.45, fade(BLUE));
            p.text(
                u(8.0, 8.3),
                egui::Align2::CENTER_CENTER,
                "?",
                egui::FontId::proportional(r.height() * 0.7),
                fade(WHT),
            );
        }
        Ico::UpdateLib => {
            rectf(
                (2.0, 3.0),
                (14.0, 13.0),
                Color32::from_rgb(236, 236, 236),
                GRY,
            );
            line((5.0, 8.0), (11.0, 8.0), 1.6, GRN);
            poly(&[(9.0, 5.5), (12.5, 8.0), (9.0, 10.5)], GRN, GRN);
        }
        Ico::Net => {
            p.add(Shape::line(
                vec![u(1.0, 4.0), u(9.0, 4.0), u(9.0, 13.0)],
                st(1.6, GRN),
            ));
            line((9.0, 8.0), (15.0, 8.0), 1.6, GRN);
            p.circle_filled(u(9.0, 8.0), r.width() * 0.1, fade(GRN));
        }
    }
}

/// Flat toolbar button showing an icon; returns true when clicked.
pub fn button(ui: &mut egui::Ui, ico: Ico, tip: &str, enabled: bool, selected: bool) -> bool {
    let size = egui::vec2(24.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let p = ui.painter();
    if selected {
        p.rect_filled(rect.shrink(1.0), 2.0, Color32::from_rgb(204, 228, 247));
        p.rect_stroke(
            rect.shrink(1.0),
            2.0,
            Stroke::new(1.0, Color32::from_rgb(120, 170, 220)),
            StrokeKind::Inside,
        );
    } else if enabled && resp.hovered() {
        p.rect_filled(rect.shrink(1.0), 2.0, Color32::from_rgb(229, 241, 251));
        p.rect_stroke(
            rect.shrink(1.0),
            2.0,
            Stroke::new(1.0, Color32::from_rgb(160, 200, 236)),
            StrokeKind::Inside,
        );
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
        p.circle_filled(
            pos2(rect.center().x, rect.min.y + 5.0 + i as f32 * 3.5),
            0.9,
            Color32::from_rgb(150, 150, 150),
        );
    }
}

pub fn sep(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 24.0), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(rect.center().x, rect.min.y + 4.0),
            pos2(rect.center().x, rect.max.y - 4.0),
        ],
        Stroke::new(1.0, Color32::from_rgb(200, 200, 200)),
    );
}
