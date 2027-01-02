//! Cult of the Lamb saves.
//!
//! A slot file is `E`, a 16-byte key, a 16-byte IV and AES-128-CBC (PKCS7) data. Inside is
//! either the game's JSON (`slot_0.json`, before 1.5) or, from 1.5 on (`slot_0.mp`), MessagePack
//! packed in LZ4 blocks: an array whose first element is an extension of type 98 listing the
//! unpacked size of each block that follows. Copies from Apple devices put `ZB` in front of a
//! gzip stream instead.
//!
//! The MessagePack data names nothing: a record is an array and a field is a position in it.
//! `cotl_schema.tsv` holds the names and kinds, which match the JSON save's. A position the
//! table doesn't know (a newer game version) is shown read-only and written back as it was, and
//! so is every record nobody edited.

use crate::tree::{child, f32_value, int_in, Backend, TreeDoc};
use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// The kind name of an opened slot.
pub const KIND: &str = "Cult of the Lamb save";

/// The most of one item the editor writes. The game shows no limit of its own.
pub const MAX_ITEMS: i64 = i32::MAX as i64;

// ---------------------------------------------------------------- wrappers

/// Key and IV stored at the front of the file; written back as they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sealed([u8; 32]);

/// `E` + key + IV + AES data, when what comes out is this game's JSON or packed MessagePack.
pub fn unseal(data: &[u8]) -> Option<(Sealed, Vec<u8>)> {
    let body = data.strip_prefix(b"E")?;
    if body.len() < 48 || body.len() % 16 != 0 {
        return None;
    }
    let (head, body) = body.split_at(32);
    let cipher = || cbc::Decryptor::<aes::Aes128>::new(head[..16].into(), head[16..].into());
    // The first block alone tells, so other files that start with an E cost nothing.
    let mut first: [u8; 16] = body[..16].try_into().ok()?;
    cipher().decrypt_block_mut((&mut first).into());
    let json = first[0] == b'{' && matches!(first[1], b'"' | b'\r' | b'\n' | b' ' | b'}');
    if !json && block_sizes(&first, true).is_none() {
        return None;
    }
    let plain = cipher().decrypt_padded_vec_mut::<Pkcs7>(body).ok()?;
    (!json || std::str::from_utf8(&plain).is_ok()).then(|| (Sealed(head.try_into().unwrap_or([0; 32])), plain))
}

pub fn seal(s: &Sealed, plain: &[u8]) -> Vec<u8> {
    let (key, iv) = s.0.split_at(16);
    let mut out = vec![b'E'];
    out.extend(s.0);
    out.extend(cbc::Encryptor::<aes::Aes128>::new(key.into(), iv.into()).encrypt_padded_vec_mut::<Pkcs7>(plain));
    out
}

/// The packed blocks as the game wrote them, and what they held: unchanged data goes back as is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocks {
    packed: Vec<u8>,
    plain: Vec<u8>,
}

/// Size of the blocks written, small enough for the game's own reader.
const BLOCK: usize = 32_764;
/// Far more than any real slot; a damaged size must not ask for all the memory.
const MAX_PLAIN: usize = 512 << 20;

/// The unpacked sizes listed at the front, and where the first block starts. With `peek`, only
/// the shape of the first few bytes is looked at.
fn block_sizes(d: &[u8], peek: bool) -> Option<(Vec<usize>, usize)> {
    let (Token::Array(n), at) = token(d, 0)? else { return None };
    let (Token::Ext(98, start, end), next) = token(d, at)? else { return None };
    if n < 2 || peek {
        return (n >= 2).then(|| (vec![], next));
    }
    let list = d.get(start..end)?;
    let (mut sizes, mut at) = (Vec::new(), 0);
    while at < list.len() {
        let (Token::Int(size), next) = token(list, at)? else { return None };
        sizes.push(usize::try_from(size).ok()?);
        at = next;
    }
    (sizes.len() == n - 1 && sizes.iter().try_fold(0usize, |a, s| a.checked_add(*s))? <= MAX_PLAIN).then_some((sizes, next))
}

pub fn unpack(d: &[u8]) -> Option<(Blocks, Vec<u8>)> {
    let (sizes, mut at) = block_sizes(d, false)?;
    let mut plain = Vec::new();
    for size in sizes {
        let (Token::Bin(start, end), next) = token(d, at)? else { return None };
        let block = d.get(start..end)?;
        // LZ4 can't shrink data more than about 255 times.
        if size > block.len().checked_mul(256)? {
            return None;
        }
        let out = lz4_flex::block::decompress(block, size).ok()?;
        if out.len() != size {
            return None;
        }
        plain.extend(out);
        at = next;
    }
    (at == d.len()).then(|| (Blocks { packed: d.to_vec(), plain: plain.clone() }, plain))
}

pub fn pack(b: &Blocks, plain: &[u8]) -> Vec<u8> {
    if plain == b.plain {
        return b.packed.clone();
    }
    let parts: Vec<&[u8]> = plain.chunks(BLOCK).collect();
    let mut sizes = Vec::new();
    parts.iter().for_each(|p| put_int(&mut sizes, p.len() as i64));
    let mut out = Vec::new();
    put_len(&mut out, parts.len() + 1, Some((0x90, 16)), [0, 0xdc, 0xdd]);
    match sizes.len() {
        n if n < 256 => out.extend([0xc7, n as u8]),
        n if n < 65_536 => {
            out.push(0xc8);
            out.extend((n as u16).to_be_bytes());
        }
        n => {
            out.push(0xc9);
            out.extend((n as u32).to_be_bytes());
        }
    }
    out.push(98);
    out.extend(sizes);
    for p in parts {
        let c = lz4_flex::block::compress(p);
        put_len(&mut out, c.len(), None, [0xc4, 0xc5, 0xc6]);
        out.extend(c);
    }
    out
}

// ---------------------------------------------------------------- MessagePack

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Nil,
    Bool(bool),
    Int(i64),
    F32(f32),
    F64(f64),
    /// Text, bytes and extensions: where the content starts and ends.
    Str(usize, usize),
    Bin(usize, usize),
    Ext(i8, usize, usize),
    Array(usize),
    Map(usize),
}

/// The value starting at `at`, and where the next one starts (inside it, for arrays and maps).
/// Content that runs past the end of the data is `None`, except an extension's while peeking
/// at a file's first block, whose caller checks the range.
fn token(d: &[u8], at: usize) -> Option<(Token, usize)> {
    let head = *d.get(at)?;
    let at = at + 1;
    let uint = |n: usize| -> Option<u64> { Some(d.get(at..at + n)?.iter().fold(0u64, |a, b| a << 8 | u64::from(*b))) };
    let sized = |n: usize| -> Option<(usize, usize)> {
        let start = at + n;
        let end = start.checked_add(uint(n)? as usize)?;
        (end <= d.len()).then_some((start, end))
    };
    let short = |n: usize| (at + n <= d.len()).then_some((at, at + n));
    let ext = |n: usize, len: usize| -> Option<(Token, usize)> {
        let start = at + n + 1;
        let end = start.checked_add(len)?;
        Some((Token::Ext(*d.get(at + n)? as i8, start, end), end))
    };
    Some(match head {
        0x00..=0x7f => (Token::Int(i64::from(head)), at),
        0x80..=0x8f => (Token::Map(usize::from(head & 15)), at),
        0x90..=0x9f => (Token::Array(usize::from(head & 15)), at),
        0xa0..=0xbf => short(usize::from(head & 31)).map(|(s, e)| (Token::Str(s, e), e))?,
        0xc0 => (Token::Nil, at),
        0xc1 => return None,
        0xc2 | 0xc3 => (Token::Bool(head == 0xc3), at),
        0xc4..=0xc6 => sized(1 << (head - 0xc4)).map(|(s, e)| (Token::Bin(s, e), e))?,
        0xc7..=0xc9 => {
            let n = 1 << (head - 0xc7);
            ext(n, uint(n)? as usize)?
        }
        0xca => (Token::F32(f32::from_bits(uint(4)? as u32)), at + 4),
        0xcb => (Token::F64(f64::from_bits(uint(8)?)), at + 8),
        0xcc..=0xcf => {
            let n = 1 << (head - 0xcc);
            (Token::Int(i64::try_from(uint(n)?).ok()?), at + n)
        }
        0xd0 => (Token::Int(i64::from(uint(1)? as i8)), at + 1),
        0xd1 => (Token::Int(i64::from(uint(2)? as i16)), at + 2),
        0xd2 => (Token::Int(i64::from(uint(4)? as i32)), at + 4),
        0xd3 => (Token::Int(uint(8)? as i64), at + 8),
        0xd4..=0xd8 => ext(0, 1 << (head - 0xd4))?,
        0xd9..=0xdb => sized(1 << (head - 0xd9)).map(|(s, e)| (Token::Str(s, e), e))?,
        0xdc | 0xdd => {
            let n = 2 << (head - 0xdc);
            (Token::Array(uint(n)? as usize), at + n)
        }
        0xde | 0xdf => {
            let n = 2 << (head - 0xde);
            (Token::Map(uint(n)? as usize), at + n)
        }
        0xe0..=0xff => (Token::Int(i64::from(head as i8)), at),
    })
}

/// Deeper than any real save; keeps damaged data from running away.
const MAX_DEPTH: usize = 64;

/// Where the value after the one at `at` starts.
fn skip(d: &[u8], at: usize, depth: usize) -> Option<usize> {
    if depth > MAX_DEPTH {
        return None;
    }
    let (t, mut next) = token(d, at)?;
    let inner = match t {
        Token::Array(n) => n,
        Token::Map(n) => n.checked_mul(2)?,
        _ => 0,
    };
    for _ in 0..inner {
        next = skip(d, next, depth + 1)?;
    }
    (next <= d.len()).then_some(next)
}

/// A length in the shortest form: `fix` is the one-byte form (base, how many fit), then the
/// codes for 1, 2 and 4 bytes (0: no such form).
fn put_len(out: &mut Vec<u8>, n: usize, fix: Option<(u8, usize)>, codes: [u8; 3]) {
    match fix {
        Some((base, room)) if n < room => out.push(base | n as u8),
        _ if n < 256 && codes[0] != 0 => out.extend([codes[0], n as u8]),
        _ if n < 65_536 => {
            out.push(codes[1]);
            out.extend((n as u16).to_be_bytes());
        }
        _ => {
            out.push(codes[2]);
            out.extend((n as u32).to_be_bytes());
        }
    }
}

/// A whole number in the shortest form, as the game writes them.
fn put_int(out: &mut Vec<u8>, n: i64) {
    match n {
        0..=127 | -32..=-1 => out.push(n as u8),
        128..=255 => out.extend([0xcc, n as u8]),
        256..=65_535 => {
            out.push(0xcd);
            out.extend((n as u16).to_be_bytes());
        }
        65_536..=4_294_967_295 => {
            out.push(0xce);
            out.extend((n as u32).to_be_bytes());
        }
        -128..=-33 => out.extend([0xd0, n as u8]),
        -32_768..=-129 => {
            out.push(0xd1);
            out.extend((n as i16).to_be_bytes());
        }
        -2_147_483_648..=-32_769 => {
            out.push(0xd2);
            out.extend((n as i32).to_be_bytes());
        }
        _ => {
            out.push(0xd3);
            out.extend(n.to_be_bytes());
        }
    }
}

// ---------------------------------------------------------------- field names

#[derive(Clone, Debug, PartialEq)]
enum Ty {
    Bool,
    Int,
    F32,
    Str,
    List(Box<Ty>),
    Record(usize),
    /// Shown only.
    Other,
}

struct Field {
    name: String,
    ty: Ty,
}

struct Record {
    name: String,
    fields: Vec<Option<Field>>,
}

/// Every record's fields by position; the first record is the slot itself.
fn schema() -> &'static [Record] {
    static S: OnceLock<Vec<Record>> = OnceLock::new();
    S.get_or_init(|| {
        let text = packed_text!("fmt/data/cotl_schema.tsv");
        let names: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix('@')).collect();
        fn kind(t: &str, names: &[&str]) -> Ty {
            match t.as_bytes().first() {
                Some(b'b') => Ty::Bool,
                Some(b'i') => Ty::Int,
                Some(b'f') => Ty::F32,
                Some(b's') => Ty::Str,
                Some(b'[') => Ty::List(Box::new(kind(&t[1..], names))),
                Some(b'{') => names.iter().position(|n| *n == &t[1..]).map_or(Ty::Other, Ty::Record),
                _ => Ty::Other,
            }
        }
        let mut out: Vec<Record> = Vec::new();
        for l in text.lines().filter(|l| !l.starts_with('#')) {
            if let Some(name) = l.strip_prefix('@') {
                out.push(Record { name: name.into(), fields: vec![] });
                continue;
            }
            let mut parts = l.split('\t');
            let (Some(at), Some(k), Some(name), Some(r)) = (parts.next().and_then(|n| n.parse::<usize>().ok()), parts.next(), parts.next(), out.last_mut()) else { continue };
            if r.fields.len() <= at {
                r.fields.resize_with(at + 1, || None);
            }
            r.fields[at] = Some(Field { name: name.into(), ty: kind(k, &names) });
        }
        out
    })
}

/// What an editable place takes.
#[derive(Clone, Debug, PartialEq)]
enum Leaf {
    Bool,
    Int(i64, i64),
    F32(f64, f64),
    Str,
    /// A whole list, set in one go (items, traits, things unlocked).
    List(Ty),
}

/// Lists the game screen grows and shrinks.
const LISTS: [&str; 11] = [
    "/items",
    "/PlayerFoundTrinkets",
    "/PlayerFoundRelics",
    "/WeaponPool",
    "/CursePool",
    "/UnlockedFleeces",
    "/UnlockedClothing",
    "/FollowerSkinsUnlocked",
    "/DoctrineUnlockedUpgrades",
    "/CultTraits",
    "/UnlockedUpgrades",
];

fn leaf_of(record: &str, name: &str, ty: &Ty) -> Option<Leaf> {
    const I32: (i64, i64) = (i32::MIN as i64, i32::MAX as i64);
    const F32: (f64, f64) = (f32::MIN as f64, f32::MAX as f64);
    let follower = record == "FollowerInfo";
    Some(match ty {
        Ty::Bool => Leaf::Bool,
        Ty::Int => {
            let (lo, hi) = match name {
                "quantity" if record == "InventoryItem" => (0, MAX_ITEMS),
                "XPLevel" | "Age" | "LifeExpectancy" if follower => (0, 65_535),
                _ => I32,
            };
            Leaf::Int(lo, hi)
        }
        Ty::F32 => {
            let need = matches!(name, "Adoration" | "_happiness" | "_satiation" | "_rest" | "_illness" | "_exhaustion" | "_starvation" | "_faith" | "_dissent" | "reeducation");
            let (lo, hi) = if follower && need { (0.0, 100.0) } else { F32 };
            Leaf::F32(lo, hi)
        }
        Ty::Str => Leaf::Str,
        Ty::List(_) if follower && name == "Traits" => Leaf::List(ty.clone()),
        _ => return None,
    })
}

// ---------------------------------------------------------------- reading

struct Reader<'a> {
    d: &'a [u8],
    editable: HashMap<String, usize>,
    leaves: Vec<Leaf>,
}

impl Reader<'_> {
    fn add(&mut self, ptr: &str, leaf: Leaf) {
        self.editable.insert(ptr.to_string(), self.leaves.len());
        self.leaves.push(leaf);
    }

    /// The value at `at` as the table names it, or as plain data when it isn't what the table
    /// says. `owner` is the record it belongs to and its name there.
    fn read(&mut self, at: usize, ty: &Ty, ptr: &str, owner: (&str, &str), depth: usize) -> Option<(Value, usize)> {
        if depth > MAX_DEPTH {
            return None;
        }
        let (t, next) = token(self.d, at)?;
        let v = match (ty, t) {
            (Ty::Bool, Token::Bool(b)) => Value::Bool(b),
            (Ty::Int, Token::Int(n)) => Value::from(n),
            (Ty::F32, Token::F32(f)) if f.is_finite() => f32_value(f),
            (Ty::Str, Token::Str(s, e)) if std::str::from_utf8(&self.d[s..e]).is_ok() => plain(self.d, at, depth)?.0,
            (Ty::List(of), Token::Array(n)) => {
                let mut list = Vec::new();
                let mut next = next;
                for i in 0..n {
                    let (v, after) = self.read(next, of, &format!("{ptr}/{i}"), owner, depth + 1)?;
                    list.push(v);
                    next = after;
                }
                // Whole lists are set at once, by the game screen.
                if LISTS.contains(&ptr) {
                    self.add(ptr, Leaf::List(ty.clone()));
                } else if let Some(l) = leaf_of(owner.0, owner.1, ty) {
                    self.add(ptr, l);
                }
                return Some((Value::Array(list), next));
            }
            (Ty::Record(r), Token::Array(n)) => {
                let record = &schema()[*r];
                let mut m = Map::new();
                let mut next = next;
                for i in 0..n {
                    let (v, after) = match record.fields.get(i).and_then(Option::as_ref) {
                        Some(f) => {
                            let (v, after) = self.read(next, &f.ty, &child(ptr, &f.name), (&record.name, &f.name), depth + 1)?;
                            m.insert(f.name.clone(), v);
                            (Value::Null, after)
                        }
                        None => plain(self.d, next, depth + 1)?,
                    };
                    if !v.is_null() {
                        m.insert(format!("Field {i}"), v);
                    }
                    next = after;
                }
                return Some((Value::Object(m), next));
            }
            _ => return plain(self.d, at, depth),
        };
        if let Some(l) = leaf_of(owner.0, owner.1, ty) {
            self.add(ptr, l);
        }
        Some((v, next))
    }
}

/// Data without names: what the bytes themselves say.
fn plain(d: &[u8], at: usize, depth: usize) -> Option<(Value, usize)> {
    if depth > MAX_DEPTH {
        return None;
    }
    let (t, mut next) = token(d, at)?;
    let v = match t {
        Token::Nil => Value::Null,
        Token::Bool(b) => Value::Bool(b),
        Token::Int(n) => Value::from(n),
        Token::F32(f) if f.is_finite() => f32_value(f),
        Token::F64(f) if f.is_finite() => Value::from(f),
        Token::F32(f) => Value::String(f.to_string()),
        Token::F64(f) => Value::String(f.to_string()),
        Token::Str(s, e) => Value::String(String::from_utf8_lossy(d.get(s..e)?).into_owned()),
        Token::Bin(s, e) | Token::Ext(_, s, e) => {
            let bytes = d.get(s..e)?;
            Value::String(bytes.iter().map(|b| format!("{b:02x}")).collect())
        }
        Token::Array(n) => {
            let mut list = Vec::new();
            for _ in 0..n {
                let (v, after) = plain(d, next, depth + 1)?;
                list.push(v);
                next = after;
            }
            Value::Array(list)
        }
        Token::Map(n) => {
            let mut m = Map::new();
            for _ in 0..n {
                let (k, after) = plain(d, next, depth + 1)?;
                let (v, after) = plain(d, after, depth + 1)?;
                let k = k.as_str().map_or_else(|| k.to_string(), str::to_string);
                crate::tree::insert_unique(&mut m, &k, v);
                next = after;
            }
            Value::Object(m)
        }
    };
    Some((v, next))
}

/// Opens the unpacked data of a slot; `None` when it isn't one.
pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let mut r = Reader { d, editable: HashMap::new(), leaves: vec![] };
    let (view, end) = r.read(0, &Ty::Record(0), "", ("", ""), 0)?;
    let slot = end == d.len() && view.get("items").is_some_and(Value::is_array) && view.get("Followers").is_some_and(Value::is_array) && view.get("SaveUniqueID").is_some();
    if !slot {
        return None;
    }
    let backend = Slot { raw: Arc::new(d.to_vec()), read: Arc::new(view.clone()), leaves: r.leaves };
    Some(TreeDoc::new(view, r.editable, KIND, Box::new(backend)))
}

// ---------------------------------------------------------------- writing

#[derive(Clone, Debug)]
struct Slot {
    raw: Arc<Vec<u8>>,
    /// The values as read, to tell what changed.
    read: Arc<Value>,
    leaves: Vec<Leaf>,
}

const CHANGED: &str = "a part of the save that can't be edited has changed";

impl Slot {
    /// Writes `new`. `old` is what was read for it and where its bytes start: anything equal is
    /// copied, so only edited values and the lists around them are written afresh.
    fn put(&self, out: &mut Vec<u8>, ty: &Ty, new: &Value, old: Option<(&Value, usize)>) -> Result<(), String> {
        let d = &self.raw[..];
        if let Some((_, at)) = old.filter(|(o, _)| *o == new) {
            let end = skip(d, at, 0).ok_or(problem!(Damaged))?;
            out.extend(&d[at..end]);
            return Ok(());
        }
        match ty {
            Ty::Bool => out.push(if new.as_bool().ok_or(problem!(OnOff))? { 0xc3 } else { 0xc2 }),
            Ty::Int => put_int(out, int_in(new, i32::MIN.into(), i32::MAX.into(), "this number")? as i64),
            Ty::F32 => {
                let f = new.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number))? as f32;
                out.push(0xca);
                out.extend(f.to_be_bytes());
            }
            Ty::Str => {
                let t = new.as_str().ok_or(problem!(Text))?;
                put_len(out, t.len(), Some((0xa0, 32)), [0xd9, 0xda, 0xdb]);
                out.extend(t.as_bytes());
            }
            Ty::List(of) => {
                let list = new.as_array().ok_or(problem!(Kind, "must be a list"))?;
                put_len(out, list.len(), Some((0x90, 16)), [0, 0xdc, 0xdd]);
                let mut before = Vec::new();
                if let Some((Value::Array(o), at)) = old {
                    let (_, mut at) = token(d, at).ok_or(problem!(Damaged))?;
                    for v in o {
                        before.push((v, at));
                        at = skip(d, at, 0).ok_or(problem!(Damaged))?;
                    }
                }
                for (i, v) in list.iter().enumerate() {
                    // The entry read at this place, unless removing one before it moved a
                    // record with unknown fields: those are copied from where they were read.
                    let same = |o: &&(&Value, usize)| unknown(o.0).eq(unknown(v));
                    let old = before.get(i).filter(same).or_else(|| before.iter().find(same));
                    self.put(out, of, v, old.copied())?;
                }
            }
            Ty::Record(r) => {
                let record = &schema()[*r];
                let m = new.as_object().ok_or(CHANGED)?;
                match old {
                    Some((Value::Object(o), at)) => {
                        let (Token::Array(n), mut at) = token(d, at).ok_or(problem!(Damaged))? else { return Err(CHANGED.into()) };
                        put_len(out, n, Some((0x90, 16)), [0, 0xdc, 0xdd]);
                        for i in 0..n {
                            let next = skip(d, at, 0).ok_or(problem!(Damaged))?;
                            match record.fields.get(i).and_then(Option::as_ref) {
                                Some(f) => self.put(out, &f.ty, m.get(&f.name).ok_or(CHANGED)?, o.get(&f.name).map(|v| (v, at)))?,
                                None => out.extend(&d[at..next]),
                            }
                            at = next;
                        }
                    }
                    _ if unknown(new).next().is_some() => return Err(CHANGED.into()),
                    _ => {
                        put_len(out, record.fields.len(), Some((0x90, 16)), [0, 0xdc, 0xdd]);
                        for f in &record.fields {
                            match f.as_ref().and_then(|f| Some((f, m.get(&f.name)?))) {
                                Some((f, v)) => self.put(out, &f.ty, v, None)?,
                                None => out.push(0xc0),
                            }
                        }
                    }
                }
            }
            Ty::Other => return Err(CHANGED.into()),
        }
        Ok(())
    }
}

/// The fields of a record the table has no name for.
fn unknown(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten().filter(|(k, _)| k.starts_with("Field "))
}

/// Can the format store `v` as a new value of this kind?
fn fits(ty: &Ty, v: &Value) -> Result<(), String> {
    match ty {
        Ty::Int => int_in(v, i32::MIN.into(), i32::MAX.into(), "this number").map(|_| ()),
        Ty::Str => v.as_str().map(|_| ()).ok_or(problem!(Text).into()),
        Ty::Record(r) => {
            let (m, fields) = (v.as_object().ok_or(CHANGED)?, &schema()[*r].fields);
            for f in fields.iter().flatten() {
                fits(&f.ty, m.get(&f.name).ok_or(CHANGED)?)?;
            }
            if m.len() == fields.iter().flatten().count() + unknown(v).count() { Ok(()) } else { Err(CHANGED.into()) }
        }
        _ => Err(CHANGED.into()),
    }
}

impl Backend for Slot {
    fn write(&self, view: &Value, _changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(self.raw.len() + 64);
        self.put(&mut out, &Ty::Record(0), view, Some((&self.read, 0)))?;
        Ok(out)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.leaves[leaf] {
            Leaf::F32(..) => crate::tree::round_f32(v),
            _ => v,
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match &self.leaves[leaf] {
            Leaf::Bool => v.as_bool().map(|_| ()).ok_or(problem!(OnOff).into()),
            Leaf::Int(lo, hi) => int_in(v, (*lo).into(), (*hi).into(), "this number").map(|_| ()),
            Leaf::F32(lo, hi) => match v.as_f64().map(|f| f64::from(f as f32)) {
                Some(f) if f >= *lo && f <= *hi => Ok(()),
                Some(_) => Err(format!("this must be a number from {lo} to {hi}")),
                None => Err(problem!(Number).into()),
            },
            Leaf::Str => v.as_str().map(|_| ()).ok_or(problem!(Text).into()),
            Leaf::List(Ty::List(of)) => v.as_array().ok_or(problem!(Kind, "must be a list"))?.iter().try_for_each(|e| fits(of, e)),
            Leaf::List(_) => Err(CHANGED.into()),
        }
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;
    #[cfg(test)]
    use crate::formats::{decode, encode, verified, Content, Layer};
    use serde_json::json;

    /// A slot holding `fields` of the first record, with empty lists where the reader needs them,
    /// and one position the table doesn't name.
    pub fn slot(fields: &Value) -> Vec<u8> {
        let mut m = json!({"items": [], "Followers": [], "SaveUniqueID": "x"}).as_object().unwrap().clone();
        m.extend(fields.as_object().unwrap().clone());
        let record = &schema()[0];
        let unknown = 1500;
        let mut out = Vec::new();
        put_len(&mut out, unknown + 1, Some((0x90, 16)), [0, 0xdc, 0xdd]);
        let blank = Slot { raw: Arc::new(vec![]), read: Arc::new(Value::Null), leaves: vec![] };
        for i in 0..=unknown {
            match record.fields.get(i).and_then(Option::as_ref).and_then(|f| Some((f, m.get(&f.name)?))) {
                _ if i == unknown => out.extend([0xcd, 0x00, 0x07]), // a longer form than needed
                Some((f, v)) => blank.put(&mut out, &f.ty, v, None).unwrap(),
                None => out.push(0xc0),
            }
        }
        out
    }

    pub fn file(fields: &Value) -> Vec<u8> {
        let plain = slot(fields);
        let packed = pack(&Blocks { packed: vec![], plain: vec![] }, &plain);
        seal(&Sealed(std::array::from_fn(|i| i as u8 * 7)), &packed)
    }

    #[cfg(test)]
    fn doc(d: &crate::formats::Decoded) -> TreeDoc {
        match &d.content {
            Content::Tree(t) => (**t).clone(),
            _ => panic!("not a tree: {:?}", d.layers),
        }
    }

    #[test]
    fn slot_opens_by_name_and_saves_back_as_it_was() {
        let raw = file(&json!({"items": [{"type": 1, "quantity": 70000, "QuantityReserved": 0}], "CultName": "Flock", "PlayerFoundTrinkets": [3, 4], "BlackSouls": 12}));
        let d = decode(&raw);
        assert!(matches!(d.layers[..], [Layer::CotlSeal(_), Layer::CotlBlocks(_)]), "{:?}", d.layers);
        let t = doc(&d);
        assert_eq!(t.kind_name, KIND);
        assert_eq!(t.view["CultName"], "Flock");
        assert_eq!(t.view["items"][0]["quantity"], 70000);
        assert_eq!(t.view["Field 1500"], 7);
        assert!(!t.editable.contains_key("/Field 1500"));
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
    }

    #[test]
    fn lists_grow_and_shrink_and_the_rest_stays() {
        let raw = file(&json!({
            "items": [{"type": 1, "quantity": 5, "QuantityReserved": 0}, {"type": 2, "quantity": 9, "QuantityReserved": 1}],
            "PlayerFoundTrinkets": [3, 4], "FollowerSkinsUnlocked": ["Cat"], "CultName": "Flock",
        }));
        let d = decode(&raw);
        let mut t = doc(&d);
        t.set("/items", json!([{"type": 2, "quantity": 300, "QuantityReserved": 1}, {"type": 7, "quantity": 1, "QuantityReserved": 0}, {"type": 8, "quantity": 999_999, "QuantityReserved": 0}])).unwrap();
        t.set("/PlayerFoundTrinkets", json!([])).unwrap();
        t.set("/FollowerSkinsUnlocked", json!(["Cat", "Dog"])).unwrap();
        let edited = Content::Tree(Box::new(t.clone()));
        let back = decode(&encode(&d.layers, &edited).unwrap());
        assert!(verified(&back.content, &edited));
        assert_eq!(doc(&back).view, t.view);
        // Refused: more than the editor writes, an entry that isn't an item.
        assert!(t.set("/items", json!([5])).is_err());
        assert!(t.set("/items", json!([{"type": 2}])).is_err());
        assert!(t.set("/PlayerFoundTrinkets", json!(["a"])).is_err());
        assert!(t.set("/PlayerFoundTrinkets", json!([5_000_000_000i64])).is_err());
    }

    #[test]
    fn items_with_a_field_the_table_lacks_keep_it() {
        // Two items of a later version, each with a fourth value.
        let mut plain = slot(&json!({"CultName": "Flock", "items": [{"type": 77, "quantity": 5, "QuantityReserved": 0}, {"type": 78, "quantity": 9, "QuantityReserved": 0}]}));
        for (kind, extra) in [(77u8, 41u8), (78, 42)] {
            let at = plain.windows(2).position(|w| w == [0x93, kind]).unwrap();
            plain[at] = 0x94;
            plain.insert(at + 4, extra);
        }
        let mut t = parse(&plain).unwrap();
        assert_eq!(t.view["items"][1]["Field 3"], 42);
        t.set("/items", json!([{"type": 78, "quantity": 10, "QuantityReserved": 0, "Field 3": 42}, {"type": 7, "quantity": 1, "QuantityReserved": 0}])).unwrap();
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view, t.view);
        t.set("/items", json!([{"type": 78, "quantity": 10, "QuantityReserved": 0, "Field 3": 43}])).unwrap();
        assert!(t.to_bytes().is_err());
    }

    #[test]
    fn one_number_changes_only_its_own_bytes() {
        let plain = slot(&json!({"CultName": "Flock", "BlackSouls": 12, "items": [{"type": 1, "quantity": 5, "QuantityReserved": 0}]}));
        let mut t = parse(&plain).unwrap();
        t.set("/items/0/quantity", json!(6)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), plain.len());
        assert_eq!(out.iter().zip(&plain).filter(|(a, b)| a != b).count(), 1);
        assert!(t.set("/items/0/quantity", json!(5_000_000_000i64)).is_err());
        assert!(t.set("/items/0/quantity", json!(-1)).is_err());
    }

    #[test]
    fn follower_traits_and_needs_have_limits() {
        let f = json!([{"_name": "Player", "ID": 1, "XPLevel": 2, "Age": 30, "Adoration": 12.5, "Traits": [4, 9], "_satiation": 80.0}]);
        let mut t = parse(&slot(&json!({ "Followers": f }))).unwrap();
        assert_eq!(t.view["Followers"][0]["Adoration"], 12.5);
        t.set("/Followers/0/Traits", json!([4])).unwrap();
        t.set("/Followers/0/XPLevel", json!(40)).unwrap();
        assert!(t.set("/Followers/0/XPLevel", json!(-1)).is_err());
        assert!(t.set("/Followers/0/Adoration", json!(101)).is_err());
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view, t.view);
    }

    #[test]
    fn older_encrypted_json_and_apple_copies() {
        let s = Sealed([9; 32]);
        let text = br#"{"SaveUniqueID":"a","items":[],"Followers":[]}"#;
        let raw = seal(&s, text);
        let d = decode(&raw);
        assert!(matches!(d.layers[..], [Layer::CotlSeal(_)]));
        assert!(matches!(d.content, Content::Json { .. }));
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
        let d = decode(&encode(&[Layer::CotlZb, Layer::Gzip], &d.content).unwrap());
        assert_eq!(d.layers, vec![Layer::CotlZb, Layer::Gzip]);
        assert!(matches!(d.content, Content::Json { .. }));
    }

    #[test]
    fn damaged_files_are_refused() {
        let raw = file(&json!({"CultName": "Flock"}));
        for cut in (0..raw.len()).step_by(7) {
            decode(&raw[..cut]);
        }
        let plain = slot(&json!({"CultName": "Flock"}));
        for cut in 0..plain.len().min(600) {
            assert!(parse(&plain[..cut]).is_none());
        }
        for i in 0..plain.len().min(3000) {
            let mut p = plain.clone();
            p[i] ^= 0x5A;
            parse(&p);
        }
        // A length far past the end of the data.
        assert!(parse(&[0xdd, 0xff, 0xff, 0xff, 0xff]).is_none());
        let deep = [vec![0x91; 100_000], vec![0xc0]].concat();
        assert!(skip(&deep, 0, 0).is_none());
        assert!(!raw.is_empty());
    }

    #[test]
    fn numbers_take_the_shortest_form() {
        for n in [0, 127, 128, 255, 256, 65_535, 65_536, 4_294_967_295, 4_294_967_296, -1, -32, -33, -128, -129, -32_768, -32_769, i64::from(i32::MIN), i64::MIN] {
            let mut out = Vec::new();
            put_int(&mut out, n);
            assert_eq!(token(&out, 0), Some((Token::Int(n), out.len())), "{n}");
        }
    }

    /// Set COTL_SAVES to a folder of real slots to check them.
    #[test]
    #[ignore]
    fn real_slots() {
        for f in std::fs::read_dir(std::env::var("COTL_SAVES").unwrap()).unwrap() {
            let p = f.unwrap().path();
            let raw = std::fs::read(&p).unwrap();
            let d = decode(&raw);
            assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "{p:?}");
            if let Content::Tree(t) = &d.content {
                println!("{p:?} {} values, unnamed {:?}", t.editable.len(), t.view.as_object().unwrap().keys().filter(|k| k.starts_with("Field ")).collect::<Vec<_>>());
                // Written afresh from nothing but the values, the data is the same.
                let blank = Slot { raw: Arc::new(vec![]), read: Arc::new(Value::Null), leaves: vec![] };
                let mut items = Vec::new();
                blank.put(&mut items, &Ty::List(Box::new(Ty::Record(schema().iter().position(|r| r.name == "InventoryItem").unwrap()))), &t.view["items"], None).unwrap();
                let plain = t.to_bytes().unwrap();
                assert!(crate::fmt::find_bytes(&plain, &items).is_some(), "items written afresh match the game's own bytes");
                // An edited copy, for reading with another program.
                if let Ok(out) = std::env::var("COTL_OUT") {
                    let mut e = (**t).clone();
                    let mut items = e.view["items"].as_array().unwrap().clone();
                    items[0]["quantity"] = json!(123_456);
                    items.remove(1);
                    items.push(json!({"type": 7, "quantity": 77, "QuantityReserved": 0}));
                    e.set("/items", Value::Array(items)).unwrap();
                    e.set("/PlayerFoundTrinkets", json!([1, 2, 3])).unwrap();
                    e.set("/Followers/0/XPLevel", json!(42)).unwrap();
                    e.set("/Followers/0/Traits", json!([4, 9])).unwrap();
                    std::fs::write(out, encode(&d.layers, &Content::Tree(Box::new(e))).unwrap()).unwrap();
                }
            } else {
                println!("{p:?} {:?}", d.layers);
            }
        }
    }
}
