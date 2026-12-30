//! Gravity Rush (PlayStation Vita) saves. The file is a tree in the order it is read: "ggdL", the
//! length and the number of nodes, then sixteen bytes per node: its type, where its value is, how
//! long that is (or how many nodes a group holds) and the FNV-1a hash of its name. There's no
//! checksum. Shown are the numbers whose names are known.

use super::bytes::le32_or_0;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Gravity Rush save";

const HEADER: usize = 0x10;
const NODE: usize = 0x10;
const GROUP: u32 = 0;
const NUMBER: u32 = 1;

const fn hash(name: &str) -> u32 {
    let (name, mut h, mut i) = (name.as_bytes(), 0x811C_9DC5u32, 0);
    while i < name.len() {
        h = (h ^ name[i] as u32).wrapping_mul(0x0100_0193);
        i += 1;
    }
    h
}

const GEMS: u32 = hash("Gems");
/// The gems Kat carries, the number the list of saves shows as well.
const CARRIED: u32 = 0x99F4_F957;

/// Where the number called `name` in the first group called `group` is.
fn number(d: &[u8], group: u32, name: u32) -> Option<usize> {
    let node = |i: usize, field: usize| le32_or_0(d, HEADER + i * NODE + field * 4);
    let count = le32_or_0(d, 12) as usize;
    let first = (0..count).find(|i| node(*i, 0) == GROUP && node(*i, 3) == group)?;
    let i = (first + 1..=first + node(first, 2) as usize).take_while(|i| *i < count).find(|i| node(*i, 0) == NUMBER && node(*i, 3) == name && node(*i, 2) == 4)?;
    let at = node(i, 1) as usize;
    (at >= HEADER + count * NODE && at + 4 <= d.len()).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"ggdL") && le32_or_0(d, 8) as usize <= d.len() && (le32_or_0(d, 12) as usize) < d.len() / NODE && number(d, GEMS, CARRIED).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let gems = number(d, GEMS, CARRIED).filter(|_| looks(d)).ok_or("not a Gravity Rush save")?;
    let mut b = Builder::new(d);
    // The highest in public saves.
    b.ranged(&["Status", "Precious Gems", "Value"], gems, Kind::F32Int, 0, 2581);
    for (name, key) in [("Music volume", hash("VolumeBGM")), ("Sound volume", hash("VolumeSE"))] {
        if let Some(at) = number(d, hash("Option"), key) {
            b.ranged(&["Status", name, "Value"], at, Kind::PercentF32, 0, 100);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let nodes = [(GROUP, 2, GEMS), (NUMBER, 4, hash("total")), (NUMBER, 4, CARRIED), (GROUP, 1, hash("Option")), (NUMBER, 4, hash("VolumeBGM"))];
        let values = HEADER + nodes.len() * NODE;
        let mut d = b"ggdL".to_vec();
        for n in [0, (values + 12) as u32, nodes.len() as u32] {
            d.extend(n.to_le_bytes());
        }
        let mut at = values as u32;
        for (kind, length, name) in nodes {
            for n in [kind, if kind == NUMBER { at } else { 0 }, length, name] {
                d.extend(n.to_le_bytes());
            }
            at += if kind == NUMBER { 4 } else { 0 };
        }
        for v in [900f32, 250.0, 0.6] {
            d.extend(v.to_le_bytes());
        }
        d
    }

    #[test]
    fn finds_the_gems_by_name() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Status"]["Precious Gems"]["Value"], 250);
        assert_eq!(doc.view["Status"]["Music volume"]["Value"], 60.0);
        doc.set("/Status/Precious Gems/Value", 2500.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.len(), d.len());
        assert_eq!(parse(&new).unwrap().view, doc.view);
        assert!(!looks(&d[..0x60]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("gravity rush", &sample(), 30);
    }
}
