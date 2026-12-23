//! Triangle Strategy (Steam) slots: `TRIANGLE_STRATEGY-SaveData_0.sav` and its neighbours, the autosave and the
//! suspend save. A GVAS file with one byte array, `bulkData`, that holds the game's own block.
//!
//! The block: "NWER", a version, what it holds (1: a game), the SHA-1 of the content at 0x0C, the content from
//! 0x40, and the SHA-1 once more, scrambled along with the content. The scrambling is a byte table and a
//! repeating key, both made from that SHA-1. The content is three parts, each after its length; the second is
//! the state of the game, one value after another with no names, so it is read in order up to what is edited.
//!
//! The layout follows the notes of Triangle Strategy save editor by ShaneQi (facts only).

use super::fields::{Builder, Checksum, Kind};
use super::triangle_items::{ACCESSORIES, BATTLE, MATERIALS, MEDALS, UNITS};
use crate::tree::TreeDoc;
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::sync::Arc;

pub const KIND: &str = "Triangle Strategy save";
const MAGIC: &[u8] = b"NWER";
const HEAD: usize = 0x40;
const SUM: usize = 20;
/// The game holds the three convictions between 0 and this.
const CONVICTION: i64 = 9_999;
const MONEY: i64 = 9_999_999;
const LEVEL: i64 = 50;
/// The game's own table gives every upgrade material this limit.
pub const STACK: i64 = 99;
/// Real saves are around a megabyte.
const LARGEST: usize = 64 << 20;

fn word(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn table(key: &[u8]) -> [u8; 256] {
    let mut t = [0u8; 256];
    for (i, b) in t.iter_mut().enumerate() {
        *b = i as u8;
    }
    for r in 0..128u8 {
        for j in 0..SUM {
            t.swap(key[(j + 1) % SUM].wrapping_add(r).into(), key[j].wrapping_add(r).into());
        }
    }
    t
}

/// The property's type, how far before the block it starts, and where the property's size comes after it.
const TYPE: &[u8] = b"ArrayProperty\0";
const TYPE_BACK: usize = 44;

/// Where the game's block starts and its size.
fn block(d: &[u8]) -> Option<(usize, usize)> {
    if !d.starts_with(b"GVAS") || d.len() > LARGEST {
        return None;
    }
    // The property comes right after the file's list of engine versions.
    let at = d[..d.len().min(0x4000)].windows(4).position(|w| w == MAGIC)?;
    let size = usize::try_from(word(d, at.checked_sub(4)?)?).ok()?;
    (d.get(at.checked_sub(TYPE_BACK)?..)?.starts_with(TYPE) && d.get(at + 8) == Some(&1) && size > HEAD + SUM && at + size <= d.len()).then_some((at, size))
}

pub fn looks(d: &[u8]) -> bool {
    block(d).is_some()
}

/// The content of the block, in the clear.
fn open(d: &[u8]) -> Option<Vec<u8>> {
    let (at, size) = block(d)?;
    let b = &d[at..at + size];
    let key = &b[0x0C..0x0C + SUM];
    let mut back = [0u8; 256];
    for (i, t) in table(key).into_iter().enumerate() {
        back[usize::from(t)] = i as u8;
    }
    let mut p: Vec<u8> = b[HEAD..].iter().zip(key.iter().cycle()).map(|(c, k)| back[usize::from(c ^ k)]).collect();
    let sum = p.split_off(p.len() - SUM);
    (sum == key && Sha1::digest(&p)[..] == *key).then_some(p)
}

/// Puts content back into the file it came from.
fn close(outer: &[u8], p: &[u8]) -> Vec<u8> {
    let Some((at, size)) = block(outer) else { return vec![] };
    let key = Sha1::digest(p);
    let t = table(&key);
    let n = HEAD + p.len() + SUM;
    let mut out = outer[..at].to_vec();
    // The size of the property (a count and the bytes) and the count.
    let whole = at - TYPE_BACK + TYPE.len();
    out[whole..whole + 8].copy_from_slice(&(n as u64 + 4).to_le_bytes());
    out[at - 4..at].copy_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(&outer[at..at + 0x0C]);
    out.extend_from_slice(&key);
    out.extend_from_slice(&outer[at + 0x0C + SUM..at + HEAD]);
    out.extend(p.iter().chain(key.iter()).zip(key.iter().cycle()).map(|(b, k)| t[usize::from(*b)] ^ k));
    out.extend_from_slice(&outer[at + size..]);
    out
}

/// Reads the state of the game in order. Every step fails rather than run past the end.
struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

/// What one step of a record is: a number or yes/no (4 bytes), a byte, a text.
#[derive(Clone, Copy)]
enum Step {
    Int(usize),
    Byte(usize),
    Text(usize),
}
use Step::{Byte, Int, Text};

impl<'a> Reader<'a> {
    fn skip(&mut self, n: usize) -> Option<()> {
        self.at = self.at.checked_add(n).filter(|a| *a <= self.d.len())?;
        Some(())
    }

    fn int(&mut self) -> Option<i32> {
        let v = word(self.d, self.at)?;
        self.at += 4;
        Some(v)
    }

    /// A text as its bytes, without the closing 0. Wide texts come back empty.
    fn text(&mut self) -> Option<&'a [u8]> {
        let n = self.int()?;
        let from = self.at;
        if n >= 0 {
            self.skip(n as usize)?;
            return match self.d[from..self.at].split_last() {
                None => Some(&[]),
                Some((0, s)) => Some(s),
                _ => None,
            };
        }
        self.skip((n.unsigned_abs() as usize).checked_mul(2)?)?;
        self.d[..self.at].ends_with(&[0, 0]).then_some(&[])
    }

    fn steps(&mut self, record: &[Step]) -> Option<()> {
        for s in record {
            match *s {
                Int(n) => self.skip(4 * n)?,
                Byte(n) => self.skip(n)?,
                Text(n) => (0..n).try_for_each(|_| self.text().map(|_| ()))?,
            }
        }
        Some(())
    }

    fn count(&mut self) -> Option<usize> {
        // Every record takes at least a byte, so a longer list than the file is not one.
        usize::try_from(self.int()?).ok().filter(|n| *n <= self.d.len() - self.at)
    }

    fn list(&mut self, record: &[Step]) -> Option<()> {
        (0..self.count()?).try_for_each(|_| self.steps(record))
    }

    /// Texts each with a run of bytes.
    fn blobs(&mut self) -> Option<()> {
        for _ in 0..self.count()? {
            self.text()?;
            let n = self.count()?;
            self.skip(n)?;
        }
        Some(())
    }

    fn map(&mut self) -> Option<Bag> {
        let from = self.at;
        let mut held = vec![];
        for _ in 0..self.count()? {
            let id = self.text().filter(|id| !id.is_empty())?;
            held.push((String::from_utf8(id.to_vec()).ok()?, self.int()?));
        }
        Some(Bag { from, to: self.at, held })
    }
}

/// A list of ids and counts, and where it is.
#[derive(Debug)]
struct Bag {
    from: usize,
    to: usize,
    held: Vec<(String, i32)>,
}

impl Bag {
    fn write(&self) -> Vec<u8> {
        let mut out = (self.held.len() as u32).to_le_bytes().to_vec();
        for (id, n) in &self.held {
            out.extend_from_slice(&(id.len() as u32 + 1).to_le_bytes());
            out.extend_from_slice(id.as_bytes());
            out.push(0);
            out.extend_from_slice(&n.to_le_bytes());
        }
        out
    }
}

/// Where the edited values are in the content.
struct Places {
    /// The length of the part they are all in.
    length: usize,
    convictions: usize,
    /// Battle items, upgrade materials, medals and accessories.
    bags: [Bag; 4],
    /// Whose it is (the number of `UNITS`) and where the level is.
    units: Vec<(&'static str, usize)>,
    money: usize,
}

/// Skips the rest of a character after the stats: the list of classes ends it, with 11 more bytes.
fn end_of_unit(r: &mut Reader, last: bool) -> Option<()> {
    const JOB: &[u8] = b"BATTLE_JOB_";
    let from = r.at;
    let near = &r.d[from..r.d.len().min(from + 0x10000)];
    for q in (8..near.len().saturating_sub(JOB.len())).filter(|q| near[*q..].starts_with(JOB)) {
        let mut t = Reader { d: r.d, at: from + q - 8 };
        let ends = (|| {
            let n = t.count().filter(|n| (1..=16).contains(n))?;
            for _ in 0..n {
                t.text()?.starts_with(JOB).then_some(())?;
                t.skip(1)?;
            }
            t.skip(11)?;
            let end = t.at;
            if last {
                // The leader, the money and seven more values close the part.
                t.steps(&[Text(1), Int(4), Text(1), Byte(1), Int(3)])?;
            } else {
                t.text()?.starts_with(b"UNIT_MASTER_").then_some(())?;
            }
            Some(end)
        })();
        if let Some(end) = ends {
            r.at = end;
            return Some(());
        }
    }
    None
}

fn places(p: &[u8], version: u16) -> Option<Places> {
    let first = usize::try_from(word(p, 0)?).ok()?;
    let length = first.checked_add(4)?;
    let from = length.checked_add(4)?;
    let to = from.checked_add(usize::try_from(word(p, length)?).ok()?)?;
    let last = usize::try_from(word(p, to)?).ok()?;
    if to.checked_add(4)?.checked_add(last)? != p.len() {
        return None;
    }
    let mut r = Reader { d: &p[..to], at: from };
    r.steps(&[Int(1), Byte(9)])?;
    r.list(&[Text(1), Int(4)])?;
    r.list(&[Text(1), Int(1)])?;
    r.steps(&[Text(5)])?;
    r.list(&[Text(1), Int(4), Text(7), Int(19)])?;
    r.list(&[Text(1)])?;
    r.steps(&[Int(5 + 256)])?;
    r.blobs()?;
    for _ in 0..r.count()? {
        r.text()?;
        r.blobs()?;
    }
    r.steps(&[Int(1)])?;
    let convictions = r.at;
    r.steps(&[Int(8)])?;
    r.list(&[Text(1), Int(3), Text(1)])?;
    for _ in 0..3 {
        r.list(&[Text(1), Byte(1)])?;
    }
    if r.int()? != 0 {
        r.list(&[Int(3)])?;
    }
    r.steps(&[Int(1)])?;
    r.list(&[Int(1)])?;
    r.steps(&[Int(1), Text(1), Int(10)])?;
    r.list(&[Text(1), Byte(1)])?;
    r.steps(&[Text(1), Int(4), Byte(25), Text(2), Int(1), Text(2), Int(1)])?;
    if version > 0x38 {
        r.steps(&[Int(1), Byte(1)])?;
    }
    r.steps(&[Int(1)])?;
    let one = [Text(1), Byte(1), Int(1), Text(1), Byte(1), Text(2), Byte(1), Text(3), Int(1), Text(1), Int(3), Text(1)];
    r.list(&one)?;
    r.steps(&[Byte(1), Int(5)])?;
    r.list(&[Text(1), Int(1)])?;
    for _ in 0..if version > 0x38 { 5 } else { 3 } {
        r.map()?;
    }
    let (_, battle, _, materials, medals) = (r.map()?, r.map()?, r.map()?, r.map()?, r.map()?);
    let accessories = r.map()?;
    r.map()?;
    r.list(&[Text(1), Int(2)])?;
    r.list(&[Byte(2), Text(1), Int(2)])?;
    r.list(&[Byte(1), Text(1)])?;
    r.list(&[Byte(1), Int(1)])?;
    r.list(&[Text(1), Byte(4)])?;
    let n = r.count()?;
    let mut units = vec![];
    for i in 0..n {
        let id = r.text()?.strip_prefix(b"UNIT_MASTER_")?;
        r.steps(&[Text(1), Int(2), Byte(1), Int(1), Byte(5), Int(2), Text(1), Byte(2)])?;
        let more = r.int()? != 0;
        r.list(&[Int(3)])?;
        r.list(&[Byte(1)])?;
        if more {
            r.list(&[Text(1)])?;
            r.steps(&[Byte(12)])?;
        }
        r.steps(&[Byte(2)])?;
        if let Some(u) = id.strip_prefix(b"CH_P").and_then(|id| UNITS.iter().find(|u| u.0.as_bytes() == id)) {
            units.push((u.1, r.at));
        }
        r.steps(&[Int(16)])?;
        end_of_unit(&mut r, i + 1 == n)?;
    }
    r.text()?;
    word(r.d, r.at)?;
    Some(Places { length, convictions, bags: [battle, materials, medals, accessories], units, money: r.at })
}

/// The name of each bag on the screen, what it can hold.
const BAGS: [(&str, &[(&str, &str)]); 4] = [("Battle items", &BATTLE), ("Upgrade materials", &MATERIALS), ("Medals", &MEDALS), ("Accessories", &ACCESSORIES)];

/// Writes the changed counts: an item set to 0 leaves its list and a new one goes to its end.
fn put(p: &mut Vec<u8>, chosen: &[(Arc<str>, String)], version: u16) -> Result<(), String> {
    let mut at = places(p, version).ok_or("This save could not be read back")?;
    for (id, n) in chosen {
        let n: i32 = n.parse().map_err(|_| "This value is out of range")?;
        let b = BAGS.iter().position(|b| b.1.iter().any(|x| x.0 == &**id)).ok_or("This item is not known")?;
        let held = &mut at.bags[b].held;
        match held.iter().position(|e| e.0 == **id) {
            Some(i) if n == 0 => {
                held.remove(i);
            }
            Some(i) => held[i].1 = n,
            None => held.push((id.to_string(), n)),
        }
    }
    let before = p.len();
    for b in at.bags.iter().rev() {
        p.splice(b.from..b.to, b.write());
    }
    let size = word(p, at.length).ok_or("This save could not be read back")? as i64 + p.len() as i64 - before as i64;
    p[at.length..at.length + 4].copy_from_slice(&(size as i32).to_le_bytes());
    Ok(())
}

fn put_old(p: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    put(p, chosen, 0)
}

fn put_new(p: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    put(p, chosen, u16::MAX)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "not a Triangle Strategy save".to_string();
    let (start, _) = block(d).ok_or_else(bad)?;
    let version = u16::from_le_bytes([d[start + 4], d[start + 5]]);
    let p = open(d).ok_or_else(bad)?;
    let at = places(&p, version).ok_or("this version of the game's saves is not known")?;
    let mut b = Builder::new(&p);
    b.inside(d, close);
    b.ranged(&["Money"], at.money, Kind::I32, 0, MONEY);
    for (i, name) in ["Liberty", "Utility", "Morality"].into_iter().enumerate() {
        b.ranged(&["Convictions", name], at.convictions + 4 * (i + 1), Kind::I32, 0, CONVICTION);
    }
    for &(name, stats) in &at.units {
        // Who hasn't joined yet is at level 1 with no experience, and joins at a level the story sets.
        let new = word(&p, stats) == Some(1) && word(&p, stats + 4) == Some(0);
        if !new || name == UNITS[0].1 {
            b.ranged(&["Characters", name, "Level"], stats, Kind::I32, 1, LEVEL);
            b.ranged(&["Characters", name, "Experience"], stats + 4, Kind::I32, 0, 99);
        }
    }
    for ((bag, known), here) in BAGS.into_iter().zip(&at.bags) {
        for (id, name) in known {
            let mut same = here.held.iter().filter(|e| e.0 == *id);
            let n = same.next().map_or(0, |e| i64::from(e.1));
            if same.next().is_some() || n < 0 {
                continue;
            }
            // Some of the accessories are worn, and the list doesn't say which.
            let low = if bag == "Accessories" { n } else { 0 };
            b.count(&[bag, name], n, low, STACK.max(n), id.to_string());
        }
    }
    b.agree_by(same_party);
    Ok(b.finish_with(KIND, Checksum::None, Some(if version > 0x38 { put_new } else { put_old })))
}

/// Someone set back to level 1 without experience reads as not having joined, so they may be in
/// only one of the two.
fn same_party(edited: &Value, read: &Value) -> bool {
    let joined = |v: &Value| {
        let mut v = v.clone();
        if let Some(all) = v.get_mut("Characters").and_then(Value::as_object_mut) {
            all.retain(|_, c| c["Level"] != 1 || c["Experience"] != 0);
        }
        v
    };
    joined(edited) == joined(read)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(&(s.len() as u32 + 1).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
        out.push(0);
    }

    fn numbers(out: &mut Vec<u8>, n: &[i32]) {
        n.iter().for_each(|n| out.extend_from_slice(&n.to_le_bytes()));
    }

    fn bag(out: &mut Vec<u8>, held: &[(&str, i32)]) {
        numbers(out, &[held.len() as i32]);
        for (id, n) in held {
            text(out, id);
            numbers(out, &[*n]);
        }
    }

    /// A made-up save with two characters and everything that isn't read left empty.
    fn sample(version: u16) -> Vec<u8> {
        let new = version > 0x38;
        let mut s = vec![0u8; 4 + 9 + 8 + 5 * 4 + 8 + 261 * 4 + 8 + 4];
        numbers(&mut s, &[0, 2000, 1000, 1500, 0, 0, 0, 0]);
        s.extend(vec![0u8; 4 * 4 + 4 + 8 + 48 + 4]);
        s.extend(vec![0u8; 4 + 16 + 25 + 8 + 4 + 8 + 4 + if new { 5 } else { 0 } + 4]);
        s.extend(vec![0u8; 4 + 1 + 20 + 4 + if new { 20 } else { 12 }]);
        bag(&mut s, &[("NOTE_NOTE_KEYITEM_SOLT", 1)]);
        bag(&mut s, &[("ITEM_BATTLE_OIL", 4), ("ITEM_BATTLE_NEW", 7), ("ITEM_BATTLE_HEAL_ALL", 2)]);
        bag(&mut s, &[]);
        bag(&mut s, &[("ITEM_UPGRADEMATERIAL_LVUP_IRON_RANK1", 9)]);
        bag(&mut s, &[]);
        bag(&mut s, &[("BATTLE_ACCESSARY_HP_RING", 2)]);
        s.extend(vec![0u8; 6 * 4]);
        numbers(&mut s, &[3]);
        for (id, level, exp) in [("P001", 12, 40), ("P002", 9, 5), ("P009", 1, 0)] {
            text(&mut s, &format!("UNIT_MASTER_CH_{id}"));
            text(&mut s, "None");
            s.extend(vec![0u8; 8 + 1 + 4 + 5 + 8]);
            text(&mut s, "None");
            s.extend(vec![0u8; 2 + 4 + 8 + 2]);
            numbers(&mut s, &[level, exp]);
            s.extend(vec![1u8; 14 * 4 + 30]);
            numbers(&mut s, &[1]);
            text(&mut s, &format!("BATTLE_JOB_CH_{id}_1"));
            s.extend(vec![0u8; 1 + 11]);
        }
        text(&mut s, "UNIT_MASTER_CH_P001");
        numbers(&mut s, &[5000, 0, 0, 0]);
        text(&mut s, "None");
        s.extend(vec![0u8; 1 + 12 + 1]);
        let mut p = vec![];
        numbers(&mut p, &[3]);
        p.extend_from_slice(b"abc");
        numbers(&mut p, &[s.len() as i32]);
        p.extend(s);
        numbers(&mut p, &[2]);
        p.extend_from_slice(b"yz");
        let mut outer = b"GVAS....bulkData\0\x0E\0\0\0ArrayProperty\0".to_vec();
        outer.extend(vec![0u8; 8]);
        outer.extend_from_slice(b"\x0D\0\0\0ByteProperty\0\0");
        let size = HEAD + SUM + 1;
        numbers(&mut outer, &[size as i32]);
        outer.extend_from_slice(MAGIC);
        outer.extend_from_slice(&version.to_le_bytes());
        outer.extend_from_slice(&[1, 0, 1, 0, 0, 1]);
        outer.extend(vec![0u8; size - 0x0C]);
        outer.extend_from_slice(b"\x05\0\0\0None\0\0\0\0\0");
        close(&outer, &p)
    }

    #[test]
    fn values_and_lists_change_in_both_versions() {
        for version in [0x34, 0x39] {
            let d = sample(version);
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!(t.view["Money"], 5000);
            assert_eq!(t.view["Convictions"]["Utility"], 1000);
            assert_eq!(t.view["Characters"]["Roland"]["Level"], 9);
            assert!(t.view["Characters"].get("Rudolph").is_none());
            assert_eq!(t.view["Battle items"]["Oil Jug"], 4);
            t.set("/Money", 123_456.into()).unwrap();
            t.set("/Characters/Serenoa/Level", 50.into()).unwrap();
            assert!(t.set("/Characters/Serenoa/Level", 51.into()).is_err());
            assert!(t.set("/Accessories/HP Ring", 1.into()).is_err());
            t.set("/Accessories/Speed Ring", 3.into()).unwrap();
            t.set("/Battle items/Oil Jug", 0.into()).unwrap();
            t.set("/Upgrade materials/Iron", 99.into()).unwrap();
            t.set("/Medals/Medal of Valor", 5.into()).unwrap();
            let out = t.to_bytes().unwrap();
            assert_eq!(*parse(&out).unwrap().view, *t.view);
            let bags = places(&open(&out).unwrap(), version).unwrap().bags.map(|b| b.held);
            let held = |b: &[(&str, i32)]| b.iter().map(|e| (e.0.to_string(), e.1)).collect::<Vec<_>>();
            assert_eq!(bags[0], held(&[("ITEM_BATTLE_NEW", 7), ("ITEM_BATTLE_HEAL_ALL", 2)]));
            assert_eq!(bags[2], held(&[("ITEM_CLASSMEDAL_HIGH", 5)]));
            assert_eq!(bags[3], held(&[("BATTLE_ACCESSARY_HP_RING", 2), ("BATTLE_ACCESSARY_SPEED_RING", 3)]));
            assert!(open(&out).unwrap().ends_with(b"yz") && out.ends_with(b"None\0\0\0\0\0"));
        }
    }

    #[test]
    fn a_damaged_or_cut_save_is_not_opened() {
        let d = sample(0x34);
        assert!(parse(&d).is_ok());
        let at = block(&d).unwrap().0;
        for i in [at + 0x0C, at + HEAD, d.len() - 20] {
            let mut bad = d.clone();
            bad[i] ^= 1;
            assert!(parse(&bad).is_err());
        }
        assert!(parse(&d[..d.len() - 40]).is_err());
        let p = open(&d).unwrap();
        for n in 0..p.len() {
            assert!(places(&p[..n], 0x34).is_none());
        }
    }

    /// `SAVE_EDITOR_TRIANGLE` (a folder of public saves) and `_OUT` (where the edited copies go).
    #[test]
    #[ignore]
    fn real_files() {
        let (dir, out) = (std::env::var("SAVE_EDITOR_TRIANGLE").unwrap(), std::env::var("SAVE_EDITOR_TRIANGLE_OUT").unwrap());
        for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().ends_with(".sav")) {
            let d = std::fs::read(f.path()).unwrap();
            let mut dec = crate::formats::decode(&d);
            assert_eq!(crate::formats::encode(&dec.layers, &dec.content).unwrap(), d);
            let crate::formats::Content::Tree(t) = &mut dec.content else { continue };
            println!("{:?} {}", f.file_name(), t.kind_name);
            if t.kind_name != KIND {
                continue;
            }
            for (at, n) in [("/Money", 777_777), ("/Convictions/Morality", 9_000), ("/Characters/Serenoa/Level", 45), ("/Characters/Roland/Experience", 98), ("/Battle items/Oil Jug", 0), ("/Battle items/Swift Spice", 99), ("/Upgrade materials/Diamond", 99), ("/Medals/Medal of Valor", 12), ("/Accessories/Jump Bangle", 2)] {
                t.set(at, n.into()).unwrap();
            }
            let bytes = crate::formats::encode(&dec.layers, &dec.content).unwrap();
            std::fs::write(std::path::Path::new(&out).join(f.file_name()), &bytes).unwrap();
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(0x34), 30);
    }

    #[test]
    fn someone_set_back_to_the_start_may_be_gone() {
        let view = |level: i64| serde_json::json!({"Characters": {"Anna": {"Level": level, "Experience": 0}}});
        let none = serde_json::json!({"Characters": {}});
        assert!(same_party(&view(1), &none) && !same_party(&view(2), &none));
    }
}
