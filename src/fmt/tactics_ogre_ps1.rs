//! Tactics Ogre: Let Us Cling Together (PlayStation) saves: one memory card block with nothing
//! packed. The army is kept as one list per value, each with 35 places, and the last byte is the
//! exclusive or of all the others.

use super::bytes::le16;
use super::fields::{Builder, Checksum, Kind};
use super::ps1;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Tactics Ogre (PlayStation) save";

const LEN: usize = 0x2000;
const UNITS: usize = 35;
const LEVEL: usize = 0x30C;
const EXPERIENCE: usize = 0x32F;
/// The first of the lists of 16-bit numbers, which follow each other in the order of `STATS`.
const STATS_AT: usize = 0x352;
const STATS: [&str; 10] = ["Max HP", "HP", "Max MP", "MP", "Strength", "Vitality", "Intelligence", "Mentality", "Agility", "Dexterity"];
const NAMES: usize = 0x7D5;
const NAME: usize = 17;
const GOTH: usize = 0xB1A;

fn title() -> Vec<u8> {
    // "TacticsOgre" in full-width letters.
    b"TacticsOgre".iter().flat_map(|c| if c.is_ascii_uppercase() { [0x82, c - b'A' + 0x60] } else { [0x82, c - b'a' + 0x81] }).collect()
}

fn xor(d: &[u8]) -> u8 {
    d.iter().fold(0, |a, b| a ^ b)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && ps1::is_save(d, 1) && d[4..].starts_with(&title()) && xor(d) == 0 && (0..UNITS).any(|i| used(d, i))
}

fn stat(list: usize, unit: usize) -> usize {
    STATS_AT + 2 * (UNITS * list + unit)
}

fn used(d: &[u8], unit: usize) -> bool {
    (1..=50).contains(&d[LEVEL + unit]) && le16(d, stat(0, unit)) > 0
}

/// Letters start at 0x21 (capitals) and 0x3B, and a zero ends the name.
fn name(d: &[u8], unit: usize) -> Option<String> {
    let raw = &d[NAMES + NAME * unit..][..NAME];
    let name: Option<String> = raw
        .iter()
        .take_while(|c| **c != 0)
        .map(|&c| match c {
            0x21..=0x3A => Some(char::from(b'A' + c - 0x21)),
            0x3B..=0x54 => Some(char::from(b'a' + c - 0x3B)),
            _ => None,
        })
        .collect();
    name.filter(|n| !n.is_empty())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Tactics Ogre save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Goth"], GOTH, Kind::U32, 0, 99_999_999);
    for i in (0..UNITS).filter(|i| used(d, *i)) {
        let row = match name(d, i) {
            Some(n) => format!("{}: {n}", i + 1),
            None => (i + 1).to_string(),
        };
        b.ranged(&["Army", &row, "Level"], LEVEL + i, Kind::U8, 1, 50);
        b.ranged(&["Army", &row, "Experience"], EXPERIENCE + i, Kind::U8, 0, 99);
        for (k, stat_name) in STATS.iter().enumerate() {
            // A unit without max HP is an empty place.
            b.ranged(&["Army", &row, stat_name], stat(k, i), Kind::U16, i64::from(k == 0), 999);
        }
    }
    let fix = Checksum::Custom(|d| {
        let end = d.len() - 1;
        d[end] = xor(&d[..end]);
    });
    Ok(b.finish(KIND, fix).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[..4].copy_from_slice(b"SC\x13\x01");
        let t = title();
        d[4..4 + t.len()].copy_from_slice(&t);
        for (i, name) in [(0, "Hero"), (34, "Guest")] {
            d[LEVEL + i] = 5;
            d[stat(0, i)] = 90;
            d[stat(1, i)] = 80;
            for (c, out) in name.bytes().zip(&mut d[NAMES + NAME * i..]) {
                *out = if c.is_ascii_uppercase() { c - b'A' + 0x21 } else { c - b'a' + 0x3B };
            }
        }
        d[LEN - 1] = xor(&d);
        d
    }

    #[test]
    fn the_army_can_be_changed() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Army"].as_object().unwrap().keys().collect::<Vec<_>>(), ["1: Hero", "35: Guest"]);
        doc.set("/Army/35: Guest/Dexterity", 300.into()).unwrap();
        doc.set("/Party/Goth", 123_456.into()).unwrap();
        assert!(doc.set("/Army/35: Guest/Max HP", 0.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!((le16(&out, 0x5C8 + 2 * 34), xor(&out)), (300, 0));
        assert_eq!(parse(&out).unwrap().view["Party"]["Goth"], 123_456);
    }

    #[test]
    fn other_files_are_refused() {
        let d = sample();
        let mut bad = d.clone();
        bad[0x700] ^= 1;
        assert!(!looks(&d[..LEN - 1]) && !looks(&bad) && !looks(&vec![0; LEN]));
        crate::edit_fuzz::edits_hold("sample", &d, 10);
    }
}
