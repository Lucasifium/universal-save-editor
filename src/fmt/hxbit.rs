//! hxbit, the serializer Haxe games made with Heaps write their saves with. The data carries
//! its own description: a list of classes, then each class's field names and types, then the
//! objects. That is enough to read every value by name and to write the whole thing again.
//!
//! Layout from the hxbit sources (HeapsIO, MIT). Numbers are written in as few bytes as fit and
//! nothing holds an offset, so lists can grow and text can change length.

use serde_json::{Map, Number, Value};
use std::collections::HashMap;

/// Deeper nesting than any save has, so a damaged one can't run the stack out.
const DEEPEST: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Int,
    Float,
    Double,
    Int64,
    Bool,
    Text,
    Bytes,
    /// A class of the save's own list.
    Object(String),
    /// An enum whose cases carry nothing, which is all a save's list of classes can tell us.
    Enum,
    Map(Box<Type>, Box<Type>),
    List(Box<Type>),
    /// An anonymous structure: name and type of each field.
    Fields(Vec<(String, Type)>),
    Maybe(Box<Type>),
    /// Listed in the description but never written.
    Absent,
}

impl Type {
    /// Whether an anonymous structure keeps a bit saying if a field of this type is there.
    fn nullable(&self) -> bool {
        !matches!(self, Type::Int | Type::Float | Type::Double | Type::Bool | Type::Int64)
    }
}

/// One value as the file holds it.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Null,
    Int(i32),
    Float(f32),
    Double(f64),
    Int64(i64),
    Bool(bool),
    Text(String),
    Bytes(Vec<u8>),
    Enum(u8),
    /// An object seen before in the file, by its number.
    Seen(i32),
    Object { uid: i32, class: String, fields: Vec<Node> },
    Map(Vec<(Node, Node)>),
    List(Vec<Node>),
    Fields(Vec<Node>),
}

type Classes = HashMap<String, Vec<(String, Type)>>;

/// The objects of one hxbit block, starting with one of a known class.
#[derive(Clone, Debug)]
pub struct Block {
    /// Everything before the first object: the class list and the descriptions.
    head: Vec<u8>,
    classes: Classes,
    /// The first object and its class.
    root: Node,
    kind: Type,
    /// What follows the first object, kept as it is.
    tail: Vec<u8>,
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn int(&mut self) -> Option<i32> {
        match self.byte()? {
            0x80 => self.i32(),
            b => Some(b.into()),
        }
    }

    /// A length, stored one higher so that 0 can mean "none".
    fn len(&mut self) -> Option<Option<usize>> {
        let n = self.int()?;
        if n == 0 {
            return Some(None);
        }
        let n = usize::try_from(n).ok()? - 1;
        // Every entry takes at least a byte.
        (n <= self.d.len() - self.at).then_some(Some(n))
    }

    fn bytes(&mut self) -> Option<Option<Vec<u8>>> {
        match self.len()? {
            Some(n) => Some(Some(self.take(n)?.to_vec())),
            None => Some(None),
        }
    }

    fn text(&mut self) -> Option<Option<String>> {
        match self.bytes()? {
            Some(b) => Some(Some(String::from_utf8(b).ok()?)),
            None => Some(None),
        }
    }

    fn list<T>(&mut self, mut one: impl FnMut(&mut Self) -> Option<T>) -> Option<Option<Vec<T>>> {
        match self.len()? {
            Some(n) => (0..n).map(|_| one(self)).collect::<Option<Vec<T>>>().map(Some),
            None => Some(None),
        }
    }

    fn kind(&mut self, depth: usize) -> Option<Type> {
        if depth > DEEPEST {
            return None;
        }
        let inner = |r: &mut Self| r.kind(depth + 1).map(Box::new);
        Some(match self.byte()?.checked_sub(1)? {
            // An enum's flags are one number too.
            0 => Type::Int,
            16 => {
                inner(self)?;
                Type::Int
            }
            1 => Type::Float,
            2 => Type::Bool,
            3 => Type::Text,
            4 => Type::Bytes,
            5 => Type::Object(self.text()??),
            6 => {
                self.text()??;
                Type::Enum
            }
            // Entries that take no bytes could claim any number of themselves.
            7 => {
                let (k, v) = (inner(self)?, inner(self)?);
                if *k == Type::Absent && *v == Type::Absent {
                    return None;
                }
                Type::Map(k, v)
            }
            8 | 11 => Type::List(inner(self).filter(|t| **t != Type::Absent)?),
            9 => {
                let field = |r: &mut Self| {
                    // Which of the name and the type are there: always both.
                    if r.int()? != 4 {
                        return None;
                    }
                    let name = r.text()??;
                    r.byte()?;
                    Some((name, r.kind(depth + 1)?))
                };
                Type::Fields(self.list(field)??)
            }
            10 | 20 => *inner(self)?,
            12 => Type::Maybe(inner(self)?),
            15 => Type::Int64,
            21 => {
                inner(self)?;
                Type::Absent
            }
            23 => Type::Double,
            _ => return None,
        })
    }

    fn object(&mut self, class: &str, classes: &Classes, seen: &mut Vec<i32>, depth: usize) -> Option<Node> {
        let uid = self.int()?;
        if uid == 0 {
            return Some(Node::Null);
        }
        if seen.contains(&uid) {
            return Some(Node::Seen(uid));
        }
        seen.push(uid);
        let fields = classes.get(class)?.iter().map(|(_, t)| self.value(t, classes, seen, depth + 1)).collect::<Option<_>>()?;
        Some(Node::Object { uid, class: class.to_string(), fields })
    }

    fn value(&mut self, t: &Type, classes: &Classes, seen: &mut Vec<i32>, depth: usize) -> Option<Node> {
        if depth > DEEPEST {
            return None;
        }
        Some(match t {
            Type::Int => Node::Int(self.int()?),
            Type::Float => Node::Float(f32::from_le_bytes(self.take(4)?.try_into().ok()?)),
            Type::Double => Node::Double(f64::from_le_bytes(self.take(8)?.try_into().ok()?)),
            Type::Int64 => Node::Int64(i64::from_le_bytes(self.take(8)?.try_into().ok()?)),
            Type::Bool => match self.byte()? {
                0 => Node::Bool(false),
                1 => Node::Bool(true),
                _ => return None,
            },
            Type::Text => self.text()?.map_or(Node::Null, Node::Text),
            Type::Bytes => self.bytes()?.map_or(Node::Null, Node::Bytes),
            Type::Enum => match self.byte()? {
                0 => Node::Null,
                b => Node::Enum(b - 1),
            },
            Type::Object(c) => self.object(c, classes, seen, depth)?,
            Type::List(t) => self.list(|r| r.value(t, classes, seen, depth + 1))?.map_or(Node::Null, Node::List),
            Type::Map(k, v) => {
                let pair = |r: &mut Self| Some((r.value(k, classes, seen, depth + 1)?, r.value(v, classes, seen, depth + 1)?));
                self.list(pair)?.map_or(Node::Null, Node::Map)
            }
            Type::Maybe(t) => match self.byte()? {
                0 => Node::Null,
                1 => self.value(t, classes, seen, depth + 1)?,
                _ => return None,
            },
            Type::Fields(fields) => {
                let Some(there) = self.int()?.checked_sub(1).filter(|b| *b >= 0) else { return Some(Node::Null) };
                let mut bit = 0;
                let mut out = vec![];
                for (_, t) in fields {
                    let mut here = true;
                    if t.nullable() {
                        here = there >> bit & 1 == 1;
                        bit += 1;
                        if bit > 30 {
                            return None;
                        }
                    }
                    out.push(if here { self.value(t, classes, seen, depth + 1)? } else { Node::Null });
                }
                Node::Fields(out)
            }
            Type::Absent => Node::Null,
        })
    }
}

fn put_int(out: &mut Vec<u8>, v: i32) {
    if (0..0x80).contains(&v) {
        out.push(v as u8);
    } else {
        out.push(0x80);
        out.extend(v.to_le_bytes());
    }
}

fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    put_int(out, b.len() as i32 + 1);
    out.extend(b);
}

fn put(out: &mut Vec<u8>, n: &Node, t: &Type, classes: &Classes) {
    match (n, t) {
        (_, Type::Absent) => {}
        (Node::Null, _) => out.push(0),
        (_, Type::Maybe(t)) => {
            out.push(1);
            put(out, n, t, classes);
        }
        (Node::Int(v) | Node::Seen(v), _) => put_int(out, *v),
        (Node::Float(v), _) => out.extend(v.to_le_bytes()),
        (Node::Double(v), _) => out.extend(v.to_le_bytes()),
        (Node::Int64(v), _) => out.extend(v.to_le_bytes()),
        (Node::Bool(v), _) => out.push(u8::from(*v)),
        (Node::Text(s), _) => put_bytes(out, s.as_bytes()),
        (Node::Bytes(b), _) => put_bytes(out, b),
        (Node::Enum(v), _) => out.push(v + 1),
        (Node::Object { uid, class, fields }, _) => {
            put_int(out, *uid);
            for (f, (_, t)) in fields.iter().zip(&classes[class]) {
                put(out, f, t, classes);
            }
        }
        (Node::List(l), Type::List(t)) => {
            put_int(out, l.len() as i32 + 1);
            for x in l {
                put(out, x, t, classes);
            }
        }
        (Node::Map(m), Type::Map(k, v)) => {
            put_int(out, m.len() as i32 + 1);
            for (a, b) in m {
                put(out, a, k, classes);
                put(out, b, v, classes);
            }
        }
        (Node::Fields(l), Type::Fields(types)) => {
            let (mut bits, mut bit) = (0, 0);
            for (x, (_, t)) in l.iter().zip(types) {
                if t.nullable() {
                    bits |= i32::from(*x != Node::Null) << bit;
                    bit += 1;
                }
            }
            put_int(out, bits + 1);
            for (x, (_, t)) in l.iter().zip(types) {
                if *x != Node::Null || !t.nullable() {
                    put(out, x, t, classes);
                }
            }
        }
        // `node` and the reader only ever pair a value with its own type.
        (Node::List(_) | Node::Map(_) | Node::Fields(_), _) => {}
    }
}

fn float(v: f64) -> Value {
    Number::from_f64(v).map_or(Value::Null, Value::Number)
}

/// A map's key as text.
fn key_text(k: &Node) -> String {
    match k {
        Node::Text(s) => s.clone(),
        Node::Int(v) => v.to_string(),
        Node::Enum(v) => v.to_string(),
        _ => String::new(),
    }
}

/// What a value is shown as. Objects lose fields the tree can't show (an object seen before).
fn show(n: &Node, t: &Type, classes: &Classes) -> Value {
    let named = |fields: &[Node], types: &[(String, Type)]| {
        let shown = fields.iter().zip(types).filter(|(f, t)| !matches!(f, Node::Seen(_)) && t.1 != Type::Absent);
        Value::Object(shown.map(|(f, (name, t))| (name.clone(), show(f, t, classes))).collect())
    };
    match (n, t) {
        (_, Type::Maybe(t)) => show(n, t, classes),
        (Node::Int(v), _) => Value::from(*v),
        (Node::Enum(v), _) => Value::from(*v),
        (Node::Int64(v), _) => Value::from(*v),
        // The shortest text that reads back as the same 32-bit number.
        (Node::Float(v), _) => float(v.to_string().parse().unwrap_or(f64::NAN)),
        (Node::Double(v), _) => float(*v),
        (Node::Bool(v), _) => Value::from(*v),
        (Node::Text(s), _) => Value::from(s.as_str()),
        (Node::Bytes(b), _) => Value::from(b.iter().map(|b| format!("{b:02x}")).collect::<String>()),
        (Node::Object { class, fields, .. }, _) => named(fields, &classes[class]),
        (Node::Fields(f), Type::Fields(types)) => named(f, types),
        (Node::List(l), Type::List(t)) => Value::Array(l.iter().map(|x| show(x, t, classes)).collect()),
        (Node::Map(m), Type::Map(_, t)) => Value::Object(m.iter().map(|(k, v)| (key_text(k), show(v, t, classes))).collect()),
        _ => Value::Null,
    }
}

/// Reads shown values back into the file's own, going by their types.
struct Builder<'a> {
    classes: &'a Classes,
    /// The highest object number used so far.
    last: i32,
}

impl Builder<'_> {
    fn fields(&mut self, m: &Map<String, Value>, types: &[(String, Type)], old: &[Node]) -> Result<Vec<Node>, String> {
        let one = |(i, (name, t)): (usize, &(String, Type))| match (m.get(name), old.get(i)) {
            (None, Some(o)) => Ok(o.clone()),
            // A new object needs its numbers; anything else may be left out.
            (v, o) => self.node(v.unwrap_or(&Value::Null), t, o),
        };
        types.iter().enumerate().map(one).collect()
    }

    fn node(&mut self, v: &Value, t: &Type, old: Option<&Node>) -> Result<Node, String> {
        let wrong = || format!("{v} doesn't fit here");
        // Untouched: exactly what was there, bits a number's text can't show included.
        if let Some(o) = old.filter(|o| !matches!(o, Node::Object { .. } | Node::List(_) | Node::Map(_) | Node::Fields(_))) {
            if show(o, t, self.classes) == *v {
                return Ok(o.clone());
            }
        }
        Ok(match t {
            Type::Maybe(_) if v.is_null() => Node::Null,
            Type::Maybe(t) => return self.node(v, t, old),
            Type::Absent => Node::Null,
            Type::Int => Node::Int(v.as_i64().and_then(|n| n.try_into().ok()).ok_or_else(wrong)?),
            Type::Float => Node::Float(v.as_f64().map(|f| f as f32).filter(|f| f.is_finite()).ok_or_else(wrong)?),
            Type::Double => Node::Double(v.as_f64().ok_or_else(wrong)?),
            Type::Int64 => Node::Int64(v.as_i64().ok_or_else(wrong)?),
            Type::Bool => Node::Bool(v.as_bool().ok_or_else(wrong)?),
            _ if v.is_null() => Node::Null,
            Type::Text => Node::Text(v.as_str().ok_or_else(wrong)?.to_string()),
            // Shown for reference only.
            Type::Bytes => return Err(wrong()),
            Type::Enum => Node::Enum(v.as_u64().filter(|n| *n < 255).ok_or_else(wrong)? as u8),
            Type::Object(class) => {
                let types = self.classes.get(class).ok_or_else(wrong)?;
                let m = v.as_object().ok_or_else(wrong)?;
                let (uid, before) = match old {
                    Some(Node::Object { uid, fields, .. }) => (*uid, fields.as_slice()),
                    _ => {
                        self.last = self.last.checked_add(1).ok_or("no object number is left")?;
                        (self.last, &[][..])
                    }
                };
                Node::Object { uid, class: class.clone(), fields: self.fields(m, types, before)? }
            }
            Type::Fields(types) => {
                let before = if let Some(Node::Fields(f)) = old { f.as_slice() } else { &[] };
                Node::Fields(self.fields(v.as_object().ok_or_else(wrong)?, types, before)?)
            }
            Type::List(t) => {
                let before = if let Some(Node::List(l)) = old { l.as_slice() } else { &[] };
                let all = v.as_array().ok_or_else(wrong)?.iter().enumerate();
                Node::List(all.map(|(i, x)| self.node(x, t, before.get(i))).collect::<Result<_, _>>()?)
            }
            Type::Map(k, t) => {
                let before = if let Some(Node::Map(m)) = old { m.as_slice() } else { &[] };
                let mut out = vec![];
                for (name, x) in v.as_object().ok_or_else(wrong)? {
                    let key = match &**k {
                        Type::Text => Node::Text(name.clone()),
                        Type::Int => Node::Int(name.parse().map_err(|_| wrong())?),
                        Type::Enum => Node::Enum(name.parse().ok().filter(|n| *n < 255).ok_or_else(wrong)?),
                        _ => return Err(wrong()),
                    };
                    let was = before.iter().find(|(a, _)| *a == key).map(|(_, b)| b);
                    out.push((key, self.node(x, t, was)?));
                }
                Node::Map(out)
            }
        })
    }
}

fn highest(n: &Node) -> i32 {
    match n {
        Node::Object { uid, fields, .. } => fields.iter().map(highest).fold(*uid, i32::max),
        Node::List(l) | Node::Fields(l) => l.iter().map(highest).max().unwrap_or(0),
        Node::Map(m) => m.iter().map(|(_, v)| highest(v)).max().unwrap_or(0),
        _ => 0,
    }
}

impl Block {
    /// Reads a block whose first object is of class `root`. Only one that is written back byte
    /// for byte is accepted.
    pub fn parse(d: &[u8], root: &str) -> Option<Block> {
        let mut r = Reader { d, at: 0 };
        if r.text()??.as_str() != "HXS" || r.byte()? != 1 {
            return None;
        }
        let mut names = vec![];
        while let Some(name) = r.text()? {
            r.take(6)?;
            names.push(name);
        }
        let size = usize::try_from(r.int()?).ok()?;
        let end = r.at.checked_add(size)?;
        let mut classes = Classes::new();
        for name in names {
            r.int()?;
            r.byte()?;
            let fields = r.list(|r| r.text()?)??;
            let types = r.list(|r| r.kind(0))??;
            if fields.len() != types.len() {
                return None;
            }
            classes.insert(name, fields.into_iter().zip(types).collect());
        }
        if r.at != end {
            return None;
        }
        let head = d[..end].to_vec();
        let kind = Type::Object(root.to_string());
        let root = r.value(&kind, &classes, &mut vec![], 0)?;
        let block = Block { head, classes, root, kind, tail: d[r.at..].to_vec() };
        (block.write() == d).then_some(block)
    }

    pub fn write(&self) -> Vec<u8> {
        let mut out = self.head.clone();
        put(&mut out, &self.root, &self.kind, &self.classes);
        out.extend(&self.tail);
        out
    }

    pub fn view(&self) -> Value {
        show(&self.root, &self.kind, &self.classes)
    }

    /// This block holding what `view` shows.
    pub fn with(&self, view: &Value) -> Result<Block, String> {
        let mut b = Builder { classes: &self.classes, last: highest(&self.root) };
        let root = b.node(view, &self.kind, Some(&self.root))?;
        Ok(Block { root, ..self.clone() })
    }

    /// Every value that can be changed, by pointer below `base`: single values, and whole lists
    /// and maps.
    pub fn editable(&self, base: &str) -> Vec<(String, Type)> {
        let mut out = vec![];
        self.walk(&self.root, &self.kind, &mut base.to_string(), &mut out);
        out
    }

    fn walk(&self, n: &Node, t: &Type, p: &mut String, out: &mut Vec<(String, Type)>) {
        let t = if let Type::Maybe(t) = t { t } else { t };
        let mut below = |name: &str, n: &Node, t: &Type| {
            let len = p.len();
            p.push('/');
            p.push_str(&crate::tree::esc(name));
            self.walk(n, t, p, out);
            p.truncate(len);
        };
        match (n, t) {
            (Node::Null | Node::Seen(_) | Node::Bytes(_), _) | (_, Type::Absent) => return,
            (Node::Object { class, fields, .. }, _) => {
                for (f, (name, t)) in fields.iter().zip(&self.classes[class]) {
                    below(name, f, t);
                }
                return;
            }
            (Node::Fields(f), Type::Fields(types)) => {
                for (f, (name, t)) in f.iter().zip(types) {
                    below(name, f, t);
                }
                return;
            }
            (Node::List(l), Type::List(t)) => {
                for (i, x) in l.iter().enumerate() {
                    below(&i.to_string(), x, t);
                }
            }
            (Node::Map(m), Type::Map(_, t)) => {
                for (k, v) in m {
                    below(&key_text(k), v, t);
                }
            }
            (Node::Float(v), _) if !v.is_finite() => return,
            (Node::Double(v), _) if !v.is_finite() => return,
            _ => {}
        }
        out.push((p.clone(), t.clone()));
    }

    /// Whether a value can be stored as this type.
    pub fn fits(&self, v: &Value, t: &Type) -> Result<(), String> {
        Builder { classes: &self.classes, last: 0 }.node(v, t, None).map(|_| ())
    }
}

/// Builds the bytes of a small block, for tests here and in the formats that use it.
#[cfg(test)]
pub(crate) mod sample {
    use super::*;

    pub(crate) fn text(out: &mut Vec<u8>, s: &str) {
        put_bytes(out, s.as_bytes());
    }

    /// `classes`: name, then each field's name and the bytes of its type.
    pub(crate) fn block(classes: &[(&str, &[(&str, &[u8])])], objects: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        text(&mut out, "HXS");
        out.push(1);
        for (name, _) in classes {
            text(&mut out, name);
            out.extend([0, 5, 1, 2, 3, 4]);
        }
        out.push(0);
        let mut about = vec![];
        for (_, fields) in classes {
            about.extend([1, 1]);
            put_int(&mut about, fields.len() as i32 + 1);
            fields.iter().for_each(|f| text(&mut about, f.0));
            put_int(&mut about, fields.len() as i32 + 1);
            fields.iter().for_each(|f| about.extend(f.1));
        }
        put_int(&mut out, about.len() as i32);
        out.extend(about);
        out.extend(objects);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const INT: &[u8] = &[1];

    fn hero() -> Vec<u8> {
        // Text, a list of Item, a map from text to numbers, a number with a fraction, and a
        // structure with an optional text and a number.
        let items: &[u8] = &[9, 6, 5, b'I', b't', b'e', b'm'];
        let extra: &[u8] = &[10, 3, 4, 2, b'a', 0, 4, 4, 2, b'n', 0, 1];
        let hero = [("cells", INT), ("name", &[4][..]), ("items", items), ("seen", &[8, 4, 1]), ("time", &[2]), ("extra", extra)];
        let mut o = vec![1, 0x80];
        o.extend(300i32.to_le_bytes());
        sample::text(&mut o, "Hero");
        // Two items (numbers 2 and 3), and a mention of the hero in the second.
        o.push(3);
        o.push(2);
        sample::text(&mut o, "Sword");
        o.push(0);
        o.push(3);
        sample::text(&mut o, "Bow");
        o.push(1);
        o.push(2);
        sample::text(&mut o, "Prison");
        o.push(7);
        o.extend(0.1f32.to_le_bytes());
        // Only the number of the structure is there.
        o.extend([1, 9]);
        sample::block(&[("Hero", &hero), ("Item", &[("id", &[4]), ("owner", &[6, 5, b'H', b'e', b'r', b'o'])])], &o)
    }

    #[test]
    fn every_value_reads_by_name_and_writes_back() {
        let d = hero();
        let b = Block::parse(&d, "Hero").expect("reads");
        assert_eq!(b.write(), d);
        let v = b.view();
        assert_eq!(v, json!({"cells": 300, "name": "Hero", "items": [{"id": "Sword", "owner": null}, {"id": "Bow"}], "seen": {"Prison": 7}, "time": 0.1, "extra": {"a": null, "n": 9}}));
        assert_eq!(b.with(&v).unwrap().write(), d, "nothing changed");
        let p: Vec<String> = b.editable("").into_iter().map(|e| e.0).collect();
        for want in ["/cells", "/items", "/items/1/id", "/seen", "/seen/Prison", "/time", "/extra/n"] {
            assert!(p.iter().any(|x| x == want), "{want}");
        }
        assert!(!p.iter().any(|x| x.contains("owner")));
    }

    #[test]
    fn edits_read_back() {
        let b = Block::parse(&hero(), "Hero").unwrap();
        let mut v = b.view();
        v["cells"] = json!(5);
        v["name"] = json!("Beheaded");
        v["items"].as_array_mut().unwrap().push(json!({"id": "Whip", "owner": null}));
        v["seen"]["Ramparts"] = json!(-2);
        v["extra"]["a"] = json!("x");
        let out = b.with(&v).unwrap().write();
        let back = Block::parse(&out, "Hero").expect("reads again");
        assert_eq!(back.view(), v);
        let Node::Object { fields, .. } = &back.root else { panic!() };
        let Node::List(items) = &fields[2] else { panic!() };
        let numbers: Vec<i32> = items.iter().map(|i| if let Node::Object { uid, .. } = i { *uid } else { 0 }).collect();
        assert_eq!(numbers, [2, 3, 4], "a new object gets a number of its own");
        assert!(b.with(&json!({"cells": 3_000_000_000i64})).is_err());
        assert!(b.fits(&json!("text"), &Type::Int).is_err());
    }

    #[test]
    fn an_empty_optional_number_fits_in_a_list() {
        let b = Block::parse(&hero(), "Hero").unwrap();
        let t = Type::List(Box::new(Type::Fields(vec![("n".into(), Type::Maybe(Box::new(Type::Int)))])));
        assert!(b.fits(&json!([{"n": null}, {"n": 5}, {}]), &t).is_ok());
        assert!(b.fits(&json!([{"n": "x"}]), &t).is_err());
    }

    #[test]
    fn damaged_data_is_refused() {
        let d = hero();
        for n in 0..d.len() {
            assert!(Block::parse(&d[..n], "Hero").is_none(), "cut at {n}");
            let mut bad = d.clone();
            bad[n] ^= 0x55;
            Block::parse(&bad, "Hero");
        }
        assert!(Block::parse(&d, "Nobody").is_none());
    }
}
