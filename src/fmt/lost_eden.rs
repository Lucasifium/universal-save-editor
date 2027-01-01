//! Lost Eden, saved by the DOS game as `EDV2_021.SAV`: the game's own variables, then rooms,
//! things to carry, people and dialogues, always of the same length. The names of the variables
//! and of the things come from ScummVM (`engines/cryo`, GPL-3.0, see THIRD_PARTY_NOTICES.md).

use super::bytes::u16_at;
use super::fields::{Builder, Checksum};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Lost Eden save";
const SIZE: usize = 16_720;
const DAY: usize = 0x08;
/// What is carried and what has ever been found, one bit each; those of the powers follow.
const CARRIED_BITS: usize = 0x22;
const FOUND_BITS: usize = 0x2A;
/// The number and state of the thing the player holds out.
const IN_HAND: usize = 0x63;
/// One record for each thing: its number, its state, the rooms it lies in, its bit among the
/// things and among the powers, and how many are carried.
const THINGS: usize = 0x187B;
const THING: usize = 10;
const STATE: usize = 1;
const BITS: usize = 4;
const COUNT: usize = 8;
const NUMBER: usize = 42;
const OWNED: u8 = 1;
const HELD: u8 = 2;
const NAMES: [(usize, &str); 38] = [
    (1, "Way stone"),
    (2, "Shell"),
    (3, "Talisman"),
    (4, "Tooth"),
    (5, "Prism"),
    (6, "Flute"),
    (7, "Apple"),
    (8, "Egg"),
    (9, "Root"),
    (11, "Mushroom"),
    (12, "Bad mushroom"),
    (13, "Knife"),
    (14, "Nest"),
    (15, "Full nest"),
    (16, "Gold"),
    (17, "Moonstone"),
    (18, "Bag"),
    (19, "Sunstone"),
    (20, "Horn"),
    (21, "Sword"),
    (22, "Mask of Death"),
    (23, "Mask of Bonding"),
    (24, "Mask of Birth"),
    (25, "Eye in the Storm"),
    (26, "Sky Hammer"),
    (27, "Fire in the Clouds"),
    (28, "Within and Without"),
    (29, "Eye in the Cyclone"),
    (30, "River that Winds"),
    (31, "Trumpet"),
    (33, "Drum"),
    (36, "Ring"),
    (37, "Tablet 1"),
    (38, "Tablet 2"),
    (39, "Tablet 3"),
    (40, "Tablet 4"),
    (41, "Tablet 5"),
    (42, "Tablet 6"),
];

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && (0..NUMBER).all(|i| usize::from(d[THINGS + i * THING]) == i + 1)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Lost Eden save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Game", "Day"], u16_at(d, DAY).unwrap_or(0));
    for (id, name) in NAMES {
        let count = u16_at(d, THINGS + (id - 1) * THING + COUNT).unwrap_or(0);
        b.choose_at(&["Items", name, "Carried"], count > 0, id.to_string());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

/// Gives or takes things the way the game does.
fn carry(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, now) in changes {
        let id = tag.parse::<usize>().ok().filter(|i| (1..=NUMBER).contains(i)).ok_or(problem!(NotInGame))?;
        let at = THINGS + (id - 1) * THING;
        let give = now == "true";
        d[at + COUNT..at + COUNT + 2].copy_from_slice(&[u8::from(give), 0]);
        // Two bytes for the things, then two for the powers.
        for i in 0..4 {
            let bits = d[at + BITS + i];
            if give {
                d[CARRIED_BITS + i] |= bits;
                d[FOUND_BITS + i] |= bits;
            } else {
                d[CARRIED_BITS + i] &= !bits;
            }
        }
        if give {
            d[at + STATE] |= OWNED;
        } else {
            d[at + STATE] &= !(OWNED | HELD);
            if usize::from(d[IN_HAND]) == id {
                d[IN_HAND..IN_HAND + 2].fill(0);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        for i in 0..NUMBER {
            let at = THINGS + i * THING;
            d[at] = i as u8 + 1;
            d[at + BITS] = 1 << (i % 8);
        }
        d[DAY] = 30;
        for id in [2, 7] {
            let at = THINGS + (id - 1) * THING;
            d[at + STATE] = OWNED;
            d[at + COUNT] = 1;
            d[CARRIED_BITS] |= d[at + BITS];
            d[FOUND_BITS] |= d[at + BITS];
        }
        d[IN_HAND] = 7;
        d
    }

    #[test]
    fn items_come_and_go() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"]["Shell"]["Carried"], true);
        doc.set("/Items/Prism/Carried", true.into()).unwrap();
        doc.set("/Items/Apple/Carried", false.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[CARRIED_BITS], out[FOUND_BITS], out[IN_HAND]), (0b1_0010, 0b101_0010, 0));
        let doc = parse(&out).unwrap();
        assert_eq!(doc.view["Items"]["Prism"]["Carried"], true);
        assert_eq!(doc.view["Items"]["Apple"]["Carried"], false);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("EDV2_021.SAV", &sample(), 30);
    }
}
