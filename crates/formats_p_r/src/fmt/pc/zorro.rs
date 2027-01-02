//! Zorro The Chronicles `Slot<number>ZpSave.dat`: the Zorro Points of one save slot.

use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Zorro The Chronicles points";
/// The length of the version text, then "1.0" in UTF-16.
const HEAD: [u8; 12] = [8, 0, 0, 0, 0xFF, 0xFE, b'1', 0, b'.', 0, b'0', 0];
const POINTS: usize = 12;
const MOST: i64 = 999_999;

pub fn looks(d: &[u8]) -> bool {
    d.len() == POINTS + 4 && d.starts_with(&HEAD) && d[POINTS + 3] == 0
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let now = i64::from(super::super::bytes::le32(d, POINTS));
    let mut b = Builder::new(d);
    b.ranged(&["Save slot", tx("Zorro Points")], POINTS, Kind::I32, 0, MOST.max(now));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        [&HEAD[..], &28_298u32.to_le_bytes()].concat()
    }

    #[test]
    fn points() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Save slot"]["Zorro Points"], 28_298);
        doc.set("/Save slot/Zorro Points", MOST.into()).unwrap();
        assert!(doc.set("/Save slot/Zorro Points", (MOST + 1).into()).is_err());
        assert_eq!(doc.to_bytes().unwrap()[POINTS..], [0x3F, 0x42, 0x0F, 0]);
        assert!(!looks(&[0; 16]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Slot1ZpSave.dat", &sample(), 30);
    }
}
