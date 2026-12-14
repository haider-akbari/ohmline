//! UI themes (2-tone Light/Dark CAD palettes) and independent sheet paper modes.
//! Persisted per user via `crate::prefs` on both desktop and web (wasm).

use crate::render::Rgb;
use eframe::egui::{self, Color32, CornerRadius, FontId, Stroke, Vec2};
use serde::{Deserialize, Serialize};

/// 2-tone UI chrome themes; Light CAD (`WhiteRed`) is the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiTheme {
    /// Default Light CAD: crisp neutral white chrome + engineering red accent.
    #[default]
    WhiteRed,
    /// Light CAD: same neutral white chrome + soft light-green tint + dark green accent.
    WhiteGreen,
    /// Light CAD: warm technical stone-gray + dark ochre/yellow accent.
    StoneOchre,
    /// Dark CAD: Photoshop achromatic neutral gray + industrial dark yellow accent.
    GrayYellow,
    /// Dark CAD: deep graphite + signal red accent.
    GraphiteRed,
}

impl UiTheme {
    pub const ALL: [UiTheme; 5] = [
        UiTheme::WhiteRed,
        UiTheme::WhiteGreen,
        UiTheme::StoneOchre,
        UiTheme::GrayYellow,
        UiTheme::GraphiteRed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            UiTheme::WhiteRed => "White + Red",
            UiTheme::WhiteGreen => "White + Green",
            UiTheme::StoneOchre => "Stone + Ochre",
            UiTheme::GrayYellow => "Gray + Dark Yellow",
            UiTheme::GraphiteRed => "Graphite + Red",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, UiTheme::GrayYellow | UiTheme::GraphiteRed)
    }

    pub fn default_paper(self) -> PaperMode {
        if self.is_dark() { PaperMode::Dark } else { PaperMode::White }
    }

    /// Two swatch colors (surface, accent) for compact theme pickers.
    pub fn swatches(self) -> (Color32, Color32) {
        let p = self.palette();
        (p.bar, p.accent)
    }

    pub fn palette(self) -> Palette {
        match self {
            UiTheme::WhiteRed => Palette {
                is_dark: false,
                seam: Color32::from_rgb(212, 215, 220),
                bar: Color32::from_rgb(240, 241, 243),
                panel: Color32::from_rgb(247, 248, 250),
                sub: Color32::from_rgb(241, 242, 245),
                well: Color32::WHITE,
                elev: Color32::WHITE,
                hover: Color32::from_rgb(234, 236, 239),
                border: Color32::from_rgb(214, 218, 224),
                border_hi: Color32::from_rgb(184, 190, 200),
                stage: Color32::from_rgb(220, 223, 228),
                text: Color32::from_rgb(24, 26, 31),
                muted: Color32::from_rgb(92, 98, 110),
                accent: Color32::from_rgb(201, 42, 42),
                accent_hi: Color32::from_rgb(176, 30, 30),
                accent_fg: Color32::WHITE,
                accent_soft: Color32::from_rgba_unmultiplied(201, 42, 42, 28),
                sel: Color32::from_rgb(201, 42, 42),
                ok: Color32::from_rgb(21, 128, 61),
                ok_soft: Color32::from_rgba_unmultiplied(56, 193, 114, 46),
                warn: Color32::from_rgb(180, 83, 9),
                warn_soft: Color32::from_rgba_unmultiplied(235, 179, 67, 48),
                err: Color32::from_rgb(201, 42, 42),
                err_soft: Color32::from_rgba_unmultiplied(201, 42, 42, 34),
            },
            UiTheme::WhiteGreen => Palette {
                is_dark: false,
                seam: Color32::from_rgb(212, 215, 220),
                bar: Color32::from_rgb(240, 241, 243),
                panel: Color32::from_rgb(247, 248, 250),
                sub: Color32::from_rgb(241, 242, 245),
                well: Color32::WHITE,
                elev: Color32::WHITE,
                hover: Color32::from_rgb(234, 236, 239),
                border: Color32::from_rgb(214, 218, 224),
                border_hi: Color32::from_rgb(184, 190, 200),
                stage: Color32::from_rgb(220, 223, 228),
                text: Color32::from_rgb(24, 26, 31),
                muted: Color32::from_rgb(92, 98, 110),
                accent: Color32::from_rgb(21, 128, 61),
                accent_hi: Color32::from_rgb(20, 108, 53),
                accent_fg: Color32::WHITE,
                accent_soft: Color32::from_rgba_unmultiplied(56, 193, 114, 46),
                sel: Color32::from_rgb(21, 128, 61),
                ok: Color32::from_rgb(21, 128, 61),
                ok_soft: Color32::from_rgba_unmultiplied(56, 193, 114, 46),
                warn: Color32::from_rgb(180, 83, 9),
                warn_soft: Color32::from_rgba_unmultiplied(235, 179, 67, 48),
                err: Color32::from_rgb(201, 42, 42),
                err_soft: Color32::from_rgba_unmultiplied(201, 42, 42, 34),
            },
            UiTheme::StoneOchre => Palette {
                is_dark: false,
                seam: Color32::from_rgb(207, 204, 196),
                bar: Color32::from_rgb(232, 230, 224),
                panel: Color32::from_rgb(242, 241, 237),
                sub: Color32::from_rgb(235, 233, 228),
                well: Color32::from_rgb(252, 251, 249),
                elev: Color32::WHITE,
                hover: Color32::from_rgb(226, 224, 217),
                border: Color32::from_rgb(210, 207, 199),
                border_hi: Color32::from_rgb(181, 177, 166),
                stage: Color32::from_rgb(214, 211, 203),
                text: Color32::from_rgb(28, 27, 24),
                muted: Color32::from_rgb(93, 90, 82),
                accent: Color32::from_rgb(166, 113, 8),
                accent_hi: Color32::from_rgb(138, 92, 4),
                accent_fg: Color32::WHITE,
                accent_soft: Color32::from_rgba_unmultiplied(166, 113, 8, 34),
                sel: Color32::from_rgb(166, 113, 8),
                ok: Color32::from_rgb(22, 101, 52),
                ok_soft: Color32::from_rgba_unmultiplied(56, 193, 114, 42),
                warn: Color32::from_rgb(166, 113, 8),
                warn_soft: Color32::from_rgba_unmultiplied(235, 179, 67, 50),
                err: Color32::from_rgb(185, 28, 28),
                err_soft: Color32::from_rgba_unmultiplied(185, 28, 28, 34),
            },
            UiTheme::GrayYellow => Palette {
                is_dark: true,
                seam: Color32::from_rgb(26, 26, 26),
                bar: Color32::from_rgb(38, 38, 38),
                panel: Color32::from_rgb(47, 47, 47),
                sub: Color32::from_rgb(42, 42, 42),
                well: Color32::from_rgb(31, 31, 31),
                elev: Color32::from_rgb(57, 57, 57),
                hover: Color32::from_rgb(69, 69, 69),
                border: Color32::from_rgb(64, 64, 64),
                border_hi: Color32::from_rgb(85, 85, 85),
                stage: Color32::from_rgb(34, 34, 34),
                text: Color32::from_rgb(234, 234, 234),
                muted: Color32::from_rgb(161, 161, 161),
                accent: Color32::from_rgb(201, 146, 20),
                accent_hi: Color32::from_rgb(229, 178, 50),
                accent_fg: Color32::from_rgb(24, 21, 12),
                accent_soft: Color32::from_rgba_unmultiplied(201, 146, 20, 52),
                sel: Color32::from_rgb(229, 178, 50),
                ok: Color32::from_rgb(56, 193, 114),
                ok_soft: Color32::from_rgba_unmultiplied(56, 193, 114, 46),
                warn: Color32::from_rgb(229, 178, 50),
                warn_soft: Color32::from_rgba_unmultiplied(229, 178, 50, 48),
                err: Color32::from_rgb(239, 87, 83),
                err_soft: Color32::from_rgba_unmultiplied(239, 87, 83, 46),
            },
            UiTheme::GraphiteRed => Palette {
                is_dark: true,
                seam: Color32::from_rgb(17, 17, 19),
                bar: Color32::from_rgb(26, 27, 30),
                panel: Color32::from_rgb(34, 35, 39),
                sub: Color32::from_rgb(29, 30, 34),
                well: Color32::from_rgb(21, 22, 25),
                elev: Color32::from_rgb(44, 46, 51),
                hover: Color32::from_rgb(56, 58, 65),
                border: Color32::from_rgb(50, 52, 59),
                border_hi: Color32::from_rgb(72, 75, 84),
                stage: Color32::from_rgb(20, 21, 24),
                text: Color32::from_rgb(236, 236, 239),
                muted: Color32::from_rgb(151, 154, 164),
                accent: Color32::from_rgb(217, 56, 56),
                accent_hi: Color32::from_rgb(240, 90, 90),
                accent_fg: Color32::WHITE,
                accent_soft: Color32::from_rgba_unmultiplied(217, 56, 56, 56),
                sel: Color32::from_rgb(240, 90, 90),
                ok: Color32::from_rgb(52, 211, 153),
                ok_soft: Color32::from_rgba_unmultiplied(52, 211, 153, 44),
                warn: Color32::from_rgb(235, 179, 67),
                warn_soft: Color32::from_rgba_unmultiplied(235, 179, 67, 46),
                err: Color32::from_rgb(240, 90, 90),
                err_soft: Color32::from_rgba_unmultiplied(240, 90, 90, 46),
            },
        }
    }
}

/// Independent schematic sheet paper surface mode (screen-only; PDF export stays print-white).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PaperMode {
    #[default]
    White,
    Warm,
    Dark,
}

impl PaperMode {
    pub const ALL: [PaperMode; 3] = [PaperMode::White, PaperMode::Warm, PaperMode::Dark];

    pub fn label(self) -> &'static str {
        match self {
            PaperMode::White => "White",
            PaperMode::Warm => "Warm",
            PaperMode::Dark => "Dark",
        }
    }

    pub fn bg(self) -> Color32 {
        match self {
            PaperMode::White => Color32::WHITE,
            PaperMode::Warm => Color32::from_rgb(250, 248, 242),
            PaperMode::Dark => Color32::from_rgb(27, 28, 30),
        }
    }

    pub fn grid(self) -> Color32 {
        match self {
            PaperMode::White => Color32::from_rgb(180, 186, 194),
            PaperMode::Warm => Color32::from_rgb(190, 186, 178),
            PaperMode::Dark => Color32::from_rgb(68, 72, 78),
        }
    }

    pub fn edge(self) -> Color32 {
        match self {
            PaperMode::White => Color32::from_rgb(110, 118, 128),
            PaperMode::Warm => Color32::from_rgb(125, 118, 108),
            PaperMode::Dark => Color32::from_rgb(76, 80, 88),
        }
    }

    pub fn shadow(self, is_dark_ui: bool) -> Color32 {
        if is_dark_ui {
            Color32::from_rgba_unmultiplied(0, 0, 0, 95)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 38)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub is_dark: bool,
    pub seam: Color32,
    pub bar: Color32,
    pub panel: Color32,
    pub sub: Color32,
    pub well: Color32,
    pub elev: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub border_hi: Color32,
    pub stage: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hi: Color32,
    pub accent_fg: Color32,
    pub accent_soft: Color32,
    pub sel: Color32,
    pub ok: Color32,
    pub ok_soft: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub err: Color32,
    pub err_soft: Color32,
}

std::thread_local! {
    static ACTIVE_PAPER: std::cell::Cell<PaperMode> = const { std::cell::Cell::new(PaperMode::White) };
}

pub fn active_paper() -> PaperMode {
    ACTIVE_PAPER.with(|c| c.get())
}

pub fn with_paper<R>(paper: PaperMode, f: impl FnOnce() -> R) -> R {
    ACTIVE_PAPER.with(|c| {
        let prev = c.replace(paper);
        let out = f();
        c.set(prev);
        out
    })
}

/// Map a drawing RGB color for screen display under the active `PaperMode`.
/// PDF export uses `PdfPen` directly and is unaffected.
pub fn map_paper_rgb(c: Rgb, paper: PaperMode) -> Color32 {
    if paper != PaperMode::Dark {
        return Color32::from_rgb(c[0], c[1], c[2]);
    }
    let [r, g, b] = c;
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    let sat = max_c - min_c;
    // Near-achromatic ink/fills: invert luminance cleanly onto dark paper.
    if sat < 24 {
        if max_c < 70 {
            return Color32::from_rgb(232, 234, 237);
        }
        if min_c > 235 {
            return Color32::from_rgb(27, 28, 30);
        }
        let inv = 255u8.saturating_sub(max_c).clamp(55, 220);
        return Color32::from_rgb(inv, inv, inv);
    }
    // Colored wires/annotations: lift dark colors so they stay crisp on #1b1c1e without washing out.
    let luma = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
    if luma < 0.45 {
        let lift = ((0.55 - luma) * 185.0) as u8;
        Color32::from_rgb(r.saturating_add(lift), g.saturating_add(lift), b.saturating_add(lift))
    } else {
        Color32::from_rgb(r, g, b)
    }
}

/// Apply the chosen 2-tone CAD theme to `egui::Context`.
pub fn apply_visuals(ctx: &egui::Context, theme: UiTheme) {
    let p = theme.palette();
    ctx.set_visuals(if p.is_dark { egui::Visuals::dark() } else { egui::Visuals::light() });
    ctx.all_styles_mut(|s| {
        s.interaction.selectable_labels = false;
        s.spacing.item_spacing = Vec2::new(6.0, 4.0);
        s.spacing.button_padding = Vec2::new(7.0, 2.5);
        s.spacing.interact_size.y = 20.0;
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(12.5));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(12.5));
        s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(10.5));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(12.5));
        s.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(15.0));

        s.visuals.panel_fill = p.panel;
        s.visuals.window_fill = p.panel;
        s.visuals.extreme_bg_color = p.well;
        s.visuals.text_edit_bg_color = Some(p.well);
        s.visuals.faint_bg_color = p.sub;
        s.visuals.striped = true;
        s.visuals.override_text_color = Some(p.text);

        let r = CornerRadius::same(4);
        let w = &mut s.visuals.widgets;
        w.noninteractive.bg_fill = p.panel;
        w.noninteractive.weak_bg_fill = p.sub;
        w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
        w.noninteractive.corner_radius = r;

        w.inactive.weak_bg_fill = p.elev;
        w.inactive.bg_fill = p.elev;
        w.inactive.bg_stroke = Stroke::new(1.0, p.border);
        w.inactive.fg_stroke = Stroke::new(1.0, p.text);
        w.inactive.corner_radius = r;
        w.inactive.expansion = 0.0;

        w.hovered.weak_bg_fill = p.hover;
        w.hovered.bg_fill = p.hover;
        w.hovered.bg_stroke = Stroke::new(1.0, p.accent);
        w.hovered.fg_stroke = Stroke::new(1.0, p.text);
        w.hovered.corner_radius = r;
        w.hovered.expansion = 0.0;

        w.active.weak_bg_fill = p.accent_soft;
        w.active.bg_fill = p.accent_soft;
        w.active.bg_stroke = Stroke::new(1.0, p.accent);
        w.active.fg_stroke = Stroke::new(1.0, p.text);
        w.active.corner_radius = r;
        w.active.expansion = 0.0;

        w.open.weak_bg_fill = p.hover;
        w.open.bg_fill = p.hover;
        w.open.bg_stroke = Stroke::new(1.0, p.accent);
        w.open.fg_stroke = Stroke::new(1.0, p.text);
        w.open.corner_radius = r;
        w.open.expansion = 0.0;

        s.visuals.selection.bg_fill = p.accent_soft;
        s.visuals.selection.stroke = Stroke::new(1.0, p.accent);
        s.visuals.window_corner_radius = CornerRadius::same(8);
        s.visuals.window_stroke = Stroke::new(1.0, p.border_hi);
        s.visuals.menu_corner_radius = CornerRadius::same(5);
        s.visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 4],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(if p.is_dark { 110 } else { 42 }),
        };
        s.visuals.window_shadow = egui::epaint::Shadow {
            offset: [0, 8],
            blur: 22,
            spread: 0,
            color: Color32::from_black_alpha(if p.is_dark { 140 } else { 58 }),
        };
    });
}
