//! Dave the Diver: ingredients, materials and staff by name. `Ingredients` is keyed by the
//! ingredient's number; `InventoryItemSlot` by a made-up id, each entry holding its `itemID`.

use super::{join, keys};
use super::simple::dave_ids::{Kind, ITEMS, NEW_ID};
use super::{panel, quick_action, row_columns, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use md5::{Digest, Md5};
use serde_json::{json, Value};

/// cap: the game's own item table stops every ingredient and material at 9,999.
const MOST: i64 = 9999;
/// cap: staff are trained up to level 20.
const STAFF_MOST: i64 = 20;
/// The game's own limit isn't known, so this is the highest number the save keeps.
const STAT_MOST: i64 = i32::MAX as i64;
const BAG: &str = "/InventoryItemSlot";

fn item(id: i64) -> Option<&'static (u32, &'static str, Kind)> {
    ITEMS.binary_search_by_key(&id, |i| i64::from(i.0)).ok().map(|i| &ITEMS[i])
}

fn name(id: i64) -> String {
    item(id).map_or_else(|| trf("Item {0}", &[&id]), |i| i.1.to_string())
}

/// What a person is called: `Staff_03_Calorina` reads "Calorina".
fn person(name: &str) -> String {
    let short = name.trim_start_matches("Staff_").trim_start_matches(|c: char| c.is_ascii_digit() || c == '_');
    crate::names::humanize(if short.is_empty() { name } else { short })
}

/// An id for a new entry, in the form the game gives its own.
fn new_id(item: u32, index: i64) -> String {
    let h: String = Md5::digest(format!("{item} {index}")).iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-4{}-a{}-{}", &h[..8], &h[8..12], &h[13..16], &h[17..20], &h[20..])
}

/// The carried items with one of `item` more. The game numbers the entries in `index`.
fn added(bag: &Value, item: u32) -> Option<Value> {
    let mut bag = bag.as_object()?.clone();
    let index = bag.values().filter_map(|v| v.get("index")?.as_i64()).max().map_or(0, |n| n + 1);
    let id = new_id(item, index);
    bag.insert(id.clone(), json!({NEW_ID: id, "index": index, "itemID": item, "totalCount": 1, "isNew": true}));
    Some(Value::Object(bag))
}

/// Rows of `(name, where its entry is)` with a drag box for each of `cols`: heading, key, most.
#[allow(clippy::too_many_arguments)]
fn table(ui: &mut Ui, cx: &mut GameCtx, id: &str, hint: &str, first: &str, rows: &[(String, String)], cols: &[(&str, &str, i64)]) {
    // Short lists need no filter.
    let q = if rows.len() >= super::simple::FILTER_FROM { super::screens2::filter_box(ui, id, hint) } else { String::new() };
    let shown: Vec<&(String, String)> = rows.iter().filter(|r| q.is_empty() || r.0.to_lowercase().contains(&q)).collect();
    let cols: Vec<_> = cols.iter().filter(|c| rows.iter().any(|r| cx.get(&format!("{}/{}", r.1, c.1)).is_some())).collect();
    egui::ScrollArea::both().show_list(ui, id, 480.0, |ui| {
        row_columns(ui, 230.0 + 80.0 * cols.len() as f32, shown.len(), |ui, range, col| {
            egui::Grid::new((id, col)).num_columns(cols.len() + 1).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.strong(first); // i18n-ok: translated by the caller
                for c in &cols {
                    ui.strong(c.0); // i18n-ok: translated by the caller
                }
                ui.end_row();
                for (name, at) in &shown[range] {
                    cx.label_as_is(ui, name, &format!("{at}/{}", cols.first().map_or("", |c| c.1)));
                    for (what, key, most) in &cols {
                        let p = format!("{at}/{key}");
                        let Some(have) = cx.get(&p).and_then(Value::as_f64) else {
                            ui.label("");
                            continue;
                        };
                        let whole = cx.get(&p).is_some_and(|v| !v.is_f64());
                        let mut v = have;
                        let drag = crate::number_input::drag_value(&mut v).range(0.0..=*most as f64).clamp_existing_to_range(false).max_decimals(0).speed(0.3);
                        let r = crate::number_input::drag_sized(ui, [64.0, ui.spacing().interact_size.y], drag);
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{name}, {what}")));
                        if v != have && !super::only_left(&r, have, v, *most as f64, 0) {
                            cx.set(&p, if whole { json!(v.round() as i64) } else { json!(v.round()) });
                        }
                    }
                    ui.end_row();
                }
            });
        });
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let mut food: Vec<(String, String)> = keys(cx, "/Ingredients").iter().filter_map(|k| Some((name(k.parse().ok()?), join("/Ingredients", k)))).collect();
    food.sort();
    if !food.is_empty() {
        panel(ui, &trf("Ingredients ({0})", &[&food.len()]), |ui| {
            let cols = [(tr("Count"), "count", MOST), (tr("Branch"), "branchCount", MOST)];
            table(ui, cx, "dave_food", tr("e.g. tuna"), tr("Ingredient"), &food, &cols);
        });
    }
    // A count of -1 marks something there is only one of.
    let bag: Vec<(i64, String, i64)> = keys(cx, BAG)
        .iter()
        .map(|k| join(BAG, k))
        .filter_map(|at| Some((cx.int(&format!("{at}/itemID"))?, at.clone(), cx.int(&format!("{at}/totalCount"))?)))
        .filter(|b| b.2 >= 0)
        .collect();
    let material = |id: i64| item(id).is_some_and(|i| i.2 == Kind::Material);
    if cx.get(BAG).is_some_and(Value::is_object) {
        let low: Vec<&String> = bag.iter().filter(|b| material(b.0) && b.2 < MOST).map(|b| &b.1).collect();
        let tip = tr("Raises every ore, salvage and fish part you already have to 9,999, the most the game keeps. Boss parts are left alone.");
        if quick_action(ui, tr("Max crafting materials"), tip, !low.is_empty(), tr("Every material you have is at its most already.")) {
            for at in low {
                cx.set(&format!("{at}/totalCount"), json!(MOST));
            }
        }
        let mut rows: Vec<(String, String)> = bag.iter().filter(|b| material(b.0)).map(|b| (name(b.0), b.1.clone())).collect();
        rows.sort();
        panel(ui, &trf("Materials ({0})", &[&rows.len()]), |ui| {
            let mut missing: Vec<_> = ITEMS.iter().filter(|i| i.2 == Kind::Material && !bag.iter().any(|b| b.0 == i64::from(i.0))).collect();
            missing.sort_by_key(|i| i.1);
            if !missing.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(tr("Add a material"));
                    let list: Vec<String> = missing.iter().map(|i| i.1.to_string()).collect();
                    if let Some(to) = choice_editor_named(ui, "dave_add", tr("Pick one"), &list, 260.0, tr("Add a material")) {
                        let new = missing.iter().find(|i| Some(i.1) == to.as_str()).and_then(|i| added(cx.get(BAG)?, i.0));
                        if let Some(new) = new {
                            cx.set(BAG, new);
                        }
                    }
                });
                ui.add_space(4.0);
            }
            table(ui, cx, "dave_materials", tr("e.g. ore"), tr("Material"), &rows, &[(tr("Count"), "totalCount", MOST)]);
        });
    }
    let mut staff: Vec<(String, String)> = keys(cx, "/Staff").iter().map(|k| join("/Staff", k)).filter_map(|at| Some((person(cx.get(&format!("{at}/name"))?.as_str()?), at))).collect();
    staff.sort();
    if !staff.is_empty() {
        panel(ui, &trf("Staff ({0})", &[&staff.len()]), |ui| {
            let cols = [(tr("Level"), "level", STAFF_MOST), (tr("Cooking"), "cook", STAT_MOST), (tr("Serving"), "serving", STAT_MOST), (tr("Procurement"), "dispatch", STAT_MOST), (tr("Appeal"), "charm", STAT_MOST)];
            table(ui, cx, "dave_staff", "", tr("Name"), &staff, &cols);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_material_gets_an_entry_like_the_games_own() {
        assert!(ITEMS.windows(2).all(|w| w[0].0 < w[1].0));
        let bag = json!({"a": {"GUID": "a", "index": 4, "itemID": 1014018, "totalCount": 21, "isNew": false}});
        let new = added(&bag, 1015004).unwrap();
        let (id, v) = new.as_object().unwrap().iter().next_back().unwrap();
        assert_eq!((id.len(), id.matches('-').count(), id.as_bytes()[14]), (36, 4, b'4'));
        assert_eq!(v, &json!({"GUID": id, "index": 5, "itemID": 1015004, "totalCount": 1, "isNew": true}));
        assert_eq!(new["a"], bag["a"]);
        assert_eq!((name(1015004), name(5)), ("Iron Ore".into(), "Item 5".into()));
        assert_eq!((person("Staff_03_Calorina"), person("Staff_Dave"), person("Staff_11")), ("Calorina".into(), "Dave".into(), "Staff 11".into()));
    }
}
