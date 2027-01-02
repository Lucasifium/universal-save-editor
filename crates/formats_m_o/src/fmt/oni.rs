//! Oxygen Not Included saves (`.sav`).
//!
//! A header (build, header size, header version, compressed flag), a JSON summary, then
//! type templates: for every serialised class its fields and properties with their types.
//! The body (zlib when compressed) is "world", the world root and settings by template,
//! simulation data, "KSAV" and the version, then game objects in groups by prefab, each
//! group and each behaviour of an object carrying its length. Duplicants (prefabs `Minion` and
//! `BionicMinion`) are read whole: every behaviour's template data, with its numbers editable
//! in place and its lists of traits, skills and interests as a whole. Geysers give what was
//! rolled for them, and everything else is skipped by length and kept byte for byte. Layout as
//! documented by RoboPhred's oni-save-parser (MIT).

use super::oni_map::{self, OniMap, Poi, World};
use crate::tree::{esc, unique_key, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use super::zlib::zlib;

#[derive(Clone, Debug)]
struct TypeInfo {
    code: u8,
    value_type: bool,
    template: Option<String>,
    sub: Vec<TypeInfo>,
}

#[derive(Clone, Debug)]
struct Template {
    members: Vec<(String, TypeInfo)>,
}

struct R<'a> {
    d: &'a [u8],
    pos: usize,
    /// How many types or values the one being read is inside.
    depth: usize,
}

/// A damaged file could nest without end, and each level takes stack space.
const MAX_DEPTH: usize = 200;

impl R<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let b = self.d.get(self.pos..self.pos + n).ok_or(problem!(CutOff, "unexpected end of save"))?;
        self.pos += n;
        Ok(b)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<Option<String>, String> {
        let n = self.i32()?;
        if n < 0 {
            return Ok(None);
        }
        Ok(Some(String::from_utf8_lossy(self.take(n as usize)?).into_owned()))
    }
    fn name(&mut self) -> Result<String, String> {
        self.string()?.ok_or_else(|| problem!(Missing, "missing name").to_string())
    }
}

fn type_info(r: &mut R) -> Result<TypeInfo, String> {
    r.depth += 1;
    let t = if r.depth > MAX_DEPTH { Err(problem!(Layout, "nested too deeply").into()) } else { one_type_info(r) };
    r.depth -= 1;
    t
}

fn one_type_info(r: &mut R) -> Result<TypeInfo, String> {
    let info = r.u8()?;
    let code = info & 63;
    let template = if code == 0 || code == 13 { Some(r.name()?) } else { None };
    let mut sub = vec![];
    if info & 128 != 0 {
        for _ in 0..r.u8()? {
            sub.push(type_info(r)?);
        }
    } else if code == 17 {
        sub.push(type_info(r)?);
    }
    Ok(TypeInfo { code, value_type: info & 64 != 0, template, sub })
}

fn templates(r: &mut R) -> Result<HashMap<String, Template>, String> {
    let n = r.i32()?;
    if !(0..100_000).contains(&n) {
        return Err(problem!(Damaged, "bad template count").into());
    }
    let mut out = HashMap::new();
    for _ in 0..n {
        let name = r.name()?;
        let fields = r.i32()?;
        let props = r.i32()?;
        let mut members = vec![];
        for _ in 0..i64::from(fields.max(0)) + i64::from(props.max(0)) {
            let m = r.name()?;
            members.push((m, type_info(r)?));
        }
        out.insert(name, Template { members });
    }
    Ok(out)
}

/// An editable number in the decompressed body.
#[derive(Clone, Copy, Debug)]
struct Leaf {
    at: usize,
    code: u8,
    /// For text: where the lengths of the behaviour and the object group holding it are.
    lens: [usize; 2],
}

/// Leaf codes beyond the save's own type codes.
const TEXT: u8 = 250;
const MAP_EDITS: u8 = 251;
/// Whole lists: traits (names), skills (name: learned) and interests (group hash: strength).
const TRAITS: u8 = 252;
const SKILLS: u8 = 253;
const INTERESTS: u8 = 254;

/// The lists of a duplicant that entries can be added to and taken from.
const LISTS: [(&str, u8); 3] = [("Klei.AI.Traits/TraitIds", TRAITS), ("MinionResume/MasteryBySkillID", SKILLS), ("MinionResume/AptitudeBySkillGroup", INTERESTS)];

fn size_of(code: u8) -> usize {
    match code {
        1..=3 => 1,
        4 | 5 => 2,
        6 | 7 | 10 | 13 => 4,
        8 | 9 | 11 => 8,
        _ => 0,
    }
}

struct Reader<'a> {
    r: R<'a>,
    t: &'a HashMap<String, Template>,
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
    /// Every text read: pointer and where its length is.
    strs: Vec<(String, usize)>,
    /// Every byte array read: pointer, where its bytes start and how many.
    blobs: Vec<(String, usize, usize)>,
    /// Every list and dictionary read: pointer, where its size is and where it ends.
    lists: Vec<(String, usize, usize)>,
}

impl<'a> Reader<'a> {
    fn new(d: &'a [u8], pos: usize, t: &'a HashMap<String, Template>) -> Self {
        Reader { r: R { d, pos, depth: 0 }, t, leaves: vec![], editable: HashMap::new(), strs: vec![], blobs: vec![], lists: vec![] }
    }

    fn number(&mut self, code: u8, ptr: &str) -> Result<Value, String> {
        let at = self.r.pos;
        let n = size_of(code);
        let b = self.r.take(n)?;
        let v = match code {
            1 => Value::from(b[0] as i8),
            2 => Value::from(b[0]),
            3 => Value::Bool(b[0] != 0),
            4 => Value::from(i16::from_le_bytes([b[0], b[1]])),
            5 => Value::from(u16::from_le_bytes([b[0], b[1]])),
            6 | 13 => Value::from(i32::from_le_bytes(b.try_into().unwrap())),
            7 => Value::from(u32::from_le_bytes(b.try_into().unwrap())),
            8 => Value::from(i64::from_le_bytes(b.try_into().unwrap())),
            9 => Value::from(u64::from_le_bytes(b.try_into().unwrap())),
            10 => crate::tree::f32_value(f32::from_le_bytes(b.try_into().unwrap())),
            _ => serde_json::Number::from_f64(f64::from_le_bytes(b.try_into().unwrap())).map_or(Value::Null, Value::Number),
        };
        if !(code == 3 && b[0] > 1) && !v.is_null() {
            self.editable.insert(ptr.to_string(), self.leaves.len());
            self.leaves.push(Leaf { at, code, lens: [0; 2] });
        }
        Ok(v)
    }

    fn template(&mut self, name: &str, ptr: &str) -> Result<Value, String> {
        self.r.depth += 1;
        let v = if self.r.depth > MAX_DEPTH { Err(problem!(Layout, "nested too deeply").into()) } else { self.members(name, ptr) };
        self.r.depth -= 1;
        v
    }

    fn members(&mut self, name: &str, ptr: &str) -> Result<Value, String> {
        let t = self.t.get(name).ok_or_else(|| format!("no template {name}"))?.clone();
        let mut m = Map::new();
        for (k, ty) in &t.members {
            let key = unique_key(&m, k);
            let v = self.value(ty, &format!("{ptr}/{}", esc(&key)))?;
            m.insert(key, v);
        }
        Ok(Value::Object(m))
    }

    fn value(&mut self, ty: &TypeInfo, ptr: &str) -> Result<Value, String> {
        self.r.depth += 1;
        let v = if self.r.depth > MAX_DEPTH { Err(problem!(Layout, "nested too deeply").into()) } else { self.one_value(ty, ptr) };
        self.r.depth -= 1;
        v
    }

    /// A list's length; -1 is no list. Entries can be empty, so the count itself is held to
    /// what a file of this size could have.
    fn count(&mut self) -> Result<Option<usize>, String> {
        match usize::try_from(self.r.i32()?) {
            Ok(n) if n > self.r.d.len() => Err(problem!(CutOff, "a list longer than the file").into()),
            n => Ok(n.ok()),
        }
    }

    fn one_value(&mut self, ty: &TypeInfo, ptr: &str) -> Result<Value, String> {
        let from = self.r.pos;
        let v = self.any_value(ty, ptr)?;
        if matches!(ty.code, 19 | 20) && !v.is_null() {
            self.lists.push((ptr.to_string(), from, self.r.pos));
        }
        Ok(v)
    }

    fn any_value(&mut self, ty: &TypeInfo, ptr: &str) -> Result<Value, String> {
        match ty.code {
            1..=11 | 13 => self.number(ty.code, ptr),
            12 => {
                self.strs.push((ptr.to_string(), self.r.pos));
                Ok(self.r.string()?.map_or(Value::Null, Value::from))
            }
            14 => Ok(Value::from(vec![self.r.i32()?, self.r.i32()?])),
            15 => Ok(Value::from((0..2).map(|_| self.r.f32().map(|f| f as f64)).collect::<Result<Vec<_>, _>>()?)),
            16 => Ok(Value::from((0..3).map(|_| self.r.f32().map(|f| f as f64)).collect::<Result<Vec<_>, _>>()?)),
            23 => Ok(Value::from(self.r.take(4)?.iter().map(|b| format!("{b:02X}")).collect::<String>())),
            0 => {
                let name = ty.template.clone().unwrap_or_default();
                let len = self.r.i32()?;
                if len < 0 {
                    return Ok(Value::Null);
                }
                let start = self.r.pos;
                let v = self.template(&name, ptr)?;
                if self.r.pos != start + len as usize {
                    return Err(problem!(Damaged, fmt "{name}: length mismatch"));
                }
                Ok(v)
            }
            17 | 20 | 21 | 22 => {
                let _size = self.r.i32()?;
                let Some(n) = self.count()? else { return Ok(Value::Null) };
                let el = ty.sub.first().ok_or("array without element type")?;
                if el.code == 2 {
                    self.blobs.push((ptr.to_string(), self.r.pos, n));
                    self.r.take(n)?;
                    return Ok(Value::from(format!("({n} bytes)")));
                }
                let mut out = Vec::with_capacity((n).min(4096));
                for i in 0..n {
                    let p = format!("{ptr}/{i}");
                    out.push(if el.value_type && el.code == 0 { self.template(el.template.as_deref().unwrap_or(""), &p)? } else { self.value(el, &p)? });
                }
                Ok(Value::Array(out))
            }
            18 => {
                let len = self.r.i32()?;
                if len < 0 {
                    return Ok(Value::Null);
                }
                let (k, v) = (ty.sub.first().ok_or("pair")?, ty.sub.get(1).ok_or("pair")?);
                let key = self.value(k, &format!("{ptr}/key"))?;
                let val = self.value(v, &format!("{ptr}/value"))?;
                Ok(serde_json::json!({ "key": key, "value": val }))
            }
            19 => {
                let _size = self.r.i32()?;
                let Some(n) = self.count()? else { return Ok(Value::Null) };
                let (kt, vt) = (ty.sub.first().ok_or("dict")?.clone(), ty.sub.get(1).ok_or("dict")?.clone());
                // Values come first, then the keys; numbered until the keys are known.
                let mut vals = vec![];
                for i in 0..n {
                    vals.push(self.value(&vt, &format!("{ptr}/\u{1}{i}"))?);
                }
                let mut keys = vec![];
                for i in 0..n {
                    keys.push(self.value(&kt, &format!("{ptr}/\u{2}{i}"))?);
                }
                // Re-point the values' leaves at their keys.
                let mut m = Map::new();
                for (i, (k, v)) in keys.into_iter().zip(vals).enumerate() {
                    let name = match &k {
                        Value::String(s) => s.clone(),
                        Value::Object(o) => o.get("hash").map_or_else(|| k.to_string(), |h| h.to_string()),
                        x => x.to_string(),
                    };
                    let key = unique_key(&m, &name);
                    let old = format!("{ptr}/\u{1}{i}");
                    let new = format!("{ptr}/{}", esc(&key));
                    let moved: Vec<(String, usize)> = self.editable.iter().filter(|(p, _)| p.starts_with(&old) && (p.len() == old.len() || p.as_bytes()[old.len()] == b'/')).map(|(p, l)| (p.clone(), *l)).collect();
                    for (p, l) in moved {
                        self.editable.remove(&p);
                        self.editable.insert(format!("{new}{}", &p[old.len()..]), l);
                    }
                    let under = |p: &str| p.starts_with(&old) && (p.len() == old.len() || p.as_bytes()[old.len()] == b'/');
                    for (p, _) in self.strs.iter_mut().filter(|(p, _)| under(p)) {
                        *p = format!("{new}{}", &p[old.len()..]);
                    }
                    for (p, _, _) in self.blobs.iter_mut().filter(|(p, _, _)| under(p)) {
                        *p = format!("{new}{}", &p[old.len()..]);
                    }
                    m.insert(key, v);
                }
                let prefix = format!("{ptr}/\u{2}");
                self.editable.retain(|p, _| !p.starts_with(&prefix));
                Ok(Value::Object(m))
            }
            c => Err(problem!(Layout, fmt "unknown type {c}")),
        }
    }
}

impl Reader<'_> {
    /// Lets the lists of the behaviour just read be changed as a whole.
    fn whole_lists(&mut self, base: &str, lens: [usize; 2]) {
        for (p, from, end) in std::mem::take(&mut self.lists) {
            let Some((_, code)) = LISTS.iter().find(|(l, _)| p.strip_prefix(base).and_then(|p| p.strip_prefix('/')) == Some(l)) else { continue };
            let size = i32::from_le_bytes(self.r.d[from..from + 4].try_into().unwrap());
            if i64::from(size) + 8 == (end - from) as i64 {
                let inner = format!("{p}/");
                self.editable.retain(|e, _| !e.starts_with(&inner));
                self.editable.insert(p, self.leaves.len());
                self.leaves.push(Leaf { at: from, code: *code, lens });
            }
        }
    }

    /// Health, calories, stress and the rest: after a duplicant's modifiers, each with its
    /// name, its length and a number.
    fn amounts(&mut self, ptr: &str, end: usize) -> Option<Value> {
        let v = self.read_amounts(ptr, end);
        if v.is_none() {
            let inner = format!("{ptr}/");
            self.editable.retain(|e, _| !e.starts_with(&inner));
        }
        v
    }

    fn read_amounts(&mut self, ptr: &str, end: usize) -> Option<Value> {
        let mut m = Map::new();
        for _ in 0..self.count().ok()?? {
            let name = self.r.name().ok()?;
            if self.r.i32().ok()? != 4 || self.r.pos + 4 > end || m.contains_key(&name) {
                return None;
            }
            let v = self.number(10, &format!("{ptr}/{}", esc(&name))).ok()?;
            m.insert(name, v);
        }
        (!m.is_empty()).then_some(Value::Object(m))
    }
}

fn is_duplicant(prefab: &str) -> bool {
    matches!(prefab, "Minion" | "BionicMinion")
}

/// What was rolled for a geyser when the world was made, each from 0 to 1.
pub const GEYSER_ROLLS: [&str; 5] = ["rateRoll", "iterationLengthRoll", "iterationPercentRoll", "yearLengthRoll", "yearPercentRoll"];

pub fn looks(d: &[u8]) -> bool {
    d.len() > 32 && d.get(16..18) == Some(b"{\"") && crate::fmt::find_bytes(&d[16..d.len().min(4096)], b"numberOfDuplicants").is_some()
}

fn skip_template(r: &mut R, t: &HashMap<String, Template>, name: &str) -> Result<(), String> {
    let mut rd = Reader::new(r.d, r.pos, t);
    rd.template(name, "")?;
    r.pos = rd.r.pos;
    Ok(())
}

#[derive(Clone, Debug)]
struct OniBackend {
    prefix: Arc<Vec<u8>>,
    body: Arc<Vec<u8>>,
    compressed: bool,
    original: Arc<Vec<u8>>,
    leaves: Vec<Leaf>,
    map: Option<Arc<OniMap>>,
}

impl OniBackend {
    fn encode(leaf: &Leaf, v: &Value) -> Result<Vec<u8>, String> {
        use crate::tree::int_in;
        Ok(match leaf.code {
            1 => vec![int_in(v, i8::MIN as i128, i8::MAX as i128, "This value")? as i8 as u8],
            2 => vec![int_in(v, 0, 255, "This value")? as u8],
            3 => vec![u8::from(v.as_bool().ok_or(problem!(OnOff))?)],
            4 => (int_in(v, i16::MIN as i128, i16::MAX as i128, "This value")? as i16).to_le_bytes().to_vec(),
            5 => (int_in(v, 0, u16::MAX as i128, "This value")? as u16).to_le_bytes().to_vec(),
            6 | 13 => (int_in(v, i32::MIN as i128, i32::MAX as i128, "This value")? as i32).to_le_bytes().to_vec(),
            7 => (int_in(v, 0, u32::MAX as i128, "This value")? as u32).to_le_bytes().to_vec(),
            8 => (int_in(v, i64::MIN as i128, i64::MAX as i128, "This value")? as i64).to_le_bytes().to_vec(),
            9 => (int_in(v, 0, u64::MAX as i128, "This value")? as u64).to_le_bytes().to_vec(),
            10 => (v.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number))? as f32).to_le_bytes().to_vec(),
            TEXT => {
                let s = v.as_str().ok_or(problem!(Text))?.trim();
                if s.is_empty() {
                    return Err(problem!(Empty).into());
                }
                if s.chars().count() > 60 {
                    return Err("a name can have 60 letters at most".into());
                }
                let mut b = (s.len() as i32).to_le_bytes().to_vec();
                b.extend_from_slice(s.as_bytes());
                b
            }
            MAP_EDITS => return Err("map edits are applied separately".into()),
            TRAITS | SKILLS | INTERESTS => list_bytes(leaf.code, v)?,
            _ => v.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number))?.to_le_bytes().to_vec(),
        })
    }
}

/// A list as the save keeps it: the size of its entries, their count, then the entries. A
/// dictionary has all its values first, then its keys.
fn list_bytes(code: u8, v: &Value) -> Result<Vec<u8>, String> {
    let text = |out: &mut Vec<u8>, s: &str| {
        out.extend_from_slice(&(s.len() as i32).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    };
    let mut out = vec![];
    let n = if code == TRAITS {
        let list = v.as_array().ok_or(problem!(Layout, "expected a list"))?;
        for t in list {
            text(&mut out, t.as_str().ok_or(problem!(Text))?);
        }
        list.len()
    } else {
        let m = v.as_object().ok_or(problem!(Layout, "expected a list"))?;
        for x in m.values() {
            match code {
                SKILLS => out.push(u8::from(x.as_bool().ok_or(problem!(OnOff))?)),
                _ => out.extend_from_slice(&(x.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number))? as f32).to_le_bytes()),
            }
        }
        for k in m.keys() {
            if code == SKILLS {
                text(&mut out, k);
            } else {
                out.extend_from_slice(&4i32.to_le_bytes());
                out.extend_from_slice(&k.parse::<i32>().map_err(|_| problem!(Number))?.to_le_bytes());
            }
        }
        m.len()
    };
    let mut all = (out.len() as i32).to_le_bytes().to_vec();
    all.extend_from_slice(&(n as i32).to_le_bytes());
    all.append(&mut out);
    Ok(all)
}

impl Backend for OniBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.original.as_ref().clone());
        }
        let mut body = self.body.as_ref().clone();
        let mut texts = vec![];
        for (l, v) in changes {
            let leaf = &self.leaves[*l];
            match leaf.code {
                MAP_EDITS => {
                    let ops = oni_map::parse_ops(v.as_str().ok_or(problem!(Text))?)?;
                    if let Some(map) = &self.map {
                        map.apply_to_body(&mut body, &ops)?;
                    }
                }
                TEXT | TRAITS | SKILLS | INTERESTS => texts.push((leaf, Self::encode(leaf, v)?)),
                _ => {
                    let b = Self::encode(leaf, v)?;
                    body[leaf.at..leaf.at + b.len()].copy_from_slice(&b);
                }
            }
        }
        // Text changes the body's length: the last first, so earlier places stay put, and
        // the behaviour and group lengths before each grow or shrink with it.
        texts.sort_by_key(|(leaf, _)| std::cmp::Reverse(leaf.at));
        for (leaf, b) in texts {
            // A list's size leaves out the count that follows it.
            let count = if leaf.code == TEXT { 0 } else { 4 };
            let old = i32::from_le_bytes(body[leaf.at..leaf.at + 4].try_into().unwrap()).max(0) as usize + count;
            body.splice(leaf.at..leaf.at + 4 + old, b.iter().copied());
            let delta = b.len() as i64 - (4 + old) as i64;
            for &at in &leaf.lens {
                let n = i32::from_le_bytes(body[at..at + 4].try_into().unwrap()) as i64 + delta;
                body[at..at + 4].copy_from_slice(&(n as i32).to_le_bytes());
            }
        }
        let mut out = self.prefix.as_ref().clone();
        if self.compressed {
            out.extend(zlib(&body, 6));
        } else {
            out.extend(body);
        }
        Ok(out)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.leaves[leaf].code {
            10 => crate::tree::round_f32(v),
            TEXT => v.as_str().map_or(v.clone(), |s| Value::from(s.trim())),
            INTERESTS => match v {
                Value::Object(m) => Value::Object(m.into_iter().map(|(k, x)| (k, crate::tree::round_f32(x))).collect()),
                v => v,
            },
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if self.leaves[leaf].code == MAP_EDITS {
            let map = self.map.as_ref().ok_or(problem!(Damaged, "this save's map couldn't be read"))?;
            return oni_map::parse_ops(v.as_str().ok_or(problem!(Text))?)?.iter().try_for_each(|op| oni_map::op_ok(op, map));
        }
        Self::encode(&self.leaves[leaf], v).map(|_| ())
    }

    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.leaves[leaf].code, TEXT | MAP_EDITS | TRAITS | SKILLS | INTERESTS)
    }

    fn offers(&self, leaf: usize) -> bool {
        matches!(self.leaves[leaf].code, TRAITS | SKILLS | INTERESTS)
    }

    fn attachment(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        self.map.clone().map(|m| m as Arc<dyn std::any::Any + Send + Sync>)
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// World fields shown and editable: (field, label).
const WORLD_FIELDS: [(&str, &str); 4] = [("isDiscovered", "Discovered"), ("isSurfaceRevealed", "Surface revealed"), ("sunlight", "Sunlight (lux)"), ("cosmicRadiation", "Cosmic radiation (rads)")];

fn world_title(world_name: &str) -> String {
    let last = world_name.rsplit('/').next().unwrap_or(world_name);
    let mut out = String::new();
    let mut prev_lower = false;
    for c in last.chars() {
        if c.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        out.push(c);
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut r = R { d, pos: 0, depth: 0 };
    let _build = r.i32()?;
    let header_size = r.i32()? as usize;
    let header_version = r.i32()?;
    let compressed = header_version >= 1 && r.i32()? != 0;
    let info: Value = serde_json::from_slice(r.take(header_size)?).map_err(|e| e.to_string())?;
    let t = templates(&mut r)?;
    let prefix = d[..r.pos].to_vec();
    let body = if compressed {
        let mut out = vec![];
        flate2::read::ZlibDecoder::new(&d[r.pos..]).read_to_end(&mut out).map_err(|e| e.to_string())?;
        out
    } else {
        d[r.pos..].to_vec()
    };

    let mut b = R { d: &body, pos: 0, depth: 0 };
    if b.name()? != "world" {
        return Err(problem!(Missing, "no world in this save").into());
    }
    let root_type = b.name()?;
    // The world root: its size and the map's discovered cells.
    let mut root_rd = Reader::new(&body, b.pos, &t);
    let root_v = root_rd.template(&root_type, "")?;
    b.pos = root_rd.r.pos;
    let settings_type = b.name()?;
    skip_template(&mut b, &t, &settings_type)?;
    let sim = b.i32()?;
    let sim_at = b.pos;
    b.take(sim.max(0) as usize)?;
    if b.take(4)? != b"KSAV" {
        return Err(problem!(Missing, "KSAV marker missing").into());
    }
    b.take(8)?;

    let mut dupes = Map::new();
    let mut geysers = Map::new();
    let mut worlds_v = Map::new();
    let mut rockets_v = Map::new();
    let mut worlds: Vec<World> = vec![];
    let mut pois: Vec<Poi> = vec![];
    let mut starmap: Vec<(String, usize)> = vec![];
    let mut tiles: Vec<(i32, i32)> = vec![];
    let mut rd = Reader::new(&body, b.pos, &t);
    let mut moved: HashMap<String, usize> = HashMap::new();
    let groups = rd.r.i32()?;
    for _ in 0..groups {
        let prefab = rd.r.name()?;
        let count = rd.r.i32()?;
        let group_len_at = rd.r.pos;
        let len = rd.r.i32()? as usize;
        let start = rd.r.pos;
        let poi = oni_map::poi_of(&prefab);
        if let Some(name) = oni_map::starmap_name(&prefab) {
            match starmap.iter_mut().find(|(n, _)| *n == name) {
                Some(e) => e.1 += count.max(0) as usize,
                None => starmap.push((name, count.max(0) as usize)),
            }
        }
        let tile = oni_map::is_tile_building(&prefab);
        for i in 0..count {
            let x = rd.r.f32()?;
            let y = rd.r.f32()?;
            rd.r.take(4 * 8 + 1)?; // z, rotation, scale, folder
            let behaviors = rd.r.i32()?;
            let mut raw: Vec<(String, usize, usize)> = vec![];
            for _ in 0..behaviors {
                let name = rd.r.name()?;
                let blen = rd.r.i32()? as usize;
                raw.push((name, rd.r.pos, blen));
                rd.r.pos += blen;
            }
            let end = rd.r.pos;
            let (cx, cy) = (x.floor() as i32, (y + 0.01).floor() as i32);
            if tile {
                tiles.push((cx, cy));
            }
            if let Some((kind, name)) = &poi {
                if !is_duplicant(&prefab) {
                    pois.push(Poi { kind: *kind, name: name.clone(), x: cx, y: cy });
                }
            }
            if let Some((_, at, blen)) = raw.iter().find(|b| b.0 == "Geyser").filter(|_| prefab.starts_with("GeyserGeneric_")) {
                rd.r.pos = *at;
                let tmp = format!("\u{4}{}", geysers.len());
                if let Ok(v) = rd.template("Geyser", &tmp) {
                    let c = &v["configuration"];
                    let rolls: Vec<(&str, usize)> = GEYSER_ROLLS.iter().filter_map(|k| Some((*k, *rd.editable.get(&format!("{tmp}/configuration/{k}"))?))).collect();
                    if rd.r.pos <= at + blen && rolls.len() == GEYSER_ROLLS.len() {
                        let key = unique_key(&geysers, &poi.as_ref().map_or(prefab.clone(), |p| p.1.clone()));
                        let mut m = Map::new();
                        m.insert("Type".into(), Value::from(prefab.trim_start_matches("GeyserGeneric_")));
                        m.insert("Position".into(), Value::from(vec![cx, cy]));
                        for (k, l) in rolls {
                            moved.insert(format!("/Geysers/{}/{k}", esc(&key)), l);
                            m.insert(k.into(), c[k].clone());
                        }
                        geysers.insert(key, Value::Object(m));
                    }
                }
                rd.editable.retain(|p, _| !p.starts_with(&tmp));
            }
            if is_duplicant(&prefab) {
                let name = raw
                    .iter()
                    .find(|b| b.0 == "MinionIdentity")
                    .and_then(|b| {
                        let mut s = Reader::new(&body, b.1, &t);
                        s.template("MinionIdentity", "").ok().and_then(|v| v["name"].as_str().map(str::to_string))
                    })
                    .unwrap_or_else(|| format!("Duplicant {}", i + 1));
                pois.push(Poi { kind: 6, name: name.clone(), x: cx, y: cy });
                let key = unique_key(&dupes, &name);
                let base = format!("/Duplicants/{}", esc(&key));
                let mut m = Map::new();
                for (bname, at, blen) in &raw {
                    if !t.contains_key(bname) {
                        continue;
                    }
                    rd.r.pos = *at;
                    rd.lists.clear();
                    let bkey = unique_key(&m, bname);
                    match rd.template(bname, &format!("{base}/{}", esc(&bkey))) {
                        Ok(v) if rd.r.pos <= at + blen => {
                            m.insert(bkey, v);
                            rd.whole_lists(&base, [at - 4, group_len_at]);
                            if bname == "MinionModifiers" {
                                if let Some(a) = rd.amounts(&format!("{base}/Amounts"), at + blen) {
                                    m.insert("Amounts".into(), a);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                m.insert("Bionic".into(), Value::Bool(prefab == "BionicMinion"));
                dupes.insert(key, Value::Object(m));
            } else if raw.iter().any(|b| b.0 == "WorldContainer" || b.0 == "Clustercraft") {
                // Worlds (asteroids, rocket interiors) and rockets: their name is the
                // `m_name` of a behaviour (Clustercraft for rockets).
                let mut name: Option<(String, Leaf)> = None;
                for (bname, at, blen) in &raw {
                    let has_name = t.get(bname).is_some_and(|tp| tp.members.iter().any(|(m, ty)| m == "m_name" && ty.code == 12));
                    if !has_name || name.is_some() {
                        continue;
                    }
                    let mut s2 = Reader::new(&body, *at, &t);
                    if let Ok(v) = s2.template(bname, "") {
                        if let (Some(n), Some((_, sat))) = (v["m_name"].as_str(), s2.strs.iter().find(|(p, _)| p == "/m_name")) {
                            if s2.r.pos <= at + blen && !n.trim().is_empty() {
                                name = Some((n.to_string(), Leaf { at: *sat, code: TEXT, lens: [at - 4, group_len_at] }));
                            }
                        }
                    }
                }
                let wc = raw.iter().find(|b| b.0 == "WorldContainer").cloned();
                let world = wc.and_then(|(bname, at, blen)| {
                    rd.r.pos = at;
                    let tmp = format!("\u{3}{}", worlds.len());
                    let v = rd.template(&bname, &tmp).ok().filter(|_| rd.r.pos <= at + blen)?;
                    Some((v, tmp))
                });
                let is_craft = raw.iter().any(|b| b.0 == "Clustercraft");
                if let Some((v, tmp)) = world {
                    let pair = |k: &str| v[k].as_array().map(|a| (a.first().and_then(Value::as_i64).unwrap_or(0), a.get(1).and_then(Value::as_i64).unwrap_or(0)));
                    let (Some((ox, oy)), Some((w, h))) = (pair("worldOffset"), pair("worldSize")) else { continue };
                    let interior = v["isModuleInterior"].as_bool().unwrap_or(false);
                    let id = v["id"].as_i64().unwrap_or(-1) as i32;
                    let title = name.as_ref().map(|n| n.0.clone()).unwrap_or_else(|| {
                        let wn = v["worldName"].as_str().unwrap_or("");
                        if wn.is_empty() { format!("World {id}") } else { world_title(wn) }
                    });
                    let key = unique_key(&worlds_v, &title);
                    let base = format!("/Worlds/{}", esc(&key));
                    let mut m = Map::new();
                    if let Some((n, leaf)) = &name {
                        m.insert("Name".into(), Value::from(n.clone()));
                        moved.insert(format!("{base}/Name"), rd.leaves.len());
                        rd.leaves.push(*leaf);
                    }
                    m.insert("Type".into(), Value::from(if interior { "Rocket interior" } else { "Asteroid" }));
                    if let Some(wn) = v["worldName"].as_str().filter(|s| !s.is_empty()) {
                        m.insert("Kind".into(), Value::from(world_title(wn)));
                    }
                    m.insert("Size".into(), Value::from(format!("{w} \u{00D7} {h}")));
                    m.insert("Start world".into(), Value::Bool(v["isStartWorld"].as_bool().unwrap_or(false)));
                    for (f, label) in WORLD_FIELDS {
                        if let Some(l) = rd.editable.get(&format!("{tmp}/{f}")) {
                            moved.insert(format!("{base}/{label}"), *l);
                            m.insert(label.into(), v[f].clone());
                        }
                    }
                    worlds_v.insert(key.clone(), Value::Object(m));
                    worlds.push(World {
                        id,
                        name: title,
                        rocket: interior,
                        x: ox.max(0) as usize,
                        y: oy.max(0) as usize,
                        w: w.max(0) as usize,
                        h: h.max(0) as usize,
                        discovered: v["isDiscovered"].as_bool().unwrap_or(false),
                        start: v["isStartWorld"].as_bool().unwrap_or(false),
                        key,
                    });
                    rd.editable.retain(|p, _| !p.starts_with(&tmp));
                }
                if is_craft {
                    if let Some((n, leaf)) = &name {
                        let key = unique_key(&rockets_v, n);
                        let base = format!("/Rockets/{}", esc(&key));
                        moved.insert(format!("{base}/Name"), rd.leaves.len());
                        rd.leaves.push(*leaf);
                        let mut m = Map::new();
                        m.insert("Name".into(), Value::from(n.clone()));
                        rockets_v.insert(key, Value::Object(m));
                    }
                }
            }
            rd.r.pos = end;
        }
        if rd.r.pos != start + len {
            return Err(problem!(Damaged, "game object data didn't add up").into());
        }
    }
    let mut colony = Map::new();
    for (k, label) in [("dlcId", "Expansion"), ("dlcIds", "Content"), ("baseName", "Colony"), ("numberOfCycles", "Cycles"), ("numberOfDuplicants", "Duplicants"), ("clusterId", "Cluster")] {
        if let Some(v) = info.get(k) {
            colony.insert(label.into(), v.clone());
        }
    }

    // The map.
    let width = root_v["WidthInCells"].as_i64().unwrap_or(0).max(0) as usize;
    let height = root_v["HeightInCells"].as_i64().unwrap_or(0).max(0) as usize;
    let map = OniMap::read(&body, sim_at, sim.max(0) as usize).filter(|(_, _, sw, sh)| *sw == width + 2 && *sh == height + 2 && !worlds.is_empty()).map(|(cells, radiation, sw, sh)| {
        let mut protected = vec![false; cells.len()];
        for (x, y) in tiles {
            if x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height {
                protected[y as usize * width + x as usize] = true;
            }
        }
        let visible_at = root_rd.blobs.iter().find(|(p, _, n)| p.ends_with("/GridVisible") && *n == width * height).map(|b| b.1);
        let visible = visible_at.map(|at| body[at..at + width * height].to_vec());
        let mut present: Vec<u32> = cells.iter().map(|c| c.element).collect();
        present.sort_unstable();
        present.dedup();
        worlds.sort_by_key(|w| (w.rocket, w.id));
        pois.retain(|p| p.x >= 0 && p.y >= 0);
        starmap.sort();
        Arc::new(OniMap { width, height, cells, radiation, protected, visible, worlds, pois, starmap, present, sim_at, sim_w: sw, sim_h: sh, visible_at })
    });

    let mut root = Map::new();
    root.insert("Colony".into(), Value::Object(colony));
    root.insert("Duplicants".into(), Value::Object(dupes));
    if !geysers.is_empty() {
        root.insert("Geysers".into(), Value::Object(geysers));
    }
    if !worlds_v.is_empty() {
        root.insert("Worlds".into(), Value::Object(worlds_v));
    }
    if !rockets_v.is_empty() {
        root.insert("Rockets".into(), Value::Object(rockets_v));
    }
    let (mut leaves, mut editable) = (rd.leaves, rd.editable);
    editable.extend(moved);
    if map.is_some() {
        root.insert("Map edits".into(), Value::from(""));
        editable.insert(oni_map::EDITS.into(), leaves.len());
        leaves.push(Leaf { at: 0, code: MAP_EDITS, lens: [0; 2] });
    }
    let backend = OniBackend { prefix: Arc::new(prefix), body: Arc::new(body), compressed, original: Arc::new(d.to_vec()), leaves, map };
    Ok(TreeDoc::new(Value::Object(root), editable, "Oxygen Not Included save", Box::new(backend))
        .with_note(crate::i18n::tx("Duplicants, geysers, the map of every asteroid and rocket interior, world settings and rocket names can be changed. The rest of the colony is kept as it is.")))
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;

    fn text(out: &mut Vec<u8>, s: &str) {
        out.extend((s.len() as i32).to_le_bytes());
        out.extend(s.as_bytes());
    }

    fn sized(out: &mut Vec<u8>, inner: &[u8]) {
        out.extend((inner.len() as i32).to_le_bytes());
        out.extend(inner);
    }

    /// A list or dictionary: the size of its entries, how many, then the entries.
    fn list(out: &mut Vec<u8>, n: i32, entries: &[u8]) {
        out.extend((entries.len() as i32).to_le_bytes());
        out.extend(n.to_le_bytes());
        out.extend(entries);
    }

    /// A made-up colony with two duplicants, one of them bionic, and two geysers.
    pub fn sample() -> Vec<u8> {
        let info = r#"{"numberOfCycles":120,"numberOfDuplicants":2,"baseName":"Test Colony","isAutoSave":false,"dlcId":"EXPANSION1_ID","dlcIds":["EXPANSION1_ID","DLC3_ID"]}"#;
        let mut out = vec![];
        for n in [642_695, info.len() as i32, 1, 0] {
            out.extend(n.to_le_bytes());
        }
        out.extend(info.as_bytes());
        // Each type: a name, then its fields with the bytes that say what they hold.
        let class = |name: &str, code: u8| {
            let mut b = vec![code];
            text(&mut b, name);
            b
        };
        let of = |code: u8, sub: &[Vec<u8>]| {
            let mut b = vec![code | 128, sub.len() as u8];
            b.extend(sub.concat());
            b
        };
        let (int, float, flag, string) = (vec![6], vec![10], vec![3], vec![12]);
        type Fields<'a> = Vec<(&'a str, Vec<u8>)>;
        let types: Vec<(&str, Fields)> = vec![
            ("Root", vec![("WidthInCells", int.clone()), ("HeightInCells", int.clone())]),
            ("Settings", vec![]),
            ("MinionIdentity", vec![("name", string.clone())]),
            ("MinionModifiers", vec![]),
            ("Klei.AI.Traits", vec![("TraitIds", of(20, &[string.clone()]))]),
            ("Level", vec![("attributeId", string.clone()), ("experience", float.clone()), ("level", int.clone())]),
            ("Klei.AI.AttributeLevels", vec![("saveLoadLevels", [vec![17], class("Level", 64)].concat())]),
            ("HashedString", vec![("hash", int.clone())]),
            (
                "MinionResume",
                vec![
                    ("MasteryBySkillID", of(19, &[string.clone(), flag])),
                    ("AptitudeBySkillGroup", of(19, &[class("HashedString", 0), float.clone()])),
                    ("totalExperienceGained", float.clone()),
                ],
            ),
            ("Rolls", GEYSER_ROLLS.iter().map(|r| (*r, float.clone())).collect()),
            ("Geyser", vec![("configuration", class("Rolls", 0))]),
        ];
        out.extend((types.len() as i32).to_le_bytes());
        for (name, fields) in &types {
            text(&mut out, name);
            out.extend((fields.len() as i32).to_le_bytes());
            out.extend(0i32.to_le_bytes());
            for (f, ty) in fields {
                text(&mut out, f);
                out.extend(ty);
            }
        }
        for s in ["world", "Root"] {
            text(&mut out, s);
        }
        out.extend([64i32, 64].map(i32::to_le_bytes).concat());
        text(&mut out, "Settings");
        out.extend(0i32.to_le_bytes());
        out.extend(b"KSAV");
        out.extend([7i32, 35].map(i32::to_le_bytes).concat());

        let object = |parts: &[(&str, Vec<u8>)]| {
            let mut b: Vec<u8> = [12.5f32, 20.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0].map(f32::to_le_bytes).concat();
            b.push(0);
            b.extend((parts.len() as i32).to_le_bytes());
            for (name, data) in parts {
                text(&mut b, name);
                sized(&mut b, data);
            }
            b
        };
        let duplicant = |name: &str, amounts: &[(&str, f32)], traits: &[&str], skills: &[&str], interests: &[&str]| {
            let (mut who, mut needs, mut ids, mut known, mut levels) = (vec![], vec![], vec![], vec![1u8; skills.len()], vec![]);
            text(&mut who, name);
            needs.extend((amounts.len() as i32).to_le_bytes());
            for (id, v) in amounts {
                text(&mut needs, id);
                sized(&mut needs, &v.to_le_bytes());
            }
            traits.iter().for_each(|t| text(&mut ids, t));
            skills.iter().for_each(|s| text(&mut known, s));
            for (id, xp, level) in [("Strength", 120.5f32, 4i32), ("Digging", 30.0, 7), ("Machinery", 0.0, 0)] {
                text(&mut levels, id);
                levels.extend(xp.to_le_bytes());
                levels.extend(level.to_le_bytes());
            }
            let mut liked: Vec<u8> = interests.iter().flat_map(|_| 1f32.to_le_bytes()).collect();
            for g in interests {
                sized(&mut liked, &oni_map::hash(g).to_le_bytes());
            }
            let (mut trait_ids, mut resume, mut attributes) = (vec![], vec![], vec![]);
            list(&mut trait_ids, traits.len() as i32, &ids);
            list(&mut resume, skills.len() as i32, &known);
            list(&mut resume, interests.len() as i32, &liked);
            resume.extend(20_000f32.to_le_bytes());
            list(&mut attributes, 3, &levels);
            object(&[("MinionIdentity", who), ("MinionModifiers", needs), ("Klei.AI.Traits", trait_ids), ("Klei.AI.AttributeLevels", attributes), ("MinionResume", resume)])
        };
        let geyser = |roll: f32| {
            let mut b = vec![];
            sized(&mut b, &[roll; 5].map(f32::to_le_bytes).concat());
            object(&[("Geyser", b)])
        };
        let common = [("HitPoints", 85.0), ("Stamina", 40.0), ("Stress", 35.5), ("Bladder", 60.0), ("RadiationBalance", 120.0)];
        let groups = [
            ("Minion", duplicant("Ada", &[&common[..], &[("Calories", 1_500_000.0)]].concat(), &["NightOwl", "Anemic", "UglyCrier", "BalloonArtist"], &["Mining1", "Hauling1"], &["Mining"])),
            ("BionicMinion", duplicant("Bo", &[&common[..], &[("BionicOil", 20.0), ("BionicInternalBattery", 90_000.0)]].concat(), &["StressShocker", "RoboDancer"], &["BionicsA1"], &[])),
            ("GeyserGeneric_steam", geyser(0.5)),
            ("GeyserGeneric_molten_gold", geyser(0.9)),
        ];
        out.extend((groups.len() as i32).to_le_bytes());
        for (prefab, data) in groups {
            text(&mut out, prefab);
            out.extend(1i32.to_le_bytes());
            sized(&mut out, &data);
        }
        out
    }

    #[test]
    fn traits_skills_and_interests_can_grow_and_shrink() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let art = (oni_map::hash("Art") as i32).to_string();
        let edits = [
            ("/Duplicants/Ada/Klei.AI.Traits/TraitIds", serde_json::json!(["Twinkletoes", "UglyCrier", "BalloonArtist", "EarlyBird", "FastLearner"])),
            ("/Duplicants/Ada/MinionResume/MasteryBySkillID", serde_json::json!({"Mining1": true})),
            ("/Duplicants/Ada/MinionResume/AptitudeBySkillGroup", serde_json::json!({ art: 1.0 })),
            ("/Duplicants/Ada/Amounts/Stress", Value::from(0.0)),
            ("/Duplicants/Bo/MinionResume/MasteryBySkillID", serde_json::json!({"BionicsA1": true, "BionicsA2": true})),
            ("/Geysers/Cool Steam Vent/rateRoll", Value::from(1.0)),
        ];
        for (p, v) in &edits {
            doc.set(p, v.clone()).unwrap();
        }
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        for (p, v) in &edits {
            assert_eq!(back.view.pointer(p), Some(v), "{p}");
        }
        assert_eq!(back.view, doc.view);
    }

    /// Research aid: parses ONI_SAVE and prints the duplicants' behaviours.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("ONI_SAVE").expect("ONI_SAVE")).unwrap();
        let t = std::time::Instant::now();
        let doc = parse(&d).unwrap();
        println!("{:?}: {} editable; {}", t.elapsed(), doc.editable.len(), doc.view["Colony"]);
        for (k, v) in doc.view["Duplicants"].as_object().unwrap().iter().take(2) {
            println!("{k}: {:?}", v.as_object().unwrap().keys().collect::<Vec<_>>());
            for b in ["Klei.AI.AttributeLevels", "MinionResume"] {
                let s = v.get(b).map(|x| x.to_string()).unwrap_or_default();
                println!("  {b}: {}", &s[..s.len().min(1200)]);
            }
        }
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}

#[cfg(test)]
mod research {
    use super::*;

    /// Research aid: ONI_SAVE = a save; writes ONI_OUT.body (decompressed), ONI_OUT.root.json
    /// (world root and settings by template) and ONI_OUT.sim (the simulation block).
    #[test]
    #[ignore]
    fn dump_world() {
        let d = std::fs::read(std::env::var("ONI_SAVE").unwrap()).unwrap();
        let out = std::env::var("ONI_OUT").unwrap();
        let mut r = R { d: &d, pos: 0, depth: 0 };
        r.i32().unwrap();
        let hs = r.i32().unwrap() as usize;
        let hv = r.i32().unwrap();
        let compressed = hv >= 1 && r.i32().unwrap() != 0;
        r.take(hs).unwrap();
        let t = templates(&mut r).unwrap();
        let mut body = vec![];
        if compressed {
            flate2::read::ZlibDecoder::new(&d[r.pos..]).read_to_end(&mut body).unwrap();
        } else {
            body = d[r.pos..].to_vec();
        }
        std::fs::write(format!("{out}.body"), &body).unwrap();
        let mut b = R { d: &body, pos: 0, depth: 0 };
        assert_eq!(b.name().unwrap(), "world");
        let mut rd = Reader::new(&body, 0, &t);
        rd.r.pos = b.pos;
        let root_type = rd.r.name().unwrap();
        let root = rd.template(&root_type, "").unwrap();
        let settings_type = rd.r.name().unwrap();
        let settings = rd.template(&settings_type, "").unwrap();
        let sim_len = rd.r.i32().unwrap() as usize;
        let sim_at = rd.r.pos;
        std::fs::write(format!("{out}.sim"), &body[sim_at..sim_at + sim_len]).unwrap();
        let j = serde_json::json!({"root_type": root_type, "root": root, "settings_type": settings_type, "settings": settings, "sim_at": sim_at, "sim_len": sim_len});
        std::fs::write(format!("{out}.root.json"), serde_json::to_string_pretty(&j).unwrap()).unwrap();
        println!("body {} bytes, sim at {sim_at} len {sim_len}", body.len());
        // Game objects: every prefab with its count; WorldContainer data in full.
        rd.r.pos = sim_at + sim_len;
        assert_eq!(rd.r.take(4).unwrap(), b"KSAV");
        rd.r.take(8).unwrap();
        let groups = rd.r.i32().unwrap();
        let mut list = vec![];
        let mut worlds = vec![];
        for _ in 0..groups {
            let prefab = rd.r.name().unwrap();
            let count = rd.r.i32().unwrap();
            let len = rd.r.i32().unwrap() as usize;
            let start = rd.r.pos;
            list.push(format!("{prefab}	{count}"));
            for _ in 0..count {
                let pos: Vec<f32> = (0..3).map(|_| rd.r.f32().unwrap()).collect();
                rd.r.take(4 * 7 + 1).unwrap();
                let n = rd.r.i32().unwrap();
                for _ in 0..n {
                    let name = rd.r.name().unwrap();
                    let blen = rd.r.i32().unwrap() as usize;
                    let at = rd.r.pos;
                    if name == "WorldContainer" || name == "ClusterGridEntity" || name == "Clustercraft" {
                        let v = rd.template(&name, "").unwrap_or(Value::Null);
                        worlds.push(serde_json::json!({"prefab": prefab, "behaviour": name, "pos": pos, "data": v}));
                    }
                    rd.r.pos = at + blen;
                }
            }
            assert_eq!(rd.r.pos, start + len, "{prefab}");
        }
        std::fs::write(format!("{out}.prefabs.txt"), list.join("
")).unwrap();
        std::fs::write(format!("{out}.worlds.json"), serde_json::to_string_pretty(&worlds).unwrap()).unwrap();
        println!("{} prefabs, {} world records", list.len(), worlds.len());
    }
}

#[cfg(test)]
mod map_tests {
    use super::*;

    /// Research aid: ONI_SAVE = a copy of a save. Reads the map, paints, renames a rocket and
    /// reads the result back.
    #[test]
    #[ignore]
    fn map_round_trip() {
        let d = std::fs::read(std::env::var("ONI_SAVE").expect("ONI_SAVE")).unwrap();
        let t0 = std::time::Instant::now();
        let mut doc = parse(&d).unwrap();
        println!("parsed in {:?}", t0.elapsed());
        assert_eq!(doc.to_bytes().unwrap(), d);
        let map = doc.attachment().unwrap().downcast::<OniMap>().unwrap();
        println!("grid {}x{}, visible {:?}, protected {}", map.width, map.height, map.visible.as_ref().map(|v| v.iter().filter(|&&b| b > 0).count()), map.protected.iter().filter(|&&p| p).count());
        for w in &map.worlds {
            println!("world {} {:?} rocket={} at {},{} {}x{} disc={} start={}", w.id, w.name, w.rocket, w.x, w.y, w.w, w.h, w.discovered, w.start);
        }
        let mut kinds = std::collections::BTreeMap::new();
        for p in &map.pois {
            *kinds.entry((p.kind, p.name.clone())).or_insert(0) += 1;
        }
        println!("pois {kinds:?}");
        println!("starmap {:?}", map.starmap);
        // Tile buildings should sit on solid cells.
        let solid = map.protected.iter().enumerate().filter(|(i, &p)| p && oni_map::element(map.cells[*i].element).is_some_and(|e| e.state == oni_map::State::Solid)).count();
        println!("protected cells that are solid: {solid}");
        println!("view keys {:?}", doc.view.as_object().unwrap().keys().collect::<Vec<_>>());
        println!("worlds {}", doc.view["Worlds"]);
        // Paint a 3x3 of granite in the middle of the start world, rename a rocket.
        let w = map.worlds.iter().find(|w| w.start).unwrap();
        let (cx, cy) = ((w.x + w.w / 2) as u32, (w.y + w.h / 2) as u32);
        let op = oni_map::Op { mode: oni_map::PAINT, world: w.id as u16, element: oni_map::hash("Granite"), mass: 1234.5, temp: 300.0, size: 3, points: vec![(cx, cy)] };
        let rev = oni_map::Op { mode: oni_map::REVEAL, world: w.id as u16, element: 0, mass: 0.0, temp: 0.0, size: 0, points: vec![] };
        doc.set(oni_map::EDITS, Value::from(format!("{};{}", op.to_text(), rev.to_text()))).unwrap();
        let rocket = doc.view["Rockets"].as_object().unwrap().keys().next().unwrap().clone();
        doc.set(&format!("/Rockets/{}/Name", esc(&rocket)), Value::from("Renamed Rocket With A Longer Name")).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        let m2 = again.attachment().unwrap().downcast::<OniMap>().unwrap();
        let i = cy as usize * map.width + cx as usize;
        println!("before {:?} after {:?}", map.cells[i], m2.cells[i]);
        assert!(m2.cells[i].element == oni_map::hash("Granite") || map.protected[i] || map.cells[i].element == oni_map::neutronium());
        let changed = map.cells.iter().zip(&m2.cells).filter(|(a, b)| a != b).count();
        println!("cells changed {changed}");
        assert!(changed <= 9);
        assert!(again.view["Rockets"].get("Renamed Rocket With A Longer Name").is_some());
        let v2 = m2.visible.as_ref().unwrap();
        assert!(v2[(w.y + 1) * map.width + w.x + 1] == 255);
        assert_eq!(again.view["Duplicants"].as_object().unwrap().len(), doc.view["Duplicants"].as_object().unwrap().len());
    }
}
