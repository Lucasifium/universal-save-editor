//! Might and Magic VII: For Blood and Honor saves (`.mm7`).
//!
//! The file is a "LOD" archive: `LOD\0`, the version text `MMVII`, one folder entry and the
//! entries of the files in it (name, offset, size). `party.bin` is the party as the game keeps
//! it in memory: 90,680 bytes, not packed and with no checksum, so numbers are changed in place.
//!
//! Layout and names from OpenEnroth, read as facts (see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "Might and Magic VII save";

const PARTY: usize = 0x16238;
const FIRST: usize = 0x9CC;
const CHARACTER: usize = 0x1B3C;

const CLASSES: [&str; 36] = [
    "Knight", "Cavalier", "Champion", "Black Knight", "Thief", "Rogue", "Spy", "Assassin", "Monk", "Initiate", "Master", "Ninja", "Paladin", "Crusader", "Hero", "Villain", "Archer",
    "Warrior Mage", "Master Archer", "Sniper", "Ranger", "Hunter", "Ranger Lord", "Bounty Hunter", "Cleric", "Priest", "Priest of the Sun", "Priest of the Moon", "Druid", "Great Druid",
    "Arch Druid", "Warlock", "Sorcerer", "Wizard", "Archmage", "Lich",
];

/// In the order the save keeps them; the two that Might and Magic VII never uses are "".
const SKILLS: [&str; 37] = [
    "Staff", "Sword", "Dagger", "Axe", "Spear", "Bow", "Mace", "Blaster", "Shield", "Leather", "Chain", "Plate", "Fire Magic", "Air Magic", "Water Magic", "Earth Magic", "Spirit Magic",
    "Mind Magic", "Body Magic", "Light Magic", "Dark Magic", "Identify Item", "Merchant", "Repair Item", "Bodybuilding", "Meditation", "Perception", "", "", "Disarm Trap", "Dodging", "Unarmed",
    "Identify Monster", "Armsmaster", "Stealing", "Alchemy", "Learning",
];

/// Eleven for each school, in the order of `SCHOOLS`.
const SPELLS: [&str; 99] = [
    "Torch Light", "Fire Bolt", "Protection from Fire", "Fire Aura", "Haste", "Fireball", "Fire Spike", "Immolation", "Meteor Shower", "Inferno", "Incinerate",
    "Wizard Eye", "Feather Fall", "Protection from Air", "Sparks", "Jump", "Shield", "Lightning Bolt", "Invisibility", "Implosion", "Fly", "Starburst",
    "Awaken", "Poison Spray", "Protection from Water", "Ice Bolt", "Water Walk", "Recharge Item", "Acid Burst", "Enchant Item", "Town Portal", "Ice Blast", "Lloyd's Beacon",
    "Stun", "Slow", "Protection from Earth", "Deadly Swarm", "Stone Skin", "Blades", "Stone to Flesh", "Rock Blast", "Telekinesis", "Death Blossom", "Mass Distortion",
    "Detect Life", "Bless", "Fate", "Turn Undead", "Remove Curse", "Preservation", "Heroism", "Spirit Lash", "Raise Dead", "Shared Life", "Resurrection",
    "Remove Fear", "Mind Blast", "Protection from Mind", "Telepathy", "Charm", "Cure Paralysis", "Berserk", "Mass Fear", "Cure Insanity", "Psychic Shock", "Enslave",
    "Cure Weakness", "Heal", "Protection from Body", "Harm", "Regeneration", "Cure Poison", "Hammerhands", "Cure Disease", "Protection from Magic", "Flying Fist", "Power Cure",
    "Light Bolt", "Destroy Undead", "Dispel Magic", "Paralyze", "Summon Elemental", "Day of the Gods", "Prismatic Light", "Day of Protection", "Hour of Power", "Sunray", "Divine Intervention",
    "Reanimate", "Toxic Cloud", "Vampiric Weapon", "Shrinking Ray", "Sharpmetal", "Control Undead", "Pain Reflection", "Sacrifice", "Dragon Breath", "Armageddon", "Souldrinker",
];

const SCHOOLS: [&str; 9] = ["Fire", "Air", "Water", "Earth", "Spirit", "Mind", "Body", "Light", "Dark"];

/// (label, offset): base values the game keeps next to their bonuses.
const ATTRIBUTES: [(&str, usize); 7] = [("Might", 0xBC), ("Intellect", 0xC0), ("Personality", 0xC4), ("Endurance", 0xC8), ("Speed", 0xCC), ("Accuracy", 0xD0), ("Luck", 0xD4)];

const RESISTANCES: [(&str, usize); 6] = [("Fire resistance", 0x1774), ("Air resistance", 0x1776), ("Water resistance", 0x1778), ("Earth resistance", 0x177A), ("Mind resistance", 0x1782), ("Body resistance", 0x1784)];

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// Where `party.bin` starts.
fn party(d: &[u8]) -> Option<usize> {
    if !d.starts_with(b"LOD\0MMVII\0") {
        return None;
    }
    let folder = u32_at(d, 0x110)?;
    let count = u16::from_le_bytes(d.get(0x11C..0x11E)?.try_into().ok()?) as usize;
    let list = d.get(folder..folder.checked_add(count * 32)?)?;
    let entry = list.chunks_exact(32).find(|e| e[..10].eq_ignore_ascii_case(b"party.bin\0"))?;
    let at = folder.checked_add(u32_at(entry, 16)?)?;
    (u32_at(entry, 20)? == PARTY && at.checked_add(PARTY)? <= d.len()).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    party(d).is_some()
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let p = party(d)?;
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Gold"], p + 0x734, Kind::U32, 0, 99_999_999);
    b.ranged(&["Party", "Gold in the bank"], p + 0x738, Kind::U32, 0, 99_999_999);
    b.ranged(&["Party", "Food"], p + 0x728, Kind::U32, 0, 9_999);
    b.named(&["Party", "Alignment"], p + 0x888, Kind::U32, &["Path of Light", "Neutral", "Path of Dark"]);
    b.ranged(&["Party", "Fine"], p + 0x16228, Kind::I32, 0, 99_999_999);
    b.ranged(&["Party", "Arcomage wins"], p + 0x874, Kind::I32, 0, 99_999);
    b.ranged(&["Party", "Arcomage losses"], p + 0x878, Kind::I32, 0, 99_999);
    b.ranged(&["Party", "Bounties collected"], p + 0x748, Kind::U32, 0, 99_999_999);
    b.ranged(&["Party", "Prison terms"], p + 0x744, Kind::I32, 0, 9_999);
    b.ranged(&["Party", "Deaths"], p + 0x73C, Kind::U32, 0, 9_999);

    let mut names: Map<String, Value> = Map::new();
    for c in (0..4).map(|i| p + FIRST + i * CHARACTER) {
        let name = d[c + 0xA8..c + 0xB8].split(|&b| b == 0).next().unwrap_or(&[]);
        let name = super::bethesda::legacy_text(name);
        let name = if name.trim().is_empty() { "?" } else { name.trim() };
        let who = unique_key(&names, name);
        names.insert(who.clone(), Value::Null);
        let at = ["Characters", &who];
        b.info(&[at[0], at[1], "Name"], who.as_str());
        b.named(&[at[0], at[1], "Class"], c + 0xB9, Kind::U8, &CLASSES);
        for (label, off, kind, lo, hi) in [
            ("Level", 0xDA, Kind::U16, 1, 999),
            ("Experience", 0xA0, Kind::U64, 0, 4_000_000_000),
            ("Skill points", 0x1938, Kind::U32, 0, 99_999),
            ("Health", 0x193C, Kind::I32, -9_999, 9_999),
            ("Spell points", 0x1940, Kind::I32, 0, 9_999),
        ] {
            b.ranged(&[at[0], at[1], label], c + off, kind, lo, hi);
        }
        for (label, off) in ATTRIBUTES {
            b.ranged(&[at[0], at[1], label], c + off, Kind::U16, 0, 999);
        }
        for (label, off) in RESISTANCES {
            b.ranged(&[at[0], at[1], label], c + off, Kind::I16, 0, 999);
        }
        let ranks: Vec<(String, u64)> = [("Normal", 0), ("Expert", 1), ("Master", 2), ("Grandmaster", 4)].map(|(n, v)| (n.to_string(), v)).to_vec();
        for (i, skill) in SKILLS.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
            let key = format!("{who}: {skill}");
            let at = c + 0x108 + 2 * i;
            b.info(&["Skills", &key, "Name"], key.as_str());
            b.bits(&["Skills", &key, "Level"], at, Kind::U16, 0, 6, 0, 0, 60);
            b.pick_bits(&["Skills", &key, "Rank"], at, Kind::U16, 6, 3, &ranks);
        }
        for (i, spell) in SPELLS.iter().enumerate() {
            let key = format!("{who}: {} \u{2013} {spell}", SCHOOLS[i / 11]);
            b.info(&["Spells", &key, "Name"], key.as_str());
            b.field(&["Spells", &key, "Learned"], c + 0x192 + i, Kind::B8);
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made_up() -> Vec<u8> {
        let mut d = vec![0u8; 0x100];
        d[..10].copy_from_slice(b"LOD\0MMVII\0");
        let entry = |name: &str, at: u32, size: u32, count: u16| {
            let mut e = vec![0u8; 32];
            e[..name.len()].copy_from_slice(name.as_bytes());
            e[16..20].copy_from_slice(&at.to_le_bytes());
            e[20..24].copy_from_slice(&size.to_le_bytes());
            e[28..30].copy_from_slice(&count.to_le_bytes());
            e
        };
        d.extend(entry("chapter", 288, 0, 2));
        d.extend(entry("clock.bin", 64, 4, 0));
        d.extend(entry("party.bin", 68, PARTY as u32, 0));
        d.extend([1, 2, 3, 4]);
        let at = d.len();
        d.resize(at + PARTY + 5, 0);
        d[at + 0x734..at + 0x738].copy_from_slice(&200u32.to_le_bytes());
        for i in 0..4 {
            let c = at + FIRST + i * CHARACTER;
            d[c + 0xA8..c + 0xAE].copy_from_slice(if i == 3 { b"Zoltan" } else { [b"Zoltan", b"Serena", b"Alexis"][i] });
            d[c + 0xDA] = 1;
            // Sword 5, expert.
            d[c + 0x108 + 2] = 0x45;
        }
        d
    }

    #[test]
    fn party_values_change_in_place() {
        let d = made_up();
        let mut doc = crate::fmt::parse_binary(&d).expect("opens");
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Party"]["Gold"], 200);
        assert_eq!(doc.view["Characters"].as_object().unwrap().len(), 4, "two with one name are kept apart");
        assert_eq!(doc.view["Skills"]["Serena: Sword"], serde_json::json!({"Name": "Serena: Sword", "Level": 5, "Rank": "Expert"}));
        doc.set("/Skills/Serena: Sword/Level", 60.into()).unwrap();
        doc.set("/Skills/Serena: Sword/Rank", "Grandmaster".into()).unwrap();
        doc.set("/Characters/Alexis/Class", "Archmage".into()).unwrap();
        doc.set("/Spells/Zoltan: Fire \u{2013} Haste/Learned", true.into()).unwrap();
        doc.set("/Party/Gold", 5000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let at = party(&d).unwrap();
        let serena = at + FIRST + CHARACTER;
        assert_eq!(out[serena + 0x10A..serena + 0x10C], [0x3C, 0x01]);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 6);
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = made_up();
        for cut in [0, 9, 0x11D, 300, d.len() - 6] {
            assert!(parse(&d[..cut]).is_none());
        }
    }

    /// Research: every save in the folder `MM7_SAVES` reads back with the edits.
    #[test]
    #[ignore]
    fn real_saves_round_trip() {
        let Ok(dir) = std::env::var("MM7_SAVES") else { return };
        let mut n = 0;
        for f in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mm7")) {
            let raw = std::fs::read(&f).unwrap();
            let mut doc = parse(&raw).unwrap_or_else(|| panic!("{f:?}"));
            assert_eq!(doc.to_bytes().unwrap(), raw);
            // Each editable number must fit its range on a real save.
            let who = doc.view["Characters"].as_object().unwrap().keys().next().unwrap().clone();
            for k in ["Level", "Class", "Skill points", "Might", "Fire resistance"] {
                assert!(doc.editable.contains_key(&format!("/Characters/{}/{k}", crate::tree::esc(&who))), "{f:?} {k}");
            }
            doc.set("/Party/Gold", 4321.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
            n += 1;
        }
        println!("{n} saves");
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made_up", &made_up(), 30);
    }
}
