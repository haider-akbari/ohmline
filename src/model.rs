//! Domain model: reusable library (symbols, components) and the project database.
//! Units: millimetres, sheet origin top-left, Y grows downward.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub type Id = u64;

// ───────────────────────────── Library ─────────────────────────────

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Typed text slot kinds. The comment gives the matching text-type number of the
/// reference catalogue for traceability (see docs/04).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextType {
    PinName,       // 3
    ComponentCode, // 5
    SignalName,    // 7
    Fixed,         // 11
    DeviceTag,     // 12
    Function,      // 33-like free function text
    RefToMaster,   // 16
    RefToSlave,    // 18
    ContactMirror, // contact arrangement under a master
    SheetRef,      // 1037
    /// The device's location (+…) as a text of its own, when the symbol has one (15)
    Location,
    /// The device's higher-level assignment (=…) as a text of its own (14)
    Hla,
    /// On a master: the name of a slave's pin, as `GateDef::text_pins` assigns it (1070)
    SlavePin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Graphic {
    Line { a: [f32; 2], b: [f32; 2] },
    Dashed { a: [f32; 2], b: [f32; 2] },
    Rect { a: [f32; 2], b: [f32; 2], fill: bool },
    Circle { c: [f32; 2], r: f32, fill: bool },
    Poly { pts: Vec<[f32; 2]>, closed: bool, fill: bool },
    Label {
        p: [f32; 2],
        h: f32,
        text: String,
        align: Align,
        /// written upwards (turned 90° anticlockwise)
        #[serde(default, skip_serializing_if = "is_false")]
        vertical: bool,
    },
    /// A line or polygon with its own line style, colour and fill (imported drawings). No
    /// colour means the symbol's ink; a fill is drawn in its own colour.
    Path {
        pts: Vec<[f32; 2]>,
        #[serde(default, skip_serializing_if = "is_false")]
        closed: bool,
        line: LineStyle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<[u8; 3]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill: Option<[u8; 3]>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PinDir {
    #[default]
    Any,
    Up,
    Down,
    Left,
    Right,
}

impl PinDir {
    pub const ALL: [PinDir; 5] = [PinDir::Any, PinDir::Up, PinDir::Down, PinDir::Left, PinDir::Right];
    pub fn is_any(&self) -> bool {
        *self == PinDir::Any
    }
    pub fn label(self) -> &'static str {
        match self {
            PinDir::Any => "Any",
            PinDir::Up => "Up",
            PinDir::Down => "Down",
            PinDir::Left => "Left",
            PinDir::Right => "Right",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SymNode {
    pub no: u32,
    pub x: f32,
    pub y: f32,
    /// Optional connection direction on authored symbols (QT pp. 125–136; G40).
    #[serde(default, skip_serializing_if = "PinDir::is_any")]
    pub dir: PinDir,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextSlot {
    pub ttype: TextType,
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub align: Align,
    #[serde(default)]
    pub node: Option<u32>,
    #[serde(default)]
    pub text: String,
    /// written upwards (turned 90° anticlockwise)
    #[serde(default, skip_serializing_if = "is_false")]
    pub vertical: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SymKind {
    Normal,
    Terminal,
    SignalRef,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SymbolDef {
    pub name: String,
    pub version: u32,
    pub class: String,
    pub description: String,
    pub kind: SymKind,
    pub graphics: Vec<Graphic>,
    pub nodes: Vec<SymNode>,
    pub texts: Vec<TextSlot>,
    /// Optional explicit symbol bounding box `[lo, hi]` around origin `(0,0)` (QT pp. 125–136; G40).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<([f32; 2], [f32; 2])>,
}

impl SymbolDef {
    /// The symbol drawn `k` times its size about its origin (graphics, pins and texts).
    pub fn scaled(&self, k: f32) -> SymbolDef {
        let sp = |p: [f32; 2]| [p[0] * k, p[1] * k];
        let mut s = self.clone();
        for g in &mut s.graphics {
            match g {
                Graphic::Line { a, b } | Graphic::Dashed { a, b } | Graphic::Rect { a, b, .. } => {
                    *a = sp(*a);
                    *b = sp(*b);
                }
                Graphic::Circle { c, r, .. } => {
                    *c = sp(*c);
                    *r *= k;
                }
                Graphic::Poly { pts, .. } | Graphic::Path { pts, .. } => pts.iter_mut().for_each(|p| *p = sp(*p)),
                Graphic::Label { p, h, .. } => {
                    *p = sp(*p);
                    *h *= k;
                }
            }
        }
        for n in &mut s.nodes {
            n.x *= k;
            n.y *= k;
        }
        for t in &mut s.texts {
            t.x *= k;
            t.y *= k;
            t.h *= k;
        }
        s.bounds = s.bounds.map(|(a, b)| (sp(a), sp(b)));
        s
    }
    pub fn node(&self, no: u32) -> Option<&SymNode> {
        self.nodes.iter().find(|n| n.no == no)
    }
    /// Bounding box of graphics and nodes (symbol units), or explicit `bounds` if set.
    pub fn bbox(&self) -> ([f32; 2], [f32; 2]) {
        if let Some((lo, hi)) = self.bounds {
            return ([lo[0].min(hi[0]), lo[1].min(hi[1])], [lo[0].max(hi[0]), lo[1].max(hi[1])]);
        }
        let mut lo = [f32::MAX, f32::MAX];
        let mut hi = [f32::MIN, f32::MIN];
        let mut add = |p: [f32; 2]| {
            lo[0] = lo[0].min(p[0]);
            lo[1] = lo[1].min(p[1]);
            hi[0] = hi[0].max(p[0]);
            hi[1] = hi[1].max(p[1]);
        };
        for g in &self.graphics {
            match g {
                Graphic::Line { a, b } | Graphic::Dashed { a, b } | Graphic::Rect { a, b, .. } => {
                    add(*a);
                    add(*b);
                }
                Graphic::Circle { c, r, .. } => {
                    add([c[0] - r, c[1] - r]);
                    add([c[0] + r, c[1] + r]);
                }
                Graphic::Poly { pts, .. } | Graphic::Path { pts, .. } => pts.iter().for_each(|p| add(*p)),
                Graphic::Label { p, .. } => add(*p),
            }
        }
        for n in &self.nodes {
            add([n.x, n.y]);
        }
        if lo[0] > hi[0] {
            return ([0.0, 0.0], [1.0, 1.0]);
        }
        (lo, hi)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompKind {
    Device,
    Terminal,
    SignalRef,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionStatus {
    Current,
    Old,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinDef {
    pub no: u32,
    pub name: String,
}

/// A symbol slot of a component (the reference product calls it a gate).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GateDef {
    pub no: u32,
    pub symbol: String,
    /// (symbol node number, component pin number)
    pub map: Vec<(u32, u32)>,
    /// Ordered slave gates; non-empty ⇒ this gate is a master.
    #[serde(default)]
    pub slaves: Vec<u32>,
    /// On a master: the symbol's slave-pin texts (index among the symbol's texts) → the
    /// component pin whose name they show.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub text_pins: BTreeMap<u32, u32>,
    /// Explicit mapping from master symbol `TextType::RefToSlave` slot index → slave gate number.
    /// When empty, `TextType::RefToSlave` slots fall back to positional order in `slaves`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ref_slots: BTreeMap<u32, u32>,
    /// Persisted position `[x, y]` in mm on the graphical Component Builder grid canvas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor_pos: Option<[f32; 2]>,
    /// Explicit master designation (allows marking a gate as master before attaching slaves).
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_master_role: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentDef {
    pub name: String,
    pub version: u32,
    pub status: VersionStatus,
    pub kind: CompKind,
    pub part_number: String,
    pub supplier: String,
    pub description: String,
    pub class_path: Vec<String>,
    pub letter_code: String,
    pub price: f64,
    pub attributes: BTreeMap<String, String>,
    pub pins: Vec<PinDef>,
    pub gates: Vec<GateDef>,
    /// Optional product image path or data URI shown in Preview (W3; G10).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub image_path: String,
    /// Optional embedded product image RGBA pixels `(width, height, base64_or_hex)` or path; we
    /// also support inline `[w, h]` + raw RGBA bytes via `SheetImage` / `ProductImage` when imported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<EmbeddedImage>,
    /// An assembly: the parts a device of this component brings along (devices under it,
    /// named after it: `Q1` brings `Q1.F11`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<AsmPart>,
    /// The description in other languages (language code → text), for parts lists in the
    /// project's drawing language.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub descriptions: BTreeMap<String, String>,
}

/// A part of an assembly component.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AsmPart {
    pub component: String,
    pub version: u32,
    /// the part's name after the assembly's ("F11" in `Q1.F11`)
    pub name: String,
    /// ordered on its own (a line of the bill of material); otherwise it comes with the assembly
    #[serde(default, skip_serializing_if = "is_false")]
    pub in_bom: bool,
}

/// Embedded raster image (product preview picture in G10, or placed sheet image in G47).
///
/// The pixels are shared between copies (undo steps, revision snapshots) instead of being
/// copied with them, and the file keeps them as base64 PNG (`png`). Files written before keep
/// them as hex RGBA (`rgba_hex`, eight characters a pixel); both are read.
#[derive(Clone)]
pub struct EmbeddedImage {
    pub width: u32,
    pub height: u32,
    rgba: std::sync::Arc<[u8]>,
    /// a hash of the pixels, for texture caches
    hash: u64,
    /// the base64 PNG of the file, made once and shared by every copy
    png: std::sync::Arc<std::sync::OnceLock<String>>,
}

impl std::fmt::Debug for EmbeddedImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EmbeddedImage({}×{}, {:016x})", self.width, self.height, self.hash)
    }
}

impl PartialEq for EmbeddedImage {
    fn eq(&self, o: &Self) -> bool {
        self.width == o.width && self.height == o.height && self.hash == o.hash && (std::sync::Arc::ptr_eq(&self.rgba, &o.rgba) || self.rgba == o.rgba)
    }
}

#[derive(Serialize, Deserialize)]
struct EmbeddedImageFile {
    width: u32,
    height: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    png: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    rgba_hex: String,
}

impl Serialize for EmbeddedImage {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let png = self.png.get_or_init(|| encode_png(self.width, self.height, &self.rgba).map(|b| base64_encode(&b)).unwrap_or_default()).clone();
        // a picture PNG cannot hold (none so far) is kept as before
        let rgba_hex = if png.is_empty() && !self.rgba.is_empty() { self.rgba.iter().map(|b| format!("{b:02x}")).collect() } else { String::new() };
        EmbeddedImageFile { width: self.width, height: self.height, png, rgba_hex }.serialize(s)
    }
}

impl<'de> Deserialize<'de> for EmbeddedImage {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let f = EmbeddedImageFile::deserialize(d)?;
        let bytes: Vec<u8> = if !f.png.is_empty() {
            base64_decode(&f.png).and_then(|png| image::load_from_memory_with_format(&png, image::ImageFormat::Png).ok()).map(|im| im.to_rgba8().into_raw()).unwrap_or_default()
        } else {
            let h = f.rgba_hex.as_bytes();
            h.chunks_exact(2).map_while(|c| Some((((c[0] as char).to_digit(16)? << 4) | (c[1] as char).to_digit(16)?) as u8)).collect()
        };
        let im = EmbeddedImage::with_bytes(f.width, f.height, bytes);
        if !f.png.is_empty() {
            let _ = im.png.set(f.png);
        }
        Ok(im)
    }
}

fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    use image::ImageEncoder;
    if w == 0 || h == 0 || rgba.len() as u64 != w as u64 * h as u64 * 4 {
        return None;
    }
    let mut out = vec![];
    image::codecs::png::PngEncoder::new(&mut out).write_image(rgba, w, h, image::ExtendedColorType::Rgba8).ok()?;
    Some(out)
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn base64_encode(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            out.push(if k <= c.len() { B64[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

pub(crate) fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| B64.iter().position(|&x| x == c).map(|v| v as u32);
    let s: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    if s.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    for c in s.chunks(4) {
        let pad = c.iter().rev().take_while(|&&x| x == b'=').count();
        let mut n = 0u32;
        for (k, &x) in c.iter().enumerate() {
            n |= if x == b'=' { 0 } else { val(x)? } << (18 - 6 * k);
        }
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
}

impl EmbeddedImage {
    fn with_bytes(width: u32, height: u32, bytes: Vec<u8>) -> Self {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (width, height, bytes.len()).hash(&mut h);
        bytes.hash(&mut h);
        EmbeddedImage { width, height, rgba: bytes.into(), hash: h.finish(), png: Default::default() }
    }
    /// An image with no pixels (a placeholder).
    pub fn empty() -> Self {
        Self::with_bytes(0, 0, vec![])
    }
    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        let expected = usize::try_from(width).ok()?.checked_mul(usize::try_from(height).ok()?)?.checked_mul(4)?;
        if expected != rgba.len() {
            return None;
        }
        let mut v = Vec::new();
        v.try_reserve_exact(expected).ok()?;
        v.extend_from_slice(rgba);
        Some(Self::with_bytes(width, height, v))
    }
    /// The pixels, or None when they do not match the size.
    /// The picture as base64 PNG (made once and shared), empty if it cannot be encoded (G134).
    pub fn png_base64(&self) -> String {
        self.png.get_or_init(|| encode_png(self.width, self.height, &self.rgba).map(|b| base64_encode(&b)).unwrap_or_default()).clone()
    }
    pub fn to_rgba(&self) -> Option<Vec<u8>> {
        self.rgba_bytes().map(|b| b.to_vec())
    }
    pub fn rgba_bytes(&self) -> Option<&[u8]> {
        let expected = usize::try_from(self.width).ok()?.checked_mul(usize::try_from(self.height).ok()?)?.checked_mul(4)?;
        (self.rgba.len() == expected).then_some(&self.rgba[..])
    }
    /// A hash of size and pixels (stable while the image lives).
    pub fn content_hash(&self) -> u64 {
        self.hash
    }
    #[cfg(test)]
    pub fn malformed(width: u32, height: u32) -> Self {
        Self::with_bytes(width, height, vec![])
    }
}

/// Kind of a drawn shape on a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeKind {
    /// straight line: two points
    Line,
    /// rectangle: two opposite corners
    Rect,
    /// circle / ellipse: two opposite corners of its box
    Ellipse,
    /// smooth curve through its points
    Curve,
    /// closed polygon through its points
    Polygon,
    /// revision cloud: scalloped outline round its points (two points = a box)
    Cloud,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 6] = [ShapeKind::Line, ShapeKind::Rect, ShapeKind::Ellipse, ShapeKind::Curve, ShapeKind::Polygon, ShapeKind::Cloud];
    pub fn name(self) -> &'static str {
        match self {
            ShapeKind::Line => "Line",
            ShapeKind::Rect => "Rectangle",
            ShapeKind::Ellipse => "Circle / ellipse",
            ShapeKind::Curve => "Curve",
            ShapeKind::Polygon => "Polygon",
            ShapeKind::Cloud => "Revision cloud",
        }
    }
    /// Shapes given by the two corners of a box (resized like a box).
    pub fn is_box(self) -> bool {
        matches!(self, ShapeKind::Rect | ShapeKind::Ellipse)
    }
}

/// Look of a drawn shape: line width, colour, line type and fill.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeStyle {
    /// line width, mm
    pub width: f32,
    /// line colour (None = drawing ink)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(default = "solid")]
    pub line: LineStyle,
    /// fill of a closed shape (None = not filled)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<[u8; 3]>,
}

fn solid() -> LineStyle {
    LineStyle::Solid
}

impl Default for ShapeStyle {
    fn default() -> Self {
        ShapeStyle { width: 0.35, color: None, line: LineStyle::Solid, fill: None }
    }
}

/// A line, rectangle, circle, curve, polygon or revision cloud drawn on a sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetShape {
    pub id: Id,
    pub sheet: Id,
    pub kind: ShapeKind,
    pub pts: Vec<[f32; 2]>,
    #[serde(default)]
    pub style: ShapeStyle,
    /// U21: behind or in front of the drawing, and the place in that stack
    #[serde(default, skip_serializing_if = "is_default")]
    pub layer: Layer,
}

/// U21: where a drawn shape or placed image sits in the sheet's stack: behind the drawing
/// (wires, symbols, texts; the default) or in front of it, and its order within that layer
/// (higher `z` on top).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    #[serde(default, skip_serializing_if = "is_false")]
    pub front: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub z: i32,
}

/// A shape or image of a sheet's stack (U21).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayerItem {
    Image(Id),
    Shape(Id),
}

/// Arrange ▸ Bring to Front / Bring Forward / Send Backward / Send to Back (U21).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrange {
    ToFront,
    Forward,
    Backward,
    ToBack,
}

/// Placed raster image on a cover or schematic sheet (G47).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetImage {
    pub id: Id,
    pub sheet: Id,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub name: String,
    pub image: EmbeddedImage,
    /// G47: an imported DXF drawing (side view, detail …) placed as vectors, scaled into the
    /// item's box; `image` is then empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dxf: Option<DxfGroup>,
    /// U21: behind or in front of the drawing, and the place in that stack
    #[serde(default, skip_serializing_if = "is_default")]
    pub layer: Layer,
}

impl ComponentDef {
    /// The device structure: every symbol slot (gate number, symbol, slave slots) in order.
    pub fn structure(&self) -> Vec<(u32, &str, &[u32])> {
        let mut v: Vec<(u32, &str, &[u32])> = self.gates.iter().map(|g| (g.no, g.symbol.as_str(), g.slaves.as_slice())).collect();
        v.sort();
        v
    }

    /// Can a device of this component be switched to `other`? Same kind and the same device
    /// structure: the same symbols in the same slots (a 2-pole MCB only to 2-pole MCBs with the
    /// same symbol, a contactor only to contactors with the same main, NO, NC and coil symbols).
    /// Pin numbers may differ.
    pub fn same_structure(&self, other: &ComponentDef) -> bool {
        self.kind == other.kind && self.structure() == other.structure()
    }

    pub fn pin(&self, no: u32) -> Option<&PinDef> {
        self.pins.iter().find(|p| p.no == no)
    }
    pub fn gate(&self, no: u32) -> Option<&GateDef> {
        self.gates.iter().find(|g| g.no == no)
    }
    /// Master gate of a given slave gate (first master that lists it).
    pub fn master_of(&self, slave: u32) -> Option<u32> {
        self.gates.iter().find(|g| g.slaves.contains(&slave) || g.ref_slots.values().any(|&s| s == slave)).map(|g| g.no)
    }
    pub fn is_master(&self, gate: u32) -> bool {
        self.gate(gate).map(|g| !g.slaves.is_empty() || !g.ref_slots.is_empty() || g.is_master_role).unwrap_or(false)
    }
    /// Pins drawn on no symbol (the reference's ".NOCONN." gate).
    pub fn undrawn_pins(&self) -> Vec<&PinDef> {
        self.pins
            .iter()
            .filter(|p| !self.gates.iter().any(|g| g.map.iter().any(|(_, pin)| *pin == p.no)))
            .collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Library {
    pub symbols: Vec<SymbolDef>,
    pub components: Vec<ComponentDef>,
    /// Named plot-frame templates stored in the library (`Format ▸ Plot Frame...`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<FrameDef>,
    /// Reusable wired subcircuits (G37): symbols with their connections, inserted as a group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub macros: Vec<MacroDef>,
    /// Project templates (G57): a frame with its standard sheets (cover, notes, legends, lists),
    /// offered by File ▸ New. Saved with File ▸ Save as Template.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<TemplateDef>,
    /// Where each component and symbol sits, for the lookups every drawing, list and check
    /// makes many times over (rebuilt whenever it no longer matches the lists).
    #[serde(skip)]
    pub lookup: LibLookup,
}

/// Index of a library's components (name, version) and symbols (name: its newest version).
#[derive(Default)]
pub struct LibLookup {
    inner: std::sync::RwLock<Option<LibIndex>>,
}

struct LibIndex {
    lens: (usize, usize),
    /// name → (version, index) of every component with that name
    comps: HashMap<String, Vec<(u32, usize)>>,
    syms: HashMap<String, usize>,
}

impl Clone for LibLookup {
    fn clone(&self) -> Self {
        LibLookup::default()
    }
}
impl PartialEq for LibLookup {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl std::fmt::Debug for LibLookup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LibLookup")
    }
}

/// A project template (G57): a project kept as the start of new ones, with its frame, standard
/// sheets, attributes and settings. Revisions, change marks and frozen list data are not kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TemplateDef {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub project: Box<Project>,
}

/// One symbol of a macro: a gate of a macro-local device `dev` (symbols with the same `dev`
/// become one device), placed at an offset from the macro origin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroItem {
    pub dev: u32,
    pub comp: String,
    pub version: u32,
    pub gate_no: u32,
    pub dx: f32,
    pub dy: f32,
    #[serde(default)]
    pub rot: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub function: String,
    /// Texts left out of this symbol, and its scale (1 = as drawn).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub hidden: BTreeSet<u32>,
    #[serde(default = "one_f32", skip_serializing_if = "is_one_f32")]
    pub scale: f32,
}

/// One wire segment of a macro, relative to the macro origin. Ends that land on an existing
/// line when inserted join it (open points resolve).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroWire {
    pub a: [f32; 2],
    pub b: [f32; 2],
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub section: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MacroDef {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub items: Vec<MacroItem>,
    #[serde(default)]
    pub wires: Vec<MacroWire>,    /// The macro's identity, kept across renames and edits; given when first stored.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub guid: String,
    /// Counts up each time the macro is stored again.
    #[serde(default)]
    pub revision: u32,
}

/// A terminal strip: its terminals are devices whose `parent` is the strip. The strip's
/// designation is its terminals' (they share name, =HLA and +location); a part of its own
/// (rail, end plates, marker carrier) goes on the bill of material.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Strip {
    pub id: Id,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hla: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub loc: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub part_number: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub supplier: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: BTreeMap<String, String>,
}

impl Project {
    /// Is `d` a terminal (of some strip)?
    pub fn is_terminal(&self, d: &Device) -> bool {
        self.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false)
    }

    /// The strip a terminal belongs to.
    pub fn strip_of(&self, d: &Device) -> Option<&Strip> {
        d.parent.and_then(|p| self.strips.get(&p))
    }

    /// The strip named `name` at =`hla` +`loc`.
    pub fn strip_at(&self, name: &str, hla: &str, loc: &str) -> Option<&Strip> {
        self.strips.values().find(|s| s.name == name && s.hla == hla && s.loc == loc)
    }

    /// Keep the strips in step with their terminals: every terminal belongs to the strip of
    /// its designation (made when missing); a strip whose terminals were all renamed or moved
    /// together follows them, keeping its own data; a strip without terminals goes. Returns
    /// whether anything changed (the revision is not bumped: this only follows the devices).
    pub fn sync_strips(&mut self) -> bool {
        type Key = (String, String, String);
        let mut changed = false;
        let terms: Vec<(Id, Key, Option<Id>)> = self
            .devices
            .values()
            .filter(|d| self.is_terminal(d))
            .map(|d| (d.id, (d.name.clone(), d.hla.clone(), d.loc.clone()), d.parent.filter(|p| self.strips.contains_key(p))))
            .collect();
        let mut by_key: HashMap<Key, Id> = self.strips.values().map(|s| ((s.name.clone(), s.hla.clone(), s.loc.clone()), s.id)).collect();
        // a strip whose terminals all carry one other designation, free there, follows them
        let mut keys_of: HashMap<Id, BTreeSet<&Key>> = HashMap::new();
        for t in &terms {
            if let Some(sid) = t.2 {
                keys_of.entry(sid).or_default().insert(&t.1);
            }
        }
        for (sid, keys) in keys_of {
            if keys.len() != 1 {
                continue;
            }
            let k = *keys.iter().next().unwrap();
            let s = self.strips.get_mut(&sid).unwrap();
            let cur: Key = (s.name.clone(), s.hla.clone(), s.loc.clone());
            if &cur != k && !by_key.contains_key(k) {
                (s.name, s.hla, s.loc) = k.clone();
                by_key.remove(&cur);
                by_key.insert(k.clone(), sid);
                changed = true;
            }
        }
        // every terminal under the strip of its designation
        for (id, key, _) in terms {
            let sid = match by_key.get(&key) {
                Some(&s) => s,
                None => {
                    let sid = self.alloc();
                    self.strips.insert(sid, Strip { id: sid, name: key.0.clone(), hla: key.1.clone(), loc: key.2.clone(), ..Default::default() });
                    by_key.insert(key, sid);
                    changed = true;
                    sid
                }
            };
            let d = self.devices.get_mut(&id).unwrap();
            if d.parent != Some(sid) {
                d.parent = Some(sid);
                changed = true;
            }
        }
        let used: BTreeSet<Id> = self.devices.values().filter_map(|d| d.parent).collect();
        let before = self.strips.len();
        self.strips.retain(|id, _| used.contains(id));
        changed | (self.strips.len() != before)
    }

    /// Remove everything drawn on sheet `id` (not the sheet itself); its symbols become
    /// unplaced.
    pub fn clear_sheet_content(&mut self, id: Id) {
        for g in self.gates.values_mut() {
            if g.sheet == Some(id) {
                g.sheet = None;
            }
        }
        self.wires.retain(|_, w| w.sheet != id);
        self.nodes.retain(|_, n| n.sheet != id);
        self.texts.retain(|_, t| t.sheet != id);
        self.fields.retain(|_, f| f.sheet != id);
        self.images.retain(|_, im| im.sheet != id);
        self.shapes.retain(|_, s| s.sheet != id);
        self.change_marks.retain(|m| m.sheet != id);
        self.sheet_attrs.remove(&id);
    }

    /// Rename or move a whole strip: the strip and every terminal of it. Refused (false) when
    /// another strip already has that designation (M22: the two would merge into one).
    pub fn rename_strip(&mut self, sid: Id, name: &str, hla: &str, loc: &str) -> bool {
        if self.strips.values().any(|o| o.id != sid && (o.name.as_str(), o.hla.as_str(), o.loc.as_str()) == (name, hla, loc)) {
            return false;
        }
        let Some(s) = self.strips.get_mut(&sid) else { return false };
        (s.name, s.hla, s.loc) = (name.to_string(), hla.to_string(), loc.to_string());
        for d in self.devices.values_mut().filter(|d| d.parent == Some(sid)) {
            (d.name, d.hla, d.loc) = (name.to_string(), hla.to_string(), loc.to_string());
        }
        self.touch();
        true
    }
}

/// What "Make Assembly" builds the assembly under.
#[derive(Clone, Debug, PartialEq)]
pub enum AsmHead {
    /// one of the devices: it becomes the assembly (a breaker over its coils and switches)
    Device(Id),
    /// a new device of its own, with this name, article number, supplier and description
    New { name: String, part_number: String, supplier: String, description: String },
}

impl Project {
    /// Is `d` a part of an assembly (its parent a device, not a strip)?
    pub fn is_assembly_part(&self, d: &Device) -> bool {
        d.parent.map(|p| self.devices.contains_key(&p)).unwrap_or(false)
    }

    /// The parts of the assembly `head`, by name.
    pub fn assembly_parts(&self, head: Id) -> Vec<Id> {
        let mut v: Vec<&Device> = self.devices.values().filter(|d| d.parent == Some(head)).collect();
        v.sort_by_cached_key(|d| crate::reports::natural_key(&d.name));
        v.into_iter().map(|d| d.id).collect()
    }

    /// The part's own name after its assembly's ("F11" of `Q1.F11` under `Q1`).
    pub fn part_short_name(&self, d: &Device) -> String {
        let head = d.parent.and_then(|p| self.devices.get(&p)).map(|h| format!("{}.", h.name)).unwrap_or_default();
        match d.name.strip_prefix(&head) {
            Some(rest) if !head.is_empty() && !rest.is_empty() => rest.to_string(),
            _ => d.name.clone(),
        }
    }

    /// Group `parts` under an assembly. `supplied`: the parts come with the assembly and leave
    /// the bill of material. `follow`: the parts are named after the assembly (`Q1.F11`) and
    /// take its =HLA +location. Returns the assembly device.
    pub fn make_assembly(&mut self, head: AsmHead, parts: &[Id], supplied: bool, follow: bool) -> Option<Id> {
        let hid = match head {
            AsmHead::Device(h) => self.devices.contains_key(&h).then_some(h)?,
            AsmHead::New { name, part_number, supplier, description } => {
                let first = parts.iter().find_map(|i| self.devices.get(i)).map(|d| (d.hla.clone(), d.loc.clone())).unwrap_or_default();
                let cname = format!("ASM:{}", if part_number.trim().is_empty() { name.clone() } else { part_number.clone() });
                let version = self.library.components.iter().filter(|c| c.name == cname).map(|c| c.version).max().unwrap_or(0) + 1;
                let letter: String = name.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
                std::sync::Arc::make_mut(&mut self.library).components.push(ComponentDef {
                    name: cname.clone(),
                    version,
                    status: VersionStatus::Current,
                    kind: CompKind::Device,
                    part_number,
                    supplier,
                    description,
                    class_path: vec!["Assemblies".into()],
                    letter_code: letter,
                    price: 0.0,
                    attributes: BTreeMap::new(),
                    pins: vec![],
                    gates: vec![],
                    image_path: String::new(),
                    picture: None,
                    parts: vec![],
                    descriptions: Default::default(),
                });
                let id = self.create_device(&cname, version)?;
                let d = self.devices.get_mut(&id).unwrap();
                d.name = name;
                (d.hla, d.loc) = first;
                id
            }
        };
        for &id in parts.iter().filter(|&&i| i != hid) {
            // a part that was an assembly itself hands its parts over
            if self.devices.get(&id).map(|d| self.is_terminal(d)).unwrap_or(true) {
                continue;
            }
            for sub in self.assembly_parts(id) {
                self.devices.get_mut(&sub).unwrap().parent = Some(hid);
            }
            let d = self.devices.get_mut(&id).unwrap();
            d.parent = Some(hid);
            if supplied {
                d.no_bom = true;
            }
        }
        // the head is no part of anything
        if let Some(h) = self.devices.get_mut(&hid) {
            if h.parent.map(|p| p == hid).unwrap_or(false) {
                h.parent = None;
            }
        }
        if follow {
            self.follow_assembly(hid);
        }
        self.touch();
        Some(hid)
    }

    /// The parts of `head` named after it (`Q1.F11`) with its =HLA +location.
    pub fn follow_assembly(&mut self, head: Id) {
        let Some(h) = self.devices.get(&head).cloned() else { return };
        for id in self.assembly_parts(head) {
            let d = &self.devices[&id];
            let short = match d.name.split_once('.') {
                Some((_, rest)) if !rest.is_empty() => rest.to_string(),
                _ => d.name.clone(),
            };
            let d = self.devices.get_mut(&id).unwrap();
            d.name = format!("{}.{}", h.name, short);
            (d.hla, d.loc) = (h.hla.clone(), h.loc.clone());
        }
    }

    /// Take a part out of its assembly: on the bill of material again, its own name kept.
    pub fn leave_assembly(&mut self, id: Id) {
        if let Some(d) = self.devices.get_mut(&id) {
            if d.parent.is_some() {
                d.parent = None;
                d.no_bom = false;
                self.touch();
            }
        }
    }

    /// Undo an assembly: every part on its own again; a head made only to hold the parts
    /// (no symbols, no article) goes.
    pub fn dissolve_assembly(&mut self, head: Id) {
        for id in self.assembly_parts(head) {
            self.leave_assembly(id);
        }
        let empty = self.devices.get(&head).and_then(|d| self.device_comp(d)).map(|c| c.gates.is_empty() && c.part_number.trim().is_empty()).unwrap_or(false);
        if empty {
            self.delete_device(head);
        }
        self.touch();
    }

    /// Store the assembly `head` in its component: a new device of the component brings
    /// these parts along. The parts' components must be in the project's library.
    pub fn store_assembly(&mut self, head: Id) -> bool {
        let Some(h) = self.devices.get(&head).cloned() else { return false };
        let parts: Vec<AsmPart> = self
            .assembly_parts(head)
            .into_iter()
            .filter_map(|id| self.devices.get(&id))
            .map(|d| AsmPart { component: d.component.clone(), version: d.comp_version, name: self.part_short_name(d), in_bom: !d.no_bom })
            .collect();
        let Some(c) = std::sync::Arc::make_mut(&mut self.library).components.iter_mut().find(|c| c.name == h.component && c.version == h.comp_version) else { return false };
        c.parts = parts;
        self.touch();
        true
    }

    /// The parts an assembly component brings, made as devices under `head` (not placed),
    /// themselves bringing their parts.
    fn create_assembly_parts(&mut self, head: Id, depth: u32) {
        let Some(h) = self.devices.get(&head).cloned() else { return };
        let Some(parts) = self.library.component(&h.component, h.comp_version).map(|c| c.parts.clone()) else { return };
        if depth > 8 {
            return;
        }
        for part in parts {
            let Some(id) = self.create_device_one(&part.component, part.version) else { continue };
            let d = self.devices.get_mut(&id).unwrap();
            d.name = format!("{}.{}", h.name, part.name);
            (d.hla, d.loc) = (h.hla.clone(), h.loc.clone());
            d.parent = Some(head);
            d.no_bom = !part.in_bom;
            self.create_assembly_parts(id, depth + 1);
        }
    }
}

/// How a project's component stands against the component database.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibState {
    /// not in the database yet
    New,
    /// the database has the same name and version, identical
    Same,
    /// the database has the same name and version, but it differs
    Differs,
}

/// A component of a project that could be saved to the component database.
#[derive(Clone, Debug, PartialEq)]
pub struct LibExportRow {
    pub name: String,
    pub version: u32,
    pub description: String,
    pub devices: usize,
    pub state: LibState,
    /// its symbols differ from the database's symbols of the same name
    pub symbols_differ: bool,
}

/// What `save_to_library` did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LibExportDone {
    pub components: usize,
    pub replaced: usize,
    pub symbols: usize,
    pub frames: usize,
}

impl Project {
    /// The components the devices use (on `sheet` only, when given), with how each stands
    /// against `lib`, sorted by name.
    pub fn library_export_rows(&self, lib: &Library, sheet: Option<Id>) -> Vec<LibExportRow> {
        let mut used: BTreeMap<(String, u32), usize> = BTreeMap::new();
        for d in self.devices.values() {
            if let Some(sid) = sheet {
                if !self.gates.values().any(|g| g.device == d.id && g.sheet == Some(sid)) {
                    continue;
                }
            }
            *used.entry((d.component.clone(), d.comp_version)).or_default() += 1;
        }
        used.into_iter()
            .filter_map(|((name, version), devices)| {
                let c = self.library.component(&name, version)?;
                let state = match lib.component(&name, version) {
                    None => LibState::New,
                    Some(l) if l == c => LibState::Same,
                    Some(_) => LibState::Differs,
                };
                let symbols_differ = c.gates.iter().any(|g| match (self.library.symbol(&g.symbol), lib.symbol(&g.symbol)) {
                    (Some(a), Some(b)) => a != b,
                    _ => false,
                });
                Some(LibExportRow { name, version, description: c.description.clone(), devices, state, symbols_differ })
            })
            .collect()
    }

    /// Copy the components `picked` (name, version) and the symbols they draw with into
    /// `lib`, replacing what `lib` has under the same name and version; with `frames`, the
    /// plot frames the sheets use go along too.
    pub fn save_to_library(&self, lib: &mut Library, picked: &[(String, u32)], frames: bool) -> LibExportDone {
        let mut done = LibExportDone::default();
        // an assembly takes its parts' components along
        let mut picked: Vec<(String, u32)> = picked.to_vec();
        let mut k = 0;
        while k < picked.len() {
            if let Some(c) = self.library.component(&picked[k].0, picked[k].1) {
                for part in &c.parts {
                    let key = (part.component.clone(), part.version);
                    if !picked.contains(&key) {
                        picked.push(key);
                    }
                }
            }
            k += 1;
        }
        for (name, version) in &picked {
            let Some(c) = self.library.component(name, *version) else { continue };
            for g in &c.gates {
                let Some(sym) = self.library.symbol(&g.symbol) else { continue };
                if lib.symbol(&sym.name) != Some(sym) {
                    lib.symbols.retain(|x| !(x.name == sym.name && x.version == sym.version));
                    lib.symbols.push(sym.clone());
                    done.symbols += 1;
                }
            }
            match lib.components.iter_mut().find(|x| x.name == c.name && x.version == c.version) {
                Some(x) if x == c => {}
                Some(x) => {
                    *x = c.clone();
                    done.replaced += 1;
                }
                None => {
                    lib.components.push(c.clone());
                    done.components += 1;
                }
            }
        }
        if frames {
            // the frames the sheets name, and the project's own one for sheets naming none
            let names: BTreeSet<&str> = self.sheets.iter().filter_map(|s| s.frame_name.as_deref()).filter(|n| !n.trim().is_empty()).collect();
            let mut used: Vec<FrameDef> = names.into_iter().filter_map(|n| self.named_frame(n)).collect();
            if self.sheets.iter().any(|s| s.frame_name.as_deref().map(|n| n.trim().is_empty()).unwrap_or(true)) && !used.iter().any(|f| f.name == self.frame.name) {
                used.push(self.frame.clone());
            }
            for f in &used {
                match lib.frames.iter_mut().find(|x| x.name == f.name) {
                    Some(x) if x == f => {}
                    Some(x) => {
                        *x = f.clone();
                        done.frames += 1;
                    }
                    None => {
                        lib.frames.push(f.clone());
                        done.frames += 1;
                    }
                }
            }
        }
        done
    }
}

impl Library {
    pub fn symbol(&self, name: &str) -> Option<&SymbolDef> {
        if let Some(sy) = self.indexed(|ix| ix.syms.get(name).copied()).and_then(|i| self.symbols.get(i)) {
            if sy.name == name {
                return Some(sy);
            }
        }
        let found = self.symbols.iter().filter(|s| s.name == name).max_by_key(|s| s.version);
        if found.is_some() {
            if let Ok(mut g) = self.lookup.inner.write() {
                *g = None;
            }
        }
        found
    }
    /// The symbol drawn for vertical use (E³'s `NAME¶Vertical`; `NAME@Vertical` is typed
    /// more easily), if the library has one.
    pub fn vertical_variant(&self, base: &str) -> Option<&SymbolDef> {
        let base = base.split(['¶', '@']).next().unwrap_or(base);
        self.symbols
            .iter()
            .filter(|s| s.name.len() > base.len() && s.name.starts_with(base) && { let rest = &s.name[base.len()..]; (rest.starts_with('¶') || rest.starts_with('@')) && rest[rest.chars().next().unwrap().len_utf8()..].eq_ignore_ascii_case("vertical") })
            .max_by_key(|s| s.version)
    }
    fn indexed(&self, f: impl Fn(&LibIndex) -> Option<usize>) -> Option<usize> {
        let lens = (self.components.len(), self.symbols.len());
        if let Ok(g) = self.lookup.inner.read() {
            if let Some(ix) = g.as_ref().filter(|ix| ix.lens == lens) {
                return f(ix);
            }
        }
        let mut comps: HashMap<String, Vec<(u32, usize)>> = HashMap::new();
        for (i, c) in self.components.iter().enumerate() {
            let v: &mut Vec<(u32, usize)> = comps.entry(c.name.clone()).or_default();
            if !v.iter().any(|e| e.0 == c.version) {
                v.push((c.version, i));
            }
        }
        let mut syms: HashMap<String, usize> = HashMap::new();
        for (i, sy) in self.symbols.iter().enumerate() {
            let e = syms.entry(sy.name.clone()).or_insert(i);
            if self.symbols[*e].version < sy.version {
                *e = i;
            }
        }
        let ix = LibIndex { lens, comps, syms };
        let r = f(&ix);
        if let Ok(mut g) = self.lookup.inner.write() {
            *g = Some(ix);
        }
        r
    }

    pub fn component(&self, name: &str, version: u32) -> Option<&ComponentDef> {
        // the index is checked against the entry it names: a list changed in place (a renamed
        // or replaced component) falls back to a search and a fresh index
        if let Some(c) = self.indexed(|ix| ix.comps.get(name).and_then(|v| v.iter().find(|e| e.0 == version)).map(|e| e.1)).and_then(|i| self.components.get(i)) {
            if c.name == name && c.version == version {
                return Some(c);
            }
        }
        let found = self.components.iter().position(|c| c.name == name && c.version == version)?;
        if let Ok(mut g) = self.lookup.inner.write() {
            *g = None;
        }
        self.components.get(found)
    }
    pub fn current_component(&self, name: &str) -> Option<&ComponentDef> {
        self.components
            .iter()
            .filter(|c| c.name == name && c.status == VersionStatus::Current)
            .max_by_key(|c| c.version)
    }
    pub fn current_components(&self) -> impl Iterator<Item = &ComponentDef> {
        self.components.iter().filter(|c| c.status == VersionStatus::Current)
    }
    /// Store a component as a new version, marking older versions as Old.
    pub fn save_component_version(&mut self, mut c: ComponentDef) -> u32 {
        let next = self
            .components
            .iter()
            .filter(|x| x.name == c.name)
            .map(|x| x.version)
            .max()
            .map(|v| v + 1)
            .unwrap_or(1);
        for x in self.components.iter_mut().filter(|x| x.name == c.name) {
            x.status = VersionStatus::Old;
        }
        c.version = next;
        c.status = VersionStatus::Current;
        self.components.push(c);
        next
    }
    /// Store or update a symbol in the library (bumps version if `name` already exists; G40).
    pub fn save_symbol(&mut self, mut s: SymbolDef) -> u32 {
        // M20: the newest version is the one replaced (several can be kept)
        if let Some(existing) = self.symbols.iter_mut().filter(|x| x.name == s.name).max_by_key(|x| x.version) {
            s.version = existing.version + 1;
            *existing = s;
            existing.version
        } else {
            s.version = s.version.max(1);
            let v = s.version;
            self.symbols.push(s);
            v
        }
    }
    pub fn macro_def(&self, name: &str) -> Option<&MacroDef> {
        self.macros.iter().find(|m| m.name == name)
    }
    /// Store or replace a macro by name (G37).
    pub fn save_macro(&mut self, mut m: MacroDef) {
        if let Some(x) = self.macros.iter_mut().find(|x| x.name == m.name) {
            // the same macro, one revision on
            m.guid = if x.guid.is_empty() { new_guid() } else { x.guid.clone() };
            m.revision = x.revision + 1;
            *x = m;
        } else {
            if m.guid.is_empty() {
                m.guid = new_guid();
            }
            m.revision = m.revision.max(1);
            self.macros.push(m);
        }
    }
    /// Find a named plot frame in the library (case-insensitive fallback).
    pub fn frame(&self, name: &str) -> Option<&FrameDef> {
        self.frames
            .iter()
            .find(|f| f.name == name)
            .or_else(|| self.frames.iter().find(|f| f.name.eq_ignore_ascii_case(name)))
    }
    /// Ensure built-in starter frames (`"Classic"` and `"Utility"`) are present when opening older `.ohmlib` files.
    pub fn ensure_builtin_frames(&mut self) {
        if self.frame("Classic").is_none() {
            self.frames.insert(0, FrameDef::default());
        }
        if self.frame("Utility").is_none() {
            self.frames.push(FrameDef::utility());
        }
    }
    /// Save or update a named plot frame in the library.
    /// Store a project template, replacing one of the same name (G57).
    pub fn save_template(&mut self, t: TemplateDef) {
        match self.templates.iter_mut().find(|x| x.name == t.name) {
            Some(x) => *x = t,
            None => self.templates.push(t),
        }
    }
    pub fn save_frame(&mut self, mut f: FrameDef) {
        if f.name.trim().is_empty() {
            f.name = "Custom Frame".into();
        }
        if let Some(existing) = self.frames.iter_mut().find(|x| x.name == f.name) {
            *existing = f;
        } else {
            self.frames.push(f);
        }
    }
    /// Suggest a unique copy name (`"<base> (Copy)"`, `"<base> (Copy 2)"`, ...) not colliding with `extra_names`.
    pub fn unique_frame_copy_name(&self, base: &str, extra_names: &[String]) -> String {
        let root = base.trim();
        let root = if root.is_empty() { "Frame" } else { root };
        let taken = |cand: &str| {
            self.frames.iter().any(|f| f.name.eq_ignore_ascii_case(cand))
                || extra_names.iter().any(|n| n.eq_ignore_ascii_case(cand))
        };
        let first = format!("{root} (Copy)");
        if !taken(&first) {
            return first;
        }
        for idx in 2..1000 {
            let cand = format!("{root} (Copy {idx})");
            if !taken(&cand) {
                return cand;
            }
        }
        format!("{root} (Copy)")
    }
}

// ───────────────────────────── Project ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireNumbering {
    /// 1, 2, 3 … through the project
    Number,
    /// page.serial, restarting on every page: 3.1, 3.2 …
    SheetNumber,
    /// page.column of the connection's start, a letter for more in one column: 3.4, 3.4a …
    SheetColumn,
    /// the device pin the connection starts from: -K1:13
    DevicePin,
    /// both ends of the connection: -K1:13/-X1:2
    DevicePinBoth,
}

impl WireNumbering {
    pub const ALL: [WireNumbering; 5] =
        [WireNumbering::Number, WireNumbering::SheetNumber, WireNumbering::SheetColumn, WireNumbering::DevicePin, WireNumbering::DevicePinBoth];
    pub fn label(self) -> &'static str {
        match self {
            WireNumbering::Number => "Serial (1, 2, 3)",
            WireNumbering::SheetNumber => "Page.serial (3.1)",
            WireNumbering::SheetColumn => "Page.column (3.4)",
            WireNumbering::DevicePin => "Device pin (-K1:13)",
            WireNumbering::DevicePinBoth => "From/to pins (-K1:13/-X1:2)",
        }
    }
}

/// What a wire shows on the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WireLabel {
    #[default]
    Number,
    Signal,
    /// wire number on one side of the wire, signal name on the other
    Both,
}

impl WireLabel {
    pub const ALL: [WireLabel; 3] = [WireLabel::Number, WireLabel::Signal, WireLabel::Both];
    pub fn label(self) -> &'static str {
        match self {
            WireLabel::Number => "Wire number",
            WireLabel::Signal => "Signal name",
            WireLabel::Both => "Wire number + signal",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub grid_mm: f32,
    /// Snap distance in mm when clicking near pins/nodes or free points (P4 default 1.5 mm; G20).
    #[serde(default = "default_snap_mm")]
    pub snap_mm: f32,
    pub numbering: WireNumbering,
    pub number_start: u32,
    /// Terminals interrupt wire numbering (reference default; "IgnoreTerminals" = false here).
    pub terminals_interrupt: bool,
    /// What wires print on the drawing.
    #[serde(default)]
    pub wire_label: WireLabel,
    /// Unnamed signals take the wire number of their first connection as their name.
    #[serde(default)]
    pub signal_from_wire: bool,
    pub sep_hla: String,
    pub sep_loc: String,
    pub sep_dev: String,
    pub sep_pin: String,
    /// Deleting a symbol that sits in a connection joins the two wire ends again when both
    /// carry the same wire data (reference "Reconnect after deleting symbols", on there; G32).
    #[serde(default = "default_true")]
    pub reconnect_after_delete: bool,
    /// Allow inserting a symbol into an existing connection line when dropped on it (P4; G20).
    #[serde(default = "default_true")]
    pub insert_into_wire: bool,
    /// Kinds of change Revision Management leaves out of the Modification list, the change
    /// marks and the comparisons (they are still archived with each release).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub rev_hidden: BTreeSet<crate::revision::ChangeCat>,
    /// A modification release clouds the changed objects on the schematics; off, only the
    /// title blocks of the changed sheets show the release.
    #[serde(default = "default_true")]
    pub rev_clouds: bool,
    /// A modification release keeps the clouds of the earlier modification releases since the
    /// last project release (each with its own index); off, its clouds replace them.
    #[serde(default)]
    pub rev_keep_clouds: bool,
    /// Allow loops inside a connection net without warning (P4; G20).
    #[serde(default)]
    pub allow_net_loops: bool,
    /// Shorten device designations on the sheet against the sheet/field `=` and `+` (P4; G20/G44).
    #[serde(default = "default_true")]
    pub shorten_designation: bool,
    /// Newly placed devices inherit the sheet/field `=` and `+` (P4; G20/G49).
    #[serde(default = "default_true")]
    pub use_sheet_area: bool,
    /// Changing a sheet/field `=` or `+` carries its devices along (P4; G20/G49).
    #[serde(default = "default_true")]
    pub rename_with_sheet_area: bool,
    /// Keep clicked wire points at free angles by default instead of orthogonal right-angle bends (G4).
    #[serde(default)]
    pub wire_free_angle: bool,
    /// Stay in connection drawing mode after completing a connection instead of returning to Select (G4).
    #[serde(default)]
    pub wire_continuous: bool,
    /// "Connect and use default wire" vs "connect only graphically": draws mid-wire type marker (G5/G23).
    #[serde(default)]
    pub use_default_wire: bool,
    /// Default wire family/type shown in mid-wire markers when `use_default_wire` is active (P1/W4: H07V-K).
    #[serde(default = "default_wire_type")]
    pub default_wire_type: String,
    /// Active drawing language code (empty or "en" uses original text unless overridden in `translations`; G45).
    #[serde(default)]
    pub language: String,
    /// Terminal plan configuration (G43): selected terminal strip designations (empty = all
    /// strips), custom sheet-name prefix (default "TP"), starting page number (default 1), and
    /// whether adjacent terminals sharing a potential show jumper bridges.
    #[serde(default)]
    pub terminal_plan_strips: Vec<String>,
    #[serde(default = "default_tp_prefix")]
    pub terminal_plan_prefix: String,
    #[serde(default = "default_one")]
    pub terminal_plan_start: u32,
    #[serde(default = "default_true")]
    pub terminal_plan_jumpers: bool,
    /// Lists whose report sheets are numbered with the sheets, continuing the page serial
    /// (set by Sheet Renumber), instead of BOM.1, TP.1, …
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub serial_reports: Vec<ReportKind>,
    /// G17: how the Sheets and Devices trees are laid out (Tree Control Properties).
    #[serde(default)]
    pub tree_layout: TreeLayout,
    /// The user-defined hierarchy of the Sheets, Devices and Signals trees (Tree Control
    /// Properties ▸ Sorting: "Sort by" keys instead of the given structure).
    #[serde(default)]
    pub trees: TreeConfigs,
    /// G18: layout of the generated bill-of-material sheets.
    #[serde(default)]
    pub bom_layout: BomLayout,
    /// Parts lists and terminal plans per higher-level assignment: each =HLA gets its own parts
    /// list pages and its strips' terminal plans, placed after that =HLA's sheets and grouped
    /// with them.
    #[serde(default = "default_true")]
    pub reports_per_hla: bool,
    /// Line weight of symbols and connection lines: 1.25 draws them 0.3 mm wide, 0.4 draws
    /// them 0.1 mm wide as E³ prints them.
    #[serde(default = "default_line_weight")]
    pub line_weight: f32,
    /// Width of the letters of every drawing text, 1 = the font's own (E³ projects: 0.94).
    #[serde(default = "one_f32", skip_serializing_if = "is_one_f32")]
    pub text_width: f32,
    /// G58: sheets are counted per document: {page}/{pages} in the frame give the sheet of
    /// its document with a continuation mark ("3+", last "5-") and the document's sheets.
    #[serde(default, skip_serializing_if = "is_false")]
    pub doc_paging: bool,
    /// G58: sheet-name prefixes of generated lists (e.g. Contents "B", parts list "AC",
    /// terminal plans "V" give B1, AC1, V1); a list not named keeps BOM.1, TP.1, …
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub report_prefixes: BTreeMap<ReportKind, String>,
    /// G59: cross-references name the sheet and the column only ("/RA1.7"), not the row.
    #[serde(default, skip_serializing_if = "is_false")]
    pub xref_column_only: bool,
    /// G151: which verification level Tools ▸ Verify reports at (Release / Development /
    /// Draft). Release shows errors only, Development errors and warnings, Draft everything.
    #[serde(default)]
    pub verify_level: VerifyLevel,
    /// Which references of a signal a signal reference lists (E³'s Auto star / Auto point to point).
    #[serde(default, skip_serializing_if = "SigRefType::is_default")]
    pub sig_ref_type: SigRefType,
    /// Text of one signal reference target; empty = the standard `/page.cell`. Placeholders:
    /// `{hla}` `{loc}` `{page}` `{row}` `{col}` `{cell}` (E³'s Reference Format).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sig_ref_format: String,
    /// Put before / after every target text of a signal reference.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sig_ref_prefix: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sig_ref_suffix: String,
    /// A target on the same sheet leaves out the structure and page (E³'s Shorten).
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub sig_ref_shorten: bool,
    /// CSV exports separate columns with `,` (else `;`, which spreadsheets in most European
    /// locales expect).
    #[serde(default, skip_serializing_if = "is_false")]
    pub csv_comma: bool,
}

/// Verification level for Tools ▸ Verify (G151, E³'s Release / Development / Draft).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerifyLevel {
    Release,
    #[default]
    Development,
    Draft,
}

impl VerifyLevel {
    pub const ALL: [VerifyLevel; 3] = [VerifyLevel::Release, VerifyLevel::Development, VerifyLevel::Draft];
    pub fn label(self) -> &'static str {
        match self {
            VerifyLevel::Release => "Release",
            VerifyLevel::Development => "Development",
            VerifyLevel::Draft => "Draft",
        }
    }
}

/// Which references of the same signal a signal reference points to (E³'s Sheet References
/// reference types; the automatic ones).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SigRefType {
    /// Outgoing references list every incoming one of the signal, incoming ones every outgoing one.
    #[default]
    AutoStar,
    /// One partner each, in page order: an outgoing reference names the next incoming one,
    /// an incoming reference the outgoing one before it.
    AutoPointToPoint,
}

impl SigRefType {
    pub const ALL: [SigRefType; 2] = [SigRefType::AutoStar, SigRefType::AutoPointToPoint];
    pub fn label(self) -> &'static str {
        match self {
            SigRefType::AutoStar => "Auto star",
            SigRefType::AutoPointToPoint => "Auto point to point",
        }
    }
    pub fn is_default(&self) -> bool {
        *self == SigRefType::AutoStar
    }
}

fn default_line_weight() -> f32 {
    1.25
}

/// Tree layout (G17): by structure folders (=/+) like the reference project, or flat like the
/// IEC new-project template (sheets listed with their =/+, devices in letter-code folders).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TreeLayout {
    #[default]
    Structure,
    Flat,
}

/// A project tree (left pane tab) whose hierarchy can be defined.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TreeKind {
    #[default]
    Sheets,
    Devices,
    Signals,
}

/// What a level of a user-defined tree groups by (E³: Tree Control Properties ▸ Sorting ▸
/// Sort by 1.–5. Key).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TreeKey {
    /// higher level assignment (=)
    Hla,
    /// location (+)
    Loc,
    /// sheet code (document: AC of AC1 … ACn)
    SheetCode,
    /// kind of document (A, B, S, T …)
    DocKind,
    Characteristic,
    /// schematic, cover or generated list
    SheetType,
    /// a sheet attribute's entry
    SheetAttr(String),
    /// the device's letter code (-K, -Q, -X …)
    LetterCode,
    /// device, terminal, cable, signal reference …
    CompKind,
    Manufacturer,
    PartNumber,
    /// the component's first class (library folder)
    Class,
    Function,
    /// project option (G39)
    ProjectOption,
    /// a device attribute's entry
    DevAttr(String),
    /// the signal name up to its first digit (L of L1, L2, L3)
    SignalPrefix,
    /// named by the user or numbered automatically
    SignalKind,
    /// the sheet the signal first appears on
    SignalSheet,
}

/// One level of a user-defined tree: its key and the order of its folders.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeLevel {
    pub key: TreeKey,
    /// folders in descending order
    #[serde(default)]
    pub desc: bool,
}

/// Which objects a tree lists (E³: Tree Control Properties ▸ General ▸ Placement).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TreePlacement {
    #[default]
    All,
    Placed,
    Unplaced,
}

/// How one project tree is built.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TreeConfig {
    /// Sort by the levels below (true) or use the given structure (`Settings::tree_layout`).
    #[serde(default)]
    pub sort_by: bool,
    /// Up to five levels, outermost first.
    #[serde(default)]
    pub levels: Vec<TreeLevel>,
    /// Devices tree: all devices, or only placed / unplaced ones.
    #[serde(default)]
    pub placement: TreePlacement,
    /// Devices tree: what the info column shows ("" nothing, or an attribute name).
    #[serde(default)]
    pub info: String,
}

/// The hierarchy of each project tree.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TreeConfigs {
    #[serde(default)]
    pub sheets: TreeConfig,
    #[serde(default)]
    pub devices: TreeConfig,
    #[serde(default)]
    pub signals: TreeConfig,
}

impl TreeConfigs {
    pub fn of(&self, k: TreeKind) -> &TreeConfig {
        match k {
            TreeKind::Sheets => &self.sheets,
            TreeKind::Devices => &self.devices,
            TreeKind::Signals => &self.signals,
        }
    }
    pub fn of_mut(&mut self, k: TreeKind) -> &mut TreeConfig {
        match k {
            TreeKind::Sheets => &mut self.sheets,
            TreeKind::Devices => &mut self.devices,
            TreeKind::Signals => &mut self.signals,
        }
    }
}

/// Bill-of-material sheet layout (G18).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BomLayout {
    /// One row per article and location: (Quantity) Designation, Location, Article, Manufacturer,
    /// Description, HLA (reference drawing).
    #[default]
    PerLocation,
    /// Template "BOM_1": =HLA +Location header, then Pos, No., Article Number, Description,
    /// Manufacturer, Device designation.
    Template,
}

/// Starting templates offered by File ▸ New (G13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectTemplate {
    /// G57: DACI control and protection panel: cover, list of documents, designation system,
    /// graphical symbols, general notes, first circuit sheets, equipment list and terminals.
    DaciPanel,
    /// Cover sheet + circuit diagram, structure tree, reference BOM layout.
    ReferenceA3,
    /// One circuit sheet "1" (=A1 +CAB), flat tree, BOM_1 layout (IEC new-project template).
    IecA3,
    /// Cover, table of contents, circuit diagram, BOM and terminal list on the utility frame.
    UtilitySet,
    /// Sample: DOL, reversing DOL and star-delta starters, each under its own =HLA, on the DACI
    /// A3 frame with its cover.
    StartersSample,
}

impl ProjectTemplate {
    pub const ALL: [ProjectTemplate; 5] = [ProjectTemplate::DaciPanel, ProjectTemplate::ReferenceA3, ProjectTemplate::IecA3, ProjectTemplate::UtilitySet, ProjectTemplate::StartersSample];
    pub fn label(self) -> &'static str {
        match self {
            ProjectTemplate::DaciPanel => "DACI panel – standard sheets, designation system, symbols, notes, lists",
            ProjectTemplate::ReferenceA3 => "Reference A3 – cover + circuit diagram",
            ProjectTemplate::IecA3 => "IEC A3 – one circuit sheet (=A1 +CAB), flat tree",
            ProjectTemplate::UtilitySet => "Utility A3 set – cover, contents, circuit, BOM, terminals",
            ProjectTemplate::StartersSample => "Sample – DOL, reversing DOL and star-delta starters (DACI A3)",
        }
    }
}

/// PowerPoint-style alignment and distribution modes for selected schematic devices.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AlignMode {
    Left,
    CenterH,
    Right,
    Top,
    MiddleV,
    Bottom,
    DistributeH,
    DistributeV,
}

impl AlignMode {
    pub const ALL: [AlignMode; 8] = [
        AlignMode::Left,
        AlignMode::CenterH,
        AlignMode::Right,
        AlignMode::Top,
        AlignMode::MiddleV,
        AlignMode::Bottom,
        AlignMode::DistributeH,
        AlignMode::DistributeV,
    ];

    /// Minimum full multi-selection needed by this command (G77/G79).
    pub fn min_selection(self) -> usize {
        match self {
            AlignMode::DistributeH | AlignMode::DistributeV => 3,
            _ => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AlignMode::Left => "Align Left",
            AlignMode::CenterH => "Align Center",
            AlignMode::Right => "Align Right",
            AlignMode::Top => "Align Top",
            AlignMode::MiddleV => "Align Middle",
            AlignMode::Bottom => "Align Bottom",
            AlignMode::DistributeH => "Distribute Horizontally",
            AlignMode::DistributeV => "Distribute Vertically",
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_snap_mm() -> f32 {
    1.5
}

fn default_wire_type() -> String {
    "H07V-K".into()
}

fn default_tp_prefix() -> String {
    "TP".into()
}

fn default_one() -> u32 {
    1
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            grid_mm: 4.0,
            snap_mm: default_snap_mm(),
            numbering: WireNumbering::Number,
            number_start: 1,
            terminals_interrupt: true,
            wire_label: WireLabel::Number,
            signal_from_wire: false,
            sep_hla: "=".into(),
            sep_loc: "+".into(),
            sep_dev: "-".into(),
            sep_pin: ":".into(),
            reconnect_after_delete: true,
            insert_into_wire: true,
            rev_hidden: BTreeSet::new(),
            rev_clouds: true,
            rev_keep_clouds: false,
            allow_net_loops: false,
            shorten_designation: true,
            use_sheet_area: true,
            rename_with_sheet_area: true,
            wire_free_angle: false,
            wire_continuous: false,
            use_default_wire: false,
            default_wire_type: default_wire_type(),
            language: String::new(),
            terminal_plan_strips: vec![],
            terminal_plan_prefix: default_tp_prefix(),
            terminal_plan_start: 1,
            serial_reports: vec![],
            terminal_plan_jumpers: true,
            tree_layout: TreeLayout::Structure,
            trees: TreeConfigs::default(),
            bom_layout: BomLayout::PerLocation,
            reports_per_hla: true,
            line_weight: default_line_weight(),
            text_width: 1.0,
            doc_paging: false,
            report_prefixes: BTreeMap::new(),
            xref_column_only: false,
            verify_level: VerifyLevel::default(),
            sig_ref_type: SigRefType::default(),
            sig_ref_format: String::new(),
            sig_ref_prefix: String::new(),
            sig_ref_suffix: String::new(),
            sig_ref_shorten: true,
            csv_comma: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocType {
    Cover,
    Schematic,
    /// A generated list (parts list, terminal plan...) drawn from the project data.
    Report,
}

/// Lists that can be inserted into the project as sheets (they update by themselves).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ReportKind {
    Contents,
    Bom,
    Devices,
    Terminals,
    Connections,
    /// Modification list (revision management)
    Changes,
    /// G41: cables with their cores and where each core lands
    Cables,
    /// G42: panel wire list with duct route and cut length
    WireList,
    /// Pin Table (E3 View ▸ Pin Table): every placed pin with its signal and where it goes
    Pins,
}

impl ReportKind {
    pub const ALL: [ReportKind; 9] = [ReportKind::Contents, ReportKind::Bom, ReportKind::Devices, ReportKind::Terminals, ReportKind::Connections, ReportKind::Changes, ReportKind::Cables, ReportKind::WireList, ReportKind::Pins];
    pub fn title(self) -> &'static str {
        match self {
            ReportKind::Contents => "Table Of Contents",
            ReportKind::Bom => "Bill Of Material",
            ReportKind::Devices => "Device List",
            ReportKind::Terminals => "Terminal List",
            ReportKind::Connections => "Connection List",
            ReportKind::Changes => "Modification List",
            ReportKind::Cables => "Cable List",
            ReportKind::WireList => "Panel Wire List",
            ReportKind::Pins => "Pin List",
        }
    }
    /// Sheet-name prefix used for generated pages.
    pub fn prefix(self) -> &'static str {
        match self {
            ReportKind::Contents => "TOC",
            ReportKind::Bom => "BOM",
            ReportKind::Devices => "DL",
            ReportKind::Terminals => "TP",
            ReportKind::Connections => "CL",
            ReportKind::Changes => "ML",
            ReportKind::Cables => "CBL",
            ReportKind::WireList => "WL",
            ReportKind::Pins => "PL",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    pub id: Id,
    pub name: String,
    pub title: String,
    pub doc_type: DocType,
    pub hla: String,
    pub loc: String,
    pub issue: String,
    pub date: String,
    pub drawn_by: String,
    /// Optional per-sheet paper format override (G14; None inherits `project.frame.paper`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<Paper>,
    /// Optional per-sheet named plot frame override (None uses `project.frame`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_name: Option<String>,
    /// Optional sheet characteristic, e.g. Circuit diagram / Overview / Panel (P6/P7; G14).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub characteristic: String,
    /// For a report sheet: which list, and which page of it (0-based).
    #[serde(default)]
    pub report: Option<ReportKind>,
    #[serde(default)]
    pub report_page: u32,
    /// G58: kind of document, e.g. A cover and list of documents, B explanations, S circuit
    /// diagram, V terminal diagram (empty: a generated list's own, else none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc_kind: String,
    /// G58: document number; sheets of one kind with the same number make one document
    /// (empty: the sheet name without its running number, so RA1…RA5 are one document).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub document: String,
}

impl ReportKind {
    /// G58: the kind of document a generated list is, unless its sheet says otherwise.
    pub fn doc_kind(self) -> &'static str {
        match self {
            ReportKind::Contents | ReportKind::Changes => "A",
            ReportKind::Bom | ReportKind::Devices => "T",
            ReportKind::Terminals => "V",
            ReportKind::Connections | ReportKind::Cables | ReportKind::WireList | ReportKind::Pins => "X",
        }
    }
}

impl Sheet {
    /// G58: the sheet's kind of document (its own, else its list's).
    pub fn kind_of_document(&self) -> String {
        if !self.doc_kind.trim().is_empty() {
            return self.doc_kind.trim().to_string();
        }
        self.report.map(|k| k.doc_kind().to_string()).unwrap_or_default()
    }
    /// G58: the sheet's document number (its own, else the sheet name without the running
    /// number at its end: RA3 and TP.2 give RA and TP).
    pub fn document_no(&self) -> String {
        if !self.document.trim().is_empty() {
            return self.document.trim().to_string();
        }
        self.name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches(['.', '-', '_', ' ']).to_string()
    }
    /// U23: the sheet code the sheet is numbered in (AC for AC1 … ACn): its document number
    /// when it carries one of its own or its name ends in a running number. None for serial
    /// sheets (1, 2 …) and named sheets without a number (Contents).
    pub fn group_code(&self) -> Option<String> {
        let c = self.document_no();
        if c.is_empty() || (self.document.trim().is_empty() && !self.name.ends_with(|c: char| c.is_ascii_digit())) {
            None
        } else {
            Some(c)
        }
    }
}

/// One attribute of a sheet: its name, entry and whether it is printed on the drawing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SheetAttr {
    pub name: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub show: bool,
}

/// The attributes E³ offers on every sheet (Sheet Properties ▸ Sheet Info).
pub const SHEET_ATTR_NAMES: [&str; 22] = [
    "Time of modification", "Document type", "Order number", "Drawing number", "Subject", "Issue (1-3)", "Change (1-3)",
    "Date of modification (1-3)", "Modified by (1-3)", "Origin", "Replaces", "Replaced by", "Number of sheets in project",
    "Name 1", "PanelName", "Remark", "Customer", "Plant", "Revision", "Approved", "Checked", "Status",
];

/// A field: a framed area of a sheet with its own assignment (=) and location (+).
/// Devices placed inside it take that assignment and location.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub id: Id,
    pub sheet: Id,
    pub lo: [f32; 2],
    pub hi: [f32; 2],
    pub hla: String,
    pub loc: String,
    #[serde(default)]
    pub text: String,
    /// U9: outline colour (RGB); `None` draws the standard field green.
    #[serde(default)]
    pub color: Option<[u8; 3]>,
    /// U9: outline line style.
    #[serde(default)]
    pub style: LineStyle,
    /// U9: outline line width in mm; 0 means the standard 0.25 mm.
    #[serde(default)]
    pub width: f32,
    /// The field's texts that were deleted (bits of `FieldPart::bit`): not drawn until Field
    /// Properties shows them again.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub hide_texts: u8,
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

/// The texts of a field, each a free text of its own, stacked as E³ writes them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FieldPart {
    /// +LOC
    Loc,
    /// =HLA
    Hla,
    /// the field's text (its name)
    #[default]
    Name,
}

impl FieldPart {
    pub const ALL: [FieldPart; 3] = [FieldPart::Loc, FieldPart::Hla, FieldPart::Name];
    pub fn bit(self) -> u8 {
        match self {
            FieldPart::Loc => 4,
            FieldPart::Hla => 2,
            FieldPart::Name => 1,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            FieldPart::Loc => "Location (+)",
            FieldPart::Hla => "Higher level assignment (=)",
            FieldPart::Name => "Field name",
        }
    }
}

/// Line style of an outline (fields, U9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineStyle {
    #[default]
    DashDot,
    Dashed,
    Dotted,
    Solid,
}

impl LineStyle {
    pub const ALL: [LineStyle; 4] = [LineStyle::DashDot, LineStyle::Dashed, LineStyle::Dotted, LineStyle::Solid];
    pub fn label(self) -> &'static str {
        match self {
            LineStyle::DashDot => "Dash-dot",
            LineStyle::Dashed => "Dashed",
            LineStyle::Dotted => "Dotted",
            LineStyle::Solid => "Solid",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paper {
    A4,
    A3,
    A2,
    A1,
    A0,
}

impl Paper {
    pub const ALL: [Paper; 5] = [Paper::A4, Paper::A3, Paper::A2, Paper::A1, Paper::A0];
    /// Landscape size in mm.
    pub fn size(self) -> [f32; 2] {
        match self {
            Paper::A4 => [297.0, 210.0],
            Paper::A3 => [420.0, 297.0],
            Paper::A2 => [594.0, 420.0],
            Paper::A1 => [841.0, 594.0],
            Paper::A0 => [1189.0, 841.0],
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Paper::A4 => "DINA4",
            Paper::A3 => "DINA3",
            Paper::A2 => "DINA2",
            Paper::A1 => "DINA1",
            Paper::A0 => "DINA0",
        }
    }
}

/// One box of the title block. Position is relative to the title block's top-left corner (mm).
/// `value` may hold placeholders such as {project}, {title}, {sheet}, {page}, {pages}, {hla},
/// {loc}, {date}, {issue}, {drawn_by}, {doctype}, {order} and {attr:Name} (a project attribute).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameCell {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub label: String,
    pub value: String,
    pub size: f32,
    #[serde(default)]
    pub center: bool,
    /// U14: background of the box (None = none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<[u8; 3]>,
    /// U14: colour of the texts (None = black).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ink: Option<[u8; 3]>,
}

/// U14: the layout family of the plot frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameTemplate {
    /// IEC frame: 8 × 6 zones on A3, title block of the reference A3 drawing.
    #[default]
    Classic,
    /// Utility drawing set: zones 1–16 × A–M on A1 and 1–10 × A–F on A3 (no I), a full-width
    /// title block and a cover sheet with a dark left panel and project / customer / site cards.
    Utility,
}

impl FrameTemplate {
    pub const ALL: [FrameTemplate; 2] = [FrameTemplate::Classic, FrameTemplate::Utility];
    pub fn label(self) -> &'static str {
        match self {
            FrameTemplate::Classic => "Classic (IEC, 8 × 6 zones on A3)",
            FrameTemplate::Utility => "Utility (A1 16 × A–M, A3 10 × A–F)",
        }
    }
}

/// Which sheet types a custom frame element appears on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameScope {
    /// Drawn on both Schematic/Report sheets and Cover sheets.
    #[default]
    All,
    /// Drawn only on Schematic and Report sheets.
    SchematicOnly,
    /// Drawn only on Cover sheets.
    CoverOnly,
}

impl FrameScope {
    pub const ALL: [FrameScope; 3] = [FrameScope::All, FrameScope::SchematicOnly, FrameScope::CoverOnly];
    pub fn label(self) -> &'static str {
        match self {
            FrameScope::All => "All sheets",
            FrameScope::SchematicOnly => "Schematic & Report sheets",
            FrameScope::CoverOnly => "Cover sheets only",
        }
    }
    pub fn matches(self, doc_type: DocType) -> bool {
        match self {
            FrameScope::All => true,
            FrameScope::SchematicOnly => doc_type != DocType::Cover,
            FrameScope::CoverOnly => doc_type == DocType::Cover,
        }
    }
}

/// Custom vector graphic primitive drawn on a plot frame (in absolute sheet millimetres).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FrameGraphic {
    Line {
        a: [f32; 2],
        b: [f32; 2],
        #[serde(default = "default_frame_lw")]
        width: f32,
        #[serde(default = "default_solid_style")]
        style: LineStyle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<[u8; 3]>,
        #[serde(default)]
        scope: FrameScope,
    },
    Rect {
        a: [f32; 2],
        b: [f32; 2],
        #[serde(default = "default_frame_lw")]
        width: f32,
        #[serde(default = "default_solid_style")]
        style: LineStyle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<[u8; 3]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill: Option<[u8; 3]>,
        #[serde(default)]
        scope: FrameScope,
    },
    Circle {
        c: [f32; 2],
        r: f32,
        #[serde(default = "default_frame_lw")]
        width: f32,
        #[serde(default = "default_solid_style")]
        style: LineStyle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<[u8; 3]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill: Option<[u8; 3]>,
        #[serde(default)]
        scope: FrameScope,
    },
    Poly {
        pts: Vec<[f32; 2]>,
        #[serde(default)]
        closed: bool,
        #[serde(default = "default_frame_lw")]
        width: f32,
        #[serde(default = "default_solid_style")]
        style: LineStyle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<[u8; 3]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill: Option<[u8; 3]>,
        #[serde(default)]
        scope: FrameScope,
    },
}

fn default_frame_lw() -> f32 {
    0.25
}

fn default_solid_style() -> LineStyle {
    LineStyle::Solid
}

impl FrameGraphic {
    pub fn scope(&self) -> FrameScope {
        match self {
            FrameGraphic::Line { scope, .. }
            | FrameGraphic::Rect { scope, .. }
            | FrameGraphic::Circle { scope, .. }
            | FrameGraphic::Poly { scope, .. } => *scope,
        }
    }
    pub fn set_scope(&mut self, new_scope: FrameScope) {
        match self {
            FrameGraphic::Line { scope, .. }
            | FrameGraphic::Rect { scope, .. }
            | FrameGraphic::Circle { scope, .. }
            | FrameGraphic::Poly { scope, .. } => *scope = new_scope,
        }
    }
    pub fn translate(&mut self, dx: f32, dy: f32) {
        match self {
            FrameGraphic::Line { a, b, .. } | FrameGraphic::Rect { a, b, .. } => {
                a[0] += dx;
                a[1] += dy;
                b[0] += dx;
                b[1] += dy;
            }
            FrameGraphic::Circle { c, .. } => {
                c[0] += dx;
                c[1] += dy;
            }
            FrameGraphic::Poly { pts, .. } => {
                for p in pts {
                    p[0] += dx;
                    p[1] += dy;
                }
            }
        }
    }
    pub fn scale(&mut self, kx: f32, ky: f32) {
        let ku = (kx + ky) * 0.5;
        match self {
            FrameGraphic::Line { a, b, width, .. } | FrameGraphic::Rect { a, b, width, .. } => {
                a[0] *= kx;
                a[1] *= ky;
                b[0] *= kx;
                b[1] *= ky;
                *width *= ku;
            }
            FrameGraphic::Circle { c, r, width, .. } => {
                c[0] *= kx;
                c[1] *= ky;
                *r *= ku;
                *width *= ku;
            }
            FrameGraphic::Poly { pts, width, .. } => {
                for p in pts {
                    p[0] *= kx;
                    p[1] *= ky;
                }
                *width *= ku;
            }
        }
    }
    pub fn bounds(&self) -> ([f32; 2], [f32; 2]) {
        match self {
            FrameGraphic::Line { a, b, .. } | FrameGraphic::Rect { a, b, .. } => {
                ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])])
            }
            FrameGraphic::Circle { c, r, .. } => ([c[0] - r, c[1] - r], [c[0] + r, c[1] + r]),
            FrameGraphic::Poly { pts, .. } => {
                let mut lo = [f32::INFINITY, f32::INFINITY];
                let mut hi = [f32::NEG_INFINITY, f32::NEG_INFINITY];
                for p in pts {
                    lo[0] = lo[0].min(p[0]);
                    lo[1] = lo[1].min(p[1]);
                    hi[0] = hi[0].max(p[0]);
                    hi[1] = hi[1].max(p[1]);
                }
                if lo[0].is_finite() { (lo, hi) } else { ([0.0, 0.0], [0.0, 0.0]) }
            }
        }
    }
}

/// Free text or placed `{...}` sheet/project attribute on a plot frame (in absolute sheet millimetres).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameText {
    pub x: f32,
    pub y: f32,
    /// Literal text or placeholder expression such as `{sheet}`, `{title}`, `{page}/{pages}`, `{attr:Company}`.
    pub text: String,
    pub size: f32,
    #[serde(default)]
    pub align: Align,
    #[serde(default, skip_serializing_if = "is_false")]
    pub vertical: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(default)]
    pub scope: FrameScope,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    /// Width of the letters, 1 = the font's own (E³ draws frame texts narrower).
    #[serde(default = "one_f32", skip_serializing_if = "is_one_f32")]
    pub width: f32,
}

pub(crate) fn one_f32() -> f32 {
    1.0
}

pub(crate) fn is_one_f32(v: &f32) -> bool {
    (*v - 1.0).abs() < 1e-6
}

/// Embedded raster image (PNG/JPEG logo, stamp, diagram) placed directly on a plot frame (in sheet millimetres).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameImage {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub name: String,
    pub image: EmbeddedImage,
    #[serde(default)]
    pub scope: FrameScope,
}

/// Imported DXF vector group placed on a plot frame. Stored with local geometry in `[0..orig_w, 0..orig_h]`
/// scaled into `[x..x+w, y..y+h]` so the entire imported CAD block/frame can be selected, dragged, and
/// resized cleanly as one unit or exploded into individual `FrameGraphic`/`FrameText` items.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DxfGroup {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub scope: FrameScope,
    #[serde(default)]
    pub graphics: Vec<FrameGraphic>,
    #[serde(default)]
    pub texts: Vec<FrameText>,
}

impl DxfGroup {
    pub fn natural_size(&self) -> [f32; 2] {
        let mut hi = [0.1f32, 0.1f32];
        for g in &self.graphics {
            let (_, b) = g.bounds();
            hi[0] = hi[0].max(b[0]);
            hi[1] = hi[1].max(b[1]);
        }
        for t in &self.texts {
            hi[0] = hi[0].max(t.x + t.size);
            hi[1] = hi[1].max(t.y + t.size);
        }
        hi
    }
}

/// The plot frame (sheet format): paper size, reference grid, a note strip on the left, the
/// title block of ordinary sheets and the layout of the cover sheet, plus custom graphics,
/// placed attributes/texts, embedded images, and imported DXF vector groups.
///
/// The default follows the reference A3 drawing: the frame runs on the reference grid
/// (columns 1..8, rows A..F in the 4.8 mm margin), a 16.2 mm strip on the left carries the
/// legal note written upwards, and a 16 mm title block runs along the whole bottom edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameDef {
    /// Human-readable frame name when stored in the library or project frames list.
    #[serde(default = "FrameDef::default_name")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub paper: Paper,
    pub columns: u32,
    pub rows: u32,
    pub title_h: f32,
    pub cells: Vec<FrameCell>,
    /// Width of the note strip on the left (0 = none).
    #[serde(default = "FrameDef::default_strip")]
    pub strip_w: f32,
    /// Boxes of the cover sheet, in sheet millimetres (absolute positions).
    #[serde(default = "FrameDef::default_cover_cells")]
    pub cover_cells: Vec<FrameCell>,
    /// Custom vector primitives drawn on the frame (sheet millimetres).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphics: Vec<FrameGraphic>,
    /// Free texts and standalone placed `{...}` attributes on the frame (sheet millimetres).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<FrameText>,
    /// Embedded raster images (logos, stamps) placed on the frame (sheet millimetres).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<FrameImage>,
    /// Imported DXF vector groups placed on the frame (sheet millimetres).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dxf_groups: Vec<DxfGroup>,
    /// Layout generation; older saved frames are brought up to the current layout.
    #[serde(default)]
    pub version: u32,
    /// U14: Classic or Utility layout.
    #[serde(default)]
    pub template: FrameTemplate,
    /// Company frame drawn by its own graphics (imported DXF): the drawing area
    /// `[x0, y0, x1, y1]`. Set, the built-in border, zone marks and note strip are left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<[f32; 4]>,
    /// Zone column / row boundaries of a company frame (mm, left to right / top to bottom);
    /// empty = the drawing area divided evenly.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zone_x: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zone_y: Vec<f32>,
}

pub const FRAME_VERSION: u32 = 2;

impl Default for FrameDef {
    fn default() -> Self {
        FrameDef {
            name: FrameDef::default_name(),
            description: "IEC 8 × 6 zone plot frame (DINA3)".into(),
            paper: Paper::A3,
            columns: 8,
            rows: 6,
            title_h: 16.0,
            cells: FrameDef::default_cells(),
            strip_w: FrameDef::default_strip(),
            cover_cells: FrameDef::default_cover_cells(),
            graphics: Vec::new(),
            texts: Vec::new(),
            images: Vec::new(),
            dxf_groups: Vec::new(),
            version: FRAME_VERSION,
            template: FrameTemplate::Classic,
            border: None,
            zone_x: vec![],
            zone_y: vec![],
        }
    }
}

fn cell(x: f32, y: f32, w: f32, h: f32, label: &str, value: &str, size: f32, center: bool) -> FrameCell {
    FrameCell { x, y, w, h, label: label.into(), value: value.into(), size, center, fill: None, ink: None }
}

/// A coloured cell (U14 cover sheet).
#[allow(clippy::too_many_arguments)]
fn ccell(x: f32, y: f32, w: f32, h: f32, label: &str, value: &str, size: f32, center: bool, fill: Option<[u8; 3]>, ink: Option<[u8; 3]>) -> FrameCell {
    FrameCell { fill, ink, ..cell(x, y, w, h, label, value, size, center) }
}

impl FrameDef {
    pub fn default_name() -> String {
        "Classic".into()
    }

    pub fn default_strip() -> f32 {
        16.2
    }

    /// Title block of ordinary sheets, relative to its top-left corner (the frame's left edge).
    pub fn default_cells() -> Vec<FrameCell> {
        let c = cell;
        let mut v = vec![];
        // revision table: Index | Description | Date | Name; three release rows (newest lowest), labels below
        let xs = [0.0, 16.2, 47.0, 59.6, 72.2];
        let labels = ["Index", "Description", "Date", "Name"];
        let fields = ["index", "text", "date", "user"];
        for i in 0..4 {
            let w = xs[i + 1] - xs[i];
            for row in 0..3 {
                v.push(c(xs[i], 4.0 * row as f32, w, 4.0, "", &format!("{{rev{}.{}}}", 3 - row, fields[i]), 1.5, false));
            }
            v.push(c(xs[i], 12.0, w, 4.0, "", labels[i], 1.3, false));
        }
        // subject with origin / replaced-for underneath
        v.push(c(72.2, 0.0, 96.1, 12.0, "Subject:", "{attr:Sheet subject}", 2.0, false));
        v.push(c(72.2, 12.0, 56.0, 4.0, "", "Origin", 1.3, false));
        v.push(c(128.2, 12.0, 40.1, 4.0, "", "Repl. f.", 1.3, false));
        // company box (a neutral name instead of a logo) with replaced-by underneath
        v.push(c(168.3, 0.0, 43.5, 12.0, "", "{attr:Company}", 3.0, true));
        v.push(c(168.3, 12.0, 43.5, 4.0, "", "Repl. by", 1.3, false));
        // sheet title
        v.push(c(211.8, 0.0, 80.3, 16.0, "Title:", "{doctype}\n{subtitle}", 2.2, true));
        // order and drawing number
        v.push(c(292.1, 0.0, 71.2, 6.0, "Order Nr:", "{order}", 2.0, false));
        v.push(c(292.1, 6.0, 101.7, 10.0, "Drawing Nr:", "{attr:Drawing number}", 3.4, true));
        // structure of the sheet
        v.push(c(363.3, 0.0, 47.1, 3.0, "", "={hla}", 1.5, false));
        v.push(c(363.3, 3.0, 47.1, 3.0, "", "+{loc}", 1.5, false));
        // sheet number and sheet count
        v.push(c(393.8, 6.0, 16.6, 5.0, "Sheet", "{page}", 1.8, true));
        v.push(c(393.8, 11.0, 16.6, 5.0, "", "{pages} Sh.", 1.6, true));
        v
    }

    /// Cover sheet layout (sheet millimetres): project data on the right, revision table and
    /// company/client boxes along the bottom. Logo boxes hold names, never brand artwork.
    pub fn default_cover_cells() -> Vec<FrameCell> {
        let c = cell;
        let mut v = vec![];
        let (x0, x1) = (296.8, 415.2);
        v.push(c(x0, 4.8, x1 - x0, 32.5, "PROJECT REF:", "{attr:Project ref}", 3.6, false));
        v.push(c(386.8, 10.0, 22.8, 21.1, "", "QR\nCODE", 2.4, true));
        v.push(c(x0, 37.3, x1 - x0, 57.9, "PROJECT NAME:", "{project}", 4.0, false));
        v.push(c(x0, 95.2, x1 - x0, 40.1, "CONSULTANT :", "{attr:Consultant}", 3.6, false));
        v.push(c(x0, 135.3, x1 - x0, 39.7, "CLIENT :", "{attr:Client}", 3.6, false));
        v.push(c(x0, 175.0, x1 - x0, 78.0, "SUBJECT :", "{attr:Subject}", 3.6, false));
        v.push(c(x0, 253.0, 67.2, 11.4, "", "{doctype}", 4.0, false));
        v.push(c(364.0, 253.0, x1 - 364.0, 11.4, "", "", 2.0, false));
        v.push(c(x0, 264.4, 81.3, 8.6, "", "DRAWING NUMBER", 2.0, true));
        v.push(c(378.1, 264.4, 17.9, 8.6, "", "SHEET", 2.0, true));
        v.push(c(396.0, 264.4, x1 - 396.0, 8.6, "", "SH", 2.0, true));
        v.push(c(x0, 273.0, 81.3, 8.6, "Order Nr:", "{order}", 2.4, false));
        v.push(c(x0, 281.6, 81.3, 10.6, "Drawing Nr:", "{attr:Drawing number}", 3.2, true));
        v.push(c(378.1, 273.0, 17.9, 19.2, "", "{page}", 4.0, true));
        v.push(c(396.0, 273.0, x1 - 396.0, 19.2, "", "{pages}", 4.0, true));
        // middle block: scale and projection, company box, client box, company address
        v.push(c(208.1, 163.8, 42.7, 11.2, "", "SCALE:   {attr:Scale}", 3.2, true));
        v.push(c(250.8, 163.8, 46.0, 11.2, "", "{symbol:projection}", 2.0, true));
        v.push(c(208.1, 175.0, 88.7, 36.2, "", "{attr:Company}", 6.0, true));
        v.push(c(208.1, 211.2, 88.7, 41.8, "", "{attr:Client short}", 6.0, true));
        v.push(c(208.1, 253.0, 88.7, 39.2, "", "{attr:Company address}", 2.8, true));
        // revision table: 12 release rows (newest lowest) above the column labels
        let xs = [20.5, 33.4, 61.1, 118.5, 148.4, 178.5, 208.1];
        let labels = ["INDEX", "DATE", "DESCRIPTION", "DRAWN BY", "CHECKED BY", "APPROVED BY"];
        let fields = ["index", "date", "text", "user", "checked", "approved"];
        let rh = (273.0 - 163.8) / 12.0;
        for i in 0..6 {
            let w = xs[i + 1] - xs[i];
            for row in 0..12 {
                v.push(c(xs[i], 163.8 + rh * row as f32, w, rh, "", &format!("{{rev{}.{}}}", 12 - row, fields[i]), 2.8, false));
            }
            v.push(c(xs[i], 273.0, w, 19.2, "", labels[i], 2.8, true));
        }
        v
    }

    /// U14: the Utility frame (A3 base; `Project::sheet_frame` scales it to A1).
    pub fn utility() -> Self {
        FrameDef {
            name: "Utility".into(),
            description: "Utility drawing set (A1 16 × A–M, A3 10 × A–F, cover cards)".into(),
            paper: Paper::A1,
            columns: 16,
            rows: 12,
            title_h: 24.0,
            cells: FrameDef::utility_cells(),
            strip_w: 10.0,
            cover_cells: FrameDef::utility_cover_cells(),
            graphics: Vec::new(),
            texts: Vec::new(),
            images: Vec::new(),
            dxf_groups: Vec::new(),
            version: FRAME_VERSION,
            template: FrameTemplate::Utility,
            border: None,
            zone_x: vec![],
            zone_y: vec![],
        }
    }

    /// Zones of the Utility frame for a paper size: A1 1–16 × A–M, A3 1–10 × A–F.
    pub fn utility_grid(paper: Paper) -> (u32, u32) {
        match paper {
            Paper::A4 => (6, 4),
            Paper::A3 => (10, 6),
            Paper::A2 => (12, 8),
            Paper::A1 => (16, 12),
            Paper::A0 => (20, 16),
        }
    }

    /// Full-width title block of the Utility frame, laid out for A3 (410.4 mm wide, 24 mm high).
    pub fn utility_cells() -> Vec<FrameCell> {
        let c = cell;
        let mut v = vec![];
        // 1. revision table: header on top, newest release in the first row
        let xs = [0.0, 12.0, 32.0, 88.0, 110.0];
        let labels = ["Index", "Date", "Description", "Name"];
        let fields = ["index", "date", "text", "user"];
        for i in 0..4 {
            let w = xs[i + 1] - xs[i];
            v.push(c(xs[i], 0.0, w, 4.8, "", labels[i], 1.5, true));
            for row in 0..3 {
                v.push(c(xs[i], 4.8 + 6.4 * row as f32, w, 6.4, "", &format!("{{rev{}.{}}}", row + 1, fields[i]), 1.6, false));
            }
        }
        // 2. date / edited / approved and original / replacement of / replaced by
        for (k, (l, val)) in [("Date", "{date}"), ("Ed.", "{drawn_by}"), ("Appr.", "{attr:Approved by}")].iter().enumerate() {
            v.push(c(110.0, 8.0 * k as f32, 30.0, 8.0, l, val, 1.6, false));
        }
        for (k, (l, val)) in [("Original", "{attr:Original}"), ("Repl. of", "{attr:Replacement of}"), ("Repl. by", "{attr:Replaced by}")].iter().enumerate() {
            v.push(c(140.0, 8.0 * k as f32, 30.0, 8.0, l, val, 1.6, false));
        }
        // 3. project (name + site), 4. logo, 5. drawing title in two lines
        v.push(c(170.0, 0.0, 65.0, 24.0, "Project:", "{project}\n{attr:Site}", 2.2, true));
        v.push(c(235.0, 0.0, 40.0, 24.0, "", "{logo:Company}", 3.0, true));
        v.push(c(275.0, 0.0, 70.0, 24.0, "Title:", "{title1}\n{title2}", 2.6, true));
        // 6. job and drawing number
        v.push(c(345.0, 0.0, 35.0, 10.0, "Job No.", "{order}", 2.2, true));
        v.push(c(345.0, 10.0, 35.0, 14.0, "Drawing No.", "{attr:Drawing number}", 2.4, true));
        // 7. function, location, scale, page code, page x / y
        for (k, (l, val)) in [("FUNC", "={hla}"), ("LOCN", "+{loc}"), ("SCALE", "{attr:Scale}"), ("Page code", "{sheet}"), ("Page", "{page} / {pages}")].iter().enumerate() {
            v.push(c(380.0, 4.8 * k as f32, 30.4, 4.8, l, val, 1.4, false));
        }
        v
    }

    /// Cover sheet of the Utility frame (A3, sheet millimetres).
    pub fn utility_cover_cells() -> Vec<FrameCell> {
        let dark = Some([28, 42, 66]);
        let white = Some([255, 255, 255]);
        let accent = Some([242, 176, 46]);
        let soft = Some([236, 240, 246]);
        let c = ccell;
        let mut v = vec![];
        // left panel
        let (lx, lw) = (4.8, 145.0);
        v.push(c(lx, 4.8, lw, 287.4, "", "", 2.0, false, dark, white));
        v.push(c(lx + 10.0, 12.0, lw - 20.0, 30.0, "", "{logo:Company?}", 5.0, true, dark, white));
        v.push(c(lx + 5.0, 46.0, lw - 10.0, 10.0, "", "{attr:Company}", 5.0, true, dark, white));
        v.push(c(lx + 5.0, 56.0, lw - 10.0, 7.0, "", "{attr:Company tagline}", 2.4, true, dark, white));
        v.push(c(lx + 5.0, 78.0, lw - 10.0, 8.0, "", "{attr:Drawing set type}", 3.0, true, dark, accent));
        v.push(c(lx + 5.0, 88.0, lw - 10.0, 36.0, "", "{project}", 7.0, true, dark, white));
        v.push(c(lx + 5.0, 124.0, lw - 10.0, 22.0, "", "{attr:Subject}", 3.4, true, dark, white));
        v.push(c(lx + 20.0, 156.0, lw - 40.0, 16.0, "DRAWING No.", "{attr:Drawing number}", 3.6, true, Some([45, 64, 98]), white));
        v.push(c(lx + 5.0, 246.0, lw - 10.0, 40.0, "", "{attr:Company address}\nTel: {attr:Company tel}\n{attr:Company email}\n{attr:Company website}", 2.4, true, dark, white));
        // right panel, top strip
        let rx = 154.0;
        v.push(c(rx, 4.8, 75.0, 18.0, "JOB No.", "{order}  {attr:Job short}", 3.2, false, soft, None));
        v.push(c(rx + 75.0, 4.8, 45.0, 18.0, "REVISION", "{revision}", 4.0, true, accent, None));
        v.push(c(rx + 120.0, 4.8, 55.0, 18.0, "SUITABILITY", "{attr:Suitability}", 3.0, false, soft, None));
        v.push(c(rx + 175.0, 4.8, 415.2 - rx - 175.0, 18.0, "SHEET", "{page} / {pages}  {sheet}", 3.0, false, soft, None));
        // cards
        let cw = (415.2 - rx - 8.0) / 3.0;
        v.push(c(rx, 27.0, cw, 82.0, "PROJECT", "{project}\n{attr:Description}\nSystem voltage: {attr:System voltage}", 2.6, false, None, None));
        v.push(c(rx + cw + 4.0, 27.0, cw, 82.0, "ICP / CUSTOMER", "{attr:Client}\nClient ref.: {attr:Client ref}\nContact: {attr:Client contact}\n{attr:Client address}", 2.4, false, None, None));
        v.push(c(rx + cw + 9.0, 84.0, cw - 10.0, 22.0, "", "{logo:Client?}", 2.4, true, None, None));
        v.push(c(rx + 2.0 * (cw + 4.0), 27.0, cw, 82.0, "SITE & NETWORK", "{attr:Site}\n{attr:Site address}\nGrid ref.: {attr:Grid ref}\nDNO: {attr:DNO}\nIDNO: {attr:IDNO}\nDNO/IDNO ref.: {attr:DNO ref}", 2.4, false, None, None));
        // revision history: header, then 8 releases, newest first
        let xs = [rx, rx + 16.0, rx + 40.0, rx + 200.0, rx + 230.5, 415.2];
        let labels = ["REV", "DATE", "DESCRIPTION", "DRN.", "APP."];
        let fields = ["index", "date", "text", "user", "approved"];
        v.push(c(rx, 113.0, 415.2 - rx, 6.0, "", "REVISION HISTORY", 2.6, false, dark, white));
        for i in 0..5 {
            let w = xs[i + 1] - xs[i];
            v.push(c(xs[i], 119.0, w, 6.0, "", labels[i], 2.2, true, soft, None));
            for row in 0..8 {
                v.push(c(xs[i], 125.0 + 7.0 * row as f32, w, 7.0, "", &format!("{{rev{}.{}}}", row + 1, fields[i]), 2.2, false, None, None));
            }
        }
        // document control and general notes
        v.push(c(rx, 185.0, 100.0, 80.0, "DOCUMENT CONTROL", "Drawn: {drawn_by}\nChecked: {attr:Checked by}\nApproved: {attr:Approved by}\nCreated: {attr:Created}\nLast edited: {date}\nReplacement of: {attr:Replacement of}\nReplaced by: {attr:Replaced by}", 2.4, false, None, None));
        v.push(c(rx + 104.0, 185.0, 415.2 - rx - 104.0, 80.0, "GENERAL NOTES", "{notes}", 2.4, false, None, None));
        // footer and status strip
        v.push(c(rx, 268.0, 415.2 - rx, 9.0, "", "{attr:Confidentiality}", 1.8, true, None, None));
        v.push(c(rx, 279.0, 415.2 - rx, 13.2, "", "{attr:Status}", 4.0, true, dark, white));
        v
    }

    /// Row letter of zone `i` in this frame (the Utility frame skips I and O, U14).
    pub fn row_label(&self, i: usize) -> String {
        if self.template == FrameTemplate::Utility {
            let letters: Vec<char> = ('A'..='Z').filter(|c| *c != 'I' && *c != 'O').collect();
            return letters[i % letters.len()].to_string();
        }
        Self::row_name(i)
    }

    pub fn size(&self) -> [f32; 2] {
        self.paper.size()
    }
    /// The frame (it runs on the reference grid; grid labels sit in the margin outside).
    pub fn frame_lo(&self) -> [f32; 2] {
        match self.border {
            Some(b) => [b[0], b[1]],
            None => [4.8, 4.8],
        }
    }
    pub fn frame_hi(&self) -> [f32; 2] {
        if let Some(b) = self.border {
            return [b[2], b[3]];
        }
        let s = self.size();
        [s[0] - 4.8, s[1] - 4.8]
    }
    /// Top-left of the drawing area (right of the note strip).
    pub fn area_lo(&self) -> [f32; 2] {
        [self.frame_lo()[0] + self.strip_w.clamp(0.0, 60.0), self.frame_lo()[1]]
    }
    pub fn title_y(&self) -> f32 {
        self.frame_hi()[1] - self.title_h.clamp(0.0, 120.0)
    }
    /// Width the title block cells need.
    pub fn title_w(&self) -> f32 {
        self.cells.iter().map(|c| c.x + c.w).fold(0.0, f32::max)
    }
    /// Title block origin (top-left) and horizontal scale so it fits the frame (right-aligned).
    pub fn title_origin(&self) -> ([f32; 2], f32) {
        let avail = self.frame_hi()[0] - self.frame_lo()[0];
        let w = self.title_w().max(1.0);
        let k = (avail / w).min(1.0);
        ([self.frame_hi()[0] - w * k, self.title_y()], k)
    }
    pub fn col_bounds(&self) -> Vec<f32> {
        let n = self.columns.clamp(1, 40) as usize;
        if self.zone_x.len() >= 2 {
            return self.zone_x.clone();
        }
        if let Some(z) = self.border {
            return (0..=n).map(|i| z[0] + (z[2] - z[0]) * i as f32 / n as f32).collect();
        }
        if self.paper == Paper::A3 && n == 8 {
            return crate::geom::COL_BOUNDS.to_vec();
        }
        let (a, b) = (4.8, self.size()[0] - 4.8);
        (0..=n).map(|i| a + (b - a) * i as f32 / n as f32).collect()
    }
    pub fn row_bounds(&self) -> Vec<f32> {
        let n = self.rows.clamp(1, 26) as usize;
        if self.zone_y.len() >= 2 {
            return self.zone_y.clone();
        }
        if let Some(z) = self.border {
            return (0..=n).map(|i| z[1] + (z[3] - z[1]) * i as f32 / n as f32).collect();
        }
        if self.paper == Paper::A3 && n == 6 {
            return crate::geom::ROW_BOUNDS.to_vec();
        }
        let (a, b) = (4.8, self.size()[1] - 4.8);
        (0..=n).map(|i| a + (b - a) * i as f32 / n as f32).collect()
    }
    pub fn row_name(i: usize) -> String {
        ((b'A' + (i as u8 % 26)) as char).to_string()
    }
    pub fn column_of(&self, x: f32) -> usize {
        let b = self.col_bounds();
        for i in 0..b.len() - 1 {
            if x < b[i + 1] {
                return i + 1;
            }
        }
        b.len() - 1
    }
    pub fn row_of(&self, y: f32) -> String {
        let b = self.row_bounds();
        for i in 0..b.len() - 1 {
            if y < b[i + 1] {
                return self.row_label(i);
            }
        }
        self.row_label(b.len() - 2)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub id: Id,
    pub name: String,
    pub hla: String,
    pub loc: String,
    pub component: String,
    pub comp_version: u32,
    #[serde(default)]
    pub function: String,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    /// Per-device pin name overrides (terminal numbers).
    #[serde(default)]
    pub pin_names: BTreeMap<u32, String>,
    /// Explicit signal names assigned to device pins (G76).  Unlike a derived potential
    /// name, these assignments survive removing the graphical connection.  Signal-reference
    /// devices continue to use their designation (`name`) as the reference's signal name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pin_signals: BTreeMap<u32, String>,
    /// Optional explicit sort position on a terminal strip (G33); None uses natural terminal number order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip_order: Option<u32>,
    /// U3: parts of the designation left off the drawing (reports still list them).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_name: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_hla: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_loc: bool,
    /// U4: attributes whose value is drawn next to the device's symbols on the schematic.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub shown_attrs: BTreeSet<String>,
    /// The order the Device Properties dialog lists the attributes in (first the ones the user
    /// added, in the order added); keys not listed follow the component's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attr_order: Vec<String>,
    /// G39: project option this device belongs to (empty = always fitted).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub option: String,
    /// G38: PLC channel data per component pin: address (e.g. `%Q0.5`) and comment.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub channels: BTreeMap<u32, PlcChannel>,
    /// G150: PLC start-address format per I/O kind (`DI` / `DO` / `AI` / `AO`), e.g.
    /// `DI|#2d1-64/1|` (E³'s `.PLCADDR` on the first I/O element). Empty = no auto-address.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plc_starts: BTreeMap<String, String>,
    /// Signal reference whose name follows the signal: a TO reference takes the signal of the
    /// connection it sits on, a FROM reference the name of the TO reference it is linked to.
    /// Off once the user types a name.
    #[serde(default, skip_serializing_if = "is_false")]
    pub sig_auto: bool,
    /// FROM reference: the TO reference it continues ("Connect to").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sig_link: Option<Id>,
    /// The device this one belongs to: the strip of a terminal, or the assembly of a part
    /// (a breaker's coils and switches under the breaker).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Id>,
    /// Left out of the bill of material (a part already supplied with its assembly).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_bom: bool,
    /// The macro this device was inserted from, and which insertion (E³'s history IDs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<MacroOrigin>,
}

/// The type of an attribute's value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttrKind {
    #[default]
    Text,
    Number,
    Integer,
    YesNo,
    /// one of the definition's choices
    Choice,
}

impl AttrKind {
    pub const ALL: [AttrKind; 5] = [AttrKind::Text, AttrKind::Number, AttrKind::Integer, AttrKind::YesNo, AttrKind::Choice];
    pub fn label(self) -> &'static str {
        match self {
            AttrKind::Text => "Text",
            AttrKind::Number => "Number",
            AttrKind::Integer => "Whole number",
            AttrKind::YesNo => "Yes / no",
            AttrKind::Choice => "Pick list",
        }
    }
}

/// What an attribute can be set on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AttrOwner {
    Device,
    Component,
    Sheet,
    Project,
}

impl AttrOwner {
    pub const ALL: [AttrOwner; 4] = [AttrOwner::Device, AttrOwner::Component, AttrOwner::Sheet, AttrOwner::Project];
}

/// An attribute definition (E³'s attribute catalogue): its name, the type of its value, the
/// unit, what it can be set on, the values it may take.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AttrDef {
    pub name: String,
    #[serde(default)]
    pub kind: AttrKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// empty: anything
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<AttrOwner>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

impl AttrDef {
    pub fn new(name: &str, kind: AttrKind, unit: &str, owners: &[AttrOwner], description: &str) -> AttrDef {
        AttrDef { name: name.into(), kind, unit: unit.into(), owners: owners.to_vec(), description: description.into(), ..Default::default() }
    }
    pub fn owned_by(&self, o: AttrOwner) -> bool {
        self.owners.is_empty() || self.owners.contains(&o)
    }
    /// The value as a number in the unit, with or without the unit written after it, and with
    /// a prefix (1.5 kW, 500 mA).
    pub fn number(&self, v: &str) -> Option<f64> {
        let t = v.trim();
        let t = t.strip_suffix(self.unit.as_str()).filter(|_| !self.unit.is_empty()).unwrap_or(t).trim_end();
        let (t, k) = match t.chars().last() {
            Some('k') => (&t[..t.len() - 1], 1e3),
            Some('M') => (&t[..t.len() - 1], 1e6),
            Some('m') => (&t[..t.len() - 1], 1e-3),
            Some('µ') => (&t[..t.len() - 'µ'.len_utf8()], 1e-6),
            Some('u') => (&t[..t.len() - 1], 1e-6),
            _ => (t, 1.0),
        };
        // M22: "NaN" and "inf" parse as f64 but are no values
        t.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| x * k)
    }
    /// Why a value doesn't fit the definition (an empty value always fits).
    pub fn check(&self, v: &str) -> Result<(), String> {
        let t = v.trim();
        if t.is_empty() {
            return Ok(());
        }
        match self.kind {
            AttrKind::Text => Ok(()),
            AttrKind::YesNo => match t.to_ascii_lowercase().as_str() {
                "1" | "0" | "yes" | "no" | "true" | "false" | "y" | "n" => Ok(()),
                _ => Err(format!("\"{t}\" is not yes or no")),
            },
            AttrKind::Choice => {
                if self.choices.is_empty() || self.choices.iter().any(|c| c == t) {
                    Ok(())
                } else {
                    Err(format!("\"{t}\" is not one of {}", self.choices.join(", ")))
                }
            }
            AttrKind::Number | AttrKind::Integer => {
                let Some(x) = self.number(t) else { return Err(format!("\"{t}\" is not a number")) };
                if self.kind == AttrKind::Integer && x.fract() != 0.0 {
                    return Err(format!("{t} is not a whole number"));
                }
                if let Some(m) = self.min.filter(|m| x < *m) {
                    return Err(format!("{t} is below {m}{}", self.unit));
                }
                if let Some(m) = self.max.filter(|m| x > *m) {
                    return Err(format!("{t} is above {m}{}", self.unit));
                }
                Ok(())
            }
        }
    }
}

/// The attribute definitions Ohmline knows without being told: the wire-fit limits and the
/// electrical ratings its checks read.
pub fn builtin_attr_defs() -> Vec<AttrDef> {
    use AttrKind::*;
    use AttrOwner::*;
    let dc = [Device, Component];
    let mut v = vec![
        AttrDef::new("Min cross-section", Number, "mm²", &dc, "Thinnest wire a connection point clamps"),
        AttrDef::new("Max cross-section", Number, "mm²", &dc, "Thickest wire a connection point takes"),
        AttrDef::new("Max wires", Integer, "", &dc, "Wires one connection point takes"),
        AttrDef::new("Max total cross-section", Number, "mm²", &dc, "All wires of one connection point together"),
        AttrDef::new("Rated current", Number, "A", &dc, "Nominal current"),
        AttrDef::new("Max current", Number, "A", &dc, "Highest current allowed"),
        AttrDef::new("Rated voltage", Number, "V", &dc, "Nominal voltage"),
        AttrDef::new("Max voltage", Number, "V", &dc, "Highest voltage allowed"),
        AttrDef::new("Power", Number, "W", &dc, "Power drawn or dissipated"),
        AttrDef::new("Resistance", Number, "Ω", &dc, "Resistance"),
        AttrDef::new("Max temperature", Number, "°C", &dc, "Highest operating temperature"),
        AttrDef::new("Don't purge", YesNo, "", &[Device], "Purge leaves the device alone when it is unused"),
    ];
    for d in &mut v {
        if d.kind == Number || d.kind == Integer {
            d.min = Some(0.0);
        }
    }
    v
}

/// Where a device came from: a macro (by its GUID, as it was at that revision) and the one
/// insertion it was part of, so every reuse of a circuit can be found and compared.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MacroOrigin {
    pub guid: String,
    pub name: String,
    pub revision: u32,
    /// one GUID per insertion: the devices dropped together share it
    pub instance: String,
}

/// A device pin (G41 core ends).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PinRef {
    pub device: Id,
    pub pin: u32,
}

/// One conductor of a cable. `shield` marks the screen (its ends go to earth / shield clamps).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Core {
    pub label: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub section: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<PinRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<PinRef>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub shield: bool,
}

/// G41: a cable (`-W1`) with its cores. The same record feeds the cable table, the connector
/// (per device) view, the pin view in Device Properties and the cable list.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cable {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub hla: String,
    #[serde(default)]
    pub loc: String,
    /// Cable type, e.g. `4G1.5`, `7G1.5`, `2x0.75 C` (C = screened).
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub length_m: f32,
    pub cores: Vec<Core>,
    /// The cable's article (it goes into the parts list when it has one).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub part_number: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub supplier: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// A DIN rail on a mounting plate (coordinates in mm from the plate's top-left corner).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rail {
    pub id: Id,
    pub x: f32,
    pub y: f32,
    pub len: f32,
    /// Rail profile, e.g. `TS35`; devices fit when their "Mounting" attribute matches.
    pub kind: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuctUse {
    #[default]
    Any,
    /// Only main-circuit wires (section ≥ 2.5 mm²)
    Power,
    /// Only control wires (section < 2.5 mm²)
    Control,
}

/// A wiring duct (straight, horizontal or vertical), `w` × `depth` mm cross-section.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Duct {
    pub id: Id,
    pub name: String,
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub w: f32,
    pub depth: f32,
    /// Fill limit as a share of the cross-section (0.5 = 50 %).
    pub fill: f32,
    #[serde(default)]
    pub usage: DuctUse,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub device: Id,
    pub rail: Id,
    /// Left edge along the rail (mm from the rail start).
    pub pos: f32,
}

/// G42: the mounting plate of one location (`+CAB`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plate {
    pub loc: String,
    pub w: f32,
    pub h: f32,
    pub rails: Vec<Rail>,
    pub ducts: Vec<Duct>,
    pub placed: Vec<Placement>,
    /// Extra length added at each wire end for stripping and dressing (mm).
    #[serde(default = "default_end_allowance")]
    pub end_allowance: f32,
}

fn default_end_allowance() -> f32 {
    100.0
}

/// Input/output kind of a PLC symbol (`PLC_DI4` → `DI`).
pub fn plc_kind(symbol: &str) -> Option<&'static str> {
    let r = symbol.strip_prefix("PLC_")?;
    ["DI", "DO", "AI", "AO"].into_iter().find(|k| r.starts_with(k))
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlcRow {
    pub device: Id,
    pub gate: Option<Id>,
    pub node: u32,
    pub pin_no: u32,
    pub pin: String,
    pub kind: &'static str,
    pub address: String,
    pub comment: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlcChannel {
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub comment: String,
}

/// One `|#<z><a><sss>-<eee>/<o>|` count part of a PLC start-address format (G150).
/// `<z>` is the digit count, `<a>` the base (`D` decimal, `B` binary, `O` octal, `X`
/// hexadecimal), `<sss>`/`<eee>` the start/end values and `<o>` the increment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlcCount {
    digits: usize,
    base: u32,
    start: u64,
    end: u64,
    step: u64,
}

/// Parse one count part body (without the surrounding `|…|`).
fn parse_plc_count(body: &str) -> Option<PlcCount> {
    let body = body.strip_prefix('#')?;
    let mut chars = body.chars();
    let zc = chars.next()?;
    if !zc.is_ascii_digit() || zc == '0' {
        return None;
    }
    let digits = zc.to_digit(10)? as usize;
    let base = match chars.next()? {
        'D' | 'd' => 10,
        'B' | 'b' => 2,
        'O' | 'o' => 8,
        'X' | 'x' => 16,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (range, step_s) = rest.split_once('/')?;
    let (start_s, end_s) = range.split_once('-')?;
    let start = u64::from_str_radix(start_s, base).ok()?;
    let end = u64::from_str_radix(end_s, base).ok()?;
    let step = u64::from_str_radix(step_s, base).ok()?;
    if step == 0 || end < start {
        return None;
    }
    Some(PlcCount { digits, base, start, end, step })
}

/// Format `value` in `base` with `digits` digits, right-aligned with leading zeros.
fn fmt_plc_value(value: u64, base: u32, digits: usize) -> String {
    let s = match base {
        2 => format!("{:b}", value),
        8 => format!("{:o}", value),
        16 => format!("{:X}", value),
        _ => format!("{}", value),
    };
    if s.len() >= digits {
        s
    } else {
        format!("{}{}", "0".repeat(digits - s.len()), s)
    }
}

/// Expand a PLC start-address format for the `index`-th channel (0-based) (G150).
/// Fixed text outside `|…|` is copied verbatim; each count part advances by its own
/// increment. Returns `None` when the format is invalid or `index` runs past the end.
pub fn expand_plc_format(format: &str, index: usize) -> Option<String> {
    let mut out = String::new();
    let mut rest = format;
    while let Some(open) = rest.find('|') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after.find('|')?;
        let count = parse_plc_count(&after[..close])?;
        let value = count.start.checked_add((index as u64).checked_mul(count.step)?)?;
        if value > count.end {
            return None;
        }
        out.push_str(&fmt_plc_value(value, count.base, count.digits));
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// Why a PLC start-address format cannot be used, if it cannot (G150).
pub fn plc_format_error(format: &str) -> Option<String> {
    if format.trim().is_empty() {
        return Some("empty format".to_string());
    }
    let mut rest = format;
    let mut found = false;
    while let Some(open) = rest.find('|') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('|') else {
            return Some(format!("unclosed count part in `{format}`"));
        };
        let body = &after[..close];
        if parse_plc_count(body).is_none() {
            return Some(format!("bad count part `|{body}|` (want |#<digits><D|B|O|X><start>-<end>/<step>|)"));
        }
        found = true;
        rest = &after[close + 1..];
    }
    if !found {
        return Some(format!("no count part in `{format}` (want e.g. `DI|#2d1-64/1|`)"));
    }
    None
}

/// G39: a project option ("Additional pump 1"). While inactive, its devices, their symbols and
/// the wiring that only leads to them are taken out of the project and kept here, so drawing,
/// trees, reports, checks and exports all leave them out; activating it puts them back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectOption {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub active: bool,
    #[serde(default, skip_serializing_if = "Parked::is_empty")]
    pub parked: Parked,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Parked {
    pub devices: Vec<Device>,
    pub gates: Vec<GateInst>,
    pub wires: Vec<Wire>,
    pub nodes: Vec<Node>,
}

impl Parked {
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty() && self.gates.is_empty() && self.wires.is_empty()
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}
fn is_true(b: &bool) -> bool {
    *b
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GateInst {
    pub id: Id,
    pub device: Id,
    pub gate_no: u32,
    pub sheet: Option<Id>,
    pub x: f32,
    pub y: f32,
    pub rot: u8,
    /// Symbol texts moved on their own (G2): text slot index → shift on the sheet (mm). They
    /// keep the shift when the symbol moves.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub text_moves: BTreeMap<u32, [f32; 2]>,
    /// Texts of this placement with a value of their own (text slot index → text): a function
    /// text that differs per symbol, or an empty text the drawing leaves out here.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub texts: BTreeMap<u32, String>,
    /// Texts of this placement left out of the drawing (text slot indexes).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub hidden: BTreeSet<u32>,
    /// Drawn this many times the symbol's size (legends, overviews); 1 = as drawn.
    #[serde(default = "one_f32", skip_serializing_if = "is_one_f32")]
    pub scale: f32,
    /// Drawn with the symbol's vertical variant (`NAME¶Vertical`), which stands for the
    /// symbol turned a quarter further than `rot`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub variant: bool,
    /// Texts of this placement turned a quarter from the symbol's (vertical ⇄ horizontal),
    /// as E³ shows them on a placement of a shared symbol turned differently (M25): text slot
    /// index → the alignment the turned text is anchored with.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub text_turns: BTreeMap<u32, Align>,
    /// Texts of this placement formatted like free texts (text slot index → height, font,
    /// emphasis, colour, alignment, letter width).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub text_fmt: BTreeMap<u32, SymTextFmt>,
}

/// The format a placed symbol's text was given on the sheet: the symbol's own look where a
/// value is left at its default (height 0, no alignment).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SymTextFmt {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub h: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    /// font, bold, italic, underline, colour and letter width (its alignment fields unused)
    #[serde(default, skip_serializing_if = "TextStyle::is_plain")]
    pub style: TextStyle,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: Id,
    pub sheet: Id,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wire {
    pub id: Id,
    pub sheet: Id,
    pub a: Id,
    pub b: Id,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub section: String,
}

/// One end of a conductor: a device pin (device, pin number); (0, 0) is an open end, and a
/// connection with no device at all is named by its first wire segment (segment id, u32::MAX).
pub type WireEnd = (Id, u32);

/// The number of one conductor, the physical wire between two device pins. A drawn connection
/// joining several pins is several conductors, daisy-chained from pin to pin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WireNo {
    /// both ends, the smaller first
    pub ends: [WireEnd; 2],
    pub number: String,
}

/// A wiring order the designer confirmed for one connection: its device pins in the order the
/// wires run from pin to pin. It holds while the connection joins exactly these pins.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WireOrder {
    pub pins: Vec<WireEnd>,
}

impl WireNo {
    pub fn key(a: WireEnd, b: WireEnd) -> [WireEnd; 2] {
        if a <= b { [a, b] } else { [b, a] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FreeText {
    pub id: Id,
    pub sheet: Id,
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub text: String,
    /// Font (Arial, Times New Roman, Calibri, Courier New), emphasis, colour and alignment (bottom format bar)
    #[serde(default, skip_serializing_if = "TextStyle::is_plain")]
    pub style: TextStyle,
    /// Text box width in mm: the text wraps inside it (0 = one line per paragraph, box fits the text)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub w: f32,
    /// Text box height in mm (0 = fits the lines)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bh: f32,
    /// Written upwards (turned 90° anticlockwise): (x, y) is where the first line starts
    #[serde(default, skip_serializing_if = "is_false")]
    pub vertical: bool,
    /// Attribute Text (G93): the device whose `{dev}`, `{function}`, `{article}`,
    /// `{description}` and `{dattr:Name}` the text shows
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<Id>,
    /// The field this text belongs to: it shows the field's +LOC, =HLA or name (`field_part`)
    /// and moves, copies and goes with its field (`Project::sync_field_labels`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<Id>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub field_part: FieldPart,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// Vertical placement of a free text's lines in its box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

/// Typeface of a free text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextFont {
    /// Arial
    #[default]
    Sans,
    /// Courier New
    Mono,
    /// Times New Roman
    Serif,
    /// Calibri
    Calibri,
}

impl TextFont {
    pub const ALL: [TextFont; 4] = [TextFont::Sans, TextFont::Serif, TextFont::Calibri, TextFont::Mono];
    /// The drawing font for a font name from another program: the family it looks like
    /// (fixed-width, serif, Calibri), Arial for every other sans and unknown name.
    pub fn from_name(name: &str) -> TextFont {
        let n = name.to_ascii_lowercase();
        if ["courier", "mono", "consol", "lucida console", "fixed"].iter().any(|k| n.contains(k)) {
            TextFont::Mono
        } else if n.contains("calibri") || n.contains("carlito") {
            TextFont::Calibri
        } else if ["times", "serif", "roman", "georgia", "garamond", "cambria", "book"].iter().any(|k| n.contains(k)) && !n.contains("sans") {
            TextFont::Serif
        } else {
            TextFont::Sans
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            TextFont::Sans => "Arial",
            TextFont::Serif => "Times New Roman",
            TextFont::Calibri => "Calibri",
            TextFont::Mono => "Courier New",
        }
    }
}

/// Look of a free text: typeface, bold, italic, underline and colour (`None` = drawing ink).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextStyle {
    #[serde(default)]
    pub font: TextFont,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub underline: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// Horizontal alignment of the lines in the text box
    #[serde(default, skip_serializing_if = "is_default")]
    pub align: Align,
    /// Vertical alignment of the lines in the text box
    #[serde(default, skip_serializing_if = "is_default")]
    pub valign: VAlign,
    /// Width of the letters in percent; 0 = the project's text width
    #[serde(default, skip_serializing_if = "is_default")]
    pub width_pct: u16,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

impl TextStyle {
    pub fn is_plain(&self) -> bool {
        *self == TextStyle::default()
    }
}

/// The object scope captured when a project/tree command is invoked (G81).
///
/// IDs are resolved against the current project when the command runs, never replaced by
/// whichever sheet or drawing selection happens to be active at that later time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectScope {
    Project,
    /// A tree folder. Sheet folders populate `sheets`; device folders populate `devices`.
    Folder { name: String, sheets: Vec<Id>, devices: Vec<Id> },
    Sheets(Vec<Id>),
    Devices(Vec<Id>),
    Strip { strip: String, hla: String, loc: String },
}

impl ProjectScope {
    /// Sheets in project order. An explicitly empty scope stays empty.
    pub fn sheet_ids(&self, p: &Project) -> Vec<Id> {
        let requested: BTreeSet<Id> = match self {
            ProjectScope::Project => return p.sheets.iter().map(|s| s.id).collect(),
            ProjectScope::Folder { sheets, devices, .. } => {
                if !sheets.is_empty() {
                    sheets.iter().copied().collect()
                } else {
                    devices.iter().flat_map(|id| p.device_gates(*id)).filter_map(|g| g.sheet).collect()
                }
            }
            ProjectScope::Sheets(ids) => ids.iter().copied().collect(),
            ProjectScope::Devices(ids) => ids.iter().flat_map(|id| p.device_gates(*id)).filter_map(|g| g.sheet).collect(),
            ProjectScope::Strip { strip, hla, loc } => p
                .strip_terminals(strip, hla, loc)
                .iter()
                .flat_map(|id| p.device_gates(*id))
                .filter_map(|g| g.sheet)
                .collect(),
        };
        p.sheets.iter().map(|s| s.id).filter(|id| requested.contains(id)).collect()
    }

    /// Devices belonging to this scope. Sheet scopes include devices placed on those sheets.
    pub fn device_ids(&self, p: &Project) -> BTreeSet<Id> {
        match self {
            ProjectScope::Project => p.devices.keys().copied().collect(),
            ProjectScope::Devices(ids) => ids.iter().copied().filter(|id| p.devices.contains_key(id)).collect(),
            ProjectScope::Strip { strip, hla, loc } => p.strip_terminals(strip, hla, loc).into_iter().collect(),
            ProjectScope::Folder { sheets, devices, .. } if !devices.is_empty() && sheets.is_empty() => {
                devices.iter().copied().filter(|id| p.devices.contains_key(id)).collect()
            }
            ProjectScope::Folder { .. } | ProjectScope::Sheets(_) => {
                let sheets: BTreeSet<Id> = self.sheet_ids(p).into_iter().collect();
                p.gates.values().filter(|g| g.sheet.map(|s| sheets.contains(&s)).unwrap_or(false)).map(|g| g.device).collect()
            }
        }
    }

    /// Short, explicit description shown in export and table dialogs.
    pub fn description(&self, p: &Project) -> String {
        match self {
            ProjectScope::Project => format!("Whole project ({} sheets)", p.sheets.len()),
            ProjectScope::Folder { name, .. } => format!("Folder {name} ({} sheets, {} devices)", self.sheet_ids(p).len(), self.device_ids(p).len()),
            ProjectScope::Sheets(ids) => {
                let names: Vec<String> = p.sheets.iter().filter(|s| ids.contains(&s.id)).map(|s| s.name.clone()).collect();
                format!("Sheet scope: {}", names.join(", "))
            }
            ProjectScope::Devices(ids) => {
                let names: Vec<String> = ids.iter().filter_map(|id| p.devices.get(id)).map(|d| p.designation(d)).collect();
                format!("Device scope: {}", names.join(", "))
            }
            ProjectScope::Strip { strip, hla, loc } => {
                let designation = p
                    .strip_terminals(strip, hla, loc)
                    .first()
                    .and_then(|id| p.devices.get(id))
                    .map(|d| p.designation(d))
                    .unwrap_or_else(|| format!("{}{}{}{}{}{}", p.settings.sep_hla, hla, p.settings.sep_loc, loc, p.settings.sep_dev, strip));
                format!("Terminal strip {designation}")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format: String,
    pub schema: u32,
    pub name: String,
    pub order_no: String,
    pub settings: Settings,
    /// Embedded copies of every library item used (name + version). Shared by the undo
    /// steps (copied only when changed: `Arc::make_mut`), so an edit does not copy it.
    pub library: std::sync::Arc<Library>,
    pub sheets: Vec<Sheet>,
    pub devices: BTreeMap<Id, Device>,
    pub gates: BTreeMap<Id, GateInst>,
    pub nodes: BTreeMap<Id, Node>,
    pub wires: BTreeMap<Id, Wire>,
    pub texts: BTreeMap<Id, FreeText>,
    #[serde(default)]
    pub fields: BTreeMap<Id, Field>,
    /// Plot frame (sheet format and title block) used by every sheet.
    #[serde(default)]
    pub frame: FrameDef,
    /// Project attributes (Company, Customer...), usable in the title block as {attr:Name}.
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    /// The project's own attribute definitions (type, unit, owners, pick list); they add to
    /// and override the built-in ones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attr_defs: Vec<AttrDef>,
    /// Sheet Properties ▸ attributes (Name / Entry, with "show on drawing"), per sheet
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sheet_attrs: BTreeMap<Id, Vec<SheetAttr>>,
    /// U14: logos for the frame ({logo:Company}, {logo:Client}), set in Project Settings.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub logos: BTreeMap<String, EmbeddedImage>,
    /// Released states (revision management), oldest first. Shared by the undo steps like
    /// the library: each release holds a full snapshot of the drawing.
    #[serde(default)]
    pub revisions: std::sync::Arc<Vec<crate::revision::Revision>>,
    /// Change marks of the last modification release.
    #[serde(default)]
    pub change_marks: Vec<crate::revision::ChangeMark>,
    /// Placed raster images on sheets (cover logo, photos, diagrams; G47).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub images: BTreeMap<Id, SheetImage>,
    /// What each generated report shows, frozen at its last generation (report sheets draw
    /// this; Tools ▸ Regenerate Reports refreshes it on demand).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub report_data: BTreeMap<ReportKind, crate::listpages::ReportData>,
    /// Lines, rectangles, circles, curves, polygons and revision clouds drawn on sheets.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shapes: BTreeMap<Id, SheetShape>,
    /// Multilingual text & text-ID dictionary: key (`"#400"` or source phrase `"Pump 3"`) ->
    /// `lang_code -> translated_string` (QT pp. 24–27, 51–52; G45).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub translations: BTreeMap<String, BTreeMap<String, String>>,
    /// Cables with numbered cores assigned to device pins (G41).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cables: BTreeMap<Id, Cable>,
    /// Wire numbers, one per conductor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wire_numbers: Vec<WireNo>,
    /// Confirmed wiring orders (the others are proposed from the drawing).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wire_orders: Vec<WireOrder>,
    /// Mounting plates with rails, ducts and device placements, one per location (G42).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plates: Vec<Plate>,
    /// Project options (G39), with the parked contents of inactive ones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<ProjectOption>,
    /// Terminal strips: the objects their terminals belong to (`Device::parent`). Kept in
    /// step with the terminals' designations by `sync_strips`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub strips: BTreeMap<Id, Strip>,
    /// =HLA and +LOC structure nodes created on their own (G137): they show as folders while
    /// nothing uses them yet, and carry a description and attributes (Structure Node
    /// Properties, G114). In creation order; `loc` empty is an =HLA node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub structure: Vec<StructNode>,
    pub next_id: Id,
    /// The Ohmline version that wrote the file (empty: older files).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub saved_by: String,
    /// Fields of the file this version does not know (written by a newer Ohmline): kept and
    /// written back as they came, so opening and saving never drops them.
    #[serde(flatten)]
    pub unknown: BTreeMap<String, serde_json::Value>,
    #[serde(skip)]
    pub rev: u64,
}

/// An =HLA (`loc` empty) or =HLA +LOC structure node kept in the project (G137, G114).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StructNode {
    pub hla: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub loc: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attrs: BTreeMap<String, String>,
}

/// How Edit → Unconnect treats the signal assignments on the selected pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnconnectMode {
    /// Remove the graphical connection but retain the selected pins' signal identity.
    KeepSignals,
    /// Remove the graphical connection and the selected pins' explicit signal assignments.
    DeleteSignals,
}

impl Project {
    pub fn new(name: &str) -> Self {
        Project {
            format: "ohmline-project".into(),
            schema: 1,
            name: name.into(),
            order_no: String::new(),
            settings: Settings::default(),
            library: Default::default(),
            sheets: vec![],
            devices: BTreeMap::new(),
            gates: BTreeMap::new(),
            nodes: BTreeMap::new(),
            wires: BTreeMap::new(),
            texts: BTreeMap::new(),
            fields: BTreeMap::new(),
            frame: FrameDef::default(),
            attributes: default_project_attributes(),
            attr_defs: vec![],
            sheet_attrs: BTreeMap::new(),
            logos: BTreeMap::new(),
            revisions: Default::default(),
            change_marks: vec![],
            images: BTreeMap::new(),
            shapes: BTreeMap::new(),
            report_data: BTreeMap::new(),
            translations: BTreeMap::new(),
            options: vec![],
            cables: BTreeMap::new(),
            wire_numbers: vec![],
            wire_orders: vec![],
            plates: vec![],
            strips: BTreeMap::new(),
            structure: vec![],
            next_id: 1,
            saved_by: String::new(),
            unknown: BTreeMap::new(),
            rev: 1,
        }
    }

    /// Resolve a drawing text or `#id` / `@id` text ID in the active drawing language (G45).
    /// Supports:
    /// - `#400` or `{tid:400}` -> looks up `"#400"` or `"400"` in `self.translations` for `self.settings.language` (falling back to `"en"` or first entry if present).
    /// - Plain phrases (e.g. `"Pump 3"`, `"Power supply"`) -> if `self.settings.language` is non-empty and `self.translations` has a translation for that phrase in that language, returns it; otherwise returns `s` unchanged.
    /// The languages the project has texts in: its translation table and its parts' descriptions.
    pub fn languages(&self) -> BTreeSet<String> {
        let mut l: BTreeSet<String> = self.translations.values().flat_map(|m| m.keys().cloned()).collect();
        l.extend(self.library.components.iter().flat_map(|c| c.descriptions.keys().cloned()));
        l
    }

    /// The orientation a placement looks like, as the base symbol would be turned.
    pub fn gate_look(&self, g: &GateInst) -> u8 {
        if g.variant { crate::geom::rot_next(g.rot) } else { g.rot }
    }
    /// Turn a placement to look like the base symbol at `look`: a vertical look uses the
    /// symbol's vertical variant (drawn a quarter turn back) when the library has one.
    pub fn orient_gate(&mut self, gid: Id, look: u8) {
        let has = self.gates.get(&gid).and_then(|g| self.devices.get(&g.device).and_then(|d| self.device_comp(d)).and_then(|c| c.gate(g.gate_no)).map(|gd| gd.symbol.clone())).map(|s| self.library.vertical_variant(&s).is_some()).unwrap_or(false);
        if let Some(g) = self.gates.get_mut(&gid) {
            if has && look & 1 == 1 {
                g.variant = true;
                g.rot = (look & crate::geom::MIRROR) | ((look + 3) & 3);
            } else {
                g.variant = false;
                g.rot = look;
            }
        }
    }

    /// All definitions that apply (the project's replace built-ins of the same name).
    pub fn all_attr_defs(&self) -> Vec<AttrDef> {
        let mut v = self.attr_defs.clone();
        v.extend(builtin_attr_defs().into_iter().filter(|b| !self.attr_defs.iter().any(|d| d.name == b.name)));
        v
    }
    /// Attribute values that don't fit their definition, or sit on something they aren't for.
    pub fn attr_problems(&self) -> Vec<(Option<Id>, String)> {
        let defs: HashMap<String, AttrDef> = self.all_attr_defs().into_iter().map(|d| (d.name.clone(), d)).collect();
        let mut out = vec![];
        // the owner's name is only worked out when it has a problem
        let mut look = |owner: AttrOwner, what: &dyn Fn() -> String, sheet: Option<Id>, attrs: &mut dyn Iterator<Item = (&String, &String)>| {
            for (k, v) in attrs {
                let Some(d) = defs.get(k) else { continue };
                if !d.owned_by(owner) {
                    out.push((sheet, format!("{}: attribute {k} is not for a {owner:?}", what())));
                } else if let Err(e) = d.check(v) {
                    out.push((sheet, format!("{}: {k} {e}", what())));
                }
            }
        };
        look(AttrOwner::Project, &|| "Project".to_string(), None, &mut self.attributes.iter());
        for c in &self.library.components {
            look(AttrOwner::Component, &|| format!("Component {}", c.name), None, &mut c.attributes.iter());
        }
        // L2: the sheets' own attributes too
        for (sid, attrs) in &self.sheet_attrs {
            let name = || format!("Sheet {}", self.sheet(*sid).map(|s| s.name.clone()).unwrap_or_default());
            look(AttrOwner::Sheet, &name, Some(*sid), &mut attrs.iter().map(|a| (&a.name, &a.value)));
        }
        if self.devices.values().all(|d| d.attributes.is_empty()) {
            return out;
        }
        // L2: the first placed symbol, not the first symbol (it may be unplaced)
        let mut first_sheet: HashMap<Id, (Id, Id)> = HashMap::new();
        for g in self.gates.values() {
            if let Some(sh) = g.sheet {
                let e = first_sheet.entry(g.device).or_insert((g.id, sh));
                if g.id < e.0 {
                    *e = (g.id, sh);
                }
            }
        }
        for d in self.devices.values().filter(|d| !d.attributes.is_empty()) {
            let sheet = first_sheet.get(&d.id).map(|e| e.1);
            look(AttrOwner::Device, &|| self.designation(d), sheet, &mut d.attributes.iter());
        }
        out
    }

    /// Every insertion of a macro in the project: instance GUID → (revision, devices).
    pub fn macro_uses(&self, m: &MacroDef) -> BTreeMap<String, (u32, Vec<Id>)> {
        let mut out: BTreeMap<String, (u32, Vec<Id>)> = BTreeMap::new();
        for d in self.devices.values() {
            let Some(o) = &d.origin else { continue };
            let same = if m.guid.is_empty() { o.guid == format!("name:{}", m.name) } else { o.guid == m.guid };
            if same {
                let e = out.entry(o.instance.clone()).or_insert((o.revision, vec![]));
                e.1.push(d.id);
            }
        }
        out
    }

    /// A part's description in the drawing language: its own translation, else the
    /// project's translation table, else as written.
    pub fn part_description(&self, c: &ComponentDef) -> String {
        let lang = self.settings.language.trim();
        if !lang.is_empty() {
            if let Some(t) = c.descriptions.get(lang).filter(|t| !t.is_empty()) {
                return t.clone();
            }
        }
        self.tr(&c.description)
    }

    pub fn tr(&self, s: &str) -> String {
        if self.translations.is_empty() || s.is_empty() {
            return s.to_string();
        }
        let lang = self.settings.language.trim();
        let lookup_id = |id_key: &str| -> Option<String> {
            for k in [format!("#{id_key}"), id_key.to_string()] {
                if let Some(map) = self.translations.get(&k) {
                    if !lang.is_empty() {
                        if let Some(v) = map.get(lang) {
                            if !v.is_empty() {
                                return Some(v.clone());
                            }
                        }
                    }
                    if let Some(v) = map.get("en").or_else(|| map.values().next()) {
                        if !v.is_empty() {
                            return Some(v.clone());
                        }
                    }
                }
            }
            None
        };
        if let Some(rest) = s.trim().strip_prefix('#') {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                if let Some(v) = lookup_id(rest) {
                    return v;
                }
            }
        }
        if s.contains("{tid:") {
            let mut out = String::new();
            let mut rest = s;
            while let Some(i) = rest.find("{tid:") {
                out += &rest[..i];
                let after = &rest[i + 5..];
                if let Some(j) = after.find('}') {
                    let id_key = &after[..j];
                    if let Some(v) = lookup_id(id_key) {
                        out += &v;
                    } else {
                        out += &format!("{{tid:{id_key}}}");
                    }
                    rest = &after[j + 1..];
                } else {
                    out += "{tid:";
                    rest = after;
                }
            }
            out += rest;
            return out;
        }
        if !lang.is_empty() {
            if let Some(v) = self.translations.get(s).and_then(|m| m.get(lang)) {
                if !v.is_empty() {
                    return v.clone();
                }
            }
        }
        s.to_string()
    }

    /// Assignment and location at a point of a sheet: the innermost field holding it (an empty
    /// field `=` or `+` inherits from the sheet, B2), else the sheet's own.
    pub fn area_at(&self, sheet: Id, p: [f32; 2]) -> (String, String) {
        let (sh_hla, sh_loc) = self.sheet(sheet).map(|s| (s.hla.clone(), s.loc.clone())).unwrap_or_default();
        let inside = |f: &&Field| {
            f.sheet == sheet && p[0] >= f.lo[0].min(f.hi[0]) && p[0] <= f.lo[0].max(f.hi[0]) && p[1] >= f.lo[1].min(f.hi[1]) && p[1] <= f.lo[1].max(f.hi[1])
        };
        if let Some(f) = self.fields.values().filter(inside).min_by(|a, b| {
            let ar = ((a.hi[0] - a.lo[0]) * (a.hi[1] - a.lo[1])).abs();
            let br = ((b.hi[0] - b.lo[0]) * (b.hi[1] - b.lo[1])).abs();
            ar.partial_cmp(&br).unwrap_or(std::cmp::Ordering::Equal)
        }) {
            let h = if f.hla.is_empty() { sh_hla } else { f.hla.clone() };
            let l = if f.loc.is_empty() { sh_loc } else { f.loc.clone() };
            return (h, l);
        }
        (sh_hla, sh_loc)
    }

    /// Primary placed symbol of a device (B3): its placed master symbol if the component has a
    /// master, otherwise its first placed symbol in gate_no order.
    pub fn primary_placed_gate(&self, dev: Id) -> Option<&GateInst> {
        let d = self.devices.get(&dev)?;
        let c = self.device_comp(d);
        let placed: Vec<&GateInst> = self.device_gates(dev).into_iter().filter(|g| g.sheet.is_some()).collect();
        if let Some(comp) = c {
            if let Some(m) = placed.iter().copied().find(|g| comp.is_master(g.gate_no)) {
                return Some(m);
            }
        }
        placed.into_iter().next()
    }

    /// Give a device an assignment and location, renaming it when its name is already used there
    /// (terminals get the next terminal number of their strip there).
    pub fn assign_area(&mut self, dev: Id, hla: &str, loc: &str) {
        let Some(d) = self.devices.get(&dev) else { return };
        if d.hla == hla && d.loc == loc {
            return;
        }
        let Some(c) = self.device_comp(d).cloned() else { return };
        let name = d.name.clone();
        match c.kind {
            CompKind::SignalRef => {}
            CompKind::Terminal => {
                let no = self.next_terminal_no_at(&name, hla, loc);
                if let Some(d) = self.devices.get_mut(&dev) {
                    for v in d.pin_names.values_mut() {
                        *v = no.clone();
                    }
                }
            }
            CompKind::Device => {
                // S1/S2: any device or strip of that name at the new =/+, case ignored
                let moved = Device { hla: hla.to_string(), loc: loc.to_string(), ..d.clone() };
                let taken = self.devices.values().any(|o| self.designations_clash(&moved, &name, o));
                if taken {
                    let n = self.next_device_name(&c.letter_code, hla, loc);
                    if let Some(d) = self.devices.get_mut(&dev) {
                        d.name = n;
                    }
                }
            }
        }
        if let Some(d) = self.devices.get_mut(&dev) {
            d.hla = hla.to_string();
            d.loc = loc.to_string();
        }
        self.touch();
    }

    /// A device just created gets the assignment/location of where it is placed, with the
    /// next free name (or terminal number) there.
    pub fn init_area(&mut self, dev: Id, hla: &str, loc: &str) {
        let Some(d) = self.devices.get(&dev) else { return };
        let Some(c) = self.device_comp(d).cloned() else { return };
        let strip = d.name.clone();
        // The provisional name from create_device must not count as taken (G29): look for
        // the next free name with this device left out.
        let Some(me) = self.devices.remove(&dev) else { return };
        let (name, term_no) = match c.kind {
            CompKind::Device => (self.next_device_name(&c.letter_code, hla, loc), None),
            CompKind::Terminal => (strip.clone(), Some(self.next_terminal_no_at(&strip, hla, loc))),
            CompKind::SignalRef => (strip.clone(), None),
        };
        self.devices.insert(dev, me);
        if let Some(d) = self.devices.get_mut(&dev) {
            d.name = name;
            d.hla = hla.to_string();
            d.loc = loc.to_string();
            if let Some(no) = term_no {
                for v in d.pin_names.values_mut() {
                    *v = no.clone();
                }
            }
        }
        self.touch();
    }

    /// A device dragged in from the component database is a new device: it takes the area
    /// of where it lands and the first designation (letter code + number) no device or strip
    /// of that =HLA uses, in any location. A terminal starts a new strip (e.g. -X2:1) rather
    /// than joining an existing one.
    pub fn init_new_device(&mut self, dev: Id, hla: &str, loc: &str) {
        let Some(d) = self.devices.get(&dev) else { return };
        let Some(c) = self.device_comp(d).cloned() else { return };
        if c.kind == CompKind::SignalRef {
            self.init_area(dev, hla, loc);
            return;
        }
        let letter = if c.letter_code.is_empty() && c.kind == CompKind::Terminal { "X".to_string() } else { c.letter_code.clone() };
        let name = self.next_free_name_in_hla(&letter, hla, dev);
        if let Some(d) = self.devices.get_mut(&dev) {
            d.name = name;
            d.hla = hla.to_string();
            d.loc = loc.to_string();
            if c.kind == CompKind::Terminal {
                for v in d.pin_names.values_mut() {
                    *v = "1".to_string();
                }
            }
        }
        self.touch();
    }

    /// The first `letter`+number that no device (but `except`) or strip in assignment `hla`
    /// uses, whatever its location.
    pub fn next_free_name_in_hla(&self, letter: &str, hla: &str, except: Id) -> String {
        let mut used = BTreeSet::new();
        let names = self.devices.values().filter(|d| d.id != except && d.hla == hla).map(|d| d.name.as_str()).chain(self.strips.values().filter(|s| s.hla == hla).map(|s| s.name.as_str()));
        for n in names {
            if let Some(Ok(k)) = n.strip_prefix(letter).map(|r| r.parse::<u32>()) {
                used.insert(k);
            }
        }
        let mut n = 1;
        while used.contains(&n) {
            n += 1;
        }
        format!("{letter}{n}")
    }

    /// Devices with a symbol placed inside a field.
    pub fn devices_in_field(&self, fid: Id) -> Vec<Id> {
        let Some(f) = self.fields.get(&fid) else { return vec![] };
        let (lo, hi) = ([f.lo[0].min(f.hi[0]), f.lo[1].min(f.hi[1])], [f.lo[0].max(f.hi[0]), f.lo[1].max(f.hi[1])]);
        let mut v: Vec<Id> = self
            .gates
            .values()
            .filter(|g| g.sheet == Some(f.sheet) && g.x >= lo[0] && g.x <= hi[0] && g.y >= lo[1] && g.y <= hi[1])
            .map(|g| g.device)
            .collect();
        v.sort();
        v.dedup();
        v
    }

    /// Devices with a symbol on a sheet and not inside any field of it.
    /// Give a sheet a new assignment (=) and location (+). As in the reference with "Use HLA and
    /// location of sheet/field" and "Rename devices when changing the designations for
    /// sheet/field" (both on, P4), the devices drawn on the sheet outside fields that carried
    /// the sheet's old designation go with it, renamed where their name is taken. Returns how
    /// many devices moved.
    pub fn set_sheet_area(&mut self, sheet: Id, hla: &str, loc: &str) -> usize {
        let Some(s) = self.sheet(sheet) else { return 0 };
        let (old_h, old_l) = (s.hla.clone(), s.loc.clone());
        if old_h == hla && old_l == loc {
            return 0;
        }
        // Snapshot the effective (hla, loc) of each device whose primary placed symbol (B3:
        // master symbol's sheet, else first placed symbol) sits on `sheet` and matches the old
        // effective area at that point (including fields whose empty `=` or `+` inherits from the
        // sheet, B2). Respects G20 `rename_with_sheet_area`.
        let tracked: Vec<(Id, [f32; 2])> = if self.settings.rename_with_sheet_area {
            self.devices
                .keys()
                .copied()
                .filter_map(|dev_id| {
                    let g = self.primary_placed_gate(dev_id)?;
                    if g.sheet != Some(sheet) {
                        return None;
                    }
                    let at = [g.x, g.y];
                    let (eff_h, eff_l) = self.area_at(sheet, at);
                    let d = self.devices.get(&dev_id)?;
                    (d.hla == eff_h && d.loc == eff_l).then_some((dev_id, at))
                })
                .collect()
        } else {
            vec![]
        };
        if let Some(s) = self.sheets.iter_mut().find(|s| s.id == sheet) {
            s.hla = hla.to_string();
            s.loc = loc.to_string();
        }
        let mut moved = 0;
        for (dev_id, at) in tracked {
            let (new_h, new_l) = self.area_at(sheet, at);
            let changed = self.devices.get(&dev_id).map(|d| d.hla != new_h || d.loc != new_l).unwrap_or(false);
            if changed {
                self.assign_area(dev_id, &new_h, &new_l);
                moved += 1;
            }
        }
        self.touch();
        moved
    }

    /// Move `ids` (kept in their project order) in front of the sheet `before`, or to the end.
    pub fn move_sheets(&mut self, ids: &[Id], before: Option<Id>) {
        if before.map(|b| ids.contains(&b)).unwrap_or(false) {
            return;
        }
        let moving: Vec<Sheet> = self.sheets.iter().filter(|s| ids.contains(&s.id)).cloned().collect();
        if moving.is_empty() {
            return;
        }
        self.sheets.retain(|s| !ids.contains(&s.id));
        let at = before.and_then(|b| self.sheets.iter().position(|s| s.id == b)).unwrap_or(self.sheets.len());
        for (k, s) in moving.into_iter().enumerate() {
            self.sheets.insert(at + k, s);
        }
        self.touch();
    }

    /// New names for renumbering `ids` from `start` in project order (Sheet Renumber, guide
    /// p. 3406): (sheet, current name, new name). An error names a new name another sheet uses.
    /// Report sheets (contents, BOM, terminal plan …) after the first renumbered sheet continue
    /// the page serial: each takes the number after the sheet before it.
    pub fn renumber_plan(&self, ids: &[Id], start: u32) -> Result<Vec<(Id, String, String)>, String> {
        let mut out = vec![];
        let mut n = start;
        // U23: a sheet of a sheet code is numbered inside its group: every sheet of that code
        // takes code + 1, 2 … in project order (a list sheet named with a prefix of its own,
        // G58, as well)
        let coded = |s: &Sheet| match s.report {
            Some(k) if self.settings.report_prefixes.get(&k).map(|p| p.trim().is_empty()).unwrap_or(true) => None,
            _ => s.group_code(),
        };
        let mut codes: Vec<String> = vec![];
        for s in self.sheets.iter().filter(|s| ids.contains(&s.id)) {
            if let Some(c) = coded(s) {
                if !codes.contains(&c) {
                    codes.push(c);
                }
            }
        }
        // the report sheets among and after the chosen ones (parts lists and terminal plans
        // per =HLA sit between the schematics) take the next number in turn
        let first = self.sheets.iter().position(|s| ids.contains(&s.id) && coded(s).is_none());
        let serial = first.is_some();
        let mut count: std::collections::HashMap<String, u32> = Default::default();
        for (i, s) in self.sheets.iter().enumerate() {
            if let Some(c) = coded(s) {
                if codes.contains(&c) {
                    let k = count.entry(c.clone()).or_insert(if serial { 1 } else { start });
                    let sep = self.group_sep(&c, None).0;
                    out.push((s.id, s.name.clone(), format!("{c}{sep}{k}")));
                    *k += 1;
                }
                continue;
            }
            let report_after = first.map(|f| i > f).unwrap_or(false) && s.report.is_some();
            if ids.contains(&s.id) || report_after {
                out.push((s.id, s.name.clone(), n.to_string()));
                n += 1;
            }
        }
        let changing: Vec<Id> = out.iter().map(|x| x.0).collect();
        for (_, _, new) in &out {
            if let Some(o) = self.sheets.iter().find(|s| !changing.contains(&s.id) && &s.name == new) {
                return Err(format!("sheet name {} is already used by another sheet ({})", new, o.title));
            }
            if out.iter().filter(|x| &x.2 == new).count() > 1 {
                return Err(format!("sheet name {new} would be given twice"));
            }
        }
        Ok(out)
    }

    /// Serial names for the report sheets of `kind` (Settings::serial_reports): each takes the
    /// number after the numbered sheet before it.
    pub fn serial_report_names(&self, kind: ReportKind) -> Vec<String> {
        let mut last: Option<u32> = None;
        let mut out = vec![];
        for s in &self.sheets {
            let name = if s.report == Some(kind) {
                let n = last.map(|l| l + 1).unwrap_or(1).to_string();
                out.push(n.clone());
                n
            } else {
                s.name.clone()
            };
            if let Ok(v) = name.parse::<u32>() {
                last = Some(v);
            }
        }
        out
    }

    pub fn renumber_sheets(&mut self, ids: &[Id], start: u32) -> Result<usize, String> {
        let plan = self.renumber_plan(ids, start)?;
        for (id, _, new) in &plan {
            if let Some(s) = self.sheets.iter_mut().find(|s| s.id == *id) {
                s.name = new.clone();
            }
        }
        // from now on regenerated pages of these lists keep continuing the serial
        for (id, _, _) in &plan {
            if let Some(k) = self.sheet(*id).and_then(|s| s.report) {
                if !self.settings.serial_reports.contains(&k) {
                    self.settings.serial_reports.push(k);
                }
            }
        }
        self.touch();
        Ok(plan.len())
    }

    /// The smallest numeric name among `ids`, the Renumber dialog's default start.
    pub fn renumber_start(&self, ids: &[Id]) -> u32 {
        self.sheets.iter().filter(|s| ids.contains(&s.id)).filter_map(|s| s.name.parse::<u32>().ok()).min().unwrap_or(1)
    }

    /// Sort `ids` by name (numbers as numbers) within the places they take in the project
    /// (Sort, guide p. 345).
    pub fn sort_sheets(&mut self, ids: &[Id]) {
        let slots: Vec<usize> = self.sheets.iter().enumerate().filter(|(_, s)| ids.contains(&s.id)).map(|(i, _)| i).collect();
        let mut sorted: Vec<Sheet> = slots.iter().map(|&i| self.sheets[i].clone()).collect();
        let key = |n: &str| {
            let digits: String = n.chars().take_while(|c| c.is_ascii_digit()).collect();
            (digits.is_empty(), digits.parse::<u64>().unwrap_or(0), n.to_string())
        };
        sorted.sort_by_key(|s| key(&s.name));
        for (slot, s) in slots.into_iter().zip(sorted) {
            self.sheets[slot] = s;
        }
        self.touch();
    }

    /// The designation as drawn at `at` on `sheet`: the assignment and location are left out
    /// where they are those of the sheet or field the symbol sits in ("Shorten HLA/location
    /// against sheet/field", P4; G44). The full designation stays in lists and the project.
    /// The designation as drawn on a sheet: `designation_at` without the parts the user
    /// unticked in Device Properties (U3).
    /// The designation as drawn, in its three parts `(=hla, +loc, -name)`, each with its
    /// sign and empty where the drawing leaves it out (shortened by the area it sits in, or
    /// hidden by the device).
    pub fn designation_parts_drawn(&self, dev: &Device, sheet: Option<Id>, at: [f32; 2]) -> (String, String, String) {
        let s = &self.settings;
        let (ah, al) = match sheet {
            Some(sh) if s.shorten_designation => self.area_at(sh, at),
            _ => (String::new(), String::new()),
        };
        let is_sig = self.device_comp(dev).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
        let hla = if dev.hla.is_empty() || dev.hide_hla || (s.shorten_designation && sheet.is_some() && dev.hla == ah) { String::new() } else { format!("{}{}", s.sep_hla, dev.hla) };
        let loc = if dev.loc.is_empty() || dev.hide_loc || (s.shorten_designation && sheet.is_some() && dev.loc == al) { String::new() } else { format!("{}{}", s.sep_loc, dev.loc) };
        let name = if dev.hide_name { String::new() } else if is_sig { dev.name.clone() } else { format!("{}{}", s.sep_dev, dev.name) };
        (hla, loc, name)
    }

    pub fn designation_drawn(&self, dev: &Device, sheet: Option<Id>, at: [f32; 2]) -> String {
        let full = match sheet {
            Some(s) => self.designation_at(dev, s, at),
            None => self.designation(dev),
        };
        if !(dev.hide_name || dev.hide_hla || dev.hide_loc) {
            return full;
        }
        let s = &self.settings;
        let is_sig = self.device_comp(dev).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
        // which = and + parts the full text carries: those `designation_at` does not shorten
        // (M22: decided the same way, not by looking for them in the text)
        let (ah, al) = match sheet {
            Some(sh) if s.shorten_designation => self.area_at(sh, at),
            _ => (String::new(), String::new()),
        };
        let shortened = s.shorten_designation && sheet.is_some();
        let shown_hla = !dev.hla.is_empty() && !(shortened && dev.hla == ah);
        let shown_loc = !dev.loc.is_empty() && !(shortened && dev.loc == al);
        let mut out = String::new();
        if shown_hla && !dev.hide_hla {
            out += &s.sep_hla;
            out += &dev.hla;
        }
        if shown_loc && !dev.hide_loc {
            out += &s.sep_loc;
            out += &dev.loc;
        }
        if !dev.hide_name {
            if !is_sig {
                out += &s.sep_dev;
            }
            out += &dev.name;
        }
        out
    }

    pub fn designation_at(&self, dev: &Device, sheet: Id, at: [f32; 2]) -> String {
        if !self.settings.shorten_designation {
            return self.designation(dev);
        }
        let (h, l) = self.area_at(sheet, at);
        let short = Device { hla: if dev.hla == h { String::new() } else { dev.hla.clone() }, loc: if dev.loc == l { String::new() } else { dev.loc.clone() }, ..dev.clone() };
        self.designation(&short)
    }

    #[allow(dead_code)]
    pub fn devices_on_sheet_outside_fields(&self, sheet: Id) -> Vec<Id> {
        let mut v: Vec<Id> = self
            .gates
            .values()
            .filter(|g| g.sheet == Some(sheet))
            .filter(|g| {
                !self.fields.values().any(|f| {
                    f.sheet == sheet
                        && g.x >= f.lo[0].min(f.hi[0])
                        && g.x <= f.lo[0].max(f.hi[0])
                        && g.y >= f.lo[1].min(f.hi[1])
                        && g.y <= f.lo[1].max(f.hi[1])
                })
            })
            .map(|g| g.device)
            .collect();
        v.sort();
        v.dedup();
        v
    }

    pub fn alloc(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn touch(&mut self) {
        self.sync_field_labels();
        self.rev += 1;
    }

    /// What a field's text `part` shows: its +LOC or =HLA (left out, like E³, where the sheet
    /// says the same) or its name.
    pub fn field_part_string(&self, f: &Field, part: FieldPart) -> String {
        let (sh_hla, sh_loc) = self.sheet(f.sheet).map(|s| (s.hla.as_str(), s.loc.as_str())).unwrap_or_default();
        match part {
            FieldPart::Loc if !f.loc.is_empty() && f.loc != sh_loc => format!("{}{}", self.settings.sep_loc, f.loc),
            FieldPart::Hla if !f.hla.is_empty() && f.hla != sh_hla => format!("{}{}", self.settings.sep_hla, f.hla),
            FieldPart::Name => self.tr(&f.text),
            _ => String::new(),
        }
    }

    /// Every field has one text per part it shows (+LOC, =HLA, name) on its sheet, unless that
    /// text was deleted; a text left without its field or part, or a second one, is removed.
    /// New texts stack as E³ writes a designation: +LOC, =HLA, name, from the field's top-left
    /// corner (where the name has always been); a part that appears later stands above (+, =)
    /// or below (name) the texts already there, which keep where the user put them.
    pub fn sync_field_labels(&mut self) {
        let wanted = |p: &Project, f: &Field, part: FieldPart| f.hide_texts & part.bit() == 0 && !p.field_part_string(f, part).is_empty();
        let mut seen = std::collections::BTreeSet::new();
        let stale: Vec<Id> = self
            .texts
            .values()
            .filter(|t| match t.field {
                None => false,
                Some(fid) => match self.fields.get(&fid) {
                    Some(f) => f.sheet != t.sheet || !wanted(self, f, t.field_part) || !seen.insert((fid, t.field_part)),
                    None => true,
                },
            })
            .map(|t| t.id)
            .collect();
        for id in stale {
            self.texts.remove(&id);
        }
        let fids: Vec<Id> = self.fields.keys().copied().collect();
        for fid in fids {
            let f = self.fields[&fid].clone();
            let missing: Vec<FieldPart> = FieldPart::ALL.into_iter().filter(|&pt| wanted(self, &f, pt) && !seen.contains(&(fid, pt))).collect();
            if missing.is_empty() {
                continue;
            }
            let (h, pitch) = (2.5, 2.5 * 1.4);
            let ys: Vec<f32> = self.texts.values().filter(|t| t.field == Some(fid)).map(|t| t.y).collect();
            let x0 = self.texts.values().find(|t| t.field == Some(fid)).map(|t| t.x).unwrap_or(f.lo[0].min(f.hi[0]) + 1.2);
            let top = ys.iter().copied().fold(f32::INFINITY, f32::min);
            let bottom = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let y_first = f.lo[1].min(f.hi[1]) + 2.4;
            let n_above = missing.iter().filter(|p| **p != FieldPart::Name).count() as f32;
            let mut k_above = 0.0;
            for (k, part) in missing.iter().enumerate() {
                // texts still on the stack take the new one in line (closed up below)
                let on_stack = self.texts.values().filter(|t| t.field == Some(fid)).all(|t| {
                    let j = (t.y - y_first) / pitch;
                    (t.x - (f.lo[0].min(f.hi[0]) + 1.2)).abs() < 1e-3 && t.h == 2.5 && t.w == 0.0 && t.bh == 0.0 && !t.vertical && j > -1e-3 && (j - j.round()).abs() < 1e-3
                });
                let y = if ys.is_empty() || on_stack {
                    y_first + pitch * (ys.len() + k) as f32
                } else if *part == FieldPart::Name {
                    bottom + pitch
                } else {
                    k_above += 1.0;
                    top - pitch * (n_above - k_above + 1.0)
                };
                let id = self.alloc();
                let style = TextStyle { bold: true, ..TextStyle::default() };
                self.texts.insert(id, FreeText { id, sheet: f.sheet, x: x0, y, h, text: String::new(), style, w: 0.0, bh: 0.0, vertical: false, owner: None, field: Some(fid), field_part: *part });
            }
        }
        // texts still where the stack put them (none moved, resized or turned) close up again
        // in the order +LOC, =HLA, name when one comes or goes
        for f in self.fields.values() {
            let (x0, y0, pitch) = (f.lo[0].min(f.hi[0]) + 1.2, f.lo[1].min(f.hi[1]) + 2.4, 2.5 * 1.4);
            let mut mine: Vec<&mut FreeText> = self.texts.values_mut().filter(|t| t.field == Some(f.id)).collect();
            let untouched = mine.iter().all(|t| {
                let k = (t.y - y0) / pitch;
                (t.x - x0).abs() < 1e-3 && t.h == 2.5 && t.w == 0.0 && t.bh == 0.0 && !t.vertical && k > -1e-3 && (k - k.round()).abs() < 1e-3
            });
            if untouched {
                mine.sort_by_key(|t| t.field_part);
                for (k, t) in mine.into_iter().enumerate() {
                    t.y = y0 + pitch * k as f32;
                }
            }
        }
    }

    pub fn sheet(&self, id: Id) -> Option<&Sheet> {
        self.sheets.iter().find(|s| s.id == id)
    }
    pub fn sheet_index(&self, id: Id) -> usize {
        self.sheets.iter().position(|s| s.id == id).unwrap_or(usize::MAX)
    }

    pub fn add_sheet(&mut self, name: &str, title: &str, doc_type: DocType) -> Id {
        let id = self.alloc();
        self.sheets.push(Sheet {
            id,
            name: name.into(),
            title: title.into(),
            doc_type,
            hla: String::new(),
            loc: String::new(),
            issue: "A".into(),
            date: today(),
            drawn_by: "Engineer".into(),
            paper: None,
            frame_name: None,
            characteristic: String::new(),
            report: None,
            report_page: 0,
            doc_kind: String::new(),
            document: String::new(),
        });
        self.touch();
        id
    }

    /// G58: the sheets of `sheet`'s document in project order (same kind of document and
    /// document number).
    pub fn document_sheets(&self, sheet: Id) -> Vec<Id> {
        let Some(s) = self.sheet(sheet) else { return vec![] };
        // U23: one sheet code, one document (AC1 … ACn), whatever kind each sheet says
        let key = s.document_no();
        if key.is_empty() {
            return vec![sheet];
        }
        self.sheets.iter().filter(|x| x.document_no() == key).map(|x| x.id).collect()
    }

    /// U23: what goes between a sheet code and its running number in the sheets of that code
    /// ("" for AC1, "." for TP.1).
    fn group_sep(&self, code: &str, except: Option<Id>) -> (String, u32) {
        let mut sep = String::new();
        let mut max = 0;
        for s in self.sheets.iter().filter(|s| Some(s.id) != except && s.document_no() == code) {
            let Some(rest) = s.name.strip_prefix(code) else { continue };
            let digits = rest.len() - rest.trim_end_matches(|c: char| c.is_ascii_digit()).len();
            if let Ok(n) = rest[rest.len() - digits..].parse::<u32>() {
                if n >= max {
                    max = n;
                    sep = rest[..rest.len() - digits].to_string();
                }
            }
        }
        (sep, max)
    }

    /// G139: the number a new sheet in structure node =`hla` +`loc` takes: the highest number
    /// used in that node + 1, as in E³. Sheet names stay unique in the whole project, so a
    /// number another node already uses is skipped.
    pub fn next_sheet_number(&self, hla: &str, loc: &str) -> String {
        let max = self.sheets.iter().filter(|s| s.hla == hla && s.loc == loc && s.report.is_none()).filter_map(|s| s.name.parse::<u32>().ok()).max().unwrap_or(0);
        let mut n = max + 1;
        while self.sheets.iter().any(|s| s.name == n.to_string()) {
            n += 1;
        }
        n.to_string()
    }

    /// U23: the name the next sheet of sheet code `code` takes: the code, the separator its
    /// sheets use and the number after the highest one in use (AC3 after AC1, AC2).
    pub fn next_group_name(&self, code: &str, except: Option<Id>) -> String {
        let (sep, max) = self.group_sep(code, except);
        let mut n = max + 1;
        loop {
            let name = format!("{code}{sep}{n}");
            if !self.sheets.iter().any(|s| Some(s.id) != except && s.name == name) {
                return name;
            }
            n += 1;
        }
    }

    /// U23: the sheets of a sheet's group (same =HLA and sheet code), in project order.
    pub fn group_members(&self, sheet: Id) -> Vec<Id> {
        let Some(s) = self.sheet(sheet) else { return vec![] };
        let (h, c) = (s.hla.clone(), s.document_no());
        if c.is_empty() {
            return vec![sheet];
        }
        self.sheets.iter().filter(|x| x.hla == h && x.document_no() == c).map(|x| x.id).collect()
    }

    /// U23: put a sheet into the sheet group `code` of its =HLA (Sheet Properties ▸ Sheet code,
    /// or dropped on the group): it takes the group's next name (AC3) unless its name already
    /// belongs to the group, and moves behind the group's last sheet. Returns the new name.
    pub fn join_sheet_group(&mut self, id: Id, code: &str) -> Option<String> {
        let code = code.trim().to_string();
        let s = self.sheet(id)?.clone();
        if code.is_empty() {
            return None;
        }
        let named_in = Sheet { document: String::new(), ..s.clone() }.group_code().as_deref() == Some(code.as_str());
        let name = if named_in { s.name.clone() } else { self.next_group_name(&code, Some(id)) };
        if let Some(m) = self.sheets.iter_mut().find(|x| x.id == id) {
            m.name = name.clone();
            m.document = code.clone();
        }
        // behind the group's last other sheet
        let last = self.sheets.iter().rposition(|x| x.id != id && x.hla == s.hla && x.document_no() == code);
        if let Some(i) = last {
            let before = self.sheets[i + 1..].iter().find(|x| x.id != id).map(|x| x.id);
            self.move_sheets(&[id], before);
        }
        self.touch();
        Some(name)
    }

    /// U23: a new sheet at the end of the group of `member` (same =HLA, sheet code, location,
    /// frame and kind of document), named with the group's next number.
    pub fn add_group_sheet(&mut self, member: Id) -> Option<Id> {
        let group = self.group_members(member);
        let last = self.sheet(*group.last()?)?.clone();
        let code = last.document_no();
        if code.is_empty() {
            return None;
        }
        let name = self.next_group_name(&code, None);
        let id = self.add_sheet(&name, &last.title, last.doc_type);
        let before = {
            let i = self.sheets.iter().position(|s| s.id == last.id)?;
            self.sheets[i + 1..].iter().find(|s| s.id != id).map(|s| s.id)
        };
        if let Some(s) = self.sheets.iter_mut().find(|s| s.id == id) {
            s.hla = last.hla.clone();
            s.loc = last.loc.clone();
            s.paper = last.paper;
            s.frame_name = last.frame_name.clone();
            s.characteristic = last.characteristic.clone();
            s.doc_kind = if last.report.is_some() { String::new() } else { last.doc_kind.clone() };
            s.document = last.document.clone();
        }
        self.move_sheets(&[id], before);
        Some(id)
    }

    /// U23: keep every sheet group together in project order: the sheets of one =HLA and
    /// sheet code follow the group's first sheet (after sheets were dragged about).
    pub fn regroup_sheets(&mut self) {
        let old: Vec<Id> = self.sheets.iter().map(|s| s.id).collect();
        let mut out: Vec<Sheet> = Vec::with_capacity(self.sheets.len());
        let mut done: std::collections::HashSet<Id> = Default::default();
        for s in &self.sheets {
            if done.contains(&s.id) {
                continue;
            }
            let c = s.document_no();
            if c.is_empty() {
                done.insert(s.id);
                out.push(s.clone());
                continue;
            }
            for x in self.sheets.iter().filter(|x| x.hla == s.hla && x.document_no() == c) {
                done.insert(x.id);
                out.push(x.clone());
            }
        }
        if out.iter().map(|s| s.id).ne(old) {
            self.sheets = out;
            self.touch();
        }
    }

    /// F2 on an =HLA folder: the sheets, devices, fields, cables and terminal strips whose =
    /// is exactly `old` take `new`. Anything with an = of its own keeps it, also a device drawn
    /// on such a sheet (in a field, or from another =HLA). Returns the sheets and devices
    /// renamed; refused when a device would take a designation another one has there.
    pub fn rename_hla(&mut self, old: &str, new: &str) -> Result<(usize, usize), String> {
        let new = new.trim().to_string();
        if new.is_empty() {
            return Err("an =HLA needs a name".into());
        }
        self.rename_area(&|h, _| h == old, &|_, l| (new.clone(), l.to_string()))
    }

    /// F2 on a +LOC folder (under its =HLA): what has exactly that = and + takes the new +.
    pub fn rename_loc(&mut self, hla: &str, old: &str, new: &str) -> Result<(usize, usize), String> {
        let new = new.trim().to_string();
        if new.is_empty() {
            return Err("a +location needs a name".into());
        }
        let n = self.rename_area(&|h, l| h == hla && l == old, &|h, _| (h.to_string(), new.clone()))?;
        // the location's mounting plate, once nothing is at the old + any more
        if !self.devices.values().any(|d| d.loc == old) {
            for pl in self.plates.iter_mut().filter(|pl| pl.loc == old) {
                pl.loc = new.clone();
            }
        }
        Ok(n)
    }

    fn rename_area(&mut self, hit: &dyn Fn(&str, &str) -> bool, to: &dyn Fn(&str, &str) -> (String, String)) -> Result<(usize, usize), String> {
        let moving: Vec<Id> = self.devices.values().filter(|d| hit(&d.hla, &d.loc)).map(|d| d.id).collect();
        for id in &moving {
            let d = &self.devices[id];
            let (h, l) = to(&d.hla, &d.loc);
            let term = self.is_terminal(d);
            if let Some(o) = self.devices.values().find(|o| !moving.contains(&o.id) && o.name == d.name && o.hla == h && o.loc == l && !(term && self.is_terminal(o))) {
                return Err(format!("{} is already used there", self.designation(o)));
            }
        }
        let mut sheets = 0;
        for s in self.sheets.iter_mut().filter(|s| hit(&s.hla, &s.loc)) {
            (s.hla, s.loc) = to(&s.hla, &s.loc);
            sheets += 1;
        }
        for id in &moving {
            if let Some(d) = self.devices.get_mut(id) {
                (d.hla, d.loc) = to(&d.hla, &d.loc);
            }
        }
        for f in self.fields.values_mut().filter(|f| hit(&f.hla, &f.loc)) {
            (f.hla, f.loc) = to(&f.hla, &f.loc);
        }
        for c in self.cables.values_mut().filter(|c| hit(&c.hla, &c.loc)) {
            (c.hla, c.loc) = to(&c.hla, &c.loc);
        }
        for st in self.strips.values_mut().filter(|st| hit(&st.hla, &st.loc)) {
            (st.hla, st.loc) = to(&st.hla, &st.loc);
        }
        // stored structure nodes follow; a node that lands on an existing one merges into it
        let mut nodes: Vec<StructNode> = vec![];
        for mut n in std::mem::take(&mut self.structure) {
            if hit(&n.hla, &n.loc) {
                (n.hla, n.loc) = to(&n.hla, &n.loc);
            }
            match nodes.iter_mut().find(|x| x.hla == n.hla && x.loc == n.loc) {
                Some(x) => {
                    if x.description.is_empty() {
                        x.description = n.description;
                    }
                    for (k, v) in n.attrs {
                        x.attrs.entry(k).or_insert(v);
                    }
                }
                None => nodes.push(n),
            }
        }
        self.structure = nodes;
        self.sync_strips();
        self.touch();
        Ok((sheets, moving.len()))
    }

    /// G137: something in the project carries this = (and this +, when `loc` is given).
    pub fn area_in_use(&self, hla: &str, loc: Option<&str>) -> bool {
        let hit = |h: &str, l: &str| h == hla && loc.map(|x| x == l).unwrap_or(true);
        self.sheets.iter().any(|s| hit(&s.hla, &s.loc)) || self.devices.values().any(|d| hit(&d.hla, &d.loc)) || self.fields.values().any(|f| hit(&f.hla, &f.loc)) || self.cables.values().any(|c| hit(&c.hla, &c.loc))
    }

    /// G137: the stored node of =`hla` (+`loc`; "" for the =HLA itself).
    pub fn struct_node(&self, hla: &str, loc: &str) -> Option<&StructNode> {
        self.structure.iter().find(|n| n.hla == hla && n.loc == loc)
    }

    /// G137: New Object ▸ Assignment / Location: keep =`hla` (+`loc`) as a node so its empty
    /// folder shows. An +LOC node also keeps its =HLA. Refused for an empty name or a node
    /// that already exists (stored or in use).
    pub fn add_struct_node(&mut self, hla: &str, loc: &str, description: &str) -> Result<(), String> {
        let (hla, loc) = (hla.trim(), loc.trim());
        if hla.is_empty() {
            return Err("an =HLA needs a name".into());
        }
        let exists = self.struct_node(hla, loc).is_some() || self.area_in_use(hla, (!loc.is_empty()).then_some(loc));
        if exists {
            return Err(if loc.is_empty() { format!("={hla} already exists") } else { format!("={hla}+{loc} already exists") });
        }
        if !loc.is_empty() && self.struct_node(hla, "").is_none() && !self.area_in_use(hla, None) {
            self.structure.push(StructNode { hla: hla.into(), ..Default::default() });
        }
        self.structure.push(StructNode { hla: hla.into(), loc: loc.into(), description: description.trim().into(), attrs: BTreeMap::new() });
        self.touch();
        Ok(())
    }

    /// G114: Structure Node Properties: set the description and attributes of a node (stored
    /// on first use, also for a node only derived from the sheets and devices using it).
    pub fn set_struct_node(&mut self, hla: &str, loc: &str, description: &str, attrs: BTreeMap<String, String>) {
        let attrs: BTreeMap<String, String> = attrs.into_iter().map(|(k, v)| (k.trim().to_string(), v)).filter(|(k, _)| !k.is_empty()).collect();
        match self.structure.iter_mut().find(|n| n.hla == hla && n.loc == loc) {
            Some(n) => {
                n.description = description.trim().into();
                n.attrs = attrs;
            }
            None => self.structure.push(StructNode { hla: hla.into(), loc: loc.into(), description: description.trim().into(), attrs }),
        }
        self.touch();
    }

    /// G137: Delete on an empty structure folder: forget the stored node (an =HLA node takes
    /// its +LOC nodes with it). Refused while sheets, devices, fields or cables use it.
    pub fn remove_struct_node(&mut self, hla: &str, loc: &str) -> Result<(), String> {
        let loc_opt = (!loc.is_empty()).then_some(loc);
        if self.area_in_use(hla, loc_opt) {
            return Err("it is still used by sheets or devices".into());
        }
        let before = self.structure.len();
        self.structure.retain(|n| !(n.hla == hla && (loc.is_empty() || n.loc == loc)));
        if self.structure.len() == before {
            return Err("no such structure node".into());
        }
        self.touch();
        Ok(())
    }

    /// Rename a sheet (F2 in the Sheets tree). Refused when the name is empty or another sheet
    /// has it.
    pub fn rename_sheet(&mut self, id: Id, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("a sheet needs a name".into());
        }
        if let Some(o) = self.sheets.iter().find(|s| s.id != id && s.name == name) {
            return Err(format!("sheet name {name} is already used by another sheet ({})", o.title));
        }
        let s = self.sheets.iter_mut().find(|s| s.id == id).ok_or("no such sheet")?;
        s.name = name.to_string();
        self.touch();
        Ok(())
    }

    /// Rename a device (F2 in the Devices tree); a terminal renames its whole strip. Refused
    /// when the name is empty or another device has it at the same = / +.
    /// S1/S2: would `a` named `name` repeat the designation of `b`? Same =HLA / +LOC and the same
    /// name ignoring case (`-k1` and `-K1` are one designation on a drawing and a ferrule).
    /// Signal references share names on purpose; terminals of one strip share its exact name.
    pub fn designations_clash(&self, a: &Device, name: &str, b: &Device) -> bool {
        if a.id == b.id || !a.hla.eq_ignore_ascii_case(&b.hla) || !a.loc.eq_ignore_ascii_case(&b.loc) || !name.eq_ignore_ascii_case(&b.name) {
            return false;
        }
        let kind = |d: &Device| self.device_comp(d).map(|c| c.kind);
        if kind(a) == Some(CompKind::SignalRef) || kind(b) == Some(CompKind::SignalRef) {
            return false;
        }
        // two terminals of one strip (or a terminal joining a strip by its exact name)
        !(kind(a) == Some(CompKind::Terminal) && kind(b) == Some(CompKind::Terminal) && name == b.name && a.hla == b.hla && a.loc == b.loc)
    }

    /// S1/S2: the first other device whose designation `id`'s current name repeats, if any.
    pub fn designation_clash(&self, id: Id) -> Option<&Device> {
        let d = self.devices.get(&id)?;
        self.devices.values().find(|o| self.designations_clash(d, &d.name, o))
    }

    pub fn rename_device(&mut self, id: Id, name: &str) -> Result<(), String> {
        let name = name.trim();
        let d = self.devices.get(&id).cloned().ok_or("no such device")?;
        if name.is_empty() {
            return Err("a device needs a name".into());
        }
        if name == d.name {
            return Ok(());
        }
        let strip = self.is_terminal(&d);
        let ids: Vec<Id> = if strip { self.devices.values().filter(|o| o.name == d.name && o.hla == d.hla && o.loc == d.loc && self.is_terminal(o)).map(|o| o.id).collect() } else { vec![id] };
        if let Some(o) = self.devices.values().find(|o| !ids.contains(&o.id) && self.designations_clash(&d, name, o)) {
            return Err(format!("{} is already used there", self.designation(o)));
        }
        for i in &ids {
            if let Some(m) = self.devices.get_mut(i) {
                m.name = name.to_string();
            }
        }
        if strip {
            self.sync_strips();
        }
        self.touch();
        Ok(())
    }

    /// G58: the sheet's place in its document (1-based), the document's sheet count and its
    /// continuation mark: "+" when the document goes on, "-" on its last sheet.
    pub fn document_page(&self, sheet: Id) -> (usize, usize, &'static str) {
        let v = self.document_sheets(sheet);
        let i = v.iter().position(|x| *x == sheet).map(|i| i + 1).unwrap_or(1);
        (i, v.len().max(1), if i < v.len() { "+" } else { "-" })
    }

    /// G59: the grid cell of a point of a sheet as a cross-reference names it: row and column
    /// ("B7"), or the column only ("7") when the project says so.
    pub fn cell_ref(&self, sheet: Id, at: [f32; 2]) -> String {
        let sf = self.sheet_grid(sheet);
        if self.settings.xref_column_only {
            sf.column_of(at[0]).to_string()
        } else {
            format!("{}{}", sf.row_of(at[1]), sf.column_of(at[0]))
        }
    }

    /// Resolve a named plot frame from embedded `project.library.frames` or built-ins.
    /// The project attributes (`{attr:Name}`) the plot frames in use show, the project's
    /// frame first, then the frames sheets choose for themselves; each name once.
    pub fn frame_attribute_names(&self) -> Vec<String> {
        let mut out = frame_attr_names(&self.frame);
        let mut seen: Vec<&str> = vec![self.frame.name.as_str()];
        for s in &self.sheets {
            if let Some(n) = s.frame_name.as_deref() {
                if seen.iter().any(|x| x.eq_ignore_ascii_case(n)) {
                    continue;
                }
                seen.push(n);
                if let Some(f) = self.named_frame(n) {
                    for a in frame_attr_names(&f) {
                        if !out.contains(&a) {
                            out.push(a);
                        }
                    }
                }
            }
        }
        out
    }

    /// Give the project every attribute `f` shows that it lacks yet (empty), so it can be filled in.
    pub fn add_frame_attributes(&mut self, f: &FrameDef) {
        for a in frame_attr_names(f) {
            self.attributes.entry(a).or_default();
        }
    }

    pub fn named_frame(&self, name: &str) -> Option<FrameDef> {
        if let Some(f) = self.library.frame(name) {
            return Some(f.clone());
        }
        if self.frame.name.eq_ignore_ascii_case(name) {
            return Some(self.frame.clone());
        }
        if name.eq_ignore_ascii_case("Classic") {
            return Some(FrameDef::default());
        }
        if name.eq_ignore_ascii_case("Utility") {
            return Some(FrameDef::utility());
        }
        None
    }

    /// The zone grid of `sheet_id`'s effective frame (paper, columns, rows, border, zones) without
    /// copying its cells and graphics: what `cell_ref` needs, called for every cross-reference.
    pub fn sheet_grid(&self, sheet_id: Id) -> FrameDef {
        let sh = self.sheet(sheet_id);
        let name = sh.and_then(|s| s.frame_name.as_deref()).filter(|n| !n.trim().is_empty());
        let grid = |f: &FrameDef| FrameDef {
            name: String::new(),
            description: String::new(),
            paper: f.paper,
            columns: f.columns,
            rows: f.rows,
            title_h: f.title_h,
            cells: Vec::new(),
            strip_w: f.strip_w,
            cover_cells: Vec::new(),
            graphics: Vec::new(),
            texts: Vec::new(),
            images: Vec::new(),
            dxf_groups: Vec::new(),
            version: f.version,
            template: f.template,
            border: f.border,
            zone_x: f.zone_x.clone(),
            zone_y: f.zone_y.clone(),
        };
        let mut f = match name {
            Some(n) => match self.library.frame(n) {
                Some(f) => grid(f),
                None if self.frame.name.eq_ignore_ascii_case(n) => grid(&self.frame),
                None => match self.named_frame(n) {
                    Some(f) => grid(&f),
                    None => grid(&self.frame),
                },
            },
            None => grid(&self.frame),
        };
        if let Some(p) = sh.and_then(|s| s.paper) {
            f.paper = p;
        }
        if f.template == FrameTemplate::Utility {
            let (c, r) = FrameDef::utility_grid(f.paper);
            f.columns = c;
            f.rows = r;
        }
        f
    }

    /// Effective plot frame for `sheet_id`: resolves per-sheet `frame_name` (if set) and per-sheet `paper` override (G14).
    pub fn sheet_frame(&self, sheet_id: Id) -> FrameDef {
        let sh = self.sheet(sheet_id);
        let mut f = sh
            .and_then(|s| s.frame_name.as_deref())
            .filter(|n| !n.trim().is_empty())
            .and_then(|n| self.named_frame(n))
            .unwrap_or_else(|| self.frame.clone());
        let base_size = f.size();
        if let Some(p) = sh.and_then(|s| s.paper) {
            f.paper = p;
        }
        if f.template == FrameTemplate::Utility {
            // U14: zones by paper; the title block spans the frame and grows with the paper
            let (c, r) = FrameDef::utility_grid(f.paper);
            f.columns = c;
            f.rows = r;
            let avail = f.frame_hi()[0] - f.frame_lo()[0];
            let kx = avail / f.title_w().max(1.0);
            let ky = (f.size()[0] / 420.0).sqrt();
            for c in f.cells.iter_mut() {
                c.x *= kx;
                c.w *= kx;
                c.y *= ky;
                c.h *= ky;
                c.size *= ky;
            }
            f.title_h *= ky;
            let kc = f.size()[0] / 420.0;
            if (kc - 1.0).abs() > 0.01 {
                for c in f.cover_cells.iter_mut() {
                    c.x *= kc;
                    c.w *= kc;
                    c.y *= kc;
                    c.h *= kc;
                    c.size *= kc;
                }
            }
            // Scale custom graphics/texts/images/DXF groups when paper differs from the frame's authored paper
            let new_size = f.size();
            let gx = new_size[0] / base_size[0].max(1.0);
            let gy = new_size[1] / base_size[1].max(1.0);
            if (gx - 1.0).abs() > 0.01 || (gy - 1.0).abs() > 0.01 {
                let gu = (gx + gy) * 0.5;
                for g in &mut f.graphics {
                    g.scale(gx, gy);
                }
                for t in &mut f.texts {
                    t.x *= gx;
                    t.y *= gy;
                    t.size *= gu;
                }
                for im in &mut f.images {
                    im.x *= gx;
                    im.y *= gy;
                    im.w *= gx;
                    im.h *= gy;
                }
                for dg in &mut f.dxf_groups {
                    dg.x *= gx;
                    dg.y *= gy;
                    dg.w *= gx;
                    dg.h *= gy;
                }
            }
        }
        f
    }

    /// U14: switch the plot frame to a template, adding the project attributes it uses.
    pub fn apply_frame_template(&mut self, t: FrameTemplate) {
        let paper = self.frame.paper;
        self.frame = match t {
            FrameTemplate::Classic => FrameDef { paper, ..FrameDef::default() },
            FrameTemplate::Utility => FrameDef::utility(),
        };
        if t == FrameTemplate::Utility {
            for (k, v) in utility_attributes() {
                self.attributes.entry(k.to_string()).or_insert_with(|| v.to_string());
            }
        }
        self.touch();
    }

    pub fn device_comp(&self, dev: &Device) -> Option<&ComponentDef> {
        self.library.component(&dev.component, dev.comp_version)
    }

    /// G38: every PLC channel of the project (pins of gates drawn with a `PLC_*` symbol), in
    /// device then pin order. Address and comment are the device's own data, so the I/O table,
    /// Device Properties and the schematic always show the same values.
    pub fn plc_rows(&self) -> Vec<PlcRow> {
        let mut out = vec![];
        for d in self.devices.values() {
            let Some(c) = self.device_comp(d) else { continue };
            for gd in &c.gates {
                let Some(kind) = plc_kind(&gd.symbol) else { continue };
                let gate = self.gates.values().find(|g| g.device == d.id && g.gate_no == gd.no).map(|g| g.id);
                for (node, pin) in &gd.map {
                    let ch = d.channels.get(pin).cloned().unwrap_or_default();
                    out.push(PlcRow { device: d.id, gate, node: *node, pin_no: *pin, pin: self.pin_name(d, *pin), kind, address: self.plc_address(d, *pin), comment: ch.comment });
                }
            }
        }
        out.sort_by(|a, b| (self.devices.get(&a.device).map(|d| self.designation(d)), a.pin_no).cmp(&(self.devices.get(&b.device).map(|d| self.designation(d)), b.pin_no)));
        out
    }

    /// The channel's address: the one entered, else `%` + the pin name when that reads like
    /// an address (`I0.3` → `%I0.3`).
    pub fn plc_address(&self, d: &Device, pin: u32) -> String {
        if let Some(a) = d.channels.get(&pin).map(|c| c.address.trim()).filter(|a| !a.is_empty()) {
            return a.to_string();
        }
        let n = self.pin_name(d, pin);
        let mut ch = n.chars();
        match (ch.next(), ch.next()) {
            (Some(a), Some(b)) if "IQEA".contains(a) && (b.is_ascii_digit() || b == 'W') => format!("%{n}"),
            _ => String::new(),
        }
    }

    pub fn set_plc_channel(&mut self, dev: Id, pin: u32, address: &str, comment: &str) {
        let Some(d) = self.devices.get(&dev) else { return };
        let default = {
            let mut tmp = d.clone();
            tmp.channels.remove(&pin);
            self.plc_address(&tmp, pin)
        };
        let addr = if address.trim() == default { String::new() } else { address.trim().to_string() };
        let d = self.devices.get_mut(&dev).unwrap();
        if addr.is_empty() && comment.is_empty() {
            d.channels.remove(&pin);
        } else {
            d.channels.insert(pin, PlcChannel { address: addr, comment: comment.to_string() });
        }
        self.touch();
    }

    /// G150: generate PLC addresses for one device from its start-address formats
    /// (`Device::plc_starts`, one per I/O kind). Each kind counts from its own format in
    /// pin order; comments are kept. Returns how many addresses were written and any
    /// per-kind errors (bad format, or more pins than the format covers).
    pub fn generate_plc_addresses(&mut self, device: Id) -> (usize, Vec<String>) {
        let Some(comp) = self.devices.get(&device).and_then(|d| self.device_comp(d)).cloned() else {
            return (0, vec!["device not found".to_string()]);
        };
        let starts = self.devices.get(&device).map(|d| d.plc_starts.clone()).unwrap_or_default();
        // pins per kind, in pin order
        let mut by_kind: BTreeMap<&'static str, Vec<u32>> = BTreeMap::new();
        for gd in &comp.gates {
            let Some(kind) = plc_kind(&gd.symbol) else { continue };
            for (_, pin) in &gd.map {
                by_kind.entry(kind).or_default().push(*pin);
            }
        }
        for pins in by_kind.values_mut() {
            pins.sort();
            pins.dedup();
        }
        let mut written = 0;
        let mut errors = vec![];
        for (kind, pins) in &by_kind {
            let Some(format) = starts.get(*kind).filter(|f| !f.trim().is_empty()) else { continue };
            if let Some(e) = plc_format_error(format) {
                errors.push(format!("{kind}: {e}"));
                continue;
            }
            for (i, pin) in pins.iter().enumerate() {
                match expand_plc_format(format, i) {
                    Some(addr) => {
                        let d = self.devices.get_mut(&device).unwrap();
                        let comment = d.channels.get(pin).map(|c| c.comment.clone()).unwrap_or_default();
                        d.channels.insert(*pin, PlcChannel { address: addr, comment });
                        written += 1;
                    }
                    None => {
                        errors.push(format!("{kind}: format `{format}` covers {} channels, pin {} has none", i, pin));
                        break;
                    }
                }
            }
        }
        if written > 0 {
            self.touch();
        }
        (written, errors)
    }

    /// A placement's component, gate and symbol; a scaled placement gets its symbol scaled.
    pub fn gate_def(&self, g: &GateInst) -> Option<(&ComponentDef, &GateDef, std::borrow::Cow<'_, SymbolDef>)> {
        let dev = self.devices.get(&g.device)?;
        let comp = self.device_comp(dev)?;
        let gd = comp.gate(g.gate_no)?;
        let sym = if g.variant { self.library.vertical_variant(&gd.symbol).or_else(|| self.library.symbol(&gd.symbol))? } else { self.library.symbol(&gd.symbol)? };
        if g.scale > 0.0 && (g.scale - 1.0).abs() > 1e-4 {
            Some((comp, gd, std::borrow::Cow::Owned(sym.scaled(g.scale))))
        } else {
            Some((comp, gd, std::borrow::Cow::Borrowed(sym)))
        }
    }

    /// Outline of a placed symbol's graphics on its sheet (min, max corners).
    pub fn gate_box(&self, g: &GateInst) -> Option<([f32; 2], [f32; 2])> {
        let (_, _, sym) = self.gate_def(g)?;
        let (lo, hi) = sym.bbox();
        let pts: Vec<[f32; 2]> = [[lo[0], lo[1]], [hi[0], lo[1]], [lo[0], hi[1]], [hi[0], hi[1]]].iter().map(|c| crate::geom::xform(*c, g.rot, [g.x, g.y])).collect();
        let mn = [pts.iter().map(|p| p[0]).fold(f32::MAX, f32::min), pts.iter().map(|p| p[1]).fold(f32::MAX, f32::min)];
        let mx = [pts.iter().map(|p| p[0]).fold(f32::MIN, f32::max), pts.iter().map(|p| p[1]).fold(f32::MIN, f32::max)];
        Some((mn, mx))
    }

    /// Where a wire from `a` to `b` on `sheet` would run through the body of a symbol (G3), as
    /// the reference refuses it ("*** COLLISION ***"). Running along an outline or ending on a
    /// connection point at the edge is fine. Returns the point where the wire enters the body.
    pub fn symbol_in_way(&self, sheet: Id, a: [f32; 2], b: [f32; 2]) -> Option<[f32; 2]> {
        let eps = 0.05;
        let d = [b[0] - a[0], b[1] - a[1]];
        for g in self.gates.values().filter(|g| g.sheet == Some(sheet)) {
            let Some((lo, hi)) = self.gate_box(g) else { continue };
            let (lo, hi) = ([lo[0] + eps, lo[1] + eps], [hi[0] - eps, hi[1] - eps]);
            if lo[0] >= hi[0] && lo[1] >= hi[1] {
                continue;
            }
            // An interior connection point permits a wire to enter or leave the symbol only
            // when this segment actually ends at that pin. A pin elsewhere in the symbol must
            // not make its entire body transparent to unrelated wires.
            let internal_pins: Vec<[f32; 2]> = self
                .gate_def(g)
                .map(|(_, gd, sym)| {
                    gd.map
                        .iter()
                        .filter_map(|(node_no, _)| sym.node(*node_no))
                        .map(|node| crate::geom::xform([node.x, node.y], g.rot, [g.x, g.y]))
                        .filter(|pin| pin[0] > lo[0] && pin[0] < hi[0] && pin[1] > lo[1] && pin[1] < hi[1])
                        .collect()
                })
                .unwrap_or_default();
            let is_internal_pin_endpoint = |p: [f32; 2]| internal_pins.iter().any(|pin| (p[0] - pin[0]).abs() < eps && (p[1] - pin[1]).abs() < eps);
            let (a_is_pin, b_is_pin) = (is_internal_pin_endpoint(a), is_internal_pin_endpoint(b));
            let other_is_outside = |p: [f32; 2]| p[0] <= lo[0] || p[0] >= hi[0] || p[1] <= lo[1] || p[1] >= hi[1];
            if (a_is_pin && !b_is_pin && other_is_outside(b)) || (b_is_pin && !a_is_pin && other_is_outside(a)) {
                continue;
            }
            // Liang–Barsky: the part of a→b inside the open box
            let (mut t0, mut t1) = (0.0f32, 1.0f32);
            let mut inside = true;
            for (p, q) in [(-d[0], a[0] - lo[0]), (d[0], hi[0] - a[0]), (-d[1], a[1] - lo[1]), (d[1], hi[1] - a[1])] {
                if p.abs() < 1e-9 {
                    if q <= 0.0 {
                        inside = false;
                        break;
                    }
                } else {
                    let r = q / p;
                    if p < 0.0 {
                        t0 = t0.max(r);
                    } else {
                        t1 = t1.min(r);
                    }
                }
            }
            // a flat symbol (a line, an arrow) has no inside to run through
            let flat = hi[0] - lo[0] < 0.2 || hi[1] - lo[1] < 0.2;
            if inside && !flat && t1 - t0 > 1e-4 {
                return Some([a[0] + d[0] * t0, a[1] + d[1] * t0]);
            }
        }
        None
    }

    /// Ensure a library component (and its symbols) is copied into the project.
    pub fn import_component(&mut self, lib: &Library, name: &str, version: u32) -> bool {
        let Some(c) = lib.component(name, version) else { return false };
        // an assembly's parts come along
        for part in &c.parts {
            if (part.component.as_str(), part.version) != (name, version) && self.library.component(&part.component, part.version).is_none() {
                self.import_component(lib, &part.component, part.version);
            }
        }
        if self.library.component(name, version).is_none() {
            let mut c2 = c.clone();
            c2.status = VersionStatus::Current;
            std::sync::Arc::make_mut(&mut self.library).components.push(c2);
        }
        for g in &c.gates {
            if self.library.symbol(&g.symbol).is_none() {
                if let Some(s) = lib.symbol(&g.symbol) {
                    std::sync::Arc::make_mut(&mut self.library).symbols.push(s.clone());
                }
            }
        }
        true
    }

    /// Full designation  =HLA+LOC-NAME
    pub fn designation(&self, dev: &Device) -> String {
        let s = &self.settings;
        let mut out = String::new();
        if !dev.hla.is_empty() {
            out += &s.sep_hla;
            out += &dev.hla;
        }
        if !dev.loc.is_empty() {
            out += &s.sep_loc;
            out += &dev.loc;
        }
        if self.device_comp(dev).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) {
            out += &dev.name;
        } else {
            out += &s.sep_dev;
            out += &dev.name;
        }
        out
    }

    /// A strip's designation (=HLA+LOC-NAME).
    pub fn strip_designation(&self, st: &Strip) -> String {
        let s = &self.settings;
        let mut out = String::new();
        if !st.hla.is_empty() {
            out += &s.sep_hla;
            out += &st.hla;
        }
        if !st.loc.is_empty() {
            out += &s.sep_loc;
            out += &st.loc;
        }
        out += &s.sep_dev;
        out += &st.name;
        out
    }

    /// Write the number `no` on every pin of a terminal (also those still showing the
    /// component's own pin names), without the clash check of `set_terminal_number`.
    pub fn write_terminal_number(&mut self, dev: Id, no: &str) {
        let pins: Vec<u32> = self.devices.get(&dev).and_then(|d| self.device_comp(d)).map(|c| c.pins.iter().map(|p| p.no).collect()).unwrap_or_default();
        if let Some(d) = self.devices.get_mut(&dev) {
            for p in pins {
                d.pin_names.insert(p, no.to_string());
            }
            for v in d.pin_names.values_mut() {
                *v = no.to_string();
            }
        }
    }

    pub fn pin_name(&self, dev: &Device, pin_no: u32) -> String {
        if let Some(n) = dev.pin_names.get(&pin_no) {
            return n.clone();
        }
        self.device_comp(dev)
            .and_then(|c| c.pin(pin_no))
            .map(|p| p.name.clone())
            .unwrap_or_else(|| format!("?{pin_no}"))
    }

    /// Next free device name for a letter code (smallest unused positive number).
    pub fn next_device_name(&self, letter: &str, hla: &str, loc: &str) -> String {
        let mut used = std::collections::BTreeSet::new();
        for d in self.devices.values() {
            if d.hla.eq_ignore_ascii_case(hla) && d.loc.eq_ignore_ascii_case(loc) && d.name.len() > letter.len() && d.name.is_char_boundary(letter.len()) && d.name[..letter.len()].eq_ignore_ascii_case(letter) {
                if let Some(rest) = d.name.get(letter.len()..) {
                    if let Ok(n) = rest.parse::<u32>() {
                        used.insert(n);
                    }
                }
            }
        }
        let mut n = 1;
        while used.contains(&n) {
            n += 1;
        }
        format!("{letter}{n}")
    }

    /// Next terminal number on a strip.
    pub fn next_terminal_no(&self, strip: &str) -> String {
        let mut max = 0;
        for d in self.devices.values() {
            if d.name == strip && self.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
                for v in d.pin_names.values() {
                    if let Ok(n) = v.parse::<u32>() {
                        max = max.max(n);
                    }
                }
            }
        }
        (max + 1).to_string()
    }

    /// Next terminal number on the strip `strip` in assignment `hla` / location `loc`
    /// (highest number used + 1).
    pub fn next_terminal_no_at(&self, strip: &str, hla: &str, loc: &str) -> String {
        let mut max = 0;
        for d in self.devices.values() {
            if d.name == strip && d.hla == hla && d.loc == loc && self.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
                for v in d.pin_names.values() {
                    if let Ok(n) = v.parse::<u32>() {
                        max = max.max(n);
                    }
                }
            }
        }
        (max + 1).to_string()
    }

    /// Add one more terminal to a strip (component already embedded); returns the new device.
    pub fn add_terminal(&mut self, comp: &str, version: u32, strip: &str, hla: &str, loc: &str) -> Option<Id> {
        let no = self.next_terminal_no_at(strip, hla, loc);
        let id = self.create_device(comp, version)?;
        let d = self.devices.get_mut(&id)?;
        d.name = strip.to_string();
        d.hla = hla.to_string();
        d.loc = loc.to_string();
        for v in d.pin_names.values_mut() {
            *v = no.clone();
        }
        Some(id)
    }

    /// Create a device from an embedded component; all gates start unplaced. An assembly
    /// component brings its parts along (devices under it, not placed).
    pub fn create_device(&mut self, comp_name: &str, version: u32) -> Option<Id> {
        let id = self.create_device_one(comp_name, version)?;
        self.create_assembly_parts(id, 0);
        Some(id)
    }

    fn create_device_one(&mut self, comp_name: &str, version: u32) -> Option<Id> {
        let comp = self.library.component(comp_name, version)?.clone();
        let id = self.alloc();
        let name = match comp.kind {
            // named by its signal (sig_auto) once connected or linked
            CompKind::SignalRef => String::new(),
            CompKind::Terminal => "X1".to_string(),
            CompKind::Device => self.next_device_name(&comp.letter_code, "", ""),
        };
        let mut dev = Device {
            id,
            name,
            hla: String::new(),
            loc: String::new(),
            component: comp.name.clone(),
            comp_version: comp.version,
            function: String::new(),
            attributes: BTreeMap::new(),
            pin_names: BTreeMap::new(),
            pin_signals: BTreeMap::new(),
            strip_order: None,
            hide_name: false,
            hide_hla: false,
            hide_loc: false,
            shown_attrs: BTreeSet::new(),
            attr_order: Vec::new(),
            option: String::new(),
            channels: BTreeMap::new(),
            plc_starts: BTreeMap::new(),
            sig_auto: comp.kind == CompKind::SignalRef,
            sig_link: None,
            parent: None,
            no_bom: false,
            origin: None,
        };
        if comp.kind == CompKind::Terminal {
            let t = self.next_terminal_no(&dev.name);
            for p in &comp.pins {
                dev.pin_names.insert(p.no, t.clone());
            }
        }
        self.devices.insert(id, dev);
        for g in &comp.gates {
            let gid = self.alloc();
            self.gates.insert(
                gid,
                GateInst { id: gid, device: id, gate_no: g.no, sheet: None, x: 0.0, y: 0.0, rot: 0, text_moves: Default::default(), texts: Default::default(), hidden: Default::default(), scale: 1.0, variant: false, text_turns: Default::default(), text_fmt: Default::default() },
            );
        }
        self.touch();
        Some(id)
    }

    pub fn device_gates(&self, dev: Id) -> Vec<&GateInst> {
        let mut v: Vec<&GateInst> = self.gates.values().filter(|g| g.device == dev).collect();
        v.sort_by_key(|g| g.gate_no);
        v
    }

    /// A copy of the project to keep as a template (G57): only the sheets in `keep` (all when
    /// `None`), with what is on them; devices drawn only on dropped sheets go. Revisions,
    /// change marks and frozen list data are left out (a project from the template starts
    /// unreleased and regenerates its lists), and so are templates nested in its library and
    /// frames no sheet uses.
    pub fn to_template(&self, keep: Option<&[Id]>) -> Project {
        let mut p = self.clone();
        if let Some(keep) = keep {
            let drop: Vec<Id> = p.sheets.iter().filter(|s| !keep.contains(&s.id)).map(|s| s.id).collect();
            let on_dropped: BTreeSet<Id> = p.gates.values().filter(|g| g.sheet.map(|s| drop.contains(&s)).unwrap_or(false)).map(|g| g.device).collect();
            for id in &drop {
                p.clear_sheet_content(*id);
            }
            p.sheets.retain(|s| !drop.contains(&s.id));
            for dev in on_dropped {
                if !p.gates.values().any(|g| g.device == dev && g.sheet.is_some()) {
                    p.delete_device(dev);
                }
            }
        }
        std::sync::Arc::make_mut(&mut p.revisions).clear();
        p.change_marks.clear();
        p.report_data.clear();
        std::sync::Arc::make_mut(&mut p.library).templates.clear();
        let used: BTreeSet<String> = p.sheets.iter().filter_map(|s| s.frame_name.clone()).chain([p.frame.name.clone()]).collect();
        std::sync::Arc::make_mut(&mut p.library).frames.retain(|f| used.contains(&f.name));
        p
    }

    /// The shapes and images of `sheet` in drawing order, bottom first: those behind the
    /// drawing, then those in front of it (U21). Images come before shapes of the same place
    /// (as they were drawn before layers existed).
    pub fn layer_order(&self, sheet: Id) -> Vec<(Layer, LayerItem)> {
        let mut v: Vec<(Layer, LayerItem)> = self.images.values().filter(|i| i.sheet == sheet).map(|i| (i.layer, LayerItem::Image(i.id))).collect();
        v.extend(self.shapes.values().filter(|s| s.sheet == sheet).map(|s| (s.layer, LayerItem::Shape(s.id))));
        v.sort_by_key(|(l, it)| (l.front, l.z, *it));
        v
    }

    fn layer_mut(&mut self, it: LayerItem) -> Option<&mut Layer> {
        match it {
            LayerItem::Image(id) => self.images.get_mut(&id).map(|i| &mut i.layer),
            LayerItem::Shape(id) => self.shapes.get_mut(&id).map(|s| &mut s.layer),
        }
    }

    /// Move shapes and images of `sheet` up or down its stack (U21). The drawing (wires,
    /// symbols, texts) is one place in that stack: Bring Forward from the top of the layer
    /// behind it puts an item in front of the drawing, Send Backward from the bottom of the
    /// front layer puts it behind. Returns whether anything moved.
    pub fn arrange(&mut self, sheet: Id, items: &[LayerItem], how: Arrange) -> bool {
        // the stack with the drawing as `None`
        let order = self.layer_order(sheet);
        let split = order.iter().position(|(l, _)| l.front).unwrap_or(order.len());
        let mut st: Vec<Option<LayerItem>> = order.iter().map(|(_, it)| Some(*it)).collect();
        st.insert(split, None);
        let before = st.clone();
        let sel = |x: &Option<LayerItem>| x.map(|it| items.contains(&it)).unwrap_or(false);
        match how {
            Arrange::ToFront => {
                let (mut moved, rest): (Vec<_>, Vec<_>) = st.into_iter().partition(sel);
                st = rest;
                st.append(&mut moved);
            }
            Arrange::ToBack => {
                let (mut moved, mut rest): (Vec<_>, Vec<_>) = st.into_iter().partition(sel);
                moved.append(&mut rest);
                st = moved;
            }
            Arrange::Forward => {
                for i in (0..st.len().saturating_sub(1)).rev() {
                    if sel(&st[i]) && !sel(&st[i + 1]) {
                        st.swap(i, i + 1);
                    }
                }
            }
            Arrange::Backward => {
                for i in 1..st.len() {
                    if sel(&st[i]) && !sel(&st[i - 1]) {
                        st.swap(i, i - 1);
                    }
                }
            }
        }
        if st == before {
            return false;
        }
        let split = st.iter().position(|x| x.is_none()).unwrap_or(st.len());
        for (i, x) in st.iter().enumerate() {
            if let Some(it) = x {
                let l = Layer { front: i > split, z: i as i32 - split as i32 };
                if let Some(m) = self.layer_mut(*it) {
                    *m = l;
                }
            }
        }
        self.touch();
        true
    }

    pub fn delete_device(&mut self, dev: Id) {
        let parent = self.devices.remove(&dev).and_then(|d| d.parent);
        self.gates.retain(|_, g| g.device != dev);
        // nothing may point at the device afterwards: its assembly parts move up to its own
        // parent, FROM references lose their link, wire numbers / orders, plate placements and
        // cable core ends that named it go
        for d in self.devices.values_mut() {
            if d.parent == Some(dev) {
                d.parent = parent;
                if parent.is_none() {
                    d.no_bom = false;
                }
            }
            if d.sig_link == Some(dev) {
                d.sig_link = None;
            }
        }
        self.wire_numbers.retain(|w| w.ends.iter().all(|e| e.0 != dev));
        self.wire_orders.retain(|o| o.pins.iter().all(|e| e.0 != dev));
        for pl in self.plates.iter_mut() {
            pl.placed.retain(|x| x.device != dev);
        }
        for c in self.cables.values_mut() {
            for core in c.cores.iter_mut() {
                if core.from.as_ref().map(|r| r.device == dev).unwrap_or(false) {
                    core.from = None;
                }
                if core.to.as_ref().map(|r| r.device == dev).unwrap_or(false) {
                    core.to = None;
                }
            }
        }
        self.touch();
    }

    /// Delete on a sheet (QT p. 19): the symbol leaves the sheet, the device stays in the
    /// project as "not placed" (yellow in the Devices tree) with its designation, component and
    /// attributes. Only a signal reference, which is nothing but its symbol, goes with it.
    /// The symbol's wires stay, with open ends or the gap closed by `reconnect` (G32).
    /// Returns the number of closed gaps and whether the device itself was removed.
    pub fn delete_symbol(&mut self, gid: Id, reconnect: bool) -> (usize, bool) {
        let Some(dev) = self.gates.get(&gid).map(|g| g.device) else { return (0, false) };
        let closed = self.unplace_gate(gid, reconnect);
        let is_ref = self.devices.get(&dev).and_then(|d| self.device_comp(d)).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
        if is_ref && self.gates.values().filter(|g| g.device == dev).all(|g| g.sheet.is_none()) {
            self.delete_device(dev);
            return (closed, true);
        }
        (closed, false)
    }

    /// Delete Forced (Devices tree): the device and every one of its symbols on every sheet.
    /// Its connection lines stay (open ends, or closed gaps with `reconnect`).
    pub fn delete_device_forced(&mut self, dev: Id, reconnect: bool) -> usize {
        let placed: Vec<Id> = self.gates.values().filter(|g| g.device == dev && g.sheet.is_some()).map(|g| g.id).collect();
        let mut closed = 0;
        for g in placed {
            closed += self.unplace_gate(g, reconnect);
        }
        self.delete_device(dev);
        closed
    }

    /// Devices Purge Unused Objects removes: none of their symbols is on a sheet and they are
    /// not marked "Don't purge if device is unused".
    pub fn unused_devices(&self) -> Vec<Id> {
        // used: a symbol on a sheet, or (an assembly) a used part under it
        let mut used: BTreeSet<Id> = self.gates.values().filter(|g| g.sheet.is_some()).map(|g| g.device).collect();
        let placed: Vec<Id> = used.iter().copied().collect();
        for mut id in placed {
            let mut hops = 0;
            while let Some(p) = self.devices.get(&id).and_then(|d| d.parent).filter(|p| self.devices.contains_key(p)) {
                if !used.insert(p) || hops > 64 {
                    break;
                }
                id = p;
                hops += 1;
            }
        }
        let keep = |v: &String| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "yes" | "true" | "y" | "ja");
        self.devices
            .values()
            .filter(|d| !used.contains(&d.id))
            .filter(|d| !d.attributes.get("Don't purge").map(keep).unwrap_or(false))
            .map(|d| d.id)
            .collect()
    }

    /// Purge Unused Objects: delete the unused devices; returns their designations.
    pub fn purge_unused(&mut self) -> Vec<String> {
        let ids = self.unused_devices();
        let mut names: Vec<String> = ids
            .iter()
            .filter_map(|i| self.devices.get(i))
            .map(|d| {
                let is_term = self.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false);
                match (is_term, d.pin_names.values().next()) {
                    (true, Some(no)) => format!("{}{}{}", self.designation(d), self.settings.sep_pin, no),
                    _ => self.designation(d),
                }
            })
            .collect();
        for d in ids {
            self.delete_device(d);
        }
        names.sort();
        names.dedup();
        names
    }

    // ── wires and nodes ──

    /// G39: switch a project option on or off. Off takes its devices, their symbols and the
    /// wires leading only to them (up to the first junction or foreign pin) out of the project;
    /// on puts them back. Returns (devices, wire segments) moved.
    pub fn set_option_active(&mut self, name: &str, active: bool) -> (usize, usize) {
        let Some(k) = self.options.iter().position(|o| o.name == name) else { return (0, 0) };
        if self.options[k].active == active {
            return (0, 0);
        }
        self.options[k].active = active;
        let moved = if active { self.unpark_option(k) } else { self.park_option(k) };
        self.touch();
        moved
    }

    fn park_option(&mut self, k: usize) -> (usize, usize) {
        let name = self.options[k].name.clone();
        let devs: BTreeSet<Id> = self.devices.values().filter(|d| d.option == name).map(|d| d.id).collect();
        if devs.is_empty() {
            return (0, 0);
        }
        let pins = crate::engine::pin_points(self);
        let live_pin = |sheet: Id, pos: [f32; 2]| pins.iter().any(|pp| !devs.contains(&pp.device) && pp.sheet == sheet && (pp.pos[0] - pos[0]).abs() < 0.05 && (pp.pos[1] - pos[1]).abs() < 0.05);
        let starts: BTreeSet<Id> = pins
            .iter()
            .filter(|pp| devs.contains(&pp.device) && !live_pin(pp.sheet, pp.pos))
            .filter_map(|pp| self.node_at(pp.sheet, pp.pos))
            .collect();
        let degree = |n: Id, wires: &BTreeMap<Id, Wire>| wires.values().filter(|w| w.a == n || w.b == n).count();
        // Each branch leaving an option pin runs over corners up to a live pin, a junction or a
        // dead end. A pin with two or more branches to live parts sits in the middle of a line
        // (A – option – B): those branches stay so that A and B keep their connection.
        let mut gone: BTreeSet<Id> = BTreeSet::new();
        for &n in &starts {
            let mut branches: Vec<(Vec<Id>, bool)> = vec![];
            for first in self.wires.values().filter(|w| w.a == n || w.b == n).map(|w| w.id).collect::<Vec<_>>() {
                let (mut cur, mut wid) = (n, first);
                let mut path = vec![];
                let live = loop {
                    if path.contains(&wid) {
                        break false;
                    }
                    path.push(wid);
                    let w = &self.wires[&wid];
                    let m = if w.a == cur { w.b } else { w.a };
                    let Some(mn) = self.nodes.get(&m) else { break false };
                    if live_pin(mn.sheet, [mn.x, mn.y]) {
                        break true;
                    }
                    if starts.contains(&m) {
                        break false;
                    }
                    match degree(m, &self.wires) {
                        1 => break false,
                        2 => {
                            let Some(next) = self.wires.values().find(|x| x.id != wid && (x.a == m || x.b == m)).map(|x| x.id) else { break false };
                            cur = m;
                            wid = next;
                        }
                        _ => break true,
                    }
                };
                branches.push((path, live));
            }
            let live_n = branches.iter().filter(|b| b.1).count();
            for (path, live) in branches {
                if !(live && live_n >= 2) {
                    gone.extend(path);
                }
            }
        }
        let mut parked = Parked::default();
        for wid in &gone {
            if let Some(w) = self.wires.remove(wid) {
                for nid in [w.a, w.b] {
                    if let Some(n) = self.nodes.get(&nid) {
                        if !parked.nodes.iter().any(|x| x.id == nid) {
                            parked.nodes.push(n.clone());
                        }
                    }
                }
                parked.wires.push(w);
            }
        }
        let used: BTreeSet<Id> = self.wires.values().flat_map(|w| [w.a, w.b]).collect();
        for n in &parked.nodes {
            if !used.contains(&n.id) {
                self.nodes.remove(&n.id);
            }
        }
        let gids: Vec<Id> = self.gates.values().filter(|g| devs.contains(&g.device)).map(|g| g.id).collect();
        for g in gids {
            parked.gates.extend(self.gates.remove(&g));
        }
        for d in &devs {
            parked.devices.extend(self.devices.remove(d));
        }
        let r = (parked.devices.len(), parked.wires.len());
        let into = &mut self.options[k].parked;
        into.devices.extend(parked.devices);
        into.gates.extend(parked.gates);
        into.wires.extend(parked.wires);
        into.nodes.extend(parked.nodes);
        r
    }

    /// Devices given an option that is switched off are taken out at once (G39).
    pub fn park_inactive_members(&mut self) -> usize {
        let mut n = 0;
        for k in 0..self.options.len() {
            let name = &self.options[k].name;
            if !self.options[k].active && self.devices.values().any(|d| d.option == *name) {
                n += self.park_option(k).0;
            }
        }
        if n > 0 {
            self.touch();
        }
        n
    }

    /// Rename an option, its members (live and parked) follow; delete puts parked contents back
    /// and makes the members always fitted.
    pub fn rename_option(&mut self, old: &str, new: &str) {
        for o in self.options.iter_mut().filter(|o| o.name == old) {
            o.name = new.to_string();
            for d in o.parked.devices.iter_mut() {
                d.option = new.to_string();
            }
        }
        for d in self.devices.values_mut().filter(|d| d.option == old) {
            d.option = new.to_string();
        }
        self.touch();
    }

    pub fn delete_option(&mut self, name: &str) {
        self.set_option_active(name, true);
        self.options.retain(|o| o.name != name);
        for d in self.devices.values_mut().filter(|d| d.option == name) {
            d.option.clear();
        }
        self.touch();
    }

    fn unpark_option(&mut self, k: usize) -> (usize, usize) {
        let mut parked = std::mem::take(&mut self.options[k].parked);
        // sheets deleted meanwhile: their lines are gone, the symbols come back unplaced
        let sheets: BTreeSet<Id> = self.sheets.iter().map(|s| s.id).collect();
        parked.nodes.retain(|n| sheets.contains(&n.sheet));
        let nodes_ok: BTreeSet<Id> = parked.nodes.iter().map(|n| n.id).chain(self.nodes.keys().copied()).collect();
        parked.wires.retain(|w| sheets.contains(&w.sheet) && nodes_ok.contains(&w.a) && nodes_ok.contains(&w.b));
        for g in parked.gates.iter_mut() {
            if g.sheet.map(|s| !sheets.contains(&s)).unwrap_or(false) {
                g.sheet = None;
            }
        }
        let r = (parked.devices.len(), parked.wires.len());
        for n in parked.nodes {
            if self.nodes.contains_key(&n.id) {
                continue;
            }
            // a junction merged away meanwhile: split the line running through it again
            let through = self.wires.values().find(|w| {
                w.sheet == n.sheet
                    && match (self.nodes.get(&w.a), self.nodes.get(&w.b)) {
                        (Some(a), Some(b)) => point_on_segment([n.x, n.y], [a.x, a.y], [b.x, b.y], 0.05),
                        _ => false,
                    }
            });
            let split = through.map(|w| w.id);
            let nid = n.id;
            self.nodes.insert(n.id, n);
            if let Some(wid) = split {
                let w = self.wires[&wid].clone();
                let id2 = self.alloc();
                self.wires.get_mut(&wid).unwrap().b = nid;
                self.wires.insert(id2, Wire { id: id2, a: nid, ..w });
            }
        }
        for w in parked.wires {
            self.wires.insert(w.id, w);
        }
        for g in parked.gates {
            self.gates.insert(g.id, g);
        }
        for d in parked.devices {
            self.devices.insert(d.id, d);
        }
        r
    }

    pub fn node_at(&self, sheet: Id, p: [f32; 2]) -> Option<Id> {
        let key = pin_key(sheet, p);
        self.nodes
            .values()
            .find(|n| pin_key(n.sheet, [n.x, n.y]) == key)
            .map(|n| n.id)
    }

    fn new_node(&mut self, sheet: Id, p: [f32; 2]) -> Id {
        let id = self.alloc();
        self.nodes.insert(id, Node { id, sheet, x: p[0], y: p[1] });
        id
    }

    /// Existing node at p, or split a wire passing through p (T-junction), or a new node.
    pub fn get_or_create_node(&mut self, sheet: Id, p: [f32; 2]) -> Id {
        if let Some(n) = self.node_at(sheet, p) {
            return n;
        }
        // L1: every wire the point lies on is split there, not only the first one found
        let split: Vec<Id> = self
            .wires
            .values()
            .filter(|w| w.sheet == sheet)
            .filter(|w| match (self.nodes.get(&w.a), self.nodes.get(&w.b)) {
                (Some(a), Some(b)) => point_on_segment(p, [a.x, a.y], [b.x, b.y], 0.05),
                _ => false,
            })
            .map(|w| w.id)
            .collect();
        let nid = self.new_node(sheet, p);
        for wid in split {
            let w = self.wires.get(&wid).cloned().unwrap();
            let id2 = self.alloc();
            self.wires.get_mut(&wid).unwrap().b = nid;
            self.wires.insert(id2, Wire { id: id2, a: nid, ..w });
        }
        nid
    }

    /// Add a polyline of wire segments; returns the created wire ids.
    pub fn add_wire_path(&mut self, sheet: Id, pts: &[[f32; 2]]) -> Vec<Id> {
        let mut out = vec![];
        for win in pts.windows(2) {
            if (win[0][0] - win[1][0]).abs() < 0.01 && (win[0][1] - win[1][1]).abs() < 0.01 {
                continue;
            }
            let a = self.get_or_create_node(sheet, win[0]);
            let b = self.get_or_create_node(sheet, win[1]);
            if a == b {
                continue;
            }
            // nodes strictly inside the new segment become junctions on it
            let inner: Vec<(f32, Id)> = self
                .nodes
                .values()
                .filter(|n| n.sheet == sheet && n.id != a && n.id != b)
                .filter(|n| point_on_segment([n.x, n.y], win[0], win[1], 0.05))
                .map(|n| (dist2([n.x, n.y], win[0]), n.id))
                .collect();
            let mut chain = vec![a];
            let mut inner = inner;
            inner.sort_by(|x, y| x.0.total_cmp(&y.0));
            chain.extend(inner.into_iter().map(|x| x.1));
            chain.push(b);
            for pair in chain.windows(2) {
                let id = self.alloc();
                self.wires.insert(
                    id,
                    Wire { id, sheet, a: pair[0], b: pair[1], color: String::new(), section: String::new() },
                );
                out.push(id);
            }
        }
        self.touch();
        out
    }

    /// After nodes moved (with a symbol), re-route every wire that became slanted between a
    /// moved node and a fixed node as an orthogonal Z: it leaves the pin in its original
    /// direction, jogs at a grid-snapped midpoint, and arrives at the fixed end.
    pub fn orthogonalize(&mut self, moved: &[(Id, [f32; 2])], grid: f32) {
        let moved_ids: std::collections::HashSet<Id> = moved.iter().map(|m| m.0).collect();
        let eps = 0.01;
        let pins = self.pin_keys();
        for (nid, old) in moved {
            let Some(n) = self.nodes.get(nid).cloned() else { continue };
            let p = [n.x, n.y];
            let touching: Vec<Wire> = self.wires.values().filter(|w| w.a == *nid || w.b == *nid).cloned().collect();
            for w in touching {
                let far_id = if w.a == *nid { w.b } else { w.a };
                if moved_ids.contains(&far_id) {
                    continue;
                }
                let Some(f) = self.nodes.get(&far_id).cloned() else { continue };
                let q = [f.x, f.y];
                if (p[0] - q[0]).abs() < eps || (p[1] - q[1]).abs() < eps {
                    continue;
                }
                let was_horizontal = (old[1] - q[1]).abs() < eps && (old[0] - q[0]).abs() >= eps;
                let was_vertical = (old[0] - q[0]).abs() < eps && (old[1] - q[1]).abs() >= eps;
                // Rubber band: when the far end is a free corner (not a pin, exactly one other
                // wire, running across this one), slide the corner so this wire keeps its
                // direction; the other wire just gets longer or shorter and stays straight.
                if (was_horizontal || was_vertical) && !pins.contains(&pin_key(f.sheet, q)) {
                    let others: Vec<&Wire> = self.wires.values().filter(|x| x.id != w.id && (x.a == far_id || x.b == far_id)).collect();
                    if others.len() == 1 {
                        let o = others[0];
                        let oo = if o.a == far_id { o.b } else { o.a };
                        if let Some(on) = self.nodes.get(&oo) {
                            let other_horizontal = (on.y - q[1]).abs() < eps;
                            let other_vertical = (on.x - q[0]).abs() < eps;
                            if (was_vertical && other_horizontal) || (was_horizontal && other_vertical) {
                                let fq = self.nodes.get_mut(&far_id).unwrap();
                                if was_vertical {
                                    fq.x = p[0];
                                } else {
                                    fq.y = p[1];
                                }
                                continue;
                            }
                        }
                    }
                }
                let pts: Vec<[f32; 2]> = if was_horizontal {
                    let mut mid = crate::geom::snap((p[0] + q[0]) / 2.0, grid);
                    if (mid - p[0]).abs() < eps || (mid - q[0]).abs() < eps {
                        mid = (p[0] + q[0]) / 2.0;
                    }
                    vec![p, [mid, p[1]], [mid, q[1]], q]
                } else {
                    let mut mid = crate::geom::snap((p[1] + q[1]) / 2.0, grid);
                    if (mid - p[1]).abs() < eps || (mid - q[1]).abs() < eps {
                        mid = (p[1] + q[1]) / 2.0;
                    }
                    vec![p, [p[0], mid], [q[0], mid], q]
                };
                self.wires.remove(&w.id);
                let sheet = w.sheet;
                let mut ids = vec![*nid];
                for bend in &pts[1..3] {
                    let id = self.alloc();
                    self.nodes.insert(id, Node { id, sheet, x: bend[0], y: bend[1] });
                    ids.push(id);
                }
                ids.push(far_id);
                for pair in ids.windows(2) {
                    let id = self.alloc();
                    self.wires.insert(id, Wire { id, a: pair[0], b: pair[1], ..w.clone() });
                }
            }
        }
        self.remove_zero_wires();
        self.touch();
    }

    /// The wires that go with a copy of `gates` on `sheet` (G30): every segment lying inside
    /// the box `lo`–`hi` around the symbols, plus every connection that joins only these
    /// symbols, wherever it runs. Lines leading out to other symbols stay behind.
    pub fn wires_for_copy(&self, sheet: Id, gates: &[Id], lo: [f32; 2], hi: [f32; 2]) -> Vec<Id> {
        let d = crate::engine::compute(self);
        let inside = |n: &Id| self.nodes.get(n).map(|n| n.x >= lo[0] - 0.01 && n.x <= hi[0] + 0.01 && n.y >= lo[1] - 0.01 && n.y <= hi[1] + 0.01).unwrap_or(false);
        let mut out: Vec<Id> = self.wires.values().filter(|w| w.sheet == sheet && inside(&w.a) && inside(&w.b)).map(|w| w.id).collect();
        for wn in &d.wirenets {
            let own = wn.pins.len() >= 2 && wn.pins.iter().all(|&i| gates.contains(&d.pins[i].gate));
            if own {
                out.extend(wn.wires.iter().filter(|w| self.wires.get(w).map(|w| w.sheet == sheet).unwrap_or(false)));
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Take a symbol off its sheet. With `reconnect`, a symbol sitting in a connection leaves
    /// no gap (G32): two of its connection points on one line, each with a single wire
    /// leading away from the other, are joined by a new wire when both wires carry the same
    /// colour and cross-section. Returns how many gaps were closed.
    pub fn unplace_gate(&mut self, gid: Id, reconnect: bool) -> usize {
        let Some(sheet) = self.gates.get(&gid).and_then(|g| g.sheet) else { return 0 };
        let pins: Vec<[f32; 2]> = crate::engine::pin_points(self).into_iter().filter(|pp| pp.gate == gid).map(|pp| pp.pos).collect();
        // other symbols' connection points: a pin shared with another symbol is not a free end
        let others: std::collections::HashSet<(Id, i64, i64)> = crate::engine::pin_points(self)
            .into_iter()
            .filter(|pp| pp.gate != gid && pp.sheet == sheet)
            .map(|pp| pin_key(sheet, pp.pos))
            .collect();
        if let Some(g) = self.gates.get_mut(&gid) {
            g.sheet = None;
        }
        self.touch();
        if !reconnect {
            return 0;
        }
        // each connection point with exactly one wire: (pin position, node, its wire, far end)
        let mut ends: Vec<([f32; 2], Id, Wire, [f32; 2])> = vec![];
        for p in &pins {
            if others.contains(&pin_key(sheet, *p)) {
                continue;
            }
            let Some(n) = self.node_at(sheet, *p) else { continue };
            let ws: Vec<&Wire> = self.wires.values().filter(|w| w.a == n || w.b == n).collect();
            if ws.len() != 1 {
                continue;
            }
            let w = ws[0].clone();
            let far = self.nodes.get(if w.a == n { &w.b } else { &w.a }).map(|f| [f.x, f.y]);
            if let Some(far) = far {
                ends.push((*p, n, w, far));
            }
        }
        let eps = 0.01;
        let mut used = vec![false; ends.len()];
        let mut closed = 0;
        for i in 0..ends.len() {
            if used[i] {
                continue;
            }
            // nearest partner on the same line whose wire leads the other way
            let mut best: Option<(usize, f32)> = None;
            for j in 0..ends.len() {
                if i == j || used[j] {
                    continue;
                }
                let (pa, pb) = (ends[i].0, ends[j].0);
                let vertical = (pa[0] - pb[0]).abs() < eps;
                let horizontal = (pa[1] - pb[1]).abs() < eps;
                if !vertical && !horizontal {
                    continue;
                }
                let k = if vertical { 1 } else { 0 };
                let dir = (pb[k] - pa[k]).signum();
                // each wire must run away from the partner
                let away_a = (ends[i].3[k] - pa[k]) * dir < -eps && (ends[i].3[1 - k] - pa[1 - k]).abs() < eps;
                let away_b = (ends[j].3[k] - pb[k]) * -dir < -eps && (ends[j].3[1 - k] - pb[1 - k]).abs() < eps;
                let same_data = ends[i].2.color == ends[j].2.color && ends[i].2.section == ends[j].2.section;
                if away_a && away_b && same_data {
                    let d = dist2(pa, pb);
                    if best.map(|b| d < b.1).unwrap_or(true) {
                        best = Some((j, d));
                    }
                }
            }
            if let Some((j, _)) = best {
                used[i] = true;
                used[j] = true;
                let w = ends[i].2.clone();
                let id = self.alloc();
                self.wires.insert(id, Wire { id, sheet, a: ends[i].1, b: ends[j].1, ..w });
                closed += 1;
            }
        }
        if closed > 0 {
            self.touch();
        }
        closed
    }

    /// Connect a placed symbol to wires its connection points land on: a wire passing
    /// through a pin is split there, and the piece of wire left between two pins of this
    /// same symbol is removed, so the symbol ends up in series in the wire.
    pub fn insert_into_wires(&mut self, gid: Id) {
        if !self.settings.insert_into_wire {
            return;
        }
        let Some(sheet) = self.gates.get(&gid).and_then(|g| g.sheet) else { return };
        let pins: Vec<[f32; 2]> = crate::engine::pin_points(self).into_iter().filter(|pp| pp.gate == gid).map(|pp| pp.pos).collect();
        if pins.is_empty() {
            return;
        }
        let mut changed = false;
        for p in &pins {
            if self.node_at(sheet, *p).is_some() {
                continue;
            }
            let on_wire = self.wires.values().any(|w| {
                w.sheet == sheet
                    && match (self.nodes.get(&w.a), self.nodes.get(&w.b)) {
                        (Some(a), Some(b)) => point_on_segment(*p, [a.x, a.y], [b.x, b.y], 0.05),
                        _ => false,
                    }
            });
            if on_wire {
                self.get_or_create_node(sheet, *p);
                changed = true;
            }
        }
        // wires running from one pin of this symbol to another would short it out: straight,
        // or (L1) over bend points that join nothing else
        let keys: std::collections::HashSet<(Id, i64, i64)> = pins.iter().map(|p| pin_key(sheet, *p)).collect();
        let all_pins = self.pin_keys();
        let key_of = |n: &Node| pin_key(sheet, [n.x, n.y]);
        let mut at: HashMap<Id, Vec<Id>> = HashMap::new();
        for w in self.wires.values().filter(|w| w.sheet == sheet) {
            at.entry(w.a).or_default().push(w.id);
            at.entry(w.b).or_default().push(w.id);
        }
        let mut inside: Vec<Id> = vec![];
        for (&start, ws) in &at {
            let Some(n0) = self.nodes.get(&start) else { continue };
            if !keys.contains(&key_of(n0)) {
                continue;
            }
            for &w0 in ws {
                let (mut path, mut cur, mut via) = (vec![w0], start, w0);
                loop {
                    let Some(w) = self.wires.get(&via) else { break };
                    let next = if w.a == cur { w.b } else { w.a };
                    let Some(nn) = self.nodes.get(&next) else { break };
                    let k = key_of(nn);
                    if keys.contains(&k) {
                        if next != start {
                            inside.extend(path.iter().copied());
                        }
                        break;
                    }
                    // a bend point only: two wires and no pin of anything
                    let on = at.get(&next).map(|v| v.as_slice()).unwrap_or(&[]);
                    if on.len() != 2 || all_pins.contains(&k) || path.len() > 64 {
                        break;
                    }
                    via = if on[0] == via { on[1] } else { on[0] };
                    cur = next;
                    path.push(via);
                }
            }
        }
        inside.sort();
        inside.dedup();
        if changed || !inside.is_empty() {
            for w in inside {
                self.wires.remove(&w);
            }
            let used: std::collections::HashSet<Id> = self.wires.values().flat_map(|w| [w.a, w.b]).collect();
            self.nodes.retain(|id, _| used.contains(id));
            self.touch();
        }
    }

    /// Layout problems on a sheet that must never be created: wires lying on top of each
    /// other (same line, overlapping stretch) and connection points of two different symbols
    /// on the same spot.
    pub fn conflicts(&self, sheet: Id) -> usize {
        let eps = 0.01;
        let segs: Vec<([f32; 2], [f32; 2])> = self
            .wires
            .values()
            .filter(|w| w.sheet == sheet)
            .filter_map(|w| Some(([self.nodes.get(&w.a)?.x, self.nodes.get(&w.a)?.y], [self.nodes.get(&w.b)?.x, self.nodes.get(&w.b)?.y])))
            .collect();
        let mut n = 0;
        for i in 0..segs.len() {
            let (a1, b1) = segs[i];
            let h1 = (a1[1] - b1[1]).abs() < eps;
            let v1 = (a1[0] - b1[0]).abs() < eps;
            for (a2, b2) in segs.iter().skip(i + 1) {
                let h2 = (a2[1] - b2[1]).abs() < eps;
                let v2 = (a2[0] - b2[0]).abs() < eps;
                let overlap = if h1 && h2 && !v1 && !v2 && (a1[1] - a2[1]).abs() < eps {
                    a1[0].max(b1[0]).min(a2[0].max(b2[0])) - a1[0].min(b1[0]).max(a2[0].min(b2[0]))
                } else if v1 && v2 && !h1 && !h2 && (a1[0] - a2[0]).abs() < eps {
                    a1[1].max(b1[1]).min(a2[1].max(b2[1])) - a1[1].min(b1[1]).max(a2[1].min(b2[1]))
                } else {
                    0.0
                };
                if overlap > eps {
                    n += 1;
                }
            }
        }
        let mut at: std::collections::HashMap<(Id, i64, i64), std::collections::HashSet<Id>> = Default::default();
        for pp in crate::engine::pin_points(self).into_iter().filter(|pp| pp.sheet == sheet) {
            at.entry(pin_key(sheet, pp.pos)).or_default().insert(pp.gate);
        }
        n + at.values().filter(|g| g.len() > 1).count()
    }

    /// Insert → Autoconnect: connect free pins inside an area that face each other straight up/down
    /// (vertical) and/or straight across (horizontal). Pins of the same symbol are never joined,
    /// a pair with another pin between them is skipped, and no wire may end up on another.
    /// Batch connection: add each path as a connection unless it runs through a symbol or
    /// joins signals that were apart. Returns (made, skipped).
    pub fn add_batch_wires(&mut self, sheet: Id, paths: &[Vec<[f32; 2]>], color: &str, section: &str) -> (usize, usize) {
        let (mut made, mut skipped) = (0, 0);
        for path in paths.iter().filter(|p| p.len() >= 2) {
            if path.windows(2).any(|l| self.symbol_in_way(sheet, l[0], l[1]).is_some()) {
                skipped += 1;
                continue;
            }
            let before = self.conflicts(sheet);
            let snapshot = (self.wires.clone(), self.nodes.clone(), self.next_id);
            let ids = self.add_wire_path(sheet, path);
            if self.conflicts(sheet) > before {
                self.wires = snapshot.0;
                self.nodes = snapshot.1;
                self.next_id = snapshot.2;
                skipped += 1;
            } else {
                for id in ids {
                    if let Some(w) = self.wires.get_mut(&id) {
                        w.color = color.to_string();
                        w.section = section.to_string();
                    }
                }
                made += 1;
            }
        }
        self.touch();
        (made, skipped)
    }

    /// Whether the current sheet has at least one valid pair for this route direction.
    /// Menu gates and the handler share the same pair finder (G83).
    pub fn has_autoconnect_candidates(&self, sheet: Id, vertical: bool, horizontal: bool) -> bool {
        !self.autoconnect_pairs(sheet, None, vertical, horizontal).is_empty()
    }

    fn autoconnect_pairs(
        &self,
        sheet: Id,
        area: Option<([f32; 2], [f32; 2])>,
        vertical: bool,
        horizontal: bool,
    ) -> Vec<([f32; 2], [f32; 2])> {
        let all: Vec<crate::engine::PinPoint> = crate::engine::pin_points(self).into_iter().filter(|p| p.sheet == sheet).collect();
        let free: Vec<&crate::engine::PinPoint> = all
            .iter()
            .filter(|p| {
                area.map(|(lo, hi)| {
                    p.pos[0] >= lo[0] - 0.01 && p.pos[0] <= hi[0] + 0.01 && p.pos[1] >= lo[1] - 0.01 && p.pos[1] <= hi[1] + 0.01
                }).unwrap_or(true)
            })
            .filter(|p| self.node_at(sheet, p.pos).is_none())
            .collect();
        let mut pairs: Vec<([f32; 2], [f32; 2])> = vec![];
        for (on, axis) in [(vertical, 0usize), (horizontal, 1usize)] {
            if !on {
                continue;
            }
            let other = 1 - axis;
            let mut lines: std::collections::BTreeMap<i64, Vec<&crate::engine::PinPoint>> = Default::default();
            for p in &free {
                lines.entry((p.pos[axis] * 20.0).round() as i64).or_default().push(p);
            }
            for list in lines.values_mut() {
                list.sort_by(|x, y| x.pos[other].total_cmp(&y.pos[other]));
                for w in list.windows(2) {
                    let (p, q) = (w[0], w[1]);
                    if p.gate == q.gate {
                        continue;
                    }
                    let blocked = all.iter().any(|o| {
                        (o.pos[axis] - p.pos[axis]).abs() < 0.05 && o.pos[other] > p.pos[other] + 0.05 && o.pos[other] < q.pos[other] - 0.05
                    });
                    if !blocked {
                        pairs.push((p.pos, q.pos));
                    }
                }
            }
        }
        pairs
    }

    pub fn autoconnect(&mut self, sheet: Id, a: [f32; 2], b: [f32; 2], vertical: bool, horizontal: bool) -> usize {
        let lo = [a[0].min(b[0]), a[1].min(b[1])];
        let hi = [a[0].max(b[0]), a[1].max(b[1])];
        let pairs = self.autoconnect_pairs(sheet, Some((lo, hi)), vertical, horizontal);
        let mut made = 0;
        for (p, q) in pairs {
            let before = self.conflicts(sheet);
            let snapshot = (self.wires.clone(), self.nodes.clone(), self.next_id);
            self.add_wire_path(sheet, &[p, q]);
            if self.conflicts(sheet) > before {
                self.wires = snapshot.0;
                self.nodes = snapshot.1;
                self.next_id = snapshot.2;
            } else {
                made += 1;
            }
        }
        self.touch();
        made
    }

    /// Remove the connection lines attached to the pins of these symbols.
    ///
    /// Signal names in Ohmline are normally derived from the potential.  Keep Signals turns
    /// the name on each affected selected pin into an explicit assignment before that
    /// potential can disappear; Delete Signals removes only those selected assignments.
    /// Other pins and references on the remaining schematic connections are not cleared.
    pub fn unconnect_with_mode(&mut self, gates: &[Id], mode: UnconnectMode) -> usize {
        let pins: Vec<crate::engine::PinPoint> = crate::engine::pin_points(self).into_iter().filter(|p| gates.contains(&p.gate)).collect();
        if pins.is_empty() {
            return 0;
        }
        let before = crate::engine::compute(self);
        let selected: BTreeSet<(Id, u32)> = pins.iter().map(|p| (p.device, p.pin_no)).collect();
        let mut affected_potentials = BTreeSet::new();
        for (index, pp) in before.pins.iter().enumerate() {
            if !selected.contains(&(pp.device, pp.pin_no)) || !before.pin_connected.get(index).copied().unwrap_or(false) {
                continue;
            }
            let potential = &before.potentials[before.pot_of_pin[index]];
            if potential.user && !potential.signal.is_empty() {
                affected_potentials.insert(before.pot_of_pin[index]);
            }
        }
        let mut members: BTreeMap<usize, BTreeSet<(Id, u32)>> = BTreeMap::new();
        let mut retained: BTreeMap<(Id, u32), String> = BTreeMap::new();
        let mut affected = BTreeSet::new();
        let mut refs_to_clear = BTreeSet::new();
        for (index, pp) in before.pins.iter().enumerate() {
            let potential_index = before.pot_of_pin[index];
            if !affected_potentials.contains(&potential_index) {
                continue;
            }
            let key = (pp.device, pp.pin_no);
            members.entry(potential_index).or_default().insert(key);
            if !selected.contains(&key) {
                continue;
            }
            affected.insert(key);
            retained.insert(key, before.potentials[potential_index].signal.clone());
            let is_ref = self.devices.get(&pp.device).and_then(|d| self.device_comp(d)).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
            if is_ref {
                refs_to_clear.insert(pp.device);
            }
        }

        let mut n = 0;
        for pp in &pins {
            if let Some(node) = self.node_at(pp.sheet, pp.pos) {
                let ws: Vec<Id> = self.wires.values().filter(|w| w.a == node || w.b == node).map(|w| w.id).collect();
                for w in ws {
                    self.delete_wire(w);
                    n += 1;
                }
            }
        }
        // A name held only by an assignment on a selected pin moves to ONE remaining pin of the
        // potential, so the remaining wires keep it. It is never copied to every pin: hidden
        // copies would join pins across the project with no wire between them.
        let is_ref = |p: &Self, d: &Id| p.devices.get(d).and_then(|d| p.device_comp(d)).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
        let mut moves: Vec<((Id, u32), String)> = vec![];
        for (potential_index, potential_members) in &members {
            let signal = &before.potentials[*potential_index].signal;
            let held_by_selected = potential_members.iter().any(|(d, pin)| selected.contains(&(*d, *pin)) && self.devices.get(d).and_then(|d| d.pin_signals.get(pin)) == Some(signal));
            let named_elsewhere = potential_members.iter().any(|(d, pin)| !selected.contains(&(*d, *pin)) && (is_ref(self, d) || self.devices.get(d).and_then(|d| d.pin_signals.get(pin)).is_some()));
            if held_by_selected && !named_elsewhere {
                if let Some(target) = potential_members.iter().find(|(d, pin)| !selected.contains(&(*d, *pin)) && !is_ref(self, d)) {
                    moves.push((*target, signal.clone()));
                }
            }
        }
        // Delete Signals also clears a name kept earlier on a selected pin, even when no
        // connection line is left to remove (otherwise that assignment could never go).
        let mut cleared = 0;
        if mode == UnconnectMode::DeleteSignals {
            for (device, pin) in &selected {
                if let Some(d) = self.devices.get_mut(device) {
                    if d.pin_signals.remove(pin).is_some() {
                        cleared += 1;
                    }
                }
            }
        }
        // Direct pin-on-pin contact is not a graphical connection this command can remove.
        if n == 0 {
            return cleared;
        }
        for ((device, pin), signal) in moves {
            if let Some(d) = self.devices.get_mut(&device) {
                d.pin_signals.entry(pin).or_insert(signal);
            }
        }

        match mode {
            UnconnectMode::KeepSignals => {
                for ((device, pin), signal) in retained {
                    let is_ref = self.devices.get(&device).and_then(|d| self.device_comp(d)).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
                    // A reference's designation is already its persisted signal assignment.
                    if !is_ref {
                        if let Some(d) = self.devices.get_mut(&device) {
                            d.pin_signals.entry(pin).or_insert(signal);
                        }
                    }
                }
            }
            UnconnectMode::DeleteSignals => {
                for (device, pin) in affected {
                    let is_ref = self.devices.get(&device).and_then(|d| self.device_comp(d)).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
                    if !is_ref {
                        if let Some(d) = self.devices.get_mut(&device) {
                            d.pin_signals.remove(&pin);
                        }
                    }
                }
                // A reference can have several placements.  Clear its device-level name only
                // when none of its pins remains physically connected; otherwise the remaining
                // schematic connection must keep the reference and its signal.
                let after = crate::engine::compute(self);
                for device in refs_to_clear {
                    let still_connected = after.pins.iter().enumerate().any(|(index, pp)| pp.device == device && after.pin_connected.get(index).copied().unwrap_or(false));
                    if !still_connected {
                        if let Some(d) = self.devices.get_mut(&device) {
                            d.name.clear();
                            d.sig_link = None;
                            // Do not let automatic reference synchronization recreate the
                            // assignment that Delete Signals just removed.
                            d.sig_auto = false;
                        }
                    }
                }
            }
        }
        self.touch();
        n
    }

    /// Sheet positions of every placed pin, rounded (for "is this node on a pin?").
    pub fn pin_keys(&self) -> std::collections::HashSet<(Id, i64, i64)> {
        crate::engine::pin_points(self).iter().map(|pp| pin_key(pp.sheet, pp.pos)).collect()
    }

    /// U8: join wire segments that continue each other in a straight line into one wire, so a
    /// connection drawn with several clicks selects and moves as one entity. A joint is only
    /// removed where exactly two wires meet, both run in the same direction, no pin (device)
    /// sits on it and both carry the same number, colour and cross-section.
    pub fn merge_collinear(&mut self, sheet: Id) -> usize {
        let pins = self.pin_keys();
        let eps = 0.01;
        let mut merged = 0;
        loop {
            let mut ends: std::collections::HashMap<Id, Vec<Id>> = Default::default();
            for w in self.wires.values().filter(|w| w.sheet == sheet) {
                ends.entry(w.a).or_default().push(w.id);
                ends.entry(w.b).or_default().push(w.id);
            }
            let mut ids: Vec<&Id> = ends.keys().collect();
            ids.sort();
            let joint = ids.into_iter().find_map(|nid| {
                let ws = &ends[nid];
                if ws.len() != 2 {
                    return None;
                }
                let n = self.nodes.get(nid)?;
                if pins.contains(&pin_key(sheet, [n.x, n.y])) {
                    return None;
                }
                let (w1, w2) = (self.wires.get(&ws[0])?, self.wires.get(&ws[1])?);
                if w1.color != w2.color || w1.section != w2.section {
                    return None;
                }
                let far = |w: &Wire| if w.a == *nid { w.b } else { w.a };
                let (f1, f2) = (self.nodes.get(&far(w1))?, self.nodes.get(&far(w2))?);
                if f1.id == f2.id {
                    return None;
                }
                let horiz = (f1.y - n.y).abs() < eps && (f2.y - n.y).abs() < eps;
                let vert = (f1.x - n.x).abs() < eps && (f2.x - n.x).abs() < eps;
                // the joint must lie between the two far ends, not fold back
                let between = (f1.x - n.x) * (f2.x - n.x) + (f1.y - n.y) * (f2.y - n.y) < 0.0;
                ((horiz || vert) && between).then_some((*nid, w1.id, w2.id, f2.id))
            });
            let Some((nid, keep, drop, far2)) = joint else { break };
            self.wires.remove(&drop);
            if let Some(w) = self.wires.get_mut(&keep) {
                if w.a == nid {
                    w.a = far2;
                } else {
                    w.b = far2;
                }
            }
            self.nodes.remove(&nid);
            merged += 1;
        }
        if merged > 0 {
            self.touch();
        }
        merged
    }

    /// Wires on `sheet` with an open end (a node no other wire and no pin touches) inside
    /// the rectangle `lo`..`hi` (U10).
    pub fn wires_with_open_end_in(&self, sheet: Id, lo: [f32; 2], hi: [f32; 2]) -> Vec<Id> {
        let pins = self.pin_keys();
        let mut deg: std::collections::HashMap<Id, usize> = Default::default();
        for w in self.wires.values().filter(|w| w.sheet == sheet) {
            *deg.entry(w.a).or_default() += 1;
            *deg.entry(w.b).or_default() += 1;
        }
        let open_in = |nid: &Id| {
            deg.get(nid) == Some(&1)
                && self.nodes.get(nid).is_some_and(|n| {
                    n.x >= lo[0] - 0.01 && n.x <= hi[0] + 0.01 && n.y >= lo[1] - 0.01 && n.y <= hi[1] + 0.01 && !pins.contains(&pin_key(sheet, [n.x, n.y]))
                })
        };
        let mut out: Vec<Id> = self.wires.values().filter(|w| w.sheet == sheet && (open_in(&w.a) || open_in(&w.b))).map(|w| w.id).collect();
        out.sort();
        out
    }

    /// Drop wires that shrank to nothing, joining their two nodes into one.
    pub fn remove_zero_wires(&mut self) {
        loop {
            let zero = self.wires.values().find(|w| match (self.nodes.get(&w.a), self.nodes.get(&w.b)) {
                (Some(a), Some(b)) => (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01,
                _ => true,
            });
            let Some(w) = zero.cloned() else { break };
            self.wires.remove(&w.id);
            if w.a != w.b && self.nodes.contains_key(&w.a) {
                for x in self.wires.values_mut() {
                    if x.a == w.b {
                        x.a = w.a;
                    }
                    if x.b == w.b {
                        x.b = w.a;
                    }
                }
                self.nodes.remove(&w.b);
            }
        }
        // wires that now join a node to itself, and nodes left without wires
        self.wires.retain(|_, w| w.a != w.b);
        let used: std::collections::HashSet<Id> = self.wires.values().flat_map(|w| [w.a, w.b]).collect();
        self.nodes.retain(|id, _| used.contains(id));
    }

    /// Drag one wire segment sideways by `delta` (horizontal segments only move up/down,
    /// vertical ones only left/right). An end that is free (a corner) moves with the segment
    /// and its crossing wire stretches; an end held by a pin, a junction or a straight
    /// continuation stays where it is and gets a short right-angled jog to the moved segment.
    pub fn drag_segment(&mut self, wid: Id, delta: [f32; 2]) {
        let Some(w) = self.wires.get(&wid).cloned() else { return };
        let (Some(a), Some(b)) = (self.nodes.get(&w.a).cloned(), self.nodes.get(&w.b).cloned()) else { return };
        let eps = 0.01;
        let horizontal = (a.y - b.y).abs() < eps;
        let vertical = (a.x - b.x).abs() < eps;
        let d = if horizontal && !vertical {
            [0.0, delta[1]]
        } else if vertical && !horizontal {
            [delta[0], 0.0]
        } else {
            delta
        };
        if d[0].abs() < eps && d[1].abs() < eps {
            return;
        }
        let pins = self.pin_keys();
        for (end, end_node) in [(0, &a), (1, &b)] {
            let others: Vec<Wire> = self.wires.values().filter(|x| x.id != wid && (x.a == end_node.id || x.b == end_node.id)).cloned().collect();
            let on_pin = pins.contains(&pin_key(end_node.sheet, [end_node.x, end_node.y]));
            // a free end: every other wire there runs along the drag direction (a corner, or a
            // T-junction on a line crossing the segment), so the end slides along that line
            let free = !on_pin
                && !others.is_empty()
                && others.iter().all(|o| {
                    let far = if o.a == end_node.id { o.b } else { o.a };
                    self.nodes.get(&far).map(|f| if horizontal { (f.x - end_node.x).abs() < eps } else if vertical { (f.y - end_node.y).abs() < eps } else { false }).unwrap_or(false)
                });
            let np = [end_node.x + d[0], end_node.y + d[1]];
            if free || (others.is_empty() && !on_pin) {
                let n = self.nodes.get_mut(&end_node.id).unwrap();
                n.x = np[0];
                n.y = np[1];
            } else {
                // keep the end, add a jog
                let nid = self.alloc();
                self.nodes.insert(nid, Node { id: nid, sheet: w.sheet, x: np[0], y: np[1] });
                let wm = self.wires.get_mut(&wid).unwrap();
                if end == 0 {
                    wm.a = nid;
                } else {
                    wm.b = nid;
                }
                let jid = self.alloc();
                self.wires.insert(jid, Wire { id: jid, a: end_node.id, b: nid, ..w.clone() });
            }
        }
        self.remove_zero_wires();
        self.touch();
    }

    /// Move a wire node (junction dot, bend or open end) to `to`; its wires stay orthogonal.
    pub fn move_node(&mut self, nid: Id, to: [f32; 2], grid: f32) {
        let Some(n) = self.nodes.get_mut(&nid) else { return };
        let old = [n.x, n.y];
        n.x = to[0];
        n.y = to[1];
        self.orthogonalize(&[(nid, old)], grid);
    }

    /// Move a selection of symbols, wires, free texts and fields on `sheet` together by `delta`
    /// (G56). Wires whose two endpoints both move keep their exact shape; wires leading out to
    /// unselected nodes stay connected and re-route orthogonally. Returns false and restores
    /// the sheet if the move creates layout conflicts.
    pub fn move_selection(&mut self, sheet: Id, gates: &[Id], wires: &[Id], texts: &[Id], fields: &[Id], delta: [f32; 2], grid: f32) -> bool {
        self.move_selection_with_images(sheet, gates, wires, texts, fields, &[], delta, grid)
    }

    pub fn move_selection_with_images(
        &mut self,
        sheet: Id,
        gates: &[Id],
        wires: &[Id],
        texts: &[Id],
        fields: &[Id],
        images: &[Id],
        delta: [f32; 2],
        grid: f32,
    ) -> bool {
        if delta[0].abs() < 1e-5 && delta[1].abs() < 1e-5 {
            return true;
        }
        let before = (
            self.gates.clone(),
            self.nodes.clone(),
            self.wires.clone(),
            self.texts.clone(),
            self.fields.clone(),
            self.images.clone(),
            self.next_id,
        );
        let before_conflicts = self.conflicts(sheet);
        // a field's name text moves with its field (unless it is moved itself already)
        let mut texts: Vec<Id> = texts.to_vec();
        for t in self.texts.values().filter(|t| t.field.map(|f| fields.contains(&f)).unwrap_or(false)) {
            if !texts.contains(&t.id) {
                texts.push(t.id);
            }
        }
        let texts = texts.as_slice();

        let gate_set: std::collections::HashSet<Id> = gates.iter().copied().filter(|id| self.gates.get(id).map(|g| g.sheet == Some(sheet)).unwrap_or(false)).collect();
        let mut moving_nodes: std::collections::BTreeMap<Id, [f32; 2]> = std::collections::BTreeMap::new();

        // 1. Nodes attached to pins of moved gates
        for pp in crate::engine::pin_points(self) {
            if pp.sheet == sheet && gate_set.contains(&pp.gate) {
                if let Some(nid) = self.node_at(sheet, pp.pos) {
                    if let Some(n) = self.nodes.get(&nid) {
                        moving_nodes.insert(nid, [n.x, n.y]);
                    }
                }
            }
        }
        // 2. Endpoints of explicitly selected wires, except nodes pinned to unselected gates
        let unmoved_pins: std::collections::HashSet<(Id, i64, i64)> = crate::engine::pin_points(self)
            .into_iter()
            .filter(|pp| pp.sheet == sheet && !gate_set.contains(&pp.gate))
            .map(|pp| pin_key(sheet, pp.pos))
            .collect();
        for wid in wires {
            let Some(w) = self.wires.get(wid) else { continue };
            if w.sheet != sheet {
                continue;
            }
            for nid in [w.a, w.b] {
                if let Some(n) = self.nodes.get(&nid) {
                    if !unmoved_pins.contains(&pin_key(sheet, [n.x, n.y])) {
                        moving_nodes.entry(nid).or_insert([n.x, n.y]);
                    }
                }
            }
        }
        // 3. Free bends/nodes belonging to wire nets connected exclusively to moved gates
        if gate_set.len() >= 2 {
            let d = crate::engine::compute(self);
            for wn in &d.wirenets {
                let own = !wn.pins.is_empty() && wn.pins.iter().all(|&i| gate_set.contains(&d.pins[i].gate));
                if own {
                    for wid in &wn.wires {
                        if let Some(w) = self.wires.get(wid) {
                            if w.sheet == sheet {
                                for nid in [w.a, w.b] {
                                    if let Some(n) = self.nodes.get(&nid) {
                                        moving_nodes.entry(nid).or_insert([n.x, n.y]);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        for gid in &gate_set {
            if let Some(g) = self.gates.get_mut(gid) {
                g.x += delta[0];
                g.y += delta[1];
            }
        }
        let moved_list: Vec<(Id, [f32; 2])> = moving_nodes.iter().map(|(id, p)| (*id, *p)).collect();
        for (nid, old) in &moved_list {
            if let Some(n) = self.nodes.get_mut(nid) {
                n.x = old[0] + delta[0];
                n.y = old[1] + delta[1];
            }
        }
        for tid in texts {
            if let Some(t) = self.texts.get_mut(tid) {
                if t.sheet == sheet {
                    t.x += delta[0];
                    t.y += delta[1];
                }
            }
        }
        for fid in fields {
            if let Some(f) = self.fields.get_mut(fid) {
                if f.sheet == sheet {
                    f.lo[0] += delta[0];
                    f.lo[1] += delta[1];
                    f.hi[0] += delta[0];
                    f.hi[1] += delta[1];
                }
            }
        }
        for iid in images {
            if let Some(im) = self.images.get_mut(iid) {
                if im.sheet == sheet {
                    im.x += delta[0];
                    im.y += delta[1];
                }
            }
        }
        if !moved_list.is_empty() {
            self.orthogonalize(&moved_list, grid);
        }
        for gid in &gate_set {
            self.insert_into_wires(*gid);
        }
        if self.conflicts(sheet) > before_conflicts {
            self.gates = before.0;
            self.nodes = before.1;
            self.wires = before.2;
            self.texts = before.3;
            self.fields = before.4;
            self.images = before.5;
            self.next_id = before.6;
            return false;
        }
        self.touch();
        true
    }

    /// PowerPoint-style alignment / distribution of selected placed symbols on `sheet`.
    /// Snaps each delta to `grid`, keeps connected wires orthogonal via `move_selection`,
    /// and returns the number of gates moved.
    pub fn align_gates(&mut self, sheet: Id, gates: &[Id], mode: AlignMode, grid: f32) -> usize {
        let mut seen = std::collections::HashSet::new();
        struct Item {
            id: Id,
            lo: [f32; 2],
            hi: [f32; 2],
            cx: f32,
            cy: f32,
        }
        let mut items: Vec<Item> = vec![];
        for &gid in gates {
            if !seen.insert(gid) {
                continue;
            }
            let Some(g) = self.gates.get(&gid) else { continue };
            if g.sheet != Some(sheet) {
                continue;
            }
            let (lo, hi) = self.gate_box(g).unwrap_or(([g.x, g.y], [g.x, g.y]));
            items.push(Item {
                id: gid,
                lo,
                hi,
                cx: (lo[0] + hi[0]) * 0.5,
                cy: (lo[1] + hi[1]) * 0.5,
            });
        }
        let min_count = match mode {
            AlignMode::DistributeH | AlignMode::DistributeV => 3,
            _ => 2,
        };
        if items.len() < min_count {
            return 0;
        }
        let snap = |v: f32| if grid > 1e-4 { (v / grid).round() * grid } else { v };
        let mut deltas: Vec<(Id, [f32; 2])> = vec![];
        match mode {
            AlignMode::Left => {
                let target = items.iter().map(|i| i.lo[0]).fold(f32::INFINITY, f32::min);
                for it in &items {
                    deltas.push((it.id, [snap(target - it.lo[0]), 0.0]));
                }
            }
            AlignMode::CenterH => {
                let mn = items.iter().map(|i| i.lo[0]).fold(f32::INFINITY, f32::min);
                let mx = items.iter().map(|i| i.hi[0]).fold(f32::NEG_INFINITY, f32::max);
                let target = (mn + mx) * 0.5;
                for it in &items {
                    deltas.push((it.id, [snap(target - it.cx), 0.0]));
                }
            }
            AlignMode::Right => {
                let target = items.iter().map(|i| i.hi[0]).fold(f32::NEG_INFINITY, f32::max);
                for it in &items {
                    deltas.push((it.id, [snap(target - it.hi[0]), 0.0]));
                }
            }
            AlignMode::Top => {
                let target = items.iter().map(|i| i.lo[1]).fold(f32::INFINITY, f32::min);
                for it in &items {
                    deltas.push((it.id, [0.0, snap(target - it.lo[1])]));
                }
            }
            AlignMode::MiddleV => {
                let mn = items.iter().map(|i| i.lo[1]).fold(f32::INFINITY, f32::min);
                let mx = items.iter().map(|i| i.hi[1]).fold(f32::NEG_INFINITY, f32::max);
                let target = (mn + mx) * 0.5;
                for it in &items {
                    deltas.push((it.id, [0.0, snap(target - it.cy)]));
                }
            }
            AlignMode::Bottom => {
                let target = items.iter().map(|i| i.hi[1]).fold(f32::NEG_INFINITY, f32::max);
                for it in &items {
                    deltas.push((it.id, [0.0, snap(target - it.hi[1])]));
                }
            }
            AlignMode::DistributeH => {
                items.sort_by(|a, b| a.cx.total_cmp(&b.cx).then(a.id.cmp(&b.id)));
                let first = items.first().unwrap().cx;
                let last = items.last().unwrap().cx;
                let span = last - first;
                let n = items.len();
                for (idx, it) in items.iter().enumerate().skip(1).take(n - 2) {
                    let target = first + span * (idx as f32) / ((n - 1) as f32);
                    deltas.push((it.id, [snap(target - it.cx), 0.0]));
                }
            }
            AlignMode::DistributeV => {
                items.sort_by(|a, b| a.cy.total_cmp(&b.cy).then(a.id.cmp(&b.id)));
                let first = items.first().unwrap().cy;
                let last = items.last().unwrap().cy;
                let span = last - first;
                let n = items.len();
                for (idx, it) in items.iter().enumerate().skip(1).take(n - 2) {
                    let target = first + span * (idx as f32) / ((n - 1) as f32);
                    deltas.push((it.id, [0.0, snap(target - it.cy)]));
                }
            }
        }
        let mut moved = 0usize;
        for (gid, delta) in deltas {
            if delta[0].abs() < 1e-5 && delta[1].abs() < 1e-5 {
                continue;
            }
            if self.move_selection(sheet, &[gid], &[], &[], &[], delta, grid) {
                moved += 1;
            }
        }
        moved
    }

    // ── terminal strip editing (G33) ──

    /// Terminals of a strip (`=hla +loc -strip`) in their current strip order: explicit
    /// `strip_order` first when present, then natural terminal-number order.
    pub fn strip_terminals(&self, strip: &str, hla: &str, loc: &str) -> Vec<Id> {
        let mut v: Vec<(u8, u32, (String, u64, String), Id)> = self
            .devices
            .values()
            .filter(|d| d.name == strip && d.hla == hla && d.loc == loc && self.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false))
            .map(|d| {
                let tno = d.pin_names.values().next().cloned().unwrap_or_default();
                let (has, ord) = match d.strip_order {
                    Some(o) => (0, o),
                    None => (1, u32::MAX),
                };
                (has, ord, terminal_natural_key(&tno), d.id)
            })
            .collect();
        v.sort();
        v.into_iter().map(|x| x.3).collect()
    }

    /// Terminals of the strip identified by its full designation (e.g. `"-X1"` or `"=A1+FIELD-X1"`).
    /// Every terminal strip: designation → terminals in strip order (as
    /// `strip_terminals_by_designation`), found in one pass over the devices.
    pub fn terminal_strips(&self) -> HashMap<String, Vec<Id>> {
        let mut by: HashMap<String, Vec<(u8, u32, (String, u64, String), Id)>> = HashMap::new();
        for d in self.devices.values() {
            if !self.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
                continue;
            }
            let tno = d.pin_names.values().next().cloned().unwrap_or_default();
            let (has, ord) = match d.strip_order {
                Some(o) => (0, o),
                None => (1, u32::MAX),
            };
            by.entry(self.designation(d)).or_default().push((has, ord, terminal_natural_key(&tno), d.id));
        }
        by.into_iter()
            .map(|(k, mut v)| {
                v.sort();
                (k, v.into_iter().map(|x| x.3).collect())
            })
            .collect()
    }

    /// Placed gates of every device, by device (one pass; for lists over many devices).
    pub fn placed_gates_by_device(&self) -> HashMap<Id, Vec<&GateInst>> {
        let mut m: HashMap<Id, Vec<&GateInst>> = HashMap::new();
        for g in self.gates.values() {
            if g.sheet.is_some() {
                m.entry(g.device).or_default().push(g);
            }
        }
        for v in m.values_mut() {
            v.sort_by_key(|g| g.gate_no);
        }
        m
    }

    pub fn strip_terminals_by_designation(&self, designation: &str) -> Vec<Id> {
        let mut v: Vec<(u8, u32, (String, u64, String), Id)> = self
            .devices
            .values()
            .filter(|d| self.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) && self.designation(d) == designation)
            .map(|d| {
                let tno = d.pin_names.values().next().cloned().unwrap_or_default();
                let (has, ord) = match d.strip_order {
                    Some(o) => (0, o),
                    None => (1, u32::MAX),
                };
                (has, ord, terminal_natural_key(&tno), d.id)
            })
            .collect();
        v.sort();
        v.into_iter().map(|x| x.3).collect()
    }

    /// Rename one terminal's number on its strip without altering its position or connections (G33).
    /// Fails if the new number is empty or already used on the same strip.
    pub fn set_terminal_number(&mut self, dev_id: Id, new_no: &str) -> Result<(), String> {
        let new_no = new_no.trim();
        if new_no.is_empty() {
            return Err("terminal number cannot be empty".into());
        }
        let Some(d) = self.devices.get(&dev_id).cloned() else {
            return Err("terminal does not exist".into());
        };
        if !self.device_comp(&d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
            return Err("device is not a terminal".into());
        }
        let cur_order = self.strip_terminals(&d.name, &d.hla, &d.loc);
        let clash = cur_order
            .iter()
            .filter(|&&id| id != dev_id)
            .any(|id| self.devices.get(id).and_then(|o| o.pin_names.values().next()).map(|v| v == new_no).unwrap_or(false));
        if clash {
            return Err(format!("terminal number {new_no} is already used on {}", self.designation(&d)));
        }
        // Preserve the strip's sequence if renaming would otherwise jump it by number
        for (idx, id) in cur_order.iter().enumerate() {
            if let Some(t) = self.devices.get_mut(id) {
                if t.strip_order.is_none() {
                    t.strip_order = Some(idx as u32);
                }
            }
        }
        self.write_terminal_number(dev_id, new_no);
        self.touch();
        Ok(())
    }

    /// Move terminal `dev_id` to 0-based index `to_index` within its strip without renaming any terminal (G33).
    pub fn reorder_terminal_in_strip(&mut self, dev_id: Id, to_index: usize) -> bool {
        let Some(d) = self.devices.get(&dev_id).cloned() else { return false };
        let mut order = self.strip_terminals(&d.name, &d.hla, &d.loc);
        let Some(cur) = order.iter().position(|&id| id == dev_id) else { return false };
        let target = to_index.min(order.len().saturating_sub(1));
        if cur == target {
            return false;
        }
        order.remove(cur);
        order.insert(target, dev_id);
        for (idx, id) in order.into_iter().enumerate() {
            if let Some(t) = self.devices.get_mut(&id) {
                t.strip_order = Some(idx as u32);
            }
        }
        self.touch();
        true
    }

    /// Renumber every terminal of a strip sequentially starting at `start`, following its current strip order (G33).
    pub fn renumber_terminal_strip(&mut self, strip_designation: &str, start: u32) -> usize {
        let order = self.strip_terminals_by_designation(strip_designation);
        for (idx, id) in order.iter().enumerate() {
            let no = (start + idx as u32).to_string();
            if let Some(t) = self.devices.get_mut(id) {
                t.strip_order = Some(idx as u32);
                if t.pin_names.is_empty() {
                    if let Some(c) = self.library.component(&t.component, t.comp_version) {
                        for p in &c.pins {
                            t.pin_names.insert(p.no, no.clone());
                        }
                    }
                } else {
                    for v in t.pin_names.values_mut() {
                        *v = no.clone();
                    }
                }
            }
        }
        if !order.is_empty() {
            self.touch();
        }
        order.len()
    }

    /// Sort Terminals (E³ Terminal Plan sort, without renaming): put the strip's terminals in
    /// the order `how` gives and store it in `strip_order`; terminal numbers stay as they are.
    /// Terminals that are not placed keep their order after the placed ones. Returns how many
    /// terminals changed place.
    pub fn sort_strip(&mut self, strip: &str, hla: &str, loc: &str, how: StripSort) -> usize {
        let before = self.strip_terminals(strip, hla, loc);
        let order: HashMap<Id, usize> = self.sheets.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
        let mut keyed: Vec<((usize, i64, i64), (String, u64, String), usize, Id)> = before
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                let tno = self.devices.get(&id).and_then(|d| d.pin_names.values().next().cloned()).unwrap_or_default();
                let place = self
                    .device_gates(id)
                    .into_iter()
                    .filter_map(|g| g.sheet.map(|s| (order.get(&s).copied().unwrap_or(usize::MAX - 1), (g.x * 10.0).round() as i64, (g.y * 10.0).round() as i64)))
                    .min()
                    .map(|(s, x, y)| match how {
                        StripSort::Columns => (s, x, y),
                        StripSort::Rows => (s, y, x),
                        StripSort::PinName => (0, 0, 0),
                    })
                    .unwrap_or((usize::MAX, 0, 0));
                (place, terminal_natural_key(&tno), i, id)
            })
            .collect();
        match how {
            StripSort::PinName => keyed.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.cmp(&b.2))),
            StripSort::Columns | StripSort::Rows => keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2))),
        }
        let mut moved = 0;
        for (idx, (_, _, was, id)) in keyed.into_iter().enumerate() {
            if was != idx {
                moved += 1;
            }
            if let Some(t) = self.devices.get_mut(&id) {
                t.strip_order = Some(idx as u32);
            }
        }
        self.touch();
        moved
    }

    pub fn delete_wire(&mut self, wid: Id) {
        if let Some(w) = self.wires.remove(&wid) {
            for n in [w.a, w.b] {
                if !self.wires.values().any(|x| x.a == n || x.b == n) {
                    self.nodes.remove(&n);
                }
            }
        }
        self.touch();
    }
}

/// Sort Terminals: the order a strip is put in (numbers are not changed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripSort {
    /// by terminal number, naturally: 1, 2, 10, PE
    PinName,
    /// by placement: sheet, then column by column, top to bottom
    Columns,
    /// by placement: sheet, then row by row, left to right
    Rows,
}

pub fn terminal_natural_key(s: &str) -> (String, u64, String) {
    let i = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let j = s[i..].find(|c: char| !c.is_ascii_digit()).map(|k| i + k).unwrap_or(s.len());
    (s[..i].to_string(), s[i..j].parse::<u64>().unwrap_or(0), s[j..].to_string())
}

pub fn pin_key(sheet: Id, p: [f32; 2]) -> (Id, i64, i64) {
    (sheet, (p[0] * 20.0).round() as i64, (p[1] * 20.0).round() as i64)
}

pub fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

/// True when p lies strictly inside segment ab (not on its ends).
pub fn point_on_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2], tol: f32) -> bool {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    if len2 < 1e-6 {
        return false;
    }
    let t = ((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / len2;
    if t <= 0.001 || t >= 0.999 {
        return false;
    }
    let q = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    dist2(p, q) < tol * tol
}

pub fn seg_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if len2 < 1e-6 { 0.0 } else { (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / len2).clamp(0.0, 1.0) };
    dist2(p, [a[0] + ab[0] * t, a[1] + ab[1] * t]).sqrt()
}

/// Project attributes the frame and cover sheet use ({attr:Name}); every new project has them.
pub fn default_project_attributes() -> BTreeMap<String, String> {
    [
        ("Company", "OHMLINE"),
        ("Company address", "OHMLINE\nStreet, City\n\nTel: \nFax: "),
        ("Client", ""),
        ("Client short", ""),
        ("Consultant", ""),
        ("Project ref", ""),
        ("Subject", ""),
        ("Scale", "NTS"),
        ("Drawing number", ""),
        ("Checked by", ""),
        ("Approved by", ""),
        ("Quantity", "1"),
        (
            "Disclaimer",
            "All technical information contained in this document is the exclusive property of {attr:Company} and may neither be used\nnor disclosed without its prior written consent. Only drawings and diagrams issued after order booking are binding for execution.\nAll devices shown in this diagram are in open position, drawn out, with operating mechanism discharged and all power sources off.",
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

/// Prefix of the components made for placing a bare symbol (Symbol tab drag & drop).
pub const SYMBOLIC_PREFIX: &str = "SYM:";

/// A component that is nothing but `sym`: one pin per connection point, no article.
pub fn symbolic_component(sym: &SymbolDef) -> ComponentDef {
    let mut nodes: Vec<u32> = sym.nodes.iter().map(|n| n.no).collect();
    nodes.sort();
    ComponentDef {
        name: format!("{SYMBOLIC_PREFIX}{}", sym.name),
        version: 1,
        status: VersionStatus::Current,
        kind: CompKind::Device,
        part_number: String::new(),
        supplier: String::new(),
        description: format!("{} (symbol only)", sym.description),
        class_path: vec!["Symbols only".into()],
        letter_code: "S".into(),
        price: 0.0,
        attributes: BTreeMap::new(),
        pins: nodes.iter().map(|n| PinDef { no: *n, name: n.to_string() }).collect(),
        gates: vec![GateDef {
            no: 1,
            symbol: sym.name.clone(),
            map: nodes.iter().map(|n| (*n, *n)).collect(),
            slaves: vec![],
            text_pins: Default::default(),
            ref_slots: Default::default(),
            editor_pos: None,
            is_master_role: false,
        }],
        image_path: String::new(),
        picture: None,
        parts: vec![],
        descriptions: Default::default(),
    }
}

impl ComponentDef {
    /// Placed from the Symbol tab: a drawing aid, not a part (kept out of parts lists).
    pub fn is_symbolic(&self) -> bool {
        self.name.starts_with(SYMBOLIC_PREFIX)
    }
}

/// The attribute names a frame shows (`{attr:Name}` in its cells, texts and cover sheet), in order, each once.
pub fn frame_attr_names(f: &FrameDef) -> Vec<String> {
    frame_placeholder_names(f, "{attr:")
}

/// The sheet attributes a plot frame shows (`{sattr:Name}`), in the order the frame has them.
pub fn frame_sheet_attr_names(f: &FrameDef) -> Vec<String> {
    frame_placeholder_names(f, "{sattr:")
}

fn frame_placeholder_names(f: &FrameDef, tag: &str) -> Vec<String> {
    let json = serde_json::to_string(f).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    let mut rest = json.as_str();
    while let Some(i) = rest.find(tag) {
        rest = &rest[i + tag.len()..];
        let Some(j) = rest.find('}') else { break };
        let name = rest[..j].to_string();
        if !name.is_empty() && !name.contains('"') && !out.contains(&name) {
            out.push(name);
        }
        rest = &rest[j..];
    }
    out
}

/// Project attributes the Utility frame and cover sheet use (U14).
pub fn utility_attributes() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Site", ""),
        ("Company tagline", ""),
        ("Company tel", ""),
        ("Company email", ""),
        ("Company website", ""),
        ("Drawing set type", "ELECTRICAL DRAWING SET"),
        ("Job short", ""),
        ("Suitability", ""),
        ("Description", ""),
        ("System voltage", ""),
        ("Client ref", ""),
        ("Client contact", ""),
        ("Client address", ""),
        ("Site address", ""),
        ("Grid ref", ""),
        ("DNO", ""),
        ("IDNO", ""),
        ("DNO ref", ""),
        ("Created", ""),
        ("Original", ""),
        ("Replacement of", ""),
        ("Replaced by", ""),
        ("General notes", ""),
        ("Confidentiality", "This drawing is confidential and the property of {attr:Company}. It must not be copied or disclosed without written consent."),
        ("Status", "Original"),
    ]
}

impl Project {
    /// Bring a project saved with an older frame layout up to the current one (keeping its
    /// paper size, grid and attributes; missing attributes are added). Custom graphics,
    /// placed texts, images, and DXF groups are always preserved.
    /// Make a project read from a file safe to edit, and say what was found: the id counter
    /// is moved past every id in use (a merged or hand-edited file could otherwise hand out
    /// an id twice and mix up two objects), references to missing objects are reported, and a
    /// file written by a newer Ohmline is named.
    pub fn repair_after_load(&mut self, this_version: &str) -> Vec<String> {
        let mut out = vec![];
        let mut max: Id = 0;
        {
            let mut see = |id: Id| max = max.max(id);
            self.sheets.iter().for_each(|x| see(x.id));
            self.devices.keys().chain(self.gates.keys()).chain(self.nodes.keys()).chain(self.wires.keys()).for_each(|&id| see(id));
            self.texts.keys().chain(self.fields.keys()).chain(self.images.keys()).chain(self.shapes.keys()).for_each(|&id| see(id));
            self.cables.keys().chain(self.strips.keys()).for_each(|&id| see(id));
            for pl in &self.plates {
                pl.rails.iter().for_each(|r| see(r.id));
                pl.ducts.iter().for_each(|d| see(d.id));
            }
            for o in &self.options {
                o.parked.devices.iter().for_each(|x| see(x.id));
                o.parked.gates.iter().for_each(|x| see(x.id));
                o.parked.wires.iter().for_each(|x| see(x.id));
                o.parked.nodes.iter().for_each(|x| see(x.id));
            }
            for r in self.revisions.iter() {
                let sn = &r.snapshot;
                sn.sheets.iter().for_each(|x| see(x.id));
                sn.devices.keys().chain(sn.gates.keys()).chain(sn.nodes.keys()).chain(sn.wires.keys()).chain(sn.texts.keys()).chain(sn.fields.keys()).for_each(|&id| see(id));
            }
        }
        if self.next_id <= max {
            out.push(format!("W - The file's id counter ({}) was behind the ids in use (up to {max}); corrected", self.next_id));
            self.next_id = max + 1;
        }
        let lost_dev = self.gates.values().filter(|g| !self.devices.contains_key(&g.device)).count();
        let lost_node = self.wires.values().filter(|w| !self.nodes.contains_key(&w.a) || !self.nodes.contains_key(&w.b)).count();
        let sheet_ids: BTreeSet<Id> = self.sheets.iter().map(|s| s.id).collect();
        let lost_sheet = self.gates.values().filter(|g| g.sheet.is_some_and(|s| !sheet_ids.contains(&s))).count() + self.wires.values().filter(|w| !sheet_ids.contains(&w.sheet)).count();
        if lost_dev + lost_node + lost_sheet > 0 {
            out.push(format!("W - The file refers to objects it does not hold: {lost_dev} symbol(s) without their device, {lost_node} wire(s) without an end point, {lost_sheet} object(s) on a missing sheet; they are not shown"));
        }
        let ver = |v: &str| -> Vec<u64> { v.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).map(|x| x.parse().unwrap_or(0)).collect() };
        if !self.saved_by.is_empty() && ver(&self.saved_by) > ver(this_version) {
            out.push(format!(
                "W - This project was saved by Ohmline {}, newer than this version ({this_version}); data this version does not know is kept as it is, but update Ohmline before editing it",
                self.saved_by
            ));
        }
        if !self.unknown.is_empty() {
            out.push(format!("W - The file holds data this version does not know ({}); it is kept and saved back unchanged", self.unknown.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
        // a project saved before field names were texts of their own gets them here
        self.sync_field_labels();
        out
    }

    pub fn upgrade_frame(&mut self) {
        let has_custom = !self.frame.graphics.is_empty()
            || !self.frame.texts.is_empty()
            || !self.frame.images.is_empty()
            || !self.frame.dxf_groups.is_empty();
        if self.frame.version < FRAME_VERSION && !has_custom {
            let paper = self.frame.paper;
            let (c, r) = (self.frame.columns, self.frame.rows);
            let name = self.frame.name.clone();
            self.frame = FrameDef { name, paper, columns: c, rows: r, ..FrameDef::default() };
        } else if self.frame.version < FRAME_VERSION {
            self.frame.version = FRAME_VERSION;
        }
        for (k, v) in default_project_attributes() {
            self.attributes.entry(k).or_insert(v);
        }
    }
}

/// A new random GUID (8-4-4-4-12 hex), from the clock and a per-run counter.
pub fn new_guid() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static STATE: AtomicU64 = AtomicU64::new(0);
    #[cfg(not(target_arch = "wasm32"))]
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    #[cfg(target_arch = "wasm32")]
    let t = (crate::web::now_ms() * 1000.0) as u64;
    let next = || {
        // splitmix64 over clock + counter
        let mut z = STATE.fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed).wrapping_add(t);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let (a, b) = (next(), next());
    format!("{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xfff, 0x8000 | (b >> 48) & 0x3fff, b & 0xffff_ffff_ffff)
}

/// Civil date (year, month 1–12, day) of a clock reading (seconds since the epoch, UTC).
#[allow(dead_code)] // the local clocks fall back to it; Windows and the web do not
pub(crate) fn civil_ymd(secs: i64) -> (i64, i64, i64) {
    let z = secs / 86400 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

/// Today's civil date (year, month 1–12, day) in the machine's own time zone: a release is
/// dated the day its author saw. Where no local clock is available it falls back to the civil
/// date of the system clock (UTC).
#[cfg(unix)]
fn local_ymd() -> (i64, i64, i64) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let t = secs as libc::time_t;
    // SAFETY: localtime_r only writes the `tm` it is given; a zeroed `tm` is a valid value
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        civil_ymd(secs)
    } else {
        (tm.tm_year as i64 + 1900, tm.tm_mon as i64 + 1, tm.tm_mday as i64)
    }
}

#[cfg(windows)]
fn local_ymd() -> (i64, i64, i64) {
    #[repr(C)]
    struct SystemTime {
        year: u16, month: u16, day_of_week: u16, day: u16,
        hour: u16, minute: u16, second: u16, milliseconds: u16,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(t: *mut SystemTime);
    }
    let mut st = SystemTime { year: 0, month: 0, day_of_week: 0, day: 0, hour: 0, minute: 0, second: 0, milliseconds: 0 };
    unsafe { GetLocalTime(&mut st) };
    (st.year as i64, st.month as i64, st.day as i64)
}

#[cfg(target_arch = "wasm32")]
fn local_ymd() -> (i64, i64, i64) {
    crate::web::local_ymd()
}

#[cfg(not(any(unix, windows, target_arch = "wasm32")))]
fn local_ymd() -> (i64, i64, i64) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    civil_ymd(secs)
}

pub fn today() -> String {
    let (y, m, d) = local_ymd();
    format!("{y:04}-{m:02}-{d:02}")
}

/// Search filter (G21): with `*` (any text) or `?` (one character) the pattern must match the
/// whole text, as in the original's database search ("*contactor*"); without them it is a
/// plain "contains". Case is ignored.
/// What Edit ▸ Replace… looks through and how it matches (E3 Edit ▸ Replace).
#[derive(Clone, Debug, PartialEq)]
pub struct ReplaceOpts {
    pub match_case: bool,
    pub whole_word: bool,
    /// free texts on the sheets
    pub texts: bool,
    /// sheet titles and sheet attribute entries
    pub sheets: bool,
    /// device function texts, per-symbol texts and device attribute values
    pub devices: bool,
    /// project attribute values (title block)
    pub project: bool,
}

impl Default for ReplaceOpts {
    fn default() -> Self {
        ReplaceOpts { match_case: false, whole_word: false, texts: true, sheets: true, devices: true, project: true }
    }
}

/// One text Replace would change: what it belongs to, the sheet to jump to, before and after.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplaceHit {
    pub what: String,
    pub sheet: Option<Id>,
    pub before: String,
    pub after: String,
}

/// `s` with every occurrence of `find` replaced, or None when there is none. Case-insensitive
/// unless `match_case`; with `whole_word` only where letters and digits do not continue the word.
pub fn replace_text(s: &str, find: &str, with: &str, match_case: bool, whole_word: bool) -> Option<String> {
    if find.is_empty() {
        return None;
    }
    let hay: Vec<char> = s.chars().collect();
    let pat: Vec<char> = find.chars().collect();
    let same = |a: char, b: char| if match_case { a == b } else { a == b || a.to_lowercase().eq(b.to_lowercase()) };
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(s.len());
    let (mut i, mut n) = (0, 0);
    while i < hay.len() {
        let fits = i + pat.len() <= hay.len()
            && pat.iter().enumerate().all(|(k, &c)| same(hay[i + k], c))
            && (!whole_word || ((i == 0 || !word(hay[i - 1])) && (i + pat.len() == hay.len() || !word(hay[i + pat.len()]))));
        if fits {
            out.push_str(with);
            i += pat.len();
            n += 1;
        } else {
            out.push(hay[i]);
            i += 1;
        }
    }
    (n > 0).then_some(out)
}

impl Project {
    /// Every text Edit ▸ Replace… would change, in drawing order (sheets, then devices, then the
    /// project). Derived texts (designations, wire numbers, cross-references) are not texts of
    /// their own and are left alone; rename devices or renumber for those.
    pub fn replace_preview(&self, find: &str, with: &str, o: &ReplaceOpts) -> Vec<ReplaceHit> {
        let mut c = self.clone();
        c.replace_all(find, with, o)
    }

    /// Replace in every text the options cover; returns what changed. The caller checkpoints
    /// first and touches the project after.
    pub fn replace_all(&mut self, find: &str, with: &str, o: &ReplaceOpts) -> Vec<ReplaceHit> {
        let mut hits = vec![];
        let mut go = |what: String, sheet: Option<Id>, v: &mut String| {
            if let Some(after) = replace_text(v, find, with, o.match_case, o.whole_word) {
                hits.push(ReplaceHit { what, sheet, before: v.clone(), after: after.clone() });
                *v = after;
            }
        };
        let sheet_name: BTreeMap<Id, String> = self.sheets.iter().map(|s| (s.id, s.name.clone())).collect();
        if o.sheets {
            for sh in &mut self.sheets {
                go(format!("Sheet {} title", sh.name), Some(sh.id), &mut sh.title);
                for a in self.sheet_attrs.get_mut(&sh.id).into_iter().flatten() {
                    go(format!("Sheet {} attribute {}", sh.name, a.name), Some(sh.id), &mut a.value);
                }
            }
        }
        if o.texts {
            for t in self.texts.values_mut() {
                let name = sheet_name.get(&t.sheet).cloned().unwrap_or_default();
                go(format!("Text on sheet {name}"), Some(t.sheet), &mut t.text);
            }
        }
        if o.devices {
            let first_sheet: BTreeMap<Id, Id> = self.gates.values().filter_map(|g| Some((g.device, g.sheet?))).collect();
            for d in self.devices.values_mut() {
                let at = first_sheet.get(&d.id).copied();
                let name = d.name.clone();
                go(format!("{name} function"), at, &mut d.function);
                for (k, v) in d.attributes.iter_mut() {
                    go(format!("{name} attribute {k}"), at, v);
                }
            }
            let names: BTreeMap<Id, String> = self.devices.values().map(|d| (d.id, d.name.clone())).collect();
            for g in self.gates.values_mut() {
                let name = names.get(&g.device).cloned().unwrap_or_default();
                for v in g.texts.values_mut() {
                    go(format!("{name} symbol text"), g.sheet, v);
                }
            }
        }
        if o.project {
            for (k, v) in self.attributes.iter_mut() {
                go(format!("Project attribute {k}"), None, v);
            }
        }
        hits
    }
}

pub fn text_matches(text: &str, pattern: &str) -> bool {
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let p: Vec<char> = pattern.trim().to_lowercase().chars().collect();
    if !p.iter().any(|c| *c == '*' || *c == '?') {
        let ps: String = p.iter().collect();
        return text.to_lowercase().contains(&ps);
    }
    // classic wildcard match with backtracking on the last '*'
    let (mut ti, mut pi) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            ti += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}
