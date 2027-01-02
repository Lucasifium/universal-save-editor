//! Divine Divinity, a folder of files per save. `data.000`: named sections, each name followed by
//! the version it was written with; the hero comes at a fixed place after `Agents`. `inv.b0`: every
//! inventory in the game one after the other, 40 bytes an item, the hero's first.

use super::fields::{open_to, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

const TITLE: &[u8] = b"Divinity Save Game (C)Copyright";
const HERO: usize = 1616;
const LEVEL: usize = 24;
const TOTALS: usize = 124;
const EXPERIENCE: usize = 144;
const BASE: usize = 160;
const ATTRIBUTES: [(&str, usize); 4] = [("Strength", 0), ("Agility", 4), ("Intelligence", 8), ("Constitution", 16)];

const ITEM: usize = 40;
const GOLD: [u8; 2] = [0x05, 0x03];
const AMOUNT: usize = 24;
/// More than the hero carries in any save seen; the inventories after it are other people's.
const HERO_ITEMS: usize = 150;
/// The amount is two bytes without a sign: saves carry piles above 32,767.
const MOST_GOLD: i64 = 65_535;

fn int(d: &[u8], at: usize) -> Option<i64> {
    Some(i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?).into())
}

fn hero(d: &[u8]) -> Option<usize> {
    if d.get(4..4 + TITLE.len()) != Some(TITLE) {
        return None;
    }
    let at = memchr::memmem::find(d, b"AgentsV0.")? + HERO;
    let sound = (1..=200).contains(&int(d, at + LEVEL)?) && int(d, at + EXPERIENCE)? >= 0 && ATTRIBUTES.iter().all(|a| int(d, at + BASE + a.1).is_some_and(|n| (1..10_000).contains(&n)) && int(d, at + TOTALS + a.1).is_some_and(|n| n.abs() < 1_000_000));
    sound.then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    hero(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = hero(d).ok_or(problem!(NoPlayer, "the hero was not found in this save"))?;
    let mut b = Builder::new(d);
    b.info(&["Hero", "Level"], int(d, at + LEVEL));
    b.ranged(&["Hero", "Experience"], at + EXPERIENCE, Kind::I32, 0, OPEN);
    for (name, place) in ATTRIBUTES {
        let path = ["Attributes", name];
        b.ranged(&path, at + BASE + place, Kind::I32, 1, open_to(9_999));
        // The value in use has what the hero wears added.
        let (own, total) = (int(d, at + BASE + place).unwrap_or(0), int(d, at + TOTALS + place).unwrap_or(0));
        b.mirror_less(&path, at + TOTALS + place, own - total);
    }
    Ok(b.finish("Divine Divinity save", Checksum::None))
}

fn items(d: &[u8]) -> impl Iterator<Item = &[u8]> {
    d.chunks_exact(ITEM)
}

/// The hero's gold: the one pile that isn't part of a trader's stock. A hero without gold has none,
/// and a pile further on belongs to someone else.
fn gold(d: &[u8]) -> Option<usize> {
    let mut piles = items(d).enumerate().filter(|(_, i)| i[8..10] == GOLD && i[28..32] == [1, 0, 0, 0] && i[20..24] == [i[20], i[21], 5, 5]);
    match (piles.next(), piles.next()) {
        (Some((n, _)), None) if n < HERO_ITEMS => Some(n * ITEM + AMOUNT),
        _ => None,
    }
}

pub fn looks_inventory(d: &[u8]) -> bool {
    // Every item keeps its picture's size or place, its kind, the slot it sits in and a 1.
    d.len() >= 100 * ITEM && d.len().is_multiple_of(ITEM) && items(d).all(|i| i[2..4] == [0, 0] && i[6..8] == [0, 0] && i[10..12] == [0, 0] && i[14..18] == [0, 0, 1, 0]) && gold(d).is_some()
}

pub fn parse_inventory(d: &[u8]) -> Result<TreeDoc, String> {
    let at = gold(d).ok_or("the hero carries no gold in this save")?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    b.ranged(&["Inventory", "Gold"], at, Kind::U16, 1, MOST_GOLD);
    Ok(b.finish("Divine Divinity inventory", Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = [&[98, 0, 0, 0], TITLE, &[0; 80], b"AgentsV0.935 25-02-2002\0", &[0; 1900][..]].concat();
        let at = memchr::memmem::find(&d, b"AgentsV0.").unwrap() + HERO;
        for (o, n) in [(LEVEL, 7), (EXPERIENCE, 125_128), (BASE, 28), (BASE + 4, 21), (BASE + 8, 11), (BASE + 16, 15), (TOTALS, 25), (TOTALS + 4, 24), (TOTALS + 8, 12), (TOTALS + 16, 15)] {
            d[at + o..at + o + 4].copy_from_slice(&i32::to_le_bytes(n));
        }
        d
    }

    fn bag() -> Vec<u8> {
        let mut d = vec![];
        for i in 0..120u8 {
            let mut item = [0; ITEM];
            (item[0], item[8], item[16], item[28]) = (16, i, 1, 1);
            if i == 40 || i == 60 {
                item[8..10].copy_from_slice(&GOLD);
                item[20..26].copy_from_slice(&[8, 8, 5, 5, 0x41, 0xD8]);
                item[30] = u8::from(i == 40);
            }
            d.extend(item);
        }
        d
    }

    #[test]
    fn the_hero_changes_in_place() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert!(looks(&d));
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Hero"]["Level"], 7);
        assert_eq!(doc.view["Attributes"]["Constitution"], 15);
        doc.set("/Attributes/Strength", 100.into()).unwrap();
        doc.set("/Hero/Experience", 200_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let at = hero(&out).unwrap();
        assert_eq!(int(&out, at + TOTALS), Some(97));
    }

    #[test]
    fn the_gold_is_the_heros() {
        let d = bag();
        assert!(looks_inventory(&d) && !looks(&d));
        let mut doc = parse_inventory(&d).unwrap();
        assert_eq!(doc.view["Inventory"]["Gold"], 16_856);
        doc.set("/Inventory/Gold", 30_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(parse_inventory(&out).unwrap().view, doc.view);
        doc.set("/Inventory/Gold", 65_535.into()).unwrap();
        assert_eq!(parse_inventory(&doc.to_bytes().unwrap()).unwrap().view["Inventory"]["Gold"], 65_535);
        assert!(doc.set("/Inventory/Gold", 65_536.into()).is_err());
        // With a second such pile there is no telling whose it is.
        let mut two = d.clone();
        two.copy_within(60 * ITEM..61 * ITEM, 70 * ITEM);
        assert!(!looks_inventory(&two));
        assert!(!looks_inventory(&d[..d.len() - 1]) && !looks_inventory(&[0; 4000]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
        crate::edit_fuzz::edits_hold("bag", &bag(), 30);
    }
}
