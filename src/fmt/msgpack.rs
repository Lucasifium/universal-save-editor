//! MessagePack saves. There's no magic number, so a file is only accepted when the
//! whole of it decodes to a single map with text keys.

use crate::tree::{child, int_in, num, unique_key, Backend, Patches, TreeDoc};
use rmpv::Value as M;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// The fewest zeros after the data that count as filling the file up.
const FILL: usize = 8;

#[derive(Clone, Debug)]
struct MsgpackBackend {
    raw: Vec<u8>,
    /// Where the data ends; anything after it is zeros that fill the file up.
    end: usize,
    /// The editable values: what each holds and where it is in the file.
    leaves: Vec<(M, usize, usize)>,
}

/// Collects where each plain value under `at` starts and ends, in the order `B::view` meets
/// them (names of map entries are passed over). Returns the end.
pub(super) fn spans(d: &[u8], at: usize, name: bool, out: &mut Vec<(usize, usize)>) -> Option<usize> {
    let big = |from: usize, n: usize| d.get(from..from.checked_add(n)?).map(|b| b.iter().fold(0usize, |v, &b| v << 8 | usize::from(b)));
    // A value of `n` bytes after its head, a list of `n` values, or a map of `n` pairs.
    enum Shape {
        Plain(usize),
        List(usize),
        Map(usize),
    }
    use Shape::{List, Map, Plain};
    let b = *d.get(at)?;
    let (head, shape) = match b {
        0x00..=0x7f | 0xc0..=0xc3 | 0xe0..=0xff => (1, Plain(0)),
        0x80..=0x8f => (1, Map(usize::from(b & 15))),
        0x90..=0x9f => (1, List(usize::from(b & 15))),
        0xa0..=0xbf => (1, Plain(usize::from(b & 31))),
        // bin 8/16/32, ext 8/16/32 (with a type byte), str 8/16/32
        0xc4..=0xc6 => (1 + (1 << (b - 0xc4)), Plain(big(at + 1, 1 << (b - 0xc4))?)),
        0xc7..=0xc9 => (2 + (1 << (b - 0xc7)), Plain(big(at + 1, 1 << (b - 0xc7))?)),
        0xd9..=0xdb => (1 + (1 << (b - 0xd9)), Plain(big(at + 1, 1 << (b - 0xd9))?)),
        0xca | 0xce | 0xd2 => (1, Plain(4)),
        0xcb | 0xcf | 0xd3 => (1, Plain(8)),
        0xcc | 0xd0 => (1, Plain(1)),
        0xcd | 0xd1 => (1, Plain(2)),
        0xd4..=0xd8 => (2, Plain(1 << (b - 0xd4))),
        0xdc | 0xdd => (1 + (2 << (b - 0xdc)), List(big(at + 1, 2 << (b - 0xdc))?)),
        0xde | 0xdf => (1 + (2 << (b - 0xde)), Map(big(at + 1, 2 << (b - 0xde))?)),
    };
    let mut pos = at + head;
    match shape {
        Plain(n) => {
            pos = pos.checked_add(n).filter(|&p| p <= d.len())?;
            if !name {
                out.push((at, pos));
            }
        }
        List(n) => {
            for _ in 0..n {
                pos = spans(d, pos, name, out)?;
            }
        }
        Map(n) => {
            for _ in 0..n {
                pos = spans(d, pos, true, out)?;
                pos = spans(d, pos, name, out)?;
            }
        }
    }
    Some(pos)
}

fn convert(orig: &M, v: &Value) -> Result<M, String> {
    Ok(match orig {
        M::Boolean(_) => M::Boolean(v.as_bool().ok_or(problem!(OnOff))?),
        M::String(_) => M::from(v.as_str().ok_or(problem!(Text))?),
        M::F32(_) => M::F32(v.as_f64().ok_or(problem!(Number))? as f32),
        M::F64(_) => M::F64(v.as_f64().ok_or(problem!(Number))?),
        M::Integer(_) => {
            let n = int_in(v, i64::MIN as i128, u64::MAX as i128, "this number")?;
            if n < 0 { M::from(n as i64) } else { M::from(n as u64) }
        }
        _ => return Err(problem!(Fixed).into()),
    })
}

/// The integer `n` in the form the game used (`head` is the first byte it wrote), when it fits:
/// a game that reads a field as 32 bits wants all four bytes also for a small number.
fn same_width(head: u8, n: i128) -> Option<Vec<u8>> {
    let size = match head {
        0xcc..=0xcf => 1usize << (head - 0xcc),
        0xd0..=0xd3 => 1 << (head - 0xd0),
        _ => return None,
    };
    let bits = 8 * size as u32;
    let fits = if head < 0xd0 { (0..1i128 << bits).contains(&n) } else { (-(1i128 << (bits - 1))..1i128 << (bits - 1)).contains(&n) };
    fits.then(|| [&[head], &n.to_be_bytes()[16 - size..]].concat())
}

impl Backend for MsgpackBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        // In place, so everything else keeps the exact bytes the game wrote.
        let mut p = Patches::default();
        for (id, v) in changes {
            let (was, start, end) = &self.leaves[*id];
            let mut b = vec![];
            let now = convert(was, v)?;
            match now.as_u64().map(i128::from).or_else(|| now.as_i64().map(i128::from)).and_then(|n| same_width(self.raw[*start], n)) {
                Some(kept) => b = kept,
                None => rmpv::encode::write_value(&mut b, &now).map_err(|e| e.to_string())?,
            }
            p.add(*start, *end, b);
        }
        let mut out = p.apply(&self.raw[..self.end])?;
        // A file of a fixed size, filled up with zeros, keeps its size.
        if self.end < self.raw.len() {
            if out.len() + FILL > self.raw.len() {
                return Err(problem!(WontFit, "the edited data no longer fits in this save").into());
            }
            out.resize(self.raw.len(), 0);
        }
        Ok(out)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if matches!(self.leaves[leaf].0, M::F32(_)) {
            crate::tree::round_f32(v)
        } else {
            v
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        convert(&self.leaves[leaf].0, v).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn key_text(k: &M) -> String {
    match k {
        M::String(s) => s.as_str().unwrap_or("?").to_string(),
        other => other.to_string(),
    }
}

struct B {
    /// Each editable value, with its place among all the plain values (see `spans`).
    leaves: Vec<(M, usize)>,
    plain: usize,
    editable: HashMap<String, usize>,
}

impl B {
    fn view(&mut self, v: &M, ptr: &str) -> Value {
        let nth = self.plain;
        if !matches!(v, M::Array(_) | M::Map(_)) {
            self.plain += 1;
        }
        let leaf = |b: &mut Self, out: Value| {
            b.editable.insert(ptr.to_string(), b.leaves.len());
            b.leaves.push((v.clone(), nth));
            out
        };
        match v {
            M::Nil => Value::Null,
            M::Boolean(b) => leaf(self, Value::Bool(*b)),
            M::Integer(i) => leaf(self, i.as_i64().map(Value::from).or_else(|| i.as_u64().map(Value::from)).unwrap_or(Value::Null)),
            M::F32(f) => leaf(self, crate::tree::f32_value(*f)),
            M::F64(f) => leaf(self, num(*f)),
            M::String(s) => match s.as_str() {
                Some(t) => leaf(self, Value::String(t.to_string())),
                None => Value::String("<invalid text>".into()),
            },
            M::Binary(b) => Value::String(format!("<{} bytes of data>", b.len())),
            M::Ext(t, b) => Value::String(format!("<extension {t}: {} bytes>", b.len())),
            M::Array(a) => Value::Array(
                a.iter()
                    .enumerate()
                    .map(|(i, c)| self.view(c, &format!("{ptr}/{i}")))
                    .collect(),
            ),
            M::Map(m) => {
                let mut out = Map::new();
                for (k, c) in m {
                    let key = unique_key(&out, &key_text(k));
                    let r = self.view(c, &child(ptr, &key));
                    out.insert(key, r);
                }
                Value::Object(out)
            }
        }
    }
}

/// Reads one MessagePack value. Saves nest a few levels deep, and a file that only looks like
/// MessagePack must not nest far enough to use up the stack.
pub(crate) fn read(rd: &mut &[u8]) -> Result<M, rmpv::decode::Error> {
    rmpv::decode::read_value_with_max_depth(rd, MAX_DEPTH)
}

const MAX_DEPTH: usize = 128;

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut rd = d;
    let tree = read(&mut rd).map_err(|e| e.to_string())?;
    let end = d.len() - rd.len();
    let filled = rd.is_empty() || (rd.len() >= FILL && rd.iter().all(|&b| b == 0));
    let strict = filled && matches!(&tree, M::Map(m) if m.len() >= 2 && m.iter().all(|(k, _)| k.is_str()));
    if !strict {
        return Err(problem!(OtherFile, "not a MessagePack document").into());
    }
    let mut at = vec![];
    spans(d, 0, false, &mut at).filter(|&e| e == end).ok_or(problem!(OtherFile, "not a MessagePack document"))?;
    let mut b = B { leaves: vec![], plain: 0, editable: HashMap::new() };
    let view = b.view(&tree, "");
    let leaves = b.leaves.into_iter().map(|(v, n)| at.get(n).map(|&(s, e)| (v, s, e))).collect::<Option<_>>().ok_or(problem!(OtherFile, "not a MessagePack document"))?;
    let backend = MsgpackBackend { raw: d.to_vec(), end, leaves };
    Ok(TreeDoc::new(view, b.editable, "MessagePack", Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_nested_too_deep_is_refused_without_using_up_the_stack() {
        // Maps of two text keys, each holding the next: what a packed save can look like by chance.
        let mut raw = [0x82, 0xa1, b'a', 0x01, 0xa1, b'b'].repeat(5000);
        raw.push(0xc0);
        assert!(parse(&raw).is_err());
        crate::formats::decode_with(&raw, &crate::formats::Options::for_path(std::path::Path::new("save.dsv")));
    }

    #[test]
    fn a_filled_up_file_keeps_its_size_and_its_number_forms() {
        // {"a": int32 0, "b": uint8 0} and zeros up to 32 bytes.
        let mut raw = vec![0x82, 0xa1, b'a', 0xd2, 0, 0, 0, 0, 0xa1, b'b', 0xcc, 0];
        let data = raw.len();
        raw.resize(32, 0);
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/a", Value::from(5)).unwrap();
        doc.set("/b", Value::from(300)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), 32);
        assert_eq!(out[..data + 1], [0x82, 0xa1, b'a', 0xd2, 0, 0, 0, 5, 0xa1, b'b', 0xcd, 1, 0x2c]);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert!(parse(&raw[..data + 3]).is_err(), "a few zeros are not a filled-up file");
    }

    #[test]
    fn round_trip() {
        let tree = M::Map(vec![
            (M::from("gold"), M::from(1500)),
            (M::from("name"), M::from("Ash")),
            (M::from("speed"), M::F32(1.5)),
            (M::from("flags"), M::Array(vec![M::Boolean(true), M::Boolean(false)])),
        ]);
        let mut raw = Vec::new();
        rmpv::encode::write_value(&mut raw, &tree).unwrap();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/gold", Value::from(70000)).unwrap();
        doc.set("/flags/1", Value::Bool(true)).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/gold").unwrap(), 70000);
        assert_eq!(again.view.pointer("/flags/1").unwrap(), true);
        assert!(parse(b"\x93\x01\x02\x03").is_err(), "a bare array isn't accepted");
    }

    /// Games may write a small number in a wide form, and every kind of value the format has;
    /// an edit leaves all of that as it was.
    #[test]
    fn an_edit_leaves_the_rest_of_the_file_alone() {
        let mut raw = vec![0xde, 0, 16]; // a map of 16, in the 16-bit form
        let mut entry = |k: &str, v: &[u8]| {
            raw.push(0xa0 | k.len() as u8);
            raw.extend(k.as_bytes());
            raw.extend(v);
        };
        entry("wide", &[0xd2, 0, 0, 0, 5]);
        entry("u8", &[0xcc, 7]);
        entry("i16", &[0xd1, 0xff, 0xff]);
        entry("u64", &[0xcf, 0, 0, 0, 0, 0, 0, 0, 9]);
        entry("f64", &[0xcb, 0x3f, 0xf0, 0, 0, 0, 0, 0, 0]);
        entry("nil", &[0xc0]);
        entry("bin", &[0xc4, 2, 1, 2]);
        entry("bin16", &[0xc5, 0, 1, 1]);
        entry("ext", &[0xc7, 3, 1, 1, 2, 3]);
        entry("fix", &[0xd7, 0xff, 1, 2, 3, 4, 5, 6, 7, 8]);
        entry("str8", &[0xd9, 2, b'h', b'i']);
        entry("str32", &[0xdb, 0, 0, 0, 1, b'x']);
        entry("list", &[0xdd, 0, 0, 0, 2, 1, 0x81, 0xa1, b'k', 0xc3]);
        entry("map", &[0xdf, 0, 0, 0, 1, 0x92, 1, 2, 0xff]);
        entry("neg", &[0xe0]);
        entry("gold", &[0xd2, 0, 0, 0, 1]);
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        for (p, v) in [("/gold", Value::from(2)), ("/list/1/k", Value::Bool(false)), ("/neg", Value::from(-1)), ("/str8", "yo".into())] {
            doc.set(p, v).unwrap();
        }
        let mut want = raw.clone();
        let n = want.len();
        want[n - 1] = 2;
        let put = |want: &mut Vec<u8>, old: &[u8], new: &[u8]| {
            let at = want.windows(old.len()).position(|w| w == old).unwrap();
            want.splice(at..at + old.len(), new.iter().copied());
        };
        put(&mut want, &[0xa1, b'k', 0xc3], &[0xa1, b'k', 0xc2]);
        put(&mut want, &[b'g', 0xe0], &[b'g', 0xff]);
        put(&mut want, &[0xd9, 2, b'h', b'i'], &[0xa2, b'y', b'o']);
        assert_eq!(doc.to_bytes().unwrap(), want);
    }
}
