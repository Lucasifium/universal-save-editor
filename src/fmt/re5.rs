//! Resident Evil 5 (Steam) `savedata.bin`: XORed in 8-byte blocks, each block with the encrypted
//! block before it (the first with a fixed key), and a 32-bit sum of the data at 0x08.
//!
//! The key, the sum's two ranges, where the money and exchange points are kept and the
//! Bonus Features bit sets are as published by RE5-Save-Editor (shinneider, MIT). The old Games for Windows Live save is a
//! different, signed file and isn't read here.

use crate::tree::{Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "Resident Evil 5 save";
const KEY: [u8; 8] = [0x00, 0x21, 0x11, 0x08, 0xC0, 0x4B, 0x00, 0x00];
const SUM_AT: usize = 0x08;
const MONEY: usize = 0x194;
const POINTS: usize = 0x198;
const MIN_LEN: usize = 0x3BB0 + 0x5C0 * 4;

/// Bonus Features bought with exchange points: `(group, offset, names from bit 0 up)`.
/// Each set fills exactly its bits in a save with everything bought. The figures (a 64-bit
/// set at 0x138) are left out: a finished save has one bit more than the published list.
const BONUS: [(&str, usize, &[&str]); 5] = [
    ("Chris's costumes", 0x124, &["BSAA", "Safari", "S.T.A.R.S.", "Warrior"]),
    ("Sheva's costumes", 0x128, &["BSAA", "Clubbin'", "Tribal", "Business"]),
    ("Screen filters", 0x12C, &["Default", "Classic", "Retro", "Noise"]),
    (
        "Infinite ammo",
        0x130,
        &[
            "M92F", "H&K P8", "SIG P226", "M93R", "Ithaca M37", "M3", "Jail Breaker", "Hydra", "VZ61", "AK-74", "H&K MP5",
            "SIG 556", "S75", "Dragunov SVD", "H&K PSG-1", "S&W M29", "L. Hawk", "S&W M500", "Rocket launcher",
        ],
    ),
    (
        "Library files",
        0x134,
        &[
            "History of Resident Evil", "BSAA", "Majini", "Chris Redfield", "Sheva Alomar", "Ricardo Irving", "Ndipaya Tribe",
            "U-8", "Tricell", "Jill Valentine", "Excella Gionne", "Albert Wesker",
        ],
    ),
];

/// Where an editable leaf lives: money and points are whole values, the rest single bits.
fn leaf(id: usize) -> (usize, Option<u32>) {
    match id {
        0 => (MONEY, None),
        1 => (POINTS, None),
        _ => {
            let mut i = id - 2;
            for (_, at, names) in BONUS {
                if i < names.len() {
                    return (at, Some(1 << i));
                }
                i -= names.len();
            }
            unreachable!("no such leaf")
        }
    }
}

fn decode(d: &[u8]) -> Vec<u8> {
    let mut key = KEY;
    let mut out = Vec::with_capacity(d.len());
    for blk in d.chunks(8) {
        out.extend(blk.iter().zip(key).map(|(a, b)| a ^ b));
        if blk.len() == 8 {
            key.copy_from_slice(blk);
        }
    }
    out
}

fn encode(p: &[u8]) -> Vec<u8> {
    let mut key = KEY;
    let mut out = Vec::with_capacity(p.len());
    for blk in p.chunks(8) {
        let enc: Vec<u8> = blk.iter().zip(key).map(|(a, b)| a ^ b).collect();
        if enc.len() == 8 {
            key.copy_from_slice(&enc);
        }
        out.extend(enc);
    }
    out
}

fn u32at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

fn sum(p: &[u8]) -> u32 {
    let add = |r: u32, from: usize, n: usize| (0..n).fold(r, |r, i| r.wrapping_add(u32at(p, from + i * 4)));
    add(add(0, 0x10, 0xEE7), 0x3BB0, 0x5C0)
}

/// The decrypted save, if this is one.
fn open(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < MIN_LEN || d.len() % 8 != 0 {
        return None;
    }
    // The year at 0x10 needs only the first blocks: tested before the whole file is decoded.
    if !(2009..2100).contains(&u32at(&decode(&d[..0x18]), 0x10)) {
        return None;
    }
    let p = decode(d);
    (u32at(&p, SUM_AT) == sum(&p) && (2009..2100).contains(&u32at(&p, 0x10))).then_some(p)
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

#[derive(Clone, Debug)]
struct B(Vec<u8>);

impl Backend for B {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut plain = self.0.clone();
        for (id, v) in changes {
            let (at, bit) = leaf(*id);
            let n = match bit {
                None => v.as_u64().filter(|n| *n <= u32::MAX as u64).ok_or("Must be a whole number")? as u32,
                Some(b) => {
                    let on = v.as_bool().ok_or("Must be on or off")?;
                    let cur = u32at(&plain, at);
                    if on { cur | b } else { cur & !b }
                }
            };
            plain[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        let s = sum(&plain);
        plain[SUM_AT..SUM_AT + 4].copy_from_slice(&s.to_le_bytes());
        Ok(encode(&plain))
    }
    fn check(&self, id: usize, v: &Value) -> Result<(), String> {
        if leaf(id).1.is_some() {
            return v.as_bool().map(|_| ()).ok_or_else(|| "Must be on or off".into());
        }
        match v.as_u64() {
            Some(n) if n <= 99_999_999 => Ok(()),
            _ => Err("Must be a whole number from 0 to 99,999,999".into()),
        }
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let p = open(d)?;
    let t: Vec<u32> = (0..6).map(|i| u32at(&p, 0x10 + i * 4)).collect();
    let mut m = Map::new();
    m.insert("Money".into(), Value::from(u32at(&p, MONEY)));
    m.insert("Exchange points".into(), Value::from(u32at(&p, POINTS)));
    m.insert("Saved".into(), Value::String(format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", t[0], t[1], t[2], t[3], t[4], t[5])));
    let mut root = Map::new();
    root.insert("Save".into(), Value::Object(m));
    let mut edit = HashMap::from([("/Save/Money".to_string(), 0usize), ("/Save/Exchange points".to_string(), 1)]);
    let mut id = 2;
    for (group, at, names) in BONUS {
        let bits = u32at(&p, at);
        let mut g = Map::new();
        for (i, name) in names.iter().enumerate() {
            g.insert((*name).into(), Value::Bool(bits & (1 << i) != 0));
            edit.insert(format!("/{group}/{}", name.replace('~', "~0").replace('/', "~1")), id);
            id += 1;
        }
        root.insert(group.into(), Value::Object(g));
    }
    let mut doc = TreeDoc::new(Value::Object(root), edit, KIND, Box::new(B(p)));
    doc.note = Some(crate::i18n::tx("Resident Evil 5 save: decrypted for you, with its checksum made again when you save.").into());
    Some(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut p = vec![0u8; MIN_LEN + 8];
        p[0x10..0x14].copy_from_slice(&2026u32.to_le_bytes());
        p[MONEY..MONEY + 4].copy_from_slice(&5000u32.to_le_bytes());
        p[0x3BB0 + 40] = 9;
        let s = sum(&p);
        p[SUM_AT..SUM_AT + 4].copy_from_slice(&s.to_le_bytes());
        encode(&p)
    }

    #[test]
    fn round_trip_and_edit() {
        let d = sample();
        assert_eq!(decode(&encode(&decode(&d))), decode(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Money").unwrap(), 5000);
        doc.set("/Save/Money", Value::from(999_999)).unwrap();
        doc.set("/Save/Exchange points", Value::from(123_456)).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Save/Money").unwrap(), 999_999);
        assert_eq!(back.view.pointer("/Save/Exchange points").unwrap(), 123_456);
        assert!(!looks(&[0u8; 64]));
    }

    #[test]
    fn bonus_features_are_bits() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Infinite ammo/M92F").unwrap(), false);
        doc.set("/Infinite ammo/M92F", Value::Bool(true)).unwrap();
        doc.set("/Infinite ammo/Rocket launcher", Value::Bool(true)).unwrap();
        doc.set("/Sheva's costumes/Clubbin'", Value::Bool(true)).unwrap();
        doc.set("/Library files/Albert Wesker", Value::Bool(true)).unwrap();
        assert!(doc.set("/Infinite ammo/M3", Value::from(1)).is_err());
        let out = doc.to_bytes().unwrap();
        let p = open(&out).unwrap();
        assert_eq!(u32at(&p, 0x130), 1 | 1 << 18);
        assert_eq!(u32at(&p, 0x128), 2);
        assert_eq!(u32at(&p, 0x134), 1 << 11);
        assert_eq!(u32at(&p, MONEY), 5000);
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Infinite ammo/Rocket launcher").unwrap(), true);
        assert_eq!(back.view.pointer("/Infinite ammo/M3").unwrap(), false);
    }

    /// RE5_SAMPLE: a real Steam save with every Bonus Feature bought reads every flag on and
    /// writes back byte for byte.
    #[test]
    #[ignore]
    fn public_sample() {
        let Ok(f) = std::env::var("RE5_SAMPLE") else { return };
        let d = std::fs::read(f).unwrap();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        for (group, _, names) in BONUS {
            for n in names {
                assert_eq!(doc.view[group][n], true, "{group}/{n}");
            }
        }
        doc.set("/Infinite ammo/Hydra", Value::Bool(false)).unwrap();
        let p = open(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(u32at(&p, 0x130), 0x7FFFF & !(1 << 7));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
