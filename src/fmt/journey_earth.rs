//! Journey to the Center of the Earth, whose saves are the pictures shown in its menu
//! (`0005.jpeg`): behind the picture come the notes, the talks, the places, what has been found
//! and what is carried, and the game's variables, nearly all of them by name.

use super::bytes::{put32, size_at, u32_at};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Journey to the Center of the Earth save";
const JPEG: &[u8] = b"\xFF\xD8\xFF\xE0";
const JPEG_END: &[u8] = b"\xFF\xD9";
/// The bag has a fixed number of places, and so have the variables.
const PLACES: u32 = 150;
const VARIABLES: u32 = 322;
const NUMBER: u32 = 0x10;
/// How a found thing is marked while it is carried, and once it is gone.
const CARRIED: u32 = 1;
const GONE: u32 = 2;
const ONE: u64 = 0x3F80_0000;
const PUZZLES: [(&str, &str); 9] = [
    ("tangram_solved", "Tangram"),
    ("jacob_solved", "Jacob"),
    ("timers_solved", "Timers"),
    ("valley_solved", "Valley"),
    ("lift_solved", "Lift"),
    ("hanoy_solved", "Tower of Hanoi"),
    ("desk_solved", "Desk"),
    ("rack_solved", "Rack"),
    ("crystal_polished", "Polished crystal"),
];

struct Bag<'a> {
    /// What has been found, and where its mark is.
    found: Vec<(&'a str, usize)>,
    /// What is carried, in order, and where that list begins and ends.
    carried: Vec<&'a str>,
    from: usize,
    to: usize,
}

fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let n = size_at(d, at).filter(|n| *n < 60)?;
    let s = std::str::from_utf8(d.get(at + 4..at + 4 + n)?).ok()?;
    Some((s, at + 4 + n))
}

fn bag(d: &[u8], at: usize) -> Option<Bag<'_>> {
    let mut found = vec![];
    let mut p = at + 4;
    for _ in 0..PLACES {
        let (name, end) = text(d, p)?;
        p = end;
        if !name.is_empty() {
            u32_at(d, p).filter(|v| (1..16).contains(v))?;
            found.push((name, p));
            p += 4;
        }
    }
    let from = p;
    let count = size_at(d, p).filter(|n| *n <= found.len())?;
    p += 4;
    let mut carried = vec![];
    for _ in 0..count {
        let (name, end) = text(d, p)?;
        found.iter().find(|f| f.0 == name)?;
        carried.push(name);
        p = end;
    }
    (found.len() > 3).then_some(Bag { found, carried, from, to: p })
}

fn find(d: &[u8]) -> Option<Bag<'_>> {
    let start = memchr::memmem::find(d, JPEG_END)?;
    memchr::memmem::find_iter(&d[start..], &PLACES.to_le_bytes()).find_map(|p| bag(d, start + p))
}

/// The variables with a value, and where it is.
fn variables(d: &[u8], after: usize) -> Option<Vec<(&str, usize)>> {
    let mark = [&7u32.to_le_bytes()[..], b"globals", &VARIABLES.to_le_bytes()].concat();
    let mut p = after + memchr::memmem::find(d.get(after..)?, &mark)? + mark.len();
    let mut out = vec![];
    for _ in 0..VARIABLES {
        let kind = u32_at(d, p)?;
        p += 4;
        if kind == NUMBER {
            let (name, end) = text(d, p)?;
            out.push((name, end));
            p = end + 4;
        } else if kind != 0 {
            return None;
        }
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(JPEG) && memchr::memmem::find(d, b"\x07\0\0\0globals").is_some() && find(d).is_some()
}

/// "waterFlask2" as "Water flask 2".
fn plain(id: &str) -> String {
    let mut out = String::new();
    for c in id.chars() {
        let last = out.chars().last().unwrap_or(' ');
        if c == '_' {
            out.push(' ');
            continue;
        }
        if c.is_ascii_uppercase() && last.is_ascii_lowercase() || c.is_ascii_digit() && last.is_ascii_alphabetic() {
            out.push(' ');
        }
        out.push(if out.is_empty() { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() });
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bag = find(d).ok_or(problem!(Missing, "the picture has no save behind it"))?;
    let mut b = Builder::new(d);
    for (name, _) in &bag.found {
        b.choose_at(&["Items", &plain(name), "Carried"], bag.carried.contains(name), name.to_string());
    }
    let both = Choices::new(&[("Yes".to_string(), ONE), ("No".to_string(), 0)]);
    for (name, at) in variables(d, bag.to).unwrap_or_default() {
        if let Some((_, shown)) = PUZZLES.iter().find(|p| p.0 == name) {
            b.pick_from(&["Puzzles", shown, "Solved"], at, Kind::U32, &both);
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

/// Marks the ticked things and writes the list of what is carried again.
fn carry(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let bag = find(d).ok_or(problem!(Damaged, "the list of what is carried is damaged"))?;
    let mut list: Vec<String> = bag.carried.iter().map(|s| s.to_string()).collect();
    let (from, to) = (bag.from, bag.to);
    let mut marks = vec![];
    for (name, on) in changes {
        let at = bag.found.iter().find(|f| f.0 == &**name).ok_or(problem!(NotInGame))?.1;
        let give = on == "true";
        if list.iter().any(|n| **n == **name) != give {
            marks.push((at, if give { CARRIED } else { GONE }));
        }
        list.retain(|n| **n != **name);
        if give {
            list.push(name.to_string());
        }
    }
    for (at, mark) in marks {
        put32(d, at, mark);
    }
    let mut new = (list.len() as u32).to_le_bytes().to_vec();
    for name in list {
        new.extend((name.len() as u32).to_le_bytes());
        new.extend(name.bytes());
    }
    d.splice(from..to, new);
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let long = |n: u32| n.to_le_bytes().to_vec();
        let text = |s: &str| [long(s.len() as u32), s.as_bytes().to_vec()].concat();
        let mut d = [JPEG, &[5; 50], JPEG_END, &[0; 8]].concat();
        d.extend([text("savane"), long(PLACES)].concat());
        for (name, mark) in [("camera", 1), ("knife", 2), ("waterFlask2", 5), ("fossileWood_chisel", 2), ("rope", 1)] {
            d.extend([text(name), long(mark)].concat());
        }
        d.resize(d.len() + 4 * (PLACES as usize - 5), 0);
        d.extend([long(3), text("rope"), text("camera"), text("waterFlask2")].concat());
        d.extend([text("globals"), long(VARIABLES)].concat());
        d.extend([long(NUMBER), text("tangram_solved"), long(ONE as u32)].concat());
        d.extend([long(0), long(NUMBER), text("lift_solved"), long(0)].concat());
        d.resize(d.len() + 4 * (VARIABLES as usize - 3), 0);
        d.extend(text("chopterPlatform"));
        d
    }

    #[test]
    fn things_come_and_go() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"]["Water flask 2"]["Carried"], true);
        assert_eq!(doc.view["Items"]["Fossile wood chisel"]["Carried"], false);
        assert_eq!(doc.view["Puzzles"]["Tangram"]["Solved"], "Yes");
        doc.set("/Items/Knife/Carried", true.into()).unwrap();
        doc.set("/Items/Rope/Carried", false.into()).unwrap();
        doc.set("/Puzzles/Lift/Solved", "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let bag = find(&out).unwrap();
        assert_eq!(bag.carried, ["camera", "waterFlask2", "knife"]);
        let marks: Vec<u32> = bag.found.iter().map(|f| u32_at(&out, f.1).unwrap()).collect();
        assert_eq!(marks, [1, 1, 5, 2, 2]);
        assert_eq!(parse(&out).unwrap().view["Puzzles"]["Lift"]["Solved"], "Yes");
        assert!(out.ends_with(b"chopterPlatform"));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("0005.jpeg", &sample(), 30);
    }
}
