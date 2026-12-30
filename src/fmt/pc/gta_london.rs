//! Grand Theft Auto: London 1969 (`player_a.dat`): the eight players with their best score in
//! each of the four chapters. A chapter that isn't open yet has -1.

use super::super::bytes::{i32_at, le32};
use super::super::fields::{unique, Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Grand Theft Auto: London 1969 players";
const LEN: usize = 767;
const PLAYERS: usize = 0xF6;
const PLAYER: usize = 63;
const NAME: usize = 15;
const CHAPTERS: [&str; 4] = ["Chapter 1", "Chapter 2", "Chapter 3", "Chapter 4"];
const CHOSEN: usize = 0x2EE;
/// The highest in public saves.
const MOST: i64 = 911_134;

fn name(d: &[u8], i: usize) -> Option<String> {
    let raw = &d[PLAYERS + PLAYER * i..][..NAME];
    let text = &raw[..raw.iter().position(|b| *b == 0).unwrap_or(NAME)];
    (!text.is_empty() && text.iter().all(|b| *b >= b' ')).then(|| text.iter().map(|b| char::from(*b)).collect())
}

fn score(d: &[u8], player: usize, chapter: usize) -> (usize, i32) {
    let at = PLAYERS + PLAYER * player + NAME + 4 * chapter;
    (at, i32_at(d, at).unwrap_or(-2))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN
        && d[CHOSEN] < 8
        && d[CHOSEN + 1..].starts_with(b"GTA Game\0")
        && (0..8).all(|p| {
            let flags = PLAYERS + PLAYER * p + NAME + 32;
            name(d, p).is_some() && (0..4).all(|c| score(d, p, c).1 >= -1 && le32(d, flags + 4 * c) <= 1)
        })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let mut seen = Vec::new();
    for p in 0..8 {
        let who = unique(&mut seen, &name(d, p).ok_or(ODD)?);
        for (c, title) in CHAPTERS.into_iter().enumerate() {
            let (at, now) = score(d, p, c);
            b.ranged(&["Players", &who, title], at, Kind::I32, -1, MOST.max(now.into()));
        }
    }
    b.info(&["Save", tx("Player")], name(d, d[CHOSEN].into()).ok_or(ODD)?);
    Ok(b.finish(KIND, Checksum::None))
}

/// The labels that only stand in the table above.
#[allow(dead_code)]
fn labels() -> [&'static str; 4] {
    [tx("Chapter 1"), tx("Chapter 2"), tx("Chapter 3"), tx("Chapter 4")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        for p in 0..8 {
            let at = PLAYERS + PLAYER * p;
            d[at..at + 8].copy_from_slice(format!("Player {p}").as_bytes());
            d[at + NAME + 4..at + NAME + 16].fill(0xFF);
        }
        d[CHOSEN] = 5;
        d[CHOSEN + 1..CHOSEN + 9].copy_from_slice(b"GTA Game");
        d
    }

    #[test]
    fn scores() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Players"]["Player 1"]["Chapter 2"], &doc.view["Save"]["Player"]), (&(-1).into(), &"Player 5".into()));
        doc.set("/Players/Player 1/Chapter 2", MOST.into()).unwrap();
        assert!(doc.set("/Players/Player 1/Chapter 2", (MOST + 1).into()).is_err());
        assert!(doc.set("/Players/Player 1/Chapter 2", (-2).into()).is_err());
        assert_eq!(score(&doc.to_bytes().unwrap(), 1, 1).1, MOST as i32);
        assert!(!looks(&vec![0; LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("player_a.dat", &sample(), 30);
    }
}
