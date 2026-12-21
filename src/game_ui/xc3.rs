//! Xenoblade Chronicles 3: the class ranks of the six main characters, drawn below the screen in
//! `simple/specs.rs`.

use super::screens2::value_rows;
use super::{panel, tabs, GameCtx};
use crate::i18n::tr;
use crate::json_view::pointer_escape;
use eframe::egui::Ui;
use serde_json::Value;

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Object(m)) = cx.get("/Class ranks") else { return };
    let names: Vec<String> = m.keys().cloned().collect();
    if names.is_empty() {
        return;
    }
    panel(ui, &tr("Class ranks"), |ui| {
        let who = &names[tabs(ui, "xc3_class_who", &names).min(names.len() - 1)];
        let base = format!("/Class ranks/{who}");
        let Some(Value::Object(m)) = cx.get(&base) else { return };
        let mut rows: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("{base}/{}", pointer_escape(k)))).collect();
        rows.sort();
        value_rows(ui, cx, "xc3_classes", &rows);
        ui.weak(tr("Set a class at 0 to 1 to unlock it. Ranks stop at 10 until the class is ascended in the game, then at 20. Classes nobody has yet come with their hero."));
    });
}
