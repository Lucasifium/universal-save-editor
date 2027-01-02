//! Need for Speed: Underground 2 career profiles: a 54,966-byte `20CM` file (EA's save container)
//! with a 28-byte header, two blocks and three CRC-32 words over them.
//!
//! The container, the CRC and where the money, the career stage and the driver name are kept
//! come from NFSU2-Savegame-Editor (hackch, MIT). Only the money and the name are written; the
//! stage is shown but not changed.
//!
//! The GameCube game keeps the same container (`MC02`) with its numbers the other way around in a
//! `.gci` file, behind the banner and icon. Its profile is laid out more loosely; the money stands
//! before the same run of numbers as in the PC file.
//!
//! The PlayStation 2 game writes the container of the PC game, 0x2B0 bytes shorter.

use crate::tree::{Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use super::bytes::{be32_or_0, le32_or_0};
use super::fields::{Builder, Checksum, Kind};

pub const KIND: &str = "Need for Speed: Underground 2 save";
const LEN: usize = 0xD6B6;
const HEADER: usize = 0x1C;
const MONEY: usize = 0xA16A;
const STAGE: usize = 0xA175;
const NAME: usize = 0xD225;
const NAME_LEN: usize = 32;

/// MSB-first CRC-32 (polynomial 0x04C11DB7) with the register inverted at both ends; the first
/// four bytes seed it. Ranges shorter than four bytes give 0.
fn crc(d: &[u8]) -> u32 {
    if d.len() < 4 {
        return 0;
    }
    let mut r = !u32::from_be_bytes([d[0], d[1], d[2], d[3]]);
    for &b in &d[4..] {
        r = (r << 8 | b as u32) ^ TABLE[(r >> 24) as usize];
    }
    !r
}

const TABLE: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

/// Writes the three checksum words (block A, block B, then the header, which holds the first two).
/// `None` when the header is not the two-block layout.
fn fix_checksums(d: &mut [u8]) -> Option<()> {
    let (a, b) = (le32_or_0(d, 8) as usize, le32_or_0(d, 12) as usize);
    if HEADER.checked_add(a)?.checked_add(b)? != d.len() {
        return None;
    }
    let (ca, cb) = (crc(&d[HEADER..HEADER + a]), crc(&d[HEADER + a..]));
    d[0x10..0x14].copy_from_slice(&ca.to_le_bytes());
    d[0x14..0x18].copy_from_slice(&cb.to_le_bytes());
    let ch = crc(&d[..0x18]);
    d[0x18..0x1C].copy_from_slice(&ch.to_le_bytes());
    Some(())
}

/// Where the container is in a GameCube save, and how long it is.
const GC_AT: usize = 0x2090;
const GC_LEN: usize = 0xBA92;
const GC_MONEY: usize = 0x8868;

/// The three checksums of a GameCube container.
fn gamecube_sums(c: &[u8]) -> Option<[u8; 12]> {
    let (a, b) = (be32_or_0(c, 8) as usize, be32_or_0(c, 12) as usize);
    if HEADER.checked_add(a)?.checked_add(b)? != c.len() {
        return None;
    }
    let mut head = c[..HEADER].to_vec();
    head[0x10..0x14].copy_from_slice(&crc(&c[HEADER..HEADER + a]).to_be_bytes());
    head[0x14..0x18].copy_from_slice(&crc(&c[HEADER + a..]).to_be_bytes());
    let sum = crc(&head[..0x18]);
    head[0x18..].copy_from_slice(&sum.to_be_bytes());
    head[0x10..].try_into().ok()
}

pub fn looks_gamecube(d: &[u8]) -> bool {
    d.len() == 0xE040
        && d.starts_with(b"GUG")
        && d[GC_AT..].starts_with(b"MC02")
        && gamecube_sums(&d[GC_AT..GC_AT + GC_LEN]).is_some_and(|s| d[GC_AT + 0x10..GC_AT + HEADER] == s)
}

pub fn parse_gamecube(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_gamecube(d) {
        return Err(problem!(OtherFile, "This is not a Need for Speed: Underground 2 save").into());
    }
    let mut b = Builder::new(d);
    b.big_endian = true;
    // The name of the profile is also the name of the file on the card, so it stays.
    let name: String = d[8..40].iter().skip(5).take_while(|c| **c != 0).map(|c| *c as char).collect();
    b.info(&["Profile", "Driver name"], name);
    b.ranged(&["Profile", "Money"], GC_AT + GC_MONEY, Kind::U32, 0, i64::from(i32::MAX));
    Ok(b.finish(KIND, Checksum::Custom(|d| {
        if let Some(sums) = gamecube_sums(&d[GC_AT..GC_AT + GC_LEN]) {
            d[GC_AT + 0x10..GC_AT + HEADER].copy_from_slice(&sums);
        }
    })))
}

const PS2_LEN: usize = 0xD406;
const PS2_MONEY: usize = 0xA1A0;
const PS2_NAME: usize = 0xD3AA;

pub fn looks_ps2(d: &[u8]) -> bool {
    looks_like(d, PS2_LEN)
}

pub fn parse_ps2(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_ps2(d) {
        return Err(problem!(OtherFile, "This is not a Need for Speed: Underground 2 save").into());
    }
    let mut b = Builder::new(d);
    // The name of the profile is also part of the save's name on the card, so it stays.
    let name: String = d[PS2_NAME..].iter().take(NAME_LEN).take_while(|c| **c != 0).map(|c| *c as char).collect();
    b.info(&["Profile", "Driver name"], name);
    b.ranged(&["Profile", "Money"], PS2_MONEY, Kind::U32, 0, i64::from(i32::MAX));
    Ok(b.finish(KIND, Checksum::Custom(|d| {
        fix_checksums(d);
    })))
}

pub fn looks(d: &[u8]) -> bool {
    looks_like(d, LEN)
}

fn looks_like(d: &[u8], len: usize) -> bool {
    d.len() == len
        && d.starts_with(b"20CM")
        && le32_or_0(d, 4) as usize == len
        && {
            let mut fixed = d.to_vec();
            fix_checksums(&mut fixed).is_some() && fixed[0x10..0x1C] == d[0x10..0x1C]
        }
}

fn name_of(d: &[u8]) -> String {
    d[NAME..NAME + NAME_LEN].iter().take_while(|b| **b != 0).map(|b| *b as char).collect()
}

fn check_name(s: &str) -> Result<(), String> {
    if s.is_empty() {
        return Err(problem!(Empty).into());
    }
    if s.chars().count() > NAME_LEN - 1 {
        return Err(format!("a name can have {} letters at most", NAME_LEN - 1));
    }
    if s.chars().any(|c| (c as u32) > 0xFF || (c as u32) < 0x20) {
        return Err(problem!(Letters, "The name can only use Latin-1 characters").into());
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct B(Vec<u8>);

impl Backend for B {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            if *id == 0 {
                let n = v.as_u64().ok_or(problem!(Whole))?;
                p.add(MONEY, MONEY + 4, (n as u32).to_le_bytes().to_vec());
            } else {
                let s = v.as_str().ok_or(problem!(Text))?;
                check_name(s)?;
                let mut field = vec![0u8; NAME_LEN];
                for (i, c) in s.chars().enumerate() {
                    field[i] = c as u8;
                }
                p.add(NAME, NAME + NAME_LEN, field);
            }
        }
        let mut out = p.apply(&self.0)?;
        fix_checksums(&mut out).ok_or(problem!(Damaged, "The save's header does not match its size"))?;
        Ok(out)
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if leaf == 0 {
            return match v.as_u64() {
                Some(n) if n <= i32::MAX as u64 => Ok(()),
                _ => Err("this must be a whole number from 0 to 2,147,483,647".into()),
            };
        }
        check_name(v.as_str().ok_or(problem!(Text))?)
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !looks(d) {
        return None;
    }
    let mut m = Map::new();
    m.insert("Driver name".into(), Value::String(name_of(d)));
    m.insert("Money".into(), Value::from(le32_or_0(d, MONEY) as i32));
    m.insert("Career stage".into(), Value::from(le32_or_0(d, STAGE)));
    let mut root = Map::new();
    root.insert("Profile".into(), Value::Object(m));
    let edit = HashMap::from([("/Profile/Money".to_string(), 0usize), ("/Profile/Driver name".to_string(), 1)]);
    Some(TreeDoc::new(Value::Object(root), edit, KIND, Box::new(B(d.to_vec()))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic profile: the container and the three CRCs are built here.
    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; LEN];
        d[..4].copy_from_slice(b"20CM");
        d[4..8].copy_from_slice(&(LEN as u32).to_le_bytes());
        d[8..12].copy_from_slice(&8u32.to_le_bytes());
        d[12..16].copy_from_slice(&((LEN - HEADER - 8) as u32).to_le_bytes());
        d[0x1C..0x20].copy_from_slice(&0x10Du32.to_le_bytes());
        d[MONEY..MONEY + 4].copy_from_slice(&25_000i32.to_le_bytes());
        d[STAGE..STAGE + 4].copy_from_slice(&3u32.to_le_bytes());
        d[NAME..NAME + 7].copy_from_slice(b"Player\0");
        fix_checksums(&mut d).unwrap();
        d
    }

    #[test]
    fn opens_and_writes_back_the_same_bytes() {
        let d = sample();
        assert!(looks(&d));
        let doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Profile/Money").unwrap(), 25_000);
        assert_eq!(doc.view.pointer("/Profile/Career stage").unwrap(), 3);
        assert_eq!(doc.view.pointer("/Profile/Driver name").unwrap(), "Player");
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn edits_keep_the_checksums_right() {
        let mut doc = parse(&sample()).unwrap();
        doc.set("/Profile/Money", Value::from(9_999_999u32)).unwrap();
        doc.set("/Profile/Driver name", Value::from("Racer")).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Profile/Money").unwrap(), 9_999_999);
        assert_eq!(again.view.pointer("/Profile/Driver name").unwrap(), "Racer");
        assert_eq!(again.view.pointer("/Profile/Career stage").unwrap(), 3);
        assert!(doc.set("/Profile/Money", Value::from(3_000_000_000u64)).is_err());
        assert!(doc.set("/Profile/Driver name", Value::from("")).is_err());
    }

    #[test]
    fn a_damaged_checksum_or_size_is_not_taken() {
        let mut d = sample();
        d[MONEY] ^= 1;
        assert!(!looks(&d));
        assert!(parse(&sample()[..LEN - 1]).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }

    #[test]
    fn a_gamecube_profile_keeps_its_checksums() {
        let mut d = b"GUGE69\xFF\0NFSU2ALEX".to_vec();
        d.resize(0xE040, 0);
        d[GC_AT..][..4].copy_from_slice(b"MC02");
        d[GC_AT + 11] = 8;
        d[GC_AT + 12..][..4].copy_from_slice(&((GC_LEN - HEADER - 8) as u32).to_be_bytes());
        let seal = |d: &mut [u8]| {
            let sums = gamecube_sums(&d[GC_AT..GC_AT + GC_LEN]).unwrap();
            d[GC_AT + 0x10..GC_AT + HEADER].copy_from_slice(&sums);
        };
        seal(&mut d);
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap() == d), (KIND, true));
        assert_eq!(doc.view["Profile"]["Driver name"], "ALEX");
        doc.set("/Profile/Money", 250_000.into()).unwrap();
        d[GC_AT + GC_MONEY..][..4].copy_from_slice(&250_000u32.to_be_bytes());
        seal(&mut d);
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn a_playstation_2_profile_keeps_its_checksums() {
        let mut d = sample();
        d.truncate(PS2_LEN);
        d[4..8].copy_from_slice(&(PS2_LEN as u32).to_le_bytes());
        d[12..16].copy_from_slice(&((PS2_LEN - HEADER - 8) as u32).to_le_bytes());
        d[PS2_NAME..PS2_NAME + 5].copy_from_slice(b"ALEX\0");
        fix_checksums(&mut d).unwrap();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap() == d), (KIND, true));
        assert_eq!(doc.view["Profile"]["Driver name"], "ALEX");
        doc.set("/Profile/Money", 250_000.into()).unwrap();
        d[PS2_MONEY..][..4].copy_from_slice(&250_000u32.to_le_bytes());
        fix_checksums(&mut d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
    }
}
