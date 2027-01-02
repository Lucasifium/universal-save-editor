//! Geometry Dash (PC) `CCGameManager.dat` and `CCLocalLevels.dat`: every byte XORed with 11,
//! URL-safe base64, gzip, then the game's own short-tag property list
//! (`<k>key</k><i>1</i><s>text</s><r>0.5</r><t /><d>…</d>`). Layout as documented by the MIT
//! GD-Save-Tools and gmdkit projects; the code here is written fresh.
//!
//! `valueKeeper` holds one entry for each icon unlocked (`i_5` = 1 is cube 5). They are shown as a
//! list of numbers for each kind of icon, under the version whose icons can be added.
//!
//! The list is read into a tree whose values are patched in place in the text, so everything
//! the screen doesn't touch is written back as it was.

use crate::tree::{child, num, plain_decimal, text_to_value, value_to_text, Backend, Patches, TreeDoc};
use base64::engine::{general_purpose::GeneralPurposeConfig, DecodePaddingMode, GeneralPurpose};
use base64::{alphabet, Engine};
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::{Read, Write};

pub const KIND: &str = "Geometry Dash save";

const B64: GeneralPurpose = GeneralPurpose::new(&alphabet::URL_SAFE, GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent));

/// The kinds of icons: the name shown, the start of its entries, and how many there are in 2.1 and
/// in 2.2.
const ICONS: [(&str, &str, i64, i64); 9] = [
    ("Cubes", "i", 142, 485),
    ("Ships", "ship", 51, 169),
    ("Balls", "ball", 43, 118),
    ("UFOs", "bird", 35, 149),
    ("Waves", "dart", 35, 96),
    ("Robots", "robot", 26, 68),
    ("Spiders", "spider", 17, 69),
    ("Swings", "swing", 0, 43),
    ("Jetpacks", "jetpack", 0, 8),
];
/// 2.1 ended at `binaryVersion` 35; everything later is 2.2.
const V22: i64 = 36;
const KEEPER: &str = "/valueKeeper";

fn is_b64(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'=')
}

/// The plist text inside a Geometry Dash `.dat`, if `data` is one.
pub fn open(data: &[u8]) -> Option<Vec<u8>> {
    // XOR 11 turns "H4sI" (the base64 of a gzip header) into "C?xB".
    if !data.starts_with(b"C?xB") || data.len() < 32 {
        return None;
    }
    let text: Vec<u8> = data.iter().map(|b| b ^ 11).collect();
    let end = text.iter().rposition(|&b| is_b64(b))? + 1;
    let body = &text[..end];
    if !body.iter().all(|&b| is_b64(b)) {
        return None;
    }
    let packed = B64.decode(body).ok()?;
    let mut plain = Vec::new();
    flate2::read::GzDecoder::new(packed.as_slice()).take(1 << 29).read_to_end(&mut plain).ok()?;
    let head = &plain[..plain.len().min(200)];
    (crate::fmt::find_bytes(head, b"<plist").is_some() && looks(std::str::from_utf8(&plain).ok()?)).then_some(plain)
}

/// Pack edited plist text the way the game writes it. `original` is the file it came from:
/// its gzip header's system byte and any bytes after the base64 are kept.
pub fn pack(plain: &[u8], original: &[u8]) -> Result<Vec<u8>, String> {
    if open(original).as_deref() == Some(plain) {
        return Ok(original.to_vec());
    }
    let packed_orig = {
        let text: Vec<u8> = original.iter().map(|b| b ^ 11).collect();
        let end = text.iter().rposition(|&b| is_b64(b)).map_or(0, |e| e + 1);
        (B64.decode(&text[..end]).unwrap_or_default(), original[end..].to_vec())
    };
    let os = packed_orig.0.get(9).copied().unwrap_or(0x0a);
    let mut gz = flate2::GzBuilder::new().operating_system(os).write(Vec::new(), flate2::Compression::default());
    gz.write_all(plain).map_err(|e| e.to_string())?;
    let packed = gz.finish().map_err(|e| e.to_string())?;
    let mut out: Vec<u8> = base64::engine::general_purpose::URL_SAFE.encode(packed).into_bytes().into_iter().map(|b| b ^ 11).collect();
    out.extend_from_slice(&packed_orig.1);
    Ok(out)
}

/// Is this text a Geometry Dash property list (short tags in a `gjver` plist)?
pub fn looks(text: &str) -> bool {
    let mut end = text.len().min(400);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let head = &text[..end];
    head.contains("<plist") && head.contains("gjver") && (head.contains("<k>") || head.contains("<key>"))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Int,
    Real,
    Str,
}

#[derive(Clone, Debug)]
struct Span {
    start: usize,
    end: usize,
    tag: String,
    kind: Kind,
    orig: String,
}

#[derive(Clone, Debug)]
struct GdBackend {
    raw: Vec<u8>,
    spans: Vec<Span>,
    /// The lists of icons are the leaves after the spans.
    icons: Vec<Icons>,
    keeper: Keeper,
    /// The tags are the short ones (`<k>` rather than `<key>`).
    short: bool,
}

/// The unlocked icons of one kind.
#[derive(Clone, Debug)]
struct Icons {
    prefix: &'static str,
    /// How many the game has.
    most: i64,
    /// Those in the save: the number and where its entry is.
    have: Vec<(i64, usize, usize)>,
}

impl Icons {
    fn numbers(&self) -> Vec<i64> {
        let mut n: Vec<i64> = self.have.iter().map(|h| h.0).collect();
        n.sort_unstable();
        n
    }
}

/// `valueKeeper` in the text: its entries, and where one more goes.
#[derive(Clone, Debug, Default)]
struct Keeper {
    entries: Vec<(String, usize, usize)>,
    end: usize,
    /// It is an empty tag, `<d />`, from here to `end`.
    empty: Option<usize>,
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

impl GdBackend {
    fn text_for(&self, leaf: usize, v: &Value) -> Result<String, String> {
        let s = self.spans.get(leaf).ok_or(problem!(NotInGame))?;
        Ok(match (s.kind, v) {
            (Kind::Int, Value::Number(n)) if n.is_i64() => n.to_string(),
            (Kind::Int, _) => return Err(problem!(Whole).into()),
            (Kind::Real, Value::Number(n)) => {
                let f = n.as_f64().ok_or(problem!(Number))?;
                if !f.is_finite() {
                    return Err(problem!(Number).into());
                }
                n.to_string()
            }
            (Kind::Real, _) => return Err(problem!(Number).into()),
            (Kind::Str, Value::Number(n)) if text_to_value(&s.orig).is_number() => {
                if n.is_f64() && !s.orig.contains('.') {
                    return Err(problem!(Whole).into());
                }
                n.to_string()
            }
            (Kind::Str, Value::String(t)) => t.clone(),
            (Kind::Str, v) => value_to_text(&s.orig, v),
        })
    }
}

impl GdBackend {
    fn icon_list(&self, leaf: usize) -> Option<&Icons> {
        self.icons.get(leaf.checked_sub(self.spans.len())?)
    }
}

impl Backend for GdBackend {
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match v {
            Value::Array(mut a) if self.icon_list(leaf).is_some() => {
                a.sort_by_key(|n| n.as_i64());
                a.dedup();
                Value::Array(a)
            }
            v => plain_decimal(v),
        }
    }

    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let mut new = String::new();
        for (leaf, v) in changes {
            if let Some(icons) = self.icon_list(*leaf) {
                let want: BTreeSet<i64> = v.as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
                for (_, from, to) in icons.have.iter().filter(|h| !want.contains(&h.0)) {
                    p.add(*from, *to, vec![]);
                }
                let (key, text) = if self.short { ("k", "s") } else { ("key", "string") };
                let have: BTreeSet<i64> = icons.have.iter().map(|h| h.0).collect();
                for n in want.difference(&have) {
                    new += &format!("<{key}>{}_{n}</{key}><{text}>1</{text}>", icons.prefix);
                }
                continue;
            }
            let text = self.text_for(*leaf, v)?;
            let s = &self.spans[*leaf];
            p.add(s.start, s.end, format!("<{0}>{1}</{0}>", s.tag, escape(&text)).into_bytes());
        }
        if !new.is_empty() {
            let Keeper { end, empty, .. } = self.keeper;
            match empty {
                Some(at) => {
                    let tag = if self.short { "d" } else { "dict" };
                    p.add(at, end, format!("<{tag}>{new}</{tag}>").into_bytes());
                }
                None => p.add(end, end, new.into_bytes()),
            }
        }
        p.apply(&self.raw)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if let Some(icons) = self.icon_list(leaf) {
            let known = |n: &Value| n.as_i64().is_some_and(|n| (1..=icons.most).contains(&n) || icons.have.iter().any(|h| h.0 == n));
            return if v.as_array().is_some_and(|a| a.iter().all(known)) { Ok(()) } else { Err(crate::i18n::tr("The game has nothing with that name here.").into()) };
        }
        self.text_for(leaf, v).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// One tag of the list: its name, whether it closes (`</x>`) or is empty (`<x />`), and where
/// it starts and ends.
struct Tag<'a> {
    name: &'a str,
    close: bool,
    empty: bool,
    start: usize,
    end: usize,
}

struct P<'a> {
    s: &'a str,
    i: usize,
    spans: Vec<Span>,
    editable: HashMap<String, usize>,
    depth: usize,
    keeper: Keeper,
}

impl<'a> P<'a> {
    fn tag(&mut self) -> Result<Tag<'a>, String> {
        let rest = &self.s[self.i..];
        let off = rest.find('<').ok_or(problem!(CutOff, "unexpected end of the list"))?;
        if !rest[..off].trim().is_empty() {
            return Err(problem!(Layout, "unexpected text in the list").into());
        }
        let start = self.i + off;
        let len = self.s[start..].find('>').ok_or(problem!(Damaged, "unclosed tag"))?;
        let inner = &self.s[start + 1..start + len];
        let close = inner.starts_with('/');
        let empty = inner.ends_with('/');
        let name = inner.trim_start_matches('/').trim_end_matches('/').split_whitespace().next().unwrap_or("");
        self.i = start + len + 1;
        Ok(Tag { name, close, empty, start, end: self.i })
    }

    /// The text up to `</name>`, and the end of that closing tag.
    fn text(&mut self, name: &str) -> Result<(&'a str, usize), String> {
        let close = format!("</{name}>");
        let at = self.s[self.i..].find(&close).ok_or(problem!(Damaged, "unclosed value"))?;
        let t = &self.s[self.i..self.i + at];
        self.i += at + close.len();
        Ok((t, self.i))
    }

    fn dict(&mut self, ptr: &str) -> Result<Value, String> {
        self.depth += 1;
        if self.depth > 200 {
            return Err(problem!(Layout, "the list is nested too deeply").into());
        }
        let mut map = Map::new();
        loop {
            let t = self.tag()?;
            if t.close {
                if !matches!(t.name, "d" | "dict") {
                    return Err(problem!(Layout, "unexpected closing tag").into());
                }
                if ptr == KEEPER {
                    self.keeper.end = t.start;
                }
                break;
            }
            if !matches!(t.name, "k" | "key") || t.empty {
                return Err("a key was expected".into());
            }
            let (key, _) = self.text(t.name)?;
            let key = unescape(key);
            let v = self.value(&child(ptr, &key))?;
            if ptr == KEEPER {
                self.keeper.entries.push((key.clone(), t.start, self.i));
            }
            map.insert(key, v);
        }
        self.depth -= 1;
        Ok(Value::Object(map))
    }

    fn value(&mut self, ptr: &str) -> Result<Value, String> {
        let t = self.tag()?;
        if t.close {
            return Err("a value was expected".into());
        }
        let kind = match t.name {
            "d" | "dict" => {
                if t.empty && ptr == KEEPER {
                    self.keeper = Keeper { entries: vec![], end: t.end, empty: Some(t.start) };
                }
                return if t.empty { Ok(Value::Object(Map::new())) } else { self.dict(ptr) };
            }
            "t" | "true" => {
                if !t.empty {
                    self.text(t.name)?;
                }
                return Ok(Value::Bool(true));
            }
            "f" | "false" => {
                if !t.empty {
                    self.text(t.name)?;
                }
                return Ok(Value::Bool(false));
            }
            "i" | "integer" => Kind::Int,
            "r" | "real" => Kind::Real,
            "s" | "string" => Kind::Str,
            _ => return Err(problem!(Layout, fmt "unknown value tag <{}>", t.name)),
        };
        let (raw, end) = if t.empty { ("", t.end) } else { self.text(t.name)? };
        let text = unescape(raw);
        let v = match kind {
            Kind::Int => text.trim().parse::<i64>().map(Value::from).map_err(|_| "a whole number was expected")?,
            Kind::Real => num(text.trim().parse::<f64>().map_err(|_| "a number was expected")?),
            Kind::Str => text_to_value(&text),
        };
        self.editable.insert(ptr.to_string(), self.spans.len());
        self.spans.push(Span { start: t.start, end, tag: t.name.to_string(), kind, orig: text });
        Ok(v)
    }
}

/// Takes the icons out of `valueKeeper` in the view and lists their numbers by kind.
fn icons(root: &mut Value, p: &mut P) -> Vec<Icons> {
    // An entry kept twice can't be told from one kept once in the view: leave them all as they are.
    let mut seen = HashSet::new();
    if p.keeper.end == 0 || !p.keeper.entries.iter().all(|e| seen.insert(&e.0)) {
        return vec![];
    }
    let Some(version) = root.get("binaryVersion").and_then(Value::as_i64) else { return vec![] };
    let group = if version < V22 { "Icons (2.1)" } else { "Icons" };
    let mut lists = Map::new();
    let mut out = vec![];
    let mut taken = HashSet::new();
    for (name, prefix, v21, v22) in ICONS {
        let most = if version < V22 { v21 } else { v22 };
        if most == 0 {
            continue;
        }
        let mut have = vec![];
        for (key, from, to) in &p.keeper.entries {
            let Some(n) = key.strip_prefix(prefix).and_then(|k| k.strip_prefix('_')) else { continue };
            let Some(n) = n.parse::<i64>().ok().filter(|v| v.to_string() == n) else { continue };
            if root["valueKeeper"].get(key).and_then(Value::as_i64) == Some(1) {
                p.editable.remove(&child(KEEPER, key));
                taken.insert(key.clone());
                have.push((n, *from, *to));
            }
        }
        let list = Icons { prefix, most, have };
        lists.insert(name.into(), list.numbers().into());
        p.editable.insert(child(&child("", group), name), p.spans.len() + out.len());
        out.push(list);
    }
    // Another version has other icons, so it stays as it is.
    p.editable.remove("/binaryVersion");
    if let Some(keeper) = root.get_mut("valueKeeper").and_then(Value::as_object_mut) {
        keeper.retain(|k, _| !taken.contains(k));
    }
    if let Some(root) = root.as_object_mut() {
        root.insert(group.into(), Value::Object(lists));
    }
    out
}

pub fn parse(text: &str) -> Result<TreeDoc, String> {
    if !looks(text) {
        return Err(problem!(OtherFile, "not a Geometry Dash list").into());
    }
    let start = text.find("<plist").ok_or(problem!(OtherFile, "not a Geometry Dash list"))?;
    let mut p = P { s: text, i: start, spans: vec![], editable: HashMap::new(), depth: 0, keeper: Keeper::default() };
    let plist = p.tag()?;
    if plist.name != "plist" {
        return Err(problem!(OtherFile, "not a Geometry Dash list").into());
    }
    let mut root = p.value("")?;
    let end = p.tag()?;
    if !(end.close && end.name == "plist") || !text[p.i..].trim().is_empty() {
        return Err(problem!(Layout, "unexpected text after the list").into());
    }
    let icons = icons(&mut root, &mut p);
    let backend = GdBackend { raw: text.as_bytes().to_vec(), spans: p.spans, icons, keeper: p.keeper, short: text.contains("<k>") };
    Ok(TreeDoc::new(root, p.editable, KIND, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "<?xml version='1.0' encoding='utf-8'?>\n<plist version=\"1.0\" gjver=\"2.0\"><dict><k>playerName</k><s>Player &amp; Co</s><k>bgVolume</k><r>0.5</r><k>showSongMarkers</k><t /><k>valueKeeper</k><d /><k>GS_value</k><d><k>6</k><s>120</s><k>13</k><s>0</s><k>14</k><s /></d><k>binaryVersion</k><i>45</i></dict></plist>";

    fn file(plain: &[u8]) -> Vec<u8> {
        let mut gz = flate2::GzBuilder::new().operating_system(0x0a).write(Vec::new(), flate2::Compression::default());
        gz.write_all(plain).unwrap();
        let b = base64::engine::general_purpose::URL_SAFE.encode(gz.finish().unwrap());
        b.bytes().map(|c| c ^ 11).collect()
    }

    #[test]
    fn reads_and_patches_the_list() {
        let mut doc = parse(LIST).unwrap();
        assert_eq!(doc.view.pointer("/playerName"), Some(&Value::from("Player & Co")));
        assert_eq!(doc.view.pointer("/GS_value/6"), Some(&Value::from(120)));
        assert_eq!(doc.view.pointer("/bgVolume"), Some(&Value::from(0.5)));
        assert_eq!(doc.view.pointer("/showSongMarkers"), Some(&Value::Bool(true)));
        assert_eq!(doc.to_bytes().unwrap(), LIST.as_bytes());
        doc.set("/GS_value/6", Value::from(9999)).unwrap();
        doc.set("/GS_value/14", Value::from("7")).unwrap();
        assert!(!doc.editable.contains_key("/binaryVersion"));
        assert!(doc.set("/bgVolume", Value::from("x")).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("<k>6</k><s>9999</s><k>13</k><s>0</s><k>14</k><s>7</s>"));
        assert!(out.contains("Player &amp; Co"));
        assert_eq!(parse(&out).unwrap().view.pointer("/GS_value/6"), Some(&Value::from(9999)));
    }

    #[test]
    fn icons_come_and_go() {
        let list = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
        // None unlocked yet.
        let mut doc = parse(LIST).unwrap();
        assert_eq!(list(&doc, "/Icons/Cubes"), Some(serde_json::json!([])));
        doc.set("/Icons/Cubes", serde_json::json!([7, 485, 5])).unwrap();
        doc.set("/Icons/Jetpacks", serde_json::json!([8])).unwrap();
        assert!(doc.set("/Icons/Cubes", serde_json::json!([486])).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("<k>valueKeeper</k><d><k>i_5</k><s>1</s><k>i_7</k><s>1</s><k>i_485</k><s>1</s><k>jetpack_8</k><s>1</s></d>"), "{out}");
        // Some unlocked, in 2.1, whose icons end earlier.
        let old = out.replace("<i>45</i>", "<i>35</i>").replace("<k>i_5</k>", "<k>gv_0001</k><s>1</s><k>i_5</k>");
        let mut doc = parse(&old).unwrap();
        assert_eq!(list(&doc, "/Icons (2.1)/Cubes"), Some(serde_json::json!([5, 7, 485])));
        assert_eq!(list(&doc, "/valueKeeper"), Some(serde_json::json!({"gv_0001": 1, "jetpack_8": 1})));
        assert_eq!(doc.to_bytes().unwrap(), old.as_bytes());
        assert!(doc.set("/Icons (2.1)/Cubes", serde_json::json!([5, 143])).is_err());
        doc.set("/Icons (2.1)/Cubes", serde_json::json!([7, 142])).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("<k>valueKeeper</k><d><k>gv_0001</k><s>1</s><k>i_7</k><s>1</s><k>jetpack_8</k><s>1</s><k>i_142</k><s>1</s></d>"), "{out}");
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        crate::edit_fuzz::edits_hold("icons", old.as_bytes(), 30);
    }

    #[test]
    fn non_ascii_text_near_the_head_is_fine() {
        let t = format!("<?xml version='1.0'?><root>{}</root>", "\u{e9}".repeat(300));
        assert!(t.len() > 400 && !t.is_char_boundary(400));
        assert!(!looks(&t));
        assert!(reader::fmt::parse_text(&t, "xml").is_some());
    }

    #[test]
    fn container_round_trips() {
        let dat = file(LIST.as_bytes());
        let plain = open(&dat).unwrap();
        assert_eq!(plain, LIST.as_bytes());
        assert_eq!(pack(&plain, &dat).unwrap(), dat, "an unchanged save is written back as it was");
        let edited = LIST.replace("<s>120</s>", "<s>500</s>");
        let again = pack(edited.as_bytes(), &dat).unwrap();
        assert_eq!(open(&again).unwrap(), edited.as_bytes());
        assert!(open(b"C?xBnot really a save at all, no").is_none());
    }

    #[test]
    fn decodes_through_the_layers() {
        let dat = file(LIST.as_bytes());
        let d = crate::formats::decode(&dat);
        let crate::formats::Content::Tree(doc) = &d.content else { panic!("not a tree") };
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view.pointer("/GS_value/6"), Some(&Value::from(120)));
        assert_eq!(crate::formats::encode(&d.layers, &d.content).unwrap(), dat);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("LIST", LIST.as_bytes(), 30);
    }
}
