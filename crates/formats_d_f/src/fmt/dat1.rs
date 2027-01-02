//! Insomniac Games' "DAT1" saves (Marvel's Spider-Man Remastered and Miles Morales on PC).
//!
//! The file is a header (`1TAD`, a type, the file's size, the number of sections) and a
//! table of sections (tag, offset, size). Many sections hold objects that name their own
//! fields: a 16-byte head (zero, a magic number, the field count, the size of the rest),
//! a hash and a type for each field, the offsets of the names, then the values packed
//! without gaps. Values start and end on a multiple of four; text is stored with its
//! length and two hashes, so it is shown and left alone. Numbers are written in place,
//! and the file carries no checksum over them.

use crate::tree::{child, f32_value, insert_unique, int_in, num, round_f32, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use super::bytes::u32_at;

const OBJECT: u32 = 0x0315_0044;
const INVENTORY: u32 = 0x00d0_a9df;
/// The kind of inventory entry that is held in numbers: parts, tokens and gadget refills.
const COUNTED: u32 = 0xc69d_8b53;
const DEEPEST: usize = 16;
/// The hero's experience and skill points, then the skills, one by one.
const PROGRESS: u32 = 0x586e_01a8;
const HERO: u32 = 0xf2d6_0b24;

/// Things held in numbers, by the id of what they are: the name shown and the most one can hold.
const HELD: [(&str, &str, i128); 8] = [
    ("88a946f601acfae8", "Crime tokens", i32::MAX as i128),
    ("92453b45c4aab55f", "Challenge tokens", i32::MAX as i128),
    ("bd2b928b34e57585", "Base tokens", i32::MAX as i128),
    ("880d4f9f8732b182", "Backpack tokens", i32::MAX as i128),
    ("b0cd586726eecf10", "Landmark tokens", i32::MAX as i128),
    ("89e69a8d1d66f952", "Research tokens", i32::MAX as i128),
    ("823a6e29f2785bd0", "Activity tokens", i32::MAX as i128),
    ("923dfbb3baacc5d5", "Tech parts", i32::MAX as i128),
];

/// The same in Marvel's Spider-Man 2, whose items are objects with named fields.
const ITEMS_2: &str = "/Section 65f6fa6e/Systems/13674975/SaveData/Obj/InventoryActors/Inventories/0/Inventory/Obj/Items";
const HELD_2: [(&str, i128); 2] = [("0xa647bf58317413f1", i32::MAX as i128), ("0xa28bfe321d998759", i32::MAX as i128)];

/// Sections whose contents say what they are. The rest are named by their tag.
const NAMES: [(u32, &str); 11] = [
    (0xd436_a987, "General"),
    (0x2ee9_1673, "Settings"),
    (0x00d6_f8fc, "Statistics"),
    (0x4e21_7848, "Towers"),
    (0xa026_eedb, "Landmarks"),
    (0xcd38_88a8, "Challenges"),
    (0xeccb_a896, "Trophies"),
    (0x21a6_159f, "Missions"),
    (0x1cea_6ceb, "Segments"),
    (0x8297_5026, "Dialog"),
    (0x9d1b_37dc, "Use counts"),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"1TAD") && u32_at(d, 8).is_some_and(|n| n as usize == d.len())
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// A whole number of so many bytes, with or without a sign.
    Int(usize, bool),
    F32,
    F64,
    Bool,
}

#[derive(Clone, Debug)]
struct Dat1Backend {
    raw: Vec<u8>,
    leaves: Vec<(usize, Kind)>,
    /// The highest value of a leaf, where the game has a lower one than the number type.
    most: HashMap<usize, i128>,
}

fn to_bytes(kind: Kind, v: &Value) -> Result<Vec<u8>, String> {
    let float = || v.as_f64().ok_or(problem!(Number));
    Ok(match kind {
        Kind::Int(n, signed) => {
            let bits = 8 * n as u32;
            let (min, max) = if signed { (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1) } else { (0, (1i128 << bits) - 1) };
            int_in(v, min, max, "this number")?.to_le_bytes()[..n].to_vec()
        }
        Kind::F32 => {
            let f = float()? as f32;
            if !f.is_finite() {
                return Err(problem!(OutOfRange).into());
            }
            f.to_le_bytes().to_vec()
        }
        Kind::F64 => float()?.to_le_bytes().to_vec(),
        Kind::Bool => vec![u8::from(v.as_bool().ok_or(problem!(OnOff))?)],
    })
}

impl Backend for Dat1Backend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let (at, kind) = self.leaves[*id];
            let b = to_bytes(kind, v)?;
            p.add(at, at + b.len(), b);
        }
        p.apply(&self.raw)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if self.leaves[leaf].1 == Kind::F32 {
            round_f32(v)
        } else {
            v
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if let Some(&most) = self.most.get(&leaf) {
            int_in(v, 0, most, "this number")?;
        }
        to_bytes(self.leaves[leaf].1, v).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct Build<'a> {
    d: &'a [u8],
    leaves: Vec<(usize, Kind)>,
    editable: HashMap<String, usize>,
    most: HashMap<usize, i128>,
}

impl Build<'_> {
    /// A whole number of four bytes from 0 to `most`, added to `map`.
    fn number(&mut self, map: &mut Map<String, Value>, ptr: &str, name: &str, at: usize, most: i128) -> Option<()> {
        let v = u32_at(self.d, at)?;
        let key = insert_unique(map, name, Value::from(v));
        // A save that already holds more keeps it.
        self.most.insert(self.leaves.len(), most.max(v.into()));
        self.leaf(&child(ptr, &key), at, Kind::Int(4, false));
        Some(())
    }

    fn progress(&mut self, at: usize, end: usize, ptr: &str) -> Option<(Value, &'static str)> {
        if end - at < 33 || u32_at(self.d, at + 5)? != HERO {
            return None;
        }
        // The two games differ in how many skills they have.
        let kind = match u32_at(self.d, at + 29)? {
            174 => "Marvel's Spider-Man Remastered save",
            126 => "Marvel's Spider-Man: Miles Morales save",
            _ => return None,
        };
        let mut map = Map::new();
        self.number(&mut map, ptr, "Experience", at + 9, i32::MAX.into())?;
        self.number(&mut map, ptr, "Skill points", at + 13, i32::MAX.into())?;
        Some((Value::Object(map), kind))
    }

    /// Limits for the counted things of Marvel's Spider-Man 2.
    fn limit_items(&mut self, v: &Value, ptr: &str) {
        let Some(items) = v.pointer(ptr).and_then(Value::as_array) else { return };
        for (i, item) in items.iter().enumerate() {
            let at = |field: &str| format!("/Prius/Obj/{field}");
            let id = item.pointer(&at("ItemConfigHash")).and_then(Value::as_str);
            let Some((_, most)) = HELD_2.iter().find(|(h, _)| Some(*h) == id) else { continue };
            let held = item.pointer(&at("ItemCount")).and_then(Value::as_u64).unwrap_or(0);
            if let Some(&leaf) = self.editable.get(&format!("{ptr}/{i}{}", at("ItemCount"))) {
                self.most.insert(leaf, (*most).max(held.into()));
            }
        }
    }

    fn leaf(&mut self, ptr: &str, at: usize, kind: Kind) {
        self.editable.insert(ptr.to_string(), self.leaves.len());
        self.leaves.push((at, kind));
    }

    fn name(&self, at: usize) -> Option<String> {
        let rest = self.d.get(at..)?;
        let end = rest.iter().take(100).position(|&b| b == 0)?;
        std::str::from_utf8(&rest[..end]).ok().map(str::to_string)
    }

    /// Reads the object at `at`; gives back its fields and where it ends.
    fn object(&mut self, at: usize, ptr: &str, depth: usize) -> Option<(Value, usize)> {
        if depth > DEEPEST || u32_at(self.d, at)? != 0 || u32_at(self.d, at + 4)? != OBJECT {
            return None;
        }
        let count = u32_at(self.d, at + 8)? as usize;
        let end = (at + 16).checked_add(u32_at(self.d, at + 12)? as usize).filter(|&e| e <= self.d.len())?;
        let heads = at + 16;
        let names = heads.checked_add(count.checked_mul(8)?)?;
        let mut pos = names.checked_add(count.checked_mul(4)?)?.next_multiple_of(4);
        if pos > end {
            return None;
        }
        let mut map = Map::new();
        for i in 0..count {
            let flags = u32_at(self.d, heads + 8 * i + 4)?;
            let (ty, n) = (flags >> 24, (flags >> 4 & 0xf_ffff) as usize);
            let key = unique_key(&map, &self.name(u32_at(self.d, names + 4 * i)? as usize)?);
            let p = child(ptr, &key);
            let v = if ty == 0x13 {
                // "Nothing" takes a byte, also when the field is an empty list.
                pos += n.max(1);
                if n == 0 { Value::Array(vec![]) } else { Value::Null }
            } else if n == 1 {
                let (v, next) = self.value(ty, pos, &p, depth)?;
                pos = next;
                v
            } else {
                let mut a = vec![];
                for k in 0..n {
                    let (v, next) = self.value(ty, pos, &format!("{p}/{k}"), depth)?;
                    pos = next;
                    a.push(v);
                }
                Value::Array(a)
            };
            if pos > end {
                return None;
            }
            map.insert(key, v);
        }
        (pos.next_multiple_of(4) == end).then_some((Value::Object(map), end))
    }

    fn value(&mut self, ty: u32, at: usize, ptr: &str, depth: usize) -> Option<(Value, usize)> {
        let kind = match ty {
            0x00 => Kind::Int(1, false),
            0x01 => Kind::Int(2, false),
            0x02 => Kind::Int(4, false),
            0x03 | 0x11 => Kind::Int(8, false),
            0x04 => Kind::Int(1, true),
            0x05 => Kind::Int(2, true),
            0x06 => Kind::Int(4, true),
            0x07 => Kind::Int(8, true),
            0x08 => Kind::F32,
            0x09 => Kind::F64,
            0x0f => Kind::Bool,
            0x0a => {
                let n = u32_at(self.d, at)? as usize;
                let start = at + 16;
                let text = self.d.get(start..start.checked_add(n)?)?;
                let end = start.checked_add((n + 1).next_multiple_of(4)).filter(|&e| e <= self.d.len())?;
                return Some((Value::from(String::from_utf8_lossy(text)), end));
            }
            0x0d => return self.object(at, ptr, depth + 1),
            _ => return None,
        };
        let size = match kind {
            Kind::Int(n, _) => n,
            Kind::F32 => 4,
            Kind::F64 => 8,
            Kind::Bool => 1,
        };
        let b = self.d.get(at..at + size)?;
        let v = match kind {
            Kind::Int(_, signed) => {
                let raw = b.iter().rev().fold(0u64, |v, &b| v << 8 | u64::from(b));
                let unused = 64 - 8 * size as u32;
                if signed { Value::from((raw << unused) as i64 >> unused) } else { Value::from(raw) }
            }
            Kind::F32 => f32_value(f32::from_le_bytes(b.try_into().ok()?)),
            Kind::F64 => num(f64::from_le_bytes(b.try_into().ok()?)),
            Kind::Bool if b[0] > 1 => return None,
            Kind::Bool => Value::from(b[0] == 1),
        };
        if v.is_number() || v.is_boolean() {
            self.leaf(ptr, at, kind);
        }
        Some((v, at + size))
    }

    /// The held amounts, by the id of what they are (the game stores no names).
    fn inventory(&mut self, at: usize, end: usize, ptr: &str) -> Option<Value> {
        let mut map = Map::new();
        let mut pos = at + 16;
        for _ in 0..u32_at(self.d, at + 12)? {
            let kind = u32_at(self.d, pos)?;
            let size = u32_at(self.d, pos + 4)? as usize;
            let body = pos + 8;
            pos = body.checked_add(size).filter(|&p| p <= end)?;
            if kind == COUNTED && size == 28 {
                let id: String = self.d[body + 9..body + 17].iter().map(|b| format!("{b:02x}")).collect();
                match HELD.iter().find(|(h, ..)| *h == id) {
                    Some((_, name, most)) => self.number(&mut map, ptr, name, body + 17, *most)?,
                    None => {
                        let key = insert_unique(&mut map, &format!("Amount of {id}"), Value::from(u32_at(self.d, body + 17)?));
                        self.leaf(&child(ptr, &key), body + 17, Kind::Int(4, false));
                    }
                }
            }
        }
        Some(Value::Object(map))
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| problem!(Nothing, "this DAT1 file holds nothing that can be read").into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    if !looks(d) {
        return None;
    }
    let mut b = Build { d, leaves: vec![], editable: HashMap::new(), most: HashMap::new() };
    let mut kind = "Insomniac Games save";
    let mut root = Map::new();
    let sections = usize::from(u16::from_le_bytes(d.get(12..14)?.try_into().ok()?));
    let mut table = vec![];
    for row in (0..sections).map(|i| 16 + 12 * i) {
        let (at, size) = (u32_at(d, row + 4)? as usize, u32_at(d, row + 8)? as usize);
        table.push((u32_at(d, row)?, at, at.checked_add(size).filter(|&e| e <= d.len())?));
    }
    // Every byte belongs to one section at most, so a value can't be shown twice.
    let mut by_place = table.clone();
    by_place.sort_unstable_by_key(|&(_, at, end)| (at, end));
    if by_place.windows(2).any(|w| w[0].2 > w[1].1) {
        return None;
    }
    for (tag, at, end) in table {
        let name = NAMES.iter().find(|(t, _)| *t == tag).map_or_else(|| format!("Section {tag:08x}"), |(_, n)| (*n).to_string());
        if tag == INVENTORY {
            let mark = (b.leaves.len(), "Item amounts");
            match b.inventory(at, end, &child("", mark.1)) {
                Some(v) if v.as_object().is_some_and(|m| !m.is_empty()) => {
                    root.insert(mark.1.into(), v);
                }
                _ => b.forget(mark.0),
            }
            continue;
        }
        if tag == PROGRESS {
            let known = b.leaves.len();
            match b.progress(at, end, "/Progress") {
                Some((v, game)) => {
                    root.insert("Progress".into(), v);
                    kind = game;
                }
                None => b.forget(known),
            }
            continue;
        }
        // One or more objects in a row, some after a short head of their own.
        let mut pos = at;
        while pos + 16 <= end {
            if u32_at(d, pos + 4) == Some(OBJECT) {
                let key = unique_key(&root, &name);
                let known = b.leaves.len();
                match b.object(pos, &child("", &key), 0) {
                    Some((v, next)) if next <= end => {
                        root.insert(key, v);
                        pos = next;
                        continue;
                    }
                    _ => {
                        b.forget(known);
                        break;
                    }
                }
            }
            pos += 4;
        }
    }
    if b.leaves.is_empty() {
        return None;
    }
    let root = Value::Object(root);
    if root.pointer(ITEMS_2).is_some() {
        kind = "Marvel's Spider-Man 2 save";
        b.limit_items(&root, ITEMS_2);
    }
    let backend = Dat1Backend { raw: d.to_vec(), leaves: b.leaves, most: b.most };
    Some(TreeDoc::new(root, b.editable, kind, Box::new(backend)).with_note(crate::i18n::tx(
        "Play state, settings, challenge times and trophies are in here by name. Items only have ids: compare an amount with the game to tell which one it is. Text can't be changed.",
    )))
}

impl Build<'_> {
    /// Drops what was collected from a part that turned out not to be readable.
    fn forget(&mut self, from: usize) {
        self.leaves.truncate(from);
        self.editable.retain(|_, id| *id < from);
        self.most.retain(|id, _| *id < from);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object(fields: &[(u32, u32)], values: &[u8]) -> Vec<u8> {
        let mut values = values.to_vec();
        while values.len() % 4 != 0 {
            values.push(0);
        }
        let mut o = vec![0; 4];
        o.extend(OBJECT.to_le_bytes());
        o.extend((fields.len() as u32).to_le_bytes());
        o.extend((12 * fields.len() as u32 + values.len() as u32).to_le_bytes());
        for (flags, _) in fields {
            o.extend([1, 2, 3, 4]);
            o.extend(flags.to_le_bytes());
        }
        for (_, name) in fields {
            o.extend(name.to_le_bytes());
        }
        o.extend(values);
        o
    }

    fn sample() -> Vec<u8> {
        let names = b"Level\0Plus\0Time\0Where\0Suit\0None\0\0\0\0\0";
        let base = 16 + 24;
        let at = |s: &str| base + names.windows(s.len()).position(|w| w == s.as_bytes()).unwrap() as u32;
        let mut inner = vec![7u8];
        inner.extend((-3i32).to_le_bytes());
        let inner = object(&[(0x0000_0010, at("Level")), (0x0600_0010, at("Time"))], &inner);
        // A flag, then a number, text and an object packed straight behind it.
        let mut v = vec![1u8];
        v.extend(20u32.to_le_bytes());
        v.extend(5u32.to_le_bytes());
        v.extend([9; 12]);
        v.extend(b"Miles\0\0\0");
        v.extend(1.5f32.to_le_bytes());
        v.extend(2.5f32.to_le_bytes());
        v.push(0);
        let main = object(&[(0x0f00_0010, at("Plus")), (0x0200_0010, at("Level")), (0x0a00_0010, at("Suit")), (0x0800_0020, at("Time")), (0x1300_0000, at("None"))], &v);
        let mut nested = object(&[(0x0d00_0010, at("Where"))], &inner);
        nested.splice(0..0, *b"2EMG");
        let mut inv = vec![1, 0, 0, 0, 2, 0, 0, 0];
        inv.extend(b"INVT");
        inv.extend(1u32.to_le_bytes());
        inv.extend(COUNTED.to_le_bytes());
        inv.extend(28u32.to_le_bytes());
        inv.push(0x3f);
        inv.extend([0xab; 16]);
        inv.extend(42u32.to_le_bytes());
        inv.extend([0; 7]);
        let mut general = nested;
        general.extend(main);
        let mut o = b"1TAD\x08\0\0\0\0\0\0\0\x02\0\0\0".to_vec();
        let first = base as usize + names.len();
        for (tag, off, len) in [(0xd436_a987u32, first, general.len()), (INVENTORY, first + general.len(), inv.len())] {
            for n in [tag, off as u32, len as u32] {
                o.extend(n.to_le_bytes());
            }
        }
        o.extend(names);
        o.extend(general);
        o.extend(inv);
        let n = o.len() as u32;
        o[8..12].copy_from_slice(&n.to_le_bytes());
        o
    }

    #[test]
    fn named_values_and_amounts_are_edited_in_place() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view["General"], json!({"Where": {"Level": 7, "Time": -3}}));
        assert_eq!(doc.view["General (2)"], json!({"Plus": true, "Level": 20, "Suit": "Miles", "Time": [1.5, 2.5], "None": []}));
        assert_eq!(doc.view["Item amounts"], json!({"Amount of abababababababab": 42}));
        doc.set("/General (2)/Plus", json!(false)).unwrap();
        doc.set("/General (2)/Time/1", json!(0.1)).unwrap();
        doc.set("/General/Where/Time", json!(-40000)).unwrap();
        doc.set("/Item amounts/Amount of abababababababab", json!(999)).unwrap();
        assert!(doc.set("/General/Where/Level", json!(256)).is_err());
        assert!(!doc.editable.contains_key("/General (2)/Suit"));
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), raw.len());
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn experience_and_points_have_limits() {
        let mut progress = vec![9, 1, 0, 0, 0];
        for n in [HERO, 92_594, 3, 1, 5, 0, 174] {
            progress.extend(n.to_le_bytes());
        }
        progress.push(0);
        let mut o = b"1TAD\x08\0\0\0\0\0\0\0\x01\0\0\0".to_vec();
        for n in [PROGRESS, 28, progress.len() as u32] {
            o.extend(n.to_le_bytes());
        }
        o.extend(progress);
        let n = o.len() as u32;
        o[8..12].copy_from_slice(&n.to_le_bytes());
        let mut doc = parse(&o).unwrap();
        assert_eq!(doc.kind_name, "Marvel's Spider-Man Remastered save");
        assert_eq!(doc.view["Progress"], json!({"Experience": 92_594, "Skill points": 3}));
        doc.set("/Progress/Skill points", json!(99)).unwrap();
        assert!(doc.set("/Progress/Skill points", json!(5_000_000_000i64)).is_err());
        assert!(doc.set("/Progress/Experience", json!(-1)).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn damaged_files_are_refused_or_read_without_a_crash() {
        let raw = sample();
        for i in 0..raw.len() {
            for v in [0u8, 0x7f, 0xff] {
                let mut d = raw.clone();
                d[i] = v;
                if let Ok(doc) = parse(&d) {
                    assert_eq!(doc.to_bytes().unwrap(), d);
                }
            }
        }
        assert!(parse(&raw[..raw.len() - 1]).is_err());
        // Two sections over the same bytes.
        let mut twice = raw.clone();
        twice.copy_within(20..28, 32);
        assert!(parse(&twice).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
