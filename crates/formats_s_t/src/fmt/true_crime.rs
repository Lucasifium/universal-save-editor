//! True Crime: New York City saves (`slot00` and on, no extension): 3,568 bytes without a check
//! value, with the money near the start.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "True Crime New York City save";
const SIZE: usize = 3568;
const MONEY: usize = 16;
const EARNED: usize = 20;
/// The rank, and the one before it.
const RANK: usize = 48;
/// Two numbers that are the same in every save.
const MARK: usize = 2216;

const MONEY_MOST: i64 = OPEN;

fn le(d: &[u8], at: usize) -> i64 {
    i32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")).into()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE
        && d[MARK..].starts_with(b"\0\0\x46\x42\0\0\x46\x42")
        && (1..=8).contains(&le(d, RANK))
        && le(d, RANK + 4) == le(d, RANK) + 1
        && [MONEY, EARNED].iter().all(|&at| (0..=MONEY_MOST).contains(&le(d, at)))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a True Crime: New York City save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Marcus", "Money earned"], le(d, EARNED));
    b.ranged(&["Marcus", "Money"], MONEY, Kind::I32, 0, MONEY_MOST);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_changes() {
        let mut d = vec![0; SIZE];
        d[MARK..MARK + 8].copy_from_slice(b"\0\0\x46\x42\0\0\x46\x42");
        d[MONEY..MONEY + 4].copy_from_slice(&1000i32.to_le_bytes());
        (d[RANK], d[RANK + 4]) = (5, 6);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Marcus/Money", 5_000_000_000i64.into()).is_err());
        doc.set("/Marcus/Money", 9_999_999.into()).unwrap();
        d[MONEY..MONEY + 4].copy_from_slice(&9_999_999i32.to_le_bytes());
        assert_eq!(doc.to_bytes().unwrap(), d);
        d[RANK + 4] = 5;
        assert!(!looks(&d));
    }
}
