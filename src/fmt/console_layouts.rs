//! More console games whose saves are plain tables of values, read with the text files of
//! `layouts`. What each game's file looks like and how its checksum is made:
//!
//! - Donkey Kong Land: three slots of 0x40 bytes that start with "PFLOYD" and end with the sum of
//!   the other bytes and their XOR. Places and names follow RyudoSynbios/game-tools-collection
//!   (MIT; see THIRD_PARTY_NOTICES.md).
//! - Donkey Kong Country Returns 3D: "HSCM" at 0x40, an MSB-first CRC-32 of the data at 0x50. The
//!   items are there twice.
//! - Dragon Quest VII (3DS): the first word is the sum of the bytes from 0x10, each with its sign.
//!   Places follow DQ7 by turtle-insect (GPL-3.0; see THIRD_PARTY_NOTICES.md).
//! - Dragon Quest Builders (Switch): one zlib stream without a checksum. Places follow DQB1 by
//!   turtle-insect (GPL-3.0; see THIRD_PARTY_NOTICES.md).
//! - Dragon Star Varnir: no checksum. Places and limits follow apollo-patches (GPL-3.0; see
//!   THIRD_PARTY_NOTICES.md).
//! - Ducati World (Dreamcast): no checksum of its own.

use super::bytes::{le16, le32, put32};
use super::fields::Checksum;
use super::layouts::{always, plain, Layout, Open};
use super::sums::crc32_bzip2;
use super::zlib::{unzlib, zlib};

pub const DONKEY_KONG_LAND: &str = "Donkey Kong Land save";
pub const DKC_RETURNS_3D: &str = "Donkey Kong Country Returns 3D save";
pub const DRAGON_QUEST_7: &str = "Dragon Quest VII (3DS) save";
pub const DRAGON_QUEST_BUILDERS: &str = "Dragon Quest Builders save";
pub const DRAGON_STAR_VARNIR: &str = "Dragon Star Varnir save";
pub const DUCATI_WORLD: &str = "Ducati World save";

macro_rules! layout {
    ($kind:ident, $file:literal, $open:expr, $put:expr, $used:expr, $sum:expr) => {
        Layout { kind: $kind, text: include_str!(concat!("layouts/", $file, ".txt")), open: $open, put: $put, used: $used, checksum: $sum, note: "" }
    };
}

pub const LAYOUTS: &[Layout] = &[
    layout!(DONKEY_KONG_LAND, "donkey_kong_land", land_open, None, |s| s[LAND_LEVELS] != 0, Checksum::Touched(land_fix)),
    layout!(DKC_RETURNS_3D, "donkey_kong_country_returns_3d", returns_open, None, always, Checksum::Custom(returns_fix)),
    layout!(DRAGON_QUEST_7, "dragon_quest_7", dq7_open, None, always, Checksum::Custom(dq7_fix)),
    layout!(DRAGON_QUEST_BUILDERS, "dragon_quest_builders", builders_open, Some(builders_put), always, Checksum::None),
    layout!(DRAGON_STAR_VARNIR, "dragon_star_varnir", varnir_open, None, always, Checksum::None),
    layout!(DUCATI_WORLD, "ducati_world", ducati_open, None, always, Checksum::None),
];

const LAND_AT: usize = 0xA00;
const LAND_SLOT: usize = 0x40;
/// The levels of the first world that are open; the first one always is in a game that has begun.
const LAND_LEVELS: usize = 0xE;

fn land_sum(slot: &[u8]) -> [u8; 2] {
    slot[..LAND_SLOT - 2].iter().fold([0, 0], |[sum, xor], b| [sum.wrapping_add(*b), xor ^ b])
}

fn land_open(d: &[u8]) -> Option<Open<'_>> {
    let slots = d.get(LAND_AT..LAND_AT + 3 * LAND_SLOT)?;
    let ok = d.len() == 0x2000 && slots.chunks(LAND_SLOT).all(|s| s.starts_with(b"PFLOYD") && s[LAND_SLOT - 2..] == land_sum(s));
    ok.then(|| plain(d, LAND_AT as isize, true))?
}

fn land_fix(d: &mut Vec<u8>, _: &[usize]) {
    for s in d[LAND_AT..LAND_AT + 3 * LAND_SLOT].chunks_mut(LAND_SLOT) {
        let sum = land_sum(s);
        s[LAND_SLOT - 2..].copy_from_slice(&sum);
    }
}

const RETURNS_LEN: usize = 0x2300;
const RETURNS_SUM: usize = 0x50;
const RETURNS_DATA: std::ops::Range<usize> = 0x558..0x22FC;

fn returns_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == RETURNS_LEN && d[0x40..].starts_with(b"HSCM\x09\0\0\0\x58\x05\0\0") && le32(d, RETURNS_SUM) == crc32_bzip2(&d[RETURNS_DATA]);
    ok.then(|| plain(d, 0, false))?
}

fn returns_fix(d: &mut Vec<u8>) {
    let sum = crc32_bzip2(&d[RETURNS_DATA]);
    put32(d, RETURNS_SUM, sum);
}

const DQ7_LEN: usize = 0x5000;

fn dq7_sum(d: &[u8]) -> u32 {
    d[0x10..].iter().fold(0, |a, b| a.wrapping_add(i32::from(*b as i8) as u32))
}

fn dq7_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == DQ7_LEN && d[0x10..].starts_with(b"FLAG") && le32(d, 0) == dq7_sum(d);
    ok.then(|| plain(d, 0, false))?
}

fn dq7_fix(d: &mut Vec<u8>) {
    let sum = dq7_sum(d);
    put32(d, 0, sum);
}

const BUILDERS_LEN: usize = 294_928;

fn builders_open(d: &[u8]) -> Option<Open<'_>> {
    if !matches!(d, [0x78, ..]) || d.len() > BUILDERS_LEN {
        return None;
    }
    let data = unzlib(d, BUILDERS_LEN)?;
    (data.len() == BUILDERS_LEN && data.starts_with(&[4, 2, 0, 1])).then(|| Open { data: data.into(), base: 0, big_endian: false, without: &[] })
}

/// Whether the file is one that is unpacked here, so nothing else should do it first.
pub fn unpacks(d: &[u8]) -> bool {
    builders_open(d).is_some()
}

fn builders_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    // A save that wasn't changed stays as the game packed it.
    if unzlib(outer, BUILDERS_LEN).is_some_and(|x| x == inner) { outer.to_vec() } else { zlib(inner, 6) }
}

const VARNIR_LEN: usize = 589_232;

fn varnir_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == VARNIR_LEN && d.starts_with(&[3, 0, 2, 0, 0x21, 0, 0x21, 0]) && le16(d, 0x5B8) <= 10_000;
    ok.then(|| plain(d, 0, false))?
}

const DUCATI_LEN: usize = 4096;

fn ducati_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == DUCATI_LEN && d[0x30..].starts_with(b"DUCATI") && le32(d, 0x56C) <= 99_999_999;
    ok.then(|| plain(d, 0, false))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// Made up saves, one per layout, with nothing done yet.
    fn blank(kind: &str) -> Vec<u8> {
        let mut d;
        match kind {
            DONKEY_KONG_LAND => {
                d = vec![0; 0x2000];
                for (i, s) in d[LAND_AT..].chunks_mut(LAND_SLOT).take(3).enumerate() {
                    s[..6].copy_from_slice(b"PFLOYD");
                    s[LAND_LEVELS] = u8::from(i == 0);
                }
                land_fix(&mut d, &[]);
            }
            DKC_RETURNS_3D => {
                d = vec![0; RETURNS_LEN];
                d[0x40..0x4C].copy_from_slice(b"HSCM\x09\0\0\0\x58\x05\0\0");
                returns_fix(&mut d);
            }
            DRAGON_QUEST_7 => {
                d = vec![0; DQ7_LEN];
                d[0x10..0x14].copy_from_slice(b"FLAG");
                d[0x20] = 0xF0;
                dq7_fix(&mut d);
            }
            DRAGON_QUEST_BUILDERS => {
                let mut x = vec![0; BUILDERS_LEN];
                x[..4].copy_from_slice(&[4, 2, 0, 1]);
                put32(&mut x, 0x45020 + 4 * 2, 12 << 16 | 77);
                d = zlib(&x, 1);
            }
            DRAGON_STAR_VARNIR => {
                d = vec![0; VARNIR_LEN];
                d[..8].copy_from_slice(&[3, 0, 2, 0, 0x21, 0, 0x21, 0]);
            }
            DUCATI_WORLD => {
                d = vec![0; DUCATI_LEN];
                d[0x30..0x36].copy_from_slice(b"DUCATI");
            }
            other => panic!("no test save for {other}"),
        }
        d
    }

    fn edits(kind: &str) -> Vec<(&'static str, Value)> {
        match kind {
            DONKEY_KONG_LAND => vec![("/Slot 1/General/Current level", "2-3".into()), ("/Slot 1/Open levels/4-8", "Yes".into())],
            DKC_RETURNS_3D => vec![("/Items/Banana Coins", 999.into())],
            DRAGON_QUEST_7 => vec![("/Characters/Ruff/Max HP", 500.into()), ("/Money/Gold coins", 1_234_567.into())],
            DRAGON_QUEST_BUILDERS => vec![("/Bag/3/Count", 99.into()), ("/Builder/Max HP", 300.into())],
            DRAGON_STAR_VARNIR => vec![("/Party/Gold", 900_000_000_000u64.into()), ("/Little sisters/Pio/Growth", 9_999.into())],
            DUCATI_WORLD => vec![("/Career/Credits", 5_000_000.into())],
            other => panic!("no edit for {other}"),
        }
    }

    #[test]
    fn every_layout_reads_and_edits() {
        for l in LAYOUTS {
            let d = blank(l.kind);
            assert!(l.looks(&d) && !l.looks(&d[1..]) && !l.looks(&vec![0; d.len()]), "{}", l.kind);
            assert_eq!(LAYOUTS.iter().filter(|o| o.looks(&d)).count(), 1, "{}", l.kind);
            let mut doc = l.parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (l.kind, d.clone()));
            for (path, value) in edits(l.kind) {
                doc.set(path, value).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            assert!(out != d && l.looks(&out), "{}", l.kind);
            let again = l.parse(&out).unwrap();
            for (path, value) in edits(l.kind) {
                assert_eq!(again.view.pointer(path), Some(&value), "{} {path}", l.kind);
            }
        }
    }

    #[test]
    fn copies_follow_and_slots_not_in_use_stay_out() {
        let kind = |k: &str| LAYOUTS.iter().find(|l| l.kind == k).unwrap();
        let mut doc = kind(DKC_RETURNS_3D).parse(&blank(DKC_RETURNS_3D)).unwrap();
        doc.set("/Items/Red Balloons", 42.into()).unwrap();
        assert_eq!(le32(&doc.to_bytes().unwrap(), 0x6E8 + 0xE0), 42);
        let land = kind(DONKEY_KONG_LAND).parse(&blank(DONKEY_KONG_LAND)).unwrap();
        assert!(land.view.get("Slot 1").is_some() && land.view.get("Slot 2").is_none());
        let bag = kind(DRAGON_QUEST_BUILDERS).parse(&blank(DRAGON_QUEST_BUILDERS)).unwrap();
        assert_eq!(bag.view["Bag"], serde_json::json!({"3": {"Item number": 77, "Count": 12}}));
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for l in LAYOUTS {
            let d = blank(l.kind);
            for end in (0..d.len()).step_by(1 + d.len() / 60) {
                let _ = l.parse(&d[..end]);
            }
            for at in (0..d.len()).step_by(1 + d.len() / 60) {
                let mut d = d.clone();
                d[at] ^= 0xFF;
                let _ = l.parse(&d);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for l in LAYOUTS {
            let read = crate::formats::decode_with(&blank(l.kind), &Default::default());
            assert!(matches!(&read.content, crate::formats::Content::Tree(t) if t.kind_name == l.kind), "{}", l.kind);
            crate::edit_fuzz::edits_hold("sample", &blank(l.kind), 10);
        }
    }
}
