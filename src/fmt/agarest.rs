//! Agarest: Generations of War (`Agarest<NN>.sav`): plain numbers at fixed places, closed by the
//! sum of all the ones before it.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashSet;

const LEN: usize = 0x67784;
const SUM: usize = LEN - 4;
const GOLD: usize = 0x63258;
const TP: usize = 0x6325C;
const EP: usize = 0x63264;

const PEOPLE: usize = 0x12A0;
const PERSON: usize = 0xF54;
const COUNT: usize = 36;
const LEVEL: usize = 0x160;
const EXPERIENCE: usize = 0x168;
const HP: usize = 0x174;
const MAX_HP: usize = 0x180;
const STATS: usize = 0x188;
/// The stats and Max HP are kept again this far on, with the equipment added.
const EQUIPPED: usize = 0x28;
const HP_EQUIPPED: usize = 0x24;
const STAT_NAMES: [&str; 5] = ["STR", "VIT", "AGI", "INT", "LUK"];

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn sum(d: &[u8]) -> u32 {
    d[..SUM].chunks_exact(4).fold(0, |n, b| n.wrapping_add(u32::from_le_bytes([b[0], b[1], b[2], b[3]])))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && u32_at(d, SUM) == sum(d)
}

fn name(d: &[u8], at: usize) -> Option<&str> {
    let raw = &d[at..at + 20];
    let text = std::str::from_utf8(&raw[..raw.iter().position(|c| *c == 0)?]).ok()?;
    (text.len() > 1 && text.starts_with(|c: char| c.is_ascii_uppercase()) && !text.contains(char::is_control)).then_some(text)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not an Agarest save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Gold"], GOLD, Kind::U32, 0, 99_999_999);
    b.ranged(&["Party", "TP"], TP, Kind::U32, 0, 9_999_999);
    b.ranged(&["Party", "EP"], EP, Kind::U32, 0, 99_999_999);
    let mut seen = HashSet::new();
    for at in (0..COUNT).map(|i| PEOPLE + i * PERSON) {
        let Some(who) = name(d, at).filter(|who| u32_at(d, at + LEVEL) > 0 && seen.insert(*who)) else { continue };
        b.ranged(&["Characters", who, "Level"], at + LEVEL, Kind::U32, 1, 100);
        b.ranged(&["Characters", who, "Experience"], at + EXPERIENCE, Kind::U32, 0, 9_999_999);
        b.ranged(&["Characters", who, "HP"], at + HP, Kind::U32, 0, 99_999);
        let more = |place: usize, equipped: usize| i64::from(u32_at(d, place)) - i64::from(u32_at(d, equipped));
        let (place, equipped) = (at + MAX_HP, at + MAX_HP + HP_EQUIPPED);
        // Gear can lower a value, and the copy with gear never goes below zero.
        b.ranged(&["Characters", who, "Max HP"], place, Kind::U32, more(place, equipped).max(1), 99_999);
        b.mirror_less(&["Characters", who, "Max HP"], equipped, more(place, equipped));
        for (i, stat) in STAT_NAMES.iter().enumerate() {
            let (place, equipped) = (at + STATS + i * 4, at + STATS + EQUIPPED + i * 4);
            b.ranged(&["Stats", who, stat], place, Kind::U32, more(place, equipped).max(1), 999);
            b.mirror_less(&["Stats", who, stat], equipped, more(place, equipped));
        }
    }
    if seen.is_empty() {
        return Err("no characters in this save".into());
    }
    Ok(b.finish("Agarest: Generations of War save", Checksum::Custom(|d| {
        let n = sum(d);
        d[SUM..].copy_from_slice(&n.to_le_bytes());
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(d: &mut [u8], at: usize, n: u32) {
        d[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }

    fn save() -> Vec<u8> {
        let mut d = vec![0; LEN];
        put(&mut d, GOLD, 5_000);
        put(&mut d, EP, 70);
        for (i, who) in ["Ellis", "Rex"].iter().enumerate() {
            let at = PEOPLE + i * PERSON;
            d[at..at + who.len()].copy_from_slice(who.as_bytes());
            put(&mut d, at + LEVEL, 12);
            put(&mut d, at + HP, 300);
            put(&mut d, at + MAX_HP, 400);
            put(&mut d, at + MAX_HP + HP_EQUIPPED, 440);
            for k in 0..5 {
                put(&mut d, at + STATS + k * 4, 10 + k as u32);
                put(&mut d, at + STATS + EQUIPPED + k * 4, 15 + k as u32);
            }
        }
        let n = sum(&d);
        put(&mut d, SUM, n);
        d
    }

    #[test]
    fn gold_and_characters_can_be_changed() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Party/Gold", 99_999.into()).unwrap();
        doc.set("/Characters/Rex/Max HP", 500.into()).unwrap();
        doc.set("/Stats/Ellis/INT", 50.into()).unwrap();
        assert!(doc.set("/Characters/Rex/Level", 101.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(u32_at(&out, PEOPLE + PERSON + MAX_HP + HP_EQUIPPED), 540);
        assert_eq!(u32_at(&out, PEOPLE + STATS + EQUIPPED + 12), 55);
        assert_eq!(parse(&out).unwrap().view.pointer("/Stats/Ellis/INT").unwrap(), 50);
    }

    #[test]
    fn a_changed_or_short_file_is_not_opened() {
        let mut d = save();
        assert!(!looks(&d[..LEN - 4]));
        d[GOLD] ^= 1;
        assert!(!looks(&d));
        assert!(parse(&d).is_err());
        assert!(!looks(&[]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
