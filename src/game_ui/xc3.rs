//! Xenoblade Chronicles 2 and 3: one list for each character (weapon points and class ranks),
//! drawn below the screens in `simple/specs.rs`.

use super::screens2::value_rows;
use super::{panel, tabs, GameCtx};
use crate::i18n::tr;
use crate::json_view::pointer_escape;
use eframe::egui::Ui;
use serde_json::Value;

pub fn class_ranks(ui: &mut Ui, cx: &mut GameCtx) {
    let about = tr("Set a class at 0 to 1 to unlock it. Ranks stop at 10 until the class is ascended in the game, then at 20. Classes nobody has yet come with their hero.");
    per_character(ui, cx, "/Class ranks", &tr("Class ranks"), &about);
}

pub fn weapon_points(ui: &mut Ui, cx: &mut GameCtx) {
    per_character(ui, cx, "/Weapon points", &tr("Weapon points"), &tr("The points left to spend on arts. Only the weapons a driver has used are listed."));
}

/// A panel with a tab for each character in the group at `path`, and that character's values.
fn per_character(ui: &mut Ui, cx: &mut GameCtx, path: &str, title: &str, about: &str) {
    let Some(Value::Object(m)) = cx.get(path) else { return };
    let names: Vec<String> = m.keys().cloned().collect();
    if names.is_empty() {
        return;
    }
    panel(ui, title, |ui| {
        let who = &names[tabs(ui, path, &names).min(names.len() - 1)];
        let base = format!("{path}/{}", pointer_escape(who));
        let Some(Value::Object(m)) = cx.get(&base) else { return };
        let mut rows: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("{base}/{}", pointer_escape(k)))).collect();
        rows.sort();
        value_rows(ui, cx, path, &rows);
        ui.weak(about); // i18n-ok: translated by the callers
    });
}
