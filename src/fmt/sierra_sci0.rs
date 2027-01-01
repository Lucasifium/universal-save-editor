//! King's Quest IV, saved by the game itself as `KQ4SG.001`: a word, the size of the game's memory
//! and the version of the interpreter, then two packed pieces, the second being that whole memory.
//! In it are the global variables and one object for each thing that can be picked up, whose owner
//! is either the player or the number of a room.

use super::bytes::{size16_at, u16_at};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Sierra SCI save";
/// The version, in at most nine letters, ends with a new line.
const VERSION: usize = 4;
const VERSION_MOST: usize = 9;
/// Bytes at the start of memory that are not saved: addresses are this much higher.
const BASE: usize = 0x1510;
const GAME: Names = Names { base: BASE, player: "ego", game: "KQ4" };

/// How the first two objects among the global variables are called, and where memory begins.
pub(super) struct Names {
    pub base: usize,
    pub player: &'static str,
    pub game: &'static str,
}
/// The first word of every object. The object's own address is that of the byte after its head.
pub(super) const OBJECT: u16 = 0x1234;
pub(super) const HEAD_OF_OBJECT: usize = 8;
const NAME: usize = 6;
const OWNER: usize = 12;
const VIEW: usize = 14;
/// Pictures of the things that can be carried, in the order of the game's list.
const ITEM_VIEWS: std::ops::RangeInclusive<u16> = 400..=435;
/// The room number of things that have been used up.
const NOWHERE: u64 = 0xFFFF;
const GLOBALS: usize = 10;
const ROOM: usize = 11;
const SCORE: usize = 15;
const MAX_SCORE: usize = 16;

/// Unpacks one piece and says where the next begins.
pub(super) fn unpack(d: &[u8], mut at: usize, most: usize) -> Option<(Vec<u8>, usize)> {
    let mut out = vec![];
    loop {
        let byte = |n| d.get(at + n).copied();
        let (copied, run) = match byte(0)? {
            0xFF => return Some((out, at + 1)),
            0xFE => (Some(at + 2), (0, byte(1)?.into(), 2)),
            0xFD => (Some(at + 3), (0, u16_at(d, at + 1)?.into(), 3)),
            0xFC => (None, (byte(1)?, byte(2)?.into(), 3)),
            0xFB => (None, (byte(1)?, u16_at(d, at + 2)?.into(), 4)),
            value => (None, (value, byte(1)?.into(), 2)),
        };
        let (value, len, step): (u8, usize, usize) = run;
        at += step;
        if let Some(from) = copied {
            out.extend(d.get(from..from + len)?);
            at += len;
        } else {
            out.resize(out.len() + len, value);
        }
        if out.len() > most {
            return None;
        }
    }
}

pub(super) fn pack(d: &[u8]) -> Vec<u8> {
    fn copy(out: &mut Vec<u8>, d: &[u8]) {
        match d.len() {
            0 => return,
            n @ 1..=255 => out.extend([0xFE, n as u8]),
            n => {
                out.push(0xFD);
                out.extend((n as u16).to_le_bytes());
            }
        }
        out.extend(d);
    }
    let mut out = vec![];
    let (mut from, mut at) = (0, 0);
    for run in d.chunk_by(|a, b| a == b) {
        let (value, len) = (run[0], run.len());
        // Shorter runs take no less room than a copy.
        if len > 3 {
            copy(&mut out, &d[from..at]);
            match (len, value) {
                (0..=255, 0..0xFB) => out.extend([value, len as u8]),
                (0..=255, _) => out.extend([0xFC, value, len as u8]),
                _ => {
                    out.extend([0xFB, value]);
                    out.extend((len as u16).to_le_bytes());
                }
            }
            from = at + len;
        }
        at += len;
    }
    copy(&mut out, &d[from..]);
    out.push(0xFF);
    out
}

/// The game's memory and where its packed bytes begin.
pub(super) fn memory(d: &[u8]) -> Option<(Vec<u8>, usize)> {
    let end = d.get(VERSION..=VERSION + VERSION_MOST)?.iter().position(|c| *c == b'\n')?;
    // Some games fill shorter versions up with spaces ("1.200    ").
    let version = d[VERSION..VERSION + end].trim_ascii_end();
    if !version.iter().all(|c| c.is_ascii_digit() || *c == b'.') || !version.contains(&b'.') {
        return None;
    }
    let (_, at) = unpack(d, VERSION + end + 1, 0x1000)?;
    let size = usize::from(u16_at(d, 2)?);
    let (out, end) = unpack(d, at, size)?;
    (out.len() == size && end == d.len()).then_some((out, at))
}

pub fn looks(d: &[u8]) -> bool {
    d.get(5) == Some(&b'.') && d.get(9) == Some(&b'.') && memory(d).is_some_and(|(m, _)| globals(&m, &GAME).is_some())
}

pub(super) fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    match memory(outer) {
        Some((_, at)) => [&outer[..at], &pack(inner)].concat(),
        None => outer.to_vec(),
    }
}

/// Where the object at `address` is, if there is one.
fn object(m: &[u8], base: usize, address: usize) -> Option<usize> {
    let at = address.checked_sub(base)?;
    (u16_at(m, at.checked_sub(HEAD_OF_OBJECT)?)? == OBJECT).then_some(at)
}

pub(super) fn name(m: &[u8], base: usize, object: usize) -> Option<&str> {
    let from = size16_at(m, object + NAME)?.checked_sub(base)?;
    let text = m.get(from..)?;
    let text = text[..text.len().min(40)].split(|&c| c == 0).next()?;
    std::str::from_utf8(text).ok().filter(|t| (2..40).contains(&t.len()) && t.bytes().all(|c| c == b' ' || c.is_ascii_graphic()))
}

/// Where the global variables are: a block of them begins with the player and the game.
pub(super) fn globals(m: &[u8], n: &Names) -> Option<usize> {
    let named = |at: usize| size16_at(m, at).and_then(|a| object(m, n.base, a)).and_then(|o| name(m, n.base, o));
    (0..m.len().saturating_sub(64)).find(|&at| {
        size16_at(m, at) == Some(GLOBALS)
            && named(at + 4) == Some(n.player)
            && named(at + 6) == Some(n.game)
    })
    .map(|at| at + 4)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    story(d, &GAME, KIND, |m, item| u16_at(m, item + VIEW).is_some_and(|v| ITEM_VIEWS.contains(&v)))
}

/// The score, the room and the things to carry: the objects that `is_item` picks out.
pub(super) fn story(d: &[u8], game: &Names, kind: &str, is_item: impl Fn(&[u8], usize) -> bool) -> Result<TreeDoc, String> {
    let (m, _) = memory(d).ok_or(problem!(OtherFile, "not a save of this game"))?;
    let vars = globals(&m, game).ok_or(problem!(OtherFile, "not a save of this game"))?;
    let var = |n: usize| u16_at(&m, vars + 2 * n).unwrap_or(0);
    let mut b = Builder::new(&m);
    b.inside(d, put);
    let most = var(MAX_SCORE);
    b.ranged(&["Game", "Score"], vars + 2 * SCORE, Kind::U16, 0, most.into());
    b.info(&["Game", "Highest score"], most);
    b.info(&["Game", "Room"], var(ROOM));
    let player = u64::from(var(0));
    for at in memchr::memmem::find_iter(&m, &OBJECT.to_le_bytes()) {
        let item = at + HEAD_OF_OBJECT;
        if !is_item(&m, item) {
            continue;
        }
        let (Some(name), Some(owner)) = (name(&m, game.base, item), u16_at(&m, item + OWNER)) else { continue };
        let owner = u64::from(owner);
        let away = if owner == player { NOWHERE } else { owner };
        let both = Choices::new(&[("Yes".to_string(), player), ("No".to_string(), away)]);
        b.pick_from(&["Items", name, "Carried"], item + OWNER, Kind::U16, &both);
    }
    Ok(b.finish(kind, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        build(&GAME, 0x400, &[(ROOM, 45), (SCORE, 218), (MAX_SCORE, 230)])
    }

    pub(in crate::fmt) fn build(n: &Names, size: usize, vars: &[(usize, usize)]) -> Vec<u8> {
        let mut m = vec![0u8; size];
        let put16 = |m: &mut Vec<u8>, at: usize, v: usize| m[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes());
        let things = [(n.player, 0, 0), (n.game, 0, 0), ("Gold Ball", 15, 400), ("Lute", 0x1510 + 0x48, 414)];
        for (i, (name, owner, view)) in things.into_iter().enumerate() {
            let (at, text) = (0x40 + 0x40 * i, 0x200 + 0x20 * i);
            put16(&mut m, at, OBJECT.into());
            put16(&mut m, at + HEAD_OF_OBJECT + NAME, n.base + text);
            put16(&mut m, at + HEAD_OF_OBJECT + OWNER, owner);
            put16(&mut m, at + HEAD_OF_OBJECT + VIEW, view);
            m[text..text + name.len()].copy_from_slice(name.as_bytes());
        }
        for (i, v) in [GLOBALS, 60, n.base + 0x48, n.base + 0x88].into_iter().enumerate() {
            put16(&mut m, 0x300 + 2 * i, v);
        }
        for &(var, v) in vars {
            put16(&mut m, 0x304 + 2 * var, v);
        }
        let mut d = [&[0x4E, 0][..], &(size as u16).to_le_bytes(), b"1.006.004\n"].concat();
        d.extend(pack(&[7; 0x4E]));
        d.extend(pack(&m));
        d
    }

    #[test]
    fn packing_goes_both_ways() {
        let mut plain: Vec<u8> = (0..600usize).map(|i| (i % 251) as u8).collect();
        plain.extend([0xFB; 9]);
        plain.extend([0; 700]);
        plain.extend([3, 3, 3, 3, 4]);
        assert_eq!(unpack(&pack(&plain), 0, plain.len()), Some((plain.clone(), pack(&plain).len())));
    }

    #[test]
    fn score_and_items_change_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Game"]["Score"], 218);
        assert_eq!(doc.view["Items"]["Lute"]["Carried"], "Yes");
        doc.set("/Game/Score", 230.into()).unwrap();
        doc.set("/Items/Gold Ball/Carried", "Yes".into()).unwrap();
        doc.set("/Items/Lute/Carried", "No".into()).unwrap();
        let out = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out.view["Game"]["Score"], 230);
        assert_eq!((&out.view["Items"]["Gold Ball"]["Carried"], &out.view["Items"]["Lute"]["Carried"]), (&"Yes".into(), &"No".into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("KQ4SG.001", &sample(), 30);
    }
}
