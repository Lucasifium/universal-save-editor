//! Danganronpa: Trigger Happy Havoc and Danganronpa V3: Killing Harmony.
//!
//! The first game keeps all its saves in `savedata.vfs`: entries of a name and its data, each with
//! its length before it, up to `EF BE AD DE`. `data0000.bin` is the first slot: 0x2E4 bytes of
//! text for the menu, then the save itself, which is also all there is in a `data0000.bin` of the
//! PlayStation Vita. It has two parts that each start with the same four bytes and end with
//! the sum of their bytes.
//!
//! V3 has a file of one size for each slot, without a checksum. Two copies of the level and the
//! experience it takes have to agree.
//!
//! The places are the ones of dr1-save-bridge, dr1-vita-converter, DR1 Coin Editor and V3SaveManager.

use super::bytes::{i32_at, put32, size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const FIRST: &str = "Danganronpa: Trigger Happy Havoc save";
pub const V3: &str = "Danganronpa V3: Killing Harmony save";
const MAGIC: &[u8] = &[0x64, 0x95, 0xAE, 0x16];
const FOOTER: &[u8] = &[0xEF, 0xBE, 0xAD, 0xDE];
/// The menu's text before each save on PC: the game, the chapter, what was reached and when.
const MENU: usize = 0x2E4;
const SAVE: usize = 0x3A9B0;
const BODY: usize = 0x3C;
/// The most the games let you carry.
const MOST_COINS: i64 = 999;

const V3_NAME: &[u8] = b"Danganronpa V3: Killing Harmony\0";
const V3_SIZE: usize = 0x443E8;
const V3_LEVEL: usize = 0x2984;
const V3_EXPERIENCE: usize = 0x2988;
const V3_LEVEL_AGAIN: usize = 0x2994;
/// The most in a public save.
const MOST_CASINO: i64 = 99_332_585;
const TOP_LEVEL: i32 = 99;

fn sum(d: &[u8]) -> u32 {
    d.iter().fold(0, |a, x| a.wrapping_add(u32::from(*x)))
}

/// Where the two parts of a save start and end, each followed by its sum.
const PARTS: [(usize, usize); 2] = [(0, 0x38), (BODY, SAVE - 4)];

/// Whether a save with right sums starts at `at`.
fn save_at(d: &[u8], at: usize) -> bool {
    d.get(at..).and_then(|s| s.get(..SAVE)).is_some_and(|s| PARTS.iter().all(|&(from, to)| s[from..].starts_with(MAGIC) && u32_at(s, to) == Some(sum(&s[from..to]))))
}

/// The number of each slot and where its save starts, or `None` if the file is anything else.
fn slots(d: &[u8]) -> Option<Vec<(usize, usize)>> {
    if d.len() == SAVE {
        return save_at(d, 0).then(|| vec![(1, 0)]);
    }
    let mut found = Vec::new();
    let mut at = 0;
    while d.get(at..at + 4)? != FOOTER {
        let name_len = size_at(d, at)?;
        let name = std::str::from_utf8(d.get(at + 4..)?.get(..name_len)?).ok()?;
        let start = at + 4 + name_len + 4;
        at = start.checked_add(size_at(d, start - 4)?)?;
        if let Some(number) = name.strip_prefix("data").and_then(|n| n.strip_suffix(".bin")) {
            if at - start != MENU + SAVE || !save_at(d, start + MENU) {
                return None;
            }
            found.push((number.parse::<usize>().ok()?.checked_add(1)?, start + MENU));
        } else if !name.starts_with("icon") {
            return None;
        }
    }
    (at + 4 == d.len() && !found.is_empty()).then_some(found)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SAVE && d.starts_with(MAGIC) || d.get(4..8) == Some(b"data") && d.ends_with(FOOTER)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let slots = slots(d).ok_or("Not a Danganronpa save, or a damaged one.")?;
    let mut b = Builder::new(d);
    for (number, at) in slots {
        let slot = &format!("Slot {number}");
        if at >= MENU {
            let label = &d[at - MENU + 0x40..][..0x80];
            let label = label.split(|x| *x == 0).next().unwrap_or_default();
            b.info(&["Slots", slot, "Chapter"], String::from_utf8_lossy(label).into_owned());
        }
        b.ranged(&["Slots", slot, tx("Monocoins")], at + BODY + 0x170, Kind::U16, 0, MOST_COINS);
        b.info(&["Slots", slot, "Times saved"], u32_at(d, at + 0x1C).unwrap_or_default());
    }
    Ok(b.finish(FIRST, Checksum::Custom(|d| {
        // The slots are where they were, so they are found by their first bytes.
        for at in saves(d) {
            for (from, to) in PARTS {
                let sum = sum(&d[at + from..at + to]);
                put32(d, at + to, sum);
            }
        }
    })))
}

/// Where every save starts in a file that `slots` could read.
fn saves(d: &[u8]) -> Vec<usize> {
    if d.len() == SAVE {
        return vec![0];
    }
    let (mut found, mut at) = (Vec::new(), 0);
    while let (Some(name), true) = (size_at(d, at), d.get(at..at + 4) != Some(FOOTER)) {
        let start = at + 8 + name;
        let Some(size) = size_at(d, start - 4) else { break };
        if d[at + 4..].starts_with(b"data") && size == MENU + SAVE {
            found.push(start + MENU);
        }
        at = start + size;
    }
    found
}

pub fn looks_v3(d: &[u8]) -> bool {
    d.len() == V3_SIZE && d.starts_with(V3_NAME)
}

/// The experience a level takes.
fn experience(level: i32) -> i32 {
    match level {
        ..=1 => 0,
        2..=6 => (level - 1) * 500,
        7..=50 => (level - 6) * 1000 + 2500,
        51..=75 => (level - 50) * 2000 + 46_500,
        _ => (level - 75) * 3000 + 96_500,
    }
}

pub fn parse_v3(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_v3(d) {
        return Err("Not a Danganronpa V3 save.".into());
    }
    let mut b = Builder::new(d);
    let label = d[0x80..0x100].split(|x| *x == 0).next().unwrap_or_default();
    b.info(&["Chapter"], String::from_utf8_lossy(label).into_owned());
    b.ranged(&["Monocoins"], 0x590, Kind::U16, 0, MOST_COINS);
    b.ranged(&["Casino coins"], 0xB458, Kind::I32, 0, MOST_CASINO);
    b.ranged(&["Level"], V3_LEVEL, Kind::I32, 1, TOP_LEVEL.into());
    if let Some(xp) = i32_at(d, V3_EXPERIENCE) {
        b.info(&["Experience"], xp);
    }
    Ok(b.finish(V3, Checksum::Against(|d, before| {
        let Some(level) = i32_at(d, V3_LEVEL).filter(|l| i32_at(before, V3_LEVEL) != Some(*l)) else { return };
        // The experience moves to where the new level starts.
        put32(d, V3_EXPERIENCE, experience(level) as u32);
        d[V3_LEVEL_AGAIN..V3_LEVEL_AGAIN + 2].copy_from_slice(&(level as u16).to_le_bytes());
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::u16_at;
    use crate::fmt::parse_binary;
    use serde_json::{json, Value};

    fn save(coins: u16) -> Vec<u8> {
        let mut d = vec![0; SAVE];
        d[..4].copy_from_slice(MAGIC);
        d[BODY..BODY + 4].copy_from_slice(MAGIC);
        d[0x1C] = 63;
        d[BODY + 0x170..BODY + 0x172].copy_from_slice(&coins.to_le_bytes());
        for (from, to) in PARTS {
            let sum = sum(&d[from..to]);
            put32(&mut d, to, sum);
        }
        d
    }

    fn vfs() -> Vec<u8> {
        let mut out = Vec::new();
        let mut menu = vec![0; MENU];
        menu[0x40..0x4C].copy_from_slice(b"Epilogue END");
        menu[0x2E0..].copy_from_slice(&(SAVE as u32).to_le_bytes());
        let entries = [("data0000.bin", [menu.clone(), save(200)].concat()), ("data0004.bin", [menu, save(6)].concat()), ("icon0004.png", vec![1; 30])];
        for (name, data) in entries {
            out.extend((name.len() as u32).to_le_bytes());
            out.extend(name.bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend(data);
        }
        out.extend(FOOTER);
        out
    }

    #[test]
    fn every_slot_has_its_coins() {
        let raw = vfs();
        let mut doc = parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, FIRST);
        assert_eq!(doc.view["Slots"], json!({"Slot 1": {"Chapter": "Epilogue END", "Monocoins": 200, "Times saved": 63}, "Slot 5": {"Chapter": "Epilogue END", "Monocoins": 6, "Times saved": 63}}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert!(doc.set("/Slots/Slot 5/Monocoins", Value::from(1000)).is_err());
        doc.set("/Slots/Slot 5/Monocoins", Value::from(999)).unwrap();
        let back = parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["Slots"]["Slot 5"]["Monocoins"], 999);
        crate::edit_fuzz::edits_hold("savedata.vfs", &raw, 5);
    }

    #[test]
    fn a_vita_save_is_one_slot_and_a_damaged_one_is_refused() {
        let mut raw = save(200);
        assert_eq!(parse_binary(&raw).unwrap().view["Slots"]["Slot 1"]["Monocoins"], 200);
        raw[0x1000] ^= 1;
        assert!(parse(&raw).is_err());
        let raw = vfs();
        assert!((0..raw.len()).step_by(9973).all(|n| parse(&raw[..n]).is_err()));
    }

    #[test]
    fn a_new_level_brings_its_experience() {
        let mut raw = vec![0; V3_SIZE];
        raw[..V3_NAME.len()].copy_from_slice(V3_NAME);
        raw[0x590] = 24;
        put32(&mut raw, V3_LEVEL, 75);
        put32(&mut raw, V3_EXPERIENCE, 97_773);
        raw[V3_LEVEL_AGAIN] = 75;
        let mut doc = parse_binary(&raw).unwrap();
        assert_eq!((&doc.kind_name[..], &doc.view["Monocoins"], &doc.view["Experience"]), (V3, &json!(24), &json!(97_773)));
        doc.set("/Monocoins", json!(999)).unwrap();
        assert_eq!(i32_at(&doc.to_bytes().unwrap(), V3_EXPERIENCE), Some(97_773));
        doc.set("/Level", json!(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((i32_at(&out, V3_EXPERIENCE), u16_at(&out, V3_LEVEL_AGAIN)), (Some(168_500), Some(99)));
        crate::edit_fuzz::edits_hold("SAVE-DATA00.dat", &raw, 20);
    }

    #[test]
    fn levels_take_the_experience_of_the_games_table() {
        let levels = [(1, 0), (2, 500), (6, 2500), (7, 3500), (50, 46_500), (51, 48_500), (75, 96_500), (76, 99_500), (99, 168_500)];
        assert!(levels.iter().all(|&(l, x)| experience(l) == x));
    }
}
