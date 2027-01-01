//! Saves of the Wintermute Engine: Barrow Hill: The Dark Path (`save<NNN>.tdps`), Art of Murder:
//! FBI Confidential and the Carol Reed games (`save<NNN>.dsv`). The engine's short header is
//! followed by one zlib stream: a table of the engine's classes with the numbers of their
//! objects, then every object in turn. The script variables are objects of their own, and the one
//! that holds all global variables names each of them. The order of the fields comes from the
//! ScummVM project's Wintermute engine (GPL-3.0-or-later).
//!
//! Some versions put the mark `RGMH` and a picture for the Windows Games Explorer in front.

use super::bytes::{size_at, u32_at};
use super::carried;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "Wintermute Engine save";
const MAGIC: &[u8] = b"\xDE\xAD\xC0\xDEZCMP\x14\0\0\0";
const HEAD: usize = 20;
const MOST: usize = 64 << 20;
/// The first class in the table, which depends on the version of the engine.
const FIRST: [&[u8]; 2] = [b"\x08\0\0\0CAdGame\0", b"\x09\0\0\0CBFontTT\0"];
/// A constant of the engine that only the list of global variables holds.
const CONSTANT: &str = "DI_DOWN";

pub fn looks(d: &[u8]) -> bool {
    header(d).is_some()
}

/// Where the engine's own header starts: at once, or behind the picture and its header.
fn header(d: &[u8]) -> Option<usize> {
    let at = if d.starts_with(b"RGMH") { size_at(d, 8)?.checked_add(size_at(d, 20)?)? } else { 0 };
    d.get(at..)?.starts_with(MAGIC).then_some(at)
}

/// A text behind its length, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = (at + 4).checked_add(size_at(d, at)?)?;
    let text = d.get(at + 4..end)?;
    Some((std::str::from_utf8(text.strip_suffix(&[0]).unwrap_or(text)).ok()?, end))
}

/// A script variable: what it is, where its value starts, and the variables it holds.
struct Variable<'a> {
    kind: u32,
    at: usize,
    holds: Vec<(&'a str, u32)>,
}

struct Objects<'a> {
    d: &'a [u8],
    /// The game object every other object points at, as it is written.
    game: [u8; 8],
    /// Number of each class, and how many objects it has.
    classes: HashMap<&'a str, (u32, usize)>,
    start: usize,
}

impl<'a> Objects<'a> {
    fn read(d: &'a [u8]) -> Option<Self> {
        FIRST.iter().find_map(|name| Self::table(d, memchr::memmem::find(d, name)?))
    }

    fn table(d: &'a [u8], first: usize) -> Option<Self> {
        let count = size_at(d, first.checked_sub(4)?)?;
        let mut classes = HashMap::new();
        let mut at = first;
        let mut game = None;
        for i in 0..count.min(500) {
            let (name, end) = text(d, at)?;
            let (class, objects) = (u32_at(d, end)?, size_at(d, end + 4)?);
            if name == "CAdGame" && i > 0 {
                // The numbers of the objects follow, and there is one game.
                game = Some([class.to_le_bytes(), u32_at(d, end + 8)?.to_le_bytes()].concat());
            }
            classes.insert(name, (class, objects));
            at = end.checked_add(8)?.checked_add(objects.checked_mul(4)?)?;
        }
        // The number of objects, then the class and number of the first one. With `CAdGame` at the
        // head of the table that is the game itself.
        let head = d.get(at..at.checked_add(12)?)?;
        let game = game.unwrap_or_else(|| head[4..].to_vec());
        classes.contains_key("CScValue").then_some(Self { d, game: game.try_into().ok()?, classes, start: at + 12 })
    }

    /// Where the objects of a class start: behind their class and number, all point at the game.
    fn of(&self, class: &str) -> Vec<(u32, usize)> {
        let Some(&(class, _)) = self.classes.get(class) else { return vec![] };
        memchr::memmem::find_iter(&self.d[self.start..], &self.game)
            .filter_map(|i| {
                let at = self.start + i;
                (u32_at(self.d, at - 8)? == class).then_some((u32_at(self.d, at - 4)?, at + 8))
            })
            .collect()
    }

    fn end(&self, from: usize) -> Option<usize> {
        Some(from + memchr::memmem::find(self.d.get(from..)?, &self.game)? - 8)
    }

    fn variable(&self, at: usize) -> Option<Variable<'a>> {
        let d = self.d;
        // Two marks, the kind, a yes or no, a fraction, a whole number and a native object.
        let (kind, value) = (u32_at(d, at + 2)?, at + 6);
        let mut next = value + 1 + 8 + 4 + 8;
        let mut holds = vec![];
        for _ in 0..size_at(d, next)?.min(5000) {
            let (name, end) = text(d, next + 4)?;
            holds.push((name, u32_at(d, end + 4)?));
            next = end + 4;
        }
        Some(Variable { kind, at: value, holds })
    }

    /// The numbers of the carried items, and where that list starts and ends.
    fn bag(&self, items: &HashMap<u32, &str>) -> Option<(Vec<u32>, usize, usize)> {
        let (_, from) = *self.of("CAdInventory").first()?;
        let class = self.classes.get("CAdItem")?.0;
        // The list is the last thing in the object, before the place it is scrolled to.
        let end = self.end(from)?.checked_sub(4)?;
        (0..=items.len()).find_map(|n| {
            let start = end.checked_sub(4 + n * 8).filter(|s| *s >= from)?;
            if size_at(self.d, start)? != n {
                return None;
            }
            let bag: Option<Vec<u32>> = (0..n)
                .map(|i| {
                    let at = start + 4 + i * 8;
                    (u32_at(self.d, at)? == class).then(|| u32_at(self.d, at + 4)).flatten().filter(|id| items.contains_key(id))
                })
                .collect();
            Some((bag?, start, end))
        })
    }

    fn items(&self) -> HashMap<u32, &'a str> {
        self.of("CAdItem")
            .into_iter()
            .filter_map(|(id, at)| {
                // How often it is used, two pointers, the file, a mark, the name.
                let (_, end) = text(self.d, at + 20)?;
                Some((id, text(self.d, end + 1)?.0))
            })
            .collect()
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let own = &d[header(d).ok_or(problem!(OtherFile, "not a Wintermute Engine save"))?..];
    let size = size_at(own, 16).filter(|n| *n <= MOST && own.len() > HEAD).ok_or(problem!(OtherFile, "not a Wintermute Engine save"))?;
    let inner = super::zlib::unzlib(&own[HEAD..], size).ok_or(problem!(CutOff))?;
    let objects = Objects::read(&inner).ok_or(problem!(Missing, "the list of objects was not found in this save"))?;
    let variables: HashMap<u32, Variable> = objects.of("CScValue").into_iter().filter_map(|(id, at)| Some((id, objects.variable(at)?))).collect();
    let global = variables.values().find(|v| v.holds.iter().any(|h| h.0 == CONSTANT)).ok_or(problem!(Missing, "the story was not found in this save"))?;
    let mut b = Builder::new(&inner);
    for (name, id) in &global.holds {
        // Constants of the engine and settings of the game are in capitals.
        let Some(v) = variables.get(id).filter(|_| name.bytes().any(|c| c.is_ascii_lowercase())) else { continue };
        match v.kind {
            2 => {
                b.field(&["Story", name, "Value"], v.at + 9, Kind::I32);
            }
            3 => {
                b.tick(&["Story", name, "Value"], v.at, Kind::U8, 0);
            }
            _ => {}
        }
    }
    let items = objects.items();
    if let Some((bag, ..)) = objects.bag(&items) {
        let mut names: Vec<(&str, u32)> = items.iter().map(|(id, name)| (*name, *id)).collect();
        names.sort_unstable();
        for (name, id) in names {
            carried::offer(&mut b, name, bag.contains(&id), id.to_string());
        }
    }
    b.inside(d, put_back);
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

fn carry(d: &mut Vec<u8>, picks: &[(Arc<str>, String)]) -> Result<(), String> {
    let objects = Objects::read(d).ok_or(problem!(Lost, "the list of objects is missing"))?;
    let class = objects.classes.get("CAdItem").ok_or(problem!(Lost, "the items are missing"))?.0;
    let (mut bag, start, end) = objects.bag(&objects.items()).ok_or(problem!(Lost, "the inventory is missing"))?;
    carried::apply(&mut bag, picks, |tag| tag.parse().ok())?;
    let mut list = (bag.len() as u32).to_le_bytes().to_vec();
    for id in bag {
        list.extend(class.to_le_bytes());
        list.extend(id.to_le_bytes());
    }
    d.splice(start..end, list);
    Ok(())
}

fn put_back(old: &[u8], new: &[u8]) -> Vec<u8> {
    let packed = super::zlib::zlib(new, 6);
    let own = header(old).unwrap_or(0);
    [&old[..own + 12], &(packed.len() as u32).to_le_bytes(), &(new.len() as u32).to_le_bytes(), &packed].concat()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn string(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }

    pub fn sample() -> Vec<u8> {
        build(false)
    }

    /// `newer` has the game last in the table and the picture in front.
    fn build(newer: bool) -> Vec<u8> {
        const GAME: [u8; 8] = [0, 0, 0, 0, 9, 0, 0, 0];
        let words = |w: &[u32]| w.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        let mut d = vec![1; 40];
        let mut table = vec![(0u32, "CAdGame", 1u32), (7, "CAdItem", 2), (14, "CAdInventory", 1), (42, "CScValue", 3)];
        if newer {
            table.push((60, "CBFontTT", 0));
            table.reverse();
        }
        d.extend(words(&[table.len() as u32]));
        for (class, name, count) in table {
            d.extend(string(name));
            d.extend(words(&[class, count]));
            d.extend(words(&vec![9; count as usize]));
        }
        d.extend(words(&[7]));
        if newer {
            d.extend(words(&[43, 2]));
        }
        d.extend(GAME);
        let mut object = |class: u32, id: u32, data: &[u8]| {
            d.extend(words(&[class, id]));
            d.extend(GAME);
            d.extend(data);
        };
        for (id, name) in [(20, "torch"), (21, "matches")] {
            object(7, id, &[words(&[1, 5, 5, 5, 5]), string("(null)"), vec![1], string(name), vec![0; 30]].concat());
        }
        object(14, 30, &words(&[1, 5, 5, 1, 7, 20, 0]));
        let value = |kind: u32, on: u8, whole: u32, holds: &[(&str, u32)]| {
            let mut v = vec![0, 0];
            v.extend(words(&[kind]));
            v.push(on);
            v.extend([0; 8]);
            v.extend(words(&[whole, u32::MAX, u32::MAX, holds.len() as u32]));
            for (name, id) in holds {
                v.extend(string(name));
                v.extend(words(&[42, *id]));
            }
            v.extend(words(&[u32::MAX, u32::MAX]));
            v.extend(string("(null)"));
            v
        };
        object(42, 40, &value(6, 0, 0, &[("DI_DOWN", 41), ("bhrstage", 41), ("torchusedwoods", 42)]));
        object(42, 41, &value(2, 0, 3, &[]));
        object(42, 42, &value(3, 1, 0, &[]));
        d.extend(words(&[43, 1]));
        d.extend(GAME);
        let packed = crate::fmt::zlib::zlib(&d, 6);
        let own = [MAGIC, &words(&[packed.len() as u32, d.len() as u32]), &packed].concat();
        if newer {
            [b"RGMH", &words(&[1, 48, 0, 0, 10, 0, 0, 0, 0, 0, 0])[..], &[3; 10], &own].concat()
        } else {
            own
        }
    }

    #[test]
    fn story_and_items_change() {
        change(&sample());
        change(&build(true));
        assert!(!looks(&build(true)[..50]));
    }

    fn change(d: &[u8]) {
        assert!(looks(d));
        let mut doc = parse(d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Inventory/torch/Where"), Some(&carried::CARRIED.into()));
        doc.set("/Story/bhrstage/Value", 4.into()).unwrap();
        doc.set("/Story/torchusedwoods/Value", false.into()).unwrap();
        doc.set("/Inventory/matches/Where", carried::CARRIED.into()).unwrap();
        doc.set("/Inventory/torch/Where", carried::AWAY.into()).unwrap();
        let out = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out.view, doc.view);
    }

    #[test]
    fn a_damaged_table_is_refused() {
        let own = build(true);
        let at = header(&own).unwrap();
        let mut d = super::super::zlib::unzlib_up_to(&own[at + HEAD..], MOST).unwrap();
        let count = memchr::memmem::find(&d, b"CAdGame\0").unwrap() + 12;
        super::super::bytes::put32(&mut d, count, u32::MAX);
        assert!(Objects::read(&d).is_none());
        assert!(Objects::read(&d[..count + 8]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
        crate::edit_fuzz::edits_hold("sample", &build(true), 30);
    }
}
