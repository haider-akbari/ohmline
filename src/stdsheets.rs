//! Standard sheets of the DACI project templates (G57): the general explanations every
//! control and protection panel set carries (designation system, graphical symbols, general
//! notes), drawn as plain texts, shapes and symbol graphics, so they hold no devices and do
//! not reach the lists. Laid out for the A3 drawing area and scaled to the frame they go on.

use crate::model::*;

/// Drawing area the sheets are laid out for (DACI A3: inside the border, above the title block).
const AREA: [f32; 2] = [410.0, 276.0];
const GREY: [u8; 3] = [228, 228, 228];
const TH: f32 = 2.5;

/// Draws on one sheet in A3 millimetres from the top-left of the drawing area, scaled by `k`.
struct B<'a> {
    p: &'a mut Project,
    sheet: Id,
    o: [f32; 2],
    k: f32,
    /// text height of tables and paragraphs
    th: f32,
}

impl<'a> B<'a> {
    fn new(p: &'a mut Project, sheet: Id) -> Self {
        let f = p.sheet_frame(sheet);
        let lo = f.area_lo();
        let hi = [f.frame_hi()[0], f.title_y()];
        let k = ((hi[0] - lo[0]) / AREA[0]).min((hi[1] - lo[1]) / AREA[1]).max(0.2);
        B { p, sheet, o: lo, k, th: TH }
    }
    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        [self.o[0] + x * self.k, self.o[1] + y * self.k]
    }
    fn text_styled(&mut self, x: f32, y: f32, h: f32, s: &str, bold: bool, align: Align) {
        let id = self.p.alloc();
        let a = self.at(x, y);
        let style = TextStyle { bold, align, ..Default::default() };
        let t = FreeText { id, sheet: self.sheet, x: a[0], y: a[1], h: h * self.k, text: s.into(), style, w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() };
        self.p.texts.insert(id, t);
    }
    fn text(&mut self, x: f32, y: f32, s: &str) {
        self.text_styled(x, y, self.th, s, false, Align::Left);
    }
    fn bold(&mut self, x: f32, y: f32, h: f32, s: &str) {
        self.text_styled(x, y, h, s, true, Align::Left);
    }
    /// Text wrapped in a box `w` wide.
    fn para(&mut self, x: f32, y: f32, w: f32, s: &str) {
        let id = self.p.alloc();
        let a = self.at(x, y);
        let t = FreeText { id, sheet: self.sheet, x: a[0], y: a[1], h: self.th * self.k, text: s.into(), style: TextStyle::default(), w: w * self.k, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() };
        self.p.texts.insert(id, t);
    }
    fn shape(&mut self, kind: ShapeKind, a: [f32; 2], b: [f32; 2], width: f32, fill: Option<[u8; 3]>) {
        let id = self.p.alloc();
        let pts = vec![self.at(a[0], a[1]), self.at(b[0], b[1])];
        let style = ShapeStyle { width, fill, ..Default::default() };
        self.p.shapes.insert(id, SheetShape { id, sheet: self.sheet, kind, pts, style, layer: Default::default() });
    }
    fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32) {
        self.shape(ShapeKind::Line, a, b, width, None);
    }
    fn rect(&mut self, a: [f32; 2], b: [f32; 2], width: f32, fill: Option<[u8; 3]>) {
        self.shape(ShapeKind::Rect, a, b, width, fill);
    }
    /// Sheet heading with a rule under it.
    fn heading(&mut self, s: &str) {
        self.bold(8.0, 9.0, 5.0, s);
        self.line([8.0, 15.0], [402.0, 15.0], 0.5);
    }
    /// A table: heading row on grey, grid, one text per cell. Returns the y under it.
    fn table(&mut self, x: f32, y: f32, row_h: f32, cols: &[(f32, &str)], rows: &[Vec<String>]) -> f32 {
        let w: f32 = cols.iter().map(|c| c.0).sum();
        let n = rows.len() as f32 + 1.0;
        self.rect([x, y], [x + w, y + row_h], 0.0, Some(GREY));
        self.rect([x, y], [x + w, y + n * row_h], 0.35, None);
        for i in 1..=rows.len() {
            let yy = y + i as f32 * row_h;
            self.line([x, yy], [x + w, yy], if i == 1 { 0.35 } else { 0.18 });
        }
        let mut cx = x;
        for (i, (cw, head)) in cols.iter().enumerate() {
            if i > 0 {
                self.line([cx, y], [cx, y + n * row_h], 0.18);
            }
            self.bold(cx + 1.5, y + row_h / 2.0, self.th, head);
            for (r, row) in rows.iter().enumerate() {
                if let Some(s) = row.get(i).filter(|s| !s.is_empty()) {
                    self.text(cx + 1.5, y + (r as f32 + 1.5) * row_h, s);
                }
            }
            cx += cw;
        }
        y + n * row_h
    }
    /// The graphics of library symbol `name`, fitted into a `w` × `h` cell centred on (cx, cy).
    fn symbol(&mut self, sym: &SymbolDef, cx: f32, cy: f32, w: f32, h: f32) {
        let Some(mut dg) = symbol_group(sym) else { return };
        let nat = dg.natural_size();
        let s = (w / nat[0]).min(h / nat[1]).min(1.0) * self.k;
        let (gw, gh) = (nat[0] * s, nat[1] * s);
        let c = self.at(cx, cy);
        let id = self.p.alloc();
        (dg.x, dg.y, dg.w, dg.h) = (c[0] - gw / 2.0, c[1] - gh / 2.0, gw, gh);
        let im = SheetImage { id, sheet: self.sheet, x: dg.x, y: dg.y, w: gw, h: gh, name: sym.description.clone(), image: EmbeddedImage::empty(), dxf: Some(dg), layer: Default::default() };
        self.p.images.insert(id, im);
    }
}

/// A symbol's graphics as a vector group with its own origin at the top-left (no pins, no
/// device texts): what the legend shows.
pub fn symbol_group(sym: &SymbolDef) -> Option<DxfGroup> {
    let lw = 0.25;
    let solid = LineStyle::Solid;
    let ink = Some([0, 0, 0]);
    let fill = |f: bool| if f { ink } else { None };
    let mut graphics = vec![];
    let mut texts = vec![];
    for g in &sym.graphics {
        match g {
            Graphic::Line { a, b } => graphics.push(FrameGraphic::Line { a: *a, b: *b, width: lw, style: solid, color: ink, scope: FrameScope::All }),
            Graphic::Dashed { a, b } => graphics.push(FrameGraphic::Line { a: *a, b: *b, width: lw * 0.7, style: LineStyle::Dashed, color: ink, scope: FrameScope::All }),
            Graphic::Rect { a, b, fill: f } => graphics.push(FrameGraphic::Rect { a: *a, b: *b, width: lw, style: solid, color: ink, fill: fill(*f), scope: FrameScope::All }),
            Graphic::Circle { c, r, fill: f } => graphics.push(FrameGraphic::Circle { c: *c, r: *r, width: lw, style: solid, color: ink, fill: fill(*f), scope: FrameScope::All }),
            Graphic::Poly { pts, closed, fill: f } => graphics.push(FrameGraphic::Poly { pts: pts.clone(), closed: *closed, width: lw, style: solid, color: ink, fill: fill(*f), scope: FrameScope::All }),
            Graphic::Path { pts, closed, line, color, fill } => graphics.push(FrameGraphic::Poly { pts: pts.clone(), closed: *closed, width: lw, style: *line, color: color.or(ink), fill: *fill, scope: FrameScope::All }),
            Graphic::Label { p, h, text, align, vertical } => texts.push(FrameText { x: p[0], y: p[1], text: text.clone(), size: *h, align: *align, vertical: *vertical, color: ink, scope: FrameScope::All, bold: false, width: 1.0 }),
        }
    }
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    for g in &graphics {
        let (a, b) = g.bounds();
        lo = [lo[0].min(a[0]), lo[1].min(a[1])];
        hi = [hi[0].max(b[0]), hi[1].max(b[1])];
    }
    for t in &texts {
        lo = [lo[0].min(t.x - t.size), lo[1].min(t.y - t.size)];
        hi = [hi[0].max(t.x + t.size), hi[1].max(t.y + t.size)];
    }
    if !lo[0].is_finite() {
        return None;
    }
    // a little margin so lines on the edge are not cut by the natural size
    let pad = 0.3;
    for g in graphics.iter_mut() {
        g.translate(pad - lo[0], pad - lo[1]);
    }
    for t in texts.iter_mut() {
        t.x += pad - lo[0];
        t.y += pad - lo[1];
    }
    let (w, h) = (hi[0] - lo[0] + 2.0 * pad, hi[1] - lo[1] + 2.0 * pad);
    // a corner point so the natural size keeps the right and bottom margin
    graphics.push(FrameGraphic::Line { a: [w, h], b: [w, h], width: 0.0, style: solid, color: Some([255, 255, 255]), scope: FrameScope::All });
    Some(DxfGroup { name: sym.name.clone(), x: 0.0, y: 0.0, w, h, scope: FrameScope::All, graphics, texts })
}

fn rows(v: &[(&str, &str)]) -> Vec<Vec<String>> {
    v.iter().map(|(a, b)| vec![a.to_string(), b.to_string()]).collect()
}

/// Kinds of document: the letter that starts a sheet's document designation.
pub const DOC_KINDS: [(&str, &str); 7] = [
    ("A", "Cover sheet, list of documents"),
    ("B", "General explanations, overview diagrams"),
    ("S", "Circuit diagrams"),
    ("T", "Lists of equipment"),
    ("U", "Arrangement drawings"),
    ("V", "Terminal diagrams"),
    ("X", "Interconnection diagrams, cable lists"),
];

const PLANT: [(&str, &str); 5] = [
    ("=B", "Switchgear above 420 kV"),
    ("=C", "Switchgear 380 kV to 420 kV"),
    ("=D", "Switchgear 220 kV to below 380 kV"),
    ("=E", "Switchgear 110 kV to below 220 kV"),
    ("=F", "Switchgear 60 kV to below 110 kV"),
];

const LOCATION: [(&str, &str); 4] = [
    ("+S1", "Local control cubicle"),
    ("+S2", "Circuit-breaker control cubicle"),
    ("+S3", "Current / voltage transformer box"),
    ("+R1", "Protection cubicle"),
];

/// Device letters: the kind of equipment in a device designation.
pub const DEVICE_LETTERS: [(&str, &str); 19] = [
    ("-A", "Assemblies, units"),
    ("-C", "Capacitors"),
    ("-E", "Lighting, heating, miscellaneous"),
    ("-F", "Protection devices (MCBs, fuses, relays)"),
    ("-G", "Generators, power supplies"),
    ("-H", "Signalling and alarm units"),
    ("-K", "Relays, contactors"),
    ("-L", "Inductors, reactors"),
    ("-M", "Motors"),
    ("-N", "Amplifiers, controllers"),
    ("-P", "Measuring and test equipment"),
    ("-Q", "Power switching devices"),
    ("-R", "Resistors, heaters"),
    ("-S", "Switches, selectors"),
    ("-T", "Transformers"),
    ("-U", "Converters"),
    ("-V", "Semiconductors"),
    ("-X", "Terminals, plugs, sockets"),
    ("-Y", "Electrically operated mechanical devices"),
];

/// Counting part of the document designation: the function a circuit-diagram sheet shows.
pub const FUNCTIONS: [(&str, &str); 16] = [
    ("A", "Overview diagrams"),
    ("B", "Function diagrams"),
    ("D", "Power supply AC"),
    ("G", "Power supply DC"),
    ("L", "Motor drives"),
    ("M", "Control"),
    ("MA", "General control"),
    ("MB", "Circuit-breaker control"),
    ("N", "Protection"),
    ("P", "Interlocking"),
    ("Q", "Check-back indication"),
    ("R", "Alarm signalling"),
    ("S", "Transformer circuits"),
    ("U", "Regulation"),
    ("V", "Bus interface, time synchronisation"),
    ("Z", "Circuit diagrams of devices"),
];

const LIST_PARTS: [(&str, &str); 4] = [("T", "Tables, diagrams"), ("U", "Location diagrams"), ("V", "Terminal diagrams"), ("X", "Interconnection diagrams")];

/// AB1: how a designation is built, with plant, location and document kinds.
fn designation_structure(p: &mut Project, sheet: Id) {
    let mut b = B::new(p, sheet);
    b.th = 3.0;
    b.heading("DESIGNATION SYSTEM: STRUCTURE");
    // the designation in its four parts, each over its own bracket
    let parts = [
        ("= AA NN", "Plant", "voltage level and feeder number"),
        ("+ AA NN . AAA NNN", "Location", "installation, cubicle number, mounting place"),
        ("- A NNN", "Device", "kind of equipment and number"),
        ("/ A AA NN", "Document", "function, sub-function and sheet number"),
    ];
    for (i, (code, what, how)) in parts.into_iter().enumerate() {
        let x = 12.0 + 98.0 * i as f32;
        b.bold(x, 27.0, 5.0, code);
        b.line([x, 33.0], [x + 88.0, 33.0], 0.35);
        b.line([x, 33.0], [x, 31.0], 0.35);
        b.line([x + 88.0, 33.0], [x + 88.0, 31.0], 0.35);
        b.bold(x, 39.0, 3.0, what);
        b.text(x, 44.0, how);
    }
    b.text(12.0, 52.0, "A = letter, N = number.");
    let (y, rh) = (66.0, 9.0);
    b.bold(12.0, y, 3.5, "Plant  =");
    let y1 = b.table(12.0, y + 6.0, rh, &[(18.0, "Code"), (100.0, "Meaning")], &rows(&PLANT));
    b.bold(12.0, y1 + 12.0, 3.5, "Location  +");
    b.table(12.0, y1 + 18.0, rh, &[(18.0, "Code"), (100.0, "Meaning")], &rows(&LOCATION));
    b.bold(142.0, y, 3.5, "Kinds of document");
    let y3 = b.table(142.0, y + 6.0, rh, &[(18.0, "Letter"), (110.0, "Kind of document")], &rows(&DOC_KINDS));
    b.bold(142.0, y3 + 12.0, 3.5, "Examples");
    let ex = [
        ("S =E.. /MA2", "Circuit diagram, general control, sheet 2"),
        ("U =E.. +S1 /US1", "Location diagram, local control cubicle +S1, sheet 1"),
        ("V =E.. +S1 /VS1", "Terminal diagram of +S1, sheet 1"),
    ];
    b.table(142.0, y3 + 18.0, rh, &[(36.0, "Document"), (92.0, "Meaning")], &rows(&ex));
    b.bold(284.0, y, 3.5, "Cross-references");
    b.para(284.0, y + 8.0, 116.0, "A reference under a contact or coil gives the sheet and the column where its other part is drawn.\n\n/RA1.7  =  sheet RA1, column 7");
}

/// AB2: device letters and the function part of the document designation.
fn designation_codes(p: &mut Project, sheet: Id) {
    let mut b = B::new(p, sheet);
    b.th = 3.0;
    b.heading("DESIGNATION SYSTEM: EQUIPMENT AND FUNCTIONS");
    b.bold(12.0, 24.0, 3.5, "Device  -  kind of equipment");
    b.table(12.0, 29.0, 10.0, &[(18.0, "Letter"), (110.0, "Kind of equipment")], &rows(&DEVICE_LETTERS));
    let fun: Vec<(String, &str)> = FUNCTIONS.iter().map(|(c, m)| (format!("/{c}"), *m)).collect();
    let fun: Vec<(&str, &str)> = fun.iter().map(|(c, m)| (c.as_str(), *m)).collect();
    b.bold(150.0, 24.0, 3.5, "Document  /  function (documents A, B, S)");
    b.table(150.0, 29.0, 10.0, &[(18.0, "Code"), (110.0, "Function")], &rows(&fun));
    let lp: Vec<(String, &str)> = LIST_PARTS.iter().map(|(c, m)| (format!("/{c}"), *m)).collect();
    let lp: Vec<(&str, &str)> = lp.iter().map(|(c, m)| (c.as_str(), *m)).collect();
    b.bold(288.0, 24.0, 3.5, "Document / part (T, U, V, X)");
    b.table(288.0, 29.0, 10.0, &[(18.0, "Code"), (94.0, "Part")], &rows(&lp));
}

/// A symbol of the legend: library symbol, device letter, meaning.
pub const LEGEND: [(&str, &str, &str); 33] = [
    ("CONTACT_NO", "-K", "Make contact (NO)"),
    ("CONTACT_NC", "-K", "Break contact (NC)"),
    ("CONTACT_CO", "-K", "Changeover contact"),
    ("CONTACT_NO_TON", "-K", "Make contact, delayed on operation"),
    ("COIL", "-K", "Relay or contactor coil"),
    ("COIL_LATCH", "-K", "Latching relay coil"),
    ("LIMIT_SWITCH_NC", "-S", "Position switch, e.g. door switch"),
    ("KEY_SWITCH", "-S", "Key-operated switch"),
    ("SELECTOR_SWITCH", "-S", "Selector / control switch"),
    ("THERMOSTAT", "-S", "Thermostat, hygrostat"),
    ("PB_NO", "-S", "Push button"),
    ("MCB_1P_TM", "-F", "Miniature circuit-breaker, 1-pole"),
    ("MCB_2P_TM", "-F", "Miniature circuit-breaker, 2-pole"),
    ("FUSE", "-F", "Fuse"),
    ("PROTECTION_RELAY", "-F", "Protection relay (function number inside)"),
    ("SURGE_ARRESTER_EARTH", "-F", "Surge arrester"),
    ("LAMP", "-H", "Indicator lamp"),
    ("HORN", "-H", "Horn"),
    ("HEATER", "-E", "Anti-condensation heater"),
    ("RECEPTACLE_1PNE", "-X", "Socket outlet, 1-phase + N + PE"),
    ("TERMINAL", "-X", "Terminal"),
    ("TEST_BLOCK", "-X", "Test block, CT circuits shorted on withdrawal"),
    ("DIODE", "-V", "Diode"),
    ("RESISTOR", "-R", "Resistor"),
    ("AMMETER", "-P", "Ammeter"),
    ("VOLTMETER", "-P", "Voltmeter"),
    ("MOTOR_MECHANISM", "-Y", "Motor-operated mechanism"),
    ("LATCH_DEVICE", "-Y", "Latching device"),
    ("HV_BREAKER", "-Q", "Circuit-breaker (single line)"),
    ("HV_DISCONNECTOR", "-Q", "Disconnector (single line)"),
    ("HV_EARTH_SWITCH", "-Q", "Earthing switch (single line)"),
    ("HV_CT", "-T", "Current transformer (single line)"),
    ("HV_VT", "-T", "Voltage transformer (single line)"),
];

/// AB3: the graphical symbols used in the set, drawn from the symbol library.
fn symbol_legend(p: &mut Project, sheet: Id, lib: &Library) {
    let mut b = B::new(p, sheet);
    b.heading("GRAPHICAL SYMBOLS");
    let per_col = 11;
    let (row_h, cw) = (21.5, [30.0, 14.0, 84.0]);
    let col_w: f32 = cw.iter().sum();
    for (c, chunk) in LEGEND.chunks(per_col).enumerate() {
        let x = 8.0 + c as f32 * (col_w + 4.0);
        let rows: Vec<Vec<String>> = chunk.iter().map(|(_, l, m)| vec![String::new(), l.to_string(), m.to_string()]).collect();
        // symbol rows are taller than the heading: one table per column, heading 6 mm
        let y0 = 20.0;
        b.rect([x, y0], [x + col_w, y0 + 6.0], 0.0, Some(GREY));
        b.rect([x, y0], [x + col_w, y0 + 6.0 + rows.len() as f32 * row_h], 0.35, None);
        let mut cx = x;
        for (i, head) in ["Symbol", "Letter", "Meaning"].iter().enumerate() {
            if i > 0 {
                b.line([cx, y0], [cx, y0 + 6.0 + rows.len() as f32 * row_h], 0.18);
            }
            b.bold(cx + 1.5, y0 + 3.0, TH, head);
            cx += cw[i];
        }
        for (r, (sym, l, m)) in chunk.iter().enumerate() {
            let yt = y0 + 6.0 + r as f32 * row_h;
            b.line([x, yt], [x + col_w, yt], if r == 0 { 0.35 } else { 0.18 });
            if let Some(s) = lib.symbols.iter().find(|s| s.name == *sym) {
                b.symbol(s, x + cw[0] / 2.0, yt + row_h / 2.0, cw[0] - 6.0, row_h - 5.0);
            }
            b.text(x + cw[0] + 1.5, yt + row_h / 2.0, l);
            b.text(x + cw[0] + cw[1] + 1.5, yt + row_h / 2.0, m);
        }
    }
}

/// AB4: general notes on wiring, terminals and the panel.
fn general_notes(p: &mut Project, sheet: Id) {
    let mut b = B::new(p, sheet);
    b.th = 3.0;
    b.heading("GENERAL NOTES");
    let wiring = [
        ("Control wiring", "H07V-K 1.5 mm²", "Grey"),
        ("AC / DC distribution", "H07V-K 2.5 mm²", "Red / black"),
        ("CT circuits", "H07V-K 4 mm²", "L1 red, L2 yellow, L3 blue, N black"),
        ("VT circuits", "H07V-K 2.5 mm²", "L1 red, L2 yellow, L3 blue, N black"),
    ];
    let wiring: Vec<Vec<String>> = wiring.iter().map(|(a, c, d)| vec![a.to_string(), c.to_string(), d.to_string()]).collect();
    b.bold(12.0, 24.0, 3.5, "Wiring");
    let y = b.table(12.0, 29.0, 9.0, &[(46.0, "Circuit"), (44.0, "Conductor"), (92.0, "Colour")], &wiring);
    b.text(12.0, y + 5.0, "Unless stated otherwise on the circuit diagram.");
    let terms = [
        ("General", "Feed-through terminal 4 mm²"),
        ("CT circuits", "Terminal with shorting links 6 mm²"),
        ("VT circuits", "Line-up / disconnect terminal 6 mm²"),
    ];
    b.bold(12.0, y + 18.0, 3.5, "Terminals");
    b.table(12.0, y + 24.0, 9.0, &[(46.0, "Use"), (136.0, "Terminal")], &rows(&terms));
    b.bold(210.0, 24.0, 3.5, "Panel");
    b.para(
        210.0,
        31.0,
        190.0,
        "1. Dead-front construction; rear door with lockable handle.\n\n\
         2. Depth 600 mm.\n\n\
         3. Finish RAL 7032 inside and outside.\n\n\
         4. Degree of protection IP51.\n\n\
         5. Earth bar at the rear; doors earthed with flexible conductors to an M6 stud welded inside.\n\n\
         6. Cubicle light switched by the door limit switch; heater with hygrostat; 16 A three-pin socket outlet.\n\n\
         7. All dimensions in millimetres.",
    );
    b.bold(210.0, 112.0, 3.5, "Drawings");
    b.para(
        210.0,
        119.0,
        190.0,
        "1. Devices are designated to the designation system on sheets AB1 and AB2.\n\n\
         2. Spare parts are ordered with the article number from the list of equipment, together with the device designation.",
    );
}

/// The DACI control and protection panel template on frame `frame`: cover, list of
/// documents, general explanations (designation system, symbols, notes), the first circuit
/// diagrams, list of equipment and terminal diagrams.
pub fn daci_panel_project(frame: FrameDef, lib: &Library) -> Project {
    let mut p = Project::new("Untitled");
    std::sync::Arc::make_mut(&mut p.library).save_frame(frame.clone());
    p.frame = frame;
    // G58/G59: sheets counted per document, lists named as in the reference sets, references
    // to sheet and column
    p.settings.doc_paging = true;
    p.settings.xref_column_only = true;
    for (k, v) in [(ReportKind::Contents, "B"), (ReportKind::Bom, "AC"), (ReportKind::Terminals, "V")] {
        p.settings.report_prefixes.insert(k, v.into());
    }
    let sheets: [(&str, &str, DocType, &str, &str); 7] = [
        ("A1", "COVER SHEET", DocType::Cover, "Cover sheet", "A"),
        ("AB1", "GENERAL EXPLANATIONS | DESIGNATION: STRUCTURE", DocType::Schematic, "General explanations", "B"),
        ("AB2", "GENERAL EXPLANATIONS | DESIGNATION: EQUIPMENT, FUNCTIONS", DocType::Schematic, "General explanations", "B"),
        ("AB3", "GENERAL EXPLANATIONS | GRAPHICAL SYMBOLS", DocType::Schematic, "General explanations", "B"),
        ("AB4", "GENERAL EXPLANATIONS | GENERAL NOTES", DocType::Schematic, "General explanations", "B"),
        ("DA1", "POWER SUPPLY AC | AUXILIARY SUPPLY", DocType::Schematic, "Circuit diagram", "S"),
        ("GA1", "POWER SUPPLY DC | AUXILIARY SUPPLY", DocType::Schematic, "Circuit diagram", "S"),
    ];
    let mut ids = vec![];
    for (name, title, kind, ch, doc_kind) in sheets {
        let id = p.add_sheet(name, title, kind);
        if let Some(s) = p.sheets.iter_mut().find(|s| s.id == id) {
            s.characteristic = ch.into();
            s.doc_kind = doc_kind.into();
        }
        ids.push(id);
    }
    designation_structure(&mut p, ids[1]);
    designation_codes(&mut p, ids[2]);
    symbol_legend(&mut p, ids[3], lib);
    general_notes(&mut p, ids[4]);
    p
}
