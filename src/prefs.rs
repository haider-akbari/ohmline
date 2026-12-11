//! Small per-user settings kept between runs: `Ohmline/<key>.json` in the user's settings
//! folder (desktop) or `localStorage["ohmline.<key>"]` (web build).

#[cfg(not(target_arch = "wasm32"))]
fn path(key: &str) -> Option<std::path::PathBuf> {
    if cfg!(test) {
        return None;
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(std::path::PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
    }?;
    Some(base.join("Ohmline").join(format!("{key}.json")))
}

pub fn load<T: serde::de::DeserializeOwned>(key: &str) -> Option<T> {
    #[cfg(not(target_arch = "wasm32"))]
    let text = std::fs::read_to_string(path(key)?).ok()?;
    #[cfg(target_arch = "wasm32")]
    let text = web_sys::window()?.local_storage().ok()??.get_item(&format!("ohmline.{key}")).ok()??;
    serde_json::from_str(&text).ok()
}

pub fn store<T: serde::Serialize>(key: &str, v: &T) {
    let Ok(text) = serde_json::to_string(v) else { return };
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = path(key) {
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, text);
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(st) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = st.set_item(&format!("ohmline.{key}"), &text);
    }
}
