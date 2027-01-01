//! The Legend of Dragoon for the PlayStation: one 8 KiB block per save. The game's own data starts
//! at 0x200 and the menu's summary at 0x180. Nine characters have 0x2C bytes each from 0x52C on.
//! Equipment bought and not worn is one byte per piece from 0x3E8 on, items one byte each from
//! 0x4E9 on, both ended by 0xFF.
//!
//! The places follow from the memory addresses in the cheat lists on almarsguides.com, checked
//! against public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::{Rules, TreeDoc};
use serde_json::Value;
use std::sync::Arc;

pub const KIND: &str = "The Legend of Dragoon save";

const NAMES: [&str; 9] = ["Dart", "Lavitz", "Shana", "Rose", "Haschel", "Albert", "Meru", "Kongol", "Miranda"];
const CHARACTERS: usize = 0x52C;
const STRIDE: usize = 0x2C;
const LEVEL: usize = 0x12;
const GOLD: usize = 0x294;
const GOLD_MAX: i64 = 99_999_999;
/// The summary's copies of the gold and of Dart's level, Dragoon level and HP.
const SUMMARY: usize = 0x180;
const MARK: u32 = 0x5A02_0006;
/// How many pieces of equipment and how many items are held.
const COUNTS: [usize; 2] = [0x3E4, 0x3E6];
const GEAR: usize = 0x3E8;
const ITEMS: usize = 0x4E9;
const ITEM_SLOTS: usize = 32;
/// The first item's number. Lower ones are equipment.
const FIRST_ITEM: usize = 0xC1;

const GEAR_NAMES: [&str; 0x9E] = ["Broad Sword", "Bastard Sword", "Heat Blade", "Falchion", "Mind Crush", "Fairy Sword", "Claymore", "Soul Eater", "Axe", "Tomahawk", "Battle Axe", "Great Axe", "Indora's Axe", "Rapier", "Shadow Cutter", "Dancing Dagger", "Flamberge", "Gladius", "Dragon Buster", "Demon Stiletto", "Spear", "Lance", "Glaive", "Spear of Terror", "Partisan", "Halberd", "Twister Glaive", "Short Bow", "Sparkle Arrow", "Long Bow", "Bemusing Arrow", "Virulent Arrow", "Detonate Arrow", "Arrow of Force", "Mace", "Morning Star", "War Hammer", "Heavy Mace", "Basher", "Pretty Hammer", "Iron Knuckle", "Beast Fang", "Diamond Claw", "Thunder Fist", "Destroyer Mace", "Brass Knuckle", "Leather Armor", "Scale Armor", "Chain Mail", "Plate Mail", "Saint Armor", "Red DG Armor", "Jade DG Armor", "Lion Fur", "Breast Plate", "Giganto Armor", "Gold DG Armor", "Disciple Vest", "Warrior Dress", "Master's Vest", "Energy Girdle", "Violet DG Armor", "Clothes", "Leather Jacket", "Silver Vest", "Sparkle Dress", "Robe", "Silver DG Armor", "Dark DG Armor", "Blue DG Armor", "Armor of Yore", "Satori Vest", "Rainbow Dress", "Angel Robe", "Armor of Legend", "", "Bandana", "Sallet", "Armet", "Knight Helm", "Giganto Helm", "Soul Headband", "Felt Hat", "Cape", "Tiara", "Jeweled Crown", "Rose's Hair Band", "", "Phoenix Plume", "Legend Casque", "Dragon Helm", "Magical Hat", "", "Leather Boots", "Iron Kneepiece", "Combat Shoes", "Leather Shoes", "Soft Boots", "Stardust Boots", "Magical Greaves", "Dancer's Shoes", "Bandit's Shoes", "", "Poison Guard", "Active Ring", "Protector", "Panic Guard", "Stun Guard", "Bravery Amulet", "Magic Ego Bell", "Destone Amulet", "Power Wrist", "Knight Shield", "Magical Ring", "Spiritual Ring", "Attack Badge", "Guard Badge", "Giganto Ring", "Elude Cloak", "Spirit Cloak", "Sage's Cloak", "Physical Ring", "Amulet", "Wargod's Sash", "Spirit Ring", "Therapy Ring", "Mage Ring", "Wargod's Amulet", "Talisman", "", "Holy Ankh", "Dancer's Ring", "", "Bandit's Ring", "Red-Eye Stone", "Jade Stone", "Silver Stone", "Darkness Stone", "Blue Sea Stone", "Violet Stone", "Golden Stone", "", "Ruby Ring", "Sapphire Pin", "Rainbow Earring", "", "Emerald Earring", "", "Platinum Collar", "Phantom Shield", "Dragon Shield", "Angel Scarf", "Bracelet", "Fake Power Wrist", "Fake Shield", "", "Wargod Calling", "Ultimate Wargod"];
const ITEM_NAMES: [&str; 0xFB - FIRST_ITEM] = ["Detonate Rock", "Spark Net", "Burn Out", "", "Pellet", "Spear Frost", "Spinning Gale", "Attack Ball", "Trans Light", "Dark Mist", "Healing Potion", "Depetrifier", "Mind Purifier", "Body Purifier", "Thunderbolt", "Meteor Fall", "Gushing Magma", "Dancing Ray", "Spirit Potion", "Panic Bell", "", "Fatal Blizzard", "Stunning Hammer", "Black Rain", "Poison Needle", "Midnight Terror", "", "Rave Twister", "Total Vanishing", "Angel's Prayer", "Charm Potion", "Pandemonium", "Recovery Ball", "", "Magic Shield", "Material Shield", "Sun Rhapsody", "Smoke Ball", "Healing Fog", "Magic Sig Stone", "Healing Rain", "Moon Serenade", "Power Up", "Power Down", "Speed Up", "Speed Down", "", "Sachet", "Psyche Bomb", "Burning Wave", "Frozen Jet", "Down Burst", "Gravity Grabber", "Spectral Flash", "Night Raid", "Flash Hall", "Healing Breeze", "Psyche Bomb X"];
/// Each character's additions, in the order of the menu.
const ADDITIONS: [&[&str]; 9] = [
    &["Double Slash", "Volcano", "Burning Rush", "Crush Dance", "Madness Hero", "Moon Strike", "Blazing Dynamo"],
    &["Harpoon", "Spinning Cane", "Rod Typhoon", "Gust of Wind Dance", "Flower Storm"],
    &[],
    &["Whip Smack", "More & More", "Hard Blade", "Demon's Dance"],
    &["Double Punch", "Flurry of Styx", "Summon 4 Gods", "5-Ring Shattering", "Hex Hammer", "Omni-Sweep"],
    &["Harpoon", "Spinning Cane", "Rod Typhoon", "Gust of Wind Dance", "Flower Storm"],
    &["Double Smack", "Hammer Spin", "Cool Boogie", "Cat's Cradle", "Perky Step"],
    &["Pursuit", "Inferno", "Bone Crush"],
    &[],
];

/// An addition gains a level with every 20 uses, up to 5, so the two numbers move together.
/// Level 0 is an addition not learned yet.
#[derive(Debug)]
struct AdditionUses;

impl Rules for AdditionUses {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some((row, what)) = ptr.strip_prefix("/Additions/").and_then(|p| p.rsplit_once('/')) else { return vec![] };
        let at = |what: &str| format!("/Additions/{row}/{what}");
        let n = |what: &str| view.pointer(&at(what)).and_then(Value::as_u64);
        let (Some(level), Some(uses)) = (n("Level"), n("Uses")) else { return vec![] };
        let reached = (uses / 20 + 1).min(5);
        match what {
            "Level" if level == 0 => vec![(at("Uses"), 0.into())],
            "Level" if level != reached => vec![(at("Uses"), ((level - 1) * 20).into())],
            "Uses" if level != 0 && level != reached => vec![(at("Level"), reached.into())],
            _ => vec![],
        }
    }
    fn check(&self, _ptr: &str, _v: &Value, _view: &Value) -> Result<(), String> {
        Ok(())
    }
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

fn count(d: &[u8], i: usize) -> usize {
    usize::from(u16::from_le_bytes([d[COUNTS[i]], d[COUNTS[i] + 1]]))
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1)
        && u32_at(d, SUMMARY) == MARK
        && count(d, 0) <= 255
        && count(d, 1) <= ITEM_SLOTS
        && (0..NAMES.len()).all(|i| (1..=60).contains(&d[CHARACTERS + i * STRIDE + LEVEL]))
}

fn choices(names: &[&str], first: usize) -> Choices {
    Choices::new(&names.iter().enumerate().filter(|(_, n)| !n.is_empty()).map(|(i, n)| (n.to_string(), (first + i) as u64)).collect::<Vec<_>>())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a The Legend of Dragoon save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Gold"], GOLD, Kind::U32, 0, GOLD_MAX);
    b.mirror(&["General", "Gold"], SUMMARY + 0x1C);
    b.ranged(&["General", "Stardust"], 0x29C, Kind::U32, 0, 50);
    let (gear, items) = (choices(&GEAR_NAMES, 0), choices(&ITEM_NAMES, FIRST_ITEM));
    // Weapons, armor, helmets, shoes and accessories each have their own run of numbers.
    let worn: Vec<(&str, Choices)> = [("Weapon", 0..0x2E), ("Helmet", 0x4C..0x5D), ("Armor", 0x2E..0x4C), ("Shoes", 0x5D..0x67), ("Accessory", 0x67..0x9E)]
        .map(|(part, ids)| (part, choices(&GEAR_NAMES[ids.clone()], ids.start)))
        .into();
    for (i, who) in NAMES.iter().enumerate() {
        let at = CHARACTERS + i * STRIDE;
        b.ranged(&["Characters", who, "Level"], at + LEVEL, Kind::U8, 1, 60);
        b.ranged(&["Characters", who, "Experience"], at, Kind::U32, 0, 9_999_999);
        for (name, off, max) in [("HP", 8, 9999), ("MP", 10, 999), ("SP", 12, 999)] {
            b.ranged(&["Characters", who, name], at + off, Kind::U16, 0, max);
        }
        b.ranged(&["Characters", who, "Dragoon level"], at + 0x13, Kind::U8, 0, 5);
        b.ranged(&["Characters", who, "Dragoon experience"], at + 14, Kind::U16, 0, 65_535);
        for (k, (part, options)) in worn.iter().enumerate() {
            b.pick_from(&["Equipment", who, part], at + 0x14 + k, Kind::U8, options);
        }
        for (k, name) in ADDITIONS[i].iter().enumerate() {
            // Zero is an addition not learned yet.
            let row = format!("{who}: {name}");
            b.ranged(&["Additions", &row, "Level"], at + 0x1A + k, Kind::U8, 0, 5);
            b.ranged(&["Additions", &row, "Uses"], at + 0x22 + k, Kind::U8, 0, 99);
        }
    }
    b.mirror(&["Characters", "Dart", "Level"], SUMMARY + 0x14);
    b.mirror(&["Characters", "Dart", "Dragoon level"], SUMMARY + 0x15);
    b.mirror(&["Characters", "Dart", "HP"], SUMMARY + 0x16);
    for (table, options, at, n) in [("Items", &items, ITEMS, count(d, 1)), ("Spare equipment", &gear, GEAR, count(d, 0))] {
        for i in 0..n {
            b.pick_from(&[table, &format!("Item slot {}", i + 1), "Item"], at + i, Kind::U8, options);
        }
    }
    let mut doc = b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first."));
    doc.rule(Arc::new(AdditionUses));
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_copies() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        d[4] = b'T';
        d[SUMMARY..SUMMARY + 4].copy_from_slice(&MARK.to_le_bytes());
        for i in 0..NAMES.len() {
            d[CHARACTERS + i * STRIDE + LEVEL] = 5;
            // Worn: a helmet, armor, shoes and an accessory.
            d[CHARACTERS + i * STRIDE + 0x15..][..4].copy_from_slice(&[0x4C, 0x2E, 0x5D, 0x67]);
        }
        d[COUNTS[1]] = 1;
        d[ITEMS] = 0xCB;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Items/Item slot 1/Item").unwrap(), "Healing Potion");
        doc.set("/General/Gold", 5000.into()).unwrap();
        doc.set("/Characters/Dart/Level", 60.into()).unwrap();
        doc.set("/Items/Item slot 1/Item", "Healing Rain".into()).unwrap();
        doc.set("/Equipment/Rose/Shoes", "Dancer's Shoes".into()).unwrap();
        doc.set("/Additions/Kongol: Bone Crush/Level", 5.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[GOLD], out[0x19C], out[0x53E], out[0x194], out[ITEMS]), (0x88, 0x88, 60, 60, 0xE9));
        assert_eq!((out[0x5B0 + 0x17], out[0x660 + 0x1C]), (0x64, 5));
        // Kongol's third addition went to level 5, so it has the uses for it.
        assert_eq!(out[0x660 + 0x24], 80);
        doc.set("/Additions/Kongol: Bone Crush/Uses", 25.into()).unwrap();
        assert_eq!(doc.view.pointer("/Additions/Kongol: Bone Crush/Level").unwrap(), 2);
        d[CHARACTERS + LEVEL] = 61;
        assert!(!looks_like(&d));
    }
}
