//! Wasteland 3 (the party of rangers, money and inventory) and Valheim characters
//! (vitals, skills and inventory). Values are found by name and left out when a save
//! doesn't have them.

use crate::i18n::{tr, trf, tx};
use super::{cell_grid, columns, fact, fmt_num, hero, panel, select, selection, tabs, Cell, GameCtx};
use crate::fmt::{valheim, wasteland3_add};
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
    let mut members: Vec<(String, String)> = keys(cx, "/Rangers").into_iter().map(|k| (w3_name(cx, "/Rangers", &k), join("/Rangers", &k))).collect();
    members.extend(keys(cx, "/Bench").into_iter().map(|k| (trf("{0} (bench)", &[&w3_name(cx, "/Bench", &k)]), join("/Bench", &k))));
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
        w3_skills(ui, cx, &base, accent);
        w3_perks(ui, cx, &base);
        if !keys(cx, &at("Equipment")).is_empty() {
            panel(ui, "Equipped", |ui| w3_items(ui, cx, &format!("w3_eq{t}"), &at("Equipment"), ""));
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
                    let q = filter(ui, "w3_story", tr("Type to filter…"));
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
            w3_items(ui, cx, base, base, &q);
        });
    }
    let groups = keys(cx, "/Add items");
    if !groups.is_empty() {
        panel(ui, "Add items", |ui| {
            let base = join("/Add items", &groups[tabs(ui, "w3_add", &groups).min(groups.len() - 1)]);
            let q = filter(ui, "w3_add", tr("Type to filter…"));
            w3_items(ui, cx, &base, &base, &q);
            ui.weak(tr("Things the party doesn't carry. Set how many to put in the inventory when you save."));
        });
    }
    ui.weak(tr("Changing money, levels or XP updates the save only; the save list's summary updates the next time the game saves."));
}

/// A ranger's name. The save leaves a companion's out, but their background perk has it.
fn w3_name(cx: &GameCtx, list: &str, key: &str) -> String {
    if key != "Ranger" && !key.starts_with("Ranger (") {
        return key.to_string();
    }
    let perks = cx.get(&join(&join(list, key), "Perks")).and_then(Value::as_array);
    let own = perks.into_iter().flatten().filter_map(Value::as_str).find_map(|p| p.strip_prefix("BCK_"));
    own.map_or_else(|| key.to_string(), wasteland3_add::spaced)
}

/// Item rows under `base` by name, A to Z.
fn w3_items(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str, query: &str) {
    let mut rows: Vec<(String, String)> = keys(cx, base)
        .into_iter()
        .map(|k| (wasteland3_add::item_name(&k), k))
        .filter(|(name, k)| query.is_empty() || name.to_lowercase().contains(query) || k.to_lowercase().contains(query))
        .map(|(name, k)| (name, join(base, &k)))
        .collect();
    if rows.is_empty() {
        ui.weak(tr("Nothing here."));
        return;
    }
    rows.sort_by(|a, b| super::simple::natural_cmp(&a.0, &b.0));
    super::fit_rows(ui, cx, id, &rows, 80.0, 84.0);
}

fn w3_skills(ui: &mut Ui, cx: &mut GameCtx, base: &str, accent: Color32) {
    let (known, new) = (join(base, "Skills"), format!("/Learn{base}/Skills"));
    let mut rows: Vec<(String, String)> = keys(cx, &known).iter().map(|k| (wasteland3_skill(k), join(&known, k))).collect();
    rows.extend(keys(cx, &new).iter().map(|k| (wasteland3_skill(k), join(&new, k))));
    if rows.is_empty() {
        return;
    }
    rows.sort();
    panel(ui, "Skills", |ui| {
        columns(ui, 300.0, rows.len(), |ui, i| {
            // cap: Wasteland 3 skills stop at 10
            cx.capped_attribute(ui, &rows[i].0, &rows[i].1, 10.0, accent);
        });
    });
    let low: Vec<&String> = rows.iter().map(|r| &r.1).filter(|p| cx.int(p).is_some_and(|v| v < 10)).collect();
    if super::quick_action(ui, tr("Max every skill"), tr("Sets every skill of the ranger shown to 10."), !low.is_empty(), tr("Every skill is at 10 already.")) {
        low.into_iter().for_each(|p| cx.set(p, Value::from(10)));
    }
}

fn w3_perks(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let Some(Value::Array(list)) = cx.get(&join(base, "Perks")) else { return };
    // Skill (or kind), perk, and where its tick is kept when it isn't learned yet.
    let mut rows: Vec<(String, String, Option<String>)> = vec![];
    let mut traits = vec![];
    for id in list.iter().filter_map(Value::as_str) {
        match wasteland3_add::perk_parts(id) {
            Some((kind, name)) => rows.push((kind.into(), name.into(), None)),
            None => traits.push(wasteland3_add::spaced(&id[4..])),
        }
    }
    let new = format!("/Learn{base}/Perks");
    for id in keys(cx, &new) {
        if let Some((kind, name)) = wasteland3_add::perk_parts(&id) {
            rows.push((kind.into(), name.into(), Some(join(&new, &id))));
        }
    }
    if rows.is_empty() && traits.is_empty() {
        return;
    }
    rows.sort();
    let mut kinds: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    kinds.dedup();
    let mut change = None;
    panel(ui, "Perks and quirks", |ui| {
        if !traits.is_empty() {
            ui.label(RichText::new(traits.join(", ")).color(ui.visuals().weak_text_color()));
            ui.add_space(4.0);
        }
        columns(ui, 260.0, kinds.len(), |ui, i| {
            ui.strong(w3_perk_kind(kinds[i])); // i18n-ok: translated by w3_perk_kind
            for (_, name, at) in rows.iter().filter(|r| r.0 == kinds[i]) {
                let name = wasteland3_add::spaced(name);
                let Some(p) = at else {
                    ui.add_enabled(false, egui::Checkbox::new(&mut true, name));
                    continue;
                };
                let mut on = cx.get(p) == Some(&Value::Bool(true));
                let mut text = RichText::new(name);
                if cx.modified(p) {
                    super::note_edited(ui);
                    text = text.color(crate::theme::fg(ui, crate::theme::MODIFIED));
                }
                if ui.push_id(p, |ui| ui.checkbox(&mut on, text)).inner.changed() {
                    change = Some((p.clone(), on));
                }
            }
            ui.add_space(6.0);
        });
        ui.weak(tr("Perks the ranger already has stay ticked. A perk the game ties to a skill works best once that skill is high enough."));
    });
    if let Some((p, on)) = change {
        cx.set(&p, Value::Bool(on));
    }
    let off: Vec<&String> = rows.iter().filter_map(|r| r.2.as_ref()).filter(|p| cx.get(p) == Some(&Value::Bool(false))).collect();
    if super::quick_action(ui, tr("Learn every perk"), tr("Gives the ranger shown every perk listed here."), !off.is_empty(), tr("Every perk is learned already.")) {
        off.into_iter().for_each(|p| cx.set(p, Value::Bool(true)));
    }
}

/// The skill a perk belongs to, as its heading.
fn w3_perk_kind(kind: &str) -> String {
    match kind {
        "" => tr("General").into(),
        k if k.eq_ignore_ascii_case("rangerhq") => tr("Ranger HQ").into(),
        _ => super::tr_any(&wasteland3_add::spaced(kind)).to_string(),
    }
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
                    cx.grid_row(ui, "Forsaken power", "/Vitals/Guardian power", 125.0);
                    for k in [tx("Hair"), tx("Beard"), tx("Body")] {
                        cx.grid_row(ui, k, &join("/Looks", k), 125.0);
                    }
                });
                if let Some(m) = cx.num("/Vitals/Max health") {
                    ui.label(trf("Max health {0}", &[&(fmt_num(m))]));
                }
                if let Some(Value::Array(f)) = cx.get("/Vitals/Foods eaten") {
                    let f: Vec<String> = f.iter().filter_map(Value::as_str).map(valheim_short).collect();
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
    let mut skills = keys(cx, "/Skills");
    skills.sort_by_key(|k| crate::i18n::tr_any(k).to_lowercase());
    if !skills.is_empty() {
        panel(ui, "Skills", |ui| {
            columns(ui, 300.0, skills.len(), |ui, i| {
                // "Run" alone is translated as a playthrough elsewhere.
                let name = if skills[i] == "Run" { tr("Running") } else { &skills[i] };
                // cap: skill levels run 0 to 100 (note below the list)
                cx.capped_attribute(ui, name, &join("/Skills", &skills[i]), 100.0, accent);
            });
            ui.weak(tr("Skill levels go from 0 to 100."));
        });
    }
    valheim_unlocks(ui, cx);
    valheim_inventory(ui, cx, accent);
}

/// The name the game shows for an item of the inventory list: "SwordIron (2)" is "Iron Sword".
fn valheim_name(key: &str) -> String {
    let prefab = key.split(" (").next().unwrap_or(key);
    valheim::item(prefab).map_or_else(|| key.to_string(), |i| i.name.clone())
}

/// The same without the internal name that tells two items of one name apart.
fn valheim_short(key: &str) -> String {
    let name = valheim_name(key);
    name.split_once(" (").map_or(name.clone(), |(n, _)| n.to_string())
}

/// The inventory grid, and the details of the slot clicked last.
fn valheim_inventory(ui: &mut Ui, cx: &mut GameCtx, accent: Color32) {
    let slots = keys(cx, "/New items");
    if slots.is_empty() {
        return;
    }
    let held: Vec<(String, String)> = keys(cx, "/Inventory").into_iter().map(|k| (cx.text(&join(&join("/Inventory", &k), "Slot")).unwrap_or_default(), k)).collect();
    let item_in = |slot: &str| held.iter().find(|h| h.0 == slot).map(|h| h.1.clone());
    let put = |cx: &GameCtx, slot: &str| cx.text(&format!("/New items/{slot}/Item")).unwrap_or_default();
    panel(ui, "Inventory", |ui| {
        let cells: Vec<Cell> = slots
            .iter()
            .map(|s| {
                let base = format!("/New items/{s}");
                let new = put(cx, s);
                if valheim::item_named(&new).is_some() {
                    return Cell { title: valheim_short(&new), count: cx.int(&join(&base, "Stack")), empty: false, modified: true, tint: None };
                }
                match item_in(s).filter(|_| new != valheim::REMOVE) {
                    Some(k) => {
                        let p = join("/Inventory", &k);
                        Cell { title: valheim_short(&k), count: cx.int(&join(&p, "Stack")), empty: false, modified: cx.modified(&p), tint: None }
                    }
                    None => Cell { title: String::new(), count: None, empty: true, modified: cx.modified(&base), tint: None },
                }
            })
            .collect();
        let mut sel = selection(ui, "vh_inv");
        if let Some(i) = cell_grid(ui, &cells, valheim::COLUMNS, sel, accent) {
            sel = if sel == Some(i) { None } else { Some(i) };
            select(ui, "vh_inv", sel);
        }
        ui.add_space(4.0);
        match sel.and_then(|i| slots.get(i)) {
            Some(s) => valheim_slot(ui, cx, s, item_in(s)),
            None => drop(ui.weak(tr("Click a slot to change it. An empty slot can be given an item."))),
        }
    });
    super::crafting::button(super::Game::Valheim, ui, cx);
    // Items that stay, with the game's facts about each.
    let kept: Vec<(String, &valheim::Item)> = held
        .iter()
        .filter(|(slot, _)| put(cx, slot) == valheim::KEEP)
        .filter_map(|(_, k)| Some((join("/Inventory", k), valheim::item(k.split(" (").next()?)?)))
        .collect();
    let worn: Vec<(String, f64)> = kept
        .iter()
        .filter(|(_, i)| i.wears())
        .filter_map(|(p, i)| Some((join(p, "Durability"), i.full(cx.int(&join(p, "Quality"))?))))
        .filter(|(p, full)| cx.num(p).is_some_and(|d| d < *full))
        .collect();
    if super::quick_action(ui, tr("Repair all items"), tr("Sets every tool, weapon, shield and armour piece in the inventory to the full durability of its quality."), !worn.is_empty(), tr("Nothing is damaged.")) {
        worn.into_iter().for_each(|(p, full)| cx.set(&p, Value::from(full)));
    }
    let low: Vec<(String, &valheim::Item)> = kept.into_iter().filter(|(p, i)| i.wears() && cx.can_edit(&join(p, "Quality")) && cx.int(&join(p, "Quality")).is_some_and(|q| q < i.quality)).collect();
    if super::quick_action(ui, tr("Upgrade all gear"), tr("Raises every tool, weapon, shield and armour piece in the inventory to its highest quality and repairs it."), !low.is_empty(), tr("All gear is at its highest quality.")) {
        for (p, i) in low {
            cx.set(&join(&p, "Quality"), i.quality.into());
            if i.wears() {
                cx.set(&join(&p, "Durability"), Value::from(i.full(i.quality)));
            }
        }
    }
}

/// One slot: the item in it with its numbers, or a list to pick one from.
fn valheim_slot(ui: &mut Ui, cx: &mut GameCtx, slot: &str, held: Option<String>) {
    let base = format!("/New items/{slot}");
    let at = |k: &str| join(&base, k);
    let new = cx.text(&at("Item")).unwrap_or_default();
    let picked = valheim::item_named(&new);
    let old = held.as_ref().filter(|_| picked.is_none() && new != valheim::REMOVE).map(|k| join("/Inventory", k));
    let (x, y) = slot.split_once(',').and_then(|(x, y)| Some((x.parse::<u32>().ok()?, y.parse::<u32>().ok()?))).unwrap_or_default();
    ui.label(RichText::new(trf("Row {0}, column {1}", &[&(y + 1), &(x + 1)])).strong());
    let boxes = 160.0;
    egui::Grid::new("vh_slot").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        cx.label(ui, "Item", &at("Item"));
        let shown = match (&old, picked) {
            (Some(p), _) => {
                let name = held.as_deref().map(valheim_name).unwrap_or_default();
                if cx.flag(&join(p, "Equipped")) { trf("{0} (equipped)", &[&name]) } else { name }
            }
            (_, Some(i)) => i.name.clone(),
            _ => tr(valheim::EMPTY).to_string(),
        };
        let names = cx.tree.and_then(|t| t.choices(&at("Item"))).unwrap_or_default();
        let from = names.iter().position(|n| n != valheim::EMPTY && n != valheim::KEEP && n != valheim::REMOVE).unwrap_or(0);
        if let Some(v) = crate::widgets::choice_editor_named(ui, "vh_item", &shown, &names[from..], 260.0, tr("Item")) {
            cx.set(&at("Item"), v);
            cx.set(&at("Stack"), 1.into());
            cx.set(&at("Quality"), 1.into());
        }
        ui.end_row();
        let mut rows: Vec<(&str, String, i64)> = vec![];
        match (&old, picked) {
            (Some(p), _) => {
                let info = held.as_deref().and_then(|k| valheim::item(k.split(" (").next()?));
                rows.push(("Stack", join(p, "Stack"), info.map_or(0, |i| i.stack)));
                if info.map_or(true, |i| i.quality > 1) {
                    rows.push(("Quality", join(p, "Quality"), info.map_or(0, |i| i.quality)));
                }
                if info.map_or(true, |i| i.wears()) {
                    rows.push(("Durability", join(p, "Durability"), 0));
                }
            }
            (_, Some(i)) => {
                rows.push(("Stack", at("Stack"), i.stack));
                if i.quality > 1 {
                    rows.push(("Quality", at("Quality"), i.quality));
                }
            }
            _ => {}
        }
        for (label, p, top) in rows {
            let before = cx.edits.len();
            if top > 1 {
                cx.label(ui, label, &p);
                ui.horizontal(|ui| {
                    cx.editor_named(ui, &p, boxes, crate::i18n::tr_any(label));
                    if picked.is_some() {
                        ui.weak(trf("up to {0}", &[&top]));
                    }
                });
                ui.end_row();
            } else {
                cx.grid_row(ui, label, &p, boxes);
            }
            // A new item's boxes take any number: held to what the item allows.
            for e in &mut cx.edits[before..] {
                if picked.is_some() && e.0 == p {
                    e.1 = e.1.as_i64().unwrap_or(1).clamp(1, top.max(1)).into();
                }
            }
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if old.is_some() && ui.button(tr("Remove item")).clicked() {
            cx.set(&at("Item"), valheim::REMOVE.into());
        }
        if old.is_none() && new != valheim::EMPTY && ui.button(tr("Undo this slot")).clicked() {
            cx.set(&at("Item"), cx.baseline.pointer(&at("Item")).cloned().unwrap_or_default());
            cx.set(&at("Stack"), 1.into());
            cx.set(&at("Quality"), 1.into());
        }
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
        egui::Grid::new("vh_unlocks").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
            for (title, key, known) in &rows {
                let base = join("/Unlock", key);
                let Some(missing) = cx.int(&join(&base, "Missing")) else { continue };
                ui.vertical(|ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    ui.label(&**title); // i18n-ok: already translated
                    ui.weak(trf("{0} known, {1} not yet", &[&cx.int(&join("/Progress", known)).unwrap_or(0), &missing]));
                });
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

/// Subnautica's `scene-objects.bin`: the player.
pub fn subnautica(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(40, 160, 190);
    let bag = keys(cx, "/Inventory");
    let title = cx.text("/Game").unwrap_or_default();
    hero(ui, accent, &title, &trf("{0} items carried", &[&bag.len()]), |ui| {
        for k in [tx("Health"), tx("Food"), tx("Water"), tx("Oxygen")] {
            cx.tile(ui, k, &join("/Player", k), accent);
        }
    });
    let batteries = keys(cx, "/Batteries");
    if !batteries.is_empty() {
        panel(ui, "Batteries", |ui| {
            let names: Vec<String> = batteries.iter().map(|k| cx.text(&format!("/Batteries/{k}/In")).unwrap_or_default()).collect();
            let rows: Vec<(&str, String, f32)> = batteries.iter().zip(&names).map(|(k, n)| (n.as_str(), format!("/Batteries/{k}/Charge"), 90.0)).collect();
            cx.value_grid(ui, "sn_batteries", &rows);
        });
        let low: Vec<(String, i64)> = batteries
            .iter()
            .filter_map(|k| Some((format!("/Batteries/{k}/Charge"), cx.int(&format!("/Batteries/{k}/Capacity"))?)))
            .filter(|(p, full)| cx.num(p).is_some_and(|n| n < *full as f64))
            .collect();
        if super::quick_action(ui, tr("Charge all batteries"), tr("Fills the battery in every tool you carry."), !low.is_empty(), tr("Every battery is full.")) {
            low.into_iter().for_each(|(p, full)| cx.set(&p, Value::from(full as f64)));
        }
    }
    subnautica_bag(ui, cx, &bag);
    subnautica_blueprints(ui, cx);
}

/// What the player carries: a material can be turned into another, and free cells take new ones.
fn subnautica_bag(ui: &mut Ui, cx: &mut GameCtx, bag: &[String]) {
    use crate::fmt::subnautica::{CELLS, EMPTY};
    let first_game = cx.text("/Game").is_some_and(|g| g == "Subnautica");
    let cells: Vec<String> = keys(cx, "/New items").iter().map(|k| join("/New items", k)).collect();
    let (used, open): (Vec<String>, Vec<String>) = cells.iter().cloned().partition(|p| cx.text(p).is_some_and(|t| t != EMPTY));
    panel(ui, "Inventory", |ui| {
        let sized = cx.get("/Free cells").is_some();
        if sized {
            ui.label(trf("{0} of {1} cells free", &[&open.len(), &CELLS]));
        }
        if let Some(first) = cells.first() {
            let names = cx.tree.and_then(|t| t.choices(first)).unwrap_or_default();
            let id = ui.id().with("sn_add");
            let picked = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| "Titanium".into());
            ui.horizontal_wrapped(|ui| {
                if let Some(Value::String(v)) = crate::widgets::choice_editor_named(ui, "sn_add", &picked, names.get(1..).unwrap_or_default(), 200.0, tr("Item")) {
                    ui.data_mut(|d| d.insert_temp(id, v));
                }
                ui.add_enabled_ui(!open.is_empty(), |ui| {
                    if ui.button(tr("Add one")).clicked() {
                        cx.set(&open[0], picked.clone().into());
                    }
                    if ui.button(tr("Fill the free cells")).clicked() {
                        open.iter().for_each(|p| cx.set(p, picked.clone().into()));
                    }
                });
            });
        } else if first_game && !sized {
            ui.weak(tr("Items can't be added here: the size of something you carry isn't known."));
        }
        ui.add_space(4.0);
        let held: Vec<String> = bag.iter().map(|k| format!("/Inventory/{k}/Item")).chain(used).collect();
        egui::ScrollArea::vertical().show_list(ui, "sn_bag", 420.0, |ui| {
            columns(ui, 240.0, held.len(), |ui, i| {
                if cx.can_edit(&held[i]) {
                    cx.editor_named(ui, &held[i], 220.0, tr("Item"));
                } else {
                    ui.label(crate::i18n::tr_any(&cx.text(&held[i]).unwrap_or_default()));
                }
            });
        });
        if first_game {
            ui.weak(tr("Materials and supplies can be changed into each other. Tools, equipment and anything tied to the story stay as they are."));
        }
    });
}

fn subnautica_blueprints(ui: &mut Ui, cx: &mut GameCtx) {
    use crate::fmt::subnautica::LEARNED;
    let names = keys(cx, "/Blueprints");
    if names.is_empty() {
        return;
    }
    let knows = |cx: &GameCtx, n: &str| cx.text(&join("/Blueprints", n)).is_some_and(|t| t == LEARNED);
    let left: Vec<String> = names.iter().filter(|n| !knows(cx, n)).cloned().collect();
    panel(ui, "Blueprints", |ui| {
        ui.label(trf("{0} of {1} learned", &[&(names.len() - left.len()), &names.len()]));
        let query = filter(ui, "sn_blueprints", tr("Filter blueprints…"));
        let shown: Vec<&String> = names.iter().filter(|n| query.is_empty() || n.to_lowercase().contains(&query)).collect();
        egui::ScrollArea::vertical().show_list(ui, "sn_blueprint_list", 360.0, |ui| {
            columns(ui, 260.0, shown.len(), |ui, i| {
                let p = join("/Blueprints", shown[i]);
                let mut on = knows(cx, shown[i]);
                ui.add_enabled_ui(cx.can_edit(&p), |ui| {
                    if crate::widgets::checkbox(ui, &mut on, shown[i]).changed() {
                        let v = if on { LEARNED.into() } else { cx.baseline.pointer(&p).cloned().unwrap_or_default() };
                        cx.set(&p, v);
                    }
                });
            });
        });
        ui.weak(tr("The Neptune rocket and other story blueprints aren't listed."));
    });
    if super::quick_action(ui, tr("Learn all blueprints"), tr("Learns every blueprint in the list."), !left.is_empty(), tr("Every blueprint is learned.")) {
        left.iter().for_each(|n| cx.set(&join("/Blueprints", n), LEARNED.into()));
    }
}

/// The save keys skills by number ("Skill 250"); this gives the name the game shows.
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
