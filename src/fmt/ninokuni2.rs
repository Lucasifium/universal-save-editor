//! Ni no Kuni II: Revenant Kingdom saves on PC (`data.bin` in `USERDATA00`..`USERDATA31` and
//! `AUTOSAVE`).
//!
//! A save is a run of sections, each `u16 0xFFEE, u16 class | version << 12, u32 size, the
//! payload, u16 0xEFFF, u16 the class word again`. A payload is a run of records, each
//! `u32 CRC-32 of the field's name, u24 length, u8 kind`: a value of that many bytes (0), the
//! start (1) and end (2) of a structure, or an array of that many structures (3), each of them
//! closed by a record of kind 4. Nothing is packed, encrypted or checksummed.
//!
//! The consumables are 555 fixed places (500 in saves from before the expansions). One is in use when its handle isn't 0, and the handle
//! follows from the place's number, so an item is added by filling in a free place, as the
//! game does.

use super::bytes::{u16_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use super::ninokuni2_names::GROUPS;
use crate::tree::TreeDoc;
use serde_json::Value;
use std::collections::HashMap;

pub const KIND: &str = "Ni no Kuni II save";

/// The most of one item the game holds.
const MOST: i64 = 999;

fn crc(name: &str) -> u32 {
    super::crc32(name.as_bytes())
}

/// One field: a value at `at`, or the structures inside it.
struct Rec {
    id: u32,
    at: usize,
    len: usize,
    inside: Vec<Vec<Rec>>,
}

/// Reads records up to `end`, or to the one that closes the structure they are in.
fn records(d: &[u8], at: &mut usize, end: usize, depth: usize) -> Option<Vec<Rec>> {
    let mut out = vec![];
    while *at < end {
        let (id, word) = (u32_at(d, *at)?, u32_at(d, *at + 4)?);
        let (len, kind) = ((word & 0xFF_FFFF) as usize, word >> 24);
        *at += 8;
        let mut inside = vec![];
        let start = *at;
        match kind {
            0 => *at = at.checked_add(len).filter(|a| *a <= end)?,
            1 | 3 if depth > 0 => {
                for _ in 0..if kind == 1 { 1 } else { len } {
                    if *at >= end {
                        return None;
                    }
                    inside.push(records(d, at, end, depth - 1)?);
                }
            }
            2 | 4 => return Some(out),
            _ => return None,
        }
        out.push(Rec { id, at: start, len, inside });
    }
    Some(out)
}

/// The payload of the section with this class number.
fn section(d: &[u8], class: u16) -> Option<Vec<Rec>> {
    let mut at = 0;
    loop {
        if u16_at(d, at)? != 0xFFEE {
            return None;
        }
        let end = (at + 8).checked_add(u32_at(d, at + 4)? as usize)?;
        if u16_at(d, end)? != 0xEFFF {
            return None;
        }
        if u16_at(d, at + 2)? & 0xFFF == class {
            return records(d, &mut (at + 8), end, 8);
        }
        at = end + 4;
    }
}

fn find<'a>(recs: &'a [Rec], name: &str) -> Option<&'a Rec> {
    let id = crc(name);
    recs.iter().find(|r| r.id == id)
}

/// Where a value of `len` bytes is kept.
fn place(recs: &[Rec], id: u32, len: usize) -> Option<usize> {
    recs.iter().find(|r| r.id == id && r.len == len && r.inside.is_empty()).map(|r| r.at)
}

/// Where one consumable's handle, item code, "new" mark and count are.
#[derive(Clone, Copy)]
struct Slot {
    handle: usize,
    item: usize,
    new: usize,
    count: usize,
}

fn slots(d: &[u8]) -> Option<Vec<Slot>> {
    let ids = ["handle", "item_id_crc", "is_new", "stock_num"].map(crc);
    let bag = section(d, 4)?;
    find(&bag, "invCosume")?
        .inside
        .iter()
        .map(|e| Some(Slot { handle: place(e, ids[0], 4)?, item: place(e, ids[1], 4)?, new: place(e, ids[2], 1)?, count: place(e, ids[3], 2)? }))
        .collect()
}

/// The place each item has or would be put in. Items that aren't held take the free places in
/// the order of the lists, so reading and saving agree on them.
fn places(d: &[u8], slots: &[Slot]) -> HashMap<u32, usize> {
    let mut held = HashMap::new();
    let mut free = vec![];
    for (i, s) in slots.iter().enumerate() {
        match (u32_at(d, s.handle), u32_at(d, s.item)) {
            (Some(0), _) => free.push(i),
            (_, Some(item)) => {
                held.entry(item).or_insert(i);
            }
            _ => {}
        }
    }
    let mut free = free.into_iter();
    for item in GROUPS.iter().flat_map(|(_, codes, _)| *codes).map(|c| crc(c)) {
        if let std::collections::hash_map::Entry::Vacant(e) = held.entry(item) {
            match free.next() {
                Some(i) => e.insert(i),
                None => break,
            };
        }
    }
    held
}

/// Fills in the places that got their first item, and clears those that were emptied.
fn settle(d: &mut Vec<u8>, touched: &[usize]) {
    let Some(slots) = slots(d) else { return };
    let places = places(d, &slots);
    for (item, i) in places {
        let s = slots[i];
        if !touched.contains(&s.count) {
            continue;
        }
        let held = u32_at(d, s.handle) != Some(0);
        let (handle, item, new) = match (u16_at(d, s.count), held) {
            (Some(0), _) => (0, 0, 0),
            (_, true) => continue,
            _ => ((i as u32 + 1) << 16 | i as u32, item, 1),
        };
        d[s.handle..s.handle + 4].copy_from_slice(&handle.to_le_bytes());
        d[s.item..s.item + 4].copy_from_slice(&item.to_le_bytes());
        d[s.new] = new;
    }
}

/// Other games of the same studio write sections with an `m_Permanent` of their own, so the bag
/// with its places for consumables must be there too.
pub fn looks(d: &[u8]) -> bool {
    slots(d).is_some() && d.starts_with(&[0xEE, 0xFF, 0x01, 0x10]) && u32_at(d, 8) == Some(crc("m_Permanent")) && section(d, 1).is_some()
}

/// The playable characters, by the code the save names them with.
const PARTY: [(&str, &str); 4] = [("para_cp00010", "Evan"), ("para_cp00020", "Roland"), ("para_cp00030", "Tani"), ("para_cp00060", "Batu")];

/// The other two by the weapons only they carry together: (melee, ranged, name).
const BY_WEAPONS: [(&str, &str, &str); 2] = [("ewl", "ewr", "Leander"), ("ewh", "ewg", "Bracken")];

/// The codes of the weapons equipped by the character `c`.
fn weapons(d: &[u8], c: &[Rec], gear: &HashMap<u32, u32>, codes: &HashMap<u32, String>) -> Option<[String; 2]> {
    let at = place(c, 0xA639_4C59, 24)?;
    let code = |i: usize| codes.get(gear.get(&u32_at(d, at + 4 * i)?)?).cloned();
    Some([code(0)?, code(1)?])
}

fn party(b: &mut Builder, d: &[u8]) -> Option<()> {
    let data = section(d, 5)?;
    let players = find(&find(&data, "m_Permanent")?.inside.first()?, "m_stPlayer")?;
    let names: HashMap<u32, &str> = PARTY.iter().map(|(c, n)| (crc(c), *n)).collect();
    let bag = section(d, 4)?;
    let ids = ["handle", "item_id_crc"].map(crc);
    let gear: HashMap<u32, u32> = find(&bag, "invEquip")
        .iter()
        .flat_map(|r| &r.inside)
        .filter_map(|e| Some((u32_at(d, place(e, ids[0], 4)?)?, u32_at(d, place(e, ids[1], 4)?)?)))
        .filter(|(h, _)| *h != 0)
        .collect();
    let codes: HashMap<u32, String> = ["ewl", "ewr", "ewh", "ewg"].iter().flat_map(|k| (1..=300).map(move |n| format!("{k}{:04}", n * 10))).map(|c| (crc(&c), c)).collect();
    for p in &players.inside {
        let Some(c) = find(p, "m_Permanent").and_then(|r| r.inside.first()) else { continue };
        let Some(id) = place(c, 0xBA16_2C11, 4).and_then(|at| u32_at(d, at)).filter(|id| *id != 0) else { continue };
        let name = names.get(&id).copied().or_else(|| {
            let w = weapons(d, c, &gear, &codes)?;
            BY_WEAPONS.iter().find(|(m, r, _)| w[0].starts_with(m) && w[1].starts_with(r)).map(|(_, _, n)| *n)
        });
        let Some(name) = name else { continue };
        if let Some(level) = place(c, 0x3771_73B1, 4).and_then(|at| u32_at(d, at)) {
            b.info(&["Party", name, "Level"], level);
        }
        for (label, id, top) in [("Experience", 0xAF04_7AD9, 9_999_999), ("HP", 0xBA7E_1380, 9999), ("MP", 0xC709_E7C5, 500)] {
            if let Some(at) = place(c, id, 4) {
                b.ranged(&["Party", name, label], at, Kind::I32, 0, top);
            }
        }
    }
    Some(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || crate::i18n::tr("This Ni no Kuni II save is cut short or damaged.").to_string();
    if !looks(d) {
        return Err(bad());
    }
    let mut b = Builder::new(d);
    let play = section(d, 1).ok_or_else(bad)?;
    let play = find(&play, "m_Permanent").and_then(|r| r.inside.first()).ok_or_else(bad)?;
    let at = |name: &str, len| place(play, crc(name), len);
    for (label, name, top) in [
        ("Guilders", "money", 99_999_999),
        ("Kingsguilders", "m_kingdom_point", 99_999_999),
        ("Tokens", "m_tsubakuro_point", 999_999),
        ("Play time (seconds)", "m_play_time", 3_599_999),
        ("Enemies defeated", "m_killEnemyNum", 9_999_999),
        ("Total damage dealt", "m_allDamage", i32::MAX.into()),
        ("Highest damage in one hit", "m_maxOneDamage", 9_999_999),
        ("Skills used", "m_runSkillNum", 9_999_999),
        ("Jumps", "m_jumpNum", 9_999_999),
        ("Meals cooked", "m_cookNum", 9_999_999),
        ("Weapons made", "m_createWeaponNum", 9_999_999),
        ("Weapon upgrades", "m_updateWeaponNum", 9_999_999),
        ("Spell upgrades", "m_updateMagicNum", 9_999_999),
        ("Skirmishes won", "m_clearArmyMissionNum", 9_999_999),
        ("Dreamers' Mazes cleared", "m_clearInfiniteLabyrinthNum", 9_999_999),
    ] {
        if let Some(at) = at(name, 4) {
            b.ranged(&["Save", label], at, Kind::U32, 0, top);
        }
    }
    if let Some(at) = at("m_clearSubQstNum", 2) {
        b.ranged(&["Save", "Side quests finished"], at, Kind::U16, 0, 999);
    }
    if let Some(at) = at("m_GameDifficulty", 1) {
        b.named(&["Save", "Difficulty"], at, Kind::U8, &["Normal", "Hard", "Expert"]);
    }
    let date: Option<Vec<u32>> = ["m_save_month", "m_save_day", "m_save_hour", "m_save_minute"].iter().map(|n| Some(u32::from(d[at(n, 1)?]))).collect();
    if let (Some(year), Some(t)) = (at("m_save_year", 2).and_then(|at| u16_at(d, at)), date) {
        b.info(&["Save", "Saved on"], format!("{year}-{:02}-{:02} {:02}:{:02}", t[0], t[1], t[2], t[3]));
    }
    party(&mut b, d);
    if let Some(slots) = slots(d) {
        let places = places(d, &slots);
        for (group, codes, names) in GROUPS {
            for (code, name) in codes.iter().zip(names) {
                if let Some(i) = places.get(&crc(code)) {
                    b.ranged(&["Items", group, name], slots[*i].count, Kind::U16, 0, MOST);
                }
            }
        }
    }
    b.agree_by(same_items);
    Ok(b.finish(KIND, Checksum::Touched(settle)))
}

/// A place that was emptied can hold an item the full bag had no room to list, so one that isn't
/// carried may be in only one of the two.
fn same_items(edited: &Value, read: &Value) -> bool {
    let carried = |v: &Value| {
        let mut v = v.clone();
        for group in v.get_mut("Items").and_then(Value::as_object_mut).into_iter().flat_map(|m| m.values_mut()).filter_map(Value::as_object_mut) {
            group.retain(|_, n| *n != 0);
        }
        if let Some(items) = v.get_mut("Items").and_then(Value::as_object_mut) {
            items.retain(|_, g| g.as_object().is_some_and(|g| !g.is_empty()));
        }
        v
    };
    carried(edited) == carried(read)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(out: &mut Vec<u8>, name: &str, kind: u8, len: usize, body: &[u8]) {
        out.extend(crc(name).to_le_bytes());
        out.extend(&(len as u32).to_le_bytes()[..3]);
        out.push(kind);
        out.extend(body);
    }

    fn sect(class: u16, payload: &[u8]) -> Vec<u8> {
        let word = (class | 0x1000).to_le_bytes();
        let mut out = vec![0xEE, 0xFF, word[0], word[1]];
        out.extend((payload.len() as u32).to_le_bytes());
        out.extend(payload);
        out.extend([0xFF, 0xEF, word[0], word[1]]);
        out
    }

    /// A save with thirty consumable places, the first holding 5 Soreaways.
    fn sample() -> Vec<u8> {
        let mut play = vec![];
        rec(&mut play, "m_Permanent", 1, 0, &[]);
        rec(&mut play, "money", 0, 4, &1234u32.to_le_bytes());
        rec(&mut play, "m_GameDifficulty", 0, 1, &[1]);
        rec(&mut play, "m_Permanent", 2, 0, &[]);
        let mut bag = vec![];
        rec(&mut bag, "invCosume", 3, 30, &[]);
        for i in 0..30 {
            let (handle, item, n) = if i == 0 { (0x1_0000u32, crc("ihh0010"), 5u16) } else { (0, 0, 0) };
            rec(&mut bag, "handle", 0, 4, &handle.to_le_bytes());
            rec(&mut bag, "item_id_crc", 0, 4, &item.to_le_bytes());
            rec(&mut bag, "is_new", 0, 1, &[0]);
            rec(&mut bag, "stock_num", 0, 2, &n.to_le_bytes());
            rec(&mut bag, "invCosume", 4, 30, &[]);
        }
        [sect(1, &play), sect(4, &bag)].concat()
    }

    #[test]
    fn a_file_without_the_bag_is_refused() {
        let mut other = vec![];
        rec(&mut other, "m_Permanent", 1, 0, &[]);
        rec(&mut other, "money", 0, 4, &1234u32.to_le_bytes());
        rec(&mut other, "m_Permanent", 2, 0, &[]);
        assert!(!looks(&sect(1, &other)));
        assert!(!looks(&[sect(1, &other), sect(4, &other)].concat()));
    }

    #[test]
    fn items_are_added_and_taken_out() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Difficulty"), Some(&Value::from("Hard")));
        assert_eq!(doc.view.pointer("/Items/Remedies/Soreaway"), Some(&Value::from(5)));
        doc.set("/Save/Guilders", Value::from(50_000)).unwrap();
        doc.set("/Items/Remedies/Three-Leafed Soreaway", Value::from(7)).unwrap();
        doc.set("/Items/Remedies/Soreaway", Value::from(0)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let s = slots(&out).unwrap();
        assert_eq!((u32_at(&out, s[0].handle), u32_at(&out, s[0].item)), (Some(0), Some(0)));
        let i = s.iter().position(|s| u32_at(&out, s.item) == Some(crc("ihh0020"))).unwrap();
        assert_eq!(u32_at(&out, s[i].handle), Some((i as u32 + 1) << 16 | i as u32));
        assert_eq!(s.iter().filter(|s| u32_at(&out, s.handle) != Some(0)).count(), 1);
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Items/Remedies/Three-Leafed Soreaway"), Some(&Value::from(7)));
        assert_eq!(again.view.pointer("/Items/Remedies/Soreaway"), Some(&Value::from(0)));
        assert_eq!(again.view.pointer("/Save/Guilders"), Some(&Value::from(50_000)));
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        for i in 0..d.len() {
            let mut bad = d.clone();
            bad[i] ^= 0xFF;
            let _ = parse(&bad).and_then(|doc| doc.to_bytes());
        }
        assert!(parse(b"\xEE\xFF\x01\x10").is_err());
    }

    /// `NNK2_SAVES=path|path cargo test --lib nnk2_real_saves -- --ignored`
    #[test]
    #[ignore]
    fn nnk2_real_saves() {
        for path in std::env::var("NNK2_SAVES").unwrap().split('|') {
            let d = std::fs::read(path).unwrap();
            let mut doc = parse(&d).unwrap();
            assert!(doc.to_bytes().unwrap() == d, "{path}");
            println!("{path}\n{}\n{}", doc.view["Save"], doc.view["Party"]);
            let all: Vec<String> = doc.editable.keys().filter(|k| k.starts_with("/Items/")).cloned().collect();
            for p in &all {
                doc.set(p, Value::from(999)).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert!(all.len() >= 500 && all.iter().all(|p| again.view.pointer(p) == Some(&Value::from(999))));
            for s in slots(&out).unwrap() {
                let (h, i) = (u32_at(&out, s.handle).unwrap(), u32_at(&out, s.item).unwrap());
                assert_eq!(h == 0, i == 0);
            }
            assert_eq!(again.to_bytes().unwrap(), out);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }

    #[test]
    fn items_not_carried_may_differ() {
        let view = |n: i64| serde_json::json!({"Items": {"Ore": {"Prism": n}, "Other": {"Pebble": 4}}});
        let none = serde_json::json!({"Items": {"Other": {"Pebble": 4}}});
        assert!(same_items(&view(0), &none) && !same_items(&view(1), &none));
    }
}
