//! Writes edited JSON back over the text it was read from: every value, space and line break
//! that wasn't edited keeps the exact bytes the game wrote. New entries follow the layout of
//! the ones around them.

use serde_json::{Map, Value};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// How the JSON of a file is laid out.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub enum Layout {
    Compact,
    Pretty,
    /// As in this text, the JSON as it was read.
    Like(Arc<str>),
}

impl Layout {
    pub fn write(&self, value: &Value) -> Result<Vec<u8>, String> {
        let s = match self {
            Layout::Compact => serde_json::to_string(value),
            Layout::Pretty => serde_json::to_string_pretty(value),
            Layout::Like(text) => match rewrite(text, value) {
                Some(s) => Ok(s),
                None if text.trim().contains('\n') => serde_json::to_string_pretty(value),
                None => serde_json::to_string(value),
            },
        };
        s.map(String::into_bytes).map_err(|e| e.to_string())
    }
}

/// `value` written over `text`. `None` when the text can't be followed (a name used twice in
/// one object, say): the caller writes the whole file afresh.
pub fn rewrite(text: &str, value: &Value) -> Option<String> {
    let first = text.find('\n').map(|n| &text[n + 1..]).unwrap_or_default();
    let unit = &first[..first.len() - first.trim_start_matches([' ', '\t']).len()];
    let mut w = Writer { text, at: 0, out: String::with_capacity(text.len() + 64), unit, newline: if text.contains("\r\n") { "\r\n" } else { "\n" } };
    w.space();
    w.value(value)?;
    w.space();
    (w.at == text.len()).then_some(w.out)
}

struct Writer<'a> {
    text: &'a str,
    /// Up to here the text has been copied or replaced.
    at: usize,
    out: String,
    /// One step of indentation, and the line ending.
    unit: &'a str,
    newline: &'a str,
}

impl<'a> Writer<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    /// Passes over white space without copying it.
    fn skip_space(&mut self) -> &'a str {
        let from = self.at;
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
        &self.text[from..self.at]
    }

    fn space(&mut self) {
        let s = self.skip_space();
        self.out.push_str(s);
    }

    fn eat(&mut self, b: u8) -> Option<()> {
        (self.peek()? == b).then(|| self.at += 1)
    }

    /// Passes over a string, quotes included.
    fn string(&mut self) -> Option<&'a str> {
        let from = self.at;
        self.eat(b'"')?;
        loop {
            match self.peek()? {
                b'"' => break,
                b'\\' => self.at += 2,
                _ => self.at += 1,
            }
        }
        self.at += 1;
        self.text.get(from..self.at)
    }

    /// Passes over any value without copying it.
    fn skip(&mut self) -> Option<&'a str> {
        let from = self.at;
        match self.peek()? {
            b'"' => {
                self.string()?;
            }
            b'{' | b'[' => {
                let mut depth = 0usize;
                loop {
                    match self.peek()? {
                        b'"' => {
                            self.string()?;
                            continue;
                        }
                        b'{' | b'[' => depth += 1,
                        b'}' | b']' => depth -= 1,
                        _ => {}
                    }
                    self.at += 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            _ => {
                while self.peek().is_some_and(|b| !matches!(b, b',' | b'}' | b']' | b' ' | b'\t' | b'\n' | b'\r')) {
                    self.at += 1;
                }
            }
        }
        self.text.get(from..self.at)
    }

    /// A value that has no counterpart in the text. `lead` is the white space before it (or
    /// before its name): a line break there means the entries around it are on their own lines.
    fn fresh(&mut self, v: &Value, lead: &str) -> Option<()> {
        let Some(line) = lead.rfind('\n').filter(|_| v.is_object() || v.is_array()) else {
            self.out.push_str(&serde_json::to_string(v).ok()?);
            return Some(());
        };
        let mut s = vec![];
        let unit = if self.unit.is_empty() { "  " } else { self.unit };
        let mut ser = serde_json::Serializer::with_formatter(&mut s, serde_json::ser::PrettyFormatter::with_indent(unit.as_bytes()));
        serde::Serialize::serialize(v, &mut ser).ok()?;
        // Line breaks inside strings are written as \n, so these are all layout.
        self.out.push_str(&String::from_utf8(s).ok()?.replace('\n', &format!("{}{}", self.newline, &lead[line + 1..])));
        Some(())
    }

    fn value(&mut self, v: &Value) -> Option<()> {
        let from = self.at;
        match (self.peek()?, v) {
            (b'{', Value::Object(m)) => return self.object(m),
            (b'[', Value::Array(a)) => return self.array(a),
            _ => {}
        }
        let old = self.skip()?;
        let same = match v {
            Value::Object(_) | Value::Array(_) => false,
            Value::String(s) => is_string(old, s),
            v => old.as_bytes().first().is_some_and(|b| !matches!(b, b'"' | b'{' | b'[')) && serde_json::from_str::<Value>(old).ok()? == *v,
        };
        if same {
            self.out.push_str(old);
            return Some(());
        }
        if !v.is_object() && !v.is_array() {
            return self.fresh(v, "");
        }
        let before = &self.text[..from];
        let lead = &before[before.rfind('\n').unwrap_or(from)..];
        let indent = lead.len() - lead.trim_start().len();
        self.fresh(v, &lead[..indent])
    }

    fn array(&mut self, a: &[Value]) -> Option<()> {
        self.eat(b'[')?;
        self.out.push('[');
        let (mut n, mut lead) = (0, "");
        loop {
            let gap = self.skip_space();
            if self.peek()? == b']' {
                // An empty list.
                if n > 0 {
                    return None;
                }
                return self.fresh_rest(gap, "", a.iter().map(|v| (None, v)), b']');
            }
            if n == 0 {
                lead = gap;
            }
            if let Some(v) = a.get(n) {
                if n > 0 {
                    self.out.push(',');
                }
                self.out.push_str(gap);
                self.value(v)?;
            } else {
                self.skip()?;
            }
            n += 1;
            let gap = self.skip_space();
            if self.peek()? == b']' {
                return self.fresh_rest(gap, lead, a.iter().skip(n).map(|v| (None, v)), b']');
            }
            if n < a.len() {
                self.out.push_str(gap);
            }
            self.eat(b',')?;
        }
    }

    fn object(&mut self, m: &Map<String, Value>) -> Option<()> {
        let from = self.at;
        self.eat(b'{')?;
        self.out.push('{');
        let gap = self.skip_space();
        if self.peek()? == b'}' {
            return self.fresh_rest(gap, "", m.iter().map(|(k, v)| (Some((k.as_str(), ":")), v)), b'}');
        }
        // Where each entry is: the space before its name, the name as written, the colon with
        // the space around it, and the value's place.
        let mut old: Vec<(&str, &str, &str, usize, &str)> = vec![];
        let mut names = HashSet::new();
        let mut lead = gap;
        let end = loop {
            let name = self.string()?;
            let c = self.at;
            self.skip_space();
            self.eat(b':')?;
            self.skip_space();
            let at = self.at;
            self.skip()?;
            if !names.insert(plain(name)?) {
                // A name used twice: which one an edit belongs to isn't clear, but an object
                // without edits stays as it is.
                self.at = from;
                let old = self.skip()?;
                if serde_json::from_str::<Map<String, Value>>(old).ok()? != *m {
                    return None;
                }
                self.out.push_str(&old[1..]);
                return Some(());
            }
            let gap = self.skip_space();
            old.push((lead, name, &self.text[c..at], at, gap));
            if self.peek()? == b'}' {
                break gap;
            }
            self.eat(b',')?;
            lead = self.skip_space();
        };
        let close = self.at;
        let (lead, _, colon, ..) = old[0];
        let by_name: HashMap<Cow<str>, _> = old.iter().filter_map(|o| Some((plain(o.1)?, o))).collect();
        let mut first = true;
        for (k, v) in m {
            if !std::mem::take(&mut first) {
                self.out.push(',');
            }
            match by_name.get(k.as_str()) {
                Some(&&(lead, name, colon, at, gap)) => {
                    self.out.push_str(lead);
                    self.out.push_str(name);
                    self.out.push_str(colon);
                    self.at = at;
                    self.value(v)?;
                    // The space before the closing brace is added once, at the end.
                    if !std::ptr::eq(gap, end) {
                        self.out.push_str(gap);
                    }
                }
                None => {
                    self.out.push_str(lead);
                    self.out.push_str(&serde_json::to_string(k).ok()?);
                    self.out.push_str(colon);
                    self.fresh(v, lead)?;
                }
            }
        }
        if !m.is_empty() {
            self.out.push_str(end);
        }
        self.at = close + 1;
        self.out.push('}');
        Some(())
    }

    /// The entries after the last one the text has, then `gap` and the closing bracket.
    fn fresh_rest<'v>(&mut self, gap: &str, lead: &str, rest: impl Iterator<Item = (Option<(&'v str, &'v str)>, &'v Value)>, close: u8) -> Option<()> {
        let empty = self.out.ends_with(['[', '{']);
        // An empty container's own line tells the indentation inside it.
        let mut made = String::new();
        if empty && !self.unit.is_empty() {
            let line = &self.text[self.text[..self.at].rfind('\n').map_or(0, |n| n + 1)..self.at];
            let indent = &line[..line.len() - line.trim_start().len()];
            made = format!("{}{indent}{}", self.newline, self.unit);
        }
        let lead = if empty { made.as_str() } else { lead };
        let (mut first, mut any) = (empty, false);
        for (name, v) in rest {
            if !std::mem::take(&mut first) {
                self.out.push(',');
            }
            any = true;
            self.out.push_str(lead);
            if let Some((k, colon)) = name {
                self.out.push_str(&serde_json::to_string(k).ok()?);
                self.out.push_str(colon);
                if !lead.is_empty() {
                    self.out.push(' ');
                }
            }
            self.fresh(v, lead)?;
        }
        if empty && any {
            self.out.push_str(lead.strip_suffix(self.unit).unwrap_or_default());
        } else {
            self.out.push_str(gap);
        }
        self.eat(close)?;
        self.out.push(close as char);
        Some(())
    }
}

/// What a string as written in JSON (quotes included) says.
fn plain(raw: &str) -> Option<Cow<'_, str>> {
    if raw.contains('\\') {
        return serde_json::from_str::<String>(raw).ok().map(Into::into);
    }
    raw.strip_prefix('"')?.strip_suffix('"').map(Into::into)
}

fn is_string(raw: &str, s: &str) -> bool {
    raw.starts_with('"') && plain(raw).is_some_and(|p| p == s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn edit(text: &str, change: impl Fn(&mut Value)) -> String {
        let mut v: Value = serde_json::from_str(text).unwrap();
        assert_eq!(rewrite(text, &v).as_deref(), Some(text), "nothing edited");
        change(&mut v);
        let out = rewrite(text, &v).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), v, "{out}");
        out
    }

    #[test]
    fn only_the_edited_value_changes() {
        let text = "{ \"gold\" :1.50E+2,\r\n\t\"na\\u006de\": \"H\\u00e9ro\\/\",  \"list\": [1,2 , 3 ],\"none\":{ } }\n";
        assert_eq!(edit(text, |v| v["gold"] = json!(7)), text.replace("1.50E+2", "7"));
        assert_eq!(edit(text, |v| v["list"][1] = json!("a")), text.replace("2 ,", "\"a\" ,"));
        assert_eq!(edit(text, |v| v["name"] = json!("Bo")), text.replace("\"H\\u00e9ro\\/\"", "\"Bo\""));
    }

    #[test]
    fn new_entries_follow_the_layout_around_them() {
        let text = "{\n    \"items\": [\n        {\n            \"id\": 1\n        }\n    ],\n    \"empty\": []\n}";
        let out = edit(text, |v| {
            v["items"].as_array_mut().unwrap().push(json!({"id": 2, "n": [1]}));
            v["empty"] = json!([5]);
            v["new"] = json!(true);
        });
        assert_eq!(out, serde_json::from_str::<Value>(&out).map(|v| {
            let mut s = vec![];
            let mut ser = serde_json::Serializer::with_formatter(&mut s, serde_json::ser::PrettyFormatter::with_indent(b"    "));
            serde::Serialize::serialize(&v, &mut ser).unwrap();
            String::from_utf8(s).unwrap()
        }).unwrap());
        assert_eq!(edit("{\"a\":[],\"b\":{}}", |v| *v = json!({"b": {"x": [1, {"y": 2}]}, "a": [3, 4]})), "{\"b\":{\"x\":[1,{\"y\":2}]},\"a\":[3,4]}");
        assert_eq!(edit("[1, 2, 3]", |v| *v = json!([1])), "[1]");
        assert_eq!(edit("[ 1, 2 ]", |v| *v = json!([1, 2, 9])), "[ 1, 2, 9 ]");
    }

    #[test]
    fn a_name_used_twice_is_written_afresh() {
        let text = "{\"a\": 1, \"a\": 2}";
        let mut v: Value = serde_json::from_str(text).unwrap();
        assert_eq!(rewrite(text, &v).as_deref(), Some(text));
        v["a"] = 3.into();
        assert!(rewrite(text, &v).is_none());
        assert_eq!(Layout::Like(text.into()).write(&v).unwrap(), b"{\"a\":3}");
        // An edit elsewhere leaves such an object alone.
        let text = "{ \"b\": {\"a\": 1, \"a\": 2}, \"c\": 1 }";
        let mut v: Value = serde_json::from_str(text).unwrap();
        v["c"] = 5.into();
        assert_eq!(rewrite(text, &v).unwrap(), "{ \"b\": {\"a\": 1, \"a\": 2}, \"c\": 5 }");
    }

    /// Made-up files in every kind of layout, edited at random: what is written reads back as
    /// exactly the edited values.
    #[test]
    fn any_edit_reads_back() {
        struct Rng(u64);
        impl Rng {
            fn n(&mut self, n: usize) -> usize {
                self.0 ^= self.0 << 13;
                self.0 ^= self.0 >> 7;
                self.0 ^= self.0 << 17;
                (self.0 >> 20) as usize % n
            }
        }
        fn make(r: &mut Rng, depth: usize) -> Value {
            const TEXTS: [&str; 6] = ["", "a", "Ünï ✓", "q\"\\ {[,:]}", "line\nbreak", "\u{1F600}"];
            match r.n(if depth > 4 { 5 } else { 8 }) {
                0 => json!(r.n(1000)),
                1 => json!(r.n(1000) as f64 / 7.0),
                2 => json!(TEXTS[r.n(6)]),
                3 => Value::Null,
                4 => json!(r.n(2) == 0),
                5 | 6 => Value::Object((0..r.n(5)).map(|_| (format!("{}{}", TEXTS[r.n(6)], r.n(9)), make(r, depth + 1))).collect()),
                _ => Value::Array((0..r.n(5)).map(|_| make(r, depth + 1)).collect()),
            }
        }
        fn mess(r: &mut Rng, v: &mut Value) {
            match r.n(6) {
                0 => *v = make(r, 3),
                1 => {
                    if let Value::Array(a) = v {
                        let x = make(r, 3);
                        a.insert(r.n(a.len() + 1), x);
                    } else if let Value::Object(m) = v {
                        m.insert(format!("new {}", r.n(5)), make(r, 3));
                    }
                }
                2 => {
                    if let Value::Array(a) = v {
                        a.pop();
                    } else if let Some(m) = v.as_object_mut().filter(|m| !m.is_empty()) {
                        let k = m.keys().nth(r.n(m.len())).unwrap().clone();
                        m.shift_remove(&k);
                    }
                }
                _ => match v {
                    Value::Array(a) => a.iter_mut().for_each(|x| mess(r, x)),
                    Value::Object(m) => m.values_mut().for_each(|x| mess(r, x)),
                    _ => {}
                },
            }
        }
        let mut r = Rng(0x9E37_79B9_7F4A_7C15);
        for round in 0..3000 {
            let v = make(&mut r, 0);
            let mut text = if round % 3 == 0 { v.to_string() } else { serde_json::to_string_pretty(&v).unwrap() };
            if round % 3 == 2 {
                text = text.replace('\n', "\r\n").replace("  ", "\t");
            }
            if round % 5 == 0 {
                text.push('\n');
            }
            let v: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(rewrite(&text, &v).as_deref(), Some(&*text));
            let mut w = v.clone();
            mess(&mut r, &mut w);
            let out = rewrite(&text, &w).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), w, "\n{text}\n{out}");
        }
    }
}
