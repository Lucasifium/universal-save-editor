//! Lua table literals (`return { ["money"] = 50, ... }`), as saved by Balatro (`.jkr`
//! after its deflate layer), Don't Starve, many LÖVE games and other Lua-scripted games.
//! Values are edited in place; everything else (key order, spacing) is kept.

use crate::tree::{child, insert_unique, num, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Str,
    Num,
    Bool,
    /// The amount inside a `to_big({[1] = 25, },1)`, as Balatro's big-number mods write one.
    Big,
    /// A whole table that may gain or lose entries (a Balatro card, an Into the Breach store).
    Table,
}

#[derive(Clone, Debug)]
struct Span {
    start: usize,
    end: usize,
    kind: Kind,
}

/// Where one entry of a table lies in the text.
struct Entry {
    /// From its key to just past its separator.
    start: usize,
    end: usize,
    value: (usize, usize),
}

/// Where a table's entries go: just past its opening brace, its closing brace, and every entry
/// by its key.
struct Place {
    open: usize,
    close: usize,
    /// No entry has its key written out: `{"a", "b"}`.
    list: bool,
    entries: HashMap<String, Entry>,
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
    spans: Vec<Span>,
    editable: HashMap<String, usize>,
    depth: usize,
    /// Filled only while a table that gained or lost entries is being written.
    places: Option<HashMap<String, Place>>,
    /// Where the amount of the `to_big(...)` just read lies.
    amount: Option<(usize, usize)>,
    /// Whether a value may be a call, `Point( 1, 2 )`.
    calls: bool,
}

impl<'a> P<'a> {
    fn new(s: &'a [u8], i: usize) -> Self {
        P { s, i, spans: vec![], editable: HashMap::new(), depth: 0, places: None, amount: None, calls: false }
    }
}

impl P<'_> {
    fn ws(&mut self) {
        loop {
            while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
                self.i += 1;
            }
            // -- comments
            if self.s[self.i..].starts_with(b"--") {
                while self.i < self.s.len() && self.s[self.i] != b'\n' {
                    self.i += 1;
                }
                continue;
            }
            break;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> Result<String, String> {
        let q = self.s[self.i];
        self.i += 1;
        let mut out = Vec::new();
        while let Some(&c) = self.s.get(self.i) {
            self.i += 1;
            match c {
                _ if c == q => return String::from_utf8(out).map_err(|_| problem!(Damaged, "bad text").into()),
                b'\\' => {
                    let e = *self.s.get(self.i).ok_or(problem!(Damaged, "bad escape"))?;
                    self.i += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'\\' | b'"' | b'\'' | b'\n' => out.push(e),
                        b'\r' => {
                            self.i += usize::from(self.s.get(self.i) == Some(&b'\n'));
                            out.push(b'\n');
                        }
                        b'0'..=b'9' => {
                            let mut n = (e - b'0') as u32;
                            for _ in 0..2 {
                                match self.s.get(self.i) {
                                    Some(d @ b'0'..=b'9') => {
                                        n = n * 10 + (d - b'0') as u32;
                                        self.i += 1;
                                    }
                                    _ => break,
                                }
                            }
                            out.push(u8::try_from(n).map_err(|_| problem!(Damaged, "bad escape"))?);
                        }
                        _ => return Err(problem!(Layout, "unsupported escape").into()),
                    }
                }
                b'\n' => return Err("line break in string".into()),
                _ => out.push(c),
            }
        }
        Err(problem!(Damaged, "unterminated string").into())
    }

    fn number(&mut self) -> Result<Value, String> {
        let start = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || b"+-.".contains(&self.s[self.i])) {
            // Stop at a sign that isn't part of an exponent.
            if (self.s[self.i] == b'-' || self.s[self.i] == b'+') && self.i > start && !matches!(self.s[self.i - 1], b'e' | b'E') {
                break;
            }
            self.i += 1;
        }
        let t = std::str::from_utf8(&self.s[start..self.i]).unwrap();
        if let Ok(i) = t.parse::<i64>() {
            return Ok(Value::from(i));
        }
        match t.parse::<f64>() {
            Ok(f) if f.is_finite() && !t.contains(['x', 'X']) => Ok(num(f)),
            _ => Err(problem!(Layout, fmt "unsupported number {t}")),
        }
    }

    fn ident(&mut self) -> Option<String> {
        let start = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_') {
            self.i += 1;
        }
        (self.i > start && !self.s[start].is_ascii_digit()).then(|| String::from_utf8_lossy(&self.s[start..self.i]).into_owned())
    }

    fn value(&mut self, ptr: &str) -> Result<Value, String> {
        self.ws();
        let start = self.i;
        let c = *self.s.get(self.i).ok_or(problem!(CutOff))?;
        let (v, kind) = match c {
            b'{' => return self.table(ptr),
            b'"' | b'\'' => (Value::String(self.string()?), Some(Kind::Str)),
            b'-' | b'.' | b'0'..=b'9' => (self.number()?, Some(Kind::Num)),
            _ => match self.ident().as_deref() {
                Some("true") => (Value::Bool(true), Some(Kind::Bool)),
                Some("false") => (Value::Bool(false), Some(Kind::Bool)),
                Some("nil") => (Value::Null, None),
                Some("to_big") => return self.big(ptr),
                Some("loadstring") => {
                    self.code()?;
                    (Value::Null, None)
                }
                Some(name) if self.calls && self.s.get(self.i) == Some(&b'(') => return self.call(ptr, name),
                _ => return Err(problem!(Layout, "unsupported value").into()),
            },
        };
        if let Some(kind) = kind {
            self.editable.insert(ptr.to_string(), self.spans.len());
            self.spans.push(Span { start, end: self.i, kind });
        }
        Ok(v)
    }

    /// `loadstring("…")`: a packed function, which stays as it is.
    fn code(&mut self) -> Result<(), String> {
        if !self.eat(b'(') {
            return Err(problem!(Layout, "unsupported value").into());
        }
        self.ws();
        if self.s.get(self.i) != Some(&b'"') {
            return Err(problem!(Layout, "unsupported value").into());
        }
        self.i += 1;
        while let Some(&c) = self.s.get(self.i) {
            self.i += if c == b'\\' { 2 } else { 1 };
            if c == b'"' {
                return if self.eat(b')') { Ok(()) } else { Err(problem!(Layout, "unsupported value").into()) };
            }
        }
        Err(problem!(Damaged, "unterminated string").into())
    }

    /// `to_big({[1] = 4000, [2] = 0, },1)`: a number when only its first part counts, else the
    /// parts of a number too large for that, to look at.
    fn big(&mut self, ptr: &str) -> Result<Value, String> {
        if !self.eat(b'(') {
            return Err(problem!(Layout, "unsupported value").into());
        }
        self.ws();
        if self.s.get(self.i) != Some(&b'{') {
            return Err(problem!(Layout, "unsupported value").into());
        }
        let parts = self.table(ptr)?;
        if !self.eat(b',') {
            return Err(problem!(Layout, "unsupported value").into());
        }
        self.ws();
        let sign = self.number()?;
        if !self.eat(b')') {
            return Err(problem!(Layout, "unsupported value").into());
        }
        let mut amount = None;
        let mut plain = true;
        for (k, v) in parts.as_object().into_iter().flatten() {
            if v.is_object() {
                return Err(problem!(Layout, "unsupported value").into());
            }
            let leaf = self.editable.remove(&child(ptr, k));
            if k == "1" {
                amount = leaf;
            } else {
                plain &= v.as_f64() == Some(0.0);
            }
        }
        match (amount, parts.get("1")) {
            (Some(leaf), Some(v)) if plain && sign == 1 && v.is_number() => {
                self.spans[leaf].kind = Kind::Big;
                self.amount = Some((self.spans[leaf].start, self.spans[leaf].end));
                self.editable.insert(ptr.to_string(), leaf);
                Ok(v.clone())
            }
            _ => Ok(parts),
        }
    }

    /// `Point( 1, 2 )` as `{ Point: { 1: 1, 2: 2 } }`.
    fn call(&mut self, ptr: &str, name: &str) -> Result<Value, String> {
        let start = self.i;
        let args = self.entries(&child(ptr, name), b')')?;
        if let Some(places) = &mut self.places {
            let entry = Entry { start, end: self.i, value: (start, self.i) };
            places.insert(ptr.to_string(), Place { open: start, close: self.i, list: false, entries: HashMap::from([(name.to_string(), entry)]) });
        }
        Ok(Value::Object(Map::from_iter([(name.to_string(), args)])))
    }

    fn table(&mut self, ptr: &str) -> Result<Value, String> {
        self.entries(ptr, b'}')
    }

    /// Several assignments in a row, `GameData = { ... } RegionData = { ... }` (an Into the
    /// Breach run): one table of them all.
    fn globals(&mut self) -> Result<Value, String> {
        self.calls = true;
        let mut root = Map::new();
        if let Some(places) = &mut self.places {
            places.insert(String::new(), Place { open: self.i, close: self.i, list: false, entries: HashMap::new() });
        }
        loop {
            self.ws();
            let start = self.i;
            if start == self.s.len() {
                return Ok(Value::Object(root));
            }
            let name = self.ident().ok_or(problem!(Layout, "expected a name"))?;
            if !self.eat(b'=') || !self.eat(b'{') || root.contains_key(&name) {
                return Err(problem!(Layout, "expected a table").into());
            }
            self.i -= 1;
            let from = self.i;
            let v = self.table(&child("", &name))?;
            let entry = Entry { start, end: self.i, value: (from, self.i) };
            if let Some(place) = self.places.as_mut().and_then(|p| p.get_mut("")) {
                place.entries.insert(name.clone(), entry);
            }
            root.insert(name, v);
        }
    }

    /// What stands between a brace or bracket and `close`.
    fn entries(&mut self, ptr: &str, close: u8) -> Result<Value, String> {
        self.depth += 1;
        if self.depth > 200 {
            return Err(problem!(Layout, "tables nested too deeply").into());
        }
        self.i += 1; // { or (
        let mut map = Map::new();
        if let Some(places) = &mut self.places {
            places.insert(ptr.to_string(), Place { open: self.i, close: self.i, list: true, entries: HashMap::new() });
        }
        let mut pos = 1;
        let mut list = true;
        loop {
            self.ws();
            if self.eat(close) {
                break;
            }
            let save = self.i;
            let key = if self.eat(b'[') {
                self.ws();
                let k = match self.s.get(self.i) {
                    Some(b'"' | b'\'') => self.string()?,
                    _ => match self.number()? {
                        Value::Number(n) => n.to_string(),
                        _ => unreachable!(),
                    },
                };
                if !self.eat(b']') || !self.eat(b'=') {
                    return Err("expected ] =".into());
                }
                Some(k)
            } else {
                match self.ident() {
                    Some(id) if self.eat(b'=') => Some(id),
                    _ => {
                        self.i = save;
                        None
                    }
                }
            };
            list &= key.is_none();
            let key = key.unwrap_or_else(|| {
                pos += 1;
                (pos - 1).to_string()
            });
            let k = crate::tree::unique_key(&map, &key);
            self.ws();
            let from = self.i;
            let v = self.value(&child(ptr, &k))?;
            let to = self.i;
            let value = self.amount.take().unwrap_or((from, to));
            insert_unique(&mut map, &key, v);
            self.ws();
            let more = self.eat(b',') || self.eat(b';');
            let end = if more { self.i } else { to };
            if let Some(place) = self.places.as_mut().and_then(|p| p.get_mut(ptr)) {
                place.entries.insert(k, Entry { start: save, end, value });
            }
            if !more {
                self.ws();
                if !self.eat(close) {
                    return Err(problem!(Layout, "expected , or }").into());
                }
                break;
            }
        }
        if let Some(place) = self.places.as_mut().and_then(|p| p.get_mut(ptr)) {
            place.close = self.i - 1;
            place.list = list;
        }
        self.depth -= 1;
        Ok(Value::Object(map))
    }
}

fn lua_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A value written as Lua text, the way the game packs it (no spaces, a comma after each entry).
fn lua_text(v: &Value) -> Result<String, String> {
    Ok(match v {
        Value::String(t) => lua_string(t),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Object(m) => {
            let mut out = String::from("{");
            for (k, v) in m {
                out.push_str(&lua_key(k));
                out.push('=');
                out.push_str(&lua_text(v)?);
                out.push(',');
            }
            out.push('}');
            out
        }
        _ => return Err("a Lua table can't hold this value".into()),
    })
}

/// Whether a table can be kept. An empty value stands for a `nil` or a packed function, which
/// stays as it was where nothing else changed.
fn storable(v: &Value) -> bool {
    match v {
        Value::Object(m) => m.values().all(storable),
        Value::Array(_) => false,
        _ => true,
    }
}

fn lua_key(k: &str) -> String {
    if k.parse::<u32>().is_ok_and(|n| n.to_string() == k) {
        format!("[{k}]")
    } else {
        format!("[{}]", lua_string(k))
    }
}

/// Patches that turn the table at `ptr` from `old` into `new`, touching only what differs.
fn table_patches(d: &str, places: &HashMap<String, Place>, ptr: &str, old: &Map<String, Value>, new: &Map<String, Value>, p: &mut Patches) -> Result<(), String> {
    let place = places.get(ptr).ok_or("a table moved")?;
    // A plain list that grew or shrank is written out as one again.
    let numbered = (1..=new.len()).all(|n| new.contains_key(&n.to_string()));
    if place.list && numbered && old.len() != new.len() {
        let mut text = String::new();
        for n in 1..=new.len() {
            let (key, moved) = (n.to_string(), (n + old.len()).saturating_sub(new.len()).to_string());
            // What was there already is copied as it stands, with the functions packed into it.
            let same = [&key, &moved].into_iter().chain(old.keys()).find(|k| old.get(*k) == new.get(&key));
            match same.and_then(|k| place.entries.get(k)).and_then(|e| d.get(e.value.0..e.value.1)) {
                Some(kept) => text.push_str(kept),
                None => text.push_str(&lua_text(&new[&key])?),
            }
            text.push_str(", ");
        }
        p.add(place.open, place.close, text.into_bytes());
        return Ok(());
    }
    let mut added = String::new();
    for (k, v) in new {
        match old.get(k) {
            Some(o) if o == v => {}
            Some(o) => {
                if let (Value::Object(o), Value::Object(v)) = (o, v) {
                    table_patches(d, places, &child(ptr, k), o, v, p)?;
                } else {
                    let (from, to) = place.entries.get(k).ok_or("a value moved")?.value;
                    p.add(from, to, lua_text(v)?.into_bytes());
                }
            }
            None => added.push_str(&format!("{}={},", lua_key(k), lua_text(v)?)),
        }
    }
    // An entry with no key of its own is counted by its place, so the ones after a removed one
    // get their number written out.
    let unkeyed = |k: &String| place.entries.get(k).filter(|e| e.start == e.value.0).map(|e| e.start);
    if let Some(gap) = old.keys().filter(|k| !new.contains_key(*k)).filter_map(unkeyed).min() {
        for k in old.keys().filter(|k| new.contains_key(*k)) {
            if let Some(at) = unkeyed(k).filter(|at| *at > gap) {
                p.add(at, at, format!("{}=", lua_key(k)).into_bytes());
            }
        }
    }
    // First, so it stays ahead of a removal that starts at the same place.
    if !added.is_empty() {
        p.add(place.open, place.open, added.into_bytes());
    }
    for k in old.keys().filter(|k| !new.contains_key(*k)) {
        let e = place.entries.get(k).ok_or("a value moved")?;
        p.add(e.start, e.end, vec![]);
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct LuaBackend {
    raw: String,
    spans: Vec<Span>,
    form: Form,
}

/// How the file holds its table.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// One table, returned or assigned.
    One,
    /// Several assignments in a row.
    Globals,
    /// The statements of a Don't Starve Together world.
    World,
}

impl LuaBackend {
    fn table_changed(&self, changes: &[(usize, Value)]) -> bool {
        changes.iter().any(|(leaf, _)| matches!(self.spans[*leaf].kind, Kind::Table))
    }
}

impl Backend for LuaBackend {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        if self.table_changed(changes) {
            let start = match self.form {
                Form::One => head(&self.raw).ok_or("not a Lua table")?.0,
                _ => 0,
            };
            let mut r = P::new(self.raw.as_bytes(), start);
            r.places = Some(HashMap::new());
            r.ws();
            let old = match self.form {
                Form::One => r.table("")?,
                Form::Globals => r.globals()?,
                Form::World => Value::Object(r.world()?),
            };
            let (Value::Object(old), Value::Object(new)) = (old, view) else { return Err("not a Lua table".into()) };
            table_patches(&self.raw, &r.places.unwrap_or_default(), "", &old, new, &mut p)?;
            return p.apply(self.raw.as_bytes());
        }
        for (leaf, v) in changes {
            let s = &self.spans[*leaf];
            let text = match (s.kind, v) {
                (Kind::Str, Value::String(t)) => lua_string(t),
                (Kind::Num | Kind::Big, Value::Number(n)) => n.to_string(),
                (Kind::Bool, Value::Bool(b)) => b.to_string(),
                _ => return Err(problem!(Kind, "this value has to keep its type").into()),
            };
            p.add(s.start, s.end, text.into_bytes());
        }
        p.apply(self.raw.as_bytes())
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match (self.spans[leaf].kind, v) {
            (Kind::Str, Value::String(_)) | (Kind::Num, Value::Number(_)) | (Kind::Bool, Value::Bool(_)) => Ok(()),
            // The sign is kept outside the amount.
            (Kind::Big, Value::Number(n)) if n.as_f64() >= Some(0.0) => Ok(()),
            (Kind::Big, Value::Number(_)) => Err("This value can't be negative".into()),
            (Kind::Table, Value::Object(_)) if storable(v) => Ok(()),
            (Kind::Table, Value::Object(_)) => Err("a Lua table can't hold this value".into()),
            _ => Err(problem!(Kind, "this value has to keep its type").into()),
        }
    }

    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.spans[leaf].kind, Kind::Table)
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        self.table_changed(changes).then(|| view == other)
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Lets the cards of a Balatro run be changed as a whole: a seal, an edition or an enhancement
/// adds entries to the card's table or takes some out.
fn balatro_cards(root: &Value, spans: &mut Vec<Span>, editable: &mut HashMap<String, usize>) {
    if root.pointer("/GAME/dollars").is_none() {
        return;
    }
    for (area, v) in root.get("cardAreas").and_then(Value::as_object).into_iter().flatten() {
        for (n, card) in v.get("cards").and_then(Value::as_object).into_iter().flatten() {
            if card.pointer("/save_fields/center").is_some() && card.get("ability").is_some_and(Value::is_object) {
                editable.insert(format!("/cardAreas/{}/cards/{}", crate::tree::esc(area), crate::tree::esc(n)), spans.len());
                spans.push(Span { start: 0, end: 0, kind: Kind::Table });
            }
        }
    }
}

/// Lets what a Don't Starve survivor carries, wears and has learned be changed as whole tables, and
/// what lies in every chest of the world: an item put in a slot is a new entry.
fn dont_starve_tables(root: &Value, survivor: &str, spans: &mut Vec<Span>, editable: &mut HashMap<String, usize>) {
    if root.pointer(&format!("{survivor}/inventory/items")).is_none_or(|v| !v.is_object()) {
        return;
    }
    for t in ["inventory/items", "inventory/equip", "builder/recipes"] {
        whole(root, format!("{survivor}/{t}"), spans, editable);
    }
    dont_starve_chests(root, spans, editable);
}

fn whole(root: &Value, p: String, spans: &mut Vec<Span>, editable: &mut HashMap<String, usize>) {
    if root.pointer(&p).is_some_and(Value::is_object) {
        editable.insert(p, spans.len());
        spans.push(Span { start: 0, end: 0, kind: Kind::Table });
    }
}

fn dont_starve_chests(root: &Value, spans: &mut Vec<Span>, editable: &mut HashMap<String, usize>) {
    for (kind, all) in root.get("ents").and_then(Value::as_object).into_iter().flatten() {
        for (n, one) in all.as_object().into_iter().flatten() {
            if one.pointer("/data/container/items").is_some() {
                whole(root, format!("/ents/{}/{}/data/container/items", crate::tree::esc(kind), crate::tree::esc(n)), spans, editable);
            }
        }
    }
}

/// Where the table starts and the name a trailing `return <name>` must repeat, for the two
/// forms: `return { ... }` and `local <name> = { ... }` followed by `return <name>` (Kingdom Rush).
fn head(text: &str) -> Option<(usize, Option<&str>)> {
    let mut t = text.trim_start();
    // A Balatro run saved with a big-number mod opens with a line for when the mod is gone.
    if let Some((_, rest)) = t.strip_prefix("if not OmegaMeta then").and_then(|r| r.split_once(" end ")) {
        t = rest.trim_start();
    }
    let lead = text.len() - t.len();
    if let Some(r) = t.strip_prefix("return") {
        return r.trim_start().starts_with('{').then_some((lead + 6, None));
    }
    // A global assignment holding the whole file (`Profile = { ... }`, Into the Breach).
    if let Some(end) = t.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        let word = &t[..end];
        if !word.is_empty() && word != "local" && !word.starts_with(|c: char| c.is_ascii_digit()) {
            if let Some(after) = t[end..].trim_start().strip_prefix('=') {
                if after.trim_start().starts_with('{') {
                    return Some((text.len() - after.len(), None));
                }
            }
            return None;
        }
    }
    let r = t.strip_prefix("local")?;
    if !r.starts_with(char::is_whitespace) {
        return None;
    }
    let r = r.trim_start();
    let end = r.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))?;
    let name = &r[..end];
    let after = r[end..].trim_start().strip_prefix('=')?;
    let skip = text.len() - after.len();
    after.trim_start().starts_with('{').then_some((skip, Some(name)))
}

pub fn looks(text: &str) -> bool {
    head(text).is_some()
}

pub fn parse(text: &str) -> Result<TreeDoc, String> {
    let Some((start, name)) = head(text) else {
        return Err(problem!(OtherFile, "not a Lua table").into());
    };
    let s = text.as_bytes();
    let mut p = P::new(s, start);
    p.ws();
    let mut root = p.table("")?;
    p.ws();
    let assigned = !text.trim_start().starts_with("return");
    let globals = name.is_none() && assigned && s.get(p.i).is_some_and(u8::is_ascii_alphabetic);
    if globals {
        p = P::new(s, 0);
        root = p.globals()?;
    }
    if let Some(name) = name {
        // `return <name>` closes the `local` form.
        let rest = &text[p.i..];
        let tail = rest.strip_prefix("return").map(str::trim).ok_or(problem!(Layout, "unexpected text after the table"))?;
        if tail != name {
            return Err(problem!(Layout, "unexpected text after the table").into());
        }
        p.i = s.len();
    }
    // A Don't Starve Together world ends with a NUL byte.
    let world = root.pointer("/world_network/persistdata").is_some() && root.get("ents").is_some();
    if p.i != s.len() && !(world && s[p.i..].iter().all(|&b| b == 0)) {
        return Err(problem!(Layout, "unexpected text after the table").into());
    }
    if world {
        return Ok(dst_world(text, root, p, Form::One));
    }
    balatro_cards(&root, &mut p.spans, &mut p.editable);
    for ptr in ["/SquadData", "/pilots"] {
        // Into the Breach: what the squad holds, and the pilots found so far.
        if root.pointer(ptr).is_some_and(Value::is_object) && (globals || root.get("stat_tracker").is_some()) {
            p.editable.insert(ptr.to_string(), p.spans.len());
            p.spans.push(Span { start: 0, end: 0, kind: Kind::Table });
        }
    }
    if root.get("heroes").is_some() {
        // Kingdom Rush Alliance: the upgrades bought, one list of numbers for each tree.
        for (tree, _) in super::kingdom_rush_names::UPGRADES {
            let ptr = format!("/upgrades/{tree}");
            if root.pointer(&ptr).is_some_and(Value::is_object) {
                p.editable.insert(ptr, p.spans.len());
                p.spans.push(Span { start: 0, end: 0, kind: Kind::Table });
            }
        }
    }
    dont_starve_tables(&root, "/playerinfo/data", &mut p.spans, &mut p.editable);
    let backend = LuaBackend { raw: text.to_string(), spans: p.spans, form: if globals { Form::Globals } else { Form::One } };
    Ok(TreeDoc::new(root, p.editable, "Lua table", Box::new(backend)))
}

/// A Don't Starve Together session file (the world of a shard): `local savedata = {}`, then
/// `tablefunctions["x_fn"] = function() return { ... } end` definitions and assignments
/// `savedata["a"]["b"] = tablefunctions["x_fn"]()` (or `= {}`), ending in `return savedata`.
/// Older worlds are one `return { ... }`, which `parse` reads.
pub fn looks_dst_session(text: &str) -> bool {
    // The game ends the file with a NUL byte.
    text.trim_start().starts_with("local savedata = {}") && text.trim_end_matches(|c: char| c.is_whitespace() || c == '\0').ends_with("return savedata")
}

impl P<'_> {
    fn keyword(&mut self, w: &str) -> bool {
        self.ws();
        let b = w.as_bytes();
        let after = self.s.get(self.i + b.len()).copied();
        if self.s[self.i..].starts_with(b) && !after.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
            self.i += b.len();
            true
        } else {
            false
        }
    }

    /// `["key"]["key"]…` after a name.
    fn index_chain(&mut self) -> Result<Vec<String>, String> {
        let mut keys = vec![];
        loop {
            self.ws();
            if self.s.get(self.i) != Some(&b'[') {
                return Ok(keys);
            }
            self.i += 1;
            self.ws();
            if !matches!(self.s.get(self.i), Some(b'"' | b'\'')) {
                return Err(problem!(Layout, "expected a quoted key").into());
            }
            keys.push(self.string()?);
            if keys.len() > 200 {
                return Err(problem!(Layout, "tables nested too deeply").into());
            }
            if !self.eat(b']') {
                return Err("expected ]".into());
            }
        }
    }

    /// The statements of a Don't Starve Together world, as the one table they build.
    fn world(&mut self) -> Result<Map<String, Value>, String> {
        let s = self.s;
        let mut root = Map::new();
        if let Some(places) = &mut self.places {
            places.insert(String::new(), Place { open: self.i, close: self.i, list: false, entries: HashMap::new() });
        }
        let mut pending: HashMap<String, (Value, HashMap<String, usize>, HashMap<String, Place>)> = HashMap::new();
        loop {
            self.ws();
            if self.i >= s.len() {
                return Err(problem!(CutOff, "the file ends before `return savedata`").into());
            }
            if self.keyword("local") {
                self.ws();
                let name = self.ident().ok_or(problem!(Layout, "expected a name"))?;
                if !self.eat(b'=') || !self.eat(b'{') || !self.eat(b'}') {
                    return Err(problem!(Layout, fmt "unexpected value for {name}"));
                }
                continue;
            }
            if self.keyword("return") {
                self.ws();
                if self.ident().as_deref() != Some("savedata") {
                    return Err(problem!(Layout, "unexpected return").into());
                }
                while self.i < s.len() && (s[self.i].is_ascii_whitespace() || s[self.i] == 0) {
                    self.i += 1;
                }
                if self.i != s.len() {
                    return Err(problem!(Layout, "unexpected text after `return savedata`").into());
                }
                break;
            }
            let name = self.ident().ok_or(problem!(Layout, "expected a statement"))?;
            let keys = self.index_chain()?;
            if !self.eat(b'=') {
                return Err(problem!(Layout, "expected =").into());
            }
            match name.as_str() {
                "tablefunctions" => {
                    let [key] = &keys[..] else { return Err(problem!(Layout, "unexpected function name").into()) };
                    if !self.keyword("function") || !self.eat(b'(') || !self.eat(b')') || !self.keyword("return") {
                        return Err(problem!(Layout, "expected function() return").into());
                    }
                    self.ws();
                    if s.get(self.i) != Some(&b'{') {
                        return Err(problem!(Layout, "expected a table").into());
                    }
                    let outer = std::mem::take(&mut self.editable);
                    let places = self.places.as_mut().map(std::mem::take);
                    let v = self.table("")?;
                    let leaves = std::mem::replace(&mut self.editable, outer);
                    let inner = self.places.as_mut().zip(places).map(|(now, before)| std::mem::replace(now, before)).unwrap_or_default();
                    if !self.keyword("end") {
                        return Err(problem!(Layout, "expected end").into());
                    }
                    pending.insert(key.clone(), (v, leaves, inner));
                }
                "savedata" => {
                    if keys.is_empty() {
                        return Err("savedata replaced".into());
                    }
                    let ptr = keys.iter().fold(String::new(), |acc, k| child(&acc, k));
                    self.ws();
                    let v = if s.get(self.i) == Some(&b'{') {
                        self.table(&ptr)?
                    } else {
                        if self.ident().as_deref() != Some("tablefunctions") {
                            return Err(problem!(Layout, "expected a table function").into());
                        }
                        let fk = self.index_chain()?;
                        let [fk] = &fk[..] else { return Err(problem!(Layout, "unexpected function name").into()) };
                        if !self.eat(b'(') || !self.eat(b')') {
                            return Err(problem!(Layout, "expected ()").into());
                        }
                        let (v, leaves, inner) = pending.remove(fk).ok_or("a table function is used before it is defined")?;
                        for (k, id) in leaves {
                            self.editable.insert(format!("{ptr}{k}"), id);
                        }
                        if let Some(places) = &mut self.places {
                            places.extend(inner.into_iter().map(|(k, place)| (format!("{ptr}{k}"), place)));
                        }
                        v
                    };
                    let mut at = &mut root;
                    for k in &keys[..keys.len() - 1] {
                        let e = at.entry(k.clone()).or_insert_with(|| Value::Object(Map::new()));
                        at = e.as_object_mut().ok_or("a value is used as a table")?;
                    }
                    at.insert(keys[keys.len() - 1].clone(), v);
                }
                _ => return Err(problem!(Layout, fmt "unexpected statement {name}")),
            }
        }
        Ok(root)
    }
}

pub fn parse_dst_session(text: &str) -> Result<TreeDoc, String> {
    if !looks_dst_session(text) {
        return Err(problem!(OtherFile, "not a Don't Starve Together session").into());
    }
    let mut p = P::new(text.as_bytes(), 0);
    let root = Value::Object(p.world()?);
    Ok(dst_world(text, root, p, Form::World))
}

fn dst_world(text: &str, root: Value, mut p: P, form: Form) -> TreeDoc {
    dont_starve_chests(&root, &mut p.spans, &mut p.editable);
    let backend = LuaBackend { raw: text.to_string(), spans: p.spans, form };
    let mut doc = TreeDoc::new(root, p.editable, "Don't Starve Together session", Box::new(backend));
    // The game cuts the days left down to the season's length when it loads the world.
    let [left, length] = ["remainingdaysinseason", "totaldaysinseason"].map(|k| format!("/world_network/persistdata/seasons/{k}"));
    if doc.view.pointer(&left).is_some() && doc.view.pointer(&length).is_some() {
        doc.rule(std::sync::Arc::new(crate::tree::Within(vec![(left, length)])));
    }
    doc
}

/// The kind name of a Don't Starve Together player file.
pub const DST_PLAYER: &str = "Don't Starve Together player";

/// A Don't Starve Together player file (`session\<id>\<player id>\0000000NNN`): a 3-byte head
/// (a 3, then the length of the Lua text in 15 bits: bits 1-7 in the second byte, bit 0 in the
/// top bit of the third and bits 8-14 below it), the text `return { ... }`, then the game's own
/// binary tail (the shard it was saved in and a packed block), kept as it is.
fn dst_player_text(d: &[u8]) -> Option<(&str, &[u8])> {
    let [3, b1, b2] = *d.get(..3)? else { return None };
    if b1 & 0x80 != 0 {
        return None;
    }
    let len = (usize::from(b2 & 0x7f) << 8) | (usize::from(b1) << 1) | usize::from(b2 >> 7);
    let text = std::str::from_utf8(d.get(3..3 + len)?).ok()?;
    let tail = &d[3 + len..];
    (text.starts_with("return {") && tail.first() == Some(&1)).then_some((text, tail))
}

pub fn looks_dst_player(d: &[u8]) -> bool {
    dst_player_text(d).is_some()
}

#[derive(Clone, Debug)]
struct DstPlayerBackend {
    lua: LuaBackend,
    tail: Vec<u8>,
    /// Leaves of the stack counts.
    counts: Vec<usize>,
}

impl Backend for DstPlayerBackend {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let text = self.lua.write(view, changes)?;
        let n = text.len();
        if n >= 0x8000 {
            return Err(problem!(TextTooLong, "the player's text would be too long for the file's length field").into());
        }
        let mut out = vec![3, ((n >> 1) & 0x7f) as u8, (((n & 1) << 7) | (n >> 8)) as u8];
        out.extend(text);
        out.extend_from_slice(&self.tail);
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.lua.check(leaf, v)?;
        // Counts are whole numbers of at least one.
        if v.is_number() && self.counts.contains(&leaf) && !v.as_i64().is_some_and(|n| (1..=65535).contains(&n)) {
            return Err("a stack holds a whole number from 1".into());
        }
        Ok(())
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        self.lua.normalize(leaf, v)
    }

    fn reshapes(&self, leaf: usize) -> bool {
        self.lua.reshapes(leaf)
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        self.lua.agrees(view, changes, other)
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Reads a player file: its Lua table as it is.
pub fn parse_dst_player(d: &[u8]) -> Result<TreeDoc, String> {
    let (text, tail) = dst_player_text(d).ok_or(problem!(OtherFile, "not a Don't Starve Together player file"))?;
    let mut doc_parts = {
        let s = text.as_bytes();
        let mut p = P::new(s, 6);
        p.ws();
        let root = p.table("")?;
        p.ws();
        if p.i != s.len() {
            return Err(problem!(Layout, "unexpected text after the table").into());
        }
        (root, p.editable, p.spans)
    };
    dont_starve_tables(&doc_parts.0, "/data", &mut doc_parts.2, &mut doc_parts.1);
    let counts = doc_parts.1.iter().filter(|(p, _)| p.ends_with("/data/stackable/stack")).map(|(_, l)| *l).collect();
    let backend = DstPlayerBackend { lua: LuaBackend { raw: text.to_string(), spans: doc_parts.2, form: Form::One }, tail: tail.to_vec(), counts };
    Ok(TreeDoc::new(doc_parts.0, doc_parts.1, DST_PLAYER, Box::new(backend)))
}

/// Beltion: a file of `GameScene.createObject("name", "Class", { ... });` calls.
const OBJECT: &str = "GameScene.createObject(";

pub fn looks_objects(text: &str) -> bool {
    text.starts_with(OBJECT)
}

/// Every object's table under its name. Two of one name (which the game never writes) are refused.
pub fn parse_objects(raw: &str) -> Result<TreeDoc, String> {
    let mut p = P::new(raw.as_bytes(), 0);
    let mut root = Map::new();
    loop {
        p.ws();
        if p.i == raw.len() {
            break;
        }
        if !raw.as_bytes()[p.i..].starts_with(OBJECT.as_bytes()) {
            return Err(problem!(OtherFile, "not an object of the game").into());
        }
        p.i += OBJECT.len();
        let mut names = vec![];
        while p.i < raw.len() && matches!(raw.as_bytes()[p.i], b'"') {
            names.push(p.string()?);
            if !p.eat(b',') {
                return Err(problem!(Layout, "expected a comma").into());
            }
            p.ws();
        }
        let name = names.into_iter().next().ok_or("an object without a name")?;
        if root.contains_key(&name) || raw.as_bytes().get(p.i) != Some(&b'{') {
            return Err(problem!(Layout, "expected a table").into());
        }
        let v = p.table(&child("", &name))?;
        if !(p.eat(b')') && p.eat(b';')) {
            return Err(problem!(Layout, "expected the end of the object").into());
        }
        root.insert(name, v);
    }
    let root = Value::Object(root);
    // The code page is told by the Russian text, so that stays as it is.
    p.editable.retain(|at, _| root.pointer(at).and_then(Value::as_str).is_none_or(str::is_ascii));
    let backend = LuaBackend { raw: raw.to_string(), spans: p.spans, form: Form::One };
    Ok(TreeDoc::new(root, p.editable, "Lua objects", Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_left_stay_within_the_season() {
        let t = "local savedata = {}\nsavedata[\"world_network\"] = {persistdata={seasons={remainingdaysinseason=12,totaldaysinseason=15}}}\nreturn savedata\n\0";
        let mut doc = parse_dst_session(t).unwrap();
        assert!(doc.set("/world_network/persistdata/seasons/remainingdaysinseason", Value::from(16)).is_err());
        doc.set("/world_network/persistdata/seasons/remainingdaysinseason", Value::from(15)).unwrap();
    }

    #[test]
    fn several_tables_with_calls() {
        let t = "GameData = {[\"network\"] = 5, [\"seed\"] = 7, \n}\n\n";
        let t = format!("{t}GAME = {{ [\"at\"] = Point( 0, 2 ), }}\n\nSquadData = {{\n[\"money\"] = 1, [\"reward\"] = {{CreateEffect({{weapon = \"Prime_Shift\",money = -2,}}), }},\n[\"storage_size\"] = 4, [\"storage_3\"] = {{}},\n}}\n \n\n");
        let mut doc = parse(&t).unwrap();
        assert_eq!(doc.view.pointer("/GAME/at/Point/2"), Some(&Value::from(2)));
        assert_eq!(doc.view.pointer("/SquadData/reward/1/CreateEffect/1/weapon"), Some(&Value::from("Prime_Shift")));
        assert_eq!(doc.to_bytes().unwrap(), t.as_bytes());
        doc.set("/GameData/network", Value::from(7)).unwrap();
        doc.set("/SquadData/money", Value::from(9)).unwrap();
        let mut squad = doc.view["SquadData"].clone();
        squad["storage_3"] = serde_json::json!({ "weapon": "Prime_Spear" });
        squad["storage_4"] = serde_json::json!({});
        squad["storage_size"] = Value::from(5);
        doc.set("/SquadData", squad).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("[\"network\"] = 7, [\"seed\"] = 7") && out.contains("[\"money\"] = 9, [\"reward\"] = {CreateEffect({weapon = \"Prime_Shift\",money = -2,}), }"));
        assert!(out.contains("[\"storage_size\"] = 5, [\"storage_3\"] = {[\"weapon\"]=\"Prime_Spear\",}"));
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert!(parse("A = { x = Point(1) } B").is_err() && parse("A = { x = Point(1) }").is_err());
    }

    #[test]
    fn a_plain_list_stays_one() {
        let t = "Profile = {\n[\"pilots\"] = {\"Pilot_Original\", \"Pilot_Miner\", },\n[\"stat_tracker\"] = {[\"games\"] = 7, }, }\n";
        let mut doc = parse(t).unwrap();
        doc.set("/pilots", serde_json::json!({ "1": "Pilot_Original", "2": "Pilot_Miner", "3": "Pilot_Rock" })).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out, t.replace("Miner\", ", "Miner\", \"Pilot_Rock\", "));
        doc.set("/pilots", serde_json::json!({ "1": "Pilot_Original" })).unwrap();
        assert!(String::from_utf8(doc.to_bytes().unwrap()).unwrap().contains("= {\"Pilot_Original\", },"));
    }

    #[test]
    fn a_list_that_grows_keeps_packed_functions() {
        let t = "return {pilots={{data={act=loadstring(\"x\")},prefab=\"axe\"},{prefab=\"log\"}},stat_tracker={}}";
        let mut doc = parse(t).unwrap();
        let mut items = doc.view["pilots"].clone();
        items["3"] = serde_json::json!({ "prefab": "rope" });
        doc.set("/pilots", items).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("{data={act=loadstring(\"x\")},prefab=\"axe\"}, {prefab=\"log\"}, {[\"prefab\"]=\"rope\",}"), "{out}");
        let axe = doc.view["pilots"]["1"].clone();
        doc.set("/pilots", serde_json::json!({ "1": axe })).unwrap();
        assert!(String::from_utf8(doc.to_bytes().unwrap()).unwrap().contains("pilots={{data={act=loadstring(\"x\")},prefab=\"axe\"}, }"));
    }

    #[test]
    fn dst_session() {
        let t = "local savedata = {}\nlocal tablefunctions = {}\ntablefunctions[\"meta_fn\"] = function()\nreturn {level_id=\"SURVIVAL_TOGETHER\",seed=5}\nend\nsavedata[\"meta\"] = tablefunctions[\"meta_fn\"]()\nsavedata[\"ents\"] = {}\ntablefunctions[\"ents_tree_fn\"] = function()\nreturn {{x=1.5,z=-2},{x=3,z=4}}\nend\nsavedata[\"ents\"][\"tree\"] = tablefunctions[\"ents_tree_fn\"]()\ntablefunctions[\"world_network_fn\"] = function()\nreturn {persistdata={clock={cycles=23,phase=\"night\"}}}\nend\nsavedata[\"world_network\"] = tablefunctions[\"world_network_fn\"]()\nreturn savedata\n\0";
        let mut doc = parse_dst_session(t).unwrap();
        assert_eq!(doc.view.pointer("/world_network/persistdata/clock/cycles"), Some(&Value::from(23)));
        assert_eq!(doc.view.pointer("/ents/tree/2/x"), Some(&Value::from(3)));
        assert_eq!(doc.to_bytes().unwrap(), t.as_bytes());
        doc.set("/world_network/persistdata/clock/cycles", Value::from(100)).unwrap();
        doc.set("/ents/tree/1/z", Value::from(7)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("clock={cycles=100,phase=\"night\"}") && out.contains("{{x=1.5,z=7},{x=3,z=4}}"));
        assert!(parse_dst_session(&t.replace("return savedata\n\0", "")).is_err());
    }

    #[test]
    fn objects_with_russian_text() {
        let t = "GameScene.createObject(\"money\", \"InventoryItem\", {\r\n\t[\"counts\"] =5,\r\n\t[\"hint\"] =\"Привет, это деньги\",\r\n\t[\"code\"] =\"a \\\r\nb\",\r\n\t[\"tm\"] ={\r\n\t\t[1] = 1,\r\n\t},\r\n});\r\nGameScene.createObject(\"Avatar\", \"Male\", {\r\n\t[\"hp\"] =2.5,\r\n});\r\n";
        let d = encoding_rs::WINDOWS_1251.encode(t).0.into_owned();
        let read = crate::formats::decode_with(&d, &crate::formats::Options::default());
        let crate::formats::Content::Tree(mut doc) = read.content else { panic!("not a tree") };
        assert_eq!((doc.kind_name.as_ref(), &doc.view["money"]["hint"]), ("Lua objects", &Value::from("Привет, это деньги")));
        assert_eq!(doc.to_bytes().unwrap(), t.as_bytes());
        doc.set("/money/counts", Value::from(700)).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), t.replace("=5", "=700").as_bytes());
        crate::edit_fuzz::edits_hold("globalgamestate.lua", &d, 10);
    }

    fn dst_player(text: &str) -> Vec<u8> {
        let n = text.len();
        let mut d = vec![3, ((n >> 1) & 0x7f) as u8, (((n & 1) << 7) | (n >> 8)) as u8];
        d.extend_from_slice(text.as_bytes());
        d.extend_from_slice(b"\x01\x00\x10F7A487E014281AF5\x00\x00\x01\xb1\x78\x9c\x00");
        d
    }

    #[test]
    fn dst_player_file() {
        let text = r#"return {x=1.5,z=2,data={inventory={items={{data={stackable={stack=7}},prefab="charcoal"},{data={finiteuses={uses=21}},prefab="pickaxe"},[5]={data={stackable={stack=4}},prefab="log"}},equip={body={data={container={items={{data={stackable={stack=9}},prefab="twigs"}}}},prefab="backpack"}}},health={health=50},hunger={hunger=99.5}},age=0,prefab="wilson"}"#;
        let d = dst_player(text);
        // The real header of a 981-byte text.
        assert_eq!(dst_player(&"x".repeat(981))[..3], [3, 0x6a, 0x83]);
        assert!(looks_dst_player(&d));
        let mut doc = parse_dst_player(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/data/inventory/items/5/data/stackable/stack", Value::from(20)).unwrap();
        assert!(doc.set("/data/inventory/items/1/data/stackable/stack", Value::from(0)).is_err());
        assert!(doc.set("/data/inventory/items/1/data/stackable/stack", Value::from(2.5)).is_err());
        doc.set("/data/health/health", Value::from(150)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[3 + text.len() + 2..], d[3 + text.len()..], "the tail is kept");
        let back = parse_dst_player(&out).unwrap();
        assert_eq!(back.view.pointer("/data/inventory/items/5/data/stackable/stack").unwrap(), 20);
        assert_eq!(back.view.pointer("/data/health/health").unwrap(), 150);
        // A slot emptied and one filled: the slots after the empty one stay where they are.
        let mut items = doc.view.pointer("/data/inventory/items").unwrap().as_object().unwrap().clone();
        items.shift_remove("1");
        items.insert("4".into(), serde_json::json!({ "prefab": "rope" }));
        doc.set("/data/inventory/items", items.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(std::str::from_utf8(&out[3..out.len() - (d.len() - 3 - text.len())]).unwrap().contains("items={[4]={[\"prefab\"]=\"rope\",},[2]={data="));
        assert!(doc.agrees_with(&parse_dst_player(&out).unwrap()));
        // Not a player file: other heads, a text that isn't a table, a cut file.
        assert!(!looks_dst_player(&d[..d.len() / 2]));
        let mut x = d.clone();
        x[0] = 4;
        assert!(!looks_dst_player(&x));
        for n in 0..d.len() {
            let _ = parse_dst_player(&d[..n]);
        }
    }

    #[test]
    fn a_global_assignment_holds_the_whole_file() {
        let t = "Profile = {[\"version\"] = 1, [\"squads\"] = {true, false, },\n}\n";
        let mut doc = parse(t).unwrap();
        assert_eq!(doc.view.pointer("/version"), Some(&Value::from(1)));
        assert_eq!(doc.to_bytes().unwrap(), t.as_bytes());
        doc.set("/squads/2", Value::Bool(true)).unwrap();
        assert!(String::from_utf8(doc.to_bytes().unwrap()).unwrap().contains("{true, true, }"));
        assert!(!looks("hello = 5"));
    }

    #[test]
    fn balatro_style() {
        let src = r#"return {["GAME"]={["dollars"]=4,["chips"]=0.5,["won"]=false,["name"]="Red \"Deck\"",[1]="a",},["x"]={1,2,3},y = -2e-05, -- note
}"#;
        let mut doc = parse(src).unwrap();
        assert_eq!(doc.view.pointer("/GAME/dollars").unwrap(), 4);
        assert_eq!(doc.view.pointer("/GAME/name").unwrap(), "Red \"Deck\"");
        assert_eq!(doc.view.pointer("/x/3").unwrap(), 3);
        assert_eq!(doc.to_bytes().unwrap(), src.as_bytes());
        doc.set("/GAME/dollars", Value::from(9999)).unwrap();
        doc.set("/GAME/won", Value::Bool(true)).unwrap();
        doc.set("/GAME/name", Value::from("Blue\nDeck")).unwrap();
        assert!(doc.set("/GAME/chips", Value::from("text")).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains(r#"["dollars"]=9999"#) && out.contains(r#""Blue\nDeck""#));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn balatro_with_a_big_number_mod() {
        let t = r#"if not OmegaMeta then return {["GAME"]={["won"]=true,},} end return {["GAME"]={["dollars"]=to_big({[1] = 25, },1),["chips"]=to_big({[1] = 4000, [2] = 0, },1),["best"]=to_big({[1] = 12.5, [2] = 3, },1),["debt"]=to_big({[1] = 7, },-1),},["cardAreas"]={["deck"]={["cards"]={[1]={["save_fields"]={["center"]="c_base",},["ability"]={["mult"]=to_big({[1] = 2, },1),},},},},},}"#;
        let mut doc = parse(t).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), t.as_bytes());
        assert_eq!(doc.view.pointer("/GAME/dollars").unwrap(), 25);
        for p in ["/GAME/best", "/GAME/best/1", "/GAME/debt"] {
            assert!(doc.view.pointer(p).is_some() && !doc.editable.contains_key(p));
        }
        doc.set("/GAME/dollars", Value::from(99)).unwrap();
        assert!(doc.set("/GAME/chips", Value::from(-1)).is_err());
        assert_eq!(String::from_utf8(doc.to_bytes().unwrap()).unwrap(), t.replace("25", "99"));
        // The amount stays inside `to_big` when a card gains an entry too.
        let mut card = doc.view.pointer("/cardAreas/deck/cards/1").unwrap().clone();
        card["seal"] = "Red".into();
        card["ability"]["mult"] = 3.into();
        doc.set("/cardAreas/deck/cards/1", card).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("to_big({[1] = 99, },1)") && out.contains(r#"["mult"]=to_big({[1] = 3, },1)"#) && out.contains(r#"["seal"]="Red""#));
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        assert!(parse(r#"return {a=to_big({[1]={}},1)}"#).is_err());
    }

    #[test]
    fn local_form() {
        let src = "local obj1 = {\n\t[\"gems\"] = 5;\n\t[\"h\"] = {\n\t\t[\"xp\"] = 0;\n\t};\n}\nreturn obj1\n";
        let mut doc = parse(src).unwrap();
        assert_eq!(doc.view.pointer("/gems").unwrap(), 5);
        assert_eq!(doc.to_bytes().unwrap(), src.as_bytes());
        doc.set("/gems", Value::from(99)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("= 99;") && out.ends_with("return obj1\n"));
        assert!(parse("local x = {}\nreturn y").is_err());
    }
}
