//! Engineering reports generated from the object model (never from graphics).

use crate::engine::{gate_ref, Derived};
use crate::model::*;
use std::collections::BTreeMap;

pub struct Table {
    pub title: &'static str,
    pub header: Vec<&'static str>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    pub fn to_csv(&self) -> String {
        let esc = |s: &str| {
            if s.contains(';') || s.contains('"') || s.contains('\n') {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        };
        let mut out = self.header.iter().map(|h| esc(h)).collect::<Vec<_>>().join(";");
        out.push('\n');
        for r in &self.rows {
            out += &r.iter().map(|c| esc(c)).collect::<Vec<_>>().join(";");
            out.push('\n');
        }
        out
    }
}

pub fn natural_key(s: &str) -> (String, u64, String) {
    let digits_at = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let (pre, rest) = s.split_at(digits_at);
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let n = rest[..end].parse::<u64>().unwrap_or(0);
    (pre.to_string(), n, rest[end..].to_string())
}

pub fn bom(p: &Project) -> Table {
    let mut groups: BTreeMap<(String, u32), Vec<&Device>> = BTreeMap::new();
    for d in p.devices.values() {
        if p.device_comp(d).map(|c| c.kind != CompKind::SignalRef).unwrap_or(false) {
            groups.entry((d.component.clone(), d.comp_version)).or_default().push(d);
        }
    }
    let mut rows = vec![];
    let mut total = 0.0;
    for (i, ((name, ver), devs)) in groups.iter().enumerate() {
        let c = p.library.component(name, *ver).unwrap();
        let mut names: Vec<String> = devs
            .iter()
            .map(|d| {
                if c.kind == CompKind::Terminal {
                    format!("{}:{}", p.designation(d), d.pin_names.values().next().cloned().unwrap_or_default())
                } else {
                    p.designation(d)
                }
            })
            .collect();
        names.sort_by_key(|n| natural_key(n));
        names.dedup();
        let qty = devs.len();
        let sum = c.price * qty as f64;
        total += sum;
        rows.push(vec![
            (i + 1).to_string(),
            qty.to_string(),
            c.part_number.clone(),
            c.description.clone(),
            c.supplier.clone(),
            format!("{:.2}", c.price),
            format!("{:.2}", sum),
            names.join(", "),
        ]);
    }
    rows.push(vec!["".into(), "".into(), "".into(), "Total".into(), "".into(), "".into(), format!("{:.2}", total), "".into()]);
    Table {
        title: "Bill of materials",
        header: vec!["Pos", "Qty", "Article number", "Description", "Supplier", "Unit price", "Total", "Devices"],
        rows,
    }
}

pub fn devices(p: &Project) -> Table {
    let mut list: Vec<&Device> = p.devices.values().collect();
    list.sort_by_key(|d| natural_key(&p.designation(d)));
    let mut rows = vec![];
    for d in list {
        let Some(c) = p.device_comp(d) else { continue };
        if c.kind == CompKind::SignalRef {
            continue;
        }
        let gates = p.device_gates(d.id);
        let placed = gates.iter().filter(|g| g.sheet.is_some()).count();
        let refs: Vec<String> = gates.iter().filter(|g| g.sheet.is_some()).map(|g| gate_ref(p, g, None)).collect();
        let name = if c.kind == CompKind::Terminal {
            format!("{}:{}", p.designation(d), d.pin_names.values().next().cloned().unwrap_or_default())
        } else {
            p.designation(d)
        };
        rows.push(vec![
            name,
            c.name.clone(),
            c.part_number.clone(),
            c.description.clone(),
            d.function.clone(),
            format!("{placed}/{}", gates.len()),
            refs.join(" "),
        ]);
    }
    Table { title: "Device list", header: vec!["Device", "Component", "Article number", "Description", "Function", "Symbols placed", "Location"], rows }
}

pub fn pin_label(p: &Project, d: &Derived, i: usize) -> String {
    let pp = &d.pins[i];
    let dev = &p.devices[&pp.device];
    if p.device_comp(dev).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
        return format!("→{}", dev.name);
    }
    format!("{}{}{}", p.designation(dev), p.settings.sep_pin, p.pin_name(dev, pp.pin_no))
}

pub fn wires(p: &Project, d: &Derived) -> Table {
    let mut rows = vec![];
    let mut nets: Vec<usize> = (0..d.wirenets.len()).collect();
    nets.sort_by_key(|&k| {
        let w = &d.wirenets[k];
        let num = w.wires.iter().filter_map(|x| p.wires.get(x)).map(|x| x.number.clone()).next().unwrap_or_default();
        natural_key(&num)
    });
    for k in nets {
        let wn = &d.wirenets[k];
        let first = wn.wires.iter().filter_map(|x| p.wires.get(x)).next();
        let Some(first) = first else { continue };
        let signal = d.potentials.get(wn.potential).map(|x| x.signal.clone()).unwrap_or_default();
        let sheet = p.sheet(first.sheet).map(|s| s.name.clone()).unwrap_or_default();
        let real: Vec<usize> = wn
            .pins
            .iter()
            .copied()
            .filter(|&i| {
                p.devices.get(&d.pins[i].device).and_then(|x| p.device_comp(x)).map(|c| c.kind != CompKind::SignalRef).unwrap_or(false)
            })
            .collect();
        let ends: Vec<usize> = if real.is_empty() { wn.pins.clone() } else { real };
        if ends.len() < 2 {
            rows.push(vec![
                first.number.clone(),
                signal,
                ends.first().map(|&i| pin_label(p, d, i)).unwrap_or_else(|| "open".into()),
                "open".into(),
                first.color.clone(),
                first.section.clone(),
                sheet,
            ]);
            continue;
        }
        for pair in ends.windows(2) {
            rows.push(vec![
                first.number.clone(),
                signal.clone(),
                pin_label(p, d, pair[0]),
                pin_label(p, d, pair[1]),
                first.color.clone(),
                first.section.clone(),
                sheet.clone(),
            ]);
        }
    }
    Table { title: "Connection list", header: vec!["Wire no.", "Signal", "From", "To", "Colour", "Cross-section", "Sheet"], rows }
}

pub fn terminals(p: &Project, d: &Derived) -> Table {
    // strip -> terminals
    let mut strips: BTreeMap<String, Vec<&Device>> = BTreeMap::new();
    for dev in p.devices.values() {
        if p.device_comp(dev).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
            strips.entry(p.designation(dev)).or_default().push(dev);
        }
    }
    let mut rows = vec![];
    for (strip, mut terms) in strips {
        terms.sort_by_key(|t| natural_key(&t.pin_names.values().next().cloned().unwrap_or_default()));
        for t in terms {
            let tno = t.pin_names.values().next().cloned().unwrap_or_default();
            let gate = p.device_gates(t.id).into_iter().find(|g| g.sheet.is_some());
            let Some(g) = gate else {
                rows.push(vec![strip.clone(), tno, String::new(), String::new(), String::new(), "not placed".into()]);
                continue;
            };
            let mut sides: [Vec<String>; 2] = [vec![], vec![]];
            let mut signal = String::new();
            for (side, node_no) in [(0usize, 1u32), (1usize, 2u32)] {
                if let Some(&pi) = d.pin_index.get(&(g.id, node_no)) {
                    signal = d.potentials[d.pot_of_pin[pi]].signal.clone();
                    // destinations: other pins in the same wire net
                    if let Some(wn) = d.wirenets.iter().find(|w| w.pins.contains(&pi)) {
                        for &o in &wn.pins {
                            if d.pins[o].device != t.id {
                                let od = &p.devices[&d.pins[o].device];
                                // internal = same assignment/location as the strip; otherwise external.
                                let same = od.hla == t.hla && od.loc == t.loc;
                                let s = if same { side } else { 1 };
                                sides[s].push(pin_label(p, d, o));
                            }
                        }
                    }
                }
            }
            rows.push(vec![strip.clone(), tno, signal, sides[0].join(", "), sides[1].join(", "), gate_ref(p, g, None)]);
        }
    }
    Table { title: "Terminal plan", header: vec!["Strip", "Terminal", "Signal", "Internal destination", "External destination", "Location"], rows }
}

pub fn sheets(p: &Project) -> Table {
    let rows = p
        .sheets
        .iter()
        .map(|s| {
            vec![
                s.name.clone(),
                s.title.clone(),
                match s.doc_type {
                    DocType::Cover => "Cover sheet".into(),
                    DocType::Schematic => "Schematic".into(),
                    DocType::Report => s.report.map(|k| k.title()).unwrap_or("List").into(),
                },
                s.issue.clone(),
                s.date.clone(),
                s.drawn_by.clone(),
            ]
        })
        .collect();
    Table { title: "Table of contents", header: vec!["Sheet", "Title", "Document type", "Issue", "Date", "Drawn by"], rows }
}

/// Row height of report sheets (mm).
pub const ROW_H: f32 = 5.0;

/// The list a report sheet shows.
pub fn table(p: &Project, d: &Derived, kind: ReportKind) -> Table {
    match kind {
        ReportKind::Contents => sheets(p),
        ReportKind::Bom => bom(p),
        ReportKind::Devices => devices(p),
        ReportKind::Terminals => terminals(p, d),
        ReportKind::Connections => wires(p, d),
        ReportKind::Changes => changes(p),
    }
}

/// How many table rows fit on one report sheet (between the heading and the title block).
pub fn rows_per_page(p: &Project) -> usize {
    let top = p.frame.frame_lo()[1] + 14.0 + ROW_H;
    let bottom = p.frame.title_y() - 4.0;
    (((bottom - top) / ROW_H).floor() as usize).max(1)
}

/// Pages a list needs now.
#[allow(dead_code)]
pub fn pages_needed(p: &Project, d: &Derived, kind: ReportKind) -> usize {
    page_titles(p, d, kind).len()
}

/// Insert (or bring up to date) the report sheets of one list: one sheet per page, kept together
/// at the end of the project (or where the list already is). Returns the first sheet's id.
pub use crate::listpages::page_titles;

pub fn update_report_sheets(p: &mut Project, d: &Derived, kind: ReportKind) -> Option<Id> {
    let titles = page_titles(p, d, kind);
    let need = titles.len();
    let have: Vec<Id> = p.sheets.iter().filter(|s| s.report == Some(kind)).map(|s| s.id).collect();
    // a new table of contents goes right after the cover sheet, other lists at the end
    let default_at = if kind == ReportKind::Contents { p.sheets.iter().position(|s| s.doc_type != DocType::Cover).unwrap_or(p.sheets.len()) } else { p.sheets.len() };
    let insert_at = p.sheets.iter().position(|s| s.report == Some(kind)).unwrap_or(default_at);
    // drop surplus pages
    if have.len() > need {
        for id in &have[need..] {
            p.fields.retain(|_, f| f.sheet != *id);
            p.texts.retain(|_, t| t.sheet != *id);
            p.sheets.retain(|s| s.id != *id);
        }
    }
    // add missing pages after the existing ones
    let mut at = insert_at + have.len().min(need);
    for page in have.len()..need {
        let id = p.add_sheet("", kind.title(), DocType::Report);
        let s = p.sheets.pop().unwrap();
        let mut s = s;
        s.report = Some(kind);
        s.report_page = page as u32;
        s.id = id;
        p.sheets.insert(at.min(p.sheets.len()), s);
        at += 1;
    }
    // number pages and names: BOM.1, BOM.2, ...
    let mut page = 0u32;
    for s in p.sheets.iter_mut().filter(|s| s.report == Some(kind)) {
        s.report_page = page;
        s.title = titles.get(page as usize).cloned().unwrap_or_else(|| kind.title().to_string());
        s.doc_type = DocType::Report;
        s.name = format!("{}.{}", kind.prefix(), page + 1);
        page += 1;
    }
    p.touch();
    p.sheets.iter().find(|s| s.report == Some(kind)).map(|s| s.id)
}

/// Modification list: every change documented by the releases, newest release first.
pub fn changes(p: &Project) -> Table {
    let mut rows = vec![];
    for r in p.revisions.iter().rev() {
        if r.changes.is_empty() {
            rows.push(vec![r.index(), r.date.clone(), r.user.clone(), String::new(), String::new(), if r.text.is_empty() { "release".into() } else { r.text.clone() }]);
            continue;
        }
        for c in &r.changes {
            rows.push(vec![r.index(), r.date.clone(), r.user.clone(), c.sheet_name.clone(), c.object.clone(), c.what.clone()]);
        }
    }
    Table { title: "Modification list", header: vec!["Index", "Date", "Name", "Sheet", "Object", "Change"], rows }
}
