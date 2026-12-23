//! Screen for Final Fantasy VII (PC and PlayStation).

use super::*;

pub fn ff7(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(60, 110, 180);
    let slots: Vec<String> = match cx.root {
        Value::Object(m) => m.keys().filter(|k| k.starts_with("Slot ")).cloned().collect(),
        _ => vec![],
    };
    if slots.is_empty() {
        return;
    }
    let names: Vec<String> = slots
        .iter()
        .map(|s| match cx.text(&format!("{}/Location", join("", s))) {
            Some(l) if !l.is_empty() => format!("{s}: {l}"),
            _ => s.clone(),
        })
        .collect();
    let t = tabs(ui, "ff7_slot", &names);
    let base = join("", &slots[t]);
    let secs = cx.int(&format!("{base}/Play time (seconds)")).unwrap_or(0);
    let loc = cx.text(&format!("{base}/Location")).unwrap_or_default();
    hero(ui, accent, "Final Fantasy VII", &format!("{loc}  \u{00B7}  {}", trf("{0} played", &[&format!("{}:{:02}", secs / 3600, secs / 60 % 60)])), |ui| {
        cx.tile(ui, "Gil", &format!("{base}/Gil"), accent);
        cx.tile(ui, "GP", &format!("{base}/GP"), accent);
        cx.tile(ui, "Play time (seconds)", &format!("{base}/Play time (seconds)"), accent);
    });
    let party = format!("{base}/Party");
    let members: Vec<String> = match cx.get(&party) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    panel(ui, "Characters", |ui| {
        let c = tabs(ui, &format!("ff7_char{t}"), &members);
        let Some(who) = members.get(c) else { return };
        let p = join(&party, who);
        let at = |k: &str| join(&p, k);
        crate::game_ui::row_grid(ui, ("ff7_top", t, c), [14.0, 4.0], 100.0).show(ui, |ui| {
            for k in ["Level", "Experience", "Kills", "Limit level", "Limit gauge"] {
                cx.grid_row(ui, k, &at(k), if k == "Experience" { 100.0 } else { 56.0 });
            }
        });
        ui.add_space(6.0);
        crate::game_ui::fit_grid(ui, ("ff7_hp", t, c), 4, [14.0, 4.0]).show(ui, |ui| {
            ui.label("");
            crate::game_ui::grid_head(ui, &tr("Now"));
            crate::game_ui::grid_head(ui, &tr("Max"));
            crate::game_ui::grid_head(ui, &tr("Base max"));
            ui.end_row();
            for (n, cur, max, base) in [("HP", "HP", "Max HP", "Base max HP"), ("MP", "MP", "Max MP", "Base max MP")] {
                ui.label(crate::i18n::tr_any(n));
                cx.cell(ui, &at(cur), 70.0);
                cx.cell(ui, &at(max), 70.0);
                if cx.get(&at(base)).is_some() {
                    cx.cell(ui, &at(base), 70.0);
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Stats")).strong());
        for k in ["Strength", "Vitality", "Magic", "Spirit", "Dexterity", "Luck"] {
            // cap: FF7 stats stop at 255
            cx.capped_attribute(ui, k, &at(k), 255.0, accent);
        }
        ui.weak(tr("Stats go up to 255. The game works out max HP/MP again from the base max and equipment, so raise the base max to make a higher maximum stick."));
        if cx.get(&at("Weapon")).is_some() {
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Equipment")).strong());
            crate::game_ui::row_grid(ui, ("ff7_equip", t, c), [14.0, 4.0], 100.0).show(ui, |ui| {
                for k in ["Weapon", "Armor", "Accessory"] {
                    cx.grid_row(ui, k, &at(k), 170.0);
                }
            });
            ui.weak(tr("Each character can hold only their own weapons."));
        }
        let limits: Vec<String> = match cx.get(&at("Limit breaks")) {
            Some(Value::Object(m)) => m.keys().cloned().collect(),
            _ => vec![],
        };
        if !limits.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Limit breaks")).strong());
            crate::game_ui::fit_grid(ui, ("ff7_limits", t, c), 4, [14.0, 4.0]).show(ui, |ui| {
                for pair in limits.chunks(2) {
                    for n in pair {
                        ui.label(n.as_str());
                        cx.cell(ui, &join(&at("Limit breaks"), n), 56.0);
                    }
                    ui.end_row();
                }
            });
        }
        for list in [crate::i18n::tx("Weapon materia"), crate::i18n::tx("Armor materia")] {
            let slots: Vec<String> = match cx.get(&at(list)) {
                Some(Value::Object(m)) => m.keys().cloned().collect(),
                _ => vec![],
            };
            if slots.is_empty() {
                continue;
            }
            ui.add_space(6.0);
            ui.label(RichText::new(crate::i18n::tr_any(list)).strong());
            crate::game_ui::fit_grid(ui, (list, t, c), 3, [14.0, 4.0]).show(ui, |ui| {
                for n in &slots {
                    // The slot's number only: "Slot 1" is a save slot in some languages.
                    ui.label(n.strip_prefix("Slot ").unwrap_or(n));
                    cx.cell(ui, &format!("{}/{n}/Type", at(list)), 150.0);
                    cx.cell(ui, &format!("{}/{n}/AP", at(list)), 100.0);
                    ui.end_row();
                }
            });
        }
    });
    let rows = |cx: &GameCtx, path: &str| -> Vec<(String, String)> {
        match cx.get(path) {
            Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join(path, k))).collect(),
            _ => vec![],
        }
    };
    let items = rows(cx, &format!("{base}/Items"));
    if !items.is_empty() {
        panel(ui, "Items", |ui| {
            let q = filter_box(ui, "ff7_items_q", tr("e.g. potion"));
            let shown: Vec<(String, String)> = items.into_iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, ("ff7_items", t), 320.0, |ui| value_rows(ui, cx, "ff7_items_grid", &shown));
            ui.weak(tr("Up to 99 of each. Give something a count to put it in the bag."));
        });
    }
    let chocobos = rows(cx, &format!("{base}/Chocobos"));
    if !chocobos.is_empty() {
        panel(ui, "Chocobos", |ui| {
            let names: Vec<String> = chocobos.iter().map(|(n, _)| trf("Stable {0}", &[&n.rsplit(' ').next().unwrap_or(n)])).collect();
            let c = tabs(ui, &format!("ff7_chocobo{t}"), &names);
            let Some((_, p)) = chocobos.get(c) else { return };
            crate::game_ui::row_grid(ui, ("ff7_chocobos", t, c), [14.0, 4.0], 100.0).show(ui, |ui| {
                for k in ["Color", "Gender", "Rating", "Speed", "Max speed", "Sprint speed", "Max sprint speed", "Stamina", "Intelligence", "Races won"] {
                    cx.grid_row(ui, k, &join(p, k), 130.0);
                }
            });
        });
    }
    let list = rows(cx, &format!("{base}/Materia"));
    if !list.is_empty() {
        panel(ui, "Materia", |ui| {
            let q = filter_box(ui, "ff7_materia_q", tr("e.g. fire"));
            let shown: Vec<(String, String)> = list
                .into_iter()
                .filter(|(_, p)| q.is_empty() || cx.text(&format!("{p}/Type")).is_some_and(|n| n.to_lowercase().contains(&q)))
                .collect();
            egui::ScrollArea::vertical().show_list(ui, ("ff7_materia", t), 320.0, |ui| {
                crate::game_ui::fit_grid(ui, ("ff7_materia_grid", t), 3, [14.0, 4.0]).show(ui, |ui| {
                    crate::game_ui::grid_head(ui, "#");
                    crate::game_ui::grid_head(ui, &tr("Materia"));
                    crate::game_ui::grid_head(ui, &tr("AP"));
                    ui.end_row();
                    for (n, p) in &shown {
                        ui.label(n.as_str());
                        cx.cell(ui, &format!("{p}/Type"), 150.0);
                        // An empty place keeps the AP of what was there; it means nothing until a type is picked.
                        if cx.text(&format!("{p}/Type")).as_deref() == Some("Empty") {
                            ui.label("");
                        } else {
                            cx.cell(ui, &format!("{p}/AP"), 100.0);
                        }
                        ui.end_row();
                    }
                });
            });
            ui.weak(tr("The materia you carry and their AP; 16,777,215 marks one as mastered. Pick a type on an empty place to add a materia (it starts mastered; lower the AP if you like)."));
        });
    }
}
