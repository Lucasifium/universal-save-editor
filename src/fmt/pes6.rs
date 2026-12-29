//! Pro Evolution Soccer 6 (PC), the option file `KONAMI-WIN32PES6OPT`: 1,191,936 bytes, each XORed
//! with a key of 256 bytes that repeats. Inside are ten blocks. Eight bytes in front of each is
//! the sum of its words, and the words of every block but the first are mixed once more with a
//! list of 446 numbers, which starts again with each block. Both lists were worked out from a
//! save: most of the file is zeros, which show them as they are.
//!
//! The fifth block holds the players, 124 bytes each: the name in UTF-16, the name on the shirt,
//! then the abilities from byte 48 on, seven bits each.

use super::bytes::{le32, put32};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Pro Evolution Soccer 6 option file";
const SIZE: usize = 1_191_936;
/// Where the blocks start and how long they are.
const BLOCKS: [(usize, usize); 10] = [
    (12, 4844),
    (5144, 1268),
    (9544, 4730),
    (14_288, 22_816),
    (37_116, 620_000),
    (657_956, 93_501),
    (751_472, 12_320),
    (763_804, 147_328),
    (911_144, 259_364),
    (1_170_520, 21_032),
];
const KEYS: &[u8] = include_bytes!("data/pes6_keys.bin");
const NUMBERS: usize = 446;
const TURN: u32 = 0x7AB3_684C;
const PLAYERS: usize = 37_116;
const PLAYER: usize = 124;
/// The players of the teams; those after them belong to the empty places of the file.
const LAST: usize = 4784;
/// The bit that tells the game a player's abilities are no longer its own.
const CHANGED: (usize, u8) = (87, 0x10);

/// The abilities (1 to 99) by the byte they are in.
const ABILITIES: [(usize, &str); 26] = [
    (54, "Attack"),
    (55, "Defense"),
    (56, "Balance"),
    (57, "Stamina"),
    (58, "Speed"),
    (59, "Acceleration"),
    (60, "Response"),
    (61, "Agility"),
    (62, "Dribble accuracy"),
    (63, "Dribble speed"),
    (64, "Short pass accuracy"),
    (65, "Short pass speed"),
    (66, "Long pass accuracy"),
    (67, "Long pass speed"),
    (68, "Shot accuracy"),
    (69, "Shot power"),
    (70, "Shot technique"),
    (71, "Free kick accuracy"),
    (72, "Swerve"),
    (73, "Heading"),
    (74, "Jump"),
    (76, "Technique"),
    (77, "Aggression"),
    (78, "Mentality"),
    (79, "Goalkeeping"),
    (75, "Teamwork"),
];

/// Takes the 256-byte key off, or puts it on.
fn shift(d: &[u8]) -> Vec<u8> {
    d.iter().zip(KEYS[..256].iter().cycle()).map(|(b, k)| b ^ k).collect()
}

/// Runs `f` over the words of each mixed block with the number for that word.
fn each_word(d: &mut [u8], f: fn(u32, u32) -> u32) {
    for (start, len) in &BLOCKS[1..] {
        for (i, word) in d[*start..start + len].chunks_exact_mut(4).enumerate() {
            let v = f(le32(word, 0), le32(KEYS, 256 + 4 * (i % NUMBERS)));
            word.copy_from_slice(&v.to_le_bytes());
        }
    }
}

fn sum(d: &[u8], (start, len): (usize, usize)) -> u32 {
    d[start..start + len].chunks_exact(4).fold(0, |s, w| s.wrapping_add(le32(w, 0)))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && {
        let head = shift(&d[..5120]);
        le32(&head, 0) as usize == BLOCKS[0].1 && le32(&head, 4) == sum(&head, BLOCKS[0])
    }
}

fn open(d: &[u8]) -> Result<Vec<u8>, String> {
    if !looks(d) {
        return Err("not a Pro Evolution Soccer 6 option file".into());
    }
    let mut d = shift(d);
    if BLOCKS.iter().any(|b| le32(&d, b.0 - 8) != sum(&d, *b)) {
        return Err("the option file's checks do not add up".into());
    }
    each_word(&mut d, |c, k| c.wrapping_sub(k).wrapping_add(TURN) ^ TURN);
    Ok(d)
}

fn close(plain: &[u8]) -> Vec<u8> {
    let mut d = plain.to_vec();
    each_word(&mut d, |p, k| (p ^ TURN).wrapping_sub(TURN).wrapping_add(k));
    for b in BLOCKS {
        let sum = sum(&d, b);
        put32(&mut d, b.0 - 8, sum);
    }
    shift(&d)
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut inner = inner.to_vec();
    let Ok(old) = open(outer) else { return outer.to_vec() };
    if inner == old {
        return outer.to_vec();
    }
    for at in (0..LAST).map(|n| PLAYERS + n * PLAYER) {
        if inner[at..at + PLAYER] != old[at..at + PLAYER] {
            inner[at + CHANGED.0] |= CHANGED.1;
        }
    }
    close(&inner)
}

fn name(d: &[u8]) -> Option<String> {
    let units: Vec<u16> = d[..32].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    let name = String::from_utf16(&units).ok()?;
    let name = name.trim();
    (!name.is_empty() && !name.chars().any(char::is_control)).then(|| name.to_string())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let plain = open(d)?;
    let mut b = Builder::new(&plain);
    let mut seen: HashMap<String, usize> = HashMap::new();
    for at in (1..LAST).map(|n| PLAYERS + n * PLAYER) {
        let Some(name) = name(&plain[at..]) else { continue };
        let nth = seen.entry(name.clone()).or_default();
        *nth += 1;
        let row = if *nth == 1 { name } else { format!("{name} ({nth})") };
        b.bits(&["Players", &row, "Age"], at + 112, Kind::U16, 9, 5, 15, 15, 46);
        b.bits(&["Players", &row, "Height (cm)"], at + 88, Kind::U8, 0, 6, 148, 148, 211);
        for (byte, label) in ABILITIES {
            b.bits(&["Players", &row, label], at + byte, Kind::U8, 0, 7, 0, 1, 99);
        }
        for (byte, shift, label) in [(80, 11, "Weak foot accuracy"), (80, 3, "Weak foot frequency"), (80, 8, "Condition"), (80, 0, "Consistency")] {
            b.bits(&["Players", &row, label], at + byte, Kind::U16, shift, 3, 1, 1, 8);
        }
    }
    if b.is_empty() {
        return Err("the option file holds no players".into());
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the game first.")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        put32(&mut d, 0, BLOCKS[0].1 as u32);
        for (n, name) in ["Midfield Player", "Keeper", "Keeper"].iter().enumerate() {
            let at = PLAYERS + (n + 1) * PLAYER;
            for (i, c) in name.encode_utf16().enumerate() {
                d[at + 2 * i..at + 2 * i + 2].copy_from_slice(&c.to_le_bytes());
            }
            for (byte, _) in ABILITIES {
                d[at + byte] = 0x80 | (40 + n as u8);
            }
        }
        close(&d)
    }

    #[test]
    fn players_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Players"]["Keeper (2)"]["Goalkeeping"], 42);
        doc.set("/Players/Keeper (2)/Goalkeeping", 99.into()).unwrap();
        doc.set("/Players/Midfield Player/Height (cm)", 190.into()).unwrap();
        assert!(doc.set("/Players/Midfield Player/Speed", 100.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let (old, new) = (open(&d).unwrap(), open(&out).unwrap());
        // The two values, and for both players the mark that they were changed.
        let moved: Vec<usize> = (PLAYERS..PLAYERS + LAST * PLAYER).filter(|i| old[*i] != new[*i]).map(|i| i - PLAYERS).collect();
        assert_eq!(moved, [PLAYER + 87, PLAYER + 88, 3 * PLAYER + 79, 3 * PLAYER + 87]);
        assert_eq!(new[PLAYERS + 3 * PLAYER + 79], 0x80 | 99);
        assert_eq!(parse(&out).unwrap().view["Players"]["Midfield Player"]["Height (cm)"], 190);
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let mut d = sample();
        d[700_000] ^= 1;
        assert!(parse(&d).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("KONAMI-WIN32PES6OPT", &sample(), 5);
    }
}
