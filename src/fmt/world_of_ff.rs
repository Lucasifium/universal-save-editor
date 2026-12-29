//! World of Final Fantasy saves (Vita `gamedata0000.sav`, Switch `gamedata`), 512,000 bytes made of
//! blocks: a checksum, a four-letter tag, a version, the block's length and its data. "PATY" holds
//! the twins, every mirage (0x84C bytes each) and the gil, "ITEM" the bag as pairs of id and count.
//!
//! A checksum's low half adds up every byte plus one times its place counted from one, and the
//! length; its high half multiplies by 0x8965 before adding each byte, starting from 1. Both are
//! over the block without the checksum itself. Worked out from public saves.

use super::bytes::{le32_or_0, put32};
use super::fields::{unique, Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "World of Final Fantasy save";
const SIZE: usize = 512_000;
/// Where the blocks with values start, and their length.
const PARTY: (usize, usize) = (0x570, 0x37010);
const BAG: (usize, usize) = (0x37580, 0x3C10);
const GIL: usize = 0x344B8;
const MEMBERS: usize = 0x700;
const MEMBER: usize = 0x84C;
const MOST_MEMBERS: usize = 100;
const NONE: u32 = u32::MAX;
/// The most that is known from saves.
const MOST_GIL: i64 = 9_999_999;
const MOST_EXPERIENCE: i64 = 5_674_852;
const MOST_ITEMS: i64 = 999;

fn sum(block: &[u8]) -> u32 {
    let body = &block[4..];
    let (mut low, mut high) = (body.len() as u32, 1u32);
    for (i, b) in body.iter().enumerate() {
        let b = u32::from(*b);
        low = low.wrapping_add((b + 1).wrapping_mul(i as u32 + 1));
        high = (high * 0x8965 + b) & 0xFFFF;
    }
    high << 16 | low & 0xFFFF
}

fn block<'a>(d: &'a [u8], (at, len): (usize, usize), tag: &[u8]) -> Option<&'a [u8]> {
    let b = d.get(at..at + len)?;
    (b[4..8] == *tag && le32_or_0(b, 12) as usize == len && le32_or_0(b, 0) == sum(b)).then_some(b)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[4..8] == *b"INFO" && block(d, PARTY, b"PATY").is_some() && block(d, BAG, b"ITEM").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a World of Final Fantasy save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Gil"], GIL, Kind::U32, 0, MOST_GIL);
    let mut seen = vec![];
    for at in (0..MOST_MEMBERS).map(|i| MEMBERS + i * MEMBER) {
        let id = le32_or_0(d, at);
        let name = d[at + 0x10..at + 0x40].split(|c| *c == 0).next().unwrap_or(&[]);
        let Some(name) = std::str::from_utf8(name).ok().filter(|n| !n.is_empty() && id != 0 && id != NONE) else { continue };
        let name = unique(&mut seen, name);
        b.ranged(&["Mirages", &name, tx("Experience")], at + 4, Kind::U32, 0, MOST_EXPERIENCE);
    }
    let mut seen = vec![];
    for at in (BAG.0 + 16..BAG.0 + BAG.1).step_by(8) {
        let (id, n) = (le32_or_0(d, at), le32_or_0(d, at + 4));
        if id != 0 && id != NONE && n != 0 {
            b.ranged(&["Items", &unique(&mut seen, &id.to_string())], at + 4, Kind::U32, 1, MOST_ITEMS);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    for (at, len) in [PARTY, BAG] {
        let n = sum(&d[at..at + len]);
        put32(d, at, n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(d: &[u8]) -> TreeDoc {
        match crate::formats::decode_with(d, &crate::formats::Options::default()).content {
            crate::formats::Content::Tree(t) => *t,
            _ => panic!("not opened"),
        }
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[4..8].copy_from_slice(b"INFO");
        for ((at, len), tag) in [(PARTY, b"PATY"), (BAG, b"ITEM")] {
            d[at + 4..at + 8].copy_from_slice(tag);
            put32(&mut d, at + 12, len as u32);
        }
        put32(&mut d, GIL, 500);
        d[MEMBERS + 0x10..MEMBERS + 0x14].copy_from_slice(b"Lann");
        for i in [1, 2] {
            put32(&mut d, MEMBERS + i * MEMBER, 7000);
            d[MEMBERS + i * MEMBER + 0x10..MEMBERS + i * MEMBER + 0x14].copy_from_slice(b"Tama");
        }
        put32(&mut d, BAG.0 + 24, 34);
        put32(&mut d, BAG.0 + 28, 5);
        fix(&mut d);
        d
    }

    #[test]
    fn gil_mirages_and_items_change_with_their_checksums() {
        let d = sample();
        let mut doc = opened(&d);
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND, d.clone()));
        doc.set("/Player/Gil", 77.into()).unwrap();
        doc.set("/Mirages/Tama (2)/Experience", 9.into()).unwrap();
        doc.set("/Items/34", 999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out) && doc.view.pointer("/Mirages/Lann").is_none());
        assert_eq!((le32_or_0(&out, GIL), le32_or_0(&out, MEMBERS + 2 * MEMBER + 4), le32_or_0(&out, BAG.0 + 28)), (77, 9, 999));
        let mut bad = d;
        bad[GIL] ^= 1;
        assert!(!looks(&bad));
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
