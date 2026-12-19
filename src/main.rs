//! Ohmline – independent electrical schematic design tool.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autosave;
mod compedit;
mod devprops;
mod dialog;
mod dialogs;
mod datepick;
mod dxf;
mod drawexport;
mod dxfwiz;
mod editor;
mod framedit;
mod panels;
mod engine;
mod geom;
mod icons;
mod input;
mod menus;
mod model;
mod pdfpost;
mod render;
mod reports;
mod listpages;
mod macros;
mod options_ui;
mod cables_ui;
mod fonts;
mod keymap;
mod shape_bar;
mod shapes;
mod stdsheets;
mod frames_daci;
mod panel_ui;
mod plc_ui;
mod prefs;
mod wiring;
mod revision;
mod revision_ui;
mod seed;
mod treecfg;
mod textedit;
mod e3s;
#[allow(dead_code)] // E³ export scaffold remains internal until its file contract is verified.
mod e3s_export;
mod theme;
mod trees;
#[cfg(target_arch = "wasm32")]
mod web;

use eframe::egui;

/// When Ohmline fails: note it where the user can find it and say how the work comes back
/// (the recovery copy, kept every few seconds while there are unsaved changes).
fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = format!("Ohmline {} stopped: {info}", app::version());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = autosave::dir() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("crash.log"), format!("{text}\n{}\n", std::backtrace::Backtrace::force_capture()));
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(w) = web_sys::window() {
            web_sys::console::error_1(&text.clone().into());
            let _ = w.alert_with_message(&format!("{text}\n\nReload the page: Ohmline offers the recovery copy of your unsaved work."));
        }
        prev(info);
    }));
}

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // Arial for the whole interface and the drawing (installed Arial on Windows, else the bundled one)
    fonts::install(&mut fonts);
    ctx.set_fonts(fonts);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    install_panic_hook();
    let args: Vec<String> = std::env::args().collect();
    let shot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from);
    // L11: any letter case, and never the value of an option (`--screenshot out.ohm`)
    let open = args
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(i, _)| args[i - 1] != "--screenshot" && args[i - 1] != "--sheet")
        .map(|(_, a)| a)
        .find(|a| a.to_ascii_lowercase().ends_with(".ohm"))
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
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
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
    install_panic_hook();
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
        if let Some(el) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("loading")) {
            match started {
                Ok(()) => el.remove(),
                Err(e) => el.set_inner_html(&format!("Ohmline could not start: {e:?}")),
            }
        }
    });
}
