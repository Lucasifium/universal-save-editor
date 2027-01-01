//! Darklands saves (`DKSAVE0.SAV`…): the world and the party's purse, who is in the party, then a
//! record of 554 bytes for every character. Places as described by Wendigo's Darklands project.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Darklands save";
const DATE: usize = 0x68;
const PURSE: usize = 0x70;
/// The party's fame, which the game counts apart from its standing in each town.
const FAME: usize = 0x7A;
const NOTES: usize = 0x8C;
const STONE: usize = 0x92;
const PARTY: usize = 0xEF;
const CHARACTERS: usize = 0x189;
const RECORD: usize = 554;
const EVENT: usize = 0x30;
const LOCATIONS: u16 = 0x19E;

const FLORINS_MOST: i64 = OPEN;
const ATTRIBUTES: [&str; 7] = ["Endurance", "Strength", "Agility", "Perception", "Intelligence", "Charisma", "Divine Favor"];
const SKILLS: [&str; 19] = [
    "Edged Weapon", "Impact Weapon", "Flail Weapon", "Polearm", "Thrown Weapon", "Bow", "Missile Weapon", "Alchemy", "Religion", "Virtue", "Speak Common",
    "Speak Latin", "Read/Write", "Healing", "Artifice", "Stealth", "Streetwise", "Riding", "Woodwise",
];

fn short(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

fn name(d: &[u8]) -> String {
    d.split(|b| *b == 0).next().unwrap_or_default().iter().map(|b| if (0x20..0x7F).contains(b) { char::from(*b) } else { '?' }).collect::<String>().trim().to_string()
}

/// How many characters there are, when the rest of the file fits that number.
fn count(d: &[u8]) -> Option<usize> {
    let n = usize::from(short(d, PARTY + 2)?);
    let events = CHARACTERS + n * RECORD;
    let locations = events + 2 + usize::from(short(d, events)?) * EVENT;
    let fits = short(d, 0x66)? == 7 && (1400..1600).contains(&short(d, DATE)?) && (1..=12).contains(&short(d, DATE + 2)?) && short(d, locations)? == LOCATIONS;
    (n > 0 && fits).then_some(n)
}

pub fn looks(d: &[u8]) -> bool {
    count(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let n = count(d).ok_or(problem!(OtherFile, "This is not a Darklands save"))?;
    let at = |i: usize| short(d, i).unwrap_or_default();
    let mut b = Builder::new(d);
    b.info(&["Party", "Place"], name(&d[..21]));
    b.info(&["Party", "Year"], at(DATE));
    for (group, start) in [("Purse", PURSE), ("Bank notes", NOTES)] {
        b.ranged(&[group, "Florins"], start, Kind::U16, 0, FLORINS_MOST);
        b.ranged(&[group, "Groschen"], start + 2, Kind::U16, 0, 19);
        b.ranged(&[group, "Pfennigs"], start + 4, Kind::U16, 0, 11);
    }
    // Standing in a town stops at 99 either way; fame goes on into the hundreds.
    b.ranged(&["Party", "Fame"], FAME, Kind::I16, -99, i64::from(i16::MAX));
    b.ranged(&["Party", "Philosopher's stone"], STONE, Kind::U16, 0, 99);

    // Only the characters in the party, in its order: the others wait at inns.
    let party: Vec<usize> = (0..5).map(|i| usize::from(at(PARTY + 4 + 2 * i))).filter(|i| *i < n).collect();
    let mut used: Vec<String> = Vec::new();
    for i in party {
        let r = CHARACTERS + i * RECORD;
        let own = Some(name(&d[r + 0x3E..r + 0x49])).filter(|s| !s.is_empty()).unwrap_or_else(|| name(&d[r + 0x25..r + 0x3E]));
        let same = used.iter().filter(|u| **u == own).count();
        used.push(own.clone());
        let who = if same > 0 { format!("{own} ({})", same + 1) } else { own };
        for (k, stat) in ATTRIBUTES.iter().enumerate() {
            b.ranged(&["Attributes", &who, stat], r + 0x5D + k, Kind::U8, 0, 99);
            b.ranged(&["Highest attributes", &who, stat], r + 0x64 + k, Kind::U8, 0, 99);
        }
        for (k, skill) in SKILLS.iter().enumerate() {
            b.ranged(&["Skills", &who, skill], r + 0x6B + k, Kind::U8, 0, 99);
        }
        b.ranged(&["Characters", &who, "Age"], r + 0x12, Kind::U16, 1, 99);
        b.info(&["Characters", &who, "Full name"], name(&d[r + 0x25..r + 0x3E]));
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"Goslar".to_vec();
        d.resize(CHARACTERS + 3 * RECORD, 0);
        d[0x66] = 7;
        d[DATE..DATE + 6].copy_from_slice(&[0x78, 5, 5, 0, 1, 0]);
        d[PURSE] = 9;
        d[PARTY..PARTY + 14].copy_from_slice(&[2, 0, 3, 0, 2, 0, 0, 0, 255, 255, 255, 255, 255, 255]);
        for (i, own) in [b"Hans", b"Rolf", b"Anna"].into_iter().enumerate() {
            let r = CHARACTERS + i * RECORD;
            d[r + 0x25..r + 0x29].copy_from_slice(own);
            d[r + 0x3E..r + 0x42].copy_from_slice(own);
            d[r + 0x5D..r + 0x7E].fill(20 + i as u8);
            d[r + 0x12] = 25;
        }
        d.extend([1, 0]);
        d.resize(d.len() + EVENT, 0);
        d.extend(LOCATIONS.to_le_bytes());
        d.resize(d.len() + 50, 0);
        d
    }

    #[test]
    fn purse_and_skills_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Purse/Florins").unwrap(), 9);
        assert_eq!(doc.view.pointer("/Skills/Anna/Alchemy").unwrap(), 22);
        assert!(doc.view.pointer("/Skills/Rolf").is_none());
        assert!(doc.set("/Purse/Groschen", 20.into()).is_err());
        doc.set("/Purse/Florins", 500.into()).unwrap();
        doc.set("/Skills/Anna/Woodwise", 99.into()).unwrap();
        doc.set("/Party/Fame", 600.into()).unwrap();
        d[PURSE..PURSE + 2].copy_from_slice(&500u16.to_le_bytes());
        d[CHARACTERS + 2 * RECORD + 0x7D] = 99;
        d[FAME..FAME + 2].copy_from_slice(&600i16.to_le_bytes());
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
