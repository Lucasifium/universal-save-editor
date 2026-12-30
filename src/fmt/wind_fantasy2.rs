//! Wind Fantasy 2 aLIVE `saveNN.pak`: a count and that many entries (an offset and a name of 32
//! bytes), the last without a name and with the file's size as its offset. An entry is "EnCode", its unpacked and
//! its packed size and LZSS data. The files inside are text in Big5: one for each party, with the
//! money, the items and the people in it, and one that says which party is being played.

use super::bytes::u32_at;
use super::lzss;
use crate::i18n::tx;
use crate::tree::{Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Wind Fantasy 2 save file";
const CODE: &[u8] = b"EnCode";
const HEAD: usize = CODE.len() + 8;
const RING_START: usize = 0xFF0;
const ENTRY: usize = 36;

/// One file inside the save: its name and where its packed bytes are.
struct Entry {
    name: String,
    at: Range<usize>,
}

fn big5(d: &[u8]) -> String {
    encoding_rs::BIG5.decode(d).0.into_owned()
}

fn entries(d: &[u8]) -> Option<Vec<Entry>> {
    let n = size_at(d, 0)?.checked_sub(1)?;
    if !(3..=64).contains(&n) || d.len() < 4 + ENTRY * (n + 1) {
        return None;
    }
    let start = |i: usize| size_at(d, 4 + ENTRY * i);
    if start(0)? != 4 + ENTRY * (n + 1) || start(n)? != d.len() {
        return None;
    }
    (0..n)
        .map(|i| {
            let at = start(i)?..start(i + 1)?;
            let head = d.get(at.clone())?;
            let name = &d[8 + ENTRY * i..4 + ENTRY * (i + 1)];
            let name = big5(&name[..name.iter().position(|b| *b == 0)?]);
            (head.starts_with(CODE) && size_at(head, CODE.len() + 4)? == head.len()).then_some(Entry { name, at })
        })
        .collect()
}

fn size_at(d: &[u8], at: usize) -> Option<usize> {
    u32_at(d, at).map(|n| n as usize)
}

fn unpack(entry: &[u8]) -> Option<Vec<u8>> {
    let size = size_at(entry, CODE.len()).filter(|n| *n < 1 << 20)?;
    lzss::unpack(entry.get(HEAD..)?, size, RING_START)
}

fn pack(text: &[u8]) -> Vec<u8> {
    let body = lzss::pack(text, RING_START);
    let mut out = CODE.to_vec();
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(((HEAD + body.len()) as u32).to_le_bytes());
    out.extend(body);
    out
}

/// The save with some of its files replaced; the others keep their bytes.
fn rebuilt(d: &[u8], files: &HashMap<usize, Vec<u8>>) -> Option<Vec<u8>> {
    let list = entries(d)?;
    let mut out = d[..list.first()?.at.start].to_vec();
    for (i, e) in list.iter().enumerate() {
        match files.get(&i) {
            Some(text) => out.extend(pack(text)),
            None => out.extend(&d[e.at.clone()]),
        }
        let end = (out.len() as u32).to_le_bytes();
        out[4 + ENTRY * (i + 1)..][..4].copy_from_slice(&end);
    }
    Some(out)
}

/// A `name = value` line inside its blocks (`[隊員0]`, `[基本]`).
struct Line<'a> {
    path: Vec<String>,
    name: String,
    value: &'a [u8],
    at: Range<usize>,
}

impl Line<'_> {
    fn number(&self) -> Option<i64> {
        let digits = std::str::from_utf8(self.value).ok()?;
        // The number has to read back as it was written.
        digits.parse().ok().filter(|n: &i64| n.to_string() == digits)
    }
}

fn lines(text: &[u8]) -> Vec<Line<'_>> {
    let (mut out, mut path, mut open, mut at) = (vec![], vec![], None, 0);
    for line in text.split_inclusive(|b| *b == b'\n') {
        let words = line.trim_ascii();
        let start = at + (line.len() - line.trim_ascii_start().len());
        at += line.len();
        if let Some(name) = words.strip_prefix(b"[").and_then(|w| w.strip_suffix(b"]")) {
            open = Some(big5(name));
        } else if words == b"{" {
            path.push(open.take().unwrap_or_default());
        } else if words == b"}" {
            path.pop();
        } else if let Some(sign) = words.iter().position(|b| *b == b'=') {
            let value = words[sign + 1..].trim_ascii();
            let end = start + words.len();
            out.push(Line { path: path.clone(), name: big5(words[..sign].trim_ascii()), value, at: end - value.len()..end });
        }
    }
    out
}

/// Names are in the code page of the release: GB2312 in the simplified Chinese one.
fn is_gb(name: &[u8]) -> bool {
    name.len() % 2 == 0 && name.chunks_exact(2).all(|c| (0xB0..0xF8).contains(&c[0]) && c[1] >= 0xA1)
}

pub fn looks(d: &[u8]) -> bool {
    entries(d).is_some_and(|list| list.iter().any(|e| e.name == "game.key") && list.iter().any(|e| party(&e.name).is_some()))
}

/// The number in `隊伍3.ini`.
fn party(name: &str) -> Option<u32> {
    name.strip_prefix("隊伍")?.strip_suffix(".ini")?.parse().ok()
}

/// For numbers whose highest value in the game isn't known.
const NO_LIMIT: i64 = i32::MAX as i64;

#[derive(Clone, Debug)]
struct Place {
    file: usize,
    at: Range<usize>,
    least: i64,
    most: i64,
}

#[derive(Clone, Debug)]
struct Pak {
    raw: Arc<Vec<u8>>,
    texts: Arc<HashMap<usize, Vec<u8>>>,
    places: Vec<Place>,
}

impl Backend for Pak {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut todo: HashMap<usize, Patches> = HashMap::new();
        for (leaf, v) in changes {
            let n = v.as_i64().ok_or("expected a whole number")?;
            let place = &self.places[*leaf];
            todo.entry(place.file).or_default().add(place.at.start, place.at.end, n.to_string().into_bytes());
        }
        let mut files = HashMap::new();
        for (file, p) in todo {
            files.insert(file, p.apply(&self.texts[&file])?);
        }
        rebuilt(&self.raw, &files).ok_or_else(|| "the save changed while it was open".into())
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Place { least, most, .. } = self.places[leaf];
        match v.as_i64() {
            Some(n) if (least..=most).contains(&n) => Ok(()),
            _ => Err(format!("must be a whole number between {least} and {most}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

#[derive(Default)]
struct Shown {
    view: Map<String, Value>,
    editable: HashMap<String, usize>,
    places: Vec<Place>,
}

impl Shown {
    /// `most` is the highest value to allow; without one the value is only shown.
    fn add(&mut self, path: &[&str], line: &Line, file: usize, least: i64, most: Option<i64>) {
        let Some(n) = line.number() else { return };
        let Some((name, groups)) = path.split_last() else { return };
        let mut map = &mut self.view;
        for step in groups {
            let Some(inner) = map.entry(*step).or_insert_with(|| json!({})).as_object_mut() else { return };
            map = inner;
        }
        map.insert(name.to_string(), n.into());
        if let Some(most) = most.filter(|m| (least..=*m).contains(&n)) {
            let at: String = path.iter().map(|s| format!("/{}", crate::tree::esc(s))).collect();
            self.editable.insert(at, self.places.len());
            self.places.push(Place { file, at: line.at.clone(), least, most });
        }
    }
}

/// The people of one party, under `group`.
fn people(s: &mut Shown, group: &str, from: Option<u32>, file: usize, all: &[Line], gb: bool, seen: &mut Vec<String>) {
    for n in 0.. {
        let own = format!("隊員{n}");
        let find = |block: &str, name: &str| all.iter().find(|l| l.path.len() == 3 && l.path[1] == own && l.path[2] == block && l.name == name);
        let Some(name) = find("基本", "名字") else { return };
        let name = if gb { encoding_rs::GBK.decode(name.value).0.into_owned() } else { big5(name.value) };
        let name = match from {
            Some(p) => format!("{name} ({})", crate::i18n::tr("party {0}").replace("{0}", &p.to_string())),
            None => name,
        };
        let row = super::fields::unique(seen, &name);
        let most = |name: &str| find("基本", name).and_then(Line::number);
        for (label, block, name, least, most) in [
            ("Level", "基本", "等級", 0, Some(NO_LIMIT)),
            ("Experience", "基本", "經驗", 0, Some(NO_LIMIT)),
            (tx("Skill points"), "基本", "技能點數", 0, Some(NO_LIMIT)),
            ("HP", "基本", "體力now", 1, most("體力max")),
            (tx("Max HP"), "基本", "體力max", 1, Some(9999)),
            (tx("MP"), "基本", "魔力now", 0, most("魔力max")),
            (tx("Max MP"), "基本", "魔力max", 0, Some(NO_LIMIT)),
            (tx("Strength"), "屬性", "力量", 0, Some(NO_LIMIT)),
            (tx("Constitution"), "屬性", "體質", 0, Some(NO_LIMIT)),
            (tx("Agility"), "屬性", "敏捷", 0, Some(NO_LIMIT)),
            (tx("Judgment"), "屬性", "判斷", 0, Some(NO_LIMIT)),
            (tx("Spirit"), "屬性", "精神", 0, Some(NO_LIMIT)),
            (tx("Luck"), "屬性", "幸運", 0, Some(NO_LIMIT)),
            (tx("Defense"), "屬性", "防禦", 0, Some(NO_LIMIT)),
            (tx("Magic attack"), "屬性", "魔攻", 0, Some(NO_LIMIT)),
            (tx("Magic defense"), "屬性", "魔防", 0, Some(NO_LIMIT)),
        ] {
            if let Some(line) = find(block, name) {
                s.add(&[group, &row, label], line, file, least, most);
            }
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "Not a Wind Fantasy 2 save file.";
    let list = entries(d).filter(|_| looks(d)).ok_or(bad)?;
    let mut texts = HashMap::new();
    let mut parties = vec![];
    let mut played = 0;
    for (i, e) in list.iter().enumerate() {
        if e.name == "遊戲.ini" {
            let text = unpack(&d[e.at.clone()]).ok_or(bad)?;
            let line = lines(&text).into_iter().find(|l| l.name == "目前隊伍").and_then(|l| l.number());
            played = line.and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
        } else if let Some(n) = party(&e.name) {
            texts.insert(i, unpack(&d[e.at.clone()]).ok_or(bad)?);
            parties.push((n, i));
        }
    }
    parties.sort_by_key(|(n, _)| (*n != played, *n));
    let read: Vec<_> = parties.iter().map(|(n, i)| (*n, *i, lines(&texts[i]))).collect();
    // A later game keeps its saves in the same kind of file, with other names for the values.
    if !read.iter().flat_map(|p| &p.2).any(|l| l.name == "體力max") {
        return Err(bad.into());
    }
    let mut names = read.iter().flat_map(|p| &p.2).filter(|l| l.name == "名字").map(|l| l.value);
    let gb = names.all(is_gb);
    let mut s = Shown::default();
    let mut seen = vec![];
    for (n, file, all) in &read {
        if *n != played {
            people(&mut s, "Other parties", Some(*n), *file, all, gb, &mut seen);
            continue;
        }
        if let Some(line) = all.iter().find(|l| l.name == "錢" && l.path.last().is_some_and(|p| p == "資源")) {
            s.add(&["Money"], line, *file, 0, Some(NO_LIMIT));
        }
        people(&mut s, "Characters", None, *file, all, gb, &mut seen);
        let mut items = vec![];
        for pair in all.windows(2) {
            let [count, id] = pair else { continue };
            if count.name == "數量" && id.name == "ID" && id.path == count.path && id.path.get(1).is_some_and(|p| p == "道具") {
                let id = String::from_utf8_lossy(id.value.split(|b| *b == b',').next().unwrap_or_default()).into_owned();
                let row = super::fields::unique(&mut items, &format!("Item {id}"));
                s.add(&["Items", &row], count, *file, 1, Some(99));
            }
        }
    }
    if s.places.is_empty() {
        return Err(bad.into());
    }
    let backend = Pak { raw: Arc::new(d.to_vec()), texts: Arc::new(texts), places: s.places };
    Ok(TreeDoc::new(s.view.into(), s.editable, KIND, Box::new(backend)).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(n: u32, name: &str) -> String {
        format!("\t[隊員{n}]\n\t{{\n\t\t[基本]\n\t\t{{\n\t\t\t編號 = {n}\n\t\t\t技能點數 = 2\n\t\t\t名字 = {name}\n\t\t\t等級 = 10\n\t\t\t經驗 = 1774\n\t\t\t體力now = 500\n\t\t\t體力max = 504\n\t\t\t魔力now = 60\n\t\t\t魔力max = 69\n\t\t}}\n\t\t[特技]\n\t\t{{\n\t\t\t[特技0]\n\t\t\t{{\n\t\t\t\t編號 = 331\n\t\t\t\t等級 = 3\n\t\t\t}}\n\t\t}}\n\t\t[屬性]\n\t\t{{\n\t\t\t力量 = 5\n\t\t\t幸運 = 101\n\t\t}}\n\t}}\n")
    }

    fn save(files: &[(&str, String)]) -> Vec<u8> {
        let mut d = (files.len() as u32 + 1).to_le_bytes().to_vec();
        let mut body = vec![];
        let start = 4 + ENTRY * (files.len() + 1);
        for (name, text) in files.iter().map(|(n, t)| (*n, t.replace('\n', "\r\n"))).chain([("", String::new())]) {
            d.extend(((start + body.len()) as u32).to_le_bytes());
            let mut name = encoding_rs::BIG5.encode(name).0.into_owned();
            name.resize(32, 0);
            d.extend(name);
            if !text.is_empty() {
                body.extend(pack(&encoding_rs::BIG5.encode(&text).0));
            }
        }
        d.extend(body);
        d
    }

    fn sample() -> Vec<u8> {
        let item = |n: u32, id: u32, count: u32| format!("\t\t[item{n}]\n\t\t{{\n\t\t\t數量 = {count}\n\t\t\tID = {id},0,0,\n\t\t}}\n");
        let party = format!("[-.-]\n{{\n\t[資源]\n\t{{\n\t\t錢 = 2500\n\t}}\n\t[道具]\n\t{{\n{}{}{}\t}}\n{}{}}}\n\0", item(0, 1, 12), item(1, 53, 1), item(2, 53, 1), person(0, "中文"), person(1, "中文"));
        let other = format!("[-.-]\n{{\n{}}}\n\0", person(0, "一人"));
        save(&[("game.key", "\0\0\0\u{1}".into()), ("時間.ini", "[時間]\n小時=0\n".into()), ("隊伍0.ini", other), ("隊伍2.ini", party), ("遊戲.ini", "[遊戲]\n目前隊伍=2\n".into())])
    }

    #[test]
    fn opens_and_changes() {
        let raw = sample();
        let mut doc = crate::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view["Money"], 2500);
        assert_eq!(doc.view["Items"], json!({"Item 1": 12, "Item 53": 1, "Item 53 (2)": 1}));
        assert_eq!(doc.view["Characters"].as_object().unwrap().len(), 2);
        assert_eq!(doc.view["Characters"]["中文"]["Level"], 10);
        assert_eq!(doc.view["Characters"]["中文 (2)"]["Luck"], 101);
        assert_eq!(doc.view["Other parties"].as_object().unwrap().len(), 1);
        doc.set("/Money", json!(9_999_999)).unwrap();
        doc.set("/Items/Item 53 (2)", json!(99)).unwrap();
        doc.set("/Characters/中文/HP", json!(504)).unwrap();
        assert!(doc.set("/Characters/中文/HP", json!(505)).is_err());
        assert!(doc.editable.contains_key("/Characters/中文/Level"));
        let out = doc.to_bytes().unwrap();
        let again = crate::fmt::parse_binary(&out).unwrap();
        assert_eq!(again.view, doc.view);
        // The files that hold nothing new keep their bytes.
        let (a, b) = (entries(&raw).unwrap(), entries(&out).unwrap());
        for i in [0, 1, 2, 4] {
            assert_eq!(raw[a[i].at.clone()], out[b[i].at.clone()]);
        }
    }

    #[test]
    fn names_of_the_simplified_release_read_right() {
        assert!(is_gb(&encoding_rs::GBK.encode("卡琳").0));
        assert!(!is_gb(&encoding_rs::BIG5.encode("中文").0));
    }

    #[test]
    fn other_files_are_refused() {
        let raw = sample();
        for end in [0, 4, 40, raw.len() - 1] {
            assert!(!looks(&raw[..end]));
        }
        let mut grown = raw.clone();
        grown.push(0);
        assert!(!looks(&grown));
        assert!(!looks(&save(&[("a", "b".into()), ("c", "d".into()), ("隊伍0.ini", "e".into())])));
        let party = "[-.-]\n{\n\t[資源]\n\t{\n\t\t錢 = 5\n\t}\n}\n\0";
        assert!(parse(&save(&[("game.key", "a".into()), ("b", "c".into()), ("隊伍0.ini", party.into())])).is_err());
        let at = entries(&raw).unwrap()[3].at.start + CODE.len();
        grown = raw;
        grown[at] ^= 0x40;
        assert!(parse(&grown).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save00.pak", &sample(), 30);
    }
}
