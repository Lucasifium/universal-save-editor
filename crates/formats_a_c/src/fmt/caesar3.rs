//! Caesar III `.sav` files.
//!
//! A save is a row of blocks of known sizes. About a third are packed with PKWARE's DCL
//! "implode": a 32-bit packed size, then the data, or `0x80000000` and the block as it is. Every
//! city value is in one packed block of 36,136 bytes, twice over: the first half belongs to a
//! second player the game never had, the second half is the city's. An edited block goes back
//! unpacked, which the game reads just as well.
//!
//! Block sizes and field places as described by the Julius project.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Caesar III save";
const RAW: u32 = 0x8000_0000;
const CITY: usize = 36_136;
/// Where the city's half of the block starts.
const HALF: usize = CITY / 2;
/// Index of the city block and of the calendar block.
const CITY_BLOCK: usize = 21;
const CALENDAR: usize = 27;

/// The blocks: unpacked size, and whether the file packs it.
const BLOCKS: [(usize, bool); 83] = [
    (4, false), (4, false), (52_488, true), (26_244, true), (52_488, true), (52_488, true), (26_244, true), (52_488, true),
    (26_244, true), (26_244, true), (26_244, false), (26_244, true), (26_244, true), (26_244, true), (26_244, true), (26_244, true),
    (128_000, true), (1200, true), (300_000, true), (6400, true), (12, false), (36_136, true), (2, false), (64, false),
    (4, false), (256_000, true), (4, false), (20, false), (8, false), (8, false), (8, false), (132, false),
    (8, false), (8, false), (12, false), (2706, true), (128, false), (128, false), (84, false), (60, false),
    (1720, false), (4, false), (60, false), (4, false), (16_000, true), (12, false), (10, false), (80, false),
    (80, false), (8, false), (4, false), (12, false), (3232, true), (4, false), (8960, false), (4, false),
    (4804, false), (1000, true), (1000, true), (4000, true), (32, false), (16, false), (20, false), (6400, false),
    (32, false), (24, false), (4, false), (16, false), (1280, true), (1280, true), (4, false), (4, false),
    (16, false), (40, false), (900, false), (16, false), (2, false), (8, false), (65, false), (32, false),
    (4, false), (8, false), (284, false),
];

/// Where each block's data is in the file (its size field left out) and how many bytes it takes.
fn blocks(d: &[u8]) -> Option<Vec<(usize, usize)>> {
    let mut at = 0usize;
    let mut out = Vec::with_capacity(BLOCKS.len());
    for (i, &(size, packed)) in BLOCKS.iter().enumerate() {
        let mut len = size;
        if packed {
            let n = u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?);
            at += 4;
            if n != RAW {
                len = n as usize;
            }
        } else if i == BLOCKS.len() - 1 {
            // The last block is cut short by some versions of the game.
            len = d.len().checked_sub(at)?;
            if len > size {
                return None;
            }
        }
        out.push((at, len));
        at = at.checked_add(len).filter(|&e| e <= d.len())?;
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 20_000 && d.len() < 4 << 20 && d.get(4..8) == Some(&[0x66, 0, 0, 0]) && blocks(d).is_some()
}

fn city(d: &[u8]) -> Option<Vec<u8>> {
    let (at, len) = blocks(d)?[CITY_BLOCK];
    let stored = &d[at..at + len];
    let whole = if d[at - 4..at] == RAW.to_le_bytes() { stored.to_vec() } else { explode(stored, CITY)? };
    (whole.len() == CITY).then_some(whole)
}

/// The file with its city block replaced.
fn put_back(d: &[u8], city: &[u8]) -> Vec<u8> {
    let Some(&(at, len)) = blocks(d).as_ref().and_then(|b| b.get(CITY_BLOCK)) else { return d.to_vec() };
    let mut out = d[..at - 4].to_vec();
    out.extend(RAW.to_le_bytes());
    out.extend(city);
    out.extend(&d[at + len..]);
    out
}

const GODS: [&str; 5] = ["Ceres", "Neptune", "Mercury", "Mars", "Venus"];
const RANKS: [&str; 11] = ["Citizen", "Clerk", "Engineer", "Architect", "Quaestor", "Procurator", "Aedile", "Praetor", "Consul", "Proconsul", "Caesar"];

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let at = blocks(d)?;
    let whole = city(d)?;
    let int = |o: usize| i32::from_le_bytes(whole[HALF + o..HALF + o + 4].try_into().unwrap_or_default());
    // Percentages say whether this is the block it should be.
    if !(0..=25).contains(&int(8)) || [16776, 16780, 16784, 16788].iter().any(|&o| !(0..=100).contains(&int(o))) {
        return None;
    }
    let year = d.get(at[CALENDAR].0 + 12..at[CALENDAR].0 + 16).map(|b| i32::from_le_bytes(b.try_into().unwrap_or_default()))?;
    let mut b = Builder::new(&whole);
    b.inside(d, put_back);
    b.info(&["City", "Year"], year);
    b.info(&["City", "Population"], int(36));
    b.field(&["City", "Treasury"], HALF + 12, Kind::I32);
    // The mood is the average of the houses' own, taken again twice a month.
    b.info(&["City", "City mood"], int(16));
    for (name, o, lo, hi) in [("Tax rate", 8, 0, 25), ("Wages", 10_948, 0, 99), ("City health", 24, 0, 100)] {
        b.ranged(&["City", name], HALF + o, Kind::I32, lo, hi);
    }
    b.mirror(&["City", "City health"], HALF + 20);
    b.info(&["City", "Wages paid by Rome"], int(10_952));
    // Culture is counted afresh every month from what the city's buildings cover; the other three move from where they stand.
    b.info(&["Ratings", "Culture"], int(16_776));
    for (name, o) in [("Prosperity", 16_780), ("Peace", 16_784), ("Favor", 16_788)] {
        b.ranged(&["Ratings", name], HALF + o, Kind::I32, 0, 100);
    }
    for (i, god) in GODS.iter().enumerate() {
        // The mood moves a point at a time towards where the city's temples pull it, so both.
        b.ranged(&["Gods", god], HALF + 16_985 + i, Kind::U8, 0, 100);
        b.mirror(&["Gods", god], HALF + 16_980 + i);
    }
    b.field(&["Governor", "Savings"], HALF + 17_104, Kind::I32);
    if let Some(rank) = usize::try_from(int(17_100)).ok().and_then(|r| RANKS.get(r)) {
        b.info(&["Governor", "Rank"], *rank);
    }
    Some(b.finish(KIND, Checksum::None).with_note(crate::i18n::tr("At every New Year the game limits prosperity to what the city's houses allow.")))
}

// ---------------------------------------------------------------- PKWARE DCL

/// Code lengths, packed as (times - 1) << 4 | length, of the two fixed code tables.
const LENGTH_CODE: [u8; 6] = [2, 35, 36, 53, 38, 23];
const DISTANCE_CODE: [u8; 7] = [2, 20, 53, 230, 247, 151, 248];
/// The shortest run each length symbol stands for, and how many more bits it has.
const RUNS: [(usize, u32); 16] = [(3, 0), (2, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 1), (12, 2), (16, 3), (24, 4), (40, 5), (72, 6), (136, 7), (264, 8)];
const END: usize = 519;

struct Code {
    count: [u16; 14],
    symbols: Vec<u8>,
}

impl Code {
    fn new(packed: &[u8]) -> Self {
        let lengths: Vec<usize> = packed.iter().flat_map(|b| std::iter::repeat_n(usize::from(b & 15), usize::from(b >> 4) + 1)).collect();
        let mut count = [0; 14];
        lengths.iter().for_each(|&l| count[l] += 1);
        let mut symbols: Vec<u8> = (0..lengths.len() as u8).collect();
        symbols.sort_by_key(|&s| lengths[usize::from(s)]);
        Code { count, symbols }
    }
}

struct Bits<'a> {
    d: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<usize> {
        let mut v = 0;
        for i in 0..n {
            v |= usize::from(self.d.get(self.at >> 3)? >> (self.at & 7) & 1) << i;
            self.at += 1;
        }
        Some(v)
    }

    /// Codes are stored with every bit turned over.
    fn symbol(&mut self, code: &Code) -> Option<usize> {
        let (mut value, mut first, mut index) = (0usize, 0usize, 0usize);
        for &count in &code.count[1..] {
            value |= self.take(1)? ^ 1;
            let count = usize::from(count);
            if value < first + count {
                return code.symbols.get(index + (value - first)).map(|&s| usize::from(s));
            }
            index += count;
            first = (first + count) << 1;
            value <<= 1;
        }
        None
    }
}

/// Unpacks "imploded" data with plain (not coded) bytes, the only sort this game writes.
fn explode(d: &[u8], limit: usize) -> Option<Vec<u8>> {
    let &[0, window @ 4..=6, ..] = d else { return None };
    let (lengths, distances) = (Code::new(&LENGTH_CODE), Code::new(&DISTANCE_CODE));
    let mut bits = Bits { d, at: 16 };
    let mut out = Vec::with_capacity(limit);
    loop {
        if bits.take(1)? == 0 {
            out.push(bits.take(8)? as u8);
        } else {
            let (run, more) = RUNS[bits.symbol(&lengths)?];
            let run = run + bits.take(more)?;
            if run == END {
                return Some(out);
            }
            let low = if run == 2 { 2 } else { u32::from(window) };
            let back = (bits.symbol(&distances)? << low) + bits.take(low)? + 1;
            for _ in 0..run {
                out.push(*out.get(out.len().checked_sub(back)?)?);
            }
        }
        if out.len() > limit {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// A save with every packed block stored as it is.
    fn sample() -> Vec<u8> {
        let mut out = vec![];
        for (i, &(size, packed)) in BLOCKS.iter().enumerate() {
            if packed {
                out.extend(RAW.to_le_bytes());
            }
            let mut block = vec![0; size];
            if i == 1 {
                block[0] = 0x66;
            }
            if i == CITY_BLOCK {
                for (o, v) in [(8, 7), (12, 8000), (16, 60), (20, 50), (24, 50), (16_788, 50), (17_100, 6), (17_104, 1212)] {
                    block[HALF + o..HALF + o + 4].copy_from_slice(&i32::to_le_bytes(v));
                }
                block[HALF + 16_980..HALF + 16_990].fill(50);
            }
            out.extend(block);
        }
        out
    }

    #[test]
    fn city_values_read_and_write_back() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view.pointer("/City/Treasury"), Some(&Value::from(8000)));
        assert_eq!(t.view.pointer("/Governor/Rank"), Some(&Value::from("Aedile")));
        t.set("/City/Treasury", Value::from(50_000)).unwrap();
        t.set("/Gods/Mars", Value::from(100)).unwrap();
        assert!(t.set("/Ratings/Peace", Value::from(101)).is_err());
        assert_eq!(t.view.pointer("/City/City mood"), Some(&Value::from(60)));
        assert!(t.editable.get("/City/City mood").is_none() && t.editable.get("/Ratings/Culture").is_none());
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view.pointer("/City/Treasury"), Some(&Value::from(50_000)));
        assert_eq!(back.view.pointer("/Gods/Mars"), Some(&Value::from(100)));
        assert!(!looks(&d[..d.len() - 2000]), "a cut-off save stays closed");
    }

    #[test]
    fn imploded_data_unpacks() {
        // The worked example that goes with the format's published description.
        assert_eq!(explode(&[0x00, 0x04, 0x82, 0x24, 0x25, 0x8f, 0x80, 0x7f], 100).unwrap(), b"AIAIAIAIAIAIA");
        assert!(explode(&[0x00, 0x04, 0x82, 0x24], 100).is_none());
        assert!(explode(&[0x01, 0x04, 0x82, 0x24, 0x25, 0x8f, 0x80, 0x7f], 100).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
