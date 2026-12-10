//! Ohmline – independent electrical schematic design tool.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod devprops;
mod dialog;
mod dialogs;
mod dxf;
mod editor;
mod engine;
mod framedit;
mod geom;
mod icons;
mod input;
mod listpages;
mod macros;
mod menus;
mod model;
mod options_ui;
mod panels;
mod pdfpost;
mod plc_ui;
mod render;
mod reports;
mod revision;
mod revision_ui;
mod seed;
mod trees;
#[cfg(target_arch = "wasm32")]
mod web;

use eframe::egui;

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let try_load = |names: &[&str]| -> Option<Vec<u8>> {
        names
            .iter()
            .find_map(|n| std::fs::read(format!("{windir}\\Fonts\\{n}")).ok())
    };
    if let Some(data) = try_load(&["tahoma.ttf", "segoeui.ttf", "arial.ttf"]) {
        fonts.font_data.insert(
            "ui_sys".into(),
            std::sync::Arc::new(egui::FontData::from_owned(data)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "ui_sys".into());
    }
    // bold face for tree roots (the project name is bold in the original's trees)
    if let Some(data) = try_load(&["tahomabd.ttf", "segoeuib.ttf", "arialbd.ttf"]) {
        fonts.font_data.insert(
            "ui_bold".into(),
            std::sync::Arc::new(egui::FontData::from_owned(data)),
        );
        let mut fam = vec!["ui_bold".to_string()];
        fam.extend(
            fonts
                .families
                .get(&egui::FontFamily::Proportional)
                .cloned()
                .unwrap_or_default(),
        );
        fonts
            .families
            .insert(egui::FontFamily::Name("bold".into()), fam);
    }
    let prop = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts
        .families
        .entry(egui::FontFamily::Name("bold".into()))
        .or_insert(prop);
    if let Some(data) = try_load(&["consola.ttf", "cour.ttf"]) {
        fonts.font_data.insert(
            "mono_sys".into(),
            std::sync::Arc::new(egui::FontData::from_owned(data)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "mono_sys".into());
    }
    ctx.set_fonts(fonts);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let shot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(std::path::PathBuf::from);
    let open = args
        .iter()
        .skip(1)
        .find(|a| a.ends_with(".ohm"))
        .map(std::path::PathBuf::from);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Ohmline")
        .with_inner_size([1880.0, 1000.0])
        .with_min_inner_size([900.0, 560.0]);
    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    if shot.is_some() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    let _ = &mut options;
    eframe::run_native(
        "Ohmline",
        options,
        Box::new(move |cc| {
            load_fonts(&cc.egui_ctx);
            Ok(Box::new(app::App::new(&cc.egui_ctx, shot, open)))
        }),
    )
}

/// Web build: run in the `<canvas id="ohmline_canvas">` of `web/index.html`.
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("ohmline_canvas"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("canvas #ohmline_canvas missing");
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| {
                    load_fonts(&cc.egui_ctx);
                    web::start(&cc.egui_ctx);
                    Ok(Box::new(app::App::new(&cc.egui_ctx, None, None)))
                }),
            )
            .await;
        if let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("loading"))
        {
            match started {
                Ok(()) => el.remove(),
                Err(e) => el.set_inner_html(&format!("Ohmline could not start: {e:?}")),
            }
        }
    });
}
