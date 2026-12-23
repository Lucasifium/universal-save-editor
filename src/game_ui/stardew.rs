//! Stardew Valley: professions, known recipes, Community Center bundles and mail flags.
//!
//! The lists live in the save as XML elements; the reader shows each entry (and every one the
//! game knows of) as an on/off value under `Unlocks`, and adding or removing it inserts or
//! cuts the element (see `fmt::xml::sets`).

use super::{cell_grid, panel, select, selection, Cell, GameCtx};
use crate::fmt::xml::backpack;
use crate::i18n::{tr, trf, tx};
use crate::json_view::pointer_escape;
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, RichText, Ui};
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





/// The backpack as a grid, twelve slots to a row as in the game, with the details of the slot
/// clicked last. False for a save whose slots can't be given new items (before version 1.6).
pub fn backpack(ui: &mut Ui, cx: &mut GameCtx, accent: Color32) -> bool {
    let Some(Value::Object(rows)) = cx.get("/New items") else { return false };
    let slots = rows.len();
    let item = |n: usize| format!("/SaveGame/player/items/Item/{n}");
    let put = |cx: &GameCtx, n: usize| cx.text(&format!("/New items/{n}/Item")).unwrap_or_default();
    let cells: Vec<Cell> = (0..slots)
        .map(|n| {
            let (new, own) = (put(cx, n), item(n));
            let (title, stack) = match new.as_str() {
                backpack::EMPTY | backpack::REMOVE => (String::new(), String::new()),
                backpack::KEEP => (cx.text(&format!("{own}/name")).unwrap_or_default(), format!("{own}/stack")),
                _ => (new, format!("/New items/{n}/Stack")),
            };
            Cell { count: cx.int(&stack), empty: title.is_empty(), title, modified: cx.modified(&own) || cx.modified(&format!("/New items/{n}")), tint: None }
        })
        .collect();
    panel(ui, "Backpack", |ui| {
        let mut sel = selection(ui, "sdv_pack");
        if let Some(i) = cell_grid(ui, &cells, 12, sel, accent) {
            sel = if sel == Some(i) { None } else { Some(i) };
            select(ui, "sdv_pack", sel);
        }
        ui.add_space(4.0);
        match sel.filter(|n| *n < slots) {
            Some(n) => slot_details(ui, cx, n, &item(n)),
            None => drop(ui.weak(tr("Click a slot to change it. An empty slot can be given an item."))),
        }
    });
    true
}

/// One backpack slot: the item in it with its numbers, or a list to pick one from.
fn slot_details(ui: &mut Ui, cx: &mut GameCtx, n: usize, own: &str) {
    let at = |k: &str| format!("/New items/{n}/{k}");
    let new = cx.text(&at("Item")).unwrap_or_default();
    let picked = backpack::item_named(&new);
    let kept = new == backpack::KEEP;
    ui.label(RichText::new(trf("Row {0}, column {1}", &[&(n / 12 + 1), &(n % 12 + 1)])).strong());
    egui::Grid::new("sdv_slot").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        cx.label(ui, "Item", &at("Item"));
        let shown = match picked {
            Some(i) => i.name.to_string(),
            None if kept => cx.text(&format!("{own}/name")).unwrap_or_default(),
            None => tr(backpack::EMPTY).to_string(),
        };
        let names = cx.tree.and_then(|t| t.choices(&at("Item"))).unwrap_or_default();
        let from = names.iter().position(|n| backpack::item_named(n).is_some()).unwrap_or(0);
        if let Some(v) = crate::widgets::choice_editor_named(ui, "sdv_item", &shown, &names[from..], 260.0, tr("Item")) {
            cx.set(&at("Item"), v);
            cx.set(&at("Stack"), 1.into());
            cx.set(&at("Quality"), backpack::QUALITIES[0].0.into());
        }
        ui.end_row();
        let (stack, quality) = match picked {
            Some(i) => ((i.stack() > 1).then(|| at("Stack")), i.has_quality().then(|| at("Quality"))),
            None if kept => (Some(format!("{own}/stack")), Some(format!("{own}/quality")).filter(|p| matches!(cx.get(&format!("{own}/bigCraftable")), Some(Value::Bool(false))) && cx.get(p).is_some())),
            None => (None, None),
        };
        if let Some(p) = stack {
            cx.grid_row(ui, "Stack", &p, 160.0);
        }
        if let Some(p) = quality {
            cx.label(ui, "Quality", &p);
            let now = match cx.get(&p) {
                Some(Value::String(s)) => s.clone(),
                v => backpack::QUALITIES.iter().find(|q| v.and_then(Value::as_i64) == Some(q.1)).map(|q| q.0.to_string()).unwrap_or_default(),
            };
            let names: Vec<String> = backpack::QUALITIES.iter().map(|q| q.0.to_string()).collect();
            if let Some(v) = crate::widgets::choice_editor_named(ui, "sdv_quality", &now, &names, 160.0, tr("Quality")) {
                let number = backpack::QUALITIES.iter().find(|q| v == q.0).map(|q| q.1.into());
                cx.set(&p, if kept { number.unwrap_or(v) } else { v });
            }
            ui.end_row();
        }
        if kept && cx.get(&format!("{own}/upgradeLevel")).is_some() {
            cx.grid_row(ui, tx("Tool level"), &format!("{own}/upgradeLevel"), 160.0);
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if kept && ui.button(tr("Remove item")).clicked() {
            cx.set(&at("Item"), backpack::REMOVE.into());
        }
        if !kept && new != backpack::EMPTY && ui.button(tr("Undo this slot")).clicked() {
            for k in ["Item", "Stack", "Quality"] {
                cx.set(&at(k), cx.baseline.pointer(&at(k)).cloned().unwrap_or_default());
            }
        }
    });
}

/// The recipes the game has, as the save spells them (`list<TAB>name` per line).
fn recipe_names(list: &str) -> Vec<&'static str> {
    crate::packed_text!("game_ui/stardew_names.tsv").lines().filter_map(|l| l.split_once('\t')).filter(|(k, _)| *k == list).map(|(_, n)| n).collect()
}

/// (id, name) of the items a collection list knows; `kind` is `fish`, `mineral` or `artifact`.
fn item_names(kind: &str) -> Vec<(&'static str, &'static str)> {
    include_str!("stardew_items.tsv").lines().filter_map(|l| l.split_once('\t')).filter(|(k, _)| *k == kind).filter_map(|(_, r)| r.split_once('\t')).collect()
}

fn collection_kind(list: &str) -> &'static str {
    match list {
        "fish" => "fish",
        "minerals" => "mineral",
        _ => "artifact",
    }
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
        "fish" | "minerals" | "artifacts" => item_names(collection_kind(list)).into_iter().map(|(id, _)| id.to_string()).collect(),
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
        // On a phone the skill takes a row of its own, so a choice and its two picks fit beside each other.
        let narrow = ui.available_width() < 520.0;
        egui::Grid::new("sdv_prof").num_columns(if narrow { 2 } else { 3 }).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            for (skill, _level_key, rows) in PROFESSIONS {
                if narrow {
                    ui.strong(tr(skill));
                    ui.end_row();
                }
                for (n, (id, name, next)) in rows.iter().enumerate() {
                    if !narrow {
                        ui.label(if n == 0 { tr(skill) } else { "" });
                    }
                    // A click is an edit queued by the chip; keep the tree whole as it happens.
                    let queued = cx.edits.len();
                    cx.chip(ui, name, &format!("/Unlocks/professions/{id}"), ACCENT);
                    if cx.edits.len() > queued && on(cx, *id) {
                        // The first-level choice was turned off: its second-level picks go too.
                        for (nid, _) in next {
                            if on(cx, *nid) {
                                cx.set(&format!("/Unlocks/professions/{nid}"), Value::Bool(false));
                            }
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        for (nid, nname) in next {
                            let queued = cx.edits.len();
                            cx.chip(ui, nname, &format!("/Unlocks/professions/{nid}"), ACCENT);
                            if cx.edits.len() > queued && !on(cx, *nid) && !on(cx, *id) {
                                // A second-level pick was turned on: it needs its first-level choice.
                                cx.set(&format!("/Unlocks/professions/{id}"), Value::Bool(true));
                            }
                        }
                    });
                    ui.end_row();
                }
            }
        });
        for (skill, level_key, rows) in PROFESSIONS {
            let level = cx.int(&join("/SaveGame/player", level_key)).unwrap_or(0);
            let (first, second) = rows.iter().fold((false, false), |(a, b), (id, _, next)| (a || on(cx, *id), b || next.iter().any(|x| on(cx, x.0))));
            if (first && level < 5) || (second && level < 10) {
                ui.colored_label(crate::theme::fg(ui, crate::theme::WARN), trf("{0} is below the level these professions are chosen at (5 for the first, 10 for the second).", &[&tr(skill)]));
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

/// Fish caught, minerals found and artifacts found: the collections tab's lists.
pub fn collections(ui: &mut Ui, cx: &mut GameCtx) {
    let lists = [("fish", "Fish caught"), ("minerals", "Minerals found"), ("artifacts", "Artifacts found")];
    if lists.iter().all(|l| cx.get(&format!("/Unlocks/{}", l.0)).is_none()) {
        return;
    }
    if super::quick_button(ui, tr("Mark every collection complete"), tr("Adds every fish, mineral and artifact the player has not caught or found yet, counted once. Entries already in the save keep their counts and sizes.")) {
        for (list, _) in lists {
            let Some(Value::Object(m)) = cx.get(&format!("/Unlocks/{list}")) else { continue };
            let off: Vec<String> = m.iter().filter(|(_, v)| **v == Value::Bool(false)).map(|(k, _)| k.clone()).collect();
            for k in off {
                cx.set(&join(&format!("/Unlocks/{list}"), &k), Value::Bool(true));
            }
        }
    }
    panel(ui, "Collections", |ui| {
        for (list, title) in lists {
            let base = format!("/Unlocks/{list}");
            let Some(Value::Object(m)) = cx.get(&base) else { continue };
            let mut names = item_names(collection_kind(list));
            names.extend(item_names("other"));
            let label = |k: &str| {
                let id = k.trim_start_matches("(O)");
                names.iter().find(|n| n.0 == id).map_or_else(|| format!("Item {id}"), |n| n.1.to_string()) // i18n-ok: an item name
            };
            let mut keys: Vec<(String, String)> = m.keys().map(|k| (label(k), k.clone())).collect();
            keys.sort_by_key(|(n, _)| n.to_lowercase());
            // Junk catches (algae and the like) are listed but are not part of the collection's count.
            let junk = item_names("other");
            let in_count = |k: &str| !junk.iter().any(|j| j.0 == k.trim_start_matches("(O)"));
            let have = keys.iter().filter(|(_, k)| in_count(k) && cx.flag(&join(&base, k))).count();
            let total = keys.iter().filter(|(_, k)| in_count(k)).count();
            ui.strong(trf("{0}: {1} of {2}", &[&tr(title), &have, &total]));
            egui::ScrollArea::vertical().show_list(ui, ("sdv_collect", list), 160.0, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (n, k) in &keys {
                        cx.chip(ui, n, &join(&base, k), ACCENT);
                    }
                });
            });
            ui.add_space(6.0);
        }
        ui.weak(tr("A new entry counts as caught or found once, with the smallest size. Fish and artifacts also show the best size in the game's collection page. Museum donations, shipped items and achievements are not edited here."));
    });
}

/// The Community Center rooms: bundles done, with a button that finishes a room.
pub fn community_center(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(cc) = community_center_path(cx) else { return };
    let rooms = bundle_rooms(cx);
    if rooms.is_empty() {
        panel(ui, "Community Center", |ui| {
            ui.weak(tr("This save has no Community Center bundle data, so there is nothing to complete."));
        });
        return;
    }
    if joja_route(cx) {
        panel(ui, "Community Center", |ui| {
            for room in &rooms {
                let (done, all) = room.progress(cx);
                ui.label(format!("{}: {}", room.name, trf("{0} of {1} bundles", &[&done, &all]))); // i18n-ok: a name from the save
            }
            ui.add_space(4.0);
            ui.weak(tr("This farm took the Joja route (it has a JojaMart membership), so the Community Center bundles are not in play. Completing them here would mix the two routes, so it is turned off."));
        });
        return;
    }
    if super::quick_button(ui, tr("Complete the Community Center"), tr("Finishes every room: all bundles, the rooms' restored marks and their mail flags. The cutscenes and Lewis's letters do not play.")) {
        for r in 0..rooms.len() {
            finish_room(cx, &cc, &rooms, r);
        }
        if rooms.len() == ROOMS.len() {
            set_flag(cx, "/Unlocks/mail/ccIsComplete");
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

/// Whether the player bought the JojaMart membership, which replaces the Community Center bundles.
fn joja_route(cx: &GameCtx) -> bool {
    cx.flag("/Unlocks/mail/JojaMember")
}

fn finish_room(cx: &mut GameCtx, cc: &str, rooms: &[Room], r: usize) {
    if joja_route(cx) {
        return;
    }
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
    // The last room to be finished completes the Community Center as a whole.
    if rooms.len() == ROOMS.len() && rooms.iter().enumerate().all(|(i, x)| i == r || x.progress(cx).0 == x.bundles.len()) {
        set_flag(cx, "/Unlocks/mail/ccIsComplete");
    }
}

fn set_flag(cx: &mut GameCtx, p: &str) {
    if cx.get(p).is_some() && !cx.flag(p) {
        cx.set(p, Value::Bool(true));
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

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::game_ui::Game;

    fn bools(n: usize, v: bool) -> String {
        (0..n).map(|_| format!("<boolean>{v}</boolean>")).collect()
    }

    /// A small save with the lists this module edits (two bundles, one in the Pantry and one in the Vault).
    pub fn sample() -> Vec<u8> {
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<SaveGame xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\n  <player>\n    <name>Test</name>\n    <farmName>Sample</farmName>\n    <money>500</money>\n    <farmingLevel>10</farmingLevel>\n    <fishingLevel>2</fishingLevel>\n    <professions>\n      <int>0</int>\n      <int>2</int>\n    </professions>\n    <cookingRecipes />\n    <fishCaught />\n    <mineralsFound />\n    <archaeologyFound />\n    <craftingRecipes>\n      <item><key><string>Wood Fence</string></key><value><int>3</int></value></item>\n    </craftingRecipes>\n    <mailReceived>\n      <string>Pierre_Introduction</string>\n    </mailReceived>\n  </player>\n  <currentSeason>spring</currentSeason>\n  <dayOfMonth>4</dayOfMonth>\n  <year>1</year>\n  <locations>\n    <GameLocation xsi:type=\"Farm\"><name>Farm</name></GameLocation>\n    <GameLocation xsi:type=\"CommunityCenter\">\n      <areasComplete>{}</areasComplete>\n      <bundles>\n        <item><key><int>0</int></key><value><ArrayOfBoolean>{}</ArrayOfBoolean></value></item>\n        <item><key><int>23</int></key><value><ArrayOfBoolean>{}</ArrayOfBoolean></value></item>\n      </bundles>\n    </GameLocation>\n  </locations>\n  <bundleData>\n    <item><key><string>Pantry/0</string></key><value><string>Spring Crops/O 465 20/24 1 0 188 1 0 190 1 0 192 1 0/0///Spring Crops</string></value></item>\n    <item><key><string>Vault/23</string></key><value><string>2,500g/O 220 3/-1 2500 0 -1 5000 0 -1 7500 0/4/2//2,500g</string></value></item>\n  </bundleData>\n</SaveGame>\n",
            bools(6, false),
            bools(4, false),
            bools(3, false)
        );
        xml.into_bytes()
    }

    fn ctx_for(doc: &crate::tree::TreeDoc) -> GameCtx<'_> {
        GameCtx { root: &doc.view, baseline: &doc.view, tree: Some(doc), edits: vec![], archive: None, open_entry: None }
    }

    #[test]
    fn rooms_complete_with_their_flags() {
        let text = String::from_utf8(sample()).unwrap();
        let mut doc = crate::fmt::xml::parse(&text).unwrap();
        assert_eq!(crate::game_ui::detect(&doc.kind_name, &doc.view), Some(Game::Stardew));
        let rooms = {
            let cx = ctx_for(&doc);
            bundle_rooms(&cx)
        };
        assert_eq!(rooms.len(), 2);
        assert_eq!(rooms[0].name, "Pantry");
        assert_eq!(rooms[1].bundles[0].2, 2, "the Vault bundle needs two of its slots");
        let cc = {
            let cx = ctx_for(&doc);
            community_center_path(&cx).unwrap()
        };
        let edits = {
            let mut cx = ctx_for(&doc);
            finish_room(&mut cx, &cc, &rooms, 1);
            cx.edits.clone()
        };
        assert!(!edits.is_empty());
        for (p, v) in edits {
            doc.set(&p, v).unwrap();
        }
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("<boolean>true</boolean>"));
        let again = crate::fmt::xml::parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Unlocks/mail/ccVault"), Some(&Value::Bool(true)));
        let cx = ctx_for(&again);
        let rooms = bundle_rooms(&cx);
        assert_eq!(rooms[1].progress(&cx), (1, 1));
        assert_eq!(rooms[0].progress(&cx), (0, 1));
    }

    #[test]
    fn item_tables_are_unique_and_offered() {
        for kind in ["fish", "mineral", "artifact"] {
            let names = item_names(kind);
            assert!(names.len() > 30);
            let mut ids: Vec<&str> = names.iter().map(|n| n.0).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), names.len(), "{kind} ids repeat");
        }
        assert_eq!(offered("minerals").len(), item_names("mineral").len());
    }

    /// With SDV_SAMPLE set, nearly every collection entry of a real save has a name (old saves also
    /// list junk catches such as algae and trash, which show as "Item N").
    #[test]
    fn real_save_entries_are_named() {
        let Ok(text) = std::fs::read_to_string(std::env::var("SDV_SAMPLE").unwrap_or_default()) else { return };
        let doc = crate::fmt::xml::parse(text.trim_start_matches('\u{feff}')).unwrap();
        for (list, kind) in [("fish", "fish"), ("minerals", "mineral"), ("artifacts", "artifact")] {
            let Some(Value::Object(m)) = doc.view.pointer(&format!("/Unlocks/{list}")) else { continue };
            let mut names = item_names(kind);
            names.extend(item_names("other"));
            let have: Vec<&String> = m.iter().filter(|(_, v)| **v == Value::Bool(true)).map(|(k, _)| k).collect();
            let unnamed = have.iter().filter(|k| !names.iter().any(|n| n.0 == k.trim_start_matches("(O)"))).count();
            assert!(unnamed * 6 <= have.len(), "{list}: {unnamed} of {} unnamed", have.len());
        }
    }

    #[test]
    fn joja_route_leaves_the_bundles_alone() {
        let text = String::from_utf8(sample()).unwrap().replace("<string>Pierre_Introduction</string>", "<string>Pierre_Introduction</string><string>JojaMember</string>");
        let doc = crate::fmt::xml::parse(&text).unwrap();
        let mut cx = ctx_for(&doc);
        assert!(joja_route(&cx));
        let cc = community_center_path(&cx).unwrap();
        let rooms = bundle_rooms(&cx);
        for r in 0..rooms.len() {
            finish_room(&mut cx, &cc, &rooms, r);
        }
        assert!(cx.edits.is_empty(), "a Joja save must not get Community Center edits");
    }
}
