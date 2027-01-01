//! RollerCoaster Tycoon (1, with Added Attractions and Loopy Landscapes) saved games (`.SV4`).
//! The whole file is run-length packed (a byte under 128 copies that many plus one bytes, a byte
//! from 129 repeats the next byte `257 - n` times) and followed by four more bytes. The packed
//! data is a fixed 2,065,676-byte park record. Field positions follow OpenRCT2's `S4` structure
//! (GPL-3.0; see THIRD_PARTY_NOTICES.md). Money is kept in tenths of a currency unit.
//!
//! The four bytes after the packed data are a checksum of it: every byte is added into the low
//! byte of a 32-bit sum, which is then rotated left by 3, and a number that depends on the game
//! version is added (OpenRCT2 tells the versions apart by it). After an edit the sum is taken
//! again and the same number added.
//!
//! The park record also checks its own money: the cash a second time, scrambled, a number worked
//! out from the cash and both loans, and the cash less the loan and everything the monthly
//! income and spending table adds up to.

use super::bytes::{i32_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use super::sv6::{rle_decode, rle_encode};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "RollerCoaster Tycoon save";
const SIZE: usize = 2_065_676;
const CASH: usize = 0x19_8834;
const LOAN: usize = 0x19_8838;
const FEE: usize = 0x19_8840;
const MAX_LOAN: usize = 0x19_9548;
const LOAN_CHECK: usize = 0x19_9C1C;
const BOOKS_CHECK: usize = 0x19_9C28;
const CASH_AGAIN: usize = 0x19_9C50;
/// Fourteen kinds of income and spending for each of sixteen months.
const BOOKS: usize = 0x19_8CA0;
const BOOKS_LEN: usize = 14 * 16;

/// What the three checks of the park's money should hold, each with its place.
fn checks(d: &[u8]) -> Option<[(usize, u32); 3]> {
    let (cash, loan, most) = (u32_at(d, CASH)?, u32_at(d, LOAN)?, u32_at(d, MAX_LOAN)?);
    let v = 0x0070_093A_u32.wrapping_sub(cash).rotate_right(5);
    let loans = v.wrapping_sub(loan).rotate_right(7).wrapping_add(most).rotate_right(3);
    let mut books = cash.wrapping_sub(loan);
    for i in 0..BOOKS_LEN {
        books = books.wrapping_sub(u32_at(d, BOOKS + 4 * i)?);
    }
    Some([(LOAN_CHECK, loans), (BOOKS_CHECK, books), (CASH_AGAIN, cash.rotate_right(13) ^ 0xF4EC_9621)])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    /// The stored checksum less the sum of the packed data.
    version: u32,
    original: Arc<Vec<u8>>,
    file: Arc<Vec<u8>>,
}

fn sum(packed: &[u8]) -> u32 {
    packed.iter().fold(0, |s: u32, &b| (s & !0xFF | u32::from((s as u8).wrapping_add(b))).rotate_left(3))
}

/// Cheap test before any unpacking.
pub fn maybe(d: &[u8]) -> bool {
    d.len() > 1_000 && d.len() < 4_000_000
}

/// Most cash or loan the screen takes, in whole units: the file is recognised by cash and loan
/// (in tenths) staying under a billion, so more would no longer open as this save.
const MONEY_MAX: i64 = 99_999_999;

fn plausible(inner: &[u8]) -> bool {
    inner.len() == SIZE
        && matches!(i32_at(inner, CASH), Some(c) if c.abs() < 1_000_000_000)
        && matches!(i32_at(inner, LOAN), Some(l) if (0..=1_000_000_000).contains(&l))
        && matches!(inner.get(FEE..FEE + 2), Some(f) if u16::from_le_bytes([f[0], f[1]]) <= 3_000)
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    if !maybe(d) {
        return None;
    }
    let body = d.len() - 4;
    let inner = rle_decode(&d[..body])?;
    if !plausible(&inner) {
        return None;
    }
    let version = u32::from_le_bytes(d[body..].try_into().ok()?).wrapping_sub(sum(&d[..body]));
    Some((Packed { version, original: Arc::new(inner.clone()), file: Arc::new(d.to_vec()) }, inner))
}

pub fn close(p: &Packed, data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() != SIZE {
        return Err(problem!(Damaged, "the park data has the wrong size").into());
    }
    if data == p.original.as_slice() {
        return Ok((*p.file).clone());
    }
    // A check that held when the park was opened is made to hold again.
    let mut data = data.to_vec();
    if let (Some(before), Some(now)) = (checks(&p.original), checks(&data)) {
        for ((at, was), (_, new)) in before.into_iter().zip(now) {
            if u32_at(&p.original, at) == Some(was) {
                data[at..at + 4].copy_from_slice(&new.to_le_bytes());
            }
        }
    }
    let mut out = rle_encode(&data);
    let check = sum(&out).wrapping_add(p.version);
    out.extend_from_slice(&check.to_le_bytes());
    Ok(out)
}

pub fn looks(d: &[u8]) -> bool {
    plausible(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !plausible(d) {
        return Err(problem!(OtherFile, "not a RollerCoaster Tycoon save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Park", "Cash"], CASH, Kind::TenthsI32, -100_000, MONEY_MAX);
    // A loan is never below zero (and the file would no longer be recognised).
    b.ranged(&["Park", "Bank loan"], LOAN, Kind::TenthsI32, 0, MONEY_MAX);
    b.ranged(&["Park", "Maximum loan"], MAX_LOAN, Kind::TenthsI32, 0, MONEY_MAX);
    b.ranged(&["Park", "Entrance fee (tenths of a unit)"], FEE, Kind::I16, 0, 3_000);
    let note = crate::i18n::tx("Close the game first. Cash, loan and fees are in whole currency units with one decimal (the game keeps tenths). A scenario you play for a score may not record it after its cash was changed.");
    Ok(b.finish(KIND, Checksum::None).with_note(note))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn park() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        d[CASH..CASH + 4].copy_from_slice(&176_226i32.to_le_bytes());
        d[LOAN..LOAN + 4].copy_from_slice(&150_000i32.to_le_bytes());
        d[FEE..FEE + 2].copy_from_slice(&400u16.to_le_bytes());
        d[MAX_LOAN..MAX_LOAN + 4].copy_from_slice(&200_000i32.to_le_bytes());
        d.iter_mut().skip(100).take(3000).enumerate().for_each(|(i, b)| *b = (i % 251) as u8);
        d
    }

    fn file(inner: &[u8]) -> Vec<u8> {
        let mut f = rle_encode(inner);
        f.extend_from_slice(&sum(&f).wrapping_add(120_001).to_le_bytes());
        f
    }

    #[test]
    fn reads_edits_and_sums_again() {
        let f = file(&park());
        let (p, inner) = open(&f).unwrap();
        let mut doc = parse(&inner).unwrap();
        assert_eq!(doc.view.pointer("/Park/Cash"), Some(&serde_json::json!(17622.6)));
        assert_eq!(doc.view.pointer("/Park/Maximum loan"), Some(&serde_json::json!(20000.0)));
        assert_eq!(close(&p, &doc.to_bytes().unwrap()).unwrap(), f);
        doc.set("/Park/Cash", serde_json::json!(99999.5)).unwrap();
        let out = close(&p, &doc.to_bytes().unwrap()).unwrap();
        let (packed, check) = out.split_at(out.len() - 4);
        assert_eq!(check, sum(packed).wrapping_add(120_001).to_le_bytes());
        let (_, again) = open(&out).unwrap();
        assert_eq!(i32_at(&again, CASH), Some(999_995));
        assert_eq!(i32_at(&again, LOAN), Some(150_000));
    }

    #[test]
    fn the_checks_of_the_money_follow_it() {
        let mut d = park();
        d[BOOKS..BOOKS + 4].copy_from_slice(&(-500i32).to_le_bytes());
        for (at, n) in checks(&d).unwrap() {
            d[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        assert_eq!(i32_at(&d, BOOKS_CHECK), Some(176_226 - 150_000 + 500));
        let (p, inner) = open(&file(&d)).unwrap();
        let mut doc = parse(&inner).unwrap();
        doc.set("/Park/Cash", serde_json::json!(5000.0)).unwrap();
        doc.set("/Park/Bank loan", serde_json::json!(100.0)).unwrap();
        let (_, again) = open(&close(&p, &doc.to_bytes().unwrap()).unwrap()).unwrap();
        for (at, n) in checks(&again).unwrap() {
            assert_eq!(u32_at(&again, at), Some(n), "{at:#x}");
        }
        assert_eq!(u32_at(&again, CASH_AGAIN), Some(50_000u32.rotate_right(13) ^ 0xF4EC_9621));
        // A park whose checks did not hold keeps them as they were.
        let (p, inner) = open(&file(&park())).unwrap();
        let mut doc = parse(&inner).unwrap();
        doc.set("/Park/Cash", serde_json::json!(5000.0)).unwrap();
        let (_, again) = open(&close(&p, &doc.to_bytes().unwrap()).unwrap()).unwrap();
        assert_eq!(u32_at(&again, CASH_AGAIN), Some(0));
    }

    #[test]
    fn money_ends_still_open_as_a_park() {
        let f = file(&park());
        let (p, inner) = open(&f).unwrap();
        let mut doc = parse(&inner).unwrap();
        for bad in [-1.0, -100_000.0, 200_000_000.0] {
            assert!(doc.set("/Park/Bank loan", serde_json::json!(bad)).is_err(), "loan {bad}");
        }
        assert!(doc.set("/Park/Cash", serde_json::json!(200_000_000.0)).is_err());
        for (field, v) in [("Bank loan", 0.0), ("Bank loan", 99_999_999.0), ("Cash", 99_999_999.0), ("Cash", -100_000.0)] {
            let mut d = parse(&inner).unwrap();
            d.set(&format!("/Park/{field}"), serde_json::json!(v)).unwrap();
            let out = close(&p, &d.to_bytes().unwrap()).unwrap();
            assert!(open(&out).is_some(), "{field} = {v} no longer opens");
        }
    }

    #[test]
    fn other_files_are_not_a_park() {
        assert!(open(&vec![0u8; 6_000]).is_none());
        assert!(!looks(&[0u8; 100]));
    }

    /// `SV4_SAVE=<file.SV4> cargo test --lib sv4 -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_save_round_trips() {
        let Ok(p) = std::env::var("SV4_SAVE") else { return };
        let f = std::fs::read(p).unwrap();
        let (pk, inner) = open(&f).unwrap();
        let doc = parse(&inner).unwrap();
        println!("{}", doc.view);
        assert_eq!(close(&pk, &doc.to_bytes().unwrap()).unwrap(), f);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("park", &park(), 30);
    }
}
