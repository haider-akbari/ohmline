//! Revision management, following the reference's release workflow:
//!
//! * **Project release** – the project gets a new index (version + 1, revision 0), all change
//!   marks are removed, the release is written into every sheet's title block and the current
//!   state is archived.
//! * **Modification release** – the project gets a new index (revision + 1); the state is compared
//!   object by object with the last release, changed objects get change marks (a triangle with the
//!   index), the release is written into the title block of the changed sheets only, and the
//!   changes are listed (Modification list report sheets).
//! * **Free comparison** – lists what changed since the last release without releasing.
//! * **Delete modification information** – removes the change marks and the modification
//!   releases, so the project is back at its last project release.
//! * **Clear all releases** – removes every release and change mark (no revision history).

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
    pub version: u32,
    pub revision: u32,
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

impl Revision {
    pub fn index(&self) -> String {
        format!("{}.{}", self.version, self.revision)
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
        let mut diffs = vec![];
        if o.name != d.name || o.hla != d.hla || o.loc != d.loc {
            diffs.push(format!("designation {} → {}", p.designation(o), p.designation(d)));
        }
        if o.component != d.component || o.comp_version != d.comp_version {
            diffs.push(format!("component {} → {}", o.component, d.component));
        }
        if o.function != d.function {
            diffs.push(format!("function '{}' → '{}'", o.function, d.function));
        }
        if o.attributes != d.attributes {
            diffs.push("attributes changed".into());
        }
        if o.pin_names != d.pin_names {
            diffs.push("pin/terminal numbers changed".into());
        }
        if o.strip_order != d.strip_order {
            diffs.push("terminal strip order changed".into());
        }
        if diffs.is_empty() {
            continue;
        }
        let placed: Vec<&GateInst> = p.gates.values().filter(|g| g.device == *id && g.sheet.is_some()).collect();
        if placed.is_empty() {
            push(None, p.designation(d), diffs.join("; "), None);
        }
        for g in placed {
            push(g.sheet, p.designation(d), diffs.join("; "), Some([g.x, g.y]));
        }
    }
    for (id, d) in &p.devices {
        if !old.devices.contains_key(id) && !p.gates.values().any(|g| g.device == *id && g.sheet.is_some()) {
            push(None, p.designation(d), "device added (not placed)".into(), None);
        }
    }
    for (id, o) in &old.devices {
        if !p.devices.contains_key(id) && !old.gates.values().any(|g| g.device == *id && g.sheet.is_some()) {
            push(None, p.designation(o), "device deleted".into(), None);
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
    // connections, by geometry per sheet
    let mut sheets: BTreeSet<Id> = p.wires.values().map(|w| w.sheet).collect();
    sheets.extend(old.wires.values().map(|w| w.sheet));
    for sid in sheets {
        if p.sheet(sid).is_none() {
            continue;
        }
        let now: BTreeMap<_, &Wire> = p.wires.values().filter(|w| w.sheet == sid).filter_map(|w| Some((seg_key(&p.nodes, w)?, w))).collect();
        let was: BTreeMap<_, &Wire> = old.wires.values().filter(|w| w.sheet == sid).filter_map(|w| Some((seg_key(&old.nodes, w)?, w))).collect();
        let mid = |k: &(i64, i64, i64, i64)| [(k.0 + k.2) as f32 / 20.0, (k.1 + k.3) as f32 / 20.0];
        for (k, w) in &now {
            match was.get(k) {
                None => push(Some(sid), "Connection".into(), "connection line added".into(), Some(mid(k))),
                Some(o) => {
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
        }
        for k in was.keys() {
            if !now.contains_key(k) {
                push(Some(sid), "Connection".into(), "connection line removed".into(), Some(mid(k)));
            }
        }
    }
    // wire numbers, per conductor; marked where its first end is drawn (M19: a release of
    // wire numbers alone is documented on those sheets)
    let end_at = |ends: &[WireEnd; 2]| -> (Option<Id>, Option<[f32; 2]>) {
        for (id, pin) in ends {
            if *pin == u32::MAX {
                if let Some((w, n)) = p.wires.get(id).and_then(|w| Some((w, p.nodes.get(&w.a)?))) {
                    return (Some(w.sheet), Some([n.x, n.y]));
                }
            } else if let Some(g) = p.gates.values().find(|g| g.device == *id && g.sheet.is_some()) {
                return (g.sheet, Some([g.x, g.y]));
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
            Some(o) if o != t => push(Some(t.sheet), "Text".into(), format!("text '{}' → '{}'", o.text, t.text), Some([t.x, t.y])),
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
            Some(o) if o != f => push(Some(f.sheet), "Field".into(), format!("field changed to ={} +{}", f.hla, f.loc), Some(f.lo)),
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

impl Project {
    pub fn last_release(&self) -> Option<&Revision> {
        self.revisions.last()
    }

    /// Release the project. Returns the new index and the number of changes found.
    pub fn release(&mut self, kind: ReleaseKind, text: &str, user: &str) -> (String, usize) {
        let (v, r) = self.revisions.last().map(|x| (x.version, x.revision)).unwrap_or((0, 0));
        let (version, revision) = match kind {
            ReleaseKind::Project => (v + 1, 0),
            ReleaseKind::Modification => (v.max(1), if self.revisions.is_empty() { 0 } else { r + 1 }),
        };
        let index = format!("{version}.{revision}");
        let changes = match self.revisions.last() {
            Some(last) => compare(self, &last.snapshot),
            None => vec![],
        };
        let mut sheets: Vec<Id> = changes.iter().filter_map(|c| c.sheet).collect();
        sheets.sort();
        sheets.dedup();
        match kind {
            ReleaseKind::Project => self.change_marks.clear(),
            ReleaseKind::Modification => {
                // previous marks are replaced by this release's
                self.change_marks.clear();
                let mut marks: Vec<ChangeMark> = vec![];
                for c in &changes {
                    let (Some(s), Some(at)) = (c.sheet, c.at) else { continue };
                    if marks.iter().any(|m| m.sheet == s && (m.at[0] - at[0]).abs() < 8.0 && (m.at[1] - at[1]).abs() < 8.0) {
                        continue;
                    }
                    marks.push(ChangeMark { sheet: s, at, index: index.clone() });
                }
                self.change_marks = marks;
            }
        }
        let n = changes.len();
        let rev = Revision {
            version,
            revision,
            kind,
            text: text.to_string(),
            date: today(),
            user: user.to_string(),
            checked: self.attributes.get("Checked by").cloned().unwrap_or_default(),
            approved: self.attributes.get("Approved by").cloned().unwrap_or_default(),
            sheets: if kind == ReleaseKind::Project { self.sheets.iter().map(|s| s.id).collect() } else { sheets },
            changes,
            snapshot: Snapshot::of(self),
        };
        self.revisions.push(rev);
        self.touch();
        (index, n)
    }

    /// Delete modification information: removes the change marks and every modification release,
    /// keeping only project releases. Returns (marks removed, releases removed).
    pub fn delete_modification_info(&mut self) -> (usize, usize) {
        let marks = self.change_marks.len();
        self.change_marks.clear();
        let before = self.revisions.len();
        self.revisions.retain(|r| r.kind == ReleaseKind::Project);
        let revs = before - self.revisions.len();
        if marks + revs > 0 {
            self.touch();
        }
        (marks, revs)
    }

    /// Clear all releases: removes every release and change mark. Returns the releases removed.
    pub fn clear_releases(&mut self) -> usize {
        let n = self.revisions.len();
        self.revisions.clear();
        self.change_marks.clear();
        self.touch();
        n
    }

    /// Releases documented on a sheet, newest first, ending with the sheet's original issue.
    /// Each row: index, text, date, name, checked by, approved by. Without any release the
    /// sheet's own first issue is shown.
    pub fn sheet_history(&self, sheet: &Sheet) -> Vec<[String; 6]> {
        let mut v: Vec<[String; 6]> = self
            .revisions
            .iter()
            .rev()
            .filter(|r| r.applies_to(sheet.id))
            .map(|r| [r.index(), r.text.clone(), r.date.clone(), r.user.clone(), r.checked.clone(), r.approved.clone()])
            .collect();
        if v.is_empty() {
            let a = |k: &str| self.attributes.get(k).cloned().unwrap_or_default();
            v.push([sheet.issue.clone(), String::new(), sheet.date.clone(), sheet.drawn_by.clone(), a("Checked by"), a("Approved by")]);
        }
        v
    }
}
