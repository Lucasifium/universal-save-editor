//! Darkest Dungeon (2016) profile files: `persist.*.json` in a `profile_<n>` folder. Despite
//! the name they are binary "DSON" files (format documented by robojumper's
//! DarkestDungeonSaveEditor, MIT; the type rules below follow its `DsonTypes`/`DsonField`).
//!
//! A 64-byte header, a table of objects (Meta1), a table of fields (Meta2: name hash, offset,
//! info bits) and the data block, where each field is its name (NUL-terminated) and then its
//! value. Values carry no type: one byte is a bool (or a character), four aligned bytes an
//! int (or a float, for a few known names), an int length and that many bytes a string, and a
//! string starting with the DSON magic is a whole embedded file (each hero in the roster).
//!
//! The file is read into fields and written again from them, so quirks and trinkets can be added
//! and removed: the tables and offsets are counted afresh. There is no checksum.

use crate::tree::{f32_value, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const MAGIC: [u8; 4] = [0x01, 0xB1, 0x00, 0x00];

pub fn looks(d: &[u8]) -> bool {
    d.len() >= 0x40 && d[..4] == MAGIC && u32_at(d, 8) == Some(0x40)
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    d.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
}

/// The game's string hash (field names, and many ids stored as ints).
pub fn name_hash(s: impl AsRef<[u8]>) -> u32 {
    s.as_ref().iter().fold(0u32, |h, b| h.wrapping_mul(53).wrapping_add(u32::from(*b)))
}

// Field names whose type can't be told from the size (from robojumper's DsonTypes). A
// pattern is matched against the field's name and its parents' names, last part first.
const FLOATS: &[&[&str]] = &[&["current_hp"], &["m_Stress"], &["actor", "buff_group", "*", "amount"], &["chapters", "*", "*", "percent"], &["non_rolled_additional_chances", "*", "chance"]];
const INT_VECTORS: &[&[&str]] = &[
    &["read_page_indexes"],
    &["raid_read_page_indexes"],
    &["raid_unread_page_indexes"],
    &["dungeons_unlocked"],
    &["played_video_list"],
    &["trinket_retention_ids"],
    &["last_party_guids"],
    &["dungeon_history"],
    &["buff_group_guids"],
    &["result_event_history"],
    &["dead_hero_entries"],
    &["additional_mash_disabled_infestation_monster_class_ids"],
    &["mash", "valid_additional_mash_entry_indexes"],
    &["party", "heroes"],
    &["skill_cooldown_keys"],
    &["skill_cooldown_values"],
    &["bufferedSpawningSlotsAvailable"],
    &["curioGroups", "*", "curios"],
    &["curioGroups", "*", "curio_table_entries"],
    &["raid_finish_quirk_monster_class_ids"],
    &["narration_audio_event_queue_tags"],
    &["dispatched_events"],
    &["backer_heroes", "*", "combat_skills"],
    &["backer_heroes", "*", "camping_skills"],
    &["backer_heroes", "*", "quirks"],
];
const STRING_VECTORS: &[&[&str]] = &[&["goal_ids"], &["roaming_dungeon_2_ids", "*", "s"], &["quirk_group"], &["backgroundNames"], &["backgroundGroups", "*", "backgrounds"], &["backgroundGroups", "*", "background_table_entries"]];
const FLOAT_ARRAYS: &[&[&str]] = &[&["map", "bounds"], &["areas", "*", "bounds"], &["areas", "*", "tiles", "*", "mappos"], &["areas", "*", "tiles", "*", "sidepos"]];
const TWO_INTS: &[&[&str]] = &[&["killRange"]];

/// `chain` is the field's name, then its parent's, and so on.
fn is_a(table: &[&[&str]], chain: &[&str]) -> bool {
    table.iter().any(|pat| pat.len() <= chain.len() && pat.iter().rev().zip(chain).all(|(p, c)| *p == "*" || p == c))
}

/// Limits for values the game keeps in a known range.
fn range_for(chain: &[&str]) -> Option<(i64, i64)> {
    Some(match chain {
        ["m_Stress", ..] => (0, 200),
        ["current_hp", ..] => (0, 999),
        // Equipment ranks count from 0 (a fresh recruit) to 4 (the fifth level).
        ["weapon_rank" | "armour_rank", ..] => (0, 4),
        ["resolveXp", ..] => (0, i32::MAX as i64),
        ["amount", _, "wallet", ..] => (0, i32::MAX as i64),
        // Trinkets and estate items: how many of each the estate holds.
        ["amount", _, "items", ..] => (1, 999),
        _ => return None,
    })
}

/// Texts that can be changed: names, and which item an entry is. Others tie files together.
fn text_editable(chain: &[&str]) -> bool {
    matches!(chain, ["name", "actor", ..] | ["estatename", ..] | ["id", _, "items", ..])
}

/// Groups whose entries can be added and removed as a whole.
fn group_editable(chain: &[&str]) -> bool {
    matches!(chain, ["quirks", "base_root", ..] | ["items", "trinkets" | "estate_items", "base_root", ..])
}

/// Embedded files go this deep at most; the game's own go one deep.
const DEEPEST: usize = 4;

/// Objects inside objects go this deep at most; the game's own stay under ten.
const NESTED: usize = 64;

#[derive(Clone, Debug)]
struct Dson {
    /// The header as read; its counts are written afresh.
    header: Vec<u8>,
    fields: Vec<Field>,
}

#[derive(Clone, Debug)]
struct Field {
    name: Vec<u8>,
    /// The field's info bits that are neither its name's length nor which object it is.
    bits: u32,
    /// What fills the space up to an aligned value: the game leaves whatever was there.
    gap: [u8; 3],
    value: Data,
}

#[derive(Clone, Debug)]
enum Data {
    Object(Vec<Field>),
    /// A bool or a character: one byte right after the name.
    Byte(u8),
    /// Anything else, from the next multiple of 4 on.
    Aligned(Vec<u8>),
    File(Dson),
}

fn u32s(v: &[usize]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(v.len() * 4);
    for n in v {
        out.extend(u32::try_from(*n).map_err(|_| problem!(WontFit))?.to_le_bytes());
    }
    Ok(out)
}

/// Fills `out` up to the next multiple of 4 from `gap`.
fn pad(out: &mut Vec<u8>, gap: [u8; 3]) {
    let n = out.len().next_multiple_of(4) - out.len();
    out.extend(&gap[..n]);
}

/// The objects and fields of a file being written.
#[derive(Default)]
struct Tables {
    objects: Vec<[usize; 4]>,
    fields: Vec<(u32, usize, u32)>,
    data: Vec<u8>,
}

/// The parent of a field at the top of a file.
const NO_PARENT: usize = u32::MAX as usize;

impl Tables {
    /// Adds `f`; how many fields that made, itself included.
    fn put(&mut self, f: &Field, parent: usize) -> Result<usize, String> {
        let at = self.fields.len();
        let info = f.bits | ((f.name.len() as u32 + 1) << 2);
        self.fields.push((name_hash(&f.name), self.data.len(), info));
        self.data.extend(&f.name);
        self.data.push(0);
        match &f.value {
            Data::Object(kids) => {
                let i = self.objects.len();
                self.fields[at].2 |= 1 | ((i as u32) << 11);
                self.objects.push([parent, at, kids.len(), 0]);
                let mut all = 0;
                for k in kids {
                    all += self.put(k, i)?;
                }
                self.objects[i][3] = all;
                return Ok(all + 1);
            }
            Data::Byte(b) => self.data.push(*b),
            Data::Aligned(d) => {
                pad(&mut self.data, f.gap);
                self.data.extend(d);
            }
            Data::File(file) => {
                pad(&mut self.data, f.gap);
                let d = file.write()?;
                self.data.extend(u32s(&[d.len()])?);
                self.data.extend(d);
            }
        }
        Ok(1)
    }
}

impl Dson {
    fn read(d: &[u8], depth: usize) -> Result<Self, String> {
        if !looks(d) {
            return Err(problem!(OtherFile, "not a Darkest Dungeon file").into());
        }
        let at = |o: usize| u32_at(d, o).unwrap_or(0) as usize;
        let (n1, m1, n2, m2, dlen, doff) = (at(0x14), at(0x18), at(0x2C), at(0x30), at(0x38), at(0x3C));
        let fits = |off: usize, n: usize, size: usize| n < 10_000_000 && off.checked_add(n * size).is_some_and(|e| e <= d.len());
        if !fits(m1, n1, 16) || !fits(m2, n2, 12) || !fits(doff, dlen, 1) {
            return Err("the file's tables don't fit in it".into());
        }
        let data = &d[doff..doff + dlen];
        let entries: Vec<(u32, usize, u32)> = (0..n2).map(|i| (at(m2 + 12 * i) as u32, at(m2 + 12 * i + 4), at(m2 + 12 * i + 8) as u32)).collect();
        if entries.windows(2).any(|w| w[0].1 >= w[1].1) {
            return Err(problem!(Damaged, "the fields are not in order").into());
        }
        // The objects being filled: each with how many fields it still lacks.
        let mut open: Vec<(Field, usize)> = vec![];
        let mut fields = vec![];
        for (n, &(sum, off, info)) in entries.iter().enumerate() {
            let len = ((info >> 2) & 0x1FF) as usize;
            let start = off.saturating_add(len);
            if len == 0 || start > dlen || data[start - 1] != 0 {
                return Err(problem!(Damaged, fmt "bad field name at {off:#x}"));
            }
            let name = data[off..start - 1].to_vec();
            if name_hash(&name) != sum {
                return Err(problem!(Damaged, fmt "field name {:?} doesn't match its hash", String::from_utf8_lossy(&name)));
            }
            let mut f = Field { name, bits: info & !0x7FD, gap: [0; 3], value: Data::Object(vec![]) };
            if info & 1 == 1 {
                f.bits &= !(0xF_FFFF << 11);
                let i = ((info >> 11) & 0xF_FFFF) as usize;
                if i >= n1 {
                    return Err(problem!(Damaged, "bad object index").into());
                }
                let kids = at(m1 + 16 * i + 8);
                if kids > 0 {
                    if open.len() >= NESTED {
                        return Err(problem!(Layout, "objects inside objects go too deep").into());
                    }
                    open.push((f, kids));
                    continue;
                }
            } else {
                let end = entries.get(n + 1).map_or(dlen, |e| e.1);
                let raw = data.get(start..end).ok_or(problem!(Damaged, "bad field size"))?;
                for (g, b) in f.gap.iter_mut().zip(raw.iter().take(start.next_multiple_of(4) - start)) {
                    *g = *b;
                }
                f.value = Data::read(raw, start, depth);
            }
            // This field is whole; so is every object whose last one it was.
            loop {
                let Some((top, left)) = open.last_mut() else {
                    fields.push(f);
                    break;
                };
                if let Data::Object(kids) = &mut top.value {
                    kids.push(f);
                }
                *left -= 1;
                if *left > 0 {
                    break;
                }
                f = open.pop().expect("just looked at").0;
            }
        }
        if !open.is_empty() {
            return Err(problem!(CutOff, "the file ends inside an object").into());
        }
        Ok(Dson { header: d[..0x40].to_vec(), fields })
    }

    fn write(&self) -> Result<Vec<u8>, String> {
        let mut t = Tables::default();
        for f in &self.fields {
            t.put(f, NO_PARENT)?;
        }
        let (n1, n2) = (t.objects.len(), t.fields.len());
        if n1 > 0xF_FFFF {
            return Err(problem!(WontFit).into());
        }
        let m2 = 0x40 + 16 * n1;
        let doff = m2 + 12 * n2;
        let mut out = self.header.clone();
        for (at, v) in [(0x10, 16 * n1), (0x14, n1), (0x18, 0x40), (0x2C, n2), (0x30, m2), (0x38, t.data.len()), (0x3C, doff)] {
            out[at..at + 4].copy_from_slice(&u32s(&[v])?);
        }
        for o in &t.objects {
            out.extend(u32s(o)?);
        }
        for (hash, off, info) in t.fields {
            out.extend(hash.to_le_bytes());
            out.extend(u32s(&[off])?);
            out.extend(info.to_le_bytes());
        }
        out.extend(t.data);
        Ok(out)
    }
}

impl Data {
    /// A value from everything between its name and the next field; `start` is where that is.
    fn read(raw: &[u8], start: usize, depth: usize) -> Data {
        if let [b] = raw {
            return Data::Byte(*b);
        }
        let a = raw.get(start.next_multiple_of(4) - start..).unwrap_or_default();
        if depth < DEEPEST && a.len() > 4 && u32_at(a, 0) == u32::try_from(a.len() - 4).ok() {
            if let Ok(f) = Dson::read(&a[4..], depth + 1) {
                return Data::File(f);
            }
        }
        Data::Aligned(a.to_vec())
    }
}

fn i32s(a: &[u8]) -> Vec<i32> {
    a.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect()
}

/// A field as it is shown, and whether that can be changed.
fn shown(data: &Data, chain: &[&str]) -> (Value, bool) {
    let numbers = |a: &[u8]| Value::Array(i32s(a).into_iter().map(Value::from).collect());
    let a = match data {
        Data::Object(kids) => return (view(kids, chain), group_editable(chain)),
        Data::File(f) => return (view(&f.fields, chain), false),
        Data::Byte(c @ 0x20..=0x7E) => return (Value::from((*c as char).to_string()), false),
        Data::Byte(b) => return (Value::Bool(*b != 0), *b <= 1),
        Data::Aligned(a) => a.as_slice(),
    };
    if is_a(FLOAT_ARRAYS, chain) {
        return (a.chunks_exact(4).map(|c| f32_value(f32::from_le_bytes(c.try_into().unwrap()))).collect(), false);
    }
    if is_a(INT_VECTORS, chain) && a.len() >= 4 {
        let n = i32s(&a[..4])[0];
        if n >= 0 && a.len() == (n as usize + 1) * 4 {
            return (numbers(&a[4..]), false);
        }
    }
    if is_a(STRING_VECTORS, chain) {
        if let Some(v) = string_vector(a) {
            return (v.into_iter().map(Value::from).collect(), false);
        }
    }
    if let Ok(four) = <[u8; 4]>::try_from(a) {
        return if is_a(FLOATS, chain) { (f32_value(f32::from_le_bytes(four)), true) } else { (Value::from(i32::from_le_bytes(four)), true) };
    }
    if is_a(TWO_INTS, chain) && a.len() == 8 {
        return (numbers(a), false);
    }
    if a.len() == 8 && a[0] <= 1 && a[4] <= 1 {
        return (Value::Array(vec![Value::Bool(a[0] != 0), Value::Bool(a[4] != 0)]), false);
    }
    if a.len() >= 5 && u32_at(a, 0) == u32::try_from(a.len() - 4).ok() {
        let text = a[4..].strip_suffix(&[0]).unwrap_or(&a[4..]);
        return (Value::from(String::from_utf8_lossy(text)), text_editable(chain) && std::str::from_utf8(text).is_ok());
    }
    let hex: String = a.iter().take(32).map(|x| format!("{x:02x}")).collect();
    (Value::from(format!("<{} bytes: {hex}>", a.len())), false)
}

/// The key each field is shown under: its name, numbered when the object has it more than once.
fn keys(fields: &[Field]) -> Vec<String> {
    let mut used = HashSet::new();
    let mut out = vec![];
    for f in fields {
        let name = String::from_utf8_lossy(&f.name).into_owned();
        let mut k = name.clone();
        let mut n = 2;
        while used.contains(&k) {
            k = format!("{name} ({n})");
            n += 1;
        }
        used.insert(k.clone());
        out.push(k);
    }
    out
}

/// `name`, then the names around it.
fn inside<'a>(name: &'a str, chain: &[&'a str]) -> Vec<&'a str> {
    [&[name], chain].concat()
}

fn view(fields: &[Field], chain: &[&str]) -> Value {
    let one = |(k, f): (String, &Field)| {
        let name = String::from_utf8_lossy(&f.name);
        let v = shown(&f.value, &inside(&name, chain)).0;
        (k, v)
    };
    Value::Object(keys(fields).into_iter().zip(fields).map(one).collect())
}

/// A value that can be changed: the names from it outwards, and one of its kind.
#[derive(Clone, Debug)]
struct Leaf {
    chain: Vec<String>,
    like: Value,
}

impl Leaf {
    fn chain(&self) -> Vec<&str> {
        self.chain.iter().map(String::as_str).collect()
    }
}

/// Every value that can be changed, with its pointer.
fn editable(fields: &[Field], at: &str, chain: &[&str], out: &mut Vec<(String, Leaf)>) {
    for (k, f) in keys(fields).into_iter().zip(fields) {
        let name = String::from_utf8_lossy(&f.name);
        let chain = inside(&name, chain);
        let p = format!("{at}/{}", crate::tree::esc(&k));
        if let (v, true) = shown(&f.value, &chain) {
            let like = if v.is_object() { Value::Object(Map::new()) } else { v };
            out.push((p.clone(), Leaf { chain: chain.iter().map(|s| s.to_string()).collect(), like }));
        }
        match &f.value {
            Data::Object(kids) => editable(kids, &p, &chain, out),
            Data::File(d) => editable(&d.fields, &p, &chain, out),
            _ => {}
        }
    }
}

/// `v` as the file stores it, for a value the file had as `old`, or didn't have.
fn stored(v: &Value, old: Option<&Data>, chain: &[&str]) -> Result<Data, String> {
    if let Some(o) = old {
        if shown(o, chain).0 == *v {
            return Ok(o.clone());
        }
    }
    let wrong = || format!("{v} doesn't fit in {}", chain.first().copied().unwrap_or_default());
    Ok(match (v, old) {
        (Value::Object(m), Some(Data::File(f))) => Data::File(Dson { header: f.header.clone(), fields: with(m, &f.fields, chain)? }),
        (Value::Object(m), Some(Data::Object(kids))) => Data::Object(with(m, kids, chain)?),
        (Value::Object(m), None) => Data::Object(with(m, &[], chain)?),
        (Value::Bool(b), Some(Data::Byte(_)) | None) => Data::Byte(u8::from(*b)),
        (Value::Number(n), Some(Data::Aligned(_)) | None) => {
            if is_a(FLOATS, chain) {
                let f = n.as_f64().map(|f| f as f32).filter(|f| f.is_finite()).ok_or_else(wrong)?;
                Data::Aligned(f.to_le_bytes().to_vec())
            } else {
                Data::Aligned(n.as_i64().and_then(|n| i32::try_from(n).ok()).ok_or_else(wrong)?.to_le_bytes().to_vec())
            }
        }
        (Value::String(s), Some(Data::Aligned(_)) | None) if !s.contains('\0') => {
            let mut a = u32s(&[s.len() + 1])?;
            a.extend(s.as_bytes());
            a.push(0);
            Data::Aligned(a)
        }
        _ => return Err(wrong()),
    })
}

/// The fields of an object after a change: the ones it had in their order, then the new ones.
fn with(m: &Map<String, Value>, old: &[Field], chain: &[&str]) -> Result<Vec<Field>, String> {
    let mut out = vec![];
    let keys = keys(old);
    for (k, f) in keys.iter().zip(old) {
        if let Some(v) = m.get(k) {
            let name = String::from_utf8_lossy(&f.name);
            out.push(Field { name: f.name.clone(), bits: f.bits, gap: f.gap, value: stored(v, Some(&f.value), &inside(&name, chain))? });
        }
    }
    for (k, v) in m.iter().filter(|(k, _)| !keys.contains(k)) {
        // The length of a name has nine bits, and its end is a zero.
        if k.is_empty() || k.len() > 0x1FE || k.contains('\0') {
            return Err(format!("{k:?} can't be a name here"));
        }
        out.push(Field { name: k.as_bytes().to_vec(), bits: 0, gap: [0; 3], value: stored(v, None, &inside(k, chain))? });
    }
    Ok(out)
}

/// A count, then strings (each its length and text), aligned to 4 between them.
fn string_vector(a: &[u8]) -> Option<Vec<String>> {
    let n = i32::from_le_bytes(a.get(..4)?.try_into().ok()?);
    let mut pos = 4;
    let mut out = vec![];
    for i in 0..n.max(0) {
        let len = i32::from_le_bytes(a.get(pos..pos + 4)?.try_into().ok()?);
        let len = usize::try_from(len).ok()?;
        let s = a.get(pos + 4..pos + 4 + len)?;
        out.push(String::from_utf8_lossy(s.strip_suffix(&[0]).unwrap_or(s)).into_owned());
        pos += 4 + len;
        if i < n - 1 {
            pos += (4 - (pos - 4) % 4) % 4;
        }
    }
    Some(out)
}

#[derive(Clone, Debug)]
struct Profile {
    raw: Arc<Vec<u8>>,
    file: Arc<Dson>,
    leaves: Arc<Vec<Leaf>>,
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let file = Dson::read(d, 0)?;
    let root = view(&file.fields, &[]);
    let mut list = vec![];
    // A file that wouldn't be written back exactly as it is can only be looked at.
    if file.write().is_ok_and(|w| w == d) {
        editable(&file.fields, "", &[], &mut list);
    }
    let kind = if root.pointer("/base_root/wallet").is_some() {
        "Darkest Dungeon estate"
    } else if root.pointer("/base_root/heroes").is_some() {
        "Darkest Dungeon roster"
    } else {
        "Darkest Dungeon save file"
    };
    let pointers: HashMap<String, usize> = list.iter().enumerate().map(|(i, l)| (l.0.clone(), i)).collect();
    let leaves = Arc::new(list.into_iter().map(|l| l.1).collect());
    Ok(TreeDoc::new(root, pointers, kind, Box::new(Profile { raw: Arc::new(d.to_vec()), file: Arc::new(file), leaves })))
}

impl Backend for Profile {
    fn write(&self, view_now: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.to_vec());
        }
        let root = view_now.as_object().ok_or(problem!(OtherFile, "not a save any more"))?;
        let out = Dson { header: self.file.header.clone(), fields: with(root, &self.file.fields, &[])? }.write()?;
        if Dson::read(&out, 0).map_or(true, |f| view(&f.fields, &[]) != *view_now) {
            return Err(problem!(Reread, "the save no longer reads the same after this change").into());
        }
        Ok(out)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if v.is_number() && self.leaves.get(leaf).is_some_and(|l| is_a(FLOATS, &l.chain())) {
            return crate::tree::round_f32(v);
        }
        v
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Some(l) = self.leaves.get(leaf) else { return Ok(()) };
        if std::mem::discriminant(v) != std::mem::discriminant(&l.like) {
            return Err(problem!(WrongPlace, fmt "{v} doesn't fit here"));
        }
        let chain = l.chain();
        if let (Some((lo, hi)), Some(n)) = (range_for(&chain), v.as_f64()) {
            if n < lo as f64 || n > hi as f64 {
                return Err(format!("{lo} to {hi}"));
            }
        }
        stored(v, None, &chain).map(|_| ())
    }

    fn reshapes(&self, leaf: usize) -> bool {
        self.leaves.get(leaf).is_some_and(|l| l.like.is_object())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;

    /// A field for `dson`: name, then a value of this kind.
    pub enum F {
        Obj(&'static str, Vec<F>),
        Int(&'static str, i32),
        Float(&'static str, f32),
        Bool(&'static str, bool),
        Str(&'static str, String),
        File(&'static str, Vec<u8>),
    }

    /// Builds a DSON file from a field tree (the way the game lays it out).
    pub fn dson(root: Vec<F>) -> Vec<u8> {
        let mut data: Vec<u8> = vec![];
        let mut m1: Vec<[i32; 4]> = vec![];
        let mut m2: Vec<[u32; 3]> = vec![];
        fn put(f: &F, parent: i32, data: &mut Vec<u8>, m1: &mut Vec<[i32; 4]>, m2: &mut Vec<[u32; 3]>) -> usize {
            let name = match f {
                F::Obj(n, _) | F::Int(n, _) | F::Float(n, _) | F::Bool(n, _) | F::Str(n, _) | F::File(n, _) => *n,
            };
            let off = data.len() as u32;
            data.extend(name.as_bytes());
            data.push(0);
            let nl = (name.len() as u32 + 1) << 2;
            let align = |data: &mut Vec<u8>| {
                while data.len() % 4 != 0 {
                    data.push(0);
                }
            };
            let my = m2.len();
            m2.push([name_hash(name), off, nl]);
            match f {
                F::Obj(_, kids) => {
                    let idx = m1.len();
                    m1.push([parent, my as i32, kids.len() as i32, 0]);
                    m2[my][2] |= 1 | ((idx as u32) << 11);
                    let mut all = 0;
                    for k in kids {
                        all += 1 + put(k, idx as i32, data, m1, m2);
                    }
                    m1[idx][3] = all as i32;
                    return all;
                }
                F::Int(_, v) => {
                    align(data);
                    data.extend(v.to_le_bytes());
                }
                F::Float(_, v) => {
                    align(data);
                    data.extend(v.to_le_bytes());
                }
                F::Bool(_, v) => data.push(u8::from(*v)),
                F::Str(_, s) => {
                    align(data);
                    data.extend((s.len() as i32 + 1).to_le_bytes());
                    data.extend(s.as_bytes());
                    data.push(0);
                }
                F::File(_, f) => {
                    align(data);
                    data.extend((f.len() as i32).to_le_bytes());
                    data.extend(f);
                }
            }
            0
        }
        for f in &root {
            put(f, -1, &mut data, &mut m1, &mut m2);
        }
        let m1off = 0x40;
        let m2off = m1off + 16 * m1.len();
        let doff = m2off + 12 * m2.len();
        let mut out = MAGIC.to_vec();
        for v in [0x5E55u32, 0x40, 0, (16 * m1.len()) as u32, m1.len() as u32, m1off as u32, 0, 0, 0, 0, m2.len() as u32, m2off as u32, 0, data.len() as u32, doff as u32] {
            out.extend(v.to_le_bytes());
        }
        for e in &m1 {
            e.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        for e in &m2 {
            e.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        out.extend(data);
        out
    }

    pub fn estate() -> Vec<u8> {
        let wallet = |i: &'static str, n: i32, t: &str| F::Obj(i, vec![F::Int("amount", n), F::Str("type", t.into())]);
        dson(vec![F::Obj(
            "base_root",
            vec![
                F::Int("version", 34),
                F::Obj("wallet", vec![wallet("0", 1234, "gold"), wallet("1", 5, "bust"), wallet("2", 7, "crest")]),
                F::Obj("trinkets", vec![F::Obj("items", vec![F::Obj("0", vec![F::Str("id", "lucky_dice".into()), F::Str("type", "trinket".into()), F::Int("amount", 1)])])]),
                F::Obj("empty", vec![]),
            ],
        )])
    }

    pub fn roster() -> Vec<u8> {
        let hero = dson(vec![F::Obj(
            "base_root",
            vec![
                F::Obj("actor", vec![F::Str("name", "Testa".into()), F::Float("current_hp", 25.5)]),
                F::Str("heroClass", "vestal".into()),
                F::Int("resolveXp", 3),
                F::Float("m_Stress", 40.0),
                F::Bool("visited_deaths_door", false),
                F::Int("weapon_rank", 1),
                F::Int("armour_rank", 0),
                F::Obj("quirks", vec![F::Obj("steady", vec![F::Bool("is_new", false), F::Bool("is_locked", false), F::Int("mission_count", 1)])]),
                F::Obj("trinkets", vec![F::Obj("items", vec![F::Obj("0", vec![F::Str("id", "focus_ring".into()), F::Str("type", "trinket".into()), F::Int("amount", 1)])])]),
                F::Obj("skills", vec![F::Obj("selected_combat_skills", vec![F::Int("judgement", 0)])]),
            ],
        )]);
        dson(vec![F::Obj("base_root", vec![F::Obj("heroes", vec![F::Obj("7", vec![F::Obj("hero_file_data", vec![F::File("raw_data", hero)])])]), F::Int("nextGuid", 8)])])
    }

    #[test]
    fn reads_estate_and_edits_gold() {
        let d = estate();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Darkest Dungeon estate");
        assert_eq!(doc.view.pointer("/base_root/wallet/0/amount"), Some(&Value::from(1234)));
        assert_eq!(doc.view.pointer("/base_root/wallet/2/type"), Some(&Value::from("crest")));
        assert_eq!(doc.view.pointer("/base_root/trinkets/items/0/id"), Some(&Value::from("lucky_dice")));
        assert_eq!(doc.view.pointer("/base_root/empty"), Some(&Value::Object(Map::new())));
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/base_root/wallet/0/amount", Value::from(-1)).is_err());
        doc.set("/base_root/wallet/0/amount", Value::from(99_999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/base_root/wallet/0/amount"), Some(&Value::from(99_999)));
        assert_eq!(again.view.pointer("/base_root/wallet/1/amount"), Some(&Value::from(5)));
    }

    #[test]
    fn reads_heroes_inside_the_roster() {
        let d = roster();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Darkest Dungeon roster");
        let h = "/base_root/heroes/7/hero_file_data/raw_data/base_root";
        assert_eq!(doc.view.pointer(&format!("{h}/actor/name")), Some(&Value::from("Testa")));
        assert_eq!(doc.view.pointer(&format!("{h}/m_Stress")).and_then(Value::as_f64), Some(40.0));
        assert_eq!(doc.view.pointer(&format!("{h}/visited_deaths_door")), Some(&Value::Bool(false)));
        assert_eq!(doc.view.pointer("/base_root/nextGuid"), Some(&Value::from(8)));
        assert!(doc.set(&format!("{h}/m_Stress"), Value::from(250.0)).is_err());
        assert!(doc.set(&format!("{h}/weapon_rank"), Value::from(5)).is_err());
        doc.set(&format!("{h}/m_Stress"), Value::from(0.0)).unwrap();
        doc.set(&format!("{h}/resolveXp"), Value::from(30)).unwrap();
        doc.set(&format!("{h}/weapon_rank"), Value::from(4)).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer(&format!("{h}/m_Stress")).and_then(Value::as_f64), Some(0.0));
        assert_eq!(again.view.pointer(&format!("{h}/resolveXp")), Some(&Value::from(30)));
        assert_eq!(again.view.pointer(&format!("{h}/weapon_rank")), Some(&Value::from(4)));
        assert_eq!(again.view.pointer(&format!("{h}/actor/current_hp")).and_then(Value::as_f64), Some(25.5));
    }

    #[test]
    fn quirks_trinkets_and_names_can_be_added_and_taken_out() {
        let d = roster();
        let mut doc = parse(&d).unwrap();
        let h = "/base_root/heroes/7/hero_file_data/raw_data/base_root";
        let before = doc.view.pointer(&format!("{h}/quirks")).unwrap().clone();
        let quirk = serde_json::json!({"is_new": false, "is_locked": true, "mission_count": 0});
        doc.set(&format!("{h}/quirks"), serde_json::json!({"tough": quirk, "nervous": quirk})).unwrap();
        doc.set(&format!("{h}/actor/name"), Value::from("Someone Else")).unwrap();
        assert!(!doc.editable.contains_key(&format!("{h}/heroClass")));
        let out = doc.to_bytes().unwrap();
        let mut again = parse(&out).unwrap();
        assert_eq!(again.view, doc.view);
        again.set(&format!("{h}/quirks"), serde_json::json!({"tough": quirk})).unwrap();
        again.set(&format!("{h}/quirks"), before).unwrap();
        again.set(&format!("{h}/actor/name"), Value::from("Testa")).unwrap();
        assert_eq!(again.to_bytes().unwrap(), d, "taken out again, the save is what it was");
        assert!(doc.set(&format!("{h}/quirks"), serde_json::json!({"tough": [1]})).is_err());
    }

    #[test]
    fn rejects_objects_nested_too_deep() {
        let deep = |n: usize| dson(vec![(0..n).fold(F::Bool("end", true), |f, _| F::Obj("in", vec![f]))]);
        assert!(parse(&deep(NESTED)).is_ok());
        assert!(parse(&deep(NESTED + 1)).is_err());
        let mut d = estate();
        let m2 = u32_at(&d, 0x30).unwrap() as usize;
        d.copy_within(m2..m2 + 12, m2 + 12);
        assert!(parse(&d).is_err(), "two fields in one place");
    }

    #[test]
    fn rejects_a_bad_hash() {
        let mut d = estate();
        let m2off = u32_at(&d, 0x30).unwrap() as usize;
        d[m2off] ^= 1;
        assert!(parse(&d).is_err());
        assert_eq!(name_hash("base_root"), "base_root".bytes().fold(0u32, |h, b| h.wrapping_mul(53).wrapping_add(b as u32)));
    }

    /// Research aid: every file in SAVE_EDITOR_DD1 (a profile folder) parses, writes back
    /// unchanged, and takes an edit with nothing else changing.
    #[test]
    #[ignore]
    fn real_profile() {
        let dir = std::env::var("SAVE_EDITOR_DD1").unwrap();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let Ok(d) = std::fs::read(e.path()) else { continue };
            if !looks(&d) {
                continue;
            }
            let mut doc = parse(&d).unwrap_or_else(|err| panic!("{}: {err}", e.path().display()));
            assert_eq!(Dson::read(&d, 0).unwrap().write().unwrap(), d, "{}", e.path().display());
            println!("{}: {} ({} editable)", e.file_name().to_string_lossy(), doc.kind_name, doc.editable.len());
            assert_eq!(doc.to_bytes().unwrap(), d);
            let before = doc.view.clone();
            let edit = match doc.kind_name.as_str() {
                "Darkest Dungeon estate" => Some("/base_root/wallet/0/amount".to_string()),
                "Darkest Dungeon roster" => {
                    let heroes = doc.view.pointer("/base_root/heroes").and_then(Value::as_object).unwrap();
                    let first = heroes.keys().next().unwrap();
                    Some(format!("/base_root/heroes/{first}/hero_file_data/raw_data/base_root/resolveXp"))
                }
                _ => None,
            };
            if let Some(p) = edit {
                let n = doc.view.pointer(&p).and_then(Value::as_i64).unwrap();
                doc.set(&p, Value::from(n + 1)).unwrap();
                let out = doc.to_bytes().unwrap();
                assert_eq!(out.len(), d.len());
                let mut again = parse(&out).unwrap().view;
                assert_eq!(again.pointer(&p), Some(&Value::from(n + 1)));
                *again.pointer_mut(&p).unwrap() = Value::from(n);
                assert_eq!(again, before);
                println!("   {p}: {n} -> {}", n + 1);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("roster", &roster(), 30);
    }
}
