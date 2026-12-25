//! Devil May Cry HD Collection, Devil May Cry 1 (`dmc1.sav`, 24,420 bytes): ten slots of 2,416
//! bytes. A used slot starts with the bytes 01 00 00 and keeps at offset 8 the byte sum of its
//! bytes from 0x10 on.
//!
//! Where the play time, red orbs and yellow orbs are kept is as published by dmcsaveeditor
//! (joaovitorbf, MIT). The slot is laid out as on the PlayStation 2 (see `dmcps2`), which gives
//! the places of the bought blue orbs, the blue orb fragments and the sum.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Devil May Cry 1 save";
const SLOT: usize = 2416;
const SIZE: usize = 10 * SLOT + 260;

fn used(d: &[u8], i: usize) -> bool {
    d[i * SLOT..i * SLOT + 3] == [1, 0, 0]
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && (0..10).any(|i| used(d, i)) && (0..10).all(|i| !used(d, i) || (d[i * SLOT + 1568..i * SLOT + 1570] != [0xFF, 0xFF]))
}

fn sum(slot: &[u8]) -> u32 {
    slot[0x10..0x970].iter().fold(0u32, |s, b| s.wrapping_add(u32::from(*b)))
}

fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    for slot in d.chunks_exact_mut(SLOT).enumerate().filter(|(i, _)| touched.iter().any(|t| t / SLOT == *i)).map(|x| x.1) {
        let s = sum(slot);
        slot[8..12].copy_from_slice(&s.to_le_bytes());
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Devil May Cry 1 save".into());
    }
    let mut b = Builder::new(d);
    for i in 0..10 {
        if !used(d, i) {
            continue;
        }
        let name = format!("Slot {}", i + 1);
        let o = i * SLOT;
        b.ranged(&[&name, "Red orbs"], o + 1588, Kind::U32, 0, 999_999_999);
        b.ranged(&[&name, "Yellow orbs"], o + 1568, Kind::U16, 0, 999);
        // Only the blue orbs bought with red orbs are counted here; the health they and the ones
        // found give is a number of its own.
        b.ranged(&[&name, "Purchased blue orbs"], o + 0x626, Kind::U8, 0, 7);
        b.ranged(&[&name, "Blue orb fragments"], o + 0x638, Kind::U32, 0, 3);
        b.ranged(&[&name, "Play time (frames, 60 per second)"], o + 44, Kind::U32, 0, 4_000_000_000);
    }
    Ok(b.finish(KIND, Checksum::Touched(fix)).with_note(crate::i18n::tr("Close the game first. Save slots that are empty are left out.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_edits_a_slot() {
        let mut d = vec![0u8; SIZE];
        d[0] = 1;
        d[1568..1570].copy_from_slice(&999u16.to_le_bytes());
        d[1588..1592].copy_from_slice(&1234u32.to_le_bytes());
        assert!(looks(&d));
        let t = parse(&d).unwrap();
        assert_eq!(t.view["Slot 1"]["Red orbs"], 1234);
        assert_eq!(t.view["Slot 1"]["Yellow orbs"], 999);
    }

    #[test]
    fn edits_orbs_and_fixes_the_slot_sum() {
        let mut d = vec![0u8; SIZE];
        d[0] = 1;
        d[0x626] = 2;
        let mut doc = parse(&d).unwrap();
        doc.set("/Slot 1/Purchased blue orbs", 7.into()).unwrap();
        doc.set("/Slot 1/Blue orb fragments", 3.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[0x626], out[0x638]), (7, 3));
        assert_eq!(u32::from_le_bytes(out[8..12].try_into().unwrap()), sum(&out[..SLOT]));
        assert_eq!(out[SLOT..], d[SLOT..]);
    }
}
