//! Property dialogs, report window and component editor hookup.

use crate::app::*;
use crate::editor::EditorAction;
use crate::model::*;
use eframe::egui;

impl App {
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        self.command_windows(ctx);
        self.extra_windows(ctx);
        self.frame_editor(ctx);
        self.pdf_windows(ctx);
        self.new_project_window(ctx);
        self.save_template_window(ctx);
        self.tree_props_window(ctx);
        self.tree_delete_window(ctx);
        self.struct_window(ctx);
        self.macros_window(ctx);
        self.options_window(ctx);
        self.plc_window(ctx);
        self.cables_window(ctx);
        self.panel_window(ctx);
        self.revision_windows(ctx);
        self.translations_window(ctx);
        self.attr_defs_window(ctx);
        self.dxf_wizard_window(ctx);
        self.lib_export_window(ctx);
        self.strip_window(ctx);
        self.make_asm_window(ctx);
        self.sheet_props_follow_pick();
        let mut open = self.props.is_some();
        let mut changed = false;
        // The dialog edits a draft of the project: the drawing, the trees and every other
        // window keep the project as it is until OK or Apply (Cancel, Esc and × drop the draft).
        // `props_base` is the project the dialog was opened on (or last applied).
        match self.props {
            Some(pr) if self.props_base.as_ref().map(|b| b.0) != Some(pr) => {
                self.props_base = Some((pr, self.project.clone()));
                self.props_draft = Some(self.project.clone());
            }
            None => {
                self.props_base = None;
                self.props_draft = None;
            }
            _ => {}
        }
        // the project changed outside the dialog (a rename or pin-warning dialog it opened)
        // while the draft held no edits of its own: carry on from the project as it is now
        let stale = match (&self.props_base, &self.props_draft) {
            (Some((pr, base)), Some(draft)) if base.rev != self.project.rev => Some((*pr, draft.rev != base.rev)),
            _ => None,
        };
        if let Some((pr, had_edits)) = stale {
            // edited elsewhere too (on the drawing, in a tree): the draft no longer fits;
            // it is dropped rather than written over those edits
            if had_edits {
                self.log("W - The project changed while Properties had edits not yet applied; those edits were dropped");
            }
            self.props_base = Some((pr, self.project.clone()));
            self.props_draft = Some(self.project.clone());
        }
        let mut cancel = false;
        if let Some(pr) = self.props {
            let title = match pr {
                Props::Device(id) if self.project.devices.get(&id).and_then(|d| self.project.device_comp(d)).map(|c| c.kind == CompKind::SignalRef).unwrap_or(false) => "Signal Reference",
                Props::Device(_) => "Device Properties",
                Props::Wire(_) => "Wire Properties",
                Props::Text(_) => "Text Properties",
                Props::Sheet(_) => "Sheet Properties",
                Props::Sheets => "Properties of Selected Sheets",
                Props::Project => "Project Settings",
                Props::Field(_) => "Field Properties",
                Props::Image(_) => "Image Properties",
                Props::FrameAttr(_, _) => "Edit Attribute",
                Props::SymText(..) => "Text Properties",
            };
            let mut clicked = None;
            // S1/S2: a designation another device has at this =/+ cannot be kept
            let blocker = self.with_props_draft(|app| app.props_blocker(pr));
            let mut commit_now = false;
            // Apply only does something once the draft holds an edit
            let dirty = pr == Props::Sheets || self.props_draft.as_ref().map(|d| Some(d.rev) != self.props_base.as_ref().map(|b| b.1.rev)).unwrap_or(false);
            crate::dialog::Dialog::new(title).open(&mut open).resizable(true).scroll(true).default_width(420.0).show_with_footer(
                ctx,
                |ui| {
                    let (sig, warn) = (self.sig_name.is_some(), self.pending_pin_warn.is_some());
                    changed = self.with_props_draft(|app| {
                        let c = app.props_ui(ui, pr);
                        if c {
                            app.project.touch();
                        }
                        c
                    });
                    // a dialog opened from here (signal rename, pin warning) works on the
                    // project: the edits made so far go in first
                    commit_now = (!sig && self.sig_name.is_some()) || (!warn && self.pending_pin_warn.is_some());
                },
                // W6: OK / Cancel stay below the scrolling fields
                |ui| {
                    if let Some(b) = &blocker {
                        ui.colored_label(ui.visuals().error_fg_color, b);
                    }
                    let ok = blocker.is_none();
                    clicked = crate::dialog::buttons(ui, &[("OK", ok), ("Cancel", true), ("Apply", ok && dirty), ("Help", false)]);
                },
            );
            match clicked {
                // OK and Apply put the draft into the project as one undo step
                Some(0) => {
                    self.commit_props_draft(pr);
                    self.props = None;
                }
                Some(1) => cancel = true,
                Some(2) => self.commit_props_draft(pr),
                _ if commit_now && blocker.is_none() => self.commit_props_draft(pr),
                _ => {}
            }
            // Esc: the dialog closes itself (only when it is the top-most window, so Esc in a
            // child dialog leaves it open), and a closed dialog is a Cancel (below)
        }
        // W5: the × of the title bar discards the edits, as Cancel and Esc do
        if !open && self.props.is_some() {
            cancel = true;
        }
        let _ = changed;
        if cancel || !open {
            self.props = None;
            self.props_base = None;
            self.props_draft = None;
        }
        if self.show_reports {
            self.refresh();
            let mut open = true;
            let tables = self.open_report_tables();
            let scope_description = self.report_scope.as_ref().map(|s| s.description(&self.project));
            let scoped_ids: Option<std::collections::BTreeSet<Id>> = self.report_scope.as_ref().map(|s| s.device_ids(&self.project));
            let mut tab = self.report_tab;
            let mut term_rename: Option<(Id, String)> = None;
            let mut term_reorder: Option<(Id, usize)> = None;
            let mut strip_renum: Option<(String, u32)> = None;
            let mut open_tp_cfg = false;
            crate::dialog::Dialog::new("Reports").open(&mut open).default_size([980.0, 520.0]).resizable(true).show(ctx, |ui| {
                if let Some(description) = &scope_description {
                    ui.label(format!("Invoked scope: {description}"));
                    ui.label(egui::RichText::new("Only this report and these objects are shown; global report commands are unchanged.").small());
                    ui.separator();
                }
                ui.horizontal(|ui| {
                    for (kind, t) in &tables {
                        ui.selectable_value(&mut tab, *kind, t.title);
                    }
                    ui.separator();
                    if ui.button("Export this table as CSV…").clicked() {
                        let t = &tables[&tab];
                        #[cfg(target_arch = "wasm32")]
                        crate::web::download(&format!("{}.csv", t.title), "text/csv", t.to_csv_file(self.project.settings.csv_comma).as_bytes(), false);
                        #[cfg(not(target_arch = "wasm32"))]
                        if let Some(path) = rfd::FileDialog::new().add_filter("CSV", &["csv"]).set_file_name(format!("{}.csv", t.title)).save_file() {
                            if let Err(e) = crate::app::write_safely(&path, t.to_csv_file(self.project.settings.csv_comma).as_bytes()) {
                                self.log(format!("E - {} not written: {e}", path.display()));
                            }
                        }
                    }
                });
                ui.separator();
                if tab == ReportKind::Terminals {
                    // G33: Interactive Terminal Plan editing (rename terminal, reorder without renaming, renumber strip from chosen start)
                    let mut strips: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
                    for d in self.project.devices.values() {
                        if scoped_ids.as_ref().map(|ids| ids.contains(&d.id)).unwrap_or(true) && self.project.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
                            strips.insert(self.project.designation(d));
                        }
                    }
                    let strip_list: Vec<String> = strips.into_iter().collect();
                    let sel_id = ui.make_persistent_id("tp_edit_strip");
                    let start_id = ui.make_persistent_id("tp_edit_start");
                    let mut sel_strip: String = ui.data(|m| m.get_temp(sel_id)).unwrap_or_else(|| strip_list.first().cloned().unwrap_or_default());
                    if !strip_list.contains(&sel_strip) {
                        sel_strip = strip_list.first().cloned().unwrap_or_default();
                    }
                    let mut renum_start: u32 = ui.data(|m| m.get_temp(start_id)).unwrap_or(1);
                    let whole_strip = scoped_ids.as_ref().map(|ids| self.project.strip_terminals_by_designation(&sel_strip).iter().all(|id| ids.contains(id))).unwrap_or(true);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Strip:");
                        egui::ComboBox::from_id_salt("tp_strip_cb").selected_text(&sel_strip).show_ui(ui, |ui| {
                            for s in &strip_list {
                                ui.selectable_value(&mut sel_strip, s.clone(), s);
                            }
                        });
                        ui.label("Start #:");
                        ui.add(egui::DragValue::new(&mut renum_start).range(1..=99999));
                        if ui.add_enabled(!sel_strip.is_empty() && whole_strip, egui::Button::new("Renumber strip")).clicked() {
                            strip_renum = Some((sel_strip.clone(), renum_start));
                        }
                        ui.separator();
                        if ui.button("Configure Terminal Plan Sheets…").clicked() {
                            open_tp_cfg = true;
                        }
                    });
                    ui.data_mut(|m| {
                        m.insert_temp(sel_id, sel_strip);
                        m.insert_temp(start_id, renum_start);
                    });
                    ui.separator();
                    let t = &tables[&tab];
                    let mut row_meta: Vec<(String, Id, usize, usize)> = vec![];
                    {
                        let mut by_strip: std::collections::BTreeMap<(String, u64, String), String> = Default::default();
                        for dev in self.project.devices.values() {
                            if scoped_ids.as_ref().map(|ids| ids.contains(&dev.id)).unwrap_or(true) && self.project.device_comp(dev).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
                                let des = self.project.designation(dev);
                                by_strip.entry(crate::reports::natural_key(&des)).or_insert(des);
                            }
                        }
                        for (_, sdes) in by_strip {
                            let ids: Vec<Id> = self.project.strip_terminals_by_designation(&sdes).into_iter().filter(|id| scoped_ids.as_ref().map(|scope| scope.contains(id)).unwrap_or(true)).collect();
                            let len = ids.len();
                            for (idx, id) in ids.into_iter().enumerate() {
                                row_meta.push((sdes.clone(), id, idx, len));
                            }
                        }
                    }
                    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                        egui::Grid::new("tp_edit_grid").striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
                            ui.strong("Order");
                            for h in &t.header {
                                ui.strong(*h);
                            }
                            ui.end_row();
                            for (ri, r) in t.rows.iter().enumerate() {
                                if let Some(meta) = row_meta.get(ri) {
                                    let sdes = meta.0.clone();
                                    let dev_id = meta.1;
                                    let idx = meta.2;
                                    let len = meta.3;
                                    let whole_row_strip = scoped_ids.as_ref().map(|ids| self.project.strip_terminals_by_designation(&sdes).iter().all(|id| ids.contains(id))).unwrap_or(true);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        if ui.add_enabled(idx > 0 && whole_row_strip, egui::Button::new("↑").small()).on_hover_text("Move earlier in strip without renaming").clicked() {
                                            term_reorder = Some((dev_id, idx - 1));
                                        }
                                        if ui.add_enabled(idx + 1 < len && whole_row_strip, egui::Button::new("↓").small()).on_hover_text("Move later in strip without renaming").clicked() {
                                            term_reorder = Some((dev_id, idx + 1));
                                        }
                                    });
                                    ui.label(&r[0]);
                                    let cell_id = ui.make_persistent_id(("tp_tno", dev_id));
                                    let mut val: String = ui.data(|m| m.get_temp(cell_id)).unwrap_or_else(|| r[1].clone());
                                    let resp = ui.add_sized([64.0, 18.0], egui::TextEdit::singleline(&mut val).id(cell_id));
                                    if resp.has_focus() {
                                        ui.data_mut(|m| m.insert_temp(cell_id, val.clone()));
                                    } else if resp.lost_focus() {
                                        ui.data_mut(|m| m.remove::<String>(cell_id));
                                        if val != r[1] {
                                            term_rename = Some((dev_id, val));
                                        }
                                    } else {
                                        ui.data_mut(|m| m.remove::<String>(cell_id));
                                    }
                                    for c in r.iter().skip(2) {
                                        ui.label(c);
                                    }
                                } else {
                                    ui.label("");
                                    for c in r {
                                        ui.label(c);
                                    }
                                }
                                ui.end_row();
                            }
                        });
                    });
                } else {
                    let t = &tables[&tab];
                    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                        egui::Grid::new("report_grid").striped(true).spacing([14.0, 3.0]).show(ui, |ui| {
                            for h in &t.header {
                                ui.strong(*h);
                            }
                            ui.end_row();
                            for r in &t.rows {
                                for c in r {
                                    ui.label(c);
                                }
                                ui.end_row();
                            }
                        });
                    });
                }
            });
            if let Some((dev_id, new_no)) = term_rename {
                self.checkpoint();
                match self.project.set_terminal_number(dev_id, &new_no) {
                    Ok(()) => self.log(format!("I - Terminal number changed to {}", new_no.trim())),
                    Err(e) => {
                        self.cancel_checkpoint();
                        self.log(format!("W - {e}"));
                    }
                }
            }
            if let Some((dev_id, to_idx)) = term_reorder {
                self.checkpoint();
                if !self.project.reorder_terminal_in_strip(dev_id, to_idx) {
                    self.cancel_checkpoint();
                } else {
                    self.log("I - Terminal reordered in strip");
                }
            }
            if let Some((strip, start)) = strip_renum {
                self.checkpoint();
                let n = self.project.renumber_terminal_strip(&strip, start);
                self.log(format!("I - {n} terminal(s) on {strip} renumbered from {start}"));
            }
            if open_tp_cfg {
                self.open_terminal_plan_dialog();
            }
            self.report_tab = tab;
            self.show_reports = open;
            if !open {
                self.report_scope = None;
            }
        }
        self.pin_warning_window(ctx);
        self.terminal_plan_window(ctx);
        match self.editor.ui(ctx, &mut self.lib, &self.project.library) {
            EditorAction::None => {}
            EditorAction::Saved(name, v) => {
                self.log(format!("I - {name} saved to library as version {v}"));
                self.save_library();
            }
            EditorAction::SavedAndUpdate(name, v) => {
                self.log(format!("I - {name} saved to library as version {v}"));
                self.save_library();
                self.update_from_library();
            }
        }
    }

    /// Run `f` with the Properties dialog's draft as the project (the drawing keeps the real
    /// one). Undo steps the dialog's fields take on the draft are dropped: OK / Apply make one.
    pub(crate) fn with_props_draft<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let Some(mut draft) = self.props_draft.take() else { return f(self) };
        std::mem::swap(&mut self.project, &mut draft);
        let (undo, redo, kept, step) = (std::mem::take(&mut self.undo), std::mem::take(&mut self.redo), std::mem::take(&mut self.redo_kept), self.edit_step.take());
        let r = f(self);
        self.undo = undo;
        self.redo = redo;
        self.redo_kept = kept;
        self.edit_step = step;
        std::mem::swap(&mut self.project, &mut draft);
        self.props_draft = Some(draft);
        r
    }

    /// OK / Apply of the Properties dialog: the draft becomes the project in one undo step,
    /// then the follow-ups that compare with the project as the dialog found it (sheet = / +,
    /// sheet groups). The dialog goes on from the new state.
    pub(crate) fn commit_props_draft(&mut self, pr: Props) {
        let Some(draft) = self.props_draft.take() else { return };
        // the multi-sheet dialog keeps its fields in `sheet_draft` and always applies them
        let unchanged = pr != Props::Sheets && self.props_base.as_ref().map(|b| b.1.rev == draft.rev).unwrap_or(false);
        if !unchanged {
            self.checkpoint();
            self.project = draft;
            self.project.touch();
            self.sheet_area_follow(pr);
            self.ensure_sheet();
        }
        self.props_base = Some((pr, self.project.clone()));
        self.props_draft = Some(self.project.clone());
    }

    /// S1/S2: why OK / Apply must wait: the device's designation is already used at its
    /// =HLA / +LOC (case ignored). None when the dialog may be closed with its edits.
    /// Text Properties of one text of a placed symbol (F2 on it). A designation, =HLA, +LOC,
    /// function or shown attribute is the device's value, written as Device Properties writes
    /// it (same draft, same designation check before OK / Apply); a fixed symbol text keeps a
    /// value for this placement; references, pin and signal names are worked out and only
    /// shown. Height here, the rest of the look on the format bar.
    pub(crate) fn sym_text_props_ui(&mut self, ui: &mut egui::Ui, gid: Id, slot: u32) -> bool {
        use crate::model::TextType;
        let mut changed = false;
        let Some(g) = self.project.gates.get(&gid).cloned() else {
            ui.label("The symbol no longer exists.");
            return false;
        };
        let Some(gt) = crate::render::gate_texts(&self.project, &self.derived, &g).into_iter().find(|t| t.slot == slot) else {
            ui.label("This text is not drawn on the symbol now.");
            return false;
        };
        let attr = self.project.devices.get(&g.device).and_then(|d| d.shown_attrs.iter().find(|k| crate::render::attr_slot(k) == slot).cloned());
        let own_value = slot < crate::render::ATTR_SLOT && crate::render::tag_part_of(slot).is_none() && g.texts.contains_key(&slot);
        let Some(d) = self.project.devices.get_mut(&g.device) else { return false };
        let field = |ui: &mut egui::Ui, label: &str, v: &mut String, shown: Option<&mut bool>| -> bool {
            let mut c = false;
            egui::Grid::new("symtext_val").num_columns(2).show(ui, |ui| {
                ui.label(label);
                c |= ui.add(egui::TextEdit::singleline(v).desired_width(240.0)).changed();
                ui.end_row();
                if let Some(hide) = shown {
                    ui.label("");
                    let mut show = !*hide;
                    if ui.checkbox(&mut show, "Shown").changed() {
                        *hide = !show;
                        c = true;
                    }
                    ui.end_row();
                }
            });
            c
        };
        match (gt.ttype, &attr) {
            (_, Some(k)) => {
                let mut v = d.attributes.get(k).cloned().unwrap_or_else(|| gt.text.clone());
                if field(ui, &format!("{k}:"), &mut v, None) {
                    d.attributes.insert(k.clone(), v);
                    changed = true;
                }
            }
            (TextType::DeviceTag, _) if !own_value => changed |= field(ui, "Device designation:", &mut d.name, Some(&mut d.hide_name)),
            (TextType::Hla, _) => changed |= field(ui, "Higher level assignment:", &mut d.hla, Some(&mut d.hide_hla)),
            (TextType::Location, _) => changed |= field(ui, "Location:", &mut d.loc, Some(&mut d.hide_loc)),
            (TextType::Function, _) if !own_value => changed |= field(ui, "Function:", &mut d.function, None),
            (TextType::Fixed | TextType::Function | TextType::DeviceTag, _) => {
                let mut v = g.texts.get(&slot).cloned().unwrap_or_else(|| gt.text.clone());
                if field(ui, "Text (this placement):", &mut v, None) {
                    if let Some(gi) = self.project.gates.get_mut(&gid) {
                        gi.texts.insert(slot, v);
                    }
                    changed = true;
                }
                if own_value && ui.small_button("Back to the symbol's text").clicked() {
                    if let Some(gi) = self.project.gates.get_mut(&gid) {
                        gi.texts.remove(&slot);
                    }
                    changed = true;
                }
            }
            _ => {
                ui.label(egui::RichText::new(gt.text.replace('\n', " / ")).strong());
                ui.label(egui::RichText::new("Worked out from the drawing (reference, pin, signal or part number): not edited here.").small().weak());
            }
        }
        ui.separator();
        let mut fmt = g.text_fmt.get(&slot).copied().unwrap_or_default();
        let before = fmt;
        ui.horizontal(|ui| {
            ui.label("Height (mm)");
            let mut h = gt.h;
            if ui.add(egui::DragValue::new(&mut h).speed(0.1).range(0.5..=100.0)).changed() {
                fmt.h = h;
            }
            if g.text_fmt.contains_key(&slot) && ui.small_button("Symbol's format").on_hover_text("Drop the format given on the sheet").clicked() {
                fmt = Default::default();
            }
        });
        ui.label(egui::RichText::new("Font, bold, italic, underline, alignment and colour: the format bar while the text is selected. Drag the text to move it.").small().weak());
        if fmt != before {
            if let Some(gi) = self.project.gates.get_mut(&gid) {
                if fmt == crate::model::SymTextFmt::default() {
                    gi.text_fmt.remove(&slot);
                } else {
                    gi.text_fmt.insert(slot, fmt);
                }
            }
            changed = true;
        }
        changed
    }

    pub(crate) fn props_blocker(&self, pr: Props) -> Option<String> {
        let id = match pr {
            Props::Device(id) => id,
            // a designation, = or + edited on the sheet: the same rule as in Device Properties
            Props::SymText(g, _) => self.project.gates.get(&g)?.device,
            _ => return None,
        };
        let d = self.project.devices.get(&id)?;
        let o = self.project.designation_clash(id)?;
        Some(format!("-{} is already used at this =/+ ({}). Choose another designation.", d.name.trim(), self.project.designation(o)))
    }

    fn props_ui(&mut self, ui: &mut egui::Ui, pr: Props) -> bool {
        let mut changed = false;
        match pr {
            Props::Device(id) => {
                changed |= self.device_props_ui(ui, id);
            }
            Props::SymText(gid, slot) => {
                changed |= self.sym_text_props_ui(ui, gid, slot);
            }
            Props::Wire(id) => {
                let k = self.derived.wirenet_of_wire.get(&id).copied();
                let sig = k.map(|k| self.derived.potentials[self.derived.wirenets[k].potential].signal.clone()).unwrap_or_default();
                let net_wires: Vec<Id> = k.map(|k| self.derived.wirenets[k].wires.clone()).unwrap_or_default();
                let Some(w) = self.project.wires.get(&id).cloned() else { return false };
                let mut w2 = w.clone();
                // the conductors along this line: each its own wire, pin to pin
                let conds: Vec<usize> = self.derived.conductors_of_wire.get(&id).cloned().unwrap_or_default();
                let mut renumber: Vec<(usize, String)> = vec![];
                let pot = k.map(|k| self.derived.wirenets[k].potential);
                let mut rename_sig = false;
                egui::Grid::new("wirep").num_columns(2).show(ui, |ui| {
                    for &k in &conds {
                        let c = &self.derived.conductors[k];
                        ui.label(format!("Wire {}", crate::engine::conductor_name(&self.project, &self.derived, k)));
                        // edited in a buffer and applied on Enter / leaving the field, so typing
                        // "12" does not stop at an existing "1"
                        let id = egui::Id::unique(("wire_no_edit", c.key));
                        let mut n = ui.data(|m| m.get_temp::<String>(id)).unwrap_or_else(|| c.number.clone());
                        let taken = crate::engine::wire_number_holder(&self.derived, k, &n);
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut n)
                                .desired_width(90.0)
                                .hint_text("number")
                                .text_color_opt(taken.map(|_| egui::Color32::from_rgb(200, 30, 30))),
                        );
                        if r.changed() {
                            ui.data_mut(|m| m.insert_temp(id, n.clone()));
                        }
                        if let Some(j) = taken {
                            r.on_hover_text(format!("Already the number of the wire {}", crate::engine::conductor_name(&self.project, &self.derived, j)));
                        } else if r.lost_focus() && n.trim() != c.number {
                            renumber.push((k, n.clone()));
                        }
                        ui.end_row();
                    }
                    ui.label("Colour");
                    ui.text_edit_singleline(&mut w2.color);
                    ui.end_row();
                    ui.label("Cross-section (mm²)");
                    ui.text_edit_singleline(&mut w2.section);
                    ui.end_row();
                    ui.label("Signal");
                    ui.horizontal(|ui| {
                        ui.label(&sig);
                        if ui.add_enabled(pot.is_some(), egui::Button::new("Rename...").small()).on_hover_text("Signal Properties: name or rename this signal everywhere").clicked() {
                            rename_sig = true;
                        }
                    });
                    ui.end_row();
                    ui.label("Segments in connection");
                    ui.label(net_wires.len().to_string());
                    ui.end_row();
                });
                ui.label("Colour and cross-section apply to every segment of this connection.");
                // wiring order of the connection: proposed from the drawing until confirmed
                let chain = conds.first().map(|&k| self.derived.conductors[k].chain);
                let mut order_act: Option<Option<Vec<usize>>> = None;
                if let Some(ci) = chain.filter(|&ci| self.derived.chains[ci].needs_order()) {
                    let ch = self.derived.chains[ci].clone();
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.strong("Wiring order");
                        if ch.confirmed {
                            ui.colored_label(egui::Color32::from_rgb(0, 120, 50), "confirmed");
                        } else {
                            ui.colored_label(egui::Color32::from_rgb(190, 120, 0), "proposed from the drawing");
                        }
                    });
                    let mut order = ch.ends.clone();
                    let mut moved = false;
                    egui::Grid::new("wire_order").num_columns(3).show(ui, |ui| {
                        for j in 0..order.len() {
                            ui.label(format!("{}. {}", j + 1, crate::reports::pin_label(&self.project, &self.derived, order[j])));
                            if ui.add_enabled(j > 0, egui::Button::new("▲").small()).on_hover_text("Wire this pin earlier").clicked() {
                                order.swap(j, j - 1);
                                moved = true;
                            }
                            if ui.add_enabled(j + 1 < order.len(), egui::Button::new("▼").small()).on_hover_text("Wire this pin later").clicked() {
                                order.swap(j, j + 1);
                                moved = true;
                            }
                            ui.end_row();
                        }
                    });
                    ui.horizontal(|ui| {
                        if !ch.confirmed && ui.button("Confirm order").on_hover_text("The wires run pin to pin in this order").clicked() {
                            moved = true;
                        }
                        if ch.confirmed && ui.button("Use proposed order").clicked() {
                            order_act = Some(None);
                        }
                    });
                    if moved {
                        order_act = Some(Some(order));
                    }
                    ui.small("Changing the order changes which pins are wired together: number the wires again afterwards.");
                }
                if let (Some(act), Some(ci)) = (order_act, chain) {
                    match act {
                        Some(order) => crate::engine::set_wire_order(&mut self.project, &self.derived, ci, &order),
                        None => crate::engine::clear_wire_order(&mut self.project, &self.derived, ci),
                    }
                    changed = true;
                }
                if let (true, Some(k)) = (rename_sig, pot) {
                    self.open_signal_props(k);
                }
                for (k, n) in renumber {
                    match crate::engine::set_conductor_number(&mut self.project, &self.derived, k, &n) {
                        Ok(()) => changed = true,
                        Err(e) => self.log(format!("E - {e}")),
                    }
                    let key = self.derived.conductors[k].key;
                    ui.data_mut(|m| m.remove::<String>(egui::Id::unique(("wire_no_edit", key))));
                }
                if w2 != w {
                    for wid in net_wires {
                        if let Some(x) = self.project.wires.get_mut(&wid) {
                            x.color = w2.color.clone();
                            x.section = w2.section.clone();
                        }
                    }
                    changed = true;
                }
            }
            Props::Text(id) => {
                // a field's +LOC, =HLA or name: the value is the field's, edited as in Field
                // Properties
                if let Some((fid, part)) = self.project.texts.get(&id).and_then(|t| t.field.map(|f| (f, t.field_part))) {
                    if let Some(f) = self.project.fields.get_mut(&fid) {
                        ui.label(format!("{} of the field", part.label()));
                        changed |= match part {
                            crate::model::FieldPart::Name => ui.text_edit_multiline(&mut f.text).changed(),
                            crate::model::FieldPart::Hla => ui.text_edit_singleline(&mut f.hla).changed(),
                            crate::model::FieldPart::Loc => ui.text_edit_singleline(&mut f.loc).changed(),
                        };
                    }
                }
                if let Some(t) = self.project.texts.get_mut(&id) {
                    if t.field.is_none() {
                        changed |= ui.text_edit_multiline(&mut t.text).changed();
                    }
                    ui.horizontal(|ui| {
                        ui.label("Height (mm)");
                        changed |= ui.add(egui::DragValue::new(&mut t.h).speed(0.1).range(0.5..=100.0)).changed();
                    });
                    ui.horizontal(|ui| {
                        ui.label("Box (mm)");
                        changed |= ui.add(egui::DragValue::new(&mut t.w).speed(0.5).range(0.0..=1000.0).prefix("W ")).on_hover_text("Width the text wraps in (0 = no wrapping)").changed();
                        changed |= ui.add(egui::DragValue::new(&mut t.bh).speed(0.5).range(0.0..=1000.0).prefix("H ")).on_hover_text("Box height (0 = fits the lines)").changed();
                        if (t.w > 0.0 || t.bh > 0.0) && ui.small_button("Fit text").on_hover_text("No box: one line per paragraph").clicked() {
                            t.w = 0.0;
                            t.bh = 0.0;
                            changed = true;
                        }
                    });
                }
            }
            Props::FrameAttr(sheet_id, idx) => {
                let hit = self.project.sheet(sheet_id).and_then(|s| crate::render::frame_attr_hits(&self.project, s).into_iter().nth(idx));
                if let Some(h) = hit {
                    let lbl = h.key.label();
                    ui.strong(&lbl);
                    ui.label(
                        egui::RichText::new(if h.key.is_project_scope() {
                            "Project attribute (applies across the project & cover sheet)"
                        } else {
                            "Sheet attribute (applies to this sheet)"
                        })
                        .small(),
                    );
                    ui.add_space(4.0);
                    let mut val = h.key.get(&self.project, sheet_id);
                    let typed = if h.key.is_multiline() || val.contains('\n') {
                        ui.add(egui::TextEdit::multiline(&mut val).desired_width(f32::INFINITY).desired_rows(4)).changed()
                    } else if crate::datepick::is_date_name(&lbl) {
                        crate::datepick::date_edit(ui, &mut val, 160.0, "")
                    } else {
                        ui.add(egui::TextEdit::singleline(&mut val).desired_width(f32::INFINITY)).changed()
                    };
                    if typed {
                        h.key.set(&mut self.project, sheet_id, val);
                        changed = true;
                    }
                } else {
                    ui.label("Attribute not found on this sheet.");
                }
            }
            Props::Sheet(id) => {
                let def_paper = self.project.frame.paper;
                let def_frame_name = self.project.frame.name.clone();
                let avail_frames = self.available_frame_names();
                let mut picked_new_frame: Option<String> = None;
                if let Some(s) = self.project.sheets.iter_mut().find(|s| s.id == id) {
                    egui::Grid::new("sheetp").num_columns(2).show(ui, |ui| {
                        ui.label("Sheet number");
                        changed |= ui.text_edit_singleline(&mut s.name).changed();
                        ui.end_row();
                        ui.label("Title");
                        changed |= ui.text_edit_singleline(&mut s.title).changed();
                        ui.end_row();
                        ui.label("Plot frame");
                        let fr_lbl = match s.frame_name.as_deref() {
                            None => format!("{def_frame_name} (project default)"),
                            Some(n) => n.to_string(),
                        };
                        egui::ComboBox::from_id_salt("sheetp_frame").selected_text(fr_lbl).show_ui(ui, |ui| {
                            if ui.selectable_label(s.frame_name.is_none(), format!("{def_frame_name} (project default)")).clicked() {
                                s.frame_name = None;
                                changed = true;
                            }
                            for fname in &avail_frames {
                                let is_sel = s.frame_name.as_deref() == Some(fname.as_str());
                                if ui.selectable_label(is_sel, fname).clicked() {
                                    s.frame_name = Some(fname.clone());
                                    picked_new_frame = Some(fname.clone());
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();
                        ui.label("Format");
                        let fmt_lbl = match s.paper {
                            None => format!("{} (project default)", def_paper.name()),
                            Some(p) => p.name().to_string(),
                        };
                        egui::ComboBox::from_id_salt("sheetp_fmt").selected_text(fmt_lbl).show_ui(ui, |ui| {
                            changed |= ui.selectable_value(&mut s.paper, None, format!("{} (project default)", def_paper.name())).changed();
                            for p in Paper::ALL {
                                changed |= ui.selectable_value(&mut s.paper, Some(p), p.name()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label("Characteristic");
                        changed |= ui.add(egui::TextEdit::singleline(&mut s.characteristic).hint_text("<no entry>")).changed();
                        ui.end_row();
                        ui.label("Document type");
                        egui::ComboBox::from_id_salt("doct").selected_text(format!("{:?}", s.doc_type)).show_ui(ui, |ui| {
                            changed |= ui.selectable_value(&mut s.doc_type, DocType::Schematic, "Schematic").changed();
                            changed |= ui.selectable_value(&mut s.doc_type, DocType::Cover, "Cover").changed();
                        });
                        ui.end_row();
                        // G58: the document the sheet belongs to
                        ui.label("Kind of document");
                        let kind_hint = s.report.map(|k| k.doc_kind()).unwrap_or("A, B, S, T, U, V, X");
                        changed |= ui.add(egui::TextEdit::singleline(&mut s.doc_kind).hint_text(kind_hint).desired_width(60.0)).on_hover_text("A cover / list of documents, B explanations, S circuit diagram, T list, U arrangement, V terminal diagram, X interconnection").changed();
                        ui.end_row();
                        ui.label("Sheet code (document)");
                        let name_doc = Sheet { document: String::new(), ..s.clone() }.document_no();
                        changed |= ui.add(egui::TextEdit::singleline(&mut s.document).hint_text(name_doc)).on_hover_text("The sheet group (document) the sheet belongs to, e.g. AC. On OK / Apply the sheet joins that group under its = : it takes the group's next number (AC3 after AC1, AC2) and moves behind the group's last sheet. Empty: the sheet number without its running number (RA1 … RA5 are group RA)").changed();
                        ui.end_row();
                        ui.label("Higher level assignment (=)");
                        changed |= ui.text_edit_singleline(&mut s.hla).changed();
                        ui.end_row();
                        ui.label("Location (+)");
                        changed |= ui.text_edit_singleline(&mut s.loc).changed();
                        ui.end_row();
                        ui.label("Issue");
                        changed |= ui.text_edit_singleline(&mut s.issue).changed();
                        ui.end_row();
                        ui.label("Date");
                        changed |= crate::datepick::date_edit(ui, &mut s.date, 120.0, "");
                        ui.end_row();
                        ui.label("Drawn by");
                        changed |= ui.text_edit_singleline(&mut s.drawn_by).changed();
                        ui.end_row();
                    });
                }
                if let Some(fname) = picked_new_frame {
                    if let Some(fdef) = self.resolve_frame_by_name(&fname) {
                        if fdef.template == FrameTemplate::Utility {
                            for (k, v) in utility_attributes() {
                                self.project.attributes.entry(k.to_string()).or_insert_with(|| v.to_string());
                            }
                        }
                        self.project.add_frame_attributes(&fdef);
                        std::sync::Arc::make_mut(&mut self.project.library).save_frame(fdef);
                    }
                    self.need_fit = true;
                }
                ui.separator();
                // E³'s Sheet Info: every attribute with its entry; the tick prints it on the drawing
                ui.label(egui::RichText::new("Attributes").strong());
                // the sheet's own frame may show further sheet attributes ({sattr:Name})
                let frame_names = crate::model::frame_sheet_attr_names(&self.project.sheet_frame(id));
                let mut attrs = sheet_attr_rows(self.project.sheet_attrs.get(&id).map(|v| v.as_slice()).unwrap_or(&[]), &frame_names);
                let before = attrs.clone();
                egui::ScrollArea::vertical().id_salt("sheetp_attrs").max_height(220.0).show(ui, |ui| {
                    egui::Grid::new("sheetp_attr").num_columns(3).striped(true).show(ui, |ui| {
                        ui.strong("Show");
                        ui.strong("Name");
                        ui.strong("Entry");
                        ui.end_row();
                        for a in attrs.iter_mut() {
                            ui.checkbox(&mut a.show, "").on_hover_text("Print on the drawing");
                            ui.label(&a.name);
                            if crate::datepick::is_date_name(&a.name) {
                                crate::datepick::date_edit(ui, &mut a.value, 170.0, "");
                            } else {
                                ui.add(egui::TextEdit::singleline(&mut a.value).desired_width(200.0));
                            }
                            ui.end_row();
                        }
                    });
                });
                if attrs != before {
                    attrs.retain(|a| a.show || !a.value.is_empty());
                    self.project.sheet_attrs.insert(id, attrs);
                    changed = true;
                }
                ui.separator();
                ui.label(egui::RichText::new("On OK / Apply, devices drawn on this sheet with its old = and + take the new ones.").weak());
                if ui.button("Edit Plot Frame…").clicked() {
                    self.show_frame_editor = true;
                }
            }
            Props::Sheets => {
                // the Sheet Properties dialog for several sheets at once: a value the sheets
                // share is shown, one that differs is left blank; whatever is typed goes to
                // every selected sheet on OK / Apply (guide p. 781)
                let names: Vec<String> = self.project.sheets.iter().filter(|s| self.sheet_sel.contains(&s.id)).map(|s| s.name.clone()).collect();
                ui.label(format!("{} sheets: {}", names.len(), names.join(", ")));
                ui.add_space(4.0);
                let d = &mut self.sheet_draft;
                let mixed = d.mixed;
                egui::Grid::new("msheet").num_columns(2).show(ui, |ui| {
                    for (k, (label, f)) in [
                        ("Title", &mut d.title),
                        ("Higher level assignment (=)", &mut d.hla),
                        ("Location (+)", &mut d.loc),
                        ("Issue", &mut d.issue),
                        ("Date", &mut d.date),
                        ("Drawn by", &mut d.drawn_by),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui.label(label);
                        let hint = if mixed[k] && !f.0 { "<different>" } else { "" };
                        let typed = if label == "Date" {
                            crate::datepick::date_edit(ui, &mut f.1, 120.0, hint)
                        } else {
                            ui.add(egui::TextEdit::singleline(&mut f.1).hint_text(hint)).changed()
                        };
                        if typed {
                            f.0 = true;
                        }
                        ui.end_row();
                    }
                    ui.label("Document type");
                    ui.horizontal(|ui| {
                        let known = d.cover.0 || !d.cover_mixed;
                        if ui.radio(known && !d.cover.1, "Schematic").clicked() {
                            d.cover = (true, false);
                        }
                        if ui.radio(known && d.cover.1, "Cover").clicked() {
                            d.cover = (true, true);
                        }
                    });
                    ui.end_row();
                });
                ui.separator();
                // U2: the project-wide title block names (the same on every sheet)
                ui.label(egui::RichText::new("Project (all sheets)").strong());
                egui::Grid::new("msheetp").num_columns(2).show(ui, |ui| {
                    for k in ["Checked by", "Approved by"] {
                        ui.label(k);
                        let mut v = self.project.attributes.get(k).cloned().unwrap_or_default();
                        if ui.text_edit_singleline(&mut v).changed() {
                            self.project.attributes.insert(k.to_string(), v);
                            self.project.touch();
                        }
                        ui.end_row();
                    }
                });
                ui.separator();
                ui.label(egui::RichText::new("Devices drawn on these sheets with a sheet's old = and + take the new ones.").weak());
            }
            Props::Field(id) => {
                let Some(f) = self.project.fields.get(&id).cloned() else { return false };
                let mut f2 = f.clone();
                egui::Grid::new("fieldp").num_columns(2).show(ui, |ui| {
                    ui.label("Higher level assignment (=)");
                    ui.text_edit_singleline(&mut f2.hla);
                    ui.end_row();
                    ui.label("Location (+)");
                    ui.text_edit_singleline(&mut f2.loc);
                    ui.end_row();
                    ui.label("Text");
                    ui.text_edit_singleline(&mut f2.text);
                    ui.end_row();
                    ui.label("Texts shown");
                    ui.horizontal(|ui| {
                        for (part, name) in [(crate::model::FieldPart::Loc, "+"), (crate::model::FieldPart::Hla, "="), (crate::model::FieldPart::Name, "Name")] {
                            let mut show = f2.hide_texts & part.bit() == 0;
                            if ui.checkbox(&mut show, name).on_hover_text("Each is a text of its own on the sheet: select it to move, edit (F2), resize or format it").changed() {
                                f2.hide_texts ^= part.bit();
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("Size (mm)");
                    ui.label(format!("{:.0} × {:.0}", (f2.hi[0] - f2.lo[0]).abs(), (f2.hi[1] - f2.lo[1]).abs()));
                    ui.end_row();
                    // U9: colour, line style and width of the outline
                    ui.label("Colour");
                    ui.horizontal(|ui| {
                        let mut c = f2.color.unwrap_or(crate::render::FIELD_INK);
                        if ui.color_edit_button_srgb(&mut c).changed() {
                            f2.color = Some(c);
                        }
                        if f2.color.is_some() && ui.small_button("Standard").clicked() {
                            f2.color = None;
                        }
                    });
                    ui.end_row();
                    ui.label("Line style");
                    egui::ComboBox::from_id_salt("field_style").selected_text(f2.style.label()).show_ui(ui, |ui| {
                        for s in LineStyle::ALL {
                            ui.selectable_value(&mut f2.style, s, s.label());
                        }
                    });
                    ui.end_row();
                    ui.label("Line width (mm)");
                    let mut w = if f2.width > 0.0 { f2.width } else { 0.25 };
                    if ui.add(egui::DragValue::new(&mut w).speed(0.05).range(0.1..=2.0).max_decimals(2)).changed() {
                        f2.width = w;
                    }
                    ui.end_row();
                });
                ui.label("Devices placed inside this field take its assignment and location.");
                if f2 != f {
                    self.project.fields.insert(id, f2.clone());
                    changed = true;
                }
                let devs = self.project.devices_in_field(id);
                ui.horizontal(|ui| {
                    if ui.button(format!("Apply to the {} devices inside", devs.len())).clicked() {
                        self.checkpoint();
                        let (sh_h, sh_l) = self.project.sheet(f2.sheet).map(|s| (s.hla.clone(), s.loc.clone())).unwrap_or_default();
                        let eff_h = if f2.hla.is_empty() { sh_h } else { f2.hla.clone() };
                        let eff_l = if f2.loc.is_empty() { sh_l } else { f2.loc.clone() };
                        for d in &devs {
                            self.project.assign_area(*d, &eff_h, &eff_l);
                        }
                        self.messages.push(format!("I - {} devices in the field now ={} +{}", devs.len(), eff_h, eff_l));
                        changed = true;
                    }
                        if ui.button("Delete field").clicked() {
                            self.checkpoint();
                            self.project.fields.remove(&id);
                            self.sel = None;
                            changed = true;
                        }
                    });
            }
            Props::Image(id) => {
                let Some(im) = self.project.images.get(&id).cloned() else { return false };
                let mut im2 = im.clone();
                egui::Grid::new("imagep").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut im2.name);
                    ui.end_row();
                    ui.label("Position X / Y (mm)");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut im2.x).speed(0.5).suffix(" mm"));
                        ui.add(egui::DragValue::new(&mut im2.y).speed(0.5).suffix(" mm"));
                    });
                    ui.end_row();
                    ui.label("Width / Height (mm)");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut im2.w).speed(0.5).range(1.0..=500.0).suffix(" mm"));
                        ui.add(egui::DragValue::new(&mut im2.h).speed(0.5).range(1.0..=500.0).suffix(" mm"));
                    });
                    ui.end_row();
                    ui.label("Pixels");
                    ui.label(format!("{} × {} px", im2.image.width, im2.image.height));
                    ui.end_row();
                });
                if im2.x != im.x || im2.y != im.y || im2.w != im.w || im2.h != im.h || im2.name != im.name {
                    self.project.images.insert(id, im2);
                    changed = true;
                }
                if ui.button("Delete image").clicked() {
                    self.checkpoint();
                    self.project.images.remove(&id);
                    self.sel = None;
                    changed = true;
                }
            }
            Props::Project => {
                let p = &mut self.project;
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    ui.strong("General");
                    egui::Grid::new("projp_gen").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                        ui.label("Project name");
                        changed |= ui.text_edit_singleline(&mut p.name).changed();
                        ui.end_row();
                        ui.label("Order number");
                        changed |= ui.text_edit_singleline(&mut p.order_no).changed();
                        ui.end_row();
                        ui.label("Working grid (mm)");
                        changed |= ui.add(egui::DragValue::new(&mut p.settings.grid_mm).speed(0.5).range(0.5..=20.0)).changed();
                        ui.end_row();
                        ui.label("Snap size (mm)");
                        changed |= ui.add(egui::DragValue::new(&mut p.settings.snap_mm).speed(0.25).range(0.25..=10.0)).changed();
                        ui.end_row();
                        // drawing pen: line weight as the width in mm (0.25 mm × the weight)
                        ui.label("Line width (mm)").on_hover_text("Width of symbol, wire and frame lines; E³ projects draw 0.1 mm");
                        let mut lw = 0.25 * p.settings.line_weight;
                        if ui.add(egui::DragValue::new(&mut lw).speed(0.01).range(0.05..=1.0).max_decimals(2)).changed() {
                            p.settings.line_weight = lw / 0.25;
                            changed = true;
                        }
                        ui.end_row();
                        ui.label("Text width (%)").on_hover_text("Width of the letters of every drawing text: below 100 narrows them, above widens (E³ projects: 94 %)");
                        let mut tw = p.settings.text_width * 100.0;
                        if ui.add(egui::DragValue::new(&mut tw).speed(1.0).range(30.0..=200.0).max_decimals(0)).changed() {
                            p.settings.text_width = tw / 100.0;
                            changed = true;
                        }
                        ui.end_row();
                        ui.label("Active language");
                        ui.horizontal(|ui| {
                            let cur_lang = if p.settings.language.is_empty() { "Default (source)".to_string() } else { p.settings.language.clone() };
                            let langs_set = p.languages();
                            egui::ComboBox::from_id_salt("proj_lang").selected_text(cur_lang).show_ui(ui, |ui| {
                                changed |= ui.selectable_value(&mut p.settings.language, String::new(), "Default (source)").changed();
                                for l in &langs_set {
                                    changed |= ui.selectable_value(&mut p.settings.language, l.clone(), l).changed();
                                }
                            });
                            if ui.button("Translations…").clicked() {
                                self.show_translations = true;
                            }
                        });
                        ui.end_row();
                    });
                    ui.separator();
                    ui.strong("Lists & trees");
                    egui::Grid::new("projp_lists").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                        ui.label("Bill of material layout");
                        ui.horizontal(|ui| {
                            changed |= ui.radio_value(&mut p.settings.bom_layout, BomLayout::PerLocation, "Per article and location").changed();
                            changed |= ui.radio_value(&mut p.settings.bom_layout, BomLayout::Template, "BOM_1 (Pos, No., Article, Description, Manufacturer, Devices)").changed();
                        });
                        ui.end_row();
                        ui.label("Lists per =HLA");
                        changed |= ui
                            .checkbox(&mut p.settings.reports_per_hla, "Parts list and terminal plans per higher-level assignment, after its sheets")
                            .on_hover_text("Takes effect when the reports are regenerated (Tools ▸ Regenerate Reports)")
                            .changed();
                        ui.end_row();
                        // G58: sheets counted per document, list sheet names
                        ui.label("Sheet count");
                        changed |= ui
                            .checkbox(&mut p.settings.doc_paging, "Per document: the frame shows \"3+\" (continued) or \"5-\" (last) and the document's sheets")
                            .on_hover_text("{page} and {pages} in the plot frame count the sheet's document (same kind of document and document number, Sheet Properties). {projpage}/{projpages} always count the project")
                            .changed();
                        ui.end_row();
                        ui.label("List sheet names");
                        ui.horizontal_wrapped(|ui| {
                            for k in [ReportKind::Contents, ReportKind::Bom, ReportKind::Devices, ReportKind::Terminals, ReportKind::Connections, ReportKind::Cables, ReportKind::Pins] {
                                let mut v = p.settings.report_prefixes.get(&k).cloned().unwrap_or_default();
                                let hint = if k == ReportKind::Terminals { format!("{}.", p.settings.terminal_plan_prefix) } else { format!("{}.", k.prefix()) };
                                ui.label(k.title());
                                if ui.add(egui::TextEdit::singleline(&mut v).hint_text(hint).desired_width(42.0)).on_hover_text("Prefix before the page number (B gives B1, B2 …); empty keeps the standard name. Takes effect when the reports are regenerated").changed() {
                                    if v.trim().is_empty() {
                                        p.settings.report_prefixes.remove(&k);
                                    } else {
                                        p.settings.report_prefixes.insert(k, v);
                                    }
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();
                        // G59
                        ui.label("Cross-references");
                        ui.horizontal(|ui| {
                            changed |= ui.radio_value(&mut p.settings.xref_column_only, false, "Sheet, row and column (/1.B7)").changed();
                            changed |= ui.radio_value(&mut p.settings.xref_column_only, true, "Sheet and column (/1.7)").changed();
                        });
                        ui.end_row();
                        // signal references (E³ Sheet References: reference type, Reference Format)
                        ui.label("Signal references");
                        ui.horizontal(|ui| {
                            for t in crate::model::SigRefType::ALL {
                                changed |= ui.radio_value(&mut p.settings.sig_ref_type, t, t.label()).changed();
                            }
                        })
                        .response
                        .on_hover_text("Auto star: an outgoing reference lists every incoming one of its signal. Auto point to point: one partner each, in page order (a pair linked with Connect to stays together).");
                        ui.end_row();
                        ui.label("Reference format");
                        ui.horizontal(|ui| {
                            changed |= ui.add(egui::TextEdit::singleline(&mut p.settings.sig_ref_prefix).desired_width(40.0).hint_text("prefix")).changed();
                            changed |= ui
                                .add(egui::TextEdit::singleline(&mut p.settings.sig_ref_format).desired_width(160.0).hint_text("/{page}.{cell}"))
                                .on_hover_text("Empty: the standard /page.cell. Placeholders: {hla} {loc} {page} {row} {col} {cell}")
                                .changed();
                            changed |= ui.add(egui::TextEdit::singleline(&mut p.settings.sig_ref_suffix).desired_width(40.0).hint_text("suffix")).changed();
                            changed |= ui.checkbox(&mut p.settings.sig_ref_shorten, "Shorten on the same sheet").on_hover_text("A target on the same sheet leaves out structure and page (\".F4\")").changed();
                        });
                        ui.end_row();
                        ui.label("CSV separator");
                        ui.horizontal(|ui| {
                            changed |= ui.radio_value(&mut p.settings.csv_comma, false, "Semicolon ;").changed();
                            changed |= ui.radio_value(&mut p.settings.csv_comma, true, "Comma ,").changed();
                        })
                        .response
                        .on_hover_text("Choose what your spreadsheet program expects: ; in most European locales, , in English ones");
                        ui.end_row();
                        ui.label("Tree layout");
                        ui.horizontal(|ui| {
                            changed |= ui.radio_value(&mut p.settings.tree_layout, TreeLayout::Structure, "Structure folders (= / +)").changed();
                            changed |= ui.radio_value(&mut p.settings.tree_layout, TreeLayout::Flat, "Flat (letter-code folders)").changed();
                        });
                        ui.end_row();
                    });
                    ui.separator();
                    ui.strong("Connection");
                    egui::Grid::new("projp_con").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                        ui.label("Wire numbering");
                        egui::ComboBox::from_id_salt("pnum").selected_text(p.settings.numbering.label()).show_ui(ui, |ui| {
                            for v in WireNumbering::ALL {
                                changed |= ui.selectable_value(&mut p.settings.numbering, v, v.label()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label("Wires show");
                        egui::ComboBox::from_id_salt("pwlab").selected_text(p.settings.wire_label.label()).show_ui(ui, |ui| {
                            for v in WireLabel::ALL {
                                changed |= ui.selectable_value(&mut p.settings.wire_label, v, v.label()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label("Signal name = wire number");
                        changed |= ui
                            .checkbox(&mut p.settings.signal_from_wire, "")
                            .on_hover_text("Signals without a name of their own are named after the wire number of their first connection")
                            .changed();
                        ui.end_row();
                        ui.label("Start value");
                        changed |= ui.add(egui::DragValue::new(&mut p.settings.number_start).range(0..=99999)).changed();
                        ui.end_row();
                        ui.label("Terminals interrupt numbering");
                        changed |= ui.checkbox(&mut p.settings.terminals_interrupt, "").changed();
                        ui.end_row();
                        ui.label("Allow inserting symbol in connection");
                        changed |= ui.checkbox(&mut p.settings.insert_into_wire, "").changed();
                        ui.end_row();
                        ui.label("Reconnect after deleting symbols");
                        changed |= ui.checkbox(&mut p.settings.reconnect_after_delete, "").changed();
                        ui.end_row();
                        ui.label("Allow net loops");
                        changed |= ui.checkbox(&mut p.settings.allow_net_loops, "").changed();
                        ui.end_row();
                        ui.label("Keep clicked wire points (free angle)");
                        changed |= ui.checkbox(&mut p.settings.wire_free_angle, "Shift toggles orthogonal").changed();
                        ui.end_row();
                        ui.label("Continuous connection drawing");
                        changed |= ui.checkbox(&mut p.settings.wire_continuous, "Stay in connection tool after drop").changed();
                        ui.end_row();
                        ui.label("Connect and Wire");
                        ui.horizontal(|ui| {
                            changed |= ui.radio_value(&mut p.settings.use_default_wire, false, "Connect only graphically").changed();
                            changed |= ui.radio_value(&mut p.settings.use_default_wire, true, "Connect and use default wire").changed();
                        });
                        ui.end_row();
                        ui.label("Default wire type");
                        changed |= ui.add(egui::TextEdit::singleline(&mut p.settings.default_wire_type).desired_width(110.0)).changed();
                        ui.end_row();
                    });
                    ui.separator();
                    ui.strong("Placement");
                    egui::Grid::new("projp_plc").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                        ui.label("Separators = + - :");
                        ui.horizontal(|ui| {
                            for s in [&mut p.settings.sep_hla, &mut p.settings.sep_loc, &mut p.settings.sep_dev, &mut p.settings.sep_pin] {
                                changed |= ui.add(egui::TextEdit::singleline(s).desired_width(22.0)).changed();
                            }
                        });
                        ui.end_row();
                        ui.label("Shorten HLA/location against sheet/field");
                        changed |= ui.checkbox(&mut p.settings.shorten_designation, "").changed();
                        ui.end_row();
                        ui.label("Use HLA and location of sheet/field");
                        changed |= ui.checkbox(&mut p.settings.use_sheet_area, "").changed();
                        ui.end_row();
                        ui.label("Rename devices when changing sheet/field =/+");
                        changed |= ui.checkbox(&mut p.settings.rename_with_sheet_area, "").changed();
                        ui.end_row();
                    });
                    ui.separator();
                    ui.strong("Verify (Tools ▸ Verify)");
                    egui::Grid::new("projp_verify").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                        ui.label("Verification level");
                        ui.horizontal(|ui| {
                            for v in VerifyLevel::ALL {
                                changed |= ui.radio_value(&mut p.settings.verify_level, v, v.label()).changed();
                            }
                        })
                        .response.on_hover_text("Release shows errors only, Development errors and warnings, Draft everything (G151)");
                        ui.end_row();
                    });
                    ui.separator();
                    // the texts the plot frame and its cover sheet fill in ({attr:Name})
                    ui.strong("Title block & cover sheet");
                    let names = p.frame_attribute_names();
                    if names.is_empty() {
                        ui.label(egui::RichText::new("The plot frame shows no project attributes.").weak());
                    }
                    egui::Grid::new("projp_attr").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                        for k in names {
                            ui.label(&k);
                            let mut v = p.attributes.get(&k).cloned().unwrap_or_default();
                            let multi = v.contains('\n') || k.contains("notes") || k.contains("address");
                            let typed = if multi {
                                ui.add(egui::TextEdit::multiline(&mut v).desired_rows(2).desired_width(260.0)).changed()
                            } else if crate::datepick::is_date_name(&k) {
                                crate::datepick::date_edit(ui, &mut v, 230.0, "")
                            } else {
                                ui.add(egui::TextEdit::singleline(&mut v).desired_width(260.0)).changed()
                            };
                            if typed {
                                p.attributes.insert(k, v);
                                changed = true;
                            }
                            ui.end_row();
                        }
                    });
                    ui.label(egui::RichText::new("Other attributes, and placing new ones: Sheet Properties ▸ Edit Plot Frame.").weak());
                });
            }
        }
        changed
    }

    pub(crate) fn pin_warning_window(&mut self, ctx: &egui::Context) {
        let Some(warn) = self.pending_pin_warn.clone() else { return };
        let mut open = true;
        let mut answer = None;
        let title = match &warn.action {
            PendingPinAction::ChangeComponent { .. } => "Component Change – Pin Signal Warning",
            PendingPinAction::UpdateFromLibrary => "Update from Library – Pin Signal Warning",
        };
        crate::dialog::Dialog::new(title).open(&mut open).default_width(520.0).resizable(true).show(ctx, |ui| {
            ui.label("The following connected pins will change signal or connection position:");
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                egui::Grid::new("pin_warn_grid").striped(true).num_columns(3).spacing([10.0, 3.0]).show(ui, |ui| {
                    ui.strong("Device");
                    ui.strong("Pin");
                    ui.strong("Impact");
                    ui.end_row();
                    for imp in &warn.impacts {
                        ui.label(&imp.designation);
                        ui.label(&imp.pin_name);
                        ui.label(&imp.detail);
                        ui.end_row();
                    }
                });
            });
            ui.add_space(8.0);
            ui.label("Proceed with this change?");
            answer = crate::dialog::buttons(ui, &[("OK", true), ("Cancel", true)]);
        });
        match (answer, open) {
            (Some(0), _) => {
                self.pending_pin_warn = None;
                match warn.action {
                    PendingPinAction::ChangeComponent { dev_id, name, version } => {
                        self.apply_change_component(dev_id, &name, version);
                    }
                    PendingPinAction::UpdateFromLibrary => {
                        self.apply_update_from_library();
                    }
                }
            }
            (Some(_), _) | (None, false) => {
                self.pending_pin_warn = None;
                self.log("I - Component / library update cancelled; pin connections unchanged");
            }
            _ => {}
        }
    }

    pub(crate) fn terminal_plan_window(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.term_plan_dialog.clone() else { return };
        let mut open = true;
        let mut answer = None;
        let mut available: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for d in self.project.devices.values() {
            if self.project.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false) {
                available.insert(self.project.designation(d));
            }
        }
        crate::dialog::Dialog::new("Insert Terminal Plan").open(&mut open).default_width(380.0).resizable(true).show(ctx, |ui| {
            egui::Grid::new("tp_cfg_grid").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                ui.label("Sheet name prefix:");
                ui.add(egui::TextEdit::singleline(&mut dlg.prefix).hint_text("TP (or empty for plain numbers)").desired_width(120.0));
                ui.end_row();
                ui.label("Start number:");
                ui.add(egui::DragValue::new(&mut dlg.start).range(1..=99999));
                ui.end_row();
                ui.label("Show jumpers:");
                ui.checkbox(&mut dlg.jumpers, "Draw jumper bridges on shared potentials");
                ui.end_row();
            });
            ui.separator();
            ui.checkbox(&mut dlg.all_strips, "Include all terminal strips");
            if !dlg.all_strips {
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    if available.is_empty() {
                        ui.label("No terminal strips in project.");
                    }
                    for s in &available {
                        let mut on = dlg.strips.contains(s);
                        if ui.checkbox(&mut on, s).changed() {
                            if on {
                                dlg.strips.insert(s.clone());
                            } else {
                                dlg.strips.remove(s);
                            }
                        }
                    }
                });
            }
            ui.add_space(8.0);
            let ok_enabled = dlg.all_strips || !dlg.strips.is_empty() || available.is_empty();
            answer = crate::dialog::buttons(ui, &[("OK", ok_enabled), ("Cancel", true)]);
        });
        match (answer, open) {
            (Some(0), _) => {
                self.term_plan_dialog = None;
                self.checkpoint();
                self.project.settings.terminal_plan_prefix = dlg.prefix.trim().to_string();
                self.project.settings.terminal_plan_start = dlg.start.max(1);
                self.project.settings.terminal_plan_jumpers = dlg.jumpers;
                self.project.settings.terminal_plan_strips = if dlg.all_strips {
                    vec![]
                } else {
                    dlg.strips.into_iter().collect()
                };
                self.project.touch();
                self.refresh();
                let existed = self.project.sheets.iter().any(|s| s.report == Some(ReportKind::Terminals));
                let d = std::mem::take(&mut self.derived);
                let first = crate::reports::update_report_sheets(&mut self.project, &d, ReportKind::Terminals);
                self.derived = d;
                if let Some(first) = first {
                    let n = self.project.sheets.iter().filter(|s| s.report == Some(ReportKind::Terminals)).count();
                    self.goto_sheet(first);
                    self.log(format!("I - Terminal List {} as {n} sheet(s)", if existed { "updated" } else { "inserted" }));
                }
            }
            (Some(_), _) | (None, false) => {
                self.term_plan_dialog = None;
            }
            _ => {
                self.term_plan_dialog = Some(dlg);
            }
        }
    }

    /// The project's attribute catalogue: its own definitions (editable) and the built-in ones.
    pub(crate) fn attr_defs_window(&mut self, ctx: &egui::Context) {
        if !self.show_attr_defs {
            return;
        }
        let mut open = true;
        let mut defs = self.project.attr_defs.clone();
        let mut drop = None;
        let mut add = false;
        crate::dialog::Dialog::new("Attribute Definitions").open(&mut open).default_width(760.0).resizable(true).show(ctx, |ui| {
            ui.label("What an attribute holds, its unit, what it can be set on and the values it may take. Verify reports values that don't fit.");
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                egui::Grid::new("attrdefs").striped(true).num_columns(8).show(ui, |ui| {
                    for h in ["Name", "Type", "Unit", "Set on", "Pick list (a, b, c)", "Min", "Max", ""] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for (i, d) in defs.iter_mut().enumerate() {
                        ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(150.0));
                        egui::ComboBox::from_id_salt(("ad_kind", i)).selected_text(d.kind.label()).show_ui(ui, |ui| {
                            for k in AttrKind::ALL {
                                ui.selectable_value(&mut d.kind, k, k.label());
                            }
                        });
                        ui.add(egui::TextEdit::singleline(&mut d.unit).desired_width(40.0));
                        ui.horizontal(|ui| {
                            for o in AttrOwner::ALL {
                                let mut on = d.owners.contains(&o);
                                if ui.checkbox(&mut on, format!("{o:?}")).changed() {
                                    if on {
                                        d.owners.push(o);
                                        d.owners.sort();
                                    } else {
                                        d.owners.retain(|x| *x != o);
                                    }
                                }
                            }
                        });
                        // the text being typed stays as typed (a trailing comma, a lone "-" or
                        // "1.") while the field has focus; the value follows it as it parses
                        let buffered = |ui: &mut egui::Ui, key: (&str, usize), shown: String, enabled: bool, hint: &str, w: f32| -> Option<String> {
                            let id = ui.make_persistent_id(("attrdef_buf", key.0, key.1));
                            crate::dialog::buffered_singleline(ui, id, &shown, w, hint, enabled).1
                        };
                        if let Some(list) = buffered(ui, ("choices", i), d.choices.join(", "), d.kind == AttrKind::Choice, "", 150.0) {
                            d.choices = list.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
                        }
                        let num = matches!(d.kind, AttrKind::Number | AttrKind::Integer);
                        for (k, lim) in [("min", &mut d.min), ("max", &mut d.max)] {
                            if let Some(t) = buffered(ui, (k, i), lim.map(|x| x.to_string()).unwrap_or_default(), num, k, 50.0) {
                                *lim = t.trim().replace(',', ".").parse().ok();
                            }
                        }
                        if ui.small_button("✕").clicked() {
                            drop = Some(i);
                        }
                        ui.end_row();
                    }
                });
                if ui.button("Add definition").clicked() {
                    add = true;
                }
                ui.add_space(6.0);
                ui.collapsing("Built-in definitions", |ui| {
                    egui::Grid::new("attrdefs_builtin").striped(true).num_columns(4).show(ui, |ui| {
                        for d in builtin_attr_defs() {
                            ui.label(&d.name);
                            ui.label(d.kind.label());
                            ui.label(&d.unit);
                            ui.label(&d.description);
                            ui.end_row();
                        }
                    });
                    ui.label(egui::RichText::new("A definition of your own with the same name replaces the built-in one.").small());
                });
            });
        });
        if let Some(i) = drop {
            defs.remove(i);
        }
        if add {
            defs.push(AttrDef { name: format!("Attribute {}", defs.len() + 1), owners: vec![AttrOwner::Device, AttrOwner::Component], ..Default::default() });
        }
        if defs != self.project.attr_defs {
            // one undo step per edit, not per keystroke: a new step once no field has focus
            let typing = ctx.memory(|m| m.focused().is_some());
            let cp_id = egui::Id::unique("attrdefs_edit_cp");
            let open_step = ctx.data(|m| m.get_temp::<bool>(cp_id)).unwrap_or(false);
            if !(typing && open_step) {
                self.checkpoint();
            }
            ctx.data_mut(|m| m.insert_temp(cp_id, typing));
            self.project.attr_defs = defs;
            self.project.touch();
        } else if ctx.memory(|m| m.focused().is_none()) {
            ctx.data_mut(|m| m.insert_temp(egui::Id::unique("attrdefs_edit_cp"), false));
        }
        self.show_attr_defs = open;
    }

    pub(crate) fn checkpoint_translation_edit(&mut self, key: String, lang: String) {
        let field = (key, lang);
        if self.translation_edit.as_ref() != Some(&field) {
            self.checkpoint();
            self.translation_edit = Some(field);
        }
    }

    pub(crate) fn finish_translation_edit(&mut self) {
        self.translation_edit = None;
    }

    pub(crate) fn translations_window(&mut self, ctx: &egui::Context) {
        if !self.show_translations {
            return;
        }
        let mut open = true;
        let mut close_clicked = false;
        crate::dialog::Dialog::new("Project Translations").open(&mut open).default_width(580.0).resizable(true).show(ctx, |ui| {
            let langs_set = self.project.languages();
            ui.horizontal(|ui| {
                ui.label("Active language:");
                let cur_lang = if self.project.settings.language.is_empty() {
                    "Default (source)".to_string()
                } else {
                    self.project.settings.language.clone()
                };
                let mut picked = self.project.settings.language.clone();
                egui::ComboBox::from_id_salt("tr_active_lang").selected_text(cur_lang).show_ui(ui, |ui| {
                    ui.selectable_value(&mut picked, String::new(), "Default (source)");
                    for l in &langs_set {
                        ui.selectable_value(&mut picked, l.clone(), l);
                    }
                });
                if picked != self.project.settings.language {
                    self.finish_translation_edit();
                    self.checkpoint();
                    self.project.settings.language = picked;
                    self.project.touch();
                }
            });
            ui.separator();
            ui.strong("Add or update translation (key or #ID, e.g. 400 or Pump 3)");
            ui.horizontal(|ui| {
                ui.label("Lang:");
                ui.add(egui::TextEdit::singleline(&mut self.tr_draft.0).desired_width(50.0).hint_text("de"));
                ui.label("Key / Source:");
                ui.add(egui::TextEdit::singleline(&mut self.tr_draft.1).desired_width(170.0).hint_text("400 or Conveyor Drive"));
                ui.label("Translated:");
                ui.add(egui::TextEdit::singleline(&mut self.tr_draft.2).desired_width(170.0).hint_text("Förderantrieb"));
                let can_add = !self.tr_draft.0.trim().is_empty() && !self.tr_draft.1.trim().is_empty();
                if ui.add_enabled(can_add, egui::Button::new("Add / Update")).clicked() {
                    self.finish_translation_edit();
                    self.checkpoint();
                    let lang = self.tr_draft.0.trim().to_string();
                    let src = self.tr_draft.1.clone();
                    let dst = self.tr_draft.2.clone();
                    self.project.translations.entry(src).or_default().insert(lang, dst);
                    self.tr_draft.1.clear();
                    self.tr_draft.2.clear();
                    self.project.touch();
                }
            });
            ui.separator();
            let mut remove_entry: Option<(String, String)> = None;
            egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                if self.project.translations.is_empty() {
                    ui.weak("No translation entries defined yet.");
                } else {
                    egui::Grid::new("tr_table_grid").striped(true).num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                        ui.strong("Key / Source");
                        ui.strong("Lang");
                        ui.strong("Translation");
                        ui.strong("");
                        ui.end_row();
                        let keys: Vec<String> = self.project.translations.keys().cloned().collect();
                        for key in keys {
                            let langs: Vec<String> = self.project.translations.get(&key).map(|m| m.keys().cloned().collect()).unwrap_or_default();
                            for lang in langs {
                                ui.label(&key);
                                ui.label(&lang);
                                if let Some(mut v) = self.project.translations.get(&key).and_then(|m| m.get(&lang)).cloned() {
                                    let response = ui.add(egui::TextEdit::singleline(&mut v).desired_width(200.0));
                                    if response.changed() {
                                        self.checkpoint_translation_edit(key.clone(), lang.clone());
                                        if let Some(val) = self.project.translations.get_mut(&key).and_then(|m| m.get_mut(&lang)) {
                                            *val = v;
                                            self.project.touch();
                                        }
                                    }
                                    if response.lost_focus() {
                                        self.finish_translation_edit();
                                    }
                                }
                                if ui.small_button("×").clicked() {
                                    remove_entry = Some((key.clone(), lang.clone()));
                                }
                                ui.end_row();
                            }
                        }
                    });
                }
            });
            if let Some((key, lang)) = remove_entry {
                self.finish_translation_edit();
                self.checkpoint();
                if let Some(m) = self.project.translations.get_mut(&key) {
                    m.remove(&lang);
                    if m.is_empty() {
                        self.project.translations.remove(&key);
                    }
                }
                let still_has_lang = self.project.translations.values().any(|m| m.contains_key(&lang));
                if !still_has_lang && self.project.settings.language == lang {
                    self.project.settings.language.clear();
                }
                self.project.touch();
            }
            ui.add_space(6.0);
            if crate::dialog::buttons(ui, &[("Close", true)]) == Some(0) {
                close_clicked = true;
            }
        });
        self.show_translations = open && !close_clicked;
        if !self.show_translations {
            self.finish_translation_edit();
        }
    }

    /// Open "Save Components to Library": every component of the project, new and changed
    /// ones picked.
    pub(crate) fn open_lib_export(&mut self) {
        let mut d = LibExportDialog { this_sheet: false, frames: true, rows: vec![] };
        d.refresh(&self.project, &self.lib, self.cur_sheet);
        self.lib_export = Some(d);
    }

    pub(crate) fn lib_export_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.lib_export.take() else { return };
        let mut open = true;
        let mut answer = None;
        crate::dialog::Dialog::new("Save Components to Library").open(&mut open).default_width(640.0).resizable(true).show(ctx, |ui| {
            ui.label("Copies the project's components, with the symbols they draw with, into the component database so other projects can use them.");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let mut changed = ui.radio_value(&mut d.this_sheet, false, "Whole project").changed();
                changed |= ui.radio_value(&mut d.this_sheet, true, "This sheet only").changed();
                if changed {
                    d.refresh(&self.project, &self.lib, self.cur_sheet);
                }
                ui.separator();
                ui.checkbox(&mut d.frames, "Plot frames too");
            });
            ui.horizontal(|ui| {
                if ui.small_button("Pick new").clicked() {
                    d.rows.iter_mut().for_each(|r| r.1 = r.0.state == LibState::New);
                }
                if ui.small_button("Pick all").clicked() {
                    d.rows.iter_mut().for_each(|r| r.1 = r.0.state != LibState::Same);
                }
                if ui.small_button("Pick none").clicked() {
                    d.rows.iter_mut().for_each(|r| r.1 = false);
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("lib_export_rows").striped(true).num_columns(5).show(ui, |ui| {
                    for h in ["", "Component", "Description", "Devices", "In the library"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for (r, on) in d.rows.iter_mut() {
                        ui.add_enabled(r.state != LibState::Same, egui::Checkbox::without_text(on));
                        ui.label(format!("{} v{}", r.name, r.version));
                        ui.label(&r.description);
                        ui.label(r.devices.to_string());
                        let (txt, col) = match r.state {
                            LibState::New => ("new", egui::Color32::from_rgb(0, 130, 0)),
                            LibState::Same => ("already there", ui.visuals().weak_text_color()),
                            LibState::Differs => ("differs: saving replaces it", egui::Color32::from_rgb(190, 90, 0)),
                        };
                        let t = if r.symbols_differ && r.state != LibState::Same { format!("{txt}; its symbols differ too") } else { txt.to_string() };
                        ui.colored_label(col, t);
                        ui.end_row();
                    }
                });
            });
            ui.separator();
            let n = d.rows.iter().filter(|r| r.1).count();
            ui.label(format!("{n} of {} components picked", d.rows.len()));
            answer = crate::dialog::buttons(ui, &[("Save to Library", n > 0 || d.frames), ("Cancel", true)]);
        });
        match answer {
            Some(0) => {
                let picked: Vec<(String, u32)> = d.rows.iter().filter(|r| r.1).map(|r| (r.0.name.clone(), r.0.version)).collect();
                let done = self.project.save_to_library(&mut self.lib, &picked, d.frames);
                self.log(format!(
                    "I - Library: {} components added, {} replaced, {} symbols and {} plot frames saved",
                    done.components, done.replaced, done.symbols, done.frames
                ));
                if done != LibExportDone::default() {
                    self.save_library();
                }
            }
            Some(_) => {}
            None if open => self.lib_export = Some(d),
            None => {}
        }
    }
}

/// State of the "Save Components to Library" window.
pub(crate) struct LibExportDialog {
    pub this_sheet: bool,
    pub frames: bool,
    /// the components and whether each is picked
    pub rows: Vec<(LibExportRow, bool)>,
}

impl LibExportDialog {
    fn refresh(&mut self, p: &Project, lib: &Library, sheet: Id) {
        let rows = p.library_export_rows(lib, if self.this_sheet { Some(sheet) } else { None });
        self.rows = rows.into_iter().map(|r| {
            let on = r.state == LibState::New;
            (r, on)
        }).collect();
    }
}

/// State of the "Make Assembly" window.
pub(crate) struct MakeAsmDialog {
    /// the devices to group
    pub members: Vec<Id>,
    /// the device that becomes the assembly; None: a new device
    pub head: Option<Id>,
    pub name: String,
    pub part_number: String,
    pub supplier: String,
    pub description: String,
    /// the parts come with the assembly (off the bill of material)
    pub supplied: bool,
    /// the parts are named after the assembly and take its =HLA +location
    pub follow: bool,
}

impl MakeAsmDialog {
    pub fn new(members: Vec<Id>, head: Option<Id>) -> Self {
        MakeAsmDialog { members, head, name: String::new(), part_number: String::new(), supplier: String::new(), description: String::new(), supplied: true, follow: true }
    }
}

impl App {
    pub(crate) fn strip_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.strip_edit.take() else { return };
        let mut open = true;
        let mut answer = None;
        let n = self.project.devices.values().filter(|d| d.parent == Some(st.id)).count();
        crate::dialog::Dialog::new("Strip Properties").open(&mut open).default_width(420.0).show(ctx, |ui| {
            ui.label(format!("Terminal strip with {n} terminals. Renaming or moving it renames or moves every terminal."));
            ui.add_space(4.0);
            egui::Grid::new("strip_props").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                let sep = &self.project.settings;
                for (label, v) in [(format!("Name ({})", sep.sep_dev), &mut st.name), (format!("Assignment ({})", sep.sep_hla), &mut st.hla), (format!("Location ({})", sep.sep_loc), &mut st.loc)] {
                    ui.label(label);
                    ui.text_edit_singleline(v);
                    ui.end_row();
                }
                ui.label("Strip article number");
                ui.text_edit_singleline(&mut st.part_number).on_hover_text("The strip's own part (rail, end plates, marker carrier): one line of the bill of material. Empty: only the terminals are listed.");
                ui.end_row();
                ui.label("Manufacturer");
                ui.text_edit_singleline(&mut st.supplier);
                ui.end_row();
                ui.label("Description");
                ui.text_edit_singleline(&mut st.description);
                ui.end_row();
            });
            answer = crate::dialog::buttons(ui, &[("OK", !st.name.trim().is_empty()), ("Cancel", true)]);
        });
        match answer {
            Some(0) => {
                let Some(old) = self.project.strips.get(&st.id).cloned() else { return };
                self.checkpoint();
                let (name, hla, loc) = (st.name.trim().to_string(), st.hla.trim().to_string(), st.loc.trim().to_string());
                let taken = (name.as_str(), hla.as_str(), loc.as_str()) != (old.name.as_str(), old.hla.as_str(), old.loc.as_str()) && self.project.strip_at(&name, &hla, &loc).is_some();
                if taken || !self.project.rename_strip(st.id, &name, &hla, &loc) {
                    self.log(format!("W - A strip {name} is already there: its terminals were not moved"));
                }
                if let Some(s) = self.project.strips.get_mut(&st.id) {
                    s.part_number = st.part_number.trim().to_string();
                    s.supplier = st.supplier.trim().to_string();
                    s.description = st.description.trim().to_string();
                }
                self.project.touch();
            }
            Some(_) => {}
            None if open => self.strip_edit = Some(st),
            None => {}
        }
    }

    pub(crate) fn make_asm_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.make_asm.take() else { return };
        let mut open = true;
        let mut answer = None;
        crate::dialog::Dialog::new("Make Assembly").open(&mut open).default_width(480.0).show(ctx, |ui| {
            ui.label("Groups the devices under one assembly: in the Devices tree they open under it, and parts that come with it leave the bill of material.");
            ui.add_space(4.0);
            ui.strong("Assembly");
            let sep = self.project.settings.sep_dev.clone();
            for &m in &d.members {
                let Some(dev) = self.project.devices.get(&m) else { continue };
                let c = self.project.device_comp(dev).map(|c| format!("  {}  {}", c.part_number, c.description)).unwrap_or_default();
                ui.radio_value(&mut d.head, Some(m), format!("{sep}{}{c}", dev.name));
            }
            ui.radio_value(&mut d.head, None, "A new device for the assembly:");
            ui.add_enabled_ui(d.head.is_none(), |ui| {
                egui::Grid::new("asm_new").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut d.name);
                    ui.end_row();
                    ui.label("Article number");
                    ui.text_edit_singleline(&mut d.part_number);
                    ui.end_row();
                    ui.label("Manufacturer");
                    ui.text_edit_singleline(&mut d.supplier);
                    ui.end_row();
                    ui.label("Description");
                    ui.text_edit_singleline(&mut d.description);
                    ui.end_row();
                });
            });
            ui.separator();
            ui.checkbox(&mut d.supplied, "The parts come with the assembly (leave them out of the bill of material)");
            ui.checkbox(&mut d.follow, "Name the parts after the assembly (Q1.F11) and give them its =HLA +location");
            let parts = d.members.iter().filter(|&&m| Some(m) != d.head).count();
            let ok = parts > 0 && (d.head.is_some() || !d.name.trim().is_empty());
            answer = crate::dialog::buttons(ui, &[("Make Assembly", ok), ("Cancel", true)]);
        });
        match answer {
            Some(0) => {
                self.checkpoint();
                let head = match d.head {
                    Some(h) => AsmHead::Device(h),
                    None => AsmHead::New { name: d.name.trim().to_string(), part_number: d.part_number.trim().to_string(), supplier: d.supplier.trim().to_string(), description: d.description.trim().to_string() },
                };
                let parts: Vec<Id> = d.members.iter().copied().filter(|&m| Some(m) != d.head).collect();
                if let Some(h) = self.project.make_assembly(head, &parts, d.supplied, d.follow) {
                    let name = self.project.devices.get(&h).map(|x| x.name.clone()).unwrap_or_default();
                    self.log(format!("I - Assembly {name}: {} parts grouped under it (Devices tree: right-click it to save it to the library)", parts.len()));
                    self.dev_sel = [h].into_iter().collect();
                    self.reveal_dev = Some(h);
                }
            }
            Some(_) => {}
            None if open => self.make_asm = Some(d),
            None => {}
        }
    }
}

/// The input for an attribute's value, by its definition: a pick list, a tick box, or text with
/// the unit after it (shown red with the reason when the value doesn't fit). True when changed.
pub(crate) fn attr_value_ui(ui: &mut egui::Ui, def: Option<&AttrDef>, v: &mut String, width: f32) -> bool {
    let Some(def) = def else {
        return ui.add(egui::TextEdit::singleline(v).hint_text("<no entry>").desired_width(width)).changed();
    };
    let mut changed = false;
    ui.horizontal(|ui| match def.kind {
        AttrKind::Choice if !def.choices.is_empty() => {
            egui::ComboBox::from_id_salt(ui.next_auto_id()).selected_text(if v.is_empty() { "<no entry>" } else { v.as_str() }).width(width).show_ui(ui, |ui| {
                changed |= ui.selectable_value(v, String::new(), "<no entry>").changed();
                for c in &def.choices {
                    changed |= ui.selectable_value(v, c.clone(), c).changed();
                }
            });
        }
        AttrKind::YesNo => {
            let mut on = matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "yes" | "true" | "y");
            if ui.checkbox(&mut on, "").changed() {
                *v = if on { "1".into() } else { "0".into() };
                changed = true;
            }
        }
        _ => {
            let bad = def.check(v).err();
            let mut te = egui::TextEdit::singleline(v).hint_text("<no entry>").desired_width(width - if def.unit.is_empty() { 0.0 } else { 34.0 });
            if bad.is_some() {
                te = te.text_color(egui::Color32::from_rgb(200, 40, 40));
            }
            let r = ui.add(te);
            changed |= r.changed();
            if !def.unit.is_empty() {
                ui.label(&def.unit);
            }
            if let Some(b) = bad {
                r.on_hover_text(b);
            } else if !def.description.is_empty() {
                r.on_hover_text(&def.description);
            }
        }
    });
    changed
}

impl App {
    /// Ctrl+K Command Palette: quick fuzzy search for tools, themes, paper modes, sheets, and devices.
    pub(crate) fn cmd_palette_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_cmd_palette {
            return;
        }
        #[derive(Clone)]
        enum Act {
            ToolSelect,
            ToolWire,
            ToolBatch,
            ToolText,
            ToolField,
            RefTo,
            RefFrom,
            WireNum,
            SignalNum,
            Verify,
            RefreshReports,
            Align(crate::model::AlignMode),
            FocusDrawing,
            ExportPdf,
            Theme(crate::theme::UiTheme),
            Paper(crate::theme::PaperMode),
            Sheet(Id),
            Device(Id, Option<Id>, Option<[f32; 2]>),
        }
        let mut entries: Vec<(String, String, Act)> = vec![
            ("Tool · Select / Move".into(), "Esc".into(), Act::ToolSelect),
            ("Tool · Insert Connection (Wire)".into(), "C".into(), Act::ToolWire),
            ("Tool · Batch Connection".into(), "B".into(), Act::ToolBatch),
            ("Tool · Insert Text".into(), "T".into(), Act::ToolText),
            ("Tool · Insert Location Field".into(), "Field".into(), Act::ToolField),
            ("Tool · Signal Reference TO (Outgoing)".into(), "SIG-OUT".into(), Act::RefTo),
            ("Tool · Signal Reference FROM (Incoming)".into(), "SIG-IN".into(), Act::RefFrom),
            ("Numbering · Wire Numbering Options".into(), "Wire No.".into(), Act::WireNum),
            ("Numbering · Signal Numbering Options".into(), "Signal No.".into(), Act::SignalNum),
            ("Tools · Verify Project".into(), "Verify".into(), Act::Verify),
            ("Tools · Refresh All Reports".into(), "Reports".into(), Act::RefreshReports),
            ("Format · Align Left".into(), "Align".into(), Act::Align(crate::model::AlignMode::Left)),
            ("Format · Align Center".into(), "Align".into(), Act::Align(crate::model::AlignMode::CenterH)),
            ("Format · Align Right".into(), "Align".into(), Act::Align(crate::model::AlignMode::Right)),
            ("Format · Align Top".into(), "Align".into(), Act::Align(crate::model::AlignMode::Top)),
            ("Format · Align Middle".into(), "Align".into(), Act::Align(crate::model::AlignMode::MiddleV)),
            ("Format · Align Bottom".into(), "Align".into(), Act::Align(crate::model::AlignMode::Bottom)),
            ("Format · Distribute Horizontally".into(), "Align".into(), Act::Align(crate::model::AlignMode::DistributeH)),
            ("Format · Distribute Vertically".into(), "Align".into(), Act::Align(crate::model::AlignMode::DistributeV)),
            ("View · Focus on the Drawing".into(), "Ctrl+Shift+F".into(), Act::FocusDrawing),
            ("File · Export PDF…".into(), "PDF".into(), Act::ExportPdf),
        ];
        for t in crate::theme::UiTheme::ALL {
            entries.push((format!("Theme · {}", t.label()), "Theme".into(), Act::Theme(t)));
        }
        for pm in crate::theme::PaperMode::ALL {
            entries.push((format!("Paper · {} Sheet", pm.label()), "Paper".into(), Act::Paper(pm)));
        }
        for s in &self.project.sheets {
            entries.push((format!("Sheet · {} {}", s.name, s.title), format!("Sheet {}", s.name), Act::Sheet(s.id)));
        }
        let mut devs: Vec<(String, Id, Option<Id>, Option<[f32; 2]>)> = self
            .project
            .devices
            .values()
            .map(|d| {
                let first = self.project.device_gates(d.id).into_iter().find(|g| g.sheet.is_some());
                (self.project.designation(d), d.id, first.and_then(|g| g.sheet), first.map(|g| [g.x, g.y]))
            })
            .collect();
        devs.sort_by(|a, b| a.0.cmp(&b.0));
        for (tag, did, sh, pos) in devs {
            entries.push((format!("Device · {tag}"), "Jump".into(), Act::Device(did, sh, pos)));
        }

        let mut open = self.show_cmd_palette;
        let mut chosen: Option<Act> = None;
        let pal = self.palette();
        crate::dialog::Dialog::new("Command Palette (Ctrl+K)")
            .open(&mut open)
            .default_width(480.0)
            .show(ctx, |ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.cmd_palette_query)
                        .hint_text("Type a command, theme, sheet, or device (-K1, Wire, Verify)…")
                        .desired_width(ui.available_width()),
                );
                if !r.has_focus() {
                    r.request_focus();
                }
                ui.add_space(4.0);
                let q = self.cmd_palette_query.trim().to_lowercase();
                let filtered: Vec<&(String, String, Act)> = entries
                    .iter()
                    .filter(|(lbl, hint, _)| q.is_empty() || lbl.to_lowercase().contains(&q) || hint.to_lowercase().contains(&q))
                    .take(18)
                    .collect();
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if let Some(first) = filtered.first() {
                        chosen = Some(first.2.clone());
                    }
                }
                egui::ScrollArea::vertical().id_salt("cmd_pal_scroll").max_height(300.0).show(ui, |ui| {
                    if filtered.is_empty() {
                        ui.label(egui::RichText::new("No matching commands or objects.").color(pal.muted));
                    }
                    for (lbl, hint, act) in filtered {
                        let row = ui.horizontal(|ui| {
                            let btn = ui.add(egui::Button::new(lbl).frame(false));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new(hint).monospace().small().color(pal.muted));
                            });
                            btn.clicked()
                        });
                        if row.inner {
                            chosen = Some(act.clone());
                        }
                    }
                });
            });
        self.show_cmd_palette = open;
        if let Some(act) = chosen {
            self.show_cmd_palette = false;
            match act {
                Act::ToolSelect => {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::Select;
                }
                Act::ToolWire => {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::Wire(vec![]);
                }
                Act::ToolBatch => {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::BatchWire { start: None, pins: vec![], pts: vec![] };
                }
                Act::ToolText => {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::Text;
                }
                Act::ToolField => {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.tool = Tool::Field { start: None };
                }
                Act::RefTo => {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.start_place_comp("SIG-OUT", 1);
                }
                Act::RefFrom => {
                    self.ribbon_panel = RibbonPanel::Auto;
                    self.start_place_comp("SIG-IN", 1);
                }
                Act::WireNum => self.ribbon_panel = RibbonPanel::WireNum,
                Act::SignalNum => self.ribbon_panel = RibbonPanel::SignalNum,
                Act::Verify => self.run_check(),
                Act::RefreshReports => self.regenerate_reports(true),
                Act::Align(m) => self.align_selected(m),
                Act::FocusDrawing => self.toggle_focus_drawing(),
                Act::ExportPdf => self.export_pdf(),
                Act::Theme(t) => self.set_theme(ctx, t),
                Act::Paper(pm) => self.set_paper(pm),
                Act::Sheet(id) => self.goto_sheet(id),
                Act::Device(did, sh, pos) => {
                    if let Some(sid) = sh {
                        self.goto_sheet(sid);
                        self.center_on = pos;
                    }
                    if let Some(g) = self.project.device_gates(did).into_iter().find(|g| g.sheet.is_some()) {
                        self.sel = Some(Sel::Gate(g.id));
                    }
                    self.right_dock_mode = RightDockMode::Inspector;
                }
            }
        }
    }
}


/// The rows of the Sheet Properties attribute grid in a fixed order: the standard sheet
/// attributes in their own order, then those the sheet's frame shows, then any other stored
/// ones in the order stored. A row keeps
/// its place whether or not it holds a value, so typing in it never moves it.
pub(crate) fn sheet_attr_rows(stored: &[SheetAttr], frame_names: &[String]) -> Vec<SheetAttr> {
    let mut names: Vec<String> = crate::model::SHEET_ATTR_NAMES.iter().map(|n| n.to_string()).collect();
    for n in frame_names.iter().chain(stored.iter().map(|a| &a.name)) {
        if !names.contains(n) {
            names.push(n.clone());
        }
    }
    names
        .into_iter()
        .map(|n| stored.iter().find(|a| a.name == n).cloned().unwrap_or(SheetAttr { name: n, ..Default::default() }))
        .collect()
}
