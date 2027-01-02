//! Jagged Alliance 2 saves, also from Wildfire (`SaveGame01.sav` and on): the parts of the game's
//! state one after the other. The balance is in the header, which the load screen shows, and in the
//! laptop's own part, which the game goes by. The finances file packed further on starts with the
//! balance too, and is changed with them. The mercenaries are encrypted and stay as they are.

use super::bytes::size_at;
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

/// Unfinished Business numbers its versions apart, and its laptop's part is laid out in a way of
/// its own: the balance there follows 40 bytes that are all 0xFF.
const UNFINISHED_BUSINESS: usize = 1016;
const BEFORE_BALANCE: [u8; 40] = [0xFF; 40];
/// Tiny amounts would read like the empty places after other lists.
const UNFINISHED_BUSINESS_LEAST: i64 = 1000;

const MONEY_MOST: i64 = 10_000_000;

/// Where the laptop keeps the balance.
fn balance(d: &[u8]) -> Option<usize> {
    let version = size_at(d, 0)?;
    if !(80..=110).contains(&version) && version != UNFINISHED_BUSINESS || !d[4..].starts_with(b"Build ") || d.get(HOUR)? > &23 || d.get(MINUTE)? > &59 {
        return None;
    }
    if version == UNFINISHED_BUSINESS {
        size_at(d, HEADER_BALANCE).filter(|money| *money > 0)?;
        let wanted = [&BEFORE_BALANCE[..], d.get(HEADER_BALANCE..HEADER_BALANCE + 4)?].concat();
        return Some(EVENTS + memchr::memmem::find(d.get(EVENTS..)?, &wanted)? + BEFORE_BALANCE.len());
    }
    let events = size_at(d, EVENTS).filter(|n| *n < 10_000)?;
    let at = EVENTS + 4 + events * EVENT + BALANCE;
    (size_at(d, at)? == size_at(d, HEADER_BALANCE)?).then_some(at)
}

/// The balance at the head of the finances file packed into the save, searched for from `from`:
/// the file's size, the balance, then one 14-byte record a payment (code, person, time, amount,
/// balance after it). The first record is the starting cash and the times never go back. None
/// unless just one place reads like that.
fn finances(d: &[u8], from: usize, now: &[u8]) -> Option<usize> {
    let fits = |at: &usize| {
        let Some(size) = at.checked_sub(4).and_then(|a| size_at(d, a)).filter(|n| *n >= 18 && (n - 4) % 14 == 0) else { return false };
        let Some(records) = at.checked_add(size).and_then(|end| d.get(at + 4..end)) else { return false };
        let time = |r: &[u8]| u32::from_le_bytes([r[2], r[3], r[4], r[5]]);
        records[6..10] == records[10..14]
            && records[6..10] != [0; 4]
            && records.chunks_exact(14).map(time).is_sorted()
    };
    // No money at all is four zeros, which can start inside the size, so every place is tried.
    let first = *now.first()?;
    let mut found = memchr::memchr_iter(first, d.get(from..)?).map(|at| from + at).filter(|at| d[*at..].starts_with(now)).filter(fits);
    found.next().filter(|_| found.next().is_none())
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 100_000 && balance(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = balance(d).filter(|_| looks(d)).ok_or(problem!(OtherFile, "This is not a Jagged Alliance 2 save this program knows"))?;
    let name: Vec<u16> = d[NAME..NAME + 2 * NAME_CHARACTERS].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    let mut b = Builder::new(d);
    // Localised versions keep the bytes of their Windows code page, one to a character.
    let bytes: Option<Vec<u8>> = name.iter().map(|&c| u8::try_from(c).ok()).collect();
    b.info(&["Save", "Name"], bytes.map_or_else(|| String::from_utf16_lossy(&name), |bytes| super::bethesda_legacy_text(&bytes)));
    b.info(&["Save", "Day"], size_at(d, DAY).unwrap_or_default());
    b.info(&["Save", "Time"], format!("{:02}:{:02}", d[HOUR], d[MINUTE]));
    b.info(&["Team", "Mercenaries"], d[MERCS]);
    let least = if size_at(d, 0) == Some(UNFINISHED_BUSINESS) { UNFINISHED_BUSINESS_LEAST } else { 0 };
    b.ranged(&["Team", "Money"], at, Kind::I32, least, MONEY_MOST);
    b.mirror(&["Team", "Money"], HEADER_BALANCE);
    if let Some(third) = finances(d, at + 4, &d[at..at + 4]) {
        b.mirror(&["Team", "Money"], third);
    }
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

    #[test]
    fn unfinished_business_money() {
        let mut d = vec![0; 100_001];
        d[..4].copy_from_slice(&1016u32.to_le_bytes());
        d[4..18].copy_from_slice(b"Build 00.11.02");
        d[45_000 - 40..45_000].fill(0xFF);
        for i in [HEADER_BALANCE, 45_000] {
            d[i..i + 4].copy_from_slice(&45_000u32.to_le_bytes());
        }
        let mut doc = parse(&d).unwrap();
        doc.set("/Team/Money", 70_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!([HEADER_BALANCE, 45_000].map(|i| size_at(&out, i)), [Some(70_000); 2]);
        assert!(doc.set("/Team/Money", 0.into()).is_err());
        d[HEADER_BALANCE] += 1;
        assert!(!looks(&d));
    }

    #[test]
    fn money_reaches_the_finances_file() {
        let mut d = vec![0; 100_001];
        d[0] = 95;
        d[4..18].copy_from_slice(b"Build 99.06.09");
        let at = EVENTS + 4 + BALANCE;
        // Size, balance, and the record of the starting cash.
        let third = 50_004;
        d[third - 4..third].copy_from_slice(&18u32.to_le_bytes());
        for i in [HEADER_BALANCE, at, third, third + 4 + 6, third + 4 + 10] {
            d[i..i + 4].copy_from_slice(&45_000u32.to_le_bytes());
        }
        let mut doc = parse(&d).unwrap();
        doc.set("/Team/Money", 70_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        for i in [HEADER_BALANCE, at, third] {
            assert_eq!(size_at(&out, i), Some(70_000));
        }
        // From nothing back to some money, the file is still found.
        doc.set("/Team/Money", 0.into()).unwrap();
        let mut broke = parse(&doc.to_bytes().unwrap()).unwrap();
        broke.set("/Team/Money", 5000.into()).unwrap();
        assert_eq!(size_at(&broke.to_bytes().unwrap(), third), Some(5000));
        // The record of the payment stays as it was, and the file is still found.
        assert_eq!(size_at(&out, third + 4 + 10), Some(45_000));
        assert_eq!(finances(&out, at + 4, &70_000u32.to_le_bytes()), Some(third));
    }
}
