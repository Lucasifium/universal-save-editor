//! Ravenloft: Strahd's Possession (`SAVE.DAT`): the party of four, then everyone who can join
//! it, in records of one size. No checksum.

use super::super::bytes::{le16, le32};
use super::super::fields::{unique, Builder, Checksum, Kind};
use super::{dos_text, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Ravenloft: Strahd's Possession save";
const LEN: usize = 9_288;
const PEOPLE: usize = 0x77;
const PERSON: usize = 0x248;
const PARTY: usize = 4;
const CLASSES: [(u8, &str); 6] = [(0, "Fighter"), (1, "Ranger"), (2, "Paladin"), (3, "Cleric"), (4, "Mage"), (5, "Thief")];
/// Each stat as it is now, with the one it returns to behind it.
const STATS: [&str; 6] = ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"];
const PARTS: [[&str; 2]; 3] = [["Level", "Experience"], ["Second class level", "Second class experience"], ["Third class level", "Third class experience"]];
const NONE: u32 = u32::MAX;

struct Person {
    at: usize,
    name: String,
    /// How many classes there are, each with a level and experience.
    classes: Vec<u8>,
}

fn person(d: &[u8], at: usize) -> Option<Person> {
    let r = d.get(at..at + PERSON)?;
    let name = dos_text(&r[..0x12]).filter(|n| n.len() >= 2)?;
    let classes: Vec<u8> = r[0x15..0x18].iter().copied().take_while(|c| *c != 0xFF).collect();
    let fine = !classes.is_empty()
        && classes.iter().all(|c| CLASSES.iter().any(|k| k.0 == *c))
        && (1..=30_000).contains(&le16(r, 0x1E))
        && (0..classes.len()).all(|i| (1..=30).contains(&le16(r, 0x20 + 2 * i)) && le32(r, 0x26 + 4 * i) != NONE)
        && r[0x32..0x3E].iter().all(|s| (1..=25).contains(s));
    fine.then_some(Person { at, name, classes })
}

fn party(d: &[u8]) -> Vec<Person> {
    (0..PARTY).filter_map(|i| person(d, PEOPLE + i * PERSON)).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && d[0] >= 0x20 && !party(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let party = party(d);
    if party.is_empty() {
        return Err(ODD.into());
    }
    let mut b = Builder::new(d);
    let mut seen = vec![];
    for Person { at, name, classes } in party {
        let who = unique(&mut seen, &name);
        let class: Vec<&str> = classes.iter().filter_map(|c| CLASSES.iter().find(|k| k.0 == *c)).map(|k| k.1).collect();
        b.info(&["Characters", &who, "Class"], class.join("/"));
        b.ranged(&["Characters", &who, tx("Hit points")], at + 0x1C, Kind::I16, 1, 999);
        b.ranged(&["Characters", &who, tx("Max hit points")], at + 0x1E, Kind::I16, 1, 999);
        for (i, [level, experience]) in PARTS.into_iter().enumerate().take(classes.len()) {
            b.ranged(&["Experience", &who, level], at + 0x20 + 2 * i, Kind::U16, 1, 20);
            b.ranged(&["Experience", &who, experience], at + 0x26 + 4 * i, Kind::U32, 0, 9_999_999);
        }
        for (i, stat) in STATS.into_iter().enumerate() {
            b.ranged(&["Attributes", &who, stat], at + 0x33 + 2 * i, Kind::U8, 1, 25);
            b.mirror(&["Attributes", &who, stat], at + 0x32 + 2 * i);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[..5].copy_from_slice(b"Crypt");
        for (i, name) in ["Alda", "Bran"].iter().enumerate() {
            let r = &mut d[PEOPLE + i * PERSON..][..PERSON];
            r[..4].copy_from_slice(name.as_bytes());
            r[0x15..0x18].copy_from_slice(if i == 0 { &[0, 0xFF, 0xFF] } else { &[3, 5, 0xFF] });
            (r[0x1C], r[0x1E], r[0x20], r[0x22]) = (20, 31, 4, 3);
            r[0x27] = 0x20;
            r[0x32..0x3E].fill(12);
        }
        d
    }

    #[test]
    fn characters_change() {
        let mut d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Characters"]["Bran"]["Class"], "Cleric/Thief");
        assert_eq!(doc.view["Experience"]["Alda"].as_object().unwrap().len(), 2);
        doc.set("/Attributes/Bran/Dexterity", 18.into()).unwrap();
        doc.set("/Characters/Alda/Hit points", 31.into()).unwrap();
        d[PEOPLE + 0x1C] = 31;
        d[PEOPLE + PERSON + 0x34..][..2].fill(18);
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
