//! Might and Magic IV and V, alone or as World of Xeen (`XEEN*.SAV`, `DARK*.SAV`): an archive of
//! numbered files, two of which hold the characters and the party. Places and names as described
//! by ScummVM's Xeen engine.

use super::mm7::ATTRIBUTES as STATS;
use super::fields::{Builder, Checksum, Choices, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "World of Xeen save";
/// The numbers the files `maze.chr` and `maze.pty` go by.
const CHARACTERS: u16 = 0xD621;
const PARTY: u16 = 0xEE5C;
const CHARACTER: usize = 354;
/// From the start of the party's file: day, year and food, then gold, gems and the bank.
const DAY: usize = 612;
const YEAR: usize = 614;
const FOOD: usize = 618;
const MONEY: usize = 638;

pub(super) const SEXES: [&str; 2] = ["Male", "Female"];
pub(super) const RACES: [&str; 5] = ["Human", "Elf", "Dwarf", "Gnome", "Half-orc"];
pub(super) const CLASSES: [&str; 10] = ["Knight", "Paladin", "Archer", "Cleric", "Sorcerer", "Robber", "Ninja", "Barbarian", "Druid", "Ranger"];
const CONDITIONS: [&str; 16] = [
    "Cursed", "Heart broken", "Weak", "Poisoned", "Diseased", "Insane", "In love", "Drunk", "Asleep", "Depressed", "Confused", "Paralyzed",
    "Unconscious", "Dead", "Stoned", "Eradicated",
];
/// Where a character's things start: nine of each kind, four bytes long.
const BAGS: [(&str, usize, &[&str]); 4] = [("Weapons", 166, &WEAPONS), ("Armor", 202, &ARMOR), ("Accessories", 238, &ACCESSORIES), ("Devices", 274, &DEVICES)];
const MONEY_MOST: i64 = OPEN;

const WEAPONS: [&str; 40] = [
    "Long Sword", "Short Sword", "Broad Sword", "Scimitar", "Cutlass", "Sabre", "Club", "Hand Axe", "Katana", "Nunchakas", "Wakizashi", "Dagger",
    "Mace", "Flail", "Cudgel", "Maul", "Spear", "Bardiche", "Glaive", "Halberd", "Pike", "Flamberge", "Trident", "Staff", "Hammer", "Naginata",
    "Battle Axe", "Grand Axe", "Great Axe", "Short Bow", "Long Bow", "Crossbow", "Sling", "Xeen Slayer Sword", "Elder Longsword", "Elder Dagger",
    "Elder Mace", "Elder Spear", "Elder Staff", "Elder Longbow",
];
const ARMOR: [&str; 13] = [
    "Robes", "Scale Armor", "Ring Mail", "Chain Mail", "Splint Mail", "Plate Mail", "Plate Armor", "Shield", "Helm", "Boots", "Cloak", "Cape",
    "Gauntlets",
];
const ACCESSORIES: [&str; 10] = [
    "Ring", "Belt", "Brooch", "Medal", "Charm", "Cameo", "Scarab", "Pendant", "Necklace", "Amulet",
];
const DEVICES: [&str; 11] = [
    "Rod", "Jewel", "Gem", "Box", "Orb", "Horn", "Coin", "Wand", "Whistle", "Potion", "Scroll",
];
/// What things are made of or do, the value in the file less one.
const QUALITIES: [&str; 130] = [
    "Burning", "Fiery", "Pyric", "Fuming", "Flaming", "Seething", "Blazing", "Scorching", "Flickering", "Sparking", "Static", "Flashing", "Shocking",
    "Electric", "Dyna", "Icy", "Frost", "Freezing", "Cold", "Cryo", "Acidic", "Venomous", "Poisonous", "Toxic", "Noxious", "Glowing", "Incandescent",
    "Dense", "Sonic", "Power (energy)", "Thermal", "Radiating", "Kinetic", "Mystic", "Magical", "Ectoplasmic", "Wooden", "Leather", "Brass", "Bronze",
    "Iron", "Silver", "Steel", "Gold", "Platinum", "Glass", "Coral", "Crystal", "Lapis", "Pearl", "Amber", "Ebony", "Quartz", "Ruby", "Emerald",
    "Sapphire", "Diamond", "Obsidian", "Might", "Strength", "Warrior", "Ogre", "Giant", "Thunder", "Force", "Power (might)", "Dragon", "Photon",
    "Clever", "Mind", "Sage", "Thought", "Knowledge", "Intellect", "Wisdom", "Genius", "Buddy", "Friendship", "Charm", "Personality", "Charisma",
    "Leadership", "Ego", "Holy", "Quick", "Swift", "Fast", "Rapid", "Speed", "Wind", "Accelerator", "Velocity", "Sharp", "Accurate", "Marksman",
    "Precision", "True", "Exacto", "Clover", "Chance", "Winners", "Lucky", "Gamblers", "Leprechauns", "Vigor", "Health", "Life", "Troll", "Vampiric",
    "Spell", "Castors", "Witch", "Mage", "Archmage", "Arcane", "Protection", "Armored", "Defender", "Stealth", "Divine", "Mugger", "Burglar",
    "Looter", "Brigand", "Filch", "Thief", "Rogue", "Plunder", "Criminal", "Pirate",
];
/// What a device does when used.
const POWERS: [&str; 73] = [
    "Light", "Awakening", "Magic Arrows", "First Aid", "Fists", "Energy Blasts", "Sleeping", "Revitalization", "Curing", "Sparking", "Shrapmetal",
    "Insect Repellent", "Toxic Clouds", "Elemental Protection", "Pain", "Jumping", "Beast Control", "Clairvoyance", "Undead Turning", "Levitation",
    "Wizard Eyes", "Blessing", "Monster Identification", "Lightning", "Holy Bonuses", "Power Curing", "Nature's Cures", "Beacons", "Shielding",
    "Heroism", "Hypnotism", "Water Walking", "Frost Biting", "Monster Finding", "Fireballs", "Cold Rays", "Antidotes", "Acid Spraying",
    "Time Distortion", "Dragon Sleep", "Vaccination", "Teleportation", "Death", "Free Movement", "Golem Stopping", "Poison Volleys", "Deadly Swarms",
    "Shelter", "Daily Protection", "Daily Sorcery", "Feasting", "Fiery Flails", "Recharging", "Freezing", "Town Portals", "Stone to Flesh",
    "Raising the Dead", "Etherealization", "Dancing Swords", "Moon Rays", "Mass Distortion", "Prismatic Light", "Enchant Item", "Incinerating",
    "Holy Words", "Resurrection", "Storms", "Megavoltage", "Infernos", "Sun Rays", "Implosions", "Star Bursts", "The GODS!",
];

fn short(d: &[u8], at: usize) -> i64 {
    u16::from_le_bytes([d[at], d[at + 1]]).into()
}

/// Where the file with this number is. The list of files has every byte turned by two bits, with a
/// number that grows by 0x67 added.
fn file(d: &[u8], number: u16) -> Option<(usize, usize)> {
    let count = usize::from(u16::from_le_bytes([*d.first()?, *d.get(1)?]));
    if !(2..=2000).contains(&count) {
        return None;
    }
    let mut add = 0xACu8;
    let list: Vec<u8> = d.get(2..2 + 8 * count)?.iter().map(|b| {
        let plain = b.rotate_left(2).wrapping_add(add);
        add = add.wrapping_add(0x67);
        plain
    }).collect();
    let mut found = None;
    for e in list.chunks_exact(8) {
        let (at, len) = (u32::from_le_bytes([e[2], e[3], e[4], 0]) as usize, usize::from(u16::from_le_bytes([e[5], e[6]])));
        if e[7] != 0 || at + len > d.len() {
            return None;
        }
        if u16::from_le_bytes([e[0], e[1]]) == number {
            found = Some((at, len));
        }
    }
    found
}

fn layout(d: &[u8]) -> Option<(usize, usize, usize)> {
    let (people, len) = file(d, CHARACTERS)?;
    let (party, held) = file(d, PARTY)?;
    (len % CHARACTER == 0 && len > 0 && held >= MONEY + 16 && d[party] <= 8).then_some((people, len / CHARACTER, party))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 20_000 && d.len() < 4 << 20 && layout(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (people, count, party) = layout(d).ok_or(problem!(OtherFile, "This is not a World of Xeen save"))?;
    let long = |at: usize| i64::from(u32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")));
    let choices = |names: &[&str], first: &str| -> Choices {
        Choices::new(&std::iter::once(&first).chain(names).zip(0..).map(|(n, v)| (n.to_string(), v)).collect::<Vec<_>>())
    };
    let bags: Vec<Choices> = BAGS.iter().map(|b| choices(b.2, "Empty")).collect();
    let (qualities, powers) = (choices(&QUALITIES, "Plain"), choices(&POWERS, "None"));
    let mut b = Builder::new(d);
    b.info(&["Party", "Year"], short(d, party + YEAR));
    b.info(&["Party", "Day"], short(d, party + DAY));
    for (i, name) in ["Gold", "Gems", "Gold in the bank", "Gems in the bank"].into_iter().enumerate() {
        let at = party + MONEY + 4 * i;
        b.ranged(&["Party", name], at, Kind::U32, 0, MONEY_MOST.max(long(at)));
    }
    b.field(&["Party", "Food"], party + FOOD, Kind::U16);
    let mut names: Vec<String> = Vec::new();
    for &member in &d[party + 2..party + 2 + usize::from(d[party]).min(6)] {
        if usize::from(member) >= count {
            continue;
        }
        let at = people + CHARACTER * usize::from(member);
        let mut name: String = d[at..at + 16].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
        if name.is_empty() || names.contains(&name) {
            name = format!("{name} {}", names.len() + 1).trim_start().into();
        }
        let who = name.as_str();
        b.named(&["Characters", who, "Sex"], at + 16, Kind::U8, &SEXES);
        b.named(&["Characters", who, "Race"], at + 17, Kind::U8, &RACES);
        b.named(&["Characters", who, "Class"], at + 19, Kind::U8, &CLASSES);
        b.ranged(&["Characters", who, "Level"], at + 35, Kind::U8, 1, 200.max(d[at + 35].into()));
        b.ranged(&["Characters", who, "Experience"], at + 348, Kind::U32, 0, 4_000_000_000);
        for (field, at) in [("Hit points", at + 342), ("Spell points", at + 344)] {
            let now = short(d, at) as i16;
            b.ranged(&["Characters", who, field], at, Kind::I16, i64::from(now).min(0), i64::from(now).max(OPEN));
        }
        // Each is a value and then the part of it that wears off.
        for (i, stat) in STATS.iter().enumerate() {
            b.field(&["Attributes", who, stat], at + 20 + 2 * i, Kind::U8);
        }
        for (i, condition) in CONDITIONS.iter().enumerate() {
            b.field(&["Conditions", who, condition], at + 323 + i, Kind::U8);
        }
        for (&(bag, from, _), items) in BAGS.iter().zip(&bags) {
            for i in 0..9 {
                let (row, at) = (format!("{who} {}", i + 1), at + from + 4 * i);
                // A device keeps what it is in the first byte and what it does in the second;
                // the other things keep what they are in the second.
                b.pick_from(&[bag, &row, "Item"], at + usize::from(bag != "Devices"), Kind::U8, items);
                if bag == "Devices" {
                    b.pick_from(&[bag, &row, "Power"], at + 1, Kind::U8, &powers);
                    b.bits(&[bag, &row, "Charges"], at + 2, Kind::U8, 0, 6, 0, 0, 63);
                } else {
                    b.pick_from(&[bag, &row, "Quality"], at, Kind::U8, &qualities);
                }
                b.tick(&[bag, &row, "Cursed"], at + 2, Kind::U8, 6);
                b.tick(&[bag, &row, "Broken"], at + 2, Kind::U8, 7);
            }
        }
        names.push(name);
    }
    if names.is_empty() {
        return Err(problem!(Missing, "This World of Xeen save has no party").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEOPLE_AT: usize = 18;
    const PARTY_AT: usize = PEOPLE_AT + 24 * CHARACTER;

    fn sample() -> Vec<u8> {
        let mut list = Vec::new();
        for (number, at, len) in [(CHARACTERS, PEOPLE_AT, 24 * CHARACTER), (PARTY, PARTY_AT, 1500)] {
            list.extend(number.to_le_bytes());
            list.extend(&(at as u32).to_le_bytes()[..3]);
            list.extend((len as u16).to_le_bytes());
            list.push(0);
        }
        let mut add = 0xACu8;
        let mut d = vec![2, 0];
        for b in list {
            d.push(b.wrapping_sub(add).rotate_right(2));
            add = add.wrapping_add(0x67);
        }
        d.resize(PARTY_AT + 14_000, 0);
        let hero = PEOPLE_AT + 3 * CHARACTER;
        d[hero..hero + 6].copy_from_slice(b"Player");
        d[hero + 19] = 3;
        d[hero + 20] = 15;
        d[hero + 35] = 5;
        d[hero + 166..hero + 170].copy_from_slice(&[58, 6, 0x40, 1]);
        d[hero + 342] = 40;
        // A Gem of Fireballs: what it is, then what it does.
        d[hero + 278..hero + 281].copy_from_slice(&[3, 35, 5]);
        d[PARTY_AT..PARTY_AT + 4].copy_from_slice(&[1, 1, 3, 0xFF]);
        d[PARTY_AT + MONEY] = 200;
        d
    }

    #[test]
    fn gold_characters_and_things_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Characters/Player/Class").unwrap(), "Cleric");
        assert_eq!(doc.view.pointer("/Weapons/Player 1/Item").unwrap(), "Sabre");
        assert_eq!(doc.view.pointer("/Weapons/Player 1/Quality").unwrap(), "Obsidian");
        assert_eq!(doc.view.pointer("/Weapons/Player 1/Cursed").unwrap(), true);
        assert_eq!(doc.view.pointer("/Devices/Player 2/Item").unwrap(), "Gem");
        assert_eq!(doc.view.pointer("/Devices/Player 2/Power").unwrap(), "Fireballs");
        doc.set("/Party/Gold", 50_000.into()).unwrap();
        doc.set("/Attributes/Player/Might", 99.into()).unwrap();
        doc.set("/Weapons/Player 1/Cursed", false.into()).unwrap();
        doc.set("/Armor/Player 1/Item", "Plate Armor".into()).unwrap();
        doc.set("/Devices/Player 1/Power", "The GODS!".into()).unwrap();
        doc.set("/Devices/Player 1/Charges", 20.into()).unwrap();
        let hero = PEOPLE_AT + 3 * CHARACTER;
        d[PARTY_AT + MONEY..PARTY_AT + MONEY + 4].copy_from_slice(&50_000u32.to_le_bytes());
        d[hero + 20] = 99;
        d[hero + 168] = 0;
        d[hero + 203] = 7;
        d[hero + 275] = 73;
        d[hero + 276] = 20;
        assert_eq!(doc.to_bytes().unwrap(), d);
        d[5] ^= 0xFF;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
