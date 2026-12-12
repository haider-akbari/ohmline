//! Data for the list sheets laid out like the reference drawing: table of contents,
//! bill of material (one row per article and location) and terminal lists (one strip per page,
//! one column per terminal).

use crate::engine::Derived;
use crate::model::*;
use crate::reports::{natural_key, rows_per_page, table, terminal_sides_in, ReachIndex};
use std::collections::BTreeMap;

pub const TOC_ROW_H: f32 = 5.05;
pub const BOM_ROW_H: f32 = 10.0;
pub const TERM_COL_W: f32 = 7.0;
pub const TERMS_PER_PAGE: usize = 40;

pub fn toc_rows_per_page(p: &Project) -> usize {
    (((p.frame.title_y() - 33.0 - 41.4) / TOC_ROW_H).round() as usize).max(1)
}

pub fn bom_rows_per_page(p: &Project) -> usize {
    let top = p.frame.area_lo()[1] + 12.0 + BOM_ROW_H;
    (((p.frame.title_y() - 9.0 - top) / BOM_ROW_H).floor() as usize).max(1)
}

/// Bill of material rows: one row per article and location,
/// "(quantity) -A,-B", location, article number, manufacturer, description, HLA.
pub fn bom_sheet_rows(p: &Project) -> Vec<Vec<String>> {
    if p.settings.bom_layout == BomLayout::Template {
        return bom_template_rows(p);
    }
    let mut groups: BTreeMap<(String, String, String, u32), Vec<&Device>> = BTreeMap::new();
    for d in p.devices.values() {
        if p.device_comp(d).map(|c| c.kind != CompKind::SignalRef && !c.is_symbolic()).unwrap_or(false) {
            groups.entry((d.loc.clone(), d.hla.clone(), d.component.clone(), d.comp_version)).or_default().push(d);
        }
    }
    let mut rows: Vec<(String, (String, u64, String), Vec<String>)> = vec![];
    for ((loc, hla, name, ver), devs) in groups {
        let Some(c) = p.library.component(&name, ver) else { continue };
        let mut names: Vec<String> = devs.iter().map(|d| format!("{}{}", p.settings.sep_dev, d.name)).collect();
        names.sort_by_key(|n| natural_key(n));
        names.dedup();
        let first = natural_key(names.first().map(|s| s.as_str()).unwrap_or(""));
        rows.push((
            loc.clone(),
            first,
            vec![
                format!("({}) {}", devs.len(), names.join(",")),
                if loc.is_empty() { String::new() } else { format!("{}{}", p.settings.sep_loc, loc) },
                c.part_number.clone(),
                c.supplier.clone(),
                p.tr(&c.description),
                if hla.is_empty() { String::new() } else { format!("{}{}", p.settings.sep_hla, hla) },
            ],
        ));
    }
    rows.sort_by(|a, b| (a.0.clone(), a.1.clone()).cmp(&(b.0.clone(), b.1.clone())));
    rows.into_iter().map(|r| r.2).collect()
}

/// G18 template "BOM_1": per =HLA +Location a two-cell header row `["#", "=A1 +CAB"]`, then
/// rows Pos, No., Article Number, Description, Manufacturer, Device designation (a device with
/// several symbols counts once).
pub fn bom_template_rows(p: &Project) -> Vec<Vec<String>> {
    let mut groups: BTreeMap<((String, u64, String), (String, u64, String)), (String, String, BTreeMap<(String, u32), Vec<&Device>>)> = BTreeMap::new();
    for d in p.devices.values() {
        if p.device_comp(d).map(|c| c.kind != CompKind::SignalRef && !c.is_symbolic()).unwrap_or(false) {
            groups
                .entry((natural_key(&d.hla), natural_key(&d.loc)))
                .or_insert_with(|| (d.hla.clone(), d.loc.clone(), BTreeMap::new()))
                .2
                .entry((d.component.clone(), d.comp_version))
                .or_default()
                .push(d);
        }
    }
    let mut rows = vec![];
    let mut pos = 0;
    for (_, (hla, loc, arts)) in groups {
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
        rows.push(vec!["#".into(), if head.is_empty() { "(no assignment / location)".into() } else { head }]);
        let mut list: Vec<(String, Vec<String>, &ComponentDef)> = vec![];
        for ((name, ver), devs) in arts {
            let Some(c) = p.library.component(&name, ver) else { continue };
            let mut names: Vec<String> = devs
                .iter()
                .map(|d| {
                    if c.kind == CompKind::Terminal {
                        format!("{}{}:{}", p.settings.sep_dev, d.name, d.pin_names.values().next().cloned().unwrap_or_default())
                    } else {
                        format!("{}{}", p.settings.sep_dev, d.name)
                    }
                })
                .collect();
            names.sort_by_key(|n| natural_key(n));
            let first = names.first().cloned().unwrap_or_default();
            list.push((first, names, c));
        }
        list.sort_by_key(|l| natural_key(&l.0));
        for (_, names, c) in list {
            pos += 1;
            rows.push(vec![pos.to_string(), names.len().to_string(), c.part_number.clone(), p.tr(&c.description), c.supplier.clone(), names.join(", ")]);
        }
    }
    rows
}

/// One terminal column of a terminal list page.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TermCol {
    pub placement: String,
    pub internal: Vec<String>,
    pub external: Vec<String>,
    pub number: String,
    pub potential: String,
    /// True when this terminal shares its electrical potential with the next column on the page (G43).
    pub jumper_next: bool,
}

/// One terminal list page: a strip (or part of a long strip).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TermPage {
    pub strip: String,
    pub cols: Vec<TermCol>,
    pub types: Vec<String>,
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
    for (_, strip) in strips {
        let term_ids = by_strip.get(&strip).cloned().unwrap_or_default();
        let terms: Vec<&Device> = term_ids.iter().filter_map(|id| p.devices.get(id)).collect();
        let mut cols = vec![];
        let mut col_pots: Vec<Option<usize>> = vec![];
        let mut kinds: Vec<(String, String)> = vec![];
        for t in &terms {
            let tno = t.pin_names.values().next().cloned().unwrap_or_default();
            kinds.push((p.device_comp(t).map(|c| c.part_number.clone()).unwrap_or_default(), tno.clone()));
            let gate = placed.get(&t.id).and_then(|v| v.first().copied());
            let mut col = TermCol {
                placement: String::new(),
                internal: vec![],
                external: vec![],
                number: tno,
                potential: String::new(),
                jumper_next: false,
            };
            let mut pot_idx = None;
            if let Some(g) = gate {
                if let Some(s) = g.sheet.and_then(|s| p.sheet(s)) {
                    let sf = p.sheet_frame(s.id);
                    col.placement = format!("/{}.{}{}", s.name, sf.row_of(g.y), sf.column_of(g.x));
                }
                for node_no in [1u32, 2] {
                    let Some(&pi) = d.pin_index.get(&(g.id, node_no)) else { continue };
                    if pot_idx.is_none() && d.pin_connected.get(pi).copied().unwrap_or(false) {
                        pot_idx = Some(d.pot_of_pin[pi]);
                    }
                    if col.potential.is_empty() {
                        col.potential = d.potentials[d.pot_of_pin[pi]].signal.clone();
                    }
                    if let Some(wn) = wirenet_of_pin.get(&pi).map(|&k| &d.wirenets[k]) {
                        if let Some(num) = wn.wires.iter().filter_map(|w| p.wires.get(w)).map(|w| w.number.clone()).find(|n| !n.is_empty()) {
                            col.potential = num;
                        }
                    }
                }
                let [internal, external] = terminal_sides_in(&ix, p, d, t, g);
                col.internal = internal;
                col.external = external;
            }
            cols.push(col);
            col_pots.push(pot_idx);
        }
        // long strips continue on further pages
        let mut chunks: Vec<Vec<TermCol>> = vec![];
        let mut pot_chunks: Vec<Vec<Option<usize>>> = vec![];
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
        let mut start = 0;
        for (mut chunk, pchunk) in chunks.into_iter().zip(pot_chunks) {
            if p.settings.terminal_plan_jumpers {
                for i in 0..chunk.len().saturating_sub(1) {
                    if let (Some(a), Some(b)) = (pchunk[i], pchunk[i + 1]) {
                        if a == b {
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
            pages.push(TermPage { strip: strip.clone(), cols: chunk, types });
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
    Bom { quantity: String, rows: Vec<Vec<String>> },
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
                    let mut v: Vec<String> = p.revisions.iter().take(10).map(|r| r.index()).collect();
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
                        let description = if s.title.trim().is_empty() || s.title.trim().eq_ignore_ascii_case(dt) { dt_tr } else { format!("{dt_tr} – {st_tr}") };
                        let marks = if releases {
                            p.revisions.iter().take(10).map(|r| if r.applies_to(s.id) { r.index() } else { String::new() }).collect()
                        } else {
                            vec![s.issue.clone()]
                        };
                        ContentsRow { page: (i + 1).to_string(), description, marks }
                    })
                    .collect();
                ReportData::Contents { heads, releases, rows }
            }
            ReportKind::Bom => ReportData::Bom { quantity: p.attributes.get("Quantity").cloned().unwrap_or_else(|| "1".into()), rows: bom_sheet_rows(p) },
            ReportKind::Terminals => ReportData::Terminals { pages: terminal_pages(p, d) },
            _ => {
                let t = table(p, d, kind);
                ReportData::Table { title: t.title.to_string(), header: t.header.iter().map(|h| h.to_string()).collect(), rows: t.rows }
            }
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
            ReportData::Bom { rows, .. } => rows.len().div_ceil(bom_rows_per_page(p)),
            ReportData::Table { rows, .. } => rows.len().div_ceil(rows_per_page(p)),
        };
        vec![kind.title().to_string(); n.max(1)]
    }
}

/// Title of each page a list needs now (the strip designation for terminal lists).
pub fn page_titles(p: &Project, d: &Derived, kind: ReportKind) -> Vec<String> {
    ReportData::new(p, d, kind).page_titles(p, kind)
}
