//! Mario & Luigi: Superstar Saga for the Game Boy Advance (`.sav`, 8 KiB, or longer with nothing
//! behind it). Some emulators and cartridge readers keep every 8 bytes back to front, so those are
//! turned around for reading and turned back on save.
//!
//! "MALRPG" and which slot is the newest, then two slots of 0x6f8 bytes from 0x10. A slot starts
//! with a byte that isn't in the sum, the sum of its bytes from 4 on as one byte, and "AD". The
//! coins are a u16 at 0xa8. Mario's values start at 0x2e and Luigi's 0x3c further on: HP, highest HP
//! without and with gear, the same three for BP, and then each stat without and with gear.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Mario & Luigi: Superstar Saga save";

const LEN: usize = 0x2000;
const FIRST: usize = 0x10;
const SLOT: usize = 0x6F8;
const COINS: usize = 0xA8;
const BROTHERS: [(&str, usize); 2] = [("Mario", 0x2E), ("Luigi", 0x6A)];
const LEVEL: usize = 0x22;
/// The values with a second one behind them that counts the gear in.
const STATS: [(&str, usize); 6] = [("Max HP", 2), ("Max BP", 8), ("Power", 12), ("Speed", 16), ("Defense", 20), ("Stache", 24)];

fn turned(d: &[u8]) -> Vec<u8> {
    d.chunks(8).flat_map(|c| c.iter().rev().copied()).collect()
}

/// The first 8 KiB the way the game has them, and whether they had to be turned around.
fn plain(d: &[u8]) -> Option<(Vec<u8>, bool)> {
    let d = d.get(..LEN)?;
    if d.starts_with(b"MALRPG") {
        Some((d.to_vec(), false))
    } else if d[2..].starts_with(b"GPRLAM") {
        Some((turned(d), true))
    } else {
        None
    }
}

fn put_back(outer: &[u8], new: &[u8]) -> Vec<u8> {
    let new = if outer.starts_with(b"MALRPG") { new.to_vec() } else { turned(new) };
    [&new, &outer[LEN..]].concat()
}

fn sum(slot: &[u8]) -> u8 {
    slot[4..].iter().fold(0, |a, b| a.wrapping_add(*b))
}

/// The slots in use: their number and place.
fn slots(d: &[u8]) -> Vec<(usize, usize)> {
    (0..2).map(|i| (i + 1, FIRST + i * SLOT)).filter(|(_, at)| d[at + 2..].starts_with(b"AD") && d[at + 1] == sum(&d[*at..at + SLOT])).collect()
}

pub fn looks_like(d: &[u8]) -> bool {
    plain(d).is_some_and(|(d, _)| !slots(&d).is_empty())
}

fn short(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

/// Moves the values with gear as far as the ones without, and makes the sums again.
fn seal(d: &mut Vec<u8>, old: &[u8]) {
    for (_, at) in slots(old) {
        for (_, brother) in BROTHERS {
            for (_, stat) in STATS {
                let at = at + brother + stat;
                let (was, now) = (short(old, at), short(d, at));
                if was != now {
                    let full = (i32::from(short(old, at + 2)) + i32::from(now) - i32::from(was)).clamp(0, 999) as u16;
                    d[at + 2..at + 4].copy_from_slice(&full.to_le_bytes());
                }
            }
        }
        d[at + 1] = sum(&d[at..at + SLOT]);
    }
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let (d, _) = plain(file).ok_or("This is not a Mario & Luigi: Superstar Saga save.")?;
    let used = slots(&d);
    if used.is_empty() {
        return Err("There is no saved game in this file.".into());
    }
    let mut b = Builder::new(&d);
    b.inside(file, put_back);
    b.info(&["Info", "Slots in use"], used.len());
    for (number, at) in used {
        let slot = format!("Slot {number}");
        let most = |at: usize, cap: i64| cap.max(i64::from(short(&d, at)));
        b.ranged(&[&slot, "Coins"], at + COINS, Kind::U16, 0, most(at + COINS, 9999));
        for (name, brother) in BROTHERS {
            let at = at + brother;
            b.info(&[&slot, "Brothers", name, "Level"], d[at + LEVEL]);
            b.ranged(&[&slot, "Brothers", name, "HP"], at, Kind::U16, 0, most(at, 999));
            b.ranged(&[&slot, "Brothers", name, "BP"], at + 6, Kind::U16, 0, most(at + 6, 999));
            for (stat, i) in STATS {
                b.ranged(&[&slot, "Brothers", name, stat], at + i, Kind::U16, 1, most(at + i, 999));
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Against(seal)).with_note(crate::i18n::tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0xFF; LEN];
        d[..FIRST + SLOT].fill(0);
        d[..7].copy_from_slice(b"MALRPG\x01");
        let slot = &mut d[FIRST..FIRST + SLOT];
        slot[2..4].copy_from_slice(b"AD");
        slot[COINS] = 200;
        for (_, brother) in BROTHERS {
            slot[brother + LEVEL] = 12;
            for i in 0..14 {
                slot[brother + 2 * i] = 40 + i as u8;
            }
        }
        slot[1] = sum(slot);
        d
    }

    #[test]
    fn both_byte_orders_open_and_the_gear_stays_counted_in() {
        let d = sample();
        for file in [d.clone(), turned(&d), [d.clone(), vec![0; 0xE000]].concat()] {
            let mut doc = parse(&file).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), file);
            assert_eq!(doc.view.pointer("/Slot 1/Brothers/Luigi/Power").unwrap(), 46);
            doc.set("/Slot 1/Brothers/Luigi/Power", 146.into()).unwrap();
            doc.set("/Slot 1/Coins", 9999.into()).unwrap();
            assert!(doc.set("/Slot 1/Coins", 10_000.into()).is_err());
            let new = doc.to_bytes().unwrap();
            assert_eq!(new.len(), file.len());
            let (new, _) = plain(&new).unwrap();
            assert_eq!(slots(&new).len(), 1);
            assert_eq!((short(&new, FIRST + 0x6A + 12), short(&new, FIRST + 0x6A + 14)), (146, 147));
        }
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut d = sample();
        d[0x100] ^= 1;
        assert!(!looks_like(&d) && !looks_like(b"MALRPG") && !looks_like(&vec![0; LEN]));
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("game.sav", &sample(), 10);
    }
}
