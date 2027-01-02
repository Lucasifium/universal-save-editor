//! Secrets of Grindea character saves (`*.cha`): a flat little-endian record
//! of .NET values. Only save version 136 is read. The layout is the one in
//! tolik518/SoG-Savegame-Editor (MIT).

use super::bytes::ReadBytes;
use super::fields::{unique, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Secrets of Grindea save";
const VERSION: u32 = 136;

struct Cursor<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> ReadBytes<'a> for Cursor<'a> {
    fn place(&mut self) -> (&'a [u8], &mut usize) {
        (self.d, &mut self.at)
    }
}

impl Cursor<'_> {
    /// A count followed by that many records of `size` bytes each.
    fn skip_list(&mut self, count: usize, size: usize) -> Option<()> {
        self.skip(count.checked_mul(size)?)
    }

    /// A .NET string: 7-bit encoded length, then UTF-8.
    fn text(&mut self) -> Option<String> {
        let mut n = 0usize;
        for shift in [0, 7, 14] {
            let b = self.u8()?;
            n |= usize::from(b & 0x7f) << shift;
            if b < 128 {
                return String::from_utf8(self.take(n)?.to_vec()).ok();
            }
        }
        None
    }
}

/// Where the editable values are.
struct Places {
    name: String,
    /// Offset of each inventory entry (id, count, position).
    items: Vec<usize>,
    level: usize,
    talent: usize,
    money: usize,
}

fn walk(d: &[u8]) -> Option<Places> {
    let mut c = Cursor { d, at: 0 };
    if c.u32()? != VERSION {
        return None;
    }
    c.skip(8)?; // hat, face gear
    if c.u8()? != b'B' {
        return None;
    }
    c.skip(11 * 4 + 2 + 3 * 4)?;
    for _ in 0..10 {
        match c.u8()? {
            1 => c.skip(4)?,
            2 => c.skip(2)?,
            _ => {}
        }
    }
    c.skip(6)?; // colours and sex
    let name = c.text()?;
    let count = c.u32()? as usize;
    // Far more than a bag holds; a larger number is not a save.
    if count > 10_000 {
        return None;
    }
    let first = c.at;
    c.skip_list(count, 12)?;
    let items = (0..count).map(|i| first + i * 12).collect();
    c.skip(4)?;
    let merchant = c.u32()? as usize;
    c.skip_list(merchant, 8)?;
    c.skip(1)?; // new game plus
    for _ in 0..2 {
        let pins = usize::from(c.u8()?);
        c.skip_list(pins, 2)?;
    }
    for _ in 0..2 {
        let pins = usize::from(c.u16()?);
        c.skip_list(pins, 2)?;
    }
    let cards = c.u32()? as usize;
    c.skip_list(cards, 6)?;
    for _ in 0..2 {
        let maps = c.u32()? as usize;
        c.skip_list(maps, 2)?;
    }
    for _ in 0..2 {
        let skills = c.u32()? as usize;
        c.skip_list(skills, 3)?;
    }
    let level = c.at;
    if c.i16()? < 0 {
        return None;
    }
    c.skip(3 * 4)?; // experience
    let talent = c.at;
    c.skip(3 * 2)?;
    let money = c.at;
    if c.i32()? < 0 {
        return None;
    }
    Some(Places { name, items, level, talent, money })
}

pub fn looks_like(d: &[u8]) -> bool {
    walk(d).is_some_and(|p| !p.name.is_empty() && !p.name.chars().any(char::is_control))
}

fn item_name(id: u32) -> Option<&'static str> {
    include_str!("grindea_items.txt").lines().find_map(|l| {
        let (n, name) = l.split_once(' ')?;
        (n.parse() == Ok(id)).then_some(name)
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Secrets of Grindea save").into());
    }
    let p = walk(d).ok_or(problem!(OtherFile, "not a Secrets of Grindea save"))?;
    let mut b = Builder::new(d);
    b.info(&["General", "Name"], p.name.clone());
    b.ranged(&["General", "Money"], p.money, Kind::I32, 0, OPEN);
    b.ranged(&["General", "Level"], p.level, Kind::I16, 1, OPEN);
    for (i, label) in ["Talent points", "Silver skill points", "Gold skill points"].iter().enumerate() {
        b.open(&["General", label], p.talent + 2 * i, Kind::I16);
    }
    let mut seen = Vec::new();
    for at in p.items {
        let id = super::bytes::le32(d, at);
        let name = item_name(id).map_or_else(|| format!("Item {id}"), str::to_string);
        let name = unique(&mut seen, &name);
        b.open(&["Items", &name, "Count"], at + 4, Kind::I32);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A character with two inventory entries and otherwise empty lists.
    fn save() -> Vec<u8> {
        let mut d = VERSION.to_le_bytes().to_vec();
        d.extend([0; 8]);
        d.push(b'B');
        d.extend([0; 11 * 4 + 2 + 3 * 4 + 10 + 6]);
        d.extend(b"\x06Player");
        d.extend(2u32.to_le_bytes());
        for (id, count) in [(0u32, 3u32), (1, 7)] {
            d.extend(id.to_le_bytes());
            d.extend(count.to_le_bytes());
            d.extend([0; 4]);
        }
        d.extend([0; 4 + 4 + 1 + 1 + 1 + 2 + 2 + 4 + 4 + 4 + 4 + 4]);
        d.extend(12i16.to_le_bytes());
        d.extend([0; 12 + 6]);
        d.extend(500i32.to_le_bytes());
        d.extend([0; 8]);
        d
    }

    #[test]
    fn values() {
        let d = save();
        assert!(looks_like(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/General/Money", 9000.into()).unwrap();
        doc.set("/Items/Carrot/Count", 12.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(walk(&out).map(|p| super::super::bytes::le32(&out, p.money)), Some(9000));
        crate::edit_fuzz::edits_hold("SOG", &out, 64);
        assert!(!looks_like(&d[..40]));
    }
}
