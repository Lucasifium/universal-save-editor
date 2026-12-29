//! Spyro the Dragon and Crash Bandicoot: Warped on the first PlayStation, for the same table (see
//! the parent modules).

use super::*;
use crate::fmt::ps1::{extra_frames, is_save};

pub const SPYRO: &str = "Spyro the Dragon save";
pub const WARPED: &str = "Crash Bandicoot: Warped save";

/// Spyro's save and the sum of its bytes right behind it.
const DRAGON: std::ops::Range<usize> = 0x200..0x78C;

fn dragon_sum(d: &[u8]) -> u32 {
    d[DRAGON].iter().map(|b| u32::from(*b)).sum()
}

/// Where the sum of a Warped save is.
const WARPED_SUM: usize = 0x24;

/// Where the four slots of a Warped save start and how long each is. The first number in them
/// tells the American game from the others.
fn warped(d: &[u8]) -> Option<(usize, usize)> {
    if d.len() != 0x2000 || !is_save(d, 1) {
        return None;
    }
    let start = 0x100 + extra_frames(d) * 0x80;
    let size = match le32_or_0(d, start) {
        6 => 0x58C,
        7 => 0x590,
        _ => return None,
    };
    (start + 4 * size <= d.len()).then_some((start, size))
}

fn warped_sum(d: &[u8], (start, size): (usize, usize)) -> u32 {
    let words = d[start..start + 4 * size].chunks_exact(4).enumerate().filter(|(i, _)| i * 4 != WARPED_SUM);
    words.fold(0x1234_5678, |n, (_, w)| n.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])))
}

pub fn slots(key: &str, d: &[u8]) -> Vec<(String, usize)> {
    match key {
        // The first level of all has 100 gems to find and four dragons.
        "spyro" if d.len() == 0x2000 && is_save(d, 1) && dragon_sum(d) != 0 && le32_or_0(d, DRAGON.end) == dragon_sum(d) && d[0x288] <= 4 && d[0x2AC] <= 100 => vec![("Value".to_string(), 0)],
        "crash3" => {
            let Some((start, size)) = warped(d).filter(|s| le32_or_0(d, s.0 + WARPED_SUM) == warped_sum(d, *s)) else { return vec![] };
            // The time played is still nothing in a slot nobody has used.
            (0..4).map(|i| start + i * size).enumerate().filter(|(_, at)| le32_or_0(d, at + 0x28) != 0).map(|(i, at)| (format!("Slot {}", i + 1), at)).collect()
        }
        _ => vec![],
    }
}

/// The step that makes a game's own checks again after an edit.
pub fn seal_of(key: &str) -> Option<Checksum> {
    Some(match key {
        "spyro" => Checksum::Touched(|d, _| {
            let sum = dragon_sum(d);
            put(d, DRAGON.end, &sum.to_le_bytes());
        }),
        "crash3" => Checksum::Touched(|d, _| {
            if let Some(s) = warped(d) {
                let sum = warped_sum(d, s);
                put(d, s.0 + WARPED_SUM, &sum.to_le_bytes());
            }
        }),
        _ => return None,
    })
}

/// A small save of a game with one slot in use, for the tests of the parent modules.
#[cfg(test)]
pub fn sample(key: &str) -> Vec<u8> {
    let mut d = vec![0; 0x2000];
    put(&mut d, 0, b"SC\x13\x01");
    if key == "spyro" {
        put(&mut d, 0x288, &[4, 2]);
        put(&mut d, 0x2AC, &[100, 0, 0x2C, 0]);
        let sum = dragon_sum(&d);
        put(&mut d, DRAGON.end, &sum.to_le_bytes());
    } else {
        for i in 0..4 {
            put(&mut d, 0x200 + i * 0x590, &[7, 0, 0, 0, 0, 0, 0, 0, 4]);
        }
        put(&mut d, 0x228, &[0, 1]);
        let sum = warped_sum(&d, (0x200, 0x590));
        put(&mut d, 0x200 + WARPED_SUM, &sum.to_le_bytes());
    }
    d
}
