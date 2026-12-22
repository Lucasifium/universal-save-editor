//! Final Fantasy IV: The After Years (the 2015 PC release): `SAVE.BIN`, 786,432 bytes.
//!
//! The file starts with 33 slots of 0x42F0 bytes, three for each of the ten tales and three more. A slot has
//! `BABil` at 7, a check value at 0x1C, the size of what follows at 0x20 (0 in an empty slot) and the data from
//! 0x24: the sum of its little-endian 32-bit words, plus a number, is the check value. The number is the same in
//! all slots of a file and differs from player to player.
//!
//! In a slot, gil is at 0x3A88 with a copy for the load screen at 0x88. The 42 characters are at 0x9C, 0x130 bytes
//! each: level (u8), experience (+4, u32), highest HP (+0x0A, copy at +0x10), HP (+0x0C), MP (+0x14), highest MP
//! (+0x18, copy at +0x126) and five attributes (+0x120, u8). The bag is 512 entries of item id (u16), count (u8)
//! and an unused byte at 0x3284, without gaps; a used-up item can stay in it with a count of 0.

use super::fields::{Builder, Checksum, Kind};
use super::ff4ay_items::ITEMS;
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Final Fantasy IV: The After Years save";
const SIZE: usize = 0xC0000;
const SLOT: usize = 0x42F0;
const SLOTS: usize = 33;
const DATA: usize = 0x24;
const GIL: usize = 0x3A88;
const PARTY: usize = 0x9C;
const RECORD: usize = 0x130;
const BAG: usize = 0x3284;
const BAG_LEN: usize = 512;
const FIRST_ITEM: usize = 2001;

const TALES: [&str; 10] = [
    "Ceodore's Tale",
    "Rydia's Tale",
    "Yang's Tale",
    "Palom's Tale",
    "Edge's Tale",
    "Porom's Tale",
    "Edward's Tale",
    "Kain's Tale",
    "The Lunarian's Tale",
    "The Crystals",
];

/// The characters with a name here, by their place in the save. The rest are guests of a scene or two.
const WHO: [(usize, &str); 26] = [
    (0, "Cecil"),
    (1, "Hooded Man"),
    (2, "Rosa"),
    (3, "Rydia"),
    (4, "Cid"),
    (5, "Edward"),
    (6, "Yang"),
    (7, "Palom"),
    (8, "Porom"),
    (9, "Edge"),
    (10, "Fusoya"),
    (11, "Golbez (past)"),
    (12, "Ceodore"),
    (13, "Ursula"),
    (14, "Luca"),
    (15, "Leonora"),
    (16, "Harley"),
    (17, "Kain (past)"),
    (18, "Zangetsu"),
    (19, "Gekkou"),
    (20, "Izayoi"),
    (21, "Tsukinowa"),
    (24, "Calca"),
    (25, "Brina"),
    (26, "Kain"),
    (30, "Golbez"),
];

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap_or_default())
}

fn sum(slot: &[u8], start: u32) -> u32 {
    slot[DATA..SLOT].chunks_exact(4).fold(start, |a, w| a.wrapping_add(u32_at(w, 0)))
}

/// The number the check values of this file start from.
fn start(d: &[u8]) -> u32 {
    u32_at(d, 0x1C).wrapping_sub(sum(&d[..SLOT], 0))
}

fn used(slot: &[u8]) -> bool {
    u32_at(slot, 0x20) as usize == SLOT - DATA
}

pub fn looks(d: &[u8]) -> bool {
    if d.len() != SIZE {
        return false;
    }
    let start = start(d);
    d.chunks_exact(SLOT).take(SLOTS).any(used)
        && d.chunks_exact(SLOT).take(SLOTS).all(|s| &s[7..12] == b"BABil" && u32_at(s, 0x1C) == sum(s, start) && (used(s) || u32_at(s, 0x20) == 0))
}

/// Gives the slots of the edited file their check values.
fn check(before: &[u8], after: &[u8]) -> Vec<u8> {
    let mut out = after.to_vec();
    let start = start(before);
    for s in out.chunks_exact_mut(SLOT).take(SLOTS).filter(|s| used(s)) {
        let v = sum(s, start);
        s[0x1C..0x20].copy_from_slice(&v.to_le_bytes());
    }
    out
}

/// The id and count of a bag entry.
fn entry(slot: &[u8], i: usize) -> (usize, i64) {
    let at = BAG + i * 4;
    (usize::from(u16::from_le_bytes([slot[at], slot[at + 1]])), i64::from(slot[at + 2]))
}

/// Puts items the bag doesn't have (`slot index:item id`) behind its last entry.
fn add_items(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, n) in chosen {
        let lost = || "This item isn't in the save".to_string();
        let (slot, id) = tag.split_once(':').ok_or_else(lost)?;
        let (slot, id): (usize, u16) = (slot.parse().map_err(|_| lost())?, id.parse().map_err(|_| lost())?);
        let n: u8 = n.parse().map_err(|_| "This value is out of range")?;
        if n == 0 {
            continue;
        }
        let s = &mut d[slot * SLOT..(slot + 1) * SLOT];
        let free = (0..BAG_LEN).find(|&i| entry(s, i).0 == 0).ok_or("The bag is full")?;
        let at = BAG + free * 4;
        s[at..at + 2].copy_from_slice(&id.to_le_bytes());
        s[at + 2] = n;
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Final Fantasy IV: The After Years save".into());
    }
    let mut b = Builder::new(d);
    b.inside(d, check);
    let mut slots = 0;
    for (n, s) in d.chunks_exact(SLOT).take(SLOTS).enumerate().filter(|(_, s)| used(s)) {
        slots += 1;
        let start = n * SLOT;
        let slot = match TALES.get(n / 3) {
            Some(tale) => format!("{tale}, save {}", n % 3 + 1),
            None => format!("Extra save {}", n % 3 + 1),
        };
        let slot = slot.as_str();
        b.ranged(&["Saves", slot, "Gil"], start + GIL, Kind::U32, 0, 9_999_999);
        b.mirror(&["Saves", slot, "Gil"], start + 0x88);
        for (i, who) in WHO {
            let r = PARTY + i * RECORD;
            // No experience: the character hasn't joined in this save.
            if u32_at(s, r + 4) == 0 {
                continue;
            }
            let r = start + r;
            b.info(&["Saves", slot, "Party", who, "Level"], d[r]);
            b.ranged(&["Saves", slot, "Party", who, "Experience"], r + 4, Kind::U32, 0, 9_999_999);
            b.ranged(&["Saves", slot, "Party", who, "Max HP"], r + 0x0A, Kind::U16, 1, 9999);
            b.mirror(&["Saves", slot, "Party", who, "Max HP"], r + 0x10);
            b.ranged(&["Saves", slot, "Party", who, "Max MP"], r + 0x18, Kind::U16, 0, 999);
            b.mirror(&["Saves", slot, "Party", who, "Max MP"], r + 0x126);
            for (k, stat) in ["Strength", "Stamina", "Speed", "Intellect", "Spirit"].iter().enumerate() {
                b.ranged(&["Saves", slot, "Party", who, stat], r + 0x120 + k, Kind::U8, 1, 99);
            }
        }
        let mut have = vec![0; ITEMS.len()];
        for i in 0..BAG_LEN {
            let (id, _) = entry(s, i);
            let Some(k) = id.checked_sub(FIRST_ITEM).filter(|&k| k < ITEMS.len()) else { continue };
            have[k] += 1;
            // The game keeps some gear as single pieces.
            let name = if have[k] > 1 { format!("{} #{}", ITEMS[k].0, have[k]) } else { ITEMS[k].0.to_string() };
            b.ranged(&["Saves", slot, "Items", &name], start + BAG + i * 4 + 2, Kind::U8, 0, 99);
        }
        for (k, (name, add)) in ITEMS.iter().enumerate() {
            if *add && have[k] == 0 {
                b.count(&["Saves", slot, "Items", name], 0, 0, 99, format!("{n}:{}", FIRST_ITEM + k));
            }
        }
    }
    b.info(&["Info", "Saves in the file"], slots);
    Ok(b.finish_with(KIND, Checksum::None, Some(add_items)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sample_from(start: u32) -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        for s in d.chunks_exact_mut(SLOT).take(SLOTS) {
            s[7..12].copy_from_slice(b"BABil");
            s[0x1C..0x20].copy_from_slice(&start.to_le_bytes());
        }
        let s = &mut d[3 * SLOT..4 * SLOT];
        s[0x20..0x24].copy_from_slice(&((SLOT - DATA) as u32).to_le_bytes());
        s[GIL] = 50;
        s[0x88] = 50;
        let r = PARTY + 3 * RECORD;
        s[r] = 15;
        s[r + 4] = 100;
        s[r + 0x0A] = 200;
        s[r + 0x10] = 200;
        s[BAG..BAG + 4].copy_from_slice(&[0x9E, 0x08, 7, 0]);
        s[BAG + 4..BAG + 8].copy_from_slice(&[0x17, 0x09, 1, 0]);
        s[BAG + 8..BAG + 12].copy_from_slice(&[0x17, 0x09, 1, 0]);
        let v = sum(s, start);
        s[0x1C..0x20].copy_from_slice(&v.to_le_bytes());
        d
    }

    fn sample() -> Vec<u8> {
        sample_from(0x039D_1D0B)
    }

    #[test]
    fn values_items_and_the_check_value() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let s = "/Saves/Rydia's Tale, save 1";
        for (p, v) in [("Gil", 9_999_999), ("Party/Rydia/Max HP", 9999), ("Items/Potion", 99), ("Items/Iron Sword #2", 5), ("Items/Elixir", 3), ("Items/Ragnarok", 1)] {
            doc.set(&format!("{s}/{p}"), Value::from(v)).unwrap();
        }
        assert!(doc.view.pointer(&format!("{s}/Items/Rainbow Tail")).is_none(), "trade items aren't offered");
        assert!(doc.view.pointer(&format!("{s}/Party/Cecil")).is_none());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let o = &out[3 * SLOT..];
        assert_eq!(u32_at(o, 0x88), 9_999_999);
        assert_eq!(o[BAG + 10], 5);
        assert_eq!(o[BAG + 12..BAG + 20], [0x0F, 0x08, 1, 0, 0xA3, 0x08, 3, 0]);
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer(&format!("{s}/Items/Elixir")), Some(&Value::from(3)));
    }

    #[test]
    fn saves_of_other_players_open() {
        let mut doc = parse(&sample_from(7)).unwrap();
        doc.set("/Saves/Rydia's Tale, save 1/Gil", Value::from(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(start(&out), 7);
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        d[3 * SLOT + GIL] ^= 1;
        assert!(!looks(&d), "a wrong check value is refused");
        assert!(parse(b"cd1000").is_err());
    }

    #[test]
    fn public_sample_if_given() {
        let Ok(path) = std::env::var("FF4AY_SAMPLE") else { return };
        let d = std::fs::read(path).unwrap();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let all: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).collect();
        for p in &all {
            let most = doc.range(p).and_then(|r| r.1.as_i64()).unwrap();
            doc.set(p, Value::from(most)).unwrap();
        }
        let out = doc.to_bytes();
        if let (Ok(to), Ok(out)) = (std::env::var("FF4AY_OUT"), &out) {
            std::fs::write(to, out).unwrap();
        }
        assert!(looks(&out.unwrap()));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
