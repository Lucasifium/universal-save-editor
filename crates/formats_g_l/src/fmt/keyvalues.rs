//! Plain-text settings and saves that aren't INI: Valve's KeyValues (`"key" { "name" "value" }`,
//! used by Source games and Steam's own .vdf files) and files where every line is one value in
//! the same shape: `name: value`, `"name" "value"` or `verb name "value"`.
//! Only the values are rewritten, so comments, spacing and line endings stay.

use crate::tree::{child, insert_unique, plain_decimal, text_to_value, unique_key, value_to_text, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "Valve KeyValues";
pub const KIND_LINES: &str = "Settings text";

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    quoted: bool,
}

#[derive(Clone, Debug)]
struct Kv {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    /// How a line reads, in a file with one value per line.
    shape: Option<Shape>,
}

impl Backend for Kv {
    fn normalize(&self, _leaf: usize, v: Value) -> Value {
        plain_decimal(v)
    }

    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let l = &self.leaves[*id];
            let old = std::str::from_utf8(&self.raw[l.start..l.end]).map_err(|e| e.to_string())?;
            p.add(l.start, l.end, value_to_text(old, v).into_bytes());
        }
        p.apply(&self.raw)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Some(s) = v.as_str() else { return Ok(()) };
        if s.contains(['\n', '\r']) {
            return Err(problem!(Letters, "this value can't contain line breaks").into());
        }
        if self.leaves[leaf].quoted {
            if s.contains('"') || s.ends_with('\\') {
                return Err("this value can't contain a double quote or end in a backslash".into());
            }
        } else if s.is_empty() || s.trim() != s || s.contains(['"', '{', '}', '#', ';']) || s.contains("//") {
            return Err("this value can't be empty, start or end with a space, or contain quotes, braces, # or ;".into());
        }
        // The line has to read the same way again.
        let l = &self.leaves[leaf];
        let ok = match self.shape {
            None => l.quoted || !(s.contains(char::is_whitespace) || s.starts_with("[$")),
            Some(shape) => {
                let from = self.raw[..l.start].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
                let to = self.raw[l.end..].iter().position(|&b| b == b'\n').map_or(self.raw.len(), |i| l.end + i);
                let part = |a: usize, b: usize| std::str::from_utf8(&self.raw[a..b]).unwrap_or_default();
                let line = format!("{}{s}{}", part(from, l.start), part(l.end, to));
                read_line(line.trim_end_matches('\r'), shape).is_some_and(|r| r.value == s && r.quoted == l.quoted)
            }
        };
        if !ok {
            return Err("this value would read as something else in this file".into());
        }
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct Out {
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
    /// Bytes the names of the values may still take up.
    room: usize,
}

impl Out {
    fn add(&mut self, map: &mut Map<String, Value>, ptr: &str, key: &str, text: &str, span: (usize, usize), quoted: bool) -> Option<()> {
        let k = insert_unique(map, key, text_to_value(text));
        let full = child(ptr, &k);
        self.room = self.room.checked_sub(full.len())?;
        self.editable.insert(full, self.leaves.len());
        self.leaves.push(Leaf { start: span.0, end: span.1, quoted });
        Some(())
    }

    fn new(text: &str) -> Self {
        Self { leaves: vec![], editable: HashMap::new(), room: super::laxjson::name_room(text.len()) }
    }

    fn doc(self, text: &str, view: Map<String, Value>, kind: &str, shape: Option<Shape>) -> TreeDoc {
        TreeDoc::new(Value::Object(view), self.editable, kind, Box::new(Kv { raw: text.as_bytes().to_vec(), leaves: self.leaves, shape }))
    }
}

enum Tok<'a> {
    Word(&'a str, (usize, usize), bool),
    Open,
    Close,
}

struct Lex<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Lex<'a> {
    /// The next word or bracket; `Err` for text this format doesn't have, `None` at the end.
    fn next(&mut self) -> Option<Result<Tok<'a>, ()>> {
        let d = self.text.as_bytes();
        loop {
            match *d.get(self.at)? {
                b' ' | b'\t' | b'\r' | b'\n' => self.at += 1,
                b'/' if d.get(self.at + 1) == Some(&b'/') => self.at += self.text[self.at..].find('\n').unwrap_or(d.len() - self.at),
                b'{' => {
                    self.at += 1;
                    return Some(Ok(Tok::Open));
                }
                b'}' => {
                    self.at += 1;
                    return Some(Ok(Tok::Close));
                }
                b'"' => {
                    let start = self.at + 1;
                    let mut i = start;
                    while let Some(&c) = d.get(i) {
                        match c {
                            b'"' => {
                                self.at = i + 1;
                                return Some(Ok(Tok::Word(&self.text[start..i], (start, i), true)));
                            }
                            b'\\' if d.get(i + 1) == Some(&b'"') => i += 2,
                            _ => i += 1,
                        }
                    }
                    return Some(Err(()));
                }
                _ => {
                    let start = self.at;
                    while d.get(self.at).is_some_and(|c| !c.is_ascii_whitespace() && !matches!(c, b'"' | b'{' | b'}')) {
                        self.at += 1;
                    }
                    return Some(Ok(Tok::Word(&self.text[start..self.at], (start, self.at), false)));
                }
            }
        }
    }
}

/// The names and values up to the closing bracket (or, outside every bracket, the end).
fn block(lex: &mut Lex, ptr: &str, depth: usize, out: &mut Out) -> Option<Map<String, Value>> {
    if depth > 64 {
        return None;
    }
    let mut map = Map::new();
    loop {
        let key = match lex.next() {
            None => return (depth == 0).then_some(map),
            Some(Ok(Tok::Close)) => return (depth > 0).then_some(map),
            // Conditions such as [$WIN32] follow a value.
            Some(Ok(Tok::Word(w, _, false))) if w.starts_with("[$") => continue,
            Some(Ok(Tok::Word(w, _, _))) if !w.is_empty() => w,
            _ => return None,
        };
        match lex.next()?.ok()? {
            Tok::Open => {
                let k = unique_key(&map, key);
                let inner = block(lex, &child(ptr, &k), depth + 1, out)?;
                map.insert(k, Value::Object(inner));
            }
            Tok::Word(w, span, quoted) => out.add(&mut map, ptr, key, w, span, quoted)?,
            Tok::Close => return None,
        }
    }
}

/// Valve's KeyValues: one or more named blocks, with the first name quoted.
fn valve(text: &str) -> Option<TreeDoc> {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("//"))?;
    if !first.starts_with('"') || !text.contains('{') {
        return None;
    }
    let mut out = Out::new(text);
    let view = block(&mut Lex { text, at: 0 }, "", 0, &mut out)?;
    (!out.leaves.is_empty() && view.values().all(Value::is_object)).then(|| out.doc(text, view, KIND, None))
}

/// The same with bare names, one thing per line (X-Morph: Defense): a name whose next line is a
/// bracket opens a block, with the kind of thing it holds in quotes behind it, and every other
/// line is a name with its value in quotes, or with nothing for an empty one.
fn bare_blocks(text: &str) -> Option<TreeDoc> {
    let mut rest = text.lines().map(str::trim).filter(|l| !l.is_empty()).peekable();
    let mut out = Out::new(text);
    // The blocks that are open: name, where it is, and what it holds so far.
    let mut open: Vec<(String, String, Map<String, Value>)> = vec![];
    let mut root = Map::new();
    while let Some(line) = rest.next() {
        if line == "}" {
            let (name, _, map) = open.pop()?;
            open.last_mut().map_or(&mut root, |b| &mut b.2).insert(name, Value::Object(map));
            continue;
        }
        let ptr = open.last().map_or("", |b| b.1.as_str()).to_owned();
        let depth = open.len();
        let map = open.last_mut().map_or(&mut root, |b| &mut b.2);
        let (name, value) = match line.split_once(" \"") {
            Some((name, v)) => (name, Some(v.strip_suffix('"').filter(|v| !v.contains('"'))?)),
            None => (line, None),
        };
        if name.len() > 200 || !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b' ')) {
            return None;
        }
        if rest.next_if_eq(&"{").is_some() {
            if depth > 64 {
                return None;
            }
            let name = unique_key(map, &value.map_or(name.to_owned(), |v| format!("{name} {v}")));
            let at = child(&ptr, &name);
            out.room = out.room.checked_sub(at.len())?;
            open.push((name, at, Map::new()));
        } else if depth == 0 {
            return None;
        } else if let Some(value) = value {
            let start = value.as_ptr() as usize - text.as_ptr() as usize;
            out.add(map, &ptr, name, value, (start, start + value.len()), true)?;
        } else {
            insert_unique(map, name, Value::from(""));
        }
    }
    (open.is_empty() && out.leaves.len() > 2).then(|| out.doc(text, root, KIND, None))
}

/// A name in a line-by-line file: a word that starts with a letter and isn't a web address or a time.
fn name_ok(s: &str) -> bool {
    s.len() <= 80 && s.starts_with(|c: char| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-' | '[' | ']' | ' ')) && s.split(' ').count() <= 3
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Colon,
    Quoted,
    Verb,
}

struct Line<'a> {
    verb: &'a str,
    key: &'a str,
    value: &'a str,
    quoted: bool,
}

fn read_line(body: &str, shape: Shape) -> Option<Line<'_>> {
    let quoted = |s: &'_ str| s.len() >= 2 && s.starts_with('"') && s.ends_with('"') && !s[1..s.len() - 1].contains('"');
    match shape {
        Shape::Colon => {
            let (key, value) = body.split_once(':')?;
            let v = value.trim();
            // `http://…`, and YAML's nested lists and blocks, aren't one value per line.
            let plain = !v.is_empty() && !v.starts_with(['/', '\\', '{', '[', '&', '*', '|', '>', '\'']) && !v.contains(": ") && !v.contains(" #");
            let key = key.trim_end();
            (plain && name_ok(key) && !body.starts_with(char::is_whitespace)).then(|| {
                let q = quoted(v);
                Line { verb: "", key, value: if q { &v[1..v.len() - 1] } else { v }, quoted: q }
            })
        }
        Shape::Quoted => {
            let t = body.trim();
            let (key, rest) = t.strip_prefix('"')?.split_once('"')?;
            let v = rest.trim_start();
            (!key.is_empty() && v.len() < rest.len() && quoted(v)).then(|| Line { verb: "", key, value: &v[1..v.len() - 1], quoted: true })
        }
        Shape::Verb => {
            let t = body.trim();
            let (verb, rest) = t.split_once(' ')?;
            let (key, v) = rest.trim_start().split_once(' ')?;
            let v = v.trim_start();
            let bare = key.strip_prefix('"').and_then(|k| k.strip_suffix('"')).unwrap_or(key);
            (name_ok(verb) && !bare.is_empty() && !bare.contains('"') && quoted(v)).then(|| Line { verb, key: bare, value: &v[1..v.len() - 1], quoted: true })
        }
    }
}

/// A file whose every line (comments aside) has the same one-value shape.
fn lines(text: &str) -> Option<TreeDoc> {
    let comment = |l: &str| {
        let t = l.trim();
        t.is_empty() || t.starts_with('#') || t.starts_with("//") || t.starts_with(';')
    };
    let shape = {
        let mut body = text.lines().filter(|l| !comment(l));
        let first = body.next()?;
        [Shape::Quoted, Shape::Verb, Shape::Colon].into_iter().find(|&s| read_line(first, s).is_some())?
    };
    let (mut out, mut root, mut n) = (Out::new(text), Map::new(), 0);
    for line in text.lines().filter(|l| !comment(l)) {
        let l = read_line(line, shape)?;
        n += 1;
        let start = l.value.as_ptr() as usize - text.as_ptr() as usize;
        let span = (start, start + l.value.len());
        if l.verb.is_empty() {
            out.add(&mut root, "", l.key, l.value, span, l.quoted)?;
        } else {
            let map = root.entry(l.verb).or_insert_with(|| Value::Object(Map::new())).as_object_mut()?;
            out.add(map, &child("", l.verb), l.key, l.value, span, l.quoted)?;
        }
    }
    (n >= 2).then(|| out.doc(text, root, KIND_LINES, Some(shape)))
}

pub fn parse(text: &str) -> Option<TreeDoc> {
    if !crate::memory::text_fits(text.len(), || (text.lines().count() + text.bytes().filter(|&b| b == b'"').count() / 2) as u64) {
        return None;
    }
    valve(text).or_else(|| bare_blocks(text)).or_else(|| lines(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(text: &str, ptr: &str, v: Value) -> String {
        let mut doc = parse(text).unwrap_or_else(|| panic!("not read: {text}"));
        assert_eq!(doc.to_bytes().unwrap(), text.as_bytes());
        doc.set(ptr, v).unwrap();
        String::from_utf8(doc.to_bytes().unwrap()).unwrap()
    }

    #[test]
    fn valve_blocks() {
        let t = "// maps\r\n\"saved\"\r\n{\r\n\t\"files\"\r\n\t{\r\n\t\t\"a.bns\"\t\"3\"\r\n\t\tbest 12 [$WIN32]\r\n\t}\r\n}\r\n";
        let doc = parse(t).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view.pointer("/saved/files/best").unwrap(), 12);
        assert_eq!(edit(t, "/saved/files/a.bns", 5.into()), t.replace("\"3\"", "\"5\""));
        let mut doc = parse("\"a\" { \"b\" \"c\" }").unwrap();
        assert!(doc.set("/a/b", "x\"y".into()).is_err());
        assert!(doc.set("/a/b", "x\\".into()).is_err());
        doc.set("/a/b", "two words".into()).unwrap();
    }

    #[test]
    fn a_value_per_line() {
        let t = "sfx_on: 1\nhud_on: True\ntime.played:1516\nname: Ash K\n";
        assert_eq!(parse(t).unwrap().kind_name, KIND_LINES);
        assert_eq!(edit(t, "/time.played", 20.into()), t.replace("1516", "20"));
        let mut doc = parse(t).unwrap();
        for bad in ["Ash: K", "[x]", "/x", "a #b"] {
            assert!(doc.set("/name", bad.into()).is_err(), "{bad}");
        }
        assert_eq!(edit(t, "/hud_on", false.into()), t.replace("True", "False"));
        let t = "\"Volume\" \"0.5\"\n\"Lang\" \"en\"\n";
        assert_eq!(edit(t, "/Lang", "de".into()), t.replace("en", "de"));
        let t = "# config\n\nuset s_music \"1\"\nuset g_zoom \"0\"\nbind \"w\" \"+forward\"\n";
        assert_eq!(edit(t, "/uset/g_zoom", 2.into()), t.replace("\"0\"", "\"2\""));
        assert_eq!(edit(t, "/bind/w", "+jump".into()), t.replace("+forward", "+jump"));
    }

    #[test]
    fn other_text_is_left_alone() {
        for t in [
            "Keyboard Rebindings\n--------\nMovement Left: A\nMovement Right: B\n",
            "name: x\nmods: [a, b]\ntime: {weekday: 1}\n",
            "name: x\nitems:\n  - a\n",
            "12:30 joined\n12:31 left\n",
            "http://a.example\nhttps://b.example\n",
            "\"Y\" \"U\"\n264\n 6.2E-07 1.3E-01\n",
            "version https://git-lfs.github.com/spec/v1\noid sha256:f4af\nsize 12\n",
            "0 3.54\n1 4.52\n",
            "\"a\" { \"b\" ",
            "gold: 5",
        ] {
            assert!(parse(t).is_none(), "{t}");
        }
    }

    #[test]
    fn blocks_with_bare_names() {
        let text = "Progress\n{\n\tDifficulty\n\treward_points \"5\"\n\tPair_String0_unsigned int0\n\t{\n\t\tint \"1\"\n\t\tint \"2\"\n\t}\n\n\tBaseReward \"WeaponUnlock\"\n\t{\n\t}\n}\n";
        let doc = parse(text).unwrap();
        assert_eq!(doc.view["Progress"]["reward_points"], 5);
        assert_eq!(doc.view["Progress"]["BaseReward WeaponUnlock"], serde_json::json!({}));
        assert_eq!(edit(text, "/Progress/reward_points", 900.into()), text.replace("\"5\"", "\"900\""));
        assert!(!doc.editable.contains_key("/Progress/Difficulty"));
        for bad in [text.replace("}\n}", "}"), text.replace("5\"", "5"), text.replace("Progress\n{", "Progress"), format!("{text}}}\n"), format!("{text}x \"1\"\n")] {
            assert!(bare_blocks(&bad).is_none(), "{bad}");
        }
    }
}
