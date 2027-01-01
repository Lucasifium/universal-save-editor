//! Mega Man Battle Network 2, 3 and 4 (Game Boy Advance) emulator saves: one save with a byte sum
//! that starts from a number of its own in each version. The fourth game also scrambles the whole
//! save with one byte, moves its second half by an amount that is saved, and keeps a disguised copy
//! of the money.
//!
//! Field positions, chip names and codes follow MMBNSaveEditor (facts only; see
//! THIRD_PARTY_NOTICES.md).

use super::bytes::{le16, le32, put16, put32};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::LazyLock;

struct Chip {
    game: u8,
    id: usize,
    name: &'static str,
    codes: &'static str,
}

/// Every chip that can be in the pack: game, number, name and the codes it comes in.
static CHIPS: LazyLock<Vec<Chip>> = LazyLock::new(|| {
    let text: &'static str = crate::packed_text!("fmt/data/mmbn.tsv");
    text.lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            Some(Chip { game: c.next()?.parse().ok()?, id: c.next()?.parse().ok()?, name: c.next()?, codes: c.next()? })
        })
        .collect()
});

struct Game {
    number: u8,
    kind: &'static str,
    title: &'static [u8],
    title_at: usize,
    sum_at: usize,
    /// Where the part under the sum ends.
    end: usize,
    hp: (usize, Option<usize>),
    max_hp: (usize, Option<usize>),
    zenny: usize,
    frags: Option<usize>,
    memory: Option<usize>,
    subchips: usize,
    /// One bit a chip, the highest first.
    library: usize,
    pack: usize,
    /// Bytes a chip takes in the pack: a quantity for each code, then a place in the pack for each.
    chip: usize,
    codes: usize,
    /// Where the next free place in the pack is kept.
    next: usize,
}

const GAMES: [Game; 3] = [
    Game {
        number: 2,
        kind: "Mega Man Battle Network 2 save",
        title: b"ROCKMANEXE2",
        title_at: 0x1198,
        sum_at: 0x114C,
        end: 0x3A78,
        hp: (0x1130, Some(0xDE0)),
        max_hp: (0x1132, Some(0xDE2)),
        zenny: 0xE34,
        frags: None,
        memory: Some(0xDD7),
        subchips: 0xEF0,
        library: 0x60,
        pack: 0x11B0,
        chip: 0x12,
        codes: 6,
        next: 0x3A40,
    },
    Game {
        number: 3,
        kind: "Mega Man Battle Network 3 save",
        title: b"ROCKMANEXE3",
        title_at: 0x1E00,
        sum_at: 0x1DD8,
        end: 0x57B0,
        hp: (0x18A0, Some(0x1DC4)),
        max_hp: (0x18A2, None),
        zenny: 0x18F4,
        frags: Some(0x18F8),
        memory: Some(0x1897),
        subchips: 0x1A30,
        library: 0x330,
        pack: 0x1F60,
        chip: 0x12,
        codes: 6,
        next: 0x5760,
    },
    Game {
        number: 4,
        kind: "Mega Man Battle Network 4 save",
        title: b"ROCKMANEXE4",
        title_at: 0x2208,
        sum_at: 0x21E8,
        end: 0x73D2,
        hp: (0x2150, None),
        max_hp: (0x2152, None),
        zenny: 0x21A4,
        frags: Some(0x21A8),
        memory: None,
        subchips: 0x3698,
        library: 0x2520,
        pack: 0x26E4,
        chip: 0x0C,
        codes: 4,
        next: 0x73D0,
    },
];

/// What the byte sum starts from: Red Sun and White first, Blue Moon and Blue second.
const STARTS: [u32; 2] = [0x16, 0x22];
const SUBCHIPS: [&str; 6] = ["MiniEnrg", "FullEnrg", "SneakRun", "Untrap", "LocEnemy", "Unlocker"];

// The fourth game only.
const KEY: usize = 0x1554;
const SHIFT: usize = 0x1550;
/// The value, the number it is mixed with and the mixed copy.
const COPIES: [(usize, usize, usize); 2] = [(0x21A4, 0x180, 0x5D04), (0x21A8, 0x1E94, 0x5D0C)];
/// Library ticks are checked against bytes mixed from these.
const LIBRARY_SOURCE: usize = 0x670;
const LIBRARY_CHECK: usize = 0x58FC;

fn unscramble(d: &[u8]) -> Vec<u8> {
    let key = d[KEY];
    d.iter().enumerate().map(|(i, b)| if (KEY..KEY + 4).contains(&i) { *b } else { b ^ key }).collect()
}

fn put_back(_: &[u8], inner: &[u8]) -> Vec<u8> {
    unscramble(inner)
}

impl Game {
    /// How far the second half of the save is moved.
    fn shift(&self, d: &[u8]) -> usize {
        if self.number == 4 { usize::from(le16(d, SHIFT)) } else { 0 }
    }

    fn sum(&self, d: &[u8], at: usize) -> u32 {
        d[..self.end].iter().enumerate().filter(|(i, _)| !(at..at + 4).contains(i)).map(|(_, b)| u32::from(*b)).sum()
    }

    /// The number the sum of this save starts from, when the save is whole.
    fn start(&self, d: &[u8]) -> Option<u32> {
        let shift = self.shift(d);
        if shift > 0x400 || !d.get(self.title_at + shift..)?.starts_with(self.title) {
            return None;
        }
        let at = self.sum_at + shift;
        let start = le32(d, at).wrapping_sub(self.sum(d, at));
        STARTS.contains(&start).then_some(start)
    }

    fn of(d: &[u8]) -> Option<(&'static Game, Vec<u8>)> {
        GAMES.iter().filter(|g| d.len() >= g.end && d.len() % 0x100 == 0).find_map(|g| {
            let x = if g.number == 4 { unscramble(d) } else { d.to_vec() };
            g.start(&x).map(|_| (g, x))
        })
    }

    /// Every chip of the game, where its record starts, and its codes with their places.
    fn chips(&self, shift: usize) -> impl Iterator<Item = (&'static Chip, usize)> + '_ {
        CHIPS.iter().filter(|c| c.game == self.number).map(move |c| (c, self.pack + shift + c.id * self.chip))
    }

    /// Gives chips that were not in the pack a place in it and a tick in the library, and sums the
    /// save up again.
    fn finish(&self, d: &mut [u8], old: &[u8]) {
        let Some(start) = self.start(old) else { return };
        let shift = self.shift(old);
        let place = |d: &[u8], at: usize, i: usize| le16(d, at + self.chip - 2 * self.codes + 2 * i);
        let held: Vec<(usize, usize)> = self.chips(shift).flat_map(|(c, at)| (0..c.codes.len()).map(move |i| (at, i))).collect();
        let mut next = held.iter().filter(|(at, i)| old[at + i] > 0).map(|&(at, i)| place(old, at, i)).filter(|p| *p > 0).min().map_or(0x7FFF, |p| p - 1);
        let kept = le16(old, self.next) == next;
        for (chip, at) in self.chips(shift) {
            for i in 0..chip.codes.len() {
                if old[at + i] > 0 || d[at + i] == 0 {
                    continue;
                }
                put16(d, at + self.chip - 2 * self.codes + 2 * i, next);
                next = next.saturating_sub(1).max(1);
                d[self.library + shift + chip.id / 8] |= 0x80 >> (chip.id % 8);
                if self.number == 4 {
                    d[LIBRARY_CHECK + shift + chip.id] = d[LIBRARY_SOURCE + chip.id] ^ if start == STARTS[0] { 0x47 } else { 0x64 };
                }
            }
        }
        if kept {
            put16(d, self.next, next);
        }
        if self.number == 4 {
            for (value, mix, copy) in COPIES {
                let mixed = le32(d, value + shift) ^ le32(d, mix);
                put32(d, copy + shift, mixed);
            }
        }
        let at = self.sum_at + shift;
        let sum = self.sum(d, at).wrapping_add(start);
        put32(d, at, sum);
    }
}

pub fn looks(d: &[u8]) -> bool {
    Game::of(d).is_some()
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let (g, x) = Game::of(file).ok_or(problem!(OtherFile, "not a Mega Man Battle Network save"))?;
    let shift = g.shift(&x);
    let mut b = Builder::new(&x);
    for (name, (at, copy)) in [("HP", g.hp), ("Max HP", g.max_hp)] {
        b.ranged(&["Status", name], at + shift, Kind::U16, 1, 9999);
        if let Some(copy) = copy {
            b.mirror(&["Status", name], copy);
        }
    }
    b.ranged(&["Status", "Zenny"], g.zenny + shift, Kind::U32, 0, 999_999);
    if let Some(at) = g.frags {
        b.ranged(&["Status", "Bug Frags"], at + shift, Kind::U32, 0, 9999);
    }
    if let Some(at) = g.memory {
        b.ranged(&["Status", "Regular Memory"], at, Kind::U8, 4, 50);
    }
    for (i, name) in SUBCHIPS.iter().enumerate() {
        b.ranged(&["Subchips", name], g.subchips + shift + i, Kind::U8, 0, 8);
    }
    for (chip, at) in g.chips(shift) {
        for (i, code) in chip.codes.char_indices().filter(|(_, c)| *c != '-') {
            b.ranged(&["Battle Chips", &format!("{} {code}", chip.name)], at + i, Kind::U8, 0, 99);
        }
    }
    if g.number == 4 {
        b.inside(file, put_back);
    }
    let finish: fn(&mut Vec<u8>, &[u8]) = match g.number {
        2 => |d, old| GAMES[0].finish(d, old),
        3 => |d, old| GAMES[1].finish(d, old),
        _ => |d, old| GAMES[2].finish(d, old),
    };
    Ok(b.finish(g.kind, Checksum::Against(finish)).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample(g: &Game, shift: usize, start: u32) -> Vec<u8> {
        let mut x = vec![0u8; 0x8000];
        if g.number == 4 {
            x[SHIFT..SHIFT + 2].copy_from_slice(&(shift as u16).to_le_bytes());
            x[KEY] = 0x5A;
            put32(&mut x, 0x180, 0x1234_5678);
            put32(&mut x, 0x5D04 + shift, 0x1234_5678 ^ 500);
        }
        x[g.title_at + shift..][..g.title.len()].copy_from_slice(g.title);
        put16(&mut x, g.hp.0 + shift, 100);
        put16(&mut x, g.max_hp.0 + shift, 120);
        put32(&mut x, g.zenny + shift, 500);
        if let Some(at) = g.memory {
            x[at] = 4;
        }
        x[g.pack + shift + g.chip] = 3;
        put16(&mut x, g.pack + shift + 2 * g.chip - 2 * g.codes, 0x7FFF);
        put16(&mut x, g.next, 0x7FFE);
        let sum = g.sum(&x, g.sum_at + shift) + start;
        put32(&mut x, g.sum_at + shift, sum);
        if g.number == 4 { unscramble(&x) } else { x }
    }

    #[test]
    fn money_and_chips_can_be_changed() {
        for (g, shift, start) in [(&GAMES[0], 0, 0x16), (&GAMES[1], 0, 0x22), (&GAMES[2], 0xB0, 0x22), (&GAMES[2], 0x1A0, 0x16)] {
            let d = sample(g, shift, start);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, g.kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Battle Chips"]["Cannon A"], 3);
            *doc.view.pointer_mut("/Status/Zenny").unwrap() = json!(70_000);
            *doc.view.pointer_mut("/Battle Chips/Cannon B").unwrap() = json!(9);
            let out = doc.to_bytes().unwrap();
            let (_, x) = Game::of(&out).unwrap();
            assert_eq!(le32(&x, g.zenny + shift), 70_000);
            assert_eq!(le16(&x, g.pack + shift + 2 * g.chip - 2 * g.codes + 2), 0x7FFE);
            assert_eq!(le16(&x, g.next), 0x7FFD);
            assert_eq!(x[g.library + shift] & 0x40, 0x40);
            if g.number == 4 {
                assert_eq!(le32(&x, 0x5D04 + shift), 0x1234_5678 ^ 70_000);
            }
            assert_eq!(parse(&out).unwrap().view["Battle Chips"]["Cannon B"], 9);
            *doc.view.pointer_mut("/Status/Zenny").unwrap() = json!(1_000_000);
            assert!(doc.to_bytes().is_err());
        }
    }

    #[test]
    fn a_cut_or_broken_save_is_refused() {
        for g in &GAMES {
            let d = sample(g, 0, 0x16);
            assert!(!looks(&d[..g.end - 1]) && !looks(&d[..0x100]));
            let mut bad = d.clone();
            bad[0x200] ^= 1;
            assert!(!looks(&bad));
        }
    }
}
