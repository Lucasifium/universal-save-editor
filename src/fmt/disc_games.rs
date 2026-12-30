//! PlayStation, PlayStation 2, Wii and handheld games whose saves are plain tables of values, read with the text
//! files of `layouts`. What each game's file looks like and how its checksum is made:
//!
//! - Suikoden II: two blocks, no checksum.
//! - Alundra: one block, an MSB-first CRC-32 in the last four bytes.
//! - Tales of Destiny: one block; the word at 0x208 is the sum of the words from 0x200 to 0x106C.
//! - Black: three profiles of 0x778 bytes, each with the sum of its words at the end.
//! - Burnout 3: Takedown: the sum of the words in the last word. The order of the values follows
//!   burnout3-save-editor (MIT; see THIRD_PARTY_NOTICES.md).
//! - Burnout Dominator: two MSB-first CRC-32s, of the profile and of the rest.
//! - Tales of Legendia: four blocks of 0x400 bytes that end with an MSB-first CRC-32, and an empty one.
//! - Wild Arms 4: a CRC-16 in the first two bytes.
//! - Xenosaga I, II and III: the sum of every byte times its place, plus a constant. The names in
//!   the second follow Xenosaga-2-Editor (MIT; see THIRD_PARTY_NOTICES.md).
//! - Okami: a copy of the game's memory without a checksum. Item numbers from okami-apclient
//!   (MIT; see THIRD_PARTY_NOTICES.md).
//! - Dynasty Warriors 4: the sum of the bytes in the first word.
//! - Ace Combat Zero: the sum of the bytes, each with some bits turned, in the last word.
//! - Onimusha: Dawn of Dreams: a header, ten slots and the settings, each with the sum of its bytes.
//! - Digimon Rumble Arena 2: an MD5 of the rest in the last 16 bytes.
//! - Star Ocean: The Second Story: the values from 0x382 with runs of zeros packed, their packed
//!   length at 0x380 and their end at 0x21A. The word at 0x214 is the sum of the bytes before that
//!   end, the word at 0x210 the sum of the bytes from 0x200 to 0x280; both leave themselves and the
//!   two bytes at 0x218 out.
//! - WarioWare, Inc. (Game Boy Advance): the sum of the words up to 0x404 at 8. Names and places
//!   follow RyudoSynbios/game-tools-collection (MIT; see THIRD_PARTY_NOTICES.md).
//! - Naruto Shippuden: Ultimate Ninja 5: the 16 bits at 2 are the sum of the other bytes.
//! - Fatal Frame III: no checksum. The items come first, the points and the time further on.
//! - Tekken 5: an MSB-first CRC-32 of the first 0x5780 bytes behind them.
//! - Silent Hill 2: the save is mixed with a 40-byte key that sits in the middle of it. How it is
//!   mixed and summed follows sh2SaveTools (MIT; see THIRD_PARTY_NOTICES.md).
//! - Super Mario Advance 4: a first block with a byte sum, then three games of 0x1000 bytes. A game
//!   is there twice, and the sum in the first copy counts both. The bag, the coins and what lies
//!   between them are in the order of the NES game.
//! - Mortal Kombat: Deadly Alliance: eight profiles behind the settings, the same in the American
//!   and European PlayStation 2 saves and the GameCube one but for where they start.
//! - SpongeBob SquarePants: Battle for Bikini Bottom: named blocks behind an MSB-first CRC-32. The
//!   player's block is written bit by bit behind one flag, so every number sits one bit further on.
//!   The names and order follow the bfbb decompilation (CC0; see THIRD_PARTY_NOTICES.md).
//! - Super Paper Mario (Wii): the sum of the bytes at the end, and the same sum with every bit
//!   turned. Places, limits and item numbers follow spm-headers (MIT) and spm-decomp (CC0; see
//!   THIRD_PARTY_NOTICES.md).

use md5::{Digest, Md5};

use super::bytes::{be32, le16, le32, le64, put16, put32};
use super::fields::Checksum;
use super::layouts::{always, plain, Layout, Open};
use super::ps1;
use super::sums::{bytes_sum, crc16_ccitt, crc32_bzip2, crc32_msb};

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
pub const STAR_OCEAN_2: &str = "Star Ocean: The Second Story save";
pub const WARIOWARE: &str = "WarioWare, Inc. save";
pub const NARUTO_UN5: &str = "Naruto Shippuden: Ultimate Ninja 5 save";
pub const FATAL_FRAME_3: &str = "Fatal Frame III save";
pub const TEKKEN_5: &str = "Tekken 5 save";
pub const BATTLE_FOR_BIKINI_BOTTOM: &str = "Battle for Bikini Bottom save";
pub const SUPER_MARIO_ADVANCE_4: &str = "Super Mario Advance 4 save";
pub const MORTAL_KOMBAT_DA: &str = "Mortal Kombat: Deadly Alliance save";
pub const SUPER_PAPER_MARIO: &str = "Super Paper Mario save";
pub const SILENT_HILL_2: &str = "Silent Hill 2 (PlayStation 2) save";
/// The PC game and the Xbox one, which share a list of supplies with one gun more.
pub const SILENT_HILL_2_PC: &str = "Silent Hill 2 (2001) save";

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
    Layout { kind: STAR_OCEAN_2, text: include_str!("layouts/star_ocean_2.txt"), open: ocean_open, put: Some(ocean_put), used: always, checksum: Checksum::None, note: "" },
    layout!(WARIOWARE, "warioware", wario_open, always, Checksum::Custom(wario_fix)),
    layout!(NARUTO_UN5, "naruto_un5", naruto_open, always, Checksum::Custom(naruto_fix)),
    layout!(FATAL_FRAME_3, "fatal_frame_3", fatal_open, always, Checksum::None),
    layout!(TEKKEN_5, "tekken_5", tekken_open, always, Checksum::Custom(tekken_fix)),
    layout!(BATTLE_FOR_BIKINI_BOTTOM, "battle_for_bikini_bottom", sponge_open, always, Checksum::Custom(sponge_fix)),
    layout!(SUPER_MARIO_ADVANCE_4, "super_mario_advance_4", mario_open, mario_used, Checksum::Against(mario_fix)),
    layout!(MORTAL_KOMBAT_DA, "mortal_kombat_da", kombat_open, kombat_used, Checksum::None),
    layout!(SUPER_PAPER_MARIO, "super_paper_mario", paper_open, always, Checksum::Custom(paper_fix)),
    Layout { kind: SILENT_HILL_2_PC, text: include_str!("layouts/silent_hill_2_pc.txt"), open: hill_pc_open, put: Some(hill_put), used: always, checksum: Checksum::None, note: crate::i18n::tx("Close the game first.") },
    Layout { kind: SILENT_HILL_2, text: include_str!("layouts/silent_hill_2.txt"), open: hill_open, put: Some(hill_put), used: always, checksum: Checksum::None, note: "" },
];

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
/// The fifth block holds nothing, and its checksum never changes.
const LEGENDIA_BLOCKS: usize = 4;

fn legendia_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 5 * LEGENDIA_BLOCK && d.chunks(LEGENDIA_BLOCK).take(LEGENDIA_BLOCKS).all(|b| le32(b, LEGENDIA_BLOCK - 4) == crc32_bzip2(&b[..LEGENDIA_BLOCK - 4])) && d[0xEC] > 0;
    ok.then(|| plain(d, 0, false))?
}

fn legendia_fix(d: &mut Vec<u8>) {
    for b in d.chunks_mut(LEGENDIA_BLOCK).take(LEGENDIA_BLOCKS) {
        let sum = crc32_bzip2(&b[..LEGENDIA_BLOCK - 4]);
        put32(b, LEGENDIA_BLOCK - 4, sum);
    }
}

/// CRC-16 (polynomial 0x1021) from 0x3C3F.
fn wild_arms_sum(d: &[u8]) -> u16 {
    crc16_ccitt(0x3C3F, &d[4..])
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
    let ok = d.len() == 32_032 && le32(d, 0) != 0 && le32(d, 0) == bytes_sum(&d[4..]) && (0..42).all(|i| d[0xB8 + 0x18 * i] <= 1 && d[0xB9 + 0x18 * i] != 0);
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

const OCEAN_SUMS: usize = 0x210;
const OCEAN_END: usize = 0x21A;
const OCEAN_DATA: usize = 0x382;
const OCEAN_LEN: usize = 0x1B88;

/// Two zeros and a number stand for that many zeros more than two.
fn ocean_unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(OCEAN_LEN);
    let mut i = 0;
    while i < d.len() && out.len() <= OCEAN_LEN {
        if d[i] == 0 && d.get(i + 1) == Some(&0) {
            out.resize(out.len() + 2 + usize::from(*d.get(i + 2)?), 0);
            i += 3;
        } else {
            out.push(d[i]);
            i += 1;
        }
    }
    (out.len() == OCEAN_LEN).then_some(out)
}

fn ocean_pack(d: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut i = 0;
    while i < d.len() {
        let zeros = d[i..].iter().take(256).take_while(|b| **b == 0).count();
        match zeros {
            0 => out.push(d[i]),
            1 => out.push(0),
            n => out.extend([0, 0, (n - 2) as u8]),
        }
        i += zeros.max(1);
    }
    out
}

fn ocean_sums(d: &[u8], end: usize) -> [u32; 2] {
    let marker = bytes_sum(&d[OCEAN_SUMS + 8..OCEAN_END]);
    let all = bytes_sum(&d[..end]) - bytes_sum(&d[OCEAN_SUMS..OCEAN_SUMS + 8]) - marker;
    let head = bytes_sum(&d[0x200..OCEAN_SUMS]) + bytes_sum(&all.to_le_bytes()) + bytes_sum(&d[OCEAN_SUMS + 8..0x280]) - marker;
    [head, all]
}

fn ocean_open(d: &[u8]) -> Option<Open<'_>> {
    if !ps1::is_save(d, 1) || !d[0x200..].starts_with(b"STAR OCEAN") {
        return None;
    }
    let end = usize::from(le16(d, OCEAN_END));
    if !(OCEAN_DATA..=d.len()).contains(&end) || usize::from(le16(d, OCEAN_DATA - 2)) != end - OCEAN_DATA || ocean_sums(d, end) != [le32(d, OCEAN_SUMS), le32(d, OCEAN_SUMS + 4)] {
        return None;
    }
    Some(Open { data: ocean_unpack(&d[OCEAN_DATA..end])?.into(), base: 0, big_endian: false, without: &[] })
}

fn ocean_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    let packed = ocean_pack(inner);
    let end = OCEAN_DATA + packed.len();
    if end > out.len() {
        return vec![];
    }
    out[OCEAN_DATA..end].copy_from_slice(&packed);
    put16(&mut out, OCEAN_DATA - 2, packed.len() as u16);
    put16(&mut out, OCEAN_END, end as u16);
    let sums = ocean_sums(&out, end);
    put32(&mut out, OCEAN_SUMS, sums[0]);
    put32(&mut out, OCEAN_SUMS + 4, sums[1]);
    out
}

const WARIO_LEN: usize = 0x404;
const WARIO_SUM: usize = 8;

fn wario_sum(d: &[u8]) -> u32 {
    words_sum(&d[..WARIO_LEN]).wrapping_sub(le32(d, WARIO_SUM))
}

fn wario_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = matches!(d.len(), 0x8000 | 0x10000) && d.starts_with(b"MIW") && le32(d, 4) == WARIO_LEN as u32 && le32(d, WARIO_SUM) == wario_sum(d);
    ok.then(|| plain(d, 0, false))?
}

fn wario_fix(d: &mut Vec<u8>) {
    let sum = wario_sum(d);
    put32(d, WARIO_SUM, sum);
}

const NARUTO_LEN: usize = 0x2400;

fn naruto_sum(d: &[u8]) -> u16 {
    (bytes_sum(&d[..2]) + bytes_sum(&d[4..])) as u16
}

fn naruto_open(d: &[u8]) -> Option<Open<'_>> {
    (d.len() == NARUTO_LEN && le16(d, 0) == 3 && le16(d, 2) == naruto_sum(d)).then(|| plain(d, 0, false))?
}

fn naruto_fix(d: &mut Vec<u8>) {
    let sum = naruto_sum(d);
    put16(d, 2, sum);
}

fn fatal_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 63_474
        && (0..8).all(|i| le16(d, 2 * i) <= 999)
        && (0x233..0x249).all(|i| d[i] <= 2)
        && (1..=999_999).contains(&le32(d, 0x626C))
        && le32(d, 0x6274) <= 999
        && le32(d, 0x6278) < 60
        && le32(d, 0x627C) < 60;
    ok.then(|| plain(d, 0, false))?
}

const TEKKEN_SUM: usize = 0x5780;

fn tekken_open(d: &[u8]) -> Option<Open<'_>> {
    (d.len() == TEKKEN_SUM + 4 && le32(d, TEKKEN_SUM) == crc32_bzip2(&d[..TEKKEN_SUM])).then(|| plain(d, 0, false))?
}

fn tekken_fix(d: &mut Vec<u8>) {
    let sum = crc32_bzip2(&d[..TEKKEN_SUM]);
    put32(d, TEKKEN_SUM, sum);
}

const MARIO_GAMES: usize = 0x1000;
const MARIO_GAME: usize = 0x1000;
/// Where the second copy of a game starts in its place.
const MARIO_COPY: usize = 0x800;

fn mario_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = matches!(d.len(), 0x1_0000 | 0x2_0000) && d.starts_with(b"SMA4MW") && le32(d, 8) == bytes_sum(&d[..8]).wrapping_add(bytes_sum(&d[12..0x7F4]));
    ok.then(|| plain(d, MARIO_GAMES as isize, false))?
}

fn mario_sum(s: &[u8]) -> u16 {
    (bytes_sum(&s[..4]) + bytes_sum(&s[6..MARIO_GAME])) as u16
}

fn mario_used(s: &[u8]) -> bool {
    s.starts_with(b"M3") && s[3] == b'0' && s[6..8] != [0xFF; 2] && le16(s, 4) == mario_sum(s)
}

fn mario_fix(d: &mut Vec<u8>, was: &[u8]) {
    for (s, was) in d[MARIO_GAMES..][..3 * MARIO_GAME].chunks_mut(MARIO_GAME).zip(was[MARIO_GAMES..].chunks(MARIO_GAME)) {
        if s != was {
            let (first, second) = s.split_at_mut(MARIO_COPY);
            second.copy_from_slice(first);
            put16(second, 4, 0);
            let sum = mario_sum(s);
            put16(s, 4, sum);
        }
    }
}

const KOMBAT_PROFILE: usize = 0x1FC;

fn kombat_open(d: &[u8]) -> Option<Open<'_>> {
    let (base, big) = match d.len() {
        0x1010 => (0x2C, false),
        0x1014 => (0x30, false),
        0x2040 if d.starts_with(b"GMK") => (0x8AC, true),
        _ => return None,
    };
    // Every profile holds the same list of single bits.
    let ok = (0..8).all(|i| {
        let at = base + KOMBAT_PROFILE * i;
        (0..3).all(|k| {
            let n = le32(d, at + 0x168 + 12 * k);
            (if big { n.swap_bytes() } else { n }) == 0x80 << k
        })
    });
    ok.then(|| plain(d, base as isize, big))?
}

fn kombat_used(s: &[u8]) -> bool {
    s[1] != 0 && !s[1..].starts_with(b"EMPTY")
}

/// The number of golden spatulas in the block the save menu reads.
const SPONGE_MENU: usize = 0x5C;
const SPONGE_PLAYER: usize = 328;

pub(super) fn sponge_sum(d: &[u8]) -> u32 {
    crc32_msb(!0, &d[16..])
}

/// Where the player's block starts.
pub(super) fn sponge_player(d: &[u8]) -> Option<usize> {
    let mut at = 16;
    while let Some(h) = d.get(at..at + 12) {
        let len = le32(h, 4) as usize;
        if h.starts_with(b"RYLP") {
            return (len == SPONGE_PLAYER && at + 12 + len <= d.len()).then_some(at + 12);
        }
        at = at.checked_add(12)?.checked_add(len)?;
        if at >= d.len() {
            break;
        }
    }
    None
}

fn sponge_open(d: &[u8]) -> Option<Open<'_>> {
    tadg_open(d, 0x6E)
}

/// A save of the engine this game shares with Scooby-Doo! Night of 100 Frights, told apart by the
/// number at 24.
pub(super) fn tadg_open(d: &[u8], game: u32) -> Option<Open<'_>> {
    let ok = d.len() >= 28 && d.starts_with(b"TADG\x01\0\0\0") && d.get(16..20) == Some(b"RDEL") && le32(d, 8) as usize == d.len() && le32(d, 24) == game && le32(d, 12) == sponge_sum(d);
    let at = sponge_player(d).filter(|_| ok)?;
    plain(d, at as isize, false)
}

fn sponge_fix(d: &mut Vec<u8>) {
    if let Some(at) = sponge_player(d) {
        let spatulas = le32(d, at + 12) >> 1;
        put32(d, SPONGE_MENU, spatulas);
        let sum = sponge_sum(d);
        put32(d, 12, sum);
    }
}

const HILL_LEN: usize = 0x2000;
/// Everything behind the two words of the header, the key included.
const HILL_BODY: std::ops::Range<usize> = 8..0x1FF0;
const HILL_KEY: usize = 40;
const HILL_DATA: usize = 0x1FC0;
/// Where a release keeps its values.
struct HillPlaces {
    items: usize,
    /// The health, the most it can be and the first as a percentage of the second, three f32s.
    health: usize,
    /// A copy of the health that belongs to Maria.
    maria: Option<usize>,
}

/// The first two are PlayStation 2 releases, the third is the Xbox one and the last the PC one.
const HILL_PLACES: [HillPlaces; 4] = [
    HillPlaces { items: 0x55A, health: 0x63C, maria: None },
    HillPlaces { items: 0x55A, health: 0x64C, maria: None },
    HillPlaces { items: 0x55A, health: 0x640, maria: Some(0x588) },
    HillPlaces { items: 0x56E, health: 0x654, maria: Some(0x59C) },
];
/// Where the supplies are in a release whose health isn't known, and two equal numbers with a
/// fraction that only this release has.
const HILL_LATER: (usize, usize) = (0x562, 0x598);
/// The supplies and the health percentage are read from a copy in front of the data.
const HILL_FRONT: usize = 0x20;
const HILL_SUPPLIES: usize = 0x16;
const HILL_PERCENT: usize = 0x18;

/// Where the key is and the numbers the header is made of: how many bytes end in a zero digit, and
/// the sum of the bytes.
fn hill_place(body: &[u8]) -> (usize, u32, u32) {
    let zeros = body.iter().filter(|b| *b & 15 == 0).count();
    (HILL_DATA - zeros % (HILL_DATA / 8) * 8, zeros as u32, bytes_sum(body))
}

fn hill_mix(data: &mut [u8], key: &[u8]) {
    for (i, b) in data.iter_mut().enumerate() {
        let block = i / 8;
        *b ^= key[block % 3 * 8 + i % 8] ^ key[24 + block / 3 % 16];
    }
}

fn hill_sums(d: &[u8]) -> [u32; 3] {
    let (at, zeros, sum) = hill_place(&d[HILL_BODY]);
    let key = bytes_sum(&d[HILL_BODY.start + at..][..HILL_KEY]);
    [sum.rotate_left(zeros), zeros.wrapping_sub(key).wrapping_sub(sum).rotate_left(zeros), sum.wrapping_mul(zeros).rotate_left(key)]
}

/// Every other word of the save, put together.
fn hill_ends(d: &[u8]) -> [u32; 2] {
    d[..HILL_LEN - 8].chunks_exact(8).fold([0; 2], |[a, b], w| [a ^ le32(w, 0), b ^ le32(w, 4)])
}

fn hill_data(d: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let body = &d[HILL_BODY];
    let at = hill_place(body).0;
    let key = body[at..at + HILL_KEY].to_vec();
    let mut data = [&body[..at], &body[at + HILL_KEY..]].concat();
    hill_mix(&mut data, &key);
    (data, key)
}

fn hill_f32(d: &[u8], at: usize) -> f32 {
    f32::from_bits(le32(d, at))
}

/// The release this data is from.
fn hill_release(data: &[u8]) -> Option<&'static HillPlaces> {
    HILL_PLACES.iter().find(|p| {
        let [now, most, percent] = [0, 4, 8].map(|i| hill_f32(data, p.health + i));
        (1.0..=1_000.0).contains(&most) && (0.0..=most).contains(&now) && percent > 0.0 && (now / most * 100.0 - percent).abs() < 0.01
    })
}

fn hill_read(d: &[u8], pc: bool) -> Option<Open<'_>> {
    if d.len() != HILL_LEN || hill_sums(d) != [le32(d, 0), le32(d, 4), le32(d, 0x1FF0)] || hill_ends(d) != [le32(d, 0x1FF8), le32(d, 0x1FFC)] {
        return None;
    }
    let (data, _) = hill_data(d);
    let release = hill_release(&data);
    if le32(&data, 0) != 5 || release.is_some_and(|p| p.maria.is_some()) != pc {
        return None;
    }
    let (items, later) = HILL_LATER;
    let at = release.map_or_else(|| if le32(&data, later) == le32(&data, later + 4) && (0x4100_0000..0x4400_0000).contains(&le32(&data, later)) { items } else { 0x55A }, |p| p.items);
    if [999, 999, 999, 10, 999, 6, 999, 4, 999].iter().enumerate().any(|(i, max)| le16(&data, at + 2 * i) > *max) {
        return None;
    }
    let mut front = vec![0; HILL_FRONT];
    front[..HILL_SUPPLIES].copy_from_slice(&data[at..at + HILL_SUPPLIES]);
    front[HILL_SUPPLIES] = u8::from(at == items);
    if let Some(p) = release {
        front[HILL_PERCENT..HILL_PERCENT + 4].copy_from_slice(&data[p.health + 8..p.health + 12]);
    }
    front.extend(data);
    Some(Open { data: front.into(), base: 0, big_endian: false, without: if release.is_some() { &[] } else { &["General>Health (%)"] } })
}

fn hill_open(d: &[u8]) -> Option<Open<'_>> {
    hill_read(d, false)
}

fn hill_pc_open(d: &[u8]) -> Option<Open<'_>> {
    hill_read(d, true)
}

fn hill_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let (_, key) = hill_data(outer);
    let (front, data) = inner.split_at(HILL_FRONT);
    let mut data = data.to_vec();
    let release = hill_release(&data);
    let at = release.map_or(if front[HILL_SUPPLIES] == 1 { HILL_LATER.0 } else { 0x55A }, |p| p.items);
    data[at..at + HILL_SUPPLIES].copy_from_slice(&front[..HILL_SUPPLIES]);
    if let Some(p) = release.filter(|p| le32(&data, p.health + 8) != le32(front, HILL_PERCENT)) {
        let was = le32(&data, p.health);
        let most = hill_f32(&data, p.health + 4);
        let now = (most * hill_f32(front, HILL_PERCENT) / 100.0).min(most).to_bits();
        put32(&mut data, p.health, now);
        put32(&mut data, p.health + 8, le32(front, HILL_PERCENT));
        if let Some(maria) = p.maria.filter(|m| le32(&data, *m) == was) {
            put32(&mut data, maria, now);
        }
    }
    hill_mix(&mut data, &key);
    let at = hill_place(&[&data[..], &key].concat()).0;
    let mut out = outer.to_vec();
    out[HILL_BODY].copy_from_slice(&[&data[..at], &key, &data[at..]].concat());
    let [first, second, third] = hill_sums(&out);
    put32(&mut out, 0, first);
    put32(&mut out, 4, second);
    put32(&mut out, 0x1FF0, third);
    let [a, b] = hill_ends(&out);
    put32(&mut out, 0x1FF8, a);
    put32(&mut out, 0x1FFC, b);
    out
}

const PAPER_SUM: usize = 0x25B0;

/// While it is made, the two sums count as 0 and 0xFFFFFFFF.
fn paper_sum(d: &[u8]) -> u32 {
    bytes_sum(&d[..PAPER_SUM]) + 4 * 0xFF
}

fn paper_open(d: &[u8]) -> Option<Open<'_>> {
    if d.len() != PAPER_SUM + 8 {
        return None;
    }
    let sum = be32(d, PAPER_SUM);
    // An unused file has no level yet.
    let ok = sum == paper_sum(d) && be32(d, PAPER_SUM + 4) == !sum && (1..=99).contains(&be32(d, 0x1B14));
    ok.then(|| plain(d, 0, true))?
}

fn paper_fix(d: &mut Vec<u8>) {
    let sum = paper_sum(d);
    d[PAPER_SUM..PAPER_SUM + 4].copy_from_slice(&sum.to_be_bytes());
    d[PAPER_SUM + 4..].copy_from_slice(&(!sum).to_be_bytes());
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
            SUPER_PAPER_MARIO => {
                d = vec![0; PAPER_SUM + 8];
                d[0x1B17] = 17;
                d[0x1B23] = 50;
            }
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
                    d[0xB9 + 0x18 * i] = 160;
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
            STAR_OCEAN_2 => {
                d = ps1_block(1, "STAR OCEAN");
                d[0x200..0x20A].copy_from_slice(b"STAR OCEAN");
                d[0x218..0x21A].copy_from_slice(b"UU");
                let mut x = vec![0; OCEAN_LEN];
                for i in 0..2 {
                    x[0x1A0 + 0x60 * i] = 1;
                    x[0x4C4 + 0xD0 * i] = b'A' + i as u8;
                }
                d = ocean_put(&d, &x);
            }
            WARIOWARE => {
                d = vec![0; 0x10000];
                d[..3].copy_from_slice(b"MIW");
                put16(&mut d, 4, WARIO_LEN as u16);
            }
            NARUTO_UN5 => {
                d = vec![0; NARUTO_LEN];
                d[0] = 3;
            }
            FATAL_FRAME_3 => {
                d = vec![0; 63_474];
                d[0x626C] = 1;
            }
            TEKKEN_5 => d = vec![0; TEKKEN_SUM + 4],
            MORTAL_KOMBAT_DA => {
                d = vec![0; 0x1010];
                for (i, p) in d[0x2C..].chunks_exact_mut(KOMBAT_PROFILE).enumerate() {
                    p[1..6].copy_from_slice(if i == 0 { b"RIVAL" } else { b"EMPTY" });
                    for k in 0..3 {
                        put32(p, 0x168 + 12 * k, 0x80 << k);
                    }
                }
            }
            SUPER_MARIO_ADVANCE_4 => {
                d = vec![0; 0x1_0000];
                d[..8].copy_from_slice(b"SMA4MWE0");
                let sum = bytes_sum(&d[..8]);
                put32(&mut d, 8, sum);
                for s in d[MARIO_GAMES..][..2 * MARIO_GAME].chunks_mut(MARIO_COPY) {
                    s[..4].copy_from_slice(b"M3E0");
                    s[10] = 4;
                }
                for s in d[MARIO_GAMES..][..2 * MARIO_GAME].chunks_mut(MARIO_GAME) {
                    let sum = mario_sum(s);
                    put16(s, 4, sum);
                }
            }
            BATTLE_FOR_BIKINI_BOTTOM => {
                d = b"TADG\x01\0\0\0\0\0\0\0\0\0\0\0RDEL\0\x01\0\0\x6E\0\0\0".to_vec();
                d.resize(28 + 0x100, 0);
                d.extend(b"RYLP\x48\x01\0\0\x48\x01\0\0\x07");
                d.resize(28 + 0x100 + 12 + SPONGE_PLAYER, 0);
                let len = d.len() as u32;
                put32(&mut d, 8, len);
            }
            SILENT_HILL_2 | SILENT_HILL_2_PC => {
                d = vec![0; HILL_LEN];
                for (i, b) in d[HILL_BODY].iter_mut().enumerate() {
                    *b = (i * 7 + 1) as u8;
                }
                let mut x = vec![0; HILL_FRONT + HILL_DATA];
                x[HILL_FRONT] = 5;
                let p = &HILL_PLACES[if kind == SILENT_HILL_2 { 0 } else { 3 }];
                for (at, n) in [(p.health, 50.0f32), (p.health + 4, 200.0), (p.health + 8, 25.0), (0x59C, 50.0)] {
                    put32(&mut x, HILL_FRONT + at, n.to_bits());
                }
                put32(&mut x, HILL_PERCENT, 25f32.to_bits());
                d = hill_put(&d, &x);
            }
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
            DIGIMON_RUMBLE_ARENA_2 => ("/Unlocks/Omnimon", "Yes".into()),
            STAR_OCEAN_2 => ("/Party/2/Max HP", 4_321.into()),
            WARIOWARE => ("/Minigames/Sheriff/High score", 1_234.into()),
            NARUTO_UN5 => ("/Master Mode/Fighter 1/Level", 30.into()),
            FATAL_FRAME_3 => ("/Items/Herbal Medicine", 9.into()),
            TEKKEN_5 => ("/General/Fight money", 5_000_000.into()),
            MORTAL_KOMBAT_DA => ("/Slot 1/Koins/Jade/Held", 5_000.into()),
            SUPER_MARIO_ADVANCE_4 => ("/Slot 2/Items/Place 3/Item", "P-Wing".into()),
            BATTLE_FOR_BIKINI_BOTTOM => ("/General/Shiny objects", 26_000.into()),
            SUPER_PAPER_MARIO => ("/Items/Place 2/Item", "Shroom Shake".into()),
            SILENT_HILL_2 => ("/Items/Health drinks", 12.into()),
            SILENT_HILL_2_PC => ("/Items/Revolver bullets", 999.into()),
            other => panic!("no edit for {other}"),
        }
    }

    /// The health is kept twice, and once more as a percentage.
    #[test]
    fn silent_hill_2_health_stays_in_step() {
        for kind in [SILENT_HILL_2, SILENT_HILL_2_PC] {
            let d = blank(kind);
            let l = LAYOUTS.iter().find(|l| l.kind == kind).unwrap();
            let mut doc = l.parse(&d).unwrap();
            doc.set("/General/Health (%)", 100.into()).unwrap();
            let (data, _) = hill_data(&doc.to_bytes().unwrap());
            let p = &HILL_PLACES[if kind == SILENT_HILL_2 { 0 } else { 3 }];
            assert_eq!([0, 4, 8].map(|i| hill_f32(&data, p.health + i)), [200.0, 200.0, 100.0]);
            assert_eq!(hill_f32(&data, 0x59C), if p.maria.is_some() { 200.0 } else { 50.0 });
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
