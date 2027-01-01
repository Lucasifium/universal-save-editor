//! Saves that keep their values as plain text. A reader points at the numbers it knows and only
//! the text of a changed one is rewritten, so the rest of the file stays byte for byte the same.

use super::fields::{is_open, most_as_text, Wrap};
use crate::tree::{child, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ops::Range;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Whole(i64, i64),
    /// Lowest, highest and the number of decimals the game writes.
    Decimal(f64, f64, usize),
    /// A whole number written with this many decimals.
    Padded(i64, i64, usize),
    /// Off and on as `0` and `1`.
    Tick,
    /// Off and on as `false` and `true`.
    Flag,
    /// One bit of a number that is written with this many decimals.
    Bit(u32, usize),
    /// A piece of text that is there or not; it is kept in front of `around`.
    Piece,
}

#[derive(Clone, Debug)]
struct Leaf {
    at: Range<usize>,
    kind: Kind,
    /// Where the length of the text stands as a 32-bit number, for saves that count their text.
    count: Option<usize>,
    /// What to write around the text of a value the save left out.
    around: Option<(String, String)>,
}

#[derive(Clone, Debug)]
struct Text {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    /// Second places of a value: the leaf, and where the same number is written again.
    copies: Vec<(usize, Range<usize>)>,
    /// The file the text was taken from, and what puts it back in there.
    outer: Option<(Vec<u8>, Wrap)>,
}

impl Backend for Text {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let mut bits: Vec<(Range<usize>, u32, usize)> = vec![];
        for (id, v) in changes {
            self.check(*id, v)?;
            let leaf = &self.leaves[*id];
            let text = match leaf.kind {
                Kind::Whole(low, high) => crate::tree::int_in(v, low.into(), most_as_text(high).into(), "This")?.to_string(),
                Kind::Decimal(_, _, places) => format!("{:.places$}", v.as_f64().unwrap_or_default()),
                Kind::Padded(low, high, places) => format!("{:.places$}", crate::tree::int_in(v, low.into(), most_as_text(high).into(), "This")? as f64),
                Kind::Tick => u8::from(v == &Value::Bool(true)).to_string(),
                Kind::Flag => (v == &Value::Bool(true)).to_string(),
                Kind::Piece => {
                    let text = leaf.around.as_ref().filter(|_| v == &Value::Bool(true)).map_or("", |a| &a.0);
                    p.add(leaf.at.start, leaf.at.end, text.as_bytes().to_vec());
                    continue;
                }
                Kind::Bit(bit, places) => {
                    let at = bits.iter().position(|b| b.0 == leaf.at).unwrap_or_else(|| {
                        bits.push((leaf.at.clone(), number::<f64>(&self.raw, &leaf.at).unwrap_or_default() as u32, places));
                        bits.len() - 1
                    });
                    let all = &mut bits[at].1;
                    *all = if v == &Value::Bool(true) { *all | bit } else { *all & !bit };
                    continue;
                }
            };
            for (_, at) in self.copies.iter().filter(|c| c.0 == *id) {
                p.add(at.start, at.end, text.clone().into_bytes());
            }
            let text = match &leaf.around {
                Some((before, after)) => format!("{before}{text}{after}"),
                None => text,
            };
            if let Some(at) = leaf.count {
                p.add(at, at + 4, (text.len() as u32).to_le_bytes().to_vec());
            }
            p.add(leaf.at.start, leaf.at.end, text.into_bytes());
        }
        for (at, all, places) in bits {
            p.add(at.start, at.end, format!("{:.places$}", f64::from(all)).into_bytes());
        }
        let text = p.apply(&self.raw)?;
        Ok(match &self.outer {
            Some((file, _)) if text == self.raw => file.clone(),
            Some((file, put)) => {
                let out = put(file, &text);
                if out.is_empty() {
                    return Err(problem!(Repack, "The edited save could not be put back into its file").into());
                }
                out
            }
            None => text,
        })
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match (self.leaves[leaf].kind, v.as_f64()) {
            (Kind::Decimal(_, _, places), Some(n)) => {
                let unit = 10f64.powi(places as i32);
                crate::tree::num((n * unit).round() / unit)
            }
            _ => v,
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match self.leaves[leaf].kind {
            Kind::Whole(low, high) | Kind::Padded(low, high, _) => crate::tree::int_in(v, low.into(), most_as_text(high).into(), "This").map(|_| ()),
            Kind::Decimal(low, high, _) if v.as_f64().is_some_and(|n| (low..=high).contains(&n)) => Ok(()),
            Kind::Decimal(low, high, _) => Err(format!("this must be a number from {low} to {high}")),
            Kind::Tick | Kind::Flag | Kind::Bit(..) | Kind::Piece if v.is_boolean() => Ok(()),
            Kind::Tick | Kind::Flag | Kind::Bit(..) | Kind::Piece => Err(problem!(OnOff).into()),
        }
    }
    fn no_known_limit(&self, leaf: usize) -> bool {
        matches!(self.leaves[leaf].kind, Kind::Whole(_, hi) | Kind::Padded(_, hi, _) if is_open(hi))
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn number<T: std::str::FromStr>(d: &[u8], at: &Range<usize>) -> Option<T> {
    std::str::from_utf8(d.get(at.clone())?).ok()?.trim().parse().ok()
}

pub struct TextValues<'a> {
    raw: &'a [u8],
    view: Map<String, Value>,
    leaves: Vec<Leaf>,
    copies: Vec<(usize, Range<usize>)>,
    editable: HashMap<String, usize>,
    outer: Option<(Vec<u8>, Wrap)>,
}

/// The text between `before` and `after`, looking from `from` on. A line's `\r` is not part of it.
pub fn between(d: &[u8], from: usize, before: &str, after: u8) -> Option<Range<usize>> {
    let start = from + memchr::memmem::find(d.get(from..)?, before.as_bytes())? + before.len();
    let end = start + memchr::memchr(after, &d[start..])?;
    Some(start..if d[start..end].ends_with(b"\r") { end - 1 } else { end })
}

/// The value of an XML attribute in `tag`, which has a line break or a space in front.
pub fn quoted(d: &[u8], tag: &Range<usize>, name: &str) -> Option<Range<usize>> {
    let mut from = tag.start;
    while let Some(at) = between(&d[..tag.end], from, &format!("{name}=\""), b'"') {
        if d[at.start - name.len() - 3].is_ascii_whitespace() {
            return Some(at);
        }
        from = at.end;
    }
    None
}

impl<'a> TextValues<'a> {
    pub fn new(raw: &'a [u8]) -> Self {
        Self { raw, view: Map::new(), leaves: vec![], copies: vec![], editable: HashMap::new(), outer: None }
    }

    fn put(&mut self, path: &[&str], v: Value) -> String {
        let (mut map, mut ptr) = (&mut self.view, String::new());
        let (last, groups) = path.split_last().expect("a value needs a name");
        for g in groups {
            ptr = child(&ptr, g);
            map = map.entry(g.to_string()).or_insert_with(|| Map::new().into()).as_object_mut().expect("a group holds values");
        }
        map.insert(last.to_string(), v);
        child(&ptr, last)
    }

    /// Shows a value that can't be changed.
    pub fn show(&mut self, path: &[&str], v: impl Into<Value>) {
        self.put(path, v.into());
    }

    fn edit(&mut self, path: &[&str], v: Value, leaf: Leaf) {
        let ptr = self.put(path, v);
        self.editable.insert(ptr, self.leaves.len());
        self.leaves.push(leaf);
    }

    fn whole_at(&mut self, path: &[&str], at: Option<Range<usize>>, low: i64, high: i64, count: Option<usize>) {
        let Some((at, n)) = at.and_then(|at| Some((at.clone(), number::<i64>(self.raw, &at)?))) else { return };
        if (low..=high).contains(&n) {
            self.edit(path, n.into(), Leaf { at, kind: Kind::Whole(low, high), count, around: None });
        } else {
            self.show(path, n);
        }
    }

    /// A whole number. One that is outside the limits already is only shown, a missing one is left out.
    pub fn whole(&mut self, path: &[&str], at: Option<Range<usize>>, low: i64, high: i64) {
        self.whole_at(path, at, low, high, None);
    }

    /// A whole number whose text has its length in the four bytes before it.
    pub fn counted(&mut self, path: &[&str], at: Option<Range<usize>>, low: i64, high: i64) {
        let count = at.as_ref().and_then(|at| at.start.checked_sub(4));
        self.whole_at(path, at, low, high, count);
    }

    /// Like `whole`, for a number the game writes with `places` decimals.
    pub fn decimal(&mut self, path: &[&str], at: Option<Range<usize>>, low: f64, high: f64, places: usize) {
        let Some((at, n)) = at.and_then(|at| Some((at.clone(), number::<f64>(self.raw, &at)?))) else { return };
        let v = crate::tree::num(n);
        if (low..=high).contains(&n) {
            self.edit(path, v, Leaf { at, kind: Kind::Decimal(low, high, places), count: None, around: None });
        } else {
            self.show(path, v);
        }
    }

    /// A whole number the game writes with `places` decimals.
    pub fn padded(&mut self, path: &[&str], at: Option<Range<usize>>, low: i64, high: i64, places: usize) {
        let Some((at, n)) = at.and_then(|at| Some((at.clone(), number::<f64>(self.raw, &at)?))) else { return };
        if n.fract() == 0.0 && (low as f64..=high as f64).contains(&n) {
            self.edit(path, (n as i64).into(), Leaf { at, kind: Kind::Padded(low, high, places), count: None, around: None });
        } else {
            self.show(path, crate::tree::num(n));
        }
    }

    /// A number the save left out because it is zero. It gets `before` and `after` around it at `at`.
    pub fn missing(&mut self, path: &[&str], at: usize, around: (String, String), low: i64, high: i64, places: usize) {
        self.edit(path, 0.into(), Leaf { at: at..at, kind: Kind::Padded(low, high, places), count: None, around: Some(around) });
    }

    /// One bit of a number written with `places` decimals.
    pub fn bit(&mut self, path: &[&str], at: Option<Range<usize>>, bit: u32, places: usize) {
        let Some((at, n)) = at.and_then(|at| Some((at.clone(), number::<f64>(self.raw, &at)?))) else { return };
        if n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&n) {
            self.edit(path, (n as u32 & bit != 0).into(), Leaf { at, kind: Kind::Bit(bit, places), count: None, around: None });
        }
    }

    pub fn tick(&mut self, path: &[&str], at: Option<Range<usize>>) {
        let Some((at, n)) = at.and_then(|at| Some((at.clone(), number::<u8>(self.raw, &at)?))) else { return };
        if n <= 1 {
            self.edit(path, (n == 1).into(), Leaf { at, kind: Kind::Tick, count: None, around: None });
        }
    }

    /// The number at `path` is kept at `at` as well, and both are written. Not for bits.
    pub fn also(&mut self, path: &[&str], at: Range<usize>) {
        let ptr = path.iter().fold(String::new(), |p, k| child(&p, k));
        if let Some(&leaf) = self.editable.get(&ptr) {
            self.copies.push((leaf, at));
        }
    }

    /// Like `tick`, for a value written as `false` or `true`.
    pub fn flag(&mut self, path: &[&str], at: Option<Range<usize>>) {
        let Some((at, on)) = at.and_then(|at| Some((at.clone(), number::<bool>(self.raw, &at)?))) else { return };
        self.edit(path, on.into(), Leaf { at, kind: Kind::Flag, count: None, around: None });
    }

    /// A box to tick for a piece of text that is in the save or not (an entry of a list of what
    /// has been learned). It is added at `end` when the save doesn't have it.
    pub fn piece(&mut self, path: &[&str], text: &str, end: usize) {
        let now = memchr::memmem::find(self.raw, text.as_bytes()).map(|at| at..at + text.len());
        self.edit(path, now.is_some().into(), Leaf { at: now.unwrap_or(end..end), kind: Kind::Piece, count: None, around: Some((text.into(), String::new())) });
    }

    /// The text was packed inside `file`, and `put` writes the changed text back into it.
    pub fn inside(&mut self, file: &[u8], put: Wrap) {
        self.outer = Some((file.to_vec(), put));
    }

    pub fn finish(self, kind: &'static str) -> TreeDoc {
        TreeDoc::new(self.view.into(), self.editable, kind, Box::new(Text { raw: self.raw.to_vec(), leaves: self.leaves, copies: self.copies, outer: self.outer }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_changed_text_moves() {
        let d = b"gold=5; hp=1.500; key=0; \x02\0\0\012.";
        let mut t = TextValues::new(d);
        t.whole(&["Hero", "Gold"], between(d, 0, "gold=", b';'), 0, 999);
        t.whole(&["Hero", "Odd"], between(d, 0, "gold=", b';'), 6, 999);
        t.decimal(&["Hero", "Health"], between(d, 0, "hp=", b';'), 0.0, 10.0, 3);
        t.tick(&["Key"], between(d, 0, "key=", b';'));
        t.counted(&["Counted"], Some(29..31), 0, 999);
        t.whole(&["Missing"], between(d, 0, "none=", b';'), 0, 1);
        let mut doc = t.finish("Test");
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Hero/Gold", 1000.into()).is_err());
        assert!(!doc.editable.contains_key("/Hero/Odd"));
        doc.set("/Hero/Gold", 250.into()).unwrap();
        doc.set("/Hero/Health", crate::tree::num(9.25)).unwrap();
        doc.set("/Key", true.into()).unwrap();
        doc.set("/Counted", 777.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), b"gold=250; hp=9.250; key=1; \x03\0\0\0777.");
    }
}
