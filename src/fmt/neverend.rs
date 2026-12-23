//! Neverend and Louisiana Adventure saves, two games on one engine.
//!
//! 0x18CF7BE3, the time of the save and its name (each behind its length), the packed and the
//! unpacked size, then a zlib stream of text. A line is `name value`, or a group:
//!
//! ```text
//! %character HERO {
//!     experience 10000
//!     %inventory #13f60cc8 {
//!         money 56
//! ```

use super::spans::{self, u32_at, Kind, Span};
use crate::tree::TreeDoc;
use flate2::{bufread::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "Neverend save";

const MAGIC: &[u8] = b"\xE3\x7B\xCF\x18";
const START: &[u8] = b"%savegame\n{\n";
const MAX_TEXT: u64 = 1 << 26;
const MOST: i64 = 999_999_999;
/// No game file has longer names or paths than this.
const LONGEST: usize = 256;
const LONGEST_PATH: usize = 1024;

/// Where the two sizes are.
fn sizes_at(d: &[u8]) -> Option<usize> {
    let mut at = MAGIC.len();
    for _ in 0..2 {
        at = (at + 4).checked_add(u32_at(d, at)? as usize)?;
    }
    Some(at)
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let at = d.starts_with(MAGIC).then(|| sizes_at(d))??;
    let (packed, size) = (u32_at(d, at)? as usize, u32_at(d, at + 4)? as usize);
    if packed != d.len().checked_sub(at + 8)? {
        return None;
    }
    let mut text = vec![];
    ZlibDecoder::new(&d[at + 8..]).take(MAX_TEXT).read_to_end(&mut text).ok()?;
    (text.len() == size && text.starts_with(START)).then_some(text)
}

pub fn pack(old: &[u8], text: &[u8]) -> Result<Vec<u8>, String> {
    let at = sizes_at(old).ok_or("the save is cut off")?;
    let size = u32::try_from(text.len()).map_err(|_| "The save is too big")?;
    let mut z = ZlibEncoder::new(vec![], Compression::default());
    z.write_all(text).map_err(|e| e.to_string())?;
    let z = z.finish().map_err(|e| e.to_string())?;
    Ok([&old[..at], &(z.len() as u32).to_le_bytes(), &size.to_le_bytes(), &z].concat())
}

struct Group {
    /// `character`, and `HERO` when the first line says it.
    word: String,
    name: Option<String>,
    values: Vec<(String, Range<usize>)>,
    groups: Vec<Group>,
}

fn text(d: &[u8]) -> String {
    String::from_utf8_lossy(d).trim_matches('"').to_string()
}

/// The words of a group's first line. `#13f60cc8` was an address in memory and says nothing.
fn group(line: &[u8]) -> Group {
    let line = text(line);
    let mut words = line.trim_start_matches('%').split(' ');
    let word = words.next().unwrap_or_default().to_string();
    let name = words.next().filter(|w| !w.starts_with('#') && !w.is_empty()).map(|w| w.trim_matches('"').to_string());
    Group { word, name, values: vec![], groups: vec![] }
}

fn groups(d: &[u8]) -> Option<Group> {
    let mut open = vec![group(b"savegame")];
    let mut at = START.len();
    let mut before = 0..0;
    while at < d.len() {
        let start = at + d[at..].iter().take_while(|b| **b == b'\t').count();
        let mut end = start + memchr::memchr(b'\n', &d[start..])?;
        // A text can have line breaks. It ends with the next quote at the end of a line.
        if memchr::memchr_iter(b'"', &d[start..end]).count() % 2 == 1 {
            end += 1 + super::find_bytes(&d[end..], b"\"\n")?;
        }
        at = end + 1;
        let s = &d[start..end];
        if s.starts_with(b"%") && s.len() > LONGEST {
            return None;
        }
        if s == b"}" {
            let done = open.pop()?;
            let Some(o) = open.last_mut() else {
                return d[at..].iter().all(u8::is_ascii_whitespace).then_some(done);
            };
            o.groups.push(done);
        } else if let Some(first) = s.strip_suffix(b" {").or_else(|| (s == b"{").then_some(&d[before.clone()])) {
            if open.len() > 64 {
                return None;
            }
            open.push(group(first));
        } else if s.starts_with(b"%") {
            // The brace is on the next line.
            before = start..end;
        } else if let Some(space) = memchr::memchr(b' ', s) {
            if space > LONGEST {
                return None;
            }
            open.last_mut()?.values.push((text(&s[..space]), start + space + 1..end));
        }
    }
    None
}

/// The name, or the name with a number behind it when the group has it already.
/// `seen` counts how often each name came.
fn free(seen: &mut HashMap<String, u32>, name: &str) -> Option<String> {
    let n = seen.entry(name.to_string()).or_default();
    *n += 1;
    match *n {
        1 => Some(name.to_string()),
        2..1000 => Some(format!("{name} ({n})")),
        _ => None,
    }
}

fn show(d: &[u8], g: &Group, path: &str, found: &mut Vec<(String, Span)>) -> Map<String, Value> {
    let below = |name: &str| format!("{path}/{}", name.replace('~', "~0").replace('/', "~1"));
    let (mut map, mut seen) = (Map::new(), HashMap::new());
    if path.len() > LONGEST_PATH {
        return map;
    }
    for (name, at) in &g.values {
        let raw = &d[at.clone()];
        let Some(name) = free(&mut seen, name).filter(|n| !map.contains_key(n)) else { continue };
        let whole = spans::read(raw, Kind::Number(0, MOST));
        let kind = match &whole {
            Some(n) if n.as_i64().is_some_and(|n| (0..=MOST).contains(&n)) => Some(Kind::Number(0, MOST)),
            Some(_) => Some(Kind::Number(i64::from(i32::MIN), i64::from(i32::MAX))),
            None => Some(Kind::Real(-1e9, 1e9)),
        };
        match kind.and_then(|k| Some((spans::read(raw, k)?, k))) {
            Some((v, kind)) => {
                found.push((below(&name), Span { at: vec![at.clone()], lengths: vec![], kind }));
                map.insert(name, v);
            }
            None => {
                map.insert(name, text(raw).into());
            }
        }
    }
    let mut seen: HashMap<&str, HashMap<String, u32>> = HashMap::new();
    for sub in &g.groups {
        // A group without a name often holds it as its `id`.
        let id = sub.values.iter().find(|v| v.0 == "id").map(|v| text(&d[v.1.clone()]));
        match sub.name.clone().or(id).filter(|n| !n.is_empty() && n.len() <= LONGEST) {
            Some(name) => {
                let mut kin = match map.get_mut(&sub.word) {
                    Some(Value::Object(m)) => std::mem::take(m),
                    Some(_) => continue,
                    None => Map::new(),
                };
                if let Some(name) = free(seen.entry(&sub.word).or_default(), &name).filter(|n| !kin.contains_key(n)) {
                    let here = format!("{}/{}", below(&sub.word), name.replace('~', "~0").replace('/', "~1"));
                    let v = show(d, sub, &here, found);
                    kin.insert(name, v.into());
                }
                map.insert(sub.word.clone(), kin.into());
            }
            None if !map.contains_key(&sub.word) => {
                let v = show(d, sub, &below(&sub.word), found);
                map.insert(sub.word.clone(), v.into());
            }
            None => {}
        }
    }
    map
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(START) {
        return None;
    }
    let all = groups(d)?;
    let mut found = vec![];
    let view = show(d, &all, "", &mut found);
    Some(spans::finish(d, view.into(), found, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TEXT: &[u8] = b"%savegame\n{\n\tversion 1\n\tmusic \"Song01.mp3\"\n\tdiary \"one\n}\n%two {\nthree\"\n\tchar-id1 \"HERO\"\n\t%character HERO {\n\t\texperience 10000\n\t\tpos-x -264.693\n\t\t%ability {\n\t\t\tid \"ATK\"\n\t\t\ttotal-count 1\n\t\t}\n\t\t%ability {\n\t\t\tid \"HEAL\"\n\t\t\ttotal-count 2\n\t\t}\n\t\t%inventory #13f60cc8 {\n\t\t\tid \"HERO\"\n\t\t\tmoney 56\n\t\t\t%item RUN_V #1 {\n\t\t\t\tcount 3\n\t\t\t\tnote \"a { b\"\n\t\t\t}\n\t\t\t%item RUN_V #2 {\n\t\t\t\tcount 4\n\t\t\t}\n\t\t}\n\t}\n\t%character \"BOB\"\n\t{\n\t\thp -5\n\t}\n}\n";

    fn save() -> Vec<u8> {
        let head = [MAGIC, &[3, 0, 0, 0], b"now", &[4, 0, 0, 0], b"\xCC\xE8b ", &[0; 8]].concat();
        pack(&head, TEXT).unwrap()
    }

    #[test]
    fn opens_and_edits() {
        let d = save();
        assert_eq!(open(&d).unwrap(), TEXT);
        assert_eq!(pack(&d, TEXT).unwrap(), d);
        let mut t = parse(TEXT).unwrap();
        let hero = &t.view["character"]["HERO"];
        assert_eq!(hero["ability"], json!({"ATK": {"id": "ATK", "total-count": 1}, "HEAL": {"id": "HEAL", "total-count": 2}}));
        assert_eq!(hero["inventory"]["HERO"]["money"], json!(56));
        assert_eq!(hero["inventory"]["HERO"]["item"].as_object().unwrap().values().map(|v| v["count"].clone()).collect::<Vec<_>>(), [json!(3), json!(4)]);
        assert_eq!(t.view["diary"], json!("one\n}\n%two {\nthree"));
        assert_eq!(t.view["character"]["BOB"]["hp"], json!(-5));
        t.set("/character/HERO/inventory/HERO/money", json!(99_999)).unwrap();
        assert!(t.set("/character/HERO/experience", json!(-1)).is_err());
        let text = t.to_bytes().unwrap();
        assert_eq!(text, String::from_utf8(TEXT.to_vec()).unwrap().replace("money 56", "money 99999").into_bytes());
        assert_eq!(open(&pack(&d, &text).unwrap()).unwrap(), text);
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = save();
        for i in 0..d.len() {
            assert!(open(&d[..i]).is_none());
            let mut bad = d.clone();
            bad[i] ^= 0x55;
            let _ = open(&bad);
        }
        for i in 0..TEXT.len() - 1 {
            assert!(parse(&TEXT[..i]).is_none());
        }
    }
}
