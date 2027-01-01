//! Jurassic World Evolution (1, 2 and 3) career and sandbox saves: a ZIP of Frontier's "Cobra"
//! files (`island1` …, `careerc`, `careerdb`, `metadata`). Each Cobra file starts with
//! `ff 00 fe 01`, a CRC-32 of everything after the 16-byte header (stored big-endian, no
//! final inversion), `00 00 00 01` and the body length. The ZIP's own directory has no size
//! (the game writes a zero), so the entries are walked from their local headers.
//!
//! `careerc` keeps the career-wide values. `GlobalMoney` is a table of one amount per island
//! (a key that is an index into the file's string table or an inline name, then a 28-bit amount
//! as `e0|high nibble` and three more bytes). Only that table is edited, and only when every
//! amount uses that four-byte form, so nothing in the file changes size. Everything else is
//! copied byte for byte.
//!
//! The second game keeps no such table. Its `careerdb` is one table of named values: a type byte
//! before each (5 a float, 6 a whole number of eight bytes, 7 a table and how many pairs follow,
//! 8 text and its length, 10 yes or no, 11 a short number, 12 and 13 two or three floats), all
//! big-endian. Every park has its money and its genomes there.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::uprops::spaced;
use crate::tree::{int_in, unique_key, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use super::bytes::{size16_at, size_at};
use super::zlib::deflate;

pub const KIND: &str = "Jurassic World Evolution career";
pub const KIND_2: &str = "Jurassic World Evolution 2 career";
/// All the 28 bits hold: a career's own money history runs past 100,000,000.
const MAX_MONEY: i128 = 0x0FFF_FFFF;

#[derive(Clone, Debug)]
struct Entry {
    name: String,
    /// The whole local record: header, name, extra field and data.
    start: usize,
    end: usize,
    header_len: usize,
    method: usize,
    /// The matching record in the central directory.
    central: usize,
    central_len: usize,
}

/// The entries, and where the end-of-directory record starts.
fn entries(d: &[u8]) -> Option<(Vec<Entry>, usize)> {
    let mut out = Vec::new();
    let mut p = 0;
    while d.get(p..p + 4)? == b"PK\x03\x04" {
        let flag = size16_at(d, p + 6)?;
        let method = size16_at(d, p + 8)?;
        let (cs, nl, el) = (size_at(d, p + 18)?, size16_at(d, p + 26)?, size16_at(d, p + 28)?);
        if flag & 8 != 0 || !(method == 0 || method == 8) {
            return None;
        }
        let name = String::from_utf8(d.get(p + 30..p + 30 + nl)?.to_vec()).ok()?;
        let header_len = 30 + nl + el;
        let end = p.checked_add(header_len)?.checked_add(cs)?;
        if end > d.len() {
            return None;
        }
        out.push(Entry { name, start: p, end, header_len, method, central: 0, central_len: 0 });
        p = end;
    }
    // End of central directory: the last 22 bytes (no comment); the directory starts where the
    // local records end.
    let e = d.len().checked_sub(22)?;
    if d.get(e..e + 4)? != b"PK\x05\x06" || size_at(d, e + 16)? != p || size16_at(d, e + 10)? != out.len() {
        return None;
    }
    let mut c = p;
    for en in &mut out {
        if d.get(c..c + 4)? != b"PK\x01\x02" || size_at(d, c + 42)? != en.start {
            return None;
        }
        let len = 46 + size16_at(d, c + 28)? + size16_at(d, c + 30)? + size16_at(d, c + 32)?;
        if d.get(c + 46..c + 46 + en.name.len())? != en.name.as_bytes() {
            return None;
        }
        en.central = c;
        en.central_len = len;
        c += len;
    }
    (c == e).then_some((out, e))
}

/// The largest entry of a public save is a few megabytes.
const MOST_BYTES: usize = 256 << 20;

fn read(d: &[u8], e: &Entry) -> Option<Vec<u8>> {
    let data = &d[e.start + e.header_len..e.end];
    match e.method {
        0 => Some(data.to_vec()),
        _ => super::zlib::inflate_up_to(data, MOST_BYTES),
    }
}

/// The CRC-32 the Cobra header stores: no initial or final inversion, big-endian.
fn cobra_crc(body: &[u8]) -> u32 {
    super::crc32_raw(0, body)
}

fn cobra_ok(d: &[u8]) -> bool {
    d.len() >= 16 && d[..4] == [0xff, 0x00, 0xfe, 0x01] && d[4..8] == cobra_crc(&d[16..]).to_be_bytes()
}

/// (island name, offset of its amount) for each row of `GlobalMoney`.
fn money(c: &[u8]) -> Option<Vec<(String, usize)>> {
    // The string table: `Strings>`, a count, then `f3 name 00` for each.
    let s = crate::fmt::find_bytes(c, b"Strings>")? + 8;
    let n = *c.get(s)? as usize;
    if n >= 0x80 {
        return None;
    }
    let mut p = s + 1;
    let mut names = Vec::new();
    for _ in 0..n {
        if *c.get(p)? != 0xf3 {
            return None;
        }
        let end = p + 1 + c.get(p + 1..)?.iter().position(|&b| b == 0)?;
        names.push(String::from_utf8(c[p + 1..end].to_vec()).ok()?);
        p = end + 1;
    }
    let key = b"\xf3GlobalMoney\x00";
    let g = crate::fmt::find_bytes(c, key)? + key.len();
    if *c.get(g)? != 0x02 {
        return None;
    }
    let count = *c.get(g + 1)? as usize;
    let mut p = g + 2;
    let mut rows = Vec::new();
    for _ in 0..count {
        let name = match *c.get(p)? {
            0xf3 => {
                let end = p + 1 + c.get(p + 1..)?.iter().position(|&b| b == 0)?;
                let n = String::from_utf8(c[p + 1..end].to_vec()).ok()?;
                p = end + 1;
                n
            }
            i if (i as usize) < names.len() => {
                p += 1;
                names[i as usize].clone()
            }
            _ => return None,
        };
        // 28 bits in four bytes after the mark `e`, or `f0` and 32 bits.
        let len = match c.get(p)? {
            0xe0..=0xef => 4,
            0xf0 => 5,
            _ => return None,
        };
        if p + len > c.len() {
            return None;
        }
        rows.push((name, p));
        p += len;
    }
    Some(rows)
}

fn size_be(b: &[u8]) -> i64 {
    b.iter().fold(0, |n, &b| n << 8 | i64::from(b))
}

/// The most the amount at `p` may be: what its bytes hold, and no more than the game's own limit
/// (an island that earns past it stays at 1,000,000,000 in public saves).
fn most(c: &[u8], p: usize) -> i128 {
    if c[p] == 0xf0 { 1_000_000_000 } else { MAX_MONEY }
}

fn amount(c: &[u8], p: usize) -> i64 {
    if c[p] == 0xf0 {
        return size_be(&c[p + 1..p + 5]);
    }
    (((c[p] & 0x0f) as i64) << 24) | ((c[p + 1] as i64) << 16) | ((c[p + 2] as i64) << 8) | c[p + 3] as i64
}

pub fn looks(d: &[u8]) -> bool {
    let Some((es, _)) = entries(d) else { return false };
    let has = |n: &str| es.iter().any(|e| e.name == n);
    has("careerc") && has("careerdb") && has("metadata") && es.iter().any(|e| e.name.starts_with("island"))
}

/// The save with the entry `ci` holding `body`, its sums written again.
fn replace(d: &[u8], es: &[Entry], eocd: usize, ci: usize, mut body: Vec<u8>) -> Result<Vec<u8>, String> {
    let crc = cobra_crc(&body[16..]);
    body[4..8].copy_from_slice(&crc.to_be_bytes());
    let packed = deflate(&body, 6);
    let zip_crc = !super::crc32_raw(!0, &body);

    let mut out = Vec::with_capacity(d.len() + 64);
    let mut starts = Vec::new();
    for (i, e) in es.iter().enumerate() {
        starts.push(out.len());
        if i == ci {
            let mut h = d[e.start..e.start + e.header_len].to_vec();
            h[8..10].copy_from_slice(&8u16.to_le_bytes());
            h[14..18].copy_from_slice(&zip_crc.to_le_bytes());
            h[18..22].copy_from_slice(&(packed.len() as u32).to_le_bytes());
            h[22..26].copy_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&h);
            out.extend_from_slice(&packed);
        } else {
            out.extend_from_slice(&d[e.start..e.end]);
        }
    }
    let new_cd = out.len();
    for (i, e) in es.iter().enumerate() {
        let mut c = d[e.central..e.central + e.central_len].to_vec();
        if i == ci {
            c[10..12].copy_from_slice(&8u16.to_le_bytes());
            c[16..20].copy_from_slice(&zip_crc.to_le_bytes());
            c[20..24].copy_from_slice(&(packed.len() as u32).to_le_bytes());
            c[24..28].copy_from_slice(&(body.len() as u32).to_le_bytes());
        }
        c[42..46].copy_from_slice(&(starts[i] as u32).to_le_bytes());
        out.extend_from_slice(&c);
    }
    let mut tail = d[eocd..].to_vec();
    tail[16..20].copy_from_slice(&(new_cd as u32).to_le_bytes());
    out.extend_from_slice(&tail);
    Ok(out)
}

#[derive(Clone, Debug)]
struct Jwe {
    raw: Vec<u8>,
    /// Offsets of the amounts inside `careerc` and the most each may be, one per editable leaf.
    offsets: Vec<(usize, i128)>,
}

impl Backend for Jwe {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let d = &self.raw;
        let (es, eocd) = entries(d).ok_or(problem!(Layout, "the save's layout changed"))?;
        let ci = es.iter().position(|e| e.name == "careerc").ok_or(problem!(Lost, "no careerc in the save"))?;
        let mut body = read(d, &es[ci]).ok_or(problem!(Unpack, "careerc could not be unpacked"))?;
        for (leaf, v) in changes {
            let (p, most) = self.offsets[*leaf];
            let n = int_in(v, 0, most, "This amount")? as u32;
            if body[p] == 0xf0 {
                body[p + 1..p + 5].copy_from_slice(&n.to_be_bytes());
            } else {
                body[p..p + 4].copy_from_slice(&(n | 0xe000_0000).to_be_bytes());
            }
        }
        replace(d, &es, eocd, ci, body)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        int_in(v, 0, self.offsets[leaf].1, "This amount").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Jurassic World Evolution save").into());
    }
    let (es, _) = entries(d).ok_or(problem!(Layout, "bad layout"))?;
    let get = |n: &str| es.iter().find(|e| e.name == n).and_then(|e| read(d, e));
    let careerc = get("careerc").filter(|c| cobra_ok(c)).ok_or(problem!(Damaged, "careerc is damaged"))?;
    let mut root = Map::new();
    if let Some(meta) = get("metadata").filter(|m| m.len() > 16) {
        if let Ok(Value::Object(m)) = serde_json::from_slice::<Value>(&meta[16..]) {
            let mut c = Map::new();
            if let Some(v) = m.get("career") {
                c.insert("Career".into(), v.clone());
            }
            if let Some(v) = m.get("island") {
                c.insert("Island".into(), v.clone());
            }
            if let Some(p) = m.get("playtime") {
                c.insert("Hours played".into(), p.get("hours").cloned().unwrap_or(Value::Null));
                c.insert("Minutes played".into(), p.get("mins").cloned().unwrap_or(Value::Null));
            }
            root.insert("Career".into(), Value::Object(c));
        }
    }
    let mut editable = HashMap::new();
    let mut offsets = Vec::new();
    if let Some(rows) = money(&careerc) {
        let mut mo = Map::new();
        for (name, p) in rows {
            editable.insert(format!("/Money/{}", crate::tree::esc(&name)), offsets.len());
            mo.insert(name, Value::from(amount(&careerc, p)));
            offsets.push((p, most(&careerc, p)));
        }
        root.insert("Money".into(), Value::Object(mo));
    }
    if editable.is_empty() {
        if let Some(doc) = get("careerdb").filter(|c| cobra_ok(c)).and_then(|db| second(d, &db, &root)) {
            return Ok(doc);
        }
    }
    let note = crate::i18n::tx("Close the game first. Each island's money is the amount the career keeps for it; the game may still show the island's own balance when you open it.");
    Ok(TreeDoc::new(Value::Object(root), editable, KIND, Box::new(Jwe { raw: d.to_vec(), offsets })).with_note(note))
}

// ---- Jurassic World Evolution 2 ----


/// A value of `careerdb` and where it stands.
enum Db {
    Whole(usize),
    Float(usize),
    Bool(usize),
    Table(Vec<(String, Db)>),
    Other,
}

impl Db {
    fn get(&self, name: &str) -> Option<&Db> {
        match self {
            Db::Table(rows) => rows.iter().find(|r| r.0 == name).map(|r| &r.1),
            _ => None,
        }
    }

    fn rows(&self) -> &[(String, Db)] {
        match self {
            Db::Table(rows) => rows,
            _ => &[],
        }
    }
}

fn be32(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// A table's pairs from its count on, and where they end.
fn table(d: &[u8], at: usize, depth: u8) -> Option<(Db, usize)> {
    let n = be32(d, at)?;
    let mut p = at + 4;
    // Every pair takes four bytes at least.
    (depth < 40 && n <= d.len() / 4).then_some(())?;
    let mut rows = vec![];
    for _ in 0..n {
        let key = match *d.get(p)? {
            8 => {
                let len = usize::from(u16::from_be_bytes(d.get(p + 1..p + 3)?.try_into().ok()?));
                let key = String::from_utf8_lossy(d.get(p + 3..p + 3 + len)?).into_owned();
                p += 3 + len;
                key
            }
            11 => {
                p += 3;
                String::new()
            }
            6 => {
                p += 9;
                String::new()
            }
            _ => return None,
        };
        let v = p + 1;
        let (value, end) = match *d.get(p)? {
            5 => (Db::Float(v), v + 4),
            6 => (Db::Whole(v), v + 8),
            7 => table(d, v, depth + 1)?,
            8 => (Db::Other, v + 2 + usize::from(u16::from_be_bytes(d.get(v..v + 2)?.try_into().ok()?))),
            10 => (Db::Bool(v), v + 1),
            11 => (Db::Other, v + 2),
            12 => (Db::Other, v + 8),
            13 => (Db::Other, v + 12),
            _ => return None,
        };
        (end <= d.len()).then_some(())?;
        rows.push((key, value));
        p = end;
    }
    Some((Db::Table(rows), p))
}

/// The whole of `careerdb`, which its one table fills.
fn database(db: &[u8]) -> Option<Db> {
    table(db, 16, 0).filter(|(_, end)| *end == db.len()).map(|t| t.0)
}

/// Where a genome's percentage and its mark of being there stand, and the kind of the first.
fn genome(g: &Db) -> Option<(usize, Kind, usize)> {
    let Some(Db::Bool(there)) = g.get("bExists") else { return None };
    match g.get("nPercentage")? {
        Db::Whole(at) => Some((*at, Kind::I64, *there)),
        Db::Float(at) => Some((*at, Kind::F32, *there)),
        _ => None,
    }
}

/// Every park of the save, by name.
fn parks(db: &Db) -> Vec<(String, &Db)> {
    db.get("_tIslands").map_or(&[][..], Db::rows).iter().map(|(id, p)| (park_name(id), p)).collect()
}

/// "Campaign_10_Malta_03" is "Malta 3": the kind of game and its number say nothing more.
fn park_name(id: &str) -> String {
    let words: Vec<&str> = id.split('_').collect();
    let skip = if words.len() > 2 && words[1].parse::<u8>().is_ok() { 2 } else { 0 };
    words[skip..].iter().map(|w| w.trim_start_matches('0')).collect::<Vec<_>>().join(" ")
}

fn second(file: &[u8], d: &[u8], career: &Map<String, Value>) -> Option<TreeDoc> {
    let db = database(d)?;
    // A park of the first game has a rating and guests, never money, and a bare name such as
    // "Tacano". The second game's parks are "Campaign_04_Alpine" or "Classic_02_Desert" and hold
    // their money, or a sandbox's settings.
    let ids = db.get("_tIslands").map_or(&[][..], Db::rows);
    let second_game = ids.iter().any(|(id, p)| {
        p.get("CurrentCash").is_some() || id.split('_').nth(1).is_some_and(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()))
    });
    second_game.then_some(())?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    if let Some(Value::Object(c)) = career.get("Career") {
        for (k, v) in c {
            b.info(&["Career", k], v.clone());
        }
    }
    let visited = |p: &Db| matches!(p.get("Visited"), Some(Db::Bool(at)) if d[*at] != 0);
    let mut used = Map::new();
    let mut all: Vec<_> = parks(&db).into_iter().filter(|(_, p)| visited(p)).collect();
    for (name, _) in &mut all {
        *name = unique_key(&used, name);
        used.insert(name.clone(), Value::Null);
    }
    for (name, park) in &all {
        if let Some(Db::Whole(at)) = park.get("CurrentCash") {
            b.ranged(&["Parks", name, "Money"], *at, Kind::I64, 0, OPEN);
        }
        if let Some(Db::Float(at)) = park.get("CurrentIslandRating") {
            let share = f32::from_be_bytes(d[*at..*at + 4].try_into().ok()?);
            b.info(&["Parks", name, "Rating (%)"], (f64::from(share) * 100.0).round() as i64);
        }
        for (key, label) in [("CurrentGuestCount", "Guests"), ("CurrentAppeal", "Appeal"), ("CurrentProfit", "Profit")] {
            if let Some(Db::Whole(at)) = park.get(key) {
                b.info(&["Parks", name, label], i64::from_be_bytes(d[*at..*at + 8].try_into().ok()?));
            }
        }
        for (id, g) in park.get("GenomeLibrary").map_or(&[][..], Db::rows) {
            let Some((at, kind, _)) = genome(g).filter(|_| !id.is_empty()) else { continue };
            let species = if all.len() == 1 { spaced(id) } else { format!("{name}: {}", spaced(id)) };
            b.ranged(&["Genomes", &species], at, kind, 0, 100);
        }
    }
    if all.is_empty() {
        return None;
    }
    b.inside(file, |file, db| {
        let put = || {
            let (es, eocd) = entries(file)?;
            let i = es.iter().position(|e| e.name == "careerdb")?;
            // A save with nothing changed stays as the game packed it.
            if read(file, &es[i]).as_deref() == Some(db) {
                return Some(file.to_vec());
            }
            replace(file, &es, eocd, i, db.to_vec()).ok()
        };
        put().unwrap_or_else(|| file.to_vec())
    });
    Some(b.finish(KIND_2, Checksum::Touched(mark_genomes)))
}

/// A genome is there as soon as some of it is known, and the other way round.
fn mark_genomes(d: &mut Vec<u8>, touched: &[usize]) {
    let marks: Vec<(usize, bool)> = database(d)
        .iter()
        .flat_map(parks)
        .flat_map(|(_, p)| p.get("GenomeLibrary").map_or(&[][..], Db::rows))
        .filter_map(|(_, g)| genome(g))
        .filter(|(at, ..)| touched.contains(at))
        .map(|(at, kind, there)| (there, d[at..at + kind.size()].iter().any(|b| *b != 0)))
        .collect();
    for (at, there) in marks {
        d[at] = u8::from(there);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cobra(body: &[u8]) -> Vec<u8> {
        let mut v = vec![0xff, 0, 0xfe, 1];
        v.extend_from_slice(&cobra_crc(body).to_be_bytes());
        v.extend_from_slice(&[0, 0, 0, 1]);
        v.extend_from_slice(&(body.len() as u32).to_be_bytes());
        v.extend_from_slice(body);
        v
    }

    fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (n, data) in files {
            let packed = deflate(data, 6);
            let crc = !super::super::crc32_raw(!0, data);
            let off = out.len() as u32;
            let mut h = b"PK\x03\x04\x14\0\0\0\x08\0\0\0\0\0".to_vec();
            h.extend_from_slice(&crc.to_le_bytes());
            h.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            h.extend_from_slice(&(data.len() as u32).to_le_bytes());
            h.extend_from_slice(&(n.len() as u16).to_le_bytes());
            h.extend_from_slice(&[0, 0]);
            h.extend_from_slice(n.as_bytes());
            out.extend_from_slice(&h);
            out.extend_from_slice(&packed);
            let mut c = b"PK\x01\x02\x14\0\x14\0\0\0\x08\0\0\0\0\0".to_vec();
            c.extend_from_slice(&crc.to_le_bytes());
            c.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            c.extend_from_slice(&(data.len() as u32).to_le_bytes());
            c.extend_from_slice(&(n.len() as u16).to_le_bytes());
            c.extend_from_slice(&[0; 12]);
            c.extend_from_slice(&off.to_le_bytes());
            c.extend_from_slice(n.as_bytes());
            central.extend_from_slice(&c);
        }
        let cd = out.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]); // the game writes a zero size
        out.extend_from_slice(&cd.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out
    }

    fn save() -> Vec<u8> {
        let mut c = b"CobraSav\x03\x04\xf3[1.4.3.37142F]\x00\x01Header>IDs>\x00Strings>\x03".to_vec();
        for n in ["Tacano", "Matanceros", "Nublar"] {
            c.push(0xf3);
            c.extend_from_slice(n.as_bytes());
            c.push(0);
        }
        c.extend_from_slice(b"WString>\x00Hierarchy>\x00ClientSizes>\x02$\x1f<HeaderClient>>");
        c.extend_from_slice(b"\xf3GlobalMoney\x00\x02\x04");
        c.extend_from_slice(&[0, 0xe4, 0x2b, 0x7b, 0xf0, 1, 0xe5, 0xf5, 0xe0, 0xff, 2, 0xe0, 0x00, 0x13, 0x88]);
        c.extend_from_slice(b"\xf3Pena\x00\xe0\x95\x58\x3e><<Client\xff");
        zip(&[
            ("island1", cobra(b"island data")),
            ("metadata", cobra(br#"{"version":3,"career":"Campaign","playtime":{"hours":42,"mins":21},"island":"Nublar"}"#)),
            ("careerc", cobra(&c)),
            ("careerdb", cobra(b"db")),
        ])
    }

    #[test]
    fn reads_and_edits_island_money_keeping_the_rest() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Money/Tacano"), Some(&Value::from(69_958_640)));
        assert_eq!(doc.view.pointer("/Money/Nublar"), Some(&Value::from(5000)));
        assert_eq!(doc.view.pointer("/Money/Pena"), Some(&Value::from(9_787_454)));
        assert_eq!(doc.view.pointer("/Career/Hours played"), Some(&Value::from(42)));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Money/Matanceros", Value::from(109_192_612)).unwrap();
        assert!(doc.set("/Money/Tacano", Value::from(0x1000_0000)).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let re = parse(&out).unwrap();
        assert_eq!(re.view.pointer("/Money/Matanceros"), Some(&Value::from(109_192_612)));
        assert_eq!(re.view.pointer("/Money/Tacano"), Some(&Value::from(69_958_640)));
        // The other entries are untouched, byte for byte.
        let (a, _) = entries(&d).unwrap();
        let (b, _) = entries(&out).unwrap();
        for i in [0, 1, 3] {
            assert_eq!(&d[a[i].start..a[i].end], &out[b[i].start..b[i].end]);
        }
        let careerc = read(&out, &b[2]).unwrap();
        assert!(cobra_ok(&careerc), "header sum rewritten");
    }

    fn text(t: &str) -> Vec<u8> {
        [&[8][..], &(t.len() as u16).to_be_bytes(), t.as_bytes()].concat()
    }

    fn table(rows: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let rows_: Vec<u8> = rows.iter().flat_map(|(k, v)| [text(k), v.clone()].concat()).collect();
        [&[7][..], &(rows.len() as u32).to_be_bytes(), &rows_].concat()
    }

    fn whole(n: i64) -> Vec<u8> {
        [&[6][..], &n.to_be_bytes()].concat()
    }

    fn save_2() -> Vec<u8> {
        let float = |f: f32| [&[5][..], &f.to_be_bytes()].concat();
        let genome = |there: u8, f: f32| table(&[("bExists", vec![10, there]), ("nPercentage", float(f)), ("tAssignedMods", [&[7, 0, 0, 0, 1, 11, 0, 6][..], &whole(4)].concat())]);
        let park = |seen: u8, cash: i64| {
            table(&[
                ("Visited", vec![10, seen]),
                ("CurrentCash", whole(cash)),
                ("CurrentIslandRating", float(0.58)),
                ("CurrentGuestCount", whole(1653)),
                ("GenomeLibrary", table(&[("TyrannosaurusRex", genome(1, 48.0)), ("Maiasaura", genome(0, 0.0))])),
                ("vPos", [&[13][..], &[0; 12]].concat()),
            ])
        };
        let db = table(&[("sCareerID", text("Classic")), ("_tIslands", table(&[("Classic_02_Desert", park(1, 13_662_472)), ("Later", park(0, 0))]))]);
        zip(&[("careerc", cobra(b"CobraSav\x03\x04")), ("careerdb", cobra(&db[1..])), ("metadata", cobra(br#"{"career":"Classic","playtime":{"hours":18,"mins":5}}"#)), ("island1", cobra(b"island"))])
    }

    fn sandbox_2(id: &str) -> Vec<u8> {
        let float = |f: f32| [&[5][..], &f.to_be_bytes()].concat();
        let genome = table(&[("bExists", vec![10, 1]), ("nPercentage", float(48.0))]);
        let park = table(&[("Visited", vec![10, 1]), ("CurrentIslandRating", float(0.58)), ("GenomeLibrary", table(&[("Maiasaura", genome)]))]);
        let db = table(&[("_tIslands", table(&[(id, park)]))]);
        zip(&[("careerc", cobra(b"CobraSav\x03\x04")), ("careerdb", cobra(&db[1..])), ("metadata", cobra(b"{}")), ("island1", cobra(b"island"))])
    }

    #[test]
    fn a_sandbox_park_without_money_is_the_second_game_and_a_bare_name_is_not() {
        let doc = parse(&sandbox_2("Classic_02_Desert")).unwrap();
        assert_eq!(doc.kind_name, KIND_2);
        assert_eq!(doc.view.pointer("/Genomes/Maiasaura").and_then(Value::as_f64), Some(48.0));
        assert_ne!(parse(&sandbox_2("Tacano")).map(|d| d.kind_name).unwrap_or_default(), KIND_2);
    }

    #[test]
    fn the_second_game_keeps_money_and_genomes_per_park() {
        let d = save_2();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_2);
        assert_eq!(doc.to_bytes().unwrap(), d);
        let at = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
        assert_eq!(at(&doc, "/Parks/Desert/Money"), 13_662_472);
        assert_eq!(at(&doc, "/Parks/Desert/Rating (%)"), 58);
        assert_eq!(at(&doc, "/Parks").as_object().unwrap().len(), 1);
        assert_eq!(at(&doc, "/Genomes/Tyrannosaurus Rex").as_f64(), Some(48.0));
        assert!(doc.set("/Genomes/Maiasaura", 101.into()).is_err());
        doc.set("/Genomes/Maiasaura", 100.into()).unwrap();
        doc.set("/Genomes/Tyrannosaurus Rex", 0.into()).unwrap();
        doc.set("/Parks/Desert/Money", 5.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(at(&again, "/Parks/Desert/Money"), 5);
        assert_eq!(at(&again, "/Genomes/Maiasaura").as_f64(), Some(100.0));
        let (es, _) = entries(&out).unwrap();
        let db = read(&out, &es[1]).unwrap();
        assert!(cobra_ok(&db));
        let all = database(&db).unwrap();
        let marks: Vec<u8> = parks(&all)[0].1.get("GenomeLibrary").unwrap().rows().iter().map(|(_, g)| db[genome(g).unwrap().2]).collect();
        assert_eq!(marks, [0, 1]);
        for n in 0..db.len() {
            assert!(database(&db[..n]).is_none());
        }
        crate::edit_fuzz::edits_hold("save_2", &d, 30);
    }

    #[test]
    fn an_amount_past_28_bits_takes_five_bytes() {
        let mut c = b"CobraSav\x03\x04Strings>\x02\xf3Tacano\x00\xf3Nublar\x00\xf3GlobalMoney\x00\x02\x02\x00\xf0".to_vec();
        c.extend_from_slice(&1_000_000_000u32.to_be_bytes());
        c.extend_from_slice(&[1, 0xe5, 0xf5, 0xe0, 0xff, b'<']);
        let d = zip(&[("island1", cobra(b"island data")), ("metadata", cobra(b"{}")), ("careerc", cobra(&c)), ("careerdb", cobra(b"db"))]);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Money"], serde_json::json!({"Tacano": 1_000_000_000, "Nublar": 99_999_999}));
        assert!(doc.set("/Money/Tacano", Value::from(1_000_000_001)).is_err());
        doc.set("/Money/Tacano", Value::from(5)).unwrap();
        doc.set("/Money/Nublar", Value::from(6)).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Money"], serde_json::json!({"Tacano": 5, "Nublar": 6}));
    }

    #[test]
    fn other_zips_are_not_this_game() {
        let z = zip(&[("a.txt", b"x".to_vec())]);
        assert!(!looks(&z));
        assert!(!looks(b"PK"));
    }

    /// `JWE_SAVE=<file.career> cargo test --lib jwe -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_save_is_recognised() {
        let Ok(p) = std::env::var("JWE_SAVE") else { return };
        let d = std::fs::read(p).unwrap();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        println!("{}", doc.view);
        assert_eq!(doc.to_bytes().unwrap(), d);
        if doc.view.pointer("/Money").is_some() {
            let first = doc.view["Money"].as_object().unwrap().keys().next().unwrap().clone();
            doc.set(&format!("/Money/{first}"), Value::from(99_999_999)).unwrap();
            let out = doc.to_bytes().unwrap();
            let re = parse(&out).unwrap();
            assert_eq!(re.view.pointer(&format!("/Money/{first}")), Some(&Value::from(99_999_999)));
            println!("rewritten {} -> {} bytes", d.len(), out.len());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
