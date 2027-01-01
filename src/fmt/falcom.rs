//! The Legend of Heroes: Trails of Cold Steel (`saveNNN.dat`, 460,992 bytes): a plain file of a
//! fixed layout. Offsets follow the GameSaveEditor by Andrew Cornforth and contributors
//! (GPL-3.0).

use super::bytes::{le16, le32};
use super::falcom_bag::Records;
use super::falcom_cs_items::CS1;
use super::fields::{Builder, Checksum, Kind, OPEN, open_to};
use crate::tree::{Rules, TreeDoc};
use serde_json::Value;
use std::ops::Range;
use std::sync::Arc;

pub const KIND_CS1: &str = "Trails of Cold Steel save";

const CS1_SIZE: usize = 460_992;
const BAG: Records = Records::Long(36);
const CS1_BAG: Range<usize> = 0x4_0C24..0x5_2C24;

pub fn looks_cs1(d: &[u8]) -> bool {
    d.len() == CS1_SIZE && le32(d, 0) as usize == CS1_SIZE && le32(d, 4) == 8 && le32(d, 0x65814) <= 99_999_999 && BAG.held(&d[CS1_BAG]).is_some()
}

/// Experience follows a change of level as in Cold Steel II, which needs the same amounts from
/// the same characters. It is left alone when it already fits the level.
#[derive(Debug)]
struct LevelExperience(Vec<(String, usize)>);

impl Rules for LevelExperience {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some((at, who)) = self.0.iter().find(|(at, _)| ptr.strip_suffix("/Level") == Some(at)) else { return vec![] };
        let experience_at = format!("{at}/Experience");
        let (Some(level), Some(now)) = (view.pointer(ptr).and_then(Value::as_u64), view.pointer(&experience_at).and_then(Value::as_u64)) else {
            return vec![];
        };
        let starts = |level: u64| u64::from(super::falcom_cs::experience(super::falcom_cs::KIND_CS2, *who, level as u32));
        if (starts(level)..starts(level + 1)).contains(&now) {
            return vec![];
        }
        vec![(experience_at, starts(level).into())]
    }
    fn check(&self, _ptr: &str, _v: &Value, _view: &Value) -> Result<(), String> {
        Ok(())
    }
}

pub fn parse_cs1(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_cs1(d) {
        return Err(problem!(OtherFile, "not a Trails of Cold Steel save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Mira"], 0x65814, Kind::U32, 0, open_to(99_999_999));
    for (i, name) in ["Earth", "Water", "Fire", "Wind", "Time", "Space", "Mirage", "Mass"].iter().enumerate() {
        b.ranged(&["Sepith", name], 0x657D4 + 4 * i, Kind::U32, 0, OPEN);
    }
    const NAMES: [&str; 12] = ["Rean", "Alisa", "Elliot", "Laura", "Machias", "Emma", "Jusis", "Fie", "Gaius", "Millium", "Crow", "Sara"];
    let mut characters = vec![];
    for (i, name) in NAMES.iter().enumerate() {
        let at = 0x480 + 80 * i;
        if le16(d, at + 36) == 0 {
            continue;
        }
        characters.push((format!("/Characters/{name}"), i));
        b.ranged(&["Characters", name, "Level"], at + 36, Kind::U16, 1, 99);
        b.ranged(&["Characters", name, "Experience"], at + 40, Kind::U32, 0, OPEN);
        b.ranged(&["Characters", name, "HP"], at, Kind::U32, 0, OPEN);
        b.ranged(&["Characters", name, "Max HP"], at + 4, Kind::U32, 1, OPEN);
        b.ranged(&["Characters", name, "EP"], at + 8, Kind::U16, 0, OPEN);
        b.ranged(&["Characters", name, "Max EP"], at + 10, Kind::U16, 0, OPEN);
        b.ranged(&["Characters", name, "CP"], at + 12, Kind::U16, 0, 200);
        b.ranged(&["Characters", name, "Max CP"], at + 14, Kind::U16, 0, 200);
        for (k, stat) in ["STR", "DEF", "ATS", "ADF", "SPD", "DEX", "AGL", "MOV", "RNG"].iter().enumerate() {
            b.ranged(&["Characters", name, stat], at + 16 + 2 * k, Kind::U16, 0, OPEN);
        }
    }
    BAG.offer(&mut b, &d[CS1_BAG], CS1, |_, _| 99);
    let mut doc = b.finish_with(KIND_CS1, Checksum::None, Some(put_cs1)).with_note(crate::i18n::tx("Close the game first. The save has no checksum."));
    doc.rule(Arc::new(LevelExperience(characters)));
    Ok(doc)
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

    #[test]
    fn cs1_experience_follows_the_level() {
        let mut d = vec![0u8; CS1_SIZE];
        d[..4].copy_from_slice(&(CS1_SIZE as u32).to_le_bytes());
        d[4] = 8;
        // Alisa, who needs 2% more than Rean.
        let at = 0x480 + 80;
        d[at + 36] = 20;
        d[0x40C24..0x40C28].copy_from_slice(&[0, 0, 30, 0]);
        // The mark that ends the bag.
        d[0x40C24 + 0x24..0x40C24 + 0x24 + 4].copy_from_slice(&[0x0F, 0x27, 0, 0]);
        let mut doc = parse_cs1(&d).unwrap();
        doc.set("/Characters/Alisa/Level", 60.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[at + 36], le32(&out, at + 40)), (60, 385_560));
    }
}
