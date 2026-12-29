//! Tomb Raider: The Angel of Darkness (PlayStation 2): one save per file, packed as the Unix
//! `compress` program does it (12 bits), with the packed length in the last four bytes.
//!
//! The file always has the same length, so what an older and longer save left behind the packed
//! part stays there.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Tomb Raider: The Angel of Darkness save";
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

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let new = pack(inner);
    let mut out = outer.to_vec();
    // The money is read-only in a file with no room to spare.
    if new.len() <= FILE - 4 {
        out[..new.len()].copy_from_slice(&new);
        out[FILE - 4..].copy_from_slice(&(new.len() as u32).to_le_bytes());
    }
    out
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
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
    } else {
        b.info(&["Lara", "Money"], u32_at(&plain, MONEY)?);
    }
    Some(b.finish(KIND, Checksum::None).with_note(tx("Close the emulator first.")))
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
}
