//! The Journeyman Project saves (`*.JSG`): the energy left in the suit, out of a million.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "The Journeyman Project save";
const LEN: usize = 11_454;
const ENERGY: usize = 8;
const FULL: i64 = 1_000_000;
/// The start of a table that is the same in every save.
const TABLE: usize = 0xBE;
const ROWS: [[u8; 6]; 4] = [[1, 0, 1, 0, 0, 0], [1, 0, 1, 0, 1, 0], [1, 0, 1, 0, 2, 0], [1, 0, 1, 0, 3, 0]];

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && d[..2] == [1, 5] && (1..=FULL).contains(&i64::from(le32(d, ENERGY))) && ROWS.iter().enumerate().all(|(i, r)| d[TABLE + 8 * i..].starts_with(r))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["Agent", tx("Energy")], ENERGY, Kind::U32, 1, FULL);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[..2].copy_from_slice(&[1, 5]);
        d[ENERGY..ENERGY + 4].copy_from_slice(&689_474u32.to_le_bytes());
        for (i, r) in ROWS.iter().enumerate() {
            d[TABLE + 8 * i..][..6].copy_from_slice(r);
        }
        d
    }

    #[test]
    fn energy() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Agent"]["Energy"], 689_474);
        doc.set("/Agent/Energy", FULL.into()).unwrap();
        assert!(doc.set("/Agent/Energy", (FULL + 1).into()).is_err());
        assert_eq!(doc.to_bytes().unwrap()[ENERGY..ENERGY + 4], [0x40, 0x42, 0x0F, 0]);
        assert!(!looks(&vec![0; LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("START.JSG", &sample(), 30);
    }
}
