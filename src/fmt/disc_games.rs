//! PlayStation and PlayStation 2 games whose saves are plain tables of values, read with the text
//! files of `layouts`. What each game's file looks like and how its checksum is made:
//!
//! - Suikoden II: two blocks, no checksum.
//! - Alundra: one block, an MSB-first CRC-32 in the last four bytes.
//! - Tales of Destiny: one block; the word at 0x208 is the sum of the words from 0x200 to 0x106C.
//! - Black: three profiles of 0x778 bytes, each with the sum of its words at the end.
//! - Burnout 3: Takedown: the sum of the words in the last word. The order of the values follows
//!   burnout3-save-editor (MIT; see THIRD_PARTY_NOTICES.md).
//! - Burnout Dominator: two MSB-first CRC-32s, of the profile and of the rest.
//! - Tales of Legendia: blocks of 0x400 bytes that end with an MSB-first CRC-32.
//! - Wild Arms 4: a CRC-16 in the first two bytes.
//! - Xenosaga I, II and III: the sum of every byte times its place, plus a constant. The names in
//!   the second follow Xenosaga-2-Editor (MIT; see THIRD_PARTY_NOTICES.md).
//! - Okami: a copy of the game's memory without a checksum. Item numbers from okami-apclient
//!   (MIT; see THIRD_PARTY_NOTICES.md).
//! - Dynasty Warriors 4: the sum of the bytes in the first word.
//! - Ace Combat Zero: the sum of the bytes, each with some bits turned, in the last word.
//! - Onimusha: Dawn of Dreams: a header, ten slots and the settings, each with the sum of its bytes.
//! - Digimon Rumble Arena 2: an MD5 of the rest in the last 16 bytes.

use md5::{Digest, Md5};

use super::bytes::{le16, le32, le64, put16, put32};
use super::fields::Checksum;
use super::layouts::{always, plain, Layout, Open};
use super::ps1;
use super::sums::{crc32_bzip2, crc32_msb};

pub const SUIKODEN_2: &str = "Suikoden II save";
pub const ALUNDRA: &str = "Alundra save";
pub const TALES_OF_DESTINY: &str = "Tales of Destiny save";
pub const BLACK: &str = "Black save";
pub const BURNOUT_3: &str = "Burnout 3: Takedown save";
pub const BURNOUT_DOMINATOR: &str = "Burnout Dominator save";
pub const TALES_OF_LEGENDIA: &str = "Tales of Legendia save";
pub const WILD_ARMS_4: &str = "Wild Arms 4 save";
pub const XENOSAGA_1: &str = "Xenosaga Episode I save";
pub const XENOSAGA_2: &str = "Xenosaga Episode II save";
pub const XENOSAGA_3: &str = "Xenosaga Episode III save";
pub const OKAMI_PS2: &str = "Okami (PlayStation 2) save";
pub const DYNASTY_WARRIORS_4: &str = "Dynasty Warriors 4 save";
pub const ACE_COMBAT_ZERO: &str = "Ace Combat Zero save";
pub const ONIMUSHA_DOD: &str = "Onimusha: Dawn of Dreams save";
pub const DIGIMON_RUMBLE_ARENA_2: &str = "Digimon Rumble Arena 2 save";

macro_rules! layout {
    ($kind:ident, $file:literal, $open:expr, $used:expr, $sum:expr) => {
        Layout { kind: $kind, text: include_str!(concat!("layouts/", $file, ".txt")), open: $open, put: None, used: $used, checksum: $sum, note: "" }
    };
}

pub const LAYOUTS: &[Layout] = &[
    layout!(SUIKODEN_2, "suikoden_2", suikoden_open, always, Checksum::None),
    layout!(ALUNDRA, "alundra", alundra_open, always, Checksum::Custom(alundra_fix)),
    layout!(TALES_OF_DESTINY, "tales_of_destiny", destiny_open, always, Checksum::Custom(destiny_fix)),
    layout!(BLACK, "black", black_open, |s| s[BLACK_NAME] != 0, Checksum::Custom(black_fix)),
    layout!(BURNOUT_3, "burnout_3", burnout_open, always, Checksum::Custom(burnout_fix)),
    layout!(BURNOUT_DOMINATOR, "burnout_dominator", dominator_open, always, Checksum::Custom(dominator_fix)),
    layout!(TALES_OF_LEGENDIA, "tales_of_legendia", legendia_open, always, Checksum::Custom(legendia_fix)),
    layout!(WILD_ARMS_4, "wild_arms_4", wild_arms_open, always, Checksum::Custom(wild_arms_fix)),
    layout!(XENOSAGA_1, "xenosaga_1", |d| xeno_open(d, &XENO[0]), always, Checksum::Custom(|d| xeno_fix(d, &XENO[0]))),
    layout!(XENOSAGA_2, "xenosaga_2", |d| xeno_open(d, &XENO[1]), always, Checksum::Custom(|d| xeno_fix(d, &XENO[1]))),
    layout!(XENOSAGA_3, "xenosaga_3", |d| xeno_open(d, &XENO[2]), always, Checksum::Custom(|d| xeno_fix(d, &XENO[2]))),
    layout!(OKAMI_PS2, "okami_ps2", okami_open, always, Checksum::None),
    layout!(DYNASTY_WARRIORS_4, "dynasty_warriors_4", dw4_open, always, Checksum::Custom(dw4_fix)),
    layout!(ACE_COMBAT_ZERO, "ace_combat_zero", ace_open, always, Checksum::Custom(ace_fix)),
    layout!(ONIMUSHA_DOD, "onimusha_dod", onimusha_open, |s| s[ONIMUSHA_BAG..ONIMUSHA_MONEY].iter().any(|b| *b != 0), Checksum::Custom(onimusha_fix)),
    layout!(DIGIMON_RUMBLE_ARENA_2, "digimon_rumble_arena_2", digimon_open, always, Checksum::Custom(digimon_fix)),
];

fn bytes_sum(d: &[u8]) -> u32 {
    d.iter().fold(0, |a, b| a.wrapping_add(u32::from(*b)))
}

fn words_sum(d: &[u8]) -> u32 {
    d.chunks_exact(4).fold(0, |a, w| a.wrapping_add(le32(w, 0)))
}

fn suikoden_open(d: &[u8]) -> Option<Open<'_>> {
    let level = |i: usize| d[0xA64 + 0x24 * i];
    let ok = ps1::is_save(d, 2) && ps1::title(d).starts_with("SUIKODEN2") && le32(d, 0x16CA) <= 999_999 && (0..82).all(|i| level(i) <= 99);
    ok.then(|| plain(d, 0, false))?
}

const ALUNDRA_SUM: usize = 0x1FFC;

fn alundra_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = ps1::is_save(d, 1) && ps1::title(d).starts_with("ALUNDRA") && le32(d, ALUNDRA_SUM) == crc32_bzip2(&d[..ALUNDRA_SUM]) && (1..=50).contains(&le16(d, 0x746));
    ok.then(|| plain(d, 0, false))?
}

fn alundra_fix(d: &mut Vec<u8>) {
    let sum = crc32_bzip2(&d[..ALUNDRA_SUM]);
    put32(d, ALUNDRA_SUM, sum);
}

const DESTINY: std::ops::Range<usize> = 0x200..0x106C;
const DESTINY_SUM: usize = 0x208;

fn destiny_sum(d: &[u8]) -> u32 {
    words_sum(&d[DESTINY]).wrapping_sub(le32(d, DESTINY_SUM))
}

fn destiny_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = ps1::is_save(d, 1) && ps1::title(d).starts_with("Tales of Destiny") && le32(d, DESTINY_SUM) == destiny_sum(d);
    ok.then(|| plain(d, 0, false))?
}

fn destiny_fix(d: &mut Vec<u8>) {
    let sum = destiny_sum(d);
    put32(d, DESTINY_SUM, sum);
}

const BLACK_PROFILE: usize = 0x778;
const BLACK_SUM: usize = 0x770;
const BLACK_NAME: usize = 0xD0;

fn black_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 3 * BLACK_PROFILE && d.chunks(BLACK_PROFILE).all(|p| le32(p, 0) == 0x26 && le32(p, 4) == 0x778 && le32(p, BLACK_SUM) == words_sum(&p[..BLACK_SUM]));
    ok.then(|| plain(d, 0, false))?
}

fn black_fix(d: &mut Vec<u8>) {
    for p in d.chunks_mut(BLACK_PROFILE) {
        let sum = words_sum(&p[..BLACK_SUM]);
        put32(p, BLACK_SUM, sum);
    }
}

const BURNOUT_SUM: usize = 0xF148;

fn burnout_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == BURNOUT_SUM + 4 && le32(d, 0) == 0x10 && le32(d, BURNOUT_SUM) == words_sum(&d[..BURNOUT_SUM]);
    ok.then(|| plain(d, 0, false))?
}

fn burnout_fix(d: &mut Vec<u8>) {
    let sum = words_sum(&d[..BURNOUT_SUM]);
    put32(d, BURNOUT_SUM, sum);
}

const DOMINATOR_LEN: usize = 43_996;
/// Where a checksum is, and what it covers.
const DOMINATOR_SUMS: [(usize, std::ops::Range<usize>); 2] = [(0x10, 0x1C..0xD8), (0x14, 0xDC..0xABD8)];

fn dominator_open(d: &[u8]) -> Option<Open<'_>> {
    // A few saves went through tools that left the second checksum alone, so one is enough here.
    let ok = d.len() == DOMINATOR_LEN && d.starts_with(b"20CM") && DOMINATOR_SUMS.iter().any(|(at, r)| le32(d, *at) == crc32_bzip2(&d[r.clone()]));
    ok.then(|| plain(d, 0, false))?
}

fn dominator_fix(d: &mut Vec<u8>) {
    for (at, r) in DOMINATOR_SUMS {
        let sum = crc32_bzip2(&d[r]);
        put32(d, at, sum);
    }
}

const LEGENDIA_BLOCK: usize = 0x400;

fn legendia_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 5 * LEGENDIA_BLOCK && d.chunks(LEGENDIA_BLOCK).all(|b| le32(b, LEGENDIA_BLOCK - 4) == crc32_bzip2(&b[..LEGENDIA_BLOCK - 4])) && d[0xEC] > 0;
    ok.then(|| plain(d, 0, false))?
}

fn legendia_fix(d: &mut Vec<u8>) {
    for b in d.chunks_mut(LEGENDIA_BLOCK) {
        let sum = crc32_bzip2(&b[..LEGENDIA_BLOCK - 4]);
        put32(b, LEGENDIA_BLOCK - 4, sum);
    }
}

/// CRC-16 (polynomial 0x1021) from 0x3C3F.
fn wild_arms_sum(d: &[u8]) -> u16 {
    d[4..].iter().fold(0x3C3F, |c, b| {
        (0..8).fold(c ^ (u16::from(*b) << 8), |c, _| if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 })
    })
}

fn wild_arms_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 0x2000 && le16(d, 2) == 0 && (1..=100).contains(&le16(d, 0x83A)) && le16(d, 0) == wild_arms_sum(d);
    ok.then(|| plain(d, 0, false))?
}

fn wild_arms_fix(d: &mut Vec<u8>) {
    let sum = wild_arms_sum(d);
    put16(d, 0, sum);
}

struct Xeno {
    len: usize,
    /// What the first byte counts for.
    first: u64,
    plus: u64,
}

const XENO: [Xeno; 3] = [
    Xeno { len: 91_056, first: 0, plus: 0x0AD2_78E0 },
    Xeno { len: 20_832, first: 1, plus: 0x0268_5A20 },
    Xeno { len: 78_000, first: 1, plus: 0xFFFF_FF4B_637C_FCE0 },
];
const XENO_SUM: std::ops::Range<usize> = 8..16;

fn xeno_sum(d: &[u8], x: &Xeno) -> u64 {
    let places = d.iter().zip(x.first..).enumerate().filter(|(i, _)| !XENO_SUM.contains(i));
    places.fold(x.plus, |a, (_, (b, n))| a.wrapping_add(u64::from(*b) * n))
}

fn xeno_open<'a>(d: &'a [u8], x: &Xeno) -> Option<Open<'a>> {
    (d.len() == x.len && le64(d, XENO_SUM.start) == xeno_sum(d, x)).then(|| plain(d, 0, false))?
}

fn xeno_fix(d: &mut Vec<u8>, x: &Xeno) {
    let sum = xeno_sum(d, x);
    d[XENO_SUM].copy_from_slice(&sum.to_le_bytes());
}

const OKAMI_LEN: usize = 54_272;
/// The rest of the file is filled with 0xEF from here on.
const OKAMI_FILL: usize = 0xB480;

fn okami_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == OKAMI_LEN
        && d[OKAMI_FILL..].iter().all(|b| *b == 0xEF)
        && (1..=9_999).contains(&le16(d, 0x1A))
        && le16(d, 0x1E) <= 9_999
        && (1..=153_600).contains(&le32(d, 0xEC))
        && le32(d, 0xF0) <= 99_999_999;
    ok.then(|| plain(d, 0, false))?
}

fn dw4_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 32_032 && le32(d, 0) != 0 && le32(d, 0) == bytes_sum(&d[4..]) && (0..42).all(|i| d[0xD1 + 0x18 * i] != 0);
    ok.then(|| plain(d, 0, false))?
}

fn dw4_fix(d: &mut Vec<u8>) {
    let sum = bytes_sum(&d[4..]);
    put32(d, 0, sum);
}

const ACE_SUM: usize = 0x153AC;

fn ace_sum(d: &[u8]) -> u32 {
    d[..ACE_SUM].iter().fold(0, |a, b| a.wrapping_add(u32::from(b ^ 0xAA)))
}

fn ace_open(d: &[u8]) -> Option<Open<'_>> {
    (d.len() == ACE_SUM + 4 && le32(d, ACE_SUM) == ace_sum(d)).then(|| plain(d, 0, false))?
}

fn ace_fix(d: &mut Vec<u8>) {
    let sum = ace_sum(d);
    put32(d, ACE_SUM, sum);
}

const ONIMUSHA_HEAD: usize = 0x90;
const ONIMUSHA_SLOT: usize = 0x5EB0;
const ONIMUSHA_SETTINGS: usize = 0x330;
const ONIMUSHA_BAG: usize = 0xD08;
const ONIMUSHA_MONEY: usize = 0x2F38;

/// The header, the ten slots and the settings: where each starts and its length. The last eight
/// bytes of each are the sum of the others.
fn onimusha_parts() -> impl Iterator<Item = (usize, usize)> {
    let slots = (0..10).map(|i| (ONIMUSHA_HEAD + i * ONIMUSHA_SLOT, ONIMUSHA_SLOT));
    std::iter::once((0, ONIMUSHA_HEAD)).chain(slots).chain([(ONIMUSHA_HEAD + 10 * ONIMUSHA_SLOT, ONIMUSHA_SETTINGS)])
}

fn onimusha_open(d: &[u8]) -> Option<Open<'_>> {
    let sizes = [ONIMUSHA_HEAD, ONIMUSHA_SETTINGS, ONIMUSHA_SLOT];
    let ok = d.len() == ONIMUSHA_HEAD + 10 * ONIMUSHA_SLOT + ONIMUSHA_SETTINGS
        && sizes.iter().enumerate().all(|(i, n)| le32(d, 0x18 + 4 * i) as usize == *n)
        && onimusha_parts().all(|(at, n)| le32(d, at + n - 8) == bytes_sum(&d[at..at + n - 8]));
    ok.then(|| plain(d, ONIMUSHA_HEAD as isize, false))?
}

fn onimusha_fix(d: &mut Vec<u8>) {
    for (at, n) in onimusha_parts() {
        let sum = bytes_sum(&d[at..at + n - 8]);
        put32(d, at + n - 8, sum);
    }
}

const DIGIMON_SUM: usize = 360;

fn digimon_open(d: &[u8]) -> Option<Open<'_>> {
    (d.len() == DIGIMON_SUM + 16 && Md5::digest(&d[..DIGIMON_SUM])[..] == d[DIGIMON_SUM..]).then(|| plain(d, 0, false))?
}

fn digimon_fix(d: &mut Vec<u8>) {
    let sum = Md5::digest(&d[..DIGIMON_SUM]);
    d[DIGIMON_SUM..].copy_from_slice(&sum);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ps1_block(blocks: usize, title: &str) -> Vec<u8> {
        let mut d = vec![0; blocks * 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        for (i, c) in title.bytes().enumerate() {
            let w: u16 = match c {
                b'A'..=b'Z' => 0x8260 + u16::from(c - b'A'),
                b'a'..=b'z' => 0x8281 + u16::from(c - b'a'),
                b'0'..=b'9' => 0x824F + u16::from(c - b'0'),
                _ => 0x8140,
            };
            d[4 + 2 * i..6 + 2 * i].copy_from_slice(&w.to_be_bytes());
        }
        d
    }

    /// Made up saves, one per layout, with nothing done yet.
    fn blank(kind: &str) -> Vec<u8> {
        let mut d;
        match kind {
            SUIKODEN_2 => d = ps1_block(2, "SUIKODEN2"),
            ALUNDRA => {
                d = ps1_block(1, "ALUNDRA");
                d[0x746] = 10;
            }
            TALES_OF_DESTINY => d = ps1_block(1, "Tales of Destiny"),
            BLACK => {
                d = vec![0; 3 * BLACK_PROFILE];
                for p in d.chunks_mut(BLACK_PROFILE) {
                    (p[0], p[4], p[5]) = (0x26, 0x78, 7);
                }
                d[BLACK_NAME..BLACK_NAME + 6].copy_from_slice(b"Player");
            }
            BURNOUT_3 => {
                d = vec![0; BURNOUT_SUM + 4];
                d[0] = 0x10;
            }
            BURNOUT_DOMINATOR => {
                d = vec![0; DOMINATOR_LEN];
                d[..4].copy_from_slice(b"20CM");
            }
            TALES_OF_LEGENDIA => {
                d = vec![0; 5 * LEGENDIA_BLOCK];
                d[0xEC] = 1;
            }
            WILD_ARMS_4 => {
                d = vec![0; 0x2000];
                d[0x83A] = 1;
            }
            XENOSAGA_1 => d = vec![0; XENO[0].len],
            XENOSAGA_2 => d = vec![0; XENO[1].len],
            XENOSAGA_3 => d = vec![0; XENO[2].len],
            OKAMI_PS2 => {
                d = vec![0; OKAMI_LEN];
                d[OKAMI_FILL..].fill(0xEF);
                put16(&mut d, 0x1A, 900);
                put32(&mut d, 0xEC, 46_080);
            }
            DYNASTY_WARRIORS_4 => {
                d = vec![0; 32_032];
                for i in 0..42 {
                    d[0xD1 + 0x18 * i] = 160;
                }
            }
            ACE_COMBAT_ZERO => d = vec![0; ACE_SUM + 4],
            ONIMUSHA_DOD => {
                d = vec![0; ONIMUSHA_HEAD + 10 * ONIMUSHA_SLOT + ONIMUSHA_SETTINGS];
                for (at, n) in [(0x18, ONIMUSHA_HEAD), (0x1C, ONIMUSHA_SETTINGS), (0x20, ONIMUSHA_SLOT)] {
                    put32(&mut d, at, n as u32);
                }
                d[ONIMUSHA_HEAD + ONIMUSHA_BAG] = 3;
            }
            DIGIMON_RUMBLE_ARENA_2 => d = vec![0; DIGIMON_SUM + 16],
            other => panic!("no test save for {other}"),
        }
        let l = LAYOUTS.iter().find(|l| l.kind == kind).unwrap();
        if let Checksum::Custom(fix) = &l.checksum {
            fix(&mut d);
        }
        d
    }

    fn edit(kind: &str) -> (&'static str, serde_json::Value) {
        match kind {
            SUIKODEN_2 => ("/Characters/Nanami/Level", 60.into()),
            ALUNDRA => ("/Gear/Ice Wand", "Yes".into()),
            TALES_OF_DESTINY => ("/Characters/Rutee/Max HP", 4_000.into()),
            BLACK => ("/Slot 1/Hard/Naszran Town/Headshots", 47.into()),
            BURNOUT_3 => ("/Driver/Burnout points", 1_000_000.into()),
            BURNOUT_DOMINATOR => ("/Events/Event 3", "Gold".into()),
            TALES_OF_LEGENDIA => ("/Characters/Chloe/Level", 40.into()),
            WILD_ARMS_4 => ("/Characters/Yulie/HP", 5_000.into()),
            XENOSAGA_1 => ("/Items/Med Kit DX", 99.into()),
            XENOSAGA_2 => ("/Party/Gold", 500_000.into()),
            XENOSAGA_3 => ("/Growth/chaos/Skill points", 9_999.into()),
            OKAMI_PS2 => ("/Supplies/Golden Peach", 12.into()),
            DYNASTY_WARRIORS_4 => ("/Officers/Zhao Yun/Points", 65_000.into()),
            ACE_COMBAT_ZERO => ("/Pilot/Credits", 9_999_999.into()),
            ONIMUSHA_DOD => ("/Slot 1/Party/Money", 1_000_000.into()),
            _ => ("/Unlocks/Omnimon", "Yes".into()),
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
            let (path, value) = edit(l.kind);
            doc.set(path, value.clone()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(out != d && l.looks(&out), "{}", l.kind);
            assert_eq!(l.parse(&out).unwrap().view.pointer(path), Some(&value), "{}", l.kind);
        }
    }

    #[test]
    fn bags_show_a_few_empty_places_and_records_not_in_use_stay_out() {
        let l = LAYOUTS.iter().find(|l| l.kind == WILD_ARMS_4).unwrap();
        let mut d = blank(WILD_ARMS_4);
        put16(&mut d, 0xEBE + 8, 3);
        wild_arms_fix(&mut d);
        let doc = l.parse(&d).unwrap();
        assert_eq!(doc.view["Battle items"].as_object().unwrap().len(), 8);
        let l = LAYOUTS.iter().find(|l| l.kind == XENOSAGA_2).unwrap();
        let mut d = blank(XENOSAGA_2);
        d[0x1174 + 0x1E + 2 * 0x108] = 6;
        xeno_fix(&mut d, &XENO[1]);
        let doc = l.parse(&d).unwrap();
        assert_eq!(doc.view["Characters"].as_object().unwrap().keys().collect::<Vec<_>>(), ["Shion"]);
    }

    #[test]
    fn health_with_gear_follows() {
        let mut doc = LAYOUTS.iter().find(|l| l.kind == TALES_OF_DESTINY).unwrap().parse(&blank(TALES_OF_DESTINY)).unwrap();
        doc.set("/Characters/Stahn/Max HP", 5_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((le16(&out, 0x362 + 0x2A), le16(&out, 0x362 + 0x2C)), (5_000, 5_000));
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for l in LAYOUTS {
            let d = blank(l.kind);
            for end in (0..d.len()).step_by(1 + d.len() / 200) {
                let _ = l.parse(&d[..end]);
            }
            for at in (0..d.len()).step_by(1 + d.len() / 200) {
                let mut d = d.clone();
                d[at] ^= 0xFF;
                let _ = l.parse(&d);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for l in LAYOUTS {
            crate::edit_fuzz::edits_hold("sample", &blank(l.kind), 10);
        }
    }
}
