//! Godot 3 and 4 binary Variant saves (`store_var` / `var_to_bytes`).
//!
//! A file is either one Variant, or a sequence of `store_var` records (u32 length +
//! Variant). Values are parsed into a typed tree and re-encoded the way Godot does
//! (ints/floats use 64-bit only when needed). Files are only accepted if re-encoding
//! them unchanged reproduces them byte-for-byte, so an unsupported variant of the
//! format is shown as hex instead of being saved wrongly. Version 3 numbers its types another
//! way; its values are read into the version 4 ones.

use crate::tree::{child, f32_value, int_in, num, round_f32, unique_key, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// A number of twice the size; on an object, only its id.
const FLAG_64: u32 = 1 << 16;
/// How a typed array (once) or dictionary (key, then value) says what it holds.
const TYPED: u32 = 0b11 << 16;
const TYPED_VALUE: u32 = 0b11 << 18;

/// The version 4 number of each type of version 3.
const OLD_TYPES: [u32; 27] = [0, 1, 2, 3, 4, 5, 7, 9, 11, 14, 15, 16, 17, 18, 20, 22, 23, 24, 27, 28, 29, 30, 32, 34, 35, 36, 37];

#[derive(Clone, Debug, PartialEq)]
enum V {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    StringName(String),
    /// Fixed-size math types: (type id, flags, f64 components or i32 components)
    Floats(u32, bool, Vec<f64>),
    Ints(u32, Vec<i32>),
    /// What it is declared to hold, as the file has it (0 and nothing: anything).
    Dict(Held, Vec<(V, V)>),
    Array(Held, Vec<V>),
    /// A path to a node, shown as text and kept as it is.
    Path(String, Vec<u8>),
    ObjectId(Vec<u8>),
    /// An object written out: its class and its properties.
    Object(String, Vec<(String, V)>),
    PackedBytes(Vec<u8>),
    PackedI32(Vec<i32>),
    PackedI64(Vec<i64>),
    PackedF32(Vec<f32>),
    PackedF64(Vec<f64>),
    /// Whether each text is closed with a zero, and the texts.
    PackedStr(bool, Vec<String>),
    /// Packed vectors/colors: (type id, components per item, f32 values)
    PackedVec(u32, usize, Vec<f32>),
}

/// The flags and the bytes that say what a typed array or dictionary holds.
#[derive(Clone, Debug, Default, PartialEq)]
struct Held {
    flags: u32,
    bytes: Vec<u8>,
}

/// (type id, number of float components) for float-based math types.
const FLOAT_TYPES: &[(u32, usize)] = &[(5, 2), (7, 4), (9, 3), (11, 6), (12, 4), (14, 4), (15, 4), (16, 6), (17, 9), (18, 12), (19, 16)];
const INT_TYPES: &[(u32, usize)] = &[(6, 2), (8, 4), (10, 3), (13, 4)];
const COLOR: u32 = 20;

struct R<'a> {
    d: &'a [u8],
    pos: usize,
    /// Version 3.
    old: bool,
}

impl R<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.d.len()).ok_or(problem!(CutOff, "unexpected end of data"))?;
        let s = &self.d[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn count(&mut self) -> Result<usize, String> {
        let n = (self.u32()? & 0x7FFF_FFFF) as usize;
        if n > self.d.len() {
            return Err(problem!(Damaged, "bad count").into());
        }
        Ok(n)
    }
    fn string(&mut self) -> Result<String, String> {
        let n = self.count()?;
        let s = String::from_utf8(self.take(n)?.to_vec()).map_err(|_| problem!(Damaged, "invalid text"))?;
        self.take((4 - n % 4) % 4)?;
        Ok(s)
    }
    /// What a typed array or dictionary holds: `parts` of 2 bits each, lowest first.
    fn held(&mut self, flags: u32, parts: u32) -> Result<Held, String> {
        let start = self.pos;
        for i in 0..parts {
            match (flags >> (16 + 2 * i)) & 3 {
                0 => {}
                1 => {
                    self.u32()?;
                }
                _ => {
                    self.string()?;
                }
            }
        }
        Ok(Held { flags, bytes: self.d[start..self.pos].to_vec() })
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn value(&mut self, depth: usize) -> Result<V, String> {
        if depth > 256 {
            return Err(problem!(Layout, "nested too deep").into());
        }
        let header = self.u32()?;
        let ty = header & 0xFFFF;
        let ty = if self.old { *OLD_TYPES.get(ty as usize).ok_or(problem!(Layout, "unsupported Variant type"))? } else { ty };
        let flags = header & !0xFFFF;
        let wide = flags & FLAG_64 != 0;
        let known = match ty {
            27 if !self.old => TYPED | TYPED_VALUE,
            28 if !self.old => TYPED,
            _ => FLAG_64,
        };
        if flags & !known != 0 {
            return Err(problem!(Layout, "unsupported Variant flags").into());
        }
        Ok(match ty {
            0 => V::Nil,
            1 => V::Bool(self.u32()? != 0),
            2 => V::Int(if wide { i64::from_le_bytes(self.take(8)?.try_into().unwrap()) } else { self.u32()? as i32 as i64 }),
            3 => V::Float(if wide { f64::from_le_bytes(self.take(8)?.try_into().unwrap()) } else { self.f32()? as f64 }),
            4 => V::Str(self.string()?),
            21 => V::StringName(self.string()?),
            COLOR => V::Floats(COLOR, false, (0..4).map(|_| self.f32().map(f64::from)).collect::<Result<_, _>>()?),
            22 => {
                let start = self.pos;
                let names = self.u32()?;
                if names & 0x8000_0000 == 0 {
                    return Err(problem!(Layout, "unsupported node path").into());
                }
                let (names, subs, flags) = (names & 0x7FFF_FFFF, self.u32()?, self.u32()?);
                let mut all = vec![];
                for _ in 0..u64::from(names) + u64::from(subs) + u64::from(flags >> 1 & 1) {
                    all.push(self.string()?);
                }
                let tail: String = all.split_off(names as usize).iter().map(|s| format!(":{s}")).collect();
                V::Path(format!("{}{}{tail}", if flags & 1 != 0 { "/" } else { "" }, all.join("/")), self.d[start..self.pos].to_vec())
            }
            24 if wide => V::ObjectId(self.take(8)?.to_vec()),
            24 => {
                let class = self.string()?;
                let n = if class.is_empty() { 0 } else { self.count()? };
                V::Object(class, (0..n).map(|_| Ok((self.string()?, self.value(depth + 1)?))).collect::<Result<_, String>>()?)
            }
            27 => {
                let held = self.held(flags, 2)?;
                let n = self.count()?;
                let mut out = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    let k = self.value(depth + 1)?;
                    let v = self.value(depth + 1)?;
                    out.push((k, v));
                }
                V::Dict(held, out)
            }
            28 => {
                let held = self.held(flags, 1)?;
                let n = self.count()?;
                V::Array(held, (0..n).map(|_| self.value(depth + 1)).collect::<Result<_, _>>()?)
            }
            29 => {
                let n = self.count()?;
                let b = self.take(n)?.to_vec();
                self.take((4 - n % 4) % 4)?;
                V::PackedBytes(b)
            }
            30 => {
                let n = self.count()?;
                V::PackedI32((0..n).map(|_| self.u32().map(|x| x as i32)).collect::<Result<_, _>>()?)
            }
            31 => {
                let n = self.count()?;
                V::PackedI64((0..n).map(|_| Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))).collect::<Result<_, String>>()?)
            }
            32 => {
                let n = self.count()?;
                V::PackedF32((0..n).map(|_| self.f32()).collect::<Result<_, _>>()?)
            }
            33 => {
                let n = self.count()?;
                V::PackedF64((0..n).map(|_| Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))).collect::<Result<_, String>>()?)
            }
            34 => {
                let n = self.count()?;
                let mut all = (0..n).map(|_| self.string()).collect::<Result<Vec<_>, _>>()?;
                let closed = all.iter().all(|s| s.ends_with('\0'));
                if closed {
                    all.iter_mut().for_each(|s| s.truncate(s.len() - 1));
                }
                V::PackedStr(closed, all)
            }
            35 | 36 | 37 | 38 => {
                let per = match ty {
                    35 => 2,
                    36 => 3,
                    _ => 4,
                };
                let n = self.count()?;
                V::PackedVec(ty, per, (0..n * per).map(|_| self.f32()).collect::<Result<_, _>>()?)
            }
            t => {
                if let Some(&(_, n)) = FLOAT_TYPES.iter().find(|(id, _)| *id == t) {
                    let comps = (0..n)
                        .map(|_| if wide { Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap())) } else { self.f32().map(f64::from) })
                        .collect::<Result<_, String>>()?;
                    V::Floats(t, wide, comps)
                } else if let Some(&(_, n)) = INT_TYPES.iter().find(|(id, _)| *id == t) {
                    V::Ints(t, (0..n).map(|_| self.u32().map(|x| x as i32)).collect::<Result<_, _>>()?)
                } else {
                    return Err(problem!(Layout, fmt "unsupported Variant type {t}"));
                }
            }
        })
    }
}

fn put_string(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u32).to_le_bytes());
    out.extend(s.as_bytes());
    out.extend(std::iter::repeat_n(0, (4 - s.len() % 4) % 4));
}

fn encode(v: &V, old: bool, out: &mut Vec<u8>) {
    let hdr = |out: &mut Vec<u8>, t: u32| {
        let ty = t & 0xFFFF;
        let ty = if old { OLD_TYPES.iter().position(|o| *o == ty).map_or(0, |i| i as u32) } else { ty };
        out.extend((ty | t & !0xFFFF).to_le_bytes());
    };
    match v {
        V::Nil => hdr(out, 0),
        V::Bool(b) => {
            hdr(out, 1);
            out.extend((*b as u32).to_le_bytes());
        }
        V::Int(i) => {
            if i32::try_from(*i).is_ok() {
                hdr(out, 2);
                out.extend((*i as i32).to_le_bytes());
            } else {
                hdr(out, 2 | FLAG_64);
                out.extend(i.to_le_bytes());
            }
        }
        V::Float(f) => {
            if (*f as f32) as f64 == *f || f.is_nan() {
                hdr(out, 3);
                out.extend((*f as f32).to_le_bytes());
            } else {
                hdr(out, 3 | FLAG_64);
                out.extend(f.to_le_bytes());
            }
        }
        V::Str(s) => {
            hdr(out, 4);
            put_string(out, s);
        }
        V::StringName(s) => {
            hdr(out, 21);
            put_string(out, s);
        }
        V::Floats(t, wide, comps) => {
            hdr(out, t | if *wide { FLAG_64 } else { 0 });
            for c in comps {
                if *wide {
                    out.extend(c.to_le_bytes());
                } else {
                    out.extend((*c as f32).to_le_bytes());
                }
            }
        }
        V::Ints(t, comps) => {
            hdr(out, *t);
            comps.iter().for_each(|c| out.extend(c.to_le_bytes()));
        }
        V::Path(_, b) => {
            hdr(out, 22);
            out.extend(b);
        }
        V::ObjectId(b) => {
            hdr(out, 24 | FLAG_64);
            out.extend(b);
        }
        V::Object(class, props) => {
            hdr(out, 24);
            put_string(out, class);
            if !class.is_empty() {
                out.extend((props.len() as u32).to_le_bytes());
            }
            for (k, v) in props {
                put_string(out, k);
                encode(v, old, out);
            }
        }
        V::Dict(held, pairs) => {
            hdr(out, 27 | held.flags);
            out.extend(&held.bytes);
            out.extend((pairs.len() as u32).to_le_bytes());
            for (k, v) in pairs {
                encode(k, old, out);
                encode(v, old, out);
            }
        }
        V::Array(held, items) => {
            hdr(out, 28 | held.flags);
            out.extend(&held.bytes);
            out.extend((items.len() as u32).to_le_bytes());
            items.iter().for_each(|i| encode(i, old, out));
        }
        V::PackedBytes(b) => {
            hdr(out, 29);
            out.extend((b.len() as u32).to_le_bytes());
            out.extend(b);
            out.extend(std::iter::repeat_n(0, (4 - b.len() % 4) % 4));
        }
        V::PackedI32(a) => {
            hdr(out, 30);
            out.extend((a.len() as u32).to_le_bytes());
            a.iter().for_each(|x| out.extend(x.to_le_bytes()));
        }
        V::PackedI64(a) => {
            hdr(out, 31);
            out.extend((a.len() as u32).to_le_bytes());
            a.iter().for_each(|x| out.extend(x.to_le_bytes()));
        }
        V::PackedF32(a) => {
            hdr(out, 32);
            out.extend((a.len() as u32).to_le_bytes());
            a.iter().for_each(|x| out.extend(x.to_le_bytes()));
        }
        V::PackedF64(a) => {
            hdr(out, 33);
            out.extend((a.len() as u32).to_le_bytes());
            a.iter().for_each(|x| out.extend(x.to_le_bytes()));
        }
        V::PackedStr(closed, a) => {
            hdr(out, 34);
            out.extend((a.len() as u32).to_le_bytes());
            a.iter().for_each(|s| if *closed { put_string(out, &format!("{s}\0")) } else { put_string(out, s) });
        }
        V::PackedVec(t, per, vals) => {
            hdr(out, *t);
            out.extend(((vals.len() / per) as u32).to_le_bytes());
            vals.iter().for_each(|x| out.extend(x.to_le_bytes()));
        }
    }
}

#[derive(Clone, Debug)]
struct GodotDoc {
    /// true: sequence of store_var records; false: a single bare Variant.
    records: bool,
    /// Version 3's type numbers.
    old: bool,
    values: Vec<V>,
}

fn serialize(doc: &GodotDoc) -> Vec<u8> {
    let mut out = Vec::new();
    for v in &doc.values {
        let mut body = Vec::new();
        encode(v, doc.old, &mut body);
        if doc.records {
            out.extend((body.len() as u32).to_le_bytes());
        }
        out.extend(body);
    }
    out
}

/// Path into the typed tree: indexes into dict entries / arrays / components.
#[derive(Clone, Debug)]
struct GodotBackend {
    doc: GodotDoc,
    paths: Vec<Vec<usize>>,
}

fn number(v: &Value, max: f64) -> Result<f64, String> {
    match v.as_f64() {
        Some(f) if f.abs() <= max => Ok(f),
        Some(_) => Err(problem!(OutOfRange).into()),
        None => Err(problem!(Number).into()),
    }
}

/// The value at `path`, or the one that holds it when it is one number of several.
fn at<'a>(v: &'a V, path: &[usize]) -> Option<&'a V> {
    match (v, path) {
        (V::Dict(_, pairs), [i, rest @ ..]) => at(&pairs.get(*i)?.1, rest),
        (V::Array(_, items), [i, rest @ ..]) => at(items.get(*i)?, rest),
        (V::Object(_, props), [i, rest @ ..]) => at(&props.get(*i)?.1, rest),
        _ => Some(v),
    }
}

/// A whole list of texts.
fn texts(new: &Value) -> Result<Vec<String>, String> {
    let list = new.as_array().ok_or(problem!(Kind, "must be a list"))?;
    list.iter().map(|e| Ok(e.as_str().ok_or(problem!(Text))?.to_string())).collect()
}

fn apply(v: &mut V, path: &[usize], new: &Value) -> Result<(), String> {
    match (v, path) {
        (V::Bool(b), []) => *b = new.as_bool().ok_or(problem!(OnOff))?,
        (V::Int(i), []) => *i = int_in(new, i64::MIN as i128, i64::MAX as i128, "This number")? as i64,
        (V::Float(f), []) => *f = number(new, f64::MAX)?,
        (V::Str(s), []) => *s = new.as_str().ok_or(problem!(Text))?.to_string(),
        (V::Array(_, items), []) => *items = texts(new)?.into_iter().map(V::Str).collect(),
        (V::PackedStr(_, a), []) => *a = texts(new)?,
        (V::Floats(_, wide, c), [i]) => *c.get_mut(*i).ok_or(problem!(Lost, "bad index"))? = number(new, if *wide { f64::MAX } else { f32::MAX.into() })?,
        (V::Ints(_, c), [i]) => *c.get_mut(*i).ok_or(problem!(Lost, "bad index"))? = int_in(new, i32::MIN as i128, i32::MAX as i128, "This number")? as i32,
        (V::PackedBytes(a), [i]) => *a.get_mut(*i).ok_or(problem!(Lost, "bad index"))? = int_in(new, 0, 255, "A byte")? as u8,
        (V::PackedI32(a), [i]) => *a.get_mut(*i).ok_or(problem!(Lost, "bad index"))? = int_in(new, i32::MIN as i128, i32::MAX as i128, "This number")? as i32,
        (V::PackedI64(a), [i]) => *a.get_mut(*i).ok_or(problem!(Lost, "bad index"))? = int_in(new, i64::MIN as i128, i64::MAX as i128, "This number")? as i64,
        (V::PackedF32(a), [i]) => *a.get_mut(*i).ok_or(problem!(Lost, "bad index"))? = number(new, f32::MAX.into())? as f32,
        (V::PackedF64(a), [i]) => *a.get_mut(*i).ok_or(problem!(Lost, "bad index"))? = number(new, f64::MAX)?,
        (V::PackedStr(_, a), [i]) => *a.get_mut(*i).ok_or(problem!(Lost, "bad index"))? = new.as_str().ok_or(problem!(Text))?.to_string(),
        (V::PackedVec(_, _, a), [i]) => *a.get_mut(*i).ok_or(problem!(Lost, "bad index"))? = number(new, f32::MAX.into())? as f32,
        (V::Dict(_, pairs), [i, rest @ ..]) => apply(&mut pairs.get_mut(*i).ok_or(problem!(Lost, "bad index"))?.1, rest, new)?,
        (V::Array(_, items), [i, rest @ ..]) => apply(items.get_mut(*i).ok_or(problem!(Lost, "bad index"))?, rest, new)?,
        (V::Object(_, props), [i, rest @ ..]) => apply(&mut props.get_mut(*i).ok_or(problem!(Lost, "bad index"))?.1, rest, new)?,
        _ => return Err(problem!(Fixed).into()),
    }
    Ok(())
}

impl Backend for GodotBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut doc = self.doc.clone();
        for (id, v) in changes {
            let path = &self.paths[*id];
            apply(&mut doc.values[path[0]], &path[1..], v)?;
        }
        Ok(serialize(&doc))
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        let path = &self.paths[leaf];
        match at(&self.doc.values[path[0]], &path[1..]) {
            Some(V::Floats(_, false, _) | V::PackedF32(_) | V::PackedVec(..)) => round_f32(v),
            Some(V::Float(_) | V::Floats(..) | V::PackedF64(_)) => v.as_f64().map_or(v, num),
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let path = &self.paths[leaf];
        let mut value = self.doc.values[path[0]].clone();
        apply(&mut value, &path[1..], v)
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn key_text(k: &V) -> String {
    match k {
        V::Str(s) | V::StringName(s) => s.clone(),
        V::Int(i) => i.to_string(),
        V::Float(f) => f.to_string(),
        V::Bool(b) => b.to_string(),
        V::Nil => "null".into(),
        _ => "<key>".into(),
    }
}

struct B {
    paths: Vec<Vec<usize>>,
    editable: HashMap<String, usize>,
}

impl B {
    fn leaf(&mut self, ptr: &str, path: &[usize], v: Value) -> Value {
        self.editable.insert(ptr.to_string(), self.paths.len());
        self.paths.push(path.to_vec());
        v
    }

    fn list(&mut self, ptr: &str, path: &mut Vec<usize>, vals: Vec<Value>) -> Value {
        Value::Array(
            vals.into_iter()
                .enumerate()
                .map(|(i, v)| {
                    path.push(i);
                    let r = self.leaf(&format!("{ptr}/{i}"), path, v);
                    path.pop();
                    r
                })
                .collect(),
        )
    }

    fn view(&mut self, v: &V, ptr: &str, path: &mut Vec<usize>) -> Value {
        match v {
            V::Nil => Value::Null,
            V::Bool(b) => self.leaf(ptr, path, Value::Bool(*b)),
            V::Int(i) => self.leaf(ptr, path, Value::from(*i)),
            V::Float(f) => self.leaf(ptr, path, num(*f)),
            V::Str(s) => self.leaf(ptr, path, Value::String(s.clone())),
            V::StringName(s) => Value::String(format!("&\"{s}\"")),
            V::Floats(_, wide, c) => self.list(ptr, path, c.iter().map(|&x| if *wide { num(x) } else { f32_value(x as f32) }).collect()),
            V::Ints(_, c) => self.list(ptr, path, c.iter().map(|&x| Value::from(x)).collect()),
            V::PackedBytes(a) => self.list(ptr, path, a.iter().map(|&x| Value::from(x)).collect()),
            V::PackedI32(a) => self.list(ptr, path, a.iter().map(|&x| Value::from(x)).collect()),
            V::PackedI64(a) => self.list(ptr, path, a.iter().map(|&x| Value::from(x)).collect()),
            V::PackedF32(a) => self.list(ptr, path, a.iter().map(|&x| f32_value(x)).collect()),
            V::PackedF64(a) => self.list(ptr, path, a.iter().map(|&x| num(x)).collect()),
            V::PackedStr(_, a) => {
                let list = self.list(ptr, path, a.iter().map(|x| Value::String(x.clone())).collect());
                self.leaf(ptr, path, list)
            }
            V::PackedVec(_, _, a) => self.list(ptr, path, a.iter().map(|&x| f32_value(x)).collect()),
            V::Path(s, _) => Value::String(s.clone()),
            V::ObjectId(_) => Value::String("<object>".into()),
            V::Object(class, _) if class.is_empty() => Value::Null,
            V::Object(class, props) => {
                let mut m = Map::from_iter([("__class__".to_string(), Value::String(class.clone()))]);
                for (i, (k, c)) in props.iter().enumerate() {
                    let key = unique_key(&m, k);
                    path.push(i);
                    let r = self.view(c, &child(ptr, &key), path);
                    path.pop();
                    m.insert(key, r);
                }
                Value::Object(m)
            }
            V::Array(_, items) => {
                let list = items
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        path.push(i);
                        let r = self.view(c, &format!("{ptr}/{i}"), path);
                        path.pop();
                        r
                    })
                    .collect();
                // A list of texts (things unlocked, by id) can also be set whole, to grow or shrink.
                // It comes after its entries, so it is written over them.
                if !items.is_empty() && items.iter().all(|i| matches!(i, V::Str(_))) {
                    return self.leaf(ptr, path, Value::Array(list));
                }
                Value::Array(list)
            }
            V::Dict(_, pairs) => {
                let mut m = Map::new();
                for (i, (k, c)) in pairs.iter().enumerate() {
                    let key = unique_key(&m, &key_text(k));
                    path.push(i);
                    let r = self.view(c, &child(ptr, &key), path);
                    path.pop();
                    m.insert(key, r);
                }
                Value::Object(m)
            }
        }
    }
}

/// Reads `d` whole, as records or as one bare Variant.
fn read_as(d: &[u8], old: bool, records: bool) -> Result<GodotDoc, String> {
    let mut r = R { d, pos: 0, old };
    let mut values = Vec::new();
    while r.pos < d.len() {
        let end = if records { r.u32()? as usize + r.pos } else { d.len() };
        values.push(r.value(0)?);
        if r.pos != end {
            return Err(problem!(Damaged, "record length mismatch").into());
        }
    }
    let doc = GodotDoc { records, old, values };
    // Version 3's small type numbers fit other files too: there must be something in it.
    let structured = doc.values.iter().any(|v| match v {
        V::Dict(_, p) => !old || !p.is_empty(),
        V::Array(_, a) => !old || !a.is_empty(),
        V::Object(class, _) => !class.is_empty(),
        _ => false,
    });
    if !structured || serialize(&doc) != d {
        return Err(problem!(OtherFile, "not a Godot Variant file").into());
    }
    Ok(doc)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if d.len() < 8 {
        return Err(problem!(CutOff, "too short").into());
    }
    let doc = [(false, true), (false, false), (true, true), (true, false)].into_iter().find_map(|(old, records)| read_as(d, old, records).ok()).ok_or(problem!(OtherFile, "not a Godot Variant file"))?;
    let mut b = B { paths: vec![], editable: HashMap::new() };
    let view = if doc.values.len() == 1 {
        b.view(&doc.values[0], "", &mut vec![0])
    } else {
        let mut m = Map::new();
        for (i, v) in doc.values.iter().enumerate() {
            let key = format!("Value {}", i + 1);
            let r = b.view(v, &child("", &key), &mut vec![i]);
            m.insert(key, r);
        }
        Value::Object(m)
    };
    Ok(TreeDoc::new(view, b.editable, "Godot binary save (store_var)", Box::new(GodotBackend { doc, paths: b.paths })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_round_trip_and_edit() {
        let doc = GodotDoc {
            records: true,
            old: false,
            values: vec![
                V::Dict(Held::default(), vec![
                    (V::Str("gold".into()), V::Int(1500)),
                    (V::Str("name".into()), V::Str("Ash".into())),
                    (V::Str("pos".into()), V::Floats(5, false, vec![1.5, -2.0])),
                    (V::Str("big".into()), V::Int(1 << 40)),
                    (V::Str("ratio".into()), V::Float(0.1)),
                    (V::Str("inv".into()), V::PackedI32(vec![3, 4])),
                ]),
                V::Int(42),
            ],
        };
        let raw = serialize(&doc);
        let mut t = parse(&raw).unwrap();
        assert_eq!(t.to_bytes().unwrap(), raw);
        assert_eq!(t.view.pointer("/Value 1/ratio").unwrap().as_f64(), Some(0.1), "doubles kept exactly");
        t.set("/Value 1/gold", Value::from(3_000_000_000_i64)).unwrap();
        t.set("/Value 1/name", Value::from("Misty")).unwrap();
        t.set("/Value 1/pos/1", Value::from(8.25)).unwrap();
        t.set("/Value 1/inv/0", Value::from(9)).unwrap();
        let again = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Value 1/gold").unwrap(), 3_000_000_000_i64);
        assert_eq!(again.view.pointer("/Value 1/name").unwrap(), "Misty");
        assert_eq!(again.view.pointer("/Value 1/pos/1").unwrap().as_f64(), Some(8.25));
        assert_eq!(again.view.pointer("/Value 1/inv/0").unwrap(), 9);
    }

    /// A list of ids can grow, shrink and empty, after a change to one of its entries too.
    #[test]
    fn lists_of_texts_change_size() {
        use serde_json::json;
        let text = |s: &str| V::Str(s.into());
        let raw = serialize(&GodotDoc {
            records: false,
            old: true,
            values: vec![V::Dict(Held::default(), vec![
                (text("hats"), V::Array(Held::default(), vec![text("cap"), text("crown")])),
                (text("mixed"), V::Array(Held::default(), vec![text("cap"), V::Int(1)])),
                (text("gold"), V::Int(5)),
            ])],
        });
        for hats in [json!(["cap", "crown", "beanie"]), json!(["crown"]), json!([])] {
            let mut t = parse(&raw).unwrap();
            assert!(!t.editable.contains_key("/mixed"));
            assert!(t.set("/hats", json!(["cap", 3])).is_err());
            t.set("/hats/1", Value::from("bucket")).unwrap();
            t.set("/hats", hats.clone()).unwrap();
            t.set("/gold", Value::from(6)).unwrap();
            let again = parse(&t.to_bytes().unwrap()).unwrap();
            assert_eq!(again.view, json!({"hats": hats, "mixed": ["cap", 1], "gold": 6}));
        }
    }

    /// Version 3 files, typed lists, texts closed with a zero and objects keep every byte.
    #[test]
    fn older_and_typed_values_round_trip() {
        let key = |k: &str, v: V| (V::Str(k.into()), v);
        let path = [&0x8000_0002u32.to_le_bytes()[..], &[0; 4], &[1, 0, 0, 0], b"\x05\0\0\0World\0\0\0\x02\0\0\0Me\0\0"].concat();
        let shared = vec![
            key("gold", V::Int(7)),
            key("names", V::PackedStr(true, vec!["a".into(), "bcd".into()])),
            key("home", V::Path("/World/Me".into(), path)),
            key("pal", V::Object("Resource".into(), vec![("hp".into(), V::Float(2.5))])),
            key("none", V::Object(String::new(), vec![])),
            key("tint", V::Floats(COLOR, false, vec![0.5, 0.25, 1.0, 1.0])),
        ];
        let typed = V::Array(Held { flags: 1 << 16, bytes: vec![4, 0, 0, 0] }, vec![V::Str("north".into())]);
        let map = V::Dict(Held { flags: 0b0101 << 16, bytes: vec![4, 0, 0, 0, 2, 0, 0, 0] }, vec![key("a", V::Int(1))]);
        for old in [false, true] {
            for records in [false, true] {
                let mut all = shared.clone();
                if !old {
                    all.extend([key("tags", typed.clone()), key("map", map.clone())]);
                }
                let raw = serialize(&GodotDoc { records, old, values: vec![V::Dict(Held::default(), all)] });
                let number = if old { 18 } else { 27 };
                assert_eq!(raw[if records { 4 } else { 0 }], number, "a dictionary's type number");
                let mut t = parse(&raw).unwrap();
                assert_eq!(t.to_bytes().unwrap(), raw);
                assert_eq!(t.view["home"], "/World/Me");
                t.set("/gold", Value::from(-1)).unwrap();
                t.set("/names/0", Value::from("longer")).unwrap();
                t.set("/pal/hp", Value::from(0.1)).unwrap();
                if !old {
                    t.set("/tags/0", Value::from("south")).unwrap();
                    t.set("/map/a", Value::from(1u64 << 33)).unwrap();
                }
                assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view, t.view);
            }
        }
    }
}
