//! Dark Cloud for the PlayStation 2: `darkcloud<n>` in the save folder is one save, a copy of the
//! game's memory without a checksum. The American and the European release use the same places.
//!
//! The places and the numbers of items and weapons follow Dark Cloud Enhanced by Gundorada Workshop
//! (BSD-2-Clause; see THIRD_PARTY_NOTICES.md), which knows them as addresses in memory; `BASE` is
//! the address the save starts with.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Dark Cloud (PlayStation 2) save";

const LEN: usize = 79527;
const BASE: usize = 0x1CD_4140;
const fn at(address: usize) -> usize {
    address - BASE
}

const NAMES: [&str; 6] = ["Toan", "Xiao", "Goro", "Ruby", "Ungaga", "Osmond"];
const DAY: usize = at(0x1CD_4318);
const HP_MAX: usize = at(0x1CD_9552);
const HP: usize = at(0x1CD_955E);
const GILDA: usize = at(0x1CD_D892);
const DEFENSE: usize = at(0x1CD_D894);
const BAG_SIZE: usize = at(0x1CD_D8AC);
/// How many items the bag holds, the quick slots included.
const BAG_COUNT: usize = at(0x1CD_D8AD);
const QUICK: usize = at(0x1CD_D8AE);
const QUICK_COUNT: usize = at(0x1CD_D8B4);
const BAG: usize = at(0x1CD_D8BA);
const WEAPONS: usize = at(0x1CD_DA58);
const WEAPON: usize = 0xF8;
/// A character has ten weapons, and room for one more that stays empty.
const WEAPON_SLOTS: usize = 11;
const STORAGE: usize = at(0x1CE_21E8);
const STORAGE_SLOTS: usize = 60;
const EMPTY: u16 = 0xFFFF;
/// Items from this number on belong to the story, like keys and gifts.
const STORY: u16 = 195;

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn weapon(id: u16) -> Option<&'static str> {
    WEAPON_NAMES.get(usize::from(id.checked_sub(257)?)).copied().filter(|n| !n.is_empty())
}

pub fn looks_like(d: &[u8]) -> bool {
    d.len() == LEN
        && (50..=100).contains(&d[BAG_SIZE])
        && (0..6).all(|i| (1..=255).contains(&u16_at(d, HP_MAX + 2 * i)) && u16_at(d, HP + 2 * i) <= 255)
        && (0..6 * WEAPON_SLOTS).all(|i| matches!(u16_at(d, WEAPONS + i * WEAPON), 0 | 257..=400 | EMPTY))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err("not a Dark Cloud save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["General", "Gilda"], GILDA, Kind::U16, 0, 65535);
    b.info(&["General", "Day"], u16_at(d, DAY));
    b.info(&["General", "Bag size"], d[BAG_SIZE]);
    for (i, who) in NAMES.iter().enumerate() {
        b.ranged(&["Characters", who, "HP"], HP + 2 * i, Kind::U16, 0, 255);
        b.ranged(&["Characters", who, "Max HP"], HP_MAX + 2 * i, Kind::U16, 1, 255);
        b.ranged(&["Characters", who, "Defense"], DEFENSE + 4 * i, Kind::U16, 0, 99);
    }
    let mut offered = vec![("-".to_string(), u64::from(EMPTY))];
    offered.extend(ITEMS.iter().filter(|(id, _)| *id < STORY).map(|(id, n)| (n.to_string(), u64::from(*id))));
    let item = |b: &mut Builder, path: &[&str], o: usize| match u16_at(d, o) {
        id if id == EMPTY || id < STORY && ITEMS.iter().any(|(i, _)| *i == id) => {
            b.pick(path, o, Kind::U16, &offered);
        }
        id => {
            if let Some((_, name)) = ITEMS.iter().find(|(i, _)| *i == id) {
                b.info(path, *name);
            }
        }
    };
    for i in 0..usize::from(d[BAG_SIZE]) + 2 {
        item(&mut b, &["Bag", &format!("Slot {}", i + 1), "Item"], BAG + 2 * i);
    }
    for i in 0..STORAGE_SLOTS {
        // Rooms of the storage that were never used hold 0.
        if u16_at(d, STORAGE + 2 * i) != 0 {
            item(&mut b, &["Storage", &format!("Slot {}", i + 1), "Item"], STORAGE + 2 * i);
        }
    }
    for i in 0..3 {
        if let Some((_, name)) = ITEMS.iter().find(|(id, _)| *id == u16_at(d, QUICK + 2 * i)) {
            b.info(&["Quick slots", &format!("Slot {}", i + 1), "Item"], *name);
            b.ranged(&["Quick slots", &format!("Slot {}", i + 1), "Quantity"], QUICK_COUNT + 2 * i, Kind::U16, 1, 9);
        }
    }
    for (c, who) in NAMES.iter().enumerate() {
        for i in 0..WEAPON_SLOTS - 1 {
            let o = WEAPONS + (c * WEAPON_SLOTS + i) * WEAPON;
            let Some(name) = weapon(u16_at(d, o)) else { continue };
            let row = format!("{who} {}", i + 1);
            b.info(&["Weapons", &row, "Weapon"], name);
            b.ranged(&["Weapons", &row, "Level"], o + 2, Kind::U16, 0, 99);
            for (label, off, max) in [("Attack", 4, 999), ("Endurance", 6, 99), ("Speed", 8, 99), ("Magic", 10, 999), ("Max WHP", 12, 99)] {
                b.ranged(&["Weapons", &row, label], o + off, Kind::U16, 0, max);
            }
            b.ranged(&["Weapons", &row, "WHP"], o + 16, Kind::F32Int, 0, 99);
        }
    }
    Ok(b.finish(KIND, Checksum::Touched(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// Counts the bag again once something in it changed.
fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    let bag = BAG..BAG + 2 * (usize::from(d[BAG_SIZE]) + 2);
    if touched.iter().any(|t| bag.contains(t) || (QUICK_COUNT..QUICK_COUNT + 6).contains(t)) {
        let items = bag.step_by(2).filter(|&o| u16_at(d, o) != EMPTY).count();
        let quick: usize = (0..3).filter(|i| u16_at(d, QUICK + 2 * i) != EMPTY).map(|i| usize::from(u16_at(d, QUICK_COUNT + 2 * i))).sum();
        d[BAG_COUNT] = (items + quick).min(255) as u8;
    }
}

const ITEMS: &[(u16, &str)] = &[
    (132, "Anti-Freeze Amulet"),
    (133, "Anti-Curse Amulet"),
    (134, "Anti-Goo Amulet"),
    (135, "Antidote Amulet"),
    (136, "Fluffy Doughnut"),
    (137, "Fish Candy"),
    (138, "Grass Cake"),
    (139, "Witch Parfait"),
    (140, "Scorpion Jerky"),
    (141, "Carrot Cookie"),
    (145, "Regular Water"),
    (146, "Tasty Water"),
    (147, "Premium Water"),
    (148, "Bread"),
    (149, "Premium Chicken"),
    (150, "Stamina Drink"),
    (151, "Antidote Drink"),
    (152, "Holy Water"),
    (153, "Soap"),
    (154, "Mighty Healing"),
    (155, "Cheese"),
    (159, "Bomb"),
    (160, "Stone"),
    (161, "Fire Gem"),
    (162, "Ice Gem"),
    (163, "Thunder Gem"),
    (164, "Wind Gem"),
    (165, "Holy Gem"),
    (166, "Throbbing Cherry"),
    (167, "Gooey Peach"),
    (168, "Bomb Nuts"),
    (169, "Poisonous Apple"),
    (170, "Mellow Banana"),
    (171, "Medusa Powder"),
    (172, "Hardening Powder"),
    (173, "Warp Powder"),
    (174, "Stand-in Powder"),
    (175, "Escape Powder"),
    (176, "Revival Powder"),
    (177, "Repair Powder"),
    (178, "Powerup Powder"),
    (179, "Pocket"),
    (180, "Fruit of Eden"),
    (181, "Treasure Chest Key"),
    (182, "Gourd"),
    (183, "Auto Repair Powder"),
    (185, "Fishing Rod"),
    (186, "Carrot"),
    (187, "Potato Cake"),
    (188, "Minon"),
    (189, "Battan"),
    (190, "Petite Fish"),
    (191, "Saving Book"),
    (192, "Gold Bullion"),
    (193, "Evy"),
    (195, "Dran's Crest"),
    (196, "Shiny Stone"),
    (197, "Mimi"),
    (198, "Red Berry"),
    (199, "Prickly"),
    (200, "Candy"),
    (201, "Hook"),
    (202, "King's Slate"),
    (203, "Gunpowder"),
    (204, "Clock Hands"),
    (205, "Pointy Chestnut"),
    (206, "Black Knight Crest"),
    (207, "Horned Key"),
    (208, "Moon Grass Seed"),
    (209, "Music Box Key"),
    (210, "Sun Signet"),
    (211, "Moon Signet"),
    (212, "Admission Ticket"),
    (216, "Bone Key"),
    (217, "Mustache Key"),
    (218, "Ship Cabin Key"),
    (219, "Stone Key"),
    (220, "Handle"),
    (221, "Pitch-Dark Key"),
    (222, "Silver Key"),
    (224, "Tram Oil"),
    (225, "Sun Dew"),
    (226, "Flapping Fish"),
    (227, "Rotten Fish"),
    (228, "Secret Path Key"),
    (229, "Brave Launch"),
    (230, "Flapping Duster"),
    (231, "Crystal Eyeball"),
    (233, "Map"),
    (234, "Magical Crystal"),
    (235, "Dran's Feather"),
    (236, "Cave Key"),
    (237, "Changing Potion"),
    (238, "World Map"),
    (239, "Bone Pendant"),
    (240, "Odd Tone Flute"),
    (241, "Magical Lamp"),
    (242, "Moon Orb"),
    (243, "Shell Ring"),
    (244, "Search Warrant"),
    (245, "Ice Block"),
    (246, "Small Ice"),
    (247, "Tiny Ice"),
    (248, "Flame Key"),
    (249, "Hunter's Earring"),
    (250, "Ointment Leaf"),
    (251, "Foundation"),
    (252, "Clay Doll"),
    (253, "Manual"),
    (254, "Sun Sphere"),
];

/// From number 257 on.
#[rustfmt::skip]
const WEAPON_NAMES: &[&str] = &[
    "Broken Dagger", "Dagger", "Baselard", "Gladius", "Wise Owl Sword", "Crystal Knife", "Antique Sword", "Buster Sword", "Kitchen Knife",
    "Tsukikage", "Sun Sword", "Serpent Sword", "Macho Sword", "Shamshir", "Heaven's Cloud", "Lamb's Sword", "Dark Cloud", "Brave Ark", "Big Bang",
    "Atlamillia Sword", "Lamb's Sword (transformed)", "Mardan Eins", "Mardan Twei", "Arise Mardan", "Aga's Sword", "Evilcise", "Small Sword",
    "Sand Breaker", "Drain Seeker", "Chopper", "Choora", "Claymore", "Maneater", "Bone Rapier", "Sax", "7 Branch Sword", "Dusack", "Cross Hinder",
    "7th Heaven", "Sword of Zeus", "Chronicle Sword", "Chronicle 2", "Broken Wooden Slingshot", "Wooden Slingshot", "Steel Slingshot",
    "Bandit Slingshot", "Steve", "Bone Slingshot", "Hardshooter", "Double Impact", "Dragon's Y", "Divine Beast Title", "Angel Shooter", "Flamingo",
    "Matador", "Super Steve", "Angel Gear", "Broken Mallet", "Mallet", "Steel Hammer", "Magical Hammer", "Battle Ax", "Turtle Shell",
    "Big Bucks Hammer", "Frozen Tuna", "Gaia Hammer", "Last Judgment", "Tall Hammer", "Satan's Ax", "", "Plate Hammer", "Trial Hammer", "Inferno", "",
    "Broken Gold Ring", "Gold Ring", "Bandit's Ring", "Crystal Ring", "Platinum Ring", "Goddess Ring", "Fairy's Ring", "Destruction Ring",
    "Satan's Ring", "Athena's Armlet", "Mobius Ring", "", "Pocklekul", "Thorn Armlet", "Secret Armlet", "", "Broken Fighting Stick", "Fighting Stick",
    "Javelin", "Halberd", "De Sanga", "Scorpion", "Partisan", "Mirage", "Terra Sword", "Hercules' Wrath", "Babel's Spear", "", "5 Foot Nail",
    "Cactus", "", "", "Broken Machine Gun", "Machine Gun", "Jackal", "", "", "Blessing Gun", "Skunk", "G Crusher", "Hexa Blaster", "Star Breaker",
    "Supernova", "Snail", "Swallow",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bag_and_weapons() {
        let mut d = vec![0u8; LEN];
        d[BAG_SIZE] = 50;
        for i in 0..6 {
            d[HP_MAX + 2 * i] = 100;
        }
        d[QUICK..BAG + 2 * 52].fill(0xFF);
        d[QUICK_COUNT..QUICK_COUNT + 6].fill(0);
        d[BAG] = 148;
        d[BAG + 1] = 0;
        d[BAG + 2] = 216;
        d[BAG + 3] = 0;
        d[BAG_COUNT] = 2;
        d[WEAPONS..WEAPONS + 2].copy_from_slice(&258u16.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Weapons/Toan 1/Weapon").unwrap(), "Dagger");
        assert_eq!(doc.view.pointer("/Bag/Slot 1/Item").unwrap(), "Bread");
        doc.set("/Bag/Slot 3/Item", "Repair Powder".into()).unwrap();
        doc.set("/Weapons/Toan 1/Attack", 50.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[BAG_COUNT], out[BAG + 4], out[WEAPONS + 4]), (3, 177, 50));
    }
}
