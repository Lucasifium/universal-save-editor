//! The Elder Scrolls III: Morrowind saves (`.ess`).
//!
//! A save is a list of records, each `tag(4) size(4) unused(4) flags(4) body`, whose bodies are
//! lists of sub-records `tag(4) size(4) data`. Nothing in the file is checksummed or compressed,
//! so every value is patched in place. The player is three records:
//!
//! * the `NPC_` record named `player`: level (`NPDT`, u16) and the spell list (`NPCS`, a 32-byte
//!   spell id). It has an inventory too, but not what was picked up since the game was started:
//!   a new character's has three pieces of clothing and no gold;
//! * the `NPCC` record named `PlayerSaveGame`: the inventory as it is (`NPCO`: a 4-byte count and
//!   a 32-byte item id; the gold is the item `Gold_001`). After an item come the details of single
//!   ones of it (`XIDX`, a number below the count, then their condition, charge and script), and
//!   after all items the places in the list of what is worn (`WIDX`). New items go between the two;
//! * the `REFR` record named `PlayerSaveGame`: `ACDT` holds the live health, fatigue, magicka
//!   and the eight attributes, each as a current and a base float; `CHRD` holds the 27 skills as
//!   current and base integers.
//!
//! * `PCDT` holds the progress towards the next level (`PNAM`) and, per faction (`FNAM`), the
//!   rank, the reputation and whether the player is a member.
//!
//! Items and spells the player made have an id of digits; their names are in the save's own
//! records. Every other name comes from the tables in `data/`.
//!
//! The `GAME` record's `GMDT` repeats the health for the load screen, so it is kept equal. The
//! record framing is as described by the long-standing community documentation of the format.

use super::oblivion::ATTRIBUTES;
use super::bytes::size_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use crate::tree::TreeDoc;

pub const KIND: &str = "Morrowind save";

const SKILLS: [&str; 27] = [
    "Block", "Armorer", "Medium armor", "Heavy armor", "Blunt weapon", "Long blade", "Axe", "Spear", "Athletics", "Enchant", "Destruction",
    "Alteration", "Illusion", "Conjuration", "Mysticism", "Restoration", "Alchemy", "Unarmored", "Security", "Sneak", "Acrobatics", "Light armor",
    "Short blade", "Marksman", "Mercantile", "Speechcraft", "Hand-to-hand",
];

/// Offsets inside `ACDT` (4-byte slots): health, fatigue and magicka as (current, base), then
/// the attributes as (current, base) pairs.
const ACDT_HEALTH: usize = 40;
const ACDT_FATIGUE: usize = 48;
const ACDT_MAGICKA: usize = 56;
const ACDT_ATTRS: usize = 80;
const ACDT_LEN: usize = 264;

/// The most of one item "Add items" puts in.
const ADD_MAX: i64 = 9999;

struct Item {
    id: &'static str,
    name: &'static str,
    section: &'static str,
    /// Offered under "Add items": found or sold around the game, not a key or a quest's item.
    add: bool,
    /// The expansion it comes with: `t`ribunal, `b`loodmoon or none.
    from: &'static str,
}

/// Item ids are compared without case, as the game does.
fn items() -> &'static HashMap<String, Item> {
    static T: OnceLock<HashMap<String, Item>> = OnceLock::new();
    T.get_or_init(|| {
        crate::packed_text!("fmt/data/morrowind_items.tsv")
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                let (id, name, section) = (c.next()?, c.next()?, c.next()?);
                Some((id.to_lowercase(), Item { id, name, section, add: c.next() == Some("a"), from: c.next().unwrap_or("") }))
            })
            .collect()
    })
}

/// `(id, name, school, sold)`: a sold spell is one some merchant teaches.
fn spells() -> &'static [(&'static str, &'static str, &'static str, bool)] {
    static T: OnceLock<Vec<(&str, &str, &str, bool)>> = OnceLock::new();
    T.get_or_init(|| {
        crate::packed_text!("fmt/data/morrowind_spells.tsv")
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                Some((c.next()?, c.next()?, c.next()?, c.next() == Some("a")))
            })
            .collect()
    })
}

/// A name and a section for an id the table doesn't have: its words, without the leading
/// type mark and the closing number.
fn plain_name(id: &str) -> (String, &'static str) {
    let low = id.to_lowercase();
    let marks: [(&str, &str); 9] = [
        ("bk_", "Books and scrolls"),
        ("bookskill_", "Books and scrolls"),
        ("sc_", "Books and scrolls"),
        ("key_", "Keys"),
        ("p_", "Potions"),
        ("potion_", "Potions"),
        ("ingred_", "Ingredients"),
        ("misc_", "Misc"),
        ("light_", "Tools"),
    ];
    let (rest, section) = match marks.iter().find(|(m, _)| low.starts_with(m)) {
        Some((m, s)) => (id.get(m.len()..).unwrap_or(id), *s),
        None if ["common_", "expensive_", "extravagant_", "exquisite_"].iter().any(|m| low.starts_with(m)) => (id, "Armor and clothing"),
        None => (id, "Other"),
    };
    // "misc_com_bottle_08" is a bottle: the style mark and the numbers say nothing.
    let words: Vec<String> = rest
        .split(['_', ' '])
        .filter(|w| !w.is_empty() && !w.bytes().all(|b| b.is_ascii_digit()))
        .filter(|w| !(matches!(section, "Misc" | "Tools") && ["com", "de", "imp", "dwrv"].contains(&w.to_lowercase().as_str())))
        .map(|w| w.chars().next().into_iter().flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect())
        .collect();
    let name = words.join(" ");
    (if name.is_empty() { id.to_string() } else { name }, section)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 400 && d.starts_with(b"TES3") && find_game(d)
}

fn find_game(d: &[u8]) -> bool {
    records(d).any(|(t, _, _)| &t == b"GAME")
}

/// `(tag, body start, body length)` of every top-level record.
fn records(d: &[u8]) -> impl Iterator<Item = ([u8; 4], usize, usize)> + '_ {
    let mut at = 0usize;
    std::iter::from_fn(move || {
        let tag: [u8; 4] = d.get(at..at + 4)?.try_into().ok()?;
        let size = size_at(d, at + 4)?;
        let start = at + 16;
        if start.checked_add(size)? > d.len() {
            return None;
        }
        at = start + size;
        Some((tag, start, size))
    })
}

/// `(tag, data start, data length)` of every sub-record in a record body.
fn subs(d: &[u8], start: usize, len: usize) -> Vec<([u8; 4], usize, usize)> {
    let mut out = vec![];
    let end = start + len;
    let mut at = start;
    while at + 8 <= end {
        let Ok(tag) = <[u8; 4]>::try_from(&d[at..at + 4]) else { break };
        let Some(size) = size_at(d, at + 4) else { break };
        if size > end - at - 8 {
            break;
        }
        out.push((tag, at + 8, size));
        at += 8 + size;
    }
    out
}

fn text(d: &[u8], at: usize, len: usize) -> String {
    let b = &d[at..at + len];
    let b = &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())];
    super::bethesda_legacy_text(b)
}

fn sub_text(d: &[u8], s: &[([u8; 4], usize, usize)], tag: &[u8; 4]) -> Option<String> {
    s.iter().find(|x| &x.0 == tag).map(|&(_, at, len)| text(d, at, len))
}

/// A record of this kind and name: its body's start and its sub-records.
fn named(d: &[u8], tag: &[u8; 4], name: &str) -> Option<(usize, Vec<([u8; 4], usize, usize)>)> {
    records(d).filter(|(t, _, _)| t == tag).find_map(|(_, start, len)| {
        let s = subs(d, start, len);
        sub_text(d, &s, b"NAME").is_some_and(|n| n.eq_ignore_ascii_case(name)).then_some((start, s))
    })
}

/// The player's `NPC_` record.
fn player(d: &[u8]) -> Option<(usize, Vec<([u8; 4], usize, usize)>)> {
    named(d, b"NPC_", "player")
}

/// The player's `NPCC` record, which has the inventory the game goes by.
fn carrier(d: &[u8]) -> Option<(usize, Vec<([u8; 4], usize, usize)>)> {
    named(d, b"NPCC", "PlayerSaveGame")
}

/// The items in a record, in lower case: `(id, place of the count)`.
fn item_ids(d: &[u8], s: &[([u8; 4], usize, usize)]) -> Vec<(String, usize)> {
    s.iter().filter(|x| &x.0 == b"NPCO" && x.2 == 36).map(|&(_, at, _)| (text(d, at + 4, 32).to_lowercase(), at)).collect()
}

/// Puts `parts` (where, what) into the record whose body starts at `start`.
fn insert(out: &mut Vec<u8>, start: usize, mut parts: Vec<(usize, Vec<u8>)>) -> Result<(), String> {
    let more: usize = parts.iter().map(|p| p.1.len()).sum();
    let size = size_at(out, start - 12).and_then(|n| u32::try_from(n + more).ok()).ok_or(problem!(WontFit))?;
    out[start - 12..start - 8].copy_from_slice(&size.to_le_bytes());
    // The later place first, so the earlier one stays where it was found.
    parts.sort_by_key(|p| std::cmp::Reverse(p.0));
    for (at, bytes) in parts {
        out.splice(at..at, bytes);
    }
    Ok(())
}

/// Puts the chosen items ("I" and the id, the count) and spells ("S" and the id) at the end of
/// the player's lists of each.
fn add(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let (mut items, mut spells) = (vec![], vec![]);
    for (tag, v) in chosen {
        let id = tag.get(1..).filter(|i| i.is_ascii() && i.len() < 32).ok_or("an id is too long")?;
        let mut name = [0u8; 32];
        name[..id.len()].copy_from_slice(id.as_bytes());
        if tag.starts_with('I') {
            let n: i32 = v.parse().map_err(|_| problem!(Whole))?;
            if n > 0 {
                items.extend(*b"NPCO\x24\0\0\0");
                items.extend(n.to_le_bytes());
                items.extend(name);
            }
        } else if v == "true" {
            spells.extend(*b"NPCS\x20\0\0\0");
            spells.extend(name);
        }
    }
    let (start, s) = player(out).ok_or(problem!(Reread, "the save no longer reads"))?;
    let after = |tags: &[&[u8; 4]]| s.iter().rev().find(|x| tags.contains(&&x.0)).map(|x| x.1 + x.2);
    let items_at = after(&[b"NPCO"]).or_else(|| after(&[b"FLAG"])).ok_or(problem!(Lost, "the inventory wasn't found"))?;
    let spells_at = after(&[b"NPCS"]).unwrap_or(items_at);
    let carried = carrier(out);
    // The other list gets the new items as well where the two hold the same ones.
    let ids = |s: &[_]| item_ids(out, s).into_iter().map(|i| i.0).collect::<Vec<_>>();
    let both = carried.as_ref().is_none_or(|c| ids(&c.1) == ids(&s));
    // Items before the spells when both go to the same place.
    let mut parts = vec![(spells_at, spells)];
    if both {
        parts.push((items_at, items.clone()));
    }
    insert(out, start, parts)?;
    if carried.is_some() {
        let (start, s) = carrier(out).ok_or(problem!(Reread, "the save no longer reads"))?;
        let worn = s.iter().find(|x| &x.0 == b"WIDX").map(|x| x.1 - 8);
        let at = worn.or_else(|| s.last().map(|x| x.1 + x.2)).ok_or(problem!(Lost, "the inventory wasn't found"))?;
        insert(out, start, vec![(at, items)])?;
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !d.starts_with(b"TES3") {
        return Err(problem!(OtherFile, "not a Morrowind save").into());
    }
    let npc = player(d).ok_or(problem!(OtherFile, "not a Morrowind save (no player record)"))?.1;
    let mut refr = None;
    let mut gmdt = None;
    let mut pcdt = vec![];
    // The names of items and spells the player made, by id.
    let mut made: HashMap<String, (String, &'static str)> = HashMap::new();
    let mut expansions = String::new();
    for (tag, start, len) in records(d) {
        match &tag {
            b"TES3" => {
                for (_, at, n) in subs(d, start, len).into_iter().filter(|x| &x.0 == b"MAST") {
                    match text(d, at, n).to_lowercase().as_str() {
                        "tribunal.esm" => expansions.push('t'),
                        "bloodmoon.esm" => expansions.push('b'),
                        _ => {}
                    }
                }
            }
            b"ARMO" | b"WEAP" | b"CLOT" | b"ALCH" | b"BOOK" | b"SPEL" => {
                let s = subs(d, start, len);
                if let (Some(id), Some(name)) = (sub_text(d, &s, b"NAME"), sub_text(d, &s, b"FNAM")) {
                    if !name.trim().is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
                        let section = match &tag {
                            b"WEAP" => "Weapons",
                            b"ALCH" => "Potions",
                            b"BOOK" => "Books and scrolls",
                            _ => "Armor and clothing",
                        };
                        made.insert(id, (name.trim().to_string(), section));
                    }
                }
            }
            b"PCDT" if pcdt.is_empty() => pcdt = subs(d, start, len),
            b"REFR" if refr.is_none() => {
                let s = subs(d, start, len);
                if sub_text(d, &s, b"NAME").is_some_and(|n| n == "PlayerSaveGame") {
                    refr = Some(s);
                }
            }
            b"GAME" if gmdt.is_none() => {
                gmdt = subs(d, start, len).into_iter().find(|x| &x.0 == b"GMDT");
            }
            _ => {}
        }
    }
    let refr = refr.ok_or(problem!(OtherFile, "not a Morrowind save (no player data)"))?;
    let acdt = refr.iter().find(|x| &x.0 == b"ACDT" && x.2 >= ACDT_LEN).map(|x| x.1).ok_or(problem!(Missing, "no actor data"))?;
    let chrd = refr.iter().find(|x| &x.0 == b"CHRD" && x.2 >= 27 * 8).map(|x| x.1).ok_or(problem!(Missing, "no skills"))?;

    let mut b = Builder::new(d);
    if let Some(n) = sub_text(d, &npc, b"FNAM") {
        b.info(&["Character", "Name"], n);
    }
    if let Some(n) = sub_text(d, &npc, b"RNAM") {
        b.info(&["Character", "Race"], n);
    }
    if let Some(n) = sub_text(d, &npc, b"CNAM") {
        b.info(&["Character", "Class"], n);
    }
    if let Some(&(_, at, len)) = npc.iter().find(|x| &x.0 == b"NPDT") {
        if len >= 52 {
            b.ranged(&["Character", "Level"], at, Kind::U16, 1, 9999);
        }
    }
    if let Some(&(_, at, _)) = pcdt.iter().find(|x| &x.0 == b"PNAM" && x.2 >= 8) {
        b.ranged(&["Character", "Progress to next level"], at + 4, Kind::I32, 0, 100);
    }
    // The inventory: 36 bytes each, a signed count then a 32-byte id. The count of an item the
    // player's other record has too is kept the same there.
    let carried_in = carrier(d).map(|c| c.1);
    let list = carried_in.as_ref().unwrap_or(&npc);
    let mut copies = if carried_in.is_some() { item_ids(d, &npc) } else { vec![] };
    let mut carried: HashSet<String> = HashSet::new();
    let mut names: HashSet<String> = HashSet::new();
    let mut gold = false;
    for (i, &(tag, at, len)) in list.iter().enumerate() {
        if &tag != b"NPCO" || len != 36 {
            continue;
        }
        let id = text(d, at + 4, 32);
        if id.is_empty() {
            continue;
        }
        let copy = copies.iter().position(|c| c.0 == id.to_lowercase()).map(|n| copies.remove(n).1);
        if id.eq_ignore_ascii_case("Gold_001") && !gold {
            gold = true;
            b.ranged(&["Character", "Gold"], at, Kind::I32, 0, i32::MAX as i64);
            if let Some(copy) = copy {
                b.mirror(&["Character", "Gold"], copy);
            }
            continue;
        }
        let (name, section) = match (items().get(&id.to_lowercase()), made.get(&id)) {
            (Some(i), _) => (i.name.to_string(), i.section),
            (_, Some((name, section))) => (name.clone(), *section),
            _ => plain_name(&id),
        };
        carried.insert(id.to_lowercase());
        let mut key = name.clone();
        let mut n = 1;
        while !names.insert(format!("{section}/{key}")) {
            n += 1;
            key = format!("{name} ({n})");
        }
        // The ones with details of their own have to stay.
        let own = list[i + 1..].iter().take_while(|x| &x.0 != b"NPCO").filter(|x| &x.0 == b"XIDX").count();
        b.ranged(&["Inventory", section, &key], at, Kind::I32, own as i64, i32::MAX as i64);
        if let Some(copy) = copy {
            b.mirror(&["Inventory", section, &key], copy);
        }
    }
    // One of each name: a dozen ids are all a "Common Shirt".
    let mut add_list: Vec<&Item> = items().values().filter(|i| i.add && (i.from.is_empty() || expansions.contains(i.from)) && !carried.contains(&i.id.to_lowercase())).collect();
    add_list.sort_by_key(|i| (i.section, i.name, i.id));
    for i in add_list {
        if names.insert(format!("{}/{}", i.section, i.name)) {
            b.count(&["Add items", i.section, i.name], 0, 0, ADD_MAX, format!("I{}", i.id));
        }
    }
    // The spells: the ones the character knows, and those a merchant sells to learn.
    let known: Vec<String> = npc.iter().filter(|x| &x.0 == b"NPCS" && x.2 == 32).map(|&(_, at, len)| text(d, at, len)).collect();
    let has: HashSet<String> = known.iter().map(|s| s.to_lowercase()).collect();
    let mut shown: HashSet<(&str, &str)> = HashSet::new();
    for pass in [true, false] {
        for &(id, name, school, sold) in spells() {
            let knows = has.contains(&id.to_lowercase());
            if knows != pass || !(knows || sold) || !shown.insert((school, name)) {
                continue;
            }
            if knows {
                b.info(&["Spells", school, name], true);
            } else {
                b.choose(&["Spells", school, name], format!("S{id}"));
            }
        }
    }
    let table: HashSet<String> = spells().iter().map(|s| s.0.to_lowercase()).collect();
    for id in known.iter().filter(|s| !table.contains(&s.to_lowercase())) {
        let name = made.get(id).map_or_else(|| plain_name(id).0, |m| m.0.clone());
        b.info(&["Spells", "Other", &name], true);
    }
    // Factions: rank, reputation, a member mark, then the name.
    for &(_, at, len) in pcdt.iter().filter(|x| &x.0 == b"FNAM") {
        let name = if len == 44 { text(d, at + 12, 32) } else { continue };
        let member = size_at(d, at + 8).is_some_and(|f| f & 1 == 1);
        if name.is_empty() {
            continue;
        }
        if member {
            b.ranged(&["Factions", &name, "Rank"], at, Kind::I32, 0, 9);
        }
        b.ranged(&["Factions", &name, "Reputation"], at + 4, Kind::I32, 0, OPEN);
    }

    for (i, name) in ATTRIBUTES.iter().enumerate() {
        let at = acdt + ACDT_ATTRS + i * 8;
        b.ranged(&["Attributes", name], at, Kind::F32Int, 0, 9999);
        b.mirror(&["Attributes", name], at + 4);
    }
    for (i, name) in SKILLS.iter().enumerate() {
        let at = chrd + i * 8;
        b.ranged(&["Skills", name], at, Kind::I32, 0, 9999);
        b.mirror(&["Skills", name], at + 4);
    }
    let vital = |b: &mut Builder, name: &str, base: &str, at: usize, copy: Option<usize>| {
        b.ranged(&["Vitals", name], acdt + at, Kind::F32, 0, 99_999);
        b.ranged(&["Vitals", base], acdt + at + 4, Kind::F32, 0, 99_999);
        if let Some(g) = copy {
            b.mirror(&["Vitals", name], g);
            b.mirror(&["Vitals", base], g + 4);
        }
    };
    let g = gmdt.filter(|x| x.2 >= 8).map(|x| x.1);
    vital(&mut b, "Health", "Full health", ACDT_HEALTH, g);
    vital(&mut b, "Fatigue", "Full fatigue", ACDT_FATIGUE, None);
    vital(&mut b, "Magicka", "Full magicka", ACDT_MAGICKA, None);
    Ok(b.finish_with(KIND, Checksum::None, Some(add)).with_note(
        crate::i18n::tx("Level, gold, attributes, skills, health, fatigue, magicka, factions, inventory and spells of a Morrowind .ess save. Items and spells can be added."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut v = tag.to_vec();
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }

    fn rec(tag: &[u8; 4], subs: Vec<Vec<u8>>) -> Vec<u8> {
        let body: Vec<u8> = subs.concat();
        let mut v = tag.to_vec();
        v.extend((body.len() as u32).to_le_bytes());
        v.extend([0u8; 8]);
        v.extend(body);
        v
    }

    fn item(id: &str, n: i32) -> Vec<u8> {
        let mut v = n.to_le_bytes().to_vec();
        let mut name = id.as_bytes().to_vec();
        name.resize(32, 0);
        v.extend(name);
        v
    }

    pub fn synthetic() -> Vec<u8> {
        let mut npdt = vec![0u8; 52];
        npdt[0] = 12;
        let mut acdt = vec![0u8; ACDT_LEN];
        for (o, v) in [(ACDT_HEALTH, 90.0f32), (ACDT_HEALTH + 4, 100.0), (ACDT_FATIGUE, 200.0), (ACDT_FATIGUE + 4, 200.0)] {
            acdt[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        for i in 0..8 {
            for k in 0..2 {
                let o = ACDT_ATTRS + i * 8 + k * 4;
                acdt[o..o + 4].copy_from_slice(&(40.0f32 + i as f32).to_le_bytes());
            }
        }
        let mut chrd = vec![];
        for i in 0..27i32 {
            chrd.extend((10 + i).to_le_bytes());
            chrd.extend((10 + i).to_le_bytes());
        }
        let mut gmdt = vec![0u8; 124];
        gmdt[0..4].copy_from_slice(&90.0f32.to_le_bytes());
        gmdt[4..8].copy_from_slice(&100.0f32.to_le_bytes());
        let mut v = rec(b"TES3", vec![sub(b"HEDR", &[0u8; 300])]);
        v.extend(rec(b"GAME", vec![sub(b"GMDT", &gmdt)]));
        v.extend(rec(
            b"NPC_",
            vec![
                sub(b"NAME", b"player\0"),
                sub(b"FNAM", b"Tester\0"),
                sub(b"RNAM", b"Nord\0"),
                sub(b"CNAM", b"Knight\0"),
                sub(b"NPDT", &npdt),
                sub(b"NPCO", &item("Gold_001", 500)),
                sub(b"NPCO", &item("misc_soulgem_petty", 3)),
                sub(b"NPCS", &{
                    let mut s = b"spark".to_vec();
                    s.resize(32, 0);
                    s
                }),
            ],
        ));
        v.extend(rec(b"REFR", vec![sub(b"NAME", b"PlayerSaveGame\0"), sub(b"ACDT", &acdt), sub(b"CHRD", &chrd)]));
        v
    }

    #[test]
    fn reads_and_edits_in_place() {
        let d = synthetic();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Character/Level"), Some(&serde_json::json!(12)));
        assert_eq!(doc.view.pointer("/Character/Gold"), Some(&serde_json::json!(500)));
        assert_eq!(doc.view.pointer("/Character/Name"), Some(&serde_json::json!("Tester")));
        assert_eq!(doc.view.pointer("/Attributes/Speed"), Some(&serde_json::json!(44)));
        assert_eq!(doc.view.pointer("/Skills/Block"), Some(&serde_json::json!(10)));
        assert_eq!(doc.view.pointer("/Skills/Hand-to-hand"), Some(&serde_json::json!(36)));
        assert_eq!(doc.view.pointer("/Inventory/Tools/Petty Soul Gem"), Some(&serde_json::json!(3)));
        doc.set("/Character/Gold", serde_json::json!(999_999)).unwrap();
        doc.set("/Skills/Sneak", serde_json::json!(100)).unwrap();
        doc.set("/Attributes/Luck", serde_json::json!(100)).unwrap();
        doc.set("/Vitals/Health", serde_json::json!(300)).unwrap();
        assert!(doc.set("/Skills/Sneak", serde_json::json!(-5)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Character/Gold"), Some(&serde_json::json!(999_999)));
        assert_eq!(back.view.pointer("/Skills/Sneak"), Some(&serde_json::json!(100)));
        assert_eq!(back.view.pointer("/Attributes/Luck"), Some(&serde_json::json!(100)));
        assert_eq!(back.view.pointer("/Vitals/Health"), Some(&serde_json::json!(300.0)));
        // The load screen's copy of the health follows.
        let g = d.windows(4).position(|w| w == b"GMDT").unwrap() + 8;
        assert_eq!(&out[g..g + 4], &300.0f32.to_le_bytes());
        // Only the edited bytes differ.
        assert!(out.iter().zip(&d).filter(|(a, b)| a != b).count() < 24);
    }

    #[test]
    fn items_and_spells_are_added() {
        let d = synthetic();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Spells/Destruction/Spark"), Some(&serde_json::json!(true)));
        assert!(!doc.editable.contains_key("/Spells/Destruction/Spark"));
        // Carried already, and from an expansion this save doesn't use.
        assert!(doc.view.pointer("/Add items/Tools/Petty Soul Gem").is_none());
        assert!(doc.view.pointer("/Add items/Ingredients/Adamantium Ore").is_none());
        doc.set("/Add items/Ingredients/Ash Yam", serde_json::json!(12)).unwrap();
        doc.set("/Add items/Tools/Grand Soul Gem", serde_json::json!(3)).unwrap();
        doc.set("/Spells/Destruction/Fireball", serde_json::json!(true)).unwrap();
        doc.set("/Character/Gold", serde_json::json!(9)).unwrap();
        assert!(doc.set("/Add items/Ingredients/Ash Yam", serde_json::json!(-1)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() + 2 * 44 + 40);
        let back = parse(&out).unwrap();
        assert!(doc.agrees_with(&back));
        assert_eq!(back.view.pointer("/Inventory/Ingredients/Ash Yam"), Some(&serde_json::json!(12)));
        assert_eq!(back.view.pointer("/Inventory/Tools/Grand Soul Gem"), Some(&serde_json::json!(3)));
        assert_eq!(back.view.pointer("/Inventory/Tools/Petty Soul Gem"), Some(&serde_json::json!(3)));
        assert_eq!(back.view.pointer("/Spells/Destruction/Fireball"), Some(&serde_json::json!(true)));
        assert_eq!(back.view.pointer("/Character/Gold"), Some(&serde_json::json!(9)));
        // The records after the player's are still found.
        assert_eq!(records(&out).count(), records(&d).count());
    }

    /// `synthetic` with the player's `NPCC` record, where the inventory is `items`.
    fn with_carrier(items: Vec<Vec<u8>>) -> Vec<u8> {
        let mut v = synthetic();
        let mut s = vec![sub(b"NAME", b"PlayerSaveGame\0"), sub(b"NPDT", &[0u8; 8])];
        s.extend(items);
        s.push(sub(b"WIDX", &[1, 0, 0, 0, 0, 0, 0, 0]));
        v.extend(rec(b"NPCC", s));
        v
    }

    /// The counts of an item in the player's two lists.
    fn counts(d: &[u8], id: &str) -> [Option<i32>; 2] {
        [player(d), carrier(d)].map(|r| {
            let at = item_ids(d, &r?.1).into_iter().find(|i| i.0 == id)?.1;
            Some(i32::from_le_bytes(d[at..at + 4].try_into().unwrap()))
        })
    }

    #[test]
    fn the_inventory_is_the_one_the_game_goes_by() {
        // A new character: only some of it is in the other record.
        let d = with_carrier(vec![
            sub(b"NPCO", &item("Gold_001", 87)),
            sub(b"NPCO", &item("pick_apprentice_01", 2)),
            sub(b"XIDX", &[0u8; 4]),
            sub(b"XHLT", &[15, 0, 0, 0]),
        ]);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Character/Gold"), Some(&serde_json::json!(87)));
        assert!(doc.view.pointer("/Inventory/Tools/Petty Soul Gem").is_none());
        let pick = doc.editable.keys().find(|k| k.starts_with("/Inventory/")).unwrap().clone();
        assert!(doc.set(&pick, serde_json::json!(0)).is_err(), "one of them has its own condition");
        doc.set(&pick, serde_json::json!(5)).unwrap();
        doc.set("/Character/Gold", serde_json::json!(1000)).unwrap();
        doc.set("/Add items/Ingredients/Ash Yam", serde_json::json!(12)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        assert_eq!(out.len(), d.len() + 44);
        assert_eq!(counts(&out, "gold_001"), [Some(1000); 2]);
        assert_eq!(counts(&out, "pick_apprentice_01"), [None, Some(5)]);
        // The new item comes after the details of the last one and before what is worn.
        let tags: Vec<_> = carrier(&out).unwrap().1.iter().map(|x| x.0).collect();
        assert_eq!(tags[2..], [*b"NPCO", *b"NPCO", *b"XIDX", *b"XHLT", *b"NPCO", *b"WIDX"]);
        assert_eq!(player(&out).unwrap().1.len(), player(&d).unwrap().1.len());
        // Later on both have the same items.
        let d = with_carrier(vec![sub(b"NPCO", &item("Gold_001", 504)), sub(b"NPCO", &item("misc_soulgem_petty", 3))]);
        let mut doc = parse(&d).unwrap();
        doc.set("/Inventory/Tools/Petty Soul Gem", serde_json::json!(8)).unwrap();
        doc.set("/Add items/Ingredients/Ash Yam", serde_json::json!(12)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() + 2 * 44);
        assert_eq!(counts(&out, "misc_soulgem_petty"), [Some(8); 2]);
        let ids = |s: &[_]| item_ids(&out, s).into_iter().map(|i| i.0).collect::<Vec<_>>();
        assert_eq!(ids(&player(&out).unwrap().1), ids(&carrier(&out).unwrap().1));
        crate::edit_fuzz::edits_hold("with a carrier", &d, 30);
    }

    #[test]
    fn ids_without_a_name_read_as_words() {
        assert_eq!(plain_name("bk_guide_to_vivec"), ("Guide To Vivec".into(), "Books and scrolls"));
        assert_eq!(plain_name("sc_"), ("sc_".into(), "Books and scrolls"));
        assert_eq!(plain_name("misc_com_bottle_08"), ("Bottle".into(), "Misc"));
        assert_eq!(plain_name("\u{44f}bc"), ("\u{42f}bc".into(), "Other"));
    }

    #[test]
    fn the_tables_are_well_formed() {
        const SECTIONS: [&str; 8] = ["Weapons", "Armor and clothing", "Potions", "Ingredients", "Books and scrolls", "Tools", "Misc", "Keys"];
        assert!(items().values().all(|i| i.id.len() < 32 && i.id.is_ascii() && SECTIONS.contains(&i.section) && matches!(i.from, "" | "t" | "b")));
        assert!(spells().iter().all(|s| s.0.len() < 32 && s.0.is_ascii()));
    }

    #[test]
    fn refuses_plugins_and_junk() {
        let esp = rec(b"TES3", vec![sub(b"HEDR", &[0u8; 300])]);
        assert!(parse(&esp).is_err());
        assert!(parse(b"nothing here").is_err());
    }

    /// Research aid: SAVE_EDITOR_MW = a Morrowind `.ess`; edits are written to SAVE_EDITOR_MW_OUT.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_MW").unwrap()).unwrap();
        let mut doc = parse(&d).unwrap();
        println!("{}", serde_json::to_string_pretty(&doc.view["Character"]).unwrap());
        let unchanged = doc.to_bytes().unwrap();
        assert_eq!(unchanged, d, "an unedited save is written back byte for byte");
        doc.set("/Character/Gold", serde_json::json!(777_777)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view.pointer("/Character/Gold"), Some(&serde_json::json!(777_777)));
        for k in ["Inventory", "Spells", "Factions"] {
            println!("{k}: {}", serde_json::to_string(&doc.view[k]).unwrap());
        }
        let adds: Vec<String> = doc.editable.keys().filter(|k| k.starts_with("/Add items/")).step_by(29).cloned().collect();
        for k in &adds {
            doc.set(k, serde_json::json!(7)).unwrap();
        }
        let learn: Vec<String> = doc.editable.keys().filter(|k| k.starts_with("/Spells/")).step_by(9).cloned().collect();
        for k in &learn {
            doc.set(k, serde_json::json!(true)).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        let ids = |s: &[_]| item_ids(&d, s).into_iter().map(|i| i.0).collect::<Vec<_>>();
        let lists = if ids(&player(&d).unwrap().1) == ids(&carrier(&d).unwrap().1) { 2 } else { 1 };
        assert_eq!(out.len(), d.len() + adds.len() * 44 * lists + learn.len() * 40);
        let back = parse(&out).unwrap();
        assert!(doc.agrees_with(&back));
        println!("{} items and {} spells added", adds.len(), learn.len());
        if let Ok(p) = std::env::var("SAVE_EDITOR_MW_OUT") {
            std::fs::write(p, out).unwrap();
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
