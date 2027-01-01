//! WOLF RPG Editor saves (`SaveData01.sav`). The layout, the scrambling and the checksum are
//! those of WolfSave by Sinflower (MIT), checked against SavePrism's reader (MIT).
//!
//! What the player cares about is the game's own database (characters, items, money: whatever
//! its author made) and its plain variables. The rest is only read past. Names come from
//! `Data/BasicData/CDataBase.project` when the game has it beside the save folder.

use crate::tree::{child, int_in, unique_key, Backend, Patches, TreeDoc};
use encoding_rs::Encoding;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::Path;

pub const KIND: &str = "WOLF RPG Editor save";
pub const DATABASE: &str = "Database";
pub const VARIABLES: &str = "Variables";

const HEADER: usize = 0x14;
const MARK: u8 = 0x19;
/// The newest version of the layout that is known (3.279).
const NEWEST: u16 = 0x8E;

/// The C library's `rand`, which both files are scrambled with.
struct Rand(u32);

impl Rand {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(214_013).wrapping_add(2_531_011);
        (self.0 >> 16) & 0x7FFF
    }
}

/// Scrambles a save, or puts it back: the same steps do both.
fn scramble(d: &mut [u8]) {
    for (seed, step) in [(0, 1), (3, 2), (9, 5)] {
        let mut r = Rand(u32::from(d[seed]));
        for b in d.iter_mut().skip(HEADER).step_by(step) {
            *b ^= (r.next() >> 12) as u8;
        }
    }
}

fn checksum(plain: &[u8]) -> u8 {
    plain[HEADER..].iter().fold(0, |a, b| a.wrapping_add(*b))
}

#[derive(Clone, Copy, Debug)]
enum Leaf {
    Number(usize),
    /// A text with its length in front, and whether it ends with a zero.
    Text(usize, usize, bool),
}

#[derive(Clone, Debug)]
struct Doc {
    plain: Vec<u8>,
    scrambled: bool,
    enc: &'static Encoding,
    leaves: Vec<Leaf>,
}

impl Doc {
    fn token(&self, leaf: Leaf, v: &Value) -> Result<(usize, usize, Vec<u8>), String> {
        match leaf {
            Leaf::Number(at) => Ok((at, at + 4, (int_in(v, i32::MIN.into(), i32::MAX.into(), "This number")? as i32).to_le_bytes().to_vec())),
            Leaf::Text(a, b, zero) => {
                let s = v.as_str().ok_or(problem!(Text))?;
                let (t, _, bad) = self.enc.encode(s);
                if bad || s.contains('\0') {
                    return Err(problem!(Letters, fmt "This game keeps its text in {}, which doesn't have all of these letters", self.enc.name()));
                }
                let mut t = t.into_owned();
                if zero {
                    t.push(0);
                }
                Ok((a, b, [&(t.len() as u32).to_le_bytes()[..], &t].concat()))
            }
        }
    }
}

impl Backend for Doc {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let (a, b, t) = self.token(self.leaves[*id], v)?;
            p.add(a, b, t);
        }
        let mut out = p.apply(&self.plain)?;
        out[2] = checksum(&out);
        if self.scrambled {
            scramble(&mut out);
        }
        Ok(out)
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.token(self.leaves[leaf], v).map(|_| ())
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

type Res<T> = Result<T, String>;

struct R<'a> {
    d: &'a [u8],
    pos: usize,
    /// The save's version.
    v: u16,
}

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.d.len()).ok_or(problem!(CutOff, "unexpected end of data"))?;
        let b = &self.d[self.pos..end];
        self.pos = end;
        Ok(b)
    }
    fn u8(&mut self) -> Res<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Res<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Res<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    /// How many things follow, each of at least one byte.
    fn count(&mut self) -> Res<usize> {
        let n = self.u32()? as usize;
        if n > self.d.len() - self.pos {
            return Err(problem!(Damaged, "bad count").into());
        }
        Ok(n)
    }
    /// Passes over `n` numbers of 4 bytes.
    fn words(&mut self, n: usize) -> Res<()> {
        self.take(n.checked_mul(4).ok_or(problem!(Damaged, "bad count"))?).map(|_| ())
    }
    /// A run of bytes with its length in 4 bytes (or 2) in front.
    fn long(&mut self) -> Res<&'a [u8]> {
        let n = self.u32()? as usize;
        self.take(n)
    }
    fn short(&mut self) -> Res<&'a [u8]> {
        let n = self.u16()?;
        self.take(n.into())
    }

    /// The plain variables: where the first is, and how many.
    fn part1(&mut self) -> Res<(usize, usize)> {
        self.words(3)?;
        if self.v >= 0x69 {
            let (rows, cols) = (self.u32()? as usize, self.u32()? as usize);
            if self.u32()? != u32::MAX {
                self.pos -= 4;
                self.words(rows.checked_mul(cols).and_then(|n| n.checked_mul(3)).ok_or(problem!(Damaged, "bad count"))?)?;
            }
        }
        for _ in 0..1 + if self.v >= 0x8A { 31 } else if self.v >= 0x73 { 15 } else { 7 } {
            self.long()?;
        }
        let n = self.count()?;
        self.take(n * if self.v >= 0x64 { 4 } else { 1 })?;
        for _ in 0..self.count()? {
            self.event()?;
        }
        if self.v >= 0x72 {
            self.words(11)?;
        }
        let n = self.count()?;
        let at = self.pos;
        self.words(n)?;
        Ok((at, n))
    }

    fn event(&mut self) -> Res<()> {
        self.take(4 * 4 + 1 + 4)?;
        self.short()?;
        self.take(4 * 2 + 2)?;
        for _ in 0..2 {
            self.take(6)?;
            for _ in 0..self.count()? {
                self.u8()?;
                let n = self.u8()?;
                self.words(n.into())?;
                let n = self.u8()?;
                self.take(n.into())?;
            }
        }
        self.take(15)?;
        let n = self.count()?;
        self.words(n)?;
        for (from, bytes) in [(0x70, 2), (0x73, 16), (0x78, 4), (0x85, 12)] {
            if self.v >= from {
                self.take(bytes)?;
            }
        }
        if self.v >= 0x8A {
            for _ in 0..self.u16()? {
                self.short()?;
            }
            self.take(4 + 1 + 8)?;
        }
        if self.v >= 0x8B {
            self.u32()?;
        }
        if self.v >= 0x8C {
            self.u32()?;
        }
        Ok(())
    }

    fn part2(&mut self) -> Res<()> {
        let v = self.v;
        self.take(2 + 19 * 4 + 6 + 4 + 6 + 9 * 4 + 1 + 2 + 2 * 4 + 4 * 2 + 3 * 4 + 1)?;
        if v <= 96 {
            self.u32()?;
        }
        self.u32()?;
        if v >= 98 {
            self.words(2)?;
        }
        if v >= 100 {
            self.take(2 * 4 + 1)?;
            for _ in 0..self.count()? {
                self.long()?;
            }
            let n = self.count()?;
            self.words(n)?;
            self.words(5)?;
        }
        if v >= 101 {
            self.words(6)?;
        }
        if v >= 102 {
            self.u16()?;
        }
        if v >= 103 {
            self.short()?;
            self.short()?;
        }
        if v >= 104 {
            self.u32()?;
        }
        if v >= 106 {
            self.words(3)?;
        }
        if v >= 108 {
            for _ in 0..2 {
                self.short()?;
                self.words(3)?;
            }
        }
        if v >= 109 {
            self.short()?;
            self.short()?;
            self.u8()?;
        }
        if v >= 110 {
            self.u8()?;
        }
        if v >= 119 {
            for _ in 0..3 {
                self.short()?;
            }
        }
        for (from, words) in [(121, 1), (122, 1), (124, 1), (126, 1), (128, 1), (129, 2), (130, 1), (131, 1), (132, 4)] {
            if v >= from {
                self.words(words)?;
            }
        }
        if v >= 134 {
            self.u8()?;
        }
        if v >= 136 {
            self.u8()?;
        }
        if v >= 137 {
            self.words(4 + 24)?;
        }
        if v >= 0x8A {
            self.words(4)?;
            self.long()?;
            for _ in 0..self.count()? {
                self.long()?;
            }
        }
        if v >= 0x8D {
            self.take(14 + 0x100 + 2)?;
        }
        if v >= 0x8E {
            self.u32()?;
        }
        Ok(())
    }

    fn part3(&mut self) -> Res<()> {
        let text = |r: &mut Self| if r.v < 0x6F { r.short().map(|_| ()) } else { r.long().map(|_| ()) };
        self.u32()?;
        let n = self.u32()? as i32;
        if n < 0 {
            return Ok(());
        }
        for _ in 0..n {
            for _ in 0..self.count()? {
                let n = self.u8()?;
                self.words(n.into())?;
            }
        }
        let n = self.u32()?;
        if n > 9999 {
            return Ok(());
        }
        for _ in 0..n {
            let n = self.count()?;
            self.words(n)?;
        }
        let n = self.u32()? as i32;
        if n < 0 {
            return Ok(());
        }
        for _ in 0..n {
            text(self)?;
        }
        for _ in 0..self.count()?.min(10_001) {
            let n = self.u8()?;
            self.words(n.into())?;
        }
        for _ in 0..self.count()?.min(10_001) {
            for _ in 0..self.u8()? {
                text(self)?;
            }
        }
        Ok(())
    }

    fn part4(&mut self) -> Res<()> {
        self.event()?;
        for _ in 0..self.count()? {
            self.event()?;
        }
        self.take(2)?;
        let n = self.count()?;
        self.words(n)?;
        if self.v >= 0x8A {
            let n = self.count()?;
            self.words(2 * n)?;
        }
        Ok(())
    }

    fn part5(&mut self) -> Res<()> {
        let n = self.u16()?;
        if n & 0x8000 != 0 {
            return Ok(());
        }
        for _ in 0..n {
            self.take(4 + 2 + 2 + 2)?;
            self.short()?;
            self.words(2 + 8 + 6)?;
            for (from, bytes) in [(0x69, 72), (0x6B, 1), (0x72, 2 + 32), (0x73, 16), (0x74, 20), (0x75, 24), (0x73, 24), (0x76, 12), (0x81, 84), (0x87, 20)] {
                if self.v >= from {
                    self.take(bytes)?;
                }
            }
            if self.v == 0x80 {
                self.take(8)?;
            }
            if self.v >= 0x89 {
                for _ in 0..self.count()? {
                    let n = self.count()?;
                    self.words(n)?;
                }
                self.words(7)?;
            }
        }
        Ok(())
    }

    fn part7(&mut self) -> Res<()> {
        if self.u8()? == 1 {
            for _ in 0..self.count()? {
                let n = if self.u8()? < 0xFA { 1 } else { 4 };
                self.take(n)?;
            }
        }
        Ok(())
    }
}

fn text(enc: &'static Encoding, b: &[u8]) -> String {
    enc.decode_without_bom_handling(b.strip_suffix(&[0]).unwrap_or(b)).0.into_owned()
}

/// The names of one kind of data: its own, its fields' and its entries'.
#[derive(Default)]
struct Names {
    name: String,
    fields: Vec<String>,
    entries: Vec<String>,
}

/// `CDataBase.project`, whose first number tells whether it is scrambled.
fn names(raw: &[u8], enc: &'static Encoding) -> Res<Vec<Names>> {
    let mut d = raw.to_vec();
    if d.len() < 4 {
        return Err(problem!(CutOff, "too short").into());
    }
    if d[1..4] != [0; 3] {
        let start = |seed: u8| Rand(i32::from(seed as i8) as u32);
        let seed = (0..=255u8)
            .find(|s| {
                let mut r = start(*s);
                let first: Vec<u8> = d[..4].iter().map(|b| b ^ r.next() as u8).collect();
                first[1..] == [0; 3]
            })
            .ok_or(problem!(Decrypt, "can't be unscrambled"))?;
        let mut r = start(seed);
        d.iter_mut().for_each(|b| *b ^= r.next() as u8);
    }
    let mut r = R { d: &d, pos: 0, v: 0 };
    let mut out = vec![];
    for _ in 0..r.count()? {
        let mut t = Names { name: text(enc, r.long()?), ..Names::default() };
        for _ in 0..r.count()? {
            t.fields.push(text(enc, r.long()?));
        }
        for _ in 0..r.count()? {
            t.entries.push(text(enc, r.long()?));
        }
        r.long()?;
        r.long()?;
        for _ in 0..r.count()? {
            r.long()?;
        }
        for _ in 0..r.count()? {
            for _ in 0..r.count()? {
                r.long()?;
            }
        }
        for _ in 0..r.count()? {
            let n = r.count()?;
            r.words(n)?;
        }
        let n = r.count()?;
        r.words(n)?;
        out.push(t);
    }
    Ok(out)
}

/// Whether a save that isn't scrambled (any more) has its marks, a short name and the right sum.
fn sealed(d: &[u8]) -> bool {
    d[HEADER] == MARK && d.last() == Some(&MARK) && d[HEADER + 2] < 4 && d[2] == checksum(d)
}

pub fn looks(d: &[u8]) -> bool {
    if d.len() < HEADER + 16 {
        return false;
    }
    sealed(d) || {
        // Only the start is needed to turn nearly every other file away.
        let mut head = d[..HEADER + 3].to_vec();
        scramble(&mut head);
        head[HEADER] == MARK && head[HEADER + 2] < 4 && {
            let mut all = d.to_vec();
            scramble(&mut all);
            sealed(&all)
        }
    }
}

/// The save's values. `path`: where the save is, to find the game's names beside it.
pub fn parse(d: &[u8], path: Option<&Path>) -> Res<TreeDoc> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a WOLF RPG Editor save").into());
    }
    let mut plain = d.to_vec();
    if sealed(d) {
        // A scrambled save can have the marks and the sum of a plain one by chance.
        if let Ok(doc) = read(plain.clone(), false, path) {
            return Ok(doc);
        }
    }
    scramble(&mut plain);
    read(plain, true, path)
}

fn read(plain: Vec<u8>, scrambled: bool, path: Option<&Path>) -> Res<TreeDoc> {
    let enc = if plain[6] == 0x55 { encoding_rs::UTF_8 } else { encoding_rs::SHIFT_JIS };
    let names = path
        .and_then(|p| std::fs::read(p.parent()?.parent()?.join("Data").join("BasicData").join("CDataBase.project")).ok())
        .and_then(|raw| names(&raw, enc).ok())
        .unwrap_or_default();

    let mut r = R { d: &plain, pos: HEADER + 1, v: 0 };
    let title = text(enc, r.short()?);
    r.v = r.u16()?;
    if r.v == 0 || r.v > NEWEST {
        return Err(problem!(Version, fmt "version 0x{:X} isn't known", r.v));
    }
    let (first, n) = r.part1()?;
    r.part2()?;
    r.part3()?;
    r.part4()?;
    r.part5()?;

    let mut leaves = vec![];
    let mut places = HashMap::new();
    let mut leaf = |ptr: String, l: Leaf| {
        places.insert(ptr, leaves.len());
        leaves.push(l);
    };
    let int = |at: usize| Value::from(i32::from_le_bytes(plain[at..at + 4].try_into().unwrap()));
    let variables: Vec<Value> = (0..n)
        .map(|i| {
            leaf(format!("/{VARIABLES}/{i}"), Leaf::Number(first + 4 * i));
            int(first + 4 * i)
        })
        .collect();

    let mut database = Map::new();
    r.u8()?;
    let mut empty = 0;
    for t in 0..r.count()? {
        let mut n = r.u32()? as i32;
        let mut own = true;
        if n < 0 {
            if n < -1 {
                // Its entries are called what another kind of data says.
                own = r.u32()? as i32 <= 1;
            }
            n = r.count()? as i32;
        }
        let kinds = (0..n).map(|_| r.u32()).collect::<Res<Vec<_>>>()?;
        let count = r.u32()? as usize;
        if count > if kinds.is_empty() { 100_000 } else { (plain.len() - r.pos) / 4 } {
            return Err(problem!(Damaged, "bad count").into());
        }
        // Entries without fields take no room in the file, so nothing else limits them.
        if kinds.is_empty() {
            empty += count;
            if empty > 200_000 {
                return Err(problem!(Damaged, "bad count").into());
            }
        }
        let known = names.get(t).filter(|n| n.fields.len() >= kinds.len());
        let name = |s: Option<&String>, other: String| s.map(|s| s.trim()).filter(|s| !s.is_empty()).map_or(other, str::to_string);
        let title = unique_key(&database, &name(known.map(|k| &k.name), format!("Type {t}")));
        let at = child(&format!("/{DATABASE}"), &title);
        let mut entries = Map::new();
        for e in 0..count {
            let label = known.filter(|_| own).and_then(|k| k.entries.get(e));
            let label = unique_key(&entries, &name(label, format!("Entry {e}")));
            let at = child(&at, &label);
            // Numbers come first, then texts; both are shown in the order of the fields.
            let numbers = r.pos;
            r.words(kinds.iter().filter(|k| **k < 2000).count())?;
            let mut seen = 0;
            let mut fields = Map::new();
            for (f, kind) in kinds.iter().enumerate() {
                let key = unique_key(&fields, &name(known.map(|k| &k.fields[f]), format!("Field {f}")));
                let ptr = child(&at, &key);
                let v = if *kind < 2000 {
                    seen += 1;
                    leaf(ptr, Leaf::Number(numbers + 4 * (seen - 1)));
                    int(numbers + 4 * (seen - 1))
                } else {
                    let start = r.pos;
                    let b = r.long()?;
                    let (s, _, bad) = enc.decode(b.strip_suffix(&[0]).unwrap_or(b));
                    if !bad {
                        leaf(ptr, Leaf::Text(start, r.pos, b.ends_with(&[0])));
                    }
                    Value::String(s.into_owned())
                };
                fields.insert(key, v);
            }
            entries.insert(label, Value::Object(fields));
        }
        database.insert(title, Value::Object(entries));
    }
    r.part7()?;
    if r.u8()? != MARK || r.pos != plain.len() {
        return Err(problem!(Damaged, "data after the last part").into());
    }
    let view = Map::from_iter([("Game".to_string(), Value::String(title)), (DATABASE.into(), Value::Object(database)), (VARIABLES.into(), Value::Array(variables))]);
    Ok(TreeDoc::new(Value::Object(view), places, KIND, Box::new(Doc { plain, scrambled, enc, leaves })))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    fn long(b: &[u8]) -> Vec<u8> {
        [&(b.len() as u32).to_le_bytes()[..], b].concat()
    }
    fn n(v: u32) -> Vec<u8> {
        v.to_le_bytes().to_vec()
    }

    /// A made-up save of an early version, with one kind of data: two heroes.
    pub(crate) fn sample(scrambled: bool) -> Vec<u8> {
        let event = [vec![0; 21], b"\x02\0x\0".to_vec(), vec![0; 10], vec![0; 6], n(0), vec![0; 6], n(0), vec![0; 15], n(0)].concat();
        let hero = |hp: u32, name: &[u8]| [n(hp), n(10), long(name)].concat();
        let mut out = [
            vec![5, 0, 0, 77, 0, 0, 0x55, 0, 0, 130, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, MARK],
            b"\x05\0Game\0".to_vec(),
            90u16.to_le_bytes().to_vec(),
            [vec![0; 12], n(0).repeat(8), n(1), vec![0], n(0), n(3), n(1), n(2), n(u32::MAX)].concat(),
            vec![0; 2 + 19 * 4 + 6 + 4 + 6 + 9 * 4 + 1 + 2 + 2 * 4 + 4 * 2 + 3 * 4 + 1 + 8],
            [n(0), n(1), n(2), vec![1], n(9), vec![0], n(0), n(0), n(0), n(0)].concat(),
            [event, n(0), vec![0; 2], n(0)].concat(),
            vec![0; 2],
            [vec![0], n(1), n(u32::MAX), n(3), n(1000), n(2000), n(1001), n(2)].concat(),
            [hero(50, b"Mira\0"), hero(70, b"")].concat(),
            vec![0, MARK],
        ]
        .concat();
        out[2] = checksum(&out);
        if scrambled {
            scramble(&mut out);
        }
        out
    }

    #[test]
    fn saves_edit_plain_and_scrambled() {
        for scrambled in [false, true] {
            let raw = sample(scrambled);
            let mut doc = parse(&raw, None).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), raw);
            // Every sum opens, also one that the scrambled bytes happen to add up to.
            for n in 0..600 {
                let mut doc = parse(&raw, None).unwrap();
                doc.set("/Variables/0", json!(n)).unwrap();
                assert_eq!(parse(&doc.to_bytes().unwrap(), None).unwrap().view, doc.view);
            }
            assert_eq!(*doc.view, json!({"Game": "Game", "Database": {"Type 0": {"Entry 0": {"Field 0": 50, "Field 1": "Mira", "Field 2": 10}, "Entry 1": {"Field 0": 70, "Field 1": "", "Field 2": 10}}}, "Variables": [1, 2, -1]}));
            doc.set("/Database/Type 0/Entry 0/Field 0", json!(9999)).unwrap();
            doc.set("/Database/Type 0/Entry 0/Field 1", json!("A longer name")).unwrap();
            doc.set("/Database/Type 0/Entry 1/Field 2", json!(-3)).unwrap();
            doc.set("/Variables/2", json!(7)).unwrap();
            assert!(doc.set("/Variables/2", json!(1i64 << 40)).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out, None).unwrap().view, doc.view);
            for n in 0..raw.len() {
                let _ = parse(&raw[..n], None);
            }
        }
    }

    #[test]
    #[ignore]
    fn real_saves() {
        for p in std::env::var("SAVE_EDITOR_WOLF").unwrap().split(':') {
            let raw = std::fs::read(p).unwrap();
            let mut doc = parse(&raw, Some(Path::new(p))).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), raw);
            let at = "/Database/Type 0/Entry 0/Field 0";
            doc.set(at, json!(77)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out, None).unwrap().view.pointer(at), Some(&json!(77)));
            println!("{p}: {} values", doc.editable.len());
        }
    }

    #[test]
    fn names_come_from_the_games_database() {
        let kind = |name: &[u8]| [long(name), n(3), long(b"HP"), long(b"Name"), long(b"HP"), n(2), long(b"Hero"), long(b""), long(b""), long(&[0; 3]), n(0), n(0), n(0), n(0)].concat();
        let mut project = [n(1), kind(b"Party")].concat();
        let mut r = Rand(i32::from(200u8 as i8) as u32);
        let dir = std::env::temp_dir().join(format!("wolf_names_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Data/BasicData")).unwrap();
        for scrambled in [false, true] {
            if scrambled {
                project.iter_mut().for_each(|b| *b ^= r.next() as u8);
            }
            std::fs::write(dir.join("Data/BasicData/CDataBase.project"), &project).unwrap();
            let doc = parse(&sample(true), Some(&dir.join("Save/SaveData01.sav"))).unwrap();
            assert_eq!(doc.view["Database"], json!({"Party": {"Hero": {"HP": 50, "Name": "Mira", "HP (2)": 10}, "Entry 1": {"HP": 70, "Name": "", "HP (2)": 10}}}));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(true), 30);
    }
}
