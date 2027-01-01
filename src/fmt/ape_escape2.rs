//! Ape Escape 2 saves of the PlayStation 2 (one file for each of the four slots).
//!
//! A number that tells the save apart, 0, the 13 places where the parts of the text start, the
//! text and, in the last four bytes, the sum of all the bytes of the text as they are kept. The
//! text is combined (XOR) with 0x33 and filled up with zeros. Every value is a line
//! `name,type,count` and then one line for each number, so a part moves when a number before it
//! gets longer. `!eof` ends a part.

use super::bytes::{le32, put32};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Ape Escape 2 save";

const LEN: usize = 20_540;
const TEXT: std::ops::Range<usize> = 0x3C..LEN - 4;
const PLACES: std::ops::Range<usize> = 2..15;
const MASK: u8 = 0x33;

struct Entry {
    name: String,
    /// Where in the text each number is.
    at: Vec<std::ops::Range<usize>>,
}

fn sum(d: &[u8]) -> u32 {
    d[TEXT].iter().map(|b| u32::from(*b)).sum()
}

fn text(d: &[u8]) -> Vec<u8> {
    let mut t: Vec<u8> = d[TEXT].iter().map(|b| b ^ MASK).collect();
    t.truncate(t.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1));
    t
}

/// The values of a text, or nothing when a line isn't what it should be.
fn entries(t: &[u8]) -> Option<Vec<Entry>> {
    let mut out = vec![];
    let mut lines = t.split_inclusive(|b| *b == b'\n').scan(0, |at, l| {
        let start = *at;
        *at += l.len();
        Some((start, l.strip_suffix(b"\n").unwrap_or(l)))
    });
    while let Some((_, l)) = lines.next() {
        if l == b"!eof" {
            continue;
        }
        let mut f = std::str::from_utf8(l).ok()?.split(',');
        let (name, _, count) = (f.next()?, f.next()?, f.next()?.parse::<usize>().ok()?);
        let mut at = vec![];
        for _ in 0..count {
            let (start, l) = lines.next()?;
            at.push(start..start + l.len());
        }
        out.push(Entry { name: name.to_string(), at });
    }
    Some(out)
}

fn number(t: &[u8], at: &std::ops::Range<usize>) -> i32 {
    std::str::from_utf8(&t[at.clone()]).ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// Every number as four bytes, in the order of the text.
fn numbers(t: &[u8], all: &[Entry]) -> Vec<u8> {
    all.iter().flat_map(|e| &e.at).flat_map(|at| number(t, at).to_le_bytes()).collect()
}

fn read(d: &[u8]) -> Option<(Vec<u8>, Vec<Entry>)> {
    if d.len() != LEN || le32(d, 0) != 0x1375_9826 || le32(d, LEN - 4) != sum(d) {
        return None;
    }
    let t = text(d);
    let e = entries(&t)?;
    e.first().is_some_and(|e| e.name == "n_save").then_some((t, e))
}

fn put(file: &[u8], new: &[u8]) -> Vec<u8> {
    let Some((t, all)) = read(file) else { return file.to_vec() };
    let mut out = file.to_vec();
    let (mut body, mut done) = (vec![], 0);
    // How much longer the text is behind each number that got longer or shorter.
    let mut moves: Vec<(usize, isize)> = vec![];
    for (at, n) in all.iter().flat_map(|e| &e.at).zip(new.chunks_exact(4)) {
        let n = le32(n, 0) as i32;
        if n != number(&t, at) {
            body.extend(&t[done..at.start]);
            let n = n.to_string();
            moves.push((at.start, n.len() as isize - at.len() as isize));
            body.extend(n.bytes());
            done = at.end;
        }
    }
    body.extend(&t[done..]);
    if body.len() > TEXT.len() {
        // No room left: an empty file is turned down as an error.
        return Vec::new();
    }
    body.resize(TEXT.len(), 0);
    for i in PLACES {
        let old = le32(file, 4 * i) as usize;
        let by: isize = moves.iter().filter(|m| m.0 < old).map(|m| m.1).sum();
        put32(&mut out, 4 * i, old.saturating_add_signed(by) as u32);
    }
    out[TEXT].iter_mut().zip(body).for_each(|(o, b)| *o = b ^ MASK);
    let sum = sum(&out);
    put32(&mut out, LEN - 4, sum);
    out
}

pub fn looks(d: &[u8]) -> bool {
    read(d).is_some()
}

const ONES: [(&str, &str, i64); 3] = [("Lives", "n_pl_left", 99), ("Cookies", "n_pl_life", 50), ("Coins", "n_enechip", 999)];
/// Things to collect: title, name in the save, how many there are, one of them.
const LISTS: [(&str, &str, usize, &str); 7] = [
    ("Comics", "manga", 17, "Comic"),
    ("Soundtracks", "sound", 50, "Track"),
    ("Movies", "movie", 8, "Movie"),
    ("Concept art", "setupbook", 50, "Picture"),
    ("Secret photos", "album", 50, "Photo"),
    ("Enemy photos", "zakopic", 27, "Photo"),
    ("Stage photos", "sarumap", 26, "Photo"),
];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (t, all) = read(d).ok_or(problem!(OtherFile, "not an Ape Escape 2 save"))?;
    let inner = numbers(&t, &all);
    let mut b = Builder::new(&inner);
    b.inside(d, put);
    let place = |name: &str, count: usize| {
        let i = all.iter().position(|e| e.name == name && e.at.len() == count)?;
        Some(4 * all[..i].iter().map(|e| e.at.len()).sum::<usize>())
    };
    for (label, name, most) in ONES {
        let at = place(name, 1).ok_or(problem!(Missing, "a value is missing"))?;
        b.ranged(&["General", label], at, Kind::U32, 0, most);
    }
    for (title, name, count, one) in LISTS {
        let at = place(name, count).ok_or(problem!(Missing, "a list is missing"))?;
        for i in 0..count {
            b.field(&[title, &format!("{one} {}", i + 1)], at + 4 * i, Kind::B32);
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up save: a few lives and nothing found.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut t = String::from("n_save,i,1\n1\n");
    for (_, name, _) in ONES {
        t += &format!("{name},i,1\n5\n");
    }
    t += "tSumPlayTime,f,1\n1.5\n!eof\n";
    let second = t.len();
    for (_, name, n, _) in LISTS {
        t += &format!("{name},ab,{n}\n{}", "0\n".repeat(n));
    }
    t += "!eof\n";
    let mut d = vec![0; LEN];
    put32(&mut d, 0, 0x1375_9826);
    PLACES.for_each(|i| put32(&mut d, 4 * i, second as u32));
    d[TEXT].fill(MASK);
    t.bytes().enumerate().for_each(|(i, b)| d[TEXT.start + i] = b ^ MASK);
    let sum = sum(&d);
    put32(&mut d, LEN - 4, sum);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_longer_number_moves_what_follows() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/General/Coins", 999.into()).unwrap();
        doc.set("/Comics/Comic 17", true.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((le32(&new, 8), le32(&d, 0) == le32(&new, 0)), (le32(&d, 8) + 2, true));
        let t = text(&new);
        assert!(t[le32(&new, 8) as usize..].starts_with(b"manga,"));
        let again = parse(&new).unwrap();
        assert_eq!((&again.view["General"]["Coins"], &again.view["Comics"]["Comic 17"], &again.view["Movies"]["Movie 1"]), (&999.into(), &true.into(), &false.into()));
        let mut bad = new;
        bad[0x50] ^= 1;
        assert!(!looks(&bad));
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Ape Escape 2", &sample(), 40);
    }
}
