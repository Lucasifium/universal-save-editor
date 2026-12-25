//! The Dungeon of Naheulbeuk: The Amulet of Chaos, `Game_<session>_<save>.sav`: two Odin
//! Serializer blocks (a version, then the head with the picture), each after its length, and a
//! gzip stream with two more, of which the first is the world. The party is the one object of
//! the type `HeroSquad` in it, wherever that was first reached from; its members are characters
//! met before or in it, linked by number.

use super::bytes::ReadBytes;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "The Dungeon of Naheulbeuk save";

const FIRST: &[u8] = b"GameSave.GameFormatter+Format, Assembly-CSharp";
/// Late saves unpack to 40 MB.
const MOST: u64 = 1 << 29;
const DEEP: usize = 200;
/// Entries in a node, below which everything is kept.
const MANY: usize = 20_000_000;

/// A value of an Odin Serializer stream.
pub(super) enum V<'a> {
    Num(usize, Kind),
    Text(&'a [u8]),
    /// An array of single bytes: a stream of its own in some games.
    Bytes(Range<usize>),
    Node(Node<'a>),
    Ref(i32),
    List(Vec<V<'a>>),
    Other,
}

pub(super) struct Node<'a> {
    kind: &'a [u8],
    id: Option<i32>,
    fields: Vec<(&'a [u8], V<'a>)>,
}

/// Whether a text of the stream, stored with one or two bytes a letter, is this plain one.
pub(super) fn same(raw: &[u8], name: &str) -> bool {
    raw == name.as_bytes() || raw.len() == name.len() * 2 && name.bytes().zip(raw.chunks_exact(2)).all(|(c, two)| two == [c, 0])
}

impl<'a> Node<'a> {
    pub(super) fn get(&self, name: &str) -> Option<&V<'a>> {
        self.fields.iter().find(|(n, _)| same(n, name)).map(|(_, v)| v)
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &V<'a>> {
        self.fields.iter().map(|(_, v)| v)
    }

    /// The entries of a list or a dictionary: the one array in it.
    pub(super) fn entries(&self) -> &[V<'a>] {
        let list = self.fields.iter().find_map(|(_, v)| match v {
            V::List(all) => Some(all.as_slice()),
            _ => None,
        });
        list.unwrap_or_default()
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    types: HashMap<i32, &'a [u8]>,
    left: usize,
}

impl<'a> ReadBytes<'a> for Reader<'a> {
    fn place(&mut self) -> (&'a [u8], &mut usize) {
        (self.d, &mut self.at)
    }
}

impl<'a> Reader<'a> {
    /// A text as it is stored; every name that is looked for is plain.
    fn text(&mut self) -> Option<&'a [u8]> {
        let wide = self.u8()?;
        let n = usize::try_from(self.i32()?).ok()?;
        self.take(n.checked_mul(usize::from(wide) + 1)?)
    }

    fn kind(&mut self) -> Option<&'a [u8]> {
        match self.u8()? {
            0x2E => Some(b""),
            0x2F => {
                let id = self.i32()?;
                let name = self.text()?;
                self.types.insert(id, name);
                Some(name)
            }
            0x30 => {
                let id = self.i32()?;
                self.types.get(&id).copied()
            }
            _ => None,
        }
    }

    /// Entries up to the one that ends them.
    fn all(&mut self, end: u8, deep: usize) -> Option<Vec<(&'a [u8], V<'a>)>> {
        let deep = deep.checked_sub(1)?;
        let mut out = vec![];
        loop {
            let code = self.u8()?;
            if code == end {
                return Some(out);
            }
            self.left = self.left.checked_sub(1)?;
            out.push(self.entry(code, deep)?);
        }
    }

    fn entry(&mut self, code: u8, deep: usize) -> Option<(&'a [u8], V<'a>)> {
        let named = matches!(code, 1 | 3 | 9 | 11 | 13 | 50) || (15..=46).contains(&code) && code % 2 == 1;
        let name = if named { self.text()? } else { b"" };
        let v = match code {
            1..=4 => {
                let kind = self.kind()?;
                let id = if code <= 2 { Some(self.i32()?) } else { None };
                V::Node(Node { kind, id, fields: self.all(5, deep)? })
            }
            // The count is not needed, and leaves out the sizes in front of a grid.
            6 => {
                self.take(8)?;
                V::List(self.all(7, deep)?.into_iter().map(|(_, v)| v).collect())
            }
            8 => {
                let (n, size) = (usize::try_from(self.i32()?).ok()?, usize::try_from(self.i32()?).ok()?);
                let at = self.at;
                self.take(n.checked_mul(size)?)?;
                if size == 1 { V::Bytes(at..self.at) } else { V::Other }
            }
            9 | 10 => V::Ref(self.i32()?),
            11 | 12 => {
                self.i32()?;
                V::Other
            }
            13 | 14 => {
                self.take(16)?;
                V::Other
            }
            15..=46 => {
                let at = self.at;
                let (size, kind) = match (code - 15) / 2 {
                    4 => (4, Some(Kind::I32)),
                    8 => (4, Some(Kind::F32)),
                    0 | 1 | 14 => (1, None),
                    2 | 3 | 11 => (2, None),
                    5 => (4, None),
                    6 | 7 | 9 => (8, None),
                    10 | 13 => (16, None),
                    12 => return Some((name, V::Text(self.text()?))),
                    _ => (0, None),
                };
                self.take(size)?;
                kind.map_or(V::Other, |kind| V::Num(at, kind))
            }
            50 | 51 => {
                self.text()?;
                V::Other
            }
            _ => return None,
        };
        Some((name, v))
    }
}

/// The object that a whole stream holds; the places in it count from the start of `d`.
pub(super) fn read(d: &[u8], part: Range<usize>) -> Option<Node<'_>> {
    let mut r = Reader { d: d.get(..part.end)?, at: part.start, types: HashMap::new(), left: MANY };
    let code = r.u8()?;
    match r.entry(code, DEEP)? {
        (_, V::Node(root)) => Some(root),
        _ => None,
    }
}

/// The block at `at` and where the next one starts.
fn block(d: &[u8], at: usize) -> Option<Range<usize>> {
    let size = u64::from_le_bytes(d.get(at..at + 8)?.try_into().ok()?);
    let end = (at + 8).checked_add(usize::try_from(size).ok()?)?;
    (end <= d.len()).then_some(at + 8..end)
}

pub fn looks(d: &[u8]) -> bool {
    memchr::memmem::find(&d[..d.len().min(80)], FIRST).is_some()
}

/// Where the packed part starts.
fn packed(d: &[u8]) -> Option<usize> {
    Some(block(d, block(d, 0)?.end)?.end)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    flate2::read::GzDecoder::new(d.get(packed(d)?..)?).take(MOST + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 <= MOST).then_some(out)
}

fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let again = || {
        let out = outer[..packed(outer)?].to_vec();
        let mut z = flate2::write::GzEncoder::new(out, flate2::Compression::default());
        z.write_all(inner).ok()?;
        z.finish().ok()
    };
    again().unwrap_or_default()
}

/// Health and astral energy also keep the share of the maximum that is left, right behind the
/// number. The maximum is not stored: it is what the number and the share gave before the edit.
fn percents(d: &mut Vec<u8>, before: &[u8]) {
    // A name is stored with one or two bytes a letter, behind its code and its length.
    let entry = |code: u8, name: &str, wide: bool| {
        let letters: Vec<u8> = name.bytes().flat_map(|c| if wide { vec![c, 0] } else { vec![c] }).collect();
        [&[code, u8::from(wide)][..], &(name.len() as u32).to_le_bytes(), &letters].concat()
    };
    for wide in [false, true] {
        let (value, share) = (entry(23, "m_value", wide), entry(31, "m_currentPercent", wide));
        let found: Vec<usize> = memchr::memmem::find_iter(before, &share).collect();
        for at in found {
            let Some(n) = at.checked_sub(4).filter(|n| before[..*n].ends_with(&value)) else { continue };
            let p = at + share.len();
            let (Some(old), Some(new), Some(had)) = (before.get(n..at), d.get(n..at), before.get(p..p + 4)) else { continue };
            let number = |b: &[u8]| i32::from_le_bytes(b.try_into().unwrap());
            let (old, new, had) = (number(old), number(new), f32::from_le_bytes(had.try_into().unwrap()));
            if new != old && old > 0 && had > 0.0 && had <= 1.0 {
                let most = (f64::from(old) / f64::from(had)).round();
                let left = (f64::from(new.max(0)) / most).min(1.0) as f32;
                d[p..p + 4].copy_from_slice(&left.to_le_bytes());
            }
        }
    }
}

/// Every object with a number, under it.
fn objects<'v, 'a>(node: &'v Node<'a>, out: &mut HashMap<i32, &'v Node<'a>>) {
    if let Some(id) = node.id {
        out.insert(id, node);
    }
    let mut todo: Vec<&V> = node.fields.iter().map(|(_, v)| v).collect();
    while let Some(v) = todo.pop() {
        match v {
            V::Node(n) => {
                if let Some(id) = n.id {
                    out.insert(id, n);
                }
                todo.extend(n.fields.iter().map(|(_, v)| v));
            }
            V::List(all) => todo.extend(all),
            _ => {}
        }
    }
}

struct World<'v, 'a>(HashMap<i32, &'v Node<'a>>);

impl<'v, 'a> World<'v, 'a> {
    fn node(&self, v: &'v V<'a>) -> Option<&'v Node<'a>> {
        match v {
            V::Node(n) => Some(n),
            V::Ref(id) => self.0.get(id).copied(),
            _ => None,
        }
    }

    /// The property of an entity with this name.
    fn property(&self, entity: &'v Node<'a>, name: &str) -> Option<&'v Node<'a>> {
        let all = self.node(entity.get("m_serializedProperties")?)?.entries();
        let pair = all.iter().filter_map(|v| self.node(v)).find(|p| matches!(p.get("$k"), Some(V::Text(t)) if *t == name.as_bytes()))?;
        self.node(pair.get("$v")?)
    }
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let bad = "The party was not found in this save";
    let d = unpack(file).ok_or(bad)?;
    let world = block(&d, 0).ok_or(bad)?;
    let root = read(&d, world).ok_or(bad)?;
    let mut all = HashMap::new();
    objects(&root, &mut all);
    let world = World(all);
    let mut squads = world.0.values().filter(|n| n.kind.starts_with(b"HeroSquad,"));
    let (Some(squad), None) = (squads.next(), squads.next()) else { return Err(bad.into()) };
    let mut b = Builder::new(&d);
    let put = |b: &mut Builder, path: &[&str], node: &Node, field: &str| {
        if let Some(V::Num(at, kind)) = node.get(field) {
            b.field(path, *at, *kind);
        }
    };
    let bag = world.property(squad, "m_inventory").ok_or(bad)?;
    put(&mut b, &["Party", "Gold"], bag, "m_gold");
    let slots = bag.get("m_slots").and_then(|v| world.node(v)).map(Node::entries).unwrap_or_default();
    let members = squad.get("m_members").and_then(|v| world.node(v)).map(Node::entries).unwrap_or_default();
    // One that is linked twice is shown once.
    let mut seen = HashSet::new();
    let mut once = |n: &&Node| seen.insert(std::ptr::from_ref::<Node>(n).cast::<()>());
    for (n, hero) in members.iter().filter_map(|v| world.node(v)).filter(&mut once).enumerate() {
        let n = (n + 1).to_string();
        let Some(level) = world.property(hero, "m_level") else { continue };
        if let Some(V::Num(at, kind)) = level.get("m_currentLevel") {
            if let Some(v) = super::fields::read(&d, *at, *kind, false) {
                b.info(&["Heroes", &n, "Level"], v);
            }
        }
        for (label, field) in [
            ("Experience", "m_currentXp"),
            ("Stat points", "m_statsPoints"),
            ("Active skill points", "m_activeSkillPoints"),
            ("Passive skill points", "m_passiveSkillPoints"),
        ] {
            put(&mut b, &["Heroes", &n, label], level, field);
        }
        for (label, name) in [("Health", "m_health"), ("Astral energy", "m_energy")] {
            if let Some(p) = world.property(hero, name) {
                put(&mut b, &["Heroes", &n, label], p, "m_value");
            }
        }
    }
    // The save has only a code for each item, so they stand in the order of the backpack.
    for (n, slot) in slots.iter().filter_map(|v| world.node(v)).filter(&mut once).enumerate() {
        put(&mut b, &["Backpack", &(n + 1).to_string(), "Amount"], slot, "m_quantity");
    }
    if b.is_empty() {
        return Err(bad.into());
    }
    b.inside(file, pack);
    Ok(b.finish(KIND, Checksum::Against(percents)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> Vec<u8> {
        [&[0][..], &(s.len() as u32).to_le_bytes(), s.as_bytes()].concat()
    }

    /// An object with a name, a type and a number.
    fn node(name: &str, kind: &str, id: i32, body: &[Vec<u8>]) -> Vec<u8> {
        let head = if name.is_empty() { vec![2] } else { [vec![1], text(name)].concat() };
        [head, vec![0x2F], id.to_le_bytes().to_vec(), text(kind), id.to_le_bytes().to_vec(), body.concat(), vec![5]].concat()
    }

    fn list(all: &[Vec<u8>]) -> Vec<u8> {
        [&[6][..], &(all.len() as u64).to_le_bytes(), &all.concat(), &[7]].concat()
    }

    fn number(name: &str, v: i32) -> Vec<u8> {
        [vec![23], text(name), v.to_le_bytes().to_vec()].concat()
    }

    fn properties(id: i32, all: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let pairs: Vec<_> = all.iter().map(|(k, v)| [vec![4, 0x2E, 39], text("$k"), text(k), v.clone(), vec![5]].concat()).collect();
        node("m_serializedProperties", "Dictionary, mscorlib", id, &[list(&pairs)])
    }

    fn sized(d: &[u8]) -> Vec<u8> {
        [&(d.len() as u64).to_le_bytes()[..], d].concat()
    }

    fn sample() -> Vec<u8> {
        let level = node("$v", "CharacterLevel, A", 11, &[number("m_currentLevel", 4), number("m_currentXp", 850), number("m_statsPoints", 2)]);
        let health = node("$v", "CharacterHealth, A", 12, &[number("m_value", 61)]);
        let hero = node("", "Character, A", 10, &[properties(13, &[("m_level", level), ("m_health", health)])]);
        let slot = node("", "Inventory+InventorySlot, A", 22, &[number("m_quantity", 12)]);
        let bag = node("$v", "Inventory, A", 20, &[node("m_slots", "List, A", 21, &[list(&[slot])]), number("m_gold", 340)]);
        // The hero comes first; the party points back at them.
        let member = [vec![10], 10i32.to_le_bytes().to_vec()].concat();
        let party = node("", "HeroSquad, A", 30, &[properties(31, &[("m_inventory", bag)]), node("m_members", "CharacterList, A", 32, &[list(&[member])])]);
        let grid = [&[6][..], &1u64.to_le_bytes(), &[40], &text("1|1"), &[24, 0, 0, 0, 0, 7]].concat();
        let world = node("", "World, A", 0, &[list(&[hero, party]), grid]);
        let out = [sized(&node("", std::str::from_utf8(FIRST).unwrap(), 0, &[])), sized(&node("", "GameHeader, A", 0, &[]))].concat();
        let mut z = flate2::write::GzEncoder::new(out, flate2::Compression::fast());
        z.write_all(&[sized(&world), sized(&node("", "GameContent, A", 0, &[]))].concat()).unwrap();
        z.finish().unwrap()
    }

    #[test]
    fn the_party_is_found_and_edited() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        let hero = json!({"Level": 4, "Experience": 850, "Stat points": 2, "Health": 61});
        assert_eq!(*t.view, json!({"Party": {"Gold": 340}, "Heroes": {"1": hero}, "Backpack": {"1": {"Amount": 12}}}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Party/Gold", json!(5000)).unwrap();
        t.set("/Heroes/1/Stat points", json!(9)).unwrap();
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["Party"]["Gold"], &back.view["Heroes"]["1"]["Stat points"]), (&json!(5000), &json!(9)));
    }

    #[test]
    fn the_share_of_health_left_follows() {
        let name = |code: u8, s: &str| [vec![code], text(s)].concat();
        let health = |n: i32, share: f32| [name(23, "m_value"), n.to_le_bytes().to_vec(), name(31, "m_currentPercent"), share.to_le_bytes().to_vec()].concat();
        let before = health(60, 0.75);
        for (new, share) in [(20, 0.25), (80, 1.0), (500, 1.0), (60, 0.75)] {
            let mut d = health(new, 0.75);
            percents(&mut d, &before);
            assert_eq!(d, health(new, share));
        }
    }

    #[test]
    fn a_cut_save_is_refused() {
        let d = sample();
        assert!(parse(&d[..d.len() / 2]).is_err());
    }
}
