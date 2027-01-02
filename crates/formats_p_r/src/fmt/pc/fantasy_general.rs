//! Fantasy General, games (`GAME*.SAV`) and armies (`GARMY*.ARM`): the units stand one after the
//! other in records of one size, somewhere behind tables of changing length. No checksum.

use super::super::bytes::le16;
use super::super::fields::{unique, Builder, Checksum, Kind};
use super::{dos_text, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Fantasy General save";
const UNIT: usize = 0x4D;
const HEAD: usize = 0x20;
/// Before the name: the place on the map, the kind of unit, experience and battles, then marks.
const BEFORE: usize = 0x13;
const EXPERIENCE: usize = 6;
/// Every hundred points are a level, and the fifth is the last. The level is kept as well.
const MOST_EXPERIENCE: u16 = 599;
/// Where the level stands, counted from the name.
const LEVEL: usize = 0x1F;
const FEWEST: usize = 3;

fn unit(d: &[u8], name: usize) -> Option<String> {
    let at = name.checked_sub(BEFORE)?;
    if d.len() < name + UNIT - BEFORE {
        return None;
    }
    let n = |i: usize| le16(d, at + 2 * i);
    let fine = n(0) < 100 && n(1) < 100 && n(2) < 1000 && n(3) <= MOST_EXPERIENCE && n(4) < 1000 && u16::from(d[name + LEVEL]) == n(3) / 100;
    fine.then(|| dos_text(&d[name..name + LEVEL])).flatten().filter(|t| t.len() >= 3)
}

/// The first run of units, with the place of each name.
fn units(d: &[u8]) -> Vec<(usize, String)> {
    let run = |from: usize| (0..).map_while(move |i| Some((from + i * UNIT, unit(d, from + i * UNIT)?)));
    let first = (BEFORE..d.len()).find(|a| run(*a).take(FEWEST).count() == FEWEST);
    first.map(|a| run(a).collect()).unwrap_or_default()
}

pub fn looks(d: &[u8]) -> bool {
    // The save's own name comes first, in a box of its own, then a one. An army goes on with the
    // number of its units, a game with the size of its map and places that nobody has taken.
    if d.len() < 0x100 || d[0] < 0x20 || d[HEAD - 3] != 0 || d[HEAD - 2] != 1 {
        return false;
    }
    let army = d.len() == HEAD + usize::from(d[HEAD - 1]) * UNIT;
    let game = (30_000..80_000).contains(&d.len()) && d[0x27..0x29] == [0xFF, 0x7F];
    (army || game) && !units(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = units(d);
    if all.is_empty() {
        return Err(ODD.into());
    }
    let mut b = Builder::new(d);
    b.info(&["Game", "Units"], all.len());
    let mut seen = vec![];
    for (at, own) in all {
        let name = unique(&mut seen, &own);
        b.ranged(&["Units", &name, tx("Experience")], at - BEFORE + EXPERIENCE, Kind::U16, 0, MOST_EXPERIENCE.into());
        b.info(&["Units", &name, "Battles"], le16(d, at - BEFORE + 8));
    }
    Ok(b.finish(KIND, Checksum::Touched(|d, changed| {
        for at in changed {
            d[at - EXPERIENCE + BEFORE + LEVEL] = (le16(d, *at) / 100) as u8;
        }
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"Spring".to_vec();
        d.resize(HEAD, 0);
        (d[HEAD - 2], d[HEAD - 1]) = (1, 4);
        for (name, experience) in [("1st Militia", 120u16), ("2nd Archers", 0), ("2nd Archers", 310), ("3rd Knights", 599)] {
            for n in [4u16, 7, 33, experience, 5] {
                d.extend(n.to_le_bytes());
            }
            d.extend([0; 9]);
            let at = d.len();
            d.extend(name.as_bytes());
            d.resize(at + LEVEL, 0);
            d.extend([(experience / 100) as u8, 100]);
            d.resize(at + UNIT - BEFORE, 0);
        }
        d
    }

    #[test]
    fn experience_moves_the_level() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Game"]["Units"], 4);
        doc.set("/Units/2nd Archers/Experience", 455.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let level = HEAD + UNIT + BEFORE + LEVEL;
        assert_eq!((out[level], le16(&out, HEAD + UNIT + EXPERIENCE)), (4, 455));
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
