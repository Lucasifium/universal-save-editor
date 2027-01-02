//! The Messenger: Time Shards, the gear for getting around, and what else each slot carries.
//! A slot keeps its items as two lists of the same length, item numbers and counts.

use super::simple::messenger_ids::{GEAR, OTHERS, SHARDS};
use super::{panel, GameCtx};
use crate::i18n::{tr, trf};
use eframe::egui::{self, RichText, Ui};
use serde_json::{json, Value};

/// The game's own limit isn't known, so this is the highest number the save keeps.
const MOST: i64 = i32::MAX as i64;
/// The slot's items as `(number, count)`, or `None` when the lists don't match up.
fn items(cx: &GameCtx, at: &str) -> Option<Vec<(i64, i64)>> {
    let whole = |key: &str| cx.get(&format!("{at}/items/{key}"))?.as_array()?.iter().map(Value::as_i64).collect::<Option<Vec<i64>>>();
    let (ids, counts) = (whole("keys")?, whole("values")?);
    (ids.len() == counts.len()).then(|| ids.into_iter().zip(counts).collect())
}

/// Sets how many of `item` the slot has; none takes it off both lists.
fn put(cx: &mut GameCtx, at: &str, have: &[(i64, i64)], item: i64, count: i64) {
    let place = have.iter().position(|i| i.0 == item);
    if let (Some(i), 1..) = (place, count) {
        cx.set(&format!("{at}/items/values/{i}"), json!(count));
        return;
    }
    let mut next: Vec<_> = have.iter().copied().filter(|i| i.0 != item).collect();
    if count > 0 {
        next.push((item, count));
    }
    cx.set(&format!("{at}/items/keys"), next.iter().map(|i| i.0).collect());
    cx.set(&format!("{at}/items/values"), next.iter().map(|i| i.1).collect());
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let slots = cx.get("/saveSlots").and_then(Value::as_array).map_or(0, Vec::len);
    let used: Vec<(usize, String)> = (0..slots).map(|n| (n, format!("/saveSlots/{n}"))).filter(|s| !cx.flag(&format!("{}/empty", s.1))).collect();
    if used.is_empty() {
        return;
    }
    panel(ui, tr("Items"), |ui| {
        for (n, at) in &used {
            let Some(have) = items(cx, at) else { continue };
            let count = |item: i64| have.iter().find(|i| i.0 == item).map_or(0, |i| i.1);
            ui.label(RichText::new(trf("Save slot {0}", &[&(n + 1)])).strong());
            egui::Grid::new(("messenger", n)).num_columns(2).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                ui.label(SHARDS.1); // i18n-ok: a name of the game
                let was = count(SHARDS.0);
                let mut v = was;
                let drag = crate::number_input::drag_value(&mut v).range(0..=MOST).clamp_existing_to_range(false);
                let r = crate::number_input::drag_sized(ui, [90.0, ui.spacing().interact_size.y], drag);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, SHARDS.1));
                if v != was && !super::only_left(&r, was as f64, v as f64, MOST as f64, 0) {
                    put(cx, at, &have, SHARDS.0, v);
                }
                ui.end_row();
                for (item, name) in GEAR {
                    ui.label(name); // i18n-ok: a name of the game
                    let was = count(item) > 0;
                    let mut on = was;
                    let r = ui.add(egui::Checkbox::without_text(&mut on));
                    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, name));
                    if on != was {
                        put(cx, at, &have, item, i64::from(on));
                    }
                    ui.end_row();
                }
            });
            let rest: Vec<String> = OTHERS.iter().filter(|o| count(o.0) > 0).map(|o| if count(o.0) > 1 { format!("{} ×{}", o.1, count(o.0)) } else { o.1.to_string() }).collect();
            if !rest.is_empty() {
                ui.add_space(4.0);
                ui.weak(tr("Also carried (shown only):"));
                ui.label(rest.join(", ")); // i18n-ok: names of the game
            }
            ui.add_space(10.0);
        }
        ui.weak(tr("Gear you add early lets you into places the story opens later. Shop upgrades are bought in the game with the shards."));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(root: &Value, item: i64, count: i64) -> Vec<(String, Value)> {
        let mut cx = GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None };
        let have = items(&cx, "/s").unwrap();
        put(&mut cx, "/s", &have, item, count);
        cx.edits
    }

    #[test]
    fn both_lists_stay_the_same_length() {
        let root = json!({"s": {"items": {"keys": [50, 0, 7], "values": [1, 90, 1]}}});
        assert_eq!(after(&root, 0, 500), [("/s/items/values/1".to_string(), json!(500))]);
        assert_eq!(after(&root, 6, 1), [("/s/items/keys".to_string(), json!([50, 0, 7, 6])), ("/s/items/values".to_string(), json!([1, 90, 1, 1]))]);
        assert_eq!(after(&root, 7, 0), [("/s/items/keys".to_string(), json!([50, 0])), ("/s/items/values".to_string(), json!([1, 90]))]);
    }
}
