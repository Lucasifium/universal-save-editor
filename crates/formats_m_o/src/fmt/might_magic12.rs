//! Might and Magic I (`ROSTER.DTA`) and II (`ROSTER.DAT`): records of one length for every character,
//! and which town each one waits in. Places and item names as described by the ScummVM and
//! WhereAreWe projects.

use std::sync::OnceLock;

use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;

pub const KIND_1: &str = "Might and Magic I roster";
pub const KIND_2: &str = "Might and Magic II roster";
/// The first game: 18 records of 127 bytes, then a town for each.
const LEN_1: usize = 2304;
const RECORD_1: usize = 127;
const PEOPLE_1: usize = 18;
/// The second: 24 characters, then the ones for hire, then the state of the world.
const LEN_2: usize = 8293;
const RECORD_2: usize = 130;
const PEOPLE_2: usize = 24;

const CLASSES_1: [&str; 6] = ["Knight", "Paladin", "Archer", "Cleric", "Sorcerer", "Robber"];
const CLASSES_2: [&str; 8] = ["Knight", "Paladin", "Archer", "Cleric", "Sorcerer", "Robber", "Ninja", "Barbarian"];
const RACES: [&str; 5] = ["Human", "Elf", "Dwarf", "Gnome", "Half-Orc"];
const ALIGNMENTS: [&str; 3] = ["Good", "Neutral", "Evil"];
const SEXES: [&str; 2] = ["Male", "Female"];
const TOWNS: u8 = 5;
const SLOTS: usize = 6;

const LEVEL_MOST: i64 = 200;
const FOOD_MOST: i64 = 40;
const SPELL_LEVEL_1: i64 = 7;
const SPELL_LEVEL_2: i64 = 9;

/// The seven attributes: the value the character has, and the one now in force.
const STATS_1: [(&str, usize, usize); 7] = [
    ("Might", 0x17, 0x18), ("Intellect", 0x15, 0x16), ("Personality", 0x19, 0x1A), ("Endurance", 0x1B, 0x1C), ("Speed", 0x1D, 0x1E),
    ("Accuracy", 0x1F, 0x20), ("Luck", 0x21, 0x22),
];
const STATS_2: [(&str, usize, usize); 7] = [
    ("Might", 0x10, 0x6B), ("Intellect", 0x11, 0x6C), ("Personality", 0x12, 0x6D), ("Endurance", 0x27, 0x73), ("Speed", 0x13, 0x6E),
    ("Accuracy", 0x14, 0x6F), ("Luck", 0x15, 0x70),
];

fn items(second: bool) -> &'static Choices {
    static FIRST: OnceLock<Choices> = OnceLock::new();
    static SECOND: OnceLock<Choices> = OnceLock::new();
    let (cell, names) = if second { (&SECOND, include_str!("data/might_magic2_items.txt")) } else { (&FIRST, include_str!("data/might_magic1_items.txt")) };
    cell.get_or_init(|| Choices::new(&std::iter::once("None").chain(names.lines()).enumerate().map(|(i, n)| (n.to_string(), i as u64)).collect::<Vec<_>>()))
}

fn numbered(names: &[&str], first: u64) -> Vec<(String, u64)> {
    names.iter().zip(first..).map(|(n, v)| (n.to_string(), v)).collect()
}

/// A name in capitals or not, filled up with zeros or spaces.
fn name(d: &[u8]) -> Option<String> {
    let text = d.split(|b| *b == 0).next()?;
    let text = std::str::from_utf8(text).ok()?.trim_end();
    (!text.is_empty() && text.bytes().all(|b| (0x20..0x7F).contains(&b))).then(|| text.to_string())
}

/// Where each character's record starts, with its name.
fn people(d: &[u8], second: bool) -> Option<Vec<(usize, String)>> {
    let (len, record, count) = if second { (LEN_2, RECORD_2, PEOPLE_2) } else { (LEN_1, RECORD_1, PEOPLE_1) };
    if d.len() != len {
        return None;
    }
    let mut out: Vec<(usize, String)> = Vec::new();
    for i in 0..count {
        let r = &d[i * record..(i + 1) * record];
        let town = if second { r[0x0B] & 0x7F } else { d[PEOPLE_1 * RECORD_1 + i] };
        if town == 0 {
            continue;
        }
        let fits = if second {
            r[0x0C] < 2 && r[0x0D] < 3 && r[0x0E] < 5 && r[0x0F] < 8 && r[0x20] > 0
        } else {
            town <= TOWNS && (1..=2).contains(&r[0x10]) && (1..=3).contains(&r[0x12]) && (1..=5).contains(&r[0x13]) && (1..=6).contains(&r[0x14]) && r[0x23] > 0
        };
        let own = name(&r[..if second { 10 } else { 15 }]).filter(|_| fits)?;
        let same = out.iter().filter(|(_, n)| *n == own || n.starts_with(&format!("{own} ("))).count();
        out.push((i * record, if same > 0 { format!("{own} ({})", same + 1) } else { own }));
    }
    (!out.is_empty()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    people(d, false).is_some() || people(d, true).is_some()
}

/// A value the game keeps twice: the character's own, and the one now in force.
fn twice(b: &mut Builder, d: &[u8], path: &[&str], at: usize, now: usize, kind: Kind, lo: i64, hi: i64) {
    b.ranged(path, at, kind, lo, hi);
    let n = kind.size();
    if d[at..at + n] == d[now..now + n] {
        b.mirror(path, now);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let second = d.len() == LEN_2;
    let people = people(d, second).ok_or(problem!(OtherFile, "This is not a Might and Magic roster"))?;
    let first = u64::from(!second);
    let (sex, side, race, class) = if second { (0x0C, 0x0D, 0x0E, 0x0F) } else { (0x10, 0x11, 0x13, 0x14) };
    let classes = numbered(if second { &CLASSES_2 } else { &CLASSES_1 }, first);
    let mut b = Builder::new(d);
    for (at, who) in &people {
        let (at, who) = (*at, who.as_str());
        let row = |c: &'static str| ["Characters", who, c];
        b.pick(&row("Class"), at + class, Kind::U8, &classes);
        b.pick(&row("Race"), at + race, Kind::U8, &numbered(&RACES, first));
        b.pick(&row("Sex"), at + sex, Kind::U8, &numbered(&SEXES, first));
        b.pick(&row("Alignment"), at + side, Kind::U8, &numbered(&ALIGNMENTS, first));
        let now = if second { 0x6A } else { 0x12 };
        if d[at + side] == d[at + now] {
            b.mirror(&row("Alignment"), at + now);
        }
        let (level, level_now, exp) = if second { (0x20, 0x71, 0x62) } else { (0x23, 0x24, 0x27) };
        twice(&mut b, d, &row("Level"), at + level, at + level_now, Kind::U8, 1, LEVEL_MOST);
        b.field(&row("Experience"), at + exp, Kind::U32);
        let (spells, spells_now, most) = if second { (0x23, 0x72, SPELL_LEVEL_2) } else { (0x2F, 0x30, SPELL_LEVEL_1) };
        twice(&mut b, d, &row("Spell level"), at + spells, at + spells_now, Kind::U8, 0, most);
        b.field(&row("Age"), at + if second { 0x21 } else { 0x25 }, Kind::U8);

        let row = |c: &'static str| ["Supplies", who, c];
        b.field(&row("Gold"), at + if second { 0x66 } else { 0x39 }, if second { Kind::U32 } else { Kind::U24 });
        b.field(&row("Gems"), at + if second { 0x5C } else { 0x31 }, Kind::U16);
        b.ranged(&row("Food"), at + if second { 0x25 } else { 0x3E }, Kind::U8, 0, FOOD_MOST);
        let (hp, hp_most, hp_now) = if second { (0x5E, 0x60, 0x74) } else { (0x33, 0x37, 0x35) };
        b.field(&row("Hit points"), at + hp, Kind::U16);
        twice(&mut b, d, &row("Max hit points"), at + hp_most, at + hp_now, Kind::U16, 1, 65_535);
        let (sp, sp_most) = if second { (0x58, 0x5A) } else { (0x2B, 0x2D) };
        b.field(&row("Spell points"), at + sp, Kind::U16);
        b.field(&row("Max spell points"), at + sp_most, Kind::U16);

        for (stat, own, now) in if second { STATS_2 } else { STATS_1 } {
            twice(&mut b, d, &["Attributes", who, stat], at + own, at + now, Kind::U8, 0, 255);
        }
        let (worn, worn_charges, pack, pack_charges) = if second { (0x28, 0x2E, 0x3A, 0x40) } else { (0x40, 0x4C, 0x46, 0x52) };
        for i in 0..SLOTS {
            let slot = format!("Slot {}", i + 1);
            b.pick_from(&["Equipped", who, &slot], at + worn + i, Kind::U8, items(second));
            b.pick_from(&["Backpack", who, &slot], at + pack + i, Kind::U8, items(second));
            b.field(&["Equipped charges", who, &slot], at + worn_charges + i, Kind::U8);
            b.field(&["Backpack charges", who, &slot], at + pack_charges + i, Kind::U8);
        }
    }
    Ok(b.finish(if second { KIND_2 } else { KIND_1 }, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(second: bool) -> Vec<u8> {
        let mut d = vec![0; if second { LEN_2 } else { LEN_1 }];
        for (i, own) in [(0usize, "ALDA"), (1, "BORIN"), (3, "ALDA")] {
            let at = i * if second { RECORD_2 } else { RECORD_1 };
            if second {
                d[at..at + 10].fill(b' ');
            }
            d[at..at + own.len()].copy_from_slice(own.as_bytes());
            if second {
                d[at + 0x0B..at + 0x10].copy_from_slice(&[1, 1, 0, 2, 5]);
                (d[at + 0x20], d[at + 0x71]) = (4, 4);
                d[at + 0x66..at + 0x6A].copy_from_slice(&500u32.to_le_bytes());
                d[at + 0x3A] = 8;
            } else {
                d[at + 0x10..at + 0x15].copy_from_slice(&[2, 1, 1, 3, 6]);
                (d[at + 0x23], d[at + 0x24]) = (4, 4);
                d[at + 0x39..at + 0x3C].copy_from_slice(&500u32.to_le_bytes()[..3]);
                d[at + 0x46] = 5;
                d[PEOPLE_1 * RECORD_1 + i] = 1;
            }
        }
        d
    }

    #[test]
    fn both_rosters_change() {
        for (second, gold, level, pack) in [(false, 0x39, [0x23, 0x24], 0x46), (true, 0x66, [0x20, 0x71], 0x3A)] {
            let mut d = sample(second);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let v = |p: &str| doc.view.pointer(p).unwrap().clone();
            assert_eq!(v("/Characters/BORIN/Class"), "Robber");
            assert_eq!(v("/Characters/BORIN/Race"), "Dwarf");
            assert_eq!(v("/Characters/ALDA (2)/Sex"), "Female");
            assert_eq!(v("/Supplies/BORIN/Gold"), 500);
            assert_eq!(v("/Backpack/ALDA/Slot 1"), if second { "Spiked Club" } else { "Short sword" });
            assert!(doc.set("/Characters/ALDA/Level", 201.into()).is_err());
            doc.set("/Supplies/ALDA/Gold", 90_000.into()).unwrap();
            doc.set("/Characters/ALDA/Level", 9.into()).unwrap();
            doc.set("/Backpack/ALDA/Slot 1", "None".into()).unwrap();
            d[gold..gold + 3].copy_from_slice(&90_000u32.to_le_bytes()[..3]);
            for at in level {
                d[at] = 9;
            }
            d[pack] = 0;
            assert_eq!(doc.to_bytes().unwrap(), d);
        }
    }

    #[test]
    fn an_empty_roster_is_left_alone() {
        assert!(!looks(&vec![0; LEN_1]) && !looks(&vec![0; LEN_2]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("first", &sample(false), 30);
        crate::edit_fuzz::edits_hold("second", &sample(true), 30);
    }
}
