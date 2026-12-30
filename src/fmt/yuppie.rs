//! Yuppie Psycho saves (`save_<time>`), unpacked: every object is its class name, then named
//! texts, each with its length in one byte. What the player carries is one block of items with
//! its own length in front.

use crate::tree::{Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Yuppie Psycho save";

const LIST: &[u8] = b"\x1egame.persistence.ISerializable";
const ITEM: &str = "game.persistence.pojo.ItemPojo";
const CREDITS: i64 = i32::MAX as i64;
const STACK: i64 = i32::MAX as i64;

struct Texts<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Texts<'a> {
    fn number(&mut self) -> Option<usize> {
        let b = self.d.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_le_bytes(b.try_into().ok()?) as usize)
    }

    fn text(&mut self) -> Option<&'a str> {
        let len = usize::from(*self.d.get(self.at)?);
        let s = std::str::from_utf8(self.d.get(self.at + 1..self.at + 1 + len)?).ok()?;
        self.at += 1 + len;
        Some(s)
    }

    /// The named texts of one object, each with where its value is (length byte included).
    fn named(&mut self) -> Option<HashMap<&'a str, (&'a str, Range<usize>)>> {
        let mut out = HashMap::new();
        for _ in 0..self.number()? {
            let name = self.text()?;
            let from = self.at;
            out.insert(name, (self.text()?, from..self.at));
        }
        Some(out)
    }
}

#[derive(Clone, Debug)]
struct Yuppie {
    data: Arc<Vec<u8>>,
    /// Where the length of the block is.
    length: usize,
    counts: Vec<(Range<usize>, i64)>,
}

impl Backend for Yuppie {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut patches = Patches::default();
        let mut len = i64::from(u32::from_le_bytes(self.data[self.length..self.length + 4].try_into().map_err(|_| "the save is cut off")?));
        for (i, v) in changes {
            let at = self.counts[*i].0.clone();
            let text = v.as_i64().ok_or("expected a whole number")?.to_string();
            len += text.len() as i64 + 1 - at.len() as i64;
            patches.add(at.start, at.end, [&[text.len() as u8][..], text.as_bytes()].concat());
        }
        let len = u32::try_from(len).map_err(|e| e.to_string())?;
        patches.add(self.length, self.length + 4, len.to_le_bytes().to_vec());
        patches.apply(&self.data)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let most = self.counts[leaf].1;
        match v.as_i64() {
            Some(n) if (0..=most).contains(&n) => Ok(()),
            _ => Err(format!("must be a whole number between 0 and {most}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// `energy_bar` as `Energy bar`.
fn shown(name: &str) -> String {
    let s = name.replace('_', " ");
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// Reads the block of items whose list name is at `at`.
fn items(d: &[u8], at: usize) -> Option<(Vec<Value>, Vec<(Range<usize>, i64)>)> {
    let length = at.checked_sub(8)?;
    let mut r = Texts { d, at: length };
    let end = r.number()?.checked_add(length + 4)?;
    let count = r.number()?;
    r.text()?;
    let (mut rows, mut counts) = (vec![], vec![]);
    for _ in 0..count {
        let name = r.text()?;
        if r.text()? != ITEM {
            return None;
        }
        let values = r.named()?;
        let (n, place) = values.get("q")?;
        let n: i64 = n.parse().ok().filter(|n: &i64| *n >= 0)?;
        if r.number()? != 0 || values.get("n")?.0 != name {
            return None;
        }
        rows.push(json!({"Item": shown(name), "Count": n}));
        counts.push((place.clone(), if name == "credits" { CREDITS } else { STACK }));
    }
    (r.at == end && count > 0).then_some((rows, counts))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() < 64 || !d.starts_with(&[10, 0, 0, 0, 1, b's']) {
        return None;
    }
    let first = Texts { d, at: 0 }.named()?;
    let place = first.get("m")?.0;
    // Exactly one block of items, or it isn't clear which one the game uses.
    let mut found = memchr::memmem::find_iter(d, LIST).filter_map(|at| Some((at, items(d, at)?)));
    let (at, (rows, counts)) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let mut view = Map::from_iter([("Place".to_string(), Value::from(place.replace('_', " ")))]);
    let mut editable = HashMap::new();
    let mut list = vec![];
    for (i, row) in rows.into_iter().enumerate() {
        if row["Item"] == "Credits" {
            view.insert("Credits".into(), row["Count"].clone());
            editable.insert("/Credits".to_string(), i);
        } else {
            editable.insert(format!("/Items/{}/Count", list.len()), i);
            list.push(row);
        }
    }
    view.insert("Items".into(), list.into());
    let backend = Yuppie { data: Arc::new(d.to_vec()), length: at - 8, counts };
    Some(TreeDoc::new(view.into(), editable, KIND, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&[s.len() as u8][..], s.as_bytes()].concat()
    }

    fn save(credits: &str, water: &str) -> Vec<u8> {
        let mut block = 3u32.to_le_bytes().to_vec();
        block.extend(LIST);
        for (name, n) in [("credits", credits), ("paper_witch", "2"), ("water", water)] {
            block.extend(text(name));
            block.extend(text(ITEM));
            block.extend(2u32.to_le_bytes());
            [("n", name), ("q", n)].iter().for_each(|(k, v)| block.extend([text(k), text(v)].concat()));
            block.extend([0; 4]);
        }
        let mut d = 10u32.to_le_bytes().to_vec();
        for k in ["s", "n", "d", "m", "g", "t", "a", "x", "y", "o"] {
            d.extend([text(k), text("05_Office_Hall")].concat());
        }
        d.extend(LIST);
        d.extend((block.len() as u32).to_le_bytes());
        d.extend(block);
        d.extend(b"\x05\x00\x00\x00rest");
        d
    }

    #[test]
    fn changes_credits_and_items() {
        let d = save("155", "7");
        let mut doc = parse(&d).unwrap();
        assert_eq!(
            doc.view,
            json!({"Place": "05 Office Hall", "Credits": 155, "Items": [{"Item": "Paper witch", "Count": 2}, {"Item": "Water", "Count": 7}]})
        );
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Credits", json!(9999)).unwrap();
        doc.set("/Items/1/Count", json!(20)).unwrap();
        assert!(doc.set("/Items/1/Count", json!(5_000_000_000i64)).is_err());
        assert!(doc.set("/Credits", json!(-1)).is_err());
        assert_eq!(doc.to_bytes().unwrap(), save("9999", "20"));
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save("155", "7");
        assert!(parse(&d[..d.len() - 30]).is_none());
        assert!(parse(&[&d[..], &d[60..]].concat()).is_none());
        assert!(parse(&[10, 0, 0, 0, 1, b's']).is_none());
    }
}
