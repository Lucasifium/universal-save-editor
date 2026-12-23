//! Enshrouded character saves (`character1.ksd` and so on): the level, what is worn and what is
//! in the bags.
//!
//! The file is a list of named blocks with a table at the end. Each block has a 14-byte header
//! and a zstd-packed body; the table holds the low half of each block's XXH3 hash. Only the
//! `player_character` block is changed, the others are copied as they are.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use serde_json::Value;
use std::io::Read;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Enshrouded character";
pub const EMPTY: &str = "Empty";
/// The highest level a character can reach.
pub const TOP_LEVEL: i64 = 50;
const HEAD: usize = 48;
const BLOCK_HEAD: usize = 14;
/// Far more than any character block unpacks to.
const LIMIT: u64 = 16 << 20;
const LEVEL_AT: usize = 58;
/// Far more blocks, bytes in a name and skills than the game writes.
const MOST_BLOCKS: usize = 64;
const MOST_NAME: usize = 64;
const MOST_SKILLS: usize = 2000;

struct Item {
    id: u32,
    /// `m` crafting material, `a` something else that stacks and keeps nothing but its number,
    /// `x` anything else.
    sort: u8,
    stack: i64,
    name: &'static str,
}

fn items() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let row = |l: &'static str| {
            let mut f = l.split('\t');
            Some(Item { id: f.next()?.parse().ok()?, sort: *f.next()?.as_bytes().first()?, stack: f.next()?.parse().ok()?, name: f.next()? })
        };
        let mut all: Vec<Item> = crate::packed_text!("fmt/data/enshrouded_items.tsv").lines().filter_map(row).collect();
        all.sort_by_key(|i| i.id);
        all
    })
}

fn item(id: u32) -> Option<&'static Item> {
    items().binary_search_by_key(&id, |i| i.id).ok().map(|n| &items()[n])
}

/// The names that can be put in a free slot, "Empty" in front.
fn new_names() -> Arc<Vec<String>> {
    static NAMES: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    let list = || {
        let mut all: Vec<&str> = items().iter().filter(|i| i.sort != b'x').map(|i| i.name).collect();
        all.sort_unstable_by_key(|n| n.to_lowercase());
        Arc::new(std::iter::once(EMPTY).chain(all).map(String::from).collect())
    };
    NAMES.get_or_init(list).clone()
}

fn skill(id: u32) -> Option<&'static str> {
    crate::packed_text!("fmt/data/enshrouded_skills.tsv").lines().find_map(|l| {
        let (n, name) = l.split_once('\t')?;
        (n.parse() == Ok(id)).then_some(name)
    })
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn put(d: &mut [u8], at: usize, n: usize) {
    d[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
}

struct Block<'a> {
    name: &'a str,
    raw: &'a [u8],
}

/// The blocks in file order, when they lie one after another as the game writes them.
fn blocks(d: &[u8]) -> Option<Vec<Block<'_>>> {
    if !d.starts_with(b"SV2C") || u32_at(d, 8)? as usize != d.len() {
        return None;
    }
    let table = u32_at(d, 40)? as usize + 40;
    let n = u32_at(d, 44)? as usize;
    if n > MOST_BLOCKS {
        return None;
    }
    let part = |at: usize, len: usize| d.get(at..at.checked_add(len)?);
    part(table, n.checked_mul(20)?)?;
    let (mut out, mut next) = (vec![], HEAD);
    for i in 0..n {
        let e = table + 20 * i;
        let len = Some(u32_at(d, e + 4)? as usize).filter(|n| *n <= MOST_NAME)?;
        let name = std::str::from_utf8(part(e.checked_add(u32_at(d, e)? as usize)?, len)?).ok()?;
        let at = u32_at(d, e + 8)? as usize;
        let raw = part(at, u32_at(d, e + 12)? as usize)?;
        if at != next || raw.len() < BLOCK_HEAD || !raw.starts_with(b"S2BH") {
            return None;
        }
        next += raw.len();
        out.push(Block { name, raw });
    }
    (next <= table && table - next < 16).then_some(out)
}

/// The file with these blocks, laid out as the game does.
fn pack(d: &[u8], blocks: &[Block]) -> Vec<u8> {
    let mut out = d[..HEAD].to_vec();
    let mut spans = vec![];
    for b in blocks {
        spans.push(out.len());
        out.extend_from_slice(b.raw);
    }
    out.resize(out.len().next_multiple_of(16), 0);
    let table = out.len();
    let mut name_at = table + 20 * blocks.len();
    out.resize(name_at, 0);
    for (i, (b, at)) in blocks.iter().zip(spans).enumerate() {
        let e = table + 20 * i;
        let hash = twox_hash::XxHash3_64::oneshot(b.raw) as u32;
        for (k, n) in [name_at - e, b.name.len(), at, b.raw.len(), hash as usize].into_iter().enumerate() {
            put(&mut out, e + 4 * k, n);
        }
        out.extend_from_slice(b.name.as_bytes());
        name_at += b.name.len();
    }
    let len = out.len();
    put(&mut out, 8, len);
    put(&mut out, 40, table - 40);
    put(&mut out, 44, blocks.len());
    out
}

fn body(raw: &[u8]) -> Option<Vec<u8>> {
    let b = &raw[BLOCK_HEAD..];
    match raw[9] {
        0 => Some(b.to_vec()),
        1 => {
            let mut out = vec![];
            zstd::Decoder::new(b).ok()?.take(LIMIT + 1).read_to_end(&mut out).ok()?;
            (out.len() as u64 <= LIMIT).then_some(out)
        }
        _ => None,
    }
}

fn repack(d: &[u8], new: &[u8]) -> Vec<u8> {
    let rebuilt = || {
        let mut all = blocks(d)?;
        let b = all.iter_mut().find(|b| b.name == "player_character")?;
        let mut raw = b.raw[..BLOCK_HEAD].to_vec();
        match b.raw[9] {
            0 => raw.extend_from_slice(new),
            // Newer versions of the game leave the unpacked size out of the frame.
            _ if b.raw.get(BLOCK_HEAD + 4)? & 0xE0 != 0 => raw.extend(zstd::bulk::compress(new, 3).ok()?),
            _ => raw.extend(zstd::encode_all(new, 3).ok()?),
        }
        b.raw = &raw;
        Some(pack(d, &all))
    };
    rebuilt().unwrap_or_default()
}

/// One item: where it starts and where its optional parts sit.
struct Entry {
    span: Range<usize>,
    slot: u8,
    id: u32,
    count: u16,
    level: Option<usize>,
    /// Durability now, then at most.
    wear: Option<usize>,
    /// Water now, then at most.
    water: Option<usize>,
    /// Upgrades possible, then made.
    upgrades: Option<usize>,
}

fn entry(d: &[u8], at: usize) -> Option<Entry> {
    let flags = *d.get(at + 7)?;
    if flags & !0x3F != 0 {
        return None;
    }
    let mut end = at + 8;
    let mut part = |bit: u8, size: usize| {
        (flags & bit != 0).then(|| {
            end += size;
            end - size
        })
    };
    let (level, wear, water) = (part(1, 1), part(2, 8), part(4, 8));
    part(8, 4);
    let upgrades = part(0x10, 2);
    part(0x20, 5);
    (end <= d.len()).then_some(Entry { span: at..end, slot: d[at], id: u32_at(d, at + 1)?, count: u16_at(d, at + 5)?, level, wear, water, upgrades })
}

fn entries(d: &[u8], at: &mut usize, n: usize) -> Option<Vec<Entry>> {
    let mut out = vec![];
    for _ in 0..n {
        let e = entry(d, *at)?;
        *at = e.span.end;
        out.push(e);
    }
    Some(out)
}

struct Bags {
    /// Where the number of items in the main bag sits.
    count_at: usize,
    main: Vec<Entry>,
    /// Where the main bag's items end.
    main_end: usize,
    extra: Vec<Entry>,
}

struct Character {
    skills: Vec<u32>,
    worn: Vec<Entry>,
    /// Missing on a character that was made but never played.
    bags: Option<Bags>,
}

fn character(d: &[u8]) -> Option<Character> {
    let mut at = LEVEL_AT + 8;
    let n = Some(u32_at(d, at)? as usize).filter(|n| *n <= MOST_SKILLS)?;
    at += 4;
    let end = at.checked_add(n.checked_mul(5)?)?;
    let skills = d.get(at..end)?.chunks_exact(5).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).collect();
    at = end;
    let effects = u32_at(d, at)?;
    at += 4;
    for _ in 0..effects {
        let kinds = u16_at(d, at + 20)?;
        if kinds & !0x1F != 0 {
            return None;
        }
        at += 22 + [1, 4, 4, 1, 8].iter().enumerate().filter(|(bit, _)| kinds >> bit & 1 == 1).map(|(_, size)| size).sum::<usize>();
    }
    let mask = u32_at(d, at)?;
    at += 4;
    let worn = entries(d, &mut at, (mask & 0xFFFF).count_ones() as usize)?;
    if d.get(at..)?.iter().all(|b| *b == 0) {
        return Some(Character { skills, worn, bags: None });
    }
    at += 2 * (mask >> 16).count_ones() as usize;
    let &[5, main, _, extra] = d.get(at..at + 4)? else { return None };
    let count_at = at + 1;
    at += 4;
    let main = entries(d, &mut at, main.into())?;
    let main_end = at;
    let extra = entries(d, &mut at, extra.into())?;
    let in_order = |l: &[Entry], slots: u8| l.windows(2).all(|w| w[0].slot < w[1].slot) && l.last().is_none_or(|e| e.slot < slots);
    let whole = d.get(at..)?.starts_with(&[2, 0, 3, 0]) && in_order(&main, SLOTS) && in_order(&extra, 64);
    whole.then_some(Character { skills, worn, bags: Some(Bags { count_at, main, main_end, extra }) })
}

/// Slots of the main bag. 16 to 31 are the two action bars.
const SLOTS: u8 = 40;

fn on_bar(slot: u8) -> bool {
    (16..32).contains(&slot)
}

/// The slots of the main bag, action bars left out, that hold nothing.
fn free(main: &[Entry]) -> Vec<u8> {
    (0..SLOTS).filter(|s| !on_bar(*s) && !main.iter().any(|e| e.slot == *s && e.count > 0)).collect()
}

/// The packed block that holds the character, and its version.
fn player(d: &[u8]) -> Option<(&[u8], u32)> {
    let raw = blocks(d)?.iter().find(|b| b.name == "player_character")?.raw;
    Some((raw, u32_at(raw, 10)?))
}

pub fn looks(d: &[u8]) -> bool {
    player(d).is_some()
}

fn name_of(d: &[u8]) -> Option<String> {
    let b = body(blocks(d)?.iter().find(|b| b.name == "character_data")?.raw)?;
    let len = u32_at(&b, 5)? as usize;
    Some(std::str::from_utf8(b.get(9..9usize.checked_add(len)?)?).ok()?.to_string())
}

fn show(b: &mut Builder, group: &str, n: usize, e: &Entry, place: Option<&str>) {
    let row = n.to_string();
    let known = item(e.id);
    b.info(&[group, &row, "Item"], known.map_or("Unknown item", |i| i.name));
    if let Some(place) = place {
        b.info(&[group, &row, "Place"], place);
    }
    let d = b.d;
    if let Some(i) = known.filter(|i| i.stack > 1) {
        b.ranged(&[group, &row, "Amount"], e.span.start + 5, Kind::U16, 1, i.stack.max(e.count.into()));
        b.info(&[group, &row, "Stack"], i.stack);
        if i.sort == b'm' {
            b.info(&[group, &row, "Material"], true);
        }
    } else if e.count > 1 {
        b.info(&[group, &row, "Amount"], e.count);
    }
    match (e.level.map(|at| i64::from(d[at])), e.upgrades.map(|at| (i64::from(d[at]), i64::from(d[at + 1])))) {
        // Each upgrade adds a level.
        (Some(level), Some((most, made))) if made <= most && made <= level && level - made + most <= 255 => {
            b.info(&[group, &row, "Base level"], level - made);
            if most > 0 {
                let path = [group, &row, "Upgrades"];
                b.ranged(&path, e.upgrades.unwrap_or(0) + 1, Kind::U8, 0, most);
                b.mirror_less(&path, e.level.unwrap_or(0), made - level);
                b.info(&[group, &row, "Most upgrades"], most);
            }
        }
        (Some(level), _) => b.info(&[group, &row, "Base level"], level),
        _ => {}
    }
    for (at, name, most) in [(e.wear, "Durability", "Full durability"), (e.water, "Water", "Full water")] {
        let Some(at) = at else { continue };
        let (now, full) = (u32_at(d, at).unwrap_or(0), u32_at(d, at + 4).unwrap_or(0));
        if now <= full && (1..=1_000_000).contains(&full) {
            b.ranged(&[group, &row, name], at, Kind::U32, 0, full.into());
            b.info(&[group, &row, most], full);
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (raw, version) = player(d).ok_or("not an Enshrouded character")?;
    let inner = body(raw).ok_or("the character can't be unpacked")?;
    let c = character(&inner).filter(|_| matches!(version, 5 | 6)).ok_or("this version of the character isn't known")?;
    let mut b = Builder::new(&inner);
    b.info(&["Character", "Name"], name_of(d).unwrap_or_default());
    let level = i64::from(u32_at(&inner, LEVEL_AT).unwrap_or(0));
    b.ranged(&["Character", "Level"], LEVEL_AT, Kind::U32, 1, TOP_LEVEL.max(level));
    b.info(&["Character", "Experience"], u32_at(&inner, LEVEL_AT + 4).unwrap_or(0));
    // The same skill can sit on several nodes of the tree.
    let skills: std::collections::BTreeSet<&str> = c.skills.iter().filter_map(|id| skill(*id)).collect();
    for (n, name) in skills.into_iter().enumerate() {
        b.info(&["Skills", &(n + 1).to_string()], name);
    }
    for (n, e) in c.worn.iter().filter(|e| e.count > 0).enumerate() {
        show(&mut b, "Equipment", n + 1, e, None);
    }
    if let Some(bags) = &c.bags {
        let main = bags.main.iter().map(|e| (e, if on_bar(e.slot) { "Action bar" } else { "Bag" }));
        let all = main.chain(bags.extra.iter().map(|e| (e, "Backpack"))).filter(|(e, _)| e.count > 0);
        for (n, (e, place)) in all.enumerate() {
            show(&mut b, "Inventory", n + 1, e, Some(place));
        }
        let names = new_names();
        for slot in free(&bags.main) {
            b.option_list(&["New items", &slot.to_string()], names.clone(), 0, format!("{slot}"));
        }
        b.info(&["Bag"], true);
    }
    b.info(&["Version"], version);
    b.inside(d, repack);
    b.agree_by(agrees);
    Ok(b.finish_with(KIND, Checksum::None, Some(add)))
}

/// Puts a full stack of each chosen item in its slot.
fn add(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    const GONE: &str = "The character changed while saving.";
    for (slot, name) in chosen.iter().filter(|(_, n)| n != EMPTY) {
        let slot: u8 = slot.parse().map_err(|_| GONE)?;
        let i = items().iter().find(|i| i.sort != b'x' && i.name == name).ok_or("Pick an item from the list.")?;
        let bags = character(out).and_then(|c| c.bags).ok_or(GONE)?;
        // The game leaves an entry with a count of 0 behind in some empty slots.
        let old = bags.main.iter().find(|e| e.slot == slot);
        if old.is_some_and(|e| e.count > 0) {
            return Err(GONE.into());
        }
        let at = old.map_or_else(|| bags.main.iter().find(|e| e.slot > slot).map_or(bags.main_end, |e| e.span.start), |e| e.span.start);
        let end = old.map_or(at, |e| e.span.end);
        let mut new = vec![slot];
        new.extend(i.id.to_le_bytes());
        new.extend((i.stack as u16).to_le_bytes());
        new.push(0);
        if old.is_none() {
            out[bags.count_at] += 1;
        }
        out.splice(at..end, new);
    }
    Ok(())
}

/// Does the file read back hold what was edited? Added items show up in the bag.
fn agrees(now: &Value, back: &Value) -> bool {
    let rows = |v: &Value| -> Vec<String> {
        let held = v["Inventory"].as_object().into_iter().flatten().map(|(_, i)| i.to_string());
        let stack = |name: &str| items().iter().find(|i| i.sort != b'x' && i.name == name);
        let new = v["New items"].as_object().into_iter().flatten().filter_map(|(_, i)| stack(i.as_str()?)).map(|i| {
            let mut row = serde_json::json!({ "Item": i.name, "Place": "Bag", "Amount": i.stack, "Stack": i.stack });
            if i.sort == b'm' {
                row["Material"] = true.into();
            }
            row.to_string()
        });
        let mut all: Vec<String> = held.chain(new).collect();
        all.sort();
        all
    };
    ["Character", "Skills", "Equipment"].iter().all(|k| now[k] == back[k]) && rows(now) == rows(back)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    fn id(name: &str) -> u32 {
        items().iter().find(|i| i.name == name).unwrap_or_else(|| panic!("{name}")).id
    }

    fn one(slot: u8, name: &str, count: u16, flags: u8, rest: &[u8]) -> Vec<u8> {
        [&[slot][..], &id(name).to_le_bytes(), &count.to_le_bytes(), &[flags], rest].concat()
    }

    fn block(kind: u8, version: u32, body: &[u8]) -> Vec<u8> {
        let mut raw = b"S2BH\x02\0\0\0".to_vec();
        raw.extend([kind, 1]);
        raw.extend(version.to_le_bytes());
        raw.extend(zstd::encode_all(body, 3).unwrap());
        raw
    }

    fn sample_at(version: u32) -> Vec<u8> {
        let mut c = vec![0u8; LEVEL_AT];
        for n in [12u32, 340, 2] {
            c.extend(n.to_le_bytes());
        }
        for (name, rank) in [("Endurance", 1u8), ("Runner", 1)] {
            let id = crate::packed_text!("fmt/data/enshrouded_skills.tsv").lines().find_map(|l| l.strip_suffix(name)?.strip_suffix('\t')).unwrap();
            c.extend(id.parse::<u32>().unwrap().to_le_bytes());
            c.push(rank);
        }
        // One effect with a time left.
        c.extend(1u32.to_le_bytes());
        c.extend([7; 20]);
        c.extend([4, 0, 1, 2, 3, 4]);
        c.extend(0x1_0003u32.to_le_bytes());
        let wear = [&[21u8][..], &90u32.to_le_bytes(), &200u32.to_le_bytes(), &[3, 1]].concat();
        c.extend(one(0, "Mountain's Shadow Helmet", 1, 0x11, &[30, 3, 0]));
        c.extend(one(1, "Mountain's Shadow Boots", 1, 0x13, &wear));
        c.extend([0, 0, 5, 5, 4, 1]);
        for e in [one(0, "Stone", 120, 0, &[]), one(2, "Wood Logs", 40, 0, &[]), one(3, "Stone", 0, 0, &[]), one(16, "Health Potion", 5, 0, &[]), one(33, "Bronze Key", 1, 0, &[])] {
            c.extend(e);
        }
        c.extend(one(0, "Copper Ore", 9, 0, &[]));
        c.extend([2, 0, 3, 0]);
        c.extend(vec![0; if version == 6 { 26 } else { 18 }]);
        let mut data = vec![0u8; 5];
        data.extend(6u32.to_le_bytes());
        data.extend(b"Player");
        data.extend([0; 20]);
        let (data, c, fog) = (block(10, 4, &data), block(9, version, &c), block(16, 1, &[0; 64]));
        let mut head = b"SV2C\x02\0\x30\0".to_vec();
        head.resize(HEAD, 0);
        let all = [("character_data", &data), ("player_character", &c), ("fogofwar", &fog)];
        pack(&head, &all.map(|(name, raw)| Block { name, raw }))
    }

    /// A made-up character with two worn pieces, a few stacks and an empty slot left behind.
    pub fn sample() -> Vec<u8> {
        sample_at(6)
    }

    fn edited(d: &[u8], edits: &[(&str, Value)]) -> Vec<u8> {
        let mut t = parse(d).unwrap();
        for (p, v) in edits {
            t.set(p, v.clone()).unwrap_or_else(|e| panic!("{p}: {e}"));
        }
        t.to_bytes().unwrap()
    }

    #[test]
    fn edits_and_adds_items() {
        for version in [5, 6] {
            let d = sample_at(version);
            assert!(looks(&d));
            let t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!(t.view["Character"], json!({ "Name": "Player", "Level": 12, "Experience": 340 }));
            assert_eq!(t.view["Equipment"]["2"], json!({ "Item": "Mountain's Shadow Boots", "Base level": 20, "Upgrades": 1, "Most upgrades": 3, "Durability": 90, "Full durability": 200 }));
            assert_eq!(t.view["New items"].as_object().unwrap().len(), 21);
            let edits = [
                ("/Character/Level", json!(50)),
                ("/Equipment/2/Upgrades", json!(3)),
                ("/Equipment/2/Durability", json!(200)),
                ("/Inventory/1/Amount", json!(1000)),
                ("/New items/1", json!("Iron Bars")),
                ("/New items/3", json!("Bandage")),
                ("/New items/39", json!("Fire Bolt I")),
            ];
            let out = edited(&d, &edits);
            let t = parse(&out).unwrap();
            assert_eq!(t.view["Character"]["Level"], 50);
            assert_eq!(t.view["Equipment"]["2"]["Base level"], 20);
            assert_eq!(t.view["Equipment"]["2"]["Upgrades"], 3);
            assert_eq!(t.view["Inventory"]["1"]["Amount"], 1000);
            assert_eq!(t.view["Inventory"]["2"], json!({ "Item": "Iron Bars", "Place": "Bag", "Amount": 250, "Stack": 250, "Material": true }));
            assert_eq!(t.view["Inventory"]["4"]["Item"], "Bandage");
            assert_eq!(t.view["New items"].as_object().unwrap().len(), 18);
            // The other blocks are copied as they are.
            let (a, b) = (blocks(&d).unwrap(), blocks(&out).unwrap());
            assert!(a[0].raw == b[0].raw && a[2].raw == b[2].raw);
        }
    }

    #[test]
    fn values_past_a_limit_are_refused() {
        let mut t = parse(&sample()).unwrap();
        for (p, v) in [("/Character/Level", 51), ("/Equipment/1/Upgrades", 4), ("/Equipment/2/Durability", 201), ("/Inventory/1/Amount", 1001), ("/Inventory/1/Amount", 0)] {
            assert!(t.set(p, json!(v)).is_err(), "{p}");
        }
        assert!(t.set("/New items/1", json!("Bronze Key")).is_err());
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for n in 0..d.len() {
            looks(&d[..n]);
            let mut b = d.clone();
            b[n] ^= 0xFF;
            if looks(&b) {
                let _ = parse(&b).map(|t| t.to_bytes());
            }
        }
        let c = body(player(&d).unwrap().0).unwrap();
        for n in 0..c.len() {
            for v in [0, 1, 0x7F, 0xFF] {
                let mut b = c.clone();
                b[n] = v;
                let _ = character(&b);
                let _ = character(&b[..n]);
            }
        }
    }

    /// Edits `ENSHROUDED_SAVE` and writes the result to `ENSHROUDED_OUT`.
    #[test]
    #[ignore = "needs a save"]
    fn real_character() {
        let d = std::fs::read(std::env::var("ENSHROUDED_SAVE").expect("ENSHROUDED_SAVE")).unwrap();
        assert_eq!(pack(&d, &blocks(&d).unwrap()), d, "laid out as the game does");
        let t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        println!("{}", serde_json::to_string(&t.view).unwrap());
        let mut edits = vec![("/Character/Level", json!(49)), ("/Inventory/1/Amount", json!(7))];
        let slots: Vec<String> = t.view["New items"].as_object().unwrap().keys().take(2).map(|k| format!("/New items/{k}")).collect();
        edits.extend(slots.iter().zip(["Iron Bars", "Bandage"]).map(|(p, n)| (p.as_str(), json!(n))));
        if t.view["Equipment"]["1"].get("Upgrades").is_some() {
            edits.push(("/Equipment/1/Upgrades", json!(2)));
        }
        std::fs::write(std::env::var("ENSHROUDED_OUT").expect("ENSHROUDED_OUT"), edited(&d, &edits)).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
