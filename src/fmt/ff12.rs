//! Final Fantasy XII The Zodiac Age (PC): `FFXII_000` … `FFXII_099`. The file is `SAFH`, the
//! unpacked size, a number from 0 to 31, then zlib data under RC4. The key is the MD5 of the
//! game's title rotated by that number and cut to 31 letters.
//!
//! The layout is the one documented by ffxii-save-editor (mercurialuke, MIT). Everything the
//! player owns sits in ordered id lists beside its count or ownership bit, and worn gear is
//! counted in the top bits of the owned count, so every edit here updates those records too.
//! Saves of the current version keep a second copy of the characters and the bag.
//!
//! The PlayStation 2 saves are the first 0xE208 bytes of the same thing, not packed: character
//! records are 4 bytes shorter with the level a byte earlier, and the counts and ownership bits
//! sit 0xA0 bytes earlier. Things added by the International Zodiac Job System release are left
//! out for the first release, as no save of it holds them.

use super::bytes::{le16, le32, put16, put32};
use super::ff12_tables::{EQUIPMENT, GAMBITS, ITEMS, KEY_ITEMS, KINDS, LICENSES, LOOT, MAGICKS, TECHNICKS};
use super::fields::{read, Kind};
use crate::i18n::tx;
use crate::tree::{esc, int_in, Backend, TreeDoc};
use md5::{Digest, Md5};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use super::zlib::zlib;

pub const KIND: &str = "Final Fantasy XII save";
pub const KIND_PS2: &str = "Final Fantasy XII (PlayStation 2) save";
const TITLE: &[u8; 32] = b"FINAL FANTASY XII THE ZODIAC AGE";
/// The unpacked size of saves before and after the 2019 update.
const SIZES: [usize; 2] = [321_168, 353_936];
/// How far the second copy of the characters and the bag lies from the first (current saves).
const COPY: usize = 0x4_C48C;
const COPIED: [(usize, usize); 2] = [(CHARS, CHARS + 17 * 0x1C8), (ITEM_QTY, 0x7180)];
const CRC_END: usize = 0xE200;
const PS2_LEN: usize = 0xE208;
/// Licenses the first release has.
const PS2_LICENSES: usize = 300;

const GIL: usize = 0x08;
/// Load-screen party: up to eight entries of (character, level, two more bytes).
const SUMMARY: usize = 0x20;
const CLAN_COPY: usize = 0x40;
const CLAN: usize = 0xBA68;
const CHARS: usize = 0x2210;
const GEAR: usize = 0x48;
const GAMBIT: usize = 0x80;
const GAMBIT_ON: usize = 0xB0;
const LICENSE: usize = 0x18C;
const JOB: usize = 0x1BB;
const NONE: u16 = 0xFFFF;

const ITEM_QTY: usize = 0x6948;
const GEAR_QTY: usize = 0x69C8;
const LOOT_QTY: usize = 0x6D10;
/// The most of one thing the bag holds.
pub const STACK: i64 = 99;
/// The license that opens a character's second job board.
const SECOND_BOARD: usize = 360;
/// Quickening and Esper licenses: one character each, and the Espers come from the story.
const FIXED_LICENSES: usize = 31;

pub const PARTY: [&str; 6] = ["Vaan", "Ashe", "Fran", "Balthier", "Basch", "Penelo"];
const JOBS: [&str; 12] =
    ["White Mage", "Uhlan", "Machinist", "Red Battlemage", "Knight", "Monk", "Time Battlemage", "Foebreaker", "Archer", "Black Mage", "Bushi", "Shikari"];
const SLOTS: [&str; 5] = ["Weapon", "Off hand", "Head", "Body", "Accessory"];
/// Loot from here on is handed over in quests.
const QUEST_LOOT: u16 = 0x2100;

/// An id list: ids `first..=last`, the list and how many it holds at most, its count, and the
/// ownership bits (things without a quantity).
struct Kept {
    title: &'static str,
    first: u16,
    last: u16,
    list: usize,
    room: usize,
    count: usize,
    bits: Option<usize>,
}

const fn kept(title: &'static str, ids: (u16, u16), list: usize, room: usize, count: usize, bits: Option<usize>) -> Kept {
    Kept { title, first: ids.0, last: ids.1, list, room, count, bits }
}

const LISTS: [Kept; 10] = [
    kept("Items", (0, 0x3F), 0xBACC, 64, 0xC9B8, None),
    kept("Weapons", (0x1000, 0x10C7), 0xBB4C, 200, 0xC9BC, None),
    kept("Armor", (0x10C8, 0x1153), 0xBCDC, 140, 0xC9C0, None),
    kept("Accessories", (0x1154, 0x1183), 0xBDF4, 48, 0xC9C4, None),
    kept("Ammunition", (0x1184, 0x11A3), 0xBE54, 32, 0xC9C8, None),
    kept("Loot", (0x2000, 0x21FF), 0xC5B6, 512, 0xC9E4, None),
    kept("Magicks", (0x3000, 0x3050), 0xC114, 81, 0xC9DC, Some(0x7110)),
    kept("Technicks", (0x4000, 0x4017), 0xC0E4, 24, 0xC9D8, Some(0x711C)),
    kept("Gambits", (0x6000, 0x60FF), 0xBEE4, 256, 0xC9D0, Some(0x7120)),
    kept("Key items", (0x8000, 0x81FF), 0xC1B6, 512, 0xC9E0, Some(0x7140)),
];

fn list_of(id: u16) -> Option<&'static Kept> {
    LISTS.iter().find(|l| (l.first..=l.last).contains(&id))
}

fn is_gear(id: u16) -> bool {
    (0x1000..=0x11A3).contains(&id)
}

/// The kind of a piece of gear ("Sword", "Heavy helm", "Arrows").
fn gear_kind(id: u16) -> &'static str {
    let i = id.wrapping_sub(0x1000);
    KINDS.iter().rev().find(|k| k.0 <= i).map_or("", |k| k.1)
}

/// Esper and dummy weapons no character can hold.
fn unusable(id: u16) -> bool {
    matches!(id, 0x1000 | 0x10B3..=0x10BF)
}

fn name_of(id: u16) -> &'static str {
    let at = |t: &'static [&'static str], first: u16| t.get(usize::from(id - first)).copied().unwrap_or("");
    match id {
        0..=0x3F => at(&ITEMS, 0),
        0x1000..=0x11A3 => at(&EQUIPMENT, 0x1000),
        0x2000..=0x21FF => at(&LOOT, 0x2000),
        0x3000..=0x3050 => at(&MAGICKS, 0x3000),
        0x4000..=0x4017 => at(&TECHNICKS, 0x4000),
        0x6000..=0x60FF => at(&GAMBITS, 0x6000),
        0x8000..=0x81FF => at(&KEY_ITEMS, 0x8000),
        _ => "",
    }
}

fn action_name(a: u16) -> &'static str {
    match a {
        0..=80 => MAGICKS[usize::from(a)],
        82..=145 => ITEMS[usize::from(a - 82)],
        150 => tx("Attack"),
        158..=181 => TECHNICKS[usize::from(a - 158)],
        _ => "",
    }
}

fn bit(d: &[u8], o: usize, n: usize) -> bool {
    d[o + n / 8] >> (n % 8) & 1 != 0
}

fn put_bit(d: &mut [u8], o: usize, n: usize, on: bool) {
    let m = 1u8 << (n % 8);
    if on {
        d[o + n / 8] |= m;
    } else {
        d[o + n / 8] &= !m;
    }
}

fn is_ps2(d: &[u8]) -> bool {
    d.len() == PS2_LEN
}

/// Where the record of character `c` starts.
fn record(d: &[u8], c: usize) -> usize {
    CHARS + c * if is_ps2(d) { 0x1C4 } else { 0x1C8 }
}

fn level_at(d: &[u8], c: usize) -> usize {
    record(d, c) + if is_ps2(d) { 0x1B9 } else { 0x1BA }
}

/// How much earlier than on PC the counts and ownership bits are.
fn earlier(d: &[u8]) -> usize {
    if is_ps2(d) { 0xA0 } else { 0 }
}

/// Whether this is the first release, without jobs: it leaves zeros where the later one has a
/// character's job and license points.
fn first_release(d: &[u8]) -> bool {
    is_ps2(d) && (0..PARTY.len()).all(|c| d[level_at(d, c) + 1] == 0 && le16(d, record(d, c) + 0x1C2) == 0)
}

/// Things the first release doesn't have.
fn added_later(id: u16) -> bool {
    matches!(id, 0x16..=0x2A | 0x36..=0x3C | 0x10A9..=0x10AC | 0x10AE..=0x10C7 | 0x6043 | 0x6045 | 0x6047 | 0x60AB | 0x60E2..=0x60FF)
}

/// Where the count of a thing is kept.
fn qty_at(d: &[u8], id: u16) -> Option<usize> {
    let at = match id {
        0..=0x3F => Some(ITEM_QTY + 2 * usize::from(id)),
        0x1000..=0x11A3 => Some(GEAR_QTY + 2 * usize::from(id - 0x1000)),
        0x2000..=0x21FF => Some(LOOT_QTY + 2 * usize::from(id - 0x2000)),
        _ => None,
    };
    at.map(|at| at - earlier(d))
}

/// How many are owned, worn ones included. The top six bits hold the worn count (gear) or a
/// mark of the game's (loot).
fn quantity(d: &[u8], id: u16) -> u16 {
    qty_at(d, id).map_or(0, |o| le16(d, o) & 0x3FF)
}

fn worn(d: &[u8], id: u16) -> u16 {
    if is_gear(id) { le16(d, qty_at(d, id).unwrap()) >> 10 } else { 0 }
}

fn listed(d: &[u8], l: &Kept) -> Vec<u16> {
    (0..l.room).map(|i| le16(d, l.list + 2 * i)).take_while(|&v| v != NONE).collect()
}

/// Puts an id at the end of its list, as the game does, or takes it out.
fn set_listed(d: &mut [u8], id: u16, on: bool) -> Result<(), String> {
    let l = list_of(id).ok_or(problem!(WrongPlace, "not something the bag holds"))?;
    let mut ids = listed(d, l);
    match (ids.iter().position(|&x| x == id), on) {
        (None, true) if ids.len() >= l.room => return Err(problem!(NoRoom, "The bag has no room for more kinds of this").into()),
        (None, true) => ids.push(id),
        (Some(i), false) => {
            ids.remove(i);
        }
        _ => return Ok(()),
    }
    for (i, &x) in ids.iter().enumerate() {
        put16(d, l.list + 2 * i, x);
    }
    if ids.len() < l.room {
        put16(d, l.list + 2 * ids.len(), NONE);
    }
    put32(d, l.count, ids.len() as u32);
    Ok(())
}

fn set_quantity(d: &mut [u8], id: u16, n: u16) -> Result<(), String> {
    let o = qty_at(d, id).ok_or("not something with a count")?;
    if n < worn(d, id) {
        return Err(problem!(InUse, "Someone is wearing this. Take it off first").into());
    }
    let marks = le16(d, o) & !0x3FF;
    put16(d, o, marks | n);
    set_listed(d, id, n > 0)
}

fn set_owned(d: &mut [u8], id: u16, on: bool) -> Result<(), String> {
    let l = list_of(id).ok_or("not something the party learns")?;
    let bits = l.bits.ok_or("this has a count")?;
    put_bit(d, bits - earlier(d), usize::from(id - l.first), on);
    set_listed(d, id, on)
}

fn joined(d: &[u8], c: usize) -> bool {
    (0..8).any(|k| usize::from(d[SUMMARY + 4 * k]) == c)
}

/// Whether the game counts what character `c` wears (it doesn't for the ones not in the party yet).
fn counts_worn(id: u16) -> bool {
    is_gear(id) && id != 0x1000
}

fn wear(d: &mut [u8], c: usize, slot: usize, id: u16) -> Result<(), String> {
    let at = record(d, c) + GEAR + 2 * slot;
    let old = le16(d, at);
    if old == id {
        return Ok(());
    }
    if joined(d, c) {
        if counts_worn(old) && worn(d, old) > 0 {
            let o = qty_at(d, old).unwrap();
            let v = le16(d, o);
            put16(d, o, v - 0x400);
        }
        if counts_worn(id) {
            let o = qty_at(d, id).unwrap();
            let v = le16(d, o);
            let n = (v >> 10) + 1;
            put16(d, o, n << 10 | (v & 0x3FF).max(n));
            set_listed(d, id, true)?;
        }
    }
    put16(d, at, id);
    Ok(())
}

fn key(turn: u32) -> Vec<u8> {
    let mut t = *TITLE;
    t.rotate_left(turn as usize);
    Md5::digest(&t[..31]).to_vec()
}

fn rc4(key: &[u8], data: &mut [u8]) {
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, usize::from(j));
    }
    let (mut i, mut j) = (0u8, 0u8);
    for b in data {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[usize::from(i)]);
        s.swap(usize::from(i), usize::from(j));
        *b ^= s[usize::from(s[usize::from(i)].wrapping_add(s[usize::from(j)]))];
    }
}

/// The number the key is made from and the unpacked save.
pub fn unpack(d: &[u8]) -> Option<(u32, Vec<u8>)> {
    if d.len() < 14 || !d.starts_with(b"SAFH") {
        return None;
    }
    let (size, turn) = (le32(d, 4) as usize, le32(d, 8));
    if turn >= 32 || !SIZES.contains(&size) {
        return None;
    }
    let mut z = d[12..].to_vec();
    rc4(&key(turn), &mut z);
    let mut out = Vec::with_capacity(size);
    flate2::read::ZlibDecoder::new(&z[..]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some((turn, out))
}

pub fn pack(turn: u32, data: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = zlib(data, 9);
    rc4(&key(turn), &mut z);
    let mut out = b"SAFH".to_vec();
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(turn.to_le_bytes());
    out.extend(z);
    Ok(out)
}

fn checksum(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(&d[8..CRC_END]);
    c.sum()
}

pub fn looks(d: &[u8]) -> bool {
    (is_ps2(d) || SIZES.contains(&d.len())) && le32(d, 4) == 1 && le32(d, 0) == le32(d, CRC_END) && LISTS.iter().all(|l| listed(d, l).iter().all(|id| (l.first..=l.last).contains(id)))
}

#[derive(Clone, Copy, Debug)]
enum Leaf {
    Num { at: usize, kind: Kind, lo: i64, hi: i64 },
    Clan,
    Level(usize),
    Job(usize, usize),
    Gear(usize, usize),
    License(usize, usize),
    Quantity(u16),
    Owned(u16),
    GambitOn(usize, usize),
    Target(usize, usize),
    Action(usize, usize),
}

/// The names an id list is shown with: a name met again gets a number.
#[derive(Debug)]
struct Names {
    by_id: HashMap<u16, String>,
    by_name: HashMap<String, u16>,
}

fn gear_names() -> Names {
    let mut n = Names { by_id: HashMap::new(), by_name: HashMap::new() };
    for id in 0x1000..=0x11A3u16 {
        let base = name_of(id);
        let mut name = base.to_string();
        let mut k = 2;
        while n.by_name.contains_key(&name) {
            name = format!("{base} ({k})");
            k += 1;
        }
        n.by_name.insert(name.clone(), id);
        n.by_id.insert(id, name);
    }
    n
}

#[derive(Clone, Debug)]
struct Party {
    data: Arc<Vec<u8>>,
    leaves: Arc<Vec<Leaf>>,
    names: Arc<Names>,
    /// The second copy of the characters and bag matches the first and is written with it.
    copied: bool,
}

const FIRST_JOB: &str = "First job";
const SECOND_JOB: &str = "Second job";
const JOB_KEYS: [&str; 2] = [FIRST_JOB, SECOND_JOB];
const EMPTY: &str = "None";

impl Party {
    fn gear_id(&self, name: &str) -> Option<u16> {
        if name == EMPTY { Some(NONE) } else { self.names.by_name.get(name).copied() }
    }

    fn shown_gear(&self, view: &Value, c: usize, slot: usize) -> u16 {
        view.pointer(&format!("/Characters/{}/{}", PARTY[c], SLOTS[slot])).and_then(Value::as_str).and_then(|n| self.gear_id(n)).unwrap_or(NONE)
    }

    fn missing(&self, id: u16) -> bool {
        added_later(id) && first_release(&self.data)
    }

    /// Whether `weapon` and `off` can be held together.
    fn together(weapon: u16, off: u16) -> bool {
        if off == NONE {
            return true;
        }
        match gear_kind(weapon) {
            _ if weapon == NONE => false,
            "Bow" => gear_kind(off) == "Arrows",
            "Crossbow" => gear_kind(off) == "Bolts",
            "Gun" => gear_kind(off) == "Shot",
            "Hand-bomb" => gear_kind(off) == "Bombs",
            "Sword" | "Dagger" | "Axe" | "Hammer" | "Mace" | "Measure" => gear_kind(off) == "Shield",
            _ => false,
        }
    }

    fn as_read(&self, c: usize, slot: usize) -> u16 {
        le16(&self.data, record(&self.data, c) + GEAR + 2 * slot)
    }

    fn fits(&self, view: &Value, c: usize, slot: usize, id: u16) -> bool {
        // What the save held in a hand can be put back.
        if slot < 2 && id == self.as_read(c, slot) && [NONE, self.as_read(c, 1 - slot)].contains(&self.shown_gear(view, c, 1 - slot)) {
            return true;
        }
        if id == NONE {
            return slot > 0;
        }
        if id == 0x1000 {
            return slot == 0 && self.shown_gear(view, c, 1) == NONE;
        }
        if unusable(id) || !is_gear(id) || self.missing(id) {
            return false;
        }
        let kind = gear_kind(id);
        match slot {
            0 => id <= 0x10C7 && Self::together(id, self.shown_gear(view, c, 1)),
            1 => Self::together(self.shown_gear(view, c, 0), id),
            2 => kind.ends_with(" helm"),
            3 => kind.ends_with(" armor"),
            _ => kind == "Accessory",
        }
    }

    /// How many copies of `id` the party wears with the gear shown in `view`.
    fn worn_now(&self, view: &Value, id: u16) -> i64 {
        if !counts_worn(id) {
            return 0;
        }
        let mut n = i64::from(worn(&self.data, id));
        for c in (0..PARTY.len()).filter(|&c| joined(&self.data, c)) {
            for slot in 0..5 {
                n += i64::from(self.shown_gear(view, c, slot) == id) - i64::from(self.as_read(c, slot) == id);
            }
        }
        n
    }

    fn job(name: &str) -> Option<u8> {
        if name == EMPTY { Some(0xFF) } else { JOBS.iter().position(|j| *j == name).map(|i| i as u8) }
    }

    fn put(&self, d: &mut [u8], leaf: Leaf, v: &Value) -> Result<(), String> {
        let text = || v.as_str().ok_or_else(|| problem!(PickOne).to_string());
        let pick = |o: Option<u16>| o.ok_or_else(|| problem!(PickOne).to_string());
        let on = || v.as_bool().ok_or_else(|| problem!(OnOff).to_string());
        let whole = |lo: i64, hi: i64| int_in(v, lo.into(), hi.into(), "This value");
        match leaf {
            Leaf::Num { at, kind: Kind::F32, lo, hi } => {
                let f = v.as_f64().filter(|f| *f >= lo as f64 && *f <= hi as f64).ok_or_else(|| format!("this must be a number from {lo} to {hi}"))?;
                d[at..at + 4].copy_from_slice(&(f as f32).to_le_bytes());
            }
            Leaf::Num { at, kind, lo, hi } => {
                let n = whole(lo, hi)? as u64;
                d[at..at + kind.size()].copy_from_slice(&n.to_le_bytes()[..kind.size()]);
            }
            Leaf::Clan => {
                let n = whole(0, 99_999_999)? as u32;
                if le32(d, CLAN) == le32(d, CLAN_COPY) {
                    put32(d, CLAN_COPY, n);
                }
                put32(d, CLAN, n);
            }
            Leaf::Level(c) => {
                let n = whole(1, 99)? as u8;
                d[level_at(d, c)] = n;
                for k in 0..8 {
                    if usize::from(d[SUMMARY + 4 * k]) == c {
                        d[SUMMARY + 4 * k + 1] = n;
                    }
                }
            }
            Leaf::Job(c, n) => {
                let j = Self::job(text()?).ok_or(problem!(PickOne))?;
                let at = record(d, c) + JOB;
                if n == 0 && d[at + 2] == d[at] {
                    d[at + 2] = j;
                }
                d[at + n] = j;
                if n == 1 {
                    put_bit(d, record(d, c) + LICENSE, SECOND_BOARD, j != 0xFF);
                }
            }
            Leaf::Gear(c, slot) => wear(d, c, slot, pick(self.gear_id(text()?))?)?,
            Leaf::License(c, n) => put_bit(d, record(d, c) + LICENSE, n, on()?),
            Leaf::Quantity(id) => set_quantity(d, id, whole(0, STACK)? as u16)?,
            Leaf::Owned(id) => set_owned(d, id, on()?)?,
            Leaf::GambitOn(c, n) => put_bit(d, record(d, c) + GAMBIT_ON, n, on()?),
            Leaf::Target(c, n) => {
                let t = text()?;
                let id = if t == EMPTY { NONE } else { pick(GAMBITS.iter().position(|g| *g == t).map(|i| 0x6000 + i as u16))? };
                put16(d, record(d, c) + GAMBIT + 4 * n, id);
            }
            Leaf::Action(c, n) => {
                let t = text()?;
                let id = if t == EMPTY { NONE } else { pick(actions().find(|&a| action_name(a) == t))? };
                put16(d, record(d, c) + GAMBIT + 4 * n + 2, id);
            }
        }
        Ok(())
    }
}

fn actions() -> impl Iterator<Item = u16> {
    std::iter::once(150).chain(158..=181).chain(0..=80).chain(82..=145).filter(|&a| !action_name(a).is_empty())
}

fn gambit_ptr(c: usize, n: usize, k: &str) -> String {
    format!("/Characters/{}/Gambits/{:02}/{k}", PARTY[c], n + 1)
}

impl Backend for Party {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut d = self.data.as_ref().clone();
        if changes.is_empty() {
            return Ok(d);
        }
        // Gear first: what is worn decides the least that can be owned.
        let gear = |l: &Leaf| matches!(l, Leaf::Gear(..));
        let (first, rest): (Vec<_>, Vec<_>) = changes.iter().map(|(i, v)| (self.leaves[*i], v)).partition(|(l, _)| gear(l));
        // All of it comes off before any goes on, so a piece passed to another character isn't
        // counted twice on the way.
        for (l, _) in &first {
            if let Leaf::Gear(c, slot) = *l {
                wear(&mut d, c, slot, NONE)?;
            }
        }
        for (l, v) in first.into_iter().chain(rest) {
            self.put(&mut d, l, v)?;
        }
        if self.copied {
            for (a, b) in COPIED {
                let part = d[a..b].to_vec();
                d[a + COPY..b + COPY].copy_from_slice(&part);
            }
        }
        let sum = checksum(&d);
        put32(&mut d, 0, sum);
        put32(&mut d, CRC_END, sum);
        Ok(d)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.leaves[leaf] {
            Leaf::Num { kind: Kind::F32, .. } => crate::tree::round_f32(v),
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        // Only the value itself; what it depends on is checked with the view.
        let l = self.leaves[leaf];
        match l {
            Leaf::Quantity(_) => int_in(v, 0, STACK.into(), "This value").map(|_| ()),
            Leaf::Gear(..) => v.as_str().and_then(|n| self.gear_id(n)).map(|_| ()).ok_or_else(|| problem!(PickOne).into()),
            _ => self.put(&mut self.data.as_ref().clone(), l, v),
        }
    }

    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.check(leaf, v)?;
        match self.leaves[leaf] {
            Leaf::Quantity(id) if v.as_i64().unwrap_or(0) < self.worn_now(view, id) => Err(problem!(InUse, "Someone is wearing this. Take it off first").into()),
            Leaf::Gear(c, slot) if !self.fits(view, c, slot, v.as_str().and_then(|n| self.gear_id(n)).unwrap_or(NONE)) => Err("This can't be worn with what is in the other hand.".into()),
            Leaf::Job(c, n) => {
                let other = view.pointer(&format!("/Characters/{}/{}", PARTY[c], JOB_KEYS[1 - n]));
                if v.as_str() != Some(EMPTY) && other == Some(v) {
                    return Err("The two jobs must differ.".into());
                }
                let other_empty = other.and_then(Value::as_str) == Some(EMPTY);
                if (n == 1 && other_empty && v.as_str() != Some(EMPTY)) || (n == 0 && !other_empty && v.as_str() == Some(EMPTY)) {
                    return Err("A second job needs a first one.".into());
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        let none = || EMPTY.to_string();
        Some(Arc::new(match self.leaves[leaf] {
            Leaf::Gear(c, slot) => {
                let mut ids: Vec<u16> = std::iter::once(NONE).chain(0x1000..=0x11A3).filter(|&id| self.fits(view, c, slot, id) || id == self.shown_gear(view, c, slot)).collect();
                ids.dedup();
                ids.iter().map(|id| self.names.by_id.get(id).cloned().unwrap_or_else(none)).collect()
            }
            Leaf::Job(c, n) => {
                let at = |k: &str| view.pointer(&format!("/Characters/{}/{k}", PARTY[c])).and_then(Value::as_str).unwrap_or(EMPTY).to_string();
                let other = at(JOB_KEYS[1 - n]);
                let (blank, jobs) = if n == 0 { (other == EMPTY, true) } else { (true, other != EMPTY) };
                blank.then(none).into_iter().chain(JOBS.iter().filter(|j| jobs && **j != other).map(|j| j.to_string())).collect()
            }
            Leaf::Target(..) => std::iter::once(none()).chain(GAMBITS.iter().enumerate().filter(|(i, g)| !g.is_empty() && !self.missing(0x6000 + *i as u16)).map(|(_, g)| g.to_string())).collect(),
            Leaf::Action(..) => std::iter::once(none()).chain(actions().filter(|a| !((82..=145).contains(a) && self.missing(a - 82))).map(|a| action_name(a).to_string())).collect(),
            _ => return None,
        }))
    }

    /// Worn gear is owned gear, and a gambit in use is one the party has. An empty gambit has
    /// neither a condition nor an action.
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let text = |p: &str| view.pointer(p).and_then(Value::as_str).unwrap_or(EMPTY).to_string();
        match self.leaves[leaf] {
            Leaf::Gear(c, slot) => {
                let id = self.shown_gear(view, c, slot);
                let Some(l) = list_of(id).filter(|_| joined(&self.data, c)) else { return vec![] };
                let p = format!("/{}/{}", l.title, esc(&self.names.by_id[&id]));
                let need = self.worn_now(view, id);
                view.pointer(&p).and_then(Value::as_i64).filter(|n| *n < need).map(|_| (p, Value::from(need))).into_iter().collect()
            }
            Leaf::Target(c, n) | Leaf::Action(c, n) => {
                let (t, a) = (gambit_ptr(c, n, "Condition"), gambit_ptr(c, n, "Action"));
                let (condition, action) = (text(&t), text(&a));
                let on = gambit_ptr(c, n, "On");
                let is_target = matches!(self.leaves[leaf], Leaf::Target(..));
                let mut out = vec![];
                if (is_target && condition == EMPTY) || (!is_target && action == EMPTY) {
                    out.push((if is_target { a } else { t }, Value::from(EMPTY)));
                    out.push((on, Value::from(false)));
                    return out;
                }
                // The other half of a new gambit starts as the plainest one.
                let action = if action == EMPTY { out.push((a, Value::from("Attack"))); "Attack".to_string() } else { action };
                let condition = if condition == EMPTY { out.push((t, Value::from(GAMBITS[0]))); GAMBITS[0].to_string() } else { condition };
                out.push((format!("/Gambits/{}", esc(&condition)), Value::from(true)));
                for (list, names) in [("Magicks", &MAGICKS[..]), ("Technicks", &TECHNICKS[..])] {
                    if names.contains(&action.as_str()) {
                        out.push((format!("/{list}/{}", esc(&action)), Value::from(true)));
                    }
                }
                out
            }
            Leaf::Job(c, 1) => {
                let on = text(&format!("/Characters/{}/{SECOND_JOB}", PARTY[c])) != EMPTY;
                vec![(format!("/Characters/{}/Licenses/{}", PARTY[c], LICENSES[SECOND_BOARD]), Value::from(on))]
            }
            _ => vec![],
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Collects the view and where its values live.
struct Build<'a> {
    d: &'a [u8],
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
    locked: bool,
}

impl Build<'_> {
    fn add(&mut self, m: &mut Map<String, Value>, at: &str, k: &str, v: Value, leaf: Leaf) {
        if !self.locked {
            self.editable.insert(format!("{at}/{}", esc(k)), self.leaves.len());
            self.leaves.push(leaf);
        }
        m.insert(k.to_string(), v);
    }

    fn num(&mut self, m: &mut Map<String, Value>, path: &str, k: &str, at: usize, kind: Kind, lo: i64, hi: i64) {
        if let Some(v) = read(self.d, at, kind, false) {
            self.add(m, path, k, v, Leaf::Num { at, kind, lo, hi });
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Final Fantasy XII save").into());
    }
    // The autosave's checksum isn't made from the data as it is written, so it is shown only.
    let locked = checksum(d) != le32(d, 0);
    let first = first_release(d);
    let names = Arc::new(gear_names());
    let mut b = Build { d, leaves: vec![], editable: HashMap::new(), locked };
    let mut root = Map::new();

    let mut party = Map::new();
    b.num(&mut party, "/Party", "Gil", GIL, Kind::U32, 0, 99_999_999);
    b.add(&mut party, "/Party", "Clan points", Value::from(le32(d, CLAN)), Leaf::Clan);
    root.insert("Party".into(), Value::Object(party));

    let gear_name = |id: u16| names.by_id.get(&id).cloned().unwrap_or_else(|| if id == NONE { EMPTY.into() } else { format!("#{id:04X}") });
    let mut chars = Map::new();
    for (c, who) in PARTY.iter().enumerate() {
        let r = record(&d, c);
        let path = format!("/Characters/{who}");
        let mut m = Map::new();
        b.add(&mut m, &path, "Level", Value::from(d[level_at(d, c)]), Leaf::Level(c));
        b.num(&mut m, &path, "Experience", r + 0x184, Kind::U32, 0, 99_999_999);
        b.num(&mut m, &path, "License points", r + 0x188, Kind::U32, 0, 99_999);
        // The maximums are saved without boosts. On the PlayStation 2, Bubble doubles HP and
        // each quickening past the first adds the maximum MP again.
        let (hp_top, mp_top) = if is_ps2(d) { (2 * 9999, 3 * 999) } else { (9999, 999) };
        b.num(&mut m, &path, "HP", r + 0x40, Kind::U32, 0, hp_top);
        b.num(&mut m, &path, "Max HP", r + 0x1C, Kind::U32, 1, 9999);
        b.num(&mut m, &path, "MP", r + 0x44, Kind::U16, 0, mp_top);
        b.num(&mut m, &path, "Max MP", r + 0x20, Kind::U16, 0, 999);
        for (i, k) in ["Strength", "Magick power", "Vitality", "Speed"].iter().enumerate() {
            b.num(&mut m, &path, k, r + 8 + 4 * i, Kind::F32, 0, 99);
        }
        // The PlayStation 2 releases have no second job, and the first of them none at all.
        for (n, k) in JOB_KEYS.iter().enumerate().filter(|_| !is_ps2(d)) {
            let j = d[r + JOB + n];
            let name = if j == 0xFF { EMPTY } else { JOBS.get(usize::from(j)).copied().unwrap_or("?") };
            if name == "?" {
                m.insert(k.to_string(), Value::from(j));
            } else {
                b.add(&mut m, &path, k, Value::from(name), Leaf::Job(c, n));
            }
        }
        for (slot, k) in SLOTS.iter().enumerate() {
            let id = le16(d, r + GEAR + 2 * slot);
            let v = Value::from(gear_name(id));
            if is_gear(id) || id == NONE {
                b.add(&mut m, &path, k, v, Leaf::Gear(c, slot));
            } else {
                m.insert(k.to_string(), v);
            }
        }
        let lp = format!("{path}/Licenses");
        let mut lic = Map::new();
        for (n, k) in LICENSES.iter().enumerate().take(if first { PS2_LICENSES } else { LICENSES.len() }) {
            let v = Value::from(bit(d, r + LICENSE, n));
            if n < FIXED_LICENSES || n == SECOND_BOARD {
                lic.insert(k.to_string(), v);
            } else {
                b.add(&mut lic, &lp, k, v, Leaf::License(c, n));
            }
        }
        m.insert("Licenses".into(), Value::Object(lic));
        let mut gambits = Map::new();
        for n in 0..12 {
            let row = format!("{:02}", n + 1);
            let gp = format!("{path}/Gambits/{row}");
            let (t, a) = (le16(d, r + GAMBIT + 4 * n), le16(d, r + GAMBIT + 4 * n + 2));
            let named = |id: u16, name: &'static str| if id == NONE { Some(EMPTY) } else { Some(name).filter(|n| !n.is_empty()) };
            let mut g = Map::new();
            let (Some(tn), Some(an)) = (named(t, name_of(t)), named(a, action_name(a))) else { continue };
            b.add(&mut g, &gp, "On", Value::from(bit(d, r + GAMBIT_ON, n)), Leaf::GambitOn(c, n));
            b.add(&mut g, &gp, "Condition", Value::from(tn), Leaf::Target(c, n));
            b.add(&mut g, &gp, "Action", Value::from(an), Leaf::Action(c, n));
            gambits.insert(row, Value::Object(g));
        }
        m.insert("Gambits".into(), Value::Object(gambits));
        chars.insert(who.to_string(), Value::Object(m));
    }
    root.insert("Characters".into(), Value::Object(chars));

    let held = |id: u16| quantity(d, id) > 0 || list_of(id).is_some_and(|l| listed(d, l).contains(&id));
    for l in &LISTS {
        let mut m = Map::new();
        let path = format!("/{}", l.title);
        for id in l.first..=l.last {
            let name = if is_gear(id) { names.by_id[&id].clone() } else { name_of(id).to_string() };
            if name.is_empty() || unusable(id) || (first && added_later(id) && !held(id)) {
                continue;
            }
            match l.bits {
                // Shown once held; quests hand these over and ask for them back.
                None if (QUEST_LOOT..0x3000).contains(&id) => {
                    if quantity(d, id) > 0 {
                        m.insert(name, Value::from(quantity(d, id)));
                    }
                }
                None => b.add(&mut m, &path, &name, Value::from(quantity(d, id)), Leaf::Quantity(id)),
                Some(bits) => {
                    let v = Value::from(bit(d, bits - earlier(d), usize::from(id - l.first)));
                    if l.title == "Key items" {
                        // Maps share the names of the places they show.
                        if v == Value::Bool(true) {
                            crate::tree::insert_unique(&mut m, &name, v);
                        }
                    } else {
                        b.add(&mut m, &path, &name, v, Leaf::Owned(id));
                    }
                }
            }
        }
        root.insert(l.title.to_string(), Value::Object(m));
    }

    let copied = d.len() == SIZES[1] && COPIED.iter().all(|&(a, e)| d[a..e] == d[a + COPY..e + COPY]);
    let back = Party { data: Arc::new(d.to_vec()), leaves: Arc::new(b.leaves), names, copied };
    let doc = TreeDoc::new(Value::Object(root), b.editable, if is_ps2(d) { KIND_PS2 } else { KIND }, Box::new(back)).with_advanced(vec!["Key items".into()]);
    Ok(if locked {
        doc.with_note(tx("This is the game's autosave, which is shown only. Save in the game and open that save to change it."))
    } else if is_ps2(d) {
        doc.with_note(tx("Close the emulator first. Max HP and Max MP are saved without boosts: Bubble doubles HP, and quickenings let MP reach two or three times its maximum."))
    } else {
        doc.with_note(tx("Close the game first (and turn off Steam cloud saves). Max HP is saved without boosts, so HP can be higher than it."))
    })
}

/// Loot the bazaar makes things from (all but the Teleport Stone and quest things), for the
/// "Max crafting materials" button.
pub const MATERIALS: [&str; 214] = {
    let mut out = [""; 214];
    let (mut i, mut n) = (1, 0);
    while i < QUEST_LOOT as usize - 0x2000 {
        if !LOOT[i].is_empty() {
            out[n] = LOOT[i];
            n += 1;
        }
        i += 1;
    }
    out
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A current save with nothing in it but Vaan holding a Broadsword.
    fn blank() -> Vec<u8> {
        let mut d = vec![0u8; SIZES[1]];
        d[4] = 1;
        for l in &LISTS {
            put16(&mut d, l.list, NONE);
        }
        for k in 0..8 {
            d[SUMMARY + 4 * k] = 0xFF;
        }
        d[SUMMARY] = 0;
        d[SUMMARY + 1] = 5;
        for c in 0..17 {
            let r = record(&d, c);
            for k in 0..5 {
                put16(&mut d, r + GEAR + 2 * k, NONE);
            }
            for k in 0..24 {
                put16(&mut d, r + GAMBIT + 2 * k, NONE);
            }
            let level = level_at(&d, c);
            d[level] = 5;
            d[r + JOB..r + JOB + 3].fill(0xFF);
            d[r + 0x1C] = 50;
        }
        put16(&mut d, CHARS + GEAR, 0x1001);
        put16(&mut d, GEAR_QTY + 2, 1 << 10 | 1);
        set_listed(&mut d, 0x1001, true).unwrap();
        seal(d)
    }

    fn seal(mut d: Vec<u8>) -> Vec<u8> {
        for (a, b) in COPIED {
            let part = d[a..b].to_vec();
            d[a + COPY..b + COPY].copy_from_slice(&part);
        }
        let sum = checksum(&d);
        put32(&mut d, 0, sum);
        put32(&mut d, CRC_END, sum);
        d
    }

    #[test]
    fn boosted_health_and_magic_fit_on_the_ps2() {
        let mut doc = parse(&blank_ps2(false)).unwrap();
        doc.set("/Characters/Vaan/HP", Value::from(19_998)).unwrap();
        doc.set("/Characters/Vaan/MP", Value::from(2_997)).unwrap();
        let mut doc = parse(&blank()).unwrap();
        assert!(doc.set("/Characters/Vaan/HP", Value::from(10_000)).is_err());
    }

    /// The same save as the PlayStation 2 keeps it.
    fn blank_ps2(later: bool) -> Vec<u8> {
        let mut d = blank();
        let weapons = d[GEAR_QTY..GEAR_QTY + 4].to_vec();
        d.truncate(PS2_LEN);
        d[CHARS..LOOT_QTY].fill(0);
        for c in 0..17 {
            let r = record(&d, c);
            d[r + GEAR..r + GAMBIT + 48].fill(0xFF);
            d[r + 0x1C] = 50;
            let level = level_at(&d, c);
            d[level] = 5;
            d[level + 1] = if later { 0xFF } else { 0 };
        }
        put16(&mut d, CHARS + GEAR, 0x1001);
        d[GEAR_QTY - 0xA0..][..4].copy_from_slice(&weapons);
        let sum = checksum(&d);
        put32(&mut d, 0, sum);
        put32(&mut d, CRC_END, sum);
        d
    }

    #[test]
    fn playstation_2_saves() {
        for later in [false, true] {
            let d = blank_ps2(later);
            let mut doc = parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND_PS2, d.clone()));
            assert_eq!(at(&doc, "/Characters/Penelo/Level"), 5);
            assert_eq!(at(&doc, "/Characters/Vaan/Weapon"), "Broadsword");
            assert_eq!(at(&doc, "/Weapons/Broadsword"), 1);
            assert!(doc.view.pointer("/Characters/Vaan/First job").is_none());
            assert_eq!(doc.view.pointer("/Weapons/Excalipur").is_some(), later);
            assert_eq!(doc.view.pointer("/Gambits/Foe: HP < 10%").is_some(), later);
            doc.set("/Characters/Penelo/Level", 60.into()).unwrap();
            doc.set("/Items/Potion", 99.into()).unwrap();
            doc.set("/Magicks/Cure", true.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out));
            assert_eq!(out[CHARS + 5 * 0x1C4 + 0x1B9], 60);
            assert_eq!((out[ITEM_QTY - 0xA0], out[0x7110 - 0xA0] & 1), (99, 1));
            assert_eq!(listed(&out, &LISTS[0]), [0]);
        }
    }

    fn at<'a>(doc: &'a TreeDoc, p: &str) -> &'a Value {
        doc.view.pointer(p).unwrap_or_else(|| panic!("{p}"))
    }

    #[test]
    fn the_file_layer_round_trips() {
        let d = blank();
        for turn in [0, 7, 31] {
            let f = pack(turn, &d).unwrap();
            assert_eq!(unpack(&f), Some((turn, d.clone())));
        }
        assert!(unpack(b"SAFH").is_none());
        assert!(unpack(&[b"SAFH".as_slice(), &[0xFF; 40]].concat()).is_none());
    }

    #[test]
    fn tables_name_each_thing_once() {
        for t in [&ITEMS[..], &MAGICKS[..], &TECHNICKS[..], &GAMBITS[..], &LOOT[..], &LICENSES[..]] {
            let mut seen = std::collections::HashSet::new();
            for n in t.iter().filter(|n| !n.is_empty()) {
                assert!(seen.insert(*n), "{n} twice");
            }
        }
        let mut seen = std::collections::HashSet::new();
        assert!(actions().all(|a| seen.insert(action_name(a))));
        assert!(MATERIALS.iter().all(|m| !m.is_empty()));
    }

    #[test]
    fn owning_something_new_lists_it_and_selling_it_takes_it_out() {
        let d = blank();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Items/Potion", Value::from(12)).unwrap();
        doc.set("/Loot/Fire Stone", Value::from(99)).unwrap();
        doc.set("/Magicks/Cure", Value::from(true)).unwrap();
        assert!(doc.set("/Loot/Fire Stone", Value::from(100)).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out) && checksum(&out) == le32(&out, 0));
        for (l, n) in [(0, 1), (5, 1), (6, 1), (7, 0)] {
            assert_eq!(listed(&out, &LISTS[l]).len(), n, "{}", LISTS[l].title);
            assert_eq!(le32(&out, LISTS[l].count), n as u32);
        }
        assert_eq!(out[ITEM_QTY..0x7180], out[ITEM_QTY + COPY..0x7180 + COPY]);
        let mut doc = parse(&out).unwrap();
        doc.set("/Items/Potion", Value::from(0)).unwrap();
        doc.set("/Loot/Fire Stone", Value::from(0)).unwrap();
        doc.set("/Magicks/Cure", Value::from(false)).unwrap();
        assert!(listed(&doc.to_bytes().unwrap(), &LISTS[0]).is_empty());
    }

    #[test]
    fn worn_gear_is_owned_and_counted() {
        let mut doc = parse(&blank()).unwrap();
        let held = gear_names().by_id[&0x1001].clone();
        let own = format!("/Weapons/{held}");
        assert!(doc.set(&own, Value::from(0)).is_err(), "Vaan is holding it");
        let bow = (0x1000..0x10C8).find(|&i| gear_kind(i) == "Bow").unwrap();
        let arrows = (0x1184..0x11A4).find(|&i| gear_kind(i) == "Arrows").unwrap();
        assert!(doc.set("/Characters/Vaan/Off hand", Value::from(name_of(arrows))).is_err(), "a sword takes no arrows");
        doc.set("/Characters/Vaan/Weapon", Value::from(name_of(bow))).unwrap();
        doc.set("/Characters/Vaan/Off hand", Value::from(name_of(arrows))).unwrap();
        assert_eq!(at(&doc, &format!("/Weapons/{}", name_of(bow))), 1);
        doc.set(&own, Value::from(0)).unwrap();
        // Penelo isn't in the party: the game doesn't count what Penelo wears.
        doc.set("/Characters/Penelo/Weapon", Value::from(name_of(bow))).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((worn(&out, bow), quantity(&out, bow)), (1, 1));
        assert_eq!((worn(&out, arrows), quantity(&out, arrows)), (1, 1));
        assert_eq!((worn(&out, 0x1001), quantity(&out, 0x1001)), (0, 0));
        assert_eq!(listed(&out, &LISTS[1]), [bow]);
    }

    #[test]
    fn a_piece_passed_on_is_counted_once() {
        let mut d = blank();
        d[SUMMARY + 4] = 5;
        let mut doc = parse(&seal(d)).unwrap();
        let sword = gear_names().by_id[&0x1001].clone();
        let bow = (0x1000..0x10C8).find(|&i| gear_kind(i) == "Bow").unwrap();
        doc.set("/Characters/Vaan/Weapon", Value::from(name_of(bow))).unwrap();
        doc.set("/Characters/Penelo/Weapon", Value::from(sword.clone())).unwrap();
        doc.set("/Characters/Vaan/Weapon", Value::from(sword)).unwrap();
        doc.set("/Characters/Penelo/Weapon", Value::from(EMPTY)).unwrap();
        doc.set("/Characters/Penelo/Weapon", Value::from(name_of(bow))).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((worn(&out, bow), quantity(&out, bow)), (1, 1));
        doc.set("/Characters/Penelo/Weapon", Value::from(EMPTY)).unwrap();
        doc.set("/Characters/Penelo/Accessory", Value::from("Bangle")).unwrap();
        doc.set("/Characters/Vaan/Accessory", Value::from("Bangle")).unwrap();
        doc.set("/Characters/Penelo/Accessory", Value::from(EMPTY)).unwrap();
        let out = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(*at(&out, "/Accessories/Bangle"), *at(&doc, "/Accessories/Bangle"));
    }

    #[test]
    fn jobs_and_gambits_stay_whole() {
        let mut doc = parse(&blank()).unwrap();
        assert!(doc.set("/Characters/Vaan/Second job", Value::from("Uhlan")).is_err(), "no first job yet");
        doc.set("/Characters/Vaan/First job", Value::from("Knight")).unwrap();
        assert!(doc.set("/Characters/Vaan/Second job", Value::from("Knight")).is_err());
        doc.set("/Characters/Vaan/Second job", Value::from("Uhlan")).unwrap();
        doc.set("/Characters/Vaan/Gambits/02/Action", Value::from("Cure")).unwrap();
        let out = doc.to_bytes().unwrap();
        let r = CHARS;
        assert_eq!(out[r + JOB..r + JOB + 3], [4, 1, 4]);
        assert!(bit(&out, r + LICENSE, SECOND_BOARD));
        assert_eq!((le16(&out, r + GAMBIT + 4), le16(&out, r + GAMBIT + 6)), (0x6000, 0));
        assert!(bit(&out, 0x7110, 0) && bit(&out, 0x7120, 0), "Cure and the condition are the party's now");
        doc.set("/Characters/Vaan/Gambits/02/Condition", Value::from(EMPTY)).unwrap();
        assert_eq!(le16(&doc.to_bytes().unwrap(), r + GAMBIT + 6), NONE);
    }

    #[test]
    fn a_save_with_another_checksum_is_only_shown() {
        let mut d = blank();
        put32(&mut d, 0, 1);
        put32(&mut d, CRC_END, 1);
        let mut doc = parse(&d).unwrap();
        assert!(doc.editable.is_empty());
        let _ = doc.set("/Party/Gil", Value::from(1));
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    /// `FF12_DIR=<folder of FFXII_0NN files> cargo test --lib ff12 -- --ignored --nocapture`:
    /// every save opens, writes back unchanged and keeps its lists whole after edits. With
    /// `FF12_OUT` the edited files are kept there.
    #[test]
    #[ignore]
    fn real_saves() {
        let mut files: Vec<_> = std::fs::read_dir(std::env::var("FF12_DIR").unwrap()).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()).collect();
        files.sort();
        for f in files {
            let raw = std::fs::read(&f).unwrap();
            let Some((turn, d)) = unpack(&raw) else {
                println!("{}: not opened", f.display());
                continue;
            };
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            println!("{} turn {turn} copied {}: {} {}", f.file_name().unwrap().to_string_lossy(), d.len() == SIZES[1], doc.view["Party"], doc.view["Characters"]["Vaan"]["Weapon"]);
            for (c, _) in doc.view["Characters"].as_object().unwrap().clone() {
                for k in SLOTS.iter().chain(&JOB_KEYS) {
                    let p = format!("/Characters/{c}/{k}");
                    let v = at(&doc, &p).clone();
                    if let Some(all) = doc.choices(&p) {
                        assert!(all.iter().any(|n| v == **n), "{p} {v} not offered");
                    }
                }
            }
            if doc.editable.is_empty() {
                println!("   shown only");
                continue;
            }
            doc.set("/Party/Gil", Value::from(1_234_567)).unwrap();
            for (p, v) in [("/Loot/Fire Stone", 77), ("/Items/Elixir", 55), ("/Weapons/Excalibur", 3), ("/Characters/Ashe/Level", 44), ("/Party/Clan points", 5000)] {
                doc.set(p, Value::from(v)).unwrap_or_else(|e| panic!("{p}: {e}"));
            }
            doc.set("/Magicks/Curaja", Value::from(true)).unwrap();
            doc.set("/Characters/Vaan/Off hand", Value::from(EMPTY)).unwrap();
            doc.set("/Characters/Vaan/Weapon", Value::from("Excalibur")).unwrap();
            doc.set("/Characters/Fran/Gambits/12/Action", Value::from("Curaja")).unwrap();
            let out = doc.to_bytes().unwrap();
            let back = parse(&out).unwrap();
            let diff: Vec<_> = back.editable.keys().filter(|p| back.view.pointer(p) != doc.view.pointer(p)).map(|p| (p, back.view.pointer(p), doc.view.pointer(p))).collect();
            assert!(diff.is_empty(), "{}: {diff:?}", f.display());
            assert!(back.view == doc.view, "{}: reads back as edited", f.display());
            if let Ok(dir) = std::env::var("FF12_OUT") {
                std::fs::write(std::path::Path::new(&dir).join(f.file_name().unwrap()), pack(turn, &out).unwrap()).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("blank", &blank(), 30);
    }
}
