//! Gravity Rush 2 (PlayStation 4) `data0001.bin`: "ggdL", the date, the file's length and the
//! number of nodes, then sixteen bytes per node in the order a tree is read: where its name is,
//! its type, its value (or how many nodes a group holds) and the FNV-1a hash of the name. There's
//! no checksum.

use super::bytes::le32_or_0;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Gravity Rush 2 save";

const HEADER: usize = 0x10;
const NODE: usize = 0x10;
const GROUP: u32 = 8;
const NUMBER: u32 = 9;
/// Only the lowest byte of the value counts.
const TRUTH: u32 = 12;

fn node(d: &[u8], i: usize, field: usize) -> u32 {
    le32_or_0(d, HEADER + i * NODE + field * 4)
}

fn count(d: &[u8]) -> usize {
    (le32_or_0(d, 12) as usize).min(d.len() / NODE)
}

fn is_named(d: &[u8], i: usize, name: &str) -> bool {
    let at = node(d, i, 0) as usize;
    d.get(at..).is_some_and(|t| t.starts_with(name.as_bytes()) && t.get(name.len()) == Some(&0))
}

/// The node after `i` and everything in it.
fn next(d: &[u8], i: usize, end: usize) -> usize {
    let (mut i, mut left) = (i, 1usize);
    while left > 0 && i < end {
        left -= 1;
        if node(d, i, 1) == GROUP {
            left = left.saturating_add(node(d, i, 2) as usize);
        }
        i += 1;
    }
    i
}

/// Where the value at this path is.
fn find(d: &[u8], path: &[&str], kind: u32) -> Option<usize> {
    let (mut i, mut end) = (0, count(d));
    for (step, name) in path.iter().enumerate() {
        while i < end && !is_named(d, i, name) {
            i = next(d, i, end);
        }
        if i >= end {
            return None;
        }
        if step + 1 < path.len() {
            if node(d, i, 1) != GROUP {
                return None;
            }
            end = next(d, i, end);
            i += 1;
        }
    }
    (node(d, i, 1) == kind).then_some(HEADER + i * NODE + 8)
}

const GEMS: [&str; 3] = ["GemInfo", "PreciousGemNum", "Lo"];

pub fn looks(d: &[u8]) -> bool {
    let nodes = le32_or_0(d, 12) as usize;
    d.starts_with(b"ggdL") && le32_or_0(d, 8) as usize == d.len() && nodes > 0 && nodes < d.len() / NODE && node(d, 0, 0) as usize >= HEADER + nodes * NODE && find(d, &GEMS, NUMBER).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let gems = find(d, &GEMS, NUMBER).filter(|_| looks(d)).ok_or(problem!(OtherFile, "not a Gravity Rush 2 save"))?;
    let mut b = Builder::new(d);
    // From 65,536 on, the number goes on in a second one.
    let more = find(d, &["GemInfo", "PreciousGemNum", "Hi"], NUMBER).map_or(0.0, |at| f32::from_bits(le32_or_0(d, at)));
    if more == 0.0 {
        b.ranged(&["Status", "Precious Gems"], gems, Kind::F32Int, 0, 65_535);
    }
    for (name, key) in [("Music volume", "VolumeBGM"), ("Sound effects volume", "VolumeSE")] {
        if let Some(at) = find(d, &["Option", key], NUMBER) {
            b.ranged(&["Status", name], at, Kind::PercentF32, 0, 100);
        }
    }
    for i in 1..=8 {
        if let Some(at) = find(d, &["Mine", &format!("UnlockMine0{i}")], TRUTH) {
            b.tick(&["Mining sites", &format!("Site {i}"), tx("Open")], at, Kind::U8, 0);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let nodes = [
            ("Option", GROUP, 2),
            ("VolumeBGM", NUMBER, 0.6f32.to_bits()),
            ("Lo", NUMBER, 5f32.to_bits()),
            ("GemInfo", GROUP, 2),
            ("PreciousGemNum", GROUP, 2),
            ("Lo", NUMBER, 163f32.to_bits()),
            ("Hi", NUMBER, 0),
            ("TotalPreciousGemNum", GROUP, 1),
            ("Lo", NUMBER, 900f32.to_bits()),
            ("Mine", GROUP, 2),
            ("UnlockMine01", TRUTH, 0xEDB8_9301),
            ("UnlockMine02", TRUTH, 0xEDB8_9300),
        ];
        let mut names = vec![];
        let mut d = b"ggdL\x01\0\0\0".to_vec();
        d.extend([0; 4]);
        d.extend((nodes.len() as u32).to_le_bytes());
        for (name, kind, value) in nodes {
            for n in [(HEADER + nodes.len() * NODE + names.len()) as u32, kind, value, 0] {
                d.extend(n.to_le_bytes());
            }
            names.extend(name.bytes());
            names.push(0);
        }
        d.extend(names);
        let size = d.len() as u32;
        d[8..12].copy_from_slice(&size.to_le_bytes());
        d
    }

    #[test]
    fn finds_the_values_by_name() {
        let d = sample();
        assert!(looks(&d) && !super::super::gravity_rush::looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Status"], serde_json::json!({"Precious Gems": 163, "Music volume": 60.0}));
        assert_eq!((&doc.view["Mining sites"]["Site 1"]["Open"], &doc.view["Mining sites"]["Site 2"]["Open"]), (&true.into(), &false.into()));
        doc.set("/Status/Precious Gems", 9000.into()).unwrap();
        doc.set("/Mining sites/Site 2/Open", true.into()).unwrap();
        assert!(doc.set("/Status/Precious Gems", 65_536.into()).is_err());
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.len(), d.len());
        assert_eq!(parse(&new).unwrap().view, doc.view);
    }

    #[test]
    fn damage_is_refused() {
        let d = sample();
        for i in 0..d.len() {
            assert!(!looks(&d[..i]));
            let mut bad = d.clone();
            bad[i] = 0xFF;
            let _ = parse(&bad);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("gravity rush 2", &sample(), 30);
    }
}
