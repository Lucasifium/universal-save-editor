//! Tokyo Xanadu eX+ (PC): `saveNNN.dat`, 1,408,880 bytes, no checksum.
//!
//! The size and the number 8 are followed by two copies of the game (0xABDF8 bytes each): the first is the save,
//! the second the state a little before it. The file ends with the date. A copy has three bags with the records of
//! Trails into Reverie (see `reverie`). The first bag is the one in use and the next belongs to the story that is
//! waiting. The yen of each follow.
//!
//! Item numbers and names follow kiseki_ce (eArmada8, GPL-3.0).

use super::fields::{Builder, Checksum, Kind};
use super::reverie::{bag, offer, refill};
use super::xanadu_items::ITEMS;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Tokyo Xanadu eX+ save";
const SIZE: usize = 0x15_7F70;
const BAG: Range<usize> = 0x2_AB84..0x3_2B84;
const YEN: usize = 0x4_306C;
const YEN_CAP: i64 = 9_999_999;
const DATE: usize = SIZE - 20;
const STACK: i64 = 99;
const MATERIAL: i64 = 999;

pub fn looks(d: &[u8]) -> bool {
    let half = |at: usize| u16::from_le_bytes([d[at], d[at + 1]]);
    d.len() == SIZE
        && d[..4] == (SIZE as u32).to_le_bytes()
        && d[4..8] == [8, 0, 0, 0]
        && (2015..2100).contains(&half(DATE))
        && (1..13).contains(&half(DATE + 2))
        && bag(&d[BAG]).is_some()
}

fn put(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    refill(&mut d[BAG], chosen)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Tokyo Xanadu eX+ save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Yen"], YEN, Kind::U32, 0, YEN_CAP);
    offer(&mut b, &bag(&d[BAG]).unwrap_or_default(), ITEMS, |_, kind| if kind == b'M' { MATERIAL } else { STACK });
    Ok(b.finish_with(KIND, Checksum::None, Some(put)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(items: &[(u16, u32)]) -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        d[..4].copy_from_slice(&(SIZE as u32).to_le_bytes());
        d[4] = 8;
        d[DATE..DATE + 4].copy_from_slice(&[0xE4, 7, 12, 0]);
        for (i, r) in d[BAG].chunks_exact_mut(16).enumerate() {
            let (id, n) = items.get(i).copied().unwrap_or((9999, 0));
            r[..2].copy_from_slice(&id.to_le_bytes());
            r[4..8].copy_from_slice(&n.to_le_bytes());
        }
        d
    }

    #[test]
    fn items_and_yen_are_written_to_the_save_in_use() {
        let d = made(&[(0, 5), (2000, 998), (2002, 9999), (160, 1)]);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        for (p, v) in [("Supplies/Cure Potion I", 0), ("Upgrade materials/Fire Shard", 999), ("Elements/Force I", 99)] {
            t.set(&format!("/Items/{p}"), v.into()).unwrap();
        }
        t.set("/Party/Yen", 1234.into()).unwrap();
        assert!(t.set("/Items/Supplies/Elixir", 100.into()).is_err());
        assert!(t.view["Items"]["Clothing"].get("Plate II").is_none(), "not offered");
        let out = t.to_bytes().unwrap();
        let mut hoped = made(&[(2000, 999), (2002, 9999), (160, 1), (3300, 99)]);
        hoped[YEN..YEN + 4].copy_from_slice(&1234u32.to_le_bytes());
        assert!(out == hoped);
        assert_eq!(*parse(&out).unwrap().view, *t.view);
    }

    #[test]
    fn a_broken_save_is_refused() {
        let d = made(&[(0, 5)]);
        let mut date = d.clone();
        date[DATE] = 0;
        let mut full = d.clone();
        full[BAG].fill(0);
        assert!(looks(&d) && !looks(&date) && !looks(&full) && !looks(&d[1..]) && !looks(&[]));
    }

    #[test]
    fn every_item_has_its_own_name() {
        assert!(ITEMS.is_sorted_by(|a, b| a.0 < b.0));
        let mut names: Vec<_> = ITEMS.iter().map(|x| (x.1.to_ascii_uppercase(), x.2)).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ITEMS.len());
    }

    /// XANADU_SAMPLE = a saveNNN.dat.
    #[test]
    fn public_sample_if_given() {
        use crate::formats::{decode_with, encode, Content, Options};
        let Ok(path) = std::env::var("XANADU_SAMPLE") else { return };
        let file = std::fs::read(path).unwrap();
        let mut opened = decode_with(&file, &Options::default());
        assert!(encode(&opened.layers, &opened.content).unwrap() == file, "unchanged");
        let Content::Tree(doc) = &mut opened.content else { panic!("not opened") };
        assert_eq!(doc.kind_name, KIND);
        doc.set("/Party/Yen", 1_234_567.into()).unwrap();
        doc.set("/Items/Supplies/Cure Potion I", 0.into()).unwrap();
        doc.set("/Items/Supplies/Elixir", 42.into()).unwrap();
        if let Ok(to) = std::env::var("XANADU_OUT") {
            std::fs::write(to, encode(&opened.layers, &opened.content).unwrap()).unwrap();
        }
    }
}
