//! Screen for Persona 5 Strikers.

use super::*;

pub fn p5s(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(220, 30, 40);
    let slots: Vec<String> = keys(cx, "").into_iter().filter(|k| cx.get(&join(&join("", k), "Money")).is_some()).collect();
    if slots.is_empty() {
        return;
    }
    let names: Vec<String> = slots.iter().map(|s| trf("Save slot {0}", &[&s.trim_start_matches(|c: char| !c.is_ascii_digit())])).collect();
    let t = tabs(ui, "p5s_slot", &names);
    let base = join("", &slots[t]);
    hero(ui, accent, "Persona 5 Strikers", &names[t], |ui| {
        cx.tile(ui, "Money", &join(&base, "Money"), accent);
        cx.tile(ui, "Persona points", &join(&base, "Persona points"), accent);
        cx.tile(ui, "Unspent BOND points", &join(&base, "Unspent BOND points"), accent);
    });
    // Without its party and Personas a slot still has its items.
    let mut pages = vec!["Items".to_string()];
    if cx.get(&join(&base, "Personas")).is_some() {
        pages.splice(0..0, ["Party".to_string(), "Personas".into(), "Compendium".into()]);
    }
    match pages[crate::game_ui::pages(ui, "p5s_tab", &pages)].as_str() {
        "Party" => p5s_party(ui, cx, &base),
        "Personas" => p5s_personas(ui, cx, &base),
        "Compendium" => persona_compendium(ui, cx, &base, accent),
        _ => {
            const ORDER: [&str; 9] = ["Consumables", "Ailment remedies", "Incenses", "Cooking ingredients", "Skill cards", "Weapons", "Armour", "Accessories", "Treasures"];
            persona_items(ui, cx, &base, "p5s_items", &ORDER, tr("How many of each item you carry, up to 99. Equipped gear isn't counted."));
        }
    }
}

/// The item categories of the Persona 5 Strikers save, listed so their names are translated.
#[allow(dead_code)] // read by the translation test
const P5S_CATEGORIES: [&str; 2] = [crate::i18n::tx("Cooking ingredients"), crate::i18n::tx("Ailment remedies")];

fn p5s_party(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let list = join(base, "Party");
    let party: Vec<(String, String)> = keys(cx, &list).into_iter().map(|k| (crate::i18n::tr_any(&k).to_string(), join(&list, &k))).collect();
    panel(ui, "Party", |ui| {
        ui.weak(tr("Setting a level also sets the experience it starts at. Futaba always has the protagonist's level."));
        ui.add_space(4.0);
        p5s_levels(ui, cx, "p5s_party", &party);
    });
    let others: Vec<(String, String)> = party.into_iter().filter(|(_, p)| cx.get(&join(p, "Skill 1")).is_some()).collect();
    panel(ui, "Skills", |ui| persona_names(ui, cx, "p5s_party_skills", &others, false));
}

fn p5s_personas(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let list = join(base, "Carried");
    let slots: Vec<(String, String)> = keys(cx, &list).into_iter().map(|k| (cx.text(&join(&list, &k)).unwrap_or_default(), join(&list, &k))).collect();
    let all = join(base, "Personas");
    let mut held: Vec<(String, String)> = slots.iter().filter(|(n, _)| n != "None").map(|(n, _)| (n.clone(), join(&all, n))).collect();
    if slots.is_empty() {
        // The list couldn't be read: every Persona's level and skills instead.
        held = keys(cx, &all).into_iter().map(|n| (n.clone(), join(&all, &n))).collect();
    }
    let carried = |ui: &mut Ui, cx: &mut GameCtx| {
        ui.weak(tr("Pick a Persona in the empty place to add it, or None to let the last one go. The one in use has to stay."));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            // The filled places and the next empty one.
            for (_, p) in slots.iter().take(held.len() + 1) {
                cx.compact(ui, p, 150.0);
            }
        });
    };
    if !slots.is_empty() {
        panel(ui, "Personas you carry", |ui| carried(ui, cx));
    }
    panel(ui, "Level and skills", |ui| {
        let skills = skill_widths(ui, cx, held.iter().map(|(_, p)| p.as_str()));
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("p5s_personas_s").show_wide(ui, |ui| {
            egui::Grid::new("p5s_personas").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Persona"));
                ui.strong(tr("Level"));
                ui.strong(tr("Experience"));
                for i in 1..=8 {
                    ui.strong(trf("Skill {0}", &[&i]));
                }
                ui.end_row();
                for (name, p) in &held {
                    ui.label(name); // i18n-ok: a name from the game
                    cx.compact(ui, &join(p, "Level"), 44.0);
                    cx.compact(ui, &join(p, "Experience"), 90.0);
                    for i in 1..=8 {
                        cx.compact(ui, &join(p, &format!("Skill {i}")), skills[i - 1]);
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Setting a level also sets the experience it starts at. Skills fill up from the first slot, and only the last one can be removed."));
    });
}

fn p5s_levels(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(String, String)]) {
    egui::Grid::new(id).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
        ui.label("");
        ui.strong(tr("Persona"));
        ui.strong(tr("Level"));
        ui.strong(tr("Experience"));
        ui.end_row();
        for (label, p) in rows {
            ui.label(label); // i18n-ok: a name from the save, or already translated
            ui.label(cx.text(&join(p, "Persona")).unwrap_or_default()); // i18n-ok: a name from the game
            cx.compact(ui, &join(p, "Level"), 44.0);
            cx.compact(ui, &join(p, "Experience"), 90.0);
            ui.end_row();
        }
    });
}
