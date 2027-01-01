//! Legend of Mana for the PlayStation: two 8 KiB blocks of plain data with the same sum as the
//! remaster, here at 0x33E0. The Lucre is at 0x1AC. The hero, the companion and the pet have
//! records of 0x250 bytes from 0x790 on: level, experience (three bytes), HP, and from 0x10 the
//! eight abilities in fixed point (one is 0x200).
//!
//! The places come from the published cheat list (almarsguides.com) and were worked out from
//! public saves.

use super::fields::{Builder, Checksum, Kind};
use super::legendofmana::sum_before;
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Legend of Mana (PlayStation) save";

const BLOCKS: usize = 2;
const LUCRE: usize = 0x1AC;
const CHARACTERS: usize = 0x790;
const STRIDE: usize = 0x250;
const SUM: usize = 0x33E0;

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, BLOCKS) && d[SUM..SUM + 4] == sum_before(d, SUM).to_le_bytes() && (0..3).all(|i| d[CHARACTERS + i * STRIDE] != 0)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Legend of Mana (PlayStation) save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Lucre"], LUCRE, Kind::U32, 0, 9_999_999);
    for (i, who) in WHO.iter().enumerate() {
        character(&mut b, who, CHARACTERS + i * STRIDE);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

pub(super) const WHO: [&str; 3] = ["Hero", "Companion", "Pet"];

/// The record of one character, the same in the remaster.
pub(super) fn character(b: &mut Builder, who: &str, at: usize) {
    b.ranged(&["Characters", who, "Level"], at, Kind::U8, 1, 99);
    b.ranged(&["Characters", who, "Experience"], at + 1, Kind::U24, 0, 999_999);
    b.ranged(&["Characters", who, "HP"], at + 4, Kind::U16, 1, 999);
    for (k, name) in ["Power", "Skill", "Defense", "Magic", "Stamina", "Spirit", "Charm", "Luck"].iter().enumerate() {
        b.bits(&["Stats", who, name], at + 0x10 + k * 2, Kind::U16, 9, 7, 0, 1, 99);
    }
}

fn fix(d: &mut Vec<u8>) {
    let v = sum_before(d, SUM);
    d[SUM..SUM + 4].copy_from_slice(&v.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_sum() {
        let mut d = vec![0u8; 0x4000];
        d[..4].copy_from_slice(b"SC\x12\x02");
        for i in 0..3 {
            d[CHARACTERS + i * STRIDE] = 7;
        }
        d[CHARACTERS + 0x10..CHARACTERS + 0x12].copy_from_slice(&0x0B34u16.to_le_bytes());
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Stats/Hero/Power").unwrap(), 5);
        doc.set("/Stats/Hero/Power", 99.into()).unwrap();
        doc.set("/Characters/Pet/Experience", 300_000.into()).unwrap();
        doc.set("/General/Lucre", 70_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        // The part below one stays.
        assert_eq!(out[CHARACTERS + 0x10..CHARACTERS + 0x12], 0xC734u16.to_le_bytes());
        let mut bad = out;
        bad[0x900] ^= 1;
        assert!(!looks_like(&bad));
    }
}
