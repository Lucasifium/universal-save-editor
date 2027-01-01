//! Gears of War: E-Day saves. The file starts like any Unreal save (GVAS header, then the save
//! class, here one from `/Script/TCSavepoint`), but what follows is the game's own record of
//! objects. Each object has a name, a class path and a size, then a body: the owner's name, a
//! flag byte, a zero and a count of properties.
//!
//! A property is its name, its type, a length, the C++ type (or struct path) and a flag byte.
//! Flag 1: a size, the value, then four zero bytes. Flag 3 (array, set, map) and flag 4 (struct
//! with properties): a zero and a count, then that many properties (a map counts keys and values
//! separately). Every property is followed by its owner's name, `None` and eight zero bytes.
//! The length field is not kept exact by the game itself, so it is skipped. No checksum.
//!
//! Numbers and true/false values are edited in place; text, names and enums are shown only,
//! since changing their length would mean rewriting the sizes around them.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Gears of War: E-Day save";
const CLASS: &[u8] = b"/Script/TCSavepoint.TC";
const MOST: usize = 1 << 27;
const DEEPEST: usize = 48;
/// The most letters a value's path may hold, so a damaged file can't make every value carry a huge name.
const LONGEST: usize = 1024;

struct Reader<'a, 'b> {
    d: &'a [u8],
    b: &'b mut Builder<'a>,
}

fn u32_at(d: &[u8], at: usize) -> Result<u32, String> {
    super::bytes::u32_at(d, at).ok_or_else(|| problem!(CutOff).to_string())
}

/// A length-prefixed text with its closing zero; returns it and the offset after it.
fn text(d: &[u8], at: usize) -> Result<(&str, usize), String> {
    let n = u32_at(d, at)? as usize;
    let end = at.checked_add(4 + n).ok_or(problem!(CutOff))?;
    match d.get(at + 4..end) {
        Some([s @ .., 0]) if n > 0 && n < 4096 => std::str::from_utf8(s).map(|s| (s, end)).map_err(|_| problem!(Damaged, "unreadable name").to_string()),
        _ => Err(format!("no name at {at:#x}")),
    }
}

/// The class name after the GVAS header: where it ends, if this is one of the game's saves.
fn class_end(d: &[u8]) -> Option<usize> {
    if !d.starts_with(b"GVAS") || d.len() > MOST {
        return None;
    }
    let at = memchr::memmem::find(&d[..d.len().min(1 << 14)], CLASS)?;
    let (name, end) = text(d, at.checked_sub(4)?).ok()?;
    name.ends_with("SaveGame").then_some(end)
}

pub fn looks(d: &[u8]) -> bool {
    class_end(d).and_then(|p| text(d, p + 1).ok()).is_some_and(|(s, _)| s == "None")
}

impl<'a, 'b> Reader<'a, 'b> {
    /// The owner's name, `None` and eight bytes that follow every property.
    fn after(&self, at: usize) -> Result<usize, String> {
        let (_, p) = text(self.d, at)?;
        let (none, p) = text(self.d, p)?;
        if none != "None" || p + 8 > self.d.len() {
            return Err(problem!(Layout, fmt "unexpected data at {at:#x}"));
        }
        Ok(p + 8)
    }

    fn children(&mut self, mut at: usize, n: usize, path: &mut Vec<String>, depth: usize) -> Result<usize, String> {
        for _ in 0..n {
            at = self.property(at, path, depth, true)?;
            at = self.after(at)?;
        }
        Ok(at)
    }

    /// One property; `named` is false for array and map entries, whose place in the path is
    /// their index or key.
    fn property(&mut self, at: usize, path: &mut Vec<String>, depth: usize, named: bool) -> Result<usize, String> {
        if depth > DEEPEST {
            return Err(problem!(Layout, "the save nests too deep").into());
        }
        let d = self.d;
        let (name, p) = text(d, at)?;
        let (ty, p) = text(d, p)?;
        let (_, p) = text(d, p + 4)?;
        let flag = *d.get(p).ok_or(problem!(CutOff))?;
        let p = p + 1;
        if named {
            if path.iter().map(String::len).sum::<usize>() + name.len() > LONGEST {
                return Err(problem!(Layout, "the save nests too deep").into());
            }
            path.push(name.to_string());
        }
        let end = match flag {
            1 => {
                let size = u32_at(d, p)? as usize;
                let v = p + 4;
                let end = v.checked_add(size).filter(|&e| e < d.len().saturating_sub(3)).ok_or(problem!(CutOff))?;
                if u32_at(d, end)? != 0 {
                    return Err(problem!(Layout, fmt "unexpected data at {end:#x}"));
                }
                self.leaf(path, ty, v, size);
                end + 4
            }
            3 | 4 => {
                let n = u32_at(d, p + 4)? as usize;
                if u32_at(d, p)? != 0 || n > d.len() / 8 {
                    return Err(problem!(Layout, fmt "unexpected data at {p:#x}"));
                }
                let mut q = p + 8;
                if flag == 4 {
                    q = self.children(q, n, path, depth + 1)?;
                } else if ty == "MapProperty" {
                    if n % 2 != 0 {
                        return Err(format!("odd map at {p:#x}"));
                    }
                    for i in 0..n / 2 {
                        let key = self.key(q).unwrap_or_else(|| i.to_string());
                        path.push(key);
                        let mut scratch = vec![];
                        q = self.property(q, &mut scratch, depth + 1, false)?;
                        q = self.after(q)?;
                        q = self.property(q, path, depth + 1, false)?;
                        q = self.after(q)?;
                        path.pop();
                    }
                } else {
                    for i in 0..n {
                        path.push(i.to_string());
                        q = self.property(q, path, depth + 1, false)?;
                        q = self.after(q)?;
                        path.pop();
                    }
                }
                q
            }
            _ => return Err(problem!(Layout, fmt "unknown property kind {flag} at {p:#x}")),
        };
        if named {
            path.pop();
        }
        Ok(end)
    }

    /// The text of a map key held as a name or string, to use in the path.
    fn key(&self, at: usize) -> Option<String> {
        let d = self.d;
        let (_, p) = text(d, at).ok()?;
        let (ty, p) = text(d, p).ok()?;
        let (_, p) = text(d, p + 4).ok()?;
        if !matches!(ty, "NameProperty" | "StrProperty") || d.get(p) != Some(&1) {
            return None;
        }
        text(d, p + 5).ok().filter(|(s, _)| !s.is_empty() && s.len() <= 64 && !s.contains('/')).map(|(s, _)| s.to_string())
    }

    fn leaf(&mut self, path: &[String], ty: &str, at: usize, size: usize) {
        if path.is_empty() {
            return;
        }
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        match (ty, size) {
            ("BoolProperty", 1) => {
                self.b.field(&path, at, Kind::B8);
            }
            ("IntProperty", 4) => {
                self.b.field(&path, at, Kind::I32);
            }
            ("FloatProperty", 4) => {
                self.b.field(&path, at, Kind::F32);
            }
            ("NameProperty" | "StrProperty" | "EnumProperty", _) if size >= 4 => {
                if let Ok((s, _)) = text(self.d, at) {
                    let s = s.rsplit("::").next().unwrap_or(s);
                    self.b.info(&path, s);
                } else if size == 4 {
                    self.b.info(&path, "");
                }
            }
            _ => {}
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let start = class_end(d).ok_or(problem!(OtherFile, "not a Gears of War: E-Day save"))?;
    let (none, mut p) = text(d, start + 1)?;
    if none != "None" {
        return Err(problem!(OtherFile, "not a Gears of War: E-Day save").into());
    }
    for _ in 0..4 {
        if u32_at(d, p)? != 0 {
            break;
        }
        p += 4;
    }
    let mut b = Builder::new(d);
    let mut r = Reader { d, b: &mut b };
    let mut objects = 0;
    let mut seen = vec![];
    while p < d.len() {
        let (name, q) = text(d, p)?;
        if name == "None" {
            let (_, q) = text(d, q)?;
            p = q + 8;
            continue;
        }
        let (_, q) = text(d, q)?;
        let (_, q) = text(d, q + 4)?;
        let flag = *d.get(q).ok_or(problem!(CutOff))?;
        let n = u32_at(d, q + 5)? as usize;
        if flag != 3 || u32_at(d, q + 1)? != 0 || n > d.len() / 8 {
            return Err(problem!(Layout, fmt "unexpected data at {q:#x}"));
        }
        // Objects are named like "TCSaveHeaderBase_2147402818"; the number changes every save.
        let short = name.rsplit_once('_').filter(|(_, n)| n.bytes().all(|c| c.is_ascii_digit())).map_or(name, |(s, _)| s);
        let mut path = vec![super::fields::unique(&mut seen, short)];
        p = r.children(q + 9, n, &mut path, 0)?;
        objects += 1;
    }
    if p != d.len() || objects == 0 {
        return Err("the save doesn't end where expected".into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), &[0]].concat()
    }

    fn after(owner: &str) -> Vec<u8> {
        [s(owner), s("None"), vec![0; 8]].concat()
    }

    fn scalar(name: &str, ty: &str, cpp: &str, value: &[u8]) -> Vec<u8> {
        [s(name), s(ty), vec![0x40, 0, 0, 0], s(cpp), vec![1], (value.len() as u32).to_le_bytes().to_vec(), value.to_vec(), vec![0; 4]].concat()
    }

    fn chapter(key: &str, unlocked: u8, best: &str) -> Vec<u8> {
        let fields = [
            scalar("bUnlocked", "BoolProperty", "bool", &[unlocked]),
            after("Details"),
            scalar("HighestDifficultyCompleted", "EnumProperty", "ELevel", &s(&format!("ELevel::{best}"))),
            after("Details"),
        ]
        .concat();
        [
            scalar("Chapters_Key", "NameProperty", "FName", &s(key)),
            after("Chapters"),
            s("Chapters"),
            s("StructProperty"),
            vec![0x40, 0, 0, 0],
            s("ScriptStruct /Script/Game.Details"),
            vec![4, 0, 0, 0, 0, 2, 0, 0, 0],
            fields,
            after("Chapters"),
        ]
        .concat()
    }

    fn sample(unlocked: u8, count: i32) -> Vec<u8> {
        let mut d = b"GVAS".to_vec();
        d.extend([3, 0, 0, 0, 0x0A, 2, 0, 0]);
        d.extend(s("/Script/TCSavepoint.TCAuxiliarySaveGame"));
        d.push(0);
        d.extend(s("None"));
        d.extend([0; 4]);
        d.extend(s("Progress_2147402818"));
        d.extend(s("/Script/Game.Progress"));
        d.extend([0x99, 0, 0, 0]);
        d.extend(s("Progress"));
        d.extend([3, 0, 0, 0, 0, 2, 0, 0, 0]);
        d.extend(scalar("Count", "IntProperty", "int32", &count.to_le_bytes()));
        d.extend(after("Progress"));
        d.extend([s("Chapters"), s("MapProperty"), vec![0x40, 0, 0, 0], s("TMap"), vec![3, 0, 0, 0, 0, 4, 0, 0, 0]].concat());
        d.extend(chapter("A1C0110", unlocked, "Insane"));
        d.extend(chapter("A1C0120", 0, "Unknown"));
        d.extend(after("Progress"));
        d.extend([s("None"), s("None"), vec![0; 8]].concat());
        d
    }

    #[test]
    fn values_are_read_and_written_in_place() {
        let d = sample(0, 7);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Progress"]["Count"], 7);
        assert_eq!(t.view["Progress"]["Chapters"]["A1C0110"]["bUnlocked"], false);
        assert_eq!(t.view["Progress"]["Chapters"]["A1C0110"]["HighestDifficultyCompleted"], "Insane");
        assert_eq!(t.view["Progress"]["Chapters"]["A1C0120"]["HighestDifficultyCompleted"], "Unknown");
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Progress/Chapters/A1C0110/bUnlocked", true.into()).unwrap();
        t.set("/Progress/Count", 9.into()).unwrap();
        assert_eq!(t.to_bytes().unwrap(), sample(1, 9));
        // Enums are shown only: setting one leaves the file as it was.
        let _ = t.set("/Progress/Chapters/A1C0110/HighestDifficultyCompleted", "Normal".into());
        assert_eq!(t.to_bytes().unwrap(), sample(1, 9));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("GearsGlobalCampaign.sav", &sample(1, 7), 30);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = sample(1, 7);
        assert!(parse(&d[..d.len() - 3]).is_err());
        let mut extra = d.clone();
        extra.extend([1, 2, 3]);
        assert!(parse(&extra).is_err());
        let at = memchr::memmem::find(&d, b"bUnlocked").unwrap();
        let mut bad = d.clone();
        bad[at - 4] = 0x7F;
        assert!(parse(&bad).is_err());
        let mut plain = d.clone();
        plain[memchr::memmem::find(&d, b"TCSavepoint").unwrap()] = b'X';
        assert!(!looks(&plain));
    }
}
