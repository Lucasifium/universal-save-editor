//! Tony Hawk's Pro Skater 4 and Underground 1 and 2 (PlayStation 2): two trees of named values, a short one for the
//! list of saves and the save itself. A name is a CRC-32 without the last step, or its number in a
//! table of common names. The skaters' stats sit there as single bytes, so they are changed in place.
//! Pro Skater 4 has the money of the career in both trees. Pro Skater 3 keeps one tree of the same kind behind the save's title, and no checks.

use super::bytes::{le32_or_0, put32};
use super::fields::{unique, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use std::collections::HashMap;

/// Where the first tree starts, after the two checks, the length of that tree, the length of the
/// save and the version.
const TREES: usize = 0x14;
/// The part of a skater that holds the name and the stats.
const INFO: u32 = 0x3476_CEA8;
/// The money of a career, in the list of saves too. Zero takes no room, so it can't be changed.
const CASH: u32 = 0xF946_1A46;
const WORDS: [u8; 2] = [15, 17];
/// Deeper than any save goes.
const DEEPEST: usize = 40;

const STRUCT: u8 = 10;
const ARRAY: u8 = 12;
/// A number of one byte, with a sign and without.
const BYTES: [u8; 2] = [14, 16];

struct Game {
    kind: &'static str,
    /// The number of the skater's name in the table of common names. The nine stats from Air to
    /// Manual balance follow `air`.
    name: u32,
    air: u32,
    /// The stat or number of points that isn't next to the others.
    other: (u32, &'static str, i64),
    /// The tree with the skaters starts here.
    start: usize,
    most: i64,
}

const STATS: [&str; 9] = ["Air", "Run", "Ollie", "Speed", "Spin", "Switch", "Rail balance", "Lip balance", "Manual balance"];

/// How the tree of a Pro Skater 3 save starts.
const OPTIONS: [u8; 6] = [STRUCT, 0xAB, 0xF7, 0x68, 0x39, STRUCT];

fn pro_skater(d: &[u8]) -> Option<Game> {
    let start = d.iter().take(0x20).position(|c| *c == 0)? + 1;
    let points = (51, "Points to spend", 81);
    d[start..].starts_with(&OPTIONS).then_some(Game { kind: "Tony Hawk's Pro Skater 3 save", name: 40, air: 52, other: points, start, most: 10 })
}

fn game(d: &[u8]) -> Option<Game> {
    let flip = |number| (number, "Flip speed", 11);
    let start = TREES + le32_or_0(d, 8) as usize;
    match d.get(16..20)? {
        [0x18, 0, 0, 0] => Some(Game { kind: "Tony Hawk's Pro Skater 4 save", name: 40, air: 52, other: (51, "Points to spend", 81), start, most: 10 }),
        [0x1F, 0, 0, 0] => Some(Game { kind: "Tony Hawk's Underground save", name: 40, air: 52, other: flip(222), start, most: 11 }),
        [0x25, 0, 0, 0] => Some(Game { kind: "Tony Hawk's Underground 2 save", name: 39, air: 51, other: flip(221), start, most: 11 }),
        _ => None,
    }
}

/// A value of a tree: its type, where it starts, and its name (a hash, or a number below 0x1_0000).
struct Item {
    kind: u8,
    at: usize,
    name: u32,
    /// The structure it is in, counted from the start of the tree.
    owner: usize,
}

/// Reads one tree into `items`, with every structure in it. `infos` are the skaters' parts.
struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    items: Vec<Item>,
    infos: Vec<usize>,
    structs: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<usize> {
        let at = self.at;
        self.d.get(at..at.checked_add(n)?)?;
        self.at = at + n;
        Some(at)
    }

    fn number(&mut self, n: usize) -> Option<u32> {
        let at = self.take(n)?;
        Some(self.d[at..at + n].iter().rev().fold(0, |v, b| v << 8 | u32::from(*b)))
    }

    fn value(&mut self, kind: u8, name: u32, depth: usize) -> Option<()> {
        if depth > DEEPEST {
            return None;
        }
        match kind {
            1 | 2 | 13 => self.take(4).map(|_| ()),
            3 | 4 => {
                let end = memchr::memchr(0, self.d.get(self.at..)?)?;
                self.take(end + 1).map(|_| ())
            }
            5 => self.take(8).map(|_| ()),
            6 => self.take(12).map(|_| ()),
            STRUCT | 11 => self.structure(name, depth + 1),
            ARRAY => {
                let kind = self.number(1)? as u8;
                let count = self.number(2)?;
                // Zeros take no room.
                for _ in 0..if matches!(kind, 18 | 19) { 0 } else { count } {
                    self.value(kind, 0, depth + 1)?;
                }
                Some(())
            }
            14 | 16 => self.take(1).map(|_| ()),
            15 | 17 => self.take(2).map(|_| ()),
            // Zero, as a whole number or with decimals.
            18 | 19 => Some(()),
            _ => None,
        }
    }

    fn structure(&mut self, name: u32, depth: usize) -> Option<()> {
        let owner = self.structs;
        self.structs += 1;
        if name == INFO {
            self.infos.push(owner);
        }
        loop {
            let tag = self.number(1)?;
            if tag == 0 {
                return Some(());
            }
            let name = self.number(if tag & 0x80 != 0 { 1 } else if tag & 0x40 != 0 { 2 } else { 4 })?;
            let kind = tag as u8 & 0x3F;
            if name == INFO || name == CASH || kind == 3 || BYTES.contains(&kind) {
                self.items.push(Item { kind, at: self.at, name, owner });
            }
            self.value(kind, name, depth)?;
        }
    }
}

/// The check of the whole save (with its own place as zero) and the one of the first tree.
fn sums(d: &[u8]) -> Option<[u32; 2]> {
    let first = d.get(TREES..TREES.checked_add(le32_or_0(d, 8) as usize)?)?;
    let mut all = d.get(..le32_or_0(d, 12) as usize).filter(|a| a.len() > TREES)?.to_vec();
    all[..4].fill(0);
    Some([!super::crc32(&all), !super::crc32(first)])
}

fn tree(d: &[u8], at: usize) -> Option<Reader<'_>> {
    let mut r = Reader { d, at, items: vec![], infos: vec![], structs: 0 };
    r.structure(0, 0)?;
    Some(r)
}

/// Where the money is and how many bytes it has.
fn cash(r: &Reader) -> Option<(usize, usize)> {
    r.items.iter().filter(|i| i.name == CASH).find_map(|i| Some((i.at, if WORDS.contains(&i.kind) { 2 } else if i.kind == 1 { 4 } else { return None })))
}

fn seal(d: &mut Vec<u8>) {
    let start = TREES + le32_or_0(d, 8) as usize;
    let places = [tree(d, start), tree(d, TREES)].map(|r| r.and_then(|r| cash(&r)));
    if let [Some((from, n)), Some((to, m))] = places {
        if n == m && to < start {
            d.copy_within(from..from + n, to);
        }
    }
    if let Some([_, first]) = sums(d) {
        put32(d, 4, first);
    }
    if let Some([all, _]) = sums(d) {
        put32(d, 0, all);
    }
}

/// Disney's Extreme Skate Adventure is built like Pro Skater 4 and marks its saves the same way,
/// but has other skaters.
fn another_game(d: &[u8], game: &Game) -> bool {
    game.kind.ends_with("Pro Skater 4 save") && memchr::memmem::find(d, b"Tony Hawk\0").is_none()
}

pub fn looks(d: &[u8]) -> bool {
    pro_skater(d).is_some()
        || game(d).is_some_and(|g| !another_game(d, &g)) && sums(d).is_some_and(|s| s == [le32_or_0(d, 0), le32_or_0(d, 4)])
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let third = pro_skater(d);
    let checked = third.is_none();
    let game = third.or_else(|| game(d)).filter(|g| !another_game(d, g)).ok_or(problem!(OtherFile, "not one of these games"))?;
    let r = tree(d, game.start).ok_or(problem!(Damaged, "a value of this save can't be read"))?;
    // The Pro Skater games have points to spend, the Underground ones don't.
    let pros = game.other.1 == "Points to spend";
    let mut b = Builder::new(d);
    if let (true, Some((at, n))) = (checked, cash(&r)) {
        let (kind, most) = if n == 2 { (Kind::U16, OPEN) } else { (Kind::I32, 9_999_999) };
        b.ranged(&["Career", "Cash"], at, kind, 0, most);
    }
    let mut parts = HashMap::<usize, Vec<&Item>>::new();
    for item in &r.items {
        parts.entry(item.owner).or_default().push(item);
    }
    let mut seen = vec![];
    // A save has a few dozen skaters at most.
    for owner in r.infos.iter().take(200) {
        let mine = || parts.get(owner).into_iter().flatten();
        let Some(name) = mine().find(|i| i.kind == 3 && i.name == game.name) else { continue };
        let end = d[name.at..].iter().position(|c| *c == 0).unwrap_or(0);
        let name: String = d[name.at..name.at + end].iter().map(|c| *c as char).filter(|c| !c.is_control()).collect();
        let name = if name.trim().is_empty() { "Skater".to_string() } else { name.trim().to_string() };
        // A made skater can have the name of another.
        let name = unique(&mut seen, &name);
        let mut number = |stat: &str, number: u32, least: u8, most: i64| {
            if let Some(v) = mine().find(|v| BYTES.contains(&v.kind) && v.name == number && d[v.at] >= least && i64::from(d[v.at]) <= most) {
                b.ranged(&["Skaters", &name, stat], v.at, Kind::U8, i64::from(least), most);
            }
        };
        for (i, stat) in (0..).zip(STATS) {
            number(if pros && stat == "Run" { "Hang time" } else { stat }, game.air + i, 1, game.most);
        }
        let (at, stat, most) = game.other;
        number(stat, at, u8::from(!pros), most);
    }
    if b.is_empty() {
        return Err(problem!(Missing, "no skaters in this save").into());
    }
    Ok(b.finish(game.kind, if checked { Checksum::Custom(seal) } else { Checksum::None }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(second: bool) -> Vec<u8> {
        let (version, name, air, flip) = if second { (0x25, 39, 51, 221) } else { (0x1F, 40, 52, 222) };
        let mut d = vec![0; TREES];
        d[16] = version;
        // The list of saves shows one number.
        d.extend([0x81, 5, 1, 0, 0, 0, 0]);
        let first = (d.len() - TREES) as u32;
        for skater in ["Player", "Player", "Friend"] {
            d.extend([&[STRUCT, 1, 2, 3, 4, STRUCT][..], &INFO.to_le_bytes(), &[0x83, name], skater.as_bytes(), &[0]].concat());
            for i in 0..9 {
                d.extend([0x80 | BYTES[1], air + i, 5 + i % 3]);
            }
            // The points still to spend are none, which takes no room.
            d.extend([0x80 | BYTES[1], flip, 11, 0x80 | 18, air - 1, 0, 0]);
        }
        d.extend([ARRAY, 9, 9, 9, 9, STRUCT, 2, 0, 0x80 | 15, 1, 7, 7, 0, 0, 0]);
        d.resize(0x400, b'i');
        put32(&mut d, 8, first);
        put32(&mut d, 12, 0x400);
        let sums = sums(&d).unwrap();
        put32(&mut d, 4, sums[1]);
        seal(&mut d);
        d
    }

    #[test]
    fn disneys_skate_game_is_not_pro_skater_4() {
        let mut d = sample(false);
        d[16] = 0x18;
        seal(&mut d);
        assert!(!looks(&d));
        assert!(parse(&d).is_err());
    }

    #[test]
    fn a_stat_changes_in_place_with_the_check() {
        for second in [false, true] {
            let d = sample(second);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Skaters"].as_object().unwrap().len(), 3);
            assert_eq!(doc.view.pointer("/Skaters/Player (2)/Flip speed"), Some(&11.into()));
            doc.set("/Skaters/Friend/Air", 11.into()).unwrap();
            let new = doc.to_bytes().unwrap();
            assert!(looks(&new));
            assert_eq!(parse(&new).unwrap().view, doc.view);
            assert_eq!(d.iter().zip(&new).skip(4).filter(|(a, b)| a != b).count(), 1);
        }
    }

    fn fourth() -> Vec<u8> {
        let mut d = vec![0; TREES];
        d[16] = 0x18;
        d.extend([&[17][..], &CASH.to_le_bytes(), &7950u16.to_le_bytes(), &[0]].concat());
        let first = (d.len() - TREES) as u32;
        d.extend([&[STRUCT, 1, 2, 3, 4, 17][..], &CASH.to_le_bytes(), &7950u16.to_le_bytes(), &[0]].concat());
        d.extend([&[STRUCT, 1, 2, 3, 4, STRUCT][..], &INFO.to_le_bytes(), &[0x83, 40], b"Tony Hawk\0"].concat());
        for i in 0..10 {
            d.extend([0x80 | BYTES[1], 51 + i, i % 9]);
        }
        d.extend([0, 0, 0]);
        d.resize(0x400, b'i');
        put32(&mut d, 8, first);
        put32(&mut d, 12, 0x400);
        seal(&mut d);
        d
    }

    #[test]
    fn pro_skater_4_keeps_the_cash_twice() {
        let d = fourth();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Skaters/Tony Hawk/Points to spend"), Some(&0.into()));
        assert_eq!(doc.view.pointer("/Skaters/Tony Hawk/Hang time"), Some(&2.into()));
        doc.set("/Career/Cash", 60_000.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert!(looks(&new));
        assert_eq!(new[TREES + 5..TREES + 7], 60_000u16.to_le_bytes());
        assert_eq!(parse(&new).unwrap().view, doc.view);
    }

    #[test]
    fn cut_or_damaged_saves_do_no_harm() {
        let d = sample(true);
        for end in 0..d.len() {
            assert!(!looks(&d[..end]));
            let _ = parse(&d[..end]);
        }
        for at in TREES..0x100 {
            for v in [0, 0x4A, 0x8C, 0xFF] {
                let mut d = d.clone();
                d[at] = v;
                let _ = parse(&d);
            }
        }
    }

    fn third() -> Vec<u8> {
        let mut d = b"Options and Pros\0".to_vec();
        d.extend(OPTIONS);
        d.extend([1, 2, 3, 4, 0, 0]);
        for skater in ["Player", "Friend"] {
            d.extend([&[STRUCT, 1, 2, 3, 4, STRUCT][..], &INFO.to_le_bytes(), &[0x83, 40], skater.as_bytes(), &[0]].concat());
            for i in 0..10 {
                d.extend([0x80 | BYTES[1], 51 + i, 1 + i % 9]);
            }
            d.extend([0, 0]);
        }
        d.push(0);
        d
    }

    #[test]
    fn pro_skater_3_has_no_checks() {
        let d = third();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Skaters/Friend/Hang time"), Some(&3.into()));
        assert_eq!(doc.view.pointer("/Skaters/Friend/Points to spend"), Some(&1.into()));
        doc.set("/Skaters/Player/Hang time", 10.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view, doc.view);
        assert_eq!(d.iter().zip(&new).filter(|(a, b)| a != b).count(), 1);
    }

    #[test]
    fn endless_lists_of_lists_are_refused() {
        let mut d = b"Options and Pros\0".to_vec();
        d.extend(OPTIONS);
        d.extend([0, 0, 0, 0, ARRAY, 1, 2, 3, 4]);
        d.extend([ARRAY, 1, 0].repeat(500_000));
        assert!(parse(&d).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("thps3", &third(), 30);
        crate::edit_fuzz::edits_hold("thps4", &fourth(), 30);
        crate::edit_fuzz::edits_hold("thug", &sample(false), 30);
        crate::edit_fuzz::edits_hold("thug2", &sample(true), 30);
    }
}
