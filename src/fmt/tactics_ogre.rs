//! Tactics Ogre: Reborn saves on PC (`GAME-nnnnnnnn.SAV`): a head of 60 bytes that starts with
//! `SAVEDATA`, then blocks. Each block has a head of 84 bytes (tag, 0, 3, size, size with head and
//! padding, MD5 of the plain bytes) and is scrambled: two repeating tables are laid over it and the
//! whole is turned by two bits. The main block holds the order, its units and its stock.
//!
//! The layout of the main block, the limits and the names are from tor-reborn-save-editor
//! (GPL-3.0); the two tables are from Gibbed.Reborn by Rick (zlib licence).

use super::bytes::{le32_or_0, size_at, u16_at};
use super::fields::{unique, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use md5::{Digest, Md5};

pub const KIND: &str = "Tactics Ogre: Reborn save";

const SIGNATURE: [u8; 16] = *b"SAVEDATA\xB2\xFB\x45\xA7\x01\xE5\xA0\xDC";
const HEAD: usize = 60;
const BLOCK_HEAD: usize = 84;
const MAIN: u32 = 0x1000_0001;
const LARGEST: usize = 8 << 20;

const TABLE_A: [u8; 60] = [
    0xB0, 0xBC, 0x6D, 0x19, 0xE5, 0x14, 0xB6, 0xEA, 0xF4, 0xCB, 0x16, 0xB1, 0x7D, 0xE5, 0x7F, 0xB5, 0x0B, 0x7C, 0x5E, 0xC4, 0x2D, 0x4F, 0x31, 0x99, 0x67, 0x98, 0x19, 0xE8, 0x28, 0x58, 0xDE, 0xC9, 0xC1, 0x9B, 0xC9, 0x83,
    0x34, 0xC4, 0x64, 0x85, 0x36, 0xFA, 0x0E, 0xDE, 0xFB, 0xE7, 0x68, 0x99, 0x71, 0x32, 0x34, 0x36, 0xE5, 0x01, 0x7D, 0x63, 0x5C, 0x81, 0x77, 0x7C,
];
const TABLE_B: [u8; 68] = [
    0xC6, 0x53, 0x98, 0xED, 0xD0, 0xAA, 0xE0, 0x1B, 0x43, 0x31, 0x16, 0x32, 0xCE, 0x0D, 0x52, 0x57, 0x7B, 0x72, 0x0F, 0xFB, 0xB7, 0xA9, 0xC6, 0xF1, 0xF1, 0x72, 0x2C, 0x89, 0x5F, 0xB2, 0x1B, 0xFA, 0xA8, 0xDB, 0xE3, 0xE2,
    0x41, 0xB5, 0xBE, 0xC9, 0x5D, 0xAE, 0xC6, 0x21, 0xE4, 0xD2, 0x88, 0x74, 0x97, 0x26, 0x4F, 0x87, 0x7A, 0xF0, 0x69, 0x7A, 0xB7, 0x7E, 0x15, 0x09, 0xBA, 0x55, 0xAD, 0xCA, 0xB1, 0x60, 0x34, 0x76,
];

/// The parts of the main block: a chain of (tag, size) from 64 on, always these eight first.
const PARTS: [(u32, usize); 8] = [(0, 317_101), (1, 42_459), (2, 23_671), (4, 12), (8, 84), (9, 79), (10, 254), (12, 20)];
const NORMAL: usize = 383_896;

const GOTH: usize = 0x50;
const NAME: usize = 0x54;
const UNITS: usize = 0xC6;
const UNIT: usize = 0x7B5;
const UNIT_SLOTS: usize = 100;
const EQUIPMENT: usize = 0x32C83;
const ITEMS: usize = 0x33275;
const UNION_LEVEL: usize = 0x4DB2D;
const REWINDS: usize = 0x4DB2E;
const MOST_HELD: i64 = 999;
const TOP_LEVEL: i64 = 50;
const FACTIONS: [&str; 7] = ["Walister", "Galgastan", "Bakram", "Xenobia", "Lodis", "Bolmocca", "Balboede"];
const REPUTATION: usize = 0x5D985;
const STATS: [&str; 10] = ["HP", "MP", "STR", "VIT", "DEX", "AGI", "AVD", "INT", "MND", "RES"];

fn overlay(d: &mut [u8], table: &[u8], start: usize) {
    let whole = d.len() & !3;
    let first = start * 4 % table.len();
    for (b, k) in d[..whole].iter_mut().zip(table.iter().cycle().skip(first)) {
        *b ^= k;
    }
}

fn tables(d: &mut [u8], sum: &[u8]) {
    let start = sum.iter().map(|b| usize::from(*b)).sum::<usize>() + 3;
    overlay(d, &TABLE_B, start & 0xFF);
    overlay(d, &TABLE_A, 4);
}

fn plain(d: &[u8], sum: &[u8]) -> Vec<u8> {
    let n = d.len();
    let mut out: Vec<u8> = (0..n).map(|i| d[i] << 2 | d[(i + 1) % n] >> 6).collect();
    tables(&mut out, sum);
    out
}

fn scrambled(d: &[u8], sum: &[u8]) -> Vec<u8> {
    let mut d = d.to_vec();
    tables(&mut d, sum);
    let n = d.len();
    (0..n).map(|i| d[i] >> 2 | d[(i + n - 1) % n] << 6).collect()
}

/// Where the main block's bytes are.
fn main_at(d: &[u8]) -> Option<(usize, usize)> {
    let mut at = HEAD;
    for _ in 0..size_at(d, 16).filter(|n| (1..=16).contains(n))? {
        let (size, whole) = (size_at(d, at + 12)?, size_at(d, at + 16)?);
        if size == 0 || size > LARGEST || whole != (BLOCK_HEAD + size + 3) & !3 || at + whole > d.len() {
            return None;
        }
        if le32_or_0(d, at) == MAIN {
            return Some((at, size));
        }
        at += whole;
    }
    None
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let (at, size) = main_at(d)?;
    let sum = &d[at + 20..at + 36];
    let main = plain(&d[at + BLOCK_HEAD..at + BLOCK_HEAD + size], sum);
    (Md5::digest(&main)[..] == *sum).then_some(main)
}

fn put_back(outer: &[u8], main: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    let Some((at, size)) = main_at(outer).filter(|(_, size)| *size == main.len()) else { return vec![] };
    let sum = Md5::digest(main);
    out[at + 20..at + 36].copy_from_slice(&sum);
    out[at + BLOCK_HEAD..at + BLOCK_HEAD + size].copy_from_slice(&scrambled(main, &sum));
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&SIGNATURE) && main_at(d).is_some_and(|(_, size)| size >= NORMAL)
}

fn is_normal(d: &[u8]) -> bool {
    let mut at = 64;
    PARTS.iter().all(|(tag, size)| {
        let here = le32_or_0(d, at) == *tag && size_at(d, at + 4) == Some(*size) && d.len() >= at + 16;
        at += 16 + size.next_multiple_of(4);
        here
    })
}

fn text(d: &[u8]) -> String {
    let end = d.iter().position(|b| *b == 0).unwrap_or(d.len());
    String::from_utf8_lossy(&d[..end]).trim().to_string()
}

fn names(list: &'static str) -> impl Iterator<Item = (usize, &'static str)> {
    list.lines().filter_map(|l| l.split_once('\t')).filter_map(|(id, name)| Some((id.parse().ok()?, name)))
}

/// Which list of the screen an item goes on; the rest (recipe books, and items that only the game
/// itself uses) are left out.
fn group(id: usize) -> Option<&'static str> {
    Some(match id {
        1000..=1099 | 1123..=1149 => "Consumables",
        1151..=1413 => "Magic and finishers",
        1416..=1462 => "Marks",
        1463..=1548 => "Materials",
        1604..=1629 => "Charms",
        _ => return None,
    })
}

fn stock(b: &mut Builder, list: &str, name: &str, at: usize, least: i64) {
    let held = u16_at(b.d, at).unwrap_or(0).into();
    if (least..=MOST_HELD).contains(&held) {
        b.ranged(&[list, name], at, Kind::U16, least, MOST_HELD);
    } else {
        b.info(&[list, name], held);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Tactics Ogre: Reborn save").into());
    }
    let main = unpack(d).ok_or(problem!(Checksum, "This Tactics Ogre: Reborn save is damaged (its checksum is wrong)"))?;
    if !is_normal(&main) {
        return Err(problem!(Layout, "This Tactics Ogre: Reborn save has a layout that is not known").into());
    }
    let m = &main[..];
    let mut b = Builder::new(m);
    b.info(&["Order", "Name"], text(&m[NAME..NAME + 33]));
    b.ranged(&["Order", "Goth"], GOTH, Kind::U32, 0, OPEN);
    // A save made in a battle keeps the battle behind the normal parts.
    let resting = main.len() == NORMAL;
    if resting {
        b.ranged(&["Order", "Union level"], UNION_LEVEL, Kind::U8, 1, TOP_LEVEL);
        b.ranged(&["Order", "Chariot Tarot turns"], REWINDS, Kind::U8, 1, TOP_LEVEL);
        for (i, name) in FACTIONS.iter().enumerate() {
            b.ranged(&["Reputation", name], REPUTATION + i, Kind::U8, 0, 100);
        }
    }
    let classes: std::collections::HashMap<usize, &str> = names(include_str!("data/tactics-ogre-classes.txt")).collect();
    let (mut seen, mut worn) = (vec![], std::collections::HashMap::<usize, i64>::new());
    for slot in 0..UNIT_SLOTS {
        let at = UNITS + slot * UNIT;
        if m[at] == 0 {
            continue;
        }
        let name = unique(&mut seen, &text(&m[at + 1..at + 38]));
        let class = usize::from(m[at + 0x88]);
        b.info(&["Units", &name, "Class"], classes.get(&class).map_or_else(|| class.to_string(), |c| c.to_string()));
        let level = ["Units", &name, "Level"];
        if (1..=TOP_LEVEL).contains(&i64::from(m[at + 0x89])) {
            b.ranged(&level, at + 0x89, Kind::U8, 1, TOP_LEVEL);
            b.mirror_as(&level, at + 0x156, Kind::U16);
        } else {
            b.info(&level, m[at + 0x89]);
        }
        b.ranged(&["Units", &name, "Loyalty"], at + 0x84, Kind::U8, 0, 100);
        for (i, stat) in STATS.iter().enumerate() {
            b.info(&["Units", &name, stat], u16_at(m, at + 0x158 + 2 * i).unwrap_or(0));
        }
        for i in 0..7 {
            *worn.entry(u16_at(m, at + 0x93 + 2 * i).unwrap_or(0).into()).or_default() += 1;
        }
    }
    b.info(&["Order", "Units"], seen.len());
    if resting {
        for (id, name) in names(crate::packed_text!("fmt/data/tactics-ogre-items.txt")) {
            if let Some(list) = group(id) {
                stock(&mut b, list, name, ITEMS + 2 * (id - 1000), 0);
            }
        }
        // The stock counts the pieces that units wear.
        for (id, name) in names(crate::packed_text!("fmt/data/tactics-ogre-equipment.txt")).filter(|(id, _)| *id < 0x262) {
            stock(&mut b, "Equipment", name, EQUIPMENT + 2 * id, worn.get(&id).copied().unwrap_or(0));
        }
    }
    b.inside(d, put_back);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut m = vec![0; NORMAL];
        let mut at = 64;
        for (tag, size) in PARTS {
            m[at..at + 4].copy_from_slice(&tag.to_le_bytes());
            m[at + 4..at + 8].copy_from_slice(&(size as u32).to_le_bytes());
            at += 16 + size.next_multiple_of(4);
        }
        m[GOTH..GOTH + 4].copy_from_slice(&30_000u32.to_le_bytes());
        m[NAME..NAME + 5].copy_from_slice(b"Order");
        (m[UNION_LEVEL], m[REWINDS]) = (5, 10);
        for (slot, name) in [&b"Denam"[..], b"Canopus"].iter().enumerate() {
            let u = UNITS + slot * UNIT;
            m[u] = 1;
            m[u + 1..u + 1 + name.len()].copy_from_slice(name);
            (m[u + 0x84], m[u + 0x88], m[u + 0x89], m[u + 0x156]) = (90, 1, 7, 7);
            m[u + 0x93] = 5;
        }
        m[EQUIPMENT + 10] = 3;
        m[ITEMS] = 11;
        let sum = Md5::digest(&m);
        let mut d = SIGNATURE.to_vec();
        d.extend(1u32.to_le_bytes());
        d.resize(HEAD, 0);
        for n in [MAIN, 0, 3, NORMAL as u32, (NORMAL + BLOCK_HEAD) as u32] {
            d.extend(n.to_le_bytes());
        }
        d.extend(sum);
        d.resize(HEAD + BLOCK_HEAD, 0);
        d.extend(scrambled(&m, &sum));
        d
    }

    #[test]
    fn the_order_and_its_units_are_changed() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Order"]["Goth"], 30_000);
        assert_eq!(doc.view["Units"]["Denam"]["Class"], "Warrior");
        assert_eq!(doc.view["Consumables"]["Mend Leaf"], 11);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Units/Canopus/Level", 51.into()).is_err());
        // Two units wear them.
        assert!(doc.set("/Equipment/Iron Claws", 1.into()).is_err());
        doc.set("/Units/Canopus/Level", 50.into()).unwrap();
        doc.set("/Materials/Iron Ore", 999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(unpack(&out).unwrap()[UNITS + UNIT + 0x156], 50);
    }

    #[test]
    fn a_damaged_save_is_refused() {
        let d = sample();
        for at in (0..HEAD + BLOCK_HEAD).chain((200..d.len()).step_by(40_009)) {
            let _ = parse(&d[..at]);
            let mut bad = d.clone();
            bad[at] ^= 0xFF;
            let _ = parse(&bad);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
