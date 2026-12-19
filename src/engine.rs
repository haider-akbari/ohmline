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

/// One physical wire: from one device pin to the next. A drawn connection that joins several
/// pins is daisy-chained: pin to pin, all pins of one location before those of the next, so
/// the signal is the same but every conductor is a wire of its own with its own number.
#[derive(Clone, Debug)]
pub struct Conductor {
    /// end pins (index into `pins`); None is an open end
    pub ends: [Option<usize>; 2],
    pub key: [WireEnd; 2],
    /// the drawn segments it runs along, on every page it crosses
    pub wires: Vec<Id>,
    pub potential: usize,
    pub number: String,
    /// the chain it belongs to (index into `Derived::chains`)
    pub chain: usize,
}

/// The device pins one connection joins, in wiring order, and whether the designer confirmed
/// that order (a chain of two pins has only one).
#[derive(Clone, Debug)]
pub struct Chain {
    pub ends: Vec<usize>,
    pub confirmed: bool,
    #[allow(dead_code)]
    pub conductors: Vec<usize>,
}

impl Chain {
    /// Pins the designer has to put in order: three or more.
    pub fn needs_order(&self) -> bool {
        self.ends.len() > 2
    }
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

/// Whether a check of this severity is reported at this verification level (G151):
/// Release shows errors only, Development errors and warnings, Draft everything.
/// Per-check on/off customization (E³'s Customize Levels) is tracked separately.
pub fn verify_allows(level: VerifyLevel, severity: Severity) -> bool {
    match level {
        VerifyLevel::Release => severity == Severity::Error,
        VerifyLevel::Development => severity != Severity::Info,
        VerifyLevel::Draft => true,
    }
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
    /// The physical wires, in numbering order (see `build_conductors`).
    pub conductors: Vec<Conductor>,
    /// conductors running along each drawn segment
    pub conductors_of_wire: HashMap<Id, Vec<usize>>,
    /// conductors ending at each pin
    pub conductors_of_pin: HashMap<usize, Vec<usize>>,
    /// wiring chains, one per connection (see `Chain`)
    pub chains: Vec<Chain>,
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

/// The 0.05 mm grid pins and nodes join on: the model's own (one definition for both).
use crate::model::pin_key as key;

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

/// The whole drawn connection a wire segment belongs to: every segment from one stop to the
/// next, where a stop is a device pin, a junction (three or more segments, or a segment ending
/// on another one) or an open end. An L or zig-zag run between two pins is one connection, as
/// it carries one wire number, so selecting or deleting it takes all its segments.
pub fn connection_of_wire(p: &Project, wid: Id) -> Vec<Id> {
    let Some(w0) = p.wires.get(&wid) else { return vec![] };
    let sheet = w0.sheet;
    let pos = |n: Id| p.nodes.get(&n).map(|nd| [nd.x, nd.y]);
    let pins: std::collections::HashSet<(Id, i64, i64)> = pin_points(p).iter().filter(|pp| pp.sheet == sheet).map(|pp| key(sheet, pp.pos)).collect();
    let segs: Vec<&Wire> = p.wires.values().filter(|w| w.sheet == sheet).collect();
    // segments meeting at each point (by position, so coincident nodes count as one)
    let mut at: HashMap<(Id, i64, i64), Vec<Id>> = HashMap::new();
    for w in &segs {
        for n in [w.a, w.b] {
            if let Some(q) = pos(n) {
                at.entry(key(sheet, q)).or_default().push(w.id);
            }
        }
    }
    let stop = |q: [f32; 2]| -> bool {
        let k = key(sheet, q);
        if pins.contains(&k) || at.get(&k).map_or(0, |v| v.len()) != 2 {
            return true;
        }
        // a T: the point lies inside another segment
        segs.iter().any(|w| match (pos(w.a), pos(w.b)) {
            (Some(a), Some(b)) => point_on_segment(q, a, b, 0.05),
            _ => false,
        })
    };
    let mut out = vec![wid];
    let mut todo: Vec<[f32; 2]> = [w0.a, w0.b].into_iter().filter_map(pos).filter(|q| !stop(*q)).collect();
    while let Some(q) = todo.pop() {
        for &w in at.get(&key(sheet, q)).into_iter().flatten() {
            if out.contains(&w) {
                continue;
            }
            out.push(w);
            let Some(ww) = p.wires.get(&w) else { continue };
            for n in [ww.a, ww.b] {
                if let Some(r) = pos(n) {
                    if key(sheet, r) != key(sheet, q) && !stop(r) {
                        todo.push(r);
                    }
                }
            }
        }
    }
    out
}

/// Split the drawn connections into conductors. Connections continued by signal references
/// (same name) form one group; the device pins of a group are chained pin to pin in drawing
/// order, all pins of one location (+) before those of the next, terminals at the side where
/// the chain leaves or enters their location. A group with fewer than two device pins runs to
/// its signal references, or is one open conductor.
fn build_conductors(
    p: &Project,
    pins: &[PinPoint],
    wirenets: &[WireNet],
    pin_order: &[usize],
    pot_of_pin: &[usize],
    pot_of_node: &HashMap<Id, usize>,
) -> (Vec<Conductor>, Vec<Chain>) {
    // the place of each pin in `pin_order` (usize::MAX for none)
    let mut rank_of = vec![usize::MAX; pins.len()];
    for (r, &i) in pin_order.iter().enumerate() {
        if let Some(x) = rank_of.get_mut(i) {
            *x = r;
        }
    }
    let rank = |i: usize| rank_of.get(i).copied().unwrap_or(usize::MAX);
    // confirmed orders, found by their set of pins
    let orders: HashMap<Vec<WireEnd>, &Vec<WireEnd>> = p
        .wire_orders
        .iter()
        .map(|o| {
            let mut k = o.pins.clone();
            k.sort_unstable();
            (k, &o.pins)
        })
        .collect();
    // component kind and location per device, looked up once
    let mut kinds: HashMap<Id, (Option<CompKind>, &str)> = HashMap::new();
    for pp in pins {
        kinds.entry(pp.device).or_insert_with(|| {
            let d = p.devices.get(&pp.device);
            (d.and_then(|d| p.device_comp(d)).map(|c| c.kind), d.map(|d| d.loc.as_str()).unwrap_or(""))
        });
    }
    let sheet_loc: HashMap<Id, &str> = p.sheets.iter().map(|s| (s.id, s.loc.as_str())).collect();
    let kind_of = |i: usize| kinds.get(&pins[i].device).and_then(|k| k.0);
    let is_sig = |i: usize| kind_of(i) == Some(CompKind::SignalRef);
    // groups of wire nets joined by signal references of the same name
    let mut uf = Uf::new(wirenets.len());
    let mut by_name: HashMap<&str, usize> = HashMap::new();
    for (k, wn) in wirenets.iter().enumerate() {
        for &i in &wn.pins {
            if !is_sig(i) {
                continue;
            }
            let Some(d) = p.devices.get(&pins[i].device) else { continue };
            if !d.name.is_empty() {
                match by_name.get(d.name.as_str()) {
                    Some(&o) => uf.union(o, k),
                    None => {
                        by_name.insert(d.name.as_str(), k);
                    }
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for k in 0..wirenets.len() {
        groups.entry(uf.find(k)).or_default().push(k);
    }
    // graph of nodes and pins for the paths: edges carry the wire segment, if any
    // the same 0.05 mm grid `compute` joins pins and nodes on (`pin_key`)
    let close = |s1: Id, a: [f32; 2], s2: Id, b: [f32; 2]| crate::model::pin_key(s1, a) == crate::model::pin_key(s2, b);
    #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    enum V {
        Pin(usize),
        Node(Id),
    }
    let mut out: Vec<((usize, i64, i64), Vec<usize>, bool, Vec<Conductor>)> = vec![];
    for nets in groups.values() {
        // vertices are numbered as they are first linked; edges carry the wire segment
        let mut vid: HashMap<V, usize> = HashMap::new();
        let mut verts: Vec<V> = vec![];
        let mut dadj: Vec<Vec<(usize, Option<Id>)>> = vec![];
        let mut link = |a: V, b: V, w: Option<Id>| {
            let mut id = |v: V| {
                *vid.entry(v).or_insert_with(|| {
                    verts.push(v);
                    dadj.push(vec![]);
                    verts.len() - 1
                })
            };
            let (ia, ib) = (id(a), id(b));
            dadj[ia].push((ib, w));
            dadj[ib].push((ia, w));
        };
        let mut all_wires: Vec<Id> = vec![];
        let mut gpins: Vec<usize> = vec![];
        for &k in nets {
            let wn = &wirenets[k];
            let mut nodes: Vec<Id> = vec![];
            for wid in &wn.wires {
                if let Some(w) = p.wires.get(wid) {
                    link(V::Node(w.a), V::Node(w.b), Some(w.id));
                    nodes.extend([w.a, w.b]);
                    all_wires.push(w.id);
                }
            }
            nodes.sort_unstable();
            nodes.dedup();
            for (x, &i) in wn.pins.iter().enumerate() {
                let pi = &pins[i];
                for n in nodes.iter().filter_map(|n| p.nodes.get(n)) {
                    if close(pi.sheet, pi.pos, n.sheet, [n.x, n.y]) {
                        link(V::Pin(i), V::Node(n.id), None);
                    }
                }
                for &j in &wn.pins[x + 1..] {
                    let pj = &pins[j];
                    if (pi.device == pj.device && pi.pin_no == pj.pin_no) || close(pi.sheet, pi.pos, pj.sheet, pj.pos) {
                        link(V::Pin(i), V::Pin(j), None);
                    }
                }
            }
            gpins.extend(wn.pins.iter().copied());
        }
        // neighbours in sorted order, so the paths do not depend on hashing or numbering
        for l in dadj.iter_mut() {
            l.sort_by_key(|&(n, w)| (verts[n], w));
        }
        gpins.sort_by_key(|&i| rank(i));
        // one end per device pin (a pin shown in several places is one terminal)
        let mut seen = std::collections::HashSet::new();
        gpins.retain(|&i| seen.insert((pins[i].device, pins[i].pin_no)));
        let real: Vec<usize> = gpins.iter().copied().filter(|&i| !is_sig(i)).collect();
        let mut ends = if real.len() >= 2 { real } else { gpins.clone() };
        // the chain: locations in the order they first appear, terminals where it crosses
        let loc_of = |i: usize| kinds.get(&pins[i].device).map(|k| k.1).unwrap_or("");
        // the location of the page the chain starts on comes first
        let page_loc = ends.first().and_then(|&i| sheet_loc.get(&pins[i].sheet)).copied();
        let mut locs: Vec<&str> = page_loc.into_iter().filter(|l| ends.iter().any(|&i| loc_of(i) == *l)).collect();
        for &i in &ends {
            let l = loc_of(i);
            if !locs.contains(&l) {
                locs.push(l);
            }
        }
        ends.sort_by_cached_key(|&i| {
            let lr = locs.iter().position(|l| *l == loc_of(i)).unwrap_or(0);
            let term = kind_of(i) == Some(CompKind::Terminal);
            // first location: its terminals last (where the chain leaves, one wire per terminal
            // side); later ones: first (where it arrives)
            let tk = if lr == 0 { term as u8 } else { (!term) as u8 };
            (lr, tk, rank(i))
        });
        // the designer's order where confirmed for exactly these pins
        let mut confirmed = ends.len() <= 2;
        {
            let mut set: Vec<WireEnd> = ends.iter().map(|&i| (pins[i].device, pins[i].pin_no)).collect();
            set.sort_unstable();
            if let Some(order) = orders.get(&set) {
                let pos: HashMap<WireEnd, usize> = order.iter().enumerate().map(|(k, e)| (*e, k)).collect();
                ends.sort_by_key(|&i| pos.get(&(pins[i].device, pins[i].pin_no)).copied().unwrap_or(usize::MAX));
                confirmed = true;
            }
        }
        // path between two vertices (BFS over the sorted neighbour lists). The search reuses
        // its arrays with a generation stamp: a signal joined over hundreds of pages makes one large group,
        // searched once per pair of its ends.
        let scratch = std::cell::RefCell::new((vec![0u32; verts.len()], vec![(usize::MAX, None::<Id>); verts.len()], 0u32));
        let path = |from: V, to: &dyn Fn(V) -> bool| -> Option<Vec<Id>> {
            let &f = vid.get(&from)?;
            let mut sc = scratch.borrow_mut();
            let (seen, prev, gen) = &mut *sc;
            *gen += 1;
            let g = *gen;
            let mut q = std::collections::VecDeque::from([f]);
            seen[f] = g;
            prev[f] = (usize::MAX, None);
            while let Some(v) = q.pop_front() {
                if v != f && to(verts[v]) {
                    let mut ws = vec![];
                    let mut c = v;
                    while c != f {
                        let (pv, w) = prev[c];
                        ws.extend(w);
                        c = pv;
                    }
                    return Some(ws);
                }
                for &(n, w) in &dadj[v] {
                    if seen[n] != g {
                        seen[n] = g;
                        prev[n] = (v, w);
                        q.push_back(n);
                    }
                }
            }
            None
        };
        let is_ref = |v: V| matches!(v, V::Pin(i) if is_sig(i));
        let wkey = |i: usize| -> WireEnd { (pins[i].device, pins[i].pin_no) };
        let pot = |i: usize| pot_of_pin[i];
        let first_key: (usize, i64, i64) = gpins.first().map(|&i| (rank(i), 0, 0)).unwrap_or_else(|| {
            let n = all_wires.first().and_then(|w| p.wires.get(w)).and_then(|w| p.nodes.get(&w.a));
            n.map(|n| (usize::MAX, (n.x * 100.0) as i64, (n.y * 100.0) as i64)).unwrap_or((usize::MAX, 0, 0))
        });
        let mut convs = vec![];
        let cond = |ends: [Option<usize>; 2], key, wires, potential| Conductor { ends, key, wires, potential, number: String::new(), chain: 0 };
        if ends.len() >= 2 {
            for pair in ends.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let wires = match path(V::Pin(a), &|v| v == V::Pin(b)) {
                    Some(ws) => ws,
                    None => {
                        // on different pages: up to the signal references on each
                        let mut ws = path(V::Pin(a), &is_ref).unwrap_or_default();
                        ws.extend(path(V::Pin(b), &is_ref).unwrap_or_default());
                        ws
                    }
                };
                convs.push(cond([Some(a), Some(b)], WireNo::key(wkey(a), wkey(b)), wires, pot(a)));
            }
        } else if let Some(&a) = ends.first() {
            convs.push(cond([Some(a), None], WireNo::key(wkey(a), (0, 0)), all_wires.clone(), pot(a)));
        } else if let Some(&w0) = all_wires.iter().min() {
            let potential = p.wires.get(&w0).and_then(|w| pot_of_node.get(&w.a)).copied().unwrap_or(0);
            convs.push(cond([None, None], [(w0, u32::MAX), (0, 0)], all_wires.clone(), potential));
        }
        if !convs.is_empty() {
            out.push((first_key, ends, confirmed, convs));
        }
    }
    // numbering order: by where each group starts (stable sort keeps the chain order)
    out.sort_by(|a, b| a.0.cmp(&b.0));
    let numbers: HashMap<[WireEnd; 2], &str> = p.wire_numbers.iter().map(|n| (n.ends, n.number.as_str())).collect();
    let mut conductors = vec![];
    let mut chains = vec![];
    for (_, ends, confirmed, convs) in out {
        let ci = chains.len();
        let mut ks = vec![];
        for mut c in convs {
            c.wires.sort_unstable();
            c.wires.dedup();
            c.number = numbers.get(&c.key).map(|s| s.to_string()).unwrap_or_default();
            c.chain = ci;
            ks.push(conductors.len());
            conductors.push(c);
        }
        chains.push(Chain { ends, confirmed, conductors: ks });
    }
    (conductors, chains)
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
            let is_ref = p.device_comp(d).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
            // A reference without a name yet joins nothing.  Explicit pin assignments use
            // the same signal identity across sheets, but do not join physical wire nets.
            if is_ref && !d.name.is_empty() {
                by_sig.entry(d.name.clone()).or_default().push(i);
            } else if !is_ref {
                if let Some(signal) = d.pin_signals.get(&pp.pin_no).filter(|s| !s.is_empty()) {
                    by_sig.entry(signal.clone()).or_default().push(i);
                }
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
    pin_order.sort_by_cached_key(|&i| pin_sort_key(i));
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
                let is_ref = p.device_comp(d).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
                if is_ref && !d.name.is_empty() {
                    names.insert(d.name.clone());
                } else if !is_ref {
                    if let Some(signal) = d.pin_signals.get(&pins[i].pin_no).filter(|s| !s.is_empty()) {
                        names.insert(signal.clone());
                    }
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

    let (conductors, chains) = build_conductors(p, &pins, &wirenets, &pin_order, &pot_of_pin, &pot_of_node);
    // unnamed signals named after the number of their first wire
    if p.settings.signal_from_wire {
        let mut named = vec![false; potentials.len()];
        for c in conductors.iter().filter(|c| !c.number.is_empty()) {
            if !named[c.potential] && !potentials[c.potential].user {
                potentials[c.potential].signal = c.number.clone();
                named[c.potential] = true;
            }
        }
    }
    let mut conductors_of_wire: HashMap<Id, Vec<usize>> = HashMap::new();
    let mut conductors_of_pin: HashMap<usize, Vec<usize>> = HashMap::new();
    for (k, c) in conductors.iter().enumerate() {
        for w in &c.wires {
            conductors_of_wire.entry(*w).or_default().push(k);
        }
        for e in c.ends.iter().flatten() {
            conductors_of_pin.entry(*e).or_default().push(k);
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
        conductors,
        conductors_of_wire,
        conductors_of_pin,
        chains,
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
    place_ref(p, sid, [g.x, g.y], from_sheet)
}

/// Reference to a point of a sheet, as `gate_ref` writes it.
pub fn place_ref(p: &Project, sid: Id, at: [f32; 2], from_sheet: Option<Id>) -> String {
    let Some(sheet) = p.sheet(sid) else { return String::new() };
    let mut s = String::new();
    let view = from_sheet.and_then(|f| p.sheet(f));
    let (vh, vl) = view.map(|v| (v.hla.as_str(), v.loc.as_str())).unwrap_or(("", ""));
    // the =HLA +location before the page only when the page name alone is ambiguous (pages
    // numbered per structure); with unique page names it only lengthens every reference
    let unique = p.sheets.iter().filter(|x| x.name == sheet.name).count() <= 1;
    if unique {
        return format!("/{}.{}", sheet.name, p.cell_ref(sid, at));
    }
    if !sheet.hla.is_empty() && sheet.hla != vh {
        s += &p.settings.sep_hla;
        s += &sheet.hla;
    }
    if !sheet.loc.is_empty() && sheet.loc != vl {
        s += &p.settings.sep_loc;
        s += &sheet.loc;
    }
    format!("{s}/{}.{}", sheet.name, p.cell_ref(sid, at))
}

/// Reference to master for a slave gate (text type 16).
pub fn master_ref(p: &Project, g: &GateInst) -> String {
    let Some((comp, _, _)) = p.gate_def(g) else { return String::new() };
    let Some(m) = comp.master_of(g.gate_no) else { return String::new() };
    let Some(mg) = p.gates.values().find(|x| x.device == g.device && x.gate_no == m) else { return String::new() };
    // like E³: the place on the master that lists this slave (its explicit ref_slot or n-th
    // slave reference text), else the master itself
    if let (Some(sid), Some((_, gd, sym))) = (mg.sheet, p.gate_def(mg)) {
        if !gd.ref_slots.is_empty() {
            if let Some((&slot_i, _)) = gd.ref_slots.iter().find(|(_, &s)| s == g.gate_no) {
                if let Some(t) = sym.texts.get(slot_i as usize).filter(|t| t.ttype == TextType::RefToSlave) {
                    return place_ref(p, sid, text_centre(mg, slot_i as usize, t), g.sheet);
                }
            }
        } else if let Some(k) = gd.slaves.iter().position(|&s| s == g.gate_no) {
            if let Some((i, t)) = sym.texts.iter().enumerate().filter(|(_, t)| t.ttype == TextType::RefToSlave).nth(k) {
                return place_ref(p, sid, text_centre(mg, i, t), g.sheet);
            }
        }
    }
    gate_ref(p, mg, g.sheet)
}

/// Cross-reference of a single slave gate seen from `master` (text type 18).
pub fn slave_ref_for_gate(p: &Project, master: &GateInst, slave_gate_no: u32) -> String {
    p.gates
        .values()
        .find(|x| x.device == master.device && x.gate_no == slave_gate_no)
        .map(|sg| {
            ref_text_place(p, sg, TextType::RefToMaster)
                .map(|(sid, at)| place_ref(p, sid, at, master.sheet))
                .unwrap_or_else(|| gate_ref(p, sg, master.sheet))
        })
        .unwrap_or_default()
}

/// References to slaves, positional (n-th text ↔ n-th slave), text type 18.
pub fn slave_refs(p: &Project, g: &GateInst) -> Vec<String> {
    let Some((_, gd, _)) = p.gate_def(g) else { return vec![] };
    gd.slaves.iter().map(|s| slave_ref_for_gate(p, g, *s)).collect()
}

/// Where a placed gate shows its first visible text of a type (moves included): E³ points a
/// cross-reference at the other end's reference text rather than at the symbol's origin.
fn ref_text_place(p: &Project, g: &GateInst, tt: TextType) -> Option<(Id, [f32; 2])> {
    let sid = g.sheet?;
    let (_, _, sym) = p.gate_def(g)?;
    let (i, t) = sym.texts.iter().enumerate().find(|(i, t)| t.ttype == tt && g.texts.get(&(*i as u32)).map(|v| !v.is_empty()).unwrap_or(true))?;
    Some((sid, text_centre(g, i, t)))
}

/// Where a placed symbol text stands, as E³ takes it for references: its anchor, inside the
/// zone the text is written in.
fn text_centre(g: &GateInst, i: usize, t: &TextSlot) -> [f32; 2] {
    let mut at = xform([t.x, t.y], g.rot, [g.x, g.y]);
    if let Some(d) = g.text_moves.get(&(i as u32)) {
        at = [at[0] + d[0], at[1] + d[1]];
    }
    // the anchor, nudged into the text: one ending on a zone border is written in the zone
    // before it
    let half = 0.05;
    let ax = xform([1.0, 0.0], g.rot, [0.0, 0.0]);
    let flip = ax[0] < -0.5;
    let dx = match (t.align, flip) {
        (Align::Center, _) => 0.0,
        (Align::Left, false) | (Align::Right, true) => half,
        _ => -half,
    };
    // upward text stands on its baseline at the right of its middle line
    if t.vertical { [at[0] + t.h / 2.0 - half, at[1] - dx] } else { [at[0] + dx, at[1]] }
}

#[derive(Clone, Debug)]
pub struct MirrorLine {
    #[allow(dead_code)]
    pub kind: String,
    pub pins: Vec<(String, String)>,
    pub reference: String,
    /// symbol of the slave (tells NO / NC / changeover / delayed apart)
    pub symbol: String,
    /// every pin name of the slave, in symbol order
    pub pin_names: Vec<String>,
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
        let pin_names = sgd.map.iter().map(|m| p.pin_name(dev, m.1)).collect();
        out.push(MirrorLine { kind, pins: pairs, reference, symbol: sgd.symbol.clone(), pin_names });
    }
    out
}

/// Direction of a signal reference: TO (outgoing, continues on another page) or FROM (incoming).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigDir {
    To,
    From,
}

/// TO or FROM, for a signal reference device (from its symbol: `..._OUT` is TO).
pub fn sig_dir(p: &Project, d: &Device) -> Option<SigDir> {
    let c = p.device_comp(d)?;
    if c.kind != CompKind::SignalRef {
        return None;
    }
    let sym = c.gates.first().map(|g| g.symbol.to_uppercase()).unwrap_or_default();
    // `..._OUT` symbols, and E³'s SOURCE arrows, lead to the other end
    let to = |n: &str| n.contains("OUT") || n.contains("SOURCE");
    Some(if to(&sym) || to(&c.name.to_uppercase()) { SigDir::To } else { SigDir::From })
}

/// Does `id` have a partner of the other direction (same name, or a FROM linked to this TO)?
pub fn sig_paired(p: &Project, id: Id) -> bool {
    let Some(d) = p.devices.get(&id) else { return false };
    let Some(dir) = sig_dir(p, d) else { return false };
    p.devices.values().any(|o| {
        o.id != id
            && sig_dir(p, o).map(|x| x != dir).unwrap_or(false)
            && ((!d.name.is_empty() && o.name == d.name) || o.sig_link == Some(id) || d.sig_link == Some(o.id))
    })
}

/// "Connect to": the references of the other direction, as (device, "signal  page.column")
/// sorted by page. `only_free` keeps those without a partner yet (E³'s "Show only not
/// referred references"); otherwise the referred ones are listed too, marked "(connected)".
pub fn sig_connect_candidates(p: &Project, id: Id, only_free: bool) -> Vec<(Id, String)> {
    let Some(d) = p.devices.get(&id) else { return vec![] };
    let Some(dir) = sig_dir(p, d) else { return vec![] };
    let mut v: Vec<(usize, Id, String)> = p
        .devices
        .values()
        .filter(|o| o.id != id && sig_dir(p, o).map(|x| x != dir).unwrap_or(false))
        .filter_map(|o| {
            let paired = sig_paired(p, o.id);
            if only_free && paired {
                return None;
            }
            let g = p.gates.values().find(|g| g.device == o.id && g.sheet.is_some())?;
            let name = if o.name.is_empty() { "(no signal yet)".to_string() } else { o.name.clone() };
            let mark = if paired { "   (connected)" } else { "" };
            Some((p.sheet_index(g.sheet.unwrap()), o.id, format!("{name}   {}{mark}", gate_ref(p, g, None))))
        })
        .collect();
    v.sort();
    v.into_iter().map(|x| (x.1, x.2)).collect()
}

/// G92: a signal list as typed in Change Signals on Selected Pins: names separated by
/// commas or semicolons, and ranges such as `DI0..DI7`, `L1..L3`, `D07..D00` or `X1..4`.
pub fn expand_signal_list(s: &str) -> Vec<String> {
    let split_num = |x: &str| -> (String, String) {
        let digits = x.chars().rev().take_while(|c| c.is_ascii_digit()).count();
        let (a, b) = x.split_at(x.len() - digits);
        (a.to_string(), b.to_string())
    };
    let mut out = vec![];
    for part in s.split([',', ';']).map(str::trim).filter(|x| !x.is_empty()) {
        let range = part.split_once("..").and_then(|(a, b)| {
            let (pa, na) = split_num(a.trim());
            let (pb, nb) = split_num(b.trim());
            if na.is_empty() || nb.is_empty() || !(pb.is_empty() || pb == pa) {
                return None;
            }
            let (x, y) = (na.parse::<u64>().ok()?, nb.parse::<u64>().ok()?);
            if x.abs_diff(y) >= 1000 {
                return None;
            }
            // leading zeros keep their width: D00..D15
            let width = if na.len() > 1 && na.starts_with('0') { na.len() } else { 0 };
            let name = |n: u64| format!("{pa}{n:0width$}");
            Some(if x <= y { (x..=y).map(name).collect::<Vec<_>>() } else { (y..=x).rev().map(name).collect() })
        });
        match range {
            Some(v) => out.extend(v),
            None => out.push(part.to_string()),
        }
    }
    out
}

/// G92: the pins of placed symbols, in reading order (sheet, then top to bottom, then left to
/// right), as the Change Signals dialog lists them. Signal references are left out: their
/// name is the signal.
pub fn pins_of_gates(p: &Project, d: &Derived, gates: &[Id]) -> Vec<usize> {
    let mut v: Vec<usize> = (0..d.pins.len())
        .filter(|&i| gates.contains(&d.pins[i].gate))
        .filter(|&i| p.devices.get(&d.pins[i].device).map(|x| sig_dir(p, x).is_none() && p.device_comp(x).map(|c| c.kind != CompKind::SignalRef).unwrap_or(true)).unwrap_or(false))
        .collect();
    let order: HashMap<Id, usize> = p.sheets.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    v.sort_by_key(|&i| {
        let pp = &d.pins[i];
        (order.get(&pp.sheet).copied().unwrap_or(usize::MAX), (pp.pos[1] * 10.0).round() as i64, (pp.pos[0] * 10.0).round() as i64, pp.pin_no)
    });
    v.dedup_by_key(|i| (d.pins[*i].device, d.pins[*i].pin_no));
    v
}

/// G92: give device pins a signal (an empty name clears it). The same name on pins of
/// different connections makes them one signal, as in E³. Returns the pins changed; the
/// caller checkpoints first and touches the project after.
pub fn set_pin_signals(p: &mut Project, pins: &[(Id, u32, String)]) -> usize {
    let mut n = 0;
    for (dev, pin, name) in pins {
        let Some(dv) = p.devices.get_mut(dev) else { continue };
        let name = name.trim();
        let changed = if name.is_empty() { dv.pin_signals.remove(pin).is_some() } else { dv.pin_signals.insert(*pin, name.to_string()).as_deref() != Some(name) };
        if changed {
            n += 1;
        }
    }
    n
}

/// G92: rename a signal everywhere it is written: signal references carrying it (an automatic
/// one keeps the typed name from now on) and pin signals, in switched-off options too.
/// Returns the number of places changed.
pub fn rename_signal(p: &mut Project, old: &str, new: &str) -> usize {
    let new = new.trim();
    if old.is_empty() || new.is_empty() || old == new {
        return 0;
    }
    let is_ref = |x: &Device| sig_dir(p, x).is_some() || p.device_comp(x).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
    let refs: BTreeSet<Id> = p.devices.values().chain(p.options.iter().flat_map(|o| o.parked.devices.iter())).filter(|x| is_ref(x)).map(|x| x.id).collect();
    let mut n = 0;
    let mut fix = |d: &mut Device, is_ref: bool| {
        if is_ref && d.name == old {
            d.name = new.to_string();
            // a FROM linked to a TO still follows it; everything else keeps the typed name
            if d.sig_link.is_none() {
                d.sig_auto = false;
            }
            n += 1;
        }
        for v in d.pin_signals.values_mut().filter(|v| v.as_str() == old) {
            *v = new.to_string();
            n += 1;
        }
    };
    for d in p.devices.values_mut() {
        let is_ref = refs.contains(&d.id);
        fix(d, is_ref);
    }
    for o in p.options.iter_mut() {
        for d in o.parked.devices.iter_mut() {
            let is_ref = refs.contains(&d.id);
            fix(d, is_ref);
        }
    }
    n
}

/// G92: Signal Properties / the Signal field of Wire Properties: give potential `pot` the name
/// `new`. A named signal is renamed everywhere; an unnamed one (`#n` or a wire number) gets the
/// name on its first ordinary pin. Refused when another signal already has that name, which
/// would silently join the two.
pub fn name_potential(p: &mut Project, d: &Derived, pot: usize, new: &str) -> Result<usize, String> {
    let new = new.trim();
    let potl = d.potentials.get(pot).ok_or("no such signal")?;
    if new.is_empty() {
        return Err("a signal needs a name".into());
    }
    if new == potl.signal && potl.user {
        return Ok(0);
    }
    if new.starts_with('#') {
        return Err("names starting with # are kept for unnamed signals".into());
    }
    if d.potentials.iter().enumerate().any(|(k, x)| k != pot && x.user && x.signal == new) {
        return Err(format!("signal {new} already exists; give the pins that name with Change Signals on Selected Pins to join them"));
    }
    if potl.user {
        return Ok(rename_signal(p, &potl.signal.clone(), new));
    }
    let first = potl
        .pins
        .iter()
        .map(|&i| &d.pins[i])
        .find(|pp| p.devices.get(&pp.device).map(|x| sig_dir(p, x).is_none() && p.device_comp(x).map(|c| c.kind != CompKind::SignalRef).unwrap_or(true)).unwrap_or(false))
        .map(|pp| (pp.device, pp.pin_no));
    match first {
        Some((dev, pin)) => Ok(set_pin_signals(p, &[(dev, pin, new.to_string())])),
        None => Err("this signal has no device pin to carry a name; name its signal reference instead".into()),
    }
}

/// A signal name no reference uses yet: S1, S2, ...
fn fresh_signal_name(p: &Project) -> String {
    // names in switched-off options too: switching one back on would join the two signals
    let mut used: BTreeSet<&str> = p.devices.values().chain(p.options.iter().flat_map(|o| o.parked.devices.iter())).map(|d| d.name.as_str()).collect();
    used.extend(
        p.devices
            .values()
            .chain(p.options.iter().flat_map(|o| o.parked.devices.iter()))
            .flat_map(|d| d.pin_signals.values().map(String::as_str)),
    );
    (1..).map(|n| format!("S{n}")).find(|n| !used.contains(n.as_str())).unwrap()
}

/// Link a TO and a FROM reference: the FROM takes (and from now on follows) the TO's signal.
/// A TO without a signal yet gets a new name, so the two pair at once.
pub fn connect_sig_refs(p: &mut Project, a: Id, b: Id) -> bool {
    let (Some(da), Some(db)) = (p.devices.get(&a), p.devices.get(&b)) else { return false };
    let (to, from) = match (sig_dir(p, da), sig_dir(p, db)) {
        (Some(SigDir::To), Some(SigDir::From)) => (a, b),
        (Some(SigDir::From), Some(SigDir::To)) => (b, a),
        _ => return false,
    };
    if p.devices[&to].name.is_empty() {
        let n = fresh_signal_name(p);
        p.devices.get_mut(&to).unwrap().name = n;
    }
    let name = p.devices[&to].name.clone();
    // a FROM that followed another TO leaves it
    let f = p.devices.get_mut(&from).unwrap();
    f.name = name;
    f.sig_link = Some(to);
    f.sig_auto = true;
    p.touch();
    true
}

/// Keep following signal references up to date: an automatic TO reference takes the signal
/// of the connection it sits on (the name of another reference on that potential, else the
/// wire number, else a new name); a linked FROM reference takes its TO's name.
/// Returns true when a name changed.
pub fn sync_signal_refs(p: &mut Project, d: &Derived) -> bool {
    let mut changed = false;
    let tos: Vec<Id> = p.devices.values().filter(|x| x.sig_auto && sig_dir(p, x) == Some(SigDir::To)).map(|x| x.id).collect();
    for id in tos {
        let Some(i) = d.pins.iter().position(|pp| pp.device == id) else { continue };
        // only once connected
        if !d.pin_connected.get(i).copied().unwrap_or(false) {
            continue;
        }
        let pot = d.pot_of_pin[i];
        let cur = p.devices[&id].name.clone();
        let mut fixed: BTreeSet<String> = BTreeSet::new();
        let mut auto: BTreeSet<String> = BTreeSet::new();
        for &k in &d.potentials[pot].pins {
            let pp = &d.pins[k];
            let Some(o) = p.devices.get(&pp.device) else { continue };
            if o.id == id || o.sig_link == Some(id) {
                continue;
            }
            let dir = sig_dir(p, o);
            if dir.is_none() {
                // An explicit ordinary-pin assignment is a fixed signal name for an
                // automatic reference sitting on the same potential (G76).
                if let Some(signal) = o.pin_signals.get(&pp.pin_no).filter(|s| !s.is_empty()) {
                    if signal != &cur {
                        fixed.insert(signal.clone());
                    }
                }
                continue;
            }
            if o.name.is_empty() {
                continue;
            }
            // the TO's own partners (same name on other pages) carry no news
            if o.name == cur && dir == Some(SigDir::From) && !o.sig_auto {
                continue;
            }
            if o.sig_auto && dir == Some(SigDir::To) {
                auto.insert(o.name.clone());
            } else if o.name != cur {
                fixed.insert(o.name.clone());
            }
        }
        // the number of the wire running into the reference: the one ending at it, else the
        // one drawn on the segment that touches it (not just any wire of the connection)
        let pp = &d.pins[i];
        let touches = |w: &Wire| [w.a, w.b].iter().filter_map(|n| p.nodes.get(n)).any(|n| crate::model::pin_key(n.sheet, [n.x, n.y]) == crate::model::pin_key(pp.sheet, pp.pos));
        let mut at_ref: Vec<usize> = d.conductors_of_pin.get(&i).cloned().unwrap_or_default();
        if at_ref.is_empty() {
            at_ref = d
                .wirenets
                .iter()
                .filter(|wn| wn.pins.contains(&i))
                .flat_map(|wn| wn.wires.iter())
                .filter_map(|w| p.wires.get(w))
                .filter(|w| touches(w))
                .filter_map(|w| d.conductors_of_wire.get(&w.id))
                .flatten()
                .copied()
                .collect();
        }
        at_ref.sort_unstable();
        let wire_no = at_ref.into_iter().map(|k| d.conductors[k].number.clone()).find(|n| !n.is_empty());
        let new = if let Some(n) = fixed.into_iter().next() {
            n
        } else if let Some(n) = wire_no {
            n
        } else {
            // several automatic TOs on one connection agree on the first name
            if !cur.is_empty() {
                auto.insert(cur.clone());
            }
            match auto.into_iter().next() {
                Some(n) => n,
                None => fresh_signal_name(p),
            }
        };
        if new != cur {
            p.devices.get_mut(&id).unwrap().name = new;
            changed = true;
        }
    }
    let froms: Vec<(Id, Id)> = p.devices.values().filter_map(|x| x.sig_link.filter(|_| x.sig_auto).map(|t| (x.id, t))).collect();
    for (f, t) in froms {
        match p.devices.get(&t).map(|x| x.name.clone()) {
            Some(n) => {
                let fd = p.devices.get_mut(&f).unwrap();
                if fd.name != n {
                    fd.name = n;
                    changed = true;
                }
            }
            // the TO was deleted: keep the name, drop the link
            None => {
                p.devices.get_mut(&f).unwrap().sig_link = None;
                changed = true;
            }
        }
    }
    if changed {
        p.touch();
    }
    changed
}

/// Where a signal reference continues (text type 1037). An outgoing reference lists the incoming
/// ones of its signal; an incoming one points back to the outgoing one(s). References that are
/// all of one direction (a supply brought in on several pages) are chained: each names the
/// next occurrence in page order and the last one the first, so a reference stays short
/// however often the signal is used.
pub fn signal_ref_targets(p: &Project, g: &GateInst) -> String {
    let Some(dev) = p.devices.get(&g.device) else { return String::new() };
    let Some(dir) = sig_dir(p, dev) else { return String::new() };
    let mut same: Vec<(usize, i64, i64, &GateInst, Option<SigDir>)> = p
        .gates
        .values()
        .filter(|x| x.sheet.is_some())
        .filter_map(|x| {
            let d = p.devices.get(&x.device)?;
            // M21: unnamed references are not one signal: only a linked pair belongs together
            let same_signal = if dev.name.is_empty() { d.id == dev.id || d.sig_link == Some(dev.id) || dev.sig_link == Some(d.id) } else { d.name == dev.name };
            if !same_signal || p.device_comp(d).map(|c| c.kind != CompKind::SignalRef).unwrap_or(true) {
                return None;
            }
            Some((p.sheet_index(x.sheet.unwrap()), (x.x * 100.0) as i64, (x.y * 100.0) as i64, x, sig_dir(p, d)))
        })
        .collect();
    same.sort_by_key(|e| (e.0, e.1, e.2, e.3.id));
    // the other ends: on other sheets first; one on this sheet only when there is none elsewhere
    let mut other: Vec<&GateInst> = same.iter().filter(|e| e.4 != Some(dir) && e.3.sheet != g.sheet).map(|e| e.3).collect();
    if other.is_empty() {
        other = same.iter().filter(|e| e.4 != Some(dir) && e.3.id != g.id).map(|e| e.3).collect();
    }
    let me = same.iter().position(|e| e.3.id == g.id);
    let picked: Vec<&GateInst> = if !other.is_empty() {
        match (p.settings.sig_ref_type, me) {
            (SigRefType::AutoPointToPoint, Some(me)) => {
                let opp = |e: &&(usize, i64, i64, &GateInst, Option<SigDir>)| e.4 != Some(dir);
                // a pair linked with Connect to stays together
                let linked = same.iter().filter(opp).find(|e| {
                    let d = &p.devices[&e.3.device];
                    d.sig_link == Some(dev.id) || dev.sig_link == Some(d.id)
                });
                let one = linked.or_else(|| match dir {
                    // a source names the next destination, a destination the source before it
                    SigDir::To => same[me + 1..].iter().find(opp).or_else(|| same[..me].iter().find(opp)),
                    SigDir::From => same[..me].iter().rev().find(opp).or_else(|| same[me + 1..].iter().rev().find(opp)),
                });
                one.map(|e| vec![e.3]).unwrap_or(other)
            }
            _ => other,
        }
    } else {
        // chain through the references on other sheets
        let pages: Vec<&GateInst> = same.iter().map(|e| e.3).filter(|x| x.sheet != g.sheet || x.id == g.id).collect();
        let Some(me) = pages.iter().position(|x| x.id == g.id) else { return String::new() };
        if pages.len() < 2 {
            return String::new();
        }
        vec![pages[(me + 1) % pages.len()]]
    };
    let short = |x: &GateInst| sig_ref_text(p, x, g.sheet);
    let mut refs: Vec<(usize, String)> = picked.into_iter().map(|x| (p.sheet_index(x.sheet.unwrap()), short(x))).collect();
    refs.sort();
    refs.dedup();
    refs.into_iter().map(|r| r.1).collect::<Vec<_>>().join(" ")
}

/// One target of a signal reference as the settings write it: the standard `/page.cell`
/// (".cell" on the same sheet), or the Reference Format with its placeholders, between the
/// prefix and suffix.
pub fn sig_ref_text(p: &Project, x: &GateInst, from_sheet: Option<Id>) -> String {
    let Some(sid) = x.sheet else { return String::new() };
    let st = &p.settings;
    let same = from_sheet == Some(sid) && st.sig_ref_shorten;
    let body = if st.sig_ref_format.trim().is_empty() {
        let r = gate_ref(p, x, from_sheet);
        // a reference on this same sheet leaves the page out: ".F4"
        match (same, r.rfind('/').and_then(|k| r[k..].find('.').map(|i| k + i))) {
            (true, Some(i)) => r[i..].to_string(),
            _ => r,
        }
    } else {
        let Some(sheet) = p.sheet(sid) else { return String::new() };
        let grid = p.sheet_grid(sid);
        let at = [x.x, x.y];
        let (hla, loc, page) = if same { ("", "", "") } else { (sheet.hla.as_str(), sheet.loc.as_str(), sheet.name.as_str()) };
        st.sig_ref_format
            .replace("{hla}", hla)
            .replace("{loc}", loc)
            .replace("{page}", page)
            .replace("{row}", &grid.row_of(at[1]))
            .replace("{col}", &grid.column_of(at[0]).to_string())
            .replace("{cell}", &p.cell_ref(sid, at))
    };
    format!("{}{}{}", st.sig_ref_prefix, body, st.sig_ref_suffix)
}

// ───────────────────────────── numbering ─────────────────────────────

/// What a numbering run did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Numbered {
    /// conductors that had no number
    pub new: usize,
    /// conductors that shared their number with an earlier one and got a number of their own
    pub repaired: usize,
}

/// Automatic wire numbering: every conductor gets a number no other conductor in the project
/// has. Numbers already given are kept, except a repeated one: the first conductor (in
/// numbering order) keeps it, the others are numbered anew. Numbers of conductors that no
/// longer exist are dropped. The signal name is never used as a wire number: it is a label of
/// the potential ("wires show"), the wire number identifies one physical wire.
pub fn number_wires(p: &mut Project) -> Numbered {
    let d = compute(p);
    let scheme = p.settings.numbering;
    let areas: HashMap<Id, (String, String)> = p.sheets.iter().map(|s| (s.id, (s.hla.clone(), s.loc.clone()))).collect();
    let area = |sheet: Id| areas.get(&sheet).cloned().unwrap_or_default();
    let sheet_of = |c: &Conductor| -> Id {
        c.ends[0].map(|i| d.pins[i].sheet).or_else(|| c.wires.first().and_then(|w| p.wires.get(w)).map(|w| w.sheet)).unwrap_or(0)
    };
    // numbers kept: the first holder of each
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut keep = vec![false; d.conductors.len()];
    let mut res = Numbered::default();
    for (k, c) in d.conductors.iter().enumerate() {
        if !c.number.is_empty() {
            if used.insert(c.number.clone()) {
                keep[k] = true;
            } else {
                res.repaired += 1;
            }
        }
    }
    let mut serial = p.settings.number_start;
    let mut per_sheet: HashMap<Id, u32> = HashMap::new();
    let mut out: Vec<WireNo> = vec![];
    for (k, c) in d.conductors.iter().enumerate() {
        if keep[k] {
            out.push(WireNo { ends: c.key, number: c.number.clone() });
            continue;
        }
        let sheet = sheet_of(c);
        let sheet_name = p.sheet(sheet).map(|s| s.name.clone()).unwrap_or_default();
        let (h, l) = area(sheet);
        // pin names as the page shows them (without its own =HLA +location) …
        let short = |i: usize| crate::listpages::relative_to(p, &crate::reports::pin_label(p, &d, i), &h, &l);
        // … or in full where the short name is taken elsewhere in the project
        let full = |i: usize| crate::reports::pin_label(p, &d, i);
        let cands: Vec<String> = match scheme {
            WireNumbering::SheetColumn => {
                let x = c.ends[0].map(|i| d.pins[i].pos[0]).or_else(|| c.wires.first().and_then(|w| p.wires.get(w)).and_then(|w| p.nodes.get(&w.a)).map(|n| n.x));
                x.map(|x| format!("{sheet_name}.{}", p.sheet_frame(sheet).column_of(x))).into_iter().collect()
            }
            // a pin wired on both sides (a terminal) names its second wire after the other end
            WireNumbering::DevicePin => {
                let ends: Vec<usize> = c.ends.iter().flatten().copied().collect();
                ends.iter().map(|&i| short(i)).chain(ends.iter().map(|&i| full(i))).collect()
            }
            WireNumbering::DevicePinBoth => match c.ends {
                [Some(a), Some(b)] => vec![format!("{}/{}", short(a), short(b)), format!("{}/{}", full(a), full(b))],
                [Some(a), None] => vec![short(a), full(a)],
                _ => vec![],
            },
            _ => vec![],
        };
        let num = if let Some(first) = cands.first() {
            match cands.iter().find(|c| !used.contains(*c)) {
                Some(c) => c.clone(),
                // all taken: a, b, c … after the first
                None => (0u32..).map(|k| format!("{first}{}", suffix_letters(k))).find(|c| !used.contains(c)).unwrap(),
            }
        } else {
            loop {
                let cand = match scheme {
                    WireNumbering::SheetNumber => {
                        let n = per_sheet.entry(sheet).or_insert(p.settings.number_start);
                        *n += 1;
                        format!("{sheet_name}.{}", *n - 1)
                    }
                    _ => {
                        serial += 1;
                        (serial - 1).to_string()
                    }
                };
                if !used.contains(&cand) {
                    break cand;
                }
            }
        };
        used.insert(num.clone());
        if c.number.is_empty() {
            res.new += 1;
        }
        out.push(WireNo { ends: c.key, number: num });
    }
    p.wire_numbers = out;
    p.touch();
    res
}

/// a, b, …, z, aa, ab, …
fn suffix_letters(mut k: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push((b'a' + (k % 26) as u8) as char);
        if k < 26 {
            break;
        }
        k = k / 26 - 1;
    }
    out.iter().rev().collect()
}

pub fn clear_wire_numbers(p: &mut Project) {
    p.wire_numbers.clear();
    p.touch();
}

/// The other conductor already carrying `num`, if any (wire numbers are unique).
pub fn wire_number_holder(d: &Derived, k: usize, num: &str) -> Option<usize> {
    let num = num.trim();
    d.conductors.iter().enumerate().find(|(j, c)| *j != k && !num.is_empty() && c.number == num).map(|(j, _)| j)
}

/// Give conductor `k` the number `num` (empty clears it). A number another conductor carries
/// is refused: the error names that wire.
pub fn set_conductor_number(p: &mut Project, d: &Derived, k: usize, num: &str) -> Result<(), String> {
    let Some(c) = d.conductors.get(k) else { return Err("no such wire".into()) };
    if let Some(j) = wire_number_holder(d, k, num) {
        return Err(format!("{} is already the number of the wire {}", num.trim(), conductor_name(p, d, j)));
    }
    p.wire_numbers.retain(|n| n.ends != c.key);
    if !num.trim().is_empty() {
        p.wire_numbers.push(WireNo { ends: c.key, number: num.trim().to_string() });
    }
    p.touch();
    Ok(())
}

/// Confirm wiring order `order` (device pins of chain `k`, in the order the wires run). The wires
/// between pins that are no longer neighbours lose their numbers: number them again.
pub fn set_wire_order(p: &mut Project, d: &Derived, k: usize, order: &[usize]) {
    let Some(ch) = d.chains.get(k) else { return };
    let mut set: Vec<WireEnd> = ch.ends.iter().map(|&i| (d.pins[i].device, d.pins[i].pin_no)).collect();
    set.sort_unstable();
    p.wire_orders.retain(|o| {
        let mut x = o.pins.clone();
        x.sort_unstable();
        x != set
    });
    p.wire_orders.push(WireOrder { pins: order.iter().map(|&i| (d.pins[i].device, d.pins[i].pin_no)).collect() });
    p.touch();
}

/// Back to the order proposed from the drawing.
pub fn clear_wire_order(p: &mut Project, d: &Derived, k: usize) {
    let Some(ch) = d.chains.get(k) else { return };
    let mut set: Vec<WireEnd> = ch.ends.iter().map(|&i| (d.pins[i].device, d.pins[i].pin_no)).collect();
    set.sort_unstable();
    p.wire_orders.retain(|o| {
        let mut x = o.pins.clone();
        x.sort_unstable();
        x != set
    });
    p.touch();
}

/// Colour and cross-section of conductor `c` over all its segments. One value where they agree
/// (segments without a value do not count); "mixed: BK / BU" and `true` where they do not.
pub fn conductor_material(p: &Project, c: &Conductor) -> (String, String, bool) {
    let mut cols: Vec<&str> = vec![];
    let mut secs: Vec<&str> = vec![];
    for w in c.wires.iter().filter_map(|w| p.wires.get(w)) {
        if !w.color.is_empty() && !cols.contains(&w.color.as_str()) {
            cols.push(&w.color);
        }
        if !w.section.is_empty() && !secs.contains(&w.section.as_str()) {
            secs.push(&w.section);
        }
    }
    let one = |v: &[&str]| if v.len() > 1 { format!("mixed: {}", v.join(" / ")) } else { v.first().map(|x| x.to_string()).unwrap_or_default() };
    (one(&cols), one(&secs), cols.len() > 1 || secs.len() > 1)
}

/// "-K1:13 → -X1:2" (an open end reads "open").
pub fn conductor_name(p: &Project, d: &Derived, k: usize) -> String {
    let Some(c) = d.conductors.get(k) else { return String::new() };
    let end = |e: Option<usize>| e.map(|i| crate::reports::pin_label(p, d, i)).unwrap_or_else(|| "open".into());
    format!("{} → {}", end(c.ends[0]), end(c.ends[1]))
}

/// The number of the first numbered conductor along wire net `k`.
pub fn wirenet_number<'a>(d: &'a Derived, k: usize) -> Option<&'a str> {
    let wn = d.wirenets.get(k)?;
    wn.wires.iter().filter_map(|w| d.conductors_of_wire.get(w)).flatten().map(|&c| d.conductors[c].number.as_str()).find(|n| !n.is_empty())
}

// ───────────────────── component swap / library update impact (G31 / G48) ─────────────────────

/// Impact on one pin or connection point when replacing a device's component or updating from library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinImpact {
    pub device: Id,
    pub designation: String,
    pub pin_name: String,
    pub detail: String,
}

impl PinImpact {
    #[allow(dead_code)]
    pub fn summary(&self) -> String {
        format!("{}: pin {}: {}", self.designation, self.pin_name, self.detail)
    }
}

/// Simulate switching `dev_id` to `new_comp` (using symbols from `lib`) and report every
/// pin whose signal changes, loses connection, or whose connection point moves (G31 / G48).
pub fn preview_component_change(p: &Project, lib: &Library, dev_id: Id, new_comp: &ComponentDef) -> Vec<PinImpact> {
    let Some(dev) = p.devices.get(&dev_id) else { return vec![] };
    let Some(old_comp) = p.device_comp(dev) else { return vec![] };
    let designation = p.designation(dev);
    let d_old = compute(p);

    let mut p_sim = p.clone();
    // Ensure new component & symbols exist in p_sim.library
    if let Some(pos) = p_sim.library.components.iter().position(|c| c.name == new_comp.name && c.version == new_comp.version) {
        std::sync::Arc::make_mut(&mut p_sim.library).components[pos] = new_comp.clone();
    } else {
        std::sync::Arc::make_mut(&mut p_sim.library).components.push(new_comp.clone());
    }
    for g in &new_comp.gates {
        if let Some(s) = lib.symbol(&g.symbol) {
            // M20: every version goes, so the one looked up (the newest) is the library's
            std::sync::Arc::make_mut(&mut p_sim.library).symbols.retain(|x| x.name != g.symbol);
            std::sync::Arc::make_mut(&mut p_sim.library).symbols.push(s.clone());
        }
    }
    let have: BTreeSet<u32> = p_sim.device_gates(dev_id).iter().map(|g| g.gate_no).collect();
    for g in &new_comp.gates {
        if !have.contains(&g.no) {
            let gid = p_sim.alloc();
            p_sim.gates.insert(gid, GateInst { id: gid, device: dev_id, gate_no: g.no, sheet: None, x: 0.0, y: 0.0, rot: 0, text_moves: Default::default(), texts: Default::default(), hidden: Default::default(), scale: 1.0, variant: false, text_turns: Default::default(), text_fmt: Default::default() });
        }
    }
    if let Some(dm) = p_sim.devices.get_mut(&dev_id) {
        dm.component = new_comp.name.clone();
        dm.comp_version = new_comp.version;
    }
    let d_new = compute(&p_sim);

    let sig_map = |proj: &Project, der: &Derived, comp: &ComponentDef| -> BTreeMap<String, (Vec<String>, Vec<(Id, [f32; 2])>)> {
        let dv = &proj.devices[&dev_id];
        let mut out: BTreeMap<String, (Vec<String>, Vec<(Id, [f32; 2])>)> = BTreeMap::new();
        for pin in &comp.pins {
            let pname = dv.pin_names.get(&pin.no).cloned().unwrap_or_else(|| pin.name.clone());
            out.entry(pname).or_default();
        }
        for (i, pp) in der.pins.iter().enumerate() {
            if pp.device != dev_id {
                continue;
            }
            let pname = proj.pin_name(dv, pp.pin_no);
            let entry = out.entry(pname).or_default();
            if der.pin_connected[i] {
                let s = der.potentials[der.pot_of_pin[i]].signal.clone();
                if !entry.0.contains(&s) {
                    entry.0.push(s);
                }
            }
            entry.1.push((pp.sheet, pp.pos));
        }
        out
    };

    let old_map = sig_map(p, &d_old, old_comp);
    let new_map = sig_map(&p_sim, &d_new, new_comp);
    let mut all_pins: BTreeSet<String> = old_map.keys().cloned().collect();
    all_pins.extend(new_map.keys().cloned());

    let fmt_sig = |sigs: &[String]| -> String {
        if sigs.is_empty() {
            "unconnected".into()
        } else {
            sigs.join(", ")
        }
    };
    let same_pos = |a: &[(Id, [f32; 2])], b: &[(Id, [f32; 2])]| -> bool {
        if a.len() != b.len() {
            return false;
        }
        a.iter().zip(b.iter()).all(|((s1, p1), (s2, p2))| s1 == s2 && (p1[0] - p2[0]).abs() < 0.05 && (p1[1] - p2[1]).abs() < 0.05)
    };

    let mut impacts = vec![];
    for pname in all_pins {
        match (old_map.get(&pname), new_map.get(&pname)) {
            (Some((os, op)), Some((ns, np))) => {
                let sig_changed = os != ns;
                let pos_changed = !op.is_empty() && !same_pos(op, np);
                if sig_changed || pos_changed {
                    let mut parts = vec![];
                    if sig_changed {
                        parts.push(format!("signal {} → {}", fmt_sig(os), fmt_sig(ns)));
                    }
                    if pos_changed {
                        if let (Some((_, p0)), Some((_, p1))) = (op.first(), np.first()) {
                            parts.push(format!("connection point ({:.0},{:.0}) → ({:.0},{:.0})", p0[0], p0[1], p1[0], p1[1]));
                        } else {
                            parts.push("connection point removed".into());
                        }
                    }
                    impacts.push(PinImpact { device: dev_id, designation: designation.clone(), pin_name: pname, detail: parts.join("; ") });
                }
            }
            (Some((os, op)), None) => {
                if !os.is_empty() || !op.is_empty() {
                    impacts.push(PinImpact {
                        device: dev_id,
                        designation: designation.clone(),
                        pin_name: pname,
                        detail: format!("pin removed (was {})", fmt_sig(os)),
                    });
                }
            }
            (None, Some((ns, _))) => {
                if !ns.is_empty() {
                    impacts.push(PinImpact {
                        device: dev_id,
                        designation: designation.clone(),
                        pin_name: pname,
                        detail: format!("new pin lands on signal {}", fmt_sig(ns)),
                    });
                }
            }
            (None, None) => {}
        }
    }
    impacts
}

/// Preview pin/signal impacts across the whole project before `Update Project from Library` (G48).
pub fn preview_library_update(p: &Project, lib: &Library) -> Vec<PinImpact> {
    let mut out = vec![];
    for dev in p.devices.values() {
        let Some(cur) = lib.current_component(&dev.component) else { continue };
        let sym_changed = cur.gates.iter().any(|g| match (p.library.symbol(&g.symbol), lib.symbol(&g.symbol)) {
            (Some(ps), Some(ls)) => ps != ls,
            _ => false,
        });
        if cur.version <= dev.comp_version && !sym_changed {
            continue;
        }
        let old_gates: Vec<u32> = p.device_gates(dev.id).iter().map(|g| g.gate_no).collect();
        if old_gates.iter().any(|g| cur.gate(*g).is_none()) {
            continue;
        }
        out.extend(preview_component_change(p, lib, dev.id, cur));
    }
    out
}

/// One pin or wire segment belonging to a matching signal / wire net (QT p. 62; G46).
#[derive(Clone, Debug, PartialEq)]
pub struct SignalOccurrence {
    pub signal: String,
    pub sheet: Id,
    pub pos: [f32; 2],
    pub gate: Option<Id>,
    pub wire: Option<Id>,
    pub label: String,
}

/// Find every pin and wire segment matching `query` (wildcard or substring on signal / wire number; G46).
pub fn find_signal_occurrences(p: &Project, d: &Derived, query: &str) -> Vec<SignalOccurrence> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    let mut matching_pots = std::collections::BTreeSet::new();
    for (pi, pot) in d.potentials.iter().enumerate() {
        if !pot.signal.is_empty() && crate::model::text_matches(&pot.signal, q) {
            matching_pots.insert(pi);
        }
    }
    // Connected pins on matching potentials
    for (i, pp) in d.pins.iter().enumerate() {
        let Some(&pi) = d.pot_of_pin.get(i) else { continue };
        if !matching_pots.contains(&pi) {
            continue;
        }
        let sig = &d.potentials[pi].signal;
        let Some(dev) = p.devices.get(&pp.device) else { continue };
        let sh_name = p.sheet(pp.sheet).map(|s| s.name.as_str()).unwrap_or("?");
        let place = format!("/{}.{}", sh_name, p.cell_ref(pp.sheet, pp.pos));
        let lbl = if p.device_comp(dev).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
            format!("{} — signal ref {}  {place}", sig, dev.name)
        } else {
            format!("{} — pin {}{}{}  {place}", sig, p.designation(dev), p.settings.sep_pin, p.pin_name(dev, pp.pin_no))
        };
        out.push(SignalOccurrence {
            signal: sig.clone(),
            sheet: pp.sheet,
            pos: pp.pos,
            gate: Some(pp.gate),
            wire: None,
            label: lbl,
        });
    }
    // Drawn wire segments on matching potentials or with a matching wire number
    for w in p.wires.values() {
        let wn = d.wirenet_of_wire.get(&w.id).and_then(|&wi| d.wirenets.get(wi));
        let pot_sig = wn.and_then(|net| d.potentials.get(net.potential)).map(|pot| pot.signal.as_str()).unwrap_or("");
        let pot_match = wn.map(|net| matching_pots.contains(&net.potential)).unwrap_or(false);
        let nums: Vec<&str> = d.conductors_of_wire.get(&w.id).into_iter().flatten().map(|&k| d.conductors[k].number.as_str()).filter(|n| !n.is_empty()).collect();
        let num_match = nums.iter().any(|n| crate::model::text_matches(n, q));
        if !pot_match && !num_match {
            continue;
        }
        let (Some(a), Some(b)) = (p.nodes.get(&w.a), p.nodes.get(&w.b)) else { continue };
        let mid = [(a.x + b.x) / 2.0, (a.y + b.y) / 2.0];
        let sh_name = p.sheet(w.sheet).map(|s| s.name.as_str()).unwrap_or("?");
        let place = format!("/{}.{}", sh_name, p.cell_ref(w.sheet, mid));
        let sig_txt = if !pot_sig.is_empty() { pot_sig } else { nums.first().copied().unwrap_or("") };
        let num_part = if nums.is_empty() { String::new() } else { format!(" #{}", nums.join(" #")) };
        out.push(SignalOccurrence {
            signal: sig_txt.to_string(),
            sheet: w.sheet,
            pos: mid,
            gate: None,
            wire: Some(w.id),
            label: format!("{sig_txt} — line{num_part}  {place}"),
        });
    }
    out
}

// ───────────────────────────── checks ─────────────────────────────

fn run_checks(p: &Project, d: &mut Derived) {
    let mut out = std::mem::take(&mut d.checks);
    // duplicate designations (terminals share a strip name, signal refs share names); S1/S2:
    // case is ignored, and a strip named like a device at the same =/+ is a duplicate too
    let mut seen: BTreeMap<String, (String, usize)> = BTreeMap::new();
    let mut strips: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for dev in p.devices.values() {
        let kind = p.device_comp(dev).map(|c| c.kind);
        let key = format!("{}\u{0}{}\u{0}{}", dev.hla.to_lowercase(), dev.loc.to_lowercase(), dev.name.to_lowercase());
        if kind == Some(CompKind::Device) {
            let e = seen.entry(key).or_insert_with(|| (p.designation(dev), 0));
            e.1 += 1;
        } else if kind == Some(CompKind::Terminal) {
            strips.entry(key).or_default().insert(p.designation(dev));
        }
    }
    for (key, names) in &strips {
        // each distinct spelling is its own strip
        let e = seen.entry(key.clone()).or_insert_with(|| (names.iter().next().cloned().unwrap_or_default(), 0));
        e.1 += names.len();
    }
    for (name, n) in seen.values() {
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
    // a device whose component is not in the library cannot be listed: say so, never drop it
    // from the parts list, device list or terminal plan without a word
    for dev in p.devices.values() {
        if p.device_comp(dev).is_none() {
            let at = p.gates.values().find(|g| g.device == dev.id && g.sheet.is_some());
            out.push(Check {
                severity: Severity::Error,
                text: format!(
                    "{}: component {} (version {}) is not in the project's library; the device is missing from the parts list, device list and terminal plan",
                    p.designation(dev),
                    if dev.component.is_empty() { "(none)" } else { dev.component.as_str() },
                    dev.comp_version
                ),
                sheet: at.and_then(|g| g.sheet),
                at: at.map(|g| [g.x, g.y]),
            });
        }
    }
    // the parts list shows one description, supplier and price per article
    for (part, names) in crate::listpages::bom_conflicts(p) {
        out.push(Check {
            severity: Severity::Warning,
            text: format!("Article {part}: its components differ in description, supplier or price ({}); the parts list shows the first", names.join(", ")),
            sheet: None,
            at: None,
        });
    }
    // parts-list entries that cannot be ordered
    {
        let mut no_part: Vec<String> = crate::listpages::bom_items(p).into_iter().filter(|i| i.part.is_empty()).map(|i| i.designation).collect();
        if !no_part.is_empty() {
            no_part.sort_by_cached_key(|n| crate::reports::natural_key(n));
            no_part.dedup();
            out.push(Check {
                severity: Severity::Warning,
                text: format!(
                    "{} device(s) in the parts list have no article number ({}{}); give the component one, or set the device not BOM relevant",
                    no_part.len(),
                    no_part.iter().take(5).cloned().collect::<Vec<_>>().join(", "),
                    if no_part.len() > 5 { ", …" } else { "" }
                ),
                sheet: None,
                at: None,
            });
        }
    }
    // wires without a number have no ferrule: the wire list and terminal plan show them blank
    {
        let unnumbered: Vec<usize> = (0..d.conductors.len()).filter(|&k| d.conductors[k].number.is_empty() && d.conductors[k].ends.iter().all(|e| e.is_some())).collect();
        if let Some(&k) = unnumbered.first() {
            let numbered = d.conductors.iter().any(|c| !c.number.is_empty());
            let pp = d.conductors[k].ends[0].map(|i| &d.pins[i]);
            out.push(Check {
                severity: if numbered { Severity::Warning } else { Severity::Info },
                text: format!(
                    "{} wire(s) have no wire number (first: {}); run Number Wires before issuing the wire list, terminal plan or ferrules",
                    unnumbered.len(),
                    conductor_name(p, d, k)
                ),
                sheet: pp.map(|pp| pp.sheet),
                at: pp.map(|pp| pp.pos),
            });
        }
    }
    // unconnected pins
    for (i, pp) in d.pins.iter().enumerate() {
        if !d.pin_connected[i] {
            let dev = &p.devices[&pp.device];
            // a symbol placed only to illustrate need not be wired
            if p.device_comp(dev).map(|c| c.is_symbolic()).unwrap_or(false) {
                continue;
            }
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
    // open wire ends (wire count per node counted once: large projects stay linear)
    let mut wires_at: HashMap<Id, usize> = HashMap::new();
    for w in p.wires.values() {
        *wires_at.entry(w.a).or_default() += 1;
        *wires_at.entry(w.b).or_default() += 1;
    }
    for n in p.nodes.values() {
        let deg = d.node_degree.get(&n.id).copied().unwrap_or(0);
        let wires_here = wires_at.get(&n.id).copied().unwrap_or(0);
        if wires_here == 1 && deg <= 1 {
            let sf = p.sheet_frame(n.sheet);
            out.push(Check {
                severity: Severity::Warning,
                text: format!("Open wire end at column {} of sheet {}", sf.column_of(n.x), p.sheet(n.sheet).map(|s| s.name.as_str()).unwrap_or("?")),
                sheet: Some(n.sheet),
                at: Some([n.x, n.y]),
            });
        }
    }
    // master / slave placement
    let mut gates_of: HashMap<Id, Vec<&GateInst>> = HashMap::new();
    for g in p.gates.values() {
        gates_of.entry(g.device).or_default().push(g);
    }
    for dev in p.devices.values() {
        let Some(comp) = p.device_comp(dev) else { continue };
        let gates: &[&GateInst] = gates_of.get(&dev.id).map(|v| v.as_slice()).unwrap_or(&[]);
        for g in gates {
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
    // signal references without partner: per signal, how many lead out (TO) and in (FROM).
    // An unnamed reference is its own signal; a linked pair (Connect to) shares the TO's name.
    let mut sig_count: BTreeMap<String, (usize, usize, Option<(Id, [f32; 2])>)> = BTreeMap::new();
    let mut unnamed: Vec<(Id, [f32; 2])> = vec![];
    for g in p.gates.values().filter(|g| g.sheet.is_some()) {
        if let Some(dev) = p.devices.get(&g.device) {
            let Some(dir) = sig_dir(p, dev) else { continue };
            if dev.name.is_empty() {
                if !sig_paired(p, dev.id) {
                    unnamed.push((g.sheet.unwrap(), [g.x, g.y]));
                }
                continue;
            }
            let e = sig_count.entry(dev.name.clone()).or_insert((0, 0, None));
            if dir == SigDir::To { e.0 += 1 } else { e.1 += 1 }
            e.2.get_or_insert((g.sheet.unwrap(), [g.x, g.y]));
        }
    }
    for (s, (to, from, at)) in sig_count {
        let text = if to + from == 1 {
            format!("Signal reference {s} has no counterpart")
        } else if from == 0 {
            format!("Signal reference {s}: {to} outgoing references and no incoming one")
        } else if to == 0 {
            format!("Signal reference {s}: {from} incoming references and no outgoing one")
        } else {
            continue;
        };
        out.push(Check { severity: Severity::Info, text, sheet: at.map(|a| a.0), at: at.map(|a| a.1) });
    }
    for (sheet, at) in unnamed {
        out.push(Check { severity: Severity::Info, text: "Signal reference without a signal has no counterpart".into(), sheet: Some(sheet), at: Some(at) });
    }
    // connections of three or more pins whose wiring order is only proposed from the drawing
    let proposed: Vec<&Chain> = d.chains.iter().filter(|c| c.needs_order() && !c.confirmed).collect();
    if let Some(first) = proposed.first() {
        let pp = &d.pins[first.ends[0]];
        out.push(Check {
            severity: Severity::Info,
            text: format!(
                "{} connection(s) of three or more pins have a proposed wiring order (first: {}); confirm it in the wire's Properties before issuing the wire list",
                proposed.len(),
                first.ends.iter().map(|&i| crate::reports::pin_label(p, d, i)).collect::<Vec<_>>().join(" – ")
            ),
            sheet: Some(pp.sheet),
            at: Some(pp.pos),
        });
    }
    // one wire is one colour and one cross-section from end to end
    for (k, c) in d.conductors.iter().enumerate() {
        let (col, sec, mixed) = conductor_material(p, c);
        if mixed {
            let at = c.ends[0].map(|i| &d.pins[i]);
            let what: Vec<&str> = [col.as_str(), sec.as_str()].into_iter().filter(|x| x.starts_with("mixed")).collect();
            out.push(Check {
                severity: Severity::Warning,
                text: format!("Wire {} ({}) changes along its way: {}", if c.number.is_empty() { "?" } else { &c.number }, conductor_name(p, d, k), what.join("; ")),
                sheet: at.map(|pp| pp.sheet),
                at: at.map(|pp| pp.pos),
            });
        }
    }
    // a wire number identifies one physical wire: the same number on two is an error
    let mut by_number: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (k, c) in d.conductors.iter().enumerate() {
        if !c.number.is_empty() {
            by_number.entry(c.number.as_str()).or_default().push(k);
        }
    }
    for (num, ks) in by_number.iter().filter(|(_, ks)| ks.len() > 1) {
        let names: Vec<String> = ks.iter().map(|&k| conductor_name(p, d, k)).collect();
        let at = ks[1..].iter().find_map(|&k| d.conductors[k].ends[0]).map(|i| &d.pins[i]);
        out.push(Check {
            severity: Severity::Error,
            text: format!("Wire number {num} is used by {} wires ({}); Number Wires gives the others a number of their own", ks.len(), names.join(", ")),
            sheet: at.map(|pp| pp.sheet),
            at: at.map(|pp| pp.pos),
        });
    }
    // net loops (G20): when allow_net_loops is false, flag wire nets whose segment graph has a cycle
    if !p.settings.allow_net_loops {
        for (k, wn) in d.wirenets.iter().enumerate() {
            // a segment joining two nodes that are already joined closes a loop (union-find,
            // so a loop is found however many separate pieces the net has)
            let mut parent: HashMap<Id, Id> = HashMap::new();
            fn root(parent: &mut HashMap<Id, Id>, mut x: Id) -> Id {
                while let Some(&p) = parent.get(&x) {
                    if p == x {
                        break;
                    }
                    let gp = parent.get(&p).copied().unwrap_or(p);
                    parent.insert(x, gp);
                    x = p;
                }
                x
            }
            let mut looped = false;
            let mut first_sheet = None;
            let mut first_at = None;
            for wid in &wn.wires {
                if let Some(w) = p.wires.get(wid) {
                    parent.entry(w.a).or_insert(w.a);
                    parent.entry(w.b).or_insert(w.b);
                    let (ra, rb) = (root(&mut parent, w.a), root(&mut parent, w.b));
                    if ra == rb {
                        looped = true;
                    } else {
                        parent.insert(ra, rb);
                    }
                    if first_sheet.is_none() {
                        first_sheet = Some(w.sheet);
                        first_at = p.nodes.get(&w.a).map(|n| [n.x, n.y]);
                    }
                }
            }
            if looped {
                let net_num = wirenet_number(d, k).unwrap_or("?");
                out.push(Check {
                    severity: Severity::Warning,
                    text: format!("Connection net {net_num} contains a loop"),
                    sheet: first_sheet,
                    at: first_at,
                });
            }
        }
    }
    // cables and panel wiring (G41, G42)
    out.extend(crate::wiring::checks(p, d));
    out.sort_by(|a, b| a.severity.cmp(&b.severity));
    // Keep the complete set in Derived for navigation, regression checks, and future level
    // selection. The Results panel and Verify counters apply G151's visible level filter.
    d.checks = out;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(p: &Project, n: &str) -> usize {
        p.sheets.iter().position(|s| s.name == n).unwrap()
    }

    #[test]
    fn g92_signal_lists_expand_ranges_and_lists() {
        assert_eq!(expand_signal_list("DI0..DI3"), ["DI0", "DI1", "DI2", "DI3"]);
        assert_eq!(expand_signal_list("L1..L3, N; PE"), ["L1", "L2", "L3", "N", "PE"]);
        assert_eq!(expand_signal_list("D02..D00"), ["D02", "D01", "D00"]);
        assert_eq!(expand_signal_list("X8..10"), ["X8", "X9", "X10"]);
        assert_eq!(expand_signal_list(" 24V DC ,,0V"), ["24V DC", "0V"]);
        // not a range: kept as one name
        assert_eq!(expand_signal_list("A..B"), ["A..B"]);
        assert_eq!(expand_signal_list("A1..B3"), ["A1..B3"]);
    }

    /// Two unnamed potentials with an ordinary device pin each.
    fn g92_unnamed(p: &Project, d: &Derived) -> (usize, usize) {
        let ordinary = |k: usize| d.potentials[k].pins.iter().any(|&i| p.devices.get(&d.pins[i].device).map(|x| sig_dir(p, x).is_none() && p.device_comp(x).map(|c| c.kind != CompKind::SignalRef).unwrap_or(true)).unwrap_or(false));
        let v: Vec<usize> = (0..d.potentials.len()).filter(|&k| !d.potentials[k].user && d.potentials[k].pins.len() > 1 && ordinary(k)).collect();
        assert!(v.len() >= 2, "demo needs two unnamed signals");
        (v[0], v[1])
    }

    #[test]
    fn g92_naming_an_unnamed_signal_then_renaming_it_everywhere() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        let (a, _) = g92_unnamed(&p, &d);
        let anchor = d.potentials[a].pins[0];
        let key = (d.pins[anchor].gate, d.pins[anchor].node_no);
        let pot_of = |p: &Project| {
            let d = compute(p);
            let i = d.pins.iter().position(|pp| (pp.gate, pp.node_no) == key).unwrap();
            let k = d.pot_of_pin[i];
            (d.potentials[k].signal.clone(), d.potentials[k].user, d.potentials[k].pins.len())
        };
        let before = pot_of(&p).2;
        assert_eq!(name_potential(&mut p, &d, a, "G92_A"), Ok(1));
        assert_eq!(pot_of(&p), ("G92_A".into(), true, before), "named, same pins");
        // rename: every pin signal and reference with the old name follows
        let d = compute(&p);
        let k = d.potentials.iter().position(|x| x.signal == "G92_A").unwrap();
        assert!(name_potential(&mut p, &d, k, "G92_B").unwrap() >= 1);
        assert_eq!(pot_of(&p).0, "G92_B");
        assert!(p.devices.values().all(|x| x.pin_signals.values().all(|s| s != "G92_A")));
        // a named reference is renamed too and stops following automatically
        let lib_ref = p.devices.values().find(|x| p.device_comp(x).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) && !x.name.is_empty()).map(|x| (x.id, x.name.clone()));
        if let Some((id, old)) = lib_ref {
            assert!(rename_signal(&mut p, &old, "G92_REF") >= 1);
            assert_eq!(p.devices[&id].name, "G92_REF");
            assert!(p.devices[&id].sig_link.is_some() || !p.devices[&id].sig_auto);
        }
    }

    #[test]
    fn g92_an_existing_name_is_refused_but_change_signals_joins_on_purpose() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        let (a, b) = g92_unnamed(&p, &d);
        let key_b = (d.pins[d.potentials[b].pins[0]].gate, d.pins[d.potentials[b].pins[0]].node_no);
        name_potential(&mut p, &d, a, "G92_X").unwrap();
        let d = compute(&p);
        let n_pots = d.potentials.len();
        // potential numbers are recomputed: find b again by one of its pins
        let b2 = d.pot_of_pin[d.pins.iter().position(|pp| (pp.gate, pp.node_no) == key_b).unwrap()];
        assert!(!d.potentials[b2].user);
        assert!(name_potential(&mut p, &d, b2, "G92_X").is_err(), "silent join refused");
        assert!(name_potential(&mut p, &d, b2, "#7").is_err());
        assert!(name_potential(&mut p, &d, b2, "  ").is_err());
        // Change Signals on Selected Pins gives the same name on purpose: one signal
        let pin = d.potentials[b2].pins.iter().map(|&i| &d.pins[i]).find(|pp| sig_dir(&p, &p.devices[&pp.device]).is_none() && p.device_comp(&p.devices[&pp.device]).map(|c| c.kind != CompKind::SignalRef).unwrap_or(true)).map(|pp| (pp.device, pp.pin_no)).unwrap();
        assert_eq!(set_pin_signals(&mut p, &[(pin.0, pin.1, "G92_X".into())]), 1);
        assert_eq!(set_pin_signals(&mut p, &[(pin.0, pin.1, "G92_X".into())]), 0, "no change the second time");
        let d = compute(&p);
        assert_eq!(d.potentials.len(), n_pots - 1, "two signals became one");
        assert_eq!(d.potentials.iter().filter(|x| x.signal == "G92_X").count(), 1);
        // clearing it splits them again
        assert_eq!(set_pin_signals(&mut p, &[(pin.0, pin.1, String::new())]), 1);
        assert_eq!(compute(&p).potentials.len(), n_pots);
    }

    #[test]
    fn g92_pins_of_selected_symbols_come_in_reading_order_without_references() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        let s = p.sheets[sh(&p, "1")].id;
        let gates: Vec<Id> = p.gates.values().filter(|g| g.sheet == Some(s)).map(|g| g.id).collect();
        let v = pins_of_gates(&p, &d, &gates);
        assert!(!v.is_empty());
        for w in v.windows(2) {
            let (a, b) = (d.pins[w[0]].pos, d.pins[w[1]].pos);
            assert!((a[1] * 10.0).round() < (b[1] * 10.0).round() || ((a[1] * 10.0).round() == (b[1] * 10.0).round() && a[0] <= b[0]), "{a:?} before {b:?}");
        }
        assert!(v.iter().all(|&i| p.device_comp(&p.devices[&d.pins[i].device]).map(|c| c.kind != CompKind::SignalRef).unwrap_or(true)));
    }

    #[test]
    fn sheet_grid_gives_the_same_zones_as_the_full_sheet_frame() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let ids: Vec<Id> = p.sheets.iter().map(|s| s.id).collect();
        // per-sheet paper override and a Utility frame on another sheet
        p.sheets[0].paper = Some(Paper::A2);
        let mut util = FrameDef::utility();
        util.name = "UTIL".into();
        std::sync::Arc::make_mut(&mut p.library).frames.push(util);
        if p.sheets.len() > 1 {
            p.sheets[1].frame_name = Some("UTIL".into());
            p.sheets[1].paper = Some(Paper::A1);
        }
        for id in ids {
            let (full, grid) = (p.sheet_frame(id), p.sheet_grid(id));
            assert_eq!((full.paper, full.columns, full.rows), (grid.paper, grid.columns, grid.rows));
            assert_eq!(full.col_bounds(), grid.col_bounds());
            assert_eq!(full.row_bounds(), grid.row_bounds());
            for at in [[10.0, 10.0], [200.0, 150.0], [500.0, 400.0]] {
                assert_eq!(format!("{}{}", full.row_of(at[1]), full.column_of(at[0])), p.cell_ref(id, at));
            }
        }
    }

    #[test]
    fn library_lookup_follows_components_changed_in_place() {
        let mut lib = crate::seed::library();
        let c0 = lib.components[0].clone();
        assert_eq!(lib.component(&c0.name, c0.version).map(|c| &c.name), Some(&c0.name));
        // rename in place: the old name is gone and the new one is found
        lib.components[0].name = "RENAMED_X".into();
        assert!(lib.component("RENAMED_X", c0.version).is_some());
        assert!(lib.components.iter().all(|c| c.name != c0.name) == lib.component(&c0.name, c0.version).is_none());
        // a second version of the same name is told apart
        let mut v2 = lib.components[0].clone();
        v2.version = c0.version + 1;
        v2.description = "second".into();
        lib.components.push(v2);
        assert_eq!(lib.component("RENAMED_X", c0.version + 1).map(|c| c.description.as_str()), Some("second"));
        assert!(lib.component("RENAMED_X", c0.version).map(|c| c.description != "second").unwrap_or(false));
        assert!(lib.component("NO_SUCH_PART", 1).is_none());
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
        let (idx, n) = p.release(ReleaseKind::Modification, "Moved", "QA").unwrap();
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
        p.release(ReleaseKind::Project, "Second issue", "QA").unwrap();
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

    #[test]
    fn placing_on_a_wire_with_a_bend_point_between_the_pins_leaves_no_short() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        // a bend point (junction of nothing) on the wire where the terminal's middle will be
        p.get_or_create_node(s2, [60.0, 144.0]);
        let t = p.add_terminal("TB-2.5-GY", 1, "X3", "", "").unwrap();
        let gid = p.device_gates(t)[0].id;
        {
            let g = p.gates.get_mut(&gid).unwrap();
            (g.sheet, g.x, g.y) = (Some(s2), 60.0, 140.0);
        }
        p.insert_into_wires(gid);
        let d = compute(&p);
        let (i1, i2) = (d.pin_index[&(gid, 1)], d.pin_index[&(gid, 2)]);
        assert!(d.pin_connected[i1] && d.pin_connected[i2]);
        let wn = |i: usize| d.wirenets.iter().position(|w| w.pins.contains(&i));
        assert_ne!(wn(i1), wn(i2), "the terminal is shorted by the wire through it");
    }

    #[test]
    fn a_connection_is_all_its_segments_from_pin_to_pin() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let sorted = |mut v: Vec<Id>| {
            v.sort();
            v
        };
        // an L and a zig-zag in free space are one connection each, from either segment
        let l = p.add_wire_path(s2, &[[401.25, 201.25], [421.25, 201.25], [421.25, 221.25]]);
        assert_eq!(l.len(), 2);
        assert_eq!(sorted(connection_of_wire(&p, l[0])), sorted(l.clone()));
        assert_eq!(sorted(connection_of_wire(&p, l[1])), sorted(l.clone()));
        let z = p.add_wire_path(s2, &[[401.25, 251.25], [411.25, 251.25], [411.25, 261.25], [431.25, 261.25]]);
        assert_eq!(sorted(connection_of_wire(&p, z[2])), sorted(z.clone()));
        // a branch makes a junction: the connection ends there
        p.add_wire_path(s2, &[[411.25, 201.25], [411.25, 191.25]]);
        let c = connection_of_wire(&p, l[1]);
        assert_eq!(c.len(), 2, "junction piece and the vertical leg");
        assert!(!c.contains(&l[0]), "the leg before the junction is another connection");
        // a device pin ends a connection, even where only two segments meet on it
        let pin = pin_points(&p).into_iter().find(|pp| pp.sheet == s2).unwrap();
        let (s, q) = (pin.sheet, pin.pos);
        // free the pin first
        let at_pin: Vec<Id> = p.nodes.values().filter(|n| n.sheet == s && key(s, [n.x, n.y]) == key(s, q)).map(|n| n.id).collect();
        let touching: Vec<Id> = p.wires.values().filter(|w| at_pin.contains(&w.a) || at_pin.contains(&w.b)).map(|w| w.id).collect();
        for w in touching {
            p.delete_wire(w);
        }
        let a = p.add_wire_path(s, &[[q[0] - 7.25, q[1] - 7.25], [q[0] - 7.25, q[1] - 0.0], q]);
        let b = p.add_wire_path(s, &[q, [q[0] + 0.25, q[1] + 9.25]]);
        assert_eq!(sorted(connection_of_wire(&p, a[0])), sorted(a.clone()));
        assert_eq!(connection_of_wire(&p, b[0]), b);
    }

    #[test]
    fn delete_modification_information_and_clear_all_releases() {
        use crate::revision::ReleaseKind;
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let gid = p.gates.values().find(|g| g.sheet == Some(s2)).unwrap().id;
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        p.release(ReleaseKind::Modification, "Moved", "QA").unwrap();
        assert!(!p.change_marks.is_empty());
        assert_eq!(p.revisions.last().unwrap().index(), "1.1");
        // marks and modification releases go; the project release stays
        let (marks, revs) = p.delete_modification_info();
        assert!(marks > 0);
        assert_eq!(revs, 1);
        assert!(p.change_marks.is_empty());
        assert_eq!(p.revisions.len(), 1);
        assert_eq!(p.revisions[0].index(), "1.0");
        // the next modification release is 1.1 again
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        assert_eq!(p.release(ReleaseKind::Modification, "Again", "QA").unwrap().0, "1.1");
        // clear all: no release, no marks; the next project release is 1.0
        assert_eq!(p.clear_releases(), 2);
        assert!(p.revisions.is_empty() && p.change_marks.is_empty());
        assert_eq!(p.release(ReleaseKind::Project, "Fresh", "QA").unwrap().0, "1.0");
    }

    #[test]
    fn modification_list_sheets_carry_every_release_and_go_with_clear_all() {
        use crate::revision::ReleaseKind;
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        p.release(ReleaseKind::Project, "First", "QA").unwrap();
        let s2 = p.sheets[sh(&p, "2")].id;
        let gid = p.gates.values().find(|g| g.sheet == Some(s2)).unwrap().id;
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        p.release(ReleaseKind::Modification, "Moved", "QA").unwrap();
        let d = compute(&p);
        crate::reports::update_report_sheets(&mut p, &d, ReportKind::Changes);
        let list = p.sheets.iter().find(|s| s.report == Some(ReportKind::Changes)).unwrap().clone();
        // the list was made after both releases, yet its title block shows them, newest first
        let h: Vec<String> = p.sheet_history(&list).iter().map(|r| r[0].clone()).collect();
        let all: Vec<String> = p.revisions.iter().rev().map(|r| r.index()).collect();
        assert_eq!(h, all);
        assert_eq!(h.len(), p.revisions.len());
        assert!(p.revisions.len() >= 2);
        // clear all removes the list sheets as well
        let n = p.sheets.len();
        p.clear_releases();
        assert!(p.sheets.iter().all(|s| s.report != Some(ReportKind::Changes)));
        assert!(p.sheets.len() < n);
        assert!(!p.report_data.contains_key(&ReportKind::Changes));
    }

    #[test]
    fn terminal_plan_placements_are_links_on_screen_and_in_the_pdf() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        crate::reports::update_report_sheets(&mut p, &d, ReportKind::Terminals);
        let d = compute(&p);
        let tp = p.sheets.iter().find(|s| s.report == Some(ReportKind::Terminals)).unwrap().id;
        let links = crate::render::sheet_ref_links(&p, &d, tp);
        assert!(!links.is_empty(), "the placements of the terminals are links");
        for (lo, hi, t) in &links {
            assert!(lo[0] < hi[0] && lo[1] < hi[1], "{t}");
            assert!(crate::render::reference_target(&p, t).is_some(), "{t}");
        }
        // every placement on the plan page gets a /Link annotation in the PDF
        let count = |ids: &[Id]| String::from_utf8_lossy(&crate::render::export_pdf_sheets(&p, &d, ids)).matches("/Subtype /Link").count();
        let all: Vec<Id> = p.sheets.iter().map(|s| s.id).collect();
        let without: Vec<Id> = all.iter().copied().filter(|i| *i != tp).collect();
        assert_eq!(count(&all) - count(&without), links.len());
    }

    #[test]
    fn the_release_index_is_the_users_code() {
        use crate::revision::{next_code, ReleaseInput, ReleaseKind};
        assert_eq!(next_code("P01"), "P02");
        assert_eq!(next_code("C09"), "C10");
        assert_eq!(next_code("1.9"), "1.10");
        assert_eq!(next_code("A"), "B");
        assert_eq!(next_code("Z"), "AA");
        assert_eq!(next_code("P01-draft"), "P02-draft");
        assert_eq!(next_code("-"), "");
        // letters count up as one: AZ → BA (not AAA), keeping their case
        assert_eq!(next_code("AZ"), "BA");
        assert_eq!(next_code("ZZ"), "AAA");
        assert_eq!(next_code("Rev-Z"), "Rev-AA");
        assert_eq!(next_code("z"), "aa");
        assert_eq!(next_code("y"), "z");
        // more digits than u64 holds: no suggestion rather than one that wraps to 000…001
        assert_eq!(next_code("99999999999999999999999999"), "");
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        p.clear_releases();
        let input = |i: &str| ReleaseInput { index: i.into(), date: String::new(), text: "For comment".into(), user: "HA".into(), checked: "JB".into(), approved: "KC".into() };
        // no project release yet: a modification release is refused
        assert!(p.release_as(ReleaseKind::Modification, &input("P01")).is_err());
        assert_eq!(p.release_as(ReleaseKind::Project, &input(" P01 ")).unwrap().0, "P01");
        let r = p.last_release().unwrap();
        assert_eq!((r.index().as_str(), r.checked.as_str(), r.approved.as_str()), ("P01", "JB", "KC"));
        // the dialog offers the next code; an empty or used index is refused and changes nothing
        assert_eq!(p.suggest_index(ReleaseKind::Modification), "P02");
        let before = p.revisions.len();
        assert!(p.release_as(ReleaseKind::Modification, &input("")).is_err());
        assert!(p.release_as(ReleaseKind::Modification, &input("p01")).is_err());
        assert_eq!(p.revisions.len(), before);
        // a modification release on sheet 2 under the user's code
        let s1 = p.sheets[sh(&p, "1")].clone();
        let s2 = p.sheets[sh(&p, "2")].clone();
        let gid = p.gates.values().find(|g| g.sheet == Some(s2.id)).unwrap().id;
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        assert_eq!(p.release_as(ReleaseKind::Modification, &input("P01a")).unwrap().0, "P01a");
        assert!(p.change_marks.iter().all(|m| m.index == "P01a"));
        assert_eq!(p.sheet_history(&s2)[0][0], "P01a");
        // {revision} in a title block is the sheet's own newest release, not the project's
        assert_eq!(crate::render::expand_frame_text(&p, &s2, "{revision}"), "P01a");
        assert_eq!(crate::render::expand_frame_text(&p, &s1, "{revision}"), "P01");
        assert_eq!(crate::reports::changes(&p).rows[0][0], "P01a");
        // the next construction issue, then a modification after it
        assert_eq!(p.release_as(ReleaseKind::Project, &input("C01")).unwrap().0, "C01");
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        p.release_as(ReleaseKind::Modification, &input("C02")).unwrap();
        // Delete Modification Information takes back only C02: P01a was issued before C01
        assert_eq!(p.pending_modifications(), 1);
        assert_eq!(p.delete_modification_info().1, 1);
        let idx: Vec<String> = p.revisions.iter().map(|r| r.index()).collect();
        assert_eq!(idx, ["P01", "P01a", "C01"]);
        // an older file without codes still shows version.revision
        let mut old = p.revisions[0].clone();
        old.code.clear();
        assert_eq!(old.index(), format!("{}.{}", old.version, old.revision));
    }

    #[test]
    fn an_added_or_deleted_device_is_a_device_change() {
        use crate::revision::ChangeCat;
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        // a new device placed on sheet 2: one device row of its own, plus a row per symbol
        let t = p.add_terminal("TB-2.5-GY", 1, "X9", "", "").unwrap();
        let gid = p.device_gates(t)[0].id;
        {
            let g = p.gates.get_mut(&gid).unwrap();
            g.sheet = Some(s2);
            g.x = 300.0;
            g.y = 150.0;
        }
        let all = crate::revision::compare(&p, &p.revisions[0].snapshot);
        assert!(all.iter().any(|c| c.category() == ChangeCat::DeviceProps && c.what.starts_with("device added")), "{:?}", all);
        assert!(all.iter().any(|c| c.category() == ChangeCat::SymbolsPlaced && c.what == "symbol placed"), "{:?}", all);
        // deleting the placed device reports the device, not only its symbols
        let mut p2 = p.clone();
        p2.gates.retain(|_, g| g.device != t);
        p2.devices.remove(&t);
        let base = crate::revision::Snapshot::of(&p);
        let all = crate::revision::compare(&p2, &base);
        assert!(all.iter().any(|c| c.category() == ChangeCat::DeviceProps && c.what.starts_with("device deleted")), "{:?}", all);
        assert!(all.iter().any(|c| c.category() == ChangeCat::SymbolsPlaced && c.what == "symbol removed"), "{:?}", all);
    }

    #[test]
    fn a_wire_number_change_is_marked_on_the_gate_that_owns_its_pin() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        // the demo contactor has gates on both sheets: the device's first placed gate is not
        // the one that owns every pin
        let k1 = p.devices.iter().find(|(_, d)| d.name == "K1").map(|(id, _)| *id).unwrap();
        let first = p.gates.values().find(|g| g.device == k1 && g.sheet.is_some()).unwrap().id;
        // a pin owned only by a gate on another sheet than the first
        let (owner_id, pin) = p
            .device_gates(k1)
            .into_iter()
            .find_map(|g| {
                if g.id == first || g.sheet.is_none() || g.sheet == p.gates[&first].sheet {
                    return None;
                }
                let (_, gd, _) = p.gate_def(g)?;
                let pin = gd.map.iter().map(|&(_, q)| q).find(|&q| {
                    p.device_gates(k1).iter().all(|h| {
                        h.id == g.id
                            || p.gate_def(h).map(|(_, hd, _)| !hd.map.iter().any(|&(_, r)| r == q)).unwrap_or(true)
                    })
                })?;
                Some((g.id, pin))
            })
            .unwrap();
        let gate = &p.gates[&owner_id];
        p.wire_numbers.push(crate::model::WireNo { ends: crate::model::WireNo::key((0, 0), (k1, pin)), number: "W-9".into() });
        let all = crate::revision::compare(&p, &p.revisions[0].snapshot);
        let c = all.iter().find(|c| c.object == "Wire W-9").unwrap();
        assert_eq!(c.sheet, gate.sheet, "{:?}", all);
        assert_eq!(c.at, Some([gate.x, gate.y]));
    }

    #[test]
    fn a_wire_drawn_on_top_of_another_and_a_reordered_attribute_are_changes() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let old = p.revisions[0].snapshot.clone();
        // R5: a second segment on the very same nodes shares the first one's geometry key
        let w = p.wires.values().next().unwrap().clone();
        let id = p.alloc();
        p.wires.insert(id, Wire { id, ..w.clone() });
        let ch = crate::revision::compare(&p, &old);
        assert_eq!(ch.iter().filter(|c| c.what == "connection line added").count(), 1, "{ch:?}");
        p.wires.remove(&id);
        p.wires.remove(&w.id);
        let ch = crate::revision::compare(&p, &old);
        assert_eq!(ch.iter().filter(|c| c.what == "connection line removed").count(), 1, "{ch:?}");
        p.wires.insert(w.id, w);
        assert!(crate::revision::compare(&p, &old).is_empty());
        // R12: the print order of a device's attributes, values unchanged
        let dev = *p.devices.keys().next().unwrap();
        let d = p.devices.get_mut(&dev).unwrap();
        d.attr_order = vec!["B".into(), "A".into()];
        let ch = crate::revision::compare(&p, &old);
        assert!(ch.iter().any(|c| c.what == "attributes changed" && c.category() == crate::revision::ChangeCat::Attributes), "{ch:?}");
    }

    #[test]
    fn modification_release_needs_a_change_and_can_keep_earlier_clouds() {
        use crate::revision::ReleaseKind;
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let gid = p.gates.values().find(|g| g.sheet == Some(s2)).unwrap().id;
        // just released: nothing to release (the menu greys Modification Release out)
        assert!(p.changes_since_release().is_empty());
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        assert!(!p.changes_since_release().is_empty());
        // the app syncs the terminal strips on the next edit: the release already held them,
        // so moving a lamp is not "terminal strip added" too
        let mut synced = p.clone();
        synced.sync_strips();
        let ch = synced.changes_since_release();
        assert!(ch.iter().all(|c| !c.object.starts_with("Strip ")), "{ch:?}");
        let indexes = |p: &Project| p.change_marks.iter().map(|m| m.index.clone()).collect::<BTreeSet<_>>();
        // off (the default): the second round's clouds replace the first's
        let mut q = p.clone();
        q.release(ReleaseKind::Modification, "A", "QA").unwrap();
        assert!(q.changes_since_release().is_empty(), "released: nothing pending again");
        q.gates.get_mut(&gid).unwrap().x += 8.0;
        q.release(ReleaseKind::Modification, "B", "QA").unwrap();
        assert_eq!(indexes(&q), ["1.2".to_string()].into());
        // on: both rounds keep their clouds, each with its own index, never joined into one
        p.settings.rev_keep_clouds = true;
        p.release(ReleaseKind::Modification, "A", "QA").unwrap();
        let first = p.change_marks.clone();
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        p.release(ReleaseKind::Modification, "B", "QA").unwrap();
        assert_eq!(indexes(&p), ["1.1".to_string(), "1.2".to_string()].into());
        assert!(first.iter().all(|m| p.change_marks.contains(m)), "the 1.1 clouds stay as they were");
        // Delete Modification Information takes both rounds' clouds; a project release too
        let mut d = p.clone();
        d.delete_modification_info();
        assert!(d.change_marks.is_empty());
        p.release(ReleaseKind::Project, "Issue 2", "QA").unwrap();
        assert!(p.change_marks.is_empty());
    }

    #[test]
    fn today_is_the_local_date_within_a_day_of_utc() {
        // the local date (time zones run UTC-12 to UTC+14) is the UTC date or a neighbour; a
        // misread clock structure gives nonsense like year 1904 or month 127
        let t = crate::model::today();
        let p: Vec<i64> = t.split('-').map(|x| x.parse().unwrap()).collect();
        assert_eq!((p.len(), t.len()), (3, 10), "{t}");
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        let near: Vec<(i64, i64, i64)> = [-86400, 0, 86400].iter().map(|d| crate::model::civil_ymd(secs + d)).collect();
        assert!(near.contains(&(p[0], p[1], p[2])), "today() = {t}, UTC days around: {near:?}");
    }

    #[test]
    fn release_refuses_instead_of_panicking_when_the_suggested_index_is_taken() {
        use crate::revision::{ReleaseInput, ReleaseKind};
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        p.clear_releases();
        let input = |i: &str| ReleaseInput { index: i.into(), date: String::new(), text: "t".into(), user: "HA".into(), checked: String::new(), approved: String::new() };
        p.release_as(ReleaseKind::Project, &input("B")).unwrap();
        p.release_as(ReleaseKind::Project, &input("A")).unwrap();
        // the natural next code "B" is already used: release() says so instead of panicking
        assert_eq!(p.suggest_index(ReleaseKind::Modification), "");
        assert!(p.release(ReleaseKind::Modification, "x", "y").is_err());
        assert_eq!(p.revisions.len(), 2);
    }

    #[test]
    fn a_moved_text_says_it_moved() {
        use crate::revision::ReleaseKind;
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let tid = p.alloc();
        p.texts.insert(tid, crate::model::FreeText { id: tid, sheet: s2, x: 40.0, y: 30.0, h: 3.0, text: "Note".into(), style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
        p.release(ReleaseKind::Modification, "Note", "QA").unwrap();
        p.texts.get_mut(&tid).unwrap().x += 5.0;
        let all = crate::revision::compare(&p, &p.last_release().unwrap().snapshot);
        assert!(all.iter().any(|c| c.what == "text moved"), "{:?}", all);
        // a moved text does not read as "text 'Note' → 'Note'"
        assert!(!all.iter().any(|c| c.object == "Text" && c.what.contains('→')), "{:?}", all);
    }

    #[test]
    fn a_modification_release_with_only_hidden_changes_archives_them() {
        use crate::revision::{ChangeCat, ReleaseKind};
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let gid = p.gates.values().find(|g| g.sheet == Some(s2)).unwrap().id;
        // hide every kind of change: it is real, but nothing is listed or marked
        p.settings.rev_hidden = ChangeCat::ALL.into_iter().collect();
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        let (idx, n) = p.release(ReleaseKind::Modification, "kept back", "QA").unwrap();
        assert_eq!(n, 0);
        let r = p.last_release().unwrap();
        assert_eq!(r.index(), idx);
        assert!(r.sheets.is_empty(), "{:?}", r.sheets);
        assert!(p.change_marks.is_empty());
        assert_eq!(r.changes.len(), 1, "the change is archived though not listed");
    }

    #[test]
    fn a_signal_named_like_an_object_still_sorts_as_a_device_change() {
        use crate::revision::{Change, ChangeCat};
        let c = Change { sheet: None, sheet_name: String::new(), object: "Text".into(), what: "designation X → Y".into(), at: None };
        assert_eq!(c.category(), ChangeCat::DeviceProps);
        let c = Change { sheet: None, sheet_name: String::new(), object: "Sheet 5".into(), what: "attributes changed".into(), at: None };
        assert_eq!(c.category(), ChangeCat::Attributes);
        // the sheet and wire rows still sort as before
        let c = Change { sheet: None, sheet_name: String::new(), object: "Sheet 5".into(), what: "sheet added".into(), at: None };
        assert_eq!(c.category(), ChangeCat::Sheets);
    }

    #[test]
    fn revision_management_lists_only_the_kinds_of_change_picked() {
        use crate::revision::{ChangeCat, ReleaseKind};
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let gid = p.gates.values().find(|g| g.sheet == Some(s2)).unwrap().id;
        let dev = p.gates[&gid].device;
        // a moved symbol and a changed attribute are two kinds of change
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        p.devices.get_mut(&dev).unwrap().attributes.insert("Note".into(), "x".into());
        let all = crate::revision::compare(&p, &p.revisions[0].snapshot);
        let cats: BTreeSet<ChangeCat> = all.iter().map(|c| c.category()).collect();
        assert!(cats.contains(&ChangeCat::SymbolsMoved) && cats.contains(&ChangeCat::Attributes), "{cats:?}");
        // leave moved symbols out: no marks, not listed, still archived
        p.settings.rev_hidden.insert(ChangeCat::SymbolsMoved);
        let (_, n) = p.release(ReleaseKind::Modification, "Note", "QA").unwrap();
        let r = p.revisions.last().unwrap();
        assert_eq!(r.changes.len(), all.len(), "every change is archived");
        assert_eq!(n, all.iter().filter(|c| c.category() != ChangeCat::SymbolsMoved).count());
        let list = crate::reports::changes(&p);
        assert!(list.rows.iter().all(|row| row[5] != "symbol moved or turned"));
        assert!(list.rows.iter().any(|row| row[5] == "attributes changed"));
        // ticking it again lists it (from the archived changes)
        p.settings.rev_hidden.clear();
        assert!(crate::reports::changes(&p).rows.iter().any(|row| row[5] == "symbol moved or turned"));
    }

    #[test]
    fn a_modification_release_clouds_the_changed_symbol() {
        use crate::revision::ReleaseKind;
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let gid = p.gates.values().find(|g| g.sheet == Some(s2)).unwrap().id;
        p.gates.get_mut(&gid).unwrap().x += 8.0;
        p.release(ReleaseKind::Modification, "Moved", "QA").unwrap();
        let (glo, ghi) = p.gate_box(&p.gates[&gid]).unwrap();
        // one cloud on the sheet goes round the whole moved symbol
        let m = p.change_marks.iter().find(|m| {
            let (lo, hi) = m.cloud_box();
            m.sheet == s2 && lo[0] <= glo[0] && lo[1] <= glo[1] && hi[0] >= ghi[0] && hi[1] >= ghi[1]
        });
        assert!(m.is_some(), "{:?} vs {:?}", p.change_marks, (glo, ghi));
        // clouds on a sheet never overlap: touching ones are joined
        let ms: Vec<_> = p.change_marks.iter().filter(|m| m.sheet == s2).map(|m| m.cloud_box()).collect();
        for i in 0..ms.len() {
            for j in i + 1..ms.len() {
                let ((a, b), (c, d)) = (ms[i], ms[j]);
                assert!(b[0] < c[0] || d[0] < a[0] || b[1] < c[1] || d[1] < a[1], "clouds {i} and {j} overlap");
            }
        }
        // clouds off: the sheet is still documented in the release (title block), nothing drawn
        p.settings.rev_clouds = false;
        struct Count(usize);
        impl crate::render::Pen for Count {
            fn line(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: crate::render::Rgb) {}
            fn rect(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: crate::render::Rgb, _: Option<crate::render::Rgb>) {}
            fn circle(&mut self, _: [f32; 2], _: f32, _: f32, _: crate::render::Rgb, _: Option<crate::render::Rgb>) {}
            fn poly(&mut self, _: &[[f32; 2]], _: bool, _: f32, c: crate::render::Rgb, _: Option<crate::render::Rgb>) {
                if c == crate::render::MARK_INK {
                    self.0 += 1;
                }
            }
            fn text(&mut self, _: [f32; 2], _: f32, _: &str, _: Align, _: bool, _: crate::render::Rgb, _: bool) {}
        }
        let d = compute(&p);
        let mut pen = Count(0);
        crate::render::draw_sheet(&p, &d, s2, &mut pen);
        assert_eq!(pen.0, 0);
        assert!(p.revisions.last().unwrap().applies_to(s2));
        p.settings.rev_clouds = true;
        let mut pen = Count(0);
        crate::render::draw_sheet(&p, &d, s2, &mut pen);
        assert!(pen.0 >= 2, "a cloud and its index triangle");
    }

    #[test]
    fn a_node_on_two_wires_splits_both() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        p.add_wire_path(s2, &[[300.0, 200.0], [340.0, 200.0]]);
        p.add_wire_path(s2, &[[320.0, 180.0], [320.0, 220.0]]);
        let n = p.wires.len();
        let k = p.get_or_create_node(s2, [320.0, 200.0]);
        assert_eq!(p.wires.len(), n + 2);
        assert_eq!(p.wires.values().filter(|w| w.a == k || w.b == k).count(), 4);
    }

    // ── gap-log regression tests (docs/GAP_AND_AUDIT_LOG.md) ──

    #[test]
    fn g76_unconnect_keep_and_delete_signals_preserve_remaining_schematic_connections() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let sheet = p.add_sheet("G76", "Unconnect signals", DocType::Schematic);
        let mut gates = vec![];
        for x in [400.0, 450.0, 500.0] {
            let device = p.create_device("LMP-24V-GN", 1).unwrap();
            let gid = p.device_gates(device)[0].id;
            let gate = p.gates.get_mut(&gid).unwrap();
            gate.sheet = Some(sheet);
            gate.x = x;
            gate.y = 300.0;
            gates.push(gid);
        }
        let pins = pin_points(&p);
        let pos = |gid: Id| pins.iter().find(|pp| pp.gate == gid && pp.node_no == 1).unwrap().pos;
        p.add_wire_path(sheet, &[pos(gates[0]), pos(gates[1])]);
        p.add_wire_path(sheet, &[pos(gates[1]), pos(gates[2])]);
        let first_pin = pins.iter().find(|pp| pp.gate == gates[0] && pp.node_no == 1).unwrap().pin_no;
        let first_device = p.gates[&gates[0]].device;
        p.devices.get_mut(&first_device).unwrap().pin_signals.insert(first_pin, "G76_SIGNAL".into());
        p.touch();

        let signal_at = |_p: &Project, d: &Derived, gid: Id| {
            let index = d.pins.iter().position(|pp| pp.gate == gid && pp.node_no == 1).unwrap();
            d.potentials[d.pot_of_pin[index]].signal.clone()
        };
        let before = compute(&p);
        for gid in &gates {
            assert_eq!(signal_at(&p, &before, *gid), "G76_SIGNAL");
        }

        let mut keep = p.clone();
        assert!(keep.unconnect_with_mode(&[gates[0]], UnconnectMode::KeepSignals) > 0);
        let kept = compute(&keep);
        for gid in &gates {
            assert_eq!(signal_at(&keep, &kept, *gid), "G76_SIGNAL", "Keep must retain every old member's identity");
        }
        assert_eq!(keep.devices[&first_device].pin_signals.get(&first_pin).map(String::as_str), Some("G76_SIGNAL"));
        let encoded = serde_json::to_string(&keep).unwrap();
        let reopened: Project = serde_json::from_str(&encoded).unwrap();
        assert_eq!(reopened.devices[&first_device].pin_signals.get(&first_pin).map(String::as_str), Some("G76_SIGNAL"));

        // the name moves to one remaining pin, it is not copied onto every pin
        let held = |q: &Project| gates[1..].iter().filter(|g| !q.devices[&q.gates[g].device].pin_signals.is_empty()).count();
        assert_eq!(held(&keep), 1, "one remaining pin carries the name, not all");
        // Delete Signals on the now unwired symbol clears the kept name (no wire left)
        assert_eq!(keep.unconnect_with_mode(&[gates[0]], UnconnectMode::DeleteSignals), 1);
        assert!(!keep.devices[&first_device].pin_signals.contains_key(&first_pin));

        let mut delete = p.clone();
        assert!(delete.unconnect_with_mode(&[gates[0]], UnconnectMode::DeleteSignals) > 0);
        assert_eq!(held(&delete), 1);
        assert!(!delete.devices[&first_device].pin_signals.contains_key(&first_pin));
        let deleted = compute(&delete);
        assert_ne!(signal_at(&delete, &deleted, gates[0]), "G76_SIGNAL", "Delete clears the selected pin");
        assert_eq!(signal_at(&delete, &deleted, gates[1]), "G76_SIGNAL", "the remaining B-C connection keeps its signal");
        assert_eq!(signal_at(&delete, &deleted, gates[2]), "G76_SIGNAL");
        let b = deleted.pins.iter().position(|pp| pp.gate == gates[1] && pp.node_no == 1).unwrap();
        let c = deleted.pins.iter().position(|pp| pp.gate == gates[2] && pp.node_no == 1).unwrap();
        assert_eq!(deleted.pot_of_pin[b], deleted.pot_of_pin[c]);

        let mut multi = p.clone();
        assert!(multi.unconnect_with_mode(&gates[..2], UnconnectMode::DeleteSignals) > 0);
        let multiple = compute(&multi);
        assert_ne!(signal_at(&multi, &multiple, gates[0]), "G76_SIGNAL");
        assert_ne!(signal_at(&multi, &multiple, gates[1]), "G76_SIGNAL");
        assert_eq!(signal_at(&multi, &multiple, gates[2]), "G76_SIGNAL", "an untouched member is never cleared");
    }

    #[test]
    fn g24_connection_rows_keep_their_own_sheet_and_material() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        let t = crate::reports::wires(&p, &d);
        let rows: Vec<&Vec<String>> = t.rows.iter().filter(|r| r[1] == "24V").collect();
        let row = |from: &str, to: &str| rows.iter().find(|r| r[2] == from && r[3] == to).unwrap_or_else(|| panic!("no row {from} -> {to}: {rows:?}"));
        // pin to pin across the pages: no row ends at the signal reference
        // the supply lead from the power page is one control wire: blue 0.75 all the way
        assert_eq!(row("-G1:+", "-S1:11")[4..], ["BU", "0.75", "1"]);
        assert_eq!(row("-S1:11", "-Q1:13")[4..], ["BU", "0.75", "2"]);
        assert_eq!(row("-Q1:13", "-K1:21")[4..], ["BU", "0.75", "2"]);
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
        // the plan of +FIELD-X1 names its targets from the strip: +FIELD-M1 is just -M1 there
        assert_eq!((col.internal.clone(), col.external.clone()), (vec!["-M1:U1".to_string()], vec!["-K1:2".to_string()]));
    }

    #[test]
    fn g26_report_sheets_follow_the_data() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        assert!(crate::reports::stale_reports(&p, &d).is_empty(), "demo report sheets start in sync: {:?}", crate::reports::stale_reports(&p, &d));
        let before = p.report_data.get(&ReportKind::Terminals).cloned();
        // grow -X1 to 41 terminals: it needs two pages, and -X2 must keep its own
        for _ in 0..38 {
            p.add_terminal("TB-2.5-GY", 1, "X1", "", "");
        }
        let d = compute(&p);
        // nothing is redone by itself: the lists are only marked out of date
        assert!(crate::reports::stale_reports(&p, &d).contains(&ReportKind::Terminals));
        assert_eq!(p.report_data.get(&ReportKind::Terminals).cloned(), before, "the sheets keep what they showed");
        let done = crate::reports::regenerate_reports(&mut p, &[]);
        assert!(done.contains(&ReportKind::Terminals) && done.last() == Some(&ReportKind::Contents));
        let d = compute(&p);
        assert!(crate::reports::stale_reports(&p, &d).is_empty(), "regenerated lists are up to date: {:?}", crate::reports::stale_reports(&p, &d));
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
    fn a_device_from_the_database_takes_a_designation_unused_in_its_hla() {
        let lib = crate::seed::library();
        let mut p = Project::new("New devices");
        p.add_sheet("1", "Circuit", DocType::Schematic);
        let place = |p: &mut Project, comp: &str, hla: &str, loc: &str| {
            p.import_component(&lib, comp, 1);
            let id = p.create_device(comp, 1).unwrap();
            p.init_new_device(id, hla, loc);
            let d = &p.devices[&id];
            let term = p.device_comp(d).unwrap().kind == CompKind::Terminal;
            if term { format!("{}:{}", p.designation(d), p.pin_name(d, 1)) } else { p.designation(d) }
        };
        // each terminal from the database starts a new strip
        assert_eq!(place(&mut p, "TB-2.5-GY", "A1", ""), "=A1-X1:1");
        assert_eq!(place(&mut p, "TB-2.5-GY", "A1", ""), "=A1-X2:1");
        // unused in the =HLA, whatever the location
        assert_eq!(place(&mut p, "CTR-09-24DC", "A1", "CAB"), "=A1+CAB-K1");
        assert_eq!(place(&mut p, "CTR-09-24DC", "A1", "DESK"), "=A1+DESK-K2");
        assert_eq!(place(&mut p, "TB-2.5-GY", "A1", "DESK"), "=A1+DESK-X3:1");
        // another =HLA counts on its own
        assert_eq!(place(&mut p, "CTR-09-24DC", "B1", ""), "=B1-K1");
        assert_eq!(place(&mut p, "TB-2.5-GY", "B1", ""), "=B1-X1:1");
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
    fn purge_keeps_assemblies_with_placed_parts_and_any_yes_on_dont_purge() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let k1 = p.devices.values().find(|d| d.name == "K1").unwrap().id;
        let head = p.make_assembly(crate::model::AsmHead::New { name: "A1".into(), part_number: String::new(), supplier: String::new(), description: String::new() }, &[k1], true, false).unwrap();
        assert!(p.device_gates(head).is_empty(), "a new assembly head has no symbol of its own");
        assert!(!p.unused_devices().contains(&head), "its part is placed, so the assembly is used");
        let s1 = p.devices.values().find(|d| d.name == "S1").unwrap().id;
        let g = p.device_gates(s1)[0].id;
        p.delete_symbol(g, false);
        for v in ["yes", "True", "Y"] {
            p.devices.get_mut(&s1).unwrap().attributes.insert("Don't purge".into(), v.into());
            assert!(!p.unused_devices().contains(&s1), "{v}");
        }
        p.devices.get_mut(&s1).unwrap().attributes.insert("Don't purge".into(), "no".into());
        assert!(p.unused_devices().contains(&s1));
    }

    #[test]
    fn deleting_a_device_leaves_no_references_to_it() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let k1 = p.devices.values().find(|d| d.name == "K1").unwrap().id;
        let s1 = p.devices.values().find(|d| d.name == "S1").unwrap().id;
        let head = p.make_assembly(crate::model::AsmHead::Device(k1), &[s1], true, false).unwrap();
        assert_eq!(p.devices[&s1].parent, Some(head));
        let other = p.devices.keys().copied().find(|&d| d != k1 && d != s1).unwrap();
        p.devices.get_mut(&other).unwrap().sig_link = Some(k1);
        p.wire_numbers.push(crate::model::WireNo { ends: [(k1, 1), (s1, 1)], number: "W1".into() });
        p.wire_orders.push(crate::model::WireOrder { pins: vec![(s1, 2), (k1, 2)] });
        p.delete_device(k1);
        assert_eq!(p.devices[&s1].parent, None);
        assert!(!p.devices[&s1].no_bom, "no longer supplied with an assembly");
        assert_eq!(p.devices[&other].sig_link, None);
        assert!(p.wire_numbers.iter().all(|w| w.ends.iter().all(|e| e.0 != k1)));
        assert!(p.wire_orders.iter().all(|o| o.pins.iter().all(|e| e.0 != k1)));
    }

    #[test]
    fn switching_off_an_option_keeps_a_line_running_through_its_pin() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let mut ts = vec![];
        for (k, x) in [300.0f32, 340.0, 380.0].into_iter().enumerate() {
            let t = p.add_terminal("TB-2.5-GY", 1, "X9", "", "").unwrap();
            let gid = p.device_gates(t)[0].id;
            let g = p.gates.get_mut(&gid).unwrap();
            g.sheet = Some(s2);
            g.x = x;
            g.y = 250.0;
            let _ = k;
            ts.push(t);
        }
        let pins = pin_points(&p);
        let top = |dev: Id| pins.iter().filter(|pp| pp.device == dev).map(|pp| pp.pos).fold([0.0f32, f32::MAX], |a, b| if b[1] < a[1] { b } else { a });
        let (a, b, c) = (top(ts[0]), top(ts[1]), top(ts[2]));
        p.add_wire_path(s2, &[a, b]);
        p.add_wire_path(s2, &[b, c]);
        let pin_of = |_: &Project, d: &Derived, dev: Id, at: [f32; 2]| d.pins.iter().position(|pp| pp.device == dev && pin_key(pp.sheet, pp.pos) == pin_key(s2, at)).unwrap();
        let d = compute(&p);
        assert_eq!(d.pot_of_pin[pin_of(&p, &d, ts[0], a)], d.pot_of_pin[pin_of(&p, &d, ts[2], c)]);
        p.options.push(crate::model::ProjectOption { name: "Opt".into(), active: true, ..Default::default() });
        p.devices.get_mut(&ts[1]).unwrap().option = "Opt".into();
        let wires = p.wires.len();
        p.set_option_active("Opt", false);
        assert!(!p.devices.contains_key(&ts[1]));
        assert_eq!(p.wires.len(), wires, "the line through the option's pin stays");
        let d = compute(&p);
        assert_eq!(d.pot_of_pin[pin_of(&p, &d, ts[0], a)], d.pot_of_pin[pin_of(&p, &d, ts[2], c)]);
        // a sheet deleted while the option is off: its symbols come back unplaced
        p.options[0].parked.gates.iter_mut().for_each(|g| g.sheet = Some(999_999));
        p.set_option_active("Opt", true);
        assert!(p.device_gates(ts[1]).iter().all(|g| g.sheet.is_none()));
    }

    #[test]
    fn net_loop_check_finds_a_loop_in_a_net_of_several_pieces() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        p.settings.allow_net_loops = false;
        let s2 = p.sheets[sh(&p, "2")].id;
        let node = |p: &mut Project, x: f32, y: f32| {
            let id = p.alloc();
            p.nodes.insert(id, crate::model::Node { id, sheet: s2, x, y });
            id
        };
        let sq = [node(&mut p, 300.0, 250.0), node(&mut p, 320.0, 250.0), node(&mut p, 320.0, 270.0), node(&mut p, 300.0, 270.0)];
        // a second node on the loop's corner (a separate piece of the same net) and a tail
        let (twin, tail) = (node(&mut p, 300.0, 250.0), node(&mut p, 300.0, 230.0));
        let wire = |p: &mut Project, a: Id, b: Id| {
            let id = p.alloc();
            let w = crate::model::Wire { id, sheet: s2, a, b, ..p.wires.values().next().unwrap().clone() };
            p.wires.insert(id, w);
        };
        for i in 0..4 {
            wire(&mut p, sq[i], sq[(i + 1) % 4]);
        }
        wire(&mut p, twin, tail);
        let d = compute(&p);
        assert!(d.checks.iter().any(|c| c.text.contains("contains a loop")));
    }

    #[test]
    fn a_designation_seen_from_its_strip_drops_hla_and_location_after_a_space() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let (h, l) = (&p.settings.sep_hla, &p.settings.sep_loc);
        let label = format!("{h}DOL {l}CAB -W1");
        assert_eq!(crate::listpages::relative_to(&p, &label, "DOL", "CAB"), "-W1");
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
    fn a_placement_can_turn_a_symbol_text_for_itself() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let dev = p.devices.values().find(|d| d.name == "S1").unwrap().id;
        let gid = p.gates.values().find(|g| g.device == dev).unwrap().id;
        let tag = |p: &Project| {
            let d = compute(p);
            crate::render::gate_texts(p, &d, &p.gates[&gid]).into_iter().find(|t| t.ttype == TextType::DeviceTag).unwrap()
        };
        let before = tag(&p);
        p.gates.get_mut(&gid).unwrap().text_turns.insert(before.slot, Align::Center);
        let turned = tag(&p);
        assert_eq!(turned.vertical, !before.vertical);
        assert_eq!(turned.align, Align::Center);
        assert_eq!(turned.pos, before.pos);
        // and it is saved with the project
        let json = serde_json::to_string(&p.gates[&gid]).unwrap();
        let back: GateInst = serde_json::from_str(&json).unwrap();
        assert_eq!(back.text_turns.get(&before.slot), Some(&Align::Center));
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
    fn g3_interior_pin_only_allows_segments_attached_to_that_pin() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        // The Stop button's body blocks a wire through its middle.
        let hit = p.symbol_in_way(s2, [40.0, 66.0], [80.0, 66.0]);
        assert!(hit.is_some_and(|h| h[0] > 50.0 && h[0] < 60.0 && h[1] == 66.0), "{hit:?}");

        // Move one mapped pin of that symbol inside its box (as in imported terminal blocks).
        let gate = p
            .gates
            .values()
            .find(|g| g.sheet == Some(s2) && p.gate_box(g).is_some_and(|(lo, hi)| lo[0] < 60.0 && hi[0] > 60.0 && lo[1] < 66.0 && hi[1] > 66.0))
            .unwrap()
            .clone();
        let (_, gd, sym) = p.gate_def(&gate).unwrap();
        let node_no = gd.map[0].0;
        let name = sym.name.clone();
        let (lo, hi) = sym.bbox();
        let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let sym = std::sync::Arc::make_mut(&mut p.library).symbols.iter_mut().find(|s| s.name == name).unwrap();
        let node = sym.nodes.iter_mut().find(|n| n.no == node_no).unwrap();
        (node.x, node.y) = (centre[0], centre[1]);
        sym.bounds = Some((lo, hi));
        let pin = crate::geom::xform(centre, gate.rot, [gate.x, gate.y]);
        let outside = [pin[0] - 20.0, pin[1]];

        // A connection can leave or arrive at that precise internal pin.
        assert_eq!(p.symbol_in_way(s2, pin, outside), None);
        // An arbitrary second endpoint inside the body must not inherit the pin exception.
        let (_, hi) = p.gate_box(&gate).unwrap();
        let inside = [(pin[0] + hi[0]) / 2.0, pin[1]];
        assert!(p.symbol_in_way(s2, pin, inside).is_some(), "a pin endpoint must not exempt an interior segment");
        // Nor may an unrelated crossing pass through the symbol.
        let unrelated = p.symbol_in_way(s2, [40.0, pin[1]], [80.0, pin[1]]);
        assert!(unrelated.is_some(), "unrelated crossing unexpectedly passed: {unrelated:?}");
    }

    #[test]
    fn node_lookup_uses_the_same_quantized_key_as_connectivity() {
        let mut p = Project::new("Node lookup");
        let sheet = p.add_sheet("1", "Circuit", DocType::Schematic);
        p.add_wire_path(sheet, &[[1.024, 1.0], [2.0, 1.0]]);
        let node = p.nodes.values().find(|n| (n.x - 1.024).abs() < 1e-5).unwrap().id;
        assert_eq!(p.node_at(sheet, [1.023, 1.0]), Some(node), "same connectivity bucket");
        assert_eq!(p.node_at(sheet, [1.026, 1.0]), None, "nearby but different connectivity bucket");
    }

    #[test]
    fn embedded_image_dimensions_are_checked_before_allocation() {
        assert!(EmbeddedImage::from_rgba(u32::MAX, u32::MAX, &[]).is_none());
        let malformed = EmbeddedImage::malformed(u32::MAX, u32::MAX);
        assert!(malformed.to_rgba().is_none());
        let pixel = EmbeddedImage::from_rgba(1, 1, &[1, 2, 3, 4]).unwrap();
        assert_eq!(pixel.to_rgba().unwrap(), [1, 2, 3, 4]);
    }

    #[test]
    fn a_symbol_with_its_connection_points_inside_the_box_does_not_block_wires() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        // the -S1 Stop button is a body the wire may not cross ...
        assert!(p.symbol_in_way(s2, [40.0, 66.0], [80.0, 66.0]).is_some());
        // ... until its connection points sit inside its drawn box, as on terminal blocks and
        // connectors brought in from other programs
        let g = p.gates.values().find(|g| g.sheet == Some(s2) && p.gate_box(g).is_some_and(|(lo, hi)| lo[0] < 60.0 && hi[0] > 60.0 && lo[1] < 66.0 && hi[1] > 66.0)).unwrap().clone();
        let name = p.gate_def(&g).unwrap().2.name.clone();
        let sym = std::sync::Arc::make_mut(&mut p.library).symbols.iter_mut().find(|s| s.name == name).unwrap();
        let (lo, hi) = sym.bbox();
        sym.nodes[0].x = (lo[0] + hi[0]) / 2.0;
        sym.nodes[0].y = (lo[1] + hi[1]) / 2.0;
        sym.bounds = Some((lo, hi));
        // a wire that leaves from that inner point passes ...
        let g2 = p.gates.get(&g.id).unwrap().clone();
        let (_, gd, sym) = p.gate_def(&g2).unwrap();
        let sn = gd.map.iter().filter_map(|(n, _)| sym.node(*n)).next().unwrap();
        let pin = crate::geom::xform([sn.x, sn.y], g2.rot, [g2.x, g2.y]);
        assert_eq!(p.symbol_in_way(s2, pin, [pin[0] + 20.0, pin[1]]), None);
        assert_eq!(p.symbol_in_way(s2, [pin[0] - 20.0, pin[1]], pin), None);
        // ... a wire crossing the body elsewhere is still refused
        assert!(p.symbol_in_way(s2, [pin[0] - 20.0, pin[1] + 0.5], [pin[0] + 20.0, pin[1] + 0.5]).is_some());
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

    #[test]
    fn renumbering_continues_the_serial_on_report_sheets() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let id = |p: &Project, n: &str| p.sheets.iter().find(|s| s.name == n).unwrap().id;
        let (s1, s2) = (id(&p, "1"), id(&p, "2"));
        p.renumber_sheets(&[s1, s2], 1).unwrap();
        let names: Vec<String> = p.sheets.iter().map(|s| s.name.clone()).collect();
        assert_eq!(names, ["0", "TOC.1", "1", "2", "3", "4", "5"], "BOM and terminal plan continue after 2");
        assert!(p.settings.serial_reports.contains(&ReportKind::Bom) && !p.settings.serial_reports.contains(&ReportKind::Contents));
        // regenerating keeps the serial, and the lists are up to date
        crate::reports::regenerate_reports(&mut p, &[]);
        let names: Vec<String> = p.sheets.iter().map(|s| s.name.clone()).collect();
        assert_eq!(names, ["0", "TOC.1", "1", "2", "3", "4", "5"]);
        let d = compute(&p);
        assert!(crate::reports::stale_reports(&p, &d).is_empty(), "{:?}", crate::reports::stale_reports(&p, &d));
        // renumbering everything from 1 numbers the contents too
        let all: Vec<Id> = p.sheets.iter().map(|s| s.id).collect();
        p.renumber_sheets(&all, 1).unwrap();
        let names: Vec<String> = p.sheets.iter().map(|s| s.name.clone()).collect();
        assert_eq!(names, ["1", "2", "3", "4", "5", "6", "7"]);
        crate::reports::regenerate_reports(&mut p, &[]);
        assert_eq!(p.sheets.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), names);
    }

    #[test]
    fn g56_move_whole_sheet_selection_preserves_connectivity_and_reroutes() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s2 = p.sheets[sh(&p, "2")].id;
        let d_before = compute(&p);
        let rows_before = crate::reports::wires(&p, &d_before).rows;

        // 1. Move every object on sheet 2 together by (+12, +8) mm
        let gates: Vec<Id> = p.gates.values().filter(|g| g.sheet == Some(s2)).map(|g| g.id).collect();
        let wires: Vec<Id> = p.wires.values().filter(|w| w.sheet == s2).map(|w| w.id).collect();
        let texts: Vec<Id> = p.texts.values().filter(|t| t.sheet == s2).map(|t| t.id).collect();
        let fields: Vec<Id> = p.fields.values().filter(|f| f.sheet == s2).map(|f| f.id).collect();
        let s1_id = p.devices.values().find(|d| d.name == "S1").unwrap().id;
        let s1_gate = p.gates.values().find(|g| g.device == s1_id).unwrap().id;
        let (x0, y0) = (p.gates[&s1_gate].x, p.gates[&s1_gate].y);
        assert!(p.move_selection(s2, &gates, &wires, &texts, &fields, [12.0, 8.0], p.settings.grid_mm));
        assert_eq!((p.gates[&s1_gate].x, p.gates[&s1_gate].y), (x0 + 12.0, y0 + 8.0));
        let d_after = compute(&p);
        assert_eq!(crate::reports::wires(&p, &d_after).rows, rows_before);

        // 2. Partial selection move (-S1 and -S2 together) keeps wires to unselected objects connected:
        // every potential groups the exact same set of device:pin endpoints before and after.
        let pot_pin_sets = |proj: &Project, der: &Derived| -> BTreeSet<BTreeSet<String>> {
            let mut by_pot: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
            for (i, pp) in der.pins.iter().enumerate() {
                if der.pin_connected[i] {
                    let dv = &proj.devices[&pp.device];
                    by_pot.entry(der.pot_of_pin[i]).or_default().insert(format!("{}:{}", proj.designation(dv), proj.pin_name(dv, pp.pin_no)));
                }
            }
            by_pot.into_values().filter(|s| s.len() >= 2).collect()
        };
        let s2_dev = p.devices.values().find(|d| d.name == "S2").unwrap().id;
        let s2_gate = p.gates.values().find(|g| g.device == s2_dev).unwrap().id;
        assert!(p.move_selection(s2, &[s1_gate, s2_gate], &[], &[], &[], [8.0, 0.0], p.settings.grid_mm));
        let d_sub = compute(&p);
        assert_eq!(pot_pin_sets(&p, &d_sub), pot_pin_sets(&p, &d_before));
    }

    #[test]
    fn b2_b3_field_inherits_empty_hla_and_master_sheet_governs_device() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s1 = p.sheets[sh(&p, "1")].id;
        let s2 = p.sheets[sh(&p, "2")].id;

        // B2: +DESK on sheet 2 has empty hla -> inherits sheet 2's =A1 while keeping +DESK
        p.set_sheet_area(s2, "A1", "CAB");
        let p2 = p.devices.values().find(|d| d.name == "P2").unwrap();
        assert_eq!((p2.hla.as_str(), p2.loc.as_str()), ("A1", "DESK"));

        // B3: -K1 has its master coil on sheet 2 and contacts on sheet 1; changing sheet 1's
        // =/+ must NOT steal -K1 away from sheet 2.
        p.set_sheet_area(s1, "PWR", "MAIN");
        let k1 = p.devices.values().find(|d| d.name == "K1").unwrap();
        assert_eq!((k1.hla.as_str(), k1.loc.as_str()), ("A1", "CAB"));
    }

    #[test]
    fn g31_g48_pin_impact_warns_when_reversed_pin_map_moves_signal() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let s1_id = p.devices.values().find(|d| d.name == "S1").unwrap().id;
        let old_comp = p.device_comp(&p.devices[&s1_id]).unwrap().clone();

        // Compatible swap with identical pin map -> zero pin impacts
        assert!(preview_component_change(&p, &lib, s1_id, &old_comp).is_empty());

        // Reversed node->pin map on the NC push-button moves 24V from pin 11 to pin 12
        let mut rev_comp = old_comp.clone();
        rev_comp.version += 1;
        rev_comp.gates[0].map = vec![(1, 2), (2, 1)];
        let impacts = preview_component_change(&p, &lib, s1_id, &rev_comp);
        assert!(!impacts.is_empty(), "reversed pin map must produce pin impacts");
        assert!(impacts.iter().any(|i| i.pin_name == "11" && i.detail.contains("24V")));
        assert!(impacts.iter().any(|i| i.pin_name == "12" && i.detail.contains("24V")));

        // Library update preview detects the same impact across the project
        let mut lib2 = lib.clone();
        lib2.components.push(rev_comp);
        let lib_impacts = preview_library_update(&p, &lib2);
        assert!(lib_impacts.iter().any(|i| i.device == s1_id && i.detail.contains("24V")));
    }

    #[test]
    fn a_release_sees_graphics_cables_symbol_texts_and_wire_numbers() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let old = p.revisions[0].snapshot.clone();
        assert!(crate::revision::compare(&p, &old).is_empty());
        let s2 = p.sheets[sh(&p, "2")].id;
        let sid = p.alloc();
        p.shapes.insert(sid, SheetShape { id: sid, sheet: s2, kind: ShapeKind::Line, pts: vec![[10.0, 10.0], [20.0, 10.0]], style: Default::default(), layer: Default::default() });
        let gid = p.gates.values().find(|g| g.sheet == Some(s2)).unwrap().id;
        p.gates.get_mut(&gid).unwrap().scale = 1.5;
        let c = p.cables.keys().next().copied();
        if let Some(c) = c {
            p.cables.get_mut(&c).unwrap().length_m += 1.0;
        }
        let ch = crate::revision::compare(&p, &old);
        assert!(ch.iter().any(|c| c.what == "graphic added" && c.sheet == Some(s2)), "{ch:?}");
        assert!(ch.iter().any(|c| c.what.contains("appearance") && c.sheet == Some(s2)), "{ch:?}");
        assert_eq!(ch.iter().any(|c| c.what == "cable changed"), c.is_some());
        // an archive without these objects does not call them all new
        let mut legacy = old.clone();
        legacy.full = false;
        legacy.shapes.clear();
        legacy.cables.clear();
        assert!(!crate::revision::compare(&p, &legacy).iter().any(|c| c.object.starts_with("Cable") || c.object == "Graphic"));
        // wire numbers alone are documented on the sheet the wire is drawn on
        number_wires(&mut p);
        let ch = crate::revision::compare(&p, &old);
        assert!(ch.iter().filter(|c| c.object.starts_with("Wire")).all(|c| c.sheet.is_some()), "{ch:?}");
    }

    #[test]
    fn a_cable_type_with_a_name_before_its_cores_gets_its_cores() {
        let v = crate::wiring::cable_cores("NYM-J 3G1.5");
        assert_eq!(v.len(), 3);
        assert_eq!(v[2].color, "GNYE");
        assert_eq!(v[0].section, "1.5");
        assert_eq!(crate::wiring::cable_cores("4x2.5").len(), 4);
    }

    #[test]
    fn a_strip_part_is_on_every_bill_of_material() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        p.sync_strips();
        let sid = *p.strips.keys().next().unwrap();
        p.strips.get_mut(&sid).unwrap().part_number = "RAIL-35".into();
        assert!(crate::reports::bom(&p).rows.iter().any(|r| r[2] == "RAIL-35"));
        assert!(crate::listpages::bom_template_rows(&p).iter().any(|r| r.len() > 2 && r[2] == "RAIL-35"));
    }

    #[test]
    fn a_number_attribute_refuses_nan_and_infinity() {
        let a = AttrDef::new("Current", AttrKind::Number, "A", &[], "");
        assert!(a.check("2,5").is_ok());
        for v in ["NaN", "inf", "-infinity"] {
            assert!(a.check(v).is_err(), "{v}");
        }
    }

    #[test]
    fn unnamed_signal_references_do_not_point_at_each_other() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let refs: Vec<Id> = p.devices.values().filter(|d| p.device_comp(d).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false)).map(|d| d.id).collect();
        assert!(refs.len() >= 2);
        for r in &refs {
            let d = p.devices.get_mut(r).unwrap();
            d.name.clear();
            d.sig_link = None;
        }
        for g in p.gates.values().filter(|g| refs.contains(&g.device) && g.sheet.is_some()) {
            assert_eq!(signal_ref_targets(&p, g), "", "{g:?}");
        }
    }

    /// Four sheets: TO on the first, FROM on the second, TO on the third, FROM on the fourth,
    /// all of signal SIGX. Returns the project and the four gates in that order.
    fn four_sigx_refs() -> (Project, [GateInst; 4]) {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let mut gs = vec![];
        for (i, comp) in ["SIG-OUT", "SIG-IN", "SIG-OUT", "SIG-IN"].iter().enumerate() {
            let sh = p.add_sheet(&format!("9{}", i + 1), "refs", DocType::Schematic);
            assert!(p.import_component(&lib, comp, 1));
            let dev = p.create_device(comp, 1).unwrap();
            let d = p.devices.get_mut(&dev).unwrap();
            d.name = "SIGX".into();
            d.sig_auto = false;
            let gid = p.device_gates(dev)[0].id;
            let g = p.gates.get_mut(&gid).unwrap();
            g.sheet = Some(sh);
            g.x = 100.0 + 40.0 * i as f32;
            g.y = 60.0;
            gs.push(g.clone());
        }
        p.touch();
        (p, [gs[0].clone(), gs[1].clone(), gs[2].clone(), gs[3].clone()])
    }

    #[test]
    fn signal_reference_type_point_to_point_names_one_partner_in_page_order() {
        let (mut p, [to1, from1, to2, from2]) = four_sigx_refs();
        let r = |p: &Project, g: &GateInst| sig_ref_text(p, g, None);
        // auto star: an outgoing reference lists every incoming one
        assert_eq!(signal_ref_targets(&p, &to1), format!("{} {}", r(&p, &from1), r(&p, &from2)));
        p.settings.sig_ref_type = SigRefType::AutoPointToPoint;
        assert_eq!(signal_ref_targets(&p, &to1), r(&p, &from1));
        assert_eq!(signal_ref_targets(&p, &to2), r(&p, &from2));
        assert_eq!(signal_ref_targets(&p, &from1), r(&p, &to1));
        assert_eq!(signal_ref_targets(&p, &from2), r(&p, &to2));
        // a pair linked with Connect to stays together
        p.devices.get_mut(&from2.device).unwrap().sig_link = Some(to1.device);
        assert_eq!(signal_ref_targets(&p, &from2), r(&p, &to1));
    }

    #[test]
    fn signal_reference_format_fills_placeholders_between_prefix_and_suffix() {
        let (mut p, [to1, from1, _, _]) = four_sigx_refs();
        let standard = signal_ref_targets(&p, &from1);
        assert!(standard.starts_with("/91."), "{standard}");
        p.settings.sig_ref_format = "{page}-{col}".into();
        p.settings.sig_ref_prefix = "(".into();
        p.settings.sig_ref_suffix = ")".into();
        p.settings.sig_ref_type = SigRefType::AutoPointToPoint;
        let col = p.sheet_grid(to1.sheet.unwrap()).column_of(to1.x);
        assert_eq!(signal_ref_targets(&p, &from1), format!("(91-{col})"));
        // on the same sheet the page is left out, unless Shorten is off
        assert_eq!(sig_ref_text(&p, &to1, to1.sheet), format!("(-{col})"));
        p.settings.sig_ref_shorten = false;
        assert_eq!(sig_ref_text(&p, &to1, to1.sheet), format!("(91-{col})"));
        // a project without these settings saves none of them
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert!(!json.contains("sig_ref"), "{json}");
    }

    #[test]
    fn connect_to_lists_referred_references_only_when_asked() {
        let (p, [to1, _, _, _]) = four_sigx_refs();
        // both incoming references already have a partner by name
        let sigx = |v: Vec<(Id, String)>| v.into_iter().filter(|c| c.1.starts_with("SIGX")).collect::<Vec<_>>();
        assert!(sigx(sig_connect_candidates(&p, to1.device, true)).is_empty());
        let all = sigx(sig_connect_candidates(&p, to1.device, false));
        assert_eq!(all.len(), 2, "{all:?}");
        assert!(all.iter().all(|c| c.1.ends_with("(connected)")), "{all:?}");
    }

    #[test]
    fn signal_references_of_one_direction_only_are_reported() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let tos: Vec<Id> = p.devices.values().filter(|d| sig_dir(&p, d) == Some(SigDir::To)).map(|d| d.id).collect();
        let froms: Vec<Id> = p.devices.values().filter(|d| sig_dir(&p, d) == Some(SigDir::From)).map(|d| d.id).collect();
        assert!(!tos.is_empty() && !froms.is_empty());
        // every incoming reference renamed away: the outgoing ones are left without partner
        let name = p.devices[&tos[0]].name.clone();
        for f in &froms {
            let d = p.devices.get_mut(f).unwrap();
            if d.name == name {
                d.name = "ELSEWHERE_X".into();
                d.sig_link = None;
                d.sig_auto = false;
            }
        }
        let texts: Vec<String> = compute(&p).checks.into_iter().map(|c| c.text).collect();
        assert!(texts.iter().any(|t| t.starts_with(&format!("Signal reference {name}")) && (t.contains("no counterpart") || t.contains("no incoming"))), "{texts:?}");
    }

    #[test]
    fn renaming_a_terminal_numbers_every_pin_even_those_without_a_name_yet() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let t = p.strip_terminals_by_designation("-X1")[0];
        // a two-pin terminal (e.g. a double-level one)
        let (cn, cv) = (p.devices[&t].component.clone(), p.devices[&t].comp_version);
        let c = std::sync::Arc::make_mut(&mut p.library).components.iter_mut().find(|c| c.name == cn && c.version == cv).unwrap();
        let mut second = c.pins[0].clone();
        second.no = c.pins.iter().map(|q| q.no).max().unwrap() + 1;
        c.pins.push(second);
        let pins: Vec<u32> = p.device_comp(&p.devices[&t]).unwrap().pins.iter().map(|q| q.no).collect();
        assert!(pins.len() >= 2);
        let d = p.devices.get_mut(&t).unwrap();
        d.pin_names.clear();
        d.pin_names.insert(pins[0], "1".into());
        assert!(p.set_terminal_number(t, "7").is_ok());
        let d = &p.devices[&t];
        for n in &pins {
            assert_eq!(p.pin_name(d, *n), "7");
        }
    }

    #[test]
    fn g33_g43_terminal_strip_reorder_rename_renumber_and_plan_config() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let x1_terms = p.strip_terminals_by_designation("-X1");
        assert_eq!(x1_terms.len(), 3);

        // Reorder 3rd terminal to index 1 without renaming
        let t3 = x1_terms[2];
        assert!(p.reorder_terminal_in_strip(t3, 1));
        let d = compute(&p);
        let pages = crate::listpages::terminal_pages(&p, &d);
        let nums: Vec<&str> = pages.iter().find(|pg| pg.strip == "-X1").unwrap().cols.iter().map(|c| c.number.as_str()).collect();
        assert_eq!(nums, ["1", "3", "2"]);

        // Rename terminal "3" -> "19" in the plan and verify schematic gate text updates
        assert!(p.set_terminal_number(t3, "19").is_ok());
        let d = compute(&p);
        let g3 = p.device_gates(t3)[0];
        let texts = crate::render::gate_texts(&p, &d, g3);
        assert!(texts.iter().any(|gt| gt.ttype == TextType::PinName && gt.text == "19"));

        // Renumber strip starting at 10 in its current order -> 10, 11, 12
        assert_eq!(p.renumber_terminal_strip("-X1", 10), 3);
        let d = compute(&p);
        let pages = crate::listpages::terminal_pages(&p, &d);
        let nums: Vec<&str> = pages.iter().find(|pg| pg.strip == "-X1").unwrap().cols.iter().map(|c| c.number.as_str()).collect();
        assert_eq!(nums, ["10", "11", "12"]);

        // G43: filter terminal plan to -X2 only, custom prefix + start = 101, and jumper detection
        p.settings.terminal_plan_strips = vec!["-X2".into()];
        p.settings.terminal_plan_prefix = String::new();
        p.settings.terminal_plan_start = 101;
        let d = compute(&p);
        crate::reports::update_report_sheets(&mut p, &d, ReportKind::Terminals);
        let tp_sheets: Vec<&Sheet> = p.sheets.iter().filter(|s| s.report == Some(ReportKind::Terminals)).collect();
        assert_eq!(tp_sheets.len(), 1);
        assert_eq!((tp_sheets[0].name.as_str(), tp_sheets[0].title.as_str()), ("101", "-X2"));
    }

    #[test]
    fn g5_g20_g23_wire_marker_settings_and_net_loop_check() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        // Default: use_default_wire is false ("connect only graphically") -> no H07V-K marker in PDF
        let pdf_off = String::from_utf8_lossy(&crate::render::export_pdf(&p, &d)).to_string();
        assert!(!pdf_off.contains("H07V-K"));

        // Turn on use_default_wire -> mid-wire H07V-K marker appears on drawn wires
        p.settings.use_default_wire = true;
        let pdf_on = String::from_utf8_lossy(&crate::render::export_pdf(&p, &d)).to_string();
        assert!(pdf_on.contains("H07V-K"));

        // G20: net loop ERC warning when a wire net contains a cycle and allow_net_loops is false
        let s1 = p.sheets[sh(&p, "1")].id;
        p.add_wire_path(s1, &[[300.0, 40.0], [320.0, 40.0], [320.0, 60.0], [300.0, 60.0], [300.0, 40.0]]);
        p.settings.allow_net_loops = false;
        let d_loop = compute(&p);
        assert!(d_loop.checks.iter().any(|c| c.text.contains("contains a loop")));
        p.settings.allow_net_loops = true;
        let d_allowed = compute(&p);
        assert!(!d_allowed.checks.iter().any(|c| c.text.contains("contains a loop")));
    }

    #[test]
    fn g14_per_sheet_format_and_characteristic_apply_to_frame_and_pdf() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s_a4 = p.add_sheet("99", "Compact Diagram", DocType::Schematic);
        if let Some(sh_mut) = p.sheets.iter_mut().find(|s| s.id == s_a4) {
            sh_mut.paper = Some(Paper::A4);
            sh_mut.characteristic = "Circuit diagram".into();
        }
        assert_eq!(p.sheet_frame(s_a4).size(), [297.0, 210.0]);
        let expanded = crate::render::expand_frame_text(&p, p.sheet(s_a4).unwrap(), "{format} | {characteristic}");
        assert_eq!(expanded, "DINA4 | Circuit diagram");
        let d = compute(&p);
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf_sheets(&p, &d, &[s_a4])).to_string();
        // A4 landscape MediaBox is 841.89 x 595.28 pt
        assert!(pdf.contains("/MediaBox [0 0 841.89 595.28]"));
    }

    #[test]
    fn g40_g10_custom_symbol_authoring_and_component_picture_roundtrip() {
        let lib = crate::seed::library();
        let mut p = Project::new("Authoring");
        let s1 = p.add_sheet("1", "Valve", DocType::Schematic);
        let mut my_lib = lib.clone();
        let sym = SymbolDef {
            name: "VALVE_COIL".into(),
            version: 1,
            class: "Actuators".into(),
            description: "Valve solenoid coil".into(),
            kind: SymKind::Normal,
            bounds: Some(([-6.0, -8.0], [6.0, 8.0])),
            nodes: vec![
                SymNode { no: 1, x: 0.0, y: -8.0, dir: PinDir::Up },
                SymNode { no: 2, x: 0.0, y: 8.0, dir: PinDir::Down },
            ],
            graphics: vec![Graphic::Rect { a: [-4.0, -4.0], b: [4.0, 4.0], fill: false }],
            texts: vec![TextSlot { x: 6.0, y: 0.0, h: 2.5, ttype: TextType::DeviceTag, text: String::new(), align: Align::Left, node: None, vertical: false }],
        };
        my_lib.save_symbol(sym.clone());
        assert_eq!(sym.bbox(), ([-6.0, -8.0], [6.0, 8.0]));

        let pic = EmbeddedImage::from_rgba(2, 2, &[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255]).unwrap();
        let comp = ComponentDef {
            name: "VLV-24DC".into(),
            version: 1,
            status: VersionStatus::Current,
            kind: CompKind::Device,
            part_number: "VLV-001".into(),
            supplier: "Hydra".into(),
            description: "Solenoid valve 24V DC".into(),
            class_path: vec!["Actuators".into(), "Valves".into()],
            letter_code: "Y".into(),
            price: 42.0,
            attributes: Default::default(),
            pins: vec![PinDef { no: 1, name: "A1".into() }, PinDef { no: 2, name: "A2".into() }],
            gates: vec![GateDef { no: 1, symbol: "VALVE_COIL".into(), map: vec![(1, 1), (2, 2)], slaves: vec![], text_pins: Default::default(), ref_slots: Default::default(), editor_pos: None, is_master_role: false }],
            image_path: "vlv.png".into(),
            picture: Some(pic.clone()),
            parts: vec![],
            descriptions: Default::default(),
        };
        my_lib.components.push(comp);
        p.import_component(&my_lib, "VLV-24DC", 1);
        let dev = p.create_device("VLV-24DC", 1).unwrap();
        let gid = p.device_gates(dev)[0].id;
        if let Some(g) = p.gates.get_mut(&gid) {
            (g.sheet, g.x, g.y) = (Some(s1), 80.0, 80.0);
        }

        let json = serde_json::to_string(&p).unwrap();
        let reloaded: Project = serde_json::from_str(&json).unwrap();
        let rc = reloaded.device_comp(&reloaded.devices[&dev]).unwrap();
        assert_eq!(rc.picture.as_ref().unwrap().to_rgba().unwrap().len(), 16);
        assert_eq!(reloaded.library.symbol("VALVE_COIL").unwrap().nodes[0].dir, PinDir::Up);
    }

    #[test]
    fn wire_numbering_schemes_name_every_conductor_uniquely() {
        let lib = crate::seed::library();
        let base = crate::seed::starters_project(&lib);
        for scheme in WireNumbering::ALL {
            let mut p = base.clone();
            p.settings.numbering = scheme;
            clear_wire_numbers(&mut p);
            number_wires(&mut p);
            let d = compute(&p);
            // one number per physical wire, unique in the whole project, named signals too
            let mut seen = BTreeSet::new();
            for c in &d.conductors {
                let n = c.number.clone();
                assert!(!n.is_empty(), "{scheme:?}: conductor {:?} numbered", c.key);
                assert!(seen.insert(n.clone()), "{scheme:?}: {n} twice");
            }
            assert!(!d.checks.iter().any(|c| c.text.starts_with("Wire number")), "{scheme:?}");
            match scheme {
                WireNumbering::DevicePin => {
                    assert!(seen.iter().all(|n| (n.starts_with('-') || n.starts_with('+') || n.starts_with('=')) && n.contains(':')), "{seen:?}");
                    // a short pin name taken in another =HLA: the full designation
                    assert!(seen.contains("-K1:A2") && seen.contains("=RDOL-K1:A2"), "{seen:?}");
                    assert!(!seen.iter().any(|n| n.ends_with(":2a")), "{seen:?}");
                }
                WireNumbering::DevicePinBoth => assert!(seen.iter().all(|n| n.contains('/')), "{seen:?}"),
                WireNumbering::SheetColumn => assert!(seen.iter().all(|n| n.contains('.')), "{seen:?}"),
                _ => {}
            }
        }
    }

    #[test]
    fn a_connection_joining_several_pins_is_daisy_chained_one_location_after_the_other() {
        let lib = crate::seed::library();
        let p = crate::seed::starters_project(&lib);
        let d = compute(&p);
        let label = |i: usize| crate::reports::pin_label(&p, &d, i);
        // every conductor runs between two device pins (or to a reference); no pin is the
        // end of more than two conductors, so the drawing's T-joints are chains
        for (i, ks) in &d.conductors_of_pin {
            assert!(ks.len() <= 2, "{} ends {} wires", label(*i), ks.len());
        }
        // the 0V rail of the star-delta control: coil A2s and the lamp, chained pin to pin
        let rail: Vec<&Conductor> = d
            .conductors
            .iter()
            .filter(|c| c.ends.iter().flatten().any(|&i| label(i) == "=SD-K1:A2"))
            .collect();
        assert!(!rail.is_empty());
        let pot = rail[0].potential;
        let chain: Vec<&Conductor> = d.conductors.iter().filter(|c| c.potential == pot && c.ends.iter().all(|e| e.is_some())).collect();
        let ends: Vec<String> = chain.iter().flat_map(|c| c.ends.iter().flatten().map(|&i| label(i))).collect();
        for dev in ["=SD-K1:A2", "=SD-K2:A2", "=SD-K3:A2", "=SD-P1:X2"] {
            assert!(ends.iter().any(|e| e == dev), "{dev} in {ends:?}");
        }
        // the field motor: cabinet pins first, the field device last
        let mot: Vec<&Conductor> = d.conductors.iter().filter(|c| c.ends.iter().flatten().any(|&i| label(i).starts_with("=SD+FIELD-M1"))).collect();
        assert!(!mot.is_empty());
        for c in mot {
            let [Some(a), Some(b)] = c.ends else { continue };
            let loc = |i: usize| p.devices[&d.pins[i].device].loc.clone();
            assert!(!(loc(a) == "FIELD" && loc(b) != "FIELD"), "{} → {}", label(a), label(b));
        }
        // each conductor is drawn along its own segments; labels land on a segment of it
        let sid = p.sheets.iter().find(|s| s.hla == "SD" && s.title.contains("Control")).map(|s| s.id).unwrap();
        let mut q = p.clone();
        number_wires(&mut q);
        let d = compute(&q);
        let labels = crate::render::wire_labels(&q, &d, sid);
        let on_sheet = d.conductors.iter().filter(|c| c.wires.iter().any(|w| q.wires[w].sheet == sid)).count();
        assert_eq!(labels.len(), on_sheet);
        for l in &labels {
            assert!(d.conductors[l.conductor].wires.contains(&l.wire));
        }
    }

    #[test]
    fn signal_takes_wire_number_and_wires_can_show_both() {
        let lib = crate::seed::library();
        let mut p = crate::seed::starters_project(&lib);
        p.settings.signal_from_wire = true;
        p.touch();
        let d = compute(&p);
        let mut checked = 0;
        for c in &d.conductors {
            let pot = &d.potentials[c.potential];
            if pot.user {
                continue;
            }
            let nums: BTreeSet<String> = d.conductors.iter().filter(|x| x.potential == c.potential).map(|x| x.number.clone()).collect();
            assert!(nums.contains(&pot.signal), "{} not in {nums:?}", pot.signal);
            checked += 1;
        }
        assert!(checked > 5);
        // a user signal (0V) prints next to its wire number, in its own colour
        p.settings.signal_from_wire = false;
        p.settings.wire_label = WireLabel::Both;
        clear_wire_numbers(&mut p);
        number_wires(&mut p);
        let d = compute(&p);
        let both = (0..d.conductors.len()).map(|k| crate::render::conductor_texts(&p, &d, k)).find(|t| t.len() == 2).expect("a wire with number and signal");
        assert!(both[0].0.chars().all(|c| c.is_ascii_digit()), "{both:?}");
        assert_eq!((both[0].1, both[1].1), (crate::render::NUM_INK, crate::render::SIG_INK));
    }

    #[test]
    fn repeated_wire_numbers_are_reported_refused_and_repaired() {
        let lib = crate::seed::library();
        let mut p = crate::seed::starters_project(&lib);
        let d = compute(&p);
        let (a, b) = (3, 4);
        let na = d.conductors[a].number.clone();
        // the editor refuses a number another wire carries, naming that wire
        let e = set_conductor_number(&mut p, &d, b, &na).unwrap_err();
        assert!(e.contains(&conductor_name(&p, &d, a)), "{e}");
        assert_eq!(set_conductor_number(&mut p, &d, b, "X99"), Ok(()));
        // an imported (or hand-edited file) duplicate: Verify reports it …
        let kb = compute(&p).conductors[b].key;
        p.wire_numbers.iter_mut().find(|n| n.ends == kb).unwrap().number = na.clone();
        p.touch();
        let d = compute(&p);
        let err = d.checks.iter().find(|c| c.text.starts_with(&format!("Wire number {na} is used by 2 wires"))).expect("duplicate reported");
        assert_eq!(err.severity, Severity::Error);
        // … and numbering keeps it on the first wire and gives the second one of its own
        let r = number_wires(&mut p);
        assert_eq!(r, Numbered { new: 0, repaired: 1 });
        let d = compute(&p);
        assert_eq!(d.conductors[a].number, na);
        assert_ne!(d.conductors[b].number, na);
        assert!(!d.checks.iter().any(|c| c.text.starts_with("Wire number")));
    }

    #[test]
    fn new_signal_names_avoid_switched_off_options() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let taken = fresh_signal_name(&p);
        let mut opt = crate::model::ProjectOption { name: "Heater".into(), ..Default::default() };
        let mut dev = p.devices.values().next().unwrap().clone();
        dev.name = taken.clone();
        opt.parked.devices.push(dev);
        p.options.push(opt);
        assert_ne!(fresh_signal_name(&p), taken);
    }

    #[test]
    fn a_reference_follows_the_wire_that_runs_into_it() {
        let lib = crate::seed::library();
        let p = crate::seed::starters_project(&lib);
        let d = compute(&p);
        // every outgoing reference named after a wire carries the number of a conductor
        // drawn on the segment touching it
        for (i, pp) in d.pins.iter().enumerate() {
            let dev = &p.devices[&pp.device];
            if !dev.sig_auto || dev.name.is_empty() {
                continue;
            }
            let Some(c) = d.conductors.iter().find(|c| c.number == dev.name) else { continue };
            let touches = c.wires.iter().filter_map(|w| p.wires.get(w)).any(|w| {
                [w.a, w.b].iter().filter_map(|n| p.nodes.get(n)).any(|n| n.sheet == pp.sheet && (n.x - pp.pos[0]).abs() < 0.01 && (n.y - pp.pos[1]).abs() < 0.01)
            });
            assert!(touches || d.conductors_of_pin.get(&i).is_some(), "{} named after a wire that does not reach it", dev.name);
        }
    }

    #[test]
    fn wire_labels_keep_clear_of_symbols_and_each_other() {
        let lib = crate::seed::library();
        let p = crate::seed::starters_project(&lib);
        let d = compute(&p);
        let overlap = |a: &([f32; 2], [f32; 2]), b: &([f32; 2], [f32; 2])| a.0[0] < b.1[0] && b.0[0] < a.1[0] && a.0[1] < b.1[1] && b.0[1] < a.1[1];
        for s in p.sheets.iter().filter(|s| s.doc_type == DocType::Schematic) {
            let labels = crate::render::wire_labels(&p, &d, s.id);
            let boxes: Vec<_> = labels.iter().flat_map(|l| l.boxes()).collect();
            for (i, a) in boxes.iter().enumerate() {
                for b in &boxes[i + 1..] {
                    assert!(!overlap(a, b), "sheet {}: labels overlap {a:?} {b:?}", s.name);
                }
            }
            for g in p.gates.values().filter(|g| g.sheet == Some(s.id)) {
                for t in crate::render::gate_texts(&p, &d, g) {
                    let tb = t.bbox();
                    for b in &boxes {
                        assert!(!overlap(b, &tb), "sheet {}: label {b:?} covers '{}'", s.name, t.text);
                    }
                }
            }
        }
    }

    #[test]
    fn a_confirmed_wiring_order_replaces_the_proposal() {
        let lib = crate::seed::library();
        let mut p = crate::seed::starters_project(&lib);
        let d = compute(&p);
        let open = d.chains.iter().filter(|c| c.needs_order() && !c.confirmed).count();
        assert!(open > 0);
        let info = d.checks.iter().find(|c| c.text.contains("proposed wiring order")).expect("Verify mentions proposed orders");
        assert_eq!(info.severity, Severity::Info);
        assert!(info.text.starts_with(&open.to_string()));
        // reverse the first chain of three or more pins and confirm it
        let k = d.chains.iter().position(|c| c.needs_order()).unwrap();
        let mut order = d.chains[k].ends.clone();
        order.reverse();
        let first_pair = (order[0], order[1]);
        set_wire_order(&mut p, &d, k, &order);
        let d2 = compute(&p);
        let ch = d2.chains.iter().find(|c| c.confirmed && c.ends.len() == order.len() && c.ends[0] == first_pair.0).expect("confirmed chain");
        assert_eq!(ch.ends[1], first_pair.1);
        assert_eq!(ch.conductors.len(), order.len() - 1);
        assert_eq!(d2.conductors[ch.conductors[0]].ends, [Some(first_pair.0), Some(first_pair.1)]);
        assert_eq!(d2.chains.iter().filter(|c| c.needs_order() && !c.confirmed).count(), open - 1);
        // the panel list says which orders are confirmed
        let t = crate::reports::panel_wiring(&p, &d2);
        assert!(t.rows.iter().any(|r| r.last().unwrap() == "confirmed") && t.rows.iter().any(|r| r.last().unwrap() == "proposed"));
        // and back
        let k2 = d2.chains.iter().position(|c| c.confirmed && c.needs_order()).unwrap();
        clear_wire_order(&mut p, &d2, k2);
        assert_eq!(compute(&p).chains.iter().filter(|c| c.needs_order() && !c.confirmed).count(), open);
    }

    #[test]
    fn a_wire_changing_colour_or_cross_section_is_reported_and_listed_as_mixed() {
        let lib = crate::seed::library();
        let mut p = crate::seed::starters_project(&lib);
        let d = compute(&p);
        let c = d.conductors.iter().find(|c| c.wires.len() >= 2 && c.ends.iter().all(|e| e.is_some())).unwrap().clone();
        assert!(!conductor_material(&p, &c).2);
        let w0 = c.wires[0];
        p.wires.get_mut(&w0).unwrap().color = "RD".into();
        for w in &c.wires[1..] {
            p.wires.get_mut(w).unwrap().color = "BU".into();
        }
        p.touch();
        let d = compute(&p);
        let (col, _, mixed) = conductor_material(&p, &c);
        assert!(mixed && col.starts_with("mixed:") && col.contains("RD") && col.contains("BU"), "{col}");
        assert!(d.checks.iter().any(|x| x.severity == Severity::Warning && x.text.contains(&c.number) && x.text.contains("changes along its way")));
        let t = crate::reports::wires(&p, &d);
        assert!(t.rows.iter().any(|r| r[0] == c.number && r[4].starts_with("mixed:")));
    }

    #[test]
    fn panel_builder_list_holds_the_wires_inside_each_panel() {
        let lib = crate::seed::library();
        let p = crate::seed::starters_project(&lib);
        let d = compute(&p);
        let t = crate::reports::panel_wiring(&p, &d);
        assert!(t.rows.len() > 20);
        // no field wire (those go by cable) and every wire numbered, grouped per panel
        assert!(t.rows.iter().all(|r| !r[2].contains("FIELD") && !r[4].contains("FIELD") && !r[1].is_empty()), "{:?}", t.rows);
        assert_eq!(t.header.last(), Some(&"Order"));
        let panels: Vec<&String> = t.rows.iter().map(|r| &r[0]).collect();
        let mut sorted = panels.clone();
        sorted.sort();
        sorted.dedup();
        assert!(sorted.len() >= 3, "{sorted:?}");
        let firsts: Vec<usize> = sorted.iter().map(|x| panels.iter().position(|y| y == x).unwrap()).collect();
        let lasts: Vec<usize> = sorted.iter().map(|x| panels.iter().rposition(|y| y == x).unwrap()).collect();
        for k in 0..sorted.len() {
            assert_eq!(lasts[k] - firsts[k] + 1, panels.iter().filter(|y| **y == sorted[k]).count(), "panel rows together");
        }
    }

    #[test]
    fn g46_find_signal_lists_pins_and_wire_segments_across_sheets() {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let d = compute(&p);
        let occs = find_signal_occurrences(&p, &d, "24V");
        assert!(occs.iter().any(|o| o.gate.is_some() && o.signal == "24V"));
        assert!(occs.iter().any(|o| o.wire.is_some() && o.signal == "24V"));
        assert!(occs.iter().all(|o| o.label.contains('/')));
    }

    #[test]
    fn g19_g35_g45_g47_pdf_options_unicode_translations_and_sheet_images() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let s1 = p.sheets[sh(&p, "1")].id;

        // G45: translation table resolves text IDs (#400 / {tid:400}) and translates titles & BOM descriptions
        p.translations.insert("400".into(), BTreeMap::from([("en".into(), "Power supply".into()), ("de".into(), "Einspeisung 400V".into())]));
        p.translations.insert("Power circuit conveyor motor".into(), BTreeMap::from([("de".into(), "Hauptstromkreis".into())]));
        p.translations.insert(
            "Contactor 3-pole 9 A AC-3, coil 24 V DC, 1 NO + 1 NC".into(),
            BTreeMap::from([("de".into(), "Leistungsschütz 9A, 24V DC".into())]),
        );
        p.settings.language = "de".into();
        assert_eq!(p.tr("#400"), "Einspeisung 400V");
        let tid = p.alloc();
        p.texts.insert(tid, FreeText { id: tid, sheet: s1, x: 40.0, y: 30.0, h: 3.0, text: "{tid:400} / 10 Ω / 水".into(), style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });

        // G47: place a raster image on sheet 1
        let img = EmbeddedImage::from_rgba(2, 2, &[220, 20, 20, 255, 20, 220, 20, 255, 20, 20, 220, 255, 255, 255, 255, 255]).unwrap();
        let iid = p.alloc();
        p.images.insert(iid, SheetImage { id: iid, sheet: s1, x: 50.0, y: 50.0, w: 20.0, h: 15.0, name: "logo.png".into(), image: img, dxf: None, layer: Default::default() });

        let d = compute(&p);
        let bom_table = crate::reports::bom(&p);
        assert!(bom_table.rows.iter().any(|r| r[3] == "Leistungsschütz 9A, 24V DC"));

        // G19 + G35 + G47: export monochrome PDF/A-1b and verify XMP, OutputIntent, XObject image, and ToUnicode CMap for '水' (U+6C34)
        let pdf_bytes = crate::render::export_pdf_sheets_with_options(
            &p,
            &d,
            &[s1],
            crate::render::PdfOptions { color_mode: crate::render::PdfColorMode::Monochrome, pdf_a: true, compress: false, ..Default::default() },
        );
        let pdf_str = String::from_utf8_lossy(&pdf_bytes);
        for ch in "Einspeisung 400V Hauptstromkreis".chars() {
            let mapping = format!(" <{:04X}>", ch as u32);
            assert!(pdf_str.lines().any(|line| line.starts_with('<') && line.ends_with(mapping.as_str())), "PDF/A ToUnicode map must preserve {ch:?}");
        }
        assert!(pdf_str.lines().any(|line| line.starts_with('<') && line.ends_with(" <6C34>")), "ToUnicode CMap must preserve U+6C34 ('水')");
        assert!(pdf_str.contains("/Subtype /Image"));
        assert!(pdf_str.contains("/GTS_PDFA1"));
        assert!(pdf_str.contains("/DestOutputProfile"), "PDF/A output intent must reference its ICC profile");
        assert!(pdf_str.contains("/FontFile2") && pdf_str.contains("/F15"), "embedded Unicode and fallback fonts must be referenced");
        assert!(pdf_str.contains("/FontName /UnifontMedium"));
        assert!(pdf_str.contains("pdfaid:conformance"));
        assert!(!pdf_str.contains(" RG\n"), "Monochrome mode must use DeviceGray stroke operators, not RGB");
    }

    #[test]
    fn straight_multi_click_wire_merges_into_one_and_open_ends_box_select() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let sheet = p.sheets[0].id;
        let ids = p.add_wire_path(sheet, &[[300.0, 40.0], [310.0, 40.0], [320.0, 40.0], [330.0, 40.0]]);
        assert_eq!(ids.len(), 3);
        p.merge_collinear(sheet);
        let n = p.wires.values().filter(|w| w.sheet == sheet && {
            let a = &p.nodes[&w.a];
            (a.y - 40.0).abs() < 0.01 && a.x >= 299.0
        }).count();
        assert_eq!(n, 1, "a straight run is one wire");
        let hit = p.wires_with_open_end_in(sheet, [325.0, 35.0], [335.0, 45.0]);
        assert_eq!(hit.len(), 1);
    }

    #[test]
    fn utility_frame_scales_to_a1_and_renders_cover_and_title_block() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        p.apply_frame_template(FrameTemplate::Utility);
        assert!(p.attributes.contains_key("DNO"));
        let s0 = p.sheets[0].id;
        let s1 = p.sheets[1].id;
        p.sheets[0].doc_type = DocType::Cover;
        p.sheets[0].paper = Some(Paper::A3);
        p.sheets[1].paper = Some(Paper::A1);
        p.sheets[1].title = "33 kV SINGLE LINE DIAGRAM | PANELS H01 TO H06".into();
        let f1 = p.sheet_frame(s1);
        assert_eq!((f1.columns, f1.rows), (16, 12));
        assert_eq!(f1.row_label(8), "J", "no I");
        assert_eq!(f1.row_label(11), "M");
        let w = f1.frame_hi()[0] - f1.frame_lo()[0];
        assert!((f1.title_w() - w).abs() < 0.5, "title block spans the frame");
        let f0 = p.sheet_frame(s0);
        assert_eq!((f0.columns, f0.rows), (10, 6));
        let sh = p.sheets[1].clone();
        assert_eq!(crate::render::expand_frame_text(&p, &sh, "{title1}/{title2}"), "33 kV SINGLE LINE DIAGRAM/PANELS H01 TO H06");
        p.attributes.insert("General notes".into(), "First; Second".into());
        assert_eq!(crate::render::expand_frame_text(&p, &sh, "{notes}"), "1. First\n2. Second");
        let d = compute(&p);
        let pdf = crate::render::export_pdf(&p, &d);
        assert!(pdf.len() > 1000);
        if let Ok(out) = std::env::var("OHM_PDF_OUT") {
            std::fs::write(out, &pdf).unwrap();
        }
    }

    #[test]
    fn a_pdf_whose_only_unicode_letters_need_the_fallback_does_not_embed_f4() {
        let mut p = Project::new("Fallback only");
        let s1 = p.add_sheet("1", "Fallback", DocType::Schematic);
        let tid = p.alloc();
        p.texts.insert(tid, FreeText { id: tid, sheet: s1, x: 40.0, y: 30.0, h: 3.0, text: "水".into(), style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf(&p, &compute(&p))).to_string();
        assert!(pdf.contains("/F15"), "the CJK letter is drawn with the fallback");
        assert!(!pdf.contains("/F4 "), "no unused OhmlineSans CID font");
        p.texts.get_mut(&tid).unwrap().text = "水 ŁЖ".into();
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf(&p, &compute(&p))).to_string();
        assert!(pdf.contains("/F4 "), "letters OhmlineSans has still use F4");
    }

    #[test]
    fn calibri_texts_are_embedded_as_carlito_in_both_pdf_kinds_and_only_when_used() {
        let mut p = Project::new("Calibri");
        let s1 = p.add_sheet("1", "Calibri", DocType::Schematic);
        let tid = p.alloc();
        p.texts.insert(tid, FreeText { id: tid, sheet: s1, x: 40.0, y: 30.0, h: 3.0, text: "Plain".into(), style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
        let d = compute(&p);
        let plain = String::from_utf8_lossy(&crate::render::export_pdf(&p, &d)).to_string();
        assert!(!plain.contains("Carlito"), "no Calibri text, no Carlito");
        p.texts.get_mut(&tid).unwrap().style = TextStyle { font: TextFont::Calibri, bold: true, ..Default::default() };
        let d = compute(&p);
        for pdf_a in [false, true] {
            let opts = crate::render::PdfOptions { pdf_a, compress: false, ..Default::default() };
            let pdf = String::from_utf8_lossy(&crate::render::export_pdf_sheets_with_options(&p, &d, &[s1], opts)).to_string();
            assert!(pdf.contains("/BaseFont /Carlito-Bold"), "pdf_a {pdf_a}: bold Calibri embedded as Carlito");
            assert!(pdf.contains("/F17 "), "pdf_a {pdf_a}: the text uses it");
            assert!(!pdf.contains("Carlito-Regular"), "pdf_a {pdf_a}: only the face used");
            if let Ok(dir) = std::env::var("OHM_PDF_DIR") {
                std::fs::write(format!("{dir}/calibri_{pdf_a}.pdf"), pdf.as_bytes()).ok();
            }
        }
    }

    #[test]
    fn builtin_symbols_have_pins_on_the_grid_and_unique_names() {
        let syms = crate::seed::symbols();
        assert!(syms.len() >= 80, "library has {} symbols", syms.len());
        let mut names = std::collections::HashSet::new();
        let mut off = vec![];
        for s in &syms {
            assert!(names.insert(s.name.clone()), "duplicate symbol {}", s.name);
            assert!(!s.nodes.is_empty(), "{} has no connection point", s.name);
            for n in &s.nodes {
                for c in [n.x, n.y] {
                    if (c / 4.0 - (c / 4.0).round()).abs() > 1e-4 { off.push(format!("{} node {} at {:?}", s.name, n.no, (n.x, n.y))); }
                }
            }
        }
        assert!(off.is_empty(), "off the 4 mm grid: {off:?}");
    }

    #[test]
    fn attribute_definitions_check_values() {
        let mut p = crate::seed::new_project(ProjectTemplate::StartersSample);
        assert!(p.attr_problems().is_empty(), "{:?}", p.attr_problems());
        let def = |p: &Project, n: &str| p.all_attr_defs().into_iter().find(|d| d.name == n).unwrap();
        let d = def(&p, "Rated current");
        assert_eq!(d.number("16 A"), Some(16.0));
        assert_eq!(d.number("500 mA"), Some(0.5));
        assert_eq!(def(&p, "Power").number("1.5 kW"), Some(1500.0));
        assert!(d.check("16A").is_ok() && d.check("-1").is_err() && d.check("lots").is_err());
        let mut colour = AttrDef::new("Housing", AttrKind::Choice, "", &[AttrOwner::Device], "");
        colour.choices = vec!["grey".into(), "black".into()];
        p.attr_defs.push(colour);
        let id = *p.devices.keys().next().unwrap();
        let a = &mut p.devices.get_mut(&id).unwrap().attributes;
        a.insert("Housing".into(), "pink".into());
        a.insert("Max wires".into(), "1.5".into());
        p.attributes.insert("Rated current".into(), "10".into());
        let probs: Vec<String> = p.attr_problems().into_iter().map(|x| x.1).collect();
        assert_eq!(probs.len(), 3, "{probs:?}");
        assert!(probs.iter().any(|x| x.contains("not one of grey, black")));
        assert!(probs.iter().any(|x| x.contains("not a whole number")));
        assert!(probs.iter().any(|x| x.contains("not for a Project")));
        // the project's definition replaces the built-in one
        p.attr_defs.push(AttrDef::new("Max wires", AttrKind::Number, "", &[], ""));
        assert_eq!(p.attr_problems().len(), 2);
        assert!(crate::wiring::checks(&p, &compute(&p)).iter().any(|c| c.text.contains("pink")));
    }

    #[test]
    fn macros_keep_their_id_and_insertions_are_traced() {
        let mut lib = Library::default();
        lib.save_macro(MacroDef { name: "DOL".into(), ..Default::default() });
        let g = lib.macros[0].guid.clone();
        assert_eq!((g.len(), lib.macros[0].revision), (36, 1));
        lib.save_macro(MacroDef { name: "DOL".into(), ..Default::default() });
        assert_eq!((lib.macros[0].guid.clone(), lib.macros[0].revision), (g.clone(), 2));
        assert_ne!(new_guid(), new_guid());
        let mut p = crate::seed::new_project(ProjectTemplate::StartersSample);
        let ids: Vec<Id> = p.devices.keys().take(3).copied().collect();
        for (k, id) in ids.iter().enumerate() {
            p.devices.get_mut(id).unwrap().origin = Some(MacroOrigin { guid: g.clone(), name: "DOL".into(), revision: 1, instance: if k < 2 { "a".into() } else { "b".into() } });
        }
        let uses = p.macro_uses(&lib.macros[0]);
        assert_eq!(uses.len(), 2);
        assert_eq!(uses["a"].1.len(), 2);
        assert!(uses.values().all(|u| u.0 < lib.macros[0].revision));
    }

    #[test]
    fn attribute_problems_name_the_device_and_its_first_placed_sheet() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        p.attr_defs.push(AttrDef::new("Max wires", AttrKind::Number, "", &[], ""));
        let k1 = p.devices.values().find(|d| d.name == "K1").unwrap().id;
        p.devices.get_mut(&k1).unwrap().attributes.insert("Max wires".into(), "lots".into());
        let first = p.gates.values().filter(|g| g.device == k1 && g.sheet.is_some()).map(|g| (g.id, g.sheet.unwrap())).min().unwrap().1;
        let probs = p.attr_problems();
        let des = p.designation(&p.devices[&k1]);
        let mine: Vec<_> = probs.iter().filter(|(_, t)| t.starts_with(&format!("{des}: Max wires"))).collect();
        assert_eq!(mine.len(), 1, "{probs:?}");
        assert_eq!(mine[0].0, Some(first));
    }

    #[test]
    fn wire_fit_does_not_assume_an_unknown_section() {
        let mut p = crate::seed::new_project(ProjectTemplate::StartersSample);
        let d = compute(&p);
        let c = d.conductors.iter().find(|c| c.ends.iter().all(|e| e.is_some())).unwrap();
        let pin = c.ends[0].unwrap();
        let dev = d.pins[pin].device;
        // no section recorded on any wire
        for w in p.wires.values_mut() {
            w.section.clear();
        }
        let a = &mut p.devices.get_mut(&dev).unwrap().attributes;
        a.insert("Min cross-section".into(), "50".into());
        a.insert("Max cross-section".into(), "0.1".into());
        a.insert("Max total cross-section".into(), "0.1".into());
        let fit = |p: &Project| crate::wiring::checks(p, &compute(p)).into_iter().filter(|c| c.text.contains("clamps") || c.text.contains("takes")).map(|c| c.text).collect::<Vec<_>>();
        assert!(fit(&p).is_empty(), "{:?}", fit(&p));
        // the wire count is still known
        p.devices.get_mut(&dev).unwrap().attributes.insert("Max wires".into(), "0".into());
        p.devices.get_mut(&dev).unwrap().attributes.insert("Max wires".into(), "0.5".into());
        assert!(fit(&p).iter().any(|t| t.contains("wires, it takes")));
    }

    #[test]
    fn wires_must_fit_their_terminal() {
        let mut p = crate::seed::new_project(ProjectTemplate::StartersSample);
        let d = compute(&p);
        // a pin with two wires
        let mut n: HashMap<usize, usize> = HashMap::new();
        for c in &d.conductors {
            for e in c.ends.into_iter().flatten() {
                *n.entry(e).or_default() += 1;
            }
        }
        let (&pin, _) = n.iter().find(|(_, k)| **k >= 2).expect("a pin with two wires");
        let dev = d.pins[pin].device;
        let fit = |p: &Project| crate::wiring::checks(p, &compute(p)).into_iter().filter(|c| c.text.contains("takes") || c.text.contains("clamps")).count();
        assert_eq!(fit(&p), 0);
        let a = &mut p.devices.get_mut(&dev).unwrap().attributes;
        a.insert("Max wires".into(), "1".into());
        a.insert("Min cross-section".into(), "50".into());
        a.insert("Max cross-section".into(), "0.1".into());
        a.insert("Max total cross-section".into(), "0.2".into());
        let checks = crate::wiring::checks(&p, &compute(&p));
        for k in ["wires, it takes", "thinner", "thicker", "in all"] {
            assert!(checks.iter().any(|c| c.text.contains(k)), "{k}");
        }
    }

    #[test]
    fn parts_lists_use_the_description_in_the_drawing_language() {
        let mut p = crate::seed::new_project(ProjectTemplate::StartersSample);
        let rows = crate::listpages::bom_sheet_rows(&p);
        let art = rows.iter().find(|r| !r[2].is_empty()).unwrap()[2].clone();
        let c = std::sync::Arc::make_mut(&mut p.library).components.iter_mut().find(|c| c.part_number == art).unwrap();
        c.descriptions.insert("de".into(), "Schütz".into());
        assert!(p.languages().contains("de"));
        assert!(!crate::listpages::bom_sheet_rows(&p).iter().any(|r| r.iter().any(|x| x == "Schütz")));
        p.settings.language = "de".into();
        assert!(crate::listpages::bom_sheet_rows(&p).iter().any(|r| r[2] == art && r.iter().any(|x| x == "Schütz")));
    }

    #[test]
    fn font_names_pick_the_drawing_font() {
        for (n, f) in [("Courier New", TextFont::Mono), ("Arial Unicode MS", TextFont::Sans), ("AkzidenzGroteskBQ-MedExt", TextFont::Sans), ("Times New Roman", TextFont::Serif), ("Calibri", TextFont::Calibri), ("DejaVu Sans Mono", TextFont::Mono), ("Microsoft Sans Serif", TextFont::Sans), ("", TextFont::Sans)] {
            assert_eq!(TextFont::from_name(n), f, "{n}");
        }
    }

    #[test]
    fn placements_hide_texts_and_scale() {
        let mut p = crate::seed::new_project(ProjectTemplate::StartersSample);
        let gid = p.gates.values().find(|g| g.sheet.is_some() && !crate::render::gate_texts(&p, &compute(&p), g).is_empty()).unwrap().id;
        let d = compute(&p);
        let before = crate::render::gate_texts(&p, &d, &p.gates[&gid]);
        let slot = before[0].slot;
        p.gates.get_mut(&gid).unwrap().hidden.insert(slot);
        let d = compute(&p);
        let after = crate::render::gate_texts(&p, &d, &p.gates[&gid]);
        assert!(after.iter().all(|t| t.slot != slot));
        // twice the size: the box doubles about the placement point
        let (lo, hi) = p.gate_box(&p.gates[&gid]).unwrap();
        p.gates.get_mut(&gid).unwrap().scale = 2.0;
        let (lo2, hi2) = p.gate_box(&p.gates[&gid]).unwrap();
        assert!(((hi2[0] - lo2[0]) - 2.0 * (hi[0] - lo[0])).abs() < 1e-3);
        // and the setting survives saving
        let back: GateInst = serde_json::from_str(&serde_json::to_string(&p.gates[&gid]).unwrap()).unwrap();
        assert_eq!((back.scale, back.hidden.len()), (2.0, 1));
    }

    #[test]
    fn strips_are_objects_their_terminals_belong_to() {
        let mut p = crate::seed::new_project(ProjectTemplate::StartersSample);
        p.sync_strips();
        let terms: Vec<Id> = p.devices.values().filter(|d| p.is_terminal(d)).map(|d| d.id).collect();
        assert!(!terms.is_empty());
        for t in &terms {
            let d = &p.devices[t];
            let s = p.strip_of(d).expect("every terminal has its strip");
            assert_eq!((&s.name, &s.hla, &s.loc), (&d.name, &d.hla, &d.loc));
        }
        // nothing to do a second time
        assert!(!p.sync_strips());
        // renaming the strip renames its terminals; its own part goes on the parts list
        let sid = p.devices[&terms[0]].parent.unwrap();
        let n = p.devices.values().filter(|d| d.parent == Some(sid)).count();
        let (h, l) = (p.strips[&sid].hla.clone(), p.strips[&sid].loc.clone());
        // M22: never onto another strip's designation
        let other = p.strips.values().find(|s| s.id != sid).map(|s| (s.name.clone(), s.hla.clone(), s.loc.clone()));
        if let Some((n2, h2, l2)) = other {
            assert!(!p.rename_strip(sid, &n2, &h2, &l2));
            assert_eq!(p.devices.values().filter(|d| d.parent == Some(sid)).count(), n);
        }
        assert!(p.rename_strip(sid, "X99", &h, &l));
        assert_eq!(p.devices.values().filter(|d| d.name == "X99").count(), n);
        p.strips.get_mut(&sid).unwrap().part_number = "END-PLATE-1".into();
        let rows = crate::listpages::bom_sheet_rows(&p);
        assert!(rows.iter().any(|r| r[2] == "END-PLATE-1" && r[0] == "(1) -X99"), "{rows:?}");
        // terminals renamed together take their strip (and its part) along
        for d in p.devices.values_mut().filter(|d| d.parent == Some(sid)) {
            d.name = "X98".into();
        }
        assert!(p.sync_strips());
        assert_eq!(p.strips[&sid].name, "X98");
        assert_eq!(p.strips[&sid].part_number, "END-PLATE-1");
        // a strip without terminals goes
        p.devices.retain(|_, d| d.parent != Some(sid));
        p.sync_strips();
        assert!(!p.strips.contains_key(&sid));
    }

    #[test]
    fn assemblies_group_devices_and_bring_their_parts() {
        let mut p = crate::seed::new_project(ProjectTemplate::StartersSample);
        let devs: Vec<Id> = p.devices.values().filter(|d| !p.is_terminal(d) && p.device_comp(d).map(|c| c.kind == CompKind::Device && !c.part_number.is_empty()).unwrap_or(false)).map(|d| d.id).take(3).collect();
        assert_eq!(devs.len(), 3);
        let bom_before = crate::listpages::bom_sheet_rows(&p).len();
        // a new assembly device over three devices that come with it
        let head = p
            .make_assembly(AsmHead::New { name: "Q9".into(), part_number: "ASM-1".into(), supplier: "Acme".into(), description: "Breaker kit".into() }, &devs, true, true)
            .unwrap();
        assert_eq!(p.assembly_parts(head).len(), 3);
        for d in &devs {
            let d = &p.devices[d];
            assert!(d.name.starts_with("Q9.") && d.no_bom && p.is_assembly_part(d), "{}", d.name);
            assert_eq!(p.part_short_name(d), d.name["Q9.".len()..]);
        }
        let rows = crate::listpages::bom_sheet_rows(&p);
        assert!(rows.iter().any(|r| r[2] == "ASM-1"), "{rows:?}");
        // the three parts' rows left, the assembly's came
        assert!(rows.len() <= bom_before, "parts left the list: {} -> {}", bom_before, rows.len());
        // stored as an assembly component: a new device of it brings the parts along
        assert!(p.store_assembly(head));
        let comp = p.devices[&head].component.clone();
        let again = p.create_device(&comp, 1).unwrap();
        let parts = p.assembly_parts(again);
        assert_eq!(parts.len(), 3);
        let an = p.devices[&again].name.clone();
        assert!(parts.iter().all(|x| p.devices[x].name.starts_with(&format!("{an}.")) && p.devices[x].no_bom));
        // saving the assembly saves its parts' components too
        let mut lib = Library::default();
        let done = p.save_to_library(&mut lib, &[(comp.clone(), 1)], false);
        assert!(done.components >= 2, "{done:?}");
        assert_eq!(lib.component(&comp, 1).unwrap().parts.len(), 3);
        // taking a part out puts it on the list again; dissolving keeps a head that has an article
        p.leave_assembly(devs[0]);
        assert!(!p.devices[&devs[0]].no_bom && p.devices[&devs[0]].parent.is_none());
        p.dissolve_assembly(head);
        assert!(p.assembly_parts(head).is_empty());
        assert!(p.devices.contains_key(&head), "a head with an article stays");
        // an existing device as the assembly
        let h2 = p.make_assembly(AsmHead::Device(devs[0]), &devs[1..], false, false).unwrap();
        assert_eq!(h2, devs[0]);
        assert!(devs[1..].iter().all(|d| !p.devices[d].no_bom && p.devices[d].parent == Some(h2)));
    }

    #[test]
    fn save_components_to_library() {
        let mut p = crate::seed::new_project(ProjectTemplate::StartersSample);
        // a component the database does not know, drawn with a symbol of its own
        let mut c = p.library.components[0].clone();
        c.name = "E3:TEST".into();
        c.version = 1;
        let mut sym = p.library.symbol(&c.gates[0].symbol).unwrap().clone();
        sym.name = "E3:TESTSYM".into();
        c.gates.truncate(1);
        c.gates[0].symbol = sym.name.clone();
        std::sync::Arc::make_mut(&mut p.library).symbols.push(sym);
        std::sync::Arc::make_mut(&mut p.library).components.push(c.clone());
        let d = p.devices.values().next().unwrap().id;
        p.devices.get_mut(&d).unwrap().component = c.name.clone();
        p.devices.get_mut(&d).unwrap().comp_version = 1;
        let mut lib = crate::seed::library();
        let rows = p.library_export_rows(&lib, None);
        let r = rows.iter().find(|r| r.name == "E3:TEST").unwrap();
        assert_eq!(r.state, LibState::New);
        let done = p.save_to_library(&mut lib, &[("E3:TEST".into(), 1)], true);
        assert_eq!((done.components, done.replaced, done.symbols), (1, 0, 1));
        assert!(lib.component("E3:TEST", 1).is_some() && lib.symbol("E3:TESTSYM").is_some());
        assert!(lib.frames.iter().any(|f| f.name == p.frame.name));
        // saved again: nothing to do; changed: replaced
        assert_eq!(p.library_export_rows(&lib, None).iter().find(|r| r.name == "E3:TEST").unwrap().state, LibState::Same);
        assert_eq!(p.save_to_library(&mut lib, &[("E3:TEST".into(), 1)], true), LibExportDone::default());
        std::sync::Arc::make_mut(&mut p.library).components.iter_mut().find(|x| x.name == "E3:TEST").unwrap().description = "changed".into();
        assert_eq!(p.library_export_rows(&lib, None).iter().find(|r| r.name == "E3:TEST").unwrap().state, LibState::Differs);
        assert_eq!(p.save_to_library(&mut lib, &[("E3:TEST".into(), 1)], false).replaced, 1);
        assert_eq!(lib.component("E3:TEST", 1).unwrap().description, "changed");
    }

    #[test]
    fn starters_sample_three_hlas_on_the_daci_frame() {
        let p = crate::seed::new_project(ProjectTemplate::StartersSample);
        let d = compute(&p);
        let bad: Vec<_> = d.checks.iter().filter(|c| c.severity != Severity::Info).map(|c| c.text.clone()).collect();
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(p.frame.name, "DACI A3");
        assert_eq!(p.sheets[0].doc_type, DocType::Cover);
        for h in ["DOL", "RDOL", "SD"] {
            assert_eq!(p.sheets.iter().filter(|s| s.hla == h && s.doc_type == DocType::Schematic).count(), 2, "{h}");
            assert!(p.devices.values().any(|x| x.hla == h && x.name == "M1"), "{h}");
        }
        for k in [ReportKind::Contents, ReportKind::Bom, ReportKind::Terminals] {
            assert!(p.sheets.iter().any(|s| s.report == Some(k)), "{k:?}");
        }
        assert!(crate::reports::stale_reports(&p, &d).is_empty());
        // each =HLA: its schematics, then its parts list and terminal plan, one page serial
        let order: Vec<(String, String)> = p.sheets.iter().map(|s| (s.name.clone(), s.hla.clone())).collect();
        let want: Vec<(String, String)> = [("0", ""), ("TOC.1", ""), ("1", "DOL"), ("2", "DOL"), ("3", "DOL"), ("4", "DOL"), ("5", "RDOL"), ("6", "RDOL"), ("7", "RDOL"), ("8", "RDOL"), ("9", "SD"), ("10", "SD"), ("11", "SD"), ("12", "SD")]
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        assert_eq!(order, want);
        assert_eq!(p.sheets[4].report, Some(ReportKind::Bom));
        assert_eq!(p.sheets[5].report, Some(ReportKind::Terminals));
        // regenerating keeps the order and names
        let mut q = p.clone();
        crate::reports::regenerate_reports(&mut q, &[]);
        assert_eq!(q.sheets.iter().map(|s| (s.name.clone(), s.hla.clone())).collect::<Vec<_>>(), want);
        // the =SD parts list holds only =SD parts; the =SD plan names its targets from the strip
        if let Some(crate::listpages::ReportData::Bom { rows, pages, .. }) = p.report_data.get(&ReportKind::Bom) {
            assert_eq!(pages.iter().map(|pg| pg.hla.as_str()).collect::<Vec<_>>(), ["DOL", "RDOL", "SD"]);
            let sd = &pages[2];
            assert!(rows[sd.start..sd.start + sd.len].iter().all(|r| r[5] == "=SD"), "{rows:?}");
        } else {
            panic!("no parts list data");
        }
        let tp = crate::listpages::terminal_pages(&p, &d);
        let sd = tp.iter().find(|t| t.strip == "=SD-X1").unwrap();
        assert_eq!(sd.cols[0].internal, ["-K1:2", "-K2:1"]);
        assert_eq!(sd.cols[0].external, ["+FIELD-M1:U1"]);
        assert_eq!(sd.cols[3].external, ["+FIELD-M1:W2"]);
        assert_eq!(sd.ext_cables, [("-W1".to_string(), "7G1.5".to_string())]);
        assert_eq!(sd.cols[5].ext_cores, [(0, "6".to_string())]);
        assert_eq!(sd.cols[0].function, "Blower");
        // star-delta: U2 V2 W2 meet at the star contactor, and each joins the delta contactor
        let m1 = p.devices.values().find(|x| x.hla == "SD" && x.name == "M1").unwrap().id;
        let k3 = p.devices.values().find(|x| x.hla == "SD" && x.name == "K3").unwrap().id;
        let pot = |dev: Id, pin: u32| d.pins.iter().enumerate().find(|(_, pp)| pp.device == dev && pp.pin_no == pin).map(|(i, _)| d.pot_of_pin[i]).unwrap();
        assert_eq!(pot(k3, 4), pot(k3, 6));
        assert_eq!(pot(k3, 6), pot(k3, 8));
        assert_ne!(pot(m1, 4), pot(m1, 1));
        assert!([pot(k3, 3), pot(k3, 5), pot(k3, 7)].contains(&pot(m1, 4)));
    }

    #[test]
    fn g13_g17_g18_templates_tree_layout_and_bom_1() {
        use crate::seed::new_project;
        let r = new_project(ProjectTemplate::ReferenceA3);
        assert_eq!(r.sheets.len(), 2);
        assert_eq!(r.settings.tree_layout, TreeLayout::Structure);
        let iec = new_project(ProjectTemplate::IecA3);
        assert_eq!(iec.sheets.len(), 1);
        assert_eq!((iec.sheets[0].hla.as_str(), iec.sheets[0].loc.as_str()), ("A1", "CAB"));
        assert_eq!(iec.settings.tree_layout, TreeLayout::Flat);
        assert_eq!(iec.settings.bom_layout, BomLayout::Template);
        let u = new_project(ProjectTemplate::UtilitySet);
        assert_eq!(u.frame.template, FrameTemplate::Utility);
        assert_eq!(u.frame.paper, Paper::A3);
        for k in [ReportKind::Contents, ReportKind::Bom, ReportKind::Terminals] {
            assert!(u.sheets.iter().any(|s| s.report == Some(k)), "{k:?}");
        }
        assert_eq!(u.sheets[1].report, Some(ReportKind::Contents));
        // old project files without the new settings read with the defaults
        let mut v = serde_json::to_value(&r).unwrap();
        v["settings"].as_object_mut().unwrap().remove("tree_layout");
        v["settings"].as_object_mut().unwrap().remove("bom_layout");
        let back: Project = serde_json::from_value(v).unwrap();
        assert_eq!(back.settings.bom_layout, BomLayout::PerLocation);
        // BOM_1: group headers per =/+, a 4-symbol contactor counts once
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        p.settings.bom_layout = BomLayout::Template;
        let rows = crate::listpages::bom_template_rows(&p);
        assert!(rows.iter().any(|r| r.len() == 2 && r[0] == "#"));
        let ctr = rows.iter().find(|r| r.len() == 6 && r[2] == "OL-CT09-24D").expect("contactor row");
        let n_ctr = p.devices.values().filter(|d| d.component == "CTR-09-24DC").count();
        assert_eq!(ctr[1], n_ctr.to_string());
        assert_eq!(crate::listpages::bom_sheet_rows(&p), rows);
        let d = compute(&p);
        crate::reports::update_report_sheets(&mut p, &d, ReportKind::Bom);
        let d = compute(&p);
        let pdf = String::from_utf8_lossy(&crate::render::export_pdf(&p, &d)).to_string();
        assert!(pdf.contains("(Device designation)"), "BOM_1 header on the sheet");
    }

    #[test]
    fn builtin_components_are_consistent_and_placeable() {
        let lib = crate::seed::library();
        let mut names = std::collections::HashSet::new();
        for c in &lib.components {
            assert!(names.insert(c.name.clone()), "duplicate component {}", c.name);
            assert!(!c.gates.is_empty(), "{} has no symbol", c.name);
            for g in &c.gates {
                let s = lib.symbol(&g.symbol).unwrap_or_else(|| panic!("{}: unknown symbol {}", c.name, g.symbol));
                for (node, pin) in &g.map {
                    assert!(s.nodes.iter().any(|n| n.no == *node), "{}: {} has no node {node}", c.name, g.symbol);
                    assert!(c.pins.iter().any(|p| p.no == *pin), "{}: no pin {pin}", c.name);
                }
                assert_eq!(g.map.len(), s.nodes.len(), "{}: gate {} maps {} of {} nodes", c.name, g.no, g.map.len(), s.nodes.len());
            }
        }
        for name in ["LV438118", "CAD32FD", "A9N61526", "XB5AA31", "RM17UBE15", "CBD-35", "DPM48/96-DCV-110DC"] {
            let mut p = crate::seed::demo_project(&lib);
            assert!(p.import_component(&lib, name, 1), "{name}");
            assert!(p.create_device(name, 1).is_some(), "{name}");
        }
        let mut linked = Library { symbols: vec![], components: lib.components[..3].to_vec(), frames: vec![], macros: vec![], templates: vec![], lookup: Default::default() };
        assert_eq!(crate::seed::add_missing_components(&mut linked), lib.components.len() - 3);
        assert_eq!(crate::seed::add_missing_components(&mut linked), 0);
    }

    #[test]
    fn symbol_only_device_is_placed_and_kept_out_of_the_bom() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let sym = lib.symbol("SOLENOID_VALVE").unwrap().clone();
        let c = symbolic_component(&sym);
        assert!(c.is_symbolic());
        std::sync::Arc::make_mut(&mut p.library).symbols.retain(|s| s.name != sym.name);
        std::sync::Arc::make_mut(&mut p.library).symbols.push(sym);
        std::sync::Arc::make_mut(&mut p.library).components.push(c.clone());
        let before = crate::reports::bom(&p).rows.len();
        let dev = p.create_device(&c.name, 1).unwrap();
        let gid = p.device_gates(dev)[0].id;
        let g = p.gates.get_mut(&gid).unwrap();
        g.sheet = Some(p.sheets[2].id);
        g.x = 300.0;
        g.y = 100.0;
        let d = compute(&p);
        assert_eq!(d.pins.iter().filter(|pp| pp.gate == gid).count(), 2, "both connection points are pins");
        assert_eq!(crate::reports::bom(&p).rows.len(), before, "not in the parts list");
        assert!(!d.checks.iter().any(|c| c.text.contains("is not connected") && c.text.contains("-S")), "no unconnected-pin warnings for a bare symbol");
    }

    #[test]
    fn redesigned_terminal_plan_ferrules_and_bom_pdf() {
        let lib = crate::seed::library();
        let mut p = crate::seed::starters_project(&lib);
        number_wires(&mut p);
        crate::reports::regenerate_reports(&mut p, &[]);
        let d = compute(&p);

        // Terminal pages populate per-side ferrule numbers and wire specs
        let tp = crate::listpages::terminal_pages(&p, &d);
        let sd = tp.iter().find(|t| t.strip == "=SD-X1").expect("=SD-X1 terminal plan");
        assert!(!sd.cols.is_empty());
        assert!(sd.cols.iter().any(|c| !c.int_ferrules.is_empty()), "internal ferrule numbers populated");
        assert!(sd.cols.iter().any(|c| !c.ext_ferrules.is_empty()), "external ferrule numbers populated");

        // Tabular terminal plan report / CSV carries internal & external ferrule columns at indices 6 and 7
        let tbl = crate::reports::terminals(&p, &d);
        assert_eq!(tbl.header.get(6).copied(), Some("Internal ferrule"));
        assert_eq!(tbl.header.get(7).copied(), Some("External ferrule"));
        assert!(tbl.rows.iter().any(|r| r[0] == "=SD-X1" && !r[6].is_empty() && !r[7].is_empty()));

        // Export redesigned BOM and 2-table vertical Terminal Plan sheets to PDF
        let bom_id = p.sheets.iter().find(|s| s.report == Some(ReportKind::Bom) && s.hla == "SD").unwrap().id;
        let tp_id = p.sheets.iter().find(|s| s.report == Some(ReportKind::Terminals) && s.hla == "SD").unwrap().id;
        let pdf_bytes = crate::render::export_pdf_sheets(&p, &d, &[bom_id, tp_id]);
        assert!(!pdf_bytes.is_empty());
        let pdf = String::from_utf8_lossy(&pdf_bytes);
        assert!(pdf.contains("(BILL OF MATERIALS)"), "BOM banner present in PDF");
        assert!(pdf.contains("(PAGE SUBTOTAL:"), "BOM summary footer present in PDF");
        assert!(pdf.contains("(INTERNAL \\(PANEL SIDE\\))"), "Terminal plan internal group header present");
        assert!(pdf.contains("(EXTERNAL \\(FIELD SIDE\\))"), "Terminal plan external group header present");
        assert!(pdf.contains("(FERRULE)"), "Terminal plan ferrule column header present");
        assert!(pdf.contains("(CONNECTED CABLES)"), "Terminal plan cables footer present");

        // Ensure 2-table side-by-side pagination fits 80 terminals (40 left + 40 right) on one page
        let mut p2 = crate::seed::demo_project(&lib);
        for _ in 0..42 {
            let id = p2.create_device("TB-2.5-GY", 1).unwrap();
            p2.devices.get_mut(&id).unwrap().name = "X1".into();
        }
        let d2 = compute(&p2);
        let tp2 = crate::listpages::terminal_pages(&p2, &d2);
        let x1_pages: Vec<_> = tp2.iter().filter(|t| t.strip == "-X1").collect();
        assert_eq!(x1_pages.len(), 1, "45 terminals fit in one 2-table page (40 + 40)");
        assert!(x1_pages[0].cols.len() > crate::listpages::TERMS_PER_HALF);
        crate::reports::update_report_sheets(&mut p2, &d2, ReportKind::Terminals);
        let d2 = compute(&p2);
        let tp2_id = p2.sheets.iter().find(|s| s.report == Some(ReportKind::Terminals)).unwrap().id;
        assert!(!crate::render::export_pdf_sheets(&p2, &d2, &[tp2_id]).is_empty());
    }
}
#[cfg(test)]
mod shown_attr_tests {
    /// Shown attributes stack under the designation column without covering each other or
    /// the function text, follow a moved designation, and keep their own moves by name.
    #[test]
    fn shown_attributes_do_not_overlap_and_keep_their_moves() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let id = p.devices.values().find(|d| d.name == "K1").unwrap().id;
        let dev = p.devices.get_mut(&id).unwrap();
        dev.function = "Main contactor".into();
        for (k, v) in [("Rating", "16 A"), ("Supplier", "ACME"), ("Note", "spare")] {
            dev.attributes.insert(k.into(), v.into());
            dev.shown_attrs.insert(k.into());
        }
        let gid = p.gates.values().find(|g| g.device == id && g.gate_no == 1).unwrap().id;
        let texts = |p: &crate::model::Project| crate::render::gate_texts(p, &super::compute(p), &p.gates[&gid]);
        let t = texts(&p);
        let boxes: Vec<_> = t.iter().filter(|x| x.ttype != crate::model::TextType::PinName).map(|x| (x.text.clone(), x.bbox())).collect();
        for (i, (a, (alo, ahi))) in boxes.iter().enumerate() {
            for (b, (blo, bhi)) in &boxes[i + 1..] {
                let apart = ahi[0] <= blo[0] || bhi[0] <= alo[0] || ahi[1] <= blo[1] || bhi[1] <= alo[1];
                assert!(apart, "{a} overlaps {b}");
            }
        }
        // moving the designation carries the attributes along
        let tag = t.iter().find(|x| x.ttype == crate::model::TextType::DeviceTag).unwrap().slot;
        let before = t.iter().find(|x| x.text == "ACME").unwrap().pos;
        p.gates.get_mut(&gid).unwrap().text_moves.insert(tag, [-5.0, 3.0]);
        let after = texts(&p).into_iter().find(|x| x.text == "ACME").unwrap().pos;
        assert!((after[0] - before[0] + 5.0).abs() < 0.01 && (after[1] - before[1] - 3.0).abs() < 0.01);
        // a moved attribute keeps its move when another attribute is shown before it
        let slot = crate::render::attr_slot("Supplier");
        p.gates.get_mut(&gid).unwrap().text_moves.insert(slot, [10.0, 0.0]);
        let x1 = texts(&p).into_iter().find(|x| x.text == "ACME").unwrap().pos[0];
        let dev = p.devices.get_mut(&id).unwrap();
        dev.attributes.insert("Colour".into(), "grey".into());
        dev.shown_attrs.insert("Colour".into());
        let t2 = texts(&p);
        assert_eq!(t2.iter().find(|x| x.text == "ACME").unwrap().pos[0], x1);
        assert!(t2.iter().find(|x| x.text == "grey").unwrap().pos[0] != x1);
    }

    #[test]
    fn master_slave_explicit_ref_slots_and_slave_pins_resolve_bidirectionally() {
        use super::{compute, master_ref, slave_ref_for_gate};
        use crate::model::{Align, CompKind, ComponentDef, GateDef, Graphic, PinDef, PinDir, SymKind, SymNode, SymbolDef, TextSlot, TextType, VersionStatus};
        use std::collections::BTreeMap;

        let base_lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&base_lib);
        let s1 = p.sheets.iter().find(|s| s.name == "1").unwrap().id;
        let s2 = p.sheets.iter().find(|s| s.name == "2").unwrap().id;

        // Custom master symbol: DeviceTag (0), RefToSlave (1) @ x=0, RefToSlave (2) @ x=90, plus 4 SlavePin slots (3..=6)
        let master_sym = SymbolDef {
            name: "TEST_MASTER".into(),
            version: 1,
            class: "Test".into(),
            description: String::new(),
            kind: SymKind::Normal,
            graphics: vec![Graphic::Rect { a: [-10.0, -10.0], b: [100.0, 20.0], fill: false }],
            nodes: vec![
                SymNode { no: 1, x: 0.0, y: -12.0, dir: PinDir::Up },
                SymNode { no: 2, x: 0.0, y: 12.0, dir: PinDir::Down },
            ],
            texts: vec![
                TextSlot { x: -8.0, y: -12.0, h: 2.5, ttype: TextType::DeviceTag, text: String::new(), align: Align::Left, node: None, vertical: false },
                TextSlot { x: 0.0, y: 12.0, h: 2.0, ttype: TextType::RefToSlave, text: String::new(), align: Align::Left, node: None, vertical: false },
                TextSlot { x: 90.0, y: 12.0, h: 2.0, ttype: TextType::RefToSlave, text: String::new(), align: Align::Left, node: None, vertical: false },
                TextSlot { x: 0.0, y: 2.0, h: 2.0, ttype: TextType::SlavePin, text: String::new(), align: Align::Center, node: None, vertical: false },
                TextSlot { x: 0.0, y: 8.0, h: 2.0, ttype: TextType::SlavePin, text: String::new(), align: Align::Center, node: None, vertical: false },
                TextSlot { x: 90.0, y: 2.0, h: 2.0, ttype: TextType::SlavePin, text: String::new(), align: Align::Center, node: None, vertical: false },
                TextSlot { x: 90.0, y: 8.0, h: 2.0, ttype: TextType::SlavePin, text: String::new(), align: Align::Center, node: None, vertical: false },
            ],
            bounds: None,
        };
        let slave_sym = SymbolDef {
            name: "TEST_NO".into(),
            version: 1,
            class: "Test".into(),
            description: String::new(),
            kind: SymKind::Normal,
            graphics: vec![Graphic::Line { a: [0.0, -6.0], b: [3.0, 0.0] }],
            nodes: vec![
                SymNode { no: 1, x: 0.0, y: -6.0, dir: PinDir::Up },
                SymNode { no: 2, x: 0.0, y: 6.0, dir: PinDir::Down },
            ],
            texts: vec![
                TextSlot { x: 3.0, y: -2.0, h: 2.5, ttype: TextType::DeviceTag, text: String::new(), align: Align::Left, node: None, vertical: false },
                TextSlot { x: 3.0, y: 2.0, h: 2.0, ttype: TextType::RefToMaster, text: String::new(), align: Align::Left, node: None, vertical: false },
                TextSlot { x: -2.0, y: -6.0, h: 2.0, ttype: TextType::PinName, text: String::new(), align: Align::Right, node: Some(1), vertical: false },
                TextSlot { x: -2.0, y: 6.0, h: 2.0, ttype: TextType::PinName, text: String::new(), align: Align::Right, node: Some(2), vertical: false },
            ],
            bounds: None,
        };
        std::sync::Arc::make_mut(&mut p.library).save_symbol(master_sym);
        std::sync::Arc::make_mut(&mut p.library).save_symbol(slave_sym);

        // Non-positional explicit ref_slots: slot 1 -> gate 3, slot 2 -> gate 2
        let mut ref_slots = BTreeMap::new();
        ref_slots.insert(1, 3);
        ref_slots.insert(2, 2);
        let mut text_pins = BTreeMap::new();
        text_pins.insert(3, 3); // "23"
        text_pins.insert(4, 4); // "24"
        text_pins.insert(5, 1); // "13"
        text_pins.insert(6, 2); // "14"

        let comp = ComponentDef {
            name: "REL_BI".into(),
            version: 1,
            status: VersionStatus::Current,
            kind: CompKind::Device,
            part_number: "REL-BI-1".into(),
            supplier: "Test".into(),
            description: String::new(),
            class_path: vec!["Relay".into()],
            letter_code: "K".into(),
            price: 0.0,
            attributes: BTreeMap::new(),
            pins: vec![
                PinDef { no: 1, name: "13".into() },
                PinDef { no: 2, name: "14".into() },
                PinDef { no: 3, name: "23".into() },
                PinDef { no: 4, name: "24".into() },
            ],
            gates: vec![
                GateDef {
                    no: 1,
                    symbol: "TEST_MASTER".into(),
                    map: vec![],
                    slaves: vec![2, 3],
                    text_pins,
                    ref_slots,
                    editor_pos: Some([10.0, 20.0]),
                    is_master_role: true,
                },
                GateDef {
                    no: 2,
                    symbol: "TEST_NO".into(),
                    map: vec![(1, 1), (2, 2)],
                    slaves: vec![],
                    text_pins: BTreeMap::new(),
                    ref_slots: BTreeMap::new(),
                    editor_pos: Some([120.0, 20.0]),
                    is_master_role: false,
                },
                GateDef {
                    no: 3,
                    symbol: "TEST_NO".into(),
                    map: vec![(1, 3), (2, 4)],
                    slaves: vec![],
                    text_pins: BTreeMap::new(),
                    ref_slots: BTreeMap::new(),
                    editor_pos: Some([120.0, 60.0]),
                    is_master_role: false,
                },
            ],
            image_path: String::new(),
            picture: None,
            parts: vec![],
            descriptions: Default::default(),
        };
        std::sync::Arc::make_mut(&mut p.library).save_component_version(comp.clone());

        let dev_id = p.create_device("REL_BI", 1).unwrap();
        for g in p.gates.values_mut().filter(|g| g.device == dev_id) {
            match g.gate_no {
                1 => { g.sheet = Some(s1); g.x = 60.0; g.y = 80.0; }
                2 => { g.sheet = Some(s2); g.x = 60.0; g.y = 60.0; }
                3 => { g.sheet = Some(s2); g.x = 180.0; g.y = 140.0; }
                _ => {}
            }
        }

        let d = compute(&p);
        let mg = p.gates.values().find(|g| g.device == dev_id && g.gate_no == 1).unwrap();
        let sg2 = p.gates.values().find(|g| g.device == dev_id && g.gate_no == 2).unwrap();
        let sg3 = p.gates.values().find(|g| g.device == dev_id && g.gate_no == 3).unwrap();

        let texts = crate::render::gate_texts(&p, &d, mg);
        let text_at = |slot: u32| texts.iter().find(|t| t.slot == slot).map(|t| t.text.clone()).unwrap_or_default();
        let sref2 = slave_ref_for_gate(&p, mg, 2);
        let sref3 = slave_ref_for_gate(&p, mg, 3);
        assert_ne!(sref2, sref3, "slaves placed in distinct zones must produce distinct refs");
        assert_eq!(text_at(1), sref3, "explicit ref_slots[1]=3 must resolve to Gate 3");
        assert_eq!(text_at(2), sref2, "explicit ref_slots[2]=2 must resolve to Gate 2");
        assert_eq!(text_at(3), "23");
        assert_eq!(text_at(4), "24");
        assert_eq!(text_at(5), "13");
        assert_eq!(text_at(6), "14");

        let mref2 = master_ref(&p, sg2);
        let mref3 = master_ref(&p, sg3);
        assert!(mref2.starts_with("/1.") && mref3.starts_with("/1."), "expected sheet 1 master refs, got {mref2} and {mref3}");
        assert_ne!(mref2, mref3, "distinct ref_slot coordinates on master must give distinct master_ref targets");

        // Clearing ref_slots must fall back cleanly to positional order (slot 1 -> gate 2, slot 2 -> gate 3)
        let ci = p.library.components.iter().position(|c| c.name == "REL_BI" && c.version == 1).unwrap();
        std::sync::Arc::make_mut(&mut p.library).components[ci].gates[0].ref_slots.clear();
        let d_fb = compute(&p);
        let texts_fb = crate::render::gate_texts(&p, &d_fb, p.gates.values().find(|g| g.device == dev_id && g.gate_no == 1).unwrap());
        let fb_at = |slot: u32| texts_fb.iter().find(|t| t.slot == slot).map(|t| t.text.clone()).unwrap_or_default();
        assert_eq!(fb_at(1), sref2);
        assert_eq!(fb_at(2), sref3);

        // JSON serialization round-trip preserves ref_slots, editor_pos, and is_master_role
        let js = serde_json::to_string(&comp).unwrap();
        let back: ComponentDef = serde_json::from_str(&js).unwrap();
        assert_eq!(back.gates[0].ref_slots, comp.gates[0].ref_slots);
        assert_eq!(back.gates[0].editor_pos, Some([10.0, 20.0]));
        assert!(back.gates[0].is_master_role);
    }
}

#[cfg(test)]
mod revision_title_block_tests {
    use super::*;
    use crate::render::{Pen, Rgb};
    struct Texts(Vec<String>);
    impl Pen for Texts {
        fn line(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: Rgb) {}
        fn rect(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: Rgb, _: Option<Rgb>) {}
        fn circle(&mut self, _: [f32; 2], _: f32, _: f32, _: Rgb, _: Option<Rgb>) {}
        fn poly(&mut self, _: &[[f32; 2]], _: bool, _: f32, _: Rgb, _: Option<Rgb>) {}
        fn text(&mut self, _: [f32; 2], _: f32, s: &str, _: Align, _: bool, _: Rgb, _: bool) {
            self.0.push(s.to_string());
        }
    }
    #[test]
    fn clear_all_releases_leaves_no_revision_row_in_the_daci_title_block() {
        use crate::revision::ReleaseKind;
        let mut p = crate::seed::new_project(ProjectTemplate::StartersSample);
        assert_eq!(p.frame.name, "DACI A3");
        let texts = |p: &Project| {
            let s = p.sheets.iter().find(|s| s.doc_type == DocType::Schematic).unwrap().id;
            let mut t = Texts(vec![]);
            crate::render::draw_sheet(p, &compute(p), s, &mut t);
            t.0
        };
        p.release(ReleaseKind::Project, "First", "QA").unwrap();
        let g = p.gates.values().find(|g| g.sheet.is_some()).unwrap().id;
        p.gates.get_mut(&g).unwrap().x += 8.0;
        p.release(ReleaseKind::Modification, "Moved", "QA").unwrap();
        let t = texts(&p);
        assert!(t.iter().any(|x| x == "Moved") && t.iter().any(|x| x == "2.1"), "{t:?}");
        p.clear_releases();
        let t = texts(&p);
        // no release text, index or name is left in the revision rows
        for gone in ["Moved", "First", "For Info.", "QA", "1.0", "2.0", "2.1"] {
            assert!(!t.iter().any(|x| x == gone), "{gone} still drawn: {t:?}");
        }
        assert!(p.sheet_history(&p.sheets[1]).is_empty());
        // the sheet's own issue still names it
        let s = p.sheets[1].clone();
        assert_eq!(crate::render::expand_frame_text(&p, &s, "{revision}"), s.issue);
    }
}

#[cfg(test)]
mod template_tests {
    use crate::model::*;
    use crate::seed;

    #[test]
    fn daci_panel_template_has_standard_sheets_and_no_devices() {
        let p = seed::new_project(ProjectTemplate::DaciPanel);
        let names: Vec<&str> = p.sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names.first(), Some(&"A1"));
        assert_eq!(p.sheets[1].report, Some(ReportKind::Contents), "list of documents follows the cover: {names:?}");
        for n in ["AB1", "AB2", "AB3", "AB4", "DA1", "GA1"] {
            assert!(names.contains(&n), "{n} missing: {names:?}");
        }
        assert!(p.sheets.iter().any(|s| s.report == Some(ReportKind::Bom)));
        assert!(p.sheets.iter().any(|s| s.report == Some(ReportKind::Terminals)));
        assert!(p.devices.is_empty() && p.gates.is_empty(), "standard sheets are graphics and text only");
        assert_eq!(p.frame.name, "DACI A3");
        // every legend row found its library symbol
        let ab3 = p.sheets.iter().find(|s| s.name == "AB3").unwrap().id;
        assert_eq!(p.images.values().filter(|i| i.sheet == ab3).count(), crate::stdsheets::LEGEND.len());
        // the designation tables carry every letter
        let ab2 = p.sheets.iter().find(|s| s.name == "AB2").unwrap().id;
        let texts: Vec<&str> = p.texts.values().filter(|t| t.sheet == ab2).map(|t| t.text.as_str()).collect();
        for (l, m) in crate::stdsheets::DEVICE_LETTERS {
            assert!(texts.contains(&l) && texts.contains(&m), "{l} {m}");
        }
    }

    #[test]
    fn daci_panel_template_scales_to_the_chosen_frame() {
        let a1 = crate::frames_daci::frames().into_iter().find(|f| f.paper == Paper::A1).expect("DACI A1 frame");
        let p = seed::new_project_on(ProjectTemplate::DaciPanel, Some(a1.clone()));
        assert_eq!(p.frame.name, a1.name);
        let ab1 = p.sheets.iter().find(|s| s.name == "AB1").unwrap().id;
        let hi = p.shapes.values().filter(|s| s.sheet == ab1).flat_map(|s| s.pts.iter()).fold(0.0f32, |m, q| m.max(q[0]));
        assert!(hi > 500.0 && hi <= a1.frame_hi()[0], "content spreads over the A1 drawing area: {hi}");
    }

    #[test]
    fn project_template_round_trip_keeps_sheets_and_drops_revisions() {
        let mut p = seed::new_project(ProjectTemplate::DaciPanel);
        p.attributes.insert("Client".into(), "Sample client".into());
        p.release(crate::revision::ReleaseKind::Project, "first issue", "QA").unwrap();
        assert!(!p.revisions.is_empty());
        let keep: Vec<Id> = p.sheets.iter().filter(|s| s.name != "GA1").map(|s| s.id).collect();
        let t = TemplateDef { name: "Panel".into(), description: String::new(), project: Box::new(p.to_template(Some(&keep))) };
        let mut lib = Library::default();
        lib.save_template(t.clone());
        lib.save_template(t);
        assert_eq!(lib.templates.len(), 1, "same name replaces");
        let json = serde_json::to_string(&lib).unwrap();
        let lib: Library = serde_json::from_str(&json).unwrap();
        let q = seed::project_from_template(&lib.templates[0], None);
        assert!(q.revisions.is_empty() && q.change_marks.is_empty());
        assert!(!q.sheets.iter().any(|s| s.name == "GA1"));
        assert!(q.sheets.iter().any(|s| s.name == "AB3"));
        assert_eq!(q.attributes.get("Client").map(String::as_str), Some("Sample client"));
        assert_eq!(q.frame.name, "DACI A3");
        assert!(q.report_data.contains_key(&ReportKind::Contents), "lists regenerated");
        // another frame: sheets that used the template's frame take it
        let r = seed::project_from_template(&lib.templates[0], Some(FrameDef::default()));
        assert_eq!(r.frame.name, FrameDef::default().name);
    }

    /// Visual check: `OHM_TPL_PDF=out.pdf cargo test --bins dump_daci_template -- --ignored`
    #[test]
    #[ignore]
    fn dump_daci_template() {
        let p = seed::new_project(ProjectTemplate::DaciPanel);
        let d = crate::engine::compute(&p);
        let ids: Vec<Id> = p.sheets.iter().map(|s| s.id).collect();
        let out = std::env::var("OHM_TPL_PDF").unwrap();
        std::fs::write(out, crate::render::export_pdf_sheets(&p, &d, &ids)).unwrap();
    }
}

#[cfg(test)]
mod layer_tests {
    use crate::model::*;
    use crate::render::{Pen, Rgb};

    /// Records what is drawn: rectangles by fill colour, texts by content.
    struct Log(Vec<String>);
    impl Pen for Log {
        fn line(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: Rgb) {}
        fn rect(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: Rgb, _: Option<Rgb>) {}
        fn circle(&mut self, _: [f32; 2], _: f32, _: f32, _: Rgb, _: Option<Rgb>) {}
        fn poly(&mut self, _: &[[f32; 2]], _: bool, _: f32, _: Rgb, f: Option<Rgb>) {
            if let Some(c) = f {
                self.0.push(format!("fill{}", c[0]));
            }
        }
        fn text(&mut self, _: [f32; 2], _: f32, s: &str, _: Align, _: bool, _: Rgb, _: bool) {
            self.0.push(s.to_string());
        }
    }

    fn setup() -> (Project, Id, Id, Id) {
        let mut p = Project::new("t");
        let sh = p.add_sheet("1", "x", DocType::Schematic);
        let rect = |p: &mut Project, red: u8| {
            let id = p.alloc();
            let style = ShapeStyle { fill: Some([red, 0, 0]), ..Default::default() };
            p.shapes.insert(id, SheetShape { id, sheet: sh, kind: ShapeKind::Rect, pts: vec![[10.0, 10.0], [50.0, 50.0]], style, layer: Default::default() });
            id
        };
        let (a, b) = (rect(&mut p, 101), rect(&mut p, 102));
        let t = p.alloc();
        p.texts.insert(t, FreeText { id: t, sheet: sh, x: 20.0, y: 20.0, h: 2.5, text: "NOTE".into(), style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
        (p, sh, a, b)
    }

    fn drawn(p: &Project, sh: Id) -> Vec<String> {
        let d = crate::engine::compute(p);
        let mut log = Log(vec![]);
        crate::render::draw_sheet(p, &d, sh, &mut log);
        log.0.into_iter().filter(|s| s.starts_with("fill10") || s == "NOTE").collect()
    }

    #[test]
    fn shapes_go_in_front_of_and_behind_the_drawing() {
        let (mut p, sh, a, b) = setup();
        assert_eq!(drawn(&p, sh), ["fill101", "fill102", "NOTE"], "shapes behind the drawing by default");
        assert!(p.arrange(sh, &[LayerItem::Shape(a)], Arrange::ToFront));
        assert_eq!(drawn(&p, sh), ["fill102", "NOTE", "fill101"], "brought in front of the text");
        // one step back crosses the drawing again
        assert!(p.arrange(sh, &[LayerItem::Shape(a)], Arrange::Backward));
        assert_eq!(drawn(&p, sh), ["fill102", "fill101", "NOTE"]);
        assert!(p.arrange(sh, &[LayerItem::Shape(a)], Arrange::ToBack));
        assert_eq!(drawn(&p, sh), ["fill101", "fill102", "NOTE"]);
        assert!(!p.arrange(sh, &[LayerItem::Shape(a)], Arrange::ToBack), "already at the back");
        assert!(p.arrange(sh, &[LayerItem::Shape(b)], Arrange::Forward));
        assert!(p.shapes[&b].layer.front);
        // the layer survives a save
        let q: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(drawn(&q, sh), ["fill101", "NOTE", "fill102"]);
    }
}

#[cfg(test)]
mod document_tests {
    use crate::model::*;
    use crate::seed;

    #[test]
    fn g58_sheets_are_counted_per_document_with_continuation_marks() {
        let p = seed::new_project(ProjectTemplate::DaciPanel);
        let names: Vec<&str> = p.sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["A1", "B1", "AB1", "AB2", "AB3", "AB4", "DA1", "GA1", "AC1", "V1"], "lists named as the reference sets");
        let id = |n: &str| p.sheets.iter().find(|s| s.name == n).unwrap().id;
        let page = |n: &str| {
            let s = p.sheet(id(n)).unwrap().clone();
            (crate::render::expand_frame_text(&p, &s, "{page}"), crate::render::expand_frame_text(&p, &s, "{pages}"))
        };
        // AB1..AB4: one document of 4 sheets; the cover and each circuit sheet a document of their own
        assert_eq!(page("AB1"), ("1+".into(), "4".into()));
        assert_eq!(page("AB3"), ("3+".into(), "4".into()));
        assert_eq!(page("AB4"), ("4-".into(), "4".into()));
        assert_eq!(page("A1"), ("1-".into(), "1".into()));
        assert_eq!(page("DA1"), ("1-".into(), "1".into()));
        assert_eq!(page("B1"), ("1-".into(), "1".into()), "the list of documents is not the cover's document");
        let s = p.sheet(id("AB2")).unwrap().clone();
        assert_eq!(crate::render::expand_frame_text(&p, &s, "{kind} {document} {docpage}/{docpages}{cont} {projpage}/{projpages}"), "B AB 2/4+ 4/10");
        // a document number of its own splits or joins documents
        let mut q = p.clone();
        let ga = q.sheets.iter().position(|s| s.name == "GA1").unwrap();
        q.sheets[ga].document = "DA".into();
        assert_eq!(q.document_page(id("DA1")), (1, 2, "+"));
        assert_eq!(q.document_page(id("GA1")), (2, 2, "-"));
        // without per-document counting the frame counts the project
        q.settings.doc_paging = false;
        let s = q.sheet(id("AB4")).unwrap().clone();
        assert_eq!(crate::render::expand_frame_text(&q, &s, "{page}/{pages}"), "6/10");
    }

    #[test]
    fn g58_list_sheet_prefixes_name_the_report_pages() {
        let mut p = seed::new_project(ProjectTemplate::UtilitySet);
        assert!(p.sheets.iter().any(|s| s.name == "BOM.1"));
        p.settings.report_prefixes.insert(ReportKind::Bom, "AC".into());
        let d = crate::engine::compute(&p);
        crate::reports::update_report_sheets(&mut p, &d, ReportKind::Bom);
        assert!(p.sheets.iter().any(|s| s.name == "AC1" && s.report == Some(ReportKind::Bom)));
        assert!(!p.sheets.iter().any(|s| s.name == "BOM.1"));
    }

    #[test]
    fn g59_cross_references_can_name_the_column_only() {
        let mut p = seed::new_project(ProjectTemplate::StartersSample);
        let slave = p.gates.values().find(|g| g.sheet.is_some() && !crate::engine::master_ref(&p, g).is_empty()).expect("a contact with a master reference").clone();
        let rc = crate::engine::master_ref(&p, &slave);
        let cell = rc.rsplit('.').next().unwrap().to_string();
        assert!(cell.starts_with(|c: char| c.is_ascii_alphabetic()), "row and column by default: {rc}");
        p.settings.xref_column_only = true;
        let col = crate::engine::master_ref(&p, &slave);
        assert_eq!(col, rc.replace(&format!(".{cell}"), &format!(".{}", cell.trim_start_matches(|c: char| c.is_ascii_alphabetic()))), "{rc} -> {col}");
        // both forms lead to the same sheet and column
        let (i1, a1) = crate::render::reference_target(&p, &rc).unwrap();
        let (i2, a2) = crate::render::reference_target(&p, &col).unwrap();
        assert_eq!((i1, a1[0]), (i2, a2[0]));
    }
}
