//! Dragon Quest XI S (PC `data000.sav` and friends).
//!
//! The file is an 8-byte header (1, then the length of the rest) and AES-256-ECB data. The plain
//! data starts with `SQEX`, holds its length after the engine version, and ends with padding to 16
//! bytes, the length again, a CRC-32 (the usual 0xEDB88320 polynomial) of everything before the
//! padding, and eight zeros. The body has no offsets into itself, so an item bag can grow.
//!
//! Layout facts and the key follow turtle-insect/DQ11_NS (GPL-3.0). Item names are in
//! `dq11_items.rs`.

use super::dq11_items::ITEMS;
use crate::i18n::tx;
use crate::tree::{esc, int_in, insert_unique, Backend, TreeDoc};
use aes::cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "Dragon Quest XI S save";
const KEY: &[u8; 32] = b"C5VbD9SJxe4FhK7wnWxy_LVSuHfbQjAU";
const CHARACTER: &[u8] = b"JackFriendGameCharacter\0";

fn crc32(d: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in d {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn crc_ok(plain: &[u8]) -> bool {
    let n = plain.len();
    if n < 32 || &plain[..4] != b"SQEX" {
        return false;
    }
    match (u32_at(plain, n - 16), u32_at(plain, n - 12)) {
        (Some(size), Some(crc)) => (size as usize) <= n - 16 && crc32(&plain[..size as usize]) == crc,
        _ => false,
    }
}

/// Opens an encrypted file: (8-byte header, plain data).
pub fn unpack(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if d.len() < 40 || (d.len() - 8) % 16 != 0 {
        return None;
    }
    let cipher = aes::Aes256::new(GenericArray::from_slice(KEY));
    // The first block tells for most files.
    let mut first = d[8..24].to_vec();
    super::crypto::decrypt_blocks(&cipher, &mut first);
    if !first.starts_with(b"SQEX") {
        return None;
    }
    let mut plain = d[8..].to_vec();
    super::crypto::decrypt_blocks(&cipher, &mut plain);
    crc_ok(&plain).then(|| (d[..8].to_vec(), plain))
}

/// Closes the plain data again: puts its length in the header, fixes the CRC and encrypts.
pub fn pack(plain: &[u8], header: &[u8]) -> Result<Vec<u8>, String> {
    let mut p = plain.to_vec();
    fix(&mut p);
    let cipher = aes::Aes256::new(GenericArray::from_slice(KEY));
    for blk in p.chunks_exact_mut(16) {
        cipher.encrypt_block(GenericArray::from_mut_slice(blk));
    }
    let mut out = header.to_vec();
    if out.len() == 8 && u32_at(&out, 0) == Some(1) {
        out[4..].copy_from_slice(&(p.len() as u32).to_le_bytes());
    }
    out.extend_from_slice(&p);
    Ok(out)
}

fn fix(d: &mut [u8]) {
    let n = d.len();
    if n >= 32 {
        if let Some(size) = u32_at(d, n - 16) {
            if (size as usize) <= n - 16 {
                let c = crc32(&d[..size as usize]);
                d[n - 12..n - 8].copy_from_slice(&c.to_le_bytes());
            }
        }
    }
}

pub fn looks(d: &[u8]) -> bool {
    crc_ok(d)
}

fn put32(d: &mut [u8], at: usize, v: i64) {
    d[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
}

/// One entry of an item bag.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    id: String,
    count: u32,
    max: u32,
    /// Where a character wears it, 0 in the shared bags.
    worn: u8,
}

/// An item bag: a count, then for each entry its id as text, the amount, the most the game
/// holds, and a byte for where it is worn.
#[derive(Clone, Debug)]
struct Bag {
    at: usize,
    end: usize,
    entries: Vec<Entry>,
}

fn bag(d: &[u8], at: usize) -> Option<Bag> {
    let c = u32_at(d, at)? as usize;
    if c > 2000 {
        return None;
    }
    let mut q = at + 4;
    let mut entries = vec![];
    for _ in 0..c {
        let l = u32_at(d, q)? as usize;
        if !(4..=40).contains(&l) || q + 4 + l + 9 > d.len() {
            return None;
        }
        let s = &d[q + 4..q + 4 + l];
        let id = &s[..l - 1];
        if s[l - 1] != 0 || id.len() < 3 || !id[0].is_ascii_alphabetic() || id[1] != b'_' || !id.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_') {
            return None;
        }
        q += 4 + l;
        entries.push(Entry { id: String::from_utf8_lossy(id).into_owned(), count: u32_at(d, q)?, max: u32_at(d, q + 4)?, worn: d[q + 8] });
        q += 9;
    }
    Some(Bag { at, end: q, entries })
}

/// The shared bags, which follow each other: items, equipment, key items, recipe books, and the
/// medals, pearls and tokens. Characters' own bags come before them.
fn shared_bags(d: &[u8], from: usize) -> Option<[Bag; 5]> {
    let mut p = from;
    while p + 8 < d.len() {
        let Some(items) = bag(d, p) else {
            p += 1;
            continue;
        };
        if items.entries.is_empty() {
            p += 1;
            continue;
        }
        p = items.end;
        if !items.entries.iter().all(|e| e.worn == 0 && i64::from(e.max) == STACK && e.id.starts_with("I_")) {
            continue;
        }
        let next = |b: &Bag| bag(d, b.end + 4).filter(|_| u32_at(d, b.end) == Some(0));
        let Some(gear) = next(&items).filter(|b| b.entries.iter().all(|e| e.worn == 0 && !e.id.starts_with("I_"))) else { continue };
        let Some(key) = next(&gear) else { continue };
        let Some(books) = next(&key) else { continue };
        let Some(medals) = next(&books).filter(|b| b.entries.iter().any(|e| MEDALS.iter().any(|m| m.0 == e.id))) else { continue };
        return Some([items, gear, key, books, medals]);
    }
    None
}

/// The most of one item in the bag, in the game's own records.
pub const STACK: i64 = 99;
const MEDALS: [(&str, &str); 3] = [("I_USE_045", "Mini medals"), ("I_USE_046", "Perfectionist pearls"), ("I_USE_048", "Casino tokens")];

/// The name of an item id; forged equipment has a thousand added for each level.
fn name(id: &str) -> Option<String> {
    let find = |id: &str| ITEMS.binary_search_by(|r| r.0.cmp(id)).ok().map(|i| ITEMS[i].1);
    if let Some(n) = find(id) {
        return Some(n.to_string());
    }
    let (kind, number) = id.rsplit_once('_')?;
    let number: u32 = number.parse().ok()?;
    if id.starts_with("I_") || !(1000..4000).contains(&number) {
        return None;
    }
    Some(format!("{} +{}", find(&format!("{kind}_{:04}", number % 1000))?, number / 1000))
}

#[derive(Clone, Debug)]
enum Leaf {
    /// A number of four bytes: (where, smallest, largest).
    Num(usize, i64, i64),
    /// Gold; what was earned in all, right after, is never less.
    Gold(usize),
    /// An amount in a shared bag: (bag, entry, smallest). 0 takes the entry out.
    Count(usize, usize, i64),
    /// An item that isn't in a shared bag yet.
    New(usize, &'static str),
}

#[derive(Clone, Debug)]
struct Save {
    data: Arc<Vec<u8>>,
    bags: Arc<Vec<Bag>>,
    leaves: Arc<Vec<Leaf>>,
}

impl Backend for Save {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut d = self.data.as_ref().clone();
        let mut bags: Vec<Option<Vec<Entry>>> = vec![None; self.bags.len()];
        for (leaf, v) in changes {
            self.check(*leaf, v)?;
            let n = v.as_i64().unwrap_or(0);
            match self.leaves[*leaf] {
                Leaf::Num(at, ..) => put32(&mut d, at, n),
                Leaf::Gold(at) => {
                    put32(&mut d, at, n);
                    let all = i64::from(u32_at(&d, at + 4).unwrap_or(0));
                    put32(&mut d, at + 4, all.max(n));
                }
                Leaf::Count(b, i, _) => bags[b].get_or_insert_with(|| self.bags[b].entries.clone())[i].count = n as u32,
                Leaf::New(..) if n == 0 => {}
                Leaf::New(b, id) => {
                    bags[b].get_or_insert_with(|| self.bags[b].entries.clone()).push(Entry { id: id.into(), count: n as u32, max: STACK as u32, worn: 0 })
                }
            }
        }
        // From the last bag to the first, so that the places of the others stay right.
        let mut moved = false;
        for (b, entries) in bags.iter().enumerate().rev() {
            let Some(entries) = entries else { continue };
            let kept: Vec<&Entry> = entries.iter().enumerate().filter(|(i, e)| e.count > 0 || self.bags[b].entries.get(*i).is_some_and(|old| old.count == 0)).map(|e| e.1).collect();
            let mut out = (kept.len() as u32).to_le_bytes().to_vec();
            for e in kept {
                out.extend_from_slice(&(e.id.len() as u32 + 1).to_le_bytes());
                out.extend_from_slice(e.id.as_bytes());
                out.push(0);
                out.extend_from_slice(&e.count.to_le_bytes());
                out.extend_from_slice(&e.max.to_le_bytes());
                out.push(e.worn);
            }
            let place = self.bags[b].at..self.bags[b].end;
            moved |= out.len() != place.len();
            d.splice(place, out);
        }
        if moved {
            resize(&mut d, self.data.len(), self.bags.iter().map(|b| b.end).max().unwrap_or(0))?;
        }
        fix(&mut d);
        Ok(d)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (lo, hi) = match &self.leaves[leaf] {
            Leaf::Num(_, lo, hi) => (*lo, *hi),
            Leaf::Gold(_) => (0, GOLD_MAX),
            Leaf::Count(b, i, lo) => {
                let e = &self.bags[*b].entries[*i];
                (*lo, e.max.max(e.count).into())
            }
            Leaf::New(..) => (0, STACK),
        };
        int_in(v, lo.into(), hi.into(), "This value").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Puts the new length in the two places that hold it, and pads the end to 16 bytes again.
/// `was` is how long the data was before the bags changed, `last` where the last bag ended.
fn resize(d: &mut Vec<u8>, was: usize, last: usize) -> Result<(), String> {
    let n = d.len();
    let size = u32_at(d, n - 16).unwrap_or(0) as usize;
    let at = SIZE_AT + u32_at(d, SIZE_AT - 4).unwrap_or(0) as usize;
    if size > was - 16 || at + 4 > size || last > size || u32_at(d, at) != Some(size as u32) {
        return Err("This save's length is stored in a way the editor doesn't know, so items can't be added or used up.".into());
    }
    let new = size + n - was;
    d.truncate(new);
    put32(d, at, new as i64);
    d.resize(new.next_multiple_of(16), 0);
    d.extend_from_slice(&(new as u32).to_le_bytes());
    d.extend_from_slice(&[0; 12]);
    Ok(())
}

/// Where the engine version text starts; the length of the data is right after it.
const SIZE_AT: usize = 0x1a;
const GOLD_MAX: i64 = 9_999_999;
/// Gold is this far before the number of characters.
const GOLD_BACK: usize = 33;

/// Label, place after the character's name, smallest, largest.
const STATS: [(&str, usize, i64, i64); 13] = [
    ("Level", 0, 1, 99),
    ("Experience", 56, 0, 9_999_999),
    ("HP", 4, 0, 999),
    ("Max HP", 40, 1, 999),
    ("MP", 8, 0, 999),
    ("Max MP", 44, 0, 999),
    ("Attack", 12, 0, 999),
    ("Defence", 16, 0, 999),
    ("Agility", 20, 0, 999),
    ("Deftness", 24, 0, 999),
    ("Charm", 28, 0, 999),
    ("Magical might", 32, 0, 999),
    ("Magical mending", 36, 0, 999),
];

/// Collects the view and where its values live.
#[derive(Default)]
struct Build {
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
}

impl Build {
    fn add(&mut self, m: &mut Map<String, Value>, group: &str, k: &str, v: i64, leaf: Leaf) {
        let k = insert_unique(m, k, Value::from(v));
        self.editable.insert(format!("/{group}/{}", esc(&k)), self.leaves.len());
        self.leaves.push(leaf);
    }

    /// The items in a shared bag, and at 0 the ones of its kind that can be added.
    fn bag(&mut self, group: &str, b: usize, bag: &Bag) -> Value {
        let mut m = Map::new();
        let mut have: HashMap<&str, usize> = HashMap::new();
        for e in &bag.entries {
            *have.entry(&e.id).or_default() += 1;
        }
        let addable = |id: &str| ITEMS.binary_search_by(|r| r.0.cmp(id)).is_ok_and(|i| ITEMS[i].2);
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for (i, e) in bag.entries.iter().enumerate() {
            let mut label = name(&e.id).unwrap_or_else(|| e.id.clone());
            // Counted within the stacks of one item, which are never used up, so the numbers stay
            // when another item leaves the bag.
            let nth = seen.entry(&e.id).or_default();
            *nth += 1;
            if have[&e.id.as_str()] > 1 {
                label = format!("{label} (stack {nth})");
            }
            // Used up only where the item stays listed afterwards, and never the last entry: an
            // empty bag can't be told apart when the save is read again.
            let spend = have[&e.id.as_str()] == 1 && addable(&e.id) && i > 0;
            self.add(&mut m, group, &label, e.count.into(), Leaf::Count(b, i, i64::from(!spend).min(e.count.into())));
        }
        for (id, name, _) in ITEMS.iter().filter(|r| r.2 && r.0.starts_with("I_") == (b == 0) && !have.contains_key(r.0)) {
            self.add(&mut m, group, name, 0, Leaf::New(b, id));
        }
        Value::Object(m)
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Dragon Quest XI S save".into());
    }
    let mut b = Build::default();
    let (mut party, mut chars) = (Map::new(), Map::new());
    let places: Vec<usize> = memmem(d, CHARACTER);
    if let Some(at) = places.first().and_then(|p| p.checked_sub(8 + GOLD_BACK)) {
        let count = at + GOLD_BACK;
        let (gold, all) = (u32_at(d, at).unwrap_or(0), u32_at(d, at + 4).unwrap_or(0));
        if at > 0 && d[at - 1] <= 1 && u32_at(d, count) == Some(places.len() as u32) && gold <= all && i64::from(gold) <= GOLD_MAX {
            b.add(&mut party, "Party", "Gold", gold.into(), Leaf::Gold(at));
        }
    }
    for p in &places {
        let at = p + CHARACTER.len();
        let Some((name, len)) = text(d, at) else { continue };
        let v = at + 4 + len + 6;
        if v + 60 > d.len() {
            continue;
        }
        let name = if name.is_empty() { format!("Character {}", chars.len() + 1) } else { name };
        let mut key = name.clone();
        for n in 2.. {
            if !chars.contains_key(&key) {
                break;
            }
            key = format!("{name} ({n})");
        }
        let group = format!("Characters/{}", esc(&key));
        let mut m = Map::new();
        for (label, off, lo, hi) in STATS {
            let now = i64::from(u32_at(d, v + off).unwrap_or(0));
            b.add(&mut m, &group, label, now, Leaf::Num(v + off, lo.min(now), hi.max(now)));
        }
        chars.insert(key, Value::Object(m));
    }
    let bags = shared_bags(d, places.last().copied().unwrap_or(0));
    if chars.is_empty() && bags.is_none() {
        return Err("no characters or item bags found".into());
    }
    let mut root = Map::new();
    let mut kept = vec![];
    if let Some([items, gear, key, _, medals]) = bags {
        for (i, e) in medals.entries.iter().enumerate() {
            if let Some((_, label)) = MEDALS.iter().find(|m| m.0 == e.id) {
                b.add(&mut party, "Party", label, e.count.into(), Leaf::Count(2, i, i64::from(e.count > 0)));
            }
        }
        let groups = [("Items", b.bag("Items", 0, &items)), ("Equipment", b.bag("Equipment", 1, &gear))];
        root.extend(groups.map(|(k, v)| (k.to_string(), v)));
        let names: Vec<Value> = key.entries.iter().map(|e| name(&e.id).unwrap_or_else(|| e.id.clone()).into()).collect();
        root.insert("Key items".into(), Value::Array(names));
        kept = vec![items, gear, medals];
    }
    root.insert("Party".into(), Value::Object(party));
    root.insert("Characters".into(), Value::Object(chars));
    let back = Save { data: Arc::new(d.to_vec()), bags: Arc::new(kept), leaves: Arc::new(b.leaves) };
    Ok(TreeDoc::new(Value::Object(root), b.editable, KIND, Box::new(back)).with_note(tx("Close the game first.")))
}

fn memmem(d: &[u8], what: &[u8]) -> Vec<usize> {
    d.windows(what.len()).enumerate().filter(|(_, w)| *w == what).map(|(i, _)| i).collect()
}

/// A text of the engine: its length and the bytes, or a negative length and UTF-16. Gives the text
/// and how many bytes it takes after the length.
fn text(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = u32_at(d, at)? as i32;
    let raw = |len: usize| d.get(at + 4..at + 4 + len);
    match n {
        1..=40 => {
            let s = raw(n as usize)?;
            (s.last() == Some(&0)).then(|| (String::from_utf8_lossy(&s[..s.len() - 1]).into_owned(), s.len()))
        }
        -40..=-1 => {
            let s = raw(n.unsigned_abs() as usize * 2)?;
            let units: Vec<u16> = s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            (units.last() == Some(&0)).then(|| (String::from_utf16_lossy(&units[..units.len() - 1]), s.len()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{verified, Content};

    fn put_text(d: &mut Vec<u8>, s: &str) {
        d.extend_from_slice(&(s.len() as u32 + 1).to_le_bytes());
        d.extend_from_slice(s.as_bytes());
        d.push(0);
    }

    fn put_bag(d: &mut Vec<u8>, entries: &[(&str, u32, u32)]) {
        d.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for (id, n, max) in entries {
            put_text(d, id);
            d.extend_from_slice(&n.to_le_bytes());
            d.extend_from_slice(&max.to_le_bytes());
            d.push(0);
        }
        d.extend_from_slice(&[0; 4]);
    }

    fn plain() -> Vec<u8> {
        let mut d = b"SQEX".to_vec();
        d.resize(SIZE_AT - 4, 0);
        put_text(&mut d, "++UE4+Release-4.18");
        let size_at = d.len();
        d.extend_from_slice(&[0; 40]);
        d.push(1);
        for v in [500u32, 800] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(&[0; GOLD_BACK - 8]);
        d.extend_from_slice(&1u32.to_le_bytes());
        d.extend_from_slice(&24u32.to_le_bytes());
        d.extend_from_slice(CHARACTER);
        put_text(&mut d, "Player");
        d.extend_from_slice(&[1, 1, 1, 1, 5, 0]);
        for v in [43u32, 384, 166, 146, 61, 131, 82, 113, 141, 144, 364, 166, 7, 5, 515051, 0] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        put_bag(&mut d, &[("I_USE_001", 5, 99), ("I_MIN_001", 3, 99), ("I_USE_999", 1, 99)]);
        put_bag(&mut d, &[("W_SWD_0001", 1, 99), ("W_SWD_3002", 2, 99), ("W_CLW_0001", 1, 99), ("W_SWD_0002", 1, 99), ("W_SWD_0002", 4, 99)]);
        put_bag(&mut d, &[("I_S_014", 1, 1)]);
        put_bag(&mut d, &[]);
        put_bag(&mut d, &[("I_USE_046", 10, 9999), ("I_USE_045", 5, 999)]);
        d.extend_from_slice(&[7; 21]);
        let size = d.len() as u32;
        d[size_at..size_at + 4].copy_from_slice(&size.to_le_bytes());
        d.resize(d.len().next_multiple_of(16), 0);
        d.extend_from_slice(&size.to_le_bytes());
        d.extend_from_slice(&[0; 12]);
        fix(&mut d);
        d
    }

    /// Saves the way the program does: the bytes have to read back as edited.
    fn saved(doc: &TreeDoc) -> Vec<u8> {
        let out = doc.to_bytes().unwrap();
        assert!(verified(&Content::Tree(Box::new(parse(&out).unwrap())), &Content::Tree(Box::new(doc.clone()))), "reads back as edited");
        out
    }

    #[test]
    fn encrypts_and_edits() {
        let d = plain();
        assert!(looks(&d));
        let enc = pack(&d, b"HEADER12").unwrap();
        let (h, p) = unpack(&enc).unwrap();
        assert_eq!((h.as_slice(), &p), (b"HEADER12".as_slice(), &d));
        let header = [1, 0, 0, 0, 9, 9, 9, 9];
        assert_eq!(pack(&d, &header).unwrap()[4..8], (d.len() as u32).to_le_bytes());
        let mut t = parse(&d).unwrap();
        assert_eq!(saved(&t), d);
        t.set("/Characters/Player/Level", 99.into()).unwrap();
        t.set("/Party/Gold", 1000.into()).unwrap();
        t.set("/Party/Mini medals", 100.into()).unwrap();
        let out = saved(&t);
        assert_eq!(out.len(), d.len());
        assert!(memmem(&out, &[0xe8, 3, 0, 0, 0xe8, 3, 0, 0]).len() == 1, "total gold is never less");
    }

    #[test]
    fn items_are_added_and_used_up() {
        let d = plain();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Equipment"]["Copper Sword +3"], 2);
        assert_eq!(t.view["Key items"][0], "Fun-Size Forge");
        assert!(t.set("/Items/Benevolessence", 0.into()).is_err(), "it could not be put back");
        t.set("/Items/Copper Ore", 0.into()).unwrap();
        t.set("/Items/Panacea", 99.into()).unwrap();
        t.set("/Items/Iron Ore", 12.into()).unwrap();
        t.set("/Equipment/Ice Axe", 1.into()).unwrap();
        assert!(t.set("/Items/Dragon Hide", 100.into()).is_err());
        t.set("/Equipment/Copper Sword (stack 2)", 9.into()).unwrap();
        let out = saved(&t);
        let grew = 2 * (4 + 10 + 9) + (4 + 11 + 9) - (4 + 10 + 9);
        let size = u32_at(&d, d.len() - 16).unwrap() + grew;
        assert_eq!(u32_at(&out, out.len() - 16), Some(size));
        assert_eq!(u32_at(&out, SIZE_AT + 19), Some(size));
        assert_eq!(out.len() % 16, 0);
        assert!(looks(&out));
        assert_eq!(out[size as usize - 21..size as usize], [7; 21]);
        // Undoing the edits gives the old file back.
        let mut back = parse(&out).unwrap();
        for (p, v) in [("/Items/Panacea", 0), ("/Items/Iron Ore", 0), ("/Equipment/Ice Axe", 0), ("/Items/Copper Ore", 3), ("/Equipment/Copper Sword (stack 2)", 4)] {
            back.set(p, v.into()).unwrap();
        }
        assert_eq!(saved(&back).len(), d.len());
        // An item before a stacked one leaves the bag.
        back.set("/Equipment/Iron Claws", 0.into()).unwrap();
        assert_eq!(parse(&saved(&back)).unwrap().view["Equipment"]["Copper Sword (stack 2)"], 4);
        // A length that doesn't cover the bags: numbers can be edited, the bags can't grow.
        let mut odd = d.clone();
        for at in [SIZE_AT + 19, d.len() - 16] {
            put32(&mut odd, at, 0);
        }
        fix(&mut odd);
        let mut t = parse(&odd).unwrap();
        t.set("/Items/Iron Ore", 12.into()).unwrap();
        assert!(t.to_bytes().is_err());
    }

    /// Research aid: SAVE_EDITOR_DQ11 = a save file, DQ11_OUT = where to write its plain data and,
    /// with ".new" added, an edited copy.
    #[test]
    #[ignore]
    fn real_file() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_DQ11").unwrap()).unwrap();
        let (h, plain) = unpack(&d).unwrap();
        assert_eq!(pack(&plain, &h).unwrap(), d);
        let mut t = parse(&plain).unwrap();
        assert_eq!(saved(&t), plain);
        let out = std::env::var("DQ11_OUT").unwrap();
        std::fs::write(&out, &plain).unwrap();
        println!("{}", serde_json::to_string(&t.view).unwrap());
        t.set("/Party/Gold", 9_999_999.into()).unwrap();
        t.set("/Party/Casino tokens", 9_999_999.into()).unwrap();
        let all: Vec<String> = t.editable.keys().filter(|p| p.starts_with("/Items/") || p.starts_with("/Equipment/")).map(|p| p.to_string()).collect();
        for p in all {
            t.set(&p, 99.into()).unwrap();
        }
        t.set("/Items/Medicinal Herb", 0.into()).or_else(|_| t.set("/Items/Medicinal Herb", 1.into())).unwrap();
        std::fs::write(out + ".new", saved(&t)).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("plain", &plain(), 30);
    }
}
