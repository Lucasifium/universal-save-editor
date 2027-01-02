//! Godot's own text files: settings and saves written with `ConfigFile` (`[Section]` and
//! `key = value`) and resources (`.tres`). A value can be a list, a dictionary, a vector or
//! another resource, in the notation Godot prints them in, over as many lines as it takes.
//! Only the values that change are written; every other byte stays.

use crate::tree::{child, insert_unique, int_in, num, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Int,
    /// Godot tells 1.0 from 1: a float keeps its point.
    Float,
    Bool,
    /// The text between the quotes.
    Text,
}

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    kind: Kind,
}

#[derive(Clone, Debug)]
struct Doc {
    raw: String,
    leaves: Vec<Leaf>,
}

fn token(kind: Kind, v: &Value) -> Result<String, String> {
    Ok(match kind {
        Kind::Int => int_in(v, i64::MIN as i128, i64::MAX as i128, "This number")?.to_string(),
        Kind::Float => {
            let f = v.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number))?;
            let s = f.to_string();
            if s.contains('.') { s } else { format!("{s}.0") }
        }
        Kind::Bool => v.as_bool().ok_or(problem!(OnOff))?.to_string(),
        Kind::Text => v.as_str().ok_or(problem!(Text))?.replace('\\', "\\\\").replace('"', "\\\""),
    })
}

impl Backend for Doc {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let l = &self.leaves[*id];
            p.add(l.start, l.end, token(l.kind, v)?.into_bytes());
        }
        p.apply(self.raw.as_bytes())
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if self.leaves[leaf].kind == Kind::Float { v.as_f64().map_or(v, num) } else { v }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        token(self.leaves[leaf].kind, v).map(|_| ())
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct P<'a> {
    s: &'a str,
    pos: usize,
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
    /// Where each resource inside the file has its values.
    subs: HashMap<String, usize>,
    /// The ones already shown.
    shown: HashSet<String>,
    /// Something only Godot writes was met.
    sure: bool,
}

type Res<T> = Result<T, String>;

impl P<'_> {
    fn peek(&self) -> Option<char> {
        self.s[self.pos..].chars().next()
    }
    /// Skips blanks, line ends and comments.
    fn space(&mut self) {
        while let Some(c) = self.peek() {
            if c == ';' {
                self.pos += self.s[self.pos..].find('\n').unwrap_or(self.s.len() - self.pos);
            } else if c.is_whitespace() || c == '\u{feff}' {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
    }
    fn eat(&mut self, c: char) -> bool {
        self.space();
        let hit = self.peek() == Some(c);
        if hit {
            self.pos += c.len_utf8();
        }
        hit
    }
    fn need(&mut self, c: char) -> Res<()> {
        if self.eat(c) { Ok(()) } else { Err(problem!(Layout, fmt "expected {c}")) }
    }
    fn word(&mut self) -> &str {
        let rest = &self.s[self.pos..];
        let n = rest.find(|c: char| !(c.is_alphanumeric() || "_.+-".contains(c))).unwrap_or(rest.len());
        self.pos += n;
        &rest[..n]
    }
    fn leaf(&mut self, ptr: Option<&str>, start: usize, end: usize, kind: Kind) {
        if let Some(p) = ptr {
            self.editable.insert(p.to_string(), self.leaves.len());
            self.leaves.push(Leaf { start, end, kind });
        }
    }
    /// A quoted text: what it says, and where it is between the quotes.
    fn text(&mut self) -> Res<(String, usize, usize)> {
        self.need('"')?;
        let start = self.pos;
        let mut out = String::new();
        let mut it = self.s[start..].char_indices();
        while let Some((i, c)) = it.next() {
            match c {
                '"' => {
                    self.pos = start + i + 1;
                    return Ok((out, start, start + i));
                }
                '\\' => {
                    match it.next().map(|(_, c)| c).ok_or(problem!(Damaged, "text isn't closed"))? {
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        'r' => out.push('\r'),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        u @ ('u' | 'U') => {
                            let h: String = it.by_ref().take(if u == 'u' { 4 } else { 6 }).map(|(_, c)| c).collect();
                            out.push(u32::from_str_radix(&h, 16).ok().and_then(char::from_u32).ok_or(problem!(Damaged, "bad letter code"))?);
                        }
                        c => out.push(c),
                    }
                }
                c => out.push(c),
            }
        }
        Err(problem!(Damaged, "text isn't closed").into())
    }

    fn value(&mut self, ptr: Option<&str>, depth: usize) -> Res<Value> {
        if depth > 200 {
            return Err(problem!(Layout, "nested too deep").into());
        }
        self.space();
        let at = |k: &str| ptr.map(|p| child(p, k));
        match self.peek().ok_or(problem!(Damaged, "a value is missing"))? {
            '"' => {
                let (s, a, b) = self.text()?;
                self.leaf(ptr, a, b, Kind::Text);
                Ok(Value::String(s))
            }
            // A name (`&"idle"`) or, in older versions, a path (`@"World"`).
            '&' | '@' | '^' => {
                self.sure = true;
                self.pos += 1;
                let (s, a, b) = self.text()?;
                self.leaf(ptr, a, b, Kind::Text);
                Ok(Value::String(s))
            }
            '[' => {
                self.sure = true;
                self.pos += 1;
                self.items(ptr, ']', depth).map(Value::Array)
            }
            '{' => {
                self.sure = true;
                self.pos += 1;
                let mut m = Map::new();
                while !self.eat('}') {
                    let key = match self.value(None, depth + 1)? {
                        Value::String(s) => s,
                        other => other.to_string(),
                    };
                    self.need(':')?;
                    let key = unique_key(&m, &key);
                    let v = self.value(at(&key).as_deref(), depth + 1)?;
                    m.insert(key, v);
                    if !self.eat(',') {
                        self.need('}')?;
                        break;
                    }
                }
                Ok(Value::Object(m))
            }
            _ => {
                let start = self.pos;
                let w = self.word().to_string();
                let end = self.pos;
                match w.as_str() {
                    "true" | "false" => {
                        self.leaf(ptr, start, end, Kind::Bool);
                        return Ok(Value::Bool(w == "true"));
                    }
                    "null" | "nil" => return Ok(Value::Null),
                    "inf" | "-inf" | "inf_neg" | "nan" => return Ok(Value::String(w)),
                    _ => {}
                }
                if w.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')) {
                    if let Ok(n) = w.parse::<i64>() {
                        self.leaf(ptr, start, end, Kind::Int);
                        return Ok(Value::from(n));
                    }
                    let f = w.parse::<f64>().ok().filter(|f| f.is_finite()).ok_or(problem!(Number))?;
                    self.leaf(ptr, start, end, Kind::Float);
                    return Ok(num(f));
                }
                if w.is_empty() {
                    return Err("not a Godot value".into());
                }
                // `Array[String]([...])`: what the list holds is told in brackets.
                if self.eat('[') {
                    let n = self.s[self.pos..].find("](").ok_or("not a Godot value")?;
                    self.pos += n + 1;
                }
                self.need('(')?;
                self.sure = true;
                match w.as_str() {
                    "Array" | "Dictionary" => {
                        let v = self.value(ptr, depth + 1)?;
                        self.need(')')?;
                        Ok(v)
                    }
                    "SubResource" => {
                        let id = match self.value(None, depth + 1)? {
                            Value::String(s) => s,
                            other => other.to_string(),
                        };
                        self.need(')')?;
                        match self.subs.get(&id).copied().filter(|_| ptr.is_some() && !self.shown.contains(&id)) {
                            Some(body) => {
                                let back = std::mem::replace(&mut self.pos, body);
                                self.shown.insert(id);
                                let m = self.pairs(ptr, depth + 1)?;
                                self.pos = back;
                                Ok(Value::Object(m))
                            }
                            None => Ok(Value::String(format!("<{id}>"))),
                        }
                    }
                    "Object" => {
                        self.space();
                        let mut m = Map::from_iter([("__class__".to_string(), Value::String(self.word().to_string()))]);
                        while self.eat(',') {
                            let (k, _, _) = self.text()?;
                            self.need(':')?;
                            let k = unique_key(&m, &k);
                            let v = self.value(at(&k).as_deref(), depth + 1)?;
                            m.insert(k, v);
                        }
                        self.need(')')?;
                        Ok(Value::Object(m))
                    }
                    // What points at something else is shown and left alone.
                    "ExtResource" | "Resource" | "NodePath" | "RID" | "Signal" | "Callable" => {
                        let v = self.items(None, ')', depth)?;
                        let s = v.first().map_or_else(String::new, |v| v.as_str().map_or_else(|| v.to_string(), str::to_string));
                        Ok(Value::String(if w == "NodePath" { s } else { format!("<{s}>") }))
                    }
                    "PackedByteArray" if self.s[self.pos..].trim_start().starts_with('"') => {
                        let v = self.items(None, ')', depth)?;
                        Ok(v.into_iter().next().unwrap_or_default())
                    }
                    // Vector2(1, 2), Color(...), PackedStringArray(...): the numbers or texts in order.
                    _ => self.items(ptr, ')', depth).map(Value::Array),
                }
            }
        }
    }

    fn items(&mut self, ptr: Option<&str>, close: char, depth: usize) -> Res<Vec<Value>> {
        let mut out = vec![];
        while !self.eat(close) {
            out.push(self.value(ptr.map(|p| format!("{p}/{}", out.len())).as_deref(), depth + 1)?);
            if !self.eat(',') {
                self.need(close)?;
                break;
            }
        }
        Ok(out)
    }

    /// `key = value` lines up to the next section.
    fn pairs(&mut self, ptr: Option<&str>, depth: usize) -> Res<Map<String, Value>> {
        let mut m = Map::new();
        loop {
            self.space();
            if self.peek().is_none_or(|c| c == '[') {
                return Ok(m);
            }
            let eq = self.s[self.pos..].find(['=', '\n']).filter(|n| self.s.as_bytes()[self.pos + n] == b'=').ok_or("a line without a value")?;
            let key = self.s[self.pos..self.pos + eq].trim();
            let key = unique_key(&m, key.strip_prefix('"').and_then(|k| k.strip_suffix('"')).unwrap_or(key));
            self.pos += eq + 1;
            let v = self.value(ptr.map(|p| child(p, &key)).as_deref(), depth)?;
            // Nothing else may follow on the line.
            let rest = self.s[self.pos..].split('\n').next().unwrap_or("").trim_start();
            if !rest.is_empty() && !rest.starts_with(';') {
                return Err("something follows the value".into());
            }
            m.insert(key, v);
        }
    }

    /// `[resource]`, `[sub_resource type="Resource" id="1"]`: the first word, and the rest.
    fn header(&mut self) -> Res<(String, HashMap<String, String>)> {
        self.need('[')?;
        let mut kind = String::new();
        let mut tags = HashMap::new();
        while !self.eat(']') {
            let w = self.word().to_string();
            if self.eat('=') {
                let v = self.value(None, 0)?;
                tags.insert(w, v.as_str().map_or_else(|| v.to_string(), str::to_string));
            } else if kind.is_empty() && !w.is_empty() {
                kind = w;
            } else {
                return Err(problem!(Damaged, "bad section").into());
            }
        }
        Ok((kind, tags))
    }

    fn resource(&mut self) -> Res<Value> {
        // First where everything is, then what it says: a part is shown where it is used.
        let (mut main, mut order) = (None, vec![]);
        while self.pos < self.s.len() {
            self.space();
            if self.pos == self.s.len() {
                break;
            }
            let (kind, tags) = self.header()?;
            match kind.as_str() {
                "sub_resource" => {
                    let id = tags.get("id").cloned().unwrap_or_default();
                    order.push(id.clone());
                    self.subs.insert(id, self.pos);
                }
                "resource" => main = Some(self.pos),
                _ => {}
            }
            self.pairs(None, 0)?;
        }
        self.pos = main.ok_or(problem!(Missing, "no resource in the file"))?;
        let mut root = self.pairs(Some(""), 0)?;
        for id in order {
            if self.shown.insert(id.clone()) {
                self.pos = self.subs[&id];
                let key = unique_key(&root, &id);
                let v = self.pairs(Some(&child("", &key)), 0)?;
                root.insert(key, Value::Object(v));
            }
        }
        Ok(Value::Object(root))
    }

    fn config(&mut self) -> Res<Value> {
        let mut root = self.pairs(Some(""), 0)?;
        while self.pos < self.s.len() {
            // A section's name is everything between the brackets.
            let line = self.s[self.pos..].split('\n').next().unwrap_or("");
            let name = line.trim().strip_prefix('[').and_then(|n| n.split_once(']')).filter(|(_, r)| r.trim().is_empty() || r.trim_start().starts_with(';')).ok_or(problem!(Damaged, "bad section"))?.0;
            self.pos += line.len();
            let key = unique_key(&root, name.trim());
            let v = self.pairs(Some(&child("", &key)), 0)?;
            insert_unique(&mut root, &key, Value::Object(v));
        }
        Ok(Value::Object(root))
    }
}

/// `None` when the file isn't one only Godot writes (a plain INI file is left to the INI reader).
pub fn parse(text: &str) -> Option<TreeDoc> {
    let res = text.trim_start_matches('\u{feff}').trim_start().lines().find(|l| !l.starts_with(';') && !l.trim().is_empty()).is_some_and(|l| l.starts_with("[gd_resource"));
    if !res && !text.contains(['(', '{', '[']) {
        return None;
    }
    let mut p = P { s: text, pos: 0, leaves: vec![], editable: HashMap::new(), subs: HashMap::new(), shown: HashSet::new(), sure: false };
    let view = if res { p.resource() } else { p.config() }.ok()?;
    if p.leaves.is_empty() || !(res || p.sure) {
        return None;
    }
    let kind = if res { "Godot resource (.tres)" } else { "Godot config" };
    Some(TreeDoc::new(view, p.editable, kind, Box::new(Doc { raw: text.to_string(), leaves: p.leaves })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const CONFIG: &str = "; notes\r\n[Player]\r\nname   = \"Mi\\\"ra\nRune\" ; text\r\nlevel=  42\r\nratio = 1.0\r\nposition = Vector2(12.5, -4)\r\nalias = &\"hero\"\r\nhome = NodePath(\"World/Player\")\r\nbag = [\r\n  1,\r\n  \"rope\",\r\n]\r\nbig = inf\r\n\r\n[My items]\r\nitems = {\"potion\": 3, 7: {\"a\": [true]}}\r\nlist = Array[String]([\"x\"])\r\n";

    #[test]
    fn a_config_edits_in_place() {
        let mut doc = parse(CONFIG).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), CONFIG.as_bytes());
        assert_eq!(doc.view["Player"], json!({"name": "Mi\"ra\nRune", "level": 42, "ratio": 1.0, "position": [12.5, -4], "alias": "hero", "home": "World/Player", "bag": [1, "rope"], "big": "inf"}));
        assert_eq!(doc.view["My items"], json!({"items": {"potion": 3, "7": {"a": [true]}}, "list": ["x"]}));
        doc.set("/Player/name", json!("a\\b\"c")).unwrap();
        doc.set("/Player/ratio", json!(2.0)).unwrap();
        doc.set("/Player/position/1", json!(8)).unwrap();
        doc.set("/Player/bag/1", json!("lamp")).unwrap();
        doc.set("/My items/items/7/a/0", json!(false)).unwrap();
        assert!(!doc.editable.contains_key("/Player/home"), "a path is only shown");
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        let want = CONFIG.replace("Mi\\\"ra\nRune", "a\\\\b\\\"c").replace("1.0\r", "2.0\r").replace("-4)", "8)").replace("rope", "lamp").replace("true", "false");
        assert_eq!(out, want);
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    /// A resource inside the file is shown where it is used, one nothing uses by its own name.
    #[test]
    fn a_resource_shows_its_parts_in_place() {
        let text = "[gd_resource type=\"Resource\" script_class=\"PlayerData\" load_steps=3 format=3 uid=\"uid://x\"]\n\n[ext_resource type=\"Script\" path=\"res://p.gd\" id=\"1_s\"]\n\n[sub_resource type=\"Resource\" id=\"stats\"]\ngold = 100\n\n[sub_resource type=\"Resource\" id=\"loose\"]\nhp = 5\n\n[resource]\nscript = ExtResource(\"1_s\")\nstats = SubResource(\"stats\")\nagain = SubResource(\"stats\")\ntags = Array[ExtResource(\"1_s\")]([SubResource(\"loose\")])\n";
        let mut doc = parse(text).unwrap();
        assert_eq!(*doc.view, json!({"script": "<1_s>", "stats": {"gold": 100}, "again": "<stats>", "tags": [{"hp": 5}]}));
        doc.set("/stats/gold", json!(9999)).unwrap();
        doc.set("/tags/0/hp", json!(6)).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), text.replace("gold = 100", "gold = 9999").replace("hp = 5", "hp = 6").into_bytes());
    }

    #[test]
    fn other_files_are_left_alone() {
        for t in ["[Player]\nGold=5\nName=Ash (the hero)\n", "[a]\nb=c [d]\n", "{\"a\": 1}", "[1, 2, 3]", "", "[", "[gd_resource", "[gd_resource]\n[resource]\na = {", "a = \"\\", "[x]\ny = Vector2("] {
            assert!(parse(t).is_none(), "{t}");
        }
        for n in 0..CONFIG.len() {
            if CONFIG.is_char_boundary(n) {
                let _ = parse(&CONFIG[..n]);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("CONFIG", CONFIG.as_bytes(), 30);
    }
}
