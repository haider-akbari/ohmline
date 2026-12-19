//! Wired subcircuit macros (G37): a library object holding several symbols with the wires
//! between them. Inserting one drops the whole group with new device tags; open wire ends
//! that land on existing lines join them.

use crate::app::{App, ClipItem, ClipWire, Tool};
use crate::model::*;
use eframe::egui;

#[derive(Clone, Default)]
pub(crate) struct MacroDialog {
    pub pick: Option<String>,
    pub new_name: String,
    pub new_desc: String,
}

impl App {
    /// The selected symbols and the wires joining them, as a macro (nothing is stored yet).
    pub(crate) fn macro_from_selection(&mut self, name: &str, desc: &str) -> Option<MacroDef> {
        let (clip, wires, sys) = (
            self.clipboard.clone(),
            self.clip_wires.clone(),
            self.clip_sys,
        );
        if !self.copy_selection() {
            return None;
        }
        let mut devs: Vec<Id> = vec![];
        let items = self
            .clipboard
            .iter()
            .map(|c| {
                let dev = match devs.iter().position(|d| *d == c.dev_key) {
                    Some(i) => i,
                    None => {
                        devs.push(c.dev_key);
                        devs.len() - 1
                    }
                } as u32
                    + 1;
                MacroItem {
                    dev,
                    comp: c.comp.clone(),
                    version: c.version,
                    gate_no: c.gate_no,
                    dx: c.dx,
                    dy: c.dy,
                    rot: c.rot,
                    function: c.function.clone(),
                    hidden: c.hidden.clone(),
                    scale: c.scale,
                }
            })
            .collect();
        let mwires = self
            .clip_wires
            .iter()
            .map(|w| MacroWire {
                a: w.a,
                b: w.b,
                color: w.color.clone(),
                section: w.section.clone(),
            })
            .collect();
        // the user's clipboard is left as it was
        self.clipboard = clip;
        self.clip_wires = wires;
        self.clip_sys = sys;
        Some(MacroDef {
            name: name.trim().to_string(),
            description: desc.trim().to_string(),
            items,
            wires: mwires,
            ..Default::default()
        })
    }

    /// Put a macro on the cursor: it follows the mouse like a paste and drops on click.
    pub(crate) fn start_macro(&mut self, name: &str) {
        let Some(m) = self
            .lib
            .macro_def(name)
            .or_else(|| self.project.library.macro_def(name))
            .cloned()
        else {
            self.log(format!("E - Macro {name} not found"));
            return;
        };
        if self.cur_sheet == 0 || m.items.is_empty() {
            self.log("I - Open a schematic sheet to insert a macro");
            return;
        }
        // the preview draws from the project's library: bring the parts in now
        for it in &m.items {
            if self
                .project
                .library
                .component(&it.comp, it.version)
                .is_none()
            {
                self.project
                    .import_component(&self.lib, &it.comp, it.version);
            }
        }
        let items: Vec<ClipItem> = m
            .items
            .iter()
            .map(|it| ClipItem {
                // macro-local keys, far from real ids: each key becomes one new device
                dev_key: u64::MAX - it.dev as u64,
                comp: it.comp.clone(),
                version: it.version,
                gate_no: it.gate_no,
                dx: it.dx,
                dy: it.dy,
                rot: it.rot,
                function: it.function.clone(),
                hla: String::new(),
                loc: String::new(),
                hidden: it.hidden.clone(),
                scale: it.scale,
                cut_gate: None,
            })
            .collect();
        self.paste_wires = m
            .wires
            .iter()
            .map(|w| ClipWire {
                a: w.a,
                b: w.b,
                color: w.color.clone(),
                section: w.section.clone(),
            })
            .collect();
        self.paste_macro = Some(m.name.clone());
        self.tool = Tool::Paste { items };
        self.log(format!(
            "I - Macro {}: click to drop it; open wire ends on existing lines connect · Esc aborts",
            m.name
        ));
    }

    pub(crate) fn macros_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.macro_dialog.clone() else {
            return;
        };
        let mut open = true;
        let mut insert = None;
        let mut delete = None;
        let mut where_used: Option<String> = None;
        let mut save = false;
        let has_sel = !self.selected_gates().is_empty();
        crate::dialog::Dialog::new("Macros").open(&mut open).default_width(420.0).show(ctx, |ui| {
            ui.strong("Wired subcircuits in the library");
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                if self.lib.macros.is_empty() {
                    ui.label("No macros yet.");
                }
                for m in &self.lib.macros {
                    let on = st.pick.as_deref() == Some(m.name.as_str());
                    let devs = m.items.iter().map(|i| i.dev).collect::<std::collections::BTreeSet<_>>().len();
                    // how often this project uses it, and how many of those are older revisions
                    let uses = self.project.macro_uses(m);
                    let old = uses.values().filter(|u| u.0 < m.revision).count();
                    let used = match (uses.len(), old) {
                        (0, _) => String::new(),
                        (n, 0) => format!("  ·  used {n}×"),
                        (n, o) => format!("  ·  used {n}× ({o} older revision)"),
                    };
                    let tip = format!("{}\nRevision {}  ·  ID {}", m.description, m.revision, if m.guid.is_empty() { "-" } else { &m.guid });
                    let r = ui.selectable_label(on, format!("{}  ·  {} devices, {} wires{used}", m.name, devs, m.wires.len())).on_hover_text(tip);
                    if r.clicked() {
                        st.pick = Some(m.name.clone());
                    }
                    if r.double_clicked() {
                        insert = Some(m.name.clone());
                    }
                }
            });
            ui.horizontal(|ui| {
                let picked = st.pick.clone();
                if ui.add_enabled(picked.is_some() && self.cur_sheet != 0, egui::Button::new("Insert")).clicked() {
                    insert = picked.clone();
                }
                if ui.add_enabled(picked.is_some(), egui::Button::new("Where used")).on_hover_text("List every insertion of this macro in the project").clicked() {
                    where_used = picked.clone();
                }
                if ui.add_enabled(picked.is_some(), egui::Button::new("Delete")).clicked() {
                    delete = picked;
                }
            });
            ui.separator();
            ui.strong("Save the selected symbols and their wires as a macro");
            egui::Grid::new("macnew").num_columns(2).show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut st.new_name);
                ui.end_row();
                ui.label("Description");
                ui.text_edit_singleline(&mut st.new_desc);
                ui.end_row();
            });
            let exists = self.lib.macro_def(st.new_name.trim()).is_some();
            let label = if exists { "Replace macro" } else { "Save macro" };
            if ui.add_enabled(has_sel && !st.new_name.trim().is_empty(), egui::Button::new(label)).clicked() {
                save = true;
            }
            if !has_sel {
                ui.label(egui::RichText::new("Select symbols on the sheet first (frame-select to take the outgoing legs).").small());
            }
        });
        if let Some(m) = where_used.and_then(|n| self.lib.macro_def(&n).cloned()) {
            let uses = self.project.macro_uses(&m);
            if uses.is_empty() {
                self.log(format!("I - Macro {} is not used in this project", m.name));
            }
            for (inst, (rev, devs)) in uses {
                let mut names: Vec<String> = devs.iter().filter_map(|d| self.project.devices.get(d)).map(|d| self.project.designation(d)).collect();
                names.sort_by_cached_key(|n| crate::reports::natural_key(n));
                let note = if rev < m.revision { format!(" (revision {rev}, library has {})", m.revision) } else { String::new() };
                self.log(format!("I - Macro {} insertion {}{note}: {}", m.name, inst.chars().take(8).collect::<String>(), names.join(", ")));
            }
        }
        if let Some(n) = delete {
            self.lib.macros.retain(|m| m.name != n);
            self.save_library();
            st.pick = None;
        }
        if save {
            if let Some(m) = self.macro_from_selection(&st.new_name, &st.new_desc) {
                let n = m.name.clone();
                let (ni, nw) = (m.items.len(), m.wires.len());
                self.lib.save_macro(m);
                self.save_library();
                self.log(format!(
                    "I - Macro {n} saved: {ni} symbols, {nw} wire segments"
                ));
                st.pick = Some(n);
            }
        }
        if let Some(n) = insert {
            self.macro_dialog = None;
            self.start_macro(&n);
            return;
        }
        self.macro_dialog = if open { Some(st) } else { None };
    }
}
