//! Import an E³ project (`.e3s`) and write it as an Ohmline project and a PDF:
//! `cargo run --example e3s_import -- <file.e3s> <out-dir>`.
#![allow(dead_code)]

#[path = "../src/frames_daci.rs"] mod frames_daci;
#[path = "../src/dxf.rs"] mod dxf;
#[path = "../src/e3s.rs"] mod e3s;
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let (src, out) = (args.get(1).ok_or("usage: e3s_import <file.e3s> <out-dir>")?, std::path::PathBuf::from(args.get(2).map(|s| s.as_str()).unwrap_or(".")));
    let bytes = std::fs::read(src)?;
    let db = e3s::Db::parse(&bytes)?;
    println!("records {}", db.len());
    let (p, sum) = e3s::import(src, &bytes, seed::library())?;
    println!("{sum:?}");
    let d = engine::compute(&p);
    println!("potentials {}", d.potentials.len());
    std::fs::create_dir_all(&out)?;
    std::fs::write(out.join("import.ohm"), serde_json::to_string(&p)?)?;
    std::fs::write(out.join("import.pdf"), render::export_pdf(&p, &d))?;
    Ok(())
}
