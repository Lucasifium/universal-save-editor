//! The Surge and The Surge 2 (`autosave<N>.sav`). 100 plain bytes come first: a marker, the hash of
//! the unpacked data, what the load menu shows (date, time played, core level) and the packed and
//! unpacked sizes, all little-endian. The zlib data behind it is big-endian and names everything by
//! the same hash, with eight zero bytes behind each name.

use super::super::bytes::{be32_or_0, le32_or_0, put32, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::super::zlib::{unzlib, zlib};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND_1: &str = "The Surge save";
const KIND_2: &str = "The Surge 2 save";
const MARK: [u8; 4] = [0xFF, 0xB2, 0x5A, 0x53];
const HEAD: usize = 100;
const LEVEL: usize = 0x28;
/// Scrap is kept as a 32-bit float, which holds every whole number up to here.
const MOST_SCRAP: i64 = 1 << 24;

/// The first game keeps the player at a fixed place.
const CARRIED_1: usize = 0x4B4;
const BANKED_1: usize = 0x4B8;
const LEVEL_1: usize = 0x4EC;
const BEHIND_LEVEL_1: [u8; 13] = [0, 0, 0, 1, 0, 0, 0, 1, 1, 0xA6, 0xFD, 0x45, 0x83];
/// What stands before everything in the inventory, with the thing itself 12 bytes on.
const ITEM: [u8; 12] = [0x2E, 0x76, 0x41, 0x68, 0, 0, 0, 0, 0, 0, 0, 0];

pub(super) fn hash(d: &[u8]) -> u32 {
    d.iter().fold(0, |h: u32, &c| h.wrapping_mul(65_599).wrapping_add(c.into()))
}

/// No save unpacks to more than this.
const BIGGEST: usize = 1 << 26;

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if !d.starts_with(&MARK) || u32_at(d, 8) != Some(0x4C) || d.len() < HEAD + 8 {
        return None;
    }
    let (packed, size) = (le32_or_0(d, 92) as usize, le32_or_0(d, 96) as usize);
    if size > BIGGEST {
        return None;
    }
    let out = unzlib(d.get(HEAD..HEAD.checked_add(packed)?)?, size)?;
    (d.len() == HEAD + packed && hash(&out) == le32_or_0(d, 4)).then_some(out)
}

fn pack(outer: &[u8], plain: &[u8]) -> Vec<u8> {
    let body = zlib(plain, 6);
    let mut out = outer[..HEAD].to_vec();
    put32(&mut out, 4, hash(plain));
    put32(&mut out, 92, body.len() as u32);
    put32(&mut out, 96, plain.len() as u32);
    out.extend(body);
    out
}

/// Where the values of `name` are.
fn all<'a>(d: &'a [u8], name: &str) -> impl Iterator<Item = usize> + 'a {
    let mut key = [0; 12];
    key[..4].copy_from_slice(&hash(name.as_bytes()).to_be_bytes());
    d.windows(12).enumerate().filter(move |(_, w)| *w == key).map(|(i, _)| i + 12)
}

/// The second game: where the player's level, carried and banked scrap are. Each value has its
/// type before it; the player's list comes before those of everybody else.
fn player_2(d: &[u8], level: u32) -> Option<[usize; 3]> {
    let lv = all(d, "CharacterLevel").next()?;
    let cur = all(d, "CurrentExperience").next()?;
    let bank = all(d, "BankedExperience").next()?;
    let types = [d.get(lv)?, d.get(cur)?, d.get(bank)?] == [&0x0E, &3, &3];
    (types && lv < cur && cur < bank && bank < lv + 0x100 && be32_or_0(d, lv + 1) == level).then_some([lv + 1, cur + 1, bank + 1])
}

fn is_first(d: &[u8], level: u32) -> bool {
    be32_or_0(d, LEVEL_1) == level && d.get(LEVEL_1 + 4..).is_some_and(|r| r.starts_with(&BEHIND_LEVEL_1))
}

fn whole(d: &[u8], at: usize) -> bool {
    let f = f32::from_bits(be32_or_0(d, at));
    (0.0..=2e9).contains(&f)
}

/// The materials of the first game, by what they upgrade, with their tier and amount. A save can
/// keep an older copy of the inventory further on.
fn materials(d: &[u8]) -> Vec<(&'static str, u32, u32)> {
    const PARTS: [(&str, &str); 6] = [("Weapon", "weapon"), ("Head", "head"), ("Body", "chest"), ("Arms", "arm"), ("Legs", "leg"), ("Special", "special")];
    let held: Vec<(u32, u32, u32)> = d
        .windows(32)
        .filter(|w| w.starts_with(&ITEM))
        .map(|w| (be32_or_0(w, 12), be32_or_0(w, 24), be32_or_0(w, 28)))
        .collect();
    let mut out = vec![];
    for (part, id) in PARTS {
        for tier in 1..=20 {
            let id = hash(format!("material_{id}_tier{tier}").as_bytes());
            if let Some(&(_, _, n)) = held.iter().find(|h| h.0 == id && h.1 == tier && h.2 > 0) {
                out.push((part, tier, n));
            }
        }
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&MARK) && parse(d).is_ok()
}

pub fn parse(outer: &[u8]) -> Result<TreeDoc, String> {
    let d = unpack(outer).ok_or(ODD)?;
    let level = le32_or_0(outer, LEVEL);
    let first = is_first(&d, level);
    let (carried, banked) = if first {
        (CARRIED_1, BANKED_1)
    } else {
        let [_, carried, banked] = player_2(&d, level).ok_or(ODD)?;
        (carried, banked)
    };
    if !whole(&d, carried) || !whole(&d, banked) {
        return Err(ODD.into());
    }
    let mut b = Builder::new(&d);
    b.big_endian = true;
    for (name, at) in [(tx("Tech scrap carried"), carried), (tx("Tech scrap banked"), banked)] {
        let now = f32::from_bits(be32_or_0(&d, at)) as i64;
        b.ranged(&["Player", name], at, Kind::F32Int, 0, MOST_SCRAP.max(now));
    }
    b.info(&["Player", tx("Core level")], level);
    if first {
        for (part, tier, n) in materials(&d) {
            b.info(&["Materials", part, &tier.to_string()], n);
        }
    }
    b.inside(outer, pack);
    Ok(b.finish(if first { KIND_1 } else { KIND_2 }, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(plain: &[u8], level: u32) -> Vec<u8> {
        let mut head = vec![0; HEAD];
        head[..4].copy_from_slice(&MARK);
        put32(&mut head, 8, 0x4C);
        put32(&mut head, LEVEL, level);
        pack(&head, plain)
    }

    fn first() -> Vec<u8> {
        let mut d = vec![0; 0x600];
        d[CARRIED_1..CARRIED_1 + 4].copy_from_slice(&182f32.to_be_bytes());
        d[BANKED_1..BANKED_1 + 4].copy_from_slice(&29_785f32.to_be_bytes());
        d[LEVEL_1 + 3] = 65;
        d[LEVEL_1 + 4..LEVEL_1 + 17].copy_from_slice(&BEHIND_LEVEL_1);
        for n in [55u32, 7] {
            d.extend(ITEM);
            d.extend(hash(b"material_weapon_tier1").to_be_bytes());
            d.extend([0; 8]);
            d.extend(1u32.to_be_bytes());
            d.extend(n.to_be_bytes());
            d.extend([0; 32]);
        }
        file(&d, 65)
    }

    fn second() -> Vec<u8> {
        let mut d = vec![0; 0x100];
        for (level, scrap) in [(15u32, 79f32), (1, 0.0)] {
            for (name, kind, v) in [("CharacterLevel", 0x0E, level), ("CurrentExperience", 3, scrap.to_bits()), ("BankedExperience", 3, 0)] {
                d.extend(hash(name.as_bytes()).to_be_bytes());
                d.extend([0; 8]);
                d.push(kind);
                d.extend(v.to_be_bytes());
            }
            d.extend([0; 0x100]);
        }
        file(&d, 15)
    }

    #[test]
    fn scrap_of_both_games() {
        for (d, kind, carried, banked) in [(first(), KIND_1, 182, 29_785), (second(), KIND_2, 79, 0)] {
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Player"]["Tech scrap carried"], carried);
            assert_eq!(doc.view["Player"]["Tech scrap banked"], banked);
            doc.set("/Player/Tech scrap banked", MOST_SCRAP.into()).unwrap();
            assert!(doc.set("/Player/Tech scrap banked", 20_000_000.into()).is_err());
            let out = doc.to_bytes().unwrap();
            let (was, now) = (unpack(&d).unwrap(), unpack(&out).unwrap());
            assert!(was.iter().zip(&now).filter(|(a, b)| a != b).count() <= 4);
            let back = parse(&out).unwrap();
            assert_eq!(back.view["Player"]["Tech scrap banked"], MOST_SCRAP);
            assert_eq!(back.view["Player"]["Tech scrap carried"], carried);
        }
    }

    #[test]
    fn names_and_older_copy() {
        assert_eq!(hash(b"CharacterLevel"), 0x8DBB_F3DB);
        assert_eq!(hash(b"BankedExperience"), 0xF428_4F45);
        let doc = parse(&first()).unwrap();
        assert_eq!(doc.view["Materials"]["Weapon"]["1"], 55);
    }

    #[test]
    fn damaged_files_stay_out() {
        for d in [first(), second()] {
            let mut bad = d.clone();
            bad[4] ^= 1;
            assert!(!looks(&bad));
            assert!(!looks(&d[..d.len() - 1]));
            let mut bad = d.clone();
            bad[LEVEL] += 1;
            assert!(!looks(&bad), "the two core levels differ");
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("autosave0.sav", &first(), 20);
        crate::edit_fuzz::edits_hold("autosave1.sav", &second(), 20);
    }
}
