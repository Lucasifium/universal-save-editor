//! Digimon World for the PlayStation: one 8 KiB block with the save at 0x200 and an identical
//! second copy at 0x1100. In a copy the bits are at 0x1B4, the partner's condition around
//! 0x208 and stats at 0x270, the store keeps one count per item at 0x2E4, and the bag has 30
//! item numbers at 0x40C followed by 30 counts. The bits are followed by the partner's species;
//! merit points are at 0x264. A copy ends with the byte sum of its first 0x4E4 bytes and of the
//! 0xA00 bytes from 0x500 on, kept at 0x4FC; the game refuses a copy whose sum is wrong.
//!
//! The places and the item numbers come from the published cheat list (almarsguides.com) and
//! were worked out from public saves.

use super::fields::{Builder, Checksum, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Digimon World save";

const SAVE: usize = 0x200;
const COPY: usize = 0xF00;
const BITS: usize = SAVE + 0x1B4;
const MERIT: usize = SAVE + 0x264;
const SUM_AT: usize = 0x4FC;
const DISCIPLINE: usize = SAVE + 0x208;
const HAPPINESS: usize = SAVE + 0x20A;
const WEIGHT: usize = SAVE + 0x222;
const AGE: usize = SAVE + 0x22A;
const STATS: usize = SAVE + 0x270;
const STORE: usize = SAVE + 0x2E4;
const BAG: usize = SAVE + 0x40C;
const PLACES: usize = 30;

#[rustfmt::skip]
const ITEM_NAMES: [&str; 128] = ["Small Recovery", "Medium Recovery", "Large Recovery", "Super Recovery", "MP Floppy", "Medium MP", "Large MP", "Double Floppy", "Various", "Omnipotent", "Protection", "Restore", "Super Restore", "Bandage", "Medicine", "Offense Disk", "Defense Disk", "Hi Speed Disk", "Omni Disk", "Super Offense Disk", "Super Defense Disk", "Super Speed Disk", "Auto Pilot", "Offense Chip", "Defense Chip", "Brain Chip", "Quick Chip", "HP Chip", "MP Chip", "DV Chip A", "DV Chip D", "DV Chip E", "Port. Potty", "Training Manual", "Rest Pillow", "Enemy Repel", "Enemy Bell", "Health Shoe", "Meat", "Giant Meat", "Sirloin", "Super Carrot", "Hawk Radish", "Spiny Green", "Digimushroom", "Ice Mushroom", "Deluxe Mushroom", "Digipine", "Blue Apple", "Red Berry", "Gold Acorn", "Big Berry", "Sweet Nut", "Super Veggy", "Pricklypear", "Orange Banana", "Power Fruit", "Power Ice", "Speed Leaf", "Sage Fruit", "Muscle Yam", "Calm Berry", "Digianchovy", "Digisnapper", "DigiTrout", "Black Trout", "Digicatfish", "Digiseabass", "Moldy Meat", "Happymushroom", "Chain Melon", "Grey Claws", "Fireball", "Flamingwing", "Iron Hoof", "Mono Stone", "Steel Drill", "White Fang", "Black Wing", "Spike Club", "Flamingmane", "White Wing", "Torn Tatter", "Electro Ring", "Rainbowhorn", "Rooster", "Unihorn", "Horn Helmet", "Scissor Jaw", "Fertilizer", "Kogalaws", "Water Bottle", "North Star", "Red Shell", "Hard Scale", "Bluecrystal", "Ice Crystal", "Hair Grower", "Sunglasses", "Metal Part", "Fatal Bone", "Cyber Part", "Mega Hand", "Silver Ball", "Metal Armor", "Chainsaw", "Small Spear", "X Bandage", "Ray Gun", "Gold Banana", "Mysty Egg", "Red Ruby", "Beetlepearl", "Coral Charm", "Moon Mirror", "Blue Flute", "Old Fishrod", "Amazing Rod", "Leomonstone", "Mansion Key", "Gear", "Rain Plant", "Steak", "Frig Key", "AS Decoder", "Giga Hand", "Noble Mane", "Metal Banana"];

/// The byte sum a copy starting at `at` should keep.
fn sum(d: &[u8], at: usize) -> u32 {
    d[at..at + 0x4E4].iter().chain(&d[at + 0x500..at + COPY]).map(|&b| u32::from(b)).sum()
}

fn summed(d: &[u8], at: usize) -> bool {
    super::bytes::le32(d, at + SUM_AT) == sum(d, at)
}

fn fix(d: &mut Vec<u8>) {
    for at in [SAVE, SAVE + COPY] {
        let s = sum(d, at);
        d[at + SUM_AT..at + SUM_AT + 4].copy_from_slice(&s.to_le_bytes());
    }
}

fn half(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1)
        && title(d).starts_with('D')
        && d[SAVE..SAVE + 4] == [1, 0, 0, 0]
        && d[SAVE..SAVE + COPY] == d[SAVE + COPY..SAVE + 2 * COPY]
        // Four stats up to 999, then the four HP and MP values up to 9,999.
        && (0..4).all(|i| half(d, STATS + i * 2) <= 999)
        && (8..12).all(|i| half(d, STATS + i * 2) <= 9999)
        && half(d, STATS + 16) > 0
        && d[BAG..BAG + PLACES].iter().all(|i| *i == 0xFF || usize::from(*i) < ITEM_NAMES.len())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Digimon World save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    let mut both = |path: &[&str], at: usize, kind: Kind, lo: i64, hi: i64| {
        b.ranged(path, at, kind, lo, hi);
        b.mirror(path, at + COPY);
    };
    both(&["General", "Bits"], BITS, Kind::U32, 0, 999_999);
    both(&["General", "Merit points"], MERIT, Kind::U16, 0, 9999);
    for (name, at, lo, hi) in [
        ("HP", STATS + 20, 1, 9999),
        ("Max HP", STATS + 16, 1, 9999),
        ("MP", STATS + 22, 0, 9999),
        ("Max MP", STATS + 18, 0, 9999),
        ("Offense", STATS, 0, 999),
        ("Defense", STATS + 2, 0, 999),
        ("Speed", STATS + 4, 0, 999),
        ("Brains", STATS + 6, 0, 999),
        ("Happiness", HAPPINESS, -100, 100),
        ("Discipline", DISCIPLINE, 0, 100),
        ("Weight", WEIGHT, 1, 99),
        ("Age", AGE, 0, 99),
    ] {
        both(&["Partner", name], at, if lo < 0 { Kind::I16 } else { Kind::U16 }, lo, hi);
    }
    let names: Vec<(String, u64)> = ITEM_NAMES.iter().enumerate().map(|(i, n)| (n.to_string(), i as u64)).collect();
    for i in 0..PLACES {
        // The game keeps the order of the filled places elsewhere, so an empty one stays empty.
        if d[BAG + i] == 0xFF {
            continue;
        }
        let row = format!("Item slot {}", i + 1);
        both(&["Bag", &row, "Quantity"], BAG + PLACES + i, Kind::U8, 1, 99);
    }
    for (i, name) in ITEM_NAMES.iter().enumerate() {
        both(&["Item storage", name, "Quantity"], STORE + i, Kind::U8, 0, 99);
    }
    for i in (0..PLACES).filter(|i| d[BAG + i] != 0xFF) {
        let row = format!("Item slot {}", i + 1);
        b.pick(&["Bag", &row, "Item"], BAG + i, Kind::U8, &names);
        b.mirror(&["Bag", &row, "Item"], BAG + i + COPY);
    }
    // A save that does not keep the sum this way is left without it.
    let after = if summed(d, SAVE) && summed(d, SAVE + COPY) { Checksum::Custom(fix) } else { Checksum::None };
    Ok(b.finish(KIND, after).with_note(crate::i18n::tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_in_both_copies() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x13\x01");
        d[4..6].copy_from_slice(&0x8263u16.to_be_bytes());
        d[SAVE] = 1;
        d[BITS..BITS + 2].copy_from_slice(&5000u16.to_le_bytes());
        d[STATS + 16] = 200;
        d[STATS + 20] = 150;
        d[BAG..BAG + PLACES].fill(0xFF);
        d[BAG + PLACES..BAG + 2 * PLACES].fill(0xFF);
        d[BAG] = 0x26;
        d[BAG + PLACES] = 3;
        d.copy_within(SAVE..SAVE + COPY, SAVE + COPY);
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Bag/Item slot 1/Item").unwrap(), "Meat");
        assert!(doc.view.pointer("/Bag/Item slot 2").is_none());
        doc.set("/General/Bits", 70_000.into()).unwrap();
        doc.set("/General/Merit points", 500.into()).unwrap();
        doc.set("/Partner/Happiness", (-20).into()).unwrap();
        doc.set("/Bag/Item slot 1/Item", "Sirloin".into()).unwrap();
        doc.set("/Item storage/Meat/Quantity", 99.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        assert_eq!((out[BAG + COPY], out[STORE + COPY + 0x26]), (0x28, 99));
        assert!(summed(&out, SAVE) && summed(&out, SAVE + COPY));
        assert_eq!(out[HAPPINESS..HAPPINESS + 2], (-20i16).to_le_bytes());
    }
}
