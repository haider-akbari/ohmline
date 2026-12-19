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
use std::collections::{BTreeMap, BTreeSet, HashMap};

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
const T_PART: u16 = 2;
const T_ITEM: u16 = 3;
const T_ITEMPIN: u16 = 4;
const T_FILL: u16 = 124;
/// E³'s letter widths as its PDFs draw them, by the width class a text stores (t31 byte 44,
/// t7 byte 42): normal 94 %, narrow 65 %, wide 127 %.
const TEXT_W: f32 = 0.94;
const FRAME_TEXT_W: f32 = 0.65;
const WIDE_TEXT_W: f32 = 1.27;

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
            let Some(e) = s.checked_add(len as usize) else { continue };
            if len < 16 || e > d.len() || rd(o) != Some(0) || rd(o + 8) != Some(0) {
                continue;
            }
            let mut q = s;
            let mut ok = true;
            for _ in 0..8 {
                let Some(l) = rd(q) else { ok = false; break };
                let Some(end) = (l as usize).checked_add(4).and_then(|x| q.checked_add(x)) else {
                    ok = false;
                    break;
                };
                if l < 4 || end > e {
                    ok = false;
                    break;
                }
                let Some(next_q) = (l as usize).checked_add(7).and_then(|x| q.checked_add(x & !3)) else {
                    ok = false;
                    break;
                };
                q = next_q;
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
            let Some(e) = s.checked_add(len as usize) else { break };
            if len == 0 || e > d.len() {
                break;
            }
            let mut q = s;
            while q.checked_add(8).map(|x| x <= e).unwrap_or(false) {
                let l = rd(q).unwrap_or(0) as usize;
                let Some(end) = l.checked_add(4).and_then(|x| q.checked_add(x)) else { break };
                if l < 4 || end > e {
                    break;
                }
                let id = rd(q + 4).unwrap_or(0);
                if db.at.insert(id, (q + 8, end)).is_none() {
                    db.order.push(id);
                }
                let Some(next_q) = l.checked_add(7).and_then(|x| q.checked_add(x & !3)) else { break };
                q = next_q;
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
        let p = self.pay(id).get(4..)?;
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
    /// devices without an E³ part: left out of the parts list, as E³ does
    pub no_part: usize,
    /// devices whose article number is the E³ part name (no ArticleNumber attribute)
    pub article_from_part: usize,
    /// devices whose part has no Supplier / Description attribute
    pub no_description: usize,
}

// --- geometry -----------------------------------------------------------------------------

/// E³ sheet coordinates (0.1 mm, y up) → sheet millimetres (y down).
#[derive(Clone, Copy)]
struct Page {
    w: f64,
    h: f64,
    paper: Paper,
}
impl Page {
    fn from_height(h: f64) -> Self {
        let paper = match h.round() as u32 {
            2100 => Paper::A4,
            2970 => Paper::A3,
            4200 => Paper::A2,
            5940 => Paper::A1,
            _ => Paper::A0,
        };
        let w = paper.size()[0] as f64 * 10.0;
        Self { w, h, paper }
    }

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
                if let Some(png) = db.pay(geo).get(4..) {
                    let (ax, ay, bx, by) = (db.f8(g, 16), db.f8(g, 24), db.f8(g, 32), db.f8(g, 40));
                    out.push(Prim::Image { lo: (ax.min(bx), ay.min(by)), hi: (ax.max(bx), ay.max(by)), png: png.to_vec() });
                }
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
                // (M25: a '/' without digits after it is text of its own)
                if rest.starts_with('/') {
                    let n = rest[1..].chars().take_while(|c| c.is_ascii_digit()).count();
                    if n > 0 {
                        rest = &rest[1 + n..];
                    }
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
        14 => Some(TextType::Hla),
        15 => Some(TextType::Location),
        16 => Some(TextType::RefToMaster),
        18 => Some(TextType::RefToSlave),
        0x42e => Some(TextType::SlavePin),
        _ => None,
    }
}

struct SymInfo {
    name: String,
    /// node positions relative to the symbol origin (E³ units), numbered from 1
    nodes: Vec<(f64, f64)>,
    /// text slots, in the order of the symbol's texts: (E³ text type, occurrence, E³ slot
    /// number)
    slots: Vec<(u32, usize, u32)>,
}

/// A library symbol for a symbol type the drawing never places (a slave kept off the
/// sheets): its name only.
fn stub_symbol(p: &mut Project, raw: &str) -> String {
    let name = format!("E3:{}", raw.replace('\u{b6}', " "));
    if p.library.symbol(&name).is_none() {
        std::sync::Arc::make_mut(&mut p.library).symbols.push(SymbolDef { name: name.clone(), version: 1, class: "E3 import".into(), description: "Not placed in the drawing".into(), kind: SymKind::Normal, graphics: vec![], nodes: vec![], texts: vec![], bounds: None });
    }
    name
}

/// Where E³ draws a placed text: its stored box when it has one (E³ keeps the box the text
/// takes on the sheet), else from its anchor. Returns the sheet point Ohmline anchors the
/// text on (vertical centre of the first line; for upward text the middle of its column),
/// the alignment along the line, and whether it is written upwards.
fn text_at(db: &Db, t: u32, pg: Page) -> ([f32; 2], Align, bool) {
    let ((x, y), a, v) = text_e3(db, t);
    (pg.p(x, y), a, v)
}

/// `text_at` in E³ units (y up).
fn text_e3(db: &Db, t: u32) -> ((f64, f64), Align, bool) {
    let (x, y, h) = (db.f8(t, 16), db.f8(t, 24), db.f8(t, 32));
    let rot = db.f4(t, 92);
    let al = align(db.byte(t, 42));
    let text = db.s(t, 56);
    let mut bx = (db.f8(t, 96), db.f8(t, 104), db.f8(t, 112), db.f8(t, 120));
    let r = ((rot.round() as i32 % 360) + 360) % 360;
    // a turned text whose box E³ kept unturned (one line high, from the anchor up): turn
    // the box about the anchor
    if r != 0 && (bx.1 - y).abs() < 0.5 && (bx.3 - bx.1 - h).abs() < 0.5 && bx.2 > bx.0 {
        let (c, sn) = ((r as f64).to_radians().cos().round(), (r as f64).to_radians().sin().round());
        let turn = |px: f64, py: f64| (x + (px - x) * c - (py - y) * sn, y + (px - x) * sn + (py - y) * c);
        let (a, b) = (turn(bx.0, bx.1), turn(bx.2, bx.3));
        bx = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
    }
    if bx.2 > bx.0 && bx.3 > bx.1 {
        if (45..=134).contains(&r) || (225..=314).contains(&r) {
            return (((bx.0 + bx.2) / 2.0, (bx.1 + bx.3) / 2.0), Align::Center, true);
        }
        let ax = match al {
            Align::Left => bx.0,
            Align::Center => (bx.0 + bx.2) / 2.0,
            Align::Right => bx.2,
        };
        // the first line at the top of the box
        return ((ax, bx.3 - h / 2.0), al, false);
    }
    place(x, y, h, db.byte(t, 42), 1, rot, &text)
}

const T_XFORM: u16 = 171;
const IDENT: [f64; 4] = [1.0, 0.0, 0.0, 1.0];

/// The turn and mirror of a placement (its t171 record: angle, then a matrix with rows at
/// 16 and 48), as `[m00, m01, m10, m11]` in E³'s y-up axes. A scaled matrix (E³'s
/// "Graphical Symbols" slaves) counts as none.
fn placement_m(db: &Db, y: u32) -> [f64; 4] {
    xform_m(db, db.u(y, 108))
}

/// The matrix of a t171 transform record (see `placement_m`).
fn xform_m(db: &Db, t: u32) -> [f64; 4] {
    if !db.is(t, T_XFORM) {
        return IDENT;
    }
    let m = [db.f8(t, 16), db.f8(t, 24), db.f8(t, 48), db.f8(t, 56)];
    let det = m[0] * m[3] - m[1] * m[2];
    if (det.abs() - 1.0).abs() > 0.01 {
        return IDENT;
    }
    m.map(|v| v.round())
}

/// A symbol-local E³ offset turned onto the sheet by `m`.
fn m_apply(m: [f64; 4], (x, y): (f64, f64)) -> (f64, f64) {
    (m[0] * x + m[1] * y, m[2] * x + m[3] * y)
}

/// A sheet offset from the placement point back into the symbol's own axes.
fn m_local(m: [f64; 4], (x, y): (f64, f64)) -> (f64, f64) {
    (m[0] * x + m[2] * y, m[1] * x + m[3] * y)
}

/// Ohmline's gate `rot` (quarter turns, mirror bit; y down) for an E³ matrix.
fn m_rot(m: [f64; 4]) -> u8 {
    // the matrix in y-down axes
    let want = [m[0] as f32, -m[1] as f32, -m[2] as f32, m[3] as f32];
    (0..8u8)
        .map(|k| if k >= 4 { (k - 4) | crate::geom::MIRROR } else { k })
        .find(|&r| {
            let a = crate::geom::xform([1.0, 0.0], r, [0.0, 0.0]);
            let b = crate::geom::xform([0.0, 1.0], r, [0.0, 0.0]);
            [a[0], b[0], a[1], b[1]].iter().zip(want).all(|(u, v)| (u - v).abs() < 0.01)
        })
        .unwrap_or(0)
}

/// E³'s letter width class of a text (1 normal, 2 narrow, 3 wide) as its PDFs draw it.
fn width_of_class(c: u8) -> f32 {
    match c {
        2 => FRAME_TEXT_W,
        3 => WIDE_TEXT_W,
        _ => TEXT_W,
    }
}

/// Read an `.e3s` file into a new project. `lib` is the library the project starts with;
/// the imported symbols and components are added to it.
pub fn import(file_name: &str, bytes: &[u8], lib: Library) -> Result<(Project, Summary), String> {
    let db = Db::parse(bytes)?;
    let mut sum = Summary::default();
    let stem = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    let stem = stem.strip_suffix(".e3s").or_else(|| stem.strip_suffix(".E3S")).unwrap_or(stem);
    let mut p = Project::new(stem);
    p.library = lib.into();
    // E³ draws every line 0.1 mm wide
    p.settings.line_weight = 0.4;
    p.settings.text_width = TEXT_W;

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
    // Infer the landscape sheet format from its largest wire coordinate (E³ uses 0.1 mm).
    let page_h = {
        let mut ymax: f64 = 0.0;
        for &w in db.all(T_WIRE) {
            ymax = ymax.max(db.f8(w, 24)).max(db.f8(w, 40));
        }
        // A3 at least: wires that all sit low on an A3 sheet do not make it A4 (the wires
        // alone cannot tell the two apart)
        [2970.0, 4200.0, 5940.0, 8410.0].into_iter().find(|&h| ymax <= h).unwrap_or(ymax.ceil())
    };
    let pg = Page::from_height(page_h);
    p.frame.paper = pg.paper;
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
        // a symbol lists its pins from its first (t11 @28) along the pins' back links (@4)
        for (&ds, v) in m.iter_mut() {
            let mut order = vec![];
            let mut pn = db.u(ds, 28);
            while db.is(pn, T_PIN) && db.u(pn, 32) == ds && !order.contains(&pn) {
                order.push(pn);
                pn = db.u(pn, 4);
            }
            for &x in v.iter() {
                if !order.contains(&x) {
                    order.push(x);
                }
            }
            // E³'s own pin order: the sequence number of each pin's item pin (t4 @24), which
            // the master's slave-pin texts count by
            order.sort_by_key(|&pn| {
                let ip = db.u(pn, 16);
                if db.is(ip, T_ITEMPIN) { db.u(ip, 24) } else { u32::MAX }
            });
            *v = order;
        }
        m
    };

    let ctx = Ctx { db: &db, nodes_of: &nodes_of, texts_of: &texts_of, attrs: &attrs };
    let has_attr = |o: u32, k: &str| attrs.get(&o).map(|v| v.iter().any(|(n, _)| n == k)).unwrap_or(false);
    // the part of a device: a part of its own, or the part of an assembly item (a breaker's
    // coil is an item of the breaker's part list)
    let part_of = |dv: u32| -> u32 {
        let pt = db.u(dv, 24);
        if db.is(pt, T_ITEM) {
            let own = db.u(pt, 32);
            if db.is(own, T_PART) {
                own
            } else {
                db.u(pt, 56)
            }
        } else {
            pt
        }
    };
    // a placement of every symbol type, to make the library symbol of an unplaced one from
    let mut placement_of_type: HashMap<String, u32> = HashMap::new();
    for &y in &placed {
        placement_of_type.entry(sym_name(y)).or_insert(y);
    }
    // device records: named devices and terminals (nameless, their strip as parent)
    struct DevRec {
        e3: u32,
        name: String,
        hla: String,
        loc: String,
        term: bool,
        part: u32,
        /// the device it belongs to (an assembly), when that is a named device
        parent: u32,
        /// symbols: (placement if placed, device-symbol record)
        gates: Vec<(Option<u32>, u32)>,
        /// gate (index into `gates`) → its slaves, as gate indices, in reference order
        slaves: HashMap<usize, Vec<usize>>,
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
        let devsyms: Vec<u32> = devsyms_of.get(&dv).cloned().unwrap_or_default();
        let item_of: HashMap<u32, u32> = devsyms.iter().map(|&ds| (db.u(ds, 12), ds)).collect();
        // masters: an item listing its slave items (E³ stores typ-37 holder at offset 52 or offset 40)
        let item_slave_items = |item: u32| -> Vec<u32> {
            let a = db.list(db.u(item, 52));
            if !a.is_empty() {
                return a;
            }
            let h = db.u(item, 40);
            if db.typ(h) == 37 {
                return db.list(h);
            }
            vec![]
        };
        let slaves_of = |ds: u32| -> Vec<u32> { item_slave_items(db.u(ds, 12)).into_iter().filter_map(|it| item_of.get(&it).copied()).collect() };
        let mut placed_ds: Vec<(Option<u32>, u32)> = devsyms.iter().filter_map(|ds| placed_of_devsym.get(ds).map(|&y| (Some(y), *ds))).collect();
        if placed_ds.is_empty() && term {
            continue;
        }
        // masters first
        placed_ds.sort_by_key(|&(_, ds)| slaves_of(ds).is_empty());
        let mut gates = placed_ds.clone();
        // slaves a placed master refers to are symbols of the device even when not placed
        for &(_, ds) in &placed_ds {
            for s in slaves_of(ds) {
                if !gates.iter().any(|g| g.1 == s) {
                    gates.push((None, s));
                }
            }
        }
        let mut slaves: HashMap<usize, Vec<usize>> = HashMap::new();
        for (gi, &(y, ds)) in gates.iter().enumerate() {
            let list = slaves_of(ds);
            if list.is_empty() {
                continue;
            }
            let idx = |s: u32| gates.iter().position(|g| g.1 == s);
            // the master's slave references in slot order, each naming its slave
            let mut order: Vec<usize> = vec![];
            if let Some(y) = y {
                let mut refs: Vec<u32> = texts_of.get(&y).into_iter().flatten().copied().filter(|&t| ttype(t) == 18).collect();
                refs.sort_by_key(|&t| db.u(t, 52) & 0xffff);
                for (k, t) in refs.iter().enumerate() {
                    let target = db.u(*t, 80);
                    let s = if db.is(target, T_DEVSYM) { idx(target) } else { list.get(k).and_then(|&s| idx(s)) };
                    if let Some(s) = s.filter(|s| !order.contains(s)) {
                        order.push(s);
                    }
                }
            }
            for s in list {
                if let Some(s) = idx(s).filter(|s| !order.contains(s)) {
                    order.push(s);
                }
            }
            slaves.insert(gi, order);
        }
        recs.push(DevRec { e3: dv, name: strip(&name, '-'), hla: strip(&hla, '='), loc: strip(&loc, '+'), term, part: part_of(dv), parent: if !term && db.is(parent, T_DEV) && !db.s(parent, 12).is_empty() { parent } else { 0 }, gates, slaves });
    }

    let mut gate_nodes: Vec<(Id, u32, Vec<u32>)> = vec![]; // (gate, placed symbol, nodes)
    let mut parents: Vec<(Id, u32)> = vec![];
    // terminal strips: the named devices terminals belong to become strips, with their part
    let mut strip_of_e3: HashMap<u32, Id> = HashMap::new();
    for r in recs.iter().filter(|r| r.gates.is_empty() && recs.iter().any(|t| t.term && db.u(t.e3, 60) == r.e3)) {
        let id = p.alloc();
        let part = r.part;
        let article = { let a = attr(part, "ArticleNumber"); if a.is_empty() && db.is(part, T_PART) { db.s(part, 12) } else { a } };
        p.strips.insert(id, Strip {
            id,
            name: r.name.clone(),
            hla: r.hla.clone(),
            loc: r.loc.clone(),
            part_number: article,
            supplier: attr(part, "Supplier"),
            description: attr(part, "Description"),
            attributes: BTreeMap::new(),
        });
        strip_of_e3.insert(r.e3, id);
    }
    for r in &recs {
        if strip_of_e3.contains_key(&r.e3) {
            continue;
        }
        let mut pins: Vec<u32> = vec![];
        for &(_, ds) in &r.gates {
            for &pn in pins_of.get(&ds).into_iter().flatten() {
                if !pins.contains(&pn) {
                    pins.push(pn);
                }
            }
        }
        let pin_no = |pn: u32| pins.iter().position(|&q| q == pn).map(|i| i as u32 + 1);
        let mut gdefs = vec![];
        for (gi, &(y, ds)) in r.gates.iter().enumerate() {
            let sname = match y {
                Some(y) => make_symbol(&ctx, &mut syms, y, &mut p, &mut sum),
                None => match placement_of_type.get(&db.s(ds, 48)) {
                    Some(&y) => make_symbol(&ctx, &mut syms, y, &mut p, &mut sum),
                    None => stub_symbol(&mut p, &db.s(ds, 48)),
                },
            };
            let mut map = vec![];
            if let Some(y) = y {
                let si = &syms[&db.u(y, 60)];
                let (ox, oy) = (db.f8(y, 32), db.f8(y, 40));
                let m = placement_m(&db, y);
                for &n in nodes_of.get(&y).into_iter().flatten() {
                    let q = m_local(m, (db.f8(n, 16) - ox, db.f8(n, 24) - oy));
                    let Some(no) = si.nodes.iter().position(|m| (m.0 - q.0).abs() < 0.5 && (m.1 - q.1).abs() < 0.5) else { continue };
                    let pin = db.list(db.u(n, 80)).into_iter().find(|&v| db.is(v, T_PIN)).and_then(pin_no);
                    match pin {
                        Some(pn) if !map.iter().any(|m: &(u32, u32)| m.0 == no as u32 + 1) => map.push((no as u32 + 1, pn)),
                        Some(_) => {}
                        None => sum.unmapped_nodes += 1,
                    }
                }
            }
            let slaves: Vec<u32> = r.slaves.get(&gi).into_iter().flatten().map(|&s| s as u32 + 1).collect();
            let mut ref_slots = BTreeMap::new();
            // the master's texts naming a slave's pin: "1070,slot,slave,pin" OR direct T_PIN at offset 56 on T_TEXT(1070)
            let mut text_pins = BTreeMap::new();
            if let (Some(y), false) = (y, slaves.is_empty()) {
                let si = &syms[&db.u(y, 60)];
                let listed: Vec<u32> = {
                    let a = db.list(db.u(db.u(ds, 12), 52));
                    if !a.is_empty() {
                        a
                    } else {
                        let h = db.u(db.u(ds, 12), 40);
                        if db.typ(h) == 37 { db.list(h) } else { vec![] }
                    }
                };
                for (k, v) in attrs.get(&db.u(ds, 12)).into_iter().flatten() {
                    let f: Vec<u32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if k != ".TEXT_DEPENDENCIES" || f.len() < 4 || f[0] != 1070 {
                        continue;
                    }
                    let Some(slot) = si.slots.iter().position(|s| s.0 == 1070 && s.2 == f[1]) else { continue };
                    let Some(s_idx) = f[2].checked_sub(1) else { continue };
                    let Some(p_idx) = f[3].checked_sub(1) else { continue };
                    let Some(slave_ds) = listed.get(s_idx as usize).and_then(|it| r.gates.iter().find(|g| db.u(g.1, 12) == *it)).map(|g| g.1) else { continue };
                    let Some(pin) = pins_of.get(&slave_ds).and_then(|v| v.get(p_idx as usize)).and_then(|&pn| pin_no(pn)) else { continue };
                    text_pins.insert(slot as u32, pin);
                }
                for &t in texts_of.get(&y).into_iter().flatten() {
                    let tt = ttype(t);
                    let raw_slot = db.u(t, 52) & 0xffff;
                    if tt == 18 {
                        let target = db.u(t, 80);
                        if db.is(target, T_DEVSYM) {
                            if let (Some(slot), Some(s_gi)) = (si.slots.iter().position(|s| s.0 == 18 && s.2 == raw_slot), r.gates.iter().position(|g| g.1 == target)) {
                                ref_slots.insert(slot as u32, s_gi as u32 + 1);
                            }
                        }
                    } else if tt == 0x42e {
                        let pn = db.u(t, 56);
                        if db.is(pn, T_PIN) {
                            if let (Some(slot), Some(pno)) = (si.slots.iter().position(|s| s.0 == 0x42e && s.2 == raw_slot), pin_no(pn)) {
                                text_pins.entry(slot as u32).or_insert(pno);
                            }
                        }
                    }
                }
            }
            let mut map = map;
            map.sort();
            let is_master_role = !slaves.is_empty();
            gdefs.push(GateDef { no: gi as u32 + 1, symbol: sname, map, slaves, text_pins, ref_slots, editor_pos: None, is_master_role });
        }
        let part = r.part;
        let article = { let a = attr(part, "ArticleNumber"); if a.is_empty() { db.s(part, 12) } else { a } };
        let is_ref = !r.gates.is_empty() && r.gates.iter().all(|&(y, _)| y.map(|y| { let n = sym_name(y); n.starts_with("DESTINATION") || n.starts_with("SOURCE") }).unwrap_or(false));
        let kind = if r.term { CompKind::Terminal } else if is_ref { CompKind::SignalRef } else { CompKind::Device };
        let mut cattrs: BTreeMap<String, String> = BTreeMap::new();
        for (k, v) in attrs.get(&part).into_iter().flatten() {
            if !k.starts_with('.') && !v.is_empty() && !k.contains('_') {
                cattrs.insert(k.clone(), v.clone());
            }
        }
        let letter: String = r.name.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
        let comp = ComponentDef {
            name: String::new(),
            version: 1,
            status: VersionStatus::Current,
            kind,
            part_number: article.clone(),
            supplier: attr(part, "Supplier"),
            description: attr(part, "Description"),
            // Description_deutsch, _francais … as the description's translations
            descriptions: attrs
                .get(&part)
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((lang_code(k.strip_prefix("Description_")?)?, v.clone())))
                .filter(|(_, v)| !v.is_empty())
                .collect(),
            // E³'s class ("HVX Circuit Breaker, accessories") as the library folder
            class_path: std::iter::once("E3 import".to_string()).chain(Some(attr(part, "Class")).filter(|c| !c.is_empty())).collect(),
            letter_code: letter,
            price: 0.0,
            attributes: cattrs,
            // a terminal's number is the device's (pin_names): the part's pins stay generic,
            // so the terminals of one part share one component
            pins: pins.iter().enumerate().map(|(i, &q)| PinDef { no: i as u32 + 1, name: if r.term { (i + 1).to_string() } else { db.s(q, 12) } }).collect(),
            gates: gdefs,
            image_path: String::new(),
            picture: None,
            parts: vec![],
        };
        // one component per part, as E³ keeps it: devices of the same part share it (a part
        // drawn with other symbols gets a variant)
        // named as E³'s component database names it (its part record), else by the article
        let part_name = if db.is(part, T_PART) { db.s(part, 12) } else { String::new() };
        let label = if !part_name.is_empty() { part_name } else { article.clone() };
        let base = format!("E3:{}", if label.is_empty() { format!("{}{}", if r.term { "terminal " } else { "" }, r.name) } else { label });
        let mut comp_name = base.clone();
        let mut n = 1;
        loop {
            match p.library.component(&comp_name, 1) {
                Some(c) if c.pins == comp.pins && c.gates == comp.gates && c.kind == comp.kind && c.description == comp.description => break,
                Some(_) => {
                    n += 1;
                    comp_name = format!("{base} ({n})");
                }
                None => {
                    std::sync::Arc::make_mut(&mut p.library).components.push(ComponentDef { name: comp_name.clone(), ..comp.clone() });
                    break;
                }
            }
        }
        let id = p.alloc();
        let mut dattrs = BTreeMap::new();
        for (k, v) in attrs.get(&r.e3).into_iter().flatten() {
            if !k.starts_with('.') && !v.is_empty() {
                dattrs.insert(k.clone(), v.clone());
            }
        }
        // the device's function: its function text where a symbol has only one
        let function = r
            .gates
            .iter()
            .filter_map(|g| g.0)
            .map(|y| texts_of.get(&y).into_iter().flatten().copied().filter(|&t| ttype(t) == 13).collect::<Vec<_>>())
            .find(|v| v.len() == 1)
            .map(|v| db.s(v[0], 56))
            .unwrap_or_default();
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
                function: function.clone(),
                attributes: dattrs,
                pin_names,
                pin_signals: BTreeMap::new(),
                strip_order: None,
                hide_name: false,
                hide_hla: false,
                hide_loc: false,
                shown_attrs: Default::default(),
                attr_order: Vec::new(),
                option: String::new(),
                channels: BTreeMap::new(),
                plc_starts: BTreeMap::new(),
                sig_auto: false,
                sig_link: None,
                // a terminal under its strip
                parent: if r.term { strip_of_e3.get(&db.u(r.e3, 60)).copied() } else { None },
                // a device without an E³ part (a sub-device such as Q1.MAIN) is no article
                no_bom: has_attr(r.e3, "NotBOMRelevant") || (kind == CompKind::Device && !db.is(r.part, T_PART)),
                origin: None,
            },
        );
        if r.parent != 0 {
            parents.push((id, r.parent));
        }
        dev_of_e3.insert(r.e3, id);
        sum.devices += 1;
        if kind == CompKind::Device {
            if !db.is(r.part, T_PART) {
                sum.no_part += 1;
            } else {
                if attr(r.part, "ArticleNumber").is_empty() {
                    sum.article_from_part += 1;
                }
                if attr(r.part, "Description").is_empty() && attr(r.part, "Supplier").is_empty() {
                    sum.no_description += 1;
                }
            }
        }
        for (gi, &(y, _)) in r.gates.iter().enumerate() {
            let gid = p.alloc();
            let Some(y) = y else {
                p.gates.insert(gid, GateInst { id: gid, device: id, gate_no: gi as u32 + 1, sheet: None, x: 0.0, y: 0.0, rot: 0, text_moves: BTreeMap::new(), texts: BTreeMap::new(), hidden: Default::default(), scale: 1.0, variant: false, text_turns: Default::default(), text_fmt: Default::default() });
                continue;
            };
            let sheet = sheet_id[&db.u(y, 56)];
            let (ox, oy) = (db.f8(y, 32), db.f8(y, 40));
            let [x, yy] = pg.p(ox, oy);
            let rot = m_rot(placement_m(&db, y));
            // texts this placement shows elsewhere than the symbol's slot (moves), and the
            // ones with a value of their own (function texts) or left out here (empty tags)
            let si = &syms[&db.u(y, 60)];
            let sym = p.library.symbol(&si.name).cloned();
            let mut text_moves = BTreeMap::new();
            let mut texts = BTreeMap::new();
            let mut hidden = BTreeSet::new();
            let mut text_turns = BTreeMap::new();
            if let Some(sym) = &sym {
                for &t in texts_of.get(&y).into_iter().flatten() {
                    let tt = ttype(t);
                    if slot_type(tt).is_none() || tt == 3 {
                        continue;
                    }
                    let Some(slot_i) = si.slots.iter().position(|s| s.0 == tt && s.2 == db.u(t, 52) & 0xffff) else { continue };
                    let Some(slot) = sym.texts.get(slot_i) else { continue };
                    let value = db.s(t, 56);
                    match tt {
                        // a text this placement hides (flag 4 of byte 2)
                        _ if db.byte(t, 2) & 4 != 0 => {
                            hidden.insert(slot_i as u32);
                        }
                        // a tag or master reference E³ shows nowhere (an empty stored string)
                        12 | 16 if value.is_empty() => {
                            texts.insert(slot_i as u32, String::new());
                        }
                        13 if value != function => {
                            texts.insert(slot_i as u32, value);
                        }
                        _ => {}
                    }
                    let (want, al, vertical) = text_at(&db, t, pg);
                    // M25: the symbol keeps the first placement's turn of its texts; another
                    // placement turned differently keeps its own
                    if vertical != slot.vertical {
                        text_turns.insert(slot_i as u32, al);
                    }
                    let at = crate::geom::xform([slot.x, slot.y], rot, [x, yy]);
                    let d = [want[0] - at[0], want[1] - at[1]];
                    if d[0].abs() > 0.05 || d[1].abs() > 0.05 {
                        text_moves.insert(slot_i as u32, d);
                    }
                }
            }
            p.gates.insert(gid, GateInst { id: gid, device: id, gate_no: gi as u32 + 1, sheet: Some(sheet), x, y: yy, rot, text_moves, texts, hidden, scale: 1.0, variant: false, text_turns, text_fmt: Default::default() });
            // pictures in the symbol (logos): sheet images at the placement
            let pics: Vec<Prim> = prims(&db, db.u(y, 60)).into_iter().filter(|q| matches!(q, Prim::Image { .. })).collect();
            add_prims(&mut p, sheet, pg, ox, oy, placement_m(&db, y), &pics);
            gate_nodes.push((gid, y, nodes_of.get(&y).cloned().unwrap_or_default()));
            sum.gates += 1;
        }
    }
    // assemblies: a device under the device it is part of
    let mut heads: Vec<Id> = vec![];
    for (id, e3) in parents {
        let parent = dev_of_e3.get(&e3).copied();
        if let Some(d) = p.devices.get_mut(&id) {
            d.parent = parent;
        }
        heads.extend(parent);
    }
    // E³ assembly parts: the assembly's component lists them, so the library keeps the assembly
    heads.sort();
    heads.dedup();
    for h in heads {
        p.store_assembly(h);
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
            std::sync::Arc::make_mut(&mut p.library).components.push(ComponentDef {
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
                gates: vec![GateDef { no: 1, symbol: sname.clone(), map: (1..=n).map(|i| (i, i)).collect(), slaves: vec![], text_pins: BTreeMap::new(), ref_slots: BTreeMap::new(), editor_pos: None, is_master_role: false }],
                image_path: String::new(),
                picture: None,
                parts: vec![],
                descriptions: Default::default(),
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
                pin_signals: BTreeMap::new(),
                strip_order: None,
                hide_name: false,
                hide_hla: false,
                hide_loc: false,
                shown_attrs: Default::default(),
                attr_order: Vec::new(),
                option: String::new(),
                channels: BTreeMap::new(),
                plc_starts: BTreeMap::new(),
                sig_auto: false,
                sig_link: None,
                parent: None,
                no_bom: false,
                origin: None,
            },
        );
        let gid = p.alloc();
        let [x, yy] = pg.p(db.f8(y, 32), db.f8(y, 40));
        let rot = m_rot(placement_m(&db, y));
        p.gates.insert(gid, GateInst { id: gid, device: id, gate_no: 1, sheet: Some(sheet), x, y: yy, rot, text_moves: BTreeMap::new(), texts: BTreeMap::new(), hidden: Default::default(), scale: 1.0, variant: false, text_turns: Default::default(), text_fmt: Default::default() });
        sum.gates += 1;
    }
    let _ = gate_nodes;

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
                std::sync::Arc::make_mut(&mut p.library).frames.retain(|x| x.name != n);
                std::sync::Arc::make_mut(&mut p.library).frames.push(f);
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
    let device_placed: std::collections::HashSet<u32> = recs.iter().flat_map(|r| r.gates.iter().filter_map(|g| g.0)).collect();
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
        // byte 44 is the letter-width class (normal / narrow), not a vertical alignment: E³
        // anchors these texts on the baseline of their bottom line whatever it holds
        let (ha, va) = (db.byte(t, 42), 1u8);
        let hh = (h / 10.0) as f32;
        let id = p.alloc();
        let boxed = db.byte(t, 89) == 1;
        let mut ft = FreeText { id, sheet, x: 0.0, y: 0.0, h: hh, text: s.replace("\r\n", "\n"), style: TextStyle::default(), w: 0.0, bh: 0.0, vertical: false, owner: None, field: None, field_part: Default::default() };
        // the text's own colour (byte 46); E³'s default black leaves the style plain
        ft.style.color = color(db.byte(t, 46));
        // narrowed or widened letters (byte 44), when they differ from the project's 94 %
        ft.style.width_pct = match db.byte(t, 44) { 2 => 65, 3 => 127, _ => 0 };
        // the text's font by name (@76)
        ft.style.font = TextFont::from_name(&db.s(t, 76));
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
        } else if db.f8(t, 112) > db.f8(t, 96) {
            // E³'s own drawn box: the first line at its top
            let ((ax, ay), al, _) = text_e3(&db, t);
            let [x, y] = pg.p(ax, ay);
            let w = ft.text.lines().map(|l| crate::render::styled_text_width(l, hh, &ft.style)).fold(0.0f32, f32::max);
            ft.x = match al { Align::Left => x, Align::Center => x - w / 2.0, Align::Right => x - w };
            ft.y = y;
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
        add_prims(&mut p, sheet, pg, ox, oy, placement_m(&db, y), &prims(&db, db.u(y, 60)));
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
        // the outline: style 5 is E³'s orange dotted field line; any other is drawn black dashed
        let g = db.u(top, 80);
        let (color, style) = if db.is(g, T_SHEETGR) && db.byte(g, 88) != 5 { (Some([0, 0, 0]), LineStyle::Dashed) } else { (Some([255, 145, 0]), LineStyle::Dotted) };
        let id = p.alloc();
        p.fields.insert(id, Field { id, sheet, lo: a, hi: b, hla: strip(&db.s(f, 64), '='), loc: strip(&db.s(f, 68), '+'), text: String::new(), color, style, width: 0.0, hide_texts: 0 });
    }

    // --- sheet-level lines, boxes and pictures ---
    // In the supplied project, kind-6 graphics on schematic sheets are linked to FIELD_SHEET
    // placements and have already become native `Field` objects above. The remaining kind-4/6
    // graphics are on generated report pages, whose tables are rebuilt below; do not flatten them
    // into guesses about generic shape kinds here.
    for &g in db.all(T_SHEETGR) {
        let Some(&sheet) = sheet_id.get(&db.u(g, 96)) else { continue };
        let kind = db.u(g, 12) >> 16;
        // the second point is turned about the first by the line's own transform (byte 176):
        // E³ keeps a turned line as drawn before the turn
        let (ax, ay) = (db.f8(g, 16), db.f8(g, 24));
        let (u, v) = m_apply(xform_m(&db, db.u(g, 176)), (db.f8(g, 32) - ax, db.f8(g, 40) - ay));
        let (a, b) = (pg.p(ax, ay), pg.p(ax + u, ay + v));
        let style = ShapeStyle { width: 0.25, color: color(db.byte(g, 90)), line: line_style(db.byte(g, 88)), fill: None };
        match kind {
            1 | 3 => {
                let id = p.alloc();
                p.shapes.insert(id, SheetShape { id, sheet, kind: if kind == 1 { ShapeKind::Line } else { ShapeKind::Rect }, pts: vec![a, b], style, layer: Default::default() });
            }
            12 if db.is(db.u(g, 152), T_PNG) => {
                if let Some(img) = db.pay(db.u(g, 152)).get(4..).and_then(decode_png) {
                    let id = p.alloc();
                    let (lo, hi) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
                    let name = db.s(g, 100).rsplit(['/', '\\']).next().unwrap_or("image").to_string();
                    p.images.insert(id, SheetImage { id, sheet, x: lo[0], y: lo[1], w: hi[0] - lo[0], h: hi[1] - lo[1], name, image: img, dxf: None, layer: Default::default() });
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
    // this placement's turn: its sheet offsets go back into the symbol's own axes
    let m = placement_m(db, y);
    let loc = |x: f64, y: f64| m_local(m, (x - ox, y - oy));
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
    // (M25: compared in the symbol's own axes, so a turned placement finds them too)
    let own: Vec<(f64, f64)> = texts_of.get(&y).into_iter().flatten().map(|&t| loc(db.f8(t, 16), db.f8(t, 24))).collect();
    for t in db.chain(db.u(st, 100), T_STEXT, 60) {
        if db.u(t, 48) & 0xffff != 1 {
            continue;
        }
        let s = tokens(&db.s(t, 52));
        let (x, ty) = (db.f8(t, 16), db.f8(t, 24));
        if s.trim().is_empty() || own.iter().any(|&(a, b)| (x - a).abs() < 6.0 && (ty - b).abs() < 6.0) {
            continue;
        }
        let h = db.f8(t, 32);
        let ((px, py), al, vertical) = place(x, ty, h, db.byte(t, 40), db.byte(t, 44), db.f4(t, 68), &s);
        graphics.push(Graphic::Label { p: sym_p(px, py), h: (h / 10.0) as f32, text: s, align: al, vertical });
    }
    // connection points from the placement
    let mut nodes: Vec<(f64, f64)> = vec![];
    for &n in nodes_of.get(&y).into_iter().flatten() {
        let q = loc(db.f8(n, 16), db.f8(n, 24));
        if !nodes.iter().any(|m| (m.0 - q.0).abs() < 0.5 && (m.1 - q.1).abs() < 0.5) {
            nodes.push(q);
        }
    }
    let mut texts = vec![];
    let mut slots = vec![];
    let mut seen: HashMap<u32, usize> = HashMap::new();
    let mut own: Vec<u32> = texts_of.get(&y).cloned().unwrap_or_default();
    own.sort_by_key(|&t| db.u(t, 52) & 0xffff);
    for t in own {
        let tt = ttype(t);
        let Some(kind) = slot_type(tt) else { continue };
        if kind == TextType::PinName {
            continue;
        }
        let k = seen.entry(tt).or_insert(0);
        slots.push((tt, *k, db.u(t, 52) & 0xffff));
        *k += 1;
        let h = db.f8(t, 32);
        let ((x, ty), al, vertical) = text_e3(db, t);
        let (lx, ly) = loc(x, ty);
        let [sx, sy] = sym_p(lx, ly);
        texts.push(TextSlot { ttype: kind, x: sx, y: sy, h: (h / 10.0) as f32, align: al, node: None, text: String::new(), vertical });
    }
    // pin names: the texts on the placement's connection points
    for &n in nodes_of.get(&y).into_iter().flatten() {
        for &t in texts_of.get(&n).into_iter().flatten() {
            if ttype(t) != 3 {
                continue;
            }
            let q = loc(db.f8(n, 16), db.f8(n, 24));
            let Some(no) = nodes.iter().position(|m| (m.0 - q.0).abs() < 0.5 && (m.1 - q.1).abs() < 0.5) else { continue };
            if texts.iter().any(|s: &TextSlot| s.node == Some(no as u32 + 1)) {
                continue;
            }
            let h = db.f8(t, 32);
            let ((x, ty), al, vertical) = text_e3(db, t);
            let (lx, ly) = loc(x, ty);
            let [sx, sy] = sym_p(lx, ly);
            texts.push(TextSlot { ttype: TextType::PinName, x: sx, y: sy, h: (h / 10.0) as f32, align: al, node: Some(no as u32 + 1), text: String::new(), vertical });
        }
    }
    let kind = if raw.starts_with("DESTINATION") || raw.starts_with("SOURCE") { SymKind::SignalRef } else { SymKind::Normal };
    if kind == SymKind::SignalRef {
        // where E³ writes the cross-reference to the other end
        // (measured on E³'s PDF: 8.2 mm past the arrow's point, half a millimetre below)
        let (at, align) = if raw.starts_with("SOURCE") { (sym_p(82.0, -4.6), Align::Left) } else { (sym_p(-82.0, -4.6), Align::Right) };
        texts.push(TextSlot { ttype: TextType::SheetRef, x: at[0], y: at[1], h: 2.5, align, node: None, text: String::new(), vertical: false });
    }
    let desc = c.attrs.get(&st).and_then(|v| v.iter().find(|(n, _)| n == "Description")).map(|x| x.1.clone()).unwrap_or_default();
    std::sync::Arc::make_mut(&mut p.library).symbols.retain(|s| s.name != name);
    std::sync::Arc::make_mut(&mut p.library).symbols.push(SymbolDef {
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
fn add_prims(p: &mut Project, sheet: Id, pg: Page, ox: f64, oy: f64, m: [f64; 4], pr: &[Prim]) {
    let at = |x: f64, y: f64| {
        let (u, v) = m_apply(m, (x, y));
        pg.p(ox + u, oy + v)
    };
    for q in pr {
        let id = p.alloc();
        let shape = |kind, pts, style| SheetShape { id, sheet, kind, pts, style, layer: Default::default() };
        match q {
            Prim::Line { a, b, style, color: c } => {
                let st = ShapeStyle { width: 0.25, color: color(*c), line: line_style(*style), fill: None };
                p.shapes.insert(id, shape(ShapeKind::Line, vec![at(a.0, a.1), at(b.0, b.1)], st));
            }
            Prim::Circle { c, r, style, color: col, fill } => {
                let st = ShapeStyle { width: 0.25, color: color(*col), line: line_style(*style), fill: *fill };
                p.shapes.insert(id, shape(ShapeKind::Ellipse, {
                    let (u, v) = m_apply(m, *c);
                    vec![pg.p(ox + u - r, oy + v + r), pg.p(ox + u + r, oy + v - r)]
                }, st));
            }
            Prim::Poly { pts, closed, fill, style, color: c } => {
                let col = color(*c);
                let st = ShapeStyle { width: 0.25, color: col, line: line_style(*style), fill: *fill };
                let v: Vec<[f32; 2]> = pts.iter().map(|q| at(q.0, q.1)).collect();
                if *closed {
                    p.shapes.insert(id, shape(ShapeKind::Polygon, v, st));
                } else {
                    // an open polyline: one line per segment
                    for (k, w) in v.windows(2).enumerate() {
                        let id2 = if k == 0 { id } else { p.alloc() };
                        p.shapes.insert(id2, SheetShape { id: id2, sheet, kind: ShapeKind::Line, pts: vec![w[0], w[1]], style: st, layer: Default::default() });
                    }
                }
            }
            Prim::Image { lo, hi, png } => {
                if let Some(img) = decode_png(png) {
                    let (a, b) = (at(lo.0, hi.1), at(hi.0, lo.1));
                    let (x0, y0) = (a[0].min(b[0]), a[1].min(b[1]));
                    p.images.insert(id, SheetImage { id, sheet, x: x0, y: y0, w: (b[0] - a[0]).abs(), h: (b[1] - a[1]).abs(), name: "image".into(), image: img, dxf: None, layer: Default::default() });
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
        let (at, al, vertical) = text_at(db, t, pg);
        let width = width_of_class(db.byte(t, 44));
        out.push(FrameText { x: at[0], y: at[1], text, size: (h / 10.0) as f32, align: al, vertical, color: None, scope: FrameScope::All, bold: false, width });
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
        texts.push(FrameText { x: at[0], y: at[1], text: s, size: (h / 10.0) as f32, align: al, vertical, color: None, scope, bold: false, width: width_of_class(db.byte(t, 42)) });
    }
    taken.extend(frame_placed_texts(db, all, pg, texts_of, &mut texts));
    // the grid labels are usually placed texts of the frame (types 0x441 columns, 0x442 rows)
    for &t in texts_of.get(&y).into_iter().flatten() {
        let tt = db.u(t, 40) & 0xffff;
        if tt != 0x441 && tt != 0x442 {
            continue;
        }
        let (at, _, _) = text_at(db, t, pg);
        if tt == 0x441 { cols.push(at[0]) } else { rows.push(at[1]) }
    }
    // zones: boundaries half-way between the grid labels
    let bounds = |mut v: Vec<f32>| -> Vec<f32> {
        v.retain(|x| x.is_finite());
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        if v.len() < 2 {
            return vec![];
        }
        let step = (v[v.len() - 1] - v[0]) / (v.len() - 1) as f32;
        (0..=v.len()).map(|i| v[0] - step / 2.0 + step * i as f32).collect()
    };
    let distinct = |v: &[f32]| {
        let mut v: Vec<f32> = v.iter().copied().filter(|x| x.is_finite()).collect();
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        v.len()
    };
    let (ncols, nrows) = (distinct(&cols), distinct(&rows));
    let (mut zx, mut zy) = (bounds(cols), bounds(rows));
    // better: E³'s own zone borders, the short tick lines on the frame's edge, between the
    // frame's outer lines (the first and last zones are often narrower than the rest)
    // (x of a column tick, inner end of the tick) and (y of a row tick, inner end)
    let (mut tx, mut ty): (Vec<(f32, f32)>, Vec<(f32, f32)>) = (vec![], vec![]);
    let (pw, ph) = ((pg.w / 10.0) as f32, (pg.h / 10.0) as f32);
    for q in &g {
        if let FrameGraphic::Line { a, b, .. } = q {
            let (dx, dy) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
            if dx < 0.2 && dy > 1.0 && dy < 12.0 {
                let (lo, hi) = (a[1].min(b[1]), a[1].max(b[1]));
                if lo < 1.0 {
                    tx.push((a[0], hi));
                } else if hi > ph - 1.0 {
                    tx.push((a[0], lo));
                }
            } else if dy < 0.2 && dx > 1.0 && dx < 12.0 {
                let (lo, hi) = (a[0].min(b[0]), a[0].max(b[0]));
                if lo < 1.0 {
                    ty.push((a[1], hi));
                } else if hi > pw - 1.0 {
                    ty.push((a[1], lo));
                }
            }
        }
    }
    // the border: where the ticks end inside the page
    let inner = |v: &[(f32, f32)], half: f32| {
        let lo = v.iter().filter(|t| t.1 < half).map(|t| t.1).fold(f32::MIN, f32::max);
        let hi = v.iter().filter(|t| t.1 > half).map(|t| t.1).fold(f32::MAX, f32::min);
        (lo > f32::MIN && hi < f32::MAX).then_some((lo, hi))
    };
    let ticks = |v: &[(f32, f32)], lo: f32, hi: f32, n: usize| -> Option<Vec<f32>> {
        let mut v: Vec<f32> = v.iter().map(|t| t.0).filter(|&x| x.is_finite() && x > lo + 1.0 && x < hi - 1.0).collect();
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        (n >= 2 && v.len() + 1 == n).then(|| std::iter::once(lo).chain(v).chain(std::iter::once(hi)).collect())
    };
    if let (Some((x0, x1)), Some((y0, y1))) = (inner(&ty, pw / 2.0), inner(&tx, ph / 2.0)) {
        if let Some(z) = ticks(&tx, x0, x1, ncols) {
            zx = z;
        }
        if let Some(z) = ticks(&ty, y0, y1, nrows) {
            zy = z;
        }
    }
    let border = if zx.len() > 1 && zy.len() > 1 { [zx[0], zy[0], zx[zx.len() - 1], zy[zy.len() - 1]] } else { [0.0, 0.0, (pg.w / 10.0) as f32, (pg.h / 10.0) as f32] };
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
        paper: pg.paper,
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


/// The language code of an E³ language name (attribute suffixes such as `_deutsch`).
fn lang_code(name: &str) -> Option<String> {
    let n = name.to_lowercase();
    let code = match n.as_str() {
        "english" => "en",
        "deutsch" | "german" => "de",
        "francais" | "français" | "french" => "fr",
        "castellano" | "espanol" | "español" | "spanish" => "es",
        "italiano" | "italian" => "it",
        "russian" | "russkij" => "ru",
        "chinese" => "zh",
        "português" | "portugues" | "portuguese" => "pt",
        "türkçe" | "turkce" | "turkish" => "tr",
        "polski" | "polish" => "pl",
        "nederlands" | "dutch" => "nl",
        "japanese" => "ja",
        "korean" => "ko",
        "swedish" | "svenska" => "sv",
        "czech" | "cesky" | "čeština" => "cs",
        _ => return None,
    };
    Some(code.into())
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
    fn inferred_page_size_drives_frame_paper_and_width() {
        for (height, paper) in [(2100.0, Paper::A4), (2970.0, Paper::A3), (4200.0, Paper::A2), (5940.0, Paper::A1), (8410.0, Paper::A0)] {
            let page = Page::from_height(height);
            assert_eq!(page.paper, paper);
            assert_eq!(page.w as f32 / 10.0, paper.size()[0]);
        }
    }

    #[test]
    fn malformed_short_string_record_is_ignored_without_panicking() {
        let bytes = file(&[(1, vec![T_STR as u8, 0]), (2, vec![0; 4])]);
        let db = Db::parse(&bytes).unwrap();
        assert_eq!(db.text(1), None);
        assert_eq!(db.s(1, 12), "");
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
    fn g36_kind6_field_outline_is_an_editable_field_not_a_duplicate_shape() {
        let d = file(&[
            (100, string("1#64")),
            (101, string("FIELD_SHEET#1")),
            (200, obj(T_SHEET, 220, &[(12, 100)], &[])),
            (
                300,
                obj(
                    T_SHEET,
                    220,
                    &[(12, 101), (196, 400)],
                    &[(80, 800.0), (88, 2100.0), (96, 1400.0), (104, 2600.0)],
                ),
            ),
            (400, obj(T_PLACED, 144, &[(56, 200), (80, 500)], &[])),
            (
                500,
                obj(
                    T_SHEETGR,
                    200,
                    &[(12, ((6u32) << 16) | T_SHEETGR as u32), (88, 5), (96, 200), (124, 400)],
                    &[],
                ),
            ),
        ]);
        let (mut p, _) = import("field.e3s", &d, Library::default()).unwrap();
        assert_eq!(p.fields.len(), 1);
        assert!(p.shapes.is_empty());
        let field_id = *p.fields.keys().next().unwrap();
        assert_eq!((p.fields[&field_id].lo, p.fields[&field_id].hi), ([80.0, 37.0], [140.0, 87.0]));
        p.fields.get_mut(&field_id).unwrap().hi[0] += 10.0;
        assert_eq!(p.fields[&field_id].hi[0], 150.0);
        assert_round_trip(&p);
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

    #[test]
    fn g36_offset40_master_slaves_and_direct_slave_pins() {
        let d = file(&[
            (100, string("1#64")),
            (110, string("SYN_MASTER")),
            (111, string("SYN_SLAVE")),
            (120, string("-F51")),
            (121, string("P122_TEST")),
            (122, string("13")),
            (123, string("14")),
            (200, obj(T_SHEET, 220, &[(12, 100)], &[])),
            (300, obj(5, 120, &[(12, 110)], &[])),
            (301, obj(5, 120, &[(12, 111)], &[])),
            (400, obj(T_PLACED, 144, &[(52, 500), (56, 200), (60, 300)], &[(32, 1000.0), (40, 1500.0)])),
            (401, obj(T_PLACED, 144, &[(52, 501), (56, 200), (60, 301)], &[(32, 2000.0), (40, 1500.0)])),
            (500, obj(T_DEVSYM, 64, &[(12, 620), (16, 610)], &[])),
            (501, obj(T_DEVSYM, 64, &[(12, 621), (16, 610), (28, 800)], &[])),
            (600, obj(T_PART, 64, &[(12, 121)], &[])),
            (610, obj(T_DEV, 64, &[(12, 120), (24, 620)], &[])),
            // 56-byte Master T_ITEM: offset 52 = 0, typ=37 slave list holder at offset 40
            (620, obj(T_ITEM, 56, &[(32, 600), (40, 700)], &[])),
            (621, obj(T_ITEM, 56, &[(32, 600)], &[])),
            (700, obj(37, 28, &[(20, 701)], &[])),
            (701, obj(T_LIST, 16, &[(8, 621)], &[])),
            (702, obj(T_LIST, 16, &[(8, 800)], &[])),
            (703, obj(T_LIST, 16, &[(8, 801)], &[])),
            (810, obj(T_ITEMPIN, 32, &[(24, 1)], &[])),
            (811, obj(T_ITEMPIN, 32, &[(24, 2)], &[])),
            (800, obj(T_PIN, 48, &[(4, 801), (12, 122), (16, 810), (32, 501)], &[])),
            (801, obj(T_PIN, 48, &[(4, 0), (12, 123), (16, 811), (32, 501)], &[])),
            (820, obj(T_NODE, 96, &[(36, 401), (80, 702)], &[(16, 2000.0), (24, 1460.0)])),
            (821, obj(T_NODE, 96, &[(36, 401), (80, 703)], &[(16, 2000.0), (24, 1540.0)])),
            // Master T_TEXT(18) with target T_DEVSYM at offset 80
            (900, obj(T_TEXT, 128, &[(40, 18), (52, 1), (60, 400), (80, 501)], &[(16, 1080.0), (24, 1500.0), (32, 25.0)])),
            // Master T_TEXT(1070) SlavePin slots pointing directly to T_PINs at offset 56
            (901, obj(T_TEXT, 128, &[(40, 0x42e), (52, 2), (56, 800), (60, 400)], &[(16, 1060.0), (24, 1480.0), (32, 25.0)])),
            (902, obj(T_TEXT, 128, &[(40, 0x42e), (52, 3), (56, 801), (60, 400)], &[(16, 1060.0), (24, 1520.0), (32, 25.0)])),
        ]);
        let (p, _) = import("p122_synth.e3s", &d, Library::default()).unwrap();
        let dev = p.devices.values().find(|dv| dv.name == "F51").expect("device F51");
        let comp = p.device_comp(dev).expect("component for F51");
        let mg = comp.gate(1).expect("master gate 1");
        assert!(mg.is_master_role);
        assert_eq!(mg.slaves, vec![2]);
        assert!(mg.ref_slots.values().any(|&s| s == 2), "expected RefToSlave ref_slot linking to gate 2: {:?}", mg.ref_slots);
        let pin_names: Vec<String> = mg.text_pins.values().filter_map(|&pno| comp.pin(pno).map(|q| q.name.clone())).collect();
        assert_eq!(pin_names.len(), 2, "expected 2 direct SlavePin links, got {pin_names:?}");
        assert!(pin_names.contains(&"13".to_string()) && pin_names.contains(&"14".to_string()));
        assert_round_trip(&p);
    }

    #[test]
    fn malformed_short_png_zero_text_dep_and_overflow_stream_do_not_panic() {
        // 2-byte T_PNG in prims/sheet graphics must not panic on [4..], nor overflowing stream length
        let recs = vec![
            (50, obj(5, 120, &[(96, 60)], &[])),
            (60, obj(T_GRAPH, 100, &[(12, 8), (76, 70)], &[(16, 0.0), (24, 0.0), (32, 10.0), (40, 10.0)])),
            (70, obj(T_PNG, 2, &[], &[])),
        ];
        let bytes = file(&recs);
        let db = Db::parse(&bytes).unwrap();
        assert!(prims(&db, 50).is_empty());

        // Stream with u32::MAX length must be rejected gracefully without overflow panic
        let mut bad_stream = vec![0u8; 0x1020];
        bad_stream[0x1004..0x1008].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Db::parse(&bad_stream).is_err());

        // Zero index in .TEXT_DEPENDENCIES must not underflow
        let d = file(&[
            (100, string("1#64")),
            (101, string("-F51")),
            (102, string("SYM")),
            (103, string(".TEXT_DEPENDENCIES")),
            (104, string("1070,1,0,0")),
            (200, obj(T_SHEET, 220, &[(12, 100)], &[])),
            (300, obj(5, 120, &[(12, 102)], &[])),
            (400, obj(T_PLACED, 144, &[(52, 500), (56, 200), (60, 300)], &[(32, 1000.0), (40, 1500.0)])),
            (500, obj(T_DEVSYM, 64, &[(12, 620), (16, 610)], &[])),
            (610, obj(T_DEV, 64, &[(12, 101)], &[])),
            (620, obj(T_ITEM, 56, &[(40, 700)], &[])),
            (621, obj(T_ITEM, 56, &[], &[])),
            (501, obj(T_DEVSYM, 64, &[(12, 621), (16, 610)], &[])),
            (401, obj(T_PLACED, 144, &[(52, 501), (56, 200), (60, 300)], &[(32, 2000.0), (40, 1500.0)])),
            (700, obj(37, 28, &[(20, 701)], &[])),
            (701, obj(T_LIST, 16, &[(8, 621)], &[])),
            (800, obj(T_ATTR_DEF, 20, &[(12, 103)], &[])),
            (801, obj(T_ATTR, 24, &[(12, 800), (16, 620), (20, 104)], &[])),
        ]);
        let _ = import("z.e3s", &d, Library::default()).unwrap();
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
        if let Some(f51) = p.devices.values().find(|d| d.name == "F51" && d.component == "P122B00Z112EA0") {
            let comp = p.device_comp(f51).expect("P122 component");
            let mg = comp.gates.iter().find(|g| comp.is_master(g.no)).expect("P122 master gate");
            assert!(mg.is_master_role);
            assert!(mg.slaves.len() >= 17, "expected >=17 slaves on P122 master, got {}", mg.slaves.len());
            assert!(!mg.ref_slots.is_empty(), "expected non-empty ref_slots on P122 master");
            assert!(mg.text_pins.len() >= 40, "expected >=40 SlavePin links on P122 master, got {}", mg.text_pins.len());
        }
        assert_round_trip(&p);
    }
}

#[cfg(test)]
mod fidelity {
    use super::*;
    use crate::render::Pen;

    struct Texts(Vec<String>);
    impl Pen for Texts {
        fn line(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: crate::render::Rgb) {}
        fn rect(&mut self, _: [f32; 2], _: [f32; 2], _: f32, _: crate::render::Rgb, _: Option<crate::render::Rgb>) {}
        fn circle(&mut self, _: [f32; 2], _: f32, _: f32, _: crate::render::Rgb, _: Option<crate::render::Rgb>) {}
        fn poly(&mut self, _: &[[f32; 2]], _: bool, _: f32, _: crate::render::Rgb, _: Option<crate::render::Rgb>) {}
        fn text(&mut self, _: [f32; 2], _: f32, s: &str, _: Align, _: bool, _: crate::render::Rgb, _: bool) {
            for l in s.lines() {
                let l = l.trim();
                if !l.is_empty() {
                    self.0.push(l.to_string());
                }
            }
        }
    }

    /// Every text E³ stored on a drawing sheet against the texts Ohmline draws there: what
    /// is missing and what is extra, sheet by sheet. Run with E3S_FILE and --nocapture.
    #[test]
    #[ignore]
    fn g36_text_fidelity() {
        let Ok(path) = std::env::var("E3S_FILE") else { return };
        let bytes = std::fs::read(&path).unwrap();
        let db = Db::parse(&bytes).unwrap();
        let (p, _) = import(&path, &bytes, Library::default()).unwrap();
        let d = crate::engine::compute(&p);
        let (mut miss_all, mut extra_all) = (0, 0);
        for &sh in db.all(T_SHEET) {
            let sname = db.s(sh, 12);
            let Some(no) = sname.split('#').next().filter(|n| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty()) else { continue };
            let Some(s) = p.sheets.iter().find(|s| s.name == no) else { continue };
            if s.report.is_some() {
                continue;
            }
            let mut want: Vec<String> = vec![];
            for &t in db.all(T_TEXT) {
                let tt = db.u(t, 40) & 0xffff;
                // (texts E³ hides, flag 4 of byte 2, are not drawn there either)
                if db.u(t, 64) != sh || matches!(tt, 5 | 7 | 0x455 | 0x3fe) || db.byte(t, 2) & 4 != 0 {
                    continue;
                }
                for l in tokens(&db.s(t, 56)).lines() {
                    let l = l.trim();
                    if !l.is_empty() {
                        want.push(format!("{tt:x}:{l}"));
                    }
                }
            }
            let mut pen = Texts(vec![]);
            crate::render::draw_sheet(&p, &d, s.id, &mut pen);
            let mut got = pen.0.clone();
            let mut missing = vec![];
            for w in &want {
                let txt = w.split_once(':').unwrap().1;
                if let Some(i) = got.iter().position(|g| g == txt) {
                    got.remove(i);
                } else {
                    missing.push(w.clone());
                }
            }
            miss_all += missing.len();
            extra_all += got.len();
            println!("== sheet {no}: {} E3 texts, {} missing, {} extra", want.len(), missing.len(), got.len());
            println!("   missing: {:?}", missing);
            println!("   extra:   {:?}", got);
        }
        println!("TOTAL missing {miss_all} extra {extra_all}");
    }
}
