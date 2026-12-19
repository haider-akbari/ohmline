//! Web build (WebAssembly) file access. Browsers answer file pickers asynchronously, so every
//! request here starts a task and returns at once; its result lands in a queue that
//! `App::poll_web` drains at the start of each frame. The JS side is `web/fsa.js`.

use eframe::egui;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[wasm_bindgen(module = "/web/fsa.js")]
extern "C" {
    fn ohm_supported() -> bool;
    #[wasm_bindgen(catch)]
    async fn ohm_lib_restore() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_lib_reconnect() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_lib_pick() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_lib_save(text: String, as_new: bool) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_lib_forget() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_proj_open() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_proj_save(text: String, as_new: bool, suggested: String) -> Result<JsValue, JsValue>;
    fn ohm_proj_forget();
    fn ohm_proj_accept(ok: bool);
    #[wasm_bindgen(catch)]
    async fn ohm_lib_accept(ok: bool) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_pick_png() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_pick_dxf() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_pick_e3s() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_pick_frames() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_write_folder(files: String) -> Result<JsValue, JsValue>;
    fn ohm_download(name: &str, mime: &str, bytes: &[u8], show: bool) -> bool;
    fn ohm_fullscreen_toggle() -> bool;
    fn ohm_print_pdf(bytes: &[u8]);
    fn ohm_set_state(title: &str, dirty: bool);
    fn ohm_today_ms() -> f64;
    #[wasm_bindgen(catch)]
    async fn ohm_autosave_get() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_autosave_put(json: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_autosave_clear() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn ohm_autosave_discard(key: String) -> Result<JsValue, JsValue>;
}

/// Where a picked PNG/JPEG goes.
pub enum PngTarget {
    Sheet,
    ComponentPicture,
    /// U14: a frame logo ("Company" / "Client")
    Logo(String),
    /// Plot Frame Editor: an embedded raster image placed directly on the plot frame.
    FrameImage,
}

/// Results of finished requests, applied by `App::poll_web`.
pub enum Incoming {
    /// A frames file picked for Import Frames.
    Frames { name: String, text: String },
    /// The linked library file was read.
    LibLoaded { name: String, text: String },
    /// A library is remembered but the browser wants a click to allow access again.
    LibNeedsReconnect { name: String },
    /// No library is linked yet (first visit).
    LibNone,
    LibSaved { name: String },
    /// W2: a library save was cancelled or failed.
    LibSaveAborted,
    ProjectOpened { name: String, text: String },
    /// The project at revision `rev` was written to `name`.
    ProjectSaved { name: String, rev: u64 },
    /// A project save was cancelled or failed.
    ProjectSaveAborted,
    Png { target: PngTarget, name: String, bytes: Vec<u8> },
    FrameDxf { name: String, text: String },
    /// A DXF drawing to place on the current sheet (G47).
    SheetDxf { name: String, text: String },
    /// An E³ project file to import as a new project (G36).
    E3s { name: String, bytes: Vec<u8> },
    /// The recovery copy left by the last visit (JSON), if any — answered once on start.
    Autosave(Option<String>),
    Info(String),
    Error(String),
}

thread_local! {
    static QUEUE: RefCell<Vec<Incoming>> = const { RefCell::new(Vec::new()) };
    static CTX: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
}

fn push(m: Incoming) {
    QUEUE.with(|q| q.borrow_mut().push(m));
    CTX.with(|c| {
        if let Some(c) = c.borrow().as_ref() {
            c.request_repaint();
        }
    });
}

pub fn drain() -> Vec<Incoming> {
    QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

fn get_str(v: &JsValue, key: &str) -> String {
    js_sys::Reflect::get(v, &key.into()).ok().and_then(|s| s.as_string()).unwrap_or_default()
}

fn err_text(e: JsValue) -> String {
    e.as_string()
        .or_else(|| js_sys::Reflect::get(&e, &"message".into()).ok().and_then(|m| m.as_string()))
        .unwrap_or_else(|| format!("{e:?}"))
}

/// Runs `fut`; a JS error becomes an `Error` message, `null` (cancelled) is passed on.
fn run<F>(what: &'static str, fut: F, done: impl FnOnce(Option<JsValue>) + 'static)
where
    F: std::future::Future<Output = Result<JsValue, JsValue>> + 'static,
{
    spawn_local(async move {
        match fut.await {
            Ok(v) if v.is_null() || v.is_undefined() => done(None),
            Ok(v) => done(Some(v)),
            Err(e) => {
                push(Incoming::Error(format!("{what}: {}", err_text(e))));
                done(None);
            }
        }
    });
}

/// Called once at start-up: remember the context and re-link the library on load.
pub fn start(ctx: &egui::Context) {
    CTX.with(|c| *c.borrow_mut() = Some(ctx.clone()));
    run("Reading the recovery copy", ohm_autosave_get(), |v| push(Incoming::Autosave(v.and_then(|v| v.as_string()))));
    if !ohm_supported() {
        push(Incoming::Error(
            "This browser has no File System Access API: files are opened by upload and saved as downloads; use Chrome or Edge to save in place and keep the component database linked".into(),
        ));
        return;
    }
    run("Linking the component database", ohm_lib_restore(), |v| {
        let Some(v) = v else { return };
        match get_str(&v, "state").as_str() {
            "ok" => push(Incoming::LibLoaded { name: get_str(&v, "name"), text: get_str(&v, "text") }),
            "prompt" => push(Incoming::LibNeedsReconnect { name: get_str(&v, "name") }),
            _ => push(Incoming::LibNone),
        }
    });
}

fn lib_loaded(v: Option<JsValue>) {
    if let Some(v) = v {
        push(Incoming::LibLoaded { name: get_str(&v, "name"), text: get_str(&v, "text") });
    }
}

pub fn lib_reconnect() {
    run("Reconnecting the component database", ohm_lib_reconnect(), lib_loaded);
}

pub fn lib_pick() {
    run("Opening the component database", ohm_lib_pick(), lib_loaded);
}

pub fn lib_save(text: String, as_new: bool) {
    run("Saving the component database", ohm_lib_save(text, as_new), |v| {
        match v.and_then(|v| v.as_string()) {
            Some(name) => push(Incoming::LibSaved { name }),
            None => push(Incoming::LibSaveAborted),
        }
    });
}

pub fn autosave_put(json: String) {
    run("Keeping a recovery copy", ohm_autosave_put(json), |_| {});
}

pub fn autosave_clear() {
    run("Removing the recovery copy", ohm_autosave_clear(), |_| {});
}

/// Remove a recovery copy read at start-up (`key`: its storage key).
pub fn autosave_discard(key: String) {
    run("Removing the recovery copy", ohm_autosave_discard(key), |_| {});
}

/// W1: link the library just picked only if it was read successfully.
pub fn lib_accept(ok: bool) {
    run("Linking the component database", ohm_lib_accept(ok), |_| {});
}

/// W1: make the project just opened the save target only if it was read successfully.
pub fn project_accept(ok: bool) {
    ohm_proj_accept(ok);
}

pub fn lib_forget() {
    run("Unlinking the component database", ohm_lib_forget(), |_| {});
}

pub fn project_open() {
    run("Opening the project", ohm_proj_open(), |v| {
        if let Some(v) = v {
            push(Incoming::ProjectOpened { name: get_str(&v, "name"), text: get_str(&v, "text") });
        }
    });
}

/// Prefix of a "saved" name that was only handed to the browser as a download.
pub const DOWNLOADED: &str = "download:";

pub fn project_save(text: String, as_new: bool, suggested: String, rev: u64) {
    run("Saving the project", ohm_proj_save(text, as_new, suggested), move |v| match v.and_then(|v| v.as_string()) {
        Some(name) => push(Incoming::ProjectSaved { name, rev }),
        None => push(Incoming::ProjectSaveAborted),
    });
}

/// The next save asks for a file name (New / Close).
pub fn project_forget() {
    ohm_proj_forget();
}

pub fn pick_png(target: PngTarget) {
    run("Loading the image", ohm_pick_png(), move |v| {
        let Some(v) = v else { return };
        let bytes = js_sys::Reflect::get(&v, &"bytes".into())
            .ok()
            .map(|b| js_sys::Uint8Array::new(&b).to_vec())
            .unwrap_or_default();
        push(Incoming::Png { target, name: get_str(&v, "name"), bytes });
    });
}

pub fn pick_dxf() {
    run("Loading the DXF drawing", ohm_pick_dxf(), move |v| {
        let Some(v) = v else { return };
        push(Incoming::FrameDxf { name: get_str(&v, "name"), text: get_str(&v, "text") });
    });
}

/// Print PDF bytes through the browser print dialog (G47).
pub fn print_pdf(bytes: &[u8]) {
    ohm_print_pdf(bytes);
}

pub fn pick_frames() {
    run("Loading the frames", ohm_pick_frames(), move |v| {
        let Some(v) = v else { return };
        push(Incoming::Frames { name: get_str(&v, "name"), text: get_str(&v, "text") });
    });
}

pub fn pick_e3s() {
    run("Importing the E3 project", ohm_pick_e3s(), move |v| {
        let Some(v) = v else { return };
        let bytes = js_sys::Reflect::get(&v, &"bytes".into()).ok().map(|b| js_sys::Uint8Array::new(&b).to_vec()).unwrap_or_default();
        push(Incoming::E3s { name: get_str(&v, "name"), bytes });
    });
}

pub fn pick_sheet_dxf() {
    run("Loading the DXF drawing", ohm_pick_dxf(), move |v| {
        let Some(v) = v else { return };
        push(Incoming::SheetDxf { name: get_str(&v, "name"), text: get_str(&v, "text") });
    });
}

/// Write `(file name, text)` pairs into a folder the user picks.
pub fn write_folder(files: Vec<(String, String)>) {
    write_folder_as(files, "reports written as CSV");
}

/// Several text files into one folder the user picks (downloads where the browser has no
/// folder access); `what` names them in the message ("sheets written as DXF").
pub fn write_folder_as(files: Vec<(String, String)>, what: &'static str) {
    let json = serde_json::to_string(&files).unwrap_or_else(|_| "[]".into());
    run("Writing the files", ohm_write_folder(json), move |v| {
        if let Some(v) = v {
            let n = js_sys::Reflect::get(&v, &"count".into()).ok().and_then(|c| c.as_f64()).unwrap_or(0.0);
            push(Incoming::Info(format!("I - {n} {what} to folder '{}'", get_str(&v, "name"))));
        }
    });
}

/// Download the file (and with `show` also open it in a new tab). False when the browser
/// blocked the new tab (L13); the download itself still happened.
pub fn download(name: &str, mime: &str, bytes: &[u8], show: bool) -> bool {
    ohm_download(name, mime, bytes, show)
}

/// Enter or leave the browser's full screen (L13); whether the page went full screen.
pub fn toggle_fullscreen() -> bool {
    ohm_fullscreen_toggle()
}

pub fn set_state(title: &str, dirty: bool) {
    ohm_set_state(title, dirty);
}

/// Seconds since 1970 from the browser clock (`SystemTime::now` is unavailable in wasm).
pub fn now_secs() -> i64 {
    (ohm_today_ms() / 1000.0) as i64
}

/// The browser's own civil date: (year, month 1–12, day) in the user's time zone.
pub fn local_ymd() -> (i64, i64, i64) {
    let d = js_sys::Date::new_0();
    (d.get_full_year() as i64, d.get_month() as i64 + 1, d.get_date() as i64)
}

/// Milliseconds since 1970 from the browser clock.
pub fn now_ms() -> f64 {
    ohm_today_ms()
}

thread_local! {
    static THEME_COLOR: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The title bar of the installed app (and the browser's tab strip on phones) takes the
/// page's theme colour: keep it on the accent of the theme chosen.
pub fn theme_color(c: egui::Color32) {
    let hex = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
    if THEME_COLOR.with(|t| *t.borrow() == hex) {
        return;
    }
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
    if let Ok(Some(m)) = doc.query_selector("meta[name=\"theme-color\"]") {
        let _ = m.set_attribute("content", &hex);
        THEME_COLOR.with(|t| *t.borrow_mut() = hex);
    }
}
