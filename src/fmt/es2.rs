//! Easy Save 2 files (Unity games such as My Summer Car: `defaultES2File.txt`, `items.txt`).
//!
//! ```text
//! entry = '~' u8 tag length, tag, u32 body length, body
//! body  = u8 0xFF, u32 type hash, value, '{'      (a single value)
//!       | anything else                           (lists and dictionaries: kept as they are)
//! ```
//!
//! Single floats, whole numbers, true/false and texts are shown by tag and can be changed, and so
//! are the bolts of a part (a list of texts such as `int(8)`, one per bolt); vectors, colours,
//! transforms and other collections are left exactly as they were. Worked out from
//! public My Summer Car saves.
//!
//! An inventory (Dead in Bermuda) is `S`, 0xFF, a u32 type hash, 0 and a u32 count, then that many
//! names with a 32-bit number each. The numbers can be changed.

use crate::tree::{f32_value, round_f32, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

pub const KIND: &str = "Easy Save 2 file";

const FLOAT: u32 = 0x6E3E_D76B;
const INT: u32 = 0xE2A8_0856;
const BOOL: u32 = 0xAD4D_7C9C;
const STRING: u32 = 0xFDE9_F1EE;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ty {
    F32,
    I32,
    Bool,
    Str,
    /// How tight each bolt of a part is, 0 to 8.
    Bolts,
}

#[derive(Clone, Debug)]
struct Entry {
    tag: String,
    /// Where the entry starts and its body starts, and the end of the entry.
    start: usize,
    body: usize,
    end: usize,
    ty: Option<Ty>,
}

/// The names of an inventory, and where the number of each is in the file.
fn inventory(d: &[u8], e: &Entry) -> Option<Vec<(String, usize)>> {
    let b = d.get(..e.end)?.strip_suffix(b"{")?;
    let mut p = e.body + 7;
    // The four bytes after the start name the type of the values: only whole numbers are known.
    if b.get(e.body..p)? != b"S\xFF\x1B\xC5\x31\xBC\0" {
        return None;
    }
    let count = u32::from_le_bytes(b.get(p..p + 4)?.try_into().ok()?) as usize;
    p += 4;
    let mut out = vec![];
    // A name and a number take at least six bytes.
    if count == 0 || count > b.len() / 6 {
        return None;
    }
    let mut seen = HashSet::new();
    for _ in 0..count {
        let n = read_len(b, &mut p)?;
        let name = std::str::from_utf8(b.get(p..p.checked_add(n)?)?).ok()?;
        p += n;
        b.get(p..p + 4)?;
        if n == 0 || !seen.insert(name) {
            return None;
        }
        out.push((name.to_string(), p));
        p += 4;
    }
    (p == b.len()).then_some(out)
}

/// A 7-bit encoded length (as .NET's BinaryWriter writes it).
fn read_len(d: &[u8], at: &mut usize) -> Option<usize> {
    let mut n = 0usize;
    for shift in (0..35).step_by(7) {
        let b = *d.get(*at)?;
        *at += 1;
        n |= ((b & 0x7F) as usize) << shift;
        if b & 0x80 == 0 {
            return Some(n);
        }
    }
    None
}

fn write_len(mut n: usize, out: &mut Vec<u8>) {
    loop {
        let b = (n & 0x7F) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

/// The tightest a bolt gets.
pub const TIGHT: i64 = 8;
/// The leaf of bolt `k` of entry `i` is `i + (k + 1) * BOLT`.
const BOLT: usize = 1 << 20;

/// `'S', 0xFF, u32 type hash, u8 0, u32 count, texts, '{'`, each text being `int(N)`.
fn bolts(b: &[u8]) -> Option<Vec<i64>> {
    if b.first_chunk::<2>()? != b"S\xFF" || u32::from_le_bytes(b.get(2..6)?.try_into().ok()?) != STRING || b[b.len() - 1] != b'{' {
        return None;
    }
    let count = u32::from_le_bytes(b.get(7..11)?.try_into().ok()?);
    if count > 100 {
        return None; // no part has that many, and the leaf ids have to stay small
    }
    let mut p = 11;
    let mut out = vec![];
    for _ in 0..count {
        let n = read_len(b, &mut p)?;
        out.push(std::str::from_utf8(b.get(p..p + n)?).ok()?.strip_prefix("int(")?.strip_suffix(')')?.parse().ok()?);
        p += n;
    }
    (p + 1 == b.len()).then_some(out)
}

fn entries(d: &[u8]) -> Option<Vec<Entry>> {
    let mut out = vec![];
    let mut p = 0;
    while p < d.len() {
        if d[p] != b'~' {
            return None;
        }
        let start = p;
        p += 1;
        let n = read_len(d, &mut p)?;
        let tag = std::str::from_utf8(d.get(p..p + n)?).ok()?.to_string();
        p += n;
        let len = u32::from_le_bytes(d.get(p..p + 4)?.try_into().ok()?) as usize;
        p += 4;
        let body = p;
        let end = body.checked_add(len)?;
        if end > d.len() || len == 0 {
            return None;
        }
        let b = &d[body..end];
        let ty = if b.len() >= 6 && b[0] == 0xFF && b[b.len() - 1] == b'{' {
            match (u32::from_le_bytes(b[1..5].try_into().unwrap()), b.len()) {
                (FLOAT, 10) => Some(Ty::F32),
                (INT, 10) => Some(Ty::I32),
                (BOOL, 7) => Some(Ty::Bool),
                (STRING, _) => {
                    let mut q = 5;
                    let n = read_len(b, &mut q)?;
                    (q + n + 1 == b.len() && std::str::from_utf8(&b[q..q + n]).is_ok()).then_some(Ty::Str)
                }
                _ => None,
            }
        } else {
            (tag.ends_with("Bolts") && bolts(b).is_some()).then_some(Ty::Bolts)
        };
        out.push(Entry { tag, start, body, end, ty });
        p = end;
    }
    (!out.is_empty()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.first() == Some(&b'~') && entries(d).is_some_and(|e| e.iter().any(|e| e.ty.is_some()))
}

fn value(d: &[u8], e: &Entry) -> Option<Value> {
    if e.ty? == Ty::Bolts {
        return bolts(&d[e.body..e.end]).map(Value::from);
    }
    let v = &d[e.body + 5..e.end - 1];
    Some(match e.ty? {
        Ty::F32 => f32_value(f32::from_le_bytes(v.try_into().ok()?)),
        Ty::I32 => Value::from(i32::from_le_bytes(v.try_into().ok()?)),
        Ty::Bool => Value::Bool(v[0] != 0),
        Ty::Str => {
            let mut q = 0;
            let n = read_len(v, &mut q)?;
            Value::String(String::from_utf8_lossy(&v[q..q + n]).into_owned())
        }
        Ty::Bolts => return None,
    })
}

#[derive(Clone, Debug)]
struct B {
    raw: Vec<u8>,
    entries: Vec<Entry>,
    /// Where the numbers of inventories are. They are counted on behind the entries.
    numbers: Vec<usize>,
}

impl B {
    fn kind(&self, leaf: usize) -> Option<Ty> {
        match self.entries.get(leaf) {
            Some(e) => e.ty,
            None => (leaf - self.entries.len() < self.numbers.len()).then_some(Ty::I32),
        }
    }

    fn encode(&self, e: &Entry, v: &Value) -> Result<Vec<u8>, String> {
        let mut body = self.raw[e.body..e.body + 5].to_vec();
        match e.ty.ok_or("This value can't be changed")? {
            Ty::F32 => body.extend((v.as_f64().ok_or("Must be a number")? as f32).to_le_bytes()),
            Ty::I32 => body.extend((v.as_i64().ok_or("Must be a whole number")? as i32).to_le_bytes()),
            Ty::Bool => body.push(v.as_bool().ok_or("Must be true or false")? as u8),
            Ty::Str => {
                let s = v.as_str().ok_or("Must be text")?;
                write_len(s.len(), &mut body);
                body.extend(s.as_bytes());
            }
            Ty::Bolts => return Err("This value can't be changed".into()),
        }
        Ok(self.finish(e, body))
    }

    fn encode_bolts(&self, e: &Entry, changes: &[(usize, &Value)]) -> Result<Vec<u8>, String> {
        let b = &self.raw[e.body..e.end];
        let mut all = bolts(b).ok_or("This value can't be changed")?;
        for (k, v) in changes {
            *all.get_mut(*k).ok_or("There is no such bolt")? = v.as_i64().ok_or("Must be a whole number")?;
        }
        let mut body = b[..11].to_vec();
        for n in all {
            let s = format!("int({n})");
            write_len(s.len(), &mut body);
            body.extend(s.as_bytes());
        }
        Ok(self.finish(e, body))
    }

    /// The whole entry around a new body.
    fn finish(&self, e: &Entry, mut body: Vec<u8>) -> Vec<u8> {
        body.push(b'{');
        let mut out = self.raw[e.start..e.body - 4].to_vec();
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
        out
    }
}

impl Backend for B {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut by: HashMap<usize, &Value> = HashMap::new();
        let mut parts: HashMap<usize, Vec<(usize, &Value)>> = HashMap::new();
        let mut raw = self.raw.clone();
        for (id, v) in changes {
            if *id >= BOLT {
                parts.entry(id % BOLT).or_default().push((id / BOLT - 1, v));
                continue;
            }
            by.insert(*id, v);
            if let Some(at) = id.checked_sub(self.entries.len()).and_then(|i| self.numbers.get(i)) {
                let n = v.as_i64().and_then(|n| i32::try_from(n).ok()).ok_or("Must be a whole number")?;
                raw[*at..*at + 4].copy_from_slice(&n.to_le_bytes());
            }
        }
        let mut out = Vec::with_capacity(self.raw.len());
        for (i, e) in self.entries.iter().enumerate() {
            match (by.get(&i), parts.get(&i)) {
                (Some(v), _) => out.extend(self.encode(e, v)?),
                (_, Some(c)) => out.extend(self.encode_bolts(e, c)?),
                _ => out.extend_from_slice(&raw[e.start..e.end]),
            }
        }
        Ok(out)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.kind(leaf) {
            Some(Ty::F32) => round_f32(v),
            _ => v,
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if leaf >= BOLT {
            return if v.as_i64().is_some_and(|n| (0..=TIGHT).contains(&n)) { Ok(()) } else { Err("Must be a whole number from 0 to 8".into()) };
        }
        match self.kind(leaf) {
            Some(Ty::F32) if v.as_f64().is_some_and(f64::is_finite) => Ok(()),
            Some(Ty::I32) if v.as_i64().is_some_and(|n| i32::try_from(n).is_ok()) => Ok(()),
            Some(Ty::Bool) if v.is_boolean() => Ok(()),
            Some(Ty::Str) if v.is_string() => Ok(()),
            Some(Ty::F32) => Err("Must be a number".into()),
            Some(Ty::I32) => Err("Must be a whole number from -2,147,483,648 to 2,147,483,647".into()),
            Some(Ty::Bool) => Err("Must be true or false".into()),
            _ => Err("Must be text".into()),
        }
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let entries = entries(d)?;
    (entries.len() < BOLT && entries.iter().any(|e| e.ty.is_some())).then_some(())?;
    let mut root = Map::new();
    let (mut edit, mut numbers) = (HashMap::new(), vec![]);
    for (i, e) in entries.iter().enumerate() {
        if root.contains_key(&e.tag) {
            continue;
        }
        match value(d, e) {
            Some(v) => {
                let at = format!("/{}", crate::json_view::pointer_escape(&e.tag));
                match v.as_array() {
                    Some(all) => edit.extend((0..all.len()).map(|k| (format!("{at}/{k}"), i + (k + 1) * BOLT))),
                    None => {
                        edit.insert(at, i);
                    }
                }
                root.insert(e.tag.clone(), v);
            }
            None if inventory(d, e).is_some() => {
                let mut items = Map::new();
                for (name, at) in inventory(d, e)? {
                    let n = i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?);
                    let path = format!("/{}/{}", crate::json_view::pointer_escape(&e.tag), crate::json_view::pointer_escape(&name));
                    edit.insert(path, entries.len() + numbers.len());
                    numbers.push(at);
                    items.insert(name, n.into());
                }
                root.insert(e.tag.clone(), items.into());
            }
            None => {
                root.insert(e.tag.clone(), Value::String(format!("({} bytes, kept as it is)", e.end - e.body)));
            }
        }
    }
    (entries.len() + numbers.len() < BOLT).then_some(())?;
    Some(TreeDoc::new(Value::Object(root), edit, KIND, Box::new(B { raw: d.to_vec(), entries, numbers })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(tag: &str, body: &[u8]) -> Vec<u8> {
        let mut v = vec![b'~', tag.len() as u8];
        v.extend(tag.as_bytes());
        v.extend((body.len() as u32).to_le_bytes());
        v.extend(body);
        v
    }

    fn single(hash: u32, val: &[u8]) -> Vec<u8> {
        let mut b = vec![0xFF];
        b.extend(hash.to_le_bytes());
        b.extend(val);
        b.push(b'{');
        b
    }

    #[test]
    fn reads_and_writes_values() {
        let mut d = entry("PlayerMoney", &single(FLOAT, &3000f32.to_le_bytes()));
        d.extend(entry("Slot1Cash", &single(INT, &5310i32.to_le_bytes())));
        d.extend(entry("floppy1in", &single(BOOL, &[0])));
        d.extend(entry("ShitCrimeTime", &single(STRING, b"\x0512:00")));
        d.extend(entry("Wheel", &[0xFF, 1, 2, 3, 4, 9, 9, 9, b'{']));
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["PlayerMoney"].as_f64(), Some(3000.0));
        assert_eq!(doc.view["ShitCrimeTime"], "12:00");
        doc.set("/PlayerMoney", Value::from(99999)).unwrap();
        doc.set("/ShitCrimeTime", Value::from("08:30:00")).unwrap();
        doc.set("/floppy1in", Value::Bool(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view["PlayerMoney"].as_f64(), Some(99999.0));
        assert_eq!(back.view["ShitCrimeTime"], "08:30:00");
        assert_eq!(back.view["floppy1in"], true);
        assert_eq!(back.view["Slot1Cash"], 5310);
        assert!(out.ends_with(&entry("Wheel", &[0xFF, 1, 2, 3, 4, 9, 9, 9, b'{'])));
    }

    #[test]
    fn inventories_can_be_changed() {
        let items = b"S\xFF\x1B\xC5\x31\xBC\0\x02\0\0\0\x04Wood\x05\0\0\0\x04Rope\x07\0\0\0{";
        let mut d = entry("Day", &single(INT, &3i32.to_le_bytes()));
        d.extend(entry("Inventory", items));
        d.extend(entry("Text", &single(STRING, b"\x02ok")));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Inventory"], serde_json::json!({"Wood": 5, "Rope": 7}));
        doc.set("/Inventory/Rope", Value::from(300)).unwrap();
        doc.set("/Text", Value::from("longer")).unwrap();
        assert!(doc.set("/Inventory/Wood", Value::from(1u64 << 40)).is_err());
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["Inventory"], serde_json::json!({"Wood": 5, "Rope": 300}));
        assert_eq!(back.view["Text"], "longer");
        for i in 0..d.len() {
            let mut bad = d.clone();
            bad[i] ^= 0x55;
            let _ = parse(&bad);
            let _ = parse(&d[..i]);
        }
    }
}
