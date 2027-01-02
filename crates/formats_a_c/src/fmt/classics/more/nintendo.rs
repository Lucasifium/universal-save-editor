//! Kirby & The Amazing Mirror, Kirby: Nightmare in Dream Land, Mega Man Battle Network 5 and 6,
//! New Super Mario Bros. U and New Super Mario Bros. Wii, for the same table (see the parent
//! modules).

use super::library::{copied_seal, copied_slots, Copied};
use super::*;
use crate::fmt::bytes::be32_or_0;

pub const MIRROR: &str = "Kirby & The Amazing Mirror save";
pub const NIGHTMARE: &str = "Kirby: Nightmare in Dream Land save";
pub const NETWORK_5: &str = "Mega Man Battle Network 5 save";
pub const NETWORK_6: &str = "Mega Man Battle Network 6 save";
pub const BROS_U: &str = "New Super Mario Bros. U save";
pub const BROS_DELUXE: &str = "New Super Mario Bros. U Deluxe save";
pub const BROS_WII: &str = "New Super Mario Bros. Wii save";

/// Each slot is there twice, and once more each where an emulator keeps the memory doubled.
const AMAZING: Copied = Copied { size: 0x314, starts: &[0x18, 0x640, 0xC68], copies: &[0, 0x314, 0x8000, 0x8314], good: mirror_good, seal: mirror_seal };

/// The sum of what follows, everything in it turned around, and less than nothing by as much.
fn mirror_sum(s: &[u8]) -> [u8; 6] {
    let sum = s[6..].chunks_exact(2).fold(0u16, |n, w| n.wrapping_add(u16::from_le_bytes([w[0], w[1]])));
    let [a, b, c] = [sum, !sum, sum.wrapping_neg()].map(u16::to_le_bytes);
    [a[0], a[1], b[0], b[1], c[0], c[1]]
}

fn mirror_good(s: &[u8]) -> bool {
    s.starts_with(&mirror_sum(s))
}

fn mirror_seal(s: &mut [u8]) {
    let sum = mirror_sum(s);
    put(s, 0, &sum);
}

const DREAM: Copied = Copied { size: 0x100, starts: &[0x200, 0x400, 0x600], copies: &[0, 0x100, 0x8000, 0x8100], good: |s| dream_sum_at(s).is_some(), seal: |_| {} };

fn dream_sum(s: &[u8], at: usize) -> u32 {
    s[..at].chunks_exact(4).fold(0x9753_8642u32, |n, w| n.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])))
}

/// Where a slot's sum is: the Japanese game has one more number in front of it.
fn dream_sum_at(s: &[u8]) -> Option<usize> {
    [0x70, 0x74].into_iter().find(|at| le32_or_0(s, *at) == dream_sum(s, *at))
}

fn dream_seal(d: &mut Vec<u8>, was: &[u8]) {
    for at in DREAM.starts.iter().flat_map(|s| DREAM.copies.iter().map(move |c| s + c)).filter(|at| at + DREAM.size <= was.len()) {
        if let Some(sum_at) = dream_sum_at(&was[at..at + DREAM.size]) {
            let sum = dream_sum(&d[at..], sum_at);
            put(d, at + sum_at, &sum.to_le_bytes());
        }
    }
    copied_seal(d, was, &DREAM);
}

/// A Battle Network save starts here. The whole of it is mixed with one byte of a number inside.
const NETWORK: usize = 0x100;

/// Which Battle Network save it is: its length, where the number it is mixed with, its name and
/// its sum are, what the sum starts at, and where the second copy of the money is.
struct Network {
    size: usize,
    mask: usize,
    sum: usize,
    first: u32,
    money: usize,
    second: usize,
}

fn network(d: &[u8]) -> Option<Network> {
    let name = |at: usize, mask: usize| {
        let mask = d.get(NETWORK + mask)?;
        Some(d.get(NETWORK + at..NETWORK + at + 20)?.iter().map(|b| b ^ mask).collect::<Vec<u8>>())
    };
    if let Some(name) = name(0x29E0, 0x1A34).filter(|n| n.starts_with(b"REXE5TO")) {
        let first = if name[7] == b'B' { 0x72 } else { 0x18 };
        return Some(Network { size: 0x7C14, mask: 0x1A34, sum: 0x29DC, first, money: 0x299C, second: 0x60CC });
    }
    let name = name(0x1C70, 0x1064).filter(|n| n.starts_with(b"REXE6 "))?;
    let second = if name.ends_with(b"JP") { 0x4FE8 } else { 0x5028 };
    Some(Network { size: 0x6710, mask: 0x1064, sum: 0x1C6C, first: if name[6] == b'G' { 0x72 } else { 0x18 }, money: 0x1BDC, second })
}

impl Network {
    fn read(&self, d: &[u8], at: usize) -> u32 {
        le32_or_0(d, NETWORK + at) ^ u32::from_le_bytes([d[NETWORK + self.mask]; 4])
    }

    fn write(&self, d: &mut [u8], at: usize, v: u32) {
        let v = v ^ u32::from_le_bytes([d[NETWORK + self.mask]; 4]);
        put(d, NETWORK + at, &v.to_le_bytes());
    }

    /// The number the save is mixed with and the sum itself count as they are, and not at all.
    fn total(&self, d: &[u8]) -> u32 {
        let mask = d[NETWORK + self.mask];
        let own = |i: usize| (self.mask..self.mask + 4).contains(&i);
        let part = d[NETWORK..NETWORK + self.size].iter().enumerate().filter(|(i, _)| !(self.sum..self.sum + 4).contains(i));
        part.fold(self.first, |n, (i, b)| n.wrapping_add(u32::from(if own(i) { *b } else { b ^ mask })))
    }
}

/// The networks' game, when everything in it is right.
fn good_network(key: &str, d: &[u8]) -> bool {
    d.len() >= 0x8000 && network(d).is_some_and(|n| (n.size == 0x7C14) == (key == "bn5") && n.read(d, n.sum) == n.total(d))
}

/// New Super Mario Bros. U: the slots of both games in one row, then those saved in between.
const WORLDS_U: usize = 0x10;

fn slot_u(key: &str) -> usize {
    if key == "nsmbu" { 0x204 } else { 0x208 }
}

const SLOTS_WII: usize = 0x6A0;
const SLOT_WII: usize = 0x980;

/// A slot with a CRC-32 of all of it at its end.
fn crc_good(s: &[u8]) -> bool {
    be32_or_0(s, s.len() - 4) == crate::fmt::crc32(&s[..s.len() - 4])
}

fn crc_seal(s: &mut [u8]) {
    let at = s.len() - 4;
    let sum = crate::fmt::crc32(&s[..at]);
    put(s, at, &sum.to_be_bytes());
}

pub fn slots(key: &str, d: &[u8]) -> Vec<(String, usize)> {
    match key {
        "kam" => copied_slots(d, &AMAZING, |s| s[0xA8..].iter().any(|b| *b != 0)),
        // A slot in use has its own number, an empty one the same filler everywhere.
        "kndl" if d.starts_with(b"AGB  KIRBY") => copied_slots(d, &DREAM, |s| le32_or_0(s, 4) < 3),
        "bn5" | "bn6" if good_network(key, d) => vec![("Value".to_string(), NETWORK)],
        "nsmbu" | "nsmbd" if d.starts_with(b"RPSD") => {
            let size = slot_u(key);
            let slot = |i: usize| d.get(WORLDS_U + i * size..WORLDS_U + (i + 1) * size);
            if !(0..12).all(|i| slot(i).is_some_and(crc_good)) {
                return vec![];
            }
            (0..6).filter(|i| slot(*i).is_some_and(|s| s[..size - 4].iter().any(|b| *b != 0))).map(|i| (format!("Slot {}", i + 1), WORLDS_U + i * size)).collect()
        }
        "nsmbw" if d.len() == SLOTS_WII + 6 * SLOT_WII && d.starts_with(b"SMN") => {
            let slot = |i: usize| &d[SLOTS_WII + i * SLOT_WII..SLOTS_WII + (i + 1) * SLOT_WII];
            // Nobody plays in a slot whose first flag is on.
            (0..3).filter(|i| crc_good(slot(*i)) && slot(*i)[2] & 1 == 0).map(|i| (format!("Slot {}", i + 1), SLOTS_WII + i * SLOT_WII)).collect()
        }
        _ => super::playstation::slots(key, d),
    }
}

/// Shows what isn't a plain number (see `more::value`).
pub fn value(b: &mut Builder, r: &Row, path: &[&str], at: usize, d: &[u8]) -> bool {
    if r.kind != "network" {
        return super::playstation::value(b, r, path, at, d);
    }
    let Some(n) = network(d) else { return true };
    // More than fits in the game stays until it's changed.
    let v = i64::from(n.read(d, at - NETWORK));
    b.count(path, v, r.lo, r.hi.max(v), format!("network:{at}"));
    true
}

/// Writes what isn't a plain number (see `value`).
pub fn change(d: &mut [u8], kind: &str, at: usize, value: &str) -> Option<Result<(), String>> {
    if kind != "network" {
        return None;
    }
    let (Ok(v), Some(n)) = (value.parse::<u32>(), network(d)) else { return Some(Err(problem!(Whole).to_string())) };
    let at = at - NETWORK;
    // The game keeps the number again, mixed with one of its own that stays the same.
    let second = n.second + 2 * (at - n.money);
    let had = n.read(d, at);
    let kept = n.read(d, second);
    n.write(d, at, v);
    n.write(d, second, kept ^ had ^ v);
    let sum = n.total(d);
    n.write(d, n.sum, sum);
    Some(Ok(()))
}

/// The step that makes a game's own checks again after an edit.
pub fn seal_of(key: &str) -> Option<Checksum> {
    Some(match key {
        "kam" => Checksum::Against(|d, was| copied_seal(d, was, &AMAZING)),
        "kndl" => Checksum::Against(dream_seal),
        "bn5" | "bn6" => Checksum::Against(|d, was| {
            // Where an emulator keeps the memory doubled, both halves stay the same.
            if d.len() == 0x1_0000 && was[..0x8000] == was[0x8000..] {
                d.copy_within(..0x8000, 0x8000);
            }
        }),
        "nsmbu" => Checksum::Touched(|d, _| d[WORLDS_U..].chunks_exact_mut(slot_u("nsmbu")).take(6).for_each(crc_seal)),
        "nsmbd" => Checksum::Touched(|d, _| d[WORLDS_U..].chunks_exact_mut(slot_u("nsmbd")).take(6).for_each(crc_seal)),
        "nsmbw" => Checksum::Against(|d, was| {
            // A slot that was damaged before stays as it is.
            for (slot, had) in d[SLOTS_WII..].chunks_exact_mut(SLOT_WII).zip(was[SLOTS_WII..].chunks_exact(SLOT_WII)) {
                if slot != had {
                    crc_seal(slot);
                }
            }
        }),
        _ => return super::playstation::seal_of(key),
    })
}

/// A small save of a game with one slot in use, for the tests of the parent modules.
#[cfg(any(test, feature = "testing"))]
pub fn sample(key: &str) -> Vec<u8> {
    if super::playstation::seal_of(key).is_some() {
        return super::playstation::sample(key);
    }
    let double = |d: &mut Vec<u8>, c: &Copied| {
        for start in c.starts {
            for copy in &c.copies[1..] {
                d.copy_within(*start..start + c.size, start + copy);
            }
        }
    };
    match key {
        "kam" => {
            let mut d = vec![0; 0x1_0000];
            put(&mut d, 0x18 + 0xA8, &[5, 0x80, 1, 0]);
            put(&mut d, 0x18 + 0x306, &[2]);
            for start in AMAZING.starts {
                mirror_seal(&mut d[*start..start + AMAZING.size]);
            }
            double(&mut d, &AMAZING);
            d
        }
        "kndl" => {
            let mut d = vec![0; 0x1_0000];
            put(&mut d, 0, b"AGB  KIRBY");
            for (i, start) in DREAM.starts.iter().enumerate() {
                put(&mut d, *start, &[0x99; 4]);
                if i > 0 {
                    put(&mut d, start + 4, &[0x99; 0x68]);
                }
                let at = if i == 1 { 0x74 } else { 0x70 };
                let sum = dream_sum(&d[*start..], at);
                put(&mut d, start + at, &sum.to_le_bytes());
            }
            double(&mut d, &DREAM);
            d
        }
        "bn5" | "bn6" => {
            let mut d = vec![0x5A; 0x1_0000];
            let (name, at, mask): (&[u8], usize, usize) = if key == "bn5" { (b"REXE5TOB 20041006 US", 0x29E0, 0x1A34) } else { (b"REXE6 F 20060110a US", 0x1C70, 0x1064) };
            put(&mut d, NETWORK + mask, &[0x5A, 1, 2, 3]);
            put(&mut d, NETWORK + at, &name.iter().map(|b| b ^ 0x5A).collect::<Vec<u8>>());
            let n = network(&d).unwrap();
            for (i, v) in [500, 7].into_iter().enumerate() {
                n.write(&mut d, n.money + i * 4, v);
                n.write(&mut d, n.second + i * 8, v ^ 0x0805_1234);
            }
            let sum = n.total(&d);
            n.write(&mut d, n.sum, sum);
            d.copy_within(..0x8000, 0x8000);
            d
        }
        "nsmbu" | "nsmbd" => {
            let size = slot_u(key);
            let mut d = vec![0; WORLDS_U + 12 * size];
            put(&mut d, 0, b"RPSD");
            put(&mut d, WORLDS_U, &[1, 1, 0x34]);
            put(&mut d, WORLDS_U + 0xC, &[5; 5]);
            d[WORLDS_U..].chunks_exact_mut(size).for_each(crc_seal);
            d
        }
        _ => {
            let mut d = vec![0; SLOTS_WII + 6 * SLOT_WII];
            put(&mut d, 0, b"SMNP");
            for i in 0..6 {
                put(&mut d, SLOTS_WII + i * SLOT_WII, &[14, 0, u8::from(i > 0)]);
            }
            put(&mut d, SLOTS_WII + 0x22, &[5; 4]);
            d[SLOTS_WII..].chunks_exact_mut(SLOT_WII).for_each(crc_seal);
            d
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::classics::parse;

    #[test]
    fn both_copies_of_the_money_change_together() {
        for key in ["bn5", "bn6"] {
            let d = sample(key);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.view.pointer("/Status/Zenny/Value"), Some(&500.into()));
            doc.set("/Status/Zenny/Value", 999_999.into()).unwrap();
            let new = doc.to_bytes().unwrap();
            let n = network(&new).unwrap();
            assert_eq!(n.read(&new, n.second) ^ 999_999, 0x0805_1234);
            assert_eq!(n.read(&new, n.sum), n.total(&new));
            assert_eq!(new[..0x8000], new[0x8000..]);
        }
    }

    #[test]
    fn every_copy_of_a_kirby_slot_stays_the_same() {
        for (key, path, c) in [("kam", "/Status/Vitality/Slot 1", &AMAZING), ("kndl", "/Status/Completion/Slot 1", &DREAM)] {
            let mut doc = parse(&sample(key)).unwrap();
            doc.set(path, 4.into()).unwrap();
            let new = doc.to_bytes().unwrap();
            let slot = |copy: &usize| &new[c.starts[0] + copy..c.starts[0] + copy + c.size];
            assert!((c.good)(slot(&0)), "{key}");
            assert!(c.copies.iter().all(|copy| slot(copy) == slot(&0)), "{key}");
        }
    }
}
