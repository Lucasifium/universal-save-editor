//! Xenogears for the PlayStation: one 8 KiB block per save. Each party member has 0xA4 bytes from
//! 0x3CC on, in a fixed order, and the last byte is the sum of all bytes from 0x100 up to it.
//!
//! The places follow from the memory addresses in the cheat lists on almarsguides.com.

use super::fields::{Builder, Checksum, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Xenogears (PlayStation) save";

const PARTY: usize = 0x3CC;
const STRIDE: usize = 0xA4;
/// Citan and Emeralda have two records each: with and without the sword, and as child and adult.
const NAMES: [&str; 11] = ["Fei", "Elly", "Citan", "Bart", "Billy", "Rico", "Emeralda", "Chu-Chu", "Maria", "Citan (with sword)", "Emeralda (adult)"];
const LEVEL: usize = 0x26;
const GOLD: usize = 0x1228;
const GOLD_MAX: i64 = 9_999_999;
const SUM: usize = 0x1FFF;

fn sum(d: &[u8]) -> u8 {
    d[0x100..SUM].iter().fold(0, |a: u8, &b| a.wrapping_add(b))
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).to_ascii_uppercase().starts_with("XENOGEARS") && d[SUM] == sum(d) && (0..NAMES.len()).all(|i| (1..=99).contains(&d[PARTY + i * STRIDE + LEVEL]))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Xenogears save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Gold"], GOLD, Kind::U32, 0, GOLD_MAX);
    for (i, who) in NAMES.iter().enumerate() {
        let at = PARTY + i * STRIDE;
        b.ranged(&["Party", who, "Level"], at + LEVEL, Kind::U8, 1, 99);
        b.ranged(&["Party", who, "Experience to next level"], at + 8, Kind::U32, 1, 99_999_999);
        // The record holds this twice (as it does the experience earned, at 0 and 4). The second is the one that
        // adds up with the experience earned to the next level's threshold, so both are written.
        b.mirror(&["Party", who, "Experience to next level"], at + 12);
        for (name, off, max) in [("HP", 0x10, 999), ("Max HP", 0x12, 999), ("EP", 0x14, 99), ("Max EP", 0x16, 99)] {
            b.ranged(&["Party", who, name], at + off, Kind::U16, 0, max);
        }
        for (name, off) in [("Attack", 0x1C), ("Defense", 0x1D), ("Agility", 0x1E), ("Ether", 0x1F), ("Ether defense", 0x20), ("Accuracy", 0x22), ("Evasion", 0x23)] {
            b.ranged(&["Stats", who, name], at + off, Kind::U8, 0, 255);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    d[SUM] = sum(d);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_sum() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        d[4..13].copy_from_slice(b"XENOGEARS");
        for i in 0..NAMES.len() {
            d[PARTY + i * STRIDE + LEVEL] = 5;
            d[PARTY + i * STRIDE + 8] = 1;
        }
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/General/Gold", 5000.into()).unwrap();
        doc.set("/Party/Elly/Level", 99.into()).unwrap();
        doc.set("/Party/Bart/Experience to next level", 7.into()).unwrap();
        doc.set("/Stats/Emeralda (adult)/Evasion", 200.into()).unwrap();
        assert!(doc.set("/Party/Fei/Max HP", 1000.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!(out[PARTY + 3 * STRIDE + 8..PARTY + 3 * STRIDE + 16], [7, 0, 0, 0, 7, 0, 0, 0]);
        assert_eq!((out[GOLD], out[PARTY + STRIDE + LEVEL], out[0xA34 + 0x23]), (0x88, 99, 200));
        d[SUM] ^= 1;
        assert!(!looks_like(&d));
    }
}
