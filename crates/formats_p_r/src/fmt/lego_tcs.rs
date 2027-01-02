//! LEGO Star Wars: The Complete Saga (PC), beyond the stud counter `lego_classic` finds: chapters,
//! bounty hunter missions, characters and extras.
//!
//! Places are from the start of the file. A 12-byte record for each level from 0x9854 (open,
//! story finished, True Jedi, ?, all minikits, minikits, red brick, challenge, best time), one
//! byte for each bounty hunter mission from 0x9D0C, a byte for each character from 0x9D20 (3 when
//! unlocked) with a bit for each one bought in the shop from 0x9C08, and a bit for each extra,
//! bought from 0x9C18 and usable from 0x9C28. The number of gold bricks at 0x9C42 is the game's
//! own total. Facts from the MIT-licensed cheat table by Polly May and the MIT-licensed
//! Archipelago world for the game.

use super::fields::{Builder, Kind};
use super::lego_tcs_names::{BONUS_LEVELS, BOUNTIES, CHAPTERS, CHARACTERS, CHARACTER_SHOP, EXTRAS};

const LEVELS: usize = 0x9854;
const RECORD: usize = 12;
const BRICKS: usize = 0x9C42;
const BOUNTY: usize = 0x9D0C;
const CHARACTER: usize = 0x9D20;
const BOUGHT_CHARACTERS: usize = 0x9C08;
const BOUGHT_EXTRAS: usize = 0x9C18;
const USABLE_EXTRAS: usize = 0x9C28;
/// The bricks for sale in the cantina, a bit each.
const BRICK_SHOP: usize = 0x9C20;
const ALL_MINIKITS: u8 = 10;

fn level(record: usize) -> usize {
    LEVELS + RECORD * record
}

/// The gold bricks from everything this screen changes.
fn bricks(d: &[u8]) -> i64 {
    let chapters = CHAPTERS.iter().flat_map(|c| [level(c.0) + 1, level(c.0) + 2, level(c.0) + 4]);
    let bonus = BONUS_LEVELS.iter().map(|l| level(l.0) + 1);
    let bounties = (0..BOUNTIES.len()).map(|i| BOUNTY + i);
    let shop = u16::from_le_bytes([d[BRICK_SHOP], d[BRICK_SHOP + 1]]).count_ones();
    chapters.chain(bonus).chain(bounties).filter(|&at| d[at] & 1 == 1).count() as i64 + i64::from(shop)
}

pub fn add(b: &mut Builder, d: &[u8]) {
    b.info(&["Gold bricks"], d[BRICKS]);
    let mut tick = |path: &[&str], at: usize| {
        b.tick(path, at, Kind::U8, 0);
        b.moves(path);
    };
    for (record, name) in CHAPTERS {
        let at = level(record);
        for (label, i) in [("Open", 0), ("Story", 1), ("True Jedi", 2), ("Red brick", 6)] {
            tick(&["Chapters", name, label], at + i);
        }
    }
    for (record, name) in BONUS_LEVELS {
        tick(&["Bonus levels", name], level(record) + 1);
    }
    for (i, name) in BOUNTIES.iter().enumerate() {
        tick(&["Bounty hunter missions", name], BOUNTY + i);
    }
    for (id, name) in CHARACTERS {
        tick(&["Characters", name], CHARACTER + id);
    }
    for (record, name) in CHAPTERS {
        let path = ["Chapters", name, "Minikits"];
        b.ranged(&path, level(record) + 5, Kind::U8, 0, i64::from(ALL_MINIKITS));
        b.moves(&path);
    }
    for (bit, name) in EXTRAS {
        b.tick(&["Extras", name], USABLE_EXTRAS + bit as usize / 8, Kind::U8, bit % 8);
    }
}

fn set_bit(d: &mut [u8], at: usize, bit: usize, on: bool) {
    let mask = 1 << (bit % 8);
    d[at + bit / 8] = if on { d[at + bit / 8] | mask } else { d[at + bit / 8] & !mask };
}

/// Brings what follows from the changed values in line: the minikit bricks, the second bit of an
/// unlocked character, what the shops have sold and the total of gold bricks.
pub fn follow(d: &mut [u8], before: &[u8]) {
    for (record, _) in CHAPTERS {
        let at = level(record);
        if d[at + 5] != before[at + 5] {
            d[at + 4] = u8::from(d[at + 5] == ALL_MINIKITS);
        }
    }
    for (id, _) in CHARACTERS {
        let at = CHARACTER + id;
        if d[at] != before[at] {
            let on = d[at] & 1 == 1;
            d[at] = if on { 3 } else { 0 };
            if let Some(place) = CHARACTER_SHOP.iter().position(|&c| c == id) {
                set_bit(d, BOUGHT_CHARACTERS, place, on);
            }
        }
    }
    for (bit, _) in EXTRAS {
        let bit = bit as usize;
        let usable = |d: &[u8]| d[USABLE_EXTRAS + bit / 8] >> (bit % 8) & 1 == 1;
        if usable(d) != usable(before) {
            let on = usable(d);
            set_bit(d, BOUGHT_EXTRAS, bit, on);
        }
    }
    // Some bricks come from places this screen doesn't show, so the total moves by the difference.
    let total = i64::from(before[BRICKS]) + bricks(d) - bricks(before);
    d[BRICKS] = total.clamp(0, 160) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bricks_characters_and_shops_follow() {
        let mut before = vec![0u8; 40572];
        before[BRICKS] = 5;
        let mut d = before.clone();
        d[level(0) + 1] = 1;
        d[level(0) + 5] = 10;
        d[CHARACTER + 17] = 1;
        d[CHARACTER + 1] = 1;
        d[USABLE_EXTRAS + 1] = 1;
        follow(&mut d, &before);
        assert_eq!(d[level(0) + 4], 1);
        assert_eq!(d[BRICKS], 7);
        assert_eq!((d[CHARACTER + 17], d[CHARACTER + 1]), (3, 3));
        assert_eq!(d[BOUGHT_CHARACTERS], 1);
        assert_eq!(d[BOUGHT_EXTRAS + 1], 1);
        let mut back = d.clone();
        back[level(0) + 5] = 9;
        back[CHARACTER + 17] = 2;
        follow(&mut back, &d);
        assert_eq!((back[level(0) + 4], back[BRICKS]), (0, 6));
        assert_eq!((back[CHARACTER + 17], back[BOUGHT_CHARACTERS]), (0, 0));
    }

    #[test]
    fn every_record_is_named_once() {
        let mut ids: Vec<usize> = CHARACTERS.iter().map(|c| c.0).collect();
        ids.dedup();
        assert_eq!(ids.len(), CHARACTERS.len());
        assert!(CHARACTER_SHOP.iter().all(|c| ids.contains(c)));
        assert_eq!(EXTRAS.iter().enumerate().filter(|(i, e)| *i as u32 != e.0).count(), 0);
    }
}
