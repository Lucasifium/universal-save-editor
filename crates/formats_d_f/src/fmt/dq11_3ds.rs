//! Dragon Quest XI (3DS) saves (`Data0` to `Data2`): 51,376 little-endian bytes, the characters in
//! records of 0x200 from the start, and a CRC-32 near the end.
//!
//! Layout after turtle-insect/dq11_3ds (GPL-3.0; see THIRD_PARTY_NOTICES.md).

use super::bytes::{u32_at, utf16_text};
use super::fields::{unique, Builder, Checksum, Kind};
use super::sums::crc32;
use crate::tree::TreeDoc;

pub const KIND: &str = "Dragon Quest XI (3DS) save";

const SIZE: usize = 0xc8b0;
const SUM: usize = 0xc8ac;
const SUMMED: usize = 0xc8a8;
const CHARACTER_LEN: usize = 0x200;
/// The party and those who join for a while. The records after these are their other selves.
const CHARACTERS: usize = 11;

const GENERAL: [(&str, usize); 9] = [
    ("Gold", 0x3e28), ("Gold in the bank", 0x6584), ("Gold earned in total", 0x3e2c), ("Casino tokens", 0x6ff4), ("Mini Medals", 0x6fe4),
    ("Mini Medals found in total", 0x6fe8), ("Mini Medals handed in", 0x6ff0), ("Perfectionist's Pearls", 0x962c), ("Monsters defeated", 0x3e30),
];

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && u32_at(d, SUM) == Some(crc32(&d[..SUMMED])) && d[2] != 0
}

fn fix(d: &mut Vec<u8>) {
    let sum = crc32(&d[..SUMMED]);
    d[SUM..SUM + 4].copy_from_slice(&sum.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Dragon Quest XI (3DS) save").to_string());
    }
    let mut b = Builder::new(d);
    for (name, at) in GENERAL {
        b.ranged(&["General", name], at, Kind::U32, 0, 9_999_999);
    }
    let mut seen = vec![];
    for at in (0..CHARACTERS).map(|i| i * CHARACTER_LEN) {
        let name = utf16_text(d, at + 2, 6);
        if name.is_empty() {
            continue;
        }
        let who = unique(&mut seen, &name);
        b.ranged(&["Characters", &who, "Level"], at + 0x10, Kind::U8, 1, 99);
        b.ranged(&["Characters", &who, "Experience"], at + 0x14, Kind::U32, 0, 9_999_999);
        b.ranged(&["Characters", &who, "HP"], at + 0x20, Kind::U16, 0, 999);
        b.ranged(&["Characters", &who, "MP"], at + 0x22, Kind::U16, 0, 999);
        b.ranged(&["Characters", &who, "Skill points"], at + 0x112, Kind::U16, 0, 999);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

/// A made up save with one character.
#[cfg(any(test, feature = "testing"))]
pub fn sample() -> Vec<u8> {
    let mut d = vec![0; SIZE];
    d[2..6].copy_from_slice(b"H\0i\0");
    d[0x10] = 5;
    d[0x20] = 40;
    d[0x3e28] = 57;
    fix(&mut d);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_renews_the_checksum() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Characters"]["Hi"]["Level"], 5);
        doc.set("/General/Gold", 9_999_999.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert!(looks(&new));
        assert_eq!(parse(&new).unwrap().view["General"]["Gold"], 9_999_999);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Dragon Quest XI (3DS)", &sample(), 40);
    }
}
