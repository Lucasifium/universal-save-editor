//! The Elder Scrolls: Arena (`SAVEENGN.00` to `SAVEENGN.09`): the hero with 40 item slots of 19
//! bytes, then the state of the world. Those two are masked with one running key. Layout as
//! described by the OpenTESArena and tes-arena-rs projects.

use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "The Elder Scrolls: Arena save";
const LEN: usize = 17_983;
const HERO: usize = 1054;
/// The hero and the state of the world.
const MASKED: usize = HERO + 2609;

const RACES: [&str; 8] = ["Breton", "Redguard", "Nord", "Dark Elf", "High Elf", "Wood Elf", "Khajiit", "Argonian"];
const CLASSES: [&str; 18] = [
    "Mage", "Spellsword", "Battlemage", "Sorcerer", "Healer", "Nightblade", "Bard", "Burglar", "Rogue", "Acrobat", "Thief", "Assassin", "Monk", "Archer", "Ranger",
    "Barbarian", "Warrior", "Knight",
];
const ATTRIBUTES: [&str; 8] = ["Strength", "Intelligence", "Willpower", "Agility", "Speed", "Endurance", "Personality", "Luck"];
const NAME: usize = 9;
const NOW: usize = 0x29;
const BASE: usize = 0x31;
const ITEMS: usize = 0x6E;
const ITEM: usize = 19;
const ITEM_COUNT: usize = 40;
const EXPERIENCE: usize = 0x409;

const MATERIALS: [&str; 8] = ["Iron", "Steel", "Silver", "Elven", "Dwarven", "Mithril", "Adamantium", "Ebony"];
const ARMOR: [&str; 11] =
    ["Cuirass", "Gauntlets", "Greaves", "Pauldron (L)", "Pauldron (R)", "Helm", "Boots", "Buckler", "Round Shield", "Kite Shield", "Tower Shield"];
const ARMOR_OF: [&str; 14] = [
    "Strength", "Intelligence", "Willpower", "Agility", "Speed", "Endurance", "Personality", "Luck", "Jumping", "Levitation", "Passwall", "Invisibility", "Spell Reflection",
    "Regeneration",
];
const WEAPONS: [&str; 18] = [
    "Staff", "Dagger", "Shortsword", "Broadsword", "Saber", "Longsword", "Claymore", "Tanto", "Wakizashi", "Katana", "Dai-Katana", "Mace", "Flail", "War Hammer", "War Axe",
    "Battle Axe", "Short Bow", "Long Bow",
];
const WEAPONS_OF: [&str; 14] = [
    "Strength", "Shock Resistance", "Will", "Agility", "Speed", "Endurance", "Fire Resistance", "Luck", "Lightning", "Frost Resistance", "Passwall", "Life Steal", "Paralyzation",
    "Firestorm",
];
const TRINKETS: [&str; 4] = ["Mark", "Crystal", "Bracers", "Ring"];
/// What a trinket casts, by its kind.
const TRINKETS_OF: [&[&str]; 3] = [
    &[
        "Wizard's Fire", "Shocking", "Curse", "Far Silence", "Poison Dart", "Fireball", "Ice Storm", "Lightning", "Pitfall", "Fire Storm", "Life Steal", "Toxic Cloud", "Paralyzation",
        "Wildfire", "Free Action",
    ],
    &["Stamina", "Sanctuary", "Shielding", "Healing", "Levitation", "Force Bolt", "Force Wall", "Silence", "Passwall"],
    &["Light", "Wanderlight", "Wizard Lock", "Opening", "Healing", "Cure Poison", "Heal True", "Purification"],
];
const POTIONS: [&str; 15] = [
    "Stamina", "Strength", "Healing", "Restore Power", "Resist Fire", "Resist Cold", "Resist Shock", "Cure Disease", "Heal True", "Levitation", "Resist Poison", "Free Action",
    "Cure Poison", "Invisibility", "Purification",
];

const GOLD_MOST: i64 = 9_999_999;
const EXPERIENCE_MOST: i64 = 99_999_999;
const POINTS_MOST: i64 = 32_767;
const POTIONS_MOST: i64 = 99;

fn short(d: &[u8], at: usize) -> i64 {
    u16::from_le_bytes([d[at], d[at + 1]]).into()
}

fn long(d: &[u8], at: usize) -> i64 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]).into()
}

/// Masks and unmasks: each byte's key is what is left to do, turned right by its own low bits.
fn mask(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for (i, b) in out.iter_mut().take(MASKED).enumerate() {
        let left = (MASKED - i) as u16;
        *b ^= left.rotate_right(u32::from(left & 15)) as u8;
    }
    out
}

fn put(_: &[u8], edited: &[u8]) -> Vec<u8> {
    mask(edited)
}

fn hero_name(d: &[u8]) -> Option<String> {
    let name = d[NAME..NOW].split(|c| *c == 0).next()?;
    (!name.is_empty() && name.iter().all(|c| (0x20..0x7F).contains(c))).then(|| String::from_utf8_lossy(name).trim().to_string())
}

pub fn looks(d: &[u8]) -> bool {
    if d.len() != LEN {
        return false;
    }
    let d = mask(d);
    usize::from(d[4]) < RACES.len() && usize::from(d[5] & 31) < CLASSES.len() && d[7] < 2 && hero_name(&d).is_some() && short(&d, 0x5B) > 0
}

/// `Ebony Longsword of Speed`.
fn made(material: Option<&str>, name: &str, of: Option<&&str>) -> String {
    let front = material.map(|m| format!("{m} ")).unwrap_or_default();
    let end = of.map(|o| format!(" of {o}")).unwrap_or_default();
    format!("{front}{name}{end}")
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    const WRONG: &str = "This is not a save of The Elder Scrolls: Arena.";
    if !looks(file) {
        return Err(WRONG.into());
    }
    let d = &mask(file)[..];
    let mut b = Builder::new(d);
    b.inside(file, put);
    b.info(&["Character", "Name"], hero_name(d).ok_or(WRONG)?);
    b.info(&["Character", "Race"], RACES[usize::from(d[4])]);
    b.info(&["Character", "Class"], CLASSES[usize::from(d[5] & 31)]);
    // The game works the level out again when experience is gained.
    b.info(&["Character", "Level"], u32::from(d[6]) + 1);
    b.ranged(&["Character", "Experience"], EXPERIENCE, Kind::U32, 0, EXPERIENCE_MOST.max(long(d, EXPERIENCE)));
    b.ranged(&["Character", "Gold"], HERO, Kind::U32, 0, GOLD_MOST.max(long(d, HERO)));
    b.ranged(&["Character", "Health"], 0x59, Kind::U16, 1.min(short(d, 0x59)), POINTS_MOST.max(short(d, 0x59)));
    b.ranged(&["Character", "Max health"], 0x5B, Kind::U16, 1, POINTS_MOST.max(short(d, 0x5B)));
    if d[5] & 0x20 != 0 || short(d, 0x68) > 0 {
        b.ranged(&["Character", "Spell points"], 0x66, Kind::U16, 0, POINTS_MOST.max(short(d, 0x66)));
        b.ranged(&["Character", "Max spell points"], 0x68, Kind::U16, 0, POINTS_MOST.max(short(d, 0x68)));
    }
    for (i, name) in ATTRIBUTES.iter().enumerate() {
        b.ranged(&["Attributes", name], NOW + i, Kind::PercentOf256, 1.min(i64::from(d[NOW + i])), 100);
        if d[NOW + i] == d[BASE + i] {
            b.mirror(&["Attributes", name], BASE + i);
        }
    }

    let mut seen = Vec::new();
    for at in (0..ITEM_COUNT).map(|i| ITEMS + ITEM * i) {
        let (what, flags, of, material) = (usize::from(d[at]), d[at + 14], usize::from(d[at + 15]), usize::from(d[at + 16]));
        // Artifacts have the highest bit of the first byte.
        if flags & 0x40 == 0 || what & 0x80 != 0 {
            continue;
        }
        let (kind, worn) = (flags >> 4 & 3, flags & 0x80 != 0);
        let metal = MATERIALS.get(material).copied();
        let piece = match flags >> 2 & 3 {
            0 => ARMOR.get(what).map(|n| match kind {
                0 => made(metal.or(Some("Plate")), n, ARMOR_OF.get(of)),
                1 => made(Some("Chain"), n, ARMOR_OF.get(of)),
                _ => made(Some("Leather"), n, ARMOR_OF.get(of)),
            }),
            1 => WEAPONS.get(what).map(|n| made(metal, n, WEAPONS_OF.get(of))),
            _ => None,
        };
        if let Some(name) = piece {
            let name = unique(&mut seen, &name);
            let most = short(d, at + 8);
            b.info(&["Weapons and armor", &name, "Worn"], if worn { "Yes" } else { "No" });
            b.ranged(&["Weapons and armor", &name, "Condition"], at + 6, Kind::U16, 0, most.max(short(d, at + 6)));
            b.info(&["Weapons and armor", &name, "Best condition"], most);
        } else if flags >> 2 & 3 == 2 && kind == 0 {
            let of = TRINKETS_OF[material.min(2)].get(of);
            if let Some(name) = TRINKETS.get(what).map(|n| made(None, n, of)) {
                let most = short(d, at + 6);
                b.ranged(&["Charges", &unique(&mut seen, &name)], at + 3, Kind::U8, 0, most.clamp(i64::from(d[at + 3]), 255));
            }
        } else if flags >> 2 & 3 == 3 && kind == 0 {
            if let Some(name) = POTIONS.get(what) {
                let count = short(d, at + 1);
                b.ranged(&["Potions", &unique(&mut seen, name)], at + 1, Kind::U16, 1.min(count), POTIONS_MOST.max(count));
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        (d[4], d[5], d[6]) = (1, 0x20, 4);
        d[NAME..NAME + 5].copy_from_slice(b"Asari");
        for i in 0..8 {
            (d[NOW + i], d[BASE + i]) = (154, 154);
        }
        d[NOW] = 100;
        d[0x59] = 40;
        d[0x5B] = 50;
        d[0x68] = 60;
        d[HERO] = 200;
        d[MASKED + 3] = 9;
        let items: [[u8; ITEM]; 5] = [
            [5, 0, 8, 1, 2, 16, 100, 0, 200, 0, 9, 0, 0, 0, 0xC5, 4, 7, 0, 4],
            [0, 0, 16, 0, 20, 0, 50, 0, 60, 0, 9, 0, 0, 0, 0x60, 255, 255, 0, 0],
            [0, 0, 0, 8, 0, 0, 13, 0, 1, 0, 9, 0, 0, 0, 0x49, 4, 2, 0, 255],
            [2, 10, 0, 0, 0, 0, 50, 0, 50, 0, 0, 0, 0, 0, 0x4D, 0, 0, 0, 255],
            [0x85, 0, 0, 0, 0, 0, 50, 0, 50, 0, 0, 0, 0, 0, 0x49, 0, 0, 0, 255],
        ];
        for (i, item) in items.iter().enumerate() {
            d[ITEMS + ITEM * i..][..ITEM].copy_from_slice(item);
        }
        mask(&d)
    }

    #[test]
    fn gold_attributes_and_items_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = |p: &str| doc.view.pointer(p).unwrap().clone();
        assert_eq!((v("/Character/Race"), v("/Character/Level")), ("Redguard".into(), 5.into()));
        assert_eq!((v("/Attributes/Strength"), v("/Attributes/Luck")), (39.into(), 60.into()));
        assert_eq!(v("/Weapons and armor/Ebony Longsword of Speed/Worn"), "Yes");
        assert_eq!(v("/Weapons and armor/Leather Cuirass/Condition"), 50);
        assert_eq!((v("/Charges/Mark of Healing"), v("/Potions/Healing")), (8.into(), 10.into()));
        doc.set("/Character/Gold", 5_000_000.into()).unwrap();
        doc.set("/Attributes/Luck", 100.into()).unwrap();
        doc.set("/Attributes/Strength", 50.into()).unwrap();
        doc.set("/Charges/Mark of Healing", 13.into()).unwrap();
        doc.set("/Potions/Healing", 99.into()).unwrap();
        assert!(doc.set("/Weapons and armor/Leather Cuirass/Condition", 61.into()).is_err());
        let out = mask(&doc.to_bytes().unwrap());
        assert_eq!(long(&out, HERO), 5_000_000);
        // A drained attribute keeps its own base.
        assert_eq!((out[NOW + 7], out[BASE + 7], out[NOW], out[BASE]), (255, 255, 128, 154));
        assert_eq!((out[ITEMS + 2 * ITEM + 3], out[ITEMS + 3 * ITEM + 1], out[MASKED + 3]), (13, 99, 9));
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn a_short_file_is_left_alone() {
        assert!(!looks(&sample()[..LEN - 1]) && !looks(&vec![0; LEN]) && !looks(&vec![0xFF; LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("arena", &sample(), 30);
    }
}
