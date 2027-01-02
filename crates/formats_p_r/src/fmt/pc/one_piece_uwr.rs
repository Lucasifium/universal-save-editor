//! One Piece Unlimited World Red saves (`user<number>_save_data.bin`): a table of values, each
//! under the hash of its name.

use super::super::bytes::{le16, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "One Piece Unlimited World Red save";
const FIRST: usize = 12;
const ROW: usize = 16;
/// A whole number kept in the row itself.
const WHOLE: u32 = 8;
const BERRIES: u32 = 0x236E_561A;
const SECONDS: u32 = 0x72EC_1764;
const MOST: i64 = 99_999_999;

fn value(d: &[u8], key: u32) -> Option<usize> {
    let rows = le16(d, 10) as usize;
    let at = (0..rows).map(|i| FIRST + ROW * i).find(|at| le32(d, *at) == key)?;
    (le32(d, at + 4) == WHOLE).then_some(at + 8)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"jPRM") && d.len() > FIRST && le16(d, 8) == 0 && FIRST + ROW * le16(d, 10) as usize <= d.len()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let at = value(d, BERRIES).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["Straw Hats", tx("Berries")], at, Kind::U32, 0, MOST.max(le32(d, at).into()));
    if let Some(at) = value(d, SECONDS) {
        b.info(&["Straw Hats", tx("Minutes played")], le32(d, at) / 60);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"jPRM\0\0\0\0\0\0\x03\0".to_vec();
        for (key, v) in [(5, 1), (SECONDS, 7_200), (BERRIES, 350_000)] {
            for n in [key, WHOLE, v, 0] {
                d.extend(n.to_le_bytes());
            }
        }
        d
    }

    #[test]
    fn berries() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Straw Hats"]["Minutes played"], 120);
        doc.set("/Straw Hats/Berries", MOST.into()).unwrap();
        assert!(doc.set("/Straw Hats/Berries", (MOST + 1).into()).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Straw Hats"]["Berries"], MOST);
        assert!(!looks(&d[..40]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("user0_save_data.bin", &sample(), 30);
    }
}
