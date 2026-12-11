//! Fonts of the interface and the drawing. Arial is the interface font and the default
//! drawing font. On Windows the installed Arial, Times New Roman, Courier New and Calibri are
//! used; everywhere else (and in the browser) the bundled metric-compatible open fonts: Ohmline
//! Sans / Serif / Mono (renamed subsets of Liberation 2.1.5) and Carlito, all under the SIL Open
//! Font License (`src/fonts/OFL.txt`). The PDF names the matching standard fonts (Helvetica,
//! Times, Courier), whose widths are those of Arial, Times New Roman and Courier New.

use crate::model::TextFont;
use eframe::egui::{FontData, FontDefinitions, FontFamily};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

static READY: AtomicBool = AtomicBool::new(false);

/// Have the drawing fonts been installed (false in headless tests)?
pub fn ready() -> bool {
    READY.load(Ordering::Relaxed)
}

/// (bundled file, Windows font files tried first) per font and style (regular, bold, italic, bold italic).
fn faces(f: TextFont) -> [(&'static [u8], &'static [&'static str]); 4] {
    match f {
        TextFont::Sans => [
            (include_bytes!("fonts/OhmlineSans-Regular.ttf"), &["arial.ttf"]),
            (include_bytes!("fonts/OhmlineSans-Bold.ttf"), &["arialbd.ttf"]),
            (include_bytes!("fonts/OhmlineSans-Italic.ttf"), &["ariali.ttf"]),
            (include_bytes!("fonts/OhmlineSans-BoldItalic.ttf"), &["arialbi.ttf"]),
        ],
        TextFont::Serif => [
            (include_bytes!("fonts/OhmlineSerif-Regular.ttf"), &["times.ttf"]),
            (include_bytes!("fonts/OhmlineSerif-Bold.ttf"), &["timesbd.ttf"]),
            (include_bytes!("fonts/OhmlineSerif-Italic.ttf"), &["timesi.ttf"]),
            (include_bytes!("fonts/OhmlineSerif-BoldItalic.ttf"), &["timesbi.ttf"]),
        ],
        TextFont::Mono => [
            (include_bytes!("fonts/OhmlineMono-Regular.ttf"), &["cour.ttf"]),
            (include_bytes!("fonts/OhmlineMono-Bold.ttf"), &["courbd.ttf"]),
            (include_bytes!("fonts/OhmlineMono-Italic.ttf"), &["couri.ttf"]),
            (include_bytes!("fonts/OhmlineMono-BoldItalic.ttf"), &["courbi.ttf"]),
        ],
        TextFont::Calibri => [
            (include_bytes!("fonts/Carlito-Regular.ttf"), &["calibri.ttf"]),
            (include_bytes!("fonts/Carlito-Bold.ttf"), &["calibrib.ttf"]),
            (include_bytes!("fonts/Carlito-Italic.ttf"), &["calibrii.ttf"]),
            (include_bytes!("fonts/Carlito-BoldItalic.ttf"), &["calibriz.ttf"]),
        ],
    }
}

fn style_index(bold: bool, italic: bool) -> usize {
    match (bold, italic) {
        (false, false) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    }
}

fn family_name(f: TextFont, i: usize) -> String {
    format!("draw:{f:?}:{i}")
}

/// The egui family of a drawing font; plain egui families until the fonts are installed.
pub fn family(f: TextFont, bold: bool, italic: bool) -> FontFamily {
    if ready() {
        FontFamily::Name(family_name(f, style_index(bold, italic)).into())
    } else if f == TextFont::Mono {
        FontFamily::Monospace
    } else {
        FontFamily::Proportional
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn system_font(names: &[&str]) -> Option<Vec<u8>> {
    if !cfg!(windows) {
        return None;
    }
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    names.iter().find_map(|n| std::fs::read(format!("{windir}\\Fonts\\{n}")).ok())
}

#[cfg(target_arch = "wasm32")]
fn system_font(_: &[&str]) -> Option<Vec<u8>> {
    None
}

/// Arial for the interface (proportional and the "bold" family) and every drawing font.
pub fn install(fonts: &mut FontDefinitions) {
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for f in TextFont::ALL {
        for (i, (bundled, win)) in faces(f).into_iter().enumerate() {
            let key = family_name(f, i);
            let data = match system_font(win) {
                Some(d) => FontData::from_owned(d),
                None => FontData::from_static(bundled),
            };
            fonts.font_data.insert(key.clone(), Arc::new(data));
            // the egui default fonts stay behind for symbols and scripts the face lacks
            let mut fam = vec![key.clone()];
            fam.extend(fallback.iter().cloned());
            fonts.families.insert(FontFamily::Name(key.into()), fam);
        }
    }
    let mut prop = vec![family_name(TextFont::Sans, 0)];
    prop.extend(fallback.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, prop);
    let mut bold = vec![family_name(TextFont::Sans, 1)];
    bold.extend(fallback.iter().cloned());
    fonts.families.insert(FontFamily::Name("bold".into()), bold);
    READY.store(true, Ordering::Relaxed);
}
