//! Recovery snapshots: while a project has unsaved changes it is copied every half minute to
//! browser storage (IndexedDB, web build) or to `Ohmline/autosave.json` in the user's settings
//! folder (desktop). A clean save removes the copy; if the program closes or crashes first,
//! the next start offers to restore it.

use serde::{Deserialize, Serialize};

/// Seconds between two snapshots of a project that keeps changing.
pub const EVERY_SECS: f64 = 30.0;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Snapshot {
    /// project name, for the question
    pub name: String,
    /// the file it was opened from or last saved to (desktop), if any
    #[serde(default)]
    pub path: Option<String>,
    /// when it was taken, seconds since 1970
    pub saved: i64,
    /// the project as saved to a file
    pub text: String,
}

/// Seconds since 1970.
pub fn now() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::now_secs()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
    }
}

/// "3 minutes ago", "2 hours ago", "4 days ago".
pub fn age(saved: i64, now: i64) -> String {
    let s = (now - saved).max(0);
    let (n, unit) = if s < 90 {
        return "less than a minute ago".into();
    } else if s < 90 * 60 {
        (s / 60, "minute")
    } else if s < 36 * 3600 {
        (s / 3600, "hour")
    } else {
        (s / 86400, "day")
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

#[cfg(not(target_arch = "wasm32"))]
fn path() -> Option<std::path::PathBuf> {
    if cfg!(test) {
        return None;
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(std::path::PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
    }?;
    Some(base.join("Ohmline").join("autosave.json"))
}

/// Keep `snap` as the recovery copy.
pub fn put(snap: &Snapshot) {
    let Ok(json) = serde_json::to_string(snap) else { return };
    #[cfg(target_arch = "wasm32")]
    crate::web::autosave_put(json);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = path() {
        let _ = p.parent().map(std::fs::create_dir_all);
        // write a side file and rename it, so a crash mid-write never leaves half a copy
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

/// Remove the recovery copy (the project was saved, or the user discarded it).
pub fn clear() {
    #[cfg(target_arch = "wasm32")]
    crate::web::autosave_clear();
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = path() {
        let _ = std::fs::remove_file(p);
    }
}

/// Read a stored snapshot.
pub fn parse(json: &str) -> Option<Snapshot> {
    serde_json::from_str(json).ok().filter(|s: &Snapshot| !s.text.is_empty())
}

/// Desktop: the copy left by the last run, if any. (The web build asks the browser on start
/// and gets the answer as `Incoming::Autosave`.)
#[cfg(not(target_arch = "wasm32"))]
pub fn load() -> Option<Snapshot> {
    parse(&std::fs::read_to_string(path()?).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_round_trip_and_age() {
        let s = Snapshot { name: "P".into(), path: None, saved: 100, text: "{}".into() };
        let back = parse(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.name, "P");
        assert!(parse(r#"{"name":"P","saved":1,"text":""}"#).is_none());
        assert_eq!(age(100, 130), "less than a minute ago");
        assert_eq!(age(0, 300), "5 minutes ago");
        assert_eq!(age(0, 3 * 3600), "3 hours ago");
        assert_eq!(age(0, 86400 * 2), "2 days ago");
    }
}
