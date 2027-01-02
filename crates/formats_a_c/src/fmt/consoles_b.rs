//! More games of `consoles`: what the table can't say about the Game Boy Advance Metroid games,
//! Splatoon, Tri Force Heroes, Animal Crossing: Wild World and Dragon Quest IX.

use super::bytes::{le16_or_0, le32_or_0, put32};
use super::consoles::{choices, has, one, tables, Game};
use super::crc32;
use super::fields::{read, unique, Builder, Checksum, Choices, Kind};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

pub const ZERO_MISSION: &str = "Metroid: Zero Mission save";
pub const FUSION: &str = "Metroid Fusion save";
pub const HEROES: &str = "Tri Force Heroes save";
pub const SPLATOON: &str = "Splatoon save";
pub const WILD_WORLD: &str = "Animal Crossing: Wild World save";
pub const SENTINELS: &str = "Dragon Quest IX save";

pub fn games() -> Vec<Game> {
    let game = |key, kind, slots, more, seal| Game { key, kind, slots, more, seal };
    vec![
        game("mzm", ZERO_MISSION, |d| ZERO.slots(d), |_, _| {}, Checksum::Against(|d, old| ZERO.seal(d, old))),
        game("mf", FUSION, |d| EPISODE_4.slots(d), |_, _| {}, Checksum::Against(|d, old| EPISODE_4.seal(d, old))),
        game("tfh", HEROES, |d| one(d.len() == 0x2C00 && d[0] == 7 && TRIO.iter().all(|r| le32_or_0(d, r.end) == crc32(&d[r.clone()]))), |_, _| {}, Checksum::Custom(|d| {
            for r in TRIO {
                let sum = crc32(&d[r.clone()]);
                put32(d, r.end, sum);
            }
        })),
        game("spl", SPLATOON, |d| one(d.len() == 53_888 && has(d, 0, &[0, 0, 0, 1, 0, 0, 0, 6]) && has(d, 8, &crc32(&d[16..]).to_be_bytes())), locker, Checksum::Custom(|d| {
            let sum = crc32(&d[16..]).to_be_bytes();
            d[8..12].copy_from_slice(&sum);
        })),
        game("ww", WILD_WORLD, residents, town, Checksum::Against(seal_town)),
        game("dq", SENTINELS, adventures, party, Checksum::Against(seal_adventure)),
    ]
}

/// Tri Force Heroes: three parts with a sum behind each.
const TRIO: [Range<usize>; 3] = [0..0x1FC, 0x200..0x19FC, 0x1A00..0x2BFC];

/// How a Game Boy Advance Metroid keeps its three slots: each has a second copy, and its sum and
/// the opposite of that at 0x10 and 0x14.
struct Cartridge {
    mark: &'static [u8],
    first: usize,
    apart: usize,
    size: usize,
    copy: usize,
    /// Other bytes that have to be there.
    also: (usize, &'static [u8]),
    /// Pairs of what is owned and what is switched on.
    worn: &'static [usize],
}

const ZERO: Cartridge = Cartridge { mark: b"ZERO_MISSION_010", first: 0x80, apart: 0x1220, size: 0x1220, copy: 0x3660, also: (0, b"ZERO_MISSION_010"), worn: &[0x1A8, 0x1AA] };
/// The Japanese release keeps its values elsewhere, and its end mark too.
const EPISODE_4: Cartridge = Cartridge { mark: b"MetroidEpisode4A", first: 0x200, apart: 0x2400, size: 0x1200, copy: 0x1200, also: (0xF0, b"SAVE_END"), worn: &[] };
/// Where Zero Mission keeps which suit is worn, and the one that can use everything.
const SUIT: usize = 0x1AE;
const FULL_SUIT: u8 = 1;
/// What does nothing before that suit is there: Plasma Beam; Space Jump and Gravity Suit.
const UNKNOWN: [u8; 2] = [1 << 3, 1 << 2 | 1 << 5];

impl Cartridge {
    fn at(&self, slot: usize) -> usize {
        self.first + slot * self.apart
    }

    fn sum(&self, s: &[u8]) -> u32 {
        let all = s[..self.size].chunks_exact(4).fold(0u32, |n, w| n.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])));
        all.wrapping_sub(le32_or_0(s, 0x10)).wrapping_sub(le32_or_0(s, 0x14)).wrapping_add(u32::MAX)
    }

    fn good(&self, d: &[u8], at: usize) -> bool {
        let Some(s) = d.get(at..at + self.size) else { return false };
        s.starts_with(self.mark) && has(s, self.also.0, self.also.1) && le32_or_0(s, 0x10) == self.sum(s) && le32_or_0(s, 0x14) == !self.sum(s)
    }

    fn slots(&self, d: &[u8]) -> Vec<(String, usize)> {
        if d.len() != 0x8000 && d.len() != 0x1_0000 {
            return vec![];
        }
        (0..3).map(|i| (format!("Slot {}", i + 1), self.at(i))).filter(|s| self.good(d, s.1)).collect()
    }

    fn seal(&self, d: &mut Vec<u8>, old: &[u8]) {
        for at in (0..3).map(|i| self.at(i)).filter(|&at| self.good(old, at)) {
            if d[at..at + self.size] == old[at..at + self.size] {
                continue;
            }
            for (i, owned) in self.worn.iter().map(|w| at + w).enumerate() {
                let new = d[owned] & !old[owned] & if d[at + SUIT] == FULL_SUIT { 0xFF } else { !UNKNOWN[i] };
                d[owned + 1] = d[owned + 1] & d[owned] | new;
            }
            let sum = self.sum(&d[at..]);
            put32(d, at + 0x10, sum);
            put32(d, at + 0x14, !sum);
            // A 64 KB dump can hold the 32 KB of the cartridge twice.
            let twice = has(old, at + 0x8000, &old[at..at + self.size]);
            for to in [Some(at + self.copy), twice.then_some(at + 0x8000), twice.then_some(at + 0x8000 + self.copy)].into_iter().flatten() {
                d.copy_within(at..at + self.size, to);
            }
        }
    }
}

/// A list of `consoles.tsv` as id and name.
fn names(list: &str) -> HashMap<u64, String> {
    choices(&tables().lists[list]).into_iter().map(|(n, id)| (id, n)).collect()
}

/// Splatoon's level, and the abilities of the gear.
fn locker(b: &mut Builder, d: &[u8]) {
    let word = |at| read(d, at, Kind::U32, true).and_then(|v| v.as_u64()).unwrap_or(0);
    // The level is kept one lower. It ends at 20 until the game raises that to 50.
    let most = if word(0x24) & 0x10_0000 != 0 { 50 } else { 20 };
    let level = word(0xA5A8) as i64 + 1;
    if (1..=50).contains(&level) {
        b.bits(&["Status", "Level"], 0xA5A8, Kind::U32, 0, 8, 1, 1, most.max(level));
    }
    let subs = Choices::new(&choices(&tables().lists["spl.sub"]));
    for (group, list, first) in [("Headgear", "spl.head", 0x61A0), ("Clothes", "spl.clothes", 0x31A0), ("Shoes", "spl.shoes", 0x1A0)] {
        let names = names(list);
        let mut seen = vec![];
        for at in (0..256).map(|i| first + i * 48) {
            let Some(name) = names.get(&word(at)) else { continue };
            let name = unique(&mut seen, name);
            // The first of the open slots is the main ability, which goes with the gear.
            for i in 1..word(at + 8).min(4) as usize {
                b.pick_from(&[group, &name, &format!("Ability {i}")], at + 8 + i * 4, Kind::U32, &subs);
            }
        }
    }
}

/// Wild World keeps the town twice.
const TOWN: usize = 0x1_5FE0;
const RESIDENT: usize = 0x228C;
const NEIGHBOR: usize = 0x700;
/// Parts of a town with a sum of their own: where, how long, and where in it the sum is.
const EXCHANGE: (usize, usize, usize) = (0x10C3C, 0x84C, 0x84A);
const RESIDENT_PARTS: [(usize, usize, usize); 2] = [(0x1E10, 0x50, 0x4C), (0x1E60, 0x384, 0x380)];

fn sum16(d: &[u8]) -> u16 {
    d.chunks_exact(2).fold(0, |s, w| s.wrapping_add(u16::from_le_bytes([w[0], w[1]])))
}

/// The copy that the game loads: the second when both are good and equally new.
fn newest(d: &[u8]) -> Option<usize> {
    if d.len() < 0x4_0000 || d.len() > 0x4_0200 {
        return None;
    }
    let good = |at: usize| matches!(d[at], 0x8A | 0xC5) && sum16(&d[at..at + TOWN]) == 0;
    match (good(0), good(TOWN)) {
        (true, true) => Some(if d[TOWN - 1] == d[2 * TOWN - 1] { TOWN } else { 0 }),
        (true, false) => Some(0),
        (false, true) => Some(TOWN),
        _ => None,
    }
}

fn letters(d: &[u8]) -> String {
    static L: OnceLock<HashMap<u64, String>> = OnceLock::new();
    let all = L.get_or_init(|| names("ww.letters"));
    d.iter().take_while(|c| **c != 0).filter_map(|c| all.get(&u64::from(*c))).map(String::as_str).collect::<String>().trim().to_string()
}

fn residents(d: &[u8]) -> Vec<(String, usize)> {
    let Some(town) = newest(d) else { return vec![] };
    let mut seen = vec![];
    let mut out = vec![];
    for at in (0..4).map(|i| town + 0xC + i * RESIDENT) {
        if le16_or_0(d, at + 0x2280) != 0 {
            let name = letters(&d[at + 0x2282..at + 0x228A]);
            out.push((unique(&mut seen, if name.is_empty() { "Resident" } else { &name }), at));
        }
    }
    out
}

fn town(b: &mut Builder, d: &[u8]) {
    let Some(town) = newest(d) else { return };
    b.ranged(&["Town", "Home loan"], town + 0xE558 + 0x1590, Kind::U32, 0, 948_000.max(i64::from(le32_or_0(d, town + 0xE558 + 0x1590))));
    b.ranged(&["Town", "Town hall donations"], town + 0x12008, Kind::U32, 0, 999_999_999);
    let who = names("ww.villagers");
    let people = residents(d);
    static ITEMS: OnceLock<Choices> = OnceLock::new();
    let items = ITEMS.get_or_init(|| Choices::new(&choices(&tables().lists["ww.items"])));
    for (name, at) in &people {
        for i in 0..15 {
            b.pick_from(&["Pockets", &format!("{name}, pocket {}", i + 1), "Item"], at + 0x1B22 + i * 2, Kind::U16, items);
        }
    }
    for at in (0..8).map(|i| town + 0x8A3C + i * NEIGHBOR) {
        let Some(villager) = who.get(&u64::from(d[at + 0x6CB])) else { continue };
        for memory in (0..8).map(|i| at + i * 0x68) {
            // Remembers a resident by town and own id, and both names.
            if let Some((name, _)) = people.iter().find(|p| le16_or_0(d, memory) != 0 && has(d, memory, &d[p.1 + 0x2276..p.1 + 0x228A])) {
                b.ranged(&["Neighbors", &format!("{villager} and {name}"), "Friendship"], memory + 0x54, Kind::I8, -127, 127);
            }
        }
    }
}

fn seal_town(d: &mut Vec<u8>, old: &[u8]) {
    let Some(town) = newest(old).filter(|_| d[..] != *old) else { return };
    let parts = (0..4).flat_map(|i| RESIDENT_PARTS.map(|p| (0xC + i * RESIDENT + p.0, p.1, p.2))).chain([EXCHANGE]);
    for (at, size, sum) in parts.map(|p| (town + p.0, p.1, p.2)).chain([(town, TOWN, TOWN - 4)]) {
        d[at + sum..at + sum + 2].fill(0);
        let now = sum16(&d[at..at + size]).wrapping_neg();
        d[at + sum..at + sum + 2].copy_from_slice(&now.to_le_bytes());
    }
    d.copy_within(town..town + TOWN, TOWN - town);
}

/// Dragon Quest IX: the log and the quick save, each with three sums.
const LOG: usize = 0x8000;
const LOG_SUMS: [(usize, Range<usize>); 3] = [(16, 20..36), (36, 40..132), (132, 136..28_644)];
const HERO: usize = 572;
/// The bags: the list of the names, where the ids and the counts are, and the room there is.
const BAGS: [(&str, &str, usize, usize, usize); 9] = [
    ("Items", "dq.Items", 7664, 7968, 152),
    ("Weapons", "dq.Weapons", 8120, 10_136, 272),
    ("Shields", "dq.Shields", 8664, 10_408, 48),
    ("Torso", "dq.Torso", 8760, 10_456, 192),
    ("Legs", "dq.Legs", 9144, 10_648, 96),
    ("Head", "dq.Head", 9336, 10_744, 144),
    ("Arms", "dq.Arms", 9624, 10_888, 80),
    ("Feet", "dq.Feet", 9784, 10_968, 112),
    ("Accessories", "dq.Accessories", 10_008, 11_080, 64),
];
const NOTHING: u16 = 0xFFFF;

fn adventures(d: &[u8]) -> Vec<(String, usize)> {
    if d.len() < 2 * LOG || d.len() > 2 * LOG + 0x200 || !d.starts_with(b"DRAGON QUEST IX\0") {
        return vec![];
    }
    let good = |at: usize| d[at + 21] & 1 == 1 && LOG_SUMS.iter().all(|(sum, r)| le32_or_0(d, at + sum) == crc32(&d[at + r.start..at + r.end]));
    let twins = twins(d);
    [("Adventure log", 0), ("Quick save", LOG)].into_iter().filter(|&(_, at)| good(at) && !(twins && at > 0)).map(|(n, at)| (n.to_string(), at)).collect()
}

/// The second log can be a copy of the first.
fn twins(d: &[u8]) -> bool {
    d[16..LOG] == d[LOG + 16..2 * LOG]
}

fn party(b: &mut Builder, d: &[u8]) {
    for (slot, log) in adventures(d) {
        let mut seen = vec![];
        for at in (0..13).map(|i| log + 136 + i * HERO) {
            let name: String = d[at + 320..at + 330].iter().take_while(|c| **c != 0).filter_map(|c| match c {
                8..=17 => Some(b'0' + c - 8),
                18..=43 => Some(b'A' + c - 18),
                44..=69 => Some(b'a' + c - 44),
                _ => None,
            }).map(char::from).collect();
            if d[at + 320] != 0 {
                let name = unique(&mut seen, if name.is_empty() { "Hero" } else { &name });
                // 26 skills take 100 points each.
                b.ranged(&["Skill points to spend", &name, &slot], at + 244, Kind::U16, 0, 2600.max(i64::from(le16_or_0(d, at + 244))));
            }
        }
        for (group, list, ids, counts, room) in BAGS {
            let held: HashMap<u16, u8> = (0..room).map(|i| (le16_or_0(d, log + ids + i * 2), d[log + counts + i])).filter(|h| h.0 != NOTHING).collect();
            for (name, id) in choices(&tables().lists[list]) {
                let n = held.get(&(id as u16)).copied().unwrap_or(0);
                b.count(&[group, &name, &slot], n.into(), 0, 99, format!("bag:{log}:{list}:{id}"));
            }
        }
    }
}

/// Sets how many of something a bag holds. The first free place takes what is new; the last one
/// moves up to where something ran out.
pub(super) fn put_in_bag(d: &mut [u8], tag: &str, n: &str) -> Option<()> {
    let [log, list, id] = tag.split(':').collect::<Vec<_>>().try_into().ok()?;
    let (log, id, n): (usize, u16, u8) = (log.parse().ok()?, id.parse().ok()?, n.parse().ok()?);
    let &(_, _, ids, counts, room) = BAGS.iter().find(|b| b.1 == list)?;
    let place = |i: usize| (log + ids + i * 2, log + counts + i);
    let set = |d: &mut [u8], i: usize, id: u16, n: u8| {
        let (at, count) = place(i);
        d[at..at + 2].copy_from_slice(&id.to_le_bytes());
        d[count] = n;
    };
    let id_at = |d: &[u8], i: usize| le16_or_0(d, place(i).0);
    let now = (0..room).find(|&i| id_at(d, i) == id);
    if n > 0 {
        let to = now.or_else(|| (0..room).find(|&i| id_at(d, i) == NOTHING))?;
        set(d, to, id, n);
    } else if let Some(gone) = now {
        let last = (gone..room).rfind(|&i| id_at(d, i) != NOTHING)?;
        let (moved, count) = (id_at(d, last), d[place(last).1]);
        set(d, gone, moved, count);
        set(d, last, NOTHING, 0);
    }
    Some(())
}

fn seal_adventure(d: &mut Vec<u8>, old: &[u8]) {
    for at in [0, LOG] {
        if d[at..at + LOG] != old[at..at + LOG] {
            for (sum, r) in LOG_SUMS {
                let now = crc32(&d[at + r.start..at + r.end]);
                put32(d, at + sum, now);
            }
        }
    }
    if twins(old) {
        d.copy_within(16..LOG, LOG + 16);
    }
}

#[cfg(any(test, feature = "testing"))]
pub fn sample(key: &str) -> Vec<u8> {
    let put = |d: &mut [u8], at: usize, bytes: &[u8]| d[at..at + bytes.len()].copy_from_slice(bytes);
    match key {
        "mzm" | "mf" => {
            let c = if key == "mzm" { ZERO } else { EPISODE_4 };
            let mut d = vec![0; 0x8000];
            put(&mut d, c.first, c.mark);
            put(&mut d, c.first + c.also.0, c.also.1);
            let sum = c.sum(&d[c.first..]);
            put32(&mut d, c.first + 0x10, sum);
            put32(&mut d, c.first + 0x14, !sum);
            d
        }
        "tfh" => {
            let mut d = vec![0; 0x2C00];
            d[0] = 7;
            for r in TRIO {
                let sum = crc32(&d[r.clone()]);
                put32(&mut d, r.end, sum);
            }
            d
        }
        "spl" => {
            let mut d = vec![0; 53_888];
            put(&mut d, 0, &[0, 0, 0, 1, 0, 0, 0, 6]);
            put(&mut d, 0x61A0, &[0, 0, 3, 0xE8, 0, 0, 0, 0, 0, 0, 0, 3]);
            let sum = crc32(&d[16..]).to_be_bytes();
            put(&mut d, 8, &sum);
            d
        }
        "ww" => {
            let mut d = vec![0; 0x4_0000];
            for at in [0, TOWN] {
                d[at] = 0xC5;
                let me = at + 0xC + 0x2276;
                put(&mut d, me, &[1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 2, 3]);
                d.copy_within(me..me + 20, at + 0x8A3C);
                (0..15).for_each(|i| put(&mut d, at + 0xC + 0x1B22 + i * 2, &[0xF1, 0xFF]));
                let sum = sum16(&d[at..at + TOWN]).wrapping_neg();
                put(&mut d, at + TOWN - 4, &sum.to_le_bytes());
            }
            d
        }
        _ => {
            let mut d = vec![0; 2 * LOG];
            put(&mut d, 0, b"DRAGON QUEST IX\0");
            d[21] = 1;
            d[136 + 320] = 20;
            BAGS.iter().for_each(|b| d[b.2..b.2 + b.4 * 2].fill(0xFF));
            put(&mut d, 7664, &[0xF0, 0x55]);
            d[7968] = 5;
            for (sum, r) in LOG_SUMS {
                let now = crc32(&d[r]);
                put32(&mut d, sum, now);
            }
            d
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::consoles::parse;
    use super::*;

    #[test]
    fn a_changed_slot_goes_to_its_copies() {
        let mut d = sample("mzm");
        d.extend(d.clone());
        let mut doc = parse(&d).unwrap();
        doc.set("/Abilities/Bombs/Slot 1", true.into()).unwrap();
        doc.set("/Abilities/Plasma Beam/Slot 1", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x80 + 0x1A8..][..2], [0x88, 0x80], "nothing uses the Plasma Beam yet");
        let slot = &out[0x80..0x80 + ZERO.size];
        assert!([ZERO.copy, 0x8000, 0x8000 + ZERO.copy].iter().all(|c| &out[0x80 + c..][..ZERO.size] == slot));
        let mut doc = parse(&out).unwrap();
        doc.set("/Abilities/Bombs/Slot 1", false.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[0x80 + 0x1A8..][..2], [8, 0]);
    }

    #[test]
    fn a_bag_stays_without_gaps() {
        let d = sample("dq");
        let mut doc = parse(&d).unwrap();
        let first = names("dq.Items")[&22000].clone();
        doc.set(&format!("/Items/{first}/Adventure log"), 0.into()).unwrap();
        doc.set("/Weapons/Copper sword/Adventure log", 7.into()).unwrap();
        doc.set("/Weapons/Rapier/Adventure log", 3.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(le16_or_0(&out, 7664), NOTHING);
        assert_eq!([out[7968], out[10_136], out[10_137], out[10_138]], [0, 7, 3, 0]);
        assert_eq!(adventures(&out).len(), 1);
    }

    #[test]
    fn both_copies_of_a_town_match() {
        let mut doc = parse(&sample("ww")).unwrap();
        doc.set("/Residents/BC/Wallet", 99_999.into()).unwrap();
        doc.set("/Neighbors/Cyrano and BC/Friendship", 100.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[..TOWN], out[TOWN..2 * TOWN]);
        assert_eq!(newest(&out), Some(TOWN));
        assert_eq!(parse(&out).unwrap().view["Neighbors"]["Cyrano and BC"]["Friendship"], 100);
    }
}
