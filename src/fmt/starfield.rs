//! Starfield saves (`.sfs`).
//!
//! The file is a `BCPS` container: a table of chunk sizes, then the save data in zlib chunks of
//! 256 KB, each starting on a 16-byte boundary. The save data starts with a header (name, level,
//! place, play time, experience), the plugin list and a table of section offsets. The change
//! forms follow Fallout 4's idea with fields of their own; the player's reference (form 0x14)
//! holds the carried items. The item list has the counts and extra data, and the forms they
//! belong to are in the record's list of references, in the same order.
//!
//! There is no checksum. Layout facts from sf-save-reader's format notes (MIT), checked on
//! saves of versions 104, 143 and 153. Item names and form ids from starfield-item-ids (MIT).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Starfield save";
const MAGIC: &[u8] = b"BCPS";
const BODY_MAGIC: &[u8] = b"SFS_SAVEGAME";
const CHUNK: usize = 0x40000;
/// What the game writes between chunks to reach the next 16-byte boundary.
const FILLER: &[u8; 16] = b"padding\0padding\0";
const SIZES_AT: usize = 0x48;
const LIMIT: usize = 1 << 30;
/// Saves unpack to two or three times their size; much more than that is a broken file.
const MOST_PACKED: usize = 64;

const PLAYER: u32 = 0x14;
const CREDITS: u32 = 0x0F;
const DIGIPICK: u32 = 0x0A;
/// A form the player's references always go on with after the items (within a few entries).
const AFTER_ITEMS: u32 = 0x2BC;
/// Forms the player's own references hold, which are never items.
const NOT_ITEMS: [u32; 5] = [0, 0x07, 0x14, 0x15_7D47, 0x15_7D48];
const ADD_MAX: i64 = 99_999;
const MONEY_MAX: i64 = 999_999_999;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && d.get(0x44..0x48) == Some(b"ZIP ")
}

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize)
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn u64_at(d: &[u8], at: usize) -> Option<usize> {
    u64::from_le_bytes(d.get(at..at.checked_add(8)?)?.try_into().ok()?).try_into().ok()
}

/// The container's chunks as stored, each with the size it unpacks to.
fn chunks(d: &[u8]) -> Option<Vec<(&[u8], usize)>> {
    let (table, mut at, total) = (u64_at(d, 8)?, u64_at(d, 0x18)?, u64_at(d, 0x20)?);
    if u32_at(d, 0x30)? as usize != CHUNK || total == 0 || total > LIMIT.min(d.len().saturating_mul(MOST_PACKED)) {
        return None;
    }
    let mut out = vec![];
    for i in 0..total.div_ceil(CHUNK) {
        let size = u32_at(d, table.checked_add(4 * i)?)? as usize;
        out.push((d.get(at..at.checked_add(size)?)?, CHUNK.min(total - i * CHUNK)));
        at = (at + size).next_multiple_of(16);
    }
    // The file ends with the last chunk; anything more is a kind of save this doesn't know.
    (at == d.len()).then_some(out)
}

/// One chunk's bytes: a chunk zlib couldn't make smaller is stored as it is.
fn unpack_chunk(z: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(size);
    let read = flate2::read::ZlibDecoder::new(z).take(size as u64 + 1).read_to_end(&mut out);
    if read.is_ok() && out.len() == size {
        return Some(out);
    }
    (z.len() == size).then(|| z.to_vec())
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    for (z, size) in chunks(d)? {
        out.extend(unpack_chunk(z, size)?);
    }
    Some(out)
}

/// Puts the save data back into its container. Chunks that didn't change keep their bytes.
fn put(outer: &[u8], body: &[u8]) -> Vec<u8> {
    pack(outer, body).unwrap_or_default()
}

fn pack(outer: &[u8], body: &[u8]) -> Option<Vec<u8>> {
    let before = chunks(outer)?;
    let mut packed: Vec<Vec<u8>> = vec![];
    for (i, plain) in body.chunks(CHUNK).enumerate() {
        let kept = before.get(i).filter(|(z, size)| *size == plain.len() && unpack_chunk(z, *size).is_some_and(|p| p == plain));
        packed.push(match kept {
            Some((z, _)) => z.to_vec(),
            None => {
                let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
                z.write_all(plain).ok()?;
                let z = z.finish().ok()?;
                if z.len() < plain.len() { z } else { plain.to_vec() }
            }
        });
    }
    let first = (SIZES_AT + 4 * packed.len()).next_multiple_of(16);
    let mut out = outer.get(..SIZES_AT)?.to_vec();
    out[0x08..0x10].copy_from_slice(&(SIZES_AT as u64).to_le_bytes());
    out[0x18..0x20].copy_from_slice(&(first as u64).to_le_bytes());
    out[0x20..0x28].copy_from_slice(&(body.len() as u64).to_le_bytes());
    for z in &packed {
        out.extend((z.len() as u32).to_le_bytes());
    }
    out.extend(&FILLER[FILLER.len() - (first - out.len())..]);
    for z in &packed {
        out.extend(z);
        out.extend(&FILLER[..out.len().next_multiple_of(16) - out.len()]);
    }
    Some(out)
}

/// A read position in the save data.
struct Cur<'a> {
    d: &'a [u8],
    o: usize,
}

impl Cur<'_> {
    fn u8(&mut self) -> Option<u8> {
        self.o += 1;
        self.d.get(self.o - 1).copied()
    }
    fn u16(&mut self) -> Option<usize> {
        self.o += 2;
        u16_at(self.d, self.o - 2)
    }
    fn u32(&mut self) -> Option<u32> {
        self.o += 4;
        u32_at(self.d, self.o - 4)
    }
    fn skip(&mut self, n: usize) -> Option<()> {
        self.o = self.o.checked_add(n).filter(|o| *o <= self.d.len())?;
        Some(())
    }
    fn text(&mut self) -> Option<String> {
        let n = self.u16()?;
        let from = self.o;
        self.skip(n)?;
        Some(String::from_utf8_lossy(&self.d[from..self.o]).into_owned())
    }
    /// A number whose low two bits give its width (1, 2 or 4 bytes).
    fn count(&mut self) -> Option<usize> {
        let raw = match self.d.get(self.o)? & 3 {
            0 => self.u8()? as usize,
            1 => self.u16()?,
            2 => self.u32()? as usize,
            _ => return None,
        };
        Some(raw >> 2)
    }
}

/// The bytes of a number as `Cur::count` reads it.
fn count_bytes(n: usize) -> Vec<u8> {
    match n {
        0..=0x3F => vec![(n << 2) as u8],
        0x40..=0x3FFF => ((n << 2 | 1) as u16).to_le_bytes().to_vec(),
        _ => ((n << 2 | 2) as u32).to_le_bytes().to_vec(),
    }
}

/// The player's change record: where its counts of references and data bytes are, and both.
struct Record {
    refs_count_at: usize,
    data_count_at: usize,
    refs_at: usize,
    refs: Vec<u32>,
    data_at: usize,
    data_len: usize,
}

struct Frame {
    name: String,
    level: u32,
    place: String,
    played: String,
    xp: [f32; 2],
    version: String,
    /// The table of section offsets.
    table: usize,
    player: Record,
}

fn frame(b: &[u8]) -> Option<Frame> {
    if !b.starts_with(BODY_MAGIC) {
        return None;
    }
    let mut c = Cur { d: b, o: BODY_MAGIC.len() };
    let size = c.u32()? as usize;
    let header_end = c.o.checked_add(size)?;
    c.skip(4 + 1 + 4)?;
    let (name, level, place, played) = (c.text()?, c.u32()?, c.text()?, c.text()?);
    c.text()?;
    c.skip(2)?;
    let xp = [f32::from_bits(c.u32()?), f32::from_bits(c.u32()?)];
    let mut c = Cur { d: b, o: header_end.checked_add(1)? };
    let version = c.text()?;
    c.text()?;
    let plugins = c.u16()?;
    c.skip(2 + plugins)?;
    let table = c.o;
    let slot = |i: usize| Some(u32_at(b, table + 4 * i)? as usize);
    let mut ids = Cur { d: b, o: slot(0)? };
    let n = ids.u32()? as usize;
    let forms = b.get(ids.o..ids.o.checked_add(n.checked_mul(4)?)?)?;
    let form = |r: &[u8]| {
        let v = u32::from_be_bytes([0, r[0] & 0x3F, r[1], r[2]]);
        match r[0] >> 6 {
            0 => v.checked_sub(1).and_then(|i| u32_at(forms, 4 * i as usize)).unwrap_or(0),
            1 => v,
            _ => 0xFF00_0000 | v,
        }
    };
    let mut c = Cur { d: b, o: slot(4)? };
    for _ in 0..slot(9)? {
        let flags = c.u8()?;
        if flags & 1 != 0 {
            c.skip(1)?;
        }
        let id = form(b.get(c.o..c.o + 3)?);
        c.skip(3)?;
        if flags & 2 != 0 {
            c.skip(4)?;
        }
        let refs_count_at = c.o;
        let refs = if flags & 8 != 0 { c.count()? } else { 0 };
        let strings = if flags & 16 != 0 { c.count()? } else { 0 };
        let data_count_at = c.o;
        let data_len = if flags & 32 != 0 { c.count()? } else { 0 };
        let refs_at = c.o;
        c.skip(3 * refs + 2 * strings)?;
        let data_at = c.o;
        c.skip(data_len)?;
        if id == PLAYER && flags & 0x28 == 0x28 {
            let refs = b[refs_at..refs_at + 3 * refs].chunks_exact(3).map(form).collect();
            let player = Record { refs_count_at, data_count_at, refs_at, refs, data_at, data_len };
            return Some(Frame { name, level, place, played, xp, version, table, player });
        }
    }
    None
}

/// Skips one piece of extra data on a stack and returns how many references it has. Kinds with
/// an unknown layout give `None`, and the items are then not offered.
fn extra(c: &mut Cur) -> Option<usize> {
    Some(match c.u8()? {
        0x1A => 2,
        0x86 => 1,
        0x80 => {
            let n = c.count()?;
            c.skip(n.checked_mul(4)?)?;
            n
        }
        0x1F => {
            c.u8()?;
            2
        }
        0xEA => usize::from(c.u8()? == 0),
        0x9B => {
            c.u16()?;
            1
        }
        0x92 => {
            c.u32()?;
            1
        }
        0x2C | 0x9C => {
            c.u32()?;
            0
        }
        0x96 => match c.u8()? {
            0 => 0,
            0x8C => {
                c.u8()?;
                1
            }
            0x8E => {
                c.u8()?;
                2
            }
            0x10 => {
                c.u16()?;
                0
            }
            _ => return None,
        },
        // A weapon's or a suit's mods, three bits for each and a byte for each that is set.
        0x33 => {
            let kind = c.u8()?;
            if kind > 3 {
                return None;
            }
            if kind & 1 != 0 {
                c.u16()?;
            }
            if kind & 2 == 0 {
                return Some(0);
            }
            let n = c.count()?;
            let from = c.o;
            c.skip((3 * n).div_ceil(8))?;
            let bit = |i: usize| c.d[from + i / 8] >> (i % 8) & 1;
            let set = (0..n).filter(|m| (0..3).any(|k| bit(3 * m + k) == 1)).count();
            c.skip(set)?;
            n
        }
        _ => return None,
    })
}

/// One carried item: the place of its form among the record's references, and its stacks (where
/// each count is, and the count).
struct Item {
    reference: usize,
    stacks: Vec<(usize, i32)>,
}

struct Items {
    /// Where the number of items is, and where the list ends.
    count_at: usize,
    end: usize,
    /// The references used by the items, counted from the first item's.
    refs: usize,
    items: Vec<Item>,
}

fn read_items(b: &[u8], at: usize, end: usize) -> Option<Items> {
    let mut c = Cur { d: b.get(..end)?, o: at };
    let n = c.count()?;
    if n == 0 || n > 10_000 {
        return None;
    }
    let (mut items, mut refs) = (vec![], 0);
    for _ in 0..n {
        let reference = refs;
        refs += 1;
        let mut stacks = vec![];
        for _ in 0..c.count().filter(|s| (1..=1000).contains(s))? {
            for _ in 0..c.count().filter(|e| *e <= 32)? {
                refs += extra(&mut c)?;
            }
            let count = c.u32()? as i32;
            if count <= 0 {
                return None;
            }
            stacks.push((c.o - 4, count));
        }
        // Bit 6 marks the player's own items; the rest of the known flags fit one byte.
        if c.u32()? & 0xFFFF_FF40 != 0x40 {
            return None;
        }
        c.u8()?;
        items.push(Item { reference, stacks });
    }
    Some(Items { count_at: at, end: c.o, refs, items })
}

/// The player's item list, with its references counted from the start of the record's. The
/// list has no marker of its own: it's the longest run that reads as items, and it must line
/// up with the references, which name an item for each and go on with a fixed form.
fn find_items(b: &[u8], p: &Record) -> Option<Items> {
    let end = p.data_at + p.data_len;
    let mut found: Vec<Items> = (p.data_at + 0x20..end.min(p.data_at + 0x1000)).filter_map(|at| read_items(b, at, end)).collect();
    found.sort_by_key(|l| std::cmp::Reverse(l.items.len()));
    found.truncate(8);
    found.into_iter().find_map(|mut l| {
        let first = first_reference(&l, &p.refs)?;
        l.items.iter_mut().for_each(|i| i.reference += first);
        l.refs += first;
        Some(l)
    })
}

fn first_reference(l: &Items, refs: &[u32]) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None;
    let mut tie = false;
    for first in 2..refs.len().checked_sub(l.refs)? {
        if !refs[first + l.refs..].iter().take(3).any(|r| *r == AFTER_ITEMS) {
            continue;
        }
        let mut seen = HashSet::new();
        let mut wrong = 0;
        for i in &l.items {
            if wrong * 4 > l.items.len() {
                break;
            }
            let form = refs[first + i.reference];
            if NOT_ITEMS.contains(&form) || !seen.insert(form) || (form < 0x0100_0000 && !names().contains_key(&form)) {
                wrong += 1;
            }
        }
        if wrong * 4 > l.items.len() {
            continue;
        }
        tie |= best.is_some_and(|b| b.0 == wrong);
        if best.is_none_or(|b| wrong < b.0) {
            best = Some((wrong, first));
            tie = false;
        }
    }
    best.filter(|_| !tie).map(|(_, first)| first)
}

struct Named {
    name: &'static str,
    group: &'static str,
    /// The count may be changed; the item may be added.
    edit: bool,
    add: bool,
}

/// The base game's items by form id: `form id, name, group letter, flags`.
fn names() -> &'static HashMap<u32, Named> {
    static NAMES: OnceLock<HashMap<u32, Named>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut map = HashMap::new();
        for line in crate::packed_text!("fmt/data/starfield_items.tsv").lines() {
            let mut f = line.split('\t');
            let (Some(id), Some(name), Some(group)) = (f.next().and_then(|i| u32::from_str_radix(i, 16).ok()), f.next(), f.next()) else { continue };
            let flags = f.next().unwrap_or("");
            let group = match group {
                "W" => "Weapons",
                "S" => "Apparel",
                "A" => "Ammo",
                "D" => "Aid",
                "F" => "Food and drink",
                "R" => "Resources",
                "B" => "Books",
                "K" => "Keys",
                "Q" => "Quest items",
                _ => "Misc",
            };
            map.insert(id, Named { name, group, edit: flags.contains(['e', 'a']), add: flags.contains('a') });
        }
        map
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let body = unpack(d).ok_or("the save's chunks don't unpack")?;
    let f = frame(&body).ok_or("the player's record wasn't found")?;
    let mut b = Builder::new(&body);
    b.info(&["Character", "Name"], f.name.as_str());
    b.info(&["Character", "Level"], f.level);
    b.info(&["Character", "Place"], f.place.as_str());
    b.info(&["Character", "Play time"], play_time(&f.played));
    b.info(&["Character", "Experience"], f.xp[0].round() as i64);
    b.info(&["Character", "Experience for the next level"], f.xp[1].round() as i64);
    b.info(&["Character", "Game version"], f.version.as_str());
    if let Some(l) = find_items(&body, &f.player) {
        list_items(&mut b, &l, &f.player.refs);
    }
    b.inside(d, put);
    Ok(b.finish_with(KIND, Checksum::None, Some(add)))
}

/// `0d.5h.6m.0 days.5 hours.6 minutes` as `0d 5h 6m`.
fn play_time(t: &str) -> String {
    t.split('.').take(3).collect::<Vec<_>>().join(" ")
}

fn list_items(b: &mut Builder, l: &Items, refs: &[u32]) {
    let mut taken: HashMap<(&str, String), usize> = HashMap::new();
    let mut carried = HashSet::new();
    for item in &l.items {
        let form = refs[item.reference];
        carried.insert(form);
        let named = names().get(&form);
        let (group, name) = named.map_or_else(|| ("Other", format!("Item {form:08X}")), |n| (n.group, n.name.to_string()));
        let n = taken.entry((group, name.clone())).and_modify(|n| *n += 1).or_insert(1);
        let key = if *n > 1 { format!("{name} ({n})") } else { name };
        let path = match form {
            CREDITS => vec!["Character", "Credits"],
            DIGIPICK => vec!["Character", "Digipicks"],
            _ => vec!["Items", group, &key],
        };
        match item.stacks[..] {
            [(at, _)] if named.is_some_and(|n| n.edit) => {
                b.ranged(&path, at, Kind::I32, 1, MONEY_MAX);
            }
            _ => b.info(&path, item.stacks.iter().map(|s| i64::from(s.1)).sum::<i64>()),
        }
    }
    for (form, path, max) in [(CREDITS, "Credits", MONEY_MAX), (DIGIPICK, "Digipicks", ADD_MAX)] {
        if !carried.contains(&form) {
            b.count(&["Character", path], 0, 0, max, format!("{form:X}"));
        }
    }
    let have: HashSet<&str> = carried.iter().filter_map(|f| names().get(f)).map(|n| n.name).collect();
    let mut list: Vec<(&u32, &Named)> = names().iter().filter(|(_, n)| n.add && !have.contains(n.name)).collect();
    list.sort_by_key(|(id, _)| **id);
    for (id, n) in list {
        b.count(&["Add items", n.group, n.name], 0, 0, ADD_MAX, format!("{id:X}"));
    }
}

/// Puts the chosen items at the end of the player's list, one plain stack each, and their forms
/// after the last item's references. What lies behind the record moves along: the section
/// offsets, and the places of the two tables at the end of the file.
fn add(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    const LOST: &str = "the item list wasn't found";
    let mut new = vec![];
    for (tag, v) in chosen {
        let form = u32::from_str_radix(tag, 16).ok().filter(|f| *f < 0x40_0000).ok_or("not a form id")?;
        let count: i32 = v.parse().map_err(|_| "expected a whole number")?;
        if count > 0 {
            new.push((form, count));
        }
    }
    if new.is_empty() {
        return Ok(());
    }
    let f = frame(out).ok_or(LOST)?;
    let p = &f.player;
    let l = find_items(out, p).ok_or(LOST)?;
    let ends = end_tables(out, f.table).ok_or("the tables at the end of the save weren't found")?;

    let mut refs = vec![];
    let mut stacks = vec![];
    for (form, count) in &new {
        // The top two bits say how the form is written; 1 is a form of the base game.
        refs.extend(&(form | 0x40_0000).to_be_bytes()[1..]);
        stacks.extend([count_bytes(1), count_bytes(0), count.to_le_bytes().to_vec(), 0x40u32.to_le_bytes().to_vec(), vec![0xFE]].concat());
    }
    let width = |at: usize| [1, 2, 4, 4][(out[at] & 3) as usize];
    let items = count_bytes(l.items.len() + new.len());
    let data_len = p.data_len + stacks.len() + items.len() - width(l.count_at);
    let mut edits = [
        (p.refs_count_at, width(p.refs_count_at), count_bytes(p.refs.len() + new.len())),
        (p.data_count_at, width(p.data_count_at), count_bytes(data_len)),
        (p.refs_at + 3 * l.refs, 0, refs),
        (l.count_at, width(l.count_at), items),
        (l.end, 0, stacks),
    ];
    let grow = edits.iter().map(|(_, old, new)| new.len() as i64 - *old as i64).sum::<i64>();
    let mut moved: Vec<usize> = [0, 1, 2, 3, 4, 5, 11].iter().map(|i| f.table + 4 * i).collect();
    moved.extend(ends);
    for at in moved {
        let v = u32_at(out, at).ok_or(LOST)?;
        if v as usize > p.refs_count_at {
            let v = u32::try_from(i64::from(v) + grow).map_err(|_| "the save is too large")?;
            out[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    // The last place first, so the earlier ones stay where they were found.
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    for (at, old, new) in edits {
        out.splice(at..at + old, new);
    }
    let again = frame(out).and_then(|f| find_items(out, &f.player).map(|l| l.items.len()));
    if again != Some(l.items.len() + new.len()) {
        return Err("the items couldn't be added to this save".into());
    }
    Ok(())
}

/// Where the first section of global data keeps the places of the string table (its type 0) and
/// the table after it (type 2). Type 1 lies between them.
fn end_tables(b: &[u8], table: usize) -> Option<[usize; 2]> {
    let mut c = Cur { d: b, o: u32_at(b, table + 8)? as usize };
    let mut last = u32_at(b, table + 44)? as usize;
    let mut place = |c: &mut Cur| {
        let v = c.u32()? as usize;
        let ok = v > last && v <= b.len();
        last = v;
        ok.then_some(c.o - 4)
    };
    if c.u32()? != 0 {
        return None;
    }
    let strings = place(&mut c)?;
    if c.u32()? != 1 {
        return None;
    }
    let n = c.count()?;
    c.skip(2 * n)?;
    let size = c.u32()? as usize;
    c.skip(size)?;
    if c.u32()? != 2 {
        return None;
    }
    Some([strings, place(&mut c)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u16).to_le_bytes()[..], s.as_bytes()].concat()
    }

    /// A small save: two change records, the second the player's with credits, iron, a weapon
    /// with two mods, and ammo in two stacks.
    fn body() -> Vec<u8> {
        let iron = *names().iter().find(|(_, n)| n.name == "Iron" && n.add).unwrap().0;
        let ammo = *names().iter().find(|(_, n)| n.name == "3kV LZR Cartridge").unwrap().0;
        let gun = *names().iter().find(|(_, n)| n.group == "Weapons").unwrap().0;
        let stack = |extras: &[&[u8]], n: i32| [count_bytes(extras.len()), extras.concat(), n.to_le_bytes().to_vec()].concat();
        let tail = [0x40, 0, 0, 0, 0xFE];
        let mut data = vec![0xFF; 0x40];
        data.extend(count_bytes(4));
        for stacks in [vec![stack(&[], 1200)], vec![stack(&[&[0x9B, 5, 0]], 7)], vec![stack(&[&[0x33, 3, 9, 0, 8, 0b001010, 0xAA, 0xBB], &[0x1A]], 1)], vec![stack(&[], 30), stack(&[], 12)]] {
            data.extend(count_bytes(stacks.len()));
            data.extend(stacks.concat());
            data.extend(tail);
        }
        data.extend([0x68, 0, 0]);
        let game = |f: u32| (f | 0x40_0000).to_be_bytes()[1..].to_vec();
        let refs = [game(0x99), game(PLAYER), game(0x51), game(CREDITS), game(iron), vec![0, 0, 1], game(gun), game(0x61), game(0x62), game(0x63), game(0x64), game(ammo), game(AFTER_ITEMS), game(0x2BF)];
        let mut records = [&[0x20, 0x40, 0, 0x99][..], &count_bytes(3), &[1, 2, 3]].concat();
        records.extend([0x2A, 0x40, 0, 0x14, 1, 0, 0, 0]);
        records.extend(count_bytes(refs.len()));
        records.extend(count_bytes(data.len()));
        records.extend(refs.concat());
        records.extend(data);

        let mut b = BODY_MAGIC.to_vec();
        let head = [vec![27, 0, 0, 0, 153, 1, 0, 0, 0], text("Player"), vec![9, 0, 0, 0], text("New Atlantis"), text("1d.2h.3m.1 days.2 hours.3 minutes"), text("HumanRace"), vec![0, 0], 305f32.to_le_bytes().to_vec(), 350f32.to_le_bytes().to_vec(), vec![0; 8]].concat();
        b.extend((head.len() as u32).to_le_bytes());
        b.extend(head);
        b.push(1);
        b.extend([text("1.16.236.0"), text("1.16.236.0"), vec![4, 0, 0, 0], vec![0; 4]].concat());
        let table = b.len();
        b.extend([0; 100]);
        let set = |b: &mut Vec<u8>, i: usize, v: usize| b[table + 4 * i..table + 4 * i + 4].copy_from_slice(&(v as u32).to_le_bytes());
        let at = b.len();
        set(&mut b, 2, at);
        // Global data 1: type 0, type 1 with one string index and two bytes, type 2.
        b.extend([&[0; 8][..], &[1, 0, 0, 0, 4, 7, 0, 2, 0, 0, 0, 0xEE, 0xEE, 2, 0, 0, 0, 0, 0, 0, 0]].concat());
        for (i, part) in [(3, vec![100, 0, 0, 0]), (4, records), (5, vec![0xE8, 3, 0, 0]), (0, [&1u32.to_le_bytes()[..], &0x70u32.to_le_bytes()].concat()), (1, vec![0; 8]), (11, vec![4, 0, 4, 4])] {
            let at = b.len();
            set(&mut b, i, at);
            b.extend(part);
        }
        set(&mut b, 9, 2);
        let strings = b.len() as u32;
        b[at + 4..at + 8].copy_from_slice(&strings.to_le_bytes());
        b.extend([1, 0, 0]);
        let last = b.len() as u32;
        b[at + 25..at + 29].copy_from_slice(&last.to_le_bytes());
        b.extend([5; 6]);
        b
    }

    fn save() -> Vec<u8> {
        let mut outer = vec![0; 0x50];
        outer[..4].copy_from_slice(MAGIC);
        outer[4] = 1;
        outer[0x30..0x34].copy_from_slice(&(CHUNK as u32).to_le_bytes());
        outer[0x38] = 16;
        outer[0x44..0x48].copy_from_slice(b"ZIP ");
        outer[0x20] = 1;
        outer[0x18..0x20].copy_from_slice(&0x50u64.to_le_bytes());
        outer[8] = SIZES_AT as u8;
        pack(&outer, &body()).unwrap()
    }

    #[test]
    fn reads_and_changes_counts() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        let at = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
        assert_eq!(at(&doc, "/Character/Play time"), Some("1d 2h 3m".into()));
        assert_eq!(at(&doc, "/Character/Credits"), Some(1200.into()));
        assert_eq!(at(&doc, "/Character/Digipicks"), Some(0.into()));
        assert_eq!(at(&doc, "/Items/Resources/Iron"), Some(7.into()));
        // Two stacks of one item are shown as their sum.
        assert_eq!(at(&doc, "/Items/Ammo/3kV LZR Cartridge"), Some(42.into()));
        assert!(!doc.editable.contains_key("/Items/Ammo/3kV LZR Cartridge"));
        assert_eq!(doc.view["Items"]["Weapons"].as_object().unwrap().len(), 1);
        assert!(at(&doc, "/Add items/Resources/Iron").is_none());
        assert_eq!(doc.to_bytes().unwrap(), d);
        // The table of one size ends at 0x4C, and the filler ends on the boundary.
        assert_eq!(d[0x4C..0x50], *b"ing\0");
        assert!(FILLER.starts_with(&d[0x50 + u32_at(&d, SIZES_AT).unwrap() as usize..]));
        doc.set("/Character/Credits", 5000.into()).unwrap();
        doc.set("/Items/Resources/Iron", 90.into()).unwrap();
        assert!(doc.set("/Items/Resources/Iron", 0.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(unpack(&out).unwrap().len(), body().len());
        assert!(doc.agrees_with(&parse(&out).unwrap()));
    }

    #[test]
    fn adds_items_and_moves_the_sections() {
        let mut doc = parse(&save()).unwrap();
        let all: Vec<String> = doc.editable.keys().filter(|k| k.starts_with("/Add items/")).take(70).cloned().collect();
        for k in &all {
            doc.set(k, 3.into()).unwrap();
        }
        doc.set("/Character/Digipicks", 25.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert!(doc.agrees_with(&again));
        for k in &all {
            assert_eq!(again.view.pointer(&k.replacen("/Add items", "/Items", 1)), Some(&Value::from(3)), "{k}");
        }
        assert_eq!(again.view.pointer("/Character/Digipicks"), Some(&25.into()));
        assert_eq!(again.view.pointer("/Items/Resources/Iron"), Some(&7.into()));
        // Every section is where the table says, with the bytes it had.
        let (a, b) = (body(), unpack(&out).unwrap());
        let (fa, fb) = (frame(&a).unwrap(), frame(&b).unwrap());
        for i in [0, 1, 2, 3, 5, 11] {
            let (x, y) = (u32_at(&a, fa.table + 4 * i).unwrap() as usize, u32_at(&b, fb.table + 4 * i).unwrap() as usize);
            assert_eq!(a[x..x + 4], b[y..y + 4], "section {i}");
        }
        for (x, y) in end_tables(&a, fa.table).unwrap().into_iter().zip(end_tables(&b, fb.table).unwrap()) {
            let (x, y) = (u32_at(&a, x).unwrap() as usize, u32_at(&b, y).unwrap() as usize);
            assert_eq!(a[x..], b[y..]);
        }
    }

    #[test]
    fn broken_files_are_refused() {
        let d = save();
        for n in (0..d.len()).step_by(7) {
            let _ = parse(&d[..n]);
        }
        let b = body();
        for i in 0..b.len() {
            let mut c = b.clone();
            c[i] ^= 0xFF;
            if let Some(f) = frame(&c) {
                let _ = find_items(&c, &f.player);
            }
        }
    }

    /// Research aid: SAVE_EDITOR_SFS = saves separated by `|`. Each must read, write back byte
    /// for byte, and take a change of every count and a new item of every kind.
    #[test]
    #[ignore]
    fn real_files() {
        for path in std::env::var("SAVE_EDITOR_SFS").unwrap().split('|') {
            let d = std::fs::read(path).unwrap();
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            println!("{path}\n  {}", doc.view["Character"]);
            for (g, v) in doc.view["Items"].as_object().into_iter().flatten() {
                println!("  {g}: {v}");
            }
            let keys: Vec<String> = doc.editable.keys().cloned().collect();
            for k in &keys {
                let v = doc.view.pointer(k).unwrap().as_i64().unwrap();
                doc.set(k, Value::from(v + 5)).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            assert!(doc.agrees_with(&parse(&out).unwrap()));
            println!("  {} values changed, {} to {} bytes", keys.len(), d.len(), out.len());
            if let Ok(to) = std::env::var("SAVE_EDITOR_OUT") {
                std::fs::write(format!("{to}/{}", path.rsplit('/').next().unwrap()), out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &save(), 30);
    }
}
