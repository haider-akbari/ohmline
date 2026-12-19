//! Menus, toolbars, trees, database browser, messages and preview.

use crate::app::*;
use crate::engine::{self, Severity};
use crate::icons;
use crate::model::*;
use crate::render::{self, Pen};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind};

/// G92: Signals tree ▸ Signal Properties asks the panel owner to open the dialog.
const SIG_PROPS_REQ: &str = "ohm_sig_props_req";

impl App {
    pub(crate) fn run_check(&mut self) {
        self.refresh();
        self.bottom_tab = BottomTab::Results;
        let e = self.derived.checks.iter().filter(|c| engine::verify_allows(self.project.settings.verify_level, c.severity)).filter(|c| c.severity == Severity::Error).count();
        let w = self.derived.checks.iter().filter(|c| engine::verify_allows(self.project.settings.verify_level, c.severity)).filter(|c| c.severity == Severity::Warning).count();
        self.log(format!("I - Check finished: {e} errors, {w} warnings"));
    }

    pub(crate) fn open_editor(&mut self) {
        let name = match &self.lib_sel {
            Some(LibSel::Comp(n, _)) => Some(n.clone()),
            _ => None,
        };
        self.editor.open_for_with_fallback(&self.lib, &self.project.library, name.as_deref());
    }

    /// Top horizontal command bar with larger 2-tone duotone icons and labels.
    pub(crate) fn command_bar(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let has_sheet = self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some();
        let is_sig_out = matches!(&self.tool, Tool::PlaceComp { name, .. } if name.eq_ignore_ascii_case("SIG-OUT"));
        let is_sig_in = matches!(&self.tool, Tool::PlaceComp { name, .. } if name.eq_ignore_ascii_case("SIG-IN"));
        let is_place_other = matches!(&self.tool, Tool::PlaceComp { .. } | Tool::PlaceGate { .. } | Tool::PlaceTerminal { .. }) && !is_sig_out && !is_sig_in;
        let auto = self.ribbon_panel == RibbonPanel::Auto;

        egui::ScrollArea::horizontal().id_salt("cmd_ribbon_scroll").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;

                // Group 1: Select & Wiring
                if icons::ribbon_tile(ui, icons::RibbonIco::Select, "Select", "", "Select / move (Esc)", &pal, has_sheet, auto && self.tool == Tool::Select && has_sheet) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::Select;
                }
                if icons::ribbon_tile(ui, icons::RibbonIco::Wire, "Wire", "C", "Insert connection (C)", &pal, has_sheet, auto && matches!(self.tool, Tool::Wire(_))) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::Wire(vec![]);
                }
                if icons::ribbon_tile(ui, icons::RibbonIco::Batch, "Batch", "B", "Multi-connection batch wire (B)", &pal, has_sheet, auto && matches!(self.tool, Tool::BatchWire { .. })) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::BatchWire { start: None, pins: vec![], pts: vec![] };
                }
                if icons::ribbon_tile(ui, icons::RibbonIco::AutoWire, "Auto-Wire", "", "Autoconnect facing pins inside area", &pal, has_sheet, auto && matches!(self.tool, Tool::Autoconnect { .. })) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::Autoconnect { vertical: true, horizontal: true, start: None };
                }

                icons::ribbon_sep(ui, pal.border);

                // Group 2: Devices, Signal References (TO / FROM) & Fields
                if icons::ribbon_tile(ui, icons::RibbonIco::Place, "Place", "D", "Place last component or browse Library (D)", &pal, has_sheet, auto && is_place_other) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    if let Some((n, v)) = self.last_comp.clone() {
                        self.start_place_comp(&n, v);
                    } else {
                        self.right_dock_mode = RightDockMode::Library;
                        let mut l = self.layout;
                        l.database = true;
                        self.set_layout(l);
                    }
                }
                if icons::ribbon_tile(ui, icons::RibbonIco::RefTo, "Ref TO", "", "Insert Signal Reference TO (outgoing · SIG-OUT)", &pal, has_sheet, auto && is_sig_out) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.start_place_comp("SIG-OUT", 1);
                }
                if icons::ribbon_tile(ui, icons::RibbonIco::RefFrom, "Ref FROM", "", "Insert Signal Reference FROM (incoming · SIG-IN)", &pal, has_sheet, auto && is_sig_in) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.start_place_comp("SIG-IN", 1);
                }
                if icons::ribbon_tile(ui, icons::RibbonIco::Field, "Field", "", "Insert location field (=HLA / +LOC)", &pal, has_sheet, auto && matches!(self.tool, Tool::Field { .. })) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::Field { start: None };
                }

                icons::ribbon_sep(ui, pal.border);

                // Group 3: Annotate & View
                if icons::ribbon_tile(ui, icons::RibbonIco::Text, "Text", "T", "Insert text annotation (T)", &pal, has_sheet, auto && self.tool == Tool::Text) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::Text;
                }
                if icons::ribbon_tile(ui, icons::RibbonIco::Shapes, "Shapes", "", "Draw shapes (Line, Rect, Circle, Curve, Polygon, Cloud)", &pal, has_sheet, auto && matches!(self.tool, Tool::Shape { .. })) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.clear_selection();
                    self.tool = Tool::Shape { kind: ShapeKind::Rect, pts: vec![] };
                }
                if icons::ribbon_tile(ui, icons::RibbonIco::Zoom, "Zoom", "Z", "Zoom window (Z) · Fit sheet (O)", &pal, has_sheet, auto && matches!(self.tool, Tool::Zoom { .. })) {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::Zoom { start: None };
                }

                icons::ribbon_sep(ui, pal.border);

                // Group 4: Wire Numbering & Signal Numbering
                if icons::ribbon_tile(ui, icons::RibbonIco::WireNum, "Wire No.", "", "Wire numbering options & run", &pal, true, self.ribbon_panel == RibbonPanel::WireNum) {
                    self.ribbon_panel = if self.ribbon_panel == RibbonPanel::WireNum { RibbonPanel::Auto } else { RibbonPanel::WireNum };
                }
                if icons::ribbon_tile(ui, icons::RibbonIco::SignalNum, "Signal No.", "", "Signal numbering & potential tools", &pal, true, self.ribbon_panel == RibbonPanel::SignalNum) {
                    self.ribbon_panel = if self.ribbon_panel == RibbonPanel::SignalNum { RibbonPanel::Auto } else { RibbonPanel::SignalNum };
                }

                icons::ribbon_sep(ui, pal.border);

                // Group 5: Editors
                if icons::ribbon_tile(ui, icons::RibbonIco::DbEditor, "DB Editor", "", "Start Component & Symbol Database Editor", &pal, true, self.editor.open) {
                    self.open_editor();
                }
                if icons::ribbon_tile(ui, icons::RibbonIco::PlotFrame, "Plot Frame", "", "Plot Frame Editor (IEC / Utility A1 / A3)", &pal, true, self.show_frame_editor) {
                    self.show_frame_editor = true;
                }

                icons::ribbon_sep(ui, pal.border);

                // Group 6: Reports
                let has_reports = self.project.sheets.iter().any(|s| s.report.is_some());
                let n_stale = self.stale_reports.len();
                let badge = if n_stale > 0 { format!("{n_stale}") } else { String::new() };
                let tip = if n_stale > 0 {
                    format!("Refresh All Reports ({n_stale} out of date) — regenerate all report sheets")
                } else if has_reports {
                    "Refresh All Reports — regenerate all report sheets".to_string()
                } else {
                    "Refresh All Reports — insert a report sheet first (Tools ▸ Reports ▸ Sheet)".to_string()
                };
                if icons::ribbon_tile(ui, icons::RibbonIco::RefreshReports, "Refresh Reports", &badge, &tip, &pal, has_reports, n_stale > 0) {
                    self.regenerate_reports(true);
                }

                icons::ribbon_sep(ui, pal.border);

                // Group 7: Align & Distribute (PowerPoint-style)
                let sel_n = self.selection_snapshot().gates.len();
                let can_align = has_sheet && sel_n >= 2;
                let can_dist = has_sheet && sel_n >= 3;
                for (ico, lbl, tip, mode, en) in [
                    (icons::RibbonIco::AlignLeft, "Left", "Align Left — align selected devices to leftmost edge (select 2+)", AlignMode::Left, can_align),
                    (icons::RibbonIco::AlignCenterH, "Center", "Align Center — align selected devices vertically on common X center (select 2+)", AlignMode::CenterH, can_align),
                    (icons::RibbonIco::AlignRight, "Right", "Align Right — align selected devices to rightmost edge (select 2+)", AlignMode::Right, can_align),
                    (icons::RibbonIco::AlignTop, "Top", "Align Top — align selected devices to topmost edge (select 2+)", AlignMode::Top, can_align),
                    (icons::RibbonIco::AlignMiddleV, "Middle", "Align Middle — align selected devices horizontally on common Y middle (select 2+)", AlignMode::MiddleV, can_align),
                    (icons::RibbonIco::AlignBottom, "Bottom", "Align Bottom — align selected devices to bottommost edge (select 2+)", AlignMode::Bottom, can_align),
                    (icons::RibbonIco::DistributeH, "Dist H", "Distribute Horizontally — space selected devices evenly left-to-right (select 3+)", AlignMode::DistributeH, can_dist),
                    (icons::RibbonIco::DistributeV, "Dist V", "Distribute Vertically — space selected devices evenly top-to-bottom (select 3+)", AlignMode::DistributeV, can_dist),
                ] {
                    if icons::ribbon_tile(ui, ico, lbl, "", tip, &pal, en, false) {
                        self.align_selected(mode);
                    }
                }
            });
        });
    }

    /// Zero-jump contextual options bar directly beneath the command bar.
    /// Every command shows its dedicated Ohmline options here, replacing the legacy multi-row bars.
    pub(crate) fn context_options_bar(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let has_sheet = self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some();

        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(24.0);
            ui.spacing_mut().item_spacing.x = 6.0;

            let pill = |ui: &mut egui::Ui, text: &str| {
                egui::Frame::new()
                    .fill(pal.accent_soft)
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(text).monospace().small().strong().color(pal.accent_hi));
                    });
            };

            match self.ribbon_panel {
                RibbonPanel::WireNum => {
                    pill(ui, "WIRE NUMBERING");
                    ui.label(egui::RichText::new("Mode:").color(pal.muted));
                    let mut m = self.project.settings.numbering;
                    egui::ComboBox::from_id_salt("opt_numbering").width(142.0).selected_text(m.label()).show_ui(ui, |ui| {
                        for v in WireNumbering::ALL {
                            ui.selectable_value(&mut m, v, v.label());
                        }
                    });
                    if m != self.project.settings.numbering {
                        self.checkpoint();
                        self.project.settings.numbering = m;
                        self.project.touch();
                    }
                    ui.label(egui::RichText::new("Label:").color(pal.muted));
                    let mut wl = self.project.settings.wire_label;
                    egui::ComboBox::from_id_salt("opt_wire_label").width(122.0).selected_text(wl.label()).show_ui(ui, |ui| {
                        for v in WireLabel::ALL {
                            ui.selectable_value(&mut wl, v, v.label());
                        }
                    });
                    if wl != self.project.settings.wire_label {
                        self.checkpoint();
                        self.project.settings.wire_label = wl;
                        self.project.touch();
                    }
                    let mut ti = self.project.settings.terminals_interrupt;
                    if ui.checkbox(&mut ti, "Terminals interrupt").changed() {
                        self.checkpoint();
                        self.project.settings.terminals_interrupt = ti;
                        self.project.touch();
                    }
                    if ui
                        .add(egui::Button::new(egui::RichText::new("Run Numbering").strong().color(pal.accent_fg)).fill(pal.accent).stroke(Stroke::NONE))
                        .clicked()
                    {
                        self.run_numbering();
                    }
                    if ui.button("Clear").on_hover_text("Clear wire numbers").clicked() {
                        self.checkpoint();
                        engine::clear_wire_numbers(&mut self.project);
                        self.log("I - Wire numbers cleared");
                    }
                    return;
                }
                RibbonPanel::SignalNum => {
                    pill(ui, "SIGNAL & DEVICE NUMBERING");
                    let n_pots = self.derived.potentials.iter().filter(|p| !p.pins.is_empty()).count();
                    ui.label(egui::RichText::new(format!("{n_pots} active potentials")).color(pal.muted));
                    if ui
                        .add(egui::Button::new(egui::RichText::new("Open Signals Tree").strong().color(pal.accent_fg)).fill(pal.accent).stroke(Stroke::NONE))
                        .clicked()
                    {
                        self.left_tab = LeftTab::Signals;
                        let mut l = self.layout;
                        l.tree = true;
                        self.set_layout(l);
                    }
                    if ui.button("Renumber Devices").on_hover_text("Add-ons ▸ Rename device designation").clicked() {
                        self.renumber_devices();
                    }
                    if ui.add_enabled(!self.hi_nets.is_empty() || !self.hi_gates.is_empty(), egui::Button::new("Reset Highlight")).clicked() {
                        self.clear_highlight();
                    }
                    if ui.button("Wire Labels…").clicked() {
                        self.ribbon_panel = RibbonPanel::WireNum;
                    }
                    return;
                }
                RibbonPanel::Auto => {}
            }

            match &self.tool {
                Tool::Wire(_) | Tool::BatchWire { .. } | Tool::Autoconnect { .. } => {
                    let tag = match &self.tool {
                        Tool::Wire(_) => "WIRE",
                        Tool::BatchWire { .. } => "BATCH WIRE",
                        _ => "AUTO-WIRE",
                    };
                    pill(ui, tag);
                    ui.label(egui::RichText::new("Colour:").color(pal.muted));
                    egui::ComboBox::from_id_salt("opt_wcol").width(64.0).selected_text(self.wire_color.clone()).show_ui(ui, |ui| {
                        for c in ["BK", "BU", "BN", "GY", "RD", "WH", "GNYE", "OG", "VT"] {
                            ui.selectable_value(&mut self.wire_color, c.to_string(), c);
                        }
                    });
                    ui.label(egui::RichText::new("Section:").color(pal.muted));
                    egui::ComboBox::from_id_salt("opt_wsec").width(72.0).selected_text(format!("{} mm²", self.wire_section)).show_ui(ui, |ui| {
                        for c in ["0.5", "0.75", "1.0", "1.5", "2.5", "4", "6"] {
                            ui.selectable_value(&mut self.wire_section, c.to_string(), format!("{c} mm²"));
                        }
                    });
                    let mut cont = self.project.settings.wire_continuous;
                    if ui.checkbox(&mut cont, "Continuous").changed() {
                        self.checkpoint();
                        self.project.settings.wire_continuous = cont;
                        self.project.touch();
                    }
                    let mut udw = self.project.settings.use_default_wire;
                    if ui.checkbox(&mut udw, "Wire marker").changed() {
                        self.checkpoint();
                        self.project.settings.use_default_wire = udw;
                        self.project.touch();
                    }
                    if let Tool::Autoconnect { vertical, horizontal, .. } = self.tool {
                        let mode_lbl = match (vertical, horizontal) {
                            (true, true) => "Dir: Both",
                            (true, false) => "Dir: Vertical",
                            _ => "Dir: Horizontal",
                        };
                        if ui.button(mode_lbl).clicked() {
                            self.tool = match (vertical, horizontal) {
                                (true, true) => Tool::Autoconnect { vertical: true, horizontal: false, start: None },
                                (true, false) => Tool::Autoconnect { vertical: false, horizontal: true, start: None },
                                _ => Tool::Autoconnect { vertical: true, horizontal: true, start: None },
                            };
                        }
                    } else if ui
                        .button(if self.wire_vfirst { "Bend: Vertical (Space)" } else { "Bend: Horizontal (Space)" })
                        .clicked()
                    {
                        self.wire_vfirst = !self.wire_vfirst;
                    }
                }
                Tool::Text => {
                    pill(ui, "TEXT");
                    self.text_format_bar(ui);
                }
                Tool::Shape { .. } => {
                    pill(ui, "SHAPES");
                    self.shape_bar(ui);
                }
                Tool::PlaceComp { name, .. } => {
                    let is_out = name.eq_ignore_ascii_case("SIG-OUT");
                    let is_in = name.eq_ignore_ascii_case("SIG-IN");
                    if is_out {
                        pill(ui, "REF TO (SIG-OUT)");
                    } else if is_in {
                        pill(ui, "REF FROM (SIG-IN)");
                    } else {
                        pill(ui, &format!("PLACE {name}"));
                    }
                    let (h, l) = self.mouse_mm.map(|m| self.project.area_at(self.cur_sheet, m)).unwrap_or_default();
                    ui.label(egui::RichText::new(format!("Area: ={h} +{l}")).monospace().color(pal.muted));
                    if ui.button("Rotate (R)").clicked() {
                        if let Tool::PlaceComp { rot, .. } = &mut self.tool {
                            *rot = crate::geom::rot_next(*rot);
                        }
                    }
                    if ui.button("Mirror X").clicked() {
                        if let Tool::PlaceComp { rot, .. } = &mut self.tool {
                            *rot = crate::geom::mirror_x(*rot);
                        }
                    }
                    if ui.button("Mirror Y").clicked() {
                        if let Tool::PlaceComp { rot, .. } = &mut self.tool {
                            *rot = crate::geom::mirror_y(*rot);
                        }
                    }
                    ui.label(egui::RichText::new("Click sheet to place · Esc returns to Select").small().color(pal.muted));
                }
                Tool::PlaceGate { .. } | Tool::PlaceTerminal { .. } | Tool::Paste { .. } => {
                    pill(ui, "PLACE");
                    ui.label(egui::RichText::new("Click sheet to drop · R rotate · X / Y mirror · Esc cancels").color(pal.muted));
                }
                Tool::Field { .. } => {
                    pill(ui, "LOCATION FIELD");
                    ui.label(egui::RichText::new("Drag a rectangle to assign =HLA / +LOC to devices inside").color(pal.muted));
                    ui.label(egui::RichText::new("Grid:").color(pal.muted));
                    let mut g = self.project.settings.grid_mm;
                    egui::ComboBox::from_id_salt("opt_fgrid").width(64.0).selected_text(format!("{g} mm")).show_ui(ui, |ui| {
                        for v in [1.0, 2.0, 4.0, 8.0] {
                            ui.selectable_value(&mut g, v, format!("{v} mm"));
                        }
                    });
                    if g != self.project.settings.grid_mm {
                        self.checkpoint();
                        self.project.settings.grid_mm = g;
                        self.project.touch();
                    }
                }
                Tool::Zoom { .. } => {
                    pill(ui, "ZOOM & VIEW");
                    if ui.add_enabled(has_sheet, egui::Button::new("Fit Sheet (O)")).clicked() {
                        self.need_fit = true;
                    }
                    if ui.add_enabled(has_sheet, egui::Button::new("Adjust Zoom (J)")).clicked() {
                        self.adjust_zoom();
                    }
                    if ui.add_enabled(has_sheet, egui::Button::new("Zoom In (+)")).clicked() {
                        self.zoom_by(1.25);
                    }
                    if ui.add_enabled(has_sheet, egui::Button::new("Zoom Out (−)")).clicked() {
                        self.zoom_by(0.8);
                    }
                    ui.checkbox(&mut self.show_grid, "Grid");
                    ui.checkbox(&mut self.crosshair, "Crosshairs");
                }
                Tool::Select => {
                    let sel_gates = self.selection_snapshot().gates;
                    if sel_gates.len() >= 2 {
                        pill(ui, &format!("{} DEVICES", sel_gates.len()));
                        let can_dist = sel_gates.len() >= 3;
                        for (lbl, mode, en) in [
                            ("Left", AlignMode::Left, true),
                            ("Center", AlignMode::CenterH, true),
                            ("Right", AlignMode::Right, true),
                            ("Top", AlignMode::Top, true),
                            ("Middle", AlignMode::MiddleV, true),
                            ("Bottom", AlignMode::Bottom, true),
                            ("Dist H", AlignMode::DistributeH, can_dist),
                            ("Dist V", AlignMode::DistributeV, can_dist),
                        ] {
                            if ui.add_enabled(en, egui::Button::new(lbl)).on_hover_text(mode.label()).clicked() {
                                self.align_selected(mode);
                            }
                        }
                        ui.separator();
                        if ui.button("Delete").clicked() {
                            self.delete_selected();
                        }
                    } else {
                    match self.sel {
                        Some(Sel::Gate(g)) => {
                            let tag = self
                                .project
                                .gates
                                .get(&g)
                                .and_then(|gi| self.project.devices.get(&gi.device))
                                .map(|d| self.project.designation(d))
                                .unwrap_or_else(|| "Device".into());
                            pill(ui, &tag);
                            if ui.button("Rotate (R)").clicked() {
                                self.rotate_selected();
                            }
                            if ui.button("Mirror X").clicked() {
                                self.orient(crate::geom::mirror_x);
                            }
                            if ui.button("Mirror Y").clicked() {
                                self.orient(crate::geom::mirror_y);
                            }
                            if ui.button("+ Place Slave").on_hover_text("Place next unplaced symbol of this device").clicked() {
                                self.place_next_unplaced();
                            }
                            if ui.button("Properties (F2)").clicked() {
                                self.open_props_for_sel();
                            }
                            if ui.button("Delete").clicked() {
                                self.delete_selected();
                            }
                        }
                        Some(Sel::Wire(w)) => {
                            pill(ui, "CONNECTION");
                            ui.label(egui::RichText::new("Colour:").color(pal.muted));
                            egui::ComboBox::from_id_salt("sel_wcol").width(64.0).selected_text(self.wire_color.clone()).show_ui(ui, |ui| {
                                for c in ["BK", "BU", "BN", "GY", "RD", "WH", "GNYE", "OG", "VT"] {
                                    ui.selectable_value(&mut self.wire_color, c.to_string(), c);
                                }
                            });
                            egui::ComboBox::from_id_salt("sel_wsec").width(72.0).selected_text(format!("{} mm²", self.wire_section)).show_ui(ui, |ui| {
                                for c in ["0.5", "0.75", "1.0", "1.5", "2.5", "4", "6"] {
                                    ui.selectable_value(&mut self.wire_section, c.to_string(), format!("{c} mm²"));
                                }
                            });
                            if ui.button("Apply to net").clicked() {
                                if let Some(k) = self.derived.wirenet_of_wire.get(&w).copied() {
                                    self.checkpoint();
                                    for wid in self.derived.wirenets[k].wires.clone() {
                                        if let Some(x) = self.project.wires.get_mut(&wid) {
                                            x.color = self.wire_color.clone();
                                            x.section = self.wire_section.clone();
                                        }
                                    }
                                    self.project.touch();
                                }
                            }
                            let potential = self.derived.wirenet_of_wire.get(&w).and_then(|k| self.derived.wirenets.get(*k)).map(|net| net.potential);
                            let hi = potential.is_some_and(|k| self.hi_nets.contains(&k));
                            if ui.button(if hi { "Clear Highlight" } else { "Highlight Net (F6)" }).clicked() {
                                // Toggle this wire's potential only; other highlighted signals stay intact.
                                if let Some(k) = potential {
                                    self.toggle_signal_highlight_member(k);
                                }
                            }
                            if ui.button("Delete").clicked() {
                                self.delete_selected();
                            }
                        }
                        // a free text, a field's text or a symbol's text: one format bar; F2 types
                        // over it in place, Properties shows all of it
                        Some(s @ (Sel::Text(_) | Sel::Label(..))) => {
                            pill(ui, if matches!(s, Sel::Label(..)) { "SYMBOL TEXT" } else { "TEXT" });
                            self.text_format_bar(ui);
                            ui.separator();
                            if ui.button("Edit (F2)").on_hover_text("Type over the text where it stands").clicked() {
                                if let Some(tg) = crate::textedit::TextTarget::of(s) {
                                    self.start_inline_edit(tg);
                                }
                            }
                            if ui.button("Properties…").on_hover_text("Value, format, place and format tools (double-click)").clicked() {
                                self.open_props_for_sel();
                            }
                        }
                        Some(Sel::Shape(_)) => {
                            pill(ui, "SHAPE");
                            self.shape_bar(ui);
                        }
                        Some(Sel::FrameAttr(idx)) => {
                            let lbl = self
                                .project
                                .sheet(self.cur_sheet)
                                .and_then(|s| render::frame_attr_hits(&self.project, s).into_iter().nth(idx))
                                .map(|h| h.key.label())
                                .unwrap_or_else(|| "Attribute".into());
                            pill(ui, &format!("ATTR: {lbl}"));
                            if ui.button("Edit Attribute (F2)").clicked() {
                                self.open_props_for_sel();
                            }
                            ui.label(egui::RichText::new("Press F2 or double-click text to edit").small().color(pal.muted));
                        }
                        Some(_) => {
                            pill(ui, "SELECTION");
                            if ui.button("Properties (F2)").clicked() {
                                self.open_props_for_sel();
                            }
                            if ui.button("Delete").clicked() {
                                self.delete_selected();
                            }
                        }
                        None => {
                            pill(ui, "SELECT");
                            ui.label(egui::RichText::new("Grid:").color(pal.muted));
                            let mut g = self.project.settings.grid_mm;
                            egui::ComboBox::from_id_salt("opt_grid").width(64.0).selected_text(format!("{g} mm")).show_ui(ui, |ui| {
                                for v in [1.0, 2.0, 4.0, 8.0] {
                                    ui.selectable_value(&mut g, v, format!("{v} mm"));
                                }
                            });
                            if g != self.project.settings.grid_mm {
                                self.checkpoint();
                                self.project.settings.grid_mm = g;
                                self.project.touch();
                            }
                            if ui.add_enabled(has_sheet, egui::Button::new("Fit (O)")).clicked() {
                                self.need_fit = true;
                            }
                            if ui.button("Reports").clicked() {
                                self.show_reports = !self.show_reports;
                            }
                            ui.label(egui::RichText::new("Click symbol to inspect · Double-click for Properties · Ctrl+K Commands").small().color(pal.muted));
                        }
                    }
                    }
                }
            }
        });
    }

    /// Flush 2-tone top-accent tab strip for docks and drawers.
    pub(crate) fn tab_strip<T: PartialEq + Copy>(ui: &mut egui::Ui, cur: &mut T, items: &[(T, &str, Color32)]) {
        let (accent, active_bg, hover_bg, border, text_col, muted_col) = {
            let vis = ui.visuals();
            (
                vis.selection.stroke.color,
                vis.panel_fill,
                vis.widgets.hovered.bg_fill,
                vis.widgets.noninteractive.bg_stroke.color,
                vis.text_color(),
                vis.weak_text_color(),
            )
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (v, label, _col) in items {
                let sel = *cur == *v;
                let w = (16.0 + label.chars().count() as f32 * 6.5).max(52.0);
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
                let p = ui.painter();
                if sel {
                    p.rect_filled(rect, egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, active_bg);
                    p.rect_stroke(rect, egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, Stroke::new(1.0, border), StrokeKind::Inside);
                    p.line_segment([rect.left_top() + vec2(1.0, 1.0), rect.right_top() + vec2(-1.0, 1.0)], Stroke::new(2.0, accent));
                } else if resp.hovered() {
                    p.rect_filled(rect, 3.0, hover_bg);
                }
                p.text(rect.center(), Align2::CENTER_CENTER, *label, FontId::proportional(11.5), if sel { text_col } else { muted_col });
                if resp.clicked() {
                    *cur = *v;
                }
            }
        });
    }

    /// Left Project Dock: tabs in exact order Sheets -> Devices -> Signals -> Panel,
    /// preserving Ohmline's existing folder trees with modernized icons and docked Live Preview.
    pub(crate) fn left_panel(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        #[derive(Clone, Copy, PartialEq)]
        enum LeftGroup {
            Sheets,
            Devices,
            Signals,
            Panel,
        }
        let mut grp = match self.left_tab {
            LeftTab::Sheet => LeftGroup::Sheets,
            LeftTab::Devices => LeftGroup::Devices,
            LeftTab::Signals => LeftGroup::Signals,
            LeftTab::PanelPlaced | LeftTab::PanelNotPlaced => LeftGroup::Panel,
        };
        // Top flush tab bar + close button
        egui::Frame::new().fill(pal.bar).inner_margin(egui::Margin::symmetric(2, 1)).show(ui, |ui| {
            ui.horizontal(|ui| {
                Self::tab_strip(
                    ui,
                    &mut grp,
                    &[
                        (LeftGroup::Sheets, "Sheets", pal.accent),
                        (LeftGroup::Devices, "Devices", pal.ok),
                        (LeftGroup::Signals, "Signals", pal.warn),
                        (LeftGroup::Panel, "Panel", pal.muted),
                    ],
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let x = ui.add(egui::Label::new(egui::RichText::new("✕").size(11.0).color(pal.muted)).sense(Sense::click()));
                    if x.on_hover_text("Collapse Project dock").clicked() {
                        self.pane_close = Some(0);
                    }
                });
            });
        });
        match grp {
            LeftGroup::Sheets => self.left_tab = LeftTab::Sheet,
            LeftGroup::Devices => self.left_tab = LeftTab::Devices,
            LeftGroup::Signals => self.left_tab = LeftTab::Signals,
            LeftGroup::Panel => {
                if !matches!(self.left_tab, LeftTab::PanelPlaced | LeftTab::PanelNotPlaced) {
                    self.left_tab = LeftTab::PanelPlaced;
                }
            }
        }
        // Compact Placed / Not Placed toggle inside Panel tab (no truncated tab labels)
        if matches!(self.left_tab, LeftTab::PanelPlaced | LeftTab::PanelNotPlaced) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ui.selectable_label(self.left_tab == LeftTab::PanelPlaced, "Placed").clicked() {
                    self.left_tab = LeftTab::PanelPlaced;
                }
                if ui.selectable_label(self.left_tab == LeftTab::PanelNotPlaced, "Not Placed").clicked() {
                    self.left_tab = LeftTab::PanelNotPlaced;
                }
            });
        }

        // M8: the preview card's height as drawn last time (its label row follows the font size)
        let preview_key = ui.make_persistent_id("left_dock_preview_h");
        let preview_h = if self.show_preview { ui.data(|m| m.get_temp::<f32>(preview_key)).unwrap_or(126.0) } else { 0.0 };
        let avail = (ui.available_height() - preview_h - 4.0).max(80.0);
        let tree_frame = egui::Frame::new().fill(pal.well).stroke(Stroke::new(1.0, pal.border)).corner_radius(3.0).show(ui, |ui| {
            ui.set_min_height(avail);
            ui.set_width(ui.available_width());
            egui::ScrollArea::both().id_salt("left_scroll").max_height(avail).auto_shrink([false, false]).show(ui, |ui| match self.left_tab {
                LeftTab::Sheet => self.sheet_tree(ui),
                LeftTab::Devices => self.device_tree(ui),
                LeftTab::PanelPlaced => self.panel_tree(ui, true),
                LeftTab::PanelNotPlaced => self.panel_tree(ui, false),
                LeftTab::Signals => self.signal_tree(ui),
            });
        });
        self.tree_rect = tree_frame.response.rect;
        if self.left_tab != LeftTab::Sheet && self.sheet_drag.is_some() && ui.input(|i| i.pointer.any_released()) {
            self.sheet_drag = None;
        }
        if self.left_tab != LeftTab::Devices && self.dev_drag.is_some() && ui.input(|i| i.pointer.any_released()) {
            self.dev_drag = None;
        }

        // Docked Live Preview card at the bottom of the Left Dock (frees bottom drawer height)
        if self.show_preview {
            ui.add_space(4.0);
            let card = egui::Frame::new()
                .fill(pal.sub)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::same(4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("PREVIEW").small().strong().color(pal.muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Label::new(egui::RichText::new("✕").small().color(pal.muted)).sense(Sense::click())).on_hover_text("Hide preview (View ▸ Preview Window)").clicked() {
                                self.show_preview = false;
                            }
                        });
                    });
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(40.0), 92.0), Sense::hover());
                    let p = ui.painter_at(rect);
                    p.rect_filled(rect, 3.0, self.paper_mode.bg());
                    p.rect_stroke(rect, 3.0, Stroke::new(1.0, pal.border), StrokeKind::Inside);
                    crate::theme::with_paper(self.paper_mode, || {
                        self.draw_preview(&p, rect.shrink(4.0));
                    });
                });
            let h = card.response.rect.height() + 4.0;
            ui.data_mut(|m| m.insert_temp(preview_key, h));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tree_row(ui: &mut egui::Ui, indent: f32, expander: Option<bool>, icon: u8, text: &str, info: &str, selected: bool) -> egui::Response {
        let w = ui.available_width().max(200.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 19.0), Sense::click_and_drag());
        let vis = ui.visuals();
        let accent = vis.selection.stroke.color;
        let sel_bg = vis.selection.bg_fill;
        let txt_col = vis.text_color();
        let muted_col = vis.weak_text_color();
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, 3.0, sel_bg);
            p.line_segment([rect.left_top() + vec2(1.0, 2.0), rect.left_bottom() + vec2(1.0, -2.0)], Stroke::new(2.0, accent));
        } else if resp.hovered() {
            p.rect_filled(rect, 3.0, vis.widgets.hovered.bg_fill);
        }
        let x = rect.min.x + 5.0 + indent;
        let cy = rect.center().y;
        if let Some(open) = expander {
            let glyph = if open { "▾" } else { "▸" };
            p.text(pos2(x + 4.0, cy), Align2::CENTER_CENTER, glyph, FontId::proportional(11.0), muted_col);
        }
        let ix = x + 13.0;
        match icon {
            1 => {
                // Sheet icon with crisp corner fold
                let pg = Rect::from_min_size(pos2(ix, cy - 6.0), vec2(10.0, 12.0));
                p.rect_filled(pg, 1.0, vis.extreme_bg_color);
                p.rect_stroke(pg, 1.0, Stroke::new(1.1, muted_col), StrokeKind::Inside);
                p.line_segment([pos2(pg.min.x + 2.0, cy - 2.0), pos2(pg.max.x - 2.0, cy - 2.0)], Stroke::new(1.2, accent));
                p.line_segment([pos2(pg.min.x + 2.0, cy + 1.5), pos2(pg.max.x - 3.0, cy + 1.5)], Stroke::new(1.0, muted_col));
            }
            2 => {
                // Modernized folder icon
                let f = Rect::from_min_size(pos2(ix, cy - 4.5), vec2(13.0, 9.5));
                p.rect_filled(f, 1.5, Color32::from_rgba_unmultiplied(235, 179, 67, 56));
                p.rect_stroke(f, 1.5, Stroke::new(1.2, Color32::from_rgb(196, 142, 24)), StrokeKind::Inside);
                p.line_segment([pos2(ix + 1.0, cy - 5.5), pos2(ix + 6.0, cy - 5.5)], Stroke::new(1.4, Color32::from_rgb(196, 142, 24)));
            }
            3 => {
                // Project root icon
                let pg = Rect::from_min_size(pos2(ix, cy - 6.0), vec2(10.0, 12.0));
                p.rect_filled(pg, 1.5, sel_bg);
                p.rect_stroke(pg, 1.5, Stroke::new(1.2, accent), StrokeKind::Inside);
                p.line_segment([pos2(pg.min.x + 2.5, cy - 2.0), pos2(pg.max.x - 2.5, cy - 2.0)], Stroke::new(1.2, accent));
            }
            4 => {
                for (i, c) in [Color32::from_rgb(45, 110, 220), Color32::from_rgb(40, 165, 78), accent].iter().enumerate() {
                    p.rect_filled(Rect::from_min_size(pos2(ix + i as f32 * 4.0, cy - 4.5), vec2(3.5, 9.0)), 1.0, *c);
                }
            }
            5 => {
                p.circle_filled(pos2(ix + 5.0, cy), 3.5, Color32::from_rgb(40, 165, 78));
            }
            6 => {
                p.circle_stroke(pos2(ix + 5.0, cy), 3.5, Stroke::new(1.3, Color32::from_rgb(212, 155, 26)));
            }
            _ => {}
        }
        let tx = ix + 18.0;
        p.text(pos2(tx, cy), Align2::LEFT_CENTER, text, FontId::proportional(12.0), txt_col);
        if !info.is_empty() {
            let ix2 = (rect.min.x + 158.0).max(tx + text.chars().count() as f32 * 6.8 + 10.0);
            p.text(pos2(ix2, cy), Align2::LEFT_CENTER, info, FontId::proportional(11.5), muted_col);
        }
        resp
    }

    fn signal_tree(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let pal = self.palette();
        let w = ui.available_width();
        let (hr, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
        ui.painter().rect_filled(hr, 0.0, pal.sub);
        ui.painter().text(hr.min + vec2(6.0, 10.0), Align2::LEFT_CENTER, "Signals", FontId::proportional(11.5), pal.muted);
        let pots = &self.derived.potentials;
        let mut list: Vec<(bool, String, usize, usize)> =
            pots.iter().enumerate().filter(|(_, p)| !p.pins.is_empty()).map(|(i, p)| (!p.user, p.signal.clone(), i, p.pins.len())).collect();
        list.sort_by(|a, b| (a.0, natural(&a.1)).cmp(&(b.0, natural(&b.1))));
        Self::tree_row(ui, 0.0, Some(true), 3, &self.project.name.clone(), "", false).context_menu(crate::trees::tree_props_item);
        let mut act: Option<(usize, bool)> = None;
        let cfg = self.project.settings.trees.signals.clone();
        if cfg.sort_by && !cfg.levels.is_empty() {
            // sorted by the user's keys (Tree Control Properties ▸ Sort by)
            use crate::treecfg::{folder_label, group, signal_value, Group};
            let items: Vec<((usize, String, usize), Vec<String>)> =
                list.iter().map(|(_, name, k, n)| ((*k, name.clone(), *n), cfg.levels.iter().map(|l| signal_value(&self.project, &self.derived, *k, &l.key)).collect())).collect();
            let root = group(&items, &cfg.levels);
            fn show(app: &App, ui: &mut egui::Ui, g: &Group<(usize, String, usize)>, ind: f32, cfg: &TreeConfig, act: &mut Option<(usize, bool)>) {
                for sub in &g.groups {
                    let key = &cfg.levels[sub.level].key;
                    let fid = ui.make_persistent_id(("sig_q", sub.path.join("\u{1}")));
                    let open: bool = ui.data_mut(|d| *d.get_temp_mut_or(fid, false));
                    let r = App::tree_row(ui, ind, Some(open), 2, &folder_label(&app.project.settings, key, &sub.value), &format!("{} signals", count(sub)), false).on_hover_text(key.label());
                    if r.clicked() {
                        ui.data_mut(|d| d.insert_temp(fid, !open));
                    }
                    r.context_menu(crate::trees::tree_props_item);
                    if open {
                        show(app, ui, sub, ind + 16.0, cfg, act);
                    }
                }
                for (k, name, n) in &g.items {
                    app.signal_row(ui, ind, *k, name, *n, act);
                }
            }
            fn count(g: &Group<(usize, String, usize)>) -> usize {
                g.items.len() + g.groups.iter().map(count).sum::<usize>()
            }
            show(self, ui, &root, 16.0, &cfg, &mut act);
        } else {
            let fid = ui.make_persistent_id("sig_folder_open");
            let open: bool = ui.data_mut(|d| *d.get_temp_mut_or(fid, true));
            let r = Self::tree_row(ui, 16.0, Some(open), 2, "Project Signals", "", false);
            r.context_menu(crate::trees::tree_props_item);
            if r.clicked() {
                ui.data_mut(|d| d.insert_temp(fid, !open));
            }
            if !open {
                return;
            }
            for (_, name, k, n) in list {
                self.signal_row(ui, 16.0, k, &name, n, &mut act);
            }
        }
        if let Some((k, was)) = act {
            self.set_signal_highlight_member(k, !was);
        }
        if let Some(k) = ui.data_mut(|m| m.remove_temp::<usize>(egui::Id::unique(SIG_PROPS_REQ))) {
            self.open_signal_props(k);
        }
    }

    /// One signal of the Signals tree: click highlights it (again: off).
    fn signal_row(&self, ui: &mut egui::Ui, ind: f32, k: usize, name: &str, n: usize, act: &mut Option<(usize, bool)>) {
        let pal = self.palette();
        let w = ui.available_width();
        let (rect, r) = ui.allocate_exact_size(vec2(w.max(200.0), 19.0), Sense::click());
        let p = ui.painter();
        if self.hi_nets.contains(&k) {
            p.rect_filled(rect, 3.0, pal.ok_soft);
            p.line_segment([rect.left_top() + vec2(1.0, 2.0), rect.left_bottom() + vec2(1.0, -2.0)], Stroke::new(2.0, pal.ok));
        } else if r.hovered() {
            p.rect_filled(rect, 3.0, pal.hover);
        }
        let x = rect.min.x + ind + 26.0;
        p.circle_filled(pos2(x, rect.center().y), 3.0, pal.accent);
        p.text(pos2(x + 10.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::monospace(12.0), pal.text);
        p.text(pos2(rect.max.x - 8.0, rect.center().y), Align2::RIGHT_CENTER, format!("{n} pins"), FontId::proportional(11.0), pal.muted);
        let r = r.on_hover_text(format!("Click to highlight signal {name} ({n} pins)"));
        if r.clicked() {
            *act = Some((k, self.hi_nets.contains(&k)));
        }
        r.context_menu(|ui| {
            if crate::menus::item(ui, "Highlight", "", true) {
                *act = Some((k, false));
            }
            // G82: no conductor-logic-line view exists; never alias this label to net highlighting.
            crate::menus::planned(ui, "Highlight Conductor Logic Lines of Signal", "F6");
            crate::menus::planned(ui, "Place", "");
            crate::menus::planned(ui, "Signal Format...", "");
            if crate::menus::item(ui, "Signal Properties...", "", true) {
                ui.data_mut(|m| m.insert_temp(egui::Id::unique(SIG_PROPS_REQ), k));
                ui.close();
            }
            ui.separator();
            if crate::menus::item(ui, "Tree Control Properties...", "", true) {
                ui.data_mut(|m| m.insert_temp(egui::Id::unique(crate::trees::TREE_PROPS_REQ), true));
                ui.close();
            }
        });
    }

    /// Right Dock: Library (default, preserving Ohmline's Component/Symbol/Misc folder tree) |
    /// Inspector (quick inline edits + U3 visibility + multi-gate jump) | Split (both together).
    pub(crate) fn right_panel(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let mut mode = self.right_dock_mode;
        egui::Frame::new().fill(pal.bar).inner_margin(egui::Margin::symmetric(2, 1)).show(ui, |ui| {
            ui.horizontal(|ui| {
                Self::tab_strip(
                    ui,
                    &mut mode,
                    &[
                        (RightDockMode::Library, "Library", pal.accent),
                        (RightDockMode::Inspector, "Inspector", pal.ok),
                        (RightDockMode::Split, "◫ Split", pal.muted),
                    ],
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let x = ui.add(egui::Label::new(egui::RichText::new("✕").size(11.0).color(pal.muted)).sense(Sense::click()));
                    if x.on_hover_text("Collapse Right dock").clicked() {
                        self.pane_close = Some(1);
                    }
                });
            });
        });
        self.right_dock_mode = mode;

        match self.right_dock_mode {
            RightDockMode::Library => self.library_browser_ui(ui, ui.available_height()),
            RightDockMode::Inspector => self.inspector_panel_ui(ui, ui.available_height()),
            RightDockMode::Split => {
                let total = ui.available_height().max(180.0);
                let top_h = (total * 0.44).clamp(140.0, 290.0);
                self.inspector_panel_ui(ui, top_h);
                ui.add_space(4.0);
                let rem = (ui.available_height()).max(100.0);
                self.library_browser_ui(ui, rem);
            }
        }
    }

    /// Inline Inspector for the selected device (quick Designation / =HLA / +LOC / Function + U3 checkboxes + Multi-Gate list).
    fn inspector_panel_ui(&mut self, ui: &mut egui::Ui, max_h: f32) {
        let pal = self.palette();
        egui::Frame::new()
            .fill(pal.well)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(3.0)
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_max_height(max_h);
                egui::ScrollArea::vertical().id_salt("inspector_scroll").max_height((max_h - 12.0).max(60.0)).auto_shrink([false, false]).show(ui, |ui| {
                    let dev_id = match self.sel {
                        Some(Sel::Gate(g)) => self.project.gates.get(&g).map(|x| x.device),
                        _ => None,
                    };
                    let Some(did) = dev_id else {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Select a device on the sheet to edit its designation, area, and gates inline.").color(pal.muted));
                        if self.sel.is_some() {
                            ui.add_space(6.0);
                            if ui.button("Open Properties (F2)").clicked() {
                                self.open_props_for_sel();
                            }
                        }
                        return;
                    };
                    let Some(dev_snap) = self.project.devices.get(&did).cloned() else { return };
                    let comp_name = dev_snap.component.clone();
                    let gates: Vec<(Id, u32, Option<Id>, String)> = self
                        .project
                        .device_gates(did)
                        .into_iter()
                        .map(|g| {
                            let sym = self.project.device_comp(&dev_snap).and_then(|c| c.gate(g.gate_no)).map(|gd| gd.symbol.clone()).unwrap_or_else(|| format!("Slot {}", g.gate_no));
                            (g.id, g.gate_no, g.sheet, sym)
                        })
                        .collect();

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("DEVICE IDENTITY").small().strong().color(pal.muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(&comp_name).monospace().small().color(pal.accent_hi));
                        });
                    });
                    ui.add_space(4.0);

                    let mut name = dev_snap.name.clone();
                    let mut hla = dev_snap.hla.clone();
                    let mut loc = dev_snap.loc.clone();
                    let mut func = dev_snap.function.clone();
                    let mut show_name = !dev_snap.hide_name;
                    let mut show_hla = !dev_snap.hide_hla;
                    let mut show_loc = !dev_snap.hide_loc;
                    let mut changed = false;

                    egui::Grid::new("ins_grid").num_columns(2).spacing([6.0, 4.0]).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            changed |= ui.checkbox(&mut show_name, "").on_hover_text("U3: Show designation on drawing").changed();
                            ui.label("Tag");
                        });
                        changed |= ui.add(egui::TextEdit::singleline(&mut name).desired_width(140.0)).changed();
                        ui.end_row();

                        ui.horizontal(|ui| {
                            changed |= ui.checkbox(&mut show_hla, "").on_hover_text("U3: Show =HLA on drawing").changed();
                            ui.label("Assign (=)");
                        });
                        changed |= ui.add(egui::TextEdit::singleline(&mut hla).desired_width(140.0)).changed();
                        ui.end_row();

                        ui.horizontal(|ui| {
                            changed |= ui.checkbox(&mut show_loc, "").on_hover_text("U3: Show +LOC on drawing").changed();
                            ui.label("Loc (+)");
                        });
                        changed |= ui.add(egui::TextEdit::singleline(&mut loc).desired_width(140.0)).changed();
                        ui.end_row();

                        ui.label("Function");
                        changed |= ui.add(egui::TextEdit::singleline(&mut func).desired_width(140.0)).changed();
                        ui.end_row();
                    });

                    if changed {
                        self.checkpoint_edit(&format!("inspector:{did}"));
                        if let Some(d) = self.project.devices.get_mut(&did) {
                            d.name = name;
                            d.hla = hla;
                            d.loc = loc;
                            d.function = func;
                            d.hide_name = !show_name;
                            d.hide_hla = !show_hla;
                            d.hide_loc = !show_loc;
                        }
                        self.project.touch();
                    }

                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("GATES / SYMBOLS").small().strong().color(pal.muted));
                    let mut goto_gate: Option<(Id, Id)> = None;
                    let mut place_gate: Option<Id> = None;
                    for (gid, gno, sh, sym) in gates {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("{gno}. {sym}")).small());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some(sid) = sh {
                                    let sname = self.project.sheet(sid).map(|s| s.name.clone()).unwrap_or_default();
                                    if ui.small_button(format!("/{sname} ↗")).on_hover_text("Jump to gate on sheet").clicked() {
                                        goto_gate = Some((sid, gid));
                                    }
                                } else if ui
                                    .add(egui::Button::new(egui::RichText::new("+ Place").small().color(pal.warn)).fill(pal.warn_soft))
                                    .clicked()
                                {
                                    place_gate = Some(gid);
                                }
                            });
                        });
                    }
                    if let Some((sid, gid)) = goto_gate {
                        self.goto_sheet(sid);
                        self.sel = Some(Sel::Gate(gid));
                        if let Some(g) = self.project.gates.get(&gid) {
                            self.center_on = Some([g.x, g.y]);
                        }
                    }
                    if let Some(gid) = place_gate {
                        self.tool = Tool::PlaceGate { gate: gid, rot: 0 };
                    }
                    ui.add_space(6.0);
                    if ui.button("All Properties (F2)…").clicked() {
                        self.open_props_for_sel();
                    }
                });
            });
    }

    /// Component Database browser: preserves Ohmline's exact folder hierarchy,
    /// `Component | Characteristic` columns, `Component / Symbol / Misc` tabs, and wildcard filters.
    fn library_browser_ui(&mut self, ui: &mut egui::Ui, max_h: f32) {
        let pal = self.palette();
        let mut articles: Vec<String> = self.lib.current_components().map(|c| c.part_number.clone()).filter(|s| !s.is_empty()).collect();
        articles.sort();
        articles.dedup();
        let mut descs: Vec<String> = self.lib.current_components().map(|c| c.description.clone()).filter(|s| !s.is_empty()).collect();
        descs.sort();
        descs.dedup();
        let w = ui.available_width() - 96.0;
        egui::Grid::new("filters").num_columns(2).spacing([6.0, 3.0]).show(ui, |ui| {
            for (label, value, list) in [("Article", &mut self.filter_article, &articles), ("Description", &mut self.filter_desc, &descs)] {
                let lr = ui.label(egui::RichText::new(label).small().color(pal.muted));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add(egui::TextEdit::singleline(value).hint_text("<All> (* ?)").desired_width((w - 22.0).max(60.0))).labelled_by(lr.id);
                    egui::ComboBox::from_id_salt(label).width(18.0).selected_text("").show_ui(ui, |ui| {
                        if ui.selectable_label(value.is_empty(), "<All>").clicked() {
                            value.clear();
                        }
                        for a in list.iter() {
                            if ui.selectable_label(value == a, a).clicked() {
                                *value = a.clone();
                            }
                        }
                    })
                    .response
                    .labelled_by(lr.id);
                });
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            let mut t = self.right_tab;
            Self::tab_strip(
                ui,
                &mut t,
                &[
                    (RightTab::Component, "Component", pal.accent),
                    (RightTab::Symbol, "Symbol", pal.ok),
                    (RightTab::Misc, "Misc", pal.warn),
                ],
            );
            self.right_tab = t;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if (!self.filter_article.is_empty() || !self.filter_desc.is_empty()) && ui.small_button("Reset").clicked() {
                    self.filter_article.clear();
                    self.filter_desc.clear();
                }
            });
        });
        // M8: what the filter rows and tabs above left over, not a fixed 86 px guess
        let avail = ui.available_height().min(max_h).max(80.0);
        egui::Frame::new().fill(pal.well).stroke(Stroke::new(1.0, pal.border)).corner_radius(3.0).show(ui, |ui| {
            ui.set_min_height(avail);
            ui.set_width(ui.available_width());
            let w = ui.available_width();
            let (hr, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(hr, 0.0, pal.sub);
            let head = match self.right_tab {
                RightTab::Component => "Component",
                RightTab::Symbol => "Symbol",
                RightTab::Misc => "Misc",
            };
            p.text(hr.min + vec2(6.0, 10.0), Align2::LEFT_CENTER, head, FontId::proportional(11.5), pal.muted);
            p.line_segment([pos2(hr.min.x + w * 0.62, hr.min.y), pos2(hr.min.x + w * 0.62, hr.max.y)], Stroke::new(1.0, pal.border));
            p.text(hr.min + vec2(w * 0.62 + 6.0, 10.0), Align2::LEFT_CENTER, "Characteristic", FontId::proportional(11.5), pal.muted);
            egui::ScrollArea::both().id_salt("db_scroll").max_height((avail - 22.0).max(50.0)).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                match self.right_tab {
                    RightTab::Component => self.component_tree(ui, w),
                    RightTab::Symbol => self.symbol_tree(ui, w),
                    RightTab::Misc => self.misc_tree(ui, w),
                }
            });
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn lib_row(ui: &mut egui::Ui, w: f32, indent: f32, expander: Option<bool>, folder: bool, text: &str, info: &str, selected: bool) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 19.0), Sense::click_and_drag());
        let vis = ui.visuals();
        let accent = vis.selection.stroke.color;
        let sel_bg = vis.selection.bg_fill;
        let txt_col = vis.text_color();
        let muted_col = vis.weak_text_color();
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, 3.0, sel_bg);
            p.line_segment([rect.left_top() + vec2(1.0, 2.0), rect.left_bottom() + vec2(1.0, -2.0)], Stroke::new(2.0, accent));
        } else if resp.hovered() {
            p.rect_filled(rect, 3.0, vis.widgets.hovered.bg_fill);
        }
        let x = rect.min.x + 5.0 + indent;
        let cy = rect.center().y;
        if let Some(open) = expander {
            let glyph = if open { "▾" } else { "▸" };
            p.text(pos2(x + 4.0, cy), Align2::CENTER_CENTER, glyph, FontId::proportional(11.0), muted_col);
        }
        let ix = x + 13.0;
        if folder {
            let f = Rect::from_min_size(pos2(ix, cy - 4.5), vec2(13.0, 9.5));
            p.rect_filled(f, 1.5, Color32::from_rgba_unmultiplied(235, 179, 67, 56));
            p.rect_stroke(f, 1.5, Stroke::new(1.2, Color32::from_rgb(196, 142, 24)), StrokeKind::Inside);
            p.line_segment([pos2(ix + 1.0, cy - 5.5), pos2(ix + 6.0, cy - 5.5)], Stroke::new(1.4, Color32::from_rgb(196, 142, 24)));
        }
        let tx = if folder { ix + 18.0 } else { ix + 2.0 };
        let col_x = rect.min.x + w * 0.62;
        let clip = Rect::from_min_max(rect.min, pos2(col_x - 4.0, rect.max.y));
        p.with_clip_rect(clip).text(pos2(tx, cy), Align2::LEFT_CENTER, text, FontId::proportional(12.0), txt_col);
        p.text(pos2(col_x + 6.0, cy), Align2::LEFT_CENTER, info, FontId::proportional(11.5), muted_col);
        resp
    }

    fn component_tree(&mut self, ui: &mut egui::Ui, w: f32) {
        let fa = self.filter_article.to_lowercase();
        let fd = self.filter_desc.to_lowercase();
        let mut groups: std::collections::BTreeMap<String, Vec<(String, u32, String, String)>> = Default::default();
        for c in self.lib.current_components() {
            if c.kind == CompKind::SignalRef {
                continue;
            }
            // `*` and `?` are wildcards as in the original (G21); plain text still finds a part
            if !fa.is_empty() && !crate::model::text_matches(&c.part_number, &fa) && !crate::model::text_matches(&c.name, &fa) {
                continue;
            }
            if !fd.is_empty() && !crate::model::text_matches(&c.description, &fd) {
                continue;
            }
            let folder = c.class_path.first().cloned().unwrap_or_else(|| "Unclassified".into());
            groups.entry(folder).or_default().push((c.name.clone(), c.version, c.part_number.clone(), c.description.clone()));
        }
        let root = self.lib_path.display().to_string();
        Self::lib_row(ui, w, 0.0, Some(true), false, &root, "", false).on_hover_text("Component library file");
        let filtering = !fa.is_empty() || !fd.is_empty();
        let mut action: Option<(String, u32, bool)> = None;
        let mut sym_pick: Option<String> = None;
        let mut edit: Option<String> = None;
        for (folder, items) in groups {
            let id = ui.make_persistent_id(("folder", &folder));
            let mut open = ui.data_mut(|d| *d.get_temp_mut_or(id, false));
            let r = Self::lib_row(ui, w, 16.0, Some(open || filtering), true, &folder, "", false);
            if r.clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_temp(id, open));
            }
            if open || filtering {
                for (name, ver, pn, desc) in items {
                    let comp_id = ui.make_persistent_id(("comp_exp", &name, ver));
                    let mut comp_open = ui.data_mut(|d| *d.get_temp_mut_or(comp_id, false));
                    let sel = self.lib_sel == Some(LibSel::Comp(name.clone(), ver));
                    let gates_info: Vec<(u32, String, String)> = self
                        .lib
                        .component(&name, ver)
                        .map(|c| {
                            c.gates
                                .iter()
                                .map(|g| {
                                    let pins = g
                                        .map
                                        .iter()
                                        .filter_map(|(_, pno)| c.pin(*pno).map(|p| p.name.clone()))
                                        .collect::<Vec<_>>()
                                        .join(",");
                                    (g.no, g.symbol.clone(), pins)
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let r = Self::lib_row(ui, w, 32.0, Some(comp_open), false, &name, &pn, sel).on_hover_text(&desc);
                    let exp_max_x = r.rect.min.x + 32.0 + 14.0;
                    if r.clicked() {
                        if r.interact_pointer_pos().map(|p| p.x <= exp_max_x).unwrap_or(false) {
                            comp_open = !comp_open;
                            ui.data_mut(|d| d.insert_temp(comp_id, comp_open));
                        }
                        action = Some((name.clone(), ver, false));
                    }
                    // G22: double-click expands/collapses the component row (placement is by drag or context menu)
                    if r.double_clicked() {
                        comp_open = !comp_open;
                        ui.data_mut(|d| d.insert_temp(comp_id, comp_open));
                        action = Some((name.clone(), ver, false));
                    }
                    if r.drag_started() {
                        action = Some((name.clone(), ver, true));
                    }
                    if !r.long_touched() {
                        r.context_menu(|ui| {
                            if ui.button("Place on sheet").clicked() {
                                action = Some((name.clone(), ver, true));
                                ui.close();
                            }
                            if ui.button("Edit component…").clicked() {
                                edit = Some(name.clone());
                                ui.close();
                            }
                        });
                    }
                    if comp_open {
                        for (gno, sym_name, pins) in gates_info {
                            let ssel = self.lib_sel == Some(LibSel::Symbol(sym_name.clone()));
                            let lbl = format!("{} (slot {gno})", sym_name);
                            let sr = Self::lib_row(ui, w, 48.0, None, false, &lbl, &pins, ssel);
                            if sr.clicked() {
                                sym_pick = Some(sym_name.clone());
                            }
                            if sr.drag_started() {
                                action = Some((name.clone(), ver, true));
                            }
                        }
                    }
                }
            }
        }
        if let Some(sn) = sym_pick {
            self.lib_sel = Some(LibSel::Symbol(sn));
            self.tree_pick = None;
        }
        if let Some((n, v, place)) = action {
            self.lib_sel = Some(LibSel::Comp(n.clone(), v));
            self.tree_pick = None;
            if place {
                self.start_place_comp(&n, v);
            }
        }
        if let Some(n) = edit {
            self.editor.open_for_with_fallback(&self.lib, &self.project.library, Some(&n));
        }
    }

    fn symbol_tree(&mut self, ui: &mut egui::Ui, w: f32) {
        ui.horizontal(|ui| {
            if ui.small_button("+ New symbol…").clicked() {
                self.editor.open_symbol_with_fallback(&self.lib, &self.project.library, None);
            }
        });
        let mut groups: std::collections::BTreeMap<String, Vec<(String, String)>> = Default::default();
        for s in &self.lib.symbols {
            groups.entry(s.class.clone()).or_default().push((s.name.clone(), s.description.clone()));
        }
        let mut pick = None;
        let mut edit_sym = None;
        let mut place: Option<String> = None;
        for (folder, items) in groups {
            Self::lib_row(ui, w, 0.0, Some(true), true, &folder, "", false);
            for (n, d) in items {
                let sel = self.lib_sel == Some(LibSel::Symbol(n.clone()));
                let r = Self::lib_row(ui, w, 16.0, None, false, &n, &d, sel);
                if r.clicked() {
                    pick = Some(n.clone());
                }
                // drag (or double-click) a symbol onto the sheet: a graphical symbol with connections
                if r.drag_started() || r.double_clicked() {
                    place = Some(n.clone());
                }
                let r = r.on_hover_text("Drag onto a schematic sheet to place this symbol on its own (graphical, with connection points)");
                if !r.long_touched() {
                    r.context_menu(|ui| {
                        if ui.button("Place on sheet").clicked() {
                            place = Some(n.clone());
                            ui.close();
                        }
                        if ui.button("Edit symbol…").clicked() {
                            edit_sym = Some(n.clone());
                            ui.close();
                        }
                    });
                }
            }
        }
        if let Some(n) = pick {
            self.lib_sel = Some(LibSel::Symbol(n));
            self.tree_pick = None;
        }
        if let Some(n) = edit_sym {
            self.editor.open_symbol_with_fallback(&self.lib, &self.project.library, Some(&n));
        }
        if let Some(n) = place {
            self.lib_sel = Some(LibSel::Symbol(n.clone()));
            self.start_place_symbol(&n);
        }
    }

    fn misc_tree(&mut self, ui: &mut egui::Ui, w: f32) {
        Self::lib_row(ui, w, 0.0, Some(true), true, "Signal references", "", false);
        let mut action = None;
        let items: Vec<(String, u32, String)> = self.lib.current_components().filter(|c| c.kind == CompKind::SignalRef).map(|c| (c.name.clone(), c.version, c.description.clone())).collect();
        for (n, v, d) in items {
            let sel = self.lib_sel == Some(LibSel::Comp(n.clone(), v));
            let shown = if n.to_uppercase().contains("OUT") { "Signal TO" } else { "Signal FROM" };
            let r = Self::lib_row(ui, w, 16.0, None, false, shown, &d, sel);
            if r.clicked() {
                action = Some((n.clone(), v, false));
            }
            if r.double_clicked() || r.drag_started() {
                action = Some((n.clone(), v, true));
            }
        }
        Self::lib_row(ui, w, 0.0, Some(true), true, "Sheet formats", "", false);
        Self::lib_row(ui, w, 16.0, None, false, "A3 landscape, 8 columns x 6 rows", "420 x 297 mm", false);
        if let Some((n, v, place)) = action {
            self.lib_sel = Some(LibSel::Comp(n.clone(), v));
            self.tree_pick = None;
            if place {
                self.start_place_comp(&n, v);
            }
        }
    }

    /// Slim collapsible Diagnostics & Messages drawer (Live Preview now lives in the Left Dock).
    pub(crate) fn bottom_area(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let n_issues = self.derived.checks.iter().filter(|c| engine::verify_allows(self.project.settings.verify_level, c.severity)).count();
        let mut tab = self.bottom_tab;
        egui::Frame::new().fill(pal.bar).inner_margin(egui::Margin::symmetric(4, 1)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let res_lbl = if n_issues > 0 { format!("Verify Results ({n_issues})") } else { "Verify Results".into() };
                Self::tab_strip(
                    ui,
                    &mut tab,
                    &[
                        (BottomTab::Results, &res_lbl, pal.warn),
                        (BottomTab::Messages, "Messages Log", pal.muted),
                    ],
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let x = ui.add(egui::Label::new(egui::RichText::new("✕").size(11.0).color(pal.muted)).sense(Sense::click()));
                    if x.on_hover_text("Collapse diagnostics drawer").clicked() {
                        self.pane_close = Some(2);
                    }
                    if ui
                        .add(egui::Button::new(egui::RichText::new("✓ Verify").small().color(pal.ok)).fill(pal.ok_soft).stroke(Stroke::new(1.0, pal.ok)))
                        .on_hover_text("Run project verification")
                        .clicked()
                    {
                        self.run_check();
                    }
                });
            });
        });
        self.bottom_tab = tab;

        let mut goto: Option<(Id, Option<[f32; 2]>)> = None;
        egui::Frame::new().fill(pal.well).stroke(Stroke::new(1.0, pal.border)).corner_radius(3.0).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
            // Measure inside the frame so its vertical inner_margin (6 px) never feeds back
            // into the resizable bottom panel and causes it to creep upward every frame.
            let inner_h = ui.available_height().max(20.0);
            ui.set_width(ui.available_width());
            egui::ScrollArea::both().id_salt("msg_scroll").max_height(inner_h).auto_shrink([false, false]).stick_to_bottom(self.bottom_tab == BottomTab::Messages).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                match self.bottom_tab {
                    BottomTab::Messages => {
                        for m in &self.messages {
                            let col = if m.starts_with("E -") {
                                pal.err
                            } else if m.starts_with("W -") {
                                pal.warn
                            } else {
                                pal.muted
                            };
                            ui.label(egui::RichText::new(m).monospace().size(11.5).color(col));
                        }
                    }
                    BottomTab::Results => {
                        let shown: Vec<_> = self.derived.checks.iter().filter(|c| engine::verify_allows(self.project.settings.verify_level, c.severity)).collect();
                        if shown.is_empty() {
                            ui.horizontal(|ui| {
                                egui::Frame::new().fill(pal.ok_soft).corner_radius(3.0).inner_margin(egui::Margin::symmetric(5, 1)).show(ui, |ui| {
                                    ui.label(egui::RichText::new("I -").monospace().small().strong().color(pal.ok));
                                });
                                ui.label(egui::RichText::new("No problems found — schematic checks passed.").color(pal.muted));
                            });
                        }
                        for c in shown {
                            let (tag, col, bg) = match c.severity {
                                Severity::Error => ("E -", pal.err, pal.err_soft),
                                Severity::Warning => ("W -", pal.warn, pal.warn_soft),
                                Severity::Info => ("I -", pal.ok, pal.ok_soft),
                            };
                            ui.horizontal(|ui| {
                                egui::Frame::new().fill(bg).corner_radius(3.0).inner_margin(egui::Margin::symmetric(5, 1)).show(ui, |ui| {
                                    ui.label(egui::RichText::new(tag).monospace().small().strong().color(col));
                                });
                                let r = ui.add(egui::Label::new(egui::RichText::new(&c.text).size(12.0).color(pal.text)).sense(Sense::click()));
                                if r.clicked() {
                                    if let Some(s) = c.sheet {
                                        goto = Some((s, c.at));
                                    }
                                }
                            });
                        }
                    }
                }
            });
        });
        if let Some((s, at)) = goto {
            self.goto_sheet(s);
            self.center_on = at;
        }
    }

    /// The selected tree item in the Preview window, as the original shows it: a device or symbol
    /// as its symbol with the designation (=HLA +LOC -NAME) and part number beside it, a sheet as
    /// a thumbnail of that sheet. Returns false when there is nothing to show.
    fn draw_tree_pick(&self, p: &egui::Painter, rect: Rect) -> bool {
        let gate = match self.tree_pick {
            Some(TreePick::Sheet(s)) => {
                if self.project.sheet(s).is_none() {
                    return false;
                }
                let [sw, sh] = self.project.sheet_frame(s).size();
                let z = (rect.width() / sw).min(rect.height() / sh);
                let origin = rect.center() - vec2(sw * z / 2.0, sh * z / 2.0);
                p.rect_filled(Rect::from_min_size(origin, vec2(sw * z, sh * z)), 0.0, crate::app::c32([255, 255, 255]));
                let mut pen = EguiPen { painter: p.clone(), origin, z, open_ends: false };
                render::draw_sheet(&self.project, &self.derived, s, &mut pen);
                return true;
            }
            Some(TreePick::Gate(g)) => self.project.gates.get(&g).cloned(),
            Some(TreePick::Device(d)) => {
                let mut gs: Vec<GateInst> = self.project.device_gates(d).into_iter().cloned().collect();
                gs.sort_by_key(|g| g.gate_no);
                gs.into_iter().next()
            }
            None => None,
        };
        let Some(g) = gate else { return false };
        let Some(dev) = self.project.devices.get(&g.device) else { return false };
        let Some((comp, _, sym)) = self.project.gate_def(&g) else { return false };
        let (lo, hi) = sym.bbox();
        // room on the left for the designation, like the original
        let label_w = 0.38 * rect.width();
        let area = Rect::from_min_max(pos2(rect.min.x + label_w, rect.min.y), rect.max);
        let w = (hi[0] - lo[0]).max(1.0) + 8.0;
        let h = (hi[1] - lo[1]).max(1.0) + 8.0;
        let z = (area.width() / w).min(area.height() / h).min(10.0);
        let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let origin = area.center() - vec2(c[0] * z, c[1] * z);
        let pal = self.palette();
        // the symbol on a piece of paper: the pen maps ink and paper for the paper mode, so the
        // symbol reads in every UI theme / paper combination
        p.rect_filled(area.shrink(2.0), 3.0, crate::app::c32([255, 255, 255]));
        let mut pen = EguiPen { painter: p.clone(), origin, z, open_ends: false };
        render::draw_symbol_graphics(&sym, 0, [0.0, 0.0], &mut pen, render::INK);
        let sep = &self.project.settings;
        let mut lines: Vec<String> = vec![];
        if !dev.hla.is_empty() {
            lines.push(format!("{}{}", sep.sep_hla, dev.hla));
        }
        if !dev.loc.is_empty() {
            lines.push(format!("{}{}", sep.sep_loc, dev.loc));
        }
        lines.push(format!("{}{}", sep.sep_dev, dev.name));
        let font = FontId::proportional(15.0);
        let lh = 17.0;
        let top = rect.center().y - lh * lines.len() as f32 / 2.0;
        for (i, l) in lines.iter().enumerate() {
            p.text(pos2(area.min.x - 6.0, top + lh * (i as f32 + 0.5)), Align2::RIGHT_CENTER, l, font.clone(), pal.text);
        }
        if !comp.part_number.is_empty() {
            p.text(pos2(area.min.x - 6.0, top + lh * (lines.len() as f32 + 0.4)), Align2::RIGHT_CENTER, &comp.part_number, FontId::proportional(11.0), pal.muted);
        }
        true
    }

    fn draw_embedded_image(p: &egui::Painter, rect: Rect, pic: &EmbeddedImage) -> bool {
        if pic.width == 0 || pic.height == 0 {
            return false;
        }
        let scale = (rect.width() / pic.width as f32).min(rect.height() / pic.height as f32);
        let draw_w = pic.width as f32 * scale;
        let draw_h = pic.height as f32 * scale;
        let origin = rect.center() - vec2(draw_w / 2.0, draw_h / 2.0);
        let draw_rect = Rect::from_min_size(origin, vec2(draw_w, draw_h));
        crate::app::draw_cached_image(p, draw_rect, pic)
    }

    fn draw_preview(&self, p: &egui::Painter, rect: Rect) {
        let pal = self.palette();
        if self.draw_tree_pick(p, rect) {
            return;
        }
        // G10: if the selected database component has an embedded product picture, display it in Preview
        if let Some(LibSel::Comp(n, v)) = &self.lib_sel {
            if let Some(cdef) = self.lib.component(n, *v) {
                if let Some(pic) = &cdef.picture {
                    let inner = rect.shrink2(vec2(6.0, 16.0));
                    if Self::draw_embedded_image(p, inner, pic) {
                        p.text(rect.left_top(), Align2::LEFT_TOP, format!("{}  {}", cdef.part_number, cdef.supplier), FontId::proportional(11.0), pal.muted);
                        p.text(rect.left_bottom(), Align2::LEFT_BOTTOM, format!("{} pins · {} symbols (product image)", cdef.pins.len(), cdef.gates.len()), FontId::proportional(11.0), pal.muted);
                        return;
                    }
                }
            }
        }
        let sym_to_show: Option<&SymbolDef> = match &self.lib_sel {
            Some(LibSel::Comp(n, v)) => self.lib.component(n, *v).and_then(|c| c.gates.first()).and_then(|g| self.lib.symbol(&g.symbol)),
            Some(LibSel::Symbol(n)) => self.lib.symbol(n),
            None => None,
        };
        if let Some(sym) = sym_to_show {
            let (lo, hi) = sym.bbox();
            let w = (hi[0] - lo[0]).max(1.0) + 10.0;
            let h = (hi[1] - lo[1]).max(1.0) + 10.0;
            let z = (rect.width() / w).min(rect.height() / h).min(10.0);
            let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            let origin = rect.center() - vec2(c[0] * z, c[1] * z);
            p.rect_filled(rect.shrink2(vec2(2.0, 14.0)), 3.0, crate::app::c32([255, 255, 255]));
            let mut pen = EguiPen { painter: p.clone(), origin, z, open_ends: false };
            render::draw_symbol_graphics(&sym, 0, [0.0, 0.0], &mut pen, render::INK);
            for n in &sym.nodes {
                pen.circle([n.x, n.y], 0.5, 0.1, [0, 100, 220], Some([0, 100, 220]));
            }
            if let Some(LibSel::Comp(n, v)) = &self.lib_sel {
                if let Some(cdef) = self.lib.component(n, *v) {
                    p.text(rect.left_top(), Align2::LEFT_TOP, format!("{}  {}", cdef.part_number, cdef.supplier), FontId::proportional(11.0), pal.muted);
                    p.text(rect.left_bottom(), Align2::LEFT_BOTTOM, format!("{} pins · {} symbols", cdef.pins.len(), cdef.gates.len()), FontId::proportional(11.0), pal.muted);
                }
            }
            return;
        }
        if self.cur_sheet == 0 || self.project.sheet(self.cur_sheet).is_none() {
            return;
        }
        let [sw, sh] = self.project.sheet_frame(self.cur_sheet).size();
        let z = (rect.width() / sw).min(rect.height() / sh);
        let origin = rect.center() - vec2(sw * z / 2.0, sh * z / 2.0);
        let paper = Rect::from_min_size(origin, vec2(sw * z, sh * z));
        p.rect_filled(paper, 0.0, crate::app::c32([255, 255, 255]));
        let mut pen = EguiPen { painter: p.clone(), origin, z, open_ends: false };
        render::draw_sheet(&self.project, &self.derived, self.cur_sheet, &mut pen);
    }

    /// Precision CAD status bar: active tool badge, live hint, mm coordinates + IEC zone,
    /// Grid & Open-Ends toggles, and interactive Zoom controls.
    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let has_sheet = self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some();
        ui.horizontal(|ui| {
            let mode_tag = match &self.tool {
                Tool::Select => "SELECT",
                Tool::Wire(_) => "WIRE",
                Tool::BatchWire { .. } => "BATCH",
                Tool::Autoconnect { .. } => "AUTO-WIRE",
                Tool::PlaceComp { name, .. } if name.eq_ignore_ascii_case("SIG-OUT") => "REF TO",
                Tool::PlaceComp { name, .. } if name.eq_ignore_ascii_case("SIG-IN") => "REF FROM",
                Tool::PlaceComp { .. } | Tool::PlaceGate { .. } | Tool::PlaceTerminal { .. } => "PLACE",
                Tool::Field { .. } => "FIELD",
                Tool::Text => "TEXT",
                Tool::Shape { .. } => "SHAPE",
                Tool::Zoom { .. } => "ZOOM",
                Tool::Paste { .. } => "PASTE",
            };
            egui::Frame::new().fill(pal.accent_soft).corner_radius(3.0).inner_margin(egui::Margin::symmetric(5, 1)).show(ui, |ui| {
                ui.label(egui::RichText::new(mode_tag).monospace().small().strong().color(pal.accent_hi));
            });
            match (&self.status_note, &self.tool) {
                (Some(n), Tool::Wire(_)) => ui.label(egui::RichText::new(n).small().color(pal.err)),
                _ => ui.label(egui::RichText::new("Ready · C Wire · B Batch · T Text · O Fit · Ctrl+K Commands").small().color(pal.muted)),
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ui.add_enabled(has_sheet, egui::Button::new("Fit").small()).on_hover_text("Fit to window (O)").clicked() {
                    self.need_fit = true;
                }
                if ui.add_enabled(has_sheet, egui::Button::new("+").small()).on_hover_text("Zoom in").clicked() {
                    self.zoom_by(1.25);
                }
                ui.label(egui::RichText::new(format!("{:.0}%", self.zoom / 3.78 * 100.0)).monospace().small().color(pal.text));
                if ui.add_enabled(has_sheet, egui::Button::new("−").small()).on_hover_text("Zoom out").clicked() {
                    self.zoom_by(0.8);
                }
                ui.separator();
                let oe_btn = egui::Button::new(egui::RichText::new("Open Ends").small().color(if self.mark_open_ends { pal.accent_hi } else { pal.muted }))
                    .fill(if self.mark_open_ends { pal.accent_soft } else { pal.elev });
                if ui.add(oe_btn).on_hover_text("View ▸ Open Connection Ends").clicked() {
                    self.mark_open_ends = !self.mark_open_ends;
                }
                let hr = crate::app::high_res_images();
                let img_lbl = if hr { "Img: HD" } else { "Img: Low" };
                let img_btn = egui::Button::new(egui::RichText::new(img_lbl).small().color(if hr { pal.accent_hi } else { pal.muted }))
                    .fill(if hr { pal.accent_soft } else { pal.elev });
                if ui.add(img_btn).on_hover_text("Toggle embedded image resolution: HD (full-res cached GPU texture) vs. Low (≤256 px for low-memory/slow devices)").clicked() {
                    let next = !hr;
                    crate::app::set_high_res_images(next);
                    crate::prefs::store("high_res_images", &next);
                }
                let g_lbl = if self.show_grid { format!("Grid {} mm", self.project.settings.grid_mm) } else { "Grid Off".into() };
                if ui.add(egui::Button::new(egui::RichText::new(g_lbl).small()).fill(pal.elev)).on_hover_text("Toggle drawing grid").clicked() {
                    self.show_grid = !self.show_grid;
                }
                ui.separator();
                if let Some(m) = self.mouse_mm {
                    let mut readout = format!("X:{:.1}  Y:{:.1} mm", m[0], m[1]);
                    if has_sheet {
                        let sf = self.project.sheet_frame(self.cur_sheet);
                        if m[0] >= 0.0 && m[0] <= sf.size()[0] && m[1] >= 0.0 && m[1] <= sf.size()[1] {
                            readout.push_str(&format!(" · Col {} Row {}", sf.column_of(m[0]), sf.row_of(m[1])));
                        }
                    }
                    ui.label(egui::RichText::new(readout).monospace().small().color(pal.text));
                }
            });
        });
    }
}

impl App {
    /// Text format bar (bottom toolbar): font, size, bold, italic, underline and colour. With
    /// texts selected it changes them (one undo step per change); otherwise it sets the look of
    /// the next text inserted.
    pub(crate) fn text_format_bar(&mut self, ui: &mut egui::Ui) {
        let snap = self.selection_snapshot();
        let (sel, labels) = (snap.texts, snap.labels);
        // a symbol's texts take the look given on the sheet (alignment as drawn)
        let label_text = |app: &Self, (g, slot): (Id, u32)| app.project.gates.get(&g).and_then(|gi| crate::render::gate_texts(&app.project, &app.derived, gi).into_iter().find(|t| t.slot == slot));
        let (mut st, mut h) = match (sel.first().and_then(|t| self.project.texts.get(t)), labels.first().and_then(|l| label_text(self, *l))) {
            (Some(t), _) => (t.style, t.h),
            (None, Some(gt)) => (TextStyle { align: gt.align, ..gt.style.unwrap_or_default() }, gt.h),
            (None, None) => (self.text_style, self.text_h),
        };
        let (st0, h0) = (st, h);
        let tip = if sel.is_empty() { "for the next text inserted" } else { "for the selected text(s)" };
        egui::ComboBox::from_id_salt("tf_font").width(118.0).selected_text(st.font.name()).show_ui(ui, |ui| {
            for f in TextFont::ALL {
                ui.selectable_value(&mut st.font, f, f.name());
            }
        })
        .response
        .on_hover_text(format!("Font {tip}"));
        ui.add(egui::DragValue::new(&mut h).range(0.5..=100.0).speed(0.1).max_decimals(1).suffix(" mm")).on_hover_text(format!("Text height {tip}"));
        // a drag on the size is one undo step
        egui::ComboBox::from_id_salt("tf_size").width(14.0).selected_text("").show_ui(ui, |ui| {
            for v in [1.8, 2.0, 2.5, 3.5, 5.0, 7.0, 10.0, 14.0] {
                ui.selectable_value(&mut h, v, format!("{v} mm"));
            }
        });
        let toggle = |ui: &mut egui::Ui, on: &mut bool, t: egui::RichText, tip: String| {
            if ui.add(egui::Button::selectable(*on, t).min_size(vec2(22.0, 20.0))).on_hover_text(tip).clicked() {
                *on = !*on;
            }
        };
        toggle(ui, &mut st.bold, egui::RichText::new("B").strong(), format!("Bold {tip}"));
        toggle(ui, &mut st.italic, egui::RichText::new("I").italics(), format!("Italic {tip}"));
        toggle(ui, &mut st.underline, egui::RichText::new("U").underline(), format!("Underline {tip}"));
        ui.separator();
        use crate::model::{Align, VAlign};
        for (a, name) in [(Align::Left, "Align left"), (Align::Center, "Centre"), (Align::Right, "Align right")] {
            if align_button(ui, st.align == a, Some(a), None).on_hover_text(format!("{name} {tip}")).clicked() {
                st.align = a;
            }
        }
        for (v, name) in [(VAlign::Top, "Top of the box"), (VAlign::Middle, "Middle of the box"), (VAlign::Bottom, "Bottom of the box")] {
            if align_button(ui, st.valign == v, None, Some(v)).on_hover_text(format!("{name} {tip}")).clicked() {
                st.valign = v;
            }
        }
        ui.separator();
        // letter width: 0 keeps the project's text width
        let mut wp = if st.width_pct > 0 { st.width_pct } else { (self.project.settings.text_width * 100.0).round() as u16 };
        let wr = ui.add(egui::DragValue::new(&mut wp).range(30..=200).suffix(" %")).on_hover_text(format!("Letter width {tip} (narrow or widen)"));
        if wr.changed() {
            st.width_pct = wp;
        }
        ui.separator();
        let mut rgb = st.color.unwrap_or(crate::render::INK);
        if ui.color_edit_button_srgb(&mut rgb).on_hover_text(format!("Colour {tip}")).changed() {
            st.color = Some(rgb);
        }
        if st.color.is_some() && ui.small_button("Auto").on_hover_text("Back to the drawing ink").clicked() {
            st.color = None;
        }
        // format painter: one text's look onto others
        if !(sel.is_empty() && labels.is_empty()) {
            ui.separator();
            if ui.small_button("Copy format").on_hover_text("Take this text's font, height, emphasis, alignment and colour").clicked() {
                self.fmt_clip = Some((st0, h0));
            }
            if let Some((cs, ch)) = self.fmt_clip {
                if ui.small_button("Paste format").on_hover_text("Give the selected texts the copied format").clicked() {
                    st = cs;
                    h = ch;
                }
            }
        }
        if st == st0 && h == h0 {
            return;
        }
        if sel.is_empty() && labels.is_empty() {
            self.text_style = st;
            self.text_h = h;
            return;
        }
        // one undo step for a drag or a colour being picked, not one per frame
        self.checkpoint_edit("text_style");
        for (gid, slot) in labels {
            let Some(gi) = self.project.gates.get_mut(&gid) else { continue };
            let mut f = gi.text_fmt.get(&slot).copied().unwrap_or_default();
            let s = &mut f.style;
            if st.font != st0.font {
                s.font = st.font;
            }
            if st.bold != st0.bold {
                s.bold = st.bold;
            }
            if st.italic != st0.italic {
                s.italic = st.italic;
            }
            if st.underline != st0.underline {
                s.underline = st.underline;
            }
            if st.width_pct != st0.width_pct {
                s.width_pct = st.width_pct;
            }
            if st.color != st0.color {
                s.color = st.color;
            }
            if st.align != st0.align {
                f.align = Some(st.align);
            }
            if h != h0 {
                f.h = h;
            }
            gi.text_fmt.insert(slot, f);
        }
        for id in sel {
            if let Some(t) = self.project.texts.get_mut(&id) {
                // only what was changed here goes to every selected text
                if st.font != st0.font {
                    t.style.font = st.font;
                }
                if st.bold != st0.bold {
                    t.style.bold = st.bold;
                }
                if st.italic != st0.italic {
                    t.style.italic = st.italic;
                }
                if st.underline != st0.underline {
                    t.style.underline = st.underline;
                }
                if st.width_pct != st0.width_pct {
                    t.style.width_pct = st.width_pct;
                }
                if st.color != st0.color {
                    t.style.color = st.color;
                }
                if st.align != st0.align {
                    t.style.align = st.align;
                }
                if st.valign != st0.valign {
                    t.style.valign = st.valign;
                }
                if h != h0 {
                    t.h = h;
                }
            }
        }
        self.project.touch();
    }
}

/// A format-bar toggle drawn as lines: horizontal alignment (`h`) or vertical placement in a box (`v`).
pub(crate) fn align_button(ui: &mut egui::Ui, on: bool, h: Option<crate::model::Align>, v: Option<crate::model::VAlign>) -> egui::Response {
    use crate::model::{Align, VAlign};
    let resp = ui.add(egui::Button::selectable(on, "").min_size(vec2(22.0, 20.0)));
    let r = resp.rect.shrink2(vec2(5.0, 4.0));
    let c = ui.visuals().widgets.style(&resp).fg_stroke.color;
    let p = ui.painter();
    let stroke = egui::Stroke::new(1.3, c);
    if let Some(a) = h {
        for (i, w) in [1.0f32, 0.6, 1.0, 0.6].iter().enumerate() {
            let y = r.top() + 1.0 + i as f32 * (r.height() - 2.0) / 3.0;
            let len = r.width() * w;
            let x0 = match a {
                Align::Left => r.left(),
                Align::Center => r.center().x - len / 2.0,
                Align::Right => r.right() - len,
            };
            p.line_segment([egui::pos2(x0, y), egui::pos2(x0 + len, y)], stroke);
        }
    }
    if let Some(v) = v {
        // the box edges and two lines of text at its top, middle or bottom
        p.line_segment([r.left_top(), r.right_top()], egui::Stroke::new(1.0, c.gamma_multiply(0.6)));
        p.line_segment([r.left_bottom(), r.right_bottom()], egui::Stroke::new(1.0, c.gamma_multiply(0.6)));
        let y0 = match v {
            VAlign::Top => r.top() + 3.0,
            VAlign::Middle => r.center().y - 1.5,
            VAlign::Bottom => r.bottom() - 6.0,
        };
        for (i, w) in [0.8f32, 0.5].iter().enumerate() {
            let y = y0 + i as f32 * 3.0;
            p.line_segment([egui::pos2(r.left() + 2.0, y), egui::pos2(r.left() + 2.0 + (r.width() - 4.0) * w, y)], stroke);
        }
    }
    resp
}
