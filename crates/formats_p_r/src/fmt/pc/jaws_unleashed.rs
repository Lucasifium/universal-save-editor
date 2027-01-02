//! Jaws Unleashed profiles (`PROFILE<number>.sav`): the points earned and the shark's upgrades.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Jaws Unleashed profile";
const LEN: usize = 7_604;
const NAME: usize = 4;
const POINTS: usize = 0x1C;
const MOST_POINTS: i64 = 99_999_999;
/// How each level went, and after it whether it is open.
const RESULTS: std::ops::Range<usize> = 0x20..0x44;

pub fn looks(d: &[u8]) -> bool {
    let name = d.get(NAME..NAME + 8);
    d.len() == LEN
        && le32(d, 0) == 0
        && le32(d, 0x0C) == 1
        && name.is_some_and(|n| n[0] >= b' ' && n.ends_with(&[0]) && n.iter().all(u8::is_ascii))
        && d[0x14..0x19].iter().all(|b| *b <= 4)
        && d[0x19..0x1C] == [0; 3]
        && d[RESULTS].iter().all(|b| *b <= 3)
        && d[RESULTS.end..RESULTS.end + 24].iter().all(|b| *b <= 1)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let name = d[NAME..NAME + 8].split(|b| *b == 0).next().unwrap_or(&[]);
    b.info(&["Shark", tx("Name")], String::from_utf8_lossy(name).trim());
    let now = i64::from(le32(d, POINTS));
    b.ranged(&["Shark", tx("Points")], POINTS, Kind::U32, 0, MOST_POINTS.max(now));
    b.info(&["Shark", tx("Levels finished")], d[RESULTS].iter().filter(|b| **b > 0).count());
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[4..9].copy_from_slice(b"- A -");
        d[0x0C] = 1;
        d[0x1C..0x20].copy_from_slice(&1_500u32.to_le_bytes());
        d[0x21] = 3;
        d
    }

    #[test]
    fn points() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Shark"]["Points"], &doc.view["Shark"]["Levels finished"]), (&1_500.into(), &1.into()));
        doc.set("/Shark/Points", MOST_POINTS.into()).unwrap();
        assert!(doc.set("/Shark/Points", (MOST_POINTS + 1).into()).is_err());
        assert_eq!(doc.to_bytes().unwrap()[0x1C..0x20], [0xFF, 0xE0, 0xF5, 0x05]);
        assert!(!looks(&vec![0; LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("PROFILE1.sav", &sample(), 30);
    }
}
