//! .NET BinaryFormatter ([MS-NRBF]) — common in older Unity and XNA games.
//!
//! Records are parsed into an object table; the view follows references from the
//! root object (List<T> and Dictionary<K,V> are shown as plain lists / maps).
//! Editable primitives and strings keep their byte ranges and are patched in place —
//! the format has no outer length fields, so this is always safe.

use crate::tree::{child, int_in, num, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

mod raft;
pub mod raft_items;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Prim {
    Bool,
    U8,
    I8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
    Str,
    /// A string object: this place holds the text itself (`start`) or points to it.
    StrObj { id: i32, own: bool },
}

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    prim: Prim,
}

#[derive(Clone, Debug)]
enum Val {
    /// A primitive: its display value and leaf (None = read-only).
    Prim(Value, Option<usize>),
    Ref(i32),
    /// Like `Ref`, by a reference record at this offset.
    Back(i32, usize),
    Null,
}

#[derive(Clone, Debug)]
enum Obj {
    Class { name: String, members: Vec<(String, Val)> },
    Str(Value),
    Array(Vec<Val>),
    /// A long list of plain bytes: only its length is kept.
    Bytes(usize),
}

#[derive(Clone, Debug)]
struct ClassMeta {
    name: String,
    names: Vec<String>,
    /// (binary type, primitive type for Primitive/PrimitiveArray) per member; None = untyped.
    types: Option<Vec<(u8, u8)>>,
    /// The object that spells the class out, and the library it is from; others name that object.
    from: i32,
    library: i32,
}

struct P<'a> {
    d: &'a [u8],
    pos: usize,
    leaves: Vec<Leaf>,
    objects: HashMap<i32, Obj>,
    metas: HashMap<i32, ClassMeta>,
    root: i32,
    /// The highest object number seen, and how deep in nested records the reader is.
    top_id: i32,
    depth: usize,
    /// List entries read so far, empty ones too (a few bytes can stand for millions of those).
    entries: usize,
    /// Every reference record: (offset, object number).
    backs: Vec<(usize, i32)>,
    /// The leaf where each string object is written out.
    own: HashMap<i32, usize>,
    /// Where the lists of `append` are, when it reads the file.
    spans: Option<HashMap<i32, Span>>,
    /// The starts of the elements of the list being read, for `spans`.
    starts: Vec<usize>,
    /// Where each one-dimensional array of objects or plain numbers keeps its length, and where it ends.
    arrays: HashMap<i32, (usize, usize)>,
    /// The first record of each class: where it starts and where its values do.
    heads: HashMap<String, (usize, usize)>,
}

/// One array in the file: where its length is, where each element starts (several empty places
/// can share one record) and where the last one ends.
#[derive(Clone, Debug)]
struct Span {
    len_at: usize,
    starts: Vec<usize>,
    end: usize,
}

/// Longer lists of plain bytes (the fog of a map, a picture) are shown as one entry and kept as they are.
const BLOB: usize = 1 << 17;

/// Records nested deeper than this are a damaged file (the formatter writes most objects flat).
const MAX_DEPTH: usize = 200;

enum Rec {
    Val(Val),
    Nulls(usize),
    End,
    Skip,
}

impl P<'_> {
    fn new(d: &[u8]) -> P<'_> {
        P { d, pos: 0, leaves: vec![], objects: HashMap::new(), metas: HashMap::new(), root: 0, top_id: 0, depth: 0, entries: 0, backs: vec![], own: HashMap::new(), spans: None, starts: vec![], arrays: HashMap::new(), heads: HashMap::new() }
    }
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.d.len()).ok_or(problem!(CutOff, "unexpected end of data"))?;
        let s = &self.d[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn id(&mut self) -> Result<i32, String> {
        let id = self.i32()?;
        self.top_id = self.top_id.max(id);
        Ok(id)
    }
    fn count(&mut self) -> Result<usize, String> {
        let n = self.i32()?;
        usize::try_from(n).ok().filter(|&n| n <= self.most()).ok_or_else(|| problem!(Damaged, "bad count").into())
    }
    /// More entries than this can't come from a file of this size.
    fn most(&self) -> usize {
        self.d.len().saturating_mul(8).saturating_add(64)
    }
    fn lps_len(&mut self) -> Result<usize, String> {
        let mut n: usize = 0;
        for i in 0..5 {
            let b = self.u8()?;
            n |= ((b & 0x7f) as usize) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(n);
            }
        }
        Err(problem!(Damaged, "bad string length").into())
    }
    fn lps(&mut self) -> Result<String, String> {
        let n = self.lps_len()?;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
    fn leaf(&mut self, start: usize, prim: Prim) -> usize {
        self.leaves.push(Leaf { start, end: self.pos, prim });
        self.leaves.len() - 1
    }
    /// Read one primitive of type `pt`.
    fn prim(&mut self, pt: u8) -> Result<Val, String> {
        let start = self.pos;
        macro_rules! n {
            ($t:ty, $p:expr) => {{
                let v = <$t>::from_le_bytes(self.take(std::mem::size_of::<$t>())?.try_into().unwrap());
                let id = self.leaf(start, $p);
                Val::Prim(Value::from(v), Some(id))
            }};
        }
        Ok(match pt {
            1 => {
                let b = self.u8()? != 0;
                let id = self.leaf(start, Prim::Bool);
                Val::Prim(Value::Bool(b), Some(id))
            }
            2 => n!(u8, Prim::U8),
            10 => n!(i8, Prim::I8),
            7 => n!(i16, Prim::I16),
            14 => n!(u16, Prim::U16),
            8 => n!(i32, Prim::I32),
            15 => n!(u32, Prim::U32),
            9 => n!(i64, Prim::I64),
            16 => n!(u64, Prim::U64),
            11 => {
                let v = f32::from_le_bytes(self.take(4)?.try_into().unwrap());
                let id = self.leaf(start, Prim::F32);
                Val::Prim(crate::tree::f32_value(v), Some(id))
            }
            6 => {
                let v = f64::from_le_bytes(self.take(8)?.try_into().unwrap());
                let id = self.leaf(start, Prim::F64);
                Val::Prim(num(v), Some(id))
            }
            3 => {
                // Char: one UTF-8 character.
                let first = self.u8()?;
                let extra = match first {
                    0..=0x7f => 0,
                    0xc0..=0xdf => 1,
                    0xe0..=0xef => 2,
                    _ => 3,
                };
                let rest = self.take(extra)?.to_vec();
                let s = String::from_utf8_lossy(&[&[first], &rest[..]].concat()).into_owned();
                Val::Prim(Value::String(s), None)
            }
            5 => Val::Prim(Value::String(self.lps()?), None), // Decimal (as text)
            12 | 13 => {
                let v = i64::from_le_bytes(self.take(8)?.try_into().unwrap());
                Val::Prim(Value::String(format!("{} ticks", v & 0x3FFF_FFFF_FFFF_FFFF)), None)
            }
            17 => Val::Null,
            18 => {
                let s = self.lps()?;
                let id = self.leaf(start, Prim::Str);
                Val::Prim(Value::String(s), Some(id))
            }
            _ => return Err(problem!(Layout, fmt "unknown primitive type {pt}")),
        })
    }
    fn class_info(&mut self) -> Result<(i32, String, Vec<String>), String> {
        let id = self.id()?;
        let name = self.lps()?;
        let n = self.count()?;
        let names = (0..n).map(|_| self.lps()).collect::<Result<_, _>>()?;
        Ok((id, name, names))
    }
    fn member_types(&mut self, n: usize) -> Result<Vec<(u8, u8)>, String> {
        let bts: Vec<u8> = self.take(n)?.to_vec();
        let mut out = Vec::with_capacity(n);
        for bt in bts {
            let extra = match bt {
                0 | 7 => self.u8()?,
                3 => {
                    self.lps()?;
                    0
                }
                4 => {
                    self.lps()?;
                    self.i32()?;
                    0
                }
                1 | 2 | 5 | 6 => 0,
                _ => return Err(problem!(Layout, fmt "unknown member type {bt}")),
            };
            out.push((bt, extra));
        }
        Ok(out)
    }
    fn members(&mut self, meta: &ClassMeta) -> Result<Vec<(String, Val)>, String> {
        // The names are kept again for every object of the class.
        self.room(meta.names.len() + meta.names.iter().map(String::len).sum::<usize>() / 64)?;
        let mut out = Vec::with_capacity(meta.names.len());
        for (i, name) in meta.names.iter().enumerate() {
            let v = match &meta.types {
                Some(t) if t[i].0 == 0 => self.prim(t[i].1)?,
                _ => match self.past_libraries()? {
                    Rec::Val(v) => v,
                    _ => return Err(problem!(Layout, "unexpected record in member").into()),
                },
            };
            out.push((name.clone(), v));
        }
        Ok(out)
    }
    fn class_record(&mut self, id: i32, meta: ClassMeta) -> Result<Rec, String> {
        let members = self.members(&meta)?;
        self.objects.insert(id, Obj::Class { name: meta.name.clone(), members });
        self.metas.insert(id, meta);
        Ok(Rec::Val(Val::Ref(id)))
    }
    /// Counts `n` more list entries that may take no bytes of their own.
    fn room(&mut self, n: usize) -> Result<(), String> {
        self.entries = self.entries.saturating_add(n);
        if self.entries > self.most().saturating_mul(8).max(1 << 22) {
            return Err(problem!(Damaged, "bad count").into());
        }
        Ok(())
    }
    /// The elements of a one-dimensional array whose length was read just now.
    fn list(&mut self, id: i32, n: usize) -> Result<Vec<Val>, String> {
        self.list_at(id, n, self.pos - 4)
    }
    fn list_at(&mut self, id: i32, n: usize, len_at: usize) -> Result<Vec<Val>, String> {
        let outer = std::mem::take(&mut self.starts);
        let items = self.elements(n)?;
        let starts = std::mem::replace(&mut self.starts, outer);
        if let Some(spans) = &mut self.spans {
            spans.insert(id, Span { len_at, starts, end: self.pos });
        }
        Ok(items)
    }
    fn elements(&mut self, n: usize) -> Result<Vec<Val>, String> {
        let mut out = Vec::with_capacity(n.min(4096));
        while out.len() < n {
            let at = self.pos;
            let rec = self.record()?;
            if let Rec::Skip = rec {
                continue;
            }
            if self.spans.is_some() {
                let places = if let Rec::Nulls(k) = rec { k.min(n) } else { 1 };
                self.starts.extend(std::iter::repeat_n(at, places));
            }
            match rec {
                Rec::Val(v) => out.push(v),
                Rec::Nulls(k) => {
                    if k > n - out.len() {
                        return Err(problem!(Damaged, "array length mismatch").into());
                    }
                    self.room(k)?;
                    out.extend(std::iter::repeat_n(Val::Null, k));
                }
                _ => return Err(problem!(Layout, "unexpected record in array").into()),
            }
        }
        if out.len() != n {
            return Err(problem!(Damaged, "array length mismatch").into());
        }
        Ok(out)
    }
    /// The next record that is not the name of a library, which may stand before a value.
    fn past_libraries(&mut self) -> Result<Rec, String> {
        loop {
            match self.record()? {
                Rec::Skip => {}
                rec => return Ok(rec),
            }
        }
    }
    fn record(&mut self) -> Result<Rec, String> {
        if self.depth >= MAX_DEPTH {
            return Err(problem!(Layout, "nested too deeply").into());
        }
        self.depth += 1;
        let r = self.one_record();
        self.depth -= 1;
        r
    }
    /// The number and class of an object record of type `t`, up to its values.
    #[inline(never)]
    fn class_of(&mut self, t: u8) -> Result<(i32, ClassMeta), String> {
        if t == 1 {
            let id = self.id()?;
            let meta_id = self.i32()?;
            return Ok((id, self.metas.get(&meta_id).cloned().ok_or(problem!(Layout, "unknown class reference"))?));
        }
        let (id, name, names) = self.class_info()?;
        let types = if t >= 4 { Some(self.member_types(names.len())?) } else { None };
        let library = if t % 2 == 1 { self.i32()? } else { 0 };
        Ok((id, ClassMeta { name, names, types, from: id, library }))
    }
    fn one_record(&mut self) -> Result<Rec, String> {
        let at = self.pos;
        let t = self.u8()?;
        Ok(match t {
            0 => {
                self.root = self.i32()?;
                self.take(12)?;
                Rec::Skip
            }
            12 => {
                self.id()?;
                self.lps()?;
                Rec::Skip
            }
            1..=5 => {
                let (id, meta) = self.class_of(t)?;
                if t >= 4 {
                    self.heads.entry(meta.name.clone()).or_insert((at, self.pos));
                }
                self.class_record(id, meta)?
            }
            6 => {
                let id = self.id()?;
                let s = self.lps()?;
                self.objects.insert(id, Obj::Str(Value::String(s)));
                let leaf = self.leaf(at, Prim::StrObj { id, own: true });
                self.own.insert(id, leaf);
                Rec::Val(Val::Ref(id))
            }
            7 => {
                let id = self.id()?;
                let kind = self.u8()?;
                let rank = self.count()?;
                let len_at = self.pos;
                let lens: Vec<usize> = (0..rank).map(|_| self.count()).collect::<Result<_, _>>()?;
                if matches!(kind, 3..=5) {
                    self.take(4 * rank)?;
                }
                let bt = self.u8()?;
                let extra = self.member_types_one(bt)?;
                let n = lens.iter().try_fold(1usize, |a, &b| a.checked_mul(b)).filter(|&n| n <= self.most()).ok_or(problem!(Damaged, "bad count"))?;
                if bt == 0 {
                    self.room(n)?;
                }
                let items = if bt == 0 { (0..n).map(|_| self.prim(extra)).collect::<Result<_, _>>()? } else if rank == 1 && kind == 0 { self.list_at(id, n, len_at)? } else { self.elements(n)? };
                if rank == 1 && bt != 0 {
                    self.arrays.insert(id, (len_at, self.pos));
                }
                self.objects.insert(id, Obj::Array(items));
                Rec::Val(Val::Ref(id))
            }
            8 => {
                let pt = self.u8()?;
                Rec::Val(self.prim(pt)?)
            }
            9 => {
                let id = self.id()?;
                self.backs.push((at, id));
                Rec::Val(Val::Back(id, at))
            }
            10 => Rec::Val(Val::Null),
            11 => Rec::End,
            13 => Rec::Nulls(self.u8()? as usize),
            14 => Rec::Nulls(self.count()?),
            15 => {
                let id = self.id()?;
                let len_at = self.pos;
                let n = self.count()?;
                let pt = self.u8()?;
                if pt == 2 && n > BLOB {
                    self.take(n)?;
                    self.objects.insert(id, Obj::Bytes(n));
                    return Ok(Rec::Val(Val::Ref(id)));
                }
                self.room(n)?;
                let items = (0..n).map(|_| self.prim(pt)).collect::<Result<_, _>>()?;
                self.arrays.insert(id, (len_at, self.pos));
                self.objects.insert(id, Obj::Array(items));
                Rec::Val(Val::Ref(id))
            }
            16 | 17 => {
                let id = self.id()?;
                let n = self.count()?;
                let items = self.list(id, n)?;
                self.objects.insert(id, Obj::Array(items));
                Rec::Val(Val::Ref(id))
            }
            _ => return Err(problem!(Layout, fmt "unsupported record type {t}")),
        })
    }
    fn member_types_one(&mut self, bt: u8) -> Result<u8, String> {
        Ok(match bt {
            0 | 7 => self.u8()?,
            3 => {
                self.lps()?;
                0
            }
            4 => {
                self.lps()?;
                self.i32()?;
                0
            }
            _ => 0,
        })
    }
}

/// "<Gold>k__BackingField" → "Gold".
fn member_name(n: &str) -> String {
    if let Some(rest) = n.strip_prefix('<') {
        if let Some(i) = rest.find(">k__BackingField") {
            return rest[..i].to_string();
        }
    }
    n.to_string()
}

struct V<'a> {
    objects: &'a HashMap<i32, Obj>,
    own: &'a HashMap<i32, usize>,
    leaves: &'a mut Vec<Leaf>,
    /// The leaves of references to strings, by offset.
    sites: HashMap<usize, usize>,
    editable: HashMap<String, usize>,
    visiting: HashSet<i32>,
    /// How many more values are shown. An object used in many places is shown in each, and
    /// a damaged file could ask for more of them than there is memory.
    left: usize,
}

impl V<'_> {
    fn val(&mut self, v: &Val, ptr: &str, depth: usize) -> Value {
        if self.left == 0 {
            return Value::String("<reference>".into());
        }
        self.left -= 1;
        match v {
            Val::Null => Value::Null,
            Val::Prim(x, leaf) => {
                if let Some(l) = leaf {
                    self.editable.insert(ptr.to_string(), *l);
                }
                x.clone()
            }
            Val::Back(id, at) => match self.objects.get(id) {
                // Each place that uses a string is its own value, even where the file holds
                // the text once.
                Some(Obj::Str(s)) => {
                    let leaves = &mut *self.leaves;
                    let leaf = *self.sites.entry(*at).or_insert_with(|| {
                        leaves.push(Leaf { start: *at, end: at + 5, prim: Prim::StrObj { id: *id, own: false } });
                        leaves.len() - 1
                    });
                    self.editable.insert(ptr.to_string(), leaf);
                    s.clone()
                }
                _ => self.obj(*id, ptr, depth),
            },
            Val::Ref(id) => self.obj(*id, ptr, depth),
        }
    }

    fn key_text(&self, v: &Val) -> String {
        match v {
            Val::Prim(x, _) => x.as_str().map(String::from).unwrap_or_else(|| x.to_string()),
            Val::Ref(id) | Val::Back(id, _) => match self.objects.get(id) {
                Some(Obj::Str(s)) => s.as_str().unwrap_or("").to_string(),
                // A value of an enum stands in a record of its own.
                Some(Obj::Class { members, .. }) => match &members[..] {
                    [(name, number @ Val::Prim(..))] if name == "value__" => self.key_text(number),
                    _ => format!("#{id}"),
                },
                _ => format!("#{id}"),
            },
            Val::Null => "null".into(),
        }
    }

    fn obj(&mut self, id: i32, ptr: &str, depth: usize) -> Value {
        if depth > 200 || !self.visiting.insert(id) {
            return Value::String("<reference>".into());
        }
        let out = match self.objects.get(&id).cloned() {
            None => Value::String("<missing object>".into()),
            Some(Obj::Bytes(n)) => Value::String(format!("<{n} bytes>")),
            Some(Obj::Str(s)) => {
                if let Some(&leaf) = self.own.get(&id) {
                    self.editable.insert(ptr.to_string(), leaf);
                }
                s
            }
            Some(Obj::Array(items)) => {
                Value::Array(items.iter().enumerate().map(|(i, v)| self.val(v, &format!("{ptr}/{i}"), depth + 1)).collect())
            }
            Some(Obj::Class { name, members }) => self.class(&name, &members, ptr, depth),
        };
        self.visiting.remove(&id);
        out
    }

    fn member<'m>(members: &'m [(String, Val)], name: &str) -> Option<&'m Val> {
        members.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    fn class(&mut self, name: &str, members: &[(String, Val)], ptr: &str, depth: usize) -> Value {
        // List<T>: show the first _size items of _items.
        if name.starts_with("System.Collections.Generic.List`1") {
            if let (Some(Val::Ref(items) | Val::Back(items, _)), Some(Val::Prim(size, _))) = (Self::member(members, "_items"), Self::member(members, "_size")) {
                let size = size.as_u64().unwrap_or(0) as usize;
                if let Some(Obj::Bytes(_)) = self.objects.get(items) {
                    // Without the bytes the count is no use, and a wrong one would break the save.
                    return Value::String(format!("<{size} bytes>"));
                }
                if let Some(Obj::Array(elems)) = self.objects.get(items).cloned() {
                    return Value::Array(
                        elems.iter().take(size).enumerate().map(|(i, v)| self.val(v, &format!("{ptr}/{i}"), depth + 1)).collect(),
                    );
                }
            }
        }
        // Dictionary<K,V>: KeyValuePairs → map.
        if name.starts_with("System.Collections.Generic.Dictionary`2") {
            if let Some(Val::Ref(pairs) | Val::Back(pairs, _)) = Self::member(members, "KeyValuePairs") {
                if let Some(Obj::Array(elems)) = self.objects.get(pairs).cloned() {
                    let mut m = Map::new();
                    for e in &elems {
                        let (Val::Ref(pid) | Val::Back(pid, _)) = e else { continue };
                        let Some(Obj::Class { members: kv, .. }) = self.objects.get(pid).cloned() else { continue };
                        let (Some(k), Some(v)) = (Self::member(&kv, "key"), Self::member(&kv, "value")) else { continue };
                        let key = unique_key(&m, &self.key_text(k));
                        let val = self.val(v, &child(ptr, &key), depth + 1);
                        m.insert(key, val);
                    }
                    return Value::Object(m);
                }
            }
        }
        let mut m = Map::new();
        for (n, v) in members {
            let key = unique_key(&m, &member_name(n));
            let val = self.val(v, &child(ptr, &key), depth + 1);
            m.insert(key, val);
        }
        Value::Object(m)
    }
}

#[derive(Clone, Debug)]
struct NrbfBackend {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    top_id: i32,
    /// Every reference to a string: (offset, object number), in file order.
    backs: Vec<(usize, i32)>,
    /// Where each message starts.
    messages: Vec<usize>,
}

impl NrbfBackend {
    /// The changed values as pieces of the file to replace.
    fn patches(&self, changes: &[(usize, Value)]) -> Result<Patches, String> {
        let mut p = Patches::default();
        let changed: HashSet<usize> = changes.iter().map(|(id, _)| self.leaves[*id].start).collect();
        let mut top = self.top_id;
        for (leaf, v) in changes {
            let l = &self.leaves[*leaf];
            let Prim::StrObj { id, own } = l.prim else {
                p.add(l.start, l.end, encode(l.prim, v)?);
                continue;
            };
            let text = v.as_str().ok_or(problem!(Text))?;
            let heir = if own { self.others(l, id).find(|at| !changed.contains(at)) } else { None };
            if own && heir.is_none() {
                p.add(l.start, l.end, string_record(id, text));
                continue;
            }
            // The changed place gets a string object of its own. If it held the text for
            // others, the first of those now writes it out.
            top = top.checked_add(1).ok_or(problem!(Missing, "the file has no object numbers left"))?;
            p.add(l.start, l.end, string_record(top, text));
            if let Some(at) = heir {
                p.add(at, at + 5, self.raw[l.start..l.end].to_vec());
            }
        }
        Ok(p)
    }

    /// The other references to the string written out by `own`, in file order. Object numbers
    /// start again with each message, so only those in the same message count.
    fn others(&self, own: &Leaf, id: i32) -> impl Iterator<Item = usize> + '_ {
        let msg = |at: usize| self.messages.partition_point(|&m| m <= at);
        let here = msg(own.start);
        self.backs.iter().filter(move |&&(at, i)| i == id && msg(at) == here).map(|&(at, _)| at)
    }
}

/// A string object record.
fn string_record(id: i32, s: &str) -> Vec<u8> {
    let mut out = vec![6];
    out.extend(id.to_le_bytes());
    out.extend(lps_bytes(s));
    out
}

fn lps_bytes(s: &str) -> Vec<u8> {
    let mut n = s.len();
    let mut out = Vec::new();
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            break;
        }
        out.push(b | 0x80);
    }
    out.extend_from_slice(s.as_bytes());
    out
}

fn encode(p: Prim, v: &Value) -> Result<Vec<u8>, String> {
    macro_rules! int {
        ($t:ty) => {
            (int_in(v, <$t>::MIN as i128, <$t>::MAX as i128, "This number")? as $t).to_le_bytes().to_vec()
        };
    }
    Ok(match p {
        Prim::Bool => vec![v.as_bool().ok_or(problem!(OnOff))? as u8],
        Prim::U8 => int!(u8),
        Prim::I8 => int!(i8),
        Prim::I16 => int!(i16),
        Prim::U16 => int!(u16),
        Prim::I32 => int!(i32),
        Prim::U32 => int!(u32),
        Prim::I64 => int!(i64),
        Prim::U64 => int!(u64),
        Prim::F32 => (v.as_f64().ok_or(problem!(Number))? as f32).to_le_bytes().to_vec(),
        Prim::F64 => v.as_f64().ok_or(problem!(Number))?.to_le_bytes().to_vec(),
        Prim::Str | Prim::StrObj { .. } => lps_bytes(v.as_str().ok_or(problem!(Text))?),
    })
}

impl Backend for NrbfBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = self.patches(changes)?.apply(&self.raw)?;
        // A file of a fixed size (GRIME, Green Hell) keeps it while the zeros at its end allow.
        let padding = self.raw.iter().rev().take_while(|&&b| b == 0).count();
        if padding > 0 && out.len() - padding <= self.raw.len() {
            out.resize(self.raw.len(), 0);
        }
        Ok(out)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if self.leaves[leaf].prim == Prim::F32 {
            crate::tree::round_f32(v)
        } else {
            v
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        encode(self.leaves[leaf].prim, v).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn looks(d: &[u8]) -> bool {
    // SerializationHeader record: type 0, rootId, headerId, MajorVersion 1, MinorVersion 0.
    d.len() > 17 && d[0] == 0 && d[9..13] == [1, 0, 0, 0] && d[13..17] == [0, 0, 0, 0]
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut p = P::new(d);
    let (mut starts, mut backs) = (vec![], vec![]);
    // One message, or (Green Hell) several written one after another, then zero padding.
    let mut messages: Vec<(String, Value)> = vec![];
    let mut editable = HashMap::new();
    let mut left = d.len().saturating_mul(8).max(1 << 21);
    loop {
        p.objects.clear();
        p.metas.clear();
        p.own.clear();
        p.arrays.clear();
        p.heads.clear();
        starts.push(p.pos);
        loop {
            if let Rec::End = p.record()? {
                break;
            }
        }
        let class = match p.objects.get(&p.root) {
            // A generic class carries its parts' full names after a backtick: "...Dictionary`2[[...]]".
            Some(Obj::Class { name, .. }) => name.split('`').next().and_then(|n| n.rsplit('.').next()).unwrap_or(name).to_string(),
            _ => String::new(),
        };
        let n = messages.len();
        backs.extend(p.backs.drain(..).filter(|(_, id)| matches!(p.objects.get(id), Some(Obj::Str(_)))));
        let mut v = V { objects: &p.objects, own: &p.own, leaves: &mut p.leaves, sites: HashMap::new(), editable: HashMap::new(), visiting: HashSet::new(), left };
        let view = v.obj(p.root, &format!("/{n}"), 0);
        left = v.left;
        editable.extend(v.editable);
        messages.push((class, view));
        let rest = &d[p.pos..];
        if rest.iter().all(|&b| b == 0) {
            break;
        }
        // A game that writes over its old file without shortening it leaves the end of a longer save behind.
        if !looks(rest) {
            break;
        }
        if messages.len() > 100_000 {
            return Err("too many messages".into());
        }
    }
    let boxes = messages.first().filter(|_| messages.len() == 1).and_then(|(_, view)| raft::boxes(&p, view));
    let backend = NrbfBackend { raw: d.to_vec(), leaves: p.leaves, top_id: p.top_id, backs, messages: starts };
    if messages.len() == 1 {
        let (class, view) = messages.pop().unwrap();
        let editable: HashMap<String, usize> = editable.into_iter().map(|(k, l)| (k["/0".len()..].to_string(), l)).collect();
        let name = if class.is_empty() { ".NET BinaryFormatter".to_string() } else { format!(".NET BinaryFormatter ({class})") };
        if let Some(boxes) = boxes {
            return Ok(raft::doc(view, editable, name, backend, boxes));
        }
        return Ok(TreeDoc::new(view, editable, name, Box::new(backend)));
    }
    let view = Value::Array(messages.into_iter().map(|(_, v)| v).collect());
    Ok(TreeDoc::new(view, editable, ".NET BinaryFormatter stream", Box::new(backend)))
}

/// What `append` puts at the end of a list.
#[derive(Clone, Debug, PartialEq)]
pub enum New {
    /// A text, in a list of texts.
    Text(String),
    /// A text and a whole number, in a list of objects that hold just those two.
    Pair(String, i32),
    /// A thing and how many there are of it, in a list of objects that hold an object of the
    /// given class (with just a number), a count and a second number.
    Stack { class: &'static str, id: i32, count: i32 },
}

/// The record of an object with its class spelled out: the members' names, the binary and extra
/// type information, and the values, all but the names as the file writes them.
fn spelled_out(id: i32, class: &str, names: &[&str], types: &[u8], library: i32, values: &[u8]) -> Vec<u8> {
    let mut b = vec![5];
    b.extend(id.to_le_bytes());
    b.extend(lps_bytes(class));
    b.extend((names.len() as i32).to_le_bytes());
    names.iter().for_each(|n| b.extend(lps_bytes(n)));
    b.extend(types);
    b.extend(library.to_le_bytes());
    b.extend(values);
    b
}

/// The file with entries added to the ends of lists the root object holds: `lists` names each
/// member and what it gets. The rest of the file keeps its bytes.
pub fn append(d: &[u8], lists: &[(&str, Vec<New>)]) -> Result<Vec<u8>, String> {
    const ODD: &str = "a list in this save isn't laid out as expected";
    let mut p = P::new(d);
    p.spans = Some(HashMap::new());
    while !matches!(p.record()?, Rec::End) {}
    let Some(Obj::Class { members: root, .. }) = p.objects.get(&p.root) else { return Err(ODD.into()) };
    let spans = p.spans.as_ref().ok_or(ODD)?;
    let mut top = p.top_id;
    let mut low = p.metas.keys().chain(p.objects.keys()).copied().min().unwrap_or(0).min(0);
    let mut out = Patches::default();
    // Whole objects that go before the end mark, after everything they refer to.
    let mut tail = vec![];
    let end = p.pos - 1;
    for (name, new) in lists.iter().filter(|l| !l.1.is_empty()) {
        let Some(Val::Ref(list) | Val::Back(list, _)) = V::member(root, name) else { return Err(ODD.into()) };
        let Some(Obj::Class { name: class, members }) = p.objects.get(list) else { return Err(ODD.into()) };
        let (Some(Val::Ref(items) | Val::Back(items, _)), Some(Val::Prim(size, Some(size_leaf)))) = (V::member(members, "_items"), V::member(members, "_size")) else { return Err(ODD.into()) };
        let (Some(span), Some(Obj::Array(have))) = (spans.get(items), p.objects.get(items)) else { return Err(ODD.into()) };
        let size = size.as_u64().unwrap_or(0) as usize;
        if !class.starts_with("System.Collections.Generic.List`1") || size == 0 || size > have.len() || span.starts.len() != have.len() || matches!(have[size - 1], Val::Null) {
            return Err(ODD.into());
        }
        // The places the list keeps free at its end: nothing, or an object with nothing in it.
        let free = &have[size..];
        let blank = |v: &Val| match v {
            Val::Ref(id) => matches!(p.objects.get(id), Some(Obj::Class { members, .. }) if members.iter().all(|m| match &m.1 {
                Val::Null => true,
                Val::Prim(v, _) => *v == 0,
                _ => false,
            })),
            _ => false,
        };
        let nulls = free.iter().all(|v| matches!(v, Val::Null));
        if !nulls && !free.iter().all(blank) {
            return Err(ODD.into());
        }
        // Every new object is described like the first one in the list.
        let first = match have.first() {
            Some(Val::Ref(id) | Val::Back(id, _)) => *id,
            _ => return Err(ODD.into()),
        };
        let mut bytes = vec![];
        for n in new {
            top = top.checked_add(1).ok_or(problem!(Missing, "the file has no object numbers left"))?;
            match (n, p.objects.get(&first)) {
                (New::Text(t), Some(Obj::Str(_))) => bytes.extend(string_record(top, t)),
                (New::Pair(t, n), Some(Obj::Class { .. })) => {
                    // A text and an Int32 (types 1 and 0, 8).
                    let meta = p.metas.get(&first).ok_or(ODD)?;
                    if meta.types.as_deref().is_none_or(|t| t.len() != 2 || t[0].0 != 1 || t[1] != (0, 8)) {
                        return Err(ODD.into());
                    }
                    low = low.checked_sub(1).ok_or(problem!(Missing, "the file has no object numbers left"))?;
                    bytes.push(1);
                    bytes.extend(low.to_le_bytes());
                    bytes.extend(meta.from.to_le_bytes());
                    bytes.extend(string_record(top, t));
                    bytes.extend(n.to_le_bytes());
                }
                (New::Stack { class, id, count }, Some(Obj::Class { .. })) => {
                    // An object and two Int32s.
                    let meta = p.metas.get(&first).ok_or(ODD)?;
                    if meta.library == 0 || meta.types.as_deref().is_none_or(|t| t.len() != 3 || t[0].0 != 4 || t[1..] != [(0, 8), (0, 8)]) {
                        return Err(ODD.into());
                    }
                    let thing = top.checked_add(1).ok_or(problem!(Missing, "the file has no object numbers left"))?;
                    bytes.push(9);
                    bytes.extend(top.to_le_bytes());
                    let names: Vec<&str> = meta.names.iter().map(String::as_str).collect();
                    let types = [&[4, 0, 0][..], &lps_bytes(class), &meta.library.to_le_bytes(), &[8, 8]].concat();
                    let values = [&[9][..], &thing.to_le_bytes(), &count.to_le_bytes(), &[0; 4]].concat();
                    tail.extend(spelled_out(top, &meta.name, &names, &types, meta.library, &values));
                    tail.extend(spelled_out(thing, class, &["ID"], &[0, 8], meta.library, &id.to_le_bytes()));
                    top = thing;
                }
                _ => return Err(ODD.into()),
            }
        }
        // The new entries take the free places, or make the list longer.
        let left = free.len().saturating_sub(new.len());
        let at = |i: usize| span.starts.get(i).copied().unwrap_or(span.end);
        match left {
            0 => {}
            _ if !nulls => bytes.extend(&d[at(size + new.len())..span.end]),
            1 => bytes.push(10),
            2..=255 => bytes.extend([13, left as u8]),
            _ => {
                bytes.push(14);
                bytes.extend((left as i32).to_le_bytes());
            }
        }
        out.add(at(size), span.end, bytes);
        let int = |n: usize| i32::try_from(n).map(|n| n.to_le_bytes().to_vec()).map_err(|_| "the list is too long".to_string());
        if new.len() > free.len() {
            out.add(span.len_at, span.len_at + 4, int(size + new.len())?);
        }
        let l = &p.leaves[*size_leaf];
        if l.prim != Prim::I32 {
            return Err(ODD.into());
        }
        out.add(l.start, l.end, int(size + new.len())?);
    }
    if !tail.is_empty() {
        out.add(end, end, tail);
    }
    out.apply(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Header, then a class "Save" with untyped members, whose values are `body`.
    pub fn save(members: &[&str], body: &[u8]) -> Vec<u8> {
        let mut d = vec![0];
        for n in [1i32, -1, 1, 0] {
            d.extend(n.to_le_bytes());
        }
        d.push(2);
        d.extend(1i32.to_le_bytes());
        d.extend(lps_bytes("Save"));
        d.extend((members.len() as i32).to_le_bytes());
        members.iter().for_each(|m| d.extend(lps_bytes(m)));
        d.extend(body);
        d.push(11);
        d
    }

    pub fn back(id: i32) -> Vec<u8> {
        [&[9][..], &id.to_le_bytes()].concat()
    }

    #[test]
    fn a_text_used_in_several_places_changes_where_it_was_edited() {
        let d = save(&["a", "b", "c"], &[string_record(2, "Fire"), back(2), back(2)].concat());
        let read = |doc: &TreeDoc| ["/a", "/b", "/c"].map(|p| doc.view.pointer(p).and_then(Value::as_str).unwrap_or("?").to_string());
        for changed in 1..8u8 {
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let want: Vec<String> = (0..3).map(|i| if changed >> i & 1 == 1 { format!("Ice {i}") } else { "Fire".into() }).collect();
            for (i, p) in ["/a", "/b", "/c"].iter().enumerate().filter(|(i, _)| changed >> i & 1 == 1) {
                doc.set(p, want[i].as_str().into()).unwrap();
            }
            assert_eq!(read(&doc)[..], want[..]);
            assert_eq!(read(&parse(&doc.to_bytes().unwrap()).unwrap())[..], want[..], "edits {changed:03b}");
        }
    }

    #[test]
    fn long_lists_of_bytes_stay_as_they_are() {
        let list = |id: i32, n: usize| [&[15][..], &id.to_le_bytes(), &(n as i32).to_le_bytes(), &[2], &vec![200; n]].concat();
        let d = save(&["gold", "fog", "same", "few"], &[string_record(5, "12"), list(2, BLOB + 1), back(2), list(3, 4)].concat());
        let mut doc = parse(&d).unwrap();
        assert_eq!((&doc.view["fog"], &doc.view["same"]), (&"<131073 bytes>".into(), &"<131073 bytes>".into()));
        assert!(!doc.editable.contains_key("/fog") && !doc.editable.contains_key("/same"));
        doc.set("/few/3", 7.into()).unwrap();
        doc.set("/gold", "9".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() - 1);
        assert_eq!(parse(&out).unwrap().view["few"], serde_json::json!([200, 200, 200, 7]));
        assert!(parse(&d[..d.len() / 2]).is_err());
    }

    #[test]
    fn a_growing_list_of_many_bytes_hides_its_count() {
        let name = "System.Collections.Generic.List`1[[System.Byte]]";
        let mut list = [&[4][..], &2i32.to_le_bytes(), &lps_bytes(name), &3i32.to_le_bytes()].concat();
        ["_items", "_size", "_version"].iter().for_each(|m| list.extend(lps_bytes(m)));
        list.extend([7, 0, 0, 2, 8, 8]);
        list.extend(back(3));
        list.extend([140_000i32.to_le_bytes(), 9i32.to_le_bytes()].concat());
        let bytes = [&[15][..], &3i32.to_le_bytes(), &(2 * BLOB as i32).to_le_bytes(), &[2], &vec![1; 2 * BLOB]].concat();
        let doc = parse(&save(&["fog"], &[list, bytes].concat())).unwrap();
        assert_eq!(doc.view["fog"], "<140000 bytes>");
        assert!(doc.editable.is_empty(), "{:?}", doc.editable.keys());
    }

    #[test]
    fn a_damaged_file_is_refused_quickly() {
        // Lists inside lists, 200,000 deep.
        let mut deep = vec![];
        for id in 2..200_000i32 {
            deep.push(16);
            deep.extend(id.to_le_bytes());
            deep.extend(1i32.to_le_bytes());
        }
        assert!(parse(&save(&["a"], &deep)).is_err());
        // Many lists of millions of empty values each.
        let mut empty = vec![];
        for id in 2..50_000i32 {
            empty.push(16);
            empty.extend(id.to_le_bytes());
            empty.extend(5_000_000i32.to_le_bytes());
            empty.push(14);
            empty.extend(5_000_000i32.to_le_bytes());
        }
        let names: Vec<String> = (2..50_000).map(|i| i.to_string()).collect();
        assert!(parse(&save(&names.iter().map(String::as_str).collect::<Vec<_>>(), &empty)).is_err());
        // A list of 2^60 empty values.
        let mut wide = vec![7];
        wide.extend(2i32.to_le_bytes());
        wide.push(2);
        wide.extend(4i32.to_le_bytes());
        (0..4).for_each(|_| wide.extend(1000i32.to_le_bytes()));
        wide.extend([0, 17]);
        assert!(parse(&save(&["a"], &wide)).is_err());
    }

    #[test]
    fn objects_shared_over_and_over_are_not_all_shown() {
        // Sixty lists, each with the next one twice.
        let mut lists = vec![];
        for id in 2..62i32 {
            lists.push(16);
            lists.extend(id.to_le_bytes());
            lists.extend(2i32.to_le_bytes());
            lists.extend([back(id + 1), back(id + 1)].concat());
        }
        lists.extend(string_record(62, "x"));
        let names: Vec<String> = (0..61).map(|i| i.to_string()).collect();
        let d = save(&names.iter().map(String::as_str).collect::<Vec<_>>(), &lists);
        assert_eq!(parse(&d).unwrap().to_bytes().unwrap(), d);
    }
}
