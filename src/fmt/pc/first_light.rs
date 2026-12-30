//! 007 First Light (`data.save` in a `KntSlotSaveFile-*` folder): zlib data XORed with eight bytes, the
//! owner's Steam ID. Inside is a tree of typed values. New type names and texts are written out the first
//! time and referred to by number after that.
//!
//! `index.save` beside it holds the length of the tree and a check of it. For trees of one length that
//! check differs by the same bits as their CRC-32. So an edit keeps the length, and the fraction of the
//! checkpoint's time is set to bring the CRC-32 back to what it was. That way the index stays right.

use super::super::bytes::u32_at;
use super::super::fields::{Builder, Checksum, Kind};
use super::super::sums::crc32;
use super::super::zlib::{unzlib_up_to, zlib};
use super::ODD;
use crate::tree::TreeDoc;
use std::cell::Cell;
use std::rc::Rc;

const KIND: &str = "007 First Light checkpoint";
const BIGGEST: usize = 32 << 20;
/// How every tree starts: its version, then the first type, written out.
const START: &[u8] = b"\x03\0\0\0\x01\x0e\0\0\x80ZDynamicObject\0\0\0\0\x01\0\0\0";
/// The top half of a Steam ID.
const STEAM: [u8; 4] = [0x01, 0x00, 0x10, 0x01];
/// The two supplies gadgets use up, by the game's own ids.
const SUPPLIES: [(&str, &str); 2] = [("Gadget supply 1", "15971143372959322058"), ("Gadget supply 2", "16849249777646539032")];
/// The most of each that public saves of finished games hold.
const MOST_SUPPLY: i64 = 12;
const MOST_INSTINCT: i64 = 6;

fn xor(d: &[u8], key: [u8; 8]) -> Vec<u8> {
    d.iter().zip(key.iter().cycle()).map(|(a, b)| a ^ b).collect()
}

/// The first two bytes of a deflate block with its own code tables, with the tables' first lengths in `next`.
/// Most guesses give lengths that make no complete code, which is quick to see.
fn may_start(a: u8, b: u8, next: &[u8; 8]) -> bool {
    let mut bits = u128::from(a) | u128::from(b) << 8;
    for (i, n) in next.iter().enumerate() {
        bits |= u128::from(*n) << (16 + 8 * i);
    }
    let mut take = |n: u32| {
        let v = (bits & ((1 << n) - 1)) as u32;
        bits >>= n;
        v
    };
    take(1);
    if take(2) != 2 || take(5) > 29 || take(5) > 29 {
        return false;
    }
    let used: u32 = (0..take(4) + 4).map(|_| take(3)).filter(|n| *n > 0).map(|n| 128 >> n).sum();
    used == 128
}

fn starts_well(z: &[u8]) -> bool {
    let mut out = [0u8; START.len()];
    let mut d = flate2::Decompress::new(true);
    d.decompress(z, &mut out, flate2::FlushDecompress::None).is_ok() && out == START
}

/// The eight bytes the file was XORed with: two from the zlib head, four that every Steam ID has, and two tried out.
fn key(d: &[u8]) -> Option<[u8; 8]> {
    let head = d.get(..512.min(d.len())).filter(|h| h.len() >= 64)?;
    if head[..2] == [0x78, 0x5E] && starts_well(head) {
        return Some([0; 8]);
    }
    let mut key = [head[0] ^ 0x78, head[1] ^ 0x5E, 0, 0, STEAM[0], STEAM[1], STEAM[2], STEAM[3]];
    let plain = xor(head, key);
    for x in 0..=255 {
        for y in 0..=255 {
            let next = [plain[4], plain[5], plain[6], plain[7], plain[8], plain[9], plain[10] ^ x, plain[11] ^ y];
            if may_start(plain[2] ^ x, plain[3] ^ y, &next) {
                (key[2], key[3]) = (x, y);
                if starts_well(&xor(head, key)) {
                    return Some(key);
                }
            }
        }
    }
    None
}

fn unpack(d: &[u8]) -> Option<([u8; 8], Vec<u8>)> {
    let key = key(d)?;
    Some((key, unzlib_up_to(&xor(d, key), BIGGEST)?))
}

enum Type {
    Struct(Rc<str>, Vec<usize>),
    List(usize),
    Plain(Rc<str>),
}

enum Item {
    /// Where a decimal is.
    Number(usize),
    Text(Rc<str>),
    List(Vec<Item>),
    Other,
}

impl Item {
    fn text(&self) -> Option<&str> {
        match self {
            Item::Text(s) => Some(&**s),
            _ => None,
        }
    }

    /// The value named `key`, in a list of names and values.
    fn get(&self, key: &str) -> Option<&Item> {
        let Item::List(all) = self else { return None };
        all.iter().find_map(|pair| match pair {
            Item::List(two) if two.len() == 2 && two[0].text() == Some(key) => two.get(1),
            _ => None,
        })
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: Cell<usize>,
    texts: Vec<Rc<str>>,
    types: Vec<Type>,
    /// How many more values may be read: types can nest values that take up no bytes.
    left: usize,
}

impl Reader<'_> {
    fn skip(&self, n: usize) -> Option<usize> {
        let at = self.at.get();
        let end = at.checked_add(n).filter(|e| *e <= self.d.len())?;
        self.at.set(end);
        Some(at)
    }

    fn u32(&self) -> Option<u32> {
        u32_at(self.d, self.skip(4)?)
    }

    fn u8(&self) -> Option<u8> {
        Some(self.d[self.skip(1)?])
    }

    fn text(&mut self) -> Option<Rc<str>> {
        let n = self.u32()?;
        if n >> 31 == 0 {
            return self.texts.get(n as usize).cloned();
        }
        let n = (n & 0x7FFF_FFFF) as usize;
        let at = self.skip(n)?;
        let s: Rc<str> = String::from_utf8_lossy(&self.d[at..at + n]).into();
        self.texts.push(s.clone());
        Some(s)
    }

    fn kind(&mut self, deep: usize) -> Option<usize> {
        let how = self.u8()?;
        if how == 0 {
            return self.u32().map(|n| n as usize).filter(|n| *n < self.types.len());
        }
        let name = (deep < 32).then(|| self.text())??;
        let i = self.types.len();
        self.types.push(Type::Plain(name.clone()));
        match how {
            1 => {
                if self.u32()? != 0 {
                    return None;
                }
                let mut parts = vec![];
                for _ in 0..self.u32()?.min(256) {
                    self.u32()?;
                    parts.push(self.kind(deep + 1)?);
                }
                self.types[i] = Type::Struct(name, parts);
            }
            2 => self.types[i] = Type::List(self.kind(deep + 1)?),
            3 => {}
            _ => return None,
        }
        Some(i)
    }

    fn item(&mut self, kind: usize, deep: usize) -> Option<Item> {
        if deep > 64 {
            return None;
        }
        self.left = self.left.checked_sub(1)?;
        match self.types.get(kind)? {
            Type::Struct(name, parts) => {
                let parts = parts.clone();
                if &**name == "ZDynamicObject" {
                    return self.item(*parts.first()?, deep + 1);
                }
                parts.into_iter().map(|p| self.item(p, deep + 1)).collect::<Option<_>>().map(Item::List)
            }
            Type::List(of) => {
                let of = *of;
                let n = self.u32()? as usize;
                let mut all = vec![];
                for _ in 0..n {
                    let before = self.at.get();
                    all.push(self.item(of, deep + 1)?);
                    if self.at.get() == before {
                        return None;
                    }
                }
                Some(Item::List(all))
            }
            Type::Plain(name) => match &**name {
                "ZVariant" => {
                    let kind = self.kind(0)?;
                    self.item(kind, deep + 1)
                }
                "ZString" => self.text().map(Item::Text),
                "float64" => self.skip(8).map(Item::Number),
                "int32" | "uint32" | "float32" => self.skip(4).map(|_| Item::Other),
                "bool" => self.skip(1).map(|_| Item::Other),
                "void" => Some(Item::Other),
                // The choices of an enum are kept by name.
                name if name.starts_with('E') => self.text().map(Item::Text),
                _ => None,
            },
        }
    }
}

struct Slot {
    time: usize,
    instinct: usize,
    difficulty: usize,
    supplies: Vec<(&'static str, usize)>,
    checkpoint: String,
}

fn slot(d: &[u8]) -> Option<Slot> {
    if !d.starts_with(START) {
        return None;
    }
    let mut r = Reader { d, at: Cell::new(4), texts: vec![], types: vec![], left: 2 * d.len() + 64 };
    let kind = r.kind(0)?;
    let all = r.item(kind, 0)?;
    if r.at.get() != d.len() {
        return None;
    }
    let point = all.get("Spawnpoint")?;
    let number = |key: &str| match point.get(key)? {
        Item::Number(at) => Some(*at),
        _ => None,
    };
    let Item::List(held) = point.get("Resources")? else { return None };
    let supply = |id: &str| {
        held.iter().find(|h| h.get("Guid").and_then(Item::text) == Some(id)).and_then(|h| match h.get("Value")? {
            Item::Number(at) => Some(*at),
            _ => None,
        })
    };
    Some(Slot {
        time: number("Timestamp")?,
        instinct: number("Agency")?,
        difficulty: number("Difficulty")?,
        supplies: SUPPLIES.iter().filter_map(|(name, id)| Some((*name, supply(id)?))).collect(),
        checkpoint: point.get("Checkpoint")?.text()?.replace('_', " "),
    })
}

/// Sets the four bytes at `at` so that the CRC-32 of `d` is `want`.
fn settle(d: &mut [u8], at: usize, want: u32) {
    let step = |c: u32| (0..8).fold(c, |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 });
    let mut back = [0u32; 256];
    for i in 0..256 {
        back[(step(i) >> 24) as usize] = i;
    }
    // The state in front of a byte, from the state behind it.
    let undo = |c: u32, b: u8| {
        let i = back[(c >> 24) as usize];
        (c ^ step(i)) << 8 | (i ^ u32::from(b))
    };
    let behind = d[at + 4..].iter().rev().fold(!want, |c, b| undo(c, *b));
    let bytes = [0; 4].into_iter().fold(behind, undo) ^ !crc32(&d[..at]);
    d[at..at + 4].copy_from_slice(&bytes.to_le_bytes());
}

/// zlib with the head the game writes, which marks a middle level of packing.
fn pack(d: &[u8]) -> Vec<u8> {
    let mut z = zlib(d, 4);
    z[1] = 0x5E;
    z
}

fn repack(outer: &[u8], mut d: Vec<u8>) -> Vec<u8> {
    let Some((key, was)) = unpack(outer) else { return outer.to_vec() };
    if let Some(s) = slot(&was).filter(|_| was.len() == d.len()) {
        // The low half of the decimal: it moves the time by a few minutes at most.
        settle(&mut d, s.time, crc32(&was));
    }
    xor(&pack(&d), key)
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some_and(|(_, d)| slot(&d).is_some())
}

pub fn parse(outer: &[u8]) -> Result<TreeDoc, String> {
    let (_, d) = unpack(outer).ok_or(ODD)?;
    let s = slot(&d).ok_or(ODD)?;
    let mut b = Builder::new(&d);
    b.info(&["Bond", "Last checkpoint"], s.checkpoint);
    b.ranged(&["Bond", "Difficulty (0–2)"], s.difficulty, Kind::F64Int, 0, 2);
    b.ranged(&["Bond", "Instinct"], s.instinct, Kind::F64Int, 0, MOST_INSTINCT);
    for (name, at) in s.supplies {
        b.ranged(&["Bond", name], at, Kind::F64Int, 0, MOST_SUPPLY);
    }
    b.inside(outer, |outer, d| repack(outer, d.to_vec()));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::super::super::bytes::le32_or_0;
    use super::*;

    /// Writes trees the way the game does, with the names it has seen by number.
    #[derive(Default)]
    struct Writer {
        d: Vec<u8>,
        texts: Vec<String>,
        types: Vec<&'static str>,
    }

    impl Writer {
        fn n(&mut self, n: usize) {
            self.d.extend((n as u32).to_le_bytes());
        }

        fn text(&mut self, s: &str) {
            if let Some(i) = self.texts.iter().position(|t| t == s) {
                return self.n(i);
            }
            self.n(s.len() | 1 << 31);
            self.d.extend(s.bytes());
            self.texts.push(s.into());
        }

        /// A type by number, or its first use; true then.
        fn kind(&mut self, how: u8, name: &'static str) -> bool {
            if let Some(i) = self.types.iter().position(|t| *t == name) {
                self.d.push(0);
                self.n(i);
                return false;
            }
            self.d.push(how);
            self.text(name);
            self.types.push(name);
            true
        }

        fn number(&mut self, key: &str, v: f64) {
            self.text(key);
            self.kind(3, "float64");
            self.d.extend(v.to_le_bytes());
        }

        fn words(&mut self, key: &str, v: &str) {
            self.text(key);
            self.kind(3, "ZString");
            self.text(v);
        }

        fn entries(&mut self, n: usize) {
            if self.kind(2, "TArray<SDynamicObjectKeyValuePair>") {
                self.kind(1, "SDynamicObjectKeyValuePair");
                self.n(0);
                self.n(2);
                self.n(1);
                self.kind(3, "ZString");
                self.n(2);
                self.kind(1, "ZDynamicObject");
            }
            self.n(n);
        }
    }

    fn tree() -> Vec<u8> {
        let mut w = Writer::default();
        w.n(3);
        w.kind(1, "ZDynamicObject");
        w.n(0);
        w.n(1);
        w.n(1);
        w.kind(3, "ZVariant");
        w.entries(1);
        w.text("Spawnpoint");
        w.entries(5);
        w.number("Timestamp", 1_700_000_000.0);
        w.number("Difficulty", 1.0);
        w.number("Agency", 2.0);
        w.text("Resources");
        w.kind(2, "TArray<ZDynamicObject>");
        w.kind(1, "ZDynamicObject");
        w.n(2);
        for ((_, id), v) in SUPPLIES.iter().zip([3.0, 4.0]) {
            w.entries(2);
            w.words("Guid", id);
            w.number("Value", v);
        }
        w.words("Checkpoint", "Rose_Drive_Chase_1");
        w.d
    }

    const KEY: [u8; 8] = [0x12, 0x34, 0x56, 0x78, 1, 0, 0x10, 1];

    /// Long enough for tables of its own, as every real save is.
    fn sample() -> Vec<u8> {
        xor(&pack(&tree()), KEY)
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        assert_eq!(key(&d), Some(KEY));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Bond"]["Last checkpoint"], "Rose Drive Chase 1");
        assert_eq!(doc.view["Bond"]["Instinct"], 2);
        assert_eq!(doc.view["Bond"]["Gadget supply 2"], 4);
        doc.set("/Bond/Instinct", 6.into()).unwrap();
        doc.set("/Bond/Gadget supply 1", 12.into()).unwrap();
        assert!(doc.set("/Bond/Gadget supply 1", 13.into()).is_err());
        assert!(doc.set("/Bond/Difficulty (0–2)", 3.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let (was, now) = (unpack(&d).unwrap(), unpack(&out).unwrap());
        assert_eq!(now.0, was.0);
        assert_eq!((now.1.len(), crc32(&now.1)), (was.1.len(), crc32(&was.1)));
        // The time stays within a quarter of an hour.
        let time = |d: &[u8]| f64::from_le_bytes(d[slot(d).unwrap().time..][..8].try_into().unwrap());
        assert!((time(&now.1) - time(&was.1)).abs() < 1100.0);
        let high = |d: &[u8]| le32_or_0(d, slot(d).unwrap().time + 4);
        assert_eq!(high(&now.1), high(&was.1));
    }

    #[test]
    fn plain_and_other_files() {
        assert!(looks(&pack(&tree())));
        assert!(!looks(&pack(&tree()[..300])));
        assert!(!looks(&xor(&pack(&[7; 4000]), KEY)));
        assert!(!looks(&[0; 4000]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("data.save", &sample(), 12);
    }
}
