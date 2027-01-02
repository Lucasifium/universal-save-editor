//! Resident Evil 2 and 3 (2019, 2020): puts herbs, ammunition, powder and weapon parts into the
//! item box. The box is a fixed row of slots filled from the front, an empty one being item 0
//! and weapon -1, so a new stack goes behind the last one. Keys and story items aren't
//! offered.

use super::simple::Spec;
use super::{panel, GameCtx};
use crate::i18n::tr;
use crate::widgets::choice_editor_named;
use eframe::egui::{self, Ui};
use serde_json::Value;

const BOX: &str = "/#7c416083/GameSaveDataList/@2989408382/SaveData/_Items";

/// The item ids that can be added: herbs and sprays, ammunition, powder and weapon parts.
fn offered(game: &str) -> &'static [std::ops::RangeInclusive<u32>] {
    if game.starts_with("Resident Evil 2") {
        &[1..=11, 15..=27, 36..=39, 48..=66]
    } else {
        &[1..=9, 31..=39, 61..=64, 76..=101]
    }
}

/// The first empty slot after the last full one, or any empty one when the last slot is full.
fn free_slot(slots: &[Value]) -> Option<usize> {
    let full = |s: &Value| s.pointer("/DefaultItem/ItemId").and_then(Value::as_i64) != Some(0) || s.pointer("/DefaultItem/WeaponId").and_then(Value::as_i64) != Some(-1);
    let at = slots.iter().rposition(full).map_or(0, |i| i + 1);
    if at < slots.len() {
        Some(at)
    } else {
        slots.iter().position(|s| !full(s))
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx, s: &Spec) {
    let ranges = offered(s.name);
    let at = super::simple::resolve(cx.root, BOX);
    let Some(slot) = cx.get(&at).and_then(Value::as_array).and_then(|a| free_slot(a)) else { return };
    let field = |f: &str| format!("{at}/{slot}/DefaultItem/{f}");
    let (id, count) = (field("ItemId"), field("Count"));
    if !cx.can_edit(&id) || !cx.can_edit(&count) {
        return;
    }
    let mut names: Vec<(u32, &str)> = vec![];
    for (key, name) in s.tables.first().map_or(&[][..], |t| t.names) {
        let Some(n) = key.strip_suffix(" -1").and_then(|n| n.parse().ok()) else { continue };
        if ranges.iter().any(|r| r.contains(&n)) && !names.iter().any(|h| h.1 == *name) {
            names.push((n, name));
        }
    }
    names.sort_by_key(|n| n.1);
    let (pick, many) = (egui::Id::new("re_box_item"), egui::Id::new("re_box_count"));
    let mut n = ui.data(|d| d.get_temp::<i64>(many)).unwrap_or(1);
    let mut item = ui.data(|d| d.get_temp::<u32>(pick)).filter(|i| names.iter().any(|h| h.0 == *i));
    panel(ui, tr("Add to the item box"), |ui| {
        ui.horizontal_wrapped(|ui| {
            let now = item.and_then(|i| names.iter().find(|h| h.0 == i)).map_or(tr("Pick an item"), |h| h.1);
            let list: Vec<String> = names.iter().map(|h| h.1.to_string()).collect();
            if let Some(to) = choice_editor_named(ui, "re_box", now, &list, 260.0, tr("Item")) {
                item = names.iter().find(|h| Some(h.1) == to.as_str()).map(|h| h.0);
            }
            ui.label(tr("Count"));
            let r = crate::number_input::drag(ui, crate::number_input::drag_value(&mut n).range(1..=99));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, tr("Count")));
            if ui.add_enabled(item.is_some(), egui::Button::new(tr("Add"))).clicked() {
                cx.set(&id, Value::from(item.unwrap_or_default()));
                cx.set(&count, Value::from(n));
            }
        });
        ui.weak(tr("The item goes in a free slot of the box."));
    });
    ui.data_mut(|d| {
        d.insert_temp(many, n);
        if let Some(i) = item {
            d.insert_temp(pick, i);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_new_stack_goes_behind_the_last_one() {
        let slot = |item: i64, weapon: i64| json!({"DefaultItem": {"ItemId": item, "WeaponId": weapon}});
        assert_eq!(free_slot(&[slot(0, -1), slot(0, -1)]), Some(0));
        assert_eq!(free_slot(&[slot(15, -1), slot(0, -1), slot(0, 1), slot(0, -1)]), Some(3));
        assert_eq!(free_slot(&[slot(15, -1), slot(0, -1), slot(15, -1)]), Some(1));
        assert_eq!(free_slot(&[slot(15, -1)]), None);
        assert_eq!(free_slot(&[]), None);
    }
}
