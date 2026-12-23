//! Resident Evil 6 (`savedata.bin`): the version, the length of the body, the sum of the body's
//! 32-bit words, a fixed tag, then the body itself.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "Resident Evil 6 save";

const SIZE: usize = 39_416;
const VERSION: u32 = 0x1207_1801;
const BODY: usize = 0x18;
const POINTS: usize = 0x70C;
const MOST: i64 = 9_999_999;

fn sum(d: &[u8]) -> u32 {
    d[BODY..].chunks_exact(4).fold(0, |a, w| a.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])))
}

fn seal(d: &mut Vec<u8>) {
    let s = sum(d);
    d[8..12].copy_from_slice(&s.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let ours = d.len() == SIZE && u32_at(d, 0) == Some(VERSION) && u32_at(d, 4) == Some(SIZE as u32);
    if !ours || u32_at(d, 8) != Some(sum(d)) {
        return None;
    }
    let mut b = Builder::new(d);
    b.ranged(&["Skill points"], POINTS, Kind::U32, 0, MOST)?;
    let [year, month, day, hour, minute] = [0x20, 0x24, 0x28, 0x2C, 0x30].map(|at| u32_at(d, at).unwrap_or(0));
    b.info(&["Saved"], format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}"));
    Some(b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..4].copy_from_slice(&VERSION.to_le_bytes());
        d[4..8].copy_from_slice(&(SIZE as u32).to_le_bytes());
        for (at, v) in [(0x20, 2013u32), (0x24, 4), (0x28, 8), (0x2C, 18), (0x30, 59), (POINTS, 79_000)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        seal(&mut d);
        d
    }

    #[test]
    fn changes_the_skill_points() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view, json!({"Skill points": 79_000, "Saved": "2013-04-08 18:59"}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Skill points", json!(MOST + 1)).is_err());
        doc.set("/Skill points", json!(MOST)).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view["Skill points"], json!(MOST));
        assert_eq!(new[POINTS + 4..], d[POINTS + 4..]);
    }

    #[test]
    fn leaves_other_files_alone() {
        let mut d = save();
        assert!(parse(&d[..SIZE - 4]).is_none());
        d[POINTS] ^= 1;
        assert!(parse(&d).is_none());
    }
}
