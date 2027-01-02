//! Anno 1404 and Anno 2070 saves (`.sww`): a "Resource File V2.0" archive with one file after
//! the other. `save.sww` in it is `ZZZZ`, the size, and a zlib stream that unpacks to a tree:
//!
//! ```text
//! node  = u32 name, i32 size, value, child nodes, u32 0xFFFFFFFF
//! value = `size` bytes, or for size -1 a text that ends with a zero
//! names = "MAP ", u32 count, then for each: u8 length, the text with its zero, u32 number
//! ```
//!
//! Money is kept in 1/1024 and goods in 1/1000 of what the game shows. `stats.xml` holds the
//! gold the load menu shows.

use crate::tree::{Backend, Patches, TreeDoc};
use flate2::{write::ZlibEncoder, Compression};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::ops::Range;
use std::sync::Arc;
use super::bytes::size_at;

pub const KIND_1404: &str = "Anno 1404 save";
pub const KIND_2070: &str = "Anno 2070 save";

const MAGIC: &str = "Resource File V2.0";
/// The first file starts here. The four bytes in front say where the first block is.
const HEAD: usize = 0x418;
/// A file's entry: 520 bytes of name and five numbers. The block behind it has five more.
const ENTRY: usize = 540;
const BLOCK: usize = 20;
const END: u32 = u32::MAX;
/// The most a file may unpack to.
const MOST: usize = 1 << 28;
const MONEY: i64 = 1024;
const TONNE: i64 = 1000;

fn wide(d: &[u8]) -> String {
    let units = d.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|c| *c != 0);
    char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}

/// A city's name. The games allow far fewer letters than this.
fn city(d: &[u8]) -> String {
    wide(&d[..d.len().min(128)])
}

fn has_magic(d: &[u8]) -> bool {
    d.len() > HEAD && MAGIC.bytes().zip(d.chunks_exact(2)).all(|(c, b)| b == [c, 0])
}

/// The files of the archive with their names. Each has to follow the one before without a gap.
fn files(d: &[u8]) -> Option<Vec<(String, Range<usize>)>> {
    has_magic(d).then_some(())?;
    let (mut block, mut start, mut out) = (size_at(d, HEAD - 4)?, HEAD, vec![]);
    while start < d.len() {
        let entry = block.checked_sub(ENTRY)?;
        let n = |i: usize| size_at(d, block + 4 * i);
        (n(0)? == 0 && n(1)? == 1 && n(2)? == ENTRY && n(3)? == ENTRY && entry >= start).then_some(())?;
        let size = entry - start;
        (size_at(d, entry + 520)? == start && size_at(d, entry + 524)? == size && size_at(d, entry + 528)? == size).then_some(())?;
        out.push((wide(&d[entry..entry + 520]), start..entry));
        start = block + BLOCK;
        block = n(4)?;
        // The last block names the end of the file, the others the next block.
        (block > start || (block == start && start == d.len())).then_some(())?;
    }
    (start == d.len()).then_some(out)
}

/// The archive with some files swapped for others.
fn rebuild(d: &[u8], files: &[(String, Range<usize>)], mut swap: HashMap<usize, Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut out = d[..HEAD].to_vec();
    let mut link = HEAD - 4;
    for (i, (_, at)) in files.iter().enumerate() {
        let start = out.len();
        match swap.remove(&i) {
            Some(new) => out.extend(new),
            None => out.extend(&d[at.clone()]),
        }
        let entry = out.len();
        out.extend(&d[at.end..at.end + ENTRY + BLOCK]);
        let end = u32::try_from(out.len()).map_err(|_| problem!(WontFit))?;
        let size = (entry - start) as u32;
        let mut put = |at: usize, n: u32| out[at..at + 4].copy_from_slice(&n.to_le_bytes());
        put(entry + 520, start as u32);
        put(entry + 524, size);
        put(entry + 528, size);
        put(link, end - BLOCK as u32);
        link = end as usize - 4;
        put(link, end);
    }
    Ok(out)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let size = size_at(d, 4)?;
    (d.starts_with(b"ZZZZ") && size <= MOST).then_some(())?;
    // The games never close the packed data, so there is no end mark to read up to.
    let mut z = flate2::Decompress::new(true);
    let mut out = vec![];
    let mut part = vec![0; 1 << 16];
    while out.len() <= size {
        let (read, made) = (z.total_in(), z.total_out());
        let state = z.decompress(&d[8 + read as usize..], &mut part, flate2::FlushDecompress::Sync).ok()?;
        out.extend_from_slice(&part[..(z.total_out() - made) as usize]);
        if state == flate2::Status::StreamEnd || (z.total_in(), z.total_out()) == (read, made) {
            break;
        }
    }
    (out.len() == size).then_some(out)
}

fn pack(d: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = b"ZZZZ".to_vec();
    out.extend((d.len() as u32).to_le_bytes());
    let mut z = ZlibEncoder::new(out, Compression::default());
    z.write_all(d).map_err(|e| e.to_string())?;
    z.flush().map_err(|e| e.to_string())?;
    Ok(z.get_ref().clone())
}

/// The unpacked tree and the names its nodes use.
struct Tree<'a> {
    d: &'a [u8],
    names: HashMap<u32, &'a str>,
}

impl<'a> Tree<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        d.starts_with(b"BIN ").then_some(())?;
        let mut t = Tree { d, names: HashMap::new() };
        let mut p = 4;
        while d.get(p..p + 4)? != b"MAP " {
            p += 4;
            t.value(&mut p)?;
            t.skip(&mut p)?;
        }
        let count = size_at(d, p + 4)?;
        p += 8;
        for _ in 0..count {
            let text = d.get(p + 1..p + 1 + *d.get(p)? as usize)?;
            p += 1 + text.len();
            let text = std::str::from_utf8(text).ok()?.trim_end_matches('\0');
            t.names.insert(size_at(d, p)? as u32, text);
            p += 4;
        }
        Some(t)
    }

    /// Reads a node's value and moves behind it.
    fn value(&self, p: &mut usize) -> Option<Range<usize>> {
        let size = size_at(self.d, *p)? as u32;
        let at = *p + 4;
        if size == END {
            let end = at + self.d.get(at..)?.iter().position(|b| *b == 0)?;
            *p = end + 1;
            return Some(at..end);
        }
        let end = at.checked_add(size as usize)?;
        self.d.get(at..end)?;
        *p = end;
        Some(at..end)
    }

    /// Moves behind the children of the node whose value was just read.
    fn skip(&self, p: &mut usize) -> Option<()> {
        let mut open = 1;
        while open > 0 {
            let name = size_at(self.d, *p)? as u32;
            *p += 4;
            if name == END {
                open -= 1;
            } else {
                self.value(p)?;
                open += 1;
            }
        }
        Some(())
    }

    /// Goes over the children of a node. `f` has to move behind each child's own children.
    fn each(&self, p: &mut usize, mut f: impl FnMut(&'a str, Range<usize>, &mut usize) -> Option<()>) -> Option<()> {
        loop {
            // The nodes at the top have the names behind them, not an end.
            if self.d.get(*p..*p + 4)? == b"MAP " {
                return Some(());
            }
            let name = size_at(self.d, *p)? as u32;
            *p += 4;
            if name == END {
                return Some(());
            }
            let value = self.value(p)?;
            f(self.names.get(&name).copied().unwrap_or_default(), value, p)?;
        }
    }

    fn text(&self, at: &Range<usize>) -> &'a str {
        std::str::from_utf8(&self.d[at.clone()]).unwrap_or_default()
    }

    /// Only texts that end with a zero count, as those can change their length.
    fn number(&self, at: &Range<usize>) -> Option<i64> {
        (super::spans::u32_at(self.d, at.start.checked_sub(4)?)? == END).then_some(())?;
        let text = self.text(at);
        text.parse().ok().filter(|n: &i64| n.to_string() == text)
    }
}

type Number = (i64, Range<usize>);

#[derive(Default)]
struct Store {
    room: i64,
    goods: Vec<(String, Number)>,
}

#[derive(Default)]
struct Island {
    /// What each player calls it, and what each player keeps there.
    names: HashMap<i64, String>,
    stores: HashMap<i64, Store>,
}

#[derive(Default)]
struct World {
    me: i64,
    /// The names of the goods, in the order of their numbers.
    goods: Vec<String>,
    /// Each player's money, with its name in Anno 2070 and its place in the list.
    money: HashMap<i64, Vec<(String, usize, Number)>>,
    islands: Vec<Island>,
}

/// `SaltFish` as `Salt fish`.
fn words(name: &str) -> String {
    match name {
        "WarMaschines" => return "War machines".into(),
        "FuleRod" => return "Fuel rod".into(),
        _ => {}
    }
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        let lower = |c: Option<&char>| c.is_some_and(|c| c.is_lowercase());
        if i > 0 && c.is_uppercase() && lower(chars.get(i + 1)) {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(*c);
        }
    }
    out
}

impl World {
    fn read(&mut self, t: &Tree, p: &mut usize, depth: usize) -> Option<()> {
        t.each(p, |name, at, p| match name {
            "SaveGame" | "WorldConfig" | "m_GameEngine" | "m_WorldManager" | "Islands" if depth < 4 => self.read(t, p, depth + 1),
            "m_CurPlayerID" => {
                self.me = t.number(&at)?;
                t.skip(p)
            }
            "m_Players" => t.each(p, |_, _, p| self.player(t, p)),
            "m_isProductKnown" => t.each(p, |name, _, p| {
                self.goods.push(words(name));
                t.skip(p)
            }),
            _ if name == "v" || name.starts_with("Island_") => self.island(t, p),
            _ => t.skip(p),
        })
    }

    fn player(&mut self, t: &Tree, p: &mut usize) -> Option<()> {
        let (mut id, mut money) = (None, vec![]);
        t.each(p, |name, at, p| match name {
            "m_PlayerID" => {
                id = t.number(&at);
                t.skip(p)
            }
            "m_Resource" => {
                let mut i = 0;
                t.each(p, |name, at, p| {
                    money.extend(t.number(&at).map(|n| (name.to_string(), i, (n, at))));
                    i += 1;
                    t.skip(p)
                })
            }
            _ => t.skip(p),
        })?;
        if let Some(id) = id {
            self.money.insert(id, money);
        }
        Some(())
    }

    fn island(&mut self, t: &Tree, p: &mut usize) -> Option<()> {
        let mut island = Island::default();
        t.each(p, |name, at, p| {
            if name == "m_CityName" {
                let mut player = None;
                return t.each(p, |name, at, p| {
                    match name {
                        "k" => player = t.number(&at),
                        "v" => island.names.extend(player.take().map(|id| (id, city(&t.d[at])))),
                        _ => {}
                    }
                    t.skip(p)
                });
            }
            if let Some(id) = name.strip_prefix("m_CityName").and_then(|id| id.parse().ok()) {
                island.names.insert(id, city(&t.d[at]));
            } else if name.starts_with("Warehouse") {
                let (id, store) = Self::store(t, p)?;
                island.stores.extend(id.map(|id| (id, store)));
                return Some(());
            }
            t.skip(p)
        })?;
        self.islands.push(island);
        Some(())
    }

    fn store(t: &Tree, p: &mut usize) -> Option<(Option<i64>, Store)> {
        let (mut id, mut store) = (None, Store::default());
        t.each(p, |name, at, p| {
            match name {
                "m_PlayerID" => id = t.number(&at),
                "m_storage" => store.room = t.number(&at)?,
                "m_productsMap" => {
                    let mut good = String::new();
                    return t.each(p, |name, at, p| {
                        match name {
                            // Anno 1404 counts its goods, Anno 2070 calls them by name.
                            "k" => good = t.text(&at).into(),
                            _ => {
                                let good = if name == "v" { std::mem::take(&mut good) } else { words(name) };
                                store.goods.extend(t.number(&at).map(|n| (good, (n, at))));
                            }
                        }
                        t.skip(p)
                    });
                }
                _ => {}
            }
            t.skip(p)
        })?;
        Some((id, store))
    }
}

/// A number in the tree: how it is counted, and the least and most it can be set to.
#[derive(Clone, Debug)]
struct Place {
    at: Range<usize>,
    unit: i64,
    most: i64,
    /// The gold, which `stats.xml` has as well.
    gold: bool,
}

#[derive(Clone, Debug)]
struct Anno {
    save: Arc<Vec<u8>>,
    files: Vec<(String, Range<usize>)>,
    places: Vec<Place>,
}

/// `stats.xml` with other gold in it.
fn stats(d: &[u8], gold: i64) -> Option<Vec<u8>> {
    let packed = d.starts_with(b"ZZZZ");
    let mut text = if packed { unpack(d)? } else { d.to_vec() };
    let at = if packed {
        let t = Tree::new(&text)?;
        let mut found = None;
        let mut p = 4;
        t.each(&mut p, |_, _, p| {
            t.each(p, |name, at, p| {
                if name == "GoldAmount" {
                    found = t.number(&at).map(|_| at);
                }
                t.skip(p)
            })
        })?;
        found?
    } else {
        let words = b"<GoldAmount>";
        let start = crate::fmt::find_bytes(&text, words)? + words.len();
        start..start + text[start..].iter().position(|b| !b.is_ascii_digit())?
    };
    text.splice(at, gold.to_string().into_bytes());
    if packed { pack(&text).ok() } else { Some(text) }
}

impl Backend for Anno {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok((*self.save).clone());
        }
        let main = self.files.iter().position(|(name, _)| name == "save.sww").ok_or(problem!(Nothing, "the save has no game in it"))?;
        let tree = unpack(&self.save[self.files[main].1.clone()]).ok_or(problem!(Unpack, "the save can't be unpacked"))?;
        let mut todo = Patches::default();
        let mut swap = HashMap::new();
        for (i, v) in changes {
            let (place, n) = (&self.places[*i], v.as_i64().ok_or(problem!(Whole))?);
            if place.gold {
                let old = self.files.iter().position(|(name, _)| name == "stats.xml");
                swap.extend(old.and_then(|i| Some((i, stats(&self.save[self.files[i].1.clone()], n)?))));
            }
            todo.add(place.at.start, place.at.end, (n * place.unit).to_string().into_bytes());
        }
        swap.insert(main, pack(&todo.apply(&tree)?)?);
        rebuild(&self.save, &self.files, swap)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let most = self.places[leaf].most;
        match v.as_i64() {
            Some(n) if (0..=most).contains(&n) => Ok(()),
            _ => Err(format!("this must be a whole number from 0 to {most}")),
        }
    }

    // The room shown is worked out from the goods too.
    fn sums_up(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn looks(d: &[u8]) -> bool {
    has_magic(d) && files(d).is_some_and(|f| f.iter().any(|(name, at)| name == "save.sww" && d[at.clone()].starts_with(b"ZZZZ")))
}

#[derive(Default)]
struct Shown {
    editable: HashMap<String, usize>,
    places: Vec<Place>,
}

impl Shown {
    fn edit(&mut self, path: String, (n, at): &Number, unit: i64, most: i64, gold: bool) -> Value {
        let n = n.div_euclid(unit);
        if n >= 0 {
            self.editable.insert(path, self.places.len());
            self.places.push(Place { at: at.clone(), unit, most: most.max(n), gold });
        }
        n.into()
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let files = files(d).ok_or(problem!(Damaged, "the list of files can't be read"))?;
    let main = files.iter().find(|(name, _)| name == "save.sww").ok_or(problem!(Nothing, "the save has no game in it"))?;
    let bytes = unpack(&d[main.1.clone()]).ok_or(problem!(Unpack, "the save can't be unpacked"))?;
    let tree = Tree::new(&bytes).ok_or(problem!(Damaged, "the save can't be read"))?;
    let mut world = World::default();
    world.read(&tree, &mut 4, 0).ok_or(problem!(Damaged, "the save can't be read"))?;
    let mut s = Shown::default();
    let mut view = Map::new();

    let new = tree.names.values().any(|name| *name == "SaveGame");
    let mut money = Map::new();
    for (name, i, n) in world.money.get(&world.me).into_iter().flatten() {
        // Anno 1404 has three numbers without a name. The third one is not known.
        let label = match (name.as_str(), *i) {
            ("Credits", _) => "Credits",
            ("Licences", _) => "Licences",
            ("i", 0) => "Gold",
            ("i", 1) => "Honour",
            _ => continue,
        };
        money.insert(label.into(), s.edit(format!("/Money/{label}"), n, MONEY, i32::MAX as i64, matches!(label, "Gold" | "Credits")));
    }
    view.insert("Money".into(), money.into());

    let mut goods = vec![];
    for (i, island) in world.islands.iter().enumerate() {
        let Some(store) = island.stores.get(&world.me).filter(|s| !s.goods.is_empty()) else { continue };
        let name = island.names.get(&world.me).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("#{i}"));
        // The room grows with some upgrades, so the fullest good counts as well.
        let room = store.goods.iter().map(|(_, (n, _))| *n).chain([store.room]).max().unwrap_or(0) / TONNE;
        // The same good can be listed twice. Only the first one counts.
        let mut rows = BTreeMap::new();
        for (good, n) in &store.goods {
            let good = match good.parse::<usize>() {
                Ok(i) => world.goods.get(i).cloned().unwrap_or_else(|| format!("#{i}")),
                Err(_) => good.clone(),
            };
            rows.entry(good).or_insert(n);
        }
        for (good, n) in rows {
            let n = s.edit(format!("/Goods/{}/Amount", goods.len()), n, TONNE, room, false);
            goods.push(json!({ "Island": name, "Good": good, "Amount": n, "Room": room }));
        }
    }
    view.insert("Goods".into(), goods.into());
    if s.places.is_empty() {
        return Err(problem!(Nothing, "nothing in this save can be changed").into());
    }
    let backend = Anno { save: Arc::new(d.to_vec()), files, places: s.places };
    Ok(TreeDoc::new(view.into(), s.editable, if new { KIND_2070 } else { KIND_1404 }, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes a tree from (depth, name, value). A value of None is an empty one.
    fn tree(nodes: &[(usize, &str, Option<&str>)]) -> Vec<u8> {
        let mut names: Vec<&str> = vec![];
        let (mut d, mut open) = (b"BIN ".to_vec(), 0);
        let end = |d: &mut Vec<u8>| d.extend(END.to_le_bytes());
        for (depth, name, value) in nodes {
            (*depth..open).for_each(|_| end(&mut d));
            open = depth + 1;
            let id = names.iter().position(|n| n == name).unwrap_or(names.len());
            if id == names.len() {
                names.push(name);
            }
            d.extend((id as u32 + 1).to_le_bytes());
            match value {
                Some(text) if name.starts_with("m_CityName") => {
                    let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
                    d.extend((wide.len() as u32).to_le_bytes());
                    d.extend(wide);
                }
                Some(text) => {
                    end(&mut d);
                    d.extend(text.bytes().chain([0]));
                }
                None => d.extend([0; 4]),
            }
        }
        (0..open).for_each(|_| end(&mut d));
        d.extend(b"MAP ");
        d.extend((names.len() as u32).to_le_bytes());
        for (i, name) in names.iter().enumerate() {
            d.push(name.len() as u8 + 1);
            d.extend(name.bytes().chain([0]));
            d.extend((i as u32 + 1).to_le_bytes());
        }
        d
    }

    fn archive(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut d: Vec<u8> = MAGIC.bytes().flat_map(|b| [b, 0]).collect();
        d.resize(HEAD, 0);
        let mut link = HEAD - 4;
        for (name, body) in files {
            let start = d.len();
            d.extend(body);
            let mut entry: Vec<u8> = name.bytes().flat_map(|b| [b, 0]).collect();
            entry.resize(520, 0);
            for n in [start, body.len(), body.len(), 0, 0, 0, 1, ENTRY, ENTRY, 0] {
                entry.extend((n as u32).to_le_bytes());
            }
            d.extend(entry);
            let end = d.len() as u32;
            d[link..link + 4].copy_from_slice(&(end - BLOCK as u32).to_le_bytes());
            link = end as usize - 4;
            d[link..].copy_from_slice(&end.to_le_bytes());
        }
        d
    }

    fn old() -> Vec<u8> {
        let save = tree(&[
            (0, "WorldConfig", None),
            (1, "m_GameEngine", None),
            (2, "m_Players", None),
            (3, "i", None),
            (4, "m_PlayerID", Some("0")),
            (4, "m_Resource", None),
            (5, "i", Some("5121500")),
            (5, "i", Some("2048")),
            (5, "i", Some("1024")),
            (3, "i", None),
            (4, "m_PlayerID", Some("1")),
            (4, "m_Resource", None),
            (5, "i", Some("77")),
            (2, "m_CurPlayerID", Some("0")),
            (2, "m_WorldManager", None),
            (3, "m_isProductKnown", None),
            (4, "NoProduct", Some("0")),
            (4, "Wood", Some("1")),
            (4, "SaltFish", Some("1")),
            (3, "Island_0", None),
            (4, "m_CityName0", Some("Köln")),
            (4, "Warehouse0", None),
            (5, "m_storage", Some("60999")),
            (5, "m_PlayerID", Some("0")),
            (5, "m_productsMap", None),
            (6, "k", Some("1")),
            (6, "v", Some("40999")),
            (6, "k", Some("2")),
            (6, "v", Some("70500")),
            (4, "Warehouse1", None),
            (5, "m_storage", Some("999")),
            (5, "m_PlayerID", Some("1")),
            (5, "m_productsMap", None),
            (6, "k", Some("1")),
            (6, "v", Some("3000")),
        ]);
        let stats = b"<GameStats><GoldAmount>5001</GoldAmount>\r\n</GameStats>".to_vec();
        archive(&[("game2.xml", b"<a>".to_vec()), ("stats.xml", stats), ("save.sww", pack(&save).unwrap()), ("preview.jpg", vec![7; 9])])
    }

    fn file(d: &[u8], name: &str) -> Vec<u8> {
        d[files(d).unwrap().into_iter().find(|(n, _)| n == name).unwrap().1].to_vec()
    }

    #[test]
    fn changes_gold_and_goods() {
        let d = old();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_1404);
        assert_eq!(doc.view["Money"], json!({ "Gold": 5001, "Honour": 2 }));
        assert_eq!(
            doc.view["Goods"],
            json!([
                { "Island": "Köln", "Good": "Salt fish", "Amount": 70, "Room": 70 },
                { "Island": "Köln", "Good": "Wood", "Amount": 40, "Room": 70 },
            ])
        );
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Goods/1/Amount", json!(71)).is_err());
        assert!(doc.set("/Money/Honour", json!(-1)).is_err());
        doc.set("/Money/Gold", json!(1_000_000)).unwrap();
        doc.set("/Goods/1/Amount", json!(9)).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view["Money"], json!({ "Gold": 1_000_000, "Honour": 2 }));
        assert_eq!(back.view["Goods"][1]["Amount"], 9);
        assert_eq!(back.view["Goods"][0]["Amount"], 70);
        assert_eq!(file(&out, "stats.xml"), b"<GameStats><GoldAmount>1000000</GoldAmount>\r\n</GameStats>");
        for name in ["game2.xml", "preview.jpg"] {
            assert_eq!(file(&out, name), file(&d, name));
        }
        // What was not changed keeps its parts below a tonne.
        let tree = unpack(&file(&out, "save.sww")).unwrap();
        assert!(tree.windows(6).any(|w| w == b"70500\0"));
        assert!(!tree.windows(6).any(|w| w == b"40999\0"));
    }

    #[test]
    fn reads_the_later_game() {
        let save = tree(&[
            (0, "SaveGame", None),
            (1, "WorldConfig", None),
            (2, "Islands", None),
            (3, "v", None),
            (4, "m_CityName", None),
            (5, "k", Some("0")),
            (4, "Warehouse0", None),
            (5, "m_storage", Some("50999")),
            (5, "m_PlayerID", Some("0")),
            (5, "m_productsMap", None),
            (6, "RawOil", Some("12000")),
            (1, "m_GameEngine", None),
            (2, "m_Players", None),
            (3, "i", None),
            (4, "m_PlayerID", Some("0")),
            (4, "m_Resource", None),
            (5, "Credits", Some("102400")),
            (5, "Licences", Some("10240")),
            (2, "m_CurPlayerID", Some("0")),
        ]);
        let stats = tree(&[(0, "GameStats", None), (1, "GoldAmount", Some("100"))]);
        let d = archive(&[("save.sww", pack(&save).unwrap()), ("stats.xml", pack(&stats).unwrap())]);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_2070);
        assert_eq!(doc.view["Goods"], json!([{ "Island": "#0", "Good": "Raw oil", "Amount": 12, "Room": 50 }]));
        doc.set("/Money/Credits", json!(2_000_000)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Money"], json!({ "Credits": 2_000_000, "Licences": 10 }));
        assert!(unpack(&file(&out, "stats.xml")).unwrap().windows(8).any(|w| w == b"2000000\0"));
    }

    #[test]
    fn refuses_broken_archives() {
        let d = old();
        for cut in [HEAD, d.len() - 1, d.len() / 2] {
            assert!(!looks(&d[..cut]));
        }
        let mut bad = d.clone();
        let at = files(&d).unwrap()[2].1.start + 4;
        bad[at] ^= 1;
        assert!(looks(&bad) && parse(&bad).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("old", &old(), 30);
    }
}
