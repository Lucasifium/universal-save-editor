//! Mario Golf: Advance Tour and Mario Tennis: Power Tour for the Game Boy Advance (`.sav`, 32 KiB
//! or 64 KiB).
//!
//! Both games write the same blocks: a u16 length, the sum of the u16s that follow, and the data.
//! The block at 0 starts with the game's name. Every block has a copy further on. A saved game
//! holds one record for each of the two characters: the name, then the level as a byte and the
//! experience as a u32.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

/// What level 99 takes, in both games.
const MOST: i64 = 27_669;

struct Game {
    kind: &'static str,
    marker: &'static [u8],
    slots: &'static [usize],
    len: usize,
    /// From a block to its copy.
    copy: usize,
    /// The first character's name, from the start of the block, and the room for a character.
    first: usize,
    stride: usize,
    level: usize,
    experience: usize,
}

const GAMES: [Game; 2] = [
    Game { kind: "Mario Golf: Advance Tour save", marker: b"MarioGolfGBA", slots: &[0x100], len: 0xD98, copy: 0x46E0, first: 0x6A4, stride: 0x118, level: 0x12, experience: 0x18 },
    Game { kind: "Mario Tennis: Power Tour save", marker: b"MarioTennisA", slots: &[0x400, 0x1600, 0x2800], len: 0x11B4, copy: 0x4000, first: 0x40C, stride: 0x50, level: 0x10, experience: 0x14 },
];

fn sum(data: &[u8]) -> [u8; 2] {
    data.chunks_exact(2).fold(0u16, |a, w| a.wrapping_add(u16::from_le_bytes([w[0], w[1]]))).to_le_bytes()
}

/// The game a save belongs to, and its saved games: their number and place.
fn read(d: &[u8]) -> Option<(&'static Game, Vec<(usize, usize)>)> {
    let game = GAMES.iter().find(|g| matches!(d.len(), 0x8000 | 0x10000..=0x10004) && d[4..].starts_with(g.marker))?;
    let good = |at: usize| {
        let block = &d[at..at + 4 + game.len];
        block[..2] == (game.len as u16).to_le_bytes() && block[2..4] == sum(&block[4..]) && block[game.first] != 0
    };
    let slots: Vec<_> = game.slots.iter().enumerate().map(|(i, at)| (i + 1, *at)).filter(|(_, at)| good(*at)).collect();
    (!slots.is_empty()).then_some((game, slots))
}

pub fn looks_like(d: &[u8]) -> bool {
    read(d).is_some()
}

/// Makes the sums again, and the copies that were the same before.
fn seal(d: &mut Vec<u8>, old: &[u8]) {
    let Some((game, slots)) = read(old) else { return };
    let size = 4 + game.len;
    for (_, at) in slots {
        let sum = sum(&d[at + 4..at + size]);
        d[at + 2..at + 4].copy_from_slice(&sum);
        let copy = at + game.copy;
        if old[at..at + size] == old[copy..copy + size] {
            d.copy_within(at..at + size, copy);
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (game, slots) = read(d).ok_or(problem!(OtherFile, "This is not a Mario Golf or Mario Tennis save"))?;
    let mut b = Builder::new(d);
    b.info(&["Info", "Slots in use"], slots.len());
    for (number, at) in slots {
        let slot = format!("Slot {number}");
        for i in 0..2 {
            let at = at + game.first + i * game.stride;
            let name = &d[at..at + 12];
            let name = &name[..name.iter().position(|c| *c == 0).unwrap_or(name.len())];
            let row = format!("Character {}", i + 1);
            b.info(&[&slot, &row, "Name"], encoding_rs::SHIFT_JIS.decode(name).0.into_owned());
            b.info(&[&slot, &row, "Level"], d[at + game.level]);
            b.ranged(&[&slot, &row, "Experience"], at + game.experience, Kind::U32, 0, MOST);
        }
    }
    Ok(b.finish(game.kind, Checksum::Against(seal)).with_note(crate::i18n::tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(game: &Game) -> Vec<u8> {
        let mut d = vec![0u8; 0x10000];
        d[4..4 + game.marker.len()].copy_from_slice(game.marker);
        let at = game.slots[0];
        d[at..at + 2].copy_from_slice(&(game.len as u16).to_le_bytes());
        for i in 0..2 {
            let at = at + game.first + i * game.stride;
            d[at..at + 4].copy_from_slice(b"Abcd");
            d[at + game.level] = 20;
            d[at + game.experience + 1] = 6;
        }
        let sum = sum(&d[at + 4..at + 4 + game.len]);
        d[at + 2..at + 4].copy_from_slice(&sum);
        d.copy_within(at..at + 4 + game.len, at + game.copy);
        d
    }

    #[test]
    fn both_games_open_and_keep_their_copies() {
        for game in &GAMES {
            let d = sample(game);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.kind_name, game.kind);
            assert_eq!(doc.view["Slot 1"]["Character 2"]["Name"], "Abcd");
            doc.set("/Slot 1/Character 2/Experience", 27_669.into()).unwrap();
            assert!(doc.set("/Slot 1/Character 1/Experience", 27_670.into()).is_err());
            let new = doc.to_bytes().unwrap();
            assert!(looks_like(&new));
            let (at, size) = (game.slots[0], 4 + game.len);
            assert_eq!(new[at..at + size], new[at + game.copy..at + game.copy + size]);
            let mut bad = d.clone();
            bad[at + 0x40] ^= 1;
            assert!(!looks_like(&bad) && !looks_like(&d[..0x300]));
        }
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        for game in &GAMES {
            crate::edit_fuzz::edits_hold("game.sav", &sample(game), 10);
        }
    }
}
