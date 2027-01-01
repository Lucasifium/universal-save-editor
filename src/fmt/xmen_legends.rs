//! X-Men Legends for the PlayStation 2: the line the menu shows, its CRC-32, and the save behind
//! them with a CRC-32 that goes on from the first one, as in the second game.
//!
//! The fifteen heroes stand one after the other from 0x654. Each has 16 bytes for the place and
//! health, then the experience (u32), the level at +8, the four stats at +0xb, the skill and stat
//! points at +0x1b, and two lists that make the record longer or shorter: a count at +0x20 with 4
//! bytes for each power, then a count with one byte for each entry.

use super::bytes::{le32_or_0, put32};
use super::fields::{Builder, Checksum, Kind};
use super::{crc32, crc32_raw};
use crate::tree::TreeDoc;

pub const KIND: &str = "X-Men Legends save";

const SIZE: usize = 0x2FC98;
const LINE: usize = 0x80;
const BODY: usize = 0x98;
const BODY_SUM: usize = 0x90;
const CREDITS_TITLE: &[u8] = b"\n[DANGERROOM: CREDITS]\0";
const CREDITS_AT: usize = 0x5E8;
const CREDITS: usize = 0x61C;
const FIRST: usize = 0x654;
const END: &[u8] = b"\n[CHARACTERSUNLOCKED]\0";
const HEROES: [&str; 15] = [
    "Beast", "Colossus", "Cyclops", "Emma Frost", "Gambit", "Iceman", "Jubilee", "Magma", "Nightcrawler", "Phoenix", "Professor X", "Psylocke", "Rogue", "Storm",
    "Wolverine",
];
const STATS: [&str; 4] = ["Strike", "Agility", "Body", "Focus"];

fn sum(d: &[u8]) -> u32 {
    !crc32_raw(!crc32(&d[..LINE]), &d[BODY..])
}

/// Where the experience of each hero is, if all of them are there.
fn heroes(d: &[u8]) -> Option<Vec<usize>> {
    let mut at = FIRST;
    let mut found = vec![];
    for _ in HEROES {
        let hero = at + 16;
        if !(1..=99).contains(d.get(hero + 8)?) {
            return None;
        }
        found.push(hero);
        let powers = hero + 0x21 + 4 * usize::from(*d.get(hero + 0x20)?);
        at = powers + 1 + usize::from(*d.get(powers)?);
    }
    d.get(at..)?.starts_with(END).then_some(found)
}

pub fn looks_like(d: &[u8]) -> bool {
    d.len() == SIZE
        && d[CREDITS_AT..].starts_with(CREDITS_TITLE)
        && d[CREDITS - 1] == b'\n'
        && le32_or_0(d, LINE) == crc32(&d[..LINE])
        && le32_or_0(d, BODY_SUM) == sum(d)
        && heroes(d).is_some()
}

fn seal(d: &mut Vec<u8>) {
    let sum = sum(d);
    put32(d, BODY_SUM, sum);
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let heroes = looks_like(d).then(|| heroes(d)).flatten().ok_or(problem!(Checksum, "This is not an X-Men Legends save, or its checksum doesn't match"))?;
    let mut b = Builder::new(d);
    let line = d[..LINE].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect::<String>();
    b.info(&["Info", "Save"], line);
    b.ranged(&["General", "Danger Room credits"], CREDITS, Kind::U32, 0, 9999.max(i64::from(le32_or_0(d, CREDITS))));
    for (name, at) in HEROES.iter().zip(heroes) {
        b.info(&["Heroes", name, "Level"], d[at + 8]);
        for (i, stat) in STATS.iter().enumerate() {
            b.ranged(&["Heroes", name, stat], at + 0xB + i, Kind::U8, 1, 99.max(i64::from(d[at + 0xB + i])));
        }
        for (i, points) in ["Skill points", "Stat points"].iter().enumerate() {
            b.ranged(&["Heroes", name, points], at + 0x1B + i, Kind::U8, 0, 99.max(i64::from(d[at + 0x1B + i])));
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..19].copy_from_slice(b"01:10 - The Mansion");
        d[CREDITS_AT..][..CREDITS_TITLE.len()].copy_from_slice(CREDITS_TITLE);
        d[CREDITS - 1] = b'\n';
        let mut at = FIRST;
        for i in 0..HEROES.len() {
            let hero = at + 16;
            d[hero + 8] = 1 + i as u8;
            d[hero + 0xB..hero + 0xF].copy_from_slice(&[3, 5, 4, 6]);
            d[hero + 0x20] = 11 + (i % 2) as u8;
            let list = hero + 0x21 + 4 * (11 + i % 2);
            d[list] = (i % 3) as u8;
            at = list + 1 + i % 3;
        }
        d[at..at + END.len()].copy_from_slice(END);
        let line = crc32(&d[..LINE]);
        put32(&mut d, LINE, line);
        seal(&mut d);
        d
    }

    #[test]
    fn heroes_change_and_the_checksum_follows() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Heroes/Wolverine/Level").unwrap(), 15);
        doc.set("/Heroes/Storm/Focus", 99.into()).unwrap();
        doc.set("/General/Danger Room credits", 9999.into()).unwrap();
        assert!(doc.set("/Heroes/Storm/Body", 100.into()).is_err());
        let new = doc.to_bytes().unwrap();
        assert!(looks_like(&new));
        assert_eq!(parse(&new).unwrap().view.pointer("/Heroes/Storm/Focus").unwrap(), 99);
        let mut bad = d;
        bad[0x9000] = 1;
        assert!(!looks_like(&bad));
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("savedata", &sample(), 10);
    }
}
