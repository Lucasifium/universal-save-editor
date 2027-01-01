//! Ogre Battle 64 (Nintendo 64) SRAM saves (`.sra`, 32 KiB, or an emulator's combined `.srm`;
//! the words may be swapped as Project64 writes them).
//!
//! Two games of 0x1850 bytes from 0x10. A game starts with a check (its bytes added up, and its
//! set bits counted, each with the game's own place added), the text "QuestOG3", a preview for
//! the menu and then one long row of bits, the highest first, where every value takes only as
//! many bits as it needs: 100 people of 301 bits, the army, the money and the spare equipment.
//!
//! What the values of a person mean, and the names of classes and equipment, are from
//! LordlyCaliber (MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::{be32, bits_at, le32, put_bits_at};
use super::fields::{open_to, unique, Builder, Checksum, Choices, Kind, OPEN};
use super::n64data::{sram, sram_put};
use crate::tree::TreeDoc;
use std::sync::LazyLock;

pub const KIND: &str = "Ogre Battle 64 save";

const SLOT: usize = 0x1850;
const SLOTS: [usize; 2] = [0x10, 0x10 + SLOT];
/// Where the row of bits starts in a game.
const ROW: usize = 0x2a;
const PERSON: usize = 301;
const PEOPLE: usize = 100;
const GOTH: usize = 43132;
const STOCK: usize = 44601;
const STOCK_ROOM: usize = 278;

/// The names of the classes by number, and of the equipment from number 1.
static NAMES: LazyLock<[Vec<&str>; 2]> = LazyLock::new(|| {
    let (classes, equipment) = include_str!("data/ogre_battle64.txt").split_once("\n\n").unwrap_or_default();
    [classes.lines().collect(), equipment.lines().collect()]
});
const ELEMENTS: [&str; 5] = ["Physical", "Wind", "Flame", "Earth", "Water"];

/// The numbers of a person: the name, the first bit, how many bits, the lowest and the highest.
const STATS: [(&str, usize, usize, i64, i64); 13] = [
    ("Level", 120, 7, 1, 99),
    ("Experience", 280, 7, 0, 99),
    ("HP", 140, 10, 0, 999),
    ("Max HP", 130, 10, 1, 999),
    ("Alignment", 153, 7, 0, 100),
    ("Strength", 160, 10, 0, 999),
    ("Vitality", 170, 10, 0, 999),
    ("Intelligence", 180, 10, 0, 999),
    ("Mentality", 190, 10, 0, 999),
    ("Agility", 200, 10, 0, 999),
    ("Dexterity", 210, 10, 0, 999),
    ("Luck", 220, 7, 0, 100),
    ("Element", 150, 3, 0, 4),
];

fn check(game: &[u8], at: usize) -> [u8; 4] {
    let (mut sum, mut bits) = (at as u32, at as u32);
    for b in &game[12..] {
        sum += u32::from(*b);
        bits += b.count_ones();
    }
    ((sum & 0xffff) << 16 | bits & 0xffff).to_be_bytes()
}

fn used(d: &[u8], at: usize) -> bool {
    let game = &d[at..at + SLOT];
    game[4..12] == *b"QuestOG3" && be32(game, 12) != 0 && game[12] != 0xff && game[..4] == check(game, at)
}

fn valid(d: &[u8]) -> bool {
    SLOTS.iter().any(|at| used(d, *at))
}

pub fn looks(d: &[u8]) -> bool {
    sram(d, valid).is_some()
}

fn open(save: &[u8]) -> Option<Vec<u8>> {
    sram(save, valid).map(|s| s.1)
}

fn text(row: &[u8], at: usize, room: usize, plus: u8) -> String {
    (0..room).map(|i| bits_at(row, at + i * 8, 8) as u8).take_while(|c| *c != 0 && *c != 255).map(|c| char::from(c.wrapping_sub(plus))).collect()
}

/// The people of the army by number. The first one is only the game's pattern for a new one.
fn people(row: &[u8]) -> Vec<usize> {
    (1..PEOPLE).filter(|i| bits_at(row, i * PERSON + 104, 8) != 0).collect()
}

/// The spare equipment: how often it is there, by number.
fn stock(row: &[u8]) -> Vec<(usize, usize)> {
    (0..STOCK_ROOM).map(|i| STOCK + i * 16).map(|at| (at, bits_at(row, at, 9) as usize)).take_while(|x| x.1 != 0).collect()
}

/// The first bit and the number of bits of every value shown.
fn shown(row: &[u8]) -> Vec<(usize, usize)> {
    let mut out: Vec<_> = people(row).iter().flat_map(|i| STATS.map(|s| (i * PERSON + s.1, s.2))).collect();
    out.push((GOTH, 31));
    out.extend(stock(row).iter().map(|x| (x.0 + 9, 7)));
    out
}

fn put_back(outer: &[u8], new: &[u8]) -> Vec<u8> {
    let Some(mut d) = open(outer) else { return vec![] };
    let mut new = new.chunks_exact(4).map(|n| le32(n, 0));
    for at in SLOTS.into_iter().filter(|at| used(&d, *at)).collect::<Vec<_>>() {
        for (bit, width) in shown(&d[at + ROW..at + SLOT]) {
            put_bits_at(&mut d[at + ROW..at + SLOT], bit, width, new.next().unwrap_or_default());
        }
        let sum = check(&d[at..at + SLOT], at);
        d[at..at + 4].copy_from_slice(&sum);
    }
    sram_put(outer, &d, valid)
}

pub fn parse(save: &[u8]) -> Result<TreeDoc, String> {
    let d = open(save).ok_or(problem!(OtherFile, "not an Ogre Battle 64 save"))?;
    let games: Vec<usize> = SLOTS.into_iter().filter(|at| used(&d, *at)).collect();
    let inner: Vec<u8> = games
        .iter()
        .map(|at| &d[at + ROW..at + SLOT])
        .flat_map(|row| shown(row).into_iter().flat_map(|(at, width)| bits_at(row, at, width).to_le_bytes()).collect::<Vec<_>>())
        .collect();
    let mut b = Builder::new(&inner);
    b.inside(save, put_back);
    let elements = Choices::new(&ELEMENTS.iter().zip(0..).map(|(n, i)| (n.to_string(), i)).collect::<Vec<_>>());
    let [classes, equipment] = &*NAMES;
    let mut at = 0;
    let used_slots = games.len();
    for game in games {
        let row = &d[game + ROW..game + SLOT];
        let slot = format!("Slot {}", game / SLOT + 1);
        let slot = slot.as_str();
        for i in people(row) {
            let bit = i * PERSON;
            let n = i.to_string();
            let class = bits_at(row, bit + 104, 8) as usize;
            b.info(&[slot, "Characters", &n, "Name"], text(row, bit, 13, 16));
            b.info(&[slot, "Characters", &n, "Class"], classes.get(class).copied().unwrap_or("-"));
            for (stat, _, _, lo, hi) in STATS {
                let path = [slot, "Characters", &n, stat];
                if stat == "Element" {
                    b.pick_from(&path, at, Kind::U32, &elements);
                } else {
                    b.ranged(&path, at, Kind::U32, lo, hi);
                }
                at += 4;
            }
        }
        b.ranged(&[slot, "Goth"], at, Kind::U32, 0, OPEN);
        at += 4;
        let mut seen = vec![];
        for (_, item) in stock(row) {
            let name = unique(&mut seen, &equipment.get(item - 1).map_or(format!("Item {item}"), |n| n.to_string()));
            b.ranged(&[slot, "Spare equipment", &name], at, Kind::U32, 0, open_to(127));
            at += 4;
        }
    }
    b.info(&["Info", "Used slots"], used_slots);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up game with two people and three kinds of spare equipment.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut d = vec![0xff; 0x8000];
    let at = SLOTS[0];
    d[at..at + SLOT].fill(0);
    d[at + 4..at + 12].copy_from_slice(b"QuestOG3");
    d[at + 15] = 1;
    let row = &mut d[at + ROW..at + SLOT];
    for (i, class) in [(1, 1), (7, 2)] {
        for (k, c) in b"Player\xef".iter().enumerate() {
            put_bits_at(row, i * PERSON + k * 8, 8, u32::from(c + 16));
        }
        put_bits_at(row, i * PERSON + 104, 8, class);
        for (_, bit, width, lo, _) in STATS {
            put_bits_at(row, i * PERSON + bit, width, lo as u32);
        }
    }
    put_bits_at(row, GOTH, 31, 4000);
    for (i, item) in [1, 30, 277].into_iter().enumerate() {
        put_bits_at(row, STOCK + i * 16, 9, item);
        put_bits_at(row, STOCK + i * 16 + 9, 7, 2);
    }
    let sum = check(&d[at..at + SLOT], at);
    d[at..at + 4].copy_from_slice(&sum);
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::n64data::swap32;

    #[test]
    fn an_edit_moves_no_other_bit() {
        for swapped in [false, true] {
            let d = if swapped { swap32(&sample()) } else { sample() };
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Slot 1"]["Characters"]["7"]["Name"], "Player");
            for (path, v) in [
                ("/Slot 1/Characters/7/Level", 99.into()),
                ("/Slot 1/Characters/7/Element", "Water".into()),
                ("/Slot 1/Goth", 0.into()),
                ("/Slot 1/Spare equipment/Short Sword", 0.into()),
            ] {
                doc.set(path, v).unwrap();
            }
            let new = doc.to_bytes().unwrap();
            let on = |d: &[u8]| d[SLOTS[0] + 12..].iter().map(|x| x.count_ones()).sum::<u32>();
            if !swapped {
                assert_eq!(on(&new), on(&d) + 3 + 1 - 4000u32.count_ones() - 1);
            }
            let again = parse(&new).unwrap();
            assert_eq!(again.view["Slot 1"]["Characters"]["7"]["Level"], 99);
            assert_eq!(again.view["Slot 1"]["Characters"]["1"]["Level"], 1);
        }
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Ogre Battle 64", &sample(), 40);
    }
}
