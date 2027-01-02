//! More battery saves of the same table (see the parent module): what each game needs beyond its rows.

use super::*;
use crate::fmt::fields::Wrap;
use crate::fmt::n64data::swap32;
use serde_json::Value;

pub mod brawls;
pub mod discs;
pub mod library;
pub mod nintendo;
pub mod playstation;
pub mod quests;
pub mod voyages;

pub const FF1: &str = "Final Fantasy (NES) save";
pub const KART: &str = "Super Mario Kart save";
pub const PHANTASY: &str = "Phantasy Star save";
pub const PUNCH: &str = "Super Punch-Out!! save";
pub const YOSHI: &str = "Yoshi's Story save";
pub const SNAP: &str = "Pokémon Snap save";
pub const RUSH: &str = "Sonic Rush save";

pub fn slots(key: &str, d: &[u8]) -> Vec<(String, usize)> {
    let one = |yes: bool, at: usize| if yes { vec![("Value".to_string(), at)] } else { vec![] };
    let name = |s: usize| format!("Slot {}", s + 1);
    match key {
        "ff1" => one((0x2000..=0x8000).contains(&d.len()) && has(d, 0x4FE, &[0x55, 0xAA]) && d[0x4FD] == ff1_sum(d), 0),
        "smk" => {
            // The sum of the cups, then twenty courses with a sum each. A new file is all zeros.
            let good = d.len() == 0x800 && le16_or_0(d, 0x7F0) == cup_sum(d) && (0..20).all(|c| le16_or_0(d, 0x660 + c * 20) == byte_sum(d, 0x662 + c * 20, 0x674 + c * 20));
            one(good && d[0x660..0x7F0].iter().any(|b| *b != 0), 0)
        }
        "ps" if (0x1FF0..=0x8000).contains(&d.len()) && d.starts_with(b"PHANTASY STAR") => (0..5).filter(|s| d[0x201 + s] == 1).map(|s| (name(s), s * 0x400)).collect(),
        "spo" if (0x2000..=0x8000).contains(&d.len()) => {
            let good = (0..8).all(|s| le16_or_0(d, 0x101 + s * 0x80) == punch_sum(d, s));
            (0..8).filter(|s| good && d[6 + s] == 1).map(|s| (name(s), s * 0x80)).collect()
        }
        "ys" | "ysj" => {
            // The Japanese game keeps four more bytes before its scores.
            let japan = d.len() > 4 && d[3] & 1 == 0;
            let good = [0x800, 0x48800].contains(&d.len()) && has(d, 0x3FD, b"1u1") && has(d, 0x3FA, &yoshi_sum(d).to_be_bytes());
            one(good && japan == (key == "ysj") && (!japan || d[4] & 0x80 != 0), 0)
        }
        "snap" => one(d.len() == FLASH && has(d, 0x10, b"HAL_SNAP_V1") && (has(d, 0x20, &[0, 0, 0, 0x6C]) || has(d, 0x20, &[0, 0, 0, 0x68])) && has(d, 0, &snap_sum(d)), 0),
        "sr" => {
            if d.len() < 0x1F40 || !d.starts_with(b"sonic_rush_") {
                return vec![];
            }
            // Ten copies, written in turn: the one with the highest count is the newest.
            let good = |i: &usize| has(d, i * 0x320 + 0xC, &crate::fmt::crc32(&d[i * 0x320 + 0x10..(i + 1) * 0x320]).to_le_bytes());
            let copy = (0..10).filter(good).max_by_key(|i| (le32_or_0(d, i * 0x320 + 0x10), 10 - i));
            copy.map_or(vec![], |i| one(true, i * 0x320))
        }
        _ => discs::slots(key, d),
    }
}

const FLASH: usize = 0x20000;

/// Pokémon Snap keeps its flash alone or inside an emulator's file for all of a cartridge's
/// memory, and often with every four bytes turned around.
pub fn inner(d: &[u8]) -> Option<(Vec<u8>, Wrap)> {
    let at = match d.len() {
        FLASH => 0,
        0x48800 => 0x28800,
        _ => return voyages::inner(d),
    };
    let flash = d.get(at..at + FLASH)?;
    if has(flash, 0x10, b"HAL_SNAP_V1") {
        return (at > 0).then(|| (flash.to_vec(), put_flash as Wrap));
    }
    if has(flash, 0x10, b"_LAH") {
        return Some((swap32(flash), put_flash as Wrap));
    }
    voyages::inner(d)
}

fn put_flash(outer: &[u8], new: &[u8]) -> Vec<u8> {
    let mut o = outer.to_vec();
    let at = o.len() - FLASH;
    let new = if has(outer, at + 0x10, b"_LAH") { swap32(new) } else { new.to_vec() };
    put(&mut o, at, &new);
    o
}

const HEROES: &[&str] = &["Alis", "Myau", "Odin", "Noah"];

pub fn columns(key: &str, group: &str, d: &[u8], slots: &[(String, usize)]) -> Option<Vec<(String, usize)>> {
    Some(match (key, group) {
        ("ff1", "Party" | "Weapons" | "Armor" | "Spells" | "Spell charges") => (0..4).map(|i| (format!("Hero {}", i + 1), i * 0x40)).collect(),
        // How many have joined comes after the party.
        ("ps", "Party") => slots.iter().flat_map(|(s, at)| HEROES.iter().enumerate().take(usize::from(d[at + 0x5F0]) + 1).map(move |(i, h)| (format!("{s}: {h}"), at + i * 0x10))).collect(),
        ("snap", g) if g != "Challenge scores" && d[0x23] == 0x68 => vec![("Value".to_string(), 0usize.wrapping_sub(4))],
        _ => return discs::columns(key, group, d, slots),
    })
}

/// Shows a value kept in a way of its own; false when the row's kind is a common one.
pub fn value(b: &mut Builder, r: &Row, path: &[&str], at: usize, base: usize, d: &[u8]) -> bool {
    let Some(&raw) = d.get(at) else { return true };
    match r.kind {
        // One less than the game shows.
        "less8" => {
            b.bits(path, at, Kind::U8, 0, 8, 1, r.lo, r.hi.max(i64::from(raw) + 1));
        }
        // Kept once as an item and once as what lets the party onto the rivers.
        "canoe" => {
            b.tick(path, at, Kind::U8, 0);
            b.mirror(path, at - 0x1F);
        }
        "info16" => b.info(path, le16_or_0(d, at)),
        // What is worn has the highest bit, and its stats are already counted in.
        "worn" => {
            let now = r.list.as_ref().and_then(|l| l.name(u64::from(raw & 0x7F)));
            match (raw & 0x80 != 0, now) {
                (true, Some(n)) => b.info(path, n),
                (false, Some(_)) => {
                    b.pick_from(path, at, Kind::U8, r.list.as_ref().unwrap());
                }
                _ => b.info(path, raw),
            }
        }
        // How many places of a bag of 24 hold this item.
        "own" => {
            let Some(bag) = d.get(at..at + BAG) else { return true };
            let n = bag.iter().filter(|i| i64::from(**i) == r.lo).count() as i64;
            let free = bag.iter().filter(|i| **i == 0).count() as i64;
            b.count(path, n, 0, n + free, format!("own:{at}:{}", r.lo));
        }
        // Hundredths, seconds and minutes as they read, each in a byte.
        "csm" => {
            if let Some(n) = kart_time(d, at) {
                b.count(path, n, r.lo, r.hi, format!("csm:{at}"));
            }
        }
        "driver" => {
            if raw & 15 != 10 {
                let options = &tables().lists[r.options];
                b.pick_bits(path, at, Kind::U8, 4, 4, options);
            }
        }
        "beaten" => {
            let names: Vec<String> = tables().lists[r.options].iter().map(|(n, _)| n.clone()).collect();
            let now = beaten(d, base).min(names.len() - 1);
            b.option_at(path, names, now, format!("beaten:{base}"));
            b.moves(path);
        }
        "wins" if beaten(d, base) == 0 => b.info(path, 0),
        "wins" => {
            b.ranged(path, at, Kind::U8, beaten(d, base) as i64, r.hi);
            b.follows(path);
        }
        "title4" if beaten(d, base) >= (at - base - 0x110 + 1) * 4 => {
            b.bits(path, at, Kind::U8, 0, 4, 0, r.lo, r.hi.max(i64::from(raw & 15)));
        }
        "digits" if beaten(d, base) >= ((at - base - 0x164) / 6 + 1) * 4 => {
            let n = d[at..at + 6].iter().rev().fold(0, |n, x| n * 10 + i64::from(x & 15));
            b.count(path, n, r.lo, r.hi.max(n), format!("digits:{at}"));
        }
        "fight" if beaten(d, base) > (at - base - 0x114) / 5 && raw < 10 => {
            let n = [4, 3, 2, 1, 0].iter().zip([10, 6, 10, 10, 10]).fold(0, |n, (i, base)| n * base + i64::from(d[at + i] & 15));
            b.count(path, n, r.lo, r.hi, format!("fight:{at}"));
        }
        "title4" | "digits" | "fight" => {}
        // Only a page with a picture has a score.
        "photo" => {
            let score = d.get(at..at + 4).map_or(0, |s| i64::from(u32::from_be_bytes([s[0], s[1], s[2], s[3]])));
            if score > 0 {
                b.big_endian = true;
                b.ranged(path, at, Kind::U32, r.lo, r.hi.max(score));
            }
        }
        _ => return discs::value(b, r, path, at, d),
    }
    true
}

/// Is `other` the career of Super Punch-Out!! that `view` asks for? Fewer opponents beaten leave
/// out the times and circuits after them, and there are at least as many wins as opponents beaten.
pub fn same_career(view: &Value, other: &Value) -> bool {
    let of = |v: &Value, row: &str, slot: &str| v.get("Career")?.get(row)?.get(slot).cloned();
    let beaten = |slot: &str| {
        let name = of(view, "Last opponent beaten", slot)?;
        tables().lists["spo.last"].iter().position(|(n, _)| name == n.as_str())
    };
    view.as_object().into_iter().flatten().all(|(group, rows)| {
        rows.as_object().into_iter().flatten().all(|(row, slots)| {
            slots.as_object().into_iter().flatten().all(|(slot, want)| {
                let Some(n) = beaten(slot) else { return false };
                match other.get(group).and_then(|g| g.get(row)?.get(slot)) {
                    Some(got) if row == "Wins" => got.as_u64() == Some(if n == 0 { 0 } else { want.as_u64().unwrap_or(0).max(n as u64) }),
                    Some(got) => got == want,
                    None => {
                        let needs = match group.as_str() {
                            "Best times" => tables().rows["spo"].iter().filter(|r| r.group == "Best times").position(|r| r.name == row).map(|i| i + 1),
                            _ => ["Minor", "Major", "World", "Special"].iter().position(|c| row.starts_with(c)).map(|c| (c + 1) * 4),
                        };
                        needs.is_some_and(|k| n < k)
                    }
                }
            })
        })
    })
}

const BAG: usize = 24;

fn bcd(b: u8) -> Option<i64> {
    (b >> 4 < 10 && b & 15 < 10).then(|| i64::from(b >> 4) * 10 + i64::from(b & 15))
}

/// A record of Super Mario Kart in hundredths, or nothing where there is none yet.
fn kart_time(d: &[u8], at: usize) -> Option<i64> {
    let m = bcd(d[at + 2] & 15)?;
    Some(m * 6000 + bcd(d[at + 1])? * 100 + bcd(d[at])?)
}

/// How many opponents a player of Super Punch-Out!! has beaten.
fn beaten(d: &[u8], slot: usize) -> usize {
    if d[slot + 0x17E] == 0 { 0 } else { usize::from(d[slot + 0x105]) + 1 }
}

/// Writes what isn't a plain number (see `value`).
pub fn change(d: &mut [u8], kind: &str, at: usize, id: Option<usize>, value: &str) -> Option<Result<(), String>> {
    let number = || value.parse::<usize>().map_err(|_| problem!(Whole).to_string());
    let digits = |n: usize| (n / 10 << 4 | n % 10) as u8;
    let done = match kind {
        "own" => number().and_then(|n| {
            let id = id.unwrap_or(0) as u8;
            let mut left = n;
            let mut bag: Vec<u8> = d[at..at + BAG].iter().copied().filter(|&i| i != 0).collect();
            // The first copies stay where they are.
            bag.retain(|&i| {
                let keep = i != id || left > 0;
                left -= usize::from(i == id && keep);
                keep
            });
            bag.extend(std::iter::repeat_n(id, left));
            if bag.len() > BAG {
                return Err(crate::i18n::tr("There is no room left in this bag.").into());
            }
            // The number of items comes after them.
            d[at + 0x22] = bag.len() as u8;
            bag.resize(BAG, 0);
            put(d, at, &bag);
            Ok(())
        }),
        "csm" => number().map(|n| put(d, at, &[digits(n % 100), digits(n / 100 % 60), d[at + 2] & 0xF0 | (n / 6000) as u8])),
        "digits" => number().and_then(|n| {
            if n % 10 != 0 {
                return Err(crate::i18n::tr("This amount has to be a multiple of 10.").into());
            }
            for i in 0..6 {
                d[at + i] = (n / 10usize.pow(i as u32) % 10) as u8;
            }
            Ok(())
        }),
        // Someone not beaten (any more) has no time.
        "fight" if beaten(d, (at - 0x100) & !0x7F) <= ((at & 0x7F) - 0x14) / 5 => Ok(()),
        "fight" => number().map(|n| put(d, at, &[(n % 10) as u8, (n / 10 % 10) as u8, (n / 100 % 10) as u8, (n / 1000 % 6) as u8, (n / 6000) as u8])),
        "beaten" => {
            let n = tables().lists["spo.last"].iter().position(|(o, _)| o == value).unwrap_or(0);
            // Then come the first opponent of the circuit under way and the last one beaten.
            put(d, at + 0x104, &[((n + 1) / 4 * 4) as u8, n.saturating_sub(1) as u8]);
            d[at + 0x17E] = if n == 0 { 0 } else { d[at + 0x17E].max(n as u8) };
            for c in 0..4 {
                let t = at + 0x110 + c;
                d[t] = d[t] & 15 | if n / 4 > c { 0x40 } else { 0 };
            }
            for o in 0..16 {
                // A fight not won yet has no time.
                let t = at + 0x118 + o * 5;
                if o >= n {
                    d[t] = 0xFF;
                } else if d[t] == 0xFF {
                    d[t] = 0;
                }
            }
            Ok(())
        }
        _ => return discs::change(d, kind, at, id, value),
    };
    Some(done)
}

/// The step that makes a game's own checks again after an edit.
pub fn seal_of(key: &str) -> Option<Checksum> {
    Some(Checksum::Touched(match key {
        "ff1" => |d, _| d[0x4FD] = ff1_sum(d),
        "smk" => |d, _| {
            let sum = cup_sum(d);
            put(d, 0x7F0, &sum.to_le_bytes());
            for c in 0..20 {
                let sum = byte_sum(d, 0x662 + c * 20, 0x674 + c * 20);
                put(d, 0x660 + c * 20, &sum.to_le_bytes());
            }
        },
        "ps" => |d, at| {
            for &t in at.iter().filter(|t| **t >= 0x500 && (**t & 0x3FF) - 0x100 < 0x40) {
                match t & 15 {
                    // Experience goes with the level, and someone with health is alive.
                    5 => {
                        let exp = PS_LEVELS[(t >> 4) & 3][usize::from(d[t]).clamp(1, 30) - 1];
                        put(d, t - 2, &exp.to_le_bytes());
                    }
                    1 => d[t - 1] = u8::from(d[t] > 0),
                    _ => {}
                }
            }
        },
        "spo" => |d, _| {
            for s in 0..8 {
                let sum = punch_sum(d, s);
                put(d, 0x101 + s * 0x80, &sum.to_le_bytes());
            }
        },
        "ys" | "ysj" => |d, _| {
            let sum = yoshi_sum(d);
            put(d, 0x3FA, &sum.to_be_bytes());
        },
        "snap" => |d, touched| {
            // The number of courses is also kept as a word of its own.
            let at = if d[0x23] == 0x68 { 0x60 } else { 0x64 };
            if touched.contains(&at) {
                d[0x53] = d[at] >> 5;
            }
            let sum = snap_sum(d);
            put(d, 0, &sum);
        },
        "sr" => |d, at| {
            let Some(copy) = at.first().map(|t| t / 0x320 * 0x320) else { return };
            // The emeralds are kept once for Sonic and once for Blaze.
            if at.contains(&(copy + 0x1B)) {
                d[copy + 0x73] = d[copy + 0x1B];
            }
            let (sonic, blaze) = (le16_or_0(d, copy + 0x18) == 0x1A, le16_or_0(d, copy + 0x70) == 0x1C);
            if at.contains(&(copy + 0x18)) {
                flag(d, copy + 0x16, 3, sonic);
            }
            if at.contains(&(copy + 0x70)) {
                flag(d, copy + 0x16, 4, blaze);
            }
            if [0x18, 0x1B, 0x70].iter().any(|o| at.contains(&(copy + o))) {
                let all = d[copy + 0x16] & 0x18 == 0x18 && d[copy + 0x1B] & 0x7F == 0x7F;
                flag(d, copy + 0x16, 5, all);
            }
            let sum = crate::fmt::crc32(&d[copy + 0x10..copy + 0x320]);
            put(d, copy + 0xC, &sum.to_le_bytes());
            // Every save is written twice.
            if copy + 0x640 <= 0x1F40 && le32_or_0(d, copy + 0x330) == le32_or_0(d, copy + 0x10) {
                d.copy_within(copy + 0xC..copy + 0x320, copy + 0x32C);
            }
        },
        _ => return discs::seal_of(key),
    }))
}

fn ff1_sum(d: &[u8]) -> u8 {
    let sum: u32 = (0x400..0x800).filter(|i| *i != 0x4FD).map(|i| u32::from(d[i])).sum();
    (sum % 255) as u8 ^ 0xFF
}

fn cup_sum(d: &[u8]) -> u16 {
    le16_or_0(d, 0x7F2).wrapping_add(le16_or_0(d, 0x7F4))
}

fn punch_sum(d: &[u8], slot: usize) -> u16 {
    let at = 0x100 + slot * 0x80;
    let sum = (at + 5..at + 0x80).fold(u16::from(d[at + 4]), |s, i| s.wrapping_add(u16::from(d[i])).wrapping_add(i as u16 - 4));
    sum ^ 0xFF
}

fn yoshi_sum(d: &[u8]) -> u16 {
    (d[..0x3FA].iter().fold(0, |s: u32, b| ((s ^ u32::from(*b)) << 1) % 0xFFFF)) as u16
}

/// MD4 of what comes after it, on numbers kept high byte first.
fn snap_sum(d: &[u8]) -> [u8; 16] {
    let end = if d[0x23] == 0x68 { 0x1EB1C } else { 0x1F2A4 };
    let word = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    let mut words: Vec<u32> = d[0x10..end].chunks_exact(4).map(word).collect();
    words.push(0x8000_0000);
    words.resize(words.len().div_ceil(16) * 16, 0);
    let last = words.len() - 2;
    words[last] = ((end as u32 - 0x10) * 8).swap_bytes();
    let mut state = [0x6745_2301u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476];
    const TURNS: [[u32; 4]; 3] = [[3, 7, 11, 19], [3, 5, 9, 13], [3, 9, 11, 15]];
    const LAST: [usize; 16] = [0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15];
    for x in words.chunks_exact(16) {
        let [mut a, mut b, mut c, mut e] = state;
        for i in 0..48 {
            let (mix, word, add) = match i / 16 {
                0 => (b & c | !b & e, i, 0),
                1 => (b & c | b & e | c & e, i % 4 * 4 + (i - 16) / 4, 0x5A82_7999),
                _ => (b ^ c ^ e, LAST[i - 32], 0x6ED9_EBA1),
            };
            let n = a.wrapping_add(mix).wrapping_add(x[word]).wrapping_add(add).rotate_left(TURNS[i / 16][i % 4]);
            (a, e, c, b) = (e, c, b, n);
        }
        for (s, n) in state.iter_mut().zip([a, b, c, e]) {
            *s = s.wrapping_add(n);
        }
    }
    let mut out = [0; 16];
    for (o, s) in out.chunks_exact_mut(4).zip(state) {
        o.copy_from_slice(&s.to_be_bytes());
    }
    out
}

/// The experience each level of Phantasy Star starts at.
const PS_LEVELS: [[u16; 30]; 4] = [
    [0, 20, 50, 100, 230, 330, 450, 600, 800, 1050, 1300, 1700, 2200, 2800, 3500, 4100, 5000, 6000, 7200, 8500, 10000, 12000, 14500, 17500, 23000, 30000, 38000, 45000, 52000, 63000],
    [0, 50, 120, 220, 350, 680, 950, 1150, 1400, 1700, 2100, 2600, 3200, 3900, 4500, 5200, 6100, 7000, 8200, 9500, 10500, 13000, 15000, 18000, 22000, 30000, 36000, 42000, 50000, 60000],
    [0, 80, 160, 250, 350, 480, 630, 850, 1100, 1400, 1800, 2300, 3000, 3800, 4100, 5000, 6000, 7400, 9000, 10500, 12000, 13500, 15500, 17500, 20000, 28000, 35000, 41000, 50000, 60000],
    [0, 70, 150, 250, 380, 520, 700, 800, 900, 1100, 1400, 1900, 2500, 3300, 4200, 5300, 6500, 8800, 10000, 12000, 14000, 15800, 18000, 19500, 21000, 25000, 30000, 38000, 45000, 50000],
];

/// A small save of a game with one slot in use, for the tests of the parent module.
#[cfg(any(test, feature = "testing"))]
pub fn sample(key: &str) -> Vec<u8> {
    if discs::seal_of(key).is_some() {
        return discs::sample(key);
    }
    let mut d = vec![0; 0x2000];
    match key {
        "ff1" => {
            put(&mut d, 0x4FE, &[0x55, 0xAA]);
            for i in 0..4 {
                put(&mut d, 0x50C + i * 0x40, &[30]);
            }
        }
        "smk" => {
            d.truncate(0x800);
            for c in 0..20 {
                put(&mut d, 0x662 + c * 20, &[0x32, 0x59, 1, 0x99, 0x59, 10, 0x99, 0x59, 10, 0x99, 0x59, 10, 0x99, 0x59, 10, 0x15, 0x25, 0x10]);
            }
        }
        "ps" => {
            put(&mut d, 0, b"PHANTASY STAR");
            d[0x201] = 1;
            d[0x5F0] = 1;
            put(&mut d, 0x500, &[1, 20, 5, 0, 0, 1, 20, 5]);
            put(&mut d, 0x510, &[1, 20, 5, 0, 0, 1, 20, 5]);
            put(&mut d, 0x5C0, &[2, 0x24, 0x24]);
            d[0x5E2] = 3;
        }
        "spo" => {
            d[6] = 1;
            put(&mut d, 0x104, &[4, 4]);
            d[0x17E] = 6;
            for o in 5..16 {
                d[0x118 + o * 5] = 0xFF;
            }
        }
        "ys" | "ysj" => {
            d.truncate(0x800);
            put(&mut d, 0x3FD, b"1u1");
            if key == "ys" { d[3] = 1 } else { d[4] = 0x80 }
        }
        "snap" => {
            d.resize(FLASH, 0);
            put(&mut d, 0x10, b"HAL_SNAP_V1");
            d[0x23] = 0x6C;
            d[0x6F] = 9;
        }
        _ => {
            put(&mut d, 0, b"sonic_rush_");
            d[0x10] = 1;
            d[0x330] = 1;
        }
    }
    if let Some(Checksum::Touched(f)) = seal_of(key) {
        f(&mut d, &[if key == "sr" { 0x20 } else { 0 }]);
    }
    d
}
