//! Sega Superstars Tennis (PlayStation 2): a list of 32-bit numbers. After a sum of all the
//! others and the length, each number holds one byte only, and those bytes are ten tables of
//! twenty high scores (a big-endian score, then the names; the second table is for pairs) and
//! the player's records.

use super::bytes::le32;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Sega Superstars Tennis save";

const LEN: usize = 0xdc84;
/// Where the tables start in the bytes, and how many there are.
const FIRST: usize = 0xe4;
const TABLES: usize = 10;
const PLACES: usize = 20;
const PAIRS: usize = 1;
const NAME: usize = 32;

/// The low byte of each number.
fn bytes(d: &[u8]) -> Vec<u8> {
    d[..LEN].iter().copied().step_by(4).collect()
}

fn sum(d: &[u8]) -> u32 {
    (4..LEN).step_by(4).fold(0, |s: u32, at| s.wrapping_add(le32(d, at)))
}

/// Each table's first byte and the length of an entry.
fn tables() -> impl Iterator<Item = (usize, usize)> {
    (0..TABLES).scan(FIRST, |at, table| {
        let entry = 4 + if table == PAIRS { 2 * NAME } else { NAME };
        *at += PLACES * entry;
        Some((*at - PLACES * entry, entry))
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.len() >= LEN && le32(d, 8) == LEN as u32 && le32(d, 0) == sum(d) && (0xc..LEN).step_by(4).all(|at| d[at + 1..at + 4] == [0; 3])
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut d = outer.to_vec();
    for (i, b) in inner.iter().enumerate().skip(3) {
        d[i * 4] = *b;
    }
    let new = sum(&d);
    d[..4].copy_from_slice(&new.to_le_bytes());
    d
}

fn name(d: &[u8]) -> String {
    d.iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect()
}

pub fn parse(save: &[u8]) -> Result<TreeDoc, String> {
    if !looks(save) {
        return Err("not a Sega Superstars Tennis save".into());
    }
    let d = bytes(save);
    let mut b = Builder::new(&d);
    b.inside(save, put);
    b.big_endian = true;
    for (table, (first, entry)) in tables().enumerate() {
        let group = format!("High scores {}", table + 1);
        for place in 0..PLACES {
            let (at, row) = (first + place * entry, format!("{:02}", place + 1));
            b.info(&[&group, &row, "Name"], name(&d[at + 4..at + 4 + NAME]));
            if table == PAIRS {
                b.info(&[&group, &row, "Partner"], name(&d[at + 4 + NAME..at + entry]));
            }
            // The highest in public saves.
            b.ranged(&[&group, &row, "Score"], at, Kind::U32, 0, 11_524_771);
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up save with every table filled in.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut inner = vec![0; LEN / 4];
    for (first, entry) in tables() {
        for place in 0..PLACES {
            let at = first + place * entry;
            inner[at..at + 4].copy_from_slice(&(100_000 - 5000 * place as u32).to_be_bytes());
            inner[at + 4..at + 10].copy_from_slice(b"Player");
        }
    }
    let mut d = vec![0; LEN + 0x37c];
    d[4..8].copy_from_slice(&[5, 1, 0, 0]);
    d[8..12].copy_from_slice(&(LEN as u32).to_le_bytes());
    put(&d, &inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_change_and_the_sum_follows() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["High scores 2"]["01"], serde_json::json!({ "Name": "Player", "Partner": "", "Score": 100_000 }));
        doc.set("/High scores 10/01/Score", 0x000A_0304.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert!(looks(&new));
        let at = (tables().last().unwrap().0) * 4;
        assert_eq!(new[at..at + 16], [0, 0, 0, 0, 10, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0]);
        assert_eq!((&new[4..at], &new[at + 16..]), (&d[4..at], &d[at + 16..]));
    }

    #[test]
    fn a_wrong_sum_or_another_file_is_refused() {
        let mut d = sample();
        d[0x400] ^= 1;
        assert!(!looks(&d) && !looks(&d[1..]) && !looks(&[]) && !looks(&vec![0; LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("tennis", &sample(), 30);
    }
}
