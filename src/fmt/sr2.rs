//! Saints Row 2 (`.bbsave`): a memory image of the game, 240,472 bytes, uncompressed.
//!
//! The first four bytes are a CRC-32 (zero start, no final inversion) of everything after them,
//! counted over the game's whole 0x3AC00-byte buffer: its last 168 bytes are zeros the file
//! leaves out. The field places are facts from the SR2-Decomp analysis notes.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Saints Row 2 save";
const SIZE: usize = 0x3AB58;
const BUFFER: usize = 0x3AC00;
const VERSION: u32 = 0x6C;

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

fn crc(d: &[u8]) -> u32 {
    let zeros = std::iter::repeat(&0u8).take(BUFFER - SIZE);
    d[4..SIZE].iter().chain(zeros).fold(0, |c, &b| (0..8).fold(c ^ u32::from(b), |c, _| (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())))
}

fn fix(d: &mut Vec<u8>) {
    let c = crc(d);
    d[..4].copy_from_slice(&c.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() != SIZE || u32_at(d, 4) != VERSION || u32_at(d, 0) != crc(d) {
        return None;
    }
    let mut b = Builder::new(d);
    // The game holds cash between -20 and 20 million dollars.
    b.ranged(&["Player", "Cash"], 0xB4, Kind::CentsI32, 0, 20_000_000);
    b.info(&["Player", "Completed (%)"], u32_at(d, 0x78));
    Some(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cash_is_edited_and_the_checksum_follows() {
        let mut d = vec![0u8; SIZE];
        d[4] = VERSION as u8;
        d[0x78] = 40;
        d[0xB4..0xB8].copy_from_slice(&4_262_275i32.to_le_bytes());
        assert!(parse(&d).is_none(), "wrong checksum");
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Player/Cash"), Some(&json!(42622.75)));
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Player/Cash", json!(20_000_001)).is_err());
        doc.set("/Player/Cash", json!(1_000_000)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view.pointer("/Player/Cash"), Some(&json!(1_000_000.0)));
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 4 + 4);
    }
}
