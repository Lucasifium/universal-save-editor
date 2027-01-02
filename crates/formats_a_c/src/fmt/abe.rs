//! Saves of Oddworld: Abe's Oddysee and Abe's Exoddus on PC, 8,192 bytes each. The first 512
//! are kept from the console versions. In Oddysee the level and Abe's own state follow a sum of
//! the rest of the file. In Exoddus they are a short record, kept a second time for the last
//! restart of the area.
//!
//! The layout is described by the Alive Team's reversing project.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const ODDYSEE: &str = "Oddworld: Abe's Oddysee save";
const EXODDUS: &str = "Oddworld: Abe's Exoddus save";
const SIZE: usize = 8192;
const BODY: usize = 0x200;

/// Everyone there is to save in each game.
const ODDYSEE_ALL: i64 = 99;
const EXODDUS_ALL: i64 = 300;

const ODDYSEE_LEVEL: usize = 0x212;
const ODDYSEE_SAVED: usize = 0x2a0;
const ODDYSEE_KILLED: usize = 0x2a2;

const EXODDUS_NOW: usize = 0x204;
const EXODDUS_RESTART: usize = 0x244;
const LEVEL: usize = 4;
const SAVED: usize = 0x12;
const KILLED: usize = 0x14;

const ODDYSEE_AREAS: [&str; 14] = ["", "RuptureFarms", "Monsaic Lines", "Paramonia", "Paramonian Temple", "Stockyards", "Stockyards", "", "Scrabania", "Scrabanian Temple", "", "", "RuptureFarms", "RuptureFarms II"];
const EXODDUS_AREAS: [&str; 10] = ["", "Necrum Mines", "Necrum", "Mudomo Vaults", "Mudanchee Vaults", "FeeCo Depot", "Slig Barracks", "", "Bonewerkz", "SoulStorm Brewery"];

fn i16_at(d: &[u8], at: usize) -> i64 {
    i16::from_le_bytes([d[at], d[at + 1]]).into()
}

fn sum(d: &[u8]) -> [u8; 4] {
    // The last bytes of the file are left out: the game adds up its own record only.
    let end = BODY + 4 + 1919 * 4;
    d[BODY + 4..end].chunks_exact(4).fold(0u32, |sum, c| sum.wrapping_add(u32::from_le_bytes([c[0], c[1], c[2], c[3]]))).to_le_bytes()
}

fn is_oddysee(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(b"SC\x11") && d[BODY..BODY + 4] == sum(d) && (1..=15).contains(&i16_at(d, ODDYSEE_LEVEL)) && fits(d, ODDYSEE_SAVED, ODDYSEE_KILLED, ODDYSEE_ALL)
}

fn fits(d: &[u8], saved: usize, killed: usize, all: i64) -> bool {
    let (saved, killed) = (i16_at(d, saved), i16_at(d, killed));
    saved >= 0 && killed >= 0 && saved + killed <= all
}

fn is_exoddus(d: &[u8]) -> bool {
    let sound = |at: usize| (1..=16).contains(&i16_at(d, at + LEVEL)) && (1..=99).contains(&i16_at(d, at + LEVEL + 2)) && (1..=99).contains(&i16_at(d, at + LEVEL + 4)) && fits(d, at + SAVED, at + KILLED, EXODDUS_ALL);
    // The room for the console's header holds only the save's code, in wide letters.
    let code = |d: &[u8]| d[0x20] == 0x82 && d[..BODY].iter().enumerate().all(|(at, b)| *b == 0 || (0x20..0x40).contains(&at));
    d.len() == SIZE && code(d) && sound(EXODDUS_NOW) && sound(EXODDUS_RESTART)
}

pub fn looks(d: &[u8]) -> bool {
    is_oddysee(d) || is_exoddus(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    if is_oddysee(d) {
        mudokons(&mut b, d, &ODDYSEE_AREAS, ODDYSEE_LEVEL, ODDYSEE_SAVED, ODDYSEE_KILLED, ODDYSEE_ALL);
        return Ok(b.finish(ODDYSEE, Checksum::Custom(|out| {
            let sum = sum(out);
            out[BODY..BODY + 4].copy_from_slice(&sum);
        })));
    }
    if !is_exoddus(d) {
        return Err(problem!(OtherFile, "This is not a save of either Abe game").into());
    }
    let (now, again) = (EXODDUS_NOW, EXODDUS_RESTART);
    mudokons(&mut b, d, &EXODDUS_AREAS, now + LEVEL, now + SAVED, now + KILLED, EXODDUS_ALL);
    // Restarting the area goes back to its own count, so one that's the same stays the same.
    for (label, at) in [(LABELS[0], SAVED), (LABELS[1], KILLED)] {
        if [SAVED, KILLED].iter().all(|at| i16_at(d, now + at) == i16_at(d, again + at)) {
            b.mirror(&["Mudokons", label], again + at);
        }
    }
    Ok(b.finish(EXODDUS, Checksum::None))
}

const LABELS: [&str; 2] = [tx("Rescued"), tx("Killed")];

fn mudokons(b: &mut Builder, d: &[u8], areas: &[&str], level: usize, saved: usize, killed: usize, all: i64) {
    if let Some(area) = usize::try_from(i16_at(d, level)).ok().and_then(|n| areas.get(n)).filter(|a| !a.is_empty()) {
        b.info(&["Mudokons", "Area"], *area);
    }
    // Never more than there are, whichever of the two is changed.
    let dead = i16_at(d, killed);
    b.ranged(&["Mudokons", LABELS[0]], saved, Kind::I16, 0, all - dead);
    b.ranged(&["Mudokons", LABELS[1]], killed, Kind::I16, 0, dead);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(exoddus: bool) -> Vec<u8> {
        let mut d = vec![0; SIZE];
        let mut put = |at: usize, v: i16| d[at..at + 2].copy_from_slice(&v.to_le_bytes());
        if exoddus {
            put(0x20, 0x6d82);
            for at in [EXODDUS_NOW, EXODDUS_RESTART] {
                for (off, v) in [(LEVEL, 8), (LEVEL + 2, 4), (LEVEL + 4, 7), (SAVED, 116), (KILLED, 3)] {
                    put(at + off, v);
                }
            }
        } else {
            for (at, v) in [(ODDYSEE_LEVEL, 13), (ODDYSEE_SAVED, 23), (ODDYSEE_KILLED, 21), (0x204, -7)] {
                put(at, v);
            }
            d[..4].copy_from_slice(b"SC\x11\x01");
            let sum = sum(&d);
            d[BODY..BODY + 4].copy_from_slice(&sum);
        }
        d
    }

    #[test]
    fn oddysee_keeps_its_sum_right() {
        let d = sample(false);
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, ODDYSEE);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Mudokons"], serde_json::json!({ "Area": "RuptureFarms II", "Rescued": 23, "Killed": 21 }));
        doc.set("/Mudokons/Rescued", 78.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[BODY..BODY + 4], sum(&out));
        let mut again = reader::fmt::parse_binary(&out).unwrap();
        assert_eq!(again.view["Mudokons"]["Rescued"], 78);
        assert!(again.set("/Mudokons/Rescued", 79.into()).is_err() || again.to_bytes().is_err());
    }

    #[test]
    fn exoddus_changes_the_restart_too() {
        let d = sample(true);
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, EXODDUS);
        doc.set("/Mudokons/Rescued", 297.into()).unwrap();
        doc.set("/Mudokons/Killed", 0.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        for at in [EXODDUS_NOW, EXODDUS_RESTART] {
            assert_eq!((i16_at(&out, at + SAVED), i16_at(&out, at + KILLED)), (297, 0));
        }
    }

    #[test]
    fn other_files_of_that_size_are_left_alone() {
        assert!(!looks(&[0; SIZE]));
        let mut d = sample(true);
        d[0x20] = 0;
        assert!(!looks(&d));
        let mut d = sample(false);
        d[0x400] ^= 1;
        assert!(!looks(&d) && parse(&d).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sav", &sample(false), 20);
        crate::edit_fuzz::edits_hold("BWP04C07.sav", &sample(true), 20);
    }
}
