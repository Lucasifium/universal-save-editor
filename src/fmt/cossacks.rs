//! Cossacks: European Wars saves (`.sav`): after the header comes the map, the armies and a block
//! named RESOURCES, which holds what each of the eight nations has in store.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Cossacks save";
const MAGIC: &[u8] = b"KASF";
/// Later games of the engine use the same start with a higher number.
const VERSION: u32 = 0x1A;
const RESOURCES: &[u8] = b" RESOURCES\0\0\0\0\0\0";
const NATIONS: usize = 8;
const STORE: usize = 32;
const NAMES: [&str; 6] = ["Wood", "Gold", "Stone", "Food", "Iron", "Coal"];
const MOST: i64 = 9_999_999;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && u32_at(d, 4) == Some(VERSION)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut found = memchr::memmem::find_iter(d, RESOURCES);
    let (Some(at), None) = (found.next().map(|at| at + RESOURCES.len()), found.next()) else {
        return Err(problem!(Missing, "no store of resources").into());
    };
    if d.len() < at + NATIONS * STORE {
        return Err(problem!(CutOff).into());
    }
    // Places without a nation are left out, unless every store was emptied.
    let empty = |n: usize| d[at + STORE * n..][..STORE].iter().all(|b| *b == 0);
    let none = (0..NATIONS).all(empty);
    let mut b = Builder::new(d);
    for nation in (0..NATIONS).filter(|&n| none || !empty(n)) {
        let store = at + STORE * nation;
        let row = format!("Nation {}", nation + 1);
        for (i, name) in NAMES.iter().enumerate() {
            b.ranged(&["Nations", &row, name], store + 4 * i, Kind::I32, 0, MOST);
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = [MAGIC, &VERSION.to_le_bytes(), &[7; 40], RESOURCES].concat();
        let mut stores = [0i32; 64];
        stores[8..14].copy_from_slice(&[500, 1200, 30, 4000, 70, 80]);
        stores[16] = 999_999_999;
        d.extend(stores.iter().flat_map(|n| n.to_le_bytes()));
        d.extend([9; 300]);
        d
    }

    #[test]
    fn changes_what_a_nation_has() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold("sample", &d, 30);
        assert_eq!(doc.view["Nations"]["Nation 2"], json!({"Wood": 500, "Gold": 1200, "Stone": 30, "Food": 4000, "Iron": 70, "Coal": 80}));
        assert!(doc.view["Nations"].get("Nation 1").is_none());
        doc.set("/Nations/Nation 2/Gold", json!(50_000)).unwrap();
        assert!(doc.set("/Nations/Nation 2/Gold", json!(-1)).is_err());
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(parse(&new).unwrap().view["Nations"]["Nation 2"]["Gold"], json!(50_000));
    }

    #[test]
    fn emptied_stores_can_be_filled_again() {
        let mut d = save();
        let at = d.len() - 300 - NATIONS * STORE;
        d[at..at + NATIONS * STORE].fill(0);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Nations"].as_object().unwrap().len(), NATIONS);
        doc.set("/Nations/Nation 1/Gold", json!(5)).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Nations"].as_object().unwrap().len(), 1);
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save();
        for n in 0..d.len() - 300 {
            assert!(!looks(&d[..n]) || parse(&d[..n]).is_err());
        }
        assert!(parse(&[&d[..], RESOURCES].concat()).is_err());
        let mut later = d;
        later[4] = 0x23;
        assert!(!looks(&later));
    }
}
