//! Mega Man X8's `gamedata.wss`: the game as it was left, a line of facts about each of the five
//! slots, then the slots themselves. Each part ends in a check: its 16-bit words add up to
//! 0xFFFF when what runs over the top is added back at the bottom.

use super::super::bytes::{le16, le32, put16};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

const KIND: &str = "Mega Man X8 save";
const SLOTS: usize = 5;
const HEAD: usize = 0x204;
const FACTS: usize = 0x38;
const SLOT: usize = 0x804;
const SIZE: usize = HEAD + SLOTS * (FACTS + SLOT);
/// Where the metals are among the facts and, twice, in the slot.
const FACT_METALS: usize = 0x1A;
const METALS: [usize; 2] = [0x1C, 0x20];
/// A byte for each chip, 1 once it is made; the PlayStation 2 game keeps them in the same order.
const CHIPS: [(&str, usize, std::ops::RangeInclusive<usize>); 3] = [("X's chips", 0x203, 0..=0xD), ("Zero's chips", 0x24B, 0..=0x16), ("Axl's chips", 0x293, 0..=0x16)];
/// An empty name is a place that isn't used; Axl goes without the ones only Zero has.
const CHIP_NAMES: [&str; 23] = [
    "Life Up", "Life Up +1", "Life Up +2", "", "Weapon Up", "Weapon Up +1", "Weapon Up +2", "", "Double Barrier", "Speedy Recovery", "Chain Combo", "Super Recover",
    "Spike Walker", "Weapon Converter", "Shock Absorber", "Saber Skill +1", "Saber Skill +2", "D Glaive", "K Knuckle", "B Fan", "T Breaker", "X Blade", "Shield Armor",
];
const NOT_AXLS: [usize; 8] = [0xD, 0xF, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15];
/// The highest in public saves.
const MOST_METALS: i64 = 9_775_556;

fn facts(slot: usize) -> usize {
    HEAD + slot * FACTS
}

fn data(slot: usize) -> usize {
    HEAD + SLOTS * FACTS + slot * SLOT
}

fn parts() -> impl Iterator<Item = Range<usize>> {
    std::iter::once(0..HEAD).chain((0..SLOTS).map(|i| facts(i)..facts(i) + FACTS)).chain((0..SLOTS).map(|i| data(i)..data(i) + SLOT))
}

fn sum(d: &[u8]) -> u16 {
    let mut all: u32 = d.chunks_exact(2).map(|w| u32::from(le16(w, 0))).sum();
    while all > 0xFFFF {
        all = (all & 0xFFFF) + (all >> 16);
    }
    all as u16
}

fn seal(d: &mut Vec<u8>) {
    for part in parts() {
        let end = part.end - 2;
        // A slot that was never used may hold nothing at all.
        if d[part.clone()].iter().any(|b| *b != 0) {
            let check = !sum(&d[part.start..end]);
            put16(d, end, check);
        }
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && parts().next().is_some_and(|p| sum(&d[p]) == 0xFFFF) && parts().all(|p| matches!(sum(&d[p]), 0 | 0xFFFF))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    for i in 0..SLOTS {
        let (at, slot) = (facts(i), data(i));
        let [year, month, day, hour, minute] = std::array::from_fn(|n| le16(d, at + 2 * n));
        if year == 0 {
            continue;
        }
        let name = format!("Slot {}", i + 1);
        let path = ["Slots", &name, tx("Metals")];
        let metals = le32(d, slot + METALS[0]);
        b.ranged(&path, slot + METALS[0], Kind::U32, 0, MOST_METALS.max(metals.into()));
        for copy in [slot + METALS[1], at + FACT_METALS] {
            if le32(d, copy) == metals {
                b.mirror(&path, copy);
            }
        }
        let seconds = le32(d, slot);
        b.info(&["Slots", &name, tx("Play time")], format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60));
        b.info(&["Slots", &name, tx("Saved on")], format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}"));
        for (whose, first, all) in CHIPS {
            for n in all.filter(|n| !CHIP_NAMES[*n].is_empty() && !(whose == "Axl's chips" && NOT_AXLS.contains(n))) {
                b.pick(&[&name, whose, CHIP_NAMES[n]], slot + first + n, Kind::U8, &[("No".into(), 0), ("Yes".into(), 1)]);
            }
        }
    }
    if b.is_empty() {
        return Err(ODD.into());
    }
    Ok(b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
mod tests {
    use super::super::super::bytes::put32;
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[0x44] = 99;
        for (i, metals) in [(0, 30_645), (4, 102_233)] {
            for (n, v) in [2005, 7, 31, 10, 5, 16].into_iter().enumerate() {
                put16(&mut d, facts(i) + 2 * n, v);
            }
            put32(&mut d, facts(i) + FACT_METALS, metals);
            put32(&mut d, data(i), 29_466);
            put32(&mut d, data(i) + METALS[0], metals);
            put32(&mut d, data(i) + METALS[1], metals);
        }
        seal(&mut d);
        d
    }

    #[test]
    fn metals_of_a_slot() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Slots"]["Slot 5"]["Play time"], &doc.view["Slots"]["Slot 5"]["Saved on"]), (&"8:11:06".into(), &"2005-07-31 10:05".into()));
        assert_eq!(doc.view["Slots"].as_object().unwrap().len(), 2);
        doc.set("/Slots/Slot 5/Metals", 999_999.into()).unwrap();
        doc.set("/Slot 5/Zero's chips/D Glaive", "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(out[data(4) + 0x24B + 17], 1);
        assert_eq!([le32(&out, facts(4) + FACT_METALS), le32(&out, data(4) + METALS[1])], [999_999; 2]);
        assert_eq!(out[..facts(4)], d[..facts(4)]);
        let mut bad = d.clone();
        bad[data(1) + 9] = 1;
        assert!(!looks(&bad));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("gamedata.wss", &sample(), 30);
    }
}
