//! Two Worlds II (`<number>.TwoWorldsIISave`): the picture and names Windows shows for a game
//! ("RGMH"), then "2V" with the texts of the load menu, the list of scripts, the length of the rest
//! and the world as zlib data. The hero's numbers follow the name of the store in the hero's bag.

use super::super::bytes::{le16_or_0, le32_or_0, put32};
use super::super::fields::{Builder, Checksum, Kind};
use super::super::zlib::{unzlib_up_to, zlib};
use super::ODD;
use crate::tree::TreeDoc;

const KIND: &str = "Two Worlds II save";
const HEAD: usize = 0x2028;
const MARK: &[u8] = b"2V\x01\x01";
/// The load menu's texts and the names of the scripts take less than this.
const LISTS: usize = 0x4000;
const HERO: &[u8] = b"CHero_Store_2\0\0\0\0\0\0";
/// No save unpacks to more than this.
const BIGGEST: usize = 1 << 27;

const LEVEL: usize = 0;
const EXPERIENCE: usize = 2;
const ATTRIBUTE_POINTS: usize = 0x10;
const SKILL_POINTS: usize = 0x12;
const AURA: usize = 0x22;

/// Where the zlib data starts, right after its length.
fn body(d: &[u8]) -> Option<usize> {
    if !d.starts_with(b"RGMH") || le32_or_0(d, 8) as usize != HEAD {
        return None;
    }
    let start = (HEAD + 4).checked_add(le32_or_0(d, 0x14) as usize)?;
    if d.get(start..start.checked_add(4)?)? != MARK {
        return None;
    }
    (start + 8..(start + LISTS).min(d.len())).find(|&at| d[at..].starts_with(&[0x78, 0x9C]) && le32_or_0(d, at - 4) as usize == d.len() - at)
}

fn hero(plain: &[u8]) -> Option<usize> {
    let at = memchr::memmem::find(plain, HERO)? + HERO.len();
    (at + AURA + 4 <= plain.len()).then_some(at)
}

fn pack(outer: &[u8], plain: &[u8]) -> Vec<u8> {
    let Some(at) = body(outer) else { return outer.to_vec() };
    let packed = zlib(plain, 6);
    let mut out = outer[..at].to_vec();
    put32(&mut out, at - 4, packed.len() as u32);
    out.extend(packed);
    out
}

pub fn looks(d: &[u8]) -> bool {
    body(d).is_some()
}

pub fn parse(outer: &[u8]) -> Result<TreeDoc, String> {
    let d = unzlib_up_to(&outer[body(outer).ok_or(ODD)?..], BIGGEST).ok_or(ODD)?;
    let at = hero(&d).ok_or(ODD)?;
    let mut b = Builder::new(&d);
    b.ranged(&["Hero", "Level"], at + LEVEL, Kind::U16, 1, i64::from(le16_or_0(&d, at + LEVEL)).max(32_767));
    b.info(&["Hero", "Experience"], le32_or_0(&d, at + EXPERIENCE));
    b.ranged(&["Hero", "Attribute points"], at + ATTRIBUTE_POINTS, Kind::U16, 0, 32_767);
    b.ranged(&["Hero", "Skill points"], at + SKILL_POINTS, Kind::U16, 0, 32_767);
    b.ranged(&["Hero", "Aura"], at + AURA, Kind::U32, 0, i32::MAX.into());
    b.inside(outer, pack);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hero_is_found_and_saved_again() {
        let mut plain = [&[7; 90][..], HERO, &[0; 0x40]].concat();
        put32(&mut plain, 90 + HERO.len() + AURA, 1234);
        let packed = zlib(&plain, 6);
        let mut d = vec![0; HEAD + 4];
        d[..4].copy_from_slice(b"RGMH");
        put32(&mut d, 8, HEAD as u32);
        d.extend(MARK);
        d.extend([0; 20]);
        d.extend((packed.len() as u32).to_le_bytes());
        d.extend(packed);
        assert!(looks(&d) && !looks(&d[..d.len() - 1]));
        let doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Hero/Aura").and_then(|v| v.as_i64()), Some(1234));
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold(KIND, &d, 30);
    }
}
