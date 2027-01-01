//! Rayman 2 Forever (Game Boy Color) cartridge memory: "RAYMAN2", which slots are in use, then the
//! slots of 169 bytes: every bit of the sum of the slot's values turned over, and the values. The
//! fourth is the game's own copy of the slot played last. The facts are from Rayman Control Panel
//! (MIT).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Rayman 2 Forever save";

const MAGIC: &[u8] = b"RAYMAN2";
const FIRST: usize = 11;
const SLOT: usize = 169;
const SLOTS: usize = 3;
const CAGES: std::ops::Range<usize> = 14..52;
/// The lums worth one, then the ones worth ten.
const LUMS: std::ops::Range<usize> = 52..1076;
const BIG_LUMS: std::ops::Range<usize> = 1076..1332;

fn sum(slot: &[u8]) -> u8 {
    !slot[1..].iter().fold(0u8, |n, b| n.wrapping_add(*b))
}

fn used(d: &[u8]) -> impl Iterator<Item = usize> + '_ {
    (0..SLOTS).filter(|i| d[MAGIC.len() + i] != 0)
}

fn slot(i: usize) -> std::ops::Range<usize> {
    FIRST + i * SLOT..FIRST + (i + 1) * SLOT
}

pub fn looks(d: &[u8]) -> bool {
    (0x2000..=0x8000).contains(&d.len()) && d.starts_with(MAGIC) && d[7..FIRST].iter().all(|b| *b < 2) && used(d).next().is_some() && used(d).all(|i| sum(&d[slot(i)]) == d[slot(i).start])
}

fn seal(d: &mut Vec<u8>, was: &[u8]) {
    for i in (0..SLOTS).filter(|i| d[slot(*i)] != was[slot(*i)]).collect::<Vec<_>>() {
        d[slot(i).start] = sum(&d[slot(i)]);
        if was[slot(SLOTS)] == was[slot(i)] {
            d.copy_within(slot(i), slot(SLOTS).start);
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Rayman 2 Forever save").into());
    }
    let mut b = Builder::new(d);
    for i in used(d) {
        let (at, row) = (slot(i).start + 1, format!("Slot {}", i + 1));
        let set = |bits: std::ops::Range<usize>| bits.filter(|n| d[at + n / 8] >> (n % 8) & 1 == 1).count();
        b.bits(&["Saves", &row, "Lives"], at, Kind::U8, 0, 7, 0, 0, 127);
        b.bits(&["Saves", &row, "Level"], at + 1, Kind::U8, 0, 6, 0, 0, 32);
        b.info(&["Saves", &row, "Lums"], set(LUMS) + 10 * set(BIG_LUMS));
        b.info(&["Saves", &row, "Cages"], set(CAGES));
    }
    Ok(b.finish(KIND, Checksum::Against(seal)).with_note(crate::i18n::tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.extend([1, 0, 1, 0]);
        d.resize(0x8000, 0);
        for i in [0, 2] {
            d[slot(i)][1..4].copy_from_slice(&[0x80 | (36 - i as u8), 0b1100_0101, 1]);
            d[slot(i).start + 169 - 40] = 1;
            d[slot(i).start] = sum(&d[slot(i)]);
        }
        d.copy_within(slot(0), slot(SLOTS).start);
        d
    }

    #[test]
    fn lives_and_level_change_with_the_check() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Saves"]["Slot 1"], serde_json::json!({"Lives": 36, "Level": 5, "Lums": 1, "Cages": 3}));
        doc.set("/Saves/Slot 3/Lives", 99.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert!(looks(&new));
        assert_eq!(new[slot(2).start + 1], 0x80 | 99);
        assert_eq!(new.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        doc.set("/Saves/Slot 1/Level", 2.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(new[slot(0)], new[slot(SLOTS)]);
        assert!(doc.set("/Saves/Slot 1/Level", 33.into()).is_err());
        crate::edit_fuzz::edits_hold("rayman 2 gbc", &d, 20);
    }

    #[test]
    fn a_wrong_check_is_refused() {
        let mut d = sample();
        d[30] ^= 1;
        assert!(!looks(&d));
        assert!(!looks(&d[..100]));
    }
}
