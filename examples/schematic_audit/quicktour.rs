//! Small equivalents of the motor and terminal exercises, not imported E³ training projects.
use crate::{engine, listpages, model::*, render, reports};
use std::{fs, io, path::Path};

fn place(p: &mut Project, device: Id, gate_no: u32, sheet: Id, at: [f32; 2]) -> Id {
    let id = p.device_gates(device).into_iter().find(|g| g.gate_no == gate_no).expect("fixture gate").id;
    let g = p.gates.get_mut(&id).unwrap();
    g.sheet = Some(sheet);
    g.x = at[0];
    g.y = at[1];
    p.insert_into_wires(id);
    p.touch();
    id
}

// pp. 36, 38, 50: ordinary electrical pins only. A successful autoconnect does not create a cable.
fn motor_circuit(lib: &Library) -> Project {
    let mut p = Project::new("Quick Tour motor check");
    let sheet = p.add_sheet("9", "Pumps", DocType::Schematic);
    p.sheets[0].hla = "A1".into();
    p.sheets[0].loc = "Tank1".into();
    let motor = "MOT-1.5KW-400V";
    p.import_component(lib, motor, 1);
    let mut motors = Vec::new();
    for (i, x) in [40.0, 100.0, 160.0].into_iter().enumerate() {
        let at = [x, 100.0];
        let dev = p.create_device(motor, 1).unwrap();
        let (hla, loc) = p.area_at(sheet, at);
        p.init_area(dev, &hla, &loc);
        p.devices.get_mut(&dev).unwrap().function = format!("Pump {}", i + 1);
        motors.push(place(&mut p, dev, 1, sheet, at));
    }
    let m3 = motors[2];
    let dev = &p.devices[&p.gates[&m3].device];
    println!("Third motor: {}, function {:?}", p.designation(dev), dev.function);
    p.import_component(lib, "CTR-09-24DC", 1);
    let contactor = p.create_device("CTR-09-24DC", 1).unwrap();
    p.init_area(contactor, "A1", "Tank1");
    let contacts = place(&mut p, contactor, 2, sheet, [160.0, 60.0]);
    let n = p.autoconnect(sheet, [156.0, 72.0], [180.0, 100.0], true, false);
    let d = engine::compute(&p);
    for net in &d.wirenets {
        let pin = |gate| net.pins.iter().find(|&&i| d.pins[i].gate == gate).map(|&i| reports::pin_label(&p, &d, i));
        if let (Some(from), Some(to)) = (pin(contacts), pin(m3)) {
            println!("  {from} -> {to}");
        }
    }
    println!("Vertical area autoconnect: {n} new lines");
    p
}

// pp. 130–136: an equivalent coil plus two NO contacts using local symbols, not vendor data.
fn two_contact_part(lib: &Library) {
    let mut lib = lib.clone();
    let mut part = lib.current_component("CTR-09-24DC").unwrap().clone();
    let name = "AUDIT-2NO";
    part.name = name.into();
    part.part_number = name.into();
    part.supplier = "Audit fixture".into();
    part.description = "Coil with two NO contacts".into();
    part.pins.retain(|p| !(3..=8).contains(&p.no)); // remove main power contacts
    part.pins.iter_mut().find(|p| p.no == 11).unwrap().name = "23".into();
    part.pins.iter_mut().find(|p| p.no == 12).unwrap().name = "24".into();
    part.gates.retain(|g| g.no != 2);
    part.gates[0].slaves = vec![3, 4];
    part.gates.iter_mut().find(|g| g.no == 4).unwrap().symbol = "CONTACT_NO".into();
    let version = lib.save_component_version(part);
    let mut p = Project::new("Local part check");
    p.import_component(&lib, name, version);
    let device = p.create_device(name, version).unwrap();
    let master_sheet = p.add_sheet("1", "Coil", DocType::Schematic);
    let slave_sheet = p.add_sheet("2", "Contacts", DocType::Schematic);
    let coil = place(&mut p, device, 1, master_sheet, [60.0, 60.0]);
    place(&mut p, device, 3, slave_sheet, [60.0, 60.0]);
    place(&mut p, device, 4, slave_sheet, [160.0, 60.0]);
    let mirror: Vec<_> = engine::contact_mirror(&p, &p.gates[&coil]).into_iter().map(|l| (l.kind, l.pins, l.reference)).collect();
    println!("Local part {name} v{version}: mirror {mirror:?}; BOM quantity {}", reports::bom(&p).rows[0][1]);
}

fn write_pdf(p: &Project, dir: Option<&Path>, name: &str) -> io::Result<()> {
    if let Some(dir) = dir {
        fs::write(dir.join(name), render::export_pdf(p, &engine::compute(p)))?;
    }
    Ok(())
}

fn show_page_set(p: &Project) {
    let pages = listpages::terminal_pages(p, &engine::compute(p));
    println!("Needed terminal pages: {}", pages.len());
    for s in p.sheets.iter().filter(|s| s.report == Some(ReportKind::Terminals)) {
        let body = pages.get(s.report_page as usize).map(|tp| tp.strip.as_str()).unwrap_or("<none>");
        println!("  {}: sheet title {}, strip in page body {body}", s.name, s.title);
    }
}

pub(super) fn run(lib: &Library, demo: &Project, dir: Option<&Path>) -> io::Result<()> {
    println!("\nQuick Tour equivalents (not the E³ training files):");
    write_pdf(&motor_circuit(lib), dir, "qt-motors.pdf")?;
    two_contact_part(lib);

    // p. 57: change the device property, then read two distinct report paths. This does NOT
    // simulate editing a terminal *from* a report cell; that requires an actual edit command.
    let mut p = demo.clone();
    let t = p.devices.values().find(|d| d.name == "X1" && p.pin_name(d, 1) == "1").expect("fixture -X1:1").id;
    for number in ["21", "19"] {
        for v in p.devices.get_mut(&t).unwrap().pin_names.values_mut() {
            *v = number.into();
        }
        p.touch();
        let d = engine::compute(&p);
        let csv: Vec<_> = reports::terminals(&p, &d).rows.into_iter().filter(|r| r[0] == "-X1").map(|r| r[1].clone()).collect();
        let cols: Vec<_> = listpages::terminal_pages(&p, &d).into_iter().filter(|tp| tp.strip == "-X1")
            .flat_map(|tp| tp.cols.into_iter().map(|c| c.number)).collect();
        println!("Set -X1 terminal number {number}: table {csv:?}, sheet columns {cols:?}");
    }
    write_pdf(&p, dir, "qt-renamed.pdf")?;

    // Same page's promise about adding terminals. Cross the 40-column page boundary of X1,
    // while X2 already owns a report sheet. Use a separate copy with the original numbering.
    let mut p = demo.clone();
    let sheet = p.add_sheet("3", "Additional terminals", DocType::Schematic);
    for i in 0..38 {
        let dev = p.add_terminal("TB-2.5-GY", 1, "X1", "", "").unwrap();
        place(&mut p, dev, 1, sheet, [28.0 + 20.0 * (i % 10) as f32, 32.0 + 24.0 * (i / 10) as f32]);
    }
    println!("Raw model after growing -X1 from 3 to 41 (bypasses App::refresh):");
    show_page_set(&p);
    write_pdf(&p, dir, "qt-before-update.pdf")?;
    let d = engine::compute(&p);
    // Reports are regenerated on demand: the lists are only marked out of date until then.
    let mut auto = p.clone();
    println!("Out of date: {:?}", reports::stale_reports(&auto, &d));
    reports::regenerate_reports(&mut auto, &[]); // Tools → Regenerate Reports
    println!("After Regenerate Reports:");
    show_page_set(&auto);
    write_pdf(&auto, dir, "qt-auto-refresh.pdf")?;
    reports::update_report_sheets(&mut p, &d, ReportKind::Terminals);
    println!("After updating the terminal plan:");
    show_page_set(&p);
    write_pdf(&p, dir, "qt-after-update.pdf")
}
