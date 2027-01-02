//! Yakuza: Like a Dragon's bag: every item by name, up to the most the bag holds. The save is
//! JSON; an item that was never held isn't in its list, so giving one a count adds it there. The
//! game itself leaves used-up items in the list at 0.

use super::{note_edited, panel, row_columns, GameCtx};
use crate::fmt::yakuza7_items::ITEMS;
use crate::i18n::tr;
use eframe::egui::{self, Ui};
use crate::widgets::ListBox;
use serde_json::{json, Value};
use std::collections::HashMap;

const BAG: &str = "/player/carry_item/m_list";

/// Lumber, cloth, metal, glass, plastic, hides, stones and small parts. The one metal whose
/// limit isn't known is left out, and so are the ores, pearls and ingots that are mostly sold.
fn is_material(id: i64) -> bool {
    (4973..=5009).contains(&id) && id != 5006
}

/// Only Yakuza: Like a Dragon has the business game with this bag; Infinite Wealth numbers its
/// items differently.
pub fn is(root: &Value) -> bool {
    root.pointer("/mg_upstart").is_some() && root.pointer(BAG).is_some_and(Value::is_array)
}

/// Item number → its place in the bag's list.
fn places(cx: &GameCtx) -> HashMap<i64, usize> {
    let mut out = HashMap::new();
    if let Some(Value::Array(a)) = cx.get(BAG) {
        for (i, e) in a.iter().enumerate() {
            if let Some(id) = e.pointer("/m_item_id/puid").and_then(Value::as_i64) {
                out.entry(id).or_insert(i);
            }
        }
    }
    out
}

fn count_at(i: usize) -> String {
    format!("{BAG}/{i}/m_count")
}

/// The crafting materials in the bag, for the "Max crafting materials" button.
pub fn material_stacks(cx: &GameCtx) -> Vec<super::crafting::Stack> {
    let at = places(cx);
    ITEMS
        .iter()
        .filter(|(id, ..)| is_material(*id))
        .filter_map(|(id, name, cap)| {
            let p = count_at(*at.get(id)?);
            Some(super::crafting::Stack { have: cx.int(&p)?, paths: vec![p], name: name.to_string(), cap: *cap, create: vec![] })
        })
        .collect()
}

/// The bag's list with `count` of an item that isn't in it yet, written as the others are.
fn with_new(list: &[Value], id: i64, count: i64) -> Vec<Value> {
    let mut e = list.first().cloned().unwrap_or_else(|| json!({".ver": 1, "m_count": 0, "m_item_id": {"puid": 0}}));
    e["m_count"] = count.into();
    e["m_item_id"]["puid"] = id.into();
    list.iter().cloned().chain([e]).collect()
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let at = places(cx);
    let mut rows: Vec<&(i64, &str, i64)> = ITEMS.iter().collect();
    rows.sort_by_key(|r| r.1.to_lowercase());
    panel(ui, "Bag", |ui| {
        super::crafting::button(super::Game::YakuzaDe, ui, cx);
        let q = super::simple::filter(ui, "yakuza7", rows.len());
        rows.retain(|r| q.is_empty() || r.1.to_lowercase().contains(&q));
        egui::ScrollArea::vertical().show_list(ui, "yakuza7_bag", 420.0, |ui| {
            row_columns(ui, 330.0, rows.len(), |ui, range, col| {
                egui::Grid::new(("yakuza7_items", col)).num_columns(2).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                    for (id, name, cap) in &rows[range] {
                        ui.label(*name); // i18n-ok: an item's name
                        item_cell(ui, cx, at.get(id).copied(), *id, name, *cap);
                        ui.end_row();
                    }
                });
            });
        });
        ui.weak(tr("What the party carries, up to the most the bag holds of each. Items in the item box, gear and key items aren't in this list."));
    });
}

/// A number box held to 0..=`cap`; a larger count stays until it is changed.
fn item_cell(ui: &mut Ui, cx: &mut GameCtx, at: Option<usize>, id: i64, name: &str, cap: i64) {
    let p = at.map(count_at);
    let have = p.as_ref().and_then(|p| cx.int(p)).unwrap_or(0);
    if p.as_ref().is_some_and(|p| cx.modified(p)) {
        note_edited(ui);
    }
    let mut v = have;
    ui.horizontal(|ui| {
        let r = crate::number_input::drag_sized(ui, [64.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut v).range(0..=cap).clamp_existing_to_range(false).speed(0.1));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
        ui.weak(format!("/ {}", cap));
    });
    if v == have {
        return;
    }
    match p {
        Some(p) => cx.set(&p, v.into()),
        None => {
            if let Some(Value::Array(a)) = cx.get(BAG) {
                let next = with_new(a, id, v);
                cx.set(BAG, Value::Array(next));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(root: &Value) -> GameCtx<'_> {
        GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None }
    }

    fn save() -> Value {
        json!({"mg_upstart": {}, "player": {"carry_item": {".ver": 0, "m_list": [
            {".ver": 1, "m_count": 3, "m_item_id": {"puid": 4973}},
            {".ver": 1, "m_count": 0, "m_item_id": {"puid": 3669}},
            {".ver": 1, "m_count": 1, "m_item_id": {"puid": 5006}},
        ]}}})
    }

    #[test]
    fn items_are_sorted_with_known_limits() {
        assert!(ITEMS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(ITEMS.iter().all(|i| (1..=500).contains(&i.2) && !i.1.is_empty()));
        assert_eq!(ITEMS.iter().filter(|i| is_material(i.0)).count(), 36);
        assert!(ITEMS.iter().filter(|i| is_material(i.0)).all(|i| i.2 == 500));
    }

    #[test]
    fn finds_items_and_adds_new_ones() {
        let root = save();
        assert!(is(&root));
        assert!(!is(&json!({"player": {"carry_item": {"m_list": []}}})));
        let cx = ctx(&root);
        assert_eq!(places(&cx)[&3669], 1);
        let m = material_stacks(&cx);
        assert_eq!((m.len(), m[0].have, m[0].cap), (1, 3, 500));
        let next = with_new(root.pointer(BAG).unwrap().as_array().unwrap(), 3680, 10);
        assert_eq!(next.len(), 4);
        assert_eq!(next[3], json!({".ver": 1, "m_count": 10, "m_item_id": {"puid": 3680}}));
        assert_eq!(with_new(&[], 3680, 10), [next[3].clone()]);
    }

    /// Research aid: SAVE_EDITOR_YAKUZA7 = a save file, YAKUZA7_OUT = where to write an edited copy.
    #[test]
    #[ignore]
    fn real_file() {
        use crate::formats::{decode, encode, Content};
        let raw = std::fs::read(std::env::var("SAVE_EDITOR_YAKUZA7").unwrap()).unwrap();
        let d = decode(&raw);
        let Content::Json { value, layout } = &d.content else { panic!("not JSON") };
        assert!(is(value));
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
        let mut cx = ctx(value);
        crate::game_ui::crafting::apply(crate::game_ui::Game::YakuzaDe, &mut cx);
        let edits = std::mem::take(&mut cx.edits);
        let mut v = value.clone();
        for (p, n) in edits {
            *v.pointer_mut(&p).unwrap() = n;
        }
        let at = places(&ctx(value));
        for (id, _, cap) in ITEMS.iter().filter(|i| !at.contains_key(&i.0)) {
            let next = with_new(v.pointer(BAG).unwrap().as_array().unwrap(), *id, *cap);
            *v.pointer_mut(BAG).unwrap() = Value::Array(next);
        }
        let out = encode(&d.layers, &Content::Json { value: v.clone(), layout: layout.clone() }).unwrap();
        let Content::Json { value: back, .. } = decode(&out).content else { panic!("not JSON any more") };
        assert_eq!(back, v);
        std::fs::write(std::env::var("YAKUZA7_OUT").unwrap(), out).unwrap();
    }
}
