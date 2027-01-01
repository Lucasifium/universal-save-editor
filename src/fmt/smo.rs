//! Super Mario Odyssey (Switch): `File1.bin` to `File5.bin`, always 2,097,164 bytes.
//!
//! Sixteen bytes of header (CRC-32 of everything after it, version, size, length of the
//! contents), then a little-endian BYML document of version 3. Moon names come from Alex Norum's
//! Mario Odyssey Save Editor and moon, souvenir and sticker ids from CraftyBoss's
//! SuperMarioOdysseyArchipelago (both MIT).

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::{tr, tx};
use crate::tree::TreeDoc;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Super Mario Odyssey save";
static DATA: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/smo.tsv"));
const SIZE: usize = 0x20_000C;
/// Where the document starts; its own offsets count from here.
const BASE: usize = 16;

const TEXT: u8 = 0xA0;
const ARRAY: u8 = 0xC0;
const HASH: u8 = 0xC1;
const TABLE: u8 = 0xC2;
const BOOL: u8 = 0xD0;
const INT: u8 = 0xD1;
const UINT: u8 = 0xD3;

struct Moon {
    id: u32,
    kingdom: &'static str,
    name: &'static str,
    /// Collecting it moves the kingdom's story on, so it's left to the game.
    story: bool,
}

#[derive(Default)]
struct Tables {
    /// In the order of the game's own list.
    moons: Vec<Moon>,
    /// The list in the save, the game's id and the name.
    things: Vec<(Shelf, &'static str, &'static str)>,
}

#[derive(Clone, Copy, PartialEq)]
struct Shelf {
    list: &'static str,
    title: &'static str,
}

const SHELVES: [(&str, Shelf); 4] = [
    ("O", Shelf { list: "ItemCloth", title: "Outfits" }),
    ("C", Shelf { list: "ItemCap", title: "Hats" }),
    ("G", Shelf { list: "ItemGift", title: "Souvenirs" }),
    ("K", Shelf { list: "ItemSticker", title: "Stickers" }),
];

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = Tables::default();
        for l in DATA.lines() {
            let c: Vec<&'static str> = l.split('\t').collect();
            match *c {
                [k @ ("M" | "S"), id, kingdom, name] => t.moons.push(Moon { id: id.parse().unwrap_or(0), kingdom, name, story: k == "S" }),
                [k, id, name] => t.things.extend(SHELVES.iter().find(|s| s.0 == k).map(|s| (s.1, id, name))),
                _ => {}
            }
        }
        t
    })
}

/// A value: its type and where its four bytes are.
#[derive(Clone, Copy)]
struct Slot {
    kind: u8,
    at: usize,
}

struct Byml<'a> {
    d: &'a [u8],
    keys: Vec<&'a [u8]>,
    texts: Vec<&'a [u8]>,
    text_table: usize,
    /// Where the table of words ends: the 64-bit numbers and the containers come after it.
    behind: usize,
    root: usize,
}

impl<'a> Byml<'a> {
    /// `d` is the document alone, without the header or the leftovers after it.
    fn read(d: &'a [u8]) -> Option<Self> {
        let mut b = Byml { d, keys: vec![], texts: vec![], text_table: 0, behind: 0, root: 0 };
        if d.get(..4)? != b"YB\x03\0" {
            return None;
        }
        let (keys, texts, root) = (b.u32(4)?, b.u32(8)?, b.u32(12)?);
        // The game writes the parts in this order; anything else is not its own work.
        (keys < texts && texts < root).then_some(())?;
        b.keys = b.table(keys)?.0;
        let end;
        (b.texts, end) = b.table(texts)?;
        (b.text_table, b.behind, b.root) = (texts, end.next_multiple_of(4), root);
        (b.behind <= root && b.texts.windows(2).all(|w| w[0] < w[1])).then_some(b)
    }

    fn u32(&self, at: usize) -> Option<usize> {
        let b = self.d.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }

    /// The type and number of entries at the head of a container or table.
    fn head(&self, at: usize) -> Option<(u8, usize)> {
        self.u32(at).map(|v| (v as u8, v >> 8))
    }

    fn table(&self, at: usize) -> Option<(Vec<&'a [u8]>, usize)> {
        let (kind, n) = self.head(at)?;
        (kind == TABLE && n < self.d.len() / 4).then_some(())?;
        let mut out = Vec::with_capacity(n);
        let mut end = at + 4 + (n + 1) * 4;
        for i in 0..n {
            (at + self.u32(at + 4 + i * 4)? == end).then_some(())?;
            let s = self.d.get(end..)?;
            let s = &s[..s.iter().position(|&c| c == 0)?];
            end += s.len() + 1;
            out.push(s);
        }
        (at + self.u32(at + 4 + n * 4)? == end).then_some((out, end))
    }

    /// Everything a container holds, with the number of its key for a hash.
    fn inside(&self, at: usize) -> Option<Vec<(usize, Slot)>> {
        let (kind, n) = self.head(at)?;
        (n <= self.d.len() / 5).then_some(())?;
        match kind {
            ARRAY => {
                let from = at + 4 + n.next_multiple_of(4);
                self.d.get(from..from + n * 4)?;
                Some((0..n).map(|i| (i, Slot { kind: self.d[at + 4 + i], at: from + i * 4 })).collect())
            }
            HASH => (0..n)
                .map(|i| {
                    let key = self.u32(at + 4 + i * 8)?;
                    self.d.get(at + 8 + i * 8..at + 12 + i * 8)?;
                    Some((key & 0xFF_FFFF, Slot { kind: (key >> 24) as u8, at: at + 8 + i * 8 }))
                })
                .collect(),
            _ => None,
        }
    }

    fn get(&self, hash: usize, key: &str) -> Option<Slot> {
        self.inside(hash)?.into_iter().find(|(k, _)| self.keys.get(*k) == Some(&key.as_bytes())).map(|(_, s)| s)
    }

    fn root(&self, key: &str) -> Option<Slot> {
        self.get(self.root, key)
    }

    /// Where the contents of a list are.
    fn list(&self, key: &str) -> Option<Vec<Slot>> {
        let s = self.root(key).filter(|s| s.kind == ARRAY)?;
        Some(self.inside(self.u32(s.at)?)?.into_iter().map(|(_, s)| s).collect())
    }

    fn text(&self, s: Slot) -> Option<&'a [u8]> {
        (s.kind == TEXT).then(|| self.texts.get(self.u32(s.at)?).copied()).flatten()
    }

    /// Every value of the document, containers included.
    fn all(&self) -> Option<Vec<Slot>> {
        let mut out = vec![];
        let mut open = vec![self.root];
        while let Some(at) = open.pop() {
            (at >= self.root).then_some(())?;
            for (_, s) in self.inside(at)? {
                if matches!(s.kind, ARRAY | HASH) {
                    open.push(self.u32(s.at)?);
                }
                out.push(s);
            }
            // No save comes near this; a loop in a damaged one would.
            (out.len() < 500_000).then_some(())?;
        }
        Some(out)
    }
}

fn put(d: &mut [u8], at: usize, v: usize) {
    d[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
}

fn document(d: &[u8]) -> Option<Byml<'_>> {
    let n = u32::from_le_bytes(d.get(12..BASE)?.try_into().ok()?) as usize;
    Byml::read(d.get(BASE..BASE.checked_add(n)?)?)
}

/// Adds the words of `new` that the document has no copy of yet. The table of words is in
/// order, so later words change number, and everything behind the table moves up.
fn add_words(d: &mut [u8], new: &[&str]) -> Option<()> {
    let doc = document(d)?;
    let mut words: BTreeMap<&[u8], Option<usize>> = doc.texts.iter().enumerate().map(|(i, &s)| (s, Some(i))).collect();
    for w in new {
        words.entry(w.as_bytes()).or_insert(None);
    }
    if words.len() == doc.texts.len() {
        return Some(());
    }
    let mut table = ((words.len() as u32) << 8 | u32::from(TABLE)).to_le_bytes().to_vec();
    let mut at = 4 + (words.len() + 1) * 4;
    for w in words.keys() {
        table.extend((at as u32).to_le_bytes());
        at += w.len() + 1;
    }
    table.extend((at as u32).to_le_bytes());
    for w in words.keys() {
        table.extend(*w);
        table.push(0);
    }
    // Everything behind it moves by a multiple of 8, so 64-bit numbers stay where they can be read.
    let old = doc.behind - doc.text_table;
    let grown = (table.len() - old).next_multiple_of(8);
    table.resize(old + grown, 0);
    let mut number = vec![0; doc.texts.len()];
    for (new, old) in words.values().enumerate() {
        if let Some(old) = old {
            number[*old] = new;
        }
    }
    let mut body = doc.d[doc.behind..].to_vec();
    for s in doc.all()? {
        let v = doc.u32(s.at)?;
        let new = match s.kind {
            TEXT => *number.get(v)?,
            // Containers and 64-bit numbers are kept elsewhere, by offset.
            ARRAY | HASH | 0xD4..=0xD6 if v >= doc.behind => v + grown,
            _ => continue,
        };
        put(&mut body, s.at - doc.behind, new);
    }
    let (from, root, end) = (BASE + doc.text_table, doc.root + grown, BASE + doc.d.len() + grown);
    let out = [table, body].concat();
    d.get_mut(from..end)?.copy_from_slice(&out);
    put(d, BASE + 12, root);
    put(d, 12, end - BASE);
    Some(())
}

/// The places of one moon that change when it's collected.
struct Found {
    id: u32,
    got: Slot,
    status: Slot,
    /// Where the time is, unless it can't be told.
    time: Option<usize>,
}

fn moons(doc: &Byml) -> Option<Vec<Found>> {
    let mut out = vec![];
    for s in doc.list("ShineData")? {
        let at = (s.kind == HASH).then(|| doc.u32(s.at)).flatten()?;
        let of = |key, kind: &[u8]| doc.get(at, key).filter(|s| kind.contains(&s.kind));
        let id = doc.u32(of("UniqueId", &[INT, UINT])?.at)? as u32;
        let time = of("GetTime", &[0xD4, 0xD5]).and_then(|s| doc.u32(s.at)).filter(|&t| t >= doc.behind && t + 8 <= doc.d.len());
        out.push(Found { id, got: of("IsGet", &[BOOL])?, status: of("Status", &[INT, UINT])?, time });
    }
    Some(out)
}

/// A tag is `m` and a moon's id, or `t` and the number of a thing in the tables.
fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let t = tables();
    let ticked = |c: char| chosen.iter().filter(|(_, v)| v == "true").filter_map(move |(tag, _)| tag.strip_prefix(c)?.parse::<u32>().ok());
    let things: Vec<_> = ticked('t').filter_map(|n| t.things.get(n as usize)).collect();
    let bad = || String::from("the save can't be read back");
    add_words(d, &things.iter().map(|t| t.1).collect::<Vec<_>>()).ok_or_else(bad)?;
    let mut changes: Vec<(usize, usize)> = vec![];
    let mut times = vec![];
    let doc = document(d).ok_or_else(bad)?;
    let ids: Vec<u32> = ticked('m').collect();
    if !ids.is_empty() {
        let now = doc.root("LastUpdateTime").ok_or_else(bad)?;
        let now = match now.kind {
            0xD4 | 0xD5 => doc.u32(now.at).and_then(|at| doc.u32(at)),
            _ => doc.u32(now.at),
        };
        for m in moons(&doc).ok_or_else(bad)?.iter().filter(|m| ids.contains(&m.id)) {
            changes.extend([(m.got.at, 1), (m.status.at, 2)]);
            times.extend(m.time.map(|at| (at, now.unwrap_or(1))));
        }
    }
    for (_, shelf) in SHELVES {
        let mut free = doc.list(shelf.list).ok_or_else(bad)?.into_iter().filter(|&s| doc.text(s) == Some(b""));
        for (_, id, _) in things.iter().filter(|t| t.0 == shelf) {
            let word = doc.texts.binary_search(&id.as_bytes()).map_err(|_| bad())?;
            changes.push((free.next().ok_or_else(|| tr("there is no free slot left").to_string())?.at, word));
        }
    }
    for (at, v) in changes {
        put(d, BASE + at, v);
    }
    for (at, v) in times {
        put(d, BASE + at, v);
        put(d, BASE + at + 4, 0);
    }
    Ok(())
}

fn reseal(d: &mut Vec<u8>) {
    let crc = crate::fmt::crc32(&d[4..]);
    put(d, 0, crc as usize);
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[4..8] == [1, 0, 0, 0] && d[8..12] == (SIZE as u32).to_le_bytes() && d[BASE..BASE + 4] == *b"YB\x03\0" && document(d).is_some_and(|b| b.root("ShineData").is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Super Mario Odyssey save").into());
    }
    let bad = "not a layout of the game that is known";
    let doc = document(d).ok_or(bad)?;
    let moons = moons(&doc).ok_or(bad)?;
    let t = tables();
    let mut b = Builder::new(d);
    let got = |m: &Found| doc.u32(m.got.at) == Some(1);
    b.info(&["Mario", "Moons collected"], moons.iter().filter(|m| got(m)).count() as i64);
    let row = |b: &mut Builder, key: &str, name: &str, kinds: &[u8], kind: Kind, max: i64| {
        if let Some(s) = doc.root(key).filter(|s| kinds.contains(&s.kind)) {
            b.ranged(&["Mario", name], BASE + s.at, kind, 0, max);
        }
    };
    row(&mut b, "CoinNum", "Coins", &[INT, UINT], Kind::I32, 9999);
    row(&mut b, "TotalCoinNum", "Coins collected in all", &[INT, UINT], Kind::I32, 9_999_999);
    row(&mut b, "JumpingRopeBestCount", "Jump-Rope Challenge record", &[INT, UINT], Kind::I32, 99_999);
    row(&mut b, "VolleyballBestCount", "Beach Volleyball record", &[INT, UINT], Kind::I32, 99_999);
    if let Some(s) = doc.root("IsKidsMode").filter(|s| s.kind == BOOL) {
        b.field(&["Mario", "Assist Mode"], BASE + s.at, Kind::B32);
    }
    let health = doc.root("PlayerHitPointData").filter(|s| s.kind == HASH).and_then(|s| doc.get(doc.u32(s.at)?, "IsHaveMaxUpItem"));
    if let Some(s) = health.filter(|s| s.kind == BOOL) {
        b.field(&["Mario", "Life-Up Heart"], BASE + s.at, Kind::B32);
    }
    for (i, m) in t.moons.iter().enumerate() {
        let Some(f) = moons.iter().find(|f| f.id == m.id) else { continue };
        let row = format!("{:03}", i + 1);
        b.info(&["Moons", &row, "Moon"], m.name);
        b.info(&["Moons", &row, "Kingdom"], m.kingdom);
        let path = ["Moons", &row, "Collected"];
        if got(f) || m.story {
            b.info(&path, got(f));
        } else {
            b.choose(&path, format!("m{}", m.id));
        }
    }
    for (_, shelf) in SHELVES {
        let Some(slots) = doc.list(shelf.list) else { continue };
        let owned: Vec<&[u8]> = slots.iter().filter_map(|&s| doc.text(s)).collect();
        for (i, (_, id, name)) in t.things.iter().enumerate().filter(|(_, t)| t.0 == shelf) {
            let path = [shelf.title, name, "Owned"];
            if owned.contains(&id.as_bytes()) {
                b.info(&path, true);
            } else {
                b.choose(&path, format!("t{i}"));
            }
        }
    }
    Ok(b.finish_with(KIND, Checksum::Custom(reseal), Some(apply)).with_note(tx("Close the game or emulator first. Moons you tick still have to be put into the Odyssey. The ones that move a kingdom's story on are left to the game. Names show in English.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn tables_read() {
        let t = tables();
        assert_eq!((t.moons.len(), t.moons.iter().filter(|m| m.story).count(), t.things.len()), (773, 45, 126));
        let mut ids: Vec<u32> = t.moons.iter().map(|m| m.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 773);
        for (_, shelf) in SHELVES {
            let mut names: Vec<_> = t.things.iter().filter(|t| t.0 == shelf).map(|t| t.2).collect();
            names.sort_unstable();
            assert!(!names.is_empty() && names.windows(2).all(|w| w[0] != w[1]));
        }
    }

    /// A small document: a list of three words and a 64-bit number.
    fn small() -> Vec<u8> {
        let table = |words: &[&str]| {
            let mut t = ((words.len() as u32) << 8 | 0xC2).to_le_bytes().to_vec();
            let mut at = 8 + words.len() * 4;
            for w in words {
                t.extend((at as u32).to_le_bytes());
                at += w.len() + 1;
            }
            t.extend((at as u32).to_le_bytes());
            words.iter().for_each(|w| t.extend(format!("{w}\0").bytes()));
            t.resize(t.len().next_multiple_of(4), 0);
            t
        };
        let (keys, texts) = (table(&["Items", "Time"]), table(&["", "Mario", "Zoo"]));
        let (kt, tt) = (16, 16 + keys.len());
        let root = tt + texts.len() + 8;
        let mut d = b"YB\x03\0".to_vec();
        [kt, tt, root].iter().for_each(|&n| d.extend((n as u32).to_le_bytes()));
        d.extend([keys, texts].concat());
        d.extend(77u64.to_le_bytes());
        let words = [2 << 8 | 0xC1, 0xC000_0000, root + 20, 0xD500_0001, root - 8, 3 << 8 | 0xC0, 0xA0_A0A0, 2, 0, 1];
        words.iter().for_each(|&n| d.extend((n as u32).to_le_bytes()));
        let mut out = [1u32, 1, 0, d.len() as u32].iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<_>>();
        out.extend(d);
        out.resize(out.len() + 100, 9);
        out
    }

    #[test]
    fn new_words_keep_the_rest() {
        let mut d = small();
        let read = |d: &[u8]| {
            let doc = document(d).unwrap();
            let words: Vec<String> = doc.list("Items").unwrap().iter().map(|&s| String::from_utf8_lossy(doc.text(s).unwrap()).into()).collect();
            (words, doc.u32(doc.u32(doc.root("Time").unwrap().at).unwrap()).unwrap(), doc.texts.len())
        };
        assert_eq!(read(&d), (vec!["Zoo".into(), String::new(), "Mario".into()], 77, 3));
        let n = d.len();
        add_words(&mut d, &["Apple", "Mario", "Pear"]).unwrap();
        assert_eq!(read(&d), (vec!["Zoo".into(), String::new(), "Mario".into()], 77, 5));
        assert_eq!(d.len(), n);
        let same = d.clone();
        add_words(&mut d, &["Pear"]).unwrap();
        assert!(d == same);
    }

    #[test]
    fn damaged_saves_are_refused() {
        assert!(!looks(&vec![0; SIZE]));
        let d = small();
        for i in 16..d.len() - 100 {
            for v in [0, 0xFF, 0x7F] {
                let mut x = d.clone();
                x[i] = v;
                let _ = document(&x).and_then(|b| b.all());
                let _ = add_words(&mut x, &["Apple"]);
            }
        }
    }

    /// Real saves in the folder `SMO_SAVES`: they read, stay the same, and every edit reads back.
    #[test]
    #[ignore]
    fn real_saves() {
        let mut seen = 0;
        for e in std::fs::read_dir(std::env::var("SMO_SAVES").expect("SMO_SAVES")).unwrap().flatten() {
            let d = std::fs::read(e.path()).unwrap();
            if !looks(&d) {
                println!("{:?} is something else", e.path());
                continue;
            }
            seen += 1;
            let doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let mut all = parse(&d).unwrap();
            for (p, _) in doc.editable.iter() {
                let new: Value = match doc.view.pointer(&p).unwrap() {
                    Value::Bool(b) => (!b).into(),
                    Value::Number(n) => (n.as_i64().unwrap() / 2 + 7).into(),
                    v => panic!("{p}: {v}"),
                };
                all.set(&p, new).unwrap();
            }
            let out = all.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let again = parse(&out).unwrap();
            for (p, _) in doc.editable.iter().filter(|(p, _)| !p.starts_with("/Mario/")) {
                assert_eq!(again.view.pointer(&p), Some(&Value::Bool(true)), "{p}");
            }
            assert!(*all.view == *again.view || all.reshaped() && all.agrees_with(&again));
            println!("{:?}: {} editable, {}", e.path(), doc.editable.iter().count(), doc.view["Mario"]);
            if let Ok(to) = std::env::var("SMO_OUT") {
                std::fs::write(std::path::Path::new(&to).join(e.file_name()), out).unwrap();
            }
        }
        assert!(seen > 0);
    }
}
