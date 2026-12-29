//! Plants vs. Zombies: Replanted (`0.pb.dat`, one per profile). The file is raw deflate. Inside are a
//! marker, a version, the size of the data and the size with this head, then the profile's fields one
//! after the other. Field order from pvz-replanted-save by rh33t (MIT).

use super::super::bytes::{le32_or_0, size_at, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::super::zlib::{deflate, inflate_up_to};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Plants vs. Zombies: Replanted profile";
const MARK: [u8; 4] = [0x41, 0x22, 0x51, 0x13];
const VERSION: u32 = 3;
const HEAD: usize = 16;
const BIGGEST: usize = 1 << 20;
const PLANT: usize = 80;
/// The first game's cap is $999,990 and this one still counts in tens.
const MOST_MONEY: i64 = 99_999;

/// What Crazy Dave sells once, by its place in the list of purchases.
const SHOP: [(&str, usize); 17] = [
    ("Gatling Pea", 0),
    ("Twin Sunflower", 1),
    ("Gloom-shroom", 2),
    ("Cattail", 3),
    ("Winter Melon", 4),
    ("Gold Magnet", 5),
    ("Spikerock", 6),
    ("Cob Cannon", 7),
    ("Imitater", 8),
    ("Golden Watering Can", 13),
    ("Phonograph", 16),
    ("Gardening Glove", 17),
    ("Mushroom Garden", 18),
    ("Wheel Barrow", 19),
    ("Pool Cleaner", 22),
    ("Roof Cleaner", 23),
    ("Aquarium Garden", 25),
];
const SEED_SLOTS: usize = 21;
const RAKE: usize = 24;

/// Where the parts of a profile start.
struct Places {
    /// `id`, `level`, … (32-bit numbers).
    numbers: usize,
    /// `stinkyPosX`, … (32-bit numbers).
    flags: usize,
    purchases: usize,
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let d = inflate_up_to(d, BIGGEST)?;
    let sizes = [u32_at(&d, 8)? as usize + HEAD, u32_at(&d, 12)? as usize];
    (d.starts_with(&MARK) && u32_at(&d, 4) == Some(VERSION) && sizes == [d.len(); 2]).then_some(d)
}

fn places(d: &[u8]) -> Option<Places> {
    let list = |at: usize, size: usize| Some(at + 4 + size_at(d, at).filter(|n| *n < BIGGEST)? * size);
    let mut at = list(list(HEAD, 1)?, 1)?;
    let numbers = at + 8;
    let flags = numbers + 11 * 4 + 8;
    // 14 numbers and 19 single bytes, then the achievements earned and shown, and the level records.
    at = list(list(list(flags + 14 * 4 + 19, 1)?, 1)?, 4)?;
    let purchases = at + 4;
    if size_at(d, at)? <= SHOP[SHOP.len() - 1].1 {
        return None;
    }
    at = list(list(at, 4)?, 4)?;
    for _ in 0..4 {
        at = list(at, 1)?;
    }
    (list(at, PLANT)? == d.len()).then_some(Places { numbers, flags, purchases })
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some_and(|d| places(&d).is_some())
}

fn tick(b: &mut Builder, path: &[&str], at: usize) {
    if le32_or_0(b.d, at) <= 1 {
        b.field(path, at, Kind::B32);
    }
}

fn upto(b: &mut Builder, path: &[&str], at: usize, most: i64) {
    b.ranged(path, at, Kind::U32, 0, most.max(le32_or_0(b.d, at).into()));
}

pub fn parse(outer: &[u8]) -> Result<TreeDoc, String> {
    let d = unpack(outer).ok_or(ODD)?;
    let p = places(&d).ok_or(ODD)?;
    let mut b = Builder::new(&d);
    let level = p.numbers + 4;
    if (1..=50).contains(&le32_or_0(&d, level)) {
        b.ranged(&["Adventure", "Current level (1–50)"], level, Kind::U32, 1, 50);
    }
    upto(&mut b, &["Adventure", "Money (the game shows this × 10)"], p.numbers + 12, MOST_MONEY);
    b.info(&["Adventure", "Times completed"], le32_or_0(&d, p.numbers + 16));
    tick(&mut b, &["Adventure", tx("Mini-games unlocked")], p.flags + 8);
    tick(&mut b, &["Adventure", tx("Puzzle mode unlocked")], p.flags + 12);
    tick(&mut b, &["Adventure", tx("Survival mode unlocked")], p.flags + 32);
    b.info(&["Adventure", tx("Zen Garden plants")], le32_or_0(&d, p.flags + 52));
    for (name, i) in SHOP {
        tick(&mut b, &["Shop", name], p.purchases + 4 * i);
    }
    upto(&mut b, &["Shop", "Seed slot upgrades"], p.purchases + 4 * SEED_SLOTS, 4);
    upto(&mut b, &["Shop", "Garden rake uses"], p.purchases + 4 * RAKE, 3);
    b.inside(outer, |_, d| deflate(d, 6));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = MARK.to_vec();
        let words = |d: &mut Vec<u8>, w: &[u32]| d.extend(w.iter().flat_map(|w| w.to_le_bytes()));
        words(&mut d, &[VERSION, 0, 0, 4]);
        d.extend(b"Dave");
        words(&mut d, &[36]);
        d.extend([b'a'; 36]);
        words(&mut d, &[0, 0, 0, 24, 1, 910, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        words(&mut d, &[0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]);
        d.extend([0; 19]);
        for (n, size) in [(37, 1), (37, 1), (100, 4)] {
            words(&mut d, &[n]);
            d.resize(d.len() + n as usize * size, 0);
        }
        words(&mut d, &[80]);
        let shop = d.len();
        d.resize(shop + 320, 0);
        d[shop + 4 * SEED_SLOTS] = 1;
        d[shop + 4] = 1;
        for (n, size) in [(1, 4), (20, 1), (12, 1), (11, 1), (40, 1), (200, PLANT)] {
            words(&mut d, &[n]);
            d.resize(d.len() + n as usize * size, 0);
        }
        let n = d.len() as u32;
        d[8..12].copy_from_slice(&(n - 16).to_le_bytes());
        d[12..16].copy_from_slice(&n.to_le_bytes());
        deflate(&d, 6)
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Adventure"]["Current level (1–50)"], 24);
        assert_eq!(doc.view["Adventure"]["Money (the game shows this × 10)"], 910);
        assert_eq!(doc.view["Adventure"]["Mini-games unlocked"], true);
        assert_eq!(doc.view["Adventure"]["Zen Garden plants"], 2);
        assert_eq!(doc.view["Shop"]["Twin Sunflower"], true);
        assert_eq!(doc.view["Shop"]["Seed slot upgrades"], 1);
        doc.set("/Shop/Cob Cannon", true.into()).unwrap();
        doc.set("/Adventure/Money (the game shows this × 10)", MOST_MONEY.into()).unwrap();
        assert!(doc.set("/Adventure/Money (the game shows this × 10)", (MOST_MONEY + 1).into()).is_err());
        assert!(doc.set("/Adventure/Current level (1–50)", 51.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let (was, now) = (unpack(&d).unwrap(), unpack(&out).unwrap());
        assert_eq!(was.iter().zip(&now).filter(|(a, b)| a != b).count(), 4);
    }

    #[test]
    fn other_files_stay_out() {
        let mut d = unpack(&sample()).unwrap();
        assert!(!looks(&d));
        assert!(!looks(&deflate(&d[..d.len() - 1], 6)));
        d[4] = 9;
        assert!(!looks(&deflate(&d, 6)));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("0.pb.dat", &sample(), 20);
    }
}
