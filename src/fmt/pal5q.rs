//! Sword and Fairy 5 Prequel saves (`<nn>.sav` in the Save folder): the party, then one record
//! for each hero and guest, found by the three numbers every one of them holds, then the bag.
//! No checksum.

use super::bytes::{le32_or_0, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Sword and Fairy 5 Prequel save";
/// 0, -500 and 0 as decimals: where a hero stands before they are placed.
const PLACE: [u8; 12] = [0, 0, 0, 0, 0, 0, 0xFA, 0xC3, 0, 0, 0, 0];
const PEOPLE: usize = 10;
/// From the last record to the bag.
const BAG: usize = 0xD0;
const HEROES: [(u32, &str); 5] = [(1, "Xiahou Jinxuan"), (2, "Xia"), (4, "Jiang Cheng"), (8, "Mu Changlan"), (16, "Huangfu Zhuo")];

/// Where the records are, by the place of their three numbers.
fn people(d: &[u8]) -> Vec<usize> {
    memchr::memmem::find_iter(d.get(..0x4000.min(d.len())).unwrap_or_default(), &PLACE).filter(|&at| at >= 4 && le32_or_0(d, at - 4).is_power_of_two() && le32_or_0(d, at - 4) <= 512).collect()
}

/// The bag's count, when the list behind it holds together.
fn bag(d: &[u8], at: usize) -> Option<usize> {
    let n = u32_at(d, at).filter(|&n| n < 2000)? as usize;
    let mut last = 0;
    for i in 0..n {
        let (id, count) = (u32_at(d, at + 4 + 8 * i)?, u32_at(d, at + 8 + 8 * i)?);
        if id <= last || count > 99 {
            return None;
        }
        last = id;
    }
    Some(n)
}

pub fn looks(d: &[u8]) -> bool {
    (0x1000..0x200_0000).contains(&d.len()) && d[..4] == [1, 0, 0, 0] && (4..20).step_by(4).all(|p| le32_or_0(d, p) == u32::MAX || le32_or_0(d, p).is_power_of_two()) && people(d).len() == PEOPLE
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("Not a Sword and Fairy 5 Prequel save.".into());
    }
    let mut b = Builder::new(d);
    let people = people(d);
    for &at in &people {
        let id = le32_or_0(d, at - 4);
        let Some((_, name)) = HEROES.iter().find(|(n, _)| *n == id) else { continue };
        for (label, k) in [("Level", 12), ("Experience", 16), (tx("Max HP"), 24), (tx("Max MP"), 32), (tx("Qi"), 36)] {
            b.shown(&["Heroes", name, label], at + k, Kind::U32);
        }
        for (label, k, lo) in [("HP", 20, 1), ("MP", 28, 0)] {
            b.ranged(&["Heroes", name, label], at + k, Kind::U32, lo, le32_or_0(d, at + k + 4).into());
        }
    }
    let at = people.last().map_or(0, |p| p + BAG);
    if let Some(n) = bag(d, at) {
        for i in 0..n {
            b.shown(&["Items", &format!("Item {}", le32_or_0(d, at + 4 + 8 * i))], at + 8 + 8 * i, Kind::U32);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 0x2000];
        for (k, v) in [1, 1, 2, 8, u32::MAX].into_iter().enumerate() {
            put32(&mut d, 4 * k, v);
        }
        let mut at = 0;
        for i in 0..PEOPLE {
            at = 0x99 + i * 0xD4;
            put32(&mut d, at - 4, 1 << i);
            d[at..at + 12].copy_from_slice(&PLACE);
            for (k, v) in [22, 7777, 761, 800, 456, 460, 7].into_iter().enumerate() {
                put32(&mut d, at + 12 + 4 * k, v);
            }
        }
        for (k, v) in [3, 1, 24, 2, 86, 5, 54].into_iter().enumerate() {
            put32(&mut d, at + BAG + 4 * k, v);
        }
        d
    }

    #[test]
    fn heroes_and_the_bag_open() {
        let raw = sample();
        let mut doc = crate::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Heroes"].as_object().unwrap().len(), 5);
        assert_eq!(doc.view["Heroes"]["Jiang Cheng"], json!({"Level": 22, "Experience": 7777, "HP": 761, "Max HP": 800, "MP": 456, "Max MP": 460, "Qi": 7}));
        assert_eq!(doc.view["Items"], json!({"Item 1": 24, "Item 2": 86, "Item 5": 54}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Heroes/Jiang Cheng/HP", json!(800)).unwrap();
        assert!(doc.set("/Heroes/Jiang Cheng/HP", json!(801)).is_err());
        assert_eq!(crate::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap().view["Heroes"]["Jiang Cheng"]["HP"], json!(800));
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        d[0x99 + 7] = 0;
        assert!(!looks(&d));
        assert!(!looks(&vec![0; 0x2000]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("00.sav", &sample(), 20);
    }
}
