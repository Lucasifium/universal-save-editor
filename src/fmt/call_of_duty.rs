//! Saves of the Call of Duty campaigns on PC, from the first game to Infinite Warfare
//! (`.svg`). A header names the level and the time, then the game's state follows in a few
//! segments. Each has its own packing by age: run lengths inside zlib, plain run lengths,
//! runs of eight bytes, or LZO blocks. The player's record is found by the gravity, the speed
//! and the height of the eyes that always stand in it, and the player's own object in the
//! level holds the health once more.
//!
//! The first two games and United Offensive keep every object as a record with a number and a
//! length, all of it in one zlib stream.
//!
//! The packings follow the memory files of KisakCOD (GPL-3.0).

use super::bytes::{put32, size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use super::sums::{adler32, crc32};
use super::zlib::{unzlib_up_to, zlib};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

/// Nothing in these saves unpacks to more.
const LARGEST: usize = 64 << 20;
const GRAVITY: [u8; 4] = 800u32.to_le_bytes();
const GRAVITY_AT: usize = 0x58;
const LEVELS: [&str; 4] = [tx("Recruit"), tx("Regular"), tx("Hardened"), "Veteran"];
/// Some levels give the player far more than the usual health.
const MOST_HEALTH: i64 = 10_000;
/// The counter on the screen has three digits.
const MOST_ROUNDS: i64 = 999;
/// The most of each grenade from the second game on.
const MOST_GRENADES: i64 = 4;
/// How many weapons the later games let the player hold.
const HELD: usize = 15;

#[derive(Clone, Copy, PartialEq)]
enum Pack {
    /// Run lengths, inside zlib.
    Zlib,
    /// Run lengths.
    Runs,
    /// Runs of eight bytes, in two bodies.
    Eights,
    /// LZO blocks, in two bodies.
    Lzo,
}

/// Where the weapons and their rounds are in the player's record.
#[derive(Clone, Copy)]
enum Arms {
    None,
    /// Tables of 128 for the spare rounds and the magazines, and a bit for each weapon held.
    /// Both tables count the names in the order the weapon list first has them.
    Tables { spare: usize, loaded: usize, held: usize },
    /// Black Ops: the held weapons, then the pools in use, each a number and a count.
    Pools { held: usize, spare: usize, loaded: usize },
    /// Black Ops II: the same place in each list belongs to the same weapon.
    Slots { held: usize, spare: usize, loaded: usize },
    /// Modern Warfare 2: like `Pools`, with weapons that share rounds in one pool.
    Shared { held: usize, spare: usize, loaded: usize },
    /// Modern Warfare 3 and Ghosts: the pools name the weapon they belong to.
    Named { spare: usize, loaded: usize },
}

struct Game {
    kind: &'static str,
    version: u32,
    /// Where the segments start.
    start: usize,
    /// Where the header has the length of what follows (or of both parts, one after the other).
    size: usize,
    /// The difficulty in the header, and how far from the end of the second segment it is again.
    skill: Option<(usize, usize)>,
    pack: Pack,
    /// The segments with the weapon list, the level's state and the player.
    parts: [usize; 3],
    /// Where the weapon list starts in its segment.
    list: usize,
    /// The height of the eyes, the health and the most of it in the player's record.
    eyes: usize,
    health: usize,
    most: usize,
    /// From the health in the player's object to the word `player`.
    word: usize,
    arms: Arms,
    /// The section of the weapon table.
    table: &'static str,
    sum: Option<fn(&[u8]) -> u32>,
}

const GAMES: [Game; 9] = [
    Game {
        kind: "Call of Duty 4: Modern Warfare save",
        version: 0x121,
        start: 0x454,
        size: 0x450,
        skill: Some((0x424, 52)),
        pack: Pack::Zlib,
        parts: [1, 2, 3],
        list: 0,
        eyes: 0xf4,
        health: 0x124,
        most: 0x12c,
        word: 0x130,
        arms: Arms::Tables { spare: 0x134, loaded: 0x334, held: 0x534 },
        table: "cod4",
        sum: Some(crc32),
    },
    Game {
        kind: "Call of Duty: World at War save",
        version: 0x128,
        start: 0x498,
        size: 0x490,
        skill: Some((0x464, 48)),
        pack: Pack::Eights,
        parts: [1, 2, 3],
        list: 0,
        eyes: 0x11c,
        health: 0x14c,
        most: 0x154,
        word: 0x1b0,
        arms: Arms::Tables { spare: 0x164, loaded: 0x5e4, held: 0x7e4 },
        table: "waw",
        sum: None,
    },
    Game {
        kind: "Call of Duty: Black Ops save",
        version: 0x134,
        start: 0x498,
        size: 0x490,
        skill: Some((0x464, 48)),
        pack: Pack::Lzo,
        parts: [1, 2, 3],
        list: 0,
        eyes: 0x170,
        health: 0x1a4,
        most: 0x1ac,
        word: 0x1c8,
        arms: Arms::Pools { held: 0x1bc, spare: 0x324, loaded: 0x39c },
        table: "",
        sum: None,
    },
    Game {
        kind: "Call of Duty: Black Ops II save",
        version: 0x1b,
        start: 0x580,
        size: 0x490,
        skill: Some((0x464, 48)),
        pack: Pack::Lzo,
        parts: [2, 3, 4],
        list: 0,
        eyes: 0x17c,
        health: 0x1bc,
        most: 0x1c4,
        word: 0x1d0,
        arms: Arms::Slots { held: 0x1d0, spare: 0x338, loaded: 0x374 },
        table: "",
        sum: None,
    },
    Game {
        kind: "Call of Duty: Modern Warfare 2 save",
        version: 461,
        start: 0x480,
        size: 0x44c,
        skill: Some((0x424, 52)),
        pack: Pack::Zlib,
        parts: [1, 2, 3],
        list: 5,
        eyes: 0x11c,
        health: 0x150,
        most: 0x158,
        word: 0x126,
        arms: Arms::Shared { held: 0x224, spare: 0x2dc, loaded: 0x354 },
        table: "mw2",
        sum: Some(adler32),
    },
    Game {
        kind: "Call of Duty: Modern Warfare 3 save",
        version: 40,
        start: 0x480,
        size: 0x44c,
        skill: Some((0x424, 1212)),
        pack: Pack::Zlib,
        parts: [1, 2, 3],
        list: 5,
        eyes: 0x11c,
        health: 0x160,
        most: 0x168,
        word: 0x122,
        arms: Arms::Named { spare: 0x354, loaded: 0x3cc },
        table: "",
        sum: Some(adler32),
    },
    Game {
        kind: "Call of Duty: Ghosts save",
        version: 71,
        start: 0x500,
        size: 0x48c,
        skill: Some((0x464, 2176)),
        pack: Pack::Runs,
        parts: [1, 2, 3],
        list: 5,
        eyes: 0xf8,
        health: 0x1cc,
        most: 0x1d4,
        word: 0x176,
        arms: Arms::Named { spare: 0x440, loaded: 0x4b8 },
        table: "",
        sum: Some(adler32),
    },
    Game {
        kind: "Call of Duty: Advanced Warfare save",
        version: 95,
        start: 0x500,
        size: 0x4cc,
        skill: Some((0x4a4, 2334)),
        pack: Pack::Runs,
        parts: [1, 2, 3],
        list: 5,
        eyes: 0x148,
        health: 0x208,
        most: 0x210,
        word: 0x176,
        arms: Arms::None,
        table: "",
        sum: Some(adler32),
    },
    Game {
        kind: "Call of Duty: Infinite Warfare save",
        version: 331,
        start: 0x400,
        size: 0x44,
        skill: None,
        pack: Pack::Runs,
        parts: [1, 2, 3],
        list: 5,
        eyes: 0x1a8,
        health: 0x220,
        most: 0x228,
        word: 0x75,
        arms: Arms::None,
        table: "",
        sum: Some(adler32),
    },
];

/// The state holds one more group of this size for every group of enemies the level sets apart.
const GROUP: usize = 44;
const GROUPS: usize = 16;

fn u32s(d: &[u8], at: usize, n: usize, step: usize) -> Vec<usize> {
    (0..n).filter_map(|i| size_at(d, at + i * step)).collect()
}

fn game(d: &[u8]) -> Option<&'static Game> {
    let version = u32_at(d, 0)?;
    GAMES.iter().find(|g| g.version == version && bodies(g, d).is_some())
}

/// The one or two parts after the header, which together reach the end of the file.
fn bodies(g: &Game, d: &[u8]) -> Option<Vec<usize>> {
    let two = matches!(g.pack, Pack::Eights | Pack::Lzo);
    let sizes = u32s(d, g.size, if two { 2 } else { 1 }, 4);
    let end = sizes.iter().try_fold(g.start, |a, n| a.checked_add(*n))?;
    (end == d.len() && d.len() > g.start).then_some(sizes)
}

/// The packed bytes of every segment, each after its length.
fn segments(g: &Game, d: &[u8]) -> Option<Vec<Range<usize>>> {
    let mut found = Vec::new();
    let mut at = g.start;
    while at < d.len() {
        let end = at.checked_add(size_at(d, at)?)?;
        if end < at + 4 || end > d.len() || found.len() > 64 {
            return None;
        }
        found.push(at + 4..end);
        at = end;
    }
    Some(found)
}

/// Run lengths: up to 3 bytes and then up to 64 zeros, or up to 64 bytes.
fn unpack_runs(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(d.len().min(LARGEST / 4) * 4);
    let mut at = 0;
    while let Some(&c) = d.get(at) {
        let (bytes, zeros) = run(c);
        out.extend(d.get(at + 1..at + 1 + bytes)?);
        out.resize(out.len() + zeros, 0);
        at += 1 + bytes;
        if out.len() > LARGEST {
            return None;
        }
    }
    Some(out)
}

fn run(c: u8) -> (usize, usize) {
    match usize::from(c >> 6) {
        0 => (usize::from(c) + 1, 0),
        bytes => (bytes, usize::from(c & 0x3f) + 1),
    }
}

/// The same runs with the new bytes in them; one is only split where its zeros end.
fn repack_runs(old: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(old.len() + 64);
    let (mut at, mut from) = (0, 0);
    while let Some(&c) = old.get(at) {
        let (bytes, zeros) = run(c);
        let piece = new.get(from..from + bytes + zeros)?;
        if piece[bytes..].iter().all(|b| *b == 0) {
            out.push(c);
            out.extend(&piece[..bytes]);
        } else {
            pack_runs(piece, &mut out);
        }
        at += 1 + bytes;
        from += bytes + zeros;
    }
    (from == new.len()).then_some(out)
}

fn pack_runs(mut d: &[u8], out: &mut Vec<u8>) {
    while !d.is_empty() {
        let zero = d.iter().skip(1).position(|b| *b == 0).map(|n| n + 1);
        let taken = match zero {
            Some(bytes) if bytes <= 3 => {
                let zeros = d[bytes..].iter().take(64).take_while(|b| **b == 0).count();
                out.push((bytes << 6 | (zeros - 1)) as u8);
                out.extend(&d[..bytes]);
                bytes + zeros
            }
            _ => {
                let bytes = zero.map_or(d.len(), |n| n - 1).min(64);
                out.push(bytes as u8 - 1);
                out.extend(&d[..bytes]);
                bytes
            }
        };
        d = &d[taken..];
    }
}

/// What a code of World at War stands for: packed bytes after it, bytes of output, and how many
/// bytes of code there are.
fn eights(d: &[u8], at: usize) -> Option<(usize, usize, usize)> {
    match *d.get(at)? {
        0 | 0x80 => None,
        0xff => d.get(at + 1).map(|n| (usize::from(*n), usize::from(*n), 2)),
        c if c & 0x80 != 0 => Some((0, usize::from(c & 0x7f) * 8, 1)),
        c => Some((usize::from(c) * 8, usize::from(c) * 8, 1)),
    }
}

fn unpack_eights(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(d.len().min(LARGEST / 4) * 4);
    let mut at = 0;
    while at < d.len() {
        let (bytes, open, code) = eights(d, at)?;
        out.extend(d.get(at + code..at + code + bytes)?);
        out.resize(out.len() + open - bytes, 0);
        at += code + bytes;
        if out.len() > LARGEST {
            return None;
        }
    }
    Some(out)
}

fn repack_eights(old: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(old.len() + 64);
    let (mut at, mut from) = (0, 0);
    while at < old.len() {
        let (bytes, open, code) = eights(old, at)?;
        let piece = new.get(from..from + open)?;
        if bytes > 0 || piece.iter().all(|b| *b == 0) {
            out.extend(&old[at..at + code]);
            out.extend(&piece[..bytes]);
        } else {
            let units: Vec<&[u8]> = piece.chunks(8).collect();
            for same in units.chunk_by(|a, b| is_zero(a) == is_zero(b)) {
                if is_zero(same[0]) {
                    out.push(0x80 | same.len() as u8);
                } else {
                    out.push(same.len() as u8);
                    out.extend(same.concat());
                }
            }
        }
        at += code + bytes;
        from += open;
    }
    (from == new.len()).then_some(out)
}

fn is_zero(d: &[u8]) -> bool {
    d.iter().all(|b| *b == 0)
}

/// Blocks of LZO, each after its packed length.
const BLOCK: usize = 0x8000;

fn lzo_blocks(d: &[u8]) -> Option<Vec<(&[u8], Vec<u8>)>> {
    let mut found = Vec::new();
    let (mut at, mut total) = (0, 0);
    while at < d.len() {
        let end = (at + 4).checked_add(size_at(d, at)?)?;
        let packed = d.get(at + 4..end)?;
        let open = super::lzo1x::decompress_up_to(packed, BLOCK)?;
        total += open.len();
        if total > LARGEST {
            return None;
        }
        found.push((packed, open));
        at = end;
    }
    Some(found)
}

fn repack_lzo(old: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(old.len() + 1024);
    let mut from = 0;
    for (packed, open) in lzo_blocks(old)? {
        let piece = new.get(from..from + open.len())?;
        from += open.len();
        if piece == open {
            out.extend((packed.len() as u32).to_le_bytes());
            out.extend(packed);
            continue;
        }
        let packed = lzokay_native::compress(piece).ok()?;
        // Never written unless it unpacks to the same bytes again.
        if super::lzo1x::decompress(&packed, piece.len()).as_deref() != Some(piece) {
            return None;
        }
        out.extend((packed.len() as u32).to_le_bytes());
        out.extend(packed);
    }
    (from == new.len()).then_some(out)
}

fn unpack(pack: Pack, d: &[u8]) -> Option<Vec<u8>> {
    match pack {
        Pack::Zlib => unpack_runs(&unzlib_up_to(d, LARGEST)?),
        Pack::Runs => unpack_runs(d),
        Pack::Eights => unpack_eights(d),
        Pack::Lzo => Some(lzo_blocks(d)?.into_iter().flat_map(|b| b.1).collect()),
    }
}

fn repack(pack: Pack, old: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    match pack {
        Pack::Zlib => Some(zlib(&repack_runs(&unzlib_up_to(old, LARGEST)?, new)?, 1)),
        Pack::Runs => repack_runs(old, new),
        Pack::Eights => repack_eights(old, new),
        Pack::Lzo => repack_lzo(old, new),
    }
}

/// Puts the header, the state and the player's segment back. The others stay as they are.
fn put(outer: &[u8], open: &[u8]) -> Vec<u8> {
    rebuild(outer, open).unwrap_or_default()
}

fn rebuild(outer: &[u8], open: &[u8]) -> Option<Vec<u8>> {
    let g = game(outer)?;
    let mut sizes = bodies(g, outer)?;
    let first = g.start + sizes[0];
    let mut out = open.get(..g.start)?.to_vec();
    let mut from = g.start;
    for (n, part) in segments(g, outer)?.into_iter().enumerate() {
        let old = &outer[part.clone()];
        let mut fresh = None;
        if g.parts[1..].contains(&n) {
            let was = unpack(g.pack, old)?;
            let now = open.get(from..from + was.len())?;
            from += was.len();
            if now != was {
                let packed = repack(g.pack, old, now)?;
                if unpack(g.pack, &packed).as_deref() != Some(now) {
                    return None;
                }
                fresh = Some(packed);
            }
        }
        let body = fresh.as_deref().unwrap_or(old);
        let size = &mut sizes[usize::from(part.start > first)];
        *size = *size + body.len() - old.len();
        out.extend((body.len() as u32 + 4).to_le_bytes());
        out.extend(body);
    }
    for (n, size) in sizes.into_iter().enumerate() {
        put32(&mut out, g.size + n * 4, size as u32);
    }
    if let Some(sum) = g.sum {
        let sum = sum(&out[g.start..]);
        put32(&mut out, 8, sum);
    }
    (from == open.len()).then_some(out)
}

/// A list of names, each after its length. The first weapon has the number 1.
fn weapon_list(d: &[u8], at: usize) -> Option<Vec<String>> {
    let count = size_at(d, at).filter(|n| *n <= 2048)?;
    names(d, at + 4, count.checked_sub(1)?)
}

fn names(d: &[u8], mut at: usize, count: usize) -> Option<Vec<String>> {
    let mut all = vec![String::new()];
    for _ in 0..count {
        let end = at + 1 + usize::from(*d.get(at)?);
        all.push(String::from_utf8_lossy(d.get(at + 1..end)?).to_lowercase());
        at = end;
    }
    Some(all)
}

struct Weapon {
    /// What the pools of spare rounds and of magazines are called. Empty for none.
    ammo: &'static str,
    clip: &'static str,
    /// The most spare rounds and the size of the magazine, 0 when not known.
    most: i64,
    holds: i64,
}

type Weapons = HashMap<&'static str, Weapon>;

/// The weapons of a game in the order of its files, and the same by name.
fn weapons(game: &str) -> Option<&'static (Vec<&'static str>, Weapons)> {
    static ALL: OnceLock<HashMap<&'static str, (Vec<&'static str>, Weapons)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: HashMap<_, (Vec<_>, Weapons)> = HashMap::new();
        let mut section = "";
        for line in crate::packed_text!("fmt/data/cod_weapons.tsv").lines() {
            if let Some(name) = line.strip_prefix('#') {
                section = name;
            } else if let [name, ammo, clip, most, holds] = line.split('\t').collect::<Vec<_>>()[..] {
                let (order, table) = all.entry(section).or_default();
                let number = |s: &str| s.parse().unwrap_or(0);
                order.push(name);
                table.insert(name, Weapon { ammo, clip, most: number(most), holds: number(holds) });
            }
        }
        all
    })
    .get(game)
}

/// What the game calls a weapon, and whether it is thrown or placed. The names in the files end
/// in what is fitted to the weapon, so the longest start that is known counts.
fn label(file: &str) -> Option<(&'static str, bool)> {
    static ALL: OnceLock<HashMap<&'static str, (&'static str, bool)>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        include_str!("data/cod_names.tsv")
            .lines()
            .filter_map(|l| {
                let mut parts = l.split('\t');
                Some((parts.next()?, (parts.next()?, parts.next().is_some())))
            })
            .collect()
    });
    let mut start = file.strip_suffix("_sp").unwrap_or(file);
    loop {
        if let Some(found) = all.get(start) {
            return Some(*found);
        }
        start = &start[..start.rfind('_')?];
    }
}

/// One weapon of the player, with the places of its rounds.
struct Row {
    file: String,
    spare: Option<usize>,
    loaded: Option<usize>,
    most: i64,
    holds: i64,
}

fn rows(b: &mut Builder, d: &[u8], rows: &[Row]) {
    let (mut seen, mut used) = (Vec::new(), Vec::new());
    for row in rows {
        let Some((name, thrown)) = label(&row.file) else { continue };
        // Two ways to fire the same weapon.
        let same = (name, row.spare, row.loaded);
        if seen.contains(&same) {
            continue;
        }
        seen.push(same);
        let name = super::fields::unique(&mut used, name);
        let limit = |at: usize, known: i64, other: i64| i64::from(u32_at(d, at).unwrap_or(0)).max(if known > 0 { known } else { other });
        if thrown {
            if let Some(at) = row.loaded {
                b.ranged(&["Grenades", &name], at, Kind::U32, 0, limit(at, row.holds, MOST_GRENADES));
            }
            continue;
        }
        if let Some(at) = row.spare {
            b.ranged(&["Weapons", &name, "Spare ammo"], at, Kind::U32, 0, limit(at, row.most, MOST_ROUNDS));
        }
        match row.loaded {
            Some(at) if row.holds > 0 => {
                b.ranged(&["Weapons", &name, "Loaded"], at, Kind::U32, 0, limit(at, row.holds, 0));
            }
            Some(at) => b.info(&["Weapons", &name, "Loaded"], u32_at(d, at)),
            None => {}
        }
    }
}

/// The numbers the games give the names of pools: in the order they first come up.
fn pool<'a>(list: impl Iterator<Item = &'a str>, first: &[&'a str]) -> Vec<&'a str> {
    let mut all = first.to_vec();
    for name in list {
        if !all.contains(&name) {
            all.push(name);
        }
    }
    all
}

/// The weapons of the games with a table for every pool. `first` is what the tables start with.
/// Nothing when a count is in a pool that no held weapon has.
fn from_tables(d: &[u8], list: &[String], table: &Weapons, first: &[&str], spare: usize, loaded: usize, held: Range<usize>) -> Vec<Row> {
    let get = |file: &String| table.get(file.as_str());
    let ammo = pool(list.iter().skip(1).map(|w| get(w).map_or("", |w| w.ammo)), first);
    let clips = pool(list.iter().skip(1).map(|w| get(w).map_or("", |w| w.clip)), first);
    let mut found = Vec::new();
    let (mut spares, mut magazines) = (vec![], vec![]);
    for n in 1..held.len() * 8 {
        if d.get(held.start + n / 8).is_none_or(|b| b >> (n % 8) & 1 == 0) {
            continue;
        }
        let Some((file, w)) = list.get(n).and_then(|f| Some((f, get(f)?))) else { return Vec::new() };
        let place = |all: &[&str], name: &str, at: usize| all.iter().position(|n| *n == name).filter(|_| !name.is_empty()).map(|n| at + n * 4);
        let row = Row { file: file.clone(), spare: place(&ammo, w.ammo, spare), loaded: place(&clips, w.clip, loaded), most: w.most, holds: w.holds };
        spares.extend(row.spare);
        magazines.extend(row.loaded);
        found.push(row);
    }
    let explained = |at: usize, count: usize, places: &[usize]| (0..count).map(|n| at + n * 4).all(|at| u32_at(d, at) == Some(0) || places.contains(&at));
    let sound = explained(spare, ammo.len(), &spares) && explained(loaded, clips.len(), &magazines);
    if sound { found } else { Vec::new() }
}

fn arms(g: &Game, d: &[u8], me: usize, list: &[String]) -> Vec<Row> {
    let named = |n: usize| list.get(n).filter(|_| n > 0).cloned();
    let used = |at: usize, step: usize| (0..HELD).map(|n| me + at + n * step).filter(|at| size_at(d, *at).is_some_and(|n| n > 0)).collect::<Vec<_>>();
    let row = |file: String, spare, loaded| Row { file, spare, loaded, most: 0, holds: 0 };
    match g.arms {
        Arms::None => Vec::new(),
        Arms::Tables { spare, loaded, held } => {
            let Some((_, table)) = weapons(g.table) else { return Vec::new() };
            from_tables(d, list, table, &[""], me + spare, me + loaded, me + held..me + held + 16)
        }
        Arms::Pools { held, spare, loaded } => {
            let held: Vec<String> = used(held, 24).into_iter().filter_map(|at| named(size_at(d, at)?)).filter(|w| !w.contains("knife") && !w.contains("hands")).collect();
            let (spare, loaded) = (used(spare, 8), used(loaded, 8));
            // A pair of pistols has two magazines.
            let two = |w: &String| w.contains("dw_");
            if spare.len() != held.len() || loaded.len() != held.len() + held.iter().filter(|w| two(w)).count() {
                return Vec::new();
            }
            let mut clips = loaded.into_iter();
            held.into_iter()
                .zip(spare)
                .map(|(w, spare)| {
                    let mut clip = clips.next();
                    if two(&w) {
                        clips.next();
                        clip = None;
                    }
                    row(w, Some(spare + 4), clip.map(|at| at + 4))
                })
                .collect()
        }
        Arms::Slots { held, spare, loaded } => (0..HELD)
            .filter_map(|n| {
                // The higher bits say what is fitted to the weapon.
                let file = named(size_at(d, me + held + n * 24)? & 0x7f)?;
                let (spare, loaded) = (me + spare + n * 4, me + loaded + n * 4);
                let empty = u32_at(d, spare)? == 0 && u32_at(d, loaded)? == 0;
                (!empty).then(|| row(file, Some(spare), Some(loaded)))
            })
            .collect(),
        Arms::Shared { held, spare, loaded } => {
            let Some((_, table)) = weapons(g.table) else { return Vec::new() };
            let held: Option<Vec<_>> = used(held, 4).into_iter().map(|at| named(size_at(d, at)?).and_then(|f| table.get(f.as_str()).map(|w| (f, w)))).collect();
            let Some(held) = held else { return Vec::new() };
            let ammo = pool(held.iter().map(|w| w.1.ammo), &[]);
            let clips = pool(held.iter().map(|w| w.1.clip), &[]);
            let (spare, loaded) = (used(spare, 8), used(loaded, 12));
            // An empty magazine can lose its place, and then nobody knows whose the others are.
            let place = |all: &[&str], name: &str, at: &[usize]| all.iter().position(|n| *n == name).filter(|_| all.len() == at.len()).map(|n| at[n] + 4);
            held.into_iter()
                .map(|(file, w)| Row { file, spare: place(&ammo, w.ammo, &spare), loaded: place(&clips, w.clip, &loaded), most: w.most, holds: w.holds })
                .collect()
        }
        Arms::Named { spare, loaded } => {
            let (spare, loaded) = (used(spare, 8), used(loaded, 12));
            // Ghosts marks what is fitted in the higher bits.
            let file = |at: usize| named(size_at(d, at)? & 0x7fff);
            let same = |a: usize, b: usize| file(a).zip(file(b)).is_some_and(|(a, b)| label(&a) == label(&b));
            if spare.len() != loaded.len() || !spare.iter().zip(&loaded).all(|(a, b)| same(*a, *b)) {
                return Vec::new();
            }
            spare.into_iter().zip(loaded).filter_map(|(a, b)| Some(row(file(b)?, Some(a + 4), Some(b + 4)))).collect()
        }
    }
}

/// The player's record: gravity, a walking speed, the height of the eyes and the health.
fn player(g: &Game, d: &[u8], within: Range<usize>) -> Option<usize> {
    let mut found = memchr::memmem::find_iter(&d[within.clone()], &GRAVITY).filter_map(|at| (within.start + at).checked_sub(GRAVITY_AT)).filter(|&at| {
        let speed = [4, 8].iter().any(|n| u32_at(d, at + GRAVITY_AT + n).is_some_and(|v| (1..=1000).contains(&v)));
        let eyes = u32_at(d, at + g.eyes).map(f32::from_bits).is_some_and(|v| (5.0..=80.0).contains(&v));
        let health = u32_at(d, at + g.health).is_some_and(|v| (1..=10_000).contains(&v));
        let most = u32_at(d, at + g.most).is_some_and(|v| (1..=10_000).contains(&v));
        at >= within.start && speed && eyes && health && most
    });
    let at = found.next()?;
    found.next().is_none().then_some(at)
}

const NO_PLAYER: &str = "The player isn't in this save. Use one saved during a mission.";

/// The health and the most of it, with the copies in the player's object.
fn health(b: &mut Builder, d: &[u8], now: usize, most: usize, copy: usize) {
    b.ranged(&["Player", "Health"], now, Kind::U32, 1, MOST_HEALTH);
    b.mirror(&["Player", "Health"], copy);
    if u32_at(d, copy + 4) == u32_at(d, most) {
        b.ranged(&["Player", "Max health"], most, Kind::U32, 1, MOST_HEALTH);
        b.mirror(&["Player", "Max health"], copy + 4);
    }
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some() || early(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if let Some(e) = early(d) {
        return parse_early(e, d);
    }
    let g = game(d).ok_or(problem!(OtherFile, "This is not a save of a game this editor knows"))?;
    let bad = "This save could not be unpacked.";
    let parts = segments(g, d).ok_or(bad)?;
    let part = |n: usize| unpack(g.pack, &d[parts.get(g.parts[n])?.clone()]);
    let list = part(0).ok_or(bad)?;
    let mut open = d[..g.start].to_vec();
    open.extend(part(1).ok_or(bad)?);
    let state = g.start..open.len();
    open.extend(part(2).ok_or(bad)?);
    let level = state.end..open.len();

    let me = player(g, &open, level.clone()).ok_or(NO_PLAYER)?;
    let now = u32_at(&open, me + g.health);
    // The game takes the health from the player's object when it loads a save.
    let mut copies = memchr::memmem::find_iter(&open[level.clone()], b"player\0").filter_map(|at| (level.start + at).checked_sub(g.word)).filter(|&at| at >= level.start && u32_at(&open, at) == now);
    let (Some(copy), None) = (copies.next(), copies.next()) else { return Err(NO_PLAYER.into()) };

    let mut b = Builder::new(&open);
    b.inside(d, put);
    health(&mut b, &open, me + g.health, me + g.most, copy);
    if let Some((header, back)) = g.skill {
        let pair = [open.get(header..header + 4), open.get(me + g.most..me + g.most + 4)].map(Option::unwrap_or_default).concat();
        let mut places = (0..GROUPS).filter_map(|n| state.end.checked_sub(back + n * GROUP)).filter(|&at| at >= state.start && open.get(at..at + 8) == Some(&pair[..]));
        if let (Some(at), None) = (places.next(), places.next()) {
            b.named(&["Player", "Difficulty"], header, Kind::U32, &LEVELS);
            b.mirror(&["Player", "Difficulty"], at);
            b.mirror(&["Player", "Max health"], at + 4);
        }
    }
    let list = weapon_list(&list, g.list).unwrap_or_default();
    rows(&mut b, &open, &arms(g, &open, me, &list));
    Ok(b.finish(g.kind, Checksum::None))
}

/// The first two games and United Offensive.
struct Early {
    kind: &'static str,
    version: u32,
    /// The unpacked length of the player's record and of an object.
    client: usize,
    object: usize,
    /// The health in both, and the spare rounds in the first.
    health: usize,
    copy: usize,
    spare: usize,
    /// How many pools there are, and how many bytes say which weapons are held.
    pools: usize,
    held: usize,
    table: &'static str,
}

const EARLY: [Early; 3] = [
    Early { kind: "Call of Duty save", version: 0x11a, client: 29928, object: 712, health: 0xe4, copy: 472, spare: 0xf8, pools: 64, held: 8, table: "cod1" },
    Early { kind: "Call of Duty: United Offensive save", version: 0x11b, client: 33584, object: 720, health: 0x10c, copy: 480, spare: 0x120, pools: 128, held: 12, table: "uo" },
    Early { kind: "Call of Duty 2 save", version: 0x99, client: 34488, object: 508, health: 0x108, copy: 316, spare: 0x11c, pools: 128, held: 16, table: "cod2" },
];

const SECOND_START: usize = 0x4d8;
const SECOND_OPEN: usize = 0x4d0;
const SECOND_PACKED: usize = 0x4d4;

fn early(d: &[u8]) -> Option<&'static Early> {
    let version = u32_at(d, 0)?;
    let e = EARLY.iter().find(|e| e.version == version)?;
    let sound = if e.table == "cod2" {
        size_at(d, SECOND_PACKED).and_then(|n| n.checked_add(SECOND_START)) == Some(d.len())
    } else {
        // The name of the level and the date.
        let level = usize::from(*d.get(4)?);
        d.get(5..5 + level).is_some_and(|n| level > 0 && n.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')) && matches!(d.get(5 + level), Some(20..=30))
    };
    sound.then_some(e)
}

/// Where the zlib data starts, and what is in it.
fn early_body(e: &Early, d: &[u8]) -> Option<(usize, Vec<u8>)> {
    let read = |at: usize, size: usize| unzlib_up_to(d.get(at..)?, size.min(LARGEST)).filter(|o| o.len() == size);
    if e.table == "cod2" {
        return Some((SECOND_START, read(SECOND_START, size_at(d, SECOND_OPEN)?)?));
    }
    // The texts before it have no fixed length.
    (8..d.len().min(0x1000)).filter(|&at| d[at] == 0x78 && d.get(at..at + 2).is_some_and(|h| (usize::from(h[0]) * 256 + usize::from(h[1])).is_multiple_of(31))).find_map(|at| Some((at, read(at, size_at(d, at - 4)?)?)))
}

/// A record: up to 127 bytes as they are, or up to 127 zeros. None unless it has this length.
/// `tried` counts the bytes of output.
fn unpack_record(d: &[u8], size: usize, tried: &mut usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < d.len() {
        let n = usize::from(d[at] & 0x7f);
        if d[at] & 0x80 != 0 {
            out.resize(out.len() + n, 0);
            at += 1;
        } else {
            out.extend(d.get(at + 1..at + 1 + n).filter(|_| n > 0)?);
            at += 1 + n;
        }
        *tried += n;
        if out.len() > size {
            return None;
        }
    }
    (out.len() == size).then_some(out)
}

fn pack_record(d: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for same in d.chunk_by(|a, b| (*a == 0) == (*b == 0)) {
        for run in same.chunks(127) {
            if run[0] == 0 {
                out.push(0x80 | run.len() as u8);
            } else {
                out.push(run.len() as u8);
                out.extend(run);
            }
        }
    }
    out
}

const MOST_TRIED: usize = 1 << 30;

/// The packed bytes of the player's record and of the player's object, and both unpacked.
struct Records {
    client: (Range<usize>, Vec<u8>),
    object: (Range<usize>, Vec<u8>),
}

fn records(e: &Early, body: &[u8]) -> Option<Records> {
    // A damaged file could look like a record everywhere, and trying them all would take minutes.
    let mut tried = 0;
    let mut find = |number: Option<u32>, size: usize, sound: &dyn Fn(&[u8]) -> bool| {
        let mut found = (4..body.len().saturating_sub(4)).filter_map(|at| {
            let end = (at + 4).checked_add(size_at(body, at).filter(|n| (8..60_000).contains(n))?)?;
            if number.is_some() && u32_at(body, at - 4) != number {
                return None;
            }
            let packed = body.get(at + 4..end).filter(|_| tried < MOST_TRIED)?;
            let open = unpack_record(packed, size, &mut tried)?;
            sound(&open).then_some((at + 4..end, open))
        });
        let one = found.next()?;
        found.next().is_none().then_some(one)
    };
    let sane = |v: Option<u32>| v.is_some_and(|v| (1..=10_000).contains(&v));
    let client = find(None, e.client, &|r| sane(u32_at(r, e.health)) && sane(u32_at(r, e.health + 8)))?;
    let now = u32_at(&client.1, e.health);
    let object = find(Some(0), e.object, &|r| u32_at(r, e.copy) == now)?;
    let apart = client.0.end <= object.0.start - 8 || object.0.end <= client.0.start - 4;
    (apart && tried < MOST_TRIED).then_some(Records { client, object })
}

fn parse_early(e: &Early, d: &[u8]) -> Result<TreeDoc, String> {
    let (_, body) = early_body(e, d).ok_or(problem!(Unpack, "This save could not be unpacked"))?;
    let r = records(e, &body).ok_or(NO_PLAYER)?;
    let open = [&r.client.1[..], &r.object.1].concat();
    let mut b = Builder::new(&open);
    b.inside(d, put_early);
    health(&mut b, &open, e.health, e.health + 8, e.client + e.copy);
    let loaded = e.spare + e.pools * 4;
    if let Some((order, table)) = weapons(e.table) {
        let list = if e.table == "cod2" {
            // The first two bytes are the end of something else.
            size_at(&body, 2).filter(|n| *n <= 2048).and_then(|n| names(&body, 6, n)).unwrap_or_default()
        } else {
            [""].iter().chain(order).map(|w| w.to_string()).collect()
        };
        // The magazines are one fewer than the pools.
        let held = loaded + (e.pools - 1) * 4;
        rows(&mut b, &open, &from_tables(&open, &list, table, &[], e.spare, loaded, held..held + e.held));
    }
    Ok(b.finish(e.kind, Checksum::None))
}

fn put_early(outer: &[u8], open: &[u8]) -> Vec<u8> {
    rebuild_early(outer, open).unwrap_or_default()
}

fn rebuild_early(outer: &[u8], open: &[u8]) -> Option<Vec<u8>> {
    let e = early(outer)?;
    let (start, mut body) = early_body(e, outer)?;
    let r = records(e, &body)?;
    let (client, object) = open.split_at_checked(e.client)?;
    let mut changed = [(r.client, client), (r.object, object)];
    if changed.iter().all(|((_, was), now)| was == now) {
        return Some(outer.to_vec());
    }
    // The later one first, so that the place of the other stays right.
    changed.sort_by_key(|((at, _), _)| std::cmp::Reverse(at.start));
    for ((at, was), now) in changed {
        if was != now {
            let packed = pack_record(now);
            put32(&mut body, at.start - 4, packed.len() as u32);
            body.splice(at, packed);
        }
    }
    let packed = zlib(&body, 6);
    let mut out = [&outer[..start], &packed].concat();
    put32(&mut out, start - if e.table == "cod2" { 8 } else { 4 }, body.len() as u32);
    if e.table == "cod2" {
        put32(&mut out, SECOND_PACKED, packed.len() as u32);
        put32(&mut out, 8, super::raven::check(&body));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A segment or a record under construction.
    struct Data(Vec<u8>);

    impl Data {
        fn put(&mut self, at: usize, all: &[u32]) -> &mut Self {
            for (n, v) in all.iter().enumerate() {
                put32(&mut self.0, at + n * 4, *v);
            }
            self
        }
    }

    fn weapon_names(all: &[&str]) -> Vec<u8> {
        all.iter().flat_map(|n| [&[n.len() as u8], n.as_bytes()].concat()).collect()
    }

    /// Packed without any zeros left out, as the reader takes it too.
    fn pack(g: &Game, open: &[u8]) -> Vec<u8> {
        let mut runs = Vec::new();
        pack_runs(open, &mut runs);
        match g.pack {
            Pack::Zlib => zlib(&runs, 1),
            Pack::Runs => runs,
            Pack::Eights => {
                let whole = open.len() / 8 * 8;
                let mut out: Vec<u8> = open[..whole].chunks(8).flat_map(|c| if is_zero(c) { vec![0x81] } else { [&[1], c].concat() }).collect();
                if whole < open.len() {
                    out.extend([0xff, (open.len() - whole) as u8]);
                    out.extend(&open[whole..]);
                }
                out
            }
            Pack::Lzo => open
                .chunks(32_760)
                .flat_map(|c| {
                    let packed = lzokay_native::compress(c).unwrap();
                    [&(packed.len() as u32).to_le_bytes()[..], &packed].concat()
                })
                .collect(),
        }
    }

    const ME: usize = 0x3000;

    /// A save of the game with this version, whose player is set up by `arm`.
    fn sample(version: u32, weapons: &[&str], arm: impl Fn(&mut Data)) -> Vec<u8> {
        let g = GAMES.iter().find(|g| g.version == version).unwrap();
        let list = [vec![7; g.list], (weapons.len() as u32 + 1).to_le_bytes().to_vec(), weapon_names(weapons)].concat();
        let mut state = Data((0..6000).map(|n| (n % 7 * (n / 100 % 2)) as u8).collect());
        let mut level = Data(vec![0; 0x4000]);
        level.put(0x400, &[100, 100]);
        level.0[0x400 + g.word..][..7].copy_from_slice(b"player\0");
        level.put(ME + GRAVITY_AT, &[800, 0, 190]).put(ME + g.eyes, &[60f32.to_bits()]).put(ME + g.health, &[100]).put(ME + g.most, &[100]);
        // The same gravity in something that isn't the player.
        level.put(0x1000, &[800, 190]);
        arm(&mut level);
        let mut d = Data(vec![0; g.start]);
        d.put(0, &[version]);
        if let Some((at, back)) = g.skill {
            d.put(at, &[2]);
            state.put(6000 - back - GROUP, &[2, 100]);
        }
        let mut parts: Vec<Vec<u8>> = vec![vec![1; 5]; g.parts[2] + 3];
        parts[g.parts[0]] = list;
        parts[g.parts[1]] = state.0;
        parts[g.parts[2]] = level.0;
        let packed: Vec<Vec<u8>> = parts.iter().map(|p| pack(g, p)).map(|p| [&(p.len() as u32 + 4).to_le_bytes()[..], &p].concat()).collect();
        let last = packed.len() - 1;
        let (one, two) = (packed[..last].concat(), &packed[last]);
        if matches!(g.pack, Pack::Eights | Pack::Lzo) {
            d.put(g.size, &[one.len() as u32, two.len() as u32]);
        } else {
            d.put(g.size, &[(one.len() + two.len()) as u32]);
        }
        d.0.extend([&one[..], two].concat());
        if let Some(sum) = g.sum {
            let sum = sum(&d.0[g.start..]);
            d.put(8, &[sum]);
        }
        d.0
    }

    fn samples() -> Vec<(Vec<u8>, serde_json::Value)> {
        let tables = |spare: usize, loaded: usize, held: usize| {
            move |d: &mut Data| {
                // Two weapons and the grenades. The pools start with one that has no name.
                d.put(ME + held, &[0b1110]).put(ME + spare + 4, &[270, 24]).put(ME + loaded + 4, &[30, 7, 3]);
            }
        };
        let pistol = json!({ "Spare ammo": 24, "Loaded": 7 });
        let modern = json!({ "Weapons": { "MP5": { "Spare ammo": 270, "Loaded": 30 }, "M1911": pistol }, "Grenades": { "Frag grenade": 3 } });
        let mut all = vec![
            (sample(0x121, &["mp5", "colt45", "fraggrenade"], tables(0x134, 0x334, 0x534)), modern.clone()),
            (
                sample(0x128, &["thompson", "colt", "mk2_frag"], tables(0x164, 0x5e4, 0x7e4)),
                json!({ "Weapons": { "Thompson": { "Spare ammo": 270, "Loaded": 30 }, "M1911": pistol }, "Grenades": { "Mk 2 grenade": 3 } }),
            ),
        ];
        let list = ["knife_sp", "ak47_acog_sp", "cz75dw_sp", "frag_grenade_sp"];
        all.push((
            sample(0x134, &list, |d| {
                for n in 0..4 {
                    d.put(ME + 0x1bc + n * 24, &[n as u32 + 1]);
                }
                d.put(ME + 0x324, &[4, 270, 6, 80, 3, 0]).put(ME + 0x39c, &[4, 30, 7, 20, 8, 20, 9, 3]);
            }),
            json!({ "Weapons": { "AK-47": { "Spare ammo": 270, "Loaded": 30 }, "CZ75 (dual)": { "Spare ammo": 80 } }, "Grenades": { "Frag grenade": 3 } }),
        ));
        all.push((
            sample(0x1b, &list, |d| {
                for (n, (spare, loaded)) in [(0, 0), (270, 30), (0, 0), (0, 3)].into_iter().enumerate() {
                    d.put(ME + 0x1d0 + n * 24, &[0xb8c180 | (n as u32 + 1)]).put(ME + 0x338 + n * 4, &[spare]).put(ME + 0x374 + n * 4, &[loaded]);
                }
            }),
            json!({ "Weapons": { "AK-47": { "Spare ammo": 270, "Loaded": 30 } }, "Grenades": { "Frag grenade": 3 } }),
        ));
        all.push((
            sample(461, &["mp5", "colt45", "fraggrenade"], |d| {
                d.put(ME + 0x224, &[1, 2, 3]).put(ME + 0x2dc, &[6, 270, 8, 24, 9, 0]).put(ME + 0x354, &[6, 30, 0, 8, 7, 0, 9, 3, 0]);
            }),
            modern,
        ));
        for (version, spare, loaded, fitted) in [(40, 0x354, 0x3cc, 0), (71, 0x440, 0x4b8, 0x8000)] {
            all.push((
                sample(version, &["ak47", "ak47_reflex", "fraggrenade"], |d| {
                    d.put(ME + spare, &[1, 270, 3, 0]).put(ME + loaded, &[2 | fitted, 30, 0, 3, 3, 0]);
                }),
                json!({ "Weapons": { "AK-47": { "Spare ammo": 270, "Loaded": 30 } }, "Grenades": { "Frag grenade": 3 } }),
            ));
        }
        all.extend([95, 331].map(|v| (sample(v, &["frag"], |_| {}), json!({}))));
        all
    }

    /// The first games: a body with the player's record and object in it.
    fn early_sample(e: &Early) -> Vec<u8> {
        let mut client = Data(vec![0; e.client]);
        client.0[7000..7300].fill(5);
        client.put(e.health, &[600, 0, 600]);
        let loaded = e.spare + e.pools * 4;
        let names = ["bar", "colt", "fraggrenade"];
        let list = if e.table == "cod2" { names.map(str::to_string).to_vec() } else { weapons(e.table).unwrap().0.iter().map(|n| n.to_string()).collect() };
        let (_, table) = weapons(e.table).unwrap();
        let pools = pool(list.iter().map(|n| table[n.as_str()].ammo), &[]);
        let held = loaded + (e.pools - 1) * 4;
        for (name, spare, clip) in [("bar", 180, 20), ("colt", 21, 7), ("fraggrenade", 0, 3)] {
            let number = list.iter().position(|n| n == name).unwrap() + 1;
            let place = pools.iter().position(|n| *n == table[name].ammo).unwrap() * 4;
            client.put(e.spare + place, &[spare]).put(loaded + place, &[clip]);
            client.0[held + number / 8] |= 1 << (number % 8);
        }
        let mut object = Data(vec![0; e.object]);
        object.put(e.copy, &[600, 600]);
        let record = |number: u32, d: &[u8]| {
            let packed = pack_record(d);
            [&number.to_le_bytes()[..], &(packed.len() as u32).to_le_bytes(), &packed].concat()
        };
        let body = [vec![9, 9], (names.len() as u32).to_le_bytes().to_vec(), weapon_names(&names), record(0, &object.0), record(4, &object.0), record(0, &client.0), vec![0xff; 40]].concat();
        let packed = zlib(&body, 6);
        if e.table == "cod2" {
            let mut d = Data(vec![0; SECOND_START]);
            d.put(0, &[e.version]).put(8, &[super::super::raven::check(&body)]).put(SECOND_OPEN, &[body.len() as u32, packed.len() as u32]);
            d.0.extend(packed);
            return d.0;
        }
        [&e.version.to_le_bytes()[..], &weapon_names(&["pavlov", "4511 Mar  2 2004 00:03:16"]), &[0x78, 0xda, 1], &(body.len() as u32).to_le_bytes(), &packed].concat()
    }

    fn opens(d: &[u8], kind: &str) -> TreeDoc {
        let doc = crate::fmt::parse_binary(d).unwrap();
        assert_eq!(doc.kind_name, kind);
        assert!(doc.to_bytes().unwrap() == d);
        doc
    }

    #[test]
    fn health_difficulty_and_rounds_round_trip() {
        for ((d, arms), g) in samples().iter().zip([0, 1, 2, 3, 4, 5, 6, 7, 8].map(|n| &GAMES[n])) {
            let mut doc = opens(d, g.kind);
            for group in ["Weapons", "Grenades"] {
                assert_eq!(doc.view.get(group), arms.get(group), "{}", g.kind);
            }
            doc.set("/Player/Health", 250.into()).unwrap();
            doc.set("/Player/Max health", 300.into()).unwrap();
            if g.skill.is_some() {
                assert_eq!(doc.view["Player"]["Difficulty"], "Hardened");
                doc.set("/Player/Difficulty", "Recruit".into()).unwrap();
            }
            for name in arms.get("Weapons").and_then(|w| w.as_object()).into_iter().flat_map(|w| w.keys()) {
                doc.set(&format!("/Weapons/{name}/Spare ammo"), 5.into()).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            let again = opens(&out, g.kind);
            assert_eq!(again.view, doc.view);
            if let Some(sum) = g.sum {
                assert_eq!(u32_at(&out, 8), Some(sum(&out[g.start..])));
            }
            // The object in the level and the state have the new values too.
            let part = |n: usize| unpack(g.pack, &out[segments(g, &out).unwrap()[g.parts[n]].clone()]).unwrap();
            assert_eq!(u32s(&part(2), 0x400, 2, 4), [250, 300]);
            if let Some((_, back)) = g.skill {
                assert_eq!(u32s(&part(1), 6000 - back - GROUP, 2, 4)[0], 0);
            }
        }
    }

    #[test]
    fn the_first_games_round_trip() {
        for e in &EARLY {
            let mut doc = opens(&early_sample(e), e.kind);
            assert_eq!(doc.view["Player"], json!({ "Health": 600, "Max health": 600 }));
            assert_eq!(doc.view["Weapons"], json!({ "BAR": { "Spare ammo": 180, "Loaded": 20 }, "M1911": { "Spare ammo": 21, "Loaded": 7 } }));
            assert_eq!(doc.view["Grenades"], json!({ "Frag grenade": 3 }));
            doc.set("/Player/Health", 350.into()).unwrap();
            doc.set("/Weapons/BAR/Spare ammo", 200.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(opens(&out, e.kind).view, doc.view);
            let (_, body) = early_body(e, &out).unwrap();
            assert_eq!(u32_at(&records(e, &body).unwrap().object.1, e.copy), Some(350));
        }
    }

    #[test]
    fn a_save_without_the_player_is_refused() {
        let g = &GAMES[0];
        let d = sample(g.version, &["mp5"], |d| {
            d.put(ME + g.eyes, &[0]);
        });
        assert_eq!(parse(&d).err().as_deref(), Some(NO_PLAYER));
        assert!(!looks(&d[..d.len() - 1]));
        assert!(!looks(&g.version.to_le_bytes()));
    }

    #[test]
    fn rounds_nobody_holds_hide_the_weapons() {
        let d = sample(0x121, &["mp5", "colt45"], |d| {
            d.put(ME + 0x534, &[0b10]).put(ME + 0x134 + 8, &[24]);
        });
        assert!(opens(&d, GAMES[0].kind).view.get("Weapons").is_none());
    }

    #[test]
    fn every_weapon_with_rounds_in_the_table_is_sound() {
        for game in ["cod1", "uo", "cod2", "cod4", "waw", "mw2"] {
            let (order, table) = weapons(game).unwrap();
            assert_eq!(order.len(), table.len());
            assert!(table.values().all(|w| (0..=5000).contains(&w.most) && (0..=5000).contains(&w.holds)));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for (n, (d, _)) in samples().iter().enumerate() {
            crate::edit_fuzz::edits_hold(&format!("{n}.svg"), d, 12);
        }
        for e in &EARLY {
            crate::edit_fuzz::edits_hold("pavlov.svg", &early_sample(e), 12);
        }
    }
}
