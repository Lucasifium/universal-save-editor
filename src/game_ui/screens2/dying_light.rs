//! Screen for Dying Light (2015).

use super::*;

pub fn dying_light(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(190, 100, 40);
    let trees = keys(cx, "/Skill trees");
    hero(ui, accent, "Dying Light", "", |ui| {
        cx.tile(ui, "Money", "/Player/Money", accent);
        for k in &trees {
            cx.tile(ui, k, &join("/Skill trees", k), accent);
        }
    });
    let bags = [("Weapons", "Stash weapons"), ("Backpack", "Stash"), ("Ammo", "Stash ammo")];
    for list in bags.iter().map(|b| b.0).chain(bags.iter().map(|b| b.1)) {
        dying_light_items(ui, cx, list);
    }
    panel(ui, "Skill trees", |ui| {
        crate::game_ui::columns(ui, 420.0, trees.len(), |ui, i| {
            let side = if ui.available_width() < 400.0 { egui::Layout::top_down(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Center) };
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), side, |ui| {
                cx.row_fixed(ui, &trees[i], &join("/Skill trees", &trees[i]), 100.0, 60.0);
                cx.row_fixed(ui, "Experience", &join("/Experience", &trees[i]), 100.0, 100.0);
            });
        });
        ui.weak(tr("Agility, Power and Survivor go up to 24\u{2013}25 (Legend higher). The game may work a level out again from the experience, so raise both."));
    });
}

/// One list of a Dying Light or Dying Light 2 save: each item's count, and the condition of weapons that wear out.
pub(super) fn dying_light_items(ui: &mut Ui, cx: &mut GameCtx, title: &'static str) {
    let base = format!("/{title}");
    let mut names = keys(cx, &base);
    if names.is_empty() {
        return;
    }
    names.sort_by(|a, b| crate::game_ui::simple::natural_cmp(a, b));
    panel(ui, title, |ui| {
        if title == "Crafting parts" {
            crafting::button(Game::DyingLight2, ui, cx);
        }
        let q = crate::game_ui::simple::filter(ui, &base, names.len());
        names.retain(|n| q.is_empty() || n.to_lowercase().contains(&q));
        egui::ScrollArea::vertical().show_list(ui, ("dying_light", title), 420.0, |ui| {
            crate::game_ui::columns(ui, 400.0, names.len(), |ui, i| {
                let p = join(&base, &names[i]);
                // Ammo is only a number.
                if !matches!(cx.get(&p), Some(Value::Object(_))) {
                    cx.row_fixed_as_is(ui, &names[i], &p, 200.0, 80.0);
                    return;
                }
                ui.horizontal(|ui| {
                    for (part, tip) in [("Condition", tr("Condition")), ("Rounds loaded", tr("Rounds loaded")), ("Count", "")] {
                        let p = join(&p, part);
                        if cx.get(&p).is_some() {
                            cx.row_fixed_as_is(ui, &names[i], &p, if part == "Count" { 200.0 } else { 260.0 }, 80.0);
                            ui.weak(tip); // i18n-ok: translated in the list above
                            break;
                        }
                    }
                });
            });
        });
    });
}
