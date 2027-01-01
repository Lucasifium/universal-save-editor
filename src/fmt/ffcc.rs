//! Final Fantasy Crystal Chronicles (GameCube): four slots behind the banner of the memory card file.
//!
//! The numbers of a slot are turned by a count of bits the game picks at each save, and a CRC-32
//! covers them. The layout and which items a bag can take are documented by ffcc-gci (ailequal).

use super::bytes::{be16_or_0, be32_or_0};
use super::consoles::{choices, tables};
use super::crc32_msb;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Final Fantasy Crystal Chronicles save";
const FILE: usize = 0x2C040;
const FIRST: usize = 0x4040;
const SLOT: usize = 0xA000;
/// The start of a slot is stored as it is.
const OPEN: usize = 0x18;
const SUM: usize = 0x1C;
const COVERED: usize = 0x8BD0;
const PEOPLE: usize = 0x14D0;
const PERSON: usize = 0x9C0;
const HELD: usize = 0x28;
const WORN: usize = 0x34;
const BAG: usize = 0x3C;
const ROOM: usize = 64;
const ARTIFACTS: usize = 0xBC;
const FIRST_ARTIFACT: u64 = 159;
const FIRST_DESIGN: u64 = 401;
/// Who can use each design: anyone, one tribe (Clavat, Lilty, Yuke, Selkie), men or women.
const USERS: &[u8] = b"aaaaaaallcsaaaaaaaaaaaaaccccccccccllllllllyyyyyyyyysssssssssaaaaaaaaycwsssmyclsaycmwlsllyyyaa";

/// A slot as the game works with it.
fn open(s: &[u8]) -> Vec<u8> {
    let turned = s[OPEN..].chunks_exact(4).flat_map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]).rotate_right(u32::from(s[0x11]) % 32).to_be_bytes());
    s[..OPEN].iter().copied().chain(turned).collect()
}

fn close(s: &[u8]) -> Vec<u8> {
    let turned = s[OPEN..].chunks_exact(4).flat_map(|w| u32::from_be_bytes([w[0], w[1], w[2], w[3]]).rotate_left(u32::from(s[0x11]) % 32).to_le_bytes());
    s[..OPEN].iter().copied().chain(turned).collect()
}

fn sum(s: &[u8]) -> u32 {
    !crc32_msb(crc32_msb(!0, &s[..SUM]), &s[SUM + 4..COVERED])
}

/// The slots in use, opened.
fn slots(d: &[u8]) -> Vec<(usize, Vec<u8>)> {
    if d.len() != FILE || !d.starts_with(b"GCC") || &d[4..6] != b"01" {
        return vec![];
    }
    let good = |s: &Vec<u8>| s.starts_with(b"GDS\0FFCCGC\0\x001.00") && sum(s) == be32_or_0(s, SUM);
    (0..4).map(|i| (i, open(&d[FIRST + i * SLOT..][..SLOT]))).filter(|s| good(&s.1)).collect()
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    for ((i, _), s) in slots(outer).iter().zip(inner.chunks_exact(SLOT)) {
        let mut s = s.to_vec();
        let new = sum(&s);
        s[SUM..SUM + 4].copy_from_slice(&new.to_be_bytes());
        out[FIRST + i * SLOT..][..SLOT].copy_from_slice(&close(&s));
    }
    out
}

fn bag(person: &[u8]) -> [u16; ROOM] {
    std::array::from_fn(|i| be16_or_0(person, BAG + 2 * i))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let slots = slots(d);
    if slots.is_empty() {
        return None;
    }
    let inner = slots.iter().flat_map(|s| &s.1).copied().collect::<Vec<_>>();
    let items = choices(&tables().lists["ffcc.item"]);
    let mut b = Builder::new(&inner);
    b.big_endian = true;
    b.inside(d, put_back);
    for (n, (i, s)) in slots.iter().enumerate() {
        let slot = format!("Slot {}", i + 1);
        for who in 0..8 {
            let at = PEOPLE + who * PERSON;
            let p = &s[at..at + PERSON];
            if be32_or_0(p, 0x5B4) == 0 {
                continue;
            }
            let at = n * SLOT + at;
            let number = (who + 1).to_string();
            let name: String = p[0xF0..0x100].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
            let plain = !name.is_empty() && name.bytes().all(|c| c == b' ' || c.is_ascii_graphic());
            let title = if plain { format!("{slot}, {number}. {name}") } else { format!("{slot}, {number}") };
            b.ranged(&["Characters", &title, "Gil"], at + 0xEC, Kind::I32, 0, 99_999_999);
            let bag = bag(p);
            let used = bag.iter().filter(|x| **x != u16::MAX).count();
            b.info(&["Characters", &title, "Items held"], used);
            let tribe = b"clys".get(usize::from(be16_or_0(p, 0x2E)));
            for (item, id) in &items {
                if *id < 293 {
                    let bit = (id - FIRST_ARTIFACT) as usize;
                    b.tick(&[&slot, "Artifacts", item, &number], at + ARTIFACTS + bit / 32 * 4, Kind::U32, bit as u32 % 32);
                    continue;
                }
                let have = bag.iter().filter(|x| u64::from(**x) == *id).count();
                let (part, most) = match id.checked_sub(FIRST_DESIGN) {
                    // One of each is all the game gives.
                    Some(n) if USERS[n as usize] == b'a' || Some(&USERS[n as usize]) == tribe => ("Designs", have.max(1)),
                    Some(_) => continue,
                    None => ("Items", have + ROOM - used),
                };
                // What is worn stays.
                let worn = (0..4).filter(|i| bag.get(usize::from(be16_or_0(p, WORN + 2 * i))).is_some_and(|x| u64::from(*x) == *id)).count();
                b.count(&[&slot, part, item, &number], have as i64, worn as i64, most as i64, format!("{at}:{id}"));
            }
        }
    }
    Some(b.finish_with(KIND, Checksum::None, Some(apply)).with_note(tx("Close the emulator first.")))
}

fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut wanted = vec![];
    for (tag, v) in chosen {
        let (at, id) = tag.split_once(':').ok_or(problem!(Lost, "this place is unknown"))?;
        let number = |x: &str| x.parse::<usize>().map_err(|_| problem!(Whole));
        wanted.push((number(at)?, number(id)? as u16, number(v)?));
    }
    // What is thrown away makes room first.
    for add in [false, true] {
        for &(at, id, want) in &wanted {
            let p = d.get_mut(at..at + PERSON).ok_or(problem!(Lost, "this place is unknown"))?;
            let mut now = bag(p);
            let worn: Vec<u16> = (0..4).map(|i| be16_or_0(p, WORN + 2 * i)).collect();
            let have = now.iter().filter(|x| **x == id).count();
            if add {
                for _ in have..want {
                    *now.iter_mut().find(|x| **x == u16::MAX).ok_or(problem!(NoRoom, "the bag has no room for this"))? = id;
                }
            } else {
                let loose = now.iter_mut().enumerate().rev().filter(|(i, x)| **x == id && !worn.contains(&(*i as u16)));
                loose.take(have.saturating_sub(want)).for_each(|(_, x)| *x = u16::MAX);
            }
            for (i, x) in now.iter().enumerate() {
                p[BAG + 2 * i..][..2].copy_from_slice(&x.to_be_bytes());
            }
            let used = now.iter().filter(|x| **x != u16::MAX).count() as u16;
            p[HELD..HELD + 2].copy_from_slice(&used.to_be_bytes());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; FILE];
        d[..8].copy_from_slice(b"GCCP01\xFF\x02");
        for (slot, key) in [(0, 0x15), (2, 0)] {
            let mut s = vec![0; SLOT];
            s[..17].copy_from_slice(b"GDS\0FFCCGC\0\x001.00E");
            s[0x11] = key;
            for (who, name, tribe) in [(0, "Player", 2), (3, "\u{1}", 3)] {
                let p = &mut s[PEOPLE + who * PERSON..][..PERSON];
                p[BAG..BAG + 2 * ROOM].fill(0xFF);
                for (i, id) in [36u16, 69, 107, 293, 384, 384].iter().enumerate() {
                    p[BAG + 2 * i..][..2].copy_from_slice(&id.to_be_bytes());
                }
                p[HELD + 1] = 6;
                p[WORN..WORN + 8].copy_from_slice(&[0, 0, 0, 1, 0, 2, 0xFF, 0xFF]);
                p[0x2F] = tribe;
                p[0xEE] = 3;
                p[0xF0..][..name.len()].copy_from_slice(name.as_bytes());
                p[0x5B7] = 1;
            }
            let new = sum(&s);
            s[SUM..SUM + 4].copy_from_slice(&new.to_be_bytes());
            d[FIRST + slot * SLOT..][..SLOT].copy_from_slice(&close(&s));
        }
        d
    }

    #[test]
    fn bags_artifacts_and_gil_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Characters"]["Slot 1, 1. Player"]["Gil"], 768);
        assert!(doc.view["Characters"].get("Slot 3, 4").is_some() && doc.view.get("Slot 2").is_none());
        // A Yuke can't use what is made for Selkies.
        assert!(doc.view.pointer("/Slot 1/Designs/Iron Belt/1").is_none() && doc.view.pointer("/Slot 1/Designs/Iron Belt/4").is_some());
        doc.set("/Characters/Slot 1, 1. Player/Gil", 5000.into()).unwrap();
        doc.set("/Slot 1/Artifacts/Sun Pendant/1", true.into()).unwrap();
        doc.set("/Slot 1/Items/Mythril/1", 58.into()).unwrap();
        doc.set("/Slot 1/Items/Star Carrot/1", 0.into()).unwrap();
        assert!(doc.set("/Slot 1/Items/Iron/1", 59.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[FIRST + SLOT..], d[FIRST + SLOT..]);
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Slot 1/Items/Mythril/1").unwrap(), 58);
        assert_eq!(again.view.pointer("/Slot 1/Items/Star Carrot/4").unwrap(), 2);
        assert_eq!(again.view.pointer("/Slot 1/Artifacts/Sun Pendant/1").unwrap(), true);
        assert_eq!(again.view["Characters"]["Slot 1, 1. Player"]["Items held"], 62);
        assert_eq!(be16_or_0(&open(&out[FIRST..FIRST + SLOT]), PEOPLE + HELD), 62);
    }

    #[test]
    fn a_wrong_sum_or_a_short_file_is_not_opened() {
        let mut d = sample();
        d[FIRST + 0x2000] ^= 1;
        assert!(parse(&d).unwrap().view.get("Slot 1").is_none());
        d[FIRST + 2 * SLOT + 0x2000] ^= 1;
        assert!(parse(&d).is_none() && parse(&sample()[1..]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("ffcc", &sample(), 10);
    }
}
