//! More console games read with the text files of `layouts`, for saves that need a few lines of code:
//!
//! - Ninja Assault: the first word is every word from 8 on combined (XOR), the second one is that word
//!   folded to 16 bits and those to 8 again. The European save has 32 more bytes before the values.
//! - F-Zero: Maximum Velocity: three slots of 0x330 bytes behind the settings. Each starts with the sum
//!   of its words and how many of them aren't zero, and two words near the end add those up. Names
//!   and places follow RyudoSynbios/game-tools-collection (MIT; see THIRD_PARTY_NOTICES.md).
//! - Mario vs. Donkey Kong 2: saves go around 8 places of 0x500 bytes; the one with the highest number
//!   counts. Its first word is the sum of its 16-bit numbers.
//! - LostMagic: the file is kept twice, each with three slots that start with a CRC-16. The party holds a
//!   copy of its monsters and their items.
//! - Scooby-Doo! Night of 100 Frights: laid out like Battle for Bikini Bottom in `disc_games`.
//! - Futurama: a title, the length of a text at 0x40 and the text itself, a line for each value
//!   (`Lives=36`, `Ammo=0|500.000000`), with a CRC-16 in the last two bytes.

use super::bytes::{le16, le32, put16, put32};
use super::disc_games::{sponge_sum, tadg_open};
use super::fields::Checksum;
use super::layouts::{always, plain, Layout, Open};
use super::sums::{crc16_arc, crc16_ccitt};

pub const NINJA_ASSAULT: &str = "Ninja Assault save";
pub const F_ZERO_MV: &str = "F-Zero: Maximum Velocity save";
pub const FUTURAMA: &str = "Futurama save";
pub const MARIO_VS_DK_2: &str = "Mario vs. Donkey Kong 2: March of the Minis save";
pub const LOSTMAGIC: &str = "LostMagic save";
pub const SCOOBY_FRIGHTS: &str = "Scooby-Doo! Night of 100 Frights save";

macro_rules! layout {
    ($kind:ident, $file:literal, $open:expr, $put:expr, $used:expr, $sum:expr) => {
        Layout { kind: $kind, text: include_str!(concat!("layouts/", $file, ".txt")), open: $open, put: $put, used: $used, checksum: $sum, note: "" }
    };
}

pub const LAYOUTS: &[Layout] = &[
    layout!(NINJA_ASSAULT, "ninja_assault", |d| ninja_open(d, 0x278), None, always, Checksum::Custom(ninja_fix)),
    layout!(NINJA_ASSAULT, "ninja_assault_eu", |d| ninja_open(d, 0x298), None, always, Checksum::Custom(ninja_fix)),
    layout!(F_ZERO_MV, "f_zero_maximum_velocity", zero_open, None, |s| le32(s, 4) != 0, Checksum::Custom(zero_fix)),
    layout!(FUTURAMA, "futurama", futurama_open, Some(futurama_put), always, Checksum::None),
    layout!(MARIO_VS_DK_2, "mario_vs_donkey_kong_2", |d| plain(d, minis_newest(d)? as isize, false), None, always, Checksum::Against(minis_fix)),
    layout!(LOSTMAGIC, "lostmagic", magic_open, None, |s| s[8..].starts_with(MAGIC_MARK), Checksum::Against(magic_fix)),
    layout!(SCOOBY_FRIGHTS, "scooby_night_of_100_frights", |d| tadg_open(d, 0x66), None, always, Checksum::Custom(scooby_fix)),
];

fn words(d: &[u8]) -> impl Iterator<Item = u32> + '_ {
    d.chunks_exact(4).map(|w| le32(w, 0))
}

fn ninja_sums(d: &[u8]) -> [u32; 2] {
    let all = words(&d[8..]).fold(0, |a, w| a ^ w);
    let half = (all >> 16) ^ (all & 0xFFFF);
    [all, half | ((half >> 8 ^ half) & 0xFF) << 16]
}

fn ninja_open(d: &[u8], len: usize) -> Option<Open<'_>> {
    (d.len() == len && d[0x10..].starts_with(b"NINJA ASSAULT\0") && ninja_sums(d) == [le32(d, 0), le32(d, 4)]).then(|| plain(d, 0, false))?
}

fn ninja_fix(d: &mut Vec<u8>) {
    for (i, sum) in ninja_sums(d).into_iter().enumerate() {
        put32(d, 4 * i, sum);
    }
}

const ZERO_SETTINGS: usize = 0x4008;
const ZERO_SLOTS: usize = 0x48B8;
const ZERO_SLOT: usize = 0x330;
/// The settings, the three slots and a last part each start with their two sums.
const ZERO_PARTS: [usize; 5] = [ZERO_SETTINGS, ZERO_SLOTS, ZERO_SLOTS + ZERO_SLOT, ZERO_SLOTS + 2 * ZERO_SLOT, ZERO_SLOTS + 3 * ZERO_SLOT];
const ZERO_TOTALS: usize = 0x7658;

fn zero_sums(d: &[u8], slot: usize) -> [u32; 2] {
    let part = &d[slot + 8..slot + ZERO_SLOT - 8];
    [words(part).fold(0, u32::wrapping_add), words(part).filter(|w| *w != 0).count() as u32]
}

fn zero_totals(d: &[u8]) -> [u32; 2] {
    [0, 4].map(|k| ZERO_PARTS.iter().fold(0, |a: u32, p| a.wrapping_add(le32(d, p + k))))
}

fn zero_slots() -> impl Iterator<Item = usize> {
    (0..3).map(|i| ZERO_SLOTS + i * ZERO_SLOT)
}

fn zero_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = matches!(d.len(), 0x8000 | 0x1_0000)
        && d[4..8] == [0xE8, 0xB4, 0xA6, 0x19]
        && zero_slots().all(|s| zero_sums(d, s) == [le32(d, s), le32(d, s + 4)])
        && zero_totals(d) == [le32(d, ZERO_TOTALS), le32(d, ZERO_TOTALS + 4)];
    ok.then(|| plain(d, ZERO_SLOTS as isize, false))?
}

fn zero_fix(d: &mut Vec<u8>) {
    let write = |d: &mut Vec<u8>, at: usize, sums: [u32; 2]| {
        put32(d, at, sums[0]);
        put32(d, at + 4, sums[1]);
    };
    for s in zero_slots() {
        let sums = zero_sums(d, s);
        write(d, s, sums);
    }
    let totals = zero_totals(d);
    write(d, ZERO_TOTALS, totals);
}

const MINIS_PLACES: std::ops::Range<usize> = 0..8;
const MINIS_PLACE: usize = 0x500;

fn minis_sum(place: &[u8]) -> u32 {
    place[4..].chunks_exact(2).fold(0x431, |a: u32, w| a.wrapping_add(u32::from(le16(w, 0))))
}

/// Where the last save made is.
fn minis_newest(d: &[u8]) -> Option<usize> {
    let ok = d.len() == 0x4_0000 && d.starts_with(b"MUNCHKIN_SAVE_DATA\0");
    let places = MINIS_PLACES.filter(|_| ok).map(|i| 0x100 + i * MINIS_PLACE);
    places.filter(|at| le32(d, *at) == minis_sum(&d[*at..at + MINIS_PLACE])).max_by_key(|at| le32(d, at + 4))
}

fn minis_fix(d: &mut Vec<u8>, before: &[u8]) {
    if let Some(at) = minis_newest(before) {
        let sum = minis_sum(&d[at..at + MINIS_PLACE]);
        put32(d, at, sum);
    }
}

const MAGIC_COPY: usize = 0x1000;
const MAGIC_SLOTS: usize = 0x120;
const MAGIC_SLOT: usize = 0x2A0;
const MAGIC_MARK: &[u8] = b"YRTS";
const MAGIC_MONSTERS: usize = 0xE8;
const MAGIC_ITEMS: usize = 0x26E;
const MAGIC_PARTY: usize = 0xD4;

fn magic_sum(slot: &[u8]) -> u16 {
    crc16_ccitt(0, &slot[8..0x298]) ^ 0xF4A1
}

fn magic_slots(d: &[u8]) -> impl Iterator<Item = usize> + '_ {
    let all = (0..3).map(|i| MAGIC_SLOTS + i * MAGIC_SLOT);
    all.filter(|s| d.get(s + 8..s + MAGIC_SLOT).is_some_and(|x| x.starts_with(MAGIC_MARK)))
}

fn magic_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 2 * MAGIC_COPY && d.starts_with(b"TIAT") && d[0x44..].starts_with(b"J9MA") && magic_slots(d).all(|s| le16(d, s) == magic_sum(&d[s..s + MAGIC_SLOT]));
    ok.then(|| plain(d, MAGIC_SLOTS as isize, false))?
}

fn magic_fix(d: &mut Vec<u8>, before: &[u8]) {
    let slots: Vec<usize> = magic_slots(before).collect();
    for s in slots {
        if d[s..s + MAGIC_SLOT] == before[s..s + MAGIC_SLOT] {
            continue;
        }
        // Each of the three in the party: the monster and its level, the item and its level.
        for i in 0..3 {
            let party = s + MAGIC_PARTY + 4 * i;
            let at = |first: usize, len: usize, n: usize, owner: usize| (0..n).map(|k| s + first + k * len).find(|r| usize::from(d[r + owner]) == i + 1);
            let (monster, item) = (at(MAGIC_MONSTERS, 6, 64, 4), at(MAGIC_ITEMS, 3, 10, 2));
            if let Some(r) = monster {
                d.copy_within(r..r + 2, party);
            }
            if let Some(r) = item {
                d.copy_within(r..r + 2, party + 2);
            }
        }
        let sum = magic_sum(&d[s..s + MAGIC_SLOT]);
        put16(d, s, sum);
    }
    if before[..MAGIC_COPY] == before[MAGIC_COPY..] {
        d.copy_within(..MAGIC_COPY, MAGIC_COPY);
    }
}

fn scooby_fix(d: &mut Vec<u8>) {
    let sum = sponge_sum(d);
    put32(d, 12, sum);
}

const FUTURAMA_LEN: usize = 0x1000;
const FUTURAMA_TEXT: usize = 0x44;
/// What each line of the text starts with, in the order of the layout.
const FUTURAMA_LINES: [&str; 7] = ["Lives=", "Health=", "Ammo=0|", "Ammo=1|", "Ammo=2|", "Ammo=3|", "Ammo=4|"];

fn futurama_text(d: &[u8]) -> Option<&str> {
    if d.len() != FUTURAMA_LEN || !d[FUTURAMA_TEXT..].starts_with(b"Level=Level") || le16(d, FUTURAMA_LEN - 2) != crc16_arc(0xFFFF, &d[..FUTURAMA_LEN - 2]) {
        return None;
    }
    let text = d.get(FUTURAMA_TEXT..FUTURAMA_TEXT.checked_add(le32(d, FUTURAMA_TEXT - 4) as usize)?)?;
    std::str::from_utf8(text).ok()
}

/// The whole part of the number a line gives.
fn futurama_number(text: &str, line: &str) -> Option<u32> {
    let n = text.lines().find_map(|l| l.strip_prefix(line))?;
    n.split('.').next()?.parse().ok()
}

fn futurama_open(d: &[u8]) -> Option<Open<'_>> {
    let text = futurama_text(d)?;
    let mut out = vec![];
    for line in FUTURAMA_LINES {
        out.extend(futurama_number(text, line)?.to_le_bytes());
    }
    Some(Open { data: out.into(), base: 0, big_endian: false, without: &[] })
}

fn futurama_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(text) = futurama_text(outer) else { return vec![] };
    let mut new = String::new();
    for l in text.split_inclusive('\n') {
        // Only a number that changed is written again, so the fractions of the others stay.
        let changed = FUTURAMA_LINES.iter().zip(words(inner)).find(|(line, n)| l.starts_with(**line) && futurama_number(l, line) != Some(*n));
        match changed {
            Some((line, n)) => new += &format!("{line}{n}{}\n", if l.contains('.') { ".000000" } else { "" }),
            None => new += l,
        }
    }
    let end = FUTURAMA_TEXT + new.len();
    let mut out = outer.to_vec();
    if end > FUTURAMA_LEN - 2 {
        return vec![];
    }
    let old = FUTURAMA_TEXT + text.len();
    out[FUTURAMA_TEXT..old].fill(0);
    out[FUTURAMA_TEXT..end].copy_from_slice(new.as_bytes());
    put32(&mut out, FUTURAMA_TEXT - 4, new.len() as u32);
    let sum = crc16_arc(0xFFFF, &out[..FUTURAMA_LEN - 2]);
    put16(&mut out, FUTURAMA_LEN - 2, sum);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up saves, one per layout.
    fn sample(i: usize) -> Vec<u8> {
        let mut d;
        match i {
            0 | 1 => {
                d = vec![0; [0x278, 0x298][i]];
                d[0x10..0x1D].copy_from_slice(b"NINJA ASSAULT");
                ninja_fix(&mut d);
            }
            2 => {
                d = vec![0; 0x8000];
                d[4..8].copy_from_slice(&[0xE8, 0xB4, 0xA6, 0x19]);
                d[ZERO_SLOTS + ZERO_SLOT + 0x10] = 1;
                zero_fix(&mut d);
            }
            4 => {
                d = vec![0; 0x4_0000];
                d[..18].copy_from_slice(b"MUNCHKIN_SAVE_DATA");
                for (at, n) in [(0x100, 7), (0x600, 8)] {
                    put32(&mut d, at + 4, n);
                    let sum = minis_sum(&d[at..at + MINIS_PLACE]);
                    put32(&mut d, at, sum);
                }
            }
            5 => {
                d = vec![0; 2 * MAGIC_COPY];
                d[..4].copy_from_slice(b"TIAT");
                d[0x44..0x48].copy_from_slice(b"J9MA");
                let s = MAGIC_SLOTS + MAGIC_SLOT;
                d[s + 8..s + 12].copy_from_slice(MAGIC_MARK);
                d[s + MAGIC_MONSTERS..s + MAGIC_MONSTERS + 6].copy_from_slice(&[2, 33, 0, 0, 1, 0]);
                d[s + MAGIC_ITEMS..s + MAGIC_ITEMS + 3].copy_from_slice(&[4, 3, 1]);
                d[s + MAGIC_PARTY..s + MAGIC_PARTY + 4].copy_from_slice(&[2, 33, 4, 3]);
                let sum = magic_sum(&d[s..s + MAGIC_SLOT]);
                put16(&mut d, s, sum);
                d.copy_within(..MAGIC_COPY, MAGIC_COPY);
            }
            6 => {
                d = b"TADG\x01\0\0\0\0\0\0\0\0\0\0\0RDEL\0\x01\0\0\x66\0\0\0".to_vec();
                d.resize(28 + 0x100, 0);
                d.extend(b"RYLP\x48\x01\0\0\x48\x01\0\0\x07");
                d.resize(28 + 0x100 + 12 + 328, 0);
                let len = d.len() as u32;
                put32(&mut d, 8, len);
                scooby_fix(&mut d);
            }
            _ => {
                d = vec![0; FUTURAMA_LEN];
                let text = "Level=Level1-1\nHealth=55.500000\nAmmo=0|500.000000\nAmmo=1|0.000000\nAmmo=2|0.000000\nAmmo=3|0.000000\nAmmo=4|0.000000\nPower=1.000000\nLives=5\nAgeHours=0\n\0";
                put32(&mut d, FUTURAMA_TEXT - 4, text.len() as u32);
                d[FUTURAMA_TEXT..FUTURAMA_TEXT + text.len()].copy_from_slice(text.as_bytes());
                let sum = crc16_arc(0xFFFF, &d[..FUTURAMA_LEN - 2]);
                put16(&mut d, FUTURAMA_LEN - 2, sum);
            }
        }
        d
    }

    #[test]
    fn short_files_are_refused() {
        for head in [&b"TADG\x01\0\0\0\x14\0\0\0\0\0\0\0RDEL\0\0\0\0\0\0\0\0"[..], &[1; 32], &[0; 32]] {
            for n in 0..head.len() {
                assert!(LAYOUTS.iter().chain(crate::fmt::disc_games::LAYOUTS).all(|l| !l.looks(&head[..n])), "{n}");
            }
        }
    }

    #[test]
    fn every_layout_opens_edits_and_saves() {
        for (i, l) in LAYOUTS.iter().enumerate() {
            let d = sample(i);
            let doc = l.parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (l.kind, d.clone()));
            assert!(!l.looks(&vec![0; d.len()]) && !l.looks(&d[1..]), "{}", l.kind);
            crate::edit_fuzz::edits_hold(l.kind, &d, 30);
        }
    }

    #[test]
    fn a_lostmagic_party_follows_its_monsters() {
        let d = sample(5);
        let mut new = d.clone();
        let s = MAGIC_SLOTS + MAGIC_SLOT;
        new[s + MAGIC_MONSTERS + 1] = 50;
        new[s + MAGIC_ITEMS] = 7;
        magic_fix(&mut new, &d);
        assert_eq!(new[s + MAGIC_PARTY..s + MAGIC_PARTY + 4], [2, 50, 7, 3]);
        assert!(new[..MAGIC_COPY] == new[MAGIC_COPY..] && magic_open(&new).is_some());
    }

    #[test]
    fn a_futurama_number_keeps_the_others_as_they_were() {
        let d = sample(3);
        let mut inner = futurama_open(&d).unwrap().data.to_vec();
        put32(&mut inner, 0, 12);
        put32(&mut inner, 12, 7);
        let new = futurama_put(&d, &inner);
        let text = futurama_text(&new).unwrap();
        assert!(text.contains("Lives=12\n") && text.contains("Health=55.500000\n") && text.contains("Ammo=1|7.000000\n") && text.ends_with("AgeHours=0\n\0"));
    }
}
