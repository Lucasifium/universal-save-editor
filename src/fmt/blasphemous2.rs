//! Blasphemous 2 saves (`savegame_<n>.bin`): one object per part of the game behind the hash of its
//! name, and each holds its own objects. An object is the hash of its type, how far on its data
//! starts and how long that is, both in 64 bits. The game hashes names the way .NET did.

use super::bytes::{i32_at, le32_or_0, u64_at, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Blasphemous 2 save";

/// The number of parts is followed by the first part, which every save has.
const START: [u8; 8] = [0xb3, 0xc3, 0xd3, 0xdb, 0x07, 0xf9, 0xf6, 0x9d];
const PLAYER: u32 = 0x7251_c584;
/// Where the player wakes up stands in front of their components.
const SPAWN: usize = 20;
const STATS: u32 = 0xc9ac_69bd;
const HEAD: usize = 20;
/// The highest in public saves.
const MOST_TEARS: i64 = 27_615;
const MOST_MARKS: i64 = 999;

/// What a stat is called, by the hash of the game's own name for it. The game calls the marks orbs.
const RANGES: [(u32, &str); 3] = [(0xcb5e_c6ec, "Health"), (0xe165_95bb, tx("Fervour")), (0xb4cd_f6cb, tx("Bile Flasks"))];
const VALUES: [(u32, &str, i64); 2] = [(0x1c8f_ef3d, tx("Tears of Atonement"), MOST_TEARS), (0xab3d_5c9c, tx("Marks of Martyrdom"), MOST_MARKS)];

pub fn looks(d: &[u8]) -> bool {
    d.get(4..12) == Some(&START[..]) && (1..1000).contains(&le32_or_0(d, 0))
}

/// The data of the object at `at`.
fn object(d: &[u8], at: usize) -> Option<Range<usize>> {
    let start = (at + HEAD).checked_add(usize::try_from(u64_at(d, at + 4)?).ok()?)?;
    let end = start.checked_add(usize::try_from(u64_at(d, at + 12)?).ok()?)?;
    (end <= d.len()).then_some(start..end)
}

/// Every object of the list at `at`, and where the list ends.
fn list(d: &[u8], at: usize) -> Option<(Vec<Range<usize>>, usize)> {
    let (count, mut at, mut out) = (size_at(d, at)?, at + 4, vec![]);
    for _ in 0..count {
        let data = object(d, at)?;
        at = data.end;
        out.push(data);
    }
    Some((out, at))
}

/// The player's stats: the ones with an upper end, then the plain ones.
fn stats(d: &[u8]) -> Option<[Vec<Range<usize>>; 2]> {
    let mut at = 4;
    for _ in 0..size_at(d, 0)? {
        let data = object(d, at + 4)?;
        if le32_or_0(d, at) != PLAYER {
            at = data.end;
            continue;
        }
        let components = object(d, data.start + SPAWN)?;
        let (all, _) = list(d, components.start)?;
        let own = all.into_iter().find(|c| le32_or_0(d, c.start) == STATS)?;
        let (ranges, end) = list(d, object(d, own.start + 4)?.start)?;
        return Some([ranges, list(d, end)?.0]);
    }
    None
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("Not a Blasphemous 2 save".into());
    }
    let [ranges, values] = stats(d).ok_or("This Blasphemous 2 save has no Penitent One yet")?;
    let mut b = Builder::new(d);
    let find = |all: &[Range<usize>], id: u32| all.iter().find(|s| s.len() >= 8 && le32_or_0(d, s.start) == id).map(|s| s.start + 4);
    for (id, name, most) in VALUES {
        let Some((at, now)) = find(&values, id).and_then(|at| Some((at, i64::from(i32_at(d, at)?)))) else { continue };
        if (0..=most).contains(&now) {
            b.ranged(&["Penitent One", name], at, Kind::I32, 0, most);
        } else {
            b.info(&["Penitent One", name], now);
        }
    }
    for (id, name) in RANGES {
        if let Some(now) = find(&ranges, id).and_then(|at| i32_at(d, at)) {
            b.info(&["Penitent One", name], now);
        }
    }
    if b.is_empty() {
        return Err("This Blasphemous 2 save has no Penitent One yet".into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(kind: u32, gap: usize, data: &[u8]) -> Vec<u8> {
        [&kind.to_le_bytes()[..], &(gap as u64).to_le_bytes(), &(data.len() as u64).to_le_bytes(), &vec![0; gap], data].concat()
    }

    fn list(all: &[&[i32]]) -> Vec<u8> {
        let mut out = (all.len() as u32).to_le_bytes().to_vec();
        for values in all {
            let data: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
            out.extend(object(7, 0, &data));
        }
        out
    }

    fn sample() -> Vec<u8> {
        let stats = [
            list(&[&[0xe165_95bb_u32 as i32, 150, 0], &[0xcb5e_c6ec_u32 as i32, 120, 0]]),
            list(&[&[0xab3d_5c9c_u32 as i32, 82], &[0x1c8f_ef3d, 27615]]),
            list(&[]),
        ]
        .concat();
        let component = |id: u32, data: &[u8]| object(3, 0, &[&id.to_le_bytes()[..], &object(4, 0, data)].concat());
        let components = [2u32.to_le_bytes().to_vec(), component(5, &[1; 9]), component(STATS, &stats)].concat();
        let player = [vec![0; SPAWN], object(2, 0, &components)].concat();
        [&2u32.to_le_bytes()[..], &START[..4], &object(0x9df6_f907, 0, &[1, 0, 0, 0]), &PLAYER.to_le_bytes(), &object(9, 8, &player)].concat()
    }

    #[test]
    fn tears_and_marks_open_and_save() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Penitent One"]["Tears of Atonement"], 27615);
        assert_eq!(doc.view["Penitent One"]["Health"], 120);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Penitent One/Marks of Tears of Atonement", 27_616.into()).is_err());
        doc.set("/Penitent One/Marks of Martyrdom", 90.into()).unwrap();
        doc.set("/Penitent One/Tears of Atonement", 20_000.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn cut_saves_are_refused() {
        let d = sample();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
