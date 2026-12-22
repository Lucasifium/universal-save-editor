//! Clair Obscur: Expedition 33 (`EXPEDITION_*.sav`, an Unreal Engine save): gold, play time,
//! each party member's level, experience, attribute points and Lumina from Colours of
//! Lumina, pictos and weapons with their levels, outfits, hairstyles and the item counts.
//! What the save doesn't hold yet comes from `fmt/expedition33.rs` ("Add pictos" and so on).
//! Property names carry a generated suffix (`CurrentLevel_49_97AB…`), so values are found by
//! the part before it.

use crate::i18n::{tr, trf};
use super::screens2::{filter_box, value_rows};
use super::{columns, fact, grid_head, hero, name_tabs, panel, quick_button, row_columns, tabs, words, GameCtx};
use crate::fmt::expedition33::{is, learned, levels, name_of, TOP_LEVEL};
use crate::fmt::expedition33_tables::{PICTOS, WEAPONS};
use crate::json_view::pointer_escape;
use crate::widgets::{checkbox, ListBox};
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

fn keys(cx: &GameCtx, p: &str) -> Vec<String> {
    match cx.get(p) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    }
}

/// The full key under `base` that starts with `prefix` followed by `_` and a number.
fn find(cx: &GameCtx, base: &str, prefix: &str) -> Option<String> {
    keys(cx, base).into_iter().find(|k| is(k, prefix))
}

/// Is this inventory entry shown in another tab (a picto, a weapon or something to wear)?
fn elsewhere(id: &str) -> bool {
    ["Skin", "Face", "Hair", "Outfit"].iter().any(|p| id.starts_with(p))
        || PICTOS.iter().map(|e| e.0).chain(WEAPONS.iter().map(|e| e.1)).any(|e| e.eq_ignore_ascii_case(id))
}

/// A picto or weapon: its name, where its level is, and where its Lumina's lesson is.
struct Gear {
    name: String,
    level: String,
    owned: bool,
    learnt: Option<String>,
    steps: Option<String>,
}

/// `ids` with the level each has in this save, or the place to add it.
fn gear(cx: &GameCtx, ids: impl Iterator<Item = (&'static str, &'static str)>, add: &str) -> Vec<Gear> {
    let at = |list: &str, all: Vec<(usize, String, String)>| -> std::collections::HashMap<String, (String, String)> {
        all.into_iter().map(|(i, id, key)| (id.to_ascii_lowercase(), (format!("/{list}/{i}"), key))).collect()
    };
    let (levels, lessons) = (at("WeaponProgressions", levels(cx.root)), at("PassiveEffectsProgressions", learned(cx.root)));
    let mut out: Vec<Gear> = ids
        .filter_map(|(id, name)| {
            let id = id.to_ascii_lowercase();
            let had = levels.get(&id).map(|(base, key)| join(base, key));
            let owned = had.is_some();
            let level = had.unwrap_or_else(|| join(add, name));
            cx.get(&level)?;
            let lesson = lessons.get(&id);
            let new = Some(join("/Learn pictos", name)).filter(|p| cx.get(p).is_some());
            Some(Gear {
                name: name.to_string(),
                level,
                owned,
                learnt: lesson.map(|(base, key)| join(base, key)).or(new),
                steps: lesson.and_then(|(base, _)| Some(join(base, &find(cx, base, "LearntSteps")?))),
            })
        })
        .collect();
    out.sort_by(|a, b| super::simple::natural_cmp(&a.name, &b.name));
    out
}

/// Marks a picto's Lumina as learned or not. It takes four wins, which the save counts.
fn learn(cx: &mut GameCtx, g: &Gear, on: bool) {
    if let Some(p) = &g.learnt {
        cx.set(p, on.into());
    }
    if let Some(p) = &g.steps {
        cx.set(p, if on { cx.int(p).unwrap_or(0).max(4) } else { 0 }.into());
    }
}

fn pictos(ui: &mut Ui, cx: &mut GameCtx) {
    let mut rows = gear(cx, PICTOS.iter().copied(), "/Add pictos");
    let has = |cx: &GameCtx, g: &Gear| g.owned || cx.int(&g.level).unwrap_or(0) > 0;
    let missing: Vec<&Gear> = rows.iter().filter(|g| !has(cx, g)).collect();
    if !missing.is_empty() && quick_button(ui, tr("Get all pictos"), tr("Adds every picto you don't have, at level 1.")) {
        for g in missing {
            cx.set(&g.level, 1.into());
        }
    }
    let lessons: Vec<&Gear> = rows.iter().filter(|g| has(cx, g) && g.learnt.as_ref().is_some_and(|p| !cx.flag(p) && cx.can_edit(p))).collect();
    if !lessons.is_empty() && quick_button(ui, tr("Learn all pictos you have"), tr("Marks the Lumina of each picto you have as learned.")) {
        for g in lessons {
            learn(cx, g, true);
        }
    }
    let q = filter_box(ui, "e33_pictos", tr("Type to filter…"));
    rows.retain(|g| q.is_empty() || g.name.to_lowercase().contains(&q));
    egui::ScrollArea::vertical().show_list(ui, "e33_picto_list", 520.0, |ui| {
        row_columns(ui, 400.0, rows.len(), |ui, range, col| {
            egui::Grid::new(("e33_pictos", col)).num_columns(3).spacing([12.0, 4.0]).striped(true).show(ui, |ui| {
                for h in [tr("Name"), tr("Level"), tr("Learned")] {
                    grid_head(ui, h);
                }
                ui.end_row();
                for g in &rows[range] {
                    ui.label(&g.name); // i18n-ok: the game's own name
                    cx.compact(ui, &g.level, 60.0);
                    if let Some(p) = &g.learnt {
                        let mut on = cx.flag(p);
                        let can = cx.can_edit(p) && (on || has(cx, g));
                        if ui.add_enabled_ui(can, |ui| crate::widgets::named(checkbox(ui, &mut on, ""), egui::WidgetType::Checkbox, tr("Learned"))).inner.changed() {
                            learn(cx, g, on);
                        }
                    }
                    ui.end_row();
                }
            });
        });
    });
    ui.weak(tr("Pick a level for a picto you don't have to add it. A learned picto can be used as a Lumina by everyone."));
}

/// Weapons with a tab for each character; a weapon the save doesn't hold is at level 0.
fn weapons(ui: &mut Ui, cx: &mut GameCtx) {
    let mut who: Vec<String> = WEAPONS.iter().map(|e| e.0.to_string()).collect();
    who.dedup();
    let who = &who[name_tabs(ui, "e33_weapons", &who).min(who.len() - 1)];
    let rows = gear(cx, WEAPONS.iter().filter(|e| e.0 == who).map(|e| (e.1, e.2)), &join("/Add weapons", who));
    let missing: Vec<&Gear> = rows.iter().filter(|g| !g.owned && cx.int(&g.level) == Some(0)).collect();
    if !missing.is_empty() && quick_button(ui, tr("Get all weapons"), tr("Adds every weapon in the open tab that you don't have, at level 1.")) {
        for g in missing {
            cx.set(&g.level, 1.into());
        }
    }
    let rows: Vec<(String, String)> = rows.into_iter().map(|g| (g.name, g.level)).collect();
    value_rows(ui, cx, "e33_weapon_rows", &rows);
    ui.weak(trf("Pick a level for a weapon you don't have to add it. Weapons go up to level {0}.", &[&TOP_LEVEL]));
}

/// What each character can still be given to wear.
fn wear(ui: &mut Ui, cx: &mut GameCtx, base: &str, all: &str) {
    let who = keys(cx, base);
    let who = &who[name_tabs(ui, base, &who).min(who.len() - 1)];
    super::ff12::ticks(ui, cx, &join(base, who), all);
    ui.weak(tr("Only the ones you don't have yet are listed."));
}

fn attribute(key: &str) -> String {
    // The game stores these as "ECharacterAttribute::NewEnumeratorN". The names behind N are
    // from Infarctus/CO-E33_Save_editor (GPL-3.0), `src/types/enums.ts`; 2 is never saved.
    match key.rsplit("NewEnumerator").next().and_then(|n| n.parse::<u32>().ok()) {
        Some(0) => "Vitality".into(),
        Some(1) => "Might".into(),
        Some(2) => "Intelligence (unused)".into(),
        Some(3) => "Agility".into(),
        Some(4) => "Defense".into(),
        Some(5) => "Luck".into(),
        Some(n) => trf("Attribute {0}", &[&n]),
        None => words(key),
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(190, 150, 90);
    let members = keys(cx, "/CharactersCollection");
    let mut sub = vec!["Clair Obscur: Expedition 33".to_string()];
    if let Some(m) = cx.text("/CurrentCharacterWorld").filter(|m| !m.is_empty()) {
        sub.push(trf("playing {0}", &[&m]));
    }
    if let Some(Value::Number(t)) = cx.get("/TimePlayed") {
        if let Some(s) = t.as_f64() {
            sub.push(trf("{0} h played", &[&format!("{:.0}", s / 3600.0)]));
        }
    }
    hero(ui, accent, "Expedition 33", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Gold", "/Gold", accent);
        fact(ui, "Party members", &members.len().to_string(), accent);
    });
    let mut names = members.clone();
    names.push("Items".into());
    for (name, there) in [
        ("Pictos", cx.get("/WeaponProgressions").is_some()),
        ("Weapons", cx.get("/WeaponProgressions").is_some()),
        ("Outfits", cx.get("/Add outfits").is_some()),
        ("Hairstyles", cx.get("/Add hairstyles").is_some()),
    ] {
        if there {
            names.push(name.into());
        }
    }
    let t = tabs(ui, "e33_tabs", &names);
    if t < members.len() {
        let base = join("/CharactersCollection", &members[t]);
        columns(ui, 360.0, 2, |ui, i| {
            if i == 0 {
                panel(ui, "Level and vitals", |ui| {
                    egui::Grid::new(("e33_char", &base)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        for (label, prefix) in [
                            ("Level", "CurrentLevel"),
                            ("Experience", "CurrentExperience"),
                            ("Available action points", "AvailableActionPoints"),
                            ("Current HP", "CurrentHP"),
                            ("Current MP", "CurrentMP"),
                            ("Lumina from Colours of Lumina", "LuminaFromConsumables"),
                        ] {
                            if let Some(k) = find(cx, &base, prefix) {
                                cx.grid_row(ui, label, &join(&base, &k), 110.0);
                            }
                        }
                    });
                    ui.weak(tr("Levels don't follow experience by themselves: set both."));
                });
            } else if let Some(k) = find(cx, &base, "AssignedAttributePoints") {
                let ab = join(&base, &k);
                panel(ui, "Attribute points", |ui| {
                    egui::Grid::new(("e33_attr", &base)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        for a in keys(cx, &ab) {
                            cx.grid_row(ui, &attribute(&a), &join(&ab, &a), 90.0);
                        }
                    });
                });
            }
        });
        return;
    }
    match names[t].as_str() {
        "Pictos" => panel(ui, "Pictos", |ui| pictos(ui, cx)),
        "Weapons" => panel(ui, "Weapons", |ui| weapons(ui, cx)),
        "Outfits" => panel(ui, "Outfits", |ui| wear(ui, cx, "/Add outfits", tr("Get all outfits"))),
        "Hairstyles" => panel(ui, "Hairstyles", |ui| wear(ui, cx, "/Add hairstyles", tr("Get all hairstyles"))),
        _ => panel(ui, "Items", |ui| {
            let mut rows: Vec<(String, String)> =
                keys(cx, "/InventoryItems").into_iter().filter(|k| !elsewhere(k)).map(|k| (name_of(&k).map_or_else(|| words(&k), String::from), join("/InventoryItems", &k))).collect();
            rows.extend(keys(cx, "/Add items").into_iter().map(|k| (k.clone(), join("/Add items", &k))));
            rows.sort();
            value_rows(ui, cx, "e33_items", &rows);
        }),
    }
}
