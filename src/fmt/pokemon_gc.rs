//! Pokémon Colosseum and Pokémon XD: Gale of Darkness (GameCube), as `.gci`, `.gcs` or `.sav`.
//!
//! The file keeps the last two or three saves; the newest one that is whole is edited. Each is
//! scrambled with numbers it carries itself, and holds Pokémon as plain records with their stats
//! worked out. Layouts after PKHeX (GPL-3.0, see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Choices, Kind};
use super::pokemon3::{calc_stats, exp_for, tables, NATURES};
use crate::i18n::{tr, trf, tx};
use crate::tree::TreeDoc;
use sha1::{Digest, Sha1};
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

pub const COLOSSEUM: &str = "Pokémon Colosseum save";
pub const XD: &str = "Pokémon XD: Gale of Darkness save";

/// The saves start after the memory card's banner and comments.
const FIRST: usize = 0x6000;
const SHA: usize = 20;
const NONE: &str = "(none)";
const MAX_MONEY: i64 = 9_999_999;
const STATS: [&str; 6] = ["HP", "Attack", "Defense", "Sp. Atk", "Sp. Def", "Speed"];
/// Where each of `STATS` stands in the order the Game Boy Advance games use.
const GBA_ORDER: [usize; 6] = [0, 1, 2, 4, 5, 3];
/// What a purified Pokémon's gauge reads in Colosseum.
const PURIFIED: i32 = -100;

/// PP of each move before PP Ups.
const PP: &str = "00 35 25 10 15 20 20 15 15 15 35 30 05 10 30 30 35 35 20 15 20 20 10 20 30 05 25 15 15 15 25 20 05 35 15 20 20 20 15 30 \
35 20 20 30 25 40 20 15 20 20 20 30 25 15 30 25 05 15 10 05 20 20 20 05 35 20 25 20 20 20 15 20 10 10 40 25 10 35 30 15 \
20 40 10 15 30 15 20 10 15 10 05 10 10 25 10 20 40 30 30 20 20 15 10 40 15 20 30 20 20 10 40 40 30 30 30 20 30 10 10 20 \
05 10 30 20 20 20 05 15 10 20 15 15 35 20 15 10 20 30 15 40 20 15 10 05 10 30 10 15 20 15 40 40 10 05 15 10 10 10 15 30 \
30 10 10 20 10 01 01 10 10 10 05 15 25 15 10 15 30 05 40 15 10 25 10 30 10 20 10 10 10 10 10 20 05 40 05 05 15 05 10 05 \
15 10 05 10 20 20 40 15 10 20 20 25 05 15 10 05 20 15 20 25 20 05 30 05 10 20 40 05 20 40 20 15 35 10 05 05 05 15 05 20 \
05 05 15 20 10 05 05 15 15 15 15 10 10 10 10 10 10 10 10 15 15 15 10 20 20 10 20 20 20 20 20 10 10 10 20 20 05 15 10 10 \
15 10 20 05 05 10 10 20 05 10 20 10 20 20 20 05 05 15 20 10 15 20 15 10 10 15 10 05 05 10 15 10 05 20 25 05 40 10 05 40 \
15 20 20 05 15 20 30 15 15 05 10 30 20 30 15 05 40 15 05 20 05 15 25 40 15 20 15 20 15 20 10 20 20 05 05";

/// Where a Pokémon's record keeps things.
struct Mon {
    size: usize,
    nickname: usize,
    personality: usize,
    experience: usize,
    level: usize,
    held: usize,
    health: usize,
    friendship: usize,
    moves: usize,
    stats: usize,
    evs: usize,
    ivs: usize,
    /// Bytes from one IV to the next, and which of them holds the number.
    iv_step: usize,
    shadow: usize,
}

struct Pocket {
    title: &'static str,
    at: usize,
    slots: usize,
    most: i64,
    items: fn(usize) -> bool,
}

struct Game {
    kind: &'static str,
    /// Without the header of the memory card file.
    size: usize,
    slots: usize,
    slot: usize,
    boxes: usize,
    mon: Mon,
    pockets: &'static [Pocket],
}

/// Without the Safari Ball and Berry Juice, which no game gives out, and mail, which needs a letter.
fn general(i: usize) -> bool {
    matches!(i, 13..=43 | 45..=51 | 63..=71 | 73..=81 | 83..=86 | 93..=98 | 103 | 104 | 106..=111 | 179..=225 | 254..=258)
}

fn ball(i: usize) -> bool {
    matches!(i, 1..=4 | 6..=12)
}

fn machine(i: usize) -> bool {
    matches!(i, 289..=338)
}

fn berry(i: usize) -> bool {
    matches!(i, 133..=175)
}

const GAMES: [Game; 2] = [
    Game {
        kind: COLOSSEUM,
        size: 0x60000,
        slots: 3,
        slot: 0x1E000,
        boxes: 3,
        mon: Mon {
            size: 0x138,
            nickname: 0x44,
            personality: 4,
            experience: 0x5C,
            level: 0x60,
            held: 0x88,
            health: 0x8A,
            friendship: 0xB0,
            moves: 0x78,
            stats: 0x8C,
            evs: 0x98,
            ivs: 0xA4,
            iv_step: 2,
            shadow: 0xD8,
        },
        pockets: &[
            Pocket { title: "Items", at: 0, slots: 20, most: 99, items: general },
            Pocket { title: "Poké Balls", at: 0xFC, slots: 16, most: 99, items: ball },
            Pocket { title: "TMs", at: 0x13C, slots: 64, most: 99, items: machine },
            Pocket { title: "Berries", at: 0x23C, slots: 46, most: 999, items: berry },
            Pocket { title: "Scents", at: 0x2F4, slots: 3, most: 99, items: |i| matches!(i, 543..=545) },
        ],
    },
    Game {
        kind: XD,
        size: 0x56000,
        slots: 2,
        slot: 0x28000,
        boxes: 8,
        mon: Mon {
            size: 0xC4,
            nickname: 0x64,
            personality: 0x28,
            experience: 0x20,
            level: 0x11,
            held: 2,
            health: 4,
            friendship: 6,
            moves: 0x80,
            stats: 0x90,
            evs: 0x9C,
            ivs: 0xA8,
            iv_step: 1,
            shadow: 0xBA,
        },
        pockets: &[
            Pocket { title: "Items", at: 0, slots: 30, most: 999, items: |i| general(i) || i == 511 },
            Pocket { title: "Poké Balls", at: 0x124, slots: 16, most: 999, items: ball },
            Pocket { title: "TMs", at: 0x164, slots: 64, most: 999, items: machine },
            Pocket { title: "Berries", at: 0x264, slots: 46, most: 999, items: berry },
            Pocket { title: "Scents", at: 0x31C, slots: 3, most: 999, items: |i| matches!(i, 513..=515) },
            Pocket { title: "Battle CDs", at: 0x328, slots: 60, most: 1, items: |i| matches!(i, 534..=593) },
        ],
    },
];

fn item_name(g: &Game, id: usize) -> String {
    let scents = if g.kind == XD { 513 } else { 543 };
    match id {
        511 if g.kind == XD => "Poké Snack".into(),
        534..=593 if g.kind == XD => format!("Battle CD {:02}", id - 533),
        _ if id >= scents && id < scents + 3 => ["Joy Scent", "Excite Scent", "Vivid Scent"][id - scents].into(),
        _ => tables().items.get(id).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("Item {id}")),
    }
}

// ---------------------------------------------------------------- bytes

fn u16_at(d: &[u8], at: usize) -> u16 {
    d.get(at..at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn put16(d: &mut [u8], at: usize, v: u16) {
    d[at..at + 2].copy_from_slice(&v.to_be_bytes());
}

fn put32(d: &mut [u8], at: usize, v: u32) {
    d[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

fn text(d: &[u8], at: usize, chars: usize) -> String {
    let units: Vec<u16> = (0..chars).map(|i| u16_at(d, at + i * 2)).take_while(|&u| u != 0).collect();
    String::from_utf16_lossy(&units)
}

// ---------------------------------------------------------------- scrambling and checksums

/// XD: every number has one of four rolling numbers added to it.
fn roll(d: &mut [u8], open: bool) {
    let mut keys: [u16; 4] = std::array::from_fn(|i| u16_at(d, 8 + i * 2));
    for group in d[0x10..0x27FD8].chunks_exact_mut(8) {
        for (i, key) in keys.iter().enumerate() {
            let v = u16_at(group, i * 2);
            put16(group, i * 2, if open { v.wrapping_sub(*key) } else { v.wrapping_add(*key) });
        }
        let k = [keys[0].wrapping_add(0x43), keys[1].wrapping_add(0x29), keys[2].wrapping_add(0x17), keys[3].wrapping_add(0x13)];
        keys = std::array::from_fn(|i| (0..4).fold(0, |a, j| a | ((k[j] >> (4 * i)) & 0xF) << (4 * j)));
    }
}

/// XD: four sums of sixteen-bit numbers, kept in the save itself.
fn xd_sums(d: &[u8]) -> [u8; 16] {
    let mut out = [0; 16];
    for i in 0..4 {
        let from = 8 + i * 0x9FF4;
        let sum = d[from..from + 0x9FF4]
            .chunks_exact(2)
            .enumerate()
            .filter(|(n, _)| !(0x10..0x20).contains(&(from + n * 2)))
            .fold(0u32, |a, (_, b)| a.wrapping_add(u32::from(u16::from_be_bytes([b[0], b[1]]))));
        // Last sum first, and the low half of each before the high one.
        put32(&mut out, 12 - i * 4, sum.rotate_left(16));
    }
    out
}

/// Colosseum: twenty bytes at a time, each hidden with the hash of the scrambled bytes before it.
fn chain(d: &mut [u8], open: bool) {
    let end = d.len() - SHA;
    let mut pad: [u8; SHA] = std::array::from_fn(|i| !d[end + i]);
    for block in d[0x18..end].chunks_exact_mut(SHA) {
        let before = Sha1::digest(&*block);
        block.iter_mut().zip(pad).for_each(|(b, p)| *b ^= p);
        pad = if open { before.into() } else { Sha1::digest(&*block).into() };
    }
}

/// Colosseum: the hash of the save and the sum that goes with it.
fn colosseum_sums(d: &[u8]) -> ([u8; SHA], u32) {
    let mut body = d[..d.len() - 2 * SHA].to_vec();
    put32(&mut body, 0xC, 0);
    let hash: [u8; SHA] = Sha1::digest(&body).into();
    let words = (0..6).fold(0u32, |a, i| a.wrapping_sub(u32_at(&body, i * 4)));
    let sum = [0, 4].iter().fold(words, |a, &i| a.wrapping_sub(u32_at(&body, 0x18 + i) ^ !u32_at(&hash, i)));
    (hash, sum)
}

fn whole(d: &[u8]) -> bool {
    if d.len() == GAMES[1].slot {
        d[0x10..0x20] == xd_sums(d)
    } else {
        let (hash, sum) = colosseum_sums(d);
        d[d.len() - SHA..] == hash && u32_at(d, 0xC) == sum
    }
}

fn reseal(d: &mut Vec<u8>) {
    if d.len() == GAMES[1].slot {
        let sums = xd_sums(d);
        d[0x10..0x20].copy_from_slice(&sums);
    } else {
        let (hash, sum) = colosseum_sums(d);
        let end = d.len() - SHA;
        d[end..].copy_from_slice(&hash);
        put32(d, 0xC, sum);
    }
}

fn scramble(d: &mut [u8], open: bool) {
    if d.len() == GAMES[1].slot {
        roll(d, open);
    } else {
        chain(d, open);
    }
}

/// The game and where its newest whole save starts, with that save readable.
fn newest(d: &[u8]) -> Option<(&'static Game, usize, Vec<u8>)> {
    // Bare, `.gci`, `.sav` and `.gcs`: they differ in the header in front.
    let (g, head) = GAMES.iter().find_map(|g| Some((g, [0, 0x40, 0xC0, 0x150].into_iter().find(|h| h + g.size == d.len())?)))?;
    let mut starts: Vec<usize> = (0..g.slots).map(|i| head + FIRST + i * g.slot).collect();
    starts.sort_by_key(|&at| std::cmp::Reverse(u32_at(d, at + 4) as i32));
    starts.into_iter().find_map(|at| {
        let mut save = d[at..at + g.slot].to_vec();
        scramble(&mut save, true);
        whole(&save).then_some((g, at, save))
    })
}

fn put_back(outer: &[u8], save: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    if let Some((_, at, _)) = newest(outer) {
        let mut save = save.to_vec();
        scramble(&mut save, false);
        out[at..at + save.len()].copy_from_slice(&save);
    }
    out
}

// ---------------------------------------------------------------- where things are

/// Offsets inside an opened save.
struct Places {
    trainer: usize,
    money: usize,
    party: usize,
    boxes: usize,
    bag: usize,
    /// XD keeps what a Shadow Pokémon still has to go through in a table: start, step and count.
    shadows: Option<(usize, usize, usize)>,
}

fn places(g: &Game, d: &[u8]) -> Option<Places> {
    if g.kind == COLOSSEUM {
        return Some(Places { trainer: 0x78, money: 0xAFC, party: 0xA8, boxes: 0xB90, bag: 0x7F8, shadows: None });
    }
    // The save lists where its parts start, as two halves in the wrong order.
    let part = |i: usize| (usize::from(u16_at(d, 0x40 + i * 4)) | usize::from(u16_at(d, 0x42 + i * 4)) << 16).min(g.slot) + 0xA8;
    let length = usize::from(u16_at(d, 0x20 + 7 * 2));
    let step = if length == 0x1E00 { 60 } else { 72 };
    let p = Places { trainer: part(1), money: part(1) + 0x8E4, party: part(1) + 0x30, boxes: part(2), bag: part(1) + 0x4C8, shadows: Some((part(7), step, length / step)) };
    let ends = [p.money + 8, p.boxes + g.boxes * box_size(g), part(7) + length];
    ends.iter().all(|&e| e <= g.slot).then_some(p)
}

/// A box is its name and thirty Pokémon.
fn box_size(g: &Game) -> usize {
    0x14 + 30 * g.mon.size
}

/// The entry in XD's table that a Pokémon points to.
fn shadow_entry(g: &Game, p: &Places, d: &[u8], at: usize) -> Option<usize> {
    let (from, step, count) = p.shadows?;
    let id = usize::from(u16_at(d, at + g.mon.shadow));
    (id > 0 && id < count).then_some(from + id * step)
}

/// Where a Shadow Pokémon's gauge is, or `None` for any other Pokémon.
fn gauge(g: &Game, p: &Places, d: &[u8], at: usize) -> Option<usize> {
    if p.shadows.is_some() {
        return shadow_entry(g, p, d, at).filter(|&e| d[e] >> 7 == 0).map(|e| e + 0x24);
    }
    (u16_at(d, at + g.mon.shadow) != 0 && u32_at(d, at + 0xDC) as i32 != PURIFIED).then_some(at + 0xDC)
}

// ---------------------------------------------------------------- reading

struct Lists {
    /// For a slot that already has a move, so no gap is left behind.
    moves: Choices,
    /// For the first free slot.
    more_moves: Choices,
    held: Choices,
}

fn lists() -> &'static Lists {
    static L: OnceLock<Lists> = OnceLock::new();
    L.get_or_init(|| {
        let t = tables();
        let sorted = |table: &[String], none: bool, fits: fn(usize) -> bool| {
            let mut l: Vec<(String, u64)> = table.iter().enumerate().skip(1).filter(|(i, n)| !n.is_empty() && fits(*i)).map(|(i, n)| (n.clone(), i as u64)).collect();
            l.sort_by_cached_key(|(n, _)| n.to_lowercase());
            if none {
                l.insert(0, (NONE.into(), 0));
            }
            Choices::new(&l)
        };
        Lists { moves: sorted(&t.moves, false, |_| true), more_moves: sorted(&t.moves, true, |_| true), held: sorted(&t.items, true, |i| general(i) || ball(i) || machine(i) || berry(i)) }
    })
}

fn mon(b: &mut Builder, g: &Game, p: &Places, d: &[u8], at: usize, key: &str) {
    let (m, t, l) = (&g.mon, tables(), lists());
    let species = usize::from(u16_at(d, at));
    let Some(base) = t.base.get(species).copied().flatten() else { return };
    let row = |k: &'static str| ["Pokémon", key, k];
    b.info(&row("Nickname"), text(d, at + m.nickname, 10));
    b.info(&row("Species"), t.species.get(species).cloned().unwrap_or_default());
    b.info(&row("Nature"), NATURES[(u32_at(d, at + m.personality) % 25) as usize]);
    let level = i64::from(d[at + m.level]);
    let gauge = gauge(g, p, d, at);
    if let Some(at) = gauge {
        // A Shadow Pokémon doesn't grow or learn until it is purified.
        b.info(&row("Level"), level);
        let left = i64::from(u32_at(d, at) as i32);
        if left > 0 {
            b.ranged(&row("Heart gauge"), at, Kind::I32, 0, left);
        } else {
            b.info(&row("Heart gauge"), left);
        }
    } else if (1..=100).contains(&level) {
        b.count(&row("Level"), level, 1, 100, format!("l{at}:{}", base[6]));
    }
    b.ranged(&row("Friendship"), at + m.friendship, Kind::U16, 0, 255);
    if b.pick_from(&row("Held item"), at + m.held, Kind::U16, &l.held).is_none() {
        b.info(&row("Held item"), item_name(g, u16_at(d, at + m.held).into()));
    }
    for i in 0..4 {
        let id = usize::from(u16_at(d, at + m.moves + i * 4));
        let name = if id == 0 { NONE.to_string() } else { t.moves.get(id).cloned().unwrap_or_else(|| tx("Shadow move").into()) };
        let path = ["Pokémon", key, "Moves", ["Move 1", "Move 2", "Move 3", "Move 4"][i]];
        let next = id == 0 && (i == 0 || u16_at(d, at + m.moves + i * 4 - 4) != 0);
        let list = if next { &l.more_moves } else { &l.moves };
        if gauge.is_some() || !list.has(id as u64) {
            b.info(&path, name);
        } else {
            b.option_from(&path, list, &name, format!("v{}", at + m.moves + i * 4));
        }
    }
    for (i, stat) in STATS.into_iter().enumerate() {
        let (iv, ev) = (d[at + m.ivs + (i + 1) * m.iv_step - 1], u16_at(d, at + m.evs + i * 2));
        let (ivs, evs) = (["Pokémon", key, "IVs", stat], ["Pokémon", key, "EVs", stat]);
        if gauge.is_some() || iv > 31 || ev > 255 {
            b.info(&ivs, iv);
            b.info(&evs, ev);
        } else {
            b.count(&ivs, iv.into(), 0, 31, format!("i{at}:{i}"));
            b.count(&evs, ev.into(), 0, 255, format!("e{at}:{i}"));
        }
    }
}

/// The used slots of a pocket: item and count.
fn stacks(p: &Pocket, bag: usize, d: &[u8]) -> Vec<(usize, i64)> {
    (0..p.slots).map(|i| bag + p.at + i * 4).map(|at| (u16_at(d, at).into(), u16_at(d, at + 2).into())).filter(|s: &(usize, i64)| s.0 != 0).collect()
}

pub fn looks(d: &[u8]) -> bool {
    newest(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (g, _, save) = newest(d).ok_or("not a Pokémon Colosseum or Pokémon XD save")?;
    let p = places(g, &save).ok_or("the parts of this save are not where the game puts them")?;
    let mut b = Builder::new(&save);
    b.big_endian = true;
    b.info(&["Trainer", "Name"], text(&save, p.trainer, 10));
    for (name, at) in [("Money", p.money), ("Poké Coupons", p.money + 4)] {
        b.ranged(&["Trainer", name], at, Kind::U32, 0, MAX_MONEY.max(u32_at(&save, at).into()));
    }
    for i in 0..6 {
        mon(&mut b, g, &p, &save, p.party + i * g.mon.size, &format!("Party {}", i + 1));
    }
    for n in 0..g.boxes {
        for i in 0..30 {
            mon(&mut b, g, &p, &save, p.boxes + n * box_size(g) + 0x14 + i * g.mon.size, &format!("Box {}-{:02}", n + 1, i + 1));
        }
    }
    for (i, pocket) in g.pockets.iter().enumerate() {
        let have = stacks(pocket, p.bag, &save);
        let mut all: Vec<(String, usize)> = (1..600).filter(|&id| (pocket.items)(id)).map(|id| (item_name(g, id), id)).collect();
        all.sort_by_cached_key(|(n, _)| n.to_lowercase());
        for (name, id) in all {
            let n: i64 = have.iter().filter(|s| s.0 == id).map(|s| s.1).sum();
            b.count(&[pocket.title, &name], n, 0, pocket.most.max(n), format!("b{i}:{id}"));
        }
    }
    b.inside(d, put_back);
    Ok(b.finish_with(g.kind, Checksum::Custom(reseal), Some(apply)))
}

// ---------------------------------------------------------------- writing

/// Changes that take more than writing a number in place: a tag says what goes where.
fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let g = GAMES.iter().find(|g| g.slot == d.len()).ok_or("not a save of this game")?;
    let p = places(g, d).ok_or("the parts of this save are not where the game puts them")?;
    let m = &g.mon;
    let part = |t: &str, i: usize| -> usize { t[1..].split(':').nth(i).and_then(|n| n.parse().ok()).unwrap_or(0) };
    let mut changed = BTreeSet::new();
    let mut trained = BTreeSet::new();
    // Room is made in the bag before anything goes in.
    let mut chosen: Vec<_> = chosen.iter().collect();
    chosen.sort_by_key(|(tag, value)| tag.starts_with('b') && value != "0");
    for (tag, value) in chosen {
        let number = || value.parse::<u16>().map_err(|_| "this must be a whole number".to_string());
        let (at, i) = (part(tag, 0), part(tag, 1));
        match tag.as_bytes().first() {
            Some(b'l') => {
                let level = number()?.clamp(1, 100);
                d[at + m.level] = level as u8;
                put32(d, at + m.experience, exp_for(i as u16, level.into()));
                changed.insert(at);
            }
            Some(b'i') => {
                let iv = number()?.min(31) as u8;
                d[at + m.ivs + (i + 1) * m.iv_step - 1] = iv;
                // XD keeps a second copy for a Pokémon that was a Shadow one.
                if let Some(entry) = shadow_entry(g, &p, d, at).filter(|&e| u32_at(d, e + 0x1C) == u32_at(d, at + m.personality)) {
                    d[entry + 0xB + i] = iv;
                }
                changed.insert(at);
            }
            Some(b'e') => {
                put16(d, at + m.evs + i * 2, number()?.min(255));
                changed.insert(at);
                trained.insert(at);
            }
            Some(b'v') => {
                let id = lists().more_moves.value(value).ok_or("pick a move from the list")?;
                let pp = PP.split(' ').nth(id as usize).and_then(|n| n.parse().ok()).unwrap_or(0);
                put16(d, at, id as u16);
                d[at + 2..at + 4].copy_from_slice(&[pp, 0]);
            }
            Some(b'b') => set_stack(d, &g.pockets[at], p.bag, i, number()?)?,
            _ => {}
        }
    }
    for &at in &trained {
        if (0..6).map(|i| u32::from(u16_at(d, at + m.evs + i * 2))).sum::<u32>() > 510 {
            return Err(trf("{0}: all EVs together can be at most 510", &[&text(d, at + m.nickname, 10)]));
        }
    }
    for &at in &changed {
        restat(d, m, at);
    }
    Ok(())
}

/// Sets how many of an item a pocket holds: more stacks when one is full, no gaps when some go.
fn set_stack(d: &mut [u8], pocket: &Pocket, bag: usize, id: usize, n: u16) -> Result<(), String> {
    let mut all = stacks(pocket, bag, d);
    let before = all.iter().position(|s| s.0 == id).unwrap_or(all.len());
    all.retain(|s| s.0 != id);
    let (mut left, mut new) = (i64::from(n), vec![]);
    while left > 0 {
        new.push((id, left.min(pocket.most)));
        left -= pocket.most;
    }
    all.splice(before..before, new);
    if all.len() > pocket.slots {
        return Err(trf("{0}: this pocket has room for {1} different items", &[&tr(pocket.title), &pocket.slots]));
    }
    all.resize(pocket.slots, (0, 0));
    for (i, (id, n)) in all.into_iter().enumerate() {
        put16(d, bag + pocket.at + i * 4, id as u16);
        put16(d, bag + pocket.at + i * 4 + 2, n as u16);
    }
    Ok(())
}

/// Works out the stats again after a change of level, IVs or EVs.
fn restat(d: &mut [u8], m: &Mon, at: usize) {
    let (mut ivs, mut evs) = ([0; 6], [0; 6]);
    for (i, &gba) in GBA_ORDER.iter().enumerate() {
        ivs[gba] = d[at + m.ivs + (i + 1) * m.iv_step - 1].into();
        evs[gba] = u16_at(d, at + m.evs + i * 2).into();
    }
    let nature = (u32_at(d, at + m.personality) % 25) as usize;
    let Some(stats) = calc_stats(u16_at(d, at).into(), ivs, evs, d[at + m.level].into(), nature) else { return };
    let (full, now) = (u16_at(d, at + m.stats), u16_at(d, at + m.health));
    for (i, &gba) in GBA_ORDER.iter().enumerate() {
        put16(d, at + m.stats + i * 2, stats[gba] as u16);
    }
    let most = stats[0] as u16;
    put16(d, at + m.health, if now >= full { most } else { now.min(most) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn file(g: &Game, saves: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut out = vec![0; 0x40 + g.size];
        for (i, (count, save)) in saves.iter().enumerate() {
            let mut save = save.clone();
            put32(&mut save, 4, *count);
            reseal(&mut save);
            scramble(&mut save, false);
            let at = 0x40 + FIRST + i * g.slot;
            out[at..at + g.slot].copy_from_slice(&save);
        }
        out
    }

    /// One Bulbasaur in the party and one that was a Shadow Pokémon in the first box.
    fn save(g: &Game) -> Vec<u8> {
        let mut d = vec![0; g.slot];
        if g.kind == XD {
            for (i, at) in [(1, 0x90), (2, 0xA10), (7, 0xE270)] {
                put16(&mut d, 0x40 + i * 4, at);
            }
            put16(&mut d, 0x20 + 14, 0x2400);
        }
        let p = places(g, &d).unwrap();
        for (i, u) in "RED".encode_utf16().enumerate() {
            put16(&mut d, p.trainer + i * 2, u);
        }
        put32(&mut d, p.money, 500);
        let m = &g.mon;
        for (n, at) in [p.party, p.boxes + 0x14].into_iter().enumerate() {
            put16(&mut d, at, 1);
            d[at + m.level] = 5;
            put32(&mut d, at + m.experience, exp_for(3, 5));
            put32(&mut d, at + m.personality, 25 * (n as u32 + 1));
            put16(&mut d, at + m.moves, 33);
            restat(&mut d, m, at);
            put16(&mut d, at + m.shadow, n as u16);
        }
        match shadow_entry(g, &p, &d, p.boxes + 0x14) {
            Some(e) => {
                put32(&mut d, e + 0x1C, 50);
                put32(&mut d, e + 0x24, 900);
            }
            None => put32(&mut d, p.boxes + 0x14 + 0xDC, 900),
        }
        // A pocket with no room left.
        for i in 0..g.pockets[0].slots {
            put16(&mut d, p.bag + i * 4, 13 + i as u16);
            put16(&mut d, p.bag + i * 4 + 2, 3);
        }
        d
    }

    #[test]
    fn names_and_tables_line_up() {
        assert_eq!(PP.split(' ').count(), tables().moves.len());
        for g in &GAMES {
            for p in g.pockets {
                let mut names: Vec<String> = (1..600).filter(|&i| (p.items)(i)).map(|i| item_name(g, i)).collect();
                let n = names.len();
                names.sort();
                names.dedup();
                assert_eq!(names.len(), n, "{} {}", g.kind, p.title);
                assert!(names.iter().all(|n| !n.starts_with("Item ")), "{names:?}");
            }
        }
    }

    #[test]
    fn both_games_edit() {
        for g in &GAMES {
            let older = save(g);
            let mut newer = older.clone();
            put32(&mut newer, places(g, &older).unwrap().money, 700);
            let raw = file(g, &[(3, older), (4, newer)]);
            let mut doc = parse(&raw).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), raw);
            assert_eq!(doc.view.pointer("/Trainer/Money"), Some(&Value::from(700)), "the newest save");
            assert_eq!(doc.view.pointer("/Pokémon/Box 1-01/Heart gauge"), Some(&Value::from(900)));
            assert!(!doc.editable.contains_key("/Pokémon/Box 1-01/Level"));
            let sets = [
                ("/Trainer/Money", Value::from(9_999_999)),
                ("/Pokémon/Party 1/Level", 50.into()),
                ("/Pokémon/Party 1/IVs/Speed", 31.into()),
                ("/Pokémon/Party 1/EVs/HP", 252.into()),
                ("/Pokémon/Party 1/Moves/Move 1", "Surf".into()),
                ("/Pokémon/Party 1/Moves/Move 2", "Cut".into()),
                ("/Pokémon/Party 1/Held item", "Leftovers".into()),
                ("/Pokémon/Box 1-01/Heart gauge", 0.into()),
                ("/Items/Super Potion", 0.into()),
                ("/Items/Rare Candy", 99.into()),
                ("/TMs/TM26", 1.into()),
            ];
            for (p, v) in &sets {
                doc.set(p, v.clone()).unwrap_or_else(|e| panic!("{p}: {e}"));
            }
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert!(doc.agrees_with(&again));
            for (p, v) in &sets {
                assert_eq!(again.view.pointer(p), Some(v), "{p}");
            }
            let (_, _, d) = newest(&out).unwrap();
            let p = places(g, &d).unwrap();
            // Bulbasaur: base HP 45 and Speed 45 at level 50.
            assert_eq!(u16_at(&d, p.party + g.mon.stats), (90 + 63) / 2 + 60);
            assert_eq!(u16_at(&d, p.party + g.mon.stats + 10), (90 + 31) / 2 + 5);
            assert_eq!(u32_at(&d, p.party + g.mon.experience), 117_360);
            for i in 0..3 {
                doc.set(&format!("/Pokémon/Party 1/EVs/{}", STATS[i]), 200.into()).unwrap();
            }
            assert!(doc.to_bytes().is_err(), "too many EVs");
        }
    }

    #[test]
    fn a_damaged_save_falls_back_to_the_one_before() {
        for g in &GAMES {
            let mut raw = file(g, &[(3, save(g)), (4, save(g))]);
            raw[0x40 + FIRST + g.slot + 0x2000] ^= 1;
            assert_eq!(newest(&raw).unwrap().1, 0x40 + FIRST);
            raw[0x40 + FIRST + 0x2000] ^= 1;
            assert!(!looks(&raw));
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        for g in &GAMES {
            crate::edit_fuzz::edits_hold("sample", &file(g, &[(3, save(g)), (4, save(g))]), 30);
        }
    }
}
