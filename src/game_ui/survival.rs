//! Wasteland 3 (the party of rangers, money and inventory) and Valheim characters
//! (vitals, skills and inventory). Values are found by name and left out when a save
//! doesn't have them.

use crate::i18n::{tr, trf};
use super::{columns, fact, fmt_num, hero, panel, tabs, GameCtx};
use crate::json_view::pointer_escape;
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, RichText, Ui};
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

/// A filter box remembered under `id`; returns the lowercase query.
fn filter(ui: &mut Ui, id: &str, hint: &str) -> String {
    let sid = egui::Id::new(("survival_filter", id));
    let mut q = ui.data(|d| d.get_temp::<String>(sid)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label(tr("Filter:"));
        ui.add(egui::TextEdit::singleline(&mut q).hint_text(hint).desired_width(220.0));
    });
    ui.data_mut(|d| d.insert_temp(sid, q.clone()));
    q.to_lowercase()
}

/// "Name  [quantity]" rows for every entry of the object at `base`, in columns.
fn amount_rows(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str, query: &str) {
    let names: Vec<String> = keys(cx, base).into_iter().filter(|k| query.is_empty() || k.to_lowercase().contains(query)).collect();
    if names.is_empty() {
        ui.weak(tr("Nothing here."));
        return;
    }
    let rows: Vec<(String, String)> = names.iter().map(|n| (n.clone(), join(base, n))).collect();
    super::fit_rows(ui, cx, id, &rows, 80.0, 84.0);
}

// ------------------------------------------------------------------ Wasteland 3

const W3_ATTRIBUTES: [&str; 7] = ["Coordination", "Luck", "Awareness", "Strength", "Speed", "Intelligence", "Charisma"];

pub fn wasteland3(ui: &mut Ui, cx: &mut GameCtx) {
    // Desert sand and ranger rust.
    let accent = Color32::from_rgb(201, 122, 52);
    let place = cx.text("/Save/Location").unwrap_or_default();
    let version = cx.text("/Save/Version").map(|v| trf("version {0}", &[&v])).unwrap_or_default();
    let sub: Vec<String> = [place, version].into_iter().filter(|s| !s.is_empty()).collect();
    // Rangers in the party first, then any on the bench.
    let mut members: Vec<(String, String)> = keys(cx, "/Rangers").into_iter().map(|k| (k.clone(), join("/Rangers", &k))).collect();
    members.extend(keys(cx, "/Bench").into_iter().map(|k| (trf("{0} (bench)", &[&k]), join("/Bench", &k))));
    hero(ui, accent, "Wasteland 3", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Money (scrap)", "/Party/Money", accent);
        fact(ui, "Rangers", &members.len().to_string(), accent);
        let items = keys(cx, "/Inventory").len() + keys(cx, "/Party stash").len();
        fact(ui, "Item stacks", &fmt_num(items as f64), accent);
    });
    if !members.is_empty() {
        let names: Vec<String> = members.iter().map(|m| m.0.clone()).collect();
        let t = tabs(ui, "w3_ranger", &names);
        let base = members[t].1.clone();
        let at = |k: &str| join(&base, k);
        columns(ui, 360.0, 2, |ui, col| {
            if col == 0 {
                panel(ui, "Attributes", |ui| {
                    for a in W3_ATTRIBUTES {
                        // cap: Wasteland 3 attributes stop at 10
                        cx.capped_attribute(ui, a, &at(a), 10.0, accent);
                    }
                    ui.add_space(4.0);
                    ui.weak(tr("Attributes run from 1 to 10 in the game."));
                });
            } else {
                panel(ui, "Ranger", |ui| {
                    egui::Grid::new(("w3_prog", t)).num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                        for k in ["Level", "XP", "Hit points", "Attribute points", "Skill points", "Perk points"] {
                            cx.grid_row(ui, k, &at(k), if k == "XP" { 110.0 } else { 70.0 });
                        }
                    });
                    ui.add_space(4.0);
                    ui.weak(tr("Hit points are the current value; the game works out the maximum from level and attributes. Unspent points are spent in the game."));
                });
            }
        });
        let skills = keys(cx, &at("Skills"));
        if !skills.is_empty() {
            panel(ui, "Skills", |ui| {
                columns(ui, 300.0, skills.len(), |ui, i| {
                    // cap: Wasteland 3 skills stop at 10
                    cx.capped_attribute(ui, &wasteland3_skill(&skills[i]), &join(&at("Skills"), &skills[i]), 10.0, accent);
                });
                ui.weak(tr("Only the skills a ranger has put points in are saved. A skill the editor has no name for shows its number."));
            });
        }
        if let Some(Value::Array(perks)) = cx.get(&at("Perks")).cloned() {
            let list: Vec<String> = perks.iter().filter_map(Value::as_str).map(str::to_string).collect();
            if !list.is_empty() {
                panel(ui, "Perks and quirks", |ui| {
                    ui.label(RichText::new(list.join(", ")).color(ui.visuals().weak_text_color()));
                });
            }
        }
        if !keys(cx, &at("Equipment")).is_empty() {
            panel(ui, "Equipped", |ui| amount_rows(ui, cx, &format!("w3_eq{t}"), &at("Equipment"), ""));
        }
    }
    if cx.get("/Party/Fame").is_some() || !keys(cx, "/Reputation").is_empty() {
        panel(ui, "Fame and reputation", |ui| {
            if cx.get("/Party/Fame").is_some() {
                cx.row_fixed(ui, "Fame", "/Party/Fame", 160.0, 90.0);
            }
            for k in keys(cx, "/Reputation") {
                cx.row_fixed(ui, &k, &join("/Reputation", &k), 160.0, 90.0);
            }
            ui.weak(tr("Standing with each faction (negative is hated). The game may clamp values outside its own range."));
        });
    }
    let story = keys(cx, "/Story values");
    if !story.is_empty() {
        panel(ui, "Story values", |ui| {
            super::screens2::story_guard(ui, |ui| {
                egui::CollapsingHeader::new(crate::i18n::trf("{0} quest and tutorial records", &[&story.len()])).id_salt("w3_story").show(ui, |ui| {
                    let q = filter(ui, "w3_story", "name");
                    for k in story {
                        if q.is_empty() || k.to_lowercase().contains(&q.to_lowercase()) {
                            cx.row_fixed(ui, &k, &join("/Story values", &k), 380.0, 70.0);
                        }
                    }
                    ui.weak(tr("The game's own quest counters. Changing one can skip or repeat a scene; keep the backup."));
                });
            });
        });
    }
    for (title, base) in [("Inventory", "/Inventory"), ("Party stash", "/Party stash")] {
        if cx.get(base).is_none() {
            continue;
        }
        panel(ui, title, |ui| {
            let q = filter(ui, base, tr("Type to filter…"));
            amount_rows(ui, cx, base, base, &q);
        });
    }
    ui.weak(tr("Items are shown by their template name. Changing money, levels or XP updates the save only; the save list's summary updates the next time the game saves."));
}

// ------------------------------------------------------------------ Valheim

pub fn valheim(ui: &mut Ui, cx: &mut GameCtx) {
    // Fjord blue and rune gold.
    let accent = Color32::from_rgb(72, 118, 150);
    let gold = Color32::from_rgb(196, 160, 72);
    let name = cx.text("/Character/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| "Viking".into());
    let mut sub = vec![];
    if let Some(v) = cx.int("/Character/Profile version") {
        sub.push(crate::i18n::trf("profile version {0}", &[&v]));
    }
    if let Some(gp) = cx.text("/Vitals/Guardian power").filter(|s| !s.is_empty()) {
        sub.push(gp.trim_start_matches("GP_").to_string());
    }
    let items = keys(cx, "/Inventory");
    let coins: Vec<String> = items.iter().filter(|k| *k == "Coins" || k.starts_with("Coins (")).map(|k| join(&join("/Inventory", k), "Stack")).collect();
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        match coins.len() {
            0 => fact(ui, "Gold (Coins)", "0", gold),
            1 => cx.tile(ui, "Gold (Coins)", &coins[0], gold),
            _ => {
                let total: i64 = coins.iter().filter_map(|p| cx.int(p)).sum();
                fact(ui, "Gold (all Coins stacks)", &fmt_num(total as f64), gold);
            }
        }
        cx.tile(ui, "Health", "/Vitals/Health", accent);
        cx.tile(ui, "Stamina", "/Vitals/Stamina", accent);
    });
    if let Some(why) = cx.text("/Character/Read-only") {
        panel(ui, "Read-only", |ui| {
            ui.label(crate::i18n::tr_any(&why));
        });
        return;
    }
    columns(ui, 340.0, 2, |ui, col| {
        if col == 0 {
            panel(ui, "Vitals", |ui| {
                egui::Grid::new("vh_vitals").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                    cx.grid_row(ui, "Health", "/Vitals/Health", 90.0);
                    cx.grid_row(ui, "Stamina", "/Vitals/Stamina", 90.0);
                });
                if let Some(m) = cx.num("/Vitals/Max health") {
                    ui.label(trf("Max health {0}", &[&(fmt_num(m))]));
                }
                if let Some(Value::Array(f)) = cx.get("/Vitals/Foods eaten") {
                    let f: Vec<&str> = f.iter().filter_map(Value::as_str).collect();
                    if !f.is_empty() {
                        ui.label(trf("Foods: {0}", &[&(f.join(", "))]));
                    }
                }
                ui.weak(tr("Max health and stamina come from the food eaten; the game works them out again on load."));
            });
        } else {
            panel(ui, "Record", |ui| {
                let names = ["Kills", "Deaths", "Crafts", "Builds"];
                let rows: Vec<(&str, String, f32)> = names.into_iter().map(|k| (k, join("/Stats", k), 90.0)).collect();
                cx.value_grid(ui, "vh_stats", &rows);
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for k in ["Known recipes", "Known materials", "Trophies", "Biomes found"] {
                        if let Some(n) = cx.int(&join("/Progress", k)) {
                            fact(ui, k, &n.to_string(), accent);
                        }
                    }
                });
            });
        }
    });
    let skills = keys(cx, "/Skills");
    if !skills.is_empty() {
        panel(ui, "Skills", |ui| {
            columns(ui, 300.0, skills.len(), |ui, i| {
                // cap: skill levels run 0 to 100 (note below the list)
                cx.capped_attribute(ui, &skills[i], &join("/Skills", &skills[i]), 100.0, accent);
            });
            ui.weak(tr("Skill levels go from 0 to 100."));
        });
    }
    valheim_unlocks(ui, cx);
    panel(ui, "Inventory", |ui| {
        if items.is_empty() {
            ui.weak(tr("The inventory is empty."));
            return;
        }
        let q = filter(ui, "vh_inv", tr("Type to filter…"));
        let narrow = ui.available_width() < 560.0;
        egui::Grid::new("vh_inv_grid").num_columns(if narrow { 3 } else { 5 }).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.strong(tr("Item"));
            ui.strong(tr("Stack"));
            ui.strong(tr("Quality"));
            if !narrow {
                ui.strong(tr("Durability"));
                ui.strong(tr("Slot"));
            }
            ui.end_row();
            for k in items.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)) {
                let base = join("/Inventory", k);
                let equipped = cx.flag(&join(&base, "Equipped"));
                let label = if equipped { trf("{0} (equipped)", &[&k]) } else { k.clone() };
                let c = if cx.modified(&join(&base, "Stack")) || cx.modified(&join(&base, "Quality")) { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().text_color() };
                ui.label(RichText::new(label).color(c));
                cx.compact(ui, &join(&base, "Stack"), 70.0);
                cx.compact(ui, &join(&base, "Quality"), 50.0);
                if !narrow {
                    cx.compact(ui, &join(&base, "Durability"), 80.0);
                    ui.weak(cx.text(&join(&base, "Slot")).unwrap_or_default());
                }
                ui.end_row();
            }
        });
        ui.add_space(4.0);
        super::crafting::button(super::Game::Valheim, ui, cx);
        ui.weak(tr("Items are shown by their prefab name. Each item has its own top stack size and quality in the game; going past them may be undone when it loads."));
    });
}

/// Recipes, materials, trophies and biomes: how many are known and what can still be unlocked.
fn valheim_unlocks(ui: &mut Ui, cx: &mut GameCtx) {
    let rows = [
        (tr("Recipes"), "Recipes", "Known recipes"),
        (tr("Materials"), "Materials", "Known materials"),
        (tr("Trophies"), "Trophies", "Trophies"),
        (tr("Biomes"), "Biomes", "Biomes found"),
    ];
    if rows.iter().all(|(_, k, _)| cx.get(&join(&join("/Unlock", k), "Missing")).is_none()) {
        return;
    }
    panel(ui, "Unlocks", |ui| {
        egui::Grid::new("vh_unlocks").num_columns(3).spacing([14.0, 4.0]).show(ui, |ui| {
            for (title, key, known) in &rows {
                let base = join("/Unlock", key);
                let Some(missing) = cx.int(&join(&base, "Missing")) else { continue };
                ui.label(&**title); // i18n-ok: already translated
                ui.label(trf("{0} known, {1} not yet", &[&cx.int(&join("/Progress", known)).unwrap_or(0), &missing]));
                if missing > 0 {
                    cx.editor_named(ui, &join(&base, "All"), 120.0, title);
                }
                ui.end_row();
            }
        });
        let trophies: Vec<String> = keys(cx, "/Add trophies");
        if !trophies.is_empty() {
            ui.collapsing(tr("Add single trophies"), |ui| {
                egui::ScrollArea::vertical().show_list(ui, "vh_trophies", 240.0, |ui| {
                    egui::Grid::new("vh_trophy_grid").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                        for t in &trophies {
                            ui.label(t.trim_start_matches("Trophy")); // i18n-ok: a name from the game
                            cx.editor_named(ui, &join("/Add trophies", t), 90.0, t.trim_start_matches("Trophy"));
                            ui.end_row();
                        }
                    });
                });
            });
        }
        ui.weak(tr("Unlocking writes the game's own names into the character's lists. Recipes and materials then count as discovered, so the game stops hiding what they are."));
    });
}

/// The save keys skills by number ("Skill 250"); this gives the name the game shows.
/// Numbers from consolelogreece/wasteland-3-save-editor (MIT), `js/metaData.js`.
fn wasteland3_skill(key: &str) -> String {
    let name = match key.strip_prefix("Skill ").and_then(|n| n.parse::<u32>().ok()) {
        Some(10) => "Automatic Weapons",
        Some(20) => "Melee Combat",
        Some(30) => "Big Guns",
        Some(40) => "Brawling",
        Some(60) => "Small Arms",
        Some(80) => "Sniper Rifles",
        Some(210) => "Animal Whisperer",
        Some(220) => "Barter",
        Some(230) => "Nerd Stuff",
        Some(240) => "Explosives",
        Some(250) => "First Aid",
        Some(260) => "Leadership",
        Some(270) => "Lockpicking",
        Some(280) => "Mechanics",
        Some(290) => "Survival",
        Some(310) => "Toaster Repair",
        Some(320) => "Weapon Modding",
        Some(330) => "Weird Science",
        Some(400) => "Hard Ass",
        Some(410) => "Kiss Ass",
        Some(550) => "Sneaky Shit",
        Some(560) => "Armor Modding",
        Some(570) => "Combat Shooting",
        _ => return key.to_string(),
    };
    name.to_string()
}
