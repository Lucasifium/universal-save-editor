//! Final Fantasy III, the 3D remake (Steam): `SAVE.BIN`, 65,536 bytes.
//!
//! Three saves start every 0x3B40 bytes and the quicksave is at 0xB1C0. Each has `cd1000` and `EUReKa` at the start,
//! a check value at 0x1C, its size at 0x20 (0 in an empty slot) and the data from 0x24. The check value is the sum
//! of the data's little-endian 32-bit words.
//!
//! In a slot, the four characters are at 0x68, 0x2F8 bytes each: in the party (u8), name, level (+0x1B, u8),
//! experience (+0x1C, u32), HP and highest HP (+0x24 and +0x28, u32), the uses left and the highest number of uses
//! for eight levels of magic (+0x2C, u8 each), the job (+0x108, u32), the job before it (+0x10C, u32) and 23 job
//! records of 20 bytes from +0x110 that start with the job's level, the experience towards the next one and other
//! figures, a byte each. The bag has 384 entries from 0xC50: item id (u16), count (u8) and an unused byte, with
//! id 0xFFFF in a free one; the key items follow it. Gil is at 0x1950 (u32), then come the numbers for the records.

use super::bytes::{le16, le32};
use super::ff3_3d_items::ITEMS;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Final Fantasy III (3D Remake) save";
const SIZE: usize = 0x10000;
const SLOTS: [(&str, usize); 4] = [("Save 1", 0), ("Save 2", 0x3B40), ("Save 3", 0x7680), ("Quicksave", 0xB1C0)];
const DATA: usize = 0x24;
const PARTY: usize = 0x68;
const RECORD: usize = 0x2F8;
const BAG: usize = 0xC50;
const BAG_LEN: usize = 384;
const GIL: usize = 0x1950;
const FREE: u16 = 0xFFFF;

const JOBS: [&str; 23] = [
    "Freelancer", "Onion Knight", "Warrior", "Monk", "White Mage", "Black Mage", "Red Mage", "Ranger", "Knight", "Thief", "Scholar", "Geomancer",
    "Dragoon", "Viking", "Dark Knight", "Evoker", "Bard", "Black Belt", "Devout", "Magus", "Summoner", "Sage", "Ninja",
];

fn sum(slot: &[u8]) -> u32 {
    slot[DATA..].chunks_exact(4).fold(0, |a, w| a.wrapping_add(le32(w, 0)))
}

/// The bytes of a slot that has a save.
fn slot(d: &[u8], start: usize) -> Option<&[u8]> {
    let head = d.get(start..start + DATA)?;
    let size = le32(head, 0x20) as usize;
    let known = if start == SLOTS[3].1 { 0x3B48 } else { 0x3B38 };
    if size != known || &head[..6] != b"cd1000" || &head[7..13] != b"EUReKa" {
        return None;
    }
    d.get(start..start + size)
}

fn slots(d: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    SLOTS.iter().enumerate().filter_map(|(i, (_, start))| Some((i, slot(d, *start)?)))
}

/// What a slot's check value has besides the sum of its data. Nothing in the saves seen so far, but The After Years
/// adds a number that differs from player to player, so one that all slots share is kept. With a single save there is
/// nothing to compare it with.
fn extra(slot: &[u8]) -> u32 {
    le32(slot, 0x1C).wrapping_sub(sum(slot))
}

pub fn looks(d: &[u8]) -> bool {
    if d.len() != SIZE {
        return false;
    }
    let mut extras = slots(d).map(|(_, s)| extra(s));
    let Some(first) = extras.next() else { return false };
    extras.all(|e| e == first) && slots(d).all(|(_, s)| (0..4).all(|i| s[PARTY + i * RECORD] <= 1) && le32(s, GIL) <= 9_999_999)
}

/// Gives the slots of the edited file their check values, with what the file as it was adds to the sums.
fn check(before: &[u8], after: &[u8]) -> Vec<u8> {
    let mut out = after.to_vec();
    for (i, s) in slots(before) {
        let start = SLOTS[i].1;
        let v = sum(&after[start..start + s.len()]).wrapping_add(extra(s));
        out[start + 0x1C..start + 0x20].copy_from_slice(&v.to_le_bytes());
    }
    out
}

/// Puts items the bag doesn't have (`slot index:item id`) in its first free entry.
fn add_items(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, n) in chosen {
        let lost = || "This item isn't in the save".to_string();
        let (slot, id) = tag.split_once(':').ok_or_else(lost)?;
        let (slot, id): (usize, u16) = (slot.parse().map_err(|_| lost())?, id.parse().map_err(|_| lost())?);
        let n: u16 = n.parse().map_err(|_| problem!(OutOfRange))?;
        if n == 0 {
            continue;
        }
        let bag = SLOTS.get(slot).ok_or_else(lost)?.1 + BAG;
        let at = (0..BAG_LEN).map(|i| bag + i * 4).find(|&at| le16(d, at) == FREE).ok_or(problem!(NoRoom))?;
        d[at..at + 2].copy_from_slice(&id.to_le_bytes());
        d[at + 2..at + 4].copy_from_slice(&n.to_le_bytes());
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Final Fantasy III (3D Remake) save").into());
    }
    let mut b = Builder::new(d);
    b.inside(d, check);
    let mut saves = 0;
    for (n, s) in slots(d) {
        saves += 1;
        let (slot, start) = SLOTS[n];
        b.ranged(&["Saves", slot, "Gil"], start + GIL, Kind::U32, 0, 9_999_999);
        let mut names: Vec<String> = vec![];
        for i in 0..4 {
            let r = PARTY + i * RECORD;
            if s[r] == 0 {
                continue;
            }
            let name: Vec<u8> = s[r + 1..r + 0x1B].iter().copied().take_while(|&c| c != 0).collect();
            let name = String::from_utf8(name).ok().filter(|n| !n.trim().is_empty() && !names.contains(n)).unwrap_or(format!("Character {}", i + 1));
            names.push(name.clone());
            let who = name.as_str();
            let r = start + r;
            let job = le32(d, r + 0x108) as usize;
            b.info(&["Saves", slot, "Party", who, "Job"], JOBS.get(job).copied().unwrap_or("Unknown"));
            b.info(&["Saves", slot, "Party", who, "Level"], d[r + 0x1B]);
            b.ranged(&["Saves", slot, "Party", who, "Experience"], r + 0x1C, Kind::U32, 0, 9_999_999);
            b.ranged(&["Saves", slot, "Party", who, "HP"], r + 0x24, Kind::U32, 0, 9999);
            b.ranged(&["Saves", slot, "Party", who, "Max HP"], r + 0x28, Kind::U32, 1, 9999);
            for (j, job) in JOBS.iter().enumerate() {
                b.ranged(&["Saves", slot, "Jobs", who, job], r + 0x110 + j * 20, Kind::U8, 1, 99);
            }
        }
        for (kind, items) in ITEMS {
            for (id, name) in items {
                let mut found = (0..BAG_LEN).map(|i| BAG + i * 4).filter(|&at| le16(s, at) == *id);
                match found.next() {
                    Some(at) => {
                        b.ranged(&["Saves", slot, kind, name], start + at + 2, Kind::U8, 1, 99);
                    }
                    None => b.count(&["Saves", slot, kind, name], 0, 0, 99, format!("{n}:{id}")),
                }
            }
        }
    }
    b.info(&["Info", "Saves in the file"], saves);
    Ok(b.finish_with(KIND, Checksum::None, Some(add_items)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sample(extra: u32) -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        for n in [1, 3] {
            let s = &mut d[SLOTS[n].1..];
            s[..6].copy_from_slice(b"cd1000");
            s[7..13].copy_from_slice(b"EUReKa");
            let size: usize = if n == 3 { 0x3B48 } else { 0x3B38 };
            s[0x20..0x24].copy_from_slice(&(size as u32).to_le_bytes());
            s[PARTY..PARTY + 7].copy_from_slice(b"\x01Luneth");
            s[PARTY + 0x1B] = 1;
            s[PARTY + 0x28] = 32;
            // A Monk who was a Red Mage before.
            s[PARTY + 0x108] = 3;
            s[PARTY + 0x10C] = 6;
            for j in 0..23 {
                s[PARTY + 0x110 + j * 20] = 1;
                // Experience towards the next job level.
                s[PARTY + 0x110 + j * 20 + 1] = 40;
            }
            s[BAG..BAG + BAG_LEN * 4].chunks_exact_mut(4).for_each(|e| e.copy_from_slice(&[0xFF, 0xFF, 0, 0]));
            s[BAG + 4..BAG + 8].copy_from_slice(&[0x89, 0x13, 7, 0]);
            let v = sum(&s[..size]).wrapping_add(extra);
            s[0x1C..0x20].copy_from_slice(&v.to_le_bytes());
        }
        d
    }

    #[test]
    fn values_items_and_the_check_value() {
        for more in [0, 77] {
            let d = sample(more);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Saves/Save 2/Party/Luneth/Job").unwrap(), "Monk");
            assert_eq!(doc.view.pointer("/Saves/Save 2/Jobs/Luneth/Ninja").unwrap(), 1);
            for (p, v) in [("Gil", 9_999_999), ("Party/Luneth/Max HP", 9999), ("Jobs/Luneth/Ninja", 99), ("Items/Potion", 99), ("Items/Elixir", 5), ("Magic/Meteor", 1)] {
                doc.set(&format!("/Saves/Save 2/{p}"), Value::from(v)).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out));
            let s = &out[SLOTS[1].1..];
            assert_eq!(s[BAG..BAG + 12], [0x93, 0x13, 5, 0, 0x89, 0x13, 99, 0, 0x1C, 0x10, 1, 0]);
            assert_eq!(s[PARTY + 0x110 + 22 * 20..PARTY + 0x110 + 22 * 20 + 2], [99, 40]);
            assert_eq!(extra(slot(&out, SLOTS[1].1).unwrap()), more);
            assert_eq!(out[SLOTS[3].1..], d[SLOTS[3].1..], "the quicksave stays as it was");
        }
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample(0);
        d[SLOTS[1].1 + GIL] ^= 1;
        assert!(!looks(&d), "a wrong check value is refused");
        assert!(parse(b"cd1000").is_err());
        assert!(!looks(&vec![0; SIZE]));
    }

    #[test]
    fn public_sample_if_given() {
        let Ok(path) = std::env::var("FF3_SAMPLE") else { return };
        let d = std::fs::read(path).unwrap();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        for (p, v) in [("Saves/Save 1/Gil", 1234), ("Saves/Save 1/Items/Elixir", 98), ("Saves/Quicksave/Items/White Musk", 3)] {
            doc.set(&format!("/{p}"), Value::from(v)).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        if let Ok(to) = std::env::var("FF3_OUT") {
            std::fs::write(to, &out).unwrap();
        }
        assert!(looks(&out));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(0), 30);
    }
}
