//! Miitopia (Switch) saves (`main.sav`): little-endian values at fixed places, the first ten Miis
//! of the party in one table and up to ninety more in another.
//!
//! Layout after Brionjv/Miitopia-Save-Editor-Switch-Version (MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::{u32_at, utf16_text};
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Miitopia save";

const SIZE: usize = 0x1378d0;
const TICKETS: usize = 0x2e80;
/// Where the two tables of Miis start, and how many each has room for.
const MIIS: [(usize, usize); 2] = [(0xfcfe4, 10), (0x12522c, 90)];
const MII_LEN: usize = 0x340;
/// The experience that makes level 50, the last one.
const LAST_LEVEL: i64 = 2_983_350;

const OUTINGS: [&str; 15] = [
    "Seaside", "Café", "Fishing", "Karaoke", "Museum", "Skygazing", "Park", "Ranch", "Shopping", "Cinema", "Library",
    "Botanical Garden", "Cooking School", "Fitness Studio", "Horse Outing",
];
const PERSONALITIES: [&str; 7] = ["Kind", "Energetic", "Laid-back", "Cool", "Cautious", "Air-headed", "Stubborn"];
const JOBS: [&str; 16] = [
    "Warrior", "Mage", "Cleric", "Thief", "Pop Star (male)", "Pop Star (female)", "Vampire", "Chef", "Tank", "Imp",
    "Princess", "Flower", "Scientist", "Cat", "Elf", "Traveler",
];
/// The jobs in the order of their experience: both Pop Stars share one number.
const LEVELS: [&str; 14] = [
    "Warrior", "Mage", "Cleric", "Thief", "Pop Star", "Vampire", "Chef", "Tank", "Imp", "Princess", "Flower", "Scientist", "Cat", "Elf",
];
const BOOSTS: [&str; 6] = ["HP", "MP", "Attack", "Defense", "Magic", "Speed"];

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && u32_at(d, 4) == Some(SIZE as u32)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Miitopia save").to_string());
    }
    let mut b = Builder::new(d);
    b.ranged(&["General", "Gold"], 0x34, Kind::U32, 0, 999_999);
    b.ranged(&["General", "HP Bananas"], 0x38, Kind::U16, 0, 999);
    b.ranged(&["General", "MP Candies"], 0x3a, Kind::U16, 0, 999);
    b.ranged(&["General", "Game Tickets"], 0x84a, Kind::U16, 0, 999);
    b.ranged(&["General", "Miis rescued"], 0x140, Kind::U16, 0, 9999);
    for (i, name) in OUTINGS.iter().enumerate() {
        b.ranged(&["Outing Tickets", name], TICKETS + i, Kind::U8, 0, 255);
    }
    let mut seen = vec![];
    for at in MIIS.iter().flat_map(|(from, n)| (0..*n).map(move |i| from + i * MII_LEN)) {
        let name = utf16_text(d, at, 10);
        if name.is_empty() {
            continue;
        }
        let who = unique(&mut seen, &name);
        b.named(&["Miis", &who, "Job"], at + 0x60, Kind::U8, &JOBS);
        b.named(&["Miis", &who, "Personality"], at + 0x5f, Kind::U8, &PERSONALITIES);
        for (i, boost) in BOOSTS.iter().enumerate() {
            b.ranged(&["Boosts", &who, boost], at + 0xb0 + i * 4, Kind::U32, 0, 9999);
        }
        for (i, job) in LEVELS.iter().enumerate() {
            b.ranged(&["Job experience", &who, job], at + 0x74 + i * 4, Kind::U32, 0, LAST_LEVEL);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

/// A made up save with one Mii.
#[cfg(any(test, feature = "testing"))]
pub fn sample() -> Vec<u8> {
    let mut d = vec![0; SIZE];
    d[4..8].copy_from_slice(&(SIZE as u32).to_le_bytes());
    d[0x34..0x36].copy_from_slice(&500u16.to_le_bytes());
    let me = &mut d[MIIS[0].0..MIIS[0].0 + MII_LEN];
    me[0] = b'M';
    me[2] = b'i';
    me[0x60] = 2;
    me[0x7c..0x7e].copy_from_slice(&650u16.to_le_bytes());
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mii_reads_and_changes_job() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Miis"]["Mi"]["Job"], "Cleric");
        assert_eq!(doc.view["Job experience"]["Mi"]["Cleric"], 650);
        doc.set("/Miis/Mi/Job", "Elf".into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[MIIS[0].0 + 0x60], 14);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Miitopia", &sample(), 40);
    }
}
