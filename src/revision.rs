//! Revision management, following the reference's release workflow:
//!
//! The index code of every release is the user's (e.g. `P01`, `C02`, `A`, `1.1`): the release
//! dialog suggests the next one from the last ([`Project::suggest_index`]) and refuses an empty or
//! already used code.
//!
//! * **Project release** – the project gets a new index (suggested: version + 1), all change
//!   marks are removed, the release is written into every sheet's title block and the current
//!   state is archived.
//! * **Modification release** – the project gets a new index (suggested: revision + 1); the state is compared
//!   object by object with the last release, changed objects get change marks (a triangle with the
//!   index), the release is written into the title block of the changed sheets only, and the
//!   changes are listed (Modification list report sheets). By default the marks are those of
//!   the latest modification release: a further round replaces them (its title-block row keeps
//!   earlier rounds visible, and the Modification list keeps every round). With "Keep earlier
//!   clouds" (`Settings::rev_keep_clouds`) each round's clouds stay, with their own index, until
//!   the next project release or Delete Modification Information.
//! * **Free comparison** – lists what changed since the last release without releasing.
//! * **Delete modification information** – removes the change marks and the modification
//!   releases made since the last project release, so the project is back at that release
//!   (modification releases issued before it stay in the history).
//! * **Clear all releases** – removes every release and change mark (no revision history).
//!
//! Connections are compared by geometry rounded to 0.1 mm: one segment split by a new junction
//! (or two collinear segments merged) reads as one removed and one added, not as a modification.

use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The archived content of a release (what the comparison needs).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub sheets: Vec<Sheet>,
    pub devices: BTreeMap<Id, Device>,
    pub gates: BTreeMap<Id, GateInst>,
    pub nodes: BTreeMap<Id, Node>,
    pub wires: BTreeMap<Id, Wire>,
    pub texts: BTreeMap<Id, FreeText>,
    pub fields: BTreeMap<Id, Field>,
    #[serde(default)]
    pub images: BTreeMap<Id, SheetImage>,
    #[serde(default)]
    pub wire_numbers: Vec<WireNo>,
    #[serde(default)]
    pub shapes: BTreeMap<Id, SheetShape>,
    #[serde(default)]
    pub cables: BTreeMap<Id, Cable>,
    #[serde(default)]
    pub strips: BTreeMap<Id, Strip>,
    #[serde(default)]
    pub plates: Vec<Plate>,
    /// holds shapes, cables, strips and plates (a snapshot archived before they were kept
    /// leaves them out of the comparison instead of calling them all new)
    #[serde(default)]
    pub full: bool,
}

impl Snapshot {
    pub fn of(p: &Project) -> Self {
        Snapshot {
            sheets: p.sheets.iter().filter(|s| s.doc_type != DocType::Report).cloned().collect(),
            devices: p.devices.clone(),
            gates: p.gates.clone(),
            nodes: p.nodes.clone(),
            wires: p.wires.clone(),
            texts: p.texts.clone(),
            fields: p.fields.clone(),
            images: p.images.clone(),
            wire_numbers: p.wire_numbers.clone(),
            shapes: p.shapes.clone(),
            cables: p.cables.clone(),
            strips: p.strips.clone(),
            plates: p.plates.clone(),
            full: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReleaseKind {
    Project,
    Modification,
}

/// The kinds of change Revision Management can list; the user picks which ones the
/// Modification list, the change marks and the comparisons show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ChangeCat {
    Sheets,
    DeviceProps,
    Attributes,
    PinNumbers,
    SymbolsPlaced,
    SymbolsMoved,
    Connections,
    WireNumbers,
    Texts,
    Fields,
    Graphics,
    Cables,
    Strips,
    Plates,
}

impl ChangeCat {
    pub const ALL: [ChangeCat; 14] = [
        ChangeCat::Sheets,
        ChangeCat::DeviceProps,
        ChangeCat::Attributes,
        ChangeCat::PinNumbers,
        ChangeCat::SymbolsPlaced,
        ChangeCat::SymbolsMoved,
        ChangeCat::Connections,
        ChangeCat::WireNumbers,
        ChangeCat::Texts,
        ChangeCat::Fields,
        ChangeCat::Graphics,
        ChangeCat::Cables,
        ChangeCat::Strips,
        ChangeCat::Plates,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ChangeCat::Sheets => "Sheets (added, deleted, title, =, +, number)",
            ChangeCat::DeviceProps => "Devices (designation, component, function, added, deleted)",
            ChangeCat::Attributes => "Device attributes",
            ChangeCat::PinNumbers => "Pin / terminal numbers and strip order",
            ChangeCat::SymbolsPlaced => "Symbols placed or removed",
            ChangeCat::SymbolsMoved => "Symbols moved, turned or restyled",
            ChangeCat::Connections => "Connection lines (added, removed, colour, cross-section)",
            ChangeCat::WireNumbers => "Wire numbers",
            ChangeCat::Texts => "Texts",
            ChangeCat::Fields => "Fields",
            ChangeCat::Graphics => "Graphics and images",
            ChangeCat::Cables => "Cables",
            ChangeCat::Strips => "Terminal strips",
            ChangeCat::Plates => "Mounting plates",
        }
    }
}

/// One change found by the object comparison.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub sheet: Option<Id>,
    pub sheet_name: String,
    pub object: String,
    pub what: String,
    pub at: Option<[f32; 2]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Revision {
    /// The counters of the suggested `version.revision` scheme (kept for older files).
    pub version: u32,
    pub revision: u32,
    /// The index code the user gave the release; empty in files saved before it was
    /// assignable, which show `version.revision`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub code: String,
    pub kind: ReleaseKind,
    pub text: String,
    pub date: String,
    pub user: String,
    #[serde(default)]
    pub checked: String,
    #[serde(default)]
    pub approved: String,
    /// Sheets this release is documented on (all sheets for a project release).
    pub sheets: Vec<Id>,
    pub changes: Vec<Change>,
    pub snapshot: Snapshot,
}

impl Change {
    /// The kind of change, read from what the comparison wrote (so releases saved before the
    /// categories existed sort too). What only a device change says is matched first: a
    /// signal's designation is its bare name and can be anything — even "Text" or "Sheet 5".
    pub fn category(&self) -> ChangeCat {
        let o = self.object.as_str();
        let w = self.what.as_str();
        if w == "symbol placed" || w == "symbol removed" {
            ChangeCat::SymbolsPlaced
        } else if w.starts_with("symbol ") {
            ChangeCat::SymbolsMoved
        } else if w.starts_with("attributes changed") {
            ChangeCat::Attributes
        } else if w.starts_with("pin/terminal") || w.starts_with("terminal strip order") {
            ChangeCat::PinNumbers
        } else if w.starts_with("designation ")
            || w.starts_with("component ")
            || w.starts_with("function ")
            || w.starts_with("device added")
            || w.starts_with("device deleted")
        {
            ChangeCat::DeviceProps
        } else if o.starts_with("Sheet ") {
            ChangeCat::Sheets
        } else if o == "Connection" {
            ChangeCat::Connections
        } else if o.starts_with("Wire ") {
            ChangeCat::WireNumbers
        } else if o == "Text" {
            ChangeCat::Texts
        } else if o == "Field" {
            ChangeCat::Fields
        } else if o == "Image" || o == "Graphic" {
            ChangeCat::Graphics
        } else if o.starts_with("Cable ") {
            ChangeCat::Cables
        } else if o.starts_with("Strip ") {
            ChangeCat::Strips
        } else if o.starts_with("Plate +") {
            ChangeCat::Plates
        } else {
            ChangeCat::DeviceProps
        }
    }
}

impl Project {
    /// Whether Revision Management lists this change (the user's choice of categories).
    pub fn lists_change(&self, c: &Change) -> bool {
        !self.settings.rev_hidden.contains(&c.category())
    }

    /// The changes Revision Management lists, of those given.
    pub fn listed_changes<'a>(&self, v: &'a [Change]) -> Vec<&'a Change> {
        v.iter().filter(|c| self.lists_change(c)).collect()
    }
}

impl Revision {
    pub fn index(&self) -> String {
        if self.code.is_empty() {
            format!("{}.{}", self.version, self.revision)
        } else {
            self.code.clone()
        }
    }
    /// A project release lists every sheet it issued; a sheet created later is not part of
    /// it (G28).
    pub fn applies_to(&self, sheet: Id) -> bool {
        self.sheets.contains(&sheet)
    }
}

/// A change mark placed on a sheet by a modification release.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChangeMark {
    pub sheet: Id,
    pub at: [f32; 2],
    pub index: String,
    /// The box the revision cloud goes round (the changed objects); marks saved before clouds
    /// get a small box round `at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<([f32; 2], [f32; 2])>,
}

impl ChangeMark {
    pub fn cloud_box(&self) -> ([f32; 2], [f32; 2]) {
        self.area.unwrap_or(([self.at[0] - 5.0, self.at[1] - 4.0], [self.at[0] + 5.0, self.at[1] + 4.0]))
    }
}

/// The box a change covers on its sheet: the symbol, connection line, field or graphic it is
/// about (found now or in the release compared with), else a small box round its point.
fn change_area(p: &Project, old: &Snapshot, c: &Change) -> Option<([f32; 2], [f32; 2])> {
    let (s, at) = (c.sheet?, c.at?);
    // the key of a connection rounds to 0.1 mm, so its marked middle can sit 0.05 mm off the
    // wire's real middle (plus float noise): allow a little more than one rounding step
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.06 && (a[1] - b[1]).abs() < 0.06;
    let pad = |(lo, hi): ([f32; 2], [f32; 2]), d: f32| ([lo[0] - d, lo[1] - d], [hi[0] + d, hi[1] + d]);
    // a symbol (placed now, or removed since)
    for g in p.gates.values().chain(old.gates.values()).filter(|g| g.sheet == Some(s) && near([g.x, g.y], at)) {
        if let Some(b) = p.gate_box(g) {
            return Some(pad(b, 1.0));
        }
    }
    // a connection line by its middle
    for (nodes, wires) in [(&p.nodes, &p.wires), (&old.nodes, &old.wires)] {
        for w in wires.values().filter(|w| w.sheet == s) {
            let (Some(a), Some(b)) = (nodes.get(&w.a), nodes.get(&w.b)) else { continue };
            if near([(a.x + b.x) / 2.0, (a.y + b.y) / 2.0], at) {
                return Some(pad(([a.x.min(b.x), a.y.min(b.y)], [a.x.max(b.x), a.y.max(b.y)]), 1.5));
            }
        }
    }
    if c.object == "Field" {
        if let Some(f) = p.fields.values().chain(old.fields.values()).find(|f| f.sheet == s && near(f.lo, at)) {
            return Some(pad((f.lo, f.hi), 1.0));
        }
    }
    if c.object == "Graphic" {
        if let Some(g) = p.shapes.values().chain(old.shapes.values()).find(|g| g.sheet == s && g.pts.first().map(|q| near(*q, at)).unwrap_or(false)) {
            return Some(pad(crate::shapes::bbox(&g.pts), 1.0));
        }
    }
    Some(([at[0] - 5.0, at[1] - 4.0], [at[0] + 5.0, at[1] + 4.0]))
}

/// Clouds of one release that touch or overlap are joined into one round both (clouds of
/// different releases keep their own index and stay apart).
fn merge_clouds(marks: Vec<ChangeMark>) -> Vec<ChangeMark> {
    let mut out: Vec<ChangeMark> = vec![];
    for m in marks {
        out.push(m);
        // join the newest with any it touches, until none touch
        loop {
            let last = out.len() - 1;
            let (lo, hi) = out[last].cloud_box();
            let hit = (0..last).find(|&i| {
                let (a, b) = out[i].cloud_box();
                out[i].sheet == out[last].sheet && out[i].index == out[last].index && a[0] <= hi[0] + 2.0 && lo[0] <= b[0] + 2.0 && a[1] <= hi[1] + 2.0 && lo[1] <= b[1] + 2.0
            });
            let Some(i) = hit else { break };
            let o = out.remove(i);
            let (a, b) = o.cloud_box();
            let l = out.len() - 1;
            out[l].area = Some(([lo[0].min(a[0]), lo[1].min(a[1])], [hi[0].max(b[0]), hi[1].max(b[1])]));
        }
    }
    out
}

fn designation_in(devs: &BTreeMap<Id, Device>, p: &Project, id: Id) -> String {
    devs.get(&id).map(|d| p.designation(d)).unwrap_or_else(|| "?".into())
}

fn seg_key(nodes: &BTreeMap<Id, Node>, w: &Wire) -> Option<(i64, i64, i64, i64)> {
    let (a, b) = (nodes.get(&w.a)?, nodes.get(&w.b)?);
    let r = |v: f32| (v * 10.0).round() as i64;
    let (p, q) = ((r(a.x), r(a.y)), (r(b.x), r(b.y)));
    let (p, q) = if p <= q { (p, q) } else { (q, p) };
    Some((p.0, p.1, q.0, q.1))
}

/// Object comparison of the project with an archived state.
pub fn compare(p: &Project, old: &Snapshot) -> Vec<Change> {
    let mut out = vec![];
    let sheet_name = |id: Id| p.sheet(id).map(|s| s.name.clone()).or_else(|| old.sheets.iter().find(|s| s.id == id).map(|s| s.name.clone())).unwrap_or_default();
    let mut push = |sheet: Option<Id>, object: String, what: String, at: Option<[f32; 2]>| {
        out.push(Change { sheet, sheet_name: sheet.map(&sheet_name).unwrap_or_default(), object, what, at });
    };
    // sheets
    for s in p.sheets.iter().filter(|s| s.doc_type != DocType::Report) {
        match old.sheets.iter().find(|o| o.id == s.id) {
            None => push(Some(s.id), format!("Sheet {}", s.name), "sheet added".into(), None),
            Some(o) => {
                for (what, a, b) in [("title", &o.title, &s.title), ("assignment", &o.hla, &s.hla), ("location", &o.loc, &s.loc), ("sheet number", &o.name, &s.name)] {
                    if a != b {
                        push(Some(s.id), format!("Sheet {}", s.name), format!("{what} '{a}' → '{b}'"), None);
                    }
                }
            }
        }
    }
    for o in &old.sheets {
        if p.sheet(o.id).is_none() {
            push(None, format!("Sheet {}", o.name), "sheet deleted".into(), None);
        }
    }
    // devices: properties (marked on every placed symbol)
    for (id, d) in &p.devices {
        let Some(o) = old.devices.get(id) else { continue };
        // one change per kind, so each can be listed or left out on its own
        let mut kinds: Vec<String> = vec![];
        let mut props = vec![];
        if o.name != d.name || o.hla != d.hla || o.loc != d.loc {
            props.push(format!("designation {} → {}", p.designation(o), p.designation(d)));
        }
        if o.component != d.component {
            props.push(format!("component {} → {}", o.component, d.component));
        }
        if o.comp_version != d.comp_version {
            props.push(format!("component version {} → {}", o.comp_version, d.comp_version));
        }
        if o.function != d.function {
            props.push(format!("function '{}' → '{}'", o.function, d.function));
        }
        if !props.is_empty() {
            kinds.push(props.join("; "));
        }
        if o.attributes != d.attributes || o.attr_order != d.attr_order {
            kinds.push("attributes changed".into());
        }
        let mut pins = vec![];
        if o.pin_names != d.pin_names {
            pins.push("pin/terminal numbers changed");
        }
        if o.strip_order != d.strip_order {
            pins.push("terminal strip order changed");
        }
        if !pins.is_empty() {
            kinds.push(pins.join("; "));
        }
        let placed: Vec<&GateInst> = p.gates.values().filter(|g| g.device == *id && g.sheet.is_some()).collect();
        for what in kinds {
            if placed.is_empty() {
                push(None, p.designation(d), what.clone(), None);
            }
            for g in &placed {
                push(g.sheet, p.designation(d), what.clone(), Some([g.x, g.y]));
            }
        }
    }
    // devices added or deleted: always a device change of its own (the symbols below are
    // marked on the sheets; this row keeps the device itself in the list even when the
    // symbol rows are left out)
    for (id, d) in &p.devices {
        if !old.devices.contains_key(id) {
            let placed = p.gates.values().any(|g| g.device == *id && g.sheet.is_some());
            let what = if placed { "device added" } else { "device added (not placed)" };
            push(None, p.designation(d), what.into(), None);
        }
    }
    for (id, o) in &old.devices {
        if !p.devices.contains_key(id) {
            let placed = old.gates.values().any(|g| g.device == *id && g.sheet.is_some());
            let what = if placed { "device deleted" } else { "device deleted (not placed)" };
            push(None, p.designation(o), what.into(), None);
        }
    }
    // symbols: placed, moved, removed
    for g in p.gates.values().filter(|g| g.sheet.is_some()) {
        let name = designation_in(&p.devices, p, g.device);
        match old.gates.get(&g.id) {
            Some(o) if o.sheet == g.sheet && (o.x - g.x).abs() < 0.01 && (o.y - g.y).abs() < 0.01 && o.rot == g.rot => {
                // M19: scale, hidden texts, variant and the texts' own content and places
                if o.scale != g.scale || o.hidden != g.hidden || o.variant != g.variant || o.texts != g.texts || o.text_moves != g.text_moves {
                    push(g.sheet, name, "symbol texts or appearance changed".into(), Some([g.x, g.y]));
                }
            }
            Some(o) if o.sheet == g.sheet => push(g.sheet, name, "symbol moved or turned".into(), Some([g.x, g.y])),
            _ => push(g.sheet, name, "symbol placed".into(), Some([g.x, g.y])),
        }
    }
    for o in old.gates.values().filter(|g| g.sheet.is_some()) {
        let now = p.gates.get(&o.id);
        if now.map(|g| g.sheet != o.sheet).unwrap_or(true) {
            let name = old.devices.get(&o.device).map(|d| p.designation(d)).unwrap_or_else(|| "?".into());
            if o.sheet.and_then(|s| p.sheet(s)).is_some() {
                push(o.sheet, name, "symbol removed".into(), Some([o.x, o.y]));
            }
        }
    }
    // connections, by geometry per sheet. The key rounds the endpoints to 0.1 mm, so several
    // wires may share one (drawn on top of each other): compare them as counts per key. Note
    // that one segment split by a new junction (or two collinear segments merged) changes the
    // keys and reads as one removed and one added rather than one modification.
    let mut sheets: BTreeSet<Id> = p.wires.values().map(|w| w.sheet).collect();
    sheets.extend(old.wires.values().map(|w| w.sheet));
    for sid in sheets {
        if p.sheet(sid).is_none() {
            continue;
        }
        let mut now: BTreeMap<(i64, i64, i64, i64), Vec<&Wire>> = BTreeMap::new();
        for w in p.wires.values().filter(|w| w.sheet == sid) {
            if let Some(k) = seg_key(&p.nodes, w) {
                now.entry(k).or_default().push(w);
            }
        }
        let mut was: BTreeMap<(i64, i64, i64, i64), Vec<&Wire>> = BTreeMap::new();
        for w in old.wires.values().filter(|w| w.sheet == sid) {
            if let Some(k) = seg_key(&old.nodes, w) {
                was.entry(k).or_default().push(w);
            }
        }
        let mid = |k: &(i64, i64, i64, i64)| [(k.0 + k.2) as f32 / 20.0, (k.1 + k.3) as f32 / 20.0];
        for (k, ws) in &now {
            let os = was.get(k).map(|v| v.as_slice()).unwrap_or(&[]);
            for _ in os.len()..ws.len() {
                push(Some(sid), "Connection".into(), "connection line added".into(), Some(mid(k)));
            }
            for _ in ws.len()..os.len() {
                push(Some(sid), "Connection".into(), "connection line removed".into(), Some(mid(k)));
            }
            if let (Some(w), Some(o)) = (ws.first(), os.first()) {
                let mut diffs = vec![];
                if o.color != w.color {
                    diffs.push(format!("colour {} → {}", o.color, w.color));
                }
                if o.section != w.section {
                    diffs.push(format!("cross-section {} → {}", o.section, w.section));
                }
                if !diffs.is_empty() {
                    push(Some(sid), "Connection".into(), diffs.join("; "), Some(mid(k)));
                }
            }
        }
        for (k, os) in &was {
            if !now.contains_key(k) {
                for _ in os {
                    push(Some(sid), "Connection".into(), "connection line removed".into(), Some(mid(k)));
                }
            }
        }
    }
    // wire numbers, per conductor; marked where its first end is drawn (M19: a release of
    // wire numbers alone is documented on those sheets)
    fn by_pin<'a>(p: &Project, gates: &'a BTreeMap<Id, GateInst>, id: Id, pin: u32) -> Option<&'a GateInst> {
        gates.values().find(|g| {
            g.device == id
                && g.sheet.is_some()
                && p.gate_def(g).map(|(_, gd, _)| gd.map.iter().any(|&(_, q)| q == pin)).unwrap_or(false)
        })
    }
    fn any_placed<'a>(gates: &'a BTreeMap<Id, GateInst>, id: Id) -> Option<&'a GateInst> {
        gates.values().find(|g| g.device == id && g.sheet.is_some())
    }
    let end_at = |ends: &[WireEnd; 2]| -> (Option<Id>, Option<[f32; 2]>) {
        for (id, pin) in ends {
            if *pin == u32::MAX {
                // id is the first wire segment of a connection with no device at all; when it
                // is gone already, the release compared with still has it
                for (nodes, wires) in [(&p.nodes, &p.wires), (&old.nodes, &old.wires)] {
                    if let Some((w, n)) = wires.get(id).and_then(|w| Some((w, nodes.get(&w.a)?))) {
                        return (Some(w.sheet), Some([n.x, n.y]));
                    }
                }
            } else {
                // the gate whose definition maps this pin: on a multi-gate device the pin's own
                // gate (possibly on another sheet), not the device's first placed one
                if let Some(g) = by_pin(p, &p.gates, *id, *pin)
                    .or_else(|| by_pin(p, &old.gates, *id, *pin))
                    .or_else(|| any_placed(&p.gates, *id))
                    .or_else(|| any_placed(&old.gates, *id))
                {
                    return (g.sheet, Some([g.x, g.y]));
                }
            }
        }
        (None, None)
    };
    let was_no: BTreeMap<_, &str> = old.wire_numbers.iter().map(|n| (n.ends, n.number.as_str())).collect();
    let now_no: BTreeMap<_, &str> = p.wire_numbers.iter().map(|n| (n.ends, n.number.as_str())).collect();
    for (k, n) in &now_no {
        let (sh, at) = end_at(k);
        match was_no.get(k) {
            Some(o) if o == n => {}
            Some(o) => push(sh, format!("Wire {n}"), format!("wire number '{o}' → '{n}'"), at),
            None => push(sh, format!("Wire {n}"), "wire numbered".into(), at),
        }
    }
    for (k, o) in &was_no {
        if !now_no.contains_key(k) {
            let (sh, at) = end_at(k);
            push(sh, format!("Wire {o}"), "wire number removed".into(), at);
        }
    }
    // texts and fields
    for t in p.texts.values() {
        match old.texts.get(&t.id) {
            None => push(Some(t.sheet), "Text".into(), format!("text '{}' added", t.text), Some([t.x, t.y])),
            Some(o) if o != t => {
                // say what changed: the words, the place, or just the style
                let what = if o.text != t.text {
                    format!("text '{}' → '{}'", o.text, t.text)
                } else if o.x != t.x || o.y != t.y {
                    "text moved".into()
                } else {
                    "text style changed".into()
                };
                push(Some(t.sheet), "Text".into(), what, Some([t.x, t.y]))
            }
            _ => {}
        }
    }
    for o in old.texts.values() {
        if !p.texts.contains_key(&o.id) && p.sheet(o.sheet).is_some() {
            push(Some(o.sheet), "Text".into(), format!("text '{}' deleted", o.text), Some([o.x, o.y]));
        }
    }
    for f in p.fields.values() {
        match old.fields.get(&f.id) {
            None => push(Some(f.sheet), "Field".into(), format!("field ={} +{} added", f.hla, f.loc), Some(f.lo)),
            Some(o) if o != f => {
                let what = if o.hla != f.hla || o.loc != f.loc {
                    format!("field changed to ={} +{}", f.hla, f.loc)
                } else if o.text != f.text {
                    format!("field text '{}' → '{}'", o.text, f.text)
                } else {
                    "field moved or restyled".into()
                };
                push(Some(f.sheet), "Field".into(), what, Some(f.lo))
            }
            _ => {}
        }
    }
    // a removed field is a change on its sheet (G28)
    for o in old.fields.values() {
        if !p.fields.contains_key(&o.id) && p.sheet(o.sheet).is_some() {
            push(Some(o.sheet), "Field".into(), format!("field ={} +{} deleted", o.hla, o.loc), Some(o.lo));
        }
    }
    for im in p.images.values() {
        match old.images.get(&im.id) {
            None => push(Some(im.sheet), "Image".into(), format!("image '{}' added", im.name), Some([im.x, im.y])),
            Some(o) if o != im => push(Some(im.sheet), "Image".into(), format!("image '{}' modified", im.name), Some([im.x, im.y])),
            _ => {}
        }
    }
    for o in old.images.values() {
        if !p.images.contains_key(&o.id) && p.sheet(o.sheet).is_some() {
            push(Some(o.sheet), "Image".into(), format!("image '{}' deleted", o.name), Some([o.x, o.y]));
        }
    }
    if old.full {
        // M19: shapes on sheets
        for sh in p.shapes.values() {
            let at = sh.pts.first().copied();
            match old.shapes.get(&sh.id) {
                None => push(Some(sh.sheet), "Graphic".into(), "graphic added".into(), at),
                Some(o) if o != sh => push(Some(sh.sheet), "Graphic".into(), "graphic modified".into(), at),
                _ => {}
            }
        }
        for o in old.shapes.values() {
            if !p.shapes.contains_key(&o.id) && p.sheet(o.sheet).is_some() {
                push(Some(o.sheet), "Graphic".into(), "graphic deleted".into(), o.pts.first().copied());
            }
        }
        // cables, terminal strips and mounting plates (no place on a sheet)
        for (id, c) in &p.cables {
            match old.cables.get(id) {
                None => push(None, format!("Cable {}", c.name), "cable added".into(), None),
                Some(o) if o != c => push(None, format!("Cable {}", c.name), "cable changed".into(), None),
                _ => {}
            }
        }
        for (id, o) in &old.cables {
            if !p.cables.contains_key(id) {
                push(None, format!("Cable {}", o.name), "cable deleted".into(), None);
            }
        }
        for (id, t) in &p.strips {
            match old.strips.get(id) {
                None => push(None, format!("Strip {}", t.name), "terminal strip added".into(), None),
                Some(o) if o != t => push(None, format!("Strip {}", t.name), "terminal strip changed".into(), None),
                _ => {}
            }
        }
        for (id, o) in &old.strips {
            if !p.strips.contains_key(id) {
                push(None, format!("Strip {}", o.name), "terminal strip deleted".into(), None);
            }
        }
        for pl in &p.plates {
            match old.plates.iter().find(|o| o.loc == pl.loc) {
                None => push(None, format!("Plate +{}", pl.loc), "mounting plate added".into(), None),
                Some(o) if o != pl => push(None, format!("Plate +{}", pl.loc), "mounting plate changed".into(), None),
                _ => {}
            }
        }
        for o in &old.plates {
            if !p.plates.iter().any(|pl| pl.loc == o.loc) {
                push(None, format!("Plate +{}", o.loc), "mounting plate deleted".into(), None);
            }
        }
    }
    out
}

/// What the user enters for a release.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReleaseInput {
    pub index: String,
    /// The release date as the user gives it; empty means today.
    pub date: String,
    pub text: String,
    pub user: String,
    pub checked: String,
    pub approved: String,
}

/// The code after `s`: its last run of digits counts up keeping its width (`P01` → `P02`,
/// `1.9` → `1.10`), else its trailing letters count up in alphabetical order (`A` → `B`,
/// `Z` → `AA`, `AZ` → `BA`, `Rev-Z` → `Rev-AA`, keeping their case); empty if it has neither
/// or the digit counter would overflow its width.
pub fn next_code(s: &str) -> String {
    let s = s.trim();
    let c: Vec<char> = s.chars().collect();
    if let Some(end) = c.iter().rposition(|x| x.is_ascii_digit()) {
        let start = c[..end].iter().rposition(|x| !x.is_ascii_digit()).map(|i| i + 1).unwrap_or(0);
        let digits: String = c[start..=end].iter().collect();
        // more digits than u64 holds: no suggestion rather than one that wraps round
        let Some(n) = digits.parse::<u64>().ok().and_then(|n| n.checked_add(1)) else {
            return String::new();
        };
        let head: String = c[..start].iter().collect();
        let tail: String = c[end + 1..].iter().collect();
        return format!("{head}{n:0w$}{tail}", w = digits.len());
    }
    if let Some(i) = c.iter().rposition(|x| x.is_ascii_alphabetic()) {
        // the run of letters ending at the last one counts up as one: A..Z, then AA, AB, …
        let start = c[..i].iter().rposition(|x| !x.is_ascii_alphabetic()).map(|j| j + 1).unwrap_or(0);
        let lower = c[start..=i].iter().any(|x| x.is_ascii_lowercase());
        let mut run: Vec<char> = c[start..=i].iter().map(|x| x.to_ascii_uppercase()).collect();
        let mut carry = true;
        for x in run.iter_mut().rev() {
            if !carry {
                break;
            }
            if *x == 'Z' {
                *x = 'A';
            } else {
                *x = (*x as u8 + 1) as char;
                carry = false;
            }
        }
        if carry {
            run.insert(0, 'A');
        }
        let head: String = c[..start].iter().collect();
        let tail: String = c[i + 1..].iter().collect();
        let letters: String = run.iter().collect();
        let letters = if lower { letters.to_ascii_lowercase() } else { letters };
        return format!("{head}{letters}{tail}");
    }
    String::new()
}

/// `v.r` read from an index of the default scheme.
fn version_revision(s: &str) -> Option<(u32, u32)> {
    let (v, r) = s.trim().split_once('.')?;
    Some((v.parse().ok()?, r.parse().ok()?))
}

impl Project {
    pub fn last_release(&self) -> Option<&Revision> {
        self.revisions.last()
    }

    /// What changed since the last release (every kind, listed or not); empty without a
    /// release. A modification release needs at least one.
    pub fn changes_since_release(&self) -> Vec<Change> {
        self.last_release().map(|l| compare(self, &l.snapshot)).unwrap_or_default()
    }

    /// The index the release dialog offers: after a `v.r` index the next version (project
    /// release) or revision (modification release); after a code of the user's its next code
    /// (`P01` → `P02`); `1.0` for the first release. The user may type any other.
    pub fn suggest_index(&self, kind: ReleaseKind) -> String {
        let Some(last) = self.revisions.last() else { return "1.0".into() };
        let idx = last.index();
        let s = match (version_revision(&idx), kind) {
            (Some((v, _)), ReleaseKind::Project) => format!("{}.0", v + 1),
            (Some((v, r)), ReleaseKind::Modification) => format!("{v}.{}", r + 1),
            (None, _) => next_code(&idx),
        };
        if s.is_empty() || self.index_taken(&s) {
            String::new()
        } else {
            s
        }
    }

    /// Whether a release already uses this index (letter case ignored).
    pub fn index_taken(&self, index: &str) -> bool {
        let i = index.trim();
        self.revisions.iter().any(|r| r.index().eq_ignore_ascii_case(i))
    }

    /// Why a release with this index cannot be made, if it cannot.
    pub fn release_refusal(&self, kind: ReleaseKind, index: &str) -> Option<String> {
        let i = index.trim();
        if kind == ReleaseKind::Modification && self.revisions.is_empty() {
            Some("A modification release needs an earlier project release".into())
        } else if i.is_empty() {
            Some("Enter an index for the release".into())
        } else if self.index_taken(i) {
            Some(format!("Index {i} is already used by an earlier release"))
        } else {
            None
        }
    }

    /// Release the project under the suggested index (see [`Project::release_as`]). The
    /// suggestion can be empty or taken (the user's codes need not run in order), which
    /// `release_as` refuses — nothing changes then.
    pub fn release(&mut self, kind: ReleaseKind, text: &str, user: &str) -> Result<(String, usize), String> {
        let a = |k: &str| self.attributes.get(k).cloned().unwrap_or_default();
        let input = ReleaseInput { index: self.suggest_index(kind), date: today(), text: text.into(), user: user.into(), checked: a("Checked by"), approved: a("Approved by") };
        self.release_as(kind, &input)
    }

    /// Release the project under the user's index. Returns the index and the number of changes
    /// listed, or why it was refused (nothing changes then).
    pub fn release_as(&mut self, kind: ReleaseKind, input: &ReleaseInput) -> Result<(String, usize), String> {
        if let Some(why) = self.release_refusal(kind, &input.index) {
            return Err(why);
        }
        // terminal strips follow their terminals; bring them in step first, so the archived
        // state holds them and a later edit (which syncs them in the app) is no "strip added"
        self.sync_strips();
        let index = input.index.trim().to_string();
        // the counters follow the index where it is v.r, else count on from the last release
        let (v, r) = self.revisions.last().map(|x| (x.version, x.revision)).unwrap_or((0, 0));
        let (version, revision) = version_revision(&index).unwrap_or(match kind {
            ReleaseKind::Project => (v + 1, 0),
            ReleaseKind::Modification => (v.max(1), r + 1),
        });
        let changes = match self.revisions.last() {
            Some(last) => compare(self, &last.snapshot),
            None => vec![],
        };
        // every change is archived; the marks, the sheets documented and the count follow the
        // categories the user lists
        let listed: Vec<Change> = changes.iter().filter(|c| self.lists_change(c)).cloned().collect();
        let mut sheets: Vec<Id> = listed.iter().filter_map(|c| c.sheet).collect();
        sheets.sort();
        sheets.dedup();
        match kind {
            ReleaseKind::Project => self.change_marks.clear(),
            ReleaseKind::Modification => {
                // previous marks are replaced by this release's, or kept beside them
                let mut marks: Vec<ChangeMark> = if self.settings.rev_keep_clouds { std::mem::take(&mut self.change_marks) } else { vec![] };
                self.change_marks.clear();
                if let Some(last) = self.revisions.last() {
                    for c in &listed {
                        let (Some(s), Some(at)) = (c.sheet, c.at) else { continue };
                        marks.push(ChangeMark { sheet: s, at, index: index.clone(), area: change_area(self, &last.snapshot, c) });
                    }
                }
                self.change_marks = merge_clouds(marks);
            }
        }
        let n = listed.len();
        let rev = Revision {
            version,
            revision,
            code: index.clone(),
            kind,
            text: input.text.trim().to_string(),
            date: if input.date.trim().is_empty() { today() } else { input.date.trim().to_string() },
            user: input.user.trim().to_string(),
            checked: input.checked.trim().to_string(),
            approved: input.approved.trim().to_string(),
            sheets: if kind == ReleaseKind::Project { self.sheets.iter().map(|s| s.id).collect() } else { sheets },
            changes,
            snapshot: Snapshot::of(self),
        };
        std::sync::Arc::make_mut(&mut self.revisions).push(rev);
        self.touch();
        Ok((index, n))
    }

    /// The modification releases made since the last project release (what Delete
    /// Modification Information removes).
    pub fn pending_modifications(&self) -> usize {
        self.revisions.iter().rev().take_while(|r| r.kind == ReleaseKind::Modification).count()
    }

    /// Delete modification information: removes the change marks and the modification releases
    /// made since the last project release; those issued before it stay in the history.
    /// Returns (marks removed, releases removed).
    pub fn delete_modification_info(&mut self) -> (usize, usize) {
        let marks = self.change_marks.len();
        self.change_marks.clear();
        let revs = self.pending_modifications();
        let keep = self.revisions.len() - revs;
        std::sync::Arc::make_mut(&mut self.revisions).truncate(keep);
        if marks + revs > 0 {
            self.touch();
        }
        (marks, revs)
    }

    /// Clear all releases: removes every release and change mark, and the Modification list
    /// sheets (nothing is left to list). Returns the releases removed.
    pub fn clear_releases(&mut self) -> usize {
        let n = self.revisions.len();
        std::sync::Arc::make_mut(&mut self.revisions).clear();
        self.change_marks.clear();
        let lists: Vec<Id> = self.sheets.iter().filter(|s| s.report == Some(crate::model::ReportKind::Changes)).map(|s| s.id).collect();
        for id in &lists {
            self.clear_sheet_content(*id);
        }
        self.sheets.retain(|s| !lists.contains(&s.id));
        self.report_data.remove(&crate::model::ReportKind::Changes);
        self.touch();
        n
    }

    /// Whether release `r` is documented on `sheet`: the sheets it issued, and always the
    /// Modification list pages, which list every release.
    pub fn release_documents(&self, r: &Revision, sheet: &Sheet) -> bool {
        r.applies_to(sheet.id) || sheet.report == Some(crate::model::ReportKind::Changes)
    }

    /// Releases documented on a sheet, newest first, ending with the sheet's original issue.
    /// Each row: index, text, date, name, checked by, approved by. A sheet no release covers
    /// shows its own first issue; without any release there are no rows.
    pub fn sheet_history(&self, sheet: &Sheet) -> Vec<[String; 6]> {
        let mut v: Vec<[String; 6]> = self
            .revisions
            .iter()
            .rev()
            .filter(|r| self.release_documents(r, sheet))
            .map(|r| [r.index(), r.text.clone(), r.date.clone(), r.user.clone(), r.checked.clone(), r.approved.clone()])
            .collect();
        // with no release at all (a new project, or after Clear All Releases) the revision rows
        // stay empty; a sheet created after the releases shows its own first issue
        if v.is_empty() && !self.revisions.is_empty() {
            let a = |k: &str| self.attributes.get(k).cloned().unwrap_or_default();
            v.push([sheet.issue.clone(), String::new(), sheet.date.clone(), sheet.drawn_by.clone(), a("Checked by"), a("Approved by")]);
        }
        v
    }
}
