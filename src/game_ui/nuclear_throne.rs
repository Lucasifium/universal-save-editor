//! Nuclear Throne: which mutants, B-skins and crowns are unlocked, and hard mode.

use super::simple::nuclear_throne_ids::{CROWNS, FIRST_CROWN, MUTANTS};
use super::{panel, quick_button, GameCtx};
use crate::i18n::tr;
use crate::widgets;
use eframe::egui::{self, Ui};
use serde_json::{json, Value};
use crate::widgets::ScrollLock;

const HARD: &str = "/data/hardgot";

/// The game keeps every number as a fraction, so 1.0 is a yes.
fn yes(cx: &GameCtx, p: &str) -> bool {
    cx.get(p).and_then(Value::as_f64).is_some_and(|n| n != 0.0)
}

fn put(cx: &mut GameCtx, p: &str, on: bool) {
    if cx.get(p).is_some() && yes(cx, p) != on {
        cx.set(p, json!(if on { 1.0 } else { 0.0 }));
    }
}

fn crown(mutant: &str, n: usize) -> String {
    format!("/stats/{mutant}/crowns/{}", FIRST_CROWN + n)
}

/// A mutant that was never played has no weapon or crown to start with yet.
fn unlock(cx: &mut GameCtx, mutant: &str, weapon: i64, on: bool) {
    put(cx, &format!("/stats/{mutant}/cgot"), on);
    if on {
        for (key, start) in [("cwep", weapon as f64), ("startcrown", 1.0)] {
            let p = format!("/stats/{mutant}/{key}");
            if cx.get(&p).and_then(Value::as_f64) == Some(0.0) {
                cx.set(&p, json!(start));
            }
        }
    }
}

fn tick(ui: &mut Ui, cx: &GameCtx, p: &str, name: &str) -> Option<bool> {
    if cx.get(p).is_none() {
        ui.label("");
        return None;
    }
    let mut on = yes(cx, p);
    let r = widgets::checkbox(ui, &mut on, "");
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, name));
    r.changed().then_some(on)
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let here: Vec<_> = MUTANTS.iter().filter(|m| cx.get(&format!("/stats/{}/cgot", m.0)).is_some()).collect();
    if here.is_empty() {
        return;
    }
    if quick_button(ui, tr("Unlock all mutants"), tr("Unlocks the 12 mutants and their B-skins.")) {
        for (id, _, weapon) in &here {
            unlock(cx, id, *weapon, true);
            put(cx, &format!("/stats/{id}/cbgt"), true);
        }
    }
    if quick_button(ui, tr("Unlock all crowns"), tr("Unlocks every crown for the 12 mutants.")) {
        for (id, ..) in &here {
            for n in 0..CROWNS.len() {
                put(cx, &crown(id, n), true);
            }
        }
    }
    panel(ui, tr("Unlocks"), |ui| {
        if cx.get(HARD).is_some() {
            let mut on = yes(cx, HARD);
            if widgets::checkbox(ui, &mut on, tr("Hard mode")).changed() {
                put(cx, HARD, on);
            }
            ui.add_space(6.0);
        }
        egui::ScrollArea::horizontal().id_salt("throne_unlocks").show_wide(ui, |ui| {
            egui::Grid::new("throne_unlocks").num_columns(CROWNS.len() + 3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for head in [tr("Mutant"), tr("Unlocked"), tr("B-skin")].into_iter().chain(CROWNS) {
                    ui.strong(head); // i18n-ok: translated above, or a crown's own name
                }
                ui.end_row();
                for (id, name, weapon) in &here {
                    ui.label(*name); // i18n-ok: a name of the game
                    if let Some(on) = tick(ui, cx, &format!("/stats/{id}/cgot"), &format!("{name}, {}", tr("Unlocked"))) {
                        unlock(cx, id, *weapon, on);
                    }
                    let skin = format!("/stats/{id}/cbgt");
                    if let Some(on) = tick(ui, cx, &skin, &format!("{name}, {}", tr("B-skin"))) {
                        put(cx, &skin, on);
                    }
                    for (n, title) in CROWNS.iter().enumerate() {
                        let p = crown(id, n);
                        if let Some(on) = tick(ui, cx, &p, &format!("{name}, Crown of {title}")) {
                            put(cx, &p, on);
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("The columns after B-skin are the crowns, Crown of Death to Crown of Protection."));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mutant_gets_its_starting_weapon_with_the_unlock() {
        let root = json!({ "stats": { "charData_9": { "cgot": 0.0, "cwep": 0.0, "startcrown": 1.0 } } });
        let mut cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
        unlock(&mut cx, "charData_9", 46, true);
        assert_eq!(cx.edits, [("/stats/charData_9/cgot".to_string(), json!(1.0)), ("/stats/charData_9/cwep".to_string(), json!(46.0))]);
        cx.edits.clear();
        unlock(&mut cx, "charData_9", 46, false);
        assert!(cx.edits.is_empty(), "already locked");
    }
}
