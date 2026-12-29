//! Ultima VII Part Two: Serpent Isle (`GAME??.U7`): the game's own archive of files, a table of
//! places and sizes. `U7NBUF.DAT` in it holds the characters, 105 bytes each with the name at the
//! end: first the Avatar, then Dupre, Shamino and Iolo, who start the journey too.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Ultima VII: Serpent Isle save";
const FILES: usize = 0x54;
const TABLE: usize = 0x80;
/// Each file starts with its name in 13 bytes.
const FILE_NAME: usize = 13;
const CHARACTERS: &[u8] = b"U7NBUF.DAT\0";
const CHARACTER: usize = 105;
const NAME: usize = 89;
const COMPANIONS: [&str; 3] = ["Dupre", "Shamino", "Iolo"];
/// Characters who can join later.
const OTHERS: [&str; 3] = ["Boydon", "Petra", "Selenia"];
const MOST: i64 = 30;

fn name(record: &[u8]) -> Option<&str> {
    let end = record[NAME..CHARACTER].iter().position(|b| *b == 0).unwrap_or(CHARACTER - NAME);
    std::str::from_utf8(&record[NAME..NAME + end]).ok().filter(|n| !n.is_empty() && n.chars().all(|c| (' '..='~').contains(&c)))
}

/// Where the characters start and end.
fn characters(d: &[u8]) -> Option<(usize, usize)> {
    let files = le32(d.get(FILES..FILES + 4)?, 0) as usize;
    let table = d.get(TABLE..TABLE + 8 * files.min(1000))?;
    let (start, end) = table.chunks_exact(8).find_map(|e| {
        let (at, len) = (le32(e, 0) as usize, le32(e, 4) as usize);
        let end = at.checked_add(len)?;
        d.get(at..end)?.starts_with(CHARACTERS).then_some((at + FILE_NAME, end))
    })?;
    let mut party = d.get(start..end)?.chunks_exact(CHARACTER);
    name(party.next()?)?;
    COMPANIONS.iter().all(|n| party.next().and_then(name) == Some(n)).then_some((start, end))
}

pub fn looks(d: &[u8]) -> bool {
    characters(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (start, end) = characters(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let mut seen: Vec<String> = vec![];
    for (i, record) in d[start..end].chunks_exact(CHARACTER).enumerate() {
        let Some(who) = name(record).filter(|n| i <= COMPANIONS.len() || OTHERS.contains(n)) else { continue };
        // The player may have given the Avatar the name of a companion.
        let who = if seen.iter().any(|s| s == who) { format!("{who} #{}", i + 1) } else { who.to_string() };
        let at = start + i * CHARACTER;
        b.ranged(&["Party", &who, tx("Strength")], at + 6, Kind::U8, 1, MOST);
        b.ranged(&["Party", &who, tx("Dexterity")], at + 7, Kind::U8, 1, MOST);
        // Flags share the byte with these two.
        b.bits(&["Party", &who, tx("Intelligence")], at + 8, Kind::U8, 0, 5, 0, 1, MOST);
        b.bits(&["Party", &who, tx("Combat")], at + 9, Kind::U8, 0, 7, 0, 1, MOST);
        b.info(&["Party", &who, tx("Experience")], le32(d, at + 20));
        seen.push(who);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::super::super::bytes::put32;
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; TABLE + 8 * 300];
        let at = d.len();
        d.extend(CHARACTERS);
        d.resize(at + FILE_NAME, 0);
        for who in ["Avatar", "Dupre", "Shamino", "Iolo", "Andrio", "Boydon"] {
            let mut r = [0; CHARACTER];
            r[6..10].copy_from_slice(&[22, 20, 0x4D, 0x92]);
            put32(&mut r, 20, 2549);
            r[NAME..NAME + who.len()].copy_from_slice(who.as_bytes());
            d.extend(r);
        }
        let size = (d.len() - at) as u32;
        put32(&mut d, FILES, 300);
        put32(&mut d, TABLE + 8 * 85, at as u32);
        put32(&mut d, TABLE + 8 * 85 + 4, size);
        d
    }

    #[test]
    fn attributes_of_the_party() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Party"].as_object().unwrap().keys().collect::<Vec<_>>(), ["Avatar", "Dupre", "Shamino", "Iolo", "Boydon"]);
        assert_eq!((&doc.view["Party"]["Dupre"]["Intelligence"], &doc.view["Party"]["Dupre"]["Combat"]), (&13.into(), &18.into()));
        doc.set("/Party/Dupre/Intelligence", 30.into()).unwrap();
        doc.set("/Party/Dupre/Combat", 30.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let at = characters(&d).unwrap().0 + CHARACTER + 8;
        assert_eq!((0..d.len()).filter(|i| out[*i] != d[*i]).collect::<Vec<_>>(), [at, at + 1]);
        assert_eq!(out[at..at + 2], [0x5E, 0x9E]);
        assert!(!looks(&d[..d.len() - 1]) && !looks(&[]));
    }

    #[test]
    fn an_avatar_named_like_a_companion() {
        let mut d = sample();
        let at = characters(&d).unwrap().0 + NAME;
        d[at..at + 7].copy_from_slice(b"Iolo\0\0\0");
        let doc = parse(&d).unwrap();
        assert_eq!(doc.view["Party"].as_object().unwrap().keys().collect::<Vec<_>>(), ["Iolo", "Dupre", "Shamino", "Iolo #4", "Boydon"]);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("GAME00.U7", &sample(), 30);
    }
}
