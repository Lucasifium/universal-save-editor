//! Values kept as text at known places in a file (Enclave, Disciples III): each one is replaced
//! by its new text, whatever its length, and everything else stays as it was.

use crate::tree::{int_in, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum What {
    /// A whole number from the first to the last.
    Number(i64, i64),
    /// 0 or 1, shown as a switch.
    Switch,
    /// Shown as a switch: the texts for off and on.
    Flag(String, String),
    /// The texts the file can hold and the names shown for them.
    Choice(Vec<(String, &'static str)>),
}

#[derive(Clone, Debug)]
struct Spot {
    /// Every place the value is written.
    at: Vec<Range<usize>>,
    what: What,
}

/// What is written for a new text at a place: the bytes to replace, and what comes there.
pub type Put = fn(&Range<usize>, &str) -> (Range<usize>, Vec<u8>);
/// Turns the finished readable bytes into the file.
pub type Seal = fn(Vec<u8>) -> Vec<u8>;

pub fn put_text(at: &Range<usize>, text: &str) -> (Range<usize>, Vec<u8>) {
    (at.clone(), text.as_bytes().to_vec())
}

#[derive(Clone, Debug)]
struct Spots {
    raw: Vec<u8>,
    plain: Vec<u8>,
    spots: Vec<Spot>,
    put: Put,
    seal: Seal,
}

impl Backend for Spots {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut edits: Vec<(Range<usize>, Vec<u8>)> = vec![];
        for (leaf, v) in changes {
            let l = &self.spots[*leaf];
            let text = match (&l.what, v) {
                (What::Switch, Value::Bool(b)) => u8::from(*b).to_string(),
                (What::Flag(off, on), Value::Bool(b)) => if *b { on } else { off }.clone(),
                (What::Number(lo, hi), v) => int_in(v, (*lo).into(), (*hi).into(), "This number")?.to_string(),
                (What::Choice(all), Value::String(s)) => all.iter().find(|(_, shown)| shown == s).ok_or("This isn't one of the choices")?.0.clone(),
                _ => return Err("This value doesn't fit here".into()),
            };
            edits.extend(l.at.iter().map(|at| (self.put)(at, &text)));
        }
        if edits.is_empty() {
            return Ok(self.raw.clone());
        }
        edits.sort_by_key(|(at, _)| at.start);
        let (mut out, mut from) = (vec![], 0);
        for (at, text) in edits {
            out.extend(self.plain.get(from..at.start).ok_or("Two values share a place in the file")?);
            out.extend(text);
            from = at.end;
        }
        out.extend(&self.plain[from..]);
        Ok((self.seal)(out))
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match &self.spots[leaf].what {
            What::Number(lo, hi) => int_in(v, (*lo).into(), (*hi).into(), "This number").map(|_| ()),
            What::Switch | What::Flag(..) if v.is_boolean() => Ok(()),
            What::Choice(all) if all.iter().any(|(_, shown)| v == shown) => Ok(()),
            _ => Err("This isn't one of the choices".into()),
        }
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        match &self.spots[leaf].what {
            What::Choice(all) => Some(Arc::new(all.iter().map(|(_, shown)| (*shown).to_owned()).collect())),
            _ => None,
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The values of a screen, and where the ones that can be edited are.
#[derive(Default)]
pub struct Screen {
    pub root: Map<String, Value>,
    editable: HashMap<String, usize>,
    spots: Vec<Spot>,
}

impl Screen {
    pub fn spot(&mut self, ptr: String, at: Vec<Range<usize>>, what: What) {
        self.editable.insert(ptr, self.spots.len());
        self.spots.push(Spot { at, what });
    }
    pub fn finish(self, kind: &str, raw: &[u8], plain: Vec<u8>, put: Put, seal: Seal) -> TreeDoc {
        let backend = Spots { raw: raw.to_vec(), plain, spots: self.spots, put, seal };
        TreeDoc::new(Value::Object(self.root), self.editable, kind, Box::new(backend))
    }
}

/// The whole number a text holds, if writing it again gives the same text.
pub fn number(d: &[u8]) -> Option<i64> {
    let s = std::str::from_utf8(d).ok()?;
    s.parse().ok().filter(|n: &i64| n.to_string() == s)
}
