//! Pokémon Stadium and Pokémon Stadium 2 (N64) flash memory: the Pokémon kept in the games' own
//! boxes. Each box is a head, twenty records and a mark with a 16-bit sum of all bytes before
//! it; the first game keeps a second copy of its boxes. Emulators store every four bytes the
//! other way around, alone (.fla) or behind the other cartridge memories (.srm). The layout is
//! from PKHeX (GPL-3.0).

use super::fields::{Builder, Checksum, Choices, Kind};
use super::pokemon12::{decode_text, tables};
use crate::tree::TreeDoc;
use std::sync::OnceLock;

pub const KIND_1: &str = "Pokémon Stadium save";
pub const KIND_2: &str = "Pokémon Stadium 2 save";

/// An N64 core's file for all cartridge memories, and where the flash memory is in it.
const ALL: usize = 0x48800;
const ALL_FLASH: usize = 0x28800;
/// How much of the flash memory the shortest file holds.
const LEAST: usize = 0x1FF00;
const FLASH: usize = 0x20000;
const SLOTS: usize = 20;

struct Game {
    kind: &'static str,
    second: bool,
    boxes: usize,
    head: usize,
    record: usize,
    size: usize,
    mark: &'static [u8; 4],
}

const FIRST: Game = Game { kind: KIND_1, second: false, boxes: 12, head: 0x10, record: 0x37, size: 0x468, mark: b"POKE" };
const SECOND: Game = Game { kind: KIND_2, second: true, boxes: 14, head: 0x20, record: 60, size: 0x4D8, mark: b"P3v0" };
const COPY: usize = 0x10000;

impl Game {
    fn at(&self, i: usize) -> usize {
        match (self.second, i) {
            (false, _) => 0xC000 + i * self.size,
            (true, 0) => 0x5E00,
            (true, _) => 0x8000 + (i - 1) * self.size,
        }
    }

    fn sum(&self, d: &[u8], at: usize) -> [u8; 2] {
        d[at..at + self.size - 2].iter().fold(0u16, |n, b| n.wrapping_add(u16::from(*b))).to_be_bytes()
    }

    fn good(&self, d: &[u8], at: usize) -> bool {
        let end = at + self.size;
        d.get(at..end).is_some_and(|b| b[self.size - 6..self.size - 2] == self.mark[..]) && d[end - 2..end] == self.sum(d, at)
    }

    /// How many Pokémon are in a box.
    fn count(&self, d: &[u8], at: usize) -> usize {
        usize::from(d[at + if self.second { 1 } else { 0xF }]).min(SLOTS)
    }

    fn known(&self, d: &[u8]) -> bool {
        (0..self.boxes).all(|i| self.good(d, self.at(i)))
    }
}

fn turned(d: &[u8]) -> Vec<u8> {
    d.chunks(4).flat_map(|w| w.iter().rev().copied()).collect()
}

/// The flash memory in the order the games read it, and whether the file has it turned.
fn open(d: &[u8]) -> Option<(&'static Game, Vec<u8>, bool)> {
    let flash = match d.len() {
        ALL => &d[ALL_FLASH..],
        n if (LEAST..=FLASH).contains(&n) && n % 4 == 0 => d,
        _ => return None,
    };
    // Looked at in both orders without copying first: this runs for every file of the size.
    let marked = |g: &Game, turn: bool| {
        let at = g.at(0) + g.size - 6;
        (0..4).all(|i| flash.get(if turn { (at + i) ^ 3 } else { at + i }) == Some(&g.mark[i]))
    };
    [&FIRST, &SECOND].into_iter().flat_map(|g| [(g, true), (g, false)]).filter(|(g, turn)| marked(g, *turn)).find_map(|(g, turn)| {
        let plain = if turn { turned(flash) } else { flash.to_vec() };
        g.known(&plain).then_some((g, plain, turn))
    })
}

fn put(outer: &[u8], plain: &[u8]) -> Vec<u8> {
    let Some((_, was, turn)) = open(outer) else { return outer.to_vec() };
    if was == plain {
        return outer.to_vec();
    }
    let head = if outer.len() == ALL { ALL_FLASH } else { 0 };
    let mut out = outer[..head].to_vec();
    out.extend(if turn { turned(plain) } else { plain.to_vec() });
    out
}

fn seal(g: &Game, d: &mut [u8], was: &[u8]) {
    for at in (0..g.boxes).map(|i| g.at(i)) {
        let end = at + g.size;
        if d[at..end] == was[at..end] {
            continue;
        }
        let sum = g.sum(d, at);
        d[end - 2..end].copy_from_slice(&sum);
        if !g.second && was.get(at + COPY..end + COPY) == Some(&was[at..end]) {
            d.copy_within(at..end, at + COPY);
        }
    }
}

fn moves(second: bool) -> &'static Choices {
    static MOVES: [OnceLock<Choices>; 2] = [OnceLock::new(), OnceLock::new()];
    MOVES[usize::from(second)].get_or_init(|| {
        let known = if second { 252 } else { 166 };
        let names = tables().moves.iter().take(known).enumerate().skip(1).map(|(i, n)| (n.clone(), i as u64));
        Choices::new(&[("(none)".to_string(), 0)].into_iter().chain(names).collect::<Vec<_>>())
    })
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some_and(|(g, d, _)| (0..g.boxes).any(|i| g.count(&d, g.at(i)) > 0))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (g, plain, _) = open(d).ok_or(problem!(OtherFile, "not a Pokémon Stadium save"))?;
    let mut b = Builder::new(&plain);
    b.inside(d, put);
    b.big_endian = true;
    // Where a record keeps its moves, training and individual values, name and level.
    let (moves_at, trained, ivs, name, level) = if g.second { (2, 0xC, 0x16, 0x24, 0x1D) } else { (8, 0x11, 0x1B, 0x21, 3) };
    for i in 0..g.boxes {
        let start = g.at(i);
        for slot in 0..g.count(&plain, start) {
            let at = start + g.head + slot * g.record;
            let species = usize::from(plain[at]);
            let kind = if g.second { &tables().g2_names } else { &tables().g1_names }.get(species).filter(|n| !n.is_empty());
            let Some(kind) = kind.filter(|_| species > 0) else { continue };
            let nick = decode_text(&plain[at + name..at + name + 11], g.second).unwrap_or_default();
            let row = format!("Box {}, {}", i + 1, slot + 1);
            let p = |what: &'static str| ["Pokémon", row.as_str(), what];
            b.info(&p("Species"), kind.as_str());
            b.info(&p("Nickname"), nick.trim());
            b.info(&p("Level"), plain[at + level]);
            for (n, label) in ["Move 1", "Move 2", "Move 3", "Move 4"].into_iter().enumerate() {
                b.pick_from(&p(label), at + moves_at + n, Kind::U8, moves(g.second));
            }
            for (n, label) in ["EV HP", "EV Attack", "EV Defense", "EV Speed", "EV Special"].into_iter().enumerate() {
                b.ranged(&p(label), at + trained + 2 * n, Kind::U16, 0, 65_535);
            }
            for (label, byte, shift) in [("IV Attack", 0, 4), ("IV Defense", 0, 0), ("IV Speed", 1, 4), ("IV Special", 1, 0)] {
                b.bits(&p(label), at + ivs + byte, Kind::U8, shift, 4, 0, 0, 15);
            }
            if g.second {
                b.ranged(&p("Friendship"), at + 0x1C, Kind::U8, 0, 255);
            }
        }
    }
    b.big_endian = false;
    let fix = if g.second { |d: &mut Vec<u8>, was: &[u8]| seal(&SECOND, d, was) } else { |d: &mut Vec<u8>, was: &[u8]| seal(&FIRST, d, was) };
    Ok(b.finish(g.kind, Checksum::Against(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save with two Pokémon in its third box, in the order emulators keep it.
    fn sample(g: &Game) -> Vec<u8> {
        let mut d = vec![0; LEAST];
        for i in 0..g.boxes {
            let at = g.at(i);
            let end = at + g.size;
            if i == 2 {
                d[at + if g.second { 1 } else { 0xF }] = 2;
                for slot in 0..2 {
                    let r = at + g.head + slot * g.record;
                    d[r] = if g.second { 25 } else { 0x54 };
                    d[r + if g.second { 2 } else { 8 }] = 84;
                    d[r + if g.second { 0x24 } else { 0x21 }..][..3].copy_from_slice(&[0x80, 0x81, 0x50]);
                }
            }
            d[end - 6..end - 2].copy_from_slice(g.mark);
            let sum = g.sum(&d, at);
            d[end - 2..end].copy_from_slice(&sum);
            if !g.second {
                d.copy_within(at..end, at + COPY);
            }
        }
        turned(&d)
    }

    #[test]
    fn boxes_open_and_stay_right() {
        for g in [&FIRST, &SECOND] {
            let d = sample(g);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d, "{}", g.kind);
            let mon = &doc.view["Pokémon"]["Box 3, 2"];
            assert_eq!((&mon["Species"], &mon["Nickname"], &mon["Move 1"]), (&"Pikachu".into(), &"AB".into(), &"Thundershock".into()));
            doc.set("/Pokémon/Box 3, 2/Move 2", "Surf".into()).unwrap();
            doc.set("/Pokémon/Box 3, 1/IV Attack", 15.into()).unwrap();
            let new = doc.to_bytes().unwrap();
            let (_, plain, _) = open(&new).unwrap();
            assert_eq!(parse(&new).unwrap().view, doc.view);
            if !g.second {
                assert_eq!(plain[g.at(2)..g.at(3)], plain[g.at(2) + COPY..g.at(3) + COPY]);
            }
            // The same flash memory inside a core's one file.
            let mut all = vec![0; ALL];
            all[ALL_FLASH..][..d.len()].copy_from_slice(&d);
            assert_eq!(parse(&all).unwrap().kind_name, g.kind);
            crate::edit_fuzz::edits_hold("pokemon stadium", &d, 10);
        }
    }

    #[test]
    fn empty_and_damaged_files_are_refused() {
        assert!(!looks(&vec![0; LEAST]) && !looks(&vec![0xFF; ALL]));
        let mut d = sample(&FIRST);
        d[FIRST.at(4) + 9] ^= 1;
        assert!(!looks(&d));
    }
}
