//! Engineering reports generated from the object model (never from graphics).

use crate::engine::{gate_ref, Derived};
use crate::model::*;
use std::collections::{BTreeMap, BTreeSet};

pub struct Table {
    pub title: &'static str,
    pub header: Vec<&'static str>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    pub fn to_csv(&self) -> String {
        self.to_csv_sep(';')
    }

    /// The table as a CSV file: UTF-8 with a byte order mark, so spreadsheet programs read
    /// "Ø", "µ" or "–" correctly, separated by `,` or `;` (Project Properties ▸ CSV separator).
    pub fn to_csv_file(&self, comma: bool) -> String {
        format!("\u{feff}{}", self.to_csv_sep(if comma { ',' } else { ';' }))
    }

    fn to_csv_sep(&self, sep: char) -> String {
        let esc = |s: &str| {
            let lead = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}').chars().next();
            let numeric = s.parse::<f64>().is_ok();
            // Prefix spreadsheet formula text; retain plain signed numeric values as numbers.
            let safe = if matches!(lead, Some('=' | '+' | '@')) || (lead == Some('-') && !numeric) { format!("'{s}") } else { s.to_string() };
            if safe.contains(sep) || safe.contains('"') || safe.contains('\n') || safe.contains('\r') {
                format!("\"{}\"", safe.replace('"', "\"\""))
            } else {
                safe
            }
        };
        let sep = sep.to_string();
        let mut out = self.header.iter().map(|h| esc(h)).collect::<Vec<_>>().join(&sep);
        out.push('\n');
        for r in &self.rows {
            out += &r.iter().map(|c| esc(c)).collect::<Vec<_>>().join(&sep);
            out.push('\n');
        }
        out
    }

    /// Fixed-width plain text for the E³ ASCII report commands (G80).
    /// Embedded line breaks become spaces so every record stays on one line.
    pub fn to_ascii(&self) -> String {
        let clean = |s: &str| s.chars().map(|c| if c == '\r' || c == '\n' { ' ' } else { c }).collect::<String>();
        let header: Vec<String> = self.header.iter().map(|h| clean(h)).collect();
        let rows: Vec<Vec<String>> = self.rows.iter().map(|r| r.iter().map(|c| clean(c)).collect()).collect();
        let columns = self.header.len();
        let mut widths: Vec<usize> = header.iter().map(|h| h.chars().count()).collect();
        for row in &rows {
            for (i, cell) in row.iter().enumerate().take(columns) {
                widths[i] = widths[i].max(cell.chars().count());
            }
        }
        let mut out = String::new();
        let mut write_row = |cells: &[String]| {
            for (i, cell) in cells.iter().enumerate().take(columns) {
                if i > 0 {
                    out.push_str("  ");
                }
                out.push_str(cell);
                if i + 1 < columns {
                    for _ in cell.chars().count()..widths[i] {
                        out.push(' ');
                    }
                }
            }
            out.push('\n');
        };
        write_row(&header);
        let separator: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
        write_row(&separator);
        for row in &rows {
            write_row(row);
        }
        out
    }
}

#[cfg(test)]
mod csv_tests {
    use super::Table;

    #[test]
    fn natural_keys_keep_differently_written_numbers_apart() {
        // trees and the parts list use the key as a map key: X1 and X01 are two strips
        assert_ne!(super::natural_key("X1"), super::natural_key("X01"));
        let mut v = vec!["X10", "X2", "X01", "X1"];
        v.sort_by_cached_key(|s| super::natural_key(s));
        assert_eq!(v, ["X01", "X1", "X2", "X10"]);
    }

    #[test]
    fn csv_quotes_record_separators_and_neutralizes_formula_text() {
        let t = Table {
            title: "test",
            header: vec!["Value"],
            rows: vec![
                vec!["=1+1".into()],
                vec!["  +SUM(A1:A2)".into()],
                vec!["@HYPERLINK(\"x\")".into()],
                vec!["-12.5".into()],
                vec!["a\rb".into()],
            ],
        };
        assert_eq!(t.to_csv(), "Value\n'=1+1\n'  +SUM(A1:A2)\n\"'@HYPERLINK(\"\"x\"\")\"\n-12.5\n\"a\rb\"\n");
    }

    #[test]
    fn csv_file_has_a_utf8_mark_and_the_chosen_separator() {
        let t = Table { title: "test", header: vec!["Pos", "Description"], rows: vec![vec!["1".into(), "LED Ø 22mm, red".into()]] };
        let semi = t.to_csv_file(false);
        assert!(semi.starts_with('\u{feff}'));
        assert_eq!(&semi['\u{feff}'.len_utf8()..], "Pos;Description\n1;LED Ø 22mm, red\n");
        // with a comma separator a comma in a cell is quoted
        assert_eq!(&t.to_csv_file(true)['\u{feff}'.len_utf8()..], "Pos,Description\n1,\"LED Ø 22mm, red\"\n");
    }

    #[test]
    fn g80_ascii_is_aligned_and_keeps_records_on_single_lines() {
        let t = Table {
            title: "test",
            header: vec!["Name", "Value"],
            rows: vec![vec!["A".into(), "12".into()], vec!["Long".into(), "x\ny".into()]],
        };
        assert_eq!(t.to_ascii(), "Name  Value\n----  -----\nA     12\nLong  x y\n");
    }
}

pub fn natural_key(s: &str) -> (String, u64, String) {
    let digits_at = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let (pre, rest) = s.split_at(digits_at);
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let n = rest[..end].parse::<u64>().unwrap_or(0);
    // the digits as written break ties, so names that differ only in leading zeros (-X1 and
    // -X01) or in a number too long for u64 never share a key: maps keyed by it would merge
    // them and drop one (a whole terminal strip went missing from the terminal plan)
    (pre.to_string(), n, format!("{}\u{0}{}", &rest[end..], &rest[..end]))
}

/// The project's parts list for ordering: one row per article (article number, or the
/// component where it has none) over the whole project, from the same items as the printed
/// parts list (`listpages::bom_items`), which splits the same rows per =HLA +location.
pub fn bom(p: &Project) -> Table {
    let mut groups: BTreeMap<String, Vec<crate::listpages::BomItem>> = BTreeMap::new();
    for it in crate::listpages::bom_items(p) {
        groups.entry(it.key.clone()).or_default().push(it);
    }
    // in the order of their first device, as the printed list
    let mut groups: Vec<(String, Vec<crate::listpages::BomItem>)> = groups
        .into_values()
        .map(|items| {
            let mut names: Vec<String> = items.iter().map(|i| i.designation.clone()).collect();
            names.sort_by_cached_key(|n| natural_key(n));
            // a terminal strip is listed once, as the strip (its terminals count in Qty)
            names.dedup();
            (names.join(", "), items)
        })
        .collect();
    groups.sort_by(|a, b| natural_key(&a.0).cmp(&natural_key(&b.0)));
    let mut rows = vec![];
    let mut total = 0.0;
    for (i, (names, items)) in groups.iter().enumerate() {
        let it = &items[0];
        let qty = items.len();
        let sum: f64 = items.iter().map(|x| x.price).sum();
        total += sum;
        let priced = items.iter().any(|x| x.price != 0.0);
        rows.push(vec![
            (i + 1).to_string(),
            qty.to_string(),
            it.part.clone(),
            crate::listpages::row_description(items),
            it.supplier.clone(),
            if priced { format!("{:.2}", it.price) } else { String::new() },
            if priced { format!("{:.2}", sum) } else { String::new() },
            names.clone(),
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
    devices_filtered(p, None)
}

/// Device list restricted to the tree node that invoked the command (G81).
pub fn devices_scoped(p: &Project, scope: &ProjectScope) -> Table {
    let ids = scope.device_ids(p);
    devices_filtered(p, Some(&ids))
}

fn devices_filtered(p: &Project, scope: Option<&BTreeSet<Id>>) -> Table {
    let mut list: Vec<&Device> = p.devices.values().filter(|d| scope.map(|ids| ids.contains(&d.id)).unwrap_or(true)).collect();
    list.sort_by_cached_key(|d| natural_key(&p.designation(d)));
    let mut rows = vec![];
    let mut gates_of: std::collections::HashMap<Id, Vec<&GateInst>> = Default::default();
    for g in p.gates.values() {
        gates_of.entry(g.device).or_default().push(g);
    }
    for d in list {
        let Some(c) = p.device_comp(d) else { continue };
        if c.kind == CompKind::SignalRef {
            continue;
        }
        let mut gates = gates_of.remove(&d.id).unwrap_or_default();
        gates.sort_by_key(|g| g.gate_no);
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
            p.tr(&c.description),
            p.tr(&d.function),
            format!("{placed}/{}", gates.len()),
            refs.join(" "),
        ]);
    }
    Table { title: "Device list", header: vec!["Device", "Component", "Article number", "Description", "Function", "Symbols placed", "Location"], rows }
}

pub fn pin_label(p: &Project, d: &Derived, i: usize) -> String {
    let pp = &d.pins[i];
    // L3: derived data a step behind the project may name a deleted device
    let Some(dev) = p.devices.get(&pp.device) else { return String::from("?") };
    if p.device_comp(dev).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
        return format!("→{}", dev.name);
    }
    format!("{}{}{}", p.designation(dev), p.settings.sep_pin, p.pin_name(dev, pp.pin_no))
}

/// Where a pin sits: "/page.rowcolumn".
pub fn pin_place(p: &Project, d: &Derived, i: usize) -> String {
    let pp = &d.pins[i];
    let Some(s) = p.sheet(pp.sheet) else { return String::new() };
    format!("/{}.{}", s.name, p.cell_ref(s.id, pp.pos))
}

/// The first drawn segment of a conductor (for its sheet).
fn conductor_wire<'a>(p: &'a Project, c: &crate::engine::Conductor) -> Option<&'a Wire> {
    c.wires.iter().filter_map(|w| p.wires.get(w)).next()
}

/// Connection list: every conductor (pin to pin, daisy-chained), in numbering order.
pub fn wires(p: &Project, d: &Derived) -> Table {
    let mut rows = vec![];
    for c in &d.conductors {
        let w = conductor_wire(p, c);
        let end = |e: Option<usize>| e.map(|i| pin_label(p, d, i)).unwrap_or_else(|| "open".into());
        let mat = crate::engine::conductor_material(p, c);
        let sheet = c.ends[0].map(|i| d.pins[i].sheet).or(w.map(|w| w.sheet)).and_then(|s| p.sheet(s)).map(|s| s.name.clone()).unwrap_or_default();
        rows.push(vec![
            c.number.clone(),
            d.potentials.get(c.potential).map(|x| x.signal.clone()).unwrap_or_default(),
            end(c.ends[0]),
            end(c.ends[1]),
            mat.0,
            mat.1,
            sheet,
        ]);
    }
    Table { title: "Connection list", header: vec!["Wire no.", "Signal", "From", "To", "Colour", "Cross-section", "Sheet"], rows }
}

/// Pin Table (E3 View ▸ Pin Table): every placed pin of every device, with its signal, the pins
/// its wires go to, the wire numbers and where it is drawn. Signal references are left out (they
/// are not parts). Sorted by device designation, then pin.
pub fn pins(p: &Project, d: &Derived) -> Table {
    let mut rows: Vec<((String, u64, String), u32, Vec<String>)> = vec![];
    for (i, pp) in d.pins.iter().enumerate() {
        let Some(dev) = p.devices.get(&pp.device) else { continue };
        if p.device_comp(dev).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
            continue;
        }
        let mut to: Vec<String> = vec![];
        let mut numbers: Vec<String> = vec![];
        for &ci in d.conductors_of_pin.get(&i).map(|v| v.as_slice()).unwrap_or(&[]) {
            let c = &d.conductors[ci];
            let other = if c.ends[0] == Some(i) { c.ends[1] } else { c.ends[0] };
            to.push(other.map(|o| pin_label(p, d, o)).unwrap_or_else(|| "open".into()));
            if !c.number.is_empty() && !numbers.contains(&c.number) {
                numbers.push(c.number.clone());
            }
        }
        let signal = d.pot_of_pin.get(i).and_then(|&k| d.potentials.get(k)).map(|x| x.signal.clone()).unwrap_or_default();
        let name = p.designation(dev);
        rows.push((
            natural_key(&name),
            pp.pin_no,
            vec![name, p.pin_name(dev, pp.pin_no), signal, to.join(", "), numbers.join(", "), dev.component.clone(), pin_place(p, d, i)],
        ));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    Table {
        title: "Pin list",
        header: vec!["Device", "Pin", "Signal", "Connected to", "Wire no.", "Component", "Place"],
        rows: rows.into_iter().map(|r| r.2).collect(),
    }
}

/// Wire list for the panel builder: the wires inside each panel (=HLA +location), both ends at
/// a device pin there, sorted device by device so they can be wired in turn. Wires that leave
/// the location go by cable and are in the cable and terminal lists instead.
pub fn panel_wiring(p: &Project, d: &Derived) -> Table {
    // duct route and cut length of the wires laid out on a mounting plate
    let mut routed: BTreeMap<(String, String), (String, String)> = BTreeMap::new();
    for k in 0..p.plates.len() {
        let names: BTreeMap<Id, String> = p.plates[k].ducts.iter().map(|x| (x.id, x.name.clone())).collect();
        for w in crate::wiring::panel_wires(p, d, k).0 {
            let route = w.route.iter().filter_map(|r| names.get(r).cloned()).collect::<Vec<_>>().join(" › ");
            let key = if w.from <= w.to { (w.from, w.to) } else { (w.to, w.from) };
            routed.insert(key, (route, format!("{:.0}", w.length)));
        }
    }
    let mut rows: Vec<(((String, u64, String), (String, u64, String)), Vec<String>)> = vec![];
    for c in &d.conductors {
        let [Some(a), Some(b)] = c.ends else { continue };
        let (Some(da), Some(db)) = (p.devices.get(&d.pins[a].device), p.devices.get(&d.pins[b].device)) else { continue };
        let is_ref = |x: &Device| p.device_comp(x).map(|k| k.kind == CompKind::SignalRef).unwrap_or(true);
        if is_ref(da) || is_ref(db) || da.loc != db.loc {
            continue;
        }
        // M23: a wire between two =HLAs in one panel is listed under the panel (+location)
        // alone, with both ends in full; not under whichever end came first
        let common_hla = if da.hla == db.hla { da.hla.as_str() } else { "" };
        let hla = if common_hla.is_empty() { String::new() } else { format!("{}{}", p.settings.sep_hla, common_hla) };
        let loc = if da.loc.is_empty() { String::new() } else { format!("{}{}", p.settings.sep_loc, da.loc) };
        let area = format!("{hla}{loc}");
        let rel = |i: usize| crate::listpages::relative_to(p, &pin_label(p, d, i), common_hla, &da.loc);
        // the end that sorts first is "from"
        let (a, b) = if natural_key(&rel(b)) < natural_key(&rel(a)) { (b, a) } else { (a, b) };
        let mat = crate::engine::conductor_material(p, c);
        let key = (natural_key(&area), natural_key(&rel(a)));
        let (fa, fb) = (pin_label(p, d, a), pin_label(p, d, b));
        let (route, length) = routed.get(&if fa <= fb { (fa, fb) } else { (fb, fa) }).cloned().unwrap_or_default();
        rows.push((
            key,
            vec![
                area,
                c.number.clone(),
                rel(a),
                pin_place(p, d, a),
                rel(b),
                pin_place(p, d, b),
                mat.0,
                mat.1,
                d.potentials.get(c.potential).map(|x| x.signal.clone()).filter(|s| !s.starts_with('#')).unwrap_or_default(),
                route,
                length,
                if d.chains[c.chain].confirmed { "confirmed" } else { "proposed" }.into(),
            ],
        ));
    }
    rows.sort_by(|x, y| x.0.cmp(&y.0));
    Table {
        title: "Wire list for panel builder",
        header: vec!["Panel", "Wire no.", "From", "From page", "To", "To page", "Colour", "Cross-section", "Signal", "Duct route", "Cut length mm", "Order"],
        rows: rows.into_iter().map(|r| r.1).collect(),
    }
}

/// The connection points of a placed terminal with the side each is drawn on: node 1 (and
/// every odd node of a terminal with more levels) internal, node 2 (every even node) external.
/// Terminals with four or more connection points are listed with all of them.
pub fn terminal_nodes(p: &Project, g: &GateInst) -> Vec<(usize, u32)> {
    let mut nodes: Vec<u32> = p.gate_def(g).map(|(_, gd, _)| gd.map.iter().map(|(n, _)| *n).collect()).unwrap_or_else(|| vec![1, 2]);
    nodes.sort_unstable();
    nodes.dedup();
    nodes.into_iter().map(|n| (if n % 2 == 1 { 0 } else { 1 }, n)).collect()
}

/// Destinations of a placed terminal, split [internal, external] (G25). Internal means the
/// same assignment (`=`) and location (`+`) as the terminal itself. When every destination is
/// on the same side of that rule (all in the cabinet, or all outside) the location says
/// nothing, so the drawn sides decide: node 1 internal, node 2 external.
#[allow(dead_code)] // the engine tests ask for one terminal
pub fn terminal_sides(p: &Project, d: &Derived, t: &Device, g: &GateInst) -> [Vec<String>; 2] {
    terminal_sides_in(&ReachIndex::new(p, d), p, d, t, g)
}

/// `terminal_sides` with a `ReachIndex` shared by all terminals of a list.
pub fn terminal_sides_in(ix: &ReachIndex, p: &Project, d: &Derived, t: &Device, g: &GateInst) -> [Vec<String>; 2] {
    let [a, b] = terminal_sides_dev(ix, p, d, t, g);
    [a.into_iter().map(|x| x.0).collect(), b.into_iter().map(|x| x.0).collect()]
}

/// `terminal_sides_in` with the device of every target.
pub fn terminal_sides_dev(ix: &ReachIndex, p: &Project, d: &Derived, t: &Device, g: &GateInst) -> [Vec<(String, Id)>; 2] {
    let mut dest: Vec<(usize, Option<bool>, String, Id)> = vec![];
    for (side, node_no) in terminal_nodes(p, g) {
        let Some(&pi) = d.pin_index.get(&(g.id, node_no)) else { continue };
        // follow the drawn conductors from this connection point only, never through the
        // terminal itself, so the numbering setting cannot move destinations between sides
        for o in ix.reached_from(d, pi, t.id) {
            if d.pins[o].device == t.id {
                continue;
            }
            let Some(od) = p.devices.get(&d.pins[o].device) else { continue };
            // a signal reference has no place of its own
            let same = if p.device_comp(od).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
                None
            } else {
                Some(od.hla == t.hla && od.loc == t.loc)
            };
            let label = pin_label(p, d, o);
            if !dest.iter().any(|x| x.2 == label) {
                dest.push((side, same, label, od.id));
            }
        }
    }
    let mixed = dest.iter().any(|x| x.1 == Some(true)) && dest.iter().any(|x| x.1 == Some(false));
    let mut sides: [Vec<(String, Id)>; 2] = [vec![], vec![]];
    for (side, same, label, dev) in dest {
        let s = match (mixed, same) {
            (true, Some(true)) => 0,
            (true, Some(false)) => 1,
            _ => side,
        };
        sides[s].push((label, dev));
    }
    sides
}

pub fn terminals(p: &Project, d: &Derived) -> Table {
    terminals_filtered(p, d, None)
}

/// Terminal plan restricted to the invoking sheet, folder, device, or strip (G81).
pub fn terminals_scoped(p: &Project, d: &Derived, scope: &ProjectScope) -> Table {
    let ids = scope.device_ids(p);
    terminals_filtered(p, d, Some(&ids))
}

fn terminals_filtered(p: &Project, d: &Derived, scope: Option<&BTreeSet<Id>>) -> Table {
    let mut strips: BTreeMap<(String, u64, String), String> = BTreeMap::new();
    for dev in p.devices.values() {
        if scope.map(|ids| ids.contains(&dev.id)).unwrap_or(true) && p.device_comp(dev).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
            let des = p.designation(dev);
            strips.entry(natural_key(&des)).or_insert(des);
        }
    }
    let mut rows = vec![];
    let ix = ReachIndex::new(p, d);
    let by_strip = p.terminal_strips();
    let placed = p.placed_gates_by_device();
    for (_, strip) in strips {
        let term_ids = by_strip.get(&strip).cloned().unwrap_or_default();
        for id in term_ids {
            if scope.map(|ids| !ids.contains(&id)).unwrap_or(false) {
                continue;
            }
            let Some(t) = p.devices.get(&id) else { continue };
            let tno = t.pin_names.values().next().cloned().unwrap_or_default();
            let gate = placed.get(&t.id).and_then(|v| v.first().copied());
            let Some(g) = gate else {
                rows.push(vec![strip.clone(), tno, String::new(), String::new(), String::new(), "not placed".into(), String::new(), String::new()]);
                continue;
            };
            let [int_dev, ext_dev] = terminal_sides_dev(&ix, p, d, t, g);
            let int_ids: Vec<Id> = int_dev.iter().map(|x| x.1).collect();
            let ext_ids: Vec<Id> = ext_dev.iter().map(|x| x.1).collect();
            let mut signal = String::new();
            let mut int_f: Vec<String> = vec![];
            let mut ext_f: Vec<String> = vec![];
            for (side_idx, node_no) in crate::reports::terminal_nodes(p, g) {
                if let Some(&pi) = d.pin_index.get(&(g.id, node_no)) {
                    let s = &d.potentials[d.pot_of_pin[pi]].signal;
                    if signal.is_empty() || signal.starts_with('#') {
                        signal = s.clone();
                    }
                    for &k in d.conductors_of_pin.get(&pi).into_iter().flatten() {
                        let c = &d.conductors[k];
                        if c.number.is_empty() {
                            continue;
                        }
                        let other_dev = match c.ends {
                            [Some(a), Some(b)] if a == pi => Some(d.pins[b].device),
                            [Some(a), Some(b)] if b == pi => Some(d.pins[a].device),
                            _ => None,
                        };
                        let is_int = match other_dev {
                            Some(od) if int_ids.contains(&od) && !ext_ids.contains(&od) => true,
                            Some(od) if ext_ids.contains(&od) && !int_ids.contains(&od) => false,
                            _ => side_idx == 0,
                        };
                        let dst = if is_int { &mut int_f } else { &mut ext_f };
                        if !dst.contains(&c.number) {
                            dst.push(c.number.clone());
                        }
                    }
                }
            }
            let int_s: Vec<String> = int_dev.into_iter().map(|x| x.0).collect();
            let ext_s: Vec<String> = ext_dev.into_iter().map(|x| x.0).collect();
            rows.push(vec![
                strip.clone(),
                tno,
                signal,
                int_s.join(", "),
                ext_s.join(", "),
                gate_ref(p, g, None),
                int_f.join(" / "),
                ext_f.join(" / "),
            ]);
        }
    }
    Table {
        title: "Terminal plan",
        header: vec!["Strip", "Terminal", "Signal", "Internal destination", "External destination", "Location", "Internal ferrule", "External ferrule"],
        rows,
    }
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
        ReportKind::Cables => crate::wiring::cable_table(p),
        ReportKind::WireList => panel_wiring(p, d),
        ReportKind::Pins => pins(p, d),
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

/// Names for `n` pages of `kind`: BOM.1, TP.1 … or, once renumbered with the sheets
/// (`serial_reports`), the page serial.
pub fn report_names(p: &Project, kind: ReportKind, n: usize) -> Vec<String> {
    if !p.settings.serial_reports.contains(&kind) {
        return (0..n as u32).map(|pg| report_sheet_name(p, kind, pg)).collect();
    }
    let mut v = p.serial_report_names(kind);
    let mut next = v.last().and_then(|x| x.parse::<u32>().ok()).unwrap_or(0) + 1;
    while v.len() < n {
        v.push(next.to_string());
        next += 1;
    }
    v.truncate(n);
    v
}

pub fn report_sheet_name(p: &Project, kind: ReportKind, page: u32) -> String {
    // G58: a prefix of the project's own, written straight before the number (B1, AC1, V1)
    if let Some(pref) = p.settings.report_prefixes.get(&kind).map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let start = if kind == ReportKind::Terminals { p.settings.terminal_plan_start } else { 1 };
        return format!("{pref}{}", start + page);
    }
    if kind == ReportKind::Terminals {
        let pref = p.settings.terminal_plan_prefix.trim();
        let start = p.settings.terminal_plan_start;
        if pref.is_empty() {
            (start + page).to_string()
        } else {
            format!("{pref}.{}", start + page)
        }
    } else {
        format!("{}.{}", kind.prefix(), page + 1)
    }
}

pub fn update_report_sheets(p: &mut Project, d: &Derived, kind: ReportKind) -> Option<Id> {
    // the contents list themselves: adding a page can need another one (a few rounds at most)
    for _ in 0..4 {
        let data = crate::listpages::ReportData::new(p, d, kind);
        let titles = data.page_titles(p, kind);
        let hlas = data.page_hlas(p, kind);
        lay_out_report_pages(p, kind, &titles, &hlas);
        // frozen with the sheets as they are now (the contents include their own pages)
        let data = if kind == ReportKind::Contents { crate::listpages::ReportData::new(p, d, kind) } else { data };
        let settled = kind != ReportKind::Contents || data.page_titles(p, kind).len() == titles.len();
        p.report_data.insert(kind, data);
        if settled {
            break;
        }
    }
    p.touch();
    p.sheets.iter().find(|s| s.report == Some(kind)).map(|s| s.id)
}

/// Make the sheets of `kind` the pages `titles` asks for: drop surplus pages, add missing ones,
/// number and name them. A page of an =HLA (`hlas`) goes after that =HLA's last sheet and
/// takes its =HLA, so the parts list and terminal plans of each structure follow its
/// schematics; other pages stay where the list was (new lists: contents after the cover
/// sheet, others at the end).
fn lay_out_report_pages(p: &mut Project, kind: ReportKind, titles: &[String], hlas: &[String]) {
    let need = titles.len();
    let first_at = p.sheets.iter().position(|s| s.report == Some(kind));
    let default_at = if kind == ReportKind::Contents { p.sheets.iter().position(|s| s.doc_type != DocType::Cover).unwrap_or(p.sheets.len()) } else { p.sheets.len() };
    let at = first_at.unwrap_or(default_at);
    // the sheet the list's own pages follow (None: the very start)
    let mut anchor: Option<Id> = p.sheets[..at].iter().rev().find(|s| s.report != Some(kind)).map(|s| s.id);
    let mut have: Vec<Sheet> = vec![];
    p.sheets.retain(|s| {
        if s.report == Some(kind) {
            have.push(s.clone());
            false
        } else {
            true
        }
    });
    // drop surplus pages
    for s in have.iter().skip(need) {
        // M23: nothing of a dropped page stays behind
        p.clear_sheet_content(s.id);
    }
    have.truncate(need);
    for page in 0..need {
        let mut s = if page < have.len() {
            have[page].clone()
        } else {
            let id = p.add_sheet("", kind.title(), DocType::Report);
            let mut s = p.sheets.pop().unwrap();
            s.report = Some(kind);
            s.id = id;
            s
        };
        // number pages and names: BOM.1, BOM.2, ... (or custom prefix/start for Terminals, G43),
        // or continuing the page serial after Sheet Renumber
        s.report_page = page as u32;
        s.title = titles.get(page).cloned().unwrap_or_else(|| kind.title().to_string());
        s.doc_type = DocType::Report;
        let hla = hlas.get(page).cloned().unwrap_or_default();
        // after the =HLA's sheets and its lists that come before this one (parts list, then
        // terminal plan), whatever order they are regenerated in
        let rank = |k: ReportKind| ReportKind::ALL.iter().position(|x| *x == k).unwrap_or(usize::MAX);
        let after_hla = if hla.is_empty() { None } else { p.sheets.iter().rposition(|x| x.hla == hla && x.report.map(|k| rank(k) <= rank(kind)).unwrap_or(true)) };
        if kind != ReportKind::Contents {
            s.hla = hla.clone();
        }
        match after_hla {
            Some(i) => p.sheets.insert(i + 1, s),
            None => {
                let i = anchor.and_then(|a| p.sheets.iter().position(|x| x.id == a)).map(|i| i + 1).unwrap_or(0);
                anchor = Some(s.id);
                p.sheets.insert(i, s);
            }
        }
    }
    // names once the pages sit where they go: a serial name follows the sheet before the page
    let names = report_names(p, kind, need);
    for (page, s) in p.sheets.iter_mut().filter(|s| s.report == Some(kind)).enumerate() {
        s.name = names.get(page).cloned().unwrap_or_else(|| format!("{}.{}", kind.prefix(), page + 1));
    }
}

/// Lists whose sheets no longer show what the project gives now (their data, page count, titles
/// or names differ). Report sheets are not redone by themselves: they are marked out of date
/// and the user regenerates them (Tools ▸ Regenerate Reports).
pub fn stale_reports(p: &Project, d: &Derived) -> Vec<ReportKind> {
    let mut out = vec![];
    for kind in ReportKind::ALL {
        let have: Vec<(String, String)> = p.sheets.iter().filter(|s| s.report == Some(kind)).map(|s| (s.title.clone(), s.name.clone())).collect();
        if have.is_empty() {
            continue;
        }
        let live = crate::listpages::ReportData::new(p, d, kind);
        let titles = live.page_titles(p, kind);
        let names = report_names(p, kind, titles.len());
        let want: Vec<(String, String)> = titles.into_iter().zip(names).collect();
        if want != have || p.report_data.get(&kind) != Some(&live) {
            out.push(kind);
        }
    }
    out
}

/// An older project has report sheets but no frozen data: keep what they show now.
pub fn freeze_missing_reports(p: &mut Project, d: &Derived) {
    for kind in ReportKind::ALL {
        if !p.report_data.contains_key(&kind) && p.sheets.iter().any(|s| s.report == Some(kind)) {
            let data = crate::listpages::ReportData::new(p, d, kind);
            p.report_data.insert(kind, data);
        }
    }
}

/// Regenerate the given lists (all lists with sheets when `kinds` is empty); the contents go
/// last since they list every sheet. Returns the lists regenerated.
pub fn regenerate_reports(p: &mut Project, kinds: &[ReportKind]) -> Vec<ReportKind> {
    let mut todo: Vec<ReportKind> = ReportKind::ALL.into_iter().filter(|k| p.sheets.iter().any(|s| s.report == Some(*k))).filter(|k| kinds.is_empty() || kinds.contains(k)).collect();
    // new or removed pages change the contents too
    if todo.iter().any(|k| *k != ReportKind::Contents) && p.sheets.iter().any(|s| s.report == Some(ReportKind::Contents)) && !todo.contains(&ReportKind::Contents) {
        todo.push(ReportKind::Contents);
    }
    todo.sort_by_key(|k| *k == ReportKind::Contents);
    for kind in &todo {
        let d = crate::engine::compute(p);
        update_report_sheets(p, &d, *kind);
    }
    todo
}

/// Modification list: every change documented by the releases, newest release first.
pub fn changes(p: &Project) -> Table {
    let mut rows = vec![];
    for r in p.revisions.iter().rev() {
        // only the kinds of change the user lists (Revision Management ▸ List Changes)
        let listed = p.listed_changes(&r.changes);
        if listed.is_empty() {
            rows.push(vec![r.index(), r.date.clone(), r.user.clone(), String::new(), String::new(), if r.text.is_empty() { "release".into() } else { r.text.clone() }]);
            continue;
        }
        for c in listed {
            rows.push(vec![r.index(), r.date.clone(), r.user.clone(), c.sheet_name.clone(), c.object.clone(), c.what.clone()]);
        }
    }
    Table { title: "Modification list", header: vec!["Index", "Date", "Name", "Sheet", "Object", "Change"], rows }
}

type PosKey = (i64, i64);

fn pos_key(q: [f32; 2]) -> PosKey {
    ((q[0] * 20.0).round() as i64, (q[1] * 20.0).round() as i64)
}

/// Pins by position and wire adjacency by node position, for every sheet, built once so a
/// terminal plan walks every terminal without rescanning the whole project per terminal.
pub struct ReachIndex {
    at: std::collections::HashMap<(Id, PosKey), Vec<usize>>,
    adj: std::collections::HashMap<(Id, PosKey), Vec<PosKey>>,
    /// signal reference pins (index into `Derived::pins`) → the reference's name
    ref_name: std::collections::HashMap<usize, String>,
    /// signal reference pins by name: where a connection continues on other sheets
    refs: std::collections::HashMap<String, Vec<usize>>,
}

impl ReachIndex {
    pub fn new(p: &Project, d: &Derived) -> Self {
        let mut at: std::collections::HashMap<(Id, PosKey), Vec<usize>> = Default::default();
        let mut ref_name: std::collections::HashMap<usize, String> = Default::default();
        let mut refs: std::collections::HashMap<String, Vec<usize>> = Default::default();
        for (i, pp) in d.pins.iter().enumerate() {
            at.entry((pp.sheet, pos_key(pp.pos))).or_default().push(i);
            if let Some(dev) = p.devices.get(&pp.device) {
                if !dev.name.is_empty() && p.device_comp(dev).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
                    ref_name.insert(i, dev.name.clone());
                    refs.entry(dev.name.clone()).or_default().push(i);
                }
            }
        }
        let mut adj: std::collections::HashMap<(Id, PosKey), Vec<PosKey>> = Default::default();
        for w in p.wires.values() {
            let (Some(a), Some(b)) = (p.nodes.get(&w.a), p.nodes.get(&w.b)) else { continue };
            let (ka, kb) = (pos_key([a.x, a.y]), pos_key([b.x, b.y]));
            adj.entry((w.sheet, ka)).or_default().push(kb);
            adj.entry((w.sheet, kb)).or_default().push(ka);
        }
        ReachIndex { at, adj, ref_name, refs }
    }

    /// Device pins reached from pin `start` along drawn connection lines, not passing through
    /// any connection point of device `stop` (the terminal whose sides are asked for). Pins
    /// touching each other directly count as reached. A signal reference continues the walk
    /// at its counterparts on other sheets, so the destination is the device there, not the
    /// arrow; a reference without a counterpart is itself the destination.
    pub fn reached_from(&self, d: &Derived, start: usize, stop: Id) -> Vec<usize> {
        let sp = &d.pins[start];
        let k0 = (sp.sheet, pos_key(sp.pos));
        let mut out: Vec<usize> = vec![];
        let mut seen: std::collections::HashSet<(Id, PosKey)> = Default::default();
        let mut queue = std::collections::VecDeque::from([k0]);
        while let Some(k) = queue.pop_front() {
            if !seen.insert(k) {
                continue;
            }
            let here: &[usize] = self.at.get(&k).map(|v| v.as_slice()).unwrap_or(&[]);
            // another connection point of the terminal ends the walk (except where we started)
            if k != k0 && here.iter().any(|&i| d.pins[i].device == stop) {
                continue;
            }
            for &i in here {
                if d.pins[i].device == stop || out.contains(&i) {
                    continue;
                }
                let partners: &[usize] = self.ref_name.get(&i).and_then(|n| self.refs.get(n)).map(|v| v.as_slice()).unwrap_or(&[]);
                if partners.len() > 1 {
                    for &j in partners.iter().filter(|&&j| j != i) {
                        queue.push_back((d.pins[j].sheet, pos_key(d.pins[j].pos)));
                    }
                } else {
                    out.push(i);
                }
            }
            for &n in self.adj.get(&k).map(|v| v.as_slice()).unwrap_or(&[]) {
                if !seen.contains(&(k.0, n)) {
                    queue.push_back((k.0, n));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod pin_table_tests {
    use super::*;

    #[test]
    fn g127_pin_table_lists_every_placed_part_pin_with_its_signal_and_far_end() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let d = crate::engine::compute(&p);
        let t = pins(&p, &d);
        let part_pins = d
            .pins
            .iter()
            .filter(|pp| p.devices.get(&pp.device).is_some_and(|dv| p.device_comp(dv).map(|c| c.kind != CompKind::SignalRef).unwrap_or(true)))
            .count();
        assert!(part_pins > 0);
        assert_eq!(t.rows.len(), part_pins, "one row per placed part pin");
        assert_eq!(t.header.len(), t.rows[0].len());
        // every wired pin names the pin at the other end of each of its wires, and that pin's
        // row names this one back
        let mut checked = 0;
        for (ci, c) in d.conductors.iter().enumerate() {
            let [Some(a), Some(b)] = c.ends else { continue };
            let (la, lb) = (pin_label(&p, &d, a), pin_label(&p, &d, b));
            if la.starts_with('→') || lb.starts_with('→') {
                continue;
            }
            // a terminal has two connection points with one pin name: any of its rows
            let rows_of = |i: usize| {
                let dev = &p.devices[&d.pins[i].device];
                t.rows.iter().filter(|r| r[0] == p.designation(dev) && r[1] == p.pin_name(dev, d.pins[i].pin_no)).cloned().collect::<Vec<_>>()
            };
            assert!(rows_of(a).iter().any(|r| r[3].contains(&lb)), "conductor {ci}: {la} goes to {lb}");
            assert!(rows_of(b).iter().any(|r| r[3].contains(&la)), "conductor {ci}: {lb} goes to {la}");
            let sig = &d.potentials[c.potential].signal;
            assert!(rows_of(a).iter().all(|r| &r[2] == sig));
            checked += 1;
        }
        assert!(checked > 5, "{checked} conductors checked");
        // sorted by device then pin
        let keys: Vec<_> = t.rows.iter().map(|r| natural_key(&r[0])).collect();
        assert!(keys.windows(2).all(|w| w[0] <= w[1]));
    }
}
