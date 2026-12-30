//! Okami HD on PC: one file of 30 slots, 0x172A0 bytes each. A used slot starts with 00 00 40 40
//! and keeps at 8 the XOR of all its other 64-bit words. Money, praise and the bag are at fixed
//! places, counts as 16-bit numbers.
//!
//! Offsets and checksum from Shintensu's OriginEdit (MIT), checked against public saves.

use super::bytes::{le16, le32};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Okami HD save";

const SLOT: usize = 0x172A0;
const SLOTS: usize = 30;
const SEED: u64 = 0x9be6_fa3b_72af_da1d;
const MONEY: usize = 0xF0;
const PRAISE: usize = 0x22;
const TOTAL_PRAISE: usize = 0x24;
/// Each with the most it can be, and where that limit is kept itself.
const BARS: [(&str, usize, &str, Kind, i64); 3] = [("Health", 0x18, "Max health", Kind::U16, 6000), ("Food", 0x1c, "Max food", Kind::U16, 800), ("Ink", 0xe8, "Max ink", Kind::U32, 153_600)];
const ITEMS: [(&str, usize); 21] = [("Holy Bone L", 0x148), ("Holy Bone M", 0x25c), ("Holy Bone S", 0x25e), ("Exorcism Slip L", 0x150), ("Exorcism Slip M", 0x152), ("Exorcism Slip S", 0x154), ("Peace Bell", 0x156), ("Vengeance Slip", 0x158), ("Inkfinity Stone", 0x15a), ("Mermaid Coin", 0x15c), ("Golden Peach", 0x15e), ("Demon Fang", 0x17e), ("Feedbag (meat)", 0x260), ("Feedbag (herbs)", 0x262), ("Feedbag (seeds)", 0x264), ("Feedbag (fish)", 0x266), ("Traveler's Charm", 0x220), ("Steel Fist Sake", 0x272), ("Steel Soul Sake", 0x274), ("Godly Charm", 0x276), ("Gold Dust", 0x27c)];
const TREASURES: [(&str, usize); 37] = [("Fog Pot", 0x27e), ("White Porcelain Pot", 0x280), ("Kutani Pottery", 0x282), ("Incense Burner", 0x286), ("Vase", 0x288), ("Silver Pocket Watch", 0x28a), ("Rat Statue", 0x28c), ("Bull Horn", 0x28e), ("Etched Glass", 0x292), ("Lacquerware Set", 0x294), ("Wooden Bear", 0x296), ("Glass Beads", 0x29a), ("Dragonfly Bead", 0x29c), ("Coral Fragment", 0x2a0), ("Crystal", 0x2a2), ("Pearl", 0x2a4), ("Ruby Tassels", 0x2a6), ("Bull Statue", 0x2a8), ("Tiger Statue", 0x2aa), ("Rabbit Statue", 0x2ac), ("Dragon Statue", 0x2ae), ("Snake Statue", 0x2b0), ("Horse Statue", 0x2b2), ("Sheep Statue", 0x2b4), ("Monkey Statue", 0x2b6), ("Rooster Statue", 0x2b8), ("Dog Statue", 0x2ba), ("Boar Statue", 0x2bc), ("Cat Statue", 0x2be), ("Sapphire Tassels", 0x2c0), ("Emerald Tassels", 0x2c2), ("Turquoise Tassels", 0x2c4), ("Agate Tassels", 0x2c6), ("Amber Tassels", 0x2c8), ("Cat's Eye Tassels", 0x2ca), ("Amethyst Tassels", 0x2cc), ("Jade Tassels", 0x2ce)];

fn sum(slot: &[u8]) -> u64 {
    slot.chunks_exact(8).enumerate().filter(|(i, _)| *i != 1).fold(SEED, |a, (_, w)| a ^ u64::from_le_bytes(w.try_into().expect("8 bytes")))
}

fn used(slot: &[u8]) -> bool {
    slot.starts_with(&[0, 0, 0x40, 0x40]) && le32(slot, 4) != u32::MAX
}

fn sound(slot: &[u8]) -> bool {
    slot[8..16] == sum(slot).to_le_bytes()
}

pub fn looks_like(d: &[u8]) -> bool {
    d.len() == SLOT * SLOTS && d.chunks_exact(SLOT).any(used) && d.chunks_exact(SLOT).filter(|s| used(s)).all(sound)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err("not an Okami HD save".into());
    }
    let mut b = Builder::new(d);
    let many = d.chunks_exact(SLOT).filter(|s| used(s)).count() > 1;
    for (n, slot) in d.chunks_exact(SLOT).enumerate().filter(|(_, s)| used(s)) {
        let at = n * SLOT;
        let name = format!("Slot {}", n + 1);
        // The highest in public saves.
        b.ranged(&["General", &name, "Money"], at + MONEY, Kind::U32, 0, i64::from(le32(slot, MONEY)).max(193_177));
        for (label, off, most) in [("Praise", PRAISE, 1100), ("Total praise", TOTAL_PRAISE, 7120)] {
            b.ranged(&["General", &name, label], at + off, Kind::U16, 0, most.max(i64::from(le16(slot, off))));
        }
        for (label, off, limit, kind, most) in BARS {
            let step = if matches!(kind, Kind::U32) { 4 } else { 2 };
            b.ranged(&["General", &name, label], at + off, kind, 0, most);
            b.ranged(&["General", &name, limit], at + off + step, kind, 1, most);
        }
        for (page, list) in [("Items", &ITEMS[..]), ("Treasures", &TREASURES[..])] {
            for &(item, off) in list {
                let row = if many { format!("{item} ({name})") } else { item.to_string() };
                b.shown(&[page, &row, "Count"], at + off, Kind::U16);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

fn fix(d: &mut Vec<u8>) {
    for slot in d.chunks_exact_mut(SLOT) {
        if used(slot) {
            let v = sum(slot).to_le_bytes();
            slot[8..16].copy_from_slice(&v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_checksum() {
        let mut d = vec![0u8; SLOT * SLOTS];
        d[2..4].copy_from_slice(&[0x40, 0x40]);
        d[MONEY] = 7;
        for s in d.chunks_exact_mut(SLOT).skip(1) {
            s[4..8].fill(0xFF);
        }
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/General/Slot 1/Money", 5000.into()).unwrap();
        doc.set("/Items/Golden Peach/Count", 12.into()).unwrap();
        doc.set("/General/Slot 1/Max ink", 153_600.into()).unwrap();
        assert!(doc.set("/General/Slot 1/Health", 6001.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!((le32(&out, MONEY), out[0x15e], le32(&out, 0xec)), (5000, 12, 153_600));
        assert_eq!(out[SLOT..], d[SLOT..]);
        crate::edit_fuzz::edits_hold("OKAMI", &out, 8);
        d[MONEY] = 8;
        assert!(!looks_like(&d));
    }
}
