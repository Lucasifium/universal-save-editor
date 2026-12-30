//! Wizardry 8 saves: a list of named segments. `GSTA` holds the party's record, then eight character
//! records, each after its size. Everything here is overwritten in place; there is no checksum.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::uprops::u32_at;
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::ops::Range;

pub const KIND: &str = "Wizardry 8 save";
/// The game's own files, and those of the 1.2.8 fan patch, which stores spells differently.
const MAGIC: [&[u8]; 2] = [b"RIFF", b"WIZ8"];
const MOST_SEGMENTS: usize = 100_000;

// The party.
const GOLD: usize = 0x19;
const ITEMS: usize = 0x21;
const ITEM: usize = 12;
const ITEM_COUNT: usize = 0x1791;
const MOST_ITEMS: usize = 500;
const MOST_GOLD: i64 = OPEN;

// A character.
const SIZE: usize = 0x1862;
const IN_PARTY: usize = 4;
const NICKNAME: Range<usize> = 5..25;
const PROFESSION: usize = 0x69;
const RACE: usize = 0x71;
const LEVEL: usize = 0x89;
/// Attributes and skills are a value followed by the same value with what equipment adds.
const ATTRIBUTES: usize = 0xE5;
const ATTRIBUTE: usize = 20;
const SKILLS: usize = 0x19F;
const SKILL: usize = 38;
const MOST: i64 = 100;
const MOST_WITH_GEAR: i32 = 125;
const XP: usize = 0x9ED;
const NEXT_XP: usize = 0x9F1;
const HEALTH: usize = 0xB0D;
const STAMINA: usize = 0xB19;
const SPELLS: usize = 0xBCD;
/// How many spells of each realm the character knows.
const KNOWN: usize = 0xE5D;

const PROFESSIONS: [&str; 15] = ["Fighter", "Lord", "Valkyrie", "Ranger", "Samurai", "Ninja", "Monk", "Rogue", "Gadgeteer", "Bard", "Priest", "Alchemist", "Bishop", "Psionic", "Mage"];
const RACES: [&str; 16] = ["Human", "Elf", "Dwarf", "Gnome", "Hobbit", "Faerie", "Lizardman", "Dracon", "Felpurr", "Rawulf", "Mook", "Trynnie", "T'Rang", "Umpani", "Rapax", "Android"];
const ATTRIBUTE_NAMES: [&str; 7] = ["Strength", "Intelligence", "Piety", "Vitality", "Dexterity", "Speed", "Senses"];
#[rustfmt::skip]
const SKILL_NAMES: [&str; 41] = [
    "Sword", "Axe", "Polearm", "Mace & Flail", "Dagger", "Staff & Wand", "Shield", "Modern Weapon", "Bow", "Throwing & Sling",
    "Locks & Traps", "Stealth", "Music", "Pickpocket", "Martial Arts", "Scouting", "Close Combat", "Ranged Combat", "Dual Weapons",
    "Critical Strike", "Artifacts", "Mythology", "Communication", "Engineering",
    "Wizardry", "Divinity", "Alchemy", "Psionics", "Fire Magic", "Water Magic", "Air Magic", "Earth Magic", "Mental Magic", "Divine Magic",
    "Power Strike", "Power Cast", "Iron Will", "Iron Skin", "Reflexion", "Snake Speed", "Eagle Eye",
];
/// Name, number and realm.
#[rustfmt::skip]
const SPELL_NAMES: [(&str, usize, usize); 119] = [
    ("Acid Splash", 1, 1), ("Bless", 2, 5), ("Charm", 3, 4), ("Frost", 4, 1), ("Energy Blast", 5, 0), ("Heal Wounds", 6, 5), ("Itching Skin", 7, 3),
    ("Light", 8, 0), ("Make Wounds", 9, 5), ("Mind Stab", 10, 4), ("Paralyze", 11, 1), ("Sleep", 12, 2), ("Stamina", 13, 1), ("Terror", 14, 4),
    ("Blinding Flash", 15, 0), ("Cure Lesser Cond", 16, 1), ("Detect Secrets", 17, 4), ("Divine Trap", 18, 4), ("Dracon Breath", 19, 1), ("Enchanted Blade", 20, 5), ("Guardian Angel", 21, 5),
    ("Holy Water", 22, 1), ("Identify Item", 23, 4), ("Insanity", 24, 4), ("Magic Missiles", 25, 5), ("Missile Shield", 26, 2), ("Razor Cloak", 27, 3), ("Shrill Sound", 28, 2),
    ("Slow", 29, 1), ("Sonic Boom", 30, 2), ("Web", 31, 3), ("Armorplate", 32, 3), ("Chameleon", 33, 3), ("Cure Paralysis", 34, 1), ("Cure Poison", 35, 2),
    ("Fireball", 36, 0), ("Freeze Flesh", 37, 1), ("Hypnotic Lure", 38, 0), ("Knock Knock", 39, 3), ("Magic Screen", 40, 5), ("Mindread", 41, 4), ("Noxious Fumes", 42, 2),
    ("Psionic Fire", 43, 0), ("Rest All", 44, 1), ("Shadow Hound", 45, 2), ("Silence", 46, 2), ("Whipping Rocks", 47, 3), ("Acid Bomb", 48, 1), ("Armormelt", 49, 3),
    ("Crush", 50, 3), ("Cure Disease", 51, 1), ("Ego Whip", 52, 4), ("Element Shield", 53, 3), ("Eye for an Eye", 54, 5), ("Fire Bomb", 55, 0), ("Haste", 56, 0),
    ("Iceball", 57, 1), ("Remove Curse", 58, 5), ("Soul Shield", 59, 5), ("Summon Elemental", 60, 5), ("Superman", 61, 1), ("Ring of Fire", 62, 0), ("Whirlwind", 63, 2),
    ("X-Ray", 64, 4), ("Body of Stone", 65, 3), ("Dehydrate", 66, 1), ("Freeze All", 67, 1), ("Heal All", 68, 5), ("Hex", 69, 4), ("Instant Death", 70, 5),
    ("Psionic Blast", 71, 4), ("Purify Air", 72, 2), ("Return to Portal", 73, 2), ("Sane Mind", 74, 4), ("Set Portal", 75, 2), ("Toxic Cloud", 76, 2), ("Banish", 77, 5),
    ("Blizzard", 78, 1), ("Boiling Blood", 79, 0), ("Draining Cloud", 80, 5), ("Firestorm", 81, 0), ("Lifesteal", 82, 5), ("Lightning", 83, 0), ("Might to Magic", 84, 5),
    ("Pandemonium", 85, 2), ("Prismic Ray", 86, 0), ("Quicksand", 87, 3), ("Resurrection", 88, 5), ("Turncoat", 89, 4), ("Asphyxiation", 90, 2), ("Cerebral Hemorrhage", 91, 4),
    ("Concussion", 92, 4), ("Death Cloud", 93, 2), ("Death Wish", 94, 5), ("Earthquake", 95, 3), ("Falling Stars", 96, 3), ("Mind Flay", 97, 4), ("Nuclear Blast", 98, 0),
    ("Prismic Chaos", 99, 0), ("Restoration", 100, 5), ("Tsunami", 101, 1), ("Restore Health", 114, 3), ("Restore Magic", 115, 5), ("Smelling Salts", 116, 2), ("Rout", 117, 4),
    ("Boiling Blood Explosion", 118, 0), ("Special Attack Cone", 119, 1), ("Renewal", 120, 5), ("Dagger Scatter", 121, 3), ("Poison Darts", 122, 1), ("Alarm", 123, 2), ("Philosopher's Bane", 124, 3),
    ("Vampiric Vortex", 125, 1), ("Heatwave", 126, 2), ("Anti-Magic", 127, 5), ("Death Curse", 128, 4), ("Dispel Undead", 129, 5), ("Booze", 130, 5), ("Rocket Blast", 131, 0),
];

fn item_name(id: usize) -> Option<&'static str> {
    crate::packed_text!("fmt/data/wizardry8_items.txt").lines().nth(id)
}

fn int(d: &[u8], at: usize) -> i32 {
    u32_at(d, at).map_or(0, |v| v as i32)
}

/// Where the party's record and the eight characters' start.
struct Places {
    party: usize,
    items: usize,
    people: [usize; 8],
}

fn places(d: &[u8]) -> Option<Places> {
    MAGIC.iter().any(|m| d.starts_with(m)).then_some(())?;
    let segments = u32_at(d, 10)?;
    (segments <= MOST_SEGMENTS).then_some(())?;
    let mut at = 14usize;
    for _ in 0..segments {
        let size = u32_at(d, at + 6)?;
        if d.get(at..at + 4)? != b"GSTA" {
            at = (at + 10).checked_add(size).filter(|&a| a < d.len())?;
            continue;
        }
        let party = at + 14;
        let len = u32_at(d, at + 10)?;
        let end = (at + 10).checked_add(size).filter(|&e| e <= d.len())?;
        (len >= ITEM_COUNT + 4 && len <= size).then_some(())?;
        let mut people = [0; 8];
        for (i, p) in people.iter_mut().enumerate() {
            *p = party + len + 4 + i * (SIZE + 4);
            (u32_at(d, *p - 4)? == SIZE && *p + SIZE <= end).then_some(())?;
        }
        let items = u32_at(d, party + ITEM_COUNT).filter(|&n| n <= MOST_ITEMS)?;
        return Some(Places { party, items, people });
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    places(d).is_some()
}

fn name(d: &[u8], person: usize) -> String {
    let units = d[person + NICKNAME.start..person + NICKNAME.end].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0);
    char::decode_utf16(units).map(|c| c.unwrap_or('?')).collect()
}

fn knows(d: &[u8], person: usize, spell: usize) -> bool {
    int(d, person + SPELLS + spell * 4) == 1
}

/// Spells are offered to a character who knows some, and whose counts agree with them.
fn casts(d: &[u8], person: usize) -> bool {
    let known = |realm: usize| SPELL_NAMES.iter().filter(|s| s.2 == realm && knows(d, person, s.1)).count() as i32;
    d.starts_with(MAGIC[0]) && SPELL_NAMES.iter().any(|s| knows(d, person, s.1)) && (0..6).all(|r| int(d, person + KNOWN + r * 4) == known(r))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = places(d).ok_or("this save could not be read")?;
    // Behind the save, for every spell of every character: whether it is known.
    let mut buf = d.to_vec();
    for p in at.people {
        buf.extend(SPELL_NAMES.iter().map(|s| u8::from(knows(d, p, s.1))));
    }
    let mut b = Builder::new(&buf);
    let gold = i64::from(int(d, at.party + GOLD));
    b.ranged(&["Party", "Gold"], at.party + GOLD, Kind::I32, 0, MOST_GOLD.max(gold));
    let mut used = Map::new();
    for (n, &p) in at.people.iter().enumerate() {
        if d[p + IN_PARTY] == 0 {
            continue;
        }
        let who = unique_key(&used, &name(d, p));
        used.insert(who.clone(), Value::Null);
        for (label, field, names) in [("Profession", PROFESSION, &PROFESSIONS[..]), ("Race", RACE, &RACES[..])] {
            b.info(&["Characters", &who, label], names.get(int(d, p + field) as usize).copied().unwrap_or("?"));
        }
        b.info(&["Characters", &who, "Level"], int(d, p + LEVEL));
        let (xp, next) = (i64::from(int(d, p + XP)), i64::from(int(d, p + NEXT_XP)));
        if (0..=next).contains(&xp) {
            b.ranged(&["Characters", &who, "Experience"], p + XP, Kind::I32, 0, next);
        }
        for (label, field) in [("Health", HEALTH), ("Stamina", STAMINA)] {
            let (most, now) = (i64::from(int(d, p + field)), i64::from(int(d, p + field + 4)));
            // The dead have to be raised in the game.
            if now > 0 && most > 0 {
                b.ranged(&["Characters", &who, label], p + field + 4, Kind::I32, 1, most.max(now));
            }
        }
        for (i, label) in ATTRIBUTE_NAMES.iter().enumerate() {
            let field = p + ATTRIBUTES + i * ATTRIBUTE;
            b.ranged(&["Characters", &who, label], field, Kind::I32, 1, MOST.max(int(d, field).into()));
        }
        for (i, label) in SKILL_NAMES.iter().enumerate() {
            let field = p + SKILLS + i * SKILL;
            b.ranged(&["Skills", &format!("{who}: {label}")], field, Kind::I32, 0, MOST.max(int(d, field).into()));
        }
        if casts(d, p) {
            for (i, (label, ..)) in SPELL_NAMES.iter().enumerate() {
                b.tick(&["Spells", &format!("{who}: {label}"), "Known"], d.len() + n * SPELL_NAMES.len() + i, Kind::U8, 0);
            }
        }
    }
    let mut used = Map::new();
    for i in 0..at.items {
        let item = at.party + ITEMS + i * ITEM;
        let id = int(d, item);
        let label = usize::try_from(id).ok().and_then(item_name).map_or_else(|| format!("Item {id}"), str::to_string);
        let label = unique_key(&used, &label);
        used.insert(label.clone(), Value::Null);
        b.info(&["Items", &label, "Count"], d[item + 4].max(1));
        b.info(&["Items", &label, "Charges"], d[item + 5]);
        if d[item + 6] < 2 {
            b.tick(&["Items", &label, "Identified"], item + 6, Kind::U8, 0);
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

/// The save with the new values: what equipment adds stays the same, and learnt spells are counted.
fn put(d: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = new[..d.len()].to_vec();
    let Some(at) = places(d) else { return out };
    let mut set = |at: usize, v: i32| out[at..at + 4].copy_from_slice(&v.to_le_bytes());
    for (n, p) in at.people.into_iter().enumerate() {
        let attributes = (0..7).map(|i| ATTRIBUTES + i * ATTRIBUTE);
        for field in attributes.chain((0..41).map(|i| SKILLS + i * SKILL)) {
            let (before, now) = (int(d, p + field), int(new, p + field));
            if before != now {
                let gear = int(d, p + field + 4).saturating_sub(before);
                set(p + field + 4, now.saturating_add(gear).clamp(0, MOST_WITH_GEAR));
            }
        }
        let known = &new[d.len() + n * SPELL_NAMES.len()..][..SPELL_NAMES.len()];
        let mut counts = [0; 6];
        let mut changed = false;
        for (&(_, spell, realm), &tick) in SPELL_NAMES.iter().zip(known) {
            counts[realm] += i32::from(tick == 1);
            if knows(d, p, spell) != (tick == 1) {
                set(p + SPELLS + spell * 4, i32::from(tick == 1));
                changed = true;
            }
        }
        if changed {
            counts.iter().enumerate().for_each(|(r, &c)| set(p + KNOWN + r * 4, c));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"RIFF\xFF\0\0\0\0\0".to_vec();
        d.extend(2u32.to_le_bytes());
        d.extend(b"LVLS\xFF\0\x03\0\0\0abc");
        let mut party = vec![0; 0x49C1];
        party[GOLD..GOLD + 4].copy_from_slice(&538u32.to_le_bytes());
        party[ITEM_COUNT] = 2;
        party[ITEMS] = 6;
        party[ITEMS + ITEM..][..5].copy_from_slice(&[0x7D, 0, 0, 0, 20]);
        let mut body = [&(party.len() as u32).to_le_bytes()[..], &party].concat();
        for i in 0..8 {
            let mut c = vec![0; SIZE];
            if i == 2 {
                c[IN_PARTY] = 1;
                c[5] = b'V';
                c[7] = b'i';
                for (at, v) in [(PROFESSION, 2), (LEVEL, 3), (XP, 1500), (NEXT_XP, 3000), (HEALTH, 40), (HEALTH + 4, 12), (ATTRIBUTES, 60), (ATTRIBUTES + 4, 65), (SKILLS, 30), (SKILLS + 4, 40), (SPELLS + 2 * 4, 1), (KNOWN + 5 * 4, 1)] {
                    c[at..at + 4].copy_from_slice(&(v as i32).to_le_bytes());
                }
            }
            body.extend((SIZE as u32).to_le_bytes());
            body.extend(c);
        }
        d.extend(b"GSTA\xFF\0");
        d.extend((body.len() as u32).to_le_bytes());
        d.extend(body);
        d.extend(b"tail");
        d
    }

    #[test]
    fn a_party_reads_and_writes() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let at = |p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
        assert_eq!(at("/Party/Gold"), 538);
        assert_eq!(at("/Characters/Vi/Profession"), "Valkyrie");
        assert_eq!(at("/Spells/Vi: Bless/Known"), true);
        assert_eq!(at("/Items/Bundle of Arrows/Count"), 20);
        assert!(doc.set("/Characters/Vi/Experience", 3001.into()).is_err());
        doc.set("/Characters/Vi/Strength", 100.into()).unwrap();
        doc.set("/Skills/Vi: Sword", 100.into()).unwrap();
        doc.set("/Spells/Vi: Heal Wounds/Known", true.into()).unwrap();
        doc.set("/Items/Bundle of Arrows/Identified", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let p = places(&out).unwrap().people[2];
        assert_eq!([int(&out, p + ATTRIBUTES), int(&out, p + ATTRIBUTES + 4)], [100, 105]);
        assert_eq!([int(&out, p + SKILLS), int(&out, p + SKILLS + 4)], [100, 110]);
        assert_eq!(int(&out, p + KNOWN + 5 * 4), 2);
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = sample();
        for i in (0..d.len()).step_by(97) {
            assert!(parse(&d[..i]).is_err() || i + 4 >= d.len());
            let mut bad = d.clone();
            bad[i] ^= 0xFF;
            let _ = parse(&bad);
        }
        for i in 0..60 {
            let mut bad = d.clone();
            bad[i] ^= 0xFF;
            let _ = parse(&bad);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
