//! User-defined hierarchy of the project trees (Tree Control Properties), after E³'s
//! Tree Control Properties ▸ Sorting: a tree either uses the given structure (=HLA ▸ +LOC, or
//! flat) or is sorted by up to five keys (=, +, sheet code, letter code, manufacturer, any
//! attribute …), each level in ascending or descending order.
//!
//! Folders of a sorted tree are a summary of the objects below them: renaming and dropping act
//! on folders of the given structure only (as in E³, where "not all commands can be executed"
//! in sorted trees).

use crate::engine::Derived;
use crate::model::*;
use crate::reports::natural_key;

/// At most this many levels (E³: 1.–5. Key).
pub const MAX_LEVELS: usize = 5;

/// The keys a tree of `kind` can be sorted by (attribute keys are added from the project).
pub fn keys_for(kind: TreeKind) -> Vec<TreeKey> {
    use TreeKey::*;
    match kind {
        TreeKind::Sheets => vec![Hla, Loc, SheetCode, DocKind, Characteristic, SheetType],
        TreeKind::Devices => vec![Hla, Loc, LetterCode, CompKind, Class, Manufacturer, PartNumber, Function, ProjectOption],
        TreeKind::Signals => vec![SignalPrefix, SignalKind, Hla, Loc, SignalSheet],
    }
}

/// Attribute keys a tree of `kind` can use: the attribute names the project's sheets or
/// devices (and their components) carry.
pub fn attr_keys(p: &Project, kind: TreeKind) -> Vec<TreeKey> {
    let mut names: Vec<String> = vec![];
    match kind {
        TreeKind::Sheets => {
            for v in p.sheet_attrs.values() {
                names.extend(v.iter().map(|a| a.name.clone()));
            }
            names.sort();
            names.dedup();
            names.into_iter().map(TreeKey::SheetAttr).collect()
        }
        TreeKind::Devices => {
            for d in p.devices.values() {
                names.extend(d.attributes.keys().cloned());
                if let Some(c) = p.device_comp(d) {
                    names.extend(c.attributes.keys().cloned());
                }
            }
            names.sort();
            names.dedup();
            names.into_iter().map(TreeKey::DevAttr).collect()
        }
        TreeKind::Signals => vec![],
    }
}

impl TreeKey {
    pub fn label(&self) -> String {
        use TreeKey::*;
        match self {
            Hla => "Higher level assignment (=)".into(),
            Loc => "Location (+)".into(),
            SheetCode => "Sheet code (document)".into(),
            DocKind => "Kind of document".into(),
            Characteristic => "Characteristic".into(),
            SheetType => "Sheet type".into(),
            SheetAttr(n) => format!("Sheet attribute: {n}"),
            LetterCode => "Letter code (-K, -Q …)".into(),
            CompKind => "Component type".into(),
            Manufacturer => "Manufacturer".into(),
            PartNumber => "Article number".into(),
            Class => "Component class".into(),
            Function => "Function".into(),
            ProjectOption => "Project option".into(),
            DevAttr(n) => format!("Device attribute: {n}"),
            SignalPrefix => "Signal name prefix (L of L1)".into(),
            SignalKind => "Named / numbered signal".into(),
            SignalSheet => "First sheet".into(),
        }
    }
}

/// The value of `key` for a sheet ("" when it has none).
pub fn sheet_value(p: &Project, s: &Sheet, key: &TreeKey) -> String {
    use TreeKey::*;
    match key {
        Hla => s.hla.clone(),
        Loc => s.loc.clone(),
        SheetCode => s.document_no(),
        DocKind => s.kind_of_document(),
        Characteristic => s.characteristic.clone(),
        SheetType => match (s.report, s.doc_type) {
            (Some(_), _) => "Lists".into(),
            (None, DocType::Cover) => "Cover sheets".into(),
            _ => "Schematics".into(),
        },
        SheetAttr(n) => p.sheet_attrs.get(&s.id).and_then(|v| v.iter().find(|a| &a.name == n)).map(|a| a.value.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// The value of `key` for a device ("" when it has none).
pub fn device_value(p: &Project, d: &Device, key: &TreeKey) -> String {
    use TreeKey::*;
    let c = p.device_comp(d);
    match key {
        Hla => d.hla.clone(),
        Loc => d.loc.clone(),
        LetterCode => {
            let l: String = d.name.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
            if l.is_empty() { c.map(|c| c.letter_code.clone()).unwrap_or_default() } else { l.to_uppercase() }
        }
        CompKind => c.map(|c| format!("{:?}", c.kind)).unwrap_or_default(),
        Manufacturer => c.map(|c| c.supplier.clone()).unwrap_or_default(),
        PartNumber => c.map(|c| c.part_number.clone()).unwrap_or_default(),
        Class => c.and_then(|c| c.class_path.first().cloned()).unwrap_or_default(),
        Function => d.function.clone(),
        ProjectOption => d.option.clone(),
        DevAttr(n) => d.attributes.get(n).cloned().or_else(|| c.and_then(|c| c.attributes.get(n).cloned())).unwrap_or_default(),
        _ => String::new(),
    }
}

/// The value of `key` for signal (potential) `k`: its sheet-bound keys come from the first
/// sheet it appears on.
pub fn signal_value(p: &Project, d: &Derived, k: usize, key: &TreeKey) -> String {
    use TreeKey::*;
    let Some(pot) = d.potentials.get(k) else { return String::new() };
    let first = pot.pins.iter().filter_map(|i| d.pins.get(*i)).map(|pp| pp.sheet).min_by_key(|s| p.sheet_index(*s));
    let sheet = first.and_then(|s| p.sheet(s));
    match key {
        SignalPrefix => {
            let pre: String = pot.signal.chars().take_while(|c| !c.is_ascii_digit()).collect();
            if pre.is_empty() { "0–9".into() } else { pre }
        }
        SignalKind => if pot.user { "Named signals".into() } else { "Numbered signals".into() },
        Hla => sheet.map(|s| s.hla.clone()).unwrap_or_default(),
        Loc => sheet.map(|s| s.loc.clone()).unwrap_or_default(),
        SignalSheet => sheet.map(|s| s.name.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// A folder's text: = / + / - before an assignment, location or letter code.
pub fn folder_label(st: &Settings, key: &TreeKey, value: &str) -> String {
    match key {
        TreeKey::Hla => format!("{}{value}", st.sep_hla),
        TreeKey::Loc => format!("{}{value}", st.sep_loc),
        TreeKey::LetterCode => format!("{}{value}", st.sep_dev),
        _ => value.to_string(),
    }
}

/// A folder of a sorted tree: its value at its level, its sub-folders and the objects that
/// end there.
#[derive(Clone, Debug, PartialEq)]
pub struct Group<T> {
    /// the level this folder is on (0 = outermost); the root has none
    pub level: usize,
    pub value: String,
    /// the values of this folder and the folders above it, outermost first
    pub path: Vec<String>,
    pub groups: Vec<Group<T>>,
    pub items: Vec<T>,
}

/// Sort `items` (each with its value per level) into folders, level by level. An object with
/// no value at a level skips it and goes on to the next level in the same folder (a sheet
/// without = still goes into its sheet code's folder); folders are in natural order (ascending
/// or descending per level) and come before the objects, which keep their order. `path` has
/// one entry per level down to the folder's own, "" for a level skipped.
pub fn group<T: Clone>(items: &[(T, Vec<String>)], levels: &[TreeLevel]) -> Group<T> {
    fn fill<T: Clone>(g: &mut Group<T>, items: &[(T, Vec<String>)], levels: &[TreeLevel], level: usize, path: &[String]) {
        if level >= levels.len() {
            g.items.extend(items.iter().map(|x| x.0.clone()));
            return;
        }
        let val = |x: &(T, Vec<String>)| x.1.get(level).cloned().unwrap_or_default();
        let mut values: Vec<String> = vec![];
        let mut rest: Vec<(T, Vec<String>)> = vec![];
        for x in items {
            let v = val(x);
            if v.is_empty() {
                rest.push(x.clone());
            } else if !values.contains(&v) {
                values.push(v);
            }
        }
        values.sort_by(|a, b| natural_key(a).cmp(&natural_key(b)));
        if levels[level].desc {
            values.reverse();
        }
        for v in values {
            let sub: Vec<(T, Vec<String>)> = items.iter().filter(|x| val(x) == v).cloned().collect();
            let mut p = path.to_vec();
            p.push(v.clone());
            let mut f = Group { level, value: v, path: p.clone(), groups: vec![], items: vec![] };
            fill(&mut f, &sub, levels, level + 1, &p);
            g.groups.push(f);
        }
        if !rest.is_empty() {
            let mut p = path.to_vec();
            p.push(String::new());
            fill(g, &rest, levels, level + 1, &p);
        }
    }
    let mut root = Group { level: 0, value: String::new(), path: vec![], groups: vec![], items: vec![] };
    fill(&mut root, items, levels, 0, &[]);
    root
}

/// Ready-made hierarchies for a tree (Tree Control Properties ▸ Presets).
pub fn presets(kind: TreeKind) -> Vec<(&'static str, Vec<TreeLevel>)> {
    use TreeKey::*;
    let l = |v: &[TreeKey]| v.iter().map(|k| TreeLevel { key: k.clone(), desc: false }).collect::<Vec<_>>();
    match kind {
        TreeKind::Sheets => vec![
            ("=HLA ▸ sheet code (DACI)", l(&[Hla, SheetCode])),
            ("=HLA ▸ +LOC", l(&[Hla, Loc])),
            ("=HLA ▸ +LOC ▸ sheet code", l(&[Hla, Loc, SheetCode])),
            ("Kind of document ▸ sheet code", l(&[DocKind, SheetCode])),
            ("Sheet type", l(&[SheetType])),
        ],
        TreeKind::Devices => vec![
            ("=HLA ▸ +LOC ▸ letter code", l(&[Hla, Loc, LetterCode])),
            ("Letter code", l(&[LetterCode])),
            ("+LOC ▸ letter code", l(&[Loc, LetterCode])),
            ("Manufacturer ▸ article number", l(&[Manufacturer, PartNumber])),
            ("Component type ▸ letter code", l(&[CompKind, LetterCode])),
        ],
        TreeKind::Signals => vec![
            ("Signal name prefix", l(&[SignalPrefix])),
            ("Named / numbered ▸ prefix", l(&[SignalKind, SignalPrefix])),
            ("=HLA ▸ signal name prefix", l(&[Hla, SignalPrefix])),
        ],
    }
}

/// A device is placed when one of its symbols is on a sheet.
pub fn device_placed(p: &Project, id: Id) -> bool {
    p.gates.values().any(|g| g.device == id && g.sheet.is_some())
}

/// Whether the Devices tree lists device `id` under `pl`.
pub fn placement_shows(p: &Project, id: Id, pl: TreePlacement) -> bool {
    match pl {
        TreePlacement::All => true,
        TreePlacement::Placed => device_placed(p, id),
        TreePlacement::Unplaced => !device_placed(p, id),
    }
}

/// The info column's choices for devices: "" (nothing), the built-in ones, then attributes.
pub const INFO_BUILTIN: [&str; 4] = ["Article number", "Description", "Function", "Manufacturer"];

/// What the Devices tree's info column shows for a device.
pub fn info_value(p: &Project, d: &Device, info: &str) -> String {
    let c = p.device_comp(d);
    match info {
        "" => String::new(),
        "Article number" => c.map(|c| c.part_number.clone()).unwrap_or_default(),
        "Description" => c.map(|c| c.description.clone()).unwrap_or_default(),
        "Function" => d.function.clone(),
        "Manufacturer" => c.map(|c| c.supplier.clone()).unwrap_or_default(),
        n => device_value(p, d, &TreeKey::DevAttr(n.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lv(k: TreeKey, desc: bool) -> TreeLevel {
        TreeLevel { key: k, desc }
    }

    #[test]
    fn a_sorted_tree_groups_level_by_level_in_natural_order() {
        let items = vec![
            (1, vec!["E10".to_string(), "AC".to_string()]),
            (2, vec!["E2".to_string(), "AB".to_string()]),
            (3, vec!["E10".to_string(), "AB".to_string()]),
            (4, vec!["".to_string(), "X".to_string()]),
            (5, vec!["E2".to_string(), "".to_string()]),
        ];
        let g = group(&items, &[lv(TreeKey::Hla, false), lv(TreeKey::SheetCode, false)]);
        let names: Vec<&str> = g.groups.iter().map(|x| x.value.as_str()).collect();
        assert_eq!(names, ["E2", "E10", "X"], "E2 before E10; no = : straight into its sheet code's folder");
        assert!(g.items.is_empty());
        assert_eq!((g.groups[2].level, g.groups[2].path.clone(), g.groups[2].items.clone()), (1, vec!["".to_string(), "X".to_string()], vec![4]));
        assert_eq!(g.groups[0].items, vec![5], "no sheet code: right under =E2");
        assert_eq!(g.groups[1].groups.iter().map(|x| (x.value.clone(), x.items.clone())).collect::<Vec<_>>(), vec![("AB".to_string(), vec![3]), ("AC".to_string(), vec![1])]);
        assert_eq!(g.groups[1].groups[1].path, ["E10", "AC"]);
        // no value at any level: right under the project
        let g = group(&[(7, vec![String::new()])], &[lv(TreeKey::Hla, false)]);
        assert_eq!((g.groups.len(), g.items.clone()), (0, vec![7]));
        // descending
        let g = group(&items, &[lv(TreeKey::Hla, true)]);
        assert_eq!(g.groups.iter().map(|x| x.value.as_str()).collect::<Vec<_>>(), ["E10", "E2"]);
        assert_eq!(g.items, vec![4]);
    }

    #[test]
    fn tree_keys_read_sheets_devices_and_signals() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s = p.sheets.iter().find(|s| s.name == "TOC.1").unwrap().clone();
        assert_eq!(sheet_value(&p, &s, &TreeKey::SheetCode), "TOC");
        assert_eq!(sheet_value(&p, &s, &TreeKey::SheetType), "Lists");
        let k1 = p.devices.values().find(|d| d.name == "K1").unwrap().clone();
        assert_eq!(device_value(&p, &k1, &TreeKey::LetterCode), "K");
        assert!(!device_value(&p, &k1, &TreeKey::PartNumber).is_empty());
        p.devices.get_mut(&k1.id).unwrap().attributes.insert("Panel".into(), "MCC".into());
        assert!(attr_keys(&p, TreeKind::Devices).contains(&TreeKey::DevAttr("Panel".into())));
        assert_eq!(device_value(&p, &p.devices[&k1.id], &TreeKey::DevAttr("Panel".into())), "MCC");
        let d = crate::engine::compute(&p);
        let l1 = d.potentials.iter().position(|x| x.signal == "L1").unwrap();
        assert_eq!(signal_value(&p, &d, l1, &TreeKey::SignalPrefix), "L");
        assert_eq!(signal_value(&p, &d, l1, &TreeKey::SignalKind), "Named signals");
    }

    #[test]
    fn every_tree_preset_uses_keys_its_tree_offers() {
        for kind in [TreeKind::Sheets, TreeKind::Devices, TreeKind::Signals] {
            let keys = keys_for(kind);
            for (name, lv) in presets(kind) {
                assert!(!lv.is_empty() && lv.len() <= MAX_LEVELS, "{name}");
                assert!(lv.iter().all(|l| keys.contains(&l.key)), "{name} uses a key {kind:?} does not offer");
            }
        }
    }

    #[test]
    fn device_tree_placement_filter_splits_placed_and_unplaced() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let k1 = p.devices.values().find(|d| d.name == "K1").unwrap().id;
        assert!(placement_shows(&p, k1, TreePlacement::Placed));
        assert!(!placement_shows(&p, k1, TreePlacement::Unplaced));
        for g in p.gates.values_mut().filter(|g| g.device == k1) {
            g.sheet = None;
        }
        assert!(!placement_shows(&p, k1, TreePlacement::Placed));
        assert!(placement_shows(&p, k1, TreePlacement::Unplaced));
        assert!(placement_shows(&p, k1, TreePlacement::All));
    }

    #[test]
    fn tree_hierarchies_are_saved_with_the_project_and_old_projects_load() {
        let mut st = Settings::default();
        st.trees.devices.sort_by = true;
        st.trees.devices.levels = vec![lv(TreeKey::DevAttr("Panel".into()), true), lv(TreeKey::LetterCode, false)];
        st.trees.devices.placement = TreePlacement::Unplaced;
        st.trees.devices.info = "Manufacturer".into();
        let back: Settings = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
        assert!(back.trees == st.trees);
        let mut v = serde_json::to_value(&Settings::default()).unwrap();
        v.as_object_mut().unwrap().remove("trees");
        let old: Settings = serde_json::from_value(v).unwrap();
        assert!(!old.trees.sheets.sort_by && old.trees.devices.placement == TreePlacement::All);
    }
}
