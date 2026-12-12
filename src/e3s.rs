//! Import of a Zuken E³.series project file (`.e3s`, G36).
//!
//! The file is not compressed: after a header come record streams, each behind a 16-byte
//! block header that holds its length at byte 4. A record is `[u32 len][u32 id][payload]`,
//! padded to 4 bytes; the record type is the low 16 bits of the payload's first word, and
//! objects refer to each other by id. Coordinates are in 0.1 mm with y pointing up.
//!
//! What comes over: sheets with their names, titles and plot frame (graphics, logos and
//! title-block texts), devices with their assignment (=), location (+), part, attributes
//! and function text, one component per device whose gates are the device's symbols and
//! whose pins are mapped to the symbols' connection points, terminals as terminal strips,
//! signal references, wires, fields, free texts, and sheet-level lines, boxes and images.
//! Symbols are taken over as drawn (their graphics, fixed texts and connection points).

use crate::model::*;
use std::collections::{BTreeMap, HashMap};

// record types
const T_DEV: u16 = 10;
const T_DEVSYM: u16 = 11;
const T_PIN: u16 = 12;
const T_GRAPH: u16 = 6;
const T_STEXT: u16 = 7;
const T_ATTR_DEF: u16 = 26;
const T_ATTR: u16 = 27;
const T_SHEET: u16 = 28;
const T_SIGREF: u16 = 29;
const T_PLACED: u16 = 30;
const T_TEXT: u16 = 31;
const T_WIRE: u16 = 32;
const T_NODE: u16 = 33;
const T_SHEETGR: u16 = 34;
const T_STR: u16 = 36;
const T_LIST: u16 = 71;
const T_POINTS: u16 = 109;
const T_PNG: u16 = 143;
const T_FILL: u16 = 124;

/// The records of an `.e3s` file.
pub struct Db<'a> {
    d: &'a [u8],
    at: HashMap<u32, (usize, usize)>,
    order: Vec<u32>,
    by_type: HashMap<u16, Vec<u32>>,
}

impl<'a> Db<'a> {
    pub fn parse(d: &'a [u8]) -> Result<Db<'a>, String> {
        let rd = |o: usize| -> Option<u32> { d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) };
        // the first stream starts at 0x1020 in the files seen; look around there for one
        // whose records add up to its length
        let mut start = None;
        for o in (0x1000..0x4000usize).step_by(16) {
            let Some(len) = rd(o + 4) else { break };
            let s = o + 16;
            let e = s + len as usize;
            if len < 16 || e > d.len() || rd(o) != Some(0) || rd(o + 8) != Some(0) {
                continue;
            }
            let mut q = s;
            let mut ok = true;
            for _ in 0..8 {
                let Some(l) = rd(q) else { ok = false; break };
                if l < 4 || q + 4 + l as usize > e {
                    ok = false;
                    break;
                }
                q += (4 + l as usize + 3) & !3;
                if q >= e {
                    break;
                }
            }
            if ok {
                start = Some(o);
                break;
            }
        }
        let Some(mut o) = start else { return Err("not an E³ project file (no record stream found)".into()) };
        let mut db = Db { d, at: HashMap::new(), order: vec![], by_type: HashMap::new() };
        while let Some(len) = rd(o + 4) {
            let s = o + 16;
            let e = s.saturating_add(len as usize);
            if len == 0 || e > d.len() {
                break;
            }
            let mut q = s;
            while q + 8 <= e {
                let l = rd(q).unwrap_or(0) as usize;
                if l < 4 || q + 4 + l > e {
                    break;
                }
                let id = rd(q + 4).unwrap_or(0);
                db.at.insert(id, (q + 8, q + 4 + l));
                db.order.push(id);
                q += (4 + l + 3) & !3;
            }
            o = e;
        }
        if db.order.is_empty() {
            return Err("not an E³ project file (no records)".into());
        }
        for &id in &db.order {
            let t = db.typ(id);
            db.by_type.entry(t).or_default().push(id);
        }
        Ok(db)
    }
    #[allow(dead_code)] // tests and the import example
    pub fn len(&self) -> usize {
        self.order.len()
    }
    fn pay(&self, id: u32) -> &'a [u8] {
        match self.at.get(&id) {
            Some(&(s, e)) if s <= e => &self.d[s..e],
            _ => &[],
        }
    }
    fn has(&self, id: u32) -> bool {
        id != 0 && self.at.contains_key(&id)
    }
    fn typ(&self, id: u32) -> u16 {
        let p = self.pay(id);
        if p.len() < 2 { 0 } else { u16::from_le_bytes([p[0], p[1]]) }
    }
    fn is(&self, id: u32, t: u16) -> bool {
        self.has(id) && self.typ(id) == t
    }
    fn all(&self, t: u16) -> &[u32] {
        self.by_type.get(&t).map(|v| v.as_slice()).unwrap_or(&[])
    }
    fn u(&self, id: u32, k: usize) -> u32 {
        let p = self.pay(id);
        p.get(k..k + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0)
    }
    fn byte(&self, id: u32, k: usize) -> u8 {
        self.pay(id).get(k).copied().unwrap_or(0)
    }
    fn f8(&self, id: u32, k: usize) -> f64 {
        let p = self.pay(id);
        p.get(k..k + 8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).unwrap_or(0.0)
    }
    fn f4(&self, id: u32, k: usize) -> f32 {
        let p = self.pay(id);
        p.get(k..k + 4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).unwrap_or(0.0)
    }
    /// The text of a string record.
    fn text(&self, id: u32) -> Option<String> {
        if !self.is(id, T_STR) {
            return None;
        }
        let p = &self.pay(id)[4..];
        let w: Vec<u16> = p.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
        Some(String::from_utf16_lossy(&w))
    }
    /// The string an object refers to at payload offset `k` ("" when none).
    fn s(&self, id: u32, k: usize) -> String {
        self.text(self.u(id, k)).unwrap_or_default()
    }
    /// Objects of type `t` reached from `first` through the link at offset `next`.
    fn chain(&self, first: u32, t: u16, next: usize) -> Vec<u32> {
        let mut out = vec![];
        let mut g = first;
        while self.is(g, t) && !out.contains(&g) && out.len() < 100_000 {
            out.push(g);
            g = self.u(g, next);
        }
        out
    }
    /// The members of a list record owned by the holder at `holder`+`k`.
    fn list(&self, holder: u32) -> Vec<u32> {
        let l = self.u(holder, 20);
        if !self.is(l, T_LIST) {
            return vec![];
        }
        let p = self.pay(l);
        (8..p.len()).step_by(4).map(|k| self.u(l, k)).filter(|&v| self.has(v)).collect()
    }
}

/// What an import brought over, for the message log.
#[derive(Default, Debug)]
pub struct Summary {
    pub sheets: usize,
    pub devices: usize,
    pub symbols: usize,
    pub gates: usize,
    pub wires: usize,
    pub texts: usize,
    pub unmapped_nodes: usize,
}

// --- geometry -----------------------------------------------------------------------------

/// E³ sheet coordinates (0.1 mm, y up) → sheet millimetres (y down).
#[derive(Clone, Copy)]
struct Page {
    h: f64,
}
impl Page {
    fn p(&self, x: f64, y: f64) -> [f32; 2] {
        [(x / 10.0) as f32, ((self.h - y) / 10.0) as f32]
    }
}

/// Symbol-local E³ coordinates → symbol millimetres (y down).
fn sym_p(x: f64, y: f64) -> [f32; 2] {
    [(x / 10.0) as f32, (-y / 10.0) as f32]
}

/// E³ colour number → RGB, as E³ prints it; `None` is the default black ink.
fn color(idx: u8) -> Option<[u8; 3]> {
    match idx {
        13 | 14 => Some([255, 0, 0]),
        16 => Some([0, 0, 255]),
        31 => Some([182, 36, 0]),
        51 => Some([36, 145, 0]),
        57 => Some([255, 145, 0]),
        58 => Some([0, 182, 0]),
        73 => Some([255, 218, 0]),
        160 => Some([0, 72, 170]),
        199 => Some([255, 218, 170]),
        11 => Some([160, 0, 160]),
        _ => None,
    }
}

/// E³ line style number → line style (2 short dashes, 3 dash-dot, 4 long dashes).
fn line_style(b: u8) -> LineStyle {
    match b {
        2 => LineStyle::Dotted,
        3 => LineStyle::DashDot,
        4 => LineStyle::Dashed,
        _ => LineStyle::Solid,
    }
}

fn align(b: u8) -> Align {
    match b {
        2 => Align::Center,
        3 => Align::Right,
        _ => Align::Left,
    }
}

/// Vertical centre of a one-line text (E³ units, y up) from its anchor and alignment.
fn centre_y(y: f64, h: f64, va: u8) -> f64 {
    let base = match va {
        2 => y - h / 2.0,
        3 => y - h,
        _ => y,
    };
    base + 0.44 * h
}

/// Where a text goes in Ohmline terms, from its E³ anchor (E³ units, y up), height,
/// alignments and rotation: the anchor (vertical centre of the line, or for upward text its
/// centre line), the alignment along the line, and whether it is written upwards. Text
/// turned 180° is written the readable way round; text turned 270° upwards from its far end.
fn place(x: f64, y: f64, h: f64, ha: u8, va: u8, rot: f32, text: &str) -> ((f64, f64), Align, bool) {
    let r = ((rot.round() as i32 % 360) + 360) % 360;
    let len = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64 * h * 0.62;
    let a = align(ha);
    let flip = |a: Align| match a {
        Align::Left => Align::Right,
        Align::Right => Align::Left,
        Align::Center => Align::Center,
    };
    match r {
        45..=134 => ((x - 0.44 * h, y), a, true),
        135..=224 => ((x, y - 0.44 * h), flip(a), false),
        225..=314 => {
            let start = match a {
                Align::Left => y - len,
                Align::Center => y - len / 2.0,
                Align::Right => y,
            };
            ((x + 0.44 * h, start), Align::Left, true)
        }
        _ => ((x, centre_y(y, h, va)), a, false),
    }
}

/// One drawing primitive of a symbol, in E³ units relative to the symbol origin.
enum Prim {
    Line { a: (f64, f64), b: (f64, f64), style: u8, color: u8 },
    Circle { c: (f64, f64), r: f64, style: u8, color: u8, fill: Option<[u8; 3]> },
    /// `fill` is the fill colour of a filled shape
    Poly { pts: Vec<(f64, f64)>, closed: bool, fill: Option<[u8; 3]>, style: u8, color: u8 },
    Image { lo: (f64, f64), hi: (f64, f64), png: Vec<u8> },
}

fn prims(db: &Db, st: u32) -> Vec<Prim> {
    let mut out = vec![];
    for g in db.chain(db.u(st, 96), T_GRAPH, 68) {
        let kind = db.u(g, 12) & 0xffff;
        let (style, color) = (db.byte(g, 64), db.byte(g, 66));
        // a filled shape links a fill record holding the fill colour
        let fl = db.u(g, 72);
        let fill = db.is(fl, T_FILL).then(|| self::color(db.byte(fl, 12)).unwrap_or([0, 0, 0]));
        let geo = db.u(g, 76);
        match kind {
            1 => out.push(Prim::Line { a: (db.f8(g, 16), db.f8(g, 24)), b: (db.f8(g, 32), db.f8(g, 40)), style, color }),
            2 => out.push(Prim::Circle { c: (db.f8(g, 16), db.f8(g, 24)), r: db.f8(g, 48), style, color, fill }),
            4 => {
                let (cx, cy, r) = (db.f8(g, 16), db.f8(g, 24), db.f8(g, 48));
                let (a0, mut a1) = (db.f4(g, 80) as f64, db.f4(g, 84) as f64);
                if a1 < a0 {
                    a1 += 360.0;
                }
                let n = 16;
                let pts = (0..=n)
                    .map(|i| {
                        let a = (a0 + (a1 - a0) * i as f64 / n as f64).to_radians();
                        (cx + r * a.cos(), cy + r * a.sin())
                    })
                    .collect();
                out.push(Prim::Poly { pts, closed: false, fill: None, style, color });
            }
            3 | 7 if db.is(geo, T_POINTS) => {
                let p = db.pay(geo);
                let pts: Vec<(f64, f64)> = (0..(p.len().saturating_sub(48)) / 16).map(|i| (db.f8(geo, 48 + 16 * i), db.f8(geo, 56 + 16 * i))).collect();
                if pts.len() >= 2 {
                    let fill = fill.filter(|_| pts.len() > 2);
                    let closed = kind == 7 || fill.is_some() || pts.first() == pts.last();
                    out.push(Prim::Poly { pts, closed, fill, style, color });
                }
            }
            8 if db.is(geo, T_PNG) => {
                let (ax, ay, bx, by) = (db.f8(g, 16), db.f8(g, 24), db.f8(g, 32), db.f8(g, 40));
                out.push(Prim::Image { lo: (ax.min(bx), ay.min(by)), hi: (ax.max(bx), ay.max(by)), png: db.pay(geo)[4..].to_vec() });
            }
            _ => {}
        }
    }
    out
}

fn decode_png(bytes: &[u8]) -> Option<EmbeddedImage> {
    let im = image::load_from_memory(bytes).ok()?;
    let max_w = 800;
    let im = if im.width() > max_w { im.resize(max_w, max_w * im.height() / im.width().max(1), image::imageops::FilterType::Triangle) } else { im };
    let rgba = im.to_rgba8();
    EmbeddedImage::from_rgba(rgba.width(), rgba.height(), rgba.as_raw())
}

fn strip(s: &str, c: char) -> String {
    s.strip_prefix(c).unwrap_or(s).to_string()
}

/// Replace E³ text tokens (`&#410;` Sheet ...) by their words.
fn tokens(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("&#") {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 2..];
        match tail.find(';') {
            Some(j) if j <= 5 => {
                out.push_str(match &tail[..j] {
                    "410" => "Sheet",
                    "411" => "Sh.",
                    "412" => "Repl. f.",
                    "413" => "Repl. by",
                    "416" => "Origin",
                    _ => "",
                });
                rest = &tail[j + 1..];
                // a trailing "/1" index belongs to the token
                if rest.starts_with('/') {
                    let n = rest[1..].chars().take_while(|c| c.is_ascii_digit()).count();
                    rest = &rest[1 + n..];
                }
            }
            _ => {
                out.push_str("&#");
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

// --- import -------------------------------------------------------------------------------

/// Texts drawn by E³ on placed symbols, by type, that the importer turns into symbol text slots.
fn slot_type(t: u32) -> Option<TextType> {
    match t {
        3 => Some(TextType::PinName),
        12 => Some(TextType::DeviceTag),
        13 => Some(TextType::Function),
        16 => Some(TextType::RefToMaster),
        18 => Some(TextType::RefToSlave),
        _ => None,
    }
}

struct SymInfo {
    name: String,
    /// node positions relative to the symbol origin (E³ units), numbered from 1
    nodes: Vec<(f64, f64)>,
    /// text slots: (E³ text type, occurrence) → slot index
    slots: Vec<(u32, usize)>,
}

/// Read an `.e3s` file into a new project. `lib` is the library the project starts with;
/// the imported symbols and components are added to it.
pub fn import(file_name: &str, bytes: &[u8], lib: Library) -> Result<(Project, Summary), String> {
    let db = Db::parse(bytes)?;
    let mut sum = Summary::default();
    let stem = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    let stem = stem.strip_suffix(".e3s").or_else(|| stem.strip_suffix(".E3S")).unwrap_or(stem);
    let mut p = Project::new(stem);
    p.library = lib;

    // attributes: owner → [(name, value)]
    let mut attrs: HashMap<u32, Vec<(String, String)>> = HashMap::new();
    for &a in db.all(T_ATTR) {
        let def = db.u(a, 16);
        if !db.is(def, T_ATTR_DEF) {
            continue;
        }
        attrs.entry(db.u(a, 20)).or_default().push((db.s(def, 12), db.s(a, 32)));
    }
    let attr = |o: u32, k: &str| attrs.get(&o).and_then(|v| v.iter().find(|(n, _)| n == k)).map(|x| x.1.clone()).unwrap_or_default();

    // sheets: drawing sheets are named "<number>#<id>"
    let mut sheets: Vec<(u32, u32)> = db
        .all(T_SHEET)
        .iter()
        .filter_map(|&s| {
            let n = db.s(s, 12);
            let num = n.split('#').next()?.parse::<u32>().ok()?;
            Some((num, s))
        })
        .collect();
    sheets.sort();
    if sheets.is_empty() {
        return Err("the file has no drawing sheets".into());
    }
    // page height from the largest coordinate drawn (A3 = 2970)
    let page_h = {
        let mut ymax: f64 = 0.0;
        for &w in db.all(T_WIRE) {
            ymax = ymax.max(db.f8(w, 24)).max(db.f8(w, 40));
        }
        [2970.0, 4200.0, 5940.0, 8410.0].into_iter().find(|&h| ymax <= h).unwrap_or(ymax.ceil())
    };
    let pg = Page { h: page_h };
    p.frame.paper = match page_h as u32 {
        2970 => Paper::A3,
        4200 => Paper::A2,
        5940 => Paper::A1,
        _ => Paper::A0,
    };
    let mut sheet_id: HashMap<u32, Id> = HashMap::new();
    for &(num, s) in &sheets {
        // "function | panel" is drawn as the title block's two title lines
        let title = [attr(s, "SheetFunction"), attr(s, "PanelName")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" | ");
        let title = if title.is_empty() { attr(s, "SheetName1") } else { title };
        let id = p.add_sheet(&num.to_string(), &title, DocType::Schematic);
        let sh = p.sheets.last_mut().unwrap();
        sh.hla = strip(&db.s(s, 64), '=');
        sh.loc = strip(&db.s(s, 68), '+');
        sh.characteristic = { let n = attr(s, "SheetName1"); if n.is_empty() { attr(s, ".DOCUMENT_TYPE") } else { n } };
        sheet_id.insert(s, id);
        sum.sheets += 1;
        if p.attributes.get("Drawing number").map(|v| v.is_empty()).unwrap_or(true) {
            let dn = attr(s, "DocumentNumber");
            if !dn.is_empty() {
                p.attributes.insert("Drawing number".into(), dn);
            }
        }
    }

    // placed symbols per sheet
    let placed: Vec<u32> = db.all(T_PLACED).iter().copied().filter(|&y| sheet_id.contains_key(&db.u(y, 56))).collect();
    let nodes_of: HashMap<u32, Vec<u32>> = {
        let mut m: HashMap<u32, Vec<u32>> = HashMap::new();
        for &n in db.all(T_NODE) {
            m.entry(db.u(n, 36)).or_default().push(n);
        }
        m
    };
    let mut texts_of: HashMap<u32, Vec<u32>> = HashMap::new();
    for &t in db.all(T_TEXT) {
        texts_of.entry(db.u(t, 60)).or_default().push(t);
    }
    let ttype = |t: u32| db.u(t, 40) & 0xffff;
    let sym_name = |y: u32| db.s(db.u(y, 60), 12);

    // frames: a placed symbol without a device whose graphics span most of the sheet
    let is_frame = |y: u32| -> bool {
        if db.has(db.u(y, 52)) {
            return false;
        }
        let st = db.u(y, 60);
        let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for pr in prims(&db, st) {
            if let Prim::Line { a, b, .. } = pr {
                for q in [a, b] {
                    lo = (lo.0.min(q.0), lo.1.min(q.1));
                    hi = (hi.0.max(q.0), hi.1.max(q.1));
                }
            }
        }
        hi.0 - lo.0 > 2500.0 && hi.1 - lo.1 > 1500.0
    };

    // --- devices and components ---
    let mut syms: HashMap<u32, SymInfo> = HashMap::new(); // E³ symbol type → info
    let mut dev_of_e3: HashMap<u32, Id> = HashMap::new();
    let devsyms_of: HashMap<u32, Vec<u32>> = {
        let mut m: HashMap<u32, Vec<u32>> = HashMap::new();
        for &ds in db.all(T_DEVSYM) {
            m.entry(db.u(ds, 16)).or_default().push(ds);
        }
        m
    };
    let placed_of_devsym: HashMap<u32, u32> = placed.iter().filter(|&&y| db.is(db.u(y, 52), T_DEVSYM)).map(|&y| (db.u(y, 52), y)).collect();
    let pins_of: HashMap<u32, Vec<u32>> = {
        let mut m: HashMap<u32, Vec<u32>> = HashMap::new();
        for &pn in db.all(T_PIN) {
            m.entry(db.u(pn, 32)).or_default().push(pn);
        }
        m
    };

    let ctx = Ctx { db: &db, nodes_of: &nodes_of, texts_of: &texts_of, attrs: &attrs };
    // device records: named devices and terminals (nameless, their strip as parent)
    struct DevRec {
        e3: u32,
        name: String,
        hla: String,
        loc: String,
        term: bool,
        part: u32,
        /// placed symbols with their device-symbol record
        gates: Vec<(u32, u32)>,
    }
    let mut recs: Vec<DevRec> = vec![];
    for &dv in db.all(T_DEV) {
        let name = db.s(dv, 12);
        let parent = db.u(dv, 60);
        let term = name.is_empty() && db.is(parent, T_DEV);
        let (name, hla, loc) = if term {
            let (h, l) = (db.s(dv, 16), db.s(dv, 20));
            (db.s(parent, 12), if h.is_empty() { db.s(parent, 16) } else { h }, if l.is_empty() { db.s(parent, 20) } else { l })
        } else {
            (name, db.s(dv, 16), db.s(dv, 20))
        };
        if name.is_empty() {
            continue;
        }
        let mut gates: Vec<(u32, u32)> = devsyms_of.get(&dv).into_iter().flatten().filter_map(|ds| placed_of_devsym.get(ds).map(|&y| (y, *ds))).collect();
        if gates.is_empty() {
            continue;
        }
        // master symbol first
        gates.sort_by_key(|&(y, _)| !sym_name(y).to_uppercase().contains("MASTER"));
        recs.push(DevRec { e3: dv, name: strip(&name, '-'), hla: strip(&hla, '='), loc: strip(&loc, '+'), term, part: db.u(dv, 24), gates });
    }

    let mut gate_nodes: Vec<(Id, u32, Vec<u32>)> = vec![]; // (gate, placed symbol, nodes)
    for r in &recs {
        let mut pins: Vec<u32> = vec![];
        for &(_, ds) in &r.gates {
            for &pn in pins_of.get(&ds).into_iter().flatten() {
                if !pins.contains(&pn) {
                    pins.push(pn);
                }
            }
        }
        let pin_no = |pn: u32| pins.iter().position(|&q| q == pn).map(|i| i as u32 + 1);
        let comp_name = format!("E3:{}{}", if r.term { "terminal " } else { "" }, [r.hla.as_str(), r.loc.as_str(), r.name.as_str()].join("|"));
        let mut gdefs = vec![];
        let mut placements = vec![];
        for (gi, &(y, _)) in r.gates.iter().enumerate() {
            let sname = make_symbol(&ctx, &mut syms, y, &mut p, &mut sum);
            let si = &syms[&db.u(y, 60)];
            let (ox, oy) = (db.f8(y, 32), db.f8(y, 40));
            let mut map = vec![];
            for &n in nodes_of.get(&y).into_iter().flatten() {
                let q = (db.f8(n, 16) - ox, db.f8(n, 24) - oy);
                let Some(no) = si.nodes.iter().position(|m| (m.0 - q.0).abs() < 0.5 && (m.1 - q.1).abs() < 0.5) else { continue };
                let pin = db.list(db.u(n, 80)).into_iter().find(|&v| db.is(v, T_PIN)).and_then(pin_no);
                match pin {
                    Some(pn) if !map.iter().any(|m: &(u32, u32)| m.0 == no as u32 + 1) => map.push((no as u32 + 1, pn)),
                    Some(_) => {}
                    None => sum.unmapped_nodes += 1,
                }
            }
            gdefs.push(GateDef { no: gi as u32 + 1, symbol: sname, map, slaves: vec![] });
            placements.push(y);
        }
        if gdefs.len() > 1 && sym_name(placements[0]).to_uppercase().contains("MASTER") {
            gdefs[0].slaves = (2..=gdefs.len() as u32).collect();
        }
        let part = r.part;
        let pn = db.s(part, 12);
        let is_ref = r.gates.iter().all(|&(y, _)| { let n = sym_name(y); n.starts_with("DESTINATION") || n.starts_with("SOURCE") });
        let kind = if r.term { CompKind::Terminal } else if is_ref { CompKind::SignalRef } else { CompKind::Device };
        let mut cattrs: BTreeMap<String, String> = BTreeMap::new();
        for (k, v) in attrs.get(&part).into_iter().flatten() {
            if !k.starts_with('.') && !v.is_empty() && !k.contains('_') {
                cattrs.insert(k.clone(), v.clone());
            }
        }
        let letter: String = r.name.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
        p.library.components.push(ComponentDef {
            name: comp_name.clone(),
            version: 1,
            status: VersionStatus::Current,
            kind,
            part_number: pn,
            supplier: attr(part, "Supplier"),
            description: { let d = attr(part, "Description_english"); if d.is_empty() { attr(part, "Description") } else { d } },
            class_path: vec!["E3 import".into()],
            letter_code: letter,
            price: 0.0,
            attributes: cattrs,
            pins: pins.iter().enumerate().map(|(i, &q)| PinDef { no: i as u32 + 1, name: db.s(q, 12) }).collect(),
            gates: gdefs,
            image_path: String::new(),
            picture: None,
        });
        let id = p.alloc();
        let mut dattrs = BTreeMap::new();
        for (k, v) in attrs.get(&r.e3).into_iter().flatten() {
            if !k.starts_with('.') && !v.is_empty() {
                dattrs.insert(k.clone(), v.clone());
            }
        }
        // the function text written at the first symbol
        let function = placements.iter().flat_map(|y| texts_of.get(y).into_iter().flatten()).find(|&&t| ttype(t) == 13).map(|&t| db.s(t, 56)).unwrap_or_default();
        let pin_names = if r.term { pins.iter().enumerate().map(|(i, &q)| (i as u32 + 1, db.s(q, 12))).collect() } else { BTreeMap::new() };
        p.devices.insert(
            id,
            Device {
                id,
                name: r.name.clone(),
                hla: r.hla.clone(),
                loc: r.loc.clone(),
                component: comp_name,
                comp_version: 1,
                function,
                attributes: dattrs,
                pin_names,
                strip_order: None,
                hide_name: false,
                hide_hla: false,
                hide_loc: false,
                shown_attrs: Default::default(),
                option: String::new(),
                channels: BTreeMap::new(),
                sig_auto: false,
                sig_link: None,
            },
        );
        dev_of_e3.insert(r.e3, id);
        sum.devices += 1;
        for (gi, &y) in placements.iter().enumerate() {
            let gid = p.alloc();
            let sheet = sheet_id[&db.u(y, 56)];
            let (ox, oy) = (db.f8(y, 32), db.f8(y, 40));
            let [x, yy] = pg.p(ox, oy);
            // texts this placement shows elsewhere than the symbol's slot: moves
            let si = &syms[&db.u(y, 60)];
            let sym = p.library.symbol(&si.name).cloned();
            let mut text_moves = BTreeMap::new();
            if let Some(sym) = &sym {
                let mut seen: HashMap<u32, usize> = HashMap::new();
                for &t in texts_of.get(&y).into_iter().flatten() {
                    let tt = ttype(t);
                    if slot_type(tt).is_none() || tt == 3 {
                        continue;
                    }
                    let k = seen.entry(tt).or_insert(0);
                    let occ = *k;
                    *k += 1;
                    let Some(si_idx) = si.slots.iter().position(|&s| s == (tt, occ)) else { continue };
                    // the slot's index among the symbol's texts
                    let slot_i = si_idx;
                    let Some(slot) = sym.texts.get(slot_i) else { continue };
                    let h = db.f8(t, 32);
                    let want = pg.p(db.f8(t, 16), centre_y(db.f8(t, 24), h, db.byte(t, 44)));
                    let d = [want[0] - (x + slot.x), want[1] - (yy + slot.y)];
                    if d[0].abs() > 0.05 || d[1].abs() > 0.05 {
                        text_moves.insert(slot_i as u32, d);
                    }
                }
            }
            p.gates.insert(gid, GateInst { id: gid, device: id, gate_no: gi as u32 + 1, sheet: Some(sheet), x, y: yy, rot: 0, text_moves });
            // pictures in the symbol (logos): sheet images at the placement
            let pics: Vec<Prim> = prims(&db, db.u(y, 60)).into_iter().filter(|q| matches!(q, Prim::Image { .. })).collect();
            add_prims(&mut p, sheet, pg, ox, oy, &pics);
            gate_nodes.push((gid, y, nodes_of.get(&y).cloned().unwrap_or_default()));
            sum.gates += 1;
        }
    }

    // signal references (DESTINATION / SOURCE arrows): one device per placement, named by
    // the signal they carry
    for &y in &placed {
        if !db.is(db.u(y, 52), T_SIGREF) {
            continue;
        }
        let sname = make_symbol(&ctx, &mut syms, y, &mut p, &mut sum);
        let sig = nodes_of.get(&y).into_iter().flatten().flat_map(|n| texts_of.get(n).into_iter().flatten()).chain(texts_of.get(&y).into_iter().flatten()).find(|&&t| ttype(t) == 7).map(|&t| db.s(t, 56)).unwrap_or_else(|| db.s(db.u(y, 52), 12));
        let cname = format!("E3:{sname}");
        if p.library.component(&cname, 1).is_none() {
            let n = syms[&db.u(y, 60)].nodes.len() as u32;
            p.library.components.push(ComponentDef {
                name: cname.clone(),
                version: 1,
                status: VersionStatus::Current,
                kind: CompKind::SignalRef,
                part_number: String::new(),
                supplier: String::new(),
                description: "Signal reference (E3 import)".into(),
                class_path: vec!["E3 import".into()],
                letter_code: String::new(),
                price: 0.0,
                attributes: BTreeMap::new(),
                pins: (1..=n).map(|i| PinDef { no: i, name: i.to_string() }).collect(),
                gates: vec![GateDef { no: 1, symbol: sname.clone(), map: (1..=n).map(|i| (i, i)).collect(), slaves: vec![] }],
                image_path: String::new(),
                picture: None,
            });
        }
        let id = p.alloc();
        let sheet = sheet_id[&db.u(y, 56)];
        let (hla, loc) = p.sheet(sheet).map(|s| (s.hla.clone(), s.loc.clone())).unwrap_or_default();
        p.devices.insert(
            id,
            Device {
                id,
                name: sig,
                hla,
                loc,
                component: cname,
                comp_version: 1,
                function: String::new(),
                attributes: BTreeMap::new(),
                pin_names: BTreeMap::new(),
                strip_order: None,
                hide_name: false,
                hide_hla: false,
                hide_loc: false,
                shown_attrs: Default::default(),
                option: String::new(),
                channels: BTreeMap::new(),
                sig_auto: false,
                sig_link: None,
            },
        );
        let gid = p.alloc();
        let [x, yy] = pg.p(db.f8(y, 32), db.f8(y, 40));
        p.gates.insert(gid, GateInst { id: gid, device: id, gate_no: 1, sheet: Some(sheet), x, y: yy, rot: 0, text_moves: BTreeMap::new() });
        sum.gates += 1;
    }
    let _ = gate_nodes;

    // a terminal right next to one of the same strip (to its left, on the same line) shows
    // its terminal number only, as E³ draws it
    let term_pos: Vec<(Id, Id, String, f32, f32)> = p
        .gates
        .values()
        .filter_map(|g| {
            let d = &p.devices[&g.device];
            let c = p.device_comp(d)?;
            let sheet = g.sheet?;
            (c.kind == CompKind::Terminal).then(|| (g.device, sheet, format!("{}|{}|{}", d.hla, d.loc, d.name), g.x, g.y))
        })
        .collect();
    for (dev, sheet, key, x, y) in &term_pos {
        if term_pos.iter().any(|(d2, s2, k2, x2, y2)| d2 != dev && s2 == sheet && k2 == key && (y2 - y).abs() < 0.5 && x - x2 > 0.5 && x - x2 < 15.0) {
            if let Some(d) = p.devices.get_mut(dev) {
                d.hide_name = true;
            }
        }
    }

    // --- frames: graphics and fixed texts of the frame symbol, per symbol type ---
    let mut frames: HashMap<u32, String> = HashMap::new();
    let mut frame_count: HashMap<String, usize> = HashMap::new();
    let mut frame_texts: std::collections::HashSet<u32> = Default::default();
    let frame_placed: Vec<u32> = placed.iter().copied().filter(|&y| is_frame(y)).collect();
    for &y in &frame_placed {
        let st = db.u(y, 60);
        let sheet = sheet_id[&db.u(y, 56)];
        let fname = match frames.get(&st) {
            Some(n) => n.clone(),
            None => {
                let all: Vec<u32> = frame_placed.iter().copied().filter(|&z| db.u(z, 60) == st).collect();
                let f = build_frame(&db, &all, pg, &texts_of, &mut frame_texts);
                let n = f.name.clone();
                p.library.frames.retain(|x| x.name != n);
                p.library.frames.push(f);
                frames.insert(st, n.clone());
                n
            }
        };
        *frame_count.entry(fname.clone()).or_default() += 1;
        let cover = sym_name(y).to_uppercase().contains("CVR") || sym_name(y).to_uppercase().contains("COVER");
        if let Some(s) = p.sheets.iter_mut().find(|s| s.id == sheet) {
            s.frame_name = Some(fname);
            if cover {
                s.doc_type = DocType::Cover;
            }
        }
    }
    if let Some((main, _)) = frame_count.iter().max_by_key(|(n, c)| (**c, std::cmp::Reverse((*n).clone()))) {
        if let Some(f) = p.library.frames.iter().find(|f| &f.name == main).cloned() {
            p.frame = f;
            for s in p.sheets.iter_mut() {
                if s.frame_name.as_deref() == Some(main.as_str()) {
                    s.frame_name = None;
                }
            }
        }
    }

    // --- texts that are not symbol slots: frame title blocks, free texts, other symbols ---
    let total = sheets.len();
    let device_placed: std::collections::HashSet<u32> = recs.iter().flat_map(|r| r.gates.iter().map(|g| g.0)).collect();
    for &t in db.all(T_TEXT) {
        let s_e3 = db.u(t, 64);
        let Some(&sheet) = sheet_id.get(&s_e3) else { continue };
        if frame_texts.contains(&t) {
            continue;
        }
        let tt = ttype(t);
        let owner = db.u(t, 60);
        let owner_t = if db.has(owner) { db.typ(owner) } else { 0 };
        // 0x3fe is the folder the project was printed from: stale in the file
        if matches!(tt, 5 | 7 | 0x455 | 0x3fe) {
            continue;
        }
        if owner_t == T_NODE {
            continue; // pin names
        }
        if owner_t == T_PLACED {
            if device_placed.contains(&owner) || db.is(db.u(owner, 52), T_SIGREF) {
                continue;
            }
            let sn = sym_name(owner);
            if sn == ".FIELD_TOP" {
                continue;
            }
            if matches!(tt, 0xc | 0xf) && sn.to_uppercase().contains("MASTER") {
                continue;
            }
        }
        let mut s = tokens(&db.s(t, 56));
        if s.is_empty() {
            s = match tt {
                0x27 => attr(s_e3, "SheetName1"),
                0x17 => attr(s_e3, "DocumentNumber"),
                0x28 => attr(s_e3, "SheetFunction"),
                0x270 => attr(s_e3, "PanelName"),
                0x1f => total.to_string(),
                _ => String::new(),
            };
        }
        if s.trim().is_empty() {
            continue;
        }
        let rot = db.f4(t, 92);
        let h = db.f8(t, 32);
        let (ha, va) = (db.byte(t, 42), db.byte(t, 44));
        let hh = (h / 10.0) as f32;
        let id = p.alloc();
        let boxed = db.byte(t, 89) == 1;
        let mut ft = FreeText { id, sheet, x: 0.0, y: 0.0, h: hh, text: s.replace("\r\n", "\n"), style: TextStyle::default(), w: 0.0, bh: 0.0, vertical: false };
        let lines = ft.text.lines().count().max(1) as f64;
        if rot.abs() > 1.0 {
            let ((px, py), al, vertical) = place(db.f8(t, 16), db.f8(t, 24), h, ha, va, rot, &ft.text);
            let [x, y] = pg.p(px, py);
            let len = ft.text.lines().map(|l| crate::render::styled_text_width(l, hh, &ft.style)).fold(0.0f32, f32::max);
            if vertical {
                ft.vertical = true;
                ft.x = x;
                ft.y = match al { Align::Left => y, Align::Center => y + len / 2.0, Align::Right => y + len };
            } else {
                ft.x = match al { Align::Left => x, Align::Center => x - len / 2.0, Align::Right => x - len };
                ft.y = y;
            }
        } else if boxed {
            let (x0, y0, x1, y1) = (db.f8(t, 96), db.f8(t, 104), db.f8(t, 112), db.f8(t, 120));
            let lo = pg.p(x0.min(x1), y0.max(y1));
            let hi = pg.p(x0.max(x1), y0.min(y1));
            ft.x = lo[0] + crate::render::TEXT_PAD;
            ft.w = hi[0] - lo[0];
            ft.bh = hi[1] - lo[1];
            ft.y = lo[1] + hh * 0.7;
            ft.style.align = align(ha);
            ft.style.valign = match va { 2 => VAlign::Middle, 1 => VAlign::Bottom, _ => VAlign::Top };
        } else {
            // the anchor is the bottom line's baseline (va 1), the middle or the top
            let pitch = h * 1.4;
            let top_base = match va {
                2 => db.f8(t, 24) + (lines - 1.0) * pitch / 2.0 - h / 2.0,
                3 => db.f8(t, 24) - h,
                _ => db.f8(t, 24) + (lines - 1.0) * pitch,
            };
            let [x, y] = pg.p(db.f8(t, 16), top_base + 0.44 * h);
            let w = ft.text.lines().map(|l| crate::render::styled_text_width(l, hh, &ft.style)).fold(0.0f32, f32::max);
            ft.x = match align(ha) { Align::Left => x, Align::Center => x - w / 2.0, Align::Right => x - w };
            ft.y = y;
        }
        p.texts.insert(id, ft);
        sum.texts += 1;
    }

    // --- symbols without a device (cable cores, graphics): their graphics as shapes ---
    for &y in &placed {
        let ds = db.u(y, 52);
        if db.has(ds) || is_frame(y) || sym_name(y).starts_with('.') {
            continue;
        }
        let sheet = sheet_id[&db.u(y, 56)];
        let (ox, oy) = (db.f8(y, 32), db.f8(y, 40));
        add_prims(&mut p, sheet, pg, ox, oy, &prims(&db, db.u(y, 60)));
    }

    // --- wires ---
    let mut node_at: HashMap<(Id, i64, i64), Id> = HashMap::new();
    for &w in db.all(T_WIRE) {
        let Some(&sheet) = sheet_id.get(&db.u(w, 88)) else { continue };
        let a = pg.p(db.f8(w, 16), db.f8(w, 24));
        let b = pg.p(db.f8(w, 32), db.f8(w, 40));
        if (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01 {
            continue;
        }
        let mut node = |q: [f32; 2], p: &mut Project| -> Id {
            let k = (sheet, (q[0] * 100.0).round() as i64, (q[1] * 100.0).round() as i64);
            if let Some(&n) = node_at.get(&k) {
                return n;
            }
            let id = p.alloc();
            p.nodes.insert(id, Node { id, sheet, x: q[0], y: q[1] });
            node_at.insert(k, id);
            id
        };
        let (na, nb) = (node(a, &mut p), node(b, &mut p));
        let id = p.alloc();
        p.wires.insert(id, Wire { id, sheet, a: na, b: nb, color: String::new(), section: String::new() });
        sum.wires += 1;
    }

    // --- fields ---
    for &f in db.all(T_SHEET) {
        if !db.s(f, 12).starts_with("FIELD_SHEET") {
            continue;
        }
        let top = db.u(f, 196);
        if !db.is(top, T_PLACED) {
            continue;
        }
        let Some(&sheet) = sheet_id.get(&db.u(top, 56)) else { continue };
        let (x1, y1, x2, y2) = (db.f8(f, 80), db.f8(f, 88), db.f8(f, 96), db.f8(f, 104));
        let a = pg.p(x1.min(x2), y1.max(y2));
        let b = pg.p(x1.max(x2), y1.min(y2));
        let id = p.alloc();
        p.fields.insert(id, Field { id, sheet, lo: a, hi: b, hla: strip(&db.s(f, 64), '='), loc: strip(&db.s(f, 68), '+'), text: String::new(), color: None, style: LineStyle::Dashed, width: 0.0 });
    }

    // --- sheet-level lines, boxes and pictures ---
    for &g in db.all(T_SHEETGR) {
        let Some(&sheet) = sheet_id.get(&db.u(g, 96)) else { continue };
        let kind = db.u(g, 12) >> 16;
        let (a, b) = (pg.p(db.f8(g, 16), db.f8(g, 24)), pg.p(db.f8(g, 32), db.f8(g, 40)));
        let style = ShapeStyle { width: 0.25, color: color(db.byte(g, 90)), line: line_style(db.byte(g, 88)), fill: None };
        match kind {
            1 | 3 => {
                let id = p.alloc();
                p.shapes.insert(id, SheetShape { id, sheet, kind: if kind == 1 { ShapeKind::Line } else { ShapeKind::Rect }, pts: vec![a, b], style });
            }
            12 if db.is(db.u(g, 152), T_PNG) => {
                if let Some(img) = decode_png(&db.pay(db.u(g, 152))[4..]) {
                    let id = p.alloc();
                    let (lo, hi) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
                    let name = db.s(g, 100).rsplit(['/', '\\']).next().unwrap_or("image").to_string();
                    p.images.insert(id, SheetImage { id, sheet, x: lo[0], y: lo[1], w: hi[0] - lo[0], h: hi[1] - lo[1], name, image: img, dxf: None });
                }
            }
            _ => {}
        }
    }
    // lists E³ generates when it draws them (terminal lists, parts lists): their tables are
    // not in the file, so they become Ohmline's own report sheets, made from the imported data
    let mut kinds: Vec<ReportKind> = vec![];
    let doc_types: Vec<(Id, String)> = sheets.iter().map(|&(_, s)| (sheet_id[&s], attr(s, ".DOCUMENT_TYPE"))).collect();
    for (id, dt) in doc_types {
        let Some(kind) = ReportKind::ALL.into_iter().find(|k| k.title().eq_ignore_ascii_case(dt.trim())) else { continue };
        p.texts.retain(|_, t| t.sheet != id);
        p.shapes.retain(|_, t| t.sheet != id);
        p.images.retain(|_, t| t.sheet != id);
        p.fields.retain(|_, t| t.sheet != id);
        p.wires.retain(|_, t| t.sheet != id);
        p.nodes.retain(|_, t| t.sheet != id);
        let gone: Vec<Id> = p.gates.values().filter(|g| g.sheet == Some(id)).map(|g| g.id).collect();
        for g in gone {
            p.gates.remove(&g);
        }
        if kinds.contains(&kind) {
            p.sheets.retain(|s| s.id != id);
        } else if let Some(sh) = p.sheets.iter_mut().find(|s| s.id == id) {
            sh.doc_type = DocType::Report;
            sh.report = Some(kind);
            sh.frame_name = None;
            sh.characteristic = kind.title().into();
            sh.title = kind.title().into();
            kinds.push(kind);
        }
    }
    if !kinds.is_empty() {
        crate::reports::regenerate_reports(&mut p, &kinds);
    }
    p.touch();
    Ok((p, sum))
}

struct Ctx<'a> {
    db: &'a Db<'a>,
    nodes_of: &'a HashMap<u32, Vec<u32>>,
    texts_of: &'a HashMap<u32, Vec<u32>>,
    attrs: &'a HashMap<u32, Vec<(String, String)>>,
}

/// The library symbol for an E³ symbol type, made from its first placement.
fn make_symbol(c: &Ctx, syms: &mut HashMap<u32, SymInfo>, y: u32, p: &mut Project, sum: &mut Summary) -> String {
let (db, nodes_of, texts_of) = (c.db, c.nodes_of, c.texts_of);
let ttype = |t: u32| db.u(t, 40) & 0xffff;
    let st = db.u(y, 60);
    if let Some(si) = syms.get(&st) {
        return si.name.clone();
    }
    let raw = db.s(st, 12);
    let name = format!("E3:{}", raw.replace('\u{b6}', " "));
    let (ox, oy) = (db.f8(y, 32), db.f8(y, 40));
    let mut graphics = vec![];
    for pr in prims(&db, st) {
        match pr {
            Prim::Line { a, b, style, color: c } => {
                let (a, b) = (sym_p(a.0, a.1), sym_p(b.0, b.1));
                let (line, color) = (line_style(style), color(c));
                graphics.push(if line == LineStyle::Solid && color.is_none() { Graphic::Line { a, b } } else { Graphic::Path { pts: vec![a, b], closed: false, line, color, fill: None } });
            }
            Prim::Circle { c, r, style, color: cc, fill } => {
                let (line, color) = (line_style(style), color(cc));
                let (cx, cy) = (c.0, c.1);
                if line == LineStyle::Solid && color.is_none() && fill.is_none() {
                    graphics.push(Graphic::Circle { c: sym_p(cx, cy), r: (r / 10.0) as f32, fill: false });
                } else if line == LineStyle::Solid && color.is_none() && fill == Some([0, 0, 0]) {
                    graphics.push(Graphic::Circle { c: sym_p(cx, cy), r: (r / 10.0) as f32, fill: true });
                } else {
                    let pts = (0..32).map(|i| {
                        let a = i as f64 * std::f64::consts::TAU / 32.0;
                        sym_p(cx + r * a.cos(), cy + r * a.sin())
                    });
                    graphics.push(Graphic::Path { pts: pts.collect(), closed: true, line, color, fill });
                }
            }
            Prim::Poly { pts, closed, fill, style, color: c } => {
                let pts: Vec<[f32; 2]> = pts.iter().map(|q| sym_p(q.0, q.1)).collect();
                let (line, color) = (line_style(style), color(c));
                graphics.push(if line == LineStyle::Solid && color.is_none() && fill.is_none() {
                    Graphic::Poly { pts, closed, fill: false }
                } else {
                    Graphic::Path { pts, closed, line, color, fill }
                });
            }
            Prim::Image { .. } => {}
        }
    }
    // fixed texts of the symbol (not the ones a placed text stands in for)
    let own: Vec<(f64, f64)> = texts_of.get(&y).into_iter().flatten().map(|&t| (db.f8(t, 16), db.f8(t, 24))).collect();
    for t in db.chain(db.u(st, 100), T_STEXT, 60) {
        if db.u(t, 48) & 0xffff != 1 {
            continue;
        }
        let s = tokens(&db.s(t, 52));
        let (x, ty) = (db.f8(t, 16), db.f8(t, 24));
        if s.trim().is_empty() || own.iter().any(|&(a, b)| (ox + x - a).abs() < 6.0 && (oy + ty - b).abs() < 6.0) {
            continue;
        }
        let h = db.f8(t, 32);
        let ((px, py), al, vertical) = place(x, ty, h, db.byte(t, 40), db.byte(t, 44), db.f4(t, 68), &s);
        graphics.push(Graphic::Label { p: sym_p(px, py), h: (h / 10.0) as f32, text: s, align: al, vertical });
    }
    // connection points from the placement
    let mut nodes: Vec<(f64, f64)> = vec![];
    for &n in nodes_of.get(&y).into_iter().flatten() {
        let q = (db.f8(n, 16) - ox, db.f8(n, 24) - oy);
        if !nodes.iter().any(|m| (m.0 - q.0).abs() < 0.5 && (m.1 - q.1).abs() < 0.5) {
            nodes.push(q);
        }
    }
    let mut texts = vec![];
    let mut slots = vec![];
    let mut seen: HashMap<u32, usize> = HashMap::new();
    for &t in texts_of.get(&y).into_iter().flatten() {
        let tt = ttype(t);
        let Some(kind) = slot_type(tt) else { continue };
        if kind == TextType::PinName || (kind == TextType::DeviceTag && raw.to_uppercase().contains("MASTER")) {
            continue;
        }
        let k = seen.entry(tt).or_insert(0);
        slots.push((tt, *k));
        *k += 1;
        let h = db.f8(t, 32);
        let (x, ty) = (db.f8(t, 16) - ox, centre_y(db.f8(t, 24), h, db.byte(t, 44)) - oy);
        let [sx, sy] = sym_p(x, ty);
        texts.push(TextSlot { ttype: kind, x: sx, y: sy, h: (h / 10.0) as f32, align: align(db.byte(t, 42)), node: None, text: String::new() });
    }
    // pin names: the texts on the placement's connection points
    for &n in nodes_of.get(&y).into_iter().flatten() {
        for &t in texts_of.get(&n).into_iter().flatten() {
            if ttype(t) != 3 {
                continue;
            }
            let q = (db.f8(n, 16) - ox, db.f8(n, 24) - oy);
            let Some(no) = nodes.iter().position(|m| (m.0 - q.0).abs() < 0.5 && (m.1 - q.1).abs() < 0.5) else { continue };
            if texts.iter().any(|s: &TextSlot| s.node == Some(no as u32 + 1)) {
                continue;
            }
            let h = db.f8(t, 32);
            let [sx, sy] = sym_p(db.f8(t, 16) - ox, centre_y(db.f8(t, 24), h, db.byte(t, 44)) - oy);
            texts.push(TextSlot { ttype: TextType::PinName, x: sx, y: sy, h: (h / 10.0) as f32, align: align(db.byte(t, 42)), node: Some(no as u32 + 1), text: String::new() });
        }
    }
    let kind = if raw.starts_with("DESTINATION") || raw.starts_with("SOURCE") { SymKind::SignalRef } else { SymKind::Normal };
    if kind == SymKind::SignalRef {
        // where E³ writes the cross-reference to the other end
        let at = if raw.starts_with("SOURCE") { sym_p(5.0, 170.0) } else { sym_p(-158.0, -19.0 + 8.0) };
        texts.push(TextSlot { ttype: TextType::SheetRef, x: at[0], y: at[1], h: 2.0, align: Align::Left, node: None, text: String::new() });
    }
    let desc = c.attrs.get(&st).and_then(|v| v.iter().find(|(n, _)| n == "Description")).map(|x| x.1.clone()).unwrap_or_default();
    p.library.symbols.retain(|s| s.name != name);
    p.library.symbols.push(SymbolDef {
        name: name.clone(),
        version: 1,
        class: "E3 import".into(),
        description: desc,
        kind,
        graphics,
        nodes: nodes.iter().enumerate().map(|(i, q)| { let [x, y] = sym_p(q.0, q.1); SymNode { no: i as u32 + 1, x, y, dir: PinDir::Any } }).collect(),
        texts,
        bounds: None,
    });
    sum.symbols += 1;
    syms.insert(st, SymInfo { name: name.clone(), nodes, slots });
    name
}

/// Symbol graphics drawn as sheet shapes (and pictures) at an E³ origin.
fn add_prims(p: &mut Project, sheet: Id, pg: Page, ox: f64, oy: f64, pr: &[Prim]) {
    for q in pr {
        let id = p.alloc();
        let shape = |kind, pts, style| SheetShape { id, sheet, kind, pts, style };
        match q {
            Prim::Line { a, b, style, color: c } => {
                let st = ShapeStyle { width: 0.25, color: color(*c), line: line_style(*style), fill: None };
                p.shapes.insert(id, shape(ShapeKind::Line, vec![pg.p(ox + a.0, oy + a.1), pg.p(ox + b.0, oy + b.1)], st));
            }
            Prim::Circle { c, r, style, color: col, fill } => {
                let st = ShapeStyle { width: 0.25, color: color(*col), line: line_style(*style), fill: *fill };
                p.shapes.insert(id, shape(ShapeKind::Ellipse, vec![pg.p(ox + c.0 - r, oy + c.1 + r), pg.p(ox + c.0 + r, oy + c.1 - r)], st));
            }
            Prim::Poly { pts, closed, fill, style, color: c } => {
                let col = color(*c);
                let st = ShapeStyle { width: 0.25, color: col, line: line_style(*style), fill: *fill };
                let v: Vec<[f32; 2]> = pts.iter().map(|q| pg.p(ox + q.0, oy + q.1)).collect();
                if *closed {
                    p.shapes.insert(id, shape(ShapeKind::Polygon, v, st));
                } else {
                    // an open polyline: one line per segment
                    for (k, w) in v.windows(2).enumerate() {
                        let id2 = if k == 0 { id } else { p.alloc() };
                        p.shapes.insert(id2, SheetShape { id: id2, sheet, kind: ShapeKind::Line, pts: vec![w[0], w[1]], style: st });
                    }
                }
            }
            Prim::Image { lo, hi, png } => {
                if let Some(img) = decode_png(png) {
                    let (a, b) = (pg.p(ox + lo.0, oy + hi.1), pg.p(ox + hi.0, oy + lo.1));
                    p.images.insert(id, SheetImage { id, sheet, x: a[0], y: a[1], w: b[0] - a[0], h: b[1] - a[1], name: "image".into(), image: img, dxf: None });
                }
            }
        }
    }
}

/// A plot frame from a placed frame symbol: its graphics, pictures and fixed texts (the
/// title-block values are the sheets' own texts). Zones follow the frame's grid labels.
/// Placed texts of a frame that the frame itself carries: title-block fields as placeholders,
/// and texts that read the same on every sheet the frame is on as fixed texts. Returns the
/// texts it takes, so they are not also written on the sheets.
fn frame_placed_texts(db: &Db, all: &[u32], pg: Page, texts_of: &HashMap<u32, Vec<u32>>, out: &mut Vec<FrameText>) -> std::collections::HashSet<u32> {
    let mut taken = std::collections::HashSet::new();
    let Some(&y0) = all.first() else { return taken };
    let key = |t: u32| (db.u(t, 40) & 0xffff, (db.f8(t, 16) * 10.0).round() as i64, (db.f8(t, 24) * 10.0).round() as i64);
    for &t in texts_of.get(&y0).into_iter().flatten() {
        let tt = db.u(t, 40) & 0xffff;
        let ph = match tt {
            0x18 => Some("{sheet}"),
            0x1f => Some("{pages}"),
            0x22 => Some("={hla}"),
            0x23 => Some("+{loc}"),
            0x27 => Some("{characteristic}"),
            0x28 => Some("{title1}"),
            0x270 => Some("{title2}"),
            0x17 => Some("{attr:Drawing number}"),
            0x455 | 0x3fe => None,
            _ => Some(""),
        };
        let Some(ph) = ph else { continue };
        let k = key(t);
        // the same text at the same place on every sheet of this frame
        let same: Vec<u32> = all.iter().filter_map(|y| texts_of.get(y).into_iter().flatten().copied().find(|&u| key(u) == k)).collect();
        let text = if !ph.is_empty() {
            ph.to_string()
        } else {
            let v = tokens(&db.s(t, 56));
            if same.len() != all.len() || same.iter().any(|&u| tokens(&db.s(u, 56)) != v) {
                continue;
            }
            v
        };
        taken.extend(same);
        if text.trim().is_empty() {
            continue;
        }
        let h = db.f8(t, 32);
        let ((px, py), al, vertical) = place(db.f8(t, 16), db.f8(t, 24), h, db.byte(t, 42), db.byte(t, 44), db.f4(t, 92), &text);
        let at = pg.p(px, py);
        out.push(FrameText { x: at[0], y: at[1], text, size: (h / 10.0) as f32, align: al, vertical, color: None, scope: FrameScope::All, bold: false });
    }
    taken
}

fn build_frame(db: &Db, all: &[u32], pg: Page, texts_of: &HashMap<u32, Vec<u32>>, taken: &mut std::collections::HashSet<u32>) -> FrameDef {
    let y = all[0];
    let st = db.u(y, 60);
    let (ox, oy) = (db.f8(y, 32), db.f8(y, 40));
    let name = format!("E3 {}", db.s(st, 12));
    let mut g = vec![];
    let mut images = vec![];
    let scope = FrameScope::All;
    for q in prims(db, st) {
        match q {
            Prim::Line { a, b, style, color: c } => g.push(FrameGraphic::Line { a: pg.p(ox + a.0, oy + a.1), b: pg.p(ox + b.0, oy + b.1), width: 0.25, style: line_style(style), color: color(c), scope }),
            Prim::Circle { c, r, style, color: col, fill } => g.push(FrameGraphic::Circle { c: pg.p(ox + c.0, oy + c.1), r: (r / 10.0) as f32, width: 0.25, style: line_style(style), color: color(col), fill, scope }),
            Prim::Poly { pts, closed, fill, style, color: c } => {
                let col = color(c);
                g.push(FrameGraphic::Poly { pts: pts.iter().map(|q| pg.p(ox + q.0, oy + q.1)).collect(), closed, width: 0.25, style: line_style(style), color: col, fill, scope })
            }
            Prim::Image { lo, hi, png } => {
                if let Some(image) = decode_png(&png) {
                    let (a, b) = (pg.p(ox + lo.0, oy + hi.1), pg.p(ox + hi.0, oy + lo.1));
                    images.push(FrameImage { x: a[0], y: a[1], w: b[0] - a[0], h: b[1] - a[1], name: "image".into(), image, scope });
                }
            }
        }
    }
    // fixed texts, but not where a placed text of the frame stands in for them
    let own: Vec<(f64, f64)> = texts_of.get(&y).into_iter().flatten().map(|&t| (db.f8(t, 16), db.f8(t, 24))).collect();
    let mut texts = vec![];
    let (mut cols, mut rows): (Vec<f32>, Vec<f32>) = (vec![], vec![]);
    for t in db.chain(db.u(st, 100), T_STEXT, 60) {
        let s = tokens(&db.s(t, 52));
        let (x, ty) = (ox + db.f8(t, 16), oy + db.f8(t, 24));
        if s.trim().is_empty() || own.iter().any(|&(a, b)| (x - a).abs() < 6.0 && (ty - b).abs() < 6.0) {
            continue;
        }
        let h = db.f8(t, 32);
        let ((px, py), al, vertical) = place(x, ty, h, db.byte(t, 40), db.byte(t, 44), db.f4(t, 68), &s);
        let at = pg.p(px, py);
        if !vertical && s.len() == 1 && s.chars().all(|c| c.is_ascii_uppercase()) {
            rows.push(at[1]);
        }
        if !vertical && s.len() <= 2 && s.chars().all(|c| c.is_ascii_digit()) {
            cols.push(at[0]);
        }
        texts.push(FrameText { x: at[0], y: at[1], text: s, size: (h / 10.0) as f32, align: al, vertical, color: None, scope, bold: false });
    }
    taken.extend(frame_placed_texts(db, all, pg, texts_of, &mut texts));
    // the grid labels are usually placed texts of the frame (types 0x441 columns, 0x442 rows)
    for &t in texts_of.get(&y).into_iter().flatten() {
        let tt = db.u(t, 40) & 0xffff;
        if tt != 0x441 && tt != 0x442 {
            continue;
        }
        let h = db.f8(t, 32);
        let at = pg.p(db.f8(t, 16), centre_y(db.f8(t, 24), h, db.byte(t, 44)));
        if tt == 0x441 { cols.push(at[0]) } else { rows.push(at[1]) }
    }
    // zones: boundaries half-way between the grid labels
    let bounds = |mut v: Vec<f32>| -> Vec<f32> {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        if v.len() < 2 {
            return vec![];
        }
        let step = (v[v.len() - 1] - v[0]) / (v.len() - 1) as f32;
        (0..=v.len()).map(|i| v[0] - step / 2.0 + step * i as f32).collect()
    };
    let (zx, zy) = (bounds(cols), bounds(rows));
    let border = if zx.len() > 1 && zy.len() > 1 { [zx[0], zy[0], zx[zx.len() - 1], zy[zy.len() - 1]] } else { [0.0, 0.0, (4200.0 / 10.0) as f32, (pg.h / 10.0) as f32] };
    // the title block: the highest long horizontal line in the bottom quarter; the note strip:
    // the leftmost long vertical line in the left tenth
    let (bw, bh) = (border[2] - border[0], border[3] - border[1]);
    let (mut title_h, mut strip_w) = (0.0f32, 0.0f32);
    for q in &g {
        if let FrameGraphic::Line { a, b, .. } = q {
            if (a[1] - b[1]).abs() < 0.2 && (a[0] - b[0]).abs() > 0.6 * bw && a[1] > border[3] - 0.25 * bh && a[1] < border[3] - 1.0 {
                title_h = title_h.max(border[3] - a[1]);
            }
            if (a[0] - b[0]).abs() < 0.2 && (a[1] - b[1]).abs() > 0.6 * bh && a[0] < border[0] + 0.1 * bw && a[0] > border[0] + 1.0 {
                strip_w = strip_w.max(a[0] - border[0]);
            }
        }
    }
    let border = Some(border);
    FrameDef {
        name,
        description: "Plot frame imported from E3".into(),
        paper: Paper::A3,
        columns: zx.len().saturating_sub(1).max(1) as u32,
        rows: zy.len().saturating_sub(1).max(1) as u32,
        title_h,
        cells: vec![],
        strip_w,
        cover_cells: vec![],
        graphics: g,
        texts,
        images,
        dxf_groups: vec![],
        version: FRAME_VERSION,
        template: FrameTemplate::Classic,
        border,
        zone_x: zx,
        zone_y: zy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal `.e3s`: header, one record stream, records built from (id, payload).
    fn file(recs: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut body = vec![];
        for (id, pay) in recs {
            let mut r = vec![];
            r.extend_from_slice(&((4 + pay.len()) as u32).to_le_bytes());
            r.extend_from_slice(&id.to_le_bytes());
            r.extend_from_slice(pay);
            while r.len() % 4 != 0 {
                r.push(0);
            }
            body.extend(r);
        }
        let mut d = vec![0u8; 0x1020];
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&(body.len() as u32).to_le_bytes());
        d.extend_from_slice(&[0u8; 8]);
        d.extend(body);
        d
    }
    fn string(s: &str) -> Vec<u8> {
        let mut p = vec![0x24, 0, 0, 0];
        for u in s.encode_utf16() {
            p.extend_from_slice(&u.to_le_bytes());
        }
        p.extend_from_slice(&[0, 0]);
        p
    }
    fn obj(t: u16, len: usize, words: &[(usize, u32)], dbls: &[(usize, f64)]) -> Vec<u8> {
        let mut p = vec![0u8; len];
        p[..2].copy_from_slice(&t.to_le_bytes());
        for &(k, v) in words {
            p[k..k + 4].copy_from_slice(&v.to_le_bytes());
        }
        for &(k, v) in dbls {
            p[k..k + 8].copy_from_slice(&v.to_le_bytes());
        }
        p
    }

    #[test]
    fn g36_fill_colour_and_dash_style_of_symbol_shapes() {
        let pts = |n: usize| {
            let mut v = obj(T_POINTS, 48 + 16 * n, &[], &[]);
            for i in 0..n {
                v[48 + 16 * i..56 + 16 * i].copy_from_slice(&(i as f64 * 10.0).to_le_bytes());
                v[56 + 16 * i..64 + 16 * i].copy_from_slice(&((i % 2) as f64 * 10.0).to_le_bytes());
            }
            v
        };
        let shape = |next: u32, look: u32, fill: u32, geo: u32| obj(T_GRAPH, 100, &[(12, 7), (64, look), (68, next), (72, fill), (76, geo)], &[]);
        let recs = vec![
            (50, obj(5, 120, &[(96, 60)], &[])),
            // a solid black polygon with a fill record (green fill): filled
            (60, shape(61, 1 | (58 << 16), 70, 80)),
            // a red long-dashed polygon without one, as a legend table cell: an outline only
            (61, shape(0, 4 | (13 << 16), 0, 81)),
            (70, obj(T_FILL, 16, &[(12, 58)], &[])),
            (80, pts(4)),
            (81, pts(4)),
        ];
        let bytes = file(&recs);
        let db = Db::parse(&bytes).unwrap();
        let pr = prims(&db, 50);
        assert_eq!(pr.len(), 2);
        let Prim::Poly { fill, closed, .. } = &pr[0] else { panic!() };
        assert_eq!((*fill, *closed), (Some([0, 182, 0]), true));
        let Prim::Poly { fill, style, color: c, .. } = &pr[1] else { panic!() };
        assert_eq!(*fill, None);
        assert_eq!((line_style(*style), color(*c)), (LineStyle::Dashed, Some([255, 0, 0])));
        assert_eq!((line_style(2), line_style(3), color(0), color(19)), (LineStyle::Dotted, LineStyle::DashDot, None, None));
    }

    /// The project saves and opens again unchanged.
    fn assert_round_trip(p: &Project) {
        let js = serde_json::to_string(p).unwrap();
        let back: Project = serde_json::from_str(&js).unwrap();
        assert!(js == serde_json::to_string(&back).unwrap(), "project changed on save and reopen");
    }

    #[test]
    fn g36_reads_sheets_and_wires_of_an_e3s_file() {
        let d = file(&[
            (100, string("1#64")),
            (101, string("=K14")),
            (200, obj(T_SHEET, 200, &[(12, 100), (64, 101)], &[])),
            (300, obj(T_WIRE, 96, &[(88, 200)], &[(16, 1000.0), (24, 2000.0), (32, 1500.0), (40, 2000.0)])),
            (301, obj(T_WIRE, 96, &[(88, 200)], &[(16, 1500.0), (24, 2000.0), (32, 1500.0), (40, 1000.0)])),
        ]);
        let db = Db::parse(&d).unwrap();
        assert_eq!(db.len(), 5);
        assert_eq!(db.s(200, 12), "1#64");
        let (p, sum) = import("demo.e3s", &d, Library::default()).unwrap();
        assert_eq!(p.name, "demo");
        assert_eq!((sum.sheets, sum.wires), (1, 2));
        assert_eq!(p.sheets[0].name, "1");
        assert_eq!(p.sheets[0].hla, "K14");
        // 0.1 mm with y up → mm with y down on an A3 page; the shared corner is one node
        assert_eq!(p.nodes.len(), 3);
        assert!(p.nodes.values().any(|n| (n.x - 100.0).abs() < 1e-3 && (n.y - 97.0).abs() < 1e-3));
        assert!(Db::parse(&[0u8; 0x3000]).is_err());
        // it saves and opens as an ordinary project
        assert_round_trip(&p);
    }

    #[test]
    fn g36_text_tokens_and_rotation() {
        assert_eq!(tokens("&#410;/1 &#411;"), "Sheet Sh.");
        // upward text: anchored on its centre line, left of the baseline
        let ((x, y), a, v) = place(100.0, 50.0, 10.0, 1, 1, 90.0, "AB");
        assert!(v && a == Align::Left && (x - 95.6).abs() < 1e-6 && y == 50.0);
        // turned 180°: written readably, right-aligned at the same point
        let (_, a, v) = place(100.0, 50.0, 10.0, 1, 1, 180.0, "AB");
        assert!(!v && a == Align::Right);
    }

    /// The whole of a real project: `E3S_FILE=path cargo test --bins e3s -- --ignored`.
    #[test]
    #[ignore]
    fn g36_real_file() {
        let Ok(path) = std::env::var("E3S_FILE") else { return };
        let bytes = std::fs::read(&path).unwrap();
        let (p, sum) = import(&path, &bytes, Library::default()).unwrap();
        println!("{sum:?}");
        assert_eq!(sum.unmapped_nodes, 0);
        assert!(p.gates.values().all(|g| p.gate_def(g).is_some()));
        let d = crate::engine::compute(&p);
        assert!(!d.potentials.is_empty());
        assert_round_trip(&p);
    }
}
