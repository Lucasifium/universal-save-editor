//! Minecraft Dungeons: what the hero wears and carries, with rarity, power and enchantments by
//! name. The save keeps power and experience; the numbers the game shows are worked out here.

use super::simple::minecraft_dungeons_ids::*;
use super::{panel, row_columns, tabs, GameCtx};
use crate::i18n::tr;
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

const BAG: &str = "/items";
/// The most items the bag holds.
const MOST_ITEMS: usize = 300;
/// The game's own limit isn't known. Far above this the save no longer keeps a tenth of a level.
const MOST_POWER: i64 = 1_000_000;
/// The level whose experience still fits the number the save keeps.
const MOST_LEVEL: i64 = 2_675;
const TIERS: [&str; 4] = ["0", "1", "2", "3"];

fn known(id: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.1 == id).or_else(|| ITEMS.iter().find(|i| i.1.eq_ignore_ascii_case(id)))
}

/// The power the game shows for the number in the save, and the other way round.
fn shown_power(p: f64) -> i64 {
    ((p.max(1.0) - 1.0 + 0.000_01) * 10.0) as i64 + 1
}

fn saved_power(shown: i64) -> f64 {
    (shown - 1) as f64 / 10.0 + 1.0 + 0.000_01
}

fn level_at(xp: i64) -> i64 {
    (((3.0 * xp as f64 + 100.0).sqrt() + 20.0) / 30.0) as i64
}

fn xp_for(level: i64) -> i64 {
    100 * (level - 1) * (3 * level - 1)
}

fn places(kind: Kind) -> u8 {
    match kind {
        Kind::Melee => ON_MELEE,
        Kind::Ranged => ON_RANGED,
        Kind::Armor => ON_ARMOR,
        Kind::Artifact => 0,
    }
}

fn enchantment_name(id: &str) -> &str {
    ENCHANTMENTS.iter().find(|e| e.0 == id).map_or(id, |e| e.1)
}

/// The enchantment taken in one group of three choices, with its level.
fn taken(item: &Value, group: usize) -> Option<(&str, i64)> {
    let all = item["enchantments"].as_array()?;
    let e = all.iter().skip(group * 3).take(3).find(|e| e["level"].as_i64().unwrap_or(0) > 0)?;
    Some((e["id"].as_str()?, e["level"].as_i64()?))
}

/// The item's enchantments with this one taken in a group: an offered one keeps its place, a new
/// one replaces an empty choice, or else the one taken before.
fn with_taken(item: &Value, group: usize, pick: Option<(&str, i64)>) -> Value {
    let mut all = item["enchantments"].as_array().cloned().unwrap_or_default();
    if pick.is_some() {
        while all.len() < group * 3 + 3 {
            all.push(json!({ "id": UNSET, "level": 0 }));
        }
    }
    let end = all.len().min(group * 3 + 3);
    let three = &mut all[(group * 3).min(end)..end];
    let was = three.iter().position(|e| e["level"].as_i64().unwrap_or(0) > 0);
    for e in three.iter_mut() {
        e["level"] = json!(0);
    }
    if let Some((id, level)) = pick {
        let at = three.iter().position(|e| e["id"] == id).or_else(|| three.iter().position(|e| e["id"] == UNSET)).or(was).unwrap_or(0);
        three[at] = json!({ "id": id, "level": level });
    }
    Value::Array(all)
}

/// The carried items with their places in the list.
fn carried(cx: &GameCtx) -> Vec<(usize, &'static Item)> {
    let Some(bag) = cx.get(BAG).and_then(Value::as_array) else { return vec![] };
    bag.iter().enumerate().filter_map(|(n, e)| Some((n, known(e["type"].as_str()?)?))).collect()
}

fn tr_rarity(r: &str) -> &str {
    match r {
        "Common" => tr("Common"),
        "Rare" => tr("Rare"),
        "Unique" => tr("Unique"),
        r => r,
    }
}

fn hero(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(xp) = cx.int("/xp") else { return };
    panel(ui, tr("Hero"), |ui| {
        egui::Grid::new("mcd_hero").num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
            cx.label_as_is(ui, tr("Level"), "/xp");
            let now = level_at(xp);
            if let Some(to) = number_box(ui, "mcd_level", tr("Level"), now, MOST_LEVEL) {
                cx.set("/xp", json!(xp_for(to)));
            }
            ui.end_row();
        });
    });
}

fn number_box(ui: &mut Ui, id: &str, name: &str, now: i64, most: i64) -> Option<i64> {
    let mut to = now;
    let size = [100.0, ui.spacing().interact_size.y];
    let r = ui.push_id(id, |ui| crate::number_input::drag_sized(ui, size, crate::number_input::drag_value(&mut to).range(1..=most).clamp_existing_to_range(false).speed(0.2))).inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    (to != now && !super::only_left(&r, now as f64, to as f64, most as f64, 0)).then_some(to)
}

/// Two items with their places swapped: the first is worn, the second in the bag.
fn swapped(worn: &Value, bag: &Value) -> Option<(Value, Value)> {
    let (mut worn, mut bag) = (worn.clone(), bag.clone());
    let slot = worn.as_object_mut()?.shift_remove("equipmentSlot")?;
    let index = bag.as_object_mut()?.shift_remove("inventoryIndex")?;
    worn["inventoryIndex"] = index;
    bag["equipmentSlot"] = slot;
    Some((worn, bag))
}

fn equipment(ui: &mut Ui, cx: &mut GameCtx) {
    let have = carried(cx);
    let item = |cx: &GameCtx, n: usize| cx.get(&format!("{BAG}/{n}")).cloned().unwrap_or_default();
    panel(ui, tr("Equipment"), |ui| {
        row_columns(ui, 440.0, SLOTS.len(), |ui, range, col| {
            egui::Grid::new(("mcd_worn", col)).num_columns(2).striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
                for i in range {
                    let (slot, kind) = SLOTS[i];
                    let label = match i {
                        0 => tr("Melee weapon").to_string(),
                        1 => tr("Armor").to_string(),
                        2 => tr("Ranged weapon").to_string(),
                        _ => format!("{} {}", tr("Artifact"), i - 2),
                    };
                    let Some((now, _)) = have.iter().find(|(n, _)| item(cx, *n)["equipmentSlot"] == slot).copied() else { continue };
                    cx.label_as_is(ui, &label, &format!("{BAG}/{now}"));
                    let mut list: Vec<(usize, String)> = vec![];
                    for (n, k) in have.iter().filter(|(n, k)| k.0 == kind && (*n == now || !item(cx, *n)["inventoryIndex"].is_null())) {
                        let e = item(cx, *n);
                        let mut name = format!("{}, {}, {}", k.2, tr_rarity(e["rarity"].as_str().unwrap_or("")), shown_power(e["power"].as_f64().unwrap_or(1.0)));
                        let twins = list.iter().filter(|l| l.1 == name || l.1.starts_with(&format!("{name} ("))).count();
                        if twins > 0 {
                            name = format!("{name} ({})", twins + 1);
                        }
                        list.push((*n, name));
                    }
                    list.sort_by(|a, b| a.1.cmp(&b.1));
                    let was = list.iter().find(|l| l.0 == now).map_or(String::new(), |l| l.1.clone());
                    let names: Vec<String> = list.iter().map(|l| l.1.clone()).collect();
                    if let Some(to) = choice_editor_named(ui, slot, &was, &names, 260.0, &label) {
                        if let Some(&(n, _)) = list.iter().find(|l| to == l.1.as_str() && l.0 != now) {
                            if let Some((a, b)) = swapped(&item(cx, now), &item(cx, n)) {
                                cx.set(&format!("{BAG}/{now}"), a);
                                cx.set(&format!("{BAG}/{n}"), b);
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Only items you carry are listed."));
    });
}

const GROUPS: [Kind; 4] = [Kind::Melee, Kind::Ranged, Kind::Armor, Kind::Artifact];

fn group_names() -> [String; 4] {
    [tr("Melee weapons"), tr("Ranged weapons"), tr("Armor"), tr("Artifacts")].map(String::from)
}

/// An enchantment and its level, picked side by side.
fn enchantment(ui: &mut Ui, id: &str, label: &str, kind: Kind, now: Option<(&str, i64)>) -> Option<Option<(String, i64)>> {
    let none = tr("None").to_string();
    let mut list: Vec<(String, Option<&str>)> = vec![(none.clone(), None)];
    list.extend(ENCHANTMENTS.iter().filter(|e| e.2 & places(kind) != 0).map(|e| (e.1.to_string(), Some(e.0))));
    let was = now.map_or(none, |n| enchantment_name(n.0).to_string());
    let names: Vec<String> = list.iter().map(|l| l.0.clone()).collect();
    let mut out = None;
    ui.horizontal(|ui| {
        if let Some(to) = choice_editor_named(ui, id, &was, &names, 220.0, label) {
            if let Some(l) = list.iter().find(|l| to == l.0.as_str() && l.0 != was) {
                out = Some(l.1.map(|e| (e.to_string(), now.map_or(1, |n| n.1).clamp(1, 3))));
            }
        }
        if let Some((e, level)) = now {
            ui.label(tr("Level"));
            let names: Vec<String> = TIERS[1..].iter().map(|t| t.to_string()).collect();
            if let Some(to) = choice_editor_named(ui, &format!("{id}_level"), &level.to_string(), &names, 70.0, tr("Level")) {
                if let Some(l) = TIERS.iter().position(|t| to == *t).filter(|&l| l as i64 != level) {
                    out = Some(Some((e.to_string(), l as i64)));
                }
            }
        }
    });
    out
}

fn details(ui: &mut Ui, cx: &mut GameCtx, n: usize, k: &Item) {
    let at = format!("{BAG}/{n}");
    let Some(item) = cx.get(&at).cloned() else { return };
    ui.strong(k.2); // i18n-ok: the game's own name
    egui::Grid::new("mcd_item").num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
        let rarity = item["rarity"].as_str().unwrap_or("");
        let p = format!("{at}/rarity");
        cx.label_as_is(ui, tr("Rarity"), &p);
        // A Unique is an item of its own, so only the other two can be swapped.
        if ["Common", "Rare"].contains(&rarity) {
            let names = [tr("Common").to_string(), tr("Rare").to_string()];
            if let Some(to) = choice_editor_named(ui, "mcd_rarity", tr_rarity(rarity), &names, 160.0, tr("Rarity")) {
                let to = if to == names[1].as_str() { "Rare" } else { "Common" };
                if to != rarity {
                    cx.set(&p, json!(to));
                }
            }
        } else {
            ui.label(tr_rarity(rarity));
        }
        ui.end_row();
        let p = format!("{at}/power");
        cx.label_as_is(ui, tr("Power"), &p);
        if let Some(to) = number_box(ui, "mcd_power", tr("Power"), shown_power(item["power"].as_f64().unwrap_or(1.0)), MOST_POWER) {
            cx.set(&p, json!(saved_power(to)));
        }
        ui.end_row();
        if k.0 == Kind::Artifact {
            return;
        }
        let p = format!("{at}/enchantments");
        let groups = item["enchantments"].as_array().map_or(0, |e| e.len() / 3);
        for g in 0..(groups + 1).min(3) {
            let label = format!("{} {}", tr("Enchantment"), g + 1);
            cx.label_as_is(ui, &label, &p);
            if let Some(to) = enchantment(ui, &format!("mcd_enchantment{g}"), &label, k.0, taken(&item, g)) {
                let all = with_taken(&item, g, to.as_ref().map(|t| (t.0.as_str(), t.1)));
                if item["enchantments"].is_array() {
                    cx.set(&p, all);
                } else {
                    let mut whole = item.clone();
                    whole["enchantments"] = all;
                    cx.set(&at, whole);
                }
            }
            ui.end_row();
        }
        cx.label_as_is(ui, tr("Gilded with"), &format!("{at}/netheriteEnchant"));
        let gilded = &item["netheriteEnchant"];
        let now = gilded["id"].as_str().zip(gilded["level"].as_i64());
        if let Some(to) = enchantment(ui, "mcd_gilded", tr("Gilded with"), k.0, now) {
            let mut whole = item.clone();
            match to {
                Some((id, level)) => whole["netheriteEnchant"] = json!({ "id": id, "level": level }),
                None => drop(whole.as_object_mut().and_then(|o| o.shift_remove("netheriteEnchant"))),
            }
            cx.set(&at, whole);
        }
        ui.end_row();
    });
}

fn items(ui: &mut Ui, cx: &mut GameCtx) {
    let have = carried(cx);
    panel(ui, tr("Items"), |ui| {
        let g = tabs(ui, "mcd_group", &group_names());
        let mut rows: Vec<&(usize, &Item)> = have.iter().filter(|(_, k)| k.0 == GROUPS[g]).collect();
        if rows.is_empty() {
            ui.weak(tr("Nothing here."));
            return;
        }
        rows.sort_by_key(|(n, k)| (k.2, *n));
        let sid = egui::Id::new(("mcd_item_picked", g));
        let mut picked = ui.data(|d| d.get_temp::<usize>(sid)).filter(|p| rows.iter().any(|r| r.0 == *p)).unwrap_or(rows[0].0);
        egui::ScrollArea::both().show_list(ui, ("mcd_items", g), 300.0, |ui| {
            egui::Grid::new(("mcd_items", g)).num_columns(5).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for head in [tr("Item"), tr("Rarity"), tr("Power"), tr("Worn"), tr("Enchantments")] {
                    ui.strong(head); // i18n-ok: translated above
                }
                ui.end_row();
                for (n, k) in &rows {
                    let e = cx.get(&format!("{BAG}/{n}")).cloned().unwrap_or_default();
                    if ui.push_id(n, |ui| ui.selectable_label(picked == *n, k.2)).inner.clicked() {
                        picked = *n;
                    }
                    ui.label(tr_rarity(e["rarity"].as_str().unwrap_or("")));
                    ui.label(shown_power(e["power"].as_f64().unwrap_or(1.0)).to_string());
                    ui.label(if e["equipmentSlot"].is_string() { tr("Yes") } else { "" });
                    let mut on: Vec<String> = (0..3).filter_map(|g| taken(&e, g)).map(|(id, l)| format!("{} {l}", enchantment_name(id))).collect();
                    on.extend(e["netheriteEnchant"]["id"].as_str().map(|id| format!("{} {}", enchantment_name(id), e["netheriteEnchant"]["level"])));
                    ui.label(on.join(", "));
                    ui.end_row();
                }
            });
        });
        ui.data_mut(|d| d.insert_temp(sid, picked));
        ui.add_space(6.0);
        if let Some((n, k)) = rows.iter().find(|r| r.0 == picked) {
            details(ui, cx, *n, k);
        }
    });
}

/// The bag with one more item, as strong as the strongest there.
fn added(bag: &[Value], k: &Item) -> Value {
    let index = bag.iter().filter_map(|e| e["inventoryIndex"].as_i64()).max().unwrap_or(-1) + 1;
    let power = bag.iter().filter_map(|e| e["power"].as_f64()).fold(1.0, f64::max);
    let mut all = bag.to_vec();
    all.push(json!({
        "inventoryIndex": index,
        "markedNew": true,
        "power": power,
        "rarity": if k.1.contains('_') { "Unique" } else { "Common" },
        "type": k.1,
        "upgraded": false,
    }));
    Value::Array(all)
}

fn add(ui: &mut Ui, cx: &mut GameCtx) {
    let bag = cx.get(BAG).and_then(Value::as_array).cloned().unwrap_or_default();
    panel(ui, tr("Add items"), |ui| {
        let g = tabs(ui, "mcd_add_group", &group_names());
        let q = super::screens2::filter_box(ui, "mcd_add", tr("Find an item"));
        let mut rows: Vec<&Item> = ITEMS.iter().filter(|k| k.3 && k.0 == GROUPS[g] && (q.is_empty() || k.2.to_lowercase().contains(&q))).collect();
        rows.sort_by_key(|k| k.2);
        if rows.is_empty() {
            ui.weak(tr("Nothing here."));
            return;
        }
        let can = cx.can_edit("/xp") && bag.len() < MOST_ITEMS;
        egui::ScrollArea::both().show_list(ui, ("mcd_add_list", g), 480.0, |ui| {
            row_columns(ui, 330.0, rows.len(), |ui, range, col| {
                egui::Grid::new(("mcd_add", g, col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Item"));
                    ui.strong("");
                    ui.end_row();
                    for k in &rows[range] {
                        ui.label(k.2); // i18n-ok: the game's own name
                        let r = ui.push_id(k.1, |ui| ui.add_enabled(can, egui::Button::new(tr("Add")))).inner;
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{} {}", tr("Add"), k.2)));
                        if r.clicked() {
                            cx.set(BAG, added(&bag, k));
                        }
                        ui.end_row();
                    }
                });
            });
        });
        ui.weak(tr("New gear is as strong as the best item you carry. Set its rarity, power and enchantments under Items."));
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    hero(ui, cx);
    equipment(ui, cx);
    items(ui, cx);
    add(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_match_what_the_game_shows() {
        assert_eq!((shown_power(1.0), shown_power(12.03103637695313)), (1, 111));
        assert!((1..=999).all(|n| shown_power(saved_power(n)) == n));
        assert!((1..=MOST_LEVEL).all(|n| level_at(xp_for(n)) == n && xp_for(n) <= i64::from(i32::MAX)));
    }

    #[test]
    fn one_enchantment_is_taken_in_each_group() {
        let item = json!({ "enchantments": [{ "id": "Freezing", "level": 0 }, { "id": "CriticalHit", "level": 3 }, { "id": "Unset", "level": 0 }] });
        assert_eq!(taken(&item, 0), Some(("CriticalHit", 3)));
        assert_eq!(taken(&item, 1), None);
        let ids = |v: &Value| v.as_array().unwrap().iter().map(|e| (e["id"].as_str().unwrap().to_string(), e["level"].as_i64().unwrap())).collect::<Vec<_>>();
        let s = |v: &[(&str, i64)]| v.iter().map(|e| (e.0.to_string(), e.1)).collect::<Vec<_>>();
        assert_eq!(ids(&with_taken(&item, 0, Some(("Freezing", 2)))), s(&[("Freezing", 2), ("CriticalHit", 0), ("Unset", 0)]));
        assert_eq!(ids(&with_taken(&item, 0, Some(("Echo", 1)))), s(&[("Freezing", 0), ("CriticalHit", 0), ("Echo", 1)]));
        assert_eq!(ids(&with_taken(&item, 0, None)), s(&[("Freezing", 0), ("CriticalHit", 0), ("Unset", 0)]));
        assert_eq!(ids(&with_taken(&item, 1, Some(("Echo", 1))))[3..], s(&[("Echo", 1), ("Unset", 0), ("Unset", 0)]));
        assert_eq!(ids(&with_taken(&json!({}), 0, None)), []);
    }

    #[test]
    fn a_worn_item_goes_back_to_the_place_of_the_new_one() {
        let (a, b) = swapped(&json!({ "type": "Sword", "equipmentSlot": "MeleeGear" }), &json!({ "type": "Axe", "inventoryIndex": 7 })).unwrap();
        assert_eq!((a["inventoryIndex"].as_i64(), b["equipmentSlot"].as_str()), (Some(7), Some("MeleeGear")));
        assert!(a.get("equipmentSlot").is_none() && b.get("inventoryIndex").is_none());
        let bag = added(&[a, b], known("Sword_Unique1").unwrap());
        assert_eq!((bag[2]["inventoryIndex"].as_i64(), bag[2]["rarity"].as_str()), (Some(8), Some("Unique")));
    }
}
