//! Screen for Final Fantasy XV.

use super::*;

pub fn ffxv(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 110, 190);
    let mut sub = vec![];
    if let Some(c) = cx.int("/Save/Chapter") {
        sub.push(trf("Chapter {0}", &[&c]));
    }
    if let Some(l) = cx.int("/Save/Level shown") {
        sub.push(trf("Level {0}", &[&l]));
    }
    if let Some(t) = cx.text("/Save/Play time") {
        sub.push(trf("{0} played", &[&t]));
    }
    hero(ui, accent, "Final Fantasy XV", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Gil", "/Party/Gil", accent);
        cx.tile(ui, "Ability points", "/Party/Ability points", accent);
        cx.tile(ui, "Medals", "/Party/Medals", accent);
    });
    const COLS: [&str; 12] = ["Level", "Experience", "Total experience", "HP", "Max HP", "MP", "Max MP", "Strength", "Vitality", "Magic", "Spirit", "Kills"];
    for group in ["Party", "Others"] {
        let base = format!("/Characters/{group}");
        let who: Vec<String> = match cx.get(&base) {
            Some(Value::Object(m)) => m.keys().cloned().collect(),
            _ => continue,
        };
        let title = if group == "Party" { "Party" } else { "Guests and other characters" };
        panel(ui, title, |ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt(("ffxv_s", group)).show_locked(ui, |ui| {
                egui::Grid::new(("ffxv_g", group)).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    for h in COLS {
                        ui.strong(crate::i18n::tr_any(h));
                    }
                    ui.end_row();
                    for w in &who {
                        let p = join(&base, w);
                        ui.label(w); // i18n-ok: a name or value from the save, or already translated
                        for k in COLS {
                            cx.compact(ui, &join(&p, k), if k.contains("xperience") { 90.0 } else { 52.0 });
                        }
                        ui.end_row();
                    }
                });
            });
        });
    }
    ui.weak(tr("Experience is what a character has earned since the last rest; the game banks it, and raises the level, when the party rests at a camp or hotel. Levels, HP, MP and stats are shown as saved."));
    let lists: Vec<String> = match cx.get("/Items") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !lists.is_empty() {
        panel(ui, "Items", |ui| {
            let i = tabs(ui, "ffxv_items", &lists);
            let p = join("/Items", &lists[i]);
            let rows: Vec<(String, String)> = match cx.get(&p) {
                Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join(&p, k))).collect(),
                _ => vec![],
            };
            value_rows(ui, cx, &format!("ffxv_{i}"), &rows);
            if cx.get("/Items/Treasures").is_some() {
                crate::game_ui::crafting::offer(crate::game_ui::Game::Ffxv, ui, cx);
            }
            ui.weak(tr("Item names come from the game's data; an item the editor doesn't know yet shows as Item and its number. 999 is the most the editor lets you set."));
        });
    }
}
