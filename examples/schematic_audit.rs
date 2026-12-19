//! In-memory probes for Demo Conveyor, the Quick Tour and the gap closure audit (history in docs/GAP_AND_AUDIT_LOG.md §14).
//! The application is a binary crate: use its actual model and exporters, without starting egui.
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
#[path = "../src/stdsheets.rs"] mod stdsheets;
#[path = "../src/wiring.rs"] mod wiring;
#[path = "schematic_audit/quicktour.rs"] mod quicktour;
#[path = "schematic_audit/closure.rs"] mod closure;

use model::{CompKind, DocType, Project, ReportKind};
use std::{collections::BTreeSet, error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let library = seed::library();
    let p = seed::demo_project(&library);
    let d = engine::compute(&p);
    println!("Seed library: {} components, {} symbols", library.components.len(), library.symbols.len());
    println!("Demo: {} sheets, {} device records (including references), {} wire segments, {} potentials",
        p.sheets.len(), p.devices.len(), p.wires.len(), d.potentials.len());
    for severity in [engine::Severity::Error, engine::Severity::Warning, engine::Severity::Info] {
        println!("  Verify {severity:?}: {}", d.checks.iter().filter(|c| c.severity == severity).count());
    }

    let mut duplicate = p.clone();
    duplicate.devices.values_mut().find(|dev| dev.name == "S2").expect("demo S2").name = "S1".into();
    let errors: Vec<_> = engine::compute(&duplicate).checks.into_iter()
        .filter(|c| c.severity == engine::Severity::Error).map(|c| c.text).collect();
    println!("Verify after deliberately duplicating -S1: {errors:?}");

    let k1 = p.devices.values().find(|dev| dev.name == "K1").expect("demo K1");
    for g in p.device_gates(k1.id) {
        println!("K1 gate {}: {}  master ref: {}  slave refs: {:?}", g.gate_no,
            engine::gate_ref(&p, g, None), engine::master_ref(&p, g), engine::slave_refs(&p, g));
    }

    let bom = reports::bom(&p);
    let article = &p.device_comp(k1).unwrap().part_number;
    let row = bom.rows.iter().find(|r| &r[2] == article).expect("demo contactor BOM row");
    println!("Contactor BOM: {} × {} ({})", row[1], row[2], row[7]);

    // Do the sheet, material and endpoints in the connection list describe the conductors drawn?
    let mut materials = BTreeSet::new();
    for w in p.wires.values() {
        if d.potentials[d.pot_of_node[&w.a]].signal == "24V" {
            materials.insert((&p.sheet(w.sheet).unwrap().name, &w.color, &w.section));
        }
    }
    println!("24V drawn (sheet, colour, mm²): {materials:?}");
    let connections = reports::wires(&p, &d);
    println!("24V connection-list rows: {}", connections.header.join(";"));
    for row in connections.rows.iter().filter(|r| r[1] == "24V") {
        println!("  {}", row.join(";"));
    }

    // The same serializers used by File / Save and Open; no external library on reload.
    let json = serde_json::to_vec_pretty(&p)?;
    let mut reopened: Project = serde_json::from_slice(&json)?;
    reopened.upgrade_frame();
    let after = engine::compute(&reopened);
    let same_reports = ReportKind::ALL.into_iter().all(|k| {
        reports::table(&p, &d, k).to_csv() == reports::table(&reopened, &after, k).to_csv()
    });
    println!("JSON round trip: same serialized project: {}; same six report tables: {same_reports}",
        json == serde_json::to_vec_pretty(&reopened)?);

    // Give only X1:1 the motor's location, leaving its other destination in the cabinet.
    let mut t = p.clone();
    let term = t.devices.values().find(|dev| dev.name == "X1" && t.pin_name(dev, 1) == "1").expect("demo X1:1").id;
    t.devices.get_mut(&term).unwrap().loc = "FIELD".into();
    let td = engine::compute(&t);
    let strip = t.designation(&t.devices[&term]);
    let tt = reports::terminals(&t, &td);
    let row = tt.rows.iter().find(|r| r[0] == strip && r[1] == "1").unwrap();
    println!("{strip}:1 CSV internal={:?}, external={:?}", row[3], row[4]);
    let pages = listpages::terminal_pages(&t, &td);
    let col = pages.iter().filter(|page| page.strip == strip).flat_map(|page| &page.cols).find(|c| c.number == "1").unwrap();
    println!("{strip}:1 terminal sheet internal={:?}, external={:?}", col.internal, col.external);

    // First-placement sequence used by Tool::PlaceComp, on an unassigned sheet outside fields.
    let mut fresh = Project::new("First placement");
    let sheet = fresh.add_sheet("1", "Circuit", DocType::Schematic);
    for (name, x) in [("CTR-09-24DC", 40.0), ("TB-2.5-GY", 80.0), ("TB-2.5-GY", 100.0)] {
        fresh.import_component(&library, name, 1);
        let id = fresh.create_device(name, 1).unwrap();
        let (hla, loc) = fresh.area_at(sheet, [x, 40.0]);
        fresh.init_area(id, &hla, &loc);
        let gid = fresh.device_gates(id)[0].id;
        let gate = fresh.gates.get_mut(&gid).unwrap();
        gate.sheet = Some(sheet);
        gate.x = x;
        gate.y = 40.0;
        fresh.insert_into_wires(gid);
        let dev = &fresh.devices[&id];
        let terminal = fresh.device_comp(dev).unwrap().kind == CompKind::Terminal;
        let suffix = if terminal { format!(":{}", fresh.pin_name(dev, 1)) } else { String::new() };
        println!("Component placement designation for {name}: {}{suffix}", fresh.designation(dev));
    }

    let mut changed = p.clone();
    changed.fields.retain(|_, f| f.loc != "DESK");
    println!("Remove +DESK field only: {} change(s) vs release 1.0",
        revision::compare(&changed, &p.last_release().unwrap().snapshot).len());
    let mut extended = p.clone();
    let added = extended.add_sheet("99", "Added after release", DocType::Schematic);
    println!("History index on a sheet added AFTER 1.0: {}", extended.sheet_history(extended.sheet(added).unwrap())[0][0]);

    // Optional independent inspection; never overwrite an existing directory or a working project.
    let dir = std::env::args_os().nth(1).map(PathBuf::from);
    if let Some(dir) = &dir {
        fs::create_dir(dir)?;
        fs::write(dir.join("conveyor.ohm"), json)?;
        fs::write(dir.join("conveyor.pdf"), render::export_pdf(&p, &d))?;
        fs::write(dir.join("connections.csv"), connections.to_csv())?;
        println!("Wrote the unmodified demo outputs to {}", dir.display());
    }
    quicktour::run(&library, &p, dir.as_deref())?;
    closure::run(&library, &p, dir.as_deref())?;
    Ok(())
}
