//! RPG Maker 2000 and 2003: saves (`Save01.lsd`) and the names in a game's database
//! (`RPG_RT.ldb`, `RPG_RT.lmt`). The chunk numbers follow liblcf (MIT).
//!
//! A file is a list of numbered chunks, some holding chunks of their own. A save is taken apart
//! only where a value is shown; every other chunk is kept as the bytes it was, and a file is
//! accepted only when putting it together again gives the same bytes.

use super::rpgmaker_data::{Db, Entry};
use crate::tree::{int_in, Backend, TreeDoc};
use encoding_rs::Encoding;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};

pub const KIND: &str = "RPG Maker 2000/2003 save";
pub const PARTY: &str = "Party";
pub const ACTORS: &str = "Characters";
pub const VARIABLES: &str = "Variables";
pub const SWITCHES: &str = "Switches";
pub const SYSTEM: &str = "System";

const HEADER: &[u8] = b"\x0bLcfSaveData";

// ------------------------------------------------------------------ chunks

fn number(d: &[u8], pos: &mut usize) -> Result<u32, String> {
    let mut v: u32 = 0;
    for _ in 0..5 {
        let b = *d.get(*pos).ok_or(problem!(CutOff, "unexpected end of data"))?;
        *pos += 1;
        v = (v << 7) | u32::from(b & 0x7F);
        if b < 0x80 {
            return Ok(v);
        }
    }
    Err(problem!(Damaged, "bad number").into())
}

fn put_number(out: &mut Vec<u8>, v: u32) {
    let mut shift = 28;
    while shift > 0 && v >> shift == 0 {
        shift -= 7;
    }
    while shift > 0 {
        out.push(((v >> shift) & 0x7F) as u8 | 0x80);
        shift -= 7;
    }
    out.push((v & 0x7F) as u8);
}

fn int_bytes(v: i64) -> Vec<u8> {
    let mut out = vec![];
    put_number(&mut out, v as i32 as u32);
    out
}

/// A run of numbered chunks, with the zero that closes it when it has one.
#[derive(Clone, Debug, Default, PartialEq)]
struct Chunks {
    list: Vec<(u32, Vec<u8>)>,
    closed: bool,
}

impl Chunks {
    /// Reads chunks up to the closing zero or the end of `d`.
    fn read(d: &[u8], pos: &mut usize) -> Result<Chunks, String> {
        let mut out = Chunks::default();
        while *pos < d.len() {
            let id = number(d, pos)?;
            if id == 0 {
                out.closed = true;
                break;
            }
            let n = number(d, pos)? as usize;
            let end = pos.checked_add(n).filter(|e| *e <= d.len()).ok_or(problem!(CutOff, "chunk runs past the end"))?;
            out.list.push((id, d[*pos..end].to_vec()));
            *pos = end;
        }
        Ok(out)
    }
    fn all(d: &[u8]) -> Result<Chunks, String> {
        let mut pos = 0;
        let c = Chunks::read(d, &mut pos)?;
        if pos != d.len() {
            return Err(problem!(Damaged, "data after the last chunk").into());
        }
        Ok(c)
    }
    fn write(&self, out: &mut Vec<u8>) {
        for (id, b) in &self.list {
            put_number(out, *id);
            put_number(out, b.len() as u32);
            out.extend_from_slice(b);
        }
        if self.closed {
            out.push(0);
        }
    }
    fn get(&self, id: u32) -> Option<&[u8]> {
        self.list.iter().find(|(i, _)| *i == id).map(|(_, b)| b.as_slice())
    }
    /// Replaces a chunk, or adds it where its number belongs.
    fn set(&mut self, id: u32, b: Vec<u8>) {
        match self.list.iter_mut().find(|(i, _)| *i == id) {
            Some(c) => c.1 = b,
            None => {
                let at = self.list.iter().position(|(i, _)| *i > id).unwrap_or(self.list.len());
                self.list.insert(at, (id, b));
            }
        }
    }
    fn int(&self, id: u32) -> Option<i64> {
        let b = self.get(id)?;
        let mut pos = 0;
        let v = number(b, &mut pos).ok()?;
        (pos == b.len()).then_some(i64::from(v as i32))
    }
    fn shorts(&self, id: u32) -> Option<Vec<i64>> {
        let b = self.get(id)?;
        (b.len() % 2 == 0).then(|| b.chunks_exact(2).map(|c| i64::from(i16::from_le_bytes([c[0], c[1]]))).collect())
    }
}

/// A list of numbered records, each a run of chunks.
fn read_array(d: &[u8]) -> Result<Vec<(u32, Chunks)>, String> {
    let mut pos = 0;
    let n = number(d, &mut pos)? as usize;
    if n > d.len() {
        return Err(problem!(Damaged, "bad count").into());
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let id = number(d, &mut pos)?;
        let c = Chunks::read(d, &mut pos)?;
        if !c.closed {
            return Err("record not closed".into());
        }
        out.push((id, c));
    }
    if pos != d.len() {
        return Err(problem!(Damaged, "data after the last record").into());
    }
    Ok(out)
}

fn write_array(a: &[(u32, Chunks)]) -> Vec<u8> {
    let mut out = vec![];
    put_number(&mut out, a.len() as u32);
    for (id, c) in a {
        put_number(&mut out, *id);
        c.write(&mut out);
    }
    out
}

// ------------------------------------------------------------------ text

/// The code page a file's text is in: these games keep it in the one of the PC they were made on.
/// `None` when plain English letters are all there is, which look the same in every one of them.
fn guess(texts: &[&[u8]]) -> Option<&'static Encoding> {
    let all: Vec<u8> = texts.join(&b'\n');
    if all.is_ascii() {
        return None;
    }
    Some(if std::str::from_utf8(&all).is_ok() { encoding_rs::UTF_8 } else { code_page(&all) })
}

/// The code page of a text that isn't UTF-8.
pub fn code_page(all: &[u8]) -> &'static Encoding {
    // Japanese games are by far the most common; Western accents seldom make whole Shift-JIS text.
    // One accented letter and the plain one after it can: a lone kanji inside a word proves nothing.
    let (t, _, bad) = encoding_rs::SHIFT_JIS.decode(all);
    let kana = |c: char| matches!(c, '\u{3040}'..='\u{30FF}');
    let wide = |c: char| kana(c) || matches!(c, '\u{4E00}'..='\u{9FFF}');
    let words = t.lines().any(|l| l.chars().any(kana) || (!l.is_empty() && l.chars().all(wide)) || l.chars().zip(l.chars().skip(1)).any(|(a, b)| wide(a) && wide(b)));
    if !bad && words {
        return encoding_rs::SHIFT_JIS;
    }
    for e in [encoding_rs::EUC_KR, encoding_rs::GBK, encoding_rs::BIG5] {
        let (t, _, bad) = e.decode(all);
        let wide = t.chars().filter(|c| *c >= '\u{3000}').count();
        let high = all.iter().filter(|b| **b >= 0x80).count();
        // Two bytes to a character throughout: a Western text has single accented letters.
        // Korean text also reads as Chinese, but Chinese text seldom reads as Hangul alone.
        let korean = e != encoding_rs::EUC_KR || t.chars().filter(|c| !c.is_ascii()).all(|c| matches!(c, '\u{AC00}'..='\u{D7A3}'));
        if !bad && wide * 2 == high && korean {
            // Russian text can pass for Chinese too, but only as characters hardly anybody uses.
            let rare = t.chars().filter(|c| *c >= '\u{3000}').filter(|c| e.encode(c.encode_utf8(&mut [0; 4])).0[0] >= 0xD8).count();
            if all.iter().all(|b| !(0x80..0xC0).contains(b)) && rare * 2 >= wide {
                return encoding_rs::WINDOWS_1251;
            }
            return e;
        }
    }
    // Russian words are capital and small letters of the upper half throughout; accented letters
    // stand alone.
    let high = |b: &u8| *b >= 0xC0;
    let pairs = all.windows(2).filter(|w| high(&w[0]) && high(&w[1])).count();
    if pairs * 2 > all.iter().filter(|b| high(b)).count() {
        return encoding_rs::WINDOWS_1251;
    }
    encoding_rs::WINDOWS_1252
}

fn text(e: Option<&'static Encoding>, b: &[u8]) -> String {
    // A lone 1 stands for "the name in the game's database".
    if b == [1] {
        return String::new();
    }
    e.unwrap_or(encoding_rs::WINDOWS_1252).decode_without_bom_handling(b).0.into_owned()
}

// ------------------------------------------------------------------ the save

/// What a shown value is and where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Leaf {
    /// A number in a chunk of a section (0 = the save itself): section, chunk, lowest, highest.
    Int(u32, u32, i64, i64),
    /// A number of the character with this place in the list.
    ActorInt(usize, u32, i64, i64),
    ActorText(usize, u32),
    Skills(usize),
    /// One of the five things a character wears.
    Gear(usize, usize),
    Members,
    Items,
    Variable(usize),
    Switch(usize),
    HeroName,
}

const S_TITLE: u32 = 0x64;
const S_SYSTEM: u32 = 0x65;
const S_ACTORS: u32 = 0x6C;
const S_PARTY: u32 = 0x6D;

/// Party numbers: (name, chunk, highest).
const PARTY_INTS: &[(&str, u32, i64)] = &[("Gold", 0x15, 999_999), ("Steps", 0x2A, 9_999_999), ("Battles", 0x20, 9_999_999), ("Victories", 0x23, 9_999_999), ("Defeats", 0x21, 9_999_999), ("Escapes", 0x22, 9_999_999)];
/// Character numbers kept as a change to the database's own stat, so they may be below zero.
const ACTOR_MODS: &[(&str, u32)] = &[("Max HP +", 0x21), ("Max MP +", 0x22), ("Attack +", 0x29), ("Defense +", 0x2A), ("Mind +", 0x2B), ("Agility +", 0x2C)];

#[derive(Clone, Debug)]
struct Lsd {
    top: Chunks,
    title: Option<Chunks>,
    system: Chunks,
    actors: Vec<(u32, Chunks)>,
    party: Chunks,
    enc: Option<&'static Encoding>,
    leaves: Vec<Leaf>,
}

impl Lsd {
    fn read(d: &[u8]) -> Result<Lsd, String> {
        let body = d.strip_prefix(HEADER).ok_or(problem!(OtherFile, "not an RPG Maker 2000/2003 save"))?;
        let top = Chunks::all(body)?;
        let part = |id: u32| top.get(id).ok_or(problem!(Missing, "a part of the save is missing")).map(Chunks::all).map_err(String::from)?;
        let title = top.get(S_TITLE).map(Chunks::all).transpose()?;
        let system = part(S_SYSTEM)?;
        let party = part(S_PARTY)?;
        let actors = read_array(top.get(S_ACTORS).ok_or(problem!(Missing, "a part of the save is missing"))?)?;
        let mut texts: Vec<&[u8]> = title.as_ref().and_then(|t| t.get(0x0B)).into_iter().collect();
        texts.extend(actors.iter().flat_map(|(_, a)| [0x01, 0x02, 0x0B].into_iter().filter_map(|c| a.get(c))));
        let enc = guess(&texts);
        Ok(Lsd { enc, top: top.clone(), title, system, actors, party, leaves: vec![] })
    }

    fn write(&self) -> Vec<u8> {
        let mut top = self.top.clone();
        let bytes = |c: &Chunks| {
            let mut b = vec![];
            c.write(&mut b);
            b
        };
        if let Some(t) = &self.title {
            top.set(S_TITLE, bytes(t));
        }
        top.set(S_SYSTEM, bytes(&self.system));
        top.set(S_ACTORS, write_array(&self.actors));
        top.set(S_PARTY, bytes(&self.party));
        let mut out = HEADER.to_vec();
        top.write(&mut out);
        out
    }

    /// The carried things: (id, count, uses spent), as the file lists them.
    fn items(&self) -> Option<Vec<(i64, u8, u8)>> {
        let ids = self.party.shorts(0x0C).unwrap_or_default();
        let counts = self.party.get(0x0D).unwrap_or_default();
        let uses = self.party.get(0x0E).unwrap_or_default();
        (ids.len() == counts.len() && (uses.len() == ids.len() || uses.is_empty())).then(|| ids.iter().enumerate().map(|(i, id)| (*id, counts[i], uses.get(i).copied().unwrap_or(0))).collect())
    }

    fn set_items(&mut self, want: &BTreeMap<i64, i64>) -> Result<(), String> {
        let mut list = self.items().ok_or(problem!(Damaged, "the item list can't be read"))?;
        let sorted = list.windows(2).all(|w| w[0].0 < w[1].0);
        list.retain(|(id, _, _)| want.contains_key(id));
        for (&id, &n) in want {
            let n = n as u8;
            match list.iter_mut().find(|(i, _, _)| *i == id) {
                Some(e) => {
                    if e.1 != n {
                        *e = (id, n, 0);
                    }
                }
                None if sorted => {
                    let at = list.iter().position(|(i, _, _)| *i > id).unwrap_or(list.len());
                    list.insert(at, (id, n, 0));
                }
                None => list.push((id, n, 0)),
            }
        }
        self.party.set(0x0B, int_bytes(list.len() as i64));
        self.party.set(0x0C, list.iter().flat_map(|e| (e.0 as i16).to_le_bytes()).collect());
        self.party.set(0x0D, list.iter().map(|e| e.1).collect());
        self.party.set(0x0E, list.iter().map(|e| e.2).collect());
        Ok(())
    }

    fn apply(&mut self, leaf: Leaf, v: &Value) -> Result<(), String> {
        check(leaf, v)?;
        let shorts = |v: &Value| -> Vec<u8> { v.as_array().into_iter().flatten().filter_map(Value::as_i64).flat_map(|n| (n as i16).to_le_bytes()).collect() };
        let n = v.as_i64().unwrap_or(0);
        match leaf {
            Leaf::Int(S_SYSTEM, c, ..) => self.system.set(c, int_bytes(n)),
            Leaf::Int(S_TITLE, c, ..) => self.title.as_mut().ok_or(problem!(Lost, "no title part"))?.set(c, int_bytes(n)),
            Leaf::Int(_, c, ..) => self.party.set(c, int_bytes(n)),
            Leaf::ActorInt(i, c, ..) => self.actors[i].1.set(c, int_bytes(n)),
            Leaf::ActorText(i, c) => {
                let b = self.bytes_of(v)?;
                self.actors[i].1.set(c, if b.is_empty() { vec![1] } else { b });
            }
            Leaf::HeroName => {
                let b = self.bytes_of(v)?;
                self.title.as_mut().ok_or(problem!(Lost, "no title part"))?.set(0x0B, b);
            }
            Leaf::Skills(i) => {
                let b = shorts(v);
                self.actors[i].1.set(0x33, int_bytes(b.len() as i64 / 2));
                self.actors[i].1.set(0x34, b);
            }
            Leaf::Gear(i, slot) => {
                let mut b = self.actors[i].1.get(0x3D).ok_or(problem!(Lost, "no equipment"))?.to_vec();
                b.get_mut(slot * 2..slot * 2 + 2).ok_or(problem!(Lost, "no equipment"))?.copy_from_slice(&(n as i16).to_le_bytes());
                self.actors[i].1.set(0x3D, b);
            }
            Leaf::Members => {
                let b = shorts(v);
                self.party.set(0x01, int_bytes(b.len() as i64 / 2));
                self.party.set(0x02, b);
            }
            Leaf::Items => {
                let want = v.as_object().into_iter().flatten().filter_map(|(k, n)| Some((k.parse().ok()?, n.as_i64()?))).collect();
                self.set_items(&want)?;
            }
            Leaf::Variable(i) => {
                let mut b = self.system.get(0x22).ok_or(problem!(Lost, "no variables"))?.to_vec();
                b.get_mut(i * 4..i * 4 + 4).ok_or(problem!(Lost, "no such variable"))?.copy_from_slice(&(n as i32).to_le_bytes());
                self.system.set(0x22, b);
            }
            Leaf::Switch(i) => {
                let mut b = self.system.get(0x20).ok_or(problem!(Lost, "no switches"))?.to_vec();
                *b.get_mut(i).ok_or(problem!(Lost, "no such switch"))? = u8::from(v.as_bool().unwrap_or(false));
                self.system.set(0x20, b);
            }
        }
        Ok(())
    }

    fn bytes_of(&self, v: &Value) -> Result<Vec<u8>, String> {
        let s = v.as_str().ok_or(problem!(Text))?;
        let Some(enc) = self.enc else {
            return if s.chars().all(|c| matches!(c, ' '..='~')) { Ok(s.as_bytes().to_vec()) } else { Err(problem!(Layout, "This save has only plain English letters, so what else its game can show isn't known").into()) };
        };
        let (b, _, bad) = enc.encode(s);
        if bad || s.contains(['\n', '\r', '\u{1}']) {
            return Err(problem!(Letters, fmt "This game keeps its text in {}, which doesn't have all of these letters", enc.name()));
        }
        Ok(b.into_owned())
    }

    fn view(&mut self) -> (Value, HashMap<String, usize>) {
        let mut leaves: Vec<Leaf> = vec![];
        let mut editable = HashMap::new();
        let mut put = |m: &mut Map<String, Value>, at: &str, k: &str, v: Value, l: Leaf| {
            editable.insert(crate::tree::child(at, k), leaves.len());
            leaves.push(l);
            m.insert(k.into(), v);
        };
        let ids = |v: Vec<i64>| Value::Array(v.into_iter().map(Value::from).collect());

        let mut party = Map::new();
        for &(k, c, hi) in PARTY_INTS {
            put(&mut party, "/Party", k, Value::from(self.party.int(c).unwrap_or(0)), Leaf::Int(S_PARTY, c, 0, hi));
        }
        if let Some(m) = self.party.shorts(0x02) {
            put(&mut party, "/Party", "Members", ids(m), Leaf::Members);
        }
        if let Some(list) = self.items() {
            let m: Map<String, Value> = list.iter().map(|(id, n, _)| (id.to_string(), Value::from(*n))).collect();
            // An id listed twice can't be shown by its number: the list is then left alone.
            if m.len() == list.len() {
                put(&mut party, "/Party", "Items", Value::Object(m), Leaf::Items);
            }
        }

        let mut actors = Map::new();
        for (i, (id, a)) in self.actors.iter().enumerate() {
            let at = format!("/{ACTORS}/{id}");
            let mut m = Map::new();
            for (k, c) in [("Name", 0x01), ("Title", 0x02)] {
                put(&mut m, &at, k, Value::from(text(self.enc, a.get(c).unwrap_or(&[1]))), Leaf::ActorText(i, c));
            }
            for (k, c, lo, hi) in [("Level", 0x1F, 1, 99), ("EXP", 0x20, 0, 9_999_999), ("HP", 0x47, 0, 9_999), ("MP", 0x48, 0, 999)] {
                // Left out by the game: this character hasn't been used yet.
                if let Some(n) = a.int(c) {
                    put(&mut m, &at, k, Value::from(n), Leaf::ActorInt(i, c, lo, hi));
                }
            }
            for &(k, c) in ACTOR_MODS {
                // The first two are always written once a character is in use.
                if c < 0x29 && a.get(c).is_none() {
                    continue;
                }
                put(&mut m, &at, k, Value::from(a.int(c).unwrap_or(0)), Leaf::ActorInt(i, c, -9_999, 9_999));
            }
            if let Some(c) = a.int(0x5A).filter(|c| *c > 0) {
                m.insert("Class".into(), Value::from(c));
            }
            if let Some(s) = a.shorts(0x34) {
                put(&mut m, &at, "Skills", ids(s), Leaf::Skills(i));
            }
            if let Some(g) = a.shorts(0x3D).filter(|g| g.len() == 5) {
                let mut worn = Map::new();
                let mut arr = vec![];
                for (s, n) in g.iter().enumerate() {
                    put(&mut worn, &format!("{at}/Equipment"), &s.to_string(), Value::from(*n), Leaf::Gear(i, s));
                    arr.push(Value::from(*n));
                }
                m.insert("Equipment".into(), Value::Array(arr));
            }
            actors.insert(id.to_string(), Value::Object(m));
        }

        let mut system = Map::new();
        put(&mut system, "/System", "Frames played", Value::from(self.system.int(0x0B).unwrap_or(0)), Leaf::Int(S_SYSTEM, 0x0B, 0, i64::from(i32::MAX)));
        system.insert("Times saved".into(), Value::from(self.system.int(0x83).unwrap_or(0)));

        let mut vars = vec![];
        let mut dummy = Map::new();
        if let Some(b) = self.system.get(0x22).filter(|b| b.len() % 4 == 0) {
            for (i, c) in b.chunks_exact(4).enumerate() {
                let n = Value::from(i32::from_le_bytes([c[0], c[1], c[2], c[3]]));
                put(&mut dummy, &format!("/{VARIABLES}"), &i.to_string(), n.clone(), Leaf::Variable(i));
                vars.push(n);
            }
        }
        let mut switches = vec![];
        for (i, b) in self.system.get(0x20).unwrap_or_default().iter().enumerate() {
            put(&mut dummy, &format!("/{SWITCHES}"), &i.to_string(), Value::Bool(*b != 0), Leaf::Switch(i));
            switches.push(Value::Bool(*b != 0));
        }

        let mut title = Map::new();
        if let Some(t) = &self.title {
            put(&mut title, "/Load screen", "Name", Value::from(text(self.enc, t.get(0x0B).unwrap_or_default())), Leaf::HeroName);
            put(&mut title, "/Load screen", "Level", Value::from(t.int(0x0C).unwrap_or(0)), Leaf::Int(S_TITLE, 0x0C, 0, 99));
            put(&mut title, "/Load screen", "HP", Value::from(t.int(0x0D).unwrap_or(0)), Leaf::Int(S_TITLE, 0x0D, 0, 9_999));
        }

        let mut root = Map::new();
        root.insert(PARTY.into(), Value::Object(party));
        root.insert(ACTORS.into(), Value::Object(actors));
        root.insert(VARIABLES.into(), Value::Array(vars));
        root.insert(SWITCHES.into(), Value::Array(switches));
        root.insert("Load screen".into(), Value::Object(title));
        root.insert(SYSTEM.into(), Value::Object(system));
        self.leaves = leaves;
        (Value::Object(root), editable)
    }
}

/// Whether `v` can go where `leaf` is.
fn check(leaf: Leaf, v: &Value) -> Result<(), String> {
    let id_list = |most: usize| -> Result<(), String> {
        let a = v.as_array().ok_or(problem!(Kind, "must be a list"))?;
        if a.len() > most {
            return Err(format!("There is room for {most}"));
        }
        a.iter().try_for_each(|n| int_in(n, 1, 5000, "An id").map(|_| ()))
    };
    match leaf {
        Leaf::Int(_, _, lo, hi) | Leaf::ActorInt(_, _, lo, hi) => int_in(v, lo as i128, hi as i128, "This number").map(|_| ()),
        Leaf::ActorText(..) | Leaf::HeroName => v.as_str().map(|_| ()).ok_or(problem!(Text).into()),
        Leaf::Skills(_) => id_list(5000),
        Leaf::Members => id_list(4),
        Leaf::Gear(..) => int_in(v, 0, 5000, "An id").map(|_| ()),
        Leaf::Items => v.as_object().ok_or(problem!(Kind, "must be a list"))?.iter().try_for_each(|(k, n)| {
            k.parse::<i64>().ok().filter(|k| (1..=5000).contains(k)).ok_or("An id: this must be a number from 1 to 5000")?;
            int_in(n, 1, 99, "A count").map(|_| ())
        }),
        Leaf::Variable(_) => int_in(v, -9_999_999, 9_999_999, "This number").map(|_| ()),
        Leaf::Switch(_) => v.as_bool().map(|_| ()).ok_or(problem!(OnOff).into()),
    }
}

impl Backend for Lsd {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut s = self.clone();
        for (l, v) in changes {
            s.apply(self.leaves[*l], v)?;
        }
        Ok(Lsd::write(&s))
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        check(self.leaves[leaf], v)?;
        if matches!(self.leaves[leaf], Leaf::ActorText(..) | Leaf::HeroName) {
            self.bytes_of(v)?;
        }
        Ok(())
    }
    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.leaves[leaf], Leaf::Items | Leaf::Skills(_) | Leaf::Members)
    }
    fn agrees(&self, view: &Value, _changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        Some(view == other)
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEADER)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut save = Lsd::read(d)?;
    if Lsd::write(&save) != d {
        return Err(problem!(Reread, "this save doesn't pack back to the same bytes").into());
    }
    let (view, editable) = save.view();
    Ok(TreeDoc::new(view, editable, KIND, Box::new(save)))
}

// ------------------------------------------------------------------ the game's database

/// Experience needed to go past `level`, added up from level 1 (0 for level 0).
pub fn exp_at(is_2003: bool, base: f64, inflation: f64, correction: f64, level: i64) -> i64 {
    let mut sum = 0i64;
    if is_2003 {
        for i in 1..=level {
            sum = sum.saturating_add((base + i as f64 * inflation + correction) as i64);
        }
    } else {
        let (mut base, mut inflation) = (base, 1.5 + inflation * 0.01);
        for _ in 0..level {
            sum = sum.saturating_add((correction + base) as i64);
            base *= inflation;
            inflation = ((level + 1) as f64 * 0.002 + 0.8) * (inflation - 1.0) + 1.0;
        }
    }
    // The most a character can have.
    sum.min(if is_2003 { 9_999_999 } else { 999_999 })
}

/// The names in `RPG_RT.ldb`, and the map names in `RPG_RT.lmt`.
pub fn database(ldb: &[u8], lmt: Option<&[u8]>) -> Db {
    let mut out = Db { is_lcf: true, ..Db::default() };
    let Some(top) = ldb.strip_prefix(b"\x0bLcfDataBase").and_then(|b| Chunks::read(b, &mut 0).ok()) else { return out };
    let array = |id: u32| top.get(id).and_then(|b| read_array(b).ok()).unwrap_or_default();
    let (actors, skills, items, switches, variables, classes) = (array(0x0B), array(0x0C), array(0x0D), array(0x17), array(0x18), array(0x1E));
    out.is_2003 = top.get(0x1D).is_some();
    let maps = lmt.and_then(|b| b.strip_prefix(b"\x0aLcfMapTree")).map(maps).unwrap_or_default();
    let texts: Vec<&[u8]> = [&actors, &skills, &items, &switches, &variables, &classes].into_iter().flatten().filter_map(|(_, c)| c.get(0x01)).collect();
    let enc = guess(&texts);
    let default = if out.is_2003 { 300 } else { 30 };
    let entry = |c: &Chunks| {
        let learns = c.get(0x3F).and_then(|b| read_array(b).ok()).unwrap_or_default();
        Entry {
            name: c.get(0x01).map(|b| text(enc, b).trim().to_string()).unwrap_or_default(),
            kind: 0,
            two_weapons: c.int(0x15).is_some_and(|n| n != 0),
            max_level: c.int(0x08).unwrap_or(if out.is_2003 { 99 } else { 50 }),
            learns: learns.iter().map(|(_, l)| (l.int(0x01).unwrap_or(1), l.int(0x02).unwrap_or(1))).collect(),
            curve: [c.int(0x29).unwrap_or(default), c.int(0x2A).unwrap_or(default), c.int(0x2B).unwrap_or(0)].map(|n| n as f64).to_vec(),
        }
    };
    let people = |a: &[(u32, Chunks)]| a.iter().map(|(id, c)| (i64::from(*id), entry(c))).collect::<BTreeMap<_, _>>();
    let names = |a: &[(u32, Chunks)]| -> BTreeMap<i64, String> { a.iter().map(|(id, c)| (i64::from(*id), c.get(0x01).map(|b| text(enc, b).trim().to_string()).unwrap_or_default())).filter(|(_, n)| !n.is_empty()).collect() };
    for (id, c) in &items {
        let kind = c.int(0x03).unwrap_or(0);
        let name = c.get(0x01).map(|b| text(enc, b).trim().to_string()).unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let e = Entry { name, kind, ..Entry::default() };
        // 1 is a weapon, 2 to 5 the armor for each part of the body; all share one numbering.
        match kind {
            1 => {
                out.weapons.insert(i64::from(*id), e.clone());
            }
            2..=5 => {
                out.armors.insert(i64::from(*id), e.clone());
            }
            _ => {}
        }
        out.items.insert(i64::from(*id), e);
    }
    out.skills = names(&skills).into_iter().map(|(i, name)| (i, Entry { name, ..Entry::default() })).collect();
    out.switches = names(&switches);
    out.variables = names(&variables);
    if let Some(terms) = top.get(0x15).and_then(|b| Chunks::all(b).ok()) {
        out.parts = (1..=5).filter_map(|i| Some((i, text(enc, terms.get(0x87 + i as u32)?).trim().to_string()))).filter(|(_, t)| !t.is_empty()).collect();
    }
    out.actors = people(&actors);
    out.classes = people(&classes);
    out.maps = maps.iter().map(|(id, n)| (*id, Entry { name: text(enc, n), ..Entry::default() })).collect();
    out
}

fn maps(b: &[u8]) -> Vec<(i64, Vec<u8>)> {
    let mut pos = 0;
    let mut out = vec![];
    let n = number(b, &mut pos).unwrap_or(0);
    for _ in 0..n.min(10_000) {
        let (Ok(id), Ok(c)) = (number(b, &mut pos), Chunks::read(b, &mut pos)) else { break };
        // Entry 0 is the game's title.
        if let (true, Some(t)) = (id > 0, c.get(0x01)) {
            out.push((i64::from(id), t.to_vec()));
        }
    }
    out
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;

    fn chunk(id: u32, b: &[u8]) -> (u32, Vec<u8>) {
        (id, b.to_vec())
    }

    /// A small made-up save: two characters, one item, three variables and two switches.
    pub fn sample() -> Vec<u8> {
        let hero = |name: &[u8]| Chunks {
            list: vec![chunk(0x01, name), chunk(0x02, &[1]), chunk(0x1F, &[5]), chunk(0x20, &int_bytes(400)), chunk(0x33, &[1]), chunk(0x34, &[3, 0]), chunk(0x3D, &[2, 0, 0, 0, 0, 0, 0, 0, 0, 0]), chunk(0x47, &[80]), chunk(0x48, &[20])],
            closed: true,
        };
        let bytes = |list: Vec<(u32, Vec<u8>)>| {
            let mut b = vec![];
            Chunks { list, closed: true }.write(&mut b);
            b
        };
        let top = Chunks {
            list: vec![
                chunk(S_TITLE, &bytes(vec![chunk(0x0B, b"\x83\x86\x83\x45"), chunk(0x0C, &[5])])),
                chunk(S_SYSTEM, &bytes(vec![chunk(0x0B, &int_bytes(7200)), chunk(0x1F, &[2]), chunk(0x20, &[1, 0]), chunk(0x21, &[3]), chunk(0x22, &[7, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF]), chunk(0x83, &[4])])),
                chunk(0x67, &[0]),
                chunk(S_ACTORS, &write_array(&[(1, hero(b"\x83\x86\x83\x45")), (2, hero(&[1]))])),
                chunk(S_PARTY, &bytes(vec![chunk(0x01, &[1]), chunk(0x02, &[1, 0]), chunk(0x0B, &[1]), chunk(0x0C, &[4, 0]), chunk(0x0D, &[3]), chunk(0x0E, &[1]), chunk(0x15, &int_bytes(500))])),
            ],
            closed: false,
        };
        let mut out = HEADER.to_vec();
        top.write(&mut out);
        out
    }

    #[test]
    fn numbers_pack_as_short_as_the_games() {
        for v in [0u32, 1, 127, 128, 300, 16_383, 16_384, 2_097_152, 0xFFFF_FFFF] {
            let mut b = vec![];
            put_number(&mut b, v);
            assert_eq!(number(&b, &mut 0).unwrap(), v);
            assert!(b.len() == 1 || b[0] != 0x80, "{v} has a needless byte");
        }
    }

    #[test]
    fn a_save_edits_and_reads_back() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view.pointer("/Characters/1/Name").unwrap(), "ユウ");
        assert_eq!(doc.view.pointer("/Characters/2/Name").unwrap(), "");
        assert_eq!(doc.view.pointer("/Variables/2").unwrap(), -1);
        doc.set("/Party/Gold", Value::from(999_999)).unwrap();
        assert!(doc.set("/Party/Gold", Value::from(1_000_000)).is_err());
        doc.set("/Party/Items", serde_json::json!({"2": 99, "4": 3, "9": 1})).unwrap();
        assert!(doc.set("/Party/Items", serde_json::json!({"2": 100})).is_err());
        doc.set("/Party/Members", serde_json::json!([1, 2])).unwrap();
        doc.set("/Characters/2/Skills", serde_json::json!([3, 8])).unwrap();
        doc.set("/Characters/2/Name", Value::from("ミカ")).unwrap();
        assert!(doc.set("/Characters/2/Name", Value::from("😀")).is_err());
        // Left out of the file while zero: the chunk is added in its place.
        doc.set("/Characters/1/Attack +", Value::from(12)).unwrap();
        doc.set("/Characters/1/Equipment/3", Value::from(7)).unwrap();
        doc.set("/Variables/1", Value::from(-500)).unwrap();
        doc.set("/Switches/1", Value::Bool(true)).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
        assert!(doc.agrees_with(&again));
        // What wasn't touched keeps its uses; the new entries have none.
        let s = Lsd::read(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(s.items().unwrap(), [(2, 99, 0), (4, 3, 1), (9, 1, 0)]);
    }

    #[test]
    fn code_pages_are_told_apart() {
        let of = |b: &[u8]| guess(&[b]).map(Encoding::name);
        assert_eq!(of(b"Alex"), None);
        assert_eq!(of("Jäger".as_bytes()), Some("UTF-8"));
        assert_eq!(of(b"J\xE4ger"), Some("windows-1252"));
        for (s, e) in [("ユウ", encoding_rs::SHIFT_JIS), ("剣士", encoding_rs::SHIFT_JIS), ("영웅", encoding_rs::EUC_KR), ("勇者小明的冒险", encoding_rs::GBK), ("Иван", encoding_rs::WINDOWS_1251), ("Ночной город", encoding_rs::WINDOWS_1251)] {
            assert_eq!(of(&e.encode(s).0), Some(e.name()), "{s}");
        }
    }

    /// The 2000 curve grows without end: a high level stops at the most a character can have.
    #[test]
    fn levels_never_run_over() {
        for level in [1, 49, 98, 998] {
            assert!((1..=999_999).contains(&exp_at(false, 30.0, 30.0, 0.0, level)));
            assert!((1..=9_999_999).contains(&exp_at(true, 300.0, 300.0, 0.0, level)));
        }
        assert_eq!(exp_at(false, 30.0, 30.0, 0.0, 1), 30);
        assert_eq!(exp_at(false, 9e9, 9e9, 0.0, 998), 999_999);
    }

    #[test]
    fn cut_off_saves_are_refused() {
        let raw = sample();
        for n in 0..raw.len() {
            let _ = parse(&raw[..n]);
        }
        assert!(parse(&raw[..40]).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
