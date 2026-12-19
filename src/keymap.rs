//! Keyboard shortcuts: every command has default keys (those of the reference drawing window)
//! that the user can map to other keys in Help ▸ Keyboard Shortcuts. The user's changes are
//! kept between sessions: a `keys.json` in the user's settings folder on the desktop, the
//! browser's local storage on the web.

use eframe::egui::{self, Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::RwLock;

/// A command that can be started from the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Cmd {
    New,
    Open,
    Save,
    SaveAs,
    CloseSheet,
    Print,
    Undo,
    Redo,
    SelectAll,
    Copy,
    Cut,
    Paste,
    Duplicate,
    FollowMove,
    RotationDialog,
    Connect,
    BatchConnect,
    WireCorner,
    WireBack,
    PlaceLast,
    Rotate,
    MirrorX,
    MirrorY,
    Text,
    SnapMove,
    Delete,
    Fit,
    ZoomWindow,
    AdjustZoom,
    ZoomIn,
    ZoomOut,
    SelectNext,
    InputCoordinates,
    Settings,
    Properties,
    Search,
    Replace,
    ChangeSignals,
    PasteExtended,
    ResetHighlight,
    Refresh,
    HighlightSignal,
    FullScreen,
    FocusDrawing,
    Shortcuts,
    PrevSheet,
    NextSheet,
    FirstSheet,
    LastSheet,
}

impl Cmd {
    pub const ALL: [Cmd; 49] = [
        Cmd::Connect,
        Cmd::BatchConnect,
        Cmd::WireCorner,
        Cmd::WireBack,
        Cmd::PlaceLast,
        Cmd::Rotate,
        Cmd::MirrorX,
        Cmd::MirrorY,
        Cmd::RotationDialog,
        Cmd::FollowMove,
        Cmd::SnapMove,
        Cmd::Text,
        Cmd::Delete,
        Cmd::Fit,
        Cmd::ZoomWindow,
        Cmd::AdjustZoom,
        Cmd::ZoomIn,
        Cmd::ZoomOut,
        Cmd::SelectNext,
        Cmd::InputCoordinates,
        Cmd::Settings,
        Cmd::Properties,
        Cmd::Search,
        Cmd::Replace,
        Cmd::ChangeSignals,
        Cmd::PasteExtended,
        Cmd::ResetHighlight,
        Cmd::Refresh,
        Cmd::HighlightSignal,
        Cmd::FullScreen,
        Cmd::FocusDrawing,
        Cmd::New,
        Cmd::Open,
        Cmd::Save,
        Cmd::SaveAs,
        Cmd::CloseSheet,
        Cmd::Print,
        Cmd::Undo,
        Cmd::Redo,
        Cmd::SelectAll,
        Cmd::Copy,
        Cmd::Cut,
        Cmd::Paste,
        Cmd::Duplicate,
        Cmd::PrevSheet,
        Cmd::NextSheet,
        Cmd::FirstSheet,
        Cmd::LastSheet,
        Cmd::Shortcuts,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Cmd::New => "New project",
            Cmd::Open => "Open project",
            Cmd::Save => "Save",
            Cmd::SaveAs => "Save as…",
            Cmd::CloseSheet => "Close sheet",
            Cmd::Print => "Print (PDF)",
            Cmd::Undo => "Undo",
            Cmd::Redo => "Redo",
            Cmd::SelectAll => "Select all",
            Cmd::Copy => "Copy",
            Cmd::Cut => "Cut",
            Cmd::Paste => "Paste (follows the cursor)",
            Cmd::Duplicate => "Duplicate",
            Cmd::FollowMove => "Move (symbol follows the cursor)",
            Cmd::RotationDialog => "Rotation / mirroring…",
            Cmd::Connect => "Insert connection",
            Cmd::BatchConnect => "Batch connection (several pins at once)",
            Cmd::WireCorner => "Connection: bend the other way",
            Cmd::WireBack => "Connection: remove the last point",
            Cmd::PlaceLast => "Place last symbol again",
            Cmd::Rotate => "Rotate",
            Cmd::MirrorX => "Mirror on X-axis",
            Cmd::MirrorY => "Mirror on Y-axis",
            Cmd::Text => "Text",
            Cmd::SnapMove => "Snap move mode on/off",
            Cmd::Delete => "Delete",
            Cmd::Fit => "Fit to window",
            Cmd::ZoomWindow => "Zoom window",
            Cmd::AdjustZoom => "Adjust zoom (selection / used area)",
            Cmd::ZoomIn => "Zoom in",
            Cmd::ZoomOut => "Zoom out",
            Cmd::SelectNext => "Select next object",
            Cmd::InputCoordinates => "Input coordinates",
            Cmd::Settings => "Project settings",
            Cmd::Properties => "Properties of the selection",
            Cmd::Search => "Search…",
            Cmd::Replace => "Replace…",
            Cmd::ChangeSignals => "Change Signals on Selected Pins…",
            Cmd::PasteExtended => "Paste Extended…",
            Cmd::ResetHighlight => "Reset highlight",
            Cmd::Refresh => "Refresh",
            Cmd::HighlightSignal => "Highlight signal",
            Cmd::FullScreen => "Full screen",
            Cmd::FocusDrawing => "Focus on the drawing (hide / show side panels)",
            Cmd::Shortcuts => "Keyboard shortcuts",
            Cmd::PrevSheet => "Previous sheet",
            Cmd::NextSheet => "Next sheet",
            Cmd::FirstSheet => "First sheet",
            Cmd::LastSheet => "Last sheet",
        }
    }

    /// The reference product's default keys.
    pub fn defaults(self) -> Vec<Shortcut> {
        let k = |key| Shortcut::new(key, false, false, false);
        let c = |key| Shortcut::new(key, true, false, false);
        let s = |key| Shortcut::new(key, false, true, false);
        match self {
            Cmd::New => vec![c(Key::N)],
            Cmd::Open => vec![c(Key::O)],
            Cmd::Save => vec![c(Key::S)],
            Cmd::SaveAs => vec![k(Key::F12)],
            Cmd::CloseSheet => vec![c(Key::F4)],
            Cmd::Print => vec![c(Key::P)],
            Cmd::Undo => vec![c(Key::Z), Shortcut::new(Key::Backspace, false, false, true)],
            Cmd::Redo => vec![c(Key::Y)],
            Cmd::SelectAll => vec![c(Key::A)],
            Cmd::Copy => vec![c(Key::C), c(Key::Insert)],
            Cmd::Cut => vec![c(Key::X), s(Key::Delete)],
            Cmd::Paste => vec![c(Key::V), s(Key::Insert)],
            Cmd::Duplicate => vec![c(Key::D)],
            Cmd::FollowMove => vec![c(Key::M)],
            Cmd::RotationDialog => vec![c(Key::T)],
            Cmd::Connect => vec![k(Key::C)],
            Cmd::BatchConnect => vec![k(Key::B)],
            Cmd::WireCorner => vec![k(Key::Space)],
            Cmd::WireBack => vec![k(Key::Backspace)],
            Cmd::PlaceLast => vec![k(Key::D)],
            Cmd::Rotate => vec![k(Key::R)],
            Cmd::MirrorX => vec![k(Key::X)],
            Cmd::MirrorY => vec![k(Key::Y)],
            Cmd::Text => vec![k(Key::T)],
            Cmd::SnapMove => vec![k(Key::W)],
            Cmd::Delete => vec![k(Key::Delete)],
            Cmd::Fit => vec![k(Key::O), k(Key::F)],
            Cmd::ZoomWindow => vec![k(Key::Z)],
            Cmd::AdjustZoom => vec![k(Key::J)],
            Cmd::ZoomIn => vec![k(Key::Plus), k(Key::Equals)],
            Cmd::ZoomOut => vec![k(Key::Minus)],
            Cmd::SelectNext => vec![k(Key::N)],
            Cmd::InputCoordinates => vec![k(Key::P)],
            Cmd::Settings => vec![k(Key::S)],
            Cmd::Properties => vec![k(Key::F2)],
            Cmd::Search => vec![k(Key::F3), c(Key::F)],
            Cmd::Replace => vec![c(Key::H)],
            Cmd::ChangeSignals => vec![c(Key::W)],
            Cmd::PasteExtended => vec![Shortcut::new(Key::V, true, true, false)],
            Cmd::ResetHighlight => vec![s(Key::F3), s(Key::F6)],
            Cmd::Refresh => vec![k(Key::F5)],
            Cmd::HighlightSignal => vec![k(Key::F6)],
            Cmd::FullScreen => vec![k(Key::F11)],
            Cmd::FocusDrawing => vec![Shortcut::new(Key::F, true, true, false)],
            Cmd::Shortcuts => vec![k(Key::F1), k(Key::Questionmark)],
            Cmd::PrevSheet => vec![k(Key::PageUp)],
            Cmd::NextSheet => vec![k(Key::PageDown)],
            Cmd::FirstSheet => vec![k(Key::Home)],
            Cmd::LastSheet => vec![k(Key::End)],
        }
    }
}

/// A key with its modifiers, written like "Ctrl+Shift+K".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Shortcut {
    pub const fn new(key: Key, ctrl: bool, shift: bool, alt: bool) -> Self {
        Shortcut { key, ctrl, shift, alt }
    }

    /// Keys typed with Shift on many layouts (+ ?) match with or without it.
    fn shift_free(key: Key) -> bool {
        matches!(key, Key::Plus | Key::Minus | Key::Equals | Key::Questionmark)
    }

    pub fn matches(&self, key: Key, m: Modifiers) -> bool {
        key == self.key && m.command == self.ctrl && m.alt == self.alt && (m.shift == self.shift || Self::shift_free(key))
    }

    pub fn label(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s += "Ctrl+";
        }
        if self.shift {
            s += "Shift+";
        }
        if self.alt {
            s += "Alt+";
        }
        s + match self.key {
            Key::Plus => "+",
            Key::Minus => "-",
            Key::Equals => "=",
            Key::Questionmark => "?",
            k => k.name(),
        }
    }

    pub fn parse(s: &str) -> Option<Shortcut> {
        let mut sc = Shortcut::new(Key::A, false, false, false);
        let mut rest = s;
        loop {
            if let Some(r) = rest.strip_prefix("Ctrl+") {
                sc.ctrl = true;
                rest = r;
            } else if let Some(r) = rest.strip_prefix("Shift+") {
                sc.shift = true;
                rest = r;
            } else if let Some(r) = rest.strip_prefix("Alt+") {
                sc.alt = true;
                rest = r;
            } else {
                break;
            }
        }
        sc.key = match rest {
            "+" => Key::Plus,
            "-" => Key::Minus,
            "=" => Key::Equals,
            "?" => Key::Questionmark,
            r => Key::from_name(r)?,
        };
        Some(sc)
    }

    /// Keys a command may not take: Esc aborts, the arrows move, modifiers alone are no key.
    pub fn reserved(key: Key) -> bool {
        matches!(key, Key::Escape | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown)
    }
}

/// The keys of every command: the defaults with the user's changes.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyMap {
    keys: BTreeMap<Cmd, Vec<Shortcut>>,
}

impl Default for KeyMap {
    fn default() -> Self {
        KeyMap { keys: Cmd::ALL.iter().map(|c| (*c, c.defaults())).collect() }
    }
}

impl KeyMap {
    pub fn keys(&self, c: Cmd) -> &[Shortcut] {
        self.keys.get(&c).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// The command a key press starts.
    pub fn command_for(&self, key: Key, m: Modifiers) -> Option<Cmd> {
        Cmd::ALL.into_iter().find(|c| self.keys(*c).iter().any(|s| s.matches(key, m)))
    }

    /// Give `sc` to `c` (in place of its keys); a command that had it loses it. Returns that command.
    pub fn assign(&mut self, c: Cmd, sc: Shortcut) -> Option<Cmd> {
        let mut taken = None;
        for (other, v) in self.keys.iter_mut() {
            if *other != c && v.contains(&sc) {
                v.retain(|x| *x != sc);
                taken = Some(*other);
            }
        }
        self.keys.insert(c, vec![sc]);
        taken
    }

    /// Add `sc` as a further key of `c`.
    pub fn add(&mut self, c: Cmd, sc: Shortcut) -> Option<Cmd> {
        let mut v = self.keys(c).to_vec();
        let taken = self.assign(c, sc);
        if !v.contains(&sc) {
            v.push(sc);
        }
        self.keys.insert(c, v);
        taken
    }

    pub fn clear(&mut self, c: Cmd) {
        self.keys.insert(c, vec![]);
    }

    pub fn reset(&mut self, c: Cmd) {
        for sc in c.defaults() {
            self.add(c, sc);
        }
        self.keys.insert(c, c.defaults());
    }

    pub fn is_default(&self, c: Cmd) -> bool {
        self.keys(c) == c.defaults().as_slice()
    }

    /// "Ctrl+C / Ctrl+Insert"; empty when the command has no key.
    pub fn label(&self, c: Cmd) -> String {
        self.keys(c).iter().map(|s| s.label()).collect::<Vec<_>>().join(" / ")
    }

    /// The user's changes only, as text.
    pub fn to_json(&self) -> String {
        let changed: BTreeMap<Cmd, Vec<String>> =
            Cmd::ALL.iter().filter(|c| !self.is_default(**c)).map(|c| (*c, self.keys(*c).iter().map(|s| s.label()).collect())).collect();
        serde_json::to_string_pretty(&changed).unwrap_or_default()
    }

    pub fn from_json(s: &str) -> KeyMap {
        let mut km = KeyMap::default();
        if let Ok(changed) = serde_json::from_str::<BTreeMap<Cmd, Vec<String>>>(s) {
            for (c, v) in changed {
                km.keys.insert(c, v.iter().filter_map(|s| Shortcut::parse(s)).collect());
            }
        }
        km
    }
}

static MAP: RwLock<Option<KeyMap>> = RwLock::new(None);

/// The current key map (loaded on first use).
pub fn get() -> KeyMap {
    if let Some(m) = MAP.read().ok().and_then(|g| g.clone()) {
        return m;
    }
    let m = load().map(|s| KeyMap::from_json(&s)).unwrap_or_default();
    if let Ok(mut g) = MAP.write() {
        *g = Some(m.clone());
    }
    m
}

/// Use and keep `m`.
pub fn set(m: KeyMap) {
    store(&m.to_json());
    if let Ok(mut g) = MAP.write() {
        *g = Some(m);
    }
}

/// The keys of `c` for a menu ("" when it has none).
pub fn label(c: Cmd) -> String {
    get().keys(c).first().map(|s| s.label()).unwrap_or_default()
}

/// L10: the key a menu shows for an item written with its default key (`default`): the
/// user's key of the command that key belongs to ("" when they took it away); anything that
/// is no command's key (Alt+F4) stays as written.
pub fn menu_label(default: &str) -> String {
    menu_label_in(&get(), default)
}

fn menu_label_in(km: &KeyMap, default: &str) -> String {
    match Cmd::ALL.iter().find(|c| c.defaults().iter().any(|s| s.label() == default)) {
        Some(&c) => km.keys(c).first().map(|s| s.label()).unwrap_or_default(),
        None => default.to_string(),
    }
}

/// The key pressed this frame with no command yet: for "press the new key".
pub fn pressed_key(ctx: &egui::Context) -> Option<(Key, Modifiers)> {
    ctx.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Key { key, pressed: true, modifiers, repeat: false, .. } => Some((*key, *modifiers)),
            _ => None,
        })
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn path() -> Option<std::path::PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(std::path::PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
    }?;
    Some(base.join("Ohmline").join("keys.json"))
}

#[cfg(not(target_arch = "wasm32"))]
fn load() -> Option<String> {
    if cfg!(test) {
        return None;
    }
    std::fs::read_to_string(path()?).ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn store(s: &str) {
    if cfg!(test) {
        return;
    }
    if let Some(p) = path() {
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, s);
    }
}

#[cfg(target_arch = "wasm32")]
fn load() -> Option<String> {
    web_sys::window()?.local_storage().ok()??.get_item("ohmline.keys").ok()?
}

#[cfg(target_arch = "wasm32")]
fn store(s: &str) {
    if let Some(st) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = st.set_item("ohmline.keys", s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_show_the_users_key_not_the_default() {
        let mut km = KeyMap::default();
        assert_eq!(menu_label_in(&km, "F11"), "F11");
        km.assign(Cmd::FullScreen, Shortcut::new(Key::F9, false, false, false));
        assert_eq!(menu_label_in(&km, "F11"), "F9");
        km.clear(Cmd::Rotate);
        assert_eq!(menu_label_in(&km, "R"), "");
        assert_eq!(menu_label_in(&km, "Alt+F4"), "Alt+F4");
    }

    #[test]
    fn keys_can_be_mapped_and_kept() {
        let mut km = KeyMap::default();
        let none = Modifiers::NONE;
        assert_eq!(km.command_for(Key::C, none), Some(Cmd::Connect));
        assert_eq!(km.command_for(Key::C, Modifiers::COMMAND), Some(Cmd::Copy));
        assert_eq!(km.command_for(Key::B, none), Some(Cmd::BatchConnect));
        // K starts connections; C is free; a key taken from another command leaves it
        assert_eq!(km.assign(Cmd::Connect, Shortcut::new(Key::K, false, false, false)), None);
        assert_eq!(km.command_for(Key::C, none), None);
        assert_eq!(km.command_for(Key::K, none), Some(Cmd::Connect));
        assert_eq!(km.assign(Cmd::Text, Shortcut::new(Key::K, false, false, false)), Some(Cmd::Connect));
        assert!(km.keys(Cmd::Connect).is_empty());
        // only the changes are stored, and they come back
        let js = km.to_json();
        assert!(js.contains("Connect") && js.contains("Text") && !js.contains("Rotate"));
        let back = KeyMap::from_json(&js);
        assert_eq!(back, km);
        assert_eq!(back.label(Cmd::Text), "K");
        for c in Cmd::ALL {
            for s in c.defaults() {
                assert_eq!(Shortcut::parse(&s.label()), Some(s), "{}", s.label());
            }
        }
        km.reset(Cmd::Connect);
        assert_eq!(km.command_for(Key::C, none), Some(Cmd::Connect));
        // every command is listed once
        let mut all = Cmd::ALL.to_vec();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), Cmd::ALL.len());
    }
}
