//! Pikmin saves of the GameCube (`.gci`).
//!
//! Behind the 0x40 bytes of the card's own header are a banner, two blocks of options and, from
//! 0x6000 on, four games of 0x8000 bytes: three slots and the one the next save goes to. A game
//! starts with its state, slot, day and ship parts and the Pikmin of each colour (-1 without an
//! Onion), then `cont` and the Pikmin in the Onions by colour and by leaf, bud and flower. It ends
//! with a number that counts up with every save and with the checksum. The layout is the one of
//! the Pikmin decompilation (CC0, see THIRD_PARTY_NOTICES).

use super::bytes::{be32, le32, put32};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Pikmin save";

const LEN: usize = 0x2_6040;
const FIRST: usize = 0x6040;
const GAME: usize = 0x8000;
/// The colours in the order of the Onions, with where the total of each is.
const COLOURS: [(&str, usize); 3] = [("Blue", 12), ("Red", 4), ("Yellow", 8)];
const STAGES: [&str; 3] = ["leaf", "bud", "flower"];
const ONIONS: usize = 24;
const DAY: usize = 2;
/// The most the game's own counters have room for.
const MOST: i64 = 999;

fn sum(game: &[u8]) -> u32 {
    let words = game[..GAME - 8].chunks_exact(4).enumerate();
    words.fold(0, |sum: u32, (i, w)| {
        let i = i as u8;
        let salt = u32::from_be_bytes([i, i.wrapping_add(1), i.wrapping_sub(1), i.wrapping_add(2)]);
        sum.wrapping_sub(salt).wrapping_sub(be32(w, 0))
    })
}

fn has_onion(game: &[u8], colour: usize) -> bool {
    be32(game, COLOURS[colour].1) != u32::MAX
}

fn whole(d: &[u8]) -> bool {
    d.len() == LEN && d.starts_with(b"GPI") && &d[4..6] == b"01"
}

/// The slots in use with where their newest game starts.
fn slots(d: &[u8]) -> Vec<(usize, usize)> {
    let mut newest = [None::<(u32, usize)>; 3];
    for at in (0..4).map(|i| FIRST + i * GAME) {
        let game = &d[at..at + GAME];
        let good = game[0] == 2 && game[1] < 3 && &game[20..24] == b"tnoc" && be32(game, GAME - 4) == sum(game);
        if good {
            let slot = &mut newest[usize::from(game[1])];
            *slot = (*slot).max(Some((be32(game, GAME - 8), at)));
        }
    }
    newest.iter().enumerate().filter_map(|(i, s)| s.map(|(_, at)| (i + 1, at))).collect()
}

/// The day and the nine numbers of the Onions, for each slot in use.
fn numbers(d: &[u8]) -> Vec<u8> {
    let of = |(_, at): (usize, usize)| {
        let counts = (0..9).map(move |i| be32(d, at + ONIONS + 4 * i));
        std::iter::once(u32::from(d[at + DAY])).chain(counts)
    };
    slots(d).into_iter().flat_map(of).flat_map(u32::to_le_bytes).collect()
}

fn put(file: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    for ((_, at), new) in slots(file).into_iter().zip(new.chunks_exact(40)) {
        let game = &mut out[at..at + GAME];
        game[DAY] = new[0];
        for (c, (_, total)) in COLOURS.iter().enumerate() {
            if !has_onion(game, c) {
                continue;
            }
            for i in 3 * c..3 * c + 3 {
                let (old, new) = (be32(game, ONIONS + 4 * i), le32(new, 4 + 4 * i));
                let all = be32(game, *total).wrapping_add(new).wrapping_sub(old);
                put32(game, *total, all.swap_bytes());
                put32(game, ONIONS + 4 * i, new.swap_bytes());
            }
        }
        let sum = sum(game);
        put32(game, GAME - 4, sum.swap_bytes());
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    whole(d) && !slots(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Pikmin save with a game in it").into());
    }
    let inner = numbers(d);
    let mut b = Builder::new(&inner);
    b.inside(d, put);
    let slots = slots(d);
    for (i, (slot, _)) in slots.iter().enumerate() {
        b.ranged(&["Status", "Day", &format!("Slot {slot}")], 40 * i, Kind::U32, 1, 30);
    }
    for (c, (colour, _)) in COLOURS.iter().enumerate() {
        for (s, stage) in STAGES.iter().enumerate() {
            for (i, (slot, _)) in slots.iter().enumerate().filter(|(_, (_, at))| has_onion(&d[*at..], c)) {
                let path = ["Pikmin", &format!("{colour}, {stage}"), &format!("Slot {slot}")];
                b.ranged(&path, 40 * i + 4 + 4 * (3 * c + s), Kind::U32, 0, MOST);
            }
        }
    }
    b.info(&["Info", "Slots in use"], slots.len());
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up card: a new game in the first slot, saved twice.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut d = vec![0; LEN];
    d[..6].copy_from_slice(b"GPIE01");
    for (i, count) in [(0u32, 7u32), (3, 9)] {
        let game = &mut d[FIRST + i as usize * GAME..][..GAME];
        game[..4].copy_from_slice(&[2, 0, 5, 3]);
        game[4..8].copy_from_slice(&(count + 1).to_be_bytes());
        game[8..16].fill(0xFF);
        game[20..24].copy_from_slice(b"tnoc");
        game[36..40].copy_from_slice(&count.to_be_bytes());
        game[40..44].copy_from_slice(&1u32.to_be_bytes());
        game[60..64].copy_from_slice(b"hcac");
        game[GAME - 8..GAME - 4].copy_from_slice(&i.to_be_bytes());
        let sum = sum(game);
        game[GAME - 4..].copy_from_slice(&sum.to_be_bytes());
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_game_and_its_total_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Pikmin/Red, leaf/Slot 1"), Some(&9.into()));
        assert_eq!(doc.view.pointer("/Pikmin/Blue, leaf"), None);
        doc.set("/Pikmin/Red, flower/Slot 1", 100.into()).unwrap();
        doc.set("/Status/Day/Slot 1", 1.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(new[..FIRST + 3 * GAME], d[..FIRST + 3 * GAME]);
        let game = &new[FIRST + 3 * GAME..];
        assert_eq!((game[DAY], be32(game, 4), be32(game, 44), sum(game)), (1, 110, 100, be32(game, GAME - 4)));
        let mut bad = new;
        bad[FIRST + 3 * GAME + 70] ^= 1;
        assert_eq!(slots(&bad), [(1, FIRST)]);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Pikmin", &sample(), 40);
    }
}
