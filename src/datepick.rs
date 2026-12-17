//! Date entry: a text field with a calendar button beside it. The button opens a month to pick
//! a day from; the field can still be typed in. A picked date keeps the format the field already
//! has (`2026-12-17`, `17/12/2026`, `17.12.2026`), else takes the app's `yyyy-mm-dd`.

use eframe::egui;

/// Whether an attribute of this name holds a date (gets the date entry).
pub fn is_date_name(name: &str) -> bool {
    name.to_lowercase().contains("date")
}

/// How a date is written: year first (`2026-12-17`) or day first (`17/12/2026`), with its
/// separator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateFmt {
    Ymd(char),
    Dmy(char),
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

/// Day of the week, Monday = 0.
pub fn weekday(y: i32, m: u32, d: u32) -> u32 {
    // days since 1970-01-01 (a Thursday), civil calendar
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m as i32 + 2) / 5 + d as i32 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era as i64 * 146097 + doe as i64 - 719468;
    ((days + 3).rem_euclid(7)) as u32
}

/// A date read from text in one of the formats above; None if it is not a real date.
pub fn parse_date(s: &str) -> Option<(i32, u32, u32, DateFmt)> {
    let s = s.trim();
    let sep = s.chars().find(|c| matches!(c, '-' | '/' | '.'))?;
    let parts: Vec<&str> = s.split(sep).collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let (y, m, d, fmt) = if parts[0].len() == 4 {
        (parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2].parse().ok()?, DateFmt::Ymd(sep))
    } else if parts[2].len() == 4 {
        (parts[2].parse().ok()?, parts[1].parse().ok()?, parts[0].parse().ok()?, DateFmt::Dmy(sep))
    } else {
        return None;
    };
    ((1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m)).then_some((y, m, d, fmt))
}

pub fn format_date(y: i32, m: u32, d: u32, fmt: DateFmt) -> String {
    match fmt {
        DateFmt::Ymd(s) => format!("{y:04}{s}{m:02}{s}{d:02}"),
        DateFmt::Dmy(s) => format!("{d:02}{s}{m:02}{s}{y:04}"),
    }
}

fn today_ymd() -> (i32, u32, u32) {
    parse_date(&crate::model::today()).map(|(y, m, d, _)| (y, m, d)).unwrap_or((2026, 1, 1))
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// The text field and its calendar button. True when the date changed (typed or picked).
pub fn date_edit(ui: &mut egui::Ui, v: &mut String, width: f32, hint: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let r = ui.add(egui::TextEdit::singleline(v).desired_width(width).hint_text(hint));
        changed |= r.changed();
        let h = ui.spacing().interact_size.y;
        let btn = ui.add(egui::Button::new("").min_size(egui::vec2(h, h))).on_hover_text("Pick a date");
        calendar_icon(ui, btn.rect, ui.visuals().widgets.style(&btn).fg_stroke.color);
        let key = btn.id.with("month");
        if btn.clicked() {
            // open at the field's month, else this month
            let (y, m, _) = parse_date(v).map(|(y, m, d, _)| (y, m, d)).unwrap_or_else(today_ymd);
            ui.ctx().data_mut(|d| d.insert_temp(key, (y, m)));
        }
        let frame = egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(10));
        egui::Popup::from_toggle_button_response(&btn).frame(frame).gap(4.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            if let Some(picked) = month_ui(ui, key, v) {
                *v = picked;
                changed = true;
                egui::Popup::close_all(ui.ctx());
            }
        });
    });
    changed
}

fn calendar_icon(ui: &egui::Ui, r: egui::Rect, c: egui::Color32) {
    let p = ui.painter();
    let b = egui::Rect::from_center_size(r.center(), egui::vec2(r.width() * 0.55, r.height() * 0.5));
    let s = egui::Stroke::new(1.0, c);
    p.rect_stroke(b, 1.0, s, egui::StrokeKind::Inside);
    p.rect_filled(egui::Rect::from_min_max(b.min, egui::pos2(b.max.x, b.min.y + b.height() * 0.28)), 1.0, c);
    for i in 0..3 {
        for j in 0..2 {
            let q = egui::pos2(b.min.x + b.width() * (0.25 + 0.25 * i as f32), b.min.y + b.height() * (0.52 + 0.27 * j as f32));
            p.circle_filled(q, 0.9, c);
        }
    }
}

/// Size of a day cell and the gap between cells.
const CELL: egui::Vec2 = egui::vec2(32.0, 28.0);
const GAP: f32 = 4.0;

/// One month, Monday first; returns the date picked, written in the field's format.
fn month_ui(ui: &mut egui::Ui, key: egui::Id, v: &str) -> Option<String> {
    let width = 7.0 * CELL.x + 6.0 * GAP;
    ui.set_width(width);
    ui.spacing_mut().button_padding = egui::vec2(4.0, 4.0);
    let (ty, tm, td) = today_ymd();
    let cur = parse_date(v);
    let fmt = cur.map(|c| c.3).unwrap_or(DateFmt::Ymd('-'));
    let (mut y, mut m) = ui.ctx().data(|d| d.get_temp::<(i32, u32)>(key)).unwrap_or((ty, tm));
    let mut out = None;
    // month heading between the arrows
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let nav = egui::vec2(CELL.x, CELL.y);
        if ui.add_sized(nav, egui::Button::new(egui::RichText::new("◀").size(11.0))).on_hover_text("Previous month").clicked() {
            (y, m) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
        }
        ui.add_sized([width - 2.0 * nav.x, nav.y], egui::Label::new(egui::RichText::new(format!("{} {y}", MONTHS[m as usize - 1])).size(14.0).strong()));
        if ui.add_sized(nav, egui::Button::new(egui::RichText::new("▶").size(11.0))).on_hover_text("Next month").clicked() {
            (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        }
    });
    ui.add_space(4.0);
    egui::Grid::new(key.with("grid")).spacing([GAP, GAP]).min_col_width(CELL.x).show(ui, |ui| {
        for w in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
            ui.add_sized([CELL.x, 18.0], egui::Label::new(egui::RichText::new(w).small().weak()));
        }
        ui.end_row();
        let first = weekday(y, m, 1);
        for _ in 0..first {
            ui.label("");
        }
        for d in 1..=days_in_month(y, m) {
            let on = cur.map(|c| (c.0, c.1, c.2) == (y, m, d)).unwrap_or(false);
            let mut text = egui::RichText::new(d.to_string()).size(13.0);
            if (y, m, d) == (ty, tm, td) {
                text = text.strong().underline();
            }
            if ui.add_sized(CELL, egui::Button::selectable(on, text)).clicked() {
                out = Some(format_date(y, m, d, fmt));
            }
            if (first + d) % 7 == 0 {
                ui.end_row();
            }
        }
    });
    ui.add_space(6.0);
    if ui.add_sized([width, 24.0], egui::Button::new("Today")).clicked() {
        out = Some(format_date(ty, tm, td, fmt));
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, (y, m)));
    out
}
