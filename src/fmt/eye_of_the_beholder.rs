//! Eye of the Beholder, `EOBDATA.SAV` of the PC version: six characters of 243 bytes, then where
//! the party stands, the things in the game and the levels. Places as described by the ScummVM
//! project.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Eye of the Beholder save";
const LEN: usize = 33_101;
const RECORD: usize = 243;
const PEOPLE: usize = 6;
const LEVEL: usize = 0x5B2;

const RACES: [&str; 6] = ["Human", "Elf", "Half-elf", "Dwarf", "Gnome", "Halfling"];
const CLASSES: [&str; 15] = [
    "Fighter", "Ranger", "Paladin", "Mage", "Cleric", "Thief", "Fighter/Cleric", "Fighter/Thief", "Fighter/Mage", "Fighter/Mage/Thief", "Thief/Mage",
    "Cleric/Thief", "Fighter/Cleric/Mage", "Ranger/Cleric", "Cleric/Mage",
];
/// How many classes each of those is made of: each has a level and experience of its own.
const PARTS: [usize; 15] = [1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 2, 2, 3, 2, 2];
const ALIGNMENTS: [&str; 9] = [
    "Lawful Good", "Neutral Good", "Chaotic Good", "Lawful Neutral", "True Neutral", "Chaotic Neutral", "Lawful Evil", "Neutral Evil", "Chaotic Evil",
];
/// Each attribute now, with what it returns to right behind it.
const STATS: [(&str, usize); 6] = [("Strength", 13), ("Intelligence", 17), ("Wisdom", 19), ("Dexterity", 21), ("Constitution", 23), ("Charisma", 25)];
const PARTS_OF: [[&str; 2]; 3] = [["Level", "Experience"], ["Second class level", "Second class experience"], ["Third class level", "Third class experience"]];
const EXPERIENCE_MOST: i64 = 9_999_999;

fn people(d: &[u8]) -> Option<Vec<(usize, String)>> {
    if d.len() != LEN || !(1..=12).contains(&d[LEVEL]) || d[LEVEL + 1] != 0 {
        return None;
    }
    let mut out: Vec<(usize, String)> = Vec::new();
    for i in 0..PEOPLE {
        let r = &d[i * RECORD..(i + 1) * RECORD];
        if usize::from(r[0]) != i {
            return None;
        }
        // The first bit is set for a place that is taken.
        if r[1] & 1 == 0 {
            continue;
        }
        let text = r[2..13].split(|b| *b == 0).next()?;
        if text.is_empty() || !text.iter().all(|b| (0x20..0x7F).contains(b)) || r[31] >= 12 || usize::from(r[32]) >= CLASSES.len() || r[33] >= 9 || r[35] > 100 {
            return None;
        }
        let own = String::from_utf8_lossy(text).trim_end().to_string();
        let same = out.iter().filter(|(_, n)| *n == own || n.starts_with(&format!("{own} ("))).count();
        out.push((i * RECORD, if same > 0 { format!("{own} ({})", same + 1) } else { own }));
    }
    (!out.is_empty()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    people(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let people = people(d).ok_or("This is not an Eye of the Beholder save.")?;
    let mut b = Builder::new(d);
    b.info(&["Party", "Dungeon level"], d[LEVEL]);
    b.info(&["Party", "Characters"], people.len());
    for (at, who) in &people {
        let (at, who) = (*at, who.as_str());
        let class = usize::from(d[at + 32]);
        b.info(&["Characters", who, "Race"], RACES[usize::from(d[at + 31] / 2)]);
        b.info(&["Characters", who, "Class"], CLASSES[class]);
        b.named(&["Characters", who, "Alignment"], at + 33, Kind::U8, &ALIGNMENTS);
        // Below zero is kept as a number above 127: such a character can't be helped from here.
        if d[at + 27] < 128 && d[at + 28] < 128 {
            b.ranged(&["Characters", who, "Hit points"], at + 27, Kind::U8, 0, 127);
            b.ranged(&["Characters", who, "Max hit points"], at + 28, Kind::U8, 1, 127);
        }
        b.ranged(&["Characters", who, "Food"], at + 35, Kind::U8, 0, 100);
        for (i, [level, experience]) in PARTS_OF.into_iter().enumerate().take(PARTS[class]) {
            b.ranged(&["Experience", who, level], at + 36 + i, Kind::U8, 1, 20);
            b.ranged(&["Experience", who, experience], at + 39 + 4 * i, Kind::U32, 0, EXPERIENCE_MOST);
        }
        // The number shown is the one an attribute returns to. The one in play stands before it
        // and is written too, or a drained or raised character would keep the old score.
        for (n, o) in STATS {
            b.ranged(&["Attributes", who, n], at + o + 1, Kind::U8, 1, 25);
            b.mirror(&["Attributes", who, n], at + o);
        }
        b.ranged(&["Attributes", who, "Strength (%)"], at + 16, Kind::U8, 0, 100);
        b.mirror(&["Attributes", who, "Strength (%)"], at + 15);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[LEVEL] = 3;
        for i in 0..PEOPLE {
            d[i * RECORD] = i as u8;
        }
        for (i, name) in [(0, b"ALDA"), (2, b"BRAN")] {
            let r = &mut d[i * RECORD..(i + 1) * RECORD];
            r[1] = 1;
            r[2..6].copy_from_slice(name);
            r[13..29].copy_from_slice(&[18, 18, 50, 50, 9, 9, 12, 12, 11, 11, 9, 9, 9, 9, 20, 21]);
            (r[31], r[32], r[35], r[36], r[37], r[40]) = (3, 6, 99, 3, 2, 0x10);
        }
        d
    }

    #[test]
    fn characters_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = |p: &str| doc.view.pointer(p).unwrap().clone();
        assert_eq!(v("/Characters/BRAN/Class"), "Fighter/Cleric");
        assert_eq!(v("/Characters/BRAN/Race"), "Elf");
        assert_eq!(v("/Experience/ALDA/Experience"), 4096);
        assert!(doc.view.pointer("/Experience/ALDA/Third class level").is_none());
        doc.set("/Characters/BRAN/Max hit points", 90.into()).unwrap();
        doc.set("/Attributes/BRAN/Wisdom", 18.into()).unwrap();
        doc.set("/Experience/BRAN/Second class experience", 256.into()).unwrap();
        let r = 2 * RECORD;
        (d[r + 28], d[r + 19], d[r + 20], d[r + 44]) = (90, 18, 18, 1);
        assert_eq!(doc.to_bytes().unwrap(), d);
        // A drained score is set as well.
        d[r + 13] = 15;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Attributes/BRAN/Strength").unwrap(), 18);
        doc.set("/Attributes/BRAN/Strength", 17.into()).unwrap();
        (d[r + 13], d[r + 14]) = (17, 17);
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
