//! Jagged Alliance 2 saves, also from Wildfire (`SaveGame01.sav` and on): the parts of the game's
//! state one after the other. The balance is in the header, which the load screen shows, and in the
//! laptop's own part, which the game goes by. The mercenaries are encrypted and stay as they are.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Jagged Alliance 2 save";

const NAME: usize = 20;
const NAME_CHARACTERS: usize = 128;
const DAY: usize = 280;
const HOUR: usize = 284;
const MINUTE: usize = 285;
const MERCS: usize = 291;
const HEADER_BALANCE: usize = 292;
/// The header, the tactical state with the sector, and the clock. Then the number of events.
const EVENTS: usize = 432 + 321 + 62;
const EVENT: usize = 28;
/// From the start of the laptop's part.
const BALANCE: usize = 104;

const MONEY_MOST: i64 = 10_000_000;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// Where the laptop keeps the balance.
fn balance(d: &[u8]) -> Option<usize> {
    let version = u32_at(d, 0)?;
    if !(80..=110).contains(&version) || !d[4..].starts_with(b"Build ") || d.get(HOUR)? > &23 || d.get(MINUTE)? > &59 {
        return None;
    }
    let events = u32_at(d, EVENTS).filter(|n| *n < 10_000)?;
    let at = EVENTS + 4 + events * EVENT + BALANCE;
    (u32_at(d, at)? == u32_at(d, HEADER_BALANCE)?).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 100_000 && balance(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = balance(d).filter(|_| looks(d)).ok_or("This is not a Jagged Alliance 2 save this program knows.")?;
    let name: Vec<u16> = d[NAME..NAME + 2 * NAME_CHARACTERS].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    let mut b = Builder::new(d);
    // Localised versions keep the bytes of their Windows code page, one to a character.
    let bytes: Option<Vec<u8>> = name.iter().map(|&c| u8::try_from(c).ok()).collect();
    b.info(&["Save", "Name"], bytes.map_or_else(|| String::from_utf16_lossy(&name), |bytes| super::bethesda_legacy_text(&bytes)));
    b.info(&["Save", "Day"], u32_at(d, DAY).unwrap_or_default());
    b.info(&["Save", "Time"], format!("{:02}:{:02}", d[HOUR], d[MINUTE]));
    b.info(&["Team", "Mercenaries"], d[MERCS]);
    b.ranged(&["Team", "Money"], at, Kind::I32, 0, MONEY_MOST);
    b.mirror(&["Team", "Money"], HEADER_BALANCE);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_changes_in_both_places() {
        let mut d = vec![0; 100_001];
        d[0] = 95;
        d[4..18].copy_from_slice(b"Build 99.06.09");
        for (i, c) in "Drassen".encode_utf16().enumerate() {
            d[NAME + 2 * i..NAME + 2 * i + 2].copy_from_slice(&c.to_le_bytes());
        }
        (d[DAY], d[HOUR], d[MINUTE], d[MERCS]) = (3, 7, 5, 4);
        d[EVENTS] = 2;
        let at = EVENTS + 4 + 2 * EVENT + BALANCE;
        for i in [HEADER_BALANCE, at] {
            d[i..i + 4].copy_from_slice(&45_000u32.to_le_bytes());
        }
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((doc.view.pointer("/Save/Name").unwrap(), doc.view.pointer("/Save/Time").unwrap()), (&"Drassen".into(), &"07:05".into()));
        assert!(doc.set("/Team/Money", 10_000_001.into()).is_err());
        doc.set("/Team/Money", 10_000_000.into()).unwrap();
        for i in [HEADER_BALANCE, at] {
            d[i..i + 4].copy_from_slice(&10_000_000u32.to_le_bytes());
        }
        assert_eq!(doc.to_bytes().unwrap(), d);
        d[at] += 1;
        assert!(!looks(&d));
    }
}
