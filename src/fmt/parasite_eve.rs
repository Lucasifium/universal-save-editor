//! Parasite Eve for the PlayStation: one 8 KiB block per save. The word at 0x1C8C is the inverted
//! CRC-16 (0x1021, starting from 0xFFFF) of the whole block with the word itself as zero.
//!
//! Aya's values start at 0x120. Her 50 places are 16-bit numbers from 0x168 on and the police
//! station's storage has 100 more from 0x11D8 on; numbers from 0x100 on point to weapons and
//! armor kept elsewhere.
//!
//! The places and item numbers follow from the memory addresses in the cheat lists on
//! almarsguides.com, checked against public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Parasite Eve save";

const CRC: usize = 0x1C8C;
const EXPERIENCE: usize = 0x120;
/// The game works the most HP out again from the stat points, so it is only shown.
const MAX_HP: usize = 0x126;
const HP: usize = 0x128;
/// Kept one lower than shown.
const LEVEL: usize = 0x12A;
const BP: usize = 0x130;
const ENERGIES: usize = 0x144;
const BONUSES: usize = 0x14A;
const CARRIED: usize = 0x168;
const CARRIED_SLOTS: usize = 50;
const STORAGE: usize = 0x11D8;
const STORAGE_SLOTS: usize = 100;
/// The last item that is not a key or a piece of equipment.
const LAST_ITEM: usize = 0x36;

const ENERGY_NAMES: [&str; 13] = ["Heal 1", "Heal 2", "Heal 3", "Detox", "Medic", "Barrier", "Energy Shot", "Scan", "Slow", "Haste", "Confuse", "Gene Heal", "Preraise"];
/// By number; the ones left empty have no sure name.
const ITEM_NAMES: [&str; LAST_ITEM + 1] = ["", "Bullets +6", "Bullets +15", "Bullets +30", "DNA Bullets", "Rocket Ammo", "Medicine 1", "Medicine 2", "Medicine 3", "Medicine 4", "Full Recovery", "Super Junk", "Duper Junk", "Cure-P", "Cure-D", "Cure-C", "Cure-M", "Full Cure", "Revive", "", "Junk", "Trading Card", "Tool", "Super Tool", "", "", "Bullet Crate", "Rocket Crate", "Maeda Crate", "Offense +1", "Offense +2", "Offense +3", "Offense +4", "Range +1", "Range +2", "Range +3", "Range +4", "Bullet Capacity +1", "Bullet Capacity +2", "Bullet Capacity +3", "Bullet Capacity +4", "Defense +1", "Defense +2", "Defense +3", "Defense +4", "Critical Evade +1", "Critical Evade +2", "Critical Evade +3", "Critical Evade +4", "Parasite Energy +1", "Parasite Energy +2", "Parasite Energy +3", "Parasite Energy +4", "Tool Kit", "Super Tool Kit"];

fn check(d: &[u8]) -> u16 {
    let mut c = 0xFFFFu16;
    for (i, x) in d.iter().enumerate() {
        c ^= if i == CRC || i == CRC + 1 { 0 } else { u16::from(*x) << 8 };
        for _ in 0..8 {
            c = if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 };
        }
    }
    !c
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).starts_with("PE-") && d[CRC..CRC + 2] == check(d).to_le_bytes()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Parasite Eve save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.bits(&["Aya", "Level"], LEVEL, Kind::U8, 0, 8, 1, 1, 99);
    b.ranged(&["Aya", "Experience"], EXPERIENCE, Kind::U32, 0, 9_999_999);
    let word = |at: usize| i64::from(u16::from_le_bytes([d[at], d[at + 1]]));
    b.ranged(&["Aya", "HP"], HP, Kind::U16, 0, word(MAX_HP).max(word(HP)));
    b.info(&["Aya", "Max HP"], word(MAX_HP));
    // The most the game lets them come to.
    b.ranged(&["Aya", "Bonus points"], BP, Kind::U32, 0, 99_999);
    for (k, name) in ["Offense", "Defense", "Parasite energy", "Recovery", "Active time", "Item capacity"].iter().enumerate() {
        // Ten for every level gained, and the bonus points put in on top.
        b.ranged(&["Stat points", name], BONUSES + k * 2, Kind::U16, 0, 9999);
    }
    for (k, name) in ENERGY_NAMES.iter().enumerate() {
        b.tick(&["Parasite energies", name, "Learned"], ENERGIES, Kind::U16, k as u32);
    }
    let named = (1..ITEM_NAMES.len()).filter(|i| !ITEM_NAMES[*i].is_empty()).map(|i| (ITEM_NAMES[i].to_string(), i as u64));
    let options = Choices::new(&std::iter::once(("(empty)".to_string(), 0)).chain(named).collect::<Vec<_>>());
    // Keys and equipment aren't among the choices, so those places are left out.
    for (list, at, n) in [("Items", CARRIED, CARRIED_SLOTS), ("Storage", STORAGE, STORAGE_SLOTS)] {
        for i in 0..n {
            b.pick_from(&[list, &format!("Item slot {}", i + 1), "Item"], at + i * 2, Kind::U16, &options);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    let v = check(d);
    d[CRC..CRC + 2].copy_from_slice(&v.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_check() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        // "PE-" in wide letters.
        d[4..10].copy_from_slice(&[0x82, 0x6F, 0x82, 0x64, 0x81, 0x7C]);
        d[HP] = 45;
        d[MAX_HP] = 45;
        d[ENERGIES] = 0x81;
        d[CARRIED] = 6;
        d[CARRIED + 2..CARRIED + 4].copy_from_slice(&[0, 1]);
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Aya/Level").unwrap(), 1);
        assert_eq!(doc.view.pointer("/Parasite energies/Scan/Learned").unwrap(), true);
        assert!(doc.view.pointer("/Items/Item slot 2").is_none());
        assert!(!doc.editable.contains_key("/Aya/Max HP"));
        assert!(doc.set("/Aya/HP", 46.into()).is_err());
        doc.set("/Aya/HP", 30.into()).unwrap();
        doc.set("/Aya/Level", 99.into()).unwrap();
        doc.set("/Parasite energies/Haste/Learned", true.into()).unwrap();
        doc.set("/Items/Item slot 1/Item", "Revive".into()).unwrap();
        doc.set("/Storage/Item slot 100/Item", "Tool".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!((out[HP], out[MAX_HP]), (30, 45));
        assert_eq!((out[LEVEL], out[ENERGIES + 1], out[CARRIED], out[STORAGE + 198]), (98, 2, 0x12, 0x16));
        d[0x1000] ^= 1;
        assert!(!looks_like(&d));
    }
}
