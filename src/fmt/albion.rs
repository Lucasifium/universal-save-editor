//! Albion (`SAVES/SAVE.001`): every companion's gold, rations, attributes, skills, spells and backpack.
//! Layout, item and spell names as worked out by the ualbion project.

use std::sync::OnceLock;

use super::fields::{unique, Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Albion save";
/// Behind the name of the save.
const MAGIC: u32 = 0x2505_1971;
/// 135 is the demo's, 138 the finished game's.
const VERSIONS: std::ops::RangeInclusive<u32> = 135..=138;
/// Where the lists of map changes start, from the end of the version number.
const CHANGES: usize = 0x9478;
/// The people who can join, then the other people of the game, each in groups of a hundred.
const PARTY: u16 = 17;
const LIBRARY: &[u8] = b"XLD0I\0";
const SHEET: usize = 940;
const PEOPLE: usize = 10;
const NAME: usize = 0x112;
const SPELLS: usize = 0xF2;
const SLOTS: usize = 742;
const SLOT: usize = 6;
const WORN: usize = 9;
const BACKPACK: usize = 24;
const STACK_MOST: i64 = 99;
/// The most gold (in whole pieces) and rations a companion can carry.
const GOLD_MOST: i64 = 3276;
const RATIONS_MOST: i64 = 32_767;
const XP_MOST: i64 = 9_999_999;

const ATTRIBUTES: [(&str, usize); 8] = [
    ("Strength", 0x2A), ("Intelligence", 0x32), ("Dexterity", 0x3A), ("Speed", 0x42), ("Stamina", 0x4A), ("Luck", 0x52), ("Magic resistance", 0x5A),
    ("Magic talent", 0x62),
];
const SKILLS: [(&str, usize); 4] = [("Close combat", 0x7A), ("Ranged combat", 0x82), ("Critical hit", 0x8A), ("Lock picking", 0x92)];
/// The four schools of magic; the first spell of each is the second bit.
const SCHOOLS: [&[&str]; 4] = [
    &[
        "Thorn Snare", "", "", "Hurry", "View of Life", "Frost Splinter", "Frost Crystal", "Frost Avalanche", "Light Healing", "Blinding Spark",
        "Blinding Ray", "Blinding Storm", "Sleep Spores", "Thorn Trap", "Remove Trap", "Heal Paralysis", "Heal Intoxication", "Heal Blindness",
        "Heal Poisoning", "Fungification", "Light",
    ],
    &["Regeneration", "Map View", "Lifebringer", "Teleporter", "Healing", "Quick Withdrawal", "Levitation", "", "Goddess' Wrath", "Irritation", "Recuperation"],
    &["Berserk", "Banish Demon", "Banish Demons", "Demon Exodus", "Small Fireball", "Magic Shield", "Healing", "Boasting", "Shock", "Panic"],
    &[
        "Fireball", "Lightning Strike", "Fire Rain", "Thunderbolt", "Fire Hail", "Thunderstorm", "Lightning Trap", "Big Lightning Trap", "Lightning Mine",
        "Big Lightning Mine", "Steal Life", "Steal Magic", "Personal Protection", "Kamulos' Gaze", "Remove Trap",
    ],
];

fn items() -> &'static Choices {
    static ALL: OnceLock<Choices> = OnceLock::new();
    ALL.get_or_init(|| {
        let named = crate::packed_text!("fmt/data/albion_items.txt").lines().filter_map(|l| l.split_once('\t')).filter_map(|(id, n)| Some((n.to_string(), id.parse().ok()?)));
        Choices::new(&std::iter::once(("Empty".to_string(), 0)).chain(named).collect::<Vec<_>>())
    })
}

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?)))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

struct Save {
    header: usize,
    /// Each companion's name and where the record starts.
    people: Vec<(String, usize)>,
}

fn read(d: &[u8]) -> Option<Save> {
    let magic = 4 + u16_at(d, 0)?;
    if u32_at(d, magic)? != MAGIC || !VERSIONS.contains(&u32_at(d, magic + 4)?) {
        return None;
    }
    let header = magic + 8;
    let mut at = header + CHANGES;
    for _ in 0..3 {
        at = at.checked_add(4 + u32_at(d, at)? as usize)?;
    }
    if u16_at(d, at + 4)? != usize::from(PARTY) || d.get(at + 8..at + 8 + LIBRARY.len())? != LIBRARY {
        return None;
    }
    let lengths = at + 8 + LIBRARY.len() + 2;
    let count = u16_at(d, lengths - 2)?;
    let mut from = lengths + 4 * count;
    let mut people = Vec::new();
    for i in 0..count.min(PEOPLE) {
        let len = u32_at(d, lengths + 4 * i)? as usize;
        let sheet = d.get(from..from.checked_add(len)?)?;
        if len == SHEET {
            let name: String = sheet[NAME..NAME + 16].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
            if !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphabetic() || c == b' ') && people.iter().all(|(n, _)| *n != name) {
                people.push((name, from));
            }
        }
        from += len;
    }
    (!people.is_empty()).then_some(Save { header, people })
}

pub fn looks(d: &[u8]) -> bool {
    read(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Save { header, people } = read(d).ok_or("This is not an Albion save.")?;
    let num = |at: usize| u16_at(d, at).unwrap_or(0) as i64;
    let mut b = Builder::new(d);
    b.info(&["Game", "Save name"], d[4..header - 8].iter().map(|c| char::from(*c)).collect::<String>());
    b.info(&["Game", "Day"], num(header + 4) + 1);
    let party: Vec<String> = (0..6)
        .filter_map(|i| (d[header + 0x196 + 2 * i] as usize).checked_sub(1))
        .filter_map(|id| people.iter().find(|(_, at)| usize::from(d[at + 0x0B]) == id + 1).map(|(n, _)| n.clone()))
        .collect();
    b.info(&["Game", "Party"], party.join(", "));
    for (name, at) in &people {
        let (name, at) = (name.as_str(), *at);
        let row = |c: &'static str| ["Companions", name, c];
        b.ranged(&row("Level"), at + 0x05, Kind::U8, 1, 99);
        b.ranged(&row("Experience"), at + 0xEE, Kind::I32, 0, XP_MOST);
        b.field(&row("Training points"), at + 0x16, Kind::U16);
        b.ranged(&row("Life points"), at + 0xCA, Kind::U16, 0, num(at + 0xCC));
        b.ranged(&row("Spell points"), at + 0xD0, Kind::U16, 0, num(at + 0xD2));
        b.ranged(&row("Gold"), at + 0x18, Kind::TenthsU16, 0, GOLD_MOST);
        b.ranged(&row("Rations"), at + 0x1A, Kind::U16, 0, RATIONS_MOST);
        for (group, list) in [("Attributes", &ATTRIBUTES[..]), ("Skills", &SKILLS[..])] {
            for (label, from) in list {
                // Each has its own highest value.
                let most = num(at + from + 2);
                b.ranged(&[group, name, label], at + from, Kind::U16, 0, most.max(num(at + from)));
                // An exhausted companion gets this back after a rest.
                if num(at + from + 6) != 0 && num(at + from + 6) == num(at + from) {
                    b.mirror(&[group, name, label], at + from + 6);
                }
            }
        }
        for (i, slot) in (0..WORN + BACKPACK).map(|i| (i, at + SLOTS + SLOT * i)) {
            // What is worn also counts in attack and defence, so only the backpack changes.
            if i >= WORN && (d[slot] > 0 || party.iter().any(|p| p == name)) {
                let place = format!("{name}: slot {}", i - WORN + 1);
                b.pick_from(&["Backpack", &place, "Item"], slot + 4, Kind::U16, items());
                // A slot in use keeps something, or the row would be gone from the save.
                b.ranged(&["Backpack", &place, "Amount"], slot, Kind::U8, i64::from(d[slot] > 0), STACK_MOST);
            }
        }
        let mut seen = Vec::new();
        for (school, spells) in SCHOOLS.iter().enumerate().filter(|(i, _)| d[at + 4] & (1 << i) != 0) {
            for (i, spell) in spells.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
                b.tick(&["Spells", &format!("{name}: {}", unique(&mut seen, spell)), "Known"], at + SPELLS + 4 * school, Kind::U32, i as u32 + 1);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(d: &mut [u8], at: usize, v: u16) {
        d[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }

    fn sheet(id: u8, name: &str, school: u8) -> Vec<u8> {
        let mut s = vec![0; SHEET];
        (s[4], s[5], s[0x0B]) = (school, 3, id);
        put(&mut s, 0x18, 1330);
        put(&mut s, 0x1A, 5);
        for (_, at) in ATTRIBUTES.iter().chain(&SKILLS) {
            put(&mut s, *at, 20);
            put(&mut s, at + 2, 70);
        }
        for at in [0xCA, 0xCC, 0xD0, 0xD2] {
            put(&mut s, at, 12);
        }
        s[SPELLS + 4 * school.trailing_zeros() as usize % 16] = 0b10;
        s[NAME..NAME + name.len()].copy_from_slice(name.as_bytes());
        let first = SLOTS + SLOT * WORN;
        s[first] = 2;
        put(&mut s, first + 4, 290);
        s
    }

    fn sample() -> Vec<u8> {
        let mut d = b"\x04\0\0\0Town".to_vec();
        d.extend(MAGIC.to_le_bytes());
        d.extend(138u32.to_le_bytes());
        let header = d.len();
        d.resize(header + CHANGES, 0);
        (d[header + 0x196], d[header + 0x198]) = (1, 4);
        for _ in 0..3 {
            d.extend([2, 0, 0, 0, 0, 0]);
        }
        let people = [sheet(1, "Tom", 0), Vec::new(), sheet(4, "Sira", 1)];
        d.extend(0u32.to_le_bytes());
        d.extend([17, 0, 0, 0]);
        d.extend(LIBRARY);
        d.extend((people.len() as u16).to_le_bytes());
        for p in &people {
            d.extend((p.len() as u32).to_le_bytes());
        }
        d.extend(people.concat());
        d.extend([0; 40]);
        d
    }

    #[test]
    fn companions_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = |p: &str| doc.view.pointer(p).unwrap().clone();
        assert_eq!(v("/Game/Party"), "Tom, Sira");
        assert_eq!(v("/Companions/Tom/Gold").as_f64(), Some(133.0));
        assert_eq!(v("/Backpack/Tom: slot 1/Item"), "Lockpick");
        assert_eq!(v("/Spells/Sira: Thorn Snare/Known"), true);
        assert!(doc.view.pointer("/Spells/Tom: Thorn Snare").is_none());
        doc.set("/Companions/Sira/Gold", serde_json::json!(250.5)).unwrap();
        doc.set("/Attributes/Tom/Strength", 70.into()).unwrap();
        doc.set("/Backpack/Tom: slot 2/Item", "Torch".into()).unwrap();
        doc.set("/Backpack/Tom: slot 2/Amount", 9.into()).unwrap();
        doc.set("/Spells/Sira: Light Healing/Known", true.into()).unwrap();
        assert!(doc.set("/Attributes/Tom/Strength", 71.into()).is_err());
        let new = doc.to_bytes().unwrap();
        let (tom, sira) = (read(&d).unwrap().people[0].1, read(&d).unwrap().people[1].1);
        assert_eq!(new[sira + 0x18..sira + 0x1A], 2505u16.to_le_bytes());
        assert_eq!(new[tom + 0x2A], 70);
        assert_eq!(new[tom + SLOTS + SLOT * 10..tom + SLOTS + SLOT * 11], [9, 0, 0, 0, 101, 0]);
        assert_eq!(new[sira + SPELLS..sira + SPELLS + 2], [2, 2]);
        assert_eq!(new.len(), d.len());
    }

    #[test]
    fn other_files_are_left_alone() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 2000]) && !looks(&d[1..]) && !looks(b""));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("albion", &sample(), 30);
    }
}
