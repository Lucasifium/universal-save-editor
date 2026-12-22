//! Fable: The Lost Chapters and Fable Anniversary (PC) saves: the `FableSave!` container.
//!
//! ```text
//! "FableSave!" 00 00, u32 data end, u32 chunk 0 size, u32 chunk 1 size, u32 chunk 0 packed size,
//! chunk 0 (zlib), u32 chunk 1 packed size, chunk 1 (zlib), u32 checksum, zero padding to 300 KB
//! ```
//!
//! Fable Anniversary writes `FableSavg!` instead, behind a 32-byte header (u32 offset of the end of
//! chunk 1, u32 version, u32 size of the entity data, u32 size of the rest, then unused bytes), and
//! puts a thumbnail between chunk 1 and the checksum, which covers the whole file.
//!
//! The checksum is a CRC-32 table run from 0 with no final inversion over everything before it.
//! Chunk 1 holds `SAVED_ENTITIES`, a run of zlib-packed cells framed as
//! `u64 0, u64 29 + packed size, u64 cell id, u64 packed size, u32 size, data`, with zero bytes
//! between records. The size is zero for every region but the one the hero is standing in: the
//! others keep a copy of the hero from the last visit. `ENTITIES`, around it, has a length too.
//! The hero's `CTCHeroStats` and `CTCHeroExperience` components are fields of
//! `u32 CRC-32 of the name` followed by the value. Layout as documented by FableDecomp (MIT).

use crate::tree::{f32_value, round_f32, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};

pub const KIND: &str = "Fable: The Lost Chapters save";
pub const KIND_ANNIVERSARY: &str = "Fable Anniversary save";
const MAGIC: &[u8] = b"FableSave!";
const MAGIC_ANNIVERSARY: &[u8] = b"FableSavg!";
/// Bytes in front of the container in Fable Anniversary.
const OUTER: usize = 32;
const SLAB: usize = 0x4B000;
const STATS: &[u8] = b"CTCHeroStats\0";
const EXPERIENCE: &[u8] = b"CTCHeroExperience\0";

struct FieldSpec {
    label: &'static str,
    component: &'static [u8],
    name: &'static str,
    /// Bytes from the end of the name's CRC to the value.
    skip: usize,
    ty: Ty,
    min: i64,
    max: i64,
}

const fn field(label: &'static str, component: &'static [u8], name: &'static str, skip: usize, ty: Ty, min: i64, max: i64) -> FieldSpec {
    FieldSpec { label, component, name, skip, ty, min, max }
}

/// `StatExperiencePoints` is a list: a count of 3, then strength, skill and will.
const FIELDS: [FieldSpec; 8] = [
    field("Gold", STATS, "Money", 0, Ty::I32, 0, 999_999_999),
    field("Morality", STATS, "Morality", 0, Ty::I32, -2000, 2000),
    field("Renown level", STATS, "RenownLevel", 0, Ty::I32, 0, 7),
    field("Age", STATS, "Age", 0, Ty::F32, 0, 65),
    field("General experience", EXPERIENCE, "TotalExperiencePoints", 8, Ty::I32, 0, 999_999),
    field("Strength experience", EXPERIENCE, "StatExperiencePoints", 4, Ty::I32, 0, 999_999),
    field("Skill experience", EXPERIENCE, "StatExperiencePoints", 8, Ty::I32, 0, 999_999),
    field("Will experience", EXPERIENCE, "StatExperiencePoints", 12, Ty::I32, 0, 999_999),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ty {
    I32,
    F32,
}

fn crc(d: &[u8]) -> u32 {
    let mut c = 0u32;
    for &b in d {
        let mut x = (c ^ b as u32) & 0xFF;
        for _ in 0..8 {
            x = if x & 1 != 0 {
                (x >> 1) ^ 0xEDB8_8320
            } else {
                x >> 1
            };
        }
        c = (c >> 8) ^ x;
    }
    c
}

fn u32at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn u64at(d: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(at..at + 8)?.try_into().ok()?))
}

/// Unpacks zlib data that has to come out `size` bytes long.
fn inflate(z: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(z)
        .take(size as u64 + 1)
        .read_to_end(&mut out)
        .ok()?;
    (out.len() == size).then_some(out)
}

fn deflate(u: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
    z.write_all(u).expect("writing to memory");
    z.finish().expect("writing to memory")
}

#[derive(Clone, Debug)]
struct Save {
    file: Vec<u8>,
    /// Fable Anniversary's header, and what follows chunk 1 up to the checksum.
    outer: Option<(Vec<u8>, Vec<u8>)>,
    chunk0_raw: Vec<u8>,
    chunk0_len: u32,
    chunk1: Vec<u8>,
    /// Where the lengths of ENTITIES and SAVED_ENTITIES are, and the hero cell's record.
    entities_len_at: Option<usize>,
    se_len_at: usize,
    cell_at: usize,
    cell: Vec<u8>,
    /// Where each field's value is in the inflated hero cell.
    fields: Vec<Option<usize>>,
}

fn find(d: &[u8], what: &[u8]) -> Option<usize> {
    d.windows(what.len()).position(|w| w == what)
}

/// Where a field's value is in the hero cell: the name's CRC inside its component, which ends where
/// the next component starts.
fn value_at(cell: &[u8], f: &FieldSpec) -> Option<usize> {
    let from = find(cell, f.component)? + f.component.len();
    let rest = &cell[from..(from + 0x400).min(cell.len())];
    let part = &rest[..find(rest, b"\0CTC").unwrap_or(rest.len())];
    let at = find(part, &crc(f.name.as_bytes()).to_le_bytes())? + 4;
    if f.name == "StatExperiencePoints" && u32at(part, at) != Some(3) {
        return None;
    }
    part.get(at + f.skip..at + f.skip + 4)?;
    Some(from + at + f.skip)
}

fn open(file: &[u8]) -> Option<Save> {
    let anniversary = file.get(OUTER..).is_some_and(|d| d.starts_with(MAGIC_ANNIVERSARY));
    let d = if anniversary { &file[OUTER..] } else { file };
    if !anniversary && !d.starts_with(MAGIC) {
        return None;
    }
    let end = u32at(d, 12)? as usize;
    let (u0, u1, c0) = (u32at(d, 16)?, u32at(d, 20)?, u32at(d, 24)? as usize);
    let c1 = u32at(d, 28usize.checked_add(c0)?)? as usize;
    let chunks = 32usize.checked_add(c0)?.checked_add(c1)?;
    let outer = if anniversary {
        // Here the offset of the checksum is counted from the start of the file.
        let sizes = u32at(file, 8)?.checked_add(u32at(file, 12)?);
        if end + 4 != file.len() || u32at(file, 0)? as usize != OUTER + chunks || sizes != u0.checked_add(u1) || u32at(file, end)? != crc(&file[..end]) {
            return None;
        }
        Some((file[..OUTER].to_vec(), file.get(OUTER + chunks..end)?.to_vec()))
    } else {
        // The game only takes files of this size, with nothing after the checksum.
        if d.len() != SLAB || chunks != end || u32at(d, end)? != crc(&d[..end]) || d[end + 4..].iter().any(|b| *b != 0) {
            return None;
        }
        None
    };
    let chunk1 = inflate(d.get(32 + c0..chunks)?, u1 as usize)?;
    let name = find(&chunk1, b"SAVED_ENTITIES\0")?;
    let se = name + 15;
    let se_end = se + 4 + u32at(&chunk1, se)? as usize;
    // PLAYER follows, or nothing in the hero-only files the game keeps next to a quick save.
    let entities_len_at = match find(&chunk1[..name], b"ENTITIES\0") {
        Some(at) => {
            let end = at + 13 + u32at(&chunk1, at + 9)? as usize;
            if end != chunk1.len() && !chunk1.get(end..)?.starts_with(b"PLAYER\0") {
                return None;
            }
            Some(at + 9)
        }
        None => None,
    };
    let mut q = se + 16;
    while q + 36 < se_end.min(chunk1.len()) {
        if chunk1[q..q + 8].iter().all(|b| *b == 0) {
            let (rec, cl) = (u64at(&chunk1, q + 8)?, u64at(&chunk1, q + 24)? as usize);
            if Some(rec) == (cl as u64).checked_add(29) && chunk1[q + 36] == 0x78 {
                if let Some(packed) = chunk1.get(q + 36..q + 36 + cl) {
                    let size = u32at(&chunk1, q + 32)? as usize;
                    let cell = if size > 0 { inflate(packed, size) } else { None };
                    if let Some(cell) = cell {
                        let fields: Vec<_> = FIELDS.iter().map(|f| value_at(&cell, f)).collect();
                        if fields[0].is_some() {
                            return Some(Save { file: file.to_vec(), outer, chunk0_raw: d[28..28 + c0].to_vec(), chunk0_len: u0, chunk1, entities_len_at, se_len_at: se, cell_at: q, cell, fields });
                        }
                    }
                    q += 36 + cl;
                    continue;
                }
            }
        }
        q += 1;
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) || d.get(OUTER..).is_some_and(|d| d.starts_with(MAGIC_ANNIVERSARY))
}

impl Save {
    fn value(&self, i: usize) -> Option<Value> {
        let at = self.fields[i]?;
        let b: [u8; 4] = self.cell.get(at..at + 4)?.try_into().ok()?;
        Some(match FIELDS[i].ty {
            Ty::I32 => Value::from(i32::from_le_bytes(b)),
            Ty::F32 => f32_value(f32::from_le_bytes(b)),
        })
    }

    fn build(&self, cell: &[u8]) -> Result<Vec<u8>, String> {
        let q = self.cell_at;
        let old_cl = u64at(&self.chunk1, q + 24).unwrap_or(0) as usize;
        let z = deflate(cell);
        let mut c1 = self.chunk1[..q + 8].to_vec();
        c1.extend((29 + z.len() as u64).to_le_bytes());
        c1.extend_from_slice(&self.chunk1[q + 16..q + 24]);
        c1.extend((z.len() as u64).to_le_bytes());
        c1.extend_from_slice(&self.chunk1[q + 32..q + 36]);
        c1.extend(&z);
        c1.extend_from_slice(&self.chunk1[q + 36 + old_cl..]);
        let grow = |d: &mut [u8], at: usize| {
            let n = u32at(d, at).unwrap_or(0) as i64 + z.len() as i64 - old_cl as i64;
            d[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
        };
        grow(&mut c1, self.se_len_at);
        if let Some(at) = self.entities_len_at {
            grow(&mut c1, at);
        }
        let packed1 = deflate(&c1);
        let chunks = 32 + self.chunk0_raw.len() + packed1.len();
        let (mut out, magic, end) = match &self.outer {
            None => (vec![], MAGIC, chunks),
            Some((head, tail)) => {
                let mut head = head.clone();
                head[..4].copy_from_slice(&((OUTER + chunks) as u32).to_le_bytes());
                grow(&mut head, 8);
                (head, MAGIC_ANNIVERSARY, OUTER + chunks + tail.len())
            }
        };
        out.extend_from_slice(magic);
        out.extend([0, 0]);
        for n in [end, self.chunk0_len as usize, c1.len(), self.chunk0_raw.len()] {
            out.extend((n as u32).to_le_bytes());
        }
        out.extend(&self.chunk0_raw);
        out.extend((packed1.len() as u32).to_le_bytes());
        out.extend(packed1);
        if let Some((_, tail)) = &self.outer {
            out.extend(tail);
        }
        let sig = crc(&out);
        out.extend(sig.to_le_bytes());
        if self.outer.is_none() {
            if out.len() > SLAB {
                return Err("The save got too big for the game to load".into());
            }
            out.resize(SLAB, 0);
        }
        Ok(out)
    }
}

#[derive(Clone, Debug)]
struct B(Save);

impl Backend for B {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut cell = self.0.cell.clone();
        for (id, v) in changes {
            let at = self
                .0
                .fields
                .get(*id)
                .copied()
                .flatten()
                .ok_or("This value isn't in the save")?;
            let bytes = match FIELDS[*id].ty {
                Ty::I32 => (v.as_i64().ok_or("Must be a whole number")? as i32).to_le_bytes(),
                Ty::F32 => (v.as_f64().ok_or("Must be a number")? as f32).to_le_bytes(),
            };
            cell[at..at + 4].copy_from_slice(&bytes);
        }
        if cell == self.0.cell {
            return Ok(self.0.file.clone());
        }
        self.0.build(&cell)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match FIELDS.get(leaf).map(|f| f.ty) {
            Some(Ty::F32) => round_f32(v),
            _ => v,
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Some(f) = FIELDS.get(leaf) else { return Ok(()) };
        let ok = match f.ty {
            Ty::F32 => v.as_f64().is_some_and(|n| (f.min as f64..=f.max as f64).contains(&n)),
            Ty::I32 => v.as_i64().is_some_and(|n| (f.min..=f.max).contains(&n)),
        };
        if ok {
            return Ok(());
        }
        Err(match f.ty {
            Ty::I32 => format!("Must be a whole number from {} to {}", f.min, f.max),
            Ty::F32 => format!("Must be a number from {} to {}", f.min, f.max),
        })
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let s = open(d)?;
    let mut hero = Map::new();
    let mut edit = HashMap::new();
    for (i, f) in FIELDS.iter().enumerate() {
        if let Some(v) = s.value(i) {
            edit.insert(format!("/Hero/{}", f.label), i);
            hero.insert(f.label.to_string(), v);
        }
    }
    let mut root = Map::new();
    root.insert("Hero".into(), Value::Object(hero));
    let kind = if s.outer.is_some() { KIND_ANNIVERSARY } else { KIND };
    let mut doc = TreeDoc::new(Value::Object(root), edit, kind, Box::new(B(s)));
    doc.note =
        Some(crate::i18n::tx("Fable save: unpacked for you, with its checksum made again when you save.").into());
    Some(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(gold: i32) -> Vec<u8> {
        let mut c = b"PlayerCreature\0junk\0CTCHeroStats\0\0\0\0\0\x40\0\0\0".to_vec();
        for (name, v) in [("Morality", 300i32.to_le_bytes()), ("Age", 18.5f32.to_le_bytes()), ("Money", gold.to_le_bytes()), ("RenownLevel", 2i32.to_le_bytes())] {
            c.extend(crc(name.as_bytes()).to_le_bytes());
            c.extend(v);
        }
        c.extend(b"\0CTCHeroExperience\0\0\0\0\0");
        c.extend(crc(b"TotalExperiencePoints").to_le_bytes());
        for n in [900i32, 7, 400] {
            c.extend(n.to_le_bytes());
        }
        c.extend(crc(b"StatExperiencePoints").to_le_bytes());
        for n in [3i32, 10, 20, 30] {
            c.extend(n.to_le_bytes());
        }
        c.extend(b"\0CTCSleep\0\0\0\0\0");
        c
    }

    fn sample(anniversary: bool) -> Vec<u8> {
        let mut regions = vec![0u8; 32];
        // A region visited before, with the hero as they were then, and the one the hero is in.
        for (gold, here) in [(5, false), (1625, true)] {
            let c = cell(gold);
            let z = deflate(&c);
            regions.extend([0u8; 8]);
            regions.extend((29 + z.len() as u64).to_le_bytes());
            regions.extend(0x3020dfu64.to_le_bytes());
            regions.extend((z.len() as u64).to_le_bytes());
            regions.extend((if here { c.len() as u32 } else { 0 }).to_le_bytes());
            regions.extend(&z);
            regions.extend([0u8; 9]);
        }
        let mut inner = b"SAVED_ENTITIES\0".to_vec();
        inner.extend((regions.len() as u32).to_le_bytes());
        inner.extend(&regions);
        inner.extend(b"SAVED_NPC_NAMES\0");
        let mut c1 = b"v\0ENTITIES\0".to_vec();
        c1.extend((inner.len() as u32).to_le_bytes());
        c1.extend(&inner);
        c1.extend(b"PLAYER\0rest");
        let c0 = b"HEADER\0\x04\0\0\0abcd".to_vec();
        let (p0, p1) = (deflate(&c0), deflate(&c1));
        let chunks = 32 + p0.len() + p1.len();
        let thumbnail = [9u8; 50];
        let mut out = vec![];
        if anniversary {
            for n in [OUTER + chunks, 0x40014, c1.len(), c0.len(), 0, 0, 0, 0] {
                out.extend((n as u32).to_le_bytes());
            }
        }
        out.extend(if anniversary { MAGIC_ANNIVERSARY } else { MAGIC });
        out.extend([0, 0]);
        let end = if anniversary { OUTER + chunks + thumbnail.len() } else { chunks };
        for n in [end, c0.len(), c1.len(), p0.len()] {
            out.extend((n as u32).to_le_bytes());
        }
        out.extend(&p0);
        out.extend((p1.len() as u32).to_le_bytes());
        out.extend(p1);
        if anniversary {
            out.extend(thumbnail);
        }
        let sig = crc(&out);
        out.extend(sig.to_le_bytes());
        if !anniversary {
            out.resize(SLAB, 0);
        }
        out
    }

    #[test]
    fn reads_and_edits_the_hero_in_the_current_region() {
        for anniversary in [false, true] {
            let d = sample(anniversary);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            for (field, v) in [("Gold", 1625), ("Morality", 300), ("General experience", 400), ("Strength experience", 10), ("Will experience", 30)] {
                assert_eq!(doc.view.pointer(&format!("/Hero/{field}")), Some(&Value::from(v)), "{field}");
            }
            doc.set("/Hero/Gold", Value::from(999_999)).unwrap();
            doc.set("/Hero/Morality", Value::from(-1000)).unwrap();
            doc.set("/Hero/Skill experience", Value::from(777)).unwrap();
            assert!(doc.set("/Hero/Morality", Value::from(2001)).is_err());
            assert!(doc.set("/Hero/Age", Value::from(66)).is_err());
            let out = doc.to_bytes().unwrap();
            if !anniversary {
                assert_eq!(out.len(), SLAB);
            }
            // Reading it back checks every length and the checksum.
            let back = parse(&out).unwrap();
            assert_eq!(*back.view, *doc.view);
            assert_eq!(back.view.pointer("/Hero/Renown level").unwrap(), 2);
            let old = open(&out).unwrap();
            assert!(find(&old.chunk1, &deflate(&cell(5))).is_some(), "the copy from the other region stays");
        }
        assert!(!looks(b"FableSav"));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(false), 30);
        crate::edit_fuzz::edits_hold("anniversary", &sample(true), 30);
    }

    #[test]
    fn damaged_files_are_refused() {
        for anniversary in [false, true] {
            let d = sample(anniversary);
            for n in [0, 11, 31, 40, 60, 100, 200] {
                assert!(parse(&d[..n]).is_none());
            }
            let mut bad = d.clone();
            bad[80] ^= 1;
            assert!(parse(&bad).is_none());
            bad = d.clone();
            let at = if anniversary { OUTER } else { 0 };
            bad[at + 24..at + 28].fill(0xff);
            assert!(parse(&bad).is_none());
        }
    }
}
