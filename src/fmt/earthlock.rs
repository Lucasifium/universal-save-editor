//! Earthlock saves (`Earthlock_Save_<time>.efom`): every byte XOR 0x81, then two objects with
//! `#MetaSeparator#` between them: what the menu shows, and the game.
//!
//! An object starts with 0 and a u32 1. Before a value there can be the name of an assembly (1,
//! its number, a text) or of a type (2, the assembly, its number, a text). A value is 3 and its
//! kind: nothing (1), a plain value (2, a .NET type code, the bytes), a text (3), one of an
//! enumeration (4, its type, the type code, the bytes), a list (5, its type or type code, its
//! number, 1, the count, the values), a structure (6) or an object (7: its type, its number, 0,
//! the count, then names and values).

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use std::collections::HashSet;

pub const KIND: &str = "Earthlock save";

const KEY: u8 = 0x81;
const START: &[u8] = &[0 ^ KEY, 1 ^ KEY, KEY, KEY, KEY, 1 ^ KEY, KEY, KEY, KEY, KEY];
const BETWEEN: &[u8] = b"#MetaSeparator#";
/// The part the menu shows is kept under its own name: it repeats some names of the game.
const MENU: &str = "Menu";
const MOST: i64 = 999_999_999;

/// How many bytes a value with this .NET type code takes.
fn size(code: u32) -> Option<usize> {
    Some(match code {
        3 | 5 | 6 => 1,
        4 | 7 | 8 => 2,
        9 | 10 | 13 => 4,
        11 | 12 | 14 | 16 => 8,
        15 => 16,
        _ => return None,
    })
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    b: Builder<'a>,
    seen: HashSet<Vec<String>>,
}

impl Reader<'_> {
    fn u8(&mut self) -> Option<u8> {
        let n = *self.d.get(self.at)?;
        self.at += 1;
        Some(n)
    }

    fn u32(&mut self) -> Option<u32> {
        let n = u32_at(self.d, self.at)?;
        self.at += 4;
        Some(n)
    }

    fn text(&mut self) -> Option<String> {
        let mut len = 0usize;
        for shift in (0..28).step_by(7) {
            let b = self.u8()?;
            len |= usize::from(b & 0x7F) << shift;
            if b < 0x80 {
                let s = self.d.get(self.at..self.at + len)?;
                self.at += len;
                return Some(String::from_utf8_lossy(s).into_owned());
            }
        }
        None
    }

    fn plain(&mut self, code: u32, path: &[&str]) -> Option<()> {
        if code == 18 {
            let s = self.text()?;
            self.b.info(path, s);
            return Some(());
        }
        let at = self.at;
        self.at += size(code)?;
        let raw = self.d.get(at..self.at)?;
        match code {
            3 if raw[0] < 2 => {
                self.b.field(path, at, Kind::B8);
            }
            9 => {
                let n = u32_at(raw, 0)? as i32;
                let (lo, hi) = if n < 0 { (i64::from(i32::MIN), i64::from(i32::MAX)) } else { (0, MOST) };
                self.b.ranged(path, at, Kind::I32, lo, hi);
            }
            13 => {
                self.b.field(path, at, Kind::F32);
            }
            _ => {}
        }
        Some(())
    }

    fn value(&mut self, path: &mut Vec<String>) -> Option<()> {
        // No name of the game is near this long, and nothing is nested this deep.
        if path.len() > 32 || path.iter().map(String::len).sum::<usize>() > 1024 {
            return None;
        }
        loop {
            match self.u8()? {
                1 => {
                    self.u32()?;
                    self.text()?;
                }
                2 => {
                    (self.u32()?, self.u32()?);
                    self.text()?;
                }
                3 => break,
                _ => return None,
            }
        }
        let kind = self.u8()?;
        if path.len() < 2 && path.first().is_none_or(|p| p == MENU) && kind != 7 {
            return None;
        }
        let shown = path.clone();
        let shown: Vec<&str> = shown.iter().map(String::as_str).collect();
        match kind {
            1 => {}
            2 => {
                let code = self.u32()?;
                self.plain(code, &shown)?;
            }
            3 => {
                let s = self.text()?;
                self.b.info(&shown, s);
            }
            4 => {
                self.u32()?;
                let code = self.u32()?;
                let at = self.at;
                self.at += size(code)?;
                if code == 9 {
                    let n = u32_at(self.d, at)? as i32;
                    self.b.info(&shown, n);
                }
            }
            5 => {
                let code = self.u32()?;
                self.u32()?;
                if self.u32()? != 1 {
                    return None;
                }
                for i in 0..self.u32()? {
                    path.push(i.to_string());
                    if code == 18 || size(code).is_some() {
                        let shown = path.clone();
                        self.plain(code, &shown.iter().map(String::as_str).collect::<Vec<_>>())?;
                    } else {
                        self.value(path)?;
                    }
                    path.pop();
                }
            }
            6 | 7 => {
                self.u32()?;
                if kind == 7 {
                    self.u32()?;
                }
                if self.u32()? != 0 {
                    return None;
                }
                for _ in 0..self.u32()? {
                    let name = self.text()?;
                    path.push(name);
                    if !self.seen.insert(path.clone()) {
                        return None;
                    }
                    self.value(path)?;
                    path.pop();
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn object(&mut self, mut path: Vec<String>) -> Option<()> {
        (self.u8()? == 0 && self.u32()? == 1).then_some(())?;
        self.value(&mut path)
    }
}

fn turn(d: &[u8]) -> Vec<u8> {
    d.iter().map(|b| b ^ KEY).collect()
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(START) || d.len() > 1 << 26 {
        return None;
    }
    let plain = turn(d);
    let mut r = Reader { d: &plain, at: 0, b: Builder::new(&plain), seen: HashSet::new() };
    r.object(vec![MENU.into()])?;
    if !plain.get(r.at..)?.starts_with(BETWEEN) {
        return None;
    }
    r.at += BETWEEN.len();
    r.object(vec![])?;
    if r.at != d.len() || r.b.is_empty() {
        return None;
    }
    let mut b = r.b;
    b.inside(d, |_, inner| turn(inner));
    Some(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> Vec<u8> {
        [&[s.len() as u8], s.as_bytes()].concat()
    }

    fn sample() -> Vec<u8> {
        let meta = [&[0, 1, 0, 0, 0, 1, 0, 0, 0, 0][..], &text("Game"), &[2, 0, 0, 0, 0, 64, 0, 0, 0], &text("Info"), &[3, 7, 64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0], &text("m_playTime"), &[3, 2, 13, 0, 0, 0, 0, 0, 0, 63]].concat();
        let money = [&text("m_money")[..], &[3, 2, 9, 0, 0, 0, 44, 1, 0, 0]].concat();
        let list = [&text("m_ids")[..], &[3, 5, 9, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 7, 0, 0, 0, 255, 255, 255, 255]].concat();
        let rest = [&text("m_on")[..], &[3, 2, 3, 0, 0, 0, 1], &text("m_none"), &[3, 1], &text("m_name"), &[3, 3], &text("Amon")].concat();
        let place = [&text("m_at")[..], &[3, 6, 65, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0], &text("x"), &[3, 2, 13, 0, 0, 0, 0, 0, 128, 63]].concat();
        let game = [&[0, 1, 0, 0, 0, 3, 7, 64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 0, 0, 0][..], &money, &list, &rest, &place].concat();
        turn(&[&meta[..], BETWEEN, &game].concat())
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["m_money"], json!(300));
        assert_eq!((&t.view["m_ids"]["1"], &t.view["m_at"]["x"], &t.view["m_name"]), (&json!(-1), &json!(1.0), &json!("Amon")));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/m_money", json!(5000)).unwrap();
        t.set("/m_on", json!(false)).unwrap();
        assert!(t.set("/m_money", json!(-1)).is_err());
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["m_money"], &back.view["m_on"], &back.view["Menu"]["m_playTime"]), (&json!(5000), &json!(false), &json!(0.5)));
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for i in 0..d.len() {
            assert!(parse(&d[..i]).is_none(), "cut at {i}");
            for x in [1, 4, 0x55, 0xFF] {
                let mut bad = d.clone();
                bad[i] ^= x;
                let _ = parse(&bad);
            }
        }
    }
}
