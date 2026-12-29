//! Batman: Arkham Knight, `BAK1Save<n>x<m>.sgd`: the Riddler's collectibles.
//!
//! The file has a fixed size: a head with the length of each section, the sections, zeros. What
//! was picked up is kept many times over (a list of flags, the world's keys and values, counts
//! for each area, a state for each piece of a puzzle, the "120/243" on screen) and the game reads
//! the copies, so a pickup is written to all of them. The layout and the names follow
//! batman-arkham-knight-save-editor (GPL-3.0).

use super::bytes::size_at;
use crate::i18n::{tr, tx};
use crate::tree::{Backend, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

pub const KIND: &str = "Batman: Arkham Knight save";
/// Steam's size; the GOG and Epic versions put four bytes in front.
const SIZE: usize = 2_428_928;
/// Where the head keeps the sections' lengths. The first section follows the last length.
const LENGTHS: [usize; 11] = [0x0C, 0x10, 0x18, 0x1C, 0x20, 0x24, 0x28, 0x2C, 0x30, 0x34, 0x38];
/// Where the time played is in the first section.
const PLAYED: usize = 45;
const PICKED: &str = "PickedUp_";
const ALL_TROPHIES: &str = "All_Trophies_Collected";
/// The areas in the order of the counts.
const AREAS: [&str; 6] = ["CityX", "CityY", "CityZ", "Film", "Stagg", "HideOut"];
const CHALLENGES: usize = 243;
/// Five broken things of one area make one challenge.
const BREAKABLES: usize = 5;
/// The states the game settles on: a solved piece of a puzzle (4 counts too) and a riddle.
const SOLVED: u8 = 5;
const SOLVED_FROM: u8 = 4;
const RIDDLE: u32 = 2;
const RIDDLES: usize = 63;

struct Item {
    flag: &'static str,
    area: &'static str,
    name: &'static str,
}

struct Names {
    items: Vec<Item>,
    /// A puzzle's area and its pieces.
    puzzles: HashMap<u8, (&'static str, Vec<&'static str>)>,
}

static NAMES: LazyLock<Names> = LazyLock::new(|| {
    let mut n = Names { items: vec![], puzzles: HashMap::new() };
    for line in crate::packed_text!("fmt/data/arkham_knight.tsv").lines() {
        let f: Vec<&'static str> = line.split('\t').collect();
        match f[..] {
            ["I", flag, area, name] => n.items.push(Item { flag, area, name }),
            ["P", id, area, ..] => {
                n.puzzles.insert(id.parse().unwrap(), (area, f[3..].to_vec()));
            }
            _ => {}
        }
    }
    n
});

fn area(flag: &str) -> &str {
    flag.split('_').next().unwrap_or_default()
}

fn sort(flag: &str) -> &str {
    flag.split('_').nth(1).unwrap_or_default()
}

fn breakable(flag: &str) -> bool {
    !matches!(sort(flag), "Pickup" | "Riddler" | "Bomb")
}

/// How many challenges the game counts for these pickups.
fn challenges(have: &HashSet<&str>) -> usize {
    let mut broken = HashMap::new();
    let mut n = 0;
    for f in have {
        if breakable(f) {
            *broken.entry(area(f)).or_insert(0) += 1;
        } else {
            n += 1;
        }
    }
    n + broken.values().map(|b| b / BREAKABLES).sum::<usize>()
}

/// A text with its length, which counts the zero at its end, and where it stops.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let n = size_at(d, at)?;
    if n == 0 {
        return Some(("", at + 4));
    }
    if n > 512 {
        return None;
    }
    let b = d.get(at + 4..at + 4 + n)?;
    (b[n - 1] == 0).then_some(())?;
    Some((std::str::from_utf8(&b[..n - 1]).ok()?, at + 4 + n))
}

fn encoded(s: &str) -> Vec<u8> {
    let mut b = (s.len() as u32 + 1).to_le_bytes().to_vec();
    b.extend(s.as_bytes());
    b.push(0);
    b
}

/// `n` texts from `at`, and where they stop.
fn texts(d: &[u8], at: usize, n: usize) -> Option<(Vec<&str>, usize)> {
    let mut at = at;
    let mut out = vec![];
    for _ in 0..n {
        let (s, next) = text(d, at)?;
        out.push(s);
        at = next;
    }
    Some((out, at))
}

/// The world's list of keys, then as many values.
struct Store {
    count: usize,
    keys: Range<usize>,
    values: Range<usize>,
}

/// Where everything about the collectibles is.
struct Places<'a> {
    flags: Vec<&'a str>,
    /// The flags' count, and the end of the list.
    flags_at: usize,
    flags_end: usize,
    stores: Vec<Store>,
    /// The "120/243" text.
    shown: usize,
    /// The start of the counts by area.
    counts: usize,
    /// More counts by area: the area (from 0) and where its count is.
    areas: Vec<(usize, usize)>,
    puzzles: Vec<(usize, u8, usize)>,
    riddles: usize,
}

/// The places of the lengths, by the save's version: the game as released (4) had room for two
/// fewer add-on sections than it has now (6).
fn lengths(d: &[u8]) -> Option<&'static [usize]> {
    match size_at(d, 0)? {
        4 => Some(&LENGTHS[..9]),
        6 => Some(&LENGTHS),
        _ => None,
    }
}

fn sections(d: &[u8]) -> Option<Vec<Range<usize>>> {
    let lengths = lengths(d)?;
    let mut at = lengths.last()? + 4;
    let mut out = vec![];
    for &l in lengths {
        let end = at.checked_add(size_at(d, l)?)?;
        out.push(at..end);
        at = end;
    }
    (at <= d.len()).then_some(out)
}

fn store(d: &[u8], s: &Range<usize>) -> Option<Store> {
    (s.start..s.end.min(s.start + 8192)).find_map(|at| {
        let n = size_at(d, at)?;
        if !(1..=200_000).contains(&n) {
            return None;
        }
        let (keys, end) = texts(d, at + 4, n)?;
        let values = end + 4..end + 4 + 4 * n;
        (size_at(d, end)? == n && values.end <= s.end && keys.iter().any(|k| k.starts_with(PICKED))).then_some(Store { count: at, keys: at + 4..end, values })
    })
}

/// None when a part is missing: a save the game made before the first pickup, or one from a
/// version whose copies can't all be found.
fn places(d: &[u8]) -> Option<Places<'_>> {
    let s = sections(d)?;
    let flags_at = s[1].start + 8;
    if !matches!(d.get(s[1].start..flags_at)?, [0x1B | 0x1C, 0, 0, 0, 0, 0, 0, 0]) {
        return None;
    }
    let (flags, flags_end) = texts(d, flags_at + 4, size_at(d, flags_at)?)?;
    let shown = (s[0].start..s[0].end.saturating_sub(32)).find_map(|at| {
        if size_at(d, at)? != 4 {
            return None;
        }
        let all = texts(d, at + 4, 4)?.0;
        let count = |t: &&str| t.split_once('/').is_some_and(|(a, b)| a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok());
        all.iter().all(count).then_some(text(d, at + 4)?.1)
    })?;
    let counts = (flags_end..s[1].end.saturating_sub(380)).find(|&at| [9, 9, 9, 10].iter().enumerate().all(|(i, n)| size_at(d, at + 40 * i) == Some(*n)))?;
    let between = &d[..counts];
    let mut areas = vec![];
    let mut puzzles = vec![];
    let mut riddles = vec![];
    for at in flags_end..counts.saturating_sub(8) {
        let b = &between[at..];
        if (1..=6).contains(&b[0]) && b[1] == 0 && matches!(b[2], 8 | 9) && b[3..7] == [0; 4] && b.get(8) == Some(&0) {
            areas.push((usize::from(b[0]) - 1, at + 7));
        }
        if b[0] == 0 && b[2] == 0 && (1..=6).contains(&b[3]) {
            let n = size_at(d, at + 4)?;
            if matches!(n, 9 | 18) && b.get(8..8 + n).is_some_and(|v| v.iter().all(|x| *x <= SOLVED)) {
                puzzles.push((at + 8, b[1], n));
            }
        }
        if b[..4] == (RIDDLES as u32).to_le_bytes() && b.len() >= 4 + 4 * RIDDLES && (0..RIDDLES).all(|i| size_at(b, 4 + 4 * i).unwrap() <= RIDDLE as usize) {
            riddles.push(at + 4);
        }
    }
    let once = |mut v: Vec<usize>| {
        v.sort_unstable();
        !v.is_empty() && v.windows(2).all(|w| w[0] != w[1])
    };
    let known = puzzles.iter().all(|(_, id, n)| NAMES.puzzles.get(id).is_some_and(|p| p.1.len() == *n));
    if !known || !once(areas.iter().map(|a| a.0).collect()) || !once(puzzles.iter().map(|p| p.1.into()).collect()) || riddles.len() != 1 || size_at(d, areas[0].1 - 12) != Some(areas.len()) {
        return None;
    }
    let stores: Vec<Store> = s[2..].iter().filter_map(|s| store(d, s)).collect();
    (!stores.is_empty()).then_some(Places { flags, flags_at, flags_end, stores, shown, counts, areas, puzzles, riddles: riddles[0] })
}

/// Does a puzzle's piece count as solved with these pickups?
fn solved(have: &HashSet<&str>, puzzle: &str, piece: &str) -> bool {
    match piece.parse::<usize>() {
        Ok(n) => have.iter().filter(|f| area(f) == puzzle && breakable(f)).count() >= n,
        Err(_) => have.contains(piece),
    }
}

/// Writes the pickups ticked in `ticks` (one byte for each of `NAMES.items`) everywhere.
fn put(outer: &[u8], ticks: &[u8]) -> Option<Vec<u8>> {
    let front = outer.len() - SIZE;
    let d = &outer[front..];
    let new = picked_up(d, &places(d)?, ticks)?;
    Some([&outer[..front], &new].concat())
}

fn picked_up(d: &[u8], p: &Places, ticks: &[u8]) -> Option<Vec<u8>> {
    let mut have: HashSet<&str> = p.flags.iter().filter_map(|f| f.strip_prefix(PICKED)).collect();
    let add: Vec<&str> = NAMES.items.iter().zip(ticks).filter(|(i, t)| **t == 1 && !have.contains(i.flag)).map(|(i, _)| i.flag).collect();
    if add.is_empty() {
        return Some(d.to_vec());
    }
    have.extend(&add);
    let mut names: Vec<String> = add.iter().map(|f| format!("{PICKED}{f}")).collect();
    if NAMES.items.iter().all(|i| have.contains(i.flag)) && !p.flags.contains(&ALL_TROPHIES) {
        names.push(ALL_TROPHIES.into());
    }
    let new: Vec<u8> = names.iter().flat_map(|n| encoded(n)).collect();
    let trophies: Vec<u32> = AREAS.iter().map(|a| have.iter().filter(|f| area(f) == *a && sort(f) == "Pickup").count() as u32).collect();
    // What is written over what: the place, how much goes, what comes.
    let mut edits: Vec<(Range<usize>, Vec<u8>)> = vec![];
    let mut set = |at: usize, n: usize| edits.push((at..at + 4, (n as u32).to_le_bytes().to_vec()));
    set(p.flags_at, p.flags.len() + names.len());
    for (i, n) in trophies.iter().enumerate() {
        set(p.counts + 4 + 4 * i, *n as usize);
    }
    set(p.counts + 376, trophies.iter().sum::<u32>() as usize);
    for f in add.iter().filter(|f| sort(f) == "Riddler") {
        let n: usize = f.rsplit('_').next()?.parse().ok()?;
        let at = p.riddles + 4 * n;
        if n < RIDDLES && size_at(d, at)? == 0 {
            set(at, RIDDLE as usize);
        }
    }
    for s in &p.stores {
        let n = s.values.len() / 4 + names.len();
        set(s.count, n);
        set(s.keys.end, n);
    }
    edits.push((p.flags_end..p.flags_end, new.clone()));
    edits.push((p.shown..text(d, p.shown)?.1, encoded(&format!("{}/{CHALLENGES}", challenges(&have)))));
    for s in &p.stores {
        edits.push((s.keys.end..s.keys.end, new.clone()));
        edits.push((s.values.end..s.values.end, 1u32.to_le_bytes().repeat(names.len())));
    }
    for (i, at) in &p.areas {
        edits.push((*at..at + 1, vec![trophies[*i] as u8]));
    }
    for (at, id, _) in &p.puzzles {
        let (area, pieces) = &NAMES.puzzles[id];
        for (i, piece) in pieces.iter().enumerate() {
            if d[at + i] < SOLVED_FROM && solved(&have, area, piece) {
                edits.push((at + i..at + i + 1, vec![SOLVED]));
            }
        }
    }
    // Each section grows by what was put into it; the zeros at the end give way.
    let mut out = d.to_vec();
    for (s, l) in sections(d)?.iter().zip(lengths(d)?.iter().copied()) {
        let grown: isize = edits.iter().filter(|(r, _)| s.start < r.end && r.end <= s.end).map(|(r, b)| b.len() as isize - r.len() as isize).sum();
        out[l..l + 4].copy_from_slice(&(s.len().checked_add_signed(grown)? as u32).to_le_bytes());
    }
    // The insertion before a count at the same place comes first.
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    for (r, b) in edits.into_iter().rev() {
        out.splice(r, b);
    }
    if out.len() > SIZE && out[SIZE..].iter().any(|b| *b != 0) {
        return None;
    }
    out.resize(SIZE, 0);
    Some(out)
}

pub fn parse(outer: &[u8]) -> Option<TreeDoc> {
    if !matches!(outer.len(), n if n == SIZE || n == SIZE + 4) {
        return None;
    }
    let d = &outer[outer.len() - SIZE..];
    let parts = sections(d)?;
    if d[parts.last()?.end..].iter().any(|b| *b != 0) {
        return None;
    }
    let at = parts[0].start + PLAYED;
    let played = f32::from_le_bytes(d[at..at + 4].try_into().unwrap());
    if !(0.0..3.6e6).contains(&played) {
        return None;
    }
    let p = places(d)?;
    let have: HashSet<&str> = p.flags.iter().filter_map(|f| f.strip_prefix(PICKED)).collect();
    let have: Vec<bool> = NAMES.items.iter().map(|i| have.contains(i.flag)).collect();
    // The save has no place for an area the player hasn't been to.
    let been: HashSet<&str> = p.puzzles.iter().map(|(_, id, _)| NAMES.puzzles[id].0).collect();
    let mut areas: Vec<&'static str> = vec![];
    for i in NAMES.items.iter().filter(|i| been.contains(area(i.flag))) {
        if !areas.contains(&i.area) {
            areas.push(i.area);
        }
    }
    let lists: Map<String, Value> = areas.iter().map(|a| (a.to_string(), found(a, |i| have[i]))).collect();
    let view = json!({"Game": {"Hours played": (f64::from(played) / 360.0).round() / 10.0}, "Riddler": lists});
    let editable: HashMap<String, usize> = areas.iter().enumerate().map(|(i, a)| (format!("/Riddler/{a}"), i)).collect();
    let doc = TreeDoc::new(view, editable, KIND, Box::new(Riddler { outer: outer.to_vec(), have, areas }));
    Some(doc.with_note(tx("Close the game and turn off Steam cloud saves first.")))
}

/// The names of an area's collectibles that are found, in the order of `NAMES`.
fn found(area: &str, is: impl Fn(usize) -> bool) -> Value {
    NAMES.items.iter().enumerate().filter(|(i, item)| item.area == area && is(*i)).map(|(_, item)| item.name).collect()
}

/// Each area is one value: the list of what was found there. It can only grow.
#[derive(Clone, Debug)]
struct Riddler {
    outer: Vec<u8>,
    /// For each of `NAMES.items`: is it found in the save?
    have: Vec<bool>,
    areas: Vec<&'static str>,
}

impl Backend for Riddler {
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        let known = |n: &Value| NAMES.items.iter().any(|i| i.area == self.areas[leaf] && n == i.name);
        match &v {
            Value::Array(a) if a.iter().all(known) => found(self.areas[leaf], |i| a.iter().any(|n| n == NAMES.items[i].name)),
            _ => v,
        }
    }

    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut ticks = vec![0; NAMES.items.len()];
        for (leaf, v) in changes {
            let names = v.as_array().ok_or("not a list")?;
            for (t, i) in ticks.iter_mut().zip(&NAMES.items) {
                *t |= u8::from(i.area == self.areas[*leaf] && names.iter().any(|n| n == i.name));
            }
        }
        put(&self.outer, &ticks).ok_or_else(|| tr("There is no room left in this save.").into())
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let names = v.as_array().ok_or("not a list")?;
        let here = |i: &Item| i.area == self.areas[leaf];
        if !names.iter().all(|n| NAMES.items.iter().any(|i| here(i) && n == i.name)) {
            return Err(tr("The game has nothing with that name here.").into());
        }
        let stays = NAMES.items.iter().zip(&self.have).all(|(i, have)| !(*have && here(i)) || names.iter().any(|n| n == i.name));
        if stays { Ok(()) } else { Err(tr("Already in the save: it stays.").into()) }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<u8> {
        let mut b = (names.len() as u32).to_le_bytes().to_vec();
        b.extend(names.iter().flat_map(|n| encoded(n)));
        b
    }

    /// A save with one trophy, all areas visited.
    fn sample(front: usize) -> Vec<u8> {
        sample_of(6, front)
    }

    fn sample_of(version: u8, front: usize) -> Vec<u8> {
        let flags = ["Met_Alfred", "PickedUp_CityZ_Pickup_1"];
        let mut one = vec![0; 200];
        one.extend(list(&["1/12", "1/243", "0/3", "0/9"]));
        one.extend([0; 40]);
        let mut two = vec![if version == 4 { 0x1B } else { 0x1C }, 0, 0, 0, 0, 0, 0, 0];
        two.extend(list(&flags));
        two.extend([0; 16]);
        two.extend(6u32.to_le_bytes());
        two.push(0);
        for a in 1..=6u8 {
            two.extend([a, 0, 9, 0, 0, 0, 0, u8::from(a == 3), 0, 0xFF, 0xFF, 0xFF]);
        }
        let mut ids: Vec<_> = NAMES.puzzles.iter().collect();
        ids.sort_by_key(|p| p.0);
        for (id, (a, pieces)) in ids {
            two.extend([0xFF, 0, *id, 0, AREAS.iter().position(|x| x == a).unwrap() as u8 + 1]);
            two.extend((pieces.len() as u32).to_le_bytes());
            two.extend(pieces.iter().map(|p| if *p == "CityZ_Pickup_1" { 4 } else { 1 }));
        }
        two.push(0xFF);
        two.extend((RIDDLES as u32).to_le_bytes());
        two.extend([0; 4 * RIDDLES]);
        for (i, n) in [9u32, 9, 9, 10].into_iter().enumerate() {
            two.extend(n.to_le_bytes());
            let mut row = vec![0u8; 4 * n as usize];
            if i == 0 {
                row[8] = 1;
            }
            two.extend(row);
        }
        two.resize(two.len() + 212, 0);
        two.extend(1u32.to_le_bytes());
        two.extend([0; 60]);
        let mut three = vec![0xFF; 110];
        three.extend(list(&["Door_3", "PickedUp_CityZ_Pickup_1"]));
        three.extend([2, 0, 0, 0, 7, 0, 0, 0, 1, 0, 0, 0]);
        three.extend([0xFF; 9]);
        one[PLAYED..PLAYED + 4].copy_from_slice(&7200f32.to_le_bytes());
        let mut d = vec![0; if version == 4 { 0x34 } else { 0x3C }];
        d[0] = version;
        for (at, part) in [(0x0C, &one), (0x10, &two), (0x18, &three), (0x20, &three)] {
            d[at..at + 4].copy_from_slice(&(part.len() as u32).to_le_bytes());
            d.extend(part);
        }
        d.resize(SIZE, 0);
        [vec![0xAA; front], d].concat()
    }

    #[test]
    fn a_pickup_goes_everywhere() {
        for (version, front) in [(6, 0), (6, 4), (4, 0)] {
            let d = sample_of(version, front);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Game"]["Hours played"], json!(2.0));
            const AREA: &str = "/Riddler/Bleake Island";
            let mut names = doc.view.pointer(AREA).unwrap().as_array().unwrap().clone();
            assert_eq!(names.len(), 1);
            assert!(doc.set(AREA, json!([])).is_err());
            assert!(doc.set(AREA, json!([names[0], "Riddler Trophy 999"])).is_err());
            names.extend(["Riddler Trophy 2", "Riddle 1", "Breakable 1", "Breakable 2", "Breakable 3", "Breakable 4", "Breakable 5"].map(|n| json!(n)));
            doc.set(AREA, json!(names)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
            let d = &out[front..];
            let p = places(d).unwrap();
            assert_eq!(text(d, p.shown).unwrap().0, "4/243");
            assert_eq!(p.flags.len(), 9);
            assert_eq!((size_at(d, p.counts + 12), size_at(d, p.counts + 376)), (Some(2), Some(2)));
            assert_eq!(p.areas.iter().map(|(i, at)| (*i, d[*at])).collect::<Vec<_>>(), [(0, 0), (1, 0), (2, 2), (3, 0), (4, 0), (5, 0)]);
            assert_eq!(p.puzzles.iter().flat_map(|(at, _, n)| &d[*at..at + n]).filter(|v| **v >= SOLVED_FROM).count(), 4);
            assert_eq!((0..RIDDLES).filter(|i| d[p.riddles + 4 * i] == 2).count(), 1);
            assert_eq!(p.stores.len(), 2);
            for s in &p.stores {
                assert_eq!(size_at(d, s.count), Some(9));
                assert_eq!(d[s.values.clone()], [&[7u8, 0, 0, 0][..], &[1, 0, 0, 0].repeat(8)].concat());
            }
        }
    }

    #[test]
    fn unknown_versions_are_refused() {
        for v in [0, 3, 5, 7] {
            let mut d = sample(0);
            d[0] = v;
            assert!(parse(&d).is_none(), "{v}");
        }
    }

    #[test]
    fn everything_sets_the_last_flag() {
        let d = sample(0);
        let mut doc = parse(&d).unwrap();
        for a in doc.view["Riddler"].as_object().unwrap().clone().keys() {
            doc.set(&format!("/Riddler/{a}"), found(a, |_| true)).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        let p = places(&out).unwrap();
        assert_eq!(text(&out, p.shown).unwrap().0, "243/243");
        assert!(p.flags.contains(&ALL_TROPHIES));
        assert!(p.puzzles.iter().all(|(at, _, n)| out[*at..at + n].iter().all(|v| *v >= SOLVED_FROM)));
    }

    #[test]
    fn runs_of_edits_hold() {
        // The lists are ticked in turn, a few names more each time, and saved in between.
        let mut d = sample(0);
        for run in 1..9 {
            let mut doc = parse(&d).unwrap();
            let had = doc.view.clone();
            let areas: Vec<String> = doc.view["Riddler"].as_object().unwrap().keys().cloned().collect();
            for a in areas.iter().skip(run % 3).step_by(2) {
                let all = found(a, |i| i % 8 < run || had["Riddler"][a].as_array().unwrap().iter().any(|n| n == NAMES.items[i].name));
                doc.set(&format!("/Riddler/{a}"), all).unwrap();
            }
            d = doc.to_bytes().unwrap();
            let again = parse(&d).unwrap();
            assert_eq!(again.view, doc.view);
            assert_eq!(again.to_bytes().unwrap(), d);
        }
    }
}
