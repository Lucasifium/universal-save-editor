//! Wizardry: Bane of the Cosmic Forge saves (`SAVEGAME.DBS`): the state of the dungeon in a fixed
//! layout, with the party at the end, in six records of 432 bytes. No checksum.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Wizardry: Bane of the Cosmic Forge save";
const SIZE: usize = 52_448;
const RECORD: usize = 0x1B0;
const MEMBERS: usize = 6;
const PARTY: usize = SIZE - MEMBERS * RECORD;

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
const ATTRIBUTES: usize = 0x12C;
const NAMES: [&str; 8] = ["Strength", "Intelligence", "Piety", "Vitality", "Dexterity", "Speed", "Personality", "Karma"];
const MOST_ATTRIBUTE: i64 = 18;
const MOST: i64 = OPEN;

fn u16_at(d: &[u8], at: usize) -> i64 {
    i64::from(u16::from_le_bytes([d[at], d[at + 1]]))
}

fn u32_at(d: &[u8], at: usize) -> i64 {
    i64::from(u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]))
}

fn member(d: &[u8], i: usize) -> usize {
    debug_assert!(d.len() == SIZE);
    PARTY + i * RECORD
}

/// The name in a record in use: capital letters and what else can be typed, then zeros.
fn name(d: &[u8], i: usize) -> Option<&str> {
    let text = d.get(member(d, i)..)?.get(..8)?;
    let end = text.iter().position(|b| *b == 0).unwrap_or(8);
    let typed = end > 0 && text[..end].iter().all(|b| (b' '..=b'~').contains(b)) && text[end..].iter().all(|b| *b == 0);
    std::str::from_utf8(&text[..end]).ok().filter(|_| typed)
}

/// Points never stand above their own limit, and attributes stop at 18.
fn sound(d: &[u8], i: usize) -> bool {
    let at = member(d, i);
    let pairs = [HITS, STAMINA].into_iter().chain((0..REALMS.len()).map(|r| SPELLS + 4 * r));
    let level = u16_at(d, at + LEVEL);
    pairs.into_iter().all(|p| u16_at(d, at + p) <= u16_at(d, at + p + 2))
        && (1..=500).contains(&level)
        && d[at + ATTRIBUTES..][..NAMES.len()].iter().all(|b| i64::from(*b) <= 2 * MOST_ATTRIBUTE)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && name(d, 0).is_some() && (0..MEMBERS).all(|i| name(d, i).is_none() || sound(d, i))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(Layout, "This Wizardry save is laid out in a way this editor does not know").into());
    }
    let mut b = Builder::new(d);
    let mut seen: Vec<&str> = vec![];
    for (i, name) in (0..MEMBERS).filter_map(|i| Some((i, name(d, i)?))) {
        let at = member(d, i);
        let row = if seen.contains(&name) { format!("{name} {}", i + 1) } else { name.to_owned() };
        seen.push(name);
        b.info(&["Party", &row, "Level"], u16_at(d, at + LEVEL));
        for (label, place) in [("Experience", EXPERIENCE), ("Gold", GOLD), (tx("Monster kills"), KILLS)] {
            b.ranged(&["Party", &row, label], at + place, Kind::U32, 0, MOST.max(u32_at(d, at + place)));
        }
        for (label, place, low) in [("Hit points", HITS, 1), ("Stamina", STAMINA, 0)] {
            b.ranged(&["Party", &row, label], at + place, Kind::U16, low, u16_at(d, at + place + 2));
        }
        for (label, place) in NAMES.iter().zip(at + ATTRIBUTES..) {
            b.ranged(&["Attributes", &row, label], place, Kind::U8, 0, MOST_ATTRIBUTE.max(d[place].into()));
        }
        for (label, place) in REALMS.iter().zip((at + SPELLS..).step_by(4)) {
            b.ranged(&["Spell points", &row, label], place, Kind::U16, 0, u16_at(d, place + 2));
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        for (i, name) in ["HILDR", "GHOST"].into_iter().enumerate() {
            let at = member(&d, i);
            d[at..at + 5].copy_from_slice(name.as_bytes());
            d[at + EXPERIENCE..][..4].copy_from_slice(&23423u32.to_le_bytes());
            d[at + GOLD..][..4].copy_from_slice(&149u32.to_le_bytes());
            for (n, place) in [(27u16, HITS), (32, HITS + 2), (92, STAMINA), (103, STAMINA + 2), (6, LEVEL), (7, SPELLS), (9, SPELLS + 2)] {
                d[at + place..][..2].copy_from_slice(&n.to_le_bytes());
            }
            d[at + ATTRIBUTES..][..8].copy_from_slice(&[18, 16, 18, 18, 18, 17, 9, 12]);
        }
        d
    }

    #[test]
    fn party_members_change() {
        let d = sample();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND, d));
        assert_eq!((doc.view["Party"].as_object().unwrap().len(), &doc.view["Party"]["HILDR"]["Level"]), (2, &6.into()));
        doc.set("/Party/GHOST/Gold", 50_000.into()).unwrap();
        doc.set("/Attributes/HILDR/Personality", 18.into()).unwrap();
        doc.set("/Spell points/HILDR/Fire", 9.into()).unwrap();
        assert!(doc.set("/Party/HILDR/Hit points", 33.into()).is_err());
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&again.view["Party"]["GHOST"]["Gold"], &again.view["Attributes"]["HILDR"]["Personality"]), (&50_000.into(), &18.into()));
        let mut other = sample();
        other[PARTY + HITS] = 200;
        assert!(parse(&other).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVEGAME.DBS", &sample(), 20);
    }
}
