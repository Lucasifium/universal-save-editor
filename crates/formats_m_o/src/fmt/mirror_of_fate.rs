//! Castlevania: Lords of Shadow - Mirror of Fate HD (`*.bmssv`): a count, then that many
//! sections. A section is a count and that many values, each a name, a letter for the type
//! (`b` one byte, `i` and `f` four, `s` text, `c` bytes with a length) and the value. The first
//! value is the section's own name, `ID`.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use std::collections::HashSet;

pub const KIND: &str = "Mirror of Fate save";

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn u32(&mut self) -> Option<usize> {
        let v = u32_at(self.d, self.at)?;
        self.at += 4;
        usize::try_from(v).ok()
    }

    fn text(&mut self) -> Option<&'a str> {
        let rest = self.d.get(self.at..)?;
        let end = memchr::memchr(0, rest)?;
        self.at += end + 1;
        std::str::from_utf8(&rest[..end]).ok()
    }

    fn skip(&mut self, n: usize) -> Option<usize> {
        let from = self.at;
        self.at = from.checked_add(n).filter(|end| *end <= self.d.len())?;
        Some(from)
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    // The first section always starts with its name.
    if d.len() > 4 << 20 || d.get(8..12)? != b"ID\0s" {
        return None;
    }
    let mut r = Reader { d, at: 0 };
    let mut b = Builder::new(d);
    let mut sections = HashSet::new();
    for _ in 0..r.u32()? {
        let values = r.u32()?;
        if r.text()? != "ID" || r.d.get(r.skip(1)?) != Some(&b's') {
            return None;
        }
        let id = r.text()?;
        // Two sections or values with one name would share a place in the list.
        if id.contains('/') || !sections.insert(id) {
            return None;
        }
        let mut names = HashSet::new();
        for _ in 1..values {
            let name = r.text()?;
            if name.is_empty() || name.contains('/') || !names.insert(name) {
                return None;
            }
            let path = [id, name];
            match d[r.skip(1)?] {
                b'b' => {
                    let at = r.skip(1)?;
                    if d[at] > 1 {
                        return None;
                    }
                    b.field(&path, at, Kind::B8)?;
                }
                b'i' => {
                    let at = r.skip(4)?;
                    b.field(&path, at, Kind::I32)?;
                }
                b'f' => {
                    let at = r.skip(4)?;
                    f32::from_bits(u32_at(d, at)?).is_finite().then_some(())?;
                    b.field(&path, at, Kind::F32)?;
                }
                b's' => b.info(&path, r.text()?),
                b'c' => {
                    let n = r.u32()?;
                    r.skip(n)?;
                }
                _ => return None,
            }
        }
    }
    (r.at == d.len() && !b.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = vec![2, 0, 0, 0, 5, 0, 0, 0];
        d.extend(b"ID\0sPLAYER_INVENTORY\0ITEM_PX\0f");
        d.extend(48_075f32.to_le_bytes());
        d.extend(b"Owned\0b\x01Kills\0i");
        d.extend(645i32.to_le_bytes());
        d.extend(b"Place\0shall / 2\0");
        d.extend([2, 0, 0, 0]);
        d.extend(b"ID\0sMINIMAP\0Cells\0c\x03\0\0\0\x01\0\x01");
        d
    }

    #[test]
    fn changes_numbers_and_ticks() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["PLAYER_INVENTORY"], json!({"ITEM_PX": 48_075.0, "Owned": true, "Kills": 645, "Place": "hall / 2"}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/PLAYER_INVENTORY/ITEM_PX", json!(99_999)).unwrap();
        doc.set("/PLAYER_INVENTORY/Owned", json!(false)).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.len(), d.len());
        assert_eq!(parse(&new).unwrap().view["PLAYER_INVENTORY"]["ITEM_PX"], json!(99_999.0));
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save();
        assert!(parse(&d[..d.len() - 1]).is_none());
        assert!(parse(&[&d[..], b"\0"].concat()).is_none());
        assert!(parse(&[&[9, 0, 0, 0], &d[4..]].concat()).is_none());
    }
}
