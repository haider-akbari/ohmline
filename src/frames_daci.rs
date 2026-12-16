//! The DACI plot frames, built in: the DACI EPLAN A3 frame (FRAME.dxf) with its title block,
//! the A1 frame (DINA1) with the title strip, and the cover sheet, as laid out by the Secondary
//! Design Suite. Built once on first use (the DXF and images are compiled in).

use crate::model::*;
use std::sync::OnceLock;

const DARK: [u8; 3] = [0x00, 0x7F, 0x5F];
const MINT: [u8; 3] = [0x7F, 0xFF, 0xBF];
const TEAL: [u8; 3] = [0x00, 0x80, 0x80];
const GREY: [u8; 3] = [0x76, 0x76, 0x76];
const LINE: [u8; 3] = [0xA6, 0xA6, 0xA6];
const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
const BLACK: [u8; 3] = [0, 0, 0];

fn image(bytes: &[u8], max_w: u32) -> EmbeddedImage {
    let im = image::load_from_memory(bytes).expect("built-in frame image");
    let im = if im.width() > max_w { im.resize(max_w, max_w * im.height() / im.width(), image::imageops::FilterType::Lanczos3) } else { im };
    let rgba = im.to_rgba8();
    EmbeddedImage::from_rgba(rgba.width(), rgba.height(), rgba.as_raw()).unwrap()
}

struct B {
    scope: FrameScope,
    k: f32,
    page_h: f32,
    g: Vec<FrameGraphic>,
    t: Vec<FrameText>,
    i: Vec<FrameImage>,
}

impl B {
    fn new(scope: FrameScope, k: f32, page_h: f32) -> Self {
        B { scope, k, page_h, g: vec![], t: vec![], i: vec![] }
    }
    /// y-up suite coordinates → top-down sheet mm, scaled by k
    fn p(&self, x: f32, y: f32) -> [f32; 2] {
        [x * self.k, (self.page_h - y) * self.k]
    }
    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: [u8; 3]) {
        let (a, b) = (self.p(x0, y0), self.p(x1, y1));
        self.g.push(FrameGraphic::Line { a, b, width: w * self.k.sqrt(), style: LineStyle::Solid, color: Some(c), scope: self.scope });
    }
    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: Option<[u8; 3]>, fill: Option<[u8; 3]>) {
        let (a, b) = (self.p(x0, y1), self.p(x1, y0));
        self.g.push(FrameGraphic::Rect { a, b, width: if c.is_some() { w * self.k.sqrt() } else { 0.0 }, style: LineStyle::Solid, color: c.or(fill), fill, scope: self.scope });
    }
    /// text centred on y (suite frame convention), size = suite height
    fn tc(&mut self, x: f32, y: f32, h: f32, s: &str, a: Align, c: [u8; 3]) {
        let p = self.p(x, y);
        self.t.push(FrameText { x: p[0], y: p[1], text: s.into(), size: h * self.k, align: a, vertical: false, color: Some(c), scope: self.scope, bold: false, width: 1.0 });
    }
    fn tv(&mut self, x: f32, y: f32, h: f32, s: &str, c: [u8; 3]) {
        let p = self.p(x, y);
        self.t.push(FrameText { x: p[0], y: p[1], text: s.into(), size: h * self.k, align: Align::Left, vertical: true, color: Some(c), scope: self.scope, bold: false, width: 1.0 });
    }
    /// cover text: `bot` = baseline, `em` = font size (suite coverPage convention)
    fn te(&mut self, x: f32, bot: f32, em: f32, s: &str, a: Align, c: [u8; 3]) {
        self.tc(x, bot + 0.35 * em, em * 0.716, s, a, c);
    }
    fn teb(&mut self, x: f32, bot: f32, em: f32, s: &str, a: Align, c: [u8; 3]) {
        self.te(x, bot, em, s, a, c);
        if let Some(t) = self.t.last_mut() {
            t.bold = true;
        }
    }
    fn img(&mut self, x: f32, y: f32, w: f32, h: f32, name: &str, im: &EmbeddedImage) {
        let p = self.p(x, y + h);
        self.i.push(FrameImage { x: p[0], y: p[1], w: w * self.k, h: h * self.k, name: name.into(), image: im.clone(), scope: self.scope });
    }
}

/// The suite's cover sheet (coverPage), A3 page coordinates, scaled by k.
fn cover(b: &mut B, art: &EmbeddedImage) {
    use Align::*;
    b.rect(0.12, 0.12, 419.88, 296.88, 0.25, Some(BLACK), None);
    b.img(2.6, 2.6, 146.5, 291.7, "Cover artwork", art);
    b.line(20.6, 212.9, 45.6, 212.9, 0.5, MINT);
    b.teb(20.6, 205.8, 3.35, "{attr:Drawing set}", Left, MINT);
    b.teb(20.0, 188.6, 9.39, "{project}", Left, WHITE);
    b.teb(20.0, 154.5, 5.37, "{attr:Set title}", Left, MINT);
    b.rect(19.9, 123.5, 124.0, 138.1, 0.3, Some(MINT), None);
    b.te(23.0, 132.1, 2.68, "DRAWING NO.", Left, MINT);
    b.te(22.6, 126.1, 4.03, "{attr:Drawing number}", Left, WHITE);
    for (i, (k, v)) in [("Address", "1 Caxton House, 1 Caxton Street, Salford, M3 5AZ"), ("Tel", "0161 521 8700"), ("Email", "info@daci.co.uk"), ("Website", "www.daci.co.uk")].iter().enumerate() {
        let y = 31.3 - i as f32 * 5.73;
        b.te(20.0, y, 3.35, k, Left, MINT);
        b.te(34.6, y, 3.35, &format!(": {v}"), Left, MINT);
    }
    // header strip
    b.rect(222.0, 260.0, 258.0, 282.0, 0.0, None, Some(MINT));
    b.rect(164.0, 260.0, 402.0, 282.0, 0.3, Some(DARK), None);
    for x in [222.0, 258.0, 372.0] {
        b.line(x, 260.0, x, 282.0, 0.3, DARK);
    }
    b.te(166.3, 277.0, 2.68, "JOB NO.", Left, GREY);
    b.teb(165.9, 266.4, 8.05, "{order}", Left, DARK);
    b.te(165.9, 261.9, 2.68, "DACI NO.", Left, GREY);
    b.te(181.0, 261.9, 2.68, "{attr:DACI no.}", Left, DARK);
    b.te(224.3, 277.0, 2.68, "REVISION", Left, GREY);
    b.teb(224.9, 265.4, 8.05, "{revision}", Left, TEAL);
    b.te(260.3, 277.0, 2.68, "SUITABILITY", Left, GREY);
    b.teb(260.3, 266.4, 8.05, "{attr:Suitability}", Left, DARK);
    b.te(374.2, 277.0, 2.68, "SHEET", Left, GREY);
    b.teb(381.4, 266.4, 8.05, "{page}/{pages}", Left, DARK);
    b.te(373.8, 261.9, 2.48, "Cover Sheet", Left, GREY);
    // information panels
    let panel = |b: &mut B, x0: f32, x1: f32, vx: f32, title: &str, rows: &[(&str, &str)]| {
        b.rect(x0, 176.0, x1, 248.0, 0.25, Some(LINE), None);
        b.rect(x0, 247.2, x1, 248.4, 0.0, None, Some(DARK));
        b.teb(x0 + 3.9, 239.9, 3.35, title, Left, DARK);
        let mut y = 236.4;
        for (l, v) in rows {
            let b0 = y - 4.0;
            b.te(x0 + 3.9, b0, 2.68, l, Left, GREY);
            b.te(vx, b0, 2.68, v, Left, DARK);
            y -= 8.0;
            b.line(x0 + 4.0, y + 1.6, x1 - 4.0, y + 1.6, 0.25, LINE);
        }
    };
    panel(b, 164.0, 240.0, 193.9, "PROJECT", &[("PROJECT", "{project}"), ("DESCRIPTION", "{attr:Description}"), ("SYSTEM VOLTAGE", "{attr:System voltage}")]);
    panel(b, 244.0, 322.0, 265.9, "ICP / CUSTOMER", &[("NAME", "{attr:Client}"), ("CLIENT REF.", "{attr:Client ref.}"), ("CONTACT", "{attr:Contact}"), ("ADDRESS", "{attr:Client address}")]);
    panel(b, 326.0, 402.0, 352.9, "SITE & NETWORK", &[("SITE NAME", "{attr:Site name}"), ("SITE ADDRESS", "{attr:Site address}"), ("GRID REF.", "{attr:Grid ref.}"), ("DNO", "{attr:DNO}"), ("IDNO", "{attr:IDNO}"), ("DNO / IDNO REF.", "{attr:DNO / IDNO ref.}")]);
    // client logo box (dashed in the suite)
    let (a, c) = (b.p(248.0, 202.0), b.p(318.0, 182.0));
    // L12: its line scales with the frame like every other line (`B::rect`)
    b.g.push(FrameGraphic::Rect { a, b: c, width: 0.25 * b.k.sqrt(), style: LineStyle::Dashed, color: Some(LINE), fill: None, scope: b.scope });
    b.te(272.9, 190.4, 2.68, "CLIENT LOGO", Left, GREY);
    // revision history
    b.teb(163.9, 165.9, 3.35, "REVISION HISTORY", Left, DARK);
    b.rect(164.0, 156.0, 322.0, 164.0, 0.3, Some(LINE), Some(DARK));
    let rx = [167.2, 182.3, 198.7, 296.6, 312.8];
    for (i, t) in ["REV", "DATE", "DESCRIPTION", "DRN.", "APP."].iter().enumerate() {
        b.te(rx[i], 158.4, 2.68, t, Left, WHITE);
    }
    for y in [108.0, 116.0, 124.0, 132.0, 140.0, 148.0] {
        b.line(164.0, y, 322.0, y, 0.25, LINE);
    }
    for x in [176.0, 196.0, 294.0, 308.0] {
        b.line(x, 108.0, x, 156.0, 0.25, LINE);
    }
    for i in 0..6 {
        let y = 150.4 - i as f32 * 8.0;
        let n = i + 1;
        for (j, f) in ["index", "date", "text", "user", "approved"].iter().enumerate() {
            b.te(rx[j], y, 2.68, &format!("{{rev{n}.{f}}}"), Left, DARK);
        }
    }
    // document control
    b.rect(326.0, 98.0, 402.0, 170.0, 0.25, Some(LINE), None);
    b.rect(326.0, 169.2, 402.0, 170.4, 0.0, None, Some(DARK));
    b.teb(329.9, 162.0, 3.35, "DOCUMENT CONTROL", Left, DARK);
    for (i, (l, v)) in [("DRAWN", "{drawn_by}"), ("CHECKED", "{attr:Checked by}"), ("APPROVED", "{attr:Approved by}"), ("CREATED", "{attr:Created}"), ("LAST EDITED", "{date}"), ("REPLACEMENT OF", "{attr:Replacement of}"), ("REPLACED BY", "{attr:Replaced by}")].iter().enumerate() {
        let y = 154.4 - i as f32 * 8.0;
        b.te(329.9, y, 2.68, l, Left, GREY);
        b.te(357.8, y, 2.68, v, Left, DARK);
        b.line(330.0, y - 2.4, 398.0, y - 2.4, 0.25, LINE);
    }
    // general notes, notice, footer
    b.rect(164.0, 40.0, 402.0, 92.0, 0.25, Some(LINE), None);
    b.rect(164.0, 91.2, 402.0, 92.4, 0.0, None, Some(DARK));
    b.teb(167.9, 84.0, 3.35, "GENERAL NOTES", Left, DARK);
    b.te(167.9, 78.2, 2.68, "{notes}", Left, DARK);
    b.line(164.0, 36.0, 402.0, 36.0, 0.25, LINE);
    b.te(163.9, 29.1, 2.68, "© DACI Utilities Engineering Consultancy Limited. This document is confidential and has been prepared solely for the named client and project. It must not be copied,", Left, GREY);
    b.te(163.9, 25.7, 2.68, "reproduced or relied upon by any third party without the written consent of DACI.", Left, GREY);
    b.rect(149.5, 2.4, 210.8, 8.4, 0.0, None, Some(DARK));
    b.rect(210.7, 2.4, 418.0, 8.4, 0.0, None, Some(MINT));
    b.te(150.9, 3.5, 2.23, "Original", Left, BLACK);
    b.te(415.1, 12.4, 3.1, "1", Align::Right, BLACK);
}

/// A3 frame: the DACI EPLAN frame (FRAME.dxf) and the suite's title block fields.
fn a3(logo: &EmbeddedImage, art: &EmbeddedImage) -> FrameDef {
    use Align::*;
    let mut dg = crate::dxf::import_dxf("DACI A3 frame (FRAME.dxf)", include_str!("frames_daci/FRAME.dxf"), 1.0).expect("built-in frame DXF");
    dg.x = 0.0;
    dg.y = 0.0;
    let n = dg.natural_size();
    dg.w = n[0];
    dg.h = n[1];
    dg.scope = FrameScope::SchematicOnly;
    // template labels: the suite lifts them to 2.0 mm at least
    for t in dg.texts.iter_mut() {
        t.size = t.size.max(2.0);
    }
    let mut b = B::new(FrameScope::SchematicOnly, 1.0, 297.0);
    // page edge border, as on the cover
    b.rect(0.12, 0.12, 419.88, 296.88, 0.25, Some(BLACK), None);
    for i in 0..3 {
        let y = 14.0 - 4.0 * i as f32;
        let n = i + 1;
        b.tc(4.15, y, 2.0, &format!("{{rev{n}.index}}"), Center, BLACK);
        b.tc(14.15, y, 1.5, &format!("{{rev{n}.date}}"), Center, BLACK);
        b.tc(21.0, y, 2.0, &format!("{{rev{n}.text}}"), Left, BLACK);
        b.tc(55.0, y, 2.0, &format!("{{rev{n}.user}}"), Center, BLACK);
    }
    b.tc(86.0, 14.0, 2.0, "{date}", Center, BLACK);
    b.tc(86.0, 10.0, 2.0, "{drawn_by}", Center, BLACK);
    b.tc(86.0, 6.0, 2.0, "{attr:Approved by}", Center, BLACK);
    b.tc(118.0, 2.0, 2.0, "{attr:Replacement of}", Left, BLACK);
    b.tc(156.5, 2.0, 2.0, "{attr:Replaced by}", Left, BLACK);
    b.tc(142.0, 9.6, 2.8, "{project}", Center, BLACK);
    b.tc(142.0, 5.4, 2.0, "{attr:Site name}", Center, BLACK);
    let lh = 34.0 * logo.height as f32 / logo.width as f32;
    b.img(207.0 - 17.0, 8.0 - lh / 2.0, 34.0, lh, "DACI logo", logo);
    b.tc(265.0, 11.0, 2.8, "{title1}", Center, BLACK);
    b.tc(265.0, 5.4, 2.0, "{title2}", Center, BLACK);
    b.tc(321.0, 12.0, 3.0, "{order}", Left, BLACK);
    b.tc(321.0, 4.0, 3.0, "{attr:Drawing number}-{sheet}", Left, BLACK);
    b.tc(378.8, 14.0, 2.0, "{hla}", Left, BLACK);
    b.tc(378.8, 10.0, 2.0, "{loc}", Left, BLACK);
    b.tc(402.5, 10.0, 2.0, "SCALE", Left, BLACK);
    b.tc(418.0, 10.0, 2.0, "{attr:Scale}", Right, BLACK);
    b.tc(413.0, 6.0, 2.0, "{sheet}", Center, BLACK);
    b.tc(409.5, 2.0, 2.0, "{page}", Center, BLACK);
    b.tc(417.5, 2.0, 2.0, "{pages}", Center, BLACK);
    let mut c = B::new(FrameScope::CoverOnly, 1.0, 297.0);
    cover(&mut c, art);
    FrameDef {
        name: "DACI A3".into(),
        description: "DACI EPLAN A3 frame and cover sheet (from the Secondary Design Suite)".into(),
        paper: Paper::A3,
        columns: 10,
        rows: 6,
        title_h: 0.0,
        cells: vec![],
        strip_w: 0.0,
        cover_cells: vec![],
        graphics: [b.g, c.g].concat(),
        texts: [b.t, c.t].concat(),
        images: [b.i, c.i].concat(),
        dxf_groups: vec![dg],
        version: FRAME_VERSION,
        template: FrameTemplate::Utility,
        border: Some([5.0, 5.0, 415.0, 281.0]),
        zone_x: (0..=10).map(|i| 42.0 * i as f32).collect(),
        zone_y: (0..=6).map(|i| 5.0 + 46.0 * i as f32).collect(),
    }
}

/// A1 frame: the suite's frameA1 (DACI EPLAN DINA1 border, A3 title block mapped onto a 24 mm strip).
fn a1(logo: &EmbeddedImage, art: &EmbeddedImage) -> FrameDef {
    use Align::*;
    let mut b = B::new(FrameScope::SchematicOnly, 1.0, 594.0);
    let o = 5.0;
    let s = |b: &mut B, x0: f32, y0: f32, x1: f32, y1: f32| b.line(x0 + o, y0 + o, x1 + o, y1 + o, 0.25, BLACK);
    for q in [[0.0, 0.0, 831.0, 0.0], [831.0, 0.0, 831.0, 584.0], [831.0, 584.0, 0.0, 584.0], [0.0, 584.0, 0.0, 0.0]] {
        s(&mut b, q[0], q[1], q[2], q[3]);
    }
    for q in [[5.0, 5.0, 826.0, 5.0], [826.0, 5.0, 826.0, 579.0], [826.0, 579.0, 5.0, 579.0], [5.0, 579.0, 5.0, 5.0]] {
        s(&mut b, q[0], q[1], q[2], q[3]);
    }
    for x in [65.5, 115.5, 165.5, 215.5, 265.5, 315.5, 365.5, 415.5, 465.5, 515.5, 565.5, 615.5, 665.5, 715.5, 765.5] {
        s(&mut b, x, 0.0, x, 5.0);
        s(&mut b, x, 579.0, x, 584.0);
    }
    for y in [42.0, 92.0, 142.0, 192.0, 242.0, 292.0, 342.0, 392.0, 442.0, 492.0, 542.0] {
        s(&mut b, 0.0, y, 5.0, y);
        s(&mut b, 826.0, y, 831.0, y);
    }
    for q in [[-4.0, 143.5, 0.0, 143.5], [205.0, -4.0, 205.0, 0.0], [520.5, -4.0, 520.5, 0.0], [395.0, -4.0, 395.0, 0.0], [646.0, -4.0, 646.0, 0.0], [395.0, 584.0, 395.0, 588.0], [520.5, 584.0, 520.5, 588.0], [646.0, 584.0, 646.0, 588.0], [-4.0, 292.5, 0.0, 305.5]] {
        s(&mut b, q[0], q[1], q[2], q[3]);
    }
    s(&mut b, 21.2, 579.0, 21.2, 29.0);
    for y in [33.7, 106.4, 113.7, 187.7] {
        s(&mut b, 5.0, y, 21.2, y);
    }
    s(&mut b, 810.0, 579.0, 810.0, 29.0);
    let ax = |x: f32| 10.0 + x * 821.0 / 420.0;
    let ay = |y: f32| 10.0 + y * 1.5;
    b.line(10.0, 34.0, 831.0, 34.0, 0.25, BLACK);
    for q in [[0.0, 4.0, 184.0, 4.0], [0.0, 8.0, 100.0, 8.0], [0.0, 12.0, 100.0, 12.0], [8.303, 0.0, 8.303, 16.0], [20.0, 0.0, 20.0, 16.0], [50.0, 0.0, 50.0, 16.0], [60.0, 0.0, 60.0, 16.0], [72.0, 0.0, 72.0, 16.0], [100.0, 0.0, 100.0, 16.0], [142.0, 0.0, 142.0, 4.0], [184.0, 0.0, 184.0, 16.0], [230.0, 0.0, 230.0, 16.0], [300.0, 0.0, 300.0, 16.0], [300.0, 8.0, 420.0, 8.0], [370.0, 8.0, 370.0, 16.0], [400.0, 0.0, 400.0, 8.0], [400.0, 4.0, 420.0, 4.0], [370.0, 12.0, 420.0, 12.0]] {
        b.line(ax(q[0]), ay(q[1]), ax(q[2]), ay(q[3]), 0.25, BLACK);
    }
    // zone marks
    let xs = [5.0, 70.5, 120.5, 170.5, 220.5, 270.5, 320.5, 370.5, 420.5, 470.5, 520.5, 570.5, 620.5, 670.5, 720.5, 770.5, 836.0];
    let ys = [589.0, 547.0, 497.0, 447.0, 397.0, 347.0, 297.0, 247.0, 197.0, 147.0, 97.0, 47.0, 5.0];
    let rows = "ABCDEFGHJKLM";
    for i in 0..16 {
        let x = (xs[i] + xs[i + 1]) / 2.0;
        b.tc(x, 586.5, 2.5, &(i + 1).to_string(), Center, BLACK);
        b.tc(x, 7.5, 2.5, &(i + 1).to_string(), Center, BLACK);
    }
    for (r, l) in rows.chars().enumerate() {
        let y = (ys[r] + ys[r + 1]) / 2.0;
        b.tc(7.5, y, 2.5, &l.to_string(), Center, BLACK);
        b.tc(833.5, y, 2.5, &l.to_string(), Center, BLACK);
    }
    for (i, t) in ["We reserve all rights in this document and in the informa-", "tion contained therein. Reproduction, use or disclosure", "to third parties without express authority is strictly", "forbidden."].iter().enumerate() {
        b.tv(13.2 + i as f32 * 2.785 - 0.7, 41.1, 2.0, t, BLACK);
    }
    let l3 = |b: &mut B, x: f32, y: f32, h: f32, t: &str, a: Align| b.tc(ax(x), ay(y), h * 1.5, t, a, BLACK);
    for (x, y, t) in [(61.0, 13.8, "Date"), (61.0, 9.8, "Ed."), (61.0, 5.8, "Appr."), (61.0, 1.8, "Original"), (1.0, 1.8, "Index"), (9.0, 1.8, "Date"), (21.0, 1.8, "Description"), (51.0, 1.8, "Name"), (101.0, 1.8, "Replacement of"), (143.0, 1.8, "Replaced by"), (371.0, 13.9, "FUNC"), (371.0, 9.9, "LOCN"), (401.0, 5.8, "Page"), (401.0, 1.8, "Page")] {
        l3(&mut b, x, y, 1.63, t, Left);
    }
    l3(&mut b, 414.0, 1.8, 1.63, "/", Center);
    l3(&mut b, 101.0, 13.1, 2.26, "Project", Left);
    l3(&mut b, 301.0, 12.1, 2.26, "DACI Job No. :", Left);
    l3(&mut b, 301.0, 4.1, 2.26, "Drawing No.  :", Left);
    let v3 = |b: &mut B, x: f32, y: f32, h: f32, t: &str, a: Align| b.tc(ax(x), ay(y), h * 1.5, t, a, BLACK);
    for i in 0..3 {
        let y = 14.0 - 4.0 * i as f32;
        let n = i + 1;
        v3(&mut b, 4.15, y, 2.0, &format!("{{rev{n}.index}}"), Center);
        v3(&mut b, 14.15, y, 1.5, &format!("{{rev{n}.date}}"), Center);
        v3(&mut b, 21.0, y, 2.0, &format!("{{rev{n}.text}}"), Left);
        v3(&mut b, 55.0, y, 2.0, &format!("{{rev{n}.user}}"), Center);
    }
    v3(&mut b, 86.0, 14.0, 2.0, "{date}", Center);
    v3(&mut b, 86.0, 10.0, 2.0, "{drawn_by}", Center);
    v3(&mut b, 86.0, 6.0, 2.0, "{attr:Approved by}", Center);
    b.tc(ax(101.0) + 24.0, ay(2.0), 3.0, "{attr:Replacement of}", Left, BLACK);
    b.tc(ax(143.0) + 20.0, ay(2.0), 3.0, "{attr:Replaced by}", Left, BLACK);
    v3(&mut b, 142.0, 9.6, 2.8, "{project}", Center);
    v3(&mut b, 142.0, 5.4, 2.0, "{attr:Site name}", Center);
    let bw = (230.0 - 184.0) * 821.0 / 420.0 - 8.0;
    let sc = (bw / logo.width as f32).min(21.0 / logo.height as f32);
    let (w, h) = (logo.width as f32 * sc, logo.height as f32 * sc);
    b.img(ax(207.0) - w / 2.0, ay(8.0) - h / 2.0, w, h, "DACI logo", logo);
    v3(&mut b, 265.0, 11.0, 2.8, "{title1}", Center);
    v3(&mut b, 265.0, 5.4, 2.0, "{title2}", Center);
    b.tc(ax(301.0) + 33.0, ay(12.0), 4.5, "{order}", Left, BLACK);
    b.tc(ax(301.0) + 33.0, ay(4.0), 4.5, "{attr:Drawing number}-{sheet}", Left, BLACK);
    v3(&mut b, 378.8, 14.0, 2.0, "{hla}", Left);
    v3(&mut b, 378.8, 10.0, 2.0, "{loc}", Left);
    l3(&mut b, 402.5, 10.0, 2.0, "SCALE", Left);
    v3(&mut b, 418.0, 10.0, 2.0, "{attr:Scale}", Right);
    v3(&mut b, 413.0, 6.0, 2.0, "{sheet}", Center);
    v3(&mut b, 409.5, 2.0, 2.0, "{page}", Center);
    v3(&mut b, 417.5, 2.0, 2.0, "{pages}", Center);
    // the same cover, twice the size
    let mut c = B::new(FrameScope::CoverOnly, 841.0 / 420.0, 297.0);
    cover(&mut c, art);
    FrameDef {
        name: "DACI A1".into(),
        description: "DACI EPLAN A1 frame (DINA1) with the title strip and cover sheet of the Secondary Design Suite".into(),
        paper: Paper::A1,
        columns: 16,
        rows: 12,
        title_h: 0.0,
        cells: vec![],
        strip_w: 0.0,
        cover_cells: vec![],
        graphics: [b.g, c.g].concat(),
        texts: [b.t, c.t].concat(),
        images: [b.i, c.i].concat(),
        dxf_groups: vec![],
        version: FRAME_VERSION,
        template: FrameTemplate::Utility,
        border: Some([26.2, 10.0, 815.0, 560.0]),
        zone_x: xs.to_vec(),
        zone_y: ys.iter().map(|y| 594.0 - y).collect(),
    }
}


/// "DACI A3" and "DACI A1" (each with its cover sheet).
pub fn frames() -> Vec<FrameDef> {
    static F: OnceLock<Vec<FrameDef>> = OnceLock::new();
    F.get_or_init(|| {
        let logo = image(include_bytes!("frames_daci/DACI_LOGO.jpg"), 400);
        let art = image(include_bytes!("frames_daci/DACI_hha.png"), 360);
        vec![a3(&logo, &art), a1(&logo, &art)]
    })
    .clone()
}

#[cfg(test)]
mod tests {
    #[test]
    fn daci_frame_attributes_are_listed_and_seeded() {
        let f = super::frames().into_iter().find(|f| f.name == "DACI A3").unwrap();
        let names = crate::model::frame_attr_names(&f);
        for k in ["DACI no.", "Set title", "Drawing set", "Suitability", "Client ref."] {
            assert!(names.iter().any(|n| n == k), "{k} missing from {names:?}");
        }
        let mut p = crate::model::Project::new("t");
        p.add_frame_attributes(&f);
        assert!(p.attributes.contains_key("DACI no."));
    }

    #[test]
    fn daci_a1_zone_y_is_ascending_and_maps_rows() {
        let f = super::frames().into_iter().find(|f| f.name == "DACI A1").unwrap();
        assert!(f.zone_y.windows(2).all(|w| w[0] < w[1]), "DACI A1 zone_y must be strictly ascending, got {:?}", f.zone_y);
        assert_eq!(f.row_of(15.0), "A");
        assert_eq!(f.row_of(575.0), "M");
    }
}
