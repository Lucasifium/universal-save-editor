//! Vangers: One for the Road (`savegame\saveNN.dat`).
//!
//! The file starts with the lengths of two texts, a set of flags and the texts: the name of the
//! save, then the town and the time. The rest is one zlib stream. In it the clock is followed by
//! the results of the game, the mechos, six lists of things (the third is the hold of the
//! player's mechos), the hold as the screen shows it, and the beebs.
//!
//! The layout follows the game's source code (KranX/Vangers, GPL-3.0; see THIRD_PARTY_NOTICES.md).

use super::bytes::{le32, u32_at};
use super::fields::{Builder, Checksum, Kind};
use super::zlib::{unzlib, zlib};
use crate::tree::TreeDoc;

pub const KIND: &str = "Vangers save";

/// The flag of a save whose values are packed, and what stands before the stream.
const PACKED: u8 = 1;
const METHOD: [u8; 2] = [8, 0];
const HEAD: usize = METHOD.len() + 4;

/// From the end of the clock: luck, dominance, and the first of the six lists.
const LUCK: usize = 43 * 4;
const DOMINANCE: usize = 44 * 4;
const LISTS: usize = 266 * 4;
/// The newest version of the values that has this layout.
const VERSION: u32 = 14;
/// The game's counter has room for six digits.
/// The highest in public saves.
const MOST_BEEBS: i64 = 746_454;

/// Where the packed values start, and the day, hour, minute and second.
fn header(d: &[u8]) -> Option<(usize, [u32; 4])> {
    let (name, time) = (*d.first()? as usize, *d.get(2)? as usize);
    if d[1] != 0 || *d.get(3)? != PACKED || time > 64 {
        return None;
    }
    let text = std::str::from_utf8(d.get(4 + name..4 + name + time)?.rsplit(|b| *b == b' ').next()?).ok()?;
    let mut parts = text.split(':').map(|p| p.parse().ok());
    let clock = [parts.next()??, parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some((4 + name + time, clock))
}

fn unpack(d: &[u8]) -> Option<(Vec<u8>, [u32; 4])> {
    let (at, clock) = header(d)?;
    let size = u32_at(d, at + METHOD.len()).filter(|n| d[at..].starts_with(&METHOD) && *n < 1 << 24)?;
    Some((unzlib(d.get(at + HEAD..)?, size as usize)?, clock))
}

fn put(file: &[u8], values: &[u8]) -> Vec<u8> {
    let Some((at, _)) = header(file) else { return vec![] };
    [&file[..at + METHOD.len()], &(values.len() as u32).to_le_bytes(), &zlib(values, 6)].concat()
}

struct Places {
    /// The end of the clock.
    results: usize,
    beebs: usize,
}

fn places(v: &[u8], clock: [u32; 4]) -> Option<Places> {
    if !(1..=VERSION).contains(&u32_at(v, 0)?) {
        return None;
    }
    let time: Vec<u8> = clock.iter().flat_map(|n| n.to_le_bytes()).collect();
    let results = memchr::memmem::find(v, &time)? + time.len();
    let mut at = results + LISTS;
    let count = |at: &mut usize, size: usize| {
        let n = u32_at(v, *at).filter(|n| *n < 10_000)? as usize;
        *at += 4 + n * size;
        Some(n)
    };
    let mut held = 0;
    for list in 0..6 {
        let n = count(&mut at, 28)?;
        if list == 2 {
            held = n;
        }
    }
    let (version, shown) = (u32_at(v, at)?, u32_at(v, at + 4)?);
    at += 8;
    if version != 1 || shown != u32::MAX && count(&mut at, 16)? != held {
        return None;
    }
    u32_at(v, at).map(|_| Places { results, beebs: at })
}

pub fn looks(d: &[u8]) -> bool {
    header(d).is_some_and(|(at, _)| d.get(at..at + 2) == Some(&METHOD))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "not a Vangers save";
    let (v, clock) = unpack(d).ok_or(bad)?;
    let p = places(&v, clock).ok_or(bad)?;
    let mut b = Builder::new(&v);
    b.inside(d, put);
    b.ranged(&["Beebs"], p.beebs, Kind::I32, 0, MOST_BEEBS);
    b.ranged(&["Luck"], p.results + LUCK, Kind::I32, 0, 100);
    b.ranged(&["Dominance"], p.results + DOMINANCE, Kind::I32, -100, 100);
    let [day, hour, minute, _] = clock;
    b.info(&["Day"], day);
    b.info(&["Time"], format!("{hour}:{minute:02}"));
    b.info(&["Vangers destroyed"], le32(&v, p.results + 38 * 4));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    fn sample() -> Vec<u8> {
        let mut v = vec![0; 200];
        v[0] = 14;
        for n in [8, 12, 6, 52] {
            v.extend(u32::to_le_bytes(n));
        }
        let results = v.len();
        v.resize(results + LISTS, 0);
        put32(&mut v, results + LUCK, 87);
        put32(&mut v, results + DOMINANCE, -20i32 as u32);
        for n in [3, 0, 2, 1, 0, 1] {
            v.extend(u32::to_le_bytes(n));
            v.resize(v.len() + 28 * n as usize, 5);
        }
        for n in [1, 11, 2] {
            v.extend(u32::to_le_bytes(n));
        }
        v.resize(v.len() + 32, 7);
        v.extend(627_150u32.to_le_bytes());
        v.resize(v.len() + 400, 0);
        let file = [&[4, 0, 18, PACKED][..], b"town", b"Podish, 8:12:06:52", &METHOD, &[0; 4]].concat();
        put(&file, &v)
    }

    #[test]
    fn beebs_and_luck_change_in_place() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!((&doc.view["Beebs"], &doc.view["Luck"], &doc.view["Dominance"]), (&627_150.into(), &87.into(), &(-20).into()));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Beebs", MOST_BEEBS.into()).unwrap();
        doc.set("/Dominance", 100.into()).unwrap();
        assert!(doc.set("/Luck", 101.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let (a, b) = (unpack(&d).unwrap().0, unpack(&out).unwrap().0);
        assert_eq!(a.iter().zip(&b).filter(|(x, y)| x != y).count(), 7);
        assert_eq!(parse(&out).unwrap().view["Beebs"], MOST_BEEBS);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for n in 0..d.len() {
            assert!(parse(&d[..n]).is_err());
            let mut x = d.clone();
            x[n] ^= 0x55;
            let _ = parse(&x);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save00.dat", &sample(), 30);
    }
}
