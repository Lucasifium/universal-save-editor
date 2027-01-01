//! Console and handheld games whose saves are plain tables of values: each has a text file in
//! `layouts/` that lists every value, and a few lines here to recognise the save, find its slots
//! and write its checksum again.
//!
//! The layouts and names follow RyudoSynbios/game-tools-collection (MIT; see THIRD_PARTY_NOTICES.md).
//!
//! A layout file has four kinds of lines:
//! - `@name|0=Off|1=On`: a list of named values.
//! - `#Slot|stride|count` (or `#Saves>Slot`, slots kept in a group): the lines below repeat for each slot (`#` alone ends that).
//! - `%Heroes|offset|stride|Ann,Bob` (or `%Bag>Slot|offset|stride|40`, numbered): the lines below repeat for each
//!   name, one record after the other, in the group before the bar (`%` alone ends that; `-` skips a record).
//!   With a fifth part, records whose 16 bits there are zero are left out; of a numbered list, the
//!   first few empty ones after the last in use stay.
//! - `Group>Name|offset|type|limits`: a value. The offset is hexadecimal and counts from the slot.
//!   After `=` it counts from the start of the save, wherever the values start.
//!   Types are u8 to u64, i16 and i32, `b3` (one bit), `n3` (one bit, 0 = yes), `w17` and `v17` (the same
//!   in a 32-bit number) and `u8:4:2` (two
//!   bits from bit 4). A `+1` after the type is added to the stored number. `u16/6` is a count
//!   kept as so many parts to one and shown in whole ones (six pellets to a shell). `i32/10` is an
//!   amount kept in tenths, and any other number there keeps two decimals. `c8`, `c16` and `c24` are decimal digits, two in a byte, and `u16r` has
//!   its bytes the other way around from the rest of the save. `f32` is a number with a fraction. `u16&2` is written two bytes further on as well. `t14` is a text of 14 bytes, shown only. Limits are `0..99`, `0..*` when
//!   nothing says how high the game goes, `@name` for a list, or `-` for a value that is only shown (`@name-` shows its name in a list).

use std::borrow::Cow;
use std::collections::HashMap;

use super::bytes::{be32, le16, le32};
use super::fields::{Builder, Checksum, Kind, Wrap};
use super::mpk;
use super::sums::bytes_sum;
use crate::tree::TreeDoc;

/// The named values a file's `@` lines give, by list.
pub(super) type Lists<'a> = HashMap<&'a str, Vec<(String, u64)>>;

pub struct Layout {
    pub kind: &'static str,
    pub(super) text: &'static str,
    /// The save, when the file is this game's.
    pub(super) open: fn(&[u8]) -> Option<Open>,
    /// Puts the values back into the file, when `open` had to take them out of it.
    pub(super) put: Option<Wrap>,
    /// Whether the slot that starts here is in use.
    pub(super) used: fn(&[u8]) -> bool,
    pub(super) checksum: Checksum,
    /// What the screen says; empty for a game played in an emulator.
    pub(super) note: &'static str,
}

pub(super) struct Open<'a> {
    pub(super) data: Cow<'a, [u8]>,
    /// Where the values start.
    pub(super) base: isize,
    pub(super) big_endian: bool,
    /// Values this version of the game doesn't have.
    pub(super) without: &'static [&'static str],
}

pub(super) fn plain(data: &[u8], base: isize, big_endian: bool) -> Option<Open<'_>> {
    Some(Open { data: Cow::Borrowed(data), base, big_endian, without: &[] })
}

impl Layout {
    pub fn looks(&self, d: &[u8]) -> bool {
        (self.open)(d).is_some()
    }

    pub fn parse(&self, file: &[u8]) -> Result<TreeDoc, String> {
        let Open { data, base, big_endian, without } = (self.open)(file).ok_or(problem!(OtherFile, "not a save of this game"))?;
        let d = &data[..];
        let mut b = Builder::new(d);
        if let Some(put) = self.put {
            b.inside(file, put);
        }
        b.big_endian = big_endian;
        let mut lists: Lists = HashMap::new();
        let mut group: Option<(&str, usize, usize)> = None;
        let mut in_use: Vec<usize> = vec![];
        let mut any_group = false;
        let mut run: Option<Run> = None;
        for line in self.text.lines().filter(|l| !l.is_empty()) {
            if let Some(l) = line.strip_prefix('@') {
                let mut it = l.split('|');
                let name = it.next().unwrap_or("");
                lists.insert(name, it.filter_map(|x| x.split_once('=')).filter_map(|(v, n)| Some((n.to_string(), v.parse().ok()?))).collect());
            } else if let Some(l) = line.strip_prefix('#') {
                let mut it = l.split('|');
                let name = it.next().unwrap_or("");
                group = match (hex(it.next()), it.next().and_then(|x| x.parse().ok())) {
                    (Some(stride), Some(n)) => {
                        in_use = (0..n).filter(|i| spot(base, i * stride).ok().and_then(|at| d.get(at..)).is_some_and(|s| s.len() >= stride && (self.used)(s))).collect();
                        any_group = true;
                        Some((name, stride, n))
                    }
                    _ => None,
                };
                if any_group && group.is_some() {
                    b.info(&["Info", "Slots in use"], in_use.len());
                }
            } else if let Some(l) = line.strip_prefix('%') {
                run = Run::read(l);
            } else {
                let f: Vec<&str> = line.split('|').collect();
                let place = f.get(1).copied().unwrap_or("");
                let (Some(&path), Some(at), Some(ty)) = (f.first(), hex(Some(place.trim_start_matches('='))), f.get(2)) else {
                    return Err(problem!(Layout, fmt "bad layout line: {line}"));
                };
                if without.contains(&path) {
                    continue;
                }
                let base = if place.starts_with('=') { 0 } else { base };
                let limits = f.get(3).copied().unwrap_or("");
                let slots: Vec<(Option<String>, usize)> = match group {
                    None => vec![(None, 0)],
                    Some((name, stride, _)) => in_use.iter().map(|&i| (Some(format!("{name} {}", i + 1)), i * stride)).collect(),
                };
                for (slot, from) in slots {
                    match &run {
                        None => value(&mut b, slot.as_deref(), path, spot(base, from + at)?, ty, limits, &lists)?,
                        Some(r) => {
                            for (name, record) in r.records(d, spot(base, from)?) {
                                let path = format!("{name}>{path}");
                                value(&mut b, slot.as_deref(), &path, record + at, ty, limits, &lists)?;
                                // A longer or shorter bag shows more or fewer empty places.
                                if r.places > 0 && r.used == Some(at) {
                                    b.moves(&slot.iter().flat_map(|s| s.split('>')).chain(path.split('>')).collect::<Vec<_>>());
                                }
                            }
                        }
                    }
                }
            }
        }
        if any_group && in_use.is_empty() {
            return Err(problem!(Missing, "no slot of this save is in use").into());
        }
        let doc = b.finish(self.kind, self.checksum.clone());
        Ok(if self.note.is_empty() { doc.with_note(crate::i18n::tx("Close the emulator first.")) } else { doc.with_note(self.note) })
    }
}

/// Records of one shape, one after the other: heroes, or the places of a bag.
struct Run<'a> {
    group: &'a str,
    at: usize,
    stride: usize,
    names: Vec<&'a str>,
    /// How many numbered places there are, when they have no names.
    places: usize,
    /// Where a record in use isn't zero.
    used: Option<usize>,
}

/// Empty places shown after the last one in use.
const SPARE: usize = 5;

impl<'a> Run<'a> {
    fn read(line: &'a str) -> Option<Self> {
        let f: Vec<&str> = line.split('|').collect();
        let [group, at, stride, names, ..] = f[..] else { return None };
        let places = names.parse().unwrap_or(0);
        let names = if places == 0 { names.split(',').collect() } else { vec![] };
        Some(Self { group, at: hex(Some(at))?, stride: hex(Some(stride))?, names, places, used: hex(f.get(4).copied()) })
    }

    /// The path of each record to show, and where it starts in `d`.
    fn records(&self, d: &[u8], base: usize) -> Vec<(String, usize)> {
        let at = |i: usize| base + self.at + i * self.stride;
        let used = |i: usize| self.used.is_none_or(|u| d.get(at(i) + u..at(i) + u + 2).is_some_and(|x| x != [0, 0]));
        if self.places > 0 {
            let n = (0..self.places).rev().find(|&i| used(i)).map_or(0, |i| i + 1);
            let n = (n + SPARE).min(self.places);
            return (0..n).map(|i| (format!("{} {}", self.group, i + 1), at(i))).collect();
        }
        let named = self.names.iter().enumerate().filter(|(i, n)| **n != "-" && used(*i));
        named.map(|(i, n)| (format!("{}>{n}", self.group), at(i))).collect()
    }
}

fn spot(base: isize, at: usize) -> Result<usize, String> {
    base.checked_add_unsigned(at).and_then(|x| usize::try_from(x).ok()).ok_or_else(|| problem!(Layout, "bad layout offset").to_string())
}

pub(super) fn hex(s: Option<&str>) -> Option<usize> {
    usize::from_str_radix(s?, 16).ok()
}

pub(super) fn value(b: &mut Builder, slot: Option<&str>, path: &str, at: usize, ty: &str, limits: &str, lists: &Lists) -> Result<(), String> {
    let mut p: Vec<&str> = slot.iter().flat_map(|s| s.split('>')).collect();
    p.extend(path.split('>'));
    let bad = || format!("bad layout type: {path} {ty} {limits}");
    if let Some(bit) = ty.strip_prefix(['b', 'n']) {
        let on = u64::from(ty.starts_with('b'));
        b.pick_bits(&p, at, Kind::U8, bit.parse().map_err(|_| bad())?, 1, &[("No".to_string(), 1 - on), ("Yes".to_string(), on)]);
        return Ok(());
    }
    // One bit of a 32-bit number.
    if let Some(bit) = ty.strip_prefix(['w', 'v']) {
        let on = u64::from(ty.starts_with('w'));
        b.pick_bits(&p, at, Kind::U32, bit.parse().map_err(|_| bad())?, 1, &[("No".to_string(), 1 - on), ("Yes".to_string(), on)]);
        return Ok(());
    }
    if let Some(one) = ty.strip_prefix("u16/") {
        let (lo, hi) = limits.split_once("..").and_then(|(a, z)| Some((a.parse().ok()?, most(z)?))).ok_or_else(bad)?;
        b.ranged(&p, at, Kind::WholesU16(one.parse().map_err(|_| bad())?), lo, hi);
        return Ok(());
    }
    if let Some(n) = ty.strip_prefix('t') {
        let n: usize = n.parse().map_err(|_| bad())?;
        if let Some(t) = b.d.get(at..at + n) {
            let end = t.iter().position(|c| *c < b' ').unwrap_or(n);
            b.info(&p, String::from_utf8_lossy(&t[..end]).trim_end());
        }
        return Ok(());
    }
    if ty == "i32/10" {
        if limits == "-" {
            if let Some(v) = super::fields::read(b.d, at, Kind::TenthsI32, b.big_endian) {
                b.info(&p, v);
            }
            return Ok(());
        }
        let (lo, hi) = limits.split_once("..").and_then(|(lo, hi)| Some((lo.parse().ok()?, most(hi)?))).ok_or_else(bad)?;
        b.ranged(&p, at, Kind::TenthsI32, lo, hi);
        return Ok(());
    }
    if let Some(one) = ty.strip_prefix("i32/") {
        let (lo, hi) = limits.split_once("..").and_then(|(a, z)| Some((a.parse().ok()?, z.parse().ok()?))).ok_or_else(bad)?;
        b.ranged(&p, at, Kind::PartsI32(one.parse().map_err(|_| bad())?), lo, hi);
        return Ok(());
    }
    if let Some(ty) = ty.strip_suffix('r') {
        b.big_endian = !b.big_endian;
        let done = value(b, slot, path, at, ty, limits, lists);
        b.big_endian = !b.big_endian;
        return done;
    }
    let (ty, copy) = ty.split_once('&').map_or((ty, None), |(t, c)| (t, hex(Some(c))));
    let (ty, add) = ty.split_once('+').map_or((ty, 0), |(t, a)| (t, a.parse().unwrap_or(0)));
    let mut it = ty.split(':');
    let kind = match it.next() {
        Some("u8") => Kind::U8,
        Some("u16") => Kind::U16,
        Some("u24") => Kind::U24,
        Some("u32") => Kind::U32,
        Some("u64") => Kind::U64,
        Some("i16") => Kind::I16,
        Some("i32") => Kind::I32,
        Some("f32") => Kind::F32,
        // Decimal digits, two to a byte.
        Some("c8") => Kind::Bcd8,
        Some("c16") => Kind::Bcd16,
        Some("c24") => Kind::Bcd24,
        _ => return Err(bad()),
    };
    if limits == "-" {
        if let Some(v) = super::fields::read(b.d, at, kind, b.big_endian) {
            b.info(&p, v.as_i64().map_or(v, |n| (n + add).into()));
        }
        return Ok(());
    }
    let bits: Option<(u32, u32)> = it.next().and_then(|s| s.parse().ok()).zip(it.next().and_then(|s| s.parse().ok()));
    if let Some(name) = limits.strip_prefix('@').and_then(|l| l.strip_suffix('-')) {
        let list = lists.get(name).ok_or_else(bad)?;
        if let Some(n) = super::fields::read(b.d, at, kind, b.big_endian).and_then(|v| v.as_u64()) {
            b.info(&p, list.iter().find(|x| x.1 == n).map_or_else(|| n.to_string(), |x| x.0.clone()));
        }
        return Ok(());
    }
    if let Some(name) = limits.strip_prefix('@') {
        let list = lists.get(name).ok_or_else(bad)?;
        match bits {
            Some((s, w)) => b.pick_bits(&p, at, kind, s, w, list),
            None => b.pick(&p, at, kind, list),
        };
        return Ok(());
    }
    let (lo, hi) = limits.split_once("..").and_then(|(a, z)| Some((a.parse().ok()?, most(z)?))).ok_or_else(bad)?;
    match (bits, add) {
        (Some((s, w)), _) => b.bits(&p, at, kind, s, w, add, lo, hi),
        (None, 0) => b.ranged(&p, at, kind, lo, hi),
        (None, _) => b.bits(&p, at, kind, 0, 8 * kind.size() as u32, add, lo, hi),
    };
    if let Some(c) = copy {
        b.mirror(&p, at + c);
    }
    Ok(())
}

/// The upper limit as the files write it: a number, `*` when none is known, or `*9999` when none is
/// known but a higher number would keep the save from being recognised.
pub(super) fn most(limit: &str) -> Option<i64> {
    match limit.strip_prefix('*') {
        Some("") => Some(super::fields::OPEN),
        Some(most) => most.parse().ok().map(super::fields::open_to),
        None => limit.parse().ok(),
    }
}

pub(super) fn always(_: &[u8]) -> bool {
    true
}

pub const LAYOUTS: &[Layout] = &[
    Layout { kind: KRAZY_RACERS, text: include_str!("layouts/krazy_racers.txt"), open: krazy_open, put: None, used: |s| le16(s, 0x45C) != 0, checksum: Checksum::Touched(krazy_fix), note: "" },
    Layout { kind: MVC2, text: include_str!("layouts/mvc2.txt"), open: mvc2_open, put: None, used: always, checksum: Checksum::Custom(mvc2_fix), note: "" },
    Layout { kind: MVC2, text: include_str!("layouts/mvc2_ps2.txt"), open: mvc2_ps2_open, put: None, used: always, checksum: Checksum::Custom(mvc2_ps2_fix), note: "" },
    Layout { kind: TOMB_RAIDER_2, text: include_str!("layouts/tomb_raider_2.txt"), open: tr2_open, put: Some(tr2_put), used: always, checksum: Checksum::Custom(tr2_fix), note: "" },
    Layout { kind: RAYMAN_2, text: include_str!("layouts/rayman_2.txt"), open: rayman_open, put: Some(rayman_put), used: rayman_used, checksum: Checksum::Touched(rayman_fix), note: "" },
    Layout { kind: SOULCALIBUR_2, text: include_str!("layouts/soulcalibur_2.txt"), open: sc2_open, put: Some(sc2_put), used: always, checksum: Checksum::None, note: "" },
    Layout { kind: AGENT_UNDER_FIRE, text: include_str!("layouts/agent_under_fire.txt"), open: bond_open, put: None, used: |s| s[0x10] != 0x5B && s[0x11] != 0x6D, checksum: Checksum::Custom(bond_fix), note: "" },
];

pub const KRAZY_RACERS: &str = "Konami Krazy Racers save";
const KRAZY_SLOT: usize = 0x110;

fn krazy_open(d: &[u8]) -> Option<Open<'_>> {
    // The name is missing a letter in the game itself.
    let id = d.starts_with(b"KRAZY  ACERS    ") || d.starts_with(b"WAIWAI RACEING  ");
    (id && d.len() >= 0x3DC + 3 * KRAZY_SLOT + 0x80).then(|| plain(d, 0, false))?
}

fn krazy_fix(d: &mut Vec<u8>, touched: &[usize]) {
    for i in 0..3 {
        let at = 0x3DC + i * KRAZY_SLOT;
        if touched.iter().any(|t| (at..at + KRAZY_SLOT).contains(t)) {
            d[at + 0x10C..at + 0x10E].fill(0);
            let sum = bytes_sum(&d[at..at + KRAZY_SLOT]) as u16 ^ 0xFFFF;
            d[at + 0x10C..at + 0x10E].copy_from_slice(&sum.to_le_bytes());
        }
    }
}

pub const MVC2: &str = "Marvel vs. Capcom 2 save";
/// The part the checksum covers: after the icon in a Dreamcast file, everything before the checksum
/// on the PlayStation 2.
const MVC2_DC: std::ops::Range<usize> = 0x280..0x9A4;
const MVC2_PS2: std::ops::Range<usize> = 0..0x750;

fn mvc2_sum(d: &[u8]) -> u32 {
    let words = d.chunks(2).fold(0u32, |a, w| a + u32::from(u16::from_le_bytes([w[0], w[1]])));
    words & 0xFFFF | bytes_sum(d) << 16
}

/// The Japanese game alone has the N and V points and the net rank. Its file calls itself a system
/// file in kana, the American and European one in English.
const MVC2_JAPAN_ONLY: &[&str] = &["General>Points>N-pts.", "General>Points>V-pts.", "General>Net Rank>Win", "General>Net Rank>Lose", "General>Net Rank>Draw", "General>Net Rank>Rank"];

fn mvc2_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 2560 && d.starts_with(b"MVS.C2_") && le32(d, MVC2_DC.end) == mvc2_sum(&d[MVC2_DC]);
    let without: &[&str] = if d.get(7..13) == Some(&b"SYSTEM"[..]) { MVC2_JAPAN_ONLY } else { &[] };
    ok.then_some(Open { data: Cow::Borrowed(d), base: 0, big_endian: false, without })
}

fn mvc2_ps2_open(d: &[u8]) -> Option<Open<'_>> {
    (d.len() == 0x754 && (1..=99).contains(&d[0xC]) && le32(d, MVC2_PS2.end) == mvc2_sum(&d[MVC2_PS2])).then(|| plain(d, 0, false))?
}

fn mvc2_fix(d: &mut Vec<u8>) {
    let sum = mvc2_sum(&d[MVC2_DC]);
    d[MVC2_DC.end..MVC2_DC.end + 4].copy_from_slice(&sum.to_le_bytes());
}

fn mvc2_ps2_fix(d: &mut Vec<u8>) {
    let sum = mvc2_sum(&d[MVC2_PS2]);
    d[MVC2_PS2.end..].copy_from_slice(&sum.to_le_bytes());
}

pub const TOMB_RAIDER_2: &str = "Tomb Raider II (PlayStation) save";
const TR2_SUM: usize = 0x64B;

fn tr2_open(d: &[u8]) -> Option<Open<'_>> {
    // All bytes from 0x200, the checksum's own included, add up to zero.
    let ok = d.len() == 0x2000 && d.starts_with(b"SC") && bytes_sum(&d[0x200..0x1ED0]) as u8 == 0;
    let title = super::ps1::title(d).to_uppercase();
    (ok && d[0x640] <= 1 && title.contains("TOMB RAIDER II") && !title.contains("III")).then(|| plain(d, 0, false))?
}

fn tr2_fix(d: &mut Vec<u8>) {
    d[TR2_SUM] = 0;
    d[TR2_SUM] = (bytes_sum(&d[0x200..0x1ED0]) as u8).wrapping_neg();
}

/// Each level's block of 0x2C bytes starts here with Lara's Home; the number of the level being
/// played is at `TR2_LEVEL`.
const TR2_BLOCKS: usize = 0x200;
const TR2_LEVEL: usize = 0x634;
/// The guns in the order of the ammunition in hand, after the pistols: where the level's block
/// keeps each one's ammunition and which bit of its weapons byte says Lara has it.
const TR2_LIVE: [(usize, u8); 6] = [(2, 2), (4, 3), (6, 4), (12, 7), (10, 6), (8, 5)];

/// What the ammunition in hand has to be for the level being played.
fn tr2_held(d: &[u8]) -> Option<[u32; 6]> {
    let level = usize::from(le16(d, TR2_LEVEL));
    if !(1..=18).contains(&level) {
        return None;
    }
    let block = TR2_BLOCKS + 0x2C * level;
    Some(TR2_LIVE.map(|(at, bit)| if d[block + 0x14] >> bit & 1 == 1 { u32::from(le16(d, block + at)) } else { 0 }))
}

/// A save made during a level also holds the ammunition in hand: the pistols' (which never runs
/// out), six numbers, a zero and -1. The game loads this one, so it follows the level's block when
/// both agree in the file as opened.
fn tr2_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = inner.to_vec();
    let (Some(old), Some(new)) = (tr2_held(outer), tr2_held(inner)) else { return out };
    if old == new {
        return out;
    }
    let mut found = (0x664..0x1ED0 - 36).filter(|&at| matches!(le32(outer, at), 999 | 1000) && (1..=6).all(|i| le32(outer, at + 4 * i) <= 0xFFFF) && le32(outer, at + 28) == 0 && le32(outer, at + 32) == u32::MAX);
    let (Some(at), None) = (found.next(), found.next()) else { return out };
    if (0..6).any(|i| le32(outer, at + 4 + 4 * i) != old[i]) {
        return out;
    }
    for (i, n) in new.iter().enumerate() {
        out[at + 4 + 4 * i..at + 8 + 4 * i].copy_from_slice(&n.to_le_bytes());
    }
    tr2_fix(&mut out);
    out
}

pub const RAYMAN_2: &str = "Rayman 2 (Nintendo 64) save";
const RAYMAN_NOTE: usize = 0x100;

fn is_rayman(code: &[u8; 4]) -> bool {
    code == b"NY2P" || code == b"NY2E"
}

/// The first bytes, the header, are added as signed numbers.
fn rayman_sum(d: &[u8]) -> u32 {
    let head = d[4..0x20].iter().fold(0i32, |a, &b| a + i32::from(b as i8));
    (head as u32).wrapping_add(bytes_sum(&d[0x20..0xE0]))
}

fn rayman_used(s: &[u8]) -> bool {
    s[..0xE0].iter().any(|&b| b != 0) && be32(s, 0) == rayman_sum(s)
}

fn rayman_open(d: &[u8]) -> Option<Open<'_>> {
    let (_, data) = mpk::take(d, is_rayman, true)?;
    let ok = data.chunks(RAYMAN_NOTE).any(|s| s.len() == RAYMAN_NOTE && rayman_used(s));
    ok.then_some(Open { data: Cow::Owned(data), base: 0, big_endian: true, without: &[] })
}

fn rayman_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    mpk::put(outer, inner, is_rayman, true)
}

fn rayman_fix(d: &mut Vec<u8>, touched: &[usize]) {
    for (i, s) in d.chunks_mut(RAYMAN_NOTE).enumerate() {
        if s.len() < RAYMAN_NOTE || !touched.iter().any(|t| t / RAYMAN_NOTE == i) {
            continue;
        }
        // Each cage broken adds one to the health bar.
        let cages = s[0x68..0x73].iter().map(|b| b.count_ones()).sum::<u32>() as u8;
        if s[0x25] != cages {
            s[0x25] = cages;
            s[0x21] = cages + 30;
            s[0x22] = cages + 30;
        }
        s.copy_within(0x0E..0x0F, 0xEE);
        let sum = rayman_sum(s).to_be_bytes();
        s[..4].copy_from_slice(&sum);
        s[0xE0..0xE4].copy_from_slice(&sum);
    }
}

pub const SOULCALIBUR_2: &str = "SoulCalibur II save";
const SC2_LEN: usize = 0x2000;
/// Where the save starts in a GameCube `.gci`.
const SC2_GCI: usize = 0x4040;

fn sc2_mask(d: &mut [u8]) {
    let key = le16(d, 0x1FF6);
    let mut x = key.rotate_right(3) ^ 0xEB7D;
    for b in &mut d[..SC2_LEN - 10] {
        *b ^= x as u8;
        x = x.rotate_right(1).wrapping_mul(5).wrapping_add(1);
    }
}

fn sc2_key(d: &[u8]) -> u16 {
    let sum = d[..0x1FF6].iter().fold(0xA2F1u16, |a, &b| a.wrapping_add(u16::from(b) * 7));
    (sum ^ 0xEB7D).rotate_left(3)
}

/// The start of the save in the file, and the readable save.
fn sc2_take(d: &[u8]) -> Option<(usize, Vec<u8>)> {
    let gci = d.starts_with(b"GRS") && d.get(4..6) == Some(b"AF");
    let at = if gci { SC2_GCI } else { 0 };
    let mut s = d.get(at..at + SC2_LEN)?.to_vec();
    if !gci && d.len() > 0x4000 {
        return None;
    }
    sc2_mask(&mut s);
    (sc2_key(&s) == le16(&s, 0x1FF6)).then_some((at, s))
}

fn sc2_open(d: &[u8]) -> Option<Open<'_>> {
    let (at, data) = sc2_take(d)?;
    // One byte near the start is missing in the American version, three in the Japanese one.
    let version = if at != 0 { be32(&data, 0) } else { le32(&data, 0) };
    let (base, without): (isize, &[&str]) = match version {
        1 => (0, &[]),
        2 => (-1, &[]),
        0x17 => (-3, &["Options>Game Settings>Subtitle", "Options>Game Settings>Auto Save Data", "Options>Sound Settings>Language Settings"]),
        _ => return None,
    };
    Some(Open { data: Cow::Owned(data), base, big_endian: at != 0, without })
}

fn sc2_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    let Some((at, old)) = sc2_take(outer) else { return out };
    if old == inner {
        return out;
    }
    let mut s = inner.to_vec();
    let key = sc2_key(&s);
    s[0x1FF6..0x1FF8].copy_from_slice(&key.to_le_bytes());
    // Behind the key: eight letters hidden with the save's first two bytes.
    let mut x = le16(&s, 0);
    for (k, c) in b"BESTGAME".iter().enumerate() {
        s[0x1FF8 + k] = c ^ x as u8;
        x = x.rotate_right(5).wrapping_mul(5).wrapping_add(1);
    }
    sc2_mask(&mut s);
    out[at..at + SC2_LEN].copy_from_slice(&s);
    out
}

pub const AGENT_UNDER_FIRE: &str = "James Bond 007: Agent Under Fire save";
/// Where the save starts in a GameCube `.gci`.
const BOND_GCI: usize = 0x48A4;

/// CRC-32 with a sign-keeping shift, cut to 16 bits.
fn bond_sum(d: &[u8]) -> u16 {
    let mut c = -1i32;
    for &b in d {
        c ^= i32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320u32 as i32 } else { c >> 1 };
        }
    }
    (c >> 3) as u16
}

fn bond_open(d: &[u8]) -> Option<Open<'_>> {
    let gci = d.starts_with(b"GW7") && d.get(4..6) == Some(b"69");
    let at = if gci { BOND_GCI } else { 0 };
    let ok = d.get(at..at + BOND_LEN)?.starts_with(b"Version 1.") && d[at + 12..at + 16] == [0; 4] && (gci || d.len() < 0x4000);
    ok.then(|| plain(d, at as isize, gci))?
}

const BOND_LEN: usize = 0x1690;

fn bond_fix(d: &mut Vec<u8>) {
    // Only the GameCube save has a checksum.
    if d.starts_with(b"GW7") {
        let sum = bond_sum(&d[BOND_GCI..BOND_GCI + BOND_LEN]);
        d[0x46..0x48].copy_from_slice(&sum.to_be_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up saves, one per layout, with nothing done yet.
    fn blank(l: &Layout) -> Vec<u8> {
        let mut d;
        match l.kind {
            KRAZY_RACERS => {
                d = vec![0; 0x10000];
                d[..16].copy_from_slice(b"KRAZY  ACERS    ");
                d[0x45C] = 1;
                krazy_fix(&mut d, &[0x3DC]);
            }
            MVC2 if l.text.contains("Net Rank") => {
                d = vec![0; 2560];
                d[..7].copy_from_slice(b"MVS.C2_");
                d[0x28C] = 1;
                mvc2_fix(&mut d);
            }
            MVC2 => {
                d = vec![0; 0x754];
                d[0xC] = 1;
                mvc2_ps2_fix(&mut d);
            }
            TOMB_RAIDER_2 => {
                d = vec![0; 0x2000];
                d[..18].copy_from_slice(b"SC\x11\x01TOMB RAIDER II");
                d[0x240] = 1;
                tr2_fix(&mut d);
            }
            RAYMAN_2 => {
                let mut s = vec![0; 2 * RAYMAN_NOTE];
                s[4] = 0xFF;
                let sum = rayman_sum(&s[..RAYMAN_NOTE]).to_be_bytes();
                s[..4].copy_from_slice(&sum);
                s[RAYMAN_NOTE] = 1; // not in use
                d = mpk::build(&[(*b"NY2E", s)]);
            }
            SOULCALIBUR_2 => {
                d = vec![0; SC2_LEN];
                d[0] = 2;
                let key = sc2_key(&d);
                d[0x1FF6..0x1FF8].copy_from_slice(&key.to_le_bytes());
                sc2_mask(&mut d);
            }
            AGENT_UNDER_FIRE => {
                d = vec![0; BOND_GCI + 0x2000];
                d[..6].copy_from_slice(b"GW7E69");
                d[BOND_GCI..BOND_GCI + 12].copy_from_slice(b"Version 1.07");
                for i in 1..8 {
                    d[BOND_GCI + i * 0xF8 + 0x10] = 0x5B;
                }
                bond_fix(&mut d);
            }
            other => panic!("no test save for {other}"),
        }
        d
    }

    #[test]
    fn every_layout() {
        for l in LAYOUTS {
            let d = blank(l);
            assert!(l.looks(&d) && !l.looks(&d[1..]) && !l.looks(&vec![0; d.len()]), "{}", l.kind);
            assert_eq!(LAYOUTS.iter().filter(|o| o.looks(&d)).count(), 1, "{}", l.kind);
            let mut doc = l.parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (l.kind, d.clone()));
            if l.kind == RAYMAN_2 {
                continue; // the next test
            }
            let (path, value) = match l.kind {
                KRAZY_RACERS => ("/Slot 1/General/Coins", 77),
                MVC2 => ("/General/Points/D-pts.", 9999),
                TOMB_RAIDER_2 => ("/Supplies/Venice/Flare", 20),
                SOULCALIBUR_2 => ("/Weapon Master/General/Gold", 1_000_000),
                _ => ("/Slot 1/Missions/Precious Cargo/High Score", 225_562),
            };
            doc.set(path, value.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(out != d && out.len() == d.len() && l.looks(&out), "{}", l.kind);
            assert_eq!(l.parse(&out).unwrap().view.pointer(path).and_then(|v| v.as_u64()), Some(value), "{}", l.kind);
        }
    }

    #[test]
    fn marvel_vs_capcom_2_outside_japan_has_one_kind_of_points() {
        let l = LAYOUTS.iter().find(|l| l.kind == MVC2).unwrap();
        let mut d = blank(l);
        assert!(l.parse(&d).unwrap().view.pointer("/General/Net Rank/Win").is_some());
        d[7..13].copy_from_slice(b"SYSTEM");
        let doc = l.parse(&d).unwrap();
        assert!(doc.view.pointer("/General/Points/D-pts.").is_some());
        assert!(doc.view.pointer("/General/Points/N-pts.").is_none() && doc.view.pointer("/General/Net Rank").is_none());
    }

    #[test]
    fn tomb_raider_2_levels_and_shells() {
        let l = LAYOUTS.iter().find(|l| l.kind == TOMB_RAIDER_2).unwrap();
        let mut d = blank(l);
        d[0x232] = 12; // The Great Wall starts with two shells.
        tr2_fix(&mut d);
        let mut doc = l.parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Ammo/The Great Wall/Shotgun"), Some(&2.into()));
        doc.set("/Ammo/The Great Wall/Shotgun", 10.into()).unwrap();
        doc.set("/Supplies/The Great Wall/Flare", 9.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[0x232], out[0x23D]), (60, 9));
    }

    #[test]
    fn tomb_raider_2_ammunition_in_hand_follows_the_level() {
        let l = LAYOUTS.iter().find(|l| l.kind == TOMB_RAIDER_2).unwrap();
        let mut d = blank(l);
        d[TR2_LEVEL] = 1;
        d[0x232] = 12;
        d[0x240] = 0x13; // available, pistols, shotgun
        for (i, n) in [1000, 0, 0, 12, 0, 0, 0, 0, u32::MAX].into_iter().enumerate() {
            d[0x11F3 + 4 * i..0x11F7 + 4 * i].copy_from_slice(&n.to_le_bytes());
        }
        tr2_fix(&mut d);
        let mut doc = l.parse(&d).unwrap();
        doc.set("/Ammo/The Great Wall/Shotgun", 10.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[0x232], le32(&out, 0x11FF)), (60, 60));
        assert!(l.looks(&out));
    }

    #[test]
    fn cages_make_the_health_bar_longer() {
        let l = LAYOUTS.iter().find(|l| l.kind == RAYMAN_2).unwrap();
        let mut doc = l.parse(&blank(l)).unwrap();
        let cages = doc.view.pointer("/Slot 1/Cages").unwrap().as_object().unwrap();
        let first = cages.keys().next().unwrap().replace('~', "~0").replace('/', "~1");
        doc.set(&format!("/Slot 1/Cages/{first}"), "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let (_, s) = mpk::take(&out, is_rayman, true).unwrap();
        assert_eq!((s[0x25], s[0x21], s[0x22]), (1, 31, 31));
        assert_eq!((be32(&s, 0), be32(&s, 0xE0)), (rayman_sum(&s), rayman_sum(&s)));
    }
}
