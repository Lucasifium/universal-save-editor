//! Apple property lists (binary `bplist00` and XML), used by Mac/iOS ports and some
//! Unity games. Types are preserved: an Integer stays an Integer, a Real stays a Real.

use crate::tree::{child, int_in, num, Backend, TreeDoc};
use plist::Value as P;
use serde_json::{Map, Value};
use std::collections::HashMap;

#[derive(Clone, Debug)]
enum Seg {
    Key(String),
    Idx(usize),
}

#[derive(Clone, Debug)]
struct PlistBackend {
    raw: Vec<u8>,
    tree: P,
    binary: bool,
    paths: Vec<Vec<Seg>>,
}

fn get_mut<'a>(v: &'a mut P, path: &[Seg]) -> Option<&'a mut P> {
    let mut cur = v;
    for s in path {
        cur = match (cur, s) {
            (P::Dictionary(d), Seg::Key(k)) => d.get_mut(k)?,
            (P::Array(a), Seg::Idx(i)) => a.get_mut(*i)?,
            _ => return None,
        };
    }
    Some(cur)
}

/// The value at `path`, without copying the document (asked for every edited value).
fn get<'a>(v: &'a P, path: &[Seg]) -> Option<&'a P> {
    path.iter().try_fold(v, |cur, s| match (cur, s) {
        (P::Dictionary(d), Seg::Key(k)) => d.get(k),
        (P::Array(a), Seg::Idx(i)) => a.get(*i),
        _ => None,
    })
}

/// Convert an edited value back to the plist type it had originally.
fn convert(orig: &P, v: &Value) -> Result<P, String> {
    Ok(match orig {
        P::Boolean(_) => P::Boolean(v.as_bool().ok_or(problem!(OnOff))?),
        P::String(_) => P::String(v.as_str().ok_or(problem!(Text))?.to_string()),
        P::Real(_) => P::Real(v.as_f64().ok_or(problem!(Number))?),
        P::Integer(i) if i.as_signed().is_none() => {
            let n = int_in(v, 0, u64::MAX as i128, "this number")?;
            P::Integer((n as u64).into())
        }
        P::Integer(_) => {
            let n = int_in(v, i64::MIN as i128, i64::MAX as i128, "this number")?;
            P::Integer((n as i64).into())
        }
        _ => return Err(problem!(Fixed).into()),
    })
}

impl Backend for PlistBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let mut tree = self.tree.clone();
        for (id, v) in changes {
            let slot = get_mut(&mut tree, &self.paths[*id]).ok_or(problem!(Lost, "couldn't locate an edited value"))?;
            *slot = convert(slot, v)?;
        }
        let mut out = Vec::new();
        if self.binary {
            tree.to_writer_binary(&mut out).map_err(|e| e.to_string())?;
        } else {
            tree.to_writer_xml(&mut out).map_err(|e| e.to_string())?;
        }
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let orig = get(&self.tree, &self.paths[leaf]).ok_or(problem!(Lost, "missing value"))?;
        convert(orig, v).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct B {
    paths: Vec<Vec<Seg>>,
    editable: HashMap<String, usize>,
}

impl B {
    fn view(&mut self, v: &P, ptr: &str, path: &mut Vec<Seg>) -> Value {
        let leaf = |b: &mut Self, path: &[Seg], out: Value| {
            b.editable.insert(ptr.to_string(), b.paths.len());
            b.paths.push(path.to_vec());
            out
        };
        match v {
            P::Dictionary(d) => {
                let mut m = Map::new();
                for (k, c) in d.iter() {
                    path.push(Seg::Key(k.clone()));
                    m.insert(k.clone(), self.view(c, &child(ptr, k), path));
                    path.pop();
                }
                Value::Object(m)
            }
            P::Array(a) => Value::Array(
                a.iter()
                    .enumerate()
                    .map(|(i, c)| {
                        path.push(Seg::Idx(i));
                        let r = self.view(c, &format!("{ptr}/{i}"), path);
                        path.pop();
                        r
                    })
                    .collect(),
            ),
            P::Boolean(b) => leaf(self, path, Value::Bool(*b)),
            P::String(s) => leaf(self, path, Value::String(s.clone())),
            P::Real(f) => leaf(self, path, num(*f)),
            P::Integer(i) => {
                let n = i.as_signed().map(Value::from).or_else(|| i.as_unsigned().map(Value::from)).unwrap_or(Value::Null);
                leaf(self, path, n)
            }
            P::Date(d) => Value::String(format!("{d:?}")),
            P::Data(d) => Value::String(format!("<{} bytes of data>", d.len())),
            P::Uid(u) => Value::String(format!("<uid {}>", u.get())),
            _ => Value::Null,
        }
    }
}

const MAX_DEPTH: usize = 200;

/// The library reads lists inside lists with no limit, and a damaged file can nest deep enough
/// to run out of stack space.
fn too_deep(d: &[u8]) -> bool {
    if d.starts_with(b"bplist") {
        return Binary::new(d).is_some_and(|b| b.size(b.root, 0, &mut HashMap::new()).is_none());
    }
    let (mut depth, mut i) = (0usize, 0);
    let xml = d.iter().find(|b| !b.is_ascii_whitespace()).is_some_and(|&b| b == b'<' || b == 0xEF);
    while i < d.len() {
        let rest = &d[i..];
        if xml {
            if rest.starts_with(b"<array>") || rest.starts_with(b"<dict>") {
                depth += 1;
            } else if rest.starts_with(b"</array>") || rest.starts_with(b"</dict>") {
                depth = depth.saturating_sub(1);
            }
        } else {
            match d[i] {
                b'"' => {
                    // To the closing quote.
                    i += 1;
                    while i < d.len() && d[i] != b'"' {
                        i += if d[i] == b'\\' { 2 } else { 1 };
                    }
                }
                b'{' | b'(' => depth += 1,
                b'}' | b')' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        if depth > MAX_DEPTH {
            return true;
        }
        i += 1;
    }
    false
}

/// The object table of a binary property list, enough to follow its lists.
struct Binary<'a> {
    d: &'a [u8],
    offsets: &'a [u8],
    offset_size: usize,
    ref_size: usize,
    root: u64,
}

impl<'a> Binary<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        let t = d.get(d.len().checked_sub(32)?..)?;
        let word = |i: usize| usize::try_from(big(&t[i..i + 8])).ok();
        let (offset_size, ref_size) = (t[6] as usize, t[7] as usize);
        if !(1..=8).contains(&offset_size) || !(1..=8).contains(&ref_size) {
            return None;
        }
        let from = word(24)?;
        let offsets = d.get(from..from.checked_add(word(8)?.checked_mul(offset_size)?)?)?;
        Some(Binary { d, offsets, offset_size, ref_size, root: big(&t[16..24]) })
    }

    /// How many values object `id` comes to written out in full (a list can be used in several
    /// places). `None` when it nests too deeply, or comes to far more than a file this size holds.
    fn size(&self, id: u64, depth: usize, known: &mut HashMap<u64, (u64, usize)>) -> Option<(u64, usize)> {
        if let Some(&(n, h)) = known.get(&id) {
            return (depth + h <= MAX_DEPTH).then_some((n, h));
        }
        if depth > MAX_DEPTH {
            return None;
        }
        let (mut n, mut height) = (1u64, 0);
        for c in self.children(id).unwrap_or_default() {
            let (cn, ch) = self.size(c, depth + 1, known)?;
            n = n.saturating_add(cn);
            height = height.max(ch + 1);
            if n > (self.d.len() as u64).saturating_mul(64) {
                return None;
            }
        }
        known.insert(id, (n, height));
        Some((n, height))
    }

    fn children(&self, id: u64) -> Option<Vec<u64>> {
        let i = usize::try_from(id).ok()?.checked_mul(self.offset_size)?;
        let mut at = usize::try_from(big(self.offsets.get(i..i.checked_add(self.offset_size)?)?)).ok()?;
        let marker = *self.d.get(at)?;
        at += 1;
        let per = match marker >> 4 {
            0xA | 0xC => 1,
            0xD => 2,
            _ => return None,
        };
        let mut n = usize::from(marker & 15);
        if n == 15 {
            let size = 1usize << (self.d.get(at)? & 15).min(3);
            n = usize::try_from(big(self.d.get(at + 1..at + 1 + size)?)).ok()?;
            at += 1 + size;
        }
        let refs = self.d.get(at..at.checked_add(n.checked_mul(per)?.checked_mul(self.ref_size)?)?)?;
        Some(refs.chunks_exact(self.ref_size).map(big).collect())
    }
}

/// A big-endian number of up to 8 bytes.
fn big(b: &[u8]) -> u64 {
    b.iter().fold(0, |n, &b| n << 8 | u64::from(b))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if too_deep(d) {
        return Err(problem!(Layout, "nested too deeply").into());
    }
    let tree = P::from_reader(std::io::Cursor::new(d)).map_err(|e| e.to_string())?;
    if !matches!(tree, P::Dictionary(_) | P::Array(_)) {
        return Err(problem!(OtherFile, "not a property list document").into());
    }
    let binary = d.starts_with(b"bplist");
    let mut b = B { paths: vec![], editable: HashMap::new() };
    let view = b.view(&tree, "", &mut vec![]);
    let name = if binary { "Property list (binary)" } else { "Property list (XML)" };
    let backend = PlistBackend { raw: d.to_vec(), tree, binary, paths: b.paths };
    Ok(TreeDoc::new(view, b.editable, name, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A binary list of `n` objects, each a list that holds the next one `times` times.
    fn chain(n: u16, times: u8) -> Vec<u8> {
        let (mut d, mut offsets) = (b"bplist00".to_vec(), vec![]);
        for i in 0..n {
            offsets.extend((d.len() as u32).to_be_bytes());
            if i + 1 == n {
                d.push(0x09);
            } else {
                d.push(0xA0 | times);
                (0..times).for_each(|_| d.extend((i + 1).to_be_bytes()));
            }
        }
        let at = d.len() as u64;
        d.extend(offsets);
        d.extend([0, 0, 0, 0, 0, 0, 4, 2]);
        d.extend(u64::from(n).to_be_bytes());
        d.extend(0u64.to_be_bytes());
        d.extend(at.to_be_bytes());
        d
    }

    #[test]
    fn a_binary_list_that_grows_without_end_is_refused() {
        assert!(parse(&chain(20, 1)).is_ok());
        assert!(parse(&chain(60_000, 1)).is_err(), "nested 60,000 deep");
        assert!(parse(&chain(60, 2)).is_err(), "2^60 values");
    }
}
