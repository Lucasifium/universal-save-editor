//! FANTASIAN Neo Dimension: adding items to the bag, and the enemy notes.

use super::{quick_button, GameCtx};
use crate::fmt::fantasian_items::{ADDABLE, ITEMS};
use crate::i18n::tr;
use crate::widgets::choice_editor_named;
use eframe::egui::Ui;
use serde_json::{json, Value};

const TABLE: &str = "/Inventory/itemTable";
const ENEMIES: &str = "/BattleData/libraryInfoTable/valueList";

/// The item table with one of `id` added at the end, as the game writes a new item.
/// `None` when it is there already or the table isn't in the shape the game writes.
fn added(table: &Value, id: &str) -> Option<Value> {
    let mut t = table.clone();
    let n = t.get("keyList")?.as_array()?.len();
    if t.get("valueList")?.as_array()?.len() != n || t["keyList"].as_array()?.iter().any(|k| k == id) {
        return None;
    }
    t["keyList"].as_array_mut()?.push(json!(id));
    // newType 2 marks an item that was picked up and not looked at yet.
    t["valueList"].as_array_mut()?.push(json!({"itemId": id, "count": 1, "newType": 2}));
    Some(t)
}

/// Above the item list: a pick that adds an item the bag never held, and the enemy notes button.
pub fn add_item(ui: &mut Ui, cx: &mut GameCtx) {
    let unread: Vec<String> = match cx.get(ENEMIES) {
        Some(Value::Array(a)) => a.iter().enumerate().filter(|(_, e)| e.get("analyzed") == Some(&Value::Bool(false))).map(|(i, _)| format!("{ENEMIES}/{i}/analyzed")).collect(),
        _ => vec![],
    };
    if !unread.is_empty() && quick_button(ui, tr("Analyze every enemy met"), tr("Marks the enemies you have fought as analyzed, so their weaknesses show.")) {
        for p in &unread {
            cx.set(p, Value::Bool(true));
        }
    }
    let Some(table) = cx.get(TABLE) else { return };
    let missing: Vec<&(&str, &str)> = ITEMS[..ADDABLE].iter().filter(|(id, _)| table["keyList"].as_array().is_some_and(|k| !k.iter().any(|x| x == id))).collect();
    let names: Vec<String> = missing.iter().map(|m| m.1.to_string()).collect();
    if !names.is_empty() && cx.can_edit(&format!("{TABLE}/keyList")) {
        if let Some(Value::String(pick)) = choice_editor_named(ui, "fantasian_add_item", tr("Add an item\u{2026}"), &names, 240.0, "") {
            if let Some(t) = missing.iter().find(|m| m.1 == pick).and_then(|m| added(table, m.0)) {
                cx.set(TABLE, t);
            }
        }
    }
    ui.weak(tr("Items go by the names the game uses inside. Special gear, materials and growth map items show once you have found them."));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_item_joins_both_lists() {
        let t = json!({"keyList": ["WpSword_Rk01"], "valueList": [{"itemId": "WpSword_Rk01", "count": 1, "newType": 3}]});
        let new = added(&t, "Item_Recover_PotionS").unwrap();
        assert_eq!(new["keyList"], json!(["WpSword_Rk01", "Item_Recover_PotionS"]));
        assert_eq!(new["valueList"][1].to_string(), r#"{"itemId":"Item_Recover_PotionS","count":1,"newType":2}"#);
        assert_eq!(new["valueList"][0], t["valueList"][0]);
        assert!(added(&t, "WpSword_Rk01").is_none());
        assert!(added(&json!({"keyList": ["a"], "valueList": []}), "b").is_none());
        for (id, _) in &ITEMS[..ADDABLE] {
            assert!(!id.starts_with("Item_Key") && !id.starts_with("Item_Quest") && !id.starts_with("Acce_God") && !id.contains("_OW_"), "{id}");
        }
    }

    #[test]
    #[ignore]
    fn real_file() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_FANTASIAN").unwrap()).unwrap();
        let mut dec = crate::formats::decode(&d);
        assert_eq!(crate::formats::encode(&dec.layers, &dec.content).unwrap(), d);
        let crate::formats::Content::Json { value, .. } = &mut dec.content else { panic!() };
        let mut v = (**value).clone();
        *v.pointer_mut("/GameSystemInfo/_money").unwrap() = json!(1234567);
        let t = ITEMS[..ADDABLE].iter().fold(v.pointer(TABLE).unwrap().clone(), |t, (id, _)| added(&t, id).unwrap_or(t));
        *v.pointer_mut(TABLE).unwrap() = t;
        *value = v.into();
        let out = crate::formats::encode(&dec.layers, &dec.content).unwrap();
        std::fs::write(std::env::var("SAVE_EDITOR_FANTASIAN_OUT").unwrap(), out).unwrap();
    }
}
