//! Divinity II: Developer's Cut (`savegameNN.dxg`): the size of the rest, a checksum, the size
//! after the checksum, the title, a thumbnail, then the size of the zlib stream that runs to the
//! end of the file. The hero's record is in the unpacked part.
//!
//! Ego Draconis (`savegameNN.dsg`), the first release, is the same with one more number in front
//! of the hero's points, the table of stats and each stat's value.

use super::bytes::size_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use std::io::{Read, Write};

pub const KIND: &str = "Divinity II save";
pub const FIRST: &str = "Divinity II: Ego Draconis save";
const MAX_BODY: u64 = 1 << 28;
const PLAYER: &[u8] = b"\x06\0\0\0Player";
const DRAGON: &[u8] = b"\x0c\0\0\0PlayerDragon";
const STATS: usize = 39;
/// The order the game numbers them in, from 1.
const ATTRIBUTES: [&str; 5] = ["Vitality", "Spirit", "Strength", "Dexterity", "Intelligence"];

/// Bernstein's hash, with the bytes taken as signed.
fn checksum(d: &[u8]) -> u32 {
    d.iter().fold(0u32, |h, b| h.wrapping_mul(33).wrapping_add(*b as i8 as u32))
}

fn header(d: &[u8]) -> bool {
    size_at(d, 0) == d.len().checked_sub(4) && size_at(d, 8) == d.len().checked_sub(12) && size_at(d, 16).is_some_and(|n| (1..256).contains(&n))
}

/// Where the zlib stream starts, right after its size.
fn stream(d: &[u8]) -> Option<usize> {
    (20..d.len().saturating_sub(5)).find(|p| size_at(d, *p) == Some(d.len() - p - 4) && d[p + 4] == 0x78).map(|p| p + 4)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(&d[stream(d)?..]).take(MAX_BODY).read_to_end(&mut out).ok()?;
    Some(out)
}

fn pack(outer: &[u8], body: &[u8]) -> Vec<u8> {
    let Some(at) = stream(outer) else { return vec![] };
    let mut z = flate2::write::ZlibEncoder::new(outer[..at].to_vec(), flate2::Compression::default());
    let Ok(mut out) = z.write_all(body).and_then(|_| z.finish()) else { return vec![] };
    let len = out.len();
    for (place, size) in [(0, len - 4), (8, len - 12), (at - 4, len - at)] {
        out[place..place + 4].copy_from_slice(&(size as u32).to_le_bytes());
    }
    let sum = checksum(&out[12..]);
    out[4..8].copy_from_slice(&sum.to_le_bytes());
    out
}

fn find(d: &[u8], from: usize, within: usize, what: &[u8]) -> Option<usize> {
    let end = from.saturating_add(within).min(d.len());
    memchr::memmem::find(d.get(from..end)?, what).map(|p| from + p)
}

struct Hero {
    dragon: bool,
    /// The bytes that only Ego Draconis has in front of each part.
    more: usize,
    points: usize,
    stats: usize,
}

/// The hero's points, and the table of stats: number, value, most and least.
fn hero(d: &[u8]) -> Option<Hero> {
    hero_with(d, 0).or_else(|| hero_with(d, 4))
}

fn hero_with(d: &[u8], more: usize) -> Option<Hero> {
    let row = 16 + more;
    // The record names what it is and, right after, whose template it uses.
    let (start, dragon) = [(PLAYER, false), (DRAGON, true)].iter().find_map(|(n, dragon)| Some((memchr::memmem::find(d, &[n, PLAYER].concat())?, *dragon)))?;
    let mut at = start;
    // The skills follow the hero's name: 0, 70, their count, then 20 bytes each.
    let skills = loop {
        at = find(d, at, (start + 0x2000).saturating_sub(at), &[0, 0, 0, 0, 70, 0, 0, 0])?;
        let n = size_at(d, at + 8)?;
        if (20..=200).contains(&n) && (0..n).all(|i| size_at(d, at + 12 + 20 * i).is_some_and(|id| id < 1000) && size_at(d, at + 24 + 20 * i).is_some_and(|most| (1..=100).contains(&most))) {
            break at + 12 + 20 * n;
        }
        at += 1;
    };
    let points = skills + 8 + size_at(d, skills + 4).filter(|n| *n < 10_000)? * 4;
    let stats = find(d, points, 0x2000, &[PLAYER, &[0; 4][..more], &(STATS as u32).to_le_bytes()].concat())? + PLAYER.len() + more + 4;
    ((0..STATS).all(|i| size_at(d, stats + row * i) == Some(i)) && size_at(d, stats + row * STATS)? <= 200).then_some(Hero { dragon, more, points: points + more, stats })
}

pub fn looks(d: &[u8]) -> bool {
    header(d) && stream(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let body = unpack(d).ok_or(problem!(Unpack, "the save could not be unpacked"))?;
    let h = hero(&body).ok_or(problem!(NoPlayer, "the hero was not found in this save"))?;
    let row = 16 + h.more;
    let mut b = Builder::new(&body);
    b.inside(d, pack);
    if let Some(level) = size_at(&body, h.stats + row * STATS) {
        b.info(&["Hero", "Level"], level as u64);
    }
    for (name, at, most) in [
        ("Gold", 0x29, OPEN),
        ("Experience", 0x25, OPEN),
        ("Experience debt", 0x2D, OPEN),
        ("Unspent attribute points", 9, 500),
        ("Unspent skill points", 13, 500),
        ("Unspent dragon skill points", 17, 100),
    ] {
        b.ranged(&["Hero", name], h.points + at, Kind::U32, 0, most);
    }
    // In dragon form the table is the dragon's, not the hero's.
    if !h.dragon {
        for (i, name) in ATTRIBUTES.iter().enumerate() {
            b.ranged(&["Attributes", name], h.stats + row * (i + 1) + h.more + 4, Kind::F32Int, 1, 100);
        }
    }
    Ok(b.finish(if h.more == 0 { KIND } else { FIRST }, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(name: &[u8], more: usize) -> Vec<u8> {
        let mut d = [&[9; 40], name, PLAYER, &[1; 30], &[0, 0, 0, 0, 70, 0, 0, 0, 20, 0, 0, 0]].concat();
        for id in 1..=20u32 {
            d.extend([id, 1, 0, 5].iter().flat_map(|n| n.to_le_bytes()));
            d.extend((-1f32).to_le_bytes());
        }
        // The order of the skills, then points, experience and gold.
        d.extend([0u32, 1, 3].iter().flat_map(|n| n.to_le_bytes()));
        d.extend(vec![0; 9 + more]);
        d.extend([4u32, 2, 1, u32::MAX, 0, 0, 0, 1500, 640, 33, 1].iter().flat_map(|n| n.to_le_bytes()));
        d.extend([PLAYER, &[0; 4][..more], &(STATS as u32).to_le_bytes()].concat());
        for id in 0..STATS as u32 {
            d.extend(id.to_le_bytes());
            d.extend(&[0; 4][..more]);
            d.extend([id as f32 + 10.0, 100.0, 0.0].iter().flat_map(|n: &f32| n.to_le_bytes()));
        }
        d.extend(7u32.to_le_bytes());
        d.extend([5; 60]);
        d
    }

    fn save(name: &[u8]) -> Vec<u8> {
        save_of(name, 0)
    }

    fn save_of(name: &[u8], more: usize) -> Vec<u8> {
        let mut outer = vec![0; 16];
        outer.extend([&[4, 0, 0, 0], &b"Hero"[..], &[200; 90], &[0; 4]].concat());
        let at = outer.len();
        // An empty stream marks where the real one goes.
        outer.extend([0x78, 0x9c]);
        outer[at - 4..at].copy_from_slice(&2u32.to_le_bytes());
        pack(&outer, &record(name, more))
    }

    #[test]
    fn values_change_in_place() {
        for (name, more) in [(PLAYER, 0), (DRAGON, 0), (PLAYER, 4)] {
            let d = save_of(name, more);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.kind_name, if more == 0 { KIND } else { FIRST });
            assert_eq!(doc.view["Hero"]["Level"], 7);
            assert_eq!(doc.view["Hero"]["Gold"], 640);
            assert_eq!(doc.view["Hero"]["Experience"], 1500);
            assert_eq!(doc.view["Hero"]["Experience debt"], 33);
            assert_eq!(doc.view["Hero"]["Unspent dragon skill points"], 1);
            doc.set("/Hero/Gold", 50_000.into()).unwrap();
            if name == PLAYER {
                assert_eq!(doc.view["Attributes"]["Vitality"], 11);
                doc.set("/Attributes/Intelligence", 90.into()).unwrap();
                assert!(doc.set("/Attributes/Spirit", 101.into()).is_err());
            } else {
                assert!(doc.view.get("Attributes").is_none());
            }
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out));
            assert_eq!(size_at(&out, 4), Some(checksum(&out[12..]) as usize));
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn broken_files_are_refused() {
        let d = save(PLAYER);
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
        }
        let mut other = d.clone();
        let at = stream(&d).unwrap();
        other[at + 8..].fill(0xff);
        assert!(parse(&other).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(PLAYER), 30);
        crate::edit_fuzz::edits_hold("save", &save_of(PLAYER, 4), 30);
    }
}
