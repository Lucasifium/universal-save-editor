//! Death Must Die: the bonuses on the gear each hero wears and on what is in the backpack and stash.
//! The names come from DeathMustDieSaveEditor (Apache-2.0).

use super::{panel, row_columns, GameCtx};
use crate::fmt::death_must_die_names::{AFFIXES, STASHES};
use crate::i18n::tr;
use crate::json_view::pointer_escape;
use crate::widgets::ListBox as _;
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

const PROFILE: &str = "/serializedSaveData/values/0";
/// The game's own limit isn't known, so this is the highest number the save keeps.
const MOST: i64 = i32::MAX as i64;

/// One item, with every place the save keeps it in: the stash is written more than once.
struct Item {
    place: String,
    code: String,
    kind: i64,
    rarity: i64,
    tier: i64,
    /// Name code and value of each bonus.
    bonuses: Vec<(String, i64)>,
    paths: Vec<String>,
}

fn affix_name(code: &str) -> &str {
    crate::packed_text!("fmt/data/death_must_die_affixes.tsv").lines().filter_map(|l| l.split_once('\t')).find(|l| l.0 == code).map_or(code, |l| l.1)
}

fn bonuses(item: &Value) -> Vec<(String, i64)> {
    let list = item.get(AFFIXES).and_then(Value::as_array).into_iter().flatten();
    // An entry that doesn't read ends the list, so that places stay right.
    list.map_while(|a| Some((a.get("Code")?.as_str()?.to_string(), a.get("Levels")?.as_i64()?))).collect()
}

/// Adds the items under `v`. The ones with a name of their own always have the same bonuses, so
/// only those the game made up are taken.
fn collect(v: &Value, path: &str, place: &str, out: &mut Vec<Item>) {
    match v {
        Value::Object(m) => {
            let int = |k: &str| m.get(k).and_then(Value::as_i64);
            if let (Some(code), Some(kind), Some(rarity), Some(tier)) = (m.get("Code").and_then(Value::as_str), int("Type"), int("Rarity"), int("TierIndex")) {
                let bonuses = bonuses(v);
                if m.get("IsUnique") != Some(&Value::Bool(false)) || code.is_empty() || bonuses.is_empty() {
                    return;
                }
                match out.iter_mut().find(|i| i.code == code && i.bonuses == bonuses) {
                    Some(same) => same.paths.push(path.into()),
                    None => out.push(Item { place: place.into(), code: code.into(), kind, rarity, tier, bonuses, paths: vec![path.into()] }),
                }
                return;
            }
            for (k, v) in m {
                collect(v, &format!("{path}/{}", pointer_escape(k)), place, out);
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                collect(v, &format!("{path}/{i}"), place, out);
            }
        }
        _ => {}
    }
}

fn items(cx: &GameCtx) -> Vec<Item> {
    let mut out = vec![];
    let heroes = format!("{PROFILE}/InventoryData");
    for (i, hero) in cx.get(&heroes).and_then(Value::as_array).into_iter().flatten().enumerate() {
        let name = hero.get("CharacterCode").and_then(Value::as_str).unwrap_or_default();
        collect(hero, &format!("{heroes}/{i}"), name, &mut out);
    }
    for (key, place) in [("BackpackState", tr("Backpack")), ("StashJson", tr("Stash")), ("StashState", tr("Stash")), (STASHES, tr("Stash"))] {
        let at = format!("{PROFILE}/{key}");
        if let Some(v) = cx.get(&at) {
            collect(v, &at, place, &mut out);
        }
    }
    out
}

fn title(item: &Item) -> String {
    let rarity = [tr("Broken"), tr("Common"), tr("Rare"), tr("Epic"), tr("Mythic"), tr("Immortal")];
    let kind = [tr("Weapon"), tr("Head"), tr("Torso"), tr("Hands"), tr("Waist"), tr("Feet"), tr("Ring"), tr("Amulet"), tr("Relic"), tr("Jewel")];
    let name = |list: &[&str], at: i64| usize::try_from(at).ok().and_then(|i| list.get(i)).map_or_else(|| at.to_string(), |s| s.to_string());
    format!("{} · {} · {} {}", name(&kind, item.kind), name(&rarity, item.rarity), tr("Tier"), item.tier + 1)
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let items = items(cx);
    if items.is_empty() {
        return;
    }
    panel(ui, tr("Gear bonuses"), |ui| {
        let mut places: Vec<&str> = vec![];
        for i in &items {
            if !places.contains(&i.place.as_str()) {
                places.push(&i.place);
            }
        }
        let sid = egui::Id::new("death_must_die_place");
        let mut at = ui.data(|d| d.get_temp::<usize>(sid)).unwrap_or(0).min(places.len() - 1);
        ui.horizontal_wrapped(|ui| {
            for (n, place) in places.iter().enumerate() {
                if ui.selectable_label(at == n, *place).clicked() {
                    at = n;
                    ui.data_mut(|d| d.insert_temp(sid, n));
                }
            }
        });
        let shown: Vec<&Item> = items.iter().filter(|i| i.place == places[at]).collect();
        egui::ScrollArea::both().show_list(ui, ("death_must_die_gear", at), 480.0, |ui| {
            row_columns(ui, 380.0, shown.len(), |ui, range, col| {
                egui::Grid::new(("death_must_die_items", at, col)).num_columns(2).striped(false).spacing([14.0, 4.0]).show(ui, |ui| {
                    for item in &shown[range] {
                        ui.strong(title(item));
                        ui.end_row();
                        for (n, (code, was)) in item.bonuses.iter().enumerate() {
                            let paths: Vec<String> = item.paths.iter().map(|p| format!("{p}/{AFFIXES}/{n}/Levels")).collect();
                            cx.label_as_is(ui, affix_name(code), &paths[0]);
                            let mut now = *was;
                            let size = [70.0, ui.spacing().interact_size.y];
                            let r = ui.push_id(&paths[0], |ui| crate::number_input::drag_sized(ui, size, crate::number_input::drag_value(&mut now).range(0..=MOST).clamp_existing_to_range(false).speed(0.2))).inner;
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, affix_name(code)));
                            if now != *was && !super::only_left(&r, *was as f64, now as f64, MOST as f64, 0) {
                                for p in &paths {
                                    cx.set(p, json!(now));
                                }
                            }
                            ui.end_row();
                        }
                    }
                });
            });
        });
        ui.weak(tr("Unique items aren't listed: the game always gives them the same bonuses."));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_kept_twice_is_listed_once() {
        let item = json!({ "Code": "6f1c", "Type": 6, "Rarity": 4, "TierIndex": 0, "IsUnique": false, "Affixes": [{ "Code": "h", "Levels": 36 }] });
        let unique = json!({ "Code": "Socks", "Type": 5, "Rarity": 5, "TierIndex": 0, "IsUnique": true, "Affixes": [{ "Code": "ms", "Levels": 40 }] });
        let mut out = vec![];
        collect(&json!({ "Pages": [{ "Items": [unique, item] }] }), "/a", "Stash", &mut out);
        collect(&json!({ "Items": [item] }), "/b", "Stash", &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].paths, ["/a/Pages/0/Items/1", "/b/Items/0"]);
        assert_eq!(affix_name("h"), "Health");
    }
}
