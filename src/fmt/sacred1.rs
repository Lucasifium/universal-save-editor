//! Sacred and Sacred Underworld heroes (`hero<number>.pax`): a table of parts (number, place and
//! full size) at 0x100, most of them zlib behind a head of 32 bytes. The hero is in part 0xC7,
//! a short card with name, level and class in part 0xC3.

use super::bytes::{le16, le16_or_0, le32, le32_or_0, put32, size_at};
use super::fields::{Builder, Checksum, Kind};
use super::zlib::{unzlib, zlib};
use crate::tree::TreeDoc;

pub const KIND: &str = "Sacred hero";

const TABLE: usize = 0x100;
const TABLE_END: usize = 0x1C0;
const HERO: u32 = 0xC7;
const CARD: u32 = 0xC3;
const PACKED: [u8; 4] = [0xDE, 0xC0, 0xAD, 0xBA];
const PACKED_HEAD: usize = 32;
/// In front of the hero's own values.
const MARK: [u8; 4] = [0xEF, 0xBE, 0xAD, 0xDE];
const HERO_SIZE: usize = 0x80;

const ATTRIBUTES: [&str; 6] = ["Strength", "Endurance", "Dexterity", "Physical regeneration", "Mental regeneration", "Charisma"];

/// The row of a part in the table, its place and its full size.
fn part(d: &[u8], id: u32) -> Option<(usize, usize, usize)> {
    let row = (TABLE..TABLE_END).step_by(12).find(|r| le32_or_0(d, *r) == id)?;
    Some((row, size_at(d, row + 4)?, size_at(d, row + 8)?))
}

/// Where the zlib data of the hero is, and what it holds.
fn hero(d: &[u8]) -> Option<(std::ops::Range<usize>, Vec<u8>)> {
    let (_, at, full) = part(d, HERO)?;
    // The parts come behind the table.
    if at < TABLE_END || full > 1 << 20 || d.get(at..)?.get(..4)? != PACKED {
        return None;
    }
    let from = at + PACKED_HEAD;
    let to = from.checked_add(size_at(d, at + 4)?)?;
    Some((from..to, unzlib(d.get(from..to)?, full)?))
}

/// The hero packed again, with the parts behind it moved along.
fn put(file: &[u8], hero_now: &[u8]) -> Vec<u8> {
    let Some((old, _)) = hero(file) else { return file.to_vec() };
    let new = zlib(hero_now, 9);
    let mut d = [&file[..old.start], &new[..], &file[old.end..]].concat();
    put32(&mut d, old.start - PACKED_HEAD + 4, new.len() as u32);
    for row in (TABLE..TABLE_END).step_by(12) {
        let at = le32(file, row + 4);
        if at as usize >= old.end {
            put32(&mut d, row + 4, (at as usize - old.len() + new.len()) as u32);
        }
    }
    d
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() < TABLE_END || d.len() > 16 << 20 || !d.starts_with(b"AMH\x1b") {
        return None;
    }
    let (_, inner) = hero(d)?;
    let mut marks = inner.windows(4).enumerate().filter(|(_, w)| *w == MARK).map(|(i, _)| i);
    let at = marks.next().filter(|at| at + HERO_SIZE <= inner.len())?;
    let health = le32(&inner, at + 4);
    if marks.next().is_some() || health == 0 || le32(&inner, at + 8) != health || le32(&inner, at + 12) != health {
        return None;
    }
    let (_, card, _) = part(d, CARD)?;
    let level = le16(&inner, at + 0x6A);
    if le32_or_0(d, card) != u32::from(level) {
        return None;
    }
    let name: Vec<u16> = (0..16).map(|i| le16_or_0(d, card + 8 + i * 2)).take_while(|c| *c != 0).collect();
    let mut b = Builder::new(&inner);
    b.info(&["Name"], String::from_utf16_lossy(&name));
    b.info(&["Level"], level);
    b.info(&["Experience"], le32(&inner, at + 0x20));
    b.ranged(&["Health"], at + 4, Kind::U32, 1, 99_999)?;
    b.mirror(&["Health"], at + 8);
    b.mirror(&["Health"], at + 12);
    for (i, a) in ATTRIBUTES.iter().enumerate() {
        b.ranged(&["Attributes", a], at + 0x24 + i * 2, Kind::U16, 0, 9999)?;
    }
    for i in (0..8).filter(|i| inner[at + 0x38 + i] != 0) {
        b.ranged(&["Skills", &format!("Skill {}", i + 1)], at + 0x40 + i, Kind::U8, 1, 255)?;
    }
    b.inside(d, put);
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut inner = vec![0u8; 300];
        let at = 60;
        inner[at..at + 4].copy_from_slice(&MARK);
        for i in 1..4 {
            put32(&mut inner, at + i * 4, 1804);
        }
        put32(&mut inner, at + 0x20, 1_800_000);
        for i in 0..6 {
            inner[at + 0x24 + i * 2] = 80 + i as u8;
        }
        inner[at + 0x38..at + 0x3A].copy_from_slice(&[14, 2]);
        inner[at + 0x40..at + 0x42].copy_from_slice(&[17, 18]);
        inner[at + 0x6A] = 29;
        let packed = zlib(&inner, 9);
        let mut d = vec![0u8; 0x1C0];
        d[..4].copy_from_slice(b"AMH\x1b");
        let behind = d.len() + PACKED_HEAD + packed.len();
        for (i, v) in [HERO, 0x1C0, 300, 0, 0, 0, CARD, behind as u32, 40].into_iter().enumerate() {
            put32(&mut d, TABLE + i * 4, v);
        }
        d.extend(PACKED);
        d.extend((packed.len() as u32).to_le_bytes());
        d.extend([0; 24]);
        d.extend(packed);
        d.extend([29, 0, 0, 0, 9, 0, 0, 0]);
        d.extend("Hero".encode_utf16().flat_map(u16::to_le_bytes));
        d.extend([0; 24]);
        d
    }

    #[test]
    fn changes_the_hero_and_moves_the_rest() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Name"], &doc.view["Level"], &doc.view["Attributes"]["Charisma"]), (&json!("Hero"), &json!(29), &json!(85)));
        doc.set("/Attributes/Strength", json!(500)).unwrap();
        doc.set("/Health", json!(9000)).unwrap();
        doc.set("/Skills/Skill 2", json!(77)).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!((&back.view["Attributes"]["Strength"], &back.view["Health"], &back.view["Name"]), (&json!(500), &json!(9000), &json!("Hero")));
        assert_eq!(back.view["Skills"], json!({"Skill 1": 17, "Skill 2": 77}));
        assert_eq!(part(&out, CARD).unwrap().1 + 40, out.len());
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(parse(&save()[..0x200]).is_none());
        let mut d = save();
        d[0x100] = 0;
        assert!(parse(&d).is_none());
        // A hero in front of the table would push the table out of place.
        let mut d = save();
        let (_, at, _) = part(&d, HERO).unwrap();
        let hero = d[at..].iter().copied().take(200).collect::<Vec<_>>();
        d[4..4 + hero.len()].copy_from_slice(&hero);
        put32(&mut d, 0x100 + 4, 4);
        assert!(parse(&d).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
