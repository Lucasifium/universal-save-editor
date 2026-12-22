//! SimCity 4 city files (`City - <name>.sc4`).
//!
//! A Maxis DBPF 1.0 package with a 7.0 index: 20-byte entries (type, group, instance, offset,
//! size). One resource, the budget simulator, starts with its size, a checksum, an object id and
//! a version, then the city's funds as two equal 64-bit numbers. The region view resource holds
//! the names and the population shown on the region map.
//!
//! An edited budget goes at the end of the file, packed again the way the package's directory of
//! packed resources says it is, and the index points there. The game's own saves leave gaps too.

use super::dbpf::qfs;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "SimCity 4 city";
const BUDGET: u32 = 0xE990_BE01;
const REGION_VIEW: u32 = 0xCA02_7EDB;
const FUNDS: usize = 14;

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"DBPF") && u32_at(d, 4) == Some(1) && u32_at(d, 32) == Some(7) && matches!(u32_at(d, 60), Some(0 | 1)) && find(d, BUDGET).is_some()
}

/// Where the index entry of a resource is, with the resource's place and size.
fn find(d: &[u8], kind: u32) -> Option<(usize, usize, usize)> {
    let (count, at) = (u32_at(d, 36)? as usize, u32_at(d, 40)? as usize);
    if u32_at(d, 44)? as usize != count.checked_mul(20)? {
        return None;
    }
    let mut hits = (0..count).map(|i| at + 20 * i).filter(|&e| u32_at(d, e) == Some(kind));
    let entry = hits.next()?;
    let (from, size) = (u32_at(d, entry + 12)? as usize, u32_at(d, entry + 16)? as usize);
    (hits.next().is_none() && from.checked_add(size)? <= d.len()).then_some((entry, from, size))
}

fn packed(raw: &[u8]) -> bool {
    raw.get(4..6) == Some(&[0x10, 0xFB])
}

fn resource(d: &[u8], kind: u32) -> Option<Vec<u8>> {
    let (_, from, size) = find(d, kind)?;
    let raw = &d[from..from + size];
    if packed(raw) { qfs(&raw[4..]) } else { Some(raw.to_vec()) }
}

/// QFS data that only holds plain runs, with the packed size the package puts in front.
fn store(plain: &[u8]) -> Vec<u8> {
    let mut out = vec![0; 4];
    out.extend([0x10, 0xFB]);
    out.extend(&(plain.len() as u32).to_be_bytes()[1..]);
    let (runs, rest) = plain.split_at(plain.len() & !3);
    for run in runs.chunks(112) {
        out.push(0xE0 | (run.len() / 4 - 1) as u8);
        out.extend(run);
    }
    out.push(0xFC | rest.len() as u8);
    out.extend(rest);
    let size = out.len() as u32;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}

fn put_back(d: &[u8], budget: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    let Some((entry, from, size)) = find(d, BUDGET) else { return out };
    let body = if packed(&d[from..from + size]) { store(budget) } else { budget.to_vec() };
    let at = out.len() as u32;
    out[entry + 12..entry + 16].copy_from_slice(&at.to_le_bytes());
    out[entry + 16..entry + 20].copy_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

/// CRC-32 with the bits taken high end first and no final flip, over what follows it.
fn sum(b: &[u8]) -> u32 {
    !super::crc32_bzip2(&b[8..])
}

fn seal(b: &mut Vec<u8>) {
    let s = sum(b);
    b[4..8].copy_from_slice(&s.to_le_bytes());
}

/// The names and population the region map shows.
fn about(b: &mut Builder, r: &[u8]) -> Option<()> {
    let version = u16::from_le_bytes(r.get(2..4)?.try_into().ok()?);
    for (name, at) in [("Residents", 20), ("Commercial jobs", 24), ("Industrial jobs", 28)] {
        b.info(&["City", name], u32_at(r, at)?);
    }
    // A float since 1.10, the mayor rating since 1.11, then stars, a flag, an id and five numbers.
    let mut at = 32 + if version > 9 { 4 } else { 0 } + usize::from(version > 10) + 2 + 4 + 20 + 1;
    let mut text = || {
        let n = u32_at(r, at)? as usize;
        at += 4 + n;
        std::str::from_utf8(r.get(at - n..at)?).ok().map(str::to_owned)
    };
    let (name, _before, mayor) = (text()?, text()?, text()?);
    b.info(&["City", "Name"], name);
    b.info(&["City", "Mayor"], mayor);
    Some(())
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let budget = resource(d, BUDGET)?;
    let funds = |at: usize| Some(i64::from_le_bytes(budget.get(at..at + 8)?.try_into().ok()?));
    if u32_at(&budget, 0)? as usize != budget.len() || u32_at(&budget, 4)? != sum(&budget) || budget.get(12..14)? != [5, 0] {
        return None;
    }
    // Two equal copies; a city in debt is below zero.
    let now = funds(FUNDS)?;
    if funds(FUNDS + 8)? != now || now.unsigned_abs() > 1_000_000_000_000 {
        return None;
    }
    let mut b = Builder::new(&budget);
    b.inside(d, put_back);
    if let Some(r) = resource(d, REGION_VIEW) {
        about(&mut b, &r);
    }
    b.ranged(&["City", "Funds"], FUNDS, Kind::I64, 0, i64::from(u32::MAX).max(now));
    b.mirror(&["City", "Funds"], FUNDS + 8);
    Some(b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sample(pack: bool) -> Vec<u8> {
        let mut budget = vec![0u8; 201];
        budget[0] = 201;
        budget[12] = 5;
        for at in [FUNDS, FUNDS + 8] {
            budget[at..at + 8].copy_from_slice(&100_000u64.to_le_bytes());
        }
        seal(&mut budget);
        let body = if pack { store(&budget) } else { budget };
        let mut d = vec![0u8; 96];
        d[..4].copy_from_slice(b"DBPF");
        for (at, v) in [(4, 1), (32, 7), (36, 1), (40, 96), (44, 20)] {
            d[at..at + 4].copy_from_slice(&u32::to_le_bytes(v));
        }
        for v in [BUDGET, 0x299B_2D1B, 0, 116, body.len() as u32] {
            d.extend(v.to_le_bytes());
        }
        d.extend(body);
        d
    }

    #[test]
    fn funds_change_in_both_places() {
        for pack in [true, false] {
            let d = sample(pack);
            assert!(looks(&d));
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            t.set("/City/Funds", Value::from(5_000_000)).unwrap();
            assert!(t.set("/City/Funds", Value::from(-1)).is_err());
            let out = t.to_bytes().unwrap();
            let (_, from, size) = find(&out, BUDGET).unwrap();
            assert_eq!(packed(&out[from..from + size]), pack);
            assert_eq!(parse(&out).unwrap().view.pointer("/City/Funds"), Some(&Value::from(5_000_000)));
        }
        assert!(!looks(&sample(true)[..110]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(true), 30);
        crate::edit_fuzz::edits_hold("sample", &sample(false), 30);
    }
}
