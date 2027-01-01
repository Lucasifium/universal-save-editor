//! Death's Door: weapons, spells, shiny things and doors the save doesn't have yet.
//!
//! The save keeps a list of names that are set (`boolKeys`) and a list of named numbers
//! (`intKeys`). Something owned is a number of 1 under its name, one more in the count of its
//! kind, and `drop_<name>` set, so that it no longer lies in the world. Spells and doors are
//! names that are set. Names from dpinela/DeathsDoor.ItemChanger (Unlicense).

use super::nrbf::{self, New};
use crate::i18n::tx;
use crate::tree::{child, Additions, Rules, TreeDoc};
use serde_json::{json, Map, Value};
use std::sync::Arc;

const KIND: &str = ".NET BinaryFormatter (GameSave+GameSaveData)";
/// Where the tree lists what can be added.
const VIEW: &str = "Add items";

/// A group: its name, the count its things add to (empty: they are only set), and the things.
type Group = (&'static str, &'static str, &'static [(&'static str, &'static str)]);

const GROUPS: &[Group] = &[
    (tx("Weapons"), "weapon_count", &[
        ("Discarded Umbrella", "umbrella"),
        ("Reaper's Greatsword", "sword_heavy"),
        ("Rogue Daggers", "daggers"),
        ("Thunder Hammer", "hammer"),
    ]),
    (tx("Spells"), "", &[
        ("Arrow Level 2", "upgraded_arrows"),
        ("Bomb", "unlocked_bombs"),
        ("Bomb Level 2", "upgraded_bombs"),
        ("Fire", "unlocked_fire"),
        ("Fire Level 2", "upgraded_fire"),
        ("Hookshot", "unlocked_hookshot"),
        ("Hookshot Level 2", "upgraded_hookshot"),
    ]),
    (tx("Shiny things"), "trinket_collect_count", &[
        ("Ancient Crown", "trinket_crown"),
        ("Ancient Door Scale Model", "trinket_door_old"),
        ("Captain's Log", "trinket_journal"),
        ("Corrupted Antler", "trinket_antler"),
        ("Death's Contract", "trinket_contract"),
        ("Engagement Ring", "trinket_ring"),
        ("Giant Arrowhead", "trinket_arrow"),
        ("Grunt's Old Mask", "trinket_mask"),
        ("Incense", "trinket_incense"),
        ("Ink-Covered Teddy Bear", "trinket_teddy"),
        ("Magical Forest Horn", "trinket_basoon"),
        ("Makeshift Soul Key", "trinket_soulkey"),
        ("Malformed Seed", "trinket_seed"),
        ("Modern Door Scale Model", "trinket_door_new"),
        ("Mysterious Locket", "trinket_locket"),
        ("Old Compass", "trinket_compass"),
        ("Old Photograph", "trinket_photo"),
        ("Rusty Belltower Key", "trinket_rusty_key"),
        ("Rusty Garden Trowel", "trinket_trowel"),
        ("Shiny Medallion", "trinket_medal"),
        ("Sludge-Filled Urn", "trinket_elixir"),
        ("Surveillance Device", "trinket_surv"),
        ("Token of Death", "trinket_coin"),
        ("Undying Blossom", "trinket_flower"),
    ]),
    (tx("Doors"), "", &[
        ("Betty's Lair", "sdoor_betty"),
        ("Camp of the Free Crows", "sdoor_covenant"),
        ("Castle Lockstone", "sdoor_fortress"),
        ("Ceramic Manor", "sdoor_mansion"),
        ("Estate of the Urn Witch", "sdoor_gardens"),
        ("Flooded Fortress", "sdoor_swamp"),
        ("Grove of Spirits", "sdoor_tutorial"),
        ("Inner Furnace", "sdoor_basementromp"),
        ("Lost Cemetery", "sdoor_graveyard"),
        ("Mushroom Dungeon", "sdoor_forest_dung"),
        ("Old Watchtowers", "sdoor_mountaintops"),
        ("Overgrown Ruins", "sdoor_forest"),
        ("Stranded Sailor", "sdoor_sailor"),
        ("The Urn Witch's Laboratory", "sdoor_grandmaboss"),
        ("Throne of the Frog King", "sdoor_frogboss"),
    ]),
];

/// The things on offer, in the tree's order: the count each adds to, and its name in the save.
#[derive(Debug)]
struct Adds(Vec<(&'static str, &'static str)>);

fn number<'a>(view: &'a Value, id: &str) -> Option<(usize, &'a Value)> {
    let i = view.pointer("/intKeys")?.as_array()?.iter().position(|e| e["id"] == id)?;
    Some((i, view.pointer("/intKeys")?.get(i)?.get("value")?))
}

fn is_set(view: &Value, name: &str) -> bool {
    view.pointer("/boolKeys").and_then(Value::as_array).is_some_and(|a| a.iter().any(|v| v == name))
}

const STATS: [&str; 4] = ["stat_melee", "stat_dexterity", "stat_haste", "stat_magic"];
/// The save keeps the sum of the four stats under these names as well.
const TOTALS: [&str; 2] = ["total_player_level", "stat_spend"];

/// The totals that were the sum of the stats when the file was opened move with them.
#[derive(Debug)]
struct Totals {
    stats: Vec<String>,
    totals: Vec<String>,
}

impl Rules for Totals {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        if !self.stats.iter().any(|s| s == ptr) {
            return vec![];
        }
        let sum: i64 = self.stats.iter().filter_map(|p| view.pointer(p).and_then(Value::as_i64)).sum();
        self.totals.iter().filter(|p| view.pointer(p).and_then(Value::as_i64) != Some(sum)).map(|p| (p.clone(), Value::from(sum))).collect()
    }

    fn check(&self, _ptr: &str, _v: &Value, _view: &Value) -> Result<(), String> {
        Ok(())
    }
}

fn totals(view: &Value) -> Option<Totals> {
    let at = |name: &str| number(view, name).map(|(i, v)| (format!("/intKeys/{i}/value"), v.as_i64()));
    let stats: Vec<_> = STATS.iter().filter_map(|n| at(n)).collect();
    let sum: i64 = stats.iter().filter_map(|s| s.1).sum();
    let totals: Vec<String> = TOTALS.iter().filter_map(|n| at(n)).filter(|t| t.1 == Some(sum)).map(|t| t.0).collect();
    (!totals.is_empty()).then(|| Totals { stats: stats.into_iter().map(|s| s.0).collect(), totals })
}

/// The document, with what can be added to it.
pub fn offer(mut t: TreeDoc) -> TreeDoc {
    let lists = ["/boolKeys", "/intKeys"].iter().all(|p| t.view.pointer(p).and_then(Value::as_array).is_some_and(|a| !a.is_empty()));
    if t.kind_name != KIND || !lists {
        return t;
    }
    if let Some(rule) = totals(&t.view) {
        t.rule(Arc::new(rule));
    }
    let (mut groups, mut pointers, mut adds) = (Map::new(), vec![], vec![]);
    for &(group, count, things) in GROUPS {
        let mut m = Map::new();
        for &(name, id) in things {
            let owned = if count.is_empty() { is_set(&t.view, id) } else { number(&t.view, id).is_some() };
            if !owned {
                m.insert(name.to_string(), Value::Bool(false));
                pointers.push(child(&child(&child("", VIEW), group), name));
                adds.push((count, id));
            }
        }
        if !m.is_empty() {
            groups.insert(group.to_string(), Value::Object(m));
        }
    }
    if !adds.is_empty() {
        t.offer(Map::from_iter([(VIEW.to_string(), Value::Object(groups))]), pointers, Arc::new(Adds(adds)));
    }
    t
}

impl Adds {
    /// The names to set and the numbers to add for `changes`, and how much each count goes up.
    fn plan(&self, changes: &[(usize, Value)], view: &Value) -> (Vec<String>, Vec<(String, i32)>, Vec<(&'static str, i64)>) {
        let (mut set, mut numbers, mut counts) = (vec![], vec![], vec![]);
        for &(count, id) in changes.iter().filter(|c| c.1 == true).map(|c| &self.0[c.0]) {
            if count.is_empty() {
                set.push(id.to_string());
                continue;
            }
            numbers.push((id.to_string(), 1));
            let drop = format!("drop_{id}");
            if !is_set(view, &drop) {
                set.push(drop);
            }
            match counts.iter_mut().find(|c: &&mut (&str, i64)| c.0 == count) {
                Some(c) => c.1 += 1,
                None => counts.push((count, 1)),
            }
        }
        // A count the save doesn't have yet is added as well.
        counts.retain(|&(count, n)| {
            let there = number(view, count).is_some();
            if !there {
                numbers.push((count.to_string(), n as i32));
            }
            there
        });
        // The weapons and shiny things are counted a second time under these names.
        let again: Vec<(&'static str, i64)> = counts
            .iter()
            .filter_map(|&(count, n)| {
                let stat = match count {
                    "weapon_count" => "stat_weapons",
                    "trinket_collect_count" => "stat_trinkets",
                    _ => return None,
                };
                number(view, stat).map(|_| (stat, n))
            })
            .collect();
        counts.extend(again);
        (set, numbers, counts)
    }
}

impl Additions for Adds {
    fn check(&self, _n: usize, v: &Value) -> Result<(), String> {
        v.as_bool().map(|_| ()).ok_or_else(|| problem!(OnOff).into())
    }

    fn write(&self, file: Vec<u8>, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut t = nrbf::parse(&file)?;
        let (set, numbers, counts) = self.plan(changes, &t.view);
        for (count, n) in counts {
            let (i, now) = number(&t.view, count).ok_or(problem!(Lost, "missing count"))?;
            let sum = now.as_i64().unwrap_or(0) + n;
            t.set(&format!("/intKeys/{i}/value"), Value::from(sum))?;
        }
        let texts = set.into_iter().map(New::Text).collect();
        let pairs = numbers.into_iter().map(|(id, n)| New::Pair(id, n)).collect();
        nrbf::append(&t.to_bytes()?, &[("boolKeys", texts), ("intKeys", pairs)])
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> bool {
        let (mut want, mut got) = (view.clone(), other.clone());
        for v in [&mut want, &mut got] {
            v.as_object_mut().map(|m| m.remove(VIEW));
        }
        let (set, numbers, counts) = self.plan(changes, view);
        for (count, n) in counts {
            let Some((i, now)) = number(view, count) else { return false };
            want["intKeys"][i]["value"] = Value::from(now.as_i64().unwrap_or(0) + n);
        }
        let Some(b) = want["boolKeys"].as_array_mut() else { return false };
        b.extend(set.into_iter().map(Value::from));
        let Some(n) = want["intKeys"].as_array_mut() else { return false };
        n.extend(numbers.into_iter().map(|(id, n)| json!({ "id": id, "value": n })));
        want == got
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{verified, Content};

    fn text(s: &str) -> Vec<u8> {
        [&[s.len() as u8][..], s.as_bytes()].concat()
    }

    fn string(id: i32, s: &str) -> Vec<u8> {
        [&[6][..], &id.to_le_bytes(), &text(s)].concat()
    }

    /// A save with one name set (and `empty` free places after it) and two numbers (and up to
    /// two free places).
    fn save(empty: u8) -> Vec<u8> {
        let mut d = vec![0];
        [1i32, -1, 1, 0].iter().for_each(|n| d.extend(n.to_le_bytes()));
        d.push(12);
        d.extend(2i32.to_le_bytes());
        d.extend(text("Assembly-CSharp"));
        d.push(5);
        d.extend(1i32.to_le_bytes());
        d.extend(text("GameSave+GameSaveData"));
        d.extend(2i32.to_le_bytes());
        d.extend(["boolKeys", "intKeys"].iter().flat_map(|m| text(m)));
        d.extend([2, 2]); // both hold any object
        d.extend(2i32.to_le_bytes());
        [3i32, 4].iter().for_each(|n| d.extend([&[9][..], &n.to_le_bytes()].concat()));
        // Two lists: their items, how many there are, and a version.
        for (id, items, size) in [(3i32, 5i32, 1i32), (4, 6, 2)] {
            d.push(4);
            d.extend(id.to_le_bytes());
            d.extend(text("System.Collections.Generic.List`1[[X]]"));
            d.extend(3i32.to_le_bytes());
            d.extend(["_items", "_size", "_version"].iter().flat_map(|m| text(m)));
            d.extend([2, 0, 0, 8, 8]);
            d.push(9);
            d.extend(items.to_le_bytes());
            d.extend(size.to_le_bytes());
            d.extend(7i32.to_le_bytes());
        }
        d.push(17);
        d.extend(5i32.to_le_bytes());
        d.extend((1 + empty as i32).to_le_bytes());
        d.extend(string(7, "cts_bus"));
        match empty {
            0 => {}
            1 => d.push(10),
            n => d.extend([13, n]),
        }
        d.push(7);
        d.extend(6i32.to_le_bytes());
        d.push(0);
        d.extend(1i32.to_le_bytes());
        d.extend((2 + empty.min(2) as i32).to_le_bytes());
        d.push(4);
        d.extend(text("GameSave+IntKey"));
        d.extend(2i32.to_le_bytes());
        d.push(5);
        d.extend((-9i32).to_le_bytes());
        d.extend(text("GameSave+IntKey"));
        d.extend(2i32.to_le_bytes());
        d.extend(["id", "value"].iter().flat_map(|m| text(m)));
        d.extend([1, 0, 8]);
        d.extend(2i32.to_le_bytes());
        d.extend(string(8, "sword"));
        d.extend(1i32.to_le_bytes());
        d.push(1);
        d.extend((-10i32).to_le_bytes());
        d.extend((-9i32).to_le_bytes());
        d.extend(string(9, "trinket_collect_count"));
        d.extend(3i32.to_le_bytes());
        for i in 0..empty.min(2) as i32 {
            d.push(1);
            d.extend((-11 - i).to_le_bytes());
            d.extend((-9i32).to_le_bytes());
            d.push(10);
            d.extend(0i32.to_le_bytes());
        }
        d.push(11);
        d
    }

    #[test]
    fn owned_things_join_the_save() {
        for empty in [0, 1, 2, 3, 4, 200] {
            let d = save(empty);
            let mut t = offer(nrbf::parse(&d).unwrap());
            assert_eq!(t.to_bytes().unwrap(), d);
            let ring = "/Add items/Shiny things/Engagement Ring";
            assert!(t.set(ring, json!(1)).is_err());
            for p in [ring, "/Add items/Weapons/Thunder Hammer", "/Add items/Spells/Fire"] {
                t.set(p, json!(true)).unwrap();
            }
            t.set("/intKeys/0/value", json!(5)).unwrap();
            let back = offer(nrbf::parse(&t.to_bytes().unwrap()).unwrap());
            let mut names: Vec<&str> = back.view["boolKeys"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
            names.sort();
            assert_eq!(names, ["cts_bus", "drop_hammer", "drop_trinket_ring", "unlocked_fire"]);
            let count = |id| number(&back.view, id).and_then(|n| n.1.as_i64());
            assert_eq!(["sword", "trinket_collect_count", "trinket_ring", "hammer", "weapon_count"].map(count), [Some(5), Some(4), Some(1), Some(1), Some(1)]);
            assert!(back.view.pointer(ring).is_none(), "it is owned now");
            let tree = |t: &TreeDoc| Content::Tree(Box::new(t.clone()));
            assert!(verified(&tree(&back), &tree(&t)));
            assert!(!verified(&tree(&offer(nrbf::parse(&d).unwrap())), &tree(&t)));
        }
    }

    #[test]
    fn the_second_count_goes_up_too() {
        let view = json!({"boolKeys": [], "intKeys": [
            {"id": "weapon_count", "value": 2}, {"id": "stat_weapons", "value": 2},
        ]});
        let adds = Adds(vec![("weapon_count", "hammer")]);
        let counts = adds.plan(&[(0, json!(true))], &view).2;
        assert_eq!(counts, [("weapon_count", 1), ("stat_weapons", 1)]);
    }

    #[test]
    fn the_stat_totals_follow_the_stats() {
        let mut view = json!({"intKeys": [
            {"id": "stat_melee", "value": 1}, {"id": "stat_dexterity", "value": 1},
            {"id": "stat_haste", "value": 0}, {"id": "stat_magic", "value": 0},
            {"id": "total_player_level", "value": 2}, {"id": "stat_spend", "value": 9},
        ]});
        let rule = totals(&view).unwrap();
        view["intKeys"][3]["value"] = json!(3);
        // The total that was not the sum is left alone.
        assert_eq!(rule.derived("/intKeys/3/value", &view), [("/intKeys/4/value".to_string(), json!(5))]);
        assert!(rule.derived("/intKeys/5/value", &view).is_empty());
    }

    #[test]
    fn a_renamed_thing_changes_what_is_offered() {
        let tree = |t: &TreeDoc| Content::Tree(Box::new(t.clone()));
        let reopened = |t: &TreeDoc| offer(nrbf::parse(&t.to_bytes().unwrap()).unwrap());
        let mut t = offer(nrbf::parse(&save(1)).unwrap());
        t.set("/boolKeys/0", json!("unlocked_fire")).unwrap();
        let owned = reopened(&t);
        assert!(owned.view.pointer("/Add items/Spells/Fire").is_none());
        assert!(verified(&tree(&owned), &tree(&t)));
        let mut back = owned.clone();
        back.set("/boolKeys/0", json!("cts_bus")).unwrap();
        assert!(verified(&tree(&reopened(&back)), &tree(&back)));
        back.set("/intKeys/1/value", json!(4)).unwrap();
        assert!(!verified(&tree(&t), &tree(&back)), "a value that was lost still counts");
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(0), 30);
    }
}
