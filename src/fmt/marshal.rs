//! Ruby Marshal 4.8 — RPG Maker XP (`.rxdata`), VX (`.rvdata`) and VX Ace (`.rvdata2`)
//! saves, which are several Marshal dumps written one after another.
//!
//! Like the Ren'Py reader this patches in place: each editable scalar keeps the byte
//! range of its token, and saving rewrites only those tokens. Ruby's object table
//! (used by `@` back-references) is never disturbed because a token is only ever
//! replaced by a token of the same kind (a Bignum stays a Bignum, etc.).

use super::{essentials, essentials_classic as classic};
use super::marshal_graph::Graph;
use crate::tree::{child, int_in, num, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Bool,
    Fixnum,
    Bignum,
    Float,
    Str,
    /// A nil offered as on/off (it can become true or false, or go back to nil).
    NilBool,
    /// A nil in a list of variables: it can become a whole number, or go back to nil.
    NilNum,
    /// A hash of whole numbers (what the party carries), as one value: entries can be added.
    IntMap,
    /// A list of whole numbers (skills learned, party members), as one value.
    IntList,
    /// A nil, a symbol or a whole list that can become something else: written through
    /// `marshal_graph`, because the numbers of the objects and symbols after it can move.
    Tree,
}

impl Kind {
    /// A list of whole numbers, written as one value.
    fn is_list(&self) -> bool {
        matches!(self, Kind::IntMap | Kind::IntList)
    }
}

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    kind: Kind,
}

struct P<'a> {
    d: &'a [u8],
    pos: usize,
    syms: Vec<String>,
    leaves: Vec<Leaf>,
    /// How many objects were read so far, and the classes among them, for the links to them.
    objects: i64,
    classes: HashMap<i64, String>,
    editable: HashMap<String, usize>,
    /// Inside a Game_Variables or Game_Switches object.
    slots: Slots,
}

/// Whose `@data` list is being read: an entry the game never wrote is nil there.
#[derive(Clone, Copy, PartialEq)]
enum Slots {
    None,
    Variables,
    Switches,
}

/// Whole numbers the 32-bit Ruby of these games keeps as plain numbers; a bigger one would come
/// back as something else.
const FIX_MIN: i128 = -(1 << 30);
const FIX_MAX: i128 = (1 << 30) - 1;

/// The hashes and lists of whole numbers offered as one value.
const INT_MAPS: [&str; 3] = ["@items", "@weapons", "@armors"];
const INT_LISTS: [&str; 2] = ["@skills", "@actors"];

fn last_key(ptr: Option<&str>) -> &str {
    ptr.and_then(|p| p.rsplit('/').next()).unwrap_or("")
}

pub(super) fn w_long(x: i64) -> Vec<u8> {
    if x == 0 {
        return vec![0];
    }
    if 0 < x && x < 123 {
        return vec![(x + 5) as u8];
    }
    if -124 < x && x < 0 {
        return vec![((x - 5) & 0xff) as u8];
    }
    let mut buf = vec![0u8];
    let mut v = x;
    for i in 1..=8 {
        buf.push((v & 0xff) as u8);
        v >>= 8;
        if v == 0 {
            buf[0] = i as u8;
            break;
        }
        if v == -1 {
            buf[0] = (-(i as i8)) as u8;
            break;
        }
    }
    buf
}

/// Reads a Marshal integer: (its value, the bytes it takes).
pub(super) fn r_long(d: &[u8]) -> Result<(i64, usize), String> {
    let c = *d.first().ok_or(problem!(CutOff, "unexpected end of data"))? as i8;
    Ok(match c {
        0 => (0, 1),
        5..=127 => (c as i64 - 5, 1),
        -128..=-5 => (c as i64 + 5, 1),
        _ => {
            let n = c.unsigned_abs() as usize;
            let b = d.get(1..1 + n).ok_or(problem!(CutOff, "unexpected end of data"))?;
            let mut x: i64 = if c > 0 { 0 } else { -1 };
            for (i, &b) in b.iter().enumerate() {
                x &= !(0xff << (8 * i));
                x |= (b as i64) << (8 * i);
            }
            (x, 1 + n)
        }
    })
}

/// A big number's sign and digits, as they follow the `l` tag and the length.
pub(super) fn big_number(n: i64) -> Vec<u8> {
    let mut mag = n.unsigned_abs().to_le_bytes().to_vec();
    while mag.len() > 2 && mag[mag.len() - 1] == 0 && mag[mag.len() - 2] == 0 {
        mag.truncate(mag.len() - 2);
    }
    let mut out = vec![if n < 0 { b'-' } else { b'+' }];
    out.extend(mag);
    out
}

impl P<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.d.get(self.pos).ok_or(problem!(CutOff, "unexpected end of data"))?;
        self.pos += 1;
        Ok(b)
    }
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.d.len()).ok_or(problem!(CutOff, "unexpected end of data"))?;
        let s = &self.d[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn long(&mut self) -> Result<i64, String> {
        let (n, used) = r_long(&self.d[self.pos.min(self.d.len())..])?;
        self.pos += used;
        Ok(n)
    }
    fn count(&mut self) -> Result<usize, String> {
        let n = self.long()?;
        if n < 0 || n as usize > self.d.len() {
            return Err(problem!(Damaged, "bad length").into());
        }
        Ok(n as usize)
    }
    fn bytes(&mut self) -> Result<Vec<u8>, String> {
        let n = self.count()?;
        Ok(self.take(n)?.to_vec())
    }
    fn symbol(&mut self, depth: usize) -> Result<String, String> {
        if depth > 400 {
            return Err(problem!(Layout, "nested too deep").into());
        }
        match self.byte()? {
            b':' => {
                let s = String::from_utf8_lossy(&self.bytes()?).into_owned();
                self.syms.push(s.clone());
                Ok(s)
            }
            b';' => {
                let i = self.count()?;
                self.syms.get(i).cloned().ok_or_else(|| problem!(Damaged, "bad symbol link").into())
            }
            // Symbols with an encoding ivar: I : name, count, (sym, value)…
            b'I' => {
                let s = self.symbol(depth + 1)?;
                let n = self.count()?;
                for _ in 0..n {
                    self.symbol(depth + 1)?;
                    self.value(None, depth + 1)?;
                }
                Ok(s)
            }
            t => Err(problem!(Layout, fmt "expected a symbol, found 0x{t:02X}")),
        }
    }
    fn leaf(&mut self, ptr: Option<&str>, start: usize, kind: Kind, v: Value) -> Value {
        if let Some(p) = ptr {
            self.editable.insert(p.to_string(), self.leaves.len());
            self.leaves.push(Leaf { start, end: self.pos, kind });
        }
        v
    }
    fn key_text(v: &Value) -> String {
        match v {
            Value::String(s) => s.strip_prefix(':').unwrap_or(s).to_string(),
            Value::Null => "nil".into(),
            other => other.to_string(),
        }
    }
    /// Parse one value. `ptr` = where it goes in the view (None: parse but don't expose).
    fn value(&mut self, ptr: Option<&str>, depth: usize) -> Result<Value, String> {
        let start = self.pos;
        let v = self.value_in(ptr, depth)?;
        if let Some(p) = ptr.filter(|p| essentials::whole_value(p) || classic::is_name(p)) {
            match self.editable.get(p) {
                Some(&i) => self.leaves[i].kind = Kind::Tree,
                None => {
                    self.leaf(ptr, start, Kind::Tree, Value::Null);
                }
            }
        }
        Ok(v)
    }
    fn value_in(&mut self, ptr: Option<&str>, depth: usize) -> Result<Value, String> {
        if depth > 400 {
            return Err(problem!(Layout, "nested too deep").into());
        }
        let start = self.pos;
        let sub = |key: &str| ptr.map(|p| child(p, key));
        let tag = self.byte()?;
        // Everything but these is an object, which a later link names by its place in the file.
        let object = self.objects;
        if !matches!(tag, b'0' | b'T' | b'F' | b'i' | b':' | b';' | b'I' | b'e' | b'C' | b'@') {
            self.objects += 1;
        }
        Ok(match tag {
            b'0' => match ptr {
                // Entry 0 is never used.
                Some(p) if self.slots != Slots::None && !p.ends_with("/0") && p.rsplit('/').nth(1) == Some("@data") => {
                    let kind = if self.slots == Slots::Variables { Kind::NilNum } else { Kind::NilBool };
                    self.leaf(ptr, start, kind, Value::Null)
                }
                _ => Value::Null,
            },
            b'T' => self.leaf(ptr, start, Kind::Bool, Value::Bool(true)),
            b'F' => self.leaf(ptr, start, Kind::Bool, Value::Bool(false)),
            b'i' => {
                let n = self.long()?;
                self.leaf(ptr, start, Kind::Fixnum, Value::from(n))
            }
            b'l' => {
                let sign = self.byte()?;
                let shorts = self.count()?;
                let mag = self.take(shorts.saturating_mul(2))?.to_vec();
                let mut x: i128 = 0;
                if mag.len() <= 15 {
                    for (i, b) in mag.iter().enumerate() {
                        x |= (*b as i128) << (8 * i);
                    }
                    if sign == b'-' {
                        x = -x;
                    }
                }
                match i64::try_from(x).ok().filter(|_| mag.len() <= 15) {
                    Some(v) => self.leaf(ptr, start, Kind::Bignum, Value::from(v)),
                    None => Value::String("<very large integer>".into()),
                }
            }
            b'f' => {
                let s = String::from_utf8_lossy(&self.bytes()?).into_owned();
                match s.parse::<f64>() {
                    Ok(f) if f.is_finite() => self.leaf(ptr, start, Kind::Float, num(f)),
                    _ => Value::String(s),
                }
            }
            b'"' => {
                let raw = self.bytes()?;
                match String::from_utf8(raw) {
                    Ok(s) => self.leaf(ptr, start, Kind::Str, Value::String(s)),
                    Err(e) => Value::String(format!("<{} bytes of binary data>", e.as_bytes().len())),
                }
            }
            b':' | b';' => {
                self.pos -= 1;
                Value::String(format!(":{}", self.symbol(depth)?))
            }
            b'I' => {
                // Value with instance variables (usually a String + its encoding).
                let v = self.value(ptr, depth + 1)?;
                let n = self.count()?;
                for _ in 0..n {
                    self.symbol(depth)?;
                    self.value(None, depth + 1)?;
                }
                v
            }
            b'[' => {
                let n = self.count()?;
                let mut out = Vec::with_capacity(n.min(4096));
                // An empty party may be of characters rather than numbers (XP).
                let mut whole = INT_LISTS.contains(&last_key(ptr)) && (n > 0 || last_key(ptr) != "@actors");
                for i in 0..n {
                    whole &= self.d.get(self.pos) == Some(&b'i');
                    out.push(self.value(ptr.map(|p| format!("{p}/{i}")).as_deref(), depth + 1)?);
                }
                let v = Value::Array(out);
                if whole {
                    self.leaf(ptr, start, Kind::IntList, v)
                } else {
                    v
                }
            }
            t @ (b'{' | b'}') => {
                let n = self.count()?;
                let mut m = Map::new();
                let mut whole = t == b'{' && INT_MAPS.contains(&last_key(ptr));
                for _ in 0..n {
                    whole &= self.d.get(self.pos) == Some(&b'i');
                    let k = Self::key_text(&self.value(None, depth + 1)?);
                    whole &= self.d.get(self.pos) == Some(&b'i') && !m.contains_key(&k);
                    let key = unique_key(&m, &k);
                    let v = self.value(sub(&key).as_deref(), depth + 1)?;
                    m.insert(key, v);
                }
                if t == b'}' {
                    self.value(None, depth + 1)?; // default value
                }
                let v = Value::Object(m);
                if whole {
                    self.leaf(ptr, start, Kind::IntMap, v)
                } else {
                    v
                }
            }
            t @ (b'o' | b'S') => {
                let class = self.symbol(depth)?;
                let n = self.count()?;
                let mut m = Map::new();
                let outer = self.slots;
                self.slots = match class.as_str() {
                    "Game_Variables" => Slots::Variables,
                    "Game_Switches" => Slots::Switches,
                    _ => Slots::None,
                };
                m.insert("__class__".into(), Value::String(class));
                for _ in 0..n {
                    let k = self.symbol(depth)?;
                    let key = unique_key(&m, if t == b'o' { &k } else { k.as_str() });
                    let v = self.value(sub(&key).as_deref(), depth + 1)?;
                    m.insert(key, v);
                }
                self.slots = outer;
                Value::Object(m)
            }
            b'u' => {
                let class = self.symbol(depth)?;
                let data = self.bytes()?;
                Value::String(format!("<{class}: {} bytes>", data.len()))
            }
            b'U' => {
                let class = self.symbol(depth)?;
                let mut m = Map::new();
                m.insert("__class__".into(), Value::String(class));
                let v = self.value(sub("data").as_deref(), depth + 1)?;
                m.insert("data".into(), v);
                Value::Object(m)
            }
            b'e' | b'C' => {
                self.symbol(depth)?;
                self.value(ptr, depth + 1)?
            }
            b'c' | b'm' | b'M' => {
                let class = format!("<class {}>", String::from_utf8_lossy(&self.bytes()?));
                self.classes.insert(object, class.clone());
                Value::String(class)
            }
            b'/' => {
                let src = self.bytes()?;
                self.byte()?;
                Value::String(format!("/{}/", String::from_utf8_lossy(&src)))
            }
            b'd' => {
                let class = self.symbol(depth)?;
                self.value(None, depth + 1)?;
                Value::String(format!("<{class} data>"))
            }
            b'@' => {
                let i = self.long()?;
                Value::String(self.classes.get(&i).cloned().unwrap_or_else(|| format!("<same object as #{i}>")))
            }
            t => return Err(problem!(Layout, fmt "unknown Marshal type 0x{t:02X} at byte {start}")),
        })
    }
}

#[derive(Clone, Debug)]
struct MarshalBackend {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    ess: Option<Arc<essentials::Info>>,
    classic: Option<Arc<classic::Info>>,
}

fn encode(kind: Kind, v: &Value) -> Result<Vec<u8>, String> {
    Ok(match kind {
        Kind::Bool => vec![if v.as_bool().ok_or(problem!(OnOff))? { b'T' } else { b'F' }],
        Kind::Fixnum => {
            let n = int_in(v, FIX_MIN, FIX_MAX, "This number")? as i64;
            [vec![b'i'], w_long(n)].concat()
        }
        Kind::NilBool | Kind::NilNum if v.is_null() => vec![b'0'],
        Kind::NilBool => return encode(Kind::Bool, v),
        Kind::NilNum => return encode(Kind::Fixnum, v),
        Kind::IntMap => {
            let m = v.as_object().ok_or(problem!(Kind, "must be a list"))?;
            let mut out = vec![b'{'];
            out.extend(w_long(m.len() as i64));
            for (k, n) in m {
                let k = k.parse::<i64>().map_err(|_| "an id: this must be a whole number")?;
                out.extend(encode(Kind::Fixnum, &Value::from(k))?);
                out.extend(encode(Kind::Fixnum, n)?);
            }
            out
        }
        Kind::IntList => {
            let a = v.as_array().ok_or(problem!(Kind, "must be a list"))?;
            let mut out = vec![b'['];
            out.extend(w_long(a.len() as i64));
            for n in a {
                out.extend(encode(Kind::Fixnum, n)?);
            }
            out
        }
        Kind::Bignum => {
            let n = int_in(v, i64::MIN as i128, i64::MAX as i128, "This number")? as i64;
            let b = big_number(n);
            [vec![b'l', b[0]], w_long((b.len() as i64 - 1) / 2), b[1..].to_vec()].concat()
        }
        Kind::Float => {
            let f = v.as_f64().ok_or(problem!(Number))?;
            if !f.is_finite() {
                return Err(problem!(Number).into());
            }
            let s = format!("{f}");
            [vec![b'f'], w_long(s.len() as i64), s.into_bytes()].concat()
        }
        Kind::Str => {
            let s = v.as_str().ok_or(problem!(Text))?;
            [vec![b'"'], w_long(s.len() as i64), s.as_bytes().to_vec()].concat()
        }
        Kind::Tree => return Err("can't be patched in place".into()),
    })
}

impl Backend for MarshalBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        // A list written as one value already holds what changed inside it.
        let whole: Vec<(usize, usize)> = changes.iter().map(|(id, _)| &self.leaves[*id]).filter(|l| l.kind.is_list()).map(|l| (l.start, l.end)).collect();
        let inside = |l: &Leaf| whole.iter().any(|&(a, b)| l.start > a && l.end <= b);
        let rebuild = changes.iter().any(|(id, _)| matches!(self.leaves[*id].kind, Kind::Tree));
        let mut p = Patches::default();
        let mut later = vec![];
        for (id, v) in changes {
            let l = &self.leaves[*id];
            if inside(l) {
                continue;
            }
            if rebuild && !l.kind.is_list() && !matches!(l.kind, Kind::NilBool | Kind::NilNum) {
                later.push((*id, v));
            } else {
                p.add(l.start, l.end, encode(l.kind, v)?);
            }
        }
        let raw = p.apply(&self.raw)?;
        if rebuild {
            return self.rebuild(&raw, &later);
        }
        Ok(raw)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let kind = self.leaves[leaf].kind;
        if !matches!(kind, Kind::Tree) {
            encode(kind, v)?;
        }
        match (&self.ess, &self.classic) {
            (Some(e), _) => e.check(leaf, v),
            (_, Some(c)) => c.check(leaf, v),
            _ => Ok(()),
        }
    }

    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.check(leaf, v)?;
        self.ess.as_ref().map_or(Ok(()), |e| e.check_with(leaf, v, view))
    }

    fn attachment(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        match (&self.ess, &self.classic) {
            (Some(e), _) => Some(e.clone()),
            (_, Some(c)) => Some(c.clone()),
            _ => None,
        }
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        match (&self.ess, &self.classic) {
            (Some(e), _) => e.derived(leaf, view),
            (_, Some(c)) => c.derived(leaf, view),
            _ => vec![],
        }
    }

    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        self.ess.as_ref()?.choices(leaf, view)
    }

    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.leaves[leaf].kind, Kind::Tree) || self.leaves[leaf].kind.is_list()
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        let changed = |f: fn(&Kind) -> bool| changes.iter().any(|(l, _)| f(&self.leaves[*l].kind));
        (changed(Kind::is_list) && !changed(|k| matches!(k, Kind::Tree))).then(|| view == other)
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

impl MarshalBackend {
    /// Applies the changes to the objects of `raw`, which already has the ones that are only
    /// patched, and writes them all out again.
    fn rebuild(&self, raw: &[u8], changes: &[(usize, &Value)]) -> Result<Vec<u8>, String> {
        let first = read(&self.raw)?;
        let was = read(raw)?;
        let at: HashMap<usize, &str> = first.editable.iter().map(|(p, &i)| (i, p.as_str())).collect();
        let mut g = Graph::parse(raw)?;
        // Outer values first: a list that got shorter no longer has some of the inner ones, and
        // what is left of them was already changed with the list.
        let mut todo: Vec<(&str, &Value)> = changes.iter().filter_map(|&(id, v)| Some((*at.get(&id)?, v))).collect();
        todo.sort_by_key(|(p, _)| p.len());
        let mut done: Vec<&str> = vec![];
        for &(p, v) in &todo {
            if done.iter().any(|d| p.strip_prefix(d).is_some_and(|r| r.starts_with('/'))) {
                continue;
            }
            let old = was.view.pointer(p).ok_or(problem!(Missing, "a changed value is missing from the save"))?;
            g.set(p, old, v)?;
            if essentials::whole_value(p) {
                done.push(p);
            }
        }
        let out = g.write()?;
        let again = read(&out)?;
        for (p, v) in todo {
            if again.view.pointer(p) != Some(v) {
                return Err(problem!(Reread, fmt "{p} doesn't read back as it was set"));
            }
        }
        Ok(out)
    }
}

struct Read {
    view: Value,
    editable: HashMap<String, usize>,
    leaves: Vec<Leaf>,
}

fn read(d: &[u8]) -> Result<Read, String> {
    let mut p = P { d, pos: 0, syms: vec![], leaves: vec![], objects: 0, classes: HashMap::new(), editable: HashMap::new(), slots: Slots::None };
    let mut parts = Vec::new();
    while p.pos < d.len() {
        if p.take(2)? != [4, 8] {
            return Err(problem!(OtherFile, "not Ruby Marshal 4.8").into());
        }
        p.syms.clear();
        p.objects = 0;
        p.classes.clear();
        let ptr = format!("/Part {}", parts.len() + 1);
        parts.push(p.value(Some(&ptr), 0)?);
    }
    if parts.is_empty() {
        return Err("empty".into());
    }
    let mut root = Map::new();
    for (i, v) in parts.into_iter().enumerate() {
        root.insert(format!("Part {}", i + 1), v);
    }
    Ok(Read { view: Value::Object(root), editable: p.editable, leaves: p.leaves })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Read { mut view, mut editable, mut leaves } = read(d)?;
    let fan_game = essentials::looks(&view);
    let parts = classic::parts(&view).filter(|_| !fan_game);
    // Whole values are only offered where the save, taken apart and put back, is the same file.
    let graph = if fan_game || parts.is_some() { Graph::parse(d).ok().filter(|g| g.write().is_ok_and(|b| b == d)) } else { None };
    if graph.is_none() {
        editable.retain(|p, i| {
            let l = &mut leaves[*i];
            if matches!(l.kind, Kind::Tree) && classic::is_name(p) && d[l.start] == b'"' {
                l.kind = Kind::Str;
            }
            !matches!(l.kind, Kind::Tree)
        });
    }
    if let (Some(g), Some(_)) = (&graph, &parts) {
        // Pokémon with the name of their species share one text in these saves.
        for p in editable.keys().filter(|p| classic::is_name(p)) {
            if let (Some(v), Some(name)) = (view.pointer_mut(p), g.text(p)) {
                *v = Value::from(name);
            }
        }
    }
    let ess = fan_game.then(|| Arc::new(essentials::Info::build(&view, &mut editable)));
    let classic = parts.map(|at| Arc::new(classic::Info::build(&view, &at, &editable)));
    let kind = match (&ess, &classic) {
        (Some(_), _) => essentials::KIND,
        (_, Some(_)) => classic::KIND,
        _ => "RPG Maker XP/VX/Ace (Ruby Marshal)",
    };
    let backend = MarshalBackend { raw: d.to_vec(), leaves, ess, classic };
    Ok(TreeDoc::new(view, editable, kind, Box::new(backend)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fmt::pif;

    fn s(x: &str) -> Vec<u8> {
        // Ruby: I"..." with E: true (UTF-8 marker)
        [b"I\"".to_vec(), w_long(x.len() as i64), x.as_bytes().to_vec(), b"\x06:\x06ET".to_vec()].concat()
    }

    /// Hand-built VX Ace style save: header hash, then contents with a Game_Party object.
    fn sample() -> Vec<u8> {
        let mut v = vec![4, 8];
        // { :playtime => 3600 }
        v.extend(b"{\x06:\x0dplaytime");
        v.extend([b'i']);
        v.extend(w_long(3600));
        v.extend([4, 8]);
        // { :party => #<Game_Party @gold=1500, @name="Ash", @steps=bignum, @rate=1.5, @flag=true>, :vars => [nil, 7, -300] }
        v.extend(b"{\x07:\x0aparty");
        v.extend(b"o:\x0fGame_Party\x0a");
        v.extend(b":\x0a@gold");
        v.extend([b'i']);
        v.extend(w_long(1500));
        v.extend(b":\x0a@name");
        v.extend(s("Ash"));
        v.extend(b":\x0b@steps");
        v.extend(encode(Kind::Bignum, &Value::from(5_000_000_000_i64)).unwrap());
        v.extend(b":\x0a@rate");
        v.extend(encode(Kind::Float, &Value::from(1.5)).unwrap());
        v.extend(b":\x0a@flag");
        v.extend(b"T");
        v.extend(b":\x09vars");
        v.extend(b"[\x080");
        v.extend([b'i']);
        v.extend(w_long(7));
        v.extend([b'i']);
        v.extend(w_long(-300));
        v
    }

    #[test]
    fn long_encoding_round_trips() {
        for x in [0, 1, 122, 123, -1, -123, -124, 255, 256, -256, 65535, -65536, 1 << 20, i32::MAX as i64, i32::MIN as i64] {
            let b = w_long(x);
            let mut p = P { d: &b, pos: 0, syms: vec![], leaves: vec![], objects: 0, classes: HashMap::new(), editable: HashMap::new(), slots: Slots::None };
            assert_eq!(p.long().unwrap(), x, "value {x}");
            assert_eq!(p.pos, b.len());
        }
    }

    #[test]
    fn edit_vx_ace_style_save() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view.pointer("/Part 1/playtime").unwrap(), 3600);
        assert_eq!(doc.view.pointer("/Part 2/party/@gold").unwrap(), 1500);
        assert_eq!(doc.view.pointer("/Part 2/party/@name").unwrap(), "Ash");
        assert_eq!(doc.view.pointer("/Part 2/party/@steps").unwrap(), 5_000_000_000_i64);
        doc.set("/Part 2/party/@gold", Value::from(999_999)).unwrap();
        doc.set("/Part 2/party/@name", Value::from("Misty Waterflower")).unwrap();
        doc.set("/Part 2/party/@steps", Value::from(42)).unwrap();
        doc.set("/Part 2/party/@rate", Value::from(2.25)).unwrap();
        doc.set("/Part 2/party/@flag", Value::Bool(false)).unwrap();
        doc.set("/Part 2/vars/2", Value::from(1)).unwrap();
        assert!(doc.set("/Part 2/vars/1", Value::from(1_i64 << 40)).is_err(), "fixnum range enforced");
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Part 2/party/@gold").unwrap(), 999_999);
        assert_eq!(again.view.pointer("/Part 2/party/@name").unwrap(), "Misty Waterflower");
        assert_eq!(again.view.pointer("/Part 2/party/@steps").unwrap(), 42);
        assert_eq!(again.view.pointer("/Part 2/party/@rate").unwrap().as_f64(), Some(2.25));
        assert_eq!(again.view.pointer("/Part 2/party/@flag").unwrap(), false);
        assert_eq!(again.view.pointer("/Part 2/vars/2").unwrap(), 1);
    }

    /// `v` as Ruby writes it: `["class", {..}]` is an object, `{..}` a hash of whole-number keys.
    fn dump(out: &mut Vec<u8>, syms: &mut Vec<String>, v: &Value) {
        let sym = |out: &mut Vec<u8>, syms: &mut Vec<String>, s: &str| match syms.iter().position(|x| x == s) {
            Some(i) => {
                out.push(b';');
                out.extend(w_long(i as i64));
            }
            None => {
                out.push(b':');
                out.extend(w_long(s.len() as i64));
                out.extend(s.as_bytes());
                syms.push(s.into());
            }
        };
        match v {
            Value::Null => out.push(b'0'),
            Value::Bool(b) => out.push(if *b { b'T' } else { b'F' }),
            Value::Number(n) => {
                out.push(b'i');
                out.extend(w_long(n.as_i64().unwrap()));
            }
            Value::String(s) => {
                out.push(b'"');
                out.extend(w_long(s.len() as i64));
                out.extend(s.as_bytes());
            }
            Value::Array(a) => match &a[..] {
                [Value::String(class), Value::Object(m)] => {
                    out.push(b'o');
                    sym(out, syms, class);
                    out.extend(w_long(m.len() as i64));
                    for (k, v) in m {
                        sym(out, syms, k);
                        dump(out, syms, v);
                    }
                }
                _ => {
                    out.push(b'[');
                    out.extend(w_long(a.len() as i64));
                    a.iter().for_each(|v| dump(out, syms, v));
                }
            },
            Value::Object(m) => {
                out.push(b'{');
                out.extend(w_long(m.len() as i64));
                for (k, v) in m {
                    out.push(b'i');
                    out.extend(w_long(k.parse().unwrap()));
                    dump(out, syms, v);
                }
            }
        }
    }

    /// A made-up RPG Maker XP save: the frame counter, variables, switches, characters and party.
    pub(crate) fn xp_sample() -> Vec<u8> {
        use serde_json::json;
        let actor = |id: i64, name: &str| json!(["Game_Actor", {"@actor_id": id, "@name": name, "@level": 2, "@exp": 30, "@exp_list": [0, 0, 25, 60, 0], "@hp": 50, "@sp": 20, "@class_id": 1, "@maxhp_plus": 0, "@skills": [1, 3], "@weapon_id": 1, "@armor1_id": 0, "@armor2_id": 0, "@armor3_id": 2, "@armor4_id": 0}]);
        let parts = [
            json!(72_000),
            json!(["Game_System", {"@save_count": 4}]),
            json!(["Game_Switches", {"@data": [null, true, null, false]}]),
            json!(["Game_Variables", {"@data": [null, 5, null, -7]}]),
            json!(["Game_Actors", {"@data": [null, actor(1, "Hero"), actor(2, "Friend")]}]),
            json!(["Game_Party", {"@gold": 100, "@steps": 12, "@actors": [actor(1, "Hero")], "@items": {"1": 3, "4": 1}, "@weapons": {}, "@armors": {"2": 1}}]),
        ];
        let mut out = vec![];
        for p in &parts {
            out.extend([4, 8]);
            dump(&mut out, &mut vec![], p);
        }
        out
    }

    /// A class is written out once and then linked to by its place among the objects before it.
    #[test]
    fn links_to_a_class_give_its_name() {
        // [1.5, "a", Kernel, link to the class, link to the text], after another dump.
        let d = b"\x04\x08[\x06c\x08Foo\x04\x08[\x0af\x081.5\"\x06ac\x0bKernel@\x08@\x07";
        let doc = parse(d).unwrap();
        assert_eq!(doc.view.pointer("/Part 2/3").unwrap(), "<class Kernel>");
        assert_eq!(doc.view.pointer("/Part 2/4").unwrap(), "<same object as #2>");
    }

    /// Lists change size, a variable the game never wrote takes a number, and only entry 0 stays closed.
    #[test]
    fn lists_and_empty_slots_can_be_written() {
        use serde_json::json;
        let raw = xp_sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert!(!doc.editable.contains_key("/Part 4/@data/0"));
        doc.set("/Part 4/@data/2", Value::from(9)).unwrap();
        doc.set("/Part 3/@data/2", Value::Bool(true)).unwrap();
        // One entry changed on its own, then the whole list: the list wins.
        doc.set("/Part 6/@items/1", Value::from(8)).unwrap();
        doc.set("/Part 6/@items", json!({"1": 9, "12": 2})).unwrap();
        doc.set("/Part 5/@data/2/@skills", json!([1, 2, 3])).unwrap();
        assert!(doc.set("/Part 6/@items", json!({"1": 1_i64 << 30})).is_err());
        assert!(doc.set("/Part 6/@items", json!({"x": 1})).is_err());
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
        assert!(doc.agrees_with(&again));
        assert_eq!(again.view.pointer("/Part 6/@items").unwrap(), &json!({"1": 9, "12": 2}));
    }

    /// Minimal Essentials v19 save: two party Pokémon sharing a nature symbol, a bag, a PC.
    /// A made-up Infinite Fusion save: a fusion and an unfused Pokémon in the party, one in a
    /// box, and a bag.
    /// A box of the PC with one Pokémon in it.
    fn in_box(mon: Value) -> Vec<Value> {
        let mut slots = vec![Value::Null; 30];
        slots[0] = mon;
        slots
    }

    pub(crate) fn infinite_fusion_sample() -> Vec<u8> {
        use serde_json::json;
        let mon = |species: &str, level: i64, item: Value| {
            let k = pif::mon(species).unwrap();
            let six = |n: i64| json!({"HP": n, "ATTACK": n, "DEFENSE": n, "SPECIAL_ATTACK": n, "SPECIAL_DEFENSE": n, "SPEED": n});
            let fused = pif::fused_ids(species).is_some();
            let half = if fused { json!(8) } else { Value::Null };
            let mut m = json!({
                "__class__": "Pokemon", "@species": species, "@form": 0, "@forced_form": null, "@exp": essentials::min_exp(k.rate, level), "@level": level,
                "@gender": 0, "@shiny": null, "@ability_index": 0, "@ability": format!(":{}", k.abilities[0].1), "@nature": ":SERIOUS", "@nature_for_stats": null,
                "@item": item, "@name": null, "@happiness": 70, "@poke_ball": ":POKEBALL", "@iv": six(10), "@ivMaxed": {}, "@ev": six(0),
                "@moves": [essentials::new_move(pif::move_of("TACKLE").unwrap()), essentials::new_move(pif::move_of("GROWL").unwrap())],
                "@personalID": 1234567, "@hp": 0, "@totalhp": 0, "@attack": 0, "@defense": 0, "@spatk": 0, "@spdef": 0, "@speed": 0, "@species_data": null,
                "@exp_when_fused_head": half, "@exp_when_fused_body": half, "@body_shiny": false, "@head_shiny": false
            });
            for (f, v) in essentials::stats_of(&m, level) {
                m[f] = json!(v);
            }
            m["@hp"] = m["@totalhp"].clone();
            m
        };
        let mut switches = vec![Value::Bool(false); 800];
        switches[0] = Value::Null;
        let save = json!({
            "player": {"__class__": "Player", "@name": "Player", "@id": 12345, "@party": [mon(":B25H6", 20, json!(":LEFTOVERS")), mon(":EEVEE", 12, Value::Null)],
                "@badges": [true, true, false, false, false, false, false, false], "@money": 5000, "@coins": 10, "@battle_points": 0, "@soot": 0},
            "switches": {"__class__": "Game_Switches", "@data": switches},
            "bag": {"__class__": "PokemonBag", "@pockets": [[], [[":DNASPLICERS", 3], [":REPEL", 5]], [[":POTION", 10]], [[":POKEBALL", 12]], [[":TM28", 1]], [], [], [], [[":BICYCLE", 1]]]},
            "storage_system": {"__class__": "PokemonStorage", "@boxes": [{"__class__": "PokemonBox", "@pokemon": in_box(mon(":MEWTWO", 70, Value::Null)), "@name": "Box 1", "@background": 0}]},
            "game_version": "6.4.5"
        });
        Graph::made_of(&save).write().unwrap()
    }

    #[test]
    fn an_infinite_fusion_save_takes_new_species_moves_and_items() {
        let raw = infinite_fusion_sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        let a = "/Part 1/player/@party/0";
        let get = |doc: &TreeDoc, f: &str| doc.view.pointer(&format!("{a}/{f}")).unwrap().clone();
        doc.set(&format!("{a}/@shiny"), Value::Bool(true)).unwrap();
        assert_eq!(get(&doc, "@head_shiny"), true, "a shiny fusion says which half is");
        doc.set(&format!("{a}/@species"), Value::from(":MAGNEMITE")).unwrap();
        assert_eq!(get(&doc, "@gender"), 2, "Magnemite has no gender");
        assert_eq!(get(&doc, "@level"), 20);
        assert_eq!(get(&doc, "@exp"), 8000);
        assert_eq!(get(&doc, "@ability"), ":MAGNETPULL");
        assert_eq!(get(&doc, "@head_shiny"), false);
        // (2 * 25 + 10) * 20 / 100 + 20 + 10
        assert_eq!(get(&doc, "@totalhp"), 42);
        doc.set(&format!("{a}/@ability"), Value::from(":STURDY")).unwrap();
        assert_eq!(get(&doc, "@ability_index"), 1);
        for bad in [":NOTAMON", ":B1H502", ":B0H1", "MEW"] {
            assert!(doc.set(&format!("{a}/@species"), Value::from(bad)).is_err(), "{bad}");
        }
        assert!(doc.set(&format!("{a}/@ability"), Value::from(":WONDERGUARD")).is_err());
        assert!(doc.set(&format!("{a}/@item"), Value::from(":BICYCLE")).is_err());
        doc.set(&format!("{a}/@item"), Value::Null).unwrap();
        doc.set(&format!("{a}/@name"), Value::from("Coil")).unwrap();
        assert!(doc.set(&format!("{a}/@name"), Value::from("seventeen letters")).is_err());

        let known = essentials::new_move(pif::move_of("THUNDERBOLT").unwrap());
        let mut moves = get(&doc, "@moves").as_array().unwrap().clone();
        moves.push(moves[0].clone());
        assert!(doc.set(&format!("{a}/@moves"), Value::Array(moves.clone())).is_err(), "each move once");
        moves[2] = known;
        moves.remove(0);
        doc.set(&format!("{a}/@moves"), Value::Array(moves.clone())).unwrap();
        assert!(doc.set(&format!("{a}/@moves"), Value::Array(vec![])).is_err());
        doc.set(&format!("{a}/@moves/0/@ppup"), Value::from(3)).unwrap();
        doc.set(&format!("{a}/@moves/0/@pp"), Value::from(64)).unwrap();
        assert!(doc.set(&format!("{a}/@moves/0/@pp"), Value::from(65)).is_err());
        doc.set(&format!("{a}/@moves/0/@ppup"), Value::from(0)).unwrap();
        assert_eq!(get(&doc, "@moves/0/@pp"), 40, "no more PP than the move has left");

        // A move added here has no place of its own in the save yet, so its list is set.
        let mut l = get(&doc, "@moves").as_array().unwrap().clone();
        l.push(serde_json::json!({"__class__": "Pokemon::Move", "@id": ":SURF", "@ppup": 1, "@pp": 40}));
        doc.set(&format!("{a}/@moves"), Value::Array(l)).unwrap();
        assert_eq!(get(&doc, "@moves/2/@pp"), 18, "15 PP and one PP Up");
        doc.set(&format!("{a}/@hp"), Value::from(0)).unwrap();
        doc.set(&format!("{a}/@level"), Value::from(50)).unwrap();
        assert_eq!(get(&doc, "@hp"), 0, "a fainted Pokémon stays so");

        let pocket = "/Part 1/bag/@pockets/2";
        doc.set(pocket, serde_json::json!([[":POTION", 10], [":RARECANDY", 99]])).unwrap();
        assert!(doc.set(pocket, serde_json::json!([[":BICYCLE", 1]])).is_err());
        assert!(doc.set(pocket, serde_json::json!([[":POTION", 1000]])).is_err());
        doc.set("/Part 1/storage_system/@boxes/0/@pokemon/0/@species", Value::from(":B150H25")).unwrap();

        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
    }

    /// A made-up save of an older Essentials game: one Pokémon in the party that is what the
    /// National Dex says, one that isn't, and one in a box.
    pub(crate) fn classic_sample() -> Vec<u8> {
        use serde_json::json;
        let mon = |species: i64, exp: i64, stats: [i64; 6]| {
            json!({
                "__class__": "PokeBattle_Pokemon", "@species": species, "@personalID": 1012, "@exp": exp, "@happiness": 70, "@name": "Mon", "@item": 0, "@eggsteps": 0,
                "@iv": [31, 31, 31, 31, 31, 31], "@ev": [6, 252, 0, 252, 0, 0],
                "@moves": [{"__class__": "PBMove", "@id": 274, "@pp": 20, "@ppup": 0}, {"__class__": "PBMove", "@id": 0, "@pp": 0, "@ppup": 0}],
                "@hp": stats[0], "@totalhp": stats[0], "@attack": stats[1], "@defense": stats[2], "@speed": stats[3], "@spatk": stats[4], "@spdef": stats[5]
            })
        };
        // Garchomp at level 100, nature 12 (Serious, no change).
        let real = mon(445, 1_250_000, [358, 359, 226, 303, 196, 206]);
        Graph::made_of(&json!({"__class__": "PokeBattle_Trainer", "@name": "Player", "@id": 12345, "@money": 3000, "@badges": [true, false, false, false, false, false, false, false],
            "@party": [real, mon(900, 5000, [40, 20, 20, 20, 20, 20])]}))
        .and(&json!({"__class__": "PokemonGlobalMetadata", "@coins": 5}))
        .and(&json!({"__class__": "PokemonBag", "@pockets": [[], [[217, 5]], [], [[4, 10]]]}))
        .and(&json!({"__class__": "PokemonStorage", "@boxes": [{"__class__": "PokemonBox", "@name": "Box 1", "@pokemon": in_box(real)}]}))
        .share("/Part 1/@party/0/@name", "/Part 1/@party/1/@name")
        .write()
        .unwrap()
    }

    #[test]
    fn an_older_fan_game_save_keeps_level_and_stats_in_step() {
        let raw = classic_sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.kind_name, classic::KIND);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        let info = doc.attachment().unwrap().downcast::<classic::Info>().unwrap();
        let a = "/Part 1/@party/0";
        let s = info.species(a, doc.view.pointer(a).unwrap()).unwrap();
        assert_eq!((s.name(), s.level(1_250_000)), ("Garchomp", 100));
        assert!(info.species("/Part 1/@party/1", &doc.view["Part 1"]["@party"][1]).is_none(), "its stats aren't that species'");
        let int = |doc: &TreeDoc, p: &str| doc.view.pointer(p).unwrap().as_i64().unwrap();
        doc.set(&format!("{a}/@exp"), Value::from(s.exp(50))).unwrap();
        // (2 * 108 + 31 + 6 / 4) * 50 / 100 + 50 + 10
        assert_eq!(int(&doc, &format!("{a}/@totalhp")), 184);
        assert_eq!(int(&doc, &format!("{a}/@hp")), 184);
        assert_eq!(s.level(int(&doc, &format!("{a}/@exp"))), 50);
        doc.set("/Part 1/@party/1/@iv/1", Value::from(3)).unwrap();
        assert_eq!(int(&doc, "/Part 1/@party/1/@attack"), 20);
        for (p, n) in [("/Part 1/@money", 1_000_000), ("/Part 3/@pockets/1/0/1", 100), ("/Part 1/@party/0/@iv/0", 32), ("/Part 1/@party/0/@ev/0", 253), ("/Part 1/@party/0/@moves/0/@ppup", 4)] {
            assert!(doc.set(p, Value::from(n)).is_err(), "{p}");
        }
        doc.set("/Part 1/@party/0/@name", Value::from("Chomper")).unwrap();
        assert!(doc.set("/Part 1/@party/0/@name", Value::from(5)).is_err());
        assert_eq!(doc.view["Part 1"]["@party"][1]["@name"], "Mon", "both used one text");
        // With another number it isn't that species any more, and nothing follows.
        doc.set("/Part 1/@party/0/@species", Value::from(1)).unwrap();
        assert!(info.species(a, doc.view.pointer(a).unwrap()).is_none());
        doc.set(&format!("{a}/@iv/0"), Value::from(30)).unwrap();
        assert_eq!(int(&doc, &format!("{a}/@totalhp")), 184);
        doc.set(&format!("{a}/@iv/0"), Value::from(31)).unwrap();
        doc.set("/Part 1/@party/0/@species", Value::from(445)).unwrap();
        doc.set("/Part 3/@pockets/1/0/1", Value::from(99)).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    pub(crate) fn essentials_sample() -> Vec<u8> {
        fn sym(v: &mut Vec<u8>, s: &str) {
            v.push(b':');
            v.extend(w_long(s.len() as i64));
            v.extend(s.as_bytes());
        }
        fn int(v: &mut Vec<u8>, n: i64) {
            v.push(b'i');
            v.extend(w_long(n));
        }
        // Symbol table as written: player(0) Player(1) @money(2) @party(3) Pokemon(4) @level(5)
        // @exp(6) @nature(7) SERIOUS(8) @shiny(9) @iv(10) HP(11) bag(12) …
        let mut v = vec![4, 8, b'{'];
        v.extend(w_long(3));
        sym(&mut v, "player");
        v.push(b'o');
        sym(&mut v, "Player");
        v.extend(w_long(2));
        sym(&mut v, "@money");
        int(&mut v, 500);
        sym(&mut v, "@party");
        v.push(b'[');
        v.extend(w_long(2));
        for (i, lv) in [(0, 5), (1, 10)] {
            v.push(b'o');
            if i == 0 {
                sym(&mut v, "Pokemon");
            } else {
                v.extend([b';', 4 + 5]);
            }
            v.extend(w_long(5));
            if i == 0 {
                sym(&mut v, "@level");
            } else {
                v.extend([b';', 5 + 5]);
            }
            int(&mut v, lv);
            if i == 0 {
                sym(&mut v, "@exp");
            } else {
                v.extend([b';', 6 + 5]);
            }
            int(&mut v, [125, 1100][i]);
            if i == 0 {
                sym(&mut v, "@nature");
                sym(&mut v, "SERIOUS");
            } else {
                v.extend([b';', 7 + 5, b';', 8 + 5]);
            }
            if i == 0 {
                sym(&mut v, "@shiny");
            } else {
                v.extend([b';', 9 + 5]);
            }
            v.push(b'0');
            if i == 0 {
                sym(&mut v, "@iv");
            } else {
                v.extend([b';', 10 + 5]);
            }
            v.push(b'{');
            v.extend(w_long(1));
            if i == 0 {
                sym(&mut v, "HP");
            } else {
                v.extend([b';', 11 + 5]);
            }
            int(&mut v, 20);
        }
        sym(&mut v, "bag");
        v.push(b'o');
        sym(&mut v, "PokemonBag");
        v.extend(w_long(1));
        sym(&mut v, "@pockets");
        v.extend(b"[\x00");
        sym(&mut v, "storage_system");
        v.push(b'o');
        sym(&mut v, "PokemonStorage");
        v.extend(w_long(1));
        sym(&mut v, "@boxes");
        v.extend(b"[\x00");
        v
    }

    #[test]
    fn essentials_nature_change_relinks_symbols() {
        let raw = essentials_sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.kind_name, essentials::KIND);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        let a = "/Part 1/player/@party/0";
        let b = "/Part 1/player/@party/1";
        assert_eq!(doc.view.pointer(&format!("{b}/@nature")).unwrap(), ":SERIOUS");
        assert!(doc.choices(&format!("{a}/@nature")).is_some_and(|c| c.len() == 25));
        assert!(doc.set(&format!("{a}/@nature"), Value::from(":SILLY")).is_err());
        assert!(doc.set(&format!("{a}/@iv/HP"), Value::from(32)).is_err(), "IVs stop at 31");
        // The first Pokémon defines :SERIOUS and the second links to it; change the first.
        doc.set(&format!("{a}/@nature"), Value::from(":ADAMANT")).unwrap();
        doc.set(&format!("{b}/@shiny"), Value::Bool(true)).unwrap();
        // 1,100 Exp. at level 10 is only Medium Fast, where level 12 starts at 1,728. The first
        // Pokémon's 125 Exp. at level 5 fits Medium Fast (6 starts at 216) and Fast (6 starts
        // at 172), so level 6 is 216 Exp. under either; level 30 (27,000 or 21,600 Exp.) can't
        // be both.
        assert!(doc.set(&format!("{a}/@level"), Value::from(30)).is_err());
        doc.set(&format!("{a}/@level"), Value::from(6)).unwrap();
        assert_eq!(doc.view.pointer(&format!("{a}/@exp")).unwrap(), 216);
        doc.set(&format!("{b}/@level"), Value::from(12)).unwrap();
        assert_eq!(doc.view.pointer(&format!("{b}/@exp")).unwrap(), 1728);
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer(&format!("{a}/@nature")).unwrap(), ":ADAMANT");
        assert_eq!(again.view.pointer(&format!("{b}/@nature")).unwrap(), ":SERIOUS");
        assert_eq!(again.view.pointer(&format!("{b}/@shiny")).unwrap(), true);
        assert_eq!(again.view.pointer(&format!("{a}/@shiny")).unwrap(), &Value::Null);
        assert_eq!(again.view.pointer(&format!("{b}/@level")).unwrap(), 12);
        assert_eq!(again.view.pointer(&format!("{b}/@exp")).unwrap(), 1728);
        assert_eq!(again.view.pointer(&format!("{b}/@iv/HP")).unwrap(), 20);
        assert_eq!(again.view.pointer("/Part 1/player/@money").unwrap(), 500);
        assert_eq!(again.view.pointer("/Part 1/storage_system/__class__").unwrap(), "PokemonStorage");
    }

    /// Runs over real saves: `SAVE_EDITOR_SCAN` names a file listing them.
    #[test]
    #[ignore]
    fn fan_game_files() {
        let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").unwrap()).unwrap();
        for path in list.lines().filter(|l| !l.is_empty()) {
            let raw = std::fs::read(path).unwrap();
            assert!(Graph::parse(&raw).unwrap().write().unwrap() == raw, "{path}: taken apart and put back");
            let mut doc = parse(&raw).unwrap();
            assert_eq!(doc.kind_name, essentials::KIND);
            let info = doc.attachment().unwrap().downcast::<essentials::Info>().unwrap();
            let mons: Vec<String> = doc.editable.keys().filter(|p| essentials::mon_field(p).is_some_and(|(_, f)| f == "@level")).map(|p| p.trim_end_matches("/@level").to_string()).collect();
            println!("{path}: {} Pokémon, {:?}", mons.len(), info.fusion);
            for m in &mons {
                let v = doc.view.pointer(m).unwrap();
                let Some(d) = v.get("@species_data").filter(|d| d.is_object()) else { continue };
                let k = pif::mon(v["@species"].as_str().unwrap()).unwrap();
                let base: Vec<i64> = ["HP", "ATTACK", "DEFENSE", "SPECIAL_ATTACK", "SPECIAL_DEFENSE", "SPEED"].iter().map(|s| d["@base_stats"][s].as_i64().unwrap()).collect();
                let abil: Vec<String> = d["@abilities"].as_array().unwrap().iter().chain(d["@hidden_abilities"].as_array().unwrap()).map(|a| a.as_str().unwrap()[1..].to_string()).collect();
                let ours: Vec<&str> = k.abilities.iter().map(|a| a.1).collect();
                if base != k.base || abil != ours || d["@growth_rate"] != format!(":{}", k.rate) || d["@type1"] != format!(":{}", k.types[0]) || d["@type2"] != format!(":{}", k.types[1]) {
                    println!("  {} differs: {base:?} {:?} {abil:?} {ours:?} {} {} {} {:?}", v["@species"], k.base, d["@growth_rate"], d["@type1"], d["@type2"], k.types);
                }
            }
            if info.fusion.is_none() {
                continue;
            }
            for (i, m) in mons.iter().enumerate() {
                let sp = [":B25H6", ":MEWTWO", ":B150H1", ":SHEDINJA", ":CHANSEY", ":B420H420"][i % 6];
                doc.set(&format!("{m}/@species"), Value::from(sp)).unwrap();
                doc.set(&format!("{m}/@level"), Value::from(20 + i as i64 % 80)).unwrap();
                doc.set(&format!("{m}/@item"), Value::from(":LEFTOVERS")).unwrap();
                doc.set(&format!("{m}/@name"), Value::from("P\u{e9}pin")).unwrap();
                let moves: Vec<Value> = ["SURF", "PSYCHIC", "THUNDERBOLT", "FLY"].iter().map(|x| essentials::new_move(pif::move_of(x).unwrap())).collect();
                doc.set(&format!("{m}/@moves"), Value::Array(moves)).unwrap();
                doc.set(&format!("{m}/@shiny"), Value::Bool(true)).unwrap();
            }
            for n in [1, 2, 3, 4, 5, 7] {
                let p = format!("/Part 1/bag/@pockets/{n}");
                let mut l = doc.view.pointer(&p).unwrap().as_array().unwrap().clone();
                for it in info.fusion.unwrap().items(n) {
                    let s = format!(":{}", it.sym);
                    if !l.iter().any(|e| e[0] == s) {
                        l.push(serde_json::json!([s, 7]));
                    }
                }
                doc.set(&p, Value::Array(l)).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            if let Ok(dir) = std::env::var("SAVE_EDITOR_OUT") {
                std::fs::write(format!("{dir}/{}", std::path::Path::new(path).file_name().unwrap().to_string_lossy()), &out).unwrap();
            }
            let again = parse(&out).unwrap();
            fn plain(v: &Value) -> Value {
                match v {
                    Value::String(s) if s.starts_with("<same object") => Value::from("(same)"),
                    Value::Array(a) => a.iter().map(plain).collect(),
                    Value::Object(m) => m.iter().enumerate().map(|(i, (k, v))| (if k.contains("<same object") { format!("(same {i})") } else { k.clone() }, plain(v))).collect(),
                    v => v.clone(),
                }
            }
            fn diff(p: &str, a: &Value, b: &Value, n: &mut usize) {
                match (a, b) {
                    (Value::Object(x), Value::Object(y)) => {
                        for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                            diff(&format!("{p}/{k}"), x.get(k).unwrap_or(&Value::from("(missing)")), y.get(k).unwrap_or(&Value::from("(missing)")), n);
                        }
                    }
                    (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x.iter().zip(y).enumerate().for_each(|(i, (a, b))| diff(&format!("{p}/{i}"), a, b, n)),
                    // What a link pointed at was replaced, so the save now has it in full here.
                    _ if b == "(same)" => {}
                    _ if a != b => {
                        *n += 1;
                        if *n < 30 {
                            println!("  {p}: {:.80} / {:.80}", a.to_string(), b.to_string());
                        }
                    }
                    _ => {}
                }
            }
            let mut n = 0;
            diff("", &plain(&again.view), &plain(&doc.view), &mut n);
            assert_eq!(n, 0, "{path}: reads back as shown");
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
