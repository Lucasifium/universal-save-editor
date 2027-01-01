//! Wolfenstein 3D (`SAVEGAM0.WL6`) and Spear of Destiny (`SAVEGAM0.SOD`): a 32-byte name, the state
//! of the game, and the level. The game adds up the state, the level and its things, and keeps
//! the sum in the last four bytes.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Wolfenstein 3D save";
const NAME: usize = 32;
const STATE: usize = 66;
/// The results of the floors played so far: ten bytes each, 8 floors or 20.
const FLOORS: [usize; 2] = [80, 200];
const MAP: usize = 64 * 64;
/// After the level: which areas are open, then 60 bytes for each guard, then these.
const AREAS: usize = 37 * 37 + 37 * 2;
const GUARD: usize = 60;
const TAIL: usize = 2 + 400 * 8 + 64 * 2 + 64 * 10 + 5 * 2;

/// The most the status bar can show.
const SCORE_MOST: i64 = 999_999;
const DIFFICULTY: [&str; 4] = ["Can I play, Daddy?", "Don't hurt me.", "Bring 'em on!", "I am Death incarnate!"];
const WEAPONS: [&str; 4] = ["Knife", "Pistol", "Machine gun", "Chain gun"];

/// The parts that are added up, in order. A save of 8 floors can be as long as one of 20, so the
/// player's place on the map (once in parts of a tile, once in whole tiles) settles which it is.
fn parts(d: &[u8]) -> Option<Vec<(usize, usize)>> {
    let short = |at: usize| u16::from_le_bytes([d[at], d[at + 1]]);
    FLOORS.into_iter().find_map(|floors| {
        let level = NAME + STATE + floors;
        let player = level + 3 * MAP + AREAS;
        let guards = d.len().checked_sub(player + TAIL + 4)?;
        if guards < GUARD || guards % GUARD != 0 || !(1..64).contains(&short(player + 24)) || short(player + 18) != short(player + 24) || short(player + 22) != short(player + 26) {
            return None;
        }
        let tail = d.len() - 4 - TAIL;
        let mut out = vec![(NAME, STATE), (NAME + STATE, floors), (level, MAP), (level + MAP, 2 * MAP), (tail, 2), (tail + 2, 3200), (tail + 3202, 128), (tail + 3330, 640)];
        out.extend((0..5).map(|i| (tail + 3970 + 2 * i, 2)));
        Some(out)
    })
}

fn sum(d: &[u8], parts: &[(usize, usize)]) -> u32 {
    parts.iter().flat_map(|&(at, n)| d[at..at + n].windows(2)).map(|w| u32::from(w[0] ^ w[1])).sum()
}

fn add_up(d: &mut Vec<u8>) {
    if let Some(p) = parts(d) {
        let v = sum(d, &p).to_le_bytes();
        let end = d.len() - 4;
        d[end..].copy_from_slice(&v);
    }
}

pub fn looks(d: &[u8]) -> bool {
    (18_000..60_000).contains(&d.len()) && d[NAME] < 4 && d[NAME + 1] == 0 && parts(d).is_some_and(|p| d.last_chunk() == Some(&sum(d, &p).to_le_bytes()))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Wolfenstein 3D save").into());
    }
    let mut b = Builder::new(d);
    let text = d[..NAME].split(|c| *c == 0).next().unwrap_or_default();
    b.info(&["Game", "Name"], String::from_utf8_lossy(text).trim().to_string());
    let floor = u16::from_le_bytes([d[NAME + 2], d[NAME + 3]]);
    b.info(&["Game", "Floor"], u32::from(floor) + 1);
    b.named(&["Game", "Difficulty"], NAME, Kind::U16, &DIFFICULTY);
    b.ranged(&["Game", "Score"], NAME + 8, Kind::I32, 0, SCORE_MOST);
    b.ranged(&["Player", "Lives"], NAME + 16, Kind::I16, 0, 9);
    b.ranged(&["Player", "Health"], NAME + 18, Kind::I16, 1, 100);
    b.ranged(&["Player", "Ammo"], NAME + 20, Kind::I16, 0, 99);
    b.tick(&["Player", "Gold key"], NAME + 22, Kind::U16, 0);
    b.tick(&["Player", "Silver key"], NAME + 22, Kind::U16, 1);
    b.named(&["Player", "Best weapon"], NAME + 24, Kind::U16, &WEAPONS);
    // The weapon in hand and the one chosen follow, as when the game hands a better weapon over: the game only
    // lets a weapon up to the best one be chosen.
    b.mirror(&["Player", "Best weapon"], NAME + 26);
    b.mirror(&["Player", "Best weapon"], NAME + 28);
    Ok(b.finish(KIND, Checksum::Custom(add_up)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(floors: usize) -> Vec<u8> {
        let mut d = b"Floor 2".to_vec();
        let player = NAME + STATE + floors + 3 * MAP + AREAS;
        d.resize(player + 3 * GUARD + TAIL + 4, 0);
        d[NAME..NAME + 26].copy_from_slice(&[2, 0, 1, 0, 0, 0, 0, 0, 0x2C, 1, 0, 0, 0x40, 0x9C, 0, 0, 3, 0, 80, 0, 26, 0, 1, 0, 2, 0]);
        for (at, v) in [(18, 28), (22, 25), (24, 28), (26, 25)] {
            d[player + at] = v;
        }
        d[NAME + STATE + floors + 70] = 9;
        add_up(&mut d);
        d
    }

    #[test]
    fn a_change_is_added_up() {
        for floors in FLOORS {
            let mut d = sample(floors);
            assert_eq!(parts(&d).unwrap()[1].1, floors);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let v = |p: &str| doc.view.pointer(p).unwrap().clone();
            assert_eq!(v("/Game/Score"), 300);
            assert_eq!(v("/Game/Difficulty"), "Bring 'em on!");
            assert_eq!(v("/Player/Gold key"), true);
            assert_eq!(v("/Player/Best weapon"), "Machine gun");
            assert!(doc.set("/Player/Ammo", 100.into()).is_err());
            doc.set("/Player/Ammo", 99.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            let end = d.len() - 4;
            // 26 becomes 99 between two zeros: both steps count.
            d[NAME + 20] = 99;
            let was = u32::from_le_bytes(d[end..].try_into().unwrap());
            d[end..].copy_from_slice(&(was + 2 * (99 - 26)).to_le_bytes());
            assert_eq!(out, d);
        }
    }

    #[test]
    fn the_best_weapon_is_put_in_hand() {
        let d = sample(80);
        let mut doc = parse(&d).unwrap();
        doc.set("/Player/Best weapon", "Chain gun".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[NAME + 24..NAME + 30], [3, 0, 3, 0, 3, 0]);
        assert!(looks(&out));
    }

    #[test]
    fn a_wrong_sum_is_left_alone() {
        let mut d = sample(80);
        d[NAME + 20] ^= 1;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(200), 10);
    }
}
