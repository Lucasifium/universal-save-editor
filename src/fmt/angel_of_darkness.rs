//! Tomb Raider: The Angel of Darkness (PlayStation 2): one save per file, packed as the Unix
//! `compress` program does it (12 bits), with the packed length in the last four bytes.
//! The PC game's `<slot>.TRAODSG` holds the same after a head of its own, and what was in memory after it.
//!
//! The file always has the same length, so what an older and longer save left behind the packed
//! part stays there.

use super::bytes::{u16_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Tomb Raider: The Angel of Darkness save";
const PC_KIND: &str = "Tomb Raider: The Angel of Darkness PC save";
const PC_MARK: &[u8] = b"TOMB\x03\0\0\0";
const PC_HEAD: usize = 0x124;
const PC_SIZE: usize = 205_092;
const FILE: usize = 0x8000;
const START: [u8; 3] = [0x1F, 0x9D, 0x8C];
const BITS: usize = 12;
const CLEAR: usize = 256;
const MONEY: usize = 17;
/// A changed save can pack a little worse, and it has to fit still.
const SPARE: usize = 256;
/// Far more than any level needs.
const LARGEST: usize = 0x100000;

fn unpack(packed: &[u8]) -> Option<Vec<u8>> {
    let body = packed.strip_prefix(&START)?;
    let mut out: Vec<u8> = vec![];
    // Where the text of each code above 256 is in `out`.
    let mut texts: Vec<(usize, usize)> = vec![];
    let mut before: Option<(usize, usize)> = None;
    let (mut group, mut bit, mut width) = (0, 0, 9);
    while (group * 8 + bit + width) <= body.len() * 8 {
        let at = group * 8 + bit;
        let word = (0..3).fold(0, |n, i| n | usize::from(body.get(at / 8 + i).copied().unwrap_or(0)) << (8 * i));
        let code = word >> (at % 8) & ((1 << width) - 1);
        bit += width;
        // Codes come in groups of eight, and a group is filled up when the width changes.
        let mut next = |bit: &mut usize, width: &mut usize, to: usize| {
            group += bit.div_ceil(*width * 8) * *width;
            (*bit, *width) = (0, to);
        };
        if code == CLEAR {
            next(&mut bit, &mut width, 9);
            texts.clear();
            before = None;
            continue;
        }
        let start = out.len();
        if code < CLEAR {
            out.push(code as u8);
        } else {
            let (at, len) = match texts.get(code - CLEAR - 1) {
                Some(x) => *x,
                // The text being made right now: the one before with its first byte once more.
                None if code - CLEAR - 1 == texts.len() => before.map(|(at, len)| (at, len + 1))?,
                None => return None,
            };
            for i in at..at + len {
                out.push(*out.get(i)?);
            }
        }
        if out.len() > LARGEST {
            return None;
        }
        if let Some((at, len)) = before.filter(|_| CLEAR + 1 + texts.len() < 1 << BITS) {
            texts.push((at, len + 1));
        }
        before = Some((start, out.len() - start));
        if CLEAR + 1 + texts.len() >= 1 << width && width < BITS {
            let to = width + 1;
            next(&mut bit, &mut width, to);
        }
    }
    Some(out)
}

/// Codes on their way out, in groups of eight.
struct Codes {
    out: Vec<u8>,
    group: u128,
    bit: usize,
    width: usize,
}

impl Codes {
    fn put(&mut self, code: usize) {
        self.group |= (code as u128) << self.bit;
        self.bit += self.width;
        if self.bit == self.width * 8 {
            self.flush(self.width);
        }
    }

    fn flush(&mut self, len: usize) {
        self.out.extend_from_slice(&self.group.to_le_bytes()[..len]);
        (self.group, self.bit) = (0, 0);
    }

    fn widen(&mut self, to: usize) {
        if self.bit > 0 {
            self.flush(self.width);
        }
        self.width = to;
    }
}

/// The game starts its table over as soon as it is full, and not when packing gets worse.
fn pack(plain: &[u8]) -> Vec<u8> {
    let mut codes = Codes { out: START.to_vec(), group: 0, bit: 0, width: 9 };
    let Some((first, rest)) = plain.split_first() else { return codes.out };
    let mut table: HashMap<(usize, u8), usize> = HashMap::new();
    let mut free = CLEAR + 1;
    let mut text = usize::from(*first);
    for c in rest {
        if let Some(code) = table.get(&(text, *c)) {
            text = *code;
            continue;
        }
        codes.put(text);
        if free > (1 << codes.width) - 1 && codes.width < BITS {
            codes.widen(codes.width + 1);
        }
        if free < 1 << BITS {
            table.insert((text, *c), free);
            free += 1;
        } else {
            codes.put(CLEAR);
            codes.widen(9);
            table.clear();
            free = CLEAR + 1;
        }
        text = usize::from(*c);
    }
    codes.put(text);
    let left = codes.bit.div_ceil(8);
    codes.flush(left);
    codes.out
}

/// The packed part of a file.
fn packed(d: &[u8]) -> Option<&[u8]> {
    if d.len() != FILE || !d.starts_with(&START) {
        return None;
    }
    d[..FILE - 4].get(..u32_at(d, FILE - 4)? as usize)
}

fn put_at(outer: &[u8], head: usize, inner: &[u8]) -> Vec<u8> {
    let new = pack(inner);
    // Nothing is saved when it doesn't fit.
    if new.len() > FILE - 4 {
        return vec![];
    }
    let mut out = outer.to_vec();
    out[head..head + new.len()].copy_from_slice(&new);
    out[head + FILE - 4..head + FILE].copy_from_slice(&(new.len() as u32).to_le_bytes());
    out
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    put_at(outer, 0, inner)
}

fn put_back_pc(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    put_at(outer, PC_HEAD, inner)
}

/// The number, kind and quantity of each item, 10 bytes in all.
const ITEM: usize = 10;
/// What Kurtis carries always starts with these two: the Boran X and its ammunition.
const KURTIS: [[u8; 6]; 2] = [[0x64, 2, 3, 0, 0, 0], [0x65, 2, 7, 0, 0, 0]];
/// The most of one item that TRR SaveMaster allows.
const MOST: i64 = 99_999;
/// Medicine and ammunition. The rest are weapons and things for one place in the story.
const NAMES: &[(u16, &str)] = &[
    (0x91, "Poison Antidote"),
    (0x92, "Health Pills"),
    (0x94, "Chocolate Bar"),
    (0x95, "Large Health Pack"),
    (0x96, "Health Bandages"),
    (0x206, "Small Medipack"),
    (0x10D, "Scorpion X ammo"),
    (0x10F, "Dart SS ammo"),
    (0x11A, "Desert Ranger ammo"),
    (0x11C, "MV9 ammo"),
    (0x11E, "Rigg 09 ammo"),
    (0x122, "Vector-R35 ammo"),
    (0x127, "V-Packer ammo"),
    (0x12A, "Viper SMG ammo"),
    (0x12C, "Mag Vega ammo"),
    (0x1A9, "K2 Impactor ammo"),
    (0x265, "Boran X ammo"),
];

fn item(d: &[u8], at: usize) -> Option<(u16, i32)> {
    let (id, kind, many) = (u16_at(d, at)?, u32_at(d, at + 2)? as i32, u32_at(d, at + 6)? as i32);
    ((1..0x400).contains(&id) && (-1..16).contains(&kind) && many >= -1).then_some((id, many))
}

/// Where the items of Lara and Kurtis start, and how many there are. The lists follow the state of
/// the level, whose length is not known, and each has its number of items before it.
fn items(d: &[u8]) -> Option<[(usize, usize); 2]> {
    let kurtis = d.windows(ITEM + 6).rposition(|w| w.starts_with(&KURTIS[0]) && w[ITEM..] == KURTIS[1])?;
    let count = |at: usize| Some(usize::from(*d.get(at.checked_sub(1)?)?));
    let many = count(kurtis)?;
    if !(0..many).all(|i| item(d, kurtis + i * ITEM).is_some()) {
        return None;
    }
    // An empty list and one that ends with a zero look alike, so the longest one counts.
    let lara = (1..=255)
        .map(|n| (n, (kurtis - 1).checked_sub(n * ITEM)))
        .map_while(|(n, at)| Some((n, at.filter(|at| item(d, *at).is_some())?)))
        .filter(|(n, at)| count(*at) == Some(*n))
        .last();
    Some([lara.map_or((kurtis - 1, 0), |(n, at)| (at, n)), (kurtis, many)])
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() == PC_SIZE && d.starts_with(PC_MARK) {
        return parse_pc(d);
    }
    let packed = packed(d)?;
    let plain = unpack(packed)?;
    // The values that never change at the start of a save, and the packing has to be the game's own.
    if plain.get(4..9)? != [0, 0, 100, 100, 100] || pack(&plain) != packed {
        return None;
    }
    let mut b = Builder::new(&plain);
    b.inside(d, put_back);
    if packed.len() + SPARE <= FILE - 4 {
        b.ranged(&["Lara", "Money"], MONEY, Kind::U32, 0, 99_999_999);
        carried(&mut b, &plain);
    } else {
        b.info(&["Lara", "Money"], u32_at(&plain, MONEY)?);
    }
    Some(b.finish(KIND, Checksum::None).with_note(tx("Close the emulator first.")))
}

/// The medicine and ammunition of both.
fn carried(b: &mut Builder, plain: &[u8]) {
    let lists = items(plain).unwrap_or_default();
    let mut row = 0;
    for (who, (at, many)) in ["Lara", "Kurtis"].into_iter().zip(lists) {
        for at in (0..many).map(|i| at + i * ITEM) {
            let Some((name, has)) = item(plain, at).and_then(|(id, has)| Some((NAMES.iter().find(|n| n.0 == id)?.1, has))) else { continue };
            row += 1;
            let key = format!("{row:02}");
            b.info(&["Items", &key, "Owner"], who);
            b.info(&["Items", &key, "Item"], name);
            b.ranged(&["Items", &key, "Quantity"], at + 6, Kind::I32, 0, MOST.max(has.into()));
        }
    }
}

fn parse_pc(d: &[u8]) -> Option<TreeDoc> {
    let packed = packed(&d[PC_HEAD..PC_HEAD + FILE])?;
    let plain = unpack(packed)?;
    if plain.get(5..9)? != [0, 100, 100, 100] || pack(&plain) != packed {
        return None;
    }
    let mut b = Builder::new(&plain);
    b.inside(d, put_back_pc);
    if packed.len() + SPARE <= FILE - 4 {
        b.ranged(&["Lara", "Money"], MONEY, Kind::I32, 0, 99_999_999);
        carried(&mut b, &plain);
    } else {
        b.info(&["Lara", "Money"], u32_at(&plain, MONEY)?);
    }
    Some(b.finish(PC_KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(len: usize) -> Vec<u8> {
        let mut n = 7u32;
        let mut p: Vec<u8> = (0..len)
            .map(|i| {
                n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                if i % 5 == 0 { (n >> 16) as u8 & 15 } else { 0 }
            })
            .collect();
        p[..24].fill(0);
        p[6..9].fill(100);
        p[MONEY] = 160;
        p
    }

    fn file(plain: &[u8]) -> Vec<u8> {
        let mut d = vec![0x55; FILE];
        let new = pack(plain);
        d[..new.len()].copy_from_slice(&new);
        d[FILE - 4..].copy_from_slice(&(new.len() as u32).to_le_bytes());
        d
    }

    #[test]
    fn what_is_packed_comes_back() {
        // Around every change of width and past two full tables.
        for len in [1, 2, 3, 200, 300, 1000, 5000, 20_000, 60_000] {
            let p = &plain(60_000)[..len];
            assert_eq!(unpack(&pack(p)).unwrap(), p, "{len}");
        }
        // A text that uses the code being made.
        let same = vec![9; 5000];
        assert_eq!(unpack(&pack(&same)).unwrap(), same);
    }

    #[test]
    fn the_money_changes() {
        let d = file(&plain(40_000));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Lara"]["Money"], 160);
        assert!(doc.set("/Lara/Money", 100_000_000.into()).is_err());
        doc.set("/Lara/Money", 99_999_999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), FILE);
        let (old, new) = (unpack(packed(&d).unwrap()).unwrap(), unpack(packed(&out).unwrap()).unwrap());
        assert_eq!((&new[..MONEY], &new[MONEY + 4..]), (&old[..MONEY], &old[MONEY + 4..]));
        assert_eq!(parse(&out).unwrap().view["Lara"]["Money"], 99_999_999);
    }

    #[test]
    fn a_broken_file_is_not_opened() {
        let good = file(&plain(40_000));
        assert!(parse(&good[1..]).is_none());
        for (at, x) in [(0, 1), (50, 0xFF), (FILE - 4, 0xFF), (FILE - 1, 0xFF)] {
            let mut d = good.clone();
            d[at] ^= x;
            assert!(parse(&d).is_none(), "{at}");
        }
        let mut zeros = vec![0; FILE];
        zeros[..3].copy_from_slice(&START);
        assert!(parse(&zeros).is_none());
        crate::edit_fuzz::edits_hold(KIND, &good, 30);
    }

    #[test]
    fn a_pc_save_lists_what_both_carry() {
        let mut p = plain(20_000);
        let entry = |id: u16, kind: i32, many: i32| [&id.to_le_bytes()[..], &kind.to_le_bytes(), &many.to_le_bytes()].concat();
        p.extend([vec![3], entry(0x11B, 3, 1), entry(0x95, 4, 2), entry(0x167, -1, 1)].concat());
        p.extend([vec![3], entry(0x264, 3, 1), entry(0x265, 7, 10), entry(0x3B, 2, 1)].concat());
        p.extend([0; 14]);
        let mut d = vec![0; PC_SIZE];
        d[..8].copy_from_slice(PC_MARK);
        d[PC_HEAD..PC_HEAD + FILE].copy_from_slice(&file(&p));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"]["01"], serde_json::json!({"Owner": "Lara", "Item": "Large Health Pack", "Quantity": 2}));
        doc.set("/Items/02/Quantity", 99.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), PC_SIZE);
        assert_eq!(parse(&out).unwrap().view["Items"]["02"]["Quantity"], 99);
        crate::edit_fuzz::edits_hold(PC_KIND, &d, 30);
    }
}
