//! Gran Turismo 3: A-Spec (PlayStation 2) `GAMEDATA` files: a 64-byte header with the length of
//! the data at 4 and its CRC-32 at 12, then the data with every bit turned. The garage follows the
//! career values, 516 bytes a car, then 68-byte records of the days that were skipped, then the 48
//! licence tests of 340 bytes, each starting with its medal.
//!
//! Field positions, car codes and names follow TJ-Ritzs-GT3-Save-Editor (Zlib; see
//! THIRD_PARTY_NOTICES.md).

use super::bytes::{le32, le64, put32};
use super::fields::{Builder, Checksum, Kind};
use super::sums::crc32;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::sync::LazyLock;

pub const KIND: &str = "Gran Turismo 3: A-Spec save";
static CARS: LazyLock<HashMap<u64, &str>> = LazyLock::new(|| {
    let text: &'static str = crate::packed_text!("fmt/data/gt3_cars.tsv");
    text.lines().filter_map(|l| l.split_once('\t')).filter_map(|(code, name)| Some((u64::from_str_radix(code, 16).ok()?, name))).collect()
});

const HEAD: usize = 64;
const CARS_AT: usize = 304;
const CAR: usize = 516;
const DIRT: usize = 240 + 4 * 62;
const SKIP: usize = 68;
const TEST: usize = 340;
const LICENCES: [&str; 6] = ["B", "A", "I-B", "I-A", "S", "R"];
const MAX_CREDITS: i64 = 99_999_999;

/// Where the data ends, when the length fits the file.
fn end(d: &[u8]) -> Option<usize> {
    (d.len() > HEAD).then(|| HEAD.checked_add(le32(d, 4) as usize))?.filter(|e| *e <= d.len())
}

fn unpacked(d: &[u8]) -> Option<Vec<u8>> {
    Some(d[HEAD..end(d)?].iter().map(|b| !b).collect())
}

/// How many cars, and where the licence tests start.
fn places(x: &[u8]) -> Option<(usize, usize)> {
    if x.len() < CARS_AT {
        return None;
    }
    let (cars, skips) = (le32(x, 48) as usize, le32(x, 52) as usize);
    if cars > 200 || skips > x.len() / SKIP {
        return None;
    }
    let tests = CARS_AT + cars * CAR + skips * SKIP;
    (tests + LICENCES.len() * 8 * TEST <= x.len()).then_some((cars, tests))
}

pub fn looks(d: &[u8]) -> bool {
    end(d).is_some_and(|e| le32(d, 12) == crc32(&d[HEAD..e])) && unpacked(d).is_some_and(|x| places(&x).is_some())
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    for (o, i) in out[HEAD..].iter_mut().zip(inner) {
        *o = !i;
    }
    let sum = crc32(&out[HEAD..HEAD + inner.len()]);
    put32(&mut out, 12, sum);
    out
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let x = unpacked(file).ok_or("not a Gran Turismo 3 save")?;
    let (cars, tests) = places(&x).ok_or("the garage of this save is cut short")?;
    let mut b = Builder::new(&x);
    b.inside(file, put);
    b.ranged(&["Career", "Credits"], 16, Kind::I64, 0, MAX_CREDITS);
    // The highest in public saves.
    b.ranged(&["Career", "Prize money won"], 24, Kind::I64, 0, 68_519_400);
    let counts = [("Days", 0, 1835), ("Races", 4, 10_005), ("Wins", 12, 10_005), ("Trophies", 176, 1512), ("Bonus cars", 188, 275)];
    for (name, at, most) in counts {
        b.ranged(&["Career", name], at, Kind::I32, 0, most);
    }
    let medals = [("None", u64::from(u32::MAX)), ("Bronze", 2), ("Silver", 1), ("Gold", 0)].map(|(n, v)| (n.to_string(), v));
    for test in 0..8 {
        for (i, licence) in LICENCES.iter().enumerate() {
            b.pick(&["Licenses", &format!("Test {}", test + 1), licence], tests + (i * 8 + test) * TEST, Kind::U32, &medals);
        }
    }
    for i in 0..cars {
        let at = CARS_AT + i * CAR;
        let row = (i + 1).to_string();
        b.info(&["Garage", &row, "Car"], CARS.get(&le64(&x, at)).copied().unwrap_or("Unknown"));
        b.field(&["Garage", &row, "Dirt"], at + DIRT, Kind::F32);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut x = vec![0u8; CARS_AT + 2 * CAR + SKIP + 48 * TEST + 10];
        x[48] = 2;
        x[52] = 1;
        x[CARS_AT..CARS_AT + 8].copy_from_slice(&0xA6CB_AF5D_F493_D129u64.to_le_bytes());
        let mut d = vec![0u8; HEAD + x.len() + 5];
        put32(&mut d, 4, x.len() as u32);
        put(&d, &x)
    }

    #[test]
    fn credits_medals_and_cars() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Garage"]["1"]["Car"], "Acura CL 3.2 Type S");
        *doc.view.pointer_mut("/Career/Credits").unwrap() = json!(5_000_000);
        *doc.view.pointer_mut("/Licenses/Test 8/R").unwrap() = json!("Bronze");
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out) && out.len() == d.len());
        let again = parse(&out).unwrap();
        assert_eq!((&again.view["Career"]["Credits"], &again.view["Licenses"]["Test 8"]["R"]), (&json!(5_000_000), &json!("Bronze")));
        *doc.view.pointer_mut("/Career/Credits").unwrap() = json!(100_000_000);
        assert!(doc.to_bytes().is_err());
    }

    #[test]
    fn a_cut_or_broken_save_is_refused() {
        let d = sample();
        for n in 0..d.len() - 5 {
            assert!(!looks(&d[..n]));
        }
        let mut bad = d.clone();
        bad[HEAD + 100] ^= 1;
        assert!(!looks(&bad));
    }
}
