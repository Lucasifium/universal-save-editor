//! Sid Meier's Civilization for DOS (`CIVILn.SVE`): tables of fixed size for eight civilizations
//! and 128 cities. No checksum. The layout is that of CivOne.

use super::super::bytes::{le16, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::{dos_text, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Civilization save";
const LEN: usize = 37_856;
const TURN: usize = 0;
const HUMAN: usize = 2;
const HUMAN_BIT: usize = 4;
const YEAR: usize = 8;
const DIFFICULTY: usize = 10;
const ALIVE: usize = 12;
const LEADERS: usize = 16;
const PEOPLES: usize = 128;
const GOLD: usize = 312;
/// The game stops counting here.
const MOST_GOLD: i64 = 30_000;
const CITIES: usize = 5384;
const CITY: usize = 28;
const CITY_COUNT: usize = 128;
const CITY_NAMES: usize = 26_992;
/// The status of a place in the table that holds no city.
const NO_CITY: u8 = 0xFF;
const LEVELS: [&str; 5] = ["Chieftain", "Warlord", "Prince", "King", "Emperor"];
/// In the order of their bits. The palace (bit 0) stands in one city only.
const BUILDINGS: [&str; 20] = [
    "Barracks", "Granary", "Temple", "Marketplace", "Library", "Courthouse", "City walls", "Aqueduct", "Bank", "Cathedral", "University", "Mass transit", "Colosseum", "Factory",
    "Manufacturing plant", "SDI defense", "Recycling center", "Power plant", "Hydro plant", "Nuclear plant",
];

fn leader(d: &[u8], i: usize) -> Option<String> {
    dos_text(&d[LEADERS + i * 14..][..14])
}

fn people(d: &[u8], i: usize) -> Option<String> {
    dos_text(&d[PEOPLES + i * 12..][..12])
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN
        && (1..8).contains(&le16(d, HUMAN))
        && le16(d, HUMAN_BIT) == 1 << le16(d, HUMAN)
        && usize::from(le16(d, DIFFICULTY)) < LEVELS.len()
        && (0..8).all(|i| leader(d, i).is_some() && people(d, i).is_some())
        && (0..CITY_COUNT).all(|i| d[CITIES + i * CITY + 6] == NO_CITY || d[CITIES + i * CITY + 11] < 8)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let own = usize::from(le16(d, HUMAN));
    let year = le16(d, YEAR) as i16;
    b.info(&["Game", tx("Leader")], leader(d, own).unwrap_or_default());
    b.info(&["Game", tx("Civilization")], people(d, own).unwrap_or_default());
    b.info(&["Game", tx("Year")], if year < 0 { format!("{} BC", -i32::from(year)) } else { format!("{year} AD") });
    b.info(&["Game", tx("Turn")], le16(d, TURN));
    let levels: Vec<_> = LEVELS.iter().zip(0..).map(|(l, i)| (l.to_string(), i)).collect();
    b.pick(&["Game", "Difficulty"], DIFFICULTY, Kind::U16, &levels);
    b.ranged(&["Game", tx("Gold")], GOLD + 2 * own, Kind::I16, 0, MOST_GOLD);
    for i in (1..8).filter(|i| *i != own && le16(d, ALIVE) >> i & 1 == 1) {
        let name = people(d, i).unwrap_or_default();
        b.info(&["Rivals", &name, tx("Leader")], leader(d, i).unwrap_or_default());
        b.ranged(&["Rivals", &name, tx("Gold")], GOLD + 2 * i, Kind::I16, 0, MOST_GOLD);
    }
    for i in 0..CITY_COUNT {
        let at = CITIES + i * CITY;
        if d[at + 6] == NO_CITY || usize::from(d[at + 11]) != own || d[at + 7] == 0 {
            continue;
        }
        let Some(name) = dos_text(&d[CITY_NAMES + usize::from(d[at + 22]) * 13..][..13]) else { continue };
        b.info(&["Cities", &name, tx("Size")], d[at + 7]);
        b.info(&["Cities", &name, tx("Food")], le16(d, at + 12));
        b.info(&["Cities", &name, tx("Shields")], le16(d, at + 14));
        b.info(&["Cities", &name, tx("Palace")], if le32(d, at) & 1 == 1 { "Yes" } else { "No" });
        for (building, bit) in BUILDINGS.iter().zip(1..) {
            b.pick_bits(&["Cities", &name, building], at, Kind::U32, bit, 1, &[("No".into(), 0), ("Yes".into(), 1)]);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        (d[TURN], d[HUMAN], d[HUMAN_BIT], d[DIFFICULTY], d[ALIVE]) = (50, 3, 8, 1, 0x0A);
        d[YEAR..YEAR + 2].copy_from_slice(&(-3000i16).to_le_bytes());
        for i in 0..8 {
            d[LEADERS + i * 14..][..8].copy_from_slice(format!("Leader {i}").as_bytes());
            d[PEOPLES + i * 12..][..8].copy_from_slice(format!("People {i}").as_bytes());
        }
        for i in 0..CITY_COUNT {
            d[CITIES + i * CITY + 6] = NO_CITY;
        }
        d[CITIES..CITIES + CITY].fill(0);
        (d[CITIES], d[CITIES + 7], d[CITIES + 11], d[CITIES + 22]) = (0b101, 4, 3, 2);
        d[CITY_NAMES + 26..CITY_NAMES + 30].copy_from_slice(b"Town");
        d[GOLD + 6] = 100;
        d
    }

    #[test]
    fn gold_and_buildings() {
        let mut d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Game"]["Gold"], &doc.view["Game"]["Year"], &doc.view["Cities"]["Town"]["Granary"]), (&100.into(), &"3000 BC".into(), &"Yes".into()));
        assert_eq!(doc.view["Rivals"].as_object().unwrap().len(), 1);
        assert!(doc.set("/Game/Gold", 30_001.into()).is_err());
        doc.set("/Game/Gold", 30_000.into()).unwrap();
        doc.set("/Cities/Town/Nuclear plant", "Yes".into()).unwrap();
        doc.set("/Game/Difficulty", "Emperor".into()).unwrap();
        d[GOLD + 6..GOLD + 8].copy_from_slice(&30_000u16.to_le_bytes());
        d[CITIES + 2] |= 0x10;
        d[DIFFICULTY] = 4;
        assert!(doc.to_bytes().unwrap() == d);
        d.pop();
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("CIVIL0.SVE", &sample(), 30);
    }
}
