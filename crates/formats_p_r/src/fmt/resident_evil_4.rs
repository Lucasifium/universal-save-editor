//! Resident Evil 4 (2007 PC version) `savedata.dat`: the sizes of its parts, 60 bytes for the
//! whole file and 20 slots of 42,336 bytes, then the number of the slot saved last. The first part
//! ends with its CRC-32. A slot has two: one in front for the 28 bytes of its line in the load
//! menu, and one at its end for everything before it. Bytes go in at the top of the register,
//! which starts at 0 and isn't inverted.

use super::bytes::{le16_or_0, u32_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::crc32_msb;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

const KIND: &str = "Resident Evil 4 save";
const SLOTS: usize = 20;
const SLOT: usize = 42_336;
const COMMON: usize = 60;
const COMMON_AT: usize = 4 * (1 + SLOTS);
const FIRST: usize = COMMON_AT + COMMON;
const SIZE: usize = FIRST + SLOTS * SLOT + 4;

/// Places in a slot.
const MENU: std::ops::Range<usize> = 4..32;
const SECONDS: usize = 0x14;
const PESETAS: usize = 0x2c;
const HEALTH: usize = 0x36;
const ASHLEY: usize = 0x3a;
/// What the hero carries: 384 places of 12 bytes with the item, how many, the rounds loaded, and
/// where it lies in the case.
const ITEMS: usize = 0x3524;
const ITEM: usize = 12;
const PLACES: usize = 384;

const MOST_PESETAS: i64 = OPEN;
const MOST_HEALTH: i64 = 2400;

/// Ammunition, and how much of it one place in the case holds.
const AMMO: [(u16, &str, i64); 9] = [
    (4, tx("Handgun ammo"), 50),
    (24, tx("Shotgun shells"), 15),
    (7, tx("Rifle ammo"), 10),
    (32, tx("TMP ammo"), 100),
    (0, tx("Magnum ammo"), 10),
    (26, tx("Handcannon ammo"), 10),
    (70, tx("Mine-darts"), 10),
    (17, tx("Bowgun bolts"), 20),
    (114, tx("Arrows"), 20),
];

fn slot_at(n: usize) -> usize {
    FIRST + n * SLOT
}

/// The two checksums of the slot at `at`: where each is, and what it should be.
fn sums(d: &[u8], at: usize) -> [(usize, u32); 2] {
    let front = crc32_msb(0, &d[at + MENU.start..at + MENU.end]);
    let whole = crc32_msb(crc32_msb(0, &front.to_le_bytes()), &d[at + 4..at + SLOT - 4]);
    [(at, front), (at + SLOT - 4, whole)]
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && u32_at(d, 0) == Some(COMMON as u32) && (1..=SLOTS).all(|n| u32_at(d, 4 * n) == Some(SLOT as u32))
}

fn seal(d: &mut Vec<u8>) {
    for n in 0..SLOTS {
        for (at, sum) in sums(d, slot_at(n)) {
            d[at..at + 4].copy_from_slice(&sum.to_le_bytes());
        }
    }
}

/// Where the stacks of an item are, and how many each holds.
fn stacks(d: &[u8], slot: usize, id: u16) -> Vec<(usize, i64)> {
    let places = (0..PLACES).map(|n| slot + ITEMS + n * ITEM);
    places.filter(|at| le16_or_0(d, *at) == id).map(|at| (at + 2, le16_or_0(d, at + 2).into())).collect()
}

/// Spreads the new number of rounds over the stacks there are, at least one in each.
fn refill(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let bad = || "The ammo can't be written.".to_string();
    for (tag, value) in changes {
        let (slot, kind) = tag.split_once(' ').ok_or_else(bad)?;
        let slot = slot_at(slot.parse().map_err(|_| bad())?);
        let (id, _, most) = *AMMO.get(kind.parse::<usize>().map_err(|_| bad())?).ok_or_else(bad)?;
        let stacks = stacks(d, slot, id);
        let mut left = value.parse::<i64>().map_err(|_| bad())? - stacks.len() as i64;
        for (at, now) in stacks {
            let more = left.clamp(0, most.max(now) - 1);
            left -= more;
            d[at..at + 2].copy_from_slice(&((1 + more) as u16).to_le_bytes());
        }
        if left != 0 {
            return Err(bad());
        }
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("This Resident Evil 4 save doesn't have the size it should.".into());
    }
    let mut b = Builder::new(d);
    for n in 0..SLOTS {
        let at = slot_at(n);
        let slot = &format!("Slot {}", n + 1);
        if d[at..at + SLOT].iter().all(|x| *x == 0) {
            continue;
        }
        if sums(d, at).iter().any(|(at, sum)| u32_at(d, *at) != Some(*sum)) {
            return Err(problem!(Checksum, fmt "The checksum of slot {} doesn't match, so the save may be damaged", n + 1));
        }
        let seconds = u32_at(d, at + SECONDS).unwrap_or(0);
        b.info(&["Slots", slot, tx("Play time")], format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60));
        b.ranged(&["Slots", slot, tx("Pesetas")], at + PESETAS, Kind::I32, 0, MOST_PESETAS);
        let most = i64::from(le16_or_0(d, at + HEALTH + 2));
        b.ranged(&["Slots", slot, tx("Health")], at + HEALTH, Kind::I16, 1, most);
        b.ranged(&["Slots", slot, tx("Highest health")], at + HEALTH + 2, Kind::I16, most, MOST_HEALTH.max(most));
        let ashley = i64::from(le16_or_0(d, at + ASHLEY + 2));
        if ashley > 0 {
            b.ranged(&["Slots", slot, tx("Ashley's health")], at + ASHLEY, Kind::I16, 1, ashley);
        }
        for (kind, (id, name, most)) in AMMO.into_iter().enumerate() {
            let stacks = stacks(d, at, id);
            if !stacks.is_empty() && stacks.iter().all(|s| s.1 > 0) {
                let (now, room) = stacks.iter().fold((0, 0), |sum, s| (sum.0 + s.1, sum.1 + most.max(s.1)));
                b.count(&["Ammo", slot, name], now, stacks.len() as i64, room, format!("{n} {kind}"));
            }
        }
        super::re4::weapons_and_treasures(&mut b, d, at, slot);
    }
    Ok(b.finish_with(KIND, Checksum::Custom(seal), Some(refill)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_ITEM: u16 = 0xffff;
    const SPINEL: u16 = 87;

    fn put(d: &mut [u8], at: usize, v: u16) {
        d[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        put(&mut d, 0, COMMON as u16);
        (1..=SLOTS).for_each(|n| put(&mut d, 4 * n, SLOT as u16));
        for n in [0, 3] {
            let s = slot_at(n);
            put(&mut d, s + SECONDS, 7919);
            put(&mut d, s + PESETAS, 5400);
            for (at, v) in [(HEALTH, 1705), (HEALTH + 2, 2000), (ASHLEY, 210), (ASHLEY + 2, 600)] {
                put(&mut d, s + at, v);
            }
            (0..PLACES).for_each(|k| put(&mut d, s + ITEMS + k * ITEM, NO_ITEM));
            for (k, id, many) in [(0, 35, 0), (1, 4, 50), (2, 24, 19), (5, 4, 7), (6, SPINEL, 3)] {
                put(&mut d, s + ITEMS + k * ITEM, id);
                put(&mut d, s + ITEMS + k * ITEM + 2, many);
            }
            d[s + 0xA458..s + 0xA45E].copy_from_slice(&[35, 0, 7, 3, 3, 6]);
        }
        seal(&mut d);
        d
    }

    #[test]
    fn money_health_and_ammo_change_with_the_checksums() {
        let d = sample();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Slots"].as_object().unwrap().len(), 2);
        assert_eq!(doc.view["Slots"]["Slot 4"]["Play time"], "2:11:59");
        assert_eq!(doc.view["Ammo"]["Slot 1"], serde_json::json!({ "Handgun ammo": 57, "Shotgun shells": 19 }));
        doc.set("/Slots/Slot 1/Pesetas", 123_456.into()).unwrap();
        assert!(doc.set("/Slots/Slot 1/Health", 2001.into()).is_err());
        doc.set("/Ammo/Slot 1/Handgun ammo", 61.into()).unwrap();
        assert!(doc.set("/Ammo/Slot 1/Handgun ammo", 101.into()).is_err());
        doc.set("/Treasures/Spinel (Slot 1)/Quantity", 40.into()).unwrap();
        doc.set("/Weapons/Handgun (Slot 1)/Firepower", 3.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(again.view["Treasures"], doc.view["Treasures"]);
        assert_eq!(again.view["Weapons"], doc.view["Weapons"]);
        assert_eq!(again.view["Slots"]["Slot 1"]["Pesetas"], 123_456);
        assert_eq!(stacks(&out, slot_at(0), 4).iter().map(|s| s.1).collect::<Vec<_>>(), [50, 11]);
        assert_eq!(out[slot_at(1)..], d[slot_at(1)..]);
    }

    #[test]
    fn a_wrong_checksum_is_refused() {
        let mut d = sample();
        d[slot_at(3) + 0x100] ^= 1;
        assert!(looks(&d) && parse(&d).is_err());
        assert!(!looks(&d[1..]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("savedata.dat", &sample(), 20);
    }
}
