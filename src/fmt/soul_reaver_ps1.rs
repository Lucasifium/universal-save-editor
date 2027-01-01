//! Legacy of Kain: Soul Reaver for the PlayStation: three 8 KiB blocks. The last four bytes are
//! the u32s before them added up, combined (XOR) with 0x1234567A.
//!
//! The world is a list of records, each led by its kind and its length in u32s. Raziel's own is
//! kind 5 with 7 of them, somewhere in the file: a u32 of ability bits, the plane, the health
//! level, the health pieces, then two u16s for the glyph power and its maximum.
//!
//! The records, bits and limits follow the soul-re project (github.com/fmil95/soul-re, MIT).

use super::fields::{Builder, Checksum, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Soul Reaver (PlayStation) save";

const BLOCKS: usize = 3;
const SUM: usize = BLOCKS * 0x2000 - 4;
const HEAD: usize = 0x200;
const LEN: usize = 0x1C;

const ABILITIES: [(&str, u32); 7] = [
    ("Pass Through Barriers", 0),
    ("Wall Crawling", 1),
    ("Force Projectile", 2),
    ("Soul Reaver", 3),
    ("Swim", 4),
    ("Constrict", 5),
    ("Fire Reaver", 15),
];
const GLYPHS: [(&str, u32); 7] = [("Force", 18), ("Stone", 19), ("Sound", 20), ("Water", 21), ("Sunlight", 22), ("Fire", 23), ("Shift", 24)];

fn sum(d: &[u8]) -> u32 {
    d[..SUM].chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).fold(0, u32::wrapping_add) ^ 0x1234_567A
}

/// Where Raziel's record is, when there is just one that can be it.
fn raziel(d: &[u8]) -> Option<usize> {
    let fits = |r: &[u8]| {
        let n = |at: usize| u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]);
        r[..2] == [5, 7] && (1..=2).contains(&n(8)) && (1..=4).contains(&n(12)) && n(16) <= 15 && n(20) & 0xFFFF <= 99 && n(20) >> 16 <= 99
    };
    let mut found = (HEAD..SUM - LEN).step_by(4).filter(|&at| fits(&d[at..at + LEN]));
    found.next().filter(|_| found.next().is_none())
}

pub fn looks(d: &[u8]) -> bool {
    is_save(d, BLOCKS) && title(d).starts_with("Legacy Of Kain") && d[SUM..] == sum(d).to_le_bytes() && raziel(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = Some(d).filter(|d| looks(d)).and_then(raziel).ok_or(problem!(OtherFile, "not a Soul Reaver (PlayStation) save"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Raziel", "Health level"], at + 12, Kind::U32, 1, 4);
    b.ranged(&["Raziel", "Health pieces"], at + 16, Kind::U32, 0, 15);
    b.ranged(&["Raziel", "Glyph power"], at + 20, Kind::U16, 0, 52);
    b.ranged(&["Raziel", "Max glyph power"], at + 22, Kind::U16, 0, 52);
    for (group, list) in [("Abilities", ABILITIES), ("Glyphs", GLYPHS)] {
        for (name, bit) in list {
            b.tick(&[group, name], at + 4, Kind::U32, bit);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    let v = sum(d);
    d[SUM..].copy_from_slice(&v.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Vec<u8> {
        let mut d = vec![0u8; BLOCKS * 0x2000];
        d[..4].copy_from_slice(b"SC\x13\x03");
        // The title is in full-width letters.
        for (i, c) in "Legacy Of Kain".bytes().enumerate() {
            let w: u16 = match c {
                b' ' => 0x8140,
                b'A'..=b'Z' => 0x8260 + u16::from(c - b'A'),
                _ => 0x8281 + u16::from(c - b'a'),
            };
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        let r = [0x0705u32, 0x011C_0C0F, 1, 2, 8, 0x0010_0010, 0x13FFF];
        for (i, x) in r.iter().enumerate() {
            d[0x37B0 + i * 4..0x37B4 + i * 4].copy_from_slice(&x.to_le_bytes());
        }
        fix(&mut d);
        d
    }

    #[test]
    fn values_and_sum() {
        let d = made();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Raziel/Health pieces"), Some(&8.into()));
        assert_eq!((doc.view.pointer("/Abilities/Swim"), doc.view.pointer("/Glyphs/Shift")), (Some(&false.into()), Some(&true.into())));
        *doc.view.pointer_mut("/Abilities/Swim").unwrap() = true.into();
        *doc.view.pointer_mut("/Raziel/Max glyph power").unwrap() = 52.into();
        let new = doc.to_bytes().unwrap();
        assert!(looks(&new));
        assert_eq!((new[0x37B4], new[0x37C6]), (0x1F, 52));
        crate::edit_fuzz::edits_hold(KIND, &d, 30);
    }

    #[test]
    fn other_saves_are_not_it() {
        let d = made();
        let mut bad = d.clone();
        bad[0x3000] = 1;
        assert!(looks(&d) && !looks(&bad) && !looks(&d[..0x4000]));
        // Two records that could be it: neither is taken.
        bad.copy_within(0x37B0..0x37CC, 0x3000);
        fix(&mut bad);
        assert!(!looks(&bad));
    }
}
