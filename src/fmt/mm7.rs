//! Might and Magic VI, VII and VIII saves (`.mm6`, `.mm7`, `.dod`).
//!
//! The file is a "LOD" archive: `LOD\0`, a version text (VIII writes `MMVII` too), one folder
//! entry and the entries of the files in it (name, offset, size). `party.bin` is the party as
//! the game keeps it in memory, not packed and with no checksum, so numbers are changed in place.
//! Its size tells the games apart.
//!
//! Layout and names of VII from OpenEnroth, read as facts (see THIRD_PARTY_NOTICES.md).

use super::bytes::size_at;
use super::fields::{open_to, Builder, Checksum, Kind, OPEN};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "Might and Magic VII save";
pub const KIND_VI: &str = "Might and Magic VI save";
pub const KIND_VIII: &str = "Might and Magic VIII save";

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

/// Eleven for each school, as in VII. VIII adds four for each of three peoples.
const SPELLS_VI: [&str; 99] = [
    "Torch Light", "Flame Arrow", "Protection from Fire", "Fire Bolt", "Haste", "Fireball", "Ring of Fire", "Fire Blast", "Meteor Shower", "Inferno", "Incinerate",
    "Wizard Eye", "Static Charge", "Protection from Electricity", "Sparks", "Feather Fall", "Shield", "Lightning Bolt", "Jump", "Implosion", "Fly", "Starburst",
    "Awaken", "Cold Beam", "Protection from Cold", "Poison Spray", "Water Walk", "Ice Bolt", "Enchant Item", "Acid Burst", "Town Portal", "Ice Blast", "Lloyd's Beacon",
    "Stun", "Magic Arrow", "Protection from Magic", "Deadly Swarm", "Stone Skin", "Blades", "Stone to Flesh", "Rock Blast", "Turn to Stone", "Death Blossom", "Mass Distortion",
    "Spirit Arrow", "Bless", "Healing Touch", "Lucky Day", "Remove Curse", "Guardian Angel", "Heroism", "Turn Undead", "Raise Dead", "Shared Life", "Resurrection",
    "Meditation", "Remove Fear", "Mind Blast", "Precision", "Cure Paralysis", "Charm", "Mass Fear", "Feeblemind", "Cure Insanity", "Psychic Shock", "Telekinesis",
    "Cure Weakness", "First Aid", "Protection from Poison", "Harm", "Cure Wounds", "Cure Poison", "Speed", "Cure Disease", "Power", "Flying Fist", "Power Cure",
    "Create Food", "Golden Touch", "Dispel Magic", "Slow", "Destroy Undead", "Day of the Gods", "Prismatic Light", "Hour of Power", "Paralyze", "Sun Ray", "Divine Intervention",
    "Reanimate", "Toxic Cloud", "Mass Curse", "Shrapmetal", "Shrinking Ray", "Day of Protection", "Finger of Death", "Moon Ray", "Dragon Breath", "Armageddon", "Dark Containment",
];

const SPELLS_VIII: [(&str, [&str; 4]); 3] = [
    ("Dark Elf", ["Glamour", "Traveler's Boon", "Blind", "Darkfire Bolt"]),
    ("Vampire", ["Lifedrain", "Levitate", "Charm", "Mistform"]),
    ("Dragon", ["Fear", "Flame Blast", "Flight", "Wing Buffet"]),
];

const CLASSES_VI: [&str; 18] = [
    "Knight", "Cavalier", "Champion", "Cleric", "Priest", "High Priest", "Sorcerer", "Wizard", "Archmage", "Paladin", "Crusader", "Hero", "Archer", "Battle Mage", "Warrior Mage",
    "Druid", "Great Druid", "Arch Druid",
];

const CLASSES_VIII: [&str; 16] = [
    "Necromancer", "Lich", "Cleric", "Priest of the Sun", "Knight", "Champion", "Troll", "War Troll", "Minotaur", "Minotaur Lord", "Dark Elf", "Patriarch", "Vampire", "Nosferatu",
    "Dragon", "Great Wyrm",
];

const SKILLS_VI: [&str; 31] = [
    "Staff", "Sword", "Dagger", "Axe", "Spear", "Bow", "Mace", "Blaster", "Shield", "Leather", "Chain", "Plate", "Fire Magic", "Air Magic", "Water Magic", "Earth Magic", "Spirit Magic",
    "Mind Magic", "Body Magic", "Light Magic", "Dark Magic", "Identify Item", "Merchant", "Repair Item", "Bodybuilding", "Meditation", "Perception", "Diplomacy", "", "Disarm Trap",
    "Learning",
];

const SKILLS_VIII: [&str; 39] = [
    "Staff", "Sword", "Dagger", "Axe", "Spear", "Bow", "Mace", "", "Shield", "Leather", "Chain", "Plate", "Fire Magic", "Air Magic", "Water Magic", "Earth Magic", "Spirit Magic",
    "Mind Magic", "Body Magic", "Light Magic", "Dark Magic", "Dark Elf Ability", "Vampire Ability", "Dragon Ability", "Identify Item", "Merchant", "Repair Item", "Bodybuilding", "Meditation",
    "Perception", "Regeneration", "Disarm Trap", "Dodging", "Unarmed", "Identify Monster", "Armsmaster", "", "Alchemy", "Learning",
];

/// Where a school's list differs from VII (counted from 0).
const RENAMED_VIII: [(usize, &str); 5] = [(55, "Telepathy"), (56, "Remove Fear"), (58, "Mind Blast"), (81, "Summon Wisp"), (95, "Dark Grasp")];

/// Base values the game keeps next to their bonuses, so four bytes apart.
pub(super) const ATTRIBUTES: [&str; 7] = ["Might", "Intellect", "Personality", "Endurance", "Speed", "Accuracy", "Luck"];

type Row = (&'static str, usize, Kind, i64, i64);

/// Where one of the games keeps things in `party.bin`, and in one character.
struct Game {
    kind: &'static str,
    marker: &'static [u8],
    size: usize,
    party: &'static [Row],
    alignment: Option<usize>,
    /// First character, bytes for each, how many.
    first: usize,
    each: usize,
    count: usize,
    /// VIII keeps everybody who can join; these are the places of the five who travel along.
    travelling: Option<usize>,
    name: (usize, usize),
    class: usize,
    classes: &'static [&'static str],
    attributes: usize,
    row: &'static [Row],
    skills: (usize, &'static [&'static str]),
    spells: (usize, &'static [&'static str; 99]),
}

const GAMES: [Game; 3] = [
    Game {
        kind: KIND_VI,
        marker: b"LOD\0MMVI\0",
        size: 0xFCD0,
        party: &[
            ("Gold", 0xE0, Kind::U32, 0, OPEN),
            ("Gold in the bank", 0xE4, Kind::U32, 0, OPEN),
            ("Food", 0xBC, Kind::U32, 0, OPEN),
            ("Bounties collected", 0xF4, Kind::U32, 0, OPEN),
            ("Prison terms", 0xF0, Kind::I32, 0, OPEN),
            ("Deaths", 0xE8, Kind::U32, 0, OPEN),
        ],
        alignment: None,
        first: 0x2C4,
        each: 0x161C,
        count: 4,
        travelling: None,
        name: (1, 16),
        class: 0x12,
        classes: &CLASSES_VI,
        attributes: 0x14,
        row: &[
            ("Level", 0x32, Kind::U16, 1, OPEN),
            ("Experience", 0x1420, Kind::U64, 0, OPEN),
            ("Skill points", 0x1410, Kind::U32, 0, OPEN),
            ("Health", 0x1414, Kind::I32, -9_999, OPEN),
            ("Spell points", 0x1418, Kind::I32, 0, OPEN),
            ("Fire resistance", 0x1254, Kind::U16, 0, open_to(64_999)),
            ("Cold resistance", 0x1258, Kind::U16, 0, open_to(64_999)),
            ("Electricity resistance", 0x125C, Kind::U16, 0, open_to(64_999)),
            ("Poison resistance", 0x1260, Kind::U16, 0, open_to(64_999)),
            ("Magic resistance", 0x1264, Kind::U16, 0, open_to(64_999)),
        ],
        skills: (0x60, &SKILLS_VI),
        spells: (0xBF, &SPELLS_VI),
    },
    Game {
        kind: KIND,
        marker: b"LOD\0MMVII\0",
        size: 0x16238,
        party: &[
            ("Gold", 0x734, Kind::U32, 0, OPEN),
            ("Gold in the bank", 0x738, Kind::U32, 0, OPEN),
            ("Food", 0x728, Kind::U32, 0, OPEN),
            ("Fine", 0x16228, Kind::I32, 0, OPEN),
            ("Arcomage wins", 0x874, Kind::I32, 0, OPEN),
            ("Arcomage losses", 0x878, Kind::I32, 0, OPEN),
            ("Bounties collected", 0x748, Kind::U32, 0, OPEN),
            ("Prison terms", 0x744, Kind::I32, 0, OPEN),
            ("Deaths", 0x73C, Kind::U32, 0, OPEN),
        ],
        alignment: Some(0x888),
        first: 0x9CC,
        each: 0x1B3C,
        count: 4,
        travelling: None,
        name: (0xA8, 16),
        class: 0xB9,
        classes: &CLASSES,
        attributes: 0xBC,
        row: &[
            ("Level", 0xDA, Kind::U16, 1, OPEN),
            ("Experience", 0xA0, Kind::U64, 0, OPEN),
            ("Skill points", 0x1938, Kind::U32, 0, OPEN),
            ("Health", 0x193C, Kind::I32, -9_999, OPEN),
            ("Spell points", 0x1940, Kind::I32, 0, OPEN),
            ("Fire resistance", 0x1774, Kind::U16, 0, open_to(64_999)),
            ("Air resistance", 0x1776, Kind::U16, 0, open_to(64_999)),
            ("Water resistance", 0x1778, Kind::U16, 0, open_to(64_999)),
            ("Earth resistance", 0x177A, Kind::U16, 0, open_to(64_999)),
            ("Mind resistance", 0x1782, Kind::U16, 0, open_to(64_999)),
            ("Body resistance", 0x1784, Kind::U16, 0, open_to(64_999)),
        ],
        skills: (0x108, &SKILLS),
        spells: (0x192, &SPELLS),
    },
    Game {
        kind: KIND_VIII,
        marker: b"LOD\0MMVII\0",
        size: 0x92074,
        party: &[
            ("Gold", 0x744, Kind::U32, 0, OPEN),
            ("Gold in the bank", 0x748, Kind::U32, 0, OPEN),
            ("Food", 0x738, Kind::U32, 0, OPEN),
            ("Bounties collected", 0x758, Kind::U32, 0, OPEN),
            ("Prison terms", 0x754, Kind::I32, 0, OPEN),
            ("Deaths", 0x74C, Kind::U32, 0, OPEN),
        ],
        alignment: None,
        first: 0x9EC,
        each: 0x1D28,
        count: 50,
        travelling: Some(0x5BBBC),
        name: (0xA8, 32),
        class: 0x352,
        classes: &CLASSES_VIII,
        attributes: 0x354,
        row: &[
            ("Level", 0x372, Kind::U16, 1, OPEN),
            ("Experience", 0xA0, Kind::U64, 0, OPEN),
            ("Skill points", 0x1BF4, Kind::U32, 0, OPEN),
            ("Health", 0x1BF8, Kind::I32, -9_999, OPEN),
            ("Spell points", 0x1BFC, Kind::I32, 0, OPEN),
            ("Fire resistance", 0x1A08, Kind::U16, 0, open_to(64_999)),
            ("Air resistance", 0x1A0A, Kind::U16, 0, open_to(64_999)),
            ("Water resistance", 0x1A0C, Kind::U16, 0, open_to(64_999)),
            ("Earth resistance", 0x1A0E, Kind::U16, 0, open_to(64_999)),
            ("Mind resistance", 0x1A16, Kind::U16, 0, open_to(64_999)),
            ("Body resistance", 0x1A18, Kind::U16, 0, open_to(64_999)),
        ],
        skills: (0x378, &SKILLS_VIII),
        spells: (0x406, &SPELLS),
    },
];

/// Which game it is, and where `party.bin` starts.
fn party(d: &[u8]) -> Option<(&'static Game, usize)> {
    if !d.starts_with(b"LOD\0MMVI") {
        return None;
    }
    let folder = size_at(d, 0x110)?;
    let count = u16::from_le_bytes(d.get(0x11C..0x11E)?.try_into().ok()?) as usize;
    let list = d.get(folder..folder.checked_add(count * 32)?)?;
    let entry = list.chunks_exact(32).find(|e| e[..10].eq_ignore_ascii_case(b"party.bin\0"))?;
    let at = folder.checked_add(size_at(entry, 16)?)?;
    let size = size_at(entry, 20)?;
    let game = GAMES.iter().find(|g| g.size == size && d.starts_with(g.marker))?;
    (at.checked_add(size)? <= d.len()).then_some((game, at))
}

pub fn looks(d: &[u8]) -> bool {
    party(d).is_some()
}

/// The characters to show: everybody, or in VIII the ones who travel along.
fn characters(d: &[u8], g: &Game, p: usize) -> Vec<usize> {
    let at = |i: usize| p + g.first + i * g.each;
    match g.travelling {
        None => (0..g.count).map(at).collect(),
        Some(list) => (0..5).filter_map(|i| size_at(d, p + list + 4 * i)).filter(|&i| i < g.count).map(at).collect(),
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (g, p) = party(d)?;
    let mut b = Builder::new(d);
    for &(label, off, kind, lo, hi) in g.party {
        b.ranged(&["Party", label], p + off, kind, lo, hi);
    }
    if let Some(off) = g.alignment {
        b.named(&["Party", "Alignment"], p + off, Kind::U32, &["Path of Light", "Neutral", "Path of Dark"]);
    }

    let mut names: Map<String, Value> = Map::new();
    for c in characters(d, g, p) {
        let name = d[c + g.name.0..c + g.name.0 + g.name.1].split(|&b| b == 0).next().unwrap_or(&[]);
        let name = super::bethesda::legacy_text(name);
        let name = if name.trim().is_empty() { "?" } else { name.trim() };
        let who = unique_key(&names, name);
        names.insert(who.clone(), Value::Null);
        let at = ["Characters", &who];
        b.info(&[at[0], at[1], "Name"], who.as_str());
        b.named(&[at[0], at[1], "Class"], c + g.class, Kind::U8, g.classes);
        for &(label, off, kind, lo, hi) in g.row {
            // A lich in VIII resists mind and body with 65,000, which the game shows as immune.
            if label.ends_with("resistance") && d.get(c + off..c + off + 2).is_some_and(|v| u16::from_le_bytes([v[0], v[1]]) >= 65_000) {
                b.info(&[at[0], at[1], label], crate::i18n::tx("Immune"));
                continue;
            }
            b.ranged(&[at[0], at[1], label], c + off, kind, lo, hi);
        }
        for (i, label) in ATTRIBUTES.into_iter().enumerate() {
            b.ranged(&[at[0], at[1], label], c + g.attributes + 4 * i, Kind::U16, 0, OPEN);
        }
        // VI keeps a skill in one byte and has no grandmasters.
        let one_byte = g.kind == KIND_VI;
        let ranks: Vec<(String, u64)> = [("Normal", 0), ("Expert", 1), ("Master", 2), ("Grandmaster", 4)].map(|(n, v)| (n.to_string(), v)).to_vec();
        for (i, skill) in g.skills.1.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
            let key = format!("{who}: {skill}");
            b.info(&["Skills", &key, "Name"], key.as_str());
            let (at, kind, bits, ranks) = if one_byte { (c + g.skills.0 + i, Kind::U8, 2, &ranks[..3]) } else { (c + g.skills.0 + 2 * i, Kind::U16, 3, &ranks[..]) };
            b.bits(&["Skills", &key, "Level"], at, kind, 0, 6, 0, 0, 60);
            b.pick_bits(&["Skills", &key, "Rank"], at, kind, 6, bits, ranks);
        }
        let mut spell = |school: &str, name: &str, i: usize| {
            let key = format!("{who}: {school} \u{2013} {name}");
            b.info(&["Spells", &key, "Name"], key.as_str());
            b.field(&["Spells", &key, "Learned"], c + g.spells.0 + i, Kind::B8);
        };
        let eight = g.kind == KIND_VIII;
        for (i, name) in g.spells.1.iter().enumerate() {
            let renamed = RENAMED_VIII.iter().find(|(n, _)| eight && *n == i);
            spell(SCHOOLS[i / 11], renamed.map_or(*name, |(_, n)| n), i);
        }
        if eight {
            for (n, (people, list)) in SPELLS_VIII.iter().enumerate() {
                for (i, name) in list.iter().enumerate() {
                    spell(people, name, 99 + 11 * n + i);
                }
            }
        }
    }
    Some(b.finish(g.kind, Checksum::None))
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
        d.extend(entry("party.bin", 68, GAMES[1].size as u32, 0));
        d.extend([1, 2, 3, 4]);
        let at = d.len();
        d.resize(at + GAMES[1].size + 5, 0);
        d[at + 0x734..at + 0x738].copy_from_slice(&200u32.to_le_bytes());
        for i in 0..4 {
            let c = at + GAMES[1].first + i * GAMES[1].each;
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
        let at = party(&d).unwrap().1;
        let serena = at + GAMES[1].first + GAMES[1].each;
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
