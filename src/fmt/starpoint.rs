//! Starpoint Gemini 2 `.sgs` saves: lines of `Name:<tab>value`, with a block in braces under a
//! name that has no value. A name can come back many times inside a block. Lines that hold one
//! number are edited in place, with as many decimals as the game wrote; the rest is shown as is.

use crate::tree::{child, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Number, Value};
use std::collections::HashMap;

pub const KIND: &str = "Starpoint Gemini 2 save";

#[derive(Clone, Debug)]
struct Lines {
    raw: Vec<u8>,
    /// Each number: where its text starts and ends, and its decimals (none for a whole number).
    numbers: Vec<(usize, usize, Option<usize>)>,
}

fn written(v: &Value, decimals: Option<usize>) -> Result<String, String> {
    match decimals {
        None => v.as_i64().and_then(|n| i32::try_from(n).ok()).map(|n| n.to_string()).ok_or_else(|| "Enter a whole number".into()),
        Some(n) => v.as_f64().filter(|f| f.abs() < 1e9).map(|f| format!("{f:.n$}")).ok_or_else(|| "Enter a number".into()),
    }
}

impl Backend for Lines {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut patches = Patches::default();
        for (leaf, v) in changes {
            let (from, to, decimals) = self.numbers[*leaf];
            patches.add(from, to, written(v, decimals)?.into_bytes());
        }
        patches.apply(&self.raw)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        written(&v, self.numbers[leaf].2).ok().and_then(|t| number(&t)).map_or(v, |(n, _)| n)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        written(v, self.numbers[leaf].2).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn number(t: &str) -> Option<(Value, Option<usize>)> {
    let digits = t.strip_prefix('-').unwrap_or(t);
    let (whole, part) = digits.split_once('.').map_or((digits, None), |(w, p)| (w, Some(p)));
    let all = |s: &str| !s.is_empty() && s.len() < 12 && s.bytes().all(|b| b.is_ascii_digit());
    if !all(whole) || !part.is_none_or(all) || (whole.len() > 1 && whole.starts_with('0')) {
        return None;
    }
    let value = match part {
        None => t.parse::<i32>().ok()?.into(),
        Some(_) => Value::Number(serde_json::from_str::<Number>(t).ok()?),
    };
    Some((value, part.map(str::len)))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"txt\t\r\nVersion:\t")
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    numbers: Vec<(usize, usize, Option<usize>)>,
    editable: HashMap<String, usize>,
}

impl<'a> Reader<'a> {
    /// The next line without its end, and where it starts.
    fn line(&mut self) -> Option<(usize, &'a [u8])> {
        let from = self.at;
        let rest = self.d.get(from..).filter(|r| !r.is_empty())?;
        let len = rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
        self.at = from + len + 1;
        let line = &rest[..len];
        Some((from, line.strip_suffix(b"\r").unwrap_or(line)))
    }

    /// Everything up to the closing brace (or the end of the file, at the top).
    fn block(&mut self, path: &str, depth: usize) -> Option<Value> {
        let mut out = Map::new();
        while let Some((from, line)) = self.line() {
            let text = line.trim_ascii();
            if text == b"}" {
                return (depth > 0).then_some(Value::Object(out));
            }
            // Long lists run on over lines with no name of their own.
            let Some(colon) = text.iter().position(|&b| b == b':').filter(|&n| text[..n].iter().all(u8::is_ascii_alphanumeric) && n > 0) else { continue };
            let key = unique_key(&out, std::str::from_utf8(&text[..colon]).ok()?);
            let here = child(path, &key);
            let value = text[colon + 1..].trim_ascii();
            let next = self.d.get(self.at..)?;
            let next = &next[..next.iter().position(|&b| b == b'\n').unwrap_or(next.len())];
            let value = if value.is_empty() && next.trim_ascii() == b"{" {
                self.line();
                if depth > 32 {
                    return None;
                }
                self.block(&here, depth + 1)?
            } else if let Some((n, decimals)) = std::str::from_utf8(value).ok().and_then(number) {
                let end = from + line.trim_ascii_end().len();
                self.editable.insert(here, self.numbers.len());
                self.numbers.push((end - value.len(), end, decimals));
                n
            } else {
                String::from_utf8_lossy(value).replace('\t', " ").into()
            };
            out.insert(key, value);
        }
        (depth == 0).then_some(Value::Object(out))
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let mut r = Reader { d, at: 0, numbers: vec![], editable: HashMap::new() };
    let view = r.block("", 0)?;
    view.pointer("/Player/Credits")?;
    Some(TreeDoc::new(view, r.editable, KIND, Box::new(Lines { raw: d.to_vec(), numbers: r.numbers })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_number_changes_in_its_own_line() {
        let file = b"txt\t\r\nVersion:\t1003\r\nWorld:\t\r\n{\t\r\n\tHero:\t\r\n\t{\t\r\n\t\tAlive:\t1\r\n\t}\t\r\n\tHero:\t\r\n\t{\t\r\n\t\tAlive:\t0\r\n\t}\t\r\n}\t\r\nPlayer:\t\r\n{\t\r\n\tName:\t\xD8\xF0\r\n\tCredits:\t500\r\n\tPartial:\t\t0\t0\r\n\t\t\t1\t2\r\n\tShip:\t\r\n\t{\t\r\n\t\tHull:\t56000.00\r\n\t}\t\r\n}\t\r\n";
        assert!(looks(file));
        let mut t = parse(file).unwrap();
        assert_eq!(t.to_bytes().unwrap(), file);
        assert_eq!(t.view.pointer("/World/Hero (2)/Alive"), Some(&Value::from(0)));
        t.set("/Player/Credits", Value::from(9000)).unwrap();
        t.set("/Player/Ship/Hull", Value::from(1.5)).unwrap();
        assert!(t.set("/Player/Credits", Value::from(1.5)).is_err());
        let want = String::from_utf8_lossy(file).replace("500", "9000").replace("56000.00", "1.50");
        assert_eq!(String::from_utf8_lossy(&t.to_bytes().unwrap()), want);
        assert!(parse(&file[..file.len() - 6]).is_none(), "a cut-off save stays closed");
    }
}
