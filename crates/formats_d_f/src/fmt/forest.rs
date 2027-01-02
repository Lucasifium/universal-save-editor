//! The Forest saves (`__RESUME__`): Base64 text holding a UnitySerializer stream whose data
//! string is `NOCOMPRESSION` plus a second Base64 layer. Inside, the player's inventory is a run
//! of records `01 id, 02 amount, 03 max amount, 04 bonus` (each a tag, `ff ff` and a 32-bit
//! number). Amounts are edited in place. An added item is a new record at the end of that list,
//! and every length and count that covers it is raised with it.
//! Item ids and names come from the community wiki's console-command table.

use super::bytes::i32_at;
use super::fields::{Builder, Checksum, Kind};
use super::forest_items::NAMES;
use crate::tree::TreeDoc;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "The Forest save";
const NOCOMP: &[u8] = b"NOCOMPRESSION";
const HEAD: &[u8] = &[0xFF, 0xFF, 0x4F, 0x04, 0x01, 0x00, 0xFF, 0xFF];

#[derive(Clone, Debug)]
struct Layout {
    /// Outer stream (decoded) before the inner Base64 string, and after it.
    pre: Vec<u8>,
    post: Vec<u8>,
    inner: Vec<u8>,
    /// Whitespace after the outer Base64 text.
    tail: Vec<u8>,
}

fn varint(n: usize) -> Vec<u8> {
    let mut v = vec![];
    let mut n = n;
    loop {
        let b = (n & 0x7F) as u8;
        n >>= 7;
        if n == 0 {
            v.push(b);
            return v;
        }
        v.push(b | 0x80);
    }
}

/// Splits the outer stream: the data string starts with `NOCOMPRESSION` and its length is a
/// 7-bit varint just before it.
fn split(file: &[u8]) -> Option<Layout> {
    let text_end = file.iter().rposition(|b| !b.is_ascii_whitespace())? + 1;
    let outer = STANDARD.decode(&file[..text_end]).ok()?;
    if !outer.starts_with(b"\x06SerV10") {
        return None;
    }
    let at = crate::fmt::find_bytes(&outer, &NOCOMP)?;
    // The varint (1–5 bytes) ends just before `at`; the right one gives a Base64 string that
    // decodes to another SerV10 stream. Longest first: the last bytes of a 3-byte length also
    // read as a shorter varint, and about one save in four then decoded a short prefix of the
    // real string (the save opened as plain text).
    // First pass wants the string to end where the Base64 text ends; the second drops that.
    for strict in [true, false] {
        for n in (1..=5usize).rev() {
            if at < n {
                continue;
            }
            let bytes = &outer[at - n..at];
            if !(bytes.iter().take(n - 1).all(|b| b & 0x80 != 0) && bytes[n - 1] & 0x80 == 0) {
                continue;
            }
            let v = bytes.iter().enumerate().fold(0usize, |a, (k, b)| a | (((b & 0x7F) as usize) << (7 * k)));
            if v < NOCOMP.len() || at + v > outer.len() {
                continue;
            }
            if strict && outer.get(at + v).is_some_and(|&c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/' || c == b'=') {
                continue;
            }
            let Ok(inner) = STANDARD.decode(&outer[at + NOCOMP.len()..at + v]) else { continue };
            if inner.starts_with(b"\x06SerV10") {
                return Some(Layout { pre: outer[..at + NOCOMP.len()].to_vec(), post: outer[at + v..].to_vec(), inner, tail: file[text_end..].to_vec() });
            }
        }
    }
    None
}

fn join(l: &Layout) -> Vec<u8> {
    let b64 = STANDARD.encode(&l.inner);
    let mut outer = l.pre.clone();
    outer.extend_from_slice(b64.as_bytes());
    outer.extend_from_slice(&l.post);
    let mut out = STANDARD.encode(&outer).into_bytes();
    out.extend_from_slice(&l.tail);
    out
}

/// (id, amount offset, amount, max) of each inventory record.
fn records(inner: &[u8]) -> Vec<(i32, usize, i32, i32)> {
    let key = b"_possessedItems";
    let Some(k) = crate::fmt::find_bytes(inner, key) else { return vec![] };
    let Some(first) = crate::fmt::find_bytes(&inner[k..], HEAD).map(|p| p + k) else { return vec![] };
    let mut out = vec![];
    let mut p = first;
    // Each record: HEAD id | 02 00 ff ff amount | 03 00 ff ff max | 04 00 ff ff bonus | one byte
    while inner.get(p..p + HEAD.len()) == Some(HEAD) {
        let id = i32_at(inner, p + 8);
        let tag2 = inner.get(p + 12..p + 16);
        let tag3 = inner.get(p + 20..p + 24);
        let tag4 = inner.get(p + 28..p + 32);
        let (Some(id), Some(t2), Some(t3), Some(t4)) = (id, tag2, tag3, tag4) else { break };
        if t2 != [2, 0, 0xFF, 0xFF] || t3 != [3, 0, 0xFF, 0xFF] || t4 != [4, 0, 0xFF, 0xFF] {
            break;
        }
        let (Some(amount), Some(max)) = (i32_at(inner, p + 16), i32_at(inner, p + 24)) else { break };
        out.push((id, p + 16, amount, max));
        p += 8 + 4 + 4 + 4 + 4 + 4 + 4 + 4 + 1;
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"BlNlclYx") && split(d).is_some_and(|l| !records(&l.inner).is_empty())
}

pub fn name(id: i32) -> String {
    NAMES.iter().find(|(i, _)| *i == id).map_or_else(|| format!("Item {id}"), |(_, n)| n.to_string())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let l = split(d).ok_or(problem!(OtherFile, "not a The Forest save"))?;
    let recs = records(&l.inner);
    if recs.is_empty() {
        return Err(problem!(Missing, "no inventory found").into());
    }
    let mut b = Builder::new(&l.inner);
    if let Some(stats) = player_stats(&l.inner) {
        for (field, label, kind, top) in STATS {
            if let Some(&at) = stats.get(field) {
                b.ranged(&["Survivor", label], at, kind, 0, top);
            }
        }
    }
    let mut seen = HashSet::new();
    for &(id, off, _, max) in &recs {
        let mut key = name(id);
        let mut k = 2;
        while !seen.insert(key.clone()) {
            key = format!("{} ({k})", name(id));
            k += 1;
        }
        b.ranged(&["Inventory", &key, "Amount"], off, Kind::I32, 0, i64::from(i32::MAX)).ok_or(problem!(CutOff, "the inventory is cut short"))?;
        // Bags and pouches found later add to the item's own limit (field 04).
        let bonus = i32_at(&l.inner, off + 16).unwrap_or(0);
        b.info(&["Inventory", &key, "Max amount"], if max == i32::MAX { -1 } else { i64::from(max) + i64::from(bonus) });
        b.info(&["Inventory", &key, "Item id"], id);
    }
    if bag(&l.inner).is_some() && outer_length(&l).is_some() {
        for &(id, most) in ADDABLE.iter().filter(|a| !recs.iter().any(|r| r.0 == a.0)) {
            b.count(&["Add items", &name(id)], 0, 0, i64::from(if most == i32::MAX { NO_LIMIT } else { most }), id.to_string());
        }
    }
    b.inside(d, put_back);
    b.agree_by(agrees);
    Ok(b.finish_with(KIND, Checksum::None, Some(add_items))
        .with_note(crate::i18n::tx("The survivor's needs and inventory are shown; the rest of the save is kept exactly as it was. Max amount -1 means the game sets no limit.")))
}

/// The player's own values: the game's field, the name shown, how it's kept and its highest value.
const STATS: [(&str, &str, Kind, i64); 9] = [
    ("Health", "Health", Kind::F32, 100),
    ("Stamina", "Stamina", Kind::F32, 100),
    ("Energy", "Energy", Kind::F32, 100),
    ("Fullness", "Fullness (%)", Kind::PercentF32, 100),
    ("Thirst", "Thirst (%)", Kind::PercentF32, 100),
    ("CurrentSanity", "Sanity", Kind::F32, 100),
    ("CurrentStrength", "Strength", Kind::F32, 99),
    ("BatteryCharge", "Flashlight battery", Kind::F32, 100),
    ("CurrentFuel", "Chainsaw fuel", Kind::F32, 120),
];

/// The most of an item without a limit of its own that is added at once.
const NO_LIMIT: i32 = 999;

/// Items that can be added, with the limit the game stores for each: tools, weapons, armour, food
/// and materials. Story items, notes, keys, maps and what opens a cave (the climbing axe and the
/// rebreather) aren't among them.
const ADDABLE: &[(i32, i32)] = &[
    (29, 5), (31, 5), (33, i32::MAX), (35, 3), (36, i32::MAX), (37, 7), (38, 10000), (42, i32::MAX), (43, 10), (44, 1), (49, 5), (53, 5), (54, 4), (56, 1),
    (57, 10), (60, i32::MAX), (63, 1), (67, 10), (68, 5), (71, 9), (76, 3), (79, 1), (82, 10), (83, 30), (86, 1), (87, 1), (88, 1), (89, 15), (92, 10), (94, 4),
    (95, 1), (96, 1), (97, 10), (98, 10), (99, 10), (104, i32::MAX), (109, 10), (112, 30), (113, 30), (114, 30), (116, 10), (123, 4), (126, 10), (127, 3),
    (129, 10), (130, 1), (131, 3), (132, 3), (137, 10), (141, 1), (142, 1), (144, 4), (145, 1), (173, 1), (175, 5), (177, 1), (178, 15), (180, 1), (181, 10),
    (184, 1), (198, 1), (199, 1), (200, 1), (201, 1), (204, 10), (207, 3), (211, 30), (212, 5), (214, 1), (215, 1), (231, i32::MAX), (257, 1), (261, 1), (262, 5),
    (265, 1), (276, 10), (277, 10), (278, 10), (279, 1), (280, i32::MAX), (281, 1), (282, 1), (290, 1), (292, 10), (293, 10), (299, 1), (301, 10), (306, 1),
];

fn u32at(d: &[u8], at: usize) -> Option<usize> {
    Some(i32_at(d, at)? as u32 as usize)
}

/// The start of a stream: the version, the type names, the field names, then the length of what
/// follows. Returns the field names and where that length sits.
fn header(d: &[u8]) -> Option<(Vec<&str>, usize)> {
    if !d.starts_with(b"\x06SerV10\x00") {
        return None;
    }
    let mut at = 8;
    let mut lists = [vec![], vec![]];
    for list in &mut lists {
        let n = u32at(d, at)?;
        at += 4;
        for _ in 0..n {
            let len = usize::from(*d.get(at)?);
            if len > 0x7F {
                return None;
            }
            list.push(std::str::from_utf8(d.get(at + 1..at + 1 + len)?).ok()?);
            at += 1 + len;
        }
    }
    let [_, fields] = lists;
    u32at(d, at)?;
    Some((fields, at))
}

/// A component's own stream inside the save: its bytes, with the length written twice before it.
fn component(inner: &[u8], class: &str) -> Option<Range<usize>> {
    let mut head = b"\x06SerV10\x00\x01\x00\x00\x00".to_vec();
    head.push(class.len() as u8);
    head.extend_from_slice(class.as_bytes());
    let at = crate::fmt::find_bytes(inner, &head)?;
    let len = u32at(inner, at.checked_sub(4)?)?;
    (u32at(inner, at.checked_sub(8)?)? == len && at.checked_add(len)? <= inner.len()).then_some(at..at + len)
}

/// Where each four-byte value of `PlayerStats` sits, by the game's field name. A value is
/// written as its field's number, two `ff` bytes and the value; the first one of a name counts.
fn player_stats(inner: &[u8]) -> Option<HashMap<&str, usize>> {
    let part = component(inner, "PlayerStats")?;
    let d = &inner[part.clone()];
    let (names, len_at) = header(d)?;
    let mut out = HashMap::new();
    let mut at = len_at + 4;
    // Fields come in the order of their numbers, so each is looked for after the one before.
    for (i, name) in names.iter().enumerate() {
        let tag = [i as u8, (i >> 8) as u8, 0xFF, 0xFF];
        let Some(p) = d.get(at..)?.windows(4).position(|w| w == tag) else { continue };
        if at + p + 8 <= d.len() {
            out.insert(*name, part.start + at + p + 4);
        }
        at += p + 4;
    }
    // What is read must be the numbers the game keeps there.
    let sane = |k: &str| out.get(k).and_then(|&a| super::fields::read(inner, a, Kind::F32, false)).and_then(|v| v.as_f64()).is_some_and(|v| (0.0..=1000.0).contains(&v));
    ["Health", "Stamina", "Energy", "CurrentSanity", "CurrentStrength"].iter().all(|k| sane(k)).then_some(out)
}

/// Everything in the save that depends on how many items the bag holds.
struct Bag {
    /// Lengths that cover the bag, each a 32-bit number.
    lengths: [usize; 4],
    /// The two places that hold the number of kinds carried, and how many there are.
    counts: [usize; 2],
    held: usize,
    /// Room the game's list has before it grows.
    room: usize,
    /// Where the last item ends.
    end: usize,
}

const RECORD: usize = 37;

fn bag(d: &[u8]) -> Option<Bag> {
    let part = component(d, "TheForest.Items.Inventory.PlayerInventory")?;
    let (_, save_len) = header(d)?;
    let (_, len_at) = header(&d[part.clone()])?;
    let len_at = part.start + len_at;
    let held = records(d);
    let first = held.first()?.1 - 16;
    let end = first + RECORD * held.len();
    let room = end + 6;
    let total = room + 8;
    let count = |at: usize| u32at(d, at) == Some(held.len());
    let fits = u32at(d, save_len)? == d.len() - save_len - 4
        && u32at(d, len_at)? == part.end - len_at - 4
        && first >= part.start + 4
        && total + 4 <= part.end
        && d[end - 1..room] == [0, 0, 1, 0xAA, 0xC3, 0xFF, 0xFF]
        && d[room + 4..total] == [5, 0, 0xFF, 0xFF]
        && u32at(d, room)? >= held.len()
        && count(first - 4)
        && count(total);
    fits.then_some(Bag { lengths: [save_len, part.start - 8, part.start - 4, len_at], counts: [first - 4, total], held: held.len(), room, end })
}

/// Where the outer stream keeps the length of what follows, when it's right for this save.
fn outer_length(l: &Layout) -> Option<usize> {
    let (_, at) = header(&l.pre)?;
    (u32at(&l.pre, at)? == l.pre.len() + l.inner.len().div_ceil(3) * 4 + l.post.len() - at - 4).then_some(at)
}

/// The edited inner bytes back in the file they came from.
fn put_back(file: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(mut l) = split(file) else { return file.to_vec() };
    let text = |n: usize| NOCOMP.len() + n.div_ceil(3) * 4;
    let (old, new) = (text(l.inner.len()), text(inner.len()));
    if let Some(at) = outer_length(&l).filter(|_| old != new) {
        let (was, now) = (varint(old), varint(new));
        let start = l.pre.len() - NOCOMP.len() - was.len();
        let total = u32at(&l.pre, at).unwrap_or(0) + new + now.len() - old - was.len();
        l.pre.splice(start..start + was.len(), now);
        l.pre[at..at + 4].copy_from_slice(&(total as u32).to_le_bytes());
    }
    l.inner = inner.to_vec();
    join(&l)
}

/// The bag with the items picked under "Add items" at its end.
fn add_items(inner: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut new = vec![];
    for (id, amount) in chosen {
        let (id, amount) = (id.parse::<i32>().unwrap_or(0), amount.parse::<i32>().unwrap_or(0));
        let Some(&(_, most)) = ADDABLE.iter().find(|a| a.0 == id).filter(|_| amount > 0) else { continue };
        new.extend_from_slice(HEAD);
        new.extend(id.to_le_bytes());
        for (tag, n) in [(2, amount), (3, most), (4, 0)] {
            new.extend([tag, 0, 0xFF, 0xFF]);
            new.extend(n.to_le_bytes());
        }
        new.push(0);
    }
    if new.is_empty() {
        return Ok(());
    }
    let b = bag(inner).ok_or(problem!(Moved))?;
    let held = b.held + new.len() / RECORD;
    let room = u32at(inner, b.room).unwrap_or(0);
    let mut writes = b.counts.map(|at| (at, held)).to_vec();
    if room < held {
        writes.push((b.room, held.next_power_of_two()));
    }
    writes.extend(b.lengths.map(|at| (at, u32at(inner, at).unwrap_or(0) + new.len())));
    for (at, n) in writes {
        inner[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
    }
    inner.splice(b.end..b.end, new);
    Ok(())
}

/// Does the file read back hold what was edited? Added items turn up in the inventory.
fn agrees(now: &Value, back: &Value) -> bool {
    // Two items can share a name; the second one is then "Name (2)".
    let plain = |k: &str| k.split(" (").next().unwrap_or(k).to_string();
    let amounts = |v: &Value| -> Vec<(String, i64)> {
        let held = v["Inventory"].as_object().into_iter().flatten().map(|(k, i)| (plain(k), i["Amount"].as_i64().unwrap_or(0)));
        let new = v["Add items"].as_object().into_iter().flatten().filter_map(|(k, n)| Some((plain(k), n.as_i64().filter(|n| *n > 0)?)));
        let mut all: Vec<_> = held.chain(new).collect();
        all.sort();
        all
    };
    let same = |a: &Value, b: &Value| a == b || matches!((a.as_f64(), b.as_f64()), (Some(a), Some(b)) if (a - b).abs() < 0.06);
    let stats = match (now["Survivor"].as_object(), back["Survivor"].as_object()) {
        (Some(a), Some(b)) => a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w))),
        (a, b) => a.is_none() == b.is_none(),
    };
    stats && amounts(now) == amounts(back)
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;

    /// A stream: its type and field names, then the length of the body.
    fn stream(types: &[&str], fields: &[&str], body: &[u8]) -> Vec<u8> {
        let mut out = b"\x06SerV10\x00".to_vec();
        for list in [types, fields] {
            out.extend((list.len() as u32).to_le_bytes());
            for n in list {
                out.push(n.len() as u8);
                out.extend_from_slice(n.as_bytes());
            }
        }
        out.extend((body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
        out
    }

    fn part(class: &str, fields: &[&str], body: &[u8]) -> Vec<u8> {
        let s = stream(&[class], fields, body);
        let n = (s.len() as u32).to_le_bytes();
        [&n[..], &n[..], &s[..]].concat()
    }

    /// A made-up slot with a survivor and three kinds of item, in a bag with room for four.
    pub fn whole() -> Vec<u8> {
        let mut stats = vec![0, 0x4F, 8, 0];
        for (i, v) in [100.0f32, 60.0, 80.0, 0.5, 0.25, 90.0, 40.0].iter().enumerate() {
            stats.extend([i as u8, 0, 0xFF, 0xFF]);
            stats.extend(v.to_le_bytes());
        }
        stats.push(0);
        let mut items = b"\x00O\x06\x00\x00\xFF\xFFO\x03\x00\x00\x00".to_vec();
        for (id, amt, max) in [(53i32, 5i32, 5i32), (57, 4, 10), (48, 1, 1)] {
            items.extend_from_slice(HEAD);
            items.extend(id.to_le_bytes());
            for (tag, n) in [(2u8, amt), (3, max), (4, 0)] {
                items.extend([tag, 0, 0xFF, 0xFF]);
                items.extend(n.to_le_bytes());
            }
            items.push(0);
        }
        items.extend(b"\x00\x01\xAA\xC3\xFF\xFF\x04\x00\x00\x00\x05\x00\xFF\xFF\x03\x00\x00\x00\x06\x00\xFF\xFF\x00");
        let body = [
            &b"O\x04"[..],
            &part("PlayerStats", &["Stamina", "Health", "Energy", "Fullness", "Thirst", "CurrentSanity", "CurrentStrength"], &stats),
            b"R\xC3\xFF\xFF",
            &part("TheForest.Items.Inventory.PlayerInventory", &["_possessedItems", "_itemId", "_amount", "_maxAmount", "_maxAmountBonus", "_possessedItemsCount"], &items),
            b"end",
        ]
        .concat();
        let inner = stream(&["LevelSerializer+LevelData"], &["StoredItems"], &body);
        let b64 = STANDARD.encode(inner);
        let mut body = b"\x00O\x04Z\xC3\xFF\xFF".to_vec();
        body.extend(varint(NOCOMP.len() + b64.len()));
        body.extend_from_slice(NOCOMP);
        body.extend_from_slice(b64.as_bytes());
        body.extend_from_slice(b"\xC3\xC4\xFF\xFF\x0EForestMain_v08");
        STANDARD.encode(stream(&["LevelSerializer+SaveEntry"], &["When"], &body)).into_bytes()
    }

    #[test]
    fn the_limit_counts_the_bonus() {
        let mut inner = split(&sample()).unwrap().inner;
        let (_, off, ..) = records(&inner)[1];
        inner[off + 16] = 10;
        let doc = parse(&put_back(&sample(), &inner)).unwrap();
        assert_eq!(doc.view["Inventory"]["Stick"]["Max amount"], 20);
    }

    #[test]
    fn needs_and_new_items() {
        let d = whole();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Survivor"]["Health"], 60.0);
        assert_eq!(t.view["Survivor"]["Fullness (%)"], 50.0);
        assert!(t.view["Add items"].get("Rock").is_none());
        assert!(t.set("/Add items/Modern Axe", Value::from(2)).is_err());
        for (p, n) in [("/Survivor/Health", 100), ("/Survivor/Thirst (%)", 0), ("/Inventory/Stick/Amount", 10), ("/Add items/Modern Axe", 1), ("/Add items/Cloth", 40), ("/Add items/Arrow", 30)] {
            t.set(p, Value::from(n)).unwrap();
        }
        let out = t.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.to_bytes().unwrap(), out);
        assert!(agrees(&t.view, &back.view));
        assert_eq!(back.view["Inventory"]["Arrow"]["Amount"], 30);
        assert_eq!(back.view["Inventory"]["Cloth"]["Max amount"], -1);
        let b = bag(&split(&out).unwrap().inner).expect("still adds up");
        assert_eq!((b.held, u32at(&split(&out).unwrap().inner, b.room)), (6, Some(8)));
        assert!(back.view["Add items"].get("Arrow").is_none());
    }

    /// Edits `FOREST_SAVE` and writes the result to `FOREST_OUT`.
    #[test]
    #[ignore = "needs a save"]
    fn real_slot() {
        let d = std::fs::read(std::env::var("FOREST_SAVE").expect("FOREST_SAVE")).unwrap();
        // Three kinds the save has become unknown ones, so there is something to add.
        let mut inner = split(&d).unwrap().inner;
        for (id, off, ..) in records(&inner).into_iter().filter(|r| [88, 180, 33].contains(&r.0)) {
            inner[off - 8..off - 4].copy_from_slice(&(id + 9000).to_le_bytes());
        }
        let d = put_back(&d, &inner);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        println!("{} {}", t.view["Survivor"], t.view["Add items"]);
        t.set("/Survivor/Strength", Value::from(50)).unwrap();
        for k in t.view["Add items"].as_object().unwrap().keys().cloned().collect::<Vec<_>>() {
            t.set(&format!("/Add items/{k}"), Value::from(1)).unwrap();
        }
        let out = t.to_bytes().unwrap();
        assert!(agrees(&t.view, &parse(&out).unwrap().view));
        std::fs::write(std::env::var("FOREST_OUT").expect("FOREST_OUT"), out).unwrap();
    }

    fn sample() -> Vec<u8> {
        let mut inner = b"\x06SerV10 stuff _possessedItems ".to_vec();
        for (id, amt, max) in [(53i32, 5i32, 5i32), (57, 4, 10), (33, 20, i32::MAX)] {
            inner.extend_from_slice(HEAD);
            inner.extend_from_slice(&id.to_le_bytes());
            inner.extend_from_slice(&[2, 0, 0xFF, 0xFF]);
            inner.extend_from_slice(&amt.to_le_bytes());
            inner.extend_from_slice(&[3, 0, 0xFF, 0xFF]);
            inner.extend_from_slice(&max.to_le_bytes());
            inner.extend_from_slice(&[4, 0, 0xFF, 0xFF, 0, 0, 0, 0, 0]);
        }
        inner.extend_from_slice(b"end");
        let b64 = STANDARD.encode(&inner);
        let mut outer = b"\x06SerV10\x00\x01".to_vec();
        outer.extend(varint(NOCOMP.len() + b64.len()));
        outer.extend_from_slice(NOCOMP);
        outer.extend_from_slice(b64.as_bytes());
        outer.extend_from_slice(b"\xFF\xFFtail");
        STANDARD.encode(&outer).into_bytes()
    }

    /// A 3-byte length whose last two bytes also read as a 2-byte length that cuts the
    /// Base64 text at a multiple of four characters (as in real saves of about 480 KB).
    #[test]
    fn long_length_is_not_mistaken_for_its_tail() {
        let mut found = false;
        for len in 12_000..20_000usize {
            let b64_len = len.div_ceil(3) * 4;
            let v = NOCOMP.len() + b64_len;
            let vb = varint(v);
            if vb.len() != 3 {
                continue;
            }
            let short = (vb[1] & 0x7F) as usize | ((vb[2] as usize) << 7);
            if short < NOCOMP.len() + 8 || (short - NOCOMP.len()) % 4 != 0 || short >= v {
                continue;
            }
            let mut inner = b"\x06SerV10".to_vec();
            inner.resize(len, b'x');
            let mut outer = b"\x06SerV10\x00\x01".to_vec();
            outer.extend(vb);
            outer.extend_from_slice(NOCOMP);
            outer.extend_from_slice(STANDARD.encode(&inner).as_bytes());
            outer.extend_from_slice(b"\xC3\xC4\xFF\xFFtail");
            let file = STANDARD.encode(&outer).into_bytes();
            let l = split(&file).expect("splits");
            assert_eq!(l.inner.len(), len);
            assert_eq!(join(&l), file);
            found = true;
            break;
        }
        assert!(found, "no length with that shape in the range");
    }

    #[test]
    fn amounts_edit_in_place() {
        let f = sample();
        assert!(!looks(&f) || f.starts_with(b"BlNlclYx"));
        let mut doc = parse(&f).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), f);
        assert_eq!(doc.view.pointer("/Inventory/Rock/Amount"), Some(&Value::from(5)));
        assert_eq!(doc.view.pointer("/Inventory/Cloth/Max amount"), Some(&Value::from(-1)));
        assert!(doc.set("/Inventory/Stick/Amount", Value::from(1i64 << 31)).is_err(), "refused when set, not when saved");
        doc.set("/Inventory/Stick/Amount", Value::from(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), f.len());
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Inventory/Stick/Amount"), Some(&Value::from(99)));
        assert_eq!(again.view.pointer("/Inventory/Rock/Amount"), Some(&Value::from(5)));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
