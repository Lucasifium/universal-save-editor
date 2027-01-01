//! Saves that keep .NET BinaryFormatter streams (see `nrbf`) inside a wrapper of their own.
//!
//! - Blackguards `.sav`: a 32-bit version (3), then the header and the game as two streams, one
//!   right after the other.
//! - TransOcean: The Shipping Company `.sav`: one stream whose texts are base64, and each of
//!   those is again a stream, padded with zeros. The company, its money and every ship are such
//!   texts; the ones for harbours, quests and the clock stay out of the view.

use super::nrbf;
use crate::tree::{child, Backend, TreeDoc};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};

pub const BLACKGUARDS: &str = "Blackguards save";
pub const TRANSOCEAN: &str = "TransOcean save";

#[derive(Clone, Debug)]
struct Parts {
    /// Bytes before the stream.
    head: Vec<u8>,
    whole: TreeDoc,
    /// The texts of `whole` that are streams: where each one is, and what it holds.
    inner: Vec<(String, TreeDoc)>,
    /// Each value: its part (none for `whole` itself) and its place there.
    leaves: Vec<(Option<usize>, String)>,
}

impl Parts {
    fn doc(&self, part: Option<usize>) -> &TreeDoc {
        part.map_or(&self.whole, |n| &self.inner[n].1)
    }

    /// Lists every value of a part under `at` in the shown tree. An object the game refers to
    /// from several places stays one value.
    fn add(&mut self, part: Option<usize>, at: &str, editable: &mut HashMap<String, usize>) {
        let places: Vec<(String, usize)> = self.doc(part).editable.iter().collect();
        let mut known: HashMap<usize, usize> = HashMap::new();
        for (p, leaf) in places {
            let n = *known.entry(leaf).or_insert(self.leaves.len());
            editable.insert(format!("{at}{p}"), n);
            if n == self.leaves.len() {
                self.leaves.push((part, p));
            }
        }
    }
}

/// How full a ship's tank can be: the ninth entry of its data sheet.
fn tank(ship: &Value) -> Option<f64> {
    ship.pointer("/dataSet/9")?.as_str()?.trim().parse().ok()
}

impl Backend for Parts {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut whole = self.whole.clone();
        let mut changed: BTreeMap<usize, TreeDoc> = BTreeMap::new();
        for (leaf, v) in changes {
            let (part, at) = &self.leaves[*leaf];
            let doc = match part {
                None => &mut whole,
                Some(n) => changed.entry(*n).or_insert_with(|| self.inner[*n].1.clone()),
            };
            doc.set(at, v.clone())?;
        }
        for (n, doc) in changed {
            whole.set(&self.inner[n].0, STANDARD.encode(doc.to_bytes()?).into())?;
        }
        Ok([&self.head[..], &whole.to_bytes()?].concat())
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        let (part, at) = &self.leaves[leaf];
        // Every number with decimals in these two games is a 32-bit float.
        match self.doc(*part).view.pointer(at) {
            Some(Value::Number(n)) if n.is_f64() => crate::tree::round_f32(v),
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (part, at) = &self.leaves[leaf];
        let doc = self.doc(*part);
        let most = match at.as_str() {
            "/fuelLoaded_float" => tank(&doc.view),
            "/floatCondition" => Some(1.0),
            _ => None,
        };
        if let (Some(most), Some(n)) = (most, v.as_f64()) {
            if !(0.0..=most).contains(&n) {
                return Err(format!("this must be a number from 0 to {most}"));
            }
        }
        doc.check(at, v)
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn holds(d: &[u8], name: &[u8]) -> bool {
    crate::fmt::find_bytes(&d[..d.len().min(200)], name).is_some()
}

pub fn looks(d: &[u8]) -> bool {
    blackguards(d) || (nrbf::looks(d) && holds(d, b"\x12MasterInfoSaveData"))
}

fn blackguards(d: &[u8]) -> bool {
    d.starts_with(&[3, 0, 0, 0]) && nrbf::looks(&d[4..]) && holds(d, b"SaveGame+HeaderV")
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if blackguards(d) {
        let mut parts = Parts { head: d[..4].to_vec(), whole: nrbf::parse(&d[4..]).ok()?, inner: vec![], leaves: vec![] };
        parts.whole.view.pointer("/1/_party/_players")?;
        let mut editable = HashMap::new();
        parts.add(None, "", &mut editable);
        let view = (*parts.whole.view).clone();
        return Some(TreeDoc::new(view, editable, BLACKGUARDS, Box::new(parts)));
    }
    let whole = nrbf::parse(d).ok()?;
    let mut parts = Parts { head: vec![], whole, inner: vec![], leaves: vec![] };
    let texts = streams(&parts.whole.view);
    let (mut view, mut ships, mut editable) = (Map::new(), vec![], HashMap::new());
    if let Some(info) = parts.whole.view.get("MasterInfoSaveData") {
        view.insert("Save".into(), info.clone());
    }
    for (at, doc) in texts {
        let part = Some(parts.inner.len());
        let shown = (*doc.view).clone();
        let place = if shown.get("companyName").is_some() {
            view.insert("Company".into(), shown);
            "/Company".into()
        } else if shown.get("credits").is_some() {
            view.insert("Finances".into(), shown);
            "/Finances".into()
        } else {
            ships.push(shown);
            format!("/Ships/{}", ships.len() - 1)
        };
        parts.inner.push((at, doc));
        parts.add(part, &place, &mut editable);
    }
    view.insert("Ships".into(), ships.into());
    view.get("Finances").and(view.get("Company"))?;
    Some(TreeDoc::new(Value::Object(view), editable, TRANSOCEAN, Box::new(parts)))
}

/// The texts one level down that hold the company, its money or a ship.
fn streams(whole: &Value) -> Vec<(String, TreeDoc)> {
    let mut out = vec![];
    for (name, list) in whole.as_object().into_iter().flatten() {
        for (i, text) in list.as_array().into_iter().flatten().enumerate() {
            let Some(raw) = text.as_str().and_then(|t| STANDARD.decode(t).ok().filter(|raw| STANDARD.encode(raw) == t)) else { continue };
            if ![&b"PlayerSaveData"[..], b"CreditsSaveData", b"ShipSaveData"].iter().any(|n| holds(&raw, n)) {
                continue;
            }
            if let Ok(doc) = nrbf::parse(&raw) {
                out.push((format!("{}/{i}", child("", name)), doc));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&[s.len() as u8][..], s.as_bytes()].concat()
    }

    /// A stream with one object, whose members are records of their own.
    fn stream(class: &str, members: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut d = vec![0];
        [1i32, -1, 1, 0].iter().for_each(|n| d.extend(n.to_le_bytes()));
        d.push(2);
        d.extend(1i32.to_le_bytes());
        d.extend(text(class));
        d.extend((members.len() as i32).to_le_bytes());
        members.iter().for_each(|(n, _)| d.extend(text(n)));
        members.iter().for_each(|(_, v)| d.extend(v));
        d.push(11);
        d
    }

    fn number(n: i32) -> Vec<u8> {
        [&[8, 8][..], &n.to_le_bytes()].concat()
    }

    fn float(n: f32) -> Vec<u8> {
        [&[8, 11][..], &n.to_le_bytes()].concat()
    }

    fn string(id: i32, s: &str) -> Vec<u8> {
        let mut out = vec![6];
        out.extend(id.to_le_bytes());
        let mut n = s.len();
        while n > 0x7f {
            out.push(n as u8 | 0x80);
            n >>= 7;
        }
        out.push(n as u8);
        out.extend(s.as_bytes());
        out
    }

    fn list(id: i32, items: &[Vec<u8>]) -> Vec<u8> {
        [&[16][..], &id.to_le_bytes(), &(items.len() as i32).to_le_bytes(), &items.concat()].concat()
    }

    #[test]
    fn blackguards_keeps_its_version_and_both_streams() {
        let party = |ducats| stream("Game", &[("_party", stream_object(ducats))]);
        fn stream_object(ducats: i32) -> Vec<u8> {
            let mut d = vec![2];
            d.extend(5i32.to_le_bytes());
            d.extend(text("Party"));
            d.extend(2i32.to_le_bytes());
            d.extend(text("_players"));
            d.extend(text("_ducats"));
            d.extend(list(6, &[string(7, "Naurim")]));
            d.extend(number(ducats));
            d
        }
        let file = |ducats| [&[3, 0, 0, 0][..], &stream("SaveGame+HeaderV3", &[("saveName", string(2, "Day 1"))]), &party(ducats)].concat();
        let d = file(24);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/1/_party/_ducats", 900.into()).unwrap();
        assert_eq!(t.to_bytes().unwrap(), file(900));
    }

    #[test]
    fn an_object_used_twice_changes_in_both_places() {
        let mut shared = vec![2];
        shared.extend(5i32.to_le_bytes());
        shared.extend(text("Hero"));
        shared.extend(1i32.to_le_bytes());
        shared.extend(text("x"));
        shared.extend(number(1));
        let again = [&[9][..], &5i32.to_le_bytes()].concat();
        let game = stream("Game", &[("_party", {
            let mut d = vec![2];
            d.extend(4i32.to_le_bytes());
            d.extend(text("Party"));
            d.extend(2i32.to_le_bytes());
            d.extend(text("_players"));
            d.extend(text("_leader"));
            d.extend(list(6, &[shared]));
            d.extend(again);
            d
        })]);
        let file = [&[3, 0, 0, 0][..], &stream("SaveGame+HeaderV3", &[("saveName", string(2, "Day 1"))]), &game].concat();
        let mut t = parse(&file).unwrap();
        t.set("/1/_party/_players/0/x", 5.into()).unwrap();
        assert_eq!(t.view.pointer("/1/_party/_leader/x"), Some(&5.into()));
    }

    #[test]
    fn transocean_changes_only_the_part_that_was_edited() {
        let part = |mut s: Vec<u8>, id| {
            s.resize(s.len().next_multiple_of(256), 0);
            string(id, &STANDARD.encode(s))
        };
        let file = |credits, fuel| {
            stream(
                "SaveGame",
                &[
                    ("MasterInfoSaveData", string(2, "Day 1")),
                    ("Object0", list(3, &[part(stream("PlayerSaveData", &[("companyName", string(2, "Player")), ("reputation", float(40.0))]), 10)])),
                    ("Object1", list(4, &[part(stream("CreditsSaveData", &[("credits", number(credits))]), 11)])),
                    ("Object2", list(5, &[string(12, "AAEC"), part(stream("ShipSaveData", &[("shipName", string(2, "Anna")), ("fuelLoaded_float", float(fuel)), ("dataSet", list(3, &vec![string(9, " 8000"); 10]))]), 13)])),
                ],
            )
        };
        let d = file(5000, 100.0);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Finances/credits", 9_000_000.into()).unwrap();
        t.set("/Ships/0/fuelLoaded_float", 8000.0.into()).unwrap();
        assert!(t.set("/Ships/0/fuelLoaded_float", 8001.0.into()).is_err());
        assert_eq!(t.to_bytes().unwrap(), file(9_000_000, 8000.0));
    }
}
