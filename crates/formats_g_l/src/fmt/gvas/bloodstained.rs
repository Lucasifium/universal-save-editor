//! Bloodstained: Ritual of the Night keeps the inventory and the shards as byte arrays in layouts
//! of their own (facts and item names from bloodsaved, jeromydean, MIT).
//!
//! `InventoryData`: the 129 names of what is worn and set to shortcuts, then 15 sets of entries
//! (how many, then for each a name, its count, its place in the set and four switches), one byte,
//! the skills in the same form and one more byte.
//!
//! `ShardPossession`: an empty property list, then a list for each kind of shard. A shard's grade
//! is how many of it the inventory holds, so the two are kept the same.

use super::{add, Kind, P};
use crate::i18n::tx;
use crate::tree::{child, int_in, Additions, Rules, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

pub const CLASS: &str = "PBSaveGameData";
pub const INVENTORY: &str = "/InventoryData";
pub const SHARDS: &str = "/ShardPossession";

const WORN: usize = 129;
/// The switches of an entry: eaten, owned once, sold in the shop, one that is always off.
const SWITCHES: usize = 16;
/// The most of one item, and the highest rank and grade of a shard, in normal play.
const MOST: i64 = 99;
const BEST: i64 = 9;

/// The sets in the order of the file, by the name each group is shown with.
const SETS: [&str; 15] = [
    "Weapons", "Bullets", "Body armor", "Headgear", "Accessories", tx("Scarves"), "Potions and food", "Materials",
    KEYS, BOOKS, "Shards", "Shards", "Shards", "Shards", "Shards",
];
const KEYS: &str = "Key items";
const BOOKS: &str = "Books";
const FIRST_SHARDS: usize = 10;

struct Item {
    id: &'static str,
    name: &'static str,
    set: usize,
    /// The switches of a new entry; `None` for what isn't offered.
    new: Option<[u8; SWITCHES]>,
}

fn items() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let line = |l: &'static str| {
            let mut c = l.split('\t');
            let (set, id, name, kind) = (c.next()?.parse().ok()?, c.next()?, c.next()?, c.next()?);
            let on = |places: &[usize]| {
                let mut b = [0; SWITCHES];
                places.iter().for_each(|&p| b[p] = 1);
                Some(b)
            };
            let new = match kind {
                "food" => on(&[8]),
                "owned" => on(&[4]),
                "shop" => on(&[4, 8]),
                "none" => on(&[]),
                _ => None,
            };
            Some(Item { id, name, set, new })
        };
        include_str!("bloodstained_items.tsv").lines().filter_map(line).collect()
    })
}

/// The engine compares names without regard to capitals, and saves mix both.
fn named(id: &str) -> Option<&'static Item> {
    static BY_ID: OnceLock<HashMap<String, usize>> = OnceLock::new();
    let by_id = BY_ID.get_or_init(|| items().iter().enumerate().map(|(i, e)| (e.id.to_lowercase(), i)).collect());
    by_id.get(&id.to_lowercase()).map(|&i| &items()[i])
}

fn shown(id: &str) -> String {
    named(id).map_or_else(|| id.to_string(), |i| i.name.to_string())
}

/// Where one set of the inventory is, from the start of the array's bytes.
struct Set {
    /// Its number of entries.
    count_at: usize,
    /// Each entry's id and where its count is.
    entries: Vec<(String, usize)>,
    end: usize,
}

/// Reads the inventory up to the last set; `p` ends behind it.
fn sets(p: &mut P) -> Result<(Vec<String>, Vec<Set>), String> {
    let worn = (0..WORN).map(|_| p.fstring()).collect::<Result<Vec<_>, _>>()?;
    let mut out = vec![];
    for _ in SETS {
        let count_at = p.pos;
        let entries = entries(p)?;
        out.push(Set { count_at, entries, end: p.pos });
    }
    Ok((worn, out))
}

fn entries(p: &mut P) -> Result<Vec<(String, usize)>, String> {
    let n = p.count()?;
    (0..n)
        .map(|_| {
            let id = p.fstring()?;
            let at = p.pos;
            p.take(4 + 4 + SWITCHES)?;
            Ok((id, at))
        })
        .collect()
}

/// The items by group and name. Key items and books are shown without being editable.
pub(super) fn inventory(p: &mut P, end: usize, ptr: &str) -> Result<Value, String> {
    let (_, sets) = sets(p)?;
    p.take(1)?;
    entries(p)?;
    p.take(1)?;
    if p.pos != end {
        return Err(problem!(Damaged, "more after the inventory").into());
    }
    let mut out = Map::new();
    for (group, set) in SETS.iter().zip(&sets) {
        if set.entries.is_empty() {
            continue;
        }
        let here = child(ptr, group);
        let m = out.entry(*group).or_insert_with(|| Value::Object(Map::new()));
        let Value::Object(m) = m else { continue };
        for (id, at) in &set.entries {
            let key = crate::tree::unique_key(m, &shown(id));
            p.pos = *at;
            let fixed = matches!(*group, KEYS | BOOKS);
            let ptr = if fixed { "\u{0}".to_string() } else { child(&here, &key) };
            let v = p.scalar(Kind::I32, &ptr, &[])?;
            m.insert(key, v);
        }
    }
    p.pos = end;
    Ok(Value::Object(out))
}

/// The shards by name, with their rank and grade.
pub(super) fn shards(p: &mut P, end: usize, ptr: &str) -> Result<Value, String> {
    let mut out = Map::new();
    // The empty list in front, four kinds that are set by hand, then the passive ones and the skills.
    for part in 0..6 {
        let (first, names) = (p.editable.len(), p.names.len());
        let mut list = p.props("", &[], Some(end))?;
        if p.i32()? != 0 {
            return Err(problem!(Layout, "unknown data behind the shards").into());
        }
        let read = p.editable.split_off(first);
        p.names.truncate(names);
        if part == 0 && !list.is_empty() {
            return Err(problem!(Layout, "unknown data before the shards").into());
        }
        let Some(Value::Object(have)) = list.remove("m_Possession") else { continue };
        for (id, shard) in have {
            let name = crate::tree::unique_key(&out, &shown(&id));
            let mut row = Map::new();
            for key in ["Rank", "Grade"] {
                let was = child(&child("/m_Possession", &id), key);
                let leaf = read.iter().find(|e| e.0 == was).ok_or("a shard without its rank or grade")?.1;
                p.editable.push((child(&child(ptr, &name), key), leaf));
                row.insert(key.into(), shard.get(key).cloned().unwrap_or_default());
            }
            out.insert(name, Value::Object(row));
        }
    }
    // Leaves are looked up by their number from the end when a read is undone.
    p.editable.sort_by_key(|e| e.1);
    if p.pos != end {
        return Err(problem!(Damaged, "more after the shards").into());
    }
    Ok(Value::Object(out))
}

/// A shard's grade is its count in the inventory.
#[derive(Debug)]
struct Grades;

const OWNED_SHARDS: &str = "/InventoryData/Shards";

impl Rules for Grades {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let other = match (ptr.strip_prefix(SHARDS).and_then(|p| p.strip_suffix("/Grade")), ptr.strip_prefix(OWNED_SHARDS)) {
            (Some(name), _) => format!("{OWNED_SHARDS}{name}"),
            (_, Some(name)) => format!("{SHARDS}{name}/Grade"),
            _ => return vec![],
        };
        match (view.pointer(&other), view.pointer(ptr)) {
            (Some(_), Some(v)) => vec![(other, v.clone())],
            _ => vec![],
        }
    }
    fn check(&self, _: &str, _: &Value, _: &Value) -> Result<(), String> {
        Ok(())
    }
}

/// Things the inventory has no entry for yet.
#[derive(Debug)]
struct New {
    items: Vec<&'static Item>,
}

impl std::fmt::Debug for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.id)
    }
}

impl New {
    fn chosen(&self, changes: &[(usize, Value)]) -> Vec<(&'static Item, i32)> {
        changes.iter().filter_map(|(n, v)| Some((*self.items.get(*n)?, v.as_i64()? as i32))).filter(|c| c.1 > 0).collect()
    }
}

/// The tag of the inventory: its name, its type, then its size.
const TAG: &[u8] = b"\x0e\0\0\0InventoryData\0\x0e\0\0\0ArrayProperty\0";

impl Additions for New {
    fn check(&self, _: usize, v: &Value) -> Result<(), String> {
        int_in(v, 0, MOST as i128, "This number").map(|_| ())
    }

    fn write(&self, mut file: Vec<u8>, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let chosen = self.chosen(changes);
        let size_at = crate::fmt::find_bytes(&file, TAG).ok_or("the inventory isn't where it was")? + TAG.len();
        let stopped = std::cell::Cell::new(None);
        let mut p = P::new(&file, size_at + 8, &stopped);
        p.fstring()?;
        p.guid()?;
        let length_at = p.pos;
        p.i32()?;
        let (_, sets) = sets(&mut p)?;
        let mut grown = 0;
        // From the last set to the first, so that the places of the earlier ones still hold.
        for (n, set) in sets.iter().enumerate().rev() {
            let (mut more, mut place) = (vec![], set.entries.len() as i32);
            for (item, count) in chosen.iter().filter(|c| c.0.set == n) {
                more.extend(super::fstring_bytes(item.id));
                more.extend(count.to_le_bytes());
                more.extend(place.to_le_bytes());
                more.extend(item.new.ok_or(problem!(CantAdd))?);
                place += 1;
            }
            grown += more.len() as i32;
            file[set.count_at..set.count_at + 4].copy_from_slice(&place.to_le_bytes());
            file.splice(set.end..set.end, more);
        }
        for at in [size_at, length_at] {
            let was = i32::from_le_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]);
            file[at..at + 4].copy_from_slice(&(was + grown).to_le_bytes());
        }
        Ok(file)
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> bool {
        let (mut want, mut got) = (view.clone(), other.clone());
        for v in [&mut want, &mut got] {
            v.as_object_mut().map(|m| m.remove(add::VIEW));
        }
        for (item, count) in self.chosen(changes) {
            let Some(m) = want.pointer_mut(INVENTORY).and_then(Value::as_object_mut) else { return false };
            let group = m.entry(SETS[item.set]).or_insert_with(|| Value::Object(Map::new()));
            group[item.name] = count.into();
        }
        want == got
    }
}

/// Holds the counts to what the game reaches, and offers what the player doesn't have.
pub(super) fn finish(doc: &mut TreeDoc) {
    let Some(have) = doc.view.pointer(INVENTORY).and_then(Value::as_object) else { return };
    let mut ranges: BTreeMap<(i64, i64), Vec<String>> = BTreeMap::new();
    let mut hold = |ptr: String, v: &Value, lo: i64, hi: i64| {
        let now = v.as_i64().unwrap_or(0);
        ranges.entry((lo.min(now), hi.max(now))).or_default().push(ptr);
    };
    for (group, m) in have {
        let here = child(INVENTORY, group);
        // What is worn has to stay owned, food can run out.
        let (lo, hi) = match SETS.iter().position(|s| s == group) {
            Some(n) if n >= FIRST_SHARDS => (1, BEST),
            Some(0..=5) => (1, MOST),
            _ => (0, MOST),
        };
        m.as_object().into_iter().flatten().for_each(|(k, v)| hold(child(&here, k), v, lo, hi));
    }
    for (name, m) in doc.view.pointer(SHARDS).and_then(Value::as_object).into_iter().flatten() {
        m.as_object().into_iter().flatten().for_each(|(k, v)| hold(child(&child(SHARDS, name), k), v, 1, BEST));
    }
    let (mut groups, mut pointers, mut items_) = (Map::new(), vec![], vec![]);
    for item in items().iter().filter(|i| i.new.is_some()) {
        if have.get(SETS[item.set]).is_some_and(|m| m.get(item.name).is_some()) {
            continue;
        }
        let m = groups.entry(SETS[item.set]).or_insert_with(|| Value::Object(Map::new()));
        m[item.name] = 0.into();
        pointers.push(child(&child(&child("", add::VIEW), SETS[item.set]), item.name));
        items_.push(item);
    }
    for ((lo, hi), at) in ranges {
        doc.limit(&at, lo, hi);
    }
    doc.rule(Arc::new(Grades));
    let mut top = Map::new();
    top.insert(add::VIEW.into(), Value::Object(groups));
    doc.offer(top, pointers, Arc::new(New { items: items_ }));
}

#[cfg(test)]
#[path = "bloodstained_tests.rs"]
mod tests;
