//! Dragon Age: Inquisition (PC) `.DAS` saves.
//!
//! Outer layout is the one Mass Effect: Andromeda uses (see `mea`): "FBCHUNKS", u16 version 1,
//! u32 header length, u32 data length, then the two blocks, each starting with a CRC-32 of the
//! rest. The header block holds (DJB name hash, big-endian u16 length, text) entries. The data
//! block is a bitstream, here with the highest bit first, and every section starts with its
//! length in bits. The party's agents sit in the "agent entity" one after another: the third
//! holds the story flags (gold, influence and power are whole numbers in there), the eleventh
//! the inventory and one snapshot per party member.
//!
//! Items are known by the DJB hash of their asset path in lower case; stacks keep their count
//! and the most they hold in one byte each. A snapshot is a "FB\0SAVE\n" blob that ends its
//! character with a list of (stat hash, float) records, experience and ability points included.
//!
//! Adding an item moves everything behind it, so the section lengths around it and the bit
//! positions kept in the agent tables are written again.
//!
//! Section layout ported from Jappi88's Dragon-Age-Inquisition-Save-Format (GPL-3.0).

use super::fields::{Builder, Checksum};
use super::mea::{blocks, crc32, CRC_SEED};
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::sync::OnceLock;

pub const KIND: &str = "Dragon Age: Inquisition save";

const HEADER_MAGIC: &[u8; 8] = b"FBHEADER";
/// "FB\0SAVE\n" as a big-endian u64.
const SAVE_MAGIC: u64 = 0x4642_0053_4156_450A;
/// Asset type every item id is paired with.
const ITEM_TYPE: u32 = 0x242C_A1B4;
/// Item record version that can be written (the one every current save uses).
const ITEM_VERSION: u64 = 11;
/// The most one stack holds, as every record of these items says.
pub const STACK: i64 = 99;

const EXPERIENCE: u32 = djb_low("DA3/Combat/Stats/Stat_Experience");
const ABILITY_POINTS: u32 = djb_low("DA3/Combat/Stats/Stat_Points_Ability");

pub const INQUISITION: &str = "Inquisition";
pub const PARTY: &str = "Party";
pub const INVENTORY: &str = "Inventory";
pub const ADD: &str = "Add materials";

/// Item groups in the order they are shown.
pub const GROUPS: &[&str] = &[
    "Metal", "Leather", "Cloth", "Herbs", "Rune and tonic ingredients", "Masterwork materials", "Research and requisition items", "Valuables",
];
/// The groups that are crafting materials.
pub const MATERIALS: &[&str] = &["Metal", "Leather", "Cloth", "Herbs", "Rune and tonic ingredients", "Masterwork materials"];

/// Party member ids, by the gear made for one companion that each of them wears.
pub const MEMBERS: &[&str] = &["Inquisitor", "Cassandra", "Sera", "Dorian", "Blackwall", "Cole", "Vivienne", "Solas", "Varric", "Iron Bull"];

/// Story numbers: flag id as stored, name, highest value offered.
const NUMBERS: &[([u8; 16], &str, i64)] = &[
    ([0x54, 0xCF, 0xA2, 0x69, 0xFA, 0xEE, 0x88, 0x46, 0x9D, 0xED, 0xA7, 0x94, 0xCB, 0xC5, 0x03, 0x4F], "Gold", 9_999_999),
    ([0xDA, 0xF3, 0x9D, 0xC1, 0x6F, 0x51, 0xB2, 0x45, 0x82, 0x74, 0x9F, 0xE6, 0x33, 0x92, 0x03, 0xA8], "Power", 9_999),
    ([0x74, 0x40, 0x41, 0xE3, 0xE2, 0xD6, 0x61, 0x4F, 0x81, 0xAC, 0x93, 0xD8, 0x46, 0xAE, 0x03, 0x85], "Influence", 9_999_999),
    ([0x12, 0xCC, 0x1F, 0x98, 0x6F, 0x63, 0x5A, 0x4C, 0xAB, 0x38, 0xDF, 0xC6, 0xCB, 0x39, 0x03, 0x93], "Perk points", 999),
    ([0xAB, 0x1E, 0x9A, 0x19, 0xEA, 0x75, 0x6F, 0x4F, 0x9C, 0xC7, 0xA7, 0x70, 0x80, 0xC0, 0x03, 0xA3], "Shards", 999),
    ([0xC3, 0x94, 0x7C, 0xF6, 0xCB, 0x44, 0xEA, 0x4E, 0xB4, 0x2B, 0xEA, 0xB3, 0xF2, 0x83, 0x03, 0x59], "Inventory slots", 999),
];

/// The labels of the screen that come from here, for the translations.
pub fn labels() -> Vec<&'static str> {
    NUMBERS.iter().map(|n| n.1).chain(GROUPS.iter().copied()).collect()
}

const fn djb_low(s: &str) -> u32 {
    let b = s.as_bytes();
    let (mut h, mut i) = (5381u32, 0);
    while i < b.len() {
        h = h.wrapping_mul(33) ^ b[i].to_ascii_lowercase() as u32;
        i += 1;
    }
    h
}

struct ItemKind {
    group: &'static str,
    name: &'static str,
    id: u32,
    text: u32,
    /// Plain stacks (133 bits); the masterwork ones carry five more bits per record.
    plain: bool,
}

fn item_kinds() -> &'static Vec<ItemKind> {
    static T: OnceLock<Vec<ItemKind>> = OnceLock::new();
    T.get_or_init(|| {
        crate::packed_text!("fmt/data/dai_items.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .filter_map(|l| {
                let mut c = l.split('\t');
                let (group, name) = (c.next()?, c.next()?);
                let id = u32::from_str_radix(c.next()?, 16).ok()?;
                Some(ItemKind { group, name, id, text: c.next()?.parse().ok()?, plain: c.next()? == "133" })
            })
            .collect()
    })
}

fn kind_of(id: u32) -> Option<&'static ItemKind> {
    static M: OnceLock<HashMap<u32, usize>> = OnceLock::new();
    let k = item_kinds();
    M.get_or_init(|| k.iter().enumerate().map(|(i, x)| (x.id, i)).collect()).get(&id).map(|i| &k[*i])
}

pub fn looks(d: &[u8]) -> bool {
    super::mea::looks(d) && d.get(22..30) == Some(HEADER_MAGIC.as_slice())
}

// ------------------------------------------------------------------ bits, highest first

fn get(d: &[u8], at: usize, width: usize) -> u64 {
    (at..at + width).fold(0, |v, i| v << 1 | u64::from(d[i / 8] >> (7 - i % 8) & 1))
}

fn put(d: &mut [u8], at: usize, width: usize, v: u64) {
    for i in 0..width {
        let (byte, bit) = ((at + i) / 8, 7 - (at + i) % 8);
        d[byte] = d[byte] & !(1 << bit) | ((v >> (width - 1 - i) & 1) as u8) << bit;
    }
}

struct Bits<'a> {
    d: &'a [u8],
    p: usize,
    end: usize,
}

impl Bits<'_> {
    fn u(&mut self, n: usize) -> Result<u64, String> {
        let at = self.p;
        self.skip(n)?;
        Ok(get(self.d, at, n))
    }
    fn skip(&mut self, n: usize) -> Result<(), String> {
        match self.p.checked_add(n) {
            Some(e) if e <= self.end => self.p = e,
            _ => return Err(problem!(CutOff, "the save ends too soon").into()),
        }
        Ok(())
    }
    fn text(&mut self) -> Result<(), String> {
        let n = self.u(16)? as usize;
        self.skip(n * 8)
    }
    /// A section with an `n`-bit length in front: returns where it ends.
    fn frame(&mut self, n: usize) -> Result<usize, String> {
        let l = self.u(n)? as usize;
        match self.p.checked_add(l) {
            Some(e) if e <= self.end => Ok(e),
            _ => Err(problem!(CutOff, "a section runs past the end of the save").into()),
        }
    }
    /// An asset reference: (type, id), or None for an empty one.
    fn asset(&mut self) -> Result<Option<(u32, u32)>, String> {
        if self.u(1)? == 1 {
            return Ok(None);
        }
        let a = (self.u(32)? as u32, self.u(32)? as u32);
        if self.u(1)? == 0 {
            self.skip(128)?;
        }
        Ok(Some(a))
    }
}

// ------------------------------------------------------------------ the walk

struct Stack {
    id: u32,
    /// Bit position of the count; the most the stack holds follows it.
    at: usize,
}

struct Member {
    id: u32,
    /// Bit positions of the experience and the unspent ability points (floats).
    experience: Option<usize>,
    points: Option<usize>,
}

/// What has to change when bits are put into the inventory.
struct Room {
    /// Where a new item goes.
    at: usize,
    /// Bit position of the item count (16 bits).
    count: usize,
    /// Section lengths around the inventory: bit position and width.
    lengths: Vec<(usize, usize)>,
    /// Places that hold a bit position in the data block (26 bits each).
    pointers: Vec<usize>,
    /// Where the data ends; only the padding to a whole byte follows.
    used: usize,
}

struct Walk {
    /// Story number name index in `NUMBERS`, bit position.
    numbers: Vec<(usize, usize)>,
    stacks: Vec<Stack>,
    members: Vec<Member>,
    room: Option<Room>,
}

/// Bit positions here count from the start of the file.
fn walk(d: &[u8]) -> Result<Walk, String> {
    let (_, (ds, dl)) = blocks(d).ok_or(problem!(OtherFile, "not a Dragon Age: Inquisition save"))?;
    let base = (ds + 4) * 8;
    let mut r = Bits { d, p: base, end: (ds + dl) * 8 };
    if r.u(64)? != SAVE_MAGIC {
        return Err(problem!(OtherFile, "not a Dragon Age: Inquisition save (data magic)").into());
    }
    r.skip(1 + 64)?; // time saved
    r.text()?; // file name
    let (game, version) = (r.u(16)?, r.u(16)?);
    if game != 3 || version != 17 {
        return Err(problem!(Version, "this version of the save isn't supported").into());
    }
    r.skip(16 + 16 + 32)?;
    r.text()?; // level
    r.skip(32)?; // difficulty
    for _ in 0..r.u(16)? {
        r.text()?; // bundles
    }
    for _ in 0..r.u(16)? {
        r.skip(24)?; // inclusions
        r.text()?;
        r.text()?;
    }
    for _ in 0..r.u(12)? {
        r.p = r.frame(24)?; // sub-levels
    }
    r.skip(128 + 20)?;
    let entity = r.u(16)?;
    if entity != 9 {
        return Err(problem!(Version, "this version of the save isn't supported").into());
    }
    r.skip(16 + 1)?;
    let mut pointers = vec![r.p, r.p + 26];
    let (agents_at, client_at) = (r.u(26)? as usize, r.u(26)? as usize);
    r.p = r.frame(32)?; // entity data
    let here = r.p - base;
    r.p = r.frame(6)?;
    if r.u(26)? as usize != here {
        return Err(problem!(Layout, "the save's agent data isn't where it should be").into());
    }
    let bulk_len = r.p;
    let bulk_end = r.frame(32)?;
    // Twelve agents in a row; five of them have a second length in front.
    let mut parts = vec![];
    for doubled in [true, true, true, false, false, true, true, false, false, false, true, false] {
        let outer = r.p;
        if doubled {
            r.skip(24)?;
        }
        let inner = r.p;
        let end = r.frame(24)?;
        if doubled && get(d, outer, 24) as usize != end - inner {
            return Err(problem!(Damaged, "an agent isn't the length it says").into());
        }
        parts.push((outer, inner, end));
        r.p = end;
    }
    if r.p != bulk_end {
        return Err(problem!(Damaged, "the agent data isn't the length it says").into());
    }
    for _ in 0..r.u(4)? {
        r.skip(8)?;
        for _ in 0..5 {
            pointers.push(r.p);
            r.skip(26)?;
        }
    }
    let e = r.frame(24)?; // entity lookup tables: id, then two positions that may be left out
    for _ in 0..r.u(16)? {
        r.skip(32)?;
        for _ in 0..2 {
            if r.u(1)? == 1 {
                pointers.push(r.p);
                r.skip(26)?;
            }
        }
    }
    r.p = e;
    if r.p - base != agents_at {
        return Err(problem!(Layout, "the save's agent list isn't where it should be").into());
    }
    r.p = r.frame(24)?;
    if r.p - base != client_at {
        return Err(problem!(Layout, "the save's client data isn't where it should be").into());
    }
    let used = r.frame(32)?;
    let padded = r.end - used < 8 && get(d, used, r.end - used) == 0;

    let numbers = story_numbers(&mut Bits { d, p: parts[2].1 + 48, end: parts[2].2 })?;
    let (outer, inner, end) = parts[10];
    let mut q = Bits { d, p: inner + 24, end };
    let manager = q.p;
    let manager_end = q.frame(24)?;
    let (mut stacks, mut room) = (vec![], None);
    if q.u(1)? == 1 {
        let list = q.p;
        let list_end = q.frame(24)?;
        let count = q.p;
        let mut current = true;
        for _ in 0..q.u(16)? {
            let e = q.frame(24)?;
            if e > list_end {
                return Err(problem!(CutOff, "an item runs past the inventory").into());
            }
            let (version, stack) = item(&mut q, e)?;
            current &= version == ITEM_VERSION;
            stacks.extend(stack);
            q.p = e;
        }
        if q.p != list_end {
            return Err(problem!(Damaged, "the inventory isn't the length it says").into());
        }
        if current && padded {
            room = Some(Room { at: list_end, count, lengths: vec![(bulk_len, 32), (outer, 24), (inner, 24), (manager, 24), (list, 24)], pointers, used });
        }
    }
    q.p = manager_end;
    let caches_end = q.frame(24)?;
    // Saves from an older version of the game keep the party another way: leave it out then.
    let members = party(d, &mut q, caches_end).unwrap_or_default();
    Ok(Walk { numbers, stacks, members, room })
}

fn party(d: &[u8], q: &mut Bits, end: usize) -> Result<Vec<Member>, String> {
    let mut members = vec![];
    for _ in 0..q.u(16)? {
        let id = q.u(32)? as u32;
        let len = q.u(32)? as usize;
        let start = q.p;
        q.skip(len.saturating_mul(8))?;
        members.push(member(d, id, start, q.p));
    }
    if q.p != end {
        return Err(problem!(Damaged, "the party isn't the length it says").into());
    }
    Ok(members)
}

/// Reads one item's record up to its count: its version, and the stack when it is one.
fn item(q: &mut Bits, end: usize) -> Result<(u64, Option<Stack>), String> {
    let start = q.p;
    let version = q.u(16)?;
    let asset = q.asset()?;
    if version < 9 {
        return Ok((version, None));
    }
    q.skip(3 + 32)?;
    // Longer records are gear, with stats before the count; shorter ones have no count.
    if end - start > 138 || q.p + 16 > end {
        return Ok((version, None));
    }
    let stack = asset.filter(|(t, _)| *t == ITEM_TYPE).map(|(_, id)| Stack { id, at: q.p });
    Ok((version, stack))
}

fn story_numbers(q: &mut Bits) -> Result<Vec<(usize, usize)>, String> {
    let version = q.u(16)?;
    if version != 2 {
        return Ok(vec![]);
    }
    q.text()?;
    for _ in 0..2 {
        let n = q.u(16)? as usize;
        q.skip(n * 128)?;
    }
    let mut out = vec![];
    for _ in 0..q.u(16)? {
        let (hi, lo) = (q.u(64)?, q.u(64)?);
        let id = (u128::from(hi) << 64 | u128::from(lo)).to_be_bytes();
        if let Some(i) = NUMBERS.iter().position(|(g, ..)| *g == id) {
            out.push((i, q.p));
        }
        q.skip(32)?;
    }
    Ok(out)
}

/// Finds the stat list in a member's snapshot: records of 76 bits, `0b000_1000_0100`, the stat's
/// id, a set bit and the value as a float.
fn member(d: &[u8], id: u32, start: usize, end: usize) -> Member {
    const LEAD: u64 = 0b000_1000_0100;
    const RECORD: usize = 76;
    let mut m = Member { id, experience: None, points: None };
    // The lead, the id and the set bit of the experience record, looked for at every bit.
    let want = LEAD << 33 | u64::from(EXPERIENCE) << 1 | 1;
    let mask = (1u64 << 44) - 1;
    let mut seen = 0u64;
    let mut found = None;
    for p in start..end {
        seen = seen << 1 | u64::from(d[p / 8] >> (7 - p % 8) & 1);
        if p + 1 - start >= 44 && seen & mask == want {
            if found.is_some() {
                return m; // more than one: not sure which
            }
            found = Some(p + 1 - 44);
        }
    }
    let Some(at) = found.filter(|at| at + RECORD <= end) else { return m };
    m.experience = Some(at + 44);
    let is_record = |p: usize| get(d, p, 11) == LEAD && get(d, p + 43, 1) == 1;
    let stat = |p: usize| get(d, p + 11, 32) as u32;
    let mut p = at;
    while p >= start + RECORD && is_record(p - RECORD) {
        p -= RECORD;
    }
    while p + RECORD <= end && is_record(p) {
        if stat(p) == ABILITY_POINTS {
            m.points = Some(p + 44);
        }
        p += RECORD;
    }
    m
}

/// The header's (name hash, text) entries.
fn header(d: &[u8]) -> HashMap<u32, String> {
    let mut out = HashMap::new();
    let Some(((ms, ml), _)) = blocks(d) else { return out };
    let m = &d[ms + 4..ms + ml];
    let mut p = 14;
    while let Some(h) = m.get(p..p + 6) {
        let len = usize::from(u16::from_be_bytes([h[4], h[5]]));
        let Some(v) = m.get(p + 6..p + 6 + len) else { break };
        out.insert(u32::from_be_bytes([h[0], h[1], h[2], h[3]]), String::from_utf8_lossy(v).into_owned());
        p += 6 + len;
    }
    out
}

// ------------------------------------------------------------------ view

fn float(d: &[u8], at: usize) -> Option<i64> {
    let v = f32::from_bits(get(d, at, 32) as u32);
    (v.is_finite() && (0.0..1e9).contains(&v)).then_some(v as i64)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (header_block, data_block) = blocks(d).ok_or(problem!(OtherFile, "not a Dragon Age: Inquisition save"))?;
    for (s, l) in [header_block, data_block] {
        if u32::from_le_bytes(d[s..s + 4].try_into().unwrap()) != crc32(&d[s + 4..s + l], CRC_SEED) {
            return Err(problem!(Checksum, "the save's checksum is wrong (damaged file?)").into());
        }
    }
    let w = walk(d)?;
    let mut b = Builder::new(d);
    let h = header(d);
    if let Some(v) = h.get(&0x9279_6772) {
        b.info(&["Save", "Name"], v.clone());
    }
    if let Some(v) = h.get(&0xE1CA_2F03).and_then(|v| v.parse::<i64>().ok()) {
        b.info(&["Save", "Level (load screen)"], v);
    }
    if let Some(v) = h.get(&0x9A83_2D89) {
        b.info(&["Save", "Location"], v.rsplit('/').next().unwrap_or_default().replace('_', " "));
    }
    for (i, (_, name, hi)) in NUMBERS.iter().enumerate() {
        if let Some((_, at)) = w.numbers.iter().find(|(n, _)| *n == i) {
            let v = i64::from(get(d, *at, 32) as u32 as i32);
            b.count(&[INQUISITION, name], v, 0, v.max(*hi), format!("i{at}"));
        }
    }
    for m in &w.members {
        let Some(name) = MEMBERS.get(m.id as usize) else { continue };
        // The highest level needs about 850,000.
        for (key, at, hi) in [("Experience", m.experience, 999_999), ("Ability points", m.points, 99)] {
            if let Some((at, v)) = at.and_then(|at| Some((at, float(d, at)?))) {
                b.count(&[PARTY, name, key], v, 0, v.max(hi), format!("f{at}"));
            }
        }
    }
    let mut stacks: Vec<(&ItemKind, usize)> = w.stacks.iter().filter_map(|s| Some((kind_of(s.id)?, s.at))).collect();
    let order = |g: &str| GROUPS.iter().position(|x| *x == g);
    stacks.sort_by_key(|(k, at)| (order(k.group), k.name, *at));
    let mut last = ("", 0);
    for (k, at) in stacks {
        last = if last.0 == k.name { (k.name, last.1 + 1) } else { (k.name, 1) };
        let name = if last.1 > 1 { format!("{} ({})", k.name, last.1) } else { k.name.to_string() };
        let (v, most) = (get(d, at, 8) as i64, get(d, at + 8, 8) as i64);
        b.count(&[INVENTORY, k.group, &name], v, 1.min(v), most.max(v), format!("s{at}"));
    }
    if w.room.is_some() {
        for g in MATERIALS {
            let mut kinds: Vec<&ItemKind> = item_kinds().iter().filter(|k| k.group == *g && k.plain && !w.stacks.iter().any(|s| s.id == k.id)).collect();
            kinds.sort_by_key(|k| k.name);
            for k in kinds {
                b.count(&[ADD, g, k.name], 0, 0, STACK, format!("a{:08x}", k.id));
            }
        }
    }
    Ok(b.finish_with(KIND, Checksum::Custom(fix_crcs), Some(apply)).with_note(
        crate::i18n::tx("Gold, power, influence, each party member's experience and ability points, and the crafting materials, research items and valuables in the inventory. Gear and schematics stay as they are."),
    ))
}

fn fix_crcs(d: &mut Vec<u8>) {
    if let Some((h, b)) = blocks(d) {
        for (s, l) in [h, b] {
            let crc = crc32(&d[s + 4..s + l], CRC_SEED);
            d[s..s + 4].copy_from_slice(&crc.to_le_bytes());
        }
    }
}

/// Adds `by` to the number at bit `at`.
fn raise(d: &mut [u8], at: usize, width: usize, by: usize) -> Result<(), String> {
    let v = get(d, at, width) as usize + by;
    if v >> width != 0 {
        return Err(problem!(NoRoom, "the save has no room for more items").into());
    }
    put(d, at, width, v as u64);
    Ok(())
}

/// Writes the changed numbers in place, then puts the new items at the end of the inventory.
fn apply(d: &mut Vec<u8>, changes: &[(std::sync::Arc<str>, String)]) -> Result<(), String> {
    let mut added = vec![];
    for (tag, value) in changes {
        let v: i64 = value.parse().map_err(|_| problem!(Whole))?;
        let (what, arg) = tag.split_at(1);
        if what == "a" {
            let kind = u32::from_str_radix(arg, 16).ok().and_then(kind_of).ok_or(problem!(NotInGame))?;
            if v > 0 {
                added.push((kind, v.min(STACK) as u64));
            }
            continue;
        }
        let at: usize = arg.parse().map_err(|_| problem!(NotInGame))?;
        let (width, bits) = match what {
            "i" => (32, v as u32 as u64),
            "f" => (32, u64::from((v as f32).to_bits())),
            "s" => (8, v.clamp(0, 255) as u64),
            _ => return Err(problem!(NotInGame).into()),
        };
        if at + width > d.len() * 8 {
            return Err(problem!(NotInGame).into());
        }
        put(d, at, width, bits);
    }
    if added.is_empty() {
        return Ok(());
    }
    let room = walk(d)?.room.ok_or(problem!(CantAdd, "this save's inventory can't take new items"))?;
    let (_, (ds, dl)) = blocks(d).ok_or(problem!(OtherFile, "not a Dragon Age: Inquisition save"))?;
    let base = (ds + 4) * 8;
    let mut new: Vec<bool> = vec![];
    for (kind, n) in &added {
        let mut field = |width: usize, v: u64| new.extend((0..width).rev().map(|i| v >> i & 1 == 1));
        field(24, 133);
        field(16, ITEM_VERSION);
        field(1, 0);
        field(32, ITEM_TYPE.into());
        field(32, kind.id.into());
        field(1, 1);
        field(3, 0b010); // marked as new, like something just picked up
        field(32, kind.text.into());
        field(8, *n);
        field(8, STACK as u64);
    }
    let grown = new.len();
    let count = get(d, room.count, 16) as usize + added.len();
    if count > i16::MAX as usize {
        return Err(problem!(NoRoom).into());
    }
    put(d, room.count, 16, count as u64);
    for (at, width) in &room.lengths {
        raise(d, *at, *width, grown)?;
    }
    for at in &room.pointers {
        if get(d, *at, 26) as usize + base >= room.at {
            raise(d, *at, 26, grown)?;
        }
    }
    // Everything behind the new items moves; the block ends padded to a whole byte.
    let mut data = vec![0u8; (room.used - base + grown).div_ceil(8)];
    let old = |from: usize, to: usize| (from..to).map(|i| get(d, i, 1) == 1);
    let bits = old(base, room.at).chain(new).chain(old(room.at, room.used));
    for (i, bit) in bits.enumerate() {
        data[i / 8] |= u8::from(bit) << (7 - i % 8);
    }
    let tail = d.split_off(ds + dl);
    d.truncate(ds + 4);
    d.extend_from_slice(&data);
    d.extend_from_slice(&tail);
    d[14..18].copy_from_slice(&((data.len() + 4) as u32).to_le_bytes());
    walk(d).map(|_| ())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::Value;

    /// Bit writer, highest bit first, with length frames.
    #[derive(Default)]
    struct W(Vec<bool>);

    impl W {
        fn u(&mut self, n: usize, v: u64) {
            self.0.extend((0..n).rev().map(|i| i < 64 && v >> i & 1 == 1));
        }
        fn s(&mut self, t: &str) {
            self.u(16, t.len() as u64);
            t.bytes().for_each(|c| self.u(8, c.into()));
        }
        fn framed(&mut self, n: usize, body: W) {
            self.u(n, body.0.len() as u64);
            self.0.extend(body.0);
        }
        fn doubled(&mut self, body: W) {
            self.u(24, body.0.len() as u64 + 24);
            self.framed(24, body);
        }
        fn bytes(&self) -> Vec<u8> {
            let mut out = vec![0u8; self.0.len().div_ceil(8)];
            self.0.iter().enumerate().for_each(|(i, b)| out[i / 8] |= u8::from(*b) << (7 - i % 8));
            out
        }
    }

    /// The inventory stays editable when only the party can't be read.
    #[test]
    fn an_older_party_layout_is_left_out() {
        let d = synthetic_with(true);
        let doc = parse(&d).unwrap();
        assert!(doc.view.pointer(&format!("/{PARTY}")).is_none());
        assert!(doc.view.pointer("/Inventory").is_some() || doc.view.to_string().contains("Iron"));
    }

    fn id_of(name: &str) -> u32 {
        item_kinds().iter().find(|k| k.name == name).unwrap().id
    }

    fn stack(id: u32, n: u64, masterwork: bool) -> W {
        let mut w = W::default();
        w.u(16, 11);
        w.u(1, 0);
        w.u(32, ITEM_TYPE.into());
        w.u(32, id.into());
        w.u(1, 1);
        w.u(3, 0);
        w.u(32, 100);
        w.u(8, n);
        w.u(8, 99);
        if masterwork {
            w.u(5, 3);
        }
        w
    }

    fn snapshot(experience: f32, points: f32) -> Vec<u8> {
        let mut w = W::default();
        w.u(64, SAVE_MAGIC);
        w.u(13, 0x155);
        for (id, v) in [(1, 5.0), (EXPERIENCE, experience), (77, 1.0), (ABILITY_POINTS, points)] {
            w.u(11, 0b1000_0100);
            w.u(32, u64::from(id));
            w.u(1, 1);
            w.u(32, u64::from(v.to_bits()));
        }
        w.bytes()
    }

    pub(crate) fn synthetic() -> Vec<u8> {
        synthetic_with(false)
    }

    /// `old_party`: the party section as an older version of the game wrote it.
    fn synthetic_with(old_party: bool) -> Vec<u8> {
        let mut w = W::default();
        w.u(64, SAVE_MAGIC);
        w.u(1 + 64, 0);
        w.s("DAISAVE0001.DAS");
        for v in [3, 17, 35, 0] {
            w.u(16, v);
        }
        w.u(32, 0);
        w.s("DA3/Layouts/Test");
        w.u(32, 0);
        w.u(16, 1);
        w.s("bundle");
        w.u(16, 1);
        w.u(24, 7);
        w.s("k");
        w.s("v");
        w.u(12, 1);
        w.framed(24, W(vec![true; 9]));
        w.u(128 + 20, 0);
        w.u(16, 9);
        w.u(16 + 1, 0);
        let marks = w.0.len();
        w.u(52, 0);
        w.framed(32, W(vec![true; 37]));
        let here = w.0.len();
        w.framed(6, W::default());
        w.u(26, here as u64);

        let mut bulk = W::default();
        let bulk_at = w.0.len() + 32;
        let mut starts = vec![];
        for i in 0..12 {
            starts.push(bulk_at + bulk.0.len());
            let mut part = W(vec![true; 5]);
            match i {
                2 => {
                    part = W::default();
                    let mut flags = W::default();
                    flags.u(16, 2);
                    flags.s("marker");
                    flags.u(16, 1);
                    flags.u(128, 1);
                    flags.u(16, 0);
                    flags.u(16, 5);
                    for (id, _, _) in &NUMBERS[..5] {
                        id.iter().for_each(|b| flags.u(8, u64::from(*b)));
                        flags.u(32, 321);
                    }
                    flags.u(16, 0);
                    part.framed(24, flags);
                }
                10 => {
                    part = W::default();
                    let mut list = W::default();
                    list.u(16, 3);
                    list.framed(24, stack(id_of("Iron"), 12, false));
                    list.framed(24, stack(id_of("Fade-Touched Iron II"), 2, true));
                    list.framed(24, stack(0xDEAD, 1, false));
                    let mut manager = W::default();
                    manager.u(1, 1);
                    manager.framed(24, list);
                    manager.u(1, 0);
                    part.framed(24, manager);
                    let mut caches = W::default();
                    caches.u(16, 2);
                    for (id, xp, pts) in [(0, 55_339.73, 3.0), (8, 1200.0, 0.0)] {
                        let blob = snapshot(xp, pts);
                        caches.u(32, id);
                        caches.u(32, blob.len() as u64);
                        blob.iter().for_each(|b| caches.u(8, u64::from(*b)));
                    }
                    if old_party {
                        caches = W(vec![true; 90]);
                    }
                    part.framed(24, caches);
                }
                _ => {}
            }
            if [0, 1, 2, 5, 6, 10].contains(&i) {
                bulk.doubled(part);
            } else {
                bulk.framed(24, part);
            }
        }
        w.framed(32, bulk);
        w.u(4, 2);
        for i in [2usize, 11] {
            w.u(8, i as u64);
            w.u(26, starts[i] as u64);
            w.u(4 * 26, 0);
        }
        let mut tables = W::default();
        tables.u(16, 1);
        tables.u(32, 5);
        tables.u(1, 1);
        tables.u(26, 40);
        tables.u(1, 0);
        tables.u(3 * 16, 0);
        w.framed(24, tables);
        let toc = w.0.len();
        w.framed(24, W(vec![false; 4]));
        let client = w.0.len();
        w.framed(32, W(vec![true; 50]));
        for (i, v) in [toc, client].into_iter().enumerate() {
            for b in 0..26 {
                w.0[marks + i * 26 + b] = v >> (25 - b) & 1 == 1;
            }
        }
        let data = w.bytes();
        let mut head = HEADER_MAGIC.to_vec();
        head.extend([0, 1, 0, 0, 0, 3]);
        for (k, v) in [(0x9279_6772u32, "Player"), (0xE1CA_2F03, "12"), (0x9A83_2D89, "DA3/Layouts/the_Test")] {
            head.extend(k.to_be_bytes());
            head.extend((v.len() as u16).to_be_bytes());
            head.extend(v.as_bytes());
        }
        let mut out = b"FBCHUNKS\x01\x00".to_vec();
        out.extend((head.len() as u32 + 4).to_le_bytes());
        out.extend((data.len() as u32 + 4).to_le_bytes());
        for b in [&head, &data] {
            out.extend(crc32(b, CRC_SEED).to_le_bytes());
            out.extend(b);
        }
        out
    }

    fn set(j: &mut Value, path: &str, v: i64) {
        *j.pointer_mut(path).unwrap_or_else(|| panic!("{path}")) = v.into();
    }

    #[test]
    fn reads_edits_and_adds() {
        let d = synthetic();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        let j = t.view.clone();
        assert_eq!(j["Save"]["Name"], "Player");
        assert_eq!(j["Inquisition"]["Gold"], 321);
        assert_eq!(j["Party"]["Inquisitor"]["Experience"], 55_339);
        assert_eq!(j["Party"]["Varric"]["Ability points"], 0);
        assert_eq!(j["Inventory"]["Metal"]["Iron"], 12);
        assert_eq!(j["Inventory"]["Masterwork materials"]["Fade-Touched Iron II"], 2);
        assert!(j.pointer("/Add materials/Metal/Iron").is_none());
        assert_eq!(t.to_bytes().unwrap(), d, "nothing changed, nothing written");

        set(&mut t.view, "/Inquisition/Gold", 50_000);
        set(&mut t.view, "/Party/Varric/Ability points", 7);
        set(&mut t.view, "/Inventory/Metal/Iron", 99);
        set(&mut t.view, "/Add materials/Metal/Silverite", 40);
        set(&mut t.view, "/Add materials/Herbs/Elfroot", 5);
        let (out, j) = (t.to_bytes().unwrap(), &t.view);
        let k = parse(&out).unwrap().view;
        assert_eq!(k["Inquisition"]["Gold"], 50_000);
        assert_eq!(k["Party"]["Varric"]["Ability points"], 7);
        assert_eq!(k["Party"]["Inquisitor"], j["Party"]["Inquisitor"]);
        assert_eq!(k["Inventory"]["Metal"]["Iron"], 99);
        assert_eq!(k["Inventory"]["Metal"]["Silverite"], 40);
        assert_eq!(k["Inventory"]["Herbs"]["Elfroot"], 5);
        assert!(k.pointer("/Add materials/Metal/Silverite").is_none());
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = synthetic();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        let (_, (s, l)) = blocks(&d).unwrap();
        for i in (s + 4..s + l).step_by(3) {
            let mut x = d.clone();
            x[i] ^= 0xFF;
            fix_crcs(&mut x);
            let _ = parse(&x);
        }
        let mut x = d;
        x[s + 10] ^= 1;
        assert!(parse(&x).is_err(), "the checksum no longer fits");
    }

    #[test]
    fn item_table_is_well_formed() {
        let mut seen = std::collections::HashSet::new();
        for k in item_kinds() {
            assert!(GROUPS.contains(&k.group), "{}", k.group);
            assert!(seen.insert(k.id) && k.text != 0 && !k.name.is_empty(), "{}", k.name);
        }
        assert_eq!(item_kinds().len(), crate::packed_text!("fmt/data/dai_items.tsv").lines().filter(|l| !l.starts_with('#')).count());
        assert_eq!(id_of("Iron"), djb_low("DA3/Equipment/Crafting/Materials/Metal/recipe_material_Iron"));
    }

    /// Opens every `.DAS` save under SAVE_EDITOR_DAI_DIR, changes values and adds materials.
    #[test]
    #[ignore]
    fn real_saves() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    files(&p, out);
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("das")) {
                    out.push(p);
                }
            }
        }
        let mut all = vec![];
        files(std::path::Path::new(&std::env::var("SAVE_EDITOR_DAI_DIR").unwrap()), &mut all);
        all.sort();
        let (mut top, step) = (0, std::env::var("SAVE_EDITOR_DAI_STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(1));
        for (n, f) in all.iter().step_by(step).enumerate() {
            let d = std::fs::read(f).unwrap();
            let mut t = parse(&d).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            let j = t.view.clone();
            assert_eq!(t.to_bytes().unwrap(), d);
            for m in j["Party"].as_object().unwrap().values() {
                assert_eq!(m.as_object().unwrap().len(), 2, "{}", f.display());
                top = top.max(m["Experience"].as_i64().unwrap());
            }
            // The first saves of a game don't hold any gold yet.
            if t.view.pointer("/Inquisition/Gold").is_some() {
                set(&mut t.view, "/Inquisition/Gold", 1_234_567);
            }
            set(&mut t.view, "/Party/Inquisitor/Ability points", 9);
            let mut added = 0;
            if let Some(add) = t.view.get_mut("Add materials").and_then(Value::as_object_mut) {
                for g in add.values_mut() {
                    for v in g.as_object_mut().unwrap().values_mut() {
                        *v = 7.into();
                        added += 1;
                    }
                }
            }
            let (out, j) = (t.to_bytes().unwrap(), &t.view);
            let k = parse(&out).unwrap().view;
            assert!(k.get("Add materials").is_none(), "{}", f.display());
            assert_eq!(k["Inquisition"], j["Inquisition"]);
            assert_eq!(k["Party"], j["Party"]);
            if let Ok(dir) = std::env::var("SAVE_EDITOR_DAI_OUT") {
                std::fs::write(format!("{dir}/{n:03}.DAS"), &out).unwrap();
                std::fs::write(format!("{dir}/{n:03}.src"), f.display().to_string()).unwrap();
            }
            println!("{} added {added}", f.file_name().unwrap().to_string_lossy());
        }
        println!("{} saves, most experience {top}", all.len());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
