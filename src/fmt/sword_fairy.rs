//! Chinese Paladin: Sword and Fairy, the new edition of 2001 (`<n>.sav`): six characters and the
//! bag at fixed places. Layout and item names follow pal-save-editor (MIT; see
//! THIRD_PARTY_NOTICES.md).

use super::bytes::{size_at, u32_at};
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Sword and Fairy save";
const LEN: usize = 142_616;
const PEOPLE: [(&str, usize); 6] = [("Li Xiaoyao", 0x18), ("Zhao Ling'er", 0x240), ("Lin Yueru", 0x468), ("Anu", 0x690), ("Witch Queen", 0x8B8), ("Li Xiaoyao (dream)", 0x1380)];
const STATS: [(&str, usize); 11] = [
    ("Experience", 0x0C), ("Max health", 0x14), ("Health", 0x18), ("Max mana", 0x1C), ("Mana", 0x20), ("Attack", 0x24), ("Magic attack", 0x28), ("Defense", 0x2C), ("Speed", 0x30), ("Luck", 0x34),
    ("Level", 0x04),
];
const COUNT: usize = 0x2B38;
const BAG: usize = 0x2B3C;
const ITEM: usize = 20;
const BAG_MOST: usize = 780;

fn names() -> impl Iterator<Item = (u32, &'static str)> {
    include_str!("data/sword_fairy_items.txt").lines().filter_map(|l| l.split_once(' ')).filter_map(|(id, n)| Some((id.parse().ok()?, n)))
}

pub fn looks(d: &[u8]) -> bool {
    // Nobody is above level 99, and every item in the bag has a number the game uses and a count.
    d.len() == LEN
        && PEOPLE.iter().all(|(_, at)| u32_at(d, at + 4).is_some_and(|n| n <= 99))
        && u32_at(d, 0x18 + 4) != Some(0)
        && size_at(d, COUNT).is_some_and(|n| n <= BAG_MOST && (0..n).all(|i| u32_at(d, BAG + i * ITEM).is_some_and(|id| id < 0x1_0000) && u32_at(d, BAG + i * ITEM + 4).is_some_and(|n| n <= 9999)))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Sword and Fairy save".into());
    }
    let mut b = Builder::new(d);
    // The highest in public saves.
    b.ranged(&["Party", "Money"], 4, Kind::U32, 0, 5_058_871);
    for (who, at) in PEOPLE.iter().filter(|(_, at)| u32_at(d, at + 4) != Some(0)) {
        for (label, off) in STATS {
            let (lo, hi) = match label {
                "Level" => (1, Some(99)),
                "Experience" => (0, Some(29_420)),
                _ => (0, None),
            };
            b.limited(&["Characters", who, label], at + off, Kind::I32, lo, hi);
        }
    }
    let known: std::collections::HashMap<u32, &str> = names().collect();
    let mut seen = vec![];
    for i in 0..size_at(d, COUNT).unwrap_or(0) {
        let at = BAG + i * ITEM;
        let (Some(id), Some(n)) = (u32_at(d, at), u32_at(d, at + 4)) else { break };
        if id != 0 && n != 0 {
            let name = known.get(&id).map_or_else(|| format!("Item {id}"), |n| n.to_string());
            b.shown(&["Bag", &unique(&mut seen, &name)], at + 4, Kind::U32);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        for (at, n) in [(4, 2000), (0x1C, 12), (0x24, 300), (0x2C, 200), (0x30, 180), (COUNT, 3), (BAG, 3001), (BAG + 4, 5), (BAG + 2 * ITEM, 60_000), (BAG + 2 * ITEM + 4, 1)] {
            put32(&mut d, at, n);
        }
        d
    }

    #[test]
    fn reads_and_edits_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Party"]["Money"], &doc.view["Characters"]["Li Xiaoyao"]["Health"]), (&2000.into(), &180.into()));
        let bag = doc.view["Bag"].as_object().unwrap().clone();
        assert!(bag.len() == 2 && !bag.contains_key("Item 3001") && bag.contains_key("Item 60000"), "{bag:?}");
        doc.set("/Characters/Li Xiaoyao/Level", 40.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in (0..0x2C00).step_by(5) {
            let _ = parse(&d[..at]);
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
