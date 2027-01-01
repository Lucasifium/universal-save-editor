//! Lunar: Silver Star Story Complete for the PlayStation: one 8 KiB block per save, marked
//! "LUNAR_v010" at 0x200. Eleven characters have 0x40 bytes each from 0x358 on, the shared bag is
//! one byte per item from 0x698 on, and the last 32-bit word is the sum of all the others.
//!
//! The places and item numbers follow from the memory addresses in the cheat lists on
//! almarsguides.com, checked against public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Lunar: Silver Star Story Complete save";

const NAMES: [&str; 11] = ["Alex", "Nash", "Jessica", "Mia", "Kyle", "Luna", "Ramus", "Ghaleon", "Laike", "Tempest", "Alex (Dragonmaster)"];
const CHARACTERS: usize = 0x358;
const STRIDE: usize = 0x40;
const LEVEL: usize = 0x1C;
/// Attack, defense, agility, wisdom and magic endurance: the bare values are bytes from `BASE` on,
/// and the values with the equipment added are 16-bit numbers from `TOTAL` on.
const BASE: usize = 0x14;
const TOTAL: usize = 0x08;
/// Luck without and with the equipment.
const LUCK: usize = 0x1B;
const LUCK_TOTAL: usize = 0x1D;
const SILVER: usize = 0x714;
const SILVER_MAX: i64 = 9_999_999;
const BAG: usize = 0x698;
const BAG_SLOTS: usize = 96;
const SUM: usize = 0x1FFC;

/// Every item by its number: weapons, armor, shields, helmets, accessories, then the rest.
const ITEM_NAMES: [&str; 182] = ["(empty)", "Dagger", "Short Sword", "Long Sword", "Broad Sword", "Saber", "Ice Blade", "Silver Sword", "Samurai Blade", "Flame Sword", "Bastard Sword", "Great Sword", "Wind Sword", "Crystal Sword", "Dark Sword", "Master Sword", "Insane Sword", "Althena's Sword", "Mace", "Flail", "Ice Mace", "Water Mace", "Judgment Mace", "Holy Mace", "Dark Mace", "Sling", "Poison Darts", "Small Bow", "Battle Bow", "Stone Bow", "Holy Bow", "Pixie's Bow", "Dream Bow", "Starlight Bow", "Fortune Cane", "Water Cane", "Fire Cane", "Dream Cane", "Ice Cane", "Ethereal Cane", "Sage's Cane", "Wind Cane", "Dragon Cane", "", "Peasant Clothes", "Heavy Clothes", "Leather Clothes", "Leather Armor", "Iron Armor", "Chain Mail", "Steel Armor", "Holy Armor", "Silver Armor", "Carapace Armor", "Dark Armor", "Insane Armor", "Dragon Armor", "Cool Clothes", "Purity Clothes", "Sage's Clothes", "Radiance Clothes", "Saint Clothes", "Holy Clothes", "Robe", "Magic Robe", "Sorcerer's Robe", "Intelligent Robe", "Saint's Robe", "Wisdom Robe", "Spirit Robe", "Sage's Robe", "Holy Robe", "Aegis Robe", "", "Garbage Can Lid", "Wooden Shield", "Iron Shield", "Silver Shield", "Steel Shield", "Holy Shield", "Dark Shield", "Insane Shield", "Dragon Shield", "Iron Bracelet", "Silver Bracelet", "White Bracelet", "Crystal Bracelet", "Jewel Bracelet", "Star Bracelet", "Stone Bracelet", "Iron Armlet", "Steel Armlet", "Silver Armlet", "Crystal Armlet", "Rainbow Armlet", "Dragon Armlet", "Hell Armlet", "Fire Armlet", "Wind Armlet", "Detonator Armlet", "Spook Armlet", "", "Scarf", "Hat", "Headband", "Iron Helmet", "Steel Helmet", "Holy Helmet", "Dark Helmet", "Insane Helmet", "Dragon Helmet", "Bandanna", "Fruity Bandanna", "Spirit Bandanna", "Lucky Bandanna", "Dragon Bandanna", "Holy Bandanna", "Jade Hairpin", "Rainbow Tiara", "Ruby Tiara", "Fire Tiara", "Spook Hairpin", "Holy Hairpin", "Phantom Ribbon", "", "Wrath Ring", "Crystal Pendant", "Healing Ring", "Chiro's Tail", "Fresh Ring", "Refresher Ring", "Angel Ring", "Tri-Ring", "Ice Pendant", "Flame Ring", "Barrier Ring", "Hell Ring", "Fortune Ring", "Shiro's Tail", "Gale Ring", "Ghaleon's Tear", "Protection Ring", "Devil Pendant", "Spirit Talisman", "Dragon Wings", "Luna's Bromide 1", "Luna's Bromide 2", "Mia's Bromide 1", "Mia's Bromide 2", "Mia's Bromide 3", "Mia's Bromide 4", "Jess' Bromide 1", "Jess' Bromide 2", "Jess' Bromide 3", "Jess' Bromide 4", "Xenobia Bromide", "Herb", "Healing Nut", "Star Light", "Silver Light", "Angel's Tear", "Cleaning Water", "Antidote", "Holy Water", "Dragonfly Wing", "Phacia's Bromide", "Soap", "Royce's Bromide", "Alex's Ocarina", "Dragon Ring", "Dragon Diamond", "Sea Chart", "Application", "Althena's Mirror", "Old Notebook", "Thieves' Guide", "Thieves' Crest", "Balloon Blueprint", "Fluffy Bug", "Dragon Necklace", "Balloon Engine", "Rememberizer"];
const ARMOR: usize = 0x2C;
const SHIELDS: usize = 0x4A;
const HELMETS: usize = 0x66;
const ACCESSORIES: usize = 0x7D;
const OTHER: usize = 0x9C;

fn sum(d: &[u8]) -> u32 {
    d[..SUM].chunks_exact(4).fold(0, |a: u32, w| a.wrapping_add(u32::from_le_bytes(w.try_into().unwrap())))
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1) && d[0x200..].starts_with(b"LUNAR_v010") && d[SUM..] == sum(d).to_le_bytes()
}

/// The named items in `ids`, and an empty place.
fn choices(ids: std::ops::Range<usize>) -> Choices {
    Choices::new(&std::iter::once(0).chain(ids).filter(|i| !ITEM_NAMES[*i].is_empty()).map(|i| (ITEM_NAMES[i].to_string(), i as u64)).collect::<Vec<_>>())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Lunar: Silver Star Story Complete save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Silver"], SILVER, Kind::U32, 0, SILVER_MAX);
    let worn = [
        ("Weapon", choices(1..ARMOR)),
        ("Armor", choices(ARMOR..SHIELDS)),
        ("Shield", choices(SHIELDS..HELMETS)),
        ("Helmet", choices(HELMETS..ACCESSORIES)),
        ("Accessory 1", choices(ACCESSORIES..OTHER)),
        ("Accessory 2", choices(ACCESSORIES..OTHER)),
    ];
    let all = choices(1..ITEM_NAMES.len());
    for (i, who) in NAMES.iter().enumerate() {
        let at = CHARACTERS + i * STRIDE;
        b.ranged(&["Characters", who, "Level"], at + LEVEL, Kind::U8, 1, 99);
        b.ranged(&["Characters", who, "Experience"], at + 0x38, Kind::U32, 0, 9_999_999);
        b.ranged(&["Characters", who, "Experience to next level"], at + 0x3C, Kind::U32, 0, 9_999_999);
        for (k, name) in ["HP", "Max HP", "MP", "Max MP"].iter().enumerate() {
            b.ranged(&["Characters", who, name], at + k * 2, Kind::U16, 0, 999);
        }
        // The game adds the equipment to these whenever it changes; `fix` keeps the totals in step.
        for (k, name) in ["Attack", "Defense", "Agility", "Wisdom", "Magic endurance"].iter().enumerate() {
            b.ranged(&["Stats", who, name], at + BASE + k, Kind::U8, 0, 255);
        }
        b.ranged(&["Stats", who, "Luck"], at + LUCK, Kind::U8, 0, 255);
        for (k, (part, options)) in worn.iter().enumerate() {
            b.pick_from(&["Equipment", who, part], at + 0x1E + k, Kind::U8, options);
        }
        for k in 0..6 {
            b.pick_from(&["Carried items", who, &format!("Item {}", k + 1)], at + 0x24 + k, Kind::U8, &all);
        }
    }
    for i in 0..BAG_SLOTS {
        b.pick_from(&["Bag", &format!("Item slot {}", i + 1), "Item"], BAG + i, Kind::U8, &all);
    }
    Ok(b.finish(KIND, Checksum::Against(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// Moves each total by as much as its bare value moved from `before`, then writes the sum.
fn fix(d: &mut Vec<u8>, before: &[u8]) {
    for i in 0..NAMES.len() {
        let at = CHARACTERS + i * STRIDE;
        for k in 0..5 {
            let (base, total) = (at + BASE + k, at + TOTAL + k * 2);
            if d[base] != before[base] {
                let bonus = i32::from(u16::from_le_bytes([before[total], before[total + 1]])) - i32::from(before[base]);
                let v = (i32::from(d[base]) + bonus).clamp(0, 0xFFFF) as u16;
                d[total..total + 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        if d[at + LUCK] != before[at + LUCK] {
            let bonus = i32::from(before[at + LUCK_TOTAL]) - i32::from(before[at + LUCK]);
            d[at + LUCK_TOTAL] = (i32::from(d[at + LUCK]) + bonus).clamp(0, 0xFF) as u8;
        }
    }
    let v = sum(d);
    d[SUM..].copy_from_slice(&v.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_sum() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        d[0x200..0x20A].copy_from_slice(b"LUNAR_v010");
        for i in 0..NAMES.len() {
            d[CHARACTERS + i * STRIDE + LEVEL] = 5;
        }
        d[BAG] = 0x9C;
        // Mia wears something that adds 55 to attack and 10 to luck.
        let mia = CHARACTERS + 3 * STRIDE;
        d[mia + BASE] = 30;
        d[mia + TOTAL] = 85;
        d[mia + LUCK] = 14;
        d[mia + LUCK_TOTAL] = 24;
        let v = sum(&d);
        d[SUM..].copy_from_slice(&v.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Bag/Item slot 1/Item").unwrap(), "Herb");
        doc.set("/General/Silver", 5000.into()).unwrap();
        doc.set("/Characters/Nash/Level", 99.into()).unwrap();
        doc.set("/Equipment/Nash/Shield", "Dragon Armlet".into()).unwrap();
        doc.set("/Equipment/Nash/Shield", "Dagger".into()).unwrap_err();
        doc.set("/Bag/Item slot 2/Item", "Star Light".into()).unwrap();
        doc.set("/Stats/Mia/Attack", 250.into()).unwrap();
        doc.set("/Stats/Mia/Luck", 50.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!((&out[mia + TOTAL..mia + TOTAL + 2], out[mia + LUCK_TOTAL]), (&[0x31, 0x01][..], 60));
        assert_eq!((out[SILVER], out[0x3B4], out[0x3B8], out[BAG + 1]), (0x88, 99, 0x5F, 0x9E));
        d[SUM] ^= 1;
        assert!(!looks_like(&d));
    }
}
