//! Workers & Resources: Soviet Republic, `header.bin` in a save's folder.
//!
//! A memory image: a version number, the republic's name in UTF-16, the camera, the folder the
//! save is in, then the money in both currencies and the date. The rest of the folder holds the
//! map and stays as it is.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Soviet Republic save";
const NAME: usize = 4;
const FOLDER: usize = 0x104;
const DOLLARS: usize = 388;
const RUBLES: usize = 392;
const DAY: usize = 408;
const YEAR: usize = 412;

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let u32_at = |at: usize| d.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let f32_at = |at: usize| u32_at(at).map(f32::from_bits).filter(|f| f.is_finite());
    let (day, year) = (u32_at(DAY)?, u32_at(YEAR)?);
    let (dollars, rubles) = (f32_at(DOLLARS)?, f32_at(RUBLES)?);
    if !(1..1000).contains(&u32_at(0)?) || !(0..=366).contains(&day) || !(1900..2200).contains(&year) || !d[FOLDER..].starts_with(b"save/") {
        return None;
    }
    if [dollars, rubles].iter().any(|m| m.abs() > 1e12) {
        return None;
    }
    let units: Vec<u16> = d[NAME..FOLDER].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).take(32).collect();
    let mut b = Builder::new(d);
    b.info(&["Republic", "Name"], String::from_utf16(&units).ok()?);
    b.info(&["Republic", "Year"], year);
    b.info(&["Republic", "Day"], day);
    b.ranged(&["Republic", "Rubles"], RUBLES, Kind::F32, 0, 1_000_000_000);
    b.ranged(&["Republic", "Dollars"], DOLLARS, Kind::F32, 0, 1_000_000_000);
    Some(b.finish(KIND, Checksum::None).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; 19_296];
        let mut put = |at: usize, b: &[u8]| d[at..at + b.len()].copy_from_slice(b);
        put(0, &[0x78]);
        put(NAME, b"M\0y\0");
        put(FOLDER, b"save/autosave1");
        put(DOLLARS, &2.5f32.to_le_bytes());
        put(RUBLES, &276_129.6f32.to_le_bytes());
        put(DAY, &280u32.to_le_bytes());
        put(YEAR, &1971u32.to_le_bytes());
        d
    }

    #[test]
    fn money() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Republic"], json!({"Name": "My", "Year": 1971, "Day": 280, "Rubles": 276_129.6, "Dollars": 2.5}));
        doc.set("/Republic/Dollars", 5_000_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Republic"]["Dollars"], json!(5_000_000.0));
        assert_eq!(out[RUBLES..], d[RUBLES..]);
        assert!(parse(&vec![0; 19_296]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("header.bin", &sample(), 30);
    }
}
