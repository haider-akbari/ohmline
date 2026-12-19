//! Boundary cases for the gap closure audit. Report actual results; don't assert a known defect.
use crate::{engine, listpages, model::*, render, reports};
use std::{fs, io, path::Path};

// Each drawn segment ends on a real pin. Unlike a branching rail, the intended from/to
// list is unambiguous: P1:X1 to P2:X1, then P2:X1 to P3:X1 (not P1:X1 to P3:X1).
fn daisy_chain(lib: &Library) -> Project {
    let mut p = Project::new("Three-lamp daisy chain");
    let sheet = p.add_sheet("1", "Connections", DocType::Schematic);
    let part = "LMP-24V-GN";
    p.import_component(lib, part, 1);
    for x in [40.0, 80.0, 120.0] {
        let device = p.create_device(part, 1).unwrap();
        let gid = p.device_gates(device)[0].id;
        let g = p.gates.get_mut(&gid).unwrap();
        (g.sheet, g.x, g.y) = (Some(sheet), x, 80.0);
    }
    for (from, to, color, size) in [(40.0, 80.0, "BK", "1.5"), (80.0, 120.0, "BU", "0.75")] {
        let ids = p.add_wire_path(sheet, &[[from, 80.0], [to, 80.0]]);
        assert_eq!(ids.len(), 1, "fixture: each conductor is one drawn segment");
        let w = p.wires.get_mut(&ids[0]).unwrap();
        (w.color, w.section) = (color.into(), size.into());
    }
    p
}

pub(super) fn run(lib: &Library, demo: &Project, dir: Option<&Path>) -> io::Result<()> {
    let mut chain = daisy_chain(lib);
    let rows = reports::wires(&chain, &engine::compute(&chain));
    println!("G24 daisy chain, expected P1–P2 (BK 1.5), P2–P3 (BU 0.75):\n{}", rows.to_csv());

    // Put all destinations of X1:1 in the same location to exercise the drawn-side
    // fallback. Change only the numbering interruption setting between the two reads.
    let mut p = demo.clone();
    p.devices.values_mut().find(|d| d.name == "M1").unwrap().loc.clear();
    for interrupt in [true, false] {
        p.settings.terminals_interrupt = interrupt;
        let d = engine::compute(&p);
        let table = reports::terminals(&p, &d);
        let row = table.rows.iter().find(|r| r[0] == "-X1" && r[1] == "1").unwrap();
        let pages = listpages::terminal_pages(&p, &d);
        let col = pages.iter().filter(|pg| pg.strip == "-X1").flat_map(|pg| &pg.cols).find(|c| c.number == "1").unwrap();
        println!("G25 same location, interrupt={interrupt}: table {:?}; sheet internal {:?}, external {:?}", &row[3..5], col.internal, col.external);
    }

    if let Some(dir) = dir {
        let (id, sheet) = (chain.alloc(), chain.sheets[0].id);
        chain.texts.insert(id, FreeText { id, sheet, x: 40.0, y: 100.0, h: 3.0, text: "2.5 mm² / 10 Ω / 25 °C / 水".into(), style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
        fs::write(dir.join("closure-chain.csv"), rows.to_csv())?;
        fs::write(dir.join("closure-chain.pdf"), render::export_pdf(&chain, &engine::compute(&chain)))?;

        // Also emit a monochrome PDF/A-1b + embedded image + translated text fixture (G19, G35, G45, G47)
        chain.translations.insert("400".into(), std::collections::BTreeMap::from([("de".into(), "Einspeisung 400V".into())]));
        chain.settings.language = "de".into();
        let tid2 = chain.alloc();
        chain.texts.insert(tid2, FreeText { id: tid2, sheet, x: 40.0, y: 110.0, h: 3.0, text: "{tid:400}".into(), style: Default::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() });
        if let Some(img) = EmbeddedImage::from_rgba(2, 2, &[220, 20, 20, 255, 20, 220, 20, 255, 20, 20, 220, 255, 255, 255, 255, 255]) {
            let iid = chain.alloc();
            chain.images.insert(iid, SheetImage { id: iid, sheet, x: 150.0, y: 80.0, w: 20.0, h: 15.0, name: "logo.png".into(), image: img, dxf: None, layer: Default::default() });
        }
        let pdf_a = render::export_pdf_sheets_with_options(
            &chain,
            &engine::compute(&chain),
            &[sheet],
            render::PdfOptions { color_mode: render::PdfColorMode::Monochrome, pdf_a: true, compress: false, ..Default::default() },
        );
        fs::write(dir.join("closure-pdfa.pdf"), pdf_a)?;
    }
    Ok(())
}
