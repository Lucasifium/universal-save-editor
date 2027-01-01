//! Sonic Mania (PC): `SaveData.bin`, 65,536 bytes. Eight Mania Mode slots from 0x0000, the
//! Extras block at 0x2400 and three Encore Mode slots from 0x2800, each slot 1,024 bytes.
//! Nothing is checksummed.
//!
//! Slot layout (facts from the public MIT-licensed save format notes of the Sonic Mania
//! save editor by jcfieldsdev): state 0x58, character 0x5C, stage 0x60, lives 0x64, score
//! (u32) 0x68, Chaos Emeralds bit field 0x70, continues 0x74, next special stage 0x7C, options
//! bit field 0x84.
//! Extras: one byte for each Blue Spheres stage at 0x56 (1 silver, 2 gold) and the totals the
//! game keeps of them, gold at 0x11C and silver or better at 0x120.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::{Rules, TreeDoc};
use serde_json::Value;

pub const KIND: &str = "Sonic Mania save";
const SIZE: usize = 65_536;
const SLOTS: [(&str, usize); 11] = [
    ("Mania slot 1", 0x0000), ("Mania slot 2", 0x0400), ("Mania slot 3", 0x0800), ("Mania slot 4", 0x0C00),
    ("Mania slot 5", 0x1000), ("Mania slot 6", 0x1400), ("Mania slot 7", 0x1800), ("Mania slot 8", 0x1C00),
    ("Encore slot 1", 0x2800), ("Encore slot 2", 0x2C00), ("Encore slot 3", 0x3000),
];
const STATES: [&str; 3] = ["New", "In progress", "Cleared"];
const CHARACTERS: [&str; 7] = ["Sonic & Tails", "Sonic", "Tails", "Knuckles", "Mighty", "Ray", "Encore team"];
const STAGES: [&str; 13] = [
    "Green Hill", "Chemical Plant", "Studiopolis", "Flying Battery", "Press Garden", "Stardust Speedway", "Hydrocity",
    "Mirage Saloon", "Oil Ocean", "Lava Reef", "Metallic Madness", "Titanic Monarch", "Egg Reverie (cleared)",
];

const ABILITIES: [(&str, u64); 3] = [("Drop Dash", 0), ("Super Peel Out", 5), ("Insta-Shield", 6)];
const EMERALDS: [&str; 7] = ["Green emerald", "Yellow emerald", "Purple emerald", "Pink emerald", "Gray emerald", "Blue emerald", "Red emerald"];
const MEDALS: usize = 0x2400 + 0x56;
pub const MEDALLIONS: [&str; 3] = ["No medallion", "Silver", "Gold"];

/// The game's own totals of the medallions.
fn total(d: &mut Vec<u8>, touched: &[usize]) {
    if touched.iter().any(|a| (MEDALS..MEDALS + 32).contains(a)) {
        let at_least = |n: u8| d[MEDALS..MEDALS + 32].iter().filter(|&&m| m >= n).count() as u8;
        let (gold, silver) = (at_least(2), at_least(1));
        d[0x2400 + 0x11C] = gold;
        d[0x2400 + 0x120] = silver;
    }
}

/// 64 KiB with the unused end empty and every slot's header bytes and values in range.
pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE
        && d[MEDALS..MEDALS + 32].iter().all(|&m| m <= 2)
        && d[0x3400..].iter().all(|&b| b == 0)
        && SLOTS.iter().all(|&(_, o)| d[o..o + 0x58].iter().all(|&b| b == 0) && d[o + 0x58] <= 2 && d[o + 0x60] <= 12 && d[o + 0x64] <= 99 && d[o + 0x5C] <= 6)
        && SLOTS.iter().any(|&(_, o)| d[o + 0x58] != 0)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Sonic Mania save").into());
    }
    let mut b = Builder::new(d);
    for (name, o) in SLOTS {
        b.named(&[name, "State"], o + 0x58, Kind::U8, &STATES);
        b.named(&[name, "Character"], o + 0x5C, Kind::U8, &CHARACTERS);
        b.named(&[name, "Zone"], o + 0x60, Kind::U8, &STAGES);
        b.ranged(&[name, "Lives"], o + 0x64, Kind::U8, 0, OPEN);
        b.ranged(&[name, "Score"], o + 0x68, Kind::U32, 0, OPEN);
        for (i, e) in EMERALDS.iter().enumerate() {
            b.tick(&[name, e], o + 0x70, Kind::U8, i as u32);
        }
        b.ranged(&[name, "Continues"], o + 0x74, Kind::U8, 0, OPEN);
        // Stored from 0; the game's stages are counted from 1.
        b.bits(&[name, "Next special stage"], o + 0x7C, Kind::U8, 0, 8, 1, 1, 7);
        if name.starts_with("Mania") {
            b.tick(&[name, "Debug Mode"], o + 0x84, Kind::U8, 0);
            b.tick(&[name, "& Knuckles"], o + 0x84, Kind::U8, 1);
            b.tick(&[name, "No time limit"], o + 0x84, Kind::U8, 5);
            b.pick_bits(&[name, "Sonic's ability"], o + 0x84, Kind::U8, 2, 3, &ABILITIES.map(|(n, v)| (n.to_string(), v)));
        }
    }
    for i in 0..32 {
        b.named(&["Medallions", &format!("Stage {:02}", i + 1), "Medallion"], MEDALS + i, Kind::U8, &MEDALLIONS);
    }
    let mut doc = b.finish(KIND, Checksum::Touched(total));
    doc.rule(std::sync::Arc::new(OneInUse));
    Ok(doc.with_note(crate::i18n::tx("Close the game first. Play times are not shown.")))
}

/// A file whose slots are all new is one without a save (see `looks`).
#[derive(Debug)]
struct OneInUse;

impl Rules for OneInUse {
    fn derived(&self, _ptr: &str, _view: &Value) -> Vec<(String, Value)> {
        vec![]
    }
    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let used = |slot: &str| view[slot]["State"] != STATES[0] && ptr != format!("/{slot}/State");
        if ptr.ends_with("/State") && v == STATES[0] && !SLOTS.iter().any(|(slot, _)| used(slot)) {
            return Err(crate::i18n::tx("one slot has to stay in use").into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_slot_in_use_stays() {
        let mut d = vec![0u8; SIZE];
        d[SLOTS[0].1 + 0x58] = 1;
        let mut doc = parse(&d).unwrap();
        let state = |i: usize| format!("/{}/State", SLOTS[i].0);
        assert!(doc.set(&state(0), STATES[0].into()).is_err());
        doc.set(&state(1), STATES[2].into()).unwrap();
        doc.set(&state(0), STATES[0].into()).unwrap();
        assert!(looks(&doc.to_bytes().unwrap()));
    }
}
