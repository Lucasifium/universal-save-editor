//! Omega Quintet (`OmegaQuintet<NN>.SAV`): a sum of every number after it, then the size and plain
//! numbers at fixed places. The bag is a row of records with the item's id and how many there are.

use super::bytes::le32_or_0;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::omega_quintet_items::{EQUIPMENT, ITEMS, MATERIALS, WEAPONS};
use crate::tree::TreeDoc;
use std::collections::HashSet;

const LEN: usize = 4_809_444;
const MONEY: usize = 0x16504;
/// The same number again, among the totals the game keeps.
const MONEY_COPY: usize = 0x142CC;

/// A handle, the count, a one and the item's id. A handle of nothing ends the row.
const BAG: usize = 0x17288;
const ENTRY: usize = 16;
const MOST_ENTRIES: usize = 2000;

const PEOPLE: usize = 0x38E900;
const PERSON: usize = 0x208;
const NAMES: [&str; 6] = ["Takt", "Otoha", "Kanadeko", "Nene", "Kyouka", "Aria"];
const NAME: usize = 0x10;
const LEVEL: usize = 0x50;
const EXPERIENCE: usize = 0x54;
const HP: usize = 0x58;
const SP: usize = 0x5C;

fn sum(d: &[u8]) -> u32 {
    d[4..].chunks_exact(4).fold(0, |n, b| n.wrapping_add(u32::from_le_bytes([b[0], b[1], b[2], b[3]])))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && le32_or_0(d, 4) == 1 && le32_or_0(d, 8) as usize == LEN - 4 && le32_or_0(d, 0) == sum(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not an Omega Quintet save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Money"], MONEY, Kind::U32, 0, OPEN);
    if le32_or_0(d, MONEY_COPY) == le32_or_0(d, MONEY) {
        b.mirror(&["Party", "Money"], MONEY_COPY);
    }
    for (i, who) in NAMES.iter().enumerate() {
        let at = PEOPLE + i * PERSON;
        let named = d[at + NAME..].starts_with(who.as_bytes()) && d[at + NAME + who.len()] == 0;
        if !named || le32_or_0(d, at + LEVEL) == 0 {
            continue;
        }
        b.ranged(&["Characters", who, "Level"], at + LEVEL, Kind::U32, 1, OPEN);
        b.ranged(&["Characters", who, "Experience"], at + EXPERIENCE, Kind::U32, 0, OPEN);
        b.ranged(&["Characters", who, "HP"], at + HP, Kind::U32, 1, OPEN);
        b.ranged(&["Characters", who, "SP"], at + SP, Kind::U32, 0, OPEN);
    }
    let mut seen = HashSet::new();
    for at in (0..MOST_ENTRIES).map(|i| BAG + i * ENTRY).take_while(|at| le32_or_0(d, *at) != 0) {
        let (count, id) = (le32_or_0(d, at + 4), le32_or_0(d, at + 12));
        let find = |list: &'static [(u32, &'static str, i64)]| list.iter().find(|x| x.0 == id);
        let kinds = [("Items", find(&ITEMS)), ("Materials", find(&MATERIALS)), ("Weapons", find(&WEAPONS)), ("Equipment", find(&EQUIPMENT))];
        let Some((group, (_, name, most))) = kinds.iter().find_map(|(group, found)| found.map(|x| (*group, x))) else { continue };
        if count > 0 && seen.insert(id) {
            b.ranged(&[group, name], at + 4, Kind::U32, 1, *most);
        }
    }
    Ok(b.finish("Omega Quintet save", Checksum::Custom(|d| {
        let n = sum(d);
        d[..4].copy_from_slice(&n.to_le_bytes());
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(d: &mut [u8], at: usize, n: u32) {
        d[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }

    fn save() -> Vec<u8> {
        let mut d = vec![0; LEN];
        put(&mut d, 4, 1);
        put(&mut d, 8, LEN as u32 - 4);
        put(&mut d, MONEY, 5_000);
        put(&mut d, MONEY_COPY, 5_000);
        for (i, who) in NAMES.iter().enumerate() {
            let at = PEOPLE + i * PERSON;
            d[at + NAME..at + NAME + who.len()].copy_from_slice(who.as_bytes());
            put(&mut d, at + LEVEL, 10 + i as u32);
            put(&mut d, at + HP, 700);
        }
        // Red Rubble, something without a name, Sports Drink.
        for (i, (id, count)) in [(101, 7), (7777, 1), (1, 12)].into_iter().enumerate() {
            for (k, n) in [0x8000_0001 + i as u32, count, 1, id].into_iter().enumerate() {
                put(&mut d, BAG + i * ENTRY + k * 4, n);
            }
        }
        let n = sum(&d);
        put(&mut d, 0, n);
        d
    }

    #[test]
    fn money_items_and_characters_can_be_changed() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Characters/Aria/Level").unwrap(), 15);
        assert_eq!(doc.view.pointer("/Items/Sports Drink").unwrap(), 12);
        doc.set("/Party/Money", 99_999.into()).unwrap();
        doc.set("/Materials/Red Rubble", 99.into()).unwrap();
        assert!(doc.set("/Materials/Red Rubble", 100.into()).is_err());
        doc.set("/Characters/Otoha/Level", 999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(le32_or_0(&out, BAG + 4), 99);
        assert_eq!(le32_or_0(&out, MONEY_COPY), 99_999);
        assert_eq!(parse(&out).unwrap().view.pointer("/Party/Money").unwrap(), 99_999);
    }

    #[test]
    fn a_changed_or_short_file_is_not_opened() {
        let mut d = save();
        assert!(!looks(&d[..LEN - 4]));
        d[MONEY] ^= 1;
        assert!(parse(&d).is_err());
        assert!(!looks(&[]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
