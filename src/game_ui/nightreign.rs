//! Elden Ring Nightreign: each character's relics, with their effects and curses, and the
//! relics in each hero's vessels.

use super::long_rows::every_row;
use super::{inset_fill, panel, select, selection, tabs, GameCtx};
use crate::fmt::nightreign::{COLOURS, EMPTY_SLOT, FX_KEYS, VESSEL_KEYS};
use crate::i18n::{tr, tr_any, trf, tx};
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

/// The slot names, as the screen shows them (in `FX_KEYS` order).
const SLOT_LABELS: [&str; 6] = [tx("Effect 1"), tx("Effect 2"), tx("Effect 3"), tx("Curse 1"), tx("Curse 2"), tx("Curse 3")];
/// The colour names, as the screen shows them (in `COLOURS` order).
const COLOUR_LABELS: [&str; 5] = [tx("Red"), tx("Blue"), tx("Yellow"), tx("Green"), tx("White")];

/// The vessel slot names, as the screen shows them (in `VESSEL_KEYS` order).
const VESSEL_LABELS: [&str; 6] = [tx("Relic slot 1"), tx("Relic slot 2"), tx("Relic slot 3"), tx("Deep slot 1"), tx("Deep slot 2"), tx("Deep slot 3")];

/// What the game's relic colours look like.
fn swatch(colour: &str) -> Color32 {
    match colour {
        "Red" => Color32::from_rgb(196, 64, 52),
        "Blue" => Color32::from_rgb(66, 116, 204),
        "Yellow" => Color32::from_rgb(214, 172, 48),
        "Green" => Color32::from_rgb(78, 160, 86),
        _ => Color32::from_rgb(200, 200, 200),
    }
}

/// The relics of every character, with a search; a picked relic's effects and curses can be
/// changed to ones the game makes on it.
pub fn relics(ui: &mut Ui, cx: &mut GameCtx) {
    let chars: Vec<(usize, String, usize)> = match cx.get("/Characters") {
        Some(Value::Array(a)) => a
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let n = c.get("Relic list").and_then(Value::as_array).map_or(0, Vec::len);
                (n > 0).then(|| (i, c.get("Name").and_then(Value::as_str).unwrap_or_default().to_string(), n))
            })
            .collect(),
        _ => vec![],
    };
    if chars.is_empty() {
        return;
    }
    let accent = Color32::from_rgb(120, 110, 200);
    panel(ui, "Relics", |ui| {
        let names: Vec<String> = chars.iter().map(|(_, n, k)| format!("{n} ({k})")).collect();
        let t = if chars.len() > 1 { tabs(ui, "nr_relic_char", &names) } else { 0 };
        let (ci, _, _) = chars[t];
        let base = format!("/Characters/{ci}/Relic list");
        let sid = egui::Id::new("nr_relic_search");
        let mut query: String = ui.data(|d| d.get_temp(sid)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(tr("Search relics and effects:"));
            ui.add(egui::TextEdit::singleline(&mut query).hint_text(tr("e.g. Improved Sorceries")).desired_width(240.0));
            if !query.is_empty() && crate::widgets::small_button(ui, tr("Clear")).clicked() {
                query.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(sid, query.clone()));
        let q = query.trim().to_lowercase();
        let list: Vec<Value> = cx.get(&base).and_then(Value::as_array).cloned().unwrap_or_default();
        let text = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let shown: Vec<usize> = (0..list.len())
            .filter(|&n| q.is_empty() || std::iter::once("Relic").chain(FX_KEYS).any(|k| text(&list[n], k).to_lowercase().contains(&q)))
            .collect();
        let id = format!("nr_relic_{ci}");
        let sel = selection(ui, &id);
        let row_h = ui.spacing().interact_size.y + 4.0;
        egui::ScrollArea::vertical().show_list(ui, ("nr_relics", ci), 320.0, |ui| {
            ui.set_width(ui.available_width());
            for &n in &shown {
                // There can be hundreds of relics: those out of view only take up their room.
                let room = egui::vec2(ui.available_width(), row_h);
                if !every_row() && !ui.is_rect_visible(egui::Rect::from_min_size(ui.cursor().min, room)) {
                    ui.allocate_space(room);
                    continue;
                }
                let r = &list[n];
                let p = format!("{base}/{n}");
                let colour = text(r, "Colour");
                let effects: Vec<String> = FX_KEYS[..3].iter().map(|k| text(r, k)).filter(|e| !e.is_empty()).collect();
                let changed = FX_KEYS.iter().any(|k| cx.modified(&format!("{p}/{k}")));
                let resp = ui
                    .horizontal(|ui| {
                        ui.set_min_height(row_h);
                        let (dot, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 5.0, swatch(&colour));
                        let mut name = RichText::new(text(r, "Relic")).strong();
                        if changed {
                            name = name.color(crate::theme::fg(ui, crate::theme::MODIFIED));
                        }
                        let picked = ui.selectable_label(sel == Some(n), name);
                        // Most deep relics say so in their name already.
                        if r.get("Deep").and_then(Value::as_bool) == Some(true) && !text(r, "Relic").starts_with("Deep") {
                            ui.weak(tr("Deep"));
                        }
                        ui.add(egui::Label::new(RichText::new(effects.join("  \u{00B7}  ")).weak()).truncate());
                        picked
                    })
                    .inner;
                if resp.clicked() {
                    select(ui, &id, if sel == Some(n) { None } else { Some(n) });
                }
            }
            if shown.is_empty() {
                ui.weak(tr("No relic matches."));
            }
        });
        let Some(n) = selection(ui, &id).filter(|&n| n < list.len()) else {
            ui.weak(tr("Click a relic to change its effects."));
            return;
        };
        let p = format!("{base}/{n}");
        let r = &list[n];
        egui::Frame::none().fill(inset_fill(ui, accent)).inner_margin(10.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(text(r, "Relic")).strong());
                let colour = text(r, "Colour");
                if let Some(c) = COLOURS.iter().position(|&c| c == colour).filter(|_| !cx.can_edit(&format!("{p}/Colour"))) {
                    ui.weak(tr_any(COLOUR_LABELS[c]));
                }
                if crate::widgets::small_button(ui, tr("Close")).clicked() {
                    select(ui, &id, None);
                }
            });
            let cp = format!("{p}/Colour");
            let recolour = cx.can_edit(&cp);
            egui::Grid::new(("nr_relic_fx", ci, n)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                // The colours this relic comes in, as a row of choices.
                if recolour {
                    let allowed = cx.tree.and_then(|t| t.choices(&cp)).unwrap_or_default();
                    let now = text(r, "Colour");
                    cx.label(ui, "Colour", &cp);
                    ui.horizontal(|ui| {
                        for (c, name) in COLOURS[..4].iter().enumerate() {
                            let on = now == *name;
                            ui.add_enabled_ui(on || allowed.iter().any(|a| a == name), |ui| {
                                let (dot, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                                ui.painter().circle_filled(dot.center(), 5.0, swatch(name));
                                if ui.selectable_label(on, tr_any(COLOUR_LABELS[c])).clicked() && !on {
                                    cx.set(&cp, Value::from(*name));
                                }
                            });
                        }
                    });
                    ui.end_row();
                }
                for (k, label) in FX_KEYS.iter().zip(SLOT_LABELS) {
                    cx.grid_row(ui, label, &format!("{p}/{k}"), 380.0);
                }
            });
            let editable = FX_KEYS.iter().any(|k| cx.can_edit(&format!("{p}/{k}")));
            ui.weak(if editable {
                tr("Each list offers only effects the game rolls on this relic alongside the others it has; effects that clash, or a deep effect without its curse, aren't offered. When saved, the effects are put in the game's order, each with its curse. A relic can take another colour of the same relic, with the same effects; one sitting in a vessel only a colour its slots take.")
            } else {
                tr("This relic isn't in the game's tables this editor has, so it is shown only.")
            });
        });
        ui.weak(trf("{0} relics. Edit only saves you play offline.", &[&list.len()]));
    });
}

/// A slot's colour: a filled dot, or a ring for a slot that takes any colour.
fn slot_dot(ui: &mut Ui, colour: &str) {
    let (dot, resp) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    if colour == "Any" {
        ui.painter().circle_stroke(dot.center(), 4.5, egui::Stroke::new(1.5_f32, ui.visuals().weak_text_color()));
    } else {
        ui.painter().circle_filled(dot.center(), 5.0, swatch(colour));
    }
    let name = COLOURS.iter().position(|&c| c == colour).map_or_else(|| tr("Any colour"), |c| tr_any(COLOUR_LABELS[c]));
    resp.on_hover_text(name);
}

/// Each hero's vessels; a picked vessel's six slots take any relic of the character's that the
/// game lets sit there (its colour, deep or not, and not twice in one row).
pub fn vessels(ui: &mut Ui, cx: &mut GameCtx) {
    let chars: Vec<(usize, String)> = match cx.get("/Characters") {
        Some(Value::Array(a)) => a
            .iter()
            .enumerate()
            .filter(|(_, c)| c.get("Relic vessels").and_then(Value::as_array).is_some_and(|v| !v.is_empty()))
            .map(|(i, c)| (i, c.get("Name").and_then(Value::as_str).unwrap_or_default().to_string()))
            .collect(),
        _ => vec![],
    };
    if chars.is_empty() {
        return;
    }
    let accent = Color32::from_rgb(120, 110, 200);
    panel(ui, "Relic vessels", |ui| {
        let names: Vec<String> = chars.iter().map(|(_, n)| n.clone()).collect();
        let t = if chars.len() > 1 { tabs(ui, "nr_vessel_char", &names) } else { 0 };
        let (ci, _) = chars[t];
        let base = format!("/Characters/{ci}/Relic vessels");
        let list: Vec<Value> = cx.get(&base).and_then(Value::as_array).cloned().unwrap_or_default();
        let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        // Heroes in the game's order, as the save lists them.
        let mut heroes: Vec<String> = vec![];
        for v in &list {
            let h = text(v, "Hero");
            if !heroes.contains(&h) {
                heroes.push(h);
            }
        }
        let ht = tabs(ui, &format!("nr_vessel_hero_{ci}"), &heroes);
        let hero = heroes.get(ht).cloned().unwrap_or_default();
        let shown: Vec<usize> = (0..list.len()).filter(|&n| text(&list[n], "Hero") == hero).collect();
        let id = format!("nr_vessel_{ci}_{ht}");
        let sel = selection(ui, &id);
        let colours = |v: &Value| -> Vec<String> { v.get("Slot colours").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default() };
        // A relic's name, without the number and effects that tell copies apart.
        let short = |l: &str| l.split(" #").next().unwrap_or(l).to_string();
        let row_h = ui.spacing().interact_size.y + 4.0;
        egui::ScrollArea::vertical().show_list(ui, ("nr_vessels", ci, ht), 320.0, |ui| {
            ui.set_width(ui.available_width());
            for &n in &shown {
                let v = &list[n];
                let p = format!("{base}/{n}");
                let changed = VESSEL_KEYS.iter().any(|k| cx.modified(&format!("{p}/{k}")));
                let held: Vec<String> = VESSEL_KEYS.iter().map(|k| text(v, k)).filter(|r| r != EMPTY_SLOT).map(|r| short(&r)).collect();
                let resp = ui
                    .horizontal(|ui| {
                        ui.set_min_height(row_h);
                        for c in colours(v) {
                            slot_dot(ui, &c);
                        }
                        let mut name = RichText::new(text(v, "Vessel")).strong();
                        if changed {
                            name = name.color(crate::theme::fg(ui, crate::theme::MODIFIED));
                        }
                        let picked = ui.selectable_label(sel == Some(n), name);
                        if v.get("Equipped").and_then(Value::as_bool) == Some(true) {
                            ui.weak(tr("Equipped"));
                        }
                        let summary = if held.is_empty() { tr("No relics").to_string() } else { held.join("  \u{00B7}  ") };
                        ui.add(egui::Label::new(RichText::new(summary).weak()).truncate());
                        picked
                    })
                    .inner;
                if resp.clicked() {
                    select(ui, &id, if sel == Some(n) { None } else { Some(n) });
                }
            }
        });
        let Some(n) = selection(ui, &id).filter(|&n| shown.contains(&n)) else {
            ui.weak(tr("Click a vessel to change the relics in it."));
            return;
        };
        let p = format!("{base}/{n}");
        let v = &list[n];
        egui::Frame::none().fill(inset_fill(ui, accent)).inner_margin(10.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(text(v, "Vessel")).strong());
                if crate::widgets::small_button(ui, tr("Close")).clicked() {
                    select(ui, &id, None);
                }
            });
            let cs = colours(v);
            egui::Grid::new(("nr_vessel_slots", ci, n)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                for (k, (key, label)) in VESSEL_KEYS.iter().zip(VESSEL_LABELS).enumerate() {
                    let sp = format!("{p}/{key}");
                    ui.horizontal(|ui| {
                        slot_dot(ui, cs.get(k).map_or("Any", String::as_str));
                        cx.label(ui, label, &sp);
                    });
                    ui.horizontal(|ui| cx.editor_named(ui, &sp, 420.0, tr_any(label)));
                    ui.end_row();
                }
            });
            let editable = VESSEL_KEYS.iter().any(|k| cx.can_edit(&format!("{p}/{k}")));
            ui.weak(if editable {
                tr("Each list offers only this character's relics that fit the slot: its colour (a ring takes any), deep relics in deep slots only, and no relic twice in one row. Changing the vessel a hero has on lets go of the saved relic preset it came from.")
            } else {
                tr("This vessel holds a relic this editor can't name, so it is shown only.")
            });
        });
        ui.weak(tr("Edit only saves you play offline."));
    });
}
