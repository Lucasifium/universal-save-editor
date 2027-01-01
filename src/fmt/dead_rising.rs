//! Dead Rising (2016 PC release) `DeadRising_0N_Main`, Dead Rising 2 `DR2SAVE.DR2S` and
//! Dead Rising 2: Off the Record `DCSAV0N.DSF`.
//!
//! Dead Rising: 508000 bytes in 20-byte blocks, each 16 bytes of data followed by two
//! 16-bit sums of those bytes (plain, and with every other byte subtracted); the scheme is
//! from Philymaster's security notes as used by bucanero's save-decrypters (GPL, facts only).
//! Worked out from public speedrun practice saves, in the data with the sums taken out:
//! level at 0x1C, maximum health at 0x20 (1000 per block), the skills learned as a bit mask
//! at 0x24 and the PP total at 0x90.
//!
//! Dead Rising 2 and Off the Record: the layout follows the PlayStation 3 cheat codes in
//! bucanero's apollo-patches (GPL, facts only), moved to where the PC files keep it: level, PP,
//! money, then the attack, speed, health, item slots and throwing levels, one 32-bit value
//! each. Sections of the file carry a CRC-32 (polynomial 0xEDB88320 run most-significant bit
//! first, each byte bit-reversed, starting at 0) of what's between them, stored before and
//! after. Off the Record also keeps level, PP and money in the load screen's header. Two
//! arrangements of each game's file are known (one with an extra block of a few hundred bytes);
//! the file's size and its CRCs decide which, and files that match neither are not opened.
//! A Dead Rising 2 save made with Games for Windows - Live has the CRC-32 locked to the account, in
//! a block of its own before and after the data, so it is only shown.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND_DR1: &str = "Dead Rising save";
pub const KIND_DR2: &str = "Dead Rising 2 save";
pub const KIND_OTR: &str = "Dead Rising 2: Off the Record save";

// ------------------------------------------------------------------ Dead Rising

const DR1_LEN: usize = 508_000;

fn block_sums(b: &[u8]) -> (u16, u16) {
    let mut l = 0u16;
    let mut h = 0u16;
    for (i, &x) in b.iter().enumerate() {
        l = l.wrapping_add(u16::from(x));
        h = if i % 2 == 0 { h.wrapping_add(u16::from(x)) } else { h.wrapping_sub(u16::from(x)) };
    }
    (l, h)
}

fn block_ok(d: &[u8], at: usize) -> bool {
    let (l, h) = block_sums(&d[at..at + 16]);
    d[at + 16..at + 18] == l.to_le_bytes() && d[at + 18..at + 20] == h.to_le_bytes()
}

pub fn looks_dr1(d: &[u8]) -> bool {
    d.len() == DR1_LEN && d[..4] == [0x01, 0x10, 0, 0] && (0..d.len()).step_by(20).all(|b| block_ok(d, b))
}

fn fix_dr1(out: &mut Vec<u8>) {
    for b in (0..out.len()).step_by(20) {
        let (l, h) = block_sums(&out[b..b + 16]);
        out[b + 16..b + 18].copy_from_slice(&l.to_le_bytes());
        out[b + 18..b + 20].copy_from_slice(&h.to_le_bytes());
    }
}

/// Where a place in the data (sums taken out) is in the file.
fn raw(p: usize) -> usize {
    p / 16 * 20 + p % 16
}

/// All 21 skills learned (what a level 50 save holds).
pub const DR1_ALL_SKILLS: i64 = 0x1F_FFFF;

pub fn parse_dr1(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_dr1(d) {
        return Err(problem!(OtherFile, "not a Dead Rising save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Frank", "Level"], raw(0x1C), Kind::U32, 1, 50);
    b.ranged(&["Frank", "PP"], raw(0x90), Kind::U32, 0, OPEN);
    b.ranged(&["Frank", "Max health"], raw(0x20), Kind::U32, 1000, 12_000);
    b.ranged(&["Frank", "Skills"], raw(0x24), Kind::U32, 0, DR1_ALL_SKILLS);
    let area: String = (0xC..0x10).map(|i| d[raw(i)]).take_while(|&c| c.is_ascii_alphanumeric()).map(char::from).collect();
    if !area.is_empty() {
        b.info(&["Save", "Area"], area);
    }
    Ok(b.finish(KIND_DR1, Checksum::Custom(fix_dr1)).with_note(
        crate::i18n::tx("Frank's level, PP, maximum health and skills. The block checksums are updated when you save."),
    ))
}

// ------------------------------------------------------------------ Dead Rising 2 / Off the Record

/// One known arrangement of a Dead Rising 2 / Off the Record file: its size, the sections
/// that carry a CRC-32 (start, where the copy after it is), where the eight stats start and, for
/// Off the Record, the load screen's copy of level, PP and money.
struct Layout {
    len: usize,
    sections: &'static [(usize, usize)],
    stats: usize,
    header: Option<usize>,
}

/// Dead Rising 2. The stats start the first of three 100,000-byte blocks that end the CRC
/// section. One arrangement has 356 more bytes before the blocks and 356 after the section.
const DR2_LAYOUTS: &[Layout] = &[
    Layout { len: 303_724, sections: &[(0, 0x4A104)], stats: 0xD24, header: None },
    Layout { len: 303_012, sections: &[(0, 0x49FA0)], stats: 0xBC0, header: None },
];

/// Off the Record. One arrangement has 348 more bytes at the start of every section; files of
/// the other arrangement end after four or five sections.
const OTR_FULL: &[(usize, usize)] = &[(0, 0x199), (0x6E8, 0x108D), (0x1770, 0x20E1), (0xA028, 0x24AE6), (0x29BF8, 0x3EBAE)];
const OTR_SHORT: &[(usize, usize)] = &[(0, 0x3D), (0x6E8, 0xF31), (0x1770, 0x1F85), (0xA028, 0x2498A), (0x29BF8, 0x3EA52)];
const OTR_SHORT4: &[(usize, usize)] = &[(0, 0x3D), (0x6E8, 0xF31), (0x1770, 0x1F85), (0xA028, 0x2498A)];
const OTR_LAYOUTS: &[Layout] = &[
    Layout { len: 257_294, sections: OTR_FULL, stats: 0x18D0, header: Some(0x161) },
    Layout { len: 256_598, sections: OTR_SHORT, stats: 0x1774, header: Some(0x5) },
    Layout { len: 149_902, sections: OTR_SHORT4, stats: 0x1774, header: Some(0x5) },
];

/// CRC-32 with the polynomial 0xEDB88320 run most-significant bit first over bit-reversed
/// bytes, starting at 0 (what Apollo calls reflected input, unreflected output).
pub fn crc_dr2(d: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = (i as u32) << 24;
            for _ in 0..8 {
                c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0xEDB8_8320 } else { c << 1 };
            }
            *e = c;
        }
        t
    });
    d.iter().fold(0u32, |c, &b| (c << 8) ^ t[((c >> 24) as u8 ^ b.reverse_bits()) as usize])
}

fn sections_ok(d: &[u8], sections: &[(usize, usize)]) -> bool {
    sections.iter().all(|&(a, z)| {
        let s = &d[a..a + 4];
        s == &d[z..z + 4] && u32::from_le_bytes(s.try_into().unwrap()) == crc_dr2(&d[a + 4..z])
    })
}

fn fix_sections(out: &mut [u8], sections: &[(usize, usize)]) {
    for &(a, z) in sections {
        let c = crc_dr2(&out[a + 4..z]).to_le_bytes();
        out[a..a + 4].copy_from_slice(&c);
        out[z..z + 4].copy_from_slice(&c);
    }
}

/// The layout of the file's size whose every CRC matches, if any. Files that fit none are not
/// opened, and neither is a blank file (all its CRCs are 0).
fn layout_of(d: &[u8], layouts: &'static [Layout]) -> Option<&'static Layout> {
    layouts
        .iter()
        .find(|l| d.len() == l.len && sections_ok(d, l.sections) && l.sections.iter().any(|&(a, _)| d[a..a + 4] != [0; 4]))
}

/// The Games for Windows - Live block that holds the CRC-32 of Dead Rising 2: how long it is, and how
/// it starts.
const LIVE_BLOCK: usize = 0x168;
const LIVE_HEAD: [u8; 4] = [0x28, 1, 0, 0];

/// Locked to an account: the same block stands before the data and after it.
fn dr2_locked(d: &[u8]) -> Option<&'static Layout> {
    let l = &DR2_LAYOUTS[0];
    let last = d.len().checked_sub(LIVE_BLOCK)?;
    (d.len() == l.len && d[..4] == LIVE_HEAD && d[LIVE_BLOCK - 0x44..][..4] == [4, 0, 0, 0] && d[..LIVE_BLOCK] == d[last..]).then_some(l)
}

pub fn looks_dr2(d: &[u8]) -> bool {
    layout_of(d, DR2_LAYOUTS).is_some() || dr2_locked(d).is_some()
}

pub fn looks_otr(d: &[u8]) -> bool {
    layout_of(d, OTR_LAYOUTS).is_some()
}

/// Rewrites the CRCs of the layout of the file's size (edits never change the size).
fn fix_by_len(out: &mut [u8], layouts: &[Layout]) {
    if let Some(l) = layouts.iter().find(|l| l.len == out.len()) {
        fix_sections(out, l.sections);
    }
}

fn fix_dr2(out: &mut Vec<u8>) {
    fix_by_len(out, DR2_LAYOUTS);
}

fn fix_otr(out: &mut Vec<u8>) {
    fix_by_len(out, OTR_LAYOUTS);
}

/// The eight values from level to throwing, with the highest level the game reaches.
pub const DR2_STAT_NAMES: [(&str, i64, i64); 8] = [
    ("Level", 1, 50),
    ("PP", 0, OPEN),
    ("Money", 0, OPEN),
    ("Attack", 0, 7),
    ("Speed", 0, 3),
    ("Health", 1, 12),
    ("Item slots", 1, 12),
    ("Throwing", 0, 5),
];

/// How far apart the three save slots of Dead Rising 2 are.
const DR2_SLOT: usize = 100_000;

/// A flag for each combo card, right after the stats; the published code for all of them sets this
/// many.
pub const DR2_CARDS: usize = 164;
const DR2_TO_CARDS: usize = 40;

fn stats(b: &mut Builder, who: &str, at: usize) {
    for (i, (k, lo, hi)) in DR2_STAT_NAMES.into_iter().enumerate() {
        b.ranged(&[who, k], at + 4 * i, Kind::I32, lo, hi);
    }
}

pub fn parse_dr2(d: &[u8]) -> Result<TreeDoc, String> {
    let locked = dr2_locked(d);
    let Some(l) = locked.or_else(|| layout_of(d, DR2_LAYOUTS)) else {
        return Err(problem!(OtherFile, "not a Dead Rising 2 save").into());
    };
    let mut b = Builder::new(d);
    // A slot nothing was saved in has no level.
    let used: Vec<usize> = (0..3).filter(|s| d[l.stats + s * DR2_SLOT..][..4] != [0; 4]).collect();
    if used.is_empty() {
        return Err(problem!(Nothing, "no saved game in this Dead Rising 2 save").into());
    }
    for s in used {
        let (who, at) = (format!("Slot {}", s + 1), l.stats + s * DR2_SLOT);
        stats(&mut b, &who, at);
        let cards = at + DR2_TO_CARDS;
        if d[cards..cards + DR2_CARDS].iter().all(|&c| c < 2) {
            for i in 0..DR2_CARDS {
                b.ranged(&[&who, "Combo card flags", &(i + 1).to_string()], cards + i, Kind::U8, 0, 1);
            }
        }
    }
    if locked.is_some() {
        b.lock();
        b.info(&["Locked to an account"], true);
        return Ok(b.finish(KIND_DR2, Checksum::None).with_note(super::LOCKED_TO_ACCOUNT));
    }
    Ok(b.finish(KIND_DR2, Checksum::Custom(fix_dr2)).with_note(
        crate::i18n::tx("Chuck's level, PP, money and the five level-up stats."),
    ))
}

pub fn parse_otr(d: &[u8]) -> Result<TreeDoc, String> {
    let Some(l) = layout_of(d, OTR_LAYOUTS) else {
        return Err(problem!(OtherFile, "not a Dead Rising 2: Off the Record save").into());
    };
    let mut b = Builder::new(d);
    stats(&mut b, "Frank", l.stats);
    if let Some(h) = l.header {
        for (i, k) in ["Level", "PP", "Money"].into_iter().enumerate() {
            b.mirror(&["Frank", k], h + 4 * i);
        }
    }
    Ok(b.finish(KIND_OTR, Checksum::Custom(fix_otr)).with_note(
        crate::i18n::tx("Frank's level, PP, money and the five level-up stats (the load screen's copy is kept in step)."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn crc_matches_a_bitwise_run() {
        let data = b"123456789";
        let direct = data.iter().fold(0u32, |mut c, &b| {
            c ^= u32::from(b.reverse_bits()) << 24;
            for _ in 0..8 {
                c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0xEDB8_8320 } else { c << 1 };
            }
            c
        });
        assert_eq!(crc_dr2(data), direct);
    }

    #[test]
    fn dead_rising_blocks_are_rewritten() {
        let mut d = vec![0u8; DR1_LEN];
        let mut put = |p: usize, v: u32| {
            for (i, x) in v.to_le_bytes().into_iter().enumerate() {
                d[raw(p + i)] = x;
            }
        };
        put(0, 0x1001);
        put(0x1C, 3);
        put(0x20, 5000);
        put(0x90, 50_000);
        d[raw(0xC)..raw(0xC) + 4].copy_from_slice(b"s100");
        fix_dr1(&mut d);
        assert!(looks_dr1(&d));
        let mut doc = parse_dr1(&d).unwrap();
        assert_eq!(doc.view.pointer("/Frank/Level"), Some(&Value::from(3)));
        assert_eq!(doc.view.pointer("/Frank/PP"), Some(&Value::from(50_000)));
        assert_eq!(doc.view.pointer("/Save/Area"), Some(&Value::from("s100")));
        assert!(doc.set("/Frank/Level", Value::from(51)).is_err());
        doc.set("/Frank/Level", Value::from(50)).unwrap();
        doc.set("/Frank/Skills", Value::from(DR1_ALL_SKILLS)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_dr1(&out));
        assert_eq!(out[raw(0x1C)], 50);
        assert_eq!(&out[raw(0x24)..raw(0x24) + 4], &0x1F_FFFFu32.to_le_bytes());
    }

    fn synthetic(l: &Layout) -> Vec<u8> {
        let mut d = vec![0u8; l.len];
        for (i, x) in d.iter_mut().enumerate().skip(0x2000).step_by(97) {
            *x = (i % 251) as u8;
        }
        fix_sections(&mut d, l.sections);
        d
    }

    #[test]
    fn a_dead_rising_2_save_locked_to_an_account_is_only_shown() {
        let l = &DR2_LAYOUTS[0];
        let mut d = vec![0; l.len];
        d[l.stats..][..4].copy_from_slice(&7i32.to_le_bytes());
        for at in [0, l.len - LIVE_BLOCK] {
            d[at..][..4].copy_from_slice(&LIVE_HEAD);
            d[at + LIVE_BLOCK - 0x44] = 4;
        }
        assert!(looks_dr2(&d));
        let doc = parse_dr2(&d).unwrap();
        assert_eq!(doc.view.pointer("/Slot 1/Level").unwrap(), 7);
        assert_eq!(doc.view["Locked to an account"], true);
        assert!(doc.editable.is_empty());
        assert_eq!(doc.to_bytes().unwrap(), d);
        d[9] = 1;
        assert!(!looks_dr2(&d));
    }

    #[test]
    fn dead_rising_2_stats_and_crc() {
        for l in DR2_LAYOUTS {
            let mut d = synthetic(l);
            for (i, v) in [7i32, 9000, 1234, 2, 1, 6, 5, 1].into_iter().enumerate() {
                d[l.stats + 4 * i..l.stats + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
            }
            fix_sections(&mut d, l.sections);
            assert!(!looks_otr(&d));
            let mut doc = parse_dr2(&d).unwrap();
            assert_eq!(doc.view.pointer("/Slot 1/Money"), Some(&Value::from(1234)), "{}", l.len);
            assert!(doc.view.get("Slot 2").is_none());
            assert!(doc.set("/Slot 1/Attack", Value::from(8)).is_err());
            assert!(doc.set(&format!("/Slot 1/Combo card flags/{DR2_CARDS}"), Value::from(2)).is_err());
            doc.set(&format!("/Slot 1/Combo card flags/{DR2_CARDS}"), Value::from(1)).unwrap();
            assert_eq!(doc.to_bytes().unwrap()[l.stats + DR2_TO_CARDS + DR2_CARDS - 1], 1);
            doc.set("/Slot 1/Attack", Value::from(7)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(looks_dr2(&out));
            assert_eq!(out[l.stats + 12], 7);
            // The third slot is read from its own block.
            d[l.stats + 2 * DR2_SLOT] = 3;
            fix_sections(&mut d, l.sections);
            let mut doc = parse_dr2(&d).unwrap();
            doc.set("/Slot 3/Money", Value::from(99)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out[l.stats + 2 * DR2_SLOT + 8], 99);
            assert_eq!(out[l.stats + 8..l.stats + 12], 1234i32.to_le_bytes());
        }
    }

    #[test]
    fn off_the_record_keeps_the_header_copy() {
        for l in OTR_LAYOUTS {
            let d = synthetic(l);
            assert!(!looks_dr2(&d));
            let mut doc = parse_otr(&d).unwrap();
            doc.set("/Frank/PP", Value::from(5_000_000)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(looks_otr(&out), "{}", l.len);
            let h = l.header.unwrap();
            assert_eq!(&out[l.stats + 4..l.stats + 8], &5_000_000i32.to_le_bytes());
            assert_eq!(&out[h + 4..h + 8], &5_000_000i32.to_le_bytes());
        }
    }

    /// A file of a known size is only opened when every CRC of that size's layout matches.
    #[test]
    fn known_sizes_with_wrong_crcs_are_refused() {
        for l in DR2_LAYOUTS.iter().chain(OTR_LAYOUTS) {
            let good = synthetic(l);
            for &(a, z) in l.sections {
                let mut bad = good.clone();
                bad[(a + z) / 2] ^= 1;
                assert!(!looks_dr2(&bad) && !looks_otr(&bad), "{} section {a:#x}", l.len);
            }
            // A blank file of the size has matching (zero) CRCs but is no save.
            assert!(!looks_dr2(&vec![0u8; l.len]) && !looks_otr(&vec![0u8; l.len]));
        }
    }

    /// `DR_SAVES="a|b|c"`: each real save opens and writes back byte for byte.
    #[test]
    #[ignore]
    fn real_saves_round_trip() {
        let Ok(list) = std::env::var("DR_SAVES") else { return };
        for p in list.split('|') {
            let d = std::fs::read(p).unwrap();
            let doc = if looks_dr1(&d) {
                parse_dr1(&d)
            } else if looks_dr2(&d) {
                parse_dr2(&d)
            } else {
                parse_otr(&d)
            }
            .unwrap_or_else(|e| panic!("{p}: {e}"));
            println!("{p}: {}", doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d, "{p}");
            // An edit of the money is written, the CRCs follow, and the file opens again.
            let mut doc = doc;
            let who = if doc.view.get("Frank").is_some() { "/Frank" } else { "/Slot 1" };
            if doc.set(&format!("{who}/Money"), Value::from(4321)).is_ok() {
                let out = doc.to_bytes().unwrap();
                assert!(looks_dr2(&out) || looks_otr(&out), "{p}");
                let again = if looks_dr2(&out) { parse_dr2(&out) } else { parse_otr(&out) }.unwrap();
                assert_eq!(again.view.pointer(&format!("{who}/Money")), Some(&Value::from(4321)), "{p}");
                let changed = out.iter().zip(&d).filter(|(a, b)| a != b).count();
                println!("{p}: money edit changed {changed} bytes");
            }
        }
    }
}
