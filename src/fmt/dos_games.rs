//! More older PC games whose saves are plain tables of values, read with the text files of `layouts`:
//!
//! - Commander Keen 1 to 3 (`SAVED?.CK?`) and 4 (`SAVEGAM?.CK4`), and Duke Nukem from 1991
//!   (`SAVED?.DN?`): layouts from ModdingWiki.
//! - Ultima Underworld (`PLAYER.DAT`): the hero's values are hidden with a key made from the first byte.
//! - Descent (`*.SG?`): the player's ship follows the picture of the save.
//! - Witchhaven (`SVGN?.DAT`): the first release has fewer weapons and treasures than the later one.
//! - TechnoMage, The Legacy, Silent Service II, Street Rod 2, SimFarm, BloodNet, Subwar 2050 and
//!   Rogue Squadron 3D: single values at fixed places.
//!
//! None of them has a checksum. BloodNet and Subwar 2050 keep one value twice.

use std::borrow::Cow;

use super::bytes::{le16, le32};
use super::fields::Checksum;
use super::layouts::{always, plain, Layout, Open};
use crate::i18n::tx;

const CLOSE: &str = tx("Close the game first.");

const KEEN: &str = "Commander Keen save";
const KEEN_4: &str = "Commander Keen 4 save";
const DUKE: &str = "Duke Nukem (1991) save";
const UNDERWORLD: &str = "Ultima Underworld save";
const DESCENT: &str = "Descent save";
const DESCENT_2: &str = "Descent II save";
const WITCHHAVEN: &str = "Witchhaven save";
const TECHNOMAGE: &str = "TechnoMage save";
const LEGACY: &str = "The Legacy: Realm of Terror save";
const SILENT_SERVICE_2: &str = "Silent Service II save";
const STREET_ROD_2: &str = "Street Rod 2 save";
const SIMFARM: &str = "SimFarm farm";
const BLOODNET: &str = "BloodNet save";
const SUBWAR: &str = "Subwar 2050 pilot";
const ROGUE_SQUADRON: &str = "Rogue Squadron 3D pilot";

const fn layout(kind: &'static str, text: &'static str, open: fn(&[u8]) -> Option<Open>) -> Layout {
    Layout { kind, text, open, put: None, used: always, checksum: Checksum::None, note: CLOSE }
}

pub const LAYOUTS: &[Layout] = &[
    layout(KEEN, include_str!("layouts/commander_keen.txt"), keen_open),
    layout(KEEN_4, include_str!("layouts/commander_keen_4.txt"), keen_4_open),
    layout(DUKE, include_str!("layouts/duke_nukem.txt"), duke_open),
    Layout { put: Some(underworld_put), ..layout(UNDERWORLD, include_str!("layouts/ultima_underworld.txt"), underworld_open) },
    Layout { checksum: Checksum::Touched(descent_carry), ..layout(DESCENT, include_str!("layouts/descent.txt"), descent_open) },
    Layout { checksum: Checksum::Touched(descent_2_carry), ..layout(DESCENT_2, include_str!("layouts/descent_ii.txt"), descent_2_open) },
    layout(WITCHHAVEN, include_str!("layouts/witchhaven.txt"), witchhaven_open),
    layout(WITCHHAVEN, include_str!("layouts/witchhaven_early.txt"), witchhaven_early_open),
    layout(TECHNOMAGE, include_str!("layouts/technomage.txt"), technomage_open),
    layout(LEGACY, include_str!("layouts/the_legacy_realm_of_terror.txt"), legacy_open),
    layout(SILENT_SERVICE_2, include_str!("layouts/silent_service_ii.txt"), silent_service_open),
    layout(STREET_ROD_2, include_str!("layouts/street_rod_2.txt"), street_rod_open),
    layout(SIMFARM, include_str!("layouts/simfarm.txt"), simfarm_open),
    Layout { checksum: Checksum::Touched(bloodnet_copy), ..layout(BLOODNET, include_str!("layouts/bloodnet.txt"), bloodnet_open) },
    layout(SUBWAR, include_str!("layouts/subwar_2050.txt"), subwar_open),
    layout(ROGUE_SQUADRON, include_str!("layouts/star_wars_rogue_squadron_3d.txt"), rogue_open),
];

/// Whether the `n` 16-bit numbers from `at` are all at most `most`.
fn words(d: &[u8], at: usize, n: usize, most: u16) -> bool {
    (0..n).all(|i| le16(d, at + 2 * i) <= most)
}

/// Whether the `n` 32-bit numbers from `at` are all at most `most`.
fn longs(d: &[u8], at: usize, n: usize, most: u32) -> bool {
    (0..n).all(|i| le32(d, at + 4 * i) <= most)
}

/// A name of plain letters that ends with a zero within `d`.
fn is_name(d: &[u8]) -> bool {
    let end = d.iter().position(|c| *c == 0);
    end.is_some_and(|n| n > 0 && d[..n].iter().all(|c| (b' '..0x7F).contains(c)))
}

/// Ship parts, items and finished levels are 0 or 1. The hero stands somewhere on the map.
fn keen_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 92 && words(d, 0, 25, 1) && words(d, 0x32, 2, 999) && le16(d, 0x32) > 0 && le32(d, 0x36) < 100_000_000 && le32(d, 0x3A) > 0 && le32(d, 0x3E) > 0 && words(d, 0x4A, 9, 1);
    ok.then(|| plain(d, 0, false))?
}

fn keen_4_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() > 10_000 && d.starts_with(b"CK4\0") && words(d, 0x2E, 25, 1) && words(d, 0x6C, 1, 1);
    ok.then(|| plain(d, 0, false))?
}

/// 22 numbers, the score in digits and the end of a line.
fn duke_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = (46..=53).contains(&d.len())
        && d.ends_with(b"\n")
        && d[0x2C..d.len() - 1].iter().all(|c| c.is_ascii_digit() || *c == 0)
        && le16(d, 8) <= 21
        && (1..=4).contains(&le16(d, 0xA))
        && words(d, 0xC, 2, 1)
        && (1..=255).contains(&le16(d, 0x10))
        && words(d, 0x12, 1, 1);
    ok.then(|| plain(d, 0, false))?
}

/// The bytes after the key that are hidden, in rows of 80. A row starts with the key and three,
/// and each byte in it takes three more.
const UNDERWORLD_HIDDEN: usize = 210;

/// Hides or shows the hero's values.
fn underworld_mask(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for (i, b) in out[1..=UNDERWORLD_HIDDEN].iter_mut().enumerate() {
        *b ^= d[0].wrapping_add(3 * (i % 80 + 1) as u8);
    }
    out
}

fn underworld_open(d: &[u8]) -> Option<Open<'_>> {
    if !(300..10_000).contains(&d.len()) {
        return None;
    }
    let s = underworld_mask(d);
    let ok = is_name(&s[1..0x1F])
        && s[0x1F..0x22].iter().all(|v| (1..=30).contains(v))
        && s[0x22..0x36].iter().all(|v| *v <= 30)
        && s[0x36] > 0
        && s[0x37] > 0
        && (1..=16).contains(&s[0x3E]);
    ok.then_some(Open { data: Cow::Owned(s), base: 0, big_endian: false, without: &[] })
}

fn underworld_put(_: &[u8], inner: &[u8]) -> Vec<u8> {
    underworld_mask(inner)
}

/// Where the energy is; the shields, lives, levels, weapons and missiles follow.
const DESCENT_SHIP: usize = 0x13DD;
const DESCENT_2_SHIP: usize = 0x16DD;

fn descent_ship(d: &[u8], version: u32, ship: usize) -> bool {
    d.len() > 20_000 && d.starts_with(b"DGSS") && le32(d, 4) == version && is_name(&d[ship - 32..ship - 23]) && words(d, ship + 2, 1, 200) && words(d, ship + 6, 1, 200) && d[ship + 10] <= 5
}

fn descent_open(d: &[u8]) -> Option<Open<'_>> {
    descent_ship(d, 6, DESCENT_SHIP).then(|| plain(d, 0, false))?
}

fn descent_2_open(d: &[u8]) -> Option<Open<'_>> {
    descent_ship(d, 0x16, DESCENT_2_SHIP).then(|| plain(d, 0, false))?
}

/// The ship can only fire a missile it is marked as carrying, one bit for each kind.
fn carry(d: &mut [u8], touched: &[usize], bits: usize, counts: usize, kinds: usize) {
    for kind in 0..kinds {
        let at = counts + 2 * kind;
        if touched.iter().any(|t| (at..at + 2).contains(t)) && le16(d, at) > 0 {
            d[bits + kind / 8] |= 1 << (kind % 8);
        }
    }
}

fn descent_carry(d: &mut Vec<u8>, touched: &[usize]) {
    carry(d, touched, DESCENT_SHIP + 15, DESCENT_SHIP + 26, 5);
}

fn descent_2_carry(d: &mut Vec<u8>, touched: &[usize]) {
    carry(d, touched, DESCENT_2_SHIP + 16, DESCENT_2_SHIP + 38, 10);
}

/// Weapons, ammunition, scrolls, treasures, potions and health, each a list of 32-bit numbers.
fn witchhaven(d: &[u8], size: usize, weapons: usize, treasures: usize) -> Option<Open<'_>> {
    let treasure = 0x41 + 8 * weapons + 32;
    let potions = treasure + 4 * treasures + 64;
    let ok = d.len() == size
        && (d.starts_with(b"lev") || d.starts_with(b"begin\0"))
        && longs(d, 0x41, weapons, 2)
        && longs(d, treasure, treasures, 1)
        && longs(d, potions, 5, 99)
        && (1..=999).contains(&le32(d, potions + 32));
    ok.then(|| plain(d, 0, false))?
}

fn witchhaven_open(d: &[u8]) -> Option<Open<'_>> {
    witchhaven(d, 8269, 10, 18)
}

fn witchhaven_early_open(d: &[u8]) -> Option<Open<'_>> {
    witchhaven(d, 6559, 8, 14)
}

fn technomage_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 30_232 && longs(d, 0x4B18, 26, 1) && longs(d, 0x4B80, 15, 9999) && le32(d, 0x4BE0) < 100_000_000 && d[0x73AD..0x73B1].iter().all(|v| (1..=99).contains(v));
    ok.then(|| plain(d, 0, false))?
}

/// Eleven parts, with a table of where they start. The hero is in the second.
fn legacy_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() > 10_000 && le16(d, 0) == 11 && le32(d, 2) == 0x7A && le32(d, 6) == 0x143A && d[0x6E..].starts_with(b"Le") && (0..5).all(|i| (1..=999).contains(&le16(d, 0x14A2 + 2 * i)));
    ok.then(|| plain(d, 0, false))?
}

fn silent_service_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 11_854 && is_name(&d[0x1A..0x2A]) && words(d, 0x128, 1, 100) && words(d, 0x12E, 1, 100) && words(d, 0x5F8, 10, 1);
    ok.then(|| plain(d, 0, false))?
}

fn street_rod_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = (400..4000).contains(&d.len()) && is_name(&d[..0x20]) && d[0x20..0x24] == [0xF9, 0x18, 0x29, 0x6C] && le32(d, 0x24) < 1 << 30 && d[0x28..0x2A] == [1, 1];
    ok.then(|| plain(d, 0, false))?
}

fn simfarm_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 139_072 && le32(d, 0) == 0x18 && d[4..16].iter().all(|b| *b == 0) && le32(d, 0x216E4) < 1 << 30;
    ok.then(|| plain(d, 0, false))?
}

/// The money, three bytes and a zero, and its copy.
const BLOODNET_MONEY: [usize; 2] = [0x34A, 0x4569];

fn bloodnet_open(d: &[u8]) -> Option<Open<'_>> {
    let [first, copy] = BLOODNET_MONEY;
    let ok = d.len() == 18_868 && is_name(&d[..0x29]) && d[first + 3] == 0 && d[first..first + 3] == d[copy..copy + 3];
    ok.then(|| plain(d, 0, false))?
}

fn bloodnet_copy(d: &mut Vec<u8>, _: &[usize]) {
    let [first, copy] = BLOODNET_MONEY;
    d.copy_within(first..first + 3, copy);
}

/// A name, a picture, money, medals, the campaign and the mission, which is there twice.
fn subwar_open(d: &[u8]) -> Option<Open<'_>> {
    let zero = |r: std::ops::Range<usize>| d[r].iter().all(|b| *b == 0);
    let ok = d.len() == 46 && is_name(&d[..17]) && zero(16..24) && d[24] <= 9 && d[25] == 0 && le32(d, 26) < 1 << 30 && d[32] <= 9 && d[33] == 0 && d[34] <= 10 && d[37] == d[34] && zero(35..37) && zero(38..46);
    ok.then(|| plain(d, 0, false))?
}

fn rogue_open(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 1000 && d.starts_with(&[0x0F, 0, 1, 0]) && is_name(&d[4..0x14]) && d[0x31] <= 15 && d[0x32] <= 19 && d[0x57] <= 0x3F;
    ok.then(|| plain(d, 0, false))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::{put16, put32};

    /// A save with a name at `name` and these numbers.
    fn made(len: usize, start: &[u8], name: Option<usize>, small: &[(usize, u16)], large: &[(usize, u32)]) -> Vec<u8> {
        let mut d = vec![0; len];
        d[..start.len()].copy_from_slice(start);
        if let Some(at) = name {
            d[at..at + 6].copy_from_slice(b"Player");
        }
        small.iter().for_each(|(at, v)| put16(&mut d, *at, *v));
        large.iter().for_each(|(at, v)| put32(&mut d, *at, *v));
        d
    }

    fn blank(l: &Layout) -> Vec<u8> {
        match l.kind {
            KEEN => made(92, &[], None, &[(0x12, 1), (0x32, 7), (0x34, 19)], &[(0x36, 232_600), (0x3A, 0x3EAFF), (0x3E, 0x1F400)]),
            KEEN_4 => made(50_000, b"CK4\0", Some(8), &[(0x30, 1), (0x68, 41), (0x7A, 4), (0x7C, 3)], &[(0x60, 358_200), (0x64, 640_000)]),
            DUKE => [&made(0x2C, &[], None, &[(4, 16), (6, 112), (8, 9), (0xA, 4), (0xC, 1), (0x10, 7), (0x12, 1)], &[])[..], b"869130\n"].concat(),
            UNDERWORLD => {
                let mut d = made(640, &[0xEB], Some(1), &[(0x36, 0x3C3C), (0x38, 0x1717)], &[(0x4F, 9999)]);
                d[0x1F..0x22].copy_from_slice(&[21, 13, 26]);
                d[0x3E] = 11;
                underworld_mask(&d)
            }
            DESCENT => made(40_000, b"DGSS\x06", Some(DESCENT_SHIP - 32), &[(DESCENT_SHIP + 2, 99), (DESCENT_SHIP + 6, 100), (DESCENT_SHIP + 14, 0x101)], &[]),
            DESCENT_2 => made(40_000, b"DGSS\x16", Some(DESCENT_2_SHIP - 32), &[(DESCENT_2_SHIP + 2, 99), (DESCENT_2_SHIP + 6, 100), (DESCENT_2_SHIP + 14, 1)], &[]),
            WITCHHAVEN if l.text.contains("Hero>Level|12d") => made(6559, b"begin\0", None, &[], &[(0x41, 1), (0x12D, 1), (0x135, 80), (0x139, 100)]),
            WITCHHAVEN => made(8269, b"lev21\0", None, &[], &[(0x41, 1), (0x14D, 1), (0x155, 80), (0x159, 100)]),
            TECHNOMAGE => made(30_232, &[], None, &[(0x73AD, 0x0A0A), (0x73AF, 0x0A0A)], &[(0x4BE0, 120)]),
            LEGACY => {
                let mut d = made(20_000, &[11, 0, 0x7A, 0, 0, 0, 0x3A, 0x14], None, &[(0x148E, 100), (0x1490, 90), (0x1492, 50), (0x1494, 40)], &[]);
                d[0x6E..0x79].copy_from_slice(b"Legacy Save");
                (0..5).for_each(|i| put16(&mut d, 0x14A2 + 2 * i, 3));
                d
            }
            SILENT_SERVICE_2 => made(11_854, &[], Some(0x1A), &[(0x128, 7), (0x12E, 2), (0x5F8, 1)], &[]),
            STREET_ROD_2 => made(700, &[], Some(0), &[(0x28, 0x101)], &[(0x20, 0x6C29_18F9), (0x24, 12_096)]),
            SIMFARM => made(139_072, &[0x18], None, &[], &[(0x216E4, 50_000)]),
            BLOODNET => made(18_868, &[], Some(0), &[(0x34A, 500), (0x4569, 500)], &[]),
            SUBWAR => made(46, &[], Some(0), &[(24, 1), (32, 1), (34, 1), (37, 1)], &[(26, 100_660)]),
            ROGUE_SQUADRON => made(1000, &[0x0F, 0, 1, 0], Some(4), &[(0x31, 0x100)], &[]),
            other => panic!("no test save for {other}"),
        }
    }

    fn edit(kind: &str) -> (&'static str, serde_json::Value) {
        match kind {
            KEEN => ("/Keen/Lives", 99.into()),
            KEEN_4 => ("/Keen/Difficulty", "Easy".into()),
            DUKE => ("/Items/Grappling hook", "Yes".into()),
            UNDERWORLD => ("/Skills/Lore", 30.into()),
            DESCENT | DESCENT_2 => ("/Missiles and bombs/Mega", 5.into()),
            WITCHHAVEN => ("/Potions/Resist fire", 10.into()),
            TECHNOMAGE => ("/Hero/Mystic", 40.into()),
            LEGACY => ("/Character/Willpower", 200.into()),
            SILENT_SERVICE_2 => ("/Loaded aft tubes/Tube 4", 1.into()),
            STREET_ROD_2 => ("/Player/Cash", 999_999.into()),
            SIMFARM => ("/Farm/Money", 9_999_999.into()),
            BLOODNET => ("/Game/Money", 0xFF_FFFF.into()),
            SUBWAR => ("/Pilot/Money", 9_999_999.into()),
            _ => ("/Medals/Mission 19", "Gold".into()),
        }
    }

    #[test]
    fn every_layout_reads_and_edits() {
        for l in LAYOUTS {
            let d = blank(l);
            assert!(l.looks(&d) && !l.looks(&d[1..]) && !l.looks(&vec![0; d.len()]), "{}", l.kind);
            assert_eq!(LAYOUTS.iter().filter(|o| o.looks(&d)).count(), 1, "{}", l.kind);
            let mut doc = l.parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (l.kind, d.clone()));
            let (path, value) = edit(l.kind);
            doc.set(path, value.clone()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(out != d && out.len() == d.len() && l.looks(&out), "{}", l.kind);
            assert_eq!(l.parse(&out).unwrap().view.pointer(path), Some(&value), "{}", l.kind);
        }
    }

    #[test]
    fn copies_and_marks_follow() {
        let changed = |kind: &str| {
            let l = LAYOUTS.iter().find(|l| l.kind == kind).unwrap();
            let d = blank(l);
            let mut doc = l.parse(&d).unwrap();
            let (path, value) = edit(kind);
            doc.set(path, value).unwrap();
            let out = doc.to_bytes().unwrap();
            (0..d.len()).filter(|i| out[*i] != d[*i]).map(|i| (i, out[i])).collect::<Vec<_>>()
        };
        assert_eq!(changed(BLOODNET), [(0x34A, 255), (0x34B, 255), (0x34C, 255), (0x4569, 255), (0x456A, 255), (0x456B, 255)]);
        assert_eq!(changed(DESCENT), [(DESCENT_SHIP + 15, 0x11), (DESCENT_SHIP + 34, 5)]);
        assert_eq!(changed(DESCENT_2), [(DESCENT_2_SHIP + 16, 0x10), (DESCENT_2_SHIP + 46, 5)]);
        // Every hidden byte of an Ultima Underworld save stands alone.
        assert_eq!(changed(UNDERWORLD).len(), 1);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for l in LAYOUTS {
            let d = blank(l);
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
            crate::edit_fuzz::edits_hold("sample", &blank(l), 10);
        }
    }
}
