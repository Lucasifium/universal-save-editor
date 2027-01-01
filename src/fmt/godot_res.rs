//! Godot binary resources (`.res`), a way many Godot 4 games save. The layout follows Godot's
//! own reader and writer (MIT) and SavePrism's notes on it (MIT).
//!
//! Resources inside the file are shown where they are used. A changed value is written over the
//! old one; when its length changes, the places the header gives for what follows move with it.

use crate::tree::{child, f32_value, int_in, num, round_f32, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Bool,
    /// A whole number with its type: it takes 4 or 8 bytes, as big as it has to be.
    Int,
    /// A number with its type, in the file's own size.
    Float,
    Text,
    /// Parts of vectors and lists, whose size never changes.
    I32,
    I64,
    F32,
    F64,
    U8,
}

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    kind: Kind,
}

#[derive(Clone, Debug)]
struct Doc {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    /// Where the file keeps the place of something else in it.
    places: Vec<usize>,
    wide: bool,
}

fn text_bytes(s: &str) -> Vec<u8> {
    [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
}

impl Doc {
    fn token(&self, kind: Kind, v: &Value) -> Result<Vec<u8>, String> {
        let int = |lo: i64, hi: i64| int_in(v, lo.into(), hi.into(), "This number").map(|n| n as i64);
        let float = || v.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number));
        let typed = |t: u32, b: &[u8]| [&t.to_le_bytes()[..], b].concat();
        Ok(match kind {
            Kind::Bool => u32::from(v.as_bool().ok_or(problem!(OnOff))?).to_le_bytes().to_vec(),
            Kind::Int => {
                let n = int(i64::MIN, i64::MAX)?;
                i32::try_from(n).map_or_else(|_| typed(40, &n.to_le_bytes()), |n| typed(3, &n.to_le_bytes()))
            }
            Kind::Float => {
                let f = float()?;
                if self.wide {
                    typed(4, &f.to_le_bytes())
                } else if f32_value(f as f32) == num(f) {
                    typed(4, &(f as f32).to_le_bytes())
                } else {
                    typed(41, &f.to_le_bytes())
                }
            }
            Kind::Text => {
                let s = v.as_str().ok_or(problem!(Text))?;
                if s.contains('\0') {
                    return Err(problem!(Text).into());
                }
                text_bytes(s)
            }
            Kind::I32 => (int(i32::MIN.into(), i32::MAX.into())? as i32).to_le_bytes().to_vec(),
            Kind::I64 => int(i64::MIN, i64::MAX)?.to_le_bytes().to_vec(),
            Kind::U8 => vec![int(0, 255)? as u8],
            Kind::F32 => {
                let f = float()?;
                if f.abs() > f32::MAX.into() {
                    return Err(problem!(OutOfRange).into());
                }
                (f as f32).to_le_bytes().to_vec()
            }
            Kind::F64 => float()?.to_le_bytes().to_vec(),
        })
    }
}

impl Backend for Doc {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let mut grown = vec![];
        for (id, v) in changes {
            let l = &self.leaves[*id];
            let b = self.token(l.kind, v)?;
            grown.push((l.start, b.len() as i64 - (l.end - l.start) as i64));
            p.add(l.start, l.end, b);
        }
        for &at in &self.places {
            let old = u64::from_le_bytes(self.raw[at..at + 8].try_into().unwrap());
            let by: i64 = grown.iter().filter(|(s, _)| (*s as u64) < old).map(|(_, d)| d).sum();
            if old > 0 && by != 0 {
                p.add(at, at + 8, old.checked_add_signed(by).ok_or(problem!(WontFit, "the file would get too big"))?.to_le_bytes().to_vec());
            }
        }
        p.apply(&self.raw)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.leaves[leaf].kind {
            Kind::F32 => round_f32(v),
            Kind::F64 | Kind::Float => v.as_f64().map_or(v, num),
            _ => v,
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.token(self.leaves[leaf].kind, v).map(|_| ())
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

type Res<T> = Result<T, String>;

struct P<'a> {
    d: &'a [u8],
    pos: usize,
    /// Where the resource being read has to stop.
    end: usize,
    /// How much of its names may still be copied: a damaged file can repeat a long one.
    names: usize,
    /// Numbers of vectors take 8 bytes.
    wide: bool,
    new: bool,
    /// Resources are referred to by their place in the list, not by the number in their name.
    named: bool,
    format: u32,
    strings: Vec<String>,
    /// Name and place of each resource, the main one last.
    inside: Vec<(String, usize)>,
    outside: Vec<String>,
    shown: Vec<bool>,
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
}

impl P<'_> {
    fn take(&mut self, n: usize) -> Res<&[u8]> {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.end).ok_or(problem!(CutOff, "unexpected end of data"))?;
        let b = &self.d[self.pos..end];
        self.pos = end;
        Ok(b)
    }
    fn u32(&mut self) -> Res<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Res<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    /// How many of something of at least `size` bytes follow.
    fn count(&mut self, size: usize) -> Res<usize> {
        let n = (self.u32()? & 0x7FFF_FFFF) as usize;
        if n > (self.end - self.pos) / size {
            return Err(problem!(Damaged, "bad count").into());
        }
        Ok(n)
    }
    fn text(&mut self) -> Res<String> {
        let n = self.count(1)?;
        let b = self.take(n)?;
        let b = b.strip_suffix(&[0]).unwrap_or(b);
        Ok(std::str::from_utf8(b).map_err(|_| problem!(Encoding, "text isn't UTF-8"))?.to_string())
    }
    fn name(&mut self) -> Res<String> {
        let id = self.u32()?;
        if id & 0x8000_0000 != 0 {
            self.pos -= 4;
            return self.text();
        }
        let n = self.strings.get(id as usize).ok_or(problem!(Damaged, "bad name number"))?.len();
        self.copy(n)?;
        Ok(self.strings[id as usize].clone())
    }
    fn copy(&mut self, n: usize) -> Res<()> {
        self.names = self.names.checked_sub(n).ok_or(problem!(TextTooLong, "its names are too long"))?;
        Ok(())
    }
    fn leaf(&mut self, ptr: Option<&str>, start: usize, kind: Kind) {
        if let Some(p) = ptr {
            self.editable.insert(p.to_string(), self.leaves.len());
            self.leaves.push(Leaf { start, end: self.pos, kind });
        }
    }
    /// `n` numbers of one kind, one after another.
    fn row(&mut self, ptr: Option<&str>, n: usize, kind: Kind) -> Res<Value> {
        let mut out = Vec::with_capacity(n.min(1 << 16));
        for i in 0..n {
            let start = self.pos;
            out.push(match kind {
                Kind::U8 => Value::from(self.take(1)?[0]),
                Kind::I32 => Value::from(self.u32()? as i32),
                Kind::I64 => Value::from(self.u64()? as i64),
                Kind::F64 => num(f64::from_bits(self.u64()?)),
                _ => f32_value(f32::from_bits(self.u32()?)),
            });
            self.leaf(ptr.map(|p| format!("{p}/{i}")).as_deref(), start, kind);
        }
        Ok(Value::Array(out))
    }

    fn value(&mut self, ptr: Option<&str>, depth: usize) -> Res<Value> {
        if depth > 200 {
            return Err(problem!(Layout, "nested too deep").into());
        }
        let start = self.pos;
        let real = if self.wide { Kind::F64 } else { Kind::F32 };
        Ok(match self.u32()? {
            1 | 42 | 43 => Value::Null,
            2 => {
                let b = self.u32()?;
                if b > 1 {
                    return Err(problem!(Damaged, "bad on/off value").into());
                }
                self.leaf(ptr, start + 4, Kind::Bool);
                Value::Bool(b == 1)
            }
            3 => {
                let n = self.u32()? as i32;
                self.leaf(ptr, start, Kind::Int);
                Value::from(n)
            }
            40 => {
                let n = self.u64()? as i64;
                self.leaf(ptr, start, Kind::Int);
                Value::from(n)
            }
            t @ (4 | 41) => {
                let f = if t == 41 || self.wide { num(f64::from_bits(self.u64()?)) } else { f32_value(f32::from_bits(self.u32()?)) };
                self.leaf(ptr, start, Kind::Float);
                f
            }
            5 | 44 => {
                let s = self.text()?;
                // Only a text closed the usual way is written the same way again.
                if text_bytes(&s) == self.d[start + 4..self.pos] {
                    self.leaf(ptr, start + 4, Kind::Text);
                }
                Value::String(s)
            }
            t @ (10..=18 | 50 | 52) => {
                let n = match t {
                    10 => 2,
                    12 => 3,
                    15 | 18 => 6,
                    16 => 9,
                    17 => 12,
                    52 => 16,
                    _ => 4,
                };
                self.row(ptr, n, real)?
            }
            20 => self.row(ptr, 4, if self.new { Kind::F32 } else { real })?,
            45 => self.row(ptr, 2, Kind::I32)?,
            47 => self.row(ptr, 3, Kind::I32)?,
            46 | 51 => self.row(ptr, 4, Kind::I32)?,
            22 => {
                let b = self.u32()?;
                let (names, subs) = (b & 0xFFFF, (b >> 16) & 0x7FFF);
                let subs = if self.format < 3 { subs + 1 } else { subs };
                let names = (0..names).map(|_| self.name()).collect::<Res<Vec<_>>>()?;
                let mut s = format!("{}{}", if b >> 31 != 0 { "/" } else { "" }, names.join("/"));
                for _ in 0..subs {
                    let n = self.name()?;
                    if !n.is_empty() {
                        s += &format!(":{n}");
                    }
                }
                Value::String(s)
            }
            23 => {
                self.u32()?;
                Value::Null
            }
            24 => match self.u32()? {
                0 => Value::Null,
                1 => {
                    self.text()?;
                    Value::String(format!("<{}>", self.text()?))
                }
                2 => {
                    let i = self.u32()? as usize;
                    let named = format!("local://{i}");
                    let i = if self.named { i } else { self.inside.iter().position(|(n, _)| *n == named).unwrap_or(i) };
                    let n = self.inside.get(i).ok_or(problem!(Damaged, "bad resource number"))?.0.len();
                    self.copy(n)?;
                    match ptr {
                        Some(p) if !self.shown[i] => {
                            let back = (self.pos, self.end);
                            let v = self.resource(i, p, depth + 1)?;
                            (self.pos, self.end) = back;
                            Value::Object(v)
                        }
                        _ => Value::String(format!("<{}>", short(&self.inside[i].0))),
                    }
                }
                3 => {
                    let i = self.u32()? as usize;
                    let n = self.outside.get(i).ok_or(problem!(Damaged, "bad resource number"))?.len();
                    self.copy(n)?;
                    Value::String(format!("<{}>", self.outside[i]))
                }
                _ => return Err(problem!(Layout, "unknown reference").into()),
            },
            26 => {
                let n = self.count(8)?;
                let mut m = Map::new();
                for _ in 0..n {
                    let k = match self.value(None, depth + 1)? {
                        Value::String(s) => s,
                        other => other.to_string(),
                    };
                    let k = unique_key(&m, &k);
                    let v = self.value(ptr.map(|p| child(p, &k)).as_deref(), depth + 1)?;
                    m.insert(k, v);
                }
                Value::Object(m)
            }
            30 => {
                let n = self.count(4)?;
                Value::Array((0..n).map(|i| self.value(ptr.map(|p| format!("{p}/{i}")).as_deref(), depth + 1)).collect::<Res<_>>()?)
            }
            31 => {
                let n = self.count(1)?;
                let v = self.row(ptr, n, Kind::U8)?;
                self.take((4 - n % 4) % 4)?;
                v
            }
            34 => {
                let n = self.count(4)?;
                let mut out = vec![];
                for i in 0..n {
                    let start = self.pos;
                    let s = self.text()?;
                    if text_bytes(&s) == self.d[start..self.pos] {
                        self.leaf(ptr.map(|p| format!("{p}/{i}")).as_deref(), start, Kind::Text);
                    }
                    out.push(Value::String(s));
                }
                Value::Array(out)
            }
            t @ (32 | 33 | 35 | 36 | 37 | 48 | 49 | 53) => {
                let n = self.count(4)?;
                let (per, kind) = match t {
                    32 => (1, Kind::I32),
                    33 => (1, if self.new { Kind::F32 } else { real }),
                    35 => (3, real),
                    36 => (4, if self.new { Kind::F32 } else { real }),
                    37 => (2, real),
                    48 => (1, Kind::I64),
                    49 => (1, Kind::F64),
                    _ => (4, real),
                };
                self.row(ptr, n * per, kind)?
            }
            t => return Err(problem!(Layout, fmt "unknown value type {t}")),
        })
    }

    fn resource(&mut self, i: usize, ptr: &str, depth: usize) -> Res<Map<String, Value>> {
        self.shown[i] = true;
        self.pos = self.inside[i].1;
        self.end = self.inside.get(i + 1).map_or(self.d.len(), |n| n.1);
        self.text()?;
        let n = self.count(8)?;
        let mut m = Map::new();
        for _ in 0..n {
            let key = self.name()?;
            let key = unique_key(&m, &key);
            let v = self.value(Some(&child(ptr, &key)), depth)?;
            m.insert(key, v);
        }
        Ok(m)
    }
}

/// `local://PlayerStats_1` as `PlayerStats_1`.
fn short(name: &str) -> &str {
    name.rsplit("//").next().unwrap_or(name)
}

/// Where the file starts to count: a resource that was packed has no mark in front.
fn start(d: &[u8]) -> Option<usize> {
    if d.starts_with(b"RSRC") {
        return Some(4);
    }
    let u = |i: usize| d.get(4 * i..4 * i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let plain = u(0)? == 0 && u(1)? <= 1 && (2..=4).contains(&u(2)?) && u(3)? < 100 && (1..=6).contains(&u(4)?) && d.ends_with(b"RSRC");
    plain.then_some(0)
}

pub fn looks(d: &[u8]) -> bool {
    start(d).is_some()
}

pub fn parse(d: &[u8]) -> Res<TreeDoc> {
    let start = start(d).ok_or(problem!(OtherFile, "not a Godot resource"))?;
    let mut p = P { d, pos: start, end: d.len(), names: 16 << 20, wide: false, new: false, named: false, format: 0, strings: vec![], inside: vec![], outside: vec![], shown: vec![], leaves: vec![], editable: HashMap::new() };
    if p.u32()? != 0 {
        return Err("a resource for another kind of processor".into());
    }
    p.wide = p.u32()? != 0;
    let (_, _) = (p.u32()?, p.u32()?);
    p.format = p.u32()?;
    if !(1..=6).contains(&p.format) {
        return Err(problem!(Layout, "a newer kind of Godot resource").into());
    }
    p.new = p.format >= 4;
    p.text()?;
    let mut places = vec![p.pos];
    p.u64()?;
    let mut uids = false;
    if p.new {
        let flags = p.u32()?;
        p.u64()?;
        p.named = flags & 1 != 0;
        uids = flags & 2 != 0;
        p.wide = flags & 4 != 0;
        if flags & 8 != 0 {
            p.text()?;
        }
        p.take(11 * 4)?;
    } else {
        p.take(14 * 4)?;
    }
    for _ in 0..p.count(4)? {
        let s = p.text()?;
        p.strings.push(s);
    }
    for _ in 0..p.count(8)? {
        p.text()?;
        let path = p.text()?;
        p.outside.push(path);
        if uids {
            p.u64()?;
        }
    }
    for _ in 0..p.count(12)? {
        let name = p.text()?;
        places.push(p.pos);
        let at = usize::try_from(p.u64()?).ok().filter(|a| *a >= p.pos && *a < d.len()).ok_or(problem!(CutOff, "a resource is outside the file"))?;
        if p.inside.last().is_some_and(|(_, before)| at <= *before) {
            return Err(problem!(Damaged, "the resources are out of order").into());
        }
        p.inside.push((name, at));
    }
    let n = p.inside.len();
    p.shown = vec![false; n];
    let mut root = p.resource(n.checked_sub(1).ok_or("nothing in the file")?, "", 0)?;
    for i in 0..n {
        if !p.shown[i] {
            let key = unique_key(&root, short(&p.inside[i].0.clone()));
            let v = p.resource(i, &child("", &key), 0)?;
            root.insert(key, Value::Object(v));
        }
    }
    let doc = Doc { raw: d.to_vec(), leaves: p.leaves, places, wide: p.wide };
    Ok(TreeDoc::new(Value::Object(root), p.editable, "Godot resource (.res)", Box::new(doc)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A made-up player resource with another one inside it.
    pub fn sample() -> Vec<u8> {
        let u = |n: u32| n.to_le_bytes().to_vec();
        let mut out = [b"RSRC".to_vec(), u(0), u(0), u(4), u(3), u(5), text_bytes("Resource"), vec![0; 8], u(0), vec![0; 8 + 44]].concat();
        out.extend([u(5), text_bytes("gold"), text_bytes("name"), text_bytes("stats"), text_bytes("pos"), text_bytes("bag")].concat());
        out.extend([u(1), text_bytes("Script"), text_bytes("res://p.gd")].concat());
        out.extend(u(2));
        let mut at = vec![];
        for n in ["local://stats_1", "res://player.res"] {
            out.extend(text_bytes(n));
            at.push(out.len());
            out.extend([0; 8]);
        }
        let stats = [text_bytes("Resource"), u(1), u(0), u(3), u(100)].concat();
        let main = [
            text_bytes("Resource"),
            u(4),
            [u(1), u(5), text_bytes("Mira")].concat(),
            [u(2), u(24), u(2), u(0)].concat(),
            [u(3), u(10), 1.5f32.to_le_bytes().to_vec(), 2f32.to_le_bytes().to_vec()].concat(),
            [u(4), u(26), u(1), u(5), text_bytes("rope"), u(30), u(2), u(2), u(1), u(24), u(3), u(0)].concat(),
        ]
        .concat();
        for (p, b) in at.into_iter().zip([stats, main]) {
            let here = out.len() as u64;
            out[p..p + 8].copy_from_slice(&here.to_le_bytes());
            out.extend(b);
        }
        out.extend(b"RSRC");
        out
    }

    #[test]
    fn a_resource_edits_and_what_follows_moves() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(*doc.view, json!({"name": "Mira", "stats": {"gold": 100}, "pos": [1.5, 2.0], "bag": {"rope": [true, "<res://p.gd>"]}}));
        // The first number grows to 8 bytes, which moves the main resource.
        doc.set("/stats/gold", json!(5_000_000_000i64)).unwrap();
        doc.set("/name", json!("A longer name")).unwrap();
        doc.set("/pos/1", json!(-3.5)).unwrap();
        doc.set("/bag/rope/0", json!(false)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), raw.len() + 4 + 9);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        for n in 0..raw.len() {
            let _ = parse(&raw[..n]);
        }
        // Small numbers show as they were typed and are saved as they show.
        for (at, v) in [("/pos/0", json!(1.1)), ("/pos/1", json!(2))] {
            doc.set(at, v).unwrap();
        }
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        assert!(doc.set("/pos/0", json!(1e39)).is_err());
    }

    #[test]
    fn a_packed_resource_counts_from_its_own_start() {
        let mut raw = sample()[4..].to_vec();
        let places = parse(&sample()).unwrap();
        // Each place moves back with the mark that is gone.
        for name in ["local://stats_1", "res://player.res"] {
            let t = text_bytes(name);
            let at = raw.windows(t.len()).position(|w| w == t).unwrap() + t.len();
            let n = u64::from_le_bytes(raw[at..at + 8].try_into().unwrap()) - 4;
            raw[at..at + 8].copy_from_slice(&n.to_le_bytes());
        }
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.view, places.view);
        doc.set("/stats/gold", json!(5_000_000_000i64)).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn a_damaged_file_cannot_repeat_itself() {
        // Both resources at one place.
        let mut raw = sample();
        let t = text_bytes("local://stats_1");
        let a = raw.windows(t.len()).position(|w| w == t).unwrap() + t.len();
        let t = text_bytes("res://player.res");
        let b = raw.windows(t.len()).position(|w| w == t).unwrap() + t.len();
        raw.copy_within(a..a + 8, b);
        assert!(parse(&raw).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
