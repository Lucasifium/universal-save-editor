//! Devil May Cry 3 for the PlayStation 2, its Special Edition, and that on PC (the 2006 release and
//! the HD Collection): ten save slots in one file.
//!
//! Each slot ends with a 16-bit ones' complement sum (as in network packets) and is marked 1 before
//! it. The Special Edition put four more bytes before the weapons, so everything behind them moved.
//! The PC versions keep the levels of the weapons and styles as 32-bit numbers, and a short record of
//! each slot in front, whose mark says that the slot is used.
//! The order of the values follows serpentiem/ddmk (facts only) and, for the PC, dmc3-save-converter
//! (MIT), checked against public saves.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Devil May Cry 3 (PlayStation 2) save";
pub const PC: &str = "Devil May Cry 3 save";
const SLOTS: usize = 10;

/// How a version lays its slots out.
struct Shape {
    /// Where the first slot starts, and how long a slot is.
    first: usize,
    len: usize,
    /// In a slot: the weapons, the health, the styles' levels and their experience.
    weapons: usize,
    health: usize,
    levels: usize,
    experience: usize,
    /// PC: how long the record of a slot is, its mark and sum included.
    record: Option<usize>,
}

fn shape(d: &[u8]) -> Option<Shape> {
    let ps2 = |first, len, weapons| Shape { first, len, weapons, health: weapons + 0x18, levels: weapons + 0x21, experience: weapons + 0x28, record: None };
    let pc = |first, record| Shape { first, len: 0x70C, weapons: 0x5C, health: 0xAC, levels: 0xB8, experience: 0xD0, record: Some(record) };
    match d.len() {
        18_112 => Some(ps2(0x340, 0x6C0, 0x5C)),
        18_068 => Some(ps2(0x33C, 0x6BC, 0x58)),
        18_992 => Some(pc(0x3B8, 0x40)),
        367_208 => Some(pc(0x390, 0x3C)),
        _ => None,
    }
}

fn sum(slot: &[u8]) -> u16 {
    let mut s = slot.chunks_exact(2).map(|c| u32::from(u16::from_le_bytes([c[0], c[1]]))).sum::<u32>();
    while s > 0xFFFF {
        s = (s & 0xFFFF) + (s >> 16);
    }
    s as u16
}

/// The slots with a save in them: `(number, start)`.
fn slots(d: &[u8]) -> Vec<(usize, usize)> {
    let Some(Shape { first, len, record, .. }) = shape(d) else { return vec![] };
    let slot = |n: usize| &d[first + n * len..first + (n + 1) * len];
    let used = |n: usize| record.is_none_or(|r| d[0x138 + (n + 1) * r - 4..][..2] == [1, 0]);
    (0..SLOTS).filter(|&n| used(n) && slot(n)[len - 4..len - 2] == [1, 0] && sum(slot(n)) == 0xFFFF).map(|n| (n + 1, first + n * len)).collect()
}

pub fn looks(d: &[u8]) -> bool {
    !slots(d).is_empty()
}

/// What can be carried, where its count is in a slot, and the most of it.
const ITEMS: [(&str, usize, i64); 9] = [
    ("Gold orbs", 0xD, 3),
    ("Yellow orbs", 0xE, 99),
    ("Blue orbs", 0xF, 6),
    ("Purple orbs", 0x10, 7),
    ("Blue orb fragments", 0x11, 3),
    ("Large vital stars", 0x18, 30),
    ("Small vital stars", 0x19, 30),
    ("Devil stars", 0x1A, 10),
    ("Holy water", 0x1B, 30),
];
const STYLES: [&str; 6] = ["Swordmaster", "Gunslinger", "Trickster", "Royalguard", "Quicksilver", "Doppelganger"];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Shape { weapons, health, levels, experience, record, .. } = shape(d).filter(|_| looks(d)).ok_or(problem!(OtherFile, "not a Devil May Cry 3 save"))?;
    let mut b = Builder::new(d);
    for (n, at) in slots(d) {
        let slot = format!("Slot {n}");
        let vergil = d[at + weapons] >= 0x0B;
        b.info(&["Slots", &slot, "Character"], if vergil { "Vergil" } else { "Dante" });
        b.ranged(&["Slots", &slot, "Red orbs"], at + 4, Kind::U32, 0, OPEN);
        b.ranged(&["Slots", &slot, "Health"], at + health, Kind::F32Int, 1, 20_000);
        // The Devil Trigger gauge is the next number: 3,000 with the power, and 1,000 more for each
        // purple orb. The orbs among the items are only the count of them.
        b.ranged(&["Slots", &slot, "Magic"], at + health + 4, Kind::F32Int, 0, 10_000);
        for (item, o, most) in ITEMS {
            b.ranged(&["Slots", &slot, "Items", item], at + o, Kind::U8, 0, most);
        }
        if vergil {
            continue;
        }
        for (i, style) in STYLES.into_iter().enumerate() {
            let level = levels + if record.is_some() { 4 * i } else { i };
            b.bits(&["Slots", &slot, "Style levels", style], at + level, Kind::U8, 0, 8, 1, 1, 3);
            b.ranged(&["Slots", &slot, "Style experience", style], at + experience + 4 * i, Kind::F32Int, 0, 99_999);
        }
    }
    let (kind, note) = if record.is_some() { (PC, crate::i18n::tx("Close the game and turn off Steam cloud saves first.")) } else { (KIND, crate::i18n::tx("Close the emulator first.")) };
    Ok(b.finish(kind, Checksum::Touched(fix)).with_note(note))
}

fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    let Some(Shape { first, len, .. }) = shape(d) else { return };
    for at in (0..SLOTS).map(|n| first + n * len) {
        let end = at + len;
        if touched.iter().any(|t| (at..end).contains(t)) {
            let s = !sum(&d[at..end - 2]);
            d[end - 2..end].copy_from_slice(&s.to_le_bytes());
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    const EDITIONS: [usize; 4] = [18_112, 18_068, 18_992, 367_208];

    fn sample(len: usize) -> Vec<u8> {
        let mut d = vec![0; len];
        let Shape { first, len: slot, weapons, record, .. } = shape(&d).unwrap();
        for (n, weapon) in [(0, 0x00), (2, 0x0B)] {
            let at = first + n * slot;
            d[at + 0x1B] = 5;
            d[at + weapons] = weapon;
            d[at + slot - 4] = 1;
            if let Some(r) = record {
                d[0x138 + (n + 1) * r - 4] = 1;
            }
            fix(&mut d, &[at]);
        }
        d
    }

    #[test]
    fn runs_of_edits_hold() {
        for len in EDITIONS {
            crate::edit_fuzz::edits_hold("sample", &sample(len), 30);
        }
    }

    #[test]
    fn every_edition() {
        for len in EDITIONS {
            assert!(!looks(&vec![0; len]));
            let d = sample(len);
            let Shape { first, len: slot, levels, record, .. } = shape(&d).unwrap();
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Slots/Slot 3/Character").and_then(|v| v.as_str()), Some("Vergil"));
            assert!(doc.view.pointer("/Slots/Slot 2").is_none() && doc.view.pointer("/Slots/Slot 3/Style levels").is_none());
            doc.set("/Slots/Slot 1/Red orbs", 50_000.into()).unwrap();
            doc.set("/Slots/Slot 1/Magic", 10_000.into()).unwrap();
            doc.set("/Slots/Slot 1/Style levels/Royalguard", 3.into()).unwrap();
            doc.set("/Slots/Slot 1/Style experience/Royalguard", 99_999.into()).unwrap();
            assert!(doc.set("/Slots/Slot 1/Items/Gold orbs", 4.into()).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(slots(&out).len(), 2);
            let health = shape(&d).unwrap().health;
            assert_eq!(out[first + health + 4..][..4], 10_000f32.to_le_bytes());
            assert_eq!((out[first + levels + if record.is_some() { 12 } else { 3 }], out[first + 2 * slot..] == d[first + 2 * slot..]), (2, true));
        }
    }
}
