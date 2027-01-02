//! Brotato: the run in progress, and what the progress file has unlocked.

use super::unlocks::{sets_in_use, ticks, Thing, Ticks};
use super::{hero, note_edited, panel, quick_button, row_columns, row_grid, tabs, GameCtx};
use crate::fmt::brotato_names::{hash, CHARACTERS, ITEMS, SETS, WEAPONS};
use crate::i18n::{tr, trf};
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(222, 150, 60);

/// The stats shown on the game's own stat list, by the key a save files them under.
const STATS: [(&str, &str); 17] = [
    ("stat_max_hp", "Max HP"),
    ("stat_hp_regeneration", "HP Regeneration"),
    ("stat_lifesteal", "Life Steal"),
    ("stat_percent_damage", "Damage"),
    ("stat_melee_damage", "Melee Damage"),
    ("stat_ranged_damage", "Ranged Damage"),
    ("stat_elemental_damage", "Elemental Damage"),
    ("stat_attack_speed", "Attack Speed"),
    ("stat_crit_chance", "Crit Chance"),
    ("stat_engineering", "Engineering"),
    ("stat_range", "Range"),
    ("stat_armor", "Armor"),
    ("stat_dodge", "Dodge"),
    ("stat_speed", "Speed"),
    ("stat_luck", "Luck"),
    ("stat_harvesting", "Harvesting"),
    ("stat_curse", "Curse"),
];

/// The highest Danger level a character can be set to play.
const TOP_DANGER: i64 = 5;

const ZONES: [&str; 3] = ["Crash Zone", "The Abyss", "The Jungle"];

/// A Brotato save: the progress file, the run file, or an older one holding both.
pub fn looks(v: &Value) -> bool {
    let progress = v.get("characters_unlocked").is_some_and(Value::is_array) && v.get("difficulties_unlocked").is_some_and(Value::is_array) && v.get("weapons_unlocked").is_some();
    progress || v.pointer("/current_run_state/players_data/0/effects").is_some()
}

/// Whether ids are written as numbers, as every file since version 3 does.
fn numbered(cx: &GameCtx) -> bool {
    cx.int("/version").is_some_and(|v| v >= 3)
}

fn id_value(id: &str, numbered: bool) -> Value {
    if numbered {
        Value::from(hash(id))
    } else {
        Value::from(id)
    }
}

fn things(table: &[(&str, &str, u8)], numbered: bool) -> Vec<Thing> {
    table.iter().map(|&(id, name, set)| (id_value(id, numbered), name.to_string(), set as usize)).collect()
}

/// The name of an id written either way; one we don't know is shown as it is.
fn name_of(table: &[(&'static str, &'static str, u8)], id: &Value) -> String {
    let known = table.iter().find(|t| id.as_str() == Some(t.0) || id.as_u64() == Some(hash(t.0).into()));
    known.map_or_else(|| id.as_str().map_or_else(|| id.to_string(), str::to_string), |t| t.1.to_string())
}

/// Where a run keeps a stat: under its name, or under its number.
fn stat_path(cx: &GameCtx, player: &str, key: &str) -> Option<String> {
    [key.to_string(), hash(key).to_string()].into_iter().map(|k| format!("{player}/effects/{k}")).find(|p| cx.get(p).is_some_and(Value::is_number))
}

fn run(ui: &mut Ui, cx: &mut GameCtx) {
    let base = "/current_run_state";
    let players = cx.get("/current_run_state/players_data").and_then(Value::as_array).map_or(0, Vec::len);
    if players == 0 {
        return;
    }
    panel(ui, "Run", |ui| {
        let mut n = 0;
        if players > 1 {
            let names: Vec<String> = (1..=players).map(|n| trf("Player {0}", &[&n])).collect();
            n = tabs(ui, "brotato_player", &names);
        }
        let p = format!("{base}/players_data/{n}");
        if let Some(c) = cx.get(&format!("{p}/current_character")) {
            ui.strong(name_of(&CHARACTERS, c)); // i18n-ok: the game's own name
        }
        let mut rows = vec![
            ("Materials", format!("{p}/gold")),
            ("Level", format!("{p}/current_level")),
            ("XP", format!("{p}/current_xp")),
            ("Current HP", format!("{p}/current_health")),
            ("Wave", format!("{base}/current_wave")),
            ("Bagged materials", format!("{base}/bonus_gold")),
        ];
        rows.retain(|r| cx.get(&r.1).is_some());
        grid(ui, cx, "brotato_run", &rows);
    });
    panel(ui, "Stats", |ui| {
        let mut n = 0;
        if players > 1 {
            let names: Vec<String> = (1..=players).map(|n| trf("Player {0}", &[&n])).collect();
            n = tabs(ui, "brotato_player", &names);
        }
        let p = format!("{base}/players_data/{n}");
        let rows: Vec<(&str, String)> = STATS.iter().filter_map(|s| Some((s.1, stat_path(cx, &p, s.0)?))).collect();
        grid(ui, cx, "brotato_stats", &rows);
        ui.weak(tr("These are the stats before the bonuses a weapon class or an item works out during a wave."));
    });
}

fn grid(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(&str, String)]) {
    row_columns(ui, 280.0, rows.len(), |ui, range, col| {
        row_grid(ui, (id, col), [14.0, 4.0], 90.0).show(ui, |ui| {
            for (label, p) in &rows[range] {
                cx.grid_row(ui, label, p, 90.0);
            }
        });
    });
}

/// The highest Danger level each character can play, per map.
fn danger(ui: &mut Ui, cx: &mut GameCtx) {
    let list = "/difficulties_unlocked";
    let Some(all) = cx.get(list).and_then(Value::as_array).cloned() else { return };
    let mut rows: Vec<(String, Vec<Option<String>>)> = vec![];
    for (n, c) in all.iter().enumerate() {
        let Some(zones) = c.get("zones_difficulty_info").and_then(Value::as_array) else { continue };
        let at = |zone: usize| {
            let i = zones.iter().position(|z| z.get("zone_id").and_then(Value::as_u64) == Some(zone as u64))?;
            let p = format!("{list}/{n}/zones_difficulty_info/{i}/max_selectable_difficulty");
            cx.int(&p).is_some().then_some(p)
        };
        rows.push((name_of(&CHARACTERS, &c["character_id"]), (0..ZONES.len()).map(at).collect()));
    }
    rows.sort_by_key(|r| r.0.to_lowercase());
    let zones: Vec<usize> = (0..ZONES.len()).filter(|&z| rows.iter().any(|r| r.1[z].is_some())).collect();
    if zones.is_empty() {
        return;
    }
    panel(ui, "Danger levels", |ui| {
        if quick_button(ui, tr("Unlock Danger 5 for all characters"), tr("Every character in the save can be played on any Danger level, on every map listed for them.")) {
            for p in rows.iter().flat_map(|r| r.1.iter().flatten()) {
                if cx.int(p).is_some_and(|v| v < TOP_DANGER) {
                    cx.set(p, Value::from(TOP_DANGER));
                }
            }
        }
        let out = egui::ScrollArea::both().show_list(ui, "brotato_danger", 460.0, |ui| {
            egui::Grid::new("brotato_danger_grid").num_columns(1 + zones.len()).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                let mut heads = vec![tr("Character")];
                heads.extend(zones.iter().map(|&z| ZONES[z]));
                widgets::header_row(ui, "brotato_danger", heads);
                for (name, paths) in &rows {
                    ui.label(name); // i18n-ok: the game's own name
                    for &z in &zones {
                        let Some(p) = &paths[z] else {
                            ui.weak("\u{2013}");
                            continue;
                        };
                        let was = cx.int(p).unwrap_or(0);
                        let mut v = was;
                        if cx.modified(p) {
                            note_edited(ui);
                        }
                        let r = crate::number_input::drag(ui, crate::number_input::drag_value(&mut v).range(0..=TOP_DANGER).clamp_existing_to_range(false).speed(0.05));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{name}, {}", ZONES[z])));
                        if v != was {
                            cx.set(p, Value::from(v));
                        }
                    }
                    ui.end_row();
                }
            });
        });
        widgets::sticky_headers(ui, "brotato_danger", out.inner_rect);
        ui.weak(tr("The highest Danger level each character can be started on. The game goes up to Danger 5."));
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    hero(ui, ACCENT, "Brotato", "", |ui| {
        cx.tile(ui, "Materials", "/current_run_state/players_data/0/gold", ACCENT);
        cx.tile(ui, "Wave", "/current_run_state/current_wave", ACCENT);
        cx.tile(ui, "Enemies killed", "/data/enemies_killed", ACCENT);
        cx.tile(ui, "Runs won", "/data/run_won", ACCENT);
    });
    run(ui, cx);
    let n = numbered(cx);
    let (characters, items, weapons) = (things(&CHARACTERS, n), things(&ITEMS, n), things(&WEAPONS, n));
    let used = sets_in_use(cx, SETS.len(), &[("characters_unlocked", &characters), ("items_unlocked", &items), ("weapons_unlocked", &weapons)]);
    let all_tip = tr("Covers the base game and every expansion this save already has something from.");
    let sets = [SETS[0], SETS[1], tr("Newer additions")];
    let plain = Ticks { title: "", key: "", also: None, things: &[], sets: &sets, fixed: "", note: "" };
    let t = Ticks { title: "Characters", key: "characters_unlocked", things: &characters, note: tr("A ticked character can be picked for a run."), ..plain };
    ticks(ui, cx, &t, &used, Some((tr("Unlock all characters"), all_tip)));
    let t = Ticks { title: "Items", key: "items_unlocked", things: &items, note: tr("A ticked item can turn up in the shop and in crates."), ..plain };
    ticks(ui, cx, &t, &used, Some((tr("Unlock all items"), all_tip)));
    let t = Ticks { title: "Weapons", key: "weapons_unlocked", things: &weapons, note: tr("A ticked weapon can turn up in the shop."), ..plain };
    ticks(ui, cx, &t, &used, Some((tr("Unlock all weapons"), all_tip)));
    danger(ui, cx);
    let mut rows: Vec<(&str, String)> = [
        ("Enemies killed", "enemies_killed"),
        ("Enemies killed from afar", "enemies_killed_far_away"),
        ("Materials collected", "materials_collected"),
        ("Trees killed", "trees_killed"),
        ("Steps taken", "steps_taken"),
        ("Runs started", "run_started"),
        ("Runs won", "run_won"),
        ("Dig sites dug up", "dig_sites_dug_up"),
    ]
    .map(|(l, k)| (l, format!("/data/{k}")))
    .into();
    rows.retain(|r| cx.get(&r.1).is_some());
    if !rows.is_empty() {
        panel(ui, "Records", |ui| grid(ui, cx, "brotato_data", &rows));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ids_hash_the_way_the_game_does() {
        assert_eq!(hash("stat_max_hp"), 1880215261);
        assert_eq!(hash("character_well_rounded"), 2999934837);
        assert_eq!(id_value("character_old", false), json!("character_old"));
        assert_eq!(name_of(&CHARACTERS, &json!(2999934837u32)), "Well-Rounded");
        assert_eq!(name_of(&CHARACTERS, &json!("character_one_arm")), "One-Armed");
        assert_eq!(name_of(&CHARACTERS, &json!(12)), "12");
    }

    #[test]
    fn both_files_are_recognised() {
        assert!(looks(&json!({"characters_unlocked": [], "difficulties_unlocked": [], "weapons_unlocked": []})));
        assert!(looks(&json!({"current_run_state": {"players_data": [{"effects": {}}]}})));
        assert!(!looks(&json!({"characters_unlocked": [], "current_run_state": {"has_run_state": false}})));
    }
}
