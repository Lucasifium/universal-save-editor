//! Journey on PC (`SAVE.BIN`, 32 KB): plain numbers in fixed places. The symbols found in each
//! part of the desert are bits, and their total is stored again beside the traveller.

use super::bytes::{size16_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Journey save";
const SIZE: usize = 0x8000;
const VERSION: u32 = 0x16;
const ROBE: usize = 8;
const SYMBOL: usize = 0xC;
const SCARF: usize = 0x10;
const PLACE: usize = 0x18;
const FOUND: usize = 0x24;
const DATE: usize = 0x2C;
const JOURNEYS: usize = 0x4C;
/// The parts of the journey, each with a record of its own, and how many symbols it hides.
const PARTS: usize = 0x54;
const PART: usize = 0x158;
const SYMBOLS: [(&str, u32); 6] = [("Barrens", 3), ("Broken bridge", 3), ("Pink desert", 4), ("Sunken city", 3), ("Underground", 4), ("Tower", 4)];
const ROBES: [&str; 7] = ["Red, first journey", "Red, second journey", "Red, third journey", "Red, fourth journey", "White, second journey", "White, third journey", "White, fourth journey"];
const PLACES: [&str; 8] = ["Barrens", "Broken bridge", "Pink desert", "Sunken city", "Underground", "Tower", "Snow", "Paradise"];
const LONGEST_SCARF: i64 = 30;

/// How many symbols the parts say were found.
fn found(d: &[u8]) -> Option<u32> {
    SYMBOLS.iter().enumerate().try_fold(0, |all, (i, (_, most))| {
        let bits = u32_at(d, PARTS + i * PART)?;
        (bits < 1 << most).then_some(all + bits.count_ones())
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE
        && u32_at(d, 0).is_some_and(|v| v & 0xFFFF == VERSION)
        && u32_at(d, ROBE).is_some_and(|r| (r as usize) < ROBES.len())
        && u32_at(d, SYMBOL).is_some_and(|s| s <= 20)
        && size16_at(d, DATE).is_some_and(|y| (2012..2200).contains(&y))
        && size16_at(d, DATE + 2).is_some_and(|m| (1..=12).contains(&m))
        && found(d).is_some_and(|n| u32_at(d, FOUND) == Some(n))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Journey save").into());
    }
    let mut b = Builder::new(d);
    b.named(&["Traveller", "Robe"], ROBE, Kind::U32, &ROBES);
    b.ranged(&["Traveller", "Symbol"], SYMBOL, Kind::U32, 0, 20);
    b.ranged(&["Traveller", "Scarf length"], SCARF, Kind::U32, 0, LONGEST_SCARF);
    b.named(&["Traveller", "Place"], PLACE, Kind::U32, &PLACES);
    b.info(&["Traveller", "Journeys completed"], u32_at(d, JOURNEYS).unwrap_or(0));
    for (i, (part, most)) in SYMBOLS.iter().enumerate() {
        for n in 0..*most {
            b.tick(&["Symbols found", part, &format!("Symbol {}", n + 1)], PARTS + i * PART, Kind::U32, n);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(count)))
}

fn count(d: &mut Vec<u8>) {
    if let Some(n) = found(d) {
        d[FOUND..FOUND + 4].copy_from_slice(&n.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        let mut put = |at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 0x8000_0016);
        put(ROBE, 1);
        put(SYMBOL, 19);
        put(SCARF, 5);
        put(PLACE, 2);
        put(DATE, 6 << 16 | 2020);
        put(JOURNEYS, 1);
        put(PARTS, 7);
        put(PARTS + 5 * PART, 11);
        put(FOUND, 6);
        d
    }

    #[test]
    fn reads_edits_and_counts_the_symbols() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Traveller"]["Place"], &doc.view["Traveller"]["Scarf length"]), (&json!("Pink desert"), &json!(5)));
        doc.set("/Traveller/Robe", "White, fourth journey".into()).unwrap();
        doc.set("/Traveller/Scarf length", 30.into()).unwrap();
        doc.set("/Symbols found/Pink desert/Symbol 4", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[ROBE], out[SCARF], out[PARTS + 2 * PART], out[FOUND]), (6, 30, 8, 7));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in 0..0x80 {
            assert!(parse(&d[..at]).is_err());
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
