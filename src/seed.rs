//! Built-in starter library (original IEC-style symbols, generic parts) and a demo project.

use crate::engine;
use crate::model::*;
use std::collections::BTreeMap;

fn l(x1: f32, y1: f32, x2: f32, y2: f32) -> Graphic {
    Graphic::Line { a: [x1, y1], b: [x2, y2] }
}
fn dash(x1: f32, y1: f32, x2: f32, y2: f32) -> Graphic {
    Graphic::Dashed { a: [x1, y1], b: [x2, y2] }
}
fn rect(x1: f32, y1: f32, x2: f32, y2: f32) -> Graphic {
    Graphic::Rect { a: [x1, y1], b: [x2, y2], fill: false }
}
fn circ(x: f32, y: f32, r: f32) -> Graphic {
    Graphic::Circle { c: [x, y], r, fill: false }
}
fn label(x: f32, y: f32, h: f32, t: &str) -> Graphic {
    Graphic::Label { p: [x, y], h, text: t.into(), align: Align::Center }
}
fn node(no: u32, x: f32, y: f32) -> SymNode {
    SymNode { no, x, y, dir: PinDir::Any }
}
fn txt(tt: TextType, x: f32, y: f32, h: f32, align: Align) -> TextSlot {
    TextSlot { ttype: tt, x, y, h, align, node: None, text: String::new() }
}
fn pin_txt(node: u32, x: f32, y: f32) -> TextSlot {
    TextSlot { ttype: TextType::PinName, x, y, h: 2.0, align: Align::Left, node: Some(node), text: String::new() }
}

fn sym(name: &str, class: &str, desc: &str, kind: SymKind, graphics: Vec<Graphic>, nodes: Vec<SymNode>, texts: Vec<TextSlot>) -> SymbolDef {
    SymbolDef { name: name.into(), version: 1, class: class.into(), description: desc.into(), kind, graphics, nodes, texts, bounds: None }
}

fn no_contact(x: f32) -> Vec<Graphic> {
    vec![l(x, 0.0, x, 4.0), l(x, 8.0, x, 12.0), l(x, 8.0, x - 2.6, 3.6)]
}
fn nc_contact(x: f32) -> Vec<Graphic> {
    vec![l(x, 0.0, x, 4.0), l(x, 8.0, x, 12.0), l(x, 4.0, x + 2.4, 4.0), l(x, 8.0, x + 2.9, 3.3)]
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
        vec![l(0.0, 0.0, 0.0, 4.0), rect(-4.0, 4.0, 4.0, 8.0), l(0.0, 8.0, 0.0, 12.0)],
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
        vec![txt(DeviceTag, -4.0, 5.2, 2.5, Right), txt(RefToMaster, -4.0, 8.6, 2.0, Right), pin_txt(1, 1.2, 1.8), pin_txt(2, 1.2, 10.4)],
    ));
    v.push(sym(
        "CONTACT_NC",
        "Contacts",
        "NC contact",
        SymKind::Normal,
        nc_contact(0.0),
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![txt(DeviceTag, -4.0, 5.2, 2.5, Right), txt(RefToMaster, -4.0, 8.6, 2.0, Right), pin_txt(1, 1.2, 1.8), pin_txt(2, 1.2, 10.4)],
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
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0), node(3, 8.0, 0.0), node(4, 8.0, 12.0), node(5, 16.0, 0.0), node(6, 16.0, 12.0)],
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
            l(x, 13.5, x, 16.0),
        ]);
    }
    gb.push(dash(-1.3, 7.0, 14.7, 7.0));
    v.push(sym(
        "BREAKER_3P",
        "Circuit-breakers",
        "3P motor protection breaker",
        SymKind::Normal,
        gb,
        vec![node(1, 0.0, 0.0), node(2, 0.0, 16.0), node(3, 8.0, 0.0), node(4, 8.0, 16.0), node(5, 16.0, 0.0), node(6, 16.0, 16.0)],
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
        vec![l(0.0, 0.0, 0.0, 2.6), circ(0.0, 4.0, 1.4), l(0.0, 5.4, 0.0, 8.0)],
        vec![node(1, 0.0, 0.0), node(2, 0.0, 8.0)],
        vec![txt(DeviceTag, -2.4, 4.0, 2.0, Right), TextSlot { ttype: PinName, x: 2.2, y: 4.0, h: 2.0, align: Left, node: Some(1), text: String::new() }],
    ));
    let mut pbn = no_contact(0.0);
    pbn.extend([dash(-1.3, 6.0, -6.0, 6.0), l(-6.0, 4.0, -6.0, 8.0), l(-6.0, 4.0, -5.0, 4.0), l(-6.0, 8.0, -5.0, 8.0)]);
    v.push(sym(
        "PB_NO",
        "Command devices",
        "NO push button",
        SymKind::Normal,
        pbn,
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![txt(DeviceTag, -7.5, 4.8, 2.5, Right), txt(Function, -7.5, 8.4, 2.0, Right), pin_txt(1, 1.2, 1.8), pin_txt(2, 1.2, 10.4)],
    ));
    let mut pbc = nc_contact(0.0);
    pbc.extend([dash(1.0, 6.0, -4.0, 6.0), l(-4.0, 4.0, -4.0, 8.0), l(-4.0, 4.0, -3.0, 4.0), l(-4.0, 8.0, -3.0, 8.0)]);
    v.push(sym(
        "PB_NC",
        "Command devices",
        "NC push button",
        SymKind::Normal,
        pbc,
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![txt(DeviceTag, -5.5, 4.8, 2.5, Right), txt(Function, -5.5, 8.4, 2.0, Right), pin_txt(1, 3.2, 1.8), pin_txt(2, 1.2, 10.4)],
    ));
    v.push(sym(
        "LAMP",
        "Signalling",
        "Indicator lamp",
        SymKind::Normal,
        vec![l(0.0, 0.0, 0.0, 3.0), circ(0.0, 6.0, 3.0), l(-2.1, 3.9, 2.1, 8.1), l(-2.1, 8.1, 2.1, 3.9), l(0.0, 9.0, 0.0, 12.0)],
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![txt(DeviceTag, -4.0, 4.8, 2.5, Right), txt(Function, -4.0, 8.4, 2.0, Right), pin_txt(1, 1.2, 1.4), pin_txt(2, 1.2, 10.8)],
    ));
    v.push(sym(
        "FUSE",
        "Protection",
        "Fuse / miniature breaker",
        SymKind::Normal,
        vec![l(0.0, 0.0, 0.0, 12.0), rect(-1.4, 3.0, 1.4, 9.0)],
        vec![node(1, 0.0, 0.0), node(2, 0.0, 12.0)],
        vec![txt(DeviceTag, -3.0, 6.0, 2.5, Right), pin_txt(1, 1.8, 1.6), pin_txt(2, 1.8, 10.6)],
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
        vec![node(1, 0.0, 0.0), node(2, 8.0, 0.0), node(3, 0.0, 24.0), node(4, 8.0, 24.0)],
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
        vec![l(0.0, 0.0, 3.0, 0.0), Graphic::Poly { pts: vec![[3.0, -1.8], [7.0, -1.8], [9.0, 0.0], [7.0, 1.8], [3.0, 1.8]], closed: true, fill: false }],
        vec![node(1, 0.0, 0.0)],
        vec![txt(SignalName, 3.0, -3.4, 2.5, Left), txt(SheetRef, 10.0, 0.0, 2.0, Left)],
    ));
    v.push(sym(
        "SIGREF_IN",
        "Signal references",
        "Signal reference, incoming",
        SymKind::SignalRef,
        vec![l(-3.0, 0.0, 0.0, 0.0), Graphic::Poly { pts: vec![[-12.0, -1.8], [-5.0, -1.8], [-3.0, 0.0], [-5.0, 1.8], [-12.0, 1.8]], closed: true, fill: false }],
        vec![node(1, 0.0, 0.0)],
        vec![txt(SignalName, -11.5, -3.4, 2.5, Left), txt(SheetRef, -11.0, 0.0, 1.9, Left)],
    ));
    v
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
        attributes: attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>(),
        pins: pins.iter().enumerate().map(|(i, n)| PinDef { no: i as u32 + 1, name: n.to_string() }).collect(),
        gates,
        image_path: String::new(),
        picture: None,
    }
}

fn gate(no: u32, symbol: &str, map: &[(u32, u32)], slaves: &[u32]) -> GateDef {
    GateDef { no, symbol: symbol.into(), map: map.to_vec(), slaves: slaves.to_vec() }
}

pub fn components() -> Vec<ComponentDef> {
    use CompKind::*;
    let sw = ["Switching devices", "Contactors"];
    vec![
        comp(
            "CTR-09-24DC",
            Device,
            "OL-CT09-24D",
            "Generic Switchgear",
            "Contactor 3-pole 9 A AC-3, coil 24 V DC, 1 NO + 1 NC",
            &sw,
            "K",
            24.90,
            &[("Rated current", "9 A"), ("Coil voltage", "24 V DC"), ("Power AC-3", "4 kW")],
            &["A1", "A2", "1", "2", "3", "4", "5", "6", "13", "14", "21", "22"],
            vec![
                gate(1, "COIL", &[(1, 1), (2, 2)], &[2, 3, 4]),
                gate(2, "CONTACT_3P", &[(1, 3), (2, 4), (3, 5), (4, 6), (5, 7), (6, 8)], &[]),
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
            &[("Rated current", "18 A"), ("Coil voltage", "24 V DC"), ("Power AC-3", "7.5 kW")],
            &["A1", "A2", "1", "2", "3", "4", "5", "6", "13", "14"],
            vec![
                gate(1, "COIL", &[(1, 1), (2, 2)], &[2, 3]),
                gate(2, "CONTACT_3P", &[(1, 3), (2, 4), (3, 5), (4, 6), (5, 7), (6, 8)], &[]),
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
            &[("Coil voltage", "24 V DC"), ("Contact rating", "6 A 250 V AC")],
            &["A1", "A2", "13", "14", "23", "24"],
            vec![gate(1, "COIL", &[(1, 1), (2, 2)], &[2, 3]), gate(2, "CONTACT_NO", &[(1, 3), (2, 4)], &[]), gate(3, "CONTACT_NO", &[(1, 5), (2, 6)], &[])],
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
            vec![gate(1, "BREAKER_3P", &[(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)], &[2]), gate(2, "CONTACT_NO", &[(1, 7), (2, 8)], &[])],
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
            &[("Power", "1.5 kW"), ("Voltage", "400 V"), ("Rated current", "3.4 A")],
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
        comp("SIG-OUT", SignalRef, "", "", "Signal reference, outgoing", &["Signal references"], "", 0.0, &[], &["1"], vec![gate(1, "SIGREF_OUT", &[(1, 1)], &[])]),
        comp("SIG-IN", SignalRef, "", "", "Signal reference, incoming", &["Signal references"], "", 0.0, &[], &["1"], vec![gate(1, "SIGREF_IN", &[(1, 1)], &[])]),
    ]
}

pub fn frames() -> Vec<FrameDef> {
    vec![FrameDef::default(), FrameDef::utility()]
}

pub fn library() -> Library {
    Library { symbols: symbols(), components: components(), frames: frames() }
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
        if let Some(g) = self.p.gates.values_mut().find(|g| g.device == dev && g.gate_no == gate_no) {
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
        ("Company address", "OHMLINE ENGINEERING
Industrial Estate, Plot 12, Sample City

Tel : +00 (0)123 456 789
Fax : +00 (0)123 456 790"),
        ("Client", "DEMO MANUFACTURING LTD."),
        ("Client short", "DEMO MFG"),
        ("Consultant", "EXAMPLE CONSULTING LTD."),
        ("Project ref", "OHM-2026-0417"),
        ("Subject", "CONVEYOR MOTOR CONTROL PANEL

RATED: 400 V AC, 50 Hz, 24 V DC CONTROL"),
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
    for (sheet, lo, hi, loc, text) in [(s1, [92.0, 152.0], [152.0, 196.0], "FIELD", "Conveyor"), (s2, [180.0, 156.0], [236.0, 196.0], "DESK", "Operator desk")] {
        let id = p.alloc();
        p.fields.insert(id, Field { id, sheet, lo, hi, hla: String::new(), loc: loc.into(), text: text.into(), color: None, style: LineStyle::default(), width: 0.0 });
    }
    // lists as sheets: parts list and terminal plan
    p.touch();
    for k in [ReportKind::Contents, ReportKind::Bom, ReportKind::Terminals] {
        let d = engine::compute(&p);
        crate::reports::update_report_sheets(&mut p, &d, k);
    }
    // first project release (revision management): the title blocks show index 1.0
    p.release(crate::revision::ReleaseKind::Project, "For Manuf.", "Engineer");
    p.touch();
    p
}
