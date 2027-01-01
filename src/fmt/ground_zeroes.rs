//! Metal Gear Solid V: Ground Zeroes (PC, `MGSV_GZ_Save_Data_GL_EN0` and `1`), as it is after
//! decryption (see `mgsv`): a fixed layout behind an MD5 and the marker `gzwin`. The records of
//! the missions come first, eight places for normal and eight for hard, of which seven are used.
//! A record holds the best score and the parts it is the sum of, how often the mission was played
//! and cleared, and the best times in milliseconds.

use super::bytes::{put32, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Metal Gear Solid V: Ground Zeroes save";
const SIZE: usize = 69_696;
const RECORDS: usize = 0x40;
const RECORD: usize = 0x250;
/// The missions in the order of the file, by the number each record starts with.
const MISSIONS: [(u32, &str); 7] = [
    (20010, "Ground Zeroes"),
    (20040, "Intel Operative Rescue"),
    (20020, "Eliminate the Renegade Threat"),
    (20030, "Classified Intel Acquisition"),
    (20050, "Destroy the Anti-Air Emplacements"),
    (20060, "Déjà Vu"),
    (20070, "Jamais Vu"),
];
const HARD: usize = 0x08;
const SCORE: usize = 0x0C;
const PLAYED: usize = 0x14;
const CLEARED: usize = 0x18;
const BEST_TIME: usize = 0x44;
/// A best time of its own kind (0 when there is none), and the time of the run with the best score.
const OTHER_TIMES: [usize; 2] = [0x48, 0x1F8];
/// What the best score is made of: first the part for the time taken.
const PARTS: usize = 0x214;
const PART_COUNT: usize = 9;
const MOST_SCORE: i64 = 99_999;

/// Every record with its mission and whether it is the hard one.
fn records() -> impl Iterator<Item = (usize, u32, &'static str, bool)> {
    [false, true].into_iter().flat_map(|hard| MISSIONS.iter().enumerate().map(move |(i, (id, name))| (RECORDS + (i + 8 * usize::from(hard)) * RECORD, *id, *name, hard)))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[16..].starts_with(b"gzwin\0") && records().all(|(at, id, _, hard)| [0, id].contains(&u32_at(d, at).unwrap_or(1)) && u32_at(d, at + HARD).is_some_and(|h| h <= u32::from(hard)))
}

fn parts(d: &[u8], at: usize) -> i64 {
    (0..PART_COUNT).filter_map(|i| u32_at(d, at + PARTS + i * 4)).map(|n| i64::from(n as i32)).sum()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Ground Zeroes save").into());
    }
    let get = |at: usize| u32_at(d, at).map_or(0, i64::from);
    let mut b = Builder::new(d);
    for (at, id, name, hard) in records() {
        let score = get(at + SCORE);
        if get(at) != i64::from(id) || get(at + CLEARED) == 0 {
            continue;
        }
        let group = if hard { "Hard" } else { "Normal" };
        // The part for the time takes the difference, so the others are the least there is.
        let rest = score - get(at + PARTS);
        if parts(d, at) == score && (0..=MOST_SCORE).contains(&score) {
            b.ranged(&[group, name, "Best score"], at + SCORE, Kind::I32, rest.clamp(0, score), MOST_SCORE);
        } else {
            b.info(&[group, name, "Best score"], score);
        }
        let time = get(at + BEST_TIME);
        // No other time of the record is faster than the best one.
        let most = OTHER_TIMES.iter().map(|t| get(at + t)).filter(|t| *t > 0).min().unwrap_or(time);
        if time > 0 && time <= most {
            b.ranged(&[group, name, "Best time (ms)"], at + BEST_TIME, Kind::I32, 1, most);
        }
        b.info(&[group, name, "Played"], get(at + PLAYED));
        b.info(&[group, name, "Cleared"], get(at + CLEARED));
    }
    if b.is_empty() {
        return Err(problem!(Missing, "no mission was cleared in this save").into());
    }
    Ok(b.finish(KIND, Checksum::Touched(keep_parts)))
}

/// Keeps the parts of a score that was changed adding up to it.
fn keep_parts(d: &mut Vec<u8>, touched: &[usize]) {
    for (at, ..) in records().filter(|r| touched.contains(&(r.0 + SCORE))) {
        let (Some(score), Some(time)) = (u32_at(d, at + SCORE), u32_at(d, at + PARTS)) else { continue };
        let time = i64::from(time as i32) + i64::from(score) - parts(d, at);
        put32(d, at + PARTS, time as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[16..21].copy_from_slice(b"gzwin");
        for (n, (at, id, _, hard)) in records().enumerate() {
            put32(&mut d, at, id);
            put32(&mut d, at + HARD, u32::from(hard));
            if n % 3 == 0 {
                for (o, v) in [(SCORE, 56_670), (PLAYED, 4), (CLEARED, 3), (BEST_TIME, 204_097), (0x48, 222_591), (0x1F8, 222_591), (PARTS, 39_670), (PARTS + 4, 17_400), (PARTS + 8, -400i32 as u32)] {
                    put32(&mut d, at + o, v);
                }
            }
        }
        d
    }

    #[test]
    fn a_new_score_keeps_its_parts() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Normal/Ground Zeroes/Best score").unwrap(), 56_670);
        assert!(doc.view.pointer("/Normal/Intel Operative Rescue").is_none());
        assert!(doc.set("/Normal/Ground Zeroes/Best score", 16_999.into()).is_err());
        assert!(doc.set("/Normal/Ground Zeroes/Best time (ms)", 222_592.into()).is_err());
        doc.set("/Normal/Ground Zeroes/Best score", 60_000.into()).unwrap();
        doc.set("/Normal/Ground Zeroes/Best time (ms)", 100_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parts(&out, RECORDS), 60_000);
        assert_eq!(u32_at(&out, RECORDS + PARTS), Some(43_000));
        assert_eq!(parse(&out).unwrap().view.pointer("/Normal/Ground Zeroes/Best time (ms)").unwrap(), 100_000);
    }

    #[test]
    fn other_files_are_refused() {
        let d = save();
        assert!(!looks(&d[..SIZE - 1]));
        let mut bad = d.clone();
        put32(&mut bad, RECORDS + RECORD, 20_020);
        assert!(!looks(&bad));
        // A save from before the first mission was cleared has nothing to show.
        let mut new = vec![0; SIZE];
        new[16..21].copy_from_slice(b"gzwin");
        assert!(parse(&new).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
