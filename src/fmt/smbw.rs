//! Super Mario Bros. Wonder (Switch): `game_data.sav`.
//!
//! After a header of 40 bytes comes a list of pairs, the hash of a name and its value, up to the
//! offset kept at 8. A pair with hash 0 starts the next type of value; lists are kept further on,
//! as a count and the values, and the pair holds where.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Super Mario Bros. Wonder save";
const FIRST: usize = 0x28;
const COINS: u32 = 0x17F0_BB21;
const FLOWER_COINS: u32 = 0xF4EE_6827;
const LIVES: u32 = 0x7940_DC77;
/// The numbers of the two types of value read here.
const NUMBER: u32 = 2;
const NUMBERS: u32 = 3;

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Where the value of `hash` is.
fn find(d: &[u8], hash: u32, kind: u32) -> Option<usize> {
    let end = u32_at(d, 8)? as usize;
    let mut now = None;
    for at in (FIRST..end.min(d.len())).step_by(8) {
        match u32_at(d, at)? {
            0 => now = u32_at(d, at + 4),
            h if h == hash && now == Some(kind) => return Some(at + 4),
            _ => {}
        }
    }
    None
}

/// Where the lives of the four players are.
fn lives(d: &[u8]) -> Option<usize> {
    let at = u32_at(d, find(d, LIVES, NUMBERS)?)? as usize;
    (u32_at(d, at)? == 4 && d.len() >= at + 20).then_some(at + 4)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[4, 3, 2, 1, 1, 0, 0, 0]) && find(d, COINS, NUMBER).is_some() && find(d, FLOWER_COINS, NUMBER).is_some() && lives(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (Some(coins), Some(flower), Some(lives), true) = (find(d, COINS, NUMBER), find(d, FLOWER_COINS, NUMBER), lives(d), looks(d)) else {
        return Err("not a Super Mario Bros. Wonder save".into());
    };
    let mut b = Builder::new(d);
    // The hundredth coin turns into a life.
    b.ranged(&["Mario", "Coins"], coins, Kind::I32, 0, 99);
    b.ranged(&["Mario", "Flower Coins"], flower, Kind::I32, 0, 999);
    for i in 0..4 {
        b.ranged(&["Lives", &format!("Player {}", i + 1)], lives + i * 4, Kind::I32, 1, 99);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the game or emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_by_hash() {
        let mut d = vec![4, 3, 2, 1, 1, 0, 0, 0];
        d.extend(88u32.to_le_bytes());
        d.resize(FIRST, 0);
        for n in [0, 2, FLOWER_COINS, 19, COINS, 18, 0, 3, LIVES, 88, 0, 4, 4, 5, 6, 7, 8] {
            d.extend(u32::to_le_bytes(n));
        }
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Lives"]["Player 4"], 8);
        doc.set("/Mario/Flower Coins", 999.into()).unwrap();
        doc.set("/Lives/Player 1", 99.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
        }
    }

    /// The real save at `SMBW_SAVE`.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("SMBW_SAVE").expect("SMBW_SAVE")).unwrap();
        let mut doc = parse(&d).unwrap();
        println!("{}", doc.view);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Mario/Coins", 98.into()).unwrap();
        doc.set("/Lives/Player 1", 99.into()).unwrap();
        assert_eq!(*parse(&doc.to_bytes().unwrap()).unwrap().view, *doc.view);
    }
}
