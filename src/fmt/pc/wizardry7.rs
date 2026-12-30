//! Wizardry: Crusaders of the Dark Savant saves (`SAVEGAME.DBS`), and Wizardry Gold's (`*.SGM`):
//! the state of the world, with the party at the end, one record of 584 bytes for each member.

use super::super::bytes::{le16, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Wizardry: Crusaders of the Dark Savant save";
/// The name of the file it is copied to while playing.
const MARK: (usize, &[u8]) = (0x30C, b"SAVEGAME.DBS\0");
const RECORD: usize = 0x248;
/// Six of the player's own and two who joined.
const MEMBERS: usize = 8;

/// Within a record.
const EXPERIENCE: usize = 0x0C;
const KILLS: usize = 0x10;
const GOLD: usize = 0x14;
const HITS: usize = 0x18;
const STAMINA: usize = 0x1C;
const LEVEL: usize = 0x24;
/// A pair of numbers for each realm: the points left, and the most of them.
const SPELLS: usize = 0x28;
const REALMS: [&str; 6] = ["Fire", "Water", "Air", "Earth", "Mental", "Magic"];
const ATTRIBUTES: usize = 0x170;
const NAMES: [&str; 8] = ["Strength", "Intelligence", "Piety", "Vitality", "Dexterity", "Speed", "Personality", "Karma"];
const MOST_ATTRIBUTE: u8 = 18;

/// The name in a record in use: what can be typed, then zeros.
fn name(r: &[u8]) -> Option<&str> {
    let end = r[..8].iter().position(|b| *b == 0).unwrap_or(8);
    let typed = end > 0 && r[..end].iter().all(|b| (b' '..=b'~').contains(b)) && r[end..8].iter().all(|b| *b == 0);
    std::str::from_utf8(&r[..end]).ok().filter(|_| typed)
}

/// Points never stand above their own limit, and attributes stop a little over 18.
fn sound(r: &[u8]) -> bool {
    let mut pairs = [HITS, STAMINA].into_iter().chain((0..REALMS.len()).map(|i| SPELLS + 4 * i));
    name(r).is_some()
        && pairs.all(|p| le16(r, p) <= le16(r, p + 2))
        && le16(r, HITS + 2) > 0
        && (1..=500).contains(&le16(r, LEVEL))
        && r[ATTRIBUTES..][..NAMES.len()].iter().all(|b| (1..=2 * MOST_ATTRIBUTE).contains(b))
}

/// Where the records are: the last ones of the file, as long as they are members.
fn members(d: &[u8]) -> Vec<usize> {
    let mut all: Vec<usize> = (1..=MEMBERS).map_while(|i| d.len().checked_sub(i * RECORD)).take_while(|at| sound(&d[*at..*at + RECORD])).collect();
    all.reverse();
    all
}

pub fn looks(d: &[u8]) -> bool {
    d.get(MARK.0..).is_some_and(|t| t.starts_with(MARK.1)) && !members(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let mut seen: Vec<&str> = vec![];
    for (i, at) in members(d).into_iter().enumerate() {
        let r = &d[at..at + RECORD];
        let name = name(r).ok_or(ODD)?;
        let row = if seen.contains(&name) { format!("{name} {}", i + 1) } else { name.to_owned() };
        seen.push(name);
        b.info(&["Party", &row, tx("Level")], le16(r, LEVEL));
        // The highest in public saves.
        for (label, place, most) in [(tx("Experience"), EXPERIENCE, 13_414_176), (tx("Gold"), GOLD, 48_177), (tx("Monster kills"), KILLS, 1692)] {
            b.ranged(&["Party", &row, label], at + place, Kind::U32, 0, i64::from(most).max(le32(r, place).into()));
        }
        for (label, place, low) in [(tx("Hit points"), HITS, 1), (tx("Stamina"), STAMINA, 0)] {
            b.ranged(&["Party", &row, label], at + place, Kind::U16, low, le16(r, place + 2).into());
        }
        for (label, place) in NAMES.iter().zip(ATTRIBUTES..) {
            b.ranged(&["Attributes", &row, label], at + place, Kind::U8, 1, MOST_ATTRIBUTE.max(r[place]).into());
        }
        for (label, place) in REALMS.iter().zip((SPELLS..).step_by(4)) {
            b.ranged(&["Spell points", &row, label], at + place, Kind::U16, 0, le16(r, place + 2).into());
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 0x2000];
        d[MARK.0..][..MARK.1.len()].copy_from_slice(MARK.1);
        for name in ["HILDR", "GHOST"] {
            let mut r = [0; RECORD];
            r[..5].copy_from_slice(name.as_bytes());
            r[EXPERIENCE..][..4].copy_from_slice(&137_580u32.to_le_bytes());
            r[GOLD..][..4].copy_from_slice(&35_817u32.to_le_bytes());
            for (n, place) in [(90u16, HITS), (118, HITS + 2), (180, STAMINA), (186, STAMINA + 2), (8, LEVEL), (7, SPELLS), (29, SPELLS + 2)] {
                r[place..][..2].copy_from_slice(&n.to_le_bytes());
            }
            r[ATTRIBUTES..][..8].copy_from_slice(&[12, 11, 13, 13, 13, 15, 6, 11]);
            d.extend(r);
        }
        d
    }

    #[test]
    fn party() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((doc.view["Party"].as_object().unwrap().len(), &doc.view["Party"]["HILDR"]["Level"]), (2, &8.into()));
        doc.set("/Party/GHOST/Gold", 48_000.into()).unwrap();
        doc.set("/Attributes/HILDR/Personality", 18.into()).unwrap();
        doc.set("/Spell points/HILDR/Fire", 29.into()).unwrap();
        assert!(doc.set("/Party/HILDR/Hit points", 119.into()).is_err());
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&again.view["Party"]["GHOST"]["Gold"], &again.view["Attributes"]["HILDR"]["Personality"]), (&48_000.into(), &18.into()));
        assert!(!looks(&d[..0x2000]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVEGAME.SGM", &sample(), 20);
    }
}
