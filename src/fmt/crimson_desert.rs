//! Crimson Desert, `save.save` of each slot folder.
//!
//! A 128-byte header in front of an LZ4 block under ChaCha20: version and lengths, the 16 bytes
//! the cipher starts from, and an HMAC-SHA256 of the packed data. The body starts with a table
//! of every record type and its fields, so records are read by the table and never by fixed
//! places. The container and the layout follow SaveContainer.cs, ParcLayout.cs (MPL-2.0) and
//! ParcReader.cs (MIT) of crimson-desert-save-editor.
//!
//! A bag keeps one record per stacking item, however many there are, and shows it over as many
//! slots as the item's stack size asks for. So the most one can hold depends on the free slots.

use super::bytes::{size16_at, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::{esc, insert_unique, Rules, TreeDoc};
use hmac::{Hmac, Mac};
use serde_json::{Map, Value};
use sha2::Sha256;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

pub const KIND: &str = "Crimson Desert save";
const HEADER: usize = 128;
const NONCE: usize = 0x1A;
const SIGNATURE: usize = 0x2A;
const MOST: usize = 128 << 20;

fn key() -> [u8; 32] {
    const BASE: [u8; 31] = [
        0xC4, 0x1B, 0x8E, 0x73, 0x0D, 0xF2, 0x59, 0xA6, 0x37, 0xCC, 0x04, 0xE9, 0xB1, 0x2F, 0x96, 0x68, 0xDA, 0x10, 0x7A, 0x85, 0x3E, 0x61, 0xF9, 0x22, 0x4D, 0xB8, 0x0A, 0xD7, 0x5C,
        0x13, 0xEF,
    ];
    let with = b"^Pearl--#Abyss__@!!PRIVATE_HMAC_SECRET_CHECK";
    std::array::from_fn(|i| if i < 31 { BASE[i] ^ with[i] } else { 0 })
}

/// ChaCha20 with a 16-byte start value: a 64-bit counter and eight more bytes.
fn chacha(d: &mut [u8], key: &[u8; 32], start: &[u8; 16]) {
    let word = |b: &[u8], i: usize| u32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap());
    let mut state = [0u32; 16];
    state[..4].copy_from_slice(&[0x6170_7865, 0x3320_646E, 0x7962_2D32, 0x6B20_6574]);
    for i in 0..8 {
        state[4 + i] = word(key, i);
    }
    for i in 0..4 {
        state[12 + i] = word(start, i);
    }
    fn quarter(x: &mut [u32; 16], [a, b, c, d]: [usize; 4]) {
        for (turn_d, turn_b) in [(16, 12), (8, 7)] {
            x[a] = x[a].wrapping_add(x[b]);
            x[d] = (x[d] ^ x[a]).rotate_left(turn_d);
            x[c] = x[c].wrapping_add(x[d]);
            x[b] = (x[b] ^ x[c]).rotate_left(turn_b);
        }
    }
    for part in d.chunks_mut(64) {
        let mut x = state;
        for _ in 0..10 {
            for q in [[0, 4, 8, 12], [1, 5, 9, 13], [2, 6, 10, 14], [3, 7, 11, 15], [0, 5, 10, 15], [1, 6, 11, 12], [2, 7, 8, 13], [3, 4, 9, 14]] {
                quarter(&mut x, q);
            }
        }
        let stream = x.iter().zip(state).flat_map(|(a, b)| a.wrapping_add(b).to_le_bytes());
        part.iter_mut().zip(stream).for_each(|(b, s)| *b ^= s);
        state[12] = state[12].wrapping_add(1);
        if state[12] == 0 {
            state[13] = state[13].wrapping_add(1);
        }
    }
}

fn sign(packed: &[u8]) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(&key()).expect("any key length works");
    mac.update(packed);
    mac
}

/// The unpacked body, when the signature is right.
fn open(d: &[u8]) -> Option<Vec<u8>> {
    if !d.starts_with(b"SAVE\x02\0") || d.len() < HEADER {
        return None;
    }
    let (size, packed) = (size_at(d, 0x12)?, size_at(d, 0x16)?);
    if size > MOST {
        return None;
    }
    let mut p = d.get(HEADER..HEADER.checked_add(packed)?)?.to_vec();
    chacha(&mut p, &key(), d[NONCE..NONCE + 16].try_into().ok()?);
    sign(&p).verify_slice(&d[SIGNATURE..SIGNATURE + 32]).ok()?;
    super::lz4_block(&p, size).filter(|b| b.len() == size)
}

fn put(outer: &[u8], body: &[u8]) -> Vec<u8> {
    let mut p = lz4_flex::block::compress(body);
    let mut out = outer[..HEADER].to_vec();
    out[0x12..0x16].copy_from_slice(&(body.len() as u32).to_le_bytes());
    out[0x16..0x1A].copy_from_slice(&(p.len() as u32).to_le_bytes());
    out[SIGNATURE..SIGNATURE + 32].copy_from_slice(&sign(&p).finalize().into_bytes());
    let start: [u8; 16] = outer[NONCE..NONCE + 16].try_into().unwrap();
    chacha(&mut p, &key(), &start);
    out.extend(p);
    let was = size_at(outer, 0x16).unwrap_or(0);
    out.extend(outer.get(HEADER + was..).unwrap_or(&[]));
    out
}

struct Field {
    name: String,
    kind: usize,
    size: usize,
}

struct Type {
    name: String,
    fields: Vec<Field>,
}

/// A field that is there: where its value starts, or the records it holds.
enum Node {
    At(usize, usize),
    One(Record),
    List(Vec<Record>),
}

type Record = HashMap<String, Node>;

struct Body<'a> {
    d: &'a [u8],
    types: Vec<Type>,
    /// Type and place of each block.
    blocks: Vec<(usize, usize)>,
}

impl<'a> Body<'a> {
    fn read(d: &'a [u8]) -> Option<Body<'a>> {
        fn text(d: &[u8], at: &mut usize) -> Option<String> {
            let n = size_at(d, *at).filter(|n| *n <= 256)?;
            let s = d.get(*at + 4..(*at + 4).checked_add(n)?)?;
            *at += 4 + n;
            String::from_utf8(s.to_vec()).ok()
        }
        let mut at = 20;
        let count = size16_at(d, 18)?;
        let mut types = vec![];
        for _ in 0..count {
            let name = text(d, &mut at)?;
            let n = size16_at(d, at).filter(|n| *n <= 1024)?;
            at += 2;
            let mut fields = vec![];
            for _ in 0..n {
                let name = text(d, &mut at)?;
                text(d, &mut at)?;
                fields.push(Field { name, kind: size16_at(d, at)?, size: size16_at(d, at + 2)? });
                at += 8;
            }
            types.push(Type { name, fields });
        }
        let blocks = size_at(d, at + 4)?;
        if size_at(d, at)? != 0 || size_at(d, at + 8)? != d.len() || blocks > d.len() / 20 {
            return None;
        }
        let blocks = (0..blocks).map(|i| at + 12 + 20 * i).map(|at| Some((size_at(d, at)?, size_at(d, at + 12)?))).collect::<Option<_>>()?;
        Some(Body { d, types, blocks })
    }

    fn block(&self, name: &str) -> Option<Record> {
        let &(kind, at) = self.blocks.iter().find(|(t, _)| self.types.get(*t).is_some_and(|t| t.name == name))?;
        let mask = size16_at(self.d, at)?;
        self.fields(kind, at + 2, at + 2 + mask + 4, 0).map(|r| r.0)
    }

    /// The fields of a record whose presence bits are at `mask`, and where they end. A missing
    /// array or list still takes one byte.
    fn fields(&self, kind: usize, mask: usize, mut at: usize, depth: usize) -> Option<(Record, usize)> {
        let mut out = Record::new();
        let bits = 8 * size16_at(self.d, mask.checked_sub(2)?)?;
        if self.types.get(kind)?.fields.len() > bits {
            return None;
        }
        for (i, f) in self.types.get(kind)?.fields.iter().enumerate() {
            let there = self.d.get(mask + i / 8)? >> (i % 8) & 1 == 1;
            let list = matches!(f.kind, 3 | 6 | 7);
            if !there {
                if list && *self.d.get(at)? != 1 {
                    return None;
                }
                at += usize::from(list);
                continue;
            }
            let node = match f.kind {
                0 | 2 => {
                    at += f.size;
                    Node::At(at - f.size, f.size)
                }
                1 | 3 => {
                    let head = if f.kind == 1 { 0 } else { 1 };
                    let n = size_at(self.d, at + head)?.checked_mul(f.size)?;
                    at = at.checked_add(head + 4 + n)?;
                    continue;
                }
                4 | 5 => {
                    let (r, end) = self.record(at + (f.kind - 4), depth + 1)?;
                    at = end;
                    Node::One(r)
                }
                6 | 7 => {
                    let n = size_at(self.d, at + 1)?;
                    at += 18;
                    let mut l = vec![];
                    for _ in 0..n {
                        let (r, end) = self.record(at, depth + 1)?;
                        at = end;
                        l.push(r);
                    }
                    Node::List(l)
                }
                _ => return None,
            };
            if at > self.d.len() {
                return None;
            }
            out.insert(f.name.clone(), node);
        }
        Some((out, at))
    }

    fn record(&self, at: usize, depth: usize) -> Option<(Record, usize)> {
        let mask = size16_at(self.d, at)?;
        let head = at + 2 + mask;
        let start = head + 15;
        // The record keeps its own address and, at the end, its length.
        if depth > 32 || size_at(self.d, start - 4)? != start {
            return None;
        }
        let (r, end) = self.fields(size16_at(self.d, head)?, at + 2, start + 4, depth)?;
        (size_at(self.d, end)? == end - start).then_some((r, end + 4))
    }
}

/// Where a number of `size` bytes is.
fn place(r: &Record, name: &str, size: usize) -> Option<usize> {
    match r.get(name)? {
        Node::At(at, n) if *n == size => Some(*at),
        _ => None,
    }
}

fn list<'r>(r: &'r Record, name: &str) -> &'r [Record] {
    match r.get(name) {
        Some(Node::List(l)) => l,
        _ => &[],
    }
}

struct Item {
    name: &'static str,
    /// How many go in one slot.
    stack: u64,
    /// The highest refinement, 0 for things that have none.
    refine: i64,
}

fn item(id: u32) -> Option<&'static Item> {
    static ITEMS: LazyLock<HashMap<u32, Item>> = LazyLock::new(|| {
        let row = |l: &'static str| {
            let mut c = l.split('\t');
            Some((c.next()?.parse().ok()?, Item { name: c.next()?, stack: c.next()?.parse().ok()?, refine: c.next()?.parse().ok()? }))
        };
        crate::packed_text!("fmt/data/crimson_desert.tsv").lines().filter_map(row).collect()
    });
    ITEMS.get(&id)
}

/// Things kept as one number with no slot of their own (coins, camp supplies).
const UNCOUNTED: u64 = 999_999_999;
/// Slots the inventory starts with, and the most it can grow to; what storage holds.
const INVENTORY: (u64, u64) = (50, 240);
const STORAGE: u64 = 1000;

/// The slots of one bag, shared by what is in it.
#[derive(Debug)]
struct Bag {
    slots: u64,
    /// Slots taken by things whose number can't be changed here.
    fixed: u64,
    /// Pointer, amount now and stack size of the rest.
    items: Vec<(String, u64)>,
}

#[derive(Debug)]
struct Room(Vec<Bag>);

impl Rules for Room {
    fn derived(&self, _ptr: &str, _view: &Value) -> Vec<(String, Value)> {
        vec![]
    }

    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let Some((bag, stack)) = self.0.iter().find_map(|b| Some((b, b.items.iter().find(|i| i.0 == ptr)?.1))) else { return Ok(()) };
        let amount = |p: &str| view.pointer(p).and_then(Value::as_u64).unwrap_or(0);
        let others: u64 = bag.items.iter().filter(|i| i.0 != ptr).map(|(p, s)| amount(p).div_ceil(*s)).fold(bag.fixed, u64::saturating_add);
        // One that is over already may go down.
        let most = (bag.slots.saturating_sub(others).max(1) * stack).max(amount(ptr));
        match v.as_u64() {
            Some(n) if n > most => Err(format!("this must be a number from 1 to {most}")),
            _ => Ok(()),
        }
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let body = open(d)?;
    let r = Body::read(&body)?;
    let u64_at = |at: usize| body.get(at..at + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()));
    let u32_of = |rec: &Record, n: &str| place(rec, n, 4).and_then(|at| size_at(&body, at)).unwrap_or(0) as u32;
    let mut b = Builder::new(&body);

    let equipment = r.block("EquipmentSaveData")?;
    let record = |rec: &Record| Some((u64_at(place(rec, "_itemNo", 8)?), u32_of(rec, "_itemKey"), place(rec, "_enchantLevel", 2)?));
    // A thing set for quick use has a second record under the same item number, and so can one
    // in the mercenary data.
    let mut copies: Vec<(u64, u32, usize)> = list(&equipment, "_useItemSaveList")
        .iter()
        .filter_map(|slot| match slot.get("_reserveItem") {
            Some(Node::One(rec)) => record(rec),
            _ => None,
        })
        .collect();
    if let Some(clan) = r.block("MercenaryClanSaveData") {
        copies.extend(list(&clan, "_mercenaryDataList").iter().flat_map(|m| list(m, "_inventoryItemList")).filter_map(record));
    }

    let mut gear = Map::new();
    let mut refine = |b: &mut Builder, rec: &Record| {
        let Some(it) = item(u32_of(rec, "_itemKey")).filter(|i| i.refine > 0) else { return };
        let Some(at) = place(rec, "_enchantLevel", 2).filter(|at| size16_at(&body, *at).is_some_and(|n| n as i64 <= it.refine)) else { return };
        let row = insert_unique(&mut gear, it.name, Value::Null);
        b.ranged(&["Gear", &row, "Refinement"], at, Kind::U16, 0, it.refine);
        let Some(no) = place(rec, "_itemNo", 8).map(u64_at) else { return };
        for &(n, key, copy) in &copies {
            if (n, key) == (no, u32_of(rec, "_itemKey")) && size16_at(&body, copy) == size16_at(&body, at) {
                b.mirror(&["Gear", &row, "Refinement"], copy);
            }
        }
    };
    for slot in list(&equipment, "_list") {
        if let Some(Node::One(rec)) = slot.get("_item") {
            refine(&mut b, rec);
        }
    }

    let mut bags = vec![];
    for bag in list(&r.block("InventorySaveData")?, "_inventorylist") {
        let grown = place(bag, "_varyExpandSlotCount", 2).and_then(|at| size16_at(&body, at)).unwrap_or(0) as u64;
        let (group, slots) = match place(bag, "_inventoryKey", 2).and_then(|at| size16_at(&body, at)) {
            Some(1) => ("Resources", 0),
            Some(2) => ("Inventory", (INVENTORY.0 + grown).min(INVENTORY.1)),
            Some(8) => ("Storage", STORAGE),
            _ => continue,
        };
        let mut room = Bag { slots, fixed: 0, items: vec![] };
        let mut seen = Map::new();
        for rec in list(bag, "_itemList") {
            refine(&mut b, rec);
            let known = item(u32_of(rec, "_itemKey")).filter(|i| i.stack > 1);
            let (Some(it), Some(at)) = (known, place(rec, "_stackCount", 8)) else {
                room.fixed += 1;
                continue;
            };
            let row = insert_unique(&mut seen, it.name, Value::Null);
            let own_slots = slots > 0 && it.stack < 100_000;
            let most = if own_slots { (slots * it.stack).max(u64_at(at)) } else { UNCOUNTED };
            b.ranged(&[group, &row], at, Kind::U64, 1, most as i64);
            if own_slots {
                room.items.push((format!("/{group}/{}", esc(&row)), it.stack));
            } else {
                room.fixed += 1;
            }
        }
        bags.push(room);
    }
    if b.is_empty() {
        return None;
    }
    b.inside(d, put);
    let mut doc = b.finish(KIND, Checksum::None).with_note(tx("Close the game and turn off Steam cloud saves first. The save's encryption is handled."));
    doc.rule(Arc::new(Room(bags)));
    Some(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Builds a body by the same rules as `Body` reads it.
    #[derive(Default)]
    struct Writer(Vec<u8>);

    enum V {
        N(u64),
        No,
        One(usize, Vec<V>),
        List(Vec<(usize, Vec<V>)>),
    }

    const TYPES: [(&str, &[(&str, u16, u16)]); 9] = [
        ("EquipmentSaveData", &[("_list", 6, 0), ("_useItemSaveList", 6, 0)]),
        ("EquipSlotElementSaveData", &[("_item", 4, 0)]),
        ("ItemSaveData", &[("_itemKey", 0, 4), ("_stackCount", 0, 8), ("_usedTagList", 3, 4), ("_enchantLevel", 0, 2), ("_itemNo", 0, 8)]),
        ("InventorySaveData", &[("_inventorylist", 6, 0)]),
        ("InventoryElementSaveData", &[("_inventoryKey", 0, 2), ("_varyExpandSlotCount", 0, 2), ("_itemList", 6, 0)]),
        ("GameEventSaveData", &[]),
        ("UseItemSaveData", &[("_reserveItem", 4, 0)]),
        ("MercenaryClanSaveData", &[("_mercenaryDataList", 6, 0)]),
        ("MercenaryDataSaveData", &[("_inventoryItemList", 6, 0)]),
    ];

    impl Writer {
        fn text(&mut self, s: &str) {
            self.0.extend((s.len() as u32).to_le_bytes());
            self.0.extend(s.as_bytes());
        }
        fn mask(&mut self, vals: &[V]) {
            self.0.extend([1, 0, vals.iter().enumerate().fold(0, |m, (i, v)| m | u8::from(!matches!(v, V::No)) << i)]);
        }
        fn fields(&mut self, t: usize, vals: &[V]) {
            for ((_, kind, size), v) in TYPES[t].1.iter().zip(vals) {
                match v {
                    V::N(n) => self.0.extend(&n.to_le_bytes()[..*size as usize]),
                    V::No if *kind == 3 || *kind == 6 => self.0.push(1),
                    V::No => {}
                    V::One(t, f) => self.record(*t, f),
                    V::List(l) => {
                        self.0.push(0);
                        self.0.extend((l.len() as u32).to_le_bytes());
                        self.0.extend([0; 13]);
                        for (t, f) in l {
                            self.record(*t, f);
                        }
                    }
                }
            }
        }
        fn record(&mut self, t: usize, vals: &[V]) {
            self.mask(vals);
            self.0.extend([t as u8, 0, 0]);
            self.0.extend([0xFF; 8]);
            let start = self.0.len() + 4;
            self.0.extend((start as u32).to_le_bytes());
            self.0.extend([0; 4]);
            self.fields(t, vals);
            self.0.extend(((self.0.len() - start) as u32).to_le_bytes());
        }
    }

    fn sample() -> Vec<u8> {
        let thing = |id: u64, n: u64, level: Option<u64>| (2, vec![V::N(id), V::N(n), V::No, level.map_or(V::No, V::N), V::N(id)]);
        let worn = V::List(vec![(1, vec![{
            let (t, f) = thing(200_917, 1, Some(7));
            V::One(t, f)
        }])]);
        let reserve = V::List(vec![(6, vec![{
            let (t, f) = thing(200_917, 1, Some(7));
            V::One(t, f)
        }])]);
        let bag = |key: u64, items| (4, vec![V::N(key), V::N(1), V::List(items)]);
        let bags = V::List(vec![
            bag(1, vec![thing(11, 180, None)]),
            bag(2, vec![thing(1, 64_818, None), thing(720_001, 9, None), thing(200_901, 1, Some(3)), thing(50_001, 16, None)]),
            bag(5, vec![thing(720_001, 1, None)]),
        ]);
        let held = V::List(vec![thing(200_917, 1, Some(7))]);
        let clan = V::List(vec![(8, vec![held])]);
        let mut w = Writer(vec![0xFF, 0xFF, 4, 0]);
        w.0.resize(18, 0);
        w.0.extend((TYPES.len() as u16).to_le_bytes());
        for (name, fields) in TYPES {
            w.text(name);
            w.0.extend((fields.len() as u16).to_le_bytes());
            for (n, kind, size) in fields {
                w.text(n);
                w.text("type");
                w.0.extend(kind.to_le_bytes());
                w.0.extend(size.to_le_bytes());
                w.0.extend([0; 4]);
            }
        }
        let table = w.0.len();
        w.0.resize(table + 12 + 60, 0);
        for (i, (t, v)) in [(0u8, vec![worn, reserve]), (3, vec![bags]), (7, vec![clan])].into_iter().enumerate() {
            let at = w.0.len() as u32;
            w.mask(&v);
            w.0.extend([0; 4]);
            w.fields(t.into(), &v);
            let row = table + 12 + 20 * i;
            w.0[row] = t;
            w.0[row + 12..row + 16].copy_from_slice(&at.to_le_bytes());
        }
        let len = w.0.len() as u32;
        w.0[table + 4] = 3;
        w.0[table + 8..table + 12].copy_from_slice(&len.to_le_bytes());
        let mut head = vec![0u8; HEADER];
        head[..8].copy_from_slice(b"SAVE\x02\0\x80\0");
        head[NONCE..NONCE + 16].copy_from_slice(&[0x5A; 16]);
        put(&head, &w.0)
    }

    #[test]
    fn items_and_gear() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert!(doc.to_bytes().unwrap() == d);
        assert_eq!(doc.view["Resources"], json!({"Camp Funds": 180}));
        assert_eq!(doc.view["Inventory"], json!({"Copper": 64_818, "Iron Ore": 9, "Arrow": 16}));
        assert_eq!(doc.view["Gear"].as_object().unwrap().values().map(|g| g["Refinement"].clone()).collect::<Vec<_>>(), [json!(7), json!(3)]);
        let worn = format!("/Gear/{}/Refinement", item(200_917).unwrap().name);
        doc.set(&worn, 10.into()).unwrap();
        assert!(doc.set(&worn, 11.into()).is_err());
        doc.set("/Resources/Camp Funds", 999_999_999.into()).unwrap();
        // 51 slots: coins and the weapon take two, the ore one.
        assert!(doc.set("/Inventory/Arrow", 4_801.into()).is_err());
        doc.set("/Inventory/Arrow", 4_800.into()).unwrap();
        assert!(doc.set("/Inventory/Iron Ore", 101.into()).is_err());
        doc.set("/Inventory/Iron Ore", 100.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let (a, b) = (open(&d).unwrap(), open(&out).unwrap());
        assert_eq!(a.len(), b.len());
        // The worn weapon's refinement is written to its quick-use and mercenary records too.
        assert_eq!(a.iter().zip(&b).filter(|(a, b)| a != b).count(), 3 + 4 + 2 + 1);
    }

    #[test]
    fn a_changed_file_is_refused() {
        let mut d = sample();
        *d.last_mut().unwrap() ^= 1;
        assert!(parse(&d).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.save", &sample(), 30);
    }
}
