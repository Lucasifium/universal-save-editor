//! Railroad Tycoon II saves: `.GAM` of the first release and `.GM2` of The Second Century, Gold
//! and Platinum. The map comes first, and somewhere behind it are the companies, one record
//! each: the company's number, its name, its bonds (how much, when due, the interest) and further
//! on its balance sheets as 64-bit floats, this year's first. A sheet is eight amounts: the cash,
//! four kinds of property, stock, what is owed and what is left for the shareholders.

use super::bytes::{i32_at, u32_at, u64_at};
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use memchr::memmem;

pub const KIND: &str = "Railroad Tycoon II save";
/// The first number of a save, and how far a company's balance sheets are from its name.
const EDITIONS: [(u32, usize); 2] = [(0x233C, 0x1248), (0x2348, 0x4762)];
const SHEET: usize = 64;
const BONDS: usize = 64;
/// The most a company has in a public save.
const CASH_MOST: i64 = 3_381_143;

fn sheets(d: &[u8]) -> Option<usize> {
    let edition = u32_at(d, 0)?;
    EDITIONS.iter().find(|e| e.0 == edition).map(|e| e.1)
}

/// The name of the company at `at`, when there is one.
fn company(d: &[u8], at: usize, sheets: usize) -> Option<&str> {
    let name = d.get(at..at + 31)?;
    let len = memchr::memchr(0, name).filter(|&n| n > 2)?;
    let name = std::str::from_utf8(&name[..len]).ok().filter(|n| n.bytes().all(|b| (b' '..0x7F).contains(&b)))?;
    let bond = |k: usize| {
        let (sum, due) = (i32_at(d, at + BONDS + k * 12)?, i32_at(d, at + BONDS + 4 + k * 12)?);
        (sum == 0 && due == 0 || (1800..2300).contains(&due) && (500..=100_000_000).contains(&sum) && sum % 500 == 0).then_some(())
    };
    (0..6).try_for_each(bond)?;
    let mut any = false;
    for year in 0..2 {
        for i in 0..8 {
            let v = f64::from_bits(u64_at(d, at + sheets + year * SHEET + i * 8)?);
            let sign = match i {
                1..=5 => v >= 0.0,
                6 => v <= 0.0,
                _ => true,
            };
            if !sign || !(v == 0.0 || (1e-6..1e11).contains(&v.abs())) {
                return None;
            }
            any |= v != 0.0;
        }
    }
    any.then_some(name)
}

/// Every company: its name and where the cash is.
fn companies(d: &[u8]) -> Vec<(&str, usize)> {
    let Some(sheets) = sheets(d) else { return vec![] };
    // The number is followed by three zeros and the name's capital letter.
    memmem::find_iter(d, &[0; 3])
        .filter(|&at| at > 0 && (1..=40).contains(&d[at - 1]) && d.get(at + 3).is_some_and(u8::is_ascii_uppercase))
        .filter_map(|at| Some((company(d, at + 3, sheets)?, at + 3 + sheets)))
        .take(64)
        .collect()
}

pub fn looks(d: &[u8]) -> bool {
    !companies(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    let mut names = vec![];
    for (name, at) in companies(d) {
        b.ranged(&["Company cash", &unique(&mut names, name)], at, Kind::F64Int, 0, CASH_MOST);
    }
    if b.is_empty() {
        return Err("the save has no railroad company".into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample(edition: usize) -> Vec<u8> {
        let (mark, sheets) = EDITIONS[edition];
        let company = |id: u32, name: &str, cash: f64| {
            let mut c = vec![0; 4 + sheets + 2 * SHEET + 40];
            c[..4].copy_from_slice(&id.to_le_bytes());
            c[4..4 + name.len()].copy_from_slice(name.as_bytes());
            c[4 + BONDS..][..8].copy_from_slice(&[500_000i32.to_le_bytes(), 1892i32.to_le_bytes()].concat());
            for (i, v) in [cash, 6_038_700.0, 0.0, 5_722_674.0, 0.0, 0.0, -50_000.0, -9_000_000.0].into_iter().enumerate() {
                c[4 + sheets + i * 8..][..8].copy_from_slice(&v.to_le_bytes());
            }
            c
        };
        [mark.to_le_bytes().to_vec(), b"MAP\0".to_vec(), vec![0; 5], company(1, "Great Western", 440_888.5), company(2, "Dawson & Eagle", -175_448.25)].concat()
    }

    #[test]
    fn company_cash_changes_in_both_editions() {
        for edition in 0..2 {
            let d = sample(edition);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Company cash"].as_object().unwrap().len(), 2);
            doc.set("/Company cash/Great Western", json!(3_000_000)).unwrap();
            doc.set("/Company cash/Dawson & Eagle", json!(0)).unwrap();
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(again.view["Company cash"], json!({"Great Western": 3_000_000, "Dawson & Eagle": 0}));
            for cut in [0, 3, 40, 200, d.len() / 2, d.len() - 41] {
                looks(&d[..cut]);
            }
            crate::edit_fuzz::edits_hold("save.GAM", &d, 20);
        }
    }
}
