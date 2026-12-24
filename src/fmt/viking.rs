//! Viking: Battle for Asgard (`Autosave`): a file of one size with the name of the island, the
//! gold in hand and all the gold found so far.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Viking: Battle for Asgard save";
const SIZE: usize = 15_872;
const ISLAND: usize = 0x2C;
const GOLD: usize = 0x38C8;
const FOUND: usize = 0x38D0;
const MOST: i64 = 9_999;

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[ISLAND..].starts_with(b"level_0")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    // The game holds a few thousand gold at most, so larger numbers mean another file.
    if !matches!((u32_at(d, GOLD), u32_at(d, FOUND)), (Some(gold), Some(found)) if gold <= 1_000_000 && found <= 1_000_000) {
        return Err("no gold where it should be".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Gold"], GOLD, Kind::U32, 0, MOST);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[ISLAND..ISLAND + 8].copy_from_slice(b"level_01");
        d[GOLD] = 193;
        d[FOUND + 1] = 3;
        d
    }

    #[test]
    fn changes_the_gold() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold("sample", &d, 30);
        assert_eq!(doc.view, json!({"Gold": 193}));
        doc.set("/Gold", json!(5000)).unwrap();
        assert!(doc.set("/Gold", json!(10_000)).is_err());
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(parse(&new).unwrap().view["Gold"], json!(5000));
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(!looks(&save()[..SIZE - 1]));
        assert!(!looks(&[0; SIZE]));
        let mut d = save();
        d[GOLD + 3] = 9;
        assert!(parse(&d).is_err());
    }
}
