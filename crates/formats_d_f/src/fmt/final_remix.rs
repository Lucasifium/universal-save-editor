//! The World Ends with You: Final Remix (Switch) saves, `gamesave`: 32 bytes of title, the
//! SHA-256 of everything after it (backwards and with every bit turned round), then the game's
//! values with no gaps between them.
//!
//! Layout from the facts in supremetakoyaki/Scramble, checked against a public save.

use super::bytes::le16;
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use sha2::{Digest, Sha256};

pub const KIND: &str = "The World Ends with You: Final Remix save";

const SIZE: usize = 51_252;
const HASH: usize = 0x20;
const DATA: usize = 0x40;
/// The partners' numbers follow each other; Neku's come first in the save.
const PEOPLE: [(&str, usize); 4] = [("Neku", DATA + 16), ("Shiki", DATA + 59), ("Joshua", DATA + 85), ("Beat", DATA + 111)];
/// Mastered pins: the pin's number, its level, two more numbers and how many there are.
const PINS: usize = DATA + 4087;
const PIN: usize = 11;

fn hash(d: &[u8]) -> Vec<u8> {
    Sha256::digest(&d[DATA..]).iter().rev().map(|b| !b).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[HASH..DATA] == hash(d)
}

fn fix(d: &mut Vec<u8>) {
    if d.len() == SIZE {
        let new = hash(d);
        d[HASH..DATA].copy_from_slice(&new);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Final Remix save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["General", "Yen"], DATA + 12, Kind::U32, 0, 9_999_999);
    b.ranged(&["General", "Level"], DATA + 4, Kind::U16, 1, 100);
    b.ranged(&["General", "Highest level"], DATA + 6, Kind::U16, 1, 100);
    b.ranged(&["General", "Experience"], DATA + 8, Kind::U32, 0, 999_999_999);
    b.named(&["General", "Difficulty"], DATA + 28, Kind::U8, &["Easy", "Normal", "Hard", "Ultimate"]);
    for (name, at) in PEOPLE {
        for (i, stat) in ["Attack", "Defense", if name == "Neku" { "Drop rate" } else { "Sync rate" }, "Bravery"].iter().enumerate() {
            b.ranged(&["Characters", name, stat], at + i * 2, Kind::U16, 0, if i == 2 { 10_000 } else { 9_999 });
        }
    }
    let mut seen = vec![];
    for at in (0..1000).map(|i| PINS + i * PIN).filter(|at| le16(d, *at) != 0xffff) {
        let name = unique(&mut seen, &format!("Pin {}", le16(d, at)));
        b.info(&["Mastered pins", &name, "Level"], le16(d, at + 2));
        b.ranged(&["Mastered pins", &name, "Count"], at + 9, Kind::U16, 1, 99);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

/// A made up save with one mastered pin.
#[cfg(any(test, feature = "testing"))]
pub fn sample() -> Vec<u8> {
    let mut d = vec![0; SIZE];
    d[DATA + 4..DATA + 8].copy_from_slice(&[12, 0, 14, 0]);
    d[DATA + 12..DATA + 14].copy_from_slice(&[0x10, 0x27]);
    for i in 0..1000 {
        d[PINS + i * PIN..][..2].fill(0xff);
    }
    d[PINS..PINS + PIN].copy_from_slice(&[5, 0, 3, 0, 1, 0, 0, 0, 0, 1, 0]);
    fix(&mut d);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_renews_the_hash() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["General"]["Yen"], 10_000);
        assert_eq!(doc.view["Mastered pins"]["Pin 5"]["Level"], 3);
        doc.set("/General/Yen", 250_000.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert!(looks(&new));
        assert_eq!(parse(&new).unwrap().view["General"]["Yen"], 250_000);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Final Remix", &sample(), 40);
    }
}
