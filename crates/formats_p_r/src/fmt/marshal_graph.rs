//! A Ruby Marshal stream as the objects it holds, for changes that patching bytes in place
//! can't make: a symbol or a nil replaced by something else, or an array that grows.
//!
//! Ruby numbers every object and every symbol in the order it writes them and points back to
//! those numbers. Here a reference points to the object itself, and `write` hands the numbers
//! out again, so adding or dropping an object can't leave a reference pointing at the wrong one.

use crate::tree::{child, unique_key};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

const DEEPEST: usize = 400;

/// A value where it is used: small ones directly, everything Ruby numbers as `Ref`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Val {
    Nil,
    Bool(bool),
    Fix(i64),
    Sym(usize),
    Ref(usize),
}

#[derive(Clone, Debug)]
enum Body {
    /// Tag and the bytes after it, for numbers, text, classes and regular expressions.
    Raw(u8, Vec<u8>),
    Array(Vec<Val>),
    Hash(Vec<(Val, Val)>, Option<Val>),
    /// `o` (object) or `S` (struct).
    Fields(u8, usize, Vec<(usize, Val)>),
    /// `u`: a class that writes its own bytes.
    Custom(usize, Vec<u8>),
    /// `U` or `d`: a class that hands over another value to write.
    Wrapped(u8, usize, Val),
}

#[derive(Clone, Debug)]
struct Obj {
    /// `e` and `C` markers (a module mixed in, a subclass of a built-in class).
    marks: Vec<(u8, usize)>,
    body: Body,
    /// Instance variables of a value that isn't a plain object (a text's encoding).
    ivars: Option<Vec<(usize, Val)>>,
}

#[derive(Debug)]
struct Symbol {
    name: Vec<u8>,
    ivars: Option<Vec<(usize, Val)>>,
}

#[derive(Debug, Default)]
pub struct Graph {
    parts: Vec<Val>,
    objs: Vec<Obj>,
    syms: Vec<Symbol>,
    /// Objects used in more than one place.
    shared: HashSet<usize>,
}

struct Reader<'a> {
    d: &'a [u8],
    pos: usize,
    g: Graph,
    /// This dump's symbol and object numbers → the entry in `g`.
    sym_no: Vec<usize>,
    obj_no: Vec<usize>,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.d.get(self.pos).ok_or(problem!(CutOff, "unexpected end of data"))?;
        self.pos += 1;
        Ok(b)
    }

    fn long(&mut self) -> Result<i64, String> {
        let (n, used) = super::marshal::r_long(&self.d[self.pos.min(self.d.len())..])?;
        self.pos += used;
        Ok(n)
    }

    fn count(&mut self) -> Result<usize, String> {
        usize::try_from(self.long()?).ok().filter(|&n| n <= self.d.len()).ok_or_else(|| problem!(Damaged, "bad length").into())
    }

    fn take(&mut self, n: usize) -> Result<Vec<u8>, String> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.d.len()).ok_or(problem!(CutOff, "unexpected end of data"))?;
        let out = self.d[self.pos..end].to_vec();
        self.pos = end;
        Ok(out)
    }

    fn bytes(&mut self) -> Result<Vec<u8>, String> {
        let n = self.count()?;
        self.take(n)
    }

    fn symbol(&mut self, depth: usize) -> Result<usize, String> {
        if depth > DEEPEST {
            return Err(problem!(Layout, "nested too deep").into());
        }
        match self.byte()? {
            b':' => {
                let name = self.bytes()?;
                self.g.syms.push(Symbol { name, ivars: None });
                self.sym_no.push(self.g.syms.len() - 1);
                Ok(self.g.syms.len() - 1)
            }
            b';' => {
                let i = self.count()?;
                self.sym_no.get(i).copied().ok_or_else(|| problem!(Damaged, "bad symbol link").into())
            }
            b'I' => {
                if self.d.get(self.pos) != Some(&b':') {
                    return Err(problem!(Layout, "expected a symbol").into());
                }
                let s = self.symbol(depth + 1)?;
                let ivars = self.fields(depth + 1)?;
                self.g.syms[s].ivars = Some(ivars);
                Ok(s)
            }
            t => Err(problem!(Layout, fmt "expected a symbol, found 0x{t:02X}")),
        }
    }

    fn fields(&mut self, depth: usize) -> Result<Vec<(usize, Val)>, String> {
        let n = self.count()?;
        let mut out = Vec::with_capacity(n.min(256));
        for _ in 0..n {
            out.push((self.symbol(depth)?, self.value(depth)?));
        }
        Ok(out)
    }

    fn add(&mut self, body: Body) -> usize {
        self.g.objs.push(Obj { marks: vec![], body, ivars: None });
        self.g.objs.len() - 1
    }

    fn value(&mut self, depth: usize) -> Result<Val, String> {
        if depth > DEEPEST {
            return Err(problem!(Layout, "nested too deep").into());
        }
        let at = self.pos;
        let mut has_ivars = false;
        let mut marks = vec![];
        let mut t = self.byte()?;
        if t == b'I' {
            if self.d.get(self.pos) == Some(&b':') {
                self.pos = at;
                return Ok(Val::Sym(self.symbol(depth)?));
            }
            has_ivars = true;
            t = self.byte()?;
        }
        while matches!(t, b'e' | b'C') {
            marks.push((t, self.symbol(depth)?));
            t = self.byte()?;
        }
        let plain = !has_ivars && marks.is_empty();
        let obj = match t {
            b'0' if plain => return Ok(Val::Nil),
            b'T' | b'F' if plain => return Ok(Val::Bool(t == b'T')),
            b'i' if plain => return Ok(Val::Fix(self.long()?)),
            b':' | b';' if plain => {
                self.pos = at;
                return Ok(Val::Sym(self.symbol(depth)?));
            }
            b'@' if plain => {
                let i = self.count()?;
                let &o = self.obj_no.get(i).ok_or(problem!(Damaged, "bad object link"))?;
                self.g.shared.insert(o);
                return Ok(Val::Ref(o));
            }
            b'"' | b'f' | b'c' | b'm' | b'M' => {
                let b = self.bytes()?;
                let o = self.add(Body::Raw(t, b));
                self.obj_no.push(o);
                o
            }
            b'l' => {
                let sign = self.byte()?;
                let shorts = self.count()?;
                let mut b = vec![sign];
                b.extend(self.take(shorts * 2)?);
                let o = self.add(Body::Raw(t, b));
                self.obj_no.push(o);
                o
            }
            b'[' => {
                let o = self.add(Body::Array(vec![]));
                self.obj_no.push(o);
                let n = self.count()?;
                let mut items = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    items.push(self.value(depth + 1)?);
                }
                self.g.objs[o].body = Body::Array(items);
                o
            }
            b'{' | b'}' => {
                let o = self.add(Body::Array(vec![]));
                self.obj_no.push(o);
                let n = self.count()?;
                let mut items = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    items.push((self.value(depth + 1)?, self.value(depth + 1)?));
                }
                let default = if t == b'}' { Some(self.value(depth + 1)?) } else { None };
                self.g.objs[o].body = Body::Hash(items, default);
                o
            }
            b'o' | b'S' => {
                let class = self.symbol(depth)?;
                let o = self.add(Body::Array(vec![]));
                self.obj_no.push(o);
                let f = self.fields(depth + 1)?;
                self.g.objs[o].body = Body::Fields(t, class, f);
                o
            }
            b'U' | b'd' => {
                let class = self.symbol(depth)?;
                let o = self.add(Body::Array(vec![]));
                self.obj_no.push(o);
                let v = self.value(depth + 1)?;
                self.g.objs[o].body = Body::Wrapped(t, class, v);
                o
            }
            // Ruby numbers these two only after their instance variables.
            b'u' | b'/' => {
                let body = if t == b'u' {
                    let class = self.symbol(depth)?;
                    Body::Custom(class, self.bytes()?)
                } else {
                    let mut b = self.bytes()?;
                    b.push(self.byte()?);
                    Body::Raw(t, b)
                };
                let o = self.add(body);
                if has_ivars {
                    self.g.objs[o].ivars = Some(self.fields(depth + 1)?);
                }
                self.obj_no.push(o);
                self.g.objs[o].marks = marks;
                return Ok(Val::Ref(o));
            }
            t => return Err(problem!(Layout, fmt "unknown Marshal type 0x{t:02X} at byte {at}")),
        };
        if has_ivars {
            self.g.objs[obj].ivars = Some(self.fields(depth + 1)?);
        }
        self.g.objs[obj].marks = marks;
        Ok(Val::Ref(obj))
    }
}

struct Writer<'a> {
    g: &'a Graph,
    out: Vec<u8>,
    /// Entry in `g` → its number in the dump being written.
    sym_no: HashMap<&'a [u8], usize>,
    obj_no: HashMap<usize, usize>,
}

impl<'a> Writer<'a> {
    fn long(&mut self, n: i64) {
        self.out.extend(super::marshal::w_long(n));
    }

    fn bytes(&mut self, b: &[u8]) {
        self.long(b.len() as i64);
        self.out.extend_from_slice(b);
    }

    fn symbol(&mut self, s: usize, depth: usize) -> Result<(), String> {
        let g = self.g;
        let sym = &g.syms[s];
        if let Some(&n) = self.sym_no.get(sym.name.as_slice()) {
            self.out.push(b';');
            self.long(n as i64);
            return Ok(());
        }
        self.sym_no.insert(&sym.name, self.sym_no.len());
        if sym.ivars.is_some() {
            self.out.push(b'I');
        }
        self.out.push(b':');
        self.bytes(&sym.name);
        if let Some(iv) = &sym.ivars {
            self.fields(iv, depth + 1)?;
        }
        Ok(())
    }

    fn fields(&mut self, f: &[(usize, Val)], depth: usize) -> Result<(), String> {
        self.long(f.len() as i64);
        for &(k, v) in f {
            self.symbol(k, depth)?;
            self.value(v, depth)?;
        }
        Ok(())
    }

    fn number(&mut self, o: usize) {
        let n = self.obj_no.len();
        self.obj_no.insert(o, n);
    }

    fn value(&mut self, v: Val, depth: usize) -> Result<(), String> {
        if depth > DEEPEST {
            return Err(problem!(Layout, "nested too deep").into());
        }
        let o = match v {
            Val::Nil => {
                self.out.push(b'0');
                return Ok(());
            }
            Val::Bool(b) => {
                self.out.push(if b { b'T' } else { b'F' });
                return Ok(());
            }
            Val::Fix(n) => {
                self.out.push(b'i');
                self.long(n);
                return Ok(());
            }
            Val::Sym(s) => return self.symbol(s, depth),
            Val::Ref(o) => o,
        };
        if let Some(&n) = self.obj_no.get(&o) {
            self.out.push(b'@');
            self.long(n as i64);
            return Ok(());
        }
        let g = self.g;
        let obj = &g.objs[o];
        if obj.ivars.is_some() {
            self.out.push(b'I');
        }
        for &(t, s) in &obj.marks {
            self.out.push(t);
            self.symbol(s, depth)?;
        }
        let late = matches!(obj.body, Body::Custom(..) | Body::Raw(b'/', _));
        match &obj.body {
            Body::Raw(t, b) => {
                self.out.push(*t);
                match t {
                    b'l' => {
                        self.out.push(b[0]);
                        self.long((b.len() as i64 - 1) / 2);
                        self.out.extend_from_slice(&b[1..]);
                    }
                    b'/' => {
                        self.bytes(&b[..b.len() - 1]);
                        self.out.push(b[b.len() - 1]);
                    }
                    _ => self.bytes(b),
                }
                if !late {
                    self.number(o);
                }
            }
            Body::Array(items) => {
                self.number(o);
                self.out.push(b'[');
                self.long(items.len() as i64);
                for &v in items {
                    self.value(v, depth + 1)?;
                }
            }
            Body::Hash(items, default) => {
                self.number(o);
                self.out.push(if default.is_some() { b'}' } else { b'{' });
                self.long(items.len() as i64);
                for &(k, v) in items {
                    self.value(k, depth + 1)?;
                    self.value(v, depth + 1)?;
                }
                if let Some(v) = default {
                    self.value(*v, depth + 1)?;
                }
            }
            Body::Fields(t, class, f) => {
                self.out.push(*t);
                self.symbol(*class, depth)?;
                self.number(o);
                self.fields(f, depth + 1)?;
            }
            Body::Custom(class, b) => {
                self.out.push(b'u');
                self.symbol(*class, depth)?;
                self.bytes(b);
            }
            Body::Wrapped(t, class, v) => {
                self.out.push(*t);
                self.symbol(*class, depth)?;
                self.number(o);
                self.value(*v, depth + 1)?;
            }
        }
        if let Some(iv) = &obj.ivars {
            self.fields(iv, depth + 1)?;
        }
        if late {
            self.number(o);
        }
        Ok(())
    }
}

/// Where a value sits, so it can be replaced.
#[derive(Clone, Copy)]
enum Slot {
    Part(usize),
    Item(usize, usize),
    HashValue(usize, usize),
    Field(usize, usize),
    Wrapped(usize),
}

impl Graph {
    pub fn parse(d: &[u8]) -> Result<Graph, String> {
        let mut r = Reader { d, pos: 0, g: Graph::default(), sym_no: vec![], obj_no: vec![] };
        while r.pos < d.len() {
            if r.take(2)? != [4, 8] {
                return Err(problem!(OtherFile, "not Ruby Marshal 4.8").into());
            }
            r.sym_no.clear();
            r.obj_no.clear();
            let v = r.value(0)?;
            r.g.parts.push(v);
        }
        Ok(r.g)
    }

    pub fn write(&self) -> Result<Vec<u8>, String> {
        let mut w = Writer { g: self, out: vec![], sym_no: HashMap::new(), obj_no: HashMap::new() };
        for &p in &self.parts {
            w.out.extend([4, 8]);
            w.sym_no.clear();
            w.obj_no.clear();
            w.value(p, 0)?;
        }
        Ok(w.out)
    }

    /// Changes the value at `ptr` (a pointer of the view `marshal::parse` builds) from `old`,
    /// what that view showed there, to `new`. Parts that are the same in both are left alone.
    pub fn set(&mut self, ptr: &str, old: &Value, new: &Value) -> Result<(), String> {
        let slot = self.find(ptr).ok_or_else(|| problem!(Lost, fmt "{ptr} isn't in this save"))?;
        self.assign(slot, old, new)
    }

    /// The text at `ptr`, also where the save only points to one it wrote earlier.
    pub fn text(&self, ptr: &str) -> Option<String> {
        let Val::Ref(o) = self.get(self.find(ptr)?) else { return None };
        match &self.objs[o].body {
            Body::Raw(b'"', b) => String::from_utf8(b.clone()).ok(),
            _ => None,
        }
    }

    fn get(&self, s: Slot) -> Val {
        match s {
            Slot::Part(i) => self.parts[i],
            Slot::Item(o, i) => match &self.objs[o].body {
                Body::Array(a) => a[i],
                _ => Val::Nil,
            },
            Slot::HashValue(o, i) => match &self.objs[o].body {
                Body::Hash(h, _) => h[i].1,
                _ => Val::Nil,
            },
            Slot::Field(o, i) => match &self.objs[o].body {
                Body::Fields(_, _, f) => f[i].1,
                _ => Val::Nil,
            },
            Slot::Wrapped(o) => match &self.objs[o].body {
                Body::Wrapped(_, _, v) => *v,
                _ => Val::Nil,
            },
        }
    }

    fn put(&mut self, s: Slot, v: Val) {
        match s {
            Slot::Part(i) => self.parts[i] = v,
            Slot::Item(o, i) => {
                if let Body::Array(a) = &mut self.objs[o].body {
                    a[i] = v;
                }
            }
            Slot::HashValue(o, i) => {
                if let Body::Hash(h, _) = &mut self.objs[o].body {
                    h[i].1 = v;
                }
            }
            Slot::Field(o, i) => {
                if let Body::Fields(_, _, f) = &mut self.objs[o].body {
                    f[i].1 = v;
                }
            }
            Slot::Wrapped(o) => {
                if let Body::Wrapped(_, _, w) = &mut self.objs[o].body {
                    *w = v;
                }
            }
        }
    }

    fn find(&self, ptr: &str) -> Option<Slot> {
        let mut at = String::new();
        let mut slot = None;
        for (i, _) in self.parts.iter().enumerate() {
            let p = child("", &format!("Part {}", i + 1));
            if ptr == p || ptr.starts_with(&format!("{p}/")) {
                slot = Some(Slot::Part(i));
                at = p;
            }
        }
        let mut slot = slot?;
        while at != ptr {
            let next = self.children(self.get(slot)).into_iter().find_map(|(k, s)| {
                let p = child(&at, &k);
                (ptr == p || ptr.strip_prefix(&p).is_some_and(|r| r.starts_with('/'))).then_some((p, s))
            })?;
            (at, slot) = next;
        }
        Some(slot)
    }

    /// The values inside `v`, with the keys the view gives them.
    fn children(&self, v: Val) -> Vec<(String, Slot)> {
        let Val::Ref(o) = v else { return vec![] };
        let mut seen = Map::new();
        let mut key = |k: &str| {
            let k = unique_key(&seen, k);
            seen.insert(k.clone(), Value::Null);
            k
        };
        match &self.objs[o].body {
            Body::Array(a) => (0..a.len()).map(|i| (i.to_string(), Slot::Item(o, i))).collect(),
            Body::Hash(h, _) => h.iter().enumerate().map(|(i, (k, _))| (key(&self.key_text(*k)), Slot::HashValue(o, i))).collect(),
            Body::Fields(_, _, f) => {
                key("__class__");
                f.iter().enumerate().map(|(i, (k, _))| (key(&self.name(*k)), Slot::Field(o, i))).collect()
            }
            Body::Wrapped(b'U', ..) => vec![("data".into(), Slot::Wrapped(o))],
            _ => vec![],
        }
    }

    fn name(&self, s: usize) -> String {
        String::from_utf8_lossy(&self.syms[s].name).into_owned()
    }

    fn key_text(&self, v: Val) -> String {
        match v {
            Val::Nil => "nil".into(),
            Val::Bool(b) => b.to_string(),
            Val::Fix(n) => n.to_string(),
            Val::Sym(s) => self.name(s),
            Val::Ref(o) => match &self.objs[o].body {
                Body::Raw(b'"', b) => {
                    let s = String::from_utf8_lossy(b).into_owned();
                    s.strip_prefix(':').map(str::to_string).unwrap_or(s)
                }
                _ => String::new(),
            },
        }
    }

    fn sym(&mut self, name: &str) -> usize {
        if let Some(i) = self.syms.iter().position(|s| s.name == name.as_bytes()) {
            return i;
        }
        self.syms.push(Symbol { name: name.as_bytes().to_vec(), ivars: None });
        self.syms.len() - 1
    }

    fn add(&mut self, body: Body, ivars: Option<Vec<(usize, Val)>>) -> Val {
        self.objs.push(Obj { marks: vec![], body, ivars });
        Val::Ref(self.objs.len() - 1)
    }

    fn assign(&mut self, slot: Slot, old: &Value, new: &Value) -> Result<(), String> {
        if old == new {
            return Ok(());
        }
        let mut cur = self.get(slot);
        if let Val::Ref(o) = cur {
            if self.shared.contains(&o) {
                // Only this use of it changes, so it gets an object of its own.
                self.objs.push(self.objs[o].clone());
                cur = Val::Ref(self.objs.len() - 1);
                self.put(slot, cur);
                for (_, s) in self.children(cur) {
                    if let Val::Ref(inner) = self.get(s) {
                        self.shared.insert(inner);
                    }
                }
            }
        }
        if let Val::Ref(o) = cur {
            match (&mut self.objs[o].body, old, new) {
                (Body::Array(items), Value::Array(a), Value::Array(b)) if items.len() == a.len() => {
                    items.truncate(b.len());
                    for (i, v) in b.iter().enumerate() {
                        match a.get(i) {
                            Some(was) => self.assign(Slot::Item(o, i), was, v)?,
                            None => {
                                let v = self.build(v)?;
                                if let Body::Array(items) = &mut self.objs[o].body {
                                    items.push(v);
                                }
                            }
                        }
                    }
                    return Ok(());
                }
                (Body::Fields(..) | Body::Hash(..), Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) && a.get("__class__") == b.get("__class__") => {
                    for (k, s) in self.children(cur) {
                        if let (Some(was), Some(v)) = (a.get(&k), b.get(&k)) {
                            self.assign(s, was, v)?;
                        }
                    }
                    return Ok(());
                }
                (Body::Raw(b'"', _), Value::String(_), Value::String(s)) => {
                    // A text of its own: the same one can be in use elsewhere in the save.
                    let ivars = self.objs[o].ivars.clone();
                    let v = self.add(Body::Raw(b'"', s.clone().into_bytes()), ivars);
                    self.put(slot, v);
                    return Ok(());
                }
                _ => {}
            }
        }
        let v = self.build(new)?;
        self.put(slot, v);
        Ok(())
    }

    /// A new value from what the view shows: `":NAME"` is a symbol, other text a UTF-8 string.
    fn build(&mut self, v: &Value) -> Result<Val, String> {
        Ok(match v {
            Value::Null => Val::Nil,
            Value::Bool(b) => Val::Bool(*b),
            Value::Number(n) => match n.as_i64() {
                // Past 31 bits Ruby itself writes a big number.
                Some(i) if (-(1 << 30)..1 << 30).contains(&i) => Val::Fix(i),
                Some(i) => {
                    let b = super::marshal::big_number(i);
                    self.add(Body::Raw(b'l', b), None)
                }
                None => {
                    let b = float(n.as_f64())?;
                    self.add(Body::Raw(b'f', b), None)
                }
            },
            Value::String(s) => match s.strip_prefix(':').filter(|n| !n.is_empty()) {
                Some(n) => Val::Sym(self.sym(n)),
                None => {
                    let e = self.sym("E");
                    self.add(Body::Raw(b'"', s.clone().into_bytes()), Some(vec![(e, Val::Bool(true))]))
                }
            },
            Value::Array(a) => {
                let items = a.iter().map(|x| self.build(x)).collect::<Result<_, _>>()?;
                self.add(Body::Array(items), None)
            }
            Value::Object(m) => {
                #[cfg(any(test, feature = "testing"))]
                if !m.contains_key("__class__") {
                    let h = m.iter().map(|(k, v)| Ok((Val::Sym(self.sym(k)), self.build(v)?))).collect::<Result<_, String>>()?;
                    return Ok(self.add(Body::Hash(h, None), None));
                }
                let class = m.get("__class__").and_then(Value::as_str).ok_or(problem!(CantAdd, "can't add this to the save"))?;
                let class = self.sym(class);
                let mut f = vec![];
                for (k, v) in m.iter().filter(|(k, _)| *k != "__class__") {
                    f.push((self.sym(k), self.build(v)?));
                }
                self.add(Body::Fields(b'o', class, f), None)
            }
        })
    }
}

#[cfg(any(test, feature = "testing"))]
impl Graph {
    /// A second dump after the first, for the older saves made of several.
    pub fn and(mut self, v: &Value) -> Graph {
        let v = self.build(v).unwrap();
        self.parts.push(v);
        self
    }

    /// A save made up for a test. An object with no `__class__` is a hash whose keys are symbols.
    pub fn made_of(v: &Value) -> Graph {
        let mut g = Graph::default();
        let v = g.build(v).unwrap();
        g.parts.push(v);
        g
    }

    /// Uses the value at `from` at `to` as well, as Ruby does when one variable is set to another.
    pub fn share(mut self, from: &str, to: &str) -> Graph {
        let v = self.get(self.find(from).unwrap());
        self.put(self.find(to).unwrap(), v);
        self
    }
}

fn float(f: Option<f64>) -> Result<Vec<u8>, String> {
    let f = f.filter(|f| f.is_finite()).ok_or(problem!(Number))?;
    Ok(format!("{f}").into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_change_to_a_shared_object_stays_where_it_was_made() {
        let mov = json!({"__class__": "Move", "@id": ":TACKLE", "@pp": 35});
        let g = Graph::made_of(&json!({"a": [mov, {"__class__": "Move", "@id": ":GROWL", "@pp": 40}], "b": null})).share("/Part 1/a/0", "/Part 1/b");
        let raw = g.write().unwrap();
        let mut g = Graph::parse(&raw).unwrap();
        assert_eq!(g.write().unwrap(), raw);
        g.set("/Part 1/a", &json!([mov, {"__class__": "Move", "@id": ":GROWL", "@pp": 40}]), &json!([{"__class__": "Move", "@id": ":GROWL", "@pp": 40}])).unwrap();
        let v = super::super::marshal::parse(&g.write().unwrap()).unwrap().view;
        assert_eq!(v.pointer("/Part 1/a/0/@id"), Some(&json!(":GROWL")));
        assert_eq!(v.pointer("/Part 1/b"), Some(&mov), "the other use keeps the first move");
    }
}
