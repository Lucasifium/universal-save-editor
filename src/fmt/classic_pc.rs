//! Older PC games whose saves are plain tables of values, read with the text files of `layouts`:
//!
//! - Star Wars: X-Wing pilots (`*.PLT`), no checksum.
//! - Monster Bash (`SAVE?.MB?`), a checksum of seven times the sum of the bytes.
//! - Warcraft: Orcs & Humans (`SAVE*.SAV`): gold and lumber are lists of five players, the person
//!   at the keyboard first. No checksum.
//! - Frontier: Elite II on the Atari ST and Amiga, and the PC ports of that version: runs of zeros
//!   are packed, then every word is hidden with a key made from the words before it. Packing,
//!   key and offsets follow gbin/fe2 (GPL-3.0; see THIRD_PARTY_NOTICES.md).
//! - Tyrian (`TYRIAN.SAV`): every byte is hidden with a short key and the byte before it, with
//!   four check bytes. Layout from OpenTyrian (GPL-2.0-or-later; see THIRD_PARTY_NOTICES.md).
//! - Stonekeep (`GAMEINFO.SAV`): Drake's attributes, hit points and skills. No checksum.

use std::borrow::Cow;

use super::bytes::{le16, le32};
use super::fields::Checksum;
use super::layouts::{always, plain, Layout, Open};
use crate::i18n::tx;

pub const X_WING: &str = "Star Wars: X-Wing pilot";
pub const MONSTER_BASH: &str = "Monster Bash save";
pub const WARCRAFT: &str = "Warcraft save";
pub const FRONTIER: &str = "Frontier: Elite II save";
pub const TYRIAN: &str = "Tyrian saves";
pub const STONEKEEP: &str = "Stonekeep save";

pub(super) const CLOSE: &str = tx("Close the game first.");

pub const LAYOUTS: &[Layout] = &[
    Layout { kind: X_WING, text: include_str!("layouts/x_wing.txt"), open: x_wing_open, put: None, used: always, checksum: Checksum::None, note: CLOSE },
    Layout { kind: MONSTER_BASH, text: include_str!("layouts/monster_bash.txt"), open: bash_open, put: None, used: always, checksum: Checksum::Custom(bash_fix), note: CLOSE },
    Layout { kind: WARCRAFT, text: include_str!("layouts/warcraft.txt"), open: warcraft_open, put: None, used: always, checksum: Checksum::None, note: CLOSE },
    Layout { kind: FRONTIER, text: include_str!("layouts/frontier.txt"), open: frontier_open, put: Some(frontier_put), used: always, checksum: Checksum::None, note: CLOSE },
    Layout { kind: TYRIAN, text: include_str!("layouts/tyrian.txt"), open: tyrian_open, put: Some(tyrian_put), used: |s| le16(s, 2) != 0, checksum: Checksum::None, note: CLOSE },
    Layout { kind: STONEKEEP, text: include_str!("layouts/stonekeep.txt"), open: stonekeep_open, put: None, used: always, checksum: Checksum::None, note: CLOSE },
];

/// A pilot file has no mark of its own, so every value with few choices is checked.
fn x_wing_open(d: &[u8]) -> Option<Open<'_>> {
    let small = |at: usize, n: usize, most: u8| d[at..at + n].iter().all(|b| *b <= most);
    let ok = d.len() == 1706
        && d[0] == 0
        && small(2, 1, 2)
        && small(3, 1, 5)
        && small(0xA, 3, 1)
        && small(0x86, 4, 8)
        && (0..3).all(|i| small(0x220 + 16 * i, 6, 1))
        && small(0x2E0, 3, 1)
        && small(0x2F0, 3, 13)
        && d[0x280..0x2F0].iter().any(|b| *b != 0);
    ok.then(|| plain(d, 0, false))?
}

fn bash_sum(d: &[u8]) -> u32 {
    (7 * d[..10].iter().map(|b| i32::from(*b as i8)).sum::<i32>()) as u32
}

fn bash_open(d: &[u8]) -> Option<Open<'_>> {
    (d.len() == 14 && le16(d, 0) != 0 && bash_sum(d) == le32(d, 10)).then(|| plain(d, 0, false))?
}

fn bash_fix(d: &mut Vec<u8>) {
    let sum = bash_sum(d).to_le_bytes();
    d[10..14].copy_from_slice(&sum);
}

fn warcraft_open(d: &[u8]) -> Option<Open<'_>> {
    (d.len() == 68_122 && d[0x28..].starts_with(b"War1C\0")).then(|| plain(d, 0, false))?
}

/// Three attributes, hit points and ten skills, each followed by the uses that raise it.
fn stonekeep_open(d: &[u8]) -> Option<Open<'_>> {
    let few = |at: usize| (1..=99).contains(&le16(d, at));
    let ok = d.len() > 20_000 && d.starts_with(b"\x01\x001.0") && (0..3).all(|i| few(0x130 + 12 * i)) && (0..10).all(|i| le16(d, 0x158 + 6 * i) <= 99) && le16(d, 0x156) > 0;
    ok.then(|| plain(d, 0, false))?
}

/// The save in two packed parts with bytes kept as they are in between.
const FRONTIER_FIRST: usize = 0x80ED;
const FRONTIER_KEPT: usize = 0x20C;
const FRONTIER_SECOND: usize = 0x3661;
const FRONTIER_KEY: u32 = 0x1235_0FD4;
/// The number of the player's own ship plus one, and the ships: a kind byte each, then records.
const OWN_SHIP: usize = 0x838C;
const SHIPS: usize = 0x73;
const SHIP: usize = 0x11E;
const FIRST_SHIP: usize = 0x72;

/// Hides or shows `d`, and the key left at the end.
fn frontier_mask(d: &[u8], hide: bool) -> (Vec<u8>, u32) {
    let mut key = FRONTIER_KEY;
    let mut out = Vec::with_capacity(d.len());
    for w in d.chunks_exact(2) {
        let w = u16::from_be_bytes([w[0], w[1]]);
        let x = w ^ key as u16;
        out.extend(x.to_be_bytes());
        let plain = if hide { w } else { x };
        key = key.wrapping_add(plain as i16 as u32).rotate_left(1);
    }
    (out, key)
}

/// Unpacks from `at` until `size` bytes are there; a zero is followed by how many more there are.
fn frontier_unpack(d: &[u8], at: &mut usize, out: &mut Vec<u8>, size: usize) -> Option<()> {
    let end = out.len() + size;
    while out.len() < end {
        let b = *d.get(*at)?;
        *at += 1;
        out.push(b);
        if b == 0 {
            out.resize(out.len() + usize::from(*d.get(*at)?), 0);
            *at += 1;
        }
    }
    Some(())
}

fn frontier_pack(d: &[u8], out: &mut Vec<u8>, size: usize) {
    let mut i = 0;
    while i < size {
        let b = d[i];
        i += 1;
        out.push(b);
        if b == 0 {
            let mut n = 0;
            while n < 255 && d.get(i) == Some(&0) {
                i += 1;
                // The game looks two bytes past the end.
                if i == size + 2 {
                    break;
                }
                n += 1;
            }
            out.push(n);
        }
    }
}

/// The save read out, and the odd byte some files have at the end.
fn frontier_take(d: &[u8]) -> Option<(Vec<u8>, Option<u8>)> {
    let end = d.len().checked_sub(4)?;
    if !d.starts_with(&[0, 0x11]) || d.len() % 2 != 0 || !(1000..100_000).contains(&d.len()) {
        return None;
    }
    let (body, key) = frontier_mask(&d[2..end], false);
    if key.to_be_bytes() != d[end..] {
        return None;
    }
    let (mut out, mut at) = (vec![], 0);
    frontier_unpack(&body, &mut at, &mut out, FRONTIER_FIRST)?;
    // A run of zeros at its end takes in the next byte.
    if out.len() != FRONTIER_FIRST + 1 {
        return None;
    }
    out.extend(body.get(at..at + FRONTIER_KEPT)?);
    at += FRONTIER_KEPT;
    frontier_unpack(&body, &mut at, &mut out, FRONTIER_SECOND)?;
    (body.len() - at <= 1).then(|| (out, body.get(at).copied()))
}

fn frontier_open(d: &[u8]) -> Option<Open<'_>> {
    let (data, _) = frontier_take(d)?;
    let ship = usize::from(*data.get(OWN_SHIP)?).checked_sub(1).filter(|n| *n < SHIPS)?;
    let base = (FIRST_SHIP + SHIP * ship) as isize;
    Some(Open { data: Cow::Owned(data), base, big_endian: true, without: &[] })
}

fn frontier_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some((old, spare)) = frontier_take(outer) else { return outer.to_vec() };
    if old == inner {
        return outer.to_vec();
    }
    let mut body = vec![];
    frontier_pack(inner, &mut body, FRONTIER_FIRST);
    let second = FRONTIER_FIRST + 1 + FRONTIER_KEPT;
    body.extend(&inner[FRONTIER_FIRST + 1..second]);
    frontier_pack(&inner[second..], &mut body, FRONTIER_SECOND);
    if body.len() % 2 != 0 {
        body.push(spare.unwrap_or(0));
    }
    let (hidden, key) = frontier_mask(&body, true);
    [&[0, 0x11][..], &hidden, &key.to_be_bytes()].concat()
}

const TYRIAN_KEY: [u8; 10] = [15, 50, 89, 240, 147, 34, 86, 9, 32, 208];
/// 22 saves and the items of the ship editor; four check bytes follow. Tyrian 2000 keeps its
/// high scores behind them.
const TYRIAN_LEN: usize = 22 * 0x6D + 100;

fn tyrian_checks(d: &[u8]) -> [u8; 4] {
    d.iter().fold([0, 0, 1, 0], |[a, b, c, x], v| [a.wrapping_add(*v), b.wrapping_sub(*v), c.wrapping_mul(*v).wrapping_add(1), x ^ v])
}

fn tyrian_open(d: &[u8]) -> Option<Open<'_>> {
    let hidden = d.get(..TYRIAN_LEN + 4)?;
    if d.len() > 10_000 {
        return None;
    }
    let data: Vec<u8> = (0..TYRIAN_LEN).map(|i| hidden[i] ^ TYRIAN_KEY[(i + 1) % 10] ^ if i > 0 { hidden[i - 1] } else { 0 }).collect();
    let ok = tyrian_checks(&data) == hidden[TYRIAN_LEN..] && data.chunks_exact(0x6D).any(|s| le16(s, 2) != 0);
    ok.then_some(Open { data: Cow::Owned(data), base: 0, big_endian: false, without: &[] })
}

fn tyrian_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    out[TYRIAN_LEN..TYRIAN_LEN + 4].copy_from_slice(&tyrian_checks(inner));
    let mut last = 0;
    for (i, v) in inner.iter().enumerate() {
        last ^= v ^ TYRIAN_KEY[(i + 1) % 10];
        out[i] = last;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    fn blank(kind: &str) -> Vec<u8> {
        let mut d;
        match kind {
            X_WING => {
                d = vec![0; 1706];
                (d[3], d[0x288]) = (2, 0xFF);
            }
            MONSTER_BASH => {
                d = vec![4, 0, 3, 0, 2, 0, 0x60, 0xD1, 0, 0, 0, 0, 0, 0];
                bash_fix(&mut d);
            }
            WARCRAFT => {
                d = vec![0; 68_122];
                d[..9].copy_from_slice(b"Mission\0\x1a");
                d[0x28..0x2D].copy_from_slice(b"War1C");
                for (at, n) in [(0x606, 850), (0x61A, 1700)] {
                    put32(&mut d, at, n);
                }
            }
            FRONTIER => {
                let mut s = vec![0; FRONTIER_FIRST + 1 + FRONTIER_KEPT + FRONTIER_SECOND + 1];
                s[OWN_SHIP] = 0x6B;
                // The last ship's record, and something right before the end of the other part.
                s[FRONTIER_FIRST - 0x120..FRONTIER_FIRST - 1].fill(1);
                s[FRONTIER_FIRST + 1 + FRONTIER_KEPT + FRONTIER_SECOND - 2] = 1;
                let ship = FIRST_SHIP + SHIP * 0x6A;
                s[ship + 0x3A..ship + 0x40].copy_from_slice(b"UW-677");
                s[ship + 0x108] = 12;
                s[0x83CC..0x83D0].copy_from_slice(&1005u32.to_be_bytes());
                let mut body = vec![];
                frontier_pack(&s, &mut body, FRONTIER_FIRST);
                body.extend(&s[FRONTIER_FIRST + 1..][..FRONTIER_KEPT]);
                frontier_pack(&s[FRONTIER_FIRST + 1 + FRONTIER_KEPT..], &mut body, FRONTIER_SECOND);
                if body.len() % 2 != 0 {
                    body.push(0xE5);
                }
                let (hidden, key) = frontier_mask(&body, true);
                d = [&[0, 0x11][..], &hidden, &key.to_be_bytes()].concat();
            }
            TYRIAN => {
                let mut s = vec![0; TYRIAN_LEN];
                (s[2], s[0x31], s[0x32], s[0x33], s[0x40]) = (40, 11, 10, 1, 3);
                s[0x22..0x28].copy_from_slice(b"HARD01");
                d = tyrian_put(&vec![0; TYRIAN_LEN + 4], &s);
            }
            STONEKEEP => {
                d = vec![0; 30_000];
                d[..6].copy_from_slice(b"\x01\x001.05");
                for at in [0x130, 0x13C, 0x148, 0x154, 0x156, 0x158] {
                    d[at] = 4;
                }
            }
            other => panic!("no test save for {other}"),
        }
        d
    }

    fn edit(kind: &str) -> (&'static str, serde_json::Value) {
        match kind {
            X_WING => ("/Pilot/Rank", "General".into()),
            MONSTER_BASH => ("/Game/Lives", 5.into()),
            WARCRAFT => ("/Resources/Gold", 50_000.into()),
            FRONTIER => ("/Commander/Money", 250_000.5.into()),
            STONEKEEP => ("/Drake/Strength", 9.into()),
            _ => ("/Saves/Slot 1/Cash", 1_000_000.into()),
        }
    }

    #[test]
    fn every_layout_reads_and_edits() {
        for l in LAYOUTS {
            let d = blank(l.kind);
            assert!(l.looks(&d) && !l.looks(&d[1..]) && !l.looks(&vec![0; d.len()]), "{}", l.kind);
            assert_eq!(LAYOUTS.iter().filter(|o| o.looks(&d)).count(), 1, "{}", l.kind);
            let mut doc = l.parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (l.kind, d.clone()));
            let (path, value) = edit(l.kind);
            doc.set(path, value.clone()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(out != d && l.looks(&out), "{}", l.kind);
            assert_eq!(l.parse(&out).unwrap().view.pointer(path), Some(&value), "{}", l.kind);
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for l in LAYOUTS {
            let d = blank(l.kind);
            for end in (0..d.len()).step_by(1 + d.len() / 200) {
                let _ = l.parse(&d[..end]);
            }
            for at in (0..d.len()).step_by(1 + d.len() / 200) {
                let mut d = d.clone();
                d[at] ^= 0xFF;
                let _ = l.parse(&d);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for l in LAYOUTS {
            crate::edit_fuzz::edits_hold("sample", &blank(l.kind), 10);
        }
    }
}
