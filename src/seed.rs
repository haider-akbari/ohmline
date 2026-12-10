//! Built-in starter library (original IEC-style symbols, generic parts) and a demo project.

use crate::engine;
use crate::model::*;
use std::collections::BTreeMap;

fn l(x1: f32, y1: f32, x2: f32, y2: f32) -> Graphic {
    Graphic::Line {
        a: [x1, y1],
        b: [x2, y2],
    }
}
fn dash(x1: f32, y1: f32, x2: f32, y2: f32) -> Graphic {
    Graphic::Dashed {
        a: [x1, y1],
        b: [x2, y2],
    }
}
fn rect(x1: f32, y1: f32, x2: f32, y2: f32) -> Graphic {
    Graphic::Rect {
        a: [x1, y1],
        b: [x2, y2],
        fill: false,
    }
}
fn circ(x: f32, y: f32, r: f32) -> Graphic {
    Graphic::Circle {
        c: [x, y],
        r,
        fill: false,
    }
}
fn label(x: f32, y: f32, h: f32, t: &str) -> Graphic {
    Graphic::Label {
        p: [x, y],
        h,
        text: t.into(),
        align: Align::Center,
    }
}
fn node(no: u32, x: f32, y: f32) -> SymNode {
    SymNode {
        no,
        x,
        y,
        dir: PinDir::Any,
    }
}
fn txt(tt: TextType, x: f32, y: f32, h: f32, align: Align) -> TextSlot {
    TextSlot {
        ttype: tt,
        x,
        y,
        h,
        align,
        node: None,
        text: String::new(),
    }
}
fn pin_txt(node: u32, x: f32, y: f32) -> TextSlot {
    TextSlot {
        ttype: TextType::PinName,
        x,
        y,
        h: 2.0,
        align: Align::Left,
        node: Some(node),
        text: String::new(),
    }
}

fn sym(
    name: &str,
    class: &str,
    desc: &str,
    kind: SymKind,
    graphics: Vec<Graphic>,
    nodes: Vec<SymNode>,
    texts: Vec<TextSlot>,
) -> SymbolDef {
    SymbolDef {
        name: name.into(),
        version: 1,
        class: class.into(),
        description: desc.into(),
        kind,
        graphics,
        nodes,
        texts,
        bounds: None,
    }
}

fn no_contact(x: f32) -> Vec<Graphic> {
    vec![
        l(x, 0.0, x, 4.0),
        l(x, 8.0, x, 12.0),
        l(x, 8.0, x - 2.6, 3.6),
    ]
}
fn nc_contact(x: f32) -> Vec<Graphic> {
    vec![
        l(x, 0.0, x, 4.0),
        l(x, 8.0, x, 12.0),
        l(x, 4.0, x + 2.4, 4.0),
        l(x, 8.0, x + 2.9, 3.3),
    ]
}

pub fn symbols() -> Vec<SymbolDef> {
    use Align::*;
    use TextType::*;
    let mut v = vec![];
    v.push(sym(
        "COIL",
        "Coils",
        "Coil, general",
        SymKind::Normal,
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-4.0, 4.0, 4.0, 8.0),
            l(0.0, 8.0, 0.0, 12.0),
        ],
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![
            txt(DeviceTag, -5.5, 5.0, 2.5, Right),
            txt(Function, -5.5, 8.4, 2.0, Right),
            pin_txt(1, 1.2, 1.8),
            pin_txt(2, 1.2, 10.4),
            txt(ContactMirror, 0.0, 26.0, 1.8, Left),
        ],
    ));
    let mut g = no_contact(0.0);
    v.push(sym(
        "CONTACT_NO",
        "Contacts",
        "NO contact",
        SymKind::Normal,
        std::mem::take(&mut g),
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![
            txt(DeviceTag, -4.0, 5.2, 2.5, Right),
            txt(RefToMaster, -4.0, 8.6, 2.0, Right),
            pin_txt(1, 1.2, 1.8),
            pin_txt(2, 1.2, 10.4),
        ],
    ));
    v.push(sym(
        "CONTACT_NC",
        "Contacts",
        "NC contact",
        SymKind::Normal,
        nc_contact(0.0),
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![
            txt(DeviceTag, -4.0, 5.2, 2.5, Right),
            txt(RefToMaster, -4.0, 8.6, 2.0, Right),
            pin_txt(1, 1.2, 1.8),
            pin_txt(2, 1.2, 10.4),
        ],
    ));
    let mut g3 = vec![];
    for i in 0..3 {
        g3.extend(no_contact(8.0 * i as f32));
    }
    g3.push(dash(-1.3, 6.0, 14.7, 6.0));
    v.push(sym(
        "CONTACT_3P",
        "Contacts",
        "3P main contacts",
        SymKind::Normal,
        g3,
        vec![
            node(1, 0.0, 0.0),
            node(2, 0.0, 12.0),
            node(3, 8.0, 0.0),
            node(4, 8.0, 12.0),
            node(5, 16.0, 0.0),
            node(6, 16.0, 12.0),
        ],
        vec![
            txt(DeviceTag, -4.0, 5.2, 2.5, Right),
            txt(RefToMaster, -4.0, 8.6, 2.0, Right),
            pin_txt(1, 1.2, 1.8),
            pin_txt(2, 1.2, 10.4),
            pin_txt(3, 9.2, 1.8),
            pin_txt(4, 9.2, 10.4),
            pin_txt(5, 17.2, 1.8),
            pin_txt(6, 17.2, 10.4),
        ],
    ));
    let mut gb = vec![];
    for i in 0..3 {
        let x = 8.0 * i as f32;
        gb.extend([
            l(x, 0.0, x, 4.0),
            l(x - 0.8, 3.2, x + 0.8, 4.8),
            l(x - 0.8, 4.8, x + 0.8, 3.2),
            l(x, 9.0, x - 2.6, 4.6),
            l(x, 9.0, x, 10.5),
            rect(x - 1.2, 10.5, x + 1.2, 13.5),
            l(x, 13.5, x, 8.0),
        ]);
    }
    gb.push(dash(-1.3, 7.0, 14.7, 7.0));
    v.push(sym(
        "BREAKER_3P",
        "Circuit-breakers",
        "3P motor protection breaker",
        SymKind::Normal,
        gb,
        vec![
            node(1, 0.0, 0.0),
            node(2, 0.0, 8.0),
            node(3, 8.0, 0.0),
            node(4, 8.0, 8.0),
            node(5, 16.0, 0.0),
            node(6, 16.0, 8.0),
        ],
        vec![
            txt(DeviceTag, -4.0, 6.0, 2.5, Right),
            txt(RefToSlave, -4.0, 9.6, 2.0, Right),
            pin_txt(1, 1.2, 1.8),
            pin_txt(2, 1.2, 15.0),
            pin_txt(3, 9.2, 1.8),
            pin_txt(4, 9.2, 15.0),
            pin_txt(5, 17.2, 1.8),
            pin_txt(6, 17.2, 15.0),
        ],
    ));
    v.push(sym(
        "MOTOR_3P",
        "Motors",
        "Motor 3-phase",
        SymKind::Normal,
        vec![
            l(0.0, 0.0, 0.0, 5.0),
            l(0.0, 5.0, 3.6, 7.6),
            l(8.0, 0.0, 8.0, 5.0),
            l(16.0, 0.0, 16.0, 5.0),
            l(16.0, 5.0, 12.4, 7.6),
            circ(8.0, 11.0, 6.0),
            label(8.0, 9.8, 4.0, "M"),
            label(8.0, 13.6, 2.4, "3~"),
        ],
        vec![node(1, 0.0, 0.0), node(2, 8.0, 0.0), node(3, 16.0, 0.0)],
        vec![
            txt(DeviceTag, -2.0, 11.0, 2.5, Right),
            txt(Function, -2.0, 14.4, 2.0, Right),
            pin_txt(1, 1.2, 2.0),
            pin_txt(2, 9.2, 2.0),
            pin_txt(3, 17.2, 2.0),
        ],
    ));
    v.push(sym(
        "TERMINAL",
        "Terminals",
        "Terminal",
        SymKind::Terminal,
        vec![
            l(0.0, 0.0, 0.0, 2.6),
            circ(0.0, 4.0, 1.4),
            l(0.0, 5.4, 0.0, 8.0),
        ],
        vec![node(1, 0.0, 0.0), node(2, 0.0, 8.0)],
        vec![
            txt(DeviceTag, -2.4, 4.0, 2.0, Right),
            TextSlot {
                ttype: PinName,
                x: 2.2,
                y: 4.0,
                h: 2.0,
                align: Left,
                node: Some(1),
                text: String::new(),
            },
        ],
    ));
    let mut pbn = no_contact(0.0);
    pbn.extend([
        dash(-1.3, 6.0, -6.0, 6.0),
        l(-6.0, 4.0, -6.0, 8.0),
        l(-6.0, 4.0, -5.0, 4.0),
        l(-6.0, 8.0, -5.0, 8.0),
    ]);
    v.push(sym(
        "PB_NO",
        "Command devices",
        "NO push button",
        SymKind::Normal,
        pbn,
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![
            txt(DeviceTag, -7.5, 4.8, 2.5, Right),
            txt(Function, -7.5, 8.4, 2.0, Right),
            pin_txt(1, 1.2, 1.8),
            pin_txt(2, 1.2, 10.4),
        ],
    ));
    let mut pbc = nc_contact(0.0);
    pbc.extend([
        dash(1.0, 6.0, -4.0, 6.0),
        l(-4.0, 4.0, -4.0, 8.0),
        l(-4.0, 4.0, -3.0, 4.0),
        l(-4.0, 8.0, -3.0, 8.0),
    ]);
    v.push(sym(
        "PB_NC",
        "Command devices",
        "NC push button",
        SymKind::Normal,
        pbc,
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![
            txt(DeviceTag, -5.5, 4.8, 2.5, Right),
            txt(Function, -5.5, 8.4, 2.0, Right),
            pin_txt(1, 3.2, 1.8),
            pin_txt(2, 1.2, 10.4),
        ],
    ));
    v.push(sym(
        "LAMP",
        "Signalling",
        "Indicator lamp",
        SymKind::Normal,
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            circ(0.0, 6.0, 3.0),
            l(-2.1, 3.9, 2.1, 8.1),
            l(-2.1, 8.1, 2.1, 3.9),
            l(0.0, 9.0, 0.0, 12.0),
        ],
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![
            txt(DeviceTag, -4.0, 4.8, 2.5, Right),
            txt(Function, -4.0, 8.4, 2.0, Right),
            pin_txt(1, 1.2, 1.4),
            pin_txt(2, 1.2, 10.8),
        ],
    ));
    v.push(sym(
        "FUSE",
        "Protection",
        "Fuse / miniature breaker",
        SymKind::Normal,
        vec![l(0.0, 0.0, 0.0, 12.0), rect(-1.4, 3.0, 1.4, 9.0)],
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![
            txt(DeviceTag, -3.0, 6.0, 2.5, Right),
            pin_txt(1, 1.8, 1.6),
            pin_txt(2, 1.8, 10.6),
        ],
    ));
    v.push(sym(
        "PSU",
        "Power supplies",
        "Power supply AC/DC",
        SymKind::Normal,
        vec![
            rect(-4.0, 5.0, 12.0, 19.0),
            l(-4.0, 19.0, 12.0, 5.0),
            l(0.0, 0.0, 0.0, 5.0),
            l(8.0, 0.0, 8.0, 5.0),
            l(0.0, 19.0, 0.0, 24.0),
            l(8.0, 19.0, 8.0, 24.0),
            label(0.5, 9.0, 3.0, "~"),
            label(7.5, 15.5, 3.0, "="),
        ],
        vec![
            node(1, 0.0, 0.0),
            node(2, 8.0, 0.0),
            node(3, 0.0, 24.0),
            node(4, 8.0, 24.0),
        ],
        vec![
            txt(DeviceTag, -5.5, 12.0, 2.5, Right),
            pin_txt(1, 1.2, 2.2),
            pin_txt(2, 9.2, 2.2),
            pin_txt(3, 1.2, 22.0),
            pin_txt(4, 9.2, 22.0),
        ],
    ));
    v.push(sym(
        "SIGREF_OUT",
        "Signal references",
        "Signal reference, outgoing",
        SymKind::SignalRef,
        vec![
            l(0.0, 0.0, 3.0, 0.0),
            Graphic::Poly {
                pts: vec![[3.0, -1.8], [7.0, -1.8], [9.0, 0.0], [7.0, 1.8], [3.0, 1.8]],
                closed: true,
                fill: false,
            },
        ],
        vec![node(1, 0.0, 0.0)],
        vec![
            txt(SignalName, 3.0, -3.4, 2.5, Left),
            txt(SheetRef, 10.0, 0.0, 2.0, Left),
        ],
    ));
    v.push(sym(
        "SIGREF_IN",
        "Signal references",
        "Signal reference, incoming",
        SymKind::SignalRef,
        vec![
            l(-3.0, 0.0, 0.0, 0.0),
            Graphic::Poly {
                pts: vec![
                    [-12.0, -1.8],
                    [-5.0, -1.8],
                    [-3.0, 0.0],
                    [-5.0, 1.8],
                    [-12.0, 1.8],
                ],
                closed: true,
                fill: false,
            },
        ],
        vec![node(1, 0.0, 0.0)],
        vec![
            txt(SignalName, -11.5, -3.4, 2.5, Left),
            txt(SheetRef, -11.0, 0.0, 1.9, Left),
        ],
    ));
    extra_symbols(&mut v);
    legend_symbols(&mut v);
    mv_panel_symbols(&mut v);
    v
}

/// Add built-in symbols a linked library lacks (by name); returns how many were added.
/// The library file itself is not changed until the user saves it.
pub fn add_missing_symbols(lib: &mut Library) -> usize {
    let mut n = 0;
    for s in symbols() {
        if lib.symbol(&s.name).is_none() {
            lib.symbols.push(s);
            n += 1;
        }
    }
    n
}

/// Arc as a polyline (degrees, 0° = +x, 90° = +y downwards on the sheet).
fn arc(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> Graphic {
    let n = 12;
    let pts = (0..=n)
        .map(|i| {
            let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect();
    Graphic::Poly {
        pts,
        closed: false,
        fill: false,
    }
}
fn poly(pts: &[[f32; 2]], closed: bool, fill: bool) -> Graphic {
    Graphic::Poly {
        pts: pts.to_vec(),
        closed,
        fill,
    }
}
fn lbl(x: f32, y: f32, h: f32, t: &str) -> Graphic {
    label(x, y, h, t)
}

/// A symbol with nodes at `pts` (numbered 1..), a device tag at `tag` and pin names beside
/// every node.
fn simple(
    v: &mut Vec<SymbolDef>,
    name: &str,
    class: &str,
    desc: &str,
    g: Vec<Graphic>,
    pts: &[[f32; 2]],
    tag: [f32; 2],
) {
    use TextType::*;
    let min_y = pts.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    let nodes: Vec<SymNode> = pts
        .iter()
        .enumerate()
        .map(|(i, p)| node(i as u32 + 1, p[0], p[1]))
        .collect();
    let mut texts = vec![
        txt(DeviceTag, tag[0], tag[1], 2.5, Align::Right),
        txt(Function, tag[0], tag[1] + 3.4, 2.0, Align::Right),
    ];
    for (i, p) in pts.iter().enumerate() {
        let dy = if (p[1] - min_y).abs() < 0.01 {
            1.8
        } else {
            -1.6
        };
        texts.push(pin_txt(i as u32 + 1, p[0] + 1.2, p[1] + dy));
    }
    v.push(sym(name, class, desc, SymKind::Normal, g, nodes, texts));
}

/// Two-pin vertical symbol from (0,0) to (0,len) with the body in between.
fn two(
    v: &mut Vec<SymbolDef>,
    name: &str,
    class: &str,
    desc: &str,
    body: Vec<Graphic>,
    len: f32,
    tag_x: f32,
) {
    simple(
        v,
        name,
        class,
        desc,
        body,
        &[[0.0, 0.0], [0.0, len]],
        [tag_x, len / 2.0 - 1.0],
    );
}

/// More IEC 60617-style symbols (original drawings): passive parts, semiconductors, sources,
/// meters, earthing, transformers, switching and protection, sensors, signalling, connectors,
/// PLC and single-line (HV) symbols.
fn extra_symbols(v: &mut Vec<SymbolDef>) {
    let pas = "Passive components";
    let semi = "Semiconductors";
    let src = "Sources & meters";
    let ea = "Earthing";
    let tr = "Transformers";
    let sw = "Switches & contacts";
    let prot = "Protection";
    let sen = "Sensors";
    let sig = "Signalling";
    let act = "Actuators & loads";
    let con = "Connectors";
    let plc = "PLC & general";
    let hv = "Single line (HV/MV)";

    // ── passive ──
    two(
        v,
        "RESISTOR",
        pas,
        "Resistor",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-1.5, 3.0, 1.5, 9.0),
            l(0.0, 9.0, 0.0, 12.0),
        ],
        12.0,
        -3.0,
    );
    two(
        v,
        "RESISTOR_VAR",
        pas,
        "Variable resistor",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-1.5, 3.0, 1.5, 9.0),
            l(0.0, 9.0, 0.0, 12.0),
            l(-3.0, 9.5, 3.0, 2.5),
            poly(&[[3.0, 2.5], [1.6, 3.0], [2.5, 4.0]], true, true),
        ],
        12.0,
        -4.0,
    );
    simple(
        v,
        "POTENTIOMETER",
        pas,
        "Potentiometer",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-1.5, 3.0, 1.5, 9.0),
            l(0.0, 9.0, 0.0, 12.0),
            l(4.0, 8.0, 1.5, 8.0),
            poly(&[[1.5, 8.0], [2.8, 7.3], [2.8, 8.7]], true, true),
        ],
        &[[0.0, 0.0], [0.0, 12.0], [4.0, 8.0]],
        [-3.0, 5.0],
    );
    two(
        v,
        "CAPACITOR",
        pas,
        "Capacitor",
        vec![
            l(0.0, 0.0, 0.0, 5.3),
            l(-3.0, 5.3, 3.0, 5.3),
            l(-3.0, 6.7, 3.0, 6.7),
            l(0.0, 6.7, 0.0, 12.0),
        ],
        12.0,
        -4.0,
    );
    two(
        v,
        "CAPACITOR_POL",
        pas,
        "Capacitor, polarised",
        vec![
            l(0.0, 0.0, 0.0, 5.3),
            l(-3.0, 5.3, 3.0, 5.3),
            rect(-3.0, 6.7, 3.0, 7.4),
            l(0.0, 7.4, 0.0, 12.0),
            lbl(2.6, 3.6, 2.2, "+"),
        ],
        12.0,
        -4.0,
    );
    let mut ind = vec![l(0.0, 0.0, 0.0, 2.0), l(0.0, 10.0, 0.0, 12.0)];
    for i in 0..4 {
        ind.push(arc(0.0, 3.0 + 2.0 * i as f32, 1.0, -90.0, 90.0));
    }
    two(v, "INDUCTOR", pas, "Inductor / reactor", ind, 12.0, -2.5);

    // ── semiconductors ──
    let diode = |x: f32| {
        vec![
            l(x, 0.0, x, 4.0),
            poly(&[[x - 2.0, 4.0], [x + 2.0, 4.0], [x, 7.5]], true, false),
            l(x - 2.0, 7.5, x + 2.0, 7.5),
            l(x, 7.5, x, 12.0),
        ]
    };
    two(v, "DIODE", semi, "Diode", diode(0.0), 12.0, -3.0);
    let mut led = diode(0.0);
    led.extend([
        l(2.2, 5.4, 4.6, 3.4),
        poly(&[[4.6, 3.4], [3.4, 3.6], [4.2, 4.5]], true, true),
        l(2.6, 7.0, 5.0, 5.0),
        poly(&[[5.0, 5.0], [3.8, 5.2], [4.6, 6.1]], true, true),
    ]);
    two(v, "LED", semi, "Light-emitting diode", led, 12.0, -3.0);
    let mut z = diode(0.0);
    z.extend([l(2.0, 7.5, 2.7, 6.7), l(-2.0, 7.5, -2.7, 8.3)]);
    two(v, "ZENER", semi, "Zener diode", z, 12.0, -3.0);
    simple(
        v,
        "TRANSISTOR_NPN",
        semi,
        "Transistor NPN",
        vec![
            circ(5.5, 8.0, 4.6),
            l(0.0, 8.0, 4.0, 8.0),
            l(4.0, 5.0, 4.0, 11.0),
            l(4.0, 6.5, 8.0, 3.4),
            l(8.0, 3.4, 8.0, 0.0),
            l(4.0, 9.5, 8.0, 12.6),
            poly(&[[8.0, 12.6], [6.4, 12.4], [7.2, 11.2]], true, true),
            l(8.0, 12.6, 8.0, 8.0),
        ],
        &[[0.0, 8.0], [8.0, 0.0], [8.0, 16.0]],
        [-1.0, 5.0],
    );
    simple(
        v,
        "THYRISTOR",
        semi,
        "Thyristor",
        {
            let mut g = diode(0.0);
            g.push(l(2.0, 7.5, 4.0, 10.0));
            g
        },
        &[[0.0, 0.0], [0.0, 12.0], [4.0, 12.0]],
        [-3.0, 5.0],
    );

    // ── sources & meters ──
    let round = |t: &str| {
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            circ(0.0, 6.0, 3.0),
            lbl(0.0, 6.0, 2.6, t),
            l(0.0, 9.0, 0.0, 12.0),
        ]
    };
    two(
        v,
        "SOURCE_DC",
        src,
        "Voltage source DC",
        round("="),
        12.0,
        -4.0,
    );
    two(
        v,
        "SOURCE_AC",
        src,
        "Voltage source AC",
        round("~"),
        12.0,
        -4.0,
    );
    two(v, "AMMETER", src, "Ammeter", round("A"), 12.0, -4.0);
    two(v, "VOLTMETER", src, "Voltmeter", round("V"), 12.0, -4.0);
    two(v, "WATTMETER", src, "Wattmeter", round("W"), 12.0, -4.0);
    two(
        v,
        "FREQ_METER",
        src,
        "Frequency meter",
        round("Hz"),
        12.0,
        -4.0,
    );
    two(
        v,
        "KWH_METER",
        src,
        "Energy meter (kWh)",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-4.0, 3.0, 4.0, 9.0),
            l(-4.0, 4.6, 4.0, 4.6),
            lbl(0.0, 6.9, 2.0, "kWh"),
            l(0.0, 9.0, 0.0, 12.0),
        ],
        12.0,
        -5.0,
    );
    two(
        v,
        "BATTERY",
        src,
        "Battery / cell",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            l(-3.0, 4.0, 3.0, 4.0),
            rect(-1.5, 5.2, 1.5, 5.6),
            l(-3.0, 6.8, 3.0, 6.8),
            rect(-1.5, 8.0, 1.5, 8.4),
            l(0.0, 8.4, 0.0, 12.0),
            lbl(3.4, 2.6, 2.2, "+"),
        ],
        12.0,
        -4.0,
    );

    // ── earthing (one connection) ──
    let earth = |y: f32| {
        vec![
            l(0.0, 0.0, 0.0, y),
            l(-3.0, y, 3.0, y),
            l(-2.0, y + 1.2, 2.0, y + 1.2),
            l(-1.0, y + 2.4, 1.0, y + 2.4),
        ]
    };
    simple(
        v,
        "EARTH",
        ea,
        "Earth",
        earth(4.0),
        &[[0.0, 0.0]],
        [-4.0, 4.0],
    );
    let mut pe = earth(4.0);
    pe.push(circ(0.0, 5.2, 3.8));
    simple(
        v,
        "PROTECTIVE_EARTH",
        ea,
        "Protective earth (PE)",
        pe,
        &[[0.0, 0.0]],
        [-5.0, 4.0],
    );
    simple(
        v,
        "CHASSIS",
        ea,
        "Frame / chassis",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            l(-3.0, 4.0, 3.0, 4.0),
            l(-3.0, 4.0, -4.5, 6.0),
            l(0.0, 4.0, -1.5, 6.0),
            l(3.0, 4.0, 1.5, 6.0),
        ],
        &[[0.0, 0.0]],
        [-5.0, 4.0],
    );
    simple(
        v,
        "FUNCTIONAL_EARTH",
        ea,
        "Functional earth / clean earth",
        {
            let mut g = earth(4.0);
            g.push(lbl(4.6, 5.0, 2.0, "FE"));
            g
        },
        &[[0.0, 0.0]],
        [-4.0, 4.0],
    );

    // ── transformers ──
    simple(
        v,
        "TRANSFORMER_SL",
        tr,
        "Transformer, two windings (single line)",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            circ(0.0, 7.5, 4.5),
            circ(0.0, 12.5, 4.5),
            l(0.0, 17.0, 0.0, 20.0),
        ],
        &[[0.0, 0.0], [0.0, 20.0]],
        [-6.0, 9.0],
    );
    simple(
        v,
        "TRANSFORMER_DYN",
        tr,
        "Transformer Dyn (single line)",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            circ(0.0, 7.5, 4.5),
            circ(0.0, 12.5, 4.5),
            l(0.0, 17.0, 0.0, 20.0),
            poly(&[[0.0, 5.0], [-1.6, 7.6], [1.6, 7.6]], true, false),
            l(0.0, 13.0, 0.0, 14.8),
            l(0.0, 13.0, -1.4, 12.0),
            l(0.0, 13.0, 1.4, 12.0),
        ],
        &[[0.0, 0.0], [0.0, 20.0]],
        [-6.0, 9.0],
    );
    let mut ctl = vec![
        l(0.0, 0.0, 0.0, 5.0),
        l(8.0, 0.0, 8.0, 5.0),
        l(-1.0, 8.6, 9.0, 8.6),
        l(-1.0, 9.6, 9.0, 9.6),
        l(0.0, 13.0, 0.0, 20.0),
        l(8.0, 13.0, 8.0, 20.0),
    ];
    for i in 0..4 {
        ctl.push(arc(1.0 + 2.0 * i as f32, 5.0, 1.0, 0.0, 180.0));
        ctl.push(arc(1.0 + 2.0 * i as f32, 13.0, 1.0, 180.0, 360.0));
    }
    simple(
        v,
        "TRANSFORMER_CTRL",
        tr,
        "Control transformer (4 pins)",
        ctl,
        &[[0.0, 0.0], [8.0, 0.0], [0.0, 20.0], [8.0, 20.0]],
        [-2.0, 8.0],
    );
    simple(
        v,
        "CURRENT_TRANSFORMER",
        tr,
        "Current transformer",
        vec![
            l(0.0, 0.0, 0.0, 12.0),
            circ(0.0, 6.0, 3.0),
            l(2.6, 4.5, 8.0, 4.0),
            l(2.6, 7.5, 8.0, 8.0),
        ],
        &[[0.0, 0.0], [0.0, 12.0], [8.0, 4.0], [8.0, 8.0]],
        [-4.0, 5.0],
    );
    simple(
        v,
        "VOLTAGE_TRANSFORMER",
        tr,
        "Voltage transformer",
        vec![
            l(0.0, 0.0, 0.0, 2.0),
            circ(0.0, 5.0, 3.0),
            circ(0.0, 9.0, 3.0),
            l(0.0, 12.0, 0.0, 8.0),
        ],
        &[[0.0, 0.0], [0.0, 16.0]],
        [-4.0, 6.0],
    );

    // ── switches & contacts ──
    simple(
        v,
        "CONTACT_CO",
        sw,
        "Changeover contact",
        vec![
            l(0.0, 12.0, 0.0, 8.0),
            l(0.0, 8.0, -3.4, 4.0),
            l(-4.0, 0.0, -4.0, 4.0),
            l(-4.0, 4.0, -3.0, 4.0),
            l(4.0, 0.0, 4.0, 4.0),
        ],
        &[[0.0, 12.0], [-4.0, 0.0], [4.0, 0.0]],
        [-6.0, 7.0],
    );
    let mut ton = no_contact(0.0);
    ton.extend([
        l(-1.3, 5.6, -4.0, 5.6),
        l(-1.0, 6.6, -4.0, 6.6),
        arc(-5.0, 6.1, 1.2, 90.0, 270.0),
    ]);
    two(
        v,
        "CONTACT_NO_TON",
        sw,
        "NO contact, delayed on make",
        ton,
        12.0,
        -7.0,
    );
    let mut tof = nc_contact(0.0);
    tof.extend([
        l(1.6, 5.6, -2.0, 5.6),
        l(1.9, 6.6, -2.0, 6.6),
        arc(-3.0, 6.1, 1.2, 90.0, 270.0),
    ]);
    two(
        v,
        "CONTACT_NC_TOF",
        sw,
        "NC contact, delayed on break",
        tof,
        12.0,
        -5.0,
    );
    let mut ls = no_contact(0.0);
    ls.push(poly(&[[-1.3, 6.0], [-3.3, 4.8], [-3.3, 7.2]], true, false));
    two(
        v,
        "LIMIT_SWITCH_NO",
        sw,
        "Position switch NO",
        ls,
        12.0,
        -4.5,
    );
    let mut lsc = nc_contact(0.0);
    lsc.push(poly(&[[1.5, 6.0], [-0.5, 4.8], [-0.5, 7.2]], true, false));
    two(
        v,
        "LIMIT_SWITCH_NC",
        sw,
        "Position switch NC",
        lsc,
        12.0,
        -2.5,
    );
    let mut es = nc_contact(0.0);
    es.extend([
        dash(1.0, 6.0, -4.0, 6.0),
        arc(-4.0, 6.0, 2.6, 90.0, 270.0),
        l(-4.0, 3.4, -4.0, 8.6),
    ]);
    two(
        v,
        "EMERGENCY_STOP",
        sw,
        "Emergency stop (mushroom, latching)",
        es,
        12.0,
        -7.5,
    );
    let mut sel = no_contact(0.0);
    sel.extend([
        dash(-1.3, 6.0, -6.0, 6.0),
        l(-7.0, 4.0, -6.0, 4.0),
        l(-6.0, 4.0, -6.0, 8.0),
        l(-6.0, 8.0, -5.0, 8.0),
    ]);
    two(
        v,
        "SELECTOR_SWITCH",
        sw,
        "Selector switch, maintained",
        sel,
        12.0,
        -8.0,
    );
    let mut key = no_contact(0.0);
    key.extend([
        dash(-1.3, 6.0, -5.0, 6.0),
        circ(-6.2, 6.0, 1.2),
        l(-7.4, 6.0, -9.0, 6.0),
        l(-8.4, 6.0, -8.4, 7.0),
    ]);
    two(v, "KEY_SWITCH", sw, "Key-operated switch", key, 12.0, -10.0);
    let mut pr = no_contact(0.0);
    pr.extend([
        dash(-1.3, 6.0, -5.0, 6.0),
        rect(-9.0, 4.0, -5.0, 8.0),
        lbl(-7.0, 6.0, 2.2, "P"),
    ]);
    two(
        v,
        "PRESSURE_SWITCH",
        sen,
        "Pressure switch NO",
        pr,
        12.0,
        -10.0,
    );
    let mut fl = no_contact(0.0);
    fl.extend([
        dash(-1.3, 6.0, -5.0, 6.0),
        circ(-6.5, 6.0, 1.5),
        l(-9.0, 8.5, -4.0, 8.5),
    ]);
    two(v, "FLOAT_SWITCH", sen, "Float switch NO", fl, 12.0, -9.5);
    let mut ts = no_contact(0.0);
    ts.extend([
        dash(-1.3, 6.0, -5.0, 6.0),
        rect(-9.0, 4.0, -5.0, 8.0),
        lbl(-7.0, 6.0, 2.2, "θ"),
    ]);
    two(
        v,
        "THERMOSTAT",
        sen,
        "Temperature switch NO",
        ts,
        12.0,
        -10.0,
    );
    let mut fs = no_contact(0.0);
    fs.extend([
        dash(-1.3, 6.0, -5.0, 6.0),
        rect(-9.0, 4.0, -5.0, 8.0),
        lbl(-7.0, 6.0, 2.0, "F"),
    ]);
    two(v, "FLOW_SWITCH", sen, "Flow switch NO", fs, 12.0, -10.0);
    let poles = |n: usize, mark: &dyn Fn(f32) -> Vec<Graphic>| {
        let mut g = vec![];
        for i in 0..n {
            let x = 8.0 * i as f32;
            g.extend(no_contact(x));
            g.extend(mark(x));
        }
        if n > 1 {
            g.push(dash(-1.3, 6.0, 8.0 * (n - 1) as f32 - 1.3, 6.0));
        }
        g
    };
    let pole_pts = |n: usize| {
        (0..n)
            .flat_map(|i| [[8.0 * i as f32, 0.0], [8.0 * i as f32, 12.0]])
            .collect::<Vec<_>>()
    };
    let cross = |x: f32| vec![l(x - 0.8, 3.2, x + 0.8, 4.8), l(x - 0.8, 4.8, x + 0.8, 3.2)];
    let bar = |x: f32| vec![l(x - 1.0, 4.0, x + 1.0, 4.0)];
    simple(
        v,
        "CIRCUIT_BREAKER_1P",
        prot,
        "Circuit-breaker 1-pole (MCB)",
        poles(1, &cross),
        &pole_pts(1),
        [-4.0, 5.0],
    );
    simple(
        v,
        "CIRCUIT_BREAKER_2P",
        prot,
        "Circuit-breaker 2-pole",
        poles(2, &cross),
        &pole_pts(2),
        [-4.0, 5.0],
    );
    simple(
        v,
        "CIRCUIT_BREAKER_4P",
        prot,
        "Circuit-breaker 4-pole",
        poles(4, &cross),
        &pole_pts(4),
        [-4.0, 5.0],
    );
    let mut rcd = poles(2, &cross);
    rcd.extend([
        dash(6.7, 6.0, 12.0, 6.0),
        Graphic::Circle {
            c: [14.0, 6.0],
            r: 2.0,
            fill: false,
        },
        l(12.0, 6.0, 16.0, 6.0),
    ]);
    simple(
        v,
        "RCD_2P",
        prot,
        "Residual current device 2-pole (RCD)",
        rcd,
        &pole_pts(2),
        [-4.0, 5.0],
    );
    simple(
        v,
        "DISCONNECTOR_1P",
        sw,
        "Disconnector / isolator 1-pole",
        poles(1, &bar),
        &pole_pts(1),
        [-4.0, 5.0],
    );
    simple(
        v,
        "DISCONNECTOR_3P",
        sw,
        "Disconnector / isolator 3-pole",
        poles(3, &bar),
        &pole_pts(3),
        [-4.0, 5.0],
    );
    let load_sw = |x: f32| vec![circ(x, 3.4, 0.6)];
    simple(
        v,
        "SWITCH_DISCONNECTOR_3P",
        sw,
        "Switch-disconnector 3-pole",
        poles(3, &load_sw),
        &pole_pts(3),
        [-4.0, 5.0],
    );
    simple(
        v,
        "SWITCH_2P",
        sw,
        "Switch 2-pole",
        poles(2, &|_| vec![]),
        &pole_pts(2),
        [-4.0, 5.0],
    );
    let mut ol = vec![rect(-2.5, 3.5, 18.5, 8.5)];
    for i in 0..3 {
        let x = 8.0 * i as f32;
        ol.extend([
            l(x, 0.0, x, 4.5),
            poly(
                &[[x, 4.5], [x + 1.4, 4.5], [x + 1.4, 7.5], [x, 7.5]],
                false,
                false,
            ),
            l(x, 7.5, x, 12.0),
        ]);
    }
    simple(
        v,
        "OVERLOAD_3P",
        prot,
        "Thermal overload relay 3-pole",
        ol,
        &pole_pts(3),
        [-4.0, 5.0],
    );
    let mut olc = nc_contact(0.0);
    olc.extend([
        dash(1.0, 6.0, -3.5, 6.0),
        rect(-6.5, 4.5, -3.5, 7.5),
        poly(
            &[
                [-6.5, 6.0],
                [-5.5, 6.0],
                [-5.5, 5.0],
                [-4.5, 5.0],
                [-4.5, 7.0],
                [-3.5, 7.0],
            ],
            false,
            false,
        ),
    ]);
    two(
        v,
        "OVERLOAD_NC",
        prot,
        "Overload relay contact NC",
        olc,
        12.0,
        -8.0,
    );
    let mut f3 = vec![];
    for i in 0..3 {
        let x = 8.0 * i as f32;
        f3.extend([l(x, 0.0, x, 12.0), rect(x - 1.4, 3.0, x + 1.4, 9.0)]);
    }
    simple(
        v,
        "FUSE_3P",
        prot,
        "Fuses 3-pole",
        f3,
        &pole_pts(3),
        [-3.0, 5.0],
    );
    let mut fsw = no_contact(0.0);
    fsw.push(rect(-2.6, 4.6, -0.6, 8.2));
    two(v, "FUSE_SWITCH", prot, "Fuse-switch", fsw, 12.0, -4.5);
    two(
        v,
        "SURGE_ARRESTER",
        prot,
        "Surge arrester (SPD)",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-1.8, 3.0, 1.8, 9.0),
            l(0.0, 9.0, 0.0, 12.0),
            l(0.0, 4.0, 0.0, 6.8),
            poly(&[[-0.9, 6.6], [0.9, 6.6], [0.0, 8.2]], true, true),
        ],
        12.0,
        -3.5,
    );
    let mut tc = vec![
        l(0.0, 0.0, 0.0, 4.0),
        rect(-4.0, 4.0, 4.0, 8.0),
        l(0.0, 8.0, 0.0, 12.0),
        rect(-7.0, 4.0, -4.0, 8.0),
    ];
    tc.extend([l(-7.0, 4.0, -4.0, 8.0), l(-7.0, 8.0, -4.0, 4.0)]);
    two(
        v,
        "COIL_TON",
        "Coils",
        "Coil, delayed on energising",
        tc,
        12.0,
        -8.0,
    );
    let mut tf = vec![
        l(0.0, 0.0, 0.0, 4.0),
        rect(-4.0, 4.0, 4.0, 8.0),
        l(0.0, 8.0, 0.0, 12.0),
        rect(-7.0, 4.0, -4.0, 8.0),
    ];
    tf.push(rect(-6.2, 5.2, -4.8, 6.8));
    two(
        v,
        "COIL_TOF",
        "Coils",
        "Coil, delayed on de-energising",
        tf,
        12.0,
        -8.0,
    );
    two(
        v,
        "COIL_LATCH",
        "Coils",
        "Coil, latching relay",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-4.0, 4.0, 4.0, 8.0),
            l(-4.0, 8.0, 4.0, 4.0),
            l(0.0, 8.0, 0.0, 12.0),
        ],
        12.0,
        -5.5,
    );
    simple(
        v,
        "PROTECTION_RELAY",
        prot,
        "Protection relay (general, e.g. 50/51)",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-5.0, 4.0, 13.0, 12.0),
            lbl(4.0, 8.0, 2.6, "I>"),
            l(8.0, 0.0, 8.0, 4.0),
            l(0.0, 12.0, 0.0, 8.0),
            l(8.0, 12.0, 8.0, 8.0),
        ],
        &[[0.0, 0.0], [8.0, 0.0], [0.0, 16.0], [8.0, 16.0]],
        [-6.0, 7.0],
    );

    // ── sensors ──
    simple(
        v,
        "PROXIMITY_SENSOR",
        sen,
        "Proximity sensor, 3-wire",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            l(4.0, 0.0, 4.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            rect(-2.0, 4.0, 10.0, 14.0),
            poly(
                &[[4.0, 6.4], [6.6, 9.0], [4.0, 11.6], [1.4, 9.0]],
                true,
                false,
            ),
            l(2.4, 9.0, 5.6, 9.0),
        ],
        &[[0.0, 0.0], [4.0, 0.0], [8.0, 0.0]],
        [-3.0, 8.0],
    );
    simple(
        v,
        "PHOTOELECTRIC_SENSOR",
        sen,
        "Photoelectric sensor, 3-wire",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            l(4.0, 0.0, 4.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            rect(-2.0, 4.0, 10.0, 14.0),
            l(1.0, 11.0, 5.0, 7.0),
            poly(&[[5.0, 7.0], [3.6, 7.3], [4.7, 8.4]], true, true),
            l(4.0, 11.0, 8.0, 7.0),
            poly(&[[8.0, 7.0], [6.6, 7.3], [7.7, 8.4]], true, true),
        ],
        &[[0.0, 0.0], [4.0, 0.0], [8.0, 0.0]],
        [-3.0, 8.0],
    );
    two(
        v,
        "TEMP_SENSOR",
        sen,
        "Temperature sensor (RTD, e.g. PT100)",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-1.5, 3.0, 1.5, 9.0),
            l(0.0, 9.0, 0.0, 12.0),
            l(-3.0, 10.0, 3.0, 2.0),
            l(3.0, 2.0, 5.0, 2.0),
            lbl(5.0, 4.4, 2.0, "θ"),
        ],
        12.0,
        -4.0,
    );
    simple(
        v,
        "TRANSMITTER_4_20",
        sen,
        "Transmitter 4–20 mA, 2-wire",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            circ(4.0, 9.0, 5.5),
            lbl(4.0, 8.0, 2.2, "PT"),
            lbl(4.0, 11.0, 1.6, "4-20mA"),
        ],
        &[[0.0, 0.0], [8.0, 0.0]],
        [-3.0, 8.0],
    );

    // ── signalling ──
    two(
        v,
        "BUZZER",
        sig,
        "Buzzer",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            arc(0.0, 8.0, 4.0, 180.0, 360.0),
            l(-4.0, 8.0, 4.0, 8.0),
            l(0.0, 8.0, 0.0, 12.0),
        ],
        12.0,
        -5.0,
    );
    two(
        v,
        "HORN",
        sig,
        "Horn / siren",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-1.5, 3.0, 1.5, 5.0),
            poly(
                &[[-1.5, 5.0], [1.5, 5.0], [4.0, 9.0], [-4.0, 9.0]],
                true,
                false,
            ),
            l(0.0, 9.0, 0.0, 12.0),
        ],
        12.0,
        -5.0,
    );
    two(
        v,
        "BELL",
        sig,
        "Bell",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            arc(0.0, 8.0, 4.0, 180.0, 360.0),
            l(-4.0, 8.0, 4.0, 8.0),
            circ(0.0, 9.0, 1.0),
            l(0.0, 10.0, 0.0, 12.0),
        ],
        12.0,
        -5.0,
    );
    let mut fl2 = vec![
        l(0.0, 0.0, 0.0, 3.0),
        circ(0.0, 6.0, 3.0),
        l(-2.1, 3.9, 2.1, 8.1),
        l(-2.1, 8.1, 2.1, 3.9),
        l(0.0, 9.0, 0.0, 12.0),
    ];
    fl2.extend([
        l(3.6, 3.0, 5.0, 2.0),
        l(3.8, 6.0, 5.6, 6.0),
        l(3.6, 9.0, 5.0, 10.0),
    ]);
    two(
        v,
        "LAMP_FLASH",
        sig,
        "Indicator lamp, flashing",
        fl2,
        12.0,
        -4.0,
    );
    two(
        v,
        "BEACON",
        sig,
        "Beacon / stack light",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-3.0, 3.0, 3.0, 9.0),
            l(-3.0, 9.0, 3.0, 3.0),
            l(-3.0, 3.0, 3.0, 9.0),
            l(0.0, 9.0, 0.0, 12.0),
        ],
        12.0,
        -4.0,
    );

    // ── actuators & loads ──
    simple(
        v,
        "MOTOR_1P",
        "Motors",
        "Motor single-phase",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            circ(0.0, 8.0, 5.0),
            lbl(0.0, 6.8, 3.6, "M"),
            lbl(0.0, 10.4, 2.2, "1~"),
            l(0.0, 13.0, 0.0, 8.0),
        ],
        &[[0.0, 0.0], [0.0, 16.0]],
        [-6.0, 7.0],
    );
    simple(
        v,
        "MOTOR_DC",
        "Motors",
        "Motor DC",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            circ(0.0, 8.0, 5.0),
            lbl(0.0, 6.8, 3.6, "M"),
            lbl(0.0, 10.4, 2.2, "="),
            l(0.0, 13.0, 0.0, 8.0),
        ],
        &[[0.0, 0.0], [0.0, 16.0]],
        [-6.0, 7.0],
    );
    simple(
        v,
        "GENERATOR_3P",
        "Motors",
        "Generator 3-phase",
        vec![
            l(0.0, 0.0, 0.0, 5.0),
            l(8.0, 0.0, 8.0, 5.0),
            l(16.0, 0.0, 16.0, 5.0),
            l(0.0, 5.0, 3.6, 7.6),
            l(16.0, 5.0, 12.4, 7.6),
            circ(8.0, 11.0, 6.0),
            lbl(8.0, 9.8, 4.0, "G"),
            lbl(8.0, 13.6, 2.4, "3~"),
        ],
        &[[0.0, 0.0], [8.0, 0.0], [16.0, 0.0]],
        [-2.0, 10.0],
    );
    simple(
        v,
        "FAN",
        act,
        "Fan",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            circ(0.0, 8.0, 5.0),
            poly(&[[0.0, 8.0], [-3.0, 5.6], [-1.0, 5.0]], true, false),
            poly(&[[0.0, 8.0], [3.0, 10.4], [1.0, 11.0]], true, false),
            l(0.0, 13.0, 0.0, 8.0),
        ],
        &[[0.0, 0.0], [0.0, 16.0]],
        [-6.0, 7.0],
    );
    two(
        v,
        "HEATER",
        act,
        "Heating element",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-4.0, 3.0, 4.0, 9.0),
            l(-4.0, 5.0, 4.0, 5.0),
            l(-4.0, 7.0, 4.0, 7.0),
            l(0.0, 9.0, 0.0, 12.0),
        ],
        12.0,
        -5.0,
    );
    two(
        v,
        "SOLENOID_VALVE",
        act,
        "Solenoid valve",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-4.0, 4.0, 4.0, 8.0),
            l(-4.0, 8.0, 4.0, 4.0),
            l(0.0, 8.0, 0.0, 12.0),
            dash(4.0, 6.0, 6.0, 6.0),
            poly(
                &[[6.0, 4.0], [12.0, 8.0], [12.0, 4.0], [6.0, 8.0]],
                true,
                false,
            ),
        ],
        12.0,
        -5.5,
    );
    two(
        v,
        "BRAKE",
        act,
        "Brake (electromechanical)",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-4.0, 4.0, 4.0, 8.0),
            l(0.0, 8.0, 0.0, 12.0),
            dash(4.0, 6.0, 6.0, 6.0),
            l(6.0, 3.0, 6.0, 9.0),
            l(7.0, 3.0, 7.0, 9.0),
        ],
        12.0,
        -5.5,
    );
    simple(
        v,
        "LOAD",
        act,
        "Load (general)",
        vec![
            l(0.0, 0.0, 0.0, 8.0),
            poly(&[[-2.0, 8.0], [2.0, 8.0], [0.0, 12.0]], true, true),
        ],
        &[[0.0, 0.0]],
        [-3.0, 6.0],
    );
    simple(
        v,
        "VFD",
        act,
        "Frequency converter / drive",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(16.0, 0.0, 16.0, 4.0),
            rect(-3.0, 4.0, 19.0, 18.0),
            l(-3.0, 18.0, 19.0, 4.0),
            lbl(2.0, 8.0, 2.6, "~"),
            lbl(14.0, 14.0, 2.6, "~"),
            l(0.0, 18.0, 0.0, 24.0),
            l(8.0, 18.0, 8.0, 24.0),
            l(16.0, 18.0, 16.0, 24.0),
        ],
        &[
            [0.0, 0.0],
            [8.0, 0.0],
            [16.0, 0.0],
            [0.0, 24.0],
            [8.0, 24.0],
            [16.0, 24.0],
        ],
        [-4.0, 10.0],
    );
    simple(
        v,
        "SOFT_STARTER",
        act,
        "Soft starter",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(16.0, 0.0, 16.0, 4.0),
            rect(-3.0, 4.0, 19.0, 18.0),
            poly(&[[4.0, 14.0], [8.0, 8.0], [12.0, 8.0]], false, false),
            l(0.0, 18.0, 0.0, 24.0),
            l(8.0, 18.0, 8.0, 24.0),
            l(16.0, 18.0, 16.0, 24.0),
        ],
        &[
            [0.0, 0.0],
            [8.0, 0.0],
            [16.0, 0.0],
            [0.0, 24.0],
            [8.0, 24.0],
            [16.0, 24.0],
        ],
        [-4.0, 10.0],
    );
    simple(
        v,
        "UPS",
        act,
        "UPS",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            rect(-3.0, 4.0, 11.0, 18.0),
            lbl(4.0, 9.0, 2.6, "UPS"),
            rect(1.0, 12.5, 7.0, 15.0),
            l(0.0, 18.0, 0.0, 24.0),
            l(8.0, 18.0, 8.0, 24.0),
        ],
        &[[0.0, 0.0], [8.0, 0.0], [0.0, 24.0], [8.0, 24.0]],
        [-4.0, 10.0],
    );

    // ── connectors ──
    two(
        v,
        "SOCKET_OUTLET",
        con,
        "Socket outlet",
        vec![
            l(0.0, 0.0, 0.0, 6.0),
            arc(0.0, 10.0, 4.0, 180.0, 360.0),
            l(-4.0, 10.0, -5.0, 10.0),
            l(4.0, 10.0, 5.0, 10.0),
            l(0.0, 10.0, 0.0, 12.0),
        ],
        12.0,
        -6.0,
    );
    two(
        v,
        "PLUG_SOCKET",
        con,
        "Plug and socket (mated)",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            Graphic::Rect {
                a: [-0.8, 4.0],
                b: [0.8, 6.4],
                fill: true,
            },
            arc(0.0, 8.6, 2.2, 180.0, 360.0),
            l(0.0, 8.6, 0.0, 12.0),
        ],
        12.0,
        -3.5,
    );
    two(
        v,
        "CONNECTOR_PIN",
        con,
        "Connector pin (male)",
        vec![
            l(0.0, 0.0, 0.0, 5.0),
            Graphic::Rect {
                a: [-0.8, 5.0],
                b: [0.8, 8.0],
                fill: true,
            },
            l(0.0, 8.0, 0.0, 12.0),
        ],
        12.0,
        -2.5,
    );
    two(
        v,
        "CONNECTOR_SOCKET",
        con,
        "Connector socket (female)",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            arc(0.0, 6.0, 2.0, 180.0, 360.0),
            l(0.0, 6.0, 0.0, 12.0),
        ],
        12.0,
        -3.0,
    );
    two(
        v,
        "CABLE_SHIELD",
        con,
        "Cable shield (screen)",
        vec![
            l(0.0, 0.0, 0.0, 12.0),
            Graphic::Circle {
                c: [0.0, 6.0],
                r: 2.4,
                fill: false,
            },
            dash(2.4, 6.0, 5.0, 6.0),
        ],
        12.0,
        -3.5,
    );

    // ── PLC & general ──
    let card = |io: &str, below: bool| {
        let mut g = vec![rect(-3.0, 4.0, 27.0, 14.0), lbl(12.0, 9.0, 2.6, io)];
        let mut pts = vec![];
        for i in 0..4 {
            let x = 8.0 * i as f32;
            if below {
                g.push(l(x, 14.0, x, 20.0));
                pts.push([x, 20.0]);
            } else {
                g.push(l(x, 0.0, x, 4.0));
                pts.push([x, 0.0]);
            }
        }
        (g, pts)
    };
    let (g, p) = card("DI", false);
    simple(
        v,
        "PLC_DI4",
        plc,
        "PLC digital inputs (4)",
        g,
        &p,
        [-4.0, 8.0],
    );
    let (g, p) = card("DO", true);
    simple(
        v,
        "PLC_DO4",
        plc,
        "PLC digital outputs (4)",
        g,
        &p,
        [-4.0, 8.0],
    );
    let (g, p) = card("AI", false);
    simple(
        v,
        "PLC_AI4",
        plc,
        "PLC analogue inputs (4)",
        g,
        &p,
        [-4.0, 8.0],
    );
    let (g, p) = card("AO", true);
    simple(
        v,
        "PLC_AO4",
        plc,
        "PLC analogue outputs (4)",
        g,
        &p,
        [-4.0, 8.0],
    );
    simple(
        v,
        "BLACK_BOX_4",
        plc,
        "Black box (general device, 4 pins)",
        vec![
            rect(-4.0, 4.0, 12.0, 8.0),
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(0.0, 16.0, 0.0, 20.0),
            l(8.0, 16.0, 8.0, 20.0),
        ],
        &[[0.0, 0.0], [8.0, 0.0], [0.0, 20.0], [8.0, 20.0]],
        [-5.0, 9.0],
    );
    simple(
        v,
        "BLACK_BOX_2",
        plc,
        "Black box (general device, 2 pins)",
        vec![
            rect(-4.0, 4.0, 4.0, 12.0),
            l(0.0, 0.0, 0.0, 4.0),
            l(0.0, 12.0, 0.0, 8.0),
        ],
        &[[0.0, 0.0], [0.0, 16.0]],
        [-5.0, 7.0],
    );

    // ── single line (HV / MV) ──
    two(
        v,
        "HV_BREAKER",
        hv,
        "Circuit-breaker (single line)",
        vec![
            l(0.0, 0.0, 0.0, 5.0),
            rect(-3.0, 5.0, 3.0, 11.0),
            l(0.0, 11.0, 0.0, 8.0),
        ],
        16.0,
        -4.0,
    );
    two(
        v,
        "HV_BREAKER_WD",
        hv,
        "Withdrawable circuit-breaker (single line)",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            l(-1.4, 3.0, 0.0, 4.4),
            l(1.4, 3.0, 0.0, 4.4),
            l(0.0, 4.4, 0.0, 5.0),
            rect(-3.0, 5.0, 3.0, 11.0),
            l(0.0, 11.0, 0.0, 11.6),
            l(-1.4, 13.0, 0.0, 11.6),
            l(1.4, 13.0, 0.0, 11.6),
            l(0.0, 13.0, 0.0, 8.0),
        ],
        16.0,
        -4.0,
    );
    two(
        v,
        "HV_DISCONNECTOR",
        hv,
        "Disconnector (single line)",
        vec![
            l(0.0, 0.0, 0.0, 5.0),
            l(-2.0, 5.0, 2.0, 5.0),
            l(0.0, 11.0, -3.0, 5.6),
            l(0.0, 11.0, 0.0, 8.0),
        ],
        16.0,
        -4.0,
    );
    let mut es2 = vec![
        l(0.0, 0.0, 0.0, 5.0),
        l(-2.0, 5.0, 2.0, 5.0),
        l(0.0, 11.0, -3.0, 5.6),
        l(0.0, 11.0, 0.0, 13.0),
    ];
    es2.extend([
        l(-3.0, 13.0, 3.0, 13.0),
        l(-2.0, 14.2, 2.0, 14.2),
        l(-1.0, 15.4, 1.0, 15.4),
    ]);
    simple(
        v,
        "HV_EARTH_SWITCH",
        hv,
        "Earthing switch (single line)",
        es2,
        &[[0.0, 0.0]],
        [-4.0, 7.0],
    );
    two(
        v,
        "HV_LOAD_SWITCH",
        hv,
        "Switch-disconnector (single line)",
        vec![
            l(0.0, 0.0, 0.0, 5.0),
            circ(0.0, 5.0, 0.8),
            l(-2.0, 4.2, 2.0, 4.2),
            l(0.0, 11.0, -3.0, 5.6),
            l(0.0, 11.0, 0.0, 8.0),
        ],
        16.0,
        -4.0,
    );
    two(
        v,
        "HV_FUSE",
        hv,
        "HV fuse (single line)",
        vec![
            l(0.0, 0.0, 0.0, 8.0),
            rect(-1.6, 4.0, 1.6, 12.0),
            Graphic::Rect {
                a: [-1.6, 4.0],
                b: [1.6, 5.4],
                fill: true,
            },
        ],
        16.0,
        -3.0,
    );
    two(
        v,
        "CABLE_TERMINATION",
        hv,
        "Cable sealing end",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            poly(&[[-2.5, 4.0], [2.5, 4.0], [0.0, 8.0]], true, false),
            l(0.0, 8.0, 0.0, 12.0),
        ],
        12.0,
        -3.5,
    );
    two(
        v,
        "BUSBAR_SECTION",
        hv,
        "Busbar section (horizontal bar)",
        vec![
            Graphic::Rect {
                a: [-10.0, -0.4],
                b: [10.0, 0.4],
                fill: true,
            },
            l(0.0, 0.0, 0.0, 12.0),
        ],
        12.0,
        -11.0,
    );
    two(
        v,
        "HV_CT",
        hv,
        "Current transformer (single line)",
        vec![l(0.0, 0.0, 0.0, 12.0), circ(0.0, 6.0, 2.4)],
        12.0,
        -3.5,
    );
    simple(
        v,
        "HV_VT",
        hv,
        "Voltage transformer (single line)",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            circ(0.0, 6.6, 2.6),
            circ(0.0, 9.4, 2.6),
        ],
        &[[0.0, 0.0]],
        [-3.5, 6.0],
    );
}

/// Symbols found in the legend of a 110 V DC switchboard drawing set (LV withdrawable breakers,
/// breaker releases and accessories, panel meters, test terminals, monitoring relays …).
/// Original drawings in IEC 60617 style.
fn legend_symbols(v: &mut Vec<SymbolDef>) {
    let sw = "Switches & contacts";
    let prot = "Protection";
    let src = "Sources & meters";
    let sig = "Signalling";
    let acc = "Breaker accessories";
    let term = "Terminals";
    let plc = "PLC & general";
    let tr = "Transformers";
    let round = |t: &str, h: f32| {
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            circ(0.0, 6.0, 3.0),
            lbl(0.0, 6.0, h, t),
            l(0.0, 9.0, 0.0, 12.0),
        ]
    };
    let boxed = |t: &str| {
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-4.0, 4.0, 4.0, 8.0),
            lbl(0.0, 6.0, 2.2, t),
            l(0.0, 8.0, 0.0, 12.0),
        ]
    };
    // plug-in contact pair (chevrons) on a vertical conductor at x between y and y+1.4
    let plug = |x: f32, y: f32| {
        vec![
            l(x - 1.2, y, x, y + 1.2),
            l(x + 1.2, y, x, y + 1.2),
            l(x - 1.2, y + 1.6, x, y + 2.8),
            l(x + 1.2, y + 1.6, x, y + 2.8),
        ]
    };
    let cross = |x: f32| vec![l(x - 0.8, 3.2, x + 0.8, 4.8), l(x - 0.8, 4.8, x + 0.8, 3.2)];

    // ── LV breakers & switches ──
    let mut wd = vec![];
    for i in 0..3 {
        let x = 8.0 * i as f32;
        wd.extend([
            l(x, 0.0, x, 1.0),
            l(x, 3.8, x, 6.0),
            l(x, 10.0, x, 12.2),
            l(x, 10.0, x - 2.6, 5.6),
            l(x, 15.0, x, 8.0),
        ]);
        wd.extend([l(x - 0.8, 5.2, x + 0.8, 6.8), l(x - 0.8, 6.8, x + 0.8, 5.2)]);
        wd.extend(plug(x, 1.0));
        wd.extend(plug(x, 12.2));
    }
    wd.push(dash(-1.3, 8.0, 14.7, 8.0));
    simple(
        v,
        "BREAKER_3P_WD",
        prot,
        "Circuit-breaker 3-pole, withdrawable (plug-in)",
        wd,
        &[
            [0.0, 0.0],
            [0.0, 16.0],
            [8.0, 0.0],
            [8.0, 16.0],
            [16.0, 0.0],
            [16.0, 16.0],
        ],
        [-4.0, 7.0],
    );
    let mut sd1 = no_contact(0.0);
    sd1.extend([circ(0.0, 3.4, 0.6), l(-1.0, 4.0, 1.0, 4.0)]);
    two(
        v,
        "SWITCH_DISCONNECTOR_1P",
        sw,
        "Switch-disconnector 1-pole",
        sd1,
        12.0,
        -4.0,
    );
    let mut tm = vec![];
    for i in 0..2 {
        let x = 8.0 * i as f32;
        tm.extend(no_contact(x));
        tm.extend(cross(x));
        tm.push(poly(
            &[
                [x - 1.3, 9.0],
                [x - 3.3, 9.0],
                [x - 3.3, 11.0],
                [x - 1.3, 11.0],
            ],
            false,
            false,
        ));
    }
    tm.push(dash(-1.3, 6.0, 6.7, 6.0));
    simple(
        v,
        "MCB_2P_TM",
        prot,
        "MCB 2-pole, thermal-magnetic release",
        tm,
        &[[0.0, 0.0], [0.0, 12.0], [8.0, 0.0], [8.0, 12.0]],
        [-4.0, 5.0],
    );
    let mut cno = no_contact(0.0);
    cno.push(arc(0.0, 4.0, 1.0, 180.0, 360.0));
    two(
        v,
        "CONTACTOR_MAIN_NO",
        sw,
        "Contactor main contact NO",
        cno,
        12.0,
        -4.0,
    );
    let mut cnc = nc_contact(0.0);
    cnc.push(arc(0.0, 4.0, 1.0, 180.0, 360.0));
    two(
        v,
        "CONTACTOR_MAIN_NC",
        sw,
        "Contactor main contact NC",
        cnc,
        12.0,
        -3.0,
    );
    let mut nct = nc_contact(0.0);
    nct.extend([
        l(1.6, 5.6, 4.6, 5.6),
        l(1.9, 6.6, 4.6, 6.6),
        arc(5.6, 6.1, 1.2, 270.0, 450.0),
    ]);
    two(
        v,
        "CONTACT_NC_TON",
        sw,
        "NC contact, delayed on opening",
        nct,
        12.0,
        -3.0,
    );
    simple(
        v,
        "LIMIT_SWITCH_CO",
        sw,
        "Position switch, changeover",
        vec![
            l(0.0, 12.0, 0.0, 8.0),
            l(0.0, 8.0, -3.4, 4.0),
            l(-4.0, 0.0, -4.0, 4.0),
            l(-4.0, 4.0, -3.0, 4.0),
            l(4.0, 0.0, 4.0, 4.0),
            poly(&[[-2.0, 6.0], [-5.0, 4.8], [-5.0, 7.2]], true, false),
        ],
        &[[0.0, 12.0], [-4.0, 0.0], [4.0, 0.0]],
        [-6.0, 9.0],
    );
    let mut esk = nc_contact(0.0);
    esk.extend([
        dash(1.0, 6.0, -4.0, 6.0),
        arc(-4.0, 6.0, 2.6, 90.0, 270.0),
        l(-4.0, 3.4, -4.0, 8.6),
        circ(-8.0, 6.0, 1.2),
        l(-9.2, 6.0, -10.8, 6.0),
        l(-10.2, 6.0, -10.2, 7.0),
    ]);
    two(
        v,
        "EMERGENCY_STOP_KEY",
        sw,
        "Emergency stop, key release",
        esk,
        12.0,
        -11.5,
    );
    let mut ssr = no_contact(0.0);
    ssr.extend([
        dash(-1.3, 6.0, -6.0, 6.0),
        l(-7.0, 4.0, -6.0, 4.0),
        l(-6.0, 4.0, -6.0, 8.0),
        l(-6.0, 8.0, -5.0, 8.0),
        poly(
            &[[-4.0, 3.0], [-3.4, 2.2], [-2.8, 3.0], [-2.2, 2.2]],
            false,
            false,
        ),
    ]);
    two(
        v,
        "SELECTOR_SPRING_RETURN",
        sw,
        "Selector switch, spring return",
        ssr,
        12.0,
        -8.0,
    );
    let mut pbl = no_contact(0.0);
    pbl.extend([
        dash(-1.3, 6.0, -6.0, 6.0),
        l(-6.0, 4.0, -6.0, 8.0),
        l(-6.0, 4.0, -5.0, 4.0),
        l(-6.0, 8.0, -5.0, 8.0),
    ]);
    pbl.extend([
        l(8.0, 0.0, 8.0, 3.0),
        circ(8.0, 6.0, 3.0),
        l(5.9, 3.9, 10.1, 8.1),
        l(5.9, 8.1, 10.1, 3.9),
        l(8.0, 9.0, 8.0, 12.0),
        dash(1.0, 6.0, 5.0, 6.0),
    ]);
    simple(
        v,
        "PB_ILLUMINATED",
        sw,
        "Push button NO, illuminated",
        pbl,
        &[[0.0, 0.0], [0.0, 12.0], [8.0, 0.0], [8.0, 12.0]],
        [-7.0, 4.0],
    );

    // ── breaker releases & accessories ──
    two(
        v,
        "RELEASE_MN",
        acc,
        "Undervoltage release (MN)",
        boxed("U<"),
        12.0,
        -5.0,
    );
    two(
        v,
        "RELEASE_MNR",
        acc,
        "Undervoltage release, time-delayed (MNR)",
        {
            let mut g = boxed("U<");
            g.extend([
                rect(-7.0, 4.0, -4.0, 8.0),
                l(-7.0, 4.0, -4.0, 8.0),
                l(-7.0, 8.0, -4.0, 4.0),
            ]);
            g
        },
        12.0,
        -8.0,
    );
    two(
        v,
        "RELEASE_MX",
        acc,
        "Shunt trip release (MX)",
        boxed("MX"),
        12.0,
        -5.0,
    );
    two(
        v,
        "RELEASE_XF",
        acc,
        "Closing coil (XF)",
        boxed("XF"),
        12.0,
        -5.0,
    );
    two(
        v,
        "SPRING_MOTOR",
        acc,
        "Spring-charging motor",
        round("M", 2.6),
        12.0,
        -4.0,
    );
    simple(
        v,
        "MOTOR_MECHANISM",
        acc,
        "Motor mechanism (remote open/close)",
        vec![
            rect(-4.0, 4.0, 28.0, 8.0),
            lbl(12.0, 9.0, 3.4, "M"),
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(16.0, 0.0, 16.0, 4.0),
            l(24.0, 0.0, 24.0, 4.0),
            l(0.0, 16.0, 0.0, 20.0),
            l(16.0, 16.0, 16.0, 20.0),
        ],
        &[
            [0.0, 0.0],
            [8.0, 0.0],
            [16.0, 0.0],
            [24.0, 0.0],
            [0.0, 20.0],
            [16.0, 20.0],
        ],
        [-5.0, 9.0],
    );
    two(
        v,
        "LATCH_DEVICE",
        acc,
        "Latching device (mechanical)",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-4.0, 4.0, 4.0, 8.0),
            l(-2.5, 7.0, 0.0, 5.0),
            l(0.0, 5.0, 2.5, 7.0),
            l(0.0, 8.0, 0.0, 12.0),
        ],
        12.0,
        -5.0,
    );
    two(
        v,
        "COIL_REMANENCE",
        "Coils",
        "Coil, impulse / remanence relay",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-4.0, 4.0, 4.0, 8.0),
            Graphic::Rect {
                a: [-4.0, 4.0],
                b: [-2.6, 8.0],
                fill: true,
            },
            l(0.0, 8.0, 0.0, 12.0),
        ],
        12.0,
        -5.5,
    );
    simple(
        v,
        "ACCESSORY",
        acc,
        "Accessory marker (BOM item without circuit)",
        vec![
            dash(-3.0, 0.0, 3.0, 0.0),
            dash(3.0, 0.0, 3.0, 4.0),
            dash(3.0, 4.0, -3.0, 4.0),
            dash(-3.0, 4.0, -3.0, 0.0),
            lbl(0.0, 2.0, 1.8, "Acc"),
        ],
        &[[0.0, 0.0]],
        [-4.0, 1.0],
    );

    // ── meters ──
    two(
        v,
        "DUAL_VOLTMETER",
        src,
        "Dual voltmeter",
        round("V/V", 1.8),
        12.0,
        -4.0,
    );
    two(
        v,
        "DUAL_FREQ_METER",
        src,
        "Dual frequency meter",
        round("F/F", 1.8),
        12.0,
        -4.0,
    );
    two(
        v,
        "PF_METER",
        src,
        "Power-factor meter",
        round("cosφ", 1.5),
        12.0,
        -4.0,
    );
    two(
        v,
        "VAR_METER",
        src,
        "Reactive power meter",
        round("var", 1.8),
        12.0,
        -4.0,
    );
    two(
        v,
        "HOUR_COUNTER",
        src,
        "Hour counter",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-3.0, 3.0, 3.0, 9.0),
            lbl(0.0, 6.0, 2.4, "h"),
            l(0.0, 9.0, 0.0, 12.0),
        ],
        12.0,
        -4.0,
    );
    simple(
        v,
        "SYNCHROSCOPE",
        src,
        "Synchroscope",
        vec![
            circ(4.0, 9.0, 4.5),
            l(1.8, 11.0, 6.2, 7.0),
            poly(&[[6.2, 7.0], [5.0, 7.3], [5.8, 8.1]], true, true),
            l(0.0, 0.0, 0.0, 5.4),
            l(8.0, 0.0, 8.0, 5.4),
        ],
        &[[0.0, 0.0], [8.0, 0.0]],
        [-2.0, 8.0],
    );
    simple(
        v,
        "DIGITAL_METER",
        src,
        "Digital panel meter (measuring input + aux supply)",
        vec![
            rect(-4.0, 4.0, 12.0, 12.0),
            rect(-2.0, 5.4, 10.0, 9.0),
            lbl(4.0, 7.2, 2.2, "888"),
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(0.0, 12.0, 0.0, 8.0),
            l(8.0, 12.0, 8.0, 8.0),
        ],
        &[[0.0, 0.0], [0.0, 16.0], [8.0, 0.0], [8.0, 16.0]],
        [-5.0, 7.0],
    );
    simple(
        v,
        "POWER_METER",
        src,
        "Digital power meter (PM), 3 voltages + aux supply",
        vec![
            rect(-4.0, 4.0, 28.0, 14.0),
            lbl(12.0, 9.0, 3.0, "PM"),
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(16.0, 0.0, 16.0, 4.0),
            l(24.0, 0.0, 24.0, 4.0),
            l(0.0, 14.0, 0.0, 8.0),
            l(8.0, 14.0, 8.0, 8.0),
        ],
        &[
            [0.0, 0.0],
            [8.0, 0.0],
            [16.0, 0.0],
            [24.0, 0.0],
            [0.0, 16.0],
            [8.0, 16.0],
        ],
        [-5.0, 8.0],
    );
    simple(
        v,
        "SHUNT_DC",
        src,
        "DC measuring shunt (4-terminal)",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-1.5, 4.0, 1.5, 12.0),
            l(0.0, 12.0, 0.0, 8.0),
            l(1.5, 4.0, 8.0, 4.0),
            l(1.5, 12.0, 8.0, 12.0),
        ],
        &[[0.0, 0.0], [0.0, 16.0], [8.0, 4.0], [8.0, 12.0]],
        [-3.0, 7.0],
    );

    // ── monitoring / protection relays ──
    two(
        v,
        "VOLTAGE_RELAY",
        prot,
        "Voltage monitoring relay",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-4.0, 4.0, 4.0, 8.0),
            lbl(0.0, 6.0, 2.0, "U<>"),
            l(0.0, 8.0, 0.0, 12.0),
        ],
        12.0,
        -5.0,
    );
    simple(
        v,
        "VOLTAGE_RELAY_3PH",
        prot,
        "Phase / voltage monitoring relay, 3-phase",
        vec![
            rect(-4.0, 4.0, 20.0, 12.0),
            lbl(8.0, 8.0, 2.4, "3~ U<>"),
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(16.0, 0.0, 16.0, 4.0),
        ],
        &[[0.0, 0.0], [8.0, 0.0], [16.0, 0.0]],
        [-5.0, 7.0],
    );
    simple(
        v,
        "PROTECTION_RELAY_F",
        prot,
        "Protection relay, multifunction (F)",
        vec![
            poly(
                &[
                    [-4.0, 4.0],
                    [8.0, 4.0],
                    [12.0, 8.0],
                    [8.0, 12.0],
                    [-4.0, 12.0],
                ],
                true,
                false,
            ),
            lbl(3.0, 8.0, 3.0, "F"),
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(0.0, 12.0, 0.0, 8.0),
            l(8.0, 12.0, 8.0, 8.0),
        ],
        &[[0.0, 0.0], [8.0, 0.0], [0.0, 16.0], [8.0, 16.0]],
        [-5.0, 7.0],
    );
    simple(
        v,
        "THERMOSTAT_MODULE",
        sig,
        "Thermostat module (L, N, heating 2, cooling 3)",
        vec![
            rect(-4.0, 4.0, 28.0, 12.0),
            lbl(12.0, 8.0, 2.6, "θ"),
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(16.0, 0.0, 16.0, 4.0),
            l(24.0, 0.0, 24.0, 4.0),
        ],
        &[[0.0, 0.0], [8.0, 0.0], [16.0, 0.0], [24.0, 0.0]],
        [-5.0, 7.0],
    );

    // ── signalling & loads ──
    two(
        v,
        "LAMP_TRANSFORMER",
        sig,
        "Indicator lamp with built-in transformer",
        {
            let mut g = vec![
                l(0.0, 0.0, 0.0, 3.0),
                circ(0.0, 6.0, 3.0),
                l(-2.1, 3.9, 2.1, 8.1),
                l(-2.1, 8.1, 2.1, 3.9),
                l(0.0, 9.0, 0.0, 12.0),
            ];
            g.extend([circ(5.2, 5.0, 1.4), circ(5.2, 7.2, 1.4)]);
            g
        },
        12.0,
        -4.0,
    );
    two(
        v,
        "CUBICLE_LIGHT",
        sig,
        "Cubicle lighting (lamp / fluorescent tube)",
        vec![
            l(0.0, 0.0, 0.0, 2.0),
            rect(-1.6, 2.0, 1.6, 10.0),
            l(-1.6, 3.0, 1.6, 3.0),
            l(-1.6, 9.0, 1.6, 9.0),
            l(0.0, 10.0, 0.0, 12.0),
        ],
        12.0,
        -3.0,
    );
    // boxed bank: three supply leads, a delta of three capacitors drawn inside
    let mut cb = vec![
        l(0.0, 0.0, 0.0, 4.0),
        l(8.0, 0.0, 8.0, 4.0),
        l(16.0, 0.0, 16.0, 4.0),
        rect(-4.0, 4.0, 20.0, 22.0),
    ];
    let (a, b, c) = ([2.0f32, 8.0f32], [14.0f32, 8.0f32], [8.0f32, 19.0f32]);
    let cap = |p: [f32; 2], q: [f32; 2]| {
        let (mx, my) = ((p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let len = (dx * dx + dy * dy).sqrt();
        let (ux, uy) = (dx / len, dy / len);
        let (nx, ny) = (-uy * 1.6, ux * 1.6);
        let g = 0.5;
        vec![
            l(p[0], p[1], mx - ux * g, my - uy * g),
            l(mx + ux * g, my + uy * g, q[0], q[1]),
            l(
                mx - ux * g + nx,
                my - uy * g + ny,
                mx - ux * g - nx,
                my - uy * g - ny,
            ),
            l(
                mx + ux * g + nx,
                my + uy * g + ny,
                mx + ux * g - nx,
                my + uy * g - ny,
            ),
        ]
    };
    cb.extend(cap(a, b));
    cb.extend(cap(b, c));
    cb.extend(cap(c, a));
    simple(
        v,
        "CAPACITOR_BANK_3P",
        "Passive components",
        "Capacitor bank, 3-phase (delta)",
        cb,
        &[[0.0, 0.0], [8.0, 0.0], [16.0, 0.0]],
        [-5.0, 12.0],
    );
    simple(
        v,
        "RECEPTACLE_1PNE",
        "Connectors",
        "Socket-outlet 1-phase + N + PE",
        vec![
            l(0.0, 0.0, 0.0, 6.0),
            l(8.0, 0.0, 8.0, 6.0),
            l(16.0, 0.0, 16.0, 4.0),
            arc(8.0, 10.0, 6.0, 180.0, 360.0),
            l(2.0, 10.0, 14.0, 10.0),
            l(16.0, 4.0, 14.0, 4.0),
            lbl(16.6, 6.8, 1.8, "PE"),
        ],
        &[[0.0, 0.0], [8.0, 0.0], [16.0, 0.0]],
        [-3.0, 6.0],
    );
    simple(
        v,
        "DCDC_CONVERTER",
        "Sources & meters",
        "DC/DC converter",
        vec![
            rect(-4.0, 4.0, 12.0, 20.0),
            l(-4.0, 20.0, 12.0, 4.0),
            lbl(0.0, 8.0, 2.6, "="),
            lbl(8.0, 16.0, 2.6, "="),
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(0.0, 20.0, 0.0, 24.0),
            l(8.0, 20.0, 8.0, 24.0),
        ],
        &[[0.0, 0.0], [8.0, 0.0], [0.0, 24.0], [8.0, 24.0]],
        [-5.0, 11.0],
    );

    // ── current transformers ──
    simple(
        v,
        "ZCT",
        tr,
        "Core-balance CT (zero-sequence / toroid)",
        vec![
            Graphic::Circle {
                c: [0.0, 8.0],
                r: 4.0,
                fill: false,
            },
            l(-1.6, 2.0, -1.6, 14.0),
            l(0.0, 2.0, 0.0, 14.0),
            l(1.6, 2.0, 1.6, 14.0),
            l(4.0, 8.0, 8.0, 8.0),
            l(8.0, 8.0, 8.0, 0.0),
            l(3.0, 10.6, 12.0, 10.6),
            l(12.0, 10.6, 12.0, 0.0),
        ],
        &[[8.0, 0.0], [12.0, 0.0]],
        [-5.0, 7.0],
    );
    let mut ict = vec![
        l(0.0, 0.0, 0.0, 2.0),
        l(0.0, 10.0, 0.0, 12.0),
        l(8.0, 0.0, 8.0, 2.0),
        l(8.0, 10.0, 8.0, 12.0),
        l(3.6, 2.0, 3.6, 10.0),
        l(4.4, 2.0, 4.4, 10.0),
    ];
    for i in 0..4 {
        ict.push(arc(0.0, 3.0 + 2.0 * i as f32, 1.0, -90.0, 90.0));
        ict.push(arc(8.0, 3.0 + 2.0 * i as f32, 1.0, 90.0, 270.0));
    }
    simple(
        v,
        "INTERPOSING_CT",
        tr,
        "Interposing CT",
        ict,
        &[[0.0, 0.0], [0.0, 12.0], [8.0, 0.0], [8.0, 12.0]],
        [-3.0, 5.0],
    );

    // ── terminals ──
    let tsym = |v: &mut Vec<SymbolDef>, name: &str, desc: &str, g: Vec<Graphic>| {
        v.push(sym(
            name,
            term,
            desc,
            SymKind::Terminal,
            g,
            vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
            vec![
                txt(TextType::DeviceTag, -2.6, 6.0, 2.0, Align::Right),
                TextSlot {
                    ttype: TextType::PinName,
                    x: 2.6,
                    y: 6.0,
                    h: 2.0,
                    align: Align::Left,
                    node: Some(1),
                    text: String::new(),
                },
            ],
        ));
    };
    tsym(
        v,
        "TERMINAL_FUSE",
        "Fuse terminal",
        vec![
            l(0.0, 0.0, 0.0, 1.6),
            circ(0.0, 2.6, 1.0),
            rect(-1.2, 4.0, 1.2, 8.0),
            l(0.0, 3.6, 0.0, 10.4),
            circ(0.0, 9.4, 1.0),
            l(0.0, 10.4, 0.0, 12.0),
        ],
    );
    tsym(
        v,
        "TERMINAL_DISCONNECT",
        "Disconnect (knife) terminal",
        vec![
            l(0.0, 0.0, 0.0, 1.6),
            circ(0.0, 2.6, 1.0),
            l(0.0, 3.6, 0.0, 4.6),
            l(0.0, 7.6, -1.8, 4.4),
            l(0.0, 7.6, 0.0, 8.4),
            circ(0.0, 9.4, 1.0),
            l(0.0, 10.4, 0.0, 12.0),
        ],
    );
    tsym(
        v,
        "TERMINAL_TEST",
        "Test terminal with sliding link",
        vec![
            l(0.0, 0.0, 0.0, 1.6),
            circ(0.0, 2.6, 1.0),
            circ(0.0, 9.4, 1.0),
            l(0.0, 10.4, 0.0, 12.0),
            rect(-0.7, 3.6, 0.7, 8.4),
            l(0.7, 6.0, 2.4, 6.0),
        ],
    );
    simple(
        v,
        "TEST_BLOCK",
        term,
        "Test block (4 circuits)",
        {
            let mut g = vec![
                dash(-3.0, 4.0, 27.0, 4.0),
                dash(27.0, 4.0, 27.0, 12.0),
                dash(27.0, 12.0, -3.0, 12.0),
                dash(-3.0, 12.0, -3.0, 4.0),
            ];
            for i in 0..4 {
                let x = 8.0 * i as f32;
                g.extend([
                    l(x, 0.0, x, 6.0),
                    circ(x, 7.0, 1.0),
                    circ(x, 9.0, 1.0),
                    l(x, 10.0, x, 8.0),
                ]);
            }
            g
        },
        &[
            [0.0, 0.0],
            [0.0, 16.0],
            [8.0, 0.0],
            [8.0, 16.0],
            [16.0, 0.0],
            [16.0, 16.0],
            [24.0, 0.0],
            [24.0, 16.0],
        ],
        [-4.0, 7.0],
    );
    simple(
        v,
        "TERMINAL_LINK",
        term,
        "Terminal jumper (link)",
        vec![
            l(0.0, 0.0, 0.0, 2.0),
            l(8.0, 0.0, 8.0, 2.0),
            l(0.0, 2.0, 8.0, 2.0),
            circ(0.0, 2.0, 0.5),
            circ(8.0, 2.0, 0.5),
        ],
        &[[0.0, 0.0], [8.0, 0.0]],
        [-2.0, 3.0],
    );

    // ── conductors, I/O, earthed arrester ──
    simple(
        v,
        "TWISTED_PAIR",
        "Connectors",
        "Twisted conductors (pair)",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            l(4.0, 0.0, 4.0, 3.0),
            l(0.0, 3.0, 4.0, 7.0),
            l(4.0, 3.0, 2.6, 4.4),
            l(1.4, 5.6, 0.0, 7.0),
            l(0.0, 7.0, 4.0, 11.0),
            l(4.0, 7.0, 2.6, 8.4),
            l(1.4, 9.6, 0.0, 11.0),
            l(0.0, 11.0, 0.0, 8.0),
            l(4.0, 11.0, 4.0, 8.0),
        ],
        &[[0.0, 0.0], [4.0, 0.0], [0.0, 16.0], [4.0, 16.0]],
        [-2.0, 7.0],
    );
    two(
        v,
        "IO_INPUT",
        plc,
        "I/O module, single input channel",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-4.0, 4.0, 4.0, 10.0),
            lbl(0.0, 7.0, 2.0, "IN"),
            poly(&[[-1.0, 2.0], [1.0, 2.0], [0.0, 3.6]], true, true),
            l(0.0, 10.0, 0.0, 12.0),
        ],
        12.0,
        -5.0,
    );
    two(
        v,
        "IO_OUTPUT",
        plc,
        "I/O module, single output channel",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            rect(-4.0, 4.0, 4.0, 10.0),
            lbl(0.0, 7.0, 2.0, "OUT"),
            poly(&[[-1.0, 3.6], [1.0, 3.6], [0.0, 2.0]], true, true),
            l(0.0, 10.0, 0.0, 12.0),
        ],
        12.0,
        -5.0,
    );
    simple(
        v,
        "SURGE_ARRESTER_EARTH",
        prot,
        "Surge arrester, earthed",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            rect(-1.8, 3.0, 1.8, 9.0),
            l(0.0, 4.0, 0.0, 6.8),
            poly(&[[-0.9, 6.6], [0.9, 6.6], [0.0, 8.2]], true, true),
            l(0.0, 9.0, 0.0, 11.0),
            l(-3.0, 11.0, 3.0, 11.0),
            l(-2.0, 12.2, 2.0, 12.2),
            l(-1.0, 13.4, 1.0, 13.4),
        ],
        &[[0.0, 0.0]],
        [-3.5, 5.0],
    );
}

/// Symbols from the MV outgoing-transformer panel drawing set (CT/VT circuits, MiCOM relay,
/// VCB master symbol, iC60 MCBs …). Original drawings in IEC 60617 style.
fn mv_panel_symbols(v: &mut Vec<SymbolDef>) {
    let prot = "Protection";
    let src = "Sources & meters";
    let sw = "Switches & contacts";
    let cross = |x: f32| vec![l(x - 0.8, 3.2, x + 0.8, 4.8), l(x - 0.8, 4.8, x + 0.8, 3.2)];
    let mcb_tm = |n: usize| {
        let mut g = vec![];
        for i in 0..n {
            let x = 8.0 * i as f32;
            g.extend(no_contact(x));
            g.extend(cross(x));
            g.push(poly(
                &[
                    [x - 1.3, 9.0],
                    [x - 3.3, 9.0],
                    [x - 3.3, 11.0],
                    [x - 1.3, 11.0],
                ],
                false,
                false,
            ));
        }
        if n > 1 {
            g.push(dash(-1.3, 6.0, 8.0 * (n - 1) as f32 - 1.3, 6.0));
        }
        g
    };
    let pts = |n: usize| {
        (0..n)
            .flat_map(|i| [[8.0 * i as f32, 0.0], [8.0 * i as f32, 12.0]])
            .collect::<Vec<_>>()
    };
    simple(
        v,
        "MCB_1P_TM",
        prot,
        "MCB 1-pole, thermal-magnetic release",
        mcb_tm(1),
        &pts(1),
        [-4.0, 5.0],
    );
    simple(
        v,
        "MCB_3P_TM",
        prot,
        "MCB 3-pole, thermal-magnetic release",
        mcb_tm(3),
        &pts(3),
        [-4.0, 5.0],
    );

    // CT secondary winding (one core): three half-loops between S1 and S2
    let mut ctw = vec![l(0.0, 0.0, 0.0, 3.0), l(0.0, 9.0, 0.0, 12.0)];
    for i in 0..3 {
        ctw.push(arc(0.0, 4.0 + 2.0 * i as f32, 1.0, 90.0, 270.0));
    }
    two(
        v,
        "CT_WINDING",
        "Transformers",
        "CT secondary winding (one core, S1-S2)",
        ctw,
        12.0,
        -3.0,
    );
    // current or voltage measuring element of a meter / relay (between two terminals)
    two(
        v,
        "MEASURING_ELEMENT",
        src,
        "Measuring element (current / voltage input of a meter or relay)",
        vec![
            l(0.0, 0.0, 0.0, 3.5),
            circ(0.0, 0.0, 0.5),
            rect(-1.5, 3.5, 1.5, 8.5),
            l(0.0, 8.5, 0.0, 12.0),
            circ(0.0, 12.0, 0.5),
        ],
        12.0,
        -3.0,
    );
    two(
        v,
        "PROTECTION_RELAY_2P",
        prot,
        "Protection relay, multifunction (aux supply)",
        vec![
            poly(
                &[
                    [-4.0, 4.0],
                    [4.0, 4.0],
                    [7.0, 8.0],
                    [4.0, 12.0],
                    [-4.0, 12.0],
                ],
                true,
                false,
            ),
            lbl(0.0, 8.0, 3.0, "F"),
            l(0.0, 0.0, 0.0, 4.0),
            l(0.0, 12.0, 0.0, 8.0),
        ],
        16.0,
        -5.0,
    );
    simple(
        v,
        "AMMETER_SELECTOR",
        sw,
        "Ammeter selector switch (L1-L2-L3-0)",
        vec![
            rect(-4.0, 4.0, 20.0, 8.0),
            circ(8.0, 10.0, 3.0),
            l(8.0, 10.0, 10.2, 7.8),
            lbl(8.0, 14.2, 1.8, "A-sel"),
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(16.0, 0.0, 16.0, 4.0),
            l(0.0, 16.0, 0.0, 20.0),
            l(8.0, 16.0, 8.0, 20.0),
            l(16.0, 16.0, 16.0, 20.0),
        ],
        &[
            [0.0, 0.0],
            [8.0, 0.0],
            [16.0, 0.0],
            [0.0, 20.0],
            [8.0, 20.0],
            [16.0, 20.0],
        ],
        [-5.0, 9.0],
    );
    let mut tnc = nc_contact(0.0);
    tnc.extend([
        dash(1.0, 6.0, -5.0, 6.0),
        rect(-9.0, 4.0, -5.0, 8.0),
        lbl(-7.0, 6.0, 2.2, "θ"),
    ]);
    two(
        v,
        "THERMOSTAT_NC",
        "Sensors",
        "Temperature switch NC (thermostat)",
        tnc,
        12.0,
        -10.0,
    );
    simple(
        v,
        "BUCHHOLZ_RELAY",
        prot,
        "Buchholz relay (alarm + trip contacts)",
        {
            let mut g = vec![
                dash(-4.0, 4.0, 20.0, 4.0),
                dash(20.0, 4.0, 20.0, 8.0),
                dash(20.0, 16.0, -4.0, 8.0),
                dash(-4.0, 16.0, -4.0, 4.0),
                lbl(8.0, 10.0, 2.0, "BUCHHOLZ"),
            ];
            for x in [0.0, 16.0] {
                g.extend([
                    l(x, 0.0, x, 5.0),
                    l(x, 16.0, x, 20.0),
                    l(x, 15.0, x - 2.2, 6.0),
                    l(x, 15.0, x, 8.0),
                ]);
            }
            g
        },
        &[[0.0, 0.0], [0.0, 20.0], [16.0, 0.0], [16.0, 20.0]],
        [-5.0, 9.0],
    );
    simple(
        v,
        "CONVERTER_AC_DC",
        src,
        "Converter / power supply AC to DC",
        vec![
            rect(-4.0, 4.0, 12.0, 20.0),
            l(-4.0, 20.0, 12.0, 4.0),
            lbl(0.0, 8.0, 2.6, "~"),
            lbl(8.0, 16.0, 2.6, "="),
            l(0.0, 0.0, 0.0, 4.0),
            l(8.0, 0.0, 8.0, 4.0),
            l(0.0, 20.0, 0.0, 24.0),
            l(8.0, 20.0, 8.0, 24.0),
        ],
        &[[0.0, 0.0], [8.0, 0.0], [0.0, 24.0], [8.0, 24.0]],
        [-5.0, 11.0],
    );
    two(
        v,
        "PLUG_IN",
        "Connectors",
        "Plug-in contact (male-female)",
        vec![
            l(0.0, 0.0, 0.0, 4.0),
            Graphic::Rect {
                a: [-0.8, 4.0],
                b: [0.8, 8.0],
                fill: true,
            },
            l(0.0, 8.0, 0.0, 12.0),
        ],
        12.0,
        -2.5,
    );
    two(
        v,
        "FUSE_STI",
        prot,
        "Control fuse (STI, fuse carrier)",
        vec![
            l(0.0, 0.0, 0.0, 3.0),
            l(0.0, 9.0, 0.0, 12.0),
            poly(
                &[[-1.0, 3.0], [1.4, 3.4], [1.0, 9.0], [-1.4, 8.6]],
                true,
                false,
            ),
            l(0.0, 3.2, 0.0, 8.8),
        ],
        12.0,
        -3.0,
    );
    let mut skl = no_contact(0.0);
    skl.extend([
        dash(-1.3, 6.0, -6.0, 6.0),
        l(-7.0, 4.0, -6.0, 4.0),
        l(-6.0, 4.0, -6.0, 8.0),
        l(-6.0, 8.0, -5.0, 8.0),
        circ(-9.0, 6.0, 1.2),
        l(-10.2, 6.0, -11.8, 6.0),
        l(-11.2, 6.0, -11.2, 7.0),
    ]);
    two(
        v,
        "SELECTOR_KEY",
        sw,
        "Selector switch with key lock",
        skl,
        12.0,
        -12.5,
    );
}

#[allow(clippy::too_many_arguments)]
fn comp(
    name: &str,
    kind: CompKind,
    part: &str,
    supplier: &str,
    desc: &str,
    class: &[&str],
    letter: &str,
    price: f64,
    attrs: &[(&str, &str)],
    pins: &[&str],
    gates: Vec<GateDef>,
) -> ComponentDef {
    ComponentDef {
        name: name.into(),
        version: 1,
        status: VersionStatus::Current,
        kind,
        part_number: part.into(),
        supplier: supplier.into(),
        description: desc.into(),
        class_path: class.iter().map(|s| s.to_string()).collect(),
        letter_code: letter.into(),
        price,
        attributes: attrs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<_, _>>(),
        pins: pins
            .iter()
            .enumerate()
            .map(|(i, n)| PinDef {
                no: i as u32 + 1,
                name: n.to_string(),
            })
            .collect(),
        gates,
        image_path: String::new(),
        picture: None,
    }
}

fn gate(no: u32, symbol: &str, map: &[(u32, u32)], slaves: &[u32]) -> GateDef {
    GateDef {
        no,
        symbol: symbol.into(),
        map: map.to_vec(),
        slaves: slaves.to_vec(),
    }
}

pub fn components() -> Vec<ComponentDef> {
    use CompKind::*;
    let sw = ["Switching devices", "Contactors"];
    let mut v = vec![
        comp(
            "CTR-09-24DC",
            Device,
            "OL-CT09-24D",
            "Generic Switchgear",
            "Contactor 3-pole 9 A AC-3, coil 24 V DC, 1 NO + 1 NC",
            &sw,
            "K",
            24.90,
            &[
                ("Rated current", "9 A"),
                ("Coil voltage", "24 V DC"),
                ("Power AC-3", "4 kW"),
            ],
            &[
                "A1", "A2", "1", "2", "3", "4", "5", "6", "13", "14", "21", "22",
            ],
            vec![
                gate(1, "COIL", &[(1, 1), (2, 2)], &[2, 3, 4]),
                gate(
                    2,
                    "CONTACT_3P",
                    &[(1, 3), (2, 4), (3, 5), (4, 6), (5, 7), (6, 8)],
                    &[],
                ),
                gate(3, "CONTACT_NO", &[(1, 9), (2, 10)], &[]),
                gate(4, "CONTACT_NC", &[(1, 11), (2, 12)], &[]),
            ],
        ),
        comp(
            "CTR-18-24DC",
            Device,
            "OL-CT18-24D",
            "Generic Switchgear",
            "Contactor 3-pole 18 A AC-3, coil 24 V DC, 1 NO",
            &sw,
            "K",
            41.50,
            &[
                ("Rated current", "18 A"),
                ("Coil voltage", "24 V DC"),
                ("Power AC-3", "7.5 kW"),
            ],
            &["A1", "A2", "1", "2", "3", "4", "5", "6", "13", "14"],
            vec![
                gate(1, "COIL", &[(1, 1), (2, 2)], &[2, 3]),
                gate(
                    2,
                    "CONTACT_3P",
                    &[(1, 3), (2, 4), (3, 5), (4, 6), (5, 7), (6, 8)],
                    &[],
                ),
                gate(3, "CONTACT_NO", &[(1, 9), (2, 10)], &[]),
            ],
        ),
        comp(
            "RLY-24DC-2NO",
            Device,
            "OL-RL2-24D",
            "Generic Relays",
            "Control relay, coil 24 V DC, 2 NO",
            &["Switching devices", "Relays"],
            "K",
            9.80,
            &[
                ("Coil voltage", "24 V DC"),
                ("Contact rating", "6 A 250 V AC"),
            ],
            &["A1", "A2", "13", "14", "23", "24"],
            vec![
                gate(1, "COIL", &[(1, 1), (2, 2)], &[2, 3]),
                gate(2, "CONTACT_NO", &[(1, 3), (2, 4)], &[]),
                gate(3, "CONTACT_NO", &[(1, 5), (2, 6)], &[]),
            ],
        ),
        comp(
            "MPCB-6.3A",
            Device,
            "OL-MP63",
            "Generic Switchgear",
            "Motor protection breaker 3-pole 4-6.3 A, 1 NO aux",
            &["Circuit-breakers", "Motor protection"],
            "Q",
            38.00,
            &[("Setting range", "4-6.3 A"), ("Breaking capacity", "50 kA")],
            &["1", "2", "3", "4", "5", "6", "13", "14"],
            vec![
                gate(
                    1,
                    "BREAKER_3P",
                    &[(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)],
                    &[2],
                ),
                gate(2, "CONTACT_NO", &[(1, 7), (2, 8)], &[]),
            ],
        ),
        comp(
            "MCB-1P-C6",
            Device,
            "OL-MCB-C6",
            "Generic Switchgear",
            "Miniature circuit breaker 1-pole C 6 A",
            &["Circuit-breakers", "Miniature breakers"],
            "F",
            6.40,
            &[("Rated current", "6 A"), ("Characteristic", "C")],
            &["1", "2"],
            vec![gate(1, "FUSE", &[(1, 1), (2, 2)], &[])],
        ),
        comp(
            "MOT-1.5KW-400V",
            Device,
            "OL-M15-4P",
            "Generic Drives",
            "Three-phase motor 1.5 kW 400 V, 4-pole",
            &["Motors"],
            "M",
            210.00,
            &[
                ("Power", "1.5 kW"),
                ("Voltage", "400 V"),
                ("Rated current", "3.4 A"),
            ],
            &["U1", "V1", "W1"],
            vec![gate(1, "MOTOR_3P", &[(1, 1), (2, 2), (3, 3)], &[])],
        ),
        comp(
            "TB-2.5-GY",
            Terminal,
            "OL-TB25-GY",
            "Generic Terminals",
            "Feed-through terminal 2.5 mm², grey",
            &["Terminals", "Feed-through"],
            "X",
            0.85,
            &[("Cross-section", "0.2-2.5 mm²"), ("Colour", "grey")],
            &["1"],
            vec![gate(1, "TERMINAL", &[(1, 1), (2, 1)], &[])],
        ),
        comp(
            "TB-2.5-BU",
            Terminal,
            "OL-TB25-BU",
            "Generic Terminals",
            "Feed-through terminal 2.5 mm², blue (N)",
            &["Terminals", "Feed-through"],
            "X",
            0.85,
            &[("Cross-section", "0.2-2.5 mm²"), ("Colour", "blue")],
            &["1"],
            vec![gate(1, "TERMINAL", &[(1, 1), (2, 1)], &[])],
        ),
        comp(
            "PB-NO-GN",
            Device,
            "OL-PB10-GN",
            "Generic Controls",
            "Push button, green, 1 NO",
            &["Command devices", "Push buttons"],
            "S",
            7.20,
            &[("Colour", "green")],
            &["13", "14"],
            vec![gate(1, "PB_NO", &[(1, 1), (2, 2)], &[])],
        ),
        comp(
            "PB-NC-RD",
            Device,
            "OL-PB01-RD",
            "Generic Controls",
            "Push button, red, 1 NC",
            &["Command devices", "Push buttons"],
            "S",
            7.20,
            &[("Colour", "red")],
            &["11", "12"],
            vec![gate(1, "PB_NC", &[(1, 1), (2, 2)], &[])],
        ),
        comp(
            "LMP-24V-GN",
            Device,
            "OL-LED24-GN",
            "Generic Controls",
            "Indicator lamp LED 24 V, green",
            &["Signalling", "Indicator lamps"],
            "P",
            5.60,
            &[("Voltage", "24 V AC/DC"), ("Colour", "green")],
            &["X1", "X2"],
            vec![gate(1, "LAMP", &[(1, 1), (2, 2)], &[])],
        ),
        comp(
            "LMP-24V-RD",
            Device,
            "OL-LED24-RD",
            "Generic Controls",
            "Indicator lamp LED 24 V, red",
            &["Signalling", "Indicator lamps"],
            "P",
            5.60,
            &[("Voltage", "24 V AC/DC"), ("Colour", "red")],
            &["X1", "X2"],
            vec![gate(1, "LAMP", &[(1, 1), (2, 2)], &[])],
        ),
        comp(
            "PSU-24DC-5A",
            Device,
            "OL-PS24-5",
            "Generic Power",
            "Power supply 230 V AC / 24 V DC, 5 A",
            &["Power supplies"],
            "G",
            64.00,
            &[("Input", "100-240 V AC"), ("Output", "24 V DC 5 A")],
            &["L", "N", "+", "-"],
            vec![gate(1, "PSU", &[(1, 1), (2, 2), (3, 3), (4, 4)], &[])],
        ),
        comp(
            "SIG-OUT",
            SignalRef,
            "",
            "",
            "Signal reference, outgoing",
            &["Signal references"],
            "",
            0.0,
            &[],
            &["1"],
            vec![gate(1, "SIGREF_OUT", &[(1, 1)], &[])],
        ),
        comp(
            "SIG-IN",
            SignalRef,
            "",
            "",
            "Signal reference, incoming",
            &["Signal references"],
            "",
            0.0,
            &[],
            &["1"],
            vec![gate(1, "SIGREF_IN", &[(1, 1)], &[])],
        ),
    ];
    bom_components(&mut v);
    mv_bom_components(&mut v);
    plc_components(&mut v);
    v
}

/// Parts from the bill of materials of a 110 V DC distribution board (breakers, MCBs, contactor
/// and accessories, pilot devices, panel meters, monitoring relays, terminals). Prices are not
/// known and left at 0.
fn bom_components(v: &mut Vec<ComponentDef>) {
    use CompKind::*;
    let se = "Schneider Electric";
    let mccb = ["Circuit-breakers", "Moulded case"];
    let mcb = ["Circuit-breakers", "Miniature breakers"];
    let cba = ["Circuit-breakers", "Accessories"];
    let aux = ["Switching devices", "Auxiliary contact blocks"];
    let pb = ["Command devices", "Push buttons"];
    let led = ["Signalling", "Indicator lamps"];
    let tb = ["Terminals", "Feed-through"];
    let met = ["Meters", "Digital panel meters"];
    let mon = ["Monitoring relays"];
    let co = |no: u32, a: u32| gate(no, "CONTACT_CO", &[(1, a), (2, a + 1), (3, a + 2)], &[]);
    let acc = |name: &str, desc: &str, attrs: &[(&str, &str)]| {
        comp(
            name,
            Device,
            name,
            se,
            desc,
            &cba,
            "Q",
            0.0,
            attrs,
            &["1"],
            vec![gate(1, "ACCESSORY", &[(1, 1)], &[])],
        )
    };

    // ── moulded-case breaker and accessories ──
    v.push(comp(
        "LV438118",
        Device,
        "LV438118",
        se,
        "Circuit-breaker NSX160S DC, 3P, fixed, Ics 100 kA @ 250 V DC (trip unit ordered separately)",
        &mccb,
        "Q",
        0.0,
        &[("Frame", "160 A"), ("Breaking capacity", "100 kA @ 250 V DC"), ("Poles", "3"), ("Mounting", "fixed")],
        &["1", "2", "3", "4", "5", "6"],
        vec![gate(1, "BREAKER_3P", &[(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)], &[])],
    ));
    v.push(acc(
        "LV438136",
        "Trip unit TMD 125 A, 3P3D, for NSX160 DC",
        &[("Rated current", "125 A")],
    ));
    v.push(acc(
        "LV429235",
        "Short rear connections, set of 3, NSX100/250",
        &[],
    ));
    v.push(acc(
        "LV429236",
        "Long rear connections, set of 3, NSX100/250",
        &[],
    ));
    v.push(acc(
        "LV429515",
        "Auxiliary terminal shield, NSX100/250",
        &[],
    ));
    v.push(comp(
        "29450",
        Device,
        "29450",
        se,
        "Auxiliary contact OF / SD (changeover), NSX",
        &cba,
        "Q",
        0.0,
        &[("Contact", "1 C/O")],
        &["11", "12", "14", "91", "92", "94"],
        vec![co(1, 1), co(2, 4)],
    ));
    v.push(comp(
        "LV429413",
        Device,
        "LV429413",
        se,
        "Undervoltage release MN 125 V DC, NSX100/630",
        &cba,
        "Q",
        0.0,
        &[("Voltage", "125 V DC")],
        &["D1", "D2"],
        vec![gate(1, "RELEASE_MN", &[(1, 1), (2, 2)], &[])],
    ));
    v.push(comp(
        "LV429438",
        Device,
        "LV429438",
        se,
        "Motor mechanism MT100/160, 110-130 V AC/DC",
        &cba,
        "Q",
        0.0,
        &[("Voltage", "110-130 V")],
        &["A4", "A2", "B4", "B2", "L1", "A1"],
        vec![gate(
            1,
            "MOTOR_MECHANISM",
            &[(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)],
            &[],
        )],
    ));

    // ── MCBs (C60H-DC) and their auxiliaries ──
    for (part, a, ka) in [
        ("A9N61526", "6 A", "20 kA"),
        ("A9N61528", "10 A", "6 kA"),
        ("A9N61531", "16 A", "15 kA"),
        ("A9N61532", "20 A", "15 kA"),
        ("A9N61535", "32 A", "20 kA"),
    ] {
        v.push(comp(
            part,
            Device,
            part,
            se,
            &format!("MCB C60H-DC 2P {a}, curve C, {ka} @ 250 V DC"),
            &mcb,
            "F",
            0.0,
            &[
                ("Rated current", a),
                ("Characteristic", "C"),
                ("Breaking capacity", &format!("{ka} @ 250 V DC")),
                ("Poles", "2"),
            ],
            &["1", "2", "3", "4"],
            vec![gate(1, "MCB_2P_TM", &[(1, 1), (2, 2), (3, 3), (4, 4)], &[])],
        ));
    }
    v.push(comp(
        "A9N26924",
        Device,
        "A9N26924",
        se,
        "Auxiliary contact OF (1 C/O) for C60/C120",
        &cba,
        "F",
        0.0,
        &[],
        &["11", "12", "14"],
        vec![co(1, 1)],
    ));
    v.push(comp(
        "A9N26927",
        Device,
        "A9N26927",
        se,
        "Trip-alarm contact SD (1 C/O) for C60/C120",
        &cba,
        "F",
        0.0,
        &[],
        &["91", "92", "94"],
        vec![co(1, 1)],
    ));

    // ── contactor relay, auxiliary blocks, timer, aux relay ──
    v.push(comp(
        "CAD32FD",
        Device,
        "CAD32FD",
        se,
        "Control relay TeSys CAD, 3 NO + 2 NC, coil 110 V DC",
        &["Switching devices", "Contactors"],
        "K",
        0.0,
        &[("Coil voltage", "110 V DC"), ("Contacts", "3 NO + 2 NC")],
        &[
            "A1", "A2", "13", "14", "21", "22", "31", "32", "43", "44", "53", "54",
        ],
        vec![
            gate(1, "COIL", &[(1, 1), (2, 2)], &[2, 3, 4, 5, 6]),
            gate(2, "CONTACT_NO", &[(1, 3), (2, 4)], &[]),
            gate(3, "CONTACT_NC", &[(1, 5), (2, 6)], &[]),
            gate(4, "CONTACT_NC", &[(1, 7), (2, 8)], &[]),
            gate(5, "CONTACT_NO", &[(1, 9), (2, 10)], &[]),
            gate(6, "CONTACT_NO", &[(1, 11), (2, 12)], &[]),
        ],
    ));
    // LADN add-on blocks: (part, description, [(pin a, pin b, is_no)])
    for (part, desc, cts) in [
        (
            "LADN13",
            "Auxiliary contact block 1 NO + 3 NC",
            [
                ("53", "54", true),
                ("61", "62", false),
                ("71", "72", false),
                ("81", "82", false),
            ],
        ),
        (
            "LADN22",
            "Auxiliary contact block 2 NO + 2 NC",
            [
                ("53", "54", true),
                ("61", "62", false),
                ("71", "72", false),
                ("83", "84", true),
            ],
        ),
        (
            "LADN31",
            "Auxiliary contact block 3 NO + 1 NC",
            [
                ("53", "54", true),
                ("61", "62", false),
                ("73", "74", true),
                ("83", "84", true),
            ],
        ),
    ] {
        let pins: Vec<&str> = cts.iter().flat_map(|c| [c.0, c.1]).collect();
        let gates = cts
            .iter()
            .enumerate()
            .map(|(i, c)| {
                gate(
                    i as u32 + 1,
                    if c.2 { "CONTACT_NO" } else { "CONTACT_NC" },
                    &[(1, 2 * i as u32 + 1), (2, 2 * i as u32 + 2)],
                    &[],
                )
            })
            .collect();
        v.push(comp(
            part,
            Device,
            part,
            se,
            desc,
            &aux,
            "K",
            0.0,
            &[],
            &pins,
            gates,
        ));
    }
    v.push(comp(
        "LADT2",
        Device,
        "LADT2",
        se,
        "Time-delay auxiliary block, on-delay 0.1-30 s, 1 NO + 1 NC",
        &aux,
        "KT",
        0.0,
        &[("Delay", "on-delay 0.1-30 s")],
        &["55", "56", "67", "68"],
        vec![
            gate(1, "CONTACT_NC_TON", &[(1, 1), (2, 2)], &[]),
            gate(2, "CONTACT_NO_TON", &[(1, 3), (2, 4)], &[]),
        ],
    ));
    v.push(comp(
        "RLY-110DC-2CO",
        Device,
        "",
        se,
        "Auxiliary relay DC, 2 C/O, coil 110 V DC",
        &["Switching devices", "Relays"],
        "K",
        0.0,
        &[("Coil voltage", "110 V DC"), ("Contacts", "2 C/O")],
        &["A1", "A2", "11", "12", "14", "21", "22", "24"],
        vec![
            gate(1, "COIL", &[(1, 1), (2, 2)], &[2, 3]),
            co(2, 3),
            co(3, 6),
        ],
    ));

    // ── monitoring relays ──
    v.push(comp(
        "RM17UBE15",
        Device,
        "RM17UBE15",
        se,
        "Voltage control relay 65-260 V AC/DC, 1 C/O",
        &mon,
        "F",
        0.0,
        &[("Range", "65-260 V AC/DC")],
        &["A1", "A2", "11", "12", "14"],
        vec![gate(1, "VOLTAGE_RELAY", &[(1, 1), (2, 2)], &[2]), co(2, 3)],
    ));
    v.push(comp(
        "RM17UB",
        Device,
        "RM17UB",
        se,
        "Voltage control relay 3-phase, 183-528 V AC, 1 C/O",
        &mon,
        "F",
        0.0,
        &[("Range", "183-528 V AC")],
        &["L1", "L2", "L3", "11", "12", "14"],
        vec![
            gate(1, "VOLTAGE_RELAY_3PH", &[(1, 1), (2, 2), (3, 3)], &[2]),
            co(2, 4),
        ],
    ));

    // ── pilot devices ──
    for (part, colour, no) in [
        ("XB5AA21", "black", true),
        ("XB5AA31", "green", true),
        ("XB5AA41", "red", true),
        ("XB5AA51", "yellow", true),
    ] {
        let (sym, pins, kind) = if no {
            ("PB_NO", ["13", "14"], "1 NO")
        } else {
            ("PB_NC", ["11", "12"], "1 NC")
        };
        v.push(comp(
            part,
            Device,
            part,
            se,
            &format!("Push button Ø22, {colour}, {kind}"),
            &pb,
            "S",
            0.0,
            &[("Colour", colour), ("Contacts", kind)],
            &pins,
            vec![gate(1, sym, &[(1, 1), (2, 2)], &[])],
        ));
    }
    v.push(comp(
        "7GN1253U",
        Device,
        "7GN1253U",
        "LOVATO",
        "Selector switch 3 positions 1-0-2, 3 poles",
        &["Command devices", "Selector switches"],
        "S",
        0.0,
        &[("Positions", "1-0-2"), ("Poles", "3")],
        &["1", "2", "3", "4", "5", "6"],
        vec![
            gate(1, "SELECTOR_SWITCH", &[(1, 1), (2, 2)], &[]),
            gate(2, "SELECTOR_SWITCH", &[(1, 3), (2, 4)], &[]),
            gate(3, "SELECTOR_SWITCH", &[(1, 5), (2, 6)], &[]),
        ],
    ));
    v.push(comp(
        "PK604574",
        Device,
        "PK604574",
        "Local",
        "Limit switch, 1 C/O",
        &["Command devices", "Position switches"],
        "S",
        0.0,
        &[],
        &["11", "12", "14"],
        vec![gate(1, "LIMIT_SWITCH_CO", &[(1, 1), (2, 2), (3, 3)], &[])],
    ));
    for (part, colour) in [
        ("PLML1L110", "red"),
        ("PLML2L110", "green"),
        ("PLML3L110", "yellow"),
    ] {
        v.push(comp(
            part,
            Device,
            part,
            "Pegasus",
            &format!("Pilot light, integral LED, {colour}, 110 V DC, Ø22"),
            &led,
            "H",
            0.0,
            &[("Voltage", "110 V DC"), ("Colour", colour)],
            &["X1", "X2"],
            vec![gate(1, "LAMP", &[(1, 1), (2, 2)], &[])],
        ));
    }
    v.push(comp(
        "HOOTER110DC",
        Device,
        "HOOTER110DC",
        "Local",
        "Hooter 110 V DC",
        &["Signalling", "Sounders"],
        "H",
        0.0,
        &[("Voltage", "110 V DC")],
        &["L+", "L-"],
        vec![gate(1, "HORN", &[(1, 1), (2, 2)], &[])],
    ));
    v.push(comp(
        "LAMP-60W-240VAC",
        Device,
        "",
        "All suppliers",
        "Cubicle lamp 60 W 240 V AC",
        &["Lighting"],
        "E",
        0.0,
        &[("Power", "60 W"), ("Voltage", "240 V AC")],
        &["1", "2"],
        vec![gate(1, "CUBICLE_LIGHT", &[(1, 1), (2, 2)], &[])],
    ));

    // ── meters & shunt ──
    v.push(comp(
        "DPM48/96-DCI-110DC",
        Device,
        "DPM48/96-DCI-110DC",
        "Ziegler",
        "Digital DC ammeter 48x96 (shunt input), aux 110 V DC",
        &met,
        "P",
        0.0,
        &[("Input", "shunt 60 mV"), ("Aux supply", "110 V DC")],
        &["2", "4", "A", "B"],
        vec![gate(
            1,
            "DIGITAL_METER",
            &[(1, 1), (2, 2), (3, 3), (4, 4)],
            &[],
        )],
    ));
    v.push(comp(
        "DPM48/96-DCV-110DC",
        Device,
        "DPM48/96-DCV-110DC",
        "Ziegler",
        "Digital DC voltmeter 48x96, 500 V, aux 110 V DC",
        &met,
        "P",
        0.0,
        &[("Range", "500 V DC"), ("Aux supply", "110 V DC")],
        &["4", "2", "A", "B"],
        vec![gate(
            1,
            "DIGITAL_METER",
            &[(1, 1), (2, 2), (3, 3), (4, 4)],
            &[],
        )],
    ));
    v.push(comp(
        "SH125A50MV",
        Device,
        "SH125A50MV",
        "Local",
        "DC shunt 125 A / 60 mV",
        &["Meters", "Shunts"],
        "R",
        0.0,
        &[("Rating", "125 A / 60 mV")],
        &["1", "2", "S1", "S2"],
        vec![gate(1, "SHUNT_DC", &[(1, 1), (2, 2), (3, 3), (4, 4)], &[])],
    ));

    // ── terminal blocks ──
    for (part, mm2, sup) in [
        ("CBD-4", "4", "Weidmüller / Cabur"),
        ("CBD-10", "10", "Weidmüller"),
        ("CBD-35", "35", "Weidmüller"),
        ("CBD-70", "70", "Weidmüller"),
    ] {
        v.push(comp(
            part,
            Terminal,
            part,
            sup,
            &format!("Feed-through terminal block {mm2} mm²"),
            &tb,
            "X",
            0.0,
            &[("Cross-section", &format!("{mm2} mm²"))],
            &["1"],
            vec![gate(1, "TERMINAL", &[(1, 1), (2, 1)], &[])],
        ));
    }
}

/// Parts from the bill of materials of an MV outgoing-transformer panel (VCB and its
/// accessories, MiCOM P111, CTs, PM5310, iC60N MCBs, pilot devices, enclosure parts).
/// Contact roles of the VCB auxiliary switches follow the drawing; check them against the
/// breaker documentation before use. Prices are not known and left at 0.
/// G38: a generic compact PLC with 16 digital inputs and 16 digital outputs; pin names are the
/// channel addresses (I0.0 … I1.7, Q0.0 … Q1.7), drawn as four-channel cards.
fn plc_components(v: &mut Vec<ComponentDef>) {
    let mut names: Vec<String> = vec![];
    for io in ["I", "Q"] {
        for byte in 0..2 {
            for bit in 0..8 {
                names.push(format!("{io}{byte}.{bit}"));
            }
        }
    }
    let pins: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    let gates = (0..8u32)
        .map(|k| {
            let sym = if k < 4 { "PLC_DI4" } else { "PLC_DO4" };
            let map: Vec<(u32, u32)> = (0..4).map(|i| (i + 1, k * 4 + i + 1)).collect();
            gate(k + 1, sym, &map, &[])
        })
        .collect();
    v.push(comp(
        "PLC-16DI-16DO-24DC",
        CompKind::Device,
        "OL-PLC-1616",
        "Generic Automation",
        "Compact PLC, 16 digital inputs 24 V DC, 16 digital outputs 24 V DC 0.5 A",
        &["PLC", "Compact PLC"],
        "A",
        320.0,
        &[
            ("Supply voltage", "24 V DC"),
            ("Inputs", "16 DI"),
            ("Outputs", "16 DO"),
        ],
        &pins,
        gates,
    ));
}

fn mv_bom_components(v: &mut Vec<ComponentDef>) {
    use CompKind::*;
    let se = "Schneider Electric";
    let no = |g: u32, a: u32| gate(g, "CONTACT_NO", &[(1, a), (2, a + 1)], &[]);
    let nc = |g: u32, a: u32| gate(g, "CONTACT_NC", &[(1, a), (2, a + 1)], &[]);
    let co = |g: u32, a: u32| gate(g, "CONTACT_CO", &[(1, a), (2, a + 1), (3, a + 2)], &[]);
    let vcb = ["Circuit-breakers", "MV vacuum breakers"];
    let vcba = ["Circuit-breakers", "MV breaker accessories"];

    // ── MV vacuum circuit-breaker and accessories ──
    v.push(comp(
        "HVX 12-25-08-E-210",
        Device,
        "HVX 12-25-08-E-210",
        se,
        "Vacuum circuit-breaker HVX12, 3P, 12 kV, 630 A, 25 kA 3 s, BIL 75 kV, PCS 185 mm, withdrawable",
        &vcb,
        "Q",
        0.0,
        &[("Rated voltage", "12 kV"), ("Rated current", "630 A"), ("Short-time current", "25 kA 3 s"), ("BIL", "75 kV")],
        &["1", "2", "3", "4", "5", "6"],
        vec![gate(1, "BREAKER_3P_WD", &[(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)], &[])],
    ));
    v.push(comp(
        "HV-ES-12KV",
        Device,
        "",
        se,
        "Earthing switch 12 kV",
        &vcb,
        "Q",
        0.0,
        &[("Rated voltage", "12 kV")],
        &["1"],
        vec![gate(1, "HV_EARTH_SWITCH", &[(1, 1)], &[])],
    ));
    v.push(comp(
        "HVX-MX-220VAC",
        Device,
        "",
        se,
        "HVX shunt trip coil (F11), 220 V AC",
        &vcba,
        "Q",
        0.0,
        &[("Voltage", "220 V AC")],
        &["C1", "C2"],
        vec![gate(1, "RELEASE_MX", &[(1, 1), (2, 2)], &[])],
    ));
    v.push(comp(
        "HVX-XF-220VAC",
        Device,
        "",
        se,
        "HVX closing coil (F2), 220 V AC",
        &vcba,
        "Q",
        0.0,
        &[("Voltage", "220 V AC")],
        &["C1", "C2"],
        vec![gate(1, "RELEASE_XF", &[(1, 1), (2, 2)], &[])],
    ));
    v.push(comp(
        "HVX-M1-230VAC",
        Device,
        "",
        se,
        "HVX motor drive (M1, spring charging), 230 V AC",
        &vcba,
        "Q",
        0.0,
        &[("Voltage", "230 V AC")],
        &["U1", "U2"],
        vec![gate(1, "SPRING_MOTOR", &[(1, 1), (2, 2)], &[])],
    ));
    v.push(comp(
        "HVX-Y1-220VAC",
        Device,
        "",
        se,
        "HVX blocking coil (Y1), 220 V AC",
        &vcba,
        "Q",
        0.0,
        &[("Voltage", "220 V AC")],
        &["E1", "E2"],
        vec![gate(1, "COIL", &[(1, 1), (2, 2)], &[])],
    ));
    // 8-pole auxiliary switches: (pin a, pin b, is NO)
    for (name, desc, cts) in [
        (
            "HVX-S11",
            "HVX auxiliary switch S11, 8-pole (1 wiping / 3 NC / 4 NO)",
            [
                ("1", "2", false),
                ("3", "4", false),
                ("9", "10", false),
                ("5", "6", true),
                ("7", "8", true),
                ("11", "12", true),
                ("13", "14", true),
                ("15", "16", true),
            ],
        ),
        (
            "HVX-S12",
            "HVX auxiliary switch S12, 8-pole (4 NC / 4 NO)",
            [
                ("1", "2", false),
                ("3", "4", false),
                ("9", "10", false),
                ("11", "12", false),
                ("5", "6", true),
                ("7", "8", true),
                ("13", "14", true),
                ("15", "16", true),
            ],
        ),
    ] {
        let pins: Vec<&str> = cts.iter().flat_map(|c| [c.0, c.1]).collect();
        let gates = cts
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if c.2 {
                    no(i as u32 + 1, 2 * i as u32 + 1)
                } else {
                    nc(i as u32 + 1, 2 * i as u32 + 1)
                }
            })
            .collect();
        v.push(comp(
            name,
            Device,
            "",
            se,
            desc,
            &vcba,
            "Q",
            0.0,
            &[(
                "Wiping contact",
                if name == "HVX-S11" { "15-16" } else { "none" },
            )],
            &pins,
            gates,
        ));
    }
    v.push(comp(
        "HVX-S2",
        Device,
        "",
        se,
        "HVX push switch actuated by the energy-storing device (spring charged)",
        &vcba,
        "Q",
        0.0,
        &[],
        &["1", "2", "3", "4", "5", "6", "11", "12", "13", "14"],
        vec![nc(1, 1), no(2, 3), no(3, 5), nc(4, 7), no(5, 9)],
    ));
    v.push(comp("HVX-S41-S42", Device, "", se, "HVX push switches actuated by ON/OFF push button (make / break) + spring-charged limit switch", &vcba, "Q", 0.0, &[], &["1", "2", "3", "4"], vec![nc(1, 1), no(2, 3)]));
    v.push(comp(
        "HVX_POSITIONINDICATOR_SERVICE",
        Device,
        "HVX_POSITIONINDICATOR_SERVICE",
        se,
        "Limit switch VCB service position (S50S)",
        &vcba,
        "S",
        0.0,
        &[],
        &["13", "14"],
        vec![gate(1, "LIMIT_SWITCH_NO", &[(1, 1), (2, 2)], &[])],
    ));
    v.push(comp(
        "HVX_POSITIONINDICATOR_TEST",
        Device,
        "HVX_POSITIONINDICATOR_TEST",
        se,
        "Limit switch VCB test position (S50T)",
        &vcba,
        "S",
        0.0,
        &[],
        &["21", "22"],
        vec![gate(1, "LIMIT_SWITCH_NC", &[(1, 1), (2, 2)], &[])],
    ));

    // ── CT, protection relay, meters ──
    v.push(comp(
        "CFEDCMBBHCX",
        Device,
        "CFEDCMBBHCX",
        "Fico",
        "Current transformer 100/5/5 A, 12/28/75 kV, 25 kA 1 s, 10 VA cl. 0.5 (M) + 15 VA 5P20 (P)",
        &["Instrument transformers", "Current transformers"],
        "T",
        0.0,
        &[
            ("Ratio", "100/5/5 A"),
            ("Core 1", "15 VA 5P20 protection"),
            ("Core 2", "10 VA cl. 0.5 metering"),
        ],
        &["1S1", "1S2", "2S1", "2S2"],
        vec![
            gate(1, "CT_WINDING", &[(1, 1), (2, 2)], &[]),
            gate(2, "CT_WINDING", &[(1, 3), (2, 4)], &[]),
        ],
    ));
    v.push(comp(
        "P111A1N3N92N1NN11N",
        Device,
        "P111A1N3N92N1NN11N",
        se,
        "MiCOM P111 overcurrent / earth-fault relay, 4 BI, 8 BO, USB, RS485, aux 90-250 V DC / 90-240 V AC, flush",
        &["Protection relays"],
        "F",
        0.0,
        &[("Aux supply", "90-250 V DC / 90-240 V AC"), ("Earth current", "0.5-12 Ion")],
        &["A1", "A2", "C5", "C6", "C7", "C8", "C9", "C10", "C11", "C12", "A11", "A9", "A10", "A8", "A6", "A7", "A12", "A13", "C1", "C2", "C3", "C4", "B1", "B2", "B3", "B4"],
        vec![
            gate(1, "PROTECTION_RELAY_2P", &[(1, 1), (2, 2)], &[2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]),
            gate(2, "MEASURING_ELEMENT", &[(1, 3), (2, 4)], &[]),
            gate(3, "MEASURING_ELEMENT", &[(1, 5), (2, 6)], &[]),
            gate(4, "MEASURING_ELEMENT", &[(1, 7), (2, 8)], &[]),
            gate(5, "MEASURING_ELEMENT", &[(1, 9), (2, 10)], &[]),
            co(6, 11),
            co(7, 14),
            no(8, 17),
            no(9, 19),
            no(10, 21),
            no(11, 23),
            no(12, 25),
        ],
    ));
    v.push(comp(
        "METSEPM5310",
        Device,
        "METSEPM5310",
        se,
        "PM5310 power meter, 3-phase 4-wire, aux supply 230 V AC",
        &["Meters", "Power meters"],
        "P",
        0.0,
        &[("Aux supply", "230 V AC")],
        &[
            "V1", "V2", "V3", "VN", "L/+", "N/-", "I1+", "I1-", "I2+", "I2-", "I3+", "I3-",
        ],
        vec![
            gate(
                1,
                "POWER_METER",
                &[(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)],
                &[2, 3, 4],
            ),
            gate(2, "MEASURING_ELEMENT", &[(1, 7), (2, 8)], &[]),
            gate(3, "MEASURING_ELEMENT", &[(1, 9), (2, 10)], &[]),
            gate(4, "MEASURING_ELEMENT", &[(1, 11), (2, 12)], &[]),
        ],
    ));
    v.push(comp(
        "DPM48/96-ACI-230AC",
        Device,
        "DPM48/96-ACI-230AC",
        "Ziegler",
        "Digital AC ammeter */1 A, aux 230 V AC (+10 %, -15 %), 48x96 mm",
        &["Meters", "Digital panel meters"],
        "P",
        0.0,
        &[("Input", "*/1 A"), ("Aux supply", "230 V AC")],
        &["2", "1", "A", "B"],
        vec![gate(
            1,
            "DIGITAL_METER",
            &[(1, 1), (2, 2), (3, 3), (4, 4)],
            &[],
        )],
    ));
    v.push(comp(
        "16017",
        Device,
        "16017",
        se,
        "Ammeter selector switch, 4 positions, 48 x 48, 20 A",
        &["Command devices", "Selector switches"],
        "S",
        0.0,
        &[("Positions", "L1-L2-L3-0")],
        &["2", "10", "3", "4", "1", "5"],
        vec![gate(
            1,
            "AMMETER_SELECTOR",
            &[(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)],
            &[],
        )],
    ));

    // ── iC60N MCBs ──
    for (part, poles, a, volt) in [
        ("A9F44102", 1, "2 A", "220-240 V AC"),
        ("A9F44202", 2, "2 A", "220-240 V AC"),
        ("A9F44302", 3, "2 A", "380-415 V AC"),
        ("A9F44304", 3, "4 A", "380-415 V AC"),
    ] {
        let sym = ["MCB_1P_TM", "MCB_2P_TM", "MCB_3P_TM"][poles - 1];
        let pins = ["1", "2", "3", "4", "5", "6"];
        let map: Vec<(u32, u32)> = (1..=2 * poles as u32).map(|n| (n, n)).collect();
        v.push(comp(
            part,
            Device,
            part,
            se,
            &format!("MCB iC60N {poles}P {a}, curve C, 50 kA @ {volt}"),
            &["Circuit-breakers", "Miniature breakers"],
            "F",
            0.0,
            &[
                ("Rated current", a),
                ("Characteristic", "C"),
                ("Poles", &poles.to_string()),
                ("Breaking capacity", &format!("50 kA @ {volt}")),
            ],
            &pins[..2 * poles],
            vec![gate(1, sym, &map, &[])],
        ));
    }

    // ── pilot devices, contactors ──
    for (part, colour) in [
        ("XB7EV01MP", "white"),
        ("XB7EV03MP", "green"),
        ("XB7EV04MP", "red"),
        ("XB7EV05MP", "yellow"),
        ("XB7EV06MP", "blue"),
    ] {
        v.push(comp(
            part,
            Device,
            part,
            se,
            &format!("Pilot light, integral LED, {colour}, 230-240 V AC, Ø22"),
            &["Signalling", "Indicator lamps"],
            "H",
            0.0,
            &[("Voltage", "230-240 V AC"), ("Colour", colour)],
            &["X1", "X2"],
            vec![gate(1, "LAMP", &[(1, 1), (2, 2)], &[])],
        ));
    }
    v.push(comp(
        "PK607850",
        Device,
        "PK607850",
        "Local",
        "Hooter 230 V AC/DC",
        &["Signalling", "Sounders"],
        "H",
        0.0,
        &[("Voltage", "230 V AC/DC")],
        &["L+", "L-"],
        vec![gate(1, "HORN", &[(1, 1), (2, 2)], &[])],
    ));
    v.push(comp(
        "7GN1255U",
        Device,
        "7GN1255U",
        "LOVATO",
        "Selector switch 2 positions 1-2, 2 poles",
        &["Command devices", "Selector switches"],
        "S",
        0.0,
        &[("Positions", "1-2"), ("Poles", "2")],
        &["1", "2", "3", "4"],
        vec![
            gate(1, "SELECTOR_SWITCH", &[(1, 1), (2, 2)], &[]),
            gate(2, "SELECTOR_SWITCH", &[(1, 3), (2, 4)], &[]),
        ],
    ));
    v.push(comp(
        "CAD32M7",
        Device,
        "CAD32M7",
        se,
        "Control relay TeSys CAD, 3 NO + 2 NC, coil 220 V AC",
        &["Switching devices", "Contactors"],
        "K",
        0.0,
        &[
            ("Coil voltage", "220 V AC 50/60 Hz"),
            ("Contacts", "3 NO + 2 NC"),
        ],
        &[
            "A1", "A2", "13", "14", "21", "22", "31", "32", "43", "44", "53", "54",
        ],
        vec![
            gate(1, "COIL", &[(1, 1), (2, 2)], &[2, 3, 4, 5, 6]),
            no(2, 3),
            nc(3, 5),
            nc(4, 7),
            no(5, 9),
            no(6, 11),
        ],
    ));

    // ── enclosure parts ──
    v.push(comp(
        "NSYCCOTHC",
        Device,
        "NSYCCOTHC",
        se,
        "Enclosure thermostat, NC contact, 0-60 °C, 250 V AC",
        &["Enclosure climate"],
        "B",
        0.0,
        &[("Range", "0-60 °C"), ("Contact", "NC")],
        &["1", "2"],
        vec![gate(1, "THERMOSTAT_NC", &[(1, 1), (2, 2)], &[])],
    ));
    v.push(comp(
        "NSYCR55WU2",
        Device,
        "NSYCR55WU2",
        se,
        "Enclosure heater 55 W, 110-250 V AC",
        &["Enclosure climate"],
        "E",
        0.0,
        &[("Power", "55 W"), ("Voltage", "110-250 V AC")],
        &["1", "2"],
        vec![gate(1, "HEATER", &[(1, 1), (2, 2)], &[])],
    ));
    v.push(comp(
        "NSYLAM8T5",
        Device,
        "NSYLAM8T5",
        se,
        "Enclosure lamp 60 W 240 V AC",
        &["Lighting"],
        "E",
        0.0,
        &[("Power", "60 W"), ("Voltage", "240 V AC")],
        &["1", "2"],
        vec![gate(1, "CUBICLE_LIGHT", &[(1, 1), (2, 2)], &[])],
    ));
}

/// Add built-in components a linked database lacks (by name); returns how many were added.
pub fn add_missing_components(lib: &mut Library) -> usize {
    let mut n = 0;
    for c in components() {
        if !lib.components.iter().any(|x| x.name == c.name) {
            lib.components.push(c);
            n += 1;
        }
    }
    n
}

// ───────────────────────────── macros (G37) ─────────────────────────────

/// A vertical chain of symbols (each a gate of its own device). The first part's top pins get
/// open legs: the rightmost `lead` mm long, each one to its left 8 mm longer, so dropped `lead`
/// mm under supply lines at the 8 mm pitch, pin 1 taps L1, pin 3 taps L2, pin 5 taps L3.
fn macro_chain(name: &str, desc: &str, parts: &[(&str, u32)], lead: f32) -> MacroDef {
    let syms = symbols();
    let comps = components();
    let mut m = MacroDef {
        name: name.into(),
        description: desc.into(),
        items: vec![],
        wires: vec![],
    };
    let mut prev_bottom: Vec<[f32; 2]> = vec![];
    let mut y = 0.0;
    for (i, (cn, gno)) in parts.iter().enumerate() {
        let c = comps
            .iter()
            .find(|c| c.name == *cn)
            .expect("macro component");
        let g = c.gates.iter().find(|g| g.no == *gno).expect("macro gate");
        let sd = syms
            .iter()
            .find(|s| s.name == g.symbol)
            .expect("macro symbol");
        let ymin = sd.nodes.iter().map(|n| n.y).fold(f32::MAX, f32::min);
        let ymax = sd.nodes.iter().map(|n| n.y).fold(f32::MIN, f32::max);
        let mut top: Vec<[f32; 2]> = sd
            .nodes
            .iter()
            .filter(|n| n.y == ymin)
            .map(|n| [n.x, n.y])
            .collect();
        let mut bot: Vec<[f32; 2]> = sd
            .nodes
            .iter()
            .filter(|n| n.y == ymax && ymax > ymin)
            .map(|n| [n.x, n.y])
            .collect();
        top.sort_by(|a, b| a[0].total_cmp(&b[0]));
        bot.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let (dx, dy) = (-top[0][0], if i == 0 { -ymin } else { y + 8.0 - ymin });
        m.items.push(MacroItem {
            dev: i as u32 + 1,
            comp: c.name.clone(),
            version: c.version,
            gate_no: *gno,
            dx,
            dy,
            rot: 0,
            function: String::new(),
        });
        let top: Vec<[f32; 2]> = top.iter().map(|p| [p[0] + dx, p[1] + dy]).collect();
        if i == 0 {
            // staggered legs: the leftmost pin reaches the top line, the rightmost the lowest
            let n = top.len();
            for (j, t) in top.iter().enumerate() {
                let len = lead + 8.0 * (n - 1 - j) as f32;
                m.wires.push(MacroWire {
                    a: [t[0], t[1] - len],
                    b: *t,
                    color: String::new(),
                    section: String::new(),
                });
            }
        } else {
            for (a, b) in prev_bottom.iter().zip(top.iter()) {
                m.wires.push(MacroWire {
                    a: *a,
                    b: *b,
                    color: String::new(),
                    section: String::new(),
                });
            }
        }
        prev_bottom = bot.iter().map(|p| [p[0] + dx, p[1] + dy]).collect();
        y = ymax + dy;
    }
    m
}

pub fn macros() -> Vec<MacroDef> {
    vec![
        macro_chain(
            "Supply_00",
            "Three-phase tap: motor protection breaker led up to L1/L2/L3",
            &[("MPCB-6.3A", 1)],
            8.0,
        ),
        macro_chain(
            "DOL-Motor_01",
            "Direct-on-line motor feeder: breaker, contactor main contacts, motor",
            &[("MPCB-6.3A", 1), ("CTR-09-24DC", 2), ("MOT-1.5KW-400V", 1)],
            8.0,
        ),
        macro_chain(
            "FU-1P_01",
            "Single-phase protected tap: MCB led up to a supply line",
            &[("MCB-1P-C6", 1)],
            8.0,
        ),
    ]
}

/// Add built-in macros a linked library lacks (by name).
pub fn add_missing_macros(lib: &mut Library) -> usize {
    let mut n = 0;
    for m in macros() {
        if lib.macro_def(&m.name).is_none() {
            lib.macros.push(m);
            n += 1;
        }
    }
    n
}

pub fn frames() -> Vec<FrameDef> {
    vec![FrameDef::default(), FrameDef::utility()]
}

pub fn library() -> Library {
    Library {
        symbols: symbols(),
        components: components(),
        frames: frames(),
        macros: macros(),
    }
}

// ───────────────────────────── demo project ─────────────────────────────

struct Demo<'a> {
    p: Project,
    lib: &'a Library,
}

impl<'a> Demo<'a> {
    fn dev(&mut self, comp: &str, name: &str) -> Id {
        self.p.import_component(self.lib, comp, 1);
        let id = self.p.create_device(comp, 1).unwrap();
        let d = self.p.devices.get_mut(&id).unwrap();
        d.name = name.into();
        id
    }
    fn term(&mut self, comp: &str, strip: &str, no: &str) -> Id {
        let id = self.dev(comp, strip);
        let d = self.p.devices.get_mut(&id).unwrap();
        for v in d.pin_names.values_mut() {
            *v = no.into();
        }
        id
    }
    fn place(&mut self, dev: Id, gate_no: u32, sheet: Id, x: f32, y: f32, rot: u8) {
        if let Some(g) = self
            .p
            .gates
            .values_mut()
            .find(|g| g.device == dev && g.gate_no == gate_no)
        {
            g.sheet = Some(sheet);
            g.x = x;
            g.y = y;
            g.rot = rot;
        }
    }
    fn wire(&mut self, sheet: Id, pts: &[[f32; 2]]) {
        self.p.add_wire_path(sheet, pts);
    }
}

pub fn demo_project(lib: &Library) -> Project {
    let mut p = Project::new("Demo Conveyor");
    p.order_no = "2026-0417".into();
    // data shown on the cover sheet and in the title blocks (fictional)
    for (k, v) in [
        ("Company", "OHMLINE ENGINEERING"),
        (
            "Company address",
            "OHMLINE ENGINEERING
Industrial Estate, Plot 12, Sample City

Tel : +00 (0)123 456 789
Fax : +00 (0)123 456 790",
        ),
        ("Client", "DEMO MANUFACTURING LTD."),
        ("Client short", "DEMO MFG"),
        ("Consultant", "EXAMPLE CONSULTING LTD."),
        ("Project ref", "OHM-2026-0417"),
        (
            "Subject",
            "CONVEYOR MOTOR CONTROL PANEL

RATED: 400 V AC, 50 Hz, 24 V DC CONTROL",
        ),
        ("Drawing number", "OHM-2026-0417-EL-01"),
        ("Checked by", "QA"),
        ("Approved by", "PM"),
    ] {
        p.attributes.insert(k.to_string(), v.to_string());
    }
    let s0 = p.add_sheet("0", "Cover sheet", DocType::Cover);
    let s1 = p.add_sheet("1", "Power circuit conveyor motor", DocType::Schematic);
    let s2 = p.add_sheet("2", "Control circuit conveyor motor", DocType::Schematic);
    let _ = s0;
    let mut d = Demo { p, lib };

    // ── sheet 1: power ──
    for (name, y) in [("L1", 40.0), ("L2", 48.0), ("L3", 56.0), ("N", 64.0)] {
        let id = d.dev("SIG-IN", name);
        d.place(id, 1, s1, 28.0, y, 0);
    }
    d.wire(s1, &[[28.0, 40.0], [220.0, 40.0], [220.0, 80.0]]);
    d.wire(s1, &[[28.0, 48.0], [128.0, 48.0], [128.0, 80.0]]);
    d.wire(s1, &[[28.0, 56.0], [136.0, 56.0], [136.0, 80.0]]);
    d.wire(s1, &[[28.0, 64.0], [228.0, 64.0], [228.0, 112.0]]);
    d.wire(s1, &[[120.0, 40.0], [120.0, 80.0]]);
    let q1 = d.dev("MPCB-6.3A", "Q1");
    d.place(q1, 1, s1, 120.0, 80.0, 0);
    let k1 = d.dev("CTR-09-24DC", "K1");
    d.p.devices.get_mut(&k1).unwrap().function = "Motor contactor".into();
    d.place(k1, 2, s1, 120.0, 108.0, 0);
    for x in [120.0, 128.0, 136.0] {
        d.wire(s1, &[[x, 96.0], [x, 108.0]]);
        d.wire(s1, &[[x, 120.0], [x, 136.0]]);
        d.wire(s1, &[[x, 144.0], [x, 168.0]]);
    }
    for (i, x) in [120.0, 128.0, 136.0].iter().enumerate() {
        let t = d.term("TB-2.5-GY", "X1", &(i + 1).to_string());
        d.place(t, 1, s1, *x, 136.0, 0);
    }
    let m1 = d.dev("MOT-1.5KW-400V", "M1");
    {
        let m = d.p.devices.get_mut(&m1).unwrap();
        m.function = "Conveyor drive".into();
        m.loc = "FIELD".into();
    }
    d.place(m1, 1, s1, 120.0, 168.0, 0);
    // 24 V supply
    let f1 = d.dev("MCB-1P-C6", "F1");
    d.place(f1, 1, s1, 220.0, 80.0, 0);
    let g1 = d.dev("PSU-24DC-5A", "G1");
    d.place(g1, 1, s1, 220.0, 112.0, 0);
    d.wire(s1, &[[220.0, 92.0], [220.0, 112.0]]);
    d.wire(s1, &[[220.0, 136.0], [220.0, 152.0], [256.0, 152.0]]);
    d.wire(s1, &[[228.0, 136.0], [228.0, 164.0], [256.0, 164.0]]);
    let o24 = d.dev("SIG-OUT", "24V");
    d.place(o24, 1, s1, 256.0, 152.0, 0);
    let o0 = d.dev("SIG-OUT", "0V");
    d.place(o0, 1, s1, 256.0, 164.0, 0);

    // ── sheet 2: control ──
    let i24 = d.dev("SIG-IN", "24V");
    d.place(i24, 1, s2, 28.0, 40.0, 0);
    let i0 = d.dev("SIG-IN", "0V");
    d.place(i0, 1, s2, 28.0, 216.0, 0);
    d.wire(s2, &[[28.0, 40.0], [200.0, 40.0], [200.0, 92.0]]);
    d.wire(s2, &[[28.0, 216.0], [200.0, 216.0]]);
    let s1d = d.dev("PB-NC-RD", "S1");
    d.p.devices.get_mut(&s1d).unwrap().function = "Stop".into();
    d.place(s1d, 1, s2, 60.0, 60.0, 0);
    let s2d = d.dev("PB-NO-GN", "S2");
    d.p.devices.get_mut(&s2d).unwrap().function = "Start".into();
    d.place(s2d, 1, s2, 60.0, 88.0, 0);
    d.wire(s2, &[[60.0, 40.0], [60.0, 60.0]]);
    d.wire(s2, &[[60.0, 72.0], [60.0, 88.0]]);
    d.wire(s2, &[[60.0, 100.0], [60.0, 196.0]]);
    d.place(k1, 1, s2, 60.0, 196.0, 0);
    d.wire(s2, &[[60.0, 208.0], [60.0, 216.0]]);
    // self-holding contact K1 13-14 in parallel with S2
    d.place(k1, 3, s2, 84.0, 88.0, 0);
    d.wire(s2, &[[60.0, 80.0], [84.0, 80.0], [84.0, 88.0]]);
    d.wire(s2, &[[84.0, 100.0], [84.0, 112.0], [60.0, 112.0]]);
    // Q1 aux -> P1 running
    d.place(q1, 2, s2, 140.0, 92.0, 0);
    d.wire(s2, &[[140.0, 40.0], [140.0, 92.0]]);
    let p1 = d.dev("LMP-24V-GN", "P1");
    d.p.devices.get_mut(&p1).unwrap().function = "Motor running".into();
    d.place(p1, 1, s2, 140.0, 172.0, 0);
    d.wire(s2, &[[140.0, 104.0], [140.0, 172.0]]);
    d.wire(s2, &[[140.0, 184.0], [140.0, 216.0]]);
    // K1 NC -> X2:1 -> P2 stopped (on the operator desk)
    d.place(k1, 4, s2, 200.0, 92.0, 0);
    let x21 = d.term("TB-2.5-GY", "X2", "1");
    d.place(x21, 1, s2, 200.0, 136.0, 0);
    d.wire(s2, &[[200.0, 104.0], [200.0, 136.0]]);
    let p2 = d.dev("LMP-24V-RD", "P2");
    {
        let x = d.p.devices.get_mut(&p2).unwrap();
        x.function = "Motor stopped".into();
        x.loc = "DESK".into();
    }
    d.place(p2, 1, s2, 200.0, 168.0, 0);
    d.wire(s2, &[[200.0, 144.0], [200.0, 168.0]]);
    d.wire(s2, &[[200.0, 180.0], [200.0, 216.0]]);

    let mut p = d.p;
    p.settings = Settings::default();
    engine::number_wires(&mut p);
    for w in p.wires.values_mut() {
        if w.sheet == s1 {
            w.section = "1.5".into();
            w.color = "BK".into();
        } else {
            w.section = "0.75".into();
            w.color = "BU".into();
        }
    }
    // fields: the motor sits in the field (+FIELD), the stop lamp on the operator desk (+DESK)
    for (sheet, lo, hi, loc, text) in [
        (s1, [92.0, 152.0], [152.0, 196.0], "FIELD", "Conveyor"),
        (s2, [180.0, 156.0], [236.0, 196.0], "DESK", "Operator desk"),
    ] {
        let id = p.alloc();
        p.fields.insert(
            id,
            Field {
                id,
                sheet,
                lo,
                hi,
                hla: String::new(),
                loc: loc.into(),
                text: text.into(),
                color: None,
                style: LineStyle::default(),
                width: 0.0,
            },
        );
    }
    // lists as sheets: parts list and terminal plan
    p.touch();
    for k in [ReportKind::Contents, ReportKind::Bom, ReportKind::Terminals] {
        let d = engine::compute(&p);
        crate::reports::update_report_sheets(&mut p, &d, k);
    }
    // first project release (revision management): the title blocks show index 1.0
    p.release(
        crate::revision::ReleaseKind::Project,
        "For Manuf.",
        "Engineer",
    );
    p.touch();
    p
}

/// A new project from one of the File ▸ New templates (G13). The template also sets the tree
/// layout (G17) and the bill-of-material layout (G18).
pub fn new_project(t: ProjectTemplate) -> Project {
    let mut p = Project::new("Untitled");
    match t {
        ProjectTemplate::ReferenceA3 => {
            p.add_sheet("0", "Cover sheet", DocType::Cover);
            p.add_sheet("1", "Circuit diagram", DocType::Schematic);
        }
        ProjectTemplate::IecA3 => {
            let s = p.add_sheet("1", "Circuit diagram", DocType::Schematic);
            if let Some(sh) = p.sheets.iter_mut().find(|x| x.id == s) {
                sh.hla = "A1".into();
                sh.loc = "CAB".into();
            }
            p.settings.tree_layout = TreeLayout::Flat;
            p.settings.bom_layout = BomLayout::Template;
        }
        ProjectTemplate::UtilitySet => {
            p.apply_frame_template(FrameTemplate::Utility);
            let (cols, rows) = FrameDef::utility_grid(Paper::A3);
            p.frame.paper = Paper::A3;
            p.frame.columns = cols;
            p.frame.rows = rows;
            p.add_sheet("0", "Cover sheet", DocType::Cover);
            p.add_sheet("1", "Circuit diagram", DocType::Schematic);
            let d = engine::compute(&p);
            for k in [ReportKind::Contents, ReportKind::Bom, ReportKind::Terminals] {
                crate::reports::update_report_sheets(&mut p, &d, k);
            }
        }
    }
    p
}
