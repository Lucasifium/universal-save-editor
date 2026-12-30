//! Might and Magic III: Isles of Terra on the Amiga (`save01.mm3`): an archive of numbered files,
//! two of which hold the characters and the party. The records are those of World of Xeen, two
//! games later, with shorter bags and the numbers in big-endian order; the list of files is plain.

use super::bytes::{be16_or_0 as be16, be32_or_0 as be32};
use super::fields::{Builder, Checksum, Kind};
use super::mm7::ATTRIBUTES as STATS;
use super::xeen::{CLASSES, RACES, SEXES};
use crate::tree::TreeDoc;

pub const KIND: &str = "Might and Magic III (Amiga) save";
const CHARACTERS: u16 = 0x1032;
const PARTY: u16 = 0x45B9;
const CHARACTER: usize = 304;
const ROSTER: usize = 30;
const PARTY_LEN: usize = 918;
/// A number, where the file starts and how long it is.
const ENTRY: usize = 10;
/// From the start of the party's file.
const DAY: usize = 843;
const YEAR: usize = 844;
const FOOD: usize = 858;
const MONEY: usize = 866;

fn file(d: &[u8], number: u16, len: usize) -> Option<usize> {
    let count = usize::from(be16(d, 0));
    if !(2..=500).contains(&count) || be32(d, 4) as usize != 2 + ENTRY * count {
        return None;
    }
    let entry = d.get(2..2 + ENTRY * count)?.chunks_exact(ENTRY).find(|e| be16(e, 0) == number)?;
    let at = be32(entry, 2) as usize;
    (be32(entry, 6) as usize == len && at.checked_add(len)? <= d.len()).then_some(at)
}

fn layout(d: &[u8]) -> Option<(usize, usize)> {
    let (people, party) = (file(d, CHARACTERS, ROSTER * CHARACTER)?, file(d, PARTY, PARTY_LEN)?);
    ((1..=8).contains(&d[party]) && d[party + 2..][..usize::from(d[party])].iter().all(|m| usize::from(*m) < ROSTER)).then_some((people, party))
}

pub fn looks(d: &[u8]) -> bool {
    layout(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (people, party) = layout(d).ok_or("This is not a Might and Magic III save.")?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    b.info(&["Party", "Year"], be16(d, party + YEAR));
    b.info(&["Party", "Day"], d[party + DAY]);
    // The highest in public saves.
    let gold = 8_428_951;
    let gems = 41_624;
    for (i, (name, most)) in [("Gold", gold), ("Gems", gems), ("Gold in the bank", gold), ("Gems in the bank", gems)].into_iter().enumerate() {
        let at = party + MONEY + 4 * i;
        b.ranged(&["Party", name], at, Kind::U32, 0, i64::from(most).max(be32(d, at).into()));
    }
    b.field(&["Party", "Food"], party + FOOD, Kind::U16);
    let mut names: Vec<String> = Vec::new();
    for &member in &d[party + 2..][..usize::from(d[party])] {
        let at = people + CHARACTER * usize::from(member);
        let mut name: String = d[at..at + 16].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
        if name.is_empty() || names.contains(&name) {
            name = format!("{name} {}", names.len() + 1).trim_start().into();
        }
        let who = name.as_str();
        b.named(&["Characters", who, "Sex"], at + 16, Kind::U8, &SEXES);
        b.named(&["Characters", who, "Race"], at + 17, Kind::U8, &RACES);
        b.named(&["Characters", who, "Class"], at + 19, Kind::U8, &CLASSES);
        b.ranged(&["Characters", who, "Level"], at + 35, Kind::U8, 1, 200.max(d[at + 35].into()));
        b.ranged(&["Characters", who, "Experience"], at + 300, Kind::U32, 0, 14_212_038);
        for (field, at) in [("Hit points", at + 294), ("Spell points", at + 296)] {
            b.shown(&["Characters", who, field], at, Kind::I16);
        }
        // Each is a value and then the part of it that wears off.
        for (i, stat) in STATS.iter().enumerate() {
            b.field(&["Attributes", who, stat], at + 20 + 2 * i, Kind::U8);
        }
        names.push(name);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0, 2];
        let people = 2 + 2 * ENTRY;
        for (number, at, len) in [(CHARACTERS, people, ROSTER * CHARACTER), (PARTY, people + ROSTER * CHARACTER, PARTY_LEN)] {
            d.extend(number.to_be_bytes());
            d.extend((at as u32).to_be_bytes());
            d.extend((len as u32).to_be_bytes());
        }
        d.resize(people + ROSTER * CHARACTER + PARTY_LEN, 0);
        d[people + CHARACTER..][..5].copy_from_slice(b"Tarka");
        d[people + CHARACTER + 35] = 7;
        d[people + CHARACTER + 300..][..4].copy_from_slice(&5000u32.to_be_bytes());
        let party = people + ROSTER * CHARACTER;
        d[party] = 1;
        d[party + 2] = 1;
        d[party + MONEY..][..4].copy_from_slice(&1200u32.to_be_bytes());
        d
    }

    #[test]
    fn edits_the_party_and_its_members() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((doc.view["Party"]["Gold"].as_u64(), doc.view["Characters"]["Tarka"]["Experience"].as_u64()), (Some(1200), Some(5000)));
        doc.set("/Party/Gold", 70_000.into()).unwrap();
        doc.set("/Characters/Tarka/Level", 9.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!((again.view["Party"]["Gold"].as_u64(), again.view["Characters"]["Tarka"]["Level"].as_u64()), (Some(70_000), Some(9)));
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 4);
        // Not the file of another archive.
        let mut other = d.clone();
        other[2] = 9;
        assert!(!looks(&other));
        crate::edit_fuzz::edits_hold("save01.mm3", &d, 20);
    }
}
