//! The Legend of Heroes: Trails of Cold Steel (`saveNNN.dat`, 460,992 bytes): a plain file of a fixed layout.
//! Offsets follow the GameSaveEditor by Andrew Cornforth and contributors (GPL-3.0); the character fields were checked
//! against public saves.

use super::falcom_bag::Records;
use super::falcom_cs_items::CS1;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const KIND_CS1: &str = "Trails of Cold Steel save";

const CS1_SIZE: usize = 460_992;
const BAG: Records = Records::Long(36);
const CS1_BAG: Range<usize> = 0x4_0C24..0x5_2C24;

fn u16at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn u32at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

pub fn looks_cs1(d: &[u8]) -> bool {
    d.len() == CS1_SIZE && u32at(d, 0) as usize == CS1_SIZE && u32at(d, 4) == 8 && u32at(d, 0x65814) <= 99_999_999 && BAG.held(&d[CS1_BAG]).is_some()
}

pub fn parse_cs1(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_cs1(d) {
        return Err("not a Trails of Cold Steel save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Mira"], 0x65814, Kind::U32, 0, 99_999_999);
    for (i, name) in ["Earth", "Water", "Fire", "Wind", "Time", "Space", "Mirage", "Mass"].iter().enumerate() {
        b.ranged(&["Sepith", name], 0x657D4 + 4 * i, Kind::U32, 0, 99_999);
    }
    const NAMES: [&str; 12] = ["Rean", "Alisa", "Elliot", "Laura", "Machias", "Emma", "Jusis", "Fie", "Gaius", "Millium", "Crow", "Sara"];
    for (i, name) in NAMES.iter().enumerate() {
        let at = 0x480 + 80 * i;
        if u16at(d, at + 36) == 0 {
            continue;
        }
        b.ranged(&["Characters", name, "Level"], at + 36, Kind::U16, 1, 99);
        b.ranged(&["Characters", name, "Experience"], at + 40, Kind::U32, 0, 99_999_999);
        b.ranged(&["Characters", name, "HP"], at, Kind::U32, 0, 99_999);
        b.ranged(&["Characters", name, "Max HP"], at + 4, Kind::U32, 1, 99_999);
        b.ranged(&["Characters", name, "EP"], at + 8, Kind::U16, 0, 9999);
        b.ranged(&["Characters", name, "Max EP"], at + 10, Kind::U16, 0, 9999);
        b.ranged(&["Characters", name, "CP"], at + 12, Kind::U16, 0, 200);
        b.ranged(&["Characters", name, "Max CP"], at + 14, Kind::U16, 0, 200);
        for (k, stat) in ["STR", "DEF", "ATS", "ADF", "SPD", "DEX", "AGL", "MOV", "RNG"].iter().enumerate() {
            b.ranged(&["Characters", name, stat], at + 16 + 2 * k, Kind::U16, 0, 9999);
        }
    }
    BAG.offer(&mut b, &d[CS1_BAG], CS1, |_, _| 99);
    Ok(b.finish_with(KIND_CS1, Checksum::None, Some(put_cs1)).with_note(crate::i18n::tx("Close the game first. The save has no checksum.")))
}

fn put_cs1(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    BAG.refill(&mut d[CS1_BAG], chosen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs1_walks_the_bag() {
        let mut d = vec![0u8; CS1_SIZE];
        d[..4].copy_from_slice(&(CS1_SIZE as u32).to_le_bytes());
        d[4] = 8;
        d[0x65814..0x65818].copy_from_slice(&29685u32.to_le_bytes());
        d[0x480 + 36] = 80;
        d[0x40C24..0x40C28].copy_from_slice(&[0, 0, 30, 0]);
        d[0x40C24 + 0x24..0x40C24 + 0x24 + 4].copy_from_slice(&[0x0F, 0x27, 0, 0]);
        let doc = parse_cs1(&d).unwrap();
        assert_eq!(doc.view.pointer("/Party/Mira").unwrap(), 29685);
        assert_eq!(doc.view.pointer("/Items/Supplies/Tear Balm").unwrap(), 30);
    }
}
