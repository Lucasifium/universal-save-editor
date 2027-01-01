//! Digimon World 3 for the PlayStation (Digimon World 2003 in Europe): four 8 KiB blocks. Two
//! parts of the save start with a check byte, the exclusive or of the part from its fourth byte
//! on: the summary for the load screen at 0x200 and the game itself at 0x300. The money is at
//! 0x36C, the three partners in the party (by number, from 0) at 0x370, and eight records of
//! 0x3DC bytes, one per partner, start at 0xA60. The summary keeps its own copy of the money at
//! 0x228 and of the three party partners' levels at 0x244.
//!
//! The places come from the published cheat list (almarsguides.com) and were worked out from
//! public saves. The game has no Stone element and no Magic stat: the third element is Ice and
//! the sixth stat Charisma. The six stats are stored as the status screen lists them: Strength,
//! Defense, Spirit, Wisdom, Speed, Charisma.

use super::fields::{Builder, Checksum, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Digimon World 3 save";

const BLOCKS: usize = 4;
const SUMMARY: usize = 0x200;
const GAME: usize = 0x300;
const BITS: usize = 0x36C;
const PARTY: usize = 0x370;
const SUMMARY_BITS: usize = 0x228;
const SUMMARY_LEVELS: usize = 0x244;
const PARTNERS: usize = 0xA60;
const STRIDE: usize = 0x3DC;
const NAMES: [&str; 8] = ["Kotemon", "Kumamon", "Monmon", "Agumon", "Veemon", "Guilmon", "Renamon", "Patamon"];

/// Where the part at `GAME` ends; the European one is a little longer.
fn end(d: &[u8]) -> Option<usize> {
    if !is_save(d, BLOCKS) || &d[SUMMARY + 4..SUMMARY + 7] != b"DMW" {
        return None;
    }
    match d[SUMMARY + 2] {
        3 => Some(0x29BC),
        4 => Some(0x29C8),
        _ => None,
    }
}

fn check(part: &[u8]) -> u8 {
    part[3..].iter().fold(0, |x, b| x ^ b)
}

pub fn looks_like(d: &[u8]) -> bool {
    end(d).is_some_and(|end| d[SUMMARY] == check(&d[SUMMARY..GAME]) && d[GAME] == check(&d[GAME..end]))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Digimon World 3 save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    // The game never holds more than this.
    b.ranged(&["General", "Bits"], BITS, Kind::U32, 0, 9_999_999);
    for (i, who) in NAMES.iter().enumerate() {
        let at = PARTNERS + i * STRIDE;
        b.ranged(&["Partners", who, "Level"], at + 0x24, Kind::U16, 1, 99);
        b.ranged(&["Partners", who, "Experience"], at + 0x20, Kind::U32, 0, 9_999_999);
        for (k, name) in ["HP", "Max HP", "MP", "Max MP"].iter().enumerate() {
            b.ranged(&["Partners", who, name], at + 0x28 + k * 2, Kind::U16, 0, 9999);
        }
        for (k, name) in ["Strength", "Defense", "Spirit", "Wisdom", "Speed", "Charisma"].iter().enumerate() {
            b.ranged(&["Stats", who, name], at + 0x30 + k * 2, Kind::U16, 0, 999);
        }
        for (k, name) in ["Fire", "Water", "Ice", "Wind", "Lightning", "Machine", "Dark"].iter().enumerate() {
            b.ranged(&["Resistances", who, name], at + 0x3C + k * 2, Kind::U16, 0, 999);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    if let Some(end) = end(d) {
        // The load screen's copies of the money and of the party's levels.
        d.copy_within(BITS..BITS + 4, SUMMARY_BITS);
        for k in 0..3 {
            let who = super::bytes::le32(d, PARTY + 4 * k) as usize;
            if who < NAMES.len() {
                let at = PARTNERS + who * STRIDE + 0x24;
                d.copy_within(at..at + 2, SUMMARY_LEVELS + 2 * k);
            }
        }
        d[SUMMARY] = check(&d[SUMMARY..GAME]);
        d[GAME] = check(&d[GAME..end]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_check() {
        let mut d = vec![0u8; 0x8000];
        d[..4].copy_from_slice(b"SC\x13\x04");
        for at in [SUMMARY, GAME] {
            d[at + 2] = 3;
        }
        d[SUMMARY + 4..SUMMARY + 7].copy_from_slice(b"DMW");
        for i in 0..NAMES.len() {
            d[PARTNERS + i * STRIDE + 0x24] = 5;
        }
        // The party: Patamon, then Kotemon, and one place left empty.
        d[PARTY] = 7;
        d[PARTY + 8..PARTY + 12].fill(0xFF);
        // What lies behind the part does not count.
        d[0x29C0] = 7;
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/General/Bits", 70_000.into()).unwrap();
        doc.set("/Partners/Patamon/Level", 60.into()).unwrap();
        doc.set("/Resistances/Agumon/Dark", 300.into()).unwrap();
        doc.set("/Stats/Kotemon/Speed", 500.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        assert_eq!(out[PARTNERS + 7 * STRIDE + 0x24], 60);
        // Speed is the fifth of the six stats.
        assert_eq!(out[PARTNERS + 0x38..PARTNERS + 0x3A], 500u16.to_le_bytes());
        assert_eq!(super::super::bytes::le32(&out, SUMMARY_BITS), 70_000);
        assert_eq!(out[SUMMARY_LEVELS..SUMMARY_LEVELS + 6], [60, 0, 5, 0, 0, 0]);
        assert_eq!(out[SUMMARY], check(&out[SUMMARY..GAME]));
        let mut bad = out;
        bad[0x1000] ^= 1;
        assert!(!looks_like(&bad));
    }
}
