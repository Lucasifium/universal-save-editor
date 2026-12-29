//! Heretic saves of the DOS game (`HTICSAV<number>.HSG`): a title, the version, the map and then
//! the game's own records in memory order. The player comes first; the hero standing in the level
//! further on has the same health again, and the game takes damage off both.

use super::super::bytes::{i32_at, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Heretic save";
const TITLE: usize = 24;
const SKILL: usize = 0x28;
const HEALTH: usize = 0x60;
const ARMOR: usize = 0x64;
const ARMOR_KIND: usize = 0x68;
/// Fourteen slots with the kind of an artifact and how many of it are carried.
const BAG: usize = 0x6C;
const SLOTS: usize = 14;
const IN_BAG: usize = 0xE0;
const HAS_KEYS: usize = 0x10C;
const BACKPACK: usize = 0x118;
const OWNED: usize = 0x134;
const HAS_AMMO: usize = 0x158;
const MOST_AMMO: usize = 0x170;
const KILLS: usize = 0x198;
const PLAYER_END: usize = 0x1B0;
// Inside the record of a thing in the level, counted from its width.
const THING_KIND: usize = 24;
const THING_HEALTH: usize = 60;
const HERO: u32 = 97;

const ARTIFACTS: [&str; 10] = [
    "Ring of Invincibility",
    "Shadowsphere",
    "Quartz Flask",
    "Mystic Urn",
    "Tome of Power",
    "Torch",
    "Time Bomb of the Ancients",
    "Morph Ovum",
    "Wings of Wrath",
    "Chaos Device",
];
const WEAPONS: [(&str, usize); 7] =
    [("Ethereal Crossbow", 2), ("Dragon Claw", 3), ("Hellstaff", 4), ("Phoenix Rod", 5), ("Firemace", 6), ("Gauntlets of the Necromancer", 7), ("Elven Wand", 1)];
const AMMO: [&str; 6] = ["Wand crystals", "Ethereal arrows", "Claw orbs", "Hellstaff runes", "Flame orbs", "Mace spheres"];
const KEYS: [&str; 3] = ["Yellow key", "Green key", "Blue key"];

fn flags(d: &[u8], at: usize, n: usize) -> bool {
    (0..n).all(|i| matches!(i32_at(d, at + 4 * i), Some(0 | 1)))
}

/// Where the hero's own health stands: the one thing of the hero's kind and size.
fn hero(d: &[u8]) -> Option<usize> {
    let health = le32(d, HEALTH);
    let mut found = memchr::memmem::find_iter(&d[PLAYER_END..], &[0, 0, 16, 0, 0, 0, 56, 0])
        .map(|at| PLAYER_END + at)
        .filter(|at| i32_at(d, at + THING_KIND) == Some(HERO as i32) && i32_at(d, at + THING_HEALTH) == Some(health as i32));
    let first = found.next()?;
    found.next().is_none().then_some(first + THING_HEALTH)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > PLAYER_END
        && d[TITLE..].starts_with(b"version 1")
        && matches!(d[SKILL..SKILL + 3], [0..=4, 1..=6, 1..=9])
        && (1..=200).contains(&le32(d, HEALTH))
        && le32(d, ARMOR) <= 200
        && le32(d, ARMOR_KIND) <= 2
        && (0..SLOTS).all(|i| le32(d, BAG + 8 * i) <= ARTIFACTS.len() as u32 && le32(d, BAG + 8 * i + 4) <= 16)
        && flags(d, HAS_KEYS, 3)
        && flags(d, BACKPACK, 1)
        && flags(d, OWNED, 9)
        && (0..6).all(|i| le32(d, HAS_AMMO + 4 * i) <= le32(d, MOST_AMMO + 4 * i) && le32(d, MOST_AMMO + 4 * i) <= 65_535)
        && hero(d).is_some()
}

/// Keeps the number of all artifacts carried right.
fn total(d: &mut Vec<u8>) {
    let n: u32 = (0..SLOTS).filter(|i| le32(d, BAG + 8 * i) != 0).map(|i| le32(d, BAG + 8 * i + 4)).sum();
    d[IN_BAG..IN_BAG + 4].copy_from_slice(&n.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["Corvus", tx("Health")], HEALTH, Kind::U32, 1, 200);
    b.mirror(&["Corvus", "Health"], hero(d).ok_or(ODD)?);
    b.ranged(&["Corvus", tx("Armor")], ARMOR, Kind::U32, 0, 200);
    let armor = [(tx("No armor").to_string(), 0), (tx("Silver Shield").to_string(), 1), (tx("Enchanted Shield").to_string(), 2)];
    b.pick(&["Corvus", tx("Armor type")], ARMOR_KIND, Kind::U32, &armor);
    for (i, name) in AMMO.into_iter().enumerate() {
        b.ranged(&["Ammo", name], HAS_AMMO + 4 * i, Kind::U32, 0, le32(d, MOST_AMMO + 4 * i).into());
    }
    for (name, i) in WEAPONS {
        b.tick(&["Weapons", name, "Owned"], OWNED + 4 * i, Kind::U32, 0);
    }
    for (i, name) in KEYS.into_iter().enumerate() {
        b.tick(&["Keys", name, "Owned"], HAS_KEYS + 4 * i, Kind::U32, 0);
    }
    for i in 0..SLOTS {
        let at = BAG + 8 * i;
        if let (Some(name), true) = (ARTIFACTS.get((le32(d, at) as usize).wrapping_sub(1)), le32(d, at + 4) > 0) {
            b.ranged(&["Artifacts", name], at + 4, Kind::U32, 1, 16);
        }
    }
    b.info(&["Save", tx("Episode")], d[SKILL + 1]);
    b.info(&["Save", tx("Map")], d[SKILL + 2]);
    for (i, name) in ["Kills", "Items", "Secrets"].into_iter().enumerate() {
        b.info(&["Save", name], le32(d, KILLS + 4 * i));
    }
    let title: String = d[..TITLE].iter().take_while(|b| **b != 0).filter(|b| (32..127).contains(*b)).map(|b| char::from(*b)).collect();
    b.info(&["Save", tx("Title")], title.trim());
    Ok(b.finish(KIND, Checksum::Custom(total)))
}

/// The labels that only stand in the tables above.
#[allow(dead_code)]
fn labels() -> [&'static str; 29] {
    [
        tx("Ring of Invincibility"), tx("Shadowsphere"), tx("Quartz Flask"), tx("Mystic Urn"), tx("Tome of Power"), tx("Torch"),
        tx("Time Bomb of the Ancients"), tx("Morph Ovum"), tx("Wings of Wrath"), tx("Chaos Device"), tx("Ethereal Crossbow"),
        tx("Dragon Claw"), tx("Hellstaff"), tx("Phoenix Rod"), tx("Firemace"), tx("Gauntlets of the Necromancer"), tx("Elven Wand"),
        tx("Wand crystals"), tx("Ethereal arrows"), tx("Claw orbs"), tx("Hellstaff runes"), tx("Flame orbs"), tx("Mace spheres"),
        tx("Yellow key"), tx("Green key"), tx("Blue key"), tx("Kills"), tx("Items"), tx("Secrets"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; PLAYER_END + 200];
        d[..5].copy_from_slice(b"SAVE1");
        d[TITLE..TITLE + 11].copy_from_slice(b"version 100");
        d[SKILL..SKILL + 4].copy_from_slice(&[2, 1, 3, 1]);
        let thing = PLAYER_END + 40;
        let words = [
            (HEALTH, 84), (ARMOR, 39), (ARMOR_KIND, 1), (BAG, 3), (BAG + 4, 2), (BAG + 8, 5), (BAG + 12, 1), (IN_BAG, 3),
            (OWNED, 1), (OWNED + 4, 1), (HAS_AMMO, 50), (MOST_AMMO, 100), (MOST_AMMO + 4, 50), (KILLS, 12),
            (thing, 16 << 16), (thing + 4, 56 << 16), (thing + THING_KIND, HERO), (thing + THING_HEALTH, 84),
        ];
        for (at, v) in words {
            d[at..at + 4].copy_from_slice(&u32::to_le_bytes(v));
        }
        d
    }

    #[test]
    fn health_stands_twice_and_artifacts_add_up() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Artifacts"]["Tome of Power"], 1);
        doc.set("/Corvus/Health", 200.into()).unwrap();
        doc.set("/Artifacts/Quartz Flask", 16.into()).unwrap();
        doc.set("/Weapons/Hellstaff/Owned", true.into()).unwrap();
        assert!(doc.set("/Ammo/Wand crystals", 101.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!((le32(&out, HEALTH), le32(&out, PLAYER_END + 40 + THING_HEALTH), le32(&out, IN_BAG)), (200, 200, 17));
        assert!(looks(&out) && !looks(&vec![0; d.len()]));
        for n in 0..d.len() {
            looks(&d[..n]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("HTICSAV0.HSG", &sample(), 30);
    }
}
