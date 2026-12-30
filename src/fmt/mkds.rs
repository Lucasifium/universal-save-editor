//! Mario Kart DS: the 256 KB of the cartridge.
//!
//! The start holds four parts: the profile with what is unlocked, the emblem, the Grand Prix
//! results and the missions. Each is hidden by adding up a word from each of four tables, with
//! the place in the first one picked anew at every save, and has a CRC-16 at its end. The
//! layout and the tables are documented by mkds-re (XorTroll) and ds-y-checkpoint.

use super::bytes::{le32_or_0, put32};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Mario Kart DS save";

const FIRST: [u32; 29] = [
    0xB6F2BA0C, 0x1A88BEF7, 0x0DDC276B, 0xB000F810, 0x6D254A35, 0x4C69572C, 0x0E49CFC2, 0xA4391D94,
    0x98E199E1, 0x10F88349, 0xA7CCE380, 0xF4287C11, 0x93857987, 0xF1F1171F, 0x3487B1FA, 0x65B88727,
    0xA1711A9C, 0x2338B1FE, 0xF742B4DF, 0xA33235EC, 0x5350D303, 0xC9C1BE55, 0xC4FD2E1D, 0x8039E1DB,
    0xB6386F71, 0x34CBB389, 0x1224001A, 0x59CDEA11, 0x5371F238,
];
const SECOND: [u32; 19] = [
    0x83F3E485, 0x1F854511, 0x33FAE87B, 0xA6949A1E, 0xDB1DA3C5, 0xD5986A2F, 0xAF6CC662, 0xFB04BD0F,
    0x573F3084, 0xDFB9A74F, 0xF60A05B6, 0xDF57E7C7, 0x11723659, 0x8EAE9859, 0xE08EB664, 0xD310802A,
    0x498B2FA5, 0x555452F1, 0xE5575C26,
];
const FAST: [u32; 11] = [
    0xC0A2CFB9, 0xFCA4F59A, 0xD87E2588, 0xB615DD30, 0xEACC91EE, 0xB6A8F95D, 0x7BD8B080, 0xCEC11555,
    0x59CEF8CE, 0xFFF88DB3, 0xA867F2A3,
];
const THIRD: [u32; 17] = [
    0x54E85EA2, 0xDE7CE656, 0xD25261B4, 0x401D1EC4, 0x220DECE2, 0x1F0CF6F4, 0x7176B2A6, 0x58D602EC,
    0x859D5B49, 0xE5258B0C, 0xB31A2910, 0x2DDE04B1, 0xEEEFA031, 0x5B852490, 0x44AD6965, 0x8E3206A5,
    0x5E22B868,
];

/// Where the hidden words of a part are, and the four letters they start with.
struct Part {
    whole: Range<usize>,
    hidden: usize,
    mark: &'static [u8; 4],
}

const PROFILE: Part = Part { whole: 0..0x100, hidden: 8, mark: b"NKSY" };
const RACES: Part = Part { whole: 0x400..0x800, hidden: 0x400, mark: b"NKGP" };
const MISSIONS: Part = Part { whole: 0x1E00..0x1F00, hidden: 0x1E00, mark: b"NKMR" };
const PARTS: [&Part; 3] = [&PROFILE, &RACES, &MISSIONS];

const UNLOCKED: usize = 0x20;
const CUPS: [&str; 8] = ["Mushroom Cup", "Flower Cup", "Star Cup", "Special Cup", "Shell Cup", "Banana Cup", "Leaf Cup", "Lightning Cup"];
const CLASSES: [&str; 4] = ["50cc", "100cc", "150cc", "150cc Mirror"];
const RANKS: [&str; 8] = ["E", "D", "C", "B", "A", "★", "★★", "★★★"];
const TROPHIES: [&str; 4] = ["Gold", "Silver", "Bronze", "None"];
/// The bits of what is unlocked.
const FLAGS: [(u32, &str, &str); 24] = [
    (20, "Characters", "Dry Bones"),
    (21, "Characters", "Daisy"),
    (22, "Characters", "Waluigi"),
    (23, "Characters", "R.O.B."),
    (17, "Karts", tx("More karts, first set")),
    (18, "Karts", tx("More karts, second set")),
    (19, "Karts", tx("All 36 karts")),
    (0, "Cups", "Mushroom and Flower Cup, 50cc"),
    (1, "Cups", "Mushroom and Flower Cup, 100cc"),
    (2, "Cups", "Mushroom and Flower Cup, 150cc"),
    (3, "Cups", "Mushroom and Flower Cup, 150cc Mirror"),
    (4, "Cups", "Star Cup, 50cc"),
    (5, "Cups", "Star Cup, 100cc"),
    (6, "Cups", "Star Cup, 150cc"),
    (7, "Cups", "Star Cup, 150cc Mirror"),
    (8, "Cups", "Shell and Banana Cup, 50cc"),
    (9, "Cups", "Shell and Banana Cup, 100cc"),
    (10, "Cups", "Shell and Banana Cup, 150cc"),
    (11, "Cups", "Shell and Banana Cup, 150cc Mirror"),
    (12, "Cups", "Leaf Cup, 50cc"),
    (13, "Cups", "Leaf Cup, 100cc"),
    (14, "Cups", "Leaf Cup, 150cc"),
    (15, "Cups", "Leaf Cup, 150cc Mirror"),
    (16, "Cups", "Special and Lightning Cup"),
];

/// Hides or shows the words of a part, which starts at this place in the first table.
fn turn(d: &mut [u8], p: &Part, start: usize) {
    for (i, at) in (p.hidden..p.whole.end).step_by(4).enumerate() {
        let fast = i / FAST.len();
        let third = fast / THIRD.len();
        let second = third / SECOND.len();
        let mask = FIRST[(start + second) % FIRST.len()].wrapping_add(SECOND[third % SECOND.len()]).wrapping_add(THIRD[fast % THIRD.len()]).wrapping_add(FAST[i % FAST.len()]);
        let word = le32_or_0(d, at) ^ mask;
        put32(d, at, word);
    }
}

fn start(d: &[u8], p: &Part) -> Option<usize> {
    let mask = le32_or_0(d, p.hidden) ^ u32::from_le_bytes(*p.mark);
    FIRST.iter().position(|s| s.wrapping_add(SECOND[0]).wrapping_add(FAST[0]).wrapping_add(THIRD[0]) == mask)
}

/// Every bit goes in behind the sum instead of being mixed with its top.
fn check(d: &[u8], p: &Part) -> u16 {
    let end = p.whole.end - 4;
    d[p.whole.start..end].iter().chain(&[0; 4]).fold(0, |sum, b| {
        (0..8).rev().fold(sum, |c: u16, i| (if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 }) ^ u16::from(b >> i & 1))
    })
}

/// The save with its parts readable, and which of them are whole.
fn open(d: &[u8]) -> Option<(Vec<u8>, [Option<usize>; 3])> {
    // DeSmuME adds a footer.
    if !(0x4_0000..0x4_0200).contains(&d.len()) || !d.starts_with(b"MKDSSV10") {
        return None;
    }
    let mut out = d.to_vec();
    let found = PARTS.map(|p| {
        let start = start(d, p)?;
        turn(&mut out, p, start);
        let good = out[p.whole.end - 2..p.whole.end] == check(&out, p).to_be_bytes();
        if !good {
            turn(&mut out, p, start);
        }
        good.then_some(start)
    });
    found[0].map(|_| (out, found))
}

fn close(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = inner.to_vec();
    let Some((_, found)) = open(outer) else { return vec![] };
    for (p, start) in PARTS.into_iter().zip(found) {
        let Some(start) = start else { continue };
        let sum = check(&out, p).to_be_bytes();
        out[p.whole.end - 2..p.whole.end].copy_from_slice(&sum);
        turn(&mut out, p, start);
    }
    out
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (inner, found) = open(d)?;
    let mut b = Builder::new(&inner);
    b.inside(d, close);
    for (bit, group, name) in FLAGS {
        b.tick(&[group, name, "Unlocked"], UNLOCKED, Kind::U32, bit);
    }
    if found[1].is_some() {
        for (c, class) in CLASSES.iter().enumerate() {
            for (i, cup) in CUPS.iter().enumerate() {
                let at = RACES.whole.start + 4 + (c * 8 + i) * 0x1C;
                // A cup that wasn't driven yet has no result.
                if inner[at] & 1 == 1 {
                    let name = format!("{cup}, {class}");
                    b.named(&["Results", &name, "Trophy"], at + 4, Kind::U8, &TROPHIES);
                    b.named(&["Results", &name, "Rank"], at + 3, Kind::U8, &RANKS);
                }
            }
        }
    }
    if found[2].is_some() {
        // Done is the lowest bit, the rank is above it.
        let ranks: Vec<(String, u64)> = [("Not done".to_string(), 0)].into_iter().chain(RANKS.iter().zip(0..).map(|(r, i)| (r.to_string(), i * 2 + 1))).collect();
        for level in 0..7 {
            for i in 0..9 {
                let name = if i < 8 { format!("Mission {}-{}", level + 1, i + 1) } else { format!("Boss {}", level + 1) };
                b.pick(&["Missions", &name, "Rank"], MISSIONS.whole.start + 4 + level * 9 + i, Kind::U8, &ranks);
            }
        }
    }
    Some(b.finish(KIND, Checksum::None).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 0x4_0000];
        d[..8].copy_from_slice(b"MKDSSV10");
        for p in PARTS {
            d[p.hidden..p.hidden + 4].copy_from_slice(p.mark);
        }
        put32(&mut d, UNLOCKED, 0x7F);
        // Two cups were driven, one of them for a silver trophy.
        d[0x404..0x409].copy_from_slice(&[1, 2, 40, 7, 0]);
        d[0x420..0x425].copy_from_slice(&[1, 2, 30, 3, 1]);
        d[0x1E04] = 0xF;
        for (p, start) in PARTS.into_iter().zip([28, 3, 11]) {
            let sum = check(&d, p).to_be_bytes();
            d[p.whole.end - 2..p.whole.end].copy_from_slice(&sum);
            turn(&mut d, p, start);
        }
        d
    }

    #[test]
    fn every_part_can_be_changed() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert!(doc.to_bytes().unwrap() == d);
        assert_eq!(doc.view["Results"]["Flower Cup, 50cc"]["Trophy"], "Silver");
        assert!(doc.view["Results"].get("Star Cup, 50cc").is_none());
        doc.set("/Characters/Daisy/Unlocked", true.into()).unwrap();
        doc.set("/Results/Flower Cup, 50cc/Trophy", "Gold".into()).unwrap();
        doc.set("/Missions/Boss 7/Rank", "★★★".into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Characters"]["Daisy"]["Unlocked"], true);
        assert_eq!(again.view["Results"]["Flower Cup, 50cc"]["Trophy"], "Gold");
        assert_eq!(again.view["Missions"]["Boss 7"]["Rank"], "★★★");
        assert_eq!(again.view["Missions"]["Mission 1-1"]["Rank"], "★★★");
    }

    #[test]
    fn a_damaged_part_is_left_out() {
        let mut d = sample();
        d[0x500] ^= 1;
        let doc = parse(&d).unwrap();
        assert!(doc.view.get("Results").is_none());
        assert!(doc.to_bytes().unwrap() == d);
        d[0x30] ^= 1;
        assert!(parse(&d).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("mkds", &sample(), 20);
    }
}
