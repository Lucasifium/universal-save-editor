//! Text that is almost JSON: several objects one after another (Godot's own save tutorial and
//! many log-style saves write one per line), trailing commas, comments, keys without quotes,
//! escapes JSON doesn't have, and Easy Save 3 dictionaries keyed by numbers. Each number,
//! true/false and string is rewritten in place; everything else stays byte for byte.

use crate::tree::{child, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Number, Value};
use std::collections::HashMap;

pub const KIND: &str = "JSON (relaxed)";
pub const KIND_LINES: &str = "JSON lines";

const MAX_DEPTH: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    /// The quote character around it.
    Text(u8),
    Int,
    Float,
    Bool,
}

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    tok: Tok,
}

#[derive(Clone, Debug)]
struct Lax {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
}

impl Backend for Lax {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let l = &self.leaves[*id];
            let text = match (l.tok, v) {
                (Tok::Text(b'"'), Value::String(_)) => v.to_string(),
                (Tok::Text(_), Value::String(s)) => {
                    let inner = v.to_string();
                    let inner = inner[1..inner.len() - 1].replace("\\\"", "\"");
                    debug_assert!(s.is_empty() || !inner.is_empty());
                    format!("'{}'", inner.replace('\'', "\\'"))
                }
                (Tok::Int | Tok::Float, Value::Number(n)) => n.to_string(),
                (Tok::Bool, Value::Bool(b)) => b.to_string(),
                _ => return Err("value of the wrong type".into()),
            };
            p.add(l.start, l.end, text.into_bytes());
        }
        p.apply(&self.raw)
    }

    /// A number with decimals keeps them, so it still reads as one.
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match (self.leaves[leaf].tok, v.as_f64().and_then(Number::from_f64)) {
            (Tok::Float, Some(n)) => Value::Number(n),
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match (self.leaves[leaf].tok, v) {
            (Tok::Text(_), Value::String(_)) | (Tok::Bool, Value::Bool(_)) | (Tok::Float, Value::Number(_)) => Ok(()),
            (Tok::Int, Value::Number(n)) if n.is_i64() || n.is_u64() => Ok(()),
            (Tok::Int, _) => Err("a whole number is needed here".into()),
            (Tok::Float, _) => Err("a number is needed here".into()),
            (Tok::Text(_), _) => Err("text is needed here".into()),
            (Tok::Bool, _) => Err("true or false is needed here".into()),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The text of a quoted string. An escape JSON doesn't have stays as it is written.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('\\') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let hex = |t: &str| t.strip_prefix("\\u").and_then(|h| h.get(..4)).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|h| u16::from_str_radix(h, 16).ok());
        let c = tail[1..].chars().next();
        let (plain, used) = match c {
            Some(c @ ('"' | '\'' | '\\' | '/')) => (Some(c), 2),
            Some('n') => (Some('\n'), 2),
            Some('r') => (Some('\r'), 2),
            Some('t') => (Some('\t'), 2),
            Some('b') => (Some('\u{8}'), 2),
            Some('f') => (Some('\u{c}'), 2),
            Some('u') => match hex(tail) {
                Some(hi @ 0xD800..=0xDBFF) => match tail.get(6..).and_then(hex) {
                    Some(lo) => (char::decode_utf16([hi, lo]).next().and_then(Result::ok), 12),
                    None => (None, 1),
                },
                Some(u) => (char::from_u32(u.into()), 6),
                None => (None, 1),
            },
            _ => (None, 1),
        };
        match plain {
            Some(c) => {
                out.push(c);
                rest = &tail[used..];
            }
            None => {
                out.push('\\');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// How much the full names of a text's values may take up: a very long name with many values
/// under it would otherwise fill the memory.
pub(super) fn name_room(text: usize) -> usize {
    (text * 64).max(1 << 20)
}

struct Scan<'a> {
    text: &'a str,
    d: &'a [u8],
    at: usize,
    depth: usize,
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
    /// Bytes the names of the values may still take up.
    room: usize,
}

impl Scan<'_> {
    fn peek(&self) -> Option<u8> {
        self.d.get(self.at).copied()
    }

    /// Skips white space and comments; true when a line break was passed.
    fn space(&mut self) -> Option<bool> {
        let mut newline = false;
        while let Some(c) = self.peek() {
            match c {
                b'\n' => {
                    newline = true;
                    self.at += 1;
                }
                b' ' | b'\t' | b'\r' => self.at += 1,
                b'/' => match self.d.get(self.at + 1) {
                    Some(b'/') => self.at += self.text[self.at..].find('\n').unwrap_or(self.d.len() - self.at),
                    Some(b'*') => self.at += self.text[self.at + 2..].find("*/")? + 4,
                    _ => return None,
                },
                _ => break,
            }
        }
        Some(newline)
    }

    fn string(&mut self) -> Option<String> {
        let quote = self.peek()?;
        let start = self.at + 1;
        self.at = start;
        loop {
            match self.peek()? {
                b'\\' => {
                    // Over the whole character after it, which can be longer than a byte.
                    self.at += 1 + self.text.get(self.at + 1..)?.chars().next()?.len_utf8();
                }
                c if c == quote => break,
                _ => self.at += 1,
            }
        }
        self.at += 1;
        Some(unescape(&self.text[start..self.at - 1]))
    }

    /// A run of characters that make up a bare word or number.
    fn word(&mut self) -> &str {
        let start = self.at;
        while self.peek().is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$' | b'.' | b'-' | b'+') || b >= 0x80) {
            self.at += 1;
        }
        &self.text[start..self.at]
    }

    fn key(&mut self) -> Option<String> {
        match self.peek()? {
            b'"' | b'\'' => self.string(),
            b'{' | b'[' => {
                // Easy Save 3 writes a dictionary's object key as the object itself.
                let (start, leaves) = (self.at, self.leaves.len());
                let editable = std::mem::take(&mut self.editable);
                self.value("")?;
                self.leaves.truncate(leaves);
                self.editable = editable;
                Some(self.text[start..self.at].to_string())
            }
            _ => {
                let w = self.word().to_string();
                (!w.is_empty()).then_some(w)
            }
        }
    }

    fn leaf(&mut self, ptr: &str, start: usize, tok: Tok) -> Option<()> {
        self.room = self.room.checked_sub(ptr.len())?;
        self.editable.insert(ptr.to_string(), self.leaves.len());
        self.leaves.push(Leaf { start, end: self.at, tok });
        Some(())
    }

    /// After an item: a comma or a line break, or the closing bracket (left to be read).
    fn next_item(&mut self, close: u8) -> Option<()> {
        let newline = self.space()?;
        match self.peek()? {
            b',' => {
                self.at += 1;
                self.space()?;
                Some(())
            }
            c if c == close || newline => Some(()),
            _ => None,
        }
    }

    fn value(&mut self, ptr: &str) -> Option<Value> {
        let start = self.at;
        match self.peek()? {
            open @ (b'{' | b'[') => {
                self.depth += 1;
                if self.depth > MAX_DEPTH {
                    return None;
                }
                self.at += 1;
                self.space()?;
                let out = if open == b'{' {
                    let mut map = Map::new();
                    while self.peek()? != b'}' {
                        let key = self.key()?;
                        self.space()?;
                        if self.peek()? != b':' {
                            return None;
                        }
                        self.at += 1;
                        self.space()?;
                        let key = unique_key(&map, &key);
                        let v = self.value(&child(ptr, &key))?;
                        map.insert(key, v);
                        self.next_item(b'}')?;
                    }
                    Value::Object(map)
                } else {
                    let mut list = vec![];
                    while self.peek()? != b']' {
                        let v = self.value(&format!("{ptr}/{}", list.len()))?;
                        list.push(v);
                        self.next_item(b']')?;
                    }
                    Value::Array(list)
                };
                self.at += 1;
                self.depth -= 1;
                Some(out)
            }
            quote @ (b'"' | b'\'') => {
                let s = self.string()?;
                self.leaf(ptr, start, Tok::Text(quote))?;
                Some(Value::String(s))
            }
            _ => {
                let w = self.word().to_string();
                match w.as_str() {
                    "true" | "false" => {
                        self.leaf(ptr, start, Tok::Bool)?;
                        Some(Value::Bool(w == "true"))
                    }
                    "null" | "undefined" => Some(Value::Null),
                    // Shown, but JSON numbers can't hold them, so they stay as they are.
                    "NaN" | "Infinity" | "-Infinity" => Some(Value::String(w)),
                    _ => {
                        let n: Number = serde_json::from_str(&w).ok()?;
                        let whole = !w.contains(['.', 'e', 'E']);
                        self.leaf(ptr, start, if whole { Tok::Int } else { Tok::Float })?;
                        Some(Value::Number(n))
                    }
                }
            }
        }
    }
}

/// Reads `text` when it is one or more objects or lists in this looser JSON, and nothing else.
pub fn parse(text: &str) -> Option<TreeDoc> {
    let scan = || Scan { text, d: text.as_bytes(), at: 0, depth: 0, leaves: vec![], editable: HashMap::new(), room: name_room(text.len()) };
    let mut start = scan();
    start.space()?;
    if !matches!(start.peek(), Some(b'{' | b'[')) {
        return None;
    }
    let count = |what: u8| text.bytes().filter(|&c| c == what).count() as u64;
    if !crate::memory::text_fits(text.len(), || count(b',') + count(b'[') + count(b'{') + count(b'\n')) {
        return None;
    }
    let one = |many: bool| {
        let mut s = scan();
        s.space()?;
        let mut docs = vec![];
        while let Some(c) = s.peek() {
            if !matches!(c, b'{' | b'[') || (!many && !docs.is_empty()) {
                return None;
            }
            let ptr = if many { format!("/{}", docs.len()) } else { String::new() };
            docs.push(s.value(&ptr)?);
            // One object a line: two on the same line are something else.
            if !s.space()? && s.peek().is_some() {
                return None;
            }
        }
        Some((docs, s.leaves, s.editable))
    };
    let (view, leaves, mut editable, kind) = match one(false) {
        Some((mut docs, l, e)) => (docs.pop()?, l, e, KIND),
        None => {
            let (docs, l, e) = one(true)?;
            (Value::Array(docs), l, e, KIND_LINES)
        }
    };
    if leaves.is_empty() {
        return None;
    }
    // Type names stay as they are: the game picks its classes by them.
    editable.retain(|p, _| !p.ends_with("/__type") && !p.ends_with("/$type"));
    let es3 = view.as_object().is_some_and(|m| m.values().all(|v| v.get("__type").is_some_and(Value::is_string)));
    let kind = if es3 { super::es3::KIND } else { kind };
    Some(TreeDoc::new(view, editable, kind, Box::new(Lax { raw: text.as_bytes().to_vec(), leaves })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_first_decimals_and_huge_names() {
        let t = "// settings\n{\"speed\": 100.5, \"n\": 1,}";
        assert_eq!(edit(t, "/speed", 100.into()), t.replace("100.5", "100.0"));
        let t = format!("{{\"{}\":[{}],}}", "k".repeat(100_000), "1,".repeat(20_000));
        assert!(parse(&t).is_none());
    }

    fn edit(text: &str, ptr: &str, v: Value) -> String {
        let mut doc = parse(text).unwrap_or_else(|| panic!("not read: {text}"));
        assert_eq!(doc.to_bytes().unwrap(), text.as_bytes());
        doc.set(ptr, v).unwrap();
        String::from_utf8(doc.to_bytes().unwrap()).unwrap()
    }

    #[test]
    fn one_object_per_line() {
        let t = "{\"node\":\"res://Player.tscn\",\"gold\":12}\n{\"node\":\"res://Chest.tscn\",\"open\":false}\n";
        assert_eq!(parse(t).unwrap().kind_name, KIND_LINES);
        assert_eq!(edit(t, "/0/gold", 99.into()), t.replace("12", "99"));
        assert_eq!(edit(t, "/1/open", true.into()), t.replace("false", "true"));
    }

    #[test]
    fn easy_save_numbered_keys() {
        let t = r#"{"Phones":{"__type":"Dictionary","value":{8376:{"calls":3},-2:{"calls":0}}}}"#;
        assert_eq!(edit(t, "/Phones/value/8376/calls", 7.into()), t.replace("\"calls\":3", "\"calls\":7"));
        assert_eq!(parse(t).unwrap().kind_name, super::super::es3::KIND);
        assert!(parse(t).unwrap().editable.get("/Phones/__type").is_none());
    }

    #[test]
    fn odd_escapes_comments_and_trailing_commas() {
        let t = "{\n  // the run\n  name: 'It\\'s', /* a */ \"note\": \"\\”hm\\”\",\n  \"list\": [1, 2.5,],\n}\n";
        let doc = parse(t).unwrap();
        assert_eq!(doc.view.pointer("/name").unwrap(), "It's");
        assert_eq!(doc.view.pointer("/note").unwrap(), "\\”hm\\”");
        assert_eq!(edit(t, "/list/1", serde_json::json!(4.5)), t.replace("2.5", "4.5"));
        assert_eq!(edit(t, "/name", "Bo's \"x\"".into()), t.replace("It\\'s", "Bo\\'s \"x\""));
        assert_eq!(edit(t, "/note", "\\”hm".into()), t.replace("\\”hm\\”", "\\\\”hm"));
    }

    #[test]
    fn surrogate_pairs_and_cut_escapes() {
        assert_eq!(unescape(r"\ud83d\ude00 \u00e9 \u12 \"), "😀 é \\u12 \\");
    }

    #[test]
    fn other_text_is_left_alone() {
        for t in ["[Save]\nSeen=1\n", "[22, 17, 16]:30\n[1, 2, 8]:0\n", "[00:01:21]: joined\n", "{ int a = 1; }", "{\"a\":1} {\"b\":2}", "{\"cut\": 12", "[]", "{abc}", "{\"a\": hello}", "/* open"] {
            assert!(parse(t).is_none(), "{t}");
        }
    }
}
