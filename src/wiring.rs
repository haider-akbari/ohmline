//! Cables with cores (G41) and panel wiring (G42): mounting plates with DIN rails and ducts,
//! device placement, duct routing with fill limits, and the wire list with cut lengths.
//! Everything works on the project records; the dialogs only edit them.

use crate::engine::{Check, Derived, Severity};
use crate::model::*;
use crate::reports::{natural_key, pin_label, Table};
use std::collections::{BTreeMap, BTreeSet, HashMap};

// ───────────────────────────── cables ─────────────────────────────

/// Cores for a cable type: `4G1.5` = 4 cores 1.5 mm², one of them green-yellow; `7x0.75` = 7
/// numbered cores; a trailing ` C` (or `CY`) adds the screen.
pub fn cable_cores(kind: &str) -> Vec<Core> {
    let k = kind.trim();
    let screened = k.ends_with(" C") || k.ends_with("CY") || k.ends_with(" SH");
    // M23: the core count is the first word that starts with a digit ("NYM-J 3G1.5")
    let body = k.split_whitespace().find(|w| w.starts_with(|c: char| c.is_ascii_digit())).unwrap_or("");
    let (n, ge, sec) = match body.find(['G', 'g', 'x', 'X']) {
        Some(i) => (body[..i].parse::<usize>().unwrap_or(0), body[i..i + 1].eq_ignore_ascii_case("g"), body[i + 1..].to_string()),
        None => (0, false, String::new()),
    };
    let mut v: Vec<Core> = (1..=n)
        .map(|i| {
            let pe = ge && i == n;
            Core { label: if pe { "GNYE".into() } else { i.to_string() }, color: if pe { "GNYE".into() } else { "BK".into() }, section: sec.clone(), ..Default::default() }
        })
        .collect();
    if screened {
        v.push(Core { label: "SH".into(), shield: true, ..Default::default() });
    }
    v
}

/// Add a cable with the next free `W` number within its =HLA +location (=DOL-W1 and =SD-W1
/// are different cables, like =DOL-K1 and =SD-K1); returns its id.
pub fn add_cable(p: &mut Project, kind: &str, hla: &str, loc: &str) -> Id {
    let used: BTreeSet<String> = p.cables.values().filter(|c| c.hla == hla && c.loc == loc).map(|c| c.name.clone()).collect();
    let name = (1..).map(|i| format!("W{i}")).find(|n| !used.contains(n)).unwrap();
    let id = p.alloc();
    p.cables.insert(id, Cable { id, name, hla: hla.into(), loc: loc.into(), kind: kind.into(), length_m: 0.0, cores: cable_cores(kind), part_number: String::new(), supplier: String::new(), description: String::new() });
    p.touch();
    id
}

/// `=HLA+LOC-W1`, written like a device designation.
pub fn cable_designation(p: &Project, c: &Cable) -> String {
    let s = &p.settings;
    let mut t = String::new();
    if !c.hla.is_empty() {
        t += &format!("{}{}", s.sep_hla, c.hla);
    }
    if !c.loc.is_empty() {
        t += &format!("{}{}", s.sep_loc, c.loc);
    }
    t + &format!("{}{}", s.sep_dev, c.name)
}

pub fn pin_ref_label(p: &Project, r: &PinRef) -> String {
    match p.devices.get(&r.device) {
        Some(d) => format!("{}{}{}", p.designation(d), p.settings.sep_pin, p.pin_name(d, r.pin)),
        None => "?".into(),
    }
}

/// Every core landing on this pin: (cable, core index).
pub fn cores_at(p: &Project, r: PinRef) -> Vec<(Id, usize)> {
    let mut v = vec![];
    for c in p.cables.values() {
        for (i, k) in c.cores.iter().enumerate() {
            if k.from == Some(r) || k.to == Some(r) {
                v.push((c.id, i));
            }
        }
    }
    v
}

/// The cable list: one row per core (G41).
pub fn cable_table(p: &Project) -> Table {
    let mut cables: Vec<&Cable> = p.cables.values().collect();
    cables.sort_by_cached_key(|c| natural_key(&cable_designation(p, c)));
    let mut rows = vec![];
    for c in cables {
        let des = cable_designation(p, c);
        for k in &c.cores {
            rows.push(vec![
                des.clone(),
                c.kind.clone(),
                k.label.clone(),
                k.color.clone(),
                k.section.clone(),
                k.from.map(|r| pin_ref_label(p, &r)).unwrap_or_default(),
                k.to.map(|r| pin_ref_label(p, &r)).unwrap_or_default(),
                if c.length_m > 0.0 { format!("{:.1}", c.length_m) } else { String::new() },
            ]);
        }
    }
    Table { title: "Cable list", header: vec!["Cable", "Type", "Core", "Colour", "mm²", "From", "To", "Length m"], rows }
}

fn potential_of(p: &Project, d: &Derived, r: PinRef) -> Option<usize> {
    let pi = d.pins.iter().position(|pp| pp.device == r.device && pp.pin_no == r.pin)?;
    let _ = p;
    d.pot_of_pin.get(pi).copied()
}

fn cable_checks(p: &Project, d: &Derived, out: &mut Vec<Check>) {
    let mut seen: BTreeMap<PinRef, String> = BTreeMap::new();
    for c in p.cables.values() {
        let des = cable_designation(p, c);
        for k in &c.cores {
            for r in [k.from, k.to].into_iter().flatten() {
                if !p.devices.contains_key(&r.device) {
                    out.push(Check { severity: Severity::Warning, text: format!("{des} core {}: its device no longer exists", k.label), sheet: None, at: None });
                    continue;
                }
                let me = format!("{des}/{}", k.label);
                if let Some(other) = seen.insert(r, me.clone()) {
                    out.push(Check { severity: Severity::Warning, text: format!("{} carries two cores: {other} and {me}", pin_ref_label(p, &r)), sheet: None, at: None });
                }
            }
            if let (Some(a), Some(b)) = (k.from, k.to) {
                if let (Some(pa), Some(pb)) = (potential_of(p, d, a), potential_of(p, d, b)) {
                    // only a contradiction when both ends are wired to something on the drawing
                    let wired = |pot: usize| d.potentials.get(pot).map(|x| x.pins.len() > 1).unwrap_or(false);
                    if pa != pb && wired(pa) && wired(pb) {
                        out.push(Check {
                            severity: Severity::Warning,
                            text: format!("{des} core {} joins {} and {}, which the schematic keeps apart", k.label, pin_ref_label(p, &a), pin_ref_label(p, &b)),
                            sheet: None,
                            at: None,
                        });
                    }
                }
            }
        }
    }
}

// ───────────────────────────── panel ─────────────────────────────

fn first_number(s: &str) -> Option<f32> {
    let t: String = s.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    t.replace(',', ".").parse().ok()
}

fn attr<'a>(p: &'a Project, d: &'a Device, k: &str) -> Option<&'a str> {
    d.attributes.get(k).or_else(|| p.device_comp(d).and_then(|c| c.attributes.get(k))).map(|s| s.as_str())
}

/// Width × height on the plate (mm): the "Width" / "Height" attributes, else by kind.
pub fn device_size(p: &Project, d: &Device) -> [f32; 2] {
    let c = p.device_comp(d);
    let term = c.map(|c| c.kind == CompKind::Terminal).unwrap_or(false);
    let letter = c.map(|c| c.letter_code.clone()).unwrap_or_default();
    let w = attr(p, d, "Width").and_then(first_number).unwrap_or(if term {
        5.2
    } else {
        match letter.as_str() {
            "F" | "Q" => 36.0,
            "A" => 120.0,
            "G" | "T" => 60.0,
            _ => 45.0,
        }
    });
    let h = attr(p, d, "Height").and_then(first_number).unwrap_or(if term { 45.0 } else { 80.0 });
    [w, h]
}

/// What the device mounts on: its "Mounting" attribute, else `TS35` for cabinet devices,
/// `Door` for operating and display devices and `Field` for motors and sensors.
pub fn mounting(p: &Project, d: &Device) -> String {
    if let Some(m) = attr(p, d, "Mounting") {
        return m.to_string();
    }
    match p.device_comp(d).map(|c| c.letter_code.as_str()).unwrap_or("") {
        "S" | "H" | "P" => "Door".into(),
        "M" | "B" => "Field".into(),
        _ => "TS35".into(),
    }
}

/// A plate with three TS 35 rails between four horizontal ducts and two side ducts.
pub fn new_plate(p: &mut Project, loc: &str) -> usize {
    let mut rails = vec![];
    for y in [155.0, 350.0, 545.0] {
        let id = p.alloc();
        rails.push(Rail { id, x: 60.0, y, len: 480.0, kind: "TS35".into() });
    }
    let mut ducts = vec![];
    let mut add = |p: &mut Project, name: &str, a: [f32; 2], b: [f32; 2]| {
        let id = p.alloc();
        ducts.push(Duct { id, name: name.into(), a, b, w: 40.0, depth: 60.0, fill: 0.5, usage: DuctUse::Any });
    };
    for (i, y) in [60.0, 252.5, 447.5, 650.0].into_iter().enumerate() {
        add(p, &format!("H{}", i + 1), [25.0, y], [575.0, y]);
    }
    add(p, "V1", [25.0, 60.0], [25.0, 760.0]);
    add(p, "V2", [575.0, 60.0], [575.0, 760.0]);
    p.plates.push(Plate { loc: loc.into(), w: 600.0, h: 800.0, rails, ducts, placed: vec![], end_allowance: 100.0 });
    p.touch();
    p.plates.len() - 1
}

/// Rectangle of a placed device on its plate: the device sits centred on the rail.
pub fn placed_rect(p: &Project, plate: &Plate, pl: &Placement) -> Option<([f32; 2], [f32; 2])> {
    let r = plate.rails.iter().find(|r| r.id == pl.rail)?;
    let d = p.devices.get(&pl.device)?;
    let [w, h] = device_size(p, d);
    Some(([r.x + pl.pos, r.y - h / 2.0], [r.x + pl.pos + w, r.y + h / 2.0]))
}

/// Can the device go on this rail at `pos`? Err says why not.
pub fn can_place(p: &Project, plate: &Plate, dev: Id, rail: Id, pos: f32) -> Result<(), String> {
    let d = p.devices.get(&dev).ok_or("no such device")?;
    let r = plate.rails.iter().find(|r| r.id == rail).ok_or("no such rail")?;
    let m = mounting(p, d);
    if !m.eq_ignore_ascii_case(&r.kind) {
        return Err(format!("{} mounts on {m}, the rail is {}", p.designation(d), r.kind));
    }
    let w = device_size(p, d)[0];
    if pos < -0.01 || pos + w > r.len + 0.01 {
        return Err(format!("{} ({w} mm) does not fit on the rail there", p.designation(d)));
    }
    for o in plate.placed.iter().filter(|o| o.rail == rail && o.device != dev) {
        let Some(od) = p.devices.get(&o.device) else { continue };
        let ow = device_size(p, od)[0];
        if pos < o.pos + ow - 0.01 && o.pos < pos + w - 0.01 {
            return Err(format!("{} would overlap {}", p.designation(d), p.designation(od)));
        }
    }
    Ok(())
}

/// Put every unplaced rail device of the plate's location on the first free spot, in
/// designation order. Returns (placed, left out with the reason).
pub fn auto_place(p: &mut Project, k: usize) -> (usize, Vec<String>) {
    let loc = p.plates[k].loc.clone();
    let placed: BTreeSet<Id> = p.plates[k].placed.iter().map(|x| x.device).collect();
    let mut todo: Vec<&Device> = p
        .devices
        .values()
        .filter(|d| d.loc == loc && !placed.contains(&d.id))
        .filter(|d| p.device_comp(d).map(|c| c.kind != CompKind::SignalRef).unwrap_or(false))
        .collect();
    todo.sort_by_cached_key(|d| (p.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false), natural_key(&p.designation(d)), d.id));
    let todo: Vec<Id> = todo.into_iter().map(|d| d.id).collect();
    let mut n = 0;
    let mut left = vec![];
    for dev in todo {
        let d = &p.devices[&dev];
        if !p.plates[k].rails.iter().any(|r| r.kind.eq_ignore_ascii_case(&mounting(p, d))) {
            if mounting(p, d) == "TS35" {
                left.push(format!("{}: no free rail", p.designation(d)));
            }
            continue;
        }
        let w = device_size(p, d)[0];
        let mut done = false;
        let rails: Vec<(Id, f32)> = p.plates[k].rails.iter().map(|r| (r.id, r.len)).collect();
        'rails: for (rid, len) in rails {
            // candidate spots: the rail start and the right edge of every device on it
            let mut spots = vec![0.0];
            for o in p.plates[k].placed.iter().filter(|o| o.rail == rid) {
                if let Some(od) = p.devices.get(&o.device) {
                    spots.push(o.pos + device_size(p, od)[0]);
                }
            }
            spots.sort_by(|a, b| a.total_cmp(b));
            for s in spots {
                if s + w <= len && can_place(p, &p.plates[k], dev, rid, s).is_ok() {
                    p.plates[k].placed.push(Placement { device: dev, rail: rid, pos: s });
                    n += 1;
                    done = true;
                    break 'rails;
                }
            }
        }
        if !done {
            left.push(format!("{}: no room on the rails", p.designation(&p.devices[&dev])));
        }
    }
    p.touch();
    (n, left)
}

fn section_mm2(s: &str) -> f32 {
    first_number(s).filter(|x| *x > 0.0).unwrap_or(1.5)
}

/// Outer cross-section of an insulated single wire (mm²), for duct fill.
pub fn wire_area(section: f32) -> f32 {
    let d = 1.13 * section.sqrt() + 1.4;
    std::f32::consts::PI / 4.0 * d * d
}

fn duct_allows(d: &Duct, power: bool) -> bool {
    match d.usage {
        DuctUse::Any => true,
        DuctUse::Power => power,
        DuctUse::Control => !power,
    }
}

fn horizontal(d: &Duct) -> bool {
    (d.a[1] - d.b[1]).abs() < 0.01
}

/// Closest point on the duct centre line, and the distance to it beyond the duct's half width.
fn entry(d: &Duct, p: [f32; 2]) -> ([f32; 2], f32) {
    let (lo, hi) = ([d.a[0].min(d.b[0]), d.a[1].min(d.b[1])], [d.a[0].max(d.b[0]), d.a[1].max(d.b[1])]);
    let q = [p[0].clamp(lo[0], hi[0]), p[1].clamp(lo[1], hi[1])];
    let dist = (p[0] - q[0]).abs() + (p[1] - q[1]).abs();
    (q, (dist - d.w / 2.0).max(0.0))
}

/// The route between two device points through the ducts (shortest along the duct centre
/// lines): duct names in order and the length in mm (drops at both ends included).
pub fn route(plate: &Plate, a: [f32; 2], b: [f32; 2], power: bool) -> Option<(Vec<Id>, f32)> {
    let ducts: Vec<&Duct> = plate.ducts.iter().filter(|d| duct_allows(d, power)).collect();
    if ducts.is_empty() {
        return None;
    }
    // points on each duct: its ends, its crossings with other ducts, and the two entries
    let mut pts: Vec<[f32; 2]> = vec![];
    let mut on: Vec<Vec<usize>> = vec![vec![]; ducts.len()];
    let add = |pts: &mut Vec<[f32; 2]>, q: [f32; 2]| -> usize {
        if let Some(i) = pts.iter().position(|x| (x[0] - q[0]).abs() < 0.5 && (x[1] - q[1]).abs() < 0.5) {
            return i;
        }
        pts.push(q);
        pts.len() - 1
    };
    for (i, d) in ducts.iter().enumerate() {
        let ia = add(&mut pts, d.a);
        let ib = add(&mut pts, d.b);
        on[i].extend([ia, ib]);
    }
    for i in 0..ducts.len() {
        for j in 0..ducts.len() {
            let (h, v) = (ducts[i], ducts[j]);
            if !horizontal(h) || horizontal(v) {
                continue;
            }
            let (x, y) = (v.a[0], h.a[1]);
            let tol_h = v.w / 2.0;
            let tol_v = h.w / 2.0;
            if x >= h.a[0].min(h.b[0]) - tol_h && x <= h.a[0].max(h.b[0]) + tol_h && y >= v.a[1].min(v.b[1]) - tol_v && y <= v.a[1].max(v.b[1]) + tol_v {
                let k = add(&mut pts, [x, y]);
                on[i].push(k);
                on[j].push(k);
            }
        }
    }
    let ent = |p: [f32; 2]| ducts.iter().enumerate().map(|(i, d)| (i, entry(d, p))).min_by(|x, y| x.1 .1.total_cmp(&y.1 .1)).unwrap();
    let (da, (qa, la)) = ent(a);
    let (db, (qb, lb)) = ent(b);
    let sa = add(&mut pts, qa);
    on[da].push(sa);
    let sb = add(&mut pts, qb);
    on[db].push(sb);
    // edges between neighbouring points along each duct
    let mut adj: Vec<Vec<(usize, f32, usize)>> = vec![vec![]; pts.len()];
    for (di, list) in on.iter_mut().enumerate() {
        let hz = horizontal(ducts[di]);
        list.sort_by(|x, y| if hz { pts[*x][0].total_cmp(&pts[*y][0]) } else { pts[*x][1].total_cmp(&pts[*y][1]) });
        list.dedup();
        for w in list.windows(2) {
            let l = (pts[w[0]][0] - pts[w[1]][0]).abs() + (pts[w[0]][1] - pts[w[1]][1]).abs();
            adj[w[0]].push((w[1], l, di));
            adj[w[1]].push((w[0], l, di));
        }
    }
    // Dijkstra (small graphs)
    let n = pts.len();
    let mut dist = vec![f32::INFINITY; n];
    let mut prev: Vec<Option<(usize, usize)>> = vec![None; n];
    let mut done = vec![false; n];
    dist[sa] = 0.0;
    loop {
        let Some(u) = (0..n).filter(|i| !done[*i] && dist[*i].is_finite()).min_by(|x, y| dist[*x].total_cmp(&dist[*y])) else { break };
        if u == sb {
            break;
        }
        done[u] = true;
        for &(v, l, di) in &adj[u] {
            if dist[u] + l < dist[v] {
                dist[v] = dist[u] + l;
                prev[v] = Some((u, di));
            }
        }
    }
    if !dist[sb].is_finite() {
        return None;
    }
    let mut used = vec![];
    let mut cur = sb;
    while let Some((u, di)) = prev[cur] {
        if used.last() != Some(&ducts[di].id) {
            used.push(ducts[di].id);
        }
        cur = u;
    }
    if used.is_empty() {
        used.push(ducts[da].id);
    }
    used.reverse();
    Some((used, la + dist[sb] + lb))
}

/// One wire of the panel wire list.
#[derive(Clone, Debug)]
pub struct PanelWire {
    pub number: String,
    pub from: String,
    pub to: String,
    pub color: String,
    pub section: String,
    pub route: Vec<Id>,
    pub length: f32,
}

/// Wires between devices placed on the same plate, routed through its ducts (G42). Also
/// returns per-duct fill (used mm², allowed mm²) and the wires that found no route.
pub fn panel_wires(p: &Project, d: &Derived, k: usize) -> (Vec<PanelWire>, BTreeMap<Id, (f32, f32)>, Vec<String>) {
    let plate = &p.plates[k];
    let centre: BTreeMap<Id, [f32; 2]> = plate.placed.iter().filter_map(|pl| placed_rect(p, plate, pl).map(|(a, b)| (pl.device, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]))).collect();
    let mut out = vec![];
    let mut fill: BTreeMap<Id, (f32, f32)> = plate.ducts.iter().map(|x| (x.id, (0.0, x.w * x.depth * x.fill))).collect();
    let mut failed = vec![];
    for c in &d.conductors {
        let [Some(a), Some(b)] = c.ends else { continue };
        if !centre.contains_key(&d.pins[a].device) || !centre.contains_key(&d.pins[b].device) {
            continue;
        }
        {
            let (color, section, _) = crate::engine::conductor_material(p, c);
            let s = section_mm2(&section);
            let (pa, pb) = (centre[&d.pins[a].device], centre[&d.pins[b].device]);
            let (fa, fb) = (pin_label(p, d, a), pin_label(p, d, b));
            match route(plate, pa, pb, s >= 2.5) {
                Some((r, len)) => {
                    for di in &r {
                        if let Some(f) = fill.get_mut(di) {
                            f.0 += wire_area(s);
                        }
                    }
                    let cut = ((len + 2.0 * plate.end_allowance) / 10.0).ceil() * 10.0;
                    out.push(PanelWire { number: c.number.clone(), from: fa, to: fb, color, section, route: r, length: cut });
                }
                None => failed.push(format!("{fa} – {fb}")),
            }
        }
    }
    out.sort_by_cached_key(|w| (natural_key(&w.from), natural_key(&w.to)));
    (out, fill, failed)
}

fn panel_checks(p: &Project, d: &Derived, out: &mut Vec<Check>) {
    for (k, plate) in p.plates.iter().enumerate() {
        let (_, fill, failed) = panel_wires(p, d, k);
        for du in &plate.ducts {
            if let Some((used, cap)) = fill.get(&du.id) {
                if used > cap {
                    out.push(Check {
                        severity: Severity::Warning,
                        text: format!("Duct {} on +{} is {:.0} % full (limit {:.0} %)", du.name, plate.loc, used / (du.w * du.depth).max(1e-3) * 100.0, du.fill * 100.0),
                        sheet: None,
                        at: None,
                    });
                }
            }
        }
        for f in failed {
            out.push(Check { severity: Severity::Warning, text: format!("Wire {f} on +{} finds no duct route", plate.loc), sheet: None, at: None });
        }
        for pl in &plate.placed {
            if let Some(dv) = p.devices.get(&pl.device) {
                if let Err(e) = can_place(p, plate, pl.device, pl.rail, pl.pos) {
                    out.push(Check { severity: Severity::Warning, text: format!("Panel +{}: {e}", plate.loc), sheet: None, at: None });
                }
                if dv.loc != plate.loc {
                    out.push(Check { severity: Severity::Warning, text: format!("{} is placed on +{} but located at +{}", p.designation(dv), plate.loc, dv.loc), sheet: None, at: None });
                }
            }
        }
    }
}

/// What wires a connection point takes (terminal or device data sheet): the attribute names
/// of the device or its component, Ohmline's and E³'s.
pub const FIT_MIN: [&str; 3] = ["Min cross-section", "Min_CrossSection", "AttFitMinCrossSection"];
pub const FIT_MAX: [&str; 3] = ["Max cross-section", "Max_CrossSection", "AttFitMaxCrossSection"];
pub const FIT_WIRES: [&str; 3] = ["Max wires", "Max_Wires", "AttFitMaxWires"];
pub const FIT_TOTAL: [&str; 3] = ["Max total cross-section", "Total_CrossSection", "AttFitTotalCrossSection"];

/// A device's limit from its own attributes first, then its component's.
fn fit_limit(p: &Project, dev: &Device, names: &[&str]) -> Option<f32> {
    let comp = p.device_comp(dev);
    names.iter().find_map(|n| dev.attributes.get(*n).or_else(|| comp.and_then(|c| c.attributes.get(*n))).and_then(|v| first_number(v)).filter(|x| *x > 0.0))
}

/// Wires that don't fit the connection point they land on: thinner or thicker than it takes,
/// more of them than it clamps, or more copper in all than it holds.
fn fit_checks(p: &Project, d: &Derived, out: &mut Vec<Check>) {
    // the limits of each device, read once; most devices have none, and a conductor that only
    // reaches such devices needs no section worked out
    type Limits = [Option<f32>; 4];
    let mut limits: HashMap<Id, Limits> = HashMap::new();
    let mut lim_of = |dev: Id| -> Limits {
        *limits.entry(dev).or_insert_with(|| match p.devices.get(&dev) {
            Some(x) => [fit_limit(p, x, &FIT_MIN), fit_limit(p, x, &FIT_MAX), fit_limit(p, x, &FIT_WIRES), fit_limit(p, x, &FIT_TOTAL)],
            None => [None; 4],
        })
    };
    let limited = |l: &Limits| l.iter().any(|x| x.is_some());
    // per connection point: the section of each wire (None = not recorded) — an unknown
    // section is never assumed; it still counts as a wire
    let mut at_pin: BTreeMap<usize, Vec<Option<f32>>> = BTreeMap::new();
    for c in &d.conductors {
        let ends: Vec<usize> = c.ends.into_iter().flatten().filter(|&e| limited(&lim_of(d.pins[e].device))).collect();
        if ends.is_empty() {
            continue;
        }
        let sec = crate::engine::conductor_material(p, c).1;
        let s = if sec.is_empty() || sec.starts_with("mixed") { None } else { first_number(&sec).filter(|x| *x > 0.0) };
        for e in ends {
            at_pin.entry(e).or_default().push(s);
        }
    }
    for (pin, secs) in at_pin {
        let pp = &d.pins[pin];
        let [min, max, wires, total] = lim_of(pp.device);
        let known: Vec<f32> = secs.iter().flatten().copied().collect();
        let label = pin_label(p, d, pin);
        let mut warn = |text: String| out.push(Check { severity: Severity::Warning, text, sheet: Some(pp.sheet), at: Some(pp.pos) });
        let lo = known.iter().cloned().fold(f32::MAX, f32::min);
        let hi = known.iter().cloned().fold(0.0, f32::max);
        if let Some(m) = min.filter(|m| !known.is_empty() && lo < *m - 1e-4) {
            warn(format!("{label}: a {lo} mm² wire is thinner than the {m} mm² it clamps"));
        }
        if let Some(m) = max.filter(|m| !known.is_empty() && hi > *m + 1e-4) {
            warn(format!("{label}: a {hi} mm² wire is thicker than the {m} mm² it takes"));
        }
        if let Some(m) = wires.filter(|m| secs.len() as f32 > *m + 1e-4) {
            warn(format!("{label}: {} wires, it takes {m}", secs.len()));
        }
        // the total only means something when every wire's section is recorded
        let sum: f32 = known.iter().sum();
        if let Some(m) = total.filter(|m| secs.len() > 1 && known.len() == secs.len() && sum > *m + 1e-4) {
            warn(format!("{label}: {sum} mm² of wire in all, it takes {m} mm²"));
        }
    }
}

/// Cable, panel and wire-fit checks for the Verify results.
pub fn checks(p: &Project, d: &Derived) -> Vec<Check> {
    let mut v = vec![];
    cable_checks(p, d, &mut v);
    panel_checks(p, d, &mut v);
    fit_checks(p, d, &mut v);
    for (sheet, text) in p.attr_problems() {
        v.push(Check { severity: Severity::Warning, text, sheet, at: None });
    }
    v
}
