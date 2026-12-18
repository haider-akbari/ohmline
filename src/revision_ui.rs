//! Add-ons → Revision Management: release dialogs, free comparison and the status window.

use crate::app::App;
use crate::model::*;
use crate::revision::{compare, ChangeCat, ReleaseInput, ReleaseKind};
use eframe::egui;

impl App {
    pub(crate) fn open_release(&mut self, kind: ReleaseKind) {
        if kind == ReleaseKind::Modification && self.project.revisions.is_empty() {
            self.log("W - A modification release needs an earlier project release (Revision Management → Project Release)");
            return;
        }
        let user = self.project.sheet(self.cur_sheet).map(|s| s.drawn_by.clone()).unwrap_or_default();
        let a = |k: &str| self.project.attributes.get(k).cloned().unwrap_or_default();
        // the index is the user's: offered from the last release, typed over as they like
        let input = ReleaseInput { index: self.project.suggest_index(kind), date: today(), text: String::new(), user, checked: a("Checked by"), approved: a("Approved by") };
        self.rev_dialog = Some((kind, input));
    }

    /// Free comparison: list what changed since the last release, without releasing.
    pub(crate) fn free_comparison(&mut self) {
        let Some(last) = self.project.last_release() else {
            self.log("W - Nothing to compare with yet: make a project release first");
            return;
        };
        let idx = last.index();
        let all = compare(&self.project, &last.snapshot);
        let changes = self.project.listed_changes(&all);
        let hidden = all.len() - changes.len();
        let note = if hidden > 0 { format!(" ({hidden} more of kinds not listed)") } else { String::new() };
        self.log(format!("I - Free comparison with release {idx}: {} change(s){note}", changes.len()));
        for c in changes.iter().take(200) {
            let sheet = if c.sheet_name.is_empty() { String::new() } else { format!("sheet {}: ", c.sheet_name) };
            self.log(format!("    {sheet}{} – {}", c.object, c.what));
        }
    }

    /// Delete Modification Information: change marks and modification releases go; the project
    /// is back at its last project release.
    pub(crate) fn delete_change_marks(&mut self) {
        self.checkpoint();
        let (marks, revs) = self.project.delete_modification_info();
        self.refresh_change_lists();
        let idx = self.project.last_release().map(|r| r.index()).unwrap_or_else(|| "–".into());
        self.log(format!("I - Modification information deleted: {marks} change mark(s), {revs} modification release(s) removed; index is {idx}"));
    }

    /// Clear All Releases: every release and change mark goes (asked first).
    pub(crate) fn clear_all_releases(&mut self) {
        self.checkpoint();
        let n = self.project.clear_releases();
        // the Modification list sheets went with the releases
        let ids: Vec<Id> = self.project.sheets.iter().map(|s| s.id).collect();
        self.open_sheets.retain(|x| ids.contains(x));
        self.ensure_sheet();
        self.log(format!("I - All releases cleared ({n} release(s) removed); revision history reset"));
    }

    /// A tick per kind of change: ticked kinds are listed in the Modification list, get change
    /// marks and show in the comparisons. Returns true when the choice changed.
    pub(crate) fn change_category_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            if ui.small_button("All").clicked() && !self.project.settings.rev_hidden.is_empty() {
                self.checkpoint();
                self.project.settings.rev_hidden.clear();
                changed = true;
            }
            if ui.small_button("None").clicked() && self.project.settings.rev_hidden.len() != ChangeCat::ALL.len() {
                self.checkpoint();
                self.project.settings.rev_hidden = ChangeCat::ALL.into_iter().collect();
                changed = true;
            }
        });
        for c in ChangeCat::ALL {
            let mut on = !self.project.settings.rev_hidden.contains(&c);
            if ui.checkbox(&mut on, c.label()).changed() {
                self.checkpoint();
                if on {
                    self.project.settings.rev_hidden.remove(&c);
                } else {
                    self.project.settings.rev_hidden.insert(c);
                }
                changed = true;
            }
        }
        if changed {
            self.project.touch();
            self.refresh_change_lists();
        }
        changed
    }

    /// What changed since the last release, compared once per project state (the menu asks on
    /// every frame it is open, the release dialog on every frame it shows).
    pub(crate) fn pending_changes(&self, ctx: &egui::Context) -> std::sync::Arc<Vec<crate::revision::Change>> {
        let key = egui::Id::unique("release_pending");
        let state = (self.project.rev, self.project.revisions.len());
        match ctx.data(|d| d.get_temp::<((u64, usize), std::sync::Arc<Vec<crate::revision::Change>>)>(key)) {
            Some((s, v)) if s == state => v,
            _ => {
                let v = std::sync::Arc::new(self.project.changes_since_release());
                ctx.data_mut(|d| d.insert_temp(key, (state, v.clone())));
                v
            }
        }
    }

    /// Whether modification releases cloud the changed objects on the schematics, and whether
    /// a new round keeps the clouds of the earlier ones.
    pub(crate) fn rev_clouds_ui(&mut self, ui: &mut egui::Ui) {
        let mut on = self.project.settings.rev_clouds;
        if ui
            .checkbox(&mut on, "Revision clouds on schematics")
            .on_hover_text("Off: changed sheets are marked only by the release in their title block")
            .changed()
        {
            self.checkpoint();
            self.project.settings.rev_clouds = on;
            self.project.touch();
        }
        let mut keep = self.project.settings.rev_keep_clouds;
        if ui
            .add_enabled(self.project.settings.rev_clouds, egui::Checkbox::new(&mut keep, "Keep clouds of earlier modification releases"))
            .on_hover_text("On: a new modification release adds its clouds beside those of the earlier ones (each with its own index) until the next project release or Delete Modification Information. Off: its clouds replace them.")
            .changed()
        {
            self.checkpoint();
            self.project.settings.rev_keep_clouds = keep;
            self.project.touch();
        }
    }

    /// Rebuild the Modification list sheets after the releases changed.
    fn refresh_change_lists(&mut self) {
        if self.project.sheets.iter().any(|s| s.report == Some(ReportKind::Changes)) {
            self.refresh();
            let d = std::mem::take(&mut self.derived);
            crate::reports::update_report_sheets(&mut self.project, &d, ReportKind::Changes);
            self.derived = d;
        }
    }

    pub(crate) fn revision_windows(&mut self, ctx: &egui::Context) {
        if let Some((kind, mut input)) = self.rev_dialog.clone() {
            let mut open = true;
            let mut go = false;
            let refusal = self.project.release_refusal(kind, &input.index);
            let mut listed_n = 0usize;
            let mut all_changes_n = 0usize;
            // L7: compared only for a modification release, and once per project state
            let pending: Vec<crate::revision::Change> = if kind == ReleaseKind::Modification { (*self.pending_changes(ctx)).clone() } else { vec![] };
            let title = if kind == ReleaseKind::Project { "Project Release" } else { "Modification Release" };
            crate::dialog::Dialog::new(title).open(&mut open).resizable(true).default_width(520.0).show(ctx, |ui| {
                egui::Grid::new("relg").num_columns(2).show(ui, |ui| {
                    ui.label("Index");
                    ui.add(egui::TextEdit::singleline(&mut input.index).desired_width(90.0)).on_hover_text("The release's index code, e.g. P01, C01, A or 1.1. Offered from the last release; type any other.");
                    ui.end_row();
                    if let Some(last) = self.project.last_release() {
                        ui.label("Last release");
                        ui.label(egui::RichText::new(format!("{} ({})", last.index(), last.date)).weak());
                        ui.end_row();
                    }
                    ui.label("Modification text");
                    ui.text_edit_singleline(&mut input.text);
                    ui.end_row();
                    ui.label("Name");
                    ui.text_edit_singleline(&mut input.user);
                    ui.end_row();
                    ui.label("Checked by");
                    ui.text_edit_singleline(&mut input.checked);
                    ui.end_row();
                    ui.label("Approved by");
                    ui.text_edit_singleline(&mut input.approved);
                    ui.end_row();
                    ui.label("Date");
                    crate::datepick::date_edit(ui, &mut input.date, 90.0, "today");
                    ui.end_row();
                });
                ui.separator();
                match kind {
                    ReleaseKind::Project => {
                        ui.label("The project gets a new version. All change marks are removed, the release is entered in the title block of every sheet and the state is archived for later comparison.");
                    }
                    ReleaseKind::Modification => {
                        all_changes_n = pending.len();
                        let all_n = all_changes_n;
                        let pending: Vec<&crate::revision::Change> = self.project.listed_changes(&pending);
                        listed_n = pending.len();
                        let mut sheets: Vec<&str> = pending.iter().filter(|c| c.sheet.is_some()).map(|c| c.sheet_name.as_str()).collect();
                        sheets.sort();
                        sheets.dedup();
                        ui.label(format!(
                            "{} listed change(s) since the last release, on sheet(s) {}. Changed objects get revision clouds (if ticked below), the release is entered in the title block of these sheets and listed in the Modification list.",
                            pending.len(),
                            if sheets.is_empty() { "–".to_string() } else { sheets.join(", ") }
                        ));
                        if all_n > pending.len() {
                            ui.label(egui::RichText::new(format!("{} further change(s) of kinds not listed are archived but not marked or listed.", all_n - pending.len())).weak());
                        }
                        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                            egui::Grid::new("pend").striped(true).show(ui, |ui| {
                                for c in pending.iter().take(300) {
                                    ui.label(&c.sheet_name);
                                    ui.label(&c.object);
                                    ui.label(&c.what);
                                    ui.end_row();
                                }
                            });
                        });
                    }
                }
                self.rev_clouds_ui(ui);
                ui.collapsing("Kinds of change to list", |ui| {
                    self.change_category_ui(ui);
                });
                ui.separator();
                // a modification release with nothing changed at all would archive nothing
                // (changes of kinds not listed do get archived: documented on no sheet)
                let empty = kind == ReleaseKind::Modification && listed_n == 0 && all_changes_n == 0;
                let why = refusal.clone().or_else(|| empty.then(|| "No change since the last release: nothing to release".to_string()));
                if let Some(w) = &why {
                    ui.colored_label(ui.visuals().warn_fg_color, w);
                }
                let label = format!("Release as {}", input.index.trim());
                if ui.add_enabled(why.is_none(), egui::Button::new(label)).clicked() {
                    go = true;
                }
            });
            if let (true, Some(e)) = (go, self.project.release_refusal(kind, &input.index)) {
                self.log(format!("E - {e}"));
                self.rev_dialog = Some((kind, input));
            } else if go {
                self.checkpoint();
                let (idx, n) = self.project.release_as(kind, &input).expect("checked just before");
                // the modification list follows the releases
                if kind == ReleaseKind::Modification || self.project.sheets.iter().any(|s| s.report == Some(ReportKind::Changes)) {
                    self.refresh();
                    let d = std::mem::take(&mut self.derived);
                    crate::reports::update_report_sheets(&mut self.project, &d, ReportKind::Changes);
                    self.derived = d;
                }
                self.log(format!("I - {} {idx} released ({n} change(s) documented)", if kind == ReleaseKind::Project { "Project" } else { "Modification" }));
                self.rev_dialog = None;
            } else if !open {
                self.rev_dialog = None;
            } else {
                self.rev_dialog = Some((kind, input));
            }
        }
        if self.rev_clear_confirm {
            let mut open = true;
            let mut go = false;
            let mut cancel = false;
            crate::dialog::Dialog::new("Clear All Releases").open(&mut open).show(ctx, |ui| {
                ui.label(format!(
                    "Remove all {} release(s) and change marks? The title blocks lose their revision rows and the Modification list sheets are deleted. (Undo restores them.)",
                    self.project.revisions.len()
                ));
                ui.horizontal(|ui| {
                    if ui.button("Clear all").clicked() {
                        go = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
            if cancel {
                open = false;
            }
            if go {
                self.clear_all_releases();
                open = false;
            }
            self.rev_clear_confirm = open;
        }
        if self.show_rev_status {
            let mut open = true;
            let mut jump = None;
            crate::dialog::Dialog::new("Revision Management – Status").open(&mut open).resizable(true).default_size([620.0, 360.0]).show(ctx, |ui| {
                if self.project.revisions.is_empty() {
                    ui.label("No release yet. Add-ons → Revision Management → Project Release archives the current state.");
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("revst").striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
                        for h in ["Index", "Kind", "Date", "Name", "Text", "Sheets", "Changes"] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for r in self.project.revisions.iter().rev() {
                            ui.label(r.index());
                            ui.label(if r.kind == ReleaseKind::Project { "Project release" } else { "Modification" });
                            ui.label(&r.date);
                            ui.label(&r.user);
                            ui.label(&r.text);
                            let names: Vec<String> = if r.kind == ReleaseKind::Project {
                                vec!["all".into()]
                            } else {
                                r.sheets.iter().filter_map(|s| self.project.sheet(*s)).map(|s| s.name.clone()).collect()
                            };
                            ui.label(names.join(", "));
                            ui.label(self.project.listed_changes(&r.changes).len().to_string());
                            ui.end_row();
                        }
                    });
                    if !self.project.change_marks.is_empty() {
                        ui.separator();
                        ui.strong(format!("{} change mark(s) on the sheets", self.project.change_marks.len()));
                        for m in &self.project.change_marks {
                            let sname = self.project.sheet(m.sheet).map(|s| s.name.clone()).unwrap_or_default();
                            let sf = self.project.sheet_frame(m.sheet);
                            if ui.link(format!("{} on sheet {} at {}{}", m.index, sname, sf.row_of(m.at[1]), sf.column_of(m.at[0]))).clicked() {
                                jump = Some((m.sheet, m.at));
                            }
                        }
                    }
                });
            });
            if let Some((s, at)) = jump {
                self.goto_sheet(s);
                self.center_on = Some(at);
            }
            self.show_rev_status = open;
        }
    }
}
