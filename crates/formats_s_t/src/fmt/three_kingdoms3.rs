//! Heroes of the Three Kingdoms 3 saves: "SG3_ODIN", then 429 generals in records of 464 bytes
//! that start with their class name. Names are in Big5. No checksum.

use super::fields::{unique, Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Heroes of the Three Kingdoms 3 save";
const SIZE: usize = 215_594;
const MARK: &[u8] = b"SG3_ODIN";
const FIRST: usize = 16_394;
const RECORD: usize = 464;
const GENERALS: usize = 429;
const TAG: &[u8] = b"GENERAL\0";
const NAME: usize = 0xD7;

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(MARK) && [0, GENERALS - 1].into_iter().all(|i| d[FIRST + i * RECORD..].starts_with(TAG))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Heroes of the Three Kingdoms 3 save").into());
    }
    let mut b = Builder::new(d);
    let mut seen = Vec::new();
    for i in 0..GENERALS {
        let at = FIRST + i * RECORD;
        if !d[at..].starts_with(TAG) {
            continue;
        }
        let text = d[at + NAME..at + NAME + 12].split(|&b| b == 0).next().unwrap_or_default();
        let name = encoding_rs::BIG5.decode(text).0.trim().to_string();
        let name = unique(&mut seen, if name.is_empty() { "?" } else { &name });
        for (stat, k, lo, hi) in [("HP", 4, 1, 255), ("Max HP", 2, 1, 255), ("MP", 5, 0, 255), ("Max MP", 3, 0, 255), (tx("Strength"), 9, 0, 200), (tx("Intelligence"), 6, 0, 200)] {
            b.ranged(&["Generals", &name, stat], at + 12 + 2 * k, Kind::U16, lo, hi);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..8].copy_from_slice(MARK);
        for i in 0..GENERALS {
            let at = FIRST + i * RECORD;
            d[at..at + 8].copy_from_slice(TAG);
            for (k, v) in [100u16, 84, 90, 47, 88, 40, 68, 2, 70, 82].into_iter().enumerate() {
                d[at + 12 + 2 * k..at + 14 + 2 * k].copy_from_slice(&v.to_le_bytes());
            }
            d[at + NAME..at + NAME + 4].copy_from_slice(&[0xA7, 0x66, 0xA5, 0xAC]);
        }
        d
    }

    #[test]
    fn generals_open_and_change() {
        let raw = sample();
        let doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        let generals = doc.view["Generals"].as_object().unwrap();
        assert_eq!(generals.len(), GENERALS);
        let first = generals.values().next().unwrap();
        assert_eq!(first, &json!({"HP": 88, "Max HP": 90, "MP": 40, "Max MP": 47, "Strength": 82, "Intelligence": 68}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        d[FIRST] = 0;
        assert!(!looks(&d));
        assert!(!looks(&vec![0; SIZE]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sav", &sample(), 20);
    }
}
