//! Trails into Reverie (PC): `saveNNN.dat`, 1,720,032 bytes, plain or as one zstd frame.
//!
//! The header and its CRC-32 are those of Cold Steel IV (see `falcom_cs`). The save has five bags, one after the
//! other; the first is the one in use and the others belong to the routes that are waiting. A bag has 16-byte
//! records: the item number (2 bytes, then 2 bytes left from memory), the count and zeros. The number 9999 ends it.
//! The sepith and mira of each bag follow the bags.
//!
//! Item numbers and names follow kiseki_ce (eArmada8, GPL-3.0).

use super::falcom_cs::checksum;
use super::fields::{Builder, Checksum, Kind};
use super::reverie_items::ITEMS;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Trails into Reverie save";
const SIZE: usize = 0x1A_3EE0;
const BAG: Range<usize> = 0x3_8E84..0x4_6E84;
const RECORD: usize = 16;
const END: u16 = 9999;
const SEPITH: usize = 0x8_0B68;
const MIRA: usize = 0x8_0C08;
/// Where every public save stops, for U-Material, sepith and mira.
const U_MATERIAL: (u16, i64) = (300, 99_999);
const SEPITH_CAP: i64 = 99_999;
const MIRA_CAP: i64 = 9_999_999;
/// A safe count for the rest. Some go on beyond it.
const STACK: i64 = 99;

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

fn number(record: &[u8]) -> u16 {
    u16::from_le_bytes([record[0], record[1]])
}

/// The records of a bag, or None when it isn't one. Tokyo Xanadu's is the same.
pub(super) fn bag(area: &[u8]) -> Option<Vec<&[u8]>> {
    let held: Vec<_> = area.chunks_exact(RECORD).take_while(|r| number(r) != END).collect();
    (held.len() < area.len() / RECORD && held.iter().all(|r| r[8..].iter().all(|b| *b == 0))).then_some(held)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && [u32_at(d, 0), u32_at(d, 4), u32_at(d, 8)] == [8, 3, SIZE as u32] && u32_at(d, 12) == checksum(d) && bag(&d[BAG]).is_some()
}

fn fix(d: &mut Vec<u8>) {
    if d.len() == SIZE {
        let sum = checksum(d);
        d[12..16].copy_from_slice(&sum.to_le_bytes());
    }
}

fn put(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    refill(&mut d[BAG], chosen)
}

/// Writes the changed counts: an item set to 0 leaves the bag and a new one goes to its end.
pub(super) fn refill(area: &mut [u8], chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut held: Vec<Vec<u8>> = bag(area).ok_or("This value is out of range")?.into_iter().map(<[u8]>::to_vec).collect();
    let was = held.len();
    for (id, n) in chosen {
        let (Ok(id), Ok(n)) = (id.parse::<u16>(), n.parse::<u32>()) else { return Err("This value is out of range".into()) };
        match held.iter().position(|r| number(r) == id) {
            Some(i) if n == 0 => {
                held.remove(i);
            }
            Some(i) => held[i][4..8].copy_from_slice(&n.to_le_bytes()),
            None if n == 0 => {}
            None => {
                let mut r = vec![0; RECORD];
                r[..2].copy_from_slice(&id.to_le_bytes());
                r[4..8].copy_from_slice(&n.to_le_bytes());
                held.push(r);
            }
        }
    }
    if held.len() >= area.len() / RECORD {
        return Err("There is no room left in the bag".into());
    }
    let mut empty = vec![0; RECORD];
    empty[..2].copy_from_slice(&END.to_le_bytes());
    // A 9999 after the last item ends the list.
    held.resize((held.len() + 1).max(was), empty);
    for (to, r) in area.chunks_exact_mut(RECORD).zip(held) {
        to.copy_from_slice(&r);
    }
    Ok(())
}

/// Every item with its count. Kinds with a small letter are shown only when they are in the bag.
pub(super) fn offer(b: &mut Builder, held: &[&[u8]], items: &[(u16, u8, &str)], most: impl Fn(u16, u8) -> i64) {
    for &(id, kind, name) in items {
        let mut here = held.iter().filter(|r| number(r) == id);
        let n = here.next().map_or(0, |r| i64::from(u32_at(r, 4)));
        if here.next().is_some() || (n == 0 && kind.is_ascii_lowercase()) {
            continue;
        }
        let kind = kind.to_ascii_uppercase();
        b.count(&["Items", super::trails::group(kind), name], n, 0, most(id, kind).max(n), id.to_string());
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Trails into Reverie save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Mira"], MIRA, Kind::U32, 0, MIRA_CAP);
    for (i, s) in ["Earth", "Water", "Fire", "Wind", "Time", "Space", "Mirage", "Mass"].into_iter().enumerate() {
        b.ranged(&["Sepith", s], SEPITH + i * 4, Kind::U32, 0, SEPITH_CAP);
    }
    offer(&mut b, &bag(&d[BAG]).unwrap_or_default(), ITEMS, |id, _| if id == U_MATERIAL.0 { U_MATERIAL.1 } else { STACK });
    Ok(b.finish_with(KIND, Checksum::Custom(fix), Some(put)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(items: &[(u16, u32)]) -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        for (i, v) in [8, 3, SIZE as u32].into_iter().enumerate() {
            d[i * 4..i * 4 + 4].copy_from_slice(&u32::to_le_bytes(v));
        }
        for r in d[BAG].chunks_exact_mut(RECORD) {
            r[..2].copy_from_slice(&END.to_le_bytes());
        }
        for (i, (id, n)) in items.iter().enumerate() {
            let at = BAG.start + i * RECORD;
            d[at..at + 2].copy_from_slice(&id.to_le_bytes());
            d[at + 2] = 0xAB;
            d[at + 4..at + 8].copy_from_slice(&n.to_le_bytes());
        }
        // Left from an earlier, longer list.
        d[BAG.start + (items.len() + 1) * RECORD..][..2].copy_from_slice(&[7, 0]);
        fix(&mut d);
        d
    }

    fn numbers(d: &[u8]) -> Vec<(u16, u32)> {
        bag(&d[BAG]).unwrap().iter().map(|r| (number(r), u32_at(r, 4))).collect()
    }

    #[test]
    fn items_are_counted_added_and_removed() {
        let d = made(&[(318, 2), (0, 5), (300, 1000), (43, 608), (1012, 1)]);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!((&t.view["Items"]["Upgrade materials"]["U-Material"], &t.view["Items"]["Supplies"]["Azure Droplet"]), (&1000.into(), &608.into()));
        assert!(t.view["Items"]["Weapons"].get("Hayate").is_some() && t.view["Items"]["Weapons"].get("Hayate +2").is_none());
        for (p, v) in [("Upgrade materials/U-Material", 99_999), ("Supplies/Tear Balm", 0), ("Supplies/Azure Droplet", 607), ("Ingredients/Fresh Egg", 99)] {
            t.set(&format!("/Items/{p}"), v.into()).unwrap();
        }
        t.set("/Party/Mira", 9_999_999.into()).unwrap();
        t.set("/Sepith/Mass", 7.into()).unwrap();
        assert!(t.set("/Items/Supplies/Teara Balm", 100.into()).is_err());
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(numbers(&out), [(318, 2), (300, 99_999), (43, 607), (1012, 1), (100, 99)]);
        assert_eq!((out[BAG.start + 18], u32_at(&out, SEPITH + 28), u32_at(&out, MIRA)), (0xAB, 7, 9_999_999));
        assert_eq!(*parse(&out).unwrap().view, *t.view);
        t.set("/Items/Ingredients/Fresh Egg", 0.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(numbers(&out).len(), 4);
        assert_eq!(out[BAG.end..], d[BAG.end..SEPITH + 28].iter().chain(&out[SEPITH + 28..]).copied().collect::<Vec<_>>());
    }

    #[test]
    fn a_broken_save_is_refused() {
        let d = made(&[(0, 5)]);
        let mut sum = d.clone();
        sum[12] ^= 1;
        let mut size = d.clone();
        size.pop();
        let mut full = d.clone();
        full[BAG].fill(0);
        fix(&mut full);
        assert!(looks(&d) && !looks(&sum) && !looks(&size) && !looks(&full) && !looks(&[]));
    }

    #[test]
    fn every_item_has_its_own_name() {
        assert!(ITEMS.is_sorted_by(|a, b| a.0 < b.0));
        let mut names: Vec<_> = ITEMS.iter().map(|x| (super::super::trails::group(x.1.to_ascii_uppercase()), x.2)).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ITEMS.len());
    }

    /// REVERIE_SAMPLE = a saveNNN.dat.
    #[test]
    fn public_sample_if_given() {
        use crate::formats::{decode_with, encode, Content, Options};
        let Ok(path) = std::env::var("REVERIE_SAMPLE") else { return };
        let file = std::fs::read(path).unwrap();
        let mut opened = decode_with(&file, &Options::default());
        if file[0] == 8 {
            assert!(encode(&opened.layers, &opened.content).unwrap() == file, "unchanged");
        }
        let Content::Tree(doc) = &mut opened.content else { panic!("not opened") };
        assert_eq!(doc.kind_name, KIND);
        doc.set("/Party/Mira", 1_234_567.into()).unwrap();
        doc.set("/Items/Supplies/Tear Balm", 0.into()).unwrap();
        doc.set("/Items/Supplies/Teara Balm", 42.into()).unwrap();
        doc.set("/Items/Accessories/Theseus Ring", 9.into()).unwrap();
        if let Ok(to) = std::env::var("REVERIE_OUT") {
            std::fs::write(to, encode(&opened.layers, &opened.content).unwrap()).unwrap();
        }
    }
}
