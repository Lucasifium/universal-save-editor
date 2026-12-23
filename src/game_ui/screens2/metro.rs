//! Screen for Metro.

use super::*;

pub fn metro(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 160, 60);
    const MONEY: &str = "/Inventory/Military-grade rounds (money)";
    // The game's own name when the save says which one it is.
    let title = match cx.get("/Game") {
        Some(Value::String(g)) => g.clone(),
        _ => crate::i18n::tx("Metro Redux / Metro Exodus").to_string(),
    };
    hero(ui, accent, &title, "Artyom", |ui| {
        cx.tile(ui, "Military-grade rounds", MONEY, accent);
    });
    let rows: Vec<(String, String)> = match cx.get("/Inventory") {
        Some(Value::Object(m)) => m.keys().filter(|k| !k.starts_with("Military")).map(|k| (k.clone(), join("/Inventory", k))).collect(),
        _ => vec![],
    };
    panel(ui, "Ammunition", |ui| {
        value_rows(ui, cx, "metro_ammo", &rows);
        if rows.iter().any(|(k, _)| k.contains("(crafting)")) {
            crate::game_ui::crafting::offer(crate::game_ui::Game::Metro, ui, cx);
        }
        ui.weak(tr("What Artyom carries at the start of this level (chapter select loads it). The game may cap a count at what Artyom can carry."));
    });
}
