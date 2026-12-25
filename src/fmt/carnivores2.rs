//! Carnivores 2 hunters (`trophy00.sav` to `trophy05.sav`, 1,632 bytes): the hunter's name in
//! 128 bytes, a registration number that is 0, the points and the rank, then the shots, hits,
//! distance and time of the last hunt and of all hunts, 24 places for trophies and the options.
//! No checksum.

use super::bytes::le32;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Carnivores 2 save";
const SIZE: usize = 1632;
const NAME: usize = 128;
const POINTS: usize = 0x84;
const RANK: usize = 0x88;
const LAST_HUNT: usize = 0x8c;
const ALL_HUNTS: usize = 0x9c;
const TROPHIES: usize = 0xac;
const TROPHY: usize = 56;
const PLACES: usize = 24;
const MOST_POINTS: i64 = 1_000_000;

/// The rank the game gives a score, which it writes next to the points every time it saves.
fn rank(points: u32) -> u32 {
    u32::from(points >= 100) + u32::from(points >= 300)
}

fn set_rank(d: &mut Vec<u8>) {
    let rank = rank(le32(d, POINTS));
    d[RANK..RANK + 4].copy_from_slice(&rank.to_le_bytes());
}

fn float(d: &[u8], at: usize) -> f32 {
    f32::from_bits(le32(d, at))
}

/// Shots, hits, distance and time that fit together.
fn is_hunt(d: &[u8], at: usize) -> bool {
    let sane = |at| (0.0..1e9).contains(&float(d, at));
    le32(d, at) < 1_000_000 && le32(d, at + 4) < 1_000_000 && sane(at + 8) && sane(at + 12)
}

/// A trophy, or an empty place, which is all zeros.
fn is_trophy(t: &[u8]) -> bool {
    let day = le32(t, 28);
    t.iter().all(|&b| b == 0) || (le32(t, 0) < 64 && le32(t, 4) < 32 && day > 0 && (0.1..10.0).contains(&float(t, 32)) && (0.0..10_000.0).contains(&float(t, 36)) && t[40..].iter().all(|&b| b == 0))
}

fn name(d: &[u8]) -> Option<String> {
    let end = d[..NAME].iter().position(|&b| b == 0)?;
    (end > 0 && d[..end].iter().all(|&b| b >= b' ')).then(|| d[..end].iter().map(|&b| b as char).collect())
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE
        && name(d).is_some()
        && le32(d, NAME) == 0
        && le32(d, POINTS) as i64 <= MOST_POINTS
        && le32(d, RANK) < 3
        && is_hunt(d, LAST_HUNT)
        && is_hunt(d, ALL_HUNTS)
        && d[TROPHIES..TROPHIES + TROPHY * PLACES].chunks_exact(TROPHY).all(is_trophy)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("Not a Carnivores 2 hunter.".into());
    }
    let mut b = Builder::new(d);
    b.info(&["Name"], name(d));
    b.ranged(&["Hunter", "Points"], POINTS, Kind::U32, 0, MOST_POINTS);
    b.info(&["Hunter", tx("Shots")], le32(d, ALL_HUNTS));
    b.info(&["Hunter", "Hits"], le32(d, ALL_HUNTS + 4));
    let trophies = d[TROPHIES..TROPHIES + TROPHY * PLACES].chunks_exact(TROPHY).filter(|t| t.iter().any(|&b| b != 0));
    b.info(&["Hunter", "Trophies"], trophies.count());
    // A rank that does not follow from the points is left as it is.
    let follows = le32(d, RANK) == rank(le32(d, POINTS));
    Ok(b.finish(KIND, if follows { Checksum::Custom(set_rank) } else { Checksum::None }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..6].copy_from_slice(b"Player");
        let mut put = |at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(POINTS, 346);
        put(RANK, 2);
        put(ALL_HUNTS, 139);
        put(ALL_HUNTS + 4, 24);
        put(ALL_HUNTS + 8, 29_298.0f32.to_bits());
        put(ALL_HUNTS + 12, 1_826.5f32.to_bits());
        for (i, v) in [7, 2, 3, 0, 0, 6, 2_098_205_709, 14_345, 1.439f32.to_bits(), 11.9f32.to_bits()].into_iter().enumerate() {
            put(TROPHIES + i * 4, v);
        }
        d
    }

    #[test]
    fn points_change_and_the_record_is_shown() {
        let raw = sample();
        let mut doc = crate::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view["Hunter"], json!({"Points": 346, "Shots": 139, "Hits": 24, "Trophies": 1}));
        doc.set("/Hunter/Points", json!(5000)).unwrap();
        assert!(doc.set("/Hunter/Points", json!(-1)).is_err());
        assert!(!doc.editable.contains_key("/Hunter/Shots"));
        let out = doc.to_bytes().unwrap();
        assert_eq!(le32(&out, POINTS), 5000);
        assert_eq!(out[..POINTS], raw[..POINTS]);
        assert_eq!(out[POINTS + 4..], raw[POINTS + 4..]);
        doc.set("/Hunter/Points", json!(50)).unwrap();
        assert_eq!(le32(&doc.to_bytes().unwrap(), RANK), 0);
    }

    #[test]
    fn other_files_are_left_alone() {
        for (at, v) in [(0, 0), (NAME, 1), (RANK, 9), (TROPHIES + 45, 1), (TROPHIES + TROPHY, 5)] {
            let mut d = sample();
            d[at] = v;
            assert!(!looks(&d), "{at}");
        }
        assert!(!looks(&sample()[..SIZE - 1]));
        assert!(!looks(&[0; SIZE]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("trophy00.sav", &sample(), 20);
    }
}
