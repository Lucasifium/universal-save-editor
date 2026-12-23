//! Fire Emblem: Path of Radiance (GameCube `.gci`). The file holds blocks of 0x4000 bytes with a
//! CRC-32 each, and the game writes a slot to a fresh block every time, so a slot is the block
//! with the highest save count. Layout and names after RyudoSynbios/game-tools-collection (MIT;
//! see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::tx;
use crate::tree::{ItemFirst, TreeDoc};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Fire Emblem: Path of Radiance (GameCube) save";
static DATA: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/fe9.tsv"));
const EMPTY: &str = "Empty";

const FIRST: usize = 0x2080;
const BLOCK: usize = 0x4000;
/// Blocks that hold a slot; a suspended chapter has two bigger ones behind them.
const BLOCKS: usize = 6;
const SUSPENDED: [usize; 2] = [0x1A080, 0x20080];
const PARTY: usize = 0x2B8;
const PERSON: usize = 0x8F;
const PLACES: usize = 0x9F;
const CONVOY: usize = 200;
/// Empty convoy places offered to put something in.
const SPARE: usize = 10;
const MOST: i64 = 9_999_999;
const LAST_LEVEL: u8 = 20;
const WEAPONS: [&str; 8] = ["Sword", "Lance", "Axe", "Bow", "Fire", "Thunder", "Wind", "Staff"];
/// Experience for rank S.
const RANK_S: i64 = 251;
const GAINS: [(&str, usize); 10] =
    [("HP", 0x1A), ("Strength", 0x1B), ("Magic", 0x1C), ("Skill", 0x1D), ("Speed", 0x1E), ("Luck", 0x1F), ("Defense", 0x20), ("Resistance", 0x21), ("Constitution", 0x18), ("Movement", 0x19)];

struct Tables {
    chapters: HashMap<usize, &'static str>,
    people: HashMap<usize, &'static str>,
    classes: HashMap<usize, &'static str>,
    items: HashMap<usize, &'static str>,
    weapons: Choices,
    others: Choices,
    all: Choices,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let rows = |k: &'static str| DATA.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(move |c| c[0] == k);
        let names = |k| rows(k).filter_map(|c| Some((c[1].parse().ok()?, c[2]))).collect();
        // Claws, beaks and breath belong to the laguz, and ballistas to the map.
        let menu = |kinds: std::ops::Range<u8>| {
            let list = rows("I").filter(|c| !c[2].contains("Ballista") && c[2] != "Onager" && c[3] != "9");
            let list = list.filter(|c| c[3].parse().is_ok_and(|k| kinds.contains(&k))).map(|c| (c[2].to_string(), c[1].parse().unwrap_or(0)));
            Choices::new(&std::iter::once((EMPTY.to_string(), 0)).chain(list).collect::<Vec<_>>())
        };
        Tables { chapters: names("H"), people: names("C"), classes: names("K"), items: names("I"), weapons: menu(0..9), others: menu(10..12), all: menu(0..12) }
    })
}

fn u16_at(d: &[u8], at: usize) -> usize {
    d.get(at..at + 2).map_or(0, |b| usize::from(b[0]) << 8 | usize::from(b[1]))
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// The save count of the block at `at`, if one is there in full.
fn block(d: &[u8], at: usize) -> Option<(u32, usize)> {
    let size = u32_at(d, at + 12) as usize;
    let ok = matches!(d.get(at..at + 3), Some(b"FE8"));
    (ok && matches!(size, 0x4000 | 0x6000) && at - 0x40 + size <= d.len()).then(|| (u32_at(d, at + 8), size))
}

fn sum(d: &[u8], at: usize, size: usize) -> u32 {
    super::borderlands::crc32(&d[at + 0x30..at - 0x40 + size])
}

/// Where the newest block of every slot in use starts.
fn slots(d: &[u8]) -> Vec<(usize, usize)> {
    let mut newest: [Option<(u32, usize)>; 5] = [None; 5];
    for at in (0..BLOCKS).map(|i| FIRST + i * BLOCK) {
        let Some((count, _)) = block(d, at) else { continue };
        let Some(slot) = newest.get_mut(usize::from(d[at + 0x22])) else { continue };
        if slot.is_none_or(|(c, _)| count > c) {
            *slot = Some((count, at));
        }
    }
    // Deleting a slot writes one more block, marked 1.
    newest.iter().enumerate().filter_map(|(i, s)| Some((i, s.as_ref()?.1))).filter(|&(_, at)| d[at + 0x20] != 1).collect()
}

fn seal(d: &mut Vec<u8>, touched: &[usize]) {
    for at in (0..BLOCKS).map(|i| FIRST + i * BLOCK) {
        if let Some((_, size)) = block(d, at).filter(|&(_, size)| touched.iter().any(|t| (at..at - 0x40 + size).contains(t))) {
            let sum = sum(d, at, size);
            d[at + 0x10..at + 0x14].copy_from_slice(&sum.to_be_bytes());
        }
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == 0x26040 && d.starts_with(b"GFE") && &d[4..6] == b"01" && !slots(d).is_empty()
}

/// An item, how often it can still be used, and what the game keeps beside them.
fn item(b: &mut Builder, path: &[&str], uses: &str, at: usize, list: &Choices) {
    let (id, left, extra) = (u16_at(b.d, at), b.d[at + 2], b.d[at + 3]);
    let name = tables().items.get(&id).copied().unwrap_or(if id == 0 { EMPTY } else { "Unknown" });
    // The low bits name a forged weapon, which stays what it is.
    if extra & 0x3F != 0 || !list.has(id as u64) {
        b.info(path, name);
    } else {
        b.option_from(path, list, name, format!("i:{at}"));
    }
    let beside: Vec<&str> = path[..path.len() - 1].iter().copied().chain([uses]).collect();
    b.count(&beside, left.into(), i64::from(id != 0 && left != 0), i64::from(left.max(99)), format!("u:{at}"));
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let of = |k: &'static str| changes.iter().filter_map(move |(t, v)| Some((t.strip_prefix(k)?.parse::<usize>().ok()?, v)));
    for (at, name) in of("i:") {
        let id = DATA.lines().map(|l| l.split('\t').collect::<Vec<_>>()).find(|c| c[0] == "I" && c[2] == name).and_then(|c| c[1].parse::<u16>().ok()).unwrap_or(0);
        d[at..at + 2].copy_from_slice(&id.to_be_bytes());
    }
    for (at, n) in of("u:") {
        d[at + 2] = n.parse().map_err(|_| "this must be a whole number")?;
    }
    for (at, _) in of("i:").chain(of("u:")) {
        if u16_at(d, at) == 0 {
            d[at..at + 4].fill(0);
        } else {
            d[at + 2] = d[at + 2].max(1);
        }
    }
    // There is no experience to gain at the last level.
    for (at, level) in of("l:") {
        d[at] = level.parse().map_err(|_| "this must be a whole number")?;
        if d[at] == LAST_LEVEL {
            d[at + 1] = 255;
        } else if d[at + 1] == 255 {
            d[at + 1] = 0;
        }
    }
    // The checksum step hears of plain values only.
    let changed: Vec<usize> = changes.iter().filter_map(|(t, _)| t.split(':').nth(1)?.parse().ok()).collect();
    seal(d, &changed);
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Path of Radiance save".into());
    }
    let t = tables();
    let mut b = Builder::new(d);
    b.big_endian = true;
    for (n, at) in slots(d) {
        let slot = format!("Slot {}", n + 1);
        let row = |name: &'static str| ["Slots", &slot, name].map(str::to_string);
        let mut add = |name, f: &mut dyn FnMut(&mut Builder, &[&str])| {
            let p = row(name);
            f(&mut b, &[&p[0], &p[1], &p[2]]);
        };
        add("Chapter", &mut |b, p| b.info(p, t.chapters.get(&usize::from(d[at + 0x8C])).copied().unwrap_or("Unknown")));
        add("Difficulty", &mut |b, p| b.info(p, ["Normal", "Difficult", "Maniac", "Easy"].get(usize::from(d[at + 0x26])).copied().unwrap_or("Unknown")));
        add("Funds", &mut |b, p| drop(b.ranged(p, at + 0x94, Kind::U32, 0, MOST)));
        add("Bonus experience", &mut |b, p| drop(b.ranged(p, at + 0x98, Kind::U32, 0, MOST)));
        add("Fixed level-ups", &mut |b, p| drop(b.tick(p, at + 0x11B, Kind::U8, 7)));

        let mut p = at + PARTY;
        for _ in 0..PLACES {
            let who = u16_at(d, p);
            if who == 0 {
                p += 2;
                continue;
            }
            if p + PERSON > d.len() {
                break;
            }
            if let Some(name) = t.people.get(&who) {
                person(&mut b, t, &format!("{slot}: {name}"), p);
            }
            p += PERSON;
        }
        if d.get(p..p + 4) == Some(b"SOKO") {
            let at = p + 4;
            let used = (0..CONVOY).rev().find(|i| u16_at(d, at + 4 * i) != 0).map_or(0, |i| i + 1);
            for i in 0..(used + SPARE).min(CONVOY) {
                item(&mut b, &["Convoy", &format!("{slot}: {}", i + 1), "Item"], "Uses", at + 4 * i, &t.all);
            }
        }
    }
    let note = if SUSPENDED.iter().any(|&at| block(d, at).is_some() && d[at + 0x20] == 3) {
        tx("This file has a suspended chapter, which keeps its own copy. Start the chapter again to see what you changed.")
    } else {
        tx("Close the emulator first.")
    };
    let mut doc = b.finish_with(KIND, Checksum::Touched(seal), Some(post)).with_note(note);
    doc.rule(Arc::new(ItemFirst { item: |p| p.strip_suffix(" uses").map(str::to_string).or_else(|| Some(format!("{}Item", p.strip_suffix("Uses")?))), empty: EMPTY }));
    Ok(doc)
}

fn person(b: &mut Builder, t: &'static Tables, row: &str, p: usize) {
    let d = b.d;
    b.info(&["Characters", row, "Class"], t.classes.get(&u16_at(d, p + 2)).copied().unwrap_or("Unknown"));
    // Three kinds of absence are told apart; anything else can fight.
    let state = match d[p + 4] {
        5 => "Disabled",
        6 => "Defeated",
        7 => "Away",
        _ => "Available",
    };
    b.info(&["Characters", row, "Status"], state);
    let level = d[p + 9];
    b.count(&["Characters", row, "Level"], level.into(), 1, LAST_LEVEL.max(level).into(), format!("l:{}", p + 9));
    if d[p + 10] != 255 {
        b.ranged(&["Characters", row, "Experience"], p + 10, Kind::U8, 0, 99);
    }
    b.ranged(&["Characters", row, "Battles"], p + 0x62, Kind::U16, 0, 9999);
    b.ranged(&["Characters", row, "Wins"], p + 0x64, Kind::U16, 0, 9999);
    for (stat, at) in GAINS {
        // Below zero for a few who start under the average of their class.
        match d[p + at] as i8 {
            n if n < 0 => b.info(&["Stat gains", row, stat], n),
            _ => drop(b.ranged(&["Stat gains", row, stat], p + at, Kind::U8, 0, 99)),
        }
    }
    for (i, weapon) in WEAPONS.iter().enumerate().filter(|(i, _)| d[p + 0x5A + i] != 0) {
        let most = RANK_S.max(d[p + 0x5A + i].into());
        b.ranged(&["Weapon experience", row, weapon], p + 0x5A + i, Kind::U8, 1, most);
    }
    for i in 0..8 {
        let (kind, n, list) = if i < 4 { ("Weapon", i + 1, &t.weapons) } else { ("Item", i - 3, &t.others) };
        item(b, &["Equipment", row, &format!("{kind} {n}")], &format!("{kind} {n} uses"), p + 0x3A + 4 * i, list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slot in the second block, with an older copy in the first.
    fn image() -> Vec<u8> {
        let mut d = vec![0u8; 0x26040];
        d[..6].copy_from_slice(b"GFEE01");
        for (i, count) in [(0, 1u32), (1, 2)] {
            let at = FIRST + i * BLOCK;
            d[at..at + 4].copy_from_slice(b"FE8J");
            d[at + 8..at + 12].copy_from_slice(&count.to_be_bytes());
            d[at + 12..at + 16].copy_from_slice(&(BLOCK as u32).to_be_bytes());
            d[at + 0x20] = 2;
            let p = at + PARTY;
            d[p + 1] = 1;
            d[p + 3] = 1;
            d[p + 9] = 3;
            d[p + 0x5A] = 36;
            d[p + 0x3A..p + 0x3E].copy_from_slice(&[0, 1, 46, 0x80]);
            let convoy = p + PERSON + 2 * (PLACES - 1);
            d[convoy..convoy + 4].copy_from_slice(b"SOKO");
            let sum = sum(&d, at, BLOCK);
            d[at + 0x10..at + 0x14].copy_from_slice(&sum.to_be_bytes());
        }
        d
    }

    #[test]
    fn edits_go_to_the_newest_copy_and_keep_its_sum() {
        let d = image();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Characters/Slot 1: Ike/Level", 20.into()).unwrap();
        doc.set("/Equipment/Slot 1: Ike/Weapon 2", "Ragnell".into()).unwrap();
        doc.set("/Convoy/Slot 1: 1/Item", "Master Seal".into()).unwrap();
        doc.set("/Convoy/Slot 1: 1/Uses", 2.into()).unwrap();
        assert!(doc.set("/Equipment/Slot 1: Ike/Item 1", "Ragnell".into()).is_err());
        let out = doc.to_bytes().unwrap();
        let (at, p) = (FIRST + BLOCK, FIRST + BLOCK + PARTY);
        assert_eq!(out[..at], d[..at]);
        assert_eq!((out[p + 9], out[p + 10]), (20, 255));
        assert_eq!((u16_at(&out, p + 0x3E), out[p + 0x40], out[p + 0x3D]), (19, 1, 0x80));
        assert_eq!(u32_at(&out, at + 0x10), sum(&out, at, BLOCK));

        // A plain value alone is sealed too.
        let mut doc = parse(&out).unwrap();
        doc.set("/Slots/Slot 1/Funds", 1234.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((u32_at(&out, at + 0x94), u32_at(&out, at + 0x10)), (1234, sum(&out, at, BLOCK)));
    }

    #[test]
    fn deleted_slots_are_left_out() {
        let mut d = image();
        d[FIRST + BLOCK + 0x20] = 1;
        assert!(!looks(&d));
    }

    #[test]
    #[ignore = "needs FE9_SAVES, a folder of saves"]
    fn real_saves() {
        for f in std::fs::read_dir(std::env::var("FE9_SAVES").expect("FE9_SAVES")).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            let Ok(mut doc) = parse(&d) else { println!("no: {:?}", f.file_name()); continue };
            assert_eq!(doc.to_bytes().unwrap(), d);
            for (_, at) in slots(&d) {
                assert_eq!(u32_at(&d, at + 0x10), sum(&d, at, BLOCK));
            }
            let fields: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).collect();
            let mut n = 0;
            for p in &fields {
                let new = match doc.view.pointer(p).unwrap().clone() {
                    serde_json::Value::Bool(v) => (!v).into(),
                    serde_json::Value::String(_) => if p.contains("/Item") || p.starts_with("/Convoy") { "Elixir".into() } else { "Steel Sword".into() },
                    v => serde_json::Value::from(v.as_i64().unwrap() + 1),
                };
                n += usize::from(doc.set(p, new).is_ok());
            }
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert!(doc.view == again.view || doc.reshaped() && doc.agrees_with(&again));
            println!("{:?}: {n} of {} edited", f.file_name(), fields.len());
            if let Ok(to) = std::env::var("FE9_OUT") {
                std::fs::write(std::path::Path::new(&to).join(f.file_name()), out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("image", &image(), 30);
    }
}
