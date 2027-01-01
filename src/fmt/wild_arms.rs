//! Wild Arms and Wild Arms 2 for the PlayStation: one 8 KiB block per save, a straight copy of
//! the game's memory without a check value.
//!
//! In the first game three records of 0x34 bytes start at 0x16C2 and the gella is at 0x1AB0; a
//! level is kept one lower than shown, as the level in the save's title tells. In the
//! second eight records of 0x7C bytes start at 0x774, 384 bag places of 16 bits (nine for the item,
//! seven for how many) are at 0xC30, and the gella is at 0xF34.
//!
//! The places and item numbers follow from the memory addresses in the cheat lists on
//! almarsguides.com, checked against public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Wild Arms save";
pub const KIND_2: &str = "Wild Arms 2 save";

const GELLA_MAX: i64 = 9_999_999;
const EXP_MAX: i64 = 9_999_999;

const NAMES: [&str; 3] = ["Rudy", "Jack", "Cecilia"];
/// The level; the points start two bytes on.
const CHARACTERS: usize = 0x16C2;
const STRIDE: usize = 0x34;
const GELLA: usize = 0x1AB0;

const NAMES_2: [&str; 8] = ["Ashley", "Brad", "Lilka", "Tim", "Kanon", "Marivel", "Anastasia", "Lucied"];
const CHARACTERS_2: usize = 0x774;
const STRIDE_2: usize = 0x7C;
/// Kept one lower than shown, with the character's own number after it.
const LEVEL_2: usize = 0xC;
const GELLA_2: usize = 0xF34;
const BAG: usize = 0xC30;
const BAG_SLOTS: usize = 384;
const STACK: i64 = 99;

/// Items and equipment of the second game by number, up to where the numbers are certain.
const ITEM_NAMES: [&str; 256] = ["Heal Berry", "Big Berry", "Mega Berry", "", "Revive Fruit", "Full Revive", "", "Antidote", "Medicine", "Violet Rose", "Pixie Dust", "Pinwheel", "Toy Hammer", "", "Softener", "Peppy Acorn", "War Respite", "", "Ambrosia", "Lucky Card", "Crest", "Crest E", "Crest S", "", "Crest Cap", "Dual Cast", "Cover", "Break", "Full Carrot", "Mini Carrot", "Bullet Load", "", "", "", "STR Apple", "VIT Apple", "SOR Apple", "RES Apple", "Mecha Boost", "Tiny Flower", "", "Album Coupon", "Teleport Gem", "Teleport Orb", "", "Map Scope", "Duplicator", "Gimel Coin", "Stone", "Boomerang", "Chakram", "Bust", "Spoon", "Grenade", "Shuriken", "Viper Fang", "Earth Groan", "Water Drip", "Fire Rage", "Zephyr Claw", "Snowflake", "Thunderclap", "Light Flash", "Pitch Dark", "Moonstone", "Hazel Sprig", "Silver Harp", "Blue Anklet", "Clear Chime", "Memo Pen", "", "Gaze Mirror", "Heart Leaf", "", "Full Libra", "Earth Ring", "Water Ring", "Fire Ring", "Wind Ring", "Thor Ring", "Light Ring", "Dark Ring", "Ice Ring", "Talisman", "Life Orb", "Force Unit", "", "Power Boost", "Mystic Word", "Secret Sign", "Holy Tablet", "Necromicon", "Mittens", "Kid Gloves", "Gauntlets", "Reflex", "Missanga", "Amulet", "Teddy Bear", "Coin Purse", "Scapegoat", "", "Holy Grail", "Weathervane", "Elven Boots", "Odd Sandals", "Elven Cloak", "", "", "", "", "Sheriff Star", "Longhorn", "Rhino Shot", "Riot Ram", "Greyhound", "Raid Blast", "Dual Shot", "Sniper Shark", "D Bison", "Sonic Burst", "", "Obelisk Gun", "", "", "", "Shootin' Star", "", "Jean Jacket", "Hard Jumper", "Flak Jacket", "Ti Jacket", "Chain Mail", "Full Metal", "Bounty Guard", "Trench Coat", "Cloth Coat", "", "Red Jacket", "", "", "", "Nine Lives", "", "Cowboy Hat", "10-Gal Hat", "Red Cap", "Migrant Hat", "Lone Wolf", "Sunbird Hat", "", "Texas No.", "Mumbrella", "Flumrella", "Pixy Parasol", "Sunshade", "Gay Parasol", "Elf Parasol", "Geranium", "Dumbrella", "Bow Parasol", "", "Pulbo Calbo", "", "", "", "Black Queen", "", "Breeze Cape", "Mage Robe", "Mist Blazer", "Purple Vest", "Silky Robe", "Shield Cape", "Maygas Robe", "Azure Vest", "Shiny Cape", "", "Blue Blazer", "", "", "", "Bridal Gown", "", "Hairband", "Cute Ribbon", "Barrette", "Serenade", "Blue Ribbon", "Moon Pin", "", "Tiara", "Iron Fist", "Hammer Fist", "Punch Drunk", "Knuckle Arm", "Crisis Arm", "Mirage Hand", "Uppercut", "100 Knuckle", "Giant Fist", "", "", "", "", "Omega Crush", "", "", "Army Vest", "Ti Plate", "Travel Vest", "Camo Vest", "Metal Plate", "Ferdinand", "Best Vest", "Breastplate", "Cromwell", "", "", "", "", "Braver Vest", "", "", "Bandanna", "Head Gear", "Hard Gear", "Plus Band", "Hyper Gear", "", "Dead Heat", "", "Magic Staff", "Dream Wand", "Rune Staff", "Magic Wand", "Crest Wand", "Holy Staff", "", "Fate Staff", "", "", "", "Dist Dims", "Chic Poncho", "Sand Poncho", "Cute Bolero", "Sun Poncho", "Blue Wind", "Safe Bolero", "", "Shellwind", "", "", "", ""];

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn is_first(d: &[u8]) -> bool {
    is_save(d, 1)
        && title(d).starts_with("Wild Arms ")
        && (0..NAMES.len()).all(|i| {
            let at = CHARACTERS + i * STRIDE;
            u16_at(d, at) <= 99 && u16_at(d, at + 2) <= 9999 && u16_at(d, at + 4) <= 9999
        })
}

fn is_second(d: &[u8]) -> bool {
    is_save(d, 1)
        && title(d).starts_with("WildArms2 ")
        && (0..NAMES_2.len()).all(|i| {
            let at = CHARACTERS_2 + i * STRIDE_2;
            d[at + LEVEL_2] < 99 && d[at + LEVEL_2 + 1] as usize == i
        })
}

pub fn looks_like(d: &[u8]) -> bool {
    is_first(d) || is_second(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Wild Arms save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    let (kind, sum) = if is_first(d) {
        first(&mut b);
        (KIND, Checksum::Against(follow_stats))
    } else {
        second(&mut b);
        (KIND_2, Checksum::None)
    };
    Ok(b.finish(kind, sum).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn first(b: &mut Builder) {
    b.ranged(&["General", "Gella"], GELLA, Kind::U32, 0, GELLA_MAX);
    for (i, who) in NAMES.iter().enumerate() {
        let at = CHARACTERS + i * STRIDE;
        // Empty until the character joins.
        if u16_at(b.d, at + 4) == 0 {
            continue;
        }
        b.bits(&["Characters", who, "Level"], at, Kind::U16, 0, 16, 1, 1, 99);
        b.ranged(&["Characters", who, "Experience"], at + 0x1E, Kind::U32, 0, EXP_MAX);
        for (k, (name, hi)) in [("HP", 9999), ("Max HP", 9999), ("MP", 999), ("Max MP", 999), ("Strength", 999), ("Vitality", 999), ("Sorcery", 999), ("Response", 999)].iter().enumerate() {
            // Saves hold statistics above 999; such a number can be put back.
            let at = at + 2 + k * 2;
            let hi = if k < 4 { *hi } else { (*hi).max(u16_at(b.d, at).into()) };
            b.ranged(&["Characters", who, name], at, Kind::U16, i64::from(k == 1), hi);
        }
    }
}

/// After the four statistics the first game keeps three figures made from them: Strength, half of
/// Vitality and half of Sorcery. One that matched its statistic is written again with it.
fn follow_stats(d: &mut Vec<u8>, was: &[u8]) {
    for at in (0..NAMES.len()).map(|i| CHARACTERS + i * STRIDE) {
        for (from, to, part) in [(0xA, 0x12, 1), (0xC, 0x14, 2), (0xE, 0x16, 2)] {
            if u16_at(was, at + to) == u16_at(was, at + from) / part {
                let now = u16_at(d, at + from) / part;
                d[at + to..at + to + 2].copy_from_slice(&now.to_le_bytes());
            }
        }
    }
}

/// The named items in `ids`; "(none)" for an empty place when `none` is set.
fn choices(ids: std::ops::Range<usize>, none: bool) -> Choices {
    let named = ids.filter(|i| !ITEM_NAMES[*i].is_empty()).map(|i| (ITEM_NAMES[i].to_string(), i as u64));
    Choices::new(&none.then(|| ("(none)".to_string(), 0xFFFF)).into_iter().chain(named).collect::<Vec<_>>())
}

fn second(b: &mut Builder) {
    let d = b.d;
    b.ranged(&["General", "Gella"], GELLA_2, Kind::U32, 0, GELLA_MAX);
    // What Ashley, Brad, Lilka and Tim can hold, wear and put on their heads.
    let own = [[0x70..0x7F, 0x80..0x8F, 0x90..0x98], [0xC0..0xCE, 0xD0..0xDE, 0xE0..0xE7], [0x98..0xA7, 0xA8..0xB7, 0xB8..0xC0], [0xE8..0xF0, 0xF3..0xFC, 0..0]];
    let gear = choices(0x4B..0x6B, true);
    for (i, who) in NAMES_2.iter().enumerate() {
        let at = CHARACTERS_2 + i * STRIDE_2;
        b.bits(&["Characters", who, "Level"], at + LEVEL_2, Kind::U8, 0, 8, 1, 1, 99);
        b.ranged(&["Characters", who, "Experience"], at + 0x74, Kind::U32, 0, EXP_MAX);
        b.ranged(&["Characters", who, "HP"], at, Kind::U16, 0, 9999);
        b.ranged(&["Characters", who, "Max HP"], at + 4, Kind::U16, 1, 9999);
        b.mirror(&["Characters", who, "Max HP"], at + 8);
        // Each is followed by its value with equipment, which the game works out itself.
        for (k, name) in ["Strength", "Vitality", "Sorcery", "Response"].iter().enumerate() {
            let at = at + 0x12 + k * 8;
            b.ranged(&["Characters", who, name], at, Kind::U16, 0, i64::from(u16_at(d, at)).max(999));
        }
        b.ranged(&["Characters", who, "Personal skill points"], at + 0x69, Kind::U8, 0, 255);
        if let Some(own) = own.get(i) {
            for (name, off, ids) in [("Weapon", 0x5A, &own[0]), ("Armor", 0x5E, &own[1]), ("Headgear", 0x60, &own[2])] {
                b.pick_from(&["Equipment", who, name], at + off, Kind::U16, &choices(ids.clone(), false));
            }
        }
        b.pick_from(&["Equipment", who, "Gear"], at + 0x5C, Kind::U16, &gear);
    }
    let named: Vec<(String, u64)> = (0..ITEM_NAMES.len()).filter(|i| !ITEM_NAMES[*i].is_empty()).map(|i| (ITEM_NAMES[i].to_string(), i as u64)).collect();
    for i in 0..BAG_SLOTS {
        let at = BAG + i * 2;
        let (id, count) = (u16_at(d, at) & 0x1FF, u16_at(d, at) >> 9);
        // Story items and the ones without a sure name stay as they are.
        if count > 0 && ITEM_NAMES.get(id as usize).is_some_and(|n| !n.is_empty()) {
            let slot = format!("Item slot {}", i + 1);
            b.pick_bits(&["Items", &slot, "Item"], at, Kind::U16, 0, 9, &named);
            b.bits(&["Items", &slot, "Count"], at, Kind::U16, 9, 7, 0, 1, STACK);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block with `name` as its title in wide letters.
    fn block(name: &str) -> Vec<u8> {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x13\x01");
        for (i, c) in name.bytes().enumerate() {
            let w: u16 = match c {
                b' ' => 0x8140,
                b'0'..=b'9' => 0x824F + u16::from(c - b'0'),
                b'A'..=b'Z' => 0x8260 + u16::from(c - b'A'),
                _ => 0x8281 + u16::from(c - b'a'),
            };
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        d
    }

    #[test]
    fn first_game() {
        let mut d = block("Wild Arms FILE01");
        d[CHARACTERS + 2] = 50;
        d[CHARACTERS + 4] = 75;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Characters/Jack").is_none());
        // Kept one lower than shown.
        assert_eq!(doc.view.pointer("/Characters/Rudy/Level"), Some(&1.into()));
        doc.set("/Characters/Rudy/Level", 12.into()).unwrap();
        assert_eq!(u16_at(&doc.to_bytes().unwrap(), CHARACTERS), 11);
        doc.set("/Characters/Rudy/Experience", 70000.into()).unwrap();
        doc.set("/General/Gella", 5000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((u16_at(&out, CHARACTERS + 0x1E), u16_at(&out, GELLA)), (4464, 5000));
        doc.set("/Characters/Rudy/Sorcery", 75.into()).unwrap();
        assert_eq!(u16_at(&doc.to_bytes().unwrap(), CHARACTERS + 0x16), 37);
    }

    #[test]
    fn a_statistic_above_999_can_be_put_back() {
        let mut d = block("Wild Arms FILE01");
        d[CHARACTERS + 4] = 75;
        d[CHARACTERS + 0x10..CHARACTERS + 0x12].copy_from_slice(&1005u16.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        doc.set("/Characters/Rudy/Response", 500.into()).unwrap();
        doc.set("/Characters/Rudy/Response", 1005.into()).unwrap();
        doc.set("/Characters/Rudy/Response", 1006.into()).unwrap_err();
    }

    #[test]
    fn second_game() {
        let mut d = block("WildArms2 No01");
        for i in 0..NAMES_2.len() {
            d[CHARACTERS_2 + i * STRIDE_2 + LEVEL_2 + 1] = i as u8;
        }
        d[CHARACTERS_2 + 0x5A] = 0x70;
        d[BAG..BAG + 4].copy_from_slice(&[4, 3 << 1, 0x40, 3]);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_2);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Items/Item slot 2").is_none());
        doc.set("/Characters/Tim/Level", 99.into()).unwrap();
        doc.set("/Equipment/Ashley/Weapon", "Riot Ram".into()).unwrap();
        doc.set("/Items/Item slot 1/Item", "Heal Berry".into()).unwrap();
        doc.set("/Items/Item slot 1/Count", 99.into()).unwrap();
        doc.set("/Items/Item slot 1/Count", 100.into()).unwrap_err();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[CHARACTERS_2 + 3 * STRIDE_2 + LEVEL_2], 98);
        assert_eq!((u16_at(&out, BAG), out[CHARACTERS_2 + 0x5A]), (99 << 9, 0x72));
    }
}
