//! Dragon Warrior VII for the PlayStation: one 8 KiB block. Every 128-byte frame from 0x200 on
//! holds 124 bytes of the save and their CRC-32; a frame the game never wrote stays blank.
//! With the checks taken out, six character records of 0x120 bytes start at 0xBFC and the gold,
//! the gold in the bank and the casino coins are at 0x12EC.
//!
//! The places come from the published cheat list (almarsguides.com) and were worked out from
//! public saves.

use super::fields::{Builder, Checksum, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Dragon Warrior VII save";

const FRAMES: usize = 0x200;
const FRAME: usize = 0x80;
const BODY: usize = 0x7C;
const CHARACTERS: usize = 0xBFC;
const STRIDE: usize = 0x120;
const MONEY: usize = 0x12EC;
const NAMES: [&str; 6] = ["Hero", "Kiefer", "Maribel", "Gabo", "Aira", "Melvin"];
const MOST: i64 = 9_999_999;
/// A character at level 99 can have more than `MOST` experience.
const MOST_EXPERIENCE: i64 = 99_999_999;

/// Where byte `o` of the save lies in the file.
const fn place(o: usize) -> usize {
    FRAMES + o / BODY * FRAME + o % BODY
}

/// The frames with the characters and the money.
fn frames() -> impl Iterator<Item = usize> {
    (CHARACTERS / BODY..=MONEY / BODY).map(|n| FRAMES + n * FRAME)
}

fn check(d: &[u8], at: usize) -> [u8; 4] {
    super::crc32_bzip2(&d[at..at + BODY]).to_le_bytes()
}

fn blank(d: &[u8], at: usize) -> bool {
    d[at..at + FRAME].iter().all(|b| *b == 0)
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).starts_with("DW7") && !blank(d, FRAMES + CHARACTERS / BODY * FRAME) && frames().all(|at| blank(d, at) || d[at + BODY..at + FRAME] == check(d, at))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Dragon Warrior VII save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    for (i, name) in ["Gold", "Gold in the bank", "Casino coins"].iter().enumerate() {
        b.ranged(&["General", name], place(MONEY + i * 4), Kind::U32, 0, MOST);
    }
    for (i, who) in NAMES.iter().enumerate() {
        let at = |o: usize| place(CHARACTERS + i * STRIDE + o);
        // A character who has not joined yet has no name and level 0.
        if d[at(0)] == 0 || !(1..=99).contains(&d[at(0x1C)]) {
            continue;
        }
        b.ranged(&["Characters", who, "Level"], at(0x1C), Kind::U32, 1, 99);
        b.ranged(&["Characters", who, "Experience"], at(0x20), Kind::U32, 0, MOST_EXPERIENCE);
        // Three values of ten bits share each word. The maximums and the stats are kept without
        // what the class adds, so the HP of a character at full health can be above the maximum here.
        for (table, name, word, n) in [
            ("Characters", "HP", 0, 2),
            ("Characters", "Max HP", 0, 0),
            ("Characters", "MP", 1, 0),
            ("Characters", "Max MP", 0, 1),
            ("Stats", "Strength", 1, 1),
            ("Stats", "Agility", 1, 2),
            ("Stats", "Resilience", 2, 0),
            ("Stats", "Wisdom", 2, 1),
            ("Stats", "Style", 2, 2),
        ] {
            b.bits(&[table, who, name], at(0x2C + word * 4), Kind::U32, n * 10, 10, 0, 0, 999);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    for at in frames() {
        if !blank(d, at) {
            let v = check(d, at);
            d[at + BODY..at + FRAME].copy_from_slice(&v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_checks() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x13\x01");
        for (i, c) in [0x8263u16, 0x8276, 0x8256].iter().enumerate() {
            d[4 + i * 2..6 + i * 2].copy_from_slice(&c.to_be_bytes());
        }
        for i in [0, 2] {
            let at = CHARACTERS + i * STRIDE;
            d[place(at)] = 0x82;
            d[place(at + 0x1C)] = 7;
            d[place(at + 0x2C)..place(at + 0x2C) + 4].copy_from_slice(&(120u32 | 45 << 10 | 88 << 20).to_le_bytes());
        }
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Characters/Hero/Max MP").unwrap(), 45);
        assert_eq!(doc.view.pointer("/Characters/Maribel/HP").unwrap(), 88);
        assert!(doc.view.pointer("/Characters/Kiefer").is_none());
        doc.set("/Characters/Hero/Max HP", 999.into()).unwrap();
        doc.set("/Stats/Maribel/Style", 50.into()).unwrap();
        doc.set("/General/Casino coins", 5000.into()).unwrap();
        doc.set("/Characters/Hero/Experience", 11_405_859.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        assert_eq!(out[place(MONEY + 8)..place(MONEY + 8) + 2], 5000u16.to_le_bytes());
        let mut bad = out.clone();
        bad[place(CHARACTERS + 0x1C)] ^= 1;
        assert!(!looks_like(&bad));
    }
}
