//! Spyro the Dragon, Crash Bandicoot 2 and Crash Bandicoot: Warped on the first PlayStation, and The Lord of the
//! Rings: The Return of the King, Star Wars: The Force Unleashed and Burnout Revenge on the
//! second, for the same table (see the parent modules).

use super::*;
use crate::fmt::deadspace2::mc02_sum;
use crate::fmt::ps1::{extra_frames, is_save};
use crate::fmt::crc32;

pub const SPYRO: &str = "Spyro the Dragon save";
pub const CORTEX: &str = "Crash Bandicoot 2 save";
pub const WARPED: &str = "Crash Bandicoot: Warped save";
pub const RETURN: &str = "The Lord of the Rings: The Return of the King save";
pub const UNLEASHED: &str = "Star Wars: The Force Unleashed save";
pub const REVENGE: &str = "Burnout Revenge save";

/// The nine characters of The Return of the King: the level of the first, the space between two of
/// them, and the size of a save. The experience follows the level, then what is left to spend.
const LEVELS: usize = 0x264;
const CHARACTER: usize = 0x3C;
const RETURN_SIZE: usize = 24412;

fn whole(d: &[u8], at: usize) -> Option<i64> {
    let v = f32::from_bits(le32_or_0(d, at));
    (v.fract() == 0.0 && (0.0..=16_000_000.0).contains(&v)).then_some(v as i64)
}

fn is_return(d: &[u8]) -> bool {
    let grown = |at: usize| Some((whole(d, at)?, whole(d, at + 4)?, whole(d, at + 8)?));
    d.len() == RETURN_SIZE && d.starts_with(b"DAV\0\0\0\0\0\x02\0\0\0") && (0..9).all(|i| grown(LEVELS + i * CHARACTER).is_some_and(|(level, ..)| (1..=99).contains(&level)))
}

/// The Force Unleashed sums what the menu shows and the game itself apart.
const UNLEASHED_SIZE: usize = 0x1424;
const UNLEASHED_PARTS: [std::ops::Range<usize>; 2] = [8..0x88, 0x88..UNLEASHED_SIZE];

/// Burnout Revenge: a header, 0xC0 bytes for the menu and the rest, with a sum for each.
const REVENGE_SIZE: usize = 0x50BC;
const REVENGE_PARTS: [(usize, std::ops::Range<usize>); 3] = [(0x10, 0x1C..0xDC), (0x14, 0xDC..REVENGE_SIZE), (0x18, 0..0x18)];

/// Spyro's save and the sum of its bytes right behind it.
const DRAGON: std::ops::Range<usize> = 0x200..0x78C;

fn dragon_sum(d: &[u8]) -> u32 {
    d[DRAGON].iter().map(|b| u32::from(*b)).sum()
}

/// Where the sum of a Crash Bandicoot 2 or Warped save is.
const CRASH_SUM: usize = 0x24;

/// How long a slot of Crash Bandicoot 2 is.
const CORTEX_SLOT: usize = 0x2A4;

/// Where the four slots of a save start and how long each is. The first number in them tells
/// Crash Bandicoot 2 and the two editions of Warped, the American one first, apart.
fn crash(d: &[u8]) -> Option<(usize, usize)> {
    if d.len() != 0x2000 || !is_save(d, 1) {
        return None;
    }
    let start = 0x100 + extra_frames(d) * 0x80;
    let size = match le32_or_0(d, start) {
        8 => CORTEX_SLOT,
        6 => 0x58C,
        7 => 0x590,
        _ => return None,
    };
    (start + 4 * size <= d.len()).then_some((start, size))
}

fn crash_sum(d: &[u8], (start, size): (usize, usize)) -> u32 {
    let words = d[start..start + 4 * size].chunks_exact(4).enumerate().filter(|(i, _)| i * 4 != CRASH_SUM);
    words.fold(0x1234_5678, |n, (_, w)| n.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])))
}

pub fn slots(key: &str, d: &[u8]) -> Vec<(String, usize)> {
    match key {
        // The first level of all has 100 gems to find and four dragons.
        "spyro" if d.len() == 0x2000 && is_save(d, 1) && dragon_sum(d) != 0 && le32_or_0(d, DRAGON.end) == dragon_sum(d) && d[0x288] <= 4 && d[0x2AC] <= 100 => vec![("Value".to_string(), 0)],
        "crash2" | "crash3" => {
            let ours = |s: &(usize, usize)| (key == "crash2") == (s.1 == CORTEX_SLOT) && le32_or_0(d, s.0 + CRASH_SUM) == crash_sum(d, *s);
            let Some((start, size)) = crash(d).filter(ours) else { return vec![] };
            // The time played is still nothing in a slot nobody has used.
            (0..4).map(|i| start + i * size).enumerate().filter(|(_, at)| le32_or_0(d, at + 0x28) != 0).map(|(i, at)| (format!("Slot {}", i + 1), at)).collect()
        }
        "rotk" if is_return(d) => vec![("Value".to_string(), 0)],
        "tfu" if d.len() == UNLEASHED_SIZE && UNLEASHED_PARTS.iter().enumerate().all(|(i, part)| le32_or_0(d, i * 4) == crc32(&d[part.clone()])) => vec![("Value".to_string(), 0)],
        "revenge" if d.len() == REVENGE_SIZE && d.starts_with(b"20CM") && REVENGE_PARTS.iter().all(|(at, part)| le32_or_0(d, *at) == mc02_sum(&d[part.clone()])) => vec![("Value".to_string(), 0)],
        _ => super::brawls::slots(key, d),
    }
}

/// A character of The Return of the King has its values side by side.
pub fn place<'a>(key: &str, group: &'a str, name: &'a str) -> Option<[&'a str; 3]> {
    let columns = ["Level", "Experience", "Left to spend"];
    if key == "rotk" { Some(["Characters", name, columns.into_iter().find(|c| *c == group)?]) } else { None }
}

pub fn value(b: &mut Builder, r: &Row, path: &[&str], at: usize, d: &[u8]) -> bool {
    if r.kind != "whole" {
        return false;
    }
    // Cheats go past level 20.
    let now = whole(d, at).unwrap_or(0);
    b.ranged(path, at, Kind::F32Int, r.lo, r.hi.max(now));
    true
}

/// The step that makes a game's own checks again after an edit.
pub fn seal_of(key: &str) -> Option<Checksum> {
    Some(match key {
        "spyro" => Checksum::Touched(|d, _| {
            let sum = dragon_sum(d);
            put(d, DRAGON.end, &sum.to_le_bytes());
        }),
        "crash2" | "crash3" => Checksum::Touched(|d, _| {
            if let Some(s) = crash(d) {
                let sum = crash_sum(d, s);
                put(d, s.0 + CRASH_SUM, &sum.to_le_bytes());
            }
        }),
        "tfu" => Checksum::Touched(|d, _| {
            for (i, part) in UNLEASHED_PARTS.into_iter().enumerate() {
                let sum = crc32(&d[part]);
                put(d, i * 4, &sum.to_le_bytes());
            }
        }),
        "revenge" => Checksum::Touched(|d, _| {
            for (at, part) in REVENGE_PARTS {
                let sum = mc02_sum(&d[part]);
                put(d, at, &sum.to_le_bytes());
            }
        }),
        "rotk" => Checksum::None,
        _ => return super::brawls::seal_of(key),
    })
}

/// A small save of a game with one slot in use, for the tests of the parent modules.
#[cfg(any(test, feature = "testing"))]
pub fn sample(key: &str) -> Vec<u8> {
    if super::brawls::seal_of(key).is_some() {
        return super::brawls::sample(key);
    }
    match key {
        "rotk" => {
            let mut d = vec![0; RETURN_SIZE];
            put(&mut d, 0, b"DAV\0\0\0\0\0\x02");
            for i in 0..9 {
                let at = LEVELS + i * CHARACTER;
                for (k, v) in [4.0f32, 36135.0, 5590.0].into_iter().enumerate() {
                    put(&mut d, at + k * 4, &v.to_le_bytes());
                }
            }
            return d;
        }
        "tfu" | "revenge" => {
            let mut d = vec![0; if key == "tfu" { UNLEASHED_SIZE } else { REVENGE_SIZE }];
            if key == "tfu" {
                put(&mut d, 0x105C, &1_254_450u32.to_le_bytes());
            } else {
                put(&mut d, 0, b"20CM");
                put(&mut d, 0x17C, &[11]);
                put(&mut d, 0x188, &[80]);
            }
            if let Some(Checksum::Touched(seal)) = seal_of(key) {
                seal(&mut d, &[]);
            }
            return d;
        }
        _ => {}
    }
    let mut d = vec![0; 0x2000];
    put(&mut d, 0, b"SC\x13\x01");
    if key == "spyro" {
        put(&mut d, 0x288, &[4, 2]);
        put(&mut d, 0x2AC, &[100, 0, 0x2C, 0]);
        let sum = dragon_sum(&d);
        put(&mut d, DRAGON.end, &sum.to_le_bytes());
    } else {
        let (first, size) = if key == "crash2" { (8, CORTEX_SLOT) } else { (7, 0x590) };
        put(&mut d, 0x200, &[first]);
        put(&mut d, 0x208 + if key == "crash2" { 0x19 } else { 0 }, &[4]);
        put(&mut d, 0x228, &[0, 1]);
        let sum = crash_sum(&d, (0x200, size));
        put(&mut d, 0x200 + CRASH_SUM, &sum.to_le_bytes());
    }
    d
}
