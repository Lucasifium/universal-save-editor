//! Stray `Data.sav`: the memories and badges of `PersistentData`. The save leaves out a badge
//! until it is found, and keeps the memories as a set of names.

use super::fstring_bytes;
use crate::tree::{child, Additions, TreeDoc};
use serde_json::{Map, Value};
use std::sync::Arc;

pub const CLASS: &str = "HKSaveGame";
pub const DATA: &str = "/PersistentData";
const MEMORIES: &str = "UnlockedMemories";
/// Where the tree lists what is found and what isn't.
pub const VIEW: &str = "Collection";

const BADGES: &[(&str, &str)] = &[
    ("BadgeOutsiderUnlocked", "Outsider badge"),
    ("BadgeTrashzoneUnlocked", "Trash zone badge"),
    ("BadgeMusicUnlocked", "Music badge"),
    ("BadgePlantUnlocked", "Plant badge"),
    ("BadgeShopSafeUnlocked", "Shop safe badge"),
    ("BadgePoliceStationUnlocked", "Police station badge"),
    ("ChromeBackpackUnlocked", "Chrome backpack"),
];

/// The memories that can be found on the way. The five of the story (`MAIN1` to `MAIN5`) are left out.
const FOUND: &[(&str, &str)] = &[
    ("RIP", "RIP"),
    ("tree", "Tree"),
    ("Food", "Food"),
    ("Immigrant", "Immigrant"),
    ("Art", "Art"),
    ("Videogame", "Video game"),
    ("Ancestor", "Ancestor"),
    ("Neon", "Neon"),
    ("NecoCorp", "Neco Corp"),
    ("Wall", "Wall"),
    ("Cottage", "Cottage"),
    ("Knight", "Knight"),
    ("water", "Water"),
    ("Slimy", "Slimy"),
    ("Language", "Language"),
    ("Science", "Science"),
    ("Feel", "Feel"),
    ("Barbershop", "Barbershop"),
    ("Burger", "Burger"),
    ("Sentinels", "Sentinels"),
    ("Party", "Party"),
    ("Rebooted", "Rebooted"),
];

#[derive(Debug)]
struct Find {
    /// Is it a memory, or a badge?
    memory: bool,
    id: &'static str,
}

/// What isn't found yet, by its place among the additions.
#[derive(Debug)]
struct Finds(Vec<Find>);

pub(super) fn finish(doc: &mut TreeDoc) {
    let Some(data) = doc.view.pointer(DATA).and_then(Value::as_object) else { return };
    let (mut groups, mut pointers, mut finds) = (Map::new(), vec![], vec![]);
    for (group, memory, list) in [("Badges", false, BADGES), ("Memories", true, FOUND)] {
        let have = data.get(MEMORIES).and_then(Value::as_array);
        // Without its first memory the save has no set to add to.
        if memory && have.is_none_or(|h| h.is_empty()) {
            continue;
        }
        let mut m = Map::new();
        for &(id, name) in list {
            let found = if memory { have.is_some_and(|h| h.iter().any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(id)))) } else { data.contains_key(id) };
            // A badge the save has as off is changed where it is.
            m.insert(name.into(), (found && (memory || data[id] == true)).into());
            if !found {
                pointers.push(child(&child(&child("", VIEW), group), name));
                finds.push(Find { memory, id });
            }
        }
        groups.insert(group.into(), Value::Object(m));
    }
    let top = Map::from_iter([(VIEW.to_string(), Value::Object(groups))]);
    doc.offer(top, pointers, Arc::new(Finds(finds)));
}

fn number(d: &[u8], at: usize) -> Option<usize> {
    usize::try_from(i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?)).ok()
}

/// Where the property `name` of type `ty` keeps its size, looking from `from` on.
fn size_at(d: &[u8], from: usize, name: &str, ty: &str) -> Option<usize> {
    let tag = [fstring_bytes(name), fstring_bytes(ty)].concat();
    Some(from + crate::fmt::find_bytes(d.get(from..)?, &tag)? + tag.len())
}

impl Finds {
    fn chosen(&self, changes: &[(usize, Value)]) -> Vec<&Find> {
        changes.iter().filter(|c| c.1 == true).filter_map(|c| self.0.get(c.0)).collect()
    }

    fn put(&self, d: &mut Vec<u8>, changes: &[(usize, Value)]) -> Option<()> {
        // The size, the empty index, the element type, a flag, then the number of bytes.
        let outer = size_at(d, 0, "PersistentData", "ArrayProperty")?;
        let count = outer + 8 + fstring_bytes("ByteProperty").len() + 1;
        let mut names = vec![];
        let mut badges = vec![];
        for f in self.chosen(changes) {
            if f.memory {
                names.push(fstring_bytes(f.id));
            } else {
                badges.extend(fstring_bytes(f.id));
                badges.extend(fstring_bytes("BoolProperty"));
                // No size or index, on, no identifier.
                badges.extend([0, 0, 0, 0, 0, 0, 0, 0, 1, 0]);
            }
        }
        let new = names.concat();
        if !new.is_empty() {
            let size = size_at(d, count, MEMORIES, "SetProperty")?;
            let start = size + 8 + fstring_bytes("NameProperty").len() + 1;
            let end = start + number(d, size)?;
            let total = number(d, start + 4)? + names.len();
            let bytes = number(d, size)? + new.len();
            d.get(start..end)?;
            d[start + 4..start + 8].copy_from_slice(&(total as i32).to_le_bytes());
            d[size..size + 4].copy_from_slice(&(bytes as i32).to_le_bytes());
            d.splice(end..end, new.iter().copied());
        }
        let more = new.len() + badges.len();
        for at in [outer, count] {
            let n = number(d, at)? + more;
            d[at..at + 4].copy_from_slice(&(n as i32).to_le_bytes());
        }
        d.splice(count + 4..count + 4, badges);
        Some(())
    }
}

impl Additions for Finds {
    fn check(&self, _: usize, v: &Value) -> Result<(), String> {
        v.as_bool().map(|_| ()).ok_or_else(|| problem!(OnOff).into())
    }

    fn write(&self, mut file: Vec<u8>, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        self.put(&mut file, changes).ok_or(problem!(Layout, "this save isn't laid out as expected"))?;
        Ok(file)
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> bool {
        let (mut want, mut got) = (view.clone(), other.clone());
        for v in [&mut want, &mut got] {
            v.as_object_mut().map(|m| m.remove(VIEW));
        }
        for f in self.chosen(changes) {
            let Some(data) = want.pointer_mut(DATA).and_then(Value::as_object_mut) else { return false };
            if !f.memory {
                data.insert(f.id.into(), true.into());
            } else if let Some(list) = data.get_mut(MEMORIES).and_then(Value::as_array_mut) {
                list.push(f.id.into());
            } else {
                return false;
            }
        }
        want == got
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::gvas::parse;
    use serde_json::json;

    fn prop(name: &str, ty: &str, tag: &[u8], value: &[u8]) -> Vec<u8> {
        [&fstring_bytes(name)[..], &fstring_bytes(ty), &(value.len() as i32).to_le_bytes(), &[0; 4], tag, &[0], value].concat()
    }

    /// A made-up save with these memories and one badge.
    fn save(memories: &[&str]) -> Vec<u8> {
        let fs = fstring_bytes;
        let mut inner = [&fs("BadgeMusicUnlocked")[..], &fs("BoolProperty"), &[0, 0, 0, 0, 0, 0, 0, 0, 1, 0]].concat();
        if !memories.is_empty() {
            let set = [&[0; 4][..], &(memories.len() as i32).to_le_bytes(), &memories.iter().flat_map(|m| fs(m)).collect::<Vec<u8>>()].concat();
            inner.extend(prop(MEMORIES, "SetProperty", &fs("NameProperty"), &set));
        }
        inner.extend([&fs("None")[..], &[0; 4]].concat());
        let mut d = b"GVAS".to_vec();
        d.extend([2i32, 522].map(i32::to_le_bytes).concat());
        d.extend([4, 0, 27, 0, 2, 0, 0, 0, 0, 0]);
        d.extend(fs("++UE4+Release-4.27"));
        d.extend([3i32, 0].map(i32::to_le_bytes).concat());
        d.extend(fs("/Script/Hk_project.HKSaveGame"));
        for (name, body) in [("PlayerData", vec![7; 300]), ("PersistentData", inner)] {
            d.extend(prop(name, "ArrayProperty", &fs("ByteProperty"), &[&(body.len() as i32).to_le_bytes()[..], &body].concat()));
        }
        d.extend(prop("Slot", "IntProperty", &[], &1i32.to_le_bytes()));
        d.extend(fs("None"));
        d
    }

    #[test]
    fn badges_and_memories_are_added() {
        let d = save(&["MAIN1", "Tree"]);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["PlayerData"], "<300 bytes>");
        assert_eq!((&t.view[VIEW]["Badges"]["Music badge"], &t.view[VIEW]["Memories"]["Tree"]), (&json!(true), &json!(true)));
        assert!(!t.editable.contains_key("/Collection/Memories/Tree"));
        t.set("/Collection/Memories/Burger", json!(true)).unwrap();
        t.set("/Collection/Badges/Plant badge", json!(true)).unwrap();
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["PersistentData"][MEMORIES], json!(["MAIN1", "Tree", "Burger"]));
        assert_eq!((&back.view["PersistentData"]["BadgePlantUnlocked"], &back.view["Slot"]), (&json!(true), &json!(1)));
        assert_eq!(back.view[VIEW], t.view[VIEW]);
    }

    #[test]
    fn without_a_memory_only_badges_are_offered() {
        let t = parse(&save(&[])).unwrap();
        assert!(t.view[VIEW].get("Memories").is_none() && t.view[VIEW]["Badges"]["Plant badge"] == false);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Data.sav", &save(&["RIP"]), 200);
    }
}
