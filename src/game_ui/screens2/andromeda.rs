//! Screen for Mass Effect: Andromeda.

use super::*;

pub fn andromeda(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(60, 170, 200);
    let mut sub = vec![];
    if let Some(l) = cx.text("/Save/Location") {
        sub.push(l);
    }
    if let Some(c) = cx.num("/Save/Completion %") {
        sub.push(trf("{0}% complete", &[&c]));
    }
    if let Some(h) = cx.num("/Save/Play time (hours)") {
        sub.push(trf("{0} hours played", &[&format!("{:.1}", h)]));
    }
    hero(ui, accent, "Mass Effect: Andromeda", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Credits", "/Ryder/Credits", accent);
        cx.tile(ui, "Ryder's level", "/Ryder/Level", accent);
        cx.tile(ui, "Skill points", "/Ryder/Skill points", accent);
    });
    let squad: Vec<String> = match cx.get("/Squad") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !squad.is_empty() {
        panel(ui, "Squad", |ui| {
            crate::game_ui::row_columns(ui, 340.0, squad.len(), |ui, range, col| {
                egui::Grid::new(("mea_squad", col)).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                    ui.strong("");
                    ui.strong(tr("Level"));
                    ui.strong(tr("Skill points"));
                    ui.end_row();
                    for n in &squad[range] {
                        let p = join("/Squad", n);
                        ui.label(n); // i18n-ok: a name or value from the save, or already translated
                        cx.compact(ui, &join(&p, "Level"), 52.0);
                        cx.compact(ui, &join(&p, "Skill points"), 60.0);
                        ui.end_row();
                    }
                });
            });
        });
    }
    let groups: Vec<String> = match cx.get("/Resources") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !groups.is_empty() {
        panel(ui, "Resources", |ui| {
            let i = tabs(ui, "mea_res", &groups);
            let p = join("/Resources", &groups[i]);
            let rows: Vec<(String, String)> = match cx.get(&p) {
                Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join(&p, k))).collect(),
                _ => vec![],
            };
            value_rows(ui, cx, &format!("mea_{i}"), &rows);
            crate::game_ui::crafting::offer(crate::game_ui::Game::Andromeda, ui, cx);
            ui.weak(tr("Research data, minerals, salvage and the other stacks in Ryder's inventory, named from the save itself."));
        });
    }
    ui.weak(tr("A level change is copied to the character's progression too; the load screen keeps showing the old level until the game saves again."));
}
