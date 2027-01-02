//! Castlevania and Quest 64 on the Nintendo 64, Sonic 3 and Soleil on the Genesis, and Tales of
//! Phantasia on the PlayStation, for the same table (see the parent modules).

use super::*;
use crate::fmt::{mpk, ps1};

pub const CASTLEVANIA: &str = "Castlevania (Nintendo 64) save";
pub const QUEST: &str = "Quest 64 save";
pub const SONIC: &str = "Sonic 3 save";
pub const SOLEIL: &str = "Soleil save";
pub const PHANTASIA: &str = "Tales of Phantasia save";

const PACK: usize = 150;

/// The European Castlevania keeps four bytes more in front of its values than the others.
fn earlier(key: &str) -> usize {
    if key == "cve" { 0 } else { 4 }
}

pub fn slots(key: &str, d: &[u8]) -> Vec<(String, usize)> {
    let name = |s: usize| format!("Slot {}", s + 1);
    let one = |yes: bool| if yes { vec![("Value".to_string(), 0)] } else { vec![] };
    match key {
        "cve" | "cvu" if d.len() == 0x900 => {
            let good = |at: usize| has(d, at + 0x1C8 - 2 * earlier(key), &castle_sums(d, at, earlier(key)));
            let used = |at: usize| d[at..at + 0x1C0].iter().any(|b| *b != 0);
            let all = (0..4).map(|s| s * 0x200).all(good);
            (0..4).filter(|s| all && used(s * 0x200)).map(|s| (name(s), s * 0x200)).collect()
        }
        // Outside of a Controller Pak there is one slot, behind a header.
        "cvj" if [0x200, 0x800, 0x48800].contains(&d.len()) && d.starts_with(b"KCEK Format 1209") => {
            if d[0x10..0x1D0].iter().any(|b| *b != 0) && has(d, 0x1D0, &castle_sums(d, 0x10, 4)) { vec![(name(0), 0x10)] } else { vec![] }
        }
        // The code of the game was put in front of the notes (see `inner`).
        "q64" if d.starts_with(b"NET") && d.len() > 4 && (d.len() - 4) % 0x200 == 0 => {
            let word = |at: usize| u16::from_be_bytes([d[at], d[at + 1]]);
            (0..(d.len() - 4) / 0x200).filter(|s| (1..=500).contains(&word(s * 0x200 + 10)) && word(s * 0x200 + 14) <= 500).map(|s| (name(s), s * 0x200)).collect()
        }
        "s3k" if d.len() <= 0x10000 => one(SONIC_BLOCKS.iter().any(|b| !sonic_slots(d, b).is_empty())),
        "soleil" if d.len() <= 0x10000 => (0..4).map(|s| (name(s), s * 0x800)).filter(|&(_, at)| has(d, at + 2, b"RAGN") && has(d, at + 0xAA, &soleil_sum(d, at))).collect(),
        "top" => one(d.len() == 0x2000 && ps1::is_save(d, 1) && le32_or_0(d, 0x1FFC) != 0 && le32_or_0(d, 0x5FC) != 0 && has(d, 0x5FC, &phantasia_sum(d, 0x400, 0x5FC)) && has(d, 0x1FFC, &phantasia_sum(d, 0, 0x1FFC))),
        _ => library::slots(key, d),
    }
}

fn castle_sums(d: &[u8], at: usize, earlier: usize) -> [u8; 8] {
    let Some(part) = d.get(at..at + 0xE4 - earlier) else { return [0xFF; 8] };
    let sum: u32 = part.iter().map(|b| u32::from(*b)).sum();
    let xor = part.chunks_exact(4).fold(0, |x, w| x ^ u32::from_be_bytes([w[0], w[1], w[2], w[3]]));
    let mut out = [0; 8];
    out[..4].copy_from_slice(&sum.to_be_bytes());
    out[4..].copy_from_slice(&xor.to_be_bytes());
    out
}

fn soleil_sum(d: &[u8], at: usize) -> [u8; 2] {
    d.get(at..at + 0xAA).unwrap_or_default().chunks_exact(2).fold(0u16, |s, w| s.wrapping_add(u16::from_be_bytes([w[0], w[1]]))).to_be_bytes()
}

fn phantasia_sum(d: &[u8], from: usize, to: usize) -> [u8; 4] {
    d[from..to].iter().map(|b| u32::from(*b)).sum::<u32>().to_le_bytes()
}

/// Sonic 3 and Sonic 3 & Knuckles keep their slots apart: the start, how many slots of what size,
/// the mark behind them (then a sum), and how far away the second copy is.
struct Block {
    group: &'static str,
    at: usize,
    count: usize,
    size: usize,
    mark: &'static [u8; 2],
    copy: usize,
}

const SONIC_BLOCKS: [Block; 2] = [
    Block { group: "Sonic 3", at: 0xB4, count: 6, size: 8, mark: b"LD", copy: 0x46 },
    Block { group: "Sonic 3 & Knuckles", at: 0x140, count: 8, size: 10, mark: b"BD", copy: 0x56 },
];

impl Block {
    fn mark_at(&self) -> usize {
        self.at + self.count * self.size
    }

    fn sum(&self, d: &[u8]) -> [u8; 2] {
        let words = d.get(self.at..self.mark_at() + 2).unwrap_or_default().chunks_exact(2);
        let sum = words.fold(0u16, |s, w| {
            let s = s ^ u16::from_be_bytes([w[0], w[1]]);
            if s & 1 == 1 { s >> 1 ^ 0x8810 } else { s >> 1 }
        });
        sum.to_be_bytes()
    }
}

/// The slots in use of one of the two games, from the start of the file.
fn sonic_slots(d: &[u8], b: &Block) -> Vec<(String, usize)> {
    let good = has(d, b.mark_at(), b.mark) && has(d, b.mark_at() + 2, &b.sum(d));
    (0..b.count).filter(|s| good && d[b.at + s * b.size] & 0x80 == 0).map(|s| (format!("Slot {}", s + 1), s * b.size)).collect()
}

fn castlevania(code: &[u8; 4]) -> bool {
    code == b"ND3P" || code == b"ND3E"
}

fn quest(code: &[u8; 4]) -> bool {
    code.starts_with(b"NET")
}

/// Saves on a Controller Pak, and Genesis saves with every second byte unused.
pub fn inner(d: &[u8]) -> Option<(Vec<u8>, Wrap)> {
    if let Some((_, data)) = mpk::take(d, castlevania, false) {
        return Some((data, |outer, new| mpk::put(outer, new, castlevania, false)));
    }
    if let Some((codes, data)) = mpk::take(d, quest, true) {
        return Some(([&codes[0][..], &data].concat(), |outer, new| mpk::put(outer, new.get(4..).unwrap_or_default(), quest, true)));
    }
    if !(0x200..=0x20000).contains(&d.len()) || d.len() % 2 == 1 || !d[..0x200].iter().step_by(2).all(|b| *b == d[0] && (*b == 0 || *b == 0xFF)) {
        return None;
    }
    let half: Vec<u8> = d.iter().skip(1).step_by(2).copied().collect();
    let ours = SONIC_BLOCKS.iter().any(|b| has(&half, b.mark_at(), b.mark)) || (0..4).any(|s| has(&half, s * 0x800 + 2, b"RAGN"));
    ours.then_some((half, |outer, new| {
        let mut o = outer.to_vec();
        for (to, b) in o.iter_mut().skip(1).step_by(2).zip(new) {
            *to = *b;
        }
        o
    }))
}

pub fn columns(key: &str, group: &str, d: &[u8], slots: &[(String, usize)]) -> Option<Vec<(String, usize)>> {
    Some(match (key, group) {
        ("cve" | "cvu" | "cvj", "Status" | "Items") => slots.iter().map(|(s, at)| (s.clone(), at.wrapping_sub(earlier(key)))).collect(),
        ("s3k", _) => sonic_slots(d, SONIC_BLOCKS.iter().find(|b| b.group == group)?),
        // The last two of the eight aren't the player's.
        ("top", "Party" | "Gear") => (0..8).filter_map(|i| Some((PARTY.get(usize::from(le16_or_0(d, 0x600 + i * HERO)).checked_sub(1)?)?.to_string(), i * HERO))).collect(),
        _ => return library::columns(key, group, d),
    })
}

const PARTY: &[&str] = &["Cress", "Mint", "Arche", "Claus", "Chester", "Suzu"];
const HERO: usize = 0xA0;

/// Where a value of these games is shown, when not under its row and column.
pub fn place<'a>(key: &str, group: &'a str, name: &'a str, column: &'a str) -> Option<[&'a str; 3]> {
    (group == "Fixed" && key.starts_with("cv")).then_some(["Status", name, column]).or_else(|| library::place(key, group, name))
}

/// Where the list of saves of Tales of Phantasia keeps its copy of a hero's value.
fn preview(at: usize) -> usize {
    let hero = (at - 0x600) / HERO;
    let to = match (at - 0x600) % HERO {
        2 => 0x40A,
        0x16 => 0x41C,
        0x18 => 0x41E,
        0x1C => 0x420,
        _ => 0x422,
    };
    to + hero * 0x20
}

/// Shows a value kept in a way of its own; false when the row's kind is a common one.
pub fn value(b: &mut Builder, r: &Row, path: &[&str], at: usize, d: &[u8]) -> bool {
    let raw = d[at];
    let word = || i64::from(le16_or_0(d, at));
    match r.kind {
        // Only a story under way can go on from another zone.
        "s3zone" => match &r.list {
            Some(list) if list.has(u64::from(raw)) && d[at - 3] == 0 => {
                b.pick_from(path, at, Kind::U8, list);
            }
            list => b.info(path, list.as_ref().and_then(|l| l.name(u64::from(raw))).map_or_else(|| Value::from(raw), Value::from)),
        },
        "pack" => {
            let Some(bag) = d.get(at..at + PACK) else { return true };
            let n = bag.iter().filter(|i| i64::from(**i) == r.lo).count() as i64;
            let free = bag.iter().filter(|i| **i == 0xFF).count() as i64;
            b.count(path, n, 0, n + free, format!("pack:{at}:{}", r.lo));
        }
        "topcopy" => {
            let now = i64::from(le32_or_0(d, at));
            b.ranged(path, at, Kind::U32, r.lo, r.hi.max(now));
            b.mirror(path, if at == 0xB14 { 0x50C } else { 0x514 });
        }
        "toplevel" => {
            b.count(path, word(), r.lo.min(word()), r.hi.max(word()), format!("toplevel:{at}"));
            b.moves(path);
        }
        "topexp" => b.info(path, le32_or_0(d, at)),
        "topnow" => {
            b.ranged(path, at, Kind::U16, r.lo.min(word()), r.hi.max(word()));
            b.mirror(path, preview(at));
        }
        // These are kept with and without what accessories add.
        "topmax" | "topstat2" | "topstat4" => {
            let back = if r.kind == "topstat4" { 4 } else { 2 };
            let more = word() - i64::from(le16_or_0(d, at - back));
            b.ranged(path, at, Kind::U16, r.lo.max(more).min(word()), r.hi.max(word()));
            b.mirror_less(path, at - back, more);
            if r.kind == "topmax" {
                b.mirror(path, preview(at));
            }
        }
        "found" => b.choose_at(path, raw >> r.lo & 1 == 1, format!("found:{at}:{}", r.lo)),
        "gear16" => b.info(path, r.list.as_ref().and_then(|l| l.name(word() as u64)).map_or_else(|| Value::from(word()), Value::from)),
        "mastery" if raw <= 100 || raw == 0xFF => b.count(path, i64::from(raw.min(100)), r.lo, r.hi, format!("mastery:{at}")),
        "mastery" => b.info(path, raw),
        "stock" => b.count(path, i64::from(raw), 0, r.hi.max(i64::from(raw)), format!("stock:{at}:{}", r.lo)),
        _ => return library::value(b, r, path, at, d),
    }
    true
}

/// Writes what isn't a plain number (see `value`).
pub fn change(d: &mut [u8], kind: &str, at: usize, id: Option<usize>, value: &str) -> Option<Result<(), String>> {
    let number = || value.parse::<usize>().map_err(|_| problem!(Whole).to_string());
    let full = || "There is no room left in this bag.".to_string();
    let id = id.unwrap_or(0);
    Some(match kind {
        "pack" => number().and_then(|n| {
            let bag = &mut d[at..at + PACK];
            let mut now: Vec<u8> = bag.iter().copied().filter(|i| *i != 0xFF).collect();
            while now.iter().filter(|i| usize::from(**i) == id).count() > n {
                if let Some(last) = now.iter().rposition(|i| usize::from(*i) == id) {
                    now.remove(last);
                }
            }
            let have = now.iter().filter(|i| usize::from(**i) == id).count();
            now.resize(now.len() + n - have, id as u8);
            if now.len() > PACK {
                return Err(full());
            }
            now.resize(PACK, 0xFF);
            bag.copy_from_slice(&now);
            Ok(())
        }),
        // Finding a thing is an event of its own, which stays when the thing is used up.
        "found" => FOUND.get(id).map_or(Ok(()), |(to, to_bit)| {
            let on = value == "true";
            flag(d, at, id, on);
            flag(d, at - 0x7E + to, *to_bit, on);
            let sum = soleil_sum(d, at - 0x7E);
            put(d, at - 0x7E + 0xAA, &sum);
            Ok(())
        }),
        "toplevel" => number().map(|n| {
            let (exp, next) = (phantasia_exp(n), if n < 999 { phantasia_exp(n + 1) } else { phantasia_exp(n) });
            for at in [at, preview(at)] {
                put(d, at, &(n as u16).to_le_bytes());
                put(d, at + 2, &exp.to_le_bytes());
                put(d, at + 6, &(next - exp).to_le_bytes());
            }
        }),
        "mastery" => number().map(|n| d[at] = if n >= 100 { 0xFF } else { n as u8 }),
        "stock" => number().and_then(|n| {
            // The order they are listed in comes after how many there are of each.
            let list = at - id + 0x200;
            let place = |d: &[u8], id: usize| (0..0x17A).map(|i| list + i * 2).find(|&p| usize::from(le16_or_0(d, p)) == id);
            match (place(d, id), n) {
                (Some(p), 0) => put(d, p, &[0, 0]),
                (None, 1..) => put(d, place(d, 0).ok_or_else(full)?, &(id as u16).to_le_bytes()),
                _ => {}
            }
            d[at] = n as u8;
            Ok(())
        }),
        _ => return library::change(d, kind, at, value),
    })
}

/// Where Soleil keeps that each of its eight things was found, from the start of a slot.
const FOUND: [(usize, usize); 8] = [(0xC, 6), (0x1B, 3), (0x1B, 4), (0x1B, 7), (0x17, 0), (0x1F, 7), (0x21, 1), (0x2B, 5)];

/// The experience a level of Tales of Phantasia starts at.
fn phantasia_exp(level: usize) -> u32 {
    match PHANTASIA_LEVELS.get(level.max(1) - 1) {
        Some(exp) => *exp,
        None => PHANTASIA_LEVELS[98] + (level.min(999) as u32 - 99) * 106_920,
    }
}

#[rustfmt::skip]
const PHANTASIA_LEVELS: [u32; 99] = [
    0, 10, 35, 85, 170, 300, 485, 735, 1060, 1470, 1975,
    2707, 3577, 4597, 5779, 7135, 8677, 10417, 12367, 14539, 16945, 20039,
    23434, 27144, 31183, 35565, 40304, 45414, 50909, 56803, 63110, 70806, 79006,
    87726, 96982, 106790, 117166, 128126, 139686, 151862, 164670, 179808, 195693, 212343,
    229776, 248010, 267063, 286953, 307698, 329316, 351825, 377845, 404895, 432995, 462165,
    492425, 523795, 556295, 589945, 624765, 660775, 701717, 744012, 787682, 832749, 879235,
    927162, 976552, 1027427, 1079809, 1133720, 1194224, 1256444, 1320404, 1386128, 1453640, 1522964,
    1594124, 1667144, 1742048, 1818860, 1904166, 1991591, 2081161, 2172902, 2266840, 2363001, 2461411,
    2562096, 2665082, 2770395, 2886343, 3004853, 3125953, 3249671, 3376035, 3505073, 3636813, 3771283,
];

/// What a jewel or key of Castlevania sets besides its own count: its place in the list of items,
/// where taking it is kept, and for a key whether it was used.
const KEPT: [(usize, usize, usize, usize, usize); 16] = [
    (0, 0x0, 5, 0, 0),
    (1, 0x13, 7, 0, 0),
    (2, 0x12, 7, 0, 0),
    (22, 0x4, 4, 0x4, 7),
    (23, 0x2B, 6, 0x2A, 5),
    (24, 0x4, 1, 0x4, 5),
    (25, 0x4, 3, 0x4, 6),
    (26, 0x2F, 5, 0x2D, 0),
    (27, 0xD, 6, 0xD, 7),
    (28, 0x12, 0, 0x13, 6),
    (29, 0x3F, 0, 0x3E, 1),
    (30, 0x3F, 1, 0x3E, 2),
    (31, 0x3F, 2, 0x3E, 3),
    (32, 0x15, 2, 0x15, 5),
    (33, 0x15, 3, 0x15, 6),
    (34, 0x15, 4, 0x15, 7),
];

fn seal_castle(d: &mut [u8], touched: &[usize], key: &str) {
    let first = if key == "cvj" { 0x10 } else { 0 };
    let back = earlier(key);
    let len = d.len();
    for at in (0..4).map(|s| first + s * 0x200).filter(|at| at + 0x1C8 <= len && touched.iter().any(|t| (*at..at + 0x200).contains(t))) {
        let bag = at + 0x6B - back;
        for (item, took, bit, other, other_bit) in KEPT.into_iter().filter(|k| touched.contains(&(bag + k.0))) {
            // Outside of America there is a third jewel in the list.
            if key == "cvu" && item == 2 {
                continue;
            }
            let have = d[bag + item] != 0;
            let who = usize::from(d[at + 0x5D - back] & 1);
            if item > 2 {
                let used = d[at + other] >> other_bit & 1 == 1;
                flag(d, at + took, bit, have || used);
            } else {
                // The American game tells the second jewel of one hero from the other's.
                // What it unlocks has a row of its own on the screen.
                let took = if key == "cvu" && item == 1 { took - who } else { took };
                flag(d, at + took, bit, have);
            }
        }
        let sums = castle_sums(d, at, back);
        put(d, at + 0x1C8 - 2 * back, &sums);
    }
}

/// The step that makes a game's own checks again after an edit.
pub fn seal_of(key: &str) -> Option<Checksum> {
    Some(Checksum::Touched(match key {
        "cve" => |d, at| seal_castle(d, at, "cve"),
        "cvu" => |d, at| seal_castle(d, at, "cvu"),
        "cvj" => |d, at| seal_castle(d, at, "cvj"),
        // It has none.
        "q64" => |_, _| {},
        "s3k" => |d, touched| {
            for b in &SONIC_BLOCKS {
                let end = b.mark_at() + 4;
                if !touched.iter().any(|t| (b.at..end).contains(t)) {
                    continue;
                }
                for s in (0..b.count).filter(|_| b.size == 8) {
                    // How many emeralds there are is kept in front of them.
                    d[b.at + s * 8 + 5] = if d[b.at + s * 8] & 0x80 == 0 { d[b.at + s * 8 + 6].count_ones() as u8 } else { d[b.at + s * 8 + 5] };
                }
                let sum = b.sum(d);
                put(d, end - 2, &sum);
                if has(d, b.mark_at() + b.copy, b.mark) && end + b.copy <= d.len() {
                    d.copy_within(b.at..end, b.at + b.copy);
                }
            }
        },
        "soleil" => |d, touched| {
            for at in (0..4).map(|s| s * 0x800).filter(|at| touched.iter().any(|t| (*at..at + 0xAA).contains(t))) {
                if touched.iter().any(|t| (at + 0x6B..at + 0x6E).contains(t)) {
                    // Those that aren't walking along wait to be picked; one that left can't walk along.
                    d.copy_within(at + 0x6B..at + 0x6E, at + 0x6F);
                    for with in [at + 0x72, at + 0x74] {
                        let n = usize::from(d[with + 1]);
                        if (5..20).contains(&n) {
                            if d[at + 0x6D - n / 8] >> (n % 8) & 1 == 1 {
                                flag(d, at + 0x71 - n / 8, n % 8, false);
                            } else {
                                put(d, with, &[0, 0]);
                            }
                        }
                    }
                }
                let sum = soleil_sum(d, at);
                put(d, at + 0xAA, &sum);
            }
        },
        "top" => |d, _| {
            let sum = phantasia_sum(d, 0x400, 0x5FC);
            put(d, 0x5FC, &sum);
            let sum = phantasia_sum(d, 0, 0x1FFC);
            put(d, 0x1FFC, &sum);
        },
        _ => return library::seal_of(key),
    }))
}

/// A small save of a game with one slot in use, for the tests of the parent modules.
#[cfg(any(test, feature = "testing"))]
pub fn sample(key: &str) -> Vec<u8> {
    if library::seal_of(key).is_some() {
        return library::sample(key);
    }
    let (mut d, touched) = match key {
        "cve" | "cvu" => (vec![0; 0x900], 0x260),
        "cvj" => (b"KCEK Format 1209".iter().copied().chain([0; 0x1F0]).collect(), 0x60),
        "q64" => (b"NETE".iter().copied().chain([0; 0x200]).collect(), 0),
        "s3k" => (vec![0; 0x1EA], 0),
        _ => (vec![0; 0x2000], 0),
    };
    match key {
        "q64" => {
            put(&mut d, 8, &[0, 50, 0, 50, 0, 15, 0, 15]);
            put(&mut d, 0x28, &[1; 4]);
            d[0xB4..0xB4 + PACK].fill(0xFF);
            put(&mut d, 0xB4, &[1, 3, 1]);
        }
        "s3k" => {
            for b in &SONIC_BLOCKS {
                for s in 1..b.count {
                    d[b.at + s * b.size] = 0x80;
                }
                for copy in [0, b.copy] {
                    put(&mut d, b.mark_at() + copy, b.mark);
                }
                seal_touched(key, &mut d, b.at);
            }
            d[0x148] = 3;
            return seal_touched(key, &mut d, 0x148);
        }
        "soleil" => put(&mut d, 2, b"RAGN"),
        "top" => {
            put(&mut d, 0, b"SC\x12\x01");
            d[0x400] = 1;
            for i in 0..8 {
                put(&mut d, 0x600 + i * HERO, &[i as u8 + 1, 0, 1, 0, 0, 0, 0, 0, 10]);
                put(&mut d, 0x614 + i * HERO, &[100, 0, 110, 0, 90, 0, 10, 0, 10, 0, 10]);
            }
            put(&mut d, 0xB1C + 0x77, &[2]);
            put(&mut d, 0xD1C, &[0x77]);
        }
        castle => {
            let at = if castle == "cvj" { 0x10 } else { 0x200 };
            d[at + 0x43] = 0x21;
            d[at + 0x5F - earlier(castle)] = 60;
        }
    }
    seal_touched(key, &mut d, touched)
}

#[cfg(any(test, feature = "testing"))]
fn seal_touched(key: &str, d: &mut Vec<u8>, at: usize) -> Vec<u8> {
    if let Some(Checksum::Touched(f)) = seal_of(key) {
        f(d, &[at]);
    }
    d.clone()
}
