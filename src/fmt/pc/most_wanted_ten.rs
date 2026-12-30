//! America's 10 Most Wanted saves (`Save<number>.aww`): the score, and the score that the level
//! began with.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "America's 10 Most Wanted save";
const LEN: usize = 9_924;
const SCORE: usize = 8;
/// The counts at the start of the level: the same three values as those from 4 on.
const BEFORE: usize = 0x110;
/// The highest in public saves.
const MOST_SCORE: i64 = 28_268_000;

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN
        && le32(d, 0) == 8
        && (0..3).all(|i| le32(d, BEFORE + 4 * i) <= le32(d, 4 + 4 * i))
        && [0x20, 0x28, 0x34, 0x38, 0x3C, 0x10C].iter().all(|at| le32(d, *at) == 0)
        && le32(d, 0x2C) == 1
        && d[LEN - 12..].starts_with(&[0xFF; 8])
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let (now, before) = (i64::from(le32(d, SCORE)), i64::from(le32(d, BEFORE + 4)));
    b.ranged(&["Agent", tx("Score")], SCORE, Kind::U32, before, MOST_SCORE.max(now));
    b.info(&["Agent", tx("Score when the level began")], before);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        for (at, v) in [(0, 8u32), (4, 5_163), (SCORE, 3_268_000), (0xC, 221), (0x2C, 1), (BEFORE, 4_141), (BEFORE + 4, 2_268_000), (BEFORE + 8, 154)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        d[LEN - 12..LEN - 4].fill(0xFF);
        d
    }

    #[test]
    fn score() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Agent"]["Score"], &doc.view["Agent"]["Score when the level began"]), (&3_268_000.into(), &2_268_000.into()));
        assert!(doc.set("/Agent/Score", 2_267_999.into()).is_err());
        doc.set("/Agent/Score", 5_000_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out) && le32(&out, SCORE) == 5_000_000);
        assert!(!looks(&vec![0; LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Save4.aww", &sample(), 30);
    }
}
