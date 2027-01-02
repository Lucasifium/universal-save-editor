//! Need for Speed: Underground (2003) profiles (`.ugd`, 63,123 bytes): a short head with the save's
//! name and time, then the profile, closed by its Adler-32. The bank account is three numbers: the
//! money in hand, everything earned and everything spent, and the first is the second less the third.
//! Profiles changed with a trainer hold three that disagree, so only the money is written.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::adler32;
use super::unreal_package::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "Need for Speed: Underground save";
const SIZE: usize = 63_123;
const PROFILE: usize = 0x2F;
const SUM: usize = SIZE - 4;
const TIME: usize = 0x16;
const MONEY: usize = 0x767B;
const EARNED: usize = MONEY + 4;
const SPENT: usize = MONEY + 8;
const MOST: i64 = OPEN;

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(&[0x13, 0, 0, 0]) && d[TIME + 2] == b':' && u32_at(d, SUM) == Some(adler32(&d[PROFILE..SUM]))
}

fn seal(d: &mut Vec<u8>) {
    let sum = adler32(&d[PROFILE..SUM]);
    d[SUM..].copy_from_slice(&sum.to_le_bytes());
}

fn text(d: &[u8]) -> String {
    d.iter().take_while(|c| **c != 0).map(|c| if c.is_ascii_graphic() || *c == b' ' { char::from(*c) } else { '?' }).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(Checksum, "This is not a profile of Need for Speed: Underground, or its checksum doesn't match").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Save", "Name"], text(&d[4..12]));
    b.info(&["Save", "Date"], text(&d[TIME..TIME + 16]));
    let now = u32_at(d, MONEY).map_or(0, |v| i64::from(v as i32));
    b.ranged(&["Player", "Money"], MONEY, Kind::I32, now.min(0), now.max(MOST));
    b.info(&["Player", "Money earned"], u32_at(d, EARNED));
    b.info(&["Player", "Money spent"], u32_at(d, SPENT));
    Ok(b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[0] = 0x13;
        d[4..8].copy_from_slice(b"auto");
        d[TIME..TIME + 16].copy_from_slice(b"12:49 24.10.2018");
        for (at, v) in [(MONEY, 2000u32), (EARNED, 10_000), (SPENT, 8000)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        seal(&mut d);
        d
    }

    #[test]
    fn money_changes_and_the_checksum_follows() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Date").unwrap(), "12:49 24.10.2018");
        assert_eq!(doc.view.pointer("/Player/Money").unwrap(), 2000);
        assert!(doc.set("/Player/Money", (-1).into()).is_err());
        doc.set("/Player/Money", 75_000.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view.pointer("/Player/Money").unwrap(), 75_000);
        let mut bad = d;
        bad[0x9000] = 1;
        assert!(!looks(&bad));
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("auto.ugd", &sample(), 10);
    }
}
