//! Digimon Story Cyber Sleuth: Complete Edition, `0000.bin` and the other save slots, from the PC
//! version (encrypted) and the Switch version (plain, 32 bytes longer).
//!
//! The cipher is a port of `SaveFile.cpp` in DSCSTools / MVGLTools (BSD-3-Clause); of its three
//! keys only the one for the numbered slots is needed. Money, points and the item records from
//! DigimonSaveEditor (public domain); the Digimon records and the names are facts from
//! Digimon-Story-Cyber-Sleuth-Complete-Edition-Switch-Save-Editor.
//!
//! The PlayStation Vita game came first and has the first story alone, not encrypted.
//!
//! One file of the later versions holds both stories, each with a party, items and money of its own.

use super::bytes::le32;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::sync::LazyLock;

pub const KIND: &str = "Digimon Story Cyber Sleuth save";
/// The first game alone, on the PlayStation Vita.
pub const KIND_VITA: &str = "Digimon Story Cyber Sleuth (Vita) save";
const PC_SIZE: usize = 843_568;
const SWITCH_SIZE: usize = 843_600;
const VITA_SIZE: usize = 473_472;
/// "@Lilimon" as a number, mixed with the program's own constant.
const VALUE: u64 = u64::from_le_bytes(*b"@Lilimon") ^ 0x1415_9265_3589_7932;

fn key() -> [u8; 11] {
    [8, 0x30, 0x18, 0, 0x10, 3, 0x28, 0x15, 0x20, 0x2F, 0x38].map(|s| (VALUE >> s) as u8)
}

fn step(n: u32, add: u32) -> u32 {
    let t = n.wrapping_mul(0x10DCD).wrapping_add(add);
    t.wrapping_sub(((u64::from(t).wrapping_mul(0x4000_4001) >> 0x3D) as u32).wrapping_mul(0x7FFF_7FFF))
}

/// Turns the bits of each byte, 16 bytes at a time; how far depends on the bytes before.
fn turn(d: &mut [u8], back: bool) {
    let iv = ((0x8013_02D2_6B3B_EAE5u128 * u128::from(VALUE)) >> 0x4E) as u32;
    let mut r = (VALUE as u32).wrapping_sub(iv.wrapping_mul(0x7FED));
    for block in d.chunks_mut(16) {
        let n = r % 7 + 1;
        let mut sum = 0u64;
        for b in block {
            let plain = if back { b.rotate_right(n) } else { *b };
            sum += u64::from(plain);
            *b = if back { plain } else { b.rotate_left(n) };
        }
        let t = 0x72C6_2A25u64.wrapping_mul(sum) >> 0x28;
        r = step(r, ((sum.wrapping_sub(t.wrapping_mul(0x23B)) as u32).wrapping_mul(2)).wrapping_add(1));
    }
}

/// Mixes each byte with the key and the sum of the plain bytes before it.
fn mix(d: &mut [u8], back: bool) {
    let k = key();
    let t = ((u128::from(VALUE) * 0x3B21_53E7_529F_E1FF) >> 64) as u64;
    let mut init = (VALUE as u32).wrapping_sub((((VALUE.wrapping_sub(t) >> 1).wrapping_add(t) >> 0xF) as u32).wrapping_mul(0xCFF7));
    let mut sum = 0u32;
    for (b, k) in d.iter_mut().zip(k.iter().cycle()) {
        let with = k ^ init as u8;
        let add = ((0xAB8F_69E3u64.wrapping_mul(u64::from(sum)) >> 0x27) as u8).wrapping_mul(0x41).wrapping_add(sum as u8);
        let plain = if back { b.wrapping_sub(add) ^ with } else { *b };
        *b = if back { plain } else { (*b ^ with).wrapping_add(add) };
        sum = sum.wrapping_add(u32::from(plain));
        init = step(init, 13);
    }
}

fn decrypt(d: &mut [u8]) {
    turn(d, true);
    mix(d, true);
}

fn encrypt(d: &mut [u8]) {
    mix(d, false);
    turn(d, false);
}

/// Where one story keeps its things.
struct Story {
    name: &'static str,
    party: usize,
    items: usize,
    money: usize,
    slots: usize,
}

const SLEUTH: Story = Story { name: "Cyber Sleuth", party: 0x3CA9C, items: 0x3EB30, money: 0x4B9B8, slots: 2_000 };
const HACKER: Story = Story { name: "Hacker's Memory", party: 0x9E23C, items: 0xA02D0, money: 0xAD158, slots: 2_000 };
/// Places from apollo-patches (GPL-3.0; see THIRD_PARTY_NOTICES.md).
const VITA: Story = Story { name: "Cyber Sleuth", party: 0x31EAC, items: 0x34A30, money: 0x3EB58, slots: 1_719 };
/// How much earlier the second story's things are in the PC version.
const PC_LESS: usize = 16;

const PARTY: usize = 11;
const DIGIMON: usize = 0x240;
const ITEM: usize = 24;
#[rustfmt::skip]
const PERSONALITIES: [(&str, u64); 8] = [
    ("Durable (HP)", 1), ("Lively (SP)", 2), ("Fighter (ATK)", 3), ("Defender (DEF)", 4), ("Brainy (INT)", 5), ("Nimble (SPD)", 6),
    ("Builder (developing)", 7), ("Searcher (investigating)", 8),
];

/// `D` or `I`, the number and the name of a Digimon or an item.
fn name(list: &'static str, id: u32) -> String {
    static NAMES: LazyLock<HashMap<(&str, u32), &str>> = LazyLock::new(|| {
        let row = |l: &'static str| {
            let mut c = l.split('\t');
            Some(((c.next()?, c.next()?.parse().ok()?), c.next()?))
        };
        crate::packed_text!("fmt/data/digimon_cs.tsv").lines().filter_map(row).collect()
    });
    NAMES.get(&(list, id)).map_or_else(|| format!("No. {id}"), |n| n.to_string())
}

fn story(b: &mut Builder, p: &[u8], s: &Story, less: usize) {
    // A story not begun has no Digimon.
    let members: Vec<usize> = (0..PARTY).map(|i| s.party - less + i * DIGIMON).filter(|&at| p[at] == 1).collect();
    if members.is_empty() {
        return;
    }
    let money = s.money - less;
    b.ranged(&["Stories", s.name, "Yen"], money, Kind::U32, 0, 9_999_999);
    // The sleuth rank in the first story, the hacker rank in the second.
    b.info(&["Stories", s.name, "Rank"], le32(p, money + 8));
    b.ranged(&["Stories", s.name, "Party memory"], money + 12, Kind::U32, 0, 255);
    let personalities: Vec<(String, u64)> = PERSONALITIES.iter().map(|(n, v)| (n.to_string(), *v)).collect();
    for (i, at) in members.into_iter().enumerate() {
        let row = format!("{}, {}", s.name, i + 1);
        let half = |o: usize| u32::from(u16::from_le_bytes([p[at + o], p[at + o + 1]]));
        b.info(&["Party", &row, "Digimon"], name("D", half(0x10)));
        b.info(&["Party", &row, "Level"], half(0x74));
        b.ranged(&["Party", &row, "ABI"], at + 0xAE, Kind::U16, 0, 200);
        b.ranged(&["Party", &row, "CAM (%)"], at + 0xB0, Kind::U16, 0, 100);
        b.pick(&["Party", &row, "Personality"], at + 0x84, Kind::U8, &personalities);
    }
    let mut seen = vec![];
    for at in (0..s.slots).map(|i| s.items - less + i * ITEM) {
        // Only things that stack: supplies, equipment and farm goods. Key items and medals stay as they are.
        let (used, kind, id) = (p[at] & 1 == 1, le32(p, at + 8), le32(p, at + 12));
        if used && kind <= 2 && (1..=99).contains(&p[at + 20]) {
            let row = super::fields::unique(&mut seen, &name("I", id));
            b.ranged(&["Items", s.name, &row], at + 20, Kind::U8, 1, 99);
        }
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() == VITA_SIZE && le32(d, 0) == 0x0B {
        let mut b = Builder::new(d);
        story(&mut b, d, &VITA, 0);
        return (!b.is_empty()).then(|| b.finish(KIND_VITA, Checksum::None).with_note(tx("Close the emulator first.")));
    }
    let pc = match d.len() {
        PC_SIZE => true,
        SWITCH_SIZE => false,
        _ => return None,
    };
    let mut p = d.to_vec();
    if pc {
        decrypt(&mut p);
    }
    // Both versions begin with the layout's number.
    if le32(&p, 0) != 0x13 {
        return None;
    }
    let mut b = Builder::new(&p);
    story(&mut b, &p, &SLEUTH, 0);
    story(&mut b, &p, &HACKER, if pc { PC_LESS } else { 0 });
    if b.is_empty() {
        return None;
    }
    let after = if pc { Checksum::Repack(|p| encrypt(p)) } else { Checksum::None };
    Some(b.finish(KIND, after).with_note(tx("Close the game and turn off Steam cloud saves first. The save's encryption is handled.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(p: &mut [u8], at: usize, v: u32) {
        p[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn sample(size: usize) -> Vec<u8> {
        let mut p = vec![0u8; size];
        put(&mut p, 0, 0x13);
        let less = if size == PC_SIZE { PC_LESS } else { 0 };
        for (s, less, yen) in [(SLEUTH, 0, 59), (HACKER, less, 1200)] {
            put(&mut p, s.money - less, yen);
            put(&mut p, s.money - less + 12, 20);
            let at = s.party - less;
            p[at] = 1;
            p[at + 0x10] = 50;
            p[at + 0x74] = 12;
            p[at + 0x84] = 3;
            p[at + 0xAE] = 40;
            p[at + 0xB0] = 100;
            for (i, (kind, id, n)) in [(0, 1, 0x0100_0005), (3, 801, 1), (2, 522, 2)].into_iter().enumerate() {
                let at = s.items - less + i * ITEM;
                for (k, v) in [1, i as u32, kind, id, id, n].into_iter().enumerate() {
                    put(&mut p, at + 4 * k, v);
                }
            }
        }
        if size == PC_SIZE {
            encrypt(&mut p);
        }
        p
    }

    #[test]
    fn both_stories_on_pc_and_switch() {
        for size in [PC_SIZE, SWITCH_SIZE] {
            let d = sample(size);
            let mut doc = parse(&d).unwrap();
            assert!(doc.to_bytes().unwrap() == d);
            assert_eq!(doc.view["Stories"]["Cyber Sleuth"], json!({"Yen": 59, "Rank": 0, "Party memory": 20}));
            assert_eq!(doc.view["Party"]["Hacker's Memory, 1"], json!({"Digimon": "Agumon", "Level": 12, "ABI": 40, "CAM (%)": 100, "Personality": "Fighter (ATK)"}));
            assert_eq!(doc.view["Items"]["Cyber Sleuth"], json!({"HP Capsule C": 5, "HP Generator": 2}));
            doc.set("/Items/Hacker's Memory/HP Capsule C", 99.into()).unwrap();
            doc.set("/Stories/Hacker's Memory/Yen", 9_999_999.into()).unwrap();
            doc.set("/Party/Cyber Sleuth, 1/Personality", "Builder (developing)".into()).unwrap();
            assert!(doc.set("/Party/Cyber Sleuth, 1/ABI", 201.into()).is_err());
            let mut out = doc.to_bytes().unwrap();
            let mut old = d.clone();
            assert_eq!(parse(&out).unwrap().view, doc.view);
            if size == PC_SIZE {
                decrypt(&mut out);
                decrypt(&mut old);
            }
            assert_eq!(out.iter().zip(&old).filter(|(a, b)| a != b).count(), 5, "the new-item mark and everything else stay");
            crate::edit_fuzz::edits_hold("sample", &d, 10);
        }
    }

    #[test]
    fn the_vita_game_opens_too() {
        let mut d = vec![0u8; VITA_SIZE];
        assert!(parse(&d).is_none());
        put(&mut d, 0, 0x0B);
        put(&mut d, VITA.money, 59);
        let at = VITA.party;
        (d[at], d[at + 0x10], d[at + 0x74], d[at + 0x84], d[at + 0xAE]) = (1, 50, 12, 3, 40);
        let mut doc = parse(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND_VITA, d.clone()));
        doc.set("/Stories/Cyber Sleuth/Yen", json!(9_999_999)).unwrap();
        doc.set("/Party/Cyber Sleuth, 1/ABI", json!(200)).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&again.view["Stories"]["Cyber Sleuth"]["Yen"], &again.view["Party"]["Cyber Sleuth, 1"]["ABI"]), (&json!(9_999_999), &json!(200)));
        crate::edit_fuzz::edits_hold("sample", &d, 10);
    }

    #[test]
    fn the_cipher_goes_both_ways() {
        let plain: Vec<u8> = (0..1000u32).map(|i| (i * i % 253) as u8).collect();
        let mut d = plain.clone();
        encrypt(&mut d);
        assert_ne!(d, plain);
        decrypt(&mut d);
        assert_eq!(d, plain);
        assert!(parse(&vec![0; PC_SIZE]).is_none());
        assert!(parse(&plain).is_none());
    }
}
