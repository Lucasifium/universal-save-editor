//! Resident Evil 5 (Steam) `savedata.bin`: XORed in 8-byte blocks, each block with the encrypted
//! block before it (the first with a fixed key), and a 32-bit sum of the data at 0x08.
//!
//! The key, the sum's two ranges, where the money and exchange points are kept and the
//! Bonus Features bit sets are as published by RE5-Save-Editor (shinneider, MIT). The old Games for Windows Live save is a
//! different, signed file and isn't read here.
//!
//! The PlayStation 4 save (as decrypted by the console tools) is not scrambled: 0x28 bytes of
//! its own, the sum at 0x30 of the words from 0x38 to 0x52D8 (the place is the one
//! save-decrypters uses, GPL-3.0), the date at 0x38, and the money and Bonus Features 0x30
//! bytes later than on PC.

use crate::tree::{Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use super::bytes::le32;

pub const KIND: &str = "Resident Evil 5 save";
const KEY: [u8; 8] = [0x00, 0x21, 0x11, 0x08, 0xC0, 0x4B, 0x00, 0x00];
const SUM_AT: usize = 0x08;
const MONEY: usize = 0x194;
const POINTS: usize = 0x198;
const MIN_LEN: usize = 0x3BB0 + 0x5C0 * 4;
const PS4_LEN: usize = 0x6408;
const PS4_SUM_AT: usize = 0x30;
const PS4_DATE: usize = 0x38;
const PS4_SUM_END: usize = 0x52D8;
/// Where the PC's money and Bonus Features are in the PlayStation 4 file: this much later.
const PS4_SHIFT: usize = 0x30;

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

fn sum(p: &[u8]) -> u32 {
    let add = |r: u32, from: usize, n: usize| (0..n).fold(r, |r, i| r.wrapping_add(le32(p, from + i * 4)));
    add(add(0, 0x10, 0xEE7), 0x3BB0, 0x5C0)
}

/// The decrypted save, if this is one.
fn open(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < MIN_LEN || d.len() % 8 != 0 {
        return None;
    }
    // The year at 0x10 needs only the first blocks: tested before the whole file is decoded.
    if !(2009..2100).contains(&le32(&decode(&d[..0x18]), 0x10)) {
        return None;
    }
    let p = decode(d);
    (le32(&p, SUM_AT) == sum(&p) && (2009..2100).contains(&le32(&p, 0x10))).then_some(p)
}

fn sum_ps4(d: &[u8]) -> u32 {
    (PS4_DATE..PS4_SUM_END).step_by(4).fold(0, |a, at| a.wrapping_add(le32(d, at)))
}

fn ps4(d: &[u8]) -> bool {
    d.len() == PS4_LEN
        && le32(d, 8) == 8
        && le32(d, 0x20) as usize == PS4_LEN - 0x28
        && (2009..2100).contains(&le32(d, PS4_DATE))
        && le32(d, PS4_SUM_AT) == sum_ps4(d)
}

pub fn looks(d: &[u8]) -> bool {
    ps4(d) || open(d).is_some()
}

#[derive(Clone, Debug)]
struct B {
    plain: Vec<u8>,
    ps4: bool,
}

impl Backend for B {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut plain = self.plain.clone();
        let shift = if self.ps4 { PS4_SHIFT } else { 0 };
        for (id, v) in changes {
            let (at, bit) = leaf(*id);
            let at = at + shift;
            let n = match bit {
                None => v.as_u64().filter(|n| *n <= u32::MAX as u64).ok_or("Must be a whole number")? as u32,
                Some(b) => {
                    let on = v.as_bool().ok_or("Must be on or off")?;
                    let cur = le32(&plain, at);
                    if on { cur | b } else { cur & !b }
                }
            };
            plain[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        if self.ps4 {
            let s = sum_ps4(&plain);
            plain[PS4_SUM_AT..PS4_SUM_AT + 4].copy_from_slice(&s.to_le_bytes());
            return Ok(plain);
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
    let console = ps4(d);
    let p = if console { d.to_vec() } else { open(d)? };
    let shift = if console { PS4_SHIFT } else { 0 };
    let date = if console { PS4_DATE } else { 0x10 };
    let t: Vec<u32> = (0..6).map(|i| le32(&p, date + i * 4)).collect();
    let mut m = Map::new();
    m.insert("Money".into(), Value::from(le32(&p, MONEY + shift)));
    m.insert("Exchange points".into(), Value::from(le32(&p, POINTS + shift)));
    m.insert("Saved".into(), Value::String(format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", t[0], t[1], t[2], t[3], t[4], t[5])));
    let mut root = Map::new();
    root.insert("Save".into(), Value::Object(m));
    let mut edit = HashMap::from([("/Save/Money".to_string(), 0usize), ("/Save/Exchange points".to_string(), 1)]);
    let mut id = 2;
    for (group, at, names) in BONUS {
        let bits = le32(&p, at + shift);
        let mut g = Map::new();
        for (i, name) in names.iter().enumerate() {
            g.insert((*name).into(), Value::Bool(bits & (1 << i) != 0));
            edit.insert(format!("/{group}/{}", name.replace('~', "~0").replace('/', "~1")), id);
            id += 1;
        }
        root.insert(group.into(), Value::Object(g));
    }
    let mut doc = TreeDoc::new(Value::Object(root), edit, KIND, Box::new(B { plain: p, ps4: console }));
    let note = if console { crate::i18n::tx("Close the game first.") } else { crate::i18n::tx("Resident Evil 5 save: decrypted for you, with its checksum made again when you save.") };
    doc.note = Some(note.into());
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
        assert_eq!(le32(&p, 0x130), 1 | 1 << 18);
        assert_eq!(le32(&p, 0x128), 2);
        assert_eq!(le32(&p, 0x134), 1 << 11);
        assert_eq!(le32(&p, MONEY), 5000);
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
        assert_eq!(le32(&p, 0x130), 0x7FFFF & !(1 << 7));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }

    #[test]
    fn playstation_saves_are_plain_and_later() {
        let mut d = vec![0u8; PS4_LEN];
        d[0x10] = 8;
        d[0x20..0x24].copy_from_slice(&((PS4_LEN - 0x28) as u32).to_le_bytes());
        d[PS4_DATE..PS4_DATE + 4].copy_from_slice(&2026u32.to_le_bytes());
        d[MONEY + PS4_SHIFT..MONEY + PS4_SHIFT + 4].copy_from_slice(&700u32.to_le_bytes());
        let s = sum_ps4(&d);
        d[PS4_SUM_AT..PS4_SUM_AT + 4].copy_from_slice(&s.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Save"]["Money"], 700);
        doc.set("/Save/Money", Value::from(900)).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Save"]["Money"], 900);
        crate::edit_fuzz::edits_hold("playstation", &d, 30);
    }

}
