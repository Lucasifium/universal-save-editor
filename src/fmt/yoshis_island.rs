//! Yoshi's Island on three consoles: lives and the score of every level.
//!
//! - Super Mario World 2 (SNES, facts from the yoshisisland-disassembly): three games of 0x68 bytes at 0x7C00, each kept
//!   again 0x138 further on. Lives (u16), the current stage, and from 3 on 6 worlds of 12 bytes: the score, with the top
//!   bit set once the level is finished. The six checks from 0x7E70 on are what the u16s of a game lack to 0x7777.
//! - Super Mario Advance 3 (GBA): every 8 bytes are in reverse. Three games at 0x100, 0x300 apart, each kept again 0x180
//!   further on: "AYE0" or the like, a check (u16, the sum of the other u16s), lives (u16), and from 0x2E on 6 worlds of
//!   12 pairs, the score and whether the level is finished.
//! - Yoshi's Island DS: sixteen records of 0x200 bytes that the game goes round, the one with the highest number at 8 being
//!   the last. A check (CRC-16 of 0xC to 0x1E4), lives (u16 at 0x38), and from 0x3C on 5 worlds of 10 scores, each one
//!   more than it is and 0 for a level that isn't finished.

use super::fields::{read, Builder, Checksum, Kind};
use super::sums::crc16_ccitt;
use crate::tree::TreeDoc;

pub const SNES: &str = "Yoshi's Island save";
pub const GBA: &str = "Super Mario Advance 3 save";
pub const DS: &str = "Yoshi's Island DS save";

const LIVES: i64 = 999;
/// The most seen in a save of the DS game, which has no known limit.
const LIVES_DS: i64 = 218;
const LEVELS: [&str; 10] = ["Level 1", "Level 2", "Level 3", "Level 4", "Level 5", "Level 6", "Level 7", "Level 8", "Extra level", "Secret level"];

fn half(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn sum(d: &[u8]) -> u16 {
    d.chunks_exact(2).fold(0, |a, x| a.wrapping_add(half(x, 0)))
}

const SNES_GAME: usize = 0x68;
const SNES_COPY: usize = 0x138;

fn snes_at(i: usize) -> (usize, usize) {
    (0x7C00 + i * SNES_GAME, 0x7E70 + i * 2)
}

fn snes_check(d: &[u8], at: usize) -> u16 {
    0x7777u16.wrapping_sub(sum(&d[at..at + SNES_GAME]))
}

fn fix_snes(d: &mut Vec<u8>, before: &[u8]) {
    // A game that was damaged before stays as it is.
    for (at, check) in (0..6).map(snes_at).filter(|(at, check)| snes_check(before, *at) == half(before, *check)) {
        let n = snes_check(d, at).to_le_bytes();
        d[check..check + 2].copy_from_slice(&n);
    }
}

/// A value and, when the game's second copy is the same as the first, its place there.
struct Pages<'a> {
    b: Builder<'a>,
    slot: Option<String>,
    copy: Option<usize>,
}

impl Pages<'_> {
    fn add(&mut self, path: &[&str], at: usize, put: impl Fn(&mut Builder, &[&str])) {
        let path: Vec<&str> = self.slot.as_deref().into_iter().chain(path.iter().copied()).collect();
        put(&mut self.b, &path);
        if let Some(copy) = self.copy {
            self.b.mirror(&path, at + copy);
        }
    }

    fn lives(&mut self, at: usize, most: i64) {
        self.add(&["Player", "Lives"], at, |b, path| {
            b.ranged(path, at, Kind::U16, 0, most);
        });
    }

    /// A score, kept `more` higher than it is.
    fn score(&mut self, path: &[&str], at: usize, more: i64) {
        self.add(path, at, |b, path| {
            b.bits(path, at, Kind::U8, 0, 7, -more, 0, 100);
        });
    }

    fn finished(&mut self, world: &str, level: &str, at: usize, bit: u32) {
        self.add(&[world, level, "Finished"], at, |b, path| {
            b.tick(path, at, Kind::U8, bit);
        });
    }
}

fn world(n: usize) -> String {
    format!("World {}", n + 1)
}

fn snes(d: &[u8]) -> Option<TreeDoc> {
    if ![0x8000, 0x10000].contains(&d.len()) {
        return None;
    }
    let mut p = Pages { b: Builder::new(d), slot: None, copy: None };
    for i in 0..3 {
        let (at, check) = snes_at(i);
        let game = &d[at..at + SNES_GAME];
        let scores = &game[3..0x4B];
        if snes_check(d, at) != half(d, check) || scores.iter().all(|x| *x == 0) || scores.iter().any(|x| x & 0x7F > 100) || i64::from(half(game, 0)) > LIVES {
            continue;
        }
        p.slot = Some(format!("Slot {}", i + 1));
        p.copy = Some(SNES_COPY).filter(|n| game == &d[at + n..][..SNES_GAME]);
        p.lives(at, LIVES);
        for w in 0..6 {
            // The three after the extra level aren't levels.
            for (n, level) in LEVELS[..9].iter().enumerate() {
                let at = at + 3 + w * 12 + n;
                p.finished(&world(w), level, at, 7);
                p.score(&[&world(w), level, "Score"], at, 0);
            }
        }
    }
    (!p.b.is_empty()).then(|| p.b.finish(SNES, Checksum::Against(fix_snes)))
}

const GBA_SIZE: usize = 0x2000;
const GBA_GAME: usize = 0xF0;
const GBA_COPY: usize = 0x180;

/// Every 8 bytes the other way round.
fn turned(d: &[u8]) -> Vec<u8> {
    d.chunks(8).flat_map(|x| x.iter().rev().copied()).collect()
}

fn gba_check(d: &[u8], at: usize) -> u16 {
    sum(&d[at..at + GBA_GAME]).wrapping_sub(half(d, at + 4))
}

/// Where the game in place `i` starts, if there is one: each second place is a copy of the one before it.
fn gba_at(d: &[u8], i: usize) -> Option<usize> {
    Some(0x100 + i * GBA_COPY).filter(|at| d[*at..at + 2] == *b"AY" && d[at + 3] == b'0' && half(d, at + 4) == gba_check(d, *at))
}

fn fix_gba(d: &mut Vec<u8>, before: &[u8]) {
    for at in (0..6).filter_map(|i| gba_at(before, i)) {
        let n = gba_check(d, at).to_le_bytes();
        d[at + 4..at + 6].copy_from_slice(&n);
    }
}

fn gba(file: &[u8]) -> Option<TreeDoc> {
    if file.len() != GBA_SIZE {
        return None;
    }
    let d = turned(file);
    if d[0x80..0x86] != *b"SMA3MW" {
        return None;
    }
    let mut p = Pages { b: Builder::new(&d), slot: None, copy: None };
    p.b.inside(file, |_, plain| turned(plain));
    for i in 0..3 {
        let Some(at) = gba_at(&d, i * 2).filter(|at| i64::from(half(&d, at + 6)) <= LIVES && d[at + 0x2E..at + 0xBE].iter().any(|x| *x != 0)) else { continue };
        p.slot = Some(format!("Slot {}", i + 1));
        p.copy = Some(GBA_COPY).filter(|n| d[at..at + GBA_GAME] == d[at + n..][..GBA_GAME]);
        p.lives(at + 6, LIVES);
        for w in 0..6 {
            for (n, level) in LEVELS.iter().enumerate() {
                let at = at + 0x2E + w * 24 + n * 2;
                p.finished(&world(w), level, at + 1, 0);
                p.score(&[&world(w), level, "Score"], at, 0);
            }
        }
    }
    (!p.b.is_empty()).then(|| p.b.finish(GBA, Checksum::Against(fix_gba)))
}

const DS_RECORD: usize = 0x200;

fn ds_check(r: &[u8]) -> u16 {
    crc16_ccitt(u16::MAX, &r[0xC..0x1E4])
}

/// Where the last record starts.
fn ds_last(d: &[u8]) -> Option<usize> {
    let good = |at: &usize| {
        let r = &d[*at..at + DS_RECORD];
        r[2..6] == [0xD, 0, 0xE4, 1] && half(r, 0) == ds_check(r)
    };
    (0..16).map(|i| i * DS_RECORD).filter(good).max_by_key(|at| read(d, at + 8, Kind::U32, false).and_then(|x| x.as_u64()))
}

fn fix_ds(d: &mut Vec<u8>, before: &[u8]) {
    if let Some(at) = ds_last(before) {
        let n = ds_check(&d[at..at + DS_RECORD]).to_le_bytes();
        d[at..at + 2].copy_from_slice(&n);
    }
}

fn ds(d: &[u8]) -> Option<TreeDoc> {
    if d.len() != 0x2000 {
        return None;
    }
    let at = ds_last(d)?;
    let mut p = Pages { b: Builder::new(d), slot: None, copy: None };
    p.lives(at + 0x38, LIVES_DS);
    for w in 0..5 {
        for (n, level) in LEVELS.iter().enumerate() {
            let at = at + 0x3C + w * 10 + n;
            if (1..=101).contains(&d[at]) {
                p.score(&[&world(w), level], at, 1);
            }
        }
    }
    Some(p.b.finish(DS, Checksum::Against(fix_ds)))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    ds(d).or_else(|| gba(d)).or_else(|| snes(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(d: &[u8]) -> TreeDoc {
        let crate::formats::Content::Tree(t) = crate::formats::decode_with(d, &crate::formats::Options::default()).content else { panic!("not opened") };
        *t
    }

    #[test]
    fn a_snes_game_and_its_copy_stay_the_same() {
        let mut d = vec![0u8; 0x8000];
        for at in [0x7C00, 0x7C00 + SNES_COPY] {
            d[at] = 14;
            d[at + 3] = 0x80 | 90;
        }
        for i in 0..6 {
            let (at, check) = snes_at(i);
            let n = snes_check(&d, at).to_le_bytes();
            d[check..check + 2].copy_from_slice(&n);
        }
        let mut t = opened(&d);
        assert_eq!((t.kind_name.as_str(), t.view["Slot 1"]["World 1"]["Level 1"]["Score"].as_i64()), (SNES, Some(90)));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Slot 1/Player/Lives", 999.into()).unwrap();
        t.set("/Slot 1/World 6/Extra level/Score", 100.into()).unwrap();
        t.set("/Slot 1/World 6/Extra level/Finished", true.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!((half(&out, 0x7C00), out[0x7C00 + 3 + 68]), (999, 0x80 | 100));
        assert_eq!(out[0x7C00..0x7C68], out[0x7D38..0x7DA0]);
        assert!((0..6).map(snes_at).all(|(at, check)| snes_check(&out, at) == half(&out, check)));
        assert_eq!(*opened(&out).view, *t.view);
        crate::edit_fuzz::edits_hold("sample", &d, 30);
    }

    #[test]
    fn an_advance_game_is_read_in_reverse() {
        let mut d = vec![0u8; GBA_SIZE];
        d[0x80..0x88].copy_from_slice(b"SMA3MWE0");
        for i in 0..6 {
            let at = 0x100 + i * GBA_COPY;
            d[at..at + 4].copy_from_slice(b"AYE0");
            d[at + 6] = if i < 2 { 40 } else { 3 };
            if i < 2 {
                d[at + 0x2E..at + 0x30].copy_from_slice(&[77, 1]);
            }
            let n = gba_check(&d, at).to_le_bytes();
            d[at + 4..at + 6].copy_from_slice(&n);
        }
        let d = turned(&d);
        let mut t = opened(&d);
        assert_eq!((t.kind_name.as_str(), t.view["Slot 1"]["World 1"]["Level 1"]["Score"].as_i64()), (GBA, Some(77)));
        assert!(t.view.get("Slot 2").is_none());
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Slot 1/Player/Lives", 999.into()).unwrap();
        let out = t.to_bytes().unwrap();
        let plain = turned(&out);
        assert!((0..6).all(|i| gba_at(&plain, i).is_some()));
        assert_eq!((half(&plain, 0x106), half(&plain, 0x286)), (999, 999));
        assert_eq!(*opened(&out).view, *t.view);
        crate::edit_fuzz::edits_hold("sample", &d, 30);
    }

    #[test]
    fn the_last_record_of_a_ds_game_is_the_one_edited() {
        let mut d = vec![0u8; 0x2000];
        for i in 0..16usize {
            let r = &mut d[i * DS_RECORD..][..DS_RECORD];
            r[2..6].copy_from_slice(&[0xD, 0, 0xE4, 1]);
            r[8] = if i < 4 { 20 + i as u8 } else { i as u8 };
            r[0x38] = 100 + i as u8;
            r[0x3C] = 101;
            let n = ds_check(r).to_le_bytes();
            r[..2].copy_from_slice(&n);
        }
        let mut t = opened(&d);
        assert_eq!((t.kind_name.as_str(), t.view["Player"]["Lives"].as_i64(), t.view["World 1"]["Level 1"].as_i64()), (DS, Some(103), Some(100)));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/World 1/Level 1", 0.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!((out[3 * DS_RECORD + 0x3C], out[2 * DS_RECORD + 0x3C]), (1, 101));
        assert_eq!(*opened(&out).view, *t.view);
        crate::edit_fuzz::edits_hold("sample", &d, 30);
    }
}
