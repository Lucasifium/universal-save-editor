//! Hard Reset (and Redux) saves: the `bin` part of the zip. `BIN`, 0xBAADF00D, then one value.
//! A value is a 16-bit type and its data: nothing (0), a 32-bit whole number (1), a 32-bit float
//! (2), a byte for true or false (3), a text behind its length (4), a count of names and values
//! (5), a count of values (6), or an object (15), which is its class name, then names and values
//! up to an empty name.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "Hard Reset save";

const MAGIC: &[u8] = b"BIN\x0D\xF0\xAD\xBA";
const MOST: i64 = 999_999_999;

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    b: Builder<'a>,
}

impl Reader<'_> {
    fn u32(&mut self) -> Option<u32> {
        let n = u32_at(self.d, self.at)?;
        self.at += 4;
        Some(n)
    }

    fn kind(&mut self) -> Option<u8> {
        let [k, 0] = *self.d.get(self.at..self.at + 2)? else { return None };
        self.at += 2;
        Some(k)
    }

    fn text(&mut self) -> Option<String> {
        let len = self.u32()? as usize;
        let s = self.d.get(self.at..self.at.checked_add(len)?)?;
        self.at += len;
        Some(String::from_utf8_lossy(s).into_owned())
    }

    /// The name in front of a value, or `None` for the empty one behind an object's last.
    fn name(&mut self) -> Option<Option<String>> {
        Some(match self.kind()? {
            0 => None,
            1 => Some((self.u32()? as i32).to_string()),
            4 => Some(self.text()?),
            _ => return None,
        })
    }

    fn value(&mut self, path: &mut Vec<String>) -> Option<()> {
        let kind = self.kind()?;
        if path.len() > 64 || path.iter().map(String::len).sum::<usize>() > 1024 || (path.is_empty() && !matches!(kind, 5 | 6 | 15)) {
            return None;
        }
        let (at, names) = (self.at, path.clone());
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut under = |me: &mut Self, name: String| {
            path.push(name);
            let r = me.value(path);
            path.pop();
            r
        };
        match kind {
            0 => {}
            1 => {
                let n = self.u32()? as i32;
                let (lo, hi) = if n < 0 { (i64::from(i32::MIN), i64::from(i32::MAX)) } else { (0, MOST) };
                self.b.ranged(&names, at, Kind::I32, lo, hi);
            }
            2 => {
                self.u32()?;
                self.b.field(&names, at, Kind::F32);
            }
            3 => {
                if *self.d.get(at)? > 1 {
                    return None;
                }
                self.at += 1;
                self.b.field(&names, at, Kind::B8);
            }
            4 => {
                let s = self.text()?;
                self.b.info(&names, s);
            }
            5 => {
                for _ in 0..self.u32()? {
                    let name = self.name()??;
                    under(self, name)?;
                }
            }
            6 => {
                for i in 0..self.u32()? {
                    under(self, i.to_string())?;
                }
            }
            15 => {
                self.name()??;
                while let Some(name) = self.name()? {
                    under(self, name)?;
                }
            }
            _ => return None,
        }
        Some(())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(MAGIC) || d.len() > 1 << 26 {
        return None;
    }
    let mut r = Reader { d, at: MAGIC.len(), b: Builder::new(d) };
    r.value(&mut vec![])?;
    if r.at != d.len() || r.b.is_empty() {
        return None;
    }
    Some(r.b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> Vec<u8> {
        [&[4, 0], &(s.len() as u32).to_le_bytes()[..], s.as_bytes()].concat()
    }

    fn sample() -> Vec<u8> {
        let vector = [&[15, 0][..], &text("Vector"), &text("X"), &[2, 0, 0, 0, 0x80, 0x3F], &[0, 0]].concat();
        let list = [&[6, 0, 2, 0, 0, 0][..], &[1, 0, 3, 0, 0, 0], &[1, 0, 2, 0, 0, 0]].concat();
        let stats = [&[5, 0, 2, 0, 0, 0][..], &text("SkillPoints"), &[1, 0, 7, 0, 0, 0], &text("XP"), &[2, 0, 0, 0, 0xC0, 0x3F]].concat();
        [MAGIC, &[5, 0, 5, 0, 0, 0], &text("Stats"), &stats, &text("At"), &vector, &text("Guns"), &list, &text("Active"), &[3, 0, 1], &text("None"), &[0, 0]].concat()
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Stats"], json!({"SkillPoints": 7, "XP": 1.5}));
        assert_eq!(t.view["At"]["X"], json!(1.0));
        t.set("/Stats/SkillPoints", json!(40)).unwrap();
        t.set("/Stats/XP", json!(2.5)).unwrap();
        t.set("/Active", json!(false)).unwrap();
        assert!(t.set("/Stats/SkillPoints", json!(-1)).is_err());
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["Stats"], json!({"SkillPoints": 40, "XP": 2.5}));
        assert_eq!(back.view["Active"], json!(false));
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for i in 0..d.len() {
            assert!(parse(&d[..i]).is_none());
            for x in [1, 4, 0x55, 0xFF] {
                let mut bad = d.clone();
                bad[i] ^= x;
                let _ = parse(&bad);
            }
        }
    }
}
