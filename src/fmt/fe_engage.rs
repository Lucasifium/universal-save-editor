//! Fire Emblem Engage (Switch): the `Auto` and `Manual<n>` files of format 9 (game 1.0 to 2.0).
//!
//! A header, an index of sections, the sections and two CRC-32s. Units, items and skills are
//! records of varying length, so a changed item or skill goes through `apply`, which cuts and
//! fills the record and moves the sizes and the index along. Things are named by a hash of the
//! game's own Japanese id. Layout, names and rules ported from mjsxi's fe-save-editor (GPL-3.0).

use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Fire Emblem Engage save";
static DATA: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/fe_engage.tsv"));

const INDEX: usize = 0x80;
const FIRST: usize = INDEX + 4 + 32 * 4;
const HEADER_CRC: usize = 0x42;
const PLAY_TIME: usize = 0x28;
const MARK: u32 = 0xCDCD_CDCD;
const NONE: u16 = 0xCCDB;
const SOME: u16 = 0xEFCD;
/// The kind of an inherited skill in a unit's lists.
const INHERITED: u32 = 11;
const EMPTY: &str = "Empty";
const NO_SKILL: &str = "None";
const STATS: [&str; 9] = ["HP", "Strength", "Dexterity", "Speed", "Luck", "Defense", "Magic", "Resistance", "Build"];
const RANKS: [&str; 4] = ["None", "C", "B", "A"];
pub const INGOTS: [&str; 3] = ["Iron Ingot", "Steel Ingot", "Silver Ingot"];

struct Item {
    name: &'static str,
    /// 255 never wears out.
    uses: u8,
    forge: u8,
    engrave: bool,
    /// Only one of several things with the same name is offered.
    offered: bool,
}

struct Person {
    name: &'static str,
    birth: u32,
    limits: Vec<i64>,
}

struct Class {
    name: &'static str,
    max: u8,
    flags: u8,
    advanced: bool,
    promoted: u32,
    weapons: Vec<i64>,
    base: Vec<i64>,
    limits: Vec<i64>,
}

struct Skill {
    name: &'static str,
    offered: bool,
    family: u32,
    tier: u32,
}

#[derive(Default)]
struct Tables {
    items: HashMap<u32, Item>,
    persons: HashMap<u32, Person>,
    classes: HashMap<u32, Class>,
    skills: HashMap<u32, Skill>,
    /// Emblems and bracelets, with the hash of the variable that lifts their bond cap.
    emblems: HashMap<u32, (&'static str, u32)>,
    rings: HashMap<u32, &'static str>,
    /// The two characters of a pair and the points for ranks C, B and A.
    pairs: HashMap<u32, (u32, u32, [u8; 3])>,
    /// Counted things: the game's id, the name and the most one save holds.
    counted: Vec<(&'static str, &'static str, u32)>,
}

fn list(s: &str) -> Vec<i64> {
    s.split(',').map(|n| n.parse().unwrap_or(0)).collect()
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = Tables::default();
        for l in DATA.lines() {
            let c: Vec<&'static str> = l.split('\t').collect();
            let n = |i: usize| -> u32 { c.get(i).and_then(|s| s.parse().ok()).unwrap_or(0) };
            match c[0] {
                "I" | "J" => drop(t.items.insert(n(1), Item { name: c[2], uses: n(3) as u8, forge: n(4) as u8, engrave: n(5) == 1, offered: c[0] == "I" })),
                "N" => drop(t.items.insert(n(1), Item { name: c[2], uses: 255, forge: 0, engrave: false, offered: false })),
                "P" => drop(t.persons.insert(n(1), Person { name: c[2], birth: n(4), limits: list(c[5]) })),
                "C" => drop(t.classes.insert(
                    n(1),
                    Class { name: c[2], max: n(3) as u8, flags: n(4) as u8, advanced: n(5) == 1, promoted: n(6), weapons: list(c[7]), base: list(c[8]), limits: list(c[9]) },
                )),
                "S" => drop(t.skills.insert(n(1), Skill { name: c[2], offered: n(3) == 1, family: n(4), tier: n(5) })),
                "G" => drop(t.emblems.insert(n(1), (c[2], n(3)))),
                "R" => drop(t.rings.insert(n(1), c[2])),
                "U" => drop(t.pairs.insert(n(1), (n(2), n(3), [n(4) as u8, n(5) as u8, n(6) as u8]))),
                "Q" => t.counted.push((c[1], c[2], n(3))),
                _ => {}
            }
        }
        t
    })
}

fn item_named(name: &str) -> Option<u32> {
    static N: OnceLock<HashMap<&'static str, u32>> = OnceLock::new();
    N.get_or_init(|| tables().items.iter().filter(|(_, i)| i.offered).map(|(&h, i)| (i.name, h)).collect()).get(name).copied()
}

fn skill_named(name: &str) -> Option<u32> {
    static N: OnceLock<HashMap<&'static str, u32>> = OnceLock::new();
    N.get_or_init(|| tables().skills.iter().filter(|(_, s)| s.offered).map(|(&h, s)| (s.name, h)).collect()).get(name).copied()
}

/// `first`, then every name in order.
fn menu<'a>(first: &str, names: impl Iterator<Item = &'a str>) -> Choices {
    let mut n: Vec<&str> = names.collect();
    n.sort_by_key(|s| s.to_lowercase());
    let all: Vec<(String, u64)> = std::iter::once(first).chain(n).enumerate().map(|(i, s)| (s.to_string(), i as u64)).collect();
    Choices::new(&all)
}

/// FNV-1 over the UTF-16 units, the way the game hashes its ids.
fn hash(id: &str) -> u32 {
    id.encode_utf16().fold(2_166_136_261, |h: u32, u| h.wrapping_mul(16_777_619) ^ u32::from(u))
}

/// Reads one field after another; every step fails past the end.
struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    end: usize,
}

impl<'a> Reader<'a> {
    fn new(d: &'a [u8], r: Range<usize>) -> Self {
        Reader { d, at: r.start, end: r.end.min(d.len()) }
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let to = self.at.checked_add(n).filter(|&e| e <= self.end)?;
        let s = &self.d[self.at..to];
        self.at = to;
        Some(s)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|s| u16::from_le_bytes([s[0], s[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn is(&mut self, v: u32) -> Option<()> {
        (self.u32()? == v).then_some(())
    }

    fn flag(&mut self) -> Option<bool> {
        self.u8().filter(|&b| b < 2).map(|b| b == 1)
    }

    /// What a reference points at: `Some(None)` is a reference to nothing.
    fn reference(&mut self) -> Option<Option<u32>> {
        match self.u16()? {
            NONE => Some(None),
            SOME => self.u32().map(Some),
            _ => None,
        }
    }

    fn text(&mut self) -> Option<String> {
        let n = self.u32()?;
        if n == u32::MAX {
            return Some(String::new());
        }
        let s = self.take(n as usize)?;
        Some(String::from_utf16_lossy(&s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
    }

    fn done(&self) -> Option<()> {
        (self.at == self.end).then_some(())
    }
}

struct Carried {
    /// The whole record, from its version to its last byte.
    at: Range<usize>,
    /// The item, and where its uses and forge level are.
    item: Option<(u32, usize)>,
}

fn carried(r: &mut Reader) -> Option<Carried> {
    let from = r.at;
    r.is(5)?;
    let mut item = None;
    if r.flag()? {
        let id = r.reference()??;
        item = Some((id, r.at));
        r.take(6)?;
        r.reference()?;
    }
    Some(Carried { at: from..r.at, item })
}

#[derive(Clone, PartialEq)]
struct Learnt {
    id: u32,
    age: u32,
    kind: u32,
}

fn skill_list(r: &mut Reader) -> Option<(Range<usize>, Vec<Learnt>)> {
    let from = r.at;
    r.is(1)?;
    let n = r.u32()?;
    let mut out = vec![];
    for _ in 0..n {
        out.push(Learnt { id: r.reference()??, age: r.u32()?, kind: r.u32()? });
    }
    Some((from..r.at, out))
}

fn write_skills(l: &[Learnt]) -> Vec<u8> {
    let mut out = 1u32.to_le_bytes().to_vec();
    out.extend((l.len() as u32).to_le_bytes());
    for s in l {
        out.extend(SOME.to_le_bytes());
        for v in [s.id, s.age, s.kind] {
            out.extend(v.to_le_bytes());
        }
    }
    out
}

fn bonus(r: &mut Reader) -> Option<u32> {
    r.is(1)?;
    r.is(11)?;
    let hp = r.u32()?;
    r.take(40)?;
    Some(hp)
}

struct Unit {
    at: Range<usize>,
    person: u32,
    class: u32,
    class_at: usize,
    stats: usize,
    level: usize,
    items: Vec<Carried>,
    equipped: (Range<usize>, Vec<Learnt>),
    pool: (Range<usize>, Vec<Learnt>),
    class_skill: Range<usize>,
    weapons: usize,
    hp_bonus: u32,
    inner_level: usize,
    gender: u8,
    name: String,
    ring: u32,
}

impl Unit {
    fn skill_points(&self) -> usize {
        self.at.end - 8
    }
}

fn unit(d: &[u8], side: u8, at: Range<usize>) -> Option<Unit> {
    let mut r = Reader::new(d, at.start + 4..at.end);
    r.is(40)?;
    r.is(MARK)?;
    r.take(24 + 8)?;
    let person = r.reference()??;
    let class_at = r.at + 2;
    let class = r.reference()??;
    r.is(0)?;
    let stats = r.at;
    r.take(11)?;
    for _ in 0..2 {
        r.is(0)?;
        r.take(11)?;
    }
    r.take(8)?;
    let level = r.at;
    r.take(3 + 8)?;
    if r.flag()? {
        r.reference()?;
    }
    r.take(4)?;
    r.is(2)?;
    (r.u8()? == 8).then_some(())?;
    let items = (0..8).map(|_| carried(&mut r)).collect::<Option<Vec<_>>>()?;
    r.is(0)?;
    for _ in 0..4 {
        r.reference()?;
    }
    r.take(4)?;
    let equipped = skill_list(&mut r)?;
    skill_list(&mut r)?;
    let pool = skill_list(&mut r)?;
    let from = r.at;
    if r.flag()? {
        r.reference()?;
    }
    let class_skill = from..r.at;
    let weapons = r.at + 4;
    r.take(12)?;
    r.is(6)?;
    for _ in 0..3 {
        bonus(&mut r)?;
    }
    r.is(1)?;
    let hp_bonus = bonus(&mut r)?;
    let inner_level = r.at;
    r.take(1)?;
    if side <= 2 {
        r.is(7)?;
        r.take(4 + 13)?;
        r.text()?;
        r.is(0)?;
        r.take(5 + 2)?;
        for _ in 0..4 {
            r.text()?;
        }
        for _ in 0..16 {
            r.is(0)?;
            r.take(2)?;
        }
    }
    (r.u8()? == 2).then_some(())?;
    let (mut name, mut gender) = (String::new(), 0);
    if r.flag()? {
        name = r.text()?;
        gender = r.u8()?;
        r.take(3)?;
    }
    r.take(2)?;
    (r.u8()? == 4).then_some(())?;
    let n = usize::from(r.u8()?);
    r.take(n * 8 + 2)?;
    let n = usize::from(r.u8()?);
    r.take(n + 2 + 8)?;
    let ring = r.u32()?;
    r.take(4)?;
    if r.flag()? {
        r.reference()?;
    }
    r.take(14)?;
    r.done()?;
    Some(Unit { at, person, class, class_at, stats, level, items, equipped, pool, class_skill, weapons, hp_bonus, inner_level, gender, name, ring })
}

/// Every section by its tag (`UNIT`, `TRAN`…): where its contents are.
fn sections(d: &[u8]) -> Option<HashMap<[u8; 4], Range<usize>>> {
    let end = d.len().checked_sub(8)?;
    if d.get(INDEX..INDEX + 4)? != b"EDNI" || &d[end..end + 4] != b"LVRC" {
        return None;
    }
    let mut r = Reader::new(d, INDEX + 4..FIRST);
    let starts: Vec<usize> = std::iter::from_fn(|| r.u32()).map(|n| n as usize).take_while(|&n| n != 0).collect();
    if starts.first() != Some(&FIRST) || starts.last() != Some(&end) {
        return None;
    }
    let mut out = HashMap::new();
    for w in starts.windows(2) {
        let (a, z) = (w[0], w[1]);
        let mut r = Reader::new(d, a..end);
        let mut tag: [u8; 4] = r.take(4)?.try_into().ok()?;
        if z < a + 8 || r.u32()? as usize != z - a - 4 {
            return None;
        }
        tag.reverse();
        out.insert(tag, a + 8..z);
    }
    Some(out)
}

fn units(d: &[u8], at: Range<usize>) -> Option<Vec<Unit>> {
    let mut r = Reader::new(d, at);
    r.is(0)?;
    r.is(MARK)?;
    r.take(24)?;
    let mut out = vec![];
    loop {
        let side = r.u8()?;
        if side == 255 {
            break;
        }
        for _ in 0..r.u8()? {
            let from = r.at;
            let n = r.u32()? as usize;
            r.take(n.checked_sub(4)?)?;
            let u = unit(d, side, from..r.at);
            // Enemies and guests are read past, whatever they hold.
            if side == 0 || side == 3 {
                out.push(u?);
            }
        }
    }
    r.done()?;
    Some(out)
}

struct Player {
    settings: usize,
    variables: Range<usize>,
    count: usize,
    /// Whole-number variables: the value and where it is.
    numbers: HashMap<String, (u32, usize)>,
    money: usize,
    fragments: usize,
}

fn player(d: &[u8], at: Range<usize>) -> Option<Player> {
    let mut r = Reader::new(d, at);
    r.is(20)?;
    r.take(28)?;
    let settings = r.at;
    r.take(17)?;
    let from = r.at;
    let size = r.u32()? as usize;
    r.is(0)?;
    r.take(28)?;
    let count = r.at;
    let mut numbers = HashMap::new();
    for _ in 0..r.u32()? {
        let key = r.text()?;
        match r.u8()? {
            0 => {
                let at = r.at;
                numbers.insert(key, (r.u32()?, at));
            }
            1 => drop(r.text()?),
            _ => return None,
        }
    }
    let variables = from..r.at;
    (variables.len() == size).then_some(())?;
    let money = r.at;
    r.take(20)?;
    r.text()?;
    Some(Player { settings, variables, count, numbers, money, fragments: r.at })
}

fn pool<'a>(d: &'a [u8], at: Range<usize>, version: u32) -> Option<(Reader<'a>, u32)> {
    let mut r = Reader::new(d, at);
    r.is(version)?;
    r.is(MARK)?;
    r.take(24)?;
    let n = r.u32()?;
    Some((r, n))
}

struct Bond {
    emblem: u32,
    /// The character this Emblem's pact is with.
    pact: u32,
    person: u32,
    /// Level, then two bytes of experience.
    at: usize,
    flags: usize,
}

fn bonds(d: &[u8], at: Range<usize>) -> Option<Vec<Bond>> {
    let (mut r, n) = pool(d, at, 2)?;
    let mut out = vec![];
    for _ in 0..n {
        r.u32()?;
        let emblem = hash(&r.text()?);
        let mut pact = 0;
        if r.flag()? {
            r.is(0)?;
            pact = hash(&r.text()?);
        }
        for _ in 0..r.u16()? {
            let person = hash(&r.text()?);
            r.is(3)?;
            let at = r.at;
            r.take(3)?;
            r.is(2)?;
            let n = r.u32()? as usize;
            r.take(n.checked_mul(4)?)?;
            out.push(Bond { emblem, pact, person, at, flags: r.at });
            r.take(1)?;
        }
    }
    r.done()?;
    Some(out)
}

/// The pairs that can support each other: the hash of the pair and where rank, points and score are.
fn supports(d: &[u8], at: Range<usize>) -> Option<Vec<(u32, usize)>> {
    let (mut r, n) = pool(d, at, 1)?;
    let mut out = vec![];
    for _ in 0..n {
        let pair = hash(&r.text()?);
        r.is(1)?;
        out.push((pair, r.at));
        r.take(3)?;
    }
    r.done()?;
    Some(out)
}

/// Bond rings: instance, ring and where the stock is.
fn rings(d: &[u8], at: Range<usize>) -> Option<Vec<(u32, u32, usize)>> {
    let (mut r, n) = pool(d, at, 3)?;
    let mut out = vec![];
    for _ in 0..n {
        out.push((r.u32()?, r.reference()??, r.at));
        r.take(1)?;
    }
    r.done()?;
    Some(out)
}

fn convoy(d: &[u8], at: Range<usize>) -> Option<Vec<Carried>> {
    let mut r = Reader::new(d, at);
    r.is(1)?;
    r.take(28)?;
    let n = r.u16()?;
    let out = (0..n).map(|_| r.is(1).and_then(|()| carried(&mut r))).collect::<Option<Vec<_>>>()?;
    r.done()?;
    Some(out)
}

struct Save {
    sections: HashMap<[u8; 4], Range<usize>>,
    player: Player,
    units: Vec<Unit>,
    convoy: Vec<Carried>,
}

fn read(d: &[u8]) -> Option<Save> {
    let sections = sections(d)?;
    let at = |tag: &[u8; 4]| sections.get(tag).cloned();
    let (player, units, convoy) = (player(d, at(b"USER")?)?, units(d, at(b"UNIT")?)?, convoy(d, at(b"TRAN")?)?);
    Some(Save { player, units, convoy, sections })
}

fn put32(d: &mut [u8], at: usize, v: u32) {
    d[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Swaps pieces of the file for others, last one first, and moves along the size of the section
/// and unit around each piece and the index of the sections after it.
fn splice(d: &mut Vec<u8>, units: &[Unit], mut pieces: Vec<(Range<usize>, Vec<u8>)>) {
    pieces.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
    for (at, new) in pieces {
        let grown = new.len().wrapping_sub(at.len()) as u32;
        let start = at.start;
        d.splice(at, new);
        let mut section = 0;
        for i in 0..32 {
            let slot = INDEX + 4 + i * 4;
            let v = u32_at(d, slot);
            if v as usize > start {
                put32(d, slot, v.wrapping_add(grown));
            } else if v != 0 {
                section = v as usize;
            }
        }
        for size in [section + 4].into_iter().chain(units.iter().find(|u| u.at.contains(&start)).map(|u| u.at.start)) {
            let v = u32_at(d, size).wrapping_add(grown);
            put32(d, size, v);
        }
    }
}

fn reseal(d: &mut Vec<u8>) {
    let crc = crate::fmt::borderlands::crc32(&d[..HEADER_CRC]);
    put32(d, HEADER_CRC, crc);
    let end = d.len() - 4;
    let crc = crate::fmt::borderlands::crc32(&d[..end]);
    put32(d, end, crc);
}

/// The classes a character can take: the ones open to all, and the character's own.
fn classes_for(u: &Unit) -> Vec<(u32, &'static Class)> {
    let t = tables();
    let Some(p) = t.persons.get(&u.person) else { return vec![] };
    let own = [p.birth, t.classes.get(&p.birth).map_or(0, |c| c.promoted)];
    let female = u.gender == 2;
    let mut v: Vec<_> = t
        .classes
        .iter()
        .filter(|(h, c)| c.flags & 1 != 0 && (c.flags & 2 != 0 || own.contains(h)) && (c.flags & 4 == 0 || female))
        .map(|(&h, c)| (h, c))
        .collect();
    v.sort_by_key(|(_, c)| c.name);
    v
}

/// The weapons a class starts with: the ones it always has and the first of those to choose from.
fn first_weapons(c: &Class) -> u32 {
    let (mut mask, mut left) = (0, None);
    for (i, &w) in c.weapons.iter().enumerate() {
        match w {
            1 => mask |= 1 << i,
            2 | 3 => {
                let left = left.get_or_insert(w - 1);
                if *left > 0 {
                    mask |= 1 << i;
                    *left -= 1;
                }
            }
            _ => {}
        }
    }
    mask
}

/// A new class starts at level 1 (or 21 for a class of forty levels taken by a promoted unit),
/// keeps the levels gained so far, takes the class's weapons and gives up the old class's skill.
fn change_class(d: &mut [u8], u: &Unit, new: u32, difficulty: u8) -> Result<(), String> {
    let t = tables();
    let c = t.classes.get(&new).ok_or("not a class of the game")?;
    let old = t.classes.get(&u.class);
    let level = d[u.level];
    let start = if c.max >= 40 && old.is_some_and(|o| o.advanced || (o.max >= 40 && level >= 21)) { 21 } else { 1 };
    let cap = [30, 40, 50][usize::from(difficulty.min(2))];
    let gained = i32::from(d[u.inner_level] as i8) + i32::from(level) - 1;
    let inner = (gained.clamp(0, cap) - start + 1).max(0);
    let limit = t.persons.get(&u.person).map_or(255, |p| (c.limits[0] + p.limits[0]).clamp(1, 255));
    let hp = (c.base[0] + i64::from(d[u.stats] as i8)).clamp(1, limit) + i64::from(u.hp_bonus);
    put32(d, u.class_at, new);
    d[u.level] = start as u8;
    d[u.level + 1] = 0;
    d[u.level + 2] = i64::from(d[u.level + 2]).min(hp).clamp(1, 255) as u8;
    d[u.inner_level] = inner as u8;
    let weapons = first_weapons(c);
    let known = u32_at(d, u.weapons) | weapons;
    put32(d, u.weapons, known);
    put32(d, u.weapons + 4, weapons);
    Ok(())
}

/// The record of `name` in a slot, with the uses and forge level asked for, keeping what the old
/// item's record had where it still fits.
fn item_record(d: &[u8], old: &Carried, name: &str, uses: Option<u32>, forge: Option<u32>) -> Result<Vec<u8>, String> {
    let mut out = 5u32.to_le_bytes().to_vec();
    if name == EMPTY {
        out.push(0);
        return Ok(out);
    }
    let id = item_named(name).ok_or("pick an item from the list")?;
    let item = &tables().items[&id];
    out.push(1);
    out.extend(SOME.to_le_bytes());
    out.extend(id.to_le_bytes());
    let (kept, flags, engraving) = match old.item {
        Some((_, at)) => (d[at + 1], u32_at(d, at + 2), if item.engrave { d[at + 6..old.at.end].to_vec() } else { NONE.to_le_bytes().to_vec() }),
        None => (0, 0, NONE.to_le_bytes().to_vec()),
    };
    let uses = uses.filter(|_| item.uses != 255).map_or(item.uses, |n| n.clamp(1, item.uses.into()) as u8);
    let forge = forge.map_or(kept, |n| n.min(255) as u8).min(item.forge);
    out.extend([uses, forge]);
    out.extend(flags.to_le_bytes());
    out.extend(engraving);
    Ok(out)
}

/// Puts the skill `name` in place `slot`; it's learnt too if it's new to the character, in place
/// of a weaker version of itself.
fn equip(pool: &mut Vec<Learnt>, slots: &mut [Option<Learnt>], slot: usize, name: &str) -> Result<(), String> {
    if name == NO_SKILL {
        slots[slot] = None;
        return Ok(());
    }
    let t = tables();
    let id = skill_named(name).ok_or("pick a skill from the list")?;
    let new = &t.skills[&id];
    let same = |s: &Learnt| s.id == id || t.skills.get(&s.id).is_some_and(|o| new.family != 0 && o.family == new.family);
    if pool.iter().any(|s| same(s) && t.skills[&s.id].tier > new.tier) {
        return Err(crate::i18n::trf("{0}: this character already knows a stronger version", &[&name]));
    }
    let learnt = Learnt { id, age: 0, kind: INHERITED };
    if !pool.iter().any(|s| s.id == id) {
        pool.retain(|s| !same(s));
        pool.push(learnt.clone());
    }
    for s in slots.iter_mut().filter(|s| s.as_ref().is_some_and(same)) {
        *s = None;
    }
    slots[slot] = Some(learnt);
    Ok(())
}

/// Changes that move other things along. A tag is a letter and numbers: `c` a unit's class, `l`
/// its level, `e` its experience, `v` a stat, `i` an item it carries, `s` a skill it has equipped,
/// `t` a convoy slot, `u` and `f` before one of those the uses and forge level of the item there,
/// `q` a count the save has no variable for yet, `r` a support rank and `b` a bond level.
fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let save = read(d).ok_or("the save can't be read back")?;
    let part = |t: &str, i: usize| -> usize { t[1..].split(':').nth(i).and_then(|n| n.parse().ok()).unwrap_or(usize::MAX) };
    let of = |c: u8| chosen.iter().filter(move |(t, _)| t.as_bytes().first() == Some(&c));
    let unit = |t: &str| save.units.get(part(t, 0)).ok_or("there is no such unit");
    let whole = |v: &str| v.parse::<u32>().map_err(|_| "this must be a whole number");
    let mut pieces: Vec<(Range<usize>, Vec<u8>)> = vec![];
    for (tag, name) in of(b'c') {
        let u = unit(tag)?;
        let (new, _) = classes_for(u).into_iter().find(|(_, c)| c.name == name).ok_or("pick a class from the list")?;
        let difficulty = d[save.player.settings + 6];
        change_class(d, u, new, difficulty)?;
        pieces.push((u.class_skill.clone(), vec![0]));
    }
    // Levels, experience and stats are what was asked for, in the class just taken.
    for (tag, level) in of(b'l') {
        let (u, level) = (unit(tag)?, whole(level)?);
        let most = tables().classes.get(&u32_at(d, u.class_at)).map_or(255, |c| c.max as u32).max(u32::from(d[u.level]));
        if level > most {
            return Err(crate::i18n::trf("Level {0} is too high for this class, which ends at level {1}", &[&level, &most]));
        }
        d[u.level] = level as u8;
    }
    for (tag, n) in of(b'e') {
        d[unit(tag)?.level + 1] = whole(n)?.min(99) as u8;
    }
    for (tag, n) in of(b'v') {
        let (u, i) = (unit(tag)?, part(tag, 1).min(STATS.len() - 1));
        let (c, p) = (tables().classes.get(&u32_at(d, u.class_at)).ok_or("not a class of the game")?, &tables().persons[&u.person]);
        d[u.stats + i] = (i64::from(whole(n)?).min(stat_limit(c, p, i, 0)) - c.base[i]).max(0) as u8;
    }
    let slot = |t: &str| -> Result<&Carried, String> {
        let found = if t.starts_with('i') { unit(t)?.items.get(part(t, 1)) } else { save.convoy.get(part(t, 0)) };
        found.ok_or_else(|| "there is no such slot".into())
    };
    let asked = |c: char, t: &str| of(c as u8).find(|(x, _)| x[1..] == *t).map(|(_, n)| whole(n)).transpose();
    for (tag, name) in of(b'i').chain(of(b't')) {
        let old = slot(tag)?;
        pieces.push((old.at.clone(), item_record(d, old, name, asked('u', tag)?, asked('f', tag)?)?));
    }
    for (tag, n) in of(b'u').chain(of(b'f')) {
        let (_, at) = slot(&tag[1..])?.item.ok_or("the slot is empty")?;
        d[at + usize::from(tag.starts_with('f'))] = whole(n)?.min(255) as u8;
    }
    let mut lists: HashMap<usize, (Vec<Learnt>, Vec<Option<Learnt>>)> = HashMap::new();
    for (tag, name) in of(b's') {
        let u = unit(tag)?;
        let (pool, slots) = lists.entry(part(tag, 0)).or_insert_with(|| {
            let mut slots: Vec<_> = u.equipped.1.iter().cloned().map(Some).collect();
            slots.resize(slots.len().max(2), None);
            (u.pool.1.clone(), slots)
        });
        equip(pool, slots, part(tag, 1).min(1), name)?;
    }
    for (i, (pool, slots)) in lists {
        let u = &save.units[i];
        pieces.push((u.pool.0.clone(), write_skills(&pool)));
        pieces.push((u.equipped.0.clone(), write_skills(&slots.into_iter().flatten().collect::<Vec<_>>())));
    }
    let mut added = vec![];
    let mut new = 0;
    for (tag, n) in of(b'q') {
        let (id, ..) = tables().counted.get(part(tag, 0)).ok_or("there is no such item")?;
        let key: Vec<u8> = variable(id).encode_utf16().flat_map(u16::to_le_bytes).collect();
        added.extend((key.len() as u32).to_le_bytes());
        added.extend(key);
        added.push(0);
        added.extend(whole(n)?.to_le_bytes());
        new += 1;
    }
    if new > 0 {
        let p = &save.player;
        let (size, count) = (p.variables.len() + added.len(), u32_at(d, p.count) + new);
        put32(d, p.variables.start, size as u32);
        put32(d, p.count, count);
        pieces.push((p.variables.end..p.variables.end, added));
    }
    for (tag, level) in of(b'b') {
        set_bond(d, part(tag, 0), part(tag, 1), whole(level)?);
    }
    for (tag, name) in of(b'r') {
        let rank = RANKS.iter().position(|r| r == name).ok_or("pick a rank from the list")?;
        let at = part(tag, 0);
        d[at] = rank as u8;
        d[at + 1] = if rank == 0 { 0 } else { part(tag, rank) as u8 };
        // Alear's supports and bonds are the same thing kept twice.
        if part(tag, 4) != usize::MAX {
            set_bond(d, part(tag, 4), part(tag, 5), [1, 5, 10, 20][rank]);
        }
    }
    splice(d, &save.units, pieces);
    Ok(())
}

/// The name of the variable that counts an item.
fn variable(id: &str) -> String {
    format!("G_所持_{id}")
}

/// Bond experience goes up by eleven a level, ten for a tenth level.
fn bond_experience(level: u32) -> u16 {
    let n = level.clamp(1, 20) - 1;
    (n * 11 - u32::from(n >= 10)) as u16
}

fn set_bond(d: &mut [u8], at: usize, flags: usize, level: u32) {
    d[at] = level as u8;
    d[at + 1..at + 3].copy_from_slice(&bond_experience(level).to_le_bytes());
    // The conversations of levels 5, 10 and 20 become available.
    let talks = u8::from(level >= 5) << 1 | u8::from(level >= 10) << 2 | u8::from(level >= 20) << 3;
    d[flags] = d[flags] & !14 | talks;
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > FIRST + 8
        && u32_at(d, 0) == 9
        && d[INDEX..INDEX + 4] == *b"EDNI"
        && crate::fmt::borderlands::crc32(&d[..HEADER_CRC]) == u32_at(d, HEADER_CRC)
        && crate::fmt::borderlands::crc32(&d[..d.len() - 4]) == u32_at(d, d.len() - 4)
}

/// The most a stat can be in a class, for a character that already has `own` of it.
fn stat_limit(c: &Class, p: &Person, i: usize, own: i64) -> i64 {
    (c.limits[i] + p.limits[i]).clamp(0, 255).min(c.base[i] + 127).max(own + c.base[i])
}

fn item_row(b: &mut Builder, d: &[u8], row: &[&str; 2], c: &Carried, choices: &Choices, tag: String) {
    let t = tables();
    let path = |k| [row[0], row[1], k];
    match c.item {
        None => b.option_from(&path("Item"), choices, EMPTY, tag),
        Some((id, at)) => {
            let Some(i) = t.items.get(&id) else {
                b.info(&path("Item"), format!("{id:08X}"));
                return;
            };
            if item_named(i.name) == Some(id) {
                b.option_from(&path("Item"), choices, i.name, tag.clone());
            } else {
                b.info(&path("Item"), i.name);
            }
            if i.uses != 255 {
                b.count(&path("Uses"), d[at].into(), 1, i64::from(i.uses.max(d[at])), format!("u{tag}"));
            }
            if i.forge > 0 {
                b.count(&path("Forge level"), d[at + 1].into(), 0, i64::from(i.forge.max(d[at + 1])), format!("f{tag}"));
            }
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Fire Emblem Engage save".into());
    }
    let save = read(d).ok_or("not a layout of the game that is known")?;
    let t = tables();
    let p = &save.player;
    let person = |h: u32| t.persons.get(&h).map_or_else(|| format!("{h:08X}"), |p| p.name.to_string());
    let mut b = Builder::new(d);
    b.ranged(&["Army", "Money"], p.money, Kind::I32, 0, 9_999_999);
    b.ranged(&["Army", "Bond fragments"], p.fragments, Kind::I32, 0, 9_999_999);
    b.named(&["Army", "Difficulty"], p.settings + 6, Kind::U8, &["Normal", "Hard", "Maddening"]);
    b.mirror(&["Army", "Difficulty"], 0x17);
    b.named(&["Army", "Mode"], p.settings + 5, Kind::U8, &["Casual", "Classic"]);
    b.mirror(&["Army", "Mode"], 0x19);
    if let Some(time) = save.sections.get(b"TIME").filter(|r| r.len() == 40) {
        b.ranged(&["Army", "Play time (seconds)"], PLAY_TIME, Kind::F32Int, 0, 3_599_999);
        b.mirror(&["Army", "Play time (seconds)"], time.start + 32);
    }
    let items = menu(EMPTY, t.items.values().filter(|i| i.offered).map(|i| i.name));
    let skills = menu(NO_SKILL, t.skills.values().filter(|s| s.offered).map(|s| s.name));
    for (n, u) in save.units.iter().enumerate() {
        let row = format!("{:02}", n + 1);
        let name = if u.name.is_empty() { person(u.person) } else { u.name.clone() };
        let class = t.classes.get(&u.class);
        b.info(&["Units", &row, "Name"], name.as_str());
        let open = classes_for(u);
        match class {
            Some(c) if open.iter().any(|(h, _)| *h == u.class) => {
                let names: Vec<String> = open.iter().map(|(_, c)| c.name.to_string()).collect();
                let now = names.iter().position(|n| n == c.name).unwrap_or(0);
                b.option_at(&["Units", &row, "Class"], names, now, format!("c{n}"));
            }
            _ => b.info(&["Units", &row, "Class"], class.map_or_else(|| format!("{:08X}", u.class), |c| c.name.to_string())),
        }
        let level = i64::from(d[u.level]);
        b.count(&["Units", &row, "Level"], level, 1, class.map_or(20, |c| i64::from(c.max)).max(level), format!("l{n}"));
        b.count(&["Units", &row, "Experience"], d[u.level + 1].into(), 0, 99, format!("e{n}"));
        b.ranged(&["Units", &row, "Skill points"], u.skill_points(), Kind::I16, 0, 9999);
        for s in 0..2 {
            let now = u.equipped.1.get(s).and_then(|l| t.skills.get(&l.id)).map_or(NO_SKILL, |s| s.name);
            let key = format!("Inherited skill {}", s + 1);
            if now == NO_SKILL && s < u.equipped.1.len() || now != NO_SKILL && skill_named(now).is_none() {
                b.info(&["Units", &row, &key], now);
            } else {
                b.option_from(&["Units", &row, &key], &skills, now, format!("s{n}:{s}"));
            }
        }
        b.info(&["Stats", &row, "Name"], name.as_str());
        for (i, stat) in STATS.iter().enumerate() {
            let own = i64::from(d[u.stats + i] as i8);
            match (class, t.persons.get(&u.person)) {
                // The class adds its own share, and class and character set the most there can be.
                (Some(c), Some(p)) if own >= 0 => {
                    b.count(&["Stats", &row, stat], own + c.base[i], c.base[i], stat_limit(c, p, i, own), format!("v{n}:{i}"));
                }
                _ => b.info(&["Stats", &row, stat], own),
            }
        }
        for (i, c) in u.items.iter().enumerate() {
            // The engaged Emblem's own weapons hold a slot each and come and go by themselves.
            if c.item.is_some_and(|(h, _)| t.items.get(&h).is_some_and(|i| i.name == "Engage slot")) {
                continue;
            }
            let slot = format!("{row}-{}", i + 1);
            b.info(&["Equipment", &slot, "Unit"], name.as_str());
            item_row(&mut b, d, &["Equipment", &slot], c, &items, format!("i{n}:{i}"));
        }
    }
    for (i, (id, name, most)) in t.counted.iter().enumerate() {
        let group = if INGOTS.contains(name) { "Ingots" } else { "Items" };
        match p.numbers.get(&variable(id)) {
            Some(&(n, at)) => drop(b.ranged(&[group, name], at, Kind::U32, 0, i64::from(n.max(*most)))),
            None => b.count(&[group, name], 0, 0, i64::from(*most), format!("q{i}")),
        }
    }
    let mut free = 0;
    for (i, c) in save.convoy.iter().enumerate() {
        free += usize::from(c.item.is_none());
        if c.item.is_some() || free <= 20 {
            item_row(&mut b, d, &["Convoy", &format!("Slot {:03}", i + 1)], c, &items, format!("t{i}"));
        }
    }
    let alear = (hash("PID_リュール"), hash("GID_リュール"));
    let bonds = save.sections.get(b"GDBD").and_then(|r| bonds(d, r.clone())).unwrap_or_default();
    let mut pair_bond: HashMap<u32, &Bond> = HashMap::new();
    let mut unlocked = HashSet::new();
    for (key, (n, _)) in &p.numbers {
        if *n != 0 {
            unlocked.insert(hash(key));
        }
    }
    for (i, bond) in bonds.iter().enumerate() {
        if bond.emblem == alear.1 {
            pair_bond.insert(bond.person, bond);
            continue;
        }
        let Some(&(emblem, lift)) = t.emblems.get(&bond.emblem) else { continue };
        let level = i64::from(d[bond.at]);
        let row = format!("{:03}", i + 1);
        b.info(&["Emblem bonds", &row, "Emblem"], emblem);
        b.info(&["Emblem bonds", &row, "Unit"], person(bond.person));
        // Past level 10 only once the Emblem's own chapter is won.
        let most = if lift == 0 || unlocked.contains(&lift) { 20 } else { 10 };
        if level == 0 || level > 20 || bond.pact == bond.person {
            b.info(&["Emblem bonds", &row, "Level"], level);
        } else {
            b.count(&["Emblem bonds", &row, "Level"], level, 1, level.max(most), format!("b{}:{}", bond.at, bond.flags));
        }
    }
    let pairs = save.sections.get(b"UREL").and_then(|r| supports(d, r.clone())).unwrap_or_default();
    for (i, (pair, at)) in pairs.iter().enumerate() {
        let Some(&(one, two, points)) = t.pairs.get(pair) else { continue };
        let row = format!("{:03}", i + 1);
        b.info(&["Supports", &row, "Unit"], person(one));
        b.info(&["Supports", &row, "With"], person(two));
        let rank = usize::from(d[*at]);
        if rank >= RANKS.len() {
            b.info(&["Supports", &row, "Rank"], "Pact");
            continue;
        }
        let other = if one == alear.0 { two } else { one };
        let twin = if [one, two].contains(&alear.0) { pair_bond.get(&other) } else { None };
        let twin = twin.map(|b| format!(":{}:{}", b.at, b.flags)).unwrap_or_default();
        let [c, k, a] = points;
        b.option_at(&["Supports", &row, "Rank"], RANKS.map(String::from).to_vec(), rank, format!("r{at}:{c}:{k}:{a}{twin}"));
    }
    let worn: HashSet<u32> = save.units.iter().map(|u| u.ring).collect();
    let pool = save.sections.get(b"RING").and_then(|r| rings(d, r.clone())).unwrap_or_default();
    for (i, &(instance, ring, at)) in pool.iter().enumerate() {
        let Some(name) = t.rings.get(&ring).filter(|_| !worn.contains(&instance)) else { continue };
        let row = format!("{:03}", i + 1);
        b.info(&["Bond rings", &row, "Ring"], *name);
        // The copies being worn count towards the 99 too.
        let others: i64 = pool.iter().filter(|o| o.1 == ring && o.0 != instance).map(|o| i64::from(d[o.2])).sum();
        b.ranged(&["Bond rings", &row, "Copies"], at, Kind::U8, 1, (99 - others).max(d[at].into()));
    }
    Ok(b.finish_with(KIND, Checksum::Custom(reseal), Some(apply)).with_note(tx("Close the game or emulator first. A new class starts at its first level, as in the game, unless you set the level too. Names show in English.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn tables_read_and_hash() {
        let t = tables();
        assert_eq!(hash("PID_リュール"), 276_380_359);
        assert_eq!(t.persons[&276_380_359].name, "Alear");
        assert_eq!(hash("IID_鉄の剣"), item_named("Iron Sword").unwrap());
        assert!(t.classes.values().all(|c| c.weapons.len() == 10 && c.base.len() == 11 && c.limits.len() == 11));
        assert!(t.persons.values().all(|p| p.limits.len() == 11 && t.classes.contains_key(&p.birth)));
        assert_eq!([1, 2, 10, 11, 20].map(bond_experience), [0, 11, 99, 109, 208]);
        assert_eq!(t.counted.iter().filter(|c| INGOTS.contains(&c.1)).count(), 3);
        assert!(!looks(&[9; 600]));
    }

    #[test]
    fn skills_replace_weaker_ones() {
        let learnt = |n: &str| Learnt { id: skill_named(n).unwrap(), age: 0, kind: INHERITED };
        let (mut pool, mut on) = (vec![learnt("HP +5")], vec![Some(learnt("HP +5")), None]);
        equip(&mut pool, &mut on, 1, "HP +7").unwrap();
        assert!(pool == [learnt("HP +7")] && on == [None, Some(learnt("HP +7"))]);
        assert!(equip(&mut pool, &mut on, 0, "HP +5").is_err());
        equip(&mut pool, &mut on, 0, "Lineage").unwrap();
        equip(&mut pool, &mut on, 1, NO_SKILL).unwrap();
        assert!(pool == [learnt("HP +7"), learnt("Lineage")] && on == [Some(learnt("Lineage")), None]);
    }

    /// Real saves in the folder `ENGAGE_SAVES`: they read, stay the same, and every kind of
    /// edit reads back, one at a time and all at once.
    #[test]
    #[ignore]
    fn real_saves() {
        let mut seen = 0;
        for e in std::fs::read_dir(std::env::var("ENGAGE_SAVES").expect("ENGAGE_SAVES")).unwrap().flatten() {
            let d = std::fs::read(e.path()).unwrap();
            if !looks(&d) {
                println!("{:?} is something else", e.path());
                continue;
            }
            seen += 1;
            let doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let mut all = parse(&d).unwrap();
            let mut want = vec![];
            for (p, _) in doc.editable.iter() {
                let now = doc.view.pointer(&p).unwrap();
                let part = p.rsplit('/').next().unwrap();
                let first = p.contains("/01/") || p.contains("/01-") || p.contains("/001/") || p.contains("/Slot 00");
                let new: Value = match (part, now) {
                    ("Class", _) if p.contains("/02/") => "Sage".into(),
                    ("Class", _) => continue,
                    ("Level", _) if p.starts_with("/Units") => 7.into(),
                    ("Item", _) if first => "Steel Sword".into(),
                    ("Item", _) if now == "Vulnerary" => EMPTY.into(),
                    ("Item", _) => continue,
                    ("Inherited skill 1", _) => "Lineage".into(),
                    ("Inherited skill 2", _) => "Speed +2".into(),
                    ("Rank", _) => "B".into(),
                    ("Difficulty", _) => "Hard".into(),
                    ("Mode", _) => "Casual".into(),
                    (_, Value::Number(n)) => match n.as_i64().unwrap() {
                        _ if p.contains("/Equipment/") || p.contains("/Convoy/") => continue,
                        n => [n + 1, n - 1].into_iter().map(Value::from).find(|v| all.set(&p, v.clone()).is_ok()).unwrap(),
                    },
                    _ => continue,
                };
                all.set(&p, new.clone()).unwrap_or_else(|e| panic!("{p}: {e}"));
                want.push((p.to_string(), new));
            }
            let out = all.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            for (p, v) in &want {
                let got = again.view.pointer(p);
                // The new class of the second unit can end a stat a little lower.
                let lower = p.starts_with("/Stats/02/") && got.is_some_and(|g| g.as_i64() < v.as_i64());
                if got == Some(v) || lower || got.is_none() && v == EMPTY {
                    continue;
                }
                panic!("{p}: {v} came back as {got:?}");
            }
            assert!(all.reshaped() && all.agrees_with(&again));
            // A class change alone moves the stats with it.
            let mut one = parse(&d).unwrap();
            one.set("/Units/02/Class", "Sage".into()).unwrap();
            let back = parse(&one.to_bytes().unwrap()).unwrap();
            assert!(back.view.pointer("/Stats/02/Magic") != doc.view.pointer("/Stats/02/Magic"));
            assert!(one.reshaped() && one.agrees_with(&back));
            let s = read(&out).unwrap();
            assert_eq!(out.len(), sections(&out).unwrap().values().map(|r| r.len() + 8).sum::<usize>() + FIRST + 8);
            println!("{:?}: {} units, {} changes, {} to {} bytes", e.path(), s.units.len(), want.len(), d.len(), out.len());
            let Value::Object(top) = &*doc.view else { panic!() };
            for (k, v) in top {
                println!("  {k}: {}", v.to_string().chars().take(500).collect::<String>());
            }
        }
        assert!(seen > 0);
    }
}
