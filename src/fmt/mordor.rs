//! Middle-earth: Shadow of Mordor (PC) saves (`gamedata.sav`): `SAVE`, the size and a list of chunks (a tag, a
//! version, the size plus four, a zero, the size, the data) for the settings, then two games, each its size and
//! chunks of its own. Inside a chunk every value has its type in front (`04` for a whole number).
//!
//! `PDIC` keeps what the player has earned in places that never move, `IVPD` what they carry as pairs of an item
//! and a number, and `IVMG` lists the same pairs again. The first version of the game had one `PPIV` and `PLYR`.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Middle-earth: Shadow of Mordor save";

/// Mirian among the things carried, up to the type of the number behind it.
const MIRIAN: [u8; 5] = [0x56, 0x41, 0xfd, 0xec, 0x04];
/// The size of `PDIC` in the version these places are from.
const PLAYER: usize = 10_820;
const LEVEL: usize = 0x1c4b;
const XP: usize = 0x1c50;
const POINTS: usize = 0x1c5f;
/// Two numbers behind them that every save has.
const FIXED: (usize, [u8; 9]) = (0x1c64, [0x04, 0x5f, 0x01, 0, 0, 0, 0, 0x98, 0x55]);

/// The data of the chunks from `at` on, and where they end.
fn chunks(d: &[u8], mut at: usize, end: usize) -> (Vec<([u8; 4], Range<usize>)>, usize) {
    let mut out = vec![];
    while let (Some(tag), Some(outer), Some(n)) = (d.get(at..at + 4), u32_at(d, at + 8), u32_at(d, at + 16)) {
        let to = (at + 20).saturating_add(n as usize);
        if Some(outer) != n.checked_add(4) || to > end {
            break;
        }
        out.push((tag.try_into().unwrap_or_default(), at + 20..to));
        at = to;
    }
    (out, at)
}

/// The chunks of each of the games.
fn games(d: &[u8]) -> Option<Vec<Vec<([u8; 4], Range<usize>)>>> {
    let end = u32_at(d, 12)? as usize;
    if !d.starts_with(b"SAVE\x01\0\0\0\0\0\0\0") || d.get(20..24)? != b"AUDS" || end > d.len() {
        return None;
    }
    let (_, at) = chunks(d, 20, end);
    let n = u32_at(d, at)? as usize;
    if !(1..=8).contains(&n) {
        return None;
    }
    let mut out = vec![];
    let mut from = 0;
    // A game's size is some way in front of it, so its first chunk is looked for instead.
    let starts: Vec<usize> = memchr::memmem::find_iter(&d[..end], b"SAVE").filter(|&p| p >= at).collect();
    for start in starts {
        if start < from {
            continue;
        }
        let (head, _) = chunks(d, start, end);
        let Some((_, first)) = head.first() else { continue };
        let (rest, to) = chunks(d, first.end + 4, end);
        if rest.len() > 5 {
            from = to;
            out.push(rest);
        }
    }
    Some(out)
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let games = games(d)?;
    let mut b = Builder::new(d);
    for (i, parts) in games.iter().enumerate() {
        let part = |tag: &[u8; 4]| parts.iter().find(|(t, _)| t == tag).map(|(_, r)| r.clone());
        let slot = format!("Game {}", i + 1);
        if let Some(p) = part(b"PDIC").filter(|p| p.len() == PLAYER) {
            let own = &d[p.clone()];
            let whole = own[FIXED.0..].starts_with(&FIXED.1) && [LEVEL, XP, POINTS].iter().all(|&at| own[at] == 4);
            // A game that has not been started has no level.
            if !whole || u32_at(own, LEVEL + 1)? == 0 {
                continue;
            }
            b.ranged(&[&slot, "Level"], p.start + LEVEL + 1, Kind::U32, 1, 40);
            // The highest in public saves.
            b.ranged(&[&slot, "Experience"], p.start + XP + 1, Kind::U32, 0, 2_004_954);
            // The highest in public saves.
            b.ranged(&[&slot, "Ability points"], p.start + POINTS + 1, Kind::U32, 0, 15);
        }
        let Some(bag) = part(b"IVPD").or_else(|| part(b"PPIV")) else { continue };
        let Some(at) = memchr::memmem::rfind(&d[bag.clone()], &MIRIAN).map(|i| bag.start + i + MIRIAN.len()) else { continue };
        let path = [slot.as_str(), "Mirian"];
        // The highest in public saves.
        b.ranged(&path, at, Kind::U32, 0, 30_025);
        // The other list has it too, among those of other people.
        let Some(list) = part(b"IVMG").or_else(|| part(b"PLYR")) else { continue };
        let copy = memchr::memmem::find_iter(&d[list.clone()], &MIRIAN).map(|i| list.start + i + MIRIAN.len()).filter(|&c| u32_at(d, c) == u32_at(d, at)).last();
        if let Some(copy) = copy {
            b.mirror(&path, copy);
        }
    }
    if b.is_empty() {
        return None;
    }
    b.info(&["File"], "Shadow of Mordor");
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let n = data.len() as u32;
        [&tag[..], &1u32.to_le_bytes(), &(n + 4).to_le_bytes(), &[0; 4], &n.to_le_bytes(), data].concat()
    }

    fn sample() -> Vec<u8> {
        let game = |level: u32, mirian: u32| {
            let mut own = vec![0; PLAYER];
            for (at, v) in [(LEVEL, level), (XP, level * 100), (POINTS, 2)] {
                own[at] = 4;
                own[at + 1..at + 5].copy_from_slice(&v.to_le_bytes());
            }
            own[FIXED.0..FIXED.0 + 9].copy_from_slice(&FIXED.1);
            let pair = |n: u32| [&MIRIAN[..], &n.to_le_bytes()].concat();
            let bag = if level > 0 { [pair(25), pair(mirian)].concat() } else { vec![0; 18] };
            let rest = [part(b"IVGD", &[1; 9]), part(b"PDIC", &own), part(b"IVMG", &bag), part(b"IVPD", &bag), part(b"DIFF", &[0; 40]), part(b"GCPT", &[0; 5])].concat();
            [part(b"SAVE", &[7; 30]), vec![1, 2, 3, 4], rest].concat()
        };
        let body = [part(b"AUDS", &[0; 36]), vec![2, 0, 0, 0], game(12, 510), vec![9; 8], game(0, 0)].concat();
        let mut out = b"SAVE\x01\0\0\0\0\0\0\0".to_vec();
        out.extend((body.len() as u32 + 20).to_le_bytes());
        out.extend(1u32.to_le_bytes());
        out.extend(body);
        out.resize(out.len() + 500, 0);
        out
    }

    #[test]
    fn a_game_opens_and_changes() {
        let d = sample();
        let mut doc = parse(&d).expect("the save");
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Game 1"]["Level"], &doc.view["Game 1"]["Mirian"]), (&12.into(), &510.into()));
        assert!(doc.view.get("Game 2").is_none());
        doc.set("/Game 1/Mirian", 30_025.into()).unwrap();
        doc.set("/Game 1/Ability points", 9.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(memchr::memmem::find_iter(&out, &[&MIRIAN[..], &30_025u32.to_le_bytes()].concat()).count(), 2);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("gamedata.sav", &sample(), 30);
    }
}
