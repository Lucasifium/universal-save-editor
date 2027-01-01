//! Tokyo Xanadu eX+ (PC): `saveNNN.dat`, 1,408,880 bytes, no checksum.
//!
//! The size and the number 8 are followed by two copies of the game (0xABDF8 bytes each): the first is the save,
//! the second the state a little before it. The file ends with the date. A copy has three bags with short records
//! (see `falcom_bag`). The first bag is the one in use and the next belongs to the story that is
//! waiting. The yen of each follow.
//!
//! Item numbers and names follow kiseki_ce (eArmada8, GPL-3.0).
//!
//! The first Tokyo Xanadu (PS Vita): the same file packed. Its length unpacked, its length packed (these three numbers
//! included) and a byte that is rare in it, each a u32. After that byte come how far back and how many bytes to copy;
//! twice the byte is the byte itself, and distances from it up are one more. What a longer save left behind can follow.
//! Unpacked it starts with the 8 and holds one copy, with the bag and the yen a little further on.

use super::falcom_bag::Records;
use super::fields::{Builder, Checksum, Kind};
use super::xanadu_items::ITEMS;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Tokyo Xanadu eX+ save";
const SIZE: usize = 0x15_7F70;
const BAG: Range<usize> = 0x2_AB84..0x3_2B84;
const YEN: usize = 0x4_306C;
const YEN_CAP: i64 = 9_999_999;
const DATE: usize = SIZE - 20;
const STACK: i64 = 99;
const MATERIAL: i64 = 999;

pub fn looks(d: &[u8]) -> bool {
    let half = |at: usize| u16::from_le_bytes([d[at], d[at + 1]]);
    d.len() == SIZE
        && d[..4] == (SIZE as u32).to_le_bytes()
        && d[4..8] == [8, 0, 0, 0]
        && (2015..2100).contains(&half(DATE))
        && (1..13).contains(&half(DATE + 2))
        && Records::Short.held(&d[BAG]).is_some()
}

fn put(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    Records::Short.refill(&mut d[BAG], chosen)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Tokyo Xanadu eX+ save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Yen"], YEN, Kind::U32, 0, YEN_CAP);
    Records::Short.offer(&mut b, &d[BAG], ITEMS, |_, kind| if kind == b'M' { MATERIAL } else { STACK });
    Ok(b.finish_with(KIND, Checksum::None, Some(put)))
}

pub const VITA: &str = "Tokyo Xanadu save";
const VITA_SIZE: usize = 0xA_1B30;
const VITA_BAG: Range<usize> = 0x2_AD28..0x3_2D28;
const VITA_YEN: usize = VITA_BAG.start + YEN - BAG.start;

fn word(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mark = u8::try_from(word(d, 8)?).ok().filter(|_| word(d, 0) == Some(VITA_SIZE))?;
    let mut from = d.get(12..word(d, 4)?)?.iter().copied();
    let mut out = Vec::with_capacity(VITA_SIZE);
    while let Some(x) = from.next() {
        let back = if x == mark { from.next()? } else { x };
        if x != mark || back == mark {
            out.push(back);
            continue;
        }
        let start = out.len().checked_sub(usize::from(back - u8::from(back > mark)))?;
        let n = usize::from(from.next()?);
        if start == out.len() || out.len() + n > VITA_SIZE {
            return None;
        }
        (start..start + n).for_each(|i| out.push(out[i]));
    }
    (out.len() == VITA_SIZE).then_some(out)
}

fn pack(outer: &[u8], plain: &[u8]) -> Vec<u8> {
    let mut seen = [0usize; 256];
    plain.iter().for_each(|x| seen[usize::from(*x)] += 1);
    let mark = (1..=255u8).min_by_key(|x| seen[usize::from(*x)]).unwrap_or(1);
    let mut out = vec![0; 12];
    let mut at = 0;
    while at < plain.len() {
        let same = |back: usize| plain[at..].iter().zip(&plain[at - back..]).take(254).take_while(|(a, b)| a == b).count();
        let mut best = (0, 0);
        for back in 1..=at.min(254) {
            let n = same(back);
            if n > best.0 {
                best = (n, back as u8);
            }
            if n == 254 {
                break;
            }
        }
        let (n, back) = best;
        if n > 3 {
            out.extend([mark, back + u8::from(back >= mark), n as u8]);
            at += n;
        } else {
            out.extend(std::iter::repeat_n(plain[at], 1 + usize::from(plain[at] == mark)));
            at += 1;
        }
    }
    for (i, n) in [plain.len(), out.len(), mark.into()].into_iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&(n as u32).to_le_bytes());
    }
    out.extend_from_slice(outer.get(out.len()..).unwrap_or_default());
    out
}

fn put_vita(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    Records::Short.refill(&mut d[VITA_BAG], chosen)
}

/// Whether the file is one that is unpacked here, so nothing else should do it first.
pub fn unpacks(d: &[u8]) -> bool {
    word(d, 0) == Some(VITA_SIZE) && unpack(d).is_some()
}

pub fn parse_vita(d: &[u8]) -> Option<TreeDoc> {
    let plain = unpack(d)?;
    if plain[..4] != [8, 0, 0, 0] || Records::Short.held(&plain[VITA_BAG]).is_none() {
        return None;
    }
    let mut b = Builder::new(&plain);
    b.inside(d, pack);
    b.ranged(&["Party", "Yen"], VITA_YEN, Kind::U32, 0, YEN_CAP);
    // The list has items that only eX+ knows, so nothing new is offered.
    let held: Vec<_> = ITEMS.iter().map(|i| (i.0, i.1.to_ascii_lowercase(), i.2)).collect();
    Records::Short.offer(&mut b, &plain[VITA_BAG], &held, |_, kind| if kind == b'M' { MATERIAL } else { STACK });
    Some(b.finish_with(VITA, Checksum::None, Some(put_vita)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(items: &[(u16, u32)]) -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        d[..4].copy_from_slice(&(SIZE as u32).to_le_bytes());
        d[4] = 8;
        d[DATE..DATE + 4].copy_from_slice(&[0xE4, 7, 12, 0]);
        for (i, r) in d[BAG].chunks_exact_mut(16).enumerate() {
            let (id, n) = items.get(i).copied().unwrap_or((9999, 0));
            r[..2].copy_from_slice(&id.to_le_bytes());
            r[4..8].copy_from_slice(&n.to_le_bytes());
        }
        d
    }

    #[test]
    fn items_and_yen_are_written_to_the_save_in_use() {
        let d = made(&[(0, 5), (2000, 998), (2002, 9999), (160, 1)]);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        for (p, v) in [("Supplies/Cure Potion I", 0), ("Upgrade materials/Fire Shard", 999), ("Elements/Force I", 99)] {
            t.set(&format!("/Items/{p}"), v.into()).unwrap();
        }
        t.set("/Party/Yen", 1234.into()).unwrap();
        assert!(t.set("/Items/Supplies/Elixir", 100.into()).is_err());
        assert!(t.view["Items"]["Clothing"].get("Plate II").is_none(), "not offered");
        let out = t.to_bytes().unwrap();
        let mut hoped = made(&[(2000, 999), (2002, 9999), (160, 1), (3300, 99)]);
        hoped[YEN..YEN + 4].copy_from_slice(&1234u32.to_le_bytes());
        assert!(out == hoped);
        assert_eq!(*parse(&out).unwrap().view, *t.view);
    }

    #[test]
    fn the_vita_save_is_unpacked_and_packed() {
        let mut plain = vec![0u8; VITA_SIZE];
        plain[0] = 8;
        // Every byte is in it, so the rare one is too.
        (0..3000).for_each(|i| plain[0x100 + i] = (i * i / 7) as u8);
        for (i, r) in plain[VITA_BAG].chunks_exact_mut(16).enumerate() {
            let (id, n) = [(0u16, 5u8), (2000, 31)].get(i).copied().unwrap_or((9999, 0));
            r[..2].copy_from_slice(&id.to_le_bytes());
            r[4] = n;
        }
        let mut file = pack(&[], &plain);
        assert!(file.len() < 20_000 && unpack(&file).unwrap() == plain);
        file.extend([7; 9000]);
        let long = file.len();
        let opened = crate::formats::decode_with(&file, &crate::formats::Options::default());
        let crate::formats::Content::Tree(mut t) = opened.content else { panic!("not opened") };
        assert_eq!((t.kind_name.as_str(), t.view["Items"]["Supplies"]["Cure Potion I"].as_i64()), (VITA, Some(5)));
        assert!(t.to_bytes().unwrap() == file);
        t.set("/Party/Yen", 1234.into()).unwrap();
        t.set("/Items/Supplies/Cure Potion I", 0.into()).unwrap();
        let out = t.to_bytes().unwrap();
        let new = unpack(&out).unwrap();
        assert_eq!((out.len(), out[long - 1]), (long, 7));
        assert_eq!((new[VITA_YEN..VITA_YEN + 2].to_vec(), new[VITA_BAG.start], new[VITA_BAG.start + 4]), (vec![0xD2, 4], 0xD0, 31));
        file[4] ^= 1;
        assert!(!unpacks(&file) && !unpacks(&file[..5000]));
    }

    #[test]
    fn a_broken_save_is_refused() {
        let d = made(&[(0, 5)]);
        let mut date = d.clone();
        date[DATE] = 0;
        let mut full = d.clone();
        full[BAG].fill(0);
        assert!(looks(&d) && !looks(&date) && !looks(&full) && !looks(&d[1..]) && !looks(&[]));
    }

    #[test]
    fn every_item_has_its_own_name() {
        assert!(ITEMS.is_sorted_by(|a, b| a.0 < b.0));
        let mut names: Vec<_> = ITEMS.iter().map(|x| (x.1.to_ascii_uppercase(), x.2)).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ITEMS.len());
    }

    /// XANADU_SAMPLE = a saveNNN.dat.
    #[test]
    fn public_sample_if_given() {
        use crate::formats::{decode_with, encode, Content, Options};
        let Ok(path) = std::env::var("XANADU_SAMPLE") else { return };
        let file = std::fs::read(path).unwrap();
        let mut opened = decode_with(&file, &Options::default());
        assert!(encode(&opened.layers, &opened.content).unwrap() == file, "unchanged");
        let Content::Tree(doc) = &mut opened.content else { panic!("not opened") };
        assert_eq!(doc.kind_name, KIND);
        doc.set("/Party/Yen", 1_234_567.into()).unwrap();
        doc.set("/Items/Supplies/Cure Potion I", 0.into()).unwrap();
        doc.set("/Items/Supplies/Elixir", 42.into()).unwrap();
        if let Ok(to) = std::env::var("XANADU_OUT") {
            std::fs::write(to, encode(&opened.layers, &opened.content).unwrap()).unwrap();
        }
    }
}
