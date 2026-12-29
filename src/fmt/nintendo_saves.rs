//! Game Boy Advance and GameCube games read with the text files of `layouts`:
//!
//! - Pokémon Pinball: Ruby & Sapphire: the data is kept twice, with a counter and an internet checksum.
//! - Rhythm Tengoku: also kept twice, with a sum of the words that leaves out one in sixteen. The
//!   medals and perfects are counted once more. Values and names follow
//!   RhythmHeavenAdvance (GPL-3.0; see THIRD_PARTY_NOTICES.md).
//! - Mario Party 4 and 5: the inverted sum of all bytes before it, for the whole save in 4 and for each of the
//!   three boxes in 5, which keeps a second copy of them. Values follow mariopartyrd/marioparty4
//!   and marioparty5 (CC0).

use super::bytes::{le16, le32, put16, put32};
use super::fields::Checksum;
use super::layouts::{always, plain, Layout, Open};
use super::sums::bytes_sum;

pub const PINBALL_RS: &str = "Pokémon Pinball: Ruby & Sapphire save";
pub const RHYTHM_TENGOKU: &str = "Rhythm Tengoku save";
pub const MARIO_PARTY_4: &str = "Mario Party 4 save";
pub const MARIO_PARTY_5: &str = "Mario Party 5 save";

macro_rules! layout {
    ($kind:ident, $file:literal, $open:expr, $used:expr, $sum:expr) => {
        Layout { kind: $kind, text: include_str!(concat!("layouts/", $file, ".txt")), open: $open, put: None, used: $used, checksum: $sum, note: "" }
    };
}

pub const LAYOUTS: &[Layout] = &[
    layout!(PINBALL_RS, "pokemon_pinball_ruby_sapphire", pinball_open, always, Checksum::Against(pinball_fix)),
    layout!(RHYTHM_TENGOKU, "rhythm_tengoku", rhythm_open, always, Checksum::Against(rhythm_fix)),
    layout!(MARIO_PARTY_4, "mario_party_4", party4_open, always, Checksum::Custom(party4_fix)),
    layout!(MARIO_PARTY_5, "mario_party_5", party5_open, |s| s.starts_with(b"SAVE"), Checksum::Against(party5_fix)),
];

fn put16_be(d: &mut [u8], at: usize, v: u16) {
    d[at..at + 2].copy_from_slice(&v.to_be_bytes());
}

const PINBALL_COPIES: [usize; 2] = [4, 0x2A4];
const PINBALL_LEN: usize = 0x274;
const PINBALL_MARK: usize = 0x264;
const PINBALL_SUM: usize = 0x26E;
const PINBALL_COUNTER: usize = 0x270;

/// The sum of all 16-bit numbers with the carries added back in. With its own checksum it is 0xFFFF.
fn pinball_sum(copy: &[u8]) -> u16 {
    let mut sum: u32 = copy[..PINBALL_LEN].chunks_exact(2).map(|w| u32::from(le16(w, 0))).sum();
    while sum > 0xFFFF {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    sum as u16
}

/// The good copy with the highest counter.
fn pinball_newest(d: &[u8]) -> Option<usize> {
    if !matches!(d.len(), 0x8000 | 0x1_0000 | 0x2_0000) {
        return None;
    }
    let good = |at: &usize| d[at + PINBALL_MARK..].starts_with(b"POKEPINAGB") && pinball_sum(&d[*at..]) == 0xFFFF;
    PINBALL_COPIES.into_iter().rev().filter(good).max_by_key(|at| le32(d, at + PINBALL_COUNTER))
}

fn pinball_open(d: &[u8]) -> Option<Open<'_>> {
    plain(d, pinball_newest(d)? as isize, false)
}

fn pinball_fix(d: &mut Vec<u8>, before: &[u8]) {
    let Some(at) = pinball_newest(before) else { return };
    if d == before {
        return;
    }
    put16(d, at + PINBALL_SUM, 0);
    let sum = !pinball_sum(&d[at..]);
    put16(d, at + PINBALL_SUM, sum);
    for copy in PINBALL_COPIES {
        d.copy_within(at..at + PINBALL_LEN, copy);
    }
}

const RHYTHM_COPIES: [usize; 2] = [0, 0x4000];
const RHYTHM_LEN: usize = 0x3B04;
const RHYTHM_STATES: std::ops::Range<usize> = 0x16..0x16 + 55;
const RHYTHM_MEDAL: u8 = 5;
const RHYTHM_MEDALS: usize = 0x10 + 0x28E;
const RHYTHM_PERFECT: std::ops::Range<usize> = 0x10 + 0x236..0x10 + 0x266;
const RHYTHM_PERFECTS: usize = 0x10 + 0x235;

fn rhythm_sum(copy: &[u8]) -> u32 {
    let words = copy[..RHYTHM_LEN].chunks_exact(4).enumerate();
    let whole = RHYTHM_LEN / 4 / 16 * 16;
    // The checksum itself is word 2; word 3 of each full group of 16 is left out.
    words.filter(|(i, _)| *i != 2 && !(i % 16 == 3 && *i < whole)).fold(0, |a, (_, w)| a.wrapping_add(le32(w, 0)))
}

fn rhythm_copy(d: &[u8]) -> Option<usize> {
    let good = |at: &usize| {
        let Some(c) = d.get(*at..at + RHYTHM_LEN) else { return false };
        c.starts_with(b"RIQ\0") && le32(c, 4) as usize == RHYTHM_LEN && rhythm_sum(c) == le32(c, 8)
    };
    RHYTHM_COPIES.into_iter().find(good)
}

fn rhythm_open(d: &[u8]) -> Option<Open<'_>> {
    plain(d, rhythm_copy(d)? as isize, false)
}

fn rhythm_fix(d: &mut Vec<u8>, before: &[u8]) {
    let Some(at) = rhythm_copy(before) else { return };
    if d == before {
        return;
    }
    let copy = &mut d[at..at + RHYTHM_LEN];
    let old = &before[at..at + RHYTHM_LEN];
    if copy[RHYTHM_STATES] != old[RHYTHM_STATES] {
        copy[RHYTHM_MEDALS] = copy[RHYTHM_STATES].iter().filter(|s| **s == RHYTHM_MEDAL).count() as u8;
    }
    if copy[RHYTHM_PERFECT] != old[RHYTHM_PERFECT] {
        copy[RHYTHM_PERFECTS] = copy[RHYTHM_PERFECT].iter().filter(|s| **s != 0).count() as u8;
    }
    let sum = rhythm_sum(copy);
    put32(copy, 8, sum);
    for other in RHYTHM_COPIES {
        if rhythm_copy(&before[other.min(before.len())..]) == Some(0) {
            d.copy_within(at..at + RHYTHM_LEN, other);
        }
    }
}

/// Where the save starts in a GameCube `.gci`.
const GCI: usize = 0x40;
const PARTY4_LEN: usize = 0x4000;
const PARTY4_SUM: usize = GCI + 0x2490;

fn party4_sum(d: &[u8]) -> u16 {
    !(bytes_sum(&d[GCI..PARTY4_SUM]) as u16)
}

fn party4_open(d: &[u8]) -> Option<Open<'_>> {
    let game = d.len() == GCI + PARTY4_LEN && d.starts_with(b"GMP") && &d[4..6] == b"01";
    (game && party4_sum(d).to_be_bytes() == d[PARTY4_SUM..PARTY4_SUM + 2]).then(|| plain(d, GCI as isize, true))?
}

fn party4_fix(d: &mut Vec<u8>) {
    let sum = party4_sum(d);
    put16_be(d, PARTY4_SUM, sum);
}

const PARTY5_LEN: usize = 0xA000;
const PARTY5_BOXES: usize = GCI + 0x2042;
const PARTY5_COPY: usize = GCI + 0x6000;
const PARTY5_BOX: usize = 0x145E;

fn party5_sum(at: &[u8]) -> [u8; 2] {
    (!(bytes_sum(&at[..PARTY5_BOX - 2]) as u16)).to_be_bytes()
}

fn party5_open(d: &[u8]) -> Option<Open<'_>> {
    let game = d.len() == GCI + PARTY5_LEN && d.starts_with(b"GP5") && &d[4..6] == b"01";
    let boxes = || (0..3).map(|i| PARTY5_BOXES + i * PARTY5_BOX);
    (game && boxes().all(|b| party5_sum(&d[b..]) == d[b + PARTY5_BOX - 2..b + PARTY5_BOX])).then(|| plain(d, PARTY5_BOXES as isize, true))?
}

fn party5_fix(d: &mut Vec<u8>, before: &[u8]) {
    for i in 0..3 {
        let at = PARTY5_BOXES + i * PARTY5_BOX;
        if d[at..at + PARTY5_BOX] == before[at..at + PARTY5_BOX] {
            continue;
        }
        let sum = party5_sum(&d[at..]);
        d[at + PARTY5_BOX - 2..at + PARTY5_BOX].copy_from_slice(&sum);
        d.copy_within(at..at + PARTY5_BOX, PARTY5_COPY + i * PARTY5_BOX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up saves, one per layout.
    fn sample(i: usize) -> Vec<u8> {
        let mut d;
        match i {
            0 => {
                d = vec![0; 0x8000];
                for (at, n) in [(4, 7), (0x2A4, 6)] {
                    d[at + PINBALL_MARK..at + PINBALL_MARK + 10].copy_from_slice(b"POKEPINAGB");
                    put32(&mut d, at + PINBALL_COUNTER, n);
                    let sum = !pinball_sum(&d[at..]);
                    put16(&mut d, at + PINBALL_SUM, sum);
                }
            }
            1 => {
                d = vec![0; 0x8000];
                d[..4].copy_from_slice(b"RIQ\0");
                put32(&mut d, 4, RHYTHM_LEN as u32);
                let sum = rhythm_sum(&d);
                put32(&mut d, 8, sum);
                d.copy_within(..RHYTHM_LEN, 0x4000);
            }
            2 => {
                d = vec![0; GCI + PARTY4_LEN];
                d[..6].copy_from_slice(b"GMPE01");
                party4_fix(&mut d);
            }
            _ => {
                d = vec![0; GCI + PARTY5_LEN];
                d[..6].copy_from_slice(b"GP5E01");
                for i in 0..3 {
                    let at = PARTY5_BOXES + i * PARTY5_BOX;
                    d[at..at + 4].copy_from_slice(if i == 1 { b"SAVE" } else { b"EMPT" });
                    let sum = party5_sum(&d[at..]);
                    d[at + PARTY5_BOX - 2..at + PARTY5_BOX].copy_from_slice(&sum);
                }
                d.copy_within(PARTY5_BOXES..PARTY5_BOXES + 3 * PARTY5_BOX, PARTY5_COPY);
            }
        }
        d
    }

    #[test]
    fn short_files_are_refused() {
        for i in 0..LAYOUTS.len() {
            let d = sample(i);
            for n in (0..0x100).chain([0x200, 0x4000]) {
                assert!(n == d.len() || LAYOUTS.iter().all(|l| !l.looks(&d[..n.min(d.len() - 1)])), "{i} {n}");
            }
        }
    }

    #[test]
    fn every_layout_opens_edits_and_saves() {
        for (i, l) in LAYOUTS.iter().enumerate() {
            let d = sample(i);
            let doc = l.parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (l.kind, d.clone()));
            assert!(!l.looks(&vec![0; d.len()]) && !l.looks(&vec![0xFF; d.len()]) && !l.looks(&d[1..]), "{}", l.kind);
            crate::edit_fuzz::edits_hold(l.kind, &d, 30);
        }
    }

    #[test]
    fn both_copies_and_the_totals_follow_an_edit() {
        let d = sample(1);
        let mut new = d.clone();
        new[RHYTHM_STATES.start..RHYTHM_STATES.start + 3].fill(RHYTHM_MEDAL);
        new[RHYTHM_PERFECT.start] = 1;
        rhythm_fix(&mut new, &d);
        assert_eq!((new[RHYTHM_MEDALS], new[RHYTHM_PERFECTS]), (3, 1));
        assert!(new[..RHYTHM_LEN] == new[0x4000..0x4000 + RHYTHM_LEN] && rhythm_copy(&new) == Some(0));

        let d = sample(3);
        let mut new = d.clone();
        new[PARTY5_BOXES + PARTY5_BOX + 11] = 9;
        party5_fix(&mut new, &d);
        assert!(party5_open(&new).is_some() && new[PARTY5_BOXES..PARTY5_BOXES + 3 * PARTY5_BOX] == new[PARTY5_COPY..PARTY5_COPY + 3 * PARTY5_BOX]);
    }
}
