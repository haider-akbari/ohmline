//! Main menu bar laid out like the reference product's menus (same menus, order and
//! shortcuts). Commands Ohmline does not have yet are hidden (`planned`); View ▸ Show
//! Planned Commands lists them greyed out.

use crate::app::*;
use crate::engine;
use crate::geom::{mirror_x, mirror_y};
use crate::model::*;
use crate::reports;
use eframe::egui;

/// One menu entry; returns true when clicked (and closes the menu).
pub(crate) fn item(ui: &mut egui::Ui, label: &str, shortcut: &str, enabled: bool) -> bool {
    let mut b = egui::Button::new(label);
    let shortcut = if shortcut.is_empty() { String::new() } else { crate::keymap::menu_label(shortcut) };
    if !shortcut.is_empty() {
        b = b.shortcut_text(shortcut);
    }
    let r = ui.add_enabled(enabled, b);
    if r.clicked() {
        ui.close();
        true
    } else {
        false
    }
}

static SHOW_PLANNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether commands Ohmline does not have yet are listed (greyed) in the menus.
pub(crate) fn show_planned() -> bool {
    SHOW_PLANNED.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn set_show_planned(on: bool) {
    SHOW_PLANNED.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// A command of the reference product Ohmline does not have yet: hidden, unless View ▸
/// Show Planned Commands lists them greyed out.
pub(crate) fn planned(ui: &mut egui::Ui, label: &str, shortcut: &str) {
    if show_planned() {
        let mut b = egui::Button::new(label);
        if !shortcut.is_empty() {
            b = b.shortcut_text(shortcut);
        }
        ui.add_enabled(false, b).on_disabled_hover_text("Not available yet (planned)");
    }
}

/// A checkable menu entry (the reference shows a tick in front).
pub(crate) fn check(ui: &mut egui::Ui, label: &str, shortcut: &str, on: &mut bool) -> bool {
    let mut b = egui::Button::new(format!("{}  {label}", if *on { "✔" } else { "   " }));
    if !shortcut.is_empty() {
        b = b.shortcut_text(shortcut);
    }
    if ui.add(b).clicked() {
        *on = !*on;
        ui.close();
        true
    } else {
        false
    }
}

impl App {
    /// Shared Format / canvas alignment entries (G77).  The handler and both
    /// menus use the same modes and full-selection thresholds.
    pub(crate) fn align_menu(&mut self, ui: &mut egui::Ui) {
        let selection = self.selection_snapshot();
        let n_gates = selection.gates.len();
        for (index, mode) in AlignMode::ALL.into_iter().enumerate() {
            if index == 3 || index == 6 {
                ui.separator();
            }
            if item(ui, mode.label(), "", n_gates >= mode.min_selection()) {
                self.align_selected(mode);
            }
        }
    }

    pub(crate) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let has_sheet = self.cur_sheet != 0 && self.project.sheet(self.cur_sheet).is_some();
        let selection = self.selection_snapshot();
        let gates_only = has_sheet && selection.gates_only();
        let deletable = has_sheet && selection.deletable();
        let movable = has_sheet && selection.movable();
        let single = has_sheet && selection.len() == 1;
        let single_gate = has_sheet && selection.single_gate();
        let pal = self.palette();
        egui::MenuBar::new().ui(ui, |ui| {
            let (badge_rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
            ui.painter().rect_filled(badge_rect, 4.0, pal.accent);
            ui.painter().text(badge_rect.center(), egui::Align2::CENTER_CENTER, "Ω", egui::FontId::proportional(13.0), pal.accent_fg);
            ui.label(egui::RichText::new("Ohmline").strong().color(pal.text));
            ui.separator();
            ui.menu_button("File", |ui| {
                if item(ui, "New", &crate::keymap::label(crate::keymap::Cmd::New), true) {
                    self.file_cmd(crate::app::FileAct::New, &ui.ctx().clone());
                }
                if item(ui, "Open...", &crate::keymap::label(crate::keymap::Cmd::Open), true) {
                    self.file_cmd(crate::app::FileAct::Open, &ui.ctx().clone());
                }
                // closes the project; Ctrl+F4 (Close Sheet) is a different command
                if item(ui, "Close", "", true) {
                    self.file_cmd(crate::app::FileAct::Close, &ui.ctx().clone());
                }
                if item(ui, "Save", &crate::keymap::label(crate::keymap::Cmd::Save), true) {
                    self.save(false);
                }
                if item(ui, "Save As...", "F12", true) {
                    self.save(true);
                }
                if item(ui, "Save as Template...", "", true) {
                    self.save_tpl = Some(crate::app::SaveTpl { name: self.project.name.clone(), selected_only: self.sheet_sel.len() > 1, ..Default::default() });
                }
                #[cfg(target_arch = "wasm32")]
                ui.menu_button("Component Database", |ui| {
                    if item(ui, "Open Library File on this PC...", "", true) {
                        crate::web::lib_pick();
                    }
                    if item(ui, "Save Library", "", true) {
                        self.save_library();
                    }
                    if item(ui, "Save Library As...", "", true) {
                        self.save_library_as();
                    }
                    if item(ui, "Unlink (use built-in library)", "", true) {
                        self.unlink_library();
                    }
                });
                ui.separator();
                ui.menu_button("Import", |ui| {
                    planned(ui, "Drawing...", "");
                    let has_sheet = self.project.sheet(self.cur_sheet).is_some();
                    if item(ui, "DXF Drawing (onto the sheet)...", "", has_sheet) {
                        self.insert_dxf_from_file();
                    }
                    if item(ui, "Image (PNG / JPEG, onto the sheet)...", "", has_sheet) {
                        self.insert_image_from_file();
                    }
                    if item(ui, "E3 Project (.e3s) as a new project...", "", true) {
                        self.file_cmd(crate::app::FileAct::ImportE3, &ui.ctx().clone());
                    }
                });
                ui.menu_button("Export", |ui| {
                    planned(ui, "Drawing Export... (writer not implemented)", "");

                    planned(ui, "E3 Project (.e3s) Export... (writer not implemented)", "");
                    if item(ui, "PDF...", "", true) {
                        self.export_pdf();
                    }
                    if item(ui, "DXF (AutoCAD R12)...", "", !self.project.sheets.is_empty()) {
                        self.export_drawing(crate::app::DrawFormat::Dxf, None);
                    }
                    if item(ui, "Lists as CSV...", "", true) {
                        self.export_csv();
                    }
                    if item(ui, "Wire List for Panel Builder (CSV)...", "", true) {
                        self.export_panel_wiring();
                    }
                    if item(ui, "As Image (SVG)...", "", !self.project.sheets.is_empty()) {
                        self.export_drawing(crate::app::DrawFormat::Svg, None);
                    }
                });
                ui.separator();
                if item(ui, "Print...", &crate::keymap::label(crate::keymap::Cmd::Print), true) {
                    self.print_dialog();
                }
                planned(ui, "Print Setup...", "");
                ui.separator();
                planned(ui, "<Recent Files>", "");
                #[cfg(not(target_arch = "wasm32"))]
                ui.separator();
                #[cfg(not(target_arch = "wasm32"))]
                if item(ui, "Exit", "Alt+F4", true) {
                    self.file_cmd(crate::app::FileAct::Exit, &ui.ctx().clone());
                }
            });
            ui.menu_button("Edit", |ui| {
                if item(ui, "Undo", &crate::keymap::label(crate::keymap::Cmd::Undo), !self.undo.is_empty()) {
                    self.do_undo();
                }
                if item(ui, "Redo", &crate::keymap::label(crate::keymap::Cmd::Redo), !self.redo.is_empty()) {
                    self.do_redo();
                }
                ui.separator();
                if item(ui, "Cut", &crate::keymap::label(crate::keymap::Cmd::Cut), gates_only) {
                    self.cut_selection();
                }
                if item(ui, "Copy", &crate::keymap::label(crate::keymap::Cmd::Copy), gates_only) {
                    self.copy_selection();
                }
                if item(ui, "Paste", &crate::keymap::label(crate::keymap::Cmd::Paste), !self.clipboard.is_empty()) {
                    self.start_paste();
                }
                if item(ui, "Paste Extended...", &crate::keymap::label(crate::keymap::Cmd::PasteExtended), !self.clipboard.is_empty()) {
                    self.open_paste_extended();
                }
                if item(ui, "Duplicate", &crate::keymap::label(crate::keymap::Cmd::Duplicate), gates_only) && self.copy_selection() {
                    self.start_paste();
                }
                ui.separator();
                if item(ui, "Move (Rotate)", &crate::keymap::label(crate::keymap::Cmd::FollowMove), movable) {
                    self.start_follow_move();
                }
                if item(ui, "Modify", "", single) {
                    self.modify_selected();
                }
                if item(ui, "Delete", "Delete", deletable) {
                    self.delete_selected();
                }
                if item(ui, "Unconnect Keep Signals", "", gates_only) {
                    self.unconnect_selected();
                }
                if item(ui, "Unconnect Delete Signals", "", gates_only) {
                    self.unconnect_delete_selected();
                }
                planned(ui, "Unconnect Conductors/Hoses/Tubes", "");
                if show_planned() {
                    ui.menu_button("Node", |ui| {
                        planned(ui, "Node", "");
                        planned(ui, "Adjust Segment Length", "");
                        planned(ui, "Rotate Branch", "");
                    });
                }
                ui.separator();
                if item(ui, "Rotate", "R", gates_only) {
                    self.rotate_selected();
                }
                if item(ui, "Mirror on X-axis", "X", gates_only) {
                    self.orient(mirror_x);
                }
                if item(ui, "Mirror on Y-axis", "Y", gates_only) {
                    self.orient(mirror_y);
                }
                if item(ui, "Rotation/Mirroring...", &crate::keymap::label(crate::keymap::Cmd::RotationDialog), single_gate) {
                    self.show_rotdlg = true;
                }
                if item(ui, "Change Signals on Selected Pins...", &crate::keymap::label(crate::keymap::Cmd::ChangeSignals), !self.selected_gates().is_empty()) {
                    self.open_change_signals();
                }
                planned(ui, "Assign Options...", "");
                ui.separator();
                planned(ui, "Contour...", "");
                ui.separator();
                if item(ui, "Select all", &crate::keymap::label(crate::keymap::Cmd::SelectAll), has_sheet) {
                    self.select_all();
                }
                if item(ui, "Select next object", "N", has_sheet) {
                    self.select_next();
                }
                ui.separator();
                planned(ui, "Group Objects", "");
                planned(ui, "Ungroup Objects", "");
                planned(ui, "Select Group", "");
                ui.separator();
                if item(ui, "Search...", "F3", true) {
                    self.show_search = true;
                }
                if item(ui, "Replace...", &crate::keymap::label(crate::keymap::Cmd::Replace), true) {
                    self.show_replace = true;
                }
                if item(ui, "Reset Highlight", "Shift+F3", !self.hi_nets.is_empty() || !self.hi_gates.is_empty()) {
                    self.clear_highlight();
                }
            });
            ui.menu_button("View", |ui| {
                if item(ui, "Zoom", "Z", has_sheet) {
                    self.tool = Tool::Zoom { start: None };
                }
                if item(ui, "Fit To Window", "O", has_sheet) {
                    self.need_fit = true;
                }
                if item(ui, "Adjust Zoom", "J", has_sheet) {
                    self.adjust_zoom();
                }
                if item(ui, "Full Screen", "F11", true) {
                    self.toggle_fullscreen(ui.ctx());
                }
                ui.separator();
                planned(ui, "Levels...", "L");
                check(ui, "Grid", "", &mut self.show_grid);
                planned(ui, "Rulers", "");
                check(ui, "Crosshairs", "", &mut self.crosshair);
                check(ui, "Connection Types", "", &mut self.connection_types);
                check(ui, "Open Connection Ends", "", &mut self.mark_open_ends);
                let mut hr = crate::app::high_res_images();
                let hr0 = hr;
                check(ui, "High-Resolution Images", "", &mut hr);
                if hr != hr0 {
                    crate::app::set_high_res_images(hr);
                    crate::prefs::store("high_res_images", &hr);
                }
                if show_planned() {
                    ui.menu_button("Logic Lines", |ui| {
                        planned(ui, "Highlight Conductor Logic Lines of Signal", "F6");
                    });
                }
                ui.separator();
                ui.menu_button("Project Windows", |ui| {
                    if item(ui, "Sheet", "", true) {
                        self.left_tab = LeftTab::Sheet;
                    }
                    if item(ui, "Devices", "", true) {
                        self.left_tab = LeftTab::Devices;
                    }
                });
                ui.menu_button("Database Windows", |ui| {
                    if item(ui, "Component", "", true) {
                        self.right_tab = RightTab::Component;
                    }
                    if item(ui, "Symbol", "", true) {
                        self.right_tab = RightTab::Symbol;
                    }
                    if item(ui, "Misc", "", true) {
                        self.right_tab = RightTab::Misc;
                    }
                });
                ui.menu_button("Output Windows", |ui| {
                    if item(ui, "Messages", "", true) {
                        self.bottom_tab = BottomTab::Messages;
                    }
                    if item(ui, "Results", "", true) {
                        self.bottom_tab = BottomTab::Results;
                    }
                });
                if item(ui, "Options...", "", true) {
                    self.options_dialog = Some(Default::default());
                }
                if show_planned() {
                    ui.menu_button("Sheet Overview Windows", |ui| {
                        planned(ui, "Sheet Overview", "");
                    });
                }
                if item(ui, "Signal Tree", "", true) {
                    self.left_tab = LeftTab::Signals;
                }
                ui.separator();
                if item(ui, "Properties", "", single) {
                    self.open_props_for_sel();
                }
                planned(ui, "DB Object Relations", "");
                ui.separator();
                check(ui, "Preview Window", "", &mut self.show_preview);
                planned(ui, "3D Preview Window", "");
                if item(ui, "Device Table", "", true) {
                    self.open_device_table(None);
                }
                if item(ui, "Sheet Table", "", true) {
                    self.open_report(ReportKind::Contents);
                }
                if item(ui, "Pin Table", "", true) {
                    self.open_report(ReportKind::Pins);
                }
                if item(ui, "Connection Table", "", true) {
                    self.open_report(ReportKind::Connections);
                }
                if item(ui, "Cabling Table", "", true) {
                    self.open_report(ReportKind::Cables);
                }
                if item(ui, "Terminal Table", "", true) {
                    self.open_report(ReportKind::Terminals);
                }
                if item(ui, "Bill of Material", "", true) {
                    self.open_report(ReportKind::Bom);
                }
                check(ui, "Status Bar", "", &mut self.show_status);
                let mut l = self.layout;
                check(ui, "Project Tree", "", &mut l.tree);
                check(ui, "Component Database", "", &mut l.database);
                check(ui, "Messages and Tables", "", &mut l.output);
                if l != self.layout {
                    self.focus_saved = None;
                    self.set_layout(l);
                }
                let mut sp = show_planned();
                if check(ui, "Show Planned Commands", "", &mut sp) {
                    set_show_planned(sp);
                    crate::prefs::store("show_planned", &sp);
                }
                let mut focus = self.focus_saved.is_some();
                if check(ui, "Focus on the Drawing", &crate::keymap::label(crate::keymap::Cmd::FocusDrawing), &mut focus) {
                    self.toggle_focus_drawing();
                }
                ui.separator();
                planned(ui, "Workspace Configurations...", "");
                planned(ui, "Clipboard Window", "");
                ui.separator();
                ui.menu_button("Theme (2-Tone)", |ui| {
                    let ctx = ui.ctx().clone();
                    for t in crate::theme::UiTheme::ALL {
                        let on = self.ui_theme == t;
                        if ui.selectable_label(on, t.label()).clicked() {
                            self.set_theme(&ctx, t);
                            ui.close();
                        }
                    }
                });
                ui.menu_button("Sheet Paper", |ui| {
                    for pm in crate::theme::PaperMode::ALL {
                        let on = self.paper_mode == pm;
                        if ui.selectable_label(on, pm.label()).clicked() {
                            self.set_paper(pm);
                            ui.close();
                        }
                    }
                });
                ui.separator();
                if item(ui, "Refresh", "F5", true) {
                    self.project.touch();
                }
            });
            ui.menu_button("Insert", |ui| {
                if item(ui, "Sheet...", "", true) {
                    self.open_new_sheet_dialog(None);
                }
                planned(ui, "Shared Sheet", "");
                if item(ui, "Field", "", has_sheet) {
                    self.tool = Tool::Field { start: None };
                }
                if item(ui, "Terminal Plan...", "", true) {
                    self.open_terminal_plan_dialog();
                }
                ui.separator();
                if item(ui, "Last Symbol", "D", has_sheet && self.last_comp.is_some()) {
                    if let Some((n, v)) = self.last_comp.clone() {
                        self.start_place_comp(&n, v);
                    }
                }
                planned(ui, "Block...", "");
                if item(ui, "Macro...", "", true) {
                    self.macro_dialog = Some(Default::default());
                }
                planned(ui, "Dynamic Symbol", "");
                ui.add_enabled_ui(has_sheet, |ui| {
                    ui.menu_button("Graphic", |ui| {
                        if item(ui, "Image (PNG)...", "", true) {
                            self.insert_image_from_file();
                        }
                        if item(ui, "DXF Drawing...", "", true) {
                            self.insert_dxf_from_file();
                        }
                        ui.separator();
                        for k in ShapeKind::ALL {
                            if item(ui, k.name(), "", true) {
                                self.clear_selection();
                                self.tool = Tool::Shape { kind: k, pts: vec![] };
                            }
                        }
                    });
                });
                planned(ui, "Dimension", "M");
                planned(ui, "Running Dimension", "");
                if item(ui, "Text...", "T", has_sheet) {
                    self.tool = Tool::Text;
                }
                planned(ui, "Contour...", "");
                if item(ui, "Attribute Text...", "", has_sheet) {
                    self.open_attr_text();
                }
                planned(ui, "Variant Text...", "");
                ui.separator();
                if item(ui, "Connection", &crate::keymap::label(crate::keymap::Cmd::Connect), has_sheet) {
                    self.tool = Tool::Wire(vec![]);
                }
                planned(ui, "Curve Connection", "");
                if item(ui, "Multi-Connection (Batch)", &crate::keymap::label(crate::keymap::Cmd::BatchConnect), has_sheet) {
                    self.tool = Tool::BatchWire { start: None, pins: vec![], pts: vec![] };
                }
                planned(ui, "Reconnect Connection", "");
                planned(ui, "Connect Open End", "");
                let route_both = has_sheet && self.project.has_autoconnect_candidates(self.cur_sheet, true, true);
                let route_vertical = has_sheet && self.project.has_autoconnect_candidates(self.cur_sheet, true, false);
                let route_horizontal = has_sheet && self.project.has_autoconnect_candidates(self.cur_sheet, false, true);
                ui.add_enabled_ui(route_both || route_vertical || route_horizontal, |ui| {
                    ui.menu_button("Autoconnect", |ui| {
                        if item(ui, "Inside Area", "", route_both) {
                            self.tool = Tool::Autoconnect { vertical: true, horizontal: true, start: None };
                        }
                        if item(ui, "Inside Area Vertical", "", route_vertical) {
                            self.tool = Tool::Autoconnect { vertical: true, horizontal: false, start: None };
                        }
                        if item(ui, "Inside Area Horizontal", "", route_horizontal) {
                            self.tool = Tool::Autoconnect { vertical: false, horizontal: true, start: None };
                        }
                    });
                });
                planned(ui, "Default Wire", "");
                planned(ui, "Default Hose/Tube", "");
                planned(ui, "Update connector pin terminal", "");
                planned(ui, "Cable...", "");
                planned(ui, "Template Symbol", "/");
                ui.separator();
                if item(ui, "Signal Reference (outgoing)", "", has_sheet) {
                    self.start_place_comp("SIG-OUT", 1);
                }
                if item(ui, "Signal Reference (incoming)", "", has_sheet) {
                    self.start_place_comp("SIG-IN", 1);
                }
                ui.separator();
                planned(ui, "Mount...", "");
                planned(ui, "Cable Duct...", "");
                ui.separator();
                planned(ui, "Object...", "");
                planned(ui, "File...", "");
            });
            ui.menu_button("Format", |ui| {
                let n_gates = selection.gates.len();
                ui.add_enabled_ui(gates_only && n_gates >= 2, |ui| {
                    ui.menu_button("Align", |ui| self.align_menu(ui));
                });
                ui.separator();
                if item(ui, "Connection Properties...", "", matches!(selection.single(), Some(Sel::Wire(_)))) {
                    self.open_props_for_sel();
                }
                planned(ui, "Assembly Properties...", "");
                if item(ui, "Device Properties...", "", single_gate) {
                    self.open_props_for_sel();
                }
                planned(ui, "Symbol Properties...", "");
                if item(ui, "Text Properties...", "", matches!(selection.single(), Some(Sel::Text(_)))) {
                    self.open_props_for_sel();
                }
                if item(ui, "Graphic Properties...", "", matches!(selection.single(), Some(Sel::Image(_) | Sel::Shape(_)))) {
                    self.open_props_for_sel();
                }
                if item(ui, "Sheet Properties...", "", has_sheet) {
                    self.checkpoint();
                    self.props = Some(Props::Sheet(self.cur_sheet));
                }
                if item(ui, "Properties of Selected Sheets...", "", has_sheet || !self.sheet_sel.is_empty()) {
                    self.open_multi_sheet_props();
                }
                if item(ui, "Field Properties...", "", matches!(selection.single(), Some(Sel::Field(_)))) {
                    self.open_props_for_sel();
                }
                planned(ui, "Signal Class Properties...", "");
                planned(ui, "Supply Properties...", "");
                planned(ui, "Dimension Properties...", "");
                planned(ui, "Group Properties...", "");
                ui.separator();
                if item(ui, "Plot Frame (Sheet Format)...", "", true) {
                    self.show_frame_editor = true;
                }
                ui.menu_button("Project Plot Frame", |ui| {
                    let cur = self.project.frame.name.clone();
                    for name in self.available_frame_names() {
                        let on = name.eq_ignore_ascii_case(&cur);
                        if ui.add(egui::Button::selectable(on, &name)).clicked() {
                            if let Some(f) = self.resolve_frame_by_name(&name) {
                                self.apply_project_frame(f);
                            }
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.label(egui::RichText::new("One sheet only: Sheet Properties ▸ Plot frame").weak());
                });
                ui.separator();
                if item(ui, "Device Table...", "", true) {
                    self.open_device_table(None);
                }
            });
            ui.menu_button("Tools", |ui| {
                // order as in the running original: database editor, customize, verify,
                // calculation, reports, settings
                if item(ui, "Start Database Editor", "", true) {
                    self.open_editor();
                }
                planned(ui, "Customize...", "");
                ui.separator();
                if item(ui, "Verify", "", true) {
                    self.run_check();
                }
                planned(ui, "Calculation", "");
                let n_stale = self.stale_reports.len();
                if item(ui, &if n_stale > 0 { format!("Regenerate Reports ({n_stale} out of date)") } else { "Regenerate Reports".to_string() }, "", n_stale > 0) {
                    self.regenerate_reports(false);
                }
                if item(ui, "Regenerate All Reports", "", self.project.sheets.iter().any(|s| s.report.is_some())) {
                    self.regenerate_reports(true);
                }
                ui.menu_button("Reports", |ui| {
                    ui.menu_button("Open", |ui| {
                        for kind in ReportKind::ALL {
                            if item(ui, kind.title(), "", true) {
                                self.open_report(kind);
                            }
                        }
                    });
                    // Sheet: the lists as sheets of the project (inserted again = brought up to date)
                    ui.menu_button("Sheet", |ui| {
                        for kind in ReportKind::ALL {
                            if item(ui, kind.title(), "", true) {
                                // the terminal plan asks for its strips and layout first
                                if kind == ReportKind::Terminals {
                                    self.open_terminal_plan_dialog();
                                } else {
                                    self.insert_report_sheets(kind);
                                }
                            }
                        }
                        planned(ui, "Hoses/Tubes", "");
                        ui.separator();
                        if item(ui, "Update All Report Sheets", "", true) {
                            self.update_all_report_sheets();
                        }
                    });
                    ui.menu_button("Excel", |ui| {
                        if item(ui, "All Lists as CSV (Excel)...", "", true) {
                            self.export_csv();
                        }
                    });
                    if show_planned() {
                        ui.menu_button("Word", |ui| {
                            planned(ui, "Export Report to Word...", "");
                        });
                        ui.menu_button("Access", |ui| {
                            planned(ui, "Export Report to Access...", "");
                        });
                    }
                    ui.menu_button("ASCII", |ui| {
                        for kind in ReportKind::ALL {
                            if item(ui, kind.title(), "", true) {
                                self.export_ascii_report(kind);
                            }
                        }
                    });
                });
                ui.separator();
                if item(ui, "Update Project from Library", "", true) {
                    self.update_from_library();
                }
                if item(ui, "Save Components to Library...", "", true) {
                    self.open_lib_export();
                }
                if item(ui, "Translations...", "", true) {
                    self.show_translations = true;
                }
                if item(ui, "Attribute Definitions...", "", true) {
                    self.show_attr_defs = true;
                }
                ui.separator();
                planned(ui, "Reload Settings...", "");
                if item(ui, "Settings...", "S", true) {
                    self.checkpoint();
                    self.props = Some(Props::Project);
                }
                if item(ui, "Electric Settings...", "", true) {
                    self.checkpoint();
                    self.props = Some(Props::Project);
                }
                planned(ui, "Fluid Settings...", "");
            });
            ui.menu_button("Add-ons", |ui| {
                // grouped like the reference installation's add-ons
                ui.menu_button("Project Documents", |ui| {
                    if item(ui, "Create Cover Sheet", "", true) {
                        self.ensure_cover_sheet();
                    }
                    if item(ui, "Create BOM", "", true) {
                        self.insert_report_sheets(ReportKind::Bom);
                    }
                });
                if show_planned() {
                    ui.menu_button("Labeling systems", |ui| {
                        planned(ui, "Labeling Settings...", "");
                    });
                }
                ui.menu_button("PLC Interface", |ui| {
                    if item(ui, "I/O Table...", "", true) {
                        self.plc_dialog = Some(Default::default());
                    }
                });
                ui.menu_button("Cabling", |ui| {
                    if item(ui, "Cables...", "", true) {
                        self.cables_dialog = Some(Default::default());
                    }
                    if item(ui, "Connector View...", "", true) {
                        self.cables_dialog = Some(crate::cables_ui::CablesDialog { tab: 1, ..Default::default() });
                    }
                    if item(ui, "Create Cable List", "", true) {
                        self.insert_report_sheets(ReportKind::Cables);
                    }
                });
                ui.menu_button("Panel", |ui| {
                    if item(ui, "Panel Layout...", "", true) {
                        self.panel_dialog = Some(Default::default());
                    }
                    if item(ui, "Create Panel Wire List", "", true) {
                        self.insert_report_sheets(ReportKind::WireList);
                    }
                    if item(ui, "Wire List for Panel Builder (CSV)...", "", true) {
                        self.export_panel_wiring();
                    }
                });
                ui.menu_button("EXCEL Documents", |ui| {
                    if item(ui, "Export All Lists as CSV...", "", true) {
                        self.export_csv();
                    }
                });
                ui.menu_button("Rename device designation", |ui| {
                    if item(ui, "Renumber Devices", "", true) {
                        self.renumber_devices();
                    }
                });
                ui.menu_button("Wire numbering", |ui| {
                    if item(ui, "Wire Numbering", "", true) {
                        self.run_numbering();
                    }
                    if item(ui, "Clear Wire Numbers", "", true) {
                        self.checkpoint();
                        engine::clear_wire_numbers(&mut self.project);
                        self.log("I - Wire numbers cleared");
                    }
                });
                ui.separator();
                ui.menu_button("Revision Management", |ui| {
                    if item(ui, "Project Release...", "", true) {
                        self.open_release(crate::revision::ReleaseKind::Project);
                    }
                    // greyed out before the first project release and while nothing has changed
                    let why_not = if self.project.revisions.is_empty() {
                        Some("Make a project release first")
                    } else if self.pending_changes(ui.ctx()).is_empty() {
                        Some("Nothing has changed since the last release")
                    } else {
                        None
                    };
                    if ui.add_enabled(why_not.is_none(), egui::Button::new("Modification Release...")).on_disabled_hover_text(why_not.unwrap_or_default()).clicked() {
                        ui.close();
                        self.open_release(crate::revision::ReleaseKind::Modification);
                    }
                    if item(ui, "Free Comparison", "", !self.project.revisions.is_empty()) {
                        self.free_comparison();
                    }
                    let has_mods = !self.project.change_marks.is_empty() || self.project.pending_modifications() > 0;
                    if item(ui, "Delete Modification Information", "", has_mods) {
                        self.delete_change_marks();
                    }
                    if item(ui, "Clear All Releases...", "", !self.project.revisions.is_empty() || !self.project.change_marks.is_empty()) {
                        self.rev_clear_confirm = true;
                    }
                    ui.separator();
                    // which kinds of change the Modification list, marks and comparisons show
                    ui.menu_button("List Changes", |ui| {
                        self.change_category_ui(ui);
                    });
                    self.rev_clouds_ui(ui);
                    if item(ui, "Status...", "", true) {
                        self.show_rev_status = true;
                    }
                });
            });
            ui.menu_button("Window", |ui| {
                if item(ui, "Close", &crate::keymap::label(crate::keymap::Cmd::CloseSheet), has_sheet) {
                    self.close_sheet(self.cur_sheet);
                }
                if item(ui, "Close All", "", !self.open_sheets.is_empty()) {
                    self.close_all_sheets();
                }
                if !self.open_sheets.is_empty() {
                    ui.separator();
                    let open_list: Vec<(Id, String, String)> = self
                        .open_sheets
                        .iter()
                        .filter_map(|id| self.project.sheet(*id).map(|s| (*id, s.name.clone(), s.title.clone())))
                        .collect();
                    let mut pick = None;
                    for (idx, (id, name, title)) in open_list.into_iter().enumerate() {
                        let mark = if id == self.cur_sheet { "✔ " } else { "   " };
                        if item(ui, &format!("{mark}{} Sheet {name} – {title}", idx + 1), "", true) {
                            pick = Some(id);
                        }
                    }
                    if let Some(id) = pick {
                        self.goto_sheet(id);
                    }
                }
                ui.separator();
                ui.radio_value(&mut self.left_tab, LeftTab::Sheet, "Sheets");
                ui.radio_value(&mut self.left_tab, LeftTab::Devices, "Devices");
                ui.radio_value(&mut self.left_tab, LeftTab::PanelPlaced, "Panel - Placed");
                ui.radio_value(&mut self.left_tab, LeftTab::PanelNotPlaced, "Panel - Not Placed");
                ui.radio_value(&mut self.left_tab, LeftTab::Signals, "Signal tree");
                ui.separator();
                ui.radio_value(&mut self.bottom_tab, BottomTab::Messages, "Messages");
                ui.radio_value(&mut self.bottom_tab, BottomTab::Results, "Results");
            });
            ui.menu_button("Help", |ui| {
                if item(ui, "Contents / Keyboard Shortcuts...", &crate::keymap::label(crate::keymap::Cmd::Shortcuts), true) {
                    self.show_keys = true;
                }
                ui.separator();
                ui.label("Ohmline – data-driven electrical schematics.");
            });

            // Right-aligned quick workstation controls
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("Export PDF").strong().color(pal.accent_fg))
                            .fill(pal.accent)
                            .stroke(egui::Stroke::NONE),
                    )
                    .on_hover_text("File ▸ Export ▸ PDF…")
                    .clicked()
                {
                    self.export_pdf();
                }
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("⌘ Commands  Ctrl+K").small().color(pal.muted))
                            .fill(pal.well)
                            .stroke(egui::Stroke::new(1.0, pal.border)),
                    )
                    .on_hover_text("Open Command Palette (Ctrl+K)")
                    .clicked()
                {
                    self.show_cmd_palette = true;
                    self.cmd_palette_query.clear();
                }
                // Verify status pill
                let e_cnt = self.derived.checks.iter().filter(|c| engine::verify_allows(self.project.settings.verify_level, c.severity)).filter(|c| c.severity == engine::Severity::Error).count();
                let w_cnt = self.derived.checks.iter().filter(|c| engine::verify_allows(self.project.settings.verify_level, c.severity)).filter(|c| c.severity == engine::Severity::Warning).count();
                let (v_lbl, v_col, v_bg) = if e_cnt > 0 {
                    (format!("Verify {e_cnt}E"), pal.err, pal.err_soft)
                } else if w_cnt > 0 {
                    (format!("Verify {w_cnt}W"), pal.warn, pal.warn_soft)
                } else {
                    ("Verify ✓".to_string(), pal.ok, pal.ok_soft)
                };
                if ui
                    .add(egui::Button::new(egui::RichText::new(v_lbl).small().strong().color(v_col)).fill(v_bg).stroke(egui::Stroke::new(1.0, v_col)))
                    .on_hover_text("Tools ▸ Verify project")
                    .clicked()
                {
                    self.run_check();
                }
                // Paper quick cycle pill
                let next_paper = match self.paper_mode {
                    crate::theme::PaperMode::White => crate::theme::PaperMode::Warm,
                    crate::theme::PaperMode::Warm => crate::theme::PaperMode::Dark,
                    crate::theme::PaperMode::Dark => crate::theme::PaperMode::White,
                };
                if ui
                    .add(egui::Button::new(egui::RichText::new(format!("Paper: {}", self.paper_mode.label())).small()).fill(pal.elev))
                    .on_hover_text("Cycle schematic paper (White / Warm / Dark) — PDF export is always print-white")
                    .clicked()
                {
                    self.set_paper(next_paper);
                }
                // Compact 2-tone Theme picker
                let ctx = ui.ctx().clone();
                let cur_theme = self.ui_theme;
                egui::ComboBox::from_id_salt("ui_theme_pick")
                    .width(118.0)
                    .selected_text(cur_theme.label())
                    .show_ui(ui, |ui| {
                        for t in crate::theme::UiTheme::ALL {
                            if ui.selectable_label(cur_theme == t, t.label()).clicked() {
                                self.set_theme(&ctx, t);
                            }
                        }
                    });
                // Undo / Redo quick buttons
                if ui.add_enabled(!self.redo.is_empty(), egui::Button::new("↷").small()).on_hover_text("Redo (Ctrl+Y)").clicked() {
                    self.do_redo();
                }
                if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("↶").small()).on_hover_text("Undo (Ctrl+Z)").clicked() {
                    self.do_undo();
                }
            });
        });
    }

    pub(crate) fn open_report(&mut self, tab: ReportKind) {
        self.report_tab = tab;
        self.report_scope = None;
        self.show_reports = true;
    }

    /// Open a report for exactly the tree node that invoked it (G81).
    pub(crate) fn open_report_scoped(&mut self, tab: ReportKind, scope: ProjectScope) {
        if !matches!(tab, ReportKind::Terminals | ReportKind::Devices) {
            self.log("W - This report does not support an invoked-object scope");
            return;
        }
        let empty = match tab {
            ReportKind::Terminals => reports::terminals_scoped(&self.project, &self.derived, &scope).rows.is_empty(),
            ReportKind::Devices => reports::devices_scoped(&self.project, &scope).rows.is_empty(),
            _ => false,
        };
        if empty {
            self.log("W - Invoked report scope has no matching objects; the report will stay empty");
        }
        self.report_tab = tab;
        self.report_scope = Some(scope);
        self.show_reports = true;
    }

    pub(crate) fn open_device_table(&mut self, scope: Option<ProjectScope>) {
        let empty = scope.as_ref().map(|scope| reports::devices_scoped(&self.project, scope).rows.is_empty()).unwrap_or(false);
        if empty {
            self.log("W - Invoked Device Table scope has no matching devices; the table will stay empty");
        }
        self.devtable_scope = scope;
        self.devtable_sel.clear();
        self.show_device_table = true;
    }

    /// Tables shown by the currently open report dialog. A scoped invocation exposes only
    /// its own report kind, so another tab cannot silently show unscoped project data.
    pub(crate) fn open_report_tables(&self) -> std::collections::BTreeMap<ReportKind, reports::Table> {
        let Some(scope) = &self.report_scope else { return self.all_reports() };
        let table = match self.report_tab {
            ReportKind::Terminals => reports::terminals_scoped(&self.project, &self.derived, scope),
            ReportKind::Devices => reports::devices_scoped(&self.project, scope),
            _ => {
                // Keep the dialog usable if its tab was changed programmatically or stale
                // state arrives, but never turn a scoped invocation into a project report.
                let mut table = reports::table(&self.project, &self.derived, self.report_tab);
                table.rows.clear();
                table
            }
        };
        [(self.report_tab, table)].into_iter().collect()
    }

    /// Add-ons → Create Cover Sheet: make sure the project starts with a cover sheet (its
    /// table of contents is generated from the sheet list).
    pub(crate) fn ensure_cover_sheet(&mut self) {
        if self.project.sheets.iter().any(|s| s.doc_type == DocType::Cover) {
            self.log("I - The project already has a cover sheet; its table of contents is always up to date");
            return;
        }
        self.checkpoint();
        let id = self.project.add_sheet("0", "Cover sheet", DocType::Cover);
        let s = self.project.sheets.pop().unwrap();
        self.project.sheets.insert(0, s);
        self.project.touch();
        self.goto_sheet(id);
        self.log("I - Cover sheet with table of contents created");
    }

    /// Right-click menu on the sheet, in the reference's order. Entries that need a selection
    /// are greyed out without one; commands Ohmline lacks are greyed out too.
    /// Right-click menu on the sheet, in the order the running original shows it for a selected
    /// symbol (observed on sheet 9 of the reference project). Commands Ohmline doesn't have yet
    /// stay greyed, as the original greys unavailable ones.
    pub(crate) fn e3_context_menu(&mut self, resp: &egui::Response) {
        if resp.long_touched() {
            return;
        }
        resp.context_menu(|ui| {
            let selection = self.selection_snapshot();
            let gates_only = selection.gates_only();
            let deletable = selection.deletable();
            let movable = selection.movable();
            let single_gate = selection.single_gate();
            let signal_sel = selection.signal_objects_only();
            // a signal reference: no component commands, but Connect to
            let sig_dev = match selection.single() {
                Some(Sel::Gate(g)) => self.project.gates.get(&g).map(|x| x.device).filter(|d| self.project.devices.get(d).and_then(|x| self.project.device_comp(x)).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false)),
                _ => None,
            };
            if let Some(sd) = sig_dev {
                let cands = crate::engine::sig_connect_candidates(&self.project, sd, true);
                ui.add_enabled_ui(!cands.is_empty(), |ui| {
                    ui.menu_button("Connect to", |ui| {
                        for (o, label) in &cands {
                            if item(ui, label, "", true) {
                                self.checkpoint();
                                crate::engine::connect_sig_refs(&mut self.project, sd, *o);
                                let n = self.project.devices[&sd].name.clone();
                                self.log(format!("I - Signal references connected: {n}"));
                            }
                        }
                    });
                });
                if item(ui, "Signal Reference Properties...", "", true) {
                    self.open_props_for_sel();
                }
                ui.separator();
            }
            let comp_gate = single_gate && sig_dev.is_none();
            if item(ui, "Cut", &crate::keymap::label(crate::keymap::Cmd::Cut), gates_only) {
                self.cut_selection();
            }
            if item(ui, "Copy", &crate::keymap::label(crate::keymap::Cmd::Copy), gates_only) {
                self.copy_selection();
            }
            if item(ui, "Paste", &crate::keymap::label(crate::keymap::Cmd::Paste), !self.clipboard.is_empty()) {
                self.start_paste();
            }
            if item(ui, "Paste Extended...", &crate::keymap::label(crate::keymap::Cmd::PasteExtended), !self.clipboard.is_empty()) {
                self.open_paste_extended();
            }
            if item(ui, "Duplicate", &crate::keymap::label(crate::keymap::Cmd::Duplicate), gates_only) && self.copy_selection() {
                self.start_paste();
            }
            ui.separator();
            if item(ui, "Zoom", "Z", true) {
                self.tool = Tool::Zoom { start: None };
            }
            if item(ui, "Fit To Window", "O", true) {
                self.need_fit = true;
            }
            if item(ui, "Adjust Zoom", "J", true) {
                self.adjust_zoom();
            }
            planned(ui, "Open Referenced Sheets Read-Only", "");
            ui.separator();
            if item(ui, "Move (Rotate)", &crate::keymap::label(crate::keymap::Cmd::FollowMove), movable) {
                self.start_follow_move();
            }
            let n_gates = selection.gates.len();
            ui.add_enabled_ui(n_gates >= 2, |ui| {
                ui.menu_button("Align objects", |ui| self.align_menu(ui));
            });
            // rotate and mirror stay on the right-click menu (touch has no R / X / Y keys)
            if item(ui, "Rotate", "R", gates_only) {
                self.rotate_selected();
            }
            if item(ui, "Mirror on X-axis", "X", gates_only) {
                self.orient(mirror_x);
            }
            if item(ui, "Mirror on Y-axis", "Y", gates_only) {
                self.orient(mirror_y);
            }
            if item(ui, "Rotation/Mirroring...", &crate::keymap::label(crate::keymap::Cmd::RotationDialog), single_gate) {
                self.show_rotdlg = true;
            }
            // U21: shapes and images in front of or behind the drawing
            let layered = selection.layered_only();
            ui.add_enabled_ui(layered, |ui| {
                ui.menu_button("Display Order", |ui| {
                    for (label, how) in [
                        ("Bring to Front", Arrange::ToFront),
                        ("Bring Forward", Arrange::Forward),
                        ("Send Backward", Arrange::Backward),
                        ("Send to Back", Arrange::ToBack),
                    ] {
                        if item(ui, label, "", true) {
                            self.arrange_selected(how);
                        }
                    }
                });
            });
            ui.separator();
            if item(ui, "Delete", "Delete", deletable) {
                self.delete_selected();
            }
            planned(ui, "Lock Objects", "Ctrl+L");
            if item(ui, "Unconnect Keep Signal", "", gates_only) {
                self.unconnect_selected();
            }
            if item(ui, "Unconnect Delete Signal", "", gates_only) {
                self.unconnect_delete_selected();
            }
            let route_both = self.project.has_autoconnect_candidates(self.cur_sheet, true, true);
            let route_vertical = self.project.has_autoconnect_candidates(self.cur_sheet, true, false);
            let route_horizontal = self.project.has_autoconnect_candidates(self.cur_sheet, false, true);
            ui.add_enabled_ui(route_both || route_vertical || route_horizontal, |ui| {
                ui.menu_button("Auto Route", |ui| {
                    if item(ui, "Inside Area", "", route_both) {
                        self.tool = Tool::Autoconnect { vertical: true, horizontal: true, start: None };
                    }
                    if item(ui, "Inside Area Vertical", "", route_vertical) {
                        self.tool = Tool::Autoconnect { vertical: true, horizontal: false, start: None };
                    }
                    if item(ui, "Inside Area Horizontal", "", route_horizontal) {
                        self.tool = Tool::Autoconnect { vertical: false, horizontal: true, start: None };
                    }
                });
            });
            // Places the next not-yet-placed symbol; this is not a cabinet/panel view (G83/G91).
            if comp_gate && item(ui, "Place Next Unplaced Symbol", "", true) {
                self.place_next_unplaced();
            }
            if item(ui, "Highlight all symbols", "", gates_only) {
                self.highlight_selected_devices();
            }
            if comp_gate {
                planned(ui, "Swap Symbol", "");
            }
            // Jump: the other placed symbols of the device (master <-> slaves), or the other
            // occurrences of a signal reference
            let targets: Vec<(String, Id)> = match selection.single() {
                Some(Sel::Gate(g)) if self.project.gates.contains_key(&g) => {
                    let gi = self.project.gates[&g].clone();
                    let dev = self.project.devices.get(&gi.device).cloned();
                    let is_sig = dev.as_ref().and_then(|d| self.project.device_comp(d)).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false);
                    let mut v: Vec<(String, Id)> = self
                        .project
                        .gates
                        .values()
                        .filter(|x| x.id != g && x.sheet.is_some())
                        .filter(|x| {
                            x.device == gi.device
                                || (is_sig && self.project.devices.get(&x.device).map(|o| Some(&o.name) == dev.as_ref().map(|d| &d.name)).unwrap_or(false))
                        })
                        .map(|x| {
                            let sym = self.project.gate_def(x).map(|(_, gd, _)| gd.symbol.clone()).unwrap_or_default();
                            (format!("{}  {sym}", engine::gate_ref(&self.project, x, None)), x.id)
                        })
                        .collect();
                    v.sort();
                    v
                }
                _ => vec![],
            };
            ui.add_enabled_ui(!targets.is_empty(), |ui| {
                ui.menu_button("Jump", |ui| {
                    for (label, id) in &targets {
                        if item(ui, label, "", true) {
                            let gi = self.project.gates[id].clone();
                            self.goto_sheet(gi.sheet.unwrap());
                            self.clear_selection();
                            self.sel = Some(Sel::Gate(*id));
                            self.center_on = Some([gi.x, gi.y]);
                        }
                    }
                });
            });
            ui.separator();
            if item(ui, "Highlight Signal", "F6", signal_sel) {
                self.highlight_selected_signal();
            }
            // G82: keep the reference command hidden until a real logic-line view exists.
            planned(ui, "Highlight Conductor Logic Lines of Signal", "F6");
            planned(ui, "Signal Format...", "");
            ui.separator();
            if sig_dev.is_none() {
                planned(ui, "Ignore for Cabling Table", "");
                ui.separator();
            }
            if item(ui, "Sheet Properties...", "", true) {
                self.checkpoint();
                self.props = Some(Props::Sheet(self.cur_sheet));
            }
            if item(ui, "Cabling Table...", "", true) {
                self.open_report(ReportKind::Cables);
            }
            if item(ui, "Connection Properties...", "", matches!(selection.single(), Some(Sel::Wire(_)))) {
                self.open_props_for_sel();
            }
            if sig_dev.is_none() && item(ui, "Device Properties...", "", single_gate) {
                self.open_props_for_sel();
            }
            if item(ui, "Graphic Properties...", "", matches!(selection.single(), Some(Sel::Image(_) | Sel::Shape(_)))) {
                self.open_props_for_sel();
            }
            // U9: a field-only selection shares its outline colour and line style.
            if selection.fields_only() {
                let fid = selection.fields[0];
                if item(ui, "Field Properties...", "", matches!(selection.single(), Some(Sel::Field(_)))) {
                    self.open_props_for_sel();
                }
                ui.menu_button("Field Line Style", |ui| {
                    let cur = self.project.fields.get(&fid).map(|f| f.style).unwrap_or_default();
                    for s in LineStyle::ALL {
                        if ui.radio(cur == s, s.label()).clicked() {
                            self.checkpoint();
                            for id in &selection.fields {
                                if let Some(f) = self.project.fields.get_mut(id) {
                                    f.style = s;
                                }
                            }
                            self.project.touch();
                            ui.close();
                        }
                    }
                });
                ui.menu_button("Field Colour", |ui| {
                    let colours: [(&str, Option<[u8; 3]>); 7] = [
                        ("Standard (green)", None),
                        ("Black", Some([0, 0, 0])),
                        ("Red", Some([200, 0, 0])),
                        ("Blue", Some([0, 70, 200])),
                        ("Orange", Some([230, 120, 0])),
                        ("Magenta", Some([190, 0, 190])),
                        ("Grey", Some([120, 120, 120])),
                    ];
                    let cur = self.project.fields.get(&fid).and_then(|f| f.color);
                    for (name, c) in colours {
                        if ui.radio(cur == c, name).clicked() {
                            self.checkpoint();
                            for id in &selection.fields {
                                if let Some(f) = self.project.fields.get_mut(id) {
                                    f.color = c;
                                }
                            }
                            self.project.touch();
                            ui.close();
                        }
                    }
                });
            }
            planned(ui, "Symbol Properties...", "");
        });
    }
}
