//! Onimusha 2: Samurai's Destiny (2025, Steam). The remaster keeps the saves of the PlayStation 2
//! game in RE Engine fields, most of them known only by a hash. Its item list is in the order of the
//! original's, so the names and limits of `tables/onimusha_2.txt` fit it.
//!
//! `add_slots` gives every used save slot a readable copy of its values ("Slots") that edits the
//! same bytes. Red souls stop at 99,999 (`#1f999fb9`; `#b214970b` beside it counts all souls ever
//! taken in), money at 999,999 as on the PlayStation 2.

use super::fields::is_open;
use serde_json::{Map, Value};
use std::collections::HashMap;

const TABLE: &str = include_str!("tables/onimusha_2.txt");
const GAME: &str = "#3cefe78b";
const SLOTS: &str = "#d9329c34";
const ITEMS: &str = "#2c80f124";
const COUNT: &str = "#dcb672fd";
const PLAYERS: &str = "#adca8738";
const SOULS: &str = "#1f999fb9";
/// The item list on the PlayStation 2: where it starts, and the bytes of an item.
const LIST: usize = 0x1000;
const ENTRY: usize = 8;
const ITEM_COUNT: usize = 410;

/// Pointers held to a range: the values at them, the lowest and the highest.
pub type Held = Vec<(Vec<String>, i64, i64)>;

/// (name, place in the item list, most) of every item the PlayStation 2 table names. Without a most, the count is only
/// shown.
fn items() -> impl Iterator<Item = (&'static str, usize, Option<i64>)> {
    TABLE.lines().filter_map(|l| {
        let (path, rest) = l.split_once('|')?;
        let mut cols = rest.split('|');
        let at = usize::from_str_radix(cols.next()?, 16).ok()?.checked_sub(LIST)?;
        let most = cols.nth(1)?.split_once("..").and_then(|m| super::layouts::most(m.1));
        let (_, name) = path.split_once('>')?;
        (at % ENTRY == 0).then_some((name, at / ENTRY, most))
    })
}

/// Adds "Slots" to the save's view and says what its values are held to. Nothing for other games.
pub fn add_slots(view: &mut Value, editable: &mut HashMap<String, usize>) -> Held {
    let mut held: Held = vec![];
    let mut slots = Map::new();
    let saves = view.pointer(&format!("/{GAME}/{SLOTS}")).and_then(Value::as_array);
    for (i, save) in saves.into_iter().flatten().enumerate() {
        let list = save.get(ITEMS).and_then(Value::as_array);
        let used = list.is_some_and(|l| l.len() == ITEM_COUNT && l.iter().any(|e| e[COUNT].as_u64().is_some_and(|n| n > 0)));
        if !used {
            continue;
        }
        let from = format!("/{GAME}/{SLOTS}/{i}");
        let to = format!("/Slots/Slot {}", i + 1);
        let mut copy = |name: &str, source: String, most: Option<i64>| -> Option<Value> {
            let leaf = *editable.get(&format!("{from}{source}"))?;
            if let Some(most) = most {
                let p = format!("{to}{name}");
                editable.insert(p.clone(), leaf);
                if !is_open(most) {
                    held.push((vec![p], 0, most));
                }
            }
            save.pointer(&source).cloned()
        };
        let mut slot = Map::new();
        // The most published codes give.
        slot.extend(copy("/Money", "/money".into(), Some(99_999)).map(|v| ("Money".into(), v)));
        slot.extend(copy("/Souls", format!("/{PLAYERS}/0/{SOULS}"), Some(99_328)).map(|v| ("Souls".into(), v)));
        let named: Map<String, Value> = items()
            .filter_map(|(name, n, most)| Some((name.to_string(), copy(&format!("/Items/{name}"), format!("/{ITEMS}/{n}/{COUNT}"), most)?)))
            .collect();
        slot.insert("Items".into(), named.into());
        slots.insert(format!("Slot {}", i + 1), slot.into());
    }
    if let (false, Some(root)) = (slots.is_empty(), view.as_object_mut()) {
        root.insert("Slots".into(), slots.into());
    }
    held
}

#[cfg(test)]
mod tests {
    use super::super::fields::OPEN;
    use super::*;
    use serde_json::json;

    #[test]
    fn items_keep_their_places() {
        let place = |n: &str| items().find(|i| i.0 == n).map(|i| (i.1, i.2));
        assert_eq!(place("Herbs"), Some((1, Some(99))));
        assert_eq!(place("Normal Bullet"), Some((312, Some(99))));
        assert_eq!(place("Gold Chicken"), Some((389, Some(OPEN))));
        assert!(items().all(|i| i.1 < ITEM_COUNT));
        assert!(!items().any(|i| i.0 == "Gold"));
    }

    #[test]
    fn used_slots_get_a_readable_copy() {
        let slot = |herbs: u32| {
            let mut list = vec![json!({COUNT: 0}); ITEM_COUNT];
            list[1] = json!({COUNT: herbs});
            json!({"money": 700, ITEMS: list, PLAYERS: [{SOULS: 1200}]})
        };
        let mut view = json!({GAME: {SLOTS: [slot(0), slot(4)]}});
        let from = format!("/{GAME}/{SLOTS}/1");
        let mut editable: HashMap<String, usize> =
            [(format!("{from}/money"), 5), (format!("{from}/{PLAYERS}/0/{SOULS}"), 6), (format!("{from}/{ITEMS}/1/{COUNT}"), 7)].into();
        let held = add_slots(&mut view, &mut editable);
        assert_eq!(view["Slots"], json!({"Slot 2": {"Money": 700, "Souls": 1200, "Items": {"Herbs": 4}}}));
        assert_eq!(editable["/Slots/Slot 2/Money"], 5);
        assert_eq!(editable["/Slots/Slot 2/Items/Herbs"], 7);
        assert_eq!(held.len(), 3);
        let mut other = json!({"#1": {"money": 3}});
        assert!(add_slots(&mut other, &mut HashMap::new()).is_empty());
        assert!(other.get("Slots").is_none());
    }
}
