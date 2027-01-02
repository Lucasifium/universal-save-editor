//! BlazBlue: Centralfiction `bbsave.dat`: a sum of everything behind the first four bytes as
//! 16-bit numbers, "Save", the size and the values. The money stands where the public patches for
//! the PlayStation 3 game have it, without that file's 40 bytes more in front.

use super::super::bytes::{le16_or_0, le32_or_0, put16};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::tree::TreeDoc;

const KIND: &str = "BlazBlue: Centralfiction save";
const SIZE: usize = 362_680;
const MONEY: usize = 0xBBD0;
const MOST_MONEY: i64 = 9_999_999;

/// The sum of the 16-bit numbers with what runs over added at the low end, turned over.
fn sum(d: &[u8]) -> u16 {
    let all: u64 = d[4..].chunks_exact(2).map(|c| u64::from(le16_or_0(c, 0))).sum();
    // As with any such sum, 0 comes out only when everything is 0.
    !(all.checked_sub(1).map_or(0, |n| n % 0xFFFF + 1) as u16)
}

fn fix(d: &mut Vec<u8>) {
    let sum = sum(d);
    put16(d, 0, sum);
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[8..].starts_with(b"Save") && le32_or_0(d, 12) as usize == SIZE && le32_or_0(d, 0) == u32::from(sum(d))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(ODD.into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Player", "P$"], MONEY, Kind::U32, 0, MOST_MONEY);
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_money_changes_and_the_sum_follows() {
        let mut d = vec![0; SIZE];
        d[4..8].copy_from_slice(&[0x99, 0x6B, 0xE2, 0xB3]);
        d[8..16].copy_from_slice(b"Save\xB8\x88\x05\0");
        assert!(!looks(&d));
        fix(&mut d);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/P$", MOST_MONEY.into()).unwrap();
        assert!(looks(&doc.to_bytes().unwrap()));
        assert_eq!(sum(&[0, 0, 0, 0, 0xFF, 0xFF, 2, 0]), !2);
        crate::edit_fuzz::edits_hold(KIND, &d, 20);
    }
}
