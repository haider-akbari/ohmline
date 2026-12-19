//! Recovery snapshots: while a project has unsaved changes it is copied every few seconds to
//! browser storage (IndexedDB, web build) or to the user's settings folder (desktop). A clean
//! save removes the copy; if the program closes or crashes first, the next start offers to
//! restore it.
//!
//! Every running Ohmline (window or browser tab) writes a slot of its own, held by a lock the
//! system releases when that program ends (a file lock on the desktop, a Web Lock in the
//! browser). So two windows never overwrite each other's copy, and a start only ever offers
//! copies whose owner is gone.

use serde::{Deserialize, Serialize};

/// Seconds between two snapshots of a project that keeps changing.
pub const EVERY_SECS: f64 = 15.0;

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
    /// where the copy is kept (a slot file or storage key), filled in when it is read
    #[serde(default, skip_serializing)]
    pub slot: Option<String>,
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

/// The settings folder Ohmline keeps its recovery copies and crash notes in.
#[cfg(not(target_arch = "wasm32"))]
pub fn dir() -> Option<std::path::PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(std::path::PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
    }?;
    Some(base.join("Ohmline"))
}

/// This program's own slot: (snapshot file, the lock file held while it runs). A free slot
/// with no copy in it is preferred, so a copy left by a crash is never written over.
#[cfg(not(target_arch = "wasm32"))]
fn own_slot() -> Option<&'static std::path::PathBuf> {
    static OWN: std::sync::OnceLock<Option<(std::path::PathBuf, std::fs::File)>> = std::sync::OnceLock::new();
    OWN.get_or_init(|| {
        if cfg!(test) {
            return None;
        }
        let dir = dir()?;
        std::fs::create_dir_all(&dir).ok()?;
        for want_empty in [true, false] {
            for n in 0..32 {
                let json = dir.join(format!("autosave-{n}.json"));
                if want_empty && json.exists() {
                    continue;
                }
                let Ok(f) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(format!("autosave-{n}.lock"))) else { continue };
                if f.try_lock().is_ok() {
                    return Some((json, f));
                }
            }
        }
        None
    })
    .as_ref()
    .map(|x| &x.0)
}

/// Is slot `n` free (no running Ohmline holds it)?
#[cfg(not(target_arch = "wasm32"))]
fn slot_free(lock: &std::path::Path) -> bool {
    match std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(lock) {
        // the lock is let go again when the file is closed at the end of this call
        Ok(f) => f.try_lock().is_ok(),
        Err(_) => false,
    }
}

/// Keep `snap` as this program's recovery copy.
pub fn put(snap: &Snapshot) {
    let Ok(json) = serde_json::to_string(snap) else { return };
    #[cfg(target_arch = "wasm32")]
    crate::web::autosave_put(json);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = own_slot() {
        // write a side file and rename it, so a crash mid-write never leaves half a copy
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

/// Remove this program's recovery copy (the project was saved, or the user discarded it).
pub fn clear() {
    #[cfg(target_arch = "wasm32")]
    crate::web::autosave_clear();
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = own_slot() {
        let _ = std::fs::remove_file(p);
    }
}

/// Remove a copy read at start-up (restored, or discarded by the user).
pub fn discard(snap: &Snapshot) {
    let Some(slot) = snap.slot.clone() else { return };
    #[cfg(target_arch = "wasm32")]
    crate::web::autosave_discard(slot);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = std::fs::remove_file(slot);
    }
}

/// Read a stored snapshot.
pub fn parse(json: &str) -> Option<Snapshot> {
    serde_json::from_str(json).ok().filter(|s: &Snapshot| !s.text.is_empty())
}

/// Desktop: the newest copy left by an Ohmline that is no longer running, if any. (The web
/// build asks the browser on start and gets the answer as `Incoming::Autosave`.)
#[cfg(not(target_arch = "wasm32"))]
pub fn load() -> Option<Snapshot> {
    let own = own_slot()?.clone();
    let dir = dir()?;
    let mut best: Option<Snapshot> = None;
    for e in std::fs::read_dir(&dir).ok()?.flatten() {
        let path = e.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        let slot_no = name.strip_prefix("autosave-").and_then(|r| r.strip_suffix(".json"));
        // `autosave.json`: the single copy of versions before the slots
        if path == own || !(name == "autosave.json" || slot_no.is_some()) {
            continue;
        }
        if let Some(n) = slot_no {
            if !slot_free(&dir.join(format!("autosave-{n}.lock"))) {
                continue;
            }
        }
        let Some(mut s) = std::fs::read_to_string(&path).ok().and_then(|t| parse(&t)) else { continue };
        if best.as_ref().map(|b| s.saved > b.saved).unwrap_or(true) {
            s.slot = Some(path.display().to_string());
            best = Some(s);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_round_trip_and_age() {
        let s = Snapshot { name: "P".into(), path: None, saved: 100, text: "{}".into(), slot: None };
        let back = parse(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.name, "P");
        assert!(parse(r#"{"name":"P","saved":1,"text":""}"#).is_none());
        assert_eq!(age(100, 130), "less than a minute ago");
        assert_eq!(age(0, 300), "5 minutes ago");
        assert_eq!(age(0, 3 * 3600), "3 hours ago");
        assert_eq!(age(0, 86400 * 2), "2 days ago");
    }
}
