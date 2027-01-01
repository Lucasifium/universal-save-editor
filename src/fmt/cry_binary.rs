//! CryEngine's binary XML, the inside of the saves of Prey (2017) and the Sniper Ghost Warrior
//! games. The `prey` and `kcd` layers unpack the file and leave its 64-byte trailer at the end,
//! because the sizes needed to read the rest are there: `0XBP` or `1XBP`, an MD5, then eleven
//! u32: tag names and their bytes, attribute names and their bytes, texts and their bytes,
//! attribute sets and their bytes, the bytes of the nodes, how many there are, zero.
//!
//! The nodes come first, children before their parents and the root last. A node is a u16 (bits
//! 0-9 the tag, 10-11 the high bits of the attribute set, 12-13 the number of children, 14 the
//! children stand right in front, 15 it has attributes), a longer child count when those bits
//! say 3, the set's low byte (1023 means a u16 with the whole number follows), how many nodes
//! back each block of 64 children ends, and the attributes one after another. A set lists the
//! names and types of a node's attributes. After the nodes come the three tables of texts
//! (offsets, then texts ending in zero), then the sets: their lengths, their offsets, and
//! u16 entries with the type in the low 6 bits and the name above.
//!
//! The Sniper Ghost Warrior games from the third on write a longer child count as a plain u16.
//! Distances count nodes, so a node may change its size without touching any other.

use super::bytes::size16_at;
use super::spans::u32_at;
use crate::tree::{round_f32, Backend, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::Arc;

pub const PREY: &str = "Prey save";
pub const SGW2: &str = "Sniper Ghost Warrior 2 save";
pub const SGW3: &str = "Sniper Ghost Warrior 3 progress";
pub const CONTRACTS: &str = "Sniper Ghost Warrior Contracts progress";
pub const CONTRACTS2: &str = "Sniper Ghost Warrior Contracts 2 progress";
pub const MISSION: &str = "Sniper Ghost Warrior Contracts mission";

pub const APORIA: &str = "Aporia save";

pub const TRAILER: usize = 64;
pub const BROKEN: &str = "the sizes in the last 64 bytes no longer fit the data";
/// The set number that says the real one follows as a u16.
const FAR_SET: usize = 1023;
/// The first type of a run that stands for the numbers 0 to 10 without any bytes.
const ZERO: u8 = 19;
const NONE: u32 = u32::MAX;
const LONGEST: usize = 256;

/// Does the trailer begin as it should? Mooncrash and later versions of Prey write 1, not 0.
pub fn marked(trailer: &[u8]) -> bool {
    trailer.starts_with(b"0XBP") || trailer.starts_with(b"1XBP")
}

/// The counts and sizes in the trailer, when they describe exactly `len` unpacked bytes.
fn counts(trailer: &[u8], len: usize) -> Option<[usize; 11]> {
    if trailer.len() != TRAILER || !marked(trailer) {
        return None;
    }
    let n: [usize; 11] = std::array::from_fn(|i| u32_at(trailer, 20 + 4 * i).map_or(0, |n| n as usize));
    let big = n.map(|n| n as u64);
    let sum = [4, 1, 4, 1, 4, 1, 3, 1, 1].iter().zip(big).map(|(each, n)| each * n).sum::<u64>();
    (sum == len as u64 && n[9] > 0 && big[8] >= 2 * big[9] && n[6] <= 1 << 16).then_some(n)
}

/// Does this trailer belong to `body`, unpacked data this module can read?
pub fn fits(trailer: &[u8], body: &[u8]) -> bool {
    counts(trailer, body.len()).is_some()
}

/// The unpacked data and the trailer behind it.
pub fn split(d: &[u8]) -> Option<(&[u8], &[u8])> {
    let (body, trailer) = d.split_at_checked(d.len().checked_sub(TRAILER)?)?;
    fits(trailer, body).then_some((body, trailer))
}

/// The bytes a value of this type takes (a raw block has its length in front).
fn size(kind: u8, d: &[u8], at: usize) -> Option<usize> {
    Some(match kind {
        0 | 7 | 8 => 2,
        1 | 2 => 4,
        3 => 12,
        4 => 16,
        5 => 8,
        6 => (u32_at(d, at)? as usize).checked_add(4)?,
        9..=11 | 14 | 18 => 1,
        12 => 9,
        13 | 17 => 5,
        15 => 13,
        16 => 9,
        _ => 0,
    })
}

#[derive(Clone, Copy, Debug)]
struct Node {
    /// Where the node starts, where the distances to its children start, and where its attributes do.
    at: usize,
    far: usize,
    values: usize,
    end: usize,
    tag: u16,
    set: u32,
    children: u32,
    /// The one distance of a short node, kept with its child count (0 when there is none).
    near: u8,
}

#[derive(Debug)]
struct Doc {
    data: Vec<u8>,
    n: [usize; 11],
    tags: Vec<Range<usize>>,
    names: Vec<Range<usize>>,
    texts: Vec<Range<usize>>,
    /// (name, type) of each attribute.
    sets: Vec<Vec<(u16, u8)>>,
    nodes: Vec<Node>,
}

/// A number whose first two bits say how long it is.
fn number(d: &[u8], at: &mut usize) -> Option<usize> {
    let b = *d.get(*at)? as usize;
    *at += 1;
    Some(match b >> 6 {
        0 | 1 => b,
        2 => {
            *at += 1;
            (b & 63) << 8 | *d.get(*at - 1)? as usize
        }
        _ => {
            *at += 2;
            (b & 63) << 16 | size16_at(d, *at - 2)?
        }
    })
}

fn texts(d: &[u8], at: &mut usize, count: usize, bytes: usize) -> Option<Vec<Range<usize>>> {
    let start = *at + 4 * count;
    let blob = d.get(start..start + bytes)?;
    // The texts follow one another, so together they are no longer than this.
    let mut left = bytes;
    let all = (0..count).map(|i| {
        let from = u32_at(d, *at + 4 * i)? as usize;
        let rest = blob.get(from..)?;
        let len = memchr::memchr(0, &rest[..left.min(rest.len())])?;
        left -= len + 1;
        Some(start + from..start + from + len)
    });
    let all = all.collect::<Option<Vec<_>>>()?;
    *at = start + bytes;
    Some(all)
}

impl Doc {
    fn read(d: &[u8]) -> Option<Doc> {
        let (body, trailer) = split(d)?;
        let n = counts(trailer, body.len())?;
        let mut at = n[8];
        let tags = texts(body, &mut at, n[0], n[1])?;
        let names = texts(body, &mut at, n[2], n[3])?;
        let texts = texts(body, &mut at, n[4], n[5])?;
        let entries = at + 3 * n[6];
        let set = |i: usize| {
            let from = size16_at(body, at + n[6] + 2 * i)?;
            let entry = |k| size16_at(body, entries + from + 2 * k).filter(|e| e >> 6 < names.len()).map(|e| ((e >> 6) as u16, (e & 63) as u8));
            (0..body[at + i] as usize).map(entry).collect::<Option<Vec<_>>>()
        };
        let sets = (0..n[6]).map(set).collect::<Option<Vec<_>>>()?;
        let nodes = nodes(&body[..n[8]], n[9], tags.len(), &sets, false).or_else(|| nodes(&body[..n[8]], n[9], tags.len(), &sets, true))?;
        Some(Doc { data: d.to_vec(), n, tags, names, texts, sets, nodes })
    }

    /// A name or text. Much longer ones are never a name.
    fn text(&self, r: &Range<usize>) -> &str {
        std::str::from_utf8(&self.data[r.clone()]).ok().filter(|t| t.len() <= LONGEST).unwrap_or("")
    }

    fn tag(&self, i: usize) -> &str {
        self.text(&self.tags[self.nodes[i].tag as usize])
    }

    fn root(&self) -> usize {
        self.nodes.len() - 1
    }

    fn children(&self, i: usize) -> Vec<usize> {
        let node = &self.nodes[i];
        let (mut left, mut at) = (node.children as usize, node.far);
        let mut out = Vec::with_capacity(left);
        while left > 0 {
            let block = left.min(64);
            // `nodes` has made sure that every block is inside the list.
            let back = match node.near {
                0 => number(&self.data, &mut at).unwrap_or(0),
                n => n as usize - 1,
            };
            let last = i - 1 - back;
            out.extend(last + 1 - block..=last);
            left -= block;
        }
        out
    }

    fn child(&self, i: usize, tag: &str) -> Option<usize> {
        self.children(i).into_iter().find(|&c| self.tag(c) == tag)
    }

    /// The node at the end of this path of tags.
    fn path(&self, from: usize, tags: &str) -> Option<usize> {
        tags.split('/').try_fold(from, |at, tag| self.child(at, tag))
    }

    /// The attributes of a node: name, type and where the value is.
    fn values(&self, i: usize) -> Vec<(u16, u8, Range<usize>)> {
        let node = &self.nodes[i];
        let Some(set) = self.sets.get(node.set as usize) else { return vec![] };
        let mut at = node.values;
        let one = |&(name, kind): &(u16, u8)| {
            let from = at;
            at += size(kind, &self.data, at).unwrap_or(0);
            (name, kind, from..at)
        };
        set.iter().map(one).collect()
    }

    fn value(&self, i: usize, name: &str) -> Option<(u8, Range<usize>)> {
        self.values(i).into_iter().find(|(n, ..)| self.text(&self.names[*n as usize]) == name).map(|(_, kind, at)| (kind, at))
    }

    fn word(&self, i: usize, name: &str) -> Option<&str> {
        let (kind, at) = self.value(i, name)?;
        (kind == 0).then(|| size16_at(&self.data, at.start).and_then(|t| self.texts.get(t))).flatten().map(|r| self.text(r))
    }

    /// A number, whatever type the game packed it as. One that is left out is 0.
    fn number(&self, i: usize, name: &str) -> f64 {
        self.value(i, name).and_then(|(kind, at)| to_number(kind, &self.data[at])).unwrap_or(0.0)
    }

    fn name_id(&self, name: &str) -> Option<u16> {
        self.names.iter().position(|r| self.text(r) == name).map(|n| n as u16)
    }

    fn changed(&self, changes: &BTreeMap<u32, Vec<(u16, f64)>>) -> Result<Vec<u8>, String> {
        const BIG: &str = "the save has no room for this change";
        let body = self.data.len() - TRAILER;
        let mut known: HashMap<Vec<(u16, u8)>, usize> = Default::default();
        for (i, s) in self.sets.iter().enumerate() {
            known.entry(s.clone()).or_insert(i);
        }
        let mut added: Vec<Vec<(u16, u8)>> = vec![];
        let mut out = Vec::with_capacity(self.data.len() + 256);
        let mut copied = 0;
        for (&i, new) in changes {
            let node = &self.nodes[i as usize];
            let mut values: Vec<(u16, u8, Vec<u8>)> = self.values(i as usize).into_iter().map(|(n, k, r)| (n, k, self.data[r].to_vec())).collect();
            for &(name, v) in new {
                let (kind, bytes) = packed(v);
                match values.iter_mut().find(|(n, ..)| *n == name) {
                    Some(old) => (old.1, old.2) = (kind, bytes),
                    None => values.push((name, kind, bytes)),
                }
            }
            let kinds: Vec<(u16, u8)> = values.iter().map(|(n, k, _)| (*n, *k)).collect();
            let set = *known.entry(kinds.clone()).or_insert_with(|| {
                added.push(kinds);
                self.sets.len() + added.len() - 1
            });
            out.extend(&self.data[copied..node.at]);
            let head = size16_at(&self.data, node.at).ok_or(BIG)? as u16 & 0x73FF;
            let short = set.min(FAR_SET);
            out.extend((head | 0x8000 | (short as u16 >> 8) << 10).to_le_bytes());
            let set_bytes = match node.set {
                NONE => 0,
                s if (s as usize) < FAR_SET => 1,
                _ => 3,
            };
            out.extend(&self.data[node.at + 2..node.far - set_bytes]);
            out.push(short as u8);
            if short == FAR_SET {
                out.extend(u16::try_from(set).map_err(|_| BIG)?.to_le_bytes());
            }
            out.extend(&self.data[node.far..node.values]);
            out.extend(values.iter().flat_map(|(.., b)| b));
            copied = node.end;
        }
        out.extend(&self.data[copied..self.n[8]]);
        let nodes_size = out.len();
        // The sets: lengths, offsets, entries.
        let (lens, offsets) = (body - self.n[7] - 3 * self.n[6], body - self.n[7] - 2 * self.n[6]);
        let entries = body - self.n[7];
        out.extend(&self.data[self.n[8]..offsets]);
        debug_assert!(lens <= offsets);
        for s in &added {
            out.push(u8::try_from(s.len()).map_err(|_| BIG)?);
        }
        out.extend(&self.data[offsets..entries]);
        let mut end = self.n[7];
        for s in &added {
            out.extend(u16::try_from(end).map_err(|_| BIG)?.to_le_bytes());
            end += 2 * s.len();
        }
        out.extend(&self.data[entries..body]);
        out.extend(added.iter().flatten().flat_map(|&(name, kind)| (name << 6 | kind as u16).to_le_bytes()));
        let mut trailer = self.data[body..].to_vec();
        for (field, n) in [(6, self.sets.len() + added.len()), (7, end), (8, nodes_size)] {
            trailer[20 + 4 * field..24 + 4 * field].copy_from_slice(&(n as u32).to_le_bytes());
        }
        out.extend(trailer);
        Ok(out)
    }
}

/// Reads the nodes, and makes sure that each but the root is the child of exactly one other.
fn nodes(d: &[u8], count: usize, tags: usize, sets: &[Vec<(u16, u8)>], plain: bool) -> Option<Vec<Node>> {
    let mut out: Vec<Node> = Vec::with_capacity(count);
    let mut taken = vec![false; count];
    let mut at = 0;
    while at < d.len() {
        let i = out.len();
        let start = at;
        let head = size16_at(d, at)?;
        at += 2;
        let right_before = head >> 14 & 1 == 1;
        let mut children = head >> 12 & 3;
        let mut near = u8::from(right_before);
        if children == 3 {
            let b = *d.get(at)?;
            if plain {
                children = size16_at(d, at)?;
                at += 2;
            } else if !right_before && b >> 6 == 1 {
                // A few children and a short distance in one byte.
                children = (b & 7) as usize + 2;
                near = (b >> 3 & 7) + 2;
                at += 1;
            } else {
                children = number(d, &mut at)?;
            }
        }
        let mut set = NONE;
        if head >> 15 == 1 {
            let mut s = *d.get(at)? as usize | (head >> 10 & 3) << 8;
            at += 1;
            if s == FAR_SET {
                s = size16_at(d, at).filter(|s| *s >= FAR_SET)?;
                at += 2;
            }
            set = s as u32;
        }
        let far = at;
        let mut left = children;
        while left > 0 {
            let block = left.min(64);
            let back = if near > 0 { near as usize - 1 } else { number(d, &mut at)? };
            let last = i.checked_sub(back + 1)?;
            for c in (last + 1).checked_sub(block)?..=last {
                if std::mem::replace(taken.get_mut(c)?, true) {
                    return None;
                }
            }
            left -= block;
        }
        let values = at;
        if set != NONE {
            for &(_, kind) in sets.get(set as usize)? {
                at = at.checked_add(size(kind, d, at)?)?;
            }
        }
        let tag = head & 1023;
        if at > d.len() || tag >= tags || i >= count {
            return None;
        }
        out.push(Node { at: start, far, values, end: at, tag: tag as u16, set, children: children as u32, near });
    }
    (out.len() == count && taken.iter().filter(|t| !**t).count() == 1 && !taken[count - 1]).then_some(out)
}

fn to_number(kind: u8, b: &[u8]) -> Option<f64> {
    let short = || size16_at(b, 0).map(|n| n as f64);
    Some(match kind {
        1 => i32::from_le_bytes(b.try_into().ok()?).into(),
        2 => {
            let f = f32::from_le_bytes(b.try_into().ok()?);
            round_f32(f64::from(f).into()).as_f64().filter(|f| f.is_finite())?
        }
        7 => short()?,
        8 => -short()?,
        9 => b[0].into(),
        10 => -f64::from(b[0]),
        11 => f64::from(b[0] as i8) / 10.0,
        ZERO..=29 => (kind - ZERO).into(),
        30 => 255.0,
        _ => return None,
    })
}

/// The type and the bytes the game itself uses for a number: the shortest that holds it.
fn packed(v: f64) -> (u8, Vec<u8>) {
    if v.fract() != 0.0 || v.abs() > i32::MAX.into() {
        return (2, (v as f32).to_le_bytes().to_vec());
    }
    let short = v.abs() as u16;
    match v as i32 {
        n @ 0..=10 => (ZERO + n as u8, vec![]),
        255 => (30, vec![]),
        11..=254 => (9, vec![short as u8]),
        -255..=-1 => (10, vec![short as u8]),
        256..=65_535 => (7, short.to_le_bytes().to_vec()),
        -65_535..=-256 => (8, short.to_le_bytes().to_vec()),
        n => (1, n.to_le_bytes().to_vec()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Tick,
    Whole,
    Real,
    /// A number with two decimals, kept as whole hundredths.
    Hundredths,
}

#[derive(Clone, Debug)]
struct Leaf {
    node: u32,
    name: u16,
    kind: Kind,
    least: f64,
    most: f64,
    /// How many of the save's units make one of the game's.
    unit: f64,
}

#[derive(Clone, Debug)]
struct Editor {
    doc: Arc<Doc>,
    leaves: Vec<Leaf>,
}

impl Backend for Editor {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut todo: BTreeMap<u32, Vec<(u16, f64)>> = BTreeMap::new();
        for (i, v) in changes {
            let leaf = &self.leaves[*i];
            let v = v.as_bool().map(|b| f64::from(u8::from(b))).or(v.as_f64()).ok_or(problem!(Number))?;
            let v = if leaf.unit > 1.0 { (v * leaf.unit).round() } else { v };
            todo.entry(leaf.node).or_default().push((leaf.name, v));
        }
        self.doc.changed(&todo)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        let Leaf { kind, unit, .. } = self.leaves[leaf];
        match (kind, v.as_f64()) {
            (Kind::Real, Some(n)) if unit > 1.0 => plain((n * unit).round() / unit),
            (Kind::Real, _) => round_f32(v).as_f64().map_or(Value::Null, plain),
            _ => v,
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Leaf { kind, least, most, .. } = self.leaves[leaf];
        match kind {
            Kind::Tick if v.is_boolean() => Ok(()),
            Kind::Tick => Err(problem!(OnOff).into()),
            Kind::Whole if v.as_i64().is_some_and(|n| (least as i64..=most as i64).contains(&n)) => Ok(()),
            Kind::Whole => Err(format!("this must be a whole number from {least} to {most}")),
            Kind::Real if v.as_f64().is_some_and(|n| (least..=most).contains(&n)) => Ok(()),
            _ => Err(format!("this must be a number from {least} to {most}")),
        }
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// A number without a needless `.0`.
fn plain(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        (v as i64).into()
    } else {
        v.into()
    }
}

/// Collects the values a screen edits.
struct Screen {
    doc: Arc<Doc>,
    leaves: Vec<Leaf>,
    editable: Vec<(String, usize)>,
}

impl Screen {
    fn new(doc: Doc) -> Self {
        Screen { doc: Arc::new(doc), leaves: vec![], editable: vec![] }
    }

    /// Adds a value of a node to `row`, which stands at `path`. A value the game left out is 0.
    fn put(&mut self, row: &mut Map<String, Value>, path: &str, label: &str, (node, name): (usize, &str), kind: Kind, most: f64) {
        let Some(id) = self.doc.name_id(name) else { return };
        if self.doc.value(node, name).is_some_and(|(kind, at)| to_number(kind, &self.doc.data[at]).is_none()) {
            return;
        }
        let unit = if kind == Kind::Hundredths { 100.0 } else { 1.0 };
        let now = self.doc.number(node, name) / unit;
        let v = match kind {
            Kind::Tick => json!(now != 0.0),
            Kind::Whole if now.fract() != 0.0 => return,
            _ => plain(now),
        };
        if now < 0.0 {
            return;
        }
        self.editable.push((format!("{path}/{label}"), self.leaves.len()));
        // A pile the player has can shrink to one, but an empty one would be no pile.
        let least = f64::from(u8::from(name == "m_count"));
        self.leaves.push(Leaf { node: node as u32, name: id, kind: if unit > 1.0 { Kind::Real } else { kind }, least: (least / unit).min(now), most: most.max(now), unit });
        row.insert(label.into(), v);
    }

    fn finish(self, view: Value, kind: &str) -> TreeDoc {
        let editable: HashMap<String, usize> = self.editable.into_iter().collect();
        TreeDoc::new(view, editable, kind, Box::new(Editor { doc: self.doc, leaves: self.leaves })).with_note(crate::i18n::tx("Close the game first."))
    }
}

pub fn looks(d: &[u8]) -> bool {
    split(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let doc = Doc::read(d).ok_or(problem!(Damaged, "the save could not be read"))?;
    let screen = Screen::new(doc);
    let root = screen.doc.root();
    let find = |path| screen.doc.path(root, path);
    if let Some(vial) = find("GameTokens/GlobalTokens").and_then(|t| token(&screen.doc, t, VIAL)) {
        aporia(screen, vial)
    } else if let Some(global) = find("GlobalData/Weapons") {
        progress(screen, global)
    } else if let Some(ammo) = find("SlimSave/Player/Inventory/Ammo") {
        mission(screen, ammo)
    } else if let Some(entities) = find("GameState/ExtraEntityData") {
        entity_save(screen, entities)
    } else {
        None
    }
    .ok_or_else(|| "nothing here has a screen".into())
}

// ---------------------------------------------------------------- Aporia: Beyond the Valley

/// What is left in the vial, out of 100.
const VIAL: &str = "AporiaVariables.Usables.VialJuiceLevel";
const FLOWERS: &str = "AporiaVariables.TimeSystem.TotalFlowersPickedUp";

fn token(doc: &Doc, tokens: usize, name: &str) -> Option<usize> {
    doc.children(tokens).into_iter().find(|&n| doc.word(n, "name") == Some(name))
}

/// The game keeps everything of its own among the named values of the engine.
fn aporia(mut s: Screen, vial: usize) -> Option<TreeDoc> {
    let mut me = Map::new();
    s.put(&mut me, "/Player", "Energy", (vial, "v"), Kind::Real, 100.0);
    let flowers = s.doc.path(s.doc.root(), "GameTokens/GlobalTokens").and_then(|t| token(&s.doc, t, FLOWERS));
    if let Some(n) = flowers {
        me.insert("Flowers".into(), plain(s.doc.number(n, "v")));
    }
    me.contains_key("Energy").then(|| s.finish(json!({"Player": me}), APORIA))
}

/// A code of the game with its words set apart. Short forms such as EMP keep their capitals.
fn words(code: &str) -> String {
    let c: Vec<char> = code.chars().collect();
    let mut out: Vec<String> = vec![String::new()];
    for i in 0..c.len() {
        let after_small = i > 0 && c[i].is_uppercase() && !c[i - 1].is_uppercase();
        let ends_short = i > 0 && c[i].is_uppercase() && c.get(i + 1).is_some_and(|n| n.is_lowercase());
        if c[i] == '_' || after_small || ends_short {
            out.push(String::new());
        }
        if c[i] != '_' {
            out.last_mut().unwrap().push(c[i]);
        }
    }
    out.retain(|w| !w.is_empty());
    for (i, w) in out.iter_mut().enumerate() {
        if i > 0 && w.chars().filter(|c| c.is_uppercase()).count() == 1 && w.chars().nth(1).is_some_and(char::is_lowercase) {
            *w = w.to_lowercase();
        } else if i == 0 {
            *w = w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect();
        }
    }
    out.join(" ")
}

/// A skill's name. The later games put the group it belongs to in front.
fn skill(code: &str) -> String {
    match SKILLS.iter().find(|(c, _)| *c == code) {
        Some((_, name)) => (*name).to_owned(),
        None => match code.split_once('_') {
            Some((group, name)) => {
                let (group, name) = (words(group), words(name));
                let (first, rest) = name.split_once(' ').unwrap_or((&name, ""));
                let first = if first.chars().nth(1).is_some_and(char::is_lowercase) { first.to_lowercase() } else { first.to_owned() };
                format!("{group}: {first} {rest}").trim_end().to_owned()
            }
            None => words(code),
        },
    }
}

/// The name for a code: from the list, or the code's own words.
fn called(names: &[(&str, &str)], code: &str) -> String {
    names.iter().find(|(c, _)| *c == code).map_or_else(|| words(code), |(_, n)| (*n).to_owned())
}

fn rows_sorted(mut rows: Vec<(String, usize)>) -> Vec<(String, usize)> {
    rows.sort();
    // Two of the same kind are told apart by a number.
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (name, _) in &mut rows {
        let n = seen.entry(name.clone()).or_default();
        *n += 1;
        if *n > 1 {
            *name = format!("{name} ({n})");
        }
    }
    rows
}

// ------------------------------------------------------------- Sniper Ghost Warrior 3 and later

const MOST_MONEY: f64 = 9_999_999.0;
const MOST_PARTS: f64 = 999_999.0;
/// The most of one item the stash of the third game holds.
const MOST_STASH: f64 = 999.0;
const MOST_POINTS: f64 = 999.0;

const RESOURCES: [(&str, &str, f64); 10] = [
    ("Money", "Money", MOST_MONEY),
    ("Money", "tradingGoods", MOST_MONEY),
    ("Contract tokens", "ContractTokens", MOST_POINTS),
    ("Intel tokens", "IntelTokens", MOST_POINTS),
    ("Challenge tokens", "ChallengeTokens", MOST_POINTS),
    ("Bullet heads", "bulletHeads", MOST_PARTS),
    ("Mechanical parts", "mechanicalParts", MOST_PARTS),
    ("Electronic parts", "electronicParts", MOST_PARTS),
    ("Chemicals", "chemicals", MOST_PARTS),
    ("Plants", "food", MOST_PARTS),
];

/// Ammunition, gadgets and medicine of the third game, which the stash holds in numbers.
const STASH: [(&str, &str); 46] = [
    ("AdrenalineInjector", "Adrenaline injector"),
    ("AntiPersonelMine", "Anti-personnel mine"),
    ("ArrowBulletBarbedHead", "Barbed arrow"),
    ("ArrowBulletFlatHead", "Flat-head arrow"),
    ("AssaultRifleBullet556", "Assault rifle ammo, 5.56"),
    ("AssaultRifleBullet762", "Assault rifle ammo, 7.62"),
    ("C4", "C4"),
    ("DarpaSniperBullet338", "DARPA sniper ammo, .338"),
    ("DarpaSniperBullet50cal", "DARPA sniper ammo, .50"),
    ("DarpaSniperBullet762", "DARPA sniper ammo, 7.62"),
    ("DecoyTrap", "Decoy"),
    ("EMPGrenades", "EMP grenade"),
    ("EMPSniperBullet338", "EMP sniper ammo, .338"),
    ("EMPSniperBullet50cal", "EMP sniper ammo, .50"),
    ("EMPSniperBullet762", "EMP sniper ammo, 7.62"),
    ("ExplosiveSniperBullet338", "Explosive sniper ammo, .338"),
    ("ExplosiveSniperBullet50cal", "Explosive sniper ammo, .50"),
    ("ExplosiveSniperBullet762", "Explosive sniper ammo, 7.62"),
    ("FlashBangGrenades", "Flashbang"),
    ("FragGrenades", "Frag grenade"),
    ("GasGrenades", "Gas grenade"),
    ("GasMine", "Gas mine"),
    ("LuringSniperBullet338", "Luring sniper ammo, .338"),
    ("LuringSniperBullet50cal", "Luring sniper ammo, .50"),
    ("LuringSniperBullet762", "Luring sniper ammo, 7.62"),
    ("MedKit", "Medkit"),
    ("PiercingSniperBullet338", "Armor-piercing sniper ammo, .338"),
    ("PiercingSniperBullet50cal", "Armor-piercing sniper ammo, .50"),
    ("PiercingSniperBullet762", "Armor-piercing sniper ammo, 7.62"),
    ("PistolBullet44", "Pistol ammo, .44"),
    ("PistolBullet45", "Pistol ammo, .45"),
    ("PistolBullet9mm", "Pistol ammo, 9 mm"),
    ("RecoveryPill", "Recovery pill"),
    ("RegularSniperBullet338", "Sniper ammo, .338"),
    ("RegularSniperBullet50cal", "Sniper ammo, .50"),
    ("RegularSniperBullet762", "Sniper ammo, 7.62"),
    ("ShotgunBulletBuck", "Shotgun buckshot"),
    ("ShotgunBulletSlug", "Shotgun slug"),
    ("SmokeGrenades", "Smoke grenade"),
    ("TMRP6", "TMRP-6 mine"),
    ("TaggingSniperBullet338", "Tagging sniper ammo, .338"),
    ("TaggingSniperBullet50cal", "Tagging sniper ammo, .50"),
    ("TaggingSniperBullet762", "Tagging sniper ammo, 7.62"),
    ("ThrowingKnife", "Throwing knife"),
    ("WarningDevice", "Warning device"),
    ("silencer_repair_kit", "Suppressor repair kit"),
];

const PATHS: [(&str, &str); 3] = [("SniperPath", "Sniper"), ("GhostPath", "Ghost"), ("WarriorPath", "Warrior")];

/// Names of skills whose code is misspelt or unclear.
const SKILLS: [(&str, &str); 9] = [
    ("QiuckerBoltAction", "Quicker bolt action"),
    ("LootAfterSteathkill", "Loot after stealth kill"),
    ("VisibleCCTVSightCone", "Visible CCTV sight cone"),
    ("ExtraLifeChunkI", "Extra life chunk I"),
    ("ExtraLifeChunkII", "Extra life chunk II"),
    ("NewGadgetSlotsI", "New gadget slots I"),
    ("NewGadgetSlotsII", "New gadget slots II"),
    ("Awareness_SeeAndAnalizeClues", "Awareness: see and analyze clues"),
    ("Gadgets_TMRPMine_WorkOnHumans", "Gadgets: TMRP-6 mine works on people"),
];

/// The save that holds what the player owns across missions.
fn progress(mut s: Screen, weapons: usize) -> Option<TreeDoc> {
    let doc = s.doc.clone();
    let global = doc.path(doc.root(), "GlobalData")?;
    // The second Contracts game counts what is left apart from what was ever earned.
    let second = doc.child(weapons, "AvailableResources");
    let resources = second.or_else(|| doc.child(weapons, "Resources"))?;
    let third = doc.value(resources, "tradingGoods").is_some();
    let mut money = Map::new();
    for (label, name, most) in RESOURCES {
        if doc.value(resources, name).is_some() {
            s.put(&mut money, "/Resources", label, (resources, name), Kind::Real, most);
        }
    }
    if money.is_empty() {
        return None;
    }
    let mut view = json!({"Resources": money});
    let skills = doc.child(global, "Skills").map(|n| doc.children(n)).unwrap_or_default();
    let (paths, skills): (Vec<usize>, Vec<usize>) = skills.into_iter().partition(|&n| PATHS.iter().any(|(p, _)| *p == doc.tag(n)));
    let named = skills.into_iter().filter(|&n| !doc.tag(n).contains("_temp")).map(|n| (skill(doc.tag(n)), n)).collect();
    let mut rows = vec![];
    for (name, node) in rows_sorted(named) {
        let at = format!("/Skills/{}", rows.len());
        let mut row = Map::from_iter([("Skill".to_owned(), Value::from(name))]);
        let marks: &[(&str, &str)] = if third { &[("Unlocked", "unlocked")] } else { &[("Unlocked", "isUnlocked"), ("Bought", "isPurchased"), ("Switched on", "isActive")] };
        for (label, attr) in marks {
            s.put(&mut row, &at, label, (node, attr), Kind::Tick, 1.0);
        }
        rows.push(Value::from(row));
    }
    view["Skills"] = rows.into();
    if third {
        let mut rows = vec![];
        for (code, name) in PATHS {
            let Some(node) = paths.iter().copied().find(|&n| doc.tag(n) == code) else { continue };
            let mut row = Map::from_iter([("Path".to_owned(), Value::from(name)), ("Tier".to_owned(), plain(doc.number(node, "currentTier")))]);
            s.put(&mut row, &format!("/Paths/{}", rows.len()), "Skill points", (node, "availableTokens"), Kind::Whole, MOST_POINTS);
            rows.push(Value::from(row));
        }
        view["Paths"] = rows.into();
        let stock = doc.child(weapons, "Descriptors").map(|n| doc.children(n)).unwrap_or_default();
        let item = |&n: &usize| STASH.iter().find(|(c, _)| Some(*c) == doc.word(n, "name")).map(|(_, name)| ((*name).to_owned(), n));
        let mut rows = vec![];
        for (name, node) in rows_sorted(stock.iter().filter_map(item).collect()) {
            let mut row = Map::from_iter([("Item".to_owned(), Value::from(name)), ("Carried".to_owned(), plain(doc.number(node, "back_pack_count")))]);
            s.put(&mut row, &format!("/Stash/{}", rows.len()), "In the stash", (node, "stash_count"), Kind::Whole, MOST_STASH);
            rows.push(Value::from(row));
        }
        view["Stash"] = rows.into();
    }
    let kind = if third { SGW3 } else if second.is_some() { CONTRACTS2 } else { CONTRACTS };
    Some(s.finish(view, kind))
}

const CONTRACT_AMMO: [(&str, &str); 40] = [
    ("AntiPersonelMine_Charge", "Anti-personnel mine"),
    ("Assault_Rifle_Bullet", "Assault rifle ammo"),
    ("Assault_Rifle_Bullet_H", "Heavy assault rifle ammo"),
    ("Darpa_Sniper_Bullet", "DARPA sniper ammo"),
    ("DecoyTrap_Charge", "Decoy"),
    ("EMPGrenade_Charge", "EMP grenade"),
    ("EMP_Sniper_Bullet", "EMP sniper ammo"),
    ("Explosive_Sniper_Bullet", "Explosive sniper ammo"),
    ("Flashbang_Charge", "Flashbang"),
    ("FragGrenade_Charge", "Frag grenade"),
    ("FragTurret_Charge", "Turret explosive"),
    ("GasGrenade_Charge", "Gas grenade"),
    ("GasMine_Charge", "Gas mine"),
    ("Haevy_Sniper_Bullet", "Heavy sniper ammo"),
    ("heavy_sniper_bullet", "Heavy sniper ammo"),
    ("Heavy_Pistol_Bullet", "Heavy pistol ammo"),
    ("Pistol_Bullet_Heavy", "Heavy pistol ammo"),
    ("Pistol_Bullet_Light", "Light pistol ammo"),
    ("Pistol_Bullet", "Pistol ammo"),
    ("Luring_Pistol_Bullet", "Luring pistol ammo"),
    ("Luring_Sniper_Bullet", "Luring sniper ammo"),
    ("Piercing_Sniper_Bullet", "Armor-piercing sniper ammo"),
    ("Regular_Sniper_Bullet", "Sniper ammo"),
    ("regular_sniper_bullet", "Sniper ammo"),
    ("light_sniper_bullet", "Light sniper ammo"),
    ("RST_Bullet", "Turret ammo"),
    ("ShotgunBulletBuck", "Shotgun buckshot"),
    ("ShotgunBulletSlug", "Shotgun slug"),
    ("SmokeGrenade_Charge", "Smoke grenade"),
    ("TMRP6_Charge", "TMRP-6 mine"),
    ("Tagging_Sniper_Bullet", "Tagging sniper ammo"),
    ("ThrowingKnife_Charge", "Throwing knife"),
    ("WarningDevice_Charge", "Warning device"),
    ("c4explosive", "C4"),
    ("Rambow_arrow", "Arrow"),
    ("Rambow_arrow_explo", "Explosive arrow"),
    ("Rambow_arrow_gas", "Gas arrow"),
    ("shunter_rd_cbow_norm_bolt", "Crossbow bolt"),
    ("shunter_rd_cbow_explosive_bolt", "Explosive crossbow bolt"),
    ("shunter_rd_cbow_gas_bolt", "Gas crossbow bolt"),
];

/// What the player carries, for each kind the game gives a most for.
fn carried(s: &mut Screen, ammo: usize, names: &[(&str, &str)]) -> Vec<Value> {
    let doc = s.doc.clone();
    let all = doc.children(ammo).into_iter().filter(|&n| doc.number(n, "Capacity") >= 1.0);
    let named = all.filter_map(|n| Some((called(names, doc.word(n, "AmmoName")?), n))).collect();
    let mut rows = vec![];
    for (name, node) in rows_sorted(named) {
        let most = doc.number(node, "Capacity");
        let mut row = Map::from_iter([("Ammo".to_owned(), Value::from(name)), ("Most".to_owned(), plain(most))]);
        s.put(&mut row, &format!("/Ammo/{}", rows.len()), "Carried", (node, "Bullets"), Kind::Whole, most);
        rows.push(Value::from(row));
    }
    rows
}

fn mission(mut s: Screen, ammo: usize) -> Option<TreeDoc> {
    let rows = carried(&mut s, ammo, &CONTRACT_AMMO);
    (!rows.is_empty()).then(|| s.finish(json!({"Ammo": rows}), MISSION))
}

// ------------------------------------------------------- Sniper Ghost Warrior 2 and Prey (2017)

const SGW2_AMMO: [(&str, &str); 9] = [
    ("bullet", "Assault rifle ammo"),
    ("bullet_50", "Sniper ammo, .50"),
    ("bullet_50AE", "Pistol ammo, .50"),
    ("bullet_7_62", "Sniper ammo, 7.62"),
    ("bullet_7_62_m24", "Sniper ammo, 7.62 (M24)"),
    ("c4explosive", "C4"),
    ("claymoreexplosive", "Claymore"),
    ("explosivegrenade", "Grenade"),
    ("medikit", "Medkit"),
];

fn entity_save(s: Screen, entities: usize) -> Option<TreeDoc> {
    let doc = s.doc.clone();
    for e in doc.children(entities) {
        let Some(proxies) = doc.child(e, "EntityProxies") else { continue };
        // The older game keeps the object right here, the newer one in one of the proxies.
        let objects = doc.children(proxies).into_iter().flat_map(|p| if doc.tag(p) == "GameObject" { Some(p) } else { doc.child(p, "GameObject") });
        for object in objects.collect::<Vec<_>>() {
            let parts: Vec<usize> = doc.children(object).into_iter().filter(|&p| doc.tag(p) == "Extension").collect();
            if let Some(player) = parts.iter().copied().find(|&p| doc.word(p, "name") == Some("ArkPlayer")) {
                return prey(s, entities, e, player, &parts);
            }
            let body = parts.iter().find_map(|&p| doc.child(p, "CActor"));
            let ammo = parts.iter().find_map(|&p| doc.path(p, "InventoryItems/Ammo")).filter(|&a| doc.number(a, "AmmoAmount") > 0.0);
            if let (Some(body), Some(ammo)) = (body, ammo) {
                return sgw2(s, body, ammo);
            }
        }
    }
    None
}

fn sgw2(mut s: Screen, body: usize, ammo: usize) -> Option<TreeDoc> {
    let mut player = Map::new();
    let most = s.doc.number(body, "maxHealth");
    if most >= 1.0 {
        s.put(&mut player, "/Player", "Health", (body, "health"), Kind::Real, most);
    }
    let rows = carried(&mut s, ammo, &SGW2_AMMO);
    (!rows.is_empty()).then(|| s.finish(json!({"Player": player, "Ammo": rows}), SGW2))
}

/// Things that stack, by the last part of the game's code for them: the name and the most in one stack.
const PREY_STACKS: [(&str, &str, f64); 16] = [
    ("EMPGrenades", "EMP charge", 10.0),
    ("GooGrenades", "GLOO charge", 10.0),
    ("GooGun", "GLOO canister", 9_999.0),
    ("InstaLaser", "Q-Beam cell", 9_999.0),
    ("LureGrenades", "Typhon lure", 10.0),
    ("NullwaveTransmitter", "Nullwave transmitter", 10.0),
    ("PistolBullets", "9 mm ammo", 90.0),
    ("RecyclerGrenades", "Recycler charge", 10.0),
    ("ShotgunShells", "Shotgun shell", 48.0),
    ("StunGunAmmo", "Disruptor battery", 9_999.0),
    ("ToyGunDarts", "Foam dart", 50.0),
    ("MedKit", "Medkit", 100.0),
    ("PsiHypo", "Psi hypo", 100.0),
    ("SpareParts", "Spare parts", 50.0),
    ("SuitPatchKit", "Suit repair kit", 10.0),
    ("Neuromod", "Neuromod", 99.0),
];

const PREY_WEAPONS: [(&str, &str); 7] = [
    ("GooGun", "GLOO Cannon"),
    ("Instalaser", "Q-Beam"),
    ("Pistol", "Silenced Pistol"),
    ("Pistol_Golden", "Golden Pistol"),
    ("Shotgun_Golden", "Golden Shotgun"),
    ("StunGun", "Disruptor Stun Gun"),
    ("ToyGun", "Huntress Boltcaster"),
];

/// The value a stat has now, by its name.
fn stat(doc: &Doc, stats: usize, name: &str) -> Option<f64> {
    let one = doc.children(stats).into_iter().find(|&n| doc.word(n, "statName") == Some(name))?;
    Some(doc.number(doc.child(one, "stat")?, "currentValue")).filter(|n| *n >= 1.0)
}

fn prey(mut s: Screen, entities: usize, own: usize, player: usize, parts: &[usize]) -> Option<TreeDoc> {
    let doc = s.doc.clone();
    let basics = doc.children(doc.path(doc.root(), "GameState/BasicEntityData")?);
    let kinds: HashMap<&str, usize> = basics.into_iter().filter_map(|n| Some((doc.word(n, "UniqueId")?, n))).collect();
    let id = doc.number(*kinds.get(doc.word(own, "UniqueId")?)?, "id");

    let stats = doc.child(player, "ArkStatsComponent")?;
    let mut me = Map::new();
    if let Some(health) = parts.iter().copied().find(|&p| doc.word(p, "name") == Some("ArkHealthExtension")) {
        let most = doc.number(health, "maxHealth");
        s.put(&mut me, "/Player", "Health", (health, "health"), Kind::Real, most);
        me.insert("Most health".into(), plain(most));
    }
    if let (Some(psi), Some(most)) = (doc.child(player, "ArkPsiComponent"), stat(&doc, stats, "PsiPointsPool")) {
        s.put(&mut me, "/Player", "Psi points", (psi, "points"), Kind::Real, most);
        me.insert("Most psi points".into(), plain(most));
    }
    if let Some(most) = stat(&doc, stats, "MaxOxygen") {
        s.put(&mut me, "/Player", "Oxygen", (player, "oxygen"), Kind::Real, most);
    }
    // Only Mooncrash has these.
    if doc.value(player, "cryptoCurrency").is_some() {
        s.put(&mut me, "/Player", "Sim points", (player, "cryptoCurrency"), Kind::Whole, MOST_PARTS);
    }

    let (mut items, mut materials, mut weapons) = (vec![], vec![], vec![]);
    for e in doc.children(entities) {
        let Some(code) = doc.word(e, "UniqueId").and_then(|u| kinds.get(u)).and_then(|&n| doc.word(n, "archetype")) else { continue };
        let Some(code) = code.strip_prefix("ArkPickups.") else { continue };
        let last = code.rsplit('.').next().unwrap_or(code);
        let Some(proxies) = doc.child(e, "EntityProxies") else { continue };
        let objects = doc.children(proxies).into_iter().filter_map(|p| doc.child(p, "GameObject"));
        let held = |&p: &usize| doc.tag(p) == "Extension" && doc.number(p, "ownerId") == id && doc.value(p, "m_count").is_some();
        let Some(part) = objects.flat_map(|o| doc.children(o)).find(held) else { continue };
        if code.starts_with("Crafting.Ingredients.") {
            materials.push((words(last), part));
        } else if code.starts_with("Weapons.") {
            weapons.push((called(&PREY_WEAPONS, last), part));
        } else if let Some((_, name, _)) = PREY_STACKS.iter().find(|(c, ..)| *c == last) {
            items.push(((*name).to_owned(), part));
        }
    }
    let mut rows = vec![];
    for (name, node) in rows_sorted(items) {
        let most = PREY_STACKS.iter().find(|(_, n, _)| name.strip_prefix(n).is_some_and(|r| r.is_empty() || r.starts_with(" ("))).map_or(0.0, |(.., most)| *most);
        let mut row = Map::from_iter([("Item".to_owned(), Value::from(name))]);
        s.put(&mut row, &format!("/Items/{}", rows.len()), "Count", (node, "m_count"), Kind::Whole, most);
        rows.push(Value::from(row));
    }
    let mut parts = vec![];
    for (name, node) in rows_sorted(materials) {
        let mut row = Map::from_iter([("Material".to_owned(), Value::from(name))]);
        s.put(&mut row, &format!("/Materials/{}", parts.len()), "Amount", (node, "m_count"), Kind::Hundredths, 99.99);
        parts.push(Value::from(row));
    }
    let mut guns = vec![];
    for (name, node) in rows_sorted(weapons) {
        let at = format!("/Weapons/{}", guns.len());
        let wrench = name.starts_with("Wrench");
        // The engineer in Mooncrash has a wrench with a code of its own.
        let name = name.replace("Wrench engineer character", "Wrench");
        let mut row = Map::from_iter([("Weapon".to_owned(), Value::from(name))]);
        // The wrench has a clip size too, but never holds anything.
        let clip = doc.path(node, "stats/ArkStatsComponent").filter(|_| !wrench).and_then(|n| stat(&doc, n, "WeaponClipSize"));
        if let Some(most) = clip {
            s.put(&mut row, &at, "Loaded", (node, "numAmmoLoaded"), Kind::Whole, most);
        }
        s.put(&mut row, &at, "Condition", (node, "condition"), Kind::Real, 100.0);
        guns.push(Value::from(row));
    }
    Some(s.finish(json!({"Player": me, "Items": rows, "Materials": parts, "Weapons": guns}), PREY))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A node: its tag, how many children it has and how many nodes back they end, its attributes.
    type Plan<'a> = (&'a str, usize, usize, &'a [(&'a str, u8, &'a [u8])]);

    /// Lays out nodes the way the games do. A child count of 3 or more goes in a byte, or in two
    /// when `wide`.
    fn build(plan: &[Plan], texts: &[&str], wide: bool) -> Vec<u8> {
        fn place<T: PartialEq>(all: &mut Vec<T>, one: T) -> usize {
            all.iter().position(|x| *x == one).unwrap_or_else(|| {
                all.push(one);
                all.len() - 1
            })
        }
        let (mut tags, mut names, mut sets) = (vec![], vec![], vec![]);
        let mut d = vec![];
        for (tag, children, back, values) in plan {
            let tag = place(&mut tags, *tag);
            let kinds: Vec<(usize, u8)> = values.iter().map(|(n, k, _)| (place(&mut names, *n), *k)).collect();
            let set = place(&mut sets, kinds);
            let near = usize::from(*children > 0 && *back == 0);
            d.extend(((tag | (*children).min(3) << 12 | near << 14 | 1 << 15) as u16).to_le_bytes());
            if *children > 2 {
                d.push(*children as u8);
                d.extend(wide.then_some(0));
            }
            d.push(set as u8);
            d.extend((*back > 0).then_some(*back as u8));
            d.extend(values.iter().flat_map(|(.., b)| b.iter()));
        }
        let nodes = d.len();
        let mut n = vec![];
        for all in [&tags[..], &names, texts] {
            let mut blob = vec![];
            for t in all {
                d.extend((blob.len() as u32).to_le_bytes());
                blob.extend(t.as_bytes());
                blob.push(0);
            }
            n.extend([all.len(), blob.len()]);
            d.extend(blob);
        }
        d.extend(sets.iter().map(|s| s.len() as u8));
        let mut at = 0;
        for s in &sets {
            d.extend((at as u16).to_le_bytes());
            at += 2 * s.len();
        }
        d.extend(sets.iter().flatten().flat_map(|(n, k)| ((n << 6) as u16 | u16::from(*k)).to_le_bytes()));
        n.extend([sets.len(), at, nodes, plan.len(), 0]);
        d.extend(b"0XBP");
        d.extend([0; 16]);
        d.extend(n.iter().flat_map(|n| (*n as u32).to_le_bytes()));
        d
    }

    fn third_game(wide: bool) -> Vec<u8> {
        let money = 5_500.5f32.to_le_bytes();
        build(
            &[
                ("Descriptor", 0, 0, &[("name", 0, &[0, 0]), ("stash_count", 9, &[40]), ("back_pack_count", 21, &[])]),
                ("Descriptor", 0, 0, &[("name", 0, &[1, 0])]),
                ("Descriptor", 0, 0, &[("name", 0, &[2, 0]), ("stash_count", 20, &[])]),
                ("Resources", 0, 0, &[("tradingGoods", 2, &money), ("bulletHeads", 9, &[78])]),
                ("Descriptors", 3, 1, &[]),
                ("GhostPath", 0, 0, &[("availableTokens", 22, &[])]),
                ("QuietMovement", 0, 0, &[("unlocked", 20, &[])]),
                ("GhostPath_Other", 0, 0, &[]),
                ("Weapons", 2, 3, &[]),
                ("Skills", 3, 1, &[]),
                ("GlobalData", 2, 0, &[]),
                ("SaveGame", 1, 0, &[]),
            ],
            &["GasMine", "C4", "camo_3"],
            wide,
        )
    }

    #[test]
    fn edits_and_adds_values() {
        for wide in [false, true] {
            let d = third_game(wide);
            assert!(looks(&d));
            let mut t = parse(&d).unwrap();
            assert_eq!(t.kind_name, SGW3);
            let expected = json!({
                "Resources": {"Money": 5500.5, "Bullet heads": 78},
                "Skills": [{"Skill": "Ghost path: other", "Unlocked": false}, {"Skill": "Quiet movement", "Unlocked": true}],
                "Paths": [{"Path": "Ghost", "Tier": 0, "Skill points": 3}],
                "Stash": [{"Item": "C4", "Carried": 0, "In the stash": 0}, {"Item": "Gas mine", "Carried": 2, "In the stash": 40}],
            });
            assert_eq!(*t.view, expected);
            assert_eq!(t.to_bytes().unwrap(), d);
            let edits = [
                ("/Resources/Money", json!(1_234_567)),
                ("/Resources/Bullet heads", json!(300)),
                ("/Skills/0/Unlocked", json!(true)),
                ("/Skills/1/Unlocked", json!(false)),
                ("/Paths/0/Skill points", json!(40)),
                ("/Stash/0/In the stash", json!(999)),
                ("/Stash/1/In the stash", json!(7)),
            ];
            for (at, v) in &edits {
                t.set(at, v.clone()).unwrap();
            }
            assert!(t.set("/Stash/0/In the stash", json!(1000)).is_err());
            assert!(t.set("/Paths/0/Skill points", json!(-1)).is_err());
            let new = t.to_bytes().unwrap();
            let back = parse(&new).unwrap();
            assert_eq!(*back.view, *t.view);
            // Nothing else moved: the item without a screen and the names are as they were.
            let doc = Doc::read(&new).unwrap();
            assert_eq!(doc.word(2, "name"), Some("camo_3"));
            assert_eq!(doc.number(2, "stash_count"), 1.0);
            assert_eq!(doc.nodes.len(), 12);
            // Setting everything back gives a save that reads as the first one did.
            let mut again = back;
            for (at, _) in &edits {
                again.set(at, expected.pointer(at).unwrap().clone()).unwrap();
            }
            assert_eq!(*parse(&again.to_bytes().unwrap()).unwrap().view, expected);
        }
    }

    #[test]
    fn the_vial_of_aporia_is_filled() {
        let d = build(
            &[
                ("Token", 0, 0, &[("name", 0, &[0, 0]), ("tag", 21, &[]), ("v", 9, &[95])]),
                ("Token", 0, 0, &[("name", 0, &[1, 0]), ("tag", 20, &[]), ("v", 24, &[])]),
                ("GlobalTokens", 2, 0, &[]),
                ("GameTokens", 1, 0, &[]),
                ("SaveGame", 1, 0, &[]),
            ],
            &[VIAL, FLOWERS],
            false,
        );
        let mut t = parse(&d).unwrap();
        assert_eq!(t.kind_name, APORIA);
        assert_eq!(t.view, json!({"Player": {"Energy": 95, "Flowers": 5}}));
        t.set("/Player/Energy", 100.into()).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["Player"], json!({"Energy": 100, "Flowers": 5}));
        crate::edit_fuzz::edits_hold("aporia", &d, 30);
    }

    #[test]
    fn a_set_with_a_high_number_is_written_whole() {
        let doc = Doc { sets: vec![vec![(0, 20)]; 1100], ..Doc::read(&third_game(false)).unwrap() };
        let stash = doc.name_id("stash_count").unwrap();
        let new = doc.changed(&BTreeMap::from([(1, vec![(stash, 500.0)])])).unwrap();
        // The node: its head with both high bits set, 255, then 1100 as a whole number.
        let at = doc.nodes[1].at;
        assert_eq!(new[at..at + 5], [0, 0x8C, 0xFF, 0x4C, 0x04]);
    }

    #[test]
    fn packs_numbers_as_the_games_do() {
        for v in [0.0, 1.0, 10.0, 11.0, 254.0, 255.0, 256.0, 65_535.0, 65_536.0, -1.0, -255.0, -256.0, -65_536.0, 0.5, 5_500.5] {
            let (kind, bytes) = packed(v);
            assert_eq!(size(kind, &bytes, 0), Some(bytes.len()), "{v}");
            assert_eq!(to_number(kind, &bytes), Some(v));
        }
        assert_eq!(packed(1500.0), (7, vec![0xDC, 5]));
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = third_game(false);
        for i in 0..d.len() {
            let mut bad = d.clone();
            bad[i] ^= 0x55;
            let _ = parse(&bad).map(|t| t.to_bytes());
            assert!(Doc::read(&d[..i]).is_none());
        }
    }

    #[test]
    fn codes_become_words() {
        assert_eq!(words("Regular_Sniper_Bullet"), "Regular sniper bullet");
        assert_eq!(skill("Drone_EMPPulse"), "Drone: EMP pulse");
        assert_eq!(skill("Stealth_DecreasePlayerDetectionByAIInSnow"), "Stealth: decrease player detection by AI in snow");
        assert_eq!(skill("Warrior_AdditionalArmor2"), "Warrior: additional armor2");
        assert_eq!(words("FasterClimbing"), "Faster climbing");
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("third_game", &third_game(false), 30);
    }
}
