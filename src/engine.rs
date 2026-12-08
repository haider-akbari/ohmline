//! Electrical intelligence: connectivity, signals, cross-references, numbering, checks.
//! Everything here is derived from the project records; nothing reads graphics.

use crate::geom::xform;
use crate::model::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Debug)]
pub struct PinPoint {
    pub gate: Id,
    pub device: Id,
    pub node_no: u32,
    pub pin_no: u32,
    pub sheet: Id,
    pub pos: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct Potential {
    pub signal: String,
    pub user: bool,
    pub pins: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct WireNet {
    pub wires: Vec<Id>,
    pub pins: Vec<usize>,
    pub potential: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub severity: Severity,
    pub text: String,
    pub sheet: Option<Id>,
    pub at: Option<[f32; 2]>,
}

#[derive(Default)]
pub struct Derived {
    pub rev: u64,
    pub pins: Vec<PinPoint>,
    pub pin_index: HashMap<(Id, u32), usize>,
    pub potentials: Vec<Potential>,
    pub pot_of_pin: Vec<usize>,
    pub pot_of_node: HashMap<Id, usize>,
    pub wirenets: Vec<WireNet>,
    pub wirenet_of_wire: HashMap<Id, usize>,
    /// wires + pins meeting at each node
    pub node_degree: HashMap<Id, usize>,
    pub pin_connected: Vec<bool>,
    pub checks: Vec<Check>,
}

struct Uf(Vec<usize>);
impl Uf {
    fn new(n: usize) -> Self {
        Uf((0..n).collect())
    }
    fn find(&mut self, x: usize) -> usize {
        let mut r = x;
        while self.0[r] != r {
            r = self.0[r];
        }
        let mut c = x;
        while self.0[c] != r {
            let n = self.0[c];
            self.0[c] = r;
            c = n;
        }
        r
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.0[ra.max(rb)] = ra.min(rb);
        }
    }
}

fn key(sheet: Id, p: [f32; 2]) -> (Id, i64, i64) {
    (sheet, (p[0] * 20.0).round() as i64, (p[1] * 20.0).round() as i64)
}

pub fn pin_points(p: &Project) -> Vec<PinPoint> {
    let mut out = vec![];
    for g in p.gates.values() {
        let Some(sheet) = g.sheet else { continue };
        let Some((_comp, gd, sym)) = p.gate_def(g) else { continue };
        for (node_no, pin_no) in &gd.map {
            if let Some(n) = sym.node(*node_no) {
                out.push(PinPoint {
                    gate: g.id,
                    device: g.device,
                    node_no: *node_no,
                    pin_no: *pin_no,
                    sheet,
                    pos: xform([n.x, n.y], g.rot, [g.x, g.y]),
                });
            }
        }
    }
    out
}

pub fn compute(p: &Project) -> Derived {
    let pins = pin_points(p);
    let np = pins.len();
    let node_ids: Vec<Id> = p.nodes.keys().copied().collect();
    let node_idx: HashMap<Id, usize> = node_ids.iter().enumerate().map(|(i, id)| (*id, np + i)).collect();
    let total = np + node_ids.len();

    let mut pot = Uf::new(total);
    let mut wn = Uf::new(total);

    // spatial hash of pins
    let mut at: HashMap<(Id, i64, i64), Vec<usize>> = HashMap::new();
    for (i, pp) in pins.iter().enumerate() {
        at.entry(key(pp.sheet, pp.pos)).or_default().push(i);
    }
    let mut node_degree: HashMap<Id, usize> = HashMap::new();
    let mut pin_connected = vec![false; np];

    // wires
    for w in p.wires.values() {
        if let (Some(&a), Some(&b)) = (node_idx.get(&w.a), node_idx.get(&w.b)) {
            pot.union(a, b);
            wn.union(a, b);
            *node_degree.entry(w.a).or_default() += 1;
            *node_degree.entry(w.b).or_default() += 1;
        }
    }
    // nodes on pins
    for n in p.nodes.values() {
        if let Some(list) = at.get(&key(n.sheet, [n.x, n.y])) {
            let ni = node_idx[&n.id];
            for &pi in list {
                pot.union(ni, pi);
                wn.union(ni, pi);
                if node_degree.get(&n.id).copied().unwrap_or(0) > 0 {
                    pin_connected[pi] = true;
                }
                *node_degree.entry(n.id).or_default() += 1;
            }
        }
    }
    // pins touching pins directly (symbols placed pin-on-pin)
    for list in at.values() {
        if list.len() > 1 {
            for w in list.windows(2) {
                pot.union(w[0], w[1]);
                wn.union(w[0], w[1]);
            }
            for &i in list {
                pin_connected[i] = true;
            }
        }
    }
    // same device pin shown at several nodes (terminal pass-through, pin views)
    let mut by_devpin: HashMap<(Id, u32), Vec<usize>> = HashMap::new();
    for (i, pp) in pins.iter().enumerate() {
        by_devpin.entry((pp.device, pp.pin_no)).or_default().push(i);
    }
    for ((dev, _), list) in &by_devpin {
        let is_term = p
            .devices
            .get(dev)
            .and_then(|d| p.device_comp(d))
            .map(|c| c.kind == CompKind::Terminal)
            .unwrap_or(false);
        for w in list.windows(2) {
            pot.union(w[0], w[1]);
            if !(is_term && p.settings.terminals_interrupt) {
                wn.union(w[0], w[1]);
            }
        }
    }
    // signal references with the same name join one potential (across sheets). They do not
    // join wire nets: a wire net is a set of physical conductors, which end at the reference (G24).
    let mut by_sig: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, pp) in pins.iter().enumerate() {
        if let Some(d) = p.devices.get(&pp.device) {
            if p.device_comp(d).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
                by_sig.entry(d.name.clone()).or_default().push(i);
            }
        }
    }
    for list in by_sig.values() {
        for w in list.windows(2) {
            pot.union(w[0], w[1]);
        }
    }

    // ── potentials and signal names ──
    let sheet_order: HashMap<Id, usize> = p.sheets.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let pin_sort_key = |i: usize| -> (usize, i64, i64) {
        let pp = &pins[i];
        (sheet_order.get(&pp.sheet).copied().unwrap_or(9999), (pp.pos[0] * 100.0) as i64, (pp.pos[1] * 100.0) as i64)
    };
    let mut root_to_pot: BTreeMap<usize, usize> = BTreeMap::new();
    let mut potentials: Vec<Potential> = vec![];
    let mut pot_of_pin = vec![0; np];
    let mut pin_order: Vec<usize> = (0..np).collect();
    pin_order.sort_by_key(|&i| pin_sort_key(i));
    for &i in &pin_order {
        let r = pot.find(i);
        let pi = *root_to_pot.entry(r).or_insert_with(|| {
            potentials.push(Potential { signal: String::new(), user: false, pins: vec![] });
            potentials.len() - 1
        });
        potentials[pi].pins.push(i);
        pot_of_pin[i] = pi;
    }
    let mut pot_of_node = HashMap::new();
    for (k, id) in node_ids.iter().enumerate() {
        let r = pot.find(np + k);
        let pi = *root_to_pot.entry(r).or_insert_with(|| {
            potentials.push(Potential { signal: String::new(), user: false, pins: vec![] });
            potentials.len() - 1
        });
        pot_of_node.insert(*id, pi);
    }
    let mut checks = vec![];
    let mut sys = 0;
    for (pi, potl) in potentials.iter_mut().enumerate() {
        let mut names: BTreeSet<String> = BTreeSet::new();
        for &i in &potl.pins {
            if let Some(d) = p.devices.get(&pins[i].device) {
                if p.device_comp(d).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
                    names.insert(d.name.clone());
                }
            }
        }
        if let Some(first) = names.iter().next() {
            potl.signal = first.clone();
            potl.user = true;
            if names.len() > 1 {
                let i0 = potl.pins[0];
                checks.push(Check {
                    severity: Severity::Error,
                    text: format!(
                        "Signal conflict: one potential carries several signal names ({})",
                        names.iter().cloned().collect::<Vec<_>>().join(", ")
                    ),
                    sheet: Some(pins[i0].sheet),
                    at: Some(pins[i0].pos),
                });
            }
        } else {
            sys += 1;
            potl.signal = format!("#{sys}");
        }
        let _ = pi;
    }

    // ── wire nets ──
    let mut root_to_wn: BTreeMap<usize, usize> = BTreeMap::new();
    let mut wirenets: Vec<WireNet> = vec![];
    let mut wirenet_of_wire = HashMap::new();
    for w in p.wires.values() {
        let Some(&a) = node_idx.get(&w.a) else { continue };
        let r = wn.find(a);
        let k = *root_to_wn.entry(r).or_insert_with(|| {
            wirenets.push(WireNet { wires: vec![], pins: vec![], potential: pot_of_node.get(&w.a).copied().unwrap_or(0) });
            wirenets.len() - 1
        });
        wirenets[k].wires.push(w.id);
        wirenet_of_wire.insert(w.id, k);
    }
    for &i in &pin_order {
        let r = wn.find(i);
        if let Some(&k) = root_to_wn.get(&r) {
            wirenets[k].pins.push(i);
        }
    }

    let pin_index = pins.iter().enumerate().map(|(i, pp)| ((pp.gate, pp.node_no), i)).collect();
    let mut d = Derived {
        rev: p.rev,
        pins,
        pin_index,
        potentials,
        pot_of_pin,
        pot_of_node,
        wirenets,
        wirenet_of_wire,
        node_degree,
        pin_connected,
        checks,
    };
    run_checks(p, &mut d);
    d
}

// ───────────────────────────── cross references ─────────────────────────────

/// "/sheet.column" with "=HLA+LOC" prefix when it differs from the viewing sheet.
pub fn gate_ref(p: &Project, g: &GateInst, from_sheet: Option<Id>) -> String {
    let Some(sid) = g.sheet else { return String::new() };
    let Some(sheet) = p.sheet(sid) else { return String::new() };
    let mut s = String::new();
    let view = from_sheet.and_then(|f| p.sheet(f));
    let (vh, vl) = view.map(|v| (v.hla.as_str(), v.loc.as_str())).unwrap_or(("", ""));
    if !sheet.hla.is_empty() && sheet.hla != vh {
        s += &p.settings.sep_hla;
        s += &sheet.hla;
    }
    if !sheet.loc.is_empty() && sheet.loc != vl {
        s += &p.settings.sep_loc;
        s += &sheet.loc;
    }
    format!("{s}/{}.{}{}", sheet.name, p.frame.row_of(g.y), p.frame.column_of(g.x))
}

/// Reference to master for a slave gate (text type 16).
pub fn master_ref(p: &Project, g: &GateInst) -> String {
    let Some((comp, _, _)) = p.gate_def(g) else { return String::new() };
    let Some(m) = comp.master_of(g.gate_no) else { return String::new() };
    p.gates
        .values()
        .find(|x| x.device == g.device && x.gate_no == m)
        .map(|mg| gate_ref(p, mg, g.sheet))
        .unwrap_or_default()
}

/// References to slaves, positional (n-th text ↔ n-th slave), text type 18.
pub fn slave_refs(p: &Project, g: &GateInst) -> Vec<String> {
    let Some((_, gd, _)) = p.gate_def(g) else { return vec![] };
    gd.slaves
        .iter()
        .map(|s| {
            p.gates
                .values()
                .find(|x| x.device == g.device && x.gate_no == *s)
                .map(|sg| gate_ref(p, sg, g.sheet))
                .unwrap_or_default()
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct MirrorLine {
    pub kind: String,
    pub pins: Vec<(String, String)>,
    pub reference: String,
}

/// Contact mirror under a master: each slave with its contact kind, pin pairs and location.
pub fn contact_mirror(p: &Project, g: &GateInst) -> Vec<MirrorLine> {
    let Some((comp, gd, _)) = p.gate_def(g) else { return vec![] };
    let Some(dev) = p.devices.get(&g.device) else { return vec![] };
    let mut out = vec![];
    for s in &gd.slaves {
        let Some(sgd) = comp.gate(*s) else { continue };
        let kind = p
            .library
            .symbol(&sgd.symbol)
            .map(|sy| sy.description.split_whitespace().next().unwrap_or("").to_string())
            .unwrap_or_default();
        let mut pairs = vec![];
        let mut it = sgd.map.iter();
        while let (Some(a), Some(b)) = (it.next(), it.next()) {
            pairs.push((p.pin_name(dev, a.1), p.pin_name(dev, b.1)));
        }
        let reference = p
            .gates
            .values()
            .find(|x| x.device == g.device && x.gate_no == *s)
            .map(|sg| gate_ref(p, sg, g.sheet))
            .unwrap_or_default();
        out.push(MirrorLine { kind, pins: pairs, reference });
    }
    out
}

/// Other occurrences of the same signal reference (text type 1037).
pub fn signal_ref_targets(p: &Project, g: &GateInst) -> String {
    let Some(dev) = p.devices.get(&g.device) else { return String::new() };
    let mut refs: Vec<(usize, String)> = p
        .gates
        .values()
        .filter(|x| x.id != g.id && x.sheet.is_some() && x.sheet != g.sheet)
        .filter(|x| {
            p.devices
                .get(&x.device)
                .map(|d| d.name == dev.name && p.device_comp(d).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false))
                .unwrap_or(false)
        })
        .map(|x| (p.sheet_index(x.sheet.unwrap()), gate_ref(p, x, g.sheet)))
        .collect();
    refs.sort();
    refs.dedup();
    refs.into_iter().map(|r| r.1).collect::<Vec<_>>().join(" ")
}

// ───────────────────────────── numbering ─────────────────────────────

/// Automatic wire numbering. Returns how many nets received a new number.
pub fn number_wires(p: &mut Project) -> usize {
    let d = compute(p);
    let sheet_order: HashMap<Id, usize> = p.sheets.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let mut used: BTreeSet<String> = p.wires.values().filter(|w| !w.number.is_empty()).map(|w| w.number.clone()).collect();
    let mut order: Vec<usize> = (0..d.wirenets.len()).collect();
    let key = |k: usize| -> (usize, i64, i64) {
        let wnet = &d.wirenets[k];
        if let Some(&pi) = wnet.pins.first() {
            let pp = &d.pins[pi];
            return (sheet_order.get(&pp.sheet).copied().unwrap_or(9999), (pp.pos[0] * 100.0) as i64, (pp.pos[1] * 100.0) as i64);
        }
        let w = &p.wires[&wnet.wires[0]];
        let n = &p.nodes[&w.a];
        (sheet_order.get(&n.sheet).copied().unwrap_or(9999), (n.x * 100.0) as i64, (n.y * 100.0) as i64)
    };
    order.sort_by_key(|&k| key(k));
    let mut counter = p.settings.number_start;
    let mut last_sheet: Option<Id> = None;
    let mut assigned = 0;
    for k in order {
        let wnet = &d.wirenets[k];
        let existing = wnet.wires.iter().filter_map(|w| p.wires.get(w)).find(|w| !w.number.is_empty()).map(|w| w.number.clone());
        let pot = &d.potentials[wnet.potential];
        let first_sheet = wnet
            .pins
            .first()
            .map(|&i| d.pins[i].sheet)
            .or_else(|| wnet.wires.first().map(|w| p.wires[w].sheet))
            .unwrap_or(0);
        if p.settings.numbering == WireNumbering::SheetNumber && last_sheet != Some(first_sheet) {
            counter = p.settings.number_start;
            last_sheet = Some(first_sheet);
        }
        let num = if let Some(e) = existing {
            e
        } else {
            assigned += 1;
            if p.settings.numbering == WireNumbering::Signal || (pot.user && !p.settings.number_all) {
                pot.signal.clone()
            } else {
                let sheet_name = p.sheet(first_sheet).map(|s| s.name.clone()).unwrap_or_default();
                loop {
                    let cand = match p.settings.numbering {
                        WireNumbering::SheetNumber => format!("{sheet_name}.{counter}"),
                        _ => counter.to_string(),
                    };
                    counter += 1;
                    if !used.contains(&cand) {
                        used.insert(cand.clone());
                        break cand;
                    }
                }
            }
        };
        for wid in &wnet.wires {
            if let Some(w) = p.wires.get_mut(wid) {
                w.number = num.clone();
            }
        }
    }
    p.touch();
    assigned
}

pub fn clear_wire_numbers(p: &mut Project) {
    for w in p.wires.values_mut() {
        w.number.clear();
    }
    p.touch();
}

// ───────────────────────────── checks ─────────────────────────────

fn run_checks(p: &Project, d: &mut Derived) {
    let mut out = std::mem::take(&mut d.checks);
    // duplicate designations (terminals share a strip name, signal refs share names)
    let mut seen: HashMap<String, usize> = HashMap::new();
    for dev in p.devices.values() {
        let kind = p.device_comp(dev).map(|c| c.kind);
        if kind == Some(CompKind::Device) {
            *seen.entry(p.designation(dev)).or_default() += 1;
        }
    }
    for (name, n) in &seen {
        if *n > 1 {
            out.push(Check { severity: Severity::Error, text: format!("Device designation {name} is used {n} times"), sheet: None, at: None });
        }
    }
    // duplicate terminal numbers within a strip
    let mut term: HashMap<(String, String), usize> = HashMap::new();
    for dev in p.devices.values() {
        if p.device_comp(dev).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
            for v in dev.pin_names.values().take(1) {
                *term.entry((p.designation(dev), v.clone())).or_default() += 1;
            }
        }
    }
    for ((strip, t), n) in &term {
        if *n > 1 {
            out.push(Check { severity: Severity::Error, text: format!("Terminal {strip}:{t} exists {n} times"), sheet: None, at: None });
        }
    }
    // unconnected pins
    for (i, pp) in d.pins.iter().enumerate() {
        if !d.pin_connected[i] {
            let dev = &p.devices[&pp.device];
            if p.device_comp(dev).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
                out.push(Check {
                    severity: Severity::Warning,
                    text: format!("Signal reference {} is not connected", dev.name),
                    sheet: Some(pp.sheet),
                    at: Some(pp.pos),
                });
                continue;
            }
            out.push(Check {
                severity: Severity::Warning,
                text: format!("Pin {}{}{} is not connected", p.designation(dev), p.settings.sep_pin, p.pin_name(dev, pp.pin_no)),
                sheet: Some(pp.sheet),
                at: Some(pp.pos),
            });
        }
    }
    // open wire ends
    for n in p.nodes.values() {
        let deg = d.node_degree.get(&n.id).copied().unwrap_or(0);
        let wires_here = p.wires.values().filter(|w| w.a == n.id || w.b == n.id).count();
        if wires_here == 1 && deg <= 1 {
            out.push(Check {
                severity: Severity::Warning,
                text: format!("Open wire end at column {} of sheet {}", p.frame.column_of(n.x), p.sheet(n.sheet).map(|s| s.name.as_str()).unwrap_or("?")),
                sheet: Some(n.sheet),
                at: Some([n.x, n.y]),
            });
        }
    }
    // master / slave placement
    for dev in p.devices.values() {
        let Some(comp) = p.device_comp(dev) else { continue };
        let gates = p.device_gates(dev.id);
        for g in &gates {
            if let Some(m) = comp.master_of(g.gate_no) {
                let master_placed = gates.iter().any(|x| x.gate_no == m && x.sheet.is_some());
                if g.sheet.is_some() && !master_placed {
                    out.push(Check {
                        severity: Severity::Warning,
                        text: format!("{}: slave symbol placed but its master is not placed", p.designation(dev)),
                        sheet: g.sheet,
                        at: Some([g.x, g.y]),
                    });
                }
            }
        }
        let unplaced = gates.iter().filter(|g| g.sheet.is_none()).count();
        if unplaced > 0 && unplaced < gates.len() {
            out.push(Check {
                severity: Severity::Info,
                text: format!("{}: {} of {} symbols not placed", p.designation(dev), unplaced, gates.len()),
                sheet: None,
                at: None,
            });
        }
        if unplaced == gates.len() && !gates.is_empty() {
            out.push(Check { severity: Severity::Info, text: format!("{}: device not placed on any sheet", p.designation(dev)), sheet: None, at: None });
        }
    }
    // signal references without partner
    let mut sig_count: BTreeMap<String, usize> = BTreeMap::new();
    for g in p.gates.values().filter(|g| g.sheet.is_some()) {
        if let Some(dev) = p.devices.get(&g.device) {
            if p.device_comp(dev).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
                *sig_count.entry(dev.name.clone()).or_default() += 1;
            }
        }
    }
    for (s, n) in sig_count {
        if n == 1 {
            out.push(Check { severity: Severity::Info, text: format!("Signal reference {s} has no counterpart"), sheet: None, at: None });
        }
    }
    out.sort_by(|a, b| a.severity.cmp(&b.severity));
    d.checks = out;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(p: &Project, n: &str) -> usize {
        p.sheets.iter().position(|s| s.name == n).unwrap()
    }

    #[test]
    fn moving_a_connected_device_keeps_wires_orthogonal_and_connected() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let before = compute(&p);
        let sig_before: Vec<(Id, u32, String)> = before.pins.iter().enumerate().map(|(i, pp)| (pp.gate, pp.node_no, before.potentials[before.pot_of_pin[i]].signal.clone())).collect();
        // move the K1 coil (sheet 2) by +12 / -8 mm, carrying its wire ends
        let k1 = p.devices.values().find(|d| d.name == "K1").unwrap().id;
        let gid = p.gates.values().find(|g| g.device == k1 && g.gate_no == 1).unwrap().id;
        let g = p.gates[&gid].clone();
        let pins: Vec<[f32; 2]> = before.pins.iter().filter(|pp| pp.gate == gid).map(|pp| pp.pos).collect();
        let moved: Vec<(Id, [f32; 2])> = pins.iter().filter_map(|pos| p.node_at(g.sheet.unwrap(), *pos).map(|n| (n, *pos))).collect();
        assert!(!moved.is_empty());
        p.gates.get_mut(&gid).unwrap().x += 12.0;
        p.gates.get_mut(&gid).unwrap().y -= 8.0;
        for (n, pos) in &moved {
            let node = p.nodes.get_mut(n).unwrap();
            node.x = pos[0] + 12.0;
            node.y = pos[1] - 8.0;
        }
        p.orthogonalize(&moved, 4.0);
        for w in p.wires.values() {
            let (a, b) = (&p.nodes[&w.a], &p.nodes[&w.b]);
            assert!((a.x - b.x).abs() < 0.01 || (a.y - b.y).abs() < 0.01, "slanted wire {:?} -> {:?}", (a.x, a.y), (b.x, b.y));
        }
        let after = compute(&p);
        for (gate, node, sig) in sig_before {
            let i = after.pin_index[&(gate, node)];
            assert_eq!(after.potentials[after.pot_of_pin[i]].signal, sig);
        }
    }

    fn check(p: &Project, before: &[(Id, u32, String)]) {
        for w in p.wires.values() {
            let (a, b) = (&p.nodes[&w.a], &p.nodes[&w.b]);
            assert!((a.x - b.x).abs() < 0.01 || (a.y - b.y).abs() < 0.01, "slanted wire {:?} -> {:?}", (a.x, a.y), (b.x, b.y));
        }
        let after = compute(p);
        for (gate, node, sig) in before {
            let i = after.pin_index[&(*gate, *node)];
            assert_eq!(&after.potentials[after.pot_of_pin[i]].signal, sig);
        }
        assert!(after.checks.iter().all(|c| c.severity != Severity::Error));
    }

    fn sigs(p: &Project) -> Vec<(Id, u32, String)> {
        let d = compute(p);
        d.pins.iter().enumerate().map(|(i, pp)| (pp.gate, pp.node_no, d.potentials[d.pot_of_pin[i]].signal.clone())).collect()
    }

    #[test]
    fn dragging_segments_and_junctions_keeps_routing_orthogonal() {
        let lib = crate::seed::library();
        let base = crate::seed::demo_project(&lib);
        let s2 = base.sheets[sh(&base, "2")].id;
        let before = sigs(&base);
        // every straight segment on sheet 2, dragged sideways by 8 mm
        let ids: Vec<Id> = base.wires.values().filter(|w| w.sheet == s2).map(|w| w.id).collect();
        for wid in ids {
            let mut p = base.clone();
            p.drag_segment(wid, [8.0, 8.0]);
            check(&p, &before);
        }
        // every node that is not on a pin, moved by 4 mm right and 8 mm down
        let pins = base.pin_keys();
        let nodes: Vec<(Id, [f32; 2])> = base.nodes.values().filter(|n| n.sheet == s2 && !pins.contains(&pin_key(n.sheet, [n.x, n.y]))).map(|n| (n.id, [n.x, n.y])).collect();
        assert!(!nodes.is_empty());
        for (nid, pos) in nodes {
            let mut p = base.clone();
            p.move_node(nid, [pos[0] + 4.0, pos[1] + 8.0], 4.0);
            check(&p, &before);
        }
    }

    #[test]
    fn new_devices_take_the_field_or_sheet_area() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let i2 = sh(&p, "2");
        p.sheets[i2].hla = "CTRL".into();
        // outside fields: the sheet's assignment
        assert_eq!(p.area_at(s2, [40.0, 40.0]), ("CTRL".to_string(), String::new()));
        // inside the operator desk field: its location
        assert_eq!(p.area_at(s2, [200.0, 170.0]).1, "DESK");
        let d = p.create_device("LMP-24V-RD", 1).unwrap();
        p.init_area(d, "", "DESK");
        // -P2 already exists in +DESK, so the new lamp becomes -P1 there
        assert_eq!(p.designation(&p.devices[&d]), "+DESK-P1");
        let t = p.create_device("TB-2.5-GY", 1).unwrap();
        p.init_area(t, "", "DESK");
        assert_eq!(p.devices[&t].pin_names.values().next().unwrap(), "1");
    }

    #[test]
    fn vertical_segment_from_a_t_junction_can_be_dragged_sideways() {
        let lib = crate::seed::library();
        let base = crate::seed::demo_project(&lib);
        let s2 = base.sheets[sh(&base, "2")].id;
        // every vertical segment of both circuit sheets must move when dragged 4 mm sideways
        let verticals: Vec<(Id, Id)> = base
            .wires
            .values()
            .filter(|w| w.sheet == s2 || w.sheet == base.sheets[sh(&base, "1")].id)
            .filter(|w| (base.nodes[&w.a].x - base.nodes[&w.b].x).abs() < 0.01)
            .map(|w| (w.id, w.sheet))
            .collect();
        assert!(!verticals.is_empty());
        let mut moved = 0;
        for (wid, sh) in &verticals {
            for dx in [4.0, -4.0, 8.0, -8.0] {
                let mut p = base.clone();
                p.drag_segment(*wid, [dx, 0.0]);
                if p.conflicts(*sh) <= base.conflicts(*sh) && p.nodes != base.nodes {
                    moved += 1;
                    break;
                }
            }
        }
        assert_eq!(moved, verticals.len(), "some vertical lines could not be moved");
        // the line hanging from the 24 V bus at x = 60: its top end slides along the bus
        let w = base
            .wires
            .values()
            .find(|w| w.sheet == s2 && {
                let (a, b) = (&base.nodes[&w.a], &base.nodes[&w.b]);
                (a.x - 60.0).abs() < 0.01 && (b.x - 60.0).abs() < 0.01 && (a.y.min(b.y) - 40.0).abs() < 0.01
            })
            .map(|w| w.id)
            .unwrap();
        let mut p = base.clone();
        p.drag_segment(w, [4.0, 0.0]);
        assert_eq!(p.conflicts(s2), base.conflicts(s2));
        assert!(p.node_at(s2, [64.0, 40.0]).is_some(), "the T-junction should slide along the bus");
        assert!(p.node_at(s2, [60.0, 40.0]).is_none());
    }

    #[test]
    fn modification_release_marks_changed_sheets() {
        use crate::revision::ReleaseKind;
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        assert_eq!(p.revisions.len(), 1);
        assert_eq!(p.revisions[0].index(), "1.0");
        // nothing changed yet
        assert!(crate::revision::compare(&p, &p.revisions[0].snapshot).is_empty());
        // move a symbol on sheet 2 and rename a device
        let s2 = p.sheets[sh(&p, "2")].id;
        let gid = p.gates.values().find(|g| g.sheet == Some(s2)).unwrap().id;
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        let (idx, n) = p.release(ReleaseKind::Modification, "Moved", "QA");
        assert_eq!(idx, "1.1");
        assert!(n >= 1);
        let r = p.revisions.last().unwrap();
        assert!(r.sheets.contains(&s2));
        assert!(!r.sheets.contains(&p.sheets[sh(&p, "1")].id));
        assert!(p.change_marks.iter().all(|m| m.sheet == s2) && !p.change_marks.is_empty());
        // the sheet's title block history lists 1.1 first, then 1.0
        let s = p.sheets[sh(&p, "2")].clone();
        let h = p.sheet_history(&s);
        assert_eq!(h[0][0], "1.1");
        assert_eq!(h[1][0], "1.0");
        let s1 = p.sheets[sh(&p, "1")].clone();
        assert_eq!(p.sheet_history(&s1)[0][0], "1.0");
        // a project release clears the marks
        p.release(ReleaseKind::Project, "Second issue", "QA");
        assert_eq!(p.revisions.last().unwrap().index(), "2.0");
        assert!(p.change_marks.is_empty());
    }

    #[test]
    fn report_sheets_follow_the_data() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let n = p.sheets.iter().filter(|s| s.report == Some(ReportKind::Bom)).count();
        assert!(n >= 1);
        // a small frame holds fewer rows: more pages
        p.frame.paper = Paper::A4;
        let d = compute(&p);
        crate::reports::update_report_sheets(&mut p, &d, ReportKind::Bom);
        let pages = p.sheets.iter().filter(|s| s.report == Some(ReportKind::Bom)).count();
        assert_eq!(pages, crate::reports::pages_needed(&p, &d, ReportKind::Bom));
        assert_eq!(p.frame.column_of(5.0), 1);
        assert_eq!(p.frame.row_of(200.0), "F");
    }

    #[test]
    fn new_terminals_get_the_next_number() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let a = p.add_terminal("TB-2.5-GY", 1, "X1", "", "").unwrap();
        let b = p.add_terminal("TB-2.5-GY", 1, "X1", "", "").unwrap();
        assert_eq!(p.devices[&a].pin_names.values().next().unwrap(), "4");
        assert_eq!(p.devices[&b].pin_names.values().next().unwrap(), "5");
        let c = p.add_terminal("TB-2.5-GY", 1, "X1", "", "FIELD").unwrap();
        assert_eq!(p.devices[&c].pin_names.values().next().unwrap(), "1");
    }

    #[test]
    fn placing_on_a_wire_inserts_the_symbol_and_overlaps_are_detected() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        for s in p.sheets.clone() {
            assert_eq!(p.conflicts(s.id), 0, "demo sheet {} has overlaps", s.name);
        }
        let s2 = p.sheets[sh(&p, "2")].id;
        // a new terminal dropped in the middle of the wire between -S2 and the -K1 coil
        let t = p.add_terminal("TB-2.5-GY", 1, "X3", "", "").unwrap();
        let gid = p.device_gates(t)[0].id;
        {
            let g = p.gates.get_mut(&gid).unwrap();
            g.sheet = Some(s2);
            g.x = 60.0;
            g.y = 140.0;
        }
        p.insert_into_wires(gid);
        let d = compute(&p);
        let i1 = d.pin_index[&(gid, 1)];
        let i2 = d.pin_index[&(gid, 2)];
        assert!(d.pin_connected[i1] && d.pin_connected[i2], "terminal not connected on both sides");
        // the two sides are different connections now (terminals interrupt wire numbering)
        let wn = |i: usize| d.wirenets.iter().position(|w| w.pins.contains(&i));
        assert_ne!(wn(i1), wn(i2));
        // no wire left running through the terminal
        assert!(!p.wires.values().any(|w| {
            let (a, b) = (&p.nodes[&w.a], &p.nodes[&w.b]);
            (a.x - 60.0).abs() < 0.01 && (b.x - 60.0).abs() < 0.01 && a.y.min(b.y) < 141.0 && a.y.max(b.y) > 147.0
        }));
        assert_eq!(p.conflicts(s2), 0);
        // a wire drawn on top of the 24 V rail is an overlap
        p.add_wire_path(s2, &[[100.0, 40.0], [120.0, 40.0]]);
        assert!(p.conflicts(s2) > 0);
    }

    // ── gap-log regression tests (docs/ohmline-gap-log.md) ──

    #[test]
    fn g24_connection_rows_keep_their_own_sheet_and_material() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        let t = crate::reports::wires(&p, &d);
        let rows: Vec<&Vec<String>> = t.rows.iter().filter(|r| r[1] == "24V").collect();
        let row = |from: &str, to: &str| rows.iter().find(|r| r[2] == from && r[3] == to).unwrap_or_else(|| panic!("no row {from} -> {to}: {rows:?}"));
        assert_eq!(row("-G1:+", "→24V")[4..], ["BK", "1.5", "1"]);
        assert_eq!(row("-S1:11", "-Q1:13")[4..], ["BU", "0.75", "2"]);
        assert_eq!(row("-S1:11", "-K1:21")[4..], ["BU", "0.75", "2"]);
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn g24_daisy_chain_reports_each_link() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s = p.add_sheet("50", "Chain", DocType::Schematic);
        let mut lamps = vec![];
        for (i, x) in [100.0, 140.0, 180.0].iter().enumerate() {
            let d = p.create_device("LMP-24V-GN", 1).unwrap();
            p.devices.get_mut(&d).unwrap().name = format!("P{}", 10 + i);
            let g = p.device_gates(d)[0].id;
            let gm = p.gates.get_mut(&g).unwrap();
            gm.sheet = Some(s);
            gm.x = *x;
            gm.y = 100.0;
            lamps.push(g);
        }
        let pins = pin_points(&p);
        let x1 = |g: Id| pins.iter().find(|pp| pp.gate == g && pp.node_no == 1).unwrap().pos;
        let (a, b, c) = (x1(lamps[0]), x1(lamps[1]), x1(lamps[2]));
        // P10:X1 → P11:X1 (BK), then P11:X1 → P12:X1 (RD): the two wires meet only at P11's pin
        for (from, to, col) in [(a, b, "BK"), (b, c, "RD")] {
            let ids = p.add_wire_path(s, &[from, to]);
            for id in ids {
                p.wires.get_mut(&id).unwrap().color = col.into();
            }
        }
        let d = compute(&p);
        let t = crate::reports::wires(&p, &d);
        let rows: Vec<(String, String, String)> = t.rows.iter().filter(|r| r[6] == "50").map(|r| (r[2].clone(), r[3].clone(), r[4].clone())).collect();
        let x = |n: u32| format!("-P{n}:X1");
        assert!(rows.contains(&(x(10), x(11), "BK".into())), "{rows:?}");
        assert!(rows.contains(&(x(11), x(12), "RD".into())), "{rows:?}");
        assert!(!rows.iter().any(|r| r.0 == x(10) && r.1 == x(12)), "no P10–P12 row: {rows:?}");
    }

    #[test]
    fn g21_wildcard_search() {
        use crate::model::text_matches as m;
        assert!(m("Contactor 3-pole 9 A", "*contactor*"));
        assert!(m("Contactor 3-pole 9 A", "contactor"));
        assert!(!m("Contactor 3-pole 9 A", "contactor*pole"), "a pattern must match the whole text");
        assert!(m("OL-CT09-24D", "ol-ct??-24d"));
        assert!(!m("OL-CT09-24D", "*lamp*"));
    }

    #[test]
    fn g34_pdf_has_bookmarks_and_cross_reference_links() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        // "/2.D2" points at sheet 2, row D, column 2
        let (i, at) = crate::render::reference_target(&p, "/2.D2").expect("resolves");
        assert_eq!(p.sheets[i].name, "2");
        assert!(at[0] > 50.0 && at[1] > 140.0, "{at:?}");
        assert!(crate::render::reference_target(&p, "/99.A1").is_none());
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf(&p, &d)).to_string();
        assert!(pdf.contains("/Type /Outlines"));
        assert_eq!(pdf.matches("/Parent").count() - pdf.matches("/Type /Page ").count(), p.sheets.len(), "one bookmark per sheet");
        let links = pdf.matches("/Subtype /Link").count();
        assert!(links >= 4, "the contactor's references are links: {links}");
    }

    #[test]
    fn g25_numbering_setting_does_not_move_terminal_sides() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let sides = |p: &Project| {
            let d = compute(p);
            let t = crate::reports::terminals(p, &d);
            let r = t.rows.iter().find(|r| r[0] == "-X1" && r[1] == "1").unwrap().clone();
            (r[3].clone(), r[4].clone())
        };
        let on = sides(&p);
        p.settings.terminals_interrupt = false;
        let off = sides(&p);
        assert_eq!(on, off);
        assert!(!on.0.is_empty() && !on.1.is_empty(), "both sides used: {on:?}");
    }

    #[test]
    fn g25_terminal_sides_follow_location() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let term = p.devices.values().find(|dev| dev.name == "X1" && p.pin_name(dev, 1) == "1").unwrap().id;
        p.devices.get_mut(&term).unwrap().loc = "FIELD".into();
        let d = compute(&p);
        let t = crate::reports::terminals(&p, &d);
        let row = t.rows.iter().find(|r| r[0] == "+FIELD-X1" && r[1] == "1").unwrap();
        assert_eq!((row[3].as_str(), row[4].as_str()), ("+FIELD-M1:U1", "-K1:2"));
        let pages = crate::listpages::terminal_pages(&p, &d);
        let col = pages.iter().filter(|pg| pg.strip == "+FIELD-X1").flat_map(|pg| &pg.cols).find(|c| c.number == "1").unwrap();
        assert_eq!((col.internal.clone(), col.external.clone()), (vec!["+FIELD-M1:U1".to_string()], vec!["-K1:2".to_string()]));
    }

    #[test]
    fn g26_report_sheets_follow_the_data() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        assert!(!crate::reports::sync_report_sheets(&mut p, &d), "demo report sheets start in sync");
        // grow -X1 to 41 terminals: it needs two pages, and -X2 must keep its own
        for _ in 0..38 {
            p.add_terminal("TB-2.5-GY", 1, "X1", "", "");
        }
        let d = compute(&p);
        assert!(crate::reports::sync_report_sheets(&mut p, &d));
        let d = compute(&p);
        let pages = crate::listpages::terminal_pages(&p, &d);
        for s in p.sheets.iter().filter(|s| s.report == Some(ReportKind::Terminals)) {
            assert_eq!(s.title, pages[s.report_page as usize].strip, "sheet {} title vs body", s.name);
        }
        assert!(p.sheets.iter().any(|s| s.report == Some(ReportKind::Terminals) && s.title == "-X2"));
    }

    #[test]
    fn g28_field_removal_and_late_sheets_in_history() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let mut changed = p.clone();
        changed.fields.retain(|_, f| f.loc != "DESK");
        assert_eq!(crate::revision::compare(&changed, &p.last_release().unwrap().snapshot).len(), 1);
        let mut extended = p.clone();
        let added = extended.add_sheet("99", "Added after release", DocType::Schematic);
        let hist = extended.sheet_history(extended.sheet(added).unwrap());
        assert!(hist.iter().all(|r| r[0] != p.last_release().unwrap().index()));
    }

    #[test]
    fn g29_first_placement_takes_the_first_free_tag() {
        let lib = crate::seed::library();
        let mut p = Project::new("First placement");
        let sheet = p.add_sheet("1", "Circuit", DocType::Schematic);
        let mut got = vec![];
        for name in ["CTR-09-24DC", "TB-2.5-GY", "TB-2.5-GY"] {
            p.import_component(&lib, name, 1);
            let id = p.create_device(name, 1).unwrap();
            let (hla, loc) = p.area_at(sheet, [40.0, 40.0]);
            p.init_area(id, &hla, &loc);
            let dev = &p.devices[&id];
            let term = p.device_comp(dev).unwrap().kind == CompKind::Terminal;
            got.push(if term { format!("{}:{}", p.designation(dev), p.pin_name(dev, 1)) } else { p.designation(dev) });
        }
        assert_eq!(got, ["-K1", "-X1:1", "-X1:2"]);
    }

    #[test]
    fn g35_pdf_keeps_units() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf(&p, &d)).to_string();
        assert!(pdf.contains(r"2.5 mm\262"), r"mm² must be WinAnsi \262");
        assert!(!pdf.contains("mm?"));
        assert!(pdf.contains("/BaseFont /Symbol"));
    }

    #[test]
    fn g30_copy_takes_the_joining_wires_not_the_outgoing_ones() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let gate = |n: &str| {
            let dev = p.devices.values().find(|d| d.name == n).unwrap().id;
            p.gates.values().find(|g| g.device == dev).unwrap().id
        };
        let (g1, g2) = (gate("S1"), gate("S2"));
        // box around Stop (60,60) and Start (60,88) and their symbols
        let wires = p.wires_for_copy(s2, &[g1, g2], [54.0, 60.0], [66.0, 100.0]);
        let seg = |w: &Id| {
            let w = &p.wires[w];
            let (a, b) = (&p.nodes[&w.a], &p.nodes[&w.b]);
            ((a.x, a.y), (b.x, b.y))
        };
        let segs: Vec<_> = wires.iter().map(seg).collect();
        // the joining line S1:12 -> S2:13 (through the junction at y 80) goes along
        assert!(segs.iter().any(|s| s.0 .0 == 60.0 && s.1 .0 == 60.0 && s.0 .1.min(s.1 .1) >= 72.0 && s.0 .1.max(s.1 .1) <= 88.0), "{segs:?}");
        // the 24 V rail above and the line down to K1 stay behind
        assert!(segs.iter().all(|s| s.0 .1.min(s.1 .1) >= 60.0 && s.0 .1.max(s.1 .1) <= 100.0), "{segs:?}");
    }

    #[test]
    fn g32_deleting_the_only_symbol_keeps_the_device_unplaced() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let p1 = p.devices.values().find(|d| d.name == "P1").unwrap().id;
        let gid = p.device_gates(p1)[0].id;
        let wires = p.wires.len();
        let (_, removed) = p.delete_symbol(gid, false);
        assert!(!removed, "a real device stays in the project");
        assert!(p.devices.contains_key(&p1));
        assert!(p.device_gates(p1).iter().all(|g| g.sheet.is_none()), "now not placed");
        assert_eq!(p.wires.len(), wires, "its connection lines stay");
        // a signal reference is only its symbol: it goes
        let r = p.devices.values().find(|d| p.device_comp(d).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false)).unwrap().id;
        let rg = p.device_gates(r)[0].id;
        assert!(p.delete_symbol(rg, false).1);
        assert!(!p.devices.contains_key(&r));
    }

    #[test]
    fn delete_forced_removes_device_and_all_symbols_purge_only_unused() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        // -K1 has symbols on two sheets
        let k1 = p.devices.values().find(|d| d.name == "K1").unwrap().id;
        assert!(p.device_gates(k1).iter().filter(|g| g.sheet.is_some()).count() > 1);
        let wires = p.wires.len();
        p.delete_device_forced(k1, false);
        assert!(!p.devices.contains_key(&k1));
        assert!(p.gates.values().all(|g| g.device != k1));
        assert_eq!(p.wires.len(), wires, "wires stay with open ends");
        // purge: placed devices stay, unplaced go unless marked "Don't purge"
        assert!(p.unused_devices().is_empty(), "every demo device is placed");
        let s1 = p.devices.values().find(|d| d.name == "S1").unwrap().id;
        let s2 = p.devices.values().find(|d| d.name == "S2").unwrap().id;
        for d in [s1, s2] {
            let g = p.device_gates(d)[0].id;
            p.delete_symbol(g, false);
        }
        p.devices.get_mut(&s2).unwrap().attributes.insert("Don't purge".into(), "1".into());
        let purged = p.purge_unused();
        assert_eq!(purged, vec!["-S1".to_string()]);
        assert!(!p.devices.contains_key(&s1));
        assert!(p.devices.contains_key(&s2));
    }

    #[test]
    fn g32_deleting_an_inline_symbol_reconnects_when_set() {
        let lib = crate::seed::library();
        for reconnect in [true, false] {
            let mut p = crate::seed::demo_project(&lib);
            let s2 = p.sheets[sh(&p, "2")].id;
            let t = p.add_terminal("TB-2.5-GY", 1, "X3", "", "").unwrap();
            let gid = p.device_gates(t)[0].id;
            {
                let g = p.gates.get_mut(&gid).unwrap();
                g.sheet = Some(s2);
                g.x = 60.0;
                g.y = 140.0;
            }
            p.insert_into_wires(gid);
            let s2_pin = |d: &Derived, p: &Project, name: &str, pin: &str| {
                d.pins.iter().position(|pp| p.devices[&pp.device].name == name && p.pin_name(&p.devices[&pp.device], pp.pin_no) == pin).unwrap()
            };
            let closed = p.unplace_gate(gid, reconnect);
            let d = compute(&p);
            let (a, b) = (s2_pin(&d, &p, "S2", "14"), s2_pin(&d, &p, "K1", "A1"));
            let same = d.pot_of_pin[a] == d.pot_of_pin[b];
            assert_eq!(same, reconnect, "reconnect={reconnect}");
            assert_eq!(closed, usize::from(reconnect));
            assert_eq!(p.conflicts(s2), 0);
        }
    }

    #[test]
    fn g2_designation_moves_on_its_own_and_follows_the_symbol() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let dev = p.devices.values().find(|d| d.name == "S1").unwrap().id;
        let gid = p.gates.values().find(|g| g.device == dev).unwrap().id;
        let tag = |p: &Project| {
            let d = compute(p);
            crate::render::gate_texts(p, &d, &p.gates[&gid]).into_iter().find(|t| t.ttype == TextType::DeviceTag).unwrap()
        };
        let before = tag(&p);
        assert!(before.movable());
        let (gx, gy) = (p.gates[&gid].x, p.gates[&gid].y);
        p.gates.get_mut(&gid).unwrap().text_moves.insert(before.slot, [-6.0, 2.0]);
        let moved = tag(&p);
        assert_eq!(moved.pos, [before.pos[0] - 6.0, before.pos[1] + 2.0]);
        assert_eq!((p.gates[&gid].x, p.gates[&gid].y), (gx, gy), "the symbol stays");
        // the shift survives save/open and moves with the symbol
        let mut q: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        q.gates.get_mut(&gid).unwrap().x += 8.0;
        assert_eq!(tag(&q).pos, [moved.pos[0] + 8.0, moved.pos[1]]);
        // untouched symbols save exactly as before
        assert!(!serde_json::to_string(&crate::seed::demo_project(&lib)).unwrap().contains("text_moves"));
    }

    #[test]
    fn g3_wires_through_symbols_are_found_and_the_demo_has_none() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        for w in p.wires.values() {
            let (a, b) = (&p.nodes[&w.a], &p.nodes[&w.b]);
            assert_eq!(p.symbol_in_way(w.sheet, [a.x, a.y], [b.x, b.y]), None, "demo wire ({},{})-({},{}) on sheet {}", a.x, a.y, b.x, b.y, w.sheet);
        }
        let s2 = p.sheets[sh(&p, "2")].id;
        // straight across the -S1 Stop button (60,60)-(60,72)
        let hit = p.symbol_in_way(s2, [40.0, 66.0], [80.0, 66.0]);
        assert!(hit.is_some_and(|h| h[0] > 50.0 && h[0] < 60.0 && h[1] == 66.0), "{hit:?}");
        // ending on its connection point from outside is fine
        assert_eq!(p.symbol_in_way(s2, [60.0, 50.0], [60.0, 60.0]), None);
    }

    #[test]
    fn g49_sheet_area_change_takes_its_devices_along() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        // -S1 is drawn on sheet 2 outside fields; -P2 sits in the +DESK field there
        let n = p.set_sheet_area(s2, "A1", "CAB");
        assert!(n > 0);
        let dev = |p: &Project, n: &str| p.devices.values().find(|d| d.name == n).unwrap().clone();
        assert_eq!((dev(&p, "S1").hla.as_str(), dev(&p, "S1").loc.as_str()), ("A1", "CAB"));
        assert_eq!(dev(&p, "P2").loc, "DESK", "a device in a field keeps the field's location");
        // placed on that sheet now, a new device takes = A1 + CAB (P9)
        p.import_component(&lib, "CTR-09-24DC", 1);
        let id = p.create_device("CTR-09-24DC", 1).unwrap();
        let (h, l) = p.area_at(s2, [300.0, 200.0]);
        p.init_area(id, &h, &l);
        // -K1 (its coil is on sheet 2) moved along too, so the new contactor is -K2
        assert_eq!(p.designation(&p.devices[&id]), "=A1+CAB-K2");
        // and is drawn short, as the sheet already says = A1 + CAB (G44)
        assert_eq!(p.designation_at(&p.devices[&id], s2, [300.0, 200.0]), "-K2");
    }

    #[test]
    fn g50_g52_sheets_reorder_renumber_and_sort() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let id = |p: &Project, n: &str| p.sheets.iter().find(|s| s.name == n).unwrap().id;
        let (s1, s2) = (id(&p, "1"), id(&p, "2"));
        p.move_sheets(&[s2], Some(s1));
        let names: Vec<&str> = p.sheets.iter().map(|s| s.name.as_str()).collect();
        assert!(names.iter().position(|n| *n == "2") < names.iter().position(|n| *n == "1"), "{names:?}");
        // renumber the two schematic sheets from 10 in their new order: 2 -> 10, 1 -> 11
        assert_eq!(p.renumber_start(&[s1, s2]), 1);
        p.renumber_sheets(&[s1, s2], 10).unwrap();
        assert_eq!((p.sheet(s2).unwrap().name.as_str(), p.sheet(s1).unwrap().name.as_str()), ("10", "11"));
        // sort puts 10 before 11 again by name … here already in order; swap and sort
        p.move_sheets(&[s1], Some(s2));
        p.sort_sheets(&[s1, s2]);
        let i = |x: Id| p.sheets.iter().position(|s| s.id == x).unwrap();
        assert!(i(s2) < i(s1));
        // a new name another sheet uses is refused
        let s0 = id(&p, "0");
        assert!(p.renumber_plan(&[s0], 10).is_err());
    }
}
