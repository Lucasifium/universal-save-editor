//! Tactics Ogre: The Knight of Lodis for the Game Boy Advance (`.sav`, 64 KiB): sixteen sectors of
//! 0x1000 bytes, which the game fills in turn. A save starts with a sector that opens with
//! "TOGQST02", a u32 that counts the saves, and a CRC-32 at 0x0c. The bytes at 0x11 to 0x13 are
//! the slot (3 is the save made in battle) and the sectors that hold the rest of it. The CRC-32
//! counts its own place and the two sector numbers as zeros; it covers 0x1420 bytes of a slot and 0x21e0 of the battle save.
//!
//! The 32 members of the troop have records of 0x68 bytes from 0x60: the name (0 is A, 0x1a is a),
//! then HP, MP and the other numbers. The money is a u32 at 0x1184, in the second sector.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Tactics Ogre: The Knight of Lodis save";

const MARK: &[u8] = b"TOGQST02";
const SECTOR: usize = 0x1000;
const SUM: usize = 0x0C;
const BATTLE: usize = 3;
const UNITS: usize = 0x60;
const STRIDE: usize = 0x68;
const GOTH: usize = 0x184;

struct Save {
    slot: usize,
    first: usize,
    second: usize,
    sum: u32,
}

/// The save whose first sector is at `at`, with the CRC-32 it should have.
fn save(d: &[u8], at: usize) -> Option<Save> {
    let head = d.get(at..at + SECTOR).filter(|h| h.starts_with(MARK))?;
    let [slot, second, third] = [0x11, 0x12, 0x13].map(|i| usize::from(head[i]));
    let part = |sector: usize, len: usize| d.get(sector * SECTOR..sector * SECTOR + len);
    let mut all = head.to_vec();
    all[SUM..SUM + 4].fill(0);
    all[0x12..0x14].fill(0);
    match slot {
        0..BATTLE => all.extend_from_slice(part(second, 0x420)?),
        BATTLE => {
            all.extend_from_slice(part(second, SECTOR)?);
            all.extend_from_slice(part(third, 0x1E0)?);
        }
        _ => return None,
    }
    Some(Save { slot, first: at, second: second * SECTOR, sum: super::crc32(&all) })
}

/// The newest good save of each slot.
fn saves(d: &[u8]) -> Vec<Save> {
    if d.len() != 0x10000 {
        return vec![];
    }
    let count = |s: &Save| u32::from_le_bytes([8, 9, 10, 11].map(|i| d[s.first + i]));
    let mut all: Vec<Save> = (0..16).filter_map(|i| save(d, i * SECTOR)).filter(|s| d[s.first + SUM..][..4] == s.sum.to_le_bytes()).collect();
    all.sort_by_key(|s| (s.slot, std::cmp::Reverse(count(s))));
    all.dedup_by_key(|s| s.slot);
    all
}

pub fn looks_like(d: &[u8]) -> bool {
    !saves(d).is_empty()
}

/// Only the saves that were good before the edit are made good again.
fn fix(d: &mut Vec<u8>, old: &[u8]) {
    for good in saves(old) {
        if let Some(s) = save(d, good.first) {
            d[s.first + SUM..s.first + SUM + 4].copy_from_slice(&s.sum.to_le_bytes());
        }
    }
}

fn name(b: &[u8]) -> String {
    let letter = |c: u8| match c {
        0..=25 => char::from(b'A' + c),
        26..=51 => char::from(b'a' + c - 26),
        _ => '_',
    };
    b.iter().take_while(|c| **c != 0xFF).map(|c| letter(*c)).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let used = saves(d);
    if used.is_empty() {
        return Err(problem!(OtherFile, "not a Tactics Ogre: The Knight of Lodis save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Slots in use"], used.len());
    for s in used {
        let slot = if s.slot == BATTLE { "Battle save".to_string() } else { format!("Slot {}", s.slot + 1) };
        b.ranged(&[&slot, "Goth"], s.second + GOTH, Kind::U32, 0, OPEN);
        // The save made in battle keeps the units of the battle elsewhere.
        if s.slot == BATTLE {
            continue;
        }
        let mut names: Vec<String> = vec![];
        for at in (0..32).map(|i| s.first + UNITS + i * STRIDE) {
            let who = name(&d[at..at + 16]);
            let max_hp = u16::from_le_bytes([d[at + 0x12], d[at + 0x13]]);
            if !(1..=999).contains(&max_hp) || !(1..=50).contains(&d[at + 0x22]) || who.is_empty() {
                continue;
            }
            let same = names.iter().filter(|n| **n == who).count();
            let key = if same == 0 { who.clone() } else { format!("{who} #{}", same + 1) };
            names.push(who);
            let mut row = |col, off, kind, lo, hi| b.ranged(&[&slot, "Units", &key, col], at + off, kind, lo, hi);
            row("Level", 0x22, Kind::U8, 1, 50);
            row("HP", 0x10, Kind::U16, 0, 999);
            row("Max HP", 0x12, Kind::U16, 1, 999);
            row("MP", 0x14, Kind::U16, 0, 999);
            row("Max MP", 0x16, Kind::U16, 0, 999);
        }
    }
    Ok(b.finish(KIND, Checksum::Against(fix)).with_note(crate::i18n::tx("Close the emulator first. Each slot's sum is rewritten on save.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Vec<u8> {
        let mut d = vec![0u8; 0x10000];
        // A slot, an older copy of it with another sector, and a battle save.
        for (at, slot, second, third, count) in [(2, 1, 5, 0, 9u32), (7, 1, 6, 0, 4), (1, 3, 9, 4, 8)] {
            let h = &mut d[at * SECTOR..][..SECTOR];
            h[..8].copy_from_slice(MARK);
            h[8..12].copy_from_slice(&count.to_le_bytes());
            h[0x11..0x14].copy_from_slice(&[slot, second, third]);
            for i in 0..2 {
                let u = &mut h[UNITS + i * STRIDE..];
                u[..5].copy_from_slice(&[0, 0x27, 0x27, 0x1A, 0xFF]);
                u[0x10] = 90;
                u[0x12] = 100;
                u[0x22] = 7 + i as u8;
            }
            d[usize::from(second) * SECTOR + GOTH] = 50;
            let sum = save(&d, at * SECTOR).unwrap().sum;
            d[at * SECTOR + SUM..][..4].copy_from_slice(&sum.to_le_bytes());
        }
        d
    }

    #[test]
    fn edits_the_newest_save_of_a_slot() {
        let d = made();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view.pointer("/Slot 2/Units/Anna #2/Level").unwrap(), 8);
        assert!(t.view.pointer("/Battle save/Goth").is_some() && t.view.pointer("/Battle save/Units").is_none());
        t.set("/Slot 2/Goth", 1234.into()).unwrap();
        t.set("/Slot 2/Units/Anna/HP", 80.into()).unwrap();
        let new = t.to_bytes().unwrap();
        assert_eq!(new[5 * SECTOR + GOTH..][..2], 1234u16.to_le_bytes());
        assert_eq!(new[7 * SECTOR..], d[7 * SECTOR..]);
        assert_eq!(parse(&new).unwrap().view.pointer("/Slot 2/Units/Anna/HP").unwrap(), 80);
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut d = made();
        for at in [1, 2, 7] {
            d[at * SECTOR + 0x80] ^= 1;
        }
        assert!(!looks_like(&d) && !looks_like(&d[..0x8000]) && !looks_like(&[]));
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("game.sav", &made(), 10);
    }
}
