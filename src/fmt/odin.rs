//! Unity games that store their save with the Odin Serializer's binary format (Spiritfarer,
//! Big Ambitions, BALL x PIT): a stream of tagged entries, `02 2F 00 00 00 00 01 <len> <UTF-16
//! type name>` first. Nodes hold named fields (strings, numbers, nested nodes), arrays, and
//! back-references to nodes that were written earlier.
//!
//! Numbers, flags and text are shown as values and edited in place: the stream has no sizes or
//! offsets, so a changed number keeps its width and a changed text only changes its own length
//! prefix. Everything else is copied back byte for byte. Back-references and the few types with
//! no useful editor (decimals, GUIDs, characters) are shown as text and stay read-only. Two lists
//! of Peglin's may also gain or lose entries; each carries its own count, and nothing else does.

use crate::tree::{child, f32_value, int_in, num, round_f32, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// The data starts with a node (maybe with a name of its own) whose type name follows.
pub fn looks(d: &[u8]) -> bool {
    if d.len() <= 16 || !(1..=4).contains(&d[0]) {
        return false;
    }
    let mut w = Walk::new(d);
    w.pos = 1;
    // A name or a type is short and plain: anything else isn't one.
    let short = |w: &mut Walk| {
        let n = d.get(w.pos + 1..w.pos + 5).map_or(-1, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        (1..=512).contains(&n) && w.string().is_ok_and(|(s, _)| !s.contains(char::is_control))
    };
    (d[0] % 2 == 0 || short(&mut w)) && d.get(w.pos) == Some(&0x2F) && {
        w.pos += 5;
        short(&mut w)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
    Bool,
    /// Text; true when it is stored as UTF-16.
    Str(bool),
    /// A whole `System.String[]` or `System.Int32[]`, which may gain or lose entries.
    Texts,
    Ints,
}

#[derive(Clone, Copy, Debug)]
struct Target {
    start: usize,
    end: usize,
    kind: Kind,
}

impl Target {
    fn is_list(&self) -> bool {
        matches!(self.kind, Kind::Texts | Kind::Ints)
    }
}

#[derive(Clone, Debug)]
struct OdinBackend {
    raw: Vec<u8>,
    targets: Vec<Target>,
    /// Where each list that may grow is shown, and its target.
    lists: Vec<(String, usize)>,
}

fn encode(kind: Kind, v: &Value) -> Result<Vec<u8>, String> {
    let ranged = |lo: i128, hi: i128| int_in(v, lo, hi, "this number");
    Ok(match kind {
        Kind::I8 => vec![ranged(i8::MIN as i128, i8::MAX as i128)? as i8 as u8],
        Kind::U8 => vec![ranged(0, u8::MAX as i128)? as u8],
        Kind::I16 => (ranged(i16::MIN as i128, i16::MAX as i128)? as i16).to_le_bytes().to_vec(),
        Kind::U16 => (ranged(0, u16::MAX as i128)? as u16).to_le_bytes().to_vec(),
        Kind::I32 => (ranged(i32::MIN as i128, i32::MAX as i128)? as i32).to_le_bytes().to_vec(),
        Kind::U32 => (ranged(0, u32::MAX as i128)? as u32).to_le_bytes().to_vec(),
        Kind::I64 => (ranged(i64::MIN as i128, i64::MAX as i128)? as i64).to_le_bytes().to_vec(),
        Kind::U64 => (ranged(0, u64::MAX as i128)? as u64).to_le_bytes().to_vec(),
        Kind::F32 => {
            let f = v.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number))?;
            if f.abs() > f32::MAX as f64 {
                return Err(problem!(OutOfRange).into());
            }
            (f as f32).to_le_bytes().to_vec()
        }
        Kind::F64 => v.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number))?.to_le_bytes().to_vec(),
        Kind::Bool => vec![v.as_bool().ok_or(problem!(OnOff))? as u8],
        Kind::Str(wide) => {
            let t = v.as_str().ok_or(problem!(Text))?;
            if t.chars().count() > 1_000_000 {
                return Err(problem!(TextTooLong, "this text is too long").into());
            }
            if !wide && t.chars().all(|c| (c as u32) < 256) {
                let mut out = vec![0u8];
                out.extend((t.chars().count() as i32).to_le_bytes());
                out.extend(t.chars().map(|c| c as u32 as u8));
                out
            } else {
                let units: Vec<u16> = t.encode_utf16().collect();
                let mut out = vec![1u8];
                out.extend((units.len() as i32).to_le_bytes());
                out.extend(units.iter().flat_map(|u| u.to_le_bytes()));
                out
            }
        }
        Kind::Texts | Kind::Ints => {
            let items = v.as_array().filter(|a| a.len() <= SMALL_ARRAY).ok_or("must be a list of at most 256 entries")?;
            let texts = kind == Kind::Texts;
            let mut out = vec![];
            if texts {
                out.push(6);
                out.extend((items.len() as i64).to_le_bytes());
            } else {
                out.push(8);
                out.extend((items.len() as i32).to_le_bytes());
                out.extend(4i32.to_le_bytes());
            }
            for item in items {
                if texts {
                    out.push(40);
                }
                out.extend(encode(if texts { Kind::Str(true) } else { Kind::I32 }, item)?);
            }
            if texts {
                out.push(7);
            }
            out
        }
    })
}

impl Backend for OdinBackend {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let mut p = Patches::default();
        // A list that is written whole already holds the edits of its entries.
        let whole: Vec<&Target> = changes.iter().filter_map(|(id, _)| self.targets.get(*id)).filter(|t| t.is_list()).collect();
        for (id, v) in changes {
            let t = self.targets.get(*id).ok_or(problem!(Lost, "couldn't locate an edited value"))?;
            if !t.is_list() && whole.iter().any(|w| (w.start..w.end).contains(&t.start)) {
                continue;
            }
            let v = self.lists.iter().find(|(_, l)| l == id).and_then(|(p, _)| view.pointer(p)).unwrap_or(v);
            p.add(t.start, t.end, encode(t.kind, v)?);
        }
        p.apply(&self.raw)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let t = self.targets.get(leaf).ok_or(problem!(Lost, "missing value"))?;
        encode(t.kind, v).map(|_| ())
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.targets.get(leaf) {
            Some(Target { kind: Kind::F32, .. }) => round_f32(v),
            _ => v,
        }
    }

    fn reshapes(&self, leaf: usize) -> bool {
        self.targets.get(leaf).is_some_and(Target::is_list)
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        changes.iter().any(|(leaf, _)| self.reshapes(*leaf)).then(|| view == other)
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// What the walk found, before the shape of the tree is decided.
enum N {
    Leaf(Value, usize),
    Plain(Value),
    Node(Vec<(Option<String>, N)>),
    Array(Vec<N>),
}

struct Walk<'a> {
    d: &'a [u8],
    pos: usize,
    types: HashMap<i32, String>,
    targets: Vec<Target>,
    /// The fields of Peglin's that may gain or lose entries, by name, with their targets.
    lists: Vec<(String, usize)>,
    depth: usize,
    entries: usize,
    /// The type named first, which is the save's own.
    first_type: Option<String>,
}

const MAX_ENTRIES: usize = 20_000_000;
/// Arrays of plain numbers up to this many elements are opened value by value.
const SMALL_ARRAY: usize = 256;

impl<'a> Walk<'a> {
    fn new(d: &'a [u8]) -> Self {
        Walk { d, pos: 0, types: HashMap::new(), targets: vec![], lists: vec![], depth: 0, entries: 0, first_type: None }
    }

    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.d.len()).ok_or(problem!(CutOff))?;
        let s = &self.d[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn i32(&mut self) -> Result<i32, String> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i64(&mut self) -> Result<i64, String> {
        let b = self.take(8)?;
        Ok(i64::from_le_bytes(b.try_into().map_err(|_| problem!(CutOff))?))
    }

    /// Returns the text and whether it was stored as UTF-16.
    fn string(&mut self) -> Result<(String, bool), String> {
        let wide = match self.u8()? {
            0 => false,
            1 => true,
            _ => return Err("a text has an unknown encoding".into()),
        };
        let n = self.i32()?;
        if n < 0 {
            return Err("a text has a negative length".into());
        }
        let n = n as usize;
        if wide {
            let b = self.take(n.checked_mul(2).ok_or(problem!(TextTooLong, "a text is too long"))?)?;
            let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            Ok((String::from_utf16_lossy(&units), true))
        } else {
            Ok((self.take(n)?.iter().map(|b| *b as char).collect(), false))
        }
    }

    fn type_entry(&mut self) -> Result<Option<String>, String> {
        match self.u8()? {
            0x2F => {
                let id = self.i32()?;
                let (name, _) = self.string()?;
                self.types.insert(id, name.clone());
                self.first_type.get_or_insert_with(|| name.clone());
                Ok(Some(name))
            }
            0x30 => {
                let id = self.i32()?;
                Ok(Some(self.types.get(&id).cloned().ok_or("a type refers to one not yet named")?))
            }
            0x2E => Ok(None),
            _ => Err(problem!(Layout, "expected a type name").into()),
        }
    }

    fn leaf(&mut self, start: usize, kind: Kind, v: Value) -> N {
        self.targets.push(Target { start, end: self.pos, kind });
        N::Leaf(v, self.targets.len() - 1)
    }

    /// A primitive entry whose tag is `code` (15..=46); the name has been read already.
    fn primitive(&mut self, code: u8) -> Result<N, String> {
        let start = self.pos;
        let t = (code - 15) / 2;
        macro_rules! le {
            ($ty:ty, $n:expr) => {{
                let b = self.take($n)?;
                <$ty>::from_le_bytes(b.try_into().map_err(|_| problem!(CutOff))?)
            }};
        }
        Ok(match t {
            0 => {
                let v = le!(i8, 1);
                self.leaf(start, Kind::I8, Value::from(v))
            }
            1 => {
                let v = le!(u8, 1);
                self.leaf(start, Kind::U8, Value::from(v))
            }
            2 => {
                let v = le!(i16, 2);
                self.leaf(start, Kind::I16, Value::from(v))
            }
            3 => {
                let v = le!(u16, 2);
                self.leaf(start, Kind::U16, Value::from(v))
            }
            4 => {
                let v = le!(i32, 4);
                self.leaf(start, Kind::I32, Value::from(v))
            }
            5 => {
                let v = le!(u32, 4);
                self.leaf(start, Kind::U32, Value::from(v))
            }
            6 => {
                let v = le!(i64, 8);
                self.leaf(start, Kind::I64, Value::from(v))
            }
            7 => {
                let v = le!(u64, 8);
                self.leaf(start, Kind::U64, Value::from(v))
            }
            8 => {
                let v = le!(f32, 4);
                self.leaf(start, Kind::F32, if v.is_finite() { f32_value(v) } else { Value::String(v.to_string()) })
            }
            9 => {
                let v = le!(f64, 8);
                self.leaf(start, Kind::F64, num(v))
            }
            10 => {
                self.take(16)?;
                N::Plain(Value::String("<decimal number>".into()))
            }
            11 => {
                let b = self.take(2)?;
                let u = u16::from_le_bytes([b[0], b[1]]);
                N::Plain(Value::String(char::from_u32(u as u32).map(String::from).unwrap_or_default()))
            }
            12 => {
                let (s, wide) = self.string()?;
                self.leaf(start, Kind::Str(wide), Value::String(s))
            }
            13 => {
                let b = self.take(16)?;
                N::Plain(Value::String(b.iter().map(|x| format!("{x:02x}")).collect()))
            }
            14 => {
                let v = self.u8()?;
                self.leaf(start, Kind::Bool, Value::Bool(v != 0))
            }
            _ => N::Plain(Value::Null),
        })
    }

    fn entry(&mut self, code: u8) -> Result<(Option<String>, N), String> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(problem!(WontFit).into());
        }
        self.depth += 1;
        if self.depth > 200 {
            return Err(problem!(Layout, "nested too deeply").into());
        }
        let named = code % 2 == 1;
        let r = match code {
            1..=4 => {
                let name = if code == 1 || code == 3 { Some(self.string()?.0) } else { None };
                let ty = self.type_entry()?;
                if code <= 2 {
                    self.i32()?;
                }
                let start = self.pos;
                let kids = self.node_body_typed(ty.as_deref())?;
                if let Some(name) = name.as_deref().filter(|n| PEGLIN_LISTS.contains(n)) {
                    let kind = match (ty.as_deref().and_then(|t| t.split(',').next()), &kids[..]) {
                        (Some("System.String[]"), [(None, N::Array(_))]) => Some(Kind::Texts),
                        (Some("System.Int32[]"), [(None, N::Array(_))]) => Some(Kind::Ints),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        // Up to the end mark of the node.
                        self.targets.push(Target { start, end: self.pos - 1, kind });
                        self.lists.push((name.to_string(), self.targets.len() - 1));
                    }
                }
                (name, N::Node(kids))
            }
            6 => {
                let n = self.i64()?;
                if n < 0 || n as u64 > self.d.len() as u64 {
                    return Err("an array has a bad length".into());
                }
                let mut items = Vec::with_capacity((n as usize).min(1 << 16));
                for _ in 0..n {
                    let c = self.u8()?;
                    items.push(self.entry(c)?.1);
                }
                let mut end = self.u8()?;
                // A grid has its sizes ("99|108") in front, which the count leaves out.
                if end != 7 && matches!(items.first(), Some(N::Leaf(Value::String(s), _)) if s.contains('|')) {
                    items.push(self.entry(end)?.1);
                    end = self.u8()?;
                }
                if end != 7 {
                    return Err("an array doesn't end where it should".into());
                }
                (None, N::Array(items))
            }
            8 => self.entry_prim_array(None)?,
            9 | 11 | 50 => {
                let name = self.string()?.0;
                let what = match code {
                    9 => format!("<same object as #{}>", self.i32()?),
                    11 => format!("<external object #{}>", self.i32()?),
                    _ => format!("<external object {}>", self.string()?.0),
                };
                (Some(name), N::Plain(Value::String(what)))
            }
            10 | 12 | 51 => {
                let what = match code {
                    10 => format!("<same object as #{}>", self.i32()?),
                    12 => format!("<external object #{}>", self.i32()?),
                    _ => format!("<external object {}>", self.string()?.0),
                };
                (None, N::Plain(Value::String(what)))
            }
            13 => {
                let name = self.string()?.0;
                self.take(16)?;
                (Some(name), N::Plain(Value::String("<external object>".into())))
            }
            14 => {
                self.take(16)?;
                (None, N::Plain(Value::String("<external object>".into())))
            }
            15..=46 => {
                let name = if named { Some(self.string()?.0) } else { None };
                (name, self.primitive(code)?)
            }
            _ => return Err(problem!(Layout, "an entry type this reader doesn't know").into()),
        };
        self.depth -= 1;
        Ok(r)
    }

    fn node_body_typed(&mut self, ty: Option<&str>) -> Result<Vec<(Option<String>, N)>, String> {
        // Primitive arrays (`System.Int32[]` and the like) carry their element type in the node's.
        let mut out = vec![];
        loop {
            let code = self.u8()?;
            if code == 5 {
                return Ok(out);
            }
            let r = if code == 8 { self.entry_prim_array(ty)? } else { self.entry(code)? };
            out.push(r);
        }
    }

    fn entry_prim_array(&mut self, ty: Option<&str>) -> Result<(Option<String>, N), String> {
        let n = self.i32()?;
        let w = self.i32()?;
        if n < 0 || !(1..=16).contains(&w) {
            return Err("a number array has a bad size".into());
        }
        let (n, w) = (n as usize, w as usize);
        let start = self.pos;
        self.take(n.checked_mul(w).ok_or("a number array is too long")?)?;
        Ok((None, self.prim_array(ty, start, n, w)))
    }

    fn prim_array(&mut self, ty: Option<&str>, start: usize, n: usize, w: usize) -> N {
        let name = ty.and_then(|t| t.split(',').next()).unwrap_or("");
        let kind = match (name, w) {
            ("System.SByte[]", 1) => Some(Kind::I8),
            ("System.Byte[]", 1) => Some(Kind::U8),
            ("System.Boolean[]", 1) => Some(Kind::Bool),
            ("System.Int16[]", 2) => Some(Kind::I16),
            ("System.UInt16[]", 2) => Some(Kind::U16),
            ("System.Int32[]", 4) => Some(Kind::I32),
            ("System.UInt32[]", 4) => Some(Kind::U32),
            ("System.Single[]", 4) => Some(Kind::F32),
            ("System.Int64[]", 8) => Some(Kind::I64),
            ("System.UInt64[]", 8) => Some(Kind::U64),
            ("System.Double[]", 8) => Some(Kind::F64),
            _ => None,
        };
        let Some(kind) = kind.filter(|_| n <= SMALL_ARRAY) else {
            return N::Plain(Value::String(format!("<{n} values of {w} byte{}>", if w == 1 { "" } else { "s" })));
        };
        let mut items = Vec::with_capacity(n);
        for i in 0..n {
            let at = start + i * w;
            let b = &self.d[at..at + w];
            let v = match kind {
                Kind::I8 => Value::from(b[0] as i8),
                Kind::U8 => Value::from(b[0]),
                Kind::Bool => Value::Bool(b[0] != 0),
                Kind::I16 => Value::from(i16::from_le_bytes([b[0], b[1]])),
                Kind::U16 => Value::from(u16::from_le_bytes([b[0], b[1]])),
                Kind::I32 => Value::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])),
                Kind::U32 => Value::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
                Kind::F32 => {
                    let f = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                    if f.is_finite() {
                        f32_value(f)
                    } else {
                        Value::String(f.to_string())
                    }
                }
                Kind::I64 => Value::from(i64::from_le_bytes(b.try_into().unwrap_or([0; 8]))),
                Kind::U64 => Value::from(u64::from_le_bytes(b.try_into().unwrap_or([0; 8]))),
                Kind::F64 => num(f64::from_le_bytes(b.try_into().unwrap_or([0; 8]))),
                Kind::Str(_) | Kind::Texts | Kind::Ints => Value::Null,
            };
            self.targets.push(Target { start: at, end: at + w, kind });
            items.push(N::Leaf(v, self.targets.len() - 1));
        }
        N::Array(items)
    }
}

/// The key of a dictionary's entry, as text.
fn pair_key(n: &N) -> Option<String> {
    let N::Node(kv) = n else { return None };
    match &kv[..] {
        [(Some(k), N::Leaf(key, _) | N::Plain(key)), (Some(v), _)] if k == "$k" && v == "$v" => Some(key.as_str().map_or_else(|| key.to_string(), str::to_string)),
        _ => None,
    }
}

/// Decide the shape: named fields make an object; a node with only unnamed entries (a list, a
/// vector) is its array or its values; unnamed entries beside named ones go under `items`.
///
/// `by_key`: a dictionary, which is a list of `$k` and `$v` pairs, shows as an object.
fn build(n: N, ptr: &str, editable: &mut HashMap<String, usize>, by_key: bool) -> Value {
    match n {
        N::Array(items) if by_key && !items.is_empty() && items.iter().all(|i| pair_key(i).is_some()) => {
            let mut out = Map::new();
            for i in items {
                let key = unique_key(&out, &pair_key(&i).unwrap_or_default());
                if let N::Node(mut kv) = i {
                    let v = build(kv.pop().map_or(N::Plain(Value::Null), |p| p.1), &child(ptr, &key), editable, by_key);
                    out.insert(key, v);
                }
            }
            Value::Object(out)
        }
        N::Leaf(v, id) => {
            editable.insert(ptr.to_string(), id);
            v
        }
        N::Plain(v) => v,
        N::Array(items) => Value::Array(items.into_iter().enumerate().map(|(i, c)| build(c, &format!("{ptr}/{i}"), editable, by_key)).collect()),
        N::Node(kids) => {
            let (mut named, mut unnamed) = (vec![], vec![]);
            for (k, c) in kids {
                match k {
                    Some(k) => named.push((k, c)),
                    None => unnamed.push(c),
                }
            }
            if named.is_empty() {
                if unnamed.len() == 1 && matches!(unnamed[0], N::Array(_)) {
                    return build(unnamed.pop().unwrap_or(N::Plain(Value::Null)), ptr, editable, by_key);
                }
                return build(N::Array(unnamed), ptr, editable, by_key);
            }
            let mut out = Map::new();
            for (k, c) in named {
                let key = unique_key(&out, &k);
                let v = build(c, &child(ptr, &key), editable, by_key);
                out.insert(key, v);
            }
            if !unnamed.is_empty() {
                let key = unique_key(&out, "items");
                let c = if unnamed.len() == 1 { unnamed.pop().unwrap_or(N::Plain(Value::Null)) } else { N::Array(unnamed) };
                let v = build(c, &child(ptr, &key), editable, by_key);
                out.insert(key, v);
            }
            Value::Object(out)
        }
    }
}

/// The save types of the games with a screen of their own, which counts on the lists as they are.
const OWN_SCREEN: [&str; 3] = ["GameInstance", "SaveGame", "MetaSaveData"];

/// The orbs and relics Peglin has unlocked.
const PEGLIN_LISTS: [&str; 2] = ["_unlockedOrbs", "_unlockedRelics"];
const PEGLIN_DATA: &str = "/items/PersistentPlayerSaveData/Value";

/// The root type decides which game's name the kind carries.
fn kind_name(root_type: &str, view: &Value) -> &'static str {
    let head = root_type.split(',').map(str::trim).collect::<Vec<_>>();
    match (head.first().copied(), head.get(1).copied()) {
        (Some("GameInstance"), Some("BigAmbitions")) => "Big Ambitions save",
        (Some("SaveSystem.GameState"), Some("Mouse")) if view.pointer("/Player/inventory/ownedCash").is_some() => "Mouse: P.I. For Hire save",
        (Some("SaveGame"), Some("Assembly-CSharp")) if view.get("_currency").is_some() => "Spiritfarer save",
        (Some("MetaSaveData"), Some("Assembly-CSharp")) if view.get("NumResources").is_some() => "BALL x PIT save",
        (Some("DataCentral"), Some("Assembly-CSharp")) if view.pointer("/Player/UnspentSkillPoints").is_some() => super::disciples_liberation::KIND,
        _ if view.pointer(&format!("{PEGLIN_DATA}/_cruciballLevels")).is_some() => "Peglin save",
        _ => "Odin Serializer data",
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    parse_after(d, 0)
}

/// Reads a save with a header of `head` bytes in front.
pub fn parse_after(d: &[u8], head: usize) -> Result<TreeDoc, String> {
    if !d.get(head..).is_some_and(looks) {
        return Err(problem!(OtherFile, "not an Odin Serializer save").into());
    }
    let mut w = Walk::new(d);
    w.pos = head;
    // REPLACED fills its files up with zeros, which no entry starts with.
    let end = d.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1);
    // Usually one node; a game that writes its values one by one has several, each with a name.
    let mut roots = vec![];
    while w.pos < end && !(w.pos + 1 == d.len() && d[w.pos] == 0x31) {
        let code = w.u8()?;
        roots.push(w.entry(code)?);
    }
    let root_type = w.first_type.take().unwrap_or_default();
    let root = if roots.len() == 1 { roots.remove(0).1 } else { N::Node(roots) };
    let mut editable = HashMap::new();
    let view = build(root, "", &mut editable, !OWN_SCREEN.contains(&root_type.split(',').next().unwrap_or_default().trim()));
    if !(view.is_object() || view.is_array()) {
        return Err(problem!(OtherFile, "not an Odin Serializer save").into());
    }
    let kind = kind_name(&root_type, &view);
    let mut lists = vec![];
    if kind == "Peglin save" {
        for (name, id) in w.lists {
            let ptr = format!("{PEGLIN_DATA}/{name}");
            if view.pointer(&ptr).is_some_and(Value::is_array) && !editable.contains_key(&ptr) {
                editable.insert(ptr.clone(), id);
                lists.push((ptr, id));
            }
        }
    }
    let backend = OdinBackend { raw: d.to_vec(), targets: w.targets, lists };
    let mut doc = TreeDoc::new(view, editable, kind, Box::new(backend));
    if kind == "Peglin save" {
        // -1: that class has not beaten a run yet.
        let levels: Vec<String> = ["_cruciballLevels", "_selectedCruciballLevels"].iter().flat_map(|f| (0..4).map(move |n| format!("{PEGLIN_DATA}/{f}/{n}"))).collect();
        doc.limit(&levels, -1, 20);
    }
    Ok(doc)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn s16(out: &mut Vec<u8>, t: &str) {
        out.push(1);
        out.extend((t.encode_utf16().count() as i32).to_le_bytes());
        out.extend(t.encode_utf16().flat_map(|u| u.to_le_bytes()));
    }

    pub fn named_int(out: &mut Vec<u8>, name: &str, v: i32) {
        out.push(23);
        s16(out, name);
        out.extend(v.to_le_bytes());
    }

    pub fn named_float(out: &mut Vec<u8>, name: &str, v: f32) {
        out.push(31);
        s16(out, name);
        out.extend(v.to_le_bytes());
    }

    pub fn named_str(out: &mut Vec<u8>, name: &str, v: &str) {
        out.push(39);
        s16(out, name);
        s16(out, v);
    }

    pub fn named_bool(out: &mut Vec<u8>, name: &str, v: bool) {
        out.push(43);
        s16(out, name);
        out.push(v as u8);
    }

    /// Start of the root node: `02`, the type name entry, the node id.
    pub fn root(out: &mut Vec<u8>, ty: &str, id: i32) {
        out.push(2);
        out.push(0x2F);
        out.extend(0i32.to_le_bytes());
        s16(out, ty);
        out.extend(id.to_le_bytes());
    }

    /// A named reference node holding a primitive array.
    pub fn named_prim_array(out: &mut Vec<u8>, name: &str, ty: &str, type_id: i32, node_id: i32, w: i32, data: &[u8]) {
        out.push(1);
        s16(out, name);
        out.push(0x2F);
        out.extend(type_id.to_le_bytes());
        s16(out, ty);
        out.extend(node_id.to_le_bytes());
        out.push(8);
        out.extend((data.len() as i32 / w).to_le_bytes());
        out.extend(w.to_le_bytes());
        out.extend(data);
        out.push(5);
    }

    fn sample() -> Vec<u8> {
        let mut o = vec![];
        root(&mut o, "SaveGame, Assembly-CSharp", 0);
        named_str(&mut o, "_playerName", "Player");
        named_int(&mut o, "_currency", 83685);
        named_float(&mut o, "_realPlayedTime", 21124.359);
        named_bool(&mut o, "flag", true);
        // a list of two ints: node with one unnamed array
        o.push(1);
        s16(&mut o, "_list");
        o.push(0x2F);
        o.extend(1i32.to_le_bytes());
        s16(&mut o, "System.Collections.Generic.List`1[[System.Int32, mscorlib]], mscorlib");
        o.extend(1i32.to_le_bytes());
        o.push(6);
        o.extend(2i64.to_le_bytes());
        for v in [7i32, 9] {
            o.push(24);
            o.extend(v.to_le_bytes());
        }
        o.push(7);
        o.push(5);
        named_prim_array(&mut o, "_res", "System.Int32[], mscorlib", 2, 2, 4, &[5, 0, 0, 0, 6, 0, 0, 0]);
        // a back reference
        o.push(9);
        s16(&mut o, "_again");
        o.extend(1i32.to_le_bytes());
        o.push(5);
        o
    }

    #[test]
    fn reads_values_and_round_trips() {
        let raw = sample();
        assert!(looks(&raw));
        let doc = parse(&raw).unwrap();
        assert_eq!(doc.kind_name, "Spiritfarer save");
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view.pointer("/_currency").unwrap(), 83685);
        assert_eq!(doc.view.pointer("/_playerName").unwrap(), "Player");
        assert_eq!(doc.view.pointer("/_list/1").unwrap(), 9);
        assert_eq!(doc.view.pointer("/_res/1").unwrap(), 6);
        assert!(doc.view.pointer("/_again").unwrap().as_str().unwrap().contains("#1"));
        assert!(!doc.editable.contains_key("/_again"));
    }

    #[test]
    fn edits_are_patched_in_place() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        doc.set("/_currency", Value::from(999999)).unwrap();
        doc.set("/_playerName", Value::from("A longer name")).unwrap();
        doc.set("/_res/0", Value::from(77)).unwrap();
        doc.set("/_list/0", Value::from(-3)).unwrap();
        doc.set("/flag", Value::Bool(false)).unwrap();
        doc.set("/_realPlayedTime", Value::from(1.5)).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/_currency").unwrap(), 999999);
        assert_eq!(again.view.pointer("/_playerName").unwrap(), "A longer name");
        assert_eq!(again.view.pointer("/_res/0").unwrap(), 77);
        assert_eq!(again.view.pointer("/_res/1").unwrap(), 6);
        assert_eq!(again.view.pointer("/_list/0").unwrap(), -3);
        assert_eq!(again.view.pointer("/flag").unwrap(), false);
        assert_eq!(again.view.pointer("/_realPlayedTime").unwrap().as_f64(), Some(1.5));
        assert!(doc.set("/_currency", Value::from(i64::MAX)).is_err());
        assert!(doc.set("/_currency", Value::from("many")).is_err());
        assert!(doc.set("/_res/1", Value::from(0.5)).is_err());
    }

    #[test]
    fn dictionaries_and_several_roots_show_by_name() {
        let mut d = vec![2, 0x2F, 0, 0, 0, 0];
        s16(&mut d, "System.Collections.Generic.Dictionary`2[[System.String, mscorlib],[System.Int32, mscorlib]], mscorlib");
        d.extend(0i32.to_le_bytes());
        d.push(6);
        d.extend(2i64.to_le_bytes());
        for (k, v) in [("Gold", 5), ("Wood", 7)] {
            d.extend([4, 0x2E]);
            named_str(&mut d, "$k", k);
            named_int(&mut d, "$v", v);
            d.push(5);
        }
        d.extend([7, 5]);
        let mut doc = parse(&d).unwrap();
        assert_eq!(*doc.view, serde_json::json!({"Gold": 5, "Wood": 7}));
        doc.set("/Wood", Value::from(70)).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);

        // Two values written one after the other, each with a name.
        let mut d = vec![];
        for (i, name) in ["first", "second"].iter().enumerate() {
            d.push(3);
            s16(&mut d, name);
            d.push(0x2F);
            d.extend((i as i32).to_le_bytes());
            s16(&mut d, "Game.Part, Assembly-CSharp");
            named_int(&mut d, "value", i as i32);
            d.push(5);
        }
        assert_eq!(*parse(&d).unwrap().view, serde_json::json!({"first": {"value": 0}, "second": {"value": 1}}));
    }

    #[test]
    fn peglin_unlocks_grow_and_shrink() {
        let mut d = vec![2, 0x2F, 0, 0, 0, 0];
        s16(&mut d, "System.Collections.Generic.Dictionary`2[[System.String, mscorlib],[ToolBox.Serialization.ISerializable, Assembly-CSharp]], mscorlib");
        d.extend(0i32.to_le_bytes());
        named_int(&mut d, "comparer", 0);
        d.push(6);
        d.extend(1i64.to_le_bytes());
        d.extend([4, 0x2E]);
        named_str(&mut d, "$k", "PersistentPlayerSaveData");
        d.push(1);
        s16(&mut d, "$v");
        d.push(0x2E);
        d.extend(1i32.to_le_bytes());
        d.push(1);
        s16(&mut d, "Value");
        d.push(0x2E);
        d.extend(2i32.to_le_bytes());
        named_prim_array(&mut d, "_cruciballLevels", "System.Int32[], mscorlib", 1, 3, 4, &[1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF]);
        d.push(1);
        s16(&mut d, "_unlockedOrbs");
        d.push(0x2F);
        d.extend(2i32.to_le_bytes());
        s16(&mut d, "System.String[], mscorlib");
        d.extend(4i32.to_le_bytes());
        d.push(6);
        d.extend(1i64.to_le_bytes());
        d.push(40);
        s16(&mut d, "stone");
        d.extend([7, 5]);
        named_prim_array(&mut d, "_unlockedRelics", "System.Int32[], mscorlib", 3, 5, 4, &[97, 0, 0, 0]);
        named_int(&mut d, "after", 7);
        d.extend([5, 5, 5, 7, 5]);

        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Peglin save");
        assert_eq!(doc.to_bytes().unwrap(), d);
        let (orbs, relics) = (format!("{PEGLIN_DATA}/_unlockedOrbs"), format!("{PEGLIN_DATA}/_unlockedRelics"));
        for (o, r) in [(serde_json::json!(["stone", "egg"]), serde_json::json!([97, 1, 3])), (serde_json::json!([]), serde_json::json!([]))] {
            doc.set(&orbs, o).unwrap();
            doc.set(&relics, r).unwrap();
            let back = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(back.view, doc.view);
            assert!(doc.agrees_with(&back));
        }
        // Back to what the file held.
        doc.set(&orbs, serde_json::json!(["stone"])).unwrap();
        doc.set(&relics, serde_json::json!([97])).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set(&relics, serde_json::json!(["egg"])).is_err());
        assert!(doc.set(&format!("{PEGLIN_DATA}/_cruciballLevels/0"), Value::from(21)).is_err());
    }

    #[test]
    fn other_data_is_not_taken() {
        assert!(!looks(b"{\"a\": 1}"));
        let mut raw = sample();
        raw.truncate(raw.len() - 3);
        assert!(parse(&raw).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
