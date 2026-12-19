//! Add-ons ▸ Panel ▸ Panel Layout... (G42): the mounting plate of one location with its DIN
//! rails and ducts. Devices are placed from the list (pick, then click the rail) or by
//! Auto-place, dragged along and between rails, and removed with Delete. Duct fill and the
//! routed wire list with cut lengths follow live.

use crate::app::App;
use crate::model::*;
use crate::reports::natural_key;
use crate::wiring;
use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense, Stroke, StrokeKind};
use std::collections::BTreeSet;

#[derive(Clone, Default)]
pub(crate) struct PanelDialog {
    pub plate: usize,
    /// device picked in the "not placed" list, waiting for a click on a rail
    pub pick: Option<Id>,
    /// placed device selected on the plate
    pub sel: Option<Id>,
    /// dragging: device and its grab offset from the left edge (mm)
    pub drag: Option<(Id, f32)>,
    pub new_loc: String,
    pub msg: String,
    /// 0 = layout, 1 = wire list
    pub tab: u8,
}

/// How a plate's location reads: `+CAB1`, or "(no location)" for devices without one.
pub(crate) fn loc_label(p: &Project, loc: &str) -> String {
    if loc.is_empty() {
        "(no location)".into()
    } else {
        format!("{}{loc}", p.settings.sep_loc)
    }
}

/// Locations used by devices, sorted ("" = devices without a location).
pub(crate) fn device_locations(p: &Project) -> Vec<String> {
    let s: BTreeSet<String> = p.devices.values().filter(|d| p.device_comp(d).map(|c| c.kind != CompKind::SignalRef).unwrap_or(false)).map(|d| d.loc.clone()).collect();
    let mut v: Vec<String> = s.into_iter().collect();
    v.sort_by_cached_key(|l| natural_key(l));
    v
}

/// Devices of the plate's location that are not on it yet (no signal references).
pub(crate) fn unplaced(p: &Project, plate: &Plate) -> Vec<Id> {
    let on: BTreeSet<Id> = plate.placed.iter().map(|x| x.device).collect();
    let mut v: Vec<&Device> = p
        .devices
        .values()
        .filter(|d| d.loc == plate.loc && !on.contains(&d.id))
        .filter(|d| p.device_comp(d).map(|c| c.kind != CompKind::SignalRef).unwrap_or(false))
        .collect();
    v.sort_by_cached_key(|d| natural_key(&p.designation(d)));
    v.into_iter().map(|d| d.id).collect()
}

/// The rail nearest to a plate point (within 30 mm of it) and the position along it.
pub(crate) fn rail_at(plate: &Plate, q: [f32; 2]) -> Option<(Id, f32)> {
    plate
        .rails
        .iter()
        .filter(|r| q[0] >= r.x - 10.0 && q[0] <= r.x + r.len + 10.0)
        .map(|r| (r, (q[1] - r.y).abs()))
        .filter(|(_, d)| *d < 30.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(r, _)| (r.id, q[0] - r.x))
}

/// Place (or move) a device on a rail; Err says why not. Positions snap to 0.5 mm.
pub(crate) fn place(p: &mut Project, k: usize, dev: Id, rail: Id, pos: f32) -> Result<(), String> {
    let pos = (pos * 2.0).round() / 2.0;
    let plate = &p.plates[k];
    let len = plate.rails.iter().find(|r| r.id == rail).map(|r| r.len).unwrap_or(0.0);
    let w = p.devices.get(&dev).map(|d| wiring::device_size(p, d)[0]).unwrap_or(0.0);
    let pos = pos.clamp(0.0, (len - w).max(0.0));
    wiring::can_place(p, plate, dev, rail, pos)?;
    let plate = &mut p.plates[k];
    match plate.placed.iter_mut().find(|x| x.device == dev) {
        Some(x) => {
            x.rail = rail;
            x.pos = pos;
        }
        None => plate.placed.push(Placement { device: dev, rail, pos }),
    }
    p.touch();
    Ok(())
}

impl App {
    pub(crate) fn panel_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.panel_dialog.clone() else {
            return;
        };
        let mut open = true;
        self.refresh();
        crate::dialog::Dialog::new("Panel Layout").open(&mut open).default_size([1000.0, 680.0]).resizable(true).show(ctx, |ui| {
            // plate choice and plate commands
            ui.horizontal(|ui| {
                if self.project.plates.is_empty() {
                    ui.label("No mounting plate yet.");
                } else {
                    st.plate = st.plate.min(self.project.plates.len() - 1);
                    let was = st.plate;
                    ui.label("Plate");
                    egui::ComboBox::from_id_salt("pl_plate").selected_text(loc_label(&self.project, &self.project.plates[st.plate].loc)).show_ui(ui, |ui| {
                        for (i, pl) in self.project.plates.iter().enumerate() {
                            ui.selectable_value(&mut st.plate, i, loc_label(&self.project, &pl.loc));
                        }
                    });
                    if st.plate != was {
                        // a device picked or selected on the other plate stays there
                        st.pick = None;
                        st.sel = None;
                        st.drag = None;
                    }
                }
                ui.separator();
                let locs: Vec<String> = device_locations(&self.project).into_iter().filter(|l| !self.project.plates.iter().any(|p| &p.loc == l)).collect();
                if !locs.contains(&st.new_loc) {
                    st.new_loc = locs.first().cloned().unwrap_or_default();
                }
                ui.add_enabled_ui(!locs.is_empty(), |ui| {
                    egui::ComboBox::from_id_salt("pl_newloc").selected_text(loc_label(&self.project, &st.new_loc)).show_ui(ui, |ui| {
                        for l in &locs {
                            ui.selectable_value(&mut st.new_loc, l.clone(), loc_label(&self.project, l));
                        }
                    });
                    if ui.button("New plate").on_hover_text("600 × 800 mm with three TS 35 rails and wiring ducts").clicked() {
                        self.checkpoint();
                        st.plate = wiring::new_plate(&mut self.project, &st.new_loc.clone());
                        st.msg = format!("Plate {} added", loc_label(&self.project, &st.new_loc));
                    }
                });
                if !self.project.plates.is_empty() {
                    ui.separator();
                    if ui.button("Auto-place").on_hover_text("Put every unplaced rail device on the first free spot").clicked() {
                        self.checkpoint();
                        let (n, left) = wiring::auto_place(&mut self.project, st.plate);
                        st.msg = format!("{n} placed") + &if left.is_empty() { String::new() } else { format!("; {}", left.join("; ")) };
                    }
                    if ui.button("Clear").clicked() {
                        self.checkpoint();
                        self.project.plates[st.plate].placed.clear();
                        self.project.touch();
                        st.sel = None;
                    }
                    if ui.button("Delete plate").clicked() {
                        self.checkpoint();
                        self.project.plates.remove(st.plate);
                        self.project.touch();
                        st.plate = 0;
                        st.sel = None;
                        st.pick = None;
                    }
                }
            });
            if self.project.plates.is_empty() {
                return;
            }
            let k = st.plate;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut st.tab, 0, "Layout");
                ui.selectable_value(&mut st.tab, 1, "Wire list");
                ui.separator();
                let mut ea = self.project.plates[k].end_allowance;
                ui.label("End allowance mm");
                let r = ui.add(egui::DragValue::new(&mut ea).range(0.0..=1000.0).speed(5.0));
                if r.gained_focus() || r.drag_started() {
                    self.checkpoint();
                }
                if ea != self.project.plates[k].end_allowance {
                    self.project.plates[k].end_allowance = ea;
                    self.project.touch();
                }
                if !st.msg.is_empty() {
                    ui.separator();
                    ui.label(&st.msg);
                }
            });
            ui.separator();
            if st.tab == 1 {
                self.panel_wire_list(ui, k);
                return;
            }
            egui::Panel::left("pl_list").resizable(true).default_size(200.0).show(ui, |ui| {
                ui.strong("Not placed");
                ui.label(egui::RichText::new("Pick one, then click a rail.").small());
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for id in unplaced(&self.project, &self.project.plates[k]) {
                        let d = &self.project.devices[&id];
                        let m = wiring::mounting(&self.project, d);
                        let t = format!("{}  [{m}]", self.project.designation(d));
                        if ui.selectable_label(st.pick == Some(id), t).clicked() {
                            st.pick = if st.pick == Some(id) { None } else { Some(id) };
                            st.sel = None;
                        }
                    }
                });
            });
            egui::CentralPanel::default().show(ui, |ui| self.plate_canvas(ui, &mut st));
        });
        self.panel_dialog = if open { Some(st) } else { None };
    }

    fn plate_canvas(&mut self, ui: &mut egui::Ui, st: &mut PanelDialog) {
        let k = st.plate;
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let area = resp.rect.shrink(8.0);
        let plate = self.project.plates[k].clone();
        let z = (area.width() / plate.w).min(area.height() / plate.h).max(0.05);
        let o = area.min;
        let sc = |q: [f32; 2]| pos2(o.x + q[0] * z, o.y + q[1] * z);
        let mm = |p: egui::Pos2| [(p.x - o.x) / z, (p.y - o.y) / z];
        painter.rect_filled(Rect::from_min_max(sc([0.0, 0.0]), sc([plate.w, plate.h])), 0.0, Color32::from_rgb(214, 218, 222));
        painter.rect_stroke(Rect::from_min_max(sc([0.0, 0.0]), sc([plate.w, plate.h])), 0.0, Stroke::new(1.0, Color32::from_rgb(90, 90, 90)), StrokeKind::Inside);
        // ducts, coloured by fill
        let (_, fill, _) = wiring::panel_wires(&self.project, &self.derived, k);
        for d in &plate.ducts {
            let h = d.w / 2.0;
            let r = Rect::from_two_pos(sc([d.a[0].min(d.b[0]) - h, d.a[1].min(d.b[1]) - h]), sc([d.a[0].max(d.b[0]) + h, d.a[1].max(d.b[1]) + h]));
            let (used, cap) = fill.get(&d.id).copied().unwrap_or((0.0, 1.0));
            let share = if cap > 0.0 { used / cap } else { 0.0 };
            let col = if share > 1.0 {
                Color32::from_rgb(236, 150, 140)
            } else if share > 0.8 {
                Color32::from_rgb(240, 214, 140)
            } else {
                Color32::from_rgb(170, 176, 182)
            };
            painter.rect_filled(r, 0.0, col);
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgb(110, 110, 110)), StrokeKind::Inside);
            let t = format!("{} {:.0} %", d.name, share * d.fill * 100.0);
            painter.text(r.center(), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(10.0), Color32::from_rgb(40, 40, 40));
        }
        for r in &plate.rails {
            let a = sc([r.x, r.y - 17.5]);
            let b = sc([r.x + r.len, r.y + 17.5]);
            painter.rect_filled(Rect::from_min_max(a, b), 0.0, Color32::from_rgb(196, 200, 206));
            painter.line_segment([sc([r.x, r.y]), sc([r.x + r.len, r.y])], Stroke::new(1.0, Color32::from_rgb(130, 130, 130)));
        }
        let hover = resp.hover_pos().map(mm);
        // which placed device is under the pointer
        let hit = |p: &Project, q: [f32; 2]| plate.placed.iter().rev().find(|pl| wiring::placed_rect(p, &plate, pl).map(|(a, b)| q[0] >= a[0] && q[0] <= b[0] && q[1] >= a[1] && q[1] <= b[1]).unwrap_or(false)).map(|pl| (pl.device, q[0] - wiring::placed_rect(p, &plate, pl).unwrap().0[0]));
        // drag a placed device along / between rails
        if resp.drag_started() {
            if let Some(q) = resp.interact_pointer_pos().map(mm) {
                if let Some((dev, off)) = hit(&self.project, q) {
                    self.checkpoint();
                    st.drag = Some((dev, off));
                    st.sel = Some(dev);
                    st.pick = None;
                }
            }
        }
        if let (Some((dev, off)), Some(q)) = (st.drag, resp.interact_pointer_pos().map(mm)) {
            if resp.dragged() {
                if let Some((rail, pos)) = rail_at(&self.project.plates[k], q) {
                    match place(&mut self.project, k, dev, rail, pos - off) {
                        Ok(()) => st.msg.clear(),
                        Err(e) => st.msg = e,
                    }
                }
            }
        }
        if resp.drag_stopped() {
            st.drag = None;
        }
        if resp.clicked() {
            if let Some(q) = resp.interact_pointer_pos().map(mm) {
                if let Some(dev) = st.pick {
                    match rail_at(&plate, q) {
                        Some((rail, pos)) => {
                            self.checkpoint();
                            match place(&mut self.project, k, dev, rail, pos) {
                                Ok(()) => {
                                    st.msg = format!("{} placed", self.project.designation(&self.project.devices[&dev]));
                                    st.pick = None;
                                    st.sel = Some(dev);
                                }
                                Err(e) => {
                                    self.cancel_checkpoint();
                                    st.msg = e;
                                }
                            }
                        }
                        None => st.msg = "Click on a rail".into(),
                    }
                } else {
                    st.sel = hit(&self.project, q).map(|h| h.0);
                }
            }
        }
        if let Some(sel) = st.sel {
            if ui.input(|i| i.key_pressed(egui::Key::Delete)) && !ui.ctx().egui_wants_keyboard_input() {
                self.checkpoint();
                self.project.plates[k].placed.retain(|x| x.device != sel);
                self.project.touch();
                st.sel = None;
            }
        }
        // placed devices
        let plate = self.project.plates[k].clone();
        for pl in &plate.placed {
            let Some((a, b)) = wiring::placed_rect(&self.project, &plate, pl) else { continue };
            let Some(d) = self.project.devices.get(&pl.device) else { continue };
            let r = Rect::from_min_max(sc(a), sc(b));
            let bad = wiring::can_place(&self.project, &plate, pl.device, pl.rail, pl.pos).is_err();
            let term = self.project.device_comp(d).map(|c| c.kind == CompKind::Terminal).unwrap_or(false);
            let fillc = if bad {
                Color32::from_rgb(240, 170, 160)
            } else if term {
                Color32::from_rgb(250, 236, 170)
            } else {
                Color32::from_rgb(250, 250, 250)
            };
            painter.rect_filled(r, 1.0, fillc);
            let selected = st.sel == Some(pl.device);
            painter.rect_stroke(r, 1.0, Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { Color32::from_rgb(20, 90, 200) } else { Color32::from_rgb(60, 60, 60) }), StrokeKind::Inside);
            let name = self.project.designation(d);
            let fs = (9.0f32).min(r.width() * 0.9).max(6.0);
            if r.width() < 14.0 {
                painter.text(r.center(), egui::Align2::CENTER_CENTER, &d.name, egui::FontId::proportional(fs), Color32::BLACK);
            } else {
                painter.text(r.center(), egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(fs), Color32::BLACK);
            }
        }
        // ghost of the picked device under the pointer
        if let (Some(dev), Some(q)) = (st.pick, hover) {
            if let (Some(d), Some((rail, pos))) = (self.project.devices.get(&dev), rail_at(&plate, q)) {
                let [w, h] = wiring::device_size(&self.project, d);
                let r = plate.rails.iter().find(|r| r.id == rail).unwrap();
                let ok = wiring::can_place(&self.project, &plate, dev, rail, (pos * 2.0).round() / 2.0).is_ok();
                let g = Rect::from_min_max(sc([r.x + pos, r.y - h / 2.0]), sc([r.x + pos + w, r.y + h / 2.0]));
                painter.rect_stroke(g, 1.0, Stroke::new(1.5, if ok { Color32::from_rgb(30, 140, 60) } else { Color32::from_rgb(200, 40, 40) }), StrokeKind::Inside);
            }
        }
        let _ = vec2(0.0, 0.0);
    }

    fn panel_wire_list(&mut self, ui: &mut egui::Ui, k: usize) {
        let (wires, fill, failed) = wiring::panel_wires(&self.project, &self.derived, k);
        let plate = &self.project.plates[k];
        let names: std::collections::BTreeMap<Id, String> = plate.ducts.iter().map(|x| (x.id, x.name.clone())).collect();
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} wires", wires.len()));
            for d in &plate.ducts {
                if let Some((used, _)) = fill.get(&d.id) {
                    ui.label(format!("{} {:.0} % (limit {:.0} %)", d.name, used / (d.w * d.depth).max(1e-3) * 100.0, d.fill * 100.0));
                }
            }
        });
        for f in &failed {
            ui.colored_label(Color32::from_rgb(190, 40, 40), format!("No duct route: {f}"));
        }
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("pl_wl").striped(true).num_columns(7).spacing([10.0, 2.0]).show(ui, |ui| {
                for h in ["Wire no.", "From", "To", "Colour", "Cross-section", "Route", "Cut length mm"] {
                    ui.strong(h);
                }
                ui.end_row();
                for w in &wires {
                    ui.label(&w.number);
                    ui.label(&w.from);
                    ui.label(&w.to);
                    ui.label(&w.color);
                    ui.label(&w.section);
                    ui.label(w.route.iter().filter_map(|r| names.get(r).cloned()).collect::<Vec<_>>().join(" › "));
                    ui.label(format!("{:.0}", w.length));
                    ui.end_row();
                }
            });
        });
        if wires.is_empty() {
            ui.label("No wires between devices placed on this plate yet.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_snaps_clamps_and_refuses_overlap() {
        let lib = crate::seed::library();
        let mut p = crate::seed::demo_project(&lib);
        let loc = "CAB";
        let ids: Vec<Id> = p.devices.values().filter(|d| wiring::mounting(&p, d) == "TS35").map(|d| d.id).take(2).collect();
        assert_eq!(ids.len(), 2);
        for id in &ids {
            p.devices.get_mut(id).unwrap().loc = loc.into();
        }
        let k = wiring::new_plate(&mut p, loc);
        let rail = p.plates[k].rails[0].id;
        place(&mut p, k, ids[0], rail, 10.26).unwrap();
        assert_eq!(p.plates[k].placed[0].pos, 10.5);
        // the second one cannot sit on top of the first
        assert!(place(&mut p, k, ids[1], rail, 12.0).is_err());
        // clamped at the rail end
        place(&mut p, k, ids[1], rail, 10_000.0).unwrap();
        let w = wiring::device_size(&p, &p.devices[&ids[1]])[0];
        assert_eq!(p.plates[k].placed[1].pos, 480.0 - w);
        // moving keeps one placement per device
        let rail2 = p.plates[k].rails[1].id;
        place(&mut p, k, ids[0], rail2, 0.0).unwrap();
        assert_eq!(p.plates[k].placed.len(), 2);
        assert!(unplaced(&p, &p.plates[k]).is_empty());
        assert_eq!(rail_at(&p.plates[k], [100.0, 160.0]).map(|r| r.0), Some(rail));
        assert_eq!(rail_at(&p.plates[k], [100.0, 250.0]), None);
    }
}
