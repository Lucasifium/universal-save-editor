//! Final Fantasy V for the PlayStation (Final Fantasy Anthology), one 8 KiB block per save. The four
//! party members have records of 0x50 bytes from 0x300, laid out as in the Super Nintendo game. The
//! bag's item numbers start at 0x440, their counts at 0x540, and the gil is at 0x747. The last byte is
//! the exclusive or of all the others.
//!
//! A level up writes Max HP and Max MP anew from a table by level, the base Vitality or Magic power and
//! the HP and MP abilities set, so an edited maximum lasts until then.
//!
//! The job and item numbers come from the lists at almarsguides.com.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Final Fantasy V (PlayStation) save";

const PARTY: usize = 0x300;
const STRIDE: usize = 0x50;
const ITEMS: usize = 0x440;
const COUNTS: usize = 0x540;
const GIL: usize = 0x747;
/// What the load screen shows of the gil, and the sum of the bytes of what it shows.
const SHOWN_GIL: usize = 0x2BC;
/// The load screen's block for each of the four: the same first byte as the record, then job and
/// level, and HP and MP from 8 on.
const SHOWN_PARTY: usize = 0x21E;
const SHOWN_STRIDE: usize = 0x2E;
const SHOWN: std::ops::Range<usize> = 0x200..0x2C4;
const LAST: usize = 0x1FFF;
pub(super) const NAMES: [&str; 5] = ["Bartz", "Reina", "Galuf", "Faris", "Krile"];
const JOBS: [&str; 22] = [
    "Knight", "Monk", "Thief", "Lancer", "Ninja", "Samurai", "Berserker", "Hunter", "Sorcerer", "White Mage", "Black Mage", "Time Mage", "Summoner", "Blue Mage", "Red Mage", "Trainer", "Chemist", "Geomancer",
    "Bard", "Dancer", "Mime", "Bare",
];
/// Worn on the head, body and as a relic when there is nothing.
const BARE: u64 = 0x80;
const WEAPONS: std::ops::Range<usize> = 2..0x6F;
/// Shields that stand apart from the row at 0x81.
const SHIELDS: [usize; 4] = [0xC4, 0xC6, 0xCD, 0xCE];
const HELMETS: [usize; 4] = [0xC3, 0xC7, 0xCB, 0xCC];
const ARMOR: [usize; 5] = [0xB9, 0xBB, 0xBF, 0xC8, 0xCF];
const RELICS: [usize; 21] = [0xAF, 0xB0, 0xB1, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xBA, 0xBC, 0xBD, 0xBE, 0xC0, 0xC1, 0xC2, 0xC5, 0xC9, 0xCA, 0xD0];
/// By number; the empty ones are not used.
#[rustfmt::skip]
pub(super) const ITEM_NAMES: [&str; 255] = [
    "", "", "Knife", "Dirk", "Mythril Knife", "Ninja Knife", "Mage Slasher", "Hunting Knife", "Cluster", "Halcyon Blade",
    "Air Lancet", "Assassin", "Sasuke", "Broadsword", "Long Sword", "Mythril Sword", "Coral Sword", "Ancient Sword", "Regal Cutlass", "Half Moon",
    "Defender", "Excalibur", "Ragnarok", "Javelin", "Spear", "Mythril Pike", "Trident", "Wind Lance", "Partisan", "Short Spear",
    "Double Lance", "Holy Lance", "Dragon Lance", "Battle Ax", "Mythril Hammer", "Cleaver", "War Hammer", "Poison Ax", "Earth Hammer", "Rune Ax",
    "Thor's Hammer", "Katana", "Wind Sword", "Kotetsu", "Bizen's Pride", "Ichimonji", "Monster Killer", "Masamune", "Strato", "Wooden Rod",
    "Fire Rod", "Ice Rod", "Lightning Rod", "Poison Rod", "Power Rod", "Magus Rod", "Staff", "Mythril Staff", "Power Staff", "Healing Staff",
    "Lumino Staff", "Sage Staff", "Judge Staff", "Fire Bow", "Ice Bow", "Lightning Bow", "Dark Bow", "Cross Bow", "Elfin Bow", "Yoichi's Bow",
    "Artemis", "Silver Harp", "Dream Harp", "Lamia's Harp", "Apollo Harp", "Whip", "Chain Whip", "Shock Whip", "Fire Bute", "Dragon Beard",
    "Monster Bell", "Earth Bell", "Rune Chime", "Tinkerbell", "Saber", "Blood Sword", "Rune Edge", "Flame Saber", "Blizzard", "Moon Ring",
    "Shuriken", "Magi Shuriken", "Excalipur", "Beast Killer", "Flail", "Mace", "Wonder Wand", "Brave Blade", "Ash", "Chicken Knife",
    "Razor Ring", "Silver Bow", "Gale Bow", "Magic Bow", "Ab Splitter", "Death Sickle", "Double Axe", "Man Eater", "Thief Knife", "Dancing Dirk",
    "Enhancer", "", "", "", "", "", "", "", "", "",
    "", "", "", "", "", "", "", "", "", "Leather Shield",
    "Bronze Shield", "Iron Shield", "Mythril Shield", "Gold Shield", "Aegis Shield", "Diamond Shield", "Crystal Shield", "Leather Cap", "Bronze Helmet", "Iron Helmet",
    "Mythril Helmet", "Gold Helmet", "Diamond Helmet", "Crystal Helmet", "Plumed Hat", "Wizard Hat", "Poet Cap", "Circlet", "Hair Ornament", "Ribbon",
    "Rope Headband", "Green Beret", "Black Hood", "Lamia's Tiara", "Leather Armor", "Bronze Armor", "Iron Armor", "Mythril Armor", "Gold Armor", "Diamond Armor",
    "Crystalmail", "Bronze Plate", "Kung Fu Suit", "Silver Plate", "Ninja Suit", "Diamond Plate", "Black Costume", "Cotton Robe", "Silk Robe", "Earth Robe",
    "Poet Robe", "Luminous Robe", "Black Robe", "White Robe", "Mirage Vest", "Protect Ring", "Thief's Glove", "Giant's Glove", "Elf Cloak", "Hex Ring",
    "Silver Glasses", "Winged Shoes", "Mythril Glove", "Silver Arm Band", "Diamond Arm Band", "Power Tasuki", "Power Wrist", "Angel Robe", "Angel Ring", "Fire Ring",
    "Coral Ring", "Bonemail", "Leather Shoes", "Kaiser Knuckles", "Gauntlet", "Tiger Mask", "Flame Shield", "Kornago Gourd", "Genji Shield", "Genji Helmet",
    "Genji Armor", "Genji Glove", "Wall Ring", "Coronet", "Thornlet", "Ice Shield", "Blood Shield", "Prism Dress", "Red Shoes", "",
    "", "", "", "", "", "", "", "", "", "",
    "", "", "", "", "Potion", "Tonic", "Ether", "Elixir", "Phoenix Down", "Maiden's Kiss",
    "Holy Water", "Turtle Shell", "Antidote", "Eye Drop", "Dragon Fang", "Dark Matter", "Soft", "Cornucopia", "", "Magic Lamp",
    "Tent", "Cottage", "Giant Drink", "Power Drink", "Speed Drink", "Hard Body", "Hero Drink", "Dragon Seal", "Omega Badge", "Ramuh",
    "Shoat", "Golem", "Fire Skill", "Water Skill", "Lightning Skill",
];

fn check(d: &[u8]) -> u8 {
    d[..LAST].iter().fold(0, |a, b| a ^ b)
}

fn fix(d: &mut Vec<u8>) {
    let sum = d[SHOWN].iter().fold(0u16, |a, &b| a.wrapping_add(u16::from(b)));
    d[SHOWN.end..SHOWN.end + 2].copy_from_slice(&sum.to_le_bytes());
    d[LAST] = check(d);
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).starts_with("FF5 FILE") && d[LAST] == check(d)
}

/// The items in `ids` with a name, and an empty place, which has the number `none`.
pub(super) fn choices(none: u64, ids: impl Iterator<Item = usize>) -> Choices {
    let mut v = vec![("(empty)".to_string(), none)];
    v.extend(ids.filter(|i| !ITEM_NAMES[*i].is_empty()).map(|i| (ITEM_NAMES[i].to_string(), i as u64)));
    Choices::new(&v)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Final Fantasy V (PlayStation) save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.bits(&["General", "Gil"], GIL, Kind::U32, 0, 24, 0, 0, 9_999_999);
    b.mirror(&["General", "Gil"], SHOWN_GIL);
    let jobs = Choices::new(&JOBS.iter().enumerate().map(|(i, n)| ((*n).to_string(), i as u64)).collect::<Vec<_>>());
    let weapons = choices(0, WEAPONS);
    let shields = choices(0, (0x81..0x89).chain(SHIELDS));
    let helmets = choices(BARE, (0x89..0x9A).chain(HELMETS));
    let armor = choices(BARE, (0x9A..0xAF).chain(ARMOR));
    let relics = choices(BARE, RELICS.into_iter());
    for i in 0..4 {
        let at = PARTY + i * STRIDE;
        let who = usize::from(d[at] & 7);
        let name = NAMES.get(who).map_or(format!("Character {}", i + 1), |n| (*n).to_string());
        let name = if (0..i).any(|k| usize::from(d[PARTY + k * STRIDE] & 7) == who) { format!("{name} #{}", i + 1) } else { name };
        b.pick_from(&["Party", &name, "Job"], at + 1, Kind::U8, &jobs);
        b.ranged(&["Party", &name, "Level"], at + 2, Kind::U8, 1, 99);
        b.bits(&["Party", &name, "Experience"], at + 3, Kind::U32, 0, 24, 0, 0, 9_999_999);
        for (k, col) in ["HP", "Max HP", "MP", "Max MP"].iter().enumerate() {
            b.ranged(&["Party", &name, col], at + 6 + k * 2, Kind::U16, 0, if k < 2 { 9999 } else { 999 });
        }
        let shown = SHOWN_PARTY + i * SHOWN_STRIDE;
        if d[shown] == d[at] {
            for (col, copy) in [("Job", 1), ("Level", 2), ("HP", 8), ("Max HP", 10), ("MP", 12), ("Max MP", 14)] {
                b.mirror(&["Party", &name, col], shown + copy);
            }
        }
        for (k, col) in ["Strength", "Agility", "Vitality", "Magic power"].iter().enumerate() {
            b.ranged(&["Party", &name, col], at + 0x24 + k, Kind::U8, 1, 99);
            // The same four again with what the equipment adds, kept that much higher.
            b.mirror_less(&["Party", &name, col], at + 0x28 + k, i64::from(d[at + 0x24 + k]) - i64::from(d[at + 0x28 + k]));
        }
        for (part, off, names) in
            [("Right hand", 0x13, &weapons), ("Left hand", 0x14, &weapons), ("Right shield", 0x11, &shields), ("Left shield", 0x12, &shields), ("Head", 0x0E, &helmets), ("Body", 0x0F, &armor), ("Relic", 0x10, &relics)]
        {
            b.pick_from(&["Equipment", &name, part], at + off, Kind::U8, names);
        }
    }
    let items = choices(0, 0..ITEM_NAMES.len());
    for i in 0..256 {
        let key = format!("{:03}", i + 1);
        b.pick_from(&["Inventory", &key, "Item"], ITEMS + i, Kind::U8, &items);
        b.ranged(&["Inventory", &key, "Quantity"], COUNTS + i, Kind::U8, 0, 99);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("The game works Max HP and Max MP out again at each level up, from the level, Vitality, Magic power and the HP and MP abilities set. Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_check_byte() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        for (i, w) in [0x8265u16, 0x8265, 0x8254, 0x8140, 0x8265, 0x8268, 0x826B, 0x8264].iter().enumerate() {
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        let krile = PARTY + STRIDE;
        d[krile..krile + 3].copy_from_slice(&[0x8C, 0x14, 43]);
        d[krile + 0x13] = 0x15;
        (d[krile + 0x24], d[krile + 0x28]) = (20, 25);
        d[SHOWN_PARTY + SHOWN_STRIDE] = d[krile];
        d[ITEMS + 2] = 0xE0;
        d[COUNTS + 2] = 5;
        d[LAST] = check(&d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Party/Krile/Job").unwrap(), "Mime");
        assert_eq!(doc.view.pointer("/Equipment/Krile/Right hand").unwrap(), "Excalibur");
        doc.set("/General/Gil", 70_000.into()).unwrap();
        doc.set("/Party/Krile/Job", "Knight".into()).unwrap();
        doc.set("/Party/Krile/Level", 50.into()).unwrap();
        doc.set("/Party/Krile/Strength", 30.into()).unwrap();
        doc.set("/Inventory/003/Quantity", 99.into()).unwrap();
        doc.set("/Inventory/004/Item", "Ether".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        assert_eq!((out[krile + 1], out[COUNTS + 2], &out[GIL..GIL + 3]), (0, 99, &[0x70, 0x11, 0x01][..]));
        // Strength with equipment stays five above the base.
        assert_eq!((out[krile + 0x24], out[krile + 0x28]), (30, 35));
        // Krile's level is written to the load screen too, and its bytes are summed.
        assert_eq!(out[SHOWN_PARTY + SHOWN_STRIDE + 2], 50);
        let sum = out[SHOWN].iter().fold(0u16, |a, &b| a.wrapping_add(u16::from(b)));
        assert_eq!((&out[SHOWN_GIL..SHOWN_GIL + 3], &out[SHOWN.end..SHOWN.end + 2]), (&[0x70, 0x11, 0x01][..], &sum.to_le_bytes()[..]));
        d[LAST] ^= 1;
        assert!(!looks_like(&d));
    }
}
