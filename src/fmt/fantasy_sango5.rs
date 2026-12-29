//! Fantasy Sango 5 saves: "UjFS5SaveFile", the date, then records of a number, a length and the
//! data. Record 200 is JSON in UTF-16 with the party and the bag. No checksum.

use super::bytes::{put32, size_at, u32_at};
use crate::i18n::tx;
use crate::tree::{Backend, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Fantasy Sango 5 save";
const MARK: &[u8] = b"UjFS5SaveFile\0";
const FIRST: usize = 0x58;
const PARTY: u32 = 200;
/// The bag keeps the money as an item.
const MONEY: i64 = 1;

/// Where the record with the party starts and how long its data is.
fn party(d: &[u8]) -> Option<(usize, usize)> {
    let (mut at, mut found) = (FIRST, None);
    while at < d.len() {
        let size = size_at(d, at + 4)?;
        d.get(at + 8..(at + 8).checked_add(size)?)?;
        if u32_at(d, at) == Some(PARTY) && found.is_none() && size % 2 == 0 {
            found = Some((at, size));
        }
        at += 8 + size;
    }
    found
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MARK) && party(d).is_some()
}

/// A number in the text and the least and most that may go there.
#[derive(Clone, Debug)]
struct Place {
    at: Range<usize>,
    least: i64,
    most: i64,
}

#[derive(Clone, Debug)]
struct Party {
    save: Arc<Vec<u8>>,
    record: usize,
    size: usize,
    /// The places by leaf: one number can be kept twice.
    places: Vec<Vec<Place>>,
}

impl Backend for Party {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = (*self.save).clone();
        let mut todo = vec![];
        for (leaf, v) in changes {
            let n = v.as_i64().ok_or("expected a whole number")?;
            todo.extend(self.places[*leaf].iter().map(|p| (p.at.clone(), n)));
        }
        // From the back, so the places in front stay where they are.
        todo.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
        for (at, n) in todo {
            out.splice(at, n.to_string().bytes().flat_map(|b| [b, 0]));
        }
        let size = self.size + out.len() - self.save.len();
        put32(&mut out, self.record + 4, u32::try_from(size).map_err(|_| "The save is too big")?);
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Place { least, most, .. } = self.places[leaf][0];
        match v.as_i64() {
            Some(n) if (least..=most).contains(&n) => Ok(()),
            _ => Err(format!("must be a whole number between {least} and {most}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The text of the record: one byte a letter, so places are easy to work out.
struct Text {
    letters: Vec<u8>,
    start: usize,
}

impl Text {
    fn find(&self, within: &Range<usize>, words: &[u8]) -> Option<usize> {
        Some(within.start + super::find_bytes(self.letters.get(within.clone())?, words)? + words.len())
    }

    /// The whole number behind `name` and its place in the file; `_` holds one inside an object.
    fn number(&self, within: &Range<usize>, name: &str) -> Option<(i64, Range<usize>)> {
        let mut at = self.find(within, format!("\"{name}\":").as_bytes())?;
        let space = |mut at: usize| {
            while self.letters.get(at).is_some_and(u8::is_ascii_whitespace) {
                at += 1;
            }
            at
        };
        at = space(at);
        if self.letters.get(at) == Some(&b'{') {
            at = space(self.find(&(at..within.end), b"\"_\":").filter(|&p| p < at + 24)?);
        }
        let len = self.letters[at..within.end].iter().take_while(|b| b.is_ascii_digit()).count();
        let n = std::str::from_utf8(&self.letters[at..at + len]).ok()?.parse().ok()?;
        // A decimal is something else.
        (self.letters.get(at + len) != Some(&b'.')).then_some((n, self.start + 2 * at..self.start + 2 * (at + len)))
    }

    /// The bracket at or after `at`, up to the one that closes it.
    fn block(&self, at: usize) -> Option<Range<usize>> {
        let open = at + self.letters.get(at..)?.iter().position(|b| b"[{".contains(b))?;
        let (mut deep, mut quoted, mut p) = (0, false, open);
        while let Some(&b) = self.letters.get(p) {
            match b {
                b'\\' if quoted => p += 1,
                b'"' => quoted = !quoted,
                b'[' | b'{' if !quoted => deep += 1,
                b']' | b'}' if !quoted => {
                    deep -= 1;
                    if deep == 0 {
                        return Some(open..p + 1);
                    }
                }
                _ => {}
            }
            p += 1;
        }
        None
    }

    /// The objects of the list called `name` inside `within`.
    fn list(&self, within: &Range<usize>, name: &str) -> Vec<Range<usize>> {
        let mut out = vec![];
        let Some(list) = self.find(within, format!("\"{name}\":").as_bytes()).and_then(|at| self.block(at)) else { return out };
        let mut at = list.start + 1;
        while let Some(object) = self.block(at).filter(|o| o.end < list.end) {
            at = object.end;
            out.push(object);
        }
        out
    }
}

#[derive(Default)]
struct Shown {
    view: Map<String, Value>,
    editable: HashMap<String, usize>,
    places: Vec<Vec<Place>>,
}

impl Shown {
    fn add(&mut self, group: &str, row: Option<&str>, name: &str, n: i64, at: Vec<Range<usize>>, least: i64, most: i64) {
        let Some(mut map) = self.view.entry(group).or_insert_with(|| json!({})).as_object_mut() else { return };
        if let Some(row) = row {
            let Some(inner) = map.entry(row).or_insert_with(|| json!({})).as_object_mut() else { return };
            map = inner;
        }
        if map.contains_key(name) {
            return;
        }
        map.insert(name.into(), n.into());
        if (least..=most).contains(&n) {
            let path = row.map_or_else(|| format!("/{group}/{name}"), |row| format!("/{group}/{row}/{name}"));
            self.editable.insert(path, self.places.len());
            self.places.push(at.into_iter().map(|at| Place { at, least, most }).collect());
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (record, size) = party(d).filter(|_| looks(d)).ok_or("Not a Fantasy Sango 5 save.")?;
    let start = record + 8;
    let letters: Vec<u8> = d[start..start + size].chunks_exact(2).map(|c| if c[1] == 0 && c[0] < 0x80 { c[0] } else { b'?' }).collect();
    let text = Text { letters, start };
    let all = text.block(0).ok_or("The party can't be read.")?;
    let part = |name: &str| text.find(&all, format!("\"{name}\":").as_bytes()).and_then(|at| text.block(at));
    let mut s = Shown::default();
    if let Some(stash) = part("__stash") {
        for item in text.list(&stash, "Items") {
            let (Some((id, _)), Some((n, at))) = (text.number(&item, "ID"), text.number(&item, "Count")) else { continue };
            if id == MONEY {
                s.add("Party", None, "Money", n, vec![at], 0, 99_999_999);
            } else {
                s.add("Items", None, &format!("Item {id}"), n, vec![at], 1, 999);
            }
        }
    }
    for role in part("__roles").map(|r| text.list(&r, "List")).unwrap_or_default() {
        let Some((id, _)) = text.number(&role, "RoleID") else { continue };
        let row = format!("Hero {id}");
        let inner = |name: &str| text.find(&role, format!("\"{name}\":").as_bytes()).and_then(|at| text.block(at));
        let (Some(base), now) = (inner("BaseData"), inner("NowData")) else { continue };
        for (label, key) in [("HP", "HP"), ("MP", "MP")] {
            if let Some((n, at)) = now.as_ref().and_then(|r| text.number(r, key)) {
                s.add("Heroes", Some(&row), label, n, vec![at], 0, 99_999);
            }
        }
        for (label, key, most) in [(tx("Max HP"), "HP", 99_999), (tx("Max MP"), "MP", 99_999), ("Attack", "Power", 9999), (tx("Inner force"), "IForce", 9999), (tx("Strength"), "Strong", 9999), ("Defense", "Defend", 9999), ("Speed", "Speed", 9999), ("Experience", "Exp", 99_999_999)] {
            let Some((n, at)) = text.number(&base, key) else { continue };
            let mut places = vec![at];
            // The current value follows while nothing raises or lowers it.
            if !["HP", "MP", "Exp"].contains(&key) {
                places.extend(now.as_ref().and_then(|r| text.number(r, key)).filter(|(m, _)| *m == n).map(|(_, at)| at));
            }
            s.add("Heroes", Some(&row), label, n, places, 0, most);
        }
    }
    if s.places.is_empty() {
        return Err("Neither money nor heroes in this save.".into());
    }
    let backend = Party { save: Arc::new(d.to_vec()), record, size, places: s.places };
    Ok(TreeDoc::new(s.view.into(), s.editable, KIND, Box::new(backend)).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let count = |n: i64| json!({"_": n, "_seted": true});
        let stats = json!({"HP": count(5608), "MP": count(1922), "Power": count(309), "IForce": count(141), "Strong": count(131), "Defend": count(219), "Speed": count(194)});
        let mut base = stats.clone();
        base["Exp"] = count(61_441_602);
        base["ExpMax"] = count(1_868_372);
        let role = |id: i64| json!({"BaseData": base, "NowData": stats, "RoleID": id, "Name": "赵云 [\"]"});
        let party = json!({"__roles": {"List": [role(1), role(4)]}, "__stash": {"Items": [{"ID": 1, "Count": count(99_899)}, {"ID": 3, "Count": count(65)}]}});
        let mut d = MARK.to_vec();
        d.resize(FIRST, 0);
        for (id, text) in [(100u32, "{}".to_string()), (PARTY, serde_json::to_string_pretty(&party).unwrap()), (201, "{\"MapID\":201}".to_string())] {
            let data: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            d.extend(id.to_le_bytes());
            d.extend((data.len() as u32).to_le_bytes());
            d.extend(data);
        }
        d
    }

    #[test]
    fn party_and_bag_open_and_grow() {
        let raw = sample();
        let mut doc = crate::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Party"]["Money"], json!(99_899));
        assert_eq!(doc.view["Items"], json!({"Item 3": 65}));
        assert_eq!(doc.view["Heroes"]["Hero 4"]["Attack"], json!(309));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Party/Money", json!(99_999_999)).unwrap();
        doc.set("/Heroes/Hero 1/Attack", json!(9999)).unwrap();
        doc.set("/Heroes/Hero 4/HP", json!(1)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), raw.len() + 2 * (3 + 2 - 3));
        let again = crate::fmt::parse_binary(&out).unwrap();
        assert_eq!(again.view, doc.view);
    }

    #[test]
    fn other_files_are_refused() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 1]));
        assert!(!looks(&d[1..]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sav", &sample(), 20);
    }
}
