//! Bomb Rush Cyberfunk progress (`GameProgress<n>.brp`): a byte, then a gzip
//! stream (both taken off before this reader), then a .NET BinaryWriter record.
//! The layout is the one in NotNite/brc-save-editor (MIT).

use super::bytes::ReadBytes;
use super::fields::{unique, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Bomb Rush Cyberfunk save";

/// Stage names as the save writes them, and what the game calls them.
const STAGES: [(&str, &str); 8] = [
    ("Prelude", "Police Station"),
    ("hideout", "Hideout"),
    ("downhill", "Versum Hill"),
    ("square", "Millennium Square"),
    ("tower", "Brink Terminal"),
    ("Mall", "Millennium Mall"),
    ("pyramid", "Pyramid Island"),
    ("osaka", "Mataan"),
];

/// The phone and movement abilities that start out locked, in file order.
const LOCKS: [&str; 9] = ["Character select", "Boost", "Boostpack", "Phone", "Spray can", "Fortune app", "Camera app", "Movestyle switching", "Taxi"];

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

    /// A list length; the save never holds more than a few thousand of anything.
    fn count(&mut self) -> Option<usize> {
        let n = self.u32()?;
        (n <= 100_000).then_some(n as usize)
    }

    /// One object of a stage (graffiti spot, encounter, person and so on).
    fn skip_progressable(&mut self) -> Option<()> {
        let kind = self.u32()?;
        self.skip(4)?; // record version
        self.text()?;
        match kind {
            1 => {
                self.skip(1)?;
                self.text()?;
                self.text()?;
                self.skip(9)
            }
            2 => self.skip(7),
            3 => self.skip(5),
            4..=6 => self.skip(2),
            7 => self.skip(1),
            _ => None,
        }
    }
}

struct Places {
    /// Offset of the first of the nine lock bytes.
    locks: usize,
    /// Stage name as written, and the offset of its reputation.
    stages: Vec<(String, usize)>,
    /// Character name and the offset of its unlocked byte.
    characters: Vec<(String, usize)>,
}

fn walk(d: &[u8]) -> Option<Places> {
    let mut c = Cursor { d, at: 0 };
    if !(0..=3).contains(&c.i32()?) {
        return None;
    }
    c.skip(4)?; // slot
    for _ in 0..4 {
        c.text()?; // last stage, stage, character, story objective
    }
    let locks = c.at;
    c.skip(9 + 1 + 8 + 4)?; // locks and the unused fortune feature
    for _ in 0..c.count()? {
        c.text()?;
        c.skip(4)?;
    }
    let mut stages = Vec::new();
    for _ in 0..c.count()? {
        let version = c.i32()?;
        if !(1..=3).contains(&version) {
            return None;
        }
        let stage = c.text()?;
        stages.push((stage, c.at));
        c.skip(4 + 1)?; // reputation, visited
        for _ in 0..c.count()? {
            c.skip_progressable()?;
        }
        c.skip(4 + 3 + 4 + 6 * 4)?;
    }
    for _ in 0..c.count()? {
        c.text()?;
        c.skip(2)?;
    }
    let mut characters = Vec::new();
    for _ in 0..c.count()? {
        c.skip(4)?;
        let name = c.text()?;
        characters.push((name, c.at));
        c.skip(1 + 3 * 4)?;
    }
    Some(Places { locks, stages, characters })
}

pub fn looks_like(d: &[u8]) -> bool {
    walk(d).is_some_and(|p| p.stages.iter().any(|(s, _)| s == "hideout") && p.stages.iter().any(|(s, _)| s == "square"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Bomb Rush Cyberfunk save").into());
    }
    let p = walk(d).ok_or(problem!(OtherFile, "not a Bomb Rush Cyberfunk save"))?;
    let mut b = Builder::new(d);
    let mut seen = Vec::new();
    for (stage, at) in &p.stages {
        let Some((_, shown)) = STAGES.iter().find(|(k, _)| k == stage) else { continue };
        let name = unique(&mut seen, shown);
        b.ranged(&["Reputation", &name, "Reputation"], *at, Kind::I32, 0, OPEN);
    }
    for (i, name) in LOCKS.iter().enumerate() {
        b.tick(&["Locks", name, "Locked"], p.locks + i, Kind::U8, 0);
    }
    let mut seen = Vec::new();
    for (name, at) in &p.characters {
        let name = unique(&mut seen, name);
        b.tick(&["Characters", &name, "Unlocked"], *at, Kind::U8, 0);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(d: &mut Vec<u8>, s: &str) {
        d.push(s.len() as u8);
        d.extend(s.bytes());
    }

    /// Two stages, one with a collectable, and one character.
    fn save() -> Vec<u8> {
        let mut d = Vec::new();
        d.extend(1u32.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        for s in ["NONE", "hideout", "metalHead", "HangOut"] {
            text(&mut d, s);
        }
        d.extend([0; 9 + 1 + 8 + 4 + 4]);
        d.extend(2u32.to_le_bytes());
        d.extend(2u32.to_le_bytes());
        text(&mut d, "square");
        d.extend([0; 4 + 1 + 4 + 4 + 3 + 4 + 24]);
        d.extend(3u32.to_le_bytes());
        text(&mut d, "hideout");
        d.extend(25u32.to_le_bytes());
        d.push(1);
        d.extend(1u32.to_le_bytes());
        d.extend(6u32.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        text(&mut d, "a");
        d.extend([1, 0]);
        d.extend([0; 4 + 3 + 4 + 24]);
        d.extend(0u32.to_le_bytes());
        d.extend(1u32.to_le_bytes());
        d.extend(1u32.to_le_bytes());
        text(&mut d, "frank");
        d.extend([0; 13]);
        d
    }

    #[test]
    fn values() {
        let d = save();
        assert!(looks_like(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Reputation/Hideout/Reputation", 90.into()).unwrap();
        doc.set("/Characters/frank/Unlocked", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        let p = walk(&out).unwrap();
        assert_eq!((out[p.stages[1].1], out[p.characters[0].1]), (90, 1));
        crate::edit_fuzz::edits_hold("BRC", &out, 64);
        assert!(!looks_like(&d[..40]));
    }
}
