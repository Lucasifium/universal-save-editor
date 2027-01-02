//! Silent Hill 4: The Room saves for PC (`sh4.sav`): a short table, then a list of the saves and
//! 30 saves of one size. Every part is scrambled with its own run of numbers, and starts with its
//! own size, which gives the numbers away. The last 16 bytes are the MD5 of the file before them.

use super::bytes::{le16, le32};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Silent Hill 4 save";
const LIST: usize = 0x7C;
const LIST_SIZE: usize = 0x5E4;
const SLOT: usize = 0x5A30;
const SLOTS: usize = 30;
/// The MD5 of everything before it, as it is in the file.
const SUM: usize = LIST + LIST_SIZE + SLOTS * SLOT;
const SIZE: usize = SUM + 16;
/// The start of the file, the same in every save.
const START: [u8; 8] = [0x05, 0xF0, 0xFF, 0x7F, 1, 0, 0, 0];
/// Where the parts of a save start, from its place 0x2C on.
const PARTS: [u32; 9] = [0x80, 0x1C0, 0x6E0, 0x2270, 0x36C0, 0x46C0, 0x5170, 0x51D0, 0x51E0];

const HENRY: usize = 0x46C0;
const EILEEN: usize = 0x4700;
/// From the health to the most of it.
const FULL: usize = 12;
/// What Henry carries: ten places, each a condition, a count and the number of the item.
const CARRIED: Range<usize> = 0x1C0..0x210;
/// The item box, laid out the same way. Things that stack stand here once.
const CHEST: Range<usize> = 0x210..0x650;
const AMMO: [&str; 2] = [tx("Ammo carried"), tx("Ammo in the item box")];
const SUPPLIES: [&str; 2] = [tx("Supplies carried"), tx("Supplies in the item box")];
/// The group when carried and when in the box, the name and the number of an item.
const ITEMS: [([&str; 2], &str, u16); 7] = [
    (AMMO, tx("Pistol bullets"), 1),
    (AMMO, tx("Revolver bullets"), 2),
    (AMMO, "Silver bullets", 3),
    (SUPPLIES, tx("Holy candles"), 4),
    (SUPPLIES, tx("Nutrition drinks"), 9),
    (SUPPLIES, tx("Ampoules"), 10),
    (SUPPLIES, tx("Portable medical kits"), 11),
];
const MOST: i64 = OPEN;

/// The list of saves and the saves, with the size each starts with.
fn parts() -> impl Iterator<Item = (usize, usize)> {
    std::iter::once((LIST, LIST_SIZE)).chain((0..SLOTS).map(|i| (slot(i), SLOT)))
}

fn slot(i: usize) -> usize {
    LIST + LIST_SIZE + i * SLOT
}

/// Scrambles `d`, or clears it, with the numbers used in `outer`: a first number, then three steps
/// in turn. The first four bytes are known, so they show all of them.
fn turn(outer: &[u8], d: &mut [u8]) {
    for (at, size) in parts() {
        let first = (size as u32).to_le_bytes();
        let seen: [u8; 4] = std::array::from_fn(|i| outer[at + i] ^ first[i]);
        let mut number = seen[0];
        for (i, b) in d[at..at + size].iter_mut().enumerate() {
            *b ^= number;
            number = number.wrapping_add(seen[i % 3 + 1].wrapping_sub(seen[i % 3]));
        }
    }
}

fn put(outer: &[u8], clear: &[u8]) -> Vec<u8> {
    let mut d = clear.to_vec();
    turn(outer, &mut d);
    if sum_ok(outer) {
        let sum = md5(&d[..SUM]);
        d[SUM..].copy_from_slice(&sum);
    }
    d
}

fn md5(d: &[u8]) -> [u8; 16] {
    use md5::{Digest, Md5};
    Md5::digest(d).into()
}

fn sum_ok(d: &[u8]) -> bool {
    d.len() == SIZE && d[SUM..] == md5(&d[..SUM])
}

fn used(d: &[u8], at: usize) -> bool {
    PARTS.iter().enumerate().all(|(i, p)| le32(d, at + 0x2C + 4 * i) == *p)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(&START) && {
        let clear = put(d, d);
        (0..SLOTS).any(|i| used(&clear, slot(i)))
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if d.len() != SIZE {
        return Err(problem!(Layout, "This Silent Hill 4 save is laid out in a way this editor does not know").into());
    }
    let clear = put(d, d);
    let mut b = Builder::new(&clear);
    b.inside(d, put);
    for i in 0..SLOTS {
        let at = slot(i);
        if !used(&clear, at) {
            continue;
        }
        let row = format!("Slot {}", i + 1);
        for (name, place) in [("Henry", at + HENRY), (tx("Eileen"), at + EILEEN)] {
            let full = f32::from_bits(le32(&clear, place + FULL)).clamp(1.0, 1000.0);
            b.ranged(&["Health", &row, name], place, Kind::F32, 1, full as i64);
        }
        // How many carried places hold each item so far.
        let mut held = [0; ITEMS.len()];
        for entry in (CARRIED.start..CHEST.end).step_by(8) {
            let item = le16(&clear, at + entry + 6);
            let Some(n) = ITEMS.iter().position(|n| n.2 == item) else { continue };
            let (groups, name, _) = ITEMS[n];
            let carried = CARRIED.contains(&entry);
            let mut row = row.clone();
            if carried {
                held[n] += 1;
                // Another place with the same item gets a row of its own.
                if held[n] > 1 {
                    row = format!("{row} ({})", held[n]);
                }
            }
            let now = i64::from(le16(&clear, at + entry + 4));
            b.ranged(&[groups[usize::from(!carried)], &row, name], at + entry + 4, Kind::U16, 1, MOST.max(now));
        }
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "There is no saved game in this file yet").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..8].copy_from_slice(&START);
        for (n, (at, size)) in parts().enumerate() {
            d[at..at + 4].copy_from_slice(&(size as u32).to_le_bytes());
            if n == 0 || n > 2 {
                continue;
            }
            for (i, p) in PARTS.iter().enumerate() {
                d[at + 0x2C + 4 * i..][..4].copy_from_slice(&p.to_le_bytes());
            }
            for (place, health) in [(HENRY, 62.5f32), (HENRY + FULL, 100.0), (EILEEN, 100.0), (EILEEN + FULL, 100.0)] {
                d[at + place..][..4].copy_from_slice(&health.to_le_bytes());
            }
            let chest = [(1u16, 0x12u16), (110, 1), (4, 9)].into_iter().enumerate().map(|(i, e)| (CHEST.start + 8 * i, e));
            let carried = [(10u16, 1u16), (1, 9), (1, 9)].into_iter().enumerate().map(|(i, e)| (CARRIED.start + 8 * i, e));
            for (place, (count, item)) in chest.chain(carried) {
                let entry = at + place;
                d[entry..entry + 4].copy_from_slice(&1f32.to_le_bytes());
                d[entry + 4..entry + 6].copy_from_slice(&count.to_le_bytes());
                d[entry + 6..entry + 8].copy_from_slice(&item.to_le_bytes());
            }
        }
        // The numbers to scramble with, worked back from what a scrambled start looks like.
        let mut outer = vec![0; SIZE];
        for (n, (at, size)) in parts().enumerate() {
            let first = (size as u32).to_le_bytes();
            for (i, number) in [0xD7u8, 0x22, 0xEB, 0x28].into_iter().enumerate() {
                outer[at + i] = number.wrapping_add((n * 7) as u8) ^ first[i];
            }
        }
        turn(&outer, &mut d);
        d
    }

    #[test]
    fn a_change_keeps_the_scrambling() {
        let d = sample();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Ammo in the item box"]["Slot 1"]["Pistol bullets"], &doc.view["Health"]["Slot 2"]["Henry"]), (&110.into(), &62.5.into()));
        assert!(doc.view["Health"].get("Slot 3").is_none());
        doc.set("/Ammo in the item box/Slot 1/Pistol bullets", 999.into()).unwrap();
        doc.set("/Health/Slot 2/Henry", 100.0.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(out.iter().zip(&d).filter(|(a, b)| a != b).count() <= 6);
        let again = reader::fmt::parse_binary(&out).unwrap();
        assert_eq!((&again.view["Ammo in the item box"]["Slot 1"]["Pistol bullets"], &again.view["Health"]["Slot 2"]["Henry"]), (&999.into(), &100.0.into()));
    }

    #[test]
    fn the_sum_at_the_end_is_written_again() {
        let mut d = sample();
        let sum = md5(&d[..SUM]);
        d[SUM..].copy_from_slice(&sum);
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Ammo in the item box/Slot 1/Pistol bullets", 999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(sum_ok(&out) && out != d);
        assert_eq!(parse(&out).unwrap().view["Ammo in the item box"]["Slot 1"]["Pistol bullets"], 999);
    }

    #[test]
    fn what_is_carried_is_apart_from_the_item_box() {
        let d = sample();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.view["Ammo carried"]["Slot 1"]["Pistol bullets"], 10);
        assert_eq!(doc.view["Supplies carried"]["Slot 1 (2)"]["Nutrition drinks"], 1);
        doc.set("/Ammo carried/Slot 1/Pistol bullets", 500.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&again.view["Ammo carried"]["Slot 1"]["Pistol bullets"], &again.view["Ammo in the item box"]["Slot 1"]["Pistol bullets"]), (&500.into(), &110.into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sh4.sav", &sample(), 6);
    }
}
