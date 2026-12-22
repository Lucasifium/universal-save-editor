//! Sid Meier's Civilization VII saves (`.Civ7Save`): a `CIV7` header (which names the leaders),
//! the game as one zlib stream cut into chunks that each start with their length, and a footer.
//!
//! The container is as in civ7-save-editor (iqqmuT, MIT); the header's chunks, their markers and
//! the player slots as in civ7-save-parser (playyourdamnturn.com, MIT).
//!
//! The unpacked form is `CV7U`, the header's length (u32), the header, then the game data.

use super::civ6::pretty;
use crate::tree::{Backend, Patches, TreeDoc};
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "Civilization VII save";
const START: [u8; 6] = [0, 0, 1, 0, 0x78, 0x9c];
/// The tables that hold them, and the column of the amount.
const GOLD: ([u8; 4], [u8; 4]) = ([0x99, 0xab, 0x4d, 0xd3], [0x6f, 0x38, 0x34, 0x5b]);
const INFLUENCE: ([u8; 4], [u8; 4]) = ([0x0f, 0x61, 0x74, 0x7d], [0x75, 0x05, 0x16, 0x74]);
/// The header's records of the players, by slot.
const SLOTS: [[u8; 4]; 12] = [
    [0xb8, 0x61, 0xf0, 0xf4],
    [0x2e, 0x51, 0xf7, 0x83],
    [0x94, 0x00, 0xfe, 0x1a],
    [0x02, 0x30, 0xf9, 0x6d],
    [0xa1, 0xa5, 0x9d, 0xf3],
    [0x37, 0x95, 0x9a, 0x84],
    [0x8d, 0xc4, 0x93, 0x1d],
    [0x1b, 0xf4, 0x94, 0x6a],
    [0x8a, 0xe9, 0x2b, 0xfa],
    [0x1c, 0xd9, 0x2c, 0x8d],
    [0x32, 0xca, 0x8c, 0xfa],
    [0xa4, 0xfa, 0x8b, 0x8d],
];
const LEADER: [u8; 4] = [0x0f, 0xfb, 0x8c, 0xc1];
const CIVILIZATION: [u8; 4] = [0x76, 0x97, 0x40, 0xde];
const LEVEL: [u8; 4] = [0x7a, 0x9c, 0xa0, 0x19];
const PLAYED_BY: [u8; 4] = [0xd4, 0x5f, 0x83, 0x28];
const ALIVE: [u8; 4] = [0x0e, 0xed, 0x6e, 0x29];
const TURN: [u8; 4] = [0x9d, 0x2c, 0xe6, 0xbd];
const AGE: [u8; 4] = [0x84, 0x84, 0xc6, 0xd0];
const SPEED: [u8; 4] = [0x99, 0xb0, 0xd9, 0x05];
const MAP_SIZE: [u8; 4] = [0x40, 0x5c, 0x83, 0x0b];
const DIFFICULTY: [u8; 4] = [0xa8, 0x16, 0xb4, 0x7f];
const TAG: &[u8; 4] = b"CV7U";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    /// The bytes after the last chunk, starting with the zero-length chunk marker.
    pub footer: Vec<u8>,
    pub chunk: u32,
}

fn find(h: &[u8], n: &[u8], from: usize) -> Option<usize> {
    h.get(from..)?.windows(n.len()).position(|w| w == n).map(|p| p + from)
}

fn u32le(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

pub fn open(d: &[u8]) -> Option<(Info, Vec<u8>)> {
    if !d.starts_with(b"CIV7") {
        return None;
    }
    let start = find(d, &START, 0)?;
    let rest = &d[start..];
    let mut pos = 0;
    let chunk = u32le(rest, 0)?;
    let mut comp = Vec::new();
    let mut size = chunk;
    pos += 4;
    while size > 1 {
        comp.extend_from_slice(rest.get(pos..pos + size as usize)?);
        pos += size as usize;
        size = u32le(rest, pos)?;
        pos += 4;
    }
    pos -= 4;
    let mut z = Decompress::new(true);
    let mut body: Vec<u8> = Vec::with_capacity(comp.len() * 4);
    let mut consumed = 0usize;
    loop {
        if body.capacity() - body.len() < 1 << 20 {
            body.reserve(1 << 22);
        }
        let before_in = z.total_in();
        let before_out = z.total_out();
        z.decompress_vec(&comp[consumed..], &mut body, FlushDecompress::Sync).ok()?;
        consumed += (z.total_in() - before_in) as usize;
        if consumed >= comp.len() || (z.total_in() == before_in && z.total_out() == before_out) {
            break;
        }
    }
    let mut out = TAG.to_vec();
    out.extend_from_slice(&(start as u32).to_le_bytes());
    out.extend_from_slice(&d[..start]);
    out.extend_from_slice(&body);
    Some((Info { footer: rest[pos..].to_vec(), chunk }, out))
}

pub fn pack(info: &Info, data: &[u8]) -> Result<Vec<u8>, String> {
    if !data.starts_with(TAG) {
        return Err("Not an unpacked Civilization VII save".into());
    }
    let hl = u32le(data, 4).ok_or("short")? as usize;
    let header = data.get(8..8 + hl).ok_or("short")?;
    let body = &data[8 + hl..];
    let mut z = Compress::new(Compression::default(), true);
    let mut comp: Vec<u8> = Vec::with_capacity(body.len() / 2 + 1024);
    loop {
        comp.reserve(1 << 20);
        z.compress_vec(&body[z.total_in() as usize..], &mut comp, FlushCompress::Sync).map_err(|e| e.to_string())?;
        if z.total_in() as usize >= body.len() && comp.len() < comp.capacity() {
            break;
        }
    }
    let mut out = header.to_vec();
    let size = info.chunk.max(2) as usize;
    let mut at = 0;
    while at + size < comp.len() {
        out.extend_from_slice(&(size as u32).to_le_bytes());
        out.extend_from_slice(&comp[at..at + size]);
        at += size;
    }
    out.extend_from_slice(&((comp.len() - at) as u32).to_le_bytes());
    out.extend_from_slice(&comp[at..]);
    out.extend_from_slice(&info.footer);
    Ok(out)
}

/// Whole numbers as the game shows them, from 24.8 fixed point.
fn whole(b: &[u8], at: usize) -> Option<i64> {
    let v = u32le(b, at)? as i32;
    Some(((v >> 8) + i32::from(v & 0xff == 0xff)) as i64)
}

/// The most that can be typed in: the game keeps up to 8,388,607, and income is added on top.
const MAX: i64 = 8_000_000;

#[derive(Clone, Debug)]
struct Civ7Backend {
    raw: Vec<u8>,
    /// Offset in `raw` of each editable value.
    at: Vec<usize>,
}

impl Backend for Civ7Backend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            self.check(*id, v)?;
            let n = v.as_i64().ok_or("Gold and influence are whole numbers")?;
            p.add(self.at[*id], self.at[*id] + 4, ((n as i32) << 8).to_le_bytes().to_vec());
        }
        p.apply(&self.raw)
    }
    fn check(&self, _leaf: usize, v: &Value) -> Result<(), String> {
        match v.as_i64() {
            Some(n) if (0..=MAX).contains(&n) => Ok(()),
            _ => Err("Must be a whole number between 0 and 8000000".into()),
        }
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// One field of the header: its name's hash, its type and where its content starts and ends.
#[derive(Clone, Debug)]
struct Chunk {
    marker: [u8; 4],
    kind: u32,
    data: usize,
    end: usize,
}

/// The chunk at `at`; items of a list have no marker of their own.
fn chunk(h: &[u8], at: usize, marked: bool, depth: usize) -> Option<Chunk> {
    let head = if marked { 4 } else { 0 };
    let marker = if marked { h.get(at..at + 4)?.try_into().ok()? } else { [0; 4] };
    let kind = u32le(h, at + head)?;
    let data = at + head + 8;
    let len = u32le(h, data)? as usize & 0xffff;
    let end = match kind {
        1 | 8 | 12 => data + 12,
        2 => data + 8 + len,
        3 => data + 8 + len * 2,
        9 => data + 8 + len * 4,
        10 | 11 | 17 => data + 8 + len * 8,
        32 => (data + 8).checked_add(u32le(h, data + 4)? as usize)?,
        29 | 30 if depth < 8 => {
            let mut p = data + 12;
            for _ in 0..u32le(h, data + 8)? {
                p = chunk(h, p, kind == 29, depth + 1)?.end;
            }
            p
        }
        _ => return None,
    };
    (end <= h.len()).then_some(Chunk { marker, kind, data, end })
}

/// `count` chunks from `at` on, and where they end.
fn chunks(h: &[u8], at: usize, count: u32) -> Option<(Vec<Chunk>, usize)> {
    let mut out = vec![];
    let mut p = at;
    for _ in 0..count {
        let c = chunk(h, p, true, 0)?;
        p = c.end;
        out.push(c);
    }
    Some((out, p))
}

/// The header's settings and its player records.
fn header_groups(h: &[u8]) -> Option<(Vec<Chunk>, Vec<Chunk>)> {
    let (game, p) = chunks(h, 12, u32le(h, 8)?)?;
    let (_, p) = chunks(h, p + 12, u32le(h, p + 8)?)?;
    let (players, _) = chunks(h, p + 8, u32le(h, p + 4)?)?;
    Some((game, players))
}

fn text(h: &[u8], list: &[Chunk], marker: [u8; 4]) -> Option<String> {
    let c = list.iter().find(|c| c.marker == marker && c.kind == 2)?;
    let s = String::from_utf8_lossy(h.get(c.data + 8..c.end)?).trim_end_matches('\0').to_string();
    (!s.is_empty()).then_some(s)
}

/// The number eight bytes into a field, where both plain numbers and the alive flag are.
fn number(h: &[u8], list: &[Chunk], marker: [u8; 4]) -> Option<u32> {
    u32le(h, list.iter().find(|c| c.marker == marker && matches!(c.kind, 1 | 8 | 12))?.data + 8)
}

/// Where the first number of every table of `table`'s kind is, one table per player in slot
/// order (independent powers and city-states follow). A table is `FXSBLKED`, its hash, a
/// version, a list of (column, type) pairs, and `FXSBLKED` again before the values. The column
/// asked for must be the first one that holds a value.
fn amounts(body: &[u8], table: [u8; 4], column: [u8; 4]) -> Vec<usize> {
    const BLOCK: &[u8; 8] = b"FXSBLKED";
    const FIXED_POINT: u32 = 0x407;
    let key = [BLOCK.as_slice(), &table].concat();
    let mut out = vec![];
    let mut p = 0;
    while let Some(q) = find(body, &key, p) {
        p = q + key.len();
        let value = || -> Option<usize> {
            let columns = u32le(body, q + 28)?;
            let values = q + 32 + 8 * columns as usize;
            let known = (2..4096).contains(&columns) && body.get(q + 40..q + 44)? == column && u32le(body, q + 44)? == FIXED_POINT && u32le(body, values)? == 1 && body.get(values + 8..values + 16)? == BLOCK;
            (known && values + 20 <= body.len()).then_some(values + 16)
        };
        // One table that can't be read would shift every player after it.
        let Some(at) = value() else { return vec![] };
        out.push(at);
    }
    out
}

/// The game's settings, and each civilization with its gold and influence.
pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(TAG) {
        return None;
    }
    let hl = u32le(d, 4)? as usize;
    let h = d.get(8..8 + hl)?;
    let body_at = 8 + hl;
    let body = &d[body_at..];
    let (game, records) = header_groups(h)?;
    let mut root = Map::new();
    let mut about = Map::new();
    if let Some(t) = number(h, &game, TURN) {
        about.insert("Turn".into(), t.into());
    }
    for (label, marker, prefix) in [("Era", AGE, "AGE_"), ("Speed", SPEED, "GAMESPEED_"), ("Map size", MAP_SIZE, "MAPSIZE_"), ("Difficulty", DIFFICULTY, "DIFFICULTY_")] {
        if let Some(t) = text(h, &game, marker) {
            about.insert(label.into(), pretty(&t, prefix).into());
        }
    }
    root.insert("Game".into(), Value::Object(about));
    let (gold, influence) = (amounts(body, GOLD.0, GOLD.1), amounts(body, INFLUENCE.0, INFLUENCE.1));
    let mut players = Map::new();
    let mut editable = HashMap::new();
    let mut at = vec![];
    for (slot, marker) in SLOTS.iter().enumerate() {
        let Some(r) = records.iter().find(|r| r.marker == *marker && r.kind == 29) else { continue };
        let (fields, _) = chunks(h, r.data + 12, u32le(h, r.data + 8)?)?;
        // Independent powers and city-states sit in the slots no civilization plays.
        if text(h, &fields, LEVEL).as_deref() != Some("CIVILIZATION_LEVEL_FULL_CIV") {
            continue;
        }
        let leader = pretty(&text(h, &fields, LEADER).unwrap_or_default(), "LEADER_");
        let key = format!("{}. {leader}", slot + 1);
        let mut o = Map::new();
        o.insert("Leader".into(), leader.into());
        if let Some(c) = text(h, &fields, CIVILIZATION) {
            o.insert("Civilization".into(), pretty(&c, "CIVILIZATION_").into());
        }
        if let Some(t) = number(h, &fields, PLAYED_BY).filter(|t| matches!(t, 1 | 3)) {
            o.insert("Played by".into(), if t == 3 { "Human" } else { crate::i18n::tx("AI") }.into());
        }
        if let Some(a) = number(h, &fields, ALIVE).filter(|a| *a <= 1) {
            o.insert("Alive".into(), (a == 1).into());
        }
        for (label, list) in [("Gold", &gold), ("Influence", &influence)] {
            let Some((&p, v)) = list.get(slot).and_then(|p| Some((p, whole(body, *p)?))) else { continue };
            o.insert(label.into(), v.into());
            editable.insert(crate::tree::child(&crate::tree::child("/Civilizations", &key), label), at.len());
            at.push(body_at + p);
        }
        players.insert(key, Value::Object(o));
    }
    if players.is_empty() {
        return None;
    }
    root.insert("Civilizations".into(), Value::Object(players));
    let amounts: Vec<String> = editable.keys().cloned().collect();
    let mut doc = TreeDoc::new(Value::Object(root), editable, KIND, Box::new(Civ7Backend { raw: d.to_vec(), at }));
    doc.limit(&amounts, 0, MAX);
    Some(doc)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn field(marker: [u8; 4], kind: u32, content: &[u8]) -> Vec<u8> {
        [&marker[..], &kind.to_le_bytes(), &[0; 4], content].concat()
    }
    fn txt(marker: [u8; 4], s: &str) -> Vec<u8> {
        field(marker, 2, &[&(s.len() as u32 + 1).to_le_bytes()[..], &[0; 4], s.as_bytes(), &[0]].concat())
    }
    fn num(marker: [u8; 4], n: u32) -> Vec<u8> {
        field(marker, 8, &[&[0; 8][..], &n.to_le_bytes()].concat())
    }
    fn table(kind: ([u8; 4], [u8; 4]), version: u32, value: i32) -> Vec<u8> {
        let mut b = [b"FXSBLKED", &kind.0[..]].concat();
        for n in [version, u32::MAX, 1, 1, 3] {
            b.extend(n.to_le_bytes());
        }
        for (c, t) in [([0xe8, 0xcd, 0x61, 0x37], 0x402u32), (kind.1, 0x407), ([1, 2, 3, 4], 0x400)] {
            b.extend(c);
            b.extend(t.to_le_bytes());
        }
        b.extend([1, 0, 0, 0, 0, 0, 0, 0]);
        b.extend(b"FXSBLKED");
        b.extend(value.to_le_bytes());
        b.extend([4, 0, 0, 0, 0x6a, 9, 0, 0]);
        b
    }

    /// Two civilizations and an independent power.
    fn unpacked() -> Vec<u8> {
        let game = [num(TURN, 57), txt(AGE, "AGE_ANTIQUITY"), txt(SPEED, "GAMESPEED_STANDARD"), txt(MAP_SIZE, "MAPSIZE_SMALL"), txt(DIFFICULTY, "DIFFICULTY_GOVERNOR")];
        let mut h = b"CIV7\x01\0\0\0".to_vec();
        h.extend((game.len() as u32).to_le_bytes());
        h.extend(game.concat());
        h.extend([0; 12]);
        let slots = [("LEADER_XERXES", "CIVILIZATION_PERSIA", "CIVILIZATION_LEVEL_FULL_CIV", 3), ("LEADER_CONFUCIUS", "CIVILIZATION_HAN", "CIVILIZATION_LEVEL_FULL_CIV", 1), ("LEADER_INDEPENDENT", "CIVILIZATION_INDEPENDENT", "CIVILIZATION_LEVEL_INDEPENDENT", 1)];
        h.extend([0; 4]);
        h.extend((slots.len() as u32).to_le_bytes());
        for (i, (leader, civ, level, by)) in slots.iter().enumerate() {
            let alive = field(ALIVE, 12, &[&[0; 8][..], &1u32.to_le_bytes()].concat());
            let f = [txt(LEADER, leader), txt(CIVILIZATION, civ), txt(LEVEL, level), num(PLAYED_BY, *by), alive];
            h.extend(field(SLOTS[i], 29, &[&[0; 8][..], &(f.len() as u32).to_le_bytes(), &f.concat()].concat()));
        }
        let mut out = [&TAG[..], &(h.len() as u32).to_le_bytes(), &h].concat();
        for (gold, influence) in [(118 * 256 + 97, 291 * 256), (-12 * 256, 33 * 256 + 255), (0, 0)] {
            out.extend(table(GOLD, 2, gold));
            out.extend(b"FXSBLKED other data");
            out.extend(table(INFLUENCE, 1, influence));
        }
        // Real games fill more than one chunk: noise that doesn't pack smaller.
        let mut x = 1u32;
        for _ in 0..20_000 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            out.extend(x.to_le_bytes());
        }
        out
    }

    pub fn sample() -> Vec<u8> {
        pack(&Info { footer: vec![0, 0, 0, 0, 9, 9], chunk: 65536 }, &unpacked()).unwrap()
    }

    #[test]
    fn reads_and_writes_gold_and_influence() {
        let (info, un) = open(&sample()).unwrap();
        assert_eq!(un, unpacked());
        assert_eq!(info.footer, [0, 0, 0, 0, 9, 9]);
        let mut doc = parse(&un).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), un);
        assert_eq!(doc.view.pointer("/Game/Turn"), Some(&57.into()));
        assert_eq!(doc.view["Civilizations"].as_object().unwrap().len(), 2);
        assert_eq!(doc.view.pointer("/Civilizations/1. Xerxes/Gold"), Some(&118.into()));
        assert_eq!(doc.view.pointer("/Civilizations/2. Confucius/Gold"), Some(&(-12).into()));
        assert_eq!(doc.view.pointer("/Civilizations/2. Confucius/Influence"), Some(&34.into()));
        *doc.view.pointer_mut("/Civilizations/2. Confucius/Gold").unwrap() = 5000.into();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(out.iter().zip(&un).filter(|(a, b)| a != b).count(), 3);
        *doc.view.pointer_mut("/Civilizations/2. Confucius/Gold").unwrap() = 8_000_001.into();
        assert!(doc.to_bytes().is_err());
    }

    #[test]
    fn a_table_that_reads_differently_hides_the_amounts() {
        let mut d = unpacked();
        let at = find(&d, &GOLD.0, 0).unwrap();
        d[at + 32] ^= 1;
        let doc = parse(&d).unwrap();
        assert!(doc.view.pointer("/Civilizations/1. Xerxes/Gold").is_none());
        assert!(doc.view.pointer("/Civilizations/1. Xerxes/Influence").is_some());
        for n in (0..2_000).step_by(7) {
            let _ = parse(&d[..n]);
        }
    }

    #[test]
    #[ignore = "needs CIV7_SAMPLES: a folder of saves"]
    fn real_saves() {
        let Ok(dir) = std::env::var("CIV7_SAMPLES") else { return };
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().and_then(|e| e.to_str()) != Some("Civ7Save") {
                continue;
            }
            let d = std::fs::read(&p).unwrap();
            let (info, un) = open(&d).unwrap_or_else(|| panic!("{p:?} opens"));
            let again = pack(&info, &un).unwrap();
            let (_, un2) = open(&again).unwrap_or_else(|| panic!("{p:?} reopens"));
            assert_eq!(un, un2, "{p:?}");
            let mut doc = parse(&un).unwrap_or_else(|| panic!("{p:?} reads"));
            println!("{p:?}: {} bytes, {}", un.len(), doc.view);
            assert_eq!(doc.to_bytes().unwrap(), un, "{p:?}");
            let paths: Vec<String> = doc.editable.keys().cloned().collect();
            assert!(!paths.is_empty(), "{p:?}");
            for (i, path) in paths.iter().enumerate() {
                *doc.view.pointer_mut(path).unwrap() = (1000 + i).into();
            }
            // Through the packed file, as the program saves it.
            let (_, back) = open(&pack(&info, &doc.to_bytes().unwrap()).unwrap()).unwrap();
            assert_eq!(parse(&back).unwrap().view, doc.view, "{p:?}");
            assert!(back.iter().zip(&un).filter(|(a, b)| a != b).count() <= paths.len() * 4);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
