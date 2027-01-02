//! Test Drive Unlimited 2 profiles on PC (`PLAYERSAVE/DATA`): a scrambled file with a foot of
//! `##`, an id of 8 bytes, `DATA`, `##` and the length of that name. The scrambling is DES in CBC
//! mode without its first and last permutation; the key is worked out from the file's name and 16
//! bits of the profile name's CRC-32, which are not in the file but can be found by trying them
//! all. Below it are the sizes and pieces of 4096 bytes, each with a changed SHA-1 behind it, and
//! in them a table of named values ("XMBF").
//!
//! The scrambling, the checksum and the table are as published by tdu2savedecryptor
//! (TDU2SaveUnlock contributors, MIT).

use super::bytes::{be32, le32, le32_or_0, put32, size_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use std::sync::OnceLock;

pub const KIND: &str = "Test Drive Unlimited 2 save";

const NAME: &[u8] = b"DATA";
const FOOT: usize = 13 + NAME.len();
const PIECE: usize = 4096;
const SUM: usize = 24;
const MOST_IN_LIST: usize = 10_000;
const LARGEST: usize = 16 << 20;

/// The keys that the six rounds start from, 56 bits each.
const KEYS: [u64; 6] = [0xA0_534D_D825_C396, 0xAC_1E9E_81A8_C300, 0x8F_A325_80E2_88FC, 0x68_5195_C4ED_F89C, 0xD3_7BB7_4C69_D5A6, 0x5E_7A71_CC43_4E5E];

/// The tables of DES, by the six bits that go in.
const BOXES: [&[u8; 64]; 8] = [
    b"e04fd7142ef2bd813aa66ccb599503784f1ce882d46921b7f5cb937e3aa0560d",
    b"f31d84e76fb2384e9c7021dac6095ba50de87ab1a34fd4125b86c76c90352ef9",
    b"ad0790e96334f65a12d8c57ebc4b2f81d16a4d9086f93807b41f2ec35ba5e27c",
    b"7dd8eb35066f90a31427825cb1ca4ef9a36f9006cab17dd8f91435eb5c27824e",
    b"2ecb421c74a7bd6185503ffad309e8964b281cb7a1de728df69fc0596a3405e3",
    b"ca1fa4f2972c698506d13d4ee07b53b894e3f25c2985cf3a7b0e41a716d0b86d",
    b"4db02be7f40981da3ec3957c52af6816164bbdd8c1347ae7a9f5608f0e52932c",
    b"d12f8d486af3b714ac9536eb500ec97272b14e1794cae82d0f6ca9d0f335568b",
];
const MIX: [u32; 32] = [16, 7, 20, 21, 29, 12, 28, 17, 1, 15, 23, 26, 5, 18, 31, 10, 2, 8, 24, 14, 32, 27, 3, 9, 19, 13, 30, 6, 22, 11, 4, 25];
const PICK: [u32; 48] = [
    13, 16, 10, 23, 0, 4, 2, 27, 14, 5, 20, 9, 22, 18, 11, 3, 25, 7, 15, 6, 26, 19, 12, 1, 40, 51, 30, 36, 46, 54, 29, 39, 50, 44, 32, 47, 43, 48, 38, 55, 33, 52, 45, 41, 49, 35, 28, 31,
];
const TURNS: [u32; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];

type Rounds = [[u8; 8]; 16];

/// The tables with the mixing done.
fn boxes() -> &'static [[u32; 64]; 8] {
    static B: OnceLock<[[u32; 64]; 8]> = OnceLock::new();
    B.get_or_init(|| {
        std::array::from_fn(|n| {
            std::array::from_fn(|i| {
                let v = (BOXES[n][i] as char).to_digit(16).unwrap_or(0) << (28 - 4 * n);
                MIX.iter().enumerate().fold(0, |out, (to, from)| out | (v >> (32 - from) & 1) << (31 - to))
            })
        })
    })
}

fn rounds(key: u64) -> Rounds {
    const HALF: u64 = (1 << 28) - 1;
    let (mut c, mut d) = (key >> 28 & HALF, key & HALF);
    let mut out = [[0; 8]; 16];
    for (round, turn) in out.iter_mut().zip(TURNS) {
        c = (c << turn | c >> (28 - turn)) & HALF;
        d = (d << turn | d >> (28 - turn)) & HALF;
        let both = c << 28 | d;
        for (i, from) in PICK.iter().enumerate() {
            round[i / 6] |= ((both >> (55 - from) & 1) as u8) << (5 - i % 6);
        }
    }
    out
}

fn mixed(r: u32, key: &[u8; 8]) -> u32 {
    let wide = u64::from(r & 1) << 33 | u64::from(r) << 1 | u64::from(r >> 31);
    let b = boxes();
    (0..8).fold(0, |out, n| out ^ b[n][(wide >> (28 - 4 * n) & 63) as usize ^ usize::from(key[n])])
}

fn scramble(v: u64, key: &Rounds) -> u64 {
    run(v, key.iter())
}

fn plain(v: u64, key: &Rounds) -> u64 {
    run(v, key.iter().rev())
}

fn run<'a>(v: u64, key: impl Iterator<Item = &'a [u8; 8]>) -> u64 {
    let (mut l, mut r) = ((v >> 32) as u32, v as u32);
    for k in key {
        (l, r) = (r, l ^ mixed(r, k));
    }
    u64::from(r) << 32 | u64::from(l)
}

/// The key of a profile whose name's CRC-32 ends in `id`.
fn key_of(id: u16) -> Rounds {
    static START: OnceLock<[Rounds; 6]> = OnceLock::new();
    let start = START.get_or_init(|| KEYS.map(rounds));
    let mut text = b"      ".to_vec();
    text.extend(id.to_le_bytes());
    text.extend(b"PLAYERSAVE");
    text.extend(NAME);
    let mut left = text.into_iter().peekable();
    let mut v = 0u64;
    for key in start {
        // A zero ends the text for good.
        let part = std::array::from_fn(|_| left.next_if(|c| *c != 0).unwrap_or(0));
        v = scramble(v ^ u64::from_be_bytes(part), key);
    }
    rounds(v >> 8)
}

/// How long the scrambled part is for so many plain bytes.
fn scrambled_size(plain: usize) -> usize {
    let last = plain % PIECE;
    16 + plain / PIECE * (PIECE + SUM) + if last > 0 { last.next_multiple_of(8) + SUM } else { 0 }
}

fn block(d: &[u8], at: usize) -> u64 {
    u64::from(be32(d, at)) << 32 | u64::from(be32(d, at + 4))
}

/// SHA-1 that takes only the last byte of every four.
fn sum(d: &[u8]) -> [u8; 20] {
    let mut m = d.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend((d.len() as u64 * 8).to_be_bytes());
    let mut h = [0x6745_2301u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    for part in m.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = part[i * 4 + 3].into();
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i {
                0..20 => (b & c | !b & d, 0x5A82_7999),
                20..40 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..60 => (b & c | b & d | c & d, 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6u32),
            };
            let next = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, next);
        }
        for (h, v) in h.iter_mut().zip([a, b, c, d, e]) {
            *h = h.wrapping_add(v);
        }
    }
    let mut out = [0; 20];
    for (o, h) in out.chunks_exact_mut(4).zip(h) {
        o.copy_from_slice(&h.to_be_bytes());
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    let Some(end) = d.len().checked_sub(FOOT) else { return false };
    let foot = &d[end..];
    (64..LARGEST).contains(&end) && end % 8 == 0 && foot.starts_with(b"##") && foot[10..14] == *NAME && foot.ends_with(b"##\x04")
}

/// Finds the profile's id and with it the plain bytes: the sizes at the start have to fit.
fn unpack(d: &[u8]) -> Option<(u16, Vec<u8>)> {
    let body = &d[..d.len() - FOOT];
    let (first, second) = (block(body, 0), block(body, 8));
    let fits = |id: &u16| {
        let key = key_of(*id);
        // Two numbers below 2^32 take 8 bytes each, so half of both blocks is zeros.
        let size = (plain(second, &key) ^ first).to_be_bytes();
        let head = plain(first, &key) ^ u64::from(*id).swap_bytes();
        size[4..] == [0; 4] && head as u32 == 0 && scrambled_size(le32(&size, 0) as usize) == body.len()
    };
    let id = (0..=u16::MAX).find(fits)?;
    let key = key_of(id);
    let mut before = u64::from(id).swap_bytes();
    let mut m = Vec::with_capacity(body.len());
    for at in (0..body.len()).step_by(8) {
        let v = block(body, at);
        m.extend((plain(v, &key) ^ before).to_be_bytes());
        before = v;
    }
    let size = size_at(&m, 8)?;
    let mut out = Vec::with_capacity(size);
    let mut at = 16;
    while out.len() < size {
        let n = PIECE.min(size - out.len());
        let piece = m.get(at..at + n)?;
        at += n.next_multiple_of(8);
        if m.get(at..at + 20)? != sum(piece) {
            return None;
        }
        at += SUM;
        out.extend(piece);
    }
    Some((id, out))
}

fn pack(d: &[u8], id: u16) -> Vec<u8> {
    let mut m = vec![0; 16];
    let last = if d.len() % PIECE == 0 { PIECE } else { d.len() % PIECE };
    put32(&mut m, 0, last as u32);
    put32(&mut m, 8, d.len() as u32);
    for piece in d.chunks(PIECE) {
        m.extend(piece);
        m.resize(m.len().next_multiple_of(8), 0);
        m.extend(sum(piece));
        m.extend([0; 4]);
    }
    let key = key_of(id);
    let mut before = u64::from(id).swap_bytes();
    for at in (0..m.len()).step_by(8) {
        before = scramble(block(&m, at) ^ before, &key);
        m[at..at + 8].copy_from_slice(&before.to_be_bytes());
    }
    m
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some((id, old)) = unpack(outer) else { return vec![] };
    if old == inner {
        return outer.to_vec();
    }
    let mut out = pack(inner, id);
    out.extend(&outer[outer.len() - FOOT..]);
    out
}

/// The table: names, then what each type is made of, then the values.
struct Table<'a> {
    d: &'a [u8],
    names: usize,
    types: usize,
    values: usize,
}

/// A record or one value: its type and place.
#[derive(Clone, Copy)]
struct Spot {
    ty: usize,
    at: usize,
}

impl<'a> Table<'a> {
    fn new(d: &'a [u8]) -> Option<(Self, Spot)> {
        if !d.starts_with(b"XMBF\x01\x01\0\0") {
            return None;
        }
        let t = Table { d, names: size_at(d, 8)?, types: size_at(d, 12)?, values: size_at(d, 16)? };
        (t.names <= t.types && t.types <= t.values && t.values < d.len()).then_some(())?;
        let root = Spot { ty: size_at(d, 24)?, at: t.values };
        Some((t, root))
    }

    fn word(&self, i: usize) -> Option<u32> {
        let at = self.types.checked_add(i.checked_mul(4)?)?;
        (at + 4 <= self.values).then(|| le32_or_0(self.d, at))
    }

    fn size(&self, ty: usize) -> Option<usize> {
        let head = self.word(ty)?;
        Some(match head & 15 {
            0 => (head >> 15) as usize,
            1 | 2 | 6 => 1,
            3 | 7 => 2,
            4 | 8 | 10 | 12 => 4,
            5 | 9 | 11 | 13 => 8,
            _ => return None,
        })
    }

    /// The field `name` of a record, and whether it is a list.
    fn field(&self, rec: Spot, name: &str) -> Option<(Spot, bool)> {
        let head = self.word(rec.ty)?;
        let mut at = rec.at;
        for i in 0..(head >> 4 & 0x7FF) as usize {
            let (own, of) = (self.word(rec.ty + 2 + 2 * i)?, self.word(rec.ty + 3 + 2 * i)?);
            let ty = (of & 0x3FFF_FFFF) as usize;
            let text = self.d.get(self.names + (own & 0x7FFF_FFFF) as usize..self.types)?;
            if text.strip_prefix(name.as_bytes()).is_some_and(|rest| rest.first() == Some(&0)) {
                return Some((Spot { ty, at }, of >> 31 == 1));
            }
            at += if of >> 31 == 1 { 8 } else { self.size(ty)? };
        }
        None
    }

    fn part(&self, rec: Spot, path: &[&str]) -> Option<Spot> {
        path.iter().try_fold(rec, |rec, name| self.field(rec, name).filter(|(_, list)| !list).map(|(spot, _)| spot))
    }

    /// The place of a number of the given type.
    fn number(&self, rec: Spot, path: &[&str], ty: u32) -> Option<usize> {
        let spot = self.part(rec, path)?;
        (self.word(spot.ty)? & 15 == ty && spot.at + self.size(spot.ty)? <= self.d.len()).then_some(spot.at)
    }

    fn list(&self, rec: Spot, name: &str) -> Option<Vec<Spot>> {
        let (spot, _) = self.field(rec, name).filter(|(_, list)| *list)?;
        let (n, from) = (size_at(self.d, spot.at)?, self.values.checked_add(size_at(self.d, spot.at + 4)?)?);
        let size = self.size(spot.ty)?;
        (n <= MOST_IN_LIST && n.checked_mul(size)?.checked_add(from)? <= self.d.len() && size > 0).then(|| (0..n).map(|i| Spot { ty: spot.ty, at: from + i * size }).collect())
    }
}

const POINTS: [(&str, &[&str], i64); 9] = [
    ("Competition", &["RacingLevel"], 10_000),
    ("Collection", &["CollectionLevel"], 10_000),
    ("Social", &["SocialLevel"], 10_000),
    ("Discovery, Ibiza 1", &["CruisingLevels", "Area_0"], 2_080),
    ("Discovery, Ibiza 2", &["CruisingLevels", "Area_1"], 2_080),
    ("Discovery, Hawaii 1", &["CruisingLevels", "Area_2"], 2_425),
    ("Discovery, Hawaii 2", &["CruisingLevels", "Area_3"], 2_640),
    ("Discovery, Hawaii 3", &["CruisingLevels", "Area_4"], 2_550),
    ("Discovery, Hawaii 4", &["CruisingLevels", "Area_5"], 2_725),
];
const UPGRADES: [&str; 3] = ["Acceleration", "Top Speed", "Braking"];
const TOP_UPGRADE: i64 = 4;
const F32: u32 = 10;
const U32: u32 = 8;
const U8: u32 = 6;

fn within(b: &mut Builder, path: &[&str], at: usize, kind: Kind, most: i64) {
    let now = super::fields::read(b.d, at, kind, false).and_then(|v| v.as_i64()).unwrap_or(-1);
    if (0..=most).contains(&now) {
        b.ranged(path, at, kind, 0, most);
    } else {
        b.info(path, now);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Test Drive Unlimited 2 profile").into());
    }
    let (_, inner) = unpack(d).ok_or(problem!(Damaged, "This Test Drive Unlimited 2 profile is damaged"))?;
    let bad = "This Test Drive Unlimited 2 profile has a layout that is not known";
    let (t, root) = Table::new(&inner).ok_or(bad)?;
    let mut b = Builder::new(&inner);
    let driver = t.part(root, &["Driver"]).ok_or(bad)?;
    let money = t.number(driver, &["Money"], U32).ok_or(bad)?;
    within(&mut b, &["Driver", "Money"], money, Kind::U32, OPEN);
    if let Some(at) = t.number(driver, &["NbCoupon"], U32) {
        b.open(&["Driver", "Casino coupons"], at, Kind::U32);
    }
    if let Some(at) = t.number(driver, &["OdometerKms"], F32) {
        b.info(&["Driver", "Distance driven (km)"], f32::from_bits(le32(&inner, at)).max(0.0) as u32);
    }
    if let Some(levels) = t.part(root, &["PlayerLevels"]) {
        for (name, path, most) in POINTS {
            if let Some(at) = t.number(levels, path, U32) {
                within(&mut b, &["Points", name], at, Kind::U32, most);
            }
        }
    }
    let mut cars = 0;
    for spot in t.list(root, "Garage").unwrap_or_default() {
        let Some(car) = t.part(spot, &["Car"]) else { continue };
        let Some(id) = t.number(car, &["ID"], U32).map(|at| le32(&inner, at)).filter(|id| *id != u32::MAX) else { continue };
        cars += 1;
        let key = cars.to_string();
        b.info(&["Cars", &key, "Model number"], id);
        if let Some(at) = t.number(car, &["OdometerKms"], F32) {
            b.info(&["Cars", &key, "Distance driven (km)"], f32::from_bits(le32(&inner, at)).max(0.0) as u32);
        }
        for name in UPGRADES {
            if let Some(at) = t.number(car, &["Car Upgrades", name], U8) {
                within(&mut b, &["Cars", &key, name], at, Kind::U8, TOP_UPGRADE);
            }
        }
    }
    b.info(&["Driver", "Cars owned"], cars);
    b.inside(d, put_back);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: u16 = 0x00A7;

    /// A table with one driver, his points and a garage of two places.
    fn table() -> Vec<u8> {
        let mut names = vec![];
        let mut types: Vec<u32> = vec![];
        let simple = |types: &mut Vec<u32>, ty: u32| {
            types.push(ty);
            types.len() as u32 - 1
        };
        let (number, share, byte) = (simple(&mut types, U32), simple(&mut types, F32), simple(&mut types, U8));
        let mut record = |types: &mut Vec<u32>, fields: &[(&str, u32)], size: u32| {
            let own = types.len() as u32;
            types.extend([size << 15 | (fields.len() as u32) << 4, 0]);
            for (name, ty) in fields {
                types.extend([names.len() as u32, *ty]);
                names.extend(name.as_bytes());
                names.push(0);
            }
            own
        };
        let driver = record(&mut types, &[("Id", number), ("Money", number), ("NbCoupon", number), ("OdometerKms", share)], 16);
        let levels = record(&mut types, &[("RacingLevel", number)], 4);
        let ups = record(&mut types, &[("Acceleration", byte), ("Top Speed", byte), ("Braking", byte)], 3);
        let car = record(&mut types, &[("ID", number), ("Car Upgrades", ups)], 7);
        let place = record(&mut types, &[("Car", car)], 7);
        let root = record(&mut types, &[("Driver", driver), ("Garage", place | 1 << 31), ("PlayerLevels", levels)], 28);
        names.resize(names.len().next_multiple_of(4), 0);
        let mut d = b"XMBF\x01\x01\0\0".to_vec();
        let types_at = 28 + names.len();
        for n in [28, types_at, types_at + types.len() * 4, 0, root as usize] {
            d.extend((n as u32).to_le_bytes());
        }
        d.extend(names);
        d.extend(types.iter().flat_map(|t| t.to_le_bytes()));
        for n in [1, 54_000, 3, 1_000.5f32.to_bits(), 2, 28, 9_000] {
            d.extend(n.to_le_bytes());
        }
        for id in [62, u32::MAX] {
            d.extend(id.to_le_bytes());
            d.extend([4, 3, 0]);
        }
        d.resize(9_001, 7);
        d
    }

    fn sample() -> Vec<u8> {
        let mut d = pack(&table(), ID);
        d.extend(b"##\x01\x02\x03\x04\x05\x06\x07\x08DATA##\x04");
        d
    }

    #[test]
    fn money_points_and_cars_are_changed() {
        let d = sample();
        assert!(unpack(&d) == Some((ID, table())));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Driver"]["Money"], 54_000);
        assert_eq!(doc.view["Driver"]["Cars owned"], 1);
        assert_eq!(doc.view["Cars"]["1"]["Top Speed"], 3);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Points/Competition", 10_001.into()).is_err());
        doc.set("/Points/Competition", 10_000.into()).unwrap();
        doc.set("/Driver/Money", 999_999_999.into()).unwrap();
        doc.set("/Cars/1/Braking", 4.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn every_size_goes_both_ways() {
        for n in [1, 8, PIECE - 1, PIECE, PIECE + 3] {
            assert_eq!(pack(&vec![5; n], 1).len(), scrambled_size(n));
        }
    }

    #[test]
    fn a_damaged_table_never_panics() {
        let d = table();
        for at in 0..600 {
            for v in [0, 0xFF] {
                let mut bad = d.clone();
                bad[at] = v;
                if let Some((t, root)) = Table::new(&bad) {
                    t.list(root, "Garage");
                    t.part(root, &["Driver", "Money"]);
                }
            }
        }
        let mut bad = sample();
        bad[5_000] ^= 1;
        assert!(parse(&bad).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 6);
    }
}
