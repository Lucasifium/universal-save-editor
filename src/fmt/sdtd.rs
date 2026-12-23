//! 7 Days to Die player files (`Player/<id>.ttp`): `ttp\0`, a format version byte, then the
//! player's entity, inventory, quests and more. The layout changes with almost every game
//! version, so three parts are looked for and the rest is left alone: the needs, the toolbelt and
//! backpack (game versions 1.0 to 2.6, with the world's `itemmappings.nim` for the names), and
//! the progression block. That block is an int32 length, then a version byte, the
//! level (u16), the experience still needed for the next level (i32), the unspent skill points
//! (u16), and a count of records (a version byte, a 7-bit length-prefixed name, the level as
//! one byte, an int32 cost), then an int32 experience deficit (block version 3). The block is
//! found by trying every length word and keeping the one place where it decodes exactly; the
//! values are patched in place, so every other byte of the file stays as it was.
//!
//! Layout facts from 7daystodie-SaveDoctor by gamerpaddy (Unlicense) and 7D2DProfileEditor by
//! RussDev7 (GPL-3.0); the code here is written fresh.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use serde_json::Value;
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "7 Days to Die player";
pub const EMPTY: &str = "Empty";

/// The five attributes, whose level the screen edits (1 to 10 in the game).
const ATTRIBUTES: [(&str, &str); 5] =
    [("attperception", "Perception"), ("attstrength", "Strength"), ("attfortitude", "Fortitude"), ("attagility", "Agility"), ("attintellect", "Intellect")];
/// Highest player level the game allows.
pub const MAX_LEVEL: i64 = 300;

fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn i32_at(d: &[u8], o: usize) -> Option<i32> {
    d.get(o..o + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read7(d: &[u8], mut p: usize) -> Option<(usize, usize)> {
    let mut v = 0usize;
    for shift in (0..35).step_by(7) {
        let b = *d.get(p)?;
        p += 1;
        v |= ((b & 0x7F) as usize) << shift;
        if b < 0x80 {
            return Some((v, p));
        }
    }
    None
}

struct Skill {
    name: String,
    level_at: usize,
    level: u8,
}

struct Progression {
    /// Offset of the version byte.
    start: usize,
    level: u16,
    exp_next: i32,
    points: u16,
    skills: Vec<Skill>,
    deficit: Option<i32>,
}

/// Decodes the block at `start` with `len` bytes; it must use them all.
fn progression_at(d: &[u8], start: usize, len: usize) -> Option<Progression> {
    let end = start.checked_add(len)?;
    if len < 15 || end > d.len() {
        return None;
    }
    let version = d[start];
    if !(1..=3).contains(&version) {
        return None;
    }
    let level = u16_at(d, start + 1)?;
    let exp_next = i32_at(d, start + 3)?;
    let points = u16_at(d, start + 7)?;
    let count = i32_at(d, start + 9)?;
    if !(1..=5000).contains(&count) {
        return None;
    }
    let mut p = start + 13;
    let mut skills = Vec::with_capacity(count as usize);
    for _ in 0..count {
        if *d.get(p)? != 1 {
            return None;
        }
        let (n, q) = read7(d, p + 1)?;
        if n == 0 || n > 128 || q + n + 5 > end {
            return None;
        }
        let name = &d[q..q + n];
        if !name.iter().all(|c| c.is_ascii_graphic()) {
            return None;
        }
        skills.push(Skill { name: String::from_utf8_lossy(name).into_owned(), level_at: q + n, level: d[q + n] });
        p = q + n + 5;
    }
    let deficit = if version > 2 {
        let v = i32_at(d, p)?;
        p += 4;
        Some(v)
    } else {
        None
    };
    (p == end).then_some(Progression { start, level, exp_next, points, skills, deficit })
}

/// Every place where a length word is followed by a progression block that fills it exactly.
fn find(d: &[u8]) -> Vec<Progression> {
    let mut out = vec![];
    let mut i = 5;
    while i + 4 <= d.len() {
        if let Some(n) = i32_at(d, i) {
            // The block starts with version 1..3 and a level, so cheap checks come first.
            if n >= 15 && (n as usize) <= d.len() - i - 4 && (1..=3).contains(&d[i + 4]) {
                if let Some(p) = progression_at(d, i + 4, n as usize) {
                    i = p.start + n as usize;
                    out.push(p);
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// `ttp\0`, a plausible format version, and exactly one progression block.
pub fn looks(d: &[u8]) -> bool {
    d.len() > 64 && d.starts_with(b"ttp\0") && (30..=120).contains(&d[4]) && find(d).len() == 1
}

/// A perk, book or crafting skill: how far it goes and how the screen names it. Kept by its
/// name in lower case, as the file has it.
struct Named {
    /// `p` perk, `c` crafting skill, `b` book.
    sort: u8,
    /// The highest level before version 2.0 and since; 0 where the game doesn't have it.
    most: [i64; 2],
    group: &'static str,
    name: &'static str,
}

fn named() -> &'static HashMap<&'static str, Named> {
    static ALL: OnceLock<HashMap<&'static str, Named>> = OnceLock::new();
    ALL.get_or_init(|| {
        let row = |l: &'static str| {
            let f: Vec<&str> = l.split('\t').collect();
            let [key, sort, old, new, group, name] = f[..] else { return None };
            Some((key, Named { sort: *sort.as_bytes().first()?, most: [old.parse().ok()?, new.parse().ok()?], group, name }))
        };
        crate::packed_text!("fmt/data/sdtd_skills.tsv").lines().filter_map(row).collect()
    })
}

struct Item {
    key: &'static str,
    /// `m` crafting material, `a` something else that stacks and keeps nothing but its number,
    /// `d` a modifier that goes into gear, `x` anything else.
    sort: u8,
    stack: u16,
    name: &'static str,
}

fn items() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let row = |l: &'static str| {
            let mut f = l.split('\t');
            Some(Item { key: f.next()?, sort: *f.next()?.as_bytes().first()?, stack: f.next()?.parse().ok()?, name: f.next()? })
        };
        crate::packed_text!("fmt/data/sdtd_items.tsv").lines().filter_map(row).collect()
    })
}

/// The world's list of items by number (`itemmappings.nim`, one folder above the player file).
/// The numbers differ from world to world.
fn numbers(path: Option<&Path>) -> Option<HashMap<u32, String>> {
    let file = path?.parent()?.parent()?.join("itemmappings.nim");
    if std::fs::metadata(&file).ok()?.len() > 8 << 20 {
        return None;
    }
    read_numbers(&std::fs::read(file).ok()?)
}

fn read_numbers(d: &[u8]) -> Option<HashMap<u32, String>> {
    let count = i32_at(d, 4).filter(|n| (1..=100_000).contains(n))?;
    let mut p = 8;
    let mut out = HashMap::new();
    for _ in 0..count {
        let id = u32::try_from(i32_at(d, p)?).ok()?;
        let (n, q) = read7(d, p + 4)?;
        out.insert(id, std::str::from_utf8(d.get(q..q.checked_add(n)?)?).ok()?.to_string());
        p = q + n;
    }
    Some(out)
}

/// The first number an item can have; blocks are numbered below it.
const ITEMS_START: u32 = 65536;

struct World {
    numbers: HashMap<u32, String>,
    by_name: HashMap<&'static str, &'static Item>,
}

impl World {
    fn new(numbers: HashMap<u32, String>) -> Self {
        World { numbers, by_name: items().iter().map(|i| (i.key, i)).collect() }
    }

    fn item(&self, id: u32) -> Option<&'static Item> {
        self.by_name.get(self.numbers.get(&id)?.as_str()).copied()
    }
}

/// One used or free slot of the toolbelt or the backpack.
struct Slot {
    at: usize,
    amount: u16,
    id: u32,
    quality: u16,
}

/// Walks the values of one item and what is fitted to it, and returns its number and quality.
fn item_value(d: &[u8], p: &mut usize, w: &World, depth: usize) -> Option<(u32, u16)> {
    let byte = |p: &mut usize| -> Option<u8> {
        *p += 1;
        d.get(*p - 1).copied()
    };
    let version = byte(p)?;
    if version == 0 {
        return Some((0, 0));
    }
    let flags = byte(p)?;
    if !(8..=9).contains(&version) || flags > 1 || depth > 1 {
        return None;
    }
    let id = u32::from(u16_at(d, *p)?) + if flags == 1 { ITEMS_START } else { 0 };
    let quality = u16_at(d, *p + 6)?;
    *p += 10;
    for _ in 0..byte(p)? {
        let (n, q) = read7(d, *p)?;
        *p = q.checked_add(n)?;
        let kind = i32_at(d, *p)?;
        *p += 4;
        match kind {
            1 | 2 => *p += 4,
            3 => {
                let (n, q) = read7(d, *p)?;
                *p = q.checked_add(n)?;
            }
            _ => return None,
        }
    }
    if w.item(id).is_none_or(|i| i.sort != b'd') {
        for _ in 0..2 {
            for _ in 0..byte(p)? {
                match byte(p)? {
                    0 => {}
                    1 => drop(item_value(d, p, w, depth + 1)?),
                    _ => return None,
                }
            }
        }
    }
    *p += 4;
    if version > 8 {
        match byte(p)? {
            0 => {}
            1 => *p += 8,
            _ => return None,
        }
    }
    (*p <= d.len()).then_some((id, quality))
}

fn slots(d: &[u8], p: &mut usize, w: &World, count: RangeInclusive<u16>) -> Option<Vec<Slot>> {
    let n = u16_at(d, *p).filter(|n| count.contains(n))?;
    *p += 2;
    (0..n)
        .map(|_| {
            let at = *p;
            let amount = u16_at(d, at)?;
            *p += 2;
            let (id, quality) = if amount > 0 { item_value(d, p, w, 0).filter(|(id, _)| *id > 0)? } else { (0, 0) };
            Some(Slot { at, amount, id, quality })
        })
        .collect()
}

/// The toolbelt and the backpack, which follow each other after the player's own record. The
/// place counts only when both lists, the locked slots, the item held by the cursor and the
/// crafted names after them all read through.
fn bags(d: &[u8], w: &World, before: usize) -> Option<(Vec<Slot>, Vec<Slot>)> {
    // The entity record in front of the lists is a few hundred bytes, plus the held item.
    // Both lists together take a few thousand bytes, so nothing far behind them is looked at.
    let d = &d[..before.min(1 << 16)];
    (150..before.min(4096)).find_map(|start| {
        let mut p = start;
        let belt = slots(d, &mut p, w, 10..=20)?;
        if usize::from(*d.get(p)?) > belt.len() {
            return None;
        }
        p += 1;
        let bag = slots(d, &mut p, w, 20..=300)?;
        if d[4] >= 57 {
            p += 1;
            match d.get(p - 1)? {
                0 => {}
                1 => {
                    let (n, q) = read7(d, p).filter(|(n, _)| *n <= 1000)?;
                    p = q + n.div_ceil(8);
                }
                _ => return None,
            }
        } else {
            let n = usize::from(u16_at(d, p).filter(|n| *n <= 1000)?);
            if d.get(p + 2..p + 2 + n)?.iter().any(|b| *b > 1) {
                return None;
            }
            p += 2 + n;
        }
        slots(d, &mut p, w, 0..=1)?;
        for _ in 0..u16_at(d, p)? {
            let (n, q) = read7(d, p + 2)?;
            if !d.get(q..q.checked_add(n)?)?.iter().all(|c| c.is_ascii_graphic() || *c == b' ') {
                return None;
            }
            p = q + n - 2;
        }
        (p < before).then_some((belt, bag))
    })
}

/// Health, stamina, body temperature, water and food, one after the other: where each number is
/// and the most it can be now.
fn needs(d: &[u8]) -> Option<Vec<(&'static str, usize, f32)>> {
    let f = |at: usize| -> Option<f32> { Some(f32::from_bits(i32_at(d, at)? as u32)).filter(|v| v.is_finite()) };
    (40..200).find_map(|at| {
        // The list's version, then (before 10) a spare number; each value has its own version.
        let list = i32_at(d, at)?;
        let (mut p, own, size) = match list {
            9 => (at + 8, 5, 28),
            10 => (at + 4, 6, 24),
            _ => return None,
        };
        let mut out = vec![];
        for name in ["Health", "Stamina", "", "Water", "Food"] {
            let (now, less, base) = (f(p + 4)?, f(p + 8)?, f(p + size - 12)?);
            if i32_at(d, p)? != own || !(1.0..=2000.0).contains(&base) {
                return None;
            }
            let most = (base + less.min(0.0)).floor();
            if !name.is_empty() && now >= 0.0 && most >= 1.0 {
                out.push((name, p + 4, most));
            }
            p += size;
        }
        Some(out)
    })
}

/// Which of the limits in `Named::most` the file goes by: version 2.0 added this perk.
fn since_2(p: &Progression) -> usize {
    p.skills.iter().any(|s| s.name == "perkgrandslam") as usize
}

fn new_items(w: &World) -> (Arc<Vec<String>>, String) {
    let ids: HashMap<&str, u32> = w.numbers.iter().map(|(id, n)| (n.as_str(), *id)).collect();
    let mut all: Vec<(&str, u32, &str)> =
        items().iter().filter(|i| i.sort == b'm' || i.sort == b'a').filter_map(|i| Some((i.name, ids.get(i.key)?.checked_sub(ITEMS_START).filter(|n| *n <= 0xFFFF)?, i.key))).collect();
    all.sort_unstable_by_key(|i| i.0.to_lowercase());
    let tag: Vec<String> = all.iter().map(|(_, id, key)| format!("{id}:{key}")).collect();
    (Arc::new(std::iter::once(EMPTY).chain(all.iter().map(|i| i.0)).map(String::from).collect()), tag.join(" "))
}

pub fn parse(d: &[u8], path: Option<&Path>) -> Result<TreeDoc, String> {
    let list = numbers(path);
    #[cfg(test)]
    let list = list.or_else(|| tests::numbers_for(d));
    parse_with(d, list)
}

fn parse_with(d: &[u8], numbers: Option<HashMap<u32, String>>) -> Result<TreeDoc, String> {
    if !d.starts_with(b"ttp\0") {
        return Err("not a 7 Days to Die player file".into());
    }
    let mut found = find(d);
    if found.len() != 1 {
        return Err("the player file's progression block wasn't found".into());
    }
    let p = found.remove(0);
    let mut b = Builder::new(d);
    b.info(&["File version"], d[4]);
    b.ranged(&["Progression", "Level"], p.start + 1, Kind::U16, 1, MAX_LEVEL);
    b.info(&["Progression", "Experience to next level"], p.exp_next);
    b.ranged(&["Progression", "Skill points"], p.start + 7, Kind::U16, 0, u16::MAX.into());
    if let Some(x) = p.deficit {
        b.info(&["Progression", "Experience deficit"], x);
    }
    for (name, at, most) in needs(d).unwrap_or_default() {
        b.ranged(&["Needs", name], at, Kind::F32, 0, most as i64);
        b.info(&["Most needs", name], most);
    }
    let limits = since_2(&p);
    for s in &p.skills {
        let (level, at) = (i64::from(s.level), s.level_at);
        if let Some((_, name)) = ATTRIBUTES.iter().find(|a| a.0 == s.name) {
            // Attributes are edited only while their level is inside the game's 1..10.
            match level {
                1..=10 => drop(b.ranged(&["Attributes", name], at, Kind::U8, 1, 10)),
                _ => b.info(&["Attributes", name], level),
            }
            continue;
        }
        let known = named().get(s.name.as_str()).filter(|n| (1..=255).contains(&n.most[limits]));
        let Some(n) = known else {
            b.info(&["Other", &s.name], level);
            continue;
        };
        let most = n.most[limits].max(level);
        match n.sort {
            b'p' => {
                b.ranged(&["Perks", n.group, n.name], at, Kind::U8, 0, most);
                b.info(&["Most perks", n.group, n.name], most);
            }
            b'c' => {
                b.ranged(&["Crafting skills", n.name], at, Kind::U8, level.min(1), most);
                b.info(&["Most crafting skills", n.name], most);
            }
            // The eighth of each series is the bonus for reading the other seven.
            _ if n.name == "8" => {}
            _ if level <= 1 => b.choose_at(&["Books", n.group, n.name], level == 1, format!("{BOOK}{}", s.name)),
            _ => b.info(&["Books", n.group, n.name], level),
        }
    }
    if let Some(w) = numbers.filter(|_| (55..=57).contains(&d[4])).map(World::new) {
        if let Some((belt, bag)) = bags(d, &w, p.start) {
            let (names, tag) = new_items(&w);
            let all = belt.iter().map(|s| (s, "Toolbelt")).chain(bag.iter().map(|s| (s, "Backpack")));
            for (n, (s, place)) in all.enumerate() {
                let slot = (n + 1).to_string();
                if s.amount > 0 {
                    show(&mut b, &w, &slot, s, place);
                } else {
                    b.option_list(&["New items", &slot], names.clone(), 0, format!("{} {tag}", s.at));
                }
            }
            b.info(&["Slots"], belt.len() + bag.len());
            b.agree_by(agrees);
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(finish)))
}

/// A slot that holds something: how many, and for gear its quality and wear.
fn show(b: &mut Builder, w: &World, slot: &str, s: &Slot, place: &str) {
    let known = w.item(s.id);
    let name = known.map(|i| i.name).or(w.numbers.get(&s.id).map(String::as_str)).unwrap_or(if s.id < ITEMS_START { "Building block" } else { "Unknown item" });
    b.info(&["Inventory", slot, "Item"], name);
    b.info(&["Inventory", slot, "Place"], place);
    // The amount, the item's version and flags, its number, its wear, then its quality.
    let (wear, quality) = (s.at + 6, s.at + 10);
    match known.filter(|i| i.sort == b'm' || i.sort == b'a') {
        Some(i) => {
            b.ranged(&["Inventory", slot, "Amount"], s.at, Kind::U16, 1, i.stack.max(s.amount).into());
            b.info(&["Inventory", slot, "Stack"], i.stack);
            if i.sort == b'm' {
                b.info(&["Inventory", slot, "Material"], true);
            }
        }
        None => b.info(&["Inventory", slot, "Amount"], s.amount),
    }
    if (1..=6).contains(&s.quality) {
        b.ranged(&["Inventory", slot, "Quality"], quality, Kind::U16, 1, 6);
        let worn = i32_at(b.d, wear).map(|v| f32::from_bits(v as u32)).filter(|v| (0.0..1e6).contains(v));
        if let Some(worn) = worn {
            b.ranged(&["Inventory", slot, "Wear"], wear, Kind::F32, 0, worn.ceil() as i64);
        }
    }
}

/// Marks a changed book's tag from a slot's.
const BOOK: &str = "book ";

/// Writes the books ticked or unticked, each with its series' bonus, and puts full stacks in the
/// slots chosen for them.
fn finish(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    const MOVED: &str = "The save changed while saving.";
    let p = find(out).pop().ok_or(MOVED)?;
    let mut series: Vec<&str> = vec![];
    for (tag, read) in chosen {
        let Some(key) = tag.strip_prefix(BOOK) else { continue };
        let s = p.skills.iter().find(|s| s.name == key).ok_or(MOVED)?;
        out[s.level_at] = (read == "true") as u8;
        series.extend(named().get(key).map(|n| n.group));
    }
    series.sort_unstable();
    series.dedup();
    for group in series {
        let books = p.skills.iter().filter_map(|s| Some((named().get(s.name.as_str()).filter(|n| n.sort == b'b' && n.group == group)?.name, s.level_at)));
        let (bonus, volumes): (Vec<_>, Vec<_>) = books.partition(|b| b.0 == "8");
        let all = volumes.len() == 7 && volumes.iter().all(|b| out[b.1] > 0);
        bonus.iter().for_each(|b| out[b.1] = all as u8);
    }
    let mut add: Vec<(usize, Vec<u8>)> = vec![];
    for (tag, name) in chosen.iter().filter(|(t, n)| !t.starts_with(BOOK) && n != EMPTY) {
        let (at, ids) = tag.split_once(' ').ok_or(MOVED)?;
        let at: usize = at.parse().map_err(|_| MOVED)?;
        let i = items().iter().find(|i| i.name == name && matches!(i.sort, b'm' | b'a')).ok_or("Pick an item from the list.")?;
        // The tag lists the world's number for every item that can be added.
        let id: u16 = ids.split(' ').filter_map(|t| t.split_once(':')).find(|t| t.1 == i.key).and_then(|t| t.0.parse().ok()).ok_or("Pick an item from the list.")?;
        let version = if out[4] >= 57 { 9 } else { 8 };
        let mut slot = i.stack.to_le_bytes().to_vec();
        slot.extend([version, 1]);
        slot.extend(id.to_le_bytes());
        // No wear, quality, loaded ammo or notes, nothing fitted, not switched on.
        slot.extend([0u8; 4 + 2 + 2 + 1 + 2 + 2 + 2]);
        if version > 8 {
            slot.push(0);
        }
        add.push((at, slot));
    }
    add.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (at, slot) in add {
        if out.get(at..at + 2) != Some(&[0, 0]) {
            return Err(MOVED.into());
        }
        out.splice(at..at + 2, slot);
    }
    Ok(())
}

/// Does the file read back hold what was edited? Added items show up in the inventory.
fn agrees(now: &Value, back: &Value) -> bool {
    let bag = |v: &Value| -> Option<Vec<Value>> {
        (1..=v["Slots"].as_u64()?)
            .map(|n| {
                let slot = n.to_string();
                Some(match (v["New items"][&slot].as_str(), &v["Inventory"][&slot]) {
                    (Some(EMPTY), _) => Value::Null,
                    (Some(name), _) => {
                        let i = items().iter().find(|i| i.name == name && matches!(i.sort, b'm' | b'a'))?;
                        serde_json::json!([name, i.stack, null, null])
                    }
                    (None, i) => serde_json::json!([i["Item"], i["Amount"], i["Quality"], i["Wear"]]),
                })
            })
            .collect()
    };
    bag(now).is_some_and(|b| Some(b) == bag(back)) && ["Progression", "Needs", "Attributes", "Perks", "Crafting skills", "Books"].iter().all(|k| now[k] == back[k])
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    const SKILLS: [(&str, u8); 13] = [
        ("attperception", 4),
        ("attstrength", 1),
        ("perkdeadeye", 2),
        ("perkmasterchef", 1),
        ("craftingrifles", 15),
        ("perkpistolpetetakeaim", 1),
        ("perkpistolpeteswissknees", 1),
        ("perkpistolpetesteadyhand", 1),
        ("perkpistolpetemaintenance", 1),
        ("perkpistolpetehpammo", 1),
        ("perkpistolpeteapammo", 1),
        ("perkpistolpetedamage", 0),
        ("perkpistolpetecomplete", 0),
    ];
    const NUMBERS: [(u32, &str); 5] =
        [(66000, "resourceWood"), (66001, "gunHandgunT1Pistol"), (66002, "modGunBipod"), (66003, "foodCanChili"), (66004, "resourceScrapIron")];

    /// The world's item list for the made-up player below.
    pub fn numbers_for(d: &[u8]) -> Option<HashMap<u32, String>> {
        d.ends_with(b"made up").then(|| NUMBERS.iter().map(|(id, n)| (*id, n.to_string())).collect())
    }

    fn str7(out: &mut Vec<u8>, s: &str) {
        out.push(s.len() as u8);
        out.extend_from_slice(s.as_bytes());
    }

    fn put(out: &mut Vec<u8>, id: u32, wear: f32, quality: u16, version: u8) {
        out.extend([version, 1]);
        out.extend(((id - ITEMS_START) as u16).to_le_bytes());
        out.extend(wear.to_le_bytes());
        out.extend(quality.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.push(0);
    }

    fn sample_of(version: u8) -> Vec<u8> {
        let mut d = b"ttp\0".to_vec();
        d.push(version);
        d.resize(50, 0);
        d.extend((if version >= 57 { 10i32 } else { 9 }).to_le_bytes());
        let own = if version >= 57 {
            6i32
        } else {
            d.extend(0i32.to_le_bytes());
            5
        };
        for now in [80.5f32, 100.0, 20.0, 45.0, 60.0] {
            d.extend(own.to_le_bytes());
            d.extend(now.to_le_bytes());
            d.extend((-5.0f32).to_le_bytes());
            if own == 5 {
                d.extend(0f32.to_le_bytes());
            }
            for v in [130f32, 100.0, 100.0] {
                d.extend(v.to_le_bytes());
            }
        }
        d.resize(300, 0xAA);
        let item = if version >= 57 { 9 } else { 8 };
        let tail = |d: &mut Vec<u8>| {
            d.extend([0, 0, 1, 2]);
            if item == 9 {
                d.push(0);
            }
        };
        d.extend(10u16.to_le_bytes());
        // A pistol with a bipod and an empty dye slot, and a loose bipod.
        d.extend(1u16.to_le_bytes());
        put(&mut d, 66001, 33.5, 4, item);
        d.extend([2, 1]);
        put(&mut d, 66002, 0.0, 0, item);
        tail(&mut d);
        d.extend([0, 1, 0]);
        tail(&mut d);
        d.extend(1u16.to_le_bytes());
        put(&mut d, 66002, 0.0, 0, item);
        tail(&mut d);
        d.extend([0u8; 16]);
        d.push(3);
        d.extend(45u16.to_le_bytes());
        d.extend(100u16.to_le_bytes());
        put(&mut d, 66000, 0.0, 0, item);
        d.extend([0, 0]);
        tail(&mut d);
        d.extend([0u8; 88]);
        match version {
            57.. => d.extend([1, 45, 0, 0, 0, 0, 0, 0]),
            _ => d.extend([2, 0, 1, 0]),
        }
        // Nothing on the cursor, one crafted recipe.
        d.extend([1, 0, 0, 0, 1, 0]);
        str7(&mut d, "resourceWood");
        d.extend([7u8; 40]);

        let mut block = vec![3u8];
        block.extend_from_slice(&12u16.to_le_bytes());
        block.extend_from_slice(&4567i32.to_le_bytes());
        block.extend_from_slice(&3u16.to_le_bytes());
        block.extend_from_slice(&(SKILLS.len() as i32).to_le_bytes());
        for (n, l) in SKILLS {
            block.push(1);
            str7(&mut block, n);
            block.push(l);
            block.extend_from_slice(&0i32.to_le_bytes());
        }
        block.extend_from_slice(&0i32.to_le_bytes());
        d.extend_from_slice(&(block.len() as i32).to_le_bytes());
        d.extend_from_slice(&block);
        d.extend_from_slice(b"\0\0\0\0made up");
        d
    }

    /// A made-up player file with the lists the screen shows.
    pub fn sample() -> Vec<u8> {
        sample_of(57)
    }

    fn edited(d: &[u8], edits: &[(&str, Value)]) -> (Vec<u8>, TreeDoc) {
        let mut doc = parse(d, None).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        for (p, v) in edits {
            doc.set(p, v.clone()).unwrap_or_else(|e| panic!("{p}: {e}"));
        }
        let out = doc.to_bytes().unwrap();
        let back = parse(&out, None).unwrap();
        assert!(!doc.reshaped() || doc.agrees_with(&back));
        (out, back)
    }

    #[test]
    fn reads_edits_and_keeps_the_rest() {
        for d in [sample(), sample_of(55)] {
            assert!(looks(&d));
            let v = parse(&d, None).unwrap().view;
            assert_eq!(v["Needs"], json!({"Health": 80.5, "Stamina": 100.0, "Water": 45.0, "Food": 60.0}));
            assert_eq!(v["Most needs"]["Health"], 125.0);
            assert_eq!(v["Inventory"]["1"], json!({"Item": "Pistol", "Place": "Toolbelt", "Amount": 1, "Quality": 4, "Wear": 33.5}));
            assert_eq!(v["Inventory"]["11"], json!({"Item": "Wood", "Place": "Backpack", "Amount": 100, "Stack": 6000, "Material": true}));
            assert_eq!(v["Books"]["Pistol Pete"]["7"], false);
            let (out, _) = edited(&d, &[("/Progression/Level", json!(150)), ("/Attributes/Perception", json!(10)), ("/Perks/General/Master Chef", json!(3)), ("/Needs/Food", json!(125)), ("/Inventory/1/Wear", json!(0))]);
            assert_eq!(out.len(), d.len());
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 6);
        }
    }

    #[test]
    fn adds_items_and_completes_a_series() {
        for d in [sample(), sample_of(55)] {
            let (out, back) = edited(&d, &[("/New items/12", json!("Iron")), ("/New items/3", json!("Can of Chili")), ("/Books/Pistol Pete/7", json!(true)), ("/Inventory/11/Amount", json!(6000))]);
            let size = if d[4] == 57 { 20 } else { 19 };
            assert_eq!(out.len(), d.len() + 2 * size);
            assert_eq!(back.view["Inventory"]["12"], json!({"Item": "Iron", "Place": "Backpack", "Amount": 6000, "Stack": 6000, "Material": true}));
            assert_eq!(back.view["Inventory"]["3"]["Amount"], 10);
            let p = find(&out).remove(0);
            assert!(p.skills.iter().filter(|s| s.name.starts_with("perkpistolpete")).all(|s| s.level == 1));
        }
    }

    #[test]
    fn a_series_bonus_follows_its_books() {
        let levels = |d: &[u8]| -> Vec<u8> { find(d)[0].skills.iter().filter(|s| s.name.starts_with("perkpistolpete")).map(|s| s.level).collect() };
        let d = sample();
        let (all, back) = edited(&d, &[("/Books/Pistol Pete/7", json!(true))]);
        assert_eq!(all.len(), d.len());
        assert!(levels(&all).iter().all(|l| *l == 1));
        assert_eq!(back.view["Books"]["Pistol Pete"]["7"], true);
        let (one_less, _) = edited(&all, &[("/Books/Pistol Pete/7", json!(false))]);
        assert_eq!(one_less, d);
        // Anything else leaves the books alone, even a bonus without all seven.
        let mut odd = d.clone();
        let bonus = find(&d)[0].skills.iter().find(|s| named().get(s.name.as_str()).is_some_and(|n| n.name == "8")).unwrap().level_at;
        odd[bonus] = 1;
        let (out, _) = edited(&odd, &[("/New items/12", json!("Iron"))]);
        assert_eq!(levels(&out), levels(&odd));
    }

    #[test]
    fn values_past_a_limit_are_refused() {
        let mut doc = parse(&sample(), None).unwrap();
        for (p, v) in [
            ("/Progression/Level", json!(301)),
            ("/Attributes/Perception", json!(11)),
            ("/Perks/General/Master Chef", json!(4)),
            ("/Crafting skills/Rifles", json!(101)),
            ("/Inventory/11/Amount", json!(6001)),
            ("/Inventory/1/Quality", json!(7)),
            ("/New items/3", json!("Pistol")),
        ] {
            assert!(doc.set(p, v).is_err(), "{p}");
        }
    }

    #[test]
    fn other_files_are_not_taken() {
        assert!(!looks(b"ttp\0\x39 and nothing that decodes as a progression block at all..........."));
        let mut d = sample();
        d[0] = b'x';
        assert!(!looks(&d));
        // A cut-off block is not found.
        let d = sample();
        assert!(!looks(&d[..d.len() - 20]));
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for n in 4..d.len() {
            for byte in [0, 0x7F, 0xFF] {
                let mut b = d.clone();
                b[n] = byte;
                let _ = parse(&b, None).map(|t| t.to_bytes());
            }
            let _ = parse(&d[..n], None);
        }
        assert!(read_numbers(&[1, 0, 0, 0, 255, 0, 0, 0, 1]).is_none());
    }

    /// Edits `SDTD_TTP` (in its own folder, with the world's item list above it) and writes the
    /// result to `SDTD_OUT`.
    #[test]
    #[ignore = "needs a save"]
    fn real_player() {
        let file = std::path::PathBuf::from(std::env::var("SDTD_TTP").expect("SDTD_TTP"));
        let d = std::fs::read(&file).unwrap();
        let mut doc = parse(&d, Some(&file)).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        println!("v{} {}", d[4], serde_json::to_string(&doc.view).unwrap());
        let free = doc.view["New items"].as_object().and_then(|m| m.keys().next().cloned());
        let mut edits = vec![("/Progression/Skill points".to_string(), json!(77)), ("/Needs/Food".to_string(), doc.view["Most needs"]["Food"].clone()), ("/Perks/General/Master Chef".into(), json!(3))];
        if let Some(free) = free {
            edits.push((format!("/New items/{free}"), json!("Wood")));
        }
        for (g, v) in doc.view["Books"].as_object().unwrap() {
            edits.extend(v.as_object().unwrap().keys().map(|k| (format!("/Books/{g}/{k}"), json!(true))));
        }
        for (p, v) in edits {
            doc.set(&p, v).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert!(doc.agrees_with(&parse(&out, Some(&file)).unwrap()));
        std::fs::write(std::env::var("SDTD_OUT").expect("SDTD_OUT"), out).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
