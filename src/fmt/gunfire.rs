//! Gunfire Reborn saves (`user_1.dat`): `EF2S`, a version byte, a CRC-16 of the rest, then
//! AES-256-CBC over one Python `marshal` dictionary.
//!
//! Only the whole numbers the game screen offers can be changed. marshal lets a later value
//! point back at an earlier one by number, so an edited number that others point at keeps its
//! place in that numbering and the others get the old number written out.

use crate::apollo::crypt::{aes_cbc, Mode};
use crate::tree::{child, insert_unique, int_in, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

const MAGIC: &[u8] = b"EF2S\x01";
const HEAD: usize = 7;
const KEY: &[u8; 32] = b"jwnnAS92nfe9Sas92nrSDdsn83Sd2w8 ";
const IV: &[u8; 16] = b"ai9d9vjnSNSd8f3w";

/// Essence and hero levels: the only values the screen changes.
const ESSENCE: &str = "/活动/Cash";
const HEROES: &str = "/英雄/Hero/Item";
/// Every hero's level tops out here.
const HERO_LEVEL_MAX: i32 = 5;

const MAX_DEPTH: usize = 100;
/// Text built while reading (paths, keys, repeated values), over the whole file: a small damaged
/// file could ask for a lot.
const MAX_TEXT: usize = 64 << 20;

fn crc16(d: &[u8]) -> u16 {
    d.iter().fold(0, |mut c, b| {
        c ^= u16::from(*b);
        for _ in 0..8 {
            c = if c & 1 == 1 { (c >> 1) ^ 0xA002 } else { c >> 1 };
        }
        c
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && d.len() >= HEAD + 16 && (d.len() - HEAD) % 16 == 0
}

fn open(d: &[u8]) -> Option<Vec<u8>> {
    if !looks(d) || d[5..HEAD] != crc16(&d[HEAD..]).to_le_bytes() {
        return None;
    }
    let mut p = d[HEAD..].to_vec();
    aes_cbc(Mode::Decrypt, &mut p, KEY, IV);
    let pad = usize::from(*p.last()?);
    if !(1..=16).contains(&pad) || p[p.len() - pad..].iter().any(|b| usize::from(*b) != pad) {
        return None;
    }
    p.truncate(p.len() - pad);
    Some(p)
}

fn close(mut p: Vec<u8>) -> Vec<u8> {
    let pad = 16 - p.len() % 16;
    p.resize(p.len() + pad, pad as u8);
    aes_cbc(Mode::Encrypt, &mut p, KEY, IV);
    let mut out = MAGIC.to_vec();
    out.extend(crc16(&p).to_le_bytes());
    out.extend(p);
    out
}

/// One whole number in the file: its token (type byte and all), and its place in the numbering
/// of values that can be pointed at.
#[derive(Clone, Debug)]
struct Int {
    start: usize,
    value: i32,
    own_ref: Option<usize>,
    /// The token is itself a pointer to an earlier number.
    points: bool,
}

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
    /// Values later ones can point at. `None`: one that holds others.
    refs: Vec<Option<Value>>,
    pointers: Vec<(usize, usize)>,
    ints: HashMap<String, Int>,
    text: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.d.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(s)
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn charge(&mut self, n: usize) -> Option<()> {
        self.text += n;
        (self.text <= MAX_TEXT).then_some(())
    }
    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.i32()?).ok()
    }

    /// `None` in the inner option is the marker that ends a dictionary.
    fn value(&mut self, ptr: &str, depth: usize) -> Option<Option<Value>> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.charge(ptr.len())?;
        let start = self.p;
        let b = self.take(1)?[0];
        let numbered = b & 0x80 != 0 && !matches!(b & 0x7f, b'0' | b'N' | b'T' | b'F' | b'r');
        let own_ref = numbered.then(|| {
            self.refs.push(None);
            self.refs.len() - 1
        });
        let v = match b & 0x7f {
            b'0' => return Some(None),
            b'N' => Value::Null,
            b'T' => true.into(),
            b'F' => false.into(),
            b'i' => {
                let value = self.i32()?;
                self.ints.insert(ptr.into(), Int { start, value, own_ref, points: false });
                value.into()
            }
            b'l' => {
                let n = self.i32()?;
                let digits = self.take((n.unsigned_abs() as usize).checked_mul(2)?)?;
                let mut v = 0i128;
                for (i, d) in digits.chunks_exact(2).enumerate() {
                    let d = i128::from(u16::from_le_bytes([d[0], d[1]]));
                    // Longer than any number the game keeps: show the top of the range.
                    v = if i < 8 { v | d << (15 * i) } else { i128::MAX };
                }
                let v = if n < 0 { -v } else { v };
                i64::try_from(v).map_or_else(|_| v.to_string().into(), Value::from)
            }
            b'g' => crate::tree::num(f64::from_le_bytes(self.take(8)?.try_into().ok()?)),
            b's' => {
                let n = self.count()?;
                self.take(n)?;
                format!("<{n} bytes>").into()
            }
            b'u' | b't' => {
                let n = self.count()?;
                String::from_utf8_lossy(self.take(n)?).into_owned().into()
            }
            b'z' | b'Z' => {
                let n = usize::from(self.take(1)?[0]);
                self.take(n)?.iter().map(|b| char::from(*b)).collect::<String>().into()
            }
            b'a' | b'A' => {
                let n = self.count()?;
                self.take(n)?.iter().map(|b| char::from(*b)).collect::<String>().into()
            }
            k @ (b')' | b'(' | b'[' | b'<' | b'>') => {
                let n = if k == b')' { usize::from(self.take(1)?[0]) } else { self.count()? };
                let mut a = vec![];
                for i in 0..n {
                    a.push(self.value(&child(ptr, &i.to_string()), depth + 1)??);
                }
                a.into()
            }
            b'{' => {
                let mut m = Map::new();
                loop {
                    // Keys are never edited: read under a path no value has.
                    let Some(k) = self.value("key", depth + 1)? else { break };
                    let k = match k {
                        Value::String(s) => s,
                        Value::Object(_) => return None,
                        k => k.to_string(),
                    };
                    self.charge(k.len())?;
                    let name = crate::tree::unique_key(&m, &k);
                    let v = self.value(&child(ptr, &name), depth + 1)??;
                    insert_unique(&mut m, &name, v);
                }
                m.into()
            }
            b'r' => {
                let i = self.count()?;
                self.pointers.push((start, i));
                match self.refs.get(i)?.clone() {
                    None => "<repeated>".into(),
                    Some(v) => {
                        self.charge(v.as_str().map_or(0, str::len))?;
                        if let Some(n) = v.as_i64().and_then(|n| i32::try_from(n).ok()) {
                            self.ints.insert(ptr.into(), Int { start, value: n, own_ref: None, points: true });
                        }
                        v
                    }
                }
            }
            _ => return None,
        };
        if let Some(i) = own_ref.filter(|_| !v.is_array() && !v.is_object()) {
            self.refs[i] = Some(v.clone());
        }
        Some(Some(v))
    }
}

#[derive(Clone, Debug)]
struct Gunfire {
    raw: Arc<Vec<u8>>,
    plain: Arc<Vec<u8>>,
    leaves: Vec<(Int, i32)>,
    pointers: Arc<Vec<(usize, usize)>>,
}

impl Backend for Gunfire {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.to_vec());
        }
        let edits: HashMap<usize, i32> = changes.iter().map(|(l, v)| Ok((*l, self.number(*l, v)?))).collect::<Result<_, String>>()?;
        let rewritten: Vec<usize> = edits.keys().map(|l| self.leaves[*l].0.start).collect();
        let mut out = Patches::default();
        for (l, v) in &edits {
            let i = &self.leaves[*l].0;
            // A pointer becomes a number of its own; a number keeps its type byte, which says
            // whether it counts among the values others point at.
            let kind = if i.points { b'i' } else { self.plain[i.start] };
            out.add(i.start, i.start + 5, number(kind, *v));
            for (at, _) in self.pointers.iter().filter(|(at, to)| i.own_ref == Some(*to) && !rewritten.contains(at)) {
                out.add(*at, at + 5, number(b'i', i.value));
            }
        }
        Ok(close(out.apply(&self.plain)?))
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.number(leaf, v).map(|_| ())
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

impl Gunfire {
    fn number(&self, leaf: usize, v: &Value) -> Result<i32, String> {
        Ok(int_in(v, 0, self.leaves[leaf].1.into(), "Value")? as i32)
    }
}

fn number(kind: u8, v: i32) -> Vec<u8> {
    let mut b = vec![kind];
    b.extend(v.to_le_bytes());
    b
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let plain = open(d).ok_or("not a Gunfire Reborn save")?;
    let mut r = Reader { d: &plain, p: 0, refs: vec![], pointers: vec![], ints: HashMap::new(), text: 0 };
    let view = r.value("", 0).flatten().filter(Value::is_object).ok_or("the save's contents can't be read")?;
    if r.p != plain.len() {
        return Err("the save has more in it than expected".into());
    }
    let mut leaves = vec![];
    let mut editable = HashMap::new();
    let mut offer = |ptr: String, max: i32| {
        if let Some(i) = r.ints.get(&ptr) {
            editable.insert(ptr, leaves.len());
            leaves.push((i.clone(), max.max(i.value)));
        }
    };
    offer(ESSENCE.into(), i32::MAX);
    for id in view.pointer(HEROES).and_then(Value::as_object).into_iter().flat_map(Map::keys) {
        offer(format!("{HEROES}/{}/HG", crate::tree::esc(id)), HERO_LEVEL_MAX);
    }
    let pointers = Arc::new(r.pointers);
    let backend = Gunfire { raw: Arc::new(d.to_vec()), plain: Arc::new(plain), leaves, pointers };
    Ok(TreeDoc::new(view, editable, "Gunfire Reborn save", Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        let mut b = vec![b'u'];
        b.extend((s.len() as i32).to_le_bytes());
        b.extend(s.as_bytes());
        b
    }

    /// Two heroes at level 0: the second's level points at the first's, as the game writes it.
    fn save() -> Vec<u8> {
        let mut p = vec![b'{'];
        p.extend([text("活动"), vec![b'{'], text("Cash"), number(b'i', 656), text("Grade"), number(b'i', 120), vec![b'0']].concat());
        p.extend([text("英雄"), vec![b'{'], text("Hero"), vec![b'{'], text("Item"), vec![b'{']].concat());
        p.extend([number(b'i', 205), vec![b'{'], text("HG"), number(b'i' | 0x80, 0), vec![b'0']].concat());
        p.extend([number(b'i', 201), vec![b'{'], text("HG"), number(b'r', 0), vec![b'0']].concat());
        p.extend(b"0000");
        close(p)
    }

    #[test]
    fn levels_that_share_a_number_change_one_at_a_time() {
        let d = save();
        assert_eq!(parse(&d).unwrap().to_bytes().unwrap(), d);
        let (a, b) = ("/英雄/Hero/Item/205/HG", "/英雄/Hero/Item/201/HG");
        for (edits, want) in [(vec![(a, 5)], (5, 0)), (vec![(b, 3)], (0, 3)), (vec![(a, 4), (b, 2)], (4, 2))] {
            let mut doc = parse(&d).unwrap();
            for (p, v) in edits {
                doc.set(p, v.into()).unwrap();
            }
            doc.set(ESSENCE, 9000.into()).unwrap();
            let back = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(back.view.pointer(a), Some(&want.0.into()));
            assert_eq!(back.view.pointer(b), Some(&want.1.into()));
            assert_eq!(back.view.pointer(ESSENCE), Some(&9000.into()));
            assert_eq!(back.view.pointer("/活动/Grade"), Some(&120.into()));
        }
        let mut doc = parse(&d).unwrap();
        assert!(doc.set(a, 6.into()).is_err());
        assert!(doc.set(ESSENCE, (-1).into()).is_err());
    }

    #[test]
    fn damaged_saves_are_refused() {
        let mut d = save();
        d[40] ^= 1;
        assert!(parse(&d).is_err(), "the checksum no longer fits");
        let good = open(&save()).unwrap();
        for n in 0..good.len() {
            assert!(parse(&close(good[..n].to_vec())).is_err());
        }
        assert!(parse(&close(vec![b'['; 100_000])).is_err());
        // Dictionaries as keys, and a very long name over a long list.
        let nested = [vec![b'{'; 60], b"NN0N0".repeat(60)].concat();
        assert!(parse(&close(nested)).is_err());
        let long = [vec![b'{'], text(&"x".repeat(1 << 20)), vec![b'['], 200_000i32.to_le_bytes().to_vec(), vec![b'N'; 200_000], vec![b'0']].concat();
        assert!(parse(&close(long)).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
