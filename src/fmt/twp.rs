//! Thimbleweed Park saves (`Savegame<N>.save`, always 500,016 bytes). The file is encrypted as a
//! whole with XXTEA. The plain data is 500,000 bytes, then a 16-byte footer: a byte sum (started at
//! 0x6583463) of those 500,000 bytes, the save time, and eight padding bytes.
//!
//! The data is a GGPack dictionary: values typed by a byte (null, dictionary, array, text, whole
//! number, decimal number), with keys, texts and numbers kept as indexes into one string table at
//! the end. A number is changed by pointing its index at another string, added to the table when
//! it isn't there yet. The key and the layout follow engge by scemino (MIT).
//!
//! Return to Monkey Island (`Savegame<N>.save`) keeps the same dictionary with indexes of two
//! bytes, no footer and no sum. Its size is a multiple of 10,000 bytes plus 100, and what is left
//! after the strings is whatever was in memory. Each byte is XORed with the next one of a run of
//! 65,536 that repeats; where in the run a file starts depends only on its size. The run was
//! worked out from public saves: the first bytes of every save are the same, which finds the start.

use crate::tree::{child, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "Thimbleweed Park save";
pub const MONKEY: &str = "Return to Monkey Island save";
const SIZE: usize = 500_016;
const BODY: usize = 500_000;
const KEY: [u32; 4] = [0xAEA4_EDF3, 0xAFF8_332A, 0xB5A2_DBB4, 0x9B4B_A022];
const DELTA: u32 = 0x9E37_79B9;
const HASH_START: u32 = 0x0658_3463;
/// The mark of the dictionary, and a 1.
const HEAD: [u8; 8] = [1, 2, 3, 4, 1, 0, 0, 0];
static RUN: &[u8; 0x1_0000] = include_bytes!("data/monkey_island.bin");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Game {
    Thimbleweed,
    /// Where in the run the file starts.
    Monkey { start: usize },
}

impl Game {
    /// How many bytes an index into the strings has.
    fn width(self) -> usize {
        if self == Game::Thimbleweed {
            4
        } else {
            2
        }
    }

    /// Where the dictionary and its strings have to end.
    fn body(self, plain: &[u8]) -> usize {
        if self == Game::Thimbleweed {
            BODY
        } else {
            plain.len()
        }
    }

    fn put_index(self, p: &mut [u8], at: usize, index: usize) -> Result<(), String> {
        let n = self.width();
        if index >> (8 * n) != 0 {
            return Err(problem!(NoRoom, "the save has no room for more numbers").into());
        }
        p[at..at + n].copy_from_slice(&index.to_le_bytes()[..n]);
        Ok(())
    }

    fn index_at(self, p: &[u8], at: usize) -> Option<usize> {
        if self == Game::Thimbleweed {
            u32_at(p, at).map(|v| v as usize)
        } else {
            super::bytes::size16_at(p, at)
        }
    }

    fn pack(self, plain: &[u8]) -> Vec<u8> {
        match self {
            Game::Thimbleweed => encrypt(plain),
            Game::Monkey { start } => run(plain, start),
        }
    }
}

/// Mixes the run into the bytes, or takes it out again.
fn run(d: &[u8], start: usize) -> Vec<u8> {
    d.iter().zip(RUN.iter().cycle().skip(start)).map(|(a, b)| a ^ b).collect()
}

/// A Return to Monkey Island save as it is before the run is mixed in.
fn unpack_monkey(raw: &[u8]) -> Option<(usize, Vec<u8>)> {
    if raw.len() % 10_000 != 100 || !(20_000..4_000_000).contains(&raw.len()) {
        return None;
    }
    let start = (0..RUN.len()).find(|&s| (0..HEAD.len()).all(|i| raw[i] ^ RUN[(s + i) % RUN.len()] == HEAD[i]))?;
    let plain = run(raw, start);
    // The dictionary ends right where the strings begin.
    let strings = u32_at(&plain, 8)? as usize;
    (plain[12] == 2 && plain.get(strings.checked_sub(1)?..=strings)? == [2, 7]).then_some((start, plain))
}

fn mx(sum: u32, y: u32, z: u32, p: usize, e: u32) -> u32 {
    (((z >> 5) ^ (y << 2)).wrapping_add((y >> 3) ^ (z << 4))) ^ ((sum ^ y).wrapping_add(KEY[(p & 3) ^ e as usize] ^ z))
}

fn words(d: &[u8]) -> Vec<u32> {
    d.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

fn bytes(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn decrypt(d: &[u8]) -> Vec<u8> {
    let mut v = words(d);
    let n = v.len();
    let mut rounds = 6 + 52 / n as u32;
    let mut sum = rounds.wrapping_mul(DELTA);
    let mut y = v[0];
    while rounds > 0 {
        let e = (sum >> 2) & 3;
        for p in (1..n).rev() {
            let z = v[p - 1];
            v[p] = v[p].wrapping_sub(mx(sum, y, z, p, e));
            y = v[p];
        }
        let z = v[n - 1];
        v[0] = v[0].wrapping_sub(mx(sum, y, z, 0, e));
        y = v[0];
        sum = sum.wrapping_sub(DELTA);
        rounds -= 1;
    }
    bytes(&v)
}

fn encrypt(d: &[u8]) -> Vec<u8> {
    let mut v = words(d);
    let n = v.len();
    let mut rounds = 6 + 52 / n as u32;
    let mut sum = 0u32;
    let mut z = v[n - 1];
    while rounds > 0 {
        sum = sum.wrapping_add(DELTA);
        let e = (sum >> 2) & 3;
        for p in 0..n - 1 {
            let y = v[p + 1];
            v[p] = v[p].wrapping_add(mx(sum, y, z, p, e));
            z = v[p];
        }
        let y = v[0];
        v[n - 1] = v[n - 1].wrapping_add(mx(sum, y, z, n - 1, e));
        z = v[n - 1];
        rounds -= 1;
    }
    bytes(&v)
}

fn hash(body: &[u8]) -> u32 {
    body.iter().fold(HASH_START, |a, &b| a.wrapping_add(u32::from(b)))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    super::bytes::u32_at(d, at)
}

/// The plain 500,016 bytes, when the file is a Thimbleweed Park save.
fn unpack(raw: &[u8]) -> Option<Vec<u8>> {
    if raw.len() != SIZE {
        return None;
    }
    let p = decrypt(raw);
    (u32_at(&p, BODY)? == hash(&p[..BODY]) && p.starts_with(&[1, 2, 3, 4])).then_some(p)
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some()
}

pub fn looks_monkey(d: &[u8]) -> bool {
    unpack_monkey(d).is_some()
}

/// The string table: where it starts, and the offset of every string.
struct Table {
    start: usize,
    offsets: Vec<usize>,
}

fn table(p: &[u8], body: usize) -> Result<Table, String> {
    let start = u32_at(p, 8).ok_or(problem!(Missing, "no string table"))? as usize;
    if p.get(start) != Some(&7) {
        return Err(problem!(Missing, "the string table is missing").into());
    }
    let mut offsets = Vec::new();
    let mut i = start + 1;
    loop {
        let o = u32_at(p, i).ok_or(problem!(CutOff, "the string table runs past the end"))?;
        i += 4;
        if o == u32::MAX {
            break;
        }
        if o as usize >= body {
            return Err(problem!(CutOff, "a string lies past the end").into());
        }
        offsets.push(o as usize);
    }
    if p.get(i) != Some(&8) {
        return Err(problem!(Damaged, "the string table is damaged").into());
    }
    if offsets.iter().any(|&o| o <= i) {
        return Err("a string lies before the string table".into());
    }
    Ok(Table { start, offsets })
}

/// Where the string at `o` ends (its NUL byte). Strings in these saves are short names
/// and numbers, so a very long one means the file is damaged.
fn string_end(p: &[u8], o: usize) -> Result<usize, String> {
    let n = p[o..p.len().min(o + MAX_STRING)].iter().position(|&c| c == 0).ok_or(problem!(Missing, "a string has no end"))?;
    Ok(o + n)
}

const MAX_STRING: usize = 4096;
/// Most text the reader copies out of one save, so that one string used many times
/// cannot take all the memory.
const MAX_COPIED: usize = 64 << 20;

fn text_at(p: &[u8], o: usize) -> Result<&str, String> {
    let end = string_end(p, o)?;
    std::str::from_utf8(&p[o..end]).map_err(|_| "a string is not text".to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Num {
    Whole,
    Decimal,
}

#[derive(Clone, Debug)]
struct Leaf {
    /// Where the string index of the value is.
    at: usize,
    num: Num,
}

#[derive(Clone, Debug)]
struct Back {
    game: Game,
    plain: Vec<u8>,
    leaves: Vec<Leaf>,
}

fn number_text(v: &Value, num: Num) -> Result<String, String> {
    match num {
        Num::Whole => {
            let i = v.as_i64().ok_or(problem!(Whole))?;
            i32::try_from(i).map_err(|_| problem!(OutOfRange).to_string())?;
            Ok(i.to_string())
        }
        Num::Decimal => {
            let f = v.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number))?;
            // The game reads these as 32-bit floats.
            let f = f as f32;
            if !f.is_finite() {
                return Err(problem!(OutOfRange).into());
            }
            Ok(f.to_string())
        }
    }
}

impl Back {
    fn rebuild(&self, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = self.plain.clone();
        let (game, body) = (self.game, self.game.body(&p));
        let t = table(&p, body)?;
        let mut known: HashMap<String, usize> = HashMap::new();
        for (i, &o) in t.offsets.iter().enumerate() {
            if let Ok(s) = text_at(&p, o) {
                if !known.contains_key(s) {
                    known.insert(s.to_string(), i);
                }
            }
        }
        let mut added: Vec<String> = Vec::new();
        for (id, v) in changes {
            let l = self.leaves.get(*id).ok_or(problem!(NotInGame))?;
            let s = number_text(v, l.num)?;
            // A value put back to what the file had keeps its own string, even when the
            // table holds the same text twice.
            let was = game.index_at(&self.plain, l.at).ok_or(problem!(NotInGame))?;
            if t.offsets.get(was).is_some_and(|&o| text_at(&self.plain, o).is_ok_and(|w| w == s)) {
                game.put_index(&mut p, l.at, was)?;
                continue;
            }
            let index = match known.get(&s) {
                Some(&i) => i,
                None => {
                    let i = t.offsets.len() + added.len();
                    known.insert(s.clone(), i);
                    added.push(s);
                    i
                }
            };
            game.put_index(&mut p, l.at, index)?;
        }
        if !added.is_empty() {
            // Every new string needs one more offset in the list, which moves the strings
            // after it along by four bytes each.
            let list_end = t.start + 1 + 4 * t.offsets.len();
            let mut strings_end = list_end + 5;
            for &o in &t.offsets {
                strings_end = strings_end.max(string_end(&p, o)? + 1);
            }
            let shift = 4 * added.len();
            let mut out = p[..list_end].to_vec();
            let mut offsets: Vec<usize> = t.offsets.iter().map(|o| o + shift).collect();
            let mut tail = p[list_end + 4..strings_end].to_vec(); // after the end mark
            let mut next = strings_end + shift;
            for s in &added {
                offsets.push(next);
                tail.extend_from_slice(s.as_bytes());
                tail.push(0);
                next += s.len() + 1;
            }
            out.truncate(t.start + 1);
            for o in offsets {
                out.extend_from_slice(&(o as u32).to_le_bytes());
            }
            out.extend_from_slice(&u32::MAX.to_le_bytes());
            out.extend_from_slice(&tail);
            if out.len() > body {
                return Err(problem!(NoRoom, "the save has no room for more numbers").into());
            }
            out.resize(body, 0);
            out.extend_from_slice(&p[body..]);
            p = out;
        }
        if game == Game::Thimbleweed {
            let h = hash(&p[..BODY]);
            p[BODY..BODY + 4].copy_from_slice(&h.to_le_bytes());
        }
        Ok(p)
    }
}

impl Backend for Back {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let plain = if changes.is_empty() { self.plain.clone() } else { self.rebuild(changes)? };
        Ok(self.game.pack(&plain))
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        number_text(v, self.leaves[leaf].num).map(|_| ())
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.leaves[leaf].num {
            Num::Decimal => crate::tree::round_f32(v),
            Num::Whole => v,
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct Reader<'a> {
    game: Game,
    p: &'a [u8],
    t: Table,
    pos: usize,
    depth: usize,
    copied: usize,
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.p.get(self.pos).ok_or(problem!(CutOff))?;
        self.pos += 1;
        Ok(b)
    }

    fn count(&mut self) -> Result<u32, String> {
        let v = u32_at(self.p, self.pos).ok_or(problem!(CutOff))?;
        self.pos += 4;
        Ok(v)
    }

    fn string(&mut self) -> Result<String, String> {
        let i = self.game.index_at(self.p, self.pos).ok_or(problem!(CutOff))?;
        self.pos += self.game.width();
        let o = *self.t.offsets.get(i).ok_or("a string index is out of range")?;
        let s = text_at(self.p, o)?;
        self.copied += 2 * s.len() + 16;
        if self.copied > MAX_COPIED {
            return Err("the save repeats too much text".into());
        }
        Ok(s.to_string())
    }

    fn value(&mut self, ptr: &str) -> Result<Value, String> {
        self.depth += 1;
        if self.depth > 100 {
            return Err(problem!(Layout, "nested too deeply").into());
        }
        if self.pos >= self.t.start {
            return Err("the values run into the string table".into());
        }
        let v = match self.byte()? {
            1 => Value::Null,
            2 => {
                let n = self.count()?;
                let mut m = Map::new();
                for _ in 0..n {
                    let k = self.string()?;
                    let key = crate::tree::unique_key(&m, &k);
                    let v = self.value(&child(ptr, &key))?;
                    m.insert(key, v);
                }
                if self.byte()? != 2 {
                    return Err(problem!(CutOff, "a dictionary has no end").into());
                }
                Value::Object(m)
            }
            3 => {
                let n = self.count()?;
                let mut a = Vec::new();
                for i in 0..n as usize {
                    a.push(self.value(&child(ptr, &i.to_string()))?);
                }
                if self.byte()? != 3 {
                    return Err(problem!(CutOff, "a list has no end").into());
                }
                Value::Array(a)
            }
            4 => Value::String(self.string()?),
            // A point, a box and an outline, written as text: `(12,-40)`.
            9..=11 if self.game != Game::Thimbleweed => Value::String(self.string()?),
            t @ (5 | 6) => {
                let at = self.pos;
                let s = self.string()?;
                let num = if t == 5 { Num::Whole } else { Num::Decimal };
                let v = match num {
                    Num::Whole => s.parse::<i64>().ok().filter(|i| i32::try_from(*i).is_ok()).map(Value::from),
                    Num::Decimal => s.parse::<f32>().ok().filter(|f| f.is_finite()).map(crate::tree::f32_value),
                };
                match v {
                    Some(v) => {
                        self.editable.insert(ptr.to_string(), self.leaves.len());
                        self.leaves.push(Leaf { at, num });
                        v
                    }
                    // Kept as it is written.
                    None => Value::String(s),
                }
            }
            t => return Err(problem!(Layout, fmt "unknown value type {t}")),
        };
        self.depth -= 1;
        Ok(v)
    }
}

pub fn parse(raw: &[u8]) -> Result<TreeDoc, String> {
    tree(Game::Thimbleweed, unpack(raw).ok_or(problem!(OtherFile, "not a Thimbleweed Park save"))?, KIND)
}

pub fn parse_monkey(raw: &[u8]) -> Result<TreeDoc, String> {
    let (start, plain) = unpack_monkey(raw).ok_or(problem!(OtherFile, "not a Return to Monkey Island save"))?;
    tree(Game::Monkey { start }, plain, MONKEY)
}

fn tree(game: Game, p: Vec<u8>, kind: &str) -> Result<TreeDoc, String> {
    let t = table(&p, game.body(&p))?;
    let mut r = Reader { game, p: &p, t, pos: 12, depth: 0, copied: 0, leaves: vec![], editable: HashMap::new() };
    let root = r.value("")?;
    if !root.is_object() {
        return Err(problem!(Missing, "the save holds no dictionary").into());
    }
    let (leaves, editable) = (r.leaves, r.editable);
    Ok(TreeDoc::new(root, editable, kind, Box::new(Back { game, plain: p, leaves }))
        .with_note(crate::i18n::tr("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small save: { "gameTime": 12.5, "globals": { "dust": 3, "name": "Ray" }, "list": [1, null] }.
    fn sample() -> Vec<u8> {
        let mut v = plain(4);
        v.resize(BODY, 0);
        let h = hash(&v);
        v.extend_from_slice(&h.to_le_bytes());
        v.extend_from_slice(&1_700_000_000u32.to_le_bytes());
        v.extend_from_slice(&[7; 8]);
        encrypt(&v)
    }

    /// The dictionary and its strings, with indexes of so many bytes.
    fn plain(width: usize) -> Vec<u8> {
        let strings = ["gameTime", "12.5", "globals", "dust", "3", "name", "Ray", "list", "1"];
        let idx = |s: &str| strings.iter().position(|x| *x == s).unwrap() as u32;
        let mut v: Vec<u8> = vec![1, 2, 3, 4, 1, 0, 0, 0, 0, 0, 0, 0];
        let index = |v: &mut Vec<u8>, s: &str| v.extend_from_slice(&idx(s).to_le_bytes()[..width]);
        let put = |v: &mut Vec<u8>, n: u32| v.extend_from_slice(&n.to_le_bytes());
        v.push(2);
        put(&mut v, 3);
        index(&mut v, "gameTime");
        v.push(6);
        index(&mut v, "12.5");
        index(&mut v, "globals");
        v.push(2);
        put(&mut v, 2);
        index(&mut v, "dust");
        v.push(5);
        index(&mut v, "3");
        index(&mut v, "name");
        v.push(4);
        index(&mut v, "Ray");
        v.push(2);
        index(&mut v, "list");
        v.push(3);
        put(&mut v, 2);
        v.push(5);
        index(&mut v, "1");
        v.push(1);
        v.push(3);
        v.push(2);
        let plo = v.len() as u32;
        v[8..12].copy_from_slice(&plo.to_le_bytes());
        v.push(7);
        let mut at = v.len() + 4 * strings.len() + 4 + 1;
        for s in strings {
            put(&mut v, at as u32);
            at += s.len() + 1;
        }
        put(&mut v, u32::MAX);
        v.push(8);
        for s in strings {
            v.extend_from_slice(s.as_bytes());
            v.push(0);
        }
        v
    }

    #[test]
    fn return_to_monkey_island_reads_and_edits() {
        // The name as the kind of value that a point is.
        let mut raw = plain(2);
        let at = raw.windows(3).position(|w| w == [4, 6, 0]).unwrap();
        raw[at] = 9;
        raw.resize(40_100, 9);
        let raw = run(&raw, 65_000);
        assert!(looks_monkey(&raw) && !looks(&raw));
        let mut doc = parse_monkey(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/globals/dust", 75.into()).unwrap();
        doc.set("/list/0", 3.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), raw.len());
        let back = parse_monkey(&out).unwrap();
        assert_eq!((&back.view["globals"]["dust"], &back.view["list"][0]), (&75.into(), &3.into()));
        assert_eq!((&back.view["globals"]["name"], back.view["gameTime"].as_f64()), (&"Ray".into(), Some(12.5)));
        assert!(!looks_monkey(&raw[..40_000]) && !looks_monkey(&[0; 40_100]));
        crate::edit_fuzz::edits_hold("sample", &raw, 30);
    }

    #[test]
    fn strings_before_the_table_are_refused() {
        let mut plain = decrypt(&sample());
        let start = u32_at(&plain, 8).unwrap() as usize;
        plain[start + 1..start + 5].copy_from_slice(&0u32.to_le_bytes());
        let h = hash(&plain[..BODY]);
        plain[BODY..BODY + 4].copy_from_slice(&h.to_le_bytes());
        assert!(parse(&encrypt(&plain)).is_err());
    }

    #[test]
    fn cipher_round_trips() {
        let d: Vec<u8> = (0..64u8).collect();
        assert_eq!(decrypt(&encrypt(&d)), d);
    }

    #[test]
    fn reads_and_edits() {
        let raw = sample();
        assert!(looks(&raw));
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view.pointer("/globals/dust").unwrap(), 3);
        assert_eq!(doc.view.pointer("/globals/name").unwrap(), "Ray");
        assert_eq!(doc.view.pointer("/gameTime").unwrap().as_f64(), Some(12.5));
        // "1" is already in the table; 75 is not.
        doc.set("/globals/dust", 1.into()).unwrap();
        doc.set("/list/0", 75.into()).unwrap();
        assert!(doc.set("/globals/dust", Value::from(1i64 << 40)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), SIZE);
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/globals/dust").unwrap(), 1);
        assert_eq!(back.view.pointer("/list/0").unwrap(), 75);
        assert_eq!(back.view.pointer("/globals/name").unwrap(), "Ray");
        assert_eq!(back.view.pointer("/gameTime").unwrap().as_f64(), Some(12.5));
        // The save time and padding are kept.
        assert_eq!(unpack(&out).unwrap()[BODY + 4..], unpack(&raw).unwrap()[BODY + 4..]);
    }

    #[test]
    fn other_files_of_the_size_are_left_alone() {
        assert!(!looks(&vec![0u8; SIZE]));
        assert!(!looks(&vec![0xFFu8; SIZE]));
        let mut raw = sample();
        raw[100] ^= 1;
        assert!(!looks(&raw));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
