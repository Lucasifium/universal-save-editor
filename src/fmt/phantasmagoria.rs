//! Phantasmagoria (`PHANTSG.0`, or `phantasmagoria-phantsg.0` from ScummVM): a short list of
//! numbers the game writes itself, namely the room, the chapter, its flags, where Adrienne
//! stands and where each thing is. The order of the numbers and the things is a fact taken from
//! sluicebox/sci-scripts (see THIRD_PARTY_NOTICES.md).

use super::bytes::{i16_at, put16, u16_at};
use super::fields::{Builder, Checksum};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Phantasmagoria save";
const CHAPTER: usize = 4;
const SPEED: usize = 0x56;
const THINGS: usize = 0x58;
const DISC: usize = THINGS + 2 * ITEMS.len();
/// A thing's place is a room, or one of these.
const CARRIED: i16 = -2;
const NOWHERE: i16 = -1;
/// The bar at the bottom of the screen has eight places.
const PLACES: usize = 8;
const ITEMS: [&str; 22] = [
    "Library key",
    "Money",
    "Nail",
    "Newspaper",
    "Poker",
    "Hammer",
    "Stair key",
    "Vampire book",
    "Match",
    "Tarot card",
    "Brooch",
    "Photo",
    "Lens piece",
    "Drain cleaner",
    "Crucifix",
    "Beads",
    "Spell book",
    "Christmas ornament",
    "Stone",
    "Cutter",
    "Dog bone",
    "Figurine",
];

fn place(d: &[u8], i: usize) -> i16 {
    i16_at(d, THINGS + 2 * i).unwrap_or(NOWHERE)
}

fn count(d: &[u8]) -> usize {
    (0..ITEMS.len()).filter(|&i| place(d, i) == CARRIED).count()
}

pub fn looks(d: &[u8]) -> bool {
    let word = |at| u16_at(d, at).unwrap_or(0);
    (DISC + 10..400).contains(&d.len())
        && d.ends_with(b"\xFF\xFF")
        && word(0) < 100
        && word(2) >= 100
        && (1..=7).contains(&word(CHAPTER))
        && (1..=7).contains(&word(DISC))
        && (1..=20).contains(&word(SPEED))
        && (0..ITEMS.len()).all(|i| matches!(place(d, i), CARRIED | NOWHERE | 100..))
        && count(d) <= PLACES
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Phantasmagoria save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Game", "Chapter"], u16_at(d, CHAPTER).unwrap_or(0));
    b.info(&["Game", "Room"], u16_at(d, 2).unwrap_or(0));
    for (i, name) in ITEMS.iter().enumerate() {
        b.choose_at(&["Items", name, "Carried"], place(d, i) == CARRIED, i.to_string());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

fn carry(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, on) in changes {
        let i: usize = tag.parse().ok().filter(|i| *i < ITEMS.len()).ok_or(problem!(NotInGame))?;
        let give = on == "true";
        if (place(d, i) == CARRIED) != give {
            put16(d, THINGS + 2 * i, if give { CARRIED } else { NOWHERE } as u16);
        }
    }
    if count(d) > PLACES {
        return Err(crate::i18n::trf("Only {0} things can be carried at once", &[&PLACES]));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; THINGS];
        put16(&mut d, 2, 13_100);
        put16(&mut d, CHAPTER, 2);
        put16(&mut d, SPEED, 4);
        for i in 0..ITEMS.len() {
            let place = match i {
                0 | 7 | 8 => CARRIED,
                5 => 20_200,
                _ => NOWHERE,
            };
            d.extend(place.to_le_bytes());
        }
        d.extend([2, 0, 0xFF, 0xFF, 0x7F, 0, 0xFF, 0xFF, 0x8F, 3, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF]);
        d
    }

    #[test]
    fn things_come_and_go() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Game"]["Chapter"], 2);
        assert_eq!(doc.view["Items"]["Match"]["Carried"], true);
        doc.set("/Items/Match/Carried", false.into()).unwrap();
        doc.set("/Items/Hammer/Carried", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!([place(&out, 8), place(&out, 5), place(&out, 0)], [NOWHERE, CARRIED, CARRIED]);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
    }

    #[test]
    fn no_more_than_eight_things() {
        let mut d = sample();
        let all: Vec<(Arc<str>, String)> = (0..9).map(|i| (i.to_string().into(), "true".to_string())).collect();
        assert!(carry(&mut d, &all).unwrap_err().contains("8 things"));
        assert!(carry(&mut sample(), &all[..6]).is_ok());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("PHANTSG.0", &sample(), 30);
    }
}
