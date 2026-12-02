//! Stardew Valley: professions, known recipes, Community Center bundles and mail flags.
//!
//! The lists live in the save as XML elements; the reader shows each entry (and every one the
//! game knows of) as an on/off value under `Unlocks`, and adding or removing it inserts or
//! cuts the element (see `fmt::xml::sets`).

use super::{panel, GameCtx};
use crate::i18n::{tr, trf};
use crate::json_view::pointer_escape;
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;

/// (skill, level key, [(level 5 profession id, name, [(level 10 id, name); 2]); 2]).
type Tree = (&'static str, &'static str, [(u8, &'static str, [(u8, &'static str); 2]); 2]);

const PROFESSIONS: [Tree; 5] = [
    ("Farming", "farmingLevel", [(0, "Rancher", [(2, "Coopmaster"), (3, "Shepherd")]), (1, "Tiller", [(4, "Artisan"), (5, "Agriculturist")])]),
    ("Fishing", "fishingLevel", [(6, "Fisher", [(8, "Angler"), (9, "Pirate")]), (7, "Trapper", [(10, "Mariner"), (11, "Luremaster")])]),
    ("Foraging", "foragingLevel", [(12, "Forester", [(14, "Lumberjack"), (15, "Tapper")]), (13, "Gatherer", [(16, "Botanist"), (17, "Tracker")])]),
    ("Mining", "miningLevel", [(18, "Miner", [(20, "Blacksmith"), (21, "Prospector")]), (19, "Geologist", [(22, "Excavator"), (23, "Gemologist")])]),
    ("Combat", "combatLevel", [(24, "Fighter", [(26, "Brute"), (27, "Defender")]), (25, "Scout", [(28, "Acrobat"), (29, "Desperado")])]),
];





/// The recipes the game has, as the save spells them (`list<TAB>name` per line).
fn recipe_names(list: &str) -> Vec<&'static str> {
    include_str!("stardew_names.tsv").lines().filter_map(|l| l.split_once('\t')).filter(|(k, _)| *k == list).map(|(_, n)| n).collect()
}

/// (room as `bundleData` names it, its mail flag).
const ROOMS: [(&str, &str); 6] = [
    ("Pantry", "ccPantry"),
    ("Crafts Room", "ccCraftsRoom"),
    ("Fish Tank", "ccFishTank"),
    ("Boiler Room", "ccBoilerRoom"),
    ("Vault", "ccVault"),
    ("Bulletin Board", "ccBulletin"),
];

/// The entries each list offers besides the ones the save already has.
pub fn offered(list: &str) -> Vec<String> {
    match list {
        "professions" => PROFESSIONS.iter().flat_map(|t| t.2.iter().flat_map(|p| std::iter::once(p.0).chain(p.2.iter().map(|s| s.0)))).map(|n| n.to_string()).collect(),
        "cooking" | "crafting" => recipe_names(list).into_iter().map(String::from).collect(),
        "mail" => ROOMS.iter().map(|r| r.1.to_string()).chain(["ccIsComplete".to_string()]).collect(),
        _ => vec![],
    }
}

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

const ACCENT: Color32 = Color32::from_rgb(110, 170, 70);

/// The professions, a row per first-level choice with the two it leads to.
pub fn professions(ui: &mut Ui, cx: &mut GameCtx) {
    if cx.get("/Unlocks/professions").is_none() {
        return;
    }
    panel(ui, "Professions", |ui| {
        let on = |cx: &GameCtx, id: u8| cx.flag(&format!("/Unlocks/professions/{id}"));
        egui::Grid::new("sdv_prof").num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            for (skill, level_key, rows) in PROFESSIONS {
                let level = cx.int(&join("/SaveGame/player", level_key)).unwrap_or(0);
                for (n, (id, name, next)) in rows.iter().enumerate() {
                    if n == 0 {
                        ui.label(tr(skill));
                    } else {
                        ui.label("");
                    }
                    let before: Vec<bool> = std::iter::once(*id).chain(next.iter().map(|x| x.0)).map(|i| on(cx, i)).collect();
                    cx.chip(ui, name, &format!("/Unlocks/professions/{id}"), ACCENT);
                    ui.horizontal(|ui| {
                        for (nid, nname) in next {
                            cx.chip(ui, nname, &format!("/Unlocks/professions/{nid}"), ACCENT);
                        }
                    });
                    ui.end_row();
                    // Keep the tree whole: a second-level choice needs its first-level one.
                    let (parent_now, kids_now) = (on(cx, *id), [on(cx, next[0].0), on(cx, next[1].0)]);
                    if !parent_now && before[0] {
                        for (k, (nid, _)) in next.iter().enumerate() {
                            if kids_now[k] {
                                cx.set(&format!("/Unlocks/professions/{nid}"), Value::Bool(false));
                            }
                        }
                    } else if !parent_now && kids_now.iter().any(|k| *k) {
                        cx.set(&format!("/Unlocks/professions/{id}"), Value::Bool(true));
                    }
                    let _ = level;
                }
            }
        });
        for (skill, level_key, rows) in PROFESSIONS {
            let level = cx.int(&join("/SaveGame/player", level_key)).unwrap_or(0);
            let (first, second) = rows.iter().fold((false, false), |(a, b), (id, _, next)| (a || on(cx, *id), b || next.iter().any(|x| on(cx, x.0))));
            if (first && level < 5) || (second && level < 10) {
                ui.colored_label(Color32::from_rgb(220, 160, 60), trf("{0} is below the level these professions are chosen at (5 for the first, 10 for the second).", &[&tr(skill)]));
            }
        }
        ui.weak(tr("Professions normally come from the level-up choices at 5 and 10; ticking one here skips the choice. Keep the skill's level at 5 or more (10 for the second pick) so the game stays consistent."));
    });
}

/// Known cooking and crafting recipes.
pub fn recipes(ui: &mut Ui, cx: &mut GameCtx) {
    let lists = [("cooking", recipe_names("cooking")), ("crafting", recipe_names("crafting"))];
    if lists.iter().all(|l| cx.get(&format!("/Unlocks/{}", l.0)).is_none()) {
        return;
    }
    if super::quick_button(ui, tr("Learn all recipes"), tr("Adds every cooking and crafting recipe the player does not know yet. Recipes already known keep their crafted count.")) {
        for (list, names) in &lists {
            for n in names.iter() {
                let p = format!("/Unlocks/{list}/{}", pointer_escape(n));
                if cx.get(&p).is_some() && !cx.flag(&p) {
                    cx.set(&p, Value::Bool(true));
                }
            }
        }
    }
    panel(ui, "Recipes", |ui| {
        for (list, names) in &lists {
            let base = format!("/Unlocks/{list}");
            let Some(Value::Object(m)) = cx.get(&base) else { continue };
            // The game's order first, then anything else the save holds.
            let mut keys: Vec<String> = names.iter().filter(|n| m.contains_key(**n)).map(|n| n.to_string()).collect();
            keys.extend(m.keys().filter(|k| !names.contains(&k.as_str())).cloned());
            let known = keys.iter().filter(|k| cx.flag(&join(&base, k))).count();
            ui.strong(if *list == "cooking" { trf("Cooking recipes: {0} of {1} known", &[&known, &keys.len()]) } else { trf("Crafting recipes: {0} of {1} known", &[&known, &keys.len()]) });
            egui::ScrollArea::vertical().show_list(ui, ("sdv_recipes", *list), 220.0, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for k in &keys {
                        cx.chip(ui, k, &join(&base, k), ACCENT);
                    }
                });
            });
            ui.add_space(6.0);
        }
        ui.weak(tr("A recipe taken off the list is forgotten; one added shows in the game as known but never made. Recipes the game learns later, from friendship or events, can be added here too."));
    });
}

/// The Community Center rooms: bundles done, with a button that finishes a room.
pub fn community_center(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(cc) = community_center_path(cx) else { return };
    let rooms = bundle_rooms(cx);
    if rooms.is_empty() {
        return;
    }
    if super::quick_button(ui, tr("Complete the Community Center"), tr("Finishes every room: all bundles, the rooms' restored marks and their mail flags. The cutscenes and Lewis's letters do not play.")) {
        for r in 0..rooms.len() {
            finish_room(cx, &cc, &rooms, r);
        }
    }
    panel(ui, "Community Center", |ui| {
        egui::Grid::new("sdv_cc").num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            for (r, room) in rooms.iter().enumerate() {
                ui.label(&room.name); // i18n-ok: a name from the save
                let (done, all) = room.progress(cx);
                ui.weak(trf("{0} of {1} bundles", &[&done, &all]));
                if ui.add_enabled(done < all || !room.restored(cx, &cc), egui::Button::new(tr("Complete room"))).clicked() {
                    finish_room(cx, &cc, &rooms, r);
                }
                ui.end_row();
            }
        });
        ui.add_space(4.0);
        ui.weak(tr("Completing a room fills every ingredient of its bundles, marks the room restored and sets its mail flag. The game's cutscene and reward letters do not play, so collect the rewards from the bundles' own screens if they are due."));
    });
}

/// A Community Center room: its bundles, each as the pointers of its ingredient flags and how many it needs.
struct Room {
    name: String,
    /// (bundle id, ingredient flag pointers, flags needed)
    bundles: Vec<(i64, Vec<String>, usize)>,
    /// Index of the room in `areasComplete` and name of its mail flag.
    area: usize,
    flag: &'static str,
}

impl Room {
    fn progress(&self, cx: &GameCtx) -> (usize, usize) {
        let done = self.bundles.iter().filter(|(_, flags, need)| flags.iter().filter(|p| cx.flag(p)).count() >= *need).count();
        (done, self.bundles.len())
    }
    fn restored(&self, cx: &GameCtx, cc: &str) -> bool {
        cx.flag(&format!("{cc}/areasComplete/boolean/{}", self.area))
    }
}

fn community_center_path(cx: &GameCtx) -> Option<String> {
    let Some(Value::Array(locs)) = cx.get("/SaveGame/locations/GameLocation") else { return None };
    let n = locs.iter().position(|l| l.get("bundles").is_some() && l.get("areasComplete").is_some())?;
    Some(format!("/SaveGame/locations/GameLocation/{n}"))
}

fn bundle_rooms(cx: &GameCtx) -> Vec<Room> {
    let Some(cc) = community_center_path(cx) else { return vec![] };
    // Bundle id → (room, name, ingredients needed) from `bundleData`.
    let mut by_room: Vec<Vec<(i64, String, Option<usize>)>> = vec![vec![]; ROOMS.len()];
    let Some(data) = cx.get("/SaveGame/bundleData/item") else { return vec![] };
    let items: Vec<&Value> = match data {
        Value::Array(a) => a.iter().collect(),
        v => vec![v],
    };
    for it in items {
        let (Some(key), Some(val)) = (it.pointer("/key/string").and_then(Value::as_str), it.pointer("/value/string").and_then(Value::as_str)) else { continue };
        let Some((room, id)) = key.rsplit_once('/') else { continue };
        let (Some(r), Ok(id)) = (ROOMS.iter().position(|x| x.0 == room), id.parse::<i64>()) else { continue };
        let f: Vec<&str> = val.split('/').collect();
        by_room[r].push((id, f.first().copied().unwrap_or("").to_string(), f.get(4).and_then(|s| s.parse().ok())));
    }
    let Some(Value::Array(saved)) = cx.get(&format!("{cc}/bundles/item")) else { return vec![] };
    let mut rooms = vec![];
    for (r, list) in by_room.into_iter().enumerate() {
        let mut bundles = vec![];
        for (id, _name, need) in list {
            let Some(i) = saved.iter().position(|s| s.pointer("/key/int").and_then(Value::as_i64) == Some(id)) else { continue };
            let base = format!("{cc}/bundles/item/{i}/value/ArrayOfBoolean/boolean");
            let n = match cx.get(&base) {
                Some(Value::Array(a)) => a.len(),
                Some(_) => 1,
                None => 0,
            };
            let flags: Vec<String> = if n == 1 && !matches!(cx.get(&base), Some(Value::Array(_))) { vec![base] } else { (0..n).map(|k| format!("{base}/{k}")).collect() };
            let need = need.filter(|n| *n > 0 && *n <= flags.len()).unwrap_or(flags.len());
            bundles.push((id, flags, need));
        }
        if !bundles.is_empty() {
            rooms.push(Room { name: ROOMS[r].0.to_string(), bundles, area: r, flag: ROOMS[r].1 });
        }
    }
    rooms
}

fn finish_room(cx: &mut GameCtx, cc: &str, rooms: &[Room], r: usize) {
    let room = &rooms[r];
    for (_, flags, _) in &room.bundles {
        for p in flags {
            if cx.get(p).is_some() && !cx.flag(p) {
                cx.set(p, Value::Bool(true));
            }
        }
    }
    let area = format!("{cc}/areasComplete/boolean/{}", room.area);
    if cx.get(&area).is_some() && !cx.flag(&area) {
        cx.set(&area, Value::Bool(true));
    }
    let mail = format!("/Unlocks/mail/{}", room.flag);
    if cx.get(&mail).is_some() && !cx.flag(&mail) {
        cx.set(&mail, Value::Bool(true));
    }
    // Every room done: the Community Center as a whole.
    if rooms.len() == ROOMS.len() && rooms.iter().all(|r| r.progress(cx).0 == r.bundles.len()) {
        let all = "/Unlocks/mail/ccIsComplete";
        if cx.get(all).is_some() && !cx.flag(all) {
            cx.set(all, Value::Bool(true));
        }
    }
}

/// Every mail flag the player has, with the ones worth adding, as a filtered list.
pub fn mail(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Object(m)) = cx.get("/Unlocks/mail") else { return };
    let mut keys: Vec<String> = m.keys().cloned().collect();
    keys.sort_by_key(|k| k.to_lowercase());
    panel(ui, "Mail flags", |ui| {
        let sid = egui::Id::new("sdv_mail_filter");
        let mut q = ui.data(|d| d.get_temp::<String>(sid)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(tr("Filter:"));
            ui.add(egui::TextEdit::singleline(&mut q).hint_text(tr("e.g. cc, Introduction")).desired_width(220.0));
        });
        ui.data_mut(|d| d.insert_temp(sid, q.clone()));
        let q = q.to_lowercase();
        let shown: Vec<&String> = keys.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).collect();
        if shown.is_empty() {
            ui.weak(tr("None match."));
        }
        egui::ScrollArea::vertical().show_list(ui, "sdv_mail", 300.0, |ui| {
            ui.horizontal_wrapped(|ui| {
                for k in shown {
                    cx.chip(ui, k, &join("/Unlocks/mail", k), ACCENT);
                }
            });
        });
        ui.weak(tr("The game's own markers for letters received, events seen and things unlocked. Removing one makes the game treat it as not yet happened; change them only when you know what a flag does."));
    });
}
