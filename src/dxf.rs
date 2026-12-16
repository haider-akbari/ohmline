//! Clean ASCII DXF importer for plot frames and sheet graphics.
//!
//! Supports AutoCAD R12–2018+ ASCII DXF files (`HEADER`, `BLOCKS`, `ENTITIES`),
//! expanding `INSERT` block references (with translation, non-uniform scale, and rotation),
//! converting DXF Y-up coordinates into Ohmline's Y-down millimetre coordinate system,
//! and producing `FrameGraphic` / `FrameText` primitives ready for screen and PDF rendering.

use crate::model::{Align, DxfGroup, FrameGraphic, FrameScope, FrameText, LineStyle};
use std::collections::{BTreeMap, HashMap};

/// Raw group-code / value pair in an ASCII DXF stream.
#[derive(Clone, Debug)]
struct Pair<'a> {
    code: i32,
    val: &'a str,
}

fn parse_pairs(text: &str) -> Result<Vec<Pair<'_>>, String> {
    let mut lines = text.lines();
    let mut out = Vec::new();
    while let Some(c_line) = lines.next() {
        let c_trim = c_line.trim();
        if c_trim.is_empty() && out.is_empty() {
            continue;
        }
        let Some(v_line) = lines.next() else {
            break;
        };
        let Ok(code) = c_trim.parse::<i32>() else {
            return Err(format!("Invalid DXF group code: '{c_trim}'"));
        };
        out.push(Pair { code, val: v_line.trim() });
    }
    if out.is_empty() {
        return Err("Empty or binary DXF file (please save DXF as ASCII format)".into());
    }
    Ok(out)
}

/// AutoCAD Color Index (ACI 1..255) to RGB. Index 7 (white/black) maps to black `[0, 0, 0]` on white paper.
pub fn aci_to_rgb(aci: i32) -> Option<[u8; 3]> {
    // M25: `unsigned_abs`, as `abs` overflows on i32::MIN
    match aci.unsigned_abs() {
        0 | 256 => None, // ByBlock / ByLayer -> inherit or default frame ink
        1 => Some([210, 0, 0]),
        2 => Some([180, 150, 0]), // readable dark yellow on white paper
        3 => Some([0, 150, 0]),
        4 => Some([0, 140, 160]),
        5 => Some([0, 60, 200]),
        6 => Some([180, 0, 180]),
        7 => Some([0, 0, 0]),
        8 => Some([110, 110, 110]),
        9 => Some([160, 160, 160]),
        10..=19 => Some([200, 30, 30]),
        20..=39 => Some([210, 100, 0]),
        40..=59 => Some([180, 140, 0]),
        60..=109 => Some([20, 140, 40]),
        110..=149 => Some([0, 130, 150]),
        150..=189 => Some([20, 60, 190]),
        190..=229 => Some([140, 30, 170]),
        230..=249 => Some([190, 30, 100]),
        250 => Some([51, 51, 51]),
        251 => Some([91, 91, 91]),
        252 => Some([132, 132, 132]),
        253 => Some([173, 173, 173]),
        254 => Some([214, 214, 214]),
        _ => Some([60, 60, 60]),
    }
}

fn ltype_to_style(lt: &str) -> LineStyle {
    let u = lt.to_ascii_uppercase();
    if u.contains("DASHDOT") || u.contains("CENTER") || u.contains("PHANTOM") {
        LineStyle::DashDot
    } else if u.contains("DOT") {
        LineStyle::Dotted
    } else if u.contains("DASH") || u.contains("HIDDEN") {
        LineStyle::Dashed
    } else {
        LineStyle::Solid
    }
}

/// Convert AutoCAD `$INSUNITS` code to millimetres per drawing unit.
fn insunits_scale(code: i32) -> f32 {
    match code {
        1 => 25.4,   // Inches
        2 => 304.8,  // Feet
        4 => 1.0,    // Millimeters
        5 => 10.0,   // Centimeters
        6 => 1000.0, // Meters
        _ => 1.0,    // Unitless / default mm
    }
}

/// Clean AutoCAD MTEXT / TEXT escape codes (`\P`, `%%c`, `%%d`, `%%p`, `{\f...;text}`).
/// One pass from left to right (M25): `\\P` is a backslash and a P, `\pxql;` a paragraph
/// setting, not a line break.
pub fn clean_dxf_text(raw: &str) -> String {
    let s = raw
        .replace("%%c", "⌀")
        .replace("%%C", "⌀")
        .replace("%%d", "°")
        .replace("%%D", "°")
        .replace("%%p", "±")
        .replace("%%P", "±")
        .replace("%%u", "")
        .replace("%%U", "");
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' || c == '}' {
            i += 1;
            continue;
        }
        if c != '\\' || i + 1 >= chars.len() {
            out.push(c);
            i += 1;
            continue;
        }
        let next = chars[i + 1];
        match next {
            '\\' | '{' | '}' => {
                out.push(next);
                i += 2;
            }
            'P' => {
                out.push('\n');
                i += 2;
            }
            '~' => {
                out.push(' ');
                i += 2;
            }
            // toggles without an argument: under-, overline, strike-through
            'L' | 'l' | 'O' | 'o' | 'K' | 'k' => i += 2,
            'U' if chars.get(i + 2) == Some(&'+') => {
                let hex: String = chars[i + 3..].iter().take(4).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).filter(|_| hex.len() == 4) {
                    Some(u) => {
                        out.push(u);
                        i += 7;
                    }
                    None => {
                        out.push(c);
                        i += 1;
                    }
                }
            }
            // stacked fraction `\S1^2;`: written as 1/2
            'S' => match chars[i + 2..].iter().position(|&ch| ch == ';') {
                Some(semi) => {
                    out.extend(chars[i + 2..i + 2 + semi].iter().map(|&ch| if ch == '^' || ch == '#' { '/' } else { ch }));
                    i += 2 + semi + 1;
                }
                None => i += 2,
            },
            // settings up to ';': font, height, width, colour, tracking, slant, alignment, paragraph
            'f' | 'F' | 'h' | 'H' | 'w' | 'W' | 'c' | 'C' | 't' | 'T' | 'q' | 'Q' | 'a' | 'A' | 'p' => match chars[i + 2..].iter().position(|&ch| ch == ';') {
                Some(semi) => i += 2 + semi + 1,
                None => i += 2,
            },
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out.trim().to_string()
}

#[derive(Clone, Debug)]
enum RawEntity {
    Line {
        layer: String,
        color: Option<[u8; 3]>,
        style: LineStyle,
        width: f32,
        a: [f32; 2],
        b: [f32; 2],
    },
    Poly {
        layer: String,
        color: Option<[u8; 3]>,
        style: LineStyle,
        width: f32,
        pts: Vec<[f32; 2]>,
        bulges: Vec<f32>,
        closed: bool,
        fill: Option<[u8; 3]>,
    },
    Circle {
        layer: String,
        color: Option<[u8; 3]>,
        style: LineStyle,
        width: f32,
        c: [f32; 2],
        r: f32,
    },
    Arc {
        layer: String,
        color: Option<[u8; 3]>,
        style: LineStyle,
        width: f32,
        c: [f32; 2],
        r: f32,
        start_deg: f32,
        end_deg: f32,
    },
    Ellipse {
        layer: String,
        color: Option<[u8; 3]>,
        style: LineStyle,
        width: f32,
        c: [f32; 2],
        major: [f32; 2],
        ratio: f32,
        start_param: f32,
        end_param: f32,
    },
    Text {
        layer: String,
        color: Option<[u8; 3]>,
        p: [f32; 2],
        h: f32,
        rot_deg: f32,
        align: Align,
        text: String,
        /// Attribute value (ATTRIB) rather than plain text; can be left out on import.
        attrib: bool,
    },
    Insert {
        layer: String,
        color: Option<[u8; 3]>,
        block: String,
        p: [f32; 2],
        sx: f32,
        sy: f32,
        rot_deg: f32,
    },
    /// Kept until flattening so unsupported entities inside unused blocks do not trigger warnings.
    Unsupported { layer: String, kind: String },
}

#[derive(Clone, Debug, Default)]
struct BlockDef {
    base: [f32; 2],
    entities: Vec<RawEntity>,
}

#[derive(Clone, Debug, Default)]
struct LayerInfo {
    color: Option<[u8; 3]>,
    style: LineStyle,
    off: bool,
}

fn parse_f32(s: &str) -> f32 {
    // L12: "nan" and "inf" parse, but are no coordinates
    s.parse::<f32>().ok().filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn parse_i32(s: &str) -> i32 {
    s.parse::<i32>().unwrap_or(0)
}

fn parse_entity_list(pairs: &[Pair<'_>]) -> Vec<RawEntity> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < pairs.len() {
        if pairs[i].code != 0 {
            i += 1;
            continue;
        }
        let kind = pairs[i].val.to_ascii_uppercase();
        i += 1;
        let start = i;
        while i < pairs.len() && pairs[i].code != 0 {
            i += 1;
        }
        let props = &pairs[start..i];
        // Paper-space flag 67 == 1 is fine if user saved title block in paper space or model space; keep both!
        let mut layer = "0".to_string();
        let mut color: Option<[u8; 3]> = None;
        let mut style = LineStyle::Solid;
        let mut lw_mm = 0.2f32;
        let mut hidden = false;
        for p in props {
            match p.code {
                8 => layer = p.val.to_string(),
                6 => style = ltype_to_style(p.val),
                62 => {
                    let aci = parse_i32(p.val);
                    if aci < 0 {
                        // Negative ACI means layer/entity hidden (M25: whatever comes after it)
                        hidden = true;
                    } else {
                        color = aci_to_rgb(aci);
                    }
                }
                420 => {
                    let rgb = parse_i32(p.val) as u32;
                    color = Some([((rgb >> 16) & 0xFF) as u8, ((rgb >> 8) & 0xFF) as u8, (rgb & 0xFF) as u8]);
                }
                370 => {
                    // DXF lineweight in hundredths of mm (e.g. 25 -> 0.25 mm)
                    let w = parse_i32(p.val);
                    if w > 0 {
                        lw_mm = (w as f32 / 100.0).clamp(0.08, 3.0);
                    }
                }
                _ => {}
            }
        }
        // a hidden POLYLINE still owns its VERTEX records: they are skipped below with it
        if hidden && kind != "POLYLINE" {
            continue;
        }

        match kind.as_str() {
            "LINE" => {
                let (mut x1, mut y1, mut x2, mut y2) = (0.0, 0.0, 0.0, 0.0);
                for p in props {
                    match p.code {
                        10 => x1 = parse_f32(p.val),
                        20 => y1 = parse_f32(p.val),
                        11 => x2 = parse_f32(p.val),
                        21 => y2 = parse_f32(p.val),
                        _ => {}
                    }
                }
                out.push(RawEntity::Line { layer, color, style, width: lw_mm, a: [x1, y1], b: [x2, y2] });
            }
            "LWPOLYLINE" => {
                let mut pts: Vec<[f32; 2]> = Vec::new();
                let mut bulges: Vec<f32> = Vec::new();
                let mut closed = false;
                let mut cur_x: Option<f32> = None;
                for p in props {
                    match p.code {
                        70 => closed = (parse_i32(p.val) & 1) != 0,
                        43 => {
                            let cw = parse_f32(p.val);
                            if cw > 0.0 {
                                lw_mm = cw.clamp(0.08, 5.0);
                            }
                        }
                        10 => {
                            if let Some(px) = cur_x.take() {
                                pts.push([px, 0.0]);
                                bulges.push(0.0);
                            }
                            cur_x = Some(parse_f32(p.val));
                        }
                        20 => {
                            if let Some(px) = cur_x.take() {
                                pts.push([px, parse_f32(p.val)]);
                                bulges.push(0.0);
                            }
                        }
                        42 => {
                            if let Some(last) = bulges.last_mut() {
                                *last = parse_f32(p.val);
                            }
                        }
                        _ => {}
                    }
                }
                // L12: a last x without its y is kept like one followed by another x
                if let Some(px) = cur_x {
                    pts.push([px, 0.0]);
                    bulges.push(0.0);
                }
                if pts.len() >= 2 {
                    out.push(RawEntity::Poly { layer, color, style, width: lw_mm, pts, bulges, closed, fill: None });
                }
            }
            "POLYLINE" => {
                let mut closed = false;
                for p in props {
                    if p.code == 70 {
                        closed = (parse_i32(p.val) & 1) != 0;
                    }
                }
                let mut pts = Vec::new();
                let mut bulges = Vec::new();
                while i < pairs.len() {
                    if pairs[i].code == 0 {
                        let sub = pairs[i].val.to_ascii_uppercase();
                        i += 1;
                        let vstart = i;
                        while i < pairs.len() && pairs[i].code != 0 {
                            i += 1;
                        }
                        if sub != "VERTEX" && sub != "SEQEND" {
                            // M25: a polyline without SEQEND ends at the next other entity,
                            // which is read on its own
                            i = vstart - 1;
                            break;
                        }
                        if sub == "VERTEX" {
                            let (mut vx, mut vy, mut b) = (0.0, 0.0, 0.0);
                            for vp in &pairs[vstart..i] {
                                match vp.code {
                                    10 => vx = parse_f32(vp.val),
                                    20 => vy = parse_f32(vp.val),
                                    42 => b = parse_f32(vp.val),
                                    _ => {}
                                }
                            }
                            pts.push([vx, vy]);
                            bulges.push(b);
                        } else if sub == "SEQEND" {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
                if pts.len() >= 2 && !hidden {
                    out.push(RawEntity::Poly { layer, color, style, width: lw_mm, pts, bulges, closed, fill: None });
                }
            }
            "SOLID" | "TRACE" | "3DFACE" => {
                let (mut p0, mut p1, mut p2, mut p3) = ([0.0; 2], [0.0; 2], [0.0; 2], None::<[f32; 2]>);
                let mut has3 = false;
                for p in props {
                    match p.code {
                        10 => p0[0] = parse_f32(p.val),
                        20 => p0[1] = parse_f32(p.val),
                        11 => p1[0] = parse_f32(p.val),
                        21 => p1[1] = parse_f32(p.val),
                        12 => p2[0] = parse_f32(p.val),
                        22 => p2[1] = parse_f32(p.val),
                        13 => {
                            p3.get_or_insert([0.0, 0.0])[0] = parse_f32(p.val);
                            has3 = true;
                        }
                        23 => {
                            p3.get_or_insert([0.0, 0.0])[1] = parse_f32(p.val);
                            has3 = true;
                        }
                        _ => {}
                    }
                }
                // DXF SOLID orders vertices 0, 1, 3, 2 (bow-tie swap on 2 & 3)
                let mut pts = vec![p0, p1];
                if kind == "SOLID" || kind == "TRACE" {
                    if let Some(q3) = p3.filter(|q| has3 && (*q != p2)) {
                        pts.push(q3);
                    }
                    pts.push(p2);
                } else {
                    pts.push(p2);
                    if let Some(q3) = p3.filter(|q| has3 && (*q != p2)) {
                        pts.push(q3);
                    }
                }
                let n = pts.len();
                let fill = if kind == "SOLID" { Some(color.unwrap_or([0, 0, 0])) } else { None };
                out.push(RawEntity::Poly {
                    layer,
                    color,
                    style,
                    width: lw_mm,
                    pts,
                    bulges: vec![0.0; n],
                    closed: true,
                    fill,
                });
            }
            "CIRCLE" => {
                let (mut cx, mut cy, mut r) = (0.0, 0.0, 0.0);
                for p in props {
                    match p.code {
                        10 => cx = parse_f32(p.val),
                        20 => cy = parse_f32(p.val),
                        40 => r = parse_f32(p.val),
                        _ => {}
                    }
                }
                if r > 0.0 {
                    out.push(RawEntity::Circle { layer, color, style, width: lw_mm, c: [cx, cy], r });
                }
            }
            "ARC" => {
                let (mut cx, mut cy, mut r, mut a0, mut a1) = (0.0, 0.0, 0.0, 0.0, 360.0);
                for p in props {
                    match p.code {
                        10 => cx = parse_f32(p.val),
                        20 => cy = parse_f32(p.val),
                        40 => r = parse_f32(p.val),
                        50 => a0 = parse_f32(p.val),
                        51 => a1 = parse_f32(p.val),
                        _ => {}
                    }
                }
                if r > 0.0 {
                    out.push(RawEntity::Arc { layer, color, style, width: lw_mm, c: [cx, cy], r, start_deg: a0, end_deg: a1 });
                }
            }
            "ELLIPSE" => {
                let (mut cx, mut cy, mut mx, mut my, mut ratio, mut p0, mut p1) =
                    (0.0, 0.0, 1.0, 0.0, 1.0, 0.0, std::f32::consts::TAU);
                for p in props {
                    match p.code {
                        10 => cx = parse_f32(p.val),
                        20 => cy = parse_f32(p.val),
                        11 => mx = parse_f32(p.val),
                        21 => my = parse_f32(p.val),
                        40 => ratio = parse_f32(p.val),
                        41 => p0 = parse_f32(p.val),
                        42 => p1 = parse_f32(p.val),
                        _ => {}
                    }
                }
                out.push(RawEntity::Ellipse {
                    layer,
                    color,
                    style,
                    width: lw_mm,
                    c: [cx, cy],
                    major: [mx, my],
                    ratio: ratio.clamp(0.01, 100.0),
                    start_param: p0,
                    end_param: p1,
                });
            }
            "SPLINE" => {
                // Control-polygon / fit-point Catmull/B-spline approximation
                let mut fit_pts: Vec<[f32; 2]> = Vec::new();
                let mut ctrl_pts: Vec<[f32; 2]> = Vec::new();
                let mut closed = false;
                let (mut cx_opt, mut fx_opt) = (None::<f32>, None::<f32>);
                for p in props {
                    match p.code {
                        70 => closed = (parse_i32(p.val) & 1) != 0,
                        10 => cx_opt = Some(parse_f32(p.val)),
                        20 => {
                            if let Some(cx) = cx_opt.take() {
                                ctrl_pts.push([cx, parse_f32(p.val)]);
                            }
                        }
                        11 => fx_opt = Some(parse_f32(p.val)),
                        21 => {
                            if let Some(fx) = fx_opt.take() {
                                fit_pts.push([fx, parse_f32(p.val)]);
                            }
                        }
                        _ => {}
                    }
                }
                let src = if fit_pts.len() >= 2 { fit_pts } else { smooth_chaikin(&ctrl_pts, 2) };
                if src.len() >= 2 {
                    let n = src.len();
                    out.push(RawEntity::Poly {
                        layer,
                        color,
                        style,
                        width: lw_mm,
                        pts: src,
                        bulges: vec![0.0; n],
                        closed,
                        fill: None,
                    });
                }
            }
            "TEXT" | "ATTRIB" | "ATTDEF" => {
                if kind == "ATTDEF" {
                    // Attribute definitions inside blocks are templates; skip unless standalone
                    continue;
                }
                let (mut x, mut y, mut ax, mut ay, mut h, mut rot) = (0.0, 0.0, 0.0, 0.0, 2.5f32, 0.0f32);
                let mut has_align_pt = false;
                let mut halign = 0i32;
                let mut raw = String::new();
                for p in props {
                    match p.code {
                        10 => x = parse_f32(p.val),
                        20 => y = parse_f32(p.val),
                        11 => {
                            ax = parse_f32(p.val);
                            has_align_pt = true;
                        }
                        21 => {
                            ay = parse_f32(p.val);
                            has_align_pt = true;
                        }
                        40 => h = parse_f32(p.val).max(1e-4),
                        50 => rot = parse_f32(p.val),
                        72 => halign = parse_i32(p.val),
                        1 => raw = p.val.to_string(),
                        _ => {}
                    }
                }
                let text = clean_dxf_text(&raw);
                if !text.is_empty() {
                    let align = match halign {
                        1 | 4 => Align::Center,
                        2 => Align::Right,
                        _ => Align::Left,
                    };
                    let pos = if halign != 0 && has_align_pt && (ax != 0.0 || ay != 0.0) { [ax, ay] } else { [x, y] };
                    out.push(RawEntity::Text { layer, color, p: pos, h, rot_deg: rot, align, text, attrib: kind == "ATTRIB" });
                }
            }
            "MTEXT" => {
                let (mut x, mut y, mut h, mut rot) = (0.0, 0.0, 2.5f32, 0.0f32);
                let mut attach = 1i32;
                let mut raw = String::new();
                for p in props {
                    match p.code {
                        10 => x = parse_f32(p.val),
                        20 => y = parse_f32(p.val),
                        40 => h = parse_f32(p.val).max(1e-4),
                        50 => rot = parse_f32(p.val),
                        71 => attach = parse_i32(p.val),
                        3 | 1 => raw.push_str(p.val),
                        _ => {}
                    }
                }
                let text = clean_dxf_text(&raw);
                if !text.is_empty() {
                    let align = match attach {
                        2 | 5 | 8 => Align::Center,
                        3 | 6 | 9 => Align::Right,
                        _ => Align::Left,
                    };
                    out.push(RawEntity::Text { layer, color, p: [x, y], h, rot_deg: rot, align, text, attrib: false });
                }
            }
            "INSERT" => {
                let mut block = String::new();
                let (mut x, mut y, mut sx, mut sy, mut rot) = (0.0, 0.0, 1.0f32, 1.0f32, 0.0f32);
                for p in props {
                    match p.code {
                        2 => block = p.val.to_string(),
                        10 => x = parse_f32(p.val),
                        20 => y = parse_f32(p.val),
                        41 => sx = parse_f32(p.val),
                        42 => sy = parse_f32(p.val),
                        50 => rot = parse_f32(p.val),
                        _ => {}
                    }
                }
                if !block.is_empty() {
                    out.push(RawEntity::Insert { layer, color, block, p: [x, y], sx, sy, rot_deg: rot });
                }
            }
            _ => out.push(RawEntity::Unsupported { layer, kind }),
        }
    }
    out
}

fn smooth_chaikin(pts: &[[f32; 2]], iters: usize) -> Vec<[f32; 2]> {
    if pts.len() < 3 || iters == 0 {
        return pts.to_vec();
    }
    let mut cur = pts.to_vec();
    for _ in 0..iters {
        let mut next = Vec::with_capacity(cur.len() * 2);
        next.push(cur[0]);
        for w in cur.windows(2) {
            next.push([0.75 * w[0][0] + 0.25 * w[1][0], 0.75 * w[0][1] + 0.25 * w[1][1]]);
            next.push([0.25 * w[0][0] + 0.75 * w[1][0], 0.25 * w[0][1] + 0.75 * w[1][1]]);
        }
        next.push(*cur.last().unwrap());
        cur = next;
    }
    cur
}

/// Expand a DXF polyline with bulge arcs into linear segments (in DXF Y-up space).
fn expand_bulges(pts: &[[f32; 2]], bulges: &[f32], closed: bool) -> Vec<[f32; 2]> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() + 8);
    let seg_count = if closed { pts.len() } else { pts.len() - 1 };
    for idx in 0..seg_count {
        let a = pts[idx];
        let b = pts[(idx + 1) % pts.len()];
        out.push(a);
        let bulge = bulges.get(idx).copied().unwrap_or(0.0);
        if bulge.abs() > 1e-4 {
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let chord = (dx * dx + dy * dy).sqrt();
            if chord > 1e-5 {
                let theta = 4.0 * bulge.atan();
                let radius = (chord / (2.0 * (theta / 2.0).sin())).abs();
                let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
                let sagitta = bulge * chord * 0.5;
                // Unit normal to chord (left-hand in Y-up)
                let nx = -dy / chord;
                let ny = dx / chord;
                // Distance from midpoint to center along normal
                let dist = (radius * radius - (chord * 0.5).powi(2)).max(0.0).sqrt()
                    * if bulge.abs() <= 1.0 { 1.0 } else { -1.0 }
                    * bulge.signum();
                let _ = sagitta;
                let cx = mid[0] + nx * dist;
                let cy = mid[1] + ny * dist;
                let a0 = (a[1] - cy).atan2(a[0] - cx);
                let steps = ((theta.abs() / (std::f32::consts::PI / 12.0)).ceil() as usize).clamp(3, 32);
                for s in 1..steps {
                    let ang = a0 + theta * (s as f32 / steps as f32);
                    out.push([cx + radius * ang.cos(), cy + radius * ang.sin()]);
                }
            }
        }
    }
    if !closed {
        if let Some(&last) = pts.last() {
            out.push(last);
        }
    }
    out
}

fn arc_points_yup(c: [f32; 2], r: f32, start_deg: f32, end_deg: f32) -> Vec<[f32; 2]> {
    let a0 = start_deg.to_radians();
    let a1 = end_deg.to_radians();
    if !a0.is_finite() || !a1.is_finite() {
        return vec![];
    }
    let rem = (a1 - a0).rem_euclid(std::f32::consts::TAU);
    let span = if rem <= 1e-6 { std::f32::consts::TAU } else { rem };
    let steps = ((span / (std::f32::consts::PI / 16.0)).ceil() as usize).clamp(4, 48);
    (0..=steps)
        .map(|s| {
            let ang = a0 + span * (s as f32 / steps as f32);
            [c[0] + r * ang.cos(), c[1] + r * ang.sin()]
        })
        .collect()
}

fn ellipse_points_yup(c: [f32; 2], major: [f32; 2], ratio: f32, p0: f32, p1: f32) -> (Vec<[f32; 2]>, bool) {
    if !p0.is_finite() || !p1.is_finite() {
        return (vec![], false);
    }
    let a0 = p0;
    let rem = (p1 - p0).rem_euclid(std::f32::consts::TAU);
    let span = if rem <= 1e-6 || (p1 - p0).abs() >= std::f32::consts::TAU - 1e-3 {
        std::f32::consts::TAU
    } else {
        rem
    };
    let full = (span - std::f32::consts::TAU).abs() < 1e-3;
    let steps = ((span / (std::f32::consts::PI / 16.0)).ceil() as usize).clamp(8, 48);
    let minor = [-major[1] * ratio, major[0] * ratio];
    let cnt = if full { steps } else { steps + 1 };
    let pts = (0..cnt)
        .map(|s| {
            let t = a0 + span * (s as f32 / steps as f32);
            let (ct, st) = (t.cos(), t.sin());
            [c[0] + major[0] * ct + minor[0] * st, c[1] + major[1] * ct + minor[1] * st]
        })
        .collect();
    (pts, full)
}

#[derive(Clone, Copy)]
struct Xform {
    // Affine matrix: [x'; y'] = [[a, b], [c, d]] [x; y] + [tx; ty]. Keeping the complete
    // matrix is necessary because nested rotated non-uniform scales can introduce shear.
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    tx: f32,
    ty: f32,
}

impl Default for Xform {
    fn default() -> Self {
        Self { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 }
    }
}

impl Xform {
    fn from_insert(base: [f32; 2], pos: [f32; 2], sx: f32, sy: f32, rot_rad: f32) -> Self {
        let (cr, sr) = (rot_rad.cos(), rot_rad.sin());
        let (a, b, c, d) = (cr * sx, -sr * sy, sr * sx, cr * sy);
        Self { a, b, c, d, tx: pos[0] - a * base[0] - b * base[1], ty: pos[1] - c * base[0] - d * base[1] }
    }

    fn apply(&self, p: [f32; 2]) -> [f32; 2] {
        [self.a * p[0] + self.b * p[1] + self.tx, self.c * p[0] + self.d * p[1] + self.ty]
    }

    fn compose(&self, child: Xform) -> Xform {
        // Applying `child` then `self`: full affine composition, including shear.
        Xform {
            a: self.a * child.a + self.b * child.c,
            b: self.a * child.b + self.b * child.d,
            c: self.c * child.a + self.d * child.c,
            d: self.c * child.b + self.d * child.d,
            tx: self.a * child.tx + self.b * child.ty + self.tx,
            ty: self.c * child.tx + self.d * child.ty + self.ty,
        }
    }

    fn column_scales(&self) -> (f32, f32) {
        (self.a.hypot(self.c), self.b.hypot(self.d))
    }

    fn uniform_scale(&self) -> f32 {
        let (sx, sy) = self.column_scales();
        (sx + sy) * 0.5
    }

    fn similarity_scale(&self) -> Option<f32> {
        let (sx, sy) = self.column_scales();
        let dot = self.a * self.b + self.c * self.d;
        let scale = sx.max(sy).max(1.0);
        ((sx - sy).abs() <= 1e-3 * scale && dot.abs() <= 1e-3 * scale * scale).then_some((sx + sy) * 0.5)
    }

    fn rotation_rad(&self) -> f32 {
        self.c.atan2(self.a)
    }
}

/// Flattened DXF geometry in DXF Y-up units before flipping Y and normalizing into `DxfGroup`.
struct FlatDxf {
    lines: Vec<([f32; 2], [f32; 2], f32, LineStyle, Option<[u8; 3]>)>,
    polys: Vec<(Vec<[f32; 2]>, bool, f32, LineStyle, Option<[u8; 3]>, Option<[u8; 3]>)>,
    circles: Vec<([f32; 2], f32, f32, LineStyle, Option<[u8; 3]>)>,
    texts: Vec<([f32; 2], f32, f32, Align, Option<[u8; 3]>, String)>,
    omitted: BTreeMap<String, usize>,
    ignore_attribs: bool,
}

impl FlatDxf {
    fn new() -> Self {
        Self { lines: Vec::new(), polys: Vec::new(), circles: Vec::new(), texts: Vec::new(), omitted: BTreeMap::new(), ignore_attribs: false }
    }

    fn bounds(&self) -> Option<([f32; 2], [f32; 2])> {
        let mut lo = [f32::INFINITY, f32::INFINITY];
        let mut hi = [f32::NEG_INFINITY, f32::NEG_INFINITY];
        let mut any = false;
        let mut acc = |p: [f32; 2]| {
            if p[0].is_finite() && p[1].is_finite() {
                lo[0] = lo[0].min(p[0]);
                lo[1] = lo[1].min(p[1]);
                hi[0] = hi[0].max(p[0]);
                hi[1] = hi[1].max(p[1]);
                any = true;
            }
        };
        for &(a, b, _, _, _) in &self.lines {
            acc(a);
            acc(b);
        }
        for (pts, _, _, _, _, _) in &self.polys {
            for &p in pts {
                acc(p);
            }
        }
        for &(c, r, _, _, _) in &self.circles {
            acc([c[0] - r, c[1] - r]);
            acc([c[0] + r, c[1] + r]);
        }
        for &(p, h, _, _, _, _) in &self.texts {
            acc(p);
            acc([p[0] + h, p[1] + h]);
        }
        any.then_some((lo, hi))
    }
}

#[allow(clippy::too_many_arguments)]
fn flatten_entities(
    ents: &[RawEntity],
    blocks: &HashMap<String, BlockDef>,
    layers: &HashMap<String, LayerInfo>,
    xf: Xform,
    inh_color: Option<[u8; 3]>,
    inh_layer: Option<&str>,
    depth: u8,
    out: &mut FlatDxf,
) {
    if depth > 8 {
        *out.omitted.entry("BLOCK_NESTING_LIMIT".into()).or_default() += 1;
        return;
    }
    for e in ents {
        let resolve = |ent_layer: &str, ent_col: Option<[u8; 3]>, ent_style: LineStyle| -> Option<(Option<[u8; 3]>, LineStyle)> {
            let eff_layer = if ent_layer == "0" { inh_layer.unwrap_or("0") } else { ent_layer };
            let linfo = layers.get(&eff_layer.to_ascii_uppercase());
            if linfo.map(|l| l.off).unwrap_or(false) {
                return None;
            }
            let col = ent_col.or(inh_color).or_else(|| linfo.and_then(|l| l.color));
            let st = if ent_style != LineStyle::Solid {
                ent_style
            } else {
                linfo.map(|l| l.style).unwrap_or(LineStyle::Solid)
            };
            Some((col, st))
        };

        match e {
            RawEntity::Line { layer, color, style, width, a, b } => {
                let Some((col, st)) = resolve(layer, *color, *style) else { continue };
                out.lines.push((xf.apply(*a), xf.apply(*b), *width, st, col));
            }
            RawEntity::Poly { layer, color, style, width, pts, bulges, closed, fill } => {
                let Some((col, st)) = resolve(layer, *color, *style) else { continue };
                let dense = expand_bulges(pts, bulges, *closed);
                let xpts: Vec<[f32; 2]> = dense.into_iter().map(|p| xf.apply(p)).collect();
                let xfill = fill.map(|f| col.unwrap_or(f));
                out.polys.push((xpts, *closed, *width, st, col, xfill));
            }
            RawEntity::Circle { layer, color, style, width, c, r } => {
                let Some((col, st)) = resolve(layer, *color, *style) else { continue };
                if let Some(scale) = xf.similarity_scale().filter(|_| st == LineStyle::Solid) {
                    out.circles.push((xf.apply(*c), *r * scale, *width, st, col));
                } else {
                    let pts: Vec<[f32; 2]> = arc_points_yup(*c, *r, 0.0, 360.0)
                        .into_iter()
                        .map(|p| xf.apply(p))
                        .collect();
                    out.polys.push((pts, true, *width, st, col, None));
                }
            }
            RawEntity::Arc { layer, color, style, width, c, r, start_deg, end_deg } => {
                let Some((col, st)) = resolve(layer, *color, *style) else { continue };
                let pts: Vec<[f32; 2]> = arc_points_yup(*c, *r, *start_deg, *end_deg)
                    .into_iter()
                    .map(|p| xf.apply(p))
                    .collect();
                out.polys.push((pts, false, *width, st, col, None));
            }
            RawEntity::Ellipse { layer, color, style, width, c, major, ratio, start_param, end_param } => {
                let Some((col, st)) = resolve(layer, *color, *style) else { continue };
                let (pts, full) = ellipse_points_yup(*c, *major, *ratio, *start_param, *end_param);
                let xpts: Vec<[f32; 2]> = pts.into_iter().map(|p| xf.apply(p)).collect();
                out.polys.push((xpts, full, *width, st, col, None));
            }
            RawEntity::Text { layer, color, p, h, rot_deg, align, text, attrib } => {
                if *attrib && out.ignore_attribs {
                    continue;
                }
                let Some((col, _)) = resolve(layer, *color, LineStyle::Solid) else { continue };
                let xp = xf.apply(*p);
                let xh = (*h * xf.uniform_scale()).max(1e-4);
                let xrot = *rot_deg + xf.rotation_rad().to_degrees();
                out.texts.push((xp, xh, xrot, *align, col, text.clone()));
            }
            RawEntity::Insert { layer, color, block, p, sx, sy, rot_deg } => {
                let Some((col, _)) = resolve(layer, *color, LineStyle::Solid) else { continue };
                if let Some(bdef) = blocks.get(&block.to_ascii_uppercase()) {
                    let child = Xform::from_insert(
                        bdef.base,
                        *p,
                        if sx.abs() < 1e-6 { 1.0 } else { *sx },
                        if sy.abs() < 1e-6 { 1.0 } else { *sy },
                        rot_deg.to_radians(),
                    );
                    let next_layer = if layer == "0" { inh_layer } else { Some(layer.as_str()) };
                    flatten_entities(&bdef.entities, blocks, layers, xf.compose(child), col, next_layer, depth + 1, out);
                } else {
                    *out.omitted.entry(format!("INSERT ({block})")).or_default() += 1;
                }
            }
            RawEntity::Unsupported { layer, kind } => {
                if matches!(kind.as_str(), "SEQEND" | "VERTEX" | "ENDBLK" | "ATTDEF") {
                    continue;
                }
                if resolve(layer, None, LineStyle::Solid).is_some() {
                    *out.omitted.entry(kind.clone()).or_default() += 1;
                }
            }
        }
    }
}

/// A concise summary for import logs and status text; items should be sorted by entity name.
pub(crate) fn summarize_omitted(items: &[(String, usize)]) -> String {
    let mut summary = items
        .iter()
        .take(8)
        .map(|(kind, count)| format!("{kind} ×{count}"))
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > 8 {
        summary.push_str(&format!(", and {} more type(s)", items.len() - 8));
    }
    summary
}

/// Parse an ASCII DXF file into a vector group and list unsupported entity types that were
/// reachable in visible model/paper-space geometry. The caller can reposition or fit-to-paper.
pub(crate) fn import_dxf_with_diagnostics(
    name: &str,
    text: &str,
    unit_scale: f32,
) -> Result<(DxfGroup, Vec<(String, usize)>), String> {
    import_dxf_with_options(name, text, unit_scale, false)
}

/// Like [`import_dxf_with_diagnostics`]; `ignore_attribs` leaves out attribute values (ATTRIB).
pub(crate) fn import_dxf_with_options(
    name: &str,
    text: &str,
    unit_scale: f32,
    ignore_attribs: bool,
) -> Result<(DxfGroup, Vec<(String, usize)>), String> {
    let pairs = parse_pairs(text)?;
    let mut insunits = 4; // default mm
    let mut layers: HashMap<String, LayerInfo> = HashMap::new();
    let mut blocks: HashMap<String, BlockDef> = HashMap::new();
    let mut entities: Vec<RawEntity> = Vec::new();

    let mut i = 0;
    let mut has_sections = false;
    while i < pairs.len() {
        if pairs[i].code == 0 && pairs[i].val.eq_ignore_ascii_case("SECTION") {
            has_sections = true;
            i += 1;
            let sec_name = if i < pairs.len() && pairs[i].code == 2 {
                let s = pairs[i].val.to_ascii_uppercase();
                i += 1;
                s
            } else {
                String::new()
            };
            let sec_start = i;
            while i < pairs.len() && !(pairs[i].code == 0 && pairs[i].val.eq_ignore_ascii_case("ENDSEC")) {
                i += 1;
            }
            let sec_pairs = &pairs[sec_start..i];
            match sec_name.as_str() {
                "HEADER" => {
                    let mut j = 0;
                    while j < sec_pairs.len() {
                        if sec_pairs[j].code == 9 && sec_pairs[j].val.eq_ignore_ascii_case("$INSUNITS") {
                            if j + 1 < sec_pairs.len() && sec_pairs[j + 1].code == 70 {
                                insunits = parse_i32(sec_pairs[j + 1].val);
                            }
                        }
                        j += 1;
                    }
                }
                "TABLES" => {
                    let mut j = 0;
                    while j < sec_pairs.len() {
                        if sec_pairs[j].code == 0 && sec_pairs[j].val.eq_ignore_ascii_case("LAYER") {
                            j += 1;
                            let mut lname = String::new();
                            let mut info = LayerInfo::default();
                            while j < sec_pairs.len() && sec_pairs[j].code != 0 {
                                match sec_pairs[j].code {
                                    2 => lname = sec_pairs[j].val.to_ascii_uppercase(),
                                    6 => info.style = ltype_to_style(sec_pairs[j].val),
                                    62 => {
                                        let aci = parse_i32(sec_pairs[j].val);
                                        if aci < 0 {
                                            info.off = true;
                                        }
                                        info.color = aci_to_rgb(aci);
                                    }
                                    70 => {
                                        if (parse_i32(sec_pairs[j].val) & 1) != 0 {
                                            info.off = true; // frozen layer
                                        }
                                    }
                                    420 => {
                                        let rgb = parse_i32(sec_pairs[j].val) as u32;
                                        info.color = Some([
                                            ((rgb >> 16) & 0xFF) as u8,
                                            ((rgb >> 8) & 0xFF) as u8,
                                            (rgb & 0xFF) as u8,
                                        ]);
                                    }
                                    _ => {}
                                }
                                j += 1;
                            }
                            if !lname.is_empty() {
                                layers.insert(lname, info);
                            }
                        } else {
                            j += 1;
                        }
                    }
                }
                "BLOCKS" => {
                    let mut j = 0;
                    while j < sec_pairs.len() {
                        if sec_pairs[j].code == 0 && sec_pairs[j].val.eq_ignore_ascii_case("BLOCK") {
                            j += 1;
                            let mut bname = String::new();
                            let mut base = [0.0f32, 0.0f32];
                            while j < sec_pairs.len() && sec_pairs[j].code != 0 {
                                match sec_pairs[j].code {
                                    2 => bname = sec_pairs[j].val.to_ascii_uppercase(),
                                    10 => base[0] = parse_f32(sec_pairs[j].val),
                                    20 => base[1] = parse_f32(sec_pairs[j].val),
                                    _ => {}
                                }
                                j += 1;
                            }
                            let ent_start = j;
                            while j < sec_pairs.len()
                                && !(sec_pairs[j].code == 0 && sec_pairs[j].val.eq_ignore_ascii_case("ENDBLK"))
                            {
                                j += 1;
                            }
                            if !bname.is_empty() && !bname.starts_with("*MODEL_SPACE") && !bname.starts_with("*PAPER_SPACE") {
                                let ents = parse_entity_list(&sec_pairs[ent_start..j]);
                                blocks.insert(bname, BlockDef { base, entities: ents });
                            }
                        } else {
                            j += 1;
                        }
                    }
                }
                "ENTITIES" => {
                    entities = parse_entity_list(sec_pairs);
                }
                _ => {}
            }
            if i < pairs.len() {
                i += 1; // skip ENDSEC
            }
        } else {
            i += 1;
        }
    }

    if !has_sections {
        entities = parse_entity_list(&pairs);
    }

    let mut flat = FlatDxf::new();
    flat.ignore_attribs = ignore_attribs;
    flatten_entities(&entities, &blocks, &layers, Xform::default(), None, None, 0, &mut flat);

    let omitted: Vec<(String, usize)> = flat.omitted.iter().map(|(kind, count)| (kind.clone(), *count)).collect();
    let Some((lo, hi)) = flat.bounds() else {
        let summary = summarize_omitted(&omitted);
        return if summary.is_empty() {
            Err("DXF contains no supported 2D geometry or text entities".into())
        } else {
            Err(format!("DXF contains no supported 2D geometry or text entities; unsupported entities: {summary}"))
        };
    };

    let k = (insunits_scale(insunits) * unit_scale).max(1e-4);
    let raw_w = (hi[0] - lo[0]).max(0.1);
    let raw_h = (hi[1] - lo[1]).max(0.1);
    let w_mm = raw_w * k;
    let h_mm = raw_h * k;

    // Normalize into local group coordinates `[0..w_mm, 0..h_mm]` with Y flipped (DXF Y-up -> Ohmline Y-down).
    let map_pt = |p: [f32; 2]| -> [f32; 2] { [(p[0] - lo[0]) * k, (hi[1] - p[1]) * k] };

    let mut graphics = Vec::with_capacity(flat.lines.len() + flat.polys.len() + flat.circles.len());
    for (a, b, lw, style, color) in flat.lines {
        graphics.push(FrameGraphic::Line {
            a: map_pt(a),
            b: map_pt(b),
            width: lw,
            style,
            color,
            scope: FrameScope::All,
        });
    }
    for (pts, closed, lw, style, color, fill) in flat.polys {
        let mpts: Vec<[f32; 2]> = pts.into_iter().map(map_pt).collect();
        if mpts.len() >= 2 {
            graphics.push(FrameGraphic::Poly {
                pts: mpts,
                closed,
                width: lw,
                style,
                color,
                fill,
                scope: FrameScope::All,
            });
        }
    }
    for (c, r, lw, style, color) in flat.circles {
        graphics.push(FrameGraphic::Circle {
            c: map_pt(c),
            r: r * k,
            width: lw,
            style,
            color,
            fill: None,
            scope: FrameScope::All,
        });
    }

    let mut texts = Vec::with_capacity(flat.texts.len());
    for (p, h, rot_deg, align, color, text) in flat.texts {
        let mp = map_pt(p);
        let norm_rot = rot_deg.rem_euclid(360.0);
        let vertical = (norm_rot - 90.0).abs() < 35.0 || (norm_rot - 270.0).abs() < 35.0;
        // DXF baseline is bottom of text; Ohmline `Pen::text` centers vertically, so nudge up by ~0.35*h
        let adj_p = if vertical { [mp[0] - h * k * 0.35, mp[1]] } else { [mp[0], mp[1] - h * k * 0.35] };
        texts.push(FrameText {
            x: adj_p[0],
            y: adj_p[1],
            text,
            size: (h * k).max(0.3),
            align,
            vertical,
            color,
            scope: FrameScope::All,
            bold: false,
            width: 1.0,
        });
    }

    Ok((
        DxfGroup {
            name: name.to_string(),
            x: 0.0,
            y: 0.0,
            w: w_mm,
            h: h_mm,
            scope: FrameScope::All,
            graphics,
            texts,
        },
        omitted,
    ))
}

/// Parse an ASCII DXF file, discarding the optional import diagnostics for legacy callers.
pub fn import_dxf(name: &str, text: &str, unit_scale: f32) -> Result<DxfGroup, String> {
    import_dxf_with_diagnostics(name, text, unit_scale).map(|(group, _)| group)
}

#[cfg(test)]
mod tests {
    use super::{import_dxf_with_diagnostics, import_dxf_with_options, summarize_omitted, Xform};

    const DXF_LINE: &str = "0\nLINE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n";

    #[test]
    fn mtext_codes_are_read_in_one_pass() {
        use super::clean_dxf_text;
        assert_eq!(clean_dxf_text("A\\PB"), "A\nB");
        assert_eq!(clean_dxf_text("C:\\\\Pfad"), "C:\\Pfad");
        assert_eq!(clean_dxf_text("\\pxql;Mitte"), "Mitte");
        assert_eq!(clean_dxf_text("{\\fArial|b0;X}%%c5"), "X⌀5");
        assert_eq!(super::aci_to_rgb(i32::MIN), Some([60, 60, 60]));
    }

    #[test]
    fn a_hidden_entity_stays_hidden_and_a_polyline_without_seqend_ends() {
        // hidden: colour -1 before the layer
        let hidden = "0\nLINE\n62\n-1\n8\nA\n10\n0\n20\n0\n11\n10\n21\n0\n";
        let poly = "0\nPOLYLINE\n8\n0\n70\n0\n0\nVERTEX\n10\n0\n20\n0\n0\nVERTEX\n10\n5\n20\n0\n";
        let text = format!("0\nSECTION\n2\nENTITIES\n{hidden}{poly}{DXF_LINE}0\nENDSEC\n0\nEOF\n");
        let g = super::import_dxf("t", &text, 1.0).unwrap();
        // the polyline and the line after it, not the hidden one
        assert_eq!(g.graphics.len(), 2, "{:?}", g.graphics);
    }

    #[test]
    fn nested_insert_transforms_compose_as_affine_matrices() {
        let parent = Xform::from_insert([3.0, -2.0], [11.0, 7.0], 2.0, 0.5, 0.6);
        let child = Xform::from_insert([-1.0, 4.0], [5.0, -3.0], 1.5, 0.75, -0.4);
        let composed = parent.compose(child);
        for point in [[0.0, 0.0], [1.0, 2.0], [-8.0, 3.5]] {
            let sequential = parent.apply(child.apply(point));
            let direct = composed.apply(point);
            assert!((sequential[0] - direct[0]).abs() < 1e-4, "x: {sequential:?} vs {direct:?}");
            assert!((sequential[1] - direct[1]).abs() < 1e-4, "y: {sequential:?} vs {direct:?}");
        }
        assert!(composed.similarity_scale().is_none(), "the composition contains shear");
    }

    #[test]
    fn reports_unsupported_entities_that_were_skipped() {
        let dxf = format!("0\nSECTION\n2\nENTITIES\n{DXF_LINE}0\nHATCH\n8\n0\n0\nENDSEC\n0\nEOF\n");
        let (group, omitted) = import_dxf_with_diagnostics("hatch.dxf", &dxf, 1.0).unwrap();
        assert_eq!(group.graphics.len(), 1);
        assert_eq!(omitted, vec![("HATCH".to_string(), 1)]);
        assert_eq!(summarize_omitted(&omitted), "HATCH ×1");
    }

    #[test]
    fn reports_insert_references_to_missing_blocks() {
        let dxf = format!(
            "0\nSECTION\n2\nENTITIES\n{DXF_LINE}0\nINSERT\n8\n0\n2\nMISSING_BLOCK\n10\n20\n20\n30\n0\nENDSEC\n0\nEOF\n"
        );
        let (group, omitted) = import_dxf_with_diagnostics("insert.dxf", &dxf, 1.0).unwrap();
        assert_eq!(group.graphics.len(), 1);
        assert_eq!(omitted, vec![("INSERT (MISSING_BLOCK)".to_string(), 1)]);
    }

    #[test]
    fn explains_when_a_drawing_contains_only_unsupported_entities() {
        let dxf = "0\nSECTION\n2\nENTITIES\n0\nHATCH\n8\n0\n0\nENDSEC\n0\nEOF\n";
        let error = import_dxf_with_diagnostics("hatch-only.dxf", dxf, 1.0).unwrap_err();
        assert!(error.contains("no supported 2D geometry"));
        assert!(error.contains("HATCH ×1"));
    }

    #[test]
    fn attribute_tags_can_be_left_out_and_big_texts_keep_their_size() {
        let dxf = format!(
            "0\nSECTION\n2\nENTITIES\n{DXF_LINE}0\nTEXT\n8\n0\n10\n1\n20\n1\n40\n60\n1\nBIG\n0\nATTRIB\n8\n0\n10\n2\n20\n2\n40\n2.5\n1\nTAGVALUE\n0\nSEQEND\n8\n0\n0\nENDSEC\n0\nEOF\n"
        );
        let (all, omitted) = import_dxf_with_options("a.dxf", &dxf, 1.0, false).unwrap();
        assert_eq!(all.texts.len(), 2);
        // a 60 mm heading is not shrunk to 40 mm, and SEQEND is not reported
        assert!(all.texts.iter().any(|t| t.text == "BIG" && (t.size - 60.0).abs() < 0.01));
        assert!(omitted.is_empty(), "{omitted:?}");
        let (no_attr, _) = import_dxf_with_options("a.dxf", &dxf, 1.0, true).unwrap();
        assert_eq!(no_attr.texts.len(), 1);
        assert_eq!(no_attr.texts[0].text, "BIG");
    }

    #[test]
    fn malformed_arc_and_ellipse_angles_terminate_without_hanging() {
        use super::{arc_points_yup, ellipse_points_yup};
        assert!(!arc_points_yup([0.0, 0.0], 10.0, 1e10, 0.0).is_empty());
        assert!(arc_points_yup([0.0, 0.0], 10.0, f32::INFINITY, 90.0).is_empty());
        let (ep, _) = ellipse_points_yup([0.0, 0.0], [10.0, 0.0], 0.5, 1e10, -1e10);
        assert!(!ep.is_empty());
        let (nan_ep, full) = ellipse_points_yup([0.0, 0.0], [10.0, 0.0], 0.5, f32::NAN, 1.0);
        assert!(nan_ep.is_empty() && !full);
    }
}
