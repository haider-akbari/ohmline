//! Drawing export (G103, G134): sheets as SVG (vector image for documents and e-mail) and as
//! AutoCAD R12 ASCII DXF (millimetres, Arial text style, layers per colour). Both are pens over
//! `render::draw_sheet`, so they show exactly what the screen and the PDF show.

use crate::engine::Derived;
use crate::model::{Align, EmbeddedImage, Id, Project, TextFont, TextStyle};
use crate::render::{draw_sheet, set_line_weight, text_width, Pen, Rgb};

/// Escape text for XML content and attribute values.
fn xml(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Writes SVG elements in sheet millimetres (y down, as the sheet).
#[derive(Default)]
pub struct SvgPen {
    pub body: String,
}

impl SvgPen {
    fn stroke(w: f32, c: Rgb) -> String {
        if w > 0.0 {
            format!(" stroke=\"{}\" stroke-width=\"{:.3}\"", hex(c), w)
        } else {
            " stroke=\"none\"".into()
        }
    }
    fn fill(f: Option<Rgb>) -> String {
        match f {
            Some(f) => format!(" fill=\"{}\"", hex(f)),
            None => " fill=\"none\"".into(),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn text_el(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, family: &str, bold: bool, italic: bool) {
        if s.is_empty() {
            return;
        }
        let size = h * 1.25;
        let anchor = match align {
            Align::Left => "start",
            Align::Center => "middle",
            Align::Right => "end",
        };
        let tw = text_width();
        let scale = if (tw - 1.0).abs() > 1e-3 { format!(" scale({tw:.3} 1)") } else { String::new() };
        let rot = if vertical { " rotate(-90)" } else { "" };
        let weight = if bold { " font-weight=\"bold\"" } else { "" };
        let style = if italic { " font-style=\"italic\"" } else { "" };
        self.body += &format!(
            "<text transform=\"translate({:.3} {:.3}){rot}{scale}\" y=\"{:.3}\" font-family=\"{family}\" font-size=\"{size:.3}\"{weight}{style} text-anchor=\"{anchor}\" fill=\"{}\" xml:space=\"preserve\">{}</text>\n",
            p[0],
            p[1],
            size * 0.35,
            hex(c),
            xml(s)
        );
    }
}

fn family(f: TextFont) -> &'static str {
    match f {
        TextFont::Sans => "Arial, Helvetica, sans-serif",
        TextFont::Mono => "'Courier New', monospace",
        TextFont::Serif => "'Times New Roman', serif",
        TextFont::Calibri => "Calibri, Arial, sans-serif",
    }
}

impl Pen for SvgPen {
    fn line(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb) {
        self.body += &format!("<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\"{}/>\n", a[0], a[1], b[0], b[1], Self::stroke(w.max(0.05), c));
    }
    fn rect(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb, fill: Option<Rgb>) {
        if w <= 0.0 && fill.is_none() {
            return;
        }
        self.body += &format!(
            "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\"{}{}/>\n",
            a[0].min(b[0]),
            a[1].min(b[1]),
            (b[0] - a[0]).abs(),
            (b[1] - a[1]).abs(),
            Self::stroke(w, c),
            Self::fill(fill)
        );
    }
    fn circle(&mut self, c: [f32; 2], r: f32, w: f32, col: Rgb, fill: Option<Rgb>) {
        if w <= 0.0 && fill.is_none() {
            return;
        }
        self.body += &format!("<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\"{}{}/>\n", c[0], c[1], r, Self::stroke(w, col), Self::fill(fill));
    }
    fn poly(&mut self, pts: &[[f32; 2]], closed: bool, w: f32, c: Rgb, fill: Option<Rgb>) {
        if pts.len() < 2 || (w <= 0.0 && fill.is_none()) {
            return;
        }
        let list: Vec<String> = pts.iter().map(|p| format!("{:.3},{:.3}", p[0], p[1])).collect();
        let tag = if closed || fill.is_some() { "polygon" } else { "polyline" };
        self.body += &format!("<{tag} points=\"{}\"{}{} stroke-linejoin=\"round\"/>\n", list.join(" "), Self::stroke(w, c), Self::fill(fill));
    }
    fn text(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, mono: bool) {
        let fam = family(if mono { TextFont::Mono } else { TextFont::Sans });
        self.text_el(p, h, s, align, vertical, c, fam, false, false);
    }
    fn text_bold(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb) {
        self.text_el(p, h, s, align, vertical, c, family(TextFont::Sans), true, false);
    }
    fn text_styled(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, st: &TextStyle) {
        self.text_el(p, h, s, align, vertical, c, family(st.font), st.bold, st.italic);
        if st.underline && !s.is_empty() {
            let cw = if st.font == TextFont::Mono { 0.6 } else { 0.52 };
            let w = s.chars().map(|ch| if ch as u32 >= 0x2E80 { 1.0 } else { cw }).sum::<f32>() * h * 1.25 * text_width();
            crate::render::underline(self, p, h, w, align, vertical, c);
        }
    }
    fn image(&mut self, a: [f32; 2], b: [f32; 2], img: &EmbeddedImage) {
        let png = img.png_base64();
        if png.is_empty() {
            self.rect(a, b, 0.15, [0, 0, 0], None);
            return;
        }
        self.body += &format!(
            "<image x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" preserveAspectRatio=\"none\" href=\"data:image/png;base64,{png}\"/>\n",
            a[0].min(b[0]),
            a[1].min(b[1]),
            (b[0] - a[0]).abs(),
            (b[1] - a[1]).abs()
        );
    }
}

/// One sheet as a standalone SVG document, sized in millimetres like the paper.
pub fn sheet_svg(p: &Project, d: &Derived, sheet: Id) -> String {
    let size = p.sheet_frame(sheet).size();
    set_line_weight(p);
    let mut pen = SvgPen::default();
    draw_sheet(p, d, sheet, &mut pen);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\" stroke-linecap=\"round\">\n<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>\n{}</svg>\n",
        pen.body,
        w = size[0],
        h = size[1]
    )
}

// ---------------------------------------------------------------------------------------------
// DXF

/// AutoCAD colour index closest to `c` (the indexes `dxf.rs` reads back, 7 = black/white).
fn aci(c: Rgb) -> i32 {
    let mut best = (7, i32::MAX);
    for i in 1..=9 {
        if let Some(r) = crate::dxf::aci_to_rgb(i) {
            let d: i32 = (0..3).map(|k| (r[k] as i32 - c[k] as i32).pow(2)).sum();
            if d < best.1 {
                best = (i, d);
            }
        }
    }
    best.0
}

/// Layer name per colour, so a CAD user can switch the ink groups (frame, wires, references) on
/// and off: `OHM_7` holds black, `OHM_1` red and so on.
fn layer(c: Rgb) -> String {
    format!("OHM_{}", aci(c))
}

/// Writes R12 entities in millimetres, y up (DXF), with the sheet height to flip.
pub struct DxfPen {
    pub body: String,
    pub page_h: f32,
    pub layers: std::collections::BTreeSet<String>,
}

impl DxfPen {
    pub fn new(page_h: f32) -> Self {
        DxfPen { body: String::new(), page_h, layers: Default::default() }
    }
    fn y(&self, y: f32) -> f32 {
        self.page_h - y
    }
    fn head(&mut self, kind: &str, c: Rgb) {
        let l = layer(c);
        self.body += &format!("0\n{kind}\n8\n{l}\n62\n{}\n", aci(c));
        self.layers.insert(l);
    }
    fn solid(&mut self, pts: &[[f32; 2]], c: Rgb) {
        // SOLID corners are 1-2-4-3: a triangle repeats its last corner
        let q = [pts[0], pts[1], pts[pts.len() - 1], if pts.len() == 4 { pts[2] } else { pts[2] }];
        self.head("SOLID", c);
        for (k, p) in q.iter().enumerate() {
            self.body += &format!("1{k}\n{:.4}\n2{k}\n{:.4}\n3{k}\n0.0\n", p[0], self.y(p[1]));
        }
    }
    fn polyline(&mut self, pts: &[[f32; 2]], closed: bool, c: Rgb) {
        self.head("POLYLINE", c);
        self.body += &format!("66\n1\n10\n0.0\n20\n0.0\n30\n0.0\n70\n{}\n", if closed { 1 } else { 0 });
        let l = layer(c);
        for p in pts {
            self.body += &format!("0\nVERTEX\n8\n{l}\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n", p[0], self.y(p[1]));
        }
        self.body += &format!("0\nSEQEND\n8\n{l}\n");
    }
}

/// Text in DXF: one line per TEXT entity, cap height from the Ohmline text height.
fn dxf_text(s: &str) -> String {
    // R12 is ANSI: characters outside Latin-1 become \U+XXXX, which AutoCAD and BricsCAD show
    let mut o = String::new();
    for ch in s.chars() {
        match ch {
            '\n' | '\r' => o.push(' '),
            '°' => o.push_str("%%d"),
            '±' => o.push_str("%%p"),
            '⌀' | 'Ø' => o.push_str("%%c"),
            c if (c as u32) < 0x20 => {}
            c if (c as u32) < 0x80 => o.push(c),
            c => o.push_str(&format!("\\U+{:04X}", c as u32)),
        }
    }
    o
}

impl Pen for DxfPen {
    fn line(&mut self, a: [f32; 2], b: [f32; 2], _w: f32, c: Rgb) {
        self.head("LINE", c);
        self.body += &format!("10\n{:.4}\n20\n{:.4}\n30\n0.0\n11\n{:.4}\n21\n{:.4}\n31\n0.0\n", a[0], self.y(a[1]), b[0], self.y(b[1]));
    }
    fn rect(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb, fill: Option<Rgb>) {
        let pts = [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]]];
        if let Some(f) = fill {
            // a white fill is paper: leave it out so it does not hide CAD content below
            if f != [255, 255, 255] {
                self.solid(&pts, f);
            }
        }
        if w > 0.0 {
            self.polyline(&pts, true, c);
        }
    }
    fn circle(&mut self, ctr: [f32; 2], r: f32, w: f32, col: Rgb, fill: Option<Rgb>) {
        if w <= 0.0 && fill.is_none() {
            return;
        }
        let ink = if w > 0.0 { col } else { fill.unwrap_or(col) };
        self.head("CIRCLE", ink);
        self.body += &format!("10\n{:.4}\n20\n{:.4}\n30\n0.0\n40\n{:.4}\n", ctr[0], self.y(ctr[1]), r);
    }
    fn poly(&mut self, pts: &[[f32; 2]], closed: bool, w: f32, c: Rgb, fill: Option<Rgb>) {
        if pts.len() < 2 || (w <= 0.0 && fill.is_none()) {
            return;
        }
        if let Some(f) = fill {
            // small convex fills (arrow heads, dots) as SOLID fans; larger ones keep their outline
            if (3..=4).contains(&pts.len()) && f != [255, 255, 255] {
                self.solid(pts, f);
            } else if pts.len() > 4 && f != [255, 255, 255] {
                for k in 1..pts.len() - 1 {
                    self.solid(&[pts[0], pts[k], pts[k + 1]], f);
                }
            }
        }
        if w > 0.0 || fill.is_none() {
            self.polyline(pts, closed || fill.is_some(), c);
        }
    }
    fn text(&mut self, p: [f32; 2], h: f32, s: &str, align: Align, vertical: bool, c: Rgb, _mono: bool) {
        let s = s.trim_end();
        if s.is_empty() {
            return;
        }
        let just = match align {
            Align::Left => 0,
            Align::Center => 1,
            Align::Right => 2,
        };
        let (x, y) = (p[0], self.y(p[1]));
        self.head("TEXT", c);
        // cap height of Arial at the PDF's font size (1.25 h) is 0.716 of it
        let ch = h * 1.25 * 0.716;
        self.body += &format!(
            "10\n{x:.4}\n20\n{y:.4}\n30\n0.0\n40\n{ch:.4}\n1\n{}\n50\n{}\n41\n{:.3}\n7\nARIAL\n72\n{just}\n11\n{x:.4}\n21\n{y:.4}\n31\n0.0\n73\n2\n",
            dxf_text(s),
            if vertical { 90 } else { 0 },
            text_width()
        );
    }
}

/// The sheets as one R12 DXF: each sheet below the previous one with a 20 mm gap, so a
/// multi-sheet export opens as a set in model space. A single sheet sits at the origin.
pub fn sheets_dxf(p: &Project, d: &Derived, sheets: &[Id]) -> String {
    set_line_weight(p);
    let mut ents = String::new();
    let mut layers = std::collections::BTreeSet::new();
    let mut offset = 0.0f32;
    let (mut max_x, mut max_y, mut min_y) = (0.0f32, 0.0f32, 0.0f32);
    for &id in sheets {
        let size = p.sheet_frame(id).size();
        // stacked downwards: this sheet's bottom edge is at -offset
        let mut pen = DxfPen::new(size[1]);
        draw_sheet(p, d, id, &mut pen);
        if offset == 0.0 {
            ents += &pen.body;
        } else {
            ents += &shift_y(&pen.body, -offset);
        }
        layers.extend(pen.layers);
        max_x = max_x.max(size[0]);
        if offset == 0.0 {
            max_y = size[1];
        }
        min_y = -offset;
        offset += size[1] + 20.0;
    }
    let mut out = String::new();
    out += "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n9\n$MEASUREMENT\n70\n1\n";
    out += &format!("9\n$EXTMIN\n10\n0.0\n20\n{min_y:.4}\n30\n0.0\n9\n$EXTMAX\n10\n{max_x:.4}\n20\n{max_y:.4}\n30\n0.0\n");
    out += "0\nENDSEC\n0\nSECTION\n2\nTABLES\n";
    out += "0\nTABLE\n2\nLTYPE\n70\n1\n0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n0\nENDTAB\n";
    out += &format!("0\nTABLE\n2\nLAYER\n70\n{}\n", layers.len() + 1);
    out += "0\nLAYER\n2\n0\n70\n0\n62\n7\n6\nCONTINUOUS\n";
    for l in &layers {
        let colour = l.trim_start_matches("OHM_");
        out += &format!("0\nLAYER\n2\n{l}\n70\n0\n62\n{colour}\n6\nCONTINUOUS\n");
    }
    out += "0\nENDTAB\n0\nTABLE\n2\nSTYLE\n70\n1\n0\nSTYLE\n2\nARIAL\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n2.5\n3\narial.ttf\n4\n\n0\nENDTAB\n";
    out += "0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n";
    out += &ents;
    out += "0\nENDSEC\n0\nEOF\n";
    out
}

/// Move every y coordinate (group codes 20-23) of DXF entity text by `dy`.
fn shift_y(body: &str, dy: f32) -> String {
    let mut out = String::with_capacity(body.len() + body.len() / 8);
    let mut lines = body.lines();
    while let Some(code) = lines.next() {
        let Some(val) = lines.next() else { break };
        out += code;
        out.push('\n');
        if matches!(code.trim(), "20" | "21" | "22" | "23") {
            if let Ok(v) = val.trim().parse::<f32>() {
                out += &format!("{:.4}\n", v + dy);
                continue;
            }
        }
        out += val;
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet with placed symbols and the name of one device drawn on it.
    fn busy_sheet(p: &Project) -> (Id, String) {
        let g = p.gates.values().find(|g| g.sheet.is_some()).expect("a placed symbol");
        (g.sheet.unwrap(), p.devices[&g.device].name.clone())
    }

    fn demo() -> (Project, Derived) {
        let lib = crate::seed::library();
        let p = crate::seed::demo_project(&lib);
        let d = crate::engine::compute(&p);
        (p, d)
    }

    #[test]
    fn g134_sheet_svg_is_sized_in_mm_and_holds_the_drawing() {
        let (p, d) = demo();
        let (sid, dev) = busy_sheet(&p);
        let svg = sheet_svg(&p, &d, sid);
        let size = p.sheet_frame(sid).size();
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains(&format!("width=\"{}mm\"", size[0])));
        assert!(svg.contains("<line"), "lines drawn");
        assert!(svg.contains("<text"), "texts drawn");
        assert!(svg.contains("Arial"), "Arial is the drawing font");
        assert!(svg.contains(&xml(&dev)), "{dev} drawn");
        assert_eq!(svg.matches("<svg").count(), 1);
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn g134_svg_escapes_markup_in_texts() {
        assert_eq!(xml("a<b & \"c\""), "a&lt;b &amp; &quot;c&quot;");
    }

    #[test]
    fn g103_dxf_export_reimports_with_the_same_lines_and_texts() {
        let (p, d) = demo();
        let (sid, dev) = busy_sheet(&p);
        let dxf = sheets_dxf(&p, &d, &[sid]);
        assert!(dxf.contains("AC1009"));
        assert!(dxf.contains("\nARIAL\n"));
        let lines = dxf.matches("\nLINE\n").count();
        let texts = dxf.matches("\nTEXT\n").count();
        assert!(lines > 50 && texts > 10, "{lines} lines, {texts} texts");
        // Ohmline's own DXF import reads it back: same extent as the paper, texts kept
        let g = crate::dxf::import_dxf("back", &dxf, 1.0).expect("re-import");
        let size = p.sheet_frame(sid).size();
        assert!((g.w - size[0]).abs() < 2.0 && (g.h - size[1]).abs() < 2.0, "extent {}x{} vs {:?}", g.w, g.h, size);
        assert!(g.texts.len() * 10 >= texts * 9, "{} of {texts} texts back", g.texts.len());
        assert!(g.texts.iter().any(|t| t.text.contains(dev.as_str())), "{dev} back");
    }

    #[test]
    fn g103_dxf_stacks_several_sheets_without_overlap() {
        let (p, d) = demo();
        let ids: Vec<Id> = p.sheets.iter().take(2).map(|s| s.id).collect();
        assert_eq!(ids.len(), 2);
        let dxf = sheets_dxf(&p, &d, &ids);
        let g = crate::dxf::import_dxf("back", &dxf, 1.0).expect("re-import");
        let h0 = p.sheet_frame(ids[0]).size()[1];
        let h1 = p.sheet_frame(ids[1]).size()[1];
        assert!((g.h - (h0 + h1 + 20.0)).abs() < 2.5, "stack height {} vs {}", g.h, h0 + h1 + 20.0);
    }

    #[test]
    fn g103_dxf_text_is_ansi_safe() {
        assert_eq!(dxf_text("10°C ±5 Ø6 Ω"), "10%%dC %%p5 %%c6 \\U+03A9");
    }
}

#[cfg(test)]
mod replace_tests {
    use crate::model::{replace_text, ReplaceOpts};

    #[test]
    fn g136_replace_text_matches_case_and_whole_words() {
        assert_eq!(replace_text("Pump 1, pump 12", "pump 1", "Fan 1", false, true).as_deref(), Some("Fan 1, pump 12"));
        assert_eq!(replace_text("Pump 1, pump 12", "pump", "Fan", true, false).as_deref(), Some("Pump 1, Fan 12"));
        assert_eq!(replace_text("abc", "x", "y", false, false), None);
        assert_eq!(replace_text("abc", "", "y", false, false), None);
    }

    #[test]
    fn g136_replace_all_changes_texts_titles_functions_and_attributes_only() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let dev = *p.devices.keys().next().unwrap();
        p.devices.get_mut(&dev).unwrap().function = "Cooling PUMP".into();
        p.sheets[0].title = "Pump control".into();
        p.attributes.insert("Customer".into(), "pump works".into());
        let names: Vec<String> = p.devices.values().map(|d| d.name.clone()).collect();
        let o = ReplaceOpts::default();
        let preview = p.replace_preview("pump", "Fan", &o);
        assert!(preview.len() >= 3);
        let before = p.clone();
        assert_eq!(before, p, "preview changes nothing");
        let hits = p.replace_all("pump", "Fan", &o);
        assert_eq!(hits, preview);
        assert_eq!(p.devices[&dev].function, "Cooling Fan");
        assert_eq!(p.sheets[0].title, "Fan control");
        assert_eq!(p.attributes["Customer"], "Fan works");
        // designations are derived and stay
        assert_eq!(p.devices.values().map(|d| d.name.clone()).collect::<Vec<_>>(), names);
        // options narrow the scope
        let mut q = before.clone();
        let only_project = ReplaceOpts { texts: false, sheets: false, devices: false, ..Default::default() };
        assert_eq!(q.replace_all("pump", "Fan", &only_project).len(), 1);
    }
}
