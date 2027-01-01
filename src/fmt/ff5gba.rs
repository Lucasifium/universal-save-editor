//! Final Fantasy V Advance for the Game Boy Advance (`.sav`, 32 KiB, or 64 KiB from some cartridge
//! readers): four slots of 0xab0 bytes from 0x60. A slot starts with a u32 sum of its u32s up to
//! 0xa84, then "GM". The four party members have records of 0x64 bytes from 0x08, the bag's item
//! numbers start at 0x198, their counts at 0x2a8, and the gil is at 0x510.
//!
//! The items have the numbers of the PlayStation release. The highest bit of a count belongs to the
//! number: it marks the few items that only this release has, which are left out.

use super::ff5ps1::{choices, ITEM_NAMES, NAMES};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Final Fantasy V Advance save";

const TITLE: &[u8] = b"FINAL FANTASY V";
const FIRST: usize = 0x60;
const SLOT: usize = 0xAB0;
const SUMMED: usize = 0xA84;
const PARTY: usize = 0x08;
const STRIDE: usize = 0x64;
const ITEMS: usize = 0x198;
const COUNTS: usize = 0x2A8;
const GIL: usize = 0x510;
/// Set in the count of an item whose number is over 255.
const HIGH: u8 = 0x80;

fn sum(slot: &[u8]) -> u32 {
    slot[4..SUMMED].chunks_exact(4).fold(0, |a, w| a.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])))
}

/// Where the used slots start, with their number.
fn slots(d: &[u8]) -> Vec<(usize, usize)> {
    if !matches!(d.len(), 0x8000 | 0x10000) || !d.starts_with(TITLE) {
        return vec![];
    }
    let used = |at: usize| {
        let s = &d[at..at + SLOT];
        s[4..].starts_with(b"GM\0\0") && s[..4] == sum(s).to_le_bytes()
    };
    (0..4).map(|i| (i + 1, FIRST + i * SLOT)).filter(|(_, at)| used(*at)).collect()
}

pub fn looks_like(d: &[u8]) -> bool {
    !slots(d).is_empty()
}

fn seal(d: &mut [u8], at: usize) {
    let sum = sum(&d[at..at + SLOT]);
    d[at..at + 4].copy_from_slice(&sum.to_le_bytes());
}

/// Makes the sums again, but not for a damaged slot, which the game must keep refusing.
fn fix(d: &mut Vec<u8>, old: &[u8]) {
    for (_, at) in slots(old) {
        seal(d, at);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let used = slots(d);
    if used.is_empty() {
        return Err(problem!(OtherFile, "not a Final Fantasy V Advance save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Slots in use"], used.len());
    let items = choices(0, 1..ITEM_NAMES.len());
    for (n, at) in used {
        let slot = format!("Slot {n}");
        b.ranged(&[&slot, "Gil"], at + GIL, Kind::U32, 0, 9_999_999);
        for i in 0..4 {
            let r = at + PARTY + i * STRIDE;
            let who = |i: usize| usize::from(d[at + PARTY + i * STRIDE] & 7);
            let name = NAMES.get(who(i)).map_or(format!("Character {}", i + 1), |n| (*n).to_string());
            let name = if (0..i).any(|k| who(k) == who(i)) { format!("{name} #{}", i + 1) } else { name };
            let p = |col| ["Party", &name, col].map(str::to_string);
            let mut row = |col, off, kind, lo, hi| {
                let p = p(col);
                b.ranged(&[&slot, &p[0], &p[1], &p[2]], r + off, kind, lo, hi);
            };
            row("Level", 2, Kind::U8, 1, 99);
            row("Experience", 4, Kind::U32, 0, 9_999_999);
            row("HP", 8, Kind::U16, 0, 9999);
            row("Max HP", 10, Kind::U16, 0, 9999);
            row("MP", 12, Kind::U16, 0, 999);
            row("Max MP", 14, Kind::U16, 0, 999);
        }
        for i in 0..COUNTS - ITEMS {
            let (id, count) = (usize::from(d[at + ITEMS + i]), d[at + COUNTS + i]);
            if count & HIGH != 0 || id != 0 && ITEM_NAMES.get(id).is_none_or(|n| n.is_empty()) {
                continue;
            }
            let key = format!("{:03}", i + 1);
            b.pick_from(&[&slot, "Inventory", &key, "Item"], at + ITEMS + i, Kind::U8, &items);
            b.ranged(&[&slot, "Inventory", &key, "Quantity"], at + COUNTS + i, Kind::U8, 0, 99);
        }
    }
    Ok(b.finish(KIND, Checksum::Against(fix)).with_note(crate::i18n::tx("Close the emulator first. Each slot's sum is rewritten on save.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Vec<u8> {
        let mut d = vec![0u8; 0x8000];
        d[..TITLE.len()].copy_from_slice(TITLE);
        for n in [0, 2] {
            let s = &mut d[FIRST + n * SLOT..][..SLOT];
            s[4..6].copy_from_slice(b"GM");
            for (i, who) in [0u8, 9, 4, 0x0B].into_iter().enumerate() {
                let r = &mut s[PARTY + i * STRIDE..];
                r[0] = who;
                r[2] = 10 + n as u8;
                r[8] = 100;
                r[10] = 120;
            }
            s[ITEMS..ITEMS + 3].copy_from_slice(&[0xE0, 0x02, 0x02]);
            s[COUNTS..COUNTS + 3].copy_from_slice(&[7, 1, 0x81]);
            seal(&mut d, FIRST + n * SLOT);
        }
        d
    }

    #[test]
    fn edits_the_right_slot() {
        let d = made();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert!(t.view.pointer("/Slot 2").is_none() && t.view.pointer("/Slot 1/Inventory/003").is_none());
        assert_eq!(t.view.pointer("/Slot 3/Party/Reina/Level").unwrap(), 12);
        assert_eq!(t.view.pointer("/Slot 1/Inventory/001/Item").unwrap(), "Potion");
        t.set("/Slot 3/Gil", 1234.into()).unwrap();
        let new = t.to_bytes().unwrap();
        assert_eq!(new[FIRST + 2 * SLOT + GIL..][..2], 1234u16.to_le_bytes());
        assert_eq!(new[..FIRST + 2 * SLOT], d[..FIRST + 2 * SLOT]);
        assert!(slots(&new).len() == 2);
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut d = made();
        d[FIRST + 0x20] ^= 1;
        d[FIRST + 2 * SLOT + 0x20] ^= 1;
        assert!(!looks_like(&d) && !looks_like(&d[..0x7000]) && !looks_like(&[]));
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("game.sav", &made(), 10);
    }
}
