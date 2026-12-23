//! Values written by bitser, a serialiser used by games made with LÖVE (Gravity Circuit): one tag
//! byte, then the value. Tables hold a list part and a named part, and a table or text seen before
//! is only a number that points back at it. Format read from the ISC-licensed bitser 1.2.

use crate::tree::{num, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "bitser data (LÖVE)";

const MOST_VALUES: usize = 2_000_000;
/// Bytes of names and repeated texts, which can take far more room than the file does.
const MOST_TEXT: usize = 256 << 20;

struct Reader<'a> {
    d: &'a [u8],
    pos: usize,
    /// Texts and tables in the order they turned up, as what to show for a pointer to one.
    seen: Vec<Value>,
    /// Where each value that can be changed is shown, and its bytes.
    paths: Vec<String>,
    places: Vec<Range<usize>>,
    values: usize,
    text: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let b = self.d.get(self.pos..self.pos.checked_add(n)?)?;
        self.pos += n;
        Some(b)
    }

    fn count(&mut self) -> Option<usize> {
        // Only a plain number: a pointer or text here could go on without end.
        if !matches!(self.d.get(self.pos)?, 0..=127 | 245 | 246 | 250) {
            return None;
        }
        usize::try_from(self.value(None, 0)?.as_i64()?).ok()
    }

    fn room(&mut self, n: usize) -> Option<()> {
        self.text += n;
        (self.text <= MOST_TEXT).then_some(())
    }

    fn again(&mut self, n: usize) -> Option<Value> {
        let v = self.seen.get(n)?.clone();
        self.room(v.as_str().map_or(0, str::len))?;
        Some(v)
    }

    fn text(&mut self, n: usize) -> Option<Value> {
        let s = Value::from(std::str::from_utf8(self.take(n)?).ok()?);
        self.seen.push(s.clone());
        Some(s)
    }

    /// `path` is where the value will be shown, or nothing for lengths and names.
    fn value(&mut self, path: Option<&str>, depth: usize) -> Option<Value> {
        self.values += 1;
        if depth > 64 || self.values > MOST_VALUES {
            return None;
        }
        let start = self.pos;
        let tag = self.take(1)?[0];
        let v = match tag {
            0..=127 => (i64::from(tag) - 27).into(),
            128..=191 => return self.again(usize::from(tag) - 128),
            192..=223 => return self.text(usize::from(tag) - 192),
            240 => return self.table(path?, depth),
            243 => {
                let n = self.count()?;
                return self.again(n);
            }
            244 => {
                let n = self.count()?;
                return self.text(n);
            }
            245 => i32::from_le_bytes(self.take(4)?.try_into().ok()?).into(),
            246 => {
                let f = f64::from_le_bytes(self.take(8)?.try_into().ok()?);
                if !f.is_finite() {
                    return Some(f.to_string().into());
                }
                num(f)
            }
            247 => return Some(Value::Null),
            248 => false.into(),
            249 => true.into(),
            250 => i16::from_le_bytes(self.take(2)?.try_into().ok()?).into(),
            _ => return None,
        };
        if let Some(path) = path {
            self.paths.push(path.to_string());
            self.places.push(start..self.pos);
        }
        Some(v)
    }

    fn table(&mut self, path: &str, depth: usize) -> Option<Value> {
        self.room(path.len())?;
        let shown = if path.is_empty() { "the whole save".to_string() } else { path[1..].replace('/', " › ") };
        self.seen.push(format!("same as {shown}").into());
        let listed = self.count()?;
        if listed > self.d.len() - self.pos {
            return None;
        }
        let mut list = Vec::with_capacity(listed.min(1024));
        // With named values as well, the list is shown under its Lua numbers, which start at 1.
        let first = self.places.len();
        for i in 0..listed {
            self.room(path.len())?;
            list.push(self.value(Some(&format!("{path}/{i}")), depth + 1)?);
        }
        let named = self.count()?;
        if named == 0 && listed > 0 {
            return Some(Value::Array(list));
        }
        if listed > 0 {
            self.renumber(path, first);
        }
        let mut map = Map::new();
        for (i, v) in list.into_iter().enumerate() {
            map.insert((i + 1).to_string(), v);
        }
        for _ in 0..named {
            let key = match self.value(None, depth + 1)? {
                Value::String(s) => s,
                v @ (Value::Number(_) | Value::Bool(_)) => v.to_string(),
                _ => return None,
            };
            let at = format!("{path}/{}", crate::tree::esc(&key));
            self.room(at.len())?;
            let v = self.value(Some(&at), depth + 1)?;
            if map.insert(key, v).is_some() {
                return None;
            }
        }
        Some(Value::Object(map))
    }

    /// Moves the values found since `first` from `path/0`, `path/1`… to `path/1`, `path/2`…
    fn renumber(&mut self, path: &str, first: usize) {
        let front = format!("{path}/");
        for p in &mut self.paths[first..] {
            let rest = p.strip_prefix(&front).unwrap_or_default();
            let (n, tail) = rest.split_once('/').map_or((rest, None), |(n, t)| (n, Some(t)));
            let n = n.parse::<usize>().map_or(0, |n| n + 1);
            let tail = tail.map(|t| format!("/{t}")).unwrap_or_default();
            *p = format!("{front}{n}{tail}");
        }
    }
}

fn write_number(v: &Value) -> Option<Vec<u8>> {
    let f = v.as_f64()?;
    let whole = f.fract() == 0.0 && (-2147483648.0..=2147483647.0).contains(&f);
    Some(match f as i64 {
        n @ -27..=100 if whole => vec![(n + 27) as u8],
        n @ -32768..=32767 if whole => [&[250][..], &(n as i16).to_le_bytes()].concat(),
        n if whole => [&[245][..], &(n as i32).to_le_bytes()].concat(),
        _ => [&[246][..], &f.to_le_bytes()].concat(),
    })
}

#[derive(Clone, Debug)]
struct Bitser {
    data: Arc<Vec<u8>>,
    places: Vec<Range<usize>>,
}

impl Backend for Bitser {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut patches = Patches::default();
        for (i, v) in changes {
            let bytes = match v {
                Value::Bool(b) => vec![248 + u8::from(*b)],
                v => write_number(v).ok_or("expected a number")?,
            };
            patches.add(self.places[*i].start, self.places[*i].end, bytes);
        }
        patches.apply(&self.data)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let tick = matches!(self.data[self.places[leaf].start], 248 | 249);
        match v {
            Value::Bool(_) if tick => Ok(()),
            Value::Number(_) if !tick => Ok(()),
            _ if tick => Err("must be true or false".into()),
            _ => Err("must be a number".into()),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() < 16 || d.len() > 64 << 20 || d[0] != 240 {
        return None;
    }
    let mut r = Reader { d, pos: 0, seen: vec![], paths: vec![], places: vec![], values: 0, text: 0 };
    let view = r.value(Some(""), 0)?;
    let texts = r.seen.iter().filter(|v| v.as_str().is_some_and(|s| s.len() > 2 && !s.starts_with("same as "))).count();
    if r.pos != d.len() || texts < 3 || r.places.is_empty() {
        return None;
    }
    let backend = Bitser { data: Arc::new(d.to_vec()), places: r.places };
    let editable: HashMap<String, usize> = r.paths.into_iter().enumerate().map(|(i, p)| (p, i)).collect();
    Some(TreeDoc::new(view, editable, KIND, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = vec![240, 27, 27 + 6, 197];
        d.extend(b"money\xfa\x10\x27\xc4mods\xf0\x1b\x1b\xc5names\xf0\x1d\xc3one\x82\x1b\xc4both\xf0\x1c\x2f\x1c\x82\xf9\xc4rate\xf6");
        d.extend(0.5f64.to_le_bytes());
        d.extend(b"\xc4last\x83");
        d
    }

    #[test]
    fn reads_and_writes_numbers_of_every_size() {
        let mut doc = parse(&save()).unwrap();
        assert_eq!(
            doc.view,
            json!({"money": 10000, "mods": {}, "names": ["one", "mods"], "both": {"1": 20, "mods": true}, "rate": 0.5, "last": "same as mods"})
        );
        assert_eq!(doc.to_bytes().unwrap(), save());
        for n in [0, 100, 101, -28, 40_000, i32::MIN] {
            doc.set("/money", json!(n)).unwrap();
            doc.set("/both/1", json!(n)).unwrap();
            doc.set("/both/mods", json!(false)).unwrap();
            let back = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!((&back.view["money"], &back.view["both"]["1"], &back.view["both"]["mods"]), (&json!(n), &json!(n), &json!(false)));
        }
        assert!(doc.set("/money", json!(true)).is_err());
        assert!(doc.set("/both/mods", json!(1)).is_err());
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save();
        assert!(parse(&d[..d.len() - 1]).is_none());
        assert!(parse(&[&d[..], &[0]].concat()).is_none());
        assert!(parse(&[240; 64]).is_none());
        for tag in [243, 244] {
            assert!(parse(&[&[240][..], &vec![tag; 1_000_000]].concat()).is_none());
        }
        // One long text, pointed at 32,000 times.
        let mut d = vec![240, 250, 0, 125, 244, 245];
        d.extend(1_000_000i32.to_le_bytes());
        d.extend(vec![b'a'; 1_000_000]);
        d.extend(vec![129; 31_999]);
        d.push(27);
        assert!(parse(&d).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
