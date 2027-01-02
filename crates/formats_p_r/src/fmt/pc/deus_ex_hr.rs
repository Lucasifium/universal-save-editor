//! Deus Ex: Human Revolution (and the Director's Cut) `GAMER1_4` and the like: one zlib stream
//! of a fixed size. The first number is how much of it is in use; what stands behind that is left
//! over from older saves. Records move, so the experience is looked for by its shape: the points
//! since the last Praxis point, all points, the Praxis points left, and two lists of upgrades.
//! A save made in the middle of a map also holds these numbers as they were at its start.

use super::super::bytes::{le32_or_0, put32, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::tree::TreeDoc;
use flate2::{write::ZlibEncoder, Compression, Decompress, FlushDecompress, Status};
use std::io::Write;

const KIND: &str = "Deus Ex: Human Revolution save";
const HEAD: [u8; 2] = [0x78, 0x9C];
const SIZE: usize = 2_334_720;
/// Every 5,000 points give a Praxis point.
const STEP: u32 = 5000;
const NUMBERS: usize = 20;
const UPGRADES: std::ops::Range<u32> = 70_000..100_000;

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if !d.starts_with(&HEAD) || d.len() < 1000 || d.len() > SIZE {
        return None;
    }
    let mut out = Vec::with_capacity(SIZE + 1);
    let end = Decompress::new(true).decompress_vec(d, &mut out, FlushDecompress::Finish).ok()?;
    (end == Status::StreamEnd && out.len() == SIZE).then_some(out)
}

/// The list of saves holds the size of each file, so a file keeps its size. The game packs less
/// tightly, which leaves room.
fn pack(file: &[u8], save: &[u8]) -> Vec<u8> {
    let mut z = ZlibEncoder::new(Vec::with_capacity(file.len()), Compression::best());
    z.write_all(save).expect("writing to memory");
    let mut out = z.finish().expect("writing to memory");
    // The mark for how tightly it is packed stays the game's.
    out[..2].copy_from_slice(&HEAD);
    out.resize(out.len().max(file.len()), 0);
    out
}

/// The end of a list of upgrades at `at`: how many, then their numbers.
fn upgrades(d: &[u8], at: usize) -> Option<usize> {
    let many = u32_at(d, at).filter(|n| (3..=100).contains(n))? as usize;
    let end = at + 4 + many * 4;
    (at + 4..end).step_by(4).all(|i| u32_at(d, i).is_some_and(|id| UPGRADES.contains(&id))).then_some(end)
}

/// Where the numbers stand, the newest last.
fn places(d: &[u8]) -> Vec<usize> {
    let used = (le32_or_0(d, 0) as usize).min(d.len());
    // The mark in front is 0 or 1 and the points since the last one are below 5,000.
    (4..used.saturating_sub(NUMBERS))
        .filter(|&at| {
            d[at] < 2
                && d[at + 1..at + 4] == [0; 3]
                && le32_or_0(d, at + 4) < STEP
                && le32_or_0(d, at + 8) % STEP == le32_or_0(d, at + 4)
                && upgrades(d, at + 16).and_then(|next| upgrades(d, next)).is_some()
        })
        .map(|at| at + 4)
        .collect()
}

/// All points move with the points since the last Praxis point, and the numbers from the start of
/// the map follow the newest ones.
fn fix(d: &mut Vec<u8>, before: &[u8]) {
    let mut older = places(before);
    let Some(at) = older.pop() else { return };
    if d[at..at + 12] == before[at..at + 12] {
        return;
    }
    let (since, was) = (le32_or_0(d, at), le32_or_0(before, at));
    put32(d, at + 4, (le32_or_0(before, at + 4) - was).saturating_add(since));
    let new = d[at..at + 12].to_vec();
    for at in older {
        d[at..at + 12].copy_from_slice(&new);
    }
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some_and(|d| !places(&d).is_empty())
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = unpack(file).ok_or(ODD)?;
    let at = places(&d).pop().ok_or(ODD)?;
    let mut b = Builder::new(&d);
    b.ranged(&["Player", "Praxis points"], at + 8, Kind::U32, 0, i32::MAX.into());
    b.ranged(&["Player", "XP toward next Praxis point"], at, Kind::U32, 0, i64::from(STEP) - 1);
    b.inside(file, pack);
    Ok(b.finish(KIND, Checksum::Against(fix)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(points: u32, praxis: u32) -> Vec<u8> {
        let mut d = [1, points % STEP, points, praxis, 3, 87233, 87247, 87239, 4, 87304, 87268, 87315, 87254].map(u32::to_le_bytes).concat();
        d.push(0);
        d
    }

    fn a_save() -> Vec<u8> {
        let mut d = 300u32.to_le_bytes().to_vec();
        d.extend([7; 61]);
        d.extend(numbers(12_340, 2));
        d.extend([9; 10]);
        d.extend(numbers(14_990, 1));
        d.resize(400, 0);
        d.extend(numbers(9000, 6));
        d.extend((0..40_000u32).flat_map(|i| i.wrapping_mul(0x9E37_79B1).to_le_bytes()));
        d.resize(SIZE, 0);
        let mut z = ZlibEncoder::new(vec![], Compression::default());
        z.write_all(&d).unwrap();
        z.finish().unwrap()
    }

    #[test]
    fn both_places_change_and_the_file_keeps_its_size() {
        let file = a_save();
        assert!(looks(&file) && !looks(&file[..file.len() - 9]));
        let mut doc = parse(&file).unwrap();
        assert_eq!(doc.view["Player"]["Praxis points"], 1);
        assert_eq!(doc.to_bytes().unwrap(), file);
        doc.set("/Player/Praxis points", 9.into()).unwrap();
        doc.set("/Player/XP toward next Praxis point", 10.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), file.len());
        let d = unpack(&out).unwrap();
        for at in places(&d) {
            assert_eq!((le32_or_0(&d, at + 4), le32_or_0(&d, at + 8)), (10_010, 9));
        }
        assert_eq!(places(&d).len(), 2);
        crate::edit_fuzz::edits_hold(KIND, &file, 10);
    }
}
