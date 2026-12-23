//! Encased, `Quicksave_1.sav`: two sizes and two MessagePack parts, the head for the list of
//! saves (with its picture) and the game. The game starts with a table of records: a class, a
//! GUID and what changed, if anything. The player's character is the one named `Avatar`, a row
//! of components; what they carry is the component 36. An item is its template's name, a class
//! and more components, of which 8 is the size of a stack: the most it holds, and how many.

use super::fields::{Builder, Checksum};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Encased save";

const HEAD: usize = 8;
const INVENTORY: i64 = 36;
const STACK: i64 = 8;
const CHARACTER: i64 = 110;
const TEMPLATE: &str = "TML_";
const DEEP: usize = 100;

enum V<'a> {
    Whole(Range<usize>, i64),
    Text(&'a str),
    List(Vec<V<'a>>),
    Other,
}

impl<'a> V<'a> {
    fn list(&self) -> &[V<'a>] {
        match self {
            V::List(all) => all,
            _ => &[],
        }
    }

    fn whole(&self) -> Option<i64> {
        match self {
            V::Whole(_, n) => Some(*n),
            _ => None,
        }
    }

    fn text(&self) -> Option<&'a str> {
        match self {
            V::Text(t) => Some(t),
            _ => None,
        }
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let part = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(part)
    }

    /// A number of one to eight bytes, high byte first.
    fn number(&mut self, n: usize) -> Option<u64> {
        Some(self.take(n)?.iter().fold(0, |all, b| all << 8 | u64::from(*b)))
    }

    fn list(&mut self, n: usize, deep: usize) -> Option<V<'a>> {
        // Each value takes a byte at least.
        if n > self.d.len() - self.at {
            return None;
        }
        Some(V::List((0..n).map(|_| self.value(deep)).collect::<Option<_>>()?))
    }

    fn text(&mut self, n: usize) -> Option<V<'a>> {
        Some(std::str::from_utf8(self.take(n)?).map_or(V::Other, V::Text))
    }

    fn skip(&mut self, n: usize) -> Option<V<'a>> {
        self.take(n).map(|_| V::Other)
    }

    /// The next value; the pairs of a map follow each other in a list.
    fn value(&mut self, deep: usize) -> Option<V<'a>> {
        let deep = deep.checked_sub(1)?;
        let from = self.at;
        let code = self.take(1)?[0];
        let low = usize::from(code & 15);
        Some(match code {
            0..=0x7F => V::Whole(from..self.at, code.into()),
            0x80..=0x8F => self.list(low * 2, deep)?,
            0x90..=0x9F => self.list(low, deep)?,
            0xA0..=0xBF => self.text(usize::from(code & 31))?,
            0xC4..=0xC6 => {
                let n = self.number(1 << (code - 0xC4))? as usize;
                self.skip(n)?
            }
            0xC7..=0xC9 => {
                let n = self.number(1 << (code - 0xC7))? as usize;
                self.skip(n.checked_add(1)?)?
            }
            0xCA => self.skip(4)?,
            0xCB => self.skip(8)?,
            0xCC..=0xCF => {
                let n = self.number(1 << (code - 0xCC))?;
                i64::try_from(n).map_or(V::Other, |n| V::Whole(from..self.at, n))
            }
            0xD0..=0xD3 => {
                let size = 1 << (code - 0xD0);
                let empty = 64 - 8 * size as u32;
                let n = (self.number(size)? << empty) as i64 >> empty;
                V::Whole(from..self.at, n)
            }
            0xD4..=0xD8 => self.skip((1 << (code - 0xD4)) + 1)?,
            0xD9..=0xDB => {
                let n = self.number(1 << (code - 0xD9))? as usize;
                self.text(n)?
            }
            0xDC..=0xDD => {
                let n = self.number(2 << (code - 0xDC))? as usize;
                self.list(n, deep)?
            }
            0xDE..=0xDF => {
                let n = self.number(2 << (code - 0xDE))? as usize;
                self.list(n.checked_mul(2)?, deep)?
            }
            0xE0..=0xFF => V::Whole(from..self.at, (code as i8).into()),
            _ => V::Other,
        })
    }
}

/// Where the game's part starts.
fn body(d: &[u8]) -> Option<usize> {
    let (head, body) = (u32_at(d, 0)? as usize, u32_at(d, 4)? as usize);
    (HEAD.checked_add(head)?.checked_add(body)? == d.len()).then_some(HEAD + head)
}

pub fn looks(d: &[u8]) -> bool {
    // The size of the picture takes one, two or four bytes.
    let size = match d.get(HEAD..HEAD + 3) {
        Some([0x91, 0x9D, mark @ 0xC4..=0xC6]) => 1 << (mark - 0xC4),
        _ => return false,
    };
    d.get(HEAD + 3 + size..).is_some_and(|d| d.starts_with(b"\x89PNG")) && body(d).is_some()
}

/// Writes a number in the shortest form.
fn whole(n: u32) -> Vec<u8> {
    match n {
        0..=0x7F => vec![n as u8],
        0x80..=0xFF => vec![0xCC, n as u8],
        0x100..=0xFFFF => [&[0xCD][..], &(n as u16).to_be_bytes()].concat(),
        _ => [&[0xCE][..], &n.to_be_bytes()].concat(),
    }
}

/// The new amounts go in the place of the old, and the size of the part follows.
fn put(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let bad = "That amount could not be written";
    let mut all = vec![];
    for (place, n) in changes {
        let (from, end) = place.split_once(' ').ok_or(bad)?;
        let place = from.parse::<usize>().map_err(|_| bad)?..end.parse::<usize>().map_err(|_| bad)?;
        all.push((place, n.parse::<u32>().map_err(|_| bad)?));
    }
    // From the back, so that the places in front stay right.
    all.sort_by_key(|(place, _)| std::cmp::Reverse(place.start));
    let before = d.len();
    for (place, n) in all {
        d.splice(place, whole(n));
    }
    let size = u32_at(d, 4).ok_or(bad)? as usize + d.len() - before;
    d[4..8].copy_from_slice(&(size as u32).to_le_bytes());
    Ok(())
}

/// The value of a component in a list of a mark, a class and the component.
fn component<'v, 'a>(all: &'v [V<'a>], class: i64) -> Option<&'v V<'a>> {
    all.windows(2).skip(1).step_by(3).find(|w| w[0].whole() == Some(class)).map(|w| &w[1])
}

/// The items in `v`, wherever they lie in it.
fn items<'v, 'a>(v: &'v V<'a>, table: &'v [V<'a>], out: &mut Vec<(&'a str, &'v V<'a>)>, deep: usize) {
    let Some(deep) = deep.checked_sub(1) else { return };
    match v.list() {
        [V::Text(name), _, parts] if name.starts_with(TEMPLATE) => out.push((&name[TEMPLATE.len()..], parts)),
        // An item that is kept in the table: nothing, and its place there.
        [V::Other, V::Whole(_, n)] => {
            let record = usize::try_from(*n).ok().and_then(|n| table.get(n));
            if let Some([V::Text(name), _, parts]) = record.and_then(|r| r.list().get(2)).map(V::list) {
                if name.starts_with(TEMPLATE) {
                    out.push((&name[TEMPLATE.len()..], parts));
                }
            }
        }
        all => all.iter().for_each(|v| items(v, table, out, deep)),
    }
}

/// `CRAFT_Handgun_Bullet` is a material, "Handgun bullet".
fn spoken(id: &str) -> (&'static str, String) {
    let (group, name) = id.split_once('_').unwrap_or(("", id));
    let section = match group {
        "CRAFT" => "Materials",
        "Ammo" => "Ammunition",
        // A heap found in the world has a number behind its name.
        _ if name.starts_with("Combonds") => return ("Money", "Combonds".into()),
        _ => "Items",
    };
    let name = name.trim_start_matches("Drugs_").replace('_', " ");
    let mut out = String::new();
    let mut before = ' ';
    for c in name.chars() {
        if before.is_lowercase() && (c.is_uppercase() || c.is_ascii_digit()) {
            out.push(' ');
        }
        out.push(c);
        before = c;
    }
    (section, out)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "The player's items were not found in this save";
    let mut r = Reader { d, at: body(d).ok_or(bad)? };
    let game = r.value(DEEP).ok_or(bad)?;
    let table = game.list().first().ok_or(bad)?.list();
    let me = table.iter().filter_map(|r| r.list().get(2)).find(|r| matches!(r.list(), [V::Text("Avatar"), V::Whole(_, CHARACTER), _])).ok_or(bad)?;
    let parts = me.list()[2].list().get(2).ok_or(bad)?.list();
    let mut found = vec![];
    // The class is written once more in front of the component.
    items(component(parts, INVENTORY).ok_or(bad)?, table, &mut found, DEEP);
    let mut b = Builder::new(d);
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut places = HashSet::new();
    for (id, parts) in found {
        let Some([V::Whole(_, most), V::Whole(place, n), ..]) = parts.list().get(2).and_then(|p| component(p.list(), STACK)).map(V::list) else { continue };
        if !(1..=*most).contains(n) || *most > i64::from(i32::MAX) || !places.insert(place.start) {
            continue;
        }
        let (section, name) = spoken(id);
        let times = seen.entry(format!("{section}/{name}")).or_default();
        *times += 1;
        let name = if *times > 1 { format!("{name} ({times})") } else { name };
        b.count(&[section, &name], *n, 1, *most, format!("{} {}", place.start, place.end));
    }
    if b.is_empty() {
        return Err(bad.into());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(put)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> Vec<u8> {
        [&[0xD9, s.len() as u8][..], s.as_bytes()].concat()
    }

    fn list(all: &[Vec<u8>]) -> Vec<u8> {
        [&[0x90 + all.len() as u8][..], &all.concat()].concat()
    }

    const NIL: u8 = 0xC0;

    fn item(id: &str, most: u32, n: u32) -> Vec<u8> {
        let stack = list(&[whole(most), whole(n), vec![0xC2]]);
        let parts = list(&[whole(216), whole(92), vec![0xC4, 1, 0], whole(216), whole(8), stack]);
        list(&[text(id), whole(211), list(&[vec![NIL], vec![NIL], parts])])
    }

    fn sample() -> Vec<u8> {
        let guid = || [&[0xC4, 16][..], &[7; 16]].concat();
        let record = |item: Vec<u8>| list(&[whole(2), guid(), item]);
        let held = |item: Vec<u8>, x: u32| list(&[item, list(&[whole(x), whole(0)])]);
        let bag = list(&[
            held(record(item("TML_Misc_Combonds_6", 10_000, 615)), 0),
            held(list(&[vec![NIL], whole(1)]), 1),
            held(record(item("TML_CRAFT_Handgun_Bullet", 10_000, 10)), 2),
        ]);
        let parts = list(&[whole(0), whole(4), list(&[whole(4)]), whole(0), whole(36), list(&[whole(36), list(&[bag])]), whole(0)]);
        let me = list(&[text("Avatar"), whole(110), list(&[list(&[]), vec![NIL], parts])]);
        let table = list(&[list(&[whole(2), guid()]), record(item("TML_Ammo_Pistol", 500, 25)), record(me)]);
        let game = [list(&[table, list(&[]), whole(3)]), list(&[])].concat();
        let head = [&b"\x91\x9D\xC6\0\0\0\x04\x89PNG"[..], &[0; 12]].concat();
        [&(head.len() as u32).to_le_bytes()[..], &(game.len() as u32).to_le_bytes(), &head, &game].concat()
    }

    #[test]
    fn amounts_change_with_the_size_of_the_part() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({"Money": {"Combonds": 615}, "Ammunition": {"Pistol": 25}, "Materials": {"Handgun Bullet": 10}}));
        assert_eq!(t.to_bytes().unwrap(), d);
        assert!(t.set("/Ammunition/Pistol", json!(501)).is_err());
        t.set("/Money/Combonds", json!(100)).unwrap();
        t.set("/Ammunition/Pistol", json!(500)).unwrap();
        t.set("/Materials/Handgun Bullet", json!(10_000)).unwrap();
        let new = t.to_bytes().unwrap();
        // Two bytes less, and two times two more.
        assert_eq!(new.len(), d.len() + 2);
        assert!(looks(&new));
        assert_eq!(*parse(&new).unwrap().view, *t.view);
    }

    #[test]
    fn a_cut_save_is_refused() {
        let d = sample();
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
        }
    }
}
