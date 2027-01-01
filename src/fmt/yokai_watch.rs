//! Yo-kai Watch and Yo-kai Watch 2 (3DS), `game1.yw` to `game3.yw`. The file is a list of parts
//! ("FE FF 00 00", a kind and the length in one u32, the contents, "FF FE 00 00" or so), XORed
//! with a table that a xorshift generator shuffles. The CRC-32 of the result and the seed are the
//! last eight bytes. Yo-kai Watch 2 puts AES-128 in CCM mode around that: twelve bytes of nonce,
//! four zeros, the tag, then the rest. Its later versions (2.0 and up) take the key from
//! `head.yw` and stay shut here.
//!
//! The scrambling, the key and the parts come from yw_save, the values and names from
//! yws1-editor-for-android, YokaiWatch1-Archipelago and yo-docs (all MIT, see
//! THIRD_PARTY_NOTICES.md).

use super::bytes::{size_at, u32_at};
use super::sums::crc32;
use super::fields::{unique, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use aes::cipher::{BlockEncrypt, KeyInit};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

pub const KIND: &str = "Yo-kai Watch save";
pub const KIND_2: &str = "Yo-kai Watch 2 save";
const SIZE: usize = 38_624;
const SIZE_2: usize = 71_016;
const KEY_2: &[u8; 16] = b"5+NI8WVq09V7LI5w";
/// Nonce, zeros and tag of the second game.
const HEAD_2: usize = 32;
/// One Yo-kai: a handle, its id, the nickname, moves, stats.
const YOKAI: usize = 92;

/// The bytes the contents are XORed with.
fn stream(seed: u32, len: usize) -> Vec<u8> {
    let mut s = [0x6C07_8966u32, 0xDD52_54A5, 0xB952_3B81, 0x03DF_95B3];
    if seed != 0 {
        let mut x = seed;
        for (i, s) in s[..3].iter_mut().enumerate() {
            x = (x ^ x >> 30).wrapping_mul(0x6C07_8965).wrapping_add(i as u32 + 1);
            *s = x;
        }
    }
    let mut table: [u8; 256] = std::array::from_fn(|i| i as u8);
    for _ in 0..4096 {
        let x = s[0] ^ s[0] << 11;
        let next = s[3] ^ s[3] >> 19 ^ x ^ x >> 8;
        s = [s[1], s[2], s[3], next];
        let (a, b) = (next as u8, (next >> 8) as u8);
        if a != b {
            // The two places swapped are the ones these two name.
            let (a, b) = (table[usize::from(a)], table[usize::from(b)]);
            table.swap(a.into(), b.into());
        }
    }
    let primes: Vec<usize> = (3..1622).filter(|p| (2..*p).take_while(|q| q * q <= *p).all(|q| p % q != 0)).collect();
    (0..len).map(|i| table[primes[usize::from(table[i >> 8 & 0xFF])] * (i + 1) & 0xFF]).collect()
}

fn xor(d: &[u8], seed: u32) -> Vec<u8> {
    d.iter().zip(stream(seed, d.len())).map(|(a, b)| a ^ b).collect()
}

/// AES-CCM with a 12-byte nonce and a 16-byte tag. `out` false: `d` is already the plain text and
/// becomes the secret one. Gives the tag of the plain text, encrypted.
fn ccm(nonce: &[u8], d: &mut [u8], opening: bool) -> [u8; 16] {
    let aes = aes::Aes128::new(KEY_2.into());
    let block = |first: u8, n: usize| {
        let mut b = [first; 16];
        b[1..13].copy_from_slice(nonce);
        b[13..].copy_from_slice(&(n as u32).to_be_bytes()[1..]);
        aes.encrypt_block((&mut b).into());
        b
    };
    let mut tag = block(7 << 3 | 2, d.len());
    for (i, piece) in d.chunks_mut(16).enumerate() {
        let key = block(2, i + 1);
        for (j, b) in piece.iter_mut().enumerate() {
            let now = *b ^ key[j];
            tag[j] ^= if opening { now } else { *b };
            *b = now;
        }
        aes.encrypt_block((&mut tag).into());
    }
    let key = block(2, 0);
    std::array::from_fn(|i| tag[i] ^ key[i])
}

/// The file without AES: the scrambled contents, the CRC-32 and the seed.
fn unwrapped(d: &[u8]) -> Option<Vec<u8>> {
    let body = match d.len() {
        SIZE => d.to_vec(),
        SIZE_2 if d[12..16] == [0; 4] => {
            let mut body = d[HEAD_2..].to_vec();
            (ccm(&d[..12], &mut body, true) == d[16..HEAD_2]).then_some(body)?
        }
        _ => return None,
    };
    let end = body.len() - 8;
    (u32_at(&body, end) == Some(crc32(&body[..end]))).then_some(body)
}

fn open(d: &[u8]) -> Option<Vec<u8>> {
    let body = unwrapped(d)?;
    let end = body.len() - 8;
    let plain = xor(&body[..end], u32_at(&body, end + 4)?);
    (plain[..2] == [0xFE, 0xFF] && plain[4] == 0xF1).then_some(plain)
}

fn put(outer: &[u8], plain: &[u8]) -> Vec<u8> {
    let Some(old) = unwrapped(outer) else { return outer.to_vec() };
    let seed = u32_at(&old, old.len() - 4).unwrap_or(0);
    let mut body = xor(plain, seed);
    body.extend(crc32(&body).to_le_bytes());
    body.extend(seed.to_le_bytes());
    if outer.len() == SIZE {
        return body;
    }
    let tag = ccm(&outer[..12], &mut body, false);
    [&outer[..16], &tag, &body].concat()
}

/// The part of this kind among those that stand one after the other in `within`.
fn part(d: &[u8], within: Range<usize>, kind: u8) -> Option<Range<usize>> {
    let mut at = within.start;
    while at + 12 <= within.end {
        if d[at..at + 2] != [0xFE, 0xFF] {
            return None;
        }
        let len = size_at(d, at + 4)? >> 8;
        let end = at + 8 + len;
        if end > within.end {
            return None;
        }
        if d[at + 4] == kind {
            return Some(at + 8..end);
        }
        at = end + 4;
    }
    None
}

fn names(second: bool) -> &'static HashMap<u32, &'static str> {
    static T: [OnceLock<HashMap<u32, &str>>; 2] = [const { OnceLock::new() }; 2];
    T[usize::from(second)].get_or_init(|| {
        let text = if second { crate::packed_text!("fmt/data/yokai_watch_2.tsv") } else { crate::packed_text!("fmt/data/yokai_watch_1.tsv") };
        text.lines().filter_map(|l| l.split_once('\t')).filter_map(|(id, name)| Some((u32::from_str_radix(id, 16).ok()?, name))).collect()
    })
}

pub fn looks(d: &[u8]) -> bool {
    matches!(d.len(), SIZE | SIZE_2) && open(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let plain = open(d).ok_or(problem!(OtherFile, "not a Yo-kai Watch save"))?;
    read(&plain, d).ok_or_else(|| problem!(Damaged, "the save's parts do not add up").into())
}

fn read(d: &[u8], outer: &[u8]) -> Option<TreeDoc> {
    let second = outer.len() == SIZE_2;
    let names = names(second);
    let all = part(d, 0..d.len(), 0xF1).and_then(|r| part(d, r, 0xF3))?;
    let (bag, yokai, status) = (part(d, all.clone(), 3)?, part(d, all.clone(), 7)?, part(d, all, 8)?);
    let mut b = Builder::new(d);
    b.ranged(&["Game", "Money"], status.start + 0x1C, Kind::U32, 0, 999_999);
    let mut seen = vec![];
    for at in yokai.step_by(YOKAI) {
        if let Some(name) = u32_at(d, at + 4).and_then(|id| names.get(&id)) {
            let name = unique(&mut seen, name);
            b.ranged(&["Yo-kai", &name, "Level"], at + if second { 79 } else { 84 }, Kind::U8, 1, OPEN);
        }
    }
    // Things to use, then things to wear. Of those, some are being worn.
    for (list, kind, len) in [("Items", 4, 12), ("Equipment", 5, 16)] {
        let mut seen = vec![];
        for at in part(d, bag.clone(), kind)?.step_by(len) {
            let Some(name) = u32_at(d, at + 4).and_then(|id| names.get(&id)) else { continue };
            let count = u32_at(d, at + 8)?;
            let least = if kind == 5 { u32_at(d, at + 12)?.max(1) } else { 1 }.min(count).min(99);
            b.ranged(&[list, &unique(&mut seen, name), "Count"], at + 8, Kind::U32, least.into(), 99);
        }
    }
    b.inside(outer, put);
    Some(b.finish(if second { KIND_2 } else { KIND }, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    fn piece(kind: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![0xFE, 0xFF, 0, 0];
        out.extend(((body.len() as u32) << 8 | u32::from(kind)).to_le_bytes());
        out.extend_from_slice(body);
        out.extend([0xFF, 0xFE, 0, 0]);
        out
    }

    pub fn sample(second: bool) -> Vec<u8> {
        let id = |name: &str| *names(second).iter().find(|(_, n)| **n == name).unwrap().0;
        let mut yokai = vec![0; YOKAI * 5];
        for i in 0..3 {
            put32(&mut yokai, YOKAI * i + 4, id(["Jibanyan", "Baku", "Jibanyan"][i]));
            yokai[YOKAI * i + if second { 79 } else { 84 }] = 10 + i as u8;
        }
        let (mut items, mut worn) = (vec![0; 24], vec![0; 32]);
        put32(&mut items, 4, id("Leaf Rice Ball"));
        put32(&mut items, 8, 3);
        put32(&mut worn, 4, id(if second { "Cheap Bracelet" } else { "Worn Bangle" }));
        put32(&mut worn, 8, 2);
        put32(&mut worn, 12, 2);
        let mut status = vec![0; 40];
        put32(&mut status, 0x1C, 6349);
        let parts = [piece(3, &[piece(4, &items), piece(5, &worn)].concat()), piece(7, &yokai), piece(8, &status)].concat();
        let body = [piece(0xF2, &[2; 40]), piece(0xF3, &parts)].concat();
        let size = if second { SIZE_2 - HEAD_2 } else { SIZE };
        let mut plain = piece(0xF1, &body);
        plain.resize(size - 8, 0);
        let mut out = xor(&plain, 77);
        out.extend(crc32(&out).to_le_bytes());
        out.extend(77u32.to_le_bytes());
        if second {
            let mut head = [[9; 12].as_slice(), &[0; 4]].concat();
            head.extend(ccm(&[9; 12], &mut out, false));
            out = [head, out].concat();
        }
        out
    }

    #[test]
    fn levels_money_and_items_change() {
        for second in [false, true] {
            let d = sample(second);
            let mut doc = parse(&d).unwrap();
            let worn = if second { "Cheap Bracelet" } else { "Worn Bangle" };
            let worn_count = format!("/Equipment/{worn}/Count");
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Yo-kai"]["Baku"]["Level"], 11);
            for (path, value) in [("/Game/Money", 999_999), ("/Yo-kai/Jibanyan/Level", 99), ("/Items/Leaf Rice Ball/Count", 99), (&*worn_count, 5)] {
                doc.set(path, value.into()).unwrap();
            }
            // Two of these are being worn.
            assert!(doc.set(&worn_count, 1.into()).is_err());
            let out = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(out.view["Game"]["Money"], 999_999);
            assert_eq!(out.view["Yo-kai"]["Jibanyan"]["Level"], 99);
            assert_eq!(out.view["Items"]["Leaf Rice Ball"]["Count"], 99);
            assert_eq!(out.view["Equipment"][worn]["Count"], 5);
        }
    }

    #[test]
    fn a_damaged_save_stays_shut() {
        for second in [false, true] {
            let mut d = sample(second);
            d[200] ^= 1;
            assert!(!looks(&d));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for second in [false, true] {
            crate::edit_fuzz::edits_hold("game1.yw", &sample(second), 30);
        }
    }
}
