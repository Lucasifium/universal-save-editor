//! Fire Emblem: The Blazing Blade (GBA) battery saves (`.sav`, 32 KiB, starting with `AGB-FE7`):
//! three save slots whose records start at 0x3f2c (0xd8c bytes each). A slot is in use when its
//! header entry at 0x64 + 0x10 * slot holds 0x11217; the slot's check sits in that entry, at 0x70,
//! and is a 32-bit value made of the sum of the record's 16-bit words (low half) and the xor of
//! those words (high half). Units are 0x24 bytes at 0x3f74 with their numbers packed in bits.
//!
//! Offsets follow the MIT-licensed save editor in RyudoSynbios/game-tools-collection (see
//! THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::tx;
use crate::tree::{ItemFirst, TreeDoc};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Fire Emblem: The Blazing Blade save";
static DATA: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/fe7.tsv"));
const EMPTY: &str = "Empty";
const BASE: usize = 0x3f2c;
const LEN: usize = 0xd8c;
const UNITS: usize = 52;
/// Merlinus's stock: an item and its uses, a byte each.
const STOCK: usize = 0x46c4;
const PLACES: usize = 100;
/// Empty places of the stock offered to put something in.
const SPARE: usize = 10;
const LAST_LEVEL: i64 = 20;
/// What the experience reads as at the last level.
const NO_MORE: i64 = 127;
const WEAPONS: [&str; 8] = ["Sword", "Lance", "Axe", "Bow", "Staff", "Anima", "Light", "Dark"];
/// Experience for rank S.
const RANK_S: i64 = 251;
/// Name, byte, kind, bits to skip, bits, least and most.
type Packed = (&'static str, usize, Kind, u32, u32, i64, i64);
const STATS: [Packed; 7] = [
    ("Max HP", 5, Kind::U16, 4, 6, 1, 60),
    ("Strength / Magic", 6, Kind::U8, 2, 5, 0, 30),
    ("Skill", 6, Kind::U16, 7, 5, 0, 30),
    ("Speed", 7, Kind::U16, 4, 5, 0, 30),
    ("Luck", 9, Kind::U8, 3, 5, 0, 30),
    ("Defense", 8, Kind::U8, 1, 5, 0, 30),
    ("Resistance", 8, Kind::U16, 6, 5, 0, 30),
];
const NAMES: [&str; 70] = ["Eliwood", "Hector", "Lyn", "Raven", "Geitz", "Guy", "Karel", "Dorcas", "Bartre", "Citizen", "Oswin", "Fargus", "Wil", "Rebecca", "Louise", "Lucius", "Serra", "Renaud", "Erk", "Nino", "Pent", "Canas", "Kent", "Sain", "Lowen", "Marcus", "Priscilla", "Rath", "Florina", "Fiora", "Farina", "Heath", "Vaida", "Hawkeye", "Matthew", "Jaffar", "Ninian", "Nils", "Athos", "Merlinus", "Nils", "Uther", "Vaida", "Wallace", "Lyn", "Wil", "Kent", "Sain", "Florina", "Rath", "Dart", "Isadora", "Eleanora", "Legault", "Karla", "Harken", "Leila", "Bramimond", "Kishuna", "Groznyi", "Wire", "Bandit", "Zagan", "Boies", "Puzon", "Bandit", "Santals", "Nergal", "Erik", "Sealen"];

struct Tables {
    /// The name in Lyn's and Eliwood's stories, then in Hector's.
    chapters: HashMap<usize, [&'static str; 2]>,
    classes: HashMap<usize, &'static str>,
    items: HashMap<usize, &'static str>,
    menu: Choices,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let rows = |k: &'static str| DATA.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(move |c| k.contains(c[0]));
        let id = |c: &[&str]| c[1].parse::<usize>().unwrap_or(0);
        let menu = std::iter::once((EMPTY.to_string(), 0)).chain(rows("I").map(|c| (c[2].to_string(), id(&c) as u64)));
        Tables {
            chapters: rows("H").map(|c| (id(&c), [c[2], c[3]])).collect(),
            classes: rows("K").map(|c| (id(&c), c[2])).collect(),
            // Rows marked X are things a unit can't be given: ballistas, coins, a dragon's breath.
            items: rows("IX").map(|c| (id(&c), c[2])).collect(),
            menu: Choices::new(&menu.collect::<Vec<_>>()),
        }
    })
}

fn slot_sum(d: &[u8], n: usize) -> u32 {
    let (mut sum, mut xor) = (0u32, 0u16);
    for w in d[BASE + n * LEN..BASE + (n + 1) * LEN].chunks_exact(2) {
        let v = u16::from_le_bytes([w[0], w[1]]);
        sum = sum.wrapping_add(u32::from(v));
        xor ^= v;
    }
    (sum & 0xffff) | (u32::from(xor) << 16)
}

fn rd32(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

fn used(d: &[u8], n: usize) -> bool {
    rd32(d, 0x64 + n * 0x10) == 0x11217 && rd32(d, 0x70 + n * 0x10) == slot_sum(d, n)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == 0x8000 && d.starts_with(b"AGB-FE7") && (0..3).any(|n| used(d, n))
}

/// Where the item `i` a unit at `o` carries is: the byte and the bits to skip. Its uses follow.
fn carried(o: usize, i: usize) -> (usize, u32) {
    let bit = 2 + i * 14;
    (o + 0xb + bit / 8, (bit % 8) as u32)
}

fn bits(d: &[u8], at: usize, shift: u32, width: u32) -> i64 {
    let v = u16::from_le_bytes([d[at], d[at + 1]]);
    i64::from(v >> shift & ((1 << width) - 1))
}

fn put(d: &mut [u8], at: usize, shift: u32, width: u32, v: i64) {
    let mask = ((1u16 << width) - 1) << shift;
    let new = u16::from_le_bytes([d[at], d[at + 1]]) & !mask | (v as u16) << shift & mask;
    d[at..at + 2].copy_from_slice(&new.to_le_bytes());
}

/// An item with its uses in the next six bits (8 bits further in the stock).
fn item(b: &mut Builder, path: &[&str], uses: &str, (at, shift): (usize, u32)) {
    let id = bits(b.d, at, shift, 8);
    let left = bits(b.d, at + 1, shift, 6);
    let name = tables().items.get(&(id as usize)).copied().unwrap_or(if id == 0 { EMPTY } else { "Unknown" });
    if tables().menu.has(id as u64) {
        b.option_from(path, &tables().menu, name, format!("i:{at}:{shift}"));
    } else {
        b.info(path, name);
    }
    let beside: Vec<&str> = path[..path.len() - 1].iter().copied().chain([uses]).collect();
    b.count(&beside, left, i64::from(id != 0 && left != 0), 63, format!("u:{at}:{shift}"));
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let changes: Vec<(&str, usize, u32, &str)> = changes
        .iter()
        .filter_map(|(t, v)| {
            let mut p = t.split(':');
            Some((p.next()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?, v.as_str()))
        })
        .collect();
    let number = |v: &str| v.parse::<i64>().map_err(|_| "this must be a whole number");
    for &(kind, at, shift, v) in &changes {
        match kind {
            "i" => {
                let id = DATA.lines().map(|l| l.split('\t').collect::<Vec<_>>()).find(|c| c[0] == "I" && c[2] == v).and_then(|c| c[1].parse().ok()).unwrap_or(0);
                put(d, at, shift, 8, id);
            }
            "u" => put(d, at + 1, shift, 6, number(v)?),
            // There is no experience to gain at the last level.
            _ => {
                put(d, at, shift, 5, number(v)?);
                let exp = bits(d, at + 1, 4, 7);
                if number(v)? == LAST_LEVEL {
                    put(d, at + 1, 4, 7, NO_MORE);
                } else if exp == NO_MORE {
                    put(d, at + 1, 4, 7, 0);
                }
            }
        }
    }
    for &(_, at, shift, _) in changes.iter().filter(|c| c.0 != "l") {
        if bits(d, at, shift, 8) == 0 {
            put(d, at + 1, shift, 6, 0);
        } else if bits(d, at + 1, shift, 6) == 0 {
            put(d, at + 1, shift, 6, 1);
        }
    }
    let touched: Vec<usize> = changes.iter().map(|c| c.1).collect();
    fix(d, &touched);
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Fire Emblem: The Blazing Blade save".into());
    }
    let t = tables();
    let mut b = Builder::new(d);
    for n in (0..3).filter(|&n| used(d, n)) {
        let s = n * LEN;
        let slot = format!("Slot {}", n + 1);
        let hero = usize::from(d[s + 0x3f47]);
        b.info(&["Slots", &slot, "Main character"], ["Lyn", "Eliwood", "Hector"].get(hero.wrapping_sub(1)).copied().unwrap_or("Unknown"));
        b.info(&["Slots", &slot, "Chapter"], t.chapters.get(&usize::from(d[s + 0x3f3a])).map_or("Unknown", |c| c[usize::from(hero == 3)]));
        b.info(&["Slots", &slot, "Difficulty"], if d[s + 0x3f40] >> 6 & 1 == 1 { "Hard" } else { "Normal" });
        b.ranged(&["Slots", &slot, "Funds"], s + 0x3f34, Kind::U32, 0, 999_999);
        let mut seen: Vec<&str> = vec![];
        for u in 0..UNITS {
            let o = s + 0x3f74 + u * 0x24;
            let Some(&who) = (d[o + 0x14] as usize).checked_sub(1).and_then(|i| NAMES.get(i)) else { continue };
            seen.push(who);
            let dup = seen.iter().filter(|&&x| x == who).count();
            let row = if dup > 1 { format!("{slot}: {who} ({dup})") } else { format!("{slot}: {who}") };
            unit(&mut b, t, &row, o);
        }
        let full = (0..PLACES).rev().find(|i| d[s + STOCK + 2 * i] != 0).map_or(0, |i| i + 1);
        for i in 0..(full + SPARE).min(PLACES) {
            item(&mut b, &["Merlinus", &format!("{slot}: {}", i + 1), "Item"], "Uses", (s + STOCK + 2 * i, 0));
        }
    }
    let note = if d[0x9a] == 0xff {
        tx("Close the emulator first.")
    } else {
        tx("This file has a suspended chapter, which keeps its own copy. Start the chapter again to see what you changed.")
    };
    let mut doc = b.finish_with(KIND, Checksum::Touched(fix), Some(post)).with_note(note);
    doc.rule(Arc::new(ItemFirst { item: |p| p.strip_suffix(" uses").map(str::to_string).or_else(|| Some(format!("{}Item", p.strip_suffix("Uses")?))), empty: EMPTY }));
    Ok(doc)
}

fn unit(b: &mut Builder, t: &'static Tables, row: &str, o: usize) {
    let d = b.d;
    b.info(&["Characters", row, "Class"], t.classes.get(&usize::from(d[o] & 0x7f)).copied().unwrap_or("Unknown"));
    b.info(&["Characters", row, "Status"], if d[o + 3] >> 7 == 1 { "Defeated" } else { "Available" });
    let (level, exp) = (bits(d, o, 7, 5), bits(d, o + 1, 4, 7));
    b.count(&["Characters", row, "Level"], level, 1, LAST_LEVEL.max(level), format!("l:{o}:7"));
    if exp != NO_MORE {
        b.bits(&["Characters", row, "Experience"], o + 1, Kind::U16, 4, 7, 0, 0, 99);
    }
    for (name, at, kind, shift, width, lo, hi) in STATS {
        b.bits(&["Characters", row, name], o + at, kind, shift, width, 0, lo, hi);
    }
    for (i, weapon) in WEAPONS.iter().enumerate().filter(|(i, _)| d[o + 0x15 + i] != 0) {
        b.ranged(&["Weapon experience", row, weapon], o + 0x15 + i, Kind::U8, 1, RANK_S.max(d[o + 0x15 + i].into()));
    }
    for i in 0..5 {
        item(b, &["Equipment", row, &format!("Item {}", i + 1)], &format!("Item {} uses", i + 1), carried(o, i));
    }
}

fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    let mut done = [false; 3];
    for &at in touched {
        let n = at.saturating_sub(BASE) / LEN;
        if n < 3 && !done[n] {
            done[n] = true;
            let c = slot_sum(d, n);
            d[0x70 + n * 0x10..0x74 + n * 0x10].copy_from_slice(&c.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; 0x8000];
        d[..8].copy_from_slice(b"AGB-FE7\0");
        for n in [1, 2] {
            d[0x64 + n * 0x10..0x68 + n * 0x10].copy_from_slice(&0x11217u32.to_le_bytes());
        }
        // Lyn (character 2, stored as 3) at level 2 with 17 maximum HP in slot 3.
        let o = 2 * LEN + 0x3f74;
        d[o + 0x14] = 3;
        let w = (2u16 << 7) | 2;
        d[o..o + 2].copy_from_slice(&w.to_le_bytes());
        let hp = 17u16 << 4;
        d[o + 5..o + 7].copy_from_slice(&hp.to_le_bytes());
        for n in [1, 2] {
            let c = slot_sum(&d, n);
            d[0x70 + n * 0x10..0x74 + n * 0x10].copy_from_slice(&c.to_le_bytes());
        }
        d
    }

    #[test]
    fn edits_units_and_funds_and_remakes_the_check() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Slots/Slot 1").is_none());
        assert_eq!(doc.view.pointer("/Characters/Slot 3: Lyn/Level").unwrap(), 2);
        assert_eq!(doc.view.pointer("/Characters/Slot 3: Lyn/Max HP").unwrap(), 17);
        assert!(doc.set("/Characters/Slot 3: Lyn/Level", 21.into()).is_err());
        doc.set("/Characters/Slot 3: Lyn/Level", 20.into()).unwrap();
        doc.set("/Characters/Slot 3: Lyn/Max HP", 40.into()).unwrap();
        doc.set("/Slots/Slot 3/Funds", 5000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let o = 2 * LEN + 0x3f74;
        assert_eq!(u16::from_le_bytes([out[o], out[o + 1]]) >> 7 & 31, 20);
        assert_eq!(u16::from_le_bytes([out[o], out[o + 1]]) & 0x7f, 2, "the class bits stay");
        assert_eq!(rd32(&out, 2 * LEN + 0x3f34), 5000);
        assert_eq!(bits(&out, o + 1, 4, 7), NO_MORE);
        assert!(used(&out, 2));

        let mut doc = parse(&out).unwrap();
        doc.set("/Equipment/Slot 3: Lyn/Item 2", "Mani Katti".into()).unwrap();
        doc.set("/Equipment/Slot 3: Lyn/Item 5", "Vulnerary".into()).unwrap();
        doc.set("/Equipment/Slot 3: Lyn/Item 5 uses", 3.into()).unwrap();
        doc.set("/Merlinus/Slot 3: 1/Item", "Chest key".into()).unwrap();
        let changed = doc.to_bytes().unwrap();
        let again = parse(&changed).unwrap();
        for (at, v) in [("Item 1", "Empty".into()), ("Item 2", "Mani Katti".into()), ("Item 2 uses", 1.into()), ("Item 3 uses", 0.into()), ("Item 5 uses", serde_json::Value::from(3))] {
            assert_eq!(again.view["Equipment"]["Slot 3: Lyn"][at], v, "{at}");
        }
        assert_eq!(changed[o + 0x14], 3, "the character after the items stays");
        assert_eq!(changed[2 * LEN + STOCK..2 * LEN + STOCK + 4], [0x68, 1, 0, 0]);
        assert_eq!(&out[..0x64 + 0x20], &d[..0x64 + 0x20]);
    }

    #[test]
    #[ignore = "needs FE7_SAVES, a folder of saves"]
    fn real_saves() {
        for f in std::fs::read_dir(std::env::var("FE7_SAVES").expect("FE7_SAVES")).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            let Ok(mut doc) = parse(&d) else { println!("no: {:?}", f.file_name()); continue };
            assert_eq!(doc.to_bytes().unwrap(), d);
            let fields: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).collect();
            let mut n = 0;
            for p in &fields {
                let new = match doc.view.pointer(p).unwrap().clone() {
                    serde_json::Value::String(_) => "Elixir".into(),
                    v => serde_json::Value::from(v.as_i64().unwrap() + 1),
                };
                n += usize::from(doc.set(p, new).is_ok());
            }
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert!(doc.view == again.view || doc.reshaped() && doc.agrees_with(&again));
            println!("{:?}: {n} of {} edited", f.file_name(), fields.len());
            if let Ok(to) = std::env::var("FE7_OUT") {
                std::fs::write(std::path::Path::new(&to).join(f.file_name()), out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
