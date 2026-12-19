//! Data for the list sheets laid out like the reference drawing: table of contents,
//! bill of material (one row per article and location) and terminal lists (one strip per page,
//! one column per terminal).

use crate::engine::Derived;
use crate::model::*;
use crate::reports::{natural_key, rows_per_page, table, ReachIndex};
use std::collections::BTreeMap;

pub const TOC_ROW_H: f32 = 5.05;
pub const BOM_ROW_H: f32 = 8.5;
/// Terminals per table half of a terminal plan page (two halves side by side); 40 rows
/// give each terminal half the height of the earlier 20.
pub const TERMS_PER_HALF: usize = 40;
pub const TERMS_PER_PAGE: usize = TERMS_PER_HALF * 2;

pub fn toc_rows_per_page(p: &Project) -> usize {
    (((p.frame.title_y() - 33.0 - 41.4) / TOC_ROW_H).round() as usize).max(1)
}

pub fn bom_rows_per_page(p: &Project) -> usize {
    let top = p.frame.area_lo()[1] + 4.5 + 13.0 + 2.5 + 7.5;
    let bottom = p.frame.title_y() - 4.5 - 8.5;
    (((bottom - top) / BOM_ROW_H).floor() as usize).max(1)
}

/// Bill of material rows: one row per article and location,
/// "(quantity) -A,-B", location, article number, manufacturer, description, HLA.
#[allow(dead_code)]
pub fn bom_sheet_rows(p: &Project) -> Vec<Vec<String>> {
    bom_rows_by_hla(p).into_iter().map(|r| r.1).collect()
}

/// One article of the parts list: a device (or a terminal strip with a part of its own).
/// Every parts list (the printed sheets in both layouts and the CSV / ASCII export) is built
/// from these, grouped by `key`, so they always count the same articles the same way.
pub struct BomItem {
    /// the device's name without =HLA / +LOC (`K1`)
    pub name: String,
    /// its full designation (`=A1+CAB-K1`)
    pub designation: String,
    pub hla: String,
    pub loc: String,
    /// what the parts list groups by: the article number, or the component where it has none
    pub key: String,
    pub part: String,
    pub supplier: String,
    pub description: String,
    pub price: f64,
    /// metres, for a cable (summed per row)
    pub length_m: f32,
}

/// The description of a parts-list row; a cable row adds the total length of its cables.
pub fn row_description(items: &[BomItem]) -> String {
    let len: f32 = items.iter().map(|i| i.length_m).sum();
    if len > 0.0 {
        format!("{} – {:.1} m", items[0].description, len)
    } else {
        items[0].description.clone()
    }
}

/// Group key of a component's article: its article number; a component without one stands
/// for itself (name and version), so two such components are never merged.
pub fn article_key(c: &ComponentDef) -> String {
    if c.part_number.trim().is_empty() {
        format!("\u{1}{}\u{1}{}", c.name, c.version)
    } else {
        c.part_number.trim().to_string()
    }
}

/// Every article the parts list holds, in no particular order. Devices whose component is
/// not in the project's library cannot be listed: the checks report them (`run_checks`).
pub fn bom_items(p: &Project) -> Vec<BomItem> {
    let mut out = vec![];
    for d in p.devices.values() {
        let Some(c) = p.device_comp(d) else { continue };
        if d.no_bom || c.kind == CompKind::SignalRef || c.is_symbolic() {
            continue;
        }
        out.push(BomItem {
            name: d.name.clone(),
            designation: p.designation(d),
            hla: d.hla.clone(),
            loc: d.loc.clone(),
            key: article_key(c),
            part: c.part_number.trim().to_string(),
            supplier: c.supplier.clone(),
            description: p.part_description(c),
            price: c.price,
            length_m: 0.0,
        });
    }
    // cables with an article of their own; their lengths add up in the description
    for c in p.cables.values().filter(|c| !c.part_number.trim().is_empty()) {
        out.push(BomItem {
            name: c.name.clone(),
            designation: crate::wiring::cable_designation(p, c),
            hla: c.hla.clone(),
            loc: c.loc.clone(),
            key: format!("{}\u{2}cable", c.part_number.trim()),
            part: c.part_number.trim().to_string(),
            supplier: c.supplier.clone(),
            description: {
                let d = p.tr(&c.description);
                if d.trim().is_empty() { c.kind.clone() } else { d }
            },
            price: 0.0,
            length_m: c.length_m.max(0.0),
        });
    }
    for st in p.strips.values().filter(|s| !s.part_number.trim().is_empty()) {
        out.push(BomItem {
            name: st.name.clone(),
            designation: p.strip_designation(st),
            hla: st.hla.clone(),
            loc: st.loc.clone(),
            key: st.part_number.trim().to_string(),
            part: st.part_number.trim().to_string(),
            supplier: st.supplier.clone(),
            description: p.tr(&st.description),
            price: 0.0,
            length_m: 0.0,
        });
    }
    out
}

/// Parts-list rows with the =HLA each belongs to. With reports per =HLA the rows come grouped
/// by =HLA (in natural order) so every =HLA can start its own page.
pub fn bom_rows_by_hla(p: &Project) -> Vec<(String, Vec<String>)> {
    if p.settings.bom_layout == BomLayout::Template {
        return bom_template_rows_hla(p);
    }
    // one row per article and place
    let mut groups: BTreeMap<(String, String, String), Vec<BomItem>> = BTreeMap::new();
    for it in bom_items(p) {
        groups.entry((it.loc.clone(), it.hla.clone(), it.key.clone())).or_default().push(it);
    }
    let mut rows: Vec<((String, u64, String), String, (String, u64, String), String, Vec<String>)> = vec![];
    let per_hla = p.settings.reports_per_hla;
    for ((loc, hla, _), mut items) in groups {
        items.sort_by_cached_key(|i| natural_key(&i.name));
        let mut names: Vec<String> = items.iter().map(|i| format!("{}{}", p.settings.sep_dev, i.name)).collect();
        names.sort_by_cached_key(|n| natural_key(n));
        names.dedup();
        let first = natural_key(names.first().map(|s| s.as_str()).unwrap_or(""));
        // one description for an article (`bom_conflicts` reports components that disagree)
        let it = &items[0];
        rows.push((
            if per_hla { natural_key(&hla) } else { natural_key("") },
            loc.clone(),
            first,
            hla.clone(),
            vec![
                format!("({}) {}", items.len(), names.join(",")),
                if loc.is_empty() { String::new() } else { format!("{}{}", p.settings.sep_loc, loc) },
                it.part.clone(),
                it.supplier.clone(),
                row_description(&items),
                if hla.is_empty() { String::new() } else { format!("{}{}", p.settings.sep_hla, hla) },
            ],
        ));
    }
    rows.sort_by(|a, b| (&a.0, &a.1, &a.2).cmp(&(&b.0, &b.1, &b.2)));
    rows.into_iter().map(|r| (r.3, r.4)).collect()
}

/// Articles whose components disagree on what the parts list shows once for them
/// (description, supplier or price): (article number, the designations involved).
pub fn bom_conflicts(p: &Project) -> Vec<(String, Vec<String>)> {
    let mut by_key: BTreeMap<String, Vec<BomItem>> = BTreeMap::new();
    for it in bom_items(p).into_iter().filter(|i| !i.part.is_empty()) {
        by_key.entry(it.key.clone()).or_default().push(it);
    }
    let mut out = vec![];
    for (key, items) in by_key {
        let a = &items[0];
        let differs = |b: &BomItem| b.description != a.description || b.supplier != a.supplier || (b.price - a.price).abs() > 1e-9;
        if let Some(b) = items.iter().find(|b| differs(b)) {
            out.push((key, vec![a.designation.clone(), b.designation.clone()]));
        }
    }
    out
}

/// G18 template "BOM_1": per =HLA +Location a two-cell header row `["#", "=A1 +CAB"]`, then
/// rows Pos, No., Article Number, Description, Manufacturer, Device designation (a device with
/// several symbols counts once).
#[allow(dead_code)]
pub fn bom_template_rows(p: &Project) -> Vec<Vec<String>> {
    bom_template_rows_hla(p).into_iter().map(|r| r.1).collect()
}

fn bom_template_rows_hla(p: &Project) -> Vec<(String, Vec<String>)> {
    // per =HLA +location, one row per article (the same grouping as every other parts list;
    // M23: strips with a part of their own are articles too)
    type Group = (String, String, BTreeMap<String, Vec<BomItem>>);
    let mut groups: BTreeMap<((String, u64, String), (String, u64, String)), Group> = BTreeMap::new();
    for it in bom_items(p) {
        groups
            .entry((natural_key(&it.hla), natural_key(&it.loc)))
            .or_insert_with(|| (it.hla.clone(), it.loc.clone(), BTreeMap::new()))
            .2
            .entry(it.key.clone())
            .or_default()
            .push(it);
    }
    let mut rows = vec![];
    let mut pos = 0;
    let mut last_hla: Option<String> = None;
    for (_, (hla, loc, arts)) in groups {
        // every =HLA's list starts again at position 1
        if p.settings.reports_per_hla && last_hla.as_ref() != Some(&hla) {
            pos = 0;
        }
        last_hla = Some(hla.clone());
        let mut head = String::new();
        if !hla.is_empty() {
            head += &format!("{}{}", p.settings.sep_hla, hla);
        }
        if !loc.is_empty() {
            if !head.is_empty() {
                head.push(' ');
            }
            head += &format!("{}{}", p.settings.sep_loc, loc);
        }
        rows.push((hla.clone(), vec!["#".into(), if head.is_empty() { "(no assignment / location)".into() } else { head }]));
        // (first name, names, article number, description, supplier)
        let mut list: Vec<(String, Vec<String>, String, String, String, usize)> = vec![];
        for (_, items) in arts {
            let mut names: Vec<String> = items.iter().map(|i| format!("{}{}", p.settings.sep_dev, i.name)).collect();
            names.sort_by_cached_key(|n| natural_key(n));
            // a terminal strip is listed once, as the strip; its terminals count in No.
            names.dedup();
            let first = names.first().cloned().unwrap_or_default();
            let it = &items[0];
            list.push((first, names, it.part.clone(), row_description(&items), it.supplier.clone(), items.len()));
        }
        list.sort_by_cached_key(|l| natural_key(&l.0));
        for (_, names, part, desc, supplier, qty) in list {
            pos += 1;
            rows.push((hla.clone(), vec![pos.to_string(), qty.to_string(), part, desc, supplier, names.join(", ")]));
        }
    }
    rows
}

/// One terminal entry of a terminal plan page.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TermCol {
    pub placement: String,
    pub internal: Vec<String>,
    pub external: Vec<String>,
    pub number: String,
    pub potential: String,
    /// True when this terminal shares its electrical potential with the next terminal on the page (G43).
    pub jumper_next: bool,
    /// The terminal's function, or else that of the device it leads out to.
    #[serde(default)]
    pub function: String,
    /// Core of each cable on the page landing here: (index into the page's cables, core).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub int_cores: Vec<(usize, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ext_cores: Vec<(usize, String)>,
    /// Electrical signal / potential name (distinct from wire/ferrule numbers).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signal: String,
    /// Ferrule / wire numbers on the internal (panel) side of the terminal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub int_ferrules: Vec<String>,
    /// Ferrule / wire numbers on the external (field) side of the terminal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ext_ferrules: Vec<String>,
    /// Wire colour / cross-section summary on the internal (panel) side (e.g. "BK 1.5").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub int_spec: String,
    /// Wire colour / cross-section summary on the external (field) side (e.g. "BK 1.5").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ext_spec: String,
    /// Terminal block article / part number (e.g. "TB-2.5-GY").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub part_number: String,
}

/// One parts-list page: rows `start .. start + len` of the list, all of one =HLA when the lists
/// are per =HLA.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BomPage {
    pub hla: String,
    pub start: usize,
    pub len: usize,
}

/// One terminal list page: a strip (or part of a long strip).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TermPage {
    pub strip: String,
    /// =HLA of the strip
    #[serde(default)]
    pub hla: String,
    pub cols: Vec<TermCol>,
    pub types: Vec<String>,
    /// Cables on the panel side and on the field side: (designation, type).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub int_cables: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ext_cables: Vec<(String, String)>,
    /// This page and the number of pages of the strip, the strip's terminal count.
    #[serde(default)]
    pub page_of: [u32; 3],
    /// Strip description / hardware summary when defined on the strip object.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub strip_desc: String,
}

/// A designation seen from a strip: its =HLA and +location are left out where they are the
/// strip's own (the terminal plan of =SD-X1 names =SD-K1 just -K1).
pub fn relative_to(p: &Project, label: &str, hla: &str, loc: &str) -> String {
    let s = &p.settings;
    let mut out = label;
    let cut = |t: &str, pre: &str| -> Option<usize> {
        if pre.len() > 1 && t.starts_with(pre) && !t[pre.len()..].chars().next().map(|c| c.is_alphanumeric()).unwrap_or(false) {
            Some(pre.len())
        } else {
            None
        }
    };
    if !hla.is_empty() {
        if let Some(n) = cut(out, &format!("{}{}", s.sep_hla, hla)) {
            out = out[n..].trim_start();
        }
    }
    if !loc.is_empty() {
        if let Some(n) = cut(out, &format!("{}{}", s.sep_loc, loc)) {
            out = &out[n..];
        }
    }
    out.trim_start().to_string()
}

pub fn terminal_pages(p: &Project, d: &Derived) -> Vec<TermPage> {
    let filter = &p.settings.terminal_plan_strips;
    let mut strips: BTreeMap<(String, u64, String), String> = BTreeMap::new();
    for dev in p.devices.values() {
        if p.device_comp(dev).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
            let des = p.designation(dev);
            if !filter.is_empty() && !filter.contains(&des) {
                continue;
            }
            strips.entry(natural_key(&des)).or_insert(des);
        }
    }
    let mut pages = vec![];
    // built once for all strips: large projects stay linear
    let ix = ReachIndex::new(p, d);
    let by_strip = p.terminal_strips();
    let placed = p.placed_gates_by_device();
    let mut wirenet_of_pin: std::collections::HashMap<usize, usize> = Default::default();
    for (k, wn) in d.wirenets.iter().enumerate() {
        for &pi in &wn.pins {
            wirenet_of_pin.entry(pi).or_insert(k);
        }
    }
    // device pairs one conductor joins directly (for the jumper marks)
    let joined: std::collections::HashSet<(Id, Id)> = d
        .conductors
        .iter()
        .filter_map(|c| match c.ends {
            [Some(a), Some(b)] => {
                let (x, y) = (d.pins[a].device, d.pins[b].device);
                (x != y).then_some((x.min(y), x.max(y)))
            }
            _ => None,
        })
        .collect();
    for (_, strip) in strips {
        let term_ids = by_strip.get(&strip).cloned().unwrap_or_default();
        let terms: Vec<&Device> = term_ids.iter().filter_map(|id| p.devices.get(id)).collect();
        let mut cols = vec![];
        let mut col_pots: Vec<Option<Id>> = vec![];
        let mut kinds: Vec<(String, String)> = vec![];
        for t in &terms {
            let tno = t.pin_names.values().next().cloned().unwrap_or_default();
            let part_no = p.device_comp(t).map(|c| c.part_number.clone()).unwrap_or_default();
            kinds.push((part_no.clone(), tno.clone()));
            let gate = placed.get(&t.id).and_then(|v| v.first().copied());
            let mut col = TermCol {
                placement: String::new(),
                internal: vec![],
                external: vec![],
                number: tno,
                potential: String::new(),
                jumper_next: false,
                function: p.tr(&t.function),
                int_cores: vec![],
                ext_cores: vec![],
                signal: String::new(),
                int_ferrules: vec![],
                ext_ferrules: vec![],
                int_spec: String::new(),
                ext_spec: String::new(),
                part_number: part_no,
            };
            let mut int_devs: Vec<Id> = vec![];
            let mut col_cores: Vec<(bool, String, String, String)> = vec![];
            let mut ext_devs: Vec<Id> = vec![];
            if let Some(g) = gate {
                if let Some(s) = g.sheet.and_then(|s| p.sheet(s)) {
                    col.placement = format!("/{}.{}", s.name, p.cell_ref(s.id, [g.x, g.y]));
                }
                let [internal, external] = crate::reports::terminal_sides_dev(&ix, p, d, t, g);
                col.internal = internal.iter().map(|x| relative_to(p, &x.0, &t.hla, &t.loc)).collect();
                col.external = external.iter().map(|x| relative_to(p, &x.0, &t.hla, &t.loc)).collect();
                int_devs = internal.iter().map(|x| x.1).collect();
                ext_devs = external.iter().map(|x| x.1).collect();

                let mut nums: Vec<String> = vec![];
                let mut int_specs: Vec<String> = vec![];
                let mut ext_specs: Vec<String> = vec![];
                for (side_idx, node_no) in crate::reports::terminal_nodes(p, g) {
                    let Some(&pi) = d.pin_index.get(&(g.id, node_no)) else { continue };
                    let sig = d.potentials[d.pot_of_pin[pi]].signal.clone();
                    if col.potential.is_empty() {
                        col.potential = sig.clone();
                    }
                    if col.signal.is_empty() && !sig.is_empty() && !sig.starts_with('#') {
                        col.signal = sig;
                    }
                    // Determine whether conductors on this pin belong to the internal or external side
                    for &k in d.conductors_of_pin.get(&pi).into_iter().flatten() {
                        let c = &d.conductors[k];
                        let n = &c.number;
                        if !n.is_empty() && !nums.contains(n) {
                            nums.push(n.clone());
                        }
                        let other_dev = match c.ends {
                            [Some(a), Some(b)] if a == pi => Some(d.pins[b].device),
                            [Some(a), Some(b)] if b == pi => Some(d.pins[a].device),
                            _ => None,
                        };
                        let is_int = match other_dev {
                            Some(od) if int_devs.contains(&od) && !ext_devs.contains(&od) => true,
                            Some(od) if ext_devs.contains(&od) && !int_devs.contains(&od) => false,
                            Some(od) => p
                                .devices
                                .get(&od)
                                .map(|dev| {
                                    if int_devs.is_empty() || ext_devs.is_empty() {
                                        side_idx == 0
                                    } else {
                                        dev.hla == t.hla && dev.loc == t.loc
                                    }
                                })
                                .unwrap_or(side_idx == 0),
                            None => side_idx == 0,
                        };
                        // a ferrule carries the wire number only: never the signal name, which
                        // the wire list does not print as a number
                        let ferrule = n.clone();
                        if !ferrule.is_empty() {
                            let target_f = if is_int { &mut col.int_ferrules } else { &mut col.ext_ferrules };
                            if !target_f.contains(&ferrule) {
                                target_f.push(ferrule);
                            }
                        }
                        let (wcol, wsec, _) = crate::engine::conductor_material(p, c);
                        let spec = match (wcol.is_empty(), wsec.is_empty()) {
                            (false, false) => format!("{wcol} {wsec}"),
                            (false, true) => wcol,
                            (true, false) => wsec,
                            (true, true) => String::new(),
                        };
                        if !spec.is_empty() {
                            let target_s = if is_int { &mut int_specs } else { &mut ext_specs };
                            if !target_s.contains(&spec) {
                                target_s.push(spec);
                            }
                        }
                    }
                }
                col.int_spec = int_specs.join(" / ");
                col.ext_spec = ext_specs.join(" / ");
                if !nums.is_empty() {
                    col.potential = nums.join(" / ");
                }
            }
            if col.function.is_empty() {
                col.function = ext_devs.iter().chain(int_devs.iter()).filter_map(|id| p.devices.get(id)).map(|x| p.tr(&x.function)).find(|f| !f.is_empty()).unwrap_or_default();
            }
            // cable cores landing on the terminal: field side when the other end is out there
            for c in p.cables.values() {
                for core in &c.cores {
                    let other = match (&core.from, &core.to) {
                        (Some(a), b) if a.device == t.id => b.as_ref().map(|x| x.device),
                        (a, Some(b)) if b.device == t.id => a.as_ref().map(|x| x.device),
                        _ => continue,
                    };
                    let inside = other.map(|o| int_devs.contains(&o) && !ext_devs.contains(&o)).unwrap_or(false);
                    col_cores.push((inside, relative_to(p, &crate::wiring::cable_designation(p, c), &t.hla, &t.loc), c.kind.clone(), core.label.clone()));
                }
            }
            cols.push((col, std::mem::take(&mut col_cores)));
            col_pots.push(Some(t.id));
        }
        // long strips continue on further pages
        let mut chunks: Vec<Vec<(TermCol, Vec<(bool, String, String, String)>)>> = vec![];
        let mut pot_chunks: Vec<Vec<Option<Id>>> = vec![];
        let mut cur = vec![];
        let mut cur_p = vec![];
        for (c, pi) in cols.into_iter().zip(col_pots) {
            cur.push(c);
            cur_p.push(pi);
            if cur.len() == TERMS_PER_PAGE {
                chunks.push(std::mem::take(&mut cur));
                pot_chunks.push(std::mem::take(&mut cur_p));
            }
        }
        if !cur.is_empty() {
            chunks.push(cur);
            pot_chunks.push(cur_p);
        }
        let strip_desc = terms
            .first()
            .and_then(|t| p.strip_of(t))
            .map(|st| {
                [p.tr(&st.description), st.supplier.clone(), st.part_number.clone()]
                    .into_iter()
                    .filter(|s| !s.trim().is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
            .unwrap_or_default();
        let mut start = 0;
        let n_pages = chunks.len() as u32;
        let n_terms = terms.len() as u32;
        for (page_no, (chunk_c, pchunk)) in chunks.into_iter().zip(pot_chunks).enumerate() {
            // the cables of this page, each with its row, and every terminal's core in it
            let mut int_cables: Vec<(String, String)> = vec![];
            let mut ext_cables: Vec<(String, String)> = vec![];
            let mut chunk: Vec<TermCol> = vec![];
            for (mut col, cores) in chunk_c {
                for (inside, name, kind, core) in cores {
                    let list = if inside { &mut int_cables } else { &mut ext_cables };
                    let k = match list.iter().position(|c| c.0 == name) {
                        Some(k) => k,
                        None => {
                            list.push((name, kind));
                            list.len() - 1
                        }
                    };
                    if inside {
                        col.int_cores.push((k, core));
                    } else {
                        col.ext_cores.push((k, core));
                    }
                }
                chunk.push(col);
            }
            if p.settings.terminal_plan_jumpers {
                for i in 0..chunk.len().saturating_sub(1) {
                    // a bridge only where a wire of the drawing joins the two terminals
                    // directly; sharing a potential through other devices is no jumper
                    if let (Some(a), Some(b)) = (pchunk[i], pchunk[i + 1]) {
                        if joined.contains(&(a.min(b), a.max(b))) {
                            chunk[i].jumper_next = true;
                        }
                    }
                }
            }
            let mut types: Vec<String> = vec![];
            let part = &kinds[start..start + chunk.len()];
            let mut i = 0;
            while i < part.len() {
                let mut j = i;
                while j + 1 < part.len() && part[j + 1].0 == part[i].0 {
                    j += 1;
                }
                types.push(format!("{} [{} - {}]", part[i].0, part[i].1, part[j].1));
                i = j + 1;
            }
            start += chunk.len();
            pages.push(TermPage {
                strip: strip.clone(),
                hla: terms.first().map(|t| t.hla.clone()).unwrap_or_default(),
                cols: chunk,
                types,
                int_cables,
                ext_cables,
                page_of: [page_no as u32 + 1, n_pages, n_terms],
                strip_desc: strip_desc.clone(),
            });
        }
    }
    pages
}

/// One row of the table of contents.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ContentsRow {
    pub page: String,
    pub description: String,
    /// one entry per index column (the issue, or the releases that touched the sheet)
    pub marks: Vec<String>,
}

/// What a report's pages show, frozen when the report is generated. Report sheets draw this,
/// not the live project: when the live data no longer gives the same, the sheets are marked
/// out of date and the user regenerates them on demand.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ReportData {
    Contents { heads: Vec<String>, releases: bool, rows: Vec<ContentsRow> },
    Bom {
        quantity: String,
        rows: Vec<Vec<String>>,
        /// how the rows fall on pages
        pages: Vec<BomPage>,
    },
    Terminals { pages: Vec<TermPage> },
    Table { title: String, header: Vec<String>, rows: Vec<Vec<String>> },
}

impl ReportData {
    /// The report as the project gives it now. The contents list the sheets as they are,
    /// including the contents pages themselves (`extra_contents_pages` not yet inserted).
    pub fn new(p: &Project, d: &Derived, kind: ReportKind) -> Self {
        match kind {
            ReportKind::Contents => {
                let releases = !p.revisions.is_empty();
                let heads: Vec<String> = if releases {
                    let mut v: Vec<String> = p.revisions.iter().skip(p.revisions.len().saturating_sub(10)).map(|r| r.index()).collect();
                    v.resize(10, String::new());
                    v
                } else {
                    (0..10).map(|i| ((b'A' + i as u8) as char).to_string()).collect()
                };
                let rows = p
                    .sheets
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let dt = crate::render::doc_type_name(s);
                        let dt_tr = p.tr(dt);
                        let st_tr = p.tr(&s.title);
                        // a list page titled after its kind ("Bill Of Material =DOL") needs it only once
                        let t = s.title.trim();
                        let description = if t.is_empty() || t.eq_ignore_ascii_case(dt) {
                            dt_tr
                        } else if t.to_lowercase().starts_with(&dt.to_lowercase()) {
                            st_tr
                        } else {
                            format!("{dt_tr} – {st_tr}")
                        };
                        let marks = if releases {
                            p.revisions.iter().skip(p.revisions.len().saturating_sub(10)).map(|r| if p.release_documents(r, s) { r.index() } else { String::new() }).collect()
                        } else {
                            vec![s.issue.clone()]
                        };
                        // the page as the sheets are named (their serial after Sheet Renumber)
                        let _ = i;
                        ContentsRow { page: s.name.clone(), description, marks }
                    })
                    .collect();
                ReportData::Contents { heads, releases, rows }
            }
            ReportKind::Bom => {
                let per = bom_rows_per_page(p);
                let with_hla = bom_rows_by_hla(p);
                let mut pages: Vec<BomPage> = vec![];
                for (i, (hla, _)) in with_hla.iter().enumerate() {
                    let page_hla = if p.settings.reports_per_hla { hla.clone() } else { String::new() };
                    match pages.last_mut() {
                        Some(pg) if pg.hla == page_hla && pg.len < per => pg.len += 1,
                        _ => pages.push(BomPage { hla: page_hla, start: i, len: 1 }),
                    }
                }
                ReportData::Bom { quantity: p.attributes.get("Quantity").cloned().unwrap_or_else(|| "1".into()), rows: with_hla.into_iter().map(|r| r.1).collect(), pages }
            }
            ReportKind::Terminals => ReportData::Terminals { pages: terminal_pages(p, d) },
            _ => {
                let t = table(p, d, kind);
                ReportData::Table { title: t.title.to_string(), header: t.header.iter().map(|h| h.to_string()).collect(), rows: t.rows }
            }
        }
    }

    /// =HLA each page belongs to (empty: placed with the project-wide lists).
    pub fn page_hlas(&self, p: &Project, kind: ReportKind) -> Vec<String> {
        let n = self.page_titles(p, kind).len();
        let v: Vec<String> = match self {
            ReportData::Bom { pages, .. } => pages.iter().map(|pg| pg.hla.clone()).collect(),
            ReportData::Terminals { pages } if p.settings.reports_per_hla => pages.iter().map(|tp| tp.hla.clone()).collect(),
            _ => vec![],
        };
        if v.len() == n {
            v
        } else {
            vec![String::new(); n]
        }
    }

    /// Title of each page (the strip designation for terminal lists).
    pub fn page_titles(&self, p: &Project, kind: ReportKind) -> Vec<String> {
        let n = match self {
            ReportData::Terminals { pages } => {
                let v: Vec<String> = pages.iter().map(|t| t.strip.clone()).collect();
                return if v.is_empty() { vec![kind.title().to_string()] } else { v };
            }
            ReportData::Contents { rows, .. } => {
                // the contents list their own pages too
                let extra = if p.sheets.iter().any(|s| s.report == Some(ReportKind::Contents)) { 0 } else { 1 };
                (rows.len() + extra).div_ceil(toc_rows_per_page(p))
            }
            ReportData::Bom { pages, .. } if pages.is_empty() => 1,
            ReportData::Bom { pages, .. } => {
                return pages.iter().map(|pg| if pg.hla.is_empty() { kind.title().to_string() } else { format!("{} {}{}", kind.title(), p.settings.sep_hla, pg.hla) }).collect();
            }
            ReportData::Table { rows, .. } => rows.len().div_ceil(rows_per_page(p)),
        };
        vec![kind.title().to_string(); n.max(1)]
    }
}

/// Title of each page a list needs now (the strip designation for terminal lists).
pub fn page_titles(p: &Project, d: &Derived, kind: ReportKind) -> Vec<String> {
    ReportData::new(p, d, kind).page_titles(p, kind)
}
