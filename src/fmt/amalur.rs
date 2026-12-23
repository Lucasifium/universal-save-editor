//! Kingdoms of Amalur: Reckoning (`<id>saveN.sav`) and Re-Reckoning (`svd_fmt_5_N.sav`) saves.
//!
//! A header (name, place, title, quest, map and level), then the body: a long run of
//! `[thing, 0x0B, section, version, size, data]` records. The player's items are the records of one
//! section whose owner is the player; what each one is stands in another. The first game has no
//! checksum. The remaster pads the header and the body to a fixed size and starts with a CRC-32 of
//! everything after the first eight bytes, then one of the header. A body over 4 MiB is packed as
//! two zlib streams.
//!
//! Layout and item names from koar-item-editor (MIT, see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Kind};
use super::find_bytes;
use super::uprops::u32_at;
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::OnceLock;

pub const FIRST: &str = "Kingdoms of Amalur: Reckoning save";
pub const REMASTER: &str = "Kingdoms of Amalur: Re-Reckoning save";

const MAGIC: [u8; 4] = [0xc4, 0xdb, 0xd8, 0x00];
/// The remaster's header, with its two checksums and the size of the body behind it.
const HEADER: usize = 6 * 1024;
const ZLIB: usize = 0x6269_6c7a;
/// The room for the body in the remaster's file, and the most it unpacks to here.
const BODY: usize = 4 << 20;
const MOST_UNPACKED: usize = 64 << 20;

/// The four bodies a player can have.
const PLAYERS: [usize; 4] = [0xa386d, 0xa386e, 0xa386f, 0xa3870];
const SKILLS: [&str; 9] = ["Alchemy", "Blacksmithing", "Detect Hidden", "Dispelling", "Lockpicking", "Mercantile", "Persuasion", "Sagecraft", "Stealth"];
/// Items in this pouch belong to the game itself (quick slots, faces, bare hands).
const HIDDEN: usize = 11;

/// What an item is: its group (`g` gear, `p` potions, `r` reagents, `s` shards, `c` components,
/// `k` supplies held ten to a stack, `l` lockpicks) and its name.
fn items() -> &'static HashMap<usize, (u8, &'static str)> {
    static N: OnceLock<HashMap<usize, (u8, &'static str)>> = OnceLock::new();
    N.get_or_init(|| {
        let mut out = HashMap::new();
        for line in crate::packed_text!("fmt/data/amalur_items.tsv").lines() {
            let mut p = line.split('\t');
            let (Some(group), Some(name), Some(ids)) = (p.next(), p.next(), p.next()) else { continue };
            out.extend(ids.split(' ').filter_map(|id| Some((id.parse().ok()?, (*group.as_bytes().first()?, name)))));
        }
        out
    })
}

fn crc32(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    c.sum()
}

fn remaster(d: &[u8]) -> bool {
    d.len() > HEADER + 4 && u32_at(d, 8) == Some(0) && d.get(20..24) == Some(&MAGIC[..])
}

pub fn looks(d: &[u8]) -> bool {
    remaster(d) || (d.starts_with(&MAGIC) && d.get(4) == Some(&0x0a))
}

fn fix_sums(d: &mut Vec<u8>) {
    let all = crc32(&d[8..]);
    d[..4].copy_from_slice(&all.to_le_bytes());
    let head = crc32(&d[8..HEADER]);
    d[4..8].copy_from_slice(&head.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Kingdoms of Amalur save".into());
    }
    if remaster(d) {
        if u32_at(d, 0) != Some(crc32(&d[8..]) as usize) {
            return Err("this save's checksum is wrong".into());
        }
        if u32_at(d, HEADER + 4) == Some(ZLIB) {
            return unpack(d).and_then(|(whole, _)| read(&whole, Some(d))).ok_or_else(|| "this Kingdoms of Amalur save could not be unpacked".into());
        }
    }
    read(d, None).ok_or_else(|| "this Kingdoms of Amalur save could not be read".into())
}

/// A packed save as it would be unpacked (header, then body), and the size of the body's first part.
fn unpack(d: &[u8]) -> Option<(Vec<u8>, usize)> {
    let mut out = d.get(..HEADER + 4)?.to_vec();
    let whole = u32_at(d, HEADER + 8).filter(|&n| n <= MOST_UNPACKED)?;
    let mut at = HEADER + 12;
    let mut first = 0;
    for part in 0..2 {
        let size = u32_at(d, at)?;
        let from = at + 4;
        at = from.checked_add(size)?;
        flate2::read::ZlibDecoder::new(d.get(from..at)?).take(MOST_UNPACKED as u64).read_to_end(&mut out).ok()?;
        if part == 0 {
            first = out.len() - HEADER - 4;
        }
    }
    (out.len() - HEADER - 4 == whole).then_some((out, first))
}

/// Packs an edited save back into the file it came from; nothing when it no longer fits.
fn pack(file: &[u8], whole: &[u8]) -> Vec<u8> {
    let made = || {
        let (_, first) = unpack(file)?;
        let body = whole.get(HEADER + 4..)?;
        let mut parts = (ZLIB as u32).to_le_bytes().to_vec();
        parts.extend_from_slice(&(body.len() as u32).to_le_bytes());
        for part in [body.get(..first)?, &body[first..]] {
            let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
            z.write_all(part).ok()?;
            let z = z.finish().ok()?;
            parts.extend_from_slice(&(z.len() as u32).to_le_bytes());
            parts.extend_from_slice(&z);
        }
        let mut out = file.to_vec();
        let room = out.get_mut(HEADER + 4..HEADER + 4 + BODY)?;
        room.fill(0);
        room.get_mut(..parts.len())?.copy_from_slice(&parts);
        out[HEADER..HEADER + 4].copy_from_slice(&(parts.len() as u32).to_le_bytes());
        fix_sums(&mut out);
        Some(out)
    };
    made().unwrap_or_default()
}

/// One text of the header: a size, then the bytes.
fn text(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = u32_at(d, at).filter(|&n| n < 200)?;
    let s = d.get(at + 4..at + 4 + n)?;
    // The Russian version writes Latin letters where they look the same, so its words are mixed.
    let high = s.iter().filter(|&&c| c >= 0xc0).count();
    let text = if high >= 3 && high * 4 > s.len() && std::str::from_utf8(s).is_err() {
        s.iter().map(|&c| if c < 0x80 { c as char } else { super::bethesda::cp1251(c) }).collect()
    } else {
        super::bethesda::legacy_text(s)
    };
    Some((text, at + 4 + n))
}

/// The records of a section, by the thing they belong to: where each starts and its size.
fn section(d: &[u8], mark: [u8; 5], id: [u8; 4]) -> Option<HashMap<usize, (usize, usize)>> {
    let mut at = find_bytes(d, &mark)? + 26;
    let mut out = HashMap::new();
    loop {
        while u32_at(d, at)? == 0 {
            at += 4;
        }
        if d.get(at + 4..at + 12)? != [&[0x0b, 0, 0, 0][..], &id[..]].concat() {
            return Some(out);
        }
        let size = u32_at(d, at + 13)?.checked_add(17)?;
        d.get(at..at.checked_add(size)?)?;
        out.insert(u32_at(d, at)?, (at, size));
        at += size;
    }
}

/// A record of one thing, by section: where its data starts and the data's size.
fn record(d: &[u8], thing: usize, id: [u8; 4]) -> Option<(usize, usize)> {
    let mut key = (thing as u32).to_le_bytes().to_vec();
    key.extend_from_slice(&[0x0b, 0, 0, 0]);
    key.extend_from_slice(&id);
    let at = find_bytes(d, &key)?;
    let size = u32_at(d, at + 13)?;
    (at + 17).checked_add(size).filter(|&e| e <= d.len())?;
    Some((at + 17, size))
}

/// How many slots the backpack has: the last of three variables, in the order their names stand.
fn slots(d: &[u8]) -> Option<usize> {
    let end = |name: &str| find_bytes(d, name.as_bytes()).map(|a| a + name.len());
    let (count, limit, step) = (end("current_inventory_count")?, end("inventory_limit")?, end("increase_amount")?);
    let last = count.max(limit).max(step);
    let place = if limit == last { 3 } else if limit < count.min(step) { 1 } else { 2 };
    // Three numbers, each with its type (6) ahead of it.
    let sound = u32_at(d, last)? == 3 && (0..3).all(|i| u32_at(d, last + 4 + i * 12) == Some(6));
    sound.then_some(last + place * 12)
}

/// The screen's values; `file` is the save itself when `d` was unpacked from it.
fn read(d: &[u8], file: Option<&[u8]>) -> Option<TreeDoc> {
    let again = remaster(d);
    let mut b = Builder::new(d);

    // Name, place, title and quest (hashes of the last three in the remaster), the map, the level.
    let mut at = if again { 37 } else { 17 };
    let name = text(d, at)?;
    b.info(&["Hero", "Name"], name.0);
    at = name.1;
    if again {
        at += 24;
    } else {
        for key in ["Place", "Title", "Quest"] {
            let t = text(d, at)?;
            if !t.0.is_empty() {
                b.info(&["Hero", key], t.0);
            }
            at = t.1;
        }
    }
    b.info(&["Hero", "Level"], *d.get(text(d, at)?.1)?);

    // What every thing in the save is.
    let body = if again { HEADER + 4 } else { 0 };
    let kinds = [6, 4, 3].iter().find_map(|&v| find_bytes(&d[body..], &[0x23, 0xcc, 0x58, 0, v]))? + body + 9;
    let mut what = HashMap::new();
    let mut player = None;
    let mut at = kinds;
    while u32_at(d, at) == Some(0x0075_2d06) {
        let (size, thing, kind) = (u32_at(d, at + 5)?, u32_at(d, at + 9)?, u32_at(d, at + 13)?);
        if PLAYERS.contains(&kind) {
            player = Some(thing);
        }
        let end = at.checked_add(size)?.checked_add(9)?;
        what.insert(thing, (at + 13, end));
        at = end;
    }
    let player = player?;

    if let Some(at) = slots(d) {
        b.ranged(&["Hero", "Backpack slots"], at, Kind::U32, 1, 999);
    }
    if let Some((at, 40)) = record(d, player, [0x22, 0x0c, 0x40, 0]) {
        if u32_at(d, at) == Some(SKILLS.len()) {
            let steps: Vec<(String, u64)> = (0..=10).map(|n| (n.to_string(), n * 10)).collect();
            for (i, name) in SKILLS.iter().enumerate() {
                b.pick(&["Skills", name], at + 4 + i * 4, Kind::U32, &steps);
            }
        }
    }

    let mut held = vec![];
    for (thing, (at, size)) in section(d, [0xd3, 0x34, 0x43, 0, 0], [0x68, 0xd5, 0x24, 0])? {
        let Some(&(kind, end)) = what.get(&thing).filter(|_| u32_at(d, at + 17) == Some(player)) else { continue };
        if let Some(&(group, name)) = items().get(&u32_at(d, kind)?) {
            held.push((name, at, size, kind, end, group));
        }
    }
    held.sort_unstable();
    let mut used: HashMap<&str, Map<String, Value>> = HashMap::new();
    for (name, at, size, kind, end, group) in held {
        // Lasting effects come first, then the pouch, the wear, the count and the flags.
        let p = at.checked_add(25)?.checked_add(u32_at(d, at + 21)?.checked_mul(8)?)?;
        if p + 18 > at + size || u32_at(d, p)? == HIDDEN {
            continue;
        }
        let (list, most) = match group {
            b'p' => ("Potions", 10),
            b'r' => ("Reagents", 99),
            b's' => ("Shards", 99),
            b'c' => ("Components", 99),
            b'k' => ("Supplies", 10),
            b'l' => ("Supplies", 99),
            _ => ("Gear", 0),
        };
        let taken = used.entry(list).or_default();
        let key = unique_key(taken, name);
        taken.insert(key.clone(), Value::Null);
        if group != b'g' {
            b.ranged(&[list, &key], p + 12, Kind::U32, 1, most);
            continue;
        }
        let level = kind + 14 + 8 * usize::from(*d.get(kind + 10)?);
        if level < end {
            b.ranged(&["Gear", &key, "Level"], level, Kind::U8, 1, if again { 50 } else { 40 });
        }
        // Rings and amulets don't wear out: their limit is -1.
        let wear = |at: usize| d.get(at..at + 4).map(|v| f32::from_le_bytes(v.try_into().expect("4 bytes")));
        let (now, limit) = (wear(p + 4)?, wear(p + 8)?);
        if (1.0..=100.0).contains(&limit) && (0.0..=100.0).contains(&now) {
            b.ranged(&["Gear", &key, "Durability"], p + 4, Kind::F32, 0, 100);
            b.ranged(&["Gear", &key, "Highest durability"], p + 8, Kind::F32, 1, 100);
        }
        b.tick(&["Gear", &key, "Stolen"], p + 16, Kind::U8, 3);
    }
    if let Some(file) = file {
        b.inside(file, pack);
        return Some(b.finish(REMASTER, Checksum::None));
    }
    Some(if again { b.finish(REMASTER, Checksum::Custom(fix_sums)) } else { b.finish(FIRST, Checksum::None) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERO: u32 = 900;

    fn rec(thing: u32, id: [u8; 4], data: &[u8]) -> Vec<u8> {
        let mut r = thing.to_le_bytes().to_vec();
        r.extend_from_slice(&[0x0b, 0, 0, 0]);
        r.extend_from_slice(&id);
        r.push(3);
        r.extend_from_slice(&(data.len() as u32).to_le_bytes());
        r.extend_from_slice(data);
        r
    }

    fn item(thing: u32, owner: u32, pouch: u32, wear: (f32, f32), count: u32) -> Vec<u8> {
        let mut r = owner.to_le_bytes().to_vec();
        for v in [1u32, 77, 78, pouch, wear.0.to_bits(), wear.1.to_bits(), count] {
            r.extend_from_slice(&v.to_le_bytes());
        }
        r.extend_from_slice(&[4, 0, 0]);
        rec(thing, [0x68, 0xd5, 0x24, 0], &r)
    }

    fn thing(id: u32, kind: u32) -> Vec<u8> {
        let mut r = vec![0x06, 0x2d, 0x75, 0, 0];
        r.extend_from_slice(&40u32.to_le_bytes());
        r.extend_from_slice(&id.to_le_bytes());
        r.extend_from_slice(&kind.to_le_bytes());
        r.resize(49, 0);
        r[27] = 12;
        r
    }

    fn of(group: &str) -> u32 {
        crate::packed_text!("fmt/data/amalur_items.tsv").lines().find(|l| l.starts_with(group)).and_then(|l| l.rsplit(['\t', ' ']).next()).unwrap().parse().unwrap()
    }

    fn body() -> Vec<u8> {
        let mut d = b"current_inventory_countinventory_limitincrease_amount".to_vec();
        for v in [3u32, 6, 0, 0, 6, 0, 70, 6, 0, 10] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(&[0x23, 0xcc, 0x58, 0, 3, 0, 0, 0, 0]);
        d.extend([thing(HERO, 0xa386e), thing(1, of("g")), thing(2, of("p")), thing(3, of("r")), thing(4, of("r"))].concat());
        let skills: Vec<u8> = [9u32, 10, 0, 20, 0, 0, 0, 0, 0, 100].iter().flat_map(|v| v.to_le_bytes()).collect();
        d.extend(rec(HERO, [0x22, 0x0c, 0x40, 0], &skills));
        d.extend_from_slice(&[0xd3, 0x34, 0x43, 0, 0]);
        d.resize(d.len() + 21, 0);
        d.extend([item(1, HERO, 0, (12.5, 25.0), 1), item(2, HERO, 0, (100.0, 100.0), 4), item(3, HERO, 7, (100.0, 100.0), 60), item(4, 55, 7, (100.0, 100.0), 5)].concat());
        d.extend_from_slice(&[9; 40]);
        d
    }

    fn first() -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.push(0x0a);
        d.extend_from_slice(&[0; 12]);
        for t in ["Player", "Webwood", "Champion", "", "Out_Dalentarth"] {
            d.extend_from_slice(&(t.len() as u32).to_le_bytes());
            d.extend_from_slice(t.as_bytes());
        }
        d.push(12);
        d.extend(body());
        d
    }

    fn again() -> Vec<u8> {
        let mut d = vec![0; HEADER + 4];
        d[12] = 1;
        d[20..24].copy_from_slice(&MAGIC);
        d[37] = 6;
        d[41..47].copy_from_slice(b"Player");
        d[71] = 3;
        d[75..79].copy_from_slice(b"Out\x0c");
        d.extend(body());
        d.resize(d.len() + 500, 0);
        fix_sums(&mut d);
        d
    }

    fn packed() -> Vec<u8> {
        let plain = again();
        let body = &plain[HEADER + 4..];
        let mut d = plain[..HEADER + 4].to_vec();
        d.extend_from_slice(&(ZLIB as u32).to_le_bytes());
        d.extend_from_slice(&(body.len() as u32).to_le_bytes());
        for part in [&body[..70], &body[70..]] {
            let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
            z.write_all(part).unwrap();
            let z = z.finish().unwrap();
            d.extend_from_slice(&(z.len() as u32).to_le_bytes());
            d.extend_from_slice(&z);
        }
        d.resize(HEADER + 4 + BODY + 100, 0);
        fix_sums(&mut d);
        d
    }

    fn get(doc: &TreeDoc, p: &str) -> Option<f64> {
        doc.view.pointer(p).and_then(Value::as_f64)
    }

    #[test]
    fn both_games_read_and_write() {
        for (d, kind) in [(first(), FIRST), (again(), REMASTER), (packed(), REMASTER)] {
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Hero/Name").and_then(Value::as_str), Some("Player"));
            assert_eq!(get(&doc, "/Hero/Backpack slots"), Some(70.0));
            assert_eq!(doc.view.pointer("/Skills/Detect Hidden").and_then(Value::as_str), Some("2"));
            let find = |list: &str| doc.view.pointer(list).and_then(Value::as_object).map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>()).unwrap();
            let (gear, potions, reagents) = (find("/Gear"), find("/Potions"), find("/Reagents"));
            assert_eq!((gear.len(), potions.len(), reagents.len()), (1, 1, 1), "things of others stay out");
            let g = format!("/Gear/{}", crate::tree::esc(&gear[0].0));
            assert_eq!(get(&doc, &format!("{g}/Level")), Some(12.0));
            assert_eq!(get(&doc, &format!("{g}/Durability")), Some(12.5));
            doc.set(&format!("{g}/Durability"), Value::from(25)).unwrap();
            doc.set("/Hero/Backpack slots", Value::from(150)).unwrap();
            doc.set("/Skills/Stealth", Value::from("9")).unwrap();
            let p = format!("/Potions/{}", crate::tree::esc(&potions[0].0));
            assert!(doc.set(&p, Value::from(11)).is_err());
            doc.set(&p, Value::from(10)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let back = parse(&out).unwrap();
            assert_eq!(get(&back, &format!("{g}/Durability")), Some(25.0));
            assert_eq!(get(&back, &p), Some(10.0));
            assert_eq!(get(&back, "/Hero/Backpack slots"), Some(150.0));
        }
    }

    #[test]
    fn broken_files_never_panic() {
        let d = first();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        let mut d = again();
        d[HEADER + 30] ^= 1;
        assert!(parse(&d).is_err(), "a wrong checksum is refused");
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("again", &again(), 30);
        crate::edit_fuzz::edits_hold("packed", &packed(), 30);
    }
}
