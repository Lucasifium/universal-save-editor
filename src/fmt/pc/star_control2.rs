//! Star Control II saves for DOS (`SAVEGAME.0n`): the save's name, then the state of the game
//! packed with LZHUF behind its length. The hold sizes and module numbers are those of the game's
//! released source.

use super::super::bytes::{le16, le32, size_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::{dos_text, lzhuf, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Star Control II save";
const AHEAD: usize = 60;
/// The unpacked length; the packed state follows it.
const LEN: usize = 0x3D;
const PACKED: usize = LEN + 4;
const DAY: usize = 0x0A;
const MONTH: usize = 0x0B;
const YEAR: usize = 0x0C;
const FUEL: usize = 0x2A;
const CREW: usize = 0x2E;
const MODULES: usize = 0x5E;
const SHIP: usize = 0xBC;
const CAPTAIN: usize = 0xDA;
const NAME: usize = 30;
const CREW_POD: u8 = 3;
const FUEL_TANK: u8 = 5;
const HIGH_EFFICIENCY: u8 = 6;
const LAST_MODULE: u8 = 0x16;

fn sound(s: &[u8]) -> bool {
    s.len() >= 0x100
        && (1..=31).contains(&s[DAY])
        && (1..=12).contains(&s[MONTH])
        && (2155..2300).contains(&le16(s, YEAR))
        && s[MODULES..MODULES + 16].iter().all(|m| *m <= LAST_MODULE)
        && dos_text(&s[SHIP..SHIP + NAME]).is_some()
        && dos_text(&s[CAPTAIN..CAPTAIN + NAME]).is_some()
}

fn state(d: &[u8]) -> Option<Vec<u8>> {
    let n = size_at(d, LEN).filter(|n| (0x400..0x1_0000).contains(n))?;
    // The start is enough to turn other files away.
    sound(&lzhuf::unpack(&d[PACKED..], AHEAD, 0x100)).then(|| lzhuf::unpack(&d[PACKED..], AHEAD, n)).filter(|s| s.len() == n)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() < 0x1_0000 && state(d).is_some()
}

fn put(file: &[u8], state: &[u8]) -> Vec<u8> {
    [&file[..PACKED], &lzhuf::pack(state, AHEAD)].concat()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let s = state(d).ok_or(ODD)?;
    let mut b = Builder::new(&s);
    let has = |kind: u8| s[MODULES..MODULES + 16].iter().filter(|m| **m == kind).count() as i64;
    let (pods, tanks, big) = (has(CREW_POD), has(FUEL_TANK), has(HIGH_EFFICIENCY));
    let text = |at: usize| dos_text(&s[at..at + NAME]).unwrap_or_default();
    b.info(&["Flagship", tx("Ship name")], text(SHIP));
    b.info(&["Flagship", tx("Captain")], text(CAPTAIN));
    b.info(&["Flagship", tx("Date")], format!("{}-{:02}-{:02}", le16(&s, YEAR), s[MONTH], s[DAY]));
    // The ship itself holds ten units, a tank 50 and a high-efficiency one 100.
    b.ranged(&["Flagship", tx("Fuel")], FUEL, Kind::PartsI32(100), 0, (10 + 50 * tanks + 100 * big).max(le32(&s, FUEL).div_ceil(100).into()));
    b.ranged(&["Flagship", tx("Crew")], CREW, Kind::U16, 0, (50 * pods).max(le16(&s, CREW).into()));
    for (name, n) in [("Crew pods", pods), ("Fuel tanks", tanks), ("High-efficiency fuel systems", big)] {
        b.info(&["Flagship", name], n);
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut s = vec![0; 0x900];
        (s[DAY], s[MONTH]) = (3, 5);
        s[YEAR..YEAR + 2].copy_from_slice(&2156u16.to_le_bytes());
        s[FUEL..FUEL + 2].copy_from_slice(&8233u16.to_le_bytes());
        s[CREW] = 90;
        s[MODULES..MODULES + 5].copy_from_slice(&[CREW_POD, CREW_POD, FUEL_TANK, HIGH_EFFICIENCY, LAST_MODULE]);
        s[SHIP..SHIP + 4].copy_from_slice(b"Ship");
        s[CAPTAIN..CAPTAIN + 7].copy_from_slice(b"Captain");
        let mut d = vec![0; LEN];
        d[..4].copy_from_slice(b"SAVE");
        [&d, &(s.len() as u32).to_le_bytes()[..], &lzhuf::pack(&s, AHEAD)].concat()
    }

    #[test]
    fn fuel_and_crew() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Flagship"]["Fuel"], &doc.view["Flagship"]["Date"]), (&crate::tree::num(82.33), &"2156-05-03".into()));
        assert!(doc.set("/Flagship/Fuel", 161.into()).is_err());
        assert!(doc.set("/Flagship/Crew", 101.into()).is_err());
        doc.set("/Flagship/Fuel", 160.into()).unwrap();
        doc.set("/Flagship/Crew", 100.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap().view;
        assert_eq!((again["Flagship"]["Fuel"].as_f64(), &again["Flagship"]["Crew"]), (Some(160.0), &100.into()));
        for n in 0..d.len() - 20 {
            assert!(!looks(&d[..n]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVEGAME.01", &sample(), 30);
    }
}
