//! Transport Tycoon, the first DOS version (`TRT*.SV1`): a title with a check of its own, then the
//! whole game packed as runs of bytes, then a checksum. Only the eight companies are read.

use super::super::bytes::{i32_at, le16, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::{dos_text, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Transport Tycoon save";
const TITLE: usize = 41;
/// The size of a game of this version once it is unpacked.
const SIZE: usize = 431_901;
const COMPANIES: usize = 0x2ADB6;
const COMPANY: usize = 0x332;
/// The name of the president is a number that an unused company doesn't have.
const PRESIDENT: usize = 10;
const MONEY: usize = 16;
const LOAN: usize = 20;
/// The highest in public saves.
const MOST_MONEY: i64 = 505_629_982;
const MOST_LOAN: i64 = 500_000;
/// Added to the checksum by this version; the Deluxe one adds another number.
const VERSION: u32 = 105_128;

fn title_sum(d: &[u8]) -> u16 {
    d.iter().fold(0u16, |a, b| a.wrapping_add((*b).into()).rotate_left(1)) ^ 0xAAAA
}

/// Every byte is added to the lowest byte alone, then all of it turns by three bits.
fn sum(d: &[u8]) -> u32 {
    d.iter().fold(0u32, |a, b| (a & !0xFF | u32::from((a as u8).wrapping_add(*b))).rotate_left(3)).wrapping_add(VERSION)
}

/// A count below zero is followed by the byte to repeat, another one by the bytes themselves.
fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(SIZE);
    let mut at = 0;
    while at < d.len() {
        let n = d[at] as i8;
        let many = usize::from(n.unsigned_abs()) + 1;
        if n < 0 {
            out.resize(out.len() + many, *d.get(at + 1)?);
            at += 2;
        } else {
            out.extend(d.get(at + 1..at + 1 + many)?);
            at += 1 + many;
        }
        if out.len() > SIZE {
            return None;
        }
    }
    (out.len() == SIZE).then_some(out)
}

fn pack(d: &[u8]) -> Vec<u8> {
    let same = |at: usize| d[at..].iter().take(128).take_while(|b| **b == d[at]).count();
    let mut out = vec![];
    let mut at = 0;
    while at < d.len() {
        let n = same(at);
        if n > 1 {
            out.extend([(1 - n as i16) as u8, d[at]]);
            at += n;
            continue;
        }
        let end = (at + 1..d.len().min(at + 128)).find(|i| same(*i) > 2).unwrap_or(d.len().min(at + 128));
        out.push((end - at - 1) as u8);
        out.extend(&d[at..end]);
        at = end;
    }
    out
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    if unpack(&outer[TITLE..outer.len() - 4]).as_deref() == Some(inner) {
        return outer.to_vec();
    }
    let mut out = [&outer[..TITLE], &pack(inner)].concat();
    out.extend(sum(&out).to_le_bytes());
    out
}

pub fn looks(d: &[u8]) -> bool {
    (10_000..1_000_000).contains(&d.len()) && title_sum(&d[..TITLE - 2]) == le16(d, TITLE - 2) && sum(&d[..d.len() - 4]) == le32(d, d.len() - 4)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let game = unpack(d.get(TITLE..d.len().saturating_sub(4)).ok_or(ODD)?).ok_or(ODD)?;
    let mut b = Builder::new(&game);
    b.inside(d, put);
    b.info(&["Game", tx("Save name")], dos_text(&d[..TITLE - 2]).unwrap_or_default());
    for i in 0..8 {
        let at = COMPANIES + i * COMPANY;
        if le16(&game, at + PRESIDENT) == 0 {
            continue;
        }
        let name = format!("Company {}", i + 1);
        let (money, loan) = (i32_at(&game, at + MONEY).unwrap_or(0), i32_at(&game, at + LOAN).unwrap_or(0));
        b.ranged(&["Companies", &name, tx("Money")], at + MONEY, Kind::I32, i64::from(money).min(0), MOST_MONEY);
        b.ranged(&["Companies", &name, tx("Loan")], at + LOAN, Kind::I32, 0, MOST_LOAN.max(loan.into()));
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::super::super::bytes::put32;
    use super::*;

    fn sample() -> Vec<u8> {
        let mut game = vec![0; SIZE];
        for (i, b) in game[..4_000].iter_mut().enumerate() {
            *b = (i * i / 7) as u8;
        }
        for (i, money) in [88_000u32, 40_000].into_iter().enumerate() {
            let at = COMPANIES + i * COMPANY;
            game[at + PRESIDENT] = 9;
            put32(&mut game, at + MONEY, money);
            put32(&mut game, at + LOAN, 100_000);
        }
        let mut d = b"Coal Lines, 1950".to_vec();
        d.resize(TITLE - 2, 0);
        d.extend(title_sum(&d).to_le_bytes());
        d.extend(pack(&game));
        d.extend(sum(&d).to_le_bytes());
        // Long enough to count as a save.
        assert!(looks(&d), "{}", d.len());
        assert_eq!(unpack(&d[TITLE..d.len() - 4]).unwrap(), game);
        d
    }

    #[test]
    fn money_changes() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Companies"].as_object().unwrap().len(), 2);
        doc.set("/Companies/Company 1/Money", 5_000_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let again = parse(&out).unwrap();
        assert_eq!(again.view["Companies"]["Company 1"]["Money"], 5_000_000);
        assert_eq!(again.view["Companies"]["Company 2"], doc.view["Companies"]["Company 2"]);
        let mut broken = d;
        broken[5_000] ^= 1;
        assert!(!looks(&broken));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 10);
    }
}
