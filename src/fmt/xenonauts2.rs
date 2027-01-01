//! Xenonauts 2 saves (`user_*.json`). The JSON holds the picture and, as Base64 of gzip, the
//! world (see `framed`): a tree written by Odin Serializer, one of whose lists has a table per
//! kind of value. A table lists its different values and, for each of them, the numbers of the
//! things that have it, so two soldiers with 60 strength share one entry. Changing one soldier
//! takes them out of the shared entry and gives them one of their own.

use super::bytes::u32_at;
use crate::i18n::tx;
use crate::tree::{child, unique_key, Backend, TreeDoc};
use base64::{engine::general_purpose::STANDARD, Engine};
use memchr::memmem::{find, rfind};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Xenonauts 2 save";
const FIELD: &[u8] = b"\"worldData\":\"";
const WORLD_LIMIT: usize = 512 << 20;

/// A 32-bit float holds every whole number up to here.
const WHOLE: f64 = 16_777_216.0;
const FUNDS: &str = tx("Funds");
const POINTS: &str = tx("Operation points");
const REGIONS: &str = tx("Regions");
const SOLDIERS: &str = tx("Soldiers");
const STATS: [(&str, &str); 6] = [
    (tx("Time units"), TIME),
    (tx("Hit points"), FULL_HP),
    (tx("Accuracy"), "Xenonauts.Common.Stats.Accuracy"),
    (tx("Strength"), "Xenonauts.Common.Stats.Strength"),
    (tx("Reflexes"), "Xenonauts.Common.Stats.Reflexes"),
    (tx("Bravery"), "Xenonauts.Common.Stats.Bravery"),
];
const TIME: &str = "Xenonauts.Common.Stats.TimeUnits";
const HP: &str = "Xenonauts.Common.Stats.HitPoints";
const FULL_HP: &str = "Common.Components.UnmodifiedHitPoints";
const CASH: &str = "Xenonauts.Strategy.Components.Cash";
const OPERATIONS: &str = "Strategy.Components.Ranges.OperationPoints";
const RELATIONS: &str = "Xenonauts.Strategy.Components.RegionalRelations";
const RANK: &str = "Xenonauts.Common.Components.Combatant.Rank";
const NAME: &str = "Common.Components.NameComponent";

/// Splits the file into what is in front of the world, the world, and the rest.
pub fn open(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    rfind(&d[d.len().saturating_sub(200)..], b"\"Common.Content.DataStructures.SaveGame\"")?;
    let at = rfind(d, FIELD)? + FIELD.len();
    let end = at + memchr::memchr(b'"', &d[at..])?;
    let world = super::zlib::ungzip_up_to(&STANDARD.decode(&d[at..end]).ok()?, WORLD_LIMIT)?;
    Some((d[..at].to_vec(), world, d[end..].to_vec()))
}

pub fn pack(parts: &(Vec<u8>, Vec<u8>), world: &[u8]) -> Vec<u8> {
    [&parts.0[..], STANDARD.encode(super::zlib::gzip(world, 6)).as_bytes(), &parts.1].concat()
}

/// One entry of the tree.
struct Token {
    kind: u8,
    name: Range<usize>,
    /// Where the value is, without its length.
    value: Range<usize>,
    end: usize,
}

const START: u8 = 6;
const END: u8 = 7;
const LONG: u8 = 28;

fn text(d: &[u8], at: usize) -> Option<Range<usize>> {
    let n = u32_at(d, at + 1)? as usize;
    let from = at + 5;
    let to = from.checked_add(if *d.get(at)? == 0 { n } else { n.checked_mul(2)? })?;
    (to <= d.len()).then_some(from..to)
}

fn token(d: &[u8], at: usize) -> Option<Token> {
    let kind = *d.get(at)?;
    let mut p = at + 1;
    let named = match kind {
        1 | 3 | 50 => true,
        9..=46 => kind % 2 == 1,
        _ => false,
    };
    let name = if named { text(d, p)? } else { p..p };
    p = name.end;
    let value = match kind {
        1..=4 => {
            let t = *d.get(p)?;
            p = match t {
                46 => p + 1,
                47 => text(d, p + 5)?.end,
                48 => p + 5,
                _ => return None,
            };
            p..p + if kind < 3 { 4 } else { 0 }
        }
        5 | END | 49 => p..p,
        START => p..p + 8,
        8 => {
            let bytes = (u32_at(d, p)? as usize).checked_mul(u32_at(d, p + 4)? as usize)?;
            p + 8..(p + 8).checked_add(bytes)?
        }
        15..=18 | 43 | 44 => p..p + 1,
        19..=22 | 37 | 38 => p..p + 2,
        9..=12 | 23..=26 | 31 | 32 => p..p + 4,
        27..=30 | 33 | 34 => p..p + 8,
        13 | 14 | 35 | 36 | 41 | 42 => p..p + 16,
        39 | 40 | 50 | 51 => text(d, p)?,
        45 | 46 => p..p,
        _ => return None,
    };
    (value.end <= d.len()).then(|| Token { kind, name, end: value.end, value })
}

/// The end of the entry that starts here, with everything inside it.
fn skip(d: &[u8], mut at: usize) -> Option<usize> {
    let mut depth = 0usize;
    loop {
        let t = token(d, at)?;
        at = t.end;
        match t.kind {
            1..=4 | START => depth += 1,
            5 | END => depth = depth.checked_sub(1)?,
            49 => return None,
            _ => {}
        }
        if depth == 0 {
            return Some(at);
        }
    }
}

fn is(d: &[u8], at: &Range<usize>, want: &str) -> bool {
    let b = &d[at.clone()];
    b == want.as_bytes() || (b.len() == want.len() * 2 && b.chunks_exact(2).zip(want.bytes()).all(|(c, w)| c == [w, 0]))
}

fn string(d: &[u8], t: &Token) -> Option<String> {
    let b = &d[t.value.clone()];
    // The byte in front of the length says how wide the letters are.
    if d[t.value.start.checked_sub(5)?] == 0 {
        return Some(b.iter().map(|c| char::from(*c)).collect());
    }
    String::from_utf16(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).ok()
}

/// The table of one kind of value.
#[derive(Clone, Debug)]
struct Table {
    /// Where the list of owners and the list of values are.
    owners_at: Range<usize>,
    values_at: Range<usize>,
    owners: Vec<Vec<i64>>,
    values: Vec<Range<usize>>,
}

/// The entries of the list that starts here.
fn entries(d: &[u8], at: usize) -> Option<(Vec<Range<usize>>, usize)> {
    let head = token(d, at)?;
    if head.kind != START {
        return None;
    }
    let (mut out, mut p) = (vec![], head.end);
    while *d.get(p)? != END {
        let end = skip(d, p)?;
        out.push(p..end);
        p = end;
    }
    (out.len() as i64 == i64::from_le_bytes(d[head.value].try_into().ok()?)).then_some((out, p + 1))
}

fn start(count: usize, out: &mut Vec<u8>) {
    out.push(START);
    out.extend((count as i64).to_le_bytes());
}

/// The owners of each value, from the lowest number on: the first in full, then how much
/// higher each one is.
fn write_owners(owners: &[Vec<i64>]) -> Vec<u8> {
    let mut out = vec![];
    start(owners.len(), &mut out);
    for list in owners {
        start(list.len(), &mut out);
        let mut last = 0;
        for n in list {
            out.push(LONG);
            out.extend((n - last).to_le_bytes());
            last = *n;
        }
        out.push(END);
    }
    out.push(END);
    out
}

impl Table {
    fn read(d: &[u8], owners_at: Range<usize>, values_at: Range<usize>) -> Option<Table> {
        let mut owners = vec![];
        for list in entries(d, owners_at.start)?.0 {
            let mut last = 0i64;
            let mut all = vec![];
            for n in entries(d, list.start)?.0 {
                let t = token(d, n.start).filter(|t| t.kind == LONG)?;
                last = last.checked_add(i64::from_le_bytes(d[t.value].try_into().ok()?))?;
                all.push(last);
            }
            owners.push(all);
        }
        let values = entries(d, values_at.start)?.0;
        (values.len() == owners.len() && write_owners(&owners) == d[owners_at.clone()]).then_some(Table { owners_at, values_at, owners, values })
    }

    fn of(&self, who: i64) -> Option<usize> {
        self.owners.iter().position(|l| l.binary_search(&who).is_ok())
    }
}

/// A second copy of an entry. The first one of its type says the type's name and number, and all
/// later ones only the number, so the copy does as well. `None` for a thing with a number of its
/// own, which can't be there twice.
fn copy(entry: &[u8]) -> Option<Vec<u8>> {
    let (mut out, mut p) = (vec![], 0);
    while p < entry.len() {
        let t = token(entry, p)?;
        let class = t.name.end;
        match t.kind {
            1 | 2 => return None,
            3 | 4 if entry[class] == 47 => {
                out.extend(&entry[p..class]);
                out.push(48);
                out.extend(&entry[class + 1..class + 5]);
            }
            _ => out.extend(&entry[p..t.end]),
        }
        p = t.end;
    }
    Some(out)
}

/// Where a number of an entry like `_min`, `_val`, `_max` is.
fn number_at(d: &[u8], entry: &Range<usize>, name: &str) -> Option<Range<usize>> {
    let mut p = token(d, entry.start).filter(|t| matches!(t.kind, 1..=4))?.end;
    while p < entry.end && d[p] != 5 {
        let t = token(d, p)?;
        if matches!(t.kind, 31 | 33) && is(d, &t.name, name) {
            return Some(t.value);
        }
        p = skip(d, p)?;
    }
    None
}

fn number(d: &[u8], at: Range<usize>) -> f64 {
    let b = &d[at];
    match b.try_into() {
        Ok(b) => f64::from(f32::from_le_bytes(b)),
        Err(_) => f64::from_le_bytes(b.try_into().unwrap_or_default()),
    }
}

fn put(d: &mut [u8], at: Range<usize>, v: f64) {
    if at.len() == 4 {
        d[at].copy_from_slice(&(v as f32).to_le_bytes());
    } else {
        d[at].copy_from_slice(&v.to_le_bytes());
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// Only the value.
    Value,
    /// The value and its highest, which are the same for this one.
    Both,
    /// The full hit points. What a wounded soldier has left moves by as much.
    Health,
}

#[derive(Clone, Debug)]
struct Leaf {
    who: i64,
    table: &'static str,
    way: Way,
    least: f64,
    most: f64,
}

#[derive(Clone, Debug)]
struct World {
    data: Arc<Vec<u8>>,
    tables: Arc<HashMap<&'static str, Table>>,
    leaves: Vec<Leaf>,
}

/// The new value and, if it changes too, the new highest.
type Change = (f64, Option<f64>);

impl World {
    fn value(&self, table: &str, who: i64, name: &str) -> Option<f64> {
        let t = self.tables.get(table)?;
        Some(number(&self.data, number_at(&self.data, &t.values[t.of(who)?], name)?))
    }
}

fn shown(v: f64) -> Value {
    if v.fract() == 0.0 { Value::from(v as i64) } else { Value::from(v) }
}

impl Backend for World {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut todo: BTreeMap<&str, BTreeMap<i64, Change>> = BTreeMap::new();
        for (i, v) in changes {
            let leaf = &self.leaves[*i];
            let v = v.as_f64().ok_or(problem!(Number))?;
            let own = match leaf.way {
                Way::Value => (v, None),
                Way::Both | Way::Health => (v, Some(v)),
            };
            todo.entry(leaf.table).or_default().insert(leaf.who, own);
            if leaf.way == Way::Health {
                let lost = self.value(FULL_HP, leaf.who, "_val").zip(self.value(HP, leaf.who, "_val")).map_or(0.0, |(full, left)| full - left);
                let left = (v - lost).max(1.0);
                todo.entry(HP).or_default().insert(leaf.who, (left, Some(left)));
            }
        }
        let mut cuts: Vec<(Range<usize>, Vec<u8>)> = vec![];
        for (name, all) in todo {
            let table = self.tables.get(name).ok_or(problem!(Lost, "a list of this save is missing"))?;
            let mut owners = table.owners.clone();
            let mut values: Vec<Vec<u8>> = table.values.iter().map(|r| self.data[r.clone()].to_vec()).collect();
            for (who, (v, most)) in all {
                let at = table.of(who).ok_or(problem!(Lost, "a value of this save is missing"))?;
                let mut entry = self.data[table.values[at].clone()].to_vec();
                let whole = 0..entry.len();
                put(&mut entry, number_at(&self.data[table.values[at].clone()], &whole, "_val").ok_or(problem!(Lost, "a value of this save is missing"))?, v);
                if let Some(most) = most {
                    let to = number_at(&entry, &whole, "_max").ok_or(problem!(Lost, "a value of this save is missing"))?;
                    put(&mut entry, to, most);
                }
                if owners[at].len() == 1 {
                    values[at] = entry;
                } else {
                    owners[at].retain(|n| *n != who);
                    owners.push(vec![who]);
                    values.push(copy(&entry).ok_or("this value can't be split from the others that share it")?);
                }
            }
            let mut list = vec![];
            start(values.len(), &mut list);
            list.extend(values.concat());
            list.push(END);
            cuts.push((table.owners_at.clone(), write_owners(&owners)));
            cuts.push((table.values_at.clone(), list));
        }
        cuts.sort_by_key(|(r, _)| r.start);
        let (mut out, mut at) = (Vec::with_capacity(self.data.len() + 4096), 0);
        for (r, new) in cuts {
            out.extend_from_slice(&self.data[at..r.start]);
            out.extend(new);
            at = r.end;
        }
        out.extend_from_slice(&self.data[at..]);
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let leaf = &self.leaves[leaf];
        match v.as_f64() {
            Some(n) if n.fract() == 0.0 && (leaf.least..=leaf.most).contains(&n) => Ok(()),
            _ => Err(format!("this must be a whole number from {} to {}", leaf.least, leaf.most)),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn wide(s: &str) -> Vec<u8> {
    s.bytes().flat_map(|b| [b, 0]).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[2, 47, 0, 0, 0, 0]) && find(&d[..d.len().min(128)], &wide("FullSerializer.fsData")).is_some() && find(&d[..d.len().min(4096)], &wide("ComponentIDs")).is_some()
}

/// The tables this screen needs, by the kind of value they hold.
fn tables(d: &[u8]) -> Option<HashMap<&'static str, Table>> {
    let wanted: Vec<&'static str> = STATS.iter().map(|s| s.1).chain([HP, CASH, OPERATIONS, RELATIONS, RANK, NAME]).collect();
    let mut out = HashMap::new();
    let (mut p, mut owners, mut values) = (0, None, None);
    loop {
        let t = token(d, p)?;
        p = t.end;
        match t.kind {
            49 => return Some(out),
            1 | 3 if is(d, &t.name, "ComponentIndicesV2") || is(d, &t.name, "ComponentAliases") => {
                let end = skip(d, p)?;
                let slot = if is(d, &t.name, "ComponentAliases") { &mut values } else { &mut owners };
                *slot = Some(p..end);
                p = end;
            }
            39 if is(d, &t.name, "DEBUG_TYPE") => {
                if let (Some(name), Some(o), Some(v)) = (wanted.iter().find(|w| is(d, &t.value, w)), owners.take(), values.take()) {
                    out.insert(*name, Table::read(d, o, v)?);
                }
            }
            _ => {}
        }
        if p >= d.len() {
            return Some(out);
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let tables = tables(d).ok_or(problem!(Layout, "this save has a list the editor doesn't know"))?;
    let mut world = World { data: Arc::new(d.to_vec()), tables: Arc::new(tables), leaves: vec![] };
    let word = |table: &str, who: i64| -> Option<String> {
        let t = world.tables.get(table)?;
        string(d, &token(d, t.values[t.of(who)?].start).filter(|t| t.kind == 40)?)
    };
    let owners = |table: &str| -> Vec<i64> {
        let mut all: Vec<i64> = world.tables.get(table).map(|t| t.owners.concat()).unwrap_or_default();
        all.sort_unstable();
        all
    };
    let mut leaves: Vec<(String, Leaf)> = vec![];
    let mut view = Map::new();
    // Costs and rewards are of the same kind: the first may go below zero, the others are full.
    let funds: Vec<i64> = owners(CASH).into_iter().filter(|w| world.value(CASH, *w, "_min") == Some(0.0) && world.value(CASH, *w, "_max").is_some_and(|m| m > 1e9)).collect();
    if let ([who], Some(v)) = (&funds[..], funds.first().and_then(|w| world.value(CASH, *w, "_val"))) {
        view.insert(FUNDS.into(), shown(v));
        leaves.push((child("", FUNDS), Leaf { who: *who, table: CASH, way: Way::Value, least: 0.0, most: WHOLE }));
    }
    if let [who] = owners(OPERATIONS)[..] {
        if let Some(v) = world.value(OPERATIONS, who, "_val") {
            view.insert(POINTS.into(), shown(v));
            leaves.push((child("", POINTS), Leaf { who, table: OPERATIONS, way: Way::Value, least: 0.0, most: WHOLE }));
        }
    }
    let mut regions = Map::new();
    for who in owners(RELATIONS) {
        if let (Some(name), Some(v)) = (word(NAME, who), world.value(RELATIONS, who, "_val")) {
            if !regions.contains_key(&name) {
                leaves.push((child(&child("", REGIONS), &name), Leaf { who, table: RELATIONS, way: Way::Value, least: 0.0, most: v.max(100.0) }));
                regions.insert(name, shown(v));
            }
        }
    }
    view.insert(REGIONS.into(), Value::Object(regions));
    let mut soldiers = Map::new();
    for who in owners(RANK) {
        let Some(name) = word(NAME, who) else { continue };
        let name = unique_key(&soldiers, &name);
        let mut one = Map::new();
        if let Some(rank) = word(RANK, who) {
            one.insert(tx("Rank").into(), rank.into());
        }
        for (label, table) in STATS {
            let Some(v) = world.value(table, who, "_val") else { continue };
            let way = match table {
                FULL_HP => Way::Health,
                // This one's highest is the value itself, so both change.
                TIME => Way::Both,
                _ => Way::Value,
            };
            one.insert(label.into(), shown(v));
            leaves.push((child(&child(&child("", SOLDIERS), &name), label), Leaf { who, table, way, least: 1.0, most: v.max(100.0) }));
        }
        soldiers.insert(name, Value::Object(one));
    }
    if view.is_empty() || soldiers.is_empty() {
        return Err(problem!(Missing, "no soldiers in this save").into());
    }
    view.insert(SOLDIERS.into(), Value::Object(soldiers));
    let editable: HashMap<String, usize> = leaves.iter().enumerate().map(|(i, (p, _))| (p.clone(), i)).collect();
    world.leaves = leaves.into_iter().map(|l| l.1).collect();
    Ok(TreeDoc::new(Value::Object(view), editable, KIND, Box::new(world)).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn word(s: &str) -> Vec<u8> {
        let units: Vec<u16> = s.encode_utf16().collect();
        [vec![1], (units.len() as u32).to_le_bytes().to_vec(), units.iter().flat_map(|u| u.to_le_bytes()).collect()].concat()
    }

    fn list(all: Vec<Vec<u8>>) -> Vec<u8> {
        let mut out = vec![];
        start(all.len(), &mut out);
        out.extend(all.concat());
        out.push(END);
        out
    }

    fn range(least: f32, v: f32, most: f32) -> Vec<u8> {
        let one = |name: &str, v: f32| [vec![31], word(name), v.to_le_bytes().to_vec()].concat();
        [vec![4, 46], one("_min", least), one("_val", v), one("_max", most), vec![5]].concat()
    }

    /// The first of its type in the file, with the type's name.
    fn first(r: &[u8]) -> Vec<u8> {
        [&[4, 47, 9, 0, 0, 0][..], &word("Range"), &r[2..]].concat()
    }

    fn table(name: &str, owners: &[Vec<i64>], values: Vec<Vec<u8>>) -> Vec<u8> {
        [
            vec![4, 46, 1],
            word("ComponentIndicesV2"),
            vec![46, 1, 0, 0, 0],
            write_owners(owners),
            vec![5, 1],
            word("ComponentAliases"),
            vec![46, 2, 0, 0, 0],
            list(values),
            vec![5, 39],
            word("DEBUG_TYPE"),
            word(name),
            vec![5],
        ]
        .concat()
    }

    fn save() -> Vec<u8> {
        let same = |name: &str, v: f32| table(name, &[vec![7, 9]], vec![range(0.0, v, 100.0)]);
        let world = [
            [vec![2, 47, 0, 0, 0, 0], word("FullSerializer.fsData, Assembly-CSharp-firstpass"), vec![0, 0, 0, 0, 1], word("ComponentIDs"), vec![46, 3, 0, 0, 0, 5]].concat(),
            table(CASH, &[vec![3], vec![7, 9]], vec![range(0.0, 2_981_140.0, 2_147_483_900.0), range(-2_147_483_600.0, 20_000.0, 2_147_483_600.0)]),
            table(OPERATIONS, &[vec![4]], vec![range(-999.0, 113.55, 999.0)]),
            table(RELATIONS, &[vec![5]], vec![range(0.0, 55.0, f32::MAX)]),
            table(NAME, &[vec![5], vec![7], vec![9]], ["Europe", "Eva Durand", "Caleb Price"].map(|s| [vec![40], word(s)].concat()).to_vec()),
            table(RANK, &[vec![7], vec![9]], ["captain", "major"].map(|s| [vec![40], word(s)].concat()).to_vec()),
            table(TIME, &[vec![7, 9]], vec![first(&range(0.0, 72.0, 72.0))]),
            table(FULL_HP, &[vec![7], vec![9]], vec![range(0.0, 60.0, 60.0), range(0.0, 75.0, 75.0)]),
            table(HP, &[vec![7], vec![9]], vec![range(0.0, 45.0, 45.0), range(0.0, 75.0, 75.0)]),
            same(STATS[2].1, 68.0),
            same(STATS[3].1, 75.0),
            same(STATS[4].1, 65.0),
            same(STATS[5].1, 66.0),
            vec![5, 49],
        ]
        .concat();
        let parts = (b"\xef\xbb\xbf{\"version\":\"0.1.0\",\"asset\":{\"name\":\"Day 110\",\"worldData\":\"".to_vec(), b"\",\"$type\":\"Common.Content.DataStructures.SaveGame\"}}".to_vec());
        pack(&parts, &world)
    }

    fn world(file: &[u8]) -> TreeDoc {
        let (_, world, _) = open(file).unwrap();
        assert!(looks(&world));
        parse(&world).unwrap()
    }

    #[test]
    fn one_soldier_leaves_a_shared_value() {
        let mut t = world(&save());
        assert_eq!(t.view["Funds"], 2_981_140);
        assert_eq!(t.view["Regions"], json!({"Europe": 55}));
        assert_eq!(t.view["Soldiers"]["Eva Durand"], json!({"Rank": "captain", "Time units": 72, "Hit points": 60, "Accuracy": 68, "Strength": 75, "Reflexes": 65, "Bravery": 66}));
        let before = t.to_bytes().unwrap();
        t.set("/Funds", 5_000_000.into()).unwrap();
        t.set("/Soldiers/Eva Durand/Strength", 99.into()).unwrap();
        t.set("/Soldiers/Eva Durand/Time units", 80.into()).unwrap();
        t.set("/Soldiers/Eva Durand/Hit points", 90.into()).unwrap();
        assert!(t.set("/Soldiers/Eva Durand/Bravery", 101.into()).is_err());
        let out = t.to_bytes().unwrap();
        assert_ne!(out, before);
        let new = parse(&out).unwrap();
        assert_eq!(new.view["Funds"], 5_000_000);
        assert_eq!((&new.view["Soldiers"]["Eva Durand"]["Strength"], &new.view["Soldiers"]["Caleb Price"]["Strength"]), (&json!(99), &json!(75)));
        let all = tables(&out).unwrap();
        let value = |name: &str, who: i64, what: &str| number(&out, number_at(&out, &all[name].values[all[name].of(who).unwrap()], what).unwrap());
        // Wounds stay: 15 points short before, 15 points short after.
        assert_eq!((value(HP, 7, "_val"), value(HP, 7, "_max"), value(HP, 9, "_val")), (75.0, 75.0, 75.0));
        assert_eq!((value(TIME, 7, "_max"), value(TIME, 9, "_max")), (80.0, 72.0));
        // The type is named once, and the split value only gives its number.
        let types = |d: &[u8]| memchr::memmem::find_iter(d, &word("Range")).count();
        assert_eq!((types(&out), &out[all[TIME].values[1].start..][..6]), (1, &[4, 48, 9, 0, 0, 0][..]));
        assert_eq!(all[STATS[3].1].owners, [vec![9], vec![7]]);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("user_day_110.json", &save(), 60);
    }
}
