//! Adobe AIR saves that are one bare AMF3 object (Guild of Dungeoneering's `slot1.sav`).
//!
//! A value is a type byte and its bytes: nothing, false, true, a whole number of 29 bits in one
//! to four bytes, a big-endian double, a text, a date, a list (its named values first, shown with
//! its numbered ones as one object), an
//! object or a vector (Botanicula's `slotN.bin` keeps its levels in one). Texts, object layouts and objects can point back at an earlier one by its number.
//! Nothing holds a length around another value, so an edited number is written over the old one
//! in as many bytes as it needs. Flash's own `.sol` files are read in `sol.rs`.

use crate::tree::{Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "AMF3 object";

const MOST: f64 = 9_999_999_999.0;

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    texts: Vec<String>,
    layouts: Vec<(bool, Vec<String>)>,
    /// How many objects, lists and dates came before, which is all a reference is checked with.
    objects: usize,
    spans: Vec<(String, Range<usize>)>,
    /// How many more bytes may be copied by pointing back at earlier texts and layouts.
    left: usize,
}

impl Reader<'_> {
    fn u8(&mut self) -> Option<u8> {
        let b = *self.d.get(self.at)?;
        self.at += 1;
        Some(b)
    }

    fn u29(&mut self) -> Option<usize> {
        let mut n = 0usize;
        for _ in 0..3 {
            let b = self.u8()?;
            n = n << 7 | usize::from(b & 0x7F);
            if b < 0x80 {
                return Some(n);
            }
        }
        Some(n << 8 | usize::from(self.u8()?))
    }

    fn text(&mut self) -> Option<String> {
        let n = self.u29()?;
        if n & 1 == 0 {
            let s = self.texts.get(n >> 1)?;
            self.left = self.left.checked_sub(s.len() + 24)?;
            return Some(s.clone());
        }
        let s = std::str::from_utf8(self.d.get(self.at..self.at + (n >> 1))?).ok()?.to_owned();
        self.at += n >> 1;
        if !s.is_empty() {
            self.texts.push(s.clone());
        }
        Some(s)
    }

    /// The number in front of a list, object or date: `None` when it points at an earlier one.
    fn inline(&mut self) -> Option<Option<usize>> {
        let n = self.u29()?;
        if n & 1 == 0 {
            return (n >> 1 < self.objects).then_some(None);
        }
        self.objects += 1;
        Some(Some(n))
    }

    fn named(&mut self, path: &str, o: &mut Map<String, Value>) -> Option<()> {
        loop {
            let name = self.text()?;
            if name.is_empty() {
                return Some(());
            }
            self.member(path, name, o)?;
        }
    }

    fn member(&mut self, path: &str, name: String, o: &mut Map<String, Value>) -> Option<()> {
        let v = self.value(&format!("{path}/{}", name.replace('~', "~0").replace('/', "~1")))?;
        o.insert(name, v).is_none().then_some(())
    }

    fn value(&mut self, path: &str) -> Option<Value> {
        // No name of a game is near this long, and nothing is nested this deep.
        if path.len() > 1024 || path.bytes().filter(|&b| b == b'/').count() > 32 {
            return None;
        }
        let from = self.at;
        let v = match self.u8()? {
            0 | 1 => return Some(Value::Null),
            b @ (2 | 3) => (b == 3).into(),
            4 => {
                let n = self.u29()? as i64;
                (if n >> 28 == 1 { n - (1 << 29) } else { n }).into()
            }
            5 => {
                let n = f64::from_be_bytes(self.d.get(self.at..self.at + 8)?.try_into().ok()?);
                self.at += 8;
                if !n.is_finite() {
                    return Some(Value::Null);
                }
                if n.fract() == 0.0 && n.abs() <= MOST { Value::from(n as i64) } else { n.into() }
            }
            6 => return self.text().map(Value::from),
            8 => {
                if self.inline()?.is_some() {
                    self.at += 8;
                }
                return Some(Value::Null);
            }
            9 => {
                let Some(n) = self.inline()? else { return Some(Value::Null) };
                let mut o = Map::new();
                self.named(path, &mut o)?;
                if o.is_empty() {
                    let list = (0..n >> 1).map(|i| self.value(&format!("{path}/{i}"))).collect::<Option<Vec<_>>>()?;
                    return Some(list.into());
                }
                // A list with named values too: its numbered values join the names.
                for i in 0..n >> 1 {
                    self.member(path, i.to_string(), &mut o)?;
                }
                return Some(o.into());
            }
            10 => {
                let Some(n) = self.inline()? else { return Some(Value::Null) };
                let i = if n & 2 == 0 {
                    n >> 2
                } else {
                    // An object that writes itself in its own way.
                    if n & 4 != 0 {
                        return None;
                    }
                    self.text()?;
                    let names = (0..n >> 4).map(|_| self.text()).collect::<Option<_>>()?;
                    self.layouts.push((n & 8 != 0, names));
                    self.layouts.len() - 1
                };
                let (more, names) = self.layouts.get(i)?;
                self.left = self.left.checked_sub(names.iter().map(|n| n.len() + 24).sum())?;
                let (more, names) = (*more, names.clone());
                let mut o = Map::new();
                for name in names {
                    self.member(path, name, &mut o)?;
                }
                if more {
                    self.named(path, &mut o)?;
                }
                return Some(o.into());
            }
            t @ 13..=15 => {
                // Vectors of whole numbers or doubles, shown but left as they are.
                let Some(n) = self.inline()? else { return Some(Value::Null) };
                self.u8()?;
                let size = if t == 15 { 8 } else { 4 };
                let bytes = self.d.get(self.at..self.at.checked_add((n >> 1).checked_mul(size)?)?)?;
                self.at += bytes.len();
                let list = bytes.chunks(size).map(|c| match t {
                    13 => i32::from_be_bytes(c.try_into().unwrap()).into(),
                    14 => u32::from_be_bytes(c.try_into().unwrap()).into(),
                    _ => f64::from_be_bytes(c.try_into().unwrap()).into(),
                });
                return Some(Value::Array(list.collect()));
            }
            16 => {
                let Some(n) = self.inline()? else { return Some(Value::Null) };
                self.u8()?;
                self.text()?;
                let list = (0..n >> 1).map(|i| self.value(&format!("{path}/{i}"))).collect::<Option<Vec<_>>>()?;
                return Some(list.into());
            }
            _ => return None,
        };
        self.spans.push((path.to_owned(), from..self.at));
        Some(v)
    }
}

#[derive(Clone, Debug)]
struct Amf {
    data: Arc<Vec<u8>>,
    spans: Vec<Range<usize>>,
}

fn packed(v: &Value) -> Result<Vec<u8>, String> {
    if let Value::Bool(b) = v {
        return Ok(vec![2 + u8::from(*b)]);
    }
    let whole = v.as_i64().filter(|n| (0..1 << 28).contains(n));
    let Some(n) = whole.map(|n| n as u32) else {
        let n = v.as_f64().ok_or("expected a number")?;
        return Ok([&[5], &n.to_be_bytes()[..]].concat());
    };
    let more = |shift: u32| (n >> shift) as u8 & 0x7F | 0x80;
    Ok(match n {
        0..=0x7F => vec![4, n as u8],
        0x80..=0x3FFF => vec![4, more(7), n as u8 & 0x7F],
        0x4000..=0x1F_FFFF => vec![4, more(14), more(7), n as u8 & 0x7F],
        _ => vec![4, more(22), more(15), more(8), n as u8],
    })
}

impl Backend for Amf {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut todo = changes.iter().map(|(i, v)| Ok((self.spans[*i].clone(), packed(v)?))).collect::<Result<Vec<_>, String>>()?;
        todo.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
        let mut out = (*self.data).clone();
        for (r, new) in todo {
            out.splice(r, new);
        }
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if self.data[self.spans[leaf].start] < 4 {
            return if v.is_boolean() { Ok(()) } else { Err("must be true or false".into()) };
        }
        match v.as_f64() {
            Some(n) if n.abs() <= MOST => Ok(()),
            _ => Err(format!("must be a number between -{MOST} and {MOST}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    // An object without a class name whose values all carry their own name.
    if !d.starts_with(&[10, 11, 1]) || d.len() > 1 << 26 {
        return None;
    }
    let mut r = Reader { d, at: 0, texts: vec![], layouts: vec![], objects: 0, spans: vec![], left: 1 << 26 };
    let view = r.value("")?;
    if r.at != d.len() || r.spans.len() < 3 {
        return None;
    }
    let editable: HashMap<String, usize> = r.spans.iter().enumerate().map(|(i, (p, _))| (p.clone(), i)).collect();
    let backend = Amf { data: Arc::new(d.to_vec()), spans: r.spans.into_iter().map(|s| s.1).collect() };
    Some(TreeDoc::new(view, editable, KIND, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> Vec<u8> {
        [&[(s.len() * 2 + 1) as u8], s.as_bytes()].concat()
    }

    /// {glory: 1e9+0.5, done: true, runs: 300, heroes: [{name: "Ada", kills: -1}, {name: "Ada", kills: 5}], when, same}
    fn sample() -> Vec<u8> {
        [
            &[10, 11, 1][..], &text("glory"), &[5], &1_000_000_000.5f64.to_be_bytes(), &text("done"), &[3], &text("runs"), &[4, 0x82, 0x2C],
            &text("heroes"), &[9, 5, 1, 10, 0x23, 1], &text("name"), &text("kills"), &[6], &text("Ada"), &[4, 0xFF, 0xFF, 0xFF, 0xFF],
            &[10, 5, 6, 12, 4, 5], &text("when"), &[8, 1, 0, 0, 0, 0, 0, 0, 0, 0], &text("same"), &[10, 4, 1],
        ]
        .concat()
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        let mut t = parse(&d).unwrap();
        assert_eq!((&t.view["glory"], &t.view["runs"]), (&json!(1_000_000_000.5), &json!(300)));
        assert_eq!(t.view["heroes"], json!([{"name": "Ada", "kills": -1}, {"name": "Ada", "kills": 5}]));
        assert_eq!(t.to_bytes().unwrap(), d);
        for n in [0i64, 127, 128, 16_383, 16_384, 2_097_151, 2_097_152, 268_435_455, 268_435_456, -7] {
            t.set("/runs", json!(n)).unwrap();
            t.set("/heroes/1/kills", json!(n)).unwrap();
            let back = parse(&t.to_bytes().unwrap()).unwrap();
            assert_eq!((&back.view["runs"], &back.view["heroes"][1]["kills"], &back.view["glory"]), (&json!(n), &json!(n), &json!(1_000_000_000.5)));
        }
        t.set("/done", json!(false)).unwrap();
        assert!(t.set("/done", json!(3)).is_err() && t.set("/runs", json!(true)).is_err() && t.set("/runs", json!(1e11)).is_err());
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["done"], json!(false));
    }

    #[test]
    fn lists_with_names_are_read() {
        let d = [&[10, 11, 1][..], &text("flags"), &[9, 5], &text("16"), &[4, 1], &[1, 4, 7, 4, 8], &text("seen"), &[3], &[1]].concat();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["flags"], json!({"16": 1, "0": 7, "1": 8}));
        t.set("/flags/1", json!(300)).unwrap();
        t.set("/flags/16", json!(2)).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["flags"], json!({"16": 2, "0": 7, "1": 300}));
        let clash = [&[10, 11, 1][..], &text("flags"), &[9, 3], &text("0"), &[4, 1], &[1, 4, 7], &text("seen"), &[3], &[1]].concat();
        assert!(parse(&clash).is_none());
    }

    #[test]
    fn vectors_are_read() {
        let d = [
            &[10, 11, 1][..], &text("levels"), &[16, 5, 0, 1, 10, 0x13, 1], &text("cards"), &[4, 7], &[10, 5, 4, 9],
            &text("marks"), &[13, 5, 0, 0xFF, 0xFF, 0xFF, 0xFE, 0, 0, 0, 3], &text("seen"), &[2], &[1],
        ]
        .concat();
        let mut t = parse(&d).unwrap();
        assert_eq!((&t.view["levels"], &t.view["marks"]), (&json!([{"cards": 7}, {"cards": 9}]), &json!([-2, 3])));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/levels/1/cards", json!(300)).unwrap();
        let _ = t.set("/marks/0", json!(1));
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["levels"][1]["cards"], &back.view["marks"]), (&json!(300), &json!([-2, 3])));
    }

    #[test]
    fn many_references_to_a_long_text_are_refused() {
        let long = [&[0x80 | 0x40, 0x80, 1][..], &vec![b'a'; 1 << 20]].concat();
        let list = [&[9, 0x8C, 0xD1, 0x41, 1][..], &[6, 2].repeat(100_000)].concat();
        assert!(parse(&[&[10, 11, 1][..], &text("a"), &[6], &long, &text("b"), &list, &[1]].concat()).is_none());
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for i in 0..d.len() {
            assert!(parse(&d[..i]).is_none(), "cut at {i}");
            for x in [1, 4, 0x55, 0xFF] {
                let mut bad = d.clone();
                bad[i] ^= x;
                if let Some(t) = parse(&bad) {
                    assert_eq!(t.to_bytes().unwrap(), bad);
                }
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
