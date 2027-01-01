//! Legend of Grimrock II saves (`savegameNN.sav`): the bytes `GRIM`, a version and one zlib
//! stream. The unpacked data is a list of chunks as in the first game (a four-letter tag, a
//! 32-bit length, the data), but values carry a one-byte type and are kept as small as they can
//! be, and every text is a number into the string table in the first chunk (`STAB`). Each
//! `CHAR` chunk holds one champion (`CHAM`): the name, race and class, the food left, then a
//! `STAT` chunk for each stat and a `SKIL` chunk for each skill. A changed number may need more
//! room, so the lengths of the chunks around it are written again.

use crate::tree::{Backend, TreeDoc};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Arc;
use super::bytes::u32_at;

pub const KIND: &str = "Legend of Grimrock II save";
const MAX_INNER: u64 = 400 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    version: u32,
    original: Arc<Vec<u8>>,
    file: Arc<Vec<u8>>,
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    if !d.starts_with(b"GRIM") || d.get(8) != Some(&0x78) {
        return None;
    }
    let version = u32_at(d, 4)?;
    let mut inner = Vec::new();
    let mut z = ZlibDecoder::new(&d[8..]);
    (&mut z).take(MAX_INNER + 1).read_to_end(&mut inner).ok()?;
    let whole = z.total_in() as usize == d.len() - 8;
    if !whole || inner.len() as u64 > MAX_INNER || !inner.starts_with(b"STAB") {
        return None;
    }
    Some((Packed { version, original: Arc::new(inner.clone()), file: Arc::new(d.to_vec()) }, inner))
}

pub fn close(p: &Packed, data: &[u8]) -> Result<Vec<u8>, String> {
    if data == p.original.as_slice() {
        return Ok((*p.file).clone());
    }
    let mut out = b"GRIM".to_vec();
    out.extend_from_slice(&p.version.to_le_bytes());
    let mut z = ZlibEncoder::new(out, Compression::default());
    z.write_all(data).map_err(|e| e.to_string())?;
    z.finish().map_err(|e| e.to_string())
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"STAB") && chunks(d, 0, d.len()).is_some_and(|c| c.iter().any(|c| &c.tag == b"CHAR"))
}

struct Chunk {
    tag: [u8; 4],
    at: usize,
    end: usize,
}

fn chunk(d: &[u8], at: usize, end: usize) -> Option<Chunk> {
    let tag: [u8; 4] = d.get(at..at + 4)?.try_into().ok()?;
    if !tag.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        return None;
    }
    let stop = (at + 8).checked_add(u32_at(d, at + 4)? as usize)?;
    (stop <= end).then_some(Chunk { tag, at: at + 8, end: stop })
}

/// Every chunk from `at` to `end`, or None when they do not add up exactly.
fn chunks(d: &[u8], mut at: usize, end: usize) -> Option<Vec<Chunk>> {
    let mut out = vec![];
    while at < end {
        let c = chunk(d, at, end)?;
        at = c.end;
        out.push(c);
    }
    Some(out)
}

#[derive(Debug, PartialEq)]
enum Val {
    /// A place in the string table, from 1.
    Text(usize),
    Num(f64),
    /// A type with no data behind it.
    Bare,
}

fn value(d: &[u8], at: usize) -> Option<(Val, usize)> {
    let r = |n: usize| d.get(at + 1..at + 1 + n);
    Some(match d.get(at)? {
        0 => (Val::Text(u16::from_le_bytes(r(2)?.try_into().ok()?).into()), at + 3),
        1 => (Val::Text(u32_at(d, at + 1)? as usize), at + 5),
        2 => (Val::Num(r(1)?[0].into()), at + 2),
        3 => (Val::Num(u16::from_le_bytes(r(2)?.try_into().ok()?).into()), at + 3),
        4 => (Val::Num(u32_at(d, at + 1)?.into()), at + 5),
        5 => (Val::Num(f64::from_le_bytes(r(8)?.try_into().ok()?)), at + 9),
        6..=8 => (Val::Bare, at + 1),
        _ => return None,
    })
}

/// A number the way the game writes it: whole ones in the fewest bytes, the rest as a float.
fn number(v: f64) -> Vec<u8> {
    if v.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&v) {
        return [&[5], &v.to_le_bytes()[..]].concat();
    }
    match v as u32 {
        n @ 0..=0xFF => vec![2, n as u8],
        n @ 0x100..=0xFFFF => [&[3], &(n as u16).to_le_bytes()[..]].concat(),
        n => [&[4], &n.to_le_bytes()[..]].concat(),
    }
}

fn texts(d: &[u8], c: &Chunk) -> Option<Vec<(usize, usize)>> {
    let mut out = vec![];
    let mut p = c.at;
    while p < c.end {
        let n = u32_at(d, p)? as usize;
        let stop = (p + 4).checked_add(n).filter(|e| *e <= c.end)?;
        if out.len() >= 1 << 20 {
            return None;
        }
        out.push((p + 4, stop));
        p = stop;
    }
    Some(out)
}

#[derive(Clone, Debug)]
struct Leaf {
    /// Where the value's type byte is, and the byte after the value.
    at: usize,
    end: usize,
    /// The length fields of the chunks around it.
    lengths: [usize; 3],
    most: f64,
    whole: bool,
}

#[derive(Clone, Debug)]
struct Grim2 {
    data: Arc<Vec<u8>>,
    leaves: Vec<Leaf>,
}

impl Backend for Grim2 {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = (*self.data).clone();
        let mut todo = changes.iter().map(|(i, v)| (&self.leaves[*i], v)).collect::<Vec<_>>();
        // From the back, so the places in front stay where they are.
        todo.sort_by_key(|(l, _)| std::cmp::Reverse(l.at));
        for (l, v) in todo {
            let new = number(v.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number))?);
            let grown = new.len() as i64 - (l.end - l.at) as i64;
            out.splice(l.at..l.end, new);
            for at in l.lengths.iter().filter(|a| **a != 0) {
                let len = i64::from(u32_at(&out, *at).ok_or(problem!(CutOff))?) + grown;
                let len = u32::try_from(len).map_err(|e| e.to_string())?;
                out[*at..*at + 4].copy_from_slice(&len.to_le_bytes());
            }
        }
        Ok(out)
    }

    /// To two places, as it is shown when the save is read again.
    fn normalize(&self, _leaf: usize, v: Value) -> Value {
        v.as_f64().filter(|f| f.is_finite()).map_or(v, shown)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Leaf { most, whole, .. } = self.leaves[leaf];
        match v.as_f64() {
            Some(f) if whole && f.fract() != 0.0 => Err(problem!(Whole).into()),
            Some(f) if (0.0..=most).contains(&f) => Ok(()),
            _ => Err(format!("this must be a number from 0 to {most}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn shown(f: f64) -> Value {
    if f.fract() == 0.0 && f.abs() < 1e12 {
        Value::from(f as i64)
    } else {
        crate::tree::num((f * 100.0).round() / 100.0)
    }
}

/// The maxima are kept without what the attributes add: 5 health for each point of vitality and 5
/// energy for each point of willpower, so the current values go well above them.
const STATS: [(&str, &str, f64); 8] = [
    ("health", "Health", 999_999.0),
    ("max_health", "Base maximum health", 999_999.0),
    ("energy", "Energy", 999_999.0),
    ("max_energy", "Base maximum energy", 999_999.0),
    ("strength", "Strength", 99_999.0),
    ("dexterity", "Dexterity", 99_999.0),
    ("vitality", "Vitality", 99_999.0),
    ("willpower", "Willpower", 99_999.0),
];

struct Party<'a> {
    d: &'a [u8],
    texts: Vec<(usize, usize)>,
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
}

impl Party<'_> {
    fn text(&self, v: &Val) -> Option<String> {
        let Val::Text(i) = v else { return None };
        let (a, b) = *self.texts.get(i.checked_sub(1)?)?;
        String::from_utf8(self.d[a..b].to_vec()).ok()
    }

    fn add(&mut self, m: &mut Map<String, Value>, path: String, label: &str, v: f64, leaf: Leaf) {
        self.editable.insert(path, self.leaves.len());
        self.leaves.push(leaf);
        m.insert(label.into(), shown(v));
    }

    fn champion(&mut self, c: &Chunk, idx: usize) -> Option<Value> {
        let d = self.d;
        // The place in the party, then the champion.
        let (_, at) = value(d, c.at)?;
        let ch = chunk(d, at, c.end).filter(|c| &c.tag == b"CHAM")?;
        let mut head = vec![];
        let mut p = ch.at;
        while p < ch.end && !(d[p].is_ascii_uppercase()) {
            // A champion starts with about a dozen values.
            if head.len() >= 256 {
                return None;
            }
            let (v, next) = value(d, p)?;
            head.push((v, p, next));
            p = next;
        }
        let mut m = Map::new();
        // Names in another alphabet are kept in the code page of the machine that saved them.
        let name = head.get(1).and_then(|h| self.text(&h.0)).filter(|n| !n.is_empty());
        m.insert("Name".into(), name.unwrap_or_else(|| format!("Champion {}", idx + 1)).into());
        let n = head.len();
        for (label, i) in [("Race", 3), ("Class", 2)] {
            if let Some(t) = n.checked_sub(i).and_then(|i| self.text(&head[i].0)) {
                m.insert(label.into(), t.into());
            }
        }
        let around = [c.at - 4, ch.at - 4, 0];
        if let Some((Val::Num(v), at, end)) = head.get(7) {
            if (0.0..=1000.0).contains(v) {
                self.add(&mut m, format!("/Party/{idx}/Food"), "Food", *v, Leaf { at: *at, end: *end, lengths: around, most: 1000.0, whole: false });
            }
        }
        let mut skills = Map::new();
        for part in chunks(d, p, ch.end)? {
            if !matches!(&part.tag, b"STAT" | b"SKIL") {
                continue;
            }
            let (key, at) = value(d, part.at)?;
            let (Some(key), (Val::Num(v), end)) = (self.text(&key), value(d, at)?) else { continue };
            if end != part.end {
                continue;
            }
            let mut leaf = Leaf { at, end, lengths: [around[0], around[1], part.at - 4], most: 5.0, whole: true };
            if &part.tag == b"SKIL" {
                self.add(&mut skills, format!("/Party/{idx}/Skills/{}", crate::tree::esc(&key)), &key, v, leaf);
            } else if let Some((_, label, most)) = STATS.iter().find(|s| s.0 == key) {
                leaf.most = *most;
                // Health and energy come back a little at a time.
                leaf.whole = !key.contains("health") && !key.contains("energy");
                self.add(&mut m, format!("/Party/{idx}/{label}"), label, v, leaf);
            }
        }
        m.insert("Skills".into(), Value::Object(skills));
        Some(Value::Object(m))
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "not a Legend of Grimrock II save";
    let cs = chunks(d, 0, d.len()).ok_or(bad)?;
    let table = cs.first().filter(|c| &c.tag == b"STAB").and_then(|c| texts(d, c)).ok_or(bad)?;
    let mut party = Party { d, texts: table, leaves: vec![], editable: HashMap::new() };
    let mut rows = vec![];
    for c in cs.iter().filter(|c| &c.tag == b"CHAR") {
        rows.push(party.champion(c, rows.len()).ok_or(bad)?);
    }
    if rows.is_empty() || party.leaves.is_empty() {
        return Err(problem!(Missing, "no party members").into());
    }
    let view = serde_json::json!({ "Party": rows });
    let backend = Grim2 { data: Arc::new(d.to_vec()), leaves: party.leaves };
    Ok(TreeDoc::new(view, party.editable, KIND, Box::new(backend)).with_note(crate::i18n::tx(
        "Close the game first. The base maxima leave out what vitality and willpower add (5 health or energy a point).",
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
        [&tag[..], &(body.len() as u32).to_le_bytes(), body].concat()
    }

    fn made() -> Vec<u8> {
        let words = ["Player", "portrait", "human", "fighter", "male", "health", "strength", "armors"];
        let table: Vec<u8> = words.iter().flat_map(|w| [&(w.len() as u32).to_le_bytes()[..], w.as_bytes()].concat()).collect();
        let t = |i: u8| vec![0, i, 0];
        let mut cham = [vec![2, 1], t(1), t(2), vec![2, 0, 2, 0, 2, 1, 2, 9], number(945.5), vec![2, 0], number(8917.0), vec![6, 2, 1, 2, 0], t(3), t(4), t(5)].concat();
        for (tag, name, v) in [(b"STAT", 6, 120.0), (b"STAT", 7, 14.0), (b"SKIL", 8, 3.0)] {
            cham.extend(wrap(tag, &[t(name), number(v)].concat()));
        }
        let party = [vec![2, 1], wrap(b"CHAM", &cham)].concat();
        [wrap(b"STAB", &table), wrap(b"CHAR", &party), wrap(b"LEVL", &[1, 2, 3])].concat()
    }

    #[test]
    fn a_wider_number_moves_the_rest_along() {
        let d = made();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let at = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap();
        assert_eq!(at(&doc, "/Party/0/Name"), "Player");
        assert_eq!(at(&doc, "/Party/0/Class"), "fighter");
        assert_eq!(at(&doc, "/Party/0/Food"), 945.5);
        doc.set("/Party/0/Health", 5000.into()).unwrap();
        doc.set("/Party/0/Strength", 99_999.into()).unwrap();
        doc.set("/Party/0/Food", 1000.into()).unwrap();
        doc.set("/Party/0/Skills/armors", 5.into()).unwrap();
        assert!(doc.set("/Party/0/Skills/armors", 6.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert!(out.ends_with(&[1, 2, 3]));
        let again = parse(&out).unwrap();
        for (p, v) in [("Health", 5000), ("Strength", 99_999), ("Food", 1000), ("Skills/armors", 5)] {
            assert_eq!(at(&again, &format!("/Party/0/{p}")), v, "{p}");
        }
        // And back to the start.
        let mut again = again;
        for (p, v) in [("Health", 120.0), ("Strength", 14.0), ("Food", 945.5), ("Skills/armors", 3.0)] {
            again.set(&format!("/Party/0/{p}"), serde_json::json!(v)).unwrap();
        }
        assert_eq!(again.to_bytes().unwrap(), d);
    }

    #[test]
    fn packs_and_refuses_damage() {
        let d = made();
        let f = close(&Packed { version: 17, original: Arc::new(vec![]), file: Arc::new(vec![]) }, &d).unwrap();
        let (p, inner) = open(&f).unwrap();
        assert_eq!(inner, d);
        assert_eq!(close(&p, &inner).unwrap(), f);
        assert!(open(&f[..f.len() - 3]).is_none());
        for i in 0..d.len() {
            let _ = parse(&d[..i]);
            let mut bad = d.clone();
            bad[i] = 0xEE;
            let _ = parse(&bad);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(), 30);
    }
}
