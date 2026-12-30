//! V.I.P. saves (`vip<number>.sav`): the score.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "V.I.P. save";
const LEN: usize = 1_064;
const SCORE: usize = 0x40;
const WHOLE: usize = 0x6C;
/// The scores to beat, eight bytes each: the points and the number of the row.
const TABLE: usize = 0x70;
/// The highest in public saves.
const MOST: i64 = 9_131_600;

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN
        && d[0] <= 1
        && d[3] == b':'
        && [1, 2, 4, 5].iter().all(|i| d[*i].is_ascii_digit())
        && d[0x28..0x30] == [0x50, 3, 0, 0, 1, 0, 5, 5]
        && (0..10).all(|i| le32(d, TABLE + 8 * i) == 1_000 && d[TABLE + 8 * i + 6] == i as u8)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    for (label, at) in [(tx("Score"), SCORE), (tx("Total score"), WHOLE)] {
        b.ranged(&["Score", label], at, Kind::U32, 0, MOST.max(le32(d, at).into()));
    }
    b.info(&["Score", tx("Time")], String::from_utf8_lossy(&d[1..6]));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[1..6].copy_from_slice(b"01:48");
        d[0x28..0x30].copy_from_slice(&[0x50, 3, 0, 0, 1, 0, 5, 5]);
        for i in 0..10 {
            d[TABLE + 8 * i..TABLE + 8 * i + 2].copy_from_slice(&1_000u16.to_le_bytes());
            d[TABLE + 8 * i + 6] = i as u8;
        }
        d[SCORE..SCORE + 4].copy_from_slice(&5_082_800u32.to_le_bytes());
        d
    }

    #[test]
    fn score() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Score/Score", MOST.into()).unwrap();
        assert!(doc.set("/Score/Score", (MOST + 1).into()).is_err());
        assert_eq!(le32(&doc.to_bytes().unwrap(), SCORE), MOST as u32);
        assert!(!looks(&vec![0; LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("vip0.sav", &sample(), 30);
    }
}
