//! Rogue Galaxy for the PlayStation 2 (all releases but the first Japanese one): the save folder's own file is one save,
//! a copy of the game's memory of 113,664 bytes without a checksum. Zehn is at 0x707C, hunter
//! points at 0x7088, and each of the eight party members starts with a mark and their number.
//!
//! The order of the values comes from the cheat code list on almarsguides.com (facts).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Rogue Galaxy (PlayStation 2) save";

const LEN: usize = 113_664;
const ZEHN: usize = 0x707C;
const HUNTER_POINTS: usize = 0x7088;
/// The game's marks before Jaster and before everyone else.
const MARKS: [u32; 2] = [1003, 1002];

/// Where a party member's level is; their mark and number are the two words before it.
fn member(k: usize) -> usize {
    if k == 0 {
        0x2BA4
    } else {
        0x2BAC + k * 0x6C0
    }
}

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

pub fn looks_like(d: &[u8]) -> bool {
    d.len() == LEN && (0..8).all(|k| (1..=99).contains(&u32_at(d, member(k))) && u32_at(d, member(k) - 8) == MARKS[k.min(1)] && u32_at(d, member(k) - 4) as usize == k)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Rogue Galaxy save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["General", "Zehn"], ZEHN, Kind::U32, 0, 99_999_999);
    b.ranged(&["General", "Hunter points"], HUNTER_POINTS, Kind::U32, 0, 9_999_999);
    for k in 0..8 {
        let o = member(k);
        let who = if k == 0 { "Jaster".to_string() } else { format!("#{}", k + 1) };
        b.ranged(&["Party", &who, "Level"], o, Kind::U32, 1, 99);
        b.ranged(&["Party", &who, "HP"], o + 4, Kind::U32, 0, 999);
        b.ranged(&["Party", &who, "Max HP"], o + 12, Kind::U32, 1, 999);
        b.ranged(&["Party", &who, "AP"], o + 8, Kind::U32, 0, 999);
        // Every value is kept twice, as learned and with what the member wears; they are the same
        // when nothing adds to it. Where the second is higher it keeps its lead over the first.
        if u32_at(d, o + 12) == u32_at(d, o + 16) {
            b.mirror(&["Party", &who, "Max HP"], o + 16);
        }
        for (label, off) in [("Max AP", 0x14), ("Defense", 0x1C), ("Strength", 0x20), ("Vitality", 0x24), ("Aim", 0x28)] {
            b.ranged(&["Party", &who, label], o + off, Kind::U16, 0, 999);
            let (first, second) = (u16_at(d, o + off), u16_at(d, o + off + 2));
            if second >= first {
                b.mirror_less(&["Party", &who, label], o + off + 2, i64::from(first) - i64::from(second));
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first. The party members after Jaster are numbered in the order the game keeps them. Their level and HP tell you who is who.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn party_and_zehn() {
        let mut d = vec![0u8; LEN];
        for k in 0..8 {
            let o = member(k);
            d[o - 8..o - 4].copy_from_slice(&MARKS[k.min(1)].to_le_bytes());
            d[o - 4] = k as u8;
            d[o] = 10 + k as u8;
            d[o + 12] = 90;
            d[o + 16] = 95;
            d[o + 0x1C] = 39;
            d[o + 0x1E] = 49;
        }
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Party/#8/Level").unwrap(), 17);
        doc.set("/General/Zehn", 500.into()).unwrap();
        doc.set("/Party/#2/Strength", 77.into()).unwrap();
        doc.set("/Party/#2/Max HP", 100.into()).unwrap();
        doc.set("/Party/#2/Defense", 60.into()).unwrap();
        let (out, o) = (doc.to_bytes().unwrap(), member(1));
        assert_eq!((u32_at(&out, ZEHN), out[o + 0x20], out[o + 0x22], out[o + 12], out[o + 16]), (500, 77, 77, 100, 95));
        assert_eq!((out[o + 0x1C], out[o + 0x1E]), (60, 70));
        d[member(3) - 4] = 9;
        assert!(!looks_like(&d));
    }
}
