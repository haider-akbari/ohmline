//! Scale check for large projects (audit "performance and scale"): the demo project's
//! schematic sheets are copied until the project has 50 / 200 / 500 sheets, then the work done
//! on every edit is timed — connectivity (`engine::compute`), the undo snapshot (a full
//! `Project` clone) and save / open (JSON). Run with `cargo run --release --example scale_bench`.
#![allow(dead_code)]

#[path = "../src/frames_daci.rs"] mod frames_daci;
#[path = "../src/dxf.rs"] mod dxf;
#[path = "../src/engine.rs"] mod engine;
#[path = "../src/geom.rs"] mod geom;
#[path = "../src/listpages.rs"] mod listpages;
#[path = "../src/model.rs"] mod model;
#[path = "../src/pdfpost.rs"] mod pdfpost;
#[path = "../src/render.rs"] mod render;
#[path = "../src/reports.rs"] mod reports;
#[path = "../src/revision.rs"] mod revision;
#[path = "../src/seed.rs"] mod seed;
#[path = "../src/shapes.rs"] mod shapes;
#[path = "../src/wiring.rs"] mod wiring;

use model::{Id, Project};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Copy every sheet that holds wires or symbols of `base` `copies` times, with new ids and
/// device names (`-K1` → `-K1_3`), so the copy is a valid, larger schematic.
fn scaled(base: &Project, copies: usize) -> Project {
    let mut p = base.clone();
    let used: std::collections::BTreeSet<Id> =
        base.gates.values().filter_map(|g| g.sheet).chain(base.wires.values().map(|w| w.sheet)).collect();
    let src: Vec<_> = base.sheets.iter().filter(|s| used.contains(&s.id)).cloned().collect();
    for k in 1..=copies {
        let mut sheet_map: BTreeMap<Id, Id> = BTreeMap::new();
        for s in &src {
            let mut ns = s.clone();
            ns.id = p.alloc();
            ns.name = format!("{}.{k}", s.name);
            sheet_map.insert(s.id, ns.id);
            p.sheets.push(ns);
        }
        let mut dev_map: BTreeMap<Id, Id> = BTreeMap::new();
        for d in base.devices.values() {
            let on_copied = base.gates.values().any(|g| g.device == d.id && g.sheet.map(|s| sheet_map.contains_key(&s)).unwrap_or(false));
            if !on_copied {
                continue;
            }
            let mut nd = d.clone();
            nd.id = p.alloc();
            if !nd.name.is_empty() {
                nd.name = format!("{}_{k}", d.name);
            }
            nd.sig_link = None;
            dev_map.insert(d.id, nd.id);
            p.devices.insert(nd.id, nd);
        }
        for g in base.gates.values() {
            let (Some(s), Some(&nd)) = (g.sheet.and_then(|s| sheet_map.get(&s)), dev_map.get(&g.device)) else { continue };
            let mut ng = g.clone();
            ng.id = p.alloc();
            ng.device = nd;
            ng.sheet = Some(*s);
            p.gates.insert(ng.id, ng);
        }
        let mut node_map: BTreeMap<Id, Id> = BTreeMap::new();
        for n in base.nodes.values() {
            let Some(&s) = sheet_map.get(&n.sheet) else { continue };
            let mut nn = n.clone();
            nn.id = p.alloc();
            nn.sheet = s;
            node_map.insert(n.id, nn.id);
            p.nodes.insert(nn.id, nn);
        }
        for w in base.wires.values() {
            let (Some(&s), Some(&a), Some(&b)) = (sheet_map.get(&w.sheet), node_map.get(&w.a), node_map.get(&w.b)) else { continue };
            let mut nw = w.clone();
            nw.id = p.alloc();
            nw.sheet = s;
            nw.a = a;
            nw.b = b;
            p.wires.insert(nw.id, nw);
        }
    }
    p
}

fn time<T>(runs: u32, mut f: impl FnMut() -> T) -> (Duration, T) {
    let mut out = f();
    let t = Instant::now();
    for _ in 0..runs {
        out = f();
    }
    (t.elapsed() / runs, out)
}

fn ms(d: Duration) -> String {
    format!("{:>8.1} ms", d.as_secs_f64() * 1000.0)
}

fn main() {
    let lib = seed::library();
    let base = seed::demo_project(&lib);
    let per_copy = {
        let used: std::collections::BTreeSet<Id> =
            base.gates.values().filter_map(|g| g.sheet).chain(base.wires.values().map(|w| w.sheet)).collect();
        base.sheets.iter().filter(|s| used.contains(&s.id)).count().max(1)
    };
    println!("{:>7} {:>8} {:>7} {:>7} | {:>11} {:>11} {:>11} {:>11} {:>9}", "sheets", "devices", "gates", "wires", "compute", "undo clone", "save JSON", "open JSON", "file");
    for target in [50usize, 200, 500] {
        let copies = target.saturating_sub(base.sheets.len()).div_ceil(per_copy);
        let p = scaled(&base, copies);
        let runs = if target >= 500 { 2 } else { 4 };
        let (t_compute, d) = time(runs, || engine::compute(&p));
        let (t_clone, _) = time(runs, || p.clone());
        let (t_save, json) = time(runs, || serde_json::to_string(&p).unwrap());
        let (t_open, _) = time(runs, || serde_json::from_str::<Project>(&json).unwrap());
        println!(
            "{:>7} {:>8} {:>7} {:>7} | {} {} {} {} {:>6.1} MB",
            p.sheets.len(),
            p.devices.len(),
            p.gates.len(),
            p.wires.len(),
            ms(t_compute),
            ms(t_clone),
            ms(t_save),
            ms(t_open),
            json.len() as f64 / 1e6
        );
        let errors = d.checks.iter().filter(|c| c.severity == engine::Severity::Error).count();
        if errors > 0 {
            println!("        ({errors} check errors in the scaled copy)");
        }
    }
}
