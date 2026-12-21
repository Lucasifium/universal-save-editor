//! What GameMaker's `ds_map_write`, `ds_list_write` and `ds_grid_write` give: a map, a list or
//! a grid as hexadecimal text. Games keep it as a whole file, as lines of a text file or as
//! values of an INI file, and often one inside another. The layout follows GameMaker's own HTML5
//! runtime and SavePrism's notes on it (MIT).

use crate::tree::{child, int_in, num, text_to_value, unique_key, value_to_text, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, PartialEq)]
enum V {
    Real(f64),
    Text(Vec<u8>),
    /// A text that is a structure of its own.
    Dump(Box<Dump>),
    /// The rows; older versions write one row the short way (`false`) or as a grid of rows.
    Array(bool, Vec<Vec<V>>),
    Pointer(i64),
    Undefined,
    Int32(i32),
    Int64(i64),
    Bool(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Map,
    List,
    /// Width and height.
    Grid(u32, u32),
}

/// One structure and how its text was written.
#[derive(Clone, Debug, PartialEq)]
pub struct Dump {
    magic: u32,
    shape: Shape,
    /// For a map: key, value, key, value.
    items: Vec<V>,
    lower: bool,
}

/// Arrays of the older versions start with how many rows they have.
fn rows_first(magic: u32) -> bool {
    magic % 100 < 3
}

struct R<'a> {
    d: &'a [u8],
    pos: usize,
    old: bool,
}

impl R<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let b = self.d.get(self.pos..self.pos.checked_add(n)?)?;
        self.pos += n;
        Some(b)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn i64(&mut self) -> Option<i64> {
        Some(i64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn f64(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn row(&mut self, depth: usize) -> Option<Vec<V>> {
        let n = self.u32()?;
        (0..n).map(|_| self.value(depth + 1)).collect()
    }
    fn value(&mut self, depth: usize) -> Option<V> {
        if depth > 60 {
            return None;
        }
        Some(match self.u32()? {
            0 => V::Real(self.f64()?),
            1 => {
                let n = self.u32()? as usize;
                let b = self.take(n)?.to_vec();
                match std::str::from_utf8(&b).ok().and_then(|s| read(s, depth + 1)) {
                    Some(d) => V::Dump(Box::new(d)),
                    None => V::Text(b),
                }
            }
            2 if self.old => match self.u32()? {
                1 => V::Array(false, vec![self.row(depth)?]),
                n => V::Array(true, (0..n).map(|_| self.row(depth)).collect::<Option<_>>()?),
            },
            2 => V::Array(false, vec![self.row(depth)?]),
            3 => V::Pointer(self.i64()?),
            5 => V::Undefined,
            7 => V::Int32(self.u32()? as i32),
            10 => V::Int64(self.i64()?),
            13 => V::Bool(self.f64()?),
            _ => return None,
        })
    }
}

/// Reads `text` whole. `None` unless every digit of it is accounted for and written the same again.
fn read(text: &str, depth: usize) -> Option<Dump> {
    let t = text.as_bytes();
    // A magic number and a count at least, the number below 1000: "..0?0000".
    if t.len() < 16 || t.len() % 2 != 0 || &t[4..8] != b"0000" || !t.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let d: Vec<u8> = t.chunks_exact(2).map(|p| Some(digit(p[0])? << 4 | digit(p[1])?)).collect::<Option<_>>()?;
    let mut r = R { d: &d, pos: 0, old: false };
    let magic = r.u32()?;
    r.old = rows_first(magic);
    let n = r.u32()?;
    let (shape, count) = match magic {
        401..=403 => (Shape::Map, n.checked_mul(2)?),
        301..=303 => (Shape::List, n),
        601..=603 => {
            let h = r.u32()?;
            (Shape::Grid(n, h), n.checked_mul(h)?)
        }
        _ => return None,
    };
    let items = (0..count).map(|_| r.value(depth)).collect::<Option<Vec<_>>>()?;
    if r.pos != d.len() {
        return None;
    }
    let out = Dump { magic, shape, items, lower: t.iter().any(u8::is_ascii_lowercase) };
    (write(&out) == text).then_some(out)
}

fn write(d: &Dump) -> String {
    let mut out = d.magic.to_le_bytes().to_vec();
    match d.shape {
        Shape::Map => out.extend((d.items.len() as u32 / 2).to_le_bytes()),
        Shape::List => out.extend((d.items.len() as u32).to_le_bytes()),
        Shape::Grid(w, h) => out.extend([w.to_le_bytes(), h.to_le_bytes()].concat()),
    }
    let old = rows_first(d.magic);
    d.items.iter().for_each(|v| put(v, old, &mut out));
    let digits = if d.lower { b"0123456789abcdef" } else { b"0123456789ABCDEF" };
    out.iter().flat_map(|b| [digits[usize::from(b >> 4)] as char, digits[usize::from(b & 15)] as char]).collect()
}

fn put(v: &V, old: bool, out: &mut Vec<u8>) {
    let mut tag = |t: u32, b: &[u8]| {
        out.extend(t.to_le_bytes());
        out.extend(b);
    };
    let mut text = |b: &[u8]| tag(1, &[&(b.len() as u32).to_le_bytes()[..], b].concat());
    match v {
        V::Text(b) => text(b),
        V::Dump(d) => text(write(d).as_bytes()),
        V::Real(f) => tag(0, &f.to_le_bytes()),
        V::Pointer(n) => tag(3, &n.to_le_bytes()),
        V::Undefined => tag(5, &[]),
        V::Int32(n) => tag(7, &n.to_le_bytes()),
        V::Int64(n) => tag(10, &n.to_le_bytes()),
        V::Bool(f) => tag(13, &f.to_le_bytes()),
        V::Array(_, rows) => {
            tag(2, &[]);
            if old {
                out.extend((rows.len() as u32).to_le_bytes());
            }
            for r in rows {
                out.extend((r.len() as u32).to_le_bytes());
                r.iter().for_each(|v| put(v, old, out));
            }
        }
    }
}

/// Which value: a place in the items of a structure or an array (row and column as one number).
type Path = Vec<usize>;

fn apply(v: &mut V, path: &[usize], new: &Value) -> Result<(), String> {
    let float = || new.as_f64().filter(|f| f.is_finite()).ok_or("must be a number");
    match (v, path) {
        (V::Real(f), []) => *f = float()?,
        (V::Bool(f), []) => *f = f64::from(u8::from(new.as_bool().ok_or("must be on/off")?)),
        (V::Int32(n), []) => *n = int_in(new, i32::MIN.into(), i32::MAX.into(), "This number")? as i32,
        (V::Int64(n), []) => *n = int_in(new, i64::MIN.into(), i64::MAX.into(), "This number")? as i64,
        (V::Text(b), []) => *b = new.as_str().ok_or("must be text")?.as_bytes().to_vec(),
        (V::Dump(d), path) => d.set(path, new)?,
        (V::Array(_, rows), [i, rest @ ..]) => apply(rows.iter_mut().flatten().nth(*i).ok_or("bad place")?, rest, new)?,
        _ => return Err("this value can't be edited".into()),
    }
    Ok(())
}

impl Dump {
    pub fn read(text: &str) -> Option<Dump> {
        read(text, 0)
    }
    pub fn write(&self) -> String {
        write(self)
    }
    /// Whether the value at `path` is a number with a fraction.
    pub fn real(&self, path: &[usize]) -> bool {
        fn at(v: &V, path: &[usize]) -> bool {
            match (v, path) {
                (V::Real(_), []) => true,
                (V::Dump(d), path) => d.real(path),
                (V::Array(_, rows), [i, rest @ ..]) => rows.iter().flatten().nth(*i).is_some_and(|v| at(v, rest)),
                _ => false,
            }
        }
        path.split_first().is_some_and(|(i, rest)| self.items.get(*i).is_some_and(|v| at(v, rest)))
    }
    pub fn set(&mut self, path: &[usize], new: &Value) -> Result<(), String> {
        let (i, rest) = path.split_first().ok_or("this value can't be edited")?;
        apply(self.items.get_mut(*i).ok_or("bad place")?, rest, new)
    }
    /// What it holds, with the place of each value that can be edited added to `out`.
    pub fn view(&self, ptr: &str, path: &mut Path, out: &mut Vec<(String, Path)>) -> Value {
        if self.shape != Shape::Map {
            return Value::Array(self.items.iter().enumerate().map(|(i, v)| show(v, &format!("{ptr}/{i}"), i, path, out)).collect());
        }
        let mut m = Map::new();
        for (i, kv) in self.items.chunks_exact(2).enumerate() {
            let key = match &kv[0] {
                V::Text(b) => String::from_utf8_lossy(b).into_owned(),
                V::Real(f) => f.to_string(),
                V::Dump(d) => write(d),
                other => match show(other, "", 0, &mut vec![], &mut vec![]) {
                    Value::String(s) => s,
                    v => v.to_string(),
                },
            };
            let key = unique_key(&m, &key);
            let v = show(&kv[1], &child(ptr, &key), 2 * i + 1, path, out);
            m.insert(key, v);
        }
        Value::Object(m)
    }
}

fn show(v: &V, ptr: &str, at: usize, path: &mut Path, out: &mut Vec<(String, Path)>) -> Value {
    path.push(at);
    let shown = match v {
        V::Dump(d) => d.view(ptr, path, out),
        V::Array(false, rows) => Value::Array(rows.iter().flatten().enumerate().map(|(i, v)| show(v, &format!("{ptr}/{i}"), i, path, out)).collect()),
        V::Array(true, rows) => {
            let mut n = 0;
            let mut all = vec![];
            for (r, row) in rows.iter().enumerate() {
                all.push(Value::Array(row.iter().enumerate().map(|(c, v)| show(v, &format!("{ptr}/{r}/{c}"), n + c, path, out)).collect()));
                n += row.len();
            }
            Value::Array(all)
        }
        V::Undefined => Value::Null,
        V::Pointer(n) => Value::from(*n),
        V::Text(b) if std::str::from_utf8(b).is_err() => Value::String(format!("<{} bytes>", b.len())),
        leaf => {
            out.push((ptr.to_string(), path.clone()));
            match leaf {
                V::Real(f) => num(*f),
                V::Bool(f) => Value::Bool(*f != 0.0),
                V::Int32(n) => Value::from(*n),
                V::Int64(n) => Value::from(*n),
                V::Text(b) => Value::String(String::from_utf8_lossy(b).into_owned()),
                _ => Value::Null,
            }
        }
    };
    path.pop();
    shown
}

// ------------------------------------------------------------------ files

#[derive(Clone, Debug)]
enum Leaf {
    /// A value of a structure.
    In(usize, Path),
    /// A line of its own.
    Line(usize, usize, String),
}

#[derive(Clone, Debug)]
struct Doc {
    raw: String,
    /// Each structure and where its text is.
    dumps: Vec<(usize, usize, Dump)>,
    leaves: Vec<Leaf>,
}

impl Backend for Doc {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let mut changed: BTreeMap<usize, Dump> = BTreeMap::new();
        for (id, v) in changes {
            match &self.leaves[*id] {
                Leaf::In(n, path) => changed.entry(*n).or_insert_with(|| self.dumps[*n].2.clone()).set(path, v)?,
                Leaf::Line(a, b, orig) => p.add(*a, *b, value_to_text(orig, v).into_bytes()),
            }
        }
        for (n, d) in changed {
            p.add(self.dumps[n].0, self.dumps[n].1, d.write().into_bytes());
        }
        p.apply(self.raw.as_bytes())
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match &self.leaves[leaf] {
            Leaf::In(n, path) if self.dumps[*n].2.real(path) => v.as_f64().map_or(v, num),
            Leaf::In(..) => v,
            Leaf::Line(_, _, was) => text_to_value(&value_to_text(was, &v)),
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match &self.leaves[leaf] {
            Leaf::In(n, path) => self.dumps[*n].2.clone().set(path, v),
            Leaf::Line(..) if v.as_str().is_some_and(|s| s.contains(['\n', '\r'])) => Err("One line of the file can't hold a line break".into()),
            Leaf::Line(..) => Ok(()),
        }
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// A file that is one structure, or lines of text with at least one of them.
pub fn parse(text: &str) -> Option<TreeDoc> {
    let mut doc = Doc { raw: text.to_string(), dumps: vec![], leaves: vec![] };
    let mut editable = HashMap::new();
    let mut lines = vec![];
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if !t.is_empty() {
            let start = at + (line.len() - line.trim_start().len());
            lines.push((start, t, Dump::read(t)));
        }
        at += line.len();
    }
    if !lines.iter().any(|(_, _, d)| d.is_some()) {
        return None;
    }
    let one = lines.len() == 1;
    let mut root = Map::new();
    for (i, (start, t, dump)) in lines.into_iter().enumerate() {
        let key = format!("Line {}", i + 1);
        let ptr = if one { String::new() } else { child("", &key) };
        let v = match dump {
            Some(d) => {
                let mut places = vec![];
                let v = d.view(&ptr, &mut vec![], &mut places);
                for (p, path) in places {
                    editable.insert(p, doc.leaves.len());
                    doc.leaves.push(Leaf::In(doc.dumps.len(), path));
                }
                doc.dumps.push((start, start + t.len(), d));
                v
            }
            None => {
                editable.insert(ptr, doc.leaves.len());
                doc.leaves.push(Leaf::Line(start, start + t.len(), t.to_string()));
                crate::tree::text_to_value(t)
            }
        };
        if one {
            return Some(TreeDoc::new(v, editable, "GameMaker data", Box::new(doc)));
        }
        root.insert(key, v);
    }
    Some(TreeDoc::new(Value::Object(root), editable, "GameMaker data", Box::new(doc)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> V {
        V::Text(s.as_bytes().to_vec())
    }

    /// A made-up bag inside a made-up player.
    pub(crate) fn sample(magic: u32, lower: bool) -> String {
        let bag = Dump { magic: 300 + magic, shape: Shape::List, items: vec![text("rope"), V::Real(3.0)], lower };
        let rows = vec![vec![V::Real(1.0)], vec![V::Real(2.0), V::Real(4.0)]];
        let mut items = vec![text("gold"), V::Real(120.0), text("bag"), V::Dump(Box::new(bag)), text("met"), V::Bool(1.0), text("n"), V::Int32(-5), V::Real(7.0), V::Array(false, vec![vec![text("x"), V::Undefined]])];
        if magic < 3 {
            items.extend([text("map"), V::Array(true, rows)]);
        }
        write(&Dump { magic: 400 + magic, shape: Shape::Map, items, lower })
    }

    #[test]
    fn a_structure_edits_with_the_ones_inside_it() {
        for (magic, lower) in [(2, false), (3, false), (2, true)] {
            let raw = sample(magic, lower) + "\r\n";
            let mut doc = parse(&raw).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), raw.as_bytes());
            assert_eq!(doc.view["bag"], json!(["rope", 3.0]));
            assert_eq!(doc.view["7"], json!(["x", null]));
            doc.set("/gold", json!(9999.0)).unwrap();
            doc.set("/bag/0", json!("a longer rope")).unwrap();
            doc.set("/met", json!(false)).unwrap();
            if magic < 3 {
                doc.set("/map/1/1", json!(8.5)).unwrap();
            }
            let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
            assert!(out.ends_with("\r\n") && out.chars().any(|c| c.is_ascii_lowercase()) == lower);
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn lines_and_grids_are_read_and_other_text_is_not() {
        let grid = write(&Dump { magic: 603, shape: Shape::Grid(2, 1), items: vec![V::Real(1.0), text("y")], lower: false });
        let raw = format!("Player\n12\n{grid}\n");
        let mut doc = parse(&raw).unwrap();
        assert_eq!(*doc.view, json!({"Line 1": "Player", "Line 2": 12, "Line 3": [1.0, "y"]}));
        doc.set("/Line 2", json!(40)).unwrap();
        doc.set("/Line 3/1", json!("zz")).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.starts_with("Player\n40\n5B02"));
        assert_eq!(parse(&out).unwrap().view, doc.view);
        for t in ["", "9201000001000000", "deadbeefdeadbeef", "12\n34\n", "93010000FFFFFFFF", "5B020000FFFFFFFFFFFFFFFF"] {
            assert!(parse(t).is_none(), "{t}");
        }
        assert!(parse(&sample(3, false)[..60]).is_none());
    }
}
