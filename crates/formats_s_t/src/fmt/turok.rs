//! Turok: Dinosaur Hunter (remaster), `save_NN.sav`: a table of offsets, then values that each
//! carry their type and count. The meaning of the plain numbers comes from a series of saves:
//! guns that share ammunition (the two shotguns, the pistol and the rifle, the energy guns)
//! always hold equal counts, and life force tokens turn into a life at a hundred. No checksum.

use super::bytes::{size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Turok: Dinosaur Hunter save";
const PARTS: usize = 23;
/// Part, type and count of the values used here.
const TOKENS: (usize, u32, u32) = (9, 4, 1);
const LIVES: (usize, u32, u32) = (10, 4, 1);
const GUNS: (usize, u32, u32) = (17, 1, 14);
const AMMO: (usize, u32, u32) = (18, 4, 28);
/// The guns told apart by their ammunition, after the knife.
const GUN: [&str; 8] = ["Tek bow", "Pistol", "Shotgun", "Automatic shotgun", "Assault rifle", "Pulse rifle", "Minigun", "Grenade launcher"];
/// Ammunition, the most the saves hold with a backpack, and every count that holds it.
const SHOTS: [(&str, i64, &[usize]); 8] = [
    ("Arrows", 30, &[2]),
    ("Tek arrows", 15, &[3]),
    ("Bullets", 200, &[4, 10]),
    ("Shells", 40, &[6, 8]),
    ("Explosive shells", 20, &[7, 9]),
    ("Energy cells", 100, &[12, 18, 22]),
    ("Minigun rounds", 500, &[14]),
    ("Grenades", 30, &[16]),
];

/// Where a part's values start, when it is of the right type and size.
fn part(d: &[u8], (i, ty, n): (usize, u32, u32)) -> Option<usize> {
    let at = size_at(d, 4 + 4 * i)?;
    (u32_at(d, at) == Some(ty) && u32_at(d, at.checked_add(4)?) == Some(n)).then_some(at + 8).filter(|at| at + (ty * n) as usize <= d.len())
}

pub fn looks(d: &[u8]) -> bool {
    let start = u32_at(d, 0) == Some(PARTS as u32) && u32_at(d, 4) == Some(0x68) && part(d, (1, 26, 1)).is_some();
    start && [TOKENS, LIVES, GUNS, AMMO].into_iter().all(|p| part(d, p).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (true, Some(tokens), Some(lives), Some(guns), Some(ammo)) = (looks(d), part(d, TOKENS), part(d, LIVES), part(d, GUNS), part(d, AMMO)) else {
        return Err(problem!(OtherFile, "not a Turok save").into());
    };
    let mut b = Builder::new(d);
    b.ranged(&["Turok", "Lives"], lives, Kind::U32, 0, 99);
    b.ranged(&["Turok", "Life force"], tokens, Kind::U32, 0, 99);
    for (name, most, places) in SHOTS {
        let path = ["Ammo", name];
        let now = u32_at(d, ammo + 4 * places[0]).unwrap_or(0);
        b.ranged(&path, ammo + 4 * places[0], Kind::U32, 0, most.max(now.into()));
        for i in places[1..].iter().filter(|i| u32_at(d, ammo + 4 * **i) == Some(now)) {
            b.mirror(&path, ammo + 4 * i);
        }
    }
    for (i, name) in GUN.iter().enumerate() {
        b.field(&["Weapons", name], guns + 1 + i, Kind::B8);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut parts = vec![vec![2u32, 1, 0]; PARTS];
        parts[0] = vec![26, 1, 0, 0, 0, 0, 0, 0, 0];
        parts[1] = parts[0].clone();
        parts[9] = vec![4, 1, 26];
        parts[10] = vec![4, 1, 5];
        parts[17] = vec![1, 14, 0x0101_0101, 1, 0, 0];
        let mut ammo = vec![4, 28];
        ammo.extend([0, 0, 12, 3, 50, 0, 9, 4, 9, 4, 50, 0, 70, 0, 0, 0, 0, 0, 70, 0, 0, 0, 70, 0, 0, 0, 0, 0]);
        parts[18] = ammo;
        let mut d = (PARTS as u32).to_le_bytes().to_vec();
        let mut at = 0x68;
        for p in &parts {
            d.extend((at as u32).to_le_bytes());
            at += 4 * p.len();
        }
        d.resize(0x68, 0);
        for p in &parts {
            d.extend(p.iter().flat_map(|n| n.to_le_bytes()));
        }
        d
    }

    #[test]
    fn guns_that_share_ammunition_change_together() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Turok"], serde_json::json!({"Lives": 5, "Life force": 26}));
        doc.set("/Ammo/Shells", 40.into()).unwrap();
        doc.set("/Weapons/Minigun", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let ammo = part(&out, AMMO).unwrap();
        assert_eq!((u32_at(&out, ammo + 24), u32_at(&out, ammo + 32)), (Some(40), Some(40)));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in 0..d.len() {
            let _ = parse(&d[..at]);
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
