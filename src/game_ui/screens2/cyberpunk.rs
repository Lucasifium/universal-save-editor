//! Screen for Cyberpunk 2077.

use super::*;

pub fn cyberpunk(ui: &mut Ui, cx: &mut GameCtx) {
    use crate::fmt::cyberpunk::{AMMO, CHARACTER, COMPONENTS, CONSUMABLES, MILESTONES, MILESTONE_NAMES, OTHER, PERKS, QUEST, SKILLS};
    let accent = Color32::from_rgb(230, 210, 40);
    let ch = join("", CHARACTER);
    let level = cx.int(&join(&ch, "Level")).map(|l| trf("Level {0}", &[&l])).unwrap_or_else(|| "V".to_string());
    hero(ui, accent, "Cyberpunk 2077", &level, |ui| {
        cx.tile(ui, "Eurodollars", "/V/Eurodollars", accent);
        if cx.get("/Stash/Eurodollars").is_some() {
            cx.tile(ui, "Eurodollars in the stash", "/Stash/Eurodollars", accent);
        }
        for (caption, key) in [("Level", "Level"), ("Street Cred", "Street Cred")] {
            if cx.get(&join(&ch, key)).is_some() {
                cx.tile(ui, caption, &join(&ch, key), accent);
            }
        }
    });
    if let Some(Value::Object(m)) = cx.get(&ch) {
        let keys: Vec<String> = m.keys().cloned().collect();
        let order = ["Body", "Reflexes", "Technical Ability", "Intelligence", "Cool", "Unspent attribute points", "Unspent perk points", "Unspent relic points"];
        let rows: Vec<(String, String)> = order.iter().filter(|k| keys.iter().any(|x| x == *k)).map(|k| (k.to_string(), join(&ch, k))).collect();
        let read_only_points = order[5..].iter().any(|k| cx.get(&join(&ch, k)).is_some() && !cx.can_edit(&join(&ch, k)));
        let read_only_stats = ["Level", "Street Cred"].iter().chain(&order[..5]).any(|k| cx.get(&join(&ch, k)).is_some() && !cx.can_edit(&join(&ch, k)));
        panel(ui, "Character", |ui| {
            value_rows(ui, cx, "cp_char", &rows);
            ui.weak(tr("Attributes go from 3 to 20, the level to 60 and street cred to 50. A level-up gives one attribute point and one perk point; changing the level here doesn't, so raise the unspent points as well."));
            if read_only_stats {
                ui.weak(tr("Saves from patch 2.0 and older keep the level, street cred and attributes in a way that hasn't been checked, so they are shown only."));
            }
            if read_only_points {
                ui.weak(tr("A pool with no points left isn't stored in the save, so it can't be raised here: earn one point in the game first."));
            }
        });
    }
    let sk = join("", SKILLS);
    if let Some(Value::Object(m)) = cx.get(&sk) {
        let order = ["Solo", "Shinobi", "Engineer", "Netrunner", "Headhunter"];
        let rows: Vec<(String, String)> = order.iter().filter(|k| m.contains_key(**k)).map(|k| (k.to_string(), join(&sk, k))).collect();
        let read_only = rows.iter().any(|(_, p)| !cx.can_edit(p));
        panel(ui, "Skills", |ui| {
            value_rows(ui, cx, "cp_skills", &rows);
            ui.weak(tr("Skills go from 1 to 60. The game gives a skill's rewards (perk points and bonuses) as it levels up; changing the level here doesn't, and lowering it doesn't take them back."));
            if read_only {
                ui.weak(tr("A skill whose copy in the save doesn't match is shown only."));
            }
        });
    }
    let pk = join("", PERKS);
    if let Some(Value::Object(m)) = cx.get(&pk) {
        let order = ["Body", "Reflexes", "Technical Ability", "Intelligence", "Cool", "Relic"];
        let rows: Vec<(String, String)> = order.iter().filter(|k| m.contains_key(**k)).map(|k| (k.to_string(), join(&pk, k))).collect();
        panel(ui, "Perks", |ui| {
            value_rows(ui, cx, "cp_perks", &rows);
            ui.weak(tr("Perk levels bought in each attribute's tree. Shown only: buy perks in the game, which also applies their effects; raise the unspent perk points above to have more to spend."));
        });
    }
    let ms = join("", MILESTONES);
    if let Some(Value::Object(m)) = cx.get(&ms) {
        let rows: Vec<(String, String)> = MILESTONE_NAMES.iter().filter(|(_, k)| m.contains_key(*k)).map(|(_, k)| (k.to_string(), join(&ms, k))).collect();
        panel(ui, "Milestone perks", |ui| {
            value_rows(ui, cx, "cp_milestones", &rows);
            ui.weak(tr("Levels bought of the milestone perks the save holds; 0 means the perk is opened but not bought. Shown only, like the totals above."));
        });
    }
    let groups = [COMPONENTS, AMMO, CONSUMABLES, OTHER, QUEST];
    let owners: Vec<String> = ["V", "Stash"]
        .into_iter()
        .filter(|o| groups.iter().any(|g| matches!(cx.get(&join(&join("", o), g)), Some(Value::Object(m)) if !m.is_empty())))
        .map(String::from)
        .collect();
    if owners.is_empty() {
        ui.weak(tr("V's inventory has no stackable items in this save. Other values: use Value search with a number you know."));
        return;
    }
    panel(ui, "Inventory", |ui| {
        let labels: Vec<String> = owners.iter().map(|o| if o == "V" { tr("V's inventory").to_string() } else { tr("Stash").to_string() }).collect();
        let o = if owners.len() > 1 { tabs(ui, "cp_owner", &labels) } else { 0 };
        let base = join("", &owners[o]);
        let present: Vec<String> = groups
            .iter()
            .filter(|g| matches!(cx.get(&join(&base, g)), Some(Value::Object(m)) if !m.is_empty()))
            .map(|g| g.to_string())
            .collect();
        if present.is_empty() {
            ui.weak(tr("No stackable items here."));
            return;
        }
        let t = tabs(ui, &format!("cp_group{o}"), &present);
        let list = join(&base, &present[t]);
        let q = filter_box(ui, "cp_items_q", tr("Type to filter…"));
        let mut rows: Vec<(String, String)> = match cx.get(&list) {
            Some(Value::Object(m)) => m.keys().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&list, k))).collect(),
            _ => vec![],
        };
        rows.sort_by_key(|(k, _)| k.to_lowercase());
        egui::ScrollArea::vertical().show_list(ui, ("cp_items_s", o, t), 380.0, |ui| value_rows(ui, cx, &format!("cp_it{o}_{t}"), &rows));
        match present[t].as_str() {
            AMMO => {
                ui.weak(tr("V carries at most 1,000 handgun and heavy ammo, 200 shotgun and 100 sniper ammo."));
            }
            QUEST => {
                ui.weak(tr("Shown only: the story checks for these, so their counts aren't changed."));
            }
            _ => {}
        }
        ui.weak(tr("Each item's count. Only items V already has are listed; crafting specs and items without a known name are left out."));
    });
}
