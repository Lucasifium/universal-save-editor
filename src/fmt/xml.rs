//! XML saves (Stardew Valley, .NET XmlSerializer, many Unity games).
//!
//! A small span-tracking parser: every editable text node and attribute value keeps
//! its exact byte range, and saving only rewrites those ranges — declarations,
//! comments, whitespace and attribute order stay byte-for-byte identical.

use crate::pointers::{PtrMap, ROOT};
use crate::tree::{esc, plain_decimal, text_to_value, value_to_text, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::collections::HashMap;

pub mod backpack;
mod sets;
pub mod info;

/// Where a value is in the file. A big save has millions of these, so they hold nothing that can
/// be read from the file again.
#[derive(Clone, Debug)]
enum Leaf {
    /// Text between tags (`cdata` = inside <![CDATA[ ]]>, written unescaped).
    Text { start: u32, end: u32, cdata: bool },
    /// Attribute value between its quotes.
    Attr { start: u32, end: u32, quote: u8 },
    /// `<name/>` with no attributes — becomes `<name>text</name>` when given a value.
    Empty { start: u32, end: u32 },
    /// An entry of a list that is present or not (see `sets`).
    Member(Box<Member>),
    /// A field of a backpack slot's row (see `backpack`).
    Slot(backpack::Field),
}

#[derive(Clone, Debug)]
struct Member {
    container: usize,
    key: String,
    /// Its elements in the file.
    spans: Vec<(usize, usize)>,
}

impl Leaf {
    /// Where the leaf's text starts, for the leaves that rewrite some.
    fn start(&self) -> Option<usize> {
        match self {
            Leaf::Text { start, .. } | Leaf::Attr { start, .. } | Leaf::Empty { start, .. } => Some(*start as usize),
            Leaf::Member(_) | Leaf::Slot(_) => None,
        }
    }
}

/// An element of a file that has been read through once: where it is. Its name, attributes and
/// text are read from the file again when they are asked for (`Elem`).
struct Span {
    tag_start: u32,
    /// Where the start tag ends; the end of the element when it closes itself.
    content_start: u32,
    tag_end: u32,
    /// The element after this one and all inside it, in the file's order.
    next: u32,
}

/// The elements of a file, in the order they start.
struct Elems<'a> {
    s: &'a str,
    spans: Vec<Span>,
}

#[derive(Clone, Copy)]
struct Elem<'a> {
    all: &'a Elems<'a>,
    i: u32,
}

struct Attr<'a> {
    name: &'a str,
    start: usize,
    end: usize,
    quote: u8,
    /// None if it has unknown entities.
    value: Option<Cow<'a, str>>,
}

struct Text<'a> {
    start: usize,
    end: usize,
    cdata: bool,
    /// Unescaped; None if it has unknown entities.
    value: Option<Cow<'a, str>>,
}

impl<'a> Elem<'a> {
    fn span(&self) -> &'a Span {
        &self.all.spans[self.i as usize]
    }
    fn tag_start(&self) -> usize {
        self.span().tag_start as usize
    }
    fn tag_end(&self) -> usize {
        self.span().tag_end as usize
    }
    fn content_start(&self) -> usize {
        self.span().content_start as usize
    }
    fn self_closing(&self) -> bool {
        self.span().content_start == self.span().tag_end
    }
    fn reader(&self, pos: usize) -> P<'a> {
        P { s: self.all.s, b: self.all.s.as_bytes(), pos }
    }
    fn name(&self) -> &'a str {
        self.reader(self.tag_start() + 1).name().unwrap_or_default()
    }
    fn children(&self) -> impl Iterator<Item = Elem<'a>> + 'a {
        let (all, end) = (self.all, self.span().next);
        let mut i = self.i + 1;
        std::iter::from_fn(move || {
            (i < end).then(|| {
                let e = Elem { all, i };
                i = e.span().next;
                e
            })
        })
    }
    fn child(&self, name: &str) -> Option<Elem<'a>> {
        self.children().find(|c| c.name() == name)
    }
    fn attrs(&self) -> impl Iterator<Item = Attr<'a>> + 'a {
        let mut p = self.reader(self.tag_start() + 1);
        let _ = p.name();
        std::iter::from_fn(move || p.attr().ok().flatten())
    }
    fn attr(&self, name: &str) -> Option<Attr<'a>> {
        self.attrs().find(|a| a.name == name)
    }
    /// The pieces of text directly inside it.
    fn texts(&self) -> impl Iterator<Item = Text<'a>> + 'a {
        let mut p = self.reader(self.content_start());
        let mut children = self.children();
        let closed = self.self_closing();
        std::iter::from_fn(move || {
            while !closed {
                match p.content().ok()? {
                    Content::Text(t) => return Some(t),
                    Content::Skipped => {}
                    Content::Child => p.pos = children.next()?.tag_end(),
                    Content::End => return None,
                }
            }
            None
        })
    }
}

/// What comes next inside an element.
enum Content<'a> {
    Text(Text<'a>),
    /// A comment or processing instruction.
    Skipped,
    /// Another element starts here.
    Child,
    /// `</`
    End,
}

struct P<'a> {
    s: &'a str,
    b: &'a [u8],
    pos: usize,
}

impl<'a> P<'a> {
    fn starts(&self, t: &str) -> bool {
        self.b[self.pos..].starts_with(t.as_bytes())
    }
    fn skip_until(&mut self, t: &str) -> Result<(), String> {
        let rest = &self.s[self.pos..];
        let i = rest.find(t).ok_or_else(|| problem!(Damaged, fmt "unterminated {t}"))?;
        self.pos += i + t.len();
        Ok(())
    }
    fn ws(&mut self) {
        while self.pos < self.b.len() && self.b[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }
    fn name(&mut self) -> Result<&'a str, String> {
        let start = self.pos;
        while self.pos < self.b.len() && !self.b[self.pos].is_ascii_whitespace() && !b"/>=".contains(&self.b[self.pos]) {
            self.pos += 1;
        }
        if start == self.pos {
            return Err(problem!(Layout, fmt "expected a name at byte {start}"));
        }
        Ok(&self.s[start..self.pos])
    }
    /// Comments, processing instructions and DOCTYPE outside the root.
    fn misc(&mut self) -> Result<(), String> {
        loop {
            self.ws();
            if self.starts("<?") {
                self.skip_until("?>")?;
            } else if self.starts("<!--") {
                self.skip_until("-->")?;
            } else if self.starts("<!DOCTYPE") || self.starts("<!doctype") {
                let mut depth = 0;
                while self.pos < self.b.len() {
                    match self.b[self.pos] {
                        b'[' => depth += 1,
                        b']' => depth -= 1,
                        b'>' if depth == 0 => {
                            self.pos += 1;
                            break;
                        }
                        _ => {}
                    }
                    self.pos += 1;
                }
            } else {
                return Ok(());
            }
        }
    }
    /// The next attribute of a start tag, or None at its end.
    fn attr(&mut self) -> Result<Option<Attr<'a>>, String> {
        self.ws();
        if self.starts("/>") || self.starts(">") {
            return Ok(None);
        }
        let name = self.name()?;
        self.ws();
        if !self.starts("=") {
            return Err(problem!(Layout, fmt "expected '=' after attribute {name}"));
        }
        self.pos += 1;
        self.ws();
        let quote = *self.b.get(self.pos).ok_or(problem!(CutOff))?;
        if quote != b'"' && quote != b'\'' {
            return Err("attribute value must be quoted".into());
        }
        self.pos += 1;
        let start = self.pos;
        while self.pos < self.b.len() && self.b[self.pos] != quote {
            self.pos += 1;
        }
        if self.pos >= self.b.len() {
            return Err(problem!(Damaged, "unterminated attribute").into());
        }
        let end = self.pos;
        self.pos += 1;
        Ok(Some(Attr { name, start, end, quote, value: unescape(&self.s[start..end]) }))
    }
    /// What comes next inside an element, stepping past it unless it is a tag.
    fn content(&mut self) -> Result<Content<'a>, String> {
        if self.pos >= self.b.len() {
            return Err(problem!(Damaged, "unclosed element").into());
        }
        if self.starts("</") {
            return Ok(Content::End);
        } else if self.starts("<!--") {
            self.skip_until("-->")?;
            return Ok(Content::Skipped);
        } else if self.starts("<![CDATA[") {
            let start = self.pos + 9;
            self.skip_until("]]>")?;
            let end = self.pos - 3;
            return Ok(Content::Text(Text { start, end, cdata: true, value: Some(self.s[start..end].into()) }));
        } else if self.starts("<?") {
            self.skip_until("?>")?;
            return Ok(Content::Skipped);
        } else if self.starts("<") {
            return Ok(Content::Child);
        }
        let start = self.pos;
        while self.pos < self.b.len() && self.b[self.pos] != b'<' {
            self.pos += 1;
        }
        Ok(Content::Text(Text { start, end: self.pos, cdata: false, value: unescape(&self.s[start..self.pos]) }))
    }
    /// Reads the element that starts here, and all inside it.
    fn element(&mut self) -> Result<Vec<Span>, String> {
        let mut spans: Vec<Span> = vec![];
        // The elements still open, outermost first.
        let mut open: Vec<(u32, &str)> = vec![];
        loop {
            if open.len() > 512 {
                return Err(problem!(Layout, "nested too deep").into());
            }
            let tag_start = self.pos as u32;
            if !self.starts("<") {
                return Err(problem!(Layout, fmt "expected '<' at byte {}", self.pos));
            }
            self.pos += 1;
            let name = self.name()?;
            while self.attr()?.is_some() {}
            let closed = self.starts("/>");
            self.pos += if closed { 2 } else { 1 };
            let (at, i) = (self.pos as u32, spans.len() as u32);
            spans.push(Span { tag_start, content_start: at, tag_end: at, next: i + 1 });
            if !closed {
                open.push((i, name));
            }
            // On to the next element that starts, closing those that end before it.
            loop {
                let Some(&(i, name)) = open.last() else { return Ok(spans) };
                match self.content()? {
                    Content::Text(_) | Content::Skipped => {}
                    Content::Child => break,
                    Content::End => {
                        self.pos += 2;
                        let end_name = self.name()?;
                        if end_name != name {
                            return Err(problem!(Damaged, fmt "</{end_name}> doesn't match <{name}>"));
                        }
                        self.ws();
                        if !self.starts(">") {
                            return Err(problem!(Layout, "expected '>'").into());
                        }
                        self.pos += 1;
                        let next = spans.len() as u32;
                        let e = &mut spans[i as usize];
                        (e.tag_end, e.next) = (self.pos as u32, next);
                        open.pop();
                    }
                }
            }
        }
    }
}

/// Decode XML entities; None if there's an entity we don't know (kept read-only).
pub(super) fn unescape(s: &str) -> Option<Cow<'_, str>> {
    if !s.contains('&') {
        return Some(s.into());
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let semi = rest[i..].find(';')? + i;
        let ent = &rest[i + 1..semi];
        let ch = match ent {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ if ent.starts_with("#x") || ent.starts_with("#X") => char::from_u32(u32::from_str_radix(&ent[2..], 16).ok()?)?,
            _ if ent.starts_with('#') => char::from_u32(ent[1..].parse().ok()?)?,
            _ => return None,
        };
        out.push(ch);
        rest = &rest[semi + 1..];
    }
    out.push_str(rest);
    Some(out.into())
}

fn escape(s: &str, quote: Option<u8>) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if quote == Some(b'"') => out.push_str("&quot;"),
            '\'' if quote == Some(b'\'') => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// The error of a file whose tree would not fit in the free memory.
pub const TOO_BIG: &str = "too big for the tree view";

/// Refuses a file whose tree wouldn't fit in the free memory (a late-game X4 save is a 150 MB
/// text and used to run the editor out of memory): values are about its `=` signs and half its tags.
fn check_size(s: &str) -> Result<(), String> {
    if u32::try_from(s.len()).is_err() {
        crate::progress::note_too_big(s.len());
        return Err(TOO_BIG.into()); // places in the file are kept in 32 bits
    }
    let count = |what: u8| s.bytes().filter(|&c| c == what).count() as u64;
    if !crate::memory::text_fits(s.len(), || count(b'=') + count(b'<') / 2) {
        return Err(TOO_BIG.into());
    }
    Ok(())
}

/// Reads the whole file through; the first element is the root.
fn parse_root(s: &str) -> Result<Elems<'_>, String> {
    check_size(s)?;
    let mut p = P { s, b: s.as_bytes(), pos: 0 };
    p.misc()?;
    let spans = p.element()?;
    p.misc()?;
    p.ws();
    if p.pos != p.b.len() {
        return Err(problem!(Damaged, "extra content after the root element").into());
    }
    Ok(Elems { s, spans })
}

impl Elems<'_> {
    fn root(&self) -> Elem<'_> {
        Elem { all: self, i: 0 }
    }
}

pub fn looks_like_xml(t: &str) -> bool {
    t.trim_start().starts_with('<') && parse_root(t.trim()).is_ok()
}

struct Builder {
    leaves: Vec<Leaf>,
    editable: PtrMap,
    /// Element names that are always shown as a list, even when there is only one.
    lists: &'static [&'static str],
    /// The named dialect's whole-number values: for each leaf, its type (see `RANGES`).
    ranges: Vec<u8>,
}

impl Builder {
    fn new(lists: &'static [&'static str]) -> Self {
        Self { leaves: vec![], editable: PtrMap::new(), lists, ranges: vec![] }
    }

    fn leaf(&mut self, at: u32, leaf: Leaf) {
        self.editable.set(at, self.leaves.len());
        self.leaves.push(leaf);
    }

    fn text(&mut self, at: u32, t: &Text, value: &str) -> Value {
        self.leaf(at, Leaf::Text { start: t.start as u32, end: t.end as u32, cdata: t.cdata });
        if t.cdata {
            Value::String(value.to_string())
        } else {
            text_to_value(value)
        }
    }

    fn attr(&mut self, at: u32, a: &Attr) -> Value {
        match &a.value {
            Some(t) => {
                self.leaf(at, Leaf::Attr { start: a.start as u32, end: a.end as u32, quote: a.quote });
                text_to_value(t)
            }
            None => Value::String(String::new()),
        }
    }

    /// The value of `e`, whose place among the editable values' pointers is `at`.
    fn view(&mut self, e: Elem, at: u32) -> Value {
        let has_attrs = e.attrs().next().is_some();
        // The children by name, in the order the names first occur.
        let mut groups: Vec<(&str, Vec<Elem>)> = Vec::new();
        let mut by_name: HashMap<&str, usize> = HashMap::new();
        for c in e.children() {
            let name = c.name();
            // Few names: looked through. Many: kept in a map as well.
            let known = if groups.last().is_some_and(|g| g.0 == name) {
                Some(groups.len() - 1)
            } else if groups.len() <= 16 {
                groups.iter().position(|g| g.0 == name)
            } else {
                if by_name.is_empty() {
                    by_name.extend(groups.iter().enumerate().map(|(i, g)| (g.0, i)));
                }
                by_name.get(name).copied()
            };
            match known {
                Some(i) => groups[i].1.push(c),
                None => {
                    if !by_name.is_empty() {
                        by_name.insert(name, groups.len());
                    }
                    groups.push((name, vec![c]));
                }
            }
        }
        if !has_attrs && groups.is_empty() {
            let mut texts = e.texts();
            return match (texts.next(), texts.next()) {
                (None, _) => {
                    let at_end = e.content_start() as u32;
                    self.leaf(at, if e.self_closing() { Leaf::Empty { start: e.tag_start() as u32, end: at_end } } else { Leaf::Text { start: at_end, end: at_end, cdata: false } });
                    Value::String(String::new())
                }
                (Some(Text { value: Some(v), start, end, cdata }), None) => self.text(at, &Text { start, end, cdata, value: None }, &v),
                _ => Value::String(e.texts().filter_map(|t| t.value).collect()),
            };
        }
        let mut map = Map::with_capacity(if has_attrs { e.attrs().count() } else { 0 } + groups.len());
        for a in e.attrs() {
            let key = format!("@{}", a.name);
            let below = self.editable.child_or_add(at, &esc(&key));
            let v = self.attr(below, &a);
            map.insert(key, v);
        }
        let meaningful = e.texts().find(|t| t.cdata || t.value.as_deref().is_none_or(|s| !s.trim().is_empty()));
        if let Some(t @ Text { value: Some(_), .. }) = &meaningful {
            let below = self.editable.child_or_add(at, "#text");
            let v = self.text(below, t, t.value.as_deref().unwrap_or_default());
            map.insert("#text".into(), v);
        }
        for (name, elems) in groups {
            let below = self.editable.child_or_add(at, &esc(name));
            let v = match elems.as_slice() {
                [one] if !self.lists.contains(&name) => self.view(*one, below),
                _ => elems.iter().enumerate().map(|(i, c)| {
                    let item = self.editable.item_or_add(below, i);
                    self.view(*c, item)
                }).collect(),
            };
            map.insert(name.to_string(), v);
        }
        Value::Object(map)
    }
}

impl Builder {
    /// The "named" dialect (Dragon's Dogma, Amnesia): every element has a `name` attribute that
    /// becomes its key, `<class>` is an object, `<array>` a list, and any other element with a
    /// `value` (or `val`) attribute is a number or text whose value is edited in place.
    fn view_named(&mut self, e: Elem, at: u32) -> Value {
        if e.name() == "array" {
            return e.children().enumerate().map(|(i, c)| {
                let item = self.editable.item_or_add(at, i);
                self.view_named(c, item)
            }).collect();
        }
        if e.name() != "class" && e.children().next().is_none() {
            if let Some(a) = e.attr("value").or_else(|| e.attr("val")) {
                if a.value.is_some() {
                    let range = range_of(e.name(), e.attr("name").and_then(|a| a.value).as_deref());
                    if range != 0 {
                        self.ranges.resize(self.leaves.len(), 0);
                        self.ranges.push(range);
                    }
                }
                return self.attr(at, &a);
            }
        }
        let mut map = Map::with_capacity(e.children().count());
        for (i, c) in e.children().enumerate() {
            let mut key = c.attr("name").and_then(|a| a.value).filter(|k| !k.is_empty()).map_or_else(|| format!("{}{i}", c.name()), Cow::into_owned);
            while map.contains_key(&key) {
                key.push('\'');
            }
            let below = self.editable.child_or_add(at, &esc(&key));
            let v = self.view_named(c, below);
            map.insert(key, v);
        }
        Value::Object(map)
    }
}

#[derive(Clone, Debug)]
struct XmlBackend {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    /// The values that are also written where their twin lives (Dragon's Dogma keeps the player's
    /// data twice), by leaf.
    twins: HashMap<usize, Twin>,
    /// The pointers `twins` speaks of.
    pointers: PtrMap,
    /// The lists whose entries can be added and removed.
    containers: Vec<sets::Container>,
    /// The slots items can be put in.
    backpack: Option<backpack::Backpack>,
    /// Whole numbers that must stay within their type's range (see `Builder::ranges`).
    ranges: Vec<u8>,
}

/// A value kept twice: the other one's leaf, and the places of both in `XmlBackend::pointers`,
/// so that an edit shows in both.
#[derive(Clone, Copy, Debug)]
struct Twin {
    leaf: usize,
    own: u32,
    twin: u32,
}

impl Backend for XmlBackend {
    fn offered(&self) -> Vec<String> {
        vec!["New items".into()]
    }

    fn normalize(&self, _leaf: usize, v: Value) -> Value {
        plain_decimal(v)
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Some(t) = self.twins.get(&leaf) else { return vec![] };
        self.pointers.look_up(view, t.own).map(|v| vec![(self.pointers.ptr(t.twin), v.clone())]).unwrap_or_default()
    }

    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let twinned: Vec<(usize, &Value)> = changes
            .iter()
            .filter_map(|(id, v)| self.twins.get(id).map(|t| t.leaf).filter(|t| !changes.iter().any(|(c, _)| c == t)).map(|t| (t, v)))
            .collect();
        // Entries added to or removed from a list: one patch per list.
        let mut cut: Vec<(usize, usize)> = vec![];
        for (ci, c) in self.containers.iter().enumerate() {
            let (mut add, mut del): (Vec<&str>, Vec<(usize, usize)>) = (vec![], vec![]);
            for &m in &c.members {
                let Leaf::Member(member) = &self.leaves[m] else { continue };
                let Member { container, key, spans } = &**member;
                debug_assert_eq!(*container, ci);
                let Some((_, v)) = changes.iter().find(|(id, _)| *id == m) else { continue };
                match (v.as_bool().unwrap_or(!spans.is_empty()), spans.is_empty()) {
                    (true, true) => add.push(key),
                    (false, false) => del.extend(spans.iter().copied()),
                    _ => {}
                }
            }
            for (s, e, b) in c.patch(&self.raw, &add, &del) {
                if b.is_empty() {
                    cut.push((s, e));
                }
                p.add(s, e, b);
            }
        }
        if let Some(bp) = &self.backpack {
            let picked: Vec<(backpack::Field, &Value)> = changes.iter().filter_map(|(id, v)| if let Leaf::Slot(f) = &self.leaves[*id] { Some((*f, v)) } else { None }).collect();
            for (s, e, b) in bp.patch(&picked)? {
                cut.push((s, e));
                p.add(s, e, b);
            }
        }
        for (id, v) in changes.iter().map(|(i, v)| (i, v)).chain(twinned.iter().map(|(i, v)| (i, *v))) {
            // An edit inside an entry that is being removed goes with it.
            if self.leaves[*id].start().is_some_and(|s| cut.iter().any(|&(a, b)| s >= a && s < b)) {
                continue;
            }
            match &self.leaves[*id] {
                Leaf::Member(_) | Leaf::Slot(_) => {}
                &Leaf::Text { start, end, cdata } => {
                    let (s, e) = (start as usize, end as usize);
                    let orig = String::from_utf8_lossy(&self.raw[s..e]);
                    let t = value_to_text(&if cdata { orig.clone() } else { unescape(&orig).unwrap_or_default() }, v);
                    p.add(s, e, if cdata { t } else { escape(&t, None) }.into_bytes());
                }
                &Leaf::Attr { start, end, quote } => {
                    let (s, e) = (start as usize, end as usize);
                    let orig = String::from_utf8_lossy(&self.raw[s..e]);
                    p.add(s, e, escape(&value_to_text(&unescape(&orig).unwrap_or_default(), v), Some(quote)).into_bytes());
                }
                &Leaf::Empty { start, end } => {
                    let (s, e) = (start as usize, end as usize);
                    let t = value_to_text("", v);
                    if !t.is_empty() {
                        let tag = &self.raw[s + 1..e];
                        let name = &tag[..tag.iter().position(|c| c.is_ascii_whitespace() || *c == b'/').unwrap_or(tag.len())];
                        p.add(s, e, [b"<", name, b">", escape(&t, None).as_bytes(), b"</", name, b">"].concat());
                    }
                }
            }
        }
        p.apply(&self.raw)
    }

    /// The lists' entries, and the ordinary values inside a list element, change what the file
    /// reads back as when entries are added or removed.
    fn reshapes(&self, leaf: usize) -> bool {
        let lists = || self.containers.iter().map(|c| c.tag).chain(self.backpack.iter().map(|b| b.tag));
        matches!(self.leaves[leaf], Leaf::Member(_) | Leaf::Slot(_)) || self.leaves[leaf].start().is_some_and(|s| lists().any(|(a, b)| s >= a && s < b))
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<std::sync::Arc<Vec<String>>> {
        match &self.leaves[leaf] {
            Leaf::Slot(f) => self.backpack.as_ref()?.choices(*f),
            _ => None,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if let Leaf::Text { start, end, .. } = self.leaves[leaf] {
            let kept = &self.raw[start as usize..end as usize];
            if std::str::from_utf8(kept).is_err() || kept.iter().any(|c| c.is_ascii_control() && !c.is_ascii_whitespace()) {
                return Err(problem!(Letters, "this text holds characters the editor can't write").into());
            }
        }
        if matches!(self.leaves[leaf], Leaf::Member(_)) && !v.is_boolean() {
            return Err(problem!(OnOff).into());
        }
        if let (Leaf::Slot(f), Some(b)) = (&self.leaves[leaf], &self.backpack) {
            return b.check(*f, v);
        }
        if let Some((lo, hi)) = self.ranges.get(leaf).and_then(|&r| RANGES[r as usize]) {
            // Only a whole number as such: 5.0 would be written as "5.0".
            match v.as_i64().or_else(|| v.as_u64().and_then(|u| i64::try_from(u).ok())) {
                Some(n) if (lo..=hi).contains(&n) => {}
                _ => return Err(format!("this must be a whole number from {lo} to {hi}")),
            }
        }
        if let (Leaf::Text { cdata: true, .. }, Some(s)) = (&self.leaves[leaf], v.as_str()) {
            if s.contains("]]>") {
                return Err("CDATA text can't contain \"]]>\"".into());
            }
        }
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(text: &str) -> Result<TreeDoc, String> {
    parse_with(text, text.as_bytes(), &[])
}

/// Reads `text` (the file's text, possibly with a few characters swapped for same-length ones
/// so it reads as XML) but writes edits into `raw`, the file as it was; `lists` names the
/// elements to show as lists even when they occur once.
pub fn parse_with(text: &str, raw: &[u8], lists: &'static [&'static str]) -> Result<TreeDoc, String> {
    let elems = parse_root(text)?;
    let root = elems.root();
    let mut b = Builder::new(lists);
    let mut map = Map::new();
    let at = b.editable.child_or_add(ROOT, &esc(root.name()));
    let v = b.view(root, at);
    map.insert(root.name().to_string(), v);
    // Stardew Valley's lists of professions, recipes and mail flags.
    let stardew = lists.is_empty() && root.name() == "SaveGame" && root.child("player").is_some() && raw == text.as_bytes();
    let containers = if stardew { sets::add(&mut b, root, raw, &crate::game_ui::stardew::offered, &mut map) } else { vec![] };
    let backpack = if stardew { backpack::add(&mut b, root, raw, &mut map) } else { None };
    let mut own: Vec<String> = vec![];
    if !containers.is_empty() {
        own.push("Unlocks".into());
    }
    if backpack.is_some() {
        own.push("New items".into());
    }
    drop(elems);
    b.leaves.shrink_to_fit();
    let backend = XmlBackend { raw: raw.to_vec(), leaves: b.leaves, twins: HashMap::new(), pointers: PtrMap::new(), containers, backpack, ranges: vec![] };
    let doc = TreeDoc::new(Value::Object(map), b.editable, "XML", Box::new(backend));
    Ok(if own.is_empty() { doc } else { doc.with_advanced(own) })
}

/// The values a whole-number element of the named dialect may take, by the number `range_of`
/// gives: its type's range, and for an item stack (`data.mNum`) 1 to 999, the most one stack
/// holds, so a count is never set to an empty stack (the slot would keep its item) or past what
/// the game can show.
const RANGES: [Option<(i64, i64)>; 8] = [
    None,
    Some((1, 999)),
    Some((i8::MIN as i64, i8::MAX as i64)),
    Some((0, u8::MAX as i64)),
    Some((i16::MIN as i64, i16::MAX as i64)),
    Some((0, u16::MAX as i64)),
    Some((i32::MIN as i64, i32::MAX as i64)),
    Some((0, u32::MAX as i64)),
];

/// Which of `RANGES` an element's value is held to.
fn range_of(tag: &str, name: Option<&str>) -> u8 {
    match tag {
        _ if name == Some("data.mNum") => 1,
        "s8" => 2,
        "u8" => 3,
        "s16" => 4,
        "u16" => 5,
        "s32" => 6,
        "u32" => 7,
        _ => 0,
    }
}

/// Dragon's Dogma: Dark Arisen XML (see `view_named`). The save holds the player's data twice,
/// under `mPlayerDataManual` and `mPlayerDataBase`; a value edited in one is written to both
/// (an item count only where both copies hold that item in that slot).
pub fn parse_named(text: &str, kind: &str) -> Result<TreeDoc, String> {
    let elems = parse_root(text)?;
    let root = elems.root();
    let mut b = Builder::new(&[]);
    let name = root.attr("name").and_then(|a| a.value).unwrap_or_else(|| root.name().into());
    let top = b.editable.child_or_add(ROOT, &esc(&name));
    let v = b.view_named(root, top);
    let mut map = Map::new();
    map.insert(name.to_string(), v);
    let view = Value::Object(map);
    drop(elems);
    b.leaves.shrink_to_fit();
    // An item slot is written to both copies only while both hold the same item: the copies are
    // saved at different times, so a slot of one can hold another item (or none) in the other.
    let ptrs = &b.editable;
    let item_of = |n: u32| ptrs.look_up(&view, ptrs.parent(n)).and_then(|slot| slot.get("data.mItemNo"));
    let same_item = |own: u32, twin: u32| item_of(own).is_none() || item_of(own) == item_of(twin);
    let copies = (ptrs.child(top, "mPlayerDataManual"), ptrs.child(top, "mPlayerDataBase"));
    let twins: HashMap<usize, Twin> = match copies {
        (Some(a), Some(z)) => ptrs.same_below(a, z).filter_map(|(own, twin)| Some((*ptrs.value(own)?, Twin { leaf: *ptrs.value(twin)?, own, twin }))).filter(|(_, t)| same_item(t.own, t.twin)).collect(),
        _ => HashMap::new(),
    };
    let backend = XmlBackend { raw: text.as_bytes().to_vec(), leaves: b.leaves, twins, pointers: b.editable.clone(), containers: vec![], backpack: None, ranges: b.ranges };
    Ok(TreeDoc::new(view, b.editable, kind, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<!-- Stardew-like save -->
<SaveGame xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <player>
    <name>Robin &amp; Co</name>
    <money>1500</money>
    <isMale>true</isMale>
    <stamina>270.5</stamina>
    <farmName />
    <items><Item q="1">Parsnip</Item><Item q="5">Hoe</Item></items>
  </player>
  <notes><![CDATA[a < b]]></notes>
</SaveGame>
"#;

    fn edit(doc: &mut TreeDoc, ptr: &str, v: Value) {
        doc.set(ptr, v).unwrap().expect("pointer exists");
    }

    /// Text next to attributes is not listed once it is empty, also inside a list.
    #[test]
    fn emptied_text_in_a_list_is_kept() {
        let mut doc = parse(SAMPLE).unwrap();
        edit(&mut doc, "/SaveGame/player/items/Item/1/#text", "".into());
        let read = |s: &str| parse(s).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(doc.emptied_in(&read(&out)));
        assert!(!doc.emptied_in(&read(&out.replace("Parsnip", ""))), "another text is gone");
        assert!(!doc.emptied_in(&read(&out.replace("<Item q=\"1\">Parsnip</Item>", ""))), "an entry is gone");
    }

    #[test]
    fn unchanged_round_trip_is_exact() {
        let doc = parse(SAMPLE).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAMPLE.as_bytes());
        assert_eq!(doc.view.pointer("/SaveGame/player/money").unwrap(), 1500);
        assert_eq!(doc.view.pointer("/SaveGame/player/name").unwrap(), "Robin & Co");
        assert_eq!(doc.view.pointer("/SaveGame/player/items/Item/1/@q").unwrap(), 5);
    }

    #[test]
    fn edits_only_touch_values() {
        let mut doc = parse(SAMPLE).unwrap();
        edit(&mut doc, "/SaveGame/player/money", Value::from(99999));
        edit(&mut doc, "/SaveGame/player/name", Value::from("Ann <3"));
        edit(&mut doc, "/SaveGame/player/isMale", Value::Bool(false));
        edit(&mut doc, "/SaveGame/player/farmName", Value::from("Sunny"));
        edit(&mut doc, "/SaveGame/player/items/Item/1/@q", Value::from(9));
        edit(&mut doc, "/SaveGame/player/items/Item/0/#text", Value::from("Melon"));
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        let expected = SAMPLE
            .replace("<money>1500</money>", "<money>99999</money>")
            .replace("Robin &amp; Co", "Ann &lt;3")
            .replace("<isMale>true</isMale>", "<isMale>false</isMale>")
            .replace("<farmName />", "<farmName>Sunny</farmName>")
            .replace("q=\"5\">Hoe", "q=\"9\">Hoe")
            .replace(">Parsnip<", ">Melon<");
        assert_eq!(out, expected);
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/SaveGame/player/name").unwrap(), "Ann <3");
    }

    #[test]
    fn named_dialect_writes_both_copies() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<class name="root" type="sSave::saveDataAllDA">
<class name="mPlayerDataManual" type="a">
<s32 name="mGold" value="100"/>
<array name="mJobLevel" type="u8" count="2">
<u8 value="1"/>
<u8 value="2"/>
</array>
</class>
<class name="mPlayerDataBase" type="a">
<s32 name="mGold" value="50"/>
<array name="mJobLevel" type="u8" count="2">
<u8 value="1"/>
<u8 value="2"/>
</array>
</class>
<u32 name="mOther" value="7"/>
</class>
"#;
        let mut doc = parse_named(xml, "Test save").unwrap();
        assert_eq!(doc.view.pointer("/root/mPlayerDataManual/mGold").unwrap(), 100);
        assert_eq!(doc.view.pointer("/root/mPlayerDataBase/mJobLevel/1").unwrap(), 2);
        assert_eq!(doc.to_bytes().unwrap(), xml.as_bytes());
        doc.set("/root/mPlayerDataManual/mGold", Value::from(999)).unwrap().expect("pointer exists");
        doc.set("/root/mPlayerDataManual/mJobLevel/1", Value::from(9)).unwrap().expect("pointer exists");
        doc.set("/root/mOther", Value::from(8)).unwrap().expect("pointer exists");
        // The twin shows the edit too, so the saved file reads back as the edited document.
        assert_eq!(doc.view.pointer("/root/mPlayerDataBase/mGold").unwrap(), 999);
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out.matches("value=\"999\"").count(), 2, "{out}");
        assert_eq!(out.matches("value=\"9\"").count(), 2, "{out}");
        assert!(out.contains("name=\"mOther\" value=\"8\""));
        // Editing both copies in one go writes each once.
        let mut doc = parse_named(xml, "Test save").unwrap();
        doc.set("/root/mPlayerDataManual/mGold", Value::from(5)).unwrap();
        doc.set("/root/mPlayerDataBase/mGold", Value::from(6)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("value=\"5\"") && out.contains("value=\"6\""), "{out}");
    }

    #[test]
    fn named_dialect_item_counts_follow_the_twin_only_for_the_same_item() {
        let slot = |n: i32, id: i32| format!("<class type=\"sItemManager::cITEM_PARAM_DATA\">\n<s16 name=\"data.mNum\" value=\"{n}\"/>\n<s16 name=\"data.mItemNo\" value=\"{id}\"/>\n</class>\n");
        let copy = |name: &str, slots: &[(i32, i32)]| format!("<class name=\"{name}\" type=\"a\">\n<array name=\"mItem\" type=\"class\" count=\"{}\">\n{}</array>\n<u8 name=\"mLevel\" value=\"5\"/>\n</class>\n", slots.len(), slots.iter().map(|&(n, id)| slot(n, id)).collect::<String>());
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<class name=\"root\" type=\"t\">\n{}{}</class>\n",
            copy("mPlayerDataManual", &[(2, 64), (3, 66)]),
            copy("mPlayerDataBase", &[(2, 64), (1, 1463)])
        );
        let mut doc = parse_named(&xml, "Test save").unwrap();
        doc.set("/root/mPlayerDataManual/mItem/0/data.mNum", Value::from(9)).unwrap();
        doc.set("/root/mPlayerDataManual/mItem/1/data.mNum", Value::from(7)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        let again = parse_named(&out, "Test save").unwrap();
        // The same item in both copies: both change. Another item in the base copy: left alone.
        assert_eq!(again.view.pointer("/root/mPlayerDataBase/mItem/0/data.mNum").unwrap(), 9);
        assert_eq!(again.view.pointer("/root/mPlayerDataManual/mItem/1/data.mNum").unwrap(), 7);
        assert_eq!(again.view.pointer("/root/mPlayerDataBase/mItem/1/data.mNum").unwrap(), 1);
        // A stack holds 1 to 999, and a whole-number value stays within its type.
        let mut doc = parse_named(&xml, "Test save").unwrap();
        assert!(doc.set("/root/mPlayerDataManual/mItem/0/data.mNum", Value::from(0)).is_err());
        assert!(doc.set("/root/mPlayerDataManual/mItem/0/data.mNum", Value::from(1000)).is_err());
        assert!(doc.set("/root/mPlayerDataManual/mItem/0/data.mNum", Value::from(2.5)).is_err());
        assert!(doc.set("/root/mPlayerDataManual/mLevel", Value::from(256)).is_err());
        assert!(doc.set("/root/mPlayerDataManual/mLevel", Value::from(255)).is_ok());
        assert!(doc.set("/root/mPlayerDataManual/mItem/0/data.mNum", Value::from(999)).is_ok());
    }

    #[test]
    fn named_dialect_reads_val_attributes() {
        let xml = "<SaveGame>\r\n    <class type=\"cLuxSaveGame_SaveData\" name=\"\">\r\n        <class type=\"cLuxPlayer_SaveData\" name=\"mPlayer\">\r\n            <var type=\"3\" name=\"mfHealth\" val=\"100.000000\" />\r\n            <var type=\"2\" name=\"mlTinderboxes\" val=\"56\" />\r\n        </class>\r\n    </class>\r\n</SaveGame>\r\n";
        let mut doc = parse_named(xml, "Amnesia save").unwrap();
        assert_eq!(doc.view.pointer("/SaveGame/class0/mPlayer/mlTinderboxes").unwrap(), 56);
        assert_eq!(doc.to_bytes().unwrap(), xml.as_bytes());
        doc.set("/SaveGame/class0/mPlayer/mlTinderboxes", Value::from(99)).unwrap().expect("pointer exists");
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("name=\"mlTinderboxes\" val=\"99\"") && out.contains("val=\"100.000000\""), "{out}");
    }

    #[test]
    fn rejects_broken_xml() {
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("<a>").is_err());
        assert!(parse("not xml").is_err());
    }

    #[test]
    fn a_file_too_big_for_the_free_memory_is_refused_not_run_out_of_memory() {
        let r = crate::memory::with_most_values(3, || parse(SAMPLE));
        assert_eq!(r.err().as_deref(), Some(TOO_BIG));
        assert!(parse(SAMPLE).is_ok());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAMPLE", SAMPLE.as_bytes(), 30);
    }
}
