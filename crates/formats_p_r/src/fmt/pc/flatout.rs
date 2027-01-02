//! FlatOut driver profiles (`player001.sav`): the driver's name in UTF-16, twice, then the money.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "FlatOut save";
const LEN: usize = 0x2000;
const VERSION: u32 = 0x90;
/// The name in the list of drivers, and the driver's own.
const NAMES: [usize; 2] = [4, 0x62];
const NAME_LEN: usize = 16;
const NAME_SIZE: usize = 0x60;
const MONEY: usize = 0x84;
/// How far the career has come.
const CAREER: usize = 0x88;
const MOST_MONEY: i64 = 9_999_999;

fn name(d: &[u8]) -> Vec<u16> {
    d.chunks_exact(2).take(NAME_LEN).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN
        && le32(d, 0) == VERSION
        && le32(d, 0x44) == 0x0101_0000
        && d[NAME_SIZE] == 18
        && !name(&d[NAMES[0]..]).is_empty()
        && name(&d[NAMES[0]..]) == name(&d[NAMES[1]..])
        // A driver who has not begun a career has no amount yet.
        && le32(d, CAREER) != u32::MAX
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.info(&["Player", tx("Name")], String::from_utf16_lossy(&name(&d[NAMES[0]..])));
    let now = i64::from(le32(d, MONEY));
    b.ranged(&["Player", tx("Money")], MONEY, Kind::U32, 0, MOST_MONEY.max(now));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        for (at, v) in [(0, VERSION), (0x44, 0x0101_0000), (NAME_SIZE, 18), (MONEY, 28_829)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (i, c) in "Frank".encode_utf16().enumerate() {
            for at in NAMES {
                d[at + 2 * i..][..2].copy_from_slice(&c.to_le_bytes());
            }
        }
        d
    }

    #[test]
    fn money() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Player"]["Name"], &doc.view["Player"]["Money"]), (&"Frank".into(), &28_829.into()));
        doc.set("/Player/Money", MOST_MONEY.into()).unwrap();
        assert!(doc.set("/Player/Money", (MOST_MONEY + 1).into()).is_err());
        assert_eq!(doc.to_bytes().unwrap()[MONEY..MONEY + 4], [0x7F, 0x96, 0x98, 0]);
        let mut other = d;
        other[CAREER..CAREER + 4].fill(0xFF);
        assert!(!looks(&other));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("player001.sav", &sample(), 30);
    }
}
