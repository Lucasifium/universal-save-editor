//! The Bard's Tale (2004) saves (`RU0000` and up): `NXL`, a header, a 32-bit sum of every byte
//! from 0x14 on, then the name of the place and the Bard's own values at fixed places. The
//! layout was worked out from public saves.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "The Bard's Tale save";
const SIZE: usize = 65_556;
const SUM: usize = 0x10;
const BODY: usize = 0x14;

fn sum(d: &[u8]) -> [u8; 4] {
    d[BODY..].iter().fold(0u32, |a, b| a.wrapping_add(u32::from(*b))).to_le_bytes()
}

fn seal(d: &mut Vec<u8>) {
    let s = sum(d);
    d[SUM..BODY].copy_from_slice(&s);
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(b"NXL\0") && d[SUM..BODY] == sum(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a The Bard's Tale save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Experience"], 0x60, Kind::U32, 0, 2_000_000_000);
    b.ranged(&["Silver"], 0x6C, Kind::U32, 0, 999_999_999);
    b.ranged(&["Health"], 0x118, Kind::U16, 1, 32_767);
    b.ranged(&["Maximum health"], 0x11A, Kind::U16, 1, 32_767);
    b.ranged(&["Mana"], 0x120, Kind::U16, 0, 32_767);
    Ok(b.finish(KIND, Checksum::Custom(seal)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_and_seals() {
        let mut d = vec![7; SIZE];
        d[..4].copy_from_slice(b"NXL\0");
        assert!(!looks(&d));
        seal(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Silver", 5000.into()).unwrap();
        doc.set("/Health", 300.into()).unwrap();
        assert!(doc.set("/Health", 40_000.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(parse(&out).unwrap().view["Silver"], 5000);
        assert!(!looks(&out[..SIZE - 1]));
    }
}
